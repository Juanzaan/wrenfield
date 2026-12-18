//! Account resolution and Lunar token refresh shared by the CLI (`main.rs`) and the GUI worker.
//!
//! The CLI resolves `--account` specs (`lunar`, `lunar:<query>`, `offline:<name>`); the GUI
//! resolves `GuiConfig.account` (`mode`, `query`, `offlineName`). Both routes share the same
//! Lunar store lookup, refresh evaluation and write-back logic so a token refreshed by either
//! front end lands in the same `accounts.json` entry with the same warnings.
//!
//! No network I/O happens unless a stored token is inside [`REFRESH_MARGIN_SECS`] of expiry;
//! the refresh call itself is injected by the caller so tests can drive every branch offline.

use std::fmt;
use std::path::Path;

use ojbs_accounts::auth::MinecraftProfile;
use ojbs_accounts::lunar::LunarStore;

use crate::launch::Account;
use crate::refresh::{self, RefreshAction, REFRESH_MARGIN_SECS};

/// Why a Lunar account could not be produced. Each variant's `Display` matches the CLI's
/// historical error text so the command line output stays identical.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LunarAccountError {
    /// `accounts.json` is missing, unreadable or not parseable.
    Store(String),
    /// The file loaded but has no usable active account.
    Empty(String),
    /// A named query did not match exactly one account.
    Query(String),
    /// The stored token expired and refreshing it failed.
    Expired(String),
}

impl fmt::Display for LunarAccountError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LunarAccountError::Store(m)
            | LunarAccountError::Empty(m)
            | LunarAccountError::Query(m)
            | LunarAccountError::Expired(m) => f.write_str(m),
        }
    }
}

impl std::error::Error for LunarAccountError {}

/// Where a resolved account came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccountSource {
    /// Active or named entry from Lunar's `accounts.json`.
    Lunar,
    /// Explicitly requested offline identity.
    Offline,
    /// Lunar mode fell back to an offline identity because the store was missing or empty.
    FallbackOffline,
}

impl AccountSource {
    pub fn label(self) -> &'static str {
        match self {
            AccountSource::Lunar => "lunar",
            AccountSource::Offline => "offline",
            AccountSource::FallbackOffline => "lunar unavailable, offline fallback",
        }
    }
}

/// Result of resolving the GUI account settings.
#[derive(Debug, Clone)]
pub struct AccountResolution {
    pub account: Account,
    pub source: AccountSource,
    /// Safe label for logs and the account chip: `lunar:<name>` or `offline:<name>`.
    pub display: String,
    /// User-visible warning (offline fallback); never contains token material.
    pub warning: Option<String>,
}

/// Validate an offline player name (trimmed, 1–16 bytes, same rule as the CLI).
pub fn validate_offline_name(raw: &str) -> Result<String, String> {
    let name = raw.trim();
    if name.is_empty() || name.len() > 16 {
        return Err("offline username must be 1-16 characters".to_string());
    }
    Ok(name.to_string())
}

/// Resolve a Lunar account from `path` using the live clock and the real Microsoft refresh flow.
pub fn lunar_account_at(
    path: &Path,
    query: Option<&str>,
    refresh_tokens: bool,
    log: &mut dyn FnMut(&str),
) -> Result<Account, LunarAccountError> {
    let now = ojbs_accounts::jwt::now_unix();
    lunar_account_at_with(
        path,
        query,
        refresh_tokens,
        now,
        &mut |refresh_token| {
            ojbs_accounts::auth::profile_from_refresh_token(refresh_token)
                .map_err(|e| e.to_string())
        },
        log,
    )
}

