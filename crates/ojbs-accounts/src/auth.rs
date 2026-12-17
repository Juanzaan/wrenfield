//! Microsoft / Xbox Live / Minecraft Services authentication.
//!
//! Reimplementation of the credential flows used by account-switcher tools, talking
//! only to official Microsoft and Mojang endpoints:
//!
//! * refresh token  -> MSA OAuth token -> Xbox Live (XBL) -> XSTS -> Minecraft `login_with_xbox` -> profile
//! * session cookies -> SISU redirect chain -> OAuth authorization code -> same Xbox chain
//! * SISU token      -> XSTS claims directly -> Minecraft `login_with_xbox` -> profile (fallback)
//! * Minecraft access token -> profile
//!
//! Credentials are only ever sent to `login.live.com`, `sisu.xboxlive.com`,
//! `*.xboxlive.com`, and `api.minecraftservices.com`.

use std::fmt;
use std::time::Duration;

use base64::Engine as _;
use serde_json::{json, Value};

use crate::cookie::ParsedCredentials;

pub const SISU_AUTH_URL: &str = "https://sisu.xboxlive.com/connect/XboxLive/?state=login&cobrandId=8058f65d-ce06-4c30-9559-473c9275a65d&tid=896928775&ru=https%3A%2F%2Fwww.minecraft.net%2Fen-us%2Flogin&aid=1142970254";
pub const COOKIE_USER_AGENT: &str =
    "Mozilla/5.0 (Windows NT 10.0; Win64; x64; rv:146.0) Gecko/20100101 Firefox/146.0";

/// OAuth client used by the official Minecraft launcher (and Lunar Client).
pub const MINECRAFT_OAUTH_CLIENT_ID: &str = "00000000402b5328";
pub const MINECRAFT_OAUTH_SCOPE: &str = "service::user.auth.xboxlive.com::MBI_SSL";
/// OAuth client used by the in-game account switcher's Microsoft login (different token audience).
pub const IAS_OAUTH_CLIENT_ID: &str = "54fd49e4-2103-4044-9603-2b028c814ec3";
pub const IAS_OAUTH_SCOPE: &str = "XboxLive.signin XboxLive.offline_access";

