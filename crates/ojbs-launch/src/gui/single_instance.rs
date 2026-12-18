//! Single-instance launcher plumbing: one named mutex plus a named-pipe forwarder so a
//! second `ojbs-launch-gui.exe ojbs://...` hands its command line to the running window.
//!
//! Mechanism:
//! - Mutex `Local\ojbs-launcher-<sid>`: existence check only, never waited on. The kernel
//!   releases it when the owning process dies, so a crashed launcher never blocks startup.
//!   `Local\` keeps the name inside the current logon session, so one user's launcher can
//!   never talk to another user's.
//! - Pipe `\\.\pipe\ojbs-launcher-<sid>`: message-mode, one instance, 4 KiB messages,
//!   `PIPE_REJECT_REMOTE_CLIENTS`. The first instance runs a listener thread (never the UI
//!   thread, so a busy launch cannot deadlock a forwarder) that queues links and posts
//!   `WM_APP_FORWARD`; the UI drains the queue with [`take_pending_links`].
//! - A second instance that has an `ojbs://` argument connects for at most
//!   [`PIPE_CONNECT_TIMEOUT_MS`] (500 ms), writes its argv, and exits 0.
//! - Fallback (documented choice): if the pipe is busy, absent past the deadline, or the
//!   message does not fit the cap, the second process just opens its own window and applies
//!   the link itself. Nothing is lost and nothing blocks; the first process keeps the pipe.
//!
//! Manual smoke check (the Win32 half is not unit-testable):
//! 1. Start `ojbs-launch-gui.exe`.
//! 2. From a second shell: `ojbs-launch-gui.exe "ojbs://play?server=mc.example.net:25566"`.
//! 3. The first window comes forward with the deep-link banner and quickplay target filled;
//!    the second process exits immediately (check `$LASTEXITCODE` is 0).
//! 4. Kill the first window, then repeat step 2: a fresh window must open normally (no
//!    stale mutex or pipe blocks it).

use std::collections::VecDeque;
use std::ffi::c_void;
use std::fmt;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

use super::integration;

/// Largest forwarded message, header included (also the pipe's read/write buffer).
pub const MAX_FORWARD_BYTES: usize = 4096;
/// How long a second instance waits for the running launcher's pipe.
pub const PIPE_CONNECT_TIMEOUT_MS: u64 = 500;
/// Message magic + framing version.
pub const FORWARD_MAGIC: &[u8; 5] = b"OJBS1";
/// Named-pipe path prefix; the user SID follows.
pub const PIPE_PREFIX: &str = r"\\.\pipe\ojbs-launcher-";
/// Session-local mutex prefix; the user SID follows.
pub const MUTEX_PREFIX: &str = r"Local\ojbs-launcher-";
/// Forwarded links waiting for the UI thread; oldest is dropped past this.
const MAX_PENDING_LINKS: usize = 8;

// ---------------------------------------------------------------------------
// Pure parts: names, message framing, link extraction, fallback decision
// ---------------------------------------------------------------------------

/// Keep a SID (or fallback identity) safe for a kernel object name.
fn scoped_component(raw: &str) -> String {
    let clean: String = raw
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-')
        .collect();
    if clean.is_empty() {
        "default".to_string()
    } else {
        clean
    }
}

/// `\\.\pipe\ojbs-launcher-<sid>`.
pub fn pipe_name(sid: &str) -> String {
    format!("{PIPE_PREFIX}{}", scoped_component(sid))
}

/// `Local\ojbs-launcher-<sid>` (never crosses a logon session).
pub fn mutex_name(sid: &str) -> String {
    format!("{MUTEX_PREFIX}{}", scoped_component(sid))
}

/// Why a forwarded message was rejected.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ForwardError {
    /// Windows argv entries cannot contain NUL; refuse rather than split the argument.
    ArgContainsNul,
    /// Encoded message (header included) exceeds [`MAX_FORWARD_BYTES`].
    TooLarge { len: usize, max: usize },
    /// Missing `OJBS1` magic.
    BadMagic,
    /// Declared payload length does not match the bytes received.
    Truncated { declared: usize, actual: usize },
    /// An argument is not valid UTF-8.
    InvalidUtf8,
}

