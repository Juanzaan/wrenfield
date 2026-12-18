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
use std::io::Read;
use std::time::Duration;

use base64::Engine as _;
use serde_json::{json, Value};

use crate::cookie::ParsedCredentials;
use crate::jwt::{expiry_unix, now_unix};
use crate::limits::{
    json_depth, CLOCK_SKEW_SECS, MAX_ACCESS_TOKEN_BYTES, MAX_JSON_DEPTH, MAX_REDIRECT_BYTES,
    MAX_REFRESH_TOKEN_BYTES, MAX_RESPONSE_BYTES, MAX_SISU_TOKEN_BYTES,
};
use crate::redact::{redact, redacted_secret};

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

#[derive(Clone, PartialEq, Eq)]
pub struct MinecraftProfile {
    pub name: String,
    /// 32 hex characters, no dashes (Minecraft services format).
    pub uuid: String,
    pub access_token: String,
    pub refresh_token: String,
}

/// Redacts both tokens so `{:?}` can never leak credentials into logs or panics.
impl fmt::Debug for MinecraftProfile {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MinecraftProfile")
            .field("name", &self.name)
            .field("uuid", &self.uuid)
            .field("access_token", &redacted_secret(self.access_token.len()))
            .field("refresh_token", &redacted_secret(self.refresh_token.len()))
            .finish()
    }
}

#[derive(Clone, PartialEq, Eq)]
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
    /// The endpoint sent more bytes than the flow is willing to parse.
    ResponseTooLarge { step: &'static str, limit: usize },
    /// HTTP 5xx from an auth endpoint.
    ServerError { step: &'static str, status: u16 },
    /// The Microsoft refresh token is expired or revoked (`invalid_grant`);
    /// one attempt per OAuth client is made, then this is final.
    RefreshRejected { step: &'static str },
    /// A token was empty, oversized or contained whitespace/control characters.
    InvalidToken { what: &'static str, reason: &'static str },
    /// A SISU redirect pointed somewhere the flow refuses to follow.
    InvalidRedirect { reason: &'static str },
    /// Both credential paths failed (e.g. refresh token, then cookies).
    Combined { primary: Box<AuthError>, secondary: Box<AuthError> },
    /// A Lunar Client account store could not be read or imported.
    LunarStore { detail: String },
}

impl fmt::Display for AuthError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AuthError::Transport { step, detail } => {
                write!(f, "{step}: network error: {}", redact(detail))
            }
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
                write!(f, "{step}: unexpected response: {}", redact(detail))
            }
            AuthError::ResponseTooLarge { step, limit } => {
                write!(f, "{step}: response is larger than {limit} bytes; refusing to parse it")
            }
            AuthError::ServerError { step, status } => {
                write!(f, "{step}: server error (HTTP {status}); try again later")
            }
            AuthError::RefreshRejected { step } => {
                write!(f, "{step}: refresh token expired or was revoked; sign in again")
            }
            AuthError::InvalidToken { what, reason } => {
                write!(f, "{what} is not usable: {reason}")
            }
            AuthError::InvalidRedirect { reason } => {
                write!(f, "SISU sign-in redirect is not usable: {reason}")
            }
            AuthError::Combined { primary, secondary } => {
                write!(f, "{primary}; fallback also failed: {secondary}")
            }
            AuthError::LunarStore { detail } => {
                write!(f, "Lunar account import: {}", redact(detail))
            }
        }
    }
}

/// Same shape as the derived output, but detail strings and token-bearing fields
/// are scrubbed so `{:?}` cannot leak credentials.
impl fmt::Debug for AuthError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AuthError::Transport { step, detail } => f
                .debug_struct("Transport")
                .field("step", step)
                .field("detail", &redact(detail))
                .finish(),
            AuthError::Http { step, status } => f
                .debug_struct("Http")
                .field("step", step)
                .field("status", status)
                .finish(),
            AuthError::RateLimited { step } => {
                f.debug_struct("RateLimited").field("step", step).finish()
            }
            AuthError::Rejected { step } => f.debug_struct("Rejected").field("step", step).finish(),
            AuthError::NoXboxAccount => f.write_str("NoXboxAccount"),
            AuthError::ChildAccount => f.write_str("ChildAccount"),
            AuthError::RegionUnavailable => f.write_str("RegionUnavailable"),
            AuthError::XstsRejected { code } => {
                f.debug_struct("XstsRejected").field("code", code).finish()
            }
            AuthError::MissingToken(what) => f.debug_tuple("MissingToken").field(what).finish(),
            AuthError::UnexpectedSisuStatus { status } => f
                .debug_struct("UnexpectedSisuStatus")
                .field("status", status)
                .finish(),
            AuthError::MissingLocation => f.write_str("MissingLocation"),
            AuthError::MissingAuthCode => f.write_str("MissingAuthCode"),
            AuthError::BadSisuToken(why) => f.debug_tuple("BadSisuToken").field(why).finish(),
            AuthError::InvalidJson { step, detail } => f
                .debug_struct("InvalidJson")
                .field("step", step)
                .field("detail", &redact(detail))
                .finish(),
            AuthError::ResponseTooLarge { step, limit } => f
                .debug_struct("ResponseTooLarge")
                .field("step", step)
                .field("limit", limit)
                .finish(),
            AuthError::ServerError { step, status } => f
                .debug_struct("ServerError")
                .field("step", step)
                .field("status", status)
                .finish(),
            AuthError::RefreshRejected { step } => f
                .debug_struct("RefreshRejected")
                .field("step", step)
                .finish(),
            AuthError::InvalidToken { what, reason } => f
                .debug_struct("InvalidToken")
                .field("what", what)
                .field("reason", reason)
                .finish(),
            AuthError::InvalidRedirect { reason } => f
                .debug_struct("InvalidRedirect")
                .field("reason", reason)
                .finish(),
            AuthError::Combined { primary, secondary } => f
                .debug_struct("Combined")
                .field("primary", primary)
                .field("secondary", secondary)
                .finish(),
            AuthError::LunarStore { detail } => f
                .debug_struct("LunarStore")
                .field("detail", &redact(detail))
                .finish(),
        }
    }
}

