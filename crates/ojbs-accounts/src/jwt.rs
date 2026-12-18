//! Minecraft services access-token helpers and UTC timestamp conversion.
//!
//! Minecraft access tokens are JWTs: `header.payload.signature`, base64url encoded.
//! We only read the payload (unverified — the token is opaque to us; the server verifies it).
//! Claims used here: `xuid`, `exp`, `iat`, `sub`, `auth`.

use base64::Engine as _;
use serde_json::Value;

use crate::limits::MAX_JWT_BYTES;

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TokenClaims {
    pub xuid: Option<String>,
    pub exp: Option<u64>,
    pub iat: Option<u64>,
    pub sub: Option<String>,
    pub auth: Option<String>,
}

/// Decodes the payload segment of a JWT without verifying its signature.
pub fn decode_payload(jwt: &str) -> Option<Value> {
    let token = jwt.trim();
    // Access tokens are a couple of KiB; anything beyond the cap is not one.
    if token.is_empty() || token.len() > MAX_JWT_BYTES {
        return None;
    }
    let mut parts = token.split('.');
    let _header = parts.next()?;
    let payload = parts.next()?;
    let _signature = parts.next()?;
    if parts.next().is_some() || payload.is_empty() {
        return None;
    }
    let trimmed = payload.trim_end_matches('=');
    let bytes = base64::engine::general_purpose::URL_SAFE_NO_PAD
        .decode(trimmed)
        .ok()?;
    serde_json::from_slice(&bytes).ok()
}

/// True when the value has the three-segment JWT shape with a JSON object payload.
pub fn looks_like_jwt(token: &str) -> bool {
    decode_payload(token).map(|v| v.is_object()).unwrap_or(false)
}

fn string_claim(value: &Value, key: &str) -> Option<String> {
    match value.get(key) {
        Some(Value::String(s)) if !s.is_empty() => Some(s.clone()),
        Some(Value::Number(n)) => Some(n.to_string()),
        _ => None,
    }
}

fn number_claim(value: &Value, key: &str) -> Option<u64> {
    match value.get(key) {
        Some(Value::Number(n)) => n.as_u64(),
        Some(Value::String(s)) => s.trim().parse::<u64>().ok(),
        _ => None,
    }
}

pub fn token_claims(jwt: &str) -> Option<TokenClaims> {
    let value = decode_payload(jwt)?;
    if !value.is_object() {
        return None;
    }
    Some(TokenClaims {
        xuid: string_claim(&value, "xuid"),
        exp: number_claim(&value, "exp"),
        iat: number_claim(&value, "iat"),
        sub: string_claim(&value, "sub"),
        auth: string_claim(&value, "auth"),
    })
}

/// Seconds since the Unix epoch, or `None` when the token is not a readable JWT.
pub fn expiry_unix(jwt: &str) -> Option<u64> {
    token_claims(jwt).and_then(|c| c.exp)
}

pub fn xuid(jwt: &str) -> Option<String> {
    token_claims(jwt).and_then(|c| c.xuid)
}

pub fn now_unix() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

// ---------------------------------------------------------------------------
// ISO-8601 UTC timestamps (Lunar stores `"accessTokenExpiresAt": "2026-12-17T22:04:26.002Z"`)
// ---------------------------------------------------------------------------

/// Formats Unix seconds as `YYYY-MM-DDTHH:MM:SS.000Z`.
pub fn format_iso8601(unix_secs: u64) -> String {
    let days = (unix_secs / 86_400) as i64;
    let rem = unix_secs % 86_400;
    let (year, month, day) = civil_from_days(days);
    let hour = rem / 3600;
    let minute = (rem % 3600) / 60;
    let second = rem % 60;
    format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}.000Z")
}

