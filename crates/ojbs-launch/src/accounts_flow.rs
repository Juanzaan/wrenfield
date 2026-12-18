//! Account resolution and Lunar token refresh shared by the CLI (`main.rs`) and the GUI worker.
//!
//! The CLI resolves `--account` specs (`lunar`, `lunar:<query>`, `offline:<name>`); the GUI
//! resolves `GuiConfig.account` (`mode`, `query`, `offlineName`). Both routes share the same
//! Lunar store lookup, refresh evaluation and write-back logic so a token refreshed by either
//! front end lands in the same `accounts.json` entry with the same warnings.
//!
//! No network I/O happens unless a stored token is inside [`REFRESH_MARGIN_SECS`] of expiry;
//! the refresh call itself is injected by the caller so tests can drive every branch offline.

use std::fmt;
use std::io::Read;
use std::path::Path;
use std::time::Duration;

use ojbs_accounts::auth::MinecraftProfile;
use ojbs_accounts::lunar::{LunarAccount, LunarStore};
use ojbs_accounts::redact::{redact, redacted_secret};
use serde_json::Value;

use crate::launch::Account;
use crate::refresh::{self, RefreshAction, REFRESH_MARGIN_SECS};

/// Why a Lunar account could not be produced. Each variant's `Display` matches the CLI's
/// historical error text so the command line output stays identical.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LunarAccountError {
    /// `accounts.json` is missing, unreadable or not parseable.
    Store(String),
    /// The file loaded but has no usable active account.
    Empty(String),
    /// A named query did not match exactly one account.
    Query(String),
    /// The stored token expired and refreshing it failed.
    Expired(String),
}

impl fmt::Display for LunarAccountError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LunarAccountError::Store(m)
            | LunarAccountError::Empty(m)
            | LunarAccountError::Query(m)
            | LunarAccountError::Expired(m) => f.write_str(m),
        }
    }
}

impl std::error::Error for LunarAccountError {}

/// Where a resolved account came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccountSource {
    /// Active or named entry from Lunar's `accounts.json`.
    Lunar,
    /// Explicitly requested offline identity.
    Offline,
    /// Lunar mode fell back to an offline identity because the store was missing or empty.
    FallbackOffline,
}

impl AccountSource {
    pub fn label(self) -> &'static str {
        match self {
            AccountSource::Lunar => "lunar",
            AccountSource::Offline => "offline",
            AccountSource::FallbackOffline => "lunar unavailable, offline fallback",
        }
    }
}

/// Result of resolving the GUI account settings.
#[derive(Debug, Clone)]
pub struct AccountResolution {
    pub account: Account,
    pub source: AccountSource,
    /// Safe label for logs and the account chip: `lunar:<name>` or `offline:<name>`.
    pub display: String,
    /// User-visible warning (offline fallback); never contains token material.
    pub warning: Option<String>,
}

/// Validate an offline player name (trimmed, 1–16 bytes, same rule as the CLI).
pub fn validate_offline_name(raw: &str) -> Result<String, String> {
    let name = raw.trim();
    if name.is_empty() || name.len() > 16 {
        return Err("offline username must be 1-16 characters".to_string());
    }
    Ok(name.to_string())
}

/// Resolve a Lunar account from `path` using the live clock and the real Microsoft refresh flow.
pub fn lunar_account_at(
    path: &Path,
    query: Option<&str>,
    refresh_tokens: bool,
    log: &mut dyn FnMut(&str),
) -> Result<Account, LunarAccountError> {
    let now = ojbs_accounts::jwt::now_unix();
    lunar_account_at_with(
        path,
        query,
        refresh_tokens,
        now,
        &mut |refresh_token| {
            ojbs_accounts::auth::profile_from_refresh_token(refresh_token)
                .map_err(|e| e.to_string())
        },
        log,
    )
}

/// Same as [`lunar_account_at`] with an injected clock and refresh closure.
///
/// `log` receives warning/status lines without a `[ojbs-launch]` prefix; the CLI prefixes them
/// when echoing to stderr, the GUI worker timestamps them into the log view.
pub fn lunar_account_at_with(
    path: &Path,
    query: Option<&str>,
    refresh_tokens: bool,
    now: u64,
    refresh_fn: &mut dyn FnMut(&str) -> Result<MinecraftProfile, String>,
    log: &mut dyn FnMut(&str),
) -> Result<Account, LunarAccountError> {
    let mut store =
        LunarStore::load(path).map_err(|e| LunarAccountError::Store(format!("Lunar accounts: {e}")))?;
    let account = match query {
        Some(q) if !q.trim().is_empty() => store
            .resolve(q)
            .map_err(|e| LunarAccountError::Query(e.to_string()))?,
        _ => {
            let active = store
                .active_local_id()
                .ok_or_else(|| LunarAccountError::Empty("Lunar accounts.json has no active account".to_string()))?;
            store
                .accounts()
                .into_iter()
                .find(|a| a.local_id.eq_ignore_ascii_case(&active))
                .ok_or_else(|| LunarAccountError::Empty(format!("active Lunar account {active} not found")))?
        }
    };
    if !refresh_tokens {
        return Ok(Account::from_lunar(&account));
    }
    let action = refresh::evaluate(&account, now, REFRESH_MARGIN_SECS, &mut |rt| refresh_fn(rt));
    match action {
        RefreshAction::Unchanged => Ok(Account::from_lunar(&account)),
        RefreshAction::Refreshed(profile) => {
            match refresh::apply_profile(&mut store, &account, &profile) {
                Ok(updated) => {
                    if let Err(e) = store.save() {
                        log(&format!("warning: refreshed token not saved to accounts.json: {e}"));
                    }
                    log(&format!("refreshed access token for {}", updated.display_name()));
                    Ok(Account::from_lunar(&updated))
                }
                Err(e) => {
                    log(&format!(
                        "warning: refreshed token not written to accounts.json ({e}); using it for this launch"
                    ));
                    Ok(Account::from_profile(&profile))
                }
            }
        }
        RefreshAction::FailedStillValid(msg) => {
            log(&format!(
                "warning: token refresh failed ({msg}); using the current token until it expires"
            ));
            Ok(Account::from_lunar(&account))
        }
        RefreshAction::FailedExpired(msg) => Err(LunarAccountError::Expired(format!(
            "Lunar account token expired and refresh failed: {msg}"
        ))),
    }
}

/// Resolve the GUI account settings (`mode`, `query`, `offlineName`) at `accounts_path`.
///
/// - `offline`: validated offline identity.
/// - `lunar` (or anything unrecognised, treated as the default lunar mode): active or named
///   Lunar account with refresh. When the store is missing or has no usable account, falls back
///   to an offline identity (configured `offline_name` when valid, else `Player`) and returns
///   the warning for the status strip.
/// - Named query failures and expired-and-unrefreshable tokens are hard errors.
pub fn resolve_gui_account(
    mode: &str,
    query: &str,
    offline_name: &str,
    accounts_path: &Path,
    refresh_tokens: bool,
    log: &mut dyn FnMut(&str),
) -> Result<AccountResolution, String> {
    let now = ojbs_accounts::jwt::now_unix();
    resolve_gui_account_with(
        mode,
        query,
        offline_name,
        accounts_path,
        refresh_tokens,
        now,
        &mut |refresh_token| {
            ojbs_accounts::auth::profile_from_refresh_token(refresh_token)
                .map_err(|e| e.to_string())
        },
        log,
    )
}

