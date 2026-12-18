//! Route A cosmetics client: public Lunar appearance metadata fetch + cache refresh.
//!
//! `GET https://api.lunarclientprod.com/v1/user/{uuid}/appearance` is public (no auth),
//! cached for 60 seconds on Lunar's side and rate-limited per IP (HTTP 429 `RATE_LIMITED`).
//! This crate keeps the HTTP transport separate from the pure cache/refresh logic in
//! [`ojbs_core::cosmetics`] so everything except the single `fetch_outcome` call is
//! unit-testable offline.

pub mod catalog;
pub mod clips;
pub mod compat;
pub mod emote_playback;
pub mod emotes;
pub mod equip;
pub mod item_state;
pub mod settings;
pub mod sprays;
pub mod wardrobe;
pub mod wheel;

pub use catalog::{
    ascii_bounded, catalog_stats, format_query_table, load_catalog_file, query_catalog,
    CatalogError, CatalogQuery, CatalogQueryResult, CatalogRow, CatalogSort, CatalogStats,
    DEFAULT_QUERY_LIMIT,
};
pub use compat::{
    CompatError, CompatSchema, CompatSnapshot, ConflictLimits, ConflictReason, CosmeticProfile,
    HeightOffsetModule, Matcher, RenderType, SlotRule,
};
pub use emotes::{
    emotes_path, EmoteCatalog, EmoteError, EmoteLoadout, EmoteSpec, EquippedEmote, MeshSpec,
    EMOTE_SLOTS,
};
pub use equip::{
    reconcile, EquipOutcome, EquipResult, EquipSelection, EquippedCosmetic, Eviction, OutfitProto,
    Timestamp, UpdateOutfitRequest,
};
pub use item_state::{
    ExpiryState, GifterInfo, ItemStateError, OwnedCosmetic, OwnedCosmeticList,
};
pub use settings::{
    CosmeticSettings, GeneralSettings, RenderFilter, RenderMode, ShowToggles,
};
pub use sprays::{
    badges_path, effective_max_active_sprays, sprays_path, covered_blocks, EquippedSpray,
    SprayCatalog, SprayLoadout, SpraySpec, SPRAY_SLOTS,
};
pub use wheel::{
    LoadoutError, LoadoutOutcome, WheelGeometry, WheelLoadout, WHEEL_SLOTS,
};

use std::ffi::OsStr;
use std::fmt;
use std::path::PathBuf;
use std::time::Duration;

use ojbs_core::cosmetics::{
    build_appearance_snapshot, catalog_path, normalize_uuid, AppearanceCache, AppearanceResponse,
    CosmeticCatalog, CosmeticsUser, APPEARANCE_API_BASE, DEFAULT_BACKOFF_MS,
};

pub const USER_AGENT: &str = concat!("ojbs-cosmetics/", env!("CARGO_PKG_VERSION"));
const HTTP_TIMEOUT_SECS: u64 = 5;

/// Result of one appearance lookup.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FetchOutcome {
    /// Player has a Lunar profile with appearance data.
    Found(Box<CosmeticsUser>),
    /// Player does not exist on Lunar (HTTP 404 or `{"user": null}`).
    NotFound,
    /// HTTP 429 `RATE_LIMITED`; optional delay from `Retry-After` (delta-seconds only).
    RateLimited { retry_after_ms: Option<u64> },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FetchError {
    Transport(String),
    HttpStatus(u16),
    Parse(String),
}

impl fmt::Display for FetchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Transport(e) => write!(f, "transport error: {e}"),
            Self::HttpStatus(code) => write!(f, "unexpected HTTP status {code}"),
            Self::Parse(e) => write!(f, "invalid appearance response: {e}"),
        }
    }
}

impl std::error::Error for FetchError {}

/// `https://api.lunarclientprod.com/v1/user/<canonical-uuid>/appearance`.
pub fn appearance_url(uuid: &str) -> String {
    format!("{APPEARANCE_API_BASE}/v1/user/{uuid}/appearance")
}

/// Parse a 200 response body (`{"user": {...}}` or `{"user": null}`).
pub fn parse_success(body: &str) -> Result<FetchOutcome, FetchError> {
    let parsed =
        AppearanceResponse::from_json_str(body).map_err(|e| FetchError::Parse(e.to_string()))?;
    Ok(match parsed.user {
        Some(user) => FetchOutcome::Found(Box::new(user)),
        None => FetchOutcome::NotFound,
    })
}

/// `Retry-After` delta-seconds → milliseconds. HTTP-date values are ignored (`None`).
pub fn parse_retry_after_ms(value: Option<&str>) -> Option<u64> {
    let raw = value?.trim();
    raw.parse::<u64>().ok().map(|seconds| seconds.saturating_mul(1000))
}

