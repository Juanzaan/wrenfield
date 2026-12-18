//! Import-file parsing for Microsoft/Minecraft credentials.
//!
//! Supported inputs (format detection is automatic):
//! - Netscape cookie jars (tab separated, space separated, `#HttpOnly_` lines)
//! - Semicolon-separated `name=value` cookie headers
//! - Localts refresh tokens (`M.C...`, optionally `username:M.C...` with a header line)
//! - Raw Microsoft refresh tokens (`M.C...`, `M....`, `0....` or 80+ char opaque tokens)
//! - Raw Minecraft access tokens (JWT `eyJ...`) and JSON `"mcToken"` exports
//! - `Bearer` / `MCToken` prefixes and `username:token` lines
//!
//! Files can hold several records separated by `Source:` headers, repeated
//! `# Netscape HTTP Cookie File` headers, or `---` lines.

use std::fmt;

use crate::redact::redacted_secret;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CredentialKind {
    RefreshToken,
    AccessToken,
    NetscapeCookies,
    CookieHeader,
    LocaltsToken,
}

impl CredentialKind {
    pub fn label(self) -> &'static str {
        match self {
            CredentialKind::RefreshToken => "refresh-token",
            CredentialKind::AccessToken => "access-token",
            CredentialKind::NetscapeCookies => "netscape-cookie-jar",
            CredentialKind::CookieHeader => "cookie-header",
            CredentialKind::LocaltsToken => "localts-token",
        }
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct Cookie {
    pub domain: String,
    pub path: String,
    pub secure: bool,
    pub name: String,
    pub value: String,
}

/// Redacts the cookie value: it is a session secret.
impl fmt::Debug for Cookie {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Cookie")
            .field("domain", &self.domain)
            .field("path", &self.path)
            .field("secure", &self.secure)
            .field("name", &self.name)
            .field("value", &redacted_secret(self.value.len()))
            .finish()
    }
}

impl Cookie {
    pub fn pair(&self) -> String {
        format!("{}={}", self.name, self.value)
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct ParsedCredentials {
    pub kind: CredentialKind,
    /// Microsoft refresh token, either a bare token or embedded in a cookie jar.
    pub refresh_token: Option<String>,
    /// Minecraft services access token (JWT) when the input was a bare token.
    pub access_token: Option<String>,
    /// Session cookies (Netscape jar or cookie header), in input order.
    pub cookies: Vec<Cookie>,
}

/// Redacts embedded tokens and cookie values.
impl fmt::Debug for ParsedCredentials {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let token = |value: &Option<String>| {
            value.as_deref().map(|t| redacted_secret(t.len()))
        };
        f.debug_struct("ParsedCredentials")
            .field("kind", &self.kind)
            .field("refresh_token", &token(&self.refresh_token))
            .field("access_token", &token(&self.access_token))
            .field("cookies", &self.cookies)
            .finish()
    }
}

impl ParsedCredentials {
    /// Cookie header for SISU hosts. Only `login.live.com` / `live.com` cookies
    /// are eligible; first value wins per cookie name.
    pub fn to_sisu_cookie_header(&self) -> Result<String, ParseError> {
        let mut seen: Vec<&str> = Vec::new();
        let mut parts: Vec<String> = Vec::new();
        for cookie in &self.cookies {
            if !applies_to_sisu_host(&cookie.domain) {
                continue;
            }
            if seen.iter().any(|n| *n == cookie.name) {
                continue;
            }
            seen.push(&cookie.name);
            parts.push(cookie.pair());
        }
        if parts.is_empty() {
            return Err(ParseError::MissingAuthCookie);
        }
        Ok(parts.join("; "))
    }

    /// Full cookie header with live.com cookies ordered first.
    pub fn to_cookie_header(&self) -> String {
        let mut ordered: Vec<&Cookie> = self.cookies.iter().collect();
        ordered.sort_by_key(|c| {
            let lower = c.domain.to_ascii_lowercase();
            if lower.contains("login.live.com") {
                0
            } else if lower.contains("live.com") {
                1
            } else {
                2
            }
        });
        ordered
            .iter()
            .map(|c| c.pair())
            .collect::<Vec<_>>()
            .join("; ")
    }
}

fn applies_to_sisu_host(domain: &str) -> bool {
    let d = domain.trim().to_ascii_lowercase();
    let d = d.strip_prefix('.').unwrap_or(&d);
    d == "login.live.com" || d == "live.com"
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParseError {
    Empty,
    UnrecognizedFormat,
    MissingAuthCookie,
    MissingLocaltsToken,
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ParseError::Empty => write!(f, "import data is empty"),
            ParseError::UnrecognizedFormat => write!(
                f,
                "unrecognized import format: expected a Netscape cookie jar, cookie header, Localts token, refresh token or Minecraft JWT"
            ),
            ParseError::MissingAuthCookie => write!(
                f,
                "cookie file has no Microsoft session cookies (__Host-MSAAUTHP / __Host-MSAAUTH / MSPAuth) and no embedded refresh token"
            ),
            ParseError::MissingLocaltsToken => write!(
                f,
                "Localts input is missing a valid MSA session token (M.C... or username:M.C...)"
            ),
        }
    }
}

