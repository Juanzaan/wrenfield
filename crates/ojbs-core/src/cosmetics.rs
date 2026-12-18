//! Route A cosmetics: public Lunar appearance metadata + local catalog/asset resolution.
//!
//! Route A (see `research/00-lead-synthesis.md`): the public endpoint
//! `GET https://api.lunarclientprod.com/v1/user/{uuid}/appearance` (no auth, 60 s cache)
//! returns the equipped cosmetics, rank, badge and colors for any Minecraft UUID. Models and
//! textures are rendered client-side; when the player has Lunar installed
//! (`%USERPROFILE%\.lunarclient`) we can resolve the catalog entry and local asset file for
//! each equipped cosmetic id. Nothing here talks to Lunar's authenticated account WebSocket.
//!
//! Catalog source: `textures/assets/lunar/cosmetics.json` (array of entries with `id`,
//! `name`, `resource`, `category`, `geckolibCosmetic`, `animated`, `slots`, ...). Asset files
//! live under `jit/assets/lunar-jit/<resource minus "lunar:">` or
//! `textures/assets/lunar/<resource minus "lunar:">`.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::config::ConfigError;

/// The official API caches appearance responses for 60 seconds.
pub const APPEARANCE_TTL_MS: u64 = 60_000;
pub const APPEARANCE_API_BASE: &str = "https://api.lunarclientprod.com";
/// Backoff applied after a rate-limit response when no `Retry-After` is supplied.
pub const DEFAULT_BACKOFF_MS: u64 = 60_000;
pub const CACHE_FORMAT_VERSION: u32 = 1;
/// Format version embedded in the resolved appearance snapshot.
pub const SNAPSHOT_FORMAT_VERSION: u32 = 1;

fn default_cache_version() -> u32 {
    CACHE_FORMAT_VERSION
}

fn default_snapshot_version() -> u32 {
    SNAPSHOT_FORMAT_VERSION
}

/// `null` or a missing key means `false`; any other non-boolean type is still an error.
fn deserialize_bool_or_default<'de, D>(deserializer: D) -> Result<bool, D::Error>
where
    D: serde::Deserializer<'de>,
{
    Ok(Option::<bool>::deserialize(deserializer)?.unwrap_or(false))
}

/// Highest rank shown on a Lunar user's nametag.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct RankInfo {
    pub id: String,
    pub name: String,
    pub color_hex: Option<String>,
}

/// Equipped badge (`equippedBadge` in the API response).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct BadgeInfo {
    pub id: i64,
    pub name: String,
    pub image_url: String,
}

/// One equipped cosmetic from the public appearance response. The API does not return
/// per-cosmetic options (hat offset, cloak physics, ...) or the owned list.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct EquippedCosmeticRef {
    pub id: i64,
    pub name: String,
    pub category: String,
    pub image_url: String,
}

/// `GET /v1/user/{uuid}/appearance` → `{"user": {...}}`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct CosmeticsUser {
    pub uuid: String,
    pub username: String,
    pub rank: RankInfo,
    pub logo_color_hex: String,
    pub lunar_plus_color_hex: Option<String>,
    pub equipped_badge: Option<BadgeInfo>,
    pub cosmetics: Vec<EquippedCosmeticRef>,
}

/// Top-level response wrapper; `user` is `None` when the API returns `{"user": null}`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppearanceResponse {
    pub user: Option<CosmeticsUser>,
}

impl AppearanceResponse {
    /// Tolerant parse (BOM stripped, unknown keys ignored).
    pub fn from_json_str(text: &str) -> Result<Self, ConfigError> {
        let text = text.strip_prefix('\u{feff}').unwrap_or(text);
        Ok(serde_json::from_str(text)?)
    }
}

/// Canonical lowercase hyphenated UUID (`xxxxxxxx-xxxx-xxxx-xxxx-xxxxxxxxxxxx`). Accepts the
/// 32-hex form as well; returns `None` for anything else.
pub fn normalize_uuid(input: &str) -> Option<String> {
    let trimmed = input.trim();
    let mut hex = String::with_capacity(32);
    match trimmed.len() {
        32 => {
            for ch in trimmed.chars() {
                if !ch.is_ascii_hexdigit() {
                    return None;
                }
                hex.push(ch.to_ascii_lowercase());
            }
        }
        36 => {
            let bytes = trimmed.as_bytes();
            if bytes[8] != b'-' || bytes[13] != b'-' || bytes[18] != b'-' || bytes[23] != b'-' {
                return None;
            }
            for (i, ch) in trimmed.chars().enumerate() {
                if matches!(i, 8 | 13 | 18 | 23) {
                    continue;
                }
                if !ch.is_ascii_hexdigit() {
                    return None;
                }
                hex.push(ch.to_ascii_lowercase());
            }
        }
        _ => return None,
    }
    if hex.len() != 32 {
        return None;
    }
    Some(format!(
        "{}-{}-{}-{}-{}",
        &hex[0..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..32]
    ))
}

/// One cached appearance lookup. `appearance: None` is a negative cache entry (the API said
/// `{"user": null}`), kept for the same TTL so we do not hammer the endpoint.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct AppearanceCacheEntry {
    pub uuid: String,
    pub fetched_ms: u64,
    pub appearance: Option<CosmeticsUser>,
}

impl Default for AppearanceCacheEntry {
    fn default() -> Self {
        Self {
            uuid: String::new(),
            fetched_ms: 0,
            appearance: None,
        }
    }
}

/// Persistent appearance cache (`%APPDATA%\ojbs\appearance-cache.json` by convention).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct AppearanceCache {
    pub version: u32,
    pub entries: BTreeMap<String, AppearanceCacheEntry>,
    /// Unix ms before which no further API calls should be made (429 backoff).
    pub backoff_until_ms: u64,
    pub last_error: Option<String>,
}

impl Default for AppearanceCache {
    fn default() -> Self {
        Self {
            version: default_cache_version(),
            entries: BTreeMap::new(),
            backoff_until_ms: 0,
            last_error: None,
        }
    }
}

impl AppearanceCache {
    pub fn load(path: &Path) -> Result<Self, ConfigError> {
        let text = fs::read_to_string(path)?;
        let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
        Ok(serde_json::from_str(text)?)
    }

    /// Missing file is an empty cache; malformed JSON is still an error.
    pub fn load_or_default(path: &Path) -> Result<Self, ConfigError> {
        match Self::load(path) {
            Ok(cache) => Ok(cache),
            Err(ConfigError::Io(e)) if e.kind() == io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(e),
        }
    }

    /// Atomic save: sibling `.ojbs-tmp`, then rename over the target.
    pub fn save(&self, path: &Path) -> io::Result<()> {
        let mut text = serde_json::to_string_pretty(self).map_err(io::Error::other)?;
        text.push('\n');
        atomic_write_text(path, &text)
    }

    pub fn in_backoff(&self, now_ms: u64) -> bool {
        now_ms < self.backoff_until_ms
    }

    /// Set the rate-limit backoff window and remember the last error.
    pub fn set_backoff(&mut self, until_ms: u64, error: impl Into<String>) {
        self.backoff_until_ms = self.backoff_until_ms.max(until_ms);
        self.last_error = Some(error.into());
    }

    pub fn clear_backoff(&mut self) {
        self.backoff_until_ms = 0;
    }

    /// Fresh cache lookup for `uuid` (within [`APPEARANCE_TTL_MS`]). The inner `None` is a
    /// known "no Lunar user" answer.
    pub fn lookup_fresh(&self, uuid: &str, now_ms: u64) -> Option<&Option<CosmeticsUser>> {
        let key = normalize_uuid(uuid)?;
        let entry = self.entries.get(&key)?;
        if now_ms.saturating_sub(entry.fetched_ms) < APPEARANCE_TTL_MS {
            Some(&entry.appearance)
        } else {
            None
        }
    }

    /// Stale or fresh, return whatever was cached for `uuid`.
    pub fn lookup_any(&self, uuid: &str) -> Option<&AppearanceCacheEntry> {
        let key = normalize_uuid(uuid)?;
        self.entries.get(&key)
    }

    /// Insert a lookup result (fresh timestamp), keyed by canonical UUID.
    pub fn insert(&mut self, uuid: &str, appearance: Option<CosmeticsUser>, now_ms: u64) {
        let Some(key) = normalize_uuid(uuid) else {
            return;
        };
        self.entries.insert(
            key.clone(),
            AppearanceCacheEntry {
                uuid: key,
                fetched_ms: now_ms,
                appearance,
            },
        );
    }

    /// True when `uuid` should be fetched now: not fresh and not inside a backoff window.
    pub fn is_due(&self, uuid: &str, now_ms: u64) -> bool {
        if self.in_backoff(now_ms) {
            return false;
        }
        self.lookup_fresh(uuid, now_ms).is_none()
    }

    /// Canonical, de-duplicated UUIDs that are due for a fetch (caller caps batch size).
    pub fn next_due(&self, uuids: &[String], now_ms: u64) -> Vec<String> {
        if self.in_backoff(now_ms) {
            return Vec::new();
        }
        let mut seen = Vec::new();
        for raw in uuids {
            let Some(key) = normalize_uuid(raw) else {
                continue;
            };
            if seen.contains(&key) {
                continue;
            }
            if self.lookup_fresh(&key, now_ms).is_none() {
                seen.push(key);
            }
        }
        seen
    }
}