impl std::error::Error for AuthError {}

/// Resolves any parsed import record to a Minecraft profile.
pub fn authenticate(creds: &ParsedCredentials) -> Result<MinecraftProfile, AuthError> {
    authenticate_with(creds, &UreqTransport)
}

fn authenticate_with(
    creds: &ParsedCredentials,
    transport: &dyn Transport,
) -> Result<MinecraftProfile, AuthError> {
    let now = now_unix();
    if let Some(token) = nonempty(creds.access_token.as_deref()) {
        // An expired access token only buys a doomed request; refresh first when
        // a refresh token is available. Unknown expiry still goes to the server.
        let can_refresh = nonempty(creds.refresh_token.as_deref()).is_some();
        if !can_refresh || !access_token_expired(token, now) {
            return profile_from_access_token_with(token, transport);
        }
    }

    let mut refresh_err: Option<AuthError> = None;
    if let Some(rt) = nonempty(creds.refresh_token.as_deref()) {
        match profile_from_refresh_token_with(rt, transport) {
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

    let cookie_result = authenticate_with_cookies(&sisu_header, transport);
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

/// True when a JWT access token is expired at `now`, allowing for clock skew.
/// Opaque tokens (no readable `exp`) are never assumed expired.
fn access_token_expired(token: &str, now: u64) -> bool {
    match expiry_unix(token) {
        Some(exp) => exp.saturating_add(CLOCK_SKEW_SECS) <= now,
        None => false,
    }
}

fn authenticate_with_cookies(
    sisu_header: &str,
    transport: &dyn Transport,
) -> Result<MinecraftProfile, AuthError> {
    match cookies_to_msa(sisu_header, transport) {
        Ok(msa) => match profile_from_msa(&msa.access_token, "t=", transport) {
            Ok(mut profile) => {
                profile.refresh_token = msa.refresh_token;
                Ok(profile)
            }
            Err(oauth_err) => match cookies_to_mca_via_sisu(sisu_header, transport) {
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
        Err(msa_err) => match cookies_to_mca_via_sisu(sisu_header, transport) {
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
    profile_from_access_token_with(token, &UreqTransport)
}

fn profile_from_access_token_with(
    token: &str,
    transport: &dyn Transport,
) -> Result<MinecraftProfile, AuthError> {
    let token = checked_token(token, "access token", MAX_ACCESS_TOKEN_BYTES)?;
    profile_from_mca(token, transport)
}

/// Exchanges a Microsoft refresh token for a full Minecraft session.
///
/// Tries the official launcher OAuth client first (`t=` RPS ticket), then the
/// account-switcher OAuth client (`d=` RPS ticket) because a refresh token is bound
/// to the client that issued it. Each client is attempted at most once: a
/// rejected refresh token returns an error instead of spinning.
pub fn profile_from_refresh_token(refresh: &str) -> Result<MinecraftProfile, AuthError> {
    profile_from_refresh_token_with(refresh, &UreqTransport)
}

fn profile_from_refresh_token_with(
    refresh: &str,
    transport: &dyn Transport,
) -> Result<MinecraftProfile, AuthError> {
    let refresh = checked_token(refresh, "refresh token", MAX_REFRESH_TOKEN_BYTES)?;

    let (tokens, ticket_prefix) = match refresh_to_msa(
        refresh,
        MINECRAFT_OAUTH_CLIENT_ID,
        MINECRAFT_OAUTH_SCOPE,
        Some(MINECRAFT_REDIRECT_URI),
        transport,
    ) {
        Ok(tokens) => (tokens, "t="),
        Err(launcher_err) => match refresh_to_msa(
            refresh,
            IAS_OAUTH_CLIENT_ID,
            IAS_OAUTH_SCOPE,
            None,
            transport,
        ) {
            Ok(tokens) => (tokens, "d="),
            Err(ias_err) => {
                return Err(AuthError::Combined {
                    primary: Box::new(launcher_err),
                    secondary: Box::new(ias_err),
                })
            }
        },
    };

    let mut profile = profile_from_msa(&tokens.access_token, ticket_prefix, transport)?;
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

/// Redacts both tokens; the struct only exists mid-flow but may show up in test output.
impl fmt::Debug for MsaTokens {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MsaTokens")
            .field("access_token", &redacted_secret(self.access_token.len()))
            .field("refresh_token", &redacted_secret(self.refresh_token.len()))
            .finish()
    }
}

fn cookies_to_msa(
    cookie_header: &str,
    transport: &dyn Transport,
) -> Result<MsaTokens, AuthError> {
    const STEP: &str = "cookie authorization code exchange";
    let redirect1 = follow_sisu_redirect(SISU_AUTH_URL, None, transport)?;
    let redirect2 = follow_sisu_redirect(&redirect1, Some(cookie_header), transport)?;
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
        transport.execute(
            &HttpRequest::post(OAUTH_TOKEN_URL)
                .header("Content-Type", "application/x-www-form-urlencoded")
                .header("Accept", "application/json")
                .body(form_body(&pairs)),
        ),
    )?;
    if reply.status != 200 {
        return Err(http_error(STEP, reply.status));
    }
    let value = parse_json(STEP, &reply.body)?;
    let access_token = checked_token(
        str_field(STEP, &value, "access_token")?,
        "Microsoft access token",
        MAX_ACCESS_TOKEN_BYTES,
    )?
    .to_string();
    let refresh_token = bounded_refresh_token(value.get("refresh_token").and_then(Value::as_str), "")?;
    Ok(MsaTokens { access_token, refresh_token })
}

fn cookies_to_mca_via_sisu(
    cookie_header: &str,
    transport: &dyn Transport,
) -> Result<MinecraftProfile, AuthError> {
    let redirect1 = follow_sisu_redirect(SISU_AUTH_URL, None, transport)?;
    let redirect2 = follow_sisu_redirect(&redirect1, Some(cookie_header), transport)?;
    let redirect3 = follow_sisu_redirect(&redirect2, Some(cookie_header), transport)?;
    let encoded = extract_sisu_access_token(&redirect3)
        .ok_or(AuthError::BadSisuToken("redirect has no accessToken parameter"))?;
    let (uhs, xsts) = parse_sisu_access_token(&encoded)?;
    let mca = xsts_to_mca(&xsts, &uhs, transport)?;
    profile_from_mca(&mca, transport)
}

fn follow_sisu_redirect(
    url: &str,
    cookie_header: Option<&str>,
    transport: &dyn Transport,
) -> Result<String, AuthError> {
    const STEP: &str = "SISU redirect";
    let normalized = url.replace(' ', "%20");
    let mut request = HttpRequest::get(&normalized)
        .header("User-Agent", COOKIE_USER_AGENT)
        .header("Accept", "text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8")
        .header("Accept-Language", "en-US,en;q=0.8");
    if let Some(cookie) = cookie_header {
        if !cookie.trim().is_empty() && is_sisu_cookie_target(&normalized) {
            request = request.header("Cookie", cookie);
        }
    }

    let reply = call(STEP, transport.execute(&request))?;
    match reply.status {
        401 | 403 => return Err(AuthError::Rejected { step: STEP }),
        429 => return Err(AuthError::RateLimited { step: STEP }),
        500..=599 => return Err(AuthError::ServerError { step: STEP, status: reply.status }),
        _ => {}
    }
    let is_redirect = matches!(reply.status, 301 | 302 | 303 | 307 | 308);
    let location = reply
        .location
        .as_deref()
        .map(str::trim)
        .filter(|l| !l.is_empty());

    if is_redirect {
        let location = location.ok_or(AuthError::MissingLocation)?;
        return resolve_redirect(&normalized, location);
    }
    // Some SISU steps answer 200 with a Location header or an HTML meta refresh.
    if let Some(location) = location {
        return resolve_redirect(&normalized, location);
    }
    if let Some(meta) = extract_meta_refresh(&reply.body) {
        return resolve_redirect(&normalized, &meta);
    }
    Err(AuthError::UnexpectedSisuStatus { status: reply.status })
}

// ---------------------------------------------------------------------------
// Xbox Live / XSTS / Minecraft services
// ---------------------------------------------------------------------------

fn profile_from_msa(
    msa_access: &str,
    ticket_prefix: &str,
    transport: &dyn Transport,
) -> Result<MinecraftProfile, AuthError> {
    let mca = msa_to_mca(msa_access, ticket_prefix, transport)?;
    profile_from_mca(&mca, transport)
}

fn msa_to_mca(
    msa_access: &str,
    ticket_prefix: &str,
    transport: &dyn Transport,
) -> Result<String, AuthError> {
    const STEP_XBL: &str = "Xbox Live user authenticate";
    const STEP_XSTS: &str = "Xbox Live XSTS authorize";

    let msa_access = checked_token(msa_access, "Microsoft access token", MAX_ACCESS_TOKEN_BYTES)?;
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
        transport.execute(
            &HttpRequest::post(XBL_AUTH_URL)
                .header("Content-Type", "application/json")
                .header("Accept", "application/json")
                .body(xbl_body.to_string()),
        ),
    )?;
    if reply.status != 200 {
        return Err(http_error(STEP_XBL, reply.status));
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
        transport.execute(
            &HttpRequest::post(XSTS_AUTH_URL)
                .header("Content-Type", "application/json")
                .header("Accept", "application/json")
                .body(xsts_body.to_string()),
        ),
    )?;
    if let Some(err) = xsts_error(reply.status, reply.xerr.as_deref()) {
        return Err(err);
    }
    if reply.status != 200 {
        return Err(http_error(STEP_XSTS, reply.status));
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
    xsts_to_mca(&xsts, uhs, transport)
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

fn xsts_to_mca(xsts: &str, uhs: &str, transport: &dyn Transport) -> Result<String, AuthError> {
    const STEP: &str = "Minecraft login_with_xbox";
    let xsts = checked_token(xsts, "XSTS token", MAX_ACCESS_TOKEN_BYTES)?;
    let uhs = checked_token(uhs, "Xbox user hash", 256)?;
    let body = json!({ "identityToken": format!("XBL3.0 x={uhs};{xsts}") });
    let reply = call(
        STEP,
        transport.execute(
            &HttpRequest::post(MINECRAFT_LOGIN_URL)
                .header("Content-Type", "application/json")
                .header("Accept", "application/json")
                .body(body.to_string()),
        ),
    )?;
    if reply.status != 200 {
        return Err(http_error(STEP, reply.status));
    }
    let value = parse_json(STEP, &reply.body)?;
    Ok(str_field(STEP, &value, "access_token")?.to_string())
}

fn profile_from_mca(mca: &str, transport: &dyn Transport) -> Result<MinecraftProfile, AuthError> {
    const STEP: &str = "Minecraft profile lookup";
    let mca = checked_token(mca, "Minecraft access token", MAX_ACCESS_TOKEN_BYTES)?;
    let reply = call(
        STEP,
        transport.execute(
            &HttpRequest::get(MINECRAFT_PROFILE_URL)
                .header("Authorization", &format!("Bearer {mca}"))
                .header("Accept", "application/json"),
        ),
    )?;
    if reply.status != 200 {
        return Err(http_error(STEP, reply.status));
    }
    let value = parse_json(STEP, &reply.body)?;
    let name = str_field(STEP, &value, "name")?.to_string();
    if !valid_profile_name(&name) {
        return Err(AuthError::InvalidJson {
            step: STEP,
            detail: "profile name is not a valid Minecraft username".to_string(),
        });
    }
    let uuid = profile_uuid_hex(str_field(STEP, &value, "id")?)?;
    Ok(MinecraftProfile {
        name,
        uuid,
        access_token: mca.to_string(),
        refresh_token: String::new(),
    })
}

/// Minecraft profile names are 1-16 chars of `[A-Za-z0-9_]`.
fn valid_profile_name(name: &str) -> bool {
    let len = name.chars().count();
    (1..=16).contains(&len) && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// Normalises the services UUID to 32 lowercase hex characters (its documented
/// shape in [`MinecraftProfile`]); dashes from other endpoints are accepted.
fn profile_uuid_hex(raw: &str) -> Result<String, AuthError> {
    let hex: String = raw
        .trim()
        .chars()
        .filter(|c| *c != '-')
        .collect::<String>()
        .to_ascii_lowercase();
    if hex.len() != 32 || !hex.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err(AuthError::InvalidJson {
            step: "Minecraft profile lookup",
            detail: "profile id is not a 32-hex Minecraft UUID".to_string(),
        });
    }
    Ok(hex)
}

fn refresh_to_msa(
    refresh: &str,
    client_id: &str,
    scope: &str,
    redirect_uri: Option<&str>,
    transport: &dyn Transport,
) -> Result<MsaTokens, AuthError> {
    const STEP: &str = "Microsoft refresh token exchange";
    let refresh = checked_token(refresh, "refresh token", MAX_REFRESH_TOKEN_BYTES)?;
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
        transport.execute(
            &HttpRequest::post(OAUTH_TOKEN_URL)
                .header("Content-Type", "application/x-www-form-urlencoded")
                .header("Accept", "application/json")
                .body(form_body(&pairs)),
        ),
    )?;
    if reply.status != 200 {
        // `invalid_grant` means the refresh token itself is dead; retrying the
        // same client cannot help, so report it as final instead of transient.
        if matches!(reply.status, 400 | 401) && body_mentions_invalid_grant(&reply.body) {
            return Err(AuthError::RefreshRejected { step: STEP });
        }
        return Err(http_error(STEP, reply.status));
    }
    let value = parse_json(STEP, &reply.body)?;
    let access_token =
        checked_token(str_field(STEP, &value, "access_token")?, "Microsoft access token", MAX_ACCESS_TOKEN_BYTES)?
            .to_string();
    // Microsoft rotates refresh tokens on most exchanges; keep the old one if none is returned.
    let rotated = bounded_refresh_token(value.get("refresh_token").and_then(Value::as_str), refresh)?;
    Ok(MsaTokens { access_token, refresh_token: rotated })
}

fn body_mentions_invalid_grant(body: &str) -> bool {
    let body = body.to_ascii_lowercase();
    body.contains("invalid_grant") || body.contains("invalid grant")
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum HttpMethod {
    Get,
    Post,
}

/// One HTTP request, described independently of `ureq` so the flows can run over
/// an injected transport in tests.
struct HttpRequest {
    method: HttpMethod,
    url: String,
    headers: Vec<(String, String)>,
    body: Option<String>,
}

impl HttpRequest {
    fn get(url: &str) -> Self {
        Self { method: HttpMethod::Get, url: url.to_string(), headers: Vec::new(), body: None }
    }

    fn post(url: &str) -> Self {
        Self { method: HttpMethod::Post, url: url.to_string(), headers: Vec::new(), body: None }
    }

    fn header(mut self, name: &str, value: impl Into<String>) -> Self {
        self.headers.push((name.to_string(), value.into()));
        self
    }

    fn body(mut self, body: String) -> Self {
        self.body = Some(body);
        self
    }
}

/// One HTTP round trip. The production implementation is [`UreqTransport`];
/// tests inject canned replies instead of touching the network.
trait Transport {
    fn execute(&self, request: &HttpRequest) -> Result<Reply, String>;
}

/// `ureq` with the auth flow's timeouts, no automatic redirects and a bounded read.
struct UreqTransport;

impl Transport for UreqTransport {
    fn execute(&self, request: &HttpRequest) -> Result<Reply, String> {
        let agent = agent();
        let mut pending = match request.method {
            HttpMethod::Get => agent.get(&request.url),
            HttpMethod::Post => agent.post(&request.url),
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
            Err(ureq::Error::Transport(error)) => return Err(error.to_string()),
        };
        let location = response.header("location").map(str::to_string);
        let xerr = response.header("xerr").map(str::to_string);
        // Read one byte past the cap so `call` can tell "at the limit" from "over it".
        let mut body = Vec::new();
        response
            .into_reader()
            .take((MAX_RESPONSE_BYTES + 1) as u64)
            .read_to_end(&mut body)
            .map_err(|error| error.to_string())?;
        Ok(Reply {
            status,
            location,
            xerr,
            // Servers occasionally send non-UTF-8 error pages; JSON parsing decides.
            body: String::from_utf8_lossy(&body).into_owned(),
        })
    }
}

struct Reply {
    status: u16,
    location: Option<String>,
    xerr: Option<String>,
    body: String,
}

/// Bodies and redirect targets can carry tokens; never print them raw.
impl fmt::Debug for Reply {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Reply")
            .field("status", &self.status)
            .field("location", &self.location.as_deref().map(redact))
            .field("xerr", &self.xerr)
            .field("body", &redact(&self.body))
            .finish()
    }
}

fn call(step: &'static str, result: Result<Reply, String>) -> Result<Reply, AuthError> {
    let reply = result.map_err(|detail| AuthError::Transport { step, detail })?;
    if reply.body.len() > MAX_RESPONSE_BYTES {
        return Err(AuthError::ResponseTooLarge { step, limit: MAX_RESPONSE_BYTES });
    }
    Ok(reply)
}

fn http_error(step: &'static str, status: u16) -> AuthError {
    match status {
        401 | 403 => AuthError::Rejected { step },
        429 => AuthError::RateLimited { step },
        500..=599 => AuthError::ServerError { step, status },
        _ => AuthError::Http { step, status },
    }
}

fn parse_json(step: &'static str, body: &str) -> Result<Value, AuthError> {
    let body = body.trim_start_matches('\u{feff}').trim();
    if body.is_empty() {
        return Err(AuthError::InvalidJson { step, detail: "empty response body".to_string() });
    }
    let value: Value = serde_json::from_str(body)
        .map_err(|e| AuthError::InvalidJson { step, detail: e.to_string() })?;
    if json_depth(&value) > MAX_JSON_DEPTH {
        return Err(AuthError::InvalidJson {
            step,
            detail: format!("JSON nested deeper than {MAX_JSON_DEPTH} levels"),
        });
    }
    Ok(value)
}

fn str_field<'a>(step: &'static str, value: &'a Value, key: &str) -> Result<&'a str, AuthError> {
    value
        .get(key)
        .or_else(|| get_ci(value, key))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| AuthError::InvalidJson {
            step,
            detail: format!("missing \"{key}\""),
        })
}

/// Trims and bounds a token before it is put on the wire.
fn checked_token<'a>(
    raw: &'a str,
    what: &'static str,
    max: usize,
) -> Result<&'a str, AuthError> {
    let token = raw.trim();
    if token.is_empty() {
        return Err(AuthError::MissingToken(what));
    }
    if token.len() > max {
        return Err(AuthError::InvalidToken { what, reason: "too long" });
    }
    if token.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err(AuthError::InvalidToken {
            what,
            reason: "contains whitespace or control characters",
        });
    }
    Ok(token)
}

/// A server-returned refresh token, bounded; falls back to `previous` when the
/// response rotated nothing.
fn bounded_refresh_token(raw: Option<&str>, previous: &str) -> Result<String, AuthError> {
    let token = raw.map(str::trim).filter(|s| !s.is_empty()).unwrap_or(previous);
    if token.len() > MAX_REFRESH_TOKEN_BYTES {
        return Err(AuthError::InvalidToken { what: "refresh token", reason: "too long" });
    }
    Ok(token.to_string())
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
    // `\` ends the authority for URL parsers (it is treated as `/` in https URLs),
    // so `https://evil.example\@live.com/` really requests evil.example.
    let end = rest.find(['/', '?', '#', '\\']).unwrap_or(rest.len());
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

/// Resolves a redirect `Location` against the URL that produced it and refuses
/// anything but HTTPS. Relative targets (`/next`, `next`) are joined to the base
/// so a redirect chain cannot smuggle in a `javascript:`/`http:` hop.
fn resolve_redirect(base: &str, location: &str) -> Result<String, AuthError> {
    let location = location.trim();
    if location.is_empty() {
        return Err(AuthError::InvalidRedirect { reason: "empty Location header" });
    }
    if location.len() > MAX_REDIRECT_BYTES {
        return Err(AuthError::InvalidRedirect { reason: "redirect URL is too long" });
    }
    let normalized = location.replace(' ', "%20");

    // Absolute URL: the scheme is everything before the first ':'.
    if let Some(colon) = location.find(':') {
        let scheme = &location[..colon];
        let is_scheme = !scheme.is_empty()
            && scheme
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'));
        if is_scheme {
            if !scheme.eq_ignore_ascii_case("https") {
                return Err(AuthError::InvalidRedirect {
                    reason: "only https:// redirects are followed",
                });
            }
            return Ok(normalized);
        }
    }

    let origin = https_origin(base).ok_or(AuthError::InvalidRedirect {
        reason: "base URL is not https",
    })?;
    if location.starts_with("//") {
        return Ok(format!("https:{normalized}"));
    }
    if location.starts_with('/') {
        return Ok(format!("{origin}{normalized}"));
    }
    let path = base.split(['?', '#']).next().unwrap_or(base);
    let dir_end = path.rfind('/').map(|i| i + 1).unwrap_or(path.len());
    Ok(format!("{}{normalized}", &path[..dir_end]))
}

fn https_origin(url: &str) -> Option<String> {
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
    Some(format!("https://{authority}"))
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
    if encoded.len() > MAX_SISU_TOKEN_BYTES {
        return Err(AuthError::BadSisuToken("accessToken parameter is too large"));
    }
    let decoded = decode_sisu_base64(encoded)
        .ok_or(AuthError::BadSisuToken("accessToken is not valid base64"))?;
    if decoded.len() > MAX_SISU_TOKEN_BYTES {
        return Err(AuthError::BadSisuToken("decoded accessToken payload is too large"));
    }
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
    fn sisu_cookie_allowlist_sees_through_backslash_authorities() {
        // WHATWG URL parsers treat '\' as a path separator for https URLs, so
        // these requests really go to evil.com while a naive "host after the
        // last '@'" read sees live.com. Cookies must not follow them.
        assert!(!is_sisu_cookie_target("https://evil.com\\@live.com/"));
        assert!(!is_sisu_cookie_target("https://evil.com\\@login.live.com/x"));
        // A real live.com URL with a backslash in its path still qualifies.
        assert!(is_sisu_cookie_target("https://login.live.com\\@x"));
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

    // -----------------------------------------------------------------------
    // Injectable transport (no network)
    // -----------------------------------------------------------------------

    struct MockTransport {
        replies: std::cell::RefCell<std::collections::VecDeque<Result<Reply, String>>>,
        requests: std::cell::RefCell<Vec<HttpRequest>>,
    }

    impl MockTransport {
        fn new(replies: Vec<Result<Reply, String>>) -> Self {
            Self {
                replies: std::cell::RefCell::new(replies.into()),
                requests: std::cell::RefCell::new(Vec::new()),
            }
        }

        fn request_count(&self) -> usize {
            self.requests.borrow().len()
        }

        fn requests(&self) -> std::cell::Ref<'_, Vec<HttpRequest>> {
            self.requests.borrow()
        }
    }

    impl Transport for MockTransport {
        fn execute(&self, request: &HttpRequest) -> Result<Reply, String> {
            self.requests.borrow_mut().push(HttpRequest {
                method: request.method,
                url: request.url.clone(),
                headers: request.headers.clone(),
                body: request.body.clone(),
            });
            self.replies
                .borrow_mut()
                .pop_front()
                .unwrap_or_else(|| Err("mock transport ran out of replies".to_string()))
        }
    }

    fn reply(status: u16, body: &str) -> Result<Reply, String> {
        Ok(Reply { status, location: None, xerr: None, body: body.to_string() })
    }

    fn redirect(status: u16, location: &str) -> Result<Reply, String> {
        Ok(Reply {
            status,
            location: Some(location.to_string()),
            xerr: None,
            body: String::new(),
        })
    }

    fn fake_jwt(exp: u64) -> String {
        use base64::Engine as _;
        let payload = base64::engine::general_purpose::URL_SAFE_NO_PAD
            .encode(format!(r#"{{"exp":{exp}}}"#).as_bytes());
        format!("eyJhbGciOiJSUzI1NiJ9.{payload}.c2ln")
    }

    #[test]
    fn refresh_success_rotates_tokens_over_the_injected_transport() {
        let mock = MockTransport::new(vec![reply(
            200,
            r#"{"access_token":"msa-access","refresh_token":"M.C_rotated"}"#,
        )]);
        let tokens = refresh_to_msa(
            "M.C_old",
            MINECRAFT_OAUTH_CLIENT_ID,
            MINECRAFT_OAUTH_SCOPE,
            Some(MINECRAFT_REDIRECT_URI),
            &mock,
        )
        .unwrap();
        assert_eq!(tokens.access_token, "msa-access");
        assert_eq!(tokens.refresh_token, "M.C_rotated");
        let requests = mock.requests();
        assert_eq!(requests.len(), 1);
        assert_eq!(requests[0].method, HttpMethod::Post);
        assert_eq!(requests[0].url, OAUTH_TOKEN_URL);
        let body = requests[0].body.as_deref().unwrap();
        assert!(body.contains("grant_type=refresh_token"), "{body}");
        assert!(body.contains("refresh_token=M.C_old"), "{body}");
    }

    #[test]
    fn expired_refresh_token_is_a_clean_bounded_error() {
        let mock = MockTransport::new(vec![
            reply(400, r#"{"error":"invalid_grant","error_description":"The refresh token is expired."}"#),
            reply(400, r#"{"error":"invalid_grant"}"#),
        ]);
        let err = profile_from_refresh_token_with("M.C_expired_refresh_value", &mock).unwrap_err();
        assert_eq!(mock.request_count(), 2, "one attempt per OAuth client, never a loop");
        match &err {
            AuthError::Combined { primary, secondary } => {
                assert!(matches!(**primary, AuthError::RefreshRejected { .. }), "{primary:?}");
                assert!(matches!(**secondary, AuthError::RefreshRejected { .. }), "{secondary:?}");
            }
            other => panic!("expected a combined error, got {other:?}"),
        }
        let message = err.to_string();
        assert!(message.contains("refresh token expired or was revoked"), "{message}");
        assert!(!message.contains("M.C_expired_refresh_value"), "{message}");
    }

    #[test]
    fn rate_limit_maps_to_a_backoff_error() {
        let mock = MockTransport::new(vec![reply(429, "slow down")]);
        let err = refresh_to_msa("M.C_old", MINECRAFT_OAUTH_CLIENT_ID, MINECRAFT_OAUTH_SCOPE, None, &mock)
            .unwrap_err();
        assert_eq!(err, AuthError::RateLimited { step: "Microsoft refresh token exchange" });
        assert!(err.to_string().contains("rate-limited (HTTP 429)"));
    }

    #[test]
    fn malformed_json_is_reported_without_echoing_the_body() {
        let mock = MockTransport::new(vec![reply(200, "<html>not json secret-material</html>")]);
        let err = refresh_to_msa("M.C_old", MINECRAFT_OAUTH_CLIENT_ID, MINECRAFT_OAUTH_SCOPE, None, &mock)
            .unwrap_err();
        assert!(matches!(err, AuthError::InvalidJson { step: "Microsoft refresh token exchange", .. }));
        assert!(!err.to_string().contains("secret-material"));
    }

    #[test]
    fn truncated_body_over_the_cap_is_rejected_before_parsing() {
        // A JSON body cut off at the cap: starts like a token reply, never completes.
        let truncated = format!("{{\"access_token\":\"{}", "a".repeat(MAX_RESPONSE_BYTES));
        assert!(truncated.len() > MAX_RESPONSE_BYTES);
        let err = call(
            "Microsoft refresh token exchange",
            Ok(Reply { status: 200, location: None, xerr: None, body: truncated }),
        )
        .unwrap_err();
        assert_eq!(
            err,
            AuthError::ResponseTooLarge {
                step: "Microsoft refresh token exchange",
                limit: MAX_RESPONSE_BYTES,
            }
        );
        assert!(err.to_string().contains("larger than"));

        // Exactly at the cap still reaches the parser (which rejects it as JSON).
        let at_cap = "a".repeat(MAX_RESPONSE_BYTES);
        let reply = call("s", Ok(Reply { status: 200, location: None, xerr: None, body: at_cap })).unwrap();
        assert!(parse_json("s", &reply.body).is_err());
    }

    #[test]
    fn http_statuses_map_to_the_right_errors() {
        assert_eq!(http_error("s", 401), AuthError::Rejected { step: "s" });
        assert_eq!(http_error("s", 403), AuthError::Rejected { step: "s" });
        assert_eq!(http_error("s", 429), AuthError::RateLimited { step: "s" });
        assert_eq!(http_error("s", 500), AuthError::ServerError { step: "s", status: 500 });
        assert_eq!(http_error("s", 503), AuthError::ServerError { step: "s", status: 503 });
        assert_eq!(http_error("s", 418), AuthError::Http { step: "s", status: 418 });
    }

    #[test]
    fn transport_timeouts_are_named_and_redacted() {
        let jwt = fake_jwt(4_102_444_800);
        let err = call(
            "Microsoft refresh token exchange",
            Err(format!("timed out after 25s at https://login.live.com/oauth20_token.srf?access_token={jwt}")),
        )
        .unwrap_err();
        assert!(matches!(err, AuthError::Transport { .. }));
        let debug = format!("{err:?}");
        assert!(debug.contains("timed out"), "{debug}");
        assert!(!debug.contains(&jwt), "{debug}");
        let display = err.to_string();
        assert!(display.contains("Microsoft refresh token exchange"));
        assert!(!display.contains(&jwt), "{display}");
    }

    #[test]
    fn auth_error_debug_redacts_embedded_tokens() {
        let jwt = fake_jwt(4_102_444_800);
        for err in [
            AuthError::Transport {
                step: "SISU redirect",
                detail: format!("request failed for https://sisu.xboxlive.com/?accessToken={jwt}"),
            },
            AuthError::Transport {
                step: "SISU redirect",
                detail: format!("unexpected token {jwt}"),
            },
            AuthError::InvalidJson {
                step: "Minecraft profile lookup",
                detail: format!("bad value near {jwt}"),
            },
        ] {
            let debug = format!("{err:?}");
            let display = err.to_string();
            assert!(!debug.contains(&jwt), "{debug}");
            assert!(!display.contains(&jwt), "{display}");
        }
    }

    #[test]
    fn profile_debug_never_prints_tokens() {
        let profile = MinecraftProfile {
            name: "Alpha".to_string(),
            uuid: "a125a7904a344c52be4ef104e3ea6d6e".to_string(),
            access_token: "secret-access".to_string(),
            refresh_token: "secret-refresh".to_string(),
        };
        let debug = format!("{profile:?}");
        assert!(!debug.contains("secret-access"), "{debug}");
        assert!(!debug.contains("secret-refresh"), "{debug}");
        assert!(debug.contains("Alpha"));
        assert!(debug.contains("redacted"));
    }

    #[test]
    fn json_depth_is_capped() {
        let mut value = String::from("1");
        for _ in 0..(MAX_JSON_DEPTH + 1) {
            value = format!("[{value}]");
        }
        assert!(matches!(parse_json("s", &value), Err(AuthError::InvalidJson { .. })));
        assert!(parse_json("s", "{\"a\": [1, 2, {\"b\": true}]}").is_ok());
        assert!(matches!(parse_json("s", " \u{feff} "), Err(AuthError::InvalidJson { .. })));
        assert!(matches!(parse_json("s", "\u{feff}{\"a\":1}"), Ok(_)));
    }

    #[test]
    fn expired_access_token_is_detected_with_skew() {
        let now = 2_000_000_000;
        assert!(access_token_expired(&fake_jwt(now - CLOCK_SKEW_SECS - 1), now));
        assert!(access_token_expired(&fake_jwt(now - CLOCK_SKEW_SECS), now));
        assert!(!access_token_expired(&fake_jwt(now - CLOCK_SKEW_SECS + 1), now));
        assert!(!access_token_expired(&fake_jwt(now + 60), now));
        // Opaque tokens have no readable expiry; only the server can reject them.
        assert!(!access_token_expired("opaque-token", now));
    }

    #[test]
    fn redirect_resolution_is_https_only() {
        assert_eq!(
            resolve_redirect("https://sisu.xboxlive.com/connect/XboxLive/", "/next?x=1").unwrap(),
            "https://sisu.xboxlive.com/next?x=1"
        );
        assert_eq!(
            resolve_redirect("https://sisu.xboxlive.com/a/b", "c").unwrap(),
            "https://sisu.xboxlive.com/a/c"
        );
        assert_eq!(
            resolve_redirect("https://x/", "//login.live.com/y").unwrap(),
            "https://login.live.com/y"
        );
        assert_eq!(
            resolve_redirect("https://x/", "https://login.live.com/z").unwrap(),
            "https://login.live.com/z"
        );
        for bad in ["http://login.live.com/", "javascript:alert(1)", "ftp://x/"] {
            assert!(
                matches!(resolve_redirect("https://x/", bad), Err(AuthError::InvalidRedirect { .. })),
                "{bad}"
            );
        }
        assert!(resolve_redirect("https://x/", "   ").is_err());
        let long = format!("https://x/{}", "a".repeat(MAX_REDIRECT_BYTES));
        assert!(resolve_redirect("https://x/", &long).is_err());
        assert!(resolve_redirect("http://x/", "/next").is_err());
    }

    #[test]
    fn sisu_redirect_follows_only_https_locations() {
        let mock = MockTransport::new(vec![redirect(302, "https://login.live.com/next")]);
        assert_eq!(
            follow_sisu_redirect(SISU_AUTH_URL, None, &mock).unwrap(),
            "https://login.live.com/next"
        );
        let mock = MockTransport::new(vec![redirect(302, "http://evil.example/steal")]);
        assert!(matches!(
            follow_sisu_redirect(SISU_AUTH_URL, None, &mock),
            Err(AuthError::InvalidRedirect { .. })
        ));
    }

    #[test]
    fn oversized_sisu_param_is_rejected() {
        let huge = "a".repeat(MAX_SISU_TOKEN_BYTES + 1);
        assert!(matches!(parse_sisu_access_token(&huge), Err(AuthError::BadSisuToken(_))));
    }
}