impl fmt::Display for ForwardError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ForwardError::ArgContainsNul => write!(f, "argument contains NUL"),
            ForwardError::TooLarge { len, max } => {
                write!(f, "forwarded message is {len} bytes (max {max})")
            }
            ForwardError::BadMagic => write!(f, "not an ojbs forward message"),
            ForwardError::Truncated { declared, actual } => {
                write!(f, "forwarded message declares {declared} bytes, has {actual}")
            }
            ForwardError::InvalidUtf8 => write!(f, "argument is not valid UTF-8"),
        }
    }
}

impl std::error::Error for ForwardError {}

/// Encode argv as `OJBS1` + LE u32 payload length + NUL-separated UTF-8 arguments.
///
/// The whole message, header included, must fit [`MAX_FORWARD_BYTES`]; an oversized
/// command line is refused here and the caller falls back to a new window.
pub fn encode_argv(args: &[String]) -> Result<Vec<u8>, ForwardError> {
    let mut payload = Vec::new();
    for (index, arg) in args.iter().enumerate() {
        if arg.contains('\0') {
            return Err(ForwardError::ArgContainsNul);
        }
        if index > 0 {
            payload.push(0);
        }
        payload.extend_from_slice(arg.as_bytes());
    }
    let total = FORWARD_MAGIC.len() + 4 + payload.len();
    if total > MAX_FORWARD_BYTES {
        return Err(ForwardError::TooLarge {
            len: total,
            max: MAX_FORWARD_BYTES,
        });
    }
    let mut out = Vec::with_capacity(total);
    out.extend_from_slice(FORWARD_MAGIC);
    out.extend_from_slice(&(payload.len() as u32).to_le_bytes());
    out.extend_from_slice(&payload);
    Ok(out)
}

/// Inverse of [`encode_argv`]; rejects oversized, truncated and non-UTF-8 messages.
pub fn decode_argv(bytes: &[u8]) -> Result<Vec<String>, ForwardError> {
    if bytes.len() > MAX_FORWARD_BYTES {
        return Err(ForwardError::TooLarge {
            len: bytes.len(),
            max: MAX_FORWARD_BYTES,
        });
    }
    let header = FORWARD_MAGIC.len() + 4;
    if bytes.len() < header || &bytes[..FORWARD_MAGIC.len()] != FORWARD_MAGIC {
        return Err(ForwardError::BadMagic);
    }
    let declared = u32::from_le_bytes([
        bytes[5],
        bytes[6],
        bytes[7],
        bytes[8],
    ]) as usize;
    let actual = bytes.len() - header;
    if declared != actual {
        return Err(ForwardError::Truncated { declared, actual });
    }
    let payload = &bytes[header..];
    if payload.is_empty() {
        return Ok(Vec::new());
    }
    payload
        .split(|byte| *byte == 0)
        .map(|part| {
            String::from_utf8(part.to_vec()).map_err(|_| ForwardError::InvalidUtf8)
        })
        .collect()
}

/// Decode a forwarded message and return its first `ojbs://` argument (same scan the
/// startup argv uses, so a forwarded link behaves exactly like a local one).
pub fn forwarded_link(bytes: &[u8]) -> Option<String> {
    let argv = decode_argv(bytes).ok()?;
    integration::find_deeplink_arg(argv)
}

/// What this process should do after the mutex/pipe probe.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InstanceMode {
    /// This process owns the mutex and runs the pipe listener.
    Primary,
    /// Another instance accepted our argv; exit 0 without a window.
    Forwarded,
    /// Another instance exists but was not reachable (busy, timeout, no link, or no
    /// pipe): run a normal window in this process. Documented fallback, never a block.
    Secondary,
}

/// Pure decision table for [`start`].
pub fn decide_mode(primary_acquired: bool, link_present: bool, forwarded: bool) -> InstanceMode {
    if primary_acquired {
        InstanceMode::Primary
    } else if link_present && forwarded {
        InstanceMode::Forwarded
    } else {
        InstanceMode::Secondary
    }
}

// ---------------------------------------------------------------------------
// Win32: raw FFI (the `windows` crate features for Threading/Pipes are not enabled,
// same pattern as the registry calls in `integration.rs`)
// ---------------------------------------------------------------------------

type Handle = isize;

