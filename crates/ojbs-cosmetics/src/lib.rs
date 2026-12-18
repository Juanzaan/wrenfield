//! Route A cosmetics client: public Lunar appearance metadata fetch + cache refresh.
//!
//! `GET https://api.lunarclientprod.com/v1/user/{uuid}/appearance` is public (no auth),
//! cached for 60 seconds on Lunar's side and rate-limited per IP (HTTP 429 `RATE_LIMITED`).
//! This crate keeps the HTTP transport separate from the pure cache/refresh logic in
//! [`ojbs_core::cosmetics`] so everything except the single `fetch_outcome` call is
//! unit-testable offline.

use std::fmt;
use std::path::PathBuf;
use std::time::Duration;

use ojbs_core::cosmetics::{
    normalize_uuid, AppearanceCache, AppearanceResponse, CosmeticsUser, APPEARANCE_API_BASE,
    DEFAULT_BACKOFF_MS,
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

/// `%APPDATA%\ojbs\appearance-cache.json`.
pub fn default_cache_path() -> Option<PathBuf> {
    let base = std::env::var_os("APPDATA")?;
    if base.is_empty() {
        return None;
    }
    Some(PathBuf::from(base).join("ojbs").join("appearance-cache.json"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use ojbs_core::cosmetics::EquippedCosmeticRef;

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
        let _ = std::fs::remove_dir_all(&dir);
    }
}