/// Same as [`resolve_gui_account`] with an injected clock and refresh closure.
#[allow(clippy::too_many_arguments)]
pub fn resolve_gui_account_with(
    mode: &str,
    query: &str,
    offline_name: &str,
    accounts_path: &Path,
    refresh_tokens: bool,
    now: u64,
    refresh_fn: &mut dyn FnMut(&str) -> Result<MinecraftProfile, String>,
    log: &mut dyn FnMut(&str),
) -> Result<AccountResolution, String> {
    let normalized = mode.trim().to_ascii_lowercase();
    if normalized == "offline" {
        let name = validate_offline_name(offline_name)?;
        return Ok(AccountResolution {
            account: Account::offline(&name),
            source: AccountSource::Offline,
            display: format!("offline:{name}"),
            warning: None,
        });
    }
    let query_opt = {
        let q = query.trim();
        if q.is_empty() {
            None
        } else {
            Some(q)
        }
    };
    match lunar_account_at_with(
        accounts_path,
        query_opt,
        refresh_tokens,
        now,
        refresh_fn,
        log,
    ) {
        Ok(account) => {
            let display = format!("lunar:{}", account.username);
            Ok(AccountResolution {
                account,
                source: AccountSource::Lunar,
                display,
                warning: None,
            })
        }
        Err(LunarAccountError::Store(msg)) | Err(LunarAccountError::Empty(msg)) => {
            let name = validate_offline_name(offline_name).unwrap_or_else(|_| "Player".to_string());
            let warning = format!(
                "Lunar account unavailable ({msg}); falling back to offline player {name}"
            );
            log(&format!("warning: {warning}"));
            Ok(AccountResolution {
                account: Account::offline(&name),
                source: AccountSource::FallbackOffline,
                display: format!("offline:{name}"),
                warning: Some(warning),
            })
        }
        Err(other) => Err(other.to_string()),
    }
}

// ---------------------------------------------------------------------------
// Microsoft device-code sign-in
// ---------------------------------------------------------------------------

/// OAuth client used by the official launcher's device-code flow (same as Lunar).
pub const MS_DEVICE_CLIENT_ID: &str = "00000000402b5328";
/// Scope the official launcher requests for the device-code flow.
pub const MS_DEVICE_SCOPE: &str = "service::user.auth.xboxlive.com::MBI_SSL";
pub const MS_DEVICE_CONNECT_URL: &str = "https://login.live.com/oauth20_connect.srf";
pub const MS_DEVICE_TOKEN_URL: &str = "https://login.live.com/oauth20_token.srf";
pub const MS_DEVICE_GRANT: &str = "urn:ietf:params:oauth:grant-type:device_code";
/// Poll interval when the server does not send one.
pub const DEVICE_INTERVAL_SECS: u64 = 5;
/// Added to the interval when the server answers `slow_down`.
pub const DEVICE_SLOW_DOWN_SECS: u64 = 5;
pub const MAX_DEVICE_INTERVAL_SECS: u64 = 60;
/// Responses larger than this are refused instead of parsed.
pub const MAX_FLOW_REPLY_BYTES: usize = 64 * 1024;
/// Consecutive transport failures tolerated before the flow gives up.
pub const MAX_NETWORK_RETRIES: u32 = 3;

/// One form POST in the sign-in flow, described independently of the HTTP client so
/// tests can answer it without a network.
#[derive(Clone, PartialEq, Eq)]
pub struct FlowRequest {
    pub url: String,
    pub form: Vec<(String, String)>,
}

impl FlowRequest {
    pub fn post(url: &str) -> Self {
        Self { url: url.to_string(), form: Vec::new() }
    }

    pub fn field(mut self, name: &str, value: impl Into<String>) -> Self {
        self.form.push((name.to_string(), value.into()));
        self
    }

    pub fn field_value(&self, name: &str) -> Option<&str> {
        self.form
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.as_str())
    }

    /// `application/x-www-form-urlencoded` body.
    pub fn body(&self) -> String {
        self.form
            .iter()
            .map(|(key, value)| format!("{}={}", form_encode(key), form_encode(value)))
            .collect::<Vec<_>>()
            .join("&")
    }
}

/// Field values can carry device codes and tokens; never print them.
impl fmt::Debug for FlowRequest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let fields: Vec<&str> = self.form.iter().map(|(key, _)| key.as_str()).collect();
        f.debug_struct("FlowRequest")
            .field("url", &self.url)
            .field("fields", &fields)
            .finish()
    }
}

/// One HTTP response for the sign-in flow.
#[derive(Clone, PartialEq, Eq)]
pub struct FlowReply {
    pub status: u16,
    pub body: String,
}

impl FlowReply {
    pub fn new(status: u16, body: impl Into<String>) -> Self {
        Self { status, body: body.into() }
    }

    fn json(&self, step: &'static str) -> Result<Value, SignInError> {
        let body = self.body.trim_start_matches('\u{feff}').trim();
        if body.is_empty() {
            return Err(SignInError::BadResponse {
                step,
                detail: "empty response body".to_string(),
            });
        }
        serde_json::from_str(body).map_err(|e| SignInError::BadResponse {
            step,
            detail: e.to_string(),
        })
    }
}

/// Bodies can carry tokens; never print them raw.
impl fmt::Debug for FlowReply {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FlowReply")
            .field("status", &self.status)
            .field("body", &redacted_secret(self.body.len()))
            .finish()
    }
}

/// Injected HTTP transport: one form POST in, one reply out.
pub type FlowTransport<'a> = &'a mut dyn FnMut(&FlowRequest) -> Result<FlowReply, String>;
/// Injected Microsoft refresh-token -> Minecraft profile exchange.
pub type RefreshFn<'a> = &'a mut dyn FnMut(&str) -> Result<MinecraftProfile, String>;

/// Production transport: one `ureq` POST with the auth flow's timeouts, no redirects
/// and a bounded read.
pub fn ureq_post(request: &FlowRequest) -> Result<FlowReply, String> {
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(10))
        .timeout_read(Duration::from_secs(25))
        .timeout_write(Duration::from_secs(25))
        .redirects(0)
        .build();
    let result = agent
        .post(&request.url)
        .set("Content-Type", "application/x-www-form-urlencoded")
        .set("Accept", "application/json")
        .send_string(&request.body());
    let (status, response) = match result {
        Ok(response) => (response.status(), response),
        Err(ureq::Error::Status(status, response)) => (status, response),
        Err(ureq::Error::Transport(error)) => return Err(error.to_string()),
    };
    let mut body = Vec::new();
    response
        .into_reader()
        .take((MAX_FLOW_REPLY_BYTES + 1) as u64)
        .read_to_end(&mut body)
        .map_err(|error| error.to_string())?;
    if body.len() > MAX_FLOW_REPLY_BYTES {
        return Err(format!("response is larger than {MAX_FLOW_REPLY_BYTES} bytes"));
    }
    Ok(FlowReply {
        status,
        // Servers occasionally send non-UTF-8 error pages; JSON parsing decides.
        body: String::from_utf8_lossy(&body).into_owned(),
    })
}

fn form_encode(value: &str) -> String {
    use std::fmt::Write as _;
    let mut out = String::with_capacity(value.len());
    for &byte in value.as_bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(byte as char)
            }
            b' ' => out.push('+'),
            _ => {
                let _ = write!(out, "%{byte:02X}");
            }
        }
    }
    out
}