const INVALID_HANDLE_VALUE: Handle = -1;
const ERROR_ALREADY_EXISTS: i32 = 183;
const ERROR_FILE_NOT_FOUND: i32 = 2;
const ERROR_PIPE_BUSY: i32 = 231;
const ERROR_PIPE_CONNECTED: i32 = 535;
const PIPE_ACCESS_INBOUND: u32 = 0x0000_0001;
const PIPE_TYPE_MESSAGE: u32 = 0x0000_0004;
const PIPE_READMODE_MESSAGE: u32 = 0x0000_0002;
const PIPE_WAIT: u32 = 0x0000_0000;
const PIPE_REJECT_REMOTE_CLIENTS: u32 = 0x0000_0008;
const GENERIC_WRITE: u32 = 0x4000_0000;
const OPEN_EXISTING: u32 = 3;
const TOKEN_QUERY: u32 = 0x0008;
const TOKEN_USER_CLASS: u32 = 1;

#[link(name = "kernel32")]
extern "system" {
    fn GetCurrentProcess() -> Handle;
    fn CreateMutexW(
        attributes: *const c_void,
        initial_owner: i32,
        name: *const u16,
    ) -> Handle;
    fn CreateNamedPipeW(
        name: *const u16,
        open_mode: u32,
        pipe_mode: u32,
        max_instances: u32,
        out_buffer_size: u32,
        in_buffer_size: u32,
        default_timeout: u32,
        attributes: *const c_void,
    ) -> Handle;
    fn ConnectNamedPipe(pipe: Handle, overlapped: *mut c_void) -> i32;
    fn DisconnectNamedPipe(pipe: Handle) -> i32;
    fn ReadFile(
        handle: Handle,
        buffer: *mut u8,
        to_read: u32,
        read: *mut u32,
        overlapped: *mut c_void,
    ) -> i32;
    fn WriteFile(
        handle: Handle,
        buffer: *const u8,
        to_write: u32,
        written: *mut u32,
        overlapped: *mut c_void,
    ) -> i32;
    fn CreateFileW(
        name: *const u16,
        desired_access: u32,
        share_mode: u32,
        attributes: *const c_void,
        creation: u32,
        flags: u32,
        template: Handle,
    ) -> Handle;
    fn WaitNamedPipeW(name: *const u16, timeout: u32) -> i32;
    fn CloseHandle(handle: Handle) -> i32;
    fn LocalFree(memory: *mut c_void) -> *mut c_void;
}

#[link(name = "advapi32")]
extern "system" {
    fn OpenProcessToken(process: Handle, desired_access: u32, token: *mut Handle) -> i32;
    fn GetTokenInformation(
        token: Handle,
        class: u32,
        info: *mut c_void,
        len: u32,
        needed: *mut u32,
    ) -> i32;
    fn ConvertSidToStringSidW(sid: *const c_void, text: *mut *mut u16) -> i32;
}

fn wide_z(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

fn last_error() -> i32 {
    std::io::Error::last_os_error()
        .raw_os_error()
        .unwrap_or_default()
}

/// Current user SID as `S-1-5-...`; `None` when the token query fails.
fn user_sid() -> Option<String> {
    unsafe {
        let mut token: Handle = 0;
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            return None;
        }
        let result = (|| {
            let mut needed: u32 = 0;
            let _ = GetTokenInformation(
                token,
                TOKEN_USER_CLASS,
                std::ptr::null_mut(),
                0,
                &mut needed,
            );
            if needed == 0 {
                return None;
            }
            // TOKEN_USER starts with SID_AND_ATTRIBUTES { Sid, Attributes }; keep the
            // buffer pointer-aligned so the SID pointer can be read back safely.
            let words =
                (needed as usize).div_ceil(std::mem::size_of::<usize>());
            let mut buffer = vec![0usize; words];
            if GetTokenInformation(
                token,
                TOKEN_USER_CLASS,
                buffer.as_mut_ptr() as *mut c_void,
                needed,
                &mut needed,
            ) == 0
            {
                return None;
            }
            let sid = *(buffer.as_ptr() as *const *mut c_void);
            if sid.is_null() {
                return None;
            }
            let mut text: *mut u16 = std::ptr::null_mut();
            if ConvertSidToStringSidW(sid, &mut text) == 0 || text.is_null() {
                return None;
            }
            let mut len = 0usize;
            while *text.add(len) != 0 {
                len += 1;
            }
            let value = String::from_utf16_lossy(std::slice::from_raw_parts(text, len));
            LocalFree(text as *mut c_void);
            Some(value)
        })();
        let _ = CloseHandle(token);
        result
    }
}

