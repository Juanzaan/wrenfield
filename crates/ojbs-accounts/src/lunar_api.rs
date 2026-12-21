//! Lunar Client public/prod HTTP API client (`https://api.lunarclientprod.com`).
//!
//! Enumerated from the schema published at `https://api.lunarclientprod.com/openapi.json`
//! (OpenAPI 3.1.0, title "Lunar Client API", version `v1`). The schema documents exactly
//! three operations:
//!
//! | Method | Path | Auth | Success | Errors |
//! |---|---|---|---|---|
//! | `GET` | `/v1/user/{uuid}/appearance` | none (`x-public: true`) | `200 {"user": UserAppearance}`, 60 s cache | `404 {"user": null}`, `429 {"error":"RATE_LIMITED"}` |
//! | `POST` | `/v1/user/{uuid}/cosmetics` | `PartnerApiKey` bearer | `200 {"granted":[...]}` | `400 COSMETICS_NOT_GRANTABLE`, `401 UNAUTHORIZED`, `404 PLAYER_NOT_FOUND`, `429 RATE_LIMITED` |
//! | `DELETE` | `/v1/user/{uuid}/cosmetics` | `PartnerApiKey` bearer | `200 {"revoked":[...]}` | `401 UNAUTHORIZED`, `429 RATE_LIMITED` |
//!
//! There are no other paths in the schema: no server list, no cosmetics metadata catalogue,
//! no rank endpoint. The only auth it documents is the partner bearer key; the public
//! appearance endpoint is keyless.
//!
//! Behaviour mirrors `ojbs-core`'s appearance cache rules and `research/66` A1.7:
//!
//! - 60 s cache keyed by canonical lowercase hyphenated UUID, including negative cache
//!   entries for `{"user": null}` (stored for the same 60 s TTL).
//! - `429` starts a backoff window: `Retry-After` seconds if present (capped at
//!   [`MAX_RATE_LIMIT_BACKOFF_MS`]), otherwise [`DEFAULT_RATE_LIMIT_BACKOFF_MS`] (60 s).
//!   While the window is open, calls fail closed with [`ApiError::Backoff`] before any
//!   transport call; a fresh cache entry is still served.
//! - API HTTP timeouts are the client's 10 s connect / 10 s request; responses are read
//!   through a [`MAX_RESPONSE_BYTES`] (1 MiB) cap and oversized bodies are rejected unread.
//! - The transport is injected through [`HttpTransport`]; tests use [`MockHttpTransport`]
//!   and never touch the network. [`UreqHttpTransport`] is the real implementation.

use std::collections::{BTreeMap, VecDeque};
use std::fmt;
use std::io::Read;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::limits::{
    json_depth, MAX_ACCESS_TOKEN_BYTES, MAX_HTTP_BODY_BYTES, MAX_JSON_DEPTH, MAX_RESPONSE_BYTES,
};
use crate::lunar_net::endpoints::MAX_ENDPOINT_BYTES;
use crate::redact::{redact, redacted_secret};

// ---------------------------------------------------------------------------
// Endpoint, limit and timeout constants
// ---------------------------------------------------------------------------

/// Production API base URL (schema `servers[0].url`).
pub const API_BASE: &str = "https://api.lunarclientprod.com";
/// Path template for the public appearance lookup.
pub const APPEARANCE_PATH_TEMPLATE: &str = "/v1/user/{uuid}/appearance";
/// Path template for partner cosmetic grant/revoke.
pub const COSMETICS_PATH_TEMPLATE: &str = "/v1/user/{uuid}/cosmetics";
/// Development API base (`devServices=yes` in the client, `research/66` A1.1).
pub const API_BASE_DEV: &str = "https://api.lunarclientdev.com";

/// Schema error code for HTTP 429.
pub const ERROR_RATE_LIMITED: &str = "RATE_LIMITED";
/// Schema error code for HTTP 401 on partner endpoints.
pub const ERROR_UNAUTHORIZED: &str = "UNAUTHORIZED";
/// Schema error code for HTTP 404 on partner endpoints.
pub const ERROR_PLAYER_NOT_FOUND: &str = "PLAYER_NOT_FOUND";
/// Schema error code for HTTP 400 when a partner cannot grant the requested cosmetics.
pub const ERROR_COSMETICS_NOT_GRANTABLE: &str = "COSMETICS_NOT_GRANTABLE";

/// Official appearance cache lifetime in milliseconds (schema: "cached for 60 seconds").
pub const APPEARANCE_CACHE_TTL_MS: u64 = 60_000;
/// Backoff applied after a rate-limit response when no usable `Retry-After` is supplied.
pub const DEFAULT_RATE_LIMIT_BACKOFF_MS: u64 = 60_000;
/// Upper bound on a `Retry-After`-driven backoff (15 minutes).
pub const MAX_RATE_LIMIT_BACKOFF_MS: u64 = 15 * 60_000;
/// Largest number of appearance entries kept in memory before the oldest is evicted.
pub const MAX_CACHE_ENTRIES: usize = 4096;
/// API HTTP connect timeout (client default, `research/66` A1.7).
pub const API_CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
/// API HTTP request timeout (client default, `research/66` A1.7).
pub const API_REQUEST_TIMEOUT: Duration = Duration::from_secs(10);
/// Largest API response body accepted (1 MiB, shared with the auth-flow limit).
pub const MAX_API_RESPONSE_BYTES: usize = MAX_RESPONSE_BYTES;

