//! The `GAME_PROFILE_SHARE` authenticator token request (`research/147` §1.5).
//!
//! The profile-share `Authorization` value is a Lunar-authenticator JWT for the
//! service named `GAME_PROFILE_SHARE`, sent **raw** (no `Bearer` prefix). The
//! authenticator socket is `wss://authenticator.<domain>/game` and the request
//! carries `X-Initiator: GAME_PROFILE_SHARE`. On `HTTP 401` the client forces a
//! fresh token and retries once.
//!
//! The socket itself belongs to [`crate::lunar_net::auth`]; this module is the
//! request shape plus the injectable token source the REST client talks to.

use std::collections::VecDeque;
use std::fmt;
use std::sync::{Arc, Mutex};

use crate::lunar_net::endpoints::{ServiceEndpoints, X_INITIATOR_HEADER};

use super::ProfileShareError;

/// Authenticator service name for profile sharing (`xfnreccgbuixsy.java:54`).
pub const GAME_PROFILE_SHARE: &str = "GAME_PROFILE_SHARE";
/// Path the authenticator socket connects to (`wss://.../game`).
pub const AUTHENTICATOR_GAME_PATH: &str = "/game";

/// One authenticator token request: which service, and whether the cached
/// token is being bypassed after a 401.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProfileShareTokenRequest {
    pub force_refresh: bool,
}

impl ProfileShareTokenRequest {
    /// The normal first attempt: use the cached token provider.
    pub fn cached() -> Self {
        Self { force_refresh: false }
    }

    /// The retry after `HTTP 401`: force a fresh authenticator connection.
    pub fn forced() -> Self {
        Self { force_refresh: true }
    }

    /// The service name the JWT is issued for.
    pub fn service(&self) -> &'static str {
        GAME_PROFILE_SHARE
    }

    /// Headers the authenticator socket sends for this request.
    pub fn headers(&self) -> Vec<(String, String)> {
        vec![(X_INITIATOR_HEADER.to_string(), GAME_PROFILE_SHARE.to_string())]
    }

    /// `wss://authenticator.<domain>/game`.
    pub fn socket_url(&self, endpoints: &ServiceEndpoints) -> String {
        endpoints.authenticator_websocket_url()
    }
}

/// `Authorization: <jwt>` - the token is sent raw, never as `Bearer`.
pub fn authorization_header(token: &str) -> (String, String) {
    ("Authorization".to_string(), token.to_string())
}

/// Where a REST client gets the authenticator JWT from.
///
/// `cached_token` may serve a cached JWT; `fresh_token` must force a new
/// authenticator exchange. Both fail closed with a [`ProfileShareError`].
pub trait ShareTokenProvider {
    fn cached_token(&self) -> Result<String, ProfileShareError>;
    fn fresh_token(&self) -> Result<String, ProfileShareError>;
}

/// A provider that always returns the same token (both paths).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StaticShareToken {
    token: String,
}

impl StaticShareToken {
    pub fn new(token: impl Into<String>) -> Self {
        Self { token: token.into() }
    }
}

impl ShareTokenProvider for StaticShareToken {
    fn cached_token(&self) -> Result<String, ProfileShareError> {
        Ok(self.token.clone())
    }

    fn fresh_token(&self) -> Result<String, ProfileShareError> {
        Ok(self.token.clone())
    }
}

/// Which provider method a mock call used.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TokenSource {
    Cached,
    Fresh,
}

impl fmt::Display for TokenSource {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TokenSource::Cached => f.write_str("cached"),
            TokenSource::Fresh => f.write_str("fresh"),
        }
    }
}

#[derive(Debug, Default)]
struct MockTokenState {
    cached: VecDeque<Result<String, ProfileShareError>>,
    fresh: VecDeque<Result<String, ProfileShareError>>,
    calls: Vec<TokenSource>,
}

/// Scripted token source for tests: queue results, inspect the call order.
#[derive(Debug, Clone, Default)]
pub struct MockShareTokenProvider {
    state: Arc<Mutex<MockTokenState>>,
}

impl MockShareTokenProvider {
    pub fn new() -> Self {
        Self::default()
    }

    fn with_state<T>(&self, f: impl FnOnce(&mut MockTokenState) -> T) -> T {
        let mut state = self.state.lock().unwrap_or_else(|poison| poison.into_inner());
        f(&mut state)
    }

    pub fn push_cached(&self, token: impl Into<String>) {
        self.with_state(|state| state.cached.push_back(Ok(token.into())));
    }

    pub fn push_fresh(&self, token: impl Into<String>) {
        self.with_state(|state| state.fresh.push_back(Ok(token.into())));
    }

    pub fn push_cached_error(&self, error: ProfileShareError) {
        self.with_state(|state| state.cached.push_back(Err(error)));
    }

    pub fn push_fresh_error(&self, error: ProfileShareError) {
        self.with_state(|state| state.fresh.push_back(Err(error)));
    }

    /// The provider calls made so far, oldest first.
    pub fn calls(&self) -> Vec<TokenSource> {
        self.with_state(|state| state.calls.clone())
    }
}

impl ShareTokenProvider for MockShareTokenProvider {
    fn cached_token(&self) -> Result<String, ProfileShareError> {
        self.with_state(|state| {
            state.calls.push(TokenSource::Cached);
            state
                .cached
                .pop_front()
                .unwrap_or_else(|| Err(ProfileShareError::InvalidToken("mock has no cached token")))
        })
    }

    fn fresh_token(&self) -> Result<String, ProfileShareError> {
        self.with_state(|state| {
            state.calls.push(TokenSource::Fresh);
            state
                .fresh
                .pop_front()
                .unwrap_or_else(|| Err(ProfileShareError::InvalidToken("mock has no fresh token")))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lunar_net::endpoints::MapSource;
    use crate::lunar_net::endpoints::{resolve_endpoints, BuildMode};

    #[test]
    fn request_shape_is_game_profile_share() {
        let request = ProfileShareTokenRequest::cached();
        assert_eq!(request.service(), "GAME_PROFILE_SHARE");
        assert_eq!(
            request.headers(),
            vec![("X-Initiator".to_string(), "GAME_PROFILE_SHARE".to_string())]
        );
        assert!(!request.force_refresh);
        assert!(ProfileShareTokenRequest::forced().force_refresh);

        let endpoints = resolve_endpoints(&MapSource::new(), BuildMode::Debug).unwrap();
        assert_eq!(
            request.socket_url(&endpoints),
            "wss://authenticator.lunarclientprod.com/game"
        );
    }

    #[test]
    fn authorization_is_raw() {
        assert_eq!(
            authorization_header("header.payload.sig"),
            ("Authorization".to_string(), "header.payload.sig".to_string())
        );
        assert!(!authorization_header("x").1.starts_with("Bearer "));
    }

    #[test]
    fn mock_records_calls_and_fails_closed_when_empty() {
        let mock = MockShareTokenProvider::new();
        mock.push_cached("one");
        mock.push_fresh("two");
        assert_eq!(mock.cached_token().unwrap(), "one");
        assert_eq!(mock.fresh_token().unwrap(), "two");
        assert_eq!(mock.calls(), vec![TokenSource::Cached, TokenSource::Fresh]);
        assert!(matches!(mock.cached_token(), Err(ProfileShareError::InvalidToken(_))));
        assert!(matches!(mock.fresh_token(), Err(ProfileShareError::InvalidToken(_))));
        assert_eq!(
            mock.calls(),
            vec![
                TokenSource::Cached,
                TokenSource::Fresh,
                TokenSource::Cached,
                TokenSource::Fresh
            ]
        );
    }
}