/// Identity for the object names: the token SID, or the user name when the token query
/// fails (still session-scoped through `Local\`).
fn instance_identity() -> String {
    user_sid().unwrap_or_else(|| {
        std::env::var("USERNAME").unwrap_or_default()
    })
}

/// Create (or open) the named mutex; `already_running` comes from `ERROR_ALREADY_EXISTS`.
fn create_mutex(name: &str) -> Option<(Handle, bool)> {
    let name_w = wide_z(name);
    let handle = unsafe { CreateMutexW(std::ptr::null(), 0, name_w.as_ptr()) };
    if handle == 0 {
        return None;
    }
    // Read immediately: the error slot is still the one CreateMutexW left.
    let already_running = last_error() == ERROR_ALREADY_EXISTS;
    Some((handle, already_running))
}

fn write_message(pipe: Handle, message: &[u8]) -> Result<(), String> {
    let mut written: u32 = 0;
    let ok = unsafe {
        WriteFile(
            pipe,
            message.as_ptr(),
            message.len() as u32,
            &mut written,
            std::ptr::null_mut(),
        )
    };
    if ok == 0 {
        return Err(format!(
            "WriteFile: {}",
            std::io::Error::last_os_error()
        ));
    }
    if written as usize != message.len() {
        return Err(format!(
            "short pipe write: {written}/{} bytes",
            message.len()
        ));
    }
    Ok(())
}

/// Send `argv` to the running instance, retrying until `timeout_ms` elapses.
fn forward_argv(pipe_name: &str, argv: &[String], timeout_ms: u64) -> Result<(), String> {
    let message = encode_argv(argv).map_err(|e| e.to_string())?;
    let name_w = wide_z(pipe_name);
    let deadline = Instant::now() + Duration::from_millis(timeout_ms);
    loop {
        let handle = unsafe {
            CreateFileW(
                name_w.as_ptr(),
                GENERIC_WRITE,
                0,
                std::ptr::null(),
                OPEN_EXISTING,
                0,
                0,
            )
        };
        if handle != INVALID_HANDLE_VALUE {
            let result = write_message(handle, &message);
            unsafe { let _ = CloseHandle(handle); };
            return result;
        }
        let error = last_error();
        if error != ERROR_FILE_NOT_FOUND && error != ERROR_PIPE_BUSY {
            return Err(format!(
                "CreateFileW({pipe_name}): {}",
                std::io::Error::last_os_error()
            ));
        }
        let now = Instant::now();
        if now >= deadline {
            return Err(format!(
                "pipe connect timed out after {timeout_ms} ms ({error})"
            ));
        }
        let remaining = (deadline - now).as_millis().clamp(1, u32::MAX as u128) as u32;
        let waited = unsafe { WaitNamedPipeW(name_w.as_ptr(), remaining) };
        if waited == 0 && last_error() == ERROR_FILE_NOT_FOUND {
            // Server not created yet: bounded nap instead of a spin until the deadline.
            std::thread::sleep(Duration::from_millis(10).min(deadline - now));
        }
    }
}

/// Read one client message from `pipe` (message mode: one ReadFile = one message).
fn read_client_message(pipe: Handle) -> Option<Vec<u8>> {
    let mut buffer = vec![0u8; MAX_FORWARD_BYTES];
    let mut read: u32 = 0;
    let ok = unsafe {
        ReadFile(
            pipe,
            buffer.as_mut_ptr(),
            buffer.len() as u32,
            &mut read,
            std::ptr::null_mut(),
        )
    };
    if ok == 0 {
        return None;
    }
    buffer.truncate(read as usize);
    Some(buffer)
}

fn queue_link(link: &str) {
    let mut queue = PENDING_LINKS
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    if queue.len() >= MAX_PENDING_LINKS {
        queue.pop_front();
    }
    queue.push_back(link.to_string());
}

/// Forwarded links queued by the listener thread; the UI drains this on `WM_APP_FORWARD`.
pub fn take_pending_links() -> Vec<String> {
    let mut queue = PENDING_LINKS
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    queue.drain(..).collect()
}

