//! Validated token bundles.
//!
//! [`TokenSet`] is the shape a resolved account is reduced to before it is
//! stored or handed to a refresh flow: an access token, an optional rotating
//! refresh token, an expiry and the identity the tokens belong to.
//!
//! Validation is structural and bounded: tokens must be non-empty, within the
//! size caps in [`crate::limits`], and free of whitespace/control characters;
//! usernames are checked against the Minecraft charset; UUIDs are canonicalised
//! to the dashed 8-4-4-4-12 form; expiry is compared against a clock-skew
//! tolerance so a machine whose clock runs slightly fast does not discard a
//! still-valid token.
//!
//! Refreshing is deliberately *not* done here: [`TokenSet::needs_refresh_at`]
//! only answers whether one attempt is warranted, and callers must refresh at
//! most once and surface the error instead of looping.

use std::fmt;

use serde::{Deserialize, Serialize};

use crate::auth::MinecraftProfile;
use crate::jwt;
use crate::limits::{
    CLOCK_SKEW_SECS, MAX_ACCESS_TOKEN_BYTES, MAX_REFRESH_TOKEN_BYTES,
};
use crate::redact::redacted_secret;

/// Longest Minecraft username accepted (the game's own limit).
pub const MAX_USERNAME_CHARS: usize = 16;

/// A token bundle with the identity it belongs to.
///
/// Every field is `#[serde(default)]` so an account file written by an older
/// version (which did not know about a field) still deserialises.
#[derive(Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct TokenSet {
    pub access_token: String,
    pub refresh_token: String,
    /// Unix seconds from `expiresAt` or the access token's JWT `exp` claim.
    pub expires_at: Option<u64>,
    pub username: String,
    /// Minecraft profile UUID, any accepted spelling; see [`canonical_uuid`].
    pub uuid: String,
}

impl TokenSet {
    pub fn new(access_token: impl Into<String>, refresh_token: impl Into<String>) -> Self {
        Self {
            access_token: access_token.into(),
            refresh_token: refresh_token.into(),
            ..Self::default()
        }
    }

    /// Builds a bundle from a resolved profile (expiry from the JWT when readable).
    pub fn from_profile(profile: &MinecraftProfile) -> Self {
        let expires_at = jwt::expiry_unix(&profile.access_token);
        Self {
            access_token: profile.access_token.clone(),
            refresh_token: profile.refresh_token.clone(),
            expires_at,
            username: profile.name.clone(),
            uuid: profile.uuid.clone(),
        }
    }

    /// `expires_at`, falling back to the access token's JWT `exp` claim.
    pub fn effective_expiry(&self) -> Option<u64> {
        self.expires_at.or_else(|| jwt::expiry_unix(&self.access_token))
    }

    /// True when the token is expired at `now`, allowing for clock skew.
    ///
    /// A token whose expiry is unknown is treated as possibly valid: only the
    /// server can reject it.
    pub fn is_expired_at(&self, now: u64) -> bool {
        match self.effective_expiry() {
            Some(expires_at) => expires_at.saturating_add(CLOCK_SKEW_SECS) <= now,
            None => false,
        }
    }

    pub fn is_expired(&self) -> bool {
        self.is_expired_at(jwt::now_unix())
    }

    /// True when the token expires within `margin` seconds (or is already expired).
    pub fn needs_refresh_at(&self, now: u64, margin: u64) -> bool {
        match self.effective_expiry() {
            Some(expires_at) => expires_at <= now.saturating_add(margin.max(CLOCK_SKEW_SECS)),
            None => false,
        }
    }

    /// Validates against the current clock.
    pub fn validate(&self) -> Result<(), TokenError> {
        self.validate_at(jwt::now_unix())
    }

    /// Validates every field at an injected clock value.
    ///
    /// Empty `username` / `uuid` mean "not known yet" and are accepted; a value
    /// that is present must be valid.
    pub fn validate_at(&self, now: u64) -> Result<(), TokenError> {
        let access = self.access_token.trim();
        if access.is_empty() {
            return Err(TokenError::EmptyAccessToken);
        }
        if access.len() > MAX_ACCESS_TOKEN_BYTES {
            return Err(TokenError::AccessTokenTooLong { max: MAX_ACCESS_TOKEN_BYTES });
        }
        if access.chars().any(|c| c.is_whitespace() || c.is_control()) {
            return Err(TokenError::AccessTokenInvalid);
        }

        let refresh = self.refresh_token.trim();
        if refresh.len() > MAX_REFRESH_TOKEN_BYTES {
            return Err(TokenError::RefreshTokenTooLong { max: MAX_REFRESH_TOKEN_BYTES });
        }
        if !refresh.is_empty() && refresh.chars().any(|c| c.is_whitespace() || c.is_control()) {
            return Err(TokenError::RefreshTokenInvalid);
        }

        let username = self.username.trim();
        if !username.is_empty() {
            validate_username(username)?;
        }

        if !self.uuid.trim().is_empty() {
            canonical_uuid(&self.uuid)?;
        }

        if let Some(expires_at) = self.effective_expiry() {
            if expires_at.saturating_add(CLOCK_SKEW_SECS) <= now {
                return Err(TokenError::Expired { expires_at, now });
            }
        }
        Ok(())
    }