/// Schema `cosmeticIds` bounds.
pub const MAX_COSMETIC_IDS: usize = 50;
/// Schema `reason` length bounds (Unicode code points).
pub const MIN_REASON_CHARS: usize = 1;
pub const MAX_REASON_CHARS: usize = 256;
/// Largest ISO-8601 duration string accepted in a grant request.
pub const MAX_DURATION_BYTES: usize = 64;
/// Largest partner bearer token accepted.
pub const MAX_TOKEN_BYTES: usize = MAX_ACCESS_TOKEN_BYTES;
/// Longest error code string retained from an unexpected error body.
const MAX_ERROR_CODE_CHARS: usize = 128;

/// `User-Agent` sent with API requests.
pub const USER_AGENT: &str = concat!("ojbs-accounts/", env!("CARGO_PKG_VERSION"));

// ---------------------------------------------------------------------------
// HTTP transport abstraction
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HttpMethod {
    Get,
    Post,
    Delete,
}

impl HttpMethod {
    pub fn as_str(self) -> &'static str {
        match self {
            HttpMethod::Get => "GET",
            HttpMethod::Post => "POST",
            HttpMethod::Delete => "DELETE",
        }
    }
}

/// One outbound HTTP request. `Debug` redacts the `Authorization` header value.
#[derive(Clone, PartialEq, Eq)]
pub struct HttpRequest {
    pub method: HttpMethod,
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub body: Option<String>,
}

impl fmt::Debug for HttpRequest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let headers: Vec<(String, String)> = self
            .headers
            .iter()
            .map(|(name, value)| {
                if name.eq_ignore_ascii_case("authorization") {
                    (name.clone(), redacted_secret(value.len()))
                } else {
                    (name.clone(), value.clone())
                }
            })
            .collect();
        f.debug_struct("HttpRequest")
            .field("method", &self.method)
            .field("url", &self.url)
            .field("headers", &headers)
            .field("body", &self.body)
            .finish()
    }
}

/// One HTTP response with the raw body up to (and possibly one byte past) the cap.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HttpResponse {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

impl HttpResponse {
    pub fn json(status: u16, body: impl Into<String>) -> Self {
        Self {
            status,
            headers: vec![("content-type".to_string(), "application/json".to_string())],
            body: body.into().into_bytes(),
        }
    }

    pub fn with_header(mut self, name: &str, value: &str) -> Self {
        self.headers.push((name.to_string(), value.to_string()));
        self
    }

    pub fn header(&self, name: &str) -> Option<&str> {
        header_value(&self.headers, name)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransportError {
    pub detail: String,
}

impl TransportError {
    pub fn new(detail: impl Into<String>) -> Self {
        Self { detail: detail.into() }
    }
}

impl fmt::Display for TransportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "HTTP transport error: {}", self.detail)
    }
}

impl std::error::Error for TransportError {}

/// Injected transport. Production uses [`UreqHttpTransport`]; tests use
/// [`MockHttpTransport`]. Implementations must not follow redirects or exceed the
/// response cap silently.
pub trait HttpTransport: Send + Sync {
    fn execute(&self, request: &HttpRequest) -> Result<HttpResponse, TransportError>;
}

/// Real `ureq` transport: 10 s connect/read/write timeouts, no redirects, bounded read.
#[derive(Debug, Clone, Copy, Default)]
pub struct UreqHttpTransport;

impl HttpTransport for UreqHttpTransport {
    fn execute(&self, request: &HttpRequest) -> Result<HttpResponse, TransportError> {
        let agent = ureq::AgentBuilder::new()
            .timeout_connect(API_CONNECT_TIMEOUT)
            .timeout_read(API_REQUEST_TIMEOUT)
            .timeout_write(API_REQUEST_TIMEOUT)
            .timeout(API_REQUEST_TIMEOUT)
            // Redirects are not followed: the partner bearer must not travel to another host.
            .redirects(0)
            .build();
        let mut pending = match request.method {
            HttpMethod::Get => agent.get(&request.url),
            HttpMethod::Post => agent.post(&request.url),
            HttpMethod::Delete => agent.request("DELETE", &request.url),
        };
        for (name, value) in &request.headers {
            pending = pending.set(name, value);
        }
        let result = match &request.body {
            Some(body) => pending.send_string(body),
            None => pending.call(),
        };
        let (status, response) = match result {
            Ok(response) => (response.status(), response),
            Err(ureq::Error::Status(status, response)) => (status, response),
            Err(ureq::Error::Transport(error)) => {
                return Err(TransportError::new(redact(&error.to_string())));
            }
        };
        let headers: Vec<(String, String)> = response
            .headers_names()
            .into_iter()
            .filter_map(|name| {
                let value = response.header(&name)?.to_string();
                Some((name, value))
            })
            .collect();
        // Read one byte past the cap so the caller can distinguish "at the cap" from "over it".
        // The transport bound is the largest body any client needs (the 9 MiB profile-share
        // download); each client still rejects bodies over its own cap.
        let mut body = Vec::new();
        response
            .into_reader()
            .take((MAX_HTTP_BODY_BYTES + 1) as u64)
            .read_to_end(&mut body)
            .map_err(|error| TransportError::new(redact(&error.to_string())))?;
        Ok(HttpResponse { status, headers, body })
    }
}