/// Parses `YYYY-MM-DDTHH:MM:SS[.fff][Z|+HH:MM]` into Unix seconds.
/// A missing zone designator is treated as UTC.
///
/// Every slice is taken with `str::get` so hostile multibyte input cannot panic,
/// and the calendar date is round-tripped so impossible days (Feb 31) are rejected.
pub fn parse_iso8601(text: &str) -> Option<u64> {
    let s = text.trim();
    if s.len() < 19 {
        return None;
    }
    let b = s.as_bytes();
    if b.get(4) != Some(&b'-')
        || b.get(7) != Some(&b'-')
        || !matches!(b.get(10), Some(&b'T') | Some(&b't') | Some(&b' '))
        || b.get(13) != Some(&b':')
        || b.get(16) != Some(&b':')
    {
        return None;
    }
    let year: i64 = s.get(0..4)?.parse().ok()?;
    let month: u32 = s.get(5..7)?.parse().ok()?;
    let day: u32 = s.get(8..10)?.parse().ok()?;
    let hour: u64 = s.get(11..13)?.parse().ok()?;
    let minute: u64 = s.get(14..16)?.parse().ok()?;
    let second: u64 = s.get(17..19)?.parse().ok()?;
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) || hour > 23 || minute > 59 || second > 60 {
        return None;
    }
    let days = days_from_civil(year, month, day);
    if civil_from_days(days) != (year, month, day) {
        return None;
    }
    let mut rest = s.get(19..)?;
    if let Some(after_dot) = rest.strip_prefix('.') {
        let digits = after_dot.bytes().take_while(|c| c.is_ascii_digit()).count();
        if digits == 0 {
            return None;
        }
        rest = after_dot.get(digits..)?;
    }
    // Timezone suffix: Z, +HH:MM, -HH:MM, +HHMM.
    let offset_secs: i64 = if rest.is_empty() || rest == "Z" || rest == "z" {
        0
    } else if (rest.starts_with('+') || rest.starts_with('-')) && rest.len() >= 3 {
        let sign = if rest.starts_with('-') { -1 } else { 1 };
        let tz = rest.get(1..)?;
        let (oh, om, used): (i64, i64, usize) = if tz.len() >= 5 && tz.as_bytes().get(2) == Some(&b':') {
            (tz.get(0..2)?.parse().ok()?, tz.get(3..5)?.parse().ok()?, 5)
        } else if tz.len() >= 4 {
            (tz.get(0..2)?.parse().ok()?, tz.get(2..4)?.parse().ok()?, 4)
        } else {
            return None;
        };
        // Anything after the offset means this is not a timestamp.
        if !tz.get(used..)?.is_empty() {
            return None;
        }
        if oh > 23 || om > 59 {
            return None;
        }
        sign * (oh * 3600 + om * 60)
    } else {
        return None;
    };
    let secs = days * 86_400 + (hour * 3600 + minute * 60 + second) as i64 - offset_secs;
    if secs < 0 {
        return None;
    }
    Some(secs as u64)
}

fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

fn days_from_civil(y: i64, m: u32, d: u32) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = (y - era * 400) as u64;
    let mp = if m > 2 { m - 3 } else { m + 9 } as u64;
    let doy = (153 * mp + 2) / 5 + d as u64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe as i64 - 719_468
}

#[cfg(test)]
mod tests {
    use super::*;

    // {"xuid":"2535412473834935","agg":"Adult","sub":"abc","auth":"XBOX","exp":1797545066,"iat":1797458666}
    const SAMPLE_JWT: &str = "eyJhbGciOiJSUzI1NiJ9.eyJ4dWlkIjoiMjUzNTQxMjQ3MzgzNDkzNSIsImFnZyI6IkFkdWx0Iiwic3ViIjoiYWJjIiwiYXV0aCI6IlhCT1giLCJleHAiOjE3OTc1NDUwNjYsImlhdCI6MTc5NzQ1ODY2Nn0.c2lnbmF0dXJl";

    #[test]
    fn decodes_minecraft_access_token_claims() {
        assert!(looks_like_jwt(SAMPLE_JWT));
        let claims = token_claims(SAMPLE_JWT).unwrap();
        assert_eq!(claims.xuid.as_deref(), Some("2535412473834935"));
        assert_eq!(claims.exp, Some(1_797_545_066));
        assert_eq!(claims.iat, Some(1_797_458_666));
        assert_eq!(claims.sub.as_deref(), Some("abc"));
        assert_eq!(claims.auth.as_deref(), Some("XBOX"));
        assert_eq!(expiry_unix(SAMPLE_JWT), Some(1_797_545_066));
    }