impl std::error::Error for ParseError {}

// ---------------------------------------------------------------------------
// Byte decoding
// ---------------------------------------------------------------------------

/// Decodes an import file's bytes: honours UTF-16 LE/BE and UTF-8 BOMs, probes for
/// BOM-less UTF-16LE, and falls back to windows-1252 when UTF-8 is invalid.
pub fn decode_bytes(bytes: &[u8]) -> String {
    if bytes.len() >= 2 && bytes[0] == 0xFF && bytes[1] == 0xFE {
        return utf16_lossy(&bytes[2..], true);
    }
    if bytes.len() >= 2 && bytes[0] == 0xFE && bytes[1] == 0xFF {
        return utf16_lossy(&bytes[2..], false);
    }
    if bytes.len() >= 3 && bytes[0] == 0xEF && bytes[1] == 0xBB && bytes[2] == 0xBF {
        return String::from_utf8_lossy(&bytes[3..]).into_owned();
    }
    let probe = bytes.len().min(64);
    let nuls = bytes[..probe].iter().filter(|&&b| b == 0).count();
    if nuls > 8 {
        let even = bytes.len() & !1;
        return utf16_lossy(&bytes[..even], true);
    }
    match std::str::from_utf8(bytes) {
        Ok(s) => s.to_string(),
        Err(_) => decode_windows_1252(bytes),
    }
}

fn utf16_lossy(bytes: &[u8], little_endian: bool) -> String {
    let units: Vec<u16> = bytes
        .chunks_exact(2)
        .map(|c| {
            if little_endian {
                u16::from_le_bytes([c[0], c[1]])
            } else {
                u16::from_be_bytes([c[0], c[1]])
            }
        })
        .collect();
    char::decode_utf16(units)
        .map(|r| r.unwrap_or('\u{FFFD}'))
        .collect()
}

fn decode_windows_1252(bytes: &[u8]) -> String {
    // 0x80..=0x9F differ from latin-1; other bytes map 1:1.
    const TABLE: [char; 32] = [
        '\u{20AC}', '\u{0081}', '\u{201A}', '\u{0192}', '\u{201E}', '\u{2026}', '\u{2020}',
        '\u{2021}', '\u{02C6}', '\u{2030}', '\u{0160}', '\u{2039}', '\u{0152}', '\u{008D}',
        '\u{017D}', '\u{008F}', '\u{0090}', '\u{2018}', '\u{2019}', '\u{201C}', '\u{201D}',
        '\u{2022}', '\u{2013}', '\u{2014}', '\u{02DC}', '\u{2122}', '\u{0161}', '\u{203A}',
        '\u{0153}', '\u{009D}', '\u{017E}', '\u{0178}',
    ];
    bytes
        .iter()
        .map(|&b| {
            if (0x80..=0x9F).contains(&b) {
                TABLE[(b - 0x80) as usize]
            } else {
                b as char
            }
        })
        .collect()
}

// ---------------------------------------------------------------------------
// Public entry points
// ---------------------------------------------------------------------------

pub fn parse_bytes(bytes: &[u8]) -> Result<ParsedCredentials, ParseError> {
    parse_text(&decode_bytes(bytes))
}

/// Splits a multi-record dump (`Source:` blocks, repeated Netscape headers or `---`
/// separators) and parses each record. Bare token lists yield one record per token.
pub fn parse_records(text: &str) -> Vec<Result<ParsedCredentials, ParseError>> {
    let normalized = normalize_input(text);
    if normalized.trim().is_empty() {
        return vec![Err(ParseError::Empty)];
    }
    let records = split_records(&normalized);
    if records.len() > 1 {
        return records.iter().map(|r| parse_text(r)).collect();
    }
    // A single block may still be a list of bare tokens (one per line, or mcToken JSON).
    let has_json_mctoken = find_mc_token_json(&normalized).is_some();
    if has_json_mctoken || (!looks_like_netscape(&normalized) && !looks_like_cookie_header(&normalized))
    {
        let tokens = extract_import_tokens(&normalized);
        if !tokens.is_empty() {
            return tokens
                .into_iter()
                .map(|t| {
                    if looks_like_jwt(&t) {
                        Ok(ParsedCredentials {
                            kind: CredentialKind::AccessToken,
                            refresh_token: None,
                            access_token: Some(t),
                            cookies: Vec::new(),
                        })
                    } else {
                        Ok(ParsedCredentials {
                            kind: CredentialKind::RefreshToken,
                            refresh_token: Some(t),
                            access_token: None,
                            cookies: Vec::new(),
                        })
                    }
                })
                .collect();
        }
    }
    vec![parse_text(&normalized)]
}