/// Live network fetch for one UUID. Blocking; call from a worker thread, never from the
/// game/render thread.
pub fn fetch_outcome(uuid: &str) -> Result<FetchOutcome, FetchError> {
    let Some(canonical) = normalize_uuid(uuid) else {
        return Err(FetchError::Parse(format!("invalid UUID '{uuid}'")));
    };
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(HTTP_TIMEOUT_SECS))
        .timeout_read(Duration::from_secs(HTTP_TIMEOUT_SECS))
        .timeout_write(Duration::from_secs(HTTP_TIMEOUT_SECS))
        .user_agent(USER_AGENT)
        .build();
    match agent.get(&appearance_url(&canonical)).call() {
        Ok(resp) => {
            let body = resp
                .into_string()
                .map_err(|e| FetchError::Transport(e.to_string()))?;
            parse_success(&body)
        }
        Err(ureq::Error::Status(404, _)) => Ok(FetchOutcome::NotFound),
        Err(ureq::Error::Status(429, resp)) => Ok(FetchOutcome::RateLimited {
            retry_after_ms: parse_retry_after_ms(resp.header("Retry-After")),
        }),
        Err(ureq::Error::Status(code, _)) => Err(FetchError::HttpStatus(code)),
        Err(ureq::Error::Transport(t)) => Err(FetchError::Transport(t.to_string())),
    }
}

/// Outcome of a refresh attempt for one UUID, respecting cache TTL and rate-limit backoff.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RefreshResult {
    /// Already fresh in cache; no request made.
    Fresh,
    /// Fetched and got appearance data.
    FetchedFound,
    /// Fetched and the API says there is no Lunar user for this UUID.
    FetchedNotFound,
    /// Skipped because a rate-limit backoff window is active (or just triggered).
    Backoff,
    /// Transport/parse error; cache untouched apart from `last_error`.
    Failed(String),
}

impl RefreshResult {
    pub fn label(&self) -> &'static str {
        match self {
            Self::Fresh => "fresh",
            Self::FetchedFound => "fetched",
            Self::FetchedNotFound => "no-lunar-user",
            Self::Backoff => "backoff",
            Self::Failed(_) => "failed",
        }
    }
}

/// Refresh a single UUID in `cache` at `now_ms` using `fetch` (injectable for tests).
pub fn refresh_one(
    cache: &mut AppearanceCache,
    uuid: &str,
    now_ms: u64,
    fetch: &mut dyn FnMut(&str) -> Result<FetchOutcome, FetchError>,
) -> RefreshResult {
    let Some(key) = normalize_uuid(uuid) else {
        return RefreshResult::Failed(format!("invalid UUID '{uuid}'"));
    };
    if cache.lookup_fresh(&key, now_ms).is_some() {
        return RefreshResult::Fresh;
    }
    if cache.in_backoff(now_ms) {
        return RefreshResult::Backoff;
    }
    match fetch(&key) {
        Ok(FetchOutcome::Found(user)) => {
            cache.clear_backoff();
            cache.insert(&key, Some(*user), now_ms);
            RefreshResult::FetchedFound
        }
        Ok(FetchOutcome::NotFound) => {
            cache.clear_backoff();
            cache.insert(&key, None, now_ms);
            RefreshResult::FetchedNotFound
        }
        Ok(FetchOutcome::RateLimited { retry_after_ms }) => {
            let wait = retry_after_ms.unwrap_or(DEFAULT_BACKOFF_MS).max(1000);
            cache.set_backoff(now_ms.saturating_add(wait), "RATE_LIMITED");
            RefreshResult::Backoff
        }
        Err(e) => {
            let message = e.to_string();
            cache.last_error = Some(message.clone());
            RefreshResult::Failed(message)
        }
    }
}

/// Summary of a batch refresh (used by the CLI and future in-game worker).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RefreshSummary {
    pub results: Vec<(String, RefreshResult)>,
    pub requests: usize,
    pub rate_limited: bool,
}

/// Refresh up to `max_requests` due UUIDs, stopping the batch when rate-limited.
pub fn refresh_many(
    cache: &mut AppearanceCache,
    uuids: &[String],
    now_ms: u64,
    max_requests: usize,
    fetch: &mut dyn FnMut(&str) -> Result<FetchOutcome, FetchError>,
) -> RefreshSummary {
    let mut summary = RefreshSummary::default();
    if cache.in_backoff(now_ms) {
        for raw in uuids {
            if let Some(key) = normalize_uuid(raw) {
                summary.results.push((key, RefreshResult::Backoff));
            }
        }
        summary.rate_limited = true;
        return summary;
    }
    let mut seen: Vec<String> = Vec::new();
    for raw in uuids {
        let Some(key) = normalize_uuid(raw) else {
            summary
                .results
                .push((raw.clone(), RefreshResult::Failed("invalid UUID".into())));
            continue;
        };
        if seen.contains(&key) {
            continue;
        }
        seen.push(key.clone());
        let fresh = cache.lookup_fresh(&key, now_ms).is_some();
        if !fresh && summary.requests >= max_requests {
            summary.results.push((key, RefreshResult::Backoff));
            continue;
        }
        if !fresh {
            summary.requests += 1;
        }
        let result = refresh_one(cache, &key, now_ms, fetch);
        if matches!(result, RefreshResult::Backoff) {
            summary.rate_limited = true;
            summary.results.push((key, result));
            // Stop issuing requests once a 429 landed; remaining entries are reported as backoff.
            continue;
        }
        summary.results.push((key, result));
    }
    summary
}