// ---------------------------------------------------------------------------
// Mock transport (always available, no network)
// ---------------------------------------------------------------------------

#[derive(Debug, Default)]
struct MockHttpState {
    responses: VecDeque<Result<HttpResponse, TransportError>>,
    requests: Vec<HttpRequest>,
}

/// Scripted in-memory transport: queue responses, inspect recorded requests.
#[derive(Debug, Clone, Default)]
pub struct MockHttpTransport {
    state: Arc<Mutex<MockHttpState>>,
}

impl MockHttpTransport {
    pub fn new() -> Self {
        Self::default()
    }

    fn with_state<T>(&self, f: impl FnOnce(&mut MockHttpState) -> T) -> T {
        let mut state = self.state.lock().unwrap_or_else(|poison| poison.into_inner());
        f(&mut state)
    }

    pub fn push(&self, response: Result<HttpResponse, TransportError>) {
        self.with_state(|state| state.responses.push_back(response));
    }

    pub fn push_response(&self, response: HttpResponse) {
        self.push(Ok(response));
    }

    pub fn push_json(&self, status: u16, body: impl Into<String>) {
        self.push_response(HttpResponse::json(status, body));
    }

    pub fn push_error(&self, error: TransportError) {
        self.push(Err(error));
    }

    pub fn pending(&self) -> usize {
        self.with_state(|state| state.responses.len())
    }

    pub fn requests(&self) -> Vec<HttpRequest> {
        self.with_state(|state| state.requests.clone())
    }

    pub fn request_count(&self) -> usize {
        self.with_state(|state| state.requests.len())
    }
}

impl HttpTransport for MockHttpTransport {
    fn execute(&self, request: &HttpRequest) -> Result<HttpResponse, TransportError> {
        self.with_state(|state| {
            state.requests.push(request.clone());
            state
                .responses
                .pop_front()
                .unwrap_or_else(|| Err(TransportError::new("mock transport has no scripted response")))
        })
    }
}

// ---------------------------------------------------------------------------
// Schema types
// ---------------------------------------------------------------------------

/// `rank` object in `UserAppearance`. `id` is `"NONE"` for unranked players.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Rank {
    pub id: String,
    pub name: String,
    pub color_hex: String,
}

/// `equippedBadge` object (`null` when none is equipped).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct EquippedBadge {
    pub id: i64,
    pub name: String,
    pub image_url: String,
}

/// One equipped cosmetic in `UserAppearance.cosmetics`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct EquippedCosmetic {
    pub id: i64,
    pub name: String,
    pub category: String,
    pub image_url: String,
}

/// `UserAppearance` schema object returned inside `{"user": ...}`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct UserAppearance {
    pub uuid: String,
    pub username: String,
    pub rank: Rank,
    pub logo_color_hex: String,
    pub lunar_plus_color_hex: Option<String>,
    pub equipped_badge: Option<EquippedBadge>,
    pub cosmetics: Vec<EquippedCosmetic>,
}

/// `GET /v1/user/{uuid}/appearance` body. `user: None` is the documented negative answer.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct AppearanceResponse {
    pub user: Option<UserAppearance>,
}

impl AppearanceResponse {
    /// Strict envelope parse: the `user` key must be present (null or an object).
    pub fn from_json_str(text: &str) -> Result<Self, ApiError> {
        let response = parse_appearance_bytes(text.as_bytes())?;
        match response {
            Some(user) => Ok(Self { user: Some(user) }),
            None => Ok(Self { user: None }),
        }
    }
}

/// `POST /v1/user/{uuid}/cosmetics` request body.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GrantCosmeticsRequest {
    pub cosmetic_ids: Vec<i64>,
    pub reason: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duration: Option<String>,
}

impl GrantCosmeticsRequest {
    pub fn new(cosmetic_ids: Vec<i64>, reason: impl Into<String>) -> Self {
        Self { cosmetic_ids, reason: reason.into(), duration: None }
    }

    pub fn with_duration(mut self, duration: impl Into<String>) -> Self {
        self.duration = Some(duration.into());
        self
    }

    /// Validates the schema bounds before any network call.
    pub fn validate(&self) -> Result<(), ApiError> {
        validate_cosmetic_ids(&self.cosmetic_ids)?;
        validate_reason(&self.reason)?;
        if let Some(duration) = &self.duration {
            if !is_iso8601_duration(duration) {
                return Err(ApiError::InvalidRequest(
                    "duration must be an ISO 8601 duration such as P7D",
                ));
            }
        }
        Ok(())
    }
}

/// `DELETE /v1/user/{uuid}/cosmetics` request body.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RevokeCosmeticsRequest {
    pub cosmetic_ids: Vec<i64>,
    pub reason: String,
}

impl RevokeCosmeticsRequest {
    pub fn new(cosmetic_ids: Vec<i64>, reason: impl Into<String>) -> Self {
        Self { cosmetic_ids, reason: reason.into() }
    }

    /// Validates the schema bounds before any network call.
    pub fn validate(&self) -> Result<(), ApiError> {
        validate_cosmetic_ids(&self.cosmetic_ids)?;
        validate_reason(&self.reason)?;
        Ok(())
    }
}

/// `POST /v1/user/{uuid}/cosmetics` 200 response.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct GrantCosmeticsResponse {
    pub granted: Vec<i64>,
}

