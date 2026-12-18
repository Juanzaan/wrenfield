//! Accounts drawer view models and token-refresh worker (report §4.4).
//!
//! - [`load_rows`] reads Lunar's `accounts.json` through [`LunarStore`] and keeps only safe
//!   display fields (never token material).
//! - [`switch_active`] flips Lunar's active marker via `set_active` + `save` (the store keeps an
//!   `.ojbs.bak` backup) and reports running Lunar PIDs so the UI can warn about a restart.
//! - [`refresh_account_at`] runs the shared `refresh` flow with an injected refresh closure so
//!   tests stay offline; [`start_refresh`] runs the same flow on a background thread against the
//!   real Microsoft endpoint and wakes the UI with `WM_APP_WAKE`. Tokens are saved only from
//!   this explicit user action, through the store's own `save()`.

use std::ffi::c_void;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use ojbs_accounts::auth::MinecraftProfile;
use ojbs_accounts::lunar::LunarStore;
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

use super::win32::WM_APP_WAKE;
use super::worker::{unix_secs_now, utc_parts};
use crate::accounts_flow::{
    self, AddedAccount, FlowReply, FlowRequest, SignInError, SignInIo, SignInUpdate,
};
use crate::refresh::{self, RefreshAction, REFRESH_MARGIN_SECS};

/// Tokens inside this window are flagged "expiring soon" (amber).
pub const EXPIRING_SOON_SECS: u64 = 3600;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExpiryState {
    Valid,
    Expiring,
    Expired,
    Unknown,
}

/// One safe row in the Accounts drawer. Deliberately holds no access/refresh token strings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccountRow {
    pub local_id: String,
    pub display_name: String,
    pub username: String,
    pub profile_name: String,
    pub account_type: String,
    pub active: bool,
    pub expiry_unix: Option<u64>,
    pub has_refresh_token: bool,
}

impl AccountRow {
    /// `Xbox · active` / `Xbox` caption (type falls back to `Unknown`).
    pub fn type_line(&self) -> String {
        let ty = {
            let t = self.account_type.trim();
            if t.is_empty() {
                "Unknown"
            } else {
                t
            }
        };
        if self.active {
            format!("{ty} · active")
        } else {
            ty.to_string()
        }
    }

    /// Two-letter-safe avatar glyph: first character of the display name, uppercased.
    pub fn avatar_glyph(&self) -> String {
        self.display_name
            .chars()
            .find(|c| !c.is_whitespace())
            .map(|c| c.to_uppercase().collect::<String>())
            .unwrap_or_else(|| "?".to_string())
    }
}

/// Read Lunar accounts as safe drawer rows (active first, then alphabetical).
pub fn load_rows(accounts_path: &Path) -> Result<Vec<AccountRow>, String> {
    let store = LunarStore::load(accounts_path).map_err(|e| e.to_string())?;
    let active = store.active_local_id();
    let mut rows: Vec<AccountRow> = store
        .accounts()
        .into_iter()
        .map(|a| AccountRow {
            active: active
                .as_deref()
                .map_or(false, |id| id.eq_ignore_ascii_case(&a.local_id)),
            expiry_unix: refresh::account_expiry(&a),
            has_refresh_token: !a.refresh_token.trim().is_empty(),
            display_name: a.display_name().to_string(),
            username: a.username.clone(),
            profile_name: a.profile_name.clone(),
            account_type: a.account_type.clone(),
            local_id: a.local_id.clone(),
        })
        .collect();
    rows.sort_by(|a, b| {
        b.active
            .cmp(&a.active)
            .then_with(|| a.display_name.to_lowercase().cmp(&b.display_name.to_lowercase()))
            .then_with(|| a.local_id.cmp(&b.local_id))
    });
    Ok(rows)
}

pub fn expiry_state(expiry_unix: Option<u64>, now: u64) -> ExpiryState {
    match expiry_unix {
        None => ExpiryState::Unknown,
        Some(exp) if exp <= now => ExpiryState::Expired,
        Some(exp) if exp <= now.saturating_add(EXPIRING_SOON_SECS) => ExpiryState::Expiring,
        Some(_) => ExpiryState::Valid,
    }
}

/// `YYYY-MM-DD HH:MM` in UTC from Unix seconds.
pub fn format_utc(unix: u64) -> String {
    let (y, mo, d, h, mi, _) = utc_parts(unix);
    format!("{y:04}-{mo:02}-{d:02} {h:02}:{mi:02}")
}

/// Drawer expiry caption plus its tone: `token valid until …`, `token expires … — refresh
/// soon`, `token expired …`, or `token expiry unknown`.
pub fn expiry_text(expiry_unix: Option<u64>, now: u64) -> (String, ExpiryState) {
    let state = expiry_state(expiry_unix, now);
    let text = match (expiry_unix, state) {
        (Some(exp), ExpiryState::Expired) => format!("token expired {} UTC", format_utc(exp)),
        (Some(exp), ExpiryState::Expiring) => {
            format!("token expires {} UTC — refresh soon", format_utc(exp))
        }
        (Some(exp), _) => format!("token valid until {} UTC", format_utc(exp)),
        (None, _) => "token expiry unknown".to_string(),
    };
    (text, state)
}

/// Result of [`switch_active`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SwitchOutcome {
    pub display_name: String,
    /// True when Lunar's `accounts.json` was rewritten (active marker changed).
    pub saved: bool,
    /// PIDs from `<lunar_dir>\running-instances.json`; non-empty → UI warns to restart Lunar.
    pub running_pids: Vec<u32>,
}