/// Maximum network requests issued per worker refresh tick.
pub const MAX_REFRESH_REQUESTS: usize = 4;

/// `%APPDATA%\ojbs\appearance-cache.json` derived from an explicit `APPDATA` value.
pub fn default_cache_path_in(appdata: Option<&OsStr>) -> Option<PathBuf> {
    let base = appdata?;
    if base.is_empty() {
        return None;
    }
    Some(PathBuf::from(base).join("ojbs").join("appearance-cache.json"))
}

/// `%APPDATA%\ojbs\appearance-resolved.json` derived from an explicit `APPDATA` value.
pub fn default_snapshot_path_in(appdata: Option<&OsStr>) -> Option<PathBuf> {
    let base = appdata?;
    if base.is_empty() {
        return None;
    }
    Some(PathBuf::from(base).join("ojbs").join("appearance-resolved.json"))
}

/// `%APPDATA%\ojbs\appearance-cache.json`.
pub fn default_cache_path() -> Option<PathBuf> {
    default_cache_path_in(std::env::var_os("APPDATA").as_deref())
}

/// `%APPDATA%\ojbs\appearance-resolved.json`.
pub fn default_snapshot_path() -> Option<PathBuf> {
    default_snapshot_path_in(std::env::var_os("APPDATA").as_deref())
}

/// Per-cycle result of [`AppearanceRefresher::process`], carrying everything the agent
/// worker needs to decide whether to log.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CycleReport {
    /// First cycle after the worker loaded its state (always writes the snapshot).
    pub first_run: bool,
    /// Cache contents (entries, backoff, last_error) changed this cycle.
    pub changed: bool,
    pub requests: usize,
    pub fetched_found: usize,
    pub fetched_not_found: usize,
    pub fresh: usize,
    pub backoff: usize,
    /// True on the cycle where a backoff window was first entered (not on every later skip).
    pub backoff_started: bool,
    pub failed: usize,
    pub rate_limited: bool,
    pub cache_saved: bool,
    pub snapshot_saved: bool,
    pub users: usize,
    pub last_error: Option<String>,
    pub cache_write_error: Option<String>,
    pub snapshot_write_error: Option<String>,
}

impl CycleReport {
    /// True when the worker should emit a log line (no 1 Hz spam when nothing happened;
    /// an ongoing backoff window is only reported on the cycle it starts).
    pub fn should_log(&self) -> bool {
        self.first_run
            || self.changed
            || self.fetched_found > 0
            || self.fetched_not_found > 0
            || self.backoff_started
            || self.failed > 0
            || self.cache_write_error.is_some()
            || self.snapshot_write_error.is_some()
    }

    /// Single-line dry summary for the agent stderr log.
    pub fn log_line(&self) -> String {
        let mut line = format!(
            "first_run={} changed={} requests={} fetched={} no_user={} fresh={} backoff={} failed={} users={} snapshot_saved={}",
            self.first_run,
            self.changed,
            self.requests,
            self.fetched_found,
            self.fetched_not_found,
            self.fresh,
            self.backoff,
            self.failed,
            self.users,
            self.snapshot_saved
        );
        if self.rate_limited {
            line.push_str(" rate_limited=true");
        }
        if let Some(err) = &self.cache_write_error {
            line.push_str(&format!(" cache_write_error={err:?}"));
        }
        if let Some(err) = &self.snapshot_write_error {
            line.push_str(&format!(" snapshot_write_error={err:?}"));
        }
        if let Some(err) = &self.last_error {
            line.push_str(&format!(" last_error={err:?}"));
        }
        line
    }
}

/// Off-thread appearance refresh worker state: owns the loaded [`AppearanceCache`] and the
/// [`CosmeticCatalog`], refreshes due UUIDs, persists the cache and writes the resolved
/// snapshot. All fetch work is injected (`fetch`), so this is unit-testable offline.
pub struct AppearanceRefresher {
    cache_path: PathBuf,
    snapshot_path: PathBuf,
    lunar_root: Option<PathBuf>,
    cache: AppearanceCache,
    catalog: CosmeticCatalog,
    catalog_present: bool,
    cache_corrupt_error: Option<String>,
    catalog_error: Option<String>,
    first_cycle: bool,
}