/// `DELETE /v1/user/{uuid}/cosmetics` 200 response.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct RevokeCosmeticsResponse {
    pub revoked: Vec<i64>,
}

/// Generic `{"error": "...", "cosmeticIds": [...]}` body used by partner error replies.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ApiErrorBody {
    pub error: Option<String>,
    pub cosmetic_ids: Vec<i64>,
}

/// `{"error":"RATE_LIMITED"}` body on HTTP 429.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct RateLimitedBody {
    pub error: String,
}

// ---------------------------------------------------------------------------
// Errors
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ApiError {
    InvalidUuid,
    InvalidRequest(&'static str),
    InvalidBaseUrl(&'static str),
    MissingToken,
    InvalidToken(&'static str),
    Transport(String),
    ResponseTooLarge { limit: usize },
    MalformedResponse(String),
    RateLimited { retry_after_ms: u64, until_ms: u64 },
    Backoff { until_ms: u64 },
    Unauthorized,
    PlayerNotFound,
    CosmeticsNotGrantable { cosmetic_ids: Vec<i64> },
    ServerError { status: u16 },
    Http { status: u16, error_code: Option<String> },
}

impl fmt::Display for ApiError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ApiError::InvalidUuid => write!(f, "UUID must be 32 hex digits or hyphenated 36-char form"),
            ApiError::InvalidRequest(reason) => write!(f, "request is invalid: {reason}"),
            ApiError::InvalidBaseUrl(reason) => write!(f, "API base URL is invalid: {reason}"),
            ApiError::MissingToken => write!(f, "partner API token is required for this endpoint"),
            ApiError::InvalidToken(reason) => write!(f, "partner API token is invalid: {reason}"),
            ApiError::Transport(detail) => write!(f, "HTTP transport error: {detail}"),
            ApiError::ResponseTooLarge { limit } => {
                write!(f, "API response is larger than {limit} bytes")
            }
            ApiError::MalformedResponse(detail) => write!(f, "API response is malformed: {detail}"),
            ApiError::RateLimited { retry_after_ms, until_ms } => write!(
                f,
                "Lunar API rate limit hit; retry after {retry_after_ms} ms (until {until_ms})"
            ),
            ApiError::Backoff { until_ms } => {
                write!(f, "Lunar API backoff is active until {until_ms}")
            }
            ApiError::Unauthorized => write!(f, "Lunar API rejected the partner token (UNAUTHORIZED)"),
            ApiError::PlayerNotFound => {
                write!(f, "no player with this UUID has joined Lunar Client (PLAYER_NOT_FOUND)")
            }
            ApiError::CosmeticsNotGrantable { cosmetic_ids } => write!(
                f,
                "partner cannot grant cosmetics: {cosmetic_ids:?} (COSMETICS_NOT_GRANTABLE)"
            ),
            ApiError::ServerError { status } => {
                write!(f, "Lunar API server error (HTTP {status})")
            }
            ApiError::Http { status, error_code } => match error_code {
                Some(code) => write!(f, "Lunar API returned HTTP {status} ({code})"),
                None => write!(f, "Lunar API returned HTTP {status}"),
            },
        }
    }
}

impl std::error::Error for ApiError {}

// ---------------------------------------------------------------------------
// Cache state
// ---------------------------------------------------------------------------

/// One cached appearance lookup. `appearance: None` is a negative entry (`{"user": null}`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct AppearanceCacheEntry {
    pub uuid: String,
    pub fetched_ms: u64,
    pub appearance: Option<UserAppearance>,
}

impl Default for AppearanceCacheEntry {
    fn default() -> Self {
        Self { uuid: String::new(), fetched_ms: 0, appearance: None }
    }
}

#[derive(Debug, Default)]
struct ApiState {
    entries: BTreeMap<String, AppearanceCacheEntry>,
    backoff_until_ms: u64,
    last_error: Option<String>,
}

// ---------------------------------------------------------------------------
// Client
// ---------------------------------------------------------------------------

/// Lunar public HTTP API client over an injected [`HttpTransport`].
pub struct LunarApi<T: HttpTransport> {
    transport: T,
    base_url: String,
    state: Mutex<ApiState>,
}

impl<T: HttpTransport> LunarApi<T> {
    /// Client against the production API ([`API_BASE`]).
    pub fn new(transport: T) -> Self {
        Self { transport, base_url: API_BASE.to_string(), state: Mutex::new(ApiState::default()) }
    }

    /// Client against a custom base URL (development API or a local test rig).
    /// Accepts `http://` or `https://` only; trailing slashes are stripped.
    pub fn with_base_url(transport: T, base_url: &str) -> Result<Self, ApiError> {
        let base_url = normalize_base_url(base_url)?;
        Ok(Self { transport, base_url, state: Mutex::new(ApiState::default()) })
    }

    pub fn base_url(&self) -> &str {
        &self.base_url
    }

    pub fn transport(&self) -> &T {
        &self.transport
    }