/// One entry from Lunar's local `cosmetics.json` catalogue.
///
/// Every field is tolerant on input: a missing key or an explicit `null` takes the default
/// ([`Default`] via `#[serde(default)]`). A key with the wrong JSON type is *not* coerced -
/// the whole catalogue parse fails closed, so a malformed entry can never masquerade as a
/// valid one.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct CosmeticCatalogEntry {
    pub id: i64,
    pub name: String,
    /// `lunar:cosmetics/...` resource path.
    pub resource: String,
    pub category: String,
    pub index_type: String,
    /// Optional in the real file (~half the entries carry `"morph": null`).
    pub morph: Option<String>,
    /// Ticks for the morph cycle (`morphDuration`); only entries with a morph carry it.
    pub morph_duration: Option<u32>,
    pub geckolib_cosmetic: bool,
    pub special: bool,
    pub animated: bool,
    /// Hidden when the profile is viewed outside the game (`hideOnProfileExternal`).
    #[serde(default, deserialize_with = "deserialize_bool_or_default")]
    pub hide_on_profile_external: bool,
    pub colors: Vec<String>,
    pub tags: Vec<String>,
    /// ISO-8601 UTC release timestamp (`releasedAt`), kept verbatim for display.
    pub released_at: Option<String>,
    /// Compatibility preset name (`compatibilityPreset`); absent in older snapshots.
    pub compatibility_preset: Option<String>,
    pub slots: Vec<String>,
    pub scalable: bool,
    /// Held-item render material. The file spells it `item_material` (snake case), so it
    /// is renamed explicitly instead of following the struct's camelCase default.
    #[serde(rename = "item_material", alias = "itemMaterial")]
    pub item_material: Option<String>,
}

impl CosmeticCatalogEntry {
    /// `released_at` as Unix milliseconds, or `None` when absent or unparseable.
    /// Unparseable timestamps are treated as unknown, never as the epoch.
    pub fn released_at_ms(&self) -> Option<i64> {
        self.released_at.as_deref().and_then(parse_iso8601_utc_ms)
    }

    /// True when a non-empty morph animation name is set.
    pub fn has_morph(&self) -> bool {
        self.morph.as_deref().is_some_and(|morph| !morph.is_empty())
    }

    /// Render family for future model dispatch: `"cloak"`, `"geckolib"`, `"model"`, ...
    pub fn resource_kind(&self) -> &'static str {
        let resource = self.resource.to_ascii_lowercase();
        if self.geckolib_cosmetic {
            "geckolib"
        } else if resource.ends_with(".obj") {
            "obj"
        } else if resource.ends_with(".gek.json") || resource.contains("/models/gek/") {
            "geckolib"
        } else if resource.ends_with(".webp") || resource.ends_with(".png") {
            "image"
        } else if resource.is_empty() {
            "unknown"
        } else {
            "other"
        }
    }
}

/// Local `cosmetics.json` catalogue keyed by cosmetic id.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CosmeticCatalog {
    by_id: BTreeMap<i64, CosmeticCatalogEntry>,
}

impl CosmeticCatalog {
    pub fn from_entries(entries: Vec<CosmeticCatalogEntry>) -> Self {
        let mut by_id = BTreeMap::new();
        for entry in entries {
            if entry.id > 0 {
                by_id.insert(entry.id, entry);
            }
        }
        Self { by_id }
    }

    pub fn from_json_str(text: &str) -> Result<Self, ConfigError> {
        let text = text.strip_prefix('\u{feff}').unwrap_or(text);
        let entries: Vec<CosmeticCatalogEntry> = serde_json::from_str(text)?;
        Ok(Self::from_entries(entries))
    }

    pub fn load(path: &Path) -> Result<Self, ConfigError> {
        let text = fs::read_to_string(path)?;
        Self::from_json_str(&text)
    }

    pub fn get(&self, id: i64) -> Option<&CosmeticCatalogEntry> {
        self.by_id.get(&id)
    }

    pub fn len(&self) -> usize {
        self.by_id.len()
    }

    pub fn is_empty(&self) -> bool {
        self.by_id.is_empty()
    }

    pub fn entries(&self) -> impl Iterator<Item = &CosmeticCatalogEntry> {
        self.by_id.values()
    }

    /// Count of entries per category (sorted by category name).
    pub fn category_counts(&self) -> BTreeMap<String, usize> {
        let mut counts = BTreeMap::new();
        for entry in self.by_id.values() {
            if !entry.category.is_empty() {
                *counts.entry(entry.category.clone()).or_insert(0) += 1;
            }
        }
        counts
    }
}

// ---------------------------------------------------------------------------
// Catalogue metadata queries: timestamp, filters, sorts and tokenised search.
//
// Everything below is a pure function over catalogue entries. Inputs are bounded
// (query tokens, words per entry, characters per word) so a hostile catalogue or a
// pasted megabyte query can only ever produce bounded work, never a hang.
// ---------------------------------------------------------------------------

/// Days in `month` of `year` (proleptic Gregorian).
fn days_in_month(year: i64, month: i64) -> i64 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if (year % 4 == 0 && year % 100 != 0) || year % 400 == 0 => 29,
        2 => 28,
        _ => 0,
    }
}

/// Days since 1970-01-01 for a civil date (Howard Hinnant's `days_from_civil`).
fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = if year >= 0 { year } else { year - 399 } / 400;
    let yoe = year - era * 400; // [0, 399]
    let mp = (month + 9) % 12; // March = 0
    let doy = (153 * mp + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// Parse `YYYY-MM-DDTHH:MM:SS[.sss]Z` (UTC) into Unix milliseconds.
///
/// Bounded and total: only ASCII strings of 20 to 24 bytes are considered, every index is
/// in range by that length check, and anything malformed (bad separator, month 13, Feb 30,
/// hour 24, leap second, non-zero UTC offset) returns `None`.
pub fn parse_iso8601_utc_ms(value: &str) -> Option<i64> {
    let bytes = value.as_bytes();
    if !value.is_ascii() || bytes.len() < 20 || bytes.len() > 24 {
        return None;
    }
    if bytes[4] != b'-'
        || bytes[7] != b'-'
        || (bytes[10] != b'T' && bytes[10] != b' ')
        || bytes[13] != b':'
        || bytes[16] != b':'
        || *bytes.last()? != b'Z'
    {
        return None;
    }
    let number = |range: std::ops::Range<usize>| -> Option<i64> {
        let mut out = 0i64;
        for &byte in &bytes[range] {
            if !byte.is_ascii_digit() {
                return None;
            }
            out = out * 10 + i64::from(byte - b'0');
        }
        Some(out)
    };
    let year = number(0..4)?;
    let month = number(5..7)?;
    let day = number(8..10)?;
    let hour = number(11..13)?;
    let minute = number(14..16)?;
    let second = number(17..19)?;
    let millis = if bytes.len() == 20 {
        0
    } else {
        if bytes[19] != b'.' {
            return None;
        }
        let digits = bytes.len() - 21;
        if digits == 0 || digits > 3 {
            return None;
        }
        let mut millis = number(20..bytes.len() - 1)?;
        for _ in digits..3 {
            millis *= 10;
        }
        millis
    };
    if !(1..=12).contains(&month) || day < 1 || day > days_in_month(year, month) {
        return None;
    }
    if hour > 23 || minute > 59 || second > 59 {
        return None;
    }
    let days = days_from_civil(year, month, day);
    Some(((days * 86_400 + hour * 3_600 + minute * 60 + second) * 1_000) + millis)
}

/// Owned and favourite cosmetic ids - the per-user state a Locker filter tests against.
/// Absent sets behave as empty sets.
#[derive(Debug, Clone, Copy, Default)]
pub struct CosmeticUserState<'a> {
    pub owned: Option<&'a BTreeSet<i64>>,
    pub favourites: Option<&'a BTreeSet<i64>>,
}

fn contains_id(set: Option<&BTreeSet<i64>>, id: i64) -> bool {
    set.is_some_and(|set| set.contains(&id))
}

/// Exact category, case-insensitive (`cloak`, `hat`, ...).
pub fn matches_category(entry: &CosmeticCatalogEntry, category: &str) -> bool {
    entry.category.eq_ignore_ascii_case(category)
}

/// Any of the entry's palette colours equals `color`, case-insensitive.
pub fn matches_color(entry: &CosmeticCatalogEntry, color: &str) -> bool {
    entry.colors.iter().any(|have| have.eq_ignore_ascii_case(color))
}

/// Any of the entry's tags equals `tag`, case-insensitive.
pub fn matches_tag(entry: &CosmeticCatalogEntry, tag: &str) -> bool {
    entry.tags.iter().any(|have| have.eq_ignore_ascii_case(tag))
}

/// Case-insensitive name substring.
pub fn matches_name(entry: &CosmeticCatalogEntry, needle: &str) -> bool {
    entry.name.to_lowercase().contains(&needle.to_lowercase())
}

pub fn matches_animated(entry: &CosmeticCatalogEntry, animated: bool) -> bool {
    entry.animated == animated
}

