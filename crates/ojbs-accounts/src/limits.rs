//! Bounded-input limits shared by the account parsers.
//!
//! Every parser that reads attacker-controlled data (HTTP bodies, JWTs, token
//! fields, store files) checks one of these before allocating or recursing.

use serde_json::Value;

/// Largest HTTP response body accepted by the auth flows (1 MiB).
pub const MAX_RESPONSE_BYTES: usize = 1024 * 1024;

/// Largest HTTP body any transport in this crate reads (9 MiB): the
/// profile-share download cap (8 MiB upload plus zip overhead). Individual
/// clients still enforce their own smaller caps on the returned body.
pub const MAX_HTTP_BODY_BYTES: usize = 9 * 1024 * 1024;

/// Deepest JSON value accepted from a response or store file.
pub const MAX_JSON_DEPTH: usize = 32;

/// Largest JWT accepted for unverified claim reads.
pub const MAX_JWT_BYTES: usize = 16 * 1024;

/// Largest `accessToken` query value accepted from a SISU redirect.
pub const MAX_SISU_TOKEN_BYTES: usize = 64 * 1024;

/// Largest access token accepted or sent.
pub const MAX_ACCESS_TOKEN_BYTES: usize = 8 * 1024;

/// Largest Microsoft refresh token accepted or sent.
pub const MAX_REFRESH_TOKEN_BYTES: usize = 16 * 1024;

/// Largest account store file (ojbs or Lunar) read into memory.
pub const MAX_STORE_BYTES: usize = 16 * 1024 * 1024;

/// Largest redirect URL followed by the SISU chain.
pub const MAX_REDIRECT_BYTES: usize = 8 * 1024;

/// Clock skew tolerated when comparing token expiry against the local clock.
pub const CLOCK_SKEW_SECS: u64 = 120;

/// Nesting depth of a JSON value (scalars are depth 1).
pub fn json_depth(value: &Value) -> usize {
    match value {
        Value::Array(items) => 1 + items.iter().map(json_depth).max().unwrap_or(0),
        Value::Object(map) => 1 + map.values().map(json_depth).max().unwrap_or(0),
        _ => 1,
    }
}