/// Why a Microsoft sign-in did not produce an account.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SignInError {
    /// The user cancelled while the code was pending.
    Cancelled,
    /// The device code or the poll window expired.
    Expired,
    /// Microsoft reported the sign-in was declined.
    Denied,
    /// Transport failure (DNS, TLS, timeout) after retries.
    Network(String),
    /// An auth endpoint answered with an unexpected status.
    Http { step: &'static str, status: u16 },
    /// A response was missing fields or was not JSON.
    BadResponse { step: &'static str, detail: String },
    /// The Microsoft token could not be exchanged for a Minecraft profile.
    Refresh(String),
    /// The resolved account could not be written to the account store.
    Store(String),
}

impl fmt::Display for SignInError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SignInError::Cancelled => f.write_str("sign-in cancelled"),
            SignInError::Expired => f.write_str("the sign-in code expired; start again"),
            SignInError::Denied => f.write_str("sign-in was denied for this account"),
            SignInError::Network(detail) => write!(f, "network error: {}", redact(detail)),
            SignInError::Http { step, status } => {
                write!(f, "{step}: unexpected HTTP {status}")
            }
            SignInError::BadResponse { step, detail } => {
                write!(f, "{step}: unexpected response: {}", redact(detail))
            }
            SignInError::Refresh(detail) => {
                write!(f, "Minecraft sign-in failed: {}", redact(detail))
            }
            SignInError::Store(detail) => {
                write!(f, "saving the account: {}", redact(detail))
            }
        }
    }
}

impl std::error::Error for SignInError {}

/// A pending device-code login: the code to show, the poll interval and the
/// wall-clock expiry. `device_code` is a secret and never formats.
#[derive(Clone)]
pub struct DeviceCodeSession {
    device_code: String,
    pub user_code: String,
    pub verification_uri: String,
    pub interval_secs: u64,
    pub expires_at: u64,
}

impl fmt::Debug for DeviceCodeSession {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DeviceCodeSession")
            .field("device_code", &redacted_secret(self.device_code.len()))
            .field("user_code", &self.user_code)
            .field("verification_uri", &self.verification_uri)
            .field("interval_secs", &self.interval_secs)
            .field("expires_at", &self.expires_at)
            .finish()
    }
}

/// What one poll of the token endpoint produced.
#[derive(Clone, PartialEq, Eq)]
pub enum PollState {
    /// Microsoft is still waiting for the user to finish signing in.
    Pending,
    /// Polling too fast; the interval was raised by [`DEVICE_SLOW_DOWN_SECS`].
    SlowDown,
    /// The user finished; the Microsoft refresh token is ready for exchange.
    Authorized { refresh_token: String },
    Expired,
    Denied,
    /// The endpoint answered something the flow cannot use.
    Failed(String),
}

/// The refresh token is a credential; never print it.
impl fmt::Debug for PollState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PollState::Pending => f.write_str("Pending"),
            PollState::SlowDown => f.write_str("SlowDown"),
            PollState::Authorized { refresh_token } => f
                .debug_struct("Authorized")
                .field("refresh_token", &redacted_secret(refresh_token.len()))
                .finish(),
            PollState::Expired => f.write_str("Expired"),
            PollState::Denied => f.write_str("Denied"),
            PollState::Failed(detail) => f.debug_tuple("Failed").field(detail).finish(),
        }
    }
}

impl DeviceCodeSession {
    /// Builds a session from the device-code endpoint reply at `now`.
    pub fn from_reply(reply: FlowReply, now: u64) -> Result<Self, SignInError> {
        const STEP: &str = "device code request";
        if reply.status != 200 {
            let detail = reply.json(STEP).ok().and_then(|value| {
                let error = string_field(&value, "error");
                let description = string_field(&value, "error_description");
                match (error, description) {
                    (Some(error), Some(description)) => Some(format!("{error}: {description}")),
                    (Some(error), None) => Some(error.to_string()),
                    _ => None,
                }
            });
            return Err(match detail {
                Some(detail) => SignInError::BadResponse { step: STEP, detail },
                None => SignInError::Http { step: STEP, status: reply.status },
            });
        }
        let value = reply.json(STEP)?;
        let user_code = string_field(&value, "user_code")
            .ok_or_else(|| malformed(STEP, "missing user_code"))?;
        let device_code = string_field(&value, "device_code")
            .ok_or_else(|| malformed(STEP, "missing device_code"))?;
        let verification_uri = string_field(&value, "verification_uri")
            .or_else(|| string_field(&value, "verification_url"))
            .ok_or_else(|| malformed(STEP, "missing verification_uri"))?;
        if !verification_uri.starts_with("https://") {
            return Err(malformed(STEP, "verification URL is not https"));
        }
        if user_code.len() > 64 || device_code.len() > 4096 || verification_uri.len() > 2048 {
            return Err(malformed(STEP, "a field is unreasonably large"));
        }
        let expires_in = match value.get("expires_in").and_then(Value::as_u64) {
            None | Some(0) => 900,
            Some(seconds) => seconds.min(24 * 3600),
        };
        let interval_secs = match value.get("interval").and_then(Value::as_u64) {
            None | Some(0) => DEVICE_INTERVAL_SECS,
            Some(interval) => interval.min(MAX_DEVICE_INTERVAL_SECS),
        };
        Ok(Self {
            device_code: device_code.to_string(),
            user_code: user_code.to_string(),
            verification_uri: verification_uri.to_string(),
            interval_secs,
            expires_at: now.saturating_add(expires_in),
        })
    }

    /// The token-endpoint poll for this session.
    pub fn poll_request(&self) -> FlowRequest {
        FlowRequest::post(MS_DEVICE_TOKEN_URL)
            .field("client_id", MS_DEVICE_CLIENT_ID)
            .field("grant_type", MS_DEVICE_GRANT)
            .field("device_code", self.device_code.clone())
    }

    /// Applies one token-endpoint reply. Never performs I/O itself.
    pub fn poll(&mut self, reply: FlowReply) -> PollState {
        const STEP: &str = "device code poll";
        let value = match reply.json(STEP) {
            Ok(value) => value,
            Err(SignInError::BadResponse { detail, .. }) => return PollState::Failed(detail),
            Err(error) => return PollState::Failed(error.to_string()),
        };
        if let Some(error) = value
            .get("error")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|error| !error.is_empty())
        {
            return match error {
                "authorization_pending" => PollState::Pending,
                "slow_down" => {
                    self.interval_secs =
                        (self.interval_secs + DEVICE_SLOW_DOWN_SECS).min(MAX_DEVICE_INTERVAL_SECS);
                    PollState::SlowDown
                }
                "expired_token" => PollState::Expired,
                "authorization_declined" | "access_denied" => PollState::Denied,
                "bad_verification_code" => {
                    PollState::Failed("the sign-in code was not accepted".to_string())
                }
                other => {
                    let description = value
                        .get("error_description")
                        .and_then(Value::as_str)
                        .map(str::trim)
                        .filter(|description| !description.is_empty());
                    PollState::Failed(match description {
                        Some(description) => format!("{other}: {description}"),
                        None => other.to_string(),
                    })
                }
            };
        }
        if reply.status != 200 {
            return PollState::Failed(format!("unexpected HTTP {}", reply.status));
        }
        match string_field(&value, "refresh_token") {
            Some(token) => PollState::Authorized { refresh_token: token.to_string() },
            None => PollState::Failed("response has no refresh token".to_string()),
        }
    }

    pub fn expires_in(&self, now: u64) -> u64 {
        self.expires_at.saturating_sub(now)
    }

    pub fn is_expired(&self, now: u64) -> bool {
        now >= self.expires_at
    }
}