pub fn matches_scalable(entry: &CosmeticCatalogEntry, scalable: bool) -> bool {
    entry.scalable == scalable
}

pub fn matches_morph(entry: &CosmeticCatalogEntry, has_morph: bool) -> bool {
    entry.has_morph() == has_morph
}

pub fn matches_geckolib(entry: &CosmeticCatalogEntry, geckolib: bool) -> bool {
    entry.geckolib_cosmetic == geckolib
}

pub fn matches_owned(entry: &CosmeticCatalogEntry, owned: &BTreeSet<i64>) -> bool {
    owned.contains(&entry.id)
}

pub fn matches_favourite(entry: &CosmeticCatalogEntry, favourites: &BTreeSet<i64>) -> bool {
    favourites.contains(&entry.id)
}

/// Release-time window in Unix milliseconds, inclusive on both ends. Entries with an
/// unknown release time fail closed when a bound is set.
pub fn matches_released_range(
    entry: &CosmeticCatalogEntry,
    after_ms: Option<i64>,
    before_ms: Option<i64>,
) -> bool {
    if after_ms.is_none() && before_ms.is_none() {
        return true;
    }
    let Some(released) = entry.released_at_ms() else {
        return false;
    };
    after_ms.is_none_or(|after| released >= after)
        && before_ms.is_none_or(|before| released <= before)
}

/// Every filter a Locker query can set. `None` matches everything.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CosmeticFilter {
    pub category: Option<String>,
    pub color: Option<String>,
    pub tag: Option<String>,
    pub name: Option<String>,
    pub animated: Option<bool>,
    pub scalable: Option<bool>,
    pub morph: Option<bool>,
    pub geckolib: Option<bool>,
    /// `Some(true)` = owned only, `Some(false)` = not owned.
    pub owned: Option<bool>,
    /// `Some(true)` = favourite only, `Some(false)` = not favourite.
    pub favourite: Option<bool>,
    /// Inclusive release-time window (Unix ms).
    pub released_after_ms: Option<i64>,
    pub released_before_ms: Option<i64>,
}

impl CosmeticFilter {
    /// True when no filter is set.
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    /// Every set filter must match. Owned/favourite read from `state`; an absent set is
    /// empty, so `Some(true)` matches nothing and `Some(false)` matches everything.
    pub fn matches(&self, entry: &CosmeticCatalogEntry, state: &CosmeticUserState<'_>) -> bool {
        if let Some(category) = &self.category {
            if !matches_category(entry, category) {
                return false;
            }
        }
        if let Some(color) = &self.color {
            if !matches_color(entry, color) {
                return false;
            }
        }
        if let Some(tag) = &self.tag {
            if !matches_tag(entry, tag) {
                return false;
            }
        }
        if let Some(needle) = &self.name {
            if !matches_name(entry, needle) {
                return false;
            }
        }
        if let Some(animated) = self.animated {
            if !matches_animated(entry, animated) {
                return false;
            }
        }
        if let Some(scalable) = self.scalable {
            if !matches_scalable(entry, scalable) {
                return false;
            }
        }
        if let Some(morph) = self.morph {
            if !matches_morph(entry, morph) {
                return false;
            }
        }
        if let Some(geckolib) = self.geckolib {
            if !matches_geckolib(entry, geckolib) {
                return false;
            }
        }
        if let Some(owned) = self.owned {
            if contains_id(state.owned, entry.id) != owned {
                return false;
            }
        }
        if let Some(favourite) = self.favourite {
            if contains_id(state.favourites, entry.id) != favourite {
                return false;
            }
        }
        matches_released_range(entry, self.released_after_ms, self.released_before_ms)
    }
}

/// Filtering helper: the entries passing `filter`, in input order.
pub fn filter_entries<'a>(
    entries: impl IntoIterator<Item = &'a CosmeticCatalogEntry>,
    filter: &CosmeticFilter,
    state: &CosmeticUserState<'_>,
) -> Vec<&'a CosmeticCatalogEntry> {
    entries
        .into_iter()
        .filter(|entry| filter.matches(entry, state))
        .collect()
}

/// Sort order for a catalogue list.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum CosmeticSort {
    #[default]
    Id,
    Name,
    Category,
    /// Release time. Unknown timestamps always sort last, in both directions.
    ReleasedAt,
}

impl CosmeticSort {
    pub fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "id" => Some(Self::Id),
            "name" | "alpha" | "alphabetical" => Some(Self::Name),
            "category" | "type" => Some(Self::Category),
            "released" | "releasedat" | "released_at" | "new" | "newest" => Some(Self::ReleasedAt),
            _ => None,
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            Self::Id => "id",
            Self::Name => "name",
            Self::Category => "category",
            Self::ReleasedAt => "released",
        }
    }
}

/// Sorted copy of `entries`. Name and category are case-insensitive with id as the
/// tie-breaker; `descending` reverses the order except that unknown release times stay
/// last under [`CosmeticSort::ReleasedAt`].
pub fn sorted_entries(
    entries: &[CosmeticCatalogEntry],
    sort: CosmeticSort,
    descending: bool,
) -> Vec<CosmeticCatalogEntry> {
    let mut out = entries.to_vec();
    match sort {
        CosmeticSort::Id => out.sort_by_cached_key(|entry| entry.id),
        CosmeticSort::Name => {
            out.sort_by_cached_key(|entry| (entry.name.to_lowercase(), entry.id));
        }
        CosmeticSort::Category => {
            out.sort_by_cached_key(|entry| {
                (entry.category.to_lowercase(), entry.name.to_lowercase(), entry.id)
            });
        }
        CosmeticSort::ReleasedAt if descending => {
            out.sort_by_cached_key(|entry| {
                let released = entry.released_at_ms();
                (released.is_none(), std::cmp::Reverse(released.unwrap_or_default()), entry.id)
            });
        }
        CosmeticSort::ReleasedAt => {
            out.sort_by_cached_key(|entry| {
                let released = entry.released_at_ms();
                (released.is_none(), released.unwrap_or_default(), entry.id)
            });
        }
    }
    if descending && sort != CosmeticSort::ReleasedAt {
        out.reverse();
    }
    out
}

/// Maximum query tokens considered.
pub const SEARCH_MAX_TOKENS: usize = 16;
/// Maximum characters kept from one query token.
pub const SEARCH_MAX_TOKEN_CHARS: usize = 32;
/// Maximum characters of one word compared against a token.
pub const SEARCH_MAX_WORD_CHARS: usize = 64;
/// Maximum words indexed per entry.
pub const SEARCH_MAX_WORDS: usize = 256;

/// Lunar's query separators: whitespace and `- / _ . , : ; ! ? ( ) [ ] ' "`.
fn is_search_separator(ch: char) -> bool {
    ch.is_whitespace()
        || matches!(
            ch,
            '-' | '/' | '_' | '.' | ',' | ':' | ';' | '!' | '?' | '(' | ')' | '[' | ']' | '\'' | '"'
        )
}

/// Lowercase, separator-split, bounded query tokens. Empty tokens are dropped.
pub fn tokenize_search_query(query: &str) -> Vec<String> {
    query
        .to_lowercase()
        .split(is_search_separator)
        .filter(|token| !token.is_empty())
        .take(SEARCH_MAX_TOKENS)
        .map(|token| token.chars().take(SEARCH_MAX_TOKEN_CHARS).collect())
        .filter(|token: &String| !token.is_empty())
        .collect()
}

/// Lowercase text fields a search looks at: name, category, tags, colours, item material
/// and compatibility preset. Resource paths are deliberately excluded (path noise).
fn search_fields(entry: &CosmeticCatalogEntry) -> Vec<String> {
    let mut fields = vec![entry.name.to_lowercase(), entry.category.to_lowercase()];
    fields.extend(entry.tags.iter().map(|tag| tag.to_lowercase()));
    fields.extend(entry.colors.iter().map(|color| color.to_lowercase()));
    if let Some(material) = &entry.item_material {
        fields.push(material.to_lowercase());
    }
    if let Some(preset) = &entry.compatibility_preset {
        fields.push(preset.to_lowercase());
    }
    fields
}

/// Bounded lowercase words from `fields`.
fn search_words(fields: &[String]) -> Vec<String> {
    let mut words = Vec::new();
    for field in fields {
        for word in field.split(is_search_separator) {
            if word.is_empty() {
                continue;
            }
            if words.len() >= SEARCH_MAX_WORDS {
                return words;
            }
            words.push(word.chars().take(SEARCH_MAX_WORD_CHARS).collect());
        }
    }
    words
}

/// Greedy subsequence test: every char of `token` appears in `word` in order.
fn is_subsequence(token: &str, word: &str) -> bool {
    let mut wanted = token.chars();
    let Some(mut next) = wanted.next() else {
        return true;
    };
    for ch in word.chars() {
        if ch == next {
            match wanted.next() {
                Some(following) => next = following,
                None => return true,
            }
        }
    }
    false
}

