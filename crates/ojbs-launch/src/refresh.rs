//! Access-token expiry policy and Lunar account refresh for the launcher.
//!
//! Before a launch resolves an online account, the stored access token is checked against its
//! expiry (Lunar's `accessTokenExpiresAt`, else the JWT `exp` claim). Tokens expiring inside
//! [`REFRESH_MARGIN_SECS`] are refreshed through `ojbs-accounts`' refresh-token flow; the updated
//! tokens are written back to Lunar's `accounts.json` (with its normal backup) so both launchers
//! share the same fresh token.

use ojbs_accounts::auth::MinecraftProfile;
use ojbs_accounts::jwt;
use ojbs_accounts::lunar::{LunarAccount, LunarStore};

/// Refresh when the token expires within this many seconds of "now".
pub const REFRESH_MARGIN_SECS: u64 = 300;

/// Token expiry: Lunar's stored timestamp first, then the JWT `exp` claim.
pub fn account_expiry(account: &LunarAccount) -> Option<u64> {
    account
        .expiry_unix()
        .or_else(|| jwt::expiry_unix(&account.access_token))
}

/// What [`evaluate`] decided to do.
#[derive(Debug)]
pub enum RefreshAction {
    /// Expiry unknown or comfortably in the future: launch with the stored token.
    Unchanged,
    /// Refresh succeeded; the caller writes the profile back to the store.
    Refreshed(MinecraftProfile),
    /// Refresh failed, but the current token has not expired yet; log and continue.
    FailedStillValid(String),
    /// Token is expired and could not be refreshed; launching would fail authentication.
    FailedExpired(String),
}

/// Decide whether `account` needs a refresh at `now_unix` and, if so, call `refresh` with its
/// refresh token. Performs no network I/O itself (the caller supplies `refresh`).
pub fn evaluate(
    account: &LunarAccount,
    now_unix: u64,
    margin_secs: u64,
    refresh: &mut dyn FnMut(&str) -> Result<MinecraftProfile, String>,
) -> RefreshAction {
    let Some(expiry) = account_expiry(account) else {
        return RefreshAction::Unchanged;
    };
    let expired = expiry <= now_unix;
    if !expired && expiry > now_unix.saturating_add(margin_secs) {
        return RefreshAction::Unchanged;
    }
    if account.refresh_token.trim().is_empty() {
        let msg = "account has no refresh token; re-import it with ojbs-accounts".to_string();
        return if expired {
            RefreshAction::FailedExpired(msg)
        } else {
            RefreshAction::FailedStillValid(msg)
        };
    }
    match refresh(&account.refresh_token) {
        Ok(profile) => RefreshAction::Refreshed(profile),
        Err(e) if expired => RefreshAction::FailedExpired(e),
        Err(e) => RefreshAction::FailedStillValid(e),
    }
}