    fn lock_state(&self) -> MutexGuard<'_, ApiState> {
        self.state.lock().unwrap_or_else(|poison| poison.into_inner())
    }

    /// Fresh cached appearance (negative entries return `Some(None)`). Does not touch the network.
    pub fn cached_appearance(&self, uuid: &str, now_ms: u64) -> Option<Option<UserAppearance>> {
        let key = normalize_uuid(uuid)?;
        let state = self.lock_state();
        lookup_fresh(&state, &key, now_ms)
    }

    /// Unix ms until which rate-limit backoff blocks requests (`0` when clear).
    pub fn backoff_until_ms(&self) -> u64 {
        self.lock_state().backoff_until_ms
    }

    /// Last rate-limit/transport error recorded in the cache state, if any.
    pub fn last_error(&self) -> Option<String> {
        self.lock_state().last_error.clone()
    }

    // -- Public appearance endpoint -----------------------------------------

    /// `GET /v1/user/{uuid}/appearance` with 60 s cache and negative caching for
    /// `{"user": null}`. Returns `Ok(None)` when the API says the player has no Lunar profile.
    pub fn appearance(&self, uuid: &str, now_ms: u64) -> Result<Option<UserAppearance>, ApiError> {
        let key = normalize_uuid(uuid).ok_or(ApiError::InvalidUuid)?;
        {
            let state = self.lock_state();
            if let Some(hit) = lookup_fresh(&state, &key, now_ms) {
                return Ok(hit);
            }
            if now_ms < state.backoff_until_ms {
                return Err(ApiError::Backoff { until_ms: state.backoff_until_ms });
            }
        }

        let request = HttpRequest {
            method: HttpMethod::Get,
            url: format!("{}/v1/user/{}/appearance", self.base_url, key),
            headers: base_headers(),
            body: None,
        };
        let response = self.execute(&request)?;
        check_response_size(&response)?;

        match response.status {
            200 | 404 => {
                let appearance = parse_appearance_bytes(&response.body)?;
                if response.status == 404 && appearance.is_some() {
                    // Schema: 404 is only `{"user": null}`. A non-null user on 404 is malformed.
                    return Err(ApiError::MalformedResponse(
                        "404 response carried a non-null user".to_string(),
                    ));
                }
                {
                    let mut state = self.lock_state();
                    insert_entry(&mut state, &key, appearance.clone(), now_ms);
                    state.backoff_until_ms = 0;
                    state.last_error = None;
                }
                Ok(appearance)
            }
            429 => Err(self.record_rate_limit(&response, now_ms)),
            401 => Err(ApiError::Unauthorized),
            500..=599 => Err(ApiError::ServerError { status: response.status }),
            status => Err(ApiError::Http {
                status,
                error_code: parse_error_code(&response.body),
            }),
        }
    }

    // -- Partner cosmetics endpoints ----------------------------------------

    /// `POST /v1/user/{uuid}/cosmetics` — grants partner cosmetics to a player.
    /// `token` is the partner bearer key; `None` fails closed with [`ApiError::MissingToken`].
    pub fn grant_cosmetics(
        &self,
        uuid: &str,
        request: &GrantCosmeticsRequest,
        token: Option<&str>,
        now_ms: u64,
    ) -> Result<GrantCosmeticsResponse, ApiError> {
        let key = normalize_uuid(uuid).ok_or(ApiError::InvalidUuid)?;
        let token = validate_token(token)?;
        request.validate()?;
        self.ensure_not_in_backoff(now_ms)?;

        let body = serde_json::to_string(request).map_err(|_| {
            ApiError::InvalidRequest("grant request could not be serialized")
        })?;
        let http_request = HttpRequest {
            method: HttpMethod::Post,
            url: format!("{}/v1/user/{}/cosmetics", self.base_url, key),
            headers: partner_headers(&token),
            body: Some(body),
        };
        let response = self.execute(&http_request)?;
        check_response_size(&response)?;
        if response.status != 200 {
            return Err(self.partner_failure(&response, now_ms));
        }
        let parsed = parse_granted(&response.body)?;
        self.record_success();
        Ok(parsed)
    }

    /// `DELETE /v1/user/{uuid}/cosmetics` — revokes active partner grants for a player.
    /// `token` is the partner bearer key; `None` fails closed with [`ApiError::MissingToken`].
    pub fn revoke_cosmetics(
        &self,
        uuid: &str,
        request: &RevokeCosmeticsRequest,
        token: Option<&str>,
        now_ms: u64,
    ) -> Result<RevokeCosmeticsResponse, ApiError> {
        let key = normalize_uuid(uuid).ok_or(ApiError::InvalidUuid)?;
        let token = validate_token(token)?;
        request.validate()?;
        self.ensure_not_in_backoff(now_ms)?;

        let body = serde_json::to_string(request).map_err(|_| {
            ApiError::InvalidRequest("revoke request could not be serialized")
        })?;
        let http_request = HttpRequest {
            method: HttpMethod::Delete,
            url: format!("{}/v1/user/{}/cosmetics", self.base_url, key),
            headers: partner_headers(&token),
            body: Some(body),
        };
        let response = self.execute(&http_request)?;
        check_response_size(&response)?;
        if response.status != 200 {
            return Err(self.partner_failure(&response, now_ms));
        }
        let parsed = parse_revoked(&response.body)?;
        self.record_success();
        Ok(parsed)
    }

    // -- Internal plumbing ---------------------------------------------------

    fn execute(&self, request: &HttpRequest) -> Result<HttpResponse, ApiError> {
        self.transport.execute(request).map_err(|error| ApiError::Transport(error.detail))
    }

    fn ensure_not_in_backoff(&self, now_ms: u64) -> Result<(), ApiError> {
        let state = self.lock_state();
        if now_ms < state.backoff_until_ms {
            return Err(ApiError::Backoff { until_ms: state.backoff_until_ms });
        }
        Ok(())
    }

    fn record_success(&self) {
        let mut state = self.lock_state();
        state.backoff_until_ms = 0;
        state.last_error = None;
    }

    fn record_rate_limit(&self, response: &HttpResponse, now_ms: u64) -> ApiError {
        let retry_after_ms = retry_after_ms(&response.headers)
            .unwrap_or(DEFAULT_RATE_LIMIT_BACKOFF_MS);
        let until_ms = now_ms.saturating_add(retry_after_ms);
        let mut state = self.lock_state();
        state.backoff_until_ms = state.backoff_until_ms.max(until_ms);
        state.last_error = Some(format!("HTTP 429 {ERROR_RATE_LIMITED}"));
        ApiError::RateLimited { retry_after_ms, until_ms: state.backoff_until_ms }
    }

    fn partner_failure(&self, response: &HttpResponse, now_ms: u64) -> ApiError {
        match response.status {
            400 => match parse_grant_error(&response.body) {
                Ok(ApiError::CosmeticsNotGrantable { cosmetic_ids }) => {
                    ApiError::CosmeticsNotGrantable { cosmetic_ids }
                }
                Ok(other) => other,
                Err(error) => error,
            },
            401 => ApiError::Unauthorized,
            404 => ApiError::PlayerNotFound,
            429 => self.record_rate_limit(response, now_ms),
            500..=599 => ApiError::ServerError { status: response.status },
            status => ApiError::Http {
                status,
                error_code: parse_error_code(&response.body),
            },
        }
    }
}