/// Longest common subsequence length, bounded by the search limits.
fn longest_common_subsequence(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().take(SEARCH_MAX_TOKEN_CHARS).collect();
    let b: Vec<char> = b.chars().take(SEARCH_MAX_WORD_CHARS).collect();
    if a.is_empty() || b.is_empty() {
        return 0;
    }
    let mut previous = vec![0usize; b.len() + 1];
    let mut current = vec![0usize; b.len() + 1];
    for &ca in &a {
        current[0] = 0;
        for (index, &cb) in b.iter().enumerate() {
            current[index + 1] = if ca == cb {
                previous[index] + 1
            } else {
                previous[index + 1].max(current[index])
            };
        }
        std::mem::swap(&mut previous, &mut current);
    }
    previous[b.len()]
}

/// Score a token against a word. `100..=199` is a prefix match (tighter words score
/// higher); `1..=63` is a partial subsequence score used only for fuzzy ranking.
fn token_word_score(token: &str, word: &str) -> u32 {
    if word.starts_with(token) {
        let slack = word
            .chars()
            .count()
            .saturating_sub(token.chars().count())
            .min(99);
        return 100 + (99 - slack as u32);
    }
    longest_common_subsequence(token, word) as u32
}

/// Ranked tokenised search with Lunar's semantics, case-insensitive:
///
/// 1. entries whose field contains the whole query as a substring, in input order;
/// 2. entries where every token is a prefix or subsequence of some word, in input order;
/// 3. remaining entries with a positive fuzzy score, best score first (id breaks ties).
///
/// An empty query returns every entry in input order.
pub fn search_entries<'a>(
    entries: &'a [CosmeticCatalogEntry],
    query: &str,
) -> Vec<&'a CosmeticCatalogEntry> {
    let normalized = query.trim().to_lowercase();
    if normalized.is_empty() {
        return entries.iter().collect();
    }
    let tokens = tokenize_search_query(&normalized);
    if tokens.is_empty() {
        return entries.iter().collect();
    }
    let mut exact = Vec::new();
    let mut token_matched = Vec::new();
    let mut fuzzy: Vec<(u32, &CosmeticCatalogEntry)> = Vec::new();
    for entry in entries {
        let fields = search_fields(entry);
        if fields.iter().any(|field| field.contains(&normalized)) {
            exact.push(entry);
            continue;
        }
        let words = search_words(&fields);
        let mut every_token = true;
        let mut score = 0u32;
        for token in &tokens {
            let mut best = 0u32;
            let mut token_matches = false;
            for word in &words {
                let word_score = token_word_score(token, word);
                best = best.max(word_score);
                if word_score >= 100 || is_subsequence(token, word) {
                    token_matches = true;
                    break;
                }
            }
            if !token_matches {
                every_token = false;
            }
            score = score.saturating_add(best);
        }
        if every_token {
            token_matched.push(entry);
        } else if score > 0 {
            fuzzy.push((score, entry));
        }
    }
    fuzzy.sort_by(|(left_score, left), (right_score, right)| {
        right_score.cmp(left_score).then_with(|| left.id.cmp(&right.id))
    });
    let mut out = exact;
    out.extend(token_matched);
    out.extend(fuzzy.into_iter().map(|(_, entry)| entry));
    out
}

/// `<lunar_root>/textures/assets/lunar/cosmetics.json`.
pub fn catalog_path(lunar_root: &Path) -> PathBuf {
    lunar_root
        .join("textures")
        .join("assets")
        .join("lunar")
        .join("cosmetics.json")
}

/// `%USERPROFILE%\.lunarclient` (or `$HOME/.lunarclient` off Windows).
pub fn default_lunar_root() -> Option<PathBuf> {
    let home = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME"))?;
    if home.is_empty() {
        return None;
    }
    Some(PathBuf::from(home).join(".lunarclient"))
}

/// True when `root` looks like a Lunar install with local cosmetic data.
pub fn looks_like_lunar_install(root: &Path) -> bool {
    catalog_path(root).is_file()
        || root
            .join("jit")
            .join("assets")
            .join("lunar-jit")
            .join("cosmetics")
            .is_dir()
}

/// Convert `lunar:cosmetics/cloaks/x.webp` into a safe relative path. Rejects other
/// namespaces, absolute paths, backslashes, drive letters and `..` traversal.
pub fn resource_relative_path(resource: &str) -> Option<PathBuf> {
    let rest = resource.strip_prefix("lunar:")?;
    let rest = rest.trim_start_matches('/');
    if rest.is_empty() {
        return None;
    }
    let mut out = PathBuf::new();
    for part in rest.split('/') {
        if part.is_empty() || part == "." || part == ".." {
            return None;
        }
        if part.contains('\\') || part.contains(':') {
            return None;
        }
        out.push(part);
    }
    if out
        .components()
        .any(|component| !matches!(component, Component::Normal(_)))
    {
        return None;
    }
    Some(out)
}

/// Candidate local paths for a `lunar:` resource, in lookup order (jit cache first, then the
/// base textures tree).
pub fn asset_candidates(lunar_root: &Path, resource: &str) -> Vec<PathBuf> {
    let Some(relative) = resource_relative_path(resource) else {
        return Vec::new();
    };
    vec![
        lunar_root
            .join("jit")
            .join("assets")
            .join("lunar-jit")
            .join(&relative),
        lunar_root
            .join("textures")
            .join("assets")
            .join("lunar")
            .join(&relative),
    ]
}

/// First existing file for a `lunar:` resource inside the player's Lunar install.
pub fn resolve_local_asset(lunar_root: &Path, resource: &str) -> Option<PathBuf> {
    asset_candidates(lunar_root, resource)
        .into_iter()
        .find(|path| path.is_file())
}

/// An equipped cosmetic joined with the local catalogue and (when cached locally) its asset
/// file. This is what the renderer/HUD consumes for Route A.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ResolvedCosmetic {
    pub id: i64,
    pub name: String,
    pub category: String,
    pub image_url: String,
    pub catalog: Option<CosmeticCatalogEntry>,
    pub local_asset: Option<PathBuf>,
}

/// Resolve every equipped cosmetic on a user against the local catalogue and Lunar install.
pub fn resolve_equipped(
    catalog: &CosmeticCatalog,
    lunar_root: Option<&Path>,
    user: &CosmeticsUser,
) -> Vec<ResolvedCosmetic> {
    user.cosmetics
        .iter()
        .map(|cosmetic| {
            let entry = catalog.get(cosmetic.id).cloned();
            let local_asset = match (&entry, lunar_root) {
                (Some(entry), Some(root)) if !entry.resource.is_empty() => {
                    resolve_local_asset(root, &entry.resource)
                }
                _ => None,
            };
            let name = if cosmetic.name.is_empty() {
                entry
                    .as_ref()
                    .map(|e| e.name.clone())
                    .unwrap_or_default()
            } else {
                cosmetic.name.clone()
            };
            let category = if cosmetic.category.is_empty() {
                entry
                    .as_ref()
                    .map(|e| e.category.clone())
                    .unwrap_or_default()
            } else {
                cosmetic.category.clone()
            };
            ResolvedCosmetic {
                id: cosmetic.id,
                name,
                category,
                image_url: cosmetic.image_url.clone(),
                catalog: entry,
                local_asset,
            }
        })
        .collect()
}

/// One user in the resolved appearance snapshot (the renderer/HUD contract).
///
/// Negative cache entries (`{"user": null}`) are kept in the snapshot with
/// `has_profile = false` and empty metadata, so consumers can tell "known not on Lunar"
/// apart from "not looked up yet" without another lookup.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ResolvedUser {
    pub uuid: String,
    pub username: String,
    pub rank: RankInfo,
    pub equipped_badge: Option<BadgeInfo>,
    pub logo_color_hex: String,
    pub lunar_plus_color_hex: Option<String>,
    /// True when the API returned a Lunar profile for this UUID.
    pub has_profile: bool,
    pub cosmetics: Vec<ResolvedCosmetic>,
    /// Unix ms when this entry was fetched from the API (cache timestamp).
    pub fetched_ms: u64,
    /// True when `fetched_ms` is older than [`APPEARANCE_TTL_MS`] at snapshot build time.
    pub stale: bool,
}

/// Resolved snapshot written for renderers/HUD: every cached user joined with the local
/// catalogue and Lunar asset paths.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct AppearanceSnapshot {
    pub version: u32,
    pub updated_ms: u64,
    pub lunar_root: Option<String>,
    pub users: BTreeMap<String, ResolvedUser>,
}

impl Default for AppearanceSnapshot {
    fn default() -> Self {
        Self {
            version: default_snapshot_version(),
            updated_ms: 0,
            lunar_root: None,
            users: BTreeMap::new(),
        }
    }
}

impl AppearanceSnapshot {
    pub fn load(path: &Path) -> Result<Self, ConfigError> {
        let text = fs::read_to_string(path)?;
        let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
        Ok(serde_json::from_str(text)?)
    }

    /// Missing file is an empty snapshot; malformed JSON is still an error.
    pub fn load_or_default(path: &Path) -> Result<Self, ConfigError> {
        match Self::load(path) {
            Ok(snapshot) => Ok(snapshot),
            Err(ConfigError::Io(e)) if e.kind() == io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(e),
        }
    }

    /// Atomic save: sibling `.ojbs-tmp`, then rename over the target.
    pub fn save(&self, path: &Path) -> io::Result<()> {
        let mut text = serde_json::to_string_pretty(self).map_err(io::Error::other)?;
        text.push('\n');
        atomic_write_text(path, &text)
    }
}

