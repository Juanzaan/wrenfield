//! Secret redaction for logs, `Debug` output and error text.
//!
//! Structured `Debug` impls in this crate print tokens as [`redacted_secret`]
//! markers (length only). Free-form text that may embed credentials goes through
//! [`redact`], which scrubs JWT / Microsoft token shapes, `Bearer` values and
//! secret `key=value` pairs.

/// Marker for a known secret: only its length survives.
pub fn redacted_secret(len: usize) -> String {
    format!("<redacted {len} chars>")
}

/// Scrubs token-shaped runs and secret `key=value` pairs from free-form text.
pub fn redact(text: &str) -> String {
    let text = redact_key_values(text);
    redact_token_runs(&text)
}

fn redact_key_values(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = String::with_capacity(text.len());
    let mut copied = 0;
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'=' {
            let mut start = i;
            while start > 0 && is_key_char(bytes[start - 1]) {
                start -= 1;
            }
            let key = &text[start..i];
            if key_is_secret(key) {
                let value_start = i + 1;
                let mut end = value_start;
                while end < bytes.len() && !is_value_delim(bytes[end]) {
                    end += 1;
                }
                if end > value_start {
                    out.push_str(&text[copied..value_start]);
                    out.push_str(&redacted_secret(end - value_start));
                    copied = end;
                    i = end;
                    continue;
                }
            }
        }
        i += 1;
    }
    out.push_str(&text[copied..]);
    out
}

fn redact_token_runs(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while i < bytes.len() {
        if is_token_char(bytes[i]) {
            let start = i;
            while i < bytes.len() && is_token_char(bytes[i]) {
                i += 1;
            }
            let run = &text[start..i];
            if run_is_secret(run) || follows_secret_prefix(&text[..start]) {
                out.push_str(&redacted_secret(run.len()));
            } else {
                out.push_str(run);
            }
        } else {
            let ch = text[i..].chars().next().expect("index is a char boundary");
            out.push(ch);
            i += ch.len_utf8();
        }
    }
    out
}

fn key_is_secret(key: &str) -> bool {
    let normalized: String = key
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| c.to_ascii_lowercase())
        .collect();
    if normalized.is_empty() {
        return false;
    }
    normalized == "code"
        || normalized == "xsts"
        || ["token", "auth", "secret", "password", "cookie", "ticket"]
            .iter()
            .any(|hint| normalized.contains(hint))
}

fn is_key_char(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-' | b'.')
}

fn is_value_delim(byte: u8) -> bool {
    byte.is_ascii_whitespace()
        || matches!(byte, b'&' | b';' | b',' | b'"' | b'\'' | b'}' | b']' | b'>' | b'<' | b'#')
}

fn is_token_char(byte: u8) -> bool {
    byte.is_ascii_alphanumeric()
        || matches!(
            byte,
            b'.' | b'_' | b'-' | b'+' | b'/' | b'=' | b'*' | b'!' | b'$' | b'~'
        )
}

fn run_is_secret(run: &str) -> bool {
    if run.len() < 20 {
        return false;
    }
    // JWTs always start with the base64url of `{"` (`eyJ`) and have three segments.
    if run.starts_with("eyJ") && run.matches('.').count() >= 2 {
        return true;
    }
    // Microsoft refresh tokens: `M.C...` is the strong prefix; `M...`/`0...` need length.
    if run.starts_with("M.C") {
        return run.len() > 20;
    }
    if run.starts_with("M.") || run.starts_with("0.") {
        return run.len() > 40;
    }
    // Long opaque mixes (XSTS tokens, base64 blobs, hashes).
    run.len() >= 60
        && run.chars().any(|c| c.is_ascii_digit())
        && run.chars().any(|c| c.is_ascii_alphabetic())
}

fn follows_secret_prefix(before: &str) -> bool {
    let lower = before.trim_end().to_ascii_lowercase();
    lower.ends_with("bearer") || lower.ends_with("mctoken")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn leaves_plain_text_alone() {
        assert_eq!(redact("connection reset by peer"), "connection reset by peer");
        assert_eq!(redact("HTTP 429 rate-limited; wait a minute"), "HTTP 429 rate-limited; wait a minute");
        assert_eq!(redact("username=Steve&uuid=0123456789abcdef0123456789abcdef"), "username=Steve&uuid=0123456789abcdef0123456789abcdef");
    }

    #[test]
    fn redacts_jwt_and_microsoft_tokens() {
        let jwt = "eyJhbGciOiJSUzI1NiJ9.eyJ4dWlkIjoiMjUzNTQxMjQ3MzgzNDkzNSJ9.c2lnbmF0dXJl";
        let out = redact(&format!("failed for {jwt}"));
        assert!(!out.contains(&jwt), "{out}");
        assert!(out.starts_with("failed for <redacted"), "{out}");

        let msa = "M.C000_EXAMPLE.0.U.MsaArtifacts.THIS-IS-A-FAKE-PLACEHOLDER-pTyGJMuH.bEL31IeL2HPcHyGcFRl1SPnXNYvMIHa!2o76umfXfKm!r5kJP-1VrT*1FJors!6ILi8IHn5kxsC7tVO!HbkQfyy!KV5zjR3j1twdTKWTddB*XhkA.";
        let out = redact(&format!("refresh token {msa} rejected"));
        assert!(!out.contains("MsaArtifacts"), "{out}");
        assert!(out.starts_with("refresh token <redacted"));
    }

    #[test]
    fn redacts_secret_key_value_pairs() {
        assert_eq!(
            redact("https://x/cb?access_token=abc123&state=1"),
            "https://x/cb?access_token=<redacted 6 chars>&state=1"
        );
        assert_eq!(redact("MSPAuth=secret; other=1"), "MSPAuth=<redacted 6 chars>; other=1");
        assert_eq!(redact("?code=abc%20def"), "?code=<redacted 9 chars>");
        assert_eq!(redact("error_code=invalid_grant"), "error_code=invalid_grant");
    }

    #[test]
    fn redacts_bearer_values_of_any_length() {
        let out = redact("Authorization: Bearer shortvalue123");
        assert!(!out.contains("shortvalue123"), "{out}");
        assert!(out.contains("Bearer <redacted"), "{out}");
    }

    #[test]
    fn marker_only_keeps_the_length() {
        assert_eq!(redacted_secret(42), "<redacted 42 chars>");
        assert_eq!(redacted_secret(0), "<redacted 0 chars>");
    }
}