/// Parses one credential record. Does not touch the network.
pub fn parse_text(text: &str) -> Result<ParsedCredentials, ParseError> {
    let normalized = normalize_input(text);
    let trimmed = normalized.trim();
    if trimmed.is_empty() {
        return Err(ParseError::Empty);
    }

    // 1. Bare token(s) and JSON mcToken exports. Cookie-shaped inputs skip this so a
    // long cookie value can never be mistaken for a token.
    let has_json_mctoken = find_mc_token_json(&normalized).is_some();
    if has_json_mctoken || (!looks_like_netscape(&normalized) && !looks_like_cookie_header(&normalized))
    {
        let tokens = extract_import_tokens(&normalized);
        if !tokens.is_empty() {
            let token = tokens.into_iter().next().unwrap();
            return Ok(if looks_like_jwt(&token) {
                ParsedCredentials {
                    kind: CredentialKind::AccessToken,
                    refresh_token: None,
                    access_token: Some(token),
                    cookies: Vec::new(),
                }
            } else {
                ParsedCredentials {
                    kind: CredentialKind::RefreshToken,
                    refresh_token: Some(token),
                    access_token: None,
                    cookies: Vec::new(),
                }
            });
        }
    }

    if normalized.contains('\t') && looks_like_netscape(&normalized) {
        return from_netscape(&normalized);
    }
    if looks_like_localts(&normalized) {
        return from_localts(&normalized);
    }
    if looks_like_cookie_header(&normalized) {
        return from_cookie_header(&normalized);
    }
    if normalized.contains('\t') || looks_like_space_netscape(&normalized) {
        return from_netscape(&normalized);
    }
    Err(ParseError::UnrecognizedFormat)
}

// ---------------------------------------------------------------------------
// Normalisation and record splitting
// ---------------------------------------------------------------------------

fn normalize_input(text: &str) -> String {
    let cleaned = text.replace('\u{FEFF}', "").replace("\r\n", "\n").replace('\r', "\n");
    if cleaned.contains('\t') {
        return cleaned;
    }
    if looks_like_space_netscape(&cleaned) {
        return convert_space_separated_netscape(&cleaned);
    }
    cleaned
}

fn split_records(text: &str) -> Vec<String> {
    let by_source = split_before_line(text, |line| {
        let t = line.trim_start();
        match t.split_once(':') {
            Some((key, _)) => key.trim() == "Source",
            None => false,
        }
    });
    if by_source.len() > 1 {
        return by_source;
    }
    let by_netscape = split_before_line(text, |line| {
        line.trim_start().starts_with("# Netscape HTTP Cookie File")
    });
    if by_netscape.len() > 1 {
        return by_netscape;
    }
    let by_dash = split_on_dash_lines(text);
    if by_dash.len() > 1 {
        return by_dash;
    }
    vec![text.trim().to_string()]
}

fn split_before_line(text: &str, starts_new: impl Fn(&str) -> bool) -> Vec<String> {
    let mut parts = Vec::new();
    let mut current = String::new();
    for line in text.split('\n') {
        if starts_new(line) && !current.trim().is_empty() {
            let done = std::mem::take(&mut current);
            parts.push(done.trim().to_string());
        }
        current.push_str(line);
        current.push('\n');
    }
    if !current.trim().is_empty() {
        parts.push(current.trim().to_string());
    }
    parts
}

fn split_on_dash_lines(text: &str) -> Vec<String> {
    let mut parts = Vec::new();
    let mut current = String::new();
    for line in text.split('\n') {
        let t = line.trim();
        let is_separator = t.len() >= 3 && t.chars().all(|c| c == '-');
        if is_separator {
            if !current.trim().is_empty() {
                parts.push(current.trim().to_string());
            }
            current = String::new();
        } else {
            current.push_str(line);
            current.push('\n');
        }
    }
    if !current.trim().is_empty() {
        parts.push(current.trim().to_string());
    }
    parts
}

// ---------------------------------------------------------------------------
// Netscape cookie files
// ---------------------------------------------------------------------------

fn visible_line(line: &str) -> &str {
    let t = line.trim();
    match t.get(..10) {
        Some(prefix) if prefix.eq_ignore_ascii_case("#HttpOnly_") => t[10..].trim(),
        _ => t,
    }
}

struct SpaceNetscape<'a> {
    domain: &'a str,
    flag1: &'a str,
    path: &'a str,
    flag2: &'a str,
    expiry: &'a str,
    name: &'a str,
    value: String,
}