pub const OAUTH_TOKEN_URL: &str = "https://login.live.com/oauth20_token.srf";
pub const MINECRAFT_REDIRECT_URI: &str = "https://login.live.com/oauth20_desktop.srf";
const SISU_REDIRECT_URI: &str = "https://sisu.xboxlive.com/connect/XboxLive/";
const XBL_AUTH_URL: &str = "https://user.auth.xboxlive.com/user/authenticate";
const XSTS_AUTH_URL: &str = "https://xsts.auth.xboxlive.com/xsts/authorize";
const MINECRAFT_LOGIN_URL: &str = "https://api.minecraftservices.com/authentication/login_with_xbox";
const MINECRAFT_PROFILE_URL: &str = "https://api.minecraftservices.com/minecraft/profile";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MinecraftProfile {
    pub name: String,
    /// 32 hex characters, no dashes (Minecraft services format).
    pub uuid: String,
    pub access_token: String,
    pub refresh_token: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AuthError {
    Transport { step: &'static str, detail: String },
    Http { step: &'static str, status: u16 },
    RateLimited { step: &'static str },
    Rejected { step: &'static str },
    NoXboxAccount,
    ChildAccount,
    RegionUnavailable,
    XstsRejected { code: String },
    MissingToken(&'static str),
    UnexpectedSisuStatus { status: u16 },
    MissingLocation,
    MissingAuthCode,
    BadSisuToken(&'static str),
    InvalidJson { step: &'static str, detail: String },
    /// Both credential paths failed (e.g. refresh token, then cookies).
    Combined { primary: Box<AuthError>, secondary: Box<AuthError> },
}

impl fmt::Display for AuthError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AuthError::Transport { step, detail } => write!(f, "{step}: network error: {detail}"),
            AuthError::Http { step, status } => write!(f, "{step}: unexpected HTTP {status}"),
            AuthError::RateLimited { step } => {
                write!(f, "{step}: rate-limited (HTTP 429); wait a minute and try again")
            }
            AuthError::Rejected { step } => write!(
                f,
                "{step}: token rejected (HTTP 401/403); it is expired or invalid"
            ),
            AuthError::NoXboxAccount => write!(
                f,
                "this Microsoft account has no Xbox profile; sign in at xbox.com once and retry"
            ),
            AuthError::ChildAccount => write!(
                f,
                "this is a child Microsoft account; an adult in the family group must allow it to play Minecraft"
            ),
            AuthError::RegionUnavailable => {
                write!(f, "Xbox Live is not available in this account's region")
            }
            AuthError::XstsRejected { code } => {
                write!(f, "Xbox Live rejected this sign-in (XErr {code})")
            }
            AuthError::MissingToken(what) => write!(f, "{what} is required"),
            AuthError::UnexpectedSisuStatus { status } => write!(
                f,
                "SISU sign-in returned unexpected HTTP {status} (session cookies may be expired)"
            ),
            AuthError::MissingLocation => write!(
                f,
                "SISU sign-in redirect is missing its Location header (session cookies may be expired)"
            ),
            AuthError::MissingAuthCode => write!(
                f,
                "SISU sign-in completed without an authorization code (session cookies may be expired)"
            ),
            AuthError::BadSisuToken(why) => write!(f, "SISU token could not be read: {why}"),
            AuthError::InvalidJson { step, detail } => {
                write!(f, "{step}: unexpected response: {detail}")
            }
            AuthError::Combined { primary, secondary } => {
                write!(f, "{primary}; fallback also failed: {secondary}")
            }
        }
    }
}

impl std::error::Error for AuthError {}

/// Resolves any parsed import record to a Minecraft profile.
pub fn authenticate(creds: &ParsedCredentials) -> Result<MinecraftProfile, AuthError> {
    if let Some(token) = nonempty(creds.access_token.as_deref()) {
        return profile_from_access_token(token);
    }

    let mut refresh_err: Option<AuthError> = None;
    if let Some(rt) = nonempty(creds.refresh_token.as_deref()) {
        match profile_from_refresh_token(rt) {
            Ok(profile) => return Ok(profile),
            Err(e) => {
                if creds.cookies.is_empty() {
                    return Err(e);
                }
                refresh_err = Some(e);
            }
        }
    }

    if creds.cookies.is_empty() {
        return Err(refresh_err
            .unwrap_or(AuthError::MissingToken("a refresh token, access token or cookie jar")));
    }

    // Only login.live.com / live.com cookies belong in a SISU request; other domains are
    // dropped. If no scoped cookie exists the parser would have rejected the file already.
    let sisu_header = creds
        .to_sisu_cookie_header()
        .unwrap_or_else(|_| creds.to_cookie_header());

    let cookie_result = authenticate_with_cookies(&sisu_header);
    match cookie_result {
        Ok(profile) => Ok(profile),
        Err(cookie_err) => match refresh_err {
            Some(refresh_err) => Err(AuthError::Combined {
                primary: Box::new(refresh_err),
                secondary: Box::new(cookie_err),
            }),
            None => Err(cookie_err),
        },
    }
}

fn authenticate_with_cookies(sisu_header: &str) -> Result<MinecraftProfile, AuthError> {
    match cookies_to_msa(sisu_header) {
        Ok(msa) => match profile_from_msa(&msa.access_token, "t=") {
            Ok(mut profile) => {
                profile.refresh_token = msa.refresh_token;
                Ok(profile)
            }
            Err(oauth_err) => match cookies_to_mca_via_sisu(sisu_header) {
                Ok(mut profile) => {
                    profile.refresh_token = msa.refresh_token;
                    Ok(profile)
                }
                Err(sisu_err) => Err(AuthError::Combined {
                    primary: Box::new(oauth_err),
                    secondary: Box::new(sisu_err),
                }),
            },
        },
        Err(msa_err) => match cookies_to_mca_via_sisu(sisu_header) {
            Ok(profile) => Ok(profile),
            Err(sisu_err) => Err(AuthError::Combined {
                primary: Box::new(msa_err),
                secondary: Box::new(sisu_err),
            }),
        },
    }
}

/// Resolves a previously saved Minecraft services access token to a profile.
pub fn profile_from_access_token(token: &str) -> Result<MinecraftProfile, AuthError> {
    let token = token.trim();
    if token.is_empty() {
        return Err(AuthError::MissingToken("access token"));
    }
    profile_from_mca(token)
}

/// Exchanges a Microsoft refresh token for a full Minecraft session.
///
/// Tries the official launcher OAuth client first (`t=` RPS ticket), then the
/// account-switcher OAuth client (`d=` RPS ticket) because a refresh token is bound
/// to the client that issued it.
pub fn profile_from_refresh_token(refresh: &str) -> Result<MinecraftProfile, AuthError> {
    let refresh = refresh.trim();
    if refresh.is_empty() {
        return Err(AuthError::MissingToken("refresh token"));
    }

    let (tokens, ticket_prefix) = match refresh_to_msa(
        refresh,
        MINECRAFT_OAUTH_CLIENT_ID,
        MINECRAFT_OAUTH_SCOPE,
        Some(MINECRAFT_REDIRECT_URI),
    ) {
        Ok(tokens) => (tokens, "t="),
        Err(launcher_err) => match refresh_to_msa(refresh, IAS_OAUTH_CLIENT_ID, IAS_OAUTH_SCOPE, None) {
            Ok(tokens) => (tokens, "d="),
            Err(ias_err) => {
                return Err(AuthError::Combined {
                    primary: Box::new(launcher_err),
                    secondary: Box::new(ias_err),
                })
            }
        },
    };

    let mut profile = profile_from_msa(&tokens.access_token, ticket_prefix)?;
    profile.refresh_token = tokens.refresh_token;
    Ok(profile)
}

// ---------------------------------------------------------------------------
// Cookie / SISU flow
// ---------------------------------------------------------------------------

struct MsaTokens {
    access_token: String,
    refresh_token: String,
}

fn cookies_to_msa(cookie_header: &str) -> Result<MsaTokens, AuthError> {
    const STEP: &str = "cookie authorization code exchange";
    let redirect1 = follow_sisu_redirect(SISU_AUTH_URL, None)?;
    let redirect2 = follow_sisu_redirect(&redirect1, Some(cookie_header))?;
    let code = extract_query_param(&redirect2, "code")
        .filter(|c| !c.trim().is_empty())
        .ok_or(AuthError::MissingAuthCode)?;

    let pairs = [
        ("client_id", MINECRAFT_OAUTH_CLIENT_ID),
        ("code", code.as_str()),
        ("grant_type", "authorization_code"),
        ("redirect_uri", SISU_REDIRECT_URI),
        ("scope", MINECRAFT_OAUTH_SCOPE),
    ];
    let reply = call(
        STEP,
        agent()
            .post(OAUTH_TOKEN_URL)
            .set("Content-Type", "application/x-www-form-urlencoded")
            .set("Accept", "application/json")
            .send_string(&form_body(&pairs)),
    )?;
    check_rate_limit(STEP, reply.status)?;
    if reply.status != 200 {
        return Err(AuthError::Http { step: STEP, status: reply.status });
    }
    let value = parse_json(STEP, &reply.body)?;
    let access_token = str_field(STEP, &value, "access_token")?.to_string();
    let refresh_token = value
        .get("refresh_token")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    Ok(MsaTokens { access_token, refresh_token })
}

fn cookies_to_mca_via_sisu(cookie_header: &str) -> Result<MinecraftProfile, AuthError> {
    let redirect1 = follow_sisu_redirect(SISU_AUTH_URL, None)?;
    let redirect2 = follow_sisu_redirect(&redirect1, Some(cookie_header))?;
    let redirect3 = follow_sisu_redirect(&redirect2, Some(cookie_header))?;
    let encoded = extract_sisu_access_token(&redirect3)
        .ok_or(AuthError::BadSisuToken("redirect has no accessToken parameter"))?;
    let (uhs, xsts) = parse_sisu_access_token(&encoded)?;
    let mca = xsts_to_mca(&xsts, &uhs)?;
    profile_from_mca(&mca)
}

fn follow_sisu_redirect(url: &str, cookie_header: Option<&str>) -> Result<String, AuthError> {
    let normalized = url.replace(' ', "%20");
    let mut request = agent()
        .get(&normalized)
        .set("User-Agent", COOKIE_USER_AGENT)
        .set("Accept", "text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8")
        .set("Accept-Language", "en-US,en;q=0.8");
    if let Some(cookie) = cookie_header {
        if !cookie.trim().is_empty() && is_sisu_cookie_target(&normalized) {
            request = request.set("Cookie", cookie);
        }
    }

    let reply = call("SISU redirect", request.call())?;
    check_rate_limit("SISU redirect", reply.status)?;
    let is_redirect = matches!(reply.status, 301 | 302 | 303 | 307 | 308);
    let location = reply
        .location
        .as_deref()
        .map(str::trim)
        .filter(|l| !l.is_empty());

    if is_redirect {
        let location = location.ok_or(AuthError::MissingLocation)?;
        return Ok(location.replace(' ', "%20"));
    }
    // Some SISU steps answer 200 with a Location header or an HTML meta refresh.
    if let Some(location) = location {
        return Ok(location.replace(' ', "%20"));
    }
    if let Some(meta) = extract_meta_refresh(&reply.body) {
        return Ok(meta.replace(' ', "%20"));
    }
    Err(AuthError::UnexpectedSisuStatus { status: reply.status })
}

// ---------------------------------------------------------------------------
// Xbox Live / XSTS / Minecraft services
// ---------------------------------------------------------------------------

fn profile_from_msa(msa_access: &str, ticket_prefix: &str) -> Result<MinecraftProfile, AuthError> {
    let mca = msa_to_mca(msa_access, ticket_prefix)?;
    profile_from_mca(&mca)
}

fn msa_to_mca(msa_access: &str, ticket_prefix: &str) -> Result<String, AuthError> {
    const STEP_XBL: &str = "Xbox Live user authenticate";
    const STEP_XSTS: &str = "Xbox Live XSTS authorize";

    let xbl_body = json!({
        "Properties": {
            "AuthMethod": "RPS",
            "SiteName": "user.auth.xboxlive.com",
            "RpsTicket": format!("{ticket_prefix}{msa_access}"),
        },
        "RelyingParty": "http://auth.xboxlive.com",
        "TokenType": "JWT",
    });
    let reply = call(
        STEP_XBL,
        agent()
            .post(XBL_AUTH_URL)
            .set("Content-Type", "application/json")
            .set("Accept", "application/json")
            .send_string(&xbl_body.to_string()),
    )?;
    check_rate_limit(STEP_XBL, reply.status)?;
    if reply.status != 200 {
        return Err(AuthError::Http { step: STEP_XBL, status: reply.status });
    }
    let xbl_value = parse_json(STEP_XBL, &reply.body)?;
    let xbl = str_field(STEP_XBL, &xbl_value, "Token")?.to_string();

    let xsts_body = json!({
        "Properties": {
            "SandboxId": "RETAIL",
            "UserTokens": [xbl],
        },
        "RelyingParty": "rp://api.minecraftservices.com/",
        "TokenType": "JWT",
    });
    let reply = call(
        STEP_XSTS,
        agent()
            .post(XSTS_AUTH_URL)
            .set("Content-Type", "application/json")
            .set("Accept", "application/json")
            .send_string(&xsts_body.to_string()),
    )?;
    check_rate_limit(STEP_XSTS, reply.status)?;
    if let Some(err) = xsts_error(reply.status, reply.xerr.as_deref()) {
        return Err(err);
    }
    if reply.status != 200 {
        return Err(AuthError::Http { step: STEP_XSTS, status: reply.status });
    }
    let value = parse_json(STEP_XSTS, &reply.body)?;
    let xsts = str_field(STEP_XSTS, &value, "Token")?.to_string();
    let uhs = value
        .pointer("/DisplayClaims/xui/0/uhs")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| AuthError::InvalidJson {
            step: STEP_XSTS,
            detail: "missing DisplayClaims.xui[0].uhs".to_string(),
        })?;
    xsts_to_mca(&xsts, uhs)
}

fn xsts_error(status: u16, xerr: Option<&str>) -> Option<AuthError> {
    if status != 401 {
        return None;
    }
    Some(match xerr.map(str::trim) {
        Some("2148916233") => AuthError::NoXboxAccount,
        Some("2148916238") => AuthError::ChildAccount,
        Some("2148916235") => AuthError::RegionUnavailable,
        Some(code) if !code.is_empty() => AuthError::XstsRejected { code: code.to_string() },
        _ => AuthError::Rejected { step: "Xbox Live XSTS authorize" },
    })
}

fn xsts_to_mca(xsts: &str, uhs: &str) -> Result<String, AuthError> {
    const STEP: &str = "Minecraft login_with_xbox";
    let body = json!({ "identityToken": format!("XBL3.0 x={uhs};{xsts}") });
    let reply = call(
        STEP,
        agent()
            .post(MINECRAFT_LOGIN_URL)
            .set("Content-Type", "application/json")
            .set("Accept", "application/json")
            .send_string(&body.to_string()),
    )?;
    check_rate_limit(STEP, reply.status)?;
    if matches!(reply.status, 401 | 403) {
        return Err(AuthError::Rejected { step: STEP });
    }
    if reply.status != 200 {
        return Err(AuthError::Http { step: STEP, status: reply.status });
    }
    let value = parse_json(STEP, &reply.body)?;
    Ok(str_field(STEP, &value, "access_token")?.to_string())
}

fn profile_from_mca(mca: &str) -> Result<MinecraftProfile, AuthError> {
    const STEP: &str = "Minecraft profile lookup";
    let reply = call(
        STEP,
        agent()
            .get(MINECRAFT_PROFILE_URL)
            .set("Authorization", &format!("Bearer {mca}"))
            .set("Accept", "application/json")
            .call(),
    )?;
    check_rate_limit(STEP, reply.status)?;
    if matches!(reply.status, 401 | 403) {
        return Err(AuthError::Rejected { step: STEP });
    }
    if reply.status != 200 {
        return Err(AuthError::Http { step: STEP, status: reply.status });
    }
    let value = parse_json(STEP, &reply.body)?;
    Ok(MinecraftProfile {
        name: str_field(STEP, &value, "name")?.to_string(),
        uuid: str_field(STEP, &value, "id")?.to_string(),
        access_token: mca.to_string(),
        refresh_token: String::new(),
    })
}

fn refresh_to_msa(
    refresh: &str,
    client_id: &str,
    scope: &str,
    redirect_uri: Option<&str>,
) -> Result<MsaTokens, AuthError> {
    const STEP: &str = "Microsoft refresh token exchange";
    let mut pairs: Vec<(&str, &str)> = vec![
        ("client_id", client_id),
        ("grant_type", "refresh_token"),
        ("refresh_token", refresh),
        ("scope", scope),
    ];
    if let Some(uri) = redirect_uri {
        pairs.push(("redirect_uri", uri));
    }
    let reply = call(
        STEP,
        agent()
            .post(OAUTH_TOKEN_URL)
            .set("Content-Type", "application/x-www-form-urlencoded")
            .set("Accept", "application/json")
            .send_string(&form_body(&pairs)),
    )?;
    check_rate_limit(STEP, reply.status)?;
    if reply.status != 200 {
        return Err(AuthError::Http { step: STEP, status: reply.status });
    }
    let value = parse_json(STEP, &reply.body)?;
    let access_token = str_field(STEP, &value, "access_token")?.to_string();
    // Microsoft rotates refresh tokens on most exchanges; keep the old one if none is returned.
    let rotated = value
        .get("refresh_token")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(refresh)
        .to_string();
    Ok(MsaTokens { access_token, refresh_token: rotated })
}

// ---------------------------------------------------------------------------
// HTTP plumbing
// ---------------------------------------------------------------------------

fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(10))
        .timeout_read(Duration::from_secs(25))
        .timeout_write(Duration::from_secs(25))
        // Redirects are handled manually so session cookies are only replayed to allowed hosts.
        .redirects(0)
        .build()
}

struct Reply {
    status: u16,
    location: Option<String>,
    xerr: Option<String>,
    body: String,
}

fn call(step: &'static str, result: Result<ureq::Response, ureq::Error>) -> Result<Reply, AuthError> {
    let (status, response) = match result {
        Ok(response) => (response.status(), response),
        Err(ureq::Error::Status(code, response)) => (code, response),
        Err(ureq::Error::Transport(t)) => {
            return Err(AuthError::Transport { step, detail: t.to_string() })
        }
    };
    let location = response.header("location").map(str::to_string);
    let xerr = response.header("xerr").map(str::to_string);
    let body = response
        .into_string()
        .map_err(|e| AuthError::Transport { step, detail: e.to_string() })?;
    Ok(Reply { status, location, xerr, body })
}

fn check_rate_limit(step: &'static str, status: u16) -> Result<(), AuthError> {
    if status == 429 {
        Err(AuthError::RateLimited { step })
    } else {
        Ok(())
    }
}

fn parse_json(step: &'static str, body: &str) -> Result<Value, AuthError> {
    serde_json::from_str(body).map_err(|e| AuthError::InvalidJson { step, detail: e.to_string() })
}

fn str_field<'a>(step: &'static str, value: &'a Value, key: &str) -> Result<&'a str, AuthError> {
    value
        .get(key)
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| AuthError::InvalidJson {
            step,
            detail: format!("missing \"{key}\""),
        })
}

fn nonempty(value: Option<&str>) -> Option<&str> {
    value.map(str::trim).filter(|s| !s.is_empty())
}

// ---------------------------------------------------------------------------
// Pure helpers (unit-tested without a network)
// ---------------------------------------------------------------------------

/// Only these hosts may receive session cookies: HTTPS `live.com` (incl. subdomains)
/// and `sisu.xboxlive.com`. Every other SISU hop is followed without the Cookie header.
pub fn is_sisu_cookie_target(url: &str) -> bool {
    let Some(host) = https_host(url) else {
        return false;
    };
    let host = host.to_ascii_lowercase();
    host == "live.com"
        || host.ends_with(".live.com")
        || host == "sisu.xboxlive.com"
}

fn https_host(url: &str) -> Option<&str> {
    let trimmed = url.trim_start();
    let rest = trimmed.strip_prefix("https://").or_else(|| {
        trimmed
            .get(..8)
            .filter(|scheme| scheme.eq_ignore_ascii_case("https://"))
            .map(|_| &trimmed[8..])
    })?;
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let authority = &rest[..end];
    if authority.is_empty() || authority.contains(char::is_whitespace) {
        return None;
    }
    // Drop any userinfo (`live.com@evil.example` -> `evil.example`).
    let host_port = authority.rsplit('@').next().unwrap_or(authority);
    if host_port.starts_with('[') {
        return None; // IPv6 literals are not Microsoft login hosts.
    }
    let host = host_port.split(':').next().unwrap_or(host_port);
    if host.is_empty() {
        None
    } else {
        Some(host)
    }
}

/// Finds `param=` only at a real query-parameter boundary (start, `?`, `&`, `;`, `#`)
/// so `error_code=` never matches `code=`. Percent-decodes the value (`+` -> space).
pub fn extract_query_param(url: &str, param: &str) -> Option<String> {
    if url.is_empty() || param.is_empty() {
        return None;
    }
    let needle = format!("{param}=");
    let bytes = url.as_bytes();
    let mut from = 0;
    while from + needle.len() <= url.len() {
        let rel = url[from..].find(&needle)?;
        let idx = from + rel;
        let boundary_ok = idx == 0 || matches!(bytes[idx - 1], b'?' | b'&' | b';' | b'#');
        if boundary_ok {
            let raw = &url[idx + needle.len()..];
            let end = raw.find(['&', ';', '#']).unwrap_or(raw.len());
            return Some(percent_decode_query(&raw[..end]));
        }
        from = idx + needle.len();
    }
    None
}

fn percent_decode_query(value: &str) -> String {
    let bytes = value.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            b'%' if i + 2 < bytes.len() => {
                let hi = (bytes[i + 1] as char).to_digit(16);
                let lo = (bytes[i + 2] as char).to_digit(16);
                match (hi, lo) {
                    (Some(hi), Some(lo)) => {
                        out.push((hi * 16 + lo) as u8);
                        i += 3;
                    }
                    _ => {
                        out.push(bytes[i]);
                        i += 1;
                    }
                }
            }
            b => {
                out.push(b);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Reads `accessToken=` from a SISU redirect URL.
pub fn extract_sisu_access_token(url: &str) -> Option<String> {
    extract_query_param(url, "accessToken")
        .or_else(|| {
            // Mirror the legacy scan when the value is not at a standard boundary.
            let idx = url.find("accessToken=")? + "accessToken=".len();
            let raw = &url[idx..];
            let end = raw.find(['&', '#']).unwrap_or(raw.len());
            Some(percent_decode_query(&raw[..end]))
        })
        .filter(|v| !v.trim().is_empty())
}

fn extract_meta_refresh(body: &str) -> Option<String> {
    let lower = body.to_ascii_lowercase();
    let idx = lower
        .find("http-equiv=\"refresh\"")
        .or_else(|| lower.find("http-equiv='refresh'"))?;
    let url_idx = lower[idx..].find("url=")? + idx;
    let sub = body[url_idx + 4..].trim_start();
    let sub = sub.strip_prefix('"').or_else(|| sub.strip_prefix('\'')).unwrap_or(sub);
    let end = sub
        .find(|c: char| c == '"' || c == '\'' || c == '>' || c.is_whitespace())
        .unwrap_or(sub.len());
    let value = sub[..end].trim().trim_end_matches(';').trim();
    if value.is_empty() {
        None
    } else {
        Some(value.to_string())
    }
}

fn decode_sisu_base64(encoded: &str) -> Option<String> {
    let cleaned: String = encoded.chars().filter(|c| !c.is_whitespace()).collect();
    let rem = cleaned.len() % 4;
    let padded = if rem == 0 {
        cleaned
    } else {
        format!("{cleaned}{}", "=".repeat(4 - rem))
    };
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(padded.as_bytes())
        .or_else(|_| base64::engine::general_purpose::URL_SAFE.decode(padded.as_bytes()))
        .ok()?;
    String::from_utf8(bytes).ok()
}

fn get_ci<'a>(value: &'a Value, key: &str) -> Option<&'a Value> {
    value
        .as_object()?
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case(key))
        .map(|(_, v)| v)
}