// ---------------------------------------------------------------------------
// Validation and normalization helpers
// ---------------------------------------------------------------------------

/// Canonical lowercase hyphenated UUID. Accepts 32-hex or 36-char hyphenated input;
/// mirrors `ojbs-core::cosmetics::normalize_uuid`.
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

/// Validates and trims an API base URL (`http`/`https`, host, no credentials,
/// query or fragment). Shared with the profile-share client.
pub(crate) fn normalize_base_url(raw: &str) -> Result<String, ApiError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(ApiError::InvalidBaseUrl("empty URL"));
    }
    if trimmed.len() > MAX_ENDPOINT_BYTES {
        return Err(ApiError::InvalidBaseUrl("longer than 2048 bytes"));
    }
    if trimmed.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err(ApiError::InvalidBaseUrl("contains whitespace or control characters"));
    }
    let Some((scheme, rest)) = trimmed.split_once("://") else {
        return Err(ApiError::InvalidBaseUrl("missing scheme"));
    };
    if !matches!(scheme.to_ascii_lowercase().as_str(), "http" | "https") {
        return Err(ApiError::InvalidBaseUrl("HTTP services need an http:// or https:// URL"));
    }
    let authority = rest.split('/').next().unwrap_or("");
    if authority.is_empty() || authority.starts_with(':') {
        return Err(ApiError::InvalidBaseUrl("missing host"));
    }
    if authority.contains('@') {
        return Err(ApiError::InvalidBaseUrl("credentials in URL are not allowed"));
    }
    if trimmed.contains('?') || trimmed.contains('#') {
        return Err(ApiError::InvalidBaseUrl("query or fragment is not allowed"));
    }
    Ok(trimmed.trim_end_matches('/').to_string())
}

fn validate_token(token: Option<&str>) -> Result<String, ApiError> {
    let token = token.ok_or(ApiError::MissingToken)?;
    if token.is_empty() {
        return Err(ApiError::InvalidToken("empty token"));
    }
    if token.len() > MAX_TOKEN_BYTES {
        return Err(ApiError::InvalidToken("token is too long"));
    }
    if token.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err(ApiError::InvalidToken("token contains whitespace or control characters"));
    }
    Ok(token.to_string())
}

fn validate_cosmetic_ids(ids: &[i64]) -> Result<(), ApiError> {
    if ids.is_empty() || ids.len() > MAX_COSMETIC_IDS {
        return Err(ApiError::InvalidRequest(
            "cosmeticIds must contain between 1 and 50 ids",
        ));
    }
    if ids.iter().any(|&id| id <= 0) {
        return Err(ApiError::InvalidRequest("cosmeticIds must all be positive integers"));
    }
    Ok(())
}

fn validate_reason(reason: &str) -> Result<(), ApiError> {
    let len = reason.chars().count();
    if !(MIN_REASON_CHARS..=MAX_REASON_CHARS).contains(&len) {
        return Err(ApiError::InvalidRequest(
            "reason must be between 1 and 256 characters",
        ));
    }
    Ok(())
}