/// Same as [`lunar_account_at`] with an injected clock and refresh closure.
///
/// `log` receives warning/status lines without a `[ojbs-launch]` prefix; the CLI prefixes them
/// when echoing to stderr, the GUI worker timestamps them into the log view.
pub fn lunar_account_at_with(
    path: &Path,
    query: Option<&str>,
    refresh_tokens: bool,
    now: u64,
    refresh_fn: &mut dyn FnMut(&str) -> Result<MinecraftProfile, String>,
    log: &mut dyn FnMut(&str),
) -> Result<Account, LunarAccountError> {
    let mut store =
        LunarStore::load(path).map_err(|e| LunarAccountError::Store(format!("Lunar accounts: {e}")))?;
    let account = match query {
        Some(q) if !q.trim().is_empty() => store
            .resolve(q)
            .map_err(|e| LunarAccountError::Query(e.to_string()))?,
        _ => {
            let active = store
                .active_local_id()
                .ok_or_else(|| LunarAccountError::Empty("Lunar accounts.json has no active account".to_string()))?;
            store
                .accounts()
                .into_iter()
                .find(|a| a.local_id.eq_ignore_ascii_case(&active))
                .ok_or_else(|| LunarAccountError::Empty(format!("active Lunar account {active} not found")))?
        }
    };
    if !refresh_tokens {
        return Ok(Account::from_lunar(&account));
    }
    let action = refresh::evaluate(&account, now, REFRESH_MARGIN_SECS, &mut |rt| refresh_fn(rt));
    match action {
        RefreshAction::Unchanged => Ok(Account::from_lunar(&account)),
        RefreshAction::Refreshed(profile) => {
            match refresh::apply_profile(&mut store, &account, &profile) {
                Ok(updated) => {
                    if let Err(e) = store.save() {
                        log(&format!("warning: refreshed token not saved to accounts.json: {e}"));
                    }
                    log(&format!("refreshed access token for {}", updated.display_name()));
                    Ok(Account::from_lunar(&updated))
                }
                Err(e) => {
                    log(&format!(
                        "warning: refreshed token not written to accounts.json ({e}); using it for this launch"
                    ));
                    Ok(Account::from_profile(&profile))
                }
            }
        }
        RefreshAction::FailedStillValid(msg) => {
            log(&format!(
                "warning: token refresh failed ({msg}); using the current token until it expires"
            ));
            Ok(Account::from_lunar(&account))
        }
        RefreshAction::FailedExpired(msg) => Err(LunarAccountError::Expired(format!(
            "Lunar account token expired and refresh failed: {msg}"
        ))),
    }
}

/// Resolve the GUI account settings (`mode`, `query`, `offlineName`) at `accounts_path`.
///
/// - `offline`: validated offline identity.
/// - `lunar` (or anything unrecognised, treated as the default lunar mode): active or named
///   Lunar account with refresh. When the store is missing or has no usable account, falls back
///   to an offline identity (configured `offline_name` when valid, else `Player`) and returns
///   the warning for the status strip.
/// - Named query failures and expired-and-unrefreshable tokens are hard errors.
pub fn resolve_gui_account(
    mode: &str,
    query: &str,
    offline_name: &str,
    accounts_path: &Path,
    refresh_tokens: bool,
    log: &mut dyn FnMut(&str),
) -> Result<AccountResolution, String> {
    let now = ojbs_accounts::jwt::now_unix();
    resolve_gui_account_with(
        mode,
        query,
        offline_name,
        accounts_path,
        refresh_tokens,
        now,
        &mut |refresh_token| {
            ojbs_accounts::auth::profile_from_refresh_token(refresh_token)
                .map_err(|e| e.to_string())
        },
        log,
    )
}