    /// The profile UUID in canonical dashed form, when one is present.
    pub fn canonical_uuid(&self) -> Result<String, TokenError> {
        canonical_uuid(&self.uuid)
    }
}

/// Redacts both tokens so `{:?}` can never leak credentials.
impl fmt::Debug for TokenSet {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TokenSet")
            .field("access_token", &redacted_secret(self.access_token.len()))
            .field("refresh_token", &redacted_secret(self.refresh_token.len()))
            .field("expires_at", &self.expires_at)
            .field("username", &self.username)
            .field("uuid", &self.uuid)
            .finish()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TokenError {
    EmptyAccessToken,
    AccessTokenTooLong { max: usize },
    AccessTokenInvalid,
    RefreshTokenTooLong { max: usize },
    RefreshTokenInvalid,
    UsernameInvalid { reason: &'static str },
    UuidInvalid,
    Expired { expires_at: u64, now: u64 },
}

impl fmt::Display for TokenError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TokenError::EmptyAccessToken => write!(f, "access token is empty"),
            TokenError::AccessTokenTooLong { max } => {
                write!(f, "access token is longer than {max} bytes")
            }
            TokenError::AccessTokenInvalid => {
                write!(f, "access token contains whitespace or control characters")
            }
            TokenError::RefreshTokenTooLong { max } => {
                write!(f, "refresh token is longer than {max} bytes")
            }
            TokenError::RefreshTokenInvalid => {
                write!(f, "refresh token contains whitespace or control characters")
            }
            TokenError::UsernameInvalid { reason } => write!(f, "username is invalid: {reason}"),
            TokenError::UuidInvalid => {
                write!(f, "uuid must be 32 hexadecimal characters, optionally dashed")
            }
            TokenError::Expired { expires_at, now } => write!(
                f,
                "access token expired at {expires_at} (now {now}, {CLOCK_SKEW_SECS}s clock skew allowed)"
            ),
        }
    }
}

impl std::error::Error for TokenError {}

fn validate_username(name: &str) -> Result<(), TokenError> {
    let chars = name.chars().count();
    if chars == 0 || chars > MAX_USERNAME_CHARS {
        return Err(TokenError::UsernameInvalid {
            reason: "must be 1-16 characters",
        });
    }
    if !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
        return Err(TokenError::UsernameInvalid {
            reason: "must contain only letters, digits or underscore",
        });
    }
    Ok(())
}