impl AppearanceRefresher {
    /// Load the cache (`load_or_default`; corrupt files are reported and start empty) and the
    /// local Lunar catalogue once (missing catalogue keeps refreshing metadata only).
    pub fn load(
        cache_path: PathBuf,
        snapshot_path: PathBuf,
        lunar_root: Option<PathBuf>,
    ) -> Self {
        let (cache, cache_corrupt_error) = match AppearanceCache::load_or_default(&cache_path) {
            Ok(cache) => (cache, None),
            Err(e) => (
                AppearanceCache::default(),
                Some(format!("{}: {e}", cache_path.display())),
            ),
        };
        let (catalog, catalog_present, catalog_error) = match &lunar_root {
            Some(root) => {
                let path = catalog_path(root);
                if !path.is_file() {
                    (
                        CosmeticCatalog::default(),
                        false,
                        Some(format!("catalogue not found at {}", path.display())),
                    )
                } else {
                    match CosmeticCatalog::load(&path) {
                        Ok(catalog) => (catalog, true, None),
                        Err(e) => (
                            CosmeticCatalog::default(),
                            false,
                            Some(format!("catalogue {} unreadable: {e}", path.display())),
                        ),
                    }
                }
            }
            None => (
                CosmeticCatalog::default(),
                false,
                Some("no Lunar install root (USERPROFILE/HOME unset)".to_string()),
            ),
        };
        Self {
            cache_path,
            snapshot_path,
            lunar_root,
            cache,
            catalog,
            catalog_present,
            cache_corrupt_error,
            catalog_error,
            first_cycle: true,
        }
    }

    pub fn cache(&self) -> &AppearanceCache {
        &self.cache
    }

    pub fn catalog(&self) -> &CosmeticCatalog {
        &self.catalog
    }

    pub fn catalog_present(&self) -> bool {
        self.catalog_present
    }

    pub fn cache_corrupt_error(&self) -> Option<&str> {
        self.cache_corrupt_error.as_deref()
    }

    pub fn catalog_error(&self) -> Option<&str> {
        self.catalog_error.as_deref()
    }