/// Make `local_id` Lunar's active account through the store API and save with backup.
/// Clicking "Use" on the already-active account leaves the file untouched but still reports
/// running PIDs and the display name.
pub fn switch_active(
    accounts_path: &Path,
    lunar_dir: &Path,
    local_id: &str,
) -> Result<SwitchOutcome, String> {
    let mut store = LunarStore::load(accounts_path).map_err(|e| format!("Lunar accounts: {e}"))?;
    let was_active = store
        .active_local_id()
        .map_or(false, |id| id.eq_ignore_ascii_case(local_id));
    let account = store.set_active(local_id).map_err(|e| e.to_string())?;
    let mut saved = false;
    if !was_active {
        store.save().map_err(|e| format!("saving Lunar accounts.json: {e}"))?;
        saved = true;
    }
    Ok(SwitchOutcome {
        display_name: account.display_name().to_string(),
        saved,
        running_pids: ojbs_accounts::lunar::running_pids(lunar_dir),
    })
}

/// What one explicit refresh click produced.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RefreshOutcome {
    /// Tokens rotated and saved back to `accounts.json` (backup kept by the store).
    Refreshed { display_name: String, expiry_unix: Option<u64> },
    /// Token was not inside the refresh window (non-forced path only); nothing written.
    StillValid,
    /// Refresh failed but the current token has not expired; nothing written.
    Warning(String),
    /// Refresh failed and the token is expired (or unusable); nothing written.
    Error(String),
}

/// Run the shared refresh flow for one account with an injected clock and refresh closure.
///
/// `force = true` (the drawer's `[Refresh]` button) refreshes even a still-valid token; on
/// success the rotated tokens are written via `refresh::apply_profile` and `store.save()`.
/// `force = false` behaves like launch-time refresh (`refresh::evaluate` + margin).
pub fn refresh_account_at(
    accounts_path: &Path,
    local_id: &str,
    force: bool,
    now: u64,
    refresh_fn: &mut dyn FnMut(&str) -> Result<MinecraftProfile, String>,
) -> Result<RefreshOutcome, String> {
    let mut store = LunarStore::load(accounts_path).map_err(|e| format!("Lunar accounts: {e}"))?;
    let account = store.resolve(local_id).map_err(|e| e.to_string())?;
    let expiry = refresh::account_expiry(&account);
    let expired = expiry.map_or(false, |e| e <= now);
    let action = if force && expiry.is_none() {
        if account.refresh_token.trim().is_empty() {
            RefreshAction::FailedExpired(
                "account has no refresh token; sign in with Lunar Client again".to_string(),
            )
        } else {
            match refresh_fn(&account.refresh_token) {
                Ok(profile) => RefreshAction::Refreshed(profile),
                Err(e) if expired => RefreshAction::FailedExpired(e),
                Err(e) => RefreshAction::FailedStillValid(e),
            }
        }
    } else {
        let margin = if force { u64::MAX } else { REFRESH_MARGIN_SECS };
        refresh::evaluate(&account, now, margin, refresh_fn)
    };
    match action {
        RefreshAction::Unchanged => Ok(RefreshOutcome::StillValid),
        RefreshAction::Refreshed(profile) => {
            let updated = refresh::apply_profile(&mut store, &account, &profile)?;
            store
                .save()
                .map_err(|e| format!("saving Lunar accounts.json: {e}"))?;
            Ok(RefreshOutcome::Refreshed {
                display_name: updated.display_name().to_string(),
                expiry_unix: refresh::account_expiry(&updated),
            })
        }
        RefreshAction::FailedStillValid(msg) => Ok(RefreshOutcome::Warning(msg)),
        RefreshAction::FailedExpired(msg) => Ok(RefreshOutcome::Error(msg)),
    }
}

/// Events from the background refresh worker to the UI thread.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RefreshEvent {
    /// One status line for the drawer and launcher log.
    Progress(String),
    /// Terminal event for the click; `ok` drives the notice color.
    Done { local_id: String, ok: bool, message: String },
}