/// Normalises a Minecraft UUID to canonical dashed lowercase form.
///
/// Accepts 32 hex characters with or without dashes (and any dash placement);
/// `A125A7904A344C52BE4EF104E3EA6D6E` and `a125a790-4a34-4c52-be4e-f104e3ea6d6e`
/// both become `a125a790-4a34-4c52-be4e-f104e3ea6d6e`.
pub fn canonical_uuid(value: &str) -> Result<String, TokenError> {
    let hex: String = value
        .trim()
        .chars()
        .filter(|c| *c != '-')
        .collect::<String>()
        .to_ascii_lowercase();
    if hex.len() != 32 || !hex.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err(TokenError::UuidInvalid);
    }
    Ok(format!(
        "{}-{}-{}-{}-{}",
        &hex[0..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..32]
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    const UUID_HEX: &str = "a125a7904a344c52be4ef104e3ea6d6e";
    const UUID_DASHED: &str = "a125a790-4a34-4c52-be4e-f104e3ea6d6e";

    fn valid() -> TokenSet {
        TokenSet {
            access_token: "eyJhbGciOiJSUzI1NiJ9.eyJleHAiOjQxMDI0NDQ4MDB9.c2ln".to_string(),
            refresh_token: "M.C_valid_refresh_token_value".to_string(),
            expires_at: Some(4_102_444_800),
            username: "Steve".to_string(),
            uuid: UUID_HEX.to_string(),
        }
    }

    #[test]
    fn accepts_a_valid_set() {
        assert_eq!(valid().validate_at(2_000_000_000), Ok(()));
        assert_eq!(valid().canonical_uuid().unwrap(), UUID_DASHED);
        assert!(!valid().is_expired_at(2_000_000_000));
        assert!(valid().needs_refresh_at(4_102_444_800 - 60, 300));
        assert!(!valid().needs_refresh_at(2_000_000_000, 300));
    }

    #[test]
    fn rejects_empty_or_whitespace_access_token() {
        for token in ["", "   ", "\t\n"] {
            let mut set = valid();
            set.access_token = token.to_string();
            assert_eq!(set.validate_at(0), Err(TokenError::EmptyAccessToken), "{token:?}");
        }
        let mut set = valid();
        set.access_token = "two words".to_string();
        assert_eq!(set.validate_at(0), Err(TokenError::AccessTokenInvalid));
    }

    #[test]
    fn bounds_token_sizes() {
        let mut set = valid();
        set.access_token = "a".repeat(MAX_ACCESS_TOKEN_BYTES + 1);
        assert_eq!(
            set.validate_at(0),
            Err(TokenError::AccessTokenTooLong { max: MAX_ACCESS_TOKEN_BYTES })
        );
        let mut set = valid();
        set.refresh_token = "M".repeat(MAX_REFRESH_TOKEN_BYTES + 1);
        assert_eq!(
            set.validate_at(0),
            Err(TokenError::RefreshTokenTooLong { max: MAX_REFRESH_TOKEN_BYTES })
        );
        let mut set = valid();
        set.refresh_token = "M.C bad".to_string();
        assert_eq!(set.validate_at(0), Err(TokenError::RefreshTokenInvalid));
    }

    #[test]
    fn validates_username_charset_and_length() {
        let too_long = "a".repeat(MAX_USERNAME_CHARS + 1);
        for bad in ["ste ve", "steve!", too_long.as_str(), "é"] {
            let mut set = valid();
            set.username = bad.to_string();
            assert!(matches!(set.validate_at(0), Err(TokenError::UsernameInvalid { .. })), "{bad:?}");
        }
        let mut set = valid();
        set.username = "a_1".to_string();
        assert_eq!(set.validate_at(0), Ok(()));
        // Unknown username is allowed.
        let mut set = valid();
        set.username = String::new();
        assert_eq!(set.validate_at(0), Ok(()));
    }

    #[test]
    fn canonicalises_uuid_with_or_without_dashes() {
        assert_eq!(canonical_uuid(UUID_HEX).unwrap(), UUID_DASHED);
        assert_eq!(canonical_uuid(&UUID_HEX.to_ascii_uppercase()).unwrap(), UUID_DASHED);
        assert_eq!(canonical_uuid(UUID_DASHED).unwrap(), UUID_DASHED);
        assert_eq!(canonical_uuid(&format!("  {UUID_DASHED}  ")).unwrap(), UUID_DASHED);
        let not_hex = "g".repeat(32);
        let short = "a".repeat(31);
        let long = "a".repeat(33);
        for bad in ["", "abc", not_hex.as_str(), short.as_str(), long.as_str()] {
            assert_eq!(canonical_uuid(bad), Err(TokenError::UuidInvalid), "{bad:?}");
        }
    }

    #[test]
    fn expiry_check_allows_clock_skew() {
        let now = 2_000_000_000;
        let mut set = valid();
        set.expires_at = Some(now - CLOCK_SKEW_SECS - 1);
        assert!(matches!(set.validate_at(now), Err(TokenError::Expired { .. })));
        assert!(set.is_expired_at(now));

        set.expires_at = Some(now - CLOCK_SKEW_SECS);
        assert!(matches!(set.validate_at(now), Err(TokenError::Expired { .. })));

        // Expired moments ago, but within the skew tolerance: still accepted.
        set.expires_at = Some(now - CLOCK_SKEW_SECS + 1);
        assert_eq!(set.validate_at(now), Ok(()));
        assert!(!set.is_expired_at(now));

        set.expires_at = Some(now + 1);
        assert_eq!(set.validate_at(now), Ok(()));
    }

    #[test]
    fn expiry_falls_back_to_the_jwt_claim() {
        let now = 2_000_000_000;
        let mut set = valid();
        set.expires_at = None;
        set.access_token = fake_jwt(now - CLOCK_SKEW_SECS - 1);
        assert_eq!(set.effective_expiry(), Some(now - CLOCK_SKEW_SECS - 1));
        assert!(set.validate_at(now).is_err());
        set.access_token = fake_jwt(now + 3600);
        assert_eq!(set.validate_at(now), Ok(()));
    }

    #[test]
    fn serde_defaults_missing_fields_and_round_trips() {
        let parsed: TokenSet = serde_json::from_str(r#"{"accessToken":"t"}"#).unwrap();
        assert_eq!(parsed, TokenSet { access_token: "t".to_string(), ..TokenSet::default() });
        let original = valid();
        let text = serde_json::to_string(&original).unwrap();
        assert_eq!(serde_json::from_str::<TokenSet>(&text).unwrap(), original);
        assert!(text.contains("accessToken"));
        assert!(text.contains("refreshToken"));
    }

    #[test]
    fn debug_redacts_tokens() {
        let set = valid();
        let debug = format!("{set:?}");
        assert!(!debug.contains(&set.access_token), "{debug}");
        assert!(!debug.contains(&set.refresh_token), "{debug}");
        assert!(debug.contains("Steve"));
        assert!(debug.contains("redacted"));
    }

    fn fake_jwt(exp: u64) -> String {
        use base64::Engine as _;
        let payload = base64::engine::general_purpose::URL_SAFE_NO_PAD
            .encode(format!(r#"{{"exp":{exp}}}"#).as_bytes());
        format!("eyJhbGciOiJSUzI1NiJ9.{payload}.c2ln")
    }
}