    /// Refresh `uuids` at `now_ms` (at most `max_requests` network calls), save the cache when
    /// it changed, and write the resolved snapshot on the first cycle or after a change.
    pub fn process(
        &mut self,
        uuids: &[String],
        now_ms: u64,
        max_requests: usize,
        fetch: &mut dyn FnMut(&str) -> Result<FetchOutcome, FetchError>,
    ) -> CycleReport {
        let first_run = std::mem::replace(&mut self.first_cycle, false);
        let before = self.cache.clone();
        let was_in_backoff = before.in_backoff(now_ms);
        let summary = refresh_many(&mut self.cache, uuids, now_ms, max_requests, fetch);
        let changed = self.cache != before;

        let mut report = CycleReport {
            first_run,
            changed,
            requests: summary.requests,
            rate_limited: summary.rate_limited,
            ..Default::default()
        };
        for (_, result) in &summary.results {
            match result {
                RefreshResult::Fresh => report.fresh += 1,
                RefreshResult::FetchedFound => report.fetched_found += 1,
                RefreshResult::FetchedNotFound => report.fetched_not_found += 1,
                RefreshResult::Backoff => report.backoff += 1,
                RefreshResult::Failed(_) => report.failed += 1,
            }
        }
        report.backoff_started = report.backoff > 0 && !was_in_backoff;
        if report.failed > 0 || report.backoff > 0 || report.rate_limited {
            report.last_error = self.cache.last_error.clone();
        }

        if changed {
            match self.cache.save(&self.cache_path) {
                Ok(()) => report.cache_saved = true,
                Err(e) => report.cache_write_error = Some(e.to_string()),
            }
        }

        let snapshot = build_appearance_snapshot(
            &self.cache,
            &self.catalog,
            self.lunar_root.as_deref(),
            now_ms,
        );
        report.users = snapshot.users.len();
        if first_run || changed {
            match snapshot.save(&self.snapshot_path) {
                Ok(()) => report.snapshot_saved = true,
                Err(e) => report.snapshot_write_error = Some(e.to_string()),
            }
        }
        report
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;
    use ojbs_core::cosmetics::{AppearanceSnapshot, EquippedCosmeticRef};

    const UUID: &str = "3a870b6c-7b93-40e7-acb4-26f566360637";
    const UUID32: &str = "3a870b6c7b9340e7acb426f566360637";
    const OTHER: &str = "00000000-0000-0000-0000-000000000000";

    fn user(uuid: &str) -> CosmeticsUser {
        CosmeticsUser {
            uuid: uuid.into(),
            username: "Tester".into(),
            cosmetics: vec![EquippedCosmeticRef {
                id: 10022,
                name: "Viper Timberline".into(),
                category: "cloak".into(),
                image_url: String::new(),
            }],
            ..Default::default()
        }
    }

    #[test]
    fn url_and_parsing_helpers() {
        assert_eq!(
            appearance_url(UUID),
            "https://api.lunarclientprod.com/v1/user/3a870b6c-7b93-40e7-acb4-26f566360637/appearance"
        );
        assert_eq!(parse_retry_after_ms(Some("12")), Some(12_000));
        assert_eq!(parse_retry_after_ms(Some(" 3 ")), Some(3_000));
        assert_eq!(parse_retry_after_ms(Some("Wed, 21 Oct 2015 07:28:00 GMT")), None);
        assert_eq!(parse_retry_after_ms(None), None);

        let found = parse_success(&format!(
            r##"{{"user":{{"uuid":"{UUID}","username":"Tester","rank":{{"id":"NONE","name":"","colorHex":"#fff"}},"logoColorHex":"#fff","lunarPlusColorHex":null,"equippedBadge":null,"cosmetics":[{{"id":10022,"name":"Viper Timberline","category":"cloak","imageUrl":"https://x"}}]}}}}"##
        ))
        .unwrap();
        match found {
            FetchOutcome::Found(user) => {
                assert_eq!(user.uuid, UUID);
                assert_eq!(user.cosmetics[0].id, 10022);
            }
            other => panic!("expected Found, got {other:?}"),
        }
        assert_eq!(parse_success(r#"{"user":null}"#).unwrap(), FetchOutcome::NotFound);
        assert!(matches!(parse_success("not json"), Err(FetchError::Parse(_))));
    }

    #[test]
    fn refresh_fetches_then_serves_fresh_cache_without_calling_again() {
        let mut cache = AppearanceCache::default();
        let calls = std::cell::Cell::new(0u32);
        let mut fetch = |u: &str| {
            calls.set(calls.get() + 1);
            assert_eq!(u, UUID);
            Ok(FetchOutcome::Found(Box::new(user(u))))
        };
        assert_eq!(refresh_one(&mut cache, UUID32, 1000, &mut fetch), RefreshResult::FetchedFound);
        assert_eq!(calls.get(), 1);
        assert_eq!(cache.lookup_fresh(UUID, 1000), Some(&Some(user(UUID))));
        assert_eq!(refresh_one(&mut cache, UUID, 1000 + 59_999, &mut fetch), RefreshResult::Fresh);
        assert_eq!(calls.get(), 1, "fresh cache must not hit the network");
        assert_eq!(refresh_one(&mut cache, UUID, 1000 + 60_000, &mut fetch), RefreshResult::FetchedFound);
        assert_eq!(calls.get(), 2, "TTL expiry refetches");
    }

    #[test]
    fn refresh_negative_cache_and_invalid_uuid() {
        let mut cache = AppearanceCache::default();
        let calls = std::cell::Cell::new(0u32);
        let mut fetch = |_u: &str| {
            calls.set(calls.get() + 1);
            Ok(FetchOutcome::NotFound)
        };
        assert_eq!(refresh_one(&mut cache, UUID, 500, &mut fetch), RefreshResult::FetchedNotFound);
        assert_eq!(cache.lookup_fresh(UUID, 500), Some(&None));
        assert_eq!(refresh_one(&mut cache, UUID, 600, &mut fetch), RefreshResult::Fresh);
        assert_eq!(calls.get(), 1);

        assert!(matches!(
            refresh_one(&mut cache, "nope", 500, &mut fetch),
            RefreshResult::Failed(_)
        ));
        assert_eq!(calls.get(), 1);
    }

    #[test]
    fn rate_limit_sets_backoff_and_blocks_further_requests() {
        let mut cache = AppearanceCache::default();
        let calls = std::cell::Cell::new(0u32);
        let mut fetch = |_u: &str| {
            calls.set(calls.get() + 1);
            Ok(FetchOutcome::RateLimited { retry_after_ms: Some(5_000) })
        };
        assert_eq!(refresh_one(&mut cache, UUID, 1_000, &mut fetch), RefreshResult::Backoff);
        assert_eq!(calls.get(), 1);
        assert_eq!(cache.backoff_until_ms, 6_000);
        assert_eq!(cache.last_error.as_deref(), Some("RATE_LIMITED"));
        assert_eq!(refresh_one(&mut cache, OTHER, 2_000, &mut fetch), RefreshResult::Backoff);
        assert_eq!(calls.get(), 1, "backoff blocks network");
        assert_eq!(refresh_one(&mut cache, UUID, 6_000, &mut fetch), RefreshResult::Backoff);
        assert_eq!(calls.get(), 2, "backoff expired at 6000");

        // No Retry-After → default backoff.
        let mut cache = AppearanceCache::default();
        let mut fetch = |_u: &str| Ok(FetchOutcome::RateLimited { retry_after_ms: None });
        assert_eq!(refresh_one(&mut cache, UUID, 10_000, &mut fetch), RefreshResult::Backoff);
        assert_eq!(cache.backoff_until_ms, 10_000 + DEFAULT_BACKOFF_MS);
    }

    #[test]
    fn transport_failure_keeps_cache_and_records_error() {
        let mut cache = AppearanceCache::default();
        let mut fetch = |_u: &str| Err(FetchError::Transport("offline".into()));
        match refresh_one(&mut cache, UUID, 1000, &mut fetch) {
            RefreshResult::Failed(msg) => assert!(msg.contains("offline")),
            other => panic!("expected Failed, got {other:?}"),
        }
        assert!(cache.entries.is_empty());
        assert!(cache.last_error.as_deref().unwrap().contains("offline"));
        assert!(!cache.in_backoff(1000));
    }

    #[test]
    fn refresh_many_batches_dedupes_and_stops_on_rate_limit() {
        let mut cache = AppearanceCache::default();
        let calls = std::cell::RefCell::new(Vec::<String>::new());
        let mut fetch = |u: &str| {
            calls.borrow_mut().push(u.to_string());
            if u == UUID {
                Ok(FetchOutcome::Found(Box::new(user(u))))
            } else {
                Ok(FetchOutcome::RateLimited { retry_after_ms: Some(2_000) })
            }
        };
        let uuids = vec![UUID32.to_string(), UUID.to_string(), OTHER.to_string()];
        let summary = refresh_many(&mut cache, &uuids, 1_000, 10, &mut fetch);
        assert_eq!(summary.requests, 2);
        assert!(summary.rate_limited);
        assert_eq!(*calls.borrow(), vec![UUID.to_string(), OTHER.to_string()]);
        assert_eq!(summary.results[0].1, RefreshResult::FetchedFound);
        assert_eq!(summary.results[1].1, RefreshResult::Backoff);

        // Subsequent batch is fully blocked.
        let before = calls.borrow().len();
        let summary = refresh_many(&mut cache, &[OTHER.to_string()], 1_500, 10, &mut fetch);
        assert!(summary.rate_limited);
        assert_eq!(calls.borrow().len(), before);
        assert_eq!(summary.results[0].1, RefreshResult::Backoff);
    }

    #[test]
    fn refresh_many_respects_max_requests() {
        let mut cache = AppearanceCache::default();
        let count = std::cell::Cell::new(0u32);
        let mut fetch = |u: &str| {
            count.set(count.get() + 1);
            Ok(FetchOutcome::Found(Box::new(user(u))))
        };
        let uuids: Vec<String> = (0..3)
            .map(|i| format!("0000000{i}-0000-0000-0000-000000000000"))
            .collect();
        let summary = refresh_many(&mut cache, &uuids, 100, 2, &mut fetch);
        assert_eq!(count.get(), 2);
        assert_eq!(summary.requests, 2);
        assert_eq!(summary.results.len(), 3);
        assert_eq!(summary.results[2].1, RefreshResult::Backoff);
    }

    #[test]
    fn cache_file_round_trip_with_refresh() {
        let dir = std::env::temp_dir().join(format!("ojbs-cosmetics-cli-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("appearance-cache.json");
        let mut cache = AppearanceCache::load_or_default(&path).unwrap();
        let mut fetch = |u: &str| Ok(FetchOutcome::Found(Box::new(user(u))));
        refresh_one(&mut cache, UUID, 1000, &mut fetch);
        cache.save(&path).unwrap();
        let loaded = AppearanceCache::load(&path).unwrap();
        assert_eq!(loaded.entries[UUID].appearance.as_ref().unwrap().uuid, UUID);
        assert!(default_cache_path().is_none() || default_cache_path().unwrap().ends_with("appearance-cache.json"));
        assert!(default_snapshot_path().is_none() || default_snapshot_path().unwrap().ends_with("appearance-resolved.json"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn default_paths_derive_from_appdata() {
        assert_eq!(default_cache_path_in(None), None);
        assert_eq!(default_snapshot_path_in(Some(OsStr::new(""))), None);
        let cache = default_cache_path_in(Some(OsStr::new("C:/Users/x/AppData/Roaming"))).unwrap();
        assert_eq!(cache, PathBuf::from("C:/Users/x/AppData/Roaming/ojbs/appearance-cache.json"));
        let snap = default_snapshot_path_in(Some(OsStr::new("C:/Users/x/AppData/Roaming"))).unwrap();
        assert_eq!(snap, PathBuf::from("C:/Users/x/AppData/Roaming/ojbs/appearance-resolved.json"));
    }

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("ojbs-cosmetics-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn fake_lunar_root(dir: &Path) -> PathBuf {
        let root = dir.join("lunar");
        let catalog_dir = root.join("textures").join("assets").join("lunar");
        std::fs::create_dir_all(&catalog_dir).unwrap();
        std::fs::write(
            catalog_dir.join("cosmetics.json"),
            r#"[{"id":10022,"name":"Viper Timberline","resource":"lunar:cosmetics/cloaks/viper_timberline.webp","category":"cloak"}]"#,
        )
        .unwrap();
        let asset_dir = root
            .join("jit")
            .join("assets")
            .join("lunar-jit")
            .join("cosmetics")
            .join("cloaks");
        std::fs::create_dir_all(&asset_dir).unwrap();
        std::fs::write(asset_dir.join("viper_timberline.webp"), b"webp").unwrap();
        root
    }

    #[test]
    fn refresher_first_cycle_writes_snapshot_from_fresh_cache_without_network() {
        let dir = temp_dir("refresher-first");
        let cache_path = dir.join("cache.json");
        let snapshot_path = dir.join("resolved.json");
        let lunar = fake_lunar_root(&dir);

        // Pre-populated fresh cache, including one negative entry.
        let mut cache = AppearanceCache::default();
        cache.insert(UUID, Some(user(UUID)), 1_000);
        cache.insert(OTHER, None, 1_000);
        cache.save(&cache_path).unwrap();

        let mut refresher = AppearanceRefresher::load(
            cache_path.clone(),
            snapshot_path.clone(),
            Some(lunar.clone()),
        );
        assert!(refresher.catalog_present());
        assert!(refresher.cache_corrupt_error().is_none());
        assert!(refresher.catalog_error().is_none());

        let calls = std::cell::Cell::new(0u32);
        let mut fetch = |_u: &str| {
            calls.set(calls.get() + 1);
            Err(FetchError::Transport("network must not be called".into()))
        };
        let report = refresher.process(&[UUID.to_string(), OTHER.to_string()], 2_000, 4, &mut fetch);
        assert_eq!(calls.get(), 0, "fresh entries make no network call");
        assert!(report.first_run);
        assert!(!report.changed);
        assert_eq!(report.requests, 0);
        assert_eq!(report.fresh, 2);
        assert_eq!(report.users, 2);
        assert!(report.snapshot_saved);
        assert!(!report.cache_saved);
        assert!(report.should_log());
        assert!(report.log_line().contains("first_run=true"));

        let snapshot = AppearanceSnapshot::load(&snapshot_path).unwrap();
        assert_eq!(snapshot.updated_ms, 2_000);
        assert_eq!(snapshot.lunar_root.as_deref(), Some(lunar.to_string_lossy().as_ref()));
        let resolved = &snapshot.users[UUID];
        assert!(resolved.has_profile);
        assert_eq!(resolved.username, "Tester");
        assert_eq!(resolved.cosmetics[0].id, 10022);
        assert!(resolved.cosmetics[0]
            .local_asset
            .as_ref()
            .unwrap()
            .ends_with("viper_timberline.webp"));
        assert!(!snapshot.users[OTHER].has_profile);

        // Second identical cycle: no change, no snapshot rewrite, no log.
        std::fs::remove_file(&snapshot_path).unwrap();
        let report = refresher.process(&[UUID.to_string(), OTHER.to_string()], 3_000, 4, &mut fetch);
        assert!(!report.first_run && !report.changed);
        assert!(!report.snapshot_saved);
        assert!(!report.should_log());
        assert!(!snapshot_path.exists(), "snapshot is only written on first run or change");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn refresher_fetches_stale_entry_saves_cache_and_snapshot() {
        let dir = temp_dir("refresher-stale");
        let cache_path = dir.join("cache.json");
        let snapshot_path = dir.join("resolved.json");
        let refresher = AppearanceRefresher::load(cache_path.clone(), snapshot_path.clone(), None);
        assert!(!refresher.catalog_present());
        assert!(refresher.catalog_error().is_some());

        // Stale cache entry (fetched at 0, now far past TTL) triggers one fetch.
        let mut cache = AppearanceCache::default();
        cache.insert(UUID, Some(user(UUID)), 1);
        cache.save(&cache_path).unwrap();
        let mut refresher = AppearanceRefresher::load(cache_path.clone(), snapshot_path.clone(), None);
        let mut fetch = |u: &str| Ok(FetchOutcome::Found(Box::new(user(u))));
        let report = refresher.process(&[UUID.to_string()], 100_000, 4, &mut fetch);
        assert!(report.changed && report.cache_saved && report.snapshot_saved);
        assert_eq!(report.requests, 1);
        assert_eq!(report.fetched_found, 1);
        assert!(report.should_log());
        let saved = AppearanceCache::load(&cache_path).unwrap();
        assert_eq!(saved.entries[UUID].fetched_ms, 100_000);
        let snapshot = AppearanceSnapshot::load(&snapshot_path).unwrap();
        assert_eq!(snapshot.users[UUID].fetched_ms, 100_000);
        assert!(!snapshot.users[UUID].stale);
        assert!(snapshot.users[UUID].cosmetics[0].catalog.is_none(), "missing catalogue: metadata only");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn refresher_backoff_persists_once_and_does_not_spam_writes() {
        let dir = temp_dir("refresher-backoff");
        let cache_path = dir.join("cache.json");
        let snapshot_path = dir.join("resolved.json");
        let mut refresher = AppearanceRefresher::load(cache_path.clone(), snapshot_path.clone(), None);
        let mut fetch = |_u: &str| Ok(FetchOutcome::RateLimited { retry_after_ms: Some(5_000) });
        let report = refresher.process(&[UUID.to_string()], 1_000, 4, &mut fetch);
        assert!(report.changed);
        assert_eq!(report.backoff, 1);
        assert!(report.rate_limited);
        assert!(report.cache_saved && report.snapshot_saved);
        assert_eq!(report.last_error.as_deref(), Some("RATE_LIMITED"));
        let saved = AppearanceCache::load(&cache_path).unwrap();
        assert_eq!(saved.backoff_until_ms, 6_000);

        // During backoff: all results are Backoff, cache unchanged, no save, no log.
        let calls = std::cell::Cell::new(0u32);
        let mut fetch = |_u: &str| {
            calls.set(calls.get() + 1);
            Ok(FetchOutcome::NotFound)
        };
        let report = refresher.process(&[UUID.to_string()], 2_000, 4, &mut fetch);
        assert_eq!(calls.get(), 0);
        assert!(!report.changed);
        assert!(!report.cache_saved && !report.snapshot_saved);
        assert_eq!(report.backoff, 1);
        assert!(!report.backoff_started);
        assert!(!report.should_log(), "ongoing backoff is not re-logged every second");
        assert_eq!(updated_snapshot_ms(&snapshot_path), 1_000, "snapshot not rewritten during backoff");

        // Backoff expiry allows a fetch again.
        let mut fetch = |_u: &str| Ok(FetchOutcome::NotFound);
        let report = refresher.process(&[UUID.to_string()], 6_000, 4, &mut fetch);
        assert!(report.changed && report.cache_saved && report.snapshot_saved);
        assert_eq!(report.fetched_not_found, 1);
        let snapshot = AppearanceSnapshot::load(&snapshot_path).unwrap();
        assert_eq!(snapshot.updated_ms, 6_000);
        assert!(!snapshot.users[UUID].has_profile);
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn updated_snapshot_ms(path: &Path) -> u64 {
        AppearanceSnapshot::load(path).map(|s| s.updated_ms).unwrap_or(0)
    }

    #[test]
    fn refresher_handles_corrupt_cache_and_failed_fetches() {
        let dir = temp_dir("refresher-corrupt");
        let cache_path = dir.join("cache.json");
        let snapshot_path = dir.join("resolved.json");
        std::fs::write(&cache_path, "{ not json").unwrap();
        let mut refresher = AppearanceRefresher::load(cache_path.clone(), snapshot_path.clone(), None);
        assert!(refresher.cache_corrupt_error().is_some());
        assert!(refresher.cache().entries.is_empty());

        let mut fetch = |_u: &str| Err(FetchError::Transport("offline".into()));
        let report = refresher.process(&[UUID.to_string()], 1_000, 4, &mut fetch);
        assert!(report.first_run);
        assert_eq!(report.failed, 1);
        assert!(report.last_error.as_deref().unwrap().contains("offline"));
        assert!(report.should_log());
        // Failed fetch records last_error (cache dirty) and replaces the corrupt file; the
        // first-run snapshot is written with zero users.
        assert!(report.changed && report.cache_saved && report.snapshot_saved);
        assert_eq!(updated_snapshot_ms(&snapshot_path), 1_000);
        assert_eq!(AppearanceSnapshot::load(&snapshot_path).unwrap().users.len(), 0);
        let saved = AppearanceCache::load(&cache_path).unwrap();
        assert!(saved.entries.is_empty());
        assert!(saved.last_error.as_deref().unwrap().contains("offline"));

        // A successful negative fetch records the entry.
        let mut fetch = |_u: &str| Ok(FetchOutcome::NotFound);
        let report = refresher.process(&[UUID.to_string()], 2_000, 4, &mut fetch);
        assert!(report.changed && report.cache_saved && report.snapshot_saved);
        let saved = AppearanceCache::load(&cache_path).unwrap();
        assert_eq!(saved.entries.len(), 1);
        assert!(saved.entries[UUID].appearance.is_none());
        assert!(
            saved.last_error.as_deref().unwrap().contains("offline"),
            "last_error persists until the next successful fetch"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