/// Lightweight ISO-8601 duration check for the `duration` request field (e.g. `P7D`,
/// `PT12H`, `P1DT2H30M`). Positive durations only; rejects anything malformed.
pub fn is_iso8601_duration(value: &str) -> bool {
    if value.is_empty() || value.len() > MAX_DURATION_BYTES {
        return false;
    }
    let bytes = value.as_bytes();
    if bytes[0] != b'P' {
        return false;
    }
    let mut i = 1;
    if i >= bytes.len() {
        return false;
    }
    let mut in_time = false;
    let mut seen_component = false;
    let mut last_date: Option<usize> = None;
    let mut last_time: Option<usize> = None;
    const DATE_ORDER: &str = "YMWD";
    const TIME_ORDER: &str = "HMS";

    while i < bytes.len() {
        if bytes[i] == b'T' {
            if in_time || seen_component && last_date.is_none() {
                return false;
            }
            in_time = true;
            i += 1;
            if i >= bytes.len() {
                return false;
            }
            continue;
        }
        let start = i;
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            i += 1;
        }
        if i == start {
            return false;
        }
        if i < bytes.len() && (bytes[i] == b'.' || bytes[i] == b',') {
            i += 1;
            let frac_start = i;
            while i < bytes.len() && bytes[i].is_ascii_digit() {
                i += 1;
            }
            if i == frac_start {
                return false;
            }
        }
        if i >= bytes.len() {
            return false;
        }
        let designator = bytes[i] as char;
        let order = if in_time { TIME_ORDER } else { DATE_ORDER };
        let Some(pos) = order.find(designator) else {
            return false;
        };
        let slot = if in_time { &mut last_time } else { &mut last_date };
        if let Some(prev) = *slot {
            if pos <= prev {
                return false;
            }
        }
        *slot = Some(pos);
        seen_component = true;
        i += 1;
    }
    seen_component
}

// ---------------------------------------------------------------------------
// Parsing helpers
// ---------------------------------------------------------------------------

fn header_value<'a>(headers: &'a [(String, String)], name: &str) -> Option<&'a str> {
    headers
        .iter()
        .find(|(key, _)| key.eq_ignore_ascii_case(name))
        .map(|(_, value)| value.as_str())
}

fn retry_after_ms(headers: &[(String, String)]) -> Option<u64> {
    let raw = header_value(headers, "retry-after")?.trim();
    let seconds: u64 = raw.parse().ok()?;
    Some(seconds.saturating_mul(1000).min(MAX_RATE_LIMIT_BACKOFF_MS))
}

fn base_headers() -> Vec<(String, String)> {
    vec![
        ("Accept".to_string(), "application/json".to_string()),
        ("User-Agent".to_string(), USER_AGENT.to_string()),
    ]
}

fn partner_headers(token: &str) -> Vec<(String, String)> {
    let mut headers = base_headers();
    headers.push(("Content-Type".to_string(), "application/json".to_string()));
    headers.push(("Authorization".to_string(), format!("Bearer {token}")));
    headers
}

fn check_response_size(response: &HttpResponse) -> Result<(), ApiError> {
    if response.body.len() > MAX_RESPONSE_BYTES {
        return Err(ApiError::ResponseTooLarge { limit: MAX_RESPONSE_BYTES });
    }
    Ok(())
}

fn parse_json_value(body: &[u8]) -> Result<Value, ApiError> {
    let text = std::str::from_utf8(body)
        .map_err(|_| ApiError::MalformedResponse("response body is not UTF-8".to_string()))?;
    let text = text.trim_start_matches('\u{feff}');
    if text.trim().is_empty() {
        return Err(ApiError::MalformedResponse("empty response body".to_string()));
    }
    let value: Value = serde_json::from_str(text)
        .map_err(|error| ApiError::MalformedResponse(format!("invalid JSON: {error}")))?;
    if json_depth(&value) > MAX_JSON_DEPTH {
        return Err(ApiError::MalformedResponse("JSON nesting is too deep".to_string()));
    }
    Ok(value)
}

/// Parses an appearance envelope. Requires the top-level `user` key; `null` is the negative
/// answer, an object is deserialized tolerantly (`#[serde(default)]`, unknown fields ignored).
fn parse_appearance_bytes(body: &[u8]) -> Result<Option<UserAppearance>, ApiError> {
    let value = parse_json_value(body)?;
    let object = value
        .as_object()
        .ok_or_else(|| ApiError::MalformedResponse("expected a JSON object".to_string()))?;
    let user = object
        .get("user")
        .ok_or_else(|| ApiError::MalformedResponse("missing `user` field".to_string()))?;
    if user.is_null() {
        return Ok(None);
    }
    let appearance: UserAppearance = serde_json::from_value(user.clone())
        .map_err(|error| ApiError::MalformedResponse(format!("invalid user appearance: {error}")))?;
    Ok(Some(appearance))
}

fn parse_granted(body: &[u8]) -> Result<GrantCosmeticsResponse, ApiError> {
    let value = parse_json_value(body)?;
    let object = value
        .as_object()
        .ok_or_else(|| ApiError::MalformedResponse("expected a JSON object".to_string()))?;
    let granted = object
        .get("granted")
        .ok_or_else(|| ApiError::MalformedResponse("missing `granted` field".to_string()))?;
    let granted: Vec<i64> = serde_json::from_value(granted.clone())
        .map_err(|error| ApiError::MalformedResponse(format!("invalid `granted`: {error}")))?;
    Ok(GrantCosmeticsResponse { granted })
}

fn parse_revoked(body: &[u8]) -> Result<RevokeCosmeticsResponse, ApiError> {
    let value = parse_json_value(body)?;
    let object = value
        .as_object()
        .ok_or_else(|| ApiError::MalformedResponse("expected a JSON object".to_string()))?;
    let revoked = object
        .get("revoked")
        .ok_or_else(|| ApiError::MalformedResponse("missing `revoked` field".to_string()))?;
    let revoked: Vec<i64> = serde_json::from_value(revoked.clone())
        .map_err(|error| ApiError::MalformedResponse(format!("invalid `revoked`: {error}")))?;
    Ok(RevokeCosmeticsResponse { revoked })
}