fn string_field<'a>(value: &'a Value, key: &str) -> Option<&'a str> {
    value
        .get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|text| !text.is_empty())
}

fn malformed(step: &'static str, detail: &str) -> SignInError {
    SignInError::BadResponse { step, detail: detail.to_string() }
}

/// A Microsoft account resolved from a fresh sign-in and written to the store.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AddedAccount {
    pub local_id: String,
    pub display_name: String,
    /// False when the same Minecraft profile was already stored and was updated.
    pub created: bool,
    /// True when the entry is now the active account.
    pub activated: bool,
    /// Running Lunar PIDs at write time; non-empty means a restart is needed.
    pub running_pids: Vec<u32>,
}

/// Writes a resolved profile into Lunar's `accounts.json` (creating it when missing),
/// optionally making it the active account, and saves with the store's backup.
pub fn add_account_from_profile(
    accounts_path: &Path,
    lunar_dir: &Path,
    profile: &MinecraftProfile,
    activate: bool,
) -> Result<AddedAccount, String> {
    let mut store = if accounts_path.exists() {
        LunarStore::load(accounts_path).map_err(|e| format!("Lunar accounts: {e}"))?
    } else {
        LunarStore::from_value(accounts_path, serde_json::json!({ "accounts": {} }))
            .map_err(|e| format!("Lunar accounts: {e}"))?
    };
    let account = LunarAccount::from_profile(profile);
    let outcome = store.upsert(&account).map_err(|e| e.to_string())?;
    if activate {
        store
            .set_active_local_id(&outcome.local_id)
            .map_err(|e| e.to_string())?;
    }
    let activated = store.active_local_id().as_deref() == Some(outcome.local_id.as_str());
    store
        .save()
        .map_err(|e| format!("saving Lunar accounts.json: {e}"))?;
    let display_name = store
        .resolve(&outcome.local_id)
        .map(|saved| saved.display_name().to_string())
        .unwrap_or_else(|_| account.display_name().to_string());
    Ok(AddedAccount {
        local_id: outcome.local_id,
        display_name,
        created: outcome.created,
        activated,
        running_pids: ojbs_accounts::lunar::running_pids(lunar_dir),
    })
}

/// Unix time at which an account expiring at `expiry_unix` should be refreshed:
/// `margin_secs` before expiry. `None` when the expiry is unknown.
pub fn next_refresh_unix(expiry_unix: Option<u64>, margin_secs: u64) -> Option<u64> {
    expiry_unix.map(|expiry| expiry.saturating_sub(margin_secs))
}

/// One row update from the sign-in flow, consumed by the GUI worker.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SignInUpdate {
    /// Show (or re-show, after a `slow_down`) the code the user must enter.
    Code {
        user_code: String,
        verification_uri: String,
        expires_at: u64,
        interval_secs: u64,
    },
    /// Informational row: waiting, retrying, exchanging.
    Progress(String),
    /// Exactly one per run.
    Finished(Result<AddedAccount, SignInError>),
}

/// Everything [`run_sign_in`] touches outside itself, injected so tests stay offline,
/// instant and deterministic.
pub struct SignInIo<'a> {
    pub transport: FlowTransport<'a>,
    pub refresh: RefreshFn<'a>,
    pub now: &'a mut dyn FnMut() -> u64,
    pub sleep: &'a mut dyn FnMut(Duration),
    pub cancelled: &'a dyn Fn() -> bool,
}

/// Runs the interactive Microsoft sign-in to completion, emitting row updates.
///
/// The flow is: request a device code, poll the token endpoint at the server's
/// interval until it is authorized (or expired/denied/cancelled), exchange the
/// Microsoft refresh token for a Minecraft profile, then persist it through
/// [`add_account_from_profile`] and make it active.
pub fn run_sign_in(
    accounts_path: &Path,
    lunar_dir: &Path,
    io: SignInIo<'_>,
    emit: &mut dyn FnMut(SignInUpdate),
) {
    let result = drive_sign_in(accounts_path, lunar_dir, io, emit);
    emit(SignInUpdate::Finished(result));
}

