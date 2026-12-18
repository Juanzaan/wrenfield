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

use std::collections::BTreeMap;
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
    pub geckolib_cosmetic: bool,
    pub special: bool,
    pub animated: bool,
    pub colors: Vec<String>,
    pub tags: Vec<String>,
    pub slots: Vec<String>,
    pub scalable: bool,
}

impl CosmeticCatalogEntry {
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
}