fn parse_space_netscape_line(line: &str) -> Option<SpaceNetscape<'_>> {
    // (domain) (TRUE|FALSE) (path) (TRUE|FALSE) (digits) (name) [value...]
    let mut rest = line.trim();
    let mut fields: Vec<&str> = Vec::with_capacity(6);
    for _ in 0..6 {
        rest = rest.trim_start();
        if rest.is_empty() {
            return None;
        }
        let end = rest.find(char::is_whitespace).unwrap_or(rest.len());
        fields.push(&rest[..end]);
        rest = &rest[end..];
    }
    let flag_ok = |f: &str| f.eq_ignore_ascii_case("TRUE") || f.eq_ignore_ascii_case("FALSE");
    if !flag_ok(fields[1]) || !flag_ok(fields[3]) {
        return None;
    }
    if fields[4].is_empty() || !fields[4].chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    Some(SpaceNetscape {
        domain: fields[0],
        flag1: fields[1],
        path: fields[2],
        flag2: fields[3],
        expiry: fields[4],
        name: fields[5],
        value: rest.trim().to_string(),
    })
}

fn looks_like_space_netscape(text: &str) -> bool {
    for line in text.split('\n') {
        let visible = visible_line(line);
        if visible.is_empty() || visible.starts_with('#') {
            continue;
        }
        return parse_space_netscape_line(visible).is_some();
    }
    false
}

fn convert_space_separated_netscape(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 64);
    for line in text.split('\n') {
        let visible = visible_line(line);
        if visible.is_empty() || visible.starts_with('#') {
            out.push_str(line);
            out.push('\n');
            continue;
        }
        match parse_space_netscape_line(visible) {
            Some(f) => {
                out.push_str(f.domain);
                out.push('\t');
                out.push_str(f.flag1);
                out.push('\t');
                out.push_str(f.path);
                out.push('\t');
                out.push_str(f.flag2);
                out.push('\t');
                out.push_str(f.expiry);
                out.push('\t');
                out.push_str(f.name);
                if !f.value.is_empty() {
                    out.push('\t');
                    out.push_str(&f.value);
                }
                out.push('\n');
            }
            None => {
                out.push_str(line);
                out.push('\n');
            }
        }
    }
    out
}

fn looks_like_netscape(text: &str) -> bool {
    for line in text.split('\n') {
        let visible = visible_line(line);
        if visible.is_empty() || visible.starts_with('#') {
            continue;
        }
        return visible.split('\t').count() >= 6;
    }
    false
}

fn from_netscape(text: &str) -> Result<ParsedCredentials, ParseError> {
    let mut cookies: Vec<Cookie> = Vec::new();
    for line in text.split('\n') {
        let visible = visible_line(line);
        if visible.is_empty() || visible.starts_with('#') {
            continue;
        }
        let parts: Vec<&str> = visible.splitn(7, '\t').collect();
        if parts.len() < 6 {
            continue;
        }
        let cookie = Cookie {
            domain: parts[0].to_string(),
            path: parts[2].to_string(),
            secure: parts[3].eq_ignore_ascii_case("TRUE"),
            name: parts[5].to_string(),
            value: parts.get(6).map(|s| s.to_string()).unwrap_or_default(),
        };
        push_cookie(&mut cookies, cookie);
    }
    let refresh_token = validate_auth_cookies(&cookies)?;
    Ok(ParsedCredentials {
        kind: CredentialKind::NetscapeCookies,
        refresh_token,
        access_token: None,
        cookies,
    })
}

fn push_cookie(cookies: &mut Vec<Cookie>, cookie: Cookie) {
    if let Some(existing) = cookies
        .iter_mut()
        .find(|c| c.domain == cookie.domain && c.name == cookie.name)
    {
        *existing = cookie;
    } else {
        cookies.push(cookie);
    }
}

// ---------------------------------------------------------------------------
// Cookie headers
// ---------------------------------------------------------------------------

fn looks_like_cookie_header(text: &str) -> bool {
    if text.contains('\t') || !text.contains('=') {
        return false;
    }
    if text.contains(';') {
        return true;
    }
    text.split('\n').any(|line| {
        let t = line.trim();
        !t.is_empty() && !t.starts_with('#') && t.contains('=')
    })
}

fn from_cookie_header(text: &str) -> Result<ParsedCredentials, ParseError> {
    let mut cookies: Vec<Cookie> = Vec::new();
    for segment in text.split([';', '\n']) {
        let segment = segment.trim();
        if segment.is_empty() {
            continue;
        }
        let Some(eq) = segment.find('=') else {
            continue;
        };
        if eq == 0 {
            continue;
        }
        let name = segment[..eq].trim();
        let value = segment[eq + 1..].trim();
        if name.is_empty() {
            continue;
        }
        push_cookie(
            &mut cookies,
            Cookie {
                domain: "login.live.com".to_string(),
                path: "/".to_string(),
                secure: true,
                name: name.to_string(),
                value: value.to_string(),
            },
        );
    }
    let refresh_token = validate_auth_cookies(&cookies)?;
    Ok(ParsedCredentials {
        kind: CredentialKind::CookieHeader,
        refresh_token,
        access_token: None,
        cookies,
    })
}