/// Parses the documented 400 `COSMETICS_NOT_GRANTABLE` body (requires `error` and `cosmeticIds`).
fn parse_grant_error(body: &[u8]) -> Result<ApiError, ApiError> {
    let value = parse_json_value(body)?;
    let object = value
        .as_object()
        .ok_or_else(|| ApiError::MalformedResponse("expected a JSON object".to_string()))?;
    let code = object
        .get("error")
        .and_then(Value::as_str)
        .ok_or_else(|| ApiError::MalformedResponse("missing `error` field".to_string()))?;
    if code == ERROR_COSMETICS_NOT_GRANTABLE {
        let ids = object
            .get("cosmeticIds")
            .ok_or_else(|| ApiError::MalformedResponse("missing `cosmeticIds` field".to_string()))?;
        let ids: Vec<i64> = serde_json::from_value(ids.clone())
            .map_err(|error| ApiError::MalformedResponse(format!("invalid `cosmeticIds`: {error}")))?;
        return Ok(ApiError::CosmeticsNotGrantable { cosmetic_ids: ids });
    }
    Ok(ApiError::Http { status: 400, error_code: Some(truncate_code(code)) })
}

fn parse_error_code(body: &[u8]) -> Option<String> {
    let value = parse_json_value(body).ok()?;
    let code = value.get("error")?.as_str()?;
    if code.is_empty() {
        return None;
    }
    Some(truncate_code(code))
}

fn truncate_code(code: &str) -> String {
    code.chars().take(MAX_ERROR_CODE_CHARS).collect()
}

// ---------------------------------------------------------------------------
// Cache helpers
// ---------------------------------------------------------------------------

fn lookup_fresh(
    state: &ApiState,
    key: &str,
    now_ms: u64,
) -> Option<Option<UserAppearance>> {
    let entry = state.entries.get(key)?;
    if now_ms.saturating_sub(entry.fetched_ms) < APPEARANCE_CACHE_TTL_MS {
        Some(entry.appearance.clone())
    } else {
        None
    }
}

fn insert_entry(
    state: &mut ApiState,
    key: &str,
    appearance: Option<UserAppearance>,
    now_ms: u64,
) {
    if !state.entries.contains_key(key) && state.entries.len() >= MAX_CACHE_ENTRIES {
        if let Some(oldest) = state
            .entries
            .iter()
            .min_by_key(|(_, entry)| entry.fetched_ms)
            .map(|(oldest_key, _)| oldest_key.clone())
        {
            state.entries.remove(&oldest);
        }
    }
    state.entries.insert(
        key.to_string(),
        AppearanceCacheEntry {
            uuid: key.to_string(),
            fetched_ms: now_ms,
            appearance,
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn iso8601_duration_accepts_documented_and_rejects_garbage() {
        for good in ["P7D", "P1W", "PT12H", "P1DT2H30M", "PT0.5S", "P1Y2M3DT4H5M6S", "PT1,5H"] {
            assert!(is_iso8601_duration(good), "{good}");
        }
        for bad in ["", "P", "PT", "7D", "P7", "P7X", "P-7D", "P7D ", "P7D!", "P1D2Y", "pt5m", "P1HT"] {
            assert!(!is_iso8601_duration(bad), "{bad}");
        }
    }

    #[test]
    fn uuid_normalization_matches_core_rules() {
        let canonical = "3a870b6c-7b93-40e7-acb4-26f566360637";
        assert_eq!(normalize_uuid(canonical).as_deref(), Some(canonical));
        assert_eq!(
            normalize_uuid("3A870B6C7B9340E7ACB426F566360637").as_deref(),
            Some(canonical)
        );
        assert_eq!(
            normalize_uuid(" 3A870B6C-7B93-40E7-ACB4-26F566360637 ").as_deref(),
            Some(canonical)
        );
        for bad in ["", "abc", "3a870b6c7b9340e7acb426f56636063", "3a870b6c-7b93-40e7-acb4-26f56636063z", "3a870b6c_7b93_40e7_acb4_26f566360637", "3a870b6c-7b93-40e7-acb4-26f566360637extra"] {
            assert!(normalize_uuid(bad).is_none(), "{bad:?}");
        }
    }

    #[test]
    fn request_debug_redacts_authorization() {
        let request = HttpRequest {
            method: HttpMethod::Post,
            url: "https://api.lunarclientprod.com/v1/user/x/cosmetics".to_string(),
            headers: partner_headers("super-secret-partner-key"),
            body: None,
        };
        let debug = format!("{request:?}");
        assert!(!debug.contains("super-secret-partner-key"));
        assert!(debug.contains("redacted"));
    }

    #[test]
    fn base_url_validation() {
        assert_eq!(
            normalize_base_url("https://api.lunarclientprod.com/").unwrap(),
            API_BASE
        );
        assert_eq!(normalize_base_url("http://127.0.0.1:8080").unwrap(), "http://127.0.0.1:8080");
        for bad in [
            "",
            "ftp://example.com",
            "ws://127.0.0.1",
            "https://",
            "https://user:pass@example.com",
            "https://api.example.com?x=1",
            "https://api.example.com/#frag",
            "https://api.example.com/a b",
        ] {
            assert!(normalize_base_url(bad).is_err(), "{bad:?}");
        }
    }
}