fn drive_sign_in(
    accounts_path: &Path,
    lunar_dir: &Path,
    io: SignInIo<'_>,
    emit: &mut dyn FnMut(SignInUpdate),
) -> Result<AddedAccount, SignInError> {
    let request = FlowRequest::post(MS_DEVICE_CONNECT_URL)
        .field("client_id", MS_DEVICE_CLIENT_ID)
        .field("scope", MS_DEVICE_SCOPE)
        .field("response_type", "device_code");
    let reply = (io.transport)(&request).map_err(SignInError::Network)?;
    let mut session = DeviceCodeSession::from_reply(reply, (io.now)())?;
    let show_code = |emit: &mut dyn FnMut(SignInUpdate), session: &DeviceCodeSession| {
        emit(SignInUpdate::Code {
            user_code: session.user_code.clone(),
            verification_uri: session.verification_uri.clone(),
            expires_at: session.expires_at,
            interval_secs: session.interval_secs,
        });
    };
    show_code(emit, &session);

    let mut failures = 0u32;
    loop {
        if (io.cancelled)() {
            return Err(SignInError::Cancelled);
        }
        if session.is_expired((io.now)()) {
            return Err(SignInError::Expired);
        }
        (io.sleep)(Duration::from_secs(session.interval_secs));
        if (io.cancelled)() {
            return Err(SignInError::Cancelled);
        }
        if session.is_expired((io.now)()) {
            return Err(SignInError::Expired);
        }

        let reply = match (io.transport)(&session.poll_request()) {
            Ok(reply) => reply,
            Err(detail) => {
                failures += 1;
                if failures >= MAX_NETWORK_RETRIES {
                    return Err(SignInError::Network(detail));
                }
                emit(SignInUpdate::Progress(format!(
                    "network error ({}); retrying…",
                    redact(&detail)
                )));
                continue;
            }
        };
        if reply.status == 429 || reply.status >= 500 {
            failures += 1;
            if failures >= MAX_NETWORK_RETRIES {
                return Err(SignInError::Http { step: "device code poll", status: reply.status });
            }
            emit(SignInUpdate::Progress(format!(
                "sign-in service answered HTTP {}; retrying…",
                reply.status
            )));
            continue;
        }
        failures = 0;
        match session.poll(reply) {
            PollState::Pending => emit(SignInUpdate::Progress(
                "waiting for you to finish signing in…".to_string(),
            )),
            PollState::SlowDown => {
                emit(SignInUpdate::Progress(
                    "Microsoft asked to poll less often; interval raised.".to_string(),
                ));
                show_code(emit, &session);
            }
            PollState::Authorized { refresh_token } => {
                emit(SignInUpdate::Progress(
                    "Microsoft sign-in complete; resolving the Minecraft profile…".to_string(),
                ));
                let profile = (io.refresh)(&refresh_token).map_err(SignInError::Refresh)?;
                let added = add_account_from_profile(accounts_path, lunar_dir, &profile, true)
                    .map_err(SignInError::Store)?;
                emit(SignInUpdate::Progress(format!(
                    "saved {} to Lunar accounts.json",
                    added.display_name
                )));
                return Ok(added);
            }
            PollState::Expired => return Err(SignInError::Expired),
            PollState::Denied => return Err(SignInError::Denied),
            PollState::Failed(detail) => {
                return Err(SignInError::BadResponse { step: "device code poll", detail })
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::collections::VecDeque;
    use std::fs;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU32, Ordering};

    static NEXT: AtomicU32 = AtomicU32::new(0);

    struct TempDir(PathBuf);

    impl TempDir {
        fn new(tag: &str) -> Self {
            let n = NEXT.fetch_add(1, Ordering::Relaxed);
            let dir = std::env::temp_dir().join(format!(
                "ojbs-accounts-flow-{}-{}-{}",
                std::process::id(),
                tag,
                n
            ));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    const LOCAL_A: &str = "aaaa0000000000000000000000000001";
    const LOCAL_B: &str = "bbbb0000000000000000000000000002";
    const UUID_A: &str = "a125a7904a344c52be4ef104e3ea6d6e";
    const UUID_B: &str = "b125a7904a344c52be4ef104e3ea6d6f";

    fn accounts_doc(active: Option<&str>, alpha_expiry: &str, beta_expiry: &str) -> serde_json::Value {
        let mut root = serde_json::json!({
            "accounts": {
                LOCAL_A: {
                    "accessToken": "opaque-alpha-token",
                    "accessTokenExpiresAt": alpha_expiry,
                    "localId": LOCAL_A,
                    "refreshToken": "rt-alpha",
                    "minecraftProfile": { "id": UUID_A, "name": "Alpha" },
                    "type": "Xbox",
                    "username": "Alpha"
                },
                LOCAL_B: {
                    "accessToken": "opaque-beta-token",
                    "accessTokenExpiresAt": beta_expiry,
                    "localId": LOCAL_B,
                    "refreshToken": "rt-beta",
                    "minecraftProfile": { "id": UUID_B, "name": "Beta" },
                    "type": "Xbox",
                    "username": "Beta"
                }
            }
        });
        if let Some(id) = active {
            root["activeAccountLocalId"] = serde_json::Value::String(id.to_string());
        }
        root
    }

    fn write_store(dir: &TempDir, doc: &serde_json::Value) -> PathBuf {
        let path = dir.0.join("accounts.json");
        fs::write(&path, serde_json::to_vec_pretty(doc).unwrap()).unwrap();
        path
    }

    fn no_refresh(_: &str) -> Result<MinecraftProfile, String> {
        panic!("refresh must not be called for a comfortably valid token");
    }

    const FAR_FUTURE: &str = "2099-01-01T00:00:00.000Z";
    const LONG_EXPIRED: &str = "2000-01-01T00:00:00.000Z";
    const NOW: u64 = 1_800_000_000; // 2027-01-15 UTC

    #[test]
    fn offline_mode_validates_name_and_never_touches_lunar() {
        let dir = TempDir::new("offline");
        let absent = dir.0.join("no-such-lunar").join("accounts.json");
        let mut log = |_: &str| {};
        let res = resolve_gui_account_with(
            "offline",
            "",
            "  Steve  ",
            &absent,
            true,
            NOW,
            &mut no_refresh,
            &mut log,
        )
        .unwrap();
        assert_eq!(res.account, Account::offline("Steve"));
        assert_eq!(res.source, AccountSource::Offline);
        assert_eq!(res.display, "offline:Steve");
        assert!(res.warning.is_none());
        assert!(!dir.0.join("no-such-lunar").exists());

        for bad in ["", "   ", "seventeen_chars_x"] {
            let err = resolve_gui_account_with(
                "offline",
                "",
                bad,
                &absent,
                true,
                NOW,
                &mut no_refresh,
                &mut log,
            )
            .unwrap_err();
            assert!(err.contains("1-16 characters"), "{err}");
        }
    }

    #[test]
    fn lunar_active_unexpired_uses_stored_token_without_refresh_or_writes() {
        let dir = TempDir::new("active");
        let path = write_store(&dir, &accounts_doc(Some(LOCAL_A), FAR_FUTURE, FAR_FUTURE));
        let before = fs::read(&path).unwrap();
        let mut log = |_: &str| {};
        let res = resolve_gui_account_with(
            "lunar",
            "",
            "Player",
            &path,
            true,
            NOW,
            &mut no_refresh,
            &mut log,
        )
        .unwrap();
        assert_eq!(res.source, AccountSource::Lunar);
        assert_eq!(res.display, "lunar:Alpha");
        assert_eq!(res.account.username, "Alpha");
        assert_eq!(res.account.access_token, "opaque-alpha-token");
        assert_eq!(res.account.uuid, UUID_A);
        assert!(res.warning.is_none());
        assert_eq!(fs::read(&path).unwrap(), before, "valid token leaves store untouched");
    }

    #[test]
    fn lunar_named_query_resolves_non_active_account() {
        let dir = TempDir::new("named");
        let path = write_store(&dir, &accounts_doc(Some(LOCAL_A), FAR_FUTURE, FAR_FUTURE));
        let mut log = |_: &str| {};
        let res = resolve_gui_account_with(
            "lunar",
            "Beta",
            "Player",
            &path,
            true,
            NOW,
            &mut no_refresh,
            &mut log,
        )
        .unwrap();
        assert_eq!(res.account.username, "Beta");
        assert_eq!(res.account.access_token, "opaque-beta-token");
        assert_eq!(res.display, "lunar:Beta");
    }

    #[test]
    fn missing_or_empty_store_falls_back_to_offline_with_warning() {
        let dir = TempDir::new("fallback");
        let missing = dir.0.join("lunar").join("accounts.json");
        let mut log_lines = Vec::new();
        let res = {
            let mut log = |line: &str| log_lines.push(line.to_string());
            resolve_gui_account_with(
                "lunar",
                "",
                "Player",
                &missing,
                true,
                NOW,
                &mut no_refresh,
                &mut log,
            )
            .unwrap()
        };
        assert_eq!(res.source, AccountSource::FallbackOffline);
        assert_eq!(res.account, Account::offline("Player"));
        assert_eq!(res.display, "offline:Player");
        let warning = res.warning.unwrap();
        assert!(warning.contains("falling back to offline player Player"), "{warning}");
        assert!(log_lines.iter().any(|l| l.starts_with("warning: Lunar account unavailable")));
        assert!(!missing.exists(), "fallback must not create Lunar files");

        // Empty store (no active account) also falls back, preferring a valid custom name.
        let empty_doc = serde_json::json!({ "accounts": {} });
        let empty_path = write_store(&dir, &empty_doc);
        let res = resolve_gui_account_with(
            "lunar",
            "",
            "Alex",
            &empty_path,
            true,
            NOW,
            &mut no_refresh,
            &mut |_| {},
        )
        .unwrap();
        assert_eq!(res.source, AccountSource::FallbackOffline);
        assert_eq!(res.account.username, "Alex");

        // Invalid offline_name in config falls back to Player.
        let res = resolve_gui_account_with(
            "lunar",
            "",
            "",
            &empty_path,
            true,
            NOW,
            &mut no_refresh,
            &mut |_| {},
        )
        .unwrap();
        assert_eq!(res.account.username, "Player");
    }

    #[test]
    fn named_query_missing_in_nonempty_store_is_an_error() {
        let dir = TempDir::new("queryerr");
        let path = write_store(&dir, &accounts_doc(Some(LOCAL_A), FAR_FUTURE, FAR_FUTURE));
        let mut log = |_: &str| {};
        let err = resolve_gui_account_with(
            "lunar",
            "Nobody",
            "Player",
            &path,
            true,
            NOW,
            &mut no_refresh,
            &mut log,
        )
        .unwrap_err();
        assert!(err.contains("no Lunar account matches"), "{err}");
    }

    #[test]
    fn expired_token_with_failed_refresh_is_an_error() {
        let dir = TempDir::new("expired");
        let path = write_store(&dir, &accounts_doc(Some(LOCAL_A), LONG_EXPIRED, FAR_FUTURE));
        let mut log = |_: &str| {};
        let err = resolve_gui_account_with(
            "lunar",
            "",
            "Player",
            &path,
            true,
            NOW,
            &mut |_| Err("rate limited".to_string()),
            &mut log,
        )
        .unwrap_err();
        assert!(err.contains("Lunar account token expired and refresh failed"), "{err}");
        assert!(err.contains("rate limited"), "{err}");
    }

    #[test]
    fn near_expiry_failed_refresh_warns_and_keeps_current_token() {
        let dir = TempDir::new("stillvalid");
        // 120 s inside the 300 s refresh margin of NOW.
        let soon = ojbs_accounts::jwt::format_iso8601(NOW + 120);
        let path = write_store(&dir, &accounts_doc(Some(LOCAL_A), &soon, FAR_FUTURE));
        let mut log_lines = Vec::new();
        let mut log = |line: &str| log_lines.push(line.to_string());
        let res = resolve_gui_account_with(
            "lunar",
            "",
            "Player",
            &path,
            true,
            NOW,
            &mut |_| Err("network down".to_string()),
            &mut log,
        )
        .unwrap();
        assert_eq!(res.source, AccountSource::Lunar);
        assert_eq!(res.account.access_token, "opaque-alpha-token");
        assert!(log_lines
            .iter()
            .any(|l| l.contains("warning: token refresh failed (network down)")));
    }

    #[test]
    fn refreshed_profile_updates_store_and_saves_with_backup() {
        let dir = TempDir::new("refresh");
        let soon = ojbs_accounts::jwt::format_iso8601(NOW + 60);
        let path = write_store(&dir, &accounts_doc(Some(LOCAL_A), &soon, FAR_FUTURE));
        let original = fs::read(&path).unwrap();
        let mut seen_refresh = String::new();
        let mut log_lines = Vec::new();
        let mut log = |line: &str| log_lines.push(line.to_string());
        let res = resolve_gui_account_with(
            "lunar",
            "",
            "Player",
            &path,
            true,
            NOW,
            &mut |rt| {
                seen_refresh = rt.to_string();
                Ok(MinecraftProfile {
                    name: "Alpha".to_string(),
                    uuid: UUID_A.to_string(),
                    access_token: "fresh-access-token".to_string(),
                    refresh_token: "fresh-refresh-token".to_string(),
                })
            },
            &mut log,
        )
        .unwrap();
        assert_eq!(seen_refresh, "rt-alpha");
        assert_eq!(res.account.access_token, "fresh-access-token");
        assert_eq!(res.account.username, "Alpha");
        assert!(log_lines.iter().any(|l| l.contains("refreshed access token for Alpha")));

        let saved: serde_json::Value =
            serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        assert_eq!(saved["accounts"][LOCAL_A]["accessToken"], "fresh-access-token");
        assert_eq!(saved["accounts"][LOCAL_A]["refreshToken"], "fresh-refresh-token");
        assert_eq!(saved["accounts"][LOCAL_B]["accessToken"], "opaque-beta-token");
        let backup = dir.0.join("accounts.json.ojbs.bak");
        assert_eq!(fs::read(&backup).unwrap(), original, "store save keeps a backup");
    }

    #[test]
    fn refresh_tokens_off_skips_refresh_even_when_expired() {
        let dir = TempDir::new("norefresh");
        let path = write_store(&dir, &accounts_doc(Some(LOCAL_A), LONG_EXPIRED, FAR_FUTURE));
        let mut log = |_: &str| {};
        let res = resolve_gui_account_with(
            "lunar",
            "",
            "Player",
            &path,
            false,
            NOW,
            &mut no_refresh,
            &mut log,
        )
        .unwrap();
        assert_eq!(res.account.access_token, "opaque-alpha-token");
    }

    // -- Microsoft device-code sign-in ---------------------------------------

    const UUID_C: &str = "c125a7904a344c52be4ef104e3ea6d70";
    /// JWT-shaped access token carrying `{"exp": 1800003600}`.
    const EXPIRING_ACCESS: &str = "e30.eyJleHAiOjE4MDAwMDM2MDB9.sig";

    fn profile(name: &str, uuid: &str, access: &str, refresh: &str) -> MinecraftProfile {
        MinecraftProfile {
            name: name.to_string(),
            uuid: uuid.to_string(),
            access_token: access.to_string(),
            refresh_token: refresh.to_string(),
        }
    }

    struct MockTransport {
        replies: VecDeque<Result<FlowReply, String>>,
        requests: Vec<FlowRequest>,
    }

    impl MockTransport {
        fn new(replies: Vec<Result<FlowReply, String>>) -> Self {
            Self { replies: replies.into(), requests: Vec::new() }
        }

        fn handle(&mut self, request: &FlowRequest) -> Result<FlowReply, String> {
            self.requests.push(request.clone());
            self.replies.pop_front().expect("mock transport ran out of replies")
        }
    }

    fn code_reply() -> FlowReply {
        FlowReply::new(
            200,
            r#"{"user_code":"ABCD-EFGH","device_code":"device-secret","verification_uri":"https://microsoft.com/link","expires_in":900,"interval":1}"#,
        )
    }

    fn pending_reply() -> FlowReply {
        FlowReply::new(400, r#"{"error":"authorization_pending"}"#)
    }

    fn authorized_reply() -> FlowReply {
        FlowReply::new(200, r#"{"access_token":"msa-access","refresh_token":"msa-refresh"}"#)
    }

    #[test]
    fn device_code_session_parses_bounds_and_redacts() {
        let session = DeviceCodeSession::from_reply(code_reply(), NOW).unwrap();
        assert_eq!(session.user_code, "ABCD-EFGH");
        assert_eq!(session.verification_uri, "https://microsoft.com/link");
        assert_eq!(session.interval_secs, 1);
        assert_eq!(session.expires_at, NOW + 900);
        assert_eq!(session.expires_in(NOW + 60), 840);
        assert!(!session.is_expired(NOW + 899));
        assert!(session.is_expired(NOW + 900));

        let dump = format!("{session:?}");
        assert!(!dump.contains("device-secret"), "{dump}");
        assert!(dump.contains("ABCD-EFGH"), "{dump}");
        let request = session.poll_request();
        assert_eq!(request.url, MS_DEVICE_TOKEN_URL);
        assert_eq!(request.field_value("device_code"), Some("device-secret"));
        assert!(!format!("{request:?}").contains("device-secret"));

        // A zero/missing interval falls back to the default; huge ones are capped.
        let zero = FlowReply::new(
            200,
            r#"{"user_code":"AB","device_code":"d","verification_uri":"https://x/link","interval":0}"#,
        );
        assert_eq!(
            DeviceCodeSession::from_reply(zero, NOW).unwrap().interval_secs,
            DEVICE_INTERVAL_SECS
        );
        let huge = FlowReply::new(
            200,
            r#"{"user_code":"AB","device_code":"d","verification_uri":"https://x/link","interval":9999}"#,
        );
        assert_eq!(
            DeviceCodeSession::from_reply(huge, NOW).unwrap().interval_secs,
            MAX_DEVICE_INTERVAL_SECS
        );

        // Non-https verification URLs and missing fields are refused.
        for bad in [
            FlowReply::new(200, r#"{"device_code":"d","verification_uri":"https://x"}"#),
            FlowReply::new(200, r#"{"user_code":"AB","verification_uri":"https://x"}"#),
            FlowReply::new(
                200,
                r#"{"user_code":"AB","device_code":"d","verification_uri":"http://x"}"#,
            ),
            FlowReply::new(200, "not json"),
            FlowReply::new(500, r#"{"error":"boom"}"#),
        ] {
            assert!(DeviceCodeSession::from_reply(bad, NOW).is_err());
        }

        // A non-200 answer keeps the server's error text for the drawer.
        match DeviceCodeSession::from_reply(
            FlowReply::new(
                400,
                r#"{"error":"invalid_client","error_description":"bad client id"}"#,
            ),
            NOW,
        ) {
            Err(SignInError::BadResponse { detail, .. }) => {
                assert!(detail.contains("invalid_client"), "{detail}");
                assert!(detail.contains("bad client id"), "{detail}");
            }
            other => panic!("expected BadResponse, got {other:?}"),
        }
    }

    #[test]
    fn poll_state_machine_covers_pending_slow_down_authorized_expired_denied() {
        let mut session = DeviceCodeSession::from_reply(code_reply(), NOW).unwrap();
        assert_eq!(session.poll(pending_reply()), PollState::Pending);
        assert_eq!(session.interval_secs, 1);

        assert_eq!(
            session.poll(FlowReply::new(400, r#"{"error":"slow_down"}"#)),
            PollState::SlowDown
        );
        assert_eq!(session.interval_secs, 1 + DEVICE_SLOW_DOWN_SECS);

        let authorized = session.poll(authorized_reply());
        match &authorized {
            PollState::Authorized { refresh_token } => assert_eq!(refresh_token, "msa-refresh"),
            other => panic!("expected Authorized, got {other:?}"),
        }
        assert!(!format!("{authorized:?}").contains("msa-refresh"));

        assert_eq!(
            session.poll(FlowReply::new(400, r#"{"error":"expired_token"}"#)),
            PollState::Expired
        );
        assert_eq!(
            session.poll(FlowReply::new(400, r#"{"error":"authorization_declined"}"#)),
            PollState::Denied
        );
        assert_eq!(
            session.poll(FlowReply::new(400, r#"{"error":"access_denied"}"#)),
            PollState::Denied
        );
        assert_eq!(
            session.poll(FlowReply::new(200, r#"{"access_token":"only"}"#)),
            PollState::Failed("response has no refresh token".to_string())
        );
        match session.poll(FlowReply::new(400, "not json")) {
            PollState::Failed(detail) => {
                assert!(!detail.is_empty(), "a parse failure keeps its message");
                assert!(!detail.contains("not json"), "the body is not echoed: {detail}");
            }
            other => panic!("expected Failed for a non-JSON body, got {other:?}"),
        }
    }

    #[test]
    fn poll_interval_is_capped_after_repeated_slow_down() {
        let mut session = DeviceCodeSession::from_reply(code_reply(), NOW).unwrap();
        for _ in 0..20 {
            let _ = session.poll(FlowReply::new(400, r#"{"error":"slow_down"}"#));
        }
        assert_eq!(session.interval_secs, MAX_DEVICE_INTERVAL_SECS);
    }

    #[test]
    fn run_sign_in_persists_account_and_activates_it() {
        let dir = TempDir::new("signin");
        let lunar = dir.0.join("lunar");
        let path = write_store(&dir, &accounts_doc(Some(LOCAL_A), FAR_FUTURE, FAR_FUTURE));
        let original = fs::read(&path).unwrap();

        let clock = Cell::new(NOW);
        let mut now = || clock.get();
        let mut sleep = |d: Duration| clock.set(clock.get() + d.as_secs());
        let mut mock = MockTransport::new(vec![
            Ok(code_reply()),
            Ok(pending_reply()),
            Ok(authorized_reply()),
        ]);
        let mut transport = |request: &FlowRequest| mock.handle(request);
        let mut seen_refresh = String::new();
        let mut refresh = |token: &str| {
            seen_refresh = token.to_string();
            Ok(profile("Gamma", UUID_C, EXPIRING_ACCESS, "rotated-refresh"))
        };
        let cancelled = || false;
        let mut updates = Vec::new();
        {
            let mut emit = |update: SignInUpdate| updates.push(update);
            run_sign_in(
                &path,
                &lunar,
                SignInIo {
                    transport: &mut transport,
                    refresh: &mut refresh,
                    now: &mut now,
                    sleep: &mut sleep,
                    cancelled: &cancelled,
                },
                &mut emit,
            );
        }

        assert_eq!(seen_refresh, "msa-refresh");
        match &updates[0] {
            SignInUpdate::Code { user_code, verification_uri, expires_at, .. } => {
                assert_eq!(user_code, "ABCD-EFGH");
                assert_eq!(verification_uri, "https://microsoft.com/link");
                assert_eq!(*expires_at, NOW + 900);
            }
            other => panic!("expected Code first, got {other:?}"),
        }
        let added = match updates.last().unwrap() {
            SignInUpdate::Finished(Ok(added)) => added.clone(),
            other => panic!("expected Finished(Ok), got {other:?}"),
        };
        assert!(added.created);
        assert!(added.activated);
        assert_eq!(added.display_name, "Gamma");

        let store = LunarStore::load(&path).unwrap();
        assert_eq!(store.active_local_id().as_deref(), Some(added.local_id.as_str()));
        let saved = store.resolve(&added.local_id).unwrap();
        assert_eq!(saved.refresh_token, "rotated-refresh");
        assert_eq!(saved.expiry_unix(), Some(1_800_003_600));
        assert_eq!(
            next_refresh_unix(saved.expiry_unix(), REFRESH_MARGIN_SECS),
            Some(1_800_003_300)
        );
        assert_eq!(fs::read(dir.0.join("accounts.json.ojbs.bak")).unwrap(), original);

        let dump = format!("{updates:?}");
        assert!(!dump.contains("msa-refresh"), "{dump}");
        assert!(!dump.contains("rotated-refresh"), "{dump}");

        assert_eq!(mock.requests.len(), 3);
        assert_eq!(mock.requests[0].url, MS_DEVICE_CONNECT_URL);
        assert_eq!(mock.requests[0].field_value("response_type"), Some("device_code"));
        assert_eq!(mock.requests[0].field_value("client_id"), Some(MS_DEVICE_CLIENT_ID));
        assert_eq!(mock.requests[1].url, MS_DEVICE_TOKEN_URL);
        assert_eq!(mock.requests[1].field_value("grant_type"), Some(MS_DEVICE_GRANT));
        assert_eq!(mock.requests[1].field_value("device_code"), Some("device-secret"));
    }

    #[test]
    fn run_sign_in_expired_reports_expired_without_refresh() {
        let dir = TempDir::new("signin-expired");
        let path = dir.0.join("accounts.json");
        let clock = Cell::new(NOW);
        let mut now = || clock.get();
        let mut sleep = |d: Duration| clock.set(clock.get() + d.as_secs());
        let mut mock = MockTransport::new(vec![
            Ok(code_reply()),
            Ok(FlowReply::new(400, r#"{"error":"expired_token"}"#)),
        ]);
        let mut transport = |request: &FlowRequest| mock.handle(request);
        let mut refresh = |_: &str| panic!("must not refresh an expired code");
        let cancelled = || false;
        let mut updates = Vec::new();
        {
            let mut emit = |update: SignInUpdate| updates.push(update);
            run_sign_in(
                &path,
                &dir.0,
                SignInIo {
                    transport: &mut transport,
                    refresh: &mut refresh,
                    now: &mut now,
                    sleep: &mut sleep,
                    cancelled: &cancelled,
                },
                &mut emit,
            );
        }
        assert!(matches!(
            updates.last(),
            Some(SignInUpdate::Finished(Err(SignInError::Expired)))
        ));
        assert!(!path.exists(), "an expired sign-in writes nothing");
    }

    #[test]
    fn run_sign_in_denied_reports_denied() {
        let dir = TempDir::new("signin-denied");
        let path = dir.0.join("accounts.json");
        let clock = Cell::new(NOW);
        let mut now = || clock.get();
        let mut sleep = |d: Duration| clock.set(clock.get() + d.as_secs());
        let mut mock = MockTransport::new(vec![
            Ok(code_reply()),
            Ok(FlowReply::new(400, r#"{"error":"authorization_declined"}"#)),
        ]);
        let mut transport = |request: &FlowRequest| mock.handle(request);
        let mut refresh = |_: &str| panic!("must not refresh a denied code");
        let cancelled = || false;
        let mut updates = Vec::new();
        {
            let mut emit = |update: SignInUpdate| updates.push(update);
            run_sign_in(
                &path,
                &dir.0,
                SignInIo {
                    transport: &mut transport,
                    refresh: &mut refresh,
                    now: &mut now,
                    sleep: &mut sleep,
                    cancelled: &cancelled,
                },
                &mut emit,
            );
        }
        assert!(matches!(
            updates.last(),
            Some(SignInUpdate::Finished(Err(SignInError::Denied)))
        ));
        assert!(!path.exists());
    }

    #[test]
    fn run_sign_in_network_errors_retry_then_fail() {
        let dir = TempDir::new("signin-net");
        let path = dir.0.join("accounts.json");
        let clock = Cell::new(NOW);
        let mut now = || clock.get();
        let mut sleep = |d: Duration| clock.set(clock.get() + d.as_secs());
        let mut mock = MockTransport::new(vec![
            Ok(code_reply()),
            Err("connection reset".to_string()),
            Err("connection reset".to_string()),
            Err("connection reset".to_string()),
        ]);
        let mut transport = |request: &FlowRequest| mock.handle(request);
        let mut refresh = |_: &str| panic!("must not refresh after network failure");
        let cancelled = || false;
        let mut updates = Vec::new();
        {
            let mut emit = |update: SignInUpdate| updates.push(update);
            run_sign_in(
                &path,
                &dir.0,
                SignInIo {
                    transport: &mut transport,
                    refresh: &mut refresh,
                    now: &mut now,
                    sleep: &mut sleep,
                    cancelled: &cancelled,
                },
                &mut emit,
            );
        }
        assert!(matches!(
            updates.last(),
            Some(SignInUpdate::Finished(Err(SignInError::Network(detail)))) if detail == "connection reset"
        ));
        assert!(updates
            .iter()
            .any(|u| matches!(u, SignInUpdate::Progress(line) if line.contains("retrying"))));
        assert!(!path.exists());
    }

    #[test]
    fn run_sign_in_cancel_after_code_stops_before_polling() {
        let dir = TempDir::new("signin-cancel");
        let path = dir.0.join("accounts.json");
        let cancelled_flag = Cell::new(false);
        let cancelled = || cancelled_flag.get();
        let clock = Cell::new(NOW);
        let mut now = || clock.get();
        let mut sleep = |d: Duration| clock.set(clock.get() + d.as_secs());
        let mut mock = MockTransport::new(vec![Ok(code_reply())]);
        let mut transport = |request: &FlowRequest| mock.handle(request);
        let mut refresh = |_: &str| panic!("must not refresh a cancelled flow");
        let mut updates = Vec::new();
        {
            let mut emit = |update: SignInUpdate| {
                if matches!(update, SignInUpdate::Code { .. }) {
                    cancelled_flag.set(true);
                }
                updates.push(update);
            };
            run_sign_in(
                &path,
                &dir.0,
                SignInIo {
                    transport: &mut transport,
                    refresh: &mut refresh,
                    now: &mut now,
                    sleep: &mut sleep,
                    cancelled: &cancelled,
                },
                &mut emit,
            );
        }
        assert!(matches!(
            updates.last(),
            Some(SignInUpdate::Finished(Err(SignInError::Cancelled)))
        ));
        assert_eq!(mock.requests.len(), 1, "cancel stops before the first poll");
        assert!(!path.exists());
    }

    #[test]
    fn run_sign_in_refresh_failure_writes_nothing() {
        let dir = TempDir::new("signin-refresh-fail");
        let path = dir.0.join("accounts.json");
        let clock = Cell::new(NOW);
        let mut now = || clock.get();
        let mut sleep = |d: Duration| clock.set(clock.get() + d.as_secs());
        let mut mock = MockTransport::new(vec![Ok(code_reply()), Ok(authorized_reply())]);
        let mut transport = |request: &FlowRequest| mock.handle(request);
        let mut refresh = |_: &str| Err("rate limited".to_string());
        let cancelled = || false;
        let mut updates = Vec::new();
        {
            let mut emit = |update: SignInUpdate| updates.push(update);
            run_sign_in(
                &path,
                &dir.0,
                SignInIo {
                    transport: &mut transport,
                    refresh: &mut refresh,
                    now: &mut now,
                    sleep: &mut sleep,
                    cancelled: &cancelled,
                },
                &mut emit,
            );
        }
        match updates.last() {
            Some(SignInUpdate::Finished(Err(SignInError::Refresh(detail)))) => {
                assert_eq!(detail, "rate limited")
            }
            other => panic!("expected Refresh error, got {other:?}"),
        }
        assert!(!path.exists());
    }

    #[test]
    fn add_account_creates_missing_store_and_reports_running_pids() {
        let dir = TempDir::new("signin-new-store");
        let lunar = dir.0.join("lunar");
        fs::create_dir_all(&lunar).unwrap();
        fs::write(lunar.join("running-instances.json"), br#"[{"pid": 99}]"#).unwrap();
        let path = lunar.join("accounts.json");
        assert!(!path.exists());

        let added = add_account_from_profile(
            &path,
            &lunar,
            &profile("Delta", UUID_C, "opaque-access", "rt-delta"),
            true,
        )
        .unwrap();
        assert!(added.created);
        assert!(added.activated);
        assert_eq!(added.running_pids, vec![99]);

        let store = LunarStore::load(&path).unwrap();
        assert_eq!(store.accounts().len(), 1);
        assert_eq!(store.active_local_id().as_deref(), Some(added.local_id.as_str()));

        // The same profile again updates in place instead of duplicating.
        let again = add_account_from_profile(
            &path,
            &lunar,
            &profile("Delta", UUID_C, "newer-access", "rt-delta-2"),
            false,
        )
        .unwrap();
        assert!(!again.created);
        let store = LunarStore::load(&path).unwrap();
        assert_eq!(store.accounts().len(), 1);
        assert_eq!(store.resolve(&again.local_id).unwrap().access_token, "newer-access");
    }

    #[test]
    fn next_refresh_is_margin_before_expiry() {
        assert_eq!(next_refresh_unix(Some(1000), 300), Some(700));
        assert_eq!(next_refresh_unix(Some(100), 300), Some(0));
        assert_eq!(next_refresh_unix(None, 300), None);
    }
}