/// Same as [`resolve_gui_account`] with an injected clock and refresh closure.
#[allow(clippy::too_many_arguments)]
pub fn resolve_gui_account_with(
    mode: &str,
    query: &str,
    offline_name: &str,
    accounts_path: &Path,
    refresh_tokens: bool,
    now: u64,
    refresh_fn: &mut dyn FnMut(&str) -> Result<MinecraftProfile, String>,
    log: &mut dyn FnMut(&str),
) -> Result<AccountResolution, String> {
    let normalized = mode.trim().to_ascii_lowercase();
    if normalized == "offline" {
        let name = validate_offline_name(offline_name)?;
        return Ok(AccountResolution {
            account: Account::offline(&name),
            source: AccountSource::Offline,
            display: format!("offline:{name}"),
            warning: None,
        });
    }
    let query_opt = {
        let q = query.trim();
        if q.is_empty() {
            None
        } else {
            Some(q)
        }
    };
    match lunar_account_at_with(
        accounts_path,
        query_opt,
        refresh_tokens,
        now,
        refresh_fn,
        log,
    ) {
        Ok(account) => {
            let display = format!("lunar:{}", account.username);
            Ok(AccountResolution {
                account,
                source: AccountSource::Lunar,
                display,
                warning: None,
            })
        }
        Err(LunarAccountError::Store(msg)) | Err(LunarAccountError::Empty(msg)) => {
            let name = validate_offline_name(offline_name).unwrap_or_else(|_| "Player".to_string());
            let warning = format!(
                "Lunar account unavailable ({msg}); falling back to offline player {name}"
            );
            log(&format!("warning: {warning}"));
            Ok(AccountResolution {
                account: Account::offline(&name),
                source: AccountSource::FallbackOffline,
                display: format!("offline:{name}"),
                warning: Some(warning),
            })
        }
        Err(other) => Err(other.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU32, Ordering};

    static NEXT: AtomicU32 = AtomicU32::new(0);

    struct TempDir(PathBuf);

    impl TempDir {
        fn new(tag: &str) -> Self {
            let n = NEXT.fetch_add(1, Ordering::Relaxed);
            let dir = std::env::temp_dir().join(format!(
                "ojbs-accounts-flow-{}-{}-{}",
                std::process::id(),
                tag,
                n
            ));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    const LOCAL_A: &str = "aaaa0000000000000000000000000001";
    const LOCAL_B: &str = "bbbb0000000000000000000000000002";
    const UUID_A: &str = "a125a7904a344c52be4ef104e3ea6d6e";
    const UUID_B: &str = "b125a7904a344c52be4ef104e3ea6d6f";

    fn accounts_doc(active: Option<&str>, alpha_expiry: &str, beta_expiry: &str) -> serde_json::Value {
        let mut root = serde_json::json!({
            "accounts": {
                LOCAL_A: {
                    "accessToken": "opaque-alpha-token",
                    "accessTokenExpiresAt": alpha_expiry,
                    "localId": LOCAL_A,
                    "refreshToken": "rt-alpha",
                    "minecraftProfile": { "id": UUID_A, "name": "Alpha" },
                    "type": "Xbox",
                    "username": "Alpha"
                },
                LOCAL_B: {
                    "accessToken": "opaque-beta-token",
                    "accessTokenExpiresAt": beta_expiry,
                    "localId": LOCAL_B,
                    "refreshToken": "rt-beta",
                    "minecraftProfile": { "id": UUID_B, "name": "Beta" },
                    "type": "Xbox",
                    "username": "Beta"
                }
            }
        });
        if let Some(id) = active {
            root["activeAccountLocalId"] = serde_json::Value::String(id.to_string());
        }
        root
    }

    fn write_store(dir: &TempDir, doc: &serde_json::Value) -> PathBuf {
        let path = dir.0.join("accounts.json");
        fs::write(&path, serde_json::to_vec_pretty(doc).unwrap()).unwrap();
        path
    }

    fn no_refresh(_: &str) -> Result<MinecraftProfile, String> {
        panic!("refresh must not be called for a comfortably valid token");
    }

    const FAR_FUTURE: &str = "2099-01-01T00:00:00.000Z";
    const LONG_EXPIRED: &str = "2000-01-01T00:00:00.000Z";
    const NOW: u64 = 1_800_000_000; // 2027-01-15 UTC

    #[test]
    fn offline_mode_validates_name_and_never_touches_lunar() {
        let dir = TempDir::new("offline");
        let absent = dir.0.join("no-such-lunar").join("accounts.json");
        let mut log = |_: &str| {};
        let res = resolve_gui_account_with(
            "offline",
            "",
            "  Steve  ",
            &absent,
            true,
            NOW,
            &mut no_refresh,
            &mut log,
        )
        .unwrap();
        assert_eq!(res.account, Account::offline("Steve"));
        assert_eq!(res.source, AccountSource::Offline);
        assert_eq!(res.display, "offline:Steve");
        assert!(res.warning.is_none());
        assert!(!dir.0.join("no-such-lunar").exists());

        for bad in ["", "   ", "seventeen_chars_x"] {
            let err = resolve_gui_account_with(
                "offline",
                "",
                bad,
                &absent,
                true,
                NOW,
                &mut no_refresh,
                &mut log,
            )
            .unwrap_err();
            assert!(err.contains("1-16 characters"), "{err}");
        }
    }

    #[test]
    fn lunar_active_unexpired_uses_stored_token_without_refresh_or_writes() {
        let dir = TempDir::new("active");
        let path = write_store(&dir, &accounts_doc(Some(LOCAL_A), FAR_FUTURE, FAR_FUTURE));
        let before = fs::read(&path).unwrap();
        let mut log = |_: &str| {};
        let res = resolve_gui_account_with(
            "lunar",
            "",
            "Player",
            &path,
            true,
            NOW,
            &mut no_refresh,
            &mut log,
        )
        .unwrap();
        assert_eq!(res.source, AccountSource::Lunar);
        assert_eq!(res.display, "lunar:Alpha");
        assert_eq!(res.account.username, "Alpha");
        assert_eq!(res.account.access_token, "opaque-alpha-token");
        assert_eq!(res.account.uuid, UUID_A);
        assert!(res.warning.is_none());
        assert_eq!(fs::read(&path).unwrap(), before, "valid token leaves store untouched");
    }

    #[test]
    fn lunar_named_query_resolves_non_active_account() {
        let dir = TempDir::new("named");
        let path = write_store(&dir, &accounts_doc(Some(LOCAL_A), FAR_FUTURE, FAR_FUTURE));
        let mut log = |_: &str| {};
        let res = resolve_gui_account_with(
            "lunar",
            "Beta",
            "Player",
            &path,
            true,
            NOW,
            &mut no_refresh,
            &mut log,
        )
        .unwrap();
        assert_eq!(res.account.username, "Beta");
        assert_eq!(res.account.access_token, "opaque-beta-token");
        assert_eq!(res.display, "lunar:Beta");
    }

    #[test]
    fn missing_or_empty_store_falls_back_to_offline_with_warning() {
        let dir = TempDir::new("fallback");
        let missing = dir.0.join("lunar").join("accounts.json");
        let mut log_lines = Vec::new();
        let res = {
            let mut log = |line: &str| log_lines.push(line.to_string());
            resolve_gui_account_with(
                "lunar",
                "",
                "Player",
                &missing,
                true,
                NOW,
                &mut no_refresh,
                &mut log,
            )
            .unwrap()
        };
        assert_eq!(res.source, AccountSource::FallbackOffline);
        assert_eq!(res.account, Account::offline("Player"));
        assert_eq!(res.display, "offline:Player");
        let warning = res.warning.unwrap();
        assert!(warning.contains("falling back to offline player Player"), "{warning}");
        assert!(log_lines.iter().any(|l| l.starts_with("warning: Lunar account unavailable")));
        assert!(!missing.exists(), "fallback must not create Lunar files");

        // Empty store (no active account) also falls back, preferring a valid custom name.
        let empty_doc = serde_json::json!({ "accounts": {} });
        let empty_path = write_store(&dir, &empty_doc);
        let res = resolve_gui_account_with(
            "lunar",
            "",
            "Alex",
            &empty_path,
            true,
            NOW,
            &mut no_refresh,
            &mut |_| {},
        )
        .unwrap();
        assert_eq!(res.source, AccountSource::FallbackOffline);
        assert_eq!(res.account.username, "Alex");

        // Invalid offline_name in config falls back to Player.
        let res = resolve_gui_account_with(
            "lunar",
            "",
            "",
            &empty_path,
            true,
            NOW,
            &mut no_refresh,
            &mut |_| {},
        )
        .unwrap();
        assert_eq!(res.account.username, "Player");
    }

    #[test]
    fn named_query_missing_in_nonempty_store_is_an_error() {
        let dir = TempDir::new("queryerr");
        let path = write_store(&dir, &accounts_doc(Some(LOCAL_A), FAR_FUTURE, FAR_FUTURE));
        let mut log = |_: &str| {};
        let err = resolve_gui_account_with(
            "lunar",
            "Nobody",
            "Player",
            &path,
            true,
            NOW,
            &mut no_refresh,
            &mut log,
        )
        .unwrap_err();
        assert!(err.contains("no Lunar account matches"), "{err}");
    }

    #[test]
    fn expired_token_with_failed_refresh_is_an_error() {
        let dir = TempDir::new("expired");
        let path = write_store(&dir, &accounts_doc(Some(LOCAL_A), LONG_EXPIRED, FAR_FUTURE));
        let mut log = |_: &str| {};
        let err = resolve_gui_account_with(
            "lunar",
            "",
            "Player",
            &path,
            true,
            NOW,
            &mut |_| Err("rate limited".to_string()),
            &mut log,
        )
        .unwrap_err();
        assert!(err.contains("Lunar account token expired and refresh failed"), "{err}");
        assert!(err.contains("rate limited"), "{err}");
    }

    #[test]
    fn near_expiry_failed_refresh_warns_and_keeps_current_token() {
        let dir = TempDir::new("stillvalid");
        // 120 s inside the 300 s refresh margin of NOW.
        let soon = ojbs_accounts::jwt::format_iso8601(NOW + 120);
        let path = write_store(&dir, &accounts_doc(Some(LOCAL_A), &soon, FAR_FUTURE));
        let mut log_lines = Vec::new();
        let mut log = |line: &str| log_lines.push(line.to_string());
        let res = resolve_gui_account_with(
            "lunar",
            "",
            "Player",
            &path,
            true,
            NOW,
            &mut |_| Err("network down".to_string()),
            &mut log,
        )
        .unwrap();
        assert_eq!(res.source, AccountSource::Lunar);
        assert_eq!(res.account.access_token, "opaque-alpha-token");
        assert!(log_lines
            .iter()
            .any(|l| l.contains("warning: token refresh failed (network down)")));
    }

    #[test]
    fn refreshed_profile_updates_store_and_saves_with_backup() {
        let dir = TempDir::new("refresh");
        let soon = ojbs_accounts::jwt::format_iso8601(NOW + 60);
        let path = write_store(&dir, &accounts_doc(Some(LOCAL_A), &soon, FAR_FUTURE));
        let original = fs::read(&path).unwrap();
        let mut seen_refresh = String::new();
        let mut log_lines = Vec::new();
        let mut log = |line: &str| log_lines.push(line.to_string());
        let res = resolve_gui_account_with(
            "lunar",
            "",
            "Player",
            &path,
            true,
            NOW,
            &mut |rt| {
                seen_refresh = rt.to_string();
                Ok(MinecraftProfile {
                    name: "Alpha".to_string(),
                    uuid: UUID_A.to_string(),
                    access_token: "fresh-access-token".to_string(),
                    refresh_token: "fresh-refresh-token".to_string(),
                })
            },
            &mut log,
        )
        .unwrap();
        assert_eq!(seen_refresh, "rt-alpha");
        assert_eq!(res.account.access_token, "fresh-access-token");
        assert_eq!(res.account.username, "Alpha");
        assert!(log_lines.iter().any(|l| l.contains("refreshed access token for Alpha")));

        let saved: serde_json::Value =
            serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        assert_eq!(saved["accounts"][LOCAL_A]["accessToken"], "fresh-access-token");
        assert_eq!(saved["accounts"][LOCAL_A]["refreshToken"], "fresh-refresh-token");
        assert_eq!(saved["accounts"][LOCAL_B]["accessToken"], "opaque-beta-token");
        let backup = dir.0.join("accounts.json.ojbs.bak");
        assert_eq!(fs::read(&backup).unwrap(), original, "store save keeps a backup");
    }

    #[test]
    fn refresh_tokens_off_skips_refresh_even_when_expired() {
        let dir = TempDir::new("norefresh");
        let path = write_store(&dir, &accounts_doc(Some(LOCAL_A), LONG_EXPIRED, FAR_FUTURE));
        let mut log = |_: &str| {};
        let res = resolve_gui_account_with(
            "lunar",
            "",
            "Player",
            &path,
            false,
            NOW,
            &mut no_refresh,
            &mut log,
        )
        .unwrap();
        assert_eq!(res.account.access_token, "opaque-alpha-token");
    }
}