/// Decodes the `accessToken` parameter from the SISU redirect: a base64-encoded
/// JSON-ish blob that embeds the XSTS `Token` and `DisplayClaims.xui[0].uhs`.
pub fn parse_sisu_access_token(encoded: &str) -> Result<(String, String), AuthError> {
    let decoded = decode_sisu_base64(encoded)
        .ok_or(AuthError::BadSisuToken("accessToken is not valid base64"))?;
    const RP_MARKER: &str = "\"rp://api.minecraftservices.com/\"";
    let rp = decoded
        .find(RP_MARKER)
        .ok_or(AuthError::BadSisuToken("payload has no rp://api.minecraftservices.com/ claim"))?;
    let slice = &decoded[rp..];

    // Prefer a real JSON parse of the object that follows the relying-party claim.
    if let Some(brace) = slice.find('{') {
        let mut stream = serde_json::Deserializer::from_str(&slice[brace..]).into_iter::<Value>();
        if let Some(Ok(value)) = stream.next() {
            let uhs = get_ci(&value, "DisplayClaims")
                .and_then(|dc| get_ci(dc, "xui"))
                .and_then(Value::as_array)
                .and_then(|a| a.first())
                .and_then(|first| get_ci(first, "uhs"))
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty());
            let token = get_ci(&value, "Token")
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty());
            if let (Some(uhs), Some(token)) = (uhs, token) {
                return Ok((uhs.to_string(), token.to_string()));
            }
        }
    }

    // Fallback: marker scan matching the original implementation.
    let uhs_marker = "{\"DisplayClaims\":{\"xui\":[{\"uhs\":\"";
    let token_marker = "\"Token\":\"";
    let uhs_start = slice
        .find(uhs_marker)
        .ok_or(AuthError::BadSisuToken("payload has no DisplayClaims uhs"))?
        + uhs_marker.len();
    let uhs_end = slice[uhs_start..]
        .find('"')
        .ok_or(AuthError::BadSisuToken("unterminated uhs"))?
        + uhs_start;
    let token_start = slice
        .find(token_marker)
        .ok_or(AuthError::BadSisuToken("payload has no Token"))?
        + token_marker.len();
    let token_end = slice[token_start..]
        .find('"')
        .ok_or(AuthError::BadSisuToken("unterminated Token"))?
        + token_start;
    Ok((
        slice[uhs_start..uhs_end].to_string(),
        slice[token_start..token_end].to_string(),
    ))
}