/// Build the resolved snapshot from every cache entry (fresh, stale and negative), joining
/// equipped cosmetics with `catalog` and resolving local assets under `lunar_root`.
pub fn build_appearance_snapshot(
    cache: &AppearanceCache,
    catalog: &CosmeticCatalog,
    lunar_root: Option<&Path>,
    now_ms: u64,
) -> AppearanceSnapshot {
    let mut users = BTreeMap::new();
    for (raw_key, entry) in &cache.entries {
        let key = normalize_uuid(raw_key).unwrap_or_else(|| raw_key.clone());
        let fetched_ms = entry.fetched_ms;
        let stale = now_ms.saturating_sub(fetched_ms) >= APPEARANCE_TTL_MS;
        let resolved = match &entry.appearance {
            Some(user) => {
                let uuid = normalize_uuid(&user.uuid).unwrap_or_else(|| key.clone());
                ResolvedUser {
                    uuid,
                    username: user.username.clone(),
                    rank: user.rank.clone(),
                    equipped_badge: user.equipped_badge.clone(),
                    logo_color_hex: user.logo_color_hex.clone(),
                    lunar_plus_color_hex: user.lunar_plus_color_hex.clone(),
                    has_profile: true,
                    cosmetics: resolve_equipped(catalog, lunar_root, user),
                    fetched_ms,
                    stale,
                }
            }
            None => ResolvedUser {
                uuid: key.clone(),
                has_profile: false,
                fetched_ms,
                stale,
                ..Default::default()
            },
        };
        users.insert(key, resolved);
    }
    AppearanceSnapshot {
        version: SNAPSHOT_FORMAT_VERSION,
        updated_ms: now_ms,
        lunar_root: lunar_root.map(|p| p.to_string_lossy().into_owned()),
        users,
    }
}

/// Write `text` via a sibling `<path>.ojbs-tmp` and rename it over `path`.
fn atomic_write_text(path: &Path, text: &str) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)?;
        }
    }
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".ojbs-tmp");
    let tmp = PathBuf::from(tmp);
    fs::write(&tmp, text)?;
    if let Err(first) = fs::rename(&tmp, path) {
        let removed = path.exists() && fs::remove_file(path).is_ok();
        if !removed || fs::rename(&tmp, path).is_err() {
            let _ = fs::remove_file(&tmp);
            return Err(first);
        }
    }
    Ok(())
}