// ---------------------------------------------------------------------------
// Auth cookie validation and embedded refresh tokens
// ---------------------------------------------------------------------------

fn is_auth_cookie_name(name: &str) -> bool {
    matches!(
        name.to_ascii_lowercase().as_str(),
        "__host-msaauthp" | "__host-msaauth" | "msaauthp" | "msaauth" | "mspauth" | "mspprof" | "wlssid"
    )
}

fn validate_auth_cookies(cookies: &[Cookie]) -> Result<Option<String>, ParseError> {
    if cookies.is_empty() {
        return Err(ParseError::MissingAuthCookie);
    }
    let has_auth = cookies.iter().any(|c| is_auth_cookie_name(&c.name));
    let embedded = extract_embedded_refresh(cookies);
    if !has_auth && embedded.is_none() {
        return Err(ParseError::MissingAuthCookie);
    }
    Ok(embedded)
}

fn extract_embedded_refresh(cookies: &[Cookie]) -> Option<String> {
    for cookie in cookies {
        let value = cookie.value.trim();
        if value.is_empty() {
            continue;
        }
        let mut starts: Vec<usize> = ["M.C", "M.", "0."]
            .iter()
            .filter_map(|prefix| value.find(prefix))
            .collect();
        starts.sort_unstable();
        for start in starts {
            let token: String = value[start..]
                .chars()
                .take_while(|c| !c.is_whitespace())
                .collect();
            if looks_like_refresh_token(&token) {
                return Some(token);
            }
        }
    }
    None
}

// ---------------------------------------------------------------------------
// Localts tokens and bare tokens
// ---------------------------------------------------------------------------

fn looks_like_localts_refresh_token(value: &str) -> bool {
    value.starts_with("M.C")
}

fn looks_like_refresh_token(value: &str) -> bool {
    if value.starts_with("M.C") || value.starts_with("M.") || value.starts_with("0.") {
        return value.len() > 40;
    }
    value.len() >= 80
        && value
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "._-+=/*!$".contains(c))
}

fn looks_like_jwt(token: &str) -> bool {
    if !token.starts_with("eyJ") {
        return false;
    }
    let mut dots = token.match_indices('.');
    let Some((first, _)) = dots.next() else {
        return false;
    };
    let Some((second, _)) = dots.next() else {
        return false;
    };
    first > 3 && second > first + 1
}

fn unwrap_quotes(value: &str) -> &str {
    let t = value.trim();
    if t.len() >= 2 && t.starts_with('"') && t.ends_with('"') {
        &t[1..t.len() - 1]
    } else {
        t
    }
}

fn remove_prefix_ci<'a>(value: &'a str, prefix: &str) -> &'a str {
    match value.get(..prefix.len()) {
        Some(head) if head.eq_ignore_ascii_case(prefix) => value[prefix.len()..].trim(),
        _ => value,
    }
}

fn strip_username_prefix(value: &str) -> &str {
    if let Some(colon) = value.find(':') {
        if colon > 0 && colon < value.len() - 1 {
            let prefix = &value[..colon];
            let rest = &value[colon + 1..];
            if !rest.trim().is_empty() && !prefix.contains('.') && prefix.len() <= 32 {
                return rest;
            }
        }
    }
    value
}

/// Strips quotes, `MCToken `/`Bearer ` prefixes and `username:` prefixes.
pub fn normalize_token(raw: &str) -> String {
    let value = raw.trim();
    let value = unwrap_quotes(value).replace(['\r', '\n'], "");
    let value = remove_prefix_ci(value.trim(), "MCToken ");
    let value = remove_prefix_ci(value, "Bearer ");
    let value = strip_username_prefix(value);
    unwrap_quotes(value.trim()).trim().to_string()
}

fn looks_like_import_token(token: &str) -> bool {
    let value = token.trim();
    if value.is_empty() || value.contains('\t') || value.starts_with('#') {
        return false;
    }
    let lower = value.to_ascii_lowercase();
    if lower.contains("thanks for choosing")
        || lower.contains("netscape")
        || lower.contains("http cookie file")
    {
        return false;
    }
    if looks_like_jwt(value) {
        return true;
    }
    if value.starts_with("M.C") || value.starts_with("M.") || value.starts_with("0.") {
        return value.len() > 40;
    }
    value.len() >= 80
        && value
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "._-+=/*!$".contains(c))
}