static PENDING_LINKS: Mutex<VecDeque<String>> = Mutex::new(VecDeque::new());

fn listener_loop(pipe_name: String, hwnd: isize, stop: Arc<AtomicBool>) {
    let name_w = wide_z(&pipe_name);
    let pipe = unsafe {
        CreateNamedPipeW(
            name_w.as_ptr(),
            PIPE_ACCESS_INBOUND,
            PIPE_TYPE_MESSAGE | PIPE_READMODE_MESSAGE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS,
            1,
            MAX_FORWARD_BYTES as u32,
            MAX_FORWARD_BYTES as u32,
            0,
            std::ptr::null(),
        )
    };
    if pipe == INVALID_HANDLE_VALUE {
        return;
    }
    while !stop.load(Ordering::Acquire) {
        let connected = unsafe { ConnectNamedPipe(pipe, std::ptr::null_mut()) } != 0;
        if !connected && last_error() != ERROR_PIPE_CONNECTED {
            // ERROR_NO_DATA = client vanished between create and connect; the instance
            // must be disconnected before it can be reused.
            unsafe { let _ = DisconnectNamedPipe(pipe); };
            if stop.load(Ordering::Acquire) {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
            continue;
        }
        if let Some(message) = read_client_message(pipe) {
            if let Some(link) = forwarded_link(&message) {
                queue_link(&link);
                let target = HWND(hwnd as *mut c_void);
                if !target.is_invalid() {
                    unsafe {
                        let _ = PostMessageW(target, super::win32::WM_APP_FORWARD, WPARAM(0), LPARAM(0));
                    }
                }
            }
        }
        unsafe { let _ = DisconnectNamedPipe(pipe); };
    }
    unsafe { let _ = CloseHandle(pipe); };
}

/// One listener thread; stops by connecting to its own pipe so `ConnectNamedPipe` returns.
struct PipeListener {
    stop: Arc<AtomicBool>,
    join: Option<JoinHandle<()>>,
    pipe_name: String,
}

impl PipeListener {
    fn spawn(pipe_name: String, hwnd: isize) -> Result<Self, String> {
        let stop = Arc::new(AtomicBool::new(false));
        let thread_stop = Arc::clone(&stop);
        let thread_name = pipe_name.clone();
        let join = std::thread::Builder::new()
            .name("ojbs-instance-pipe".to_string())
            .spawn(move || listener_loop(thread_name, hwnd, thread_stop))
            .map_err(|e| format!("spawn pipe listener: {e}"))?;
        Ok(Self {
            stop,
            join: Some(join),
            pipe_name,
        })
    }

    /// Signal the thread and wake `ConnectNamedPipe` with a throwaway connection.
    fn stop(&mut self) {
        let Some(join) = self.join.take() else { return };
        self.stop.store(true, Ordering::Release);
        let connected = self.connect_and_close();
        if !connected {
            // The thread is wedged in a read from some other client; detaching is safer
            // than hanging the UI thread, and the process is exiting anyway.
            return;
        }
        // Bounded join: a helper thread waits on the join handle so a wedged listener can
        // never stall shutdown for more than a second.
        let (tx, rx) = mpsc::channel();
        std::thread::Builder::new()
            .name("ojbs-instance-join".to_string())
            .spawn(move || {
                let _ = join.join();
                let _ = tx.send(());
            })
            .ok();
        let _ = rx.recv_timeout(Duration::from_millis(1000));
    }

    fn connect_and_close(&self) -> bool {
        let name_w = wide_z(&self.pipe_name);
        let deadline = Instant::now() + Duration::from_millis(1000);
        loop {
            let handle = unsafe {
                CreateFileW(
                    name_w.as_ptr(),
                    GENERIC_WRITE,
                    0,
                    std::ptr::null(),
                    OPEN_EXISTING,
                    0,
                    0,
                )
            };
            if handle != INVALID_HANDLE_VALUE {
                let mut written: u32 = 0;
                unsafe {
                    let _ = WriteFile(
                        handle,
                        [].as_ptr(),
                        0,
                        &mut written,
                        std::ptr::null_mut(),
                    );
                    let _ = CloseHandle(handle);
                }
                return true;
            }
            let error = last_error();
            if error != ERROR_PIPE_BUSY && error != ERROR_FILE_NOT_FOUND {
                return false;
            }
            let now = Instant::now();
            if now >= deadline {
                return false;
            }
            let remaining = (deadline - now).as_millis().clamp(1, u32::MAX as u128) as u32;
            unsafe { WaitNamedPipeW(name_w.as_ptr(), remaining) };
            if last_error() == ERROR_FILE_NOT_FOUND {
                std::thread::sleep(Duration::from_millis(10));
            }
        }
    }
}

/// Mutex kept open for the process lifetime (Primary only), plus the pipe listener.
pub struct InstanceGuard {
    mutex: Handle,
    pipe_name: String,
    listener: Option<PipeListener>,
}

impl InstanceGuard {
    /// Start the pipe listener; the UI thread stays free (a busy launch never deadlocks a
    /// forwarder). Failure leaves forwarding disabled but the launcher fully usable.
    pub fn listen(&mut self, hwnd: HWND) -> Result<(), String> {
        if self.listener.is_some() {
            return Ok(());
        }
        self.listener = Some(PipeListener::spawn(self.pipe_name.clone(), hwnd.0 as isize)?);
        Ok(())
    }

    /// Stop accepting forwarded links (called before the window is destroyed).
    pub fn stop_listening(&mut self) {
        if let Some(mut listener) = self.listener.take() {
            listener.stop();
        }
    }
}

impl Drop for InstanceGuard {
    fn drop(&mut self) {
        self.stop_listening();
        unsafe { let _ = CloseHandle(self.mutex); };
    }
}

/// Probe the mutex/pipe and decide what this process should do.
///
/// Never fails startup and never waits beyond the forward timeout: a stale or missing
/// mutex/pipe degrades to [`InstanceMode::Secondary`].
pub fn start(argv: &[String], link_present: bool) -> (InstanceMode, Option<InstanceGuard>) {
    let identity = instance_identity();
    let pipe = pipe_name(&identity);
    let mutex = mutex_name(&identity);
    let Some((handle, already_running)) = create_mutex(&mutex) else {
        return (InstanceMode::Secondary, None);
    };
    let forwarded = already_running
        && link_present
        && forward_argv(&pipe, argv, PIPE_CONNECT_TIMEOUT_MS).is_ok();
    let mode = decide_mode(!already_running, link_present, forwarded);
    if mode == InstanceMode::Primary {
        (
            mode,
            Some(InstanceGuard {
                mutex: handle,
                pipe_name: pipe,
                listener: None,
            }),
        )
    } else {
        // Not ours: the primary keeps the object alive through its own handle.
        unsafe { let _ = CloseHandle(handle); };
        (mode, None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn argvs() -> Vec<Vec<String>> {
        vec![
            vec![],
            vec![r"C:\ojbs\bin\ojbs-launch-gui.exe".to_string()],
            vec![
                r"C:\ojbs\bin\ojbs-launch-gui.exe".to_string(),
                "--hidden".to_string(),
                "ojbs://play?server=mc.example.net:25566".to_string(),
            ],
            vec![
                "exe".to_string(),
                "sp ace".to_string(),
                "ünïcode".to_string(),
                String::new(),
                "ojbs://launch?profile=My%20Profile".to_string(),
            ],
        ]
    }

    #[test]
    fn names_are_per_user_and_sanitized() {
        let sid = "S-1-5-21-1111-2222-3333-1001";
        assert_eq!(
            pipe_name(sid),
            r"\\.\pipe\ojbs-launcher-S-1-5-21-1111-2222-3333-1001"
        );
        assert_eq!(
            mutex_name(sid),
            r"Local\ojbs-launcher-S-1-5-21-1111-2222-3333-1001"
        );
        assert!(mutex_name(sid).starts_with(r"Local\"), "session-local only");
        // Separators and other object-name metacharacters never reach the name.
        assert_eq!(
            pipe_name(r"S-1-5\evil/name space"),
            r"\\.\pipe\ojbs-launcher-S-1-5evilnamespace"
        );
        assert_eq!(pipe_name(""), r"\\.\pipe\ojbs-launcher-default");
        assert_eq!(mutex_name("///"), r"Local\ojbs-launcher-default");
        assert_ne!(pipe_name("S-1-5-21-1"), pipe_name("S-1-5-21-2"));
    }

    #[test]
    fn argv_round_trips() {
        for argv in argvs() {
            let encoded = encode_argv(&argv).unwrap();
            assert!(encoded.len() <= MAX_FORWARD_BYTES);
            assert_eq!(decode_argv(&encoded).unwrap(), argv);
        }
        let unicode = vec!["exe".to_string(), "✓ ünïcode".to_string()];
        let encoded = encode_argv(&unicode).unwrap();
        assert_eq!(decode_argv(&encoded).unwrap(), unicode);
    }

    #[test]
    fn message_cap_is_enforced_on_encode_and_decode() {
        let fits = vec!["x".repeat(MAX_FORWARD_BYTES - FORWARD_MAGIC.len() - 4)];
        assert!(encode_argv(&fits).is_ok(), "exactly at the cap is allowed");

        let too_big = vec!["x".repeat(MAX_FORWARD_BYTES)];
        match encode_argv(&too_big) {
            Err(ForwardError::TooLarge { max, .. }) => assert_eq!(max, MAX_FORWARD_BYTES),
            other => panic!("expected TooLarge, got {other:?}"),
        }

        let oversize = vec![0u8; MAX_FORWARD_BYTES + 1];
        assert!(matches!(
            decode_argv(&oversize),
            Err(ForwardError::TooLarge { .. })
        ));
    }

    #[test]
    fn decode_rejects_malformed_messages() {
        let encoded = encode_argv(&["exe".to_string(), "ojbs://play?server=a.example".to_string()])
            .unwrap();

        assert_eq!(decode_argv(b"").unwrap_err(), ForwardError::BadMagic);
        assert_eq!(decode_argv(b"nope").unwrap_err(), ForwardError::BadMagic);
        let mut bad_magic = encoded.clone();
        bad_magic[0] = b'X';
        assert_eq!(decode_argv(&bad_magic).unwrap_err(), ForwardError::BadMagic);

        let mut truncated = encoded.clone();
        truncated.pop();
        assert!(matches!(
            decode_argv(&truncated),
            Err(ForwardError::Truncated { .. })
        ));

        let mut trailing = encoded.clone();
        trailing.push(0);
        assert!(matches!(
            decode_argv(&trailing),
            Err(ForwardError::Truncated { .. })
        ));

        let mut invalid_utf8 = FORWARD_MAGIC.to_vec();
        invalid_utf8.extend_from_slice(&1u32.to_le_bytes());
        invalid_utf8.push(0xFF);
        assert_eq!(
            decode_argv(&invalid_utf8).unwrap_err(),
            ForwardError::InvalidUtf8
        );

        assert_eq!(
            encode_argv(&["a\0b".to_string()]).unwrap_err(),
            ForwardError::ArgContainsNul
        );
    }

    #[test]
    fn forwarded_link_extracts_first_link() {
        let argv = vec![
            r"C:\ojbs\bin\ojbs-launch-gui.exe".to_string(),
            "--flag".to_string(),
            "OJBS://play?server=mc.example.net:25566".to_string(),
            "ojbs://launch?profile=Main".to_string(),
        ];
        let message = encode_argv(&argv).unwrap();
        assert_eq!(
            forwarded_link(&message),
            Some("OJBS://play?server=mc.example.net:25566".to_string())
        );

        let no_link = encode_argv(&["exe".to_string(), "--flag".to_string()]).unwrap();
        assert_eq!(forwarded_link(&no_link), None);

        let empty = encode_argv(&[]).unwrap();
        assert_eq!(forwarded_link(&empty), None);

        // Garbage never panics and never yields a link.
        assert_eq!(forwarded_link(b"garbage"), None);
        assert_eq!(forwarded_link(&[0u8; 64]), None);
    }

    #[test]
    fn decide_mode_covers_every_outcome() {
        assert_eq!(decide_mode(true, false, false), InstanceMode::Primary);
        assert_eq!(decide_mode(true, true, true), InstanceMode::Primary);
        assert_eq!(decide_mode(false, true, true), InstanceMode::Forwarded);
        assert_eq!(decide_mode(false, true, false), InstanceMode::Secondary);
        assert_eq!(decide_mode(false, false, false), InstanceMode::Secondary);
        assert_eq!(decide_mode(false, false, true), InstanceMode::Secondary);
    }
}