/// Current Unix time in milliseconds.
pub fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("ojbs-cosmetics-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn sample_appearance() -> CosmeticsUser {
        CosmeticsUser {
            uuid: "3a870b6c-7b93-40e7-acb4-26f566360637".into(),
            username: "ThatKawaiiSam".into(),
            rank: RankInfo {
                id: "DEVELOPER".into(),
                name: "Developer".into(),
                color_hex: Some("#55FFFF".into()),
            },
            logo_color_hex: "#55FFFF".into(),
            lunar_plus_color_hex: Some("#FFAA00".into()),
            equipped_badge: Some(BadgeInfo {
                id: 1,
                name: "Trophy".into(),
                image_url: "https://textures.lunarclientcdn.com/file/badge".into(),
            }),
            cosmetics: vec![
                EquippedCosmeticRef {
                    id: 10022,
                    name: "Viper Timberline".into(),
                    category: "cloak".into(),
                    image_url: "https://textures.lunarclientcdn.com/file/cloak".into(),
                },
                EquippedCosmeticRef {
                    id: 10021,
                    name: "Judelow Ears".into(),
                    category: "hat".into(),
                    image_url: "https://textures.lunarclientcdn.com/file/hat".into(),
                },
            ],
        }
    }

    #[test]
    fn parses_public_appearance_response() {
        let body = json!({
            "user": {
                "uuid": "3a870b6c-7b93-40e7-acb4-26f566360637",
                "username": "ThatKawaiiSam",
                "rank": { "id": "DEVELOPER", "name": "Developer", "colorHex": "#55FFFF" },
                "logoColorHex": "#55FFFF",
                "lunarPlusColorHex": "#FFAA00",
                "equippedBadge": { "id": 1, "name": "Trophy", "imageUrl": "https://textures.lunarclientcdn.com/file/badge" },
                "cosmetics": [
                    { "id": 10022, "name": "Viper Timberline", "category": "cloak", "imageUrl": "https://textures.lunarclientcdn.com/file/cloak" },
                    { "id": 10021, "name": "Judelow Ears", "category": "hat", "imageUrl": "https://textures.lunarclientcdn.com/file/hat" }
                ]
            }
        });
        let parsed = AppearanceResponse::from_json_str(&body.to_string()).unwrap();
        let user = parsed.user.unwrap();
        assert_eq!(user, sample_appearance());
        assert_eq!(user.rank.color_hex.as_deref(), Some("#55FFFF"));
        assert_eq!(user.equipped_badge.as_ref().unwrap().name, "Trophy");
        assert_eq!(user.cosmetics[0].id, 10022);
    }

    #[test]
    fn parses_null_user_and_nullable_fields() {
        let none = AppearanceResponse::from_json_str(r#"{"user": null}"#).unwrap();
        assert!(none.user.is_none());

        let sparse = AppearanceResponse::from_json_str(
            r##"{"user":{"uuid":"abc","username":"P","rank":{"id":"NONE","name":"","colorHex":"#fff"},"logoColorHex":"#fff","lunarPlusColorHex":null,"equippedBadge":null,"cosmetics":[]}}"##,
        )
        .unwrap();
        let user = sparse.user.unwrap();
        assert_eq!(user.lunar_plus_color_hex, None);
        assert_eq!(user.equipped_badge, None);
        assert!(user.cosmetics.is_empty());

        // BOM tolerated; missing keys default.
        let bom = AppearanceResponse::from_json_str("\u{feff}{\"user\":{\"uuid\":\"x\"}}").unwrap();
        assert_eq!(bom.user.unwrap().username, "");
    }

    #[test]
    fn normalize_uuid_formats_and_validates() {
        assert_eq!(
            normalize_uuid("3A870B6C7B9340E7ACB426F566360637").as_deref(),
            Some("3a870b6c-7b93-40e7-acb4-26f566360637")
        );
        assert_eq!(
            normalize_uuid("3a870b6c-7b93-40e7-acb4-26f566360637").as_deref(),
            Some("3a870b6c-7b93-40e7-acb4-26f566360637")
        );
        assert_eq!(normalize_uuid("not-a-uuid"), None);
        assert_eq!(normalize_uuid("3a870b6c-7b93-40e7-acb4-26f56636063z"), None);
        assert_eq!(normalize_uuid(""), None);
        assert_eq!(
            normalize_uuid("3a870b6c7b93-40e7-acb4-26f566360637").is_none(),
            true,
            "dashes must be in the standard positions"
        );
    }

    #[test]
    fn cache_honours_ttl_negative_entries_and_backoff() {
        let mut cache = AppearanceCache::default();
        assert_eq!(cache.lookup_fresh("3a870b6c-7b93-40e7-acb4-26f566360637", 1000), None);
        assert!(cache.is_due("3a870b6c-7b93-40e7-acb4-26f566360637", 1000));

        let user = sample_appearance();
        cache.insert("3A870B6C7B9340E7ACB426F566360637", Some(user.clone()), 1000);
        assert_eq!(
            cache.lookup_fresh("3a870b6c-7b93-40e7-acb4-26f566360637", 1000),
            Some(&Some(user))
        );
        assert!(cache.lookup_fresh("3a870b6c-7b93-40e7-acb4-26f566360637", 1000 + APPEARANCE_TTL_MS - 1).is_some());
        assert!(cache.lookup_fresh("3a870b6c-7b93-40e7-acb4-26f566360637", 1000 + APPEARANCE_TTL_MS).is_none());
        assert!(cache.is_due("3a870b6c-7b93-40e7-acb4-26f566360637", 1000 + APPEARANCE_TTL_MS));

        // Negative cache entry ({"user": null}) is fresh for the same TTL.
        cache.insert("3a870b6c-7b93-40e7-acb4-26f566360637", None, 2000);
        assert_eq!(
            cache.lookup_fresh("3a870b6c-7b93-40e7-acb4-26f566360637", 2500),
            Some(&None)
        );
        assert!(!cache.is_due("3a870b6c-7b93-40e7-acb4-26f566360637", 2500));

        // Rate-limit backoff blocks scheduling; entries stay until TTL.
        cache.set_backoff(5000, "RATE_LIMITED");
        assert!(cache.in_backoff(4999));
        assert!(!cache.in_backoff(5000));
        assert_eq!(cache.next_due(&["3a870b6c-7b93-40e7-acb4-26f566360637".into()], 1000), Vec::<String>::new());
        cache.clear_backoff();
        assert_eq!(
            cache.next_due(
                &[
                    "3A870B6C-7B93-40E7-ACB4-26F566360637".into(),
                    "3a870b6c7b9340e7acb426f566360637".into(),
                ],
                1000
            ),
            Vec::<String>::new(),
            "fresh entry is not due; duplicate forms collapse"
        );
        assert_eq!(
            cache.next_due(&["00000000-0000-0000-0000-000000000000".into()], 1000),
            vec!["00000000-0000-0000-0000-000000000000".to_string()]
        );
    }

    #[test]
    fn cache_round_trips_through_disk() {
        let dir = temp_dir("cache");
        let path = dir.join("appearance-cache.json");
        assert_eq!(AppearanceCache::load_or_default(&path).unwrap(), AppearanceCache::default());

        let mut cache = AppearanceCache::default();
        cache.insert("3a870b6c-7b93-40e7-acb4-26f566360637", Some(sample_appearance()), 1234);
        cache.insert("00000000-0000-0000-0000-000000000000", None, 1234);
        cache.set_backoff(9999, "RATE_LIMITED");
        cache.save(&path).unwrap();
        let loaded = AppearanceCache::load(&path).unwrap();
        assert_eq!(loaded, cache);
        assert!(!dir.join("appearance-cache.json.ojbs-tmp").exists());
        assert_eq!(loaded.entries.len(), 2);
        assert_eq!(loaded.backoff_until_ms, 9999);
        assert_eq!(loaded.last_error.as_deref(), Some("RATE_LIMITED"));

        fs::write(&path, "{ not json").unwrap();
        assert!(AppearanceCache::load(&path).is_err());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn parses_real_catalog_shape_and_keys_by_id() {
        let text = r#"[
            {"id":10022,"name":"Viper Timberline","resource":"lunar:cosmetics/cloaks/viper_timberline.webp","category":"cloak","indexType":"","morph":"","morphDuration":null,"geckolibCosmetic":false,"special":false,"animated":true,"hideOnProfileExternal":false,"colors":["GREEN","WHITE"],"tags":["LOGO"],"releasedAt":"2026-12-17T05:01:50.026Z","compatibilityPreset":null,"scalable":false,"slots":["cloak"]},
            {"id":10021,"name":"Judelow Ears","resource":"lunar:cosmetics/models/gek/hats/judelow_ears/judelow_ears.gek.json","category":"hat","indexType":"NONE","morph":"","morphDuration":null,"geckolibCosmetic":true,"special":false,"animated":true,"hideOnProfileExternal":false,"colors":[],"tags":[],"releasedAt":"2026-12-16T22:08:50.454Z","compatibilityPreset":null,"scalable":false,"slots":["head"]},
            {"id":0,"name":"Invalid"}
        ]"#;
        let catalog = CosmeticCatalog::from_json_str(text).unwrap();
        assert_eq!(catalog.len(), 2, "id 0 is ignored");
        let cloak = catalog.get(10022).unwrap();
        assert_eq!(cloak.category, "cloak");
        assert_eq!(cloak.resource, "lunar:cosmetics/cloaks/viper_timberline.webp");
        assert!(!cloak.geckolib_cosmetic);
        assert!(cloak.animated);
        assert_eq!(cloak.slots, vec!["cloak"]);
        assert_eq!(cloak.resource_kind(), "image");
        let hat = catalog.get(10021).unwrap();
        assert!(hat.geckolib_cosmetic);
        assert_eq!(hat.resource_kind(), "geckolib");
        let counts = catalog.category_counts();
        assert_eq!(counts.get("cloak"), Some(&1));
        assert_eq!(counts.get("hat"), Some(&1));
    }

    #[test]
    fn resource_paths_and_local_asset_resolution() {
        assert_eq!(
            resource_relative_path("lunar:cosmetics/cloaks/x.webp"),
            Some(PathBuf::from("cosmetics").join("cloaks").join("x.webp"))
        );
        assert_eq!(resource_relative_path("lunar:../escape"), None);
        assert_eq!(resource_relative_path("lunar:/abs/path"), Some(PathBuf::from("abs").join("path")));
        assert_eq!(resource_relative_path("lunar:cosmetics//x"), None);
        assert_eq!(resource_relative_path("lunar:cosmetics\\x"), None);
        assert_eq!(resource_relative_path("other:cosmetics/x"), None);
        assert_eq!(resource_relative_path("lunar:"), None);

        let dir = temp_dir("assets");
        let jit = dir.join("jit").join("assets").join("lunar-jit").join("cosmetics").join("cloaks");
        fs::create_dir_all(&jit).unwrap();
        fs::write(jit.join("viper_timberline.webp"), b"webp").unwrap();
        let tex = dir.join("textures").join("assets").join("lunar").join("cosmetics").join("models").join("gek").join("hats").join("j");
        fs::create_dir_all(&tex).unwrap();
        fs::write(tex.join("j.gek.json"), b"{}").unwrap();

        assert_eq!(
            resolve_local_asset(&dir, "lunar:cosmetics/cloaks/viper_timberline.webp"),
            Some(jit.join("viper_timberline.webp"))
        );
        assert_eq!(
            resolve_local_asset(&dir, "lunar:cosmetics/models/gek/hats/j/j.gek.json"),
            Some(tex.join("j.gek.json"))
        );
        assert_eq!(resolve_local_asset(&dir, "lunar:cosmetics/cloaks/missing.webp"), None);
        assert_eq!(resolve_local_asset(&dir, "lunar:../outside"), None);

        let catalog = CosmeticCatalog::from_json_str(
            r#"[
              {"id":10022,"name":"Viper Timberline","resource":"lunar:cosmetics/cloaks/viper_timberline.webp","category":"cloak"},
              {"id":10021,"name":"Judelow Ears","resource":"lunar:cosmetics/models/gek/hats/j/j.gek.json","category":"hat","geckolibCosmetic":true}
            ]"#,
        )
        .unwrap();
        let resolved = resolve_equipped(&catalog, Some(&dir), &sample_appearance());
        assert_eq!(resolved.len(), 2);
        assert_eq!(resolved[0].name, "Viper Timberline");
        assert!(resolved[0].local_asset.as_ref().unwrap().ends_with("viper_timberline.webp"));
        assert_eq!(resolved[1].catalog.as_ref().unwrap().resource_kind(), "geckolib");
        assert!(resolved[1].local_asset.as_ref().unwrap().ends_with("j.gek.json"));

        // Without a lunar root, metadata still resolves.
        let no_local = resolve_equipped(&catalog, None, &sample_appearance());
        assert!(no_local[0].local_asset.is_none());
        assert!(no_local[0].catalog.is_some());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn default_lunar_root_and_catalog_path_shape() {
        let root = Path::new("X:/fake/.lunarclient");
        assert_eq!(
            catalog_path(root),
            root.join("textures").join("assets").join("lunar").join("cosmetics.json")
        );
        let _ = default_lunar_root();
    }

    #[test]
    fn now_ms_is_nonzero() {
        assert!(now_ms() > 1_600_000_000_000);
    }

    #[test]
    fn build_snapshot_resolves_assets_and_marks_stale_and_negative() {
        let dir = temp_dir("snapshot");
        let lunar = dir.join("lunar");
        let asset_dir = lunar
            .join("jit")
            .join("assets")
            .join("lunar-jit")
            .join("cosmetics")
            .join("cloaks");
        fs::create_dir_all(&asset_dir).unwrap();
        let asset = asset_dir.join("viper_timberline.webp");
        fs::write(&asset, b"webp").unwrap();
        let catalog = CosmeticCatalog::from_json_str(
            r#"[{"id":10022,"name":"Viper Timberline","resource":"lunar:cosmetics/cloaks/viper_timberline.webp","category":"cloak"}]"#,
        )
        .unwrap();

        let uuid = "3a870b6c-7b93-40e7-acb4-26f566360637";
        let neg = "00000000-0000-0000-0000-000000000000";
        let mut cache = AppearanceCache::default();
        cache.insert(uuid, Some(sample_appearance()), 1_000);
        cache.insert(neg, None, 1_000);

        let snapshot = build_appearance_snapshot(&cache, &catalog, Some(&lunar), 30_000);
        assert_eq!(snapshot.version, SNAPSHOT_FORMAT_VERSION);
        assert_eq!(snapshot.updated_ms, 30_000);
        assert_eq!(snapshot.lunar_root.as_deref(), Some(lunar.to_string_lossy().as_ref()));
        assert_eq!(snapshot.users.len(), 2);

        let found = &snapshot.users[uuid];
        assert!(found.has_profile);
        assert!(!found.stale);
        assert_eq!(found.uuid, uuid);
        assert_eq!(found.username, "ThatKawaiiSam");
        assert_eq!(found.rank.name, "Developer");
        assert_eq!(found.equipped_badge.as_ref().unwrap().name, "Trophy");
        assert_eq!(found.logo_color_hex, "#55FFFF");
        assert_eq!(found.lunar_plus_color_hex.as_deref(), Some("#FFAA00"));
        assert_eq!(found.cosmetics.len(), 2);
        assert_eq!(found.cosmetics[0].local_asset.as_deref(), Some(asset.as_path()));
        assert!(found.cosmetics[1].local_asset.is_none());
        assert_eq!(found.fetched_ms, 1_000);

        let absent = &snapshot.users[neg];
        assert!(!absent.has_profile);
        assert!(absent.username.is_empty());
        assert!(absent.cosmetics.is_empty());
        assert!(absent.equipped_badge.is_none());
        assert!(!absent.stale);

        // TTL expiry marks both entries stale.
        let later = build_appearance_snapshot(&cache, &catalog, Some(&lunar), 1_000 + APPEARANCE_TTL_MS);
        assert!(later.users[uuid].stale);
        assert!(later.users[neg].stale);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn snapshot_round_trips_with_camel_case_keys_and_atomic_save() {
        let dir = temp_dir("snapshot-io");
        let path = dir.join("nested").join("appearance-resolved.json");
        assert_eq!(AppearanceSnapshot::load_or_default(&path).unwrap(), AppearanceSnapshot::default());

        let cache = AppearanceCache::default();
        let catalog = CosmeticCatalog::default();
        let snapshot = build_appearance_snapshot(&cache, &catalog, None, 4_000);
        snapshot.save(&path).unwrap();
        assert!(!dir.join("nested").join("appearance-resolved.json.ojbs-tmp").exists());
        let text = fs::read_to_string(&path).unwrap();
        assert!(text.contains("\"updatedMs\""));
        assert!(!text.contains("\"updated_ms\""));
        let loaded = AppearanceSnapshot::load(&path).unwrap();
        assert_eq!(loaded, snapshot);

        // camelCase field keys parse with defaults for missing keys.
        let loose = AppearanceSnapshot::load_or_default(&path).unwrap();
        let json = r##"{
            "version": 1,
            "updatedMs": 5000,
            "lunarRoot": null,
            "users": {
                "3a870b6c-7b93-40e7-acb4-26f566360637": {
                    "uuid": "3a870b6c-7b93-40e7-acb4-26f566360637",
                    "username": "P",
                    "rank": { "id": "NONE", "name": "None", "colorHex": null },
                    "equippedBadge": null,
                    "logoColorHex": "#fff",
                    "lunarPlusColorHex": null,
                    "hasProfile": true,
                    "cosmetics": [{
                        "id": 10022,
                        "name": "Viper Timberline",
                        "category": "cloak",
                        "imageUrl": "https://x",
                        "catalog": { "id": 10022, "name": "Viper Timberline", "resource": "lunar:cosmetics/cloaks/viper_timberline.webp", "category": "cloak" },
                        "localAsset": "C:/lunar/jit/assets/lunar-jit/cosmetics/cloaks/viper_timberline.webp"
                    }],
                    "fetchedMs": 4000,
                    "stale": false
                }
            }
        }"##;
        let parsed: AppearanceSnapshot = serde_json::from_str(json).unwrap();
        assert_eq!(parsed.updated_ms, 5000);
        let user = &parsed.users["3a870b6c-7b93-40e7-acb4-26f566360637"];
        assert!(user.has_profile);
        assert_eq!(user.fetched_ms, 4000);
        let cosmetic = &user.cosmetics[0];
        assert_eq!(cosmetic.image_url, "https://x");
        assert_eq!(cosmetic.catalog.as_ref().unwrap().resource_kind(), "image");
        assert!(cosmetic.local_asset.as_ref().unwrap().ends_with("viper_timberline.webp"));
        assert_eq!(loose.version, SNAPSHOT_FORMAT_VERSION);

        // Malformed snapshot is an error, not silently defaulted.
        fs::write(&path, "{not json").unwrap();
        assert!(AppearanceSnapshot::load(&path).is_err());
        let _ = fs::remove_dir_all(&dir);
    }

    // -- metadata parity, filters, sorts and search -----------------------

    /// A handful of real-shaped entries (values copied from the harvested file shape,
    /// not the whole 5,582-entry file).
    fn metadata_entries() -> Vec<CosmeticCatalogEntry> {
        CosmeticCatalog::from_json_str(
            r#"[
              {"id":1,"name":"Alpha Cloak","resource":"lunar:cosmetics/cloaks/alpha.webp","category":"cloak",
               "indexType":"NONE","morph":null,"morphDuration":null,"geckolibCosmetic":false,"special":false,
               "animated":false,"hideOnProfileExternal":false,"colors":["GREEN","WHITE"],"tags":["LOGO"],
               "releasedAt":"2025-01-02T03:04:05.006Z","compatibilityPreset":null,"scalable":false,
               "slots":["cloak"]},
              {"id":2,"name":"Beta Wings","resource":"lunar:cosmetics/models/gek/wings/beta.gek.json","category":"dragon_wings",
               "indexType":"NONE","morph":"sparkle","morphDuration":60,"geckolibCosmetic":true,"special":true,
               "animated":true,"hideOnProfileExternal":true,"colors":["BLUE"],"tags":["AESTHETIC"],
               "releasedAt":"2026-06-01T12:00:00.500Z","compatibilityPreset":"allow_all","scalable":true,
               "slots":["wings"],"item_material":"GOLD"},
              {"id":3,"name":"Gamma Hat","resource":"lunar:cosmetics/hats/gamma.webp","category":"hat",
               "indexType":"hats","morph":"","morphDuration":null,"geckolibCosmetic":false,"special":false,
               "animated":true,"hideOnProfileExternal":false,"colors":["BLACK"],"tags":["ANIMALS"],
               "releasedAt":null,"compatibilityPreset":null,"scalable":false,"slots":["head"]},
              {"id":4,"name":"Delta Cloak","resource":"lunar:cosmetics/cloaks/delta.webp","category":"cloak",
               "indexType":"NONE","morph":null,"morphDuration":null,"geckolibCosmetic":false,"special":false,
               "animated":false,"hideOnProfileExternal":false,"colors":["WHITE"],"tags":["SIMPLE"],
               "releasedAt":"2026-01-01T00:00:00Z","compatibilityPreset":null,"scalable":false,
               "slots":["cloak"]}
            ]"#,
        )
        .unwrap()
        .entries()
        .cloned()
        .collect()
    }

    fn ids_of<'a>(entries: impl IntoIterator<Item = &'a CosmeticCatalogEntry>) -> Vec<i64> {
        entries.into_iter().map(|entry| entry.id).collect()
    }

    #[test]
    fn catalog_metadata_fields_parse_from_real_shape() {
        let entries = metadata_entries();
        let wings = &entries[1];
        assert_eq!(wings.morph.as_deref(), Some("sparkle"));
        assert_eq!(wings.morph_duration, Some(60));
        assert!(wings.has_morph());
        assert!(wings.hide_on_profile_external);
        assert_eq!(wings.compatibility_preset.as_deref(), Some("allow_all"));
        assert_eq!(wings.item_material.as_deref(), Some("GOLD"));
        assert_eq!(
            wings.released_at_ms(),
            parse_iso8601_utc_ms("2026-06-01T12:00:00.500Z")
        );

        let cloak = &entries[0];
        assert_eq!(cloak.morph_duration, None);
        assert!(!cloak.hide_on_profile_external);
        assert_eq!(cloak.compatibility_preset, None);
        assert_eq!(cloak.item_material, None);
        assert!(cloak.released_at.is_some());
        // Empty morph string is "no morph", not a morph named "".
        assert!(!entries[2].has_morph());

        // `item_material` is snake_case in the file; the camelCase alias is accepted too.
        let alias = CosmeticCatalog::from_json_str(r#"[{"id":5,"itemMaterial":"STONE"}]"#).unwrap();
        assert_eq!(alias.get(5).unwrap().item_material.as_deref(), Some("STONE"));
    }

    #[test]
    fn catalog_metadata_fields_default_when_absent() {
        let catalog = CosmeticCatalog::from_json_str(
            r#"[{"id":7,"morphDuration":null,"releasedAt":null,"compatibilityPreset":null,"hideOnProfileExternal":null,"item_material":null}]"#,
        )
        .unwrap();
        let entry = catalog.get(7).unwrap();
        assert_eq!(entry.morph_duration, None);
        assert!(!entry.hide_on_profile_external);
        assert_eq!(entry.released_at, None);
        assert_eq!(entry.released_at_ms(), None);
        assert_eq!(entry.compatibility_preset, None);
        assert_eq!(entry.item_material, None);

        // Even an entry with nothing but an id keeps every metadata default.
        let bare = CosmeticCatalog::from_json_str(r#"[{"id":8}]"#).unwrap();
        let entry = bare.get(8).unwrap();
        assert_eq!(entry, &CosmeticCatalogEntry { id: 8, ..Default::default() });
        assert_eq!(entry.morph_duration, None);
        assert!(!entry.hide_on_profile_external);
        assert_eq!(entry.released_at_ms(), None);
        assert_eq!(entry.compatibility_preset, None);
        assert_eq!(entry.item_material, None);
    }

    #[test]
    fn catalog_metadata_malformed_types_fail_closed() {
        for (tag, text) in [
            ("morph-duration-string", r#"[{"id":1,"morphDuration":"60"}]"#),
            ("morph-duration-negative", r#"[{"id":1,"morphDuration":-1}]"#),
            ("morph-duration-float", r#"[{"id":1,"morphDuration":60.5}]"#),
            ("released-number", r#"[{"id":1,"releasedAt":123}]"#),
            ("hide-string", r#"[{"id":1,"hideOnProfileExternal":"yes"}]"#),
            ("preset-object", r#"[{"id":1,"compatibilityPreset":{}}]"#),
            ("material-array", r#"[{"id":1,"item_material":["GOLD"]}]"#),
        ] {
            assert!(
                CosmeticCatalog::from_json_str(text).is_err(),
                "{tag}: wrong JSON type must fail the parse, not coerce"
            );
        }
    }

    #[test]
    fn released_at_parses_iso8601_utc_and_rejects_garbage() {
        assert_eq!(parse_iso8601_utc_ms("1970-01-01T00:00:00Z"), Some(0));
        assert_eq!(parse_iso8601_utc_ms("2000-01-01T00:00:00Z"), Some(946_684_800_000));
        assert_eq!(
            parse_iso8601_utc_ms("2026-12-17T05:01:50.026Z"),
            Some(1_797_483_710_026)
        );
        assert_eq!(
            parse_iso8601_utc_ms("2026-12-17T05:01:50Z"),
            Some(1_797_483_710_000)
        );
        // Fractional digits are scaled to milliseconds.
        assert_eq!(
            parse_iso8601_utc_ms("2026-12-17T05:01:50.5Z"),
            Some(1_797_483_710_500)
        );
        // Leap day is valid only in a leap year.
        assert!(parse_iso8601_utc_ms("2024-02-29T00:00:00Z").is_some());
        assert_eq!(parse_iso8601_utc_ms("2023-02-29T00:00:00Z"), None);

        for bad in [
            "",
            "not a date",
            "2026-13-01T00:00:00Z",
            "2026-00-01T00:00:00Z",
            "2026-01-32T00:00:00Z",
            "2026-01-01T24:00:00Z",
            "2026-01-01T00:60:00Z",
            "2026-01-01T00:00:60Z",
            "2026-01-01T00:00:00+00:00",
            "2026-01-01T00:00:00",
            "2026/01/01T00:00:00Z",
            "2026-01-01T00:00:00.1234Z",
            "2026-01-01T00:00:00.Z",
            "2026-01-01T00:00:0xZ",
        ] {
            assert_eq!(parse_iso8601_utc_ms(bad), None, "must reject {bad:?}");
        }

        // Bounded: a huge hostile string is rejected without scanning it char by char.
        let huge = "2".repeat(10_000);
        assert_eq!(parse_iso8601_utc_ms(&huge), None);
    }

    #[test]
    fn filters_match_each_metadata_field() {
        let entries = metadata_entries();
        let (alpha, beta, gamma, delta) = (&entries[0], &entries[1], &entries[2], &entries[3]);

        assert!(matches_category(alpha, "CLOAK"));
        assert!(!matches_category(alpha, "hat"));
        assert!(matches_color(alpha, "green"));
        assert!(matches_color(alpha, "White"));
        assert!(!matches_color(beta, "green"));
        assert!(matches_tag(alpha, "logo"));
        assert!(!matches_tag(alpha, "animals"));
        assert!(matches_name(beta, "WINGS"));
        assert!(!matches_name(beta, "cloak"));
        assert!(matches_animated(beta, true));
        assert!(matches_animated(alpha, false));
        assert!(matches_scalable(beta, true));
        assert!(!matches_scalable(alpha, true));
        assert!(matches_morph(beta, true));
        assert!(matches_morph(gamma, false));
        assert!(matches_geckolib(beta, true));
        assert!(!matches_geckolib(alpha, true));

        let owned: BTreeSet<i64> = [2, 3].into_iter().collect();
        let favourites: BTreeSet<i64> = [1].into_iter().collect();
        assert!(matches_owned(beta, &owned));
        assert!(!matches_owned(alpha, &owned));
        assert!(matches_favourite(alpha, &favourites));
        assert!(!matches_favourite(beta, &favourites));

        let from = parse_iso8601_utc_ms("2025-12-31T00:00:00Z");
        let to = parse_iso8601_utc_ms("2026-01-02T00:00:00Z");
        assert!(matches_released_range(alpha, None, None));
        assert!(matches_released_range(beta, from, None));
        assert!(matches_released_range(delta, from, to));
        assert!(!matches_released_range(alpha, from, None));
        // Unknown release time fails closed once a bound is set.
        assert!(!matches_released_range(gamma, from, None));
        assert!(matches_released_range(gamma, None, None));
    }

    #[test]
    fn filter_aggregate_combines_fields_and_user_state() {
        let entries = metadata_entries();
        let owned: BTreeSet<i64> = [1, 2].into_iter().collect();
        let favourites: BTreeSet<i64> = [2].into_iter().collect();
        let state = CosmeticUserState { owned: Some(&owned), favourites: Some(&favourites) };
        let empty = CosmeticUserState::default();
        let ids = |filter: &CosmeticFilter, state: &CosmeticUserState<'_>| {
            ids_of(filter_entries(entries.iter(), filter, state))
        };

        assert!(CosmeticFilter::default().is_empty());
        assert_eq!(ids(&CosmeticFilter::default(), &empty), vec![1, 2, 3, 4]);

        let cloaks_unowned = CosmeticFilter {
            category: Some("cloak".into()),
            owned: Some(false),
            ..Default::default()
        };
        assert!(!cloaks_unowned.is_empty());
        assert_eq!(ids(&cloaks_unowned, &state), vec![4]);

        let favourite_owned = CosmeticFilter {
            owned: Some(true),
            favourite: Some(true),
            ..Default::default()
        };
        assert_eq!(ids(&favourite_owned, &state), vec![2]);

        // Absent state sets behave as empty: owned=true matches nothing, false everything.
        assert_eq!(
            ids(&CosmeticFilter { owned: Some(true), ..Default::default() }, &empty),
            Vec::<i64>::new()
        );
        assert_eq!(
            ids(&CosmeticFilter { owned: Some(false), ..Default::default() }, &empty),
            vec![1, 2, 3, 4]
        );

        let animated_geckolib = CosmeticFilter {
            animated: Some(true),
            geckolib: Some(true),
            ..Default::default()
        };
        assert_eq!(ids(&animated_geckolib, &empty), vec![2]);
    }

    #[test]
    fn sorts_by_id_name_category_and_release_time() {
        let entries = metadata_entries();
        assert_eq!(ids_of(sorted_entries(&entries, CosmeticSort::Id, false).iter()), vec![1, 2, 3, 4]);
        assert_eq!(
            ids_of(sorted_entries(&entries, CosmeticSort::Name, false).iter()),
            vec![1, 2, 4, 3],
            "alpha, beta, delta, gamma - case-insensitive"
        );
        assert_eq!(
            ids_of(sorted_entries(&entries, CosmeticSort::Name, true).iter()),
            vec![3, 4, 2, 1]
        );
        assert_eq!(
            ids_of(sorted_entries(&entries, CosmeticSort::Category, false).iter()),
            vec![1, 4, 2, 3],
            "cloak, cloak, dragon_wings, hat; name breaks the cloak tie"
        );
        // Newest first, unknown release time last.
        assert_eq!(
            ids_of(sorted_entries(&entries, CosmeticSort::ReleasedAt, true).iter()),
            vec![2, 4, 1, 3]
        );
        // Oldest first, unknown release time still last.
        assert_eq!(
            ids_of(sorted_entries(&entries, CosmeticSort::ReleasedAt, false).iter()),
            vec![1, 4, 2, 3]
        );
        assert_eq!(CosmeticSort::parse("NEW"), Some(CosmeticSort::ReleasedAt));
        assert_eq!(CosmeticSort::parse("releasedAt"), Some(CosmeticSort::ReleasedAt));
        assert_eq!(CosmeticSort::parse("alpha"), Some(CosmeticSort::Name));
        assert_eq!(CosmeticSort::parse("nope"), None);
        assert_eq!(CosmeticSort::ReleasedAt.label(), "released");
    }

    #[test]
    fn search_tokenises_and_ranks_like_lunar() {
        let entries = metadata_entries();
        let ids = |query: &str| ids_of(search_entries(&entries, query));

        // Empty query keeps everything in input order.
        assert_eq!(ids(""), vec![1, 2, 3, 4]);
        assert_eq!(ids("   "), vec![1, 2, 3, 4]);

        // Exact substring hits first, in input order; fuzzy tails follow.
        assert_eq!(ids("cloak")[..2], [1, 4]);
        assert_eq!(ids("CLOAK")[..2], [1, 4], "case-insensitive");

        // Separators split tokens: no whole-query substring, both tokens match.
        assert_eq!(ids("alpha-cloak")[0], 1);
        assert_eq!(tokenize_search_query("Alpha-Cloak!"), vec!["alpha", "cloak"]);

        // Prefix and subsequence on words.
        assert_eq!(ids("wings")[0], 2);
        assert_eq!(ids("wng")[0], 2, "wng is a subsequence of wings");
        assert_eq!(ids("bta")[0], 2, "bta is a subsequence of beta");

        // No match is empty, not everything.
        assert!(ids("zzzz").is_empty());
    }

    #[test]
    fn search_is_bounded_on_hostile_input() {
        // A huge query is cut to the token and character caps.
        let tokens = tokenize_search_query(&"a".repeat(10_000));
        assert_eq!(tokens.len(), 1);
        assert_eq!(tokens[0].chars().count(), SEARCH_MAX_TOKEN_CHARS);

        // A huge entry name does not panic and still matches on its first word.
        let entry = CosmeticCatalogEntry {
            id: 1,
            name: format!("alpha {}", "x".repeat(1_000_000)),
            ..Default::default()
        };
        let entries = vec![entry];
        assert_eq!(search_entries(&entries, "alpha").len(), 1);
        assert!(search_entries(&entries, "zzzz").is_empty());
    }
}