/// Extracts `mcToken` values from JSON exports without requiring the whole file to
/// be valid JSON (dumps often wrap the JSON in log text).
fn find_mc_token_json(text: &str) -> Option<String> {
    let mut from = 0;
    while let Some(rel) = text[from..].find("\"mcToken\"") {
        let key_pos = from + rel;
        let mut rest = &text[key_pos + "\"mcToken\"".len()..];
        rest = rest.trim_start();
        let Some(after_colon) = rest.strip_prefix(':') else {
            from = key_pos + 9;
            continue;
        };
        let after_colon = after_colon.trim_start();
        let Some(quoted) = after_colon.strip_prefix('"') else {
            from = key_pos + 9;
            continue;
        };
        let mut value = String::new();
        let mut chars = quoted.chars();
        let mut closed = false;
        while let Some(c) = chars.next() {
            match c {
                '\\' => {
                    if let Some(escaped) = chars.next() {
                        value.push(escaped);
                    }
                }
                '"' => {
                    closed = true;
                    break;
                }
                other => value.push(other),
            }
        }
        if closed {
            let token = normalize_token(&value);
            if looks_like_import_token(&token) {
                return Some(token);
            }
        }
        from = key_pos + 9;
    }
    None
}

fn extract_import_tokens(text: &str) -> Vec<String> {
    if let Some(token) = find_mc_token_json(text) {
        return vec![token];
    }
    let mut tokens: Vec<String> = Vec::new();
    let cleaned: Vec<&str> = text
        .split('\n')
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .collect();
    if cleaned.len() > 1 {
        for line in cleaned {
            let token = normalize_token(line);
            if looks_like_import_token(&token) && !tokens.contains(&token) {
                tokens.push(token);
            }
        }
    } else if let Some(line) = cleaned.first() {
        let token = normalize_token(line);
        if looks_like_import_token(&token) {
            tokens.push(token);
        }
    }
    tokens
}

fn looks_like_localts(text: &str) -> bool {
    // Only the Localts file header selects the Localts format; a bare or
    // `username:token` refresh token is handled by the generic token path.
    text.split('\n').any(|line| {
        let t = line.trim();
        !t.is_empty() && !t.starts_with('#') && t.contains("Localts")
    })
}

fn extract_localts_token(text: &str) -> Option<String> {
    for line in text.split('\n') {
        let t = line.trim();
        if t.is_empty() || t.starts_with('#') || t.contains("Localts") {
            continue;
        }
        if let Some((_, value)) = t.split_once(':') {
            let v = value.trim();
            if looks_like_localts_refresh_token(v) {
                return Some(v.to_string());
            }
        }
        if let Some((_, value)) = t.split_once('=') {
            let v = value.trim();
            if looks_like_localts_refresh_token(v) {
                return Some(v.to_string());
            }
        }
    }
    let start = text.find("M.C")?;
    let token: String = text[start..]
        .chars()
        .take_while(|c| !c.is_whitespace())
        .collect();
    if token.is_empty() {
        None
    } else {
        Some(token)
    }
}