/// Handle owned by the UI while a refresh is in flight. Drop detaches the thread.
pub struct RefreshHandle {
    pub rx: Receiver<RefreshEvent>,
    pub pending_wake: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl RefreshHandle {
    pub fn is_finished(&self) -> bool {
        self.thread.as_ref().map_or(true, |t| t.is_finished())
    }

    pub fn join(&mut self) {
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

#[derive(Clone)]
struct UiWaker<T> {
    tx: Sender<T>,
    hwnd: Option<isize>,
    pending: Arc<AtomicBool>,
}

impl<T> UiWaker<T> {
    fn send(&self, ev: T) {
        let _ = self.tx.send(ev);
        if !self.pending.swap(true, Ordering::AcqRel) {
            if let Some(raw) = self.hwnd {
                unsafe {
                    let _ = PostMessageW(
                        HWND(raw as *mut c_void),
                        WM_APP_WAKE,
                        WPARAM(0),
                        LPARAM(0),
                    );
                }
            }
        }
    }
}

/// Coalesced wake for the refresh worker.
type RefreshWaker = UiWaker<RefreshEvent>;

fn real_refresh(refresh_token: &str) -> Result<MinecraftProfile, String> {
    ojbs_accounts::auth::profile_from_refresh_token(refresh_token).map_err(|e| e.to_string())
}

/// Start one explicit token refresh on a background thread. The only network path is the
/// injected [`real_refresh`] (`ojbs_accounts::auth::profile_from_refresh_token`).
pub fn start_refresh(hwnd: HWND, accounts_path: PathBuf, local_id: String) -> RefreshHandle {
    let (tx, rx) = mpsc::channel();
    let pending_wake = Arc::new(AtomicBool::new(false));
    let hwnd_raw = Some(hwnd.0 as isize);
    let pending_thread = pending_wake.clone();
    let tx_err = tx.clone();
    let thread = thread::Builder::new()
        .name("ojbs-account-refresh".to_string())
        .spawn(move || {
            let mut refresh_fn = real_refresh;
            run_refresh_job(
                accounts_path,
                local_id,
                unix_secs_now(),
                &mut refresh_fn,
                tx,
                hwnd_raw,
                pending_thread,
            );
        })
        .ok();
    if thread.is_none() {
        let _ = tx_err.send(RefreshEvent::Progress(
            "accounts: could not start refresh worker thread".to_string(),
        ));
    }
    RefreshHandle {
        rx,
        pending_wake,
        thread,
    }
}

/// Worker body (also called synchronously by tests with an injected refresh closure and
/// `hwnd = None`). Emits progress lines, then exactly one `Done`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn run_refresh_job(
    accounts_path: PathBuf,
    local_id: String,
    now: u64,
    refresh_fn: &mut dyn FnMut(&str) -> Result<MinecraftProfile, String>,
    tx: Sender<RefreshEvent>,
    hwnd: Option<isize>,
    pending_wake: Arc<AtomicBool>,
) {
    let waker = RefreshWaker {
        tx,
        hwnd,
        pending: pending_wake,
    };
    waker.send(RefreshEvent::Progress(format!(
        "accounts: refreshing token for {local_id}…"
    )));
    let result = refresh_account_at(&accounts_path, &local_id, true, now, refresh_fn);
    let (ok, message) = match result {
        Ok(RefreshOutcome::Refreshed {
            display_name,
            expiry_unix,
        }) => {
            let msg = match expiry_unix {
                Some(exp) => format!(
                    "Refreshed token for {display_name}; new expiry {} UTC.",
                    format_utc(exp)
                ),
                None => format!("Refreshed token for {display_name}."),
            };
            (true, msg)
        }
        Ok(RefreshOutcome::StillValid) => (true, "Token is still valid — no refresh needed.".to_string()),
        Ok(RefreshOutcome::Warning(msg)) => (
            false,
            format!("Refresh failed ({msg}); keeping the current token until it expires."),
        ),
        Ok(RefreshOutcome::Error(msg)) => (false, format!("Refresh failed: {msg}")),
        Err(e) => (false, format!("Refresh failed: {e}")),
    };
    waker.send(RefreshEvent::Progress(format!("accounts: {message}")));
    waker.send(RefreshEvent::Done {
        local_id,
        ok,
        message,
    });
}

/// Join a finished refresh thread, waiting at most `timeout` for it to wrap up.
pub fn join_bounded(handle: &mut RefreshHandle, timeout: Duration) {
    let deadline = Instant::now() + timeout;
    while !handle.is_finished() && Instant::now() < deadline {
        thread::sleep(Duration::from_millis(5));
    }
    if handle.is_finished() {
        handle.join();
    }
}

// ---------------------------------------------------------------------------
// Microsoft sign-in worker
// ---------------------------------------------------------------------------

// TODO(app.rs + win32.rs) — Microsoft sign-in is implemented here but not wired into the
// drawer yet. Exact wiring still needed:
// 1. `Action::AddMicrosoftAccount` in the `Action` enum (app.rs:146-193), registered on an
//    "Add Microsoft account" button in the drawer footer next to `Reload`
//    (`paint_accounts_drawer`, app.rs:4615). Offline mode is below it; the button returns
//    `External::StartSignIn { accounts_path, lunar_dir }`.
// 2. `External::StartSignIn { accounts_path: PathBuf, lunar_dir: PathBuf }` in the
//    `External` enum (app.rs:215-230), handled in win32.rs beside `External::StartRefresh`:
//    `accounts::start_sign_in(hwnd, accounts_path, lunar_dir)` -> `app.attach_sign_in(handle)`.
// 3. `App` fields `sign_in: Option<SignInHandle>` and `sign_in_rows: VecDeque<String>` plus
//    `attach_sign_in` / `drop_sign_in` / `drain_sign_in` / `handle_sign_in_event`, mirroring
//    the refresh trio (app.rs:783-854). `WM_APP_WAKE` must clear `sign_in.pending_wake`
//    before draining (win32.rs:714) and call `drain_sign_in` next to `drain_refresh`.
// 4. Paint `sign_in_rows` under the refresh lines in `paint_accounts_drawer` and show a
//    Cancel button mapped to `SignInHandle::cancel` while a sign-in is in flight.

/// Events from the background Microsoft sign-in worker to the UI thread.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SignInEvent {
    /// The code to show: `user_code` at `verification_uri`, valid until `expires_at`.
    Code {
        user_code: String,
        verification_uri: String,
        expires_at: u64,
        interval_secs: u64,
    },
    /// One status line for the drawer and launcher log.
    Progress(String),
    /// Terminal event; exactly one per run. `ok` drives the notice colour.
    Done {
        ok: bool,
        message: String,
        local_id: Option<String>,
    },
}

/// Handle owned by the UI while a sign-in is in flight. Drop detaches the thread.
pub struct SignInHandle {
    pub rx: Receiver<SignInEvent>,
    pub pending_wake: Arc<AtomicBool>,
    cancel: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl SignInHandle {
    pub fn is_finished(&self) -> bool {
        self.thread.as_ref().map_or(true, |t| t.is_finished())
    }

    pub fn join(&mut self) {
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }

    /// Ask the worker to stop. The poll sleep runs in short slices, so it exits promptly
    /// and reports a cancelled sign-in.
    pub fn cancel(&self) {
        self.cancel.store(true, Ordering::Release);
    }
}

fn added_account_message(added: &AddedAccount) -> String {
    let mut message = if added.created {
        format!("Added {} to Lunar accounts.json", added.display_name)
    } else {
        format!("Updated {} in Lunar accounts.json", added.display_name)
    };
    if added.activated {
        message.push_str(" and made it active.");
    } else {
        message.push('.');
    }
    if !added.running_pids.is_empty() {
        let pids = added
            .running_pids
            .iter()
            .map(u32::to_string)
            .collect::<Vec<_>>()
            .join(", ");
        message.push_str(&format!(
            " Restart Lunar Client to pick it up (running: {pids})."
        ));
    }
    message
}

fn sign_in_error_message(error: &SignInError) -> String {
    match error {
        SignInError::Cancelled => "Sign-in cancelled.".to_string(),
        SignInError::Expired => {
            "The sign-in code expired. Start again for a fresh code.".to_string()
        }
        SignInError::Denied => "Sign-in was denied for this Microsoft account.".to_string(),
        SignInError::Network(detail) => format!("Sign-in network error: {detail}"),
        SignInError::Refresh(detail) => format!("Minecraft profile lookup failed: {detail}"),
        SignInError::Store(detail) => format!("Could not save the account: {detail}"),
        other => format!("Sign-in failed: {other}"),
    }
}

/// Start one interactive Microsoft sign-in on a background thread. The thread talks to
/// Microsoft's device-code endpoints, then persists the account through the same Lunar
/// store the drawer reads and makes it active.
pub fn start_sign_in(hwnd: HWND, accounts_path: PathBuf, lunar_dir: PathBuf) -> SignInHandle {
    let (tx, rx) = mpsc::channel();
    let pending_wake = Arc::new(AtomicBool::new(false));
    let cancel = Arc::new(AtomicBool::new(false));
    let hwnd_raw = Some(hwnd.0 as isize);
    let pending_thread = pending_wake.clone();
    let cancel_thread = cancel.clone();
    let cancel_sleep = cancel.clone();
    let tx_err = tx.clone();
    let thread = thread::Builder::new()
        .name("ojbs-account-signin".to_string())
        .spawn(move || {
            let mut transport = accounts_flow::ureq_post;
            let mut refresh_fn = real_refresh;
            let mut now = unix_secs_now;
            // Slice the poll wait so Cancel is responsive between polls.
            let mut sleep = move |total: Duration| {
                let deadline = Instant::now() + total;
                loop {
                    if cancel_sleep.load(Ordering::Acquire) {
                        return;
                    }
                    let left = deadline.saturating_duration_since(Instant::now());
                    if left.is_zero() {
                        return;
                    }
                    thread::sleep(left.min(Duration::from_millis(100)));
                }
            };
            let cancelled = move || cancel_thread.load(Ordering::Acquire);
            run_sign_in_job(
                accounts_path,
                lunar_dir,
                &mut transport,
                &mut refresh_fn,
                &mut now,
                &mut sleep,
                &cancelled,
                tx,
                hwnd_raw,
                pending_thread,
            );
        })
        .ok();
    if thread.is_none() {
        let _ = tx_err.send(SignInEvent::Progress(
            "accounts: could not start sign-in worker thread".to_string(),
        ));
    }
    SignInHandle {
        rx,
        pending_wake,
        cancel,
        thread,
    }
}

/// Worker body (also called synchronously by tests with an injected transport, clock and
/// sleep). Emits code/progress rows, then exactly one `Done`.
#[allow(clippy::too_many_arguments)]
fn run_sign_in_job(
    accounts_path: PathBuf,
    lunar_dir: PathBuf,
    transport: &mut dyn FnMut(&FlowRequest) -> Result<FlowReply, String>,
    refresh_fn: &mut dyn FnMut(&str) -> Result<MinecraftProfile, String>,
    now: &mut dyn FnMut() -> u64,
    sleep: &mut dyn FnMut(Duration),
    cancelled: &dyn Fn() -> bool,
    tx: Sender<SignInEvent>,
    hwnd: Option<isize>,
    pending_wake: Arc<AtomicBool>,
) {
    let waker: UiWaker<SignInEvent> = UiWaker {
        tx,
        hwnd,
        pending: pending_wake,
    };
    let mut emit = move |update: SignInUpdate| match update {
        SignInUpdate::Code {
            user_code,
            verification_uri,
            expires_at,
            interval_secs,
        } => waker.send(SignInEvent::Code {
            user_code,
            verification_uri,
            expires_at,
            interval_secs,
        }),
        SignInUpdate::Progress(line) => waker.send(SignInEvent::Progress(line)),
        SignInUpdate::Finished(result) => {
            let (ok, message, local_id) = match result {
                Ok(added) => (true, added_account_message(&added), Some(added.local_id)),
                Err(error) => (false, sign_in_error_message(&error), None),
            };
            waker.send(SignInEvent::Done {
                ok,
                message,
                local_id,
            });
        }
    };
    accounts_flow::run_sign_in(
        &accounts_path,
        &lunar_dir,
        SignInIo {
            transport,
            refresh: refresh_fn,
            now,
            sleep,
            cancelled,
        },
        &mut emit,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::collections::VecDeque;
    use std::fs;
    use std::sync::atomic::{AtomicBool, AtomicU32};

    static NEXT: AtomicU32 = AtomicU32::new(0);

    struct TempDir(PathBuf);

    impl TempDir {
        fn new(tag: &str) -> Self {
            let n = NEXT.fetch_add(1, Ordering::Relaxed);
            let dir = std::env::temp_dir().join(format!(
                "ojbs-gui-accounts-{}-{}-{}",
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
    const SECRET_A: &str = "opaque-alpha-access-token-SECRET";
    const SECRET_B: &str = "opaque-beta-access-token-SECRET";
    const FAR_FUTURE: &str = "2099-01-01T00:00:00.000Z";
    const LONG_EXPIRED: &str = "2000-01-01T00:00:00.000Z";
    const NOW: u64 = 1_800_000_000; // 2027-01-15 08:00:00 UTC

    fn accounts_doc(active: Option<&str>, alpha_expiry: &str, beta_expiry: &str) -> serde_json::Value {
        let mut root = serde_json::json!({
            "accounts": {
                LOCAL_A: {
                    "accessToken": SECRET_A,
                    "accessTokenExpiresAt": alpha_expiry,
                    "localId": LOCAL_A,
                    "refreshToken": "rt-alpha-SECRET",
                    "minecraftProfile": { "id": UUID_A, "name": "Alpha" },
                    "type": "Xbox",
                    "username": "Alpha"
                },
                LOCAL_B: {
                    "accessToken": SECRET_B,
                    "accessTokenExpiresAt": beta_expiry,
                    "localId": LOCAL_B,
                    "refreshToken": "rt-beta-SECRET",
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

    fn profile(name: &str, uuid: &str, token: &str, refresh: &str) -> MinecraftProfile {
        MinecraftProfile {
            name: name.to_string(),
            uuid: uuid.to_string(),
            access_token: token.to_string(),
            refresh_token: refresh.to_string(),
        }
    }

    #[test]
    fn expiry_states_and_formatting_cover_valid_expiring_expired_unknown() {
        let valid = NOW + EXPIRING_SOON_SECS + 60;
        let soon = NOW + 120;
        let expired = NOW - 60;

        assert_eq!(expiry_state(Some(valid), NOW), ExpiryState::Valid);
        assert_eq!(expiry_state(Some(soon), NOW), ExpiryState::Expiring);
        assert_eq!(expiry_state(Some(NOW), NOW), ExpiryState::Expired);
        assert_eq!(expiry_state(Some(expired), NOW), ExpiryState::Expired);
        assert_eq!(expiry_state(None, NOW), ExpiryState::Unknown);

        let (text, state) = expiry_text(Some(valid), NOW);
        assert_eq!(state, ExpiryState::Valid);
        assert!(text.starts_with("token valid until "), "{text}");
        assert!(text.ends_with(" UTC"), "{text}");
        assert_eq!(text, "token valid until 2027-01-15 09:01 UTC");

        let (text, state) = expiry_text(Some(soon), NOW);
        assert_eq!(state, ExpiryState::Expiring);
        assert!(text.contains("refresh soon"), "{text}");
        assert_eq!(text, "token expires 2027-01-15 08:02 UTC — refresh soon");

        let (text, state) = expiry_text(Some(expired), NOW);
        assert_eq!(state, ExpiryState::Expired);
        assert_eq!(text, "token expired 2027-01-15 07:59 UTC");

        let (text, state) = expiry_text(None, NOW);
        assert_eq!(state, ExpiryState::Unknown);
        assert_eq!(text, "token expiry unknown");
        assert_eq!(format_utc(0), "1970-01-01 00:00");
    }

    #[test]
    fn rows_are_safe_sorted_active_first_and_never_expose_tokens() {
        let dir = TempDir::new("rows");
        let path = write_store(&dir, &accounts_doc(Some(LOCAL_B), FAR_FUTURE, FAR_FUTURE));
        let rows = load_rows(&path).unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].local_id, LOCAL_B);
        assert_eq!(rows[0].display_name, "Beta");
        assert!(rows[0].active);
        assert_eq!(rows[0].type_line(), "Xbox · active");
        assert_eq!(rows[0].avatar_glyph(), "B");
        assert_eq!(rows[1].local_id, LOCAL_A);
        assert!(!rows[1].active);
        assert_eq!(rows[1].type_line(), "Xbox");
        assert!(rows.iter().all(|r| r.has_refresh_token));
        assert!(rows.iter().all(|r| r.expiry_unix == Some(4_070_908_800)));

        let dump = format!("{rows:?}");
        assert!(!dump.contains("SECRET"), "no token material in rows: {dump}");

        // Missing store is an error and creates nothing.
        let missing = dir.0.join("nope").join("accounts.json");
        assert!(load_rows(&missing).is_err());
        assert!(!dir.0.join("nope").exists());

        // Expiry falls back to JWT exp when accessTokenExpiresAt is absent.
        let doc = serde_json::json!({
            "activeAccountLocalId": LOCAL_A,
            "accounts": {
                LOCAL_A: {
                    "accessToken": "e30.eyJleHAiOjE4MDAwMDAwMDB9.sig",
                    "refreshToken": "",
                    "minecraftProfile": { "name": "JwtUser" },
                    "type": ""
                }
            }
        });
        let jwt_path = write_store(&dir, &doc);
        let rows = load_rows(&jwt_path).unwrap();
        assert_eq!(rows[0].display_name, "JwtUser");
        assert_eq!(rows[0].expiry_unix, Some(1_800_000_000));
        assert!(!rows[0].has_refresh_token);
        assert_eq!(rows[0].type_line(), "Unknown · active");
    }

    #[test]
    fn switch_active_writes_backup_and_reports_running_pids() {
        let dir = TempDir::new("switch");
        let lunar = dir.0.join("lunar");
        let path = write_store(&dir, &accounts_doc(Some(LOCAL_A), FAR_FUTURE, FAR_FUTURE));
        let original = fs::read(&path).unwrap();

        // No running-instances.json -> empty PIDs.
        let out = switch_active(&path, &lunar, LOCAL_B).unwrap();
        assert_eq!(out.display_name, "Beta");
        assert!(out.saved);
        assert!(out.running_pids.is_empty());
        let saved: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        assert_eq!(saved["activeAccountLocalId"], LOCAL_B);
        let backup = dir.0.join("accounts.json.ojbs.bak");
        assert_eq!(fs::read(&backup).unwrap(), original, "store keeps a backup");

        // Unique-prefix query resolves through the store; already-active click does not rewrite.
        let before = fs::read(&path).unwrap();
        let out = switch_active(&path, &lunar, LOCAL_B).unwrap();
        assert!(!out.saved);
        assert_eq!(fs::read(&path).unwrap(), before);

        // Running instances -> PIDs reported for the restart warning.
        fs::create_dir_all(&lunar).unwrap();
        fs::write(
            lunar.join("running-instances.json"),
            br#"[{"pid": 1234}, {"pid": 5678}]"#,
        )
        .unwrap();
        let out = switch_active(&path, &lunar, LOCAL_A).unwrap();
        assert_eq!(out.display_name, "Alpha");
        assert!(out.saved);
        assert_eq!(out.running_pids, vec![1234, 5678]);

        // Unknown account fails without touching the file.
        let before = fs::read(&path).unwrap();
        assert!(switch_active(&path, &lunar, "no-such-account").is_err());
        assert_eq!(fs::read(&path).unwrap(), before);
    }

    #[test]
    fn refresh_force_rotates_and_saves_tokens_with_backup_offline() {
        let dir = TempDir::new("refresh-force");
        let path = write_store(&dir, &accounts_doc(Some(LOCAL_A), FAR_FUTURE, FAR_FUTURE));
        let original = fs::read(&path).unwrap();
        let mut seen = String::new();
        let outcome = refresh_account_at(&path, LOCAL_A, true, NOW, &mut |rt| {
            seen = rt.to_string();
            Ok(profile("Alpha", UUID_A, "fresh-access-token", "fresh-refresh-token"))
        })
        .unwrap();
        assert_eq!(seen, "rt-alpha-SECRET");
        match outcome {
            RefreshOutcome::Refreshed { display_name, expiry_unix } => {
                assert_eq!(display_name, "Alpha");
                assert_eq!(expiry_unix, None, "non-JWT fresh token has no stored expiry");
            }
            other => panic!("expected Refreshed, got {other:?}"),
        }
        let saved: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        assert_eq!(saved["accounts"][LOCAL_A]["accessToken"], "fresh-access-token");
        assert_eq!(saved["accounts"][LOCAL_A]["refreshToken"], "fresh-refresh-token");
        assert_eq!(saved["accounts"][LOCAL_B]["accessToken"], SECRET_B);
        assert_eq!(saved["accounts"][LOCAL_A].get("accessTokenExpiresAt"), None);
        assert_eq!(fs::read(dir.0.join("accounts.json.ojbs.bak")).unwrap(), original);

        // Rows reflect the rotated store (expiry unknown now, no secrets).
        let rows = load_rows(&path).unwrap();
        let alpha = rows.iter().find(|r| r.local_id == LOCAL_A).unwrap();
        assert_eq!(alpha.expiry_unix, None);
        assert!(!format!("{rows:?}").contains("fresh-access-token"));
    }

    #[test]
    fn refresh_without_force_skips_valid_and_respects_margin() {
        let dir = TempDir::new("refresh-noforce");
        let path = write_store(&dir, &accounts_doc(Some(LOCAL_A), FAR_FUTURE, FAR_FUTURE));
        let before = fs::read(&path).unwrap();
        let outcome = refresh_account_at(&path, LOCAL_A, false, NOW, &mut |_| {
            panic!("valid token outside margin must not refresh")
        })
        .unwrap();
        assert_eq!(outcome, RefreshOutcome::StillValid);
        assert_eq!(fs::read(&path).unwrap(), before);

        // Within margin: refreshes and saves.
        let iso = ojbs_accounts::jwt::format_iso8601(NOW + REFRESH_MARGIN_SECS - 30);
        let _ = write_store(&dir, &accounts_doc(Some(LOCAL_A), &iso, FAR_FUTURE));
        let outcome = refresh_account_at(&path, LOCAL_A, false, NOW, &mut |_| {
            Ok(profile("Alpha", UUID_A, "rotated", "rotated-rt"))
        })
        .unwrap();
        assert!(matches!(outcome, RefreshOutcome::Refreshed { .. }));
        assert_eq!(
            serde_json::from_slice::<serde_json::Value>(&fs::read(&path).unwrap()).unwrap()
                ["accounts"][LOCAL_A]["accessToken"],
            "rotated"
        );
    }

    #[test]
    fn refresh_failures_never_write_the_store() {
        let dir = TempDir::new("refresh-fail");
        let soon = ojbs_accounts::jwt::format_iso8601(NOW + 60);
        let path = write_store(&dir, &accounts_doc(Some(LOCAL_A), &soon, FAR_FUTURE));
        let before = fs::read(&path).unwrap();
        let outcome = refresh_account_at(&path, LOCAL_A, true, NOW, &mut |_| Err("network down".into())).unwrap();
        match outcome {
            RefreshOutcome::Warning(msg) => assert!(msg.contains("network down")),
            other => panic!("expected Warning, got {other:?}"),
        }
        assert_eq!(fs::read(&path).unwrap(), before);
        assert!(!dir.0.join("accounts.json.ojbs.bak").exists());

        let expired_path = write_store(&dir, &accounts_doc(Some(LOCAL_A), LONG_EXPIRED, FAR_FUTURE));
        let before = fs::read(&expired_path).unwrap();
        let outcome = refresh_account_at(&expired_path, LOCAL_A, true, NOW, &mut |_| Err("rate limited".into())).unwrap();
        match outcome {
            RefreshOutcome::Error(msg) => assert!(msg.contains("rate limited")),
            other => panic!("expected Error, got {other:?}"),
        }
        assert_eq!(fs::read(&expired_path).unwrap(), before);

        // Missing refresh token: no network call, store untouched.
        let doc = serde_json::json!({
            "activeAccountLocalId": LOCAL_A,
            "accounts": {
                LOCAL_A: {
                    "accessToken": "opaque",
                    "accessTokenExpiresAt": LONG_EXPIRED,
                    "localId": LOCAL_A,
                    "refreshToken": "",
                    "minecraftProfile": { "id": UUID_A, "name": "Alpha" }
                }
            }
        });
        let no_rt = write_store(&dir, &doc);
        let before = fs::read(&no_rt).unwrap();
        let outcome = refresh_account_at(&no_rt, LOCAL_A, true, NOW, &mut |_| {
            panic!("must not call refresh without a refresh token")
        })
        .unwrap();
        assert!(matches!(outcome, RefreshOutcome::Error(ref m) if m.contains("no refresh token")));
        assert_eq!(fs::read(&no_rt).unwrap(), before);

        // Unknown account -> Err, untouched.
        assert!(refresh_account_at(&no_rt, "missing", true, NOW, &mut |_| {
            panic!("must not refresh an unknown account")
        })
        .is_err());
    }

    #[test]
    fn worker_emits_progress_and_done_and_saves_on_success() {
        let dir = TempDir::new("worker");
        let path = write_store(&dir, &accounts_doc(Some(LOCAL_A), FAR_FUTURE, FAR_FUTURE));
        let (tx, rx) = mpsc::channel();
        let mut refresh_fn = |rt: &str| {
            assert_eq!(rt, "rt-alpha-SECRET");
            // JWT-shaped token carrying {"exp": 1800000000} so the new expiry is persisted.
            Ok(profile(
                "Alpha",
                UUID_A,
                "e30.eyJleHAiOjE4MDAwMDAwMDB9.sig",
                "worker-refresh",
            ))
        };
        run_refresh_job(
            path.clone(),
            LOCAL_A.to_string(),
            NOW,
            &mut refresh_fn,
            tx,
            None,
            Arc::new(AtomicBool::new(false)),
        );
        let events: Vec<RefreshEvent> = rx.try_iter().collect();
        assert!(matches!(&events[0], RefreshEvent::Progress(l) if l.contains("refreshing token")));
        assert!(matches!(&events[1], RefreshEvent::Progress(l) if l.contains("Refreshed token for Alpha")));
        match events.last().unwrap() {
            RefreshEvent::Done { local_id, ok, message } => {
                assert_eq!(local_id, LOCAL_A);
                assert!(*ok);
                assert!(message.contains("Refreshed token for Alpha"), "{message}");
                assert!(message.contains("UTC"), "{message}");
            }
            other => panic!("expected Done, got {other:?}"),
        }
        assert_eq!(
            serde_json::from_slice::<serde_json::Value>(&fs::read(&path).unwrap()).unwrap()
                ["accounts"][LOCAL_A]["accessToken"],
            "e30.eyJleHAiOjE4MDAwMDAwMDB9.sig"
        );

        // Failure path: Done ok=false, store untouched.
        let fail_dir = TempDir::new("worker-fail");
        let fail_path = write_store(&fail_dir, &accounts_doc(Some(LOCAL_A), LONG_EXPIRED, FAR_FUTURE));
        let before = fs::read(&fail_path).unwrap();
        let (tx, rx) = mpsc::channel();
        let mut fail_fn = |_: &str| Err("offline".to_string());
        run_refresh_job(
            fail_path.clone(),
            LOCAL_A.to_string(),
            NOW,
            &mut fail_fn,
            tx,
            None,
            Arc::new(AtomicBool::new(false)),
        );
        let events: Vec<RefreshEvent> = rx.try_iter().collect();
        match events.last().unwrap() {
            RefreshEvent::Done { ok, message, .. } => {
                assert!(!*ok);
                assert!(message.contains("Refresh failed: offline"), "{message}");
            }
            other => panic!("expected Done, got {other:?}"),
        }
        assert_eq!(fs::read(&fail_path).unwrap(), before);
    }

    // -- Microsoft sign-in worker --------------------------------------------

    const UUID_C: &str = "c125a7904a344c52be4ef104e3ea6d70";

    fn code_reply() -> FlowReply {
        FlowReply::new(
            200,
            r#"{"user_code":"ABCD-EFGH","device_code":"device-secret","verification_uri":"https://microsoft.com/link","expires_in":900,"interval":1}"#,
        )
    }

    #[test]
    fn sign_in_job_emits_code_progress_done_and_saves_account() {
        let dir = TempDir::new("signin");
        let lunar = dir.0.join("lunar");
        let path = write_store(&dir, &accounts_doc(Some(LOCAL_A), FAR_FUTURE, FAR_FUTURE));
        let (tx, rx) = mpsc::channel();
        let clock = Cell::new(NOW);
        let mut now = || clock.get();
        let mut sleep = |d: Duration| clock.set(clock.get() + d.as_secs());
        let mut replies = VecDeque::from(vec![
            Ok(code_reply()),
            Ok(FlowReply::new(400, r#"{"error":"authorization_pending"}"#)),
            Ok(FlowReply::new(200, r#"{"refresh_token":"msa-refresh"}"#)),
        ]);
        let mut transport = |_: &FlowRequest| replies.pop_front().expect("reply");
        let mut refresh = |rt: &str| {
            assert_eq!(rt, "msa-refresh");
            Ok(profile("Gamma", UUID_C, "opaque-gamma", "rt-gamma"))
        };
        let cancelled = || false;
        run_sign_in_job(
            path.clone(),
            lunar,
            &mut transport,
            &mut refresh,
            &mut now,
            &mut sleep,
            &cancelled,
            tx,
            None,
            Arc::new(AtomicBool::new(false)),
        );
        let events: Vec<SignInEvent> = rx.try_iter().collect();
        match &events[0] {
            SignInEvent::Code { user_code, verification_uri, expires_at, .. } => {
                assert_eq!(user_code, "ABCD-EFGH");
                assert_eq!(verification_uri, "https://microsoft.com/link");
                assert_eq!(*expires_at, NOW + 900);
            }
            other => panic!("expected Code first, got {other:?}"),
        }
        assert!(events
            .iter()
            .any(|e| matches!(e, SignInEvent::Progress(line) if line.contains("waiting"))));
        match events.last().unwrap() {
            SignInEvent::Done { ok, message, local_id } => {
                assert!(*ok);
                assert!(message.contains("Added Gamma"), "{message}");
                assert!(message.contains("made it active"), "{message}");
                assert!(local_id.is_some());
            }
            other => panic!("expected Done, got {other:?}"),
        }
        let store = LunarStore::load(&path).unwrap();
        assert_eq!(store.accounts().len(), 3);
        let gamma = store.resolve("Gamma").unwrap();
        assert_eq!(store.active_local_id().as_deref(), Some(gamma.local_id.as_str()));
    }

    #[test]
    fn sign_in_job_maps_expired_denied_and_network_to_error_rows() {
        let cases: Vec<(&str, Vec<Result<FlowReply, String>>, &str)> = vec![
            (
                "expired",
                vec![Ok(FlowReply::new(400, r#"{"error":"expired_token"}"#))],
                "expired",
            ),
            (
                "denied",
                vec![Ok(FlowReply::new(400, r#"{"error":"authorization_declined"}"#))],
                "denied",
            ),
            (
                "network",
                vec![
                    Err("dns failure".to_string()),
                    Err("dns failure".to_string()),
                    Err("dns failure".to_string()),
                ],
                "network error",
            ),
        ];
        for (tag, follow_ups, needle) in cases {
            let dir = TempDir::new(tag);
            let path = dir.0.join("accounts.json");
            let (tx, rx) = mpsc::channel();
            let clock = Cell::new(NOW);
            let mut now = || clock.get();
            let mut sleep = |d: Duration| clock.set(clock.get() + d.as_secs());
            let mut replies: VecDeque<Result<FlowReply, String>> = VecDeque::from(follow_ups);
            replies.push_front(Ok(code_reply()));
            let mut transport = |_: &FlowRequest| replies.pop_front().expect("reply");
            let mut refresh = |_: &str| panic!("must not refresh after {tag}");
            let cancelled = || false;
            run_sign_in_job(
                path.clone(),
                dir.0.clone(),
                &mut transport,
                &mut refresh,
                &mut now,
                &mut sleep,
                &cancelled,
                tx,
                None,
                Arc::new(AtomicBool::new(false)),
            );
            let events: Vec<SignInEvent> = rx.try_iter().collect();
            match events.last().unwrap() {
                SignInEvent::Done { ok, message, local_id } => {
                    assert!(!*ok, "{tag}");
                    assert!(
                        message.to_lowercase().contains(needle),
                        "{tag}: {message}"
                    );
                    assert!(local_id.is_none(), "{tag}");
                }
                other => panic!("{tag}: expected Done, got {other:?}"),
            }
            assert!(!path.exists(), "{tag}: a failed sign-in writes nothing");
        }
    }

    #[test]
    fn sign_in_handle_cancel_sets_flag() {
        let (_tx, rx) = mpsc::channel();
        let cancel = Arc::new(AtomicBool::new(false));
        let handle = SignInHandle {
            rx,
            pending_wake: Arc::new(AtomicBool::new(false)),
            cancel: cancel.clone(),
            thread: None,
        };
        assert!(handle.is_finished());
        handle.cancel();
        assert!(cancel.load(Ordering::Acquire));
    }
}