fn form_encode(value: &str) -> String {
    use std::fmt::Write as _;
    let mut out = String::with_capacity(value.len());
    for &b in value.as_bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char)
            }
            b' ' => out.push('+'),
            _ => {
                let _ = write!(out, "%{b:02X}");
            }
        }
    }
    out
}

fn form_body(pairs: &[(&str, &str)]) -> String {
    pairs
        .iter()
        .map(|(k, v)| format!("{}={}", form_encode(k), form_encode(v)))
        .collect::<Vec<_>>()
        .join("&")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn query_param_respects_boundaries() {
        assert_eq!(
            extract_query_param("https://x/cb?state=login&code=abc%20def&x=1", "code").as_deref(),
            Some("abc def")
        );
        // `error_code=` must not satisfy a search for `code=`.
        assert_eq!(extract_query_param("https://x/cb?error_code=bad", "code"), None);
        assert_eq!(
            extract_query_param("https://x/cb?error_code=bad&code=good", "code").as_deref(),
            Some("good")
        );
        assert_eq!(extract_query_param("https://x/cb#code=frag", "code").as_deref(), Some("frag"));
        assert_eq!(extract_query_param("https://x/cb;code=semi", "code").as_deref(), Some("semi"));
        assert_eq!(extract_query_param("https://x/cb?code=", "code").as_deref(), Some(""));
        assert_eq!(extract_query_param("", "code"), None);
        assert_eq!(extract_query_param("https://x/cb?code=1", ""), None);
    }

    #[test]
    fn query_param_percent_decoding() {
        assert_eq!(extract_query_param("https://x/?a=1+2", "a").as_deref(), Some("1 2"));
        assert_eq!(extract_query_param("https://x/?a=%2B%2F%3D", "a").as_deref(), Some("+/="));
        // Broken escapes are kept literally.
        assert_eq!(extract_query_param("https://x/?a=%ZZ%4", "a").as_deref(), Some("%ZZ%4"));
    }

    #[test]
    fn sisu_cookie_allowlist_is_https_only_and_host_bound() {
        assert!(is_sisu_cookie_target("https://live.com/x"));
        assert!(is_sisu_cookie_target("https://login.live.com/oauth20_authorize.srf"));
        assert!(is_sisu_cookie_target("HTTPS://LOGIN.LIVE.COM/path"));
        assert!(is_sisu_cookie_target("https://sisu.xboxlive.com/connect/XboxLive/"));

        assert!(!is_sisu_cookie_target("http://login.live.com/"));
        assert!(!is_sisu_cookie_target("https://evil.com/"));
        assert!(!is_sisu_cookie_target("https://live.com.evil.com/"));
        assert!(!is_sisu_cookie_target("https://evil.com/?next=live.com"));
        assert!(!is_sisu_cookie_target("https://live.com@evil.com/"));
        assert!(!is_sisu_cookie_target("https://xboxlive.com/"));
        assert!(!is_sisu_cookie_target("ftp://login.live.com/"));
        assert!(!is_sisu_cookie_target("not a url"));
    }

    #[test]
    fn meta_refresh_extraction() {
        let body = r#"<html><head><meta http-equiv="Refresh" content="0; url=https://login.live.com/next?x=1"></head></html>"#;
        assert_eq!(
            extract_meta_refresh(body).as_deref(),
            Some("https://login.live.com/next?x=1")
        );
        let single = "<meta http-equiv='refresh' content='0;URL=https://sisu.xboxlive.com/x'>";
        assert_eq!(
            extract_meta_refresh(single).as_deref(),
            Some("https://sisu.xboxlive.com/x")
        );
        assert_eq!(extract_meta_refresh("<html>no refresh</html>"), None);
        assert_eq!(extract_meta_refresh(r#"<meta http-equiv="refresh" content="5">"#), None);
    }

    fn sisu_blob(payload: &str) -> String {
        base64::engine::general_purpose::STANDARD.encode(payload.as_bytes())
    }

    #[test]
    fn sisu_access_token_from_json_payload() {
        // SISU accesses return a base64 blob in which the relying-party URL is followed
        // by the XSTS response object holding DisplayClaims and Token.
        let payload = r#"{"relyingParty":"rp://api.minecraftservices.com/","xsts":{"DisplayClaims":{"xui":[{"uhs":"12345"}]},"Token":"XSTS-TOKEN"},"other":1}"#;
        let url = format!("https://sisu.xboxlive.com/redirect?accessToken={}", sisu_blob(payload).replace('+', "%2B").replace('/', "%2F").replace('=', "%3D"));
        let encoded = extract_sisu_access_token(&url).unwrap();
        assert_eq!(parse_sisu_access_token(&encoded).unwrap(), ("12345".to_string(), "XSTS-TOKEN".to_string()));
    }

    #[test]
    fn sisu_access_token_falls_back_to_marker_scan() {
        // Truncated JSON object: the JSON stream fails, so the marker scan takes over.
        let payload = "{\"relyingParty\":\"rp://api.minecraftservices.com/\",{\"DisplayClaims\":{\"xui\":[{\"uhs\":\"uhs-1\"}]},\"Token\":\"tok-1\"";
        let encoded = sisu_blob(payload);
        assert_eq!(
            parse_sisu_access_token(&encoded).unwrap(),
            ("uhs-1".to_string(), "tok-1".to_string())
        );
        assert!(parse_sisu_access_token("").is_err());
        assert!(parse_sisu_access_token("!!!").is_err());
        let no_rp = sisu_blob(r#"{"DisplayClaims":{"xui":[{"uhs":"u"}]},"Token":"t"}"#);
        assert!(parse_sisu_access_token(&no_rp).is_err());
    }

    #[test]
    fn sisu_access_token_param_extraction() {
        assert_eq!(
            extract_sisu_access_token("https://sisu.xboxlive.com/x?accessToken=abc%2Bdef&state=1").as_deref(),
            Some("abc+def")
        );
        assert_eq!(extract_sisu_access_token("https://sisu.xboxlive.com/x?state=1"), None);
        assert_eq!(extract_sisu_access_token("https://x/?accessToken="), None);
    }

    #[test]
    fn xsts_errors_are_mapped() {
        assert_eq!(xsts_error(401, Some("2148916233")), Some(AuthError::NoXboxAccount));
        assert_eq!(xsts_error(401, Some("2148916238")), Some(AuthError::ChildAccount));
        assert_eq!(xsts_error(401, Some("2148916235")), Some(AuthError::RegionUnavailable));
        assert_eq!(
            xsts_error(401, Some("2148916236")),
            Some(AuthError::XstsRejected { code: "2148916236".to_string() })
        );
        assert_eq!(
            xsts_error(401, None),
            Some(AuthError::Rejected { step: "Xbox Live XSTS authorize" })
        );
        assert_eq!(xsts_error(200, None), None);
        assert_eq!(xsts_error(500, Some("2148916233")), None);
    }

    #[test]
    fn form_encoding_matches_application_x_www_form_urlencoded() {
        assert_eq!(form_encode("a b+c/d:e"), "a+b%2Bc%2Fd%3Ae");
        assert_eq!(form_encode("M.C5_abc-1.2!*"), "M.C5_abc-1.2%21%2A");
        assert_eq!(form_body(&[("grant_type", "refresh_token"), ("scope", "XboxLive.signin XboxLive.offline_access")]), "grant_type=refresh_token&scope=XboxLive.signin+XboxLive.offline_access");
    }

    #[test]
    fn error_display_mentions_what_failed() {
        let msg = AuthError::Combined {
            primary: Box::new(AuthError::Http { step: "Microsoft refresh token exchange", status: 400 }),
            secondary: Box::new(AuthError::UnexpectedSisuStatus { status: 302 }),
        }
        .to_string();
        assert!(msg.contains("Microsoft refresh token exchange"));
        assert!(msg.contains("unexpected HTTP 400"));
        assert!(msg.contains("SISU sign-in"));
    }
}