/// Write a refreshed profile into the store entry in memory; the caller saves the store.
pub fn apply_profile(
    store: &mut LunarStore,
    account: &LunarAccount,
    profile: &MinecraftProfile,
) -> Result<LunarAccount, String> {
    store
        .update_from_profile(&account.local_id, profile)
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn account(expires: Option<&str>, refresh: &str) -> LunarAccount {
        LunarAccount {
            local_id: "aaaa0000000000000000000000000001".to_string(),
            username: "Alpha".to_string(),
            account_type: "Xbox".to_string(),
            remote_id: None,
            profile_id: "a125a7904a344c52be4ef104e3ea6d6e".to_string(),
            profile_name: "Alpha".to_string(),
            access_token: "opaque-token".to_string(),
            access_token_expires_at: expires.map(str::to_string),
            refresh_token: refresh.to_string(),
        }
    }

    fn profile() -> MinecraftProfile {
        MinecraftProfile {
            name: "Alpha".to_string(),
            uuid: "a125a7904a344c52be4ef104e3ea6d6e".to_string(),
            access_token: "fresh-token".to_string(),
            refresh_token: "fresh-refresh".to_string(),
        }
    }

    #[test]
    fn unknown_expiry_is_left_alone() {
        let mut calls = 0;
        let action = evaluate(&account(None, "rt"), 2_000_000_000, 300, &mut |_| {
            calls += 1;
            Ok(profile())
        });
        assert!(matches!(action, RefreshAction::Unchanged));
        assert_eq!(calls, 0);
    }

    #[test]
    fn token_beyond_margin_is_left_alone() {
        let iso = jwt::format_iso8601(2_000_000_000 + 301);
        let mut calls = 0;
        let action = evaluate(
            &account(Some(&iso), "rt"),
            2_000_000_000,
            300,
            &mut |_| {
                calls += 1;
                Ok(profile())
            },
        );
        assert!(matches!(action, RefreshAction::Unchanged));
        assert_eq!(calls, 0);
    }

    #[test]
    fn token_inside_margin_refreshes_and_passes_refresh_token() {
        let iso = jwt::format_iso8601(2_000_000_000 + 120);
        let mut seen = String::new();
        let action = evaluate(
            &account(Some(&iso), "M.C_the_refresh"),
            2_000_000_000,
            300,
            &mut |rt| {
                seen = rt.to_string();
                Ok(profile())
            },
        );
        match action {
            RefreshAction::Refreshed(p) => assert_eq!(p.access_token, "fresh-token"),
            other => panic!("expected Refreshed, got {other:?}"),
        }
        assert_eq!(seen, "M.C_the_refresh");
    }

    #[test]
    fn expiry_falls_back_to_jwt_exp_when_timestamp_missing() {
        // payload = {"exp":1000}
        let mut acct = account(None, "rt");
        acct.access_token = "e30.eyJleHAiOjEwMDB9.sig".to_string();
        assert_eq!(account_expiry(&acct), Some(1000));
        let action = evaluate(&acct, 1000, 300, &mut |_| Ok(profile()));
        assert!(matches!(action, RefreshAction::Refreshed(_)));
    }

    #[test]
    fn expired_and_refresh_failed_is_fatal() {
        let iso = jwt::format_iso8601(1_999_999_000);
        let action = evaluate(
            &account(Some(&iso), "rt"),
            2_000_000_000,
            300,
            &mut |_| Err("rate limited".to_string()),
        );
        match action {
            RefreshAction::FailedExpired(msg) => assert!(msg.contains("rate limited")),
            other => panic!("expected FailedExpired, got {other:?}"),
        }
    }

    #[test]
    fn near_expiry_refresh_failed_still_launches() {
        let iso = jwt::format_iso8601(2_000_000_000 + 60);
        let action = evaluate(
            &account(Some(&iso), "rt"),
            2_000_000_000,
            300,
            &mut |_| Err("network down".to_string()),
        );
        match action {
            RefreshAction::FailedStillValid(msg) => assert!(msg.contains("network down")),
            other => panic!("expected FailedStillValid, got {other:?}"),
        }
    }

    #[test]
    fn missing_refresh_token_paths() {
        let expired_iso = jwt::format_iso8601(1_999_999_000);
        let expired = evaluate(
            &account(Some(&expired_iso), "  "),
            2_000_000_000,
            300,
            &mut |_| panic!("must not call refresh without a token"),
        );
        assert!(matches!(expired, RefreshAction::FailedExpired(_)));

        let soon_iso = jwt::format_iso8601(2_000_000_000 + 30);
        let soon = evaluate(
            &account(Some(&soon_iso), ""),
            2_000_000_000,
            300,
            &mut |_| panic!("must not call refresh without a token"),
        );
        assert!(matches!(soon, RefreshAction::FailedStillValid(_)));
    }

    #[test]
    fn apply_profile_updates_tokens_and_profile_in_memory() {
        use serde_json::json;
        let root = json!({
            "activeAccountLocalId": "aaaa0000000000000000000000000001",
            "accounts": {
                "aaaa0000000000000000000000000001": {
                    "accessToken": "old-token",
                    "accessTokenExpiresAt": "2026-12-12T17:17:40.000Z",
                    "localId": "aaaa0000000000000000000000000001",
                    "refreshToken": "M.C_old_refresh",
                    "minecraftProfile": {
                        "id": "a125a7904a344c52be4ef104e3ea6d6e",
                        "name": "Alpha"
                    },
                    "type": "Xbox",
                    "username": "Alpha"
                }
            }
        });
        let mut store = LunarStore::from_value("memory.json", root).unwrap();
        let acct = account(Some("2026-12-12T17:17:40.000Z"), "M.C_old_refresh");
        let updated = apply_profile(&mut store, &acct, &profile()).unwrap();
        assert_eq!(updated.access_token, "fresh-token");
        assert_eq!(updated.refresh_token, "fresh-refresh");
        assert_eq!(updated.profile_name, "Alpha");
        // The old entry is updated in place, not duplicated.
        assert_eq!(store.accounts().len(), 1);
    }
}