    #[test]
    fn rejects_non_jwt_strings() {
        assert!(token_claims("not-a-jwt").is_none());
        assert!(token_claims("a.b").is_none());
        assert!(token_claims("a.b.c.d").is_none());
        assert!(!looks_like_jwt("eyJhbGciOiJIUzI1NiJ9."));
        assert!(token_claims("").is_none());
    }

    #[test]
    fn iso8601_round_trip() {
        for ts in [0u64, 1, 951_782_400, 1_797_468_266, 1_797_545_066, 4_102_444_800] {
            let text = format_iso8601(ts);
            assert_eq!(parse_iso8601(&text), Some(ts), "ts={ts} text={text}");
        }
        assert_eq!(format_iso8601(1_797_545_066), "2026-12-17T22:04:26.000Z");
        assert_eq!(format_iso8601(0), "1970-01-01T00:00:00.000Z");
    }

    #[test]
    fn iso8601_accepts_lunar_fractional_seconds_and_offsets() {
        assert_eq!(parse_iso8601("2026-12-17T22:04:26.002Z"), Some(1_797_545_066));
        assert_eq!(parse_iso8601("2026-12-17T22:04:26Z"), Some(1_797_545_066));
        assert_eq!(parse_iso8601("2026-12-17T23:04:26+01:00"), Some(1_797_545_066));
        assert_eq!(parse_iso8601("2026-12-17T17:04:26-0500"), Some(1_797_545_066));
        assert_eq!(parse_iso8601("2026-12-17T22:04:26.123456Z"), Some(1_797_545_066));
    }

    #[test]
    fn iso8601_rejects_garbage() {
        assert_eq!(parse_iso8601(""), None);
        assert_eq!(parse_iso8601("2026-12-17"), None);
        assert_eq!(parse_iso8601("2026-13-01T00:00:00Z"), None);
        assert_eq!(parse_iso8601("2026-12-17T25:00:00Z"), None);
        assert_eq!(parse_iso8601("2026-12-17T22:04:26+99:00"), None);
        assert_eq!(parse_iso8601("2026-12-17T22:04:26.abcZ"), None);
    }

    #[test]
    fn iso8601_rejects_trailing_garbage_after_the_zone() {
        assert_eq!(parse_iso8601("2026-12-17T22:04:26+01:00junk"), None);
        assert_eq!(parse_iso8601("2026-12-17T22:04:26+0100x"), None);
        assert_eq!(parse_iso8601("2026-12-17T22:04:26Zjunk"), None);
    }

    #[test]
    fn iso8601_rejects_impossible_calendar_days() {
        assert_eq!(parse_iso8601("2026-02-29T00:00:00Z"), None);
        assert_eq!(parse_iso8601("2026-02-31T00:00:00Z"), None);
        assert_eq!(parse_iso8601("2026-04-31T00:00:00Z"), None);
        assert!(parse_iso8601("2024-02-29T00:00:00Z").is_some());
    }

    #[test]
    fn iso8601_never_panics_on_multibyte_input() {
        // Each string puts a multibyte char where a fixed-width field is sliced.
        let cases = [
            "2026-12-17T22:04:€9Z",
            "202€-12-17T22:04:26Z",
            "2026-12-17T22:04:2€Z",
            "2026-12-17T22:04:26.€Z",
            "2026-12-17T22:04:26+0€:00",
            "2026-12-17T22:04:26+00:0€",
            "€€€€-€€-€€T€€:€€:€€Z",
        ];
        for text in cases {
            assert_eq!(parse_iso8601(text), None, "{text}");
        }
    }

    #[test]
    fn oversized_jwts_are_not_decoded() {
        let huge = format!(
            "eyJhbGciOiJub25lIn0.{}",
            "a".repeat(MAX_JWT_BYTES)
        );
        assert_eq!(decode_payload(&huge), None);
        assert!(!looks_like_jwt(&huge));
        assert_eq!(token_claims(&huge), None);
    }
}