fn from_localts(text: &str) -> Result<ParsedCredentials, ParseError> {
    let token = extract_localts_token(text).ok_or(ParseError::MissingLocaltsToken)?;
    Ok(ParsedCredentials {
        kind: CredentialKind::LocaltsToken,
        refresh_token: Some(token),
        access_token: None,
        cookies: Vec::new(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const REFRESH: &str = "M.C000_EXAMPLE.0.U.MsaArtifacts.THIS-IS-A-FAKE-PLACEHOLDER-pTyGJMuH.bEL31IeL2HPcHyGcFRl1SPnXNYvMIHa!2o76umfXfKm!r5kJP-1VrT*1FJors!6ILi8IHn5kxsC7tVO!HbkQfyy!KV5zjR3j1twdTKWTddB*XhkA.";
    const JWT: &str = "eyJraWQiOiIwNDkxODEiLCJhbGciOiJSUzI1NiJ9.eyJ4dWlkIjoiMjUzMzI3NDkwOTA4NjQ3MCJ9.c2lnbmF0dXJl";

    #[test]
    fn netscape_jar_with_httponly_auth_cookies() {
        let jar = "\
# Netscape HTTP Cookie File
#HttpOnly_.login.live.com\tTRUE\t/\tTRUE\t3784011825\t__Host-MSAAUTHP\tsecret-value-1
.login.live.com\tTRUE\t/\tTRUE\t3784011825\tMSPAuth\tsecret-value-2
.example.com\tFALSE\t/\tFALSE\t0\tunrelated\tx
";
        let creds = parse_text(jar).unwrap();
        assert_eq!(creds.kind, CredentialKind::NetscapeCookies);
        assert_eq!(creds.cookies.len(), 3);
        assert_eq!(creds.cookies[0].domain, ".login.live.com");
        assert_eq!(creds.cookies[0].name, "__Host-MSAAUTHP");
        assert_eq!(creds.cookies[0].value, "secret-value-1");
        assert!(creds.refresh_token.is_none());
        let sisu = creds.to_sisu_cookie_header().unwrap();
        assert!(sisu.contains("__Host-MSAAUTHP=secret-value-1"));
        assert!(sisu.contains("MSPAuth=secret-value-2"));
        assert!(!sisu.contains("unrelated"));
        // login.live.com entries sort before other domains.
        let header = creds.to_cookie_header();
        let first_pos = header.find("MSPAuth=").unwrap();
        let last_pos = header.find("unrelated=").unwrap();
        assert!(first_pos < last_pos);
    }

    #[test]
    fn jar_without_auth_cookies_is_rejected() {
        let jar = ".example.com\tTRUE\t/\tTRUE\t0\tfoo\tbar\n";
        assert_eq!(parse_text(jar), Err(ParseError::MissingAuthCookie));
    }

    #[test]
    fn netscape_jar_keeps_http_only_prefix_only_for_cookie_lines() {
        // `#HttpOnly_` lines are cookie rows, ordinary `#` lines are comments.
        let jar = "#HttpOnly_.login.live.com\tTRUE\t/\tTRUE\t0\tMSPAuth\tval\n# a comment\twith\ttabs\tin\tit\there\n";
        let creds = parse_text(jar).unwrap();
        assert_eq!(creds.cookies.len(), 1);
        assert_eq!(creds.cookies[0].name, "MSPAuth");
    }

    #[test]
    fn space_separated_netscape_jar_is_converted() {
        let jar = "# Netscape HTTP Cookie File\n.login.live.com TRUE / TRUE 3784011825 MSPAuth value with spaces\n";
        let creds = parse_text(jar).unwrap();
        assert_eq!(creds.kind, CredentialKind::NetscapeCookies);
        assert_eq!(creds.cookies.len(), 1);
        assert_eq!(creds.cookies[0].name, "MSPAuth");
        assert_eq!(creds.cookies[0].value, "value with spaces");
    }

    #[test]
    fn cookie_header_gets_live_domain_and_validates() {
        let creds = parse_text("__Host-MSAAUTH=abc; __Host-MSAAUTHP=def; other=1").unwrap();
        assert_eq!(creds.kind, CredentialKind::CookieHeader);
        assert_eq!(creds.cookies.len(), 3);
        assert!(creds.cookies.iter().all(|c| c.domain == "login.live.com"));
        assert_eq!(creds.to_sisu_cookie_header().unwrap(), "__Host-MSAAUTH=abc; __Host-MSAAUTHP=def; other=1");
    }

    #[test]
    fn cookie_header_without_auth_cookie_is_rejected() {
        assert_eq!(parse_text("foo=bar; baz=qux"), Err(ParseError::MissingAuthCookie));
    }

    #[test]
    fn embedded_refresh_token_inside_cookie_is_found() {
        let jar = format!(
            ".login.live.com\tTRUE\t/\tTRUE\t0\tMSPShared\tprefix {REFRESH} suffix\n"
        );
        let creds = parse_text(&jar).unwrap();
        assert_eq!(creds.refresh_token.as_deref(), Some(REFRESH));
    }

    #[test]
    fn embedded_refresh_token_is_found_across_cookies_and_prefix_lookalikes() {
        // The token is in the second cookie: a cookie without any token prefix
        // must not end the scan.
        let jar = format!(
            ".login.live.com\tTRUE\t/\tTRUE\t0\tMSPAuth\tplain-value\n\
             .login.live.com\tTRUE\t/\tTRUE\t0\tMSPShared\tprefix {REFRESH} suffix\n"
        );
        let creds = parse_text(&jar).unwrap();
        assert_eq!(creds.refresh_token.as_deref(), Some(REFRESH));

        // "0." appears before the real token: the scan must keep looking.
        let jar = format!(
            ".login.live.com\tTRUE\t/\tTRUE\t0\tMSPShared\tv0.1 {REFRESH} suffix\n"
        );
        let creds = parse_text(&jar).unwrap();
        assert_eq!(creds.refresh_token.as_deref(), Some(REFRESH));
    }

    #[test]
    fn localts_single_line_and_prefixed_forms() {
        let direct = format!("# SYNTHETIC EXAMPLE\n{REFRESH}\n");
        let creds = parse_text(&direct).unwrap();
        assert_eq!(creds.kind, CredentialKind::RefreshToken);
        assert_eq!(creds.refresh_token.as_deref(), Some(REFRESH));

        let file = format!("Thanks for choosing Localts!\nSamplePlayer:{REFRESH}");
        let creds = parse_text(&file).unwrap();
        assert_eq!(creds.refresh_token.as_deref(), Some(REFRESH));

        // Look like Localts text but no token at all -> missing token.
        assert_eq!(parse_text("Thanks for choosing Localts!\nno token here"), Err(ParseError::MissingLocaltsToken));
    }

    #[test]
    fn raw_jwt_and_prefixed_tokens() {
        let creds = parse_text(JWT).unwrap();
        assert_eq!(creds.kind, CredentialKind::AccessToken);
        assert_eq!(creds.access_token.as_deref(), Some(JWT));

        let creds = parse_text(&format!("Bearer {JWT}")).unwrap();
        assert_eq!(creds.kind, CredentialKind::AccessToken);
        assert_eq!(creds.access_token.as_deref(), Some(JWT));

        let creds = parse_text(&format!("Steve:{REFRESH}")).unwrap();
        assert_eq!(creds.kind, CredentialKind::RefreshToken);
        assert_eq!(creds.refresh_token.as_deref(), Some(REFRESH));
    }

    #[test]
    fn json_mctoken_export() {
        let json = format!("{{\"name\":\"x\",\"mcToken\":\"{JWT}\",\"other\":1}}");
        let creds = parse_text(&json).unwrap();
        assert_eq!(creds.kind, CredentialKind::AccessToken);
        assert_eq!(creds.access_token.as_deref(), Some(JWT));

        let json = format!("log line\n{{\"mcToken\": \"{REFRESH}\"}}\n");
        let creds = parse_text(&json).unwrap();
        assert_eq!(creds.kind, CredentialKind::RefreshToken);
        assert_eq!(creds.refresh_token.as_deref(), Some(REFRESH));
    }

    #[test]
    fn parse_records_splits_token_lists_and_source_blocks() {
        let list = format!("{JWT}\n{REFRESH}\n");
        let records = parse_records(&list);
        assert_eq!(records.len(), 2);
        assert_eq!(records[0].as_ref().unwrap().kind, CredentialKind::AccessToken);
        assert_eq!(records[1].as_ref().unwrap().kind, CredentialKind::RefreshToken);

        let dump = format!(
            "Source: localts\n{REFRESH}\n---\nSource: other\n{JWT}\n"
        );
        let records = parse_records(&dump);
        assert_eq!(records.len(), 2);
        assert_eq!(records[0].as_ref().unwrap().refresh_token.as_deref(), Some(REFRESH));
        assert_eq!(records[1].as_ref().unwrap().access_token.as_deref(), Some(JWT));
    }

    #[test]
    fn parse_records_splits_multiple_netscape_blocks() {
        let block = "# Netscape HTTP Cookie File\n.login.live.com\tTRUE\t/\tTRUE\t0\tMSPAuth\tv\n";
        let records = parse_records(&format!("{block}{block}"));
        assert_eq!(records.len(), 2);
        assert!(records.iter().all(|r| r.is_ok()));
    }

    #[test]
    fn decode_bytes_handles_utf16_and_utf8_bom_and_cp1252() {
        let text = "MSPAuth=value";
        let mut utf16 = vec![0xFF, 0xFE];
        for u in text.encode_utf16() {
            utf16.extend_from_slice(&u.to_le_bytes());
        }
        assert_eq!(decode_bytes(&utf16), text);

        let mut utf8 = vec![0xEF, 0xBB, 0xBF];
        utf8.extend_from_slice(b"MSPAuth=value");
        assert_eq!(decode_bytes(&utf8), text);

        // 0x93/0x94 are curly quotes in windows-1252 and invalid UTF-8.
        let cp = [0x93, b'a', 0x94];
        assert_eq!(decode_bytes(&cp), "\u{201C}a\u{201D}");
    }

    #[test]
    fn empty_and_garbage_inputs_error() {
        assert_eq!(parse_text("   \n"), Err(ParseError::Empty));
        assert_eq!(parse_text("hello world"), Err(ParseError::UnrecognizedFormat));
        assert!(parse_records("").into_iter().all(|r| r.is_err()));
    }

    #[test]
    fn normalize_token_strips_prefixes_and_quotes() {
        assert_eq!(normalize_token(&format!("\"Bearer {JWT}\"")), JWT);
        assert_eq!(normalize_token(&format!("MCToken {JWT}")), JWT);
        assert_eq!(normalize_token(&format!("Alex: {JWT}")), JWT);
        // Dots in the prefix mean it is not a username (e.g. a token containing ':').
        assert_eq!(normalize_token("a.b:token"), "a.b:token");
    }

    #[test]
    fn debug_output_redacts_tokens_and_cookie_values() {
        let jar = format!(".login.live.com\tTRUE\t/\tTRUE\t0\tMSPAuth\tcookie-secret-value\n");
        let creds = parse_text(&jar).unwrap();
        let debug = format!("{creds:?}");
        assert!(!debug.contains("cookie-secret-value"), "{debug}");
        assert!(debug.contains("MSPAuth"));
        assert!(debug.contains("redacted"));

        let creds = parse_text(REFRESH).unwrap();
        let debug = format!("{creds:?}");
        assert!(!debug.contains(REFRESH), "{debug}");
        assert!(debug.contains("redacted"));
    }
}
