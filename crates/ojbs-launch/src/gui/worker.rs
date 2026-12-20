//! Launch worker: account resolution, `build_plan`, JVM spawn with piped stdio, live log
//! streaming and log-file tee.
//!
//! The worker owns everything off the UI thread: one [`LaunchJob`] goes in, [`WorkerEvent`]s
//! come out over a bounded `std::sync::mpsc` channel, and every send posts `WM_APP_WAKE` to the
//! window (coalesced through `pending_wake` so a chatty game log cannot flood the message
//! queue). The game log file is the source of truth: when the UI falls behind, log-line events
//! are dropped instead of growing the queue, and one pipe line is capped at
//! [`MAX_GAME_LOG_LINE_BYTES`].
//!
//! Threading contract:
//! - Worker thread: resolves the account, runs `build_plan`, spawns the JVM, then polls
//!   `Child::try_wait` every 100 ms and kills the child when `cancel` is set.
//! - Two reader threads (stdout / stderr): decode lines lossily, tee into `game-*.log`, emit
//!   [`WorkerEvent::GameLine`].
//! - Cancellation is the only shared mutable state besides the channel: `Arc<AtomicBool>`.
//!   `build_plan` cannot be aborted mid-HTTP (documented v1 limitation); the flag is checked in
//!   the log callback, between stages and before spawn.
//!
//! File layout: launcher lines go to `<logs_dir>/launcher-YYYYMMDD-HHMMSS.log`; game output goes
//! to `<logs_dir>/game-YYYYMMDD-HHMMSS.log`. Nothing is ever written under `.lunarclient`.

use std::fs::{self, File, OpenOptions};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, SyncSender, TrySendError};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

use super::config::{ConfigPaths, GuiConfig, JavaConfig};
use super::launch_options::{resolve_launch_options, version_game_dir};
use super::servers::{self, ServerStatus};
use super::win32::WM_APP_WAKE;
use crate::accounts_flow;
use crate::launch::{
    apply_pause_override, build_plan, display_refresh_hz, ensure_lunar_defaults_with_overrides,
    merge_jvm_args, options_mode_from_jvm_args, Account, JvmPlanContext, JvmTuning, LaunchPlan,
    LaunchRequest, LowLatencySettings, OptionsMode,
};

/// Default agent DLL looked up next to the launcher executable when `java.agentDll` is empty.
pub const DEFAULT_AGENT_DLL: &str = "ojbs_agent.dll";

/// `CREATE_NO_WINDOW` — the game JVM must not pop a console window.
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// How often the waiter polls `Child::try_wait` (also bounds Stop latency).
const WAIT_POLL: Duration = Duration::from_millis(100);

/// Longest game-log line kept from one pipe. A process that writes megabytes without a
/// newline must not grow the reader buffer (and the UI line) without bound; the remainder of
/// the line is discarded and the kept prefix is marked `[truncated]`.
const MAX_GAME_LOG_LINE_BYTES: usize = 32 * 1024;

/// Most worker events queued for the UI. Log lines are dropped when the UI falls behind (the
/// log files have them); control events block briefly instead of being lost.
const MAX_QUEUED_WORKER_EVENTS: usize = 1024;

/// Cap for one teed game log file. Past it the tee stops after one note and the UI stream
/// continues, so a multi-day session cannot fill the disk with a single log.
const MAX_GAME_LOG_BYTES: u64 = 64 * 1024 * 1024;

/// Suffix of a kept prefix from an overlong pipe line.
const TRUNCATED_MARK: &str = " … [truncated]";

/// Launch stages, in pipeline order (report §4.6).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stage {
    Account,
    Libraries,
    Natives,
    Assets,
    Java,
    Plan,
    Spawn,
}

impl Stage {
    pub fn label(self) -> &'static str {
        match self {
            Stage::Account => "Account",
            Stage::Libraries => "Libraries",
            Stage::Natives => "Natives",
            Stage::Assets => "Assets",
            Stage::Java => "Java",
            Stage::Plan => "Plan",
            Stage::Spawn => "Spawn",
        }
    }
}

/// Which pipe a game line came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stream {
    Stdout,
    Stderr,
}

/// Events sent from the worker, reader threads and waiter to the UI thread.
#[derive(Debug, Clone, PartialEq)]
pub enum WorkerEvent {
    Stage(Stage),
    /// Timestamped launcher line: log view + launcher log file.
    Log(String),
    /// Determinate progress (asset objects checked).
    Progress { done: u64, total: u64 },
    Spawned { pid: u32, java: String },
    GameLine { stream: Stream, line: String },
    Exited { code: Option<i32>, secs: f32 },
    Failed { stage: Stage, message: String },
    /// Cancelled before the JVM was spawned; no process exists.
    Cancelled { stage: Stage },
}

/// Everything the worker needs to resolve the account and build the launch request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LaunchJob {
    pub config: GuiConfig,
    pub paths: ConfigPaths,
    /// `.minecraft` root (defaults to `%APPDATA%\.minecraft`).
    pub mc_root: PathBuf,
    /// `accounts.json` path (normally `<paths.lunar_dir>/settings/game/accounts.json`).
    pub accounts_path: PathBuf,
    /// Directory holding `ojbs-launch-gui.exe`, searched for the default agent DLL.
    pub exe_dir: Option<PathBuf>,
    /// Auto-refresh Lunar tokens before launch (GUI always does; tests disable it).
    pub refresh_tokens: bool,
    /// Lunar's `allocatedMemory` (read-only default when `memoryMb` is empty).
    pub lunar_memory_mb: Option<u32>,
    /// Extra game args appended after the manifest args (quickplay `--server/--port` on Day 4).
    pub extra_game_args: Vec<String>,
}

impl LaunchJob {
    pub fn from_config(config: GuiConfig, paths: ConfigPaths, exe_dir: Option<PathBuf>) -> Self {
        let accounts_path = ojbs_accounts::lunar::accounts_path(&paths.lunar_dir);
        Self {
            config,
            paths,
            mc_root: default_mc_root(),
            accounts_path,
            exe_dir,
            refresh_tokens: true,
            lunar_memory_mb: None,
            extra_game_args: Vec::new(),
        }
    }
}

/// `%APPDATA%\.minecraft` (falls back to `.minecraft` in the current directory).
pub fn default_mc_root() -> PathBuf {
    match std::env::var("APPDATA") {
        Ok(appdata) if !appdata.trim().is_empty() => PathBuf::from(appdata).join(".minecraft"),
        _ => PathBuf::from(".minecraft"),
    }
}

// ---------------------------------------------------------------------------
// Config -> LaunchRequest mapping
// ---------------------------------------------------------------------------

/// Trim extra JVM args and drop blank lines (one argument per line in the Settings UI).
pub fn clean_extra_args(raw: &[String]) -> Vec<String> {
    raw.iter()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect()
}

/// `assetsMode` → optional asset root override.
///
/// - `default` / empty: `None` (use `<mc_root>/assets`).
/// - `lunar` / `lunar-shared`: `<lunar_dir>/shared/assets` when it looks complete (has an index
///   JSON and an `objects` directory); otherwise `None`.
/// - `custom:<dir>`: `<dir>` when it exists.
pub fn resolve_assets_dir(mode: &str, lunar_dir: &Path) -> Option<PathBuf> {
    let mode = mode.trim();
    if mode.is_empty() || mode.eq_ignore_ascii_case("default") {
        return None;
    }
    if mode.eq_ignore_ascii_case("lunar") || mode.eq_ignore_ascii_case("lunar-shared") {
        let dir = lunar_dir.join("shared").join("assets");
        return lunar_assets_complete(&dir).then_some(dir);
    }
    if let Some(rest) = mode.strip_prefix("custom:") {
        let dir = PathBuf::from(rest.trim());
        return dir.is_dir().then_some(dir);
    }
    None
}

fn lunar_assets_complete(dir: &Path) -> bool {
    if !dir.join("objects").is_dir() {
        return false;
    }
    let Ok(entries) = fs::read_dir(dir.join("indexes")) else {
        return false;
    };
    entries.flatten().any(|e| {
        e.path()
            .extension()
            .and_then(|x| x.to_str())
            .map_or(false, |ext| ext.eq_ignore_ascii_case("json"))
    })
}

/// Agent path/options from `java.*` settings. An explicit `agentDll` is passed through even if
/// missing so `build_plan` reports `agent DLL not found: <path>`; an empty one auto-detects
/// [`DEFAULT_AGENT_DLL`] next to the executable.
pub fn resolve_agent(cfg: &JavaConfig, exe_dir: Option<&Path>) -> (Option<PathBuf>, Option<String>) {
    if !cfg.agent_enabled {
        return (None, None);
    }
    let explicit = cfg.agent_dll.trim();
    let path = if !explicit.is_empty() {
        Some(PathBuf::from(explicit))
    } else {
        exe_dir
            .map(|dir| dir.join(DEFAULT_AGENT_DLL))
            .filter(|p| p.is_file())
    };
    let Some(path) = path else {
        return (None, None);
    };
    let options = cfg.agent_options.trim();
    let options = if options.is_empty() {
        None
    } else {
        Some(options.to_string())
    };
    (Some(path), options)
}

/// Java major of the configured executable, when it is a real file. The JDK
/// `release` file is read first, so a made-up test path never spawns a process.
fn configured_java_major(cfg: &GuiConfig) -> Option<u32> {
    let raw = cfg.java.path.trim();
    if raw.is_empty() {
        return None;
    }
    let path = Path::new(raw);
    path.is_file()
        .then(|| crate::jre::java_major(path))
        .flatten()
}

/// Map `GuiConfig` onto `LaunchRequest` (report §4.7).
pub fn request_from_config(
    cfg: &GuiConfig,
    mc_root: &Path,
    lunar_dir: &Path,
    exe_dir: Option<&Path>,
    account: Account,
    lunar_memory_mb: Option<u32>,
) -> LaunchRequest {
    let assets_dir = resolve_assets_dir(&cfg.assets_mode, lunar_dir);
    request_with_assets(cfg, mc_root, exe_dir, assets_dir, account, lunar_memory_mb)
}

fn request_with_assets(
    cfg: &GuiConfig,
    mc_root: &Path,
    exe_dir: Option<&Path>,
    assets_dir: Option<PathBuf>,
    account: Account,
    lunar_memory_mb: Option<u32>,
) -> LaunchRequest {
    let version_id = {
        let v = cfg.version_id.trim();
        if v.is_empty() {
            "1.8.9".to_string()
        } else {
            v.to_string()
        }
    };
    let game_dir = {
        let raw = cfg.game_dir.trim();
        if raw.is_empty() {
            mc_root.to_path_buf()
        } else {
            PathBuf::from(raw)
        }
    };
    // Version isolation only changes the working directory; with the flag off the game
    // keeps sharing one instance folder exactly as before.
    let game_dir = version_game_dir(&game_dir, &version_id, cfg.isolate_versions);
    let java = {
        let raw = cfg.java.path.trim();
        if raw.is_empty() {
            None
        } else {
            Some(PathBuf::from(raw))
        }
    };
    let (agent_path, agent_options) = resolve_agent(&cfg.java, exe_dir);
    let options = resolve_launch_options(
        cfg,
        cfg.profile_overrides.get(cfg.profile_name.trim()),
        lunar_memory_mb,
    );
    let xmx = options.xmx();
    let mut extra_jvm_args = clean_extra_args(&cfg.java.extra_args);
    extra_jvm_args.extend(options.extra_jvm_args.iter().cloned());
    // The low-latency preset and the opt-in JVM tuning ride on the extra args. User
    // flags are already in the list, so merge keeps theirs and adds each ours once.
    let latency = LowLatencySettings::from(&cfg.low_latency);
    let tuning = JvmTuning::from(&cfg.jvm_tuning);
    let logs_dir = game_dir.join("logs");
    // A user -Xms wins: the -Xms/-Xmx pre-touch pair is dropped instead of duplicated.
    let tuning_xmx =
        (!extra_jvm_args.iter().any(|arg| arg.starts_with("-Xms"))).then_some(xmx.as_str());
    let ctx = JvmPlanContext {
        java_major: configured_java_major(cfg),
        xmx: tuning_xmx,
        logs_dir: Some(logs_dir.as_path()),
        refresh_hz: display_refresh_hz(),
        cores: std::thread::available_parallelism()
            .map(|n| n.get() as u32)
            .unwrap_or(1),
    };
    merge_jvm_args(&mut extra_jvm_args, latency.jvm_args_with(&tuning, &ctx));
    if latency.enabled {
        // An explicit pause target also replaces a user-supplied preset default of 20.
        apply_pause_override(&mut extra_jvm_args, tuning.max_gc_pause_millis);
    }
    LaunchRequest {
        version_id,
        mc_root: mc_root.to_path_buf(),
        game_dir,
        assets_dir,
        java,
        account,
        xmx,
        extra_jvm_args,
        agent_path,
        agent_options,
        auto_download_java: cfg.java.auto_download,
        width: options.width,
        height: options.height,
        fullscreen: options.fullscreen,
    }
}

/// Options mode for one launch. `-Dojbs.optionsWrite=off` is the GUI form of the CLI's
/// `--no-options-write` and turns the options step off; every other value (or none) fills
/// the Lunar defaults plus the persisted OptiFine overrides. `seed`/`reset` are left to
/// `build_plan`, which already applies the property without the GUI overrides.
pub fn launch_options_mode(extra_jvm_args: &[String]) -> OptionsMode {
    if options_mode_from_jvm_args(extra_jvm_args) == Some(OptionsMode::Off) {
        OptionsMode::Off
    } else {
        OptionsMode::Fill
    }
}

/// Write `options.txt` / `optionsof.txt` for one launch with the persisted OptiFine
/// toggles merged over the Lunar defaults, logging every plan line. `OptionsMode::Off`
/// (`--no-options-write`) writes nothing and logs the one line saying so.
pub fn apply_launch_options(
    cfg: &GuiConfig,
    game_dir: &Path,
    mode: OptionsMode,
    log: &mut dyn FnMut(&str),
) -> Result<(), String> {
    ensure_lunar_defaults_with_overrides(game_dir, mode, &cfg.optifine.option_overrides(), log)
        .map(|_| ())
        .map_err(|error| error.to_string())
}

// ---------------------------------------------------------------------------
// Log-line progress parsing
// ---------------------------------------------------------------------------

/// What one launcher log line says about stage and determinate progress.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct LogEffects {
    pub stage: Option<Stage>,
    pub progress: Option<(u64, u64)>,
}

/// Parse a known `build_plan` / worker log line. Accepts an optional leading `[HH:MM:SS] `
/// clock prefix so the UI can run the same parser over timestamped `Log` events.
pub fn parse_log_line(line: &str) -> LogEffects {
    let line = strip_clock_prefix(line.trim());
    if line.starts_with("libraries:") {
        return LogEffects {
            stage: Some(Stage::Libraries),
            progress: None,
        };
    }
    if line.starts_with("natives:") {
        return LogEffects {
            stage: Some(Stage::Natives),
            progress: None,
        };
    }
    if let Some(rest) = line.strip_prefix("assets:") {
        let rest = rest.trim();
        if let Some(after_index) = rest.strip_prefix("index ") {
            let progress = parse_index_total(after_index)
                .filter(|total| *total > 0)
                .map(|total| (0, total));
            return LogEffects {
                stage: Some(Stage::Assets),
                progress,
            };
        }
        return LogEffects {
            stage: Some(Stage::Assets),
            progress: parse_checked_progress(rest),
        };
    }
    if line.starts_with("java:") {
        return LogEffects {
            stage: Some(Stage::Java),
            progress: None,
        };
    }
    if let Some(rest) = line.strip_prefix("runtime:") {
        // "runtime: 3/120 entries, 2 files downloaded" (JRE install); header line has no counts.
        return LogEffects {
            stage: Some(Stage::Java),
            progress: parse_entries_progress(rest.trim()),
        };
    }
    if line.starts_with("account:") {
        return LogEffects {
            stage: Some(Stage::Account),
            progress: None,
        };
    }
    if line.starts_with("plan:") {
        return LogEffects {
            stage: Some(Stage::Plan),
            progress: None,
        };
    }
    if line.starts_with("spawn:") {
        return LogEffects {
            stage: Some(Stage::Spawn),
            progress: None,
        };
    }
    LogEffects::default()
}

fn strip_clock_prefix(line: &str) -> &str {
    if let Some(rest) = line.strip_prefix('[') {
        if let Some(end) = rest.find("] ") {
            let inside = &rest[..end];
            let bytes = inside.as_bytes();
            let is_clock = bytes.len() == 8
                && bytes.iter().enumerate().all(|(i, b)| {
                    if i == 2 || i == 5 {
                        *b == b':'
                    } else {
                        b.is_ascii_digit()
                    }
                });
            if is_clock {
                return &rest[end + 2..];
            }
        }
    }
    line
}

fn parse_index_total(rest: &str) -> Option<u64> {
    // "1.8 (1234 objects) at C:\..."
    let open = rest.find('(')?;
    let inside = &rest[open + 1..];
    let end = inside.find(" objects)")?;
    inside[..end].trim().parse::<u64>().ok()
}

fn parse_checked_progress(rest: &str) -> Option<(u64, u64)> {
    // "250/1234 checked, 7 downloaded"
    let (done, total, tail) = parse_ratio(rest)?;
    if !tail.starts_with("checked") {
        return None;
    }
    Some((done, total))
}

fn parse_entries_progress(rest: &str) -> Option<(u64, u64)> {
    // "3/120 entries, 2 files downloaded"
    let (done, total, tail) = parse_ratio(rest)?;
    if !tail.starts_with("entries") {
        return None;
    }
    Some((done, total))
}

/// Parse a leading `done/total` pair, returning the pair and the trimmed remainder.
fn parse_ratio(rest: &str) -> Option<(u64, u64, &str)> {
    let (done_str, after_slash) = rest.split_once('/')?;
    let done: u64 = done_str.trim().parse().ok()?;
    let after = after_slash.trim_start();
    let digits = after.bytes().take_while(|b| b.is_ascii_digit()).count();
    if digits == 0 {
        return None;
    }
    let total: u64 = after[..digits].parse().ok()?;
    if total == 0 {
        return None;
    }
    Some((done, total, after[digits..].trim_start()))
}

// ---------------------------------------------------------------------------
// Timestamps and log paths
// ---------------------------------------------------------------------------

pub fn unix_secs_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// UTC civil date/time from Unix seconds (Howard Hinnant's `civil_from_days`).
pub fn utc_parts(unix: u64) -> (i32, u32, u32, u32, u32, u32) {
    let days = (unix / 86_400) as i64;
    let secs = (unix % 86_400) as u32;
    let (hour, minute, second) = (secs / 3600, (secs % 3600) / 60, secs % 60);
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let year = if month <= 2 { y + 1 } else { y } as i32;
    (year, month, day, hour, minute, second)
}

/// Filename-safe UTC stamp: `YYYYMMDD-HHMMSS` (digits and one dash only).
pub fn file_stamp(unix: u64) -> String {
    let (y, m, d, h, mi, s) = utc_parts(unix);
    format!("{y:04}{m:02}{d:02}-{h:02}{mi:02}{s:02}")
}

/// Log-line clock: `HH:MM:SS` (UTC).
pub fn clock_stamp(unix: u64) -> String {
    let (_, _, _, h, mi, s) = utc_parts(unix);
    format!("{h:02}:{mi:02}:{s:02}")
}

/// `(launcher log, game log)` paths for one launch stamped at `now_unix`.
pub fn log_paths(logs_dir: &Path, now_unix: u64) -> (PathBuf, PathBuf) {
    let stamp = file_stamp(now_unix);
    (
        logs_dir.join(format!("launcher-{stamp}.log")),
        logs_dir.join(format!("game-{stamp}.log")),
    )
}

// ---------------------------------------------------------------------------
// Worker plumbing
// ---------------------------------------------------------------------------

/// Handle owned by the UI. Drop detaches the thread; call [`WorkerHandle::join`] after the
/// terminal event to reclaim it.
pub struct WorkerHandle {
    pub rx: Receiver<WorkerEvent>,
    pub cancel: Arc<AtomicBool>,
    /// Coalescing flag for `WM_APP_WAKE`: true while a wake post is outstanding.
    pub pending_wake: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl WorkerHandle {
    pub fn is_finished(&self) -> bool {
        self.thread.as_ref().map_or(true, |t| t.is_finished())
    }

    pub fn join(&mut self) {
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

/// Raw `isize` keeps the waker `Send` regardless of `HWND`'s marker impls.
#[derive(Clone)]
struct Waker {
    hwnd: Option<isize>,
    pending: Arc<AtomicBool>,
}

impl Waker {
    fn send(&self, tx: &SyncSender<WorkerEvent>, ev: WorkerEvent) {
        match tx.try_send(ev) {
            Ok(()) | Err(TrySendError::Disconnected(_)) => {}
            Err(TrySendError::Full(ev)) => match ev {
                // Droppable: the line is already in the log file and the UI only renders it.
                WorkerEvent::GameLine { .. } | WorkerEvent::Log(_) | WorkerEvent::Progress { .. } => {}
                // Never dropped: stage/terminal events are rare and drive the UI state machine.
                other => {
                    let _ = tx.send(other);
                }
            },
        }
        if !self.pending.swap(true, Ordering::AcqRel) {
            if let Some(raw) = self.hwnd {
                unsafe {
                    let _ = PostMessageW(HWND(raw as *mut std::ffi::c_void), WM_APP_WAKE, WPARAM(0), LPARAM(0));
                }
            }
        }
    }
}

struct LogFile {
    file: Option<File>,
    open_error: Option<String>,
}

impl LogFile {
    fn create(path: &Path) -> Self {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                let _ = fs::create_dir_all(parent);
            }
        }
        match OpenOptions::new().create(true).append(true).open(path) {
            Ok(file) => Self {
                file: Some(file),
                open_error: None,
            },
            Err(e) => Self {
                file: None,
                open_error: Some(e.to_string()),
            },
        }
    }

    fn write_line(&mut self, line: &str) {
        if let Some(file) = self.file.as_mut() {
            let _ = writeln!(file, "{line}");
            let _ = file.flush();
        }
    }
}

struct Ctx {
    tx: SyncSender<WorkerEvent>,
    waker: Waker,
    cancel: Arc<AtomicBool>,
    launcher: LogFile,
    launcher_path: PathBuf,
    current_stage: Stage,
    cancel_logged: bool,
}

impl Ctx {
    fn new(tx: SyncSender<WorkerEvent>, waker: Waker, cancel: Arc<AtomicBool>, launcher_path: PathBuf) -> Self {
        let launcher = LogFile::create(&launcher_path);
        Self {
            tx,
            waker,
            cancel,
            launcher,
            launcher_path,
            current_stage: Stage::Account,
            cancel_logged: false,
        }
    }

    fn emit(&self, ev: WorkerEvent) {
        self.waker.send(&self.tx, ev);
    }

    fn log(&mut self, message: &str) {
        let line = format!("[{}] {}", clock_stamp(unix_secs_now()), message);
        self.launcher.write_line(&line);
        self.emit(WorkerEvent::Log(line));
    }

    fn set_stage(&mut self, stage: Stage) {
        self.current_stage = stage;
        self.emit(WorkerEvent::Stage(stage));
    }

    fn cancelled(&self) -> bool {
        self.cancel.load(Ordering::SeqCst)
    }

    fn cancelled_exit(&mut self, stage: Stage) {
        self.log(&format!("cancel: launch cancelled during {}", stage.label()));
        self.emit(WorkerEvent::Cancelled { stage });
    }
}

/// Start one launch on a dedicated worker thread. Only one worker should exist at a time.
pub fn start_launch(hwnd: HWND, job: LaunchJob) -> WorkerHandle {
    let (tx, rx) = mpsc::sync_channel(MAX_QUEUED_WORKER_EVENTS);
    let cancel = Arc::new(AtomicBool::new(false));
    let pending_wake = Arc::new(AtomicBool::new(false));
    let tx_err = tx.clone();
    let cancel_thread = cancel.clone();
    let pending_thread = pending_wake.clone();
    let hwnd_raw = hwnd.0 as isize;
    let thread = thread::Builder::new()
        .name("ojbs-launch-worker".to_string())
        .spawn(move || run_job(job, tx, cancel_thread, Some(hwnd_raw), pending_thread))
        .ok();
    if thread.is_none() {
        let _ = tx_err.send(WorkerEvent::Failed {
            stage: Stage::Account,
            message: "could not start launch worker thread".to_string(),
        });
    }
    WorkerHandle {
        rx,
        cancel,
        pending_wake,
        thread,
    }
}

/// Worker entry (also called synchronously by tests with `hwnd = None`).
pub(crate) fn run_job(
    job: LaunchJob,
    tx: SyncSender<WorkerEvent>,
    cancel: Arc<AtomicBool>,
    hwnd: Option<isize>,
    pending_wake: Arc<AtomicBool>,
) {
    let waker = Waker {
        hwnd,
        pending: pending_wake,
    };
    let now = unix_secs_now();
    let (launcher_log_path, game_log_path) = log_paths(&job.paths.logs_dir, now);
    let mut ctx = Ctx::new(tx, waker, cancel, launcher_log_path);
    if let Some(err) = ctx.launcher.open_error.clone() {
        let path = ctx.launcher_path.display().to_string();
        ctx.log(&format!("warning: could not open launcher log {path}: {err}"));
    }
    ctx.log(&format!("launcher log: {}", ctx.launcher_path.display()));
    let cfg = job.config.clone();
    let job_options = resolve_launch_options(
        &cfg,
        cfg.profile_overrides.get(cfg.profile_name.trim()),
        job.lunar_memory_mb,
    );
    ctx.log(&format!(
        "job: version {} profile \"{}\" heap {} MB account mode {}",
        cfg.version_id.trim(),
        cfg.profile_name.trim(),
        job_options.memory_mb,
        {
            let m = cfg.account.mode.trim();
            if m.is_empty() {
                "lunar"
            } else {
                m
            }
        }
    ));

    // ---- Stage: Account ---------------------------------------------------
    ctx.set_stage(Stage::Account);
    ctx.log(&format!(
        "account: resolving ({}; lunar store: {})",
        {
            let m = cfg.account.mode.trim();
            if m.is_empty() {
                "lunar"
            } else {
                m
            }
        },
        job.accounts_path.display()
    ));
    let resolved = {
        let mut account_log = |line: &str| ctx.log(line);
        accounts_flow::resolve_gui_account(
            &cfg.account.mode,
            &cfg.account.query,
            &cfg.account.offline_name,
            &job.accounts_path,
            job.refresh_tokens,
            &mut account_log,
        )
    };
    let resolved = match resolved {
        Ok(resolved) => resolved,
        Err(message) => {
            ctx.log(&format!("error: Account: {message}"));
            ctx.emit(WorkerEvent::Failed {
                stage: Stage::Account,
                message,
            });
            return;
        }
    };
    ctx.log(&format!("account: {} ({})", resolved.display, resolved.source.label()));
    if ctx.cancelled() {
        ctx.cancelled_exit(Stage::Account);
        return;
    }

    // ---- Stage: Libraries (plan build) -----------------------------------
    ctx.set_stage(Stage::Libraries);
    let assets_mode = cfg.assets_mode.trim();
    let assets_dir = resolve_assets_dir(assets_mode, &job.paths.lunar_dir);
    if assets_dir.is_none()
        && (assets_mode.eq_ignore_ascii_case("lunar") || assets_mode.eq_ignore_ascii_case("lunar-shared"))
    {
        let missing = job.paths.lunar_dir.join("shared").join("assets");
        ctx.log(&format!(
            "warning: Lunar shared assets not complete at {}; using default assets",
            missing.display()
        ));
    }
    let request = request_with_assets(
        &cfg,
        &job.mc_root,
        job.exe_dir.as_deref(),
        assets_dir,
        resolved.account,
        job.lunar_memory_mb,
    );
    ctx.log(&format!(
        "request: version {}  heap {}  gameDir {}  mcRoot {}  assets {}",
        request.version_id,
        request.xmx,
        request.game_dir.display(),
        request.mc_root.display(),
        request
            .assets_dir
            .as_ref()
            .map(|p| p.display().to_string())
            .unwrap_or_else(|| "<mc_root>/assets".to_string())
    ));
    if !request.extra_jvm_args.is_empty() {
        ctx.log(&format!("request: {} extra JVM args", request.extra_jvm_args.len()));
    }
    // Lunar/OptiFine option defaults land before the game starts. `off`
    // (`--no-options-write` in property form) writes nothing; `build_plan` below
    // still applies seed/reset from the same property without the GUI overrides.
    {
        let options_mode = launch_options_mode(&request.extra_jvm_args);
        let mut options_log = |line: &str| ctx.log(line);
        if let Err(error) = apply_launch_options(&cfg, &request.game_dir, options_mode, &mut options_log) {
            ctx.log(&format!("warning: options: {error}"));
        }
    }

    let plan_result = {
        let mut build_log = |line: &str| {
            if ctx.cancelled() && !ctx.cancel_logged {
                ctx.cancel_logged = true;
                ctx.log("cancel: stop requested — aborting after the current step");
            }
            let effects = parse_log_line(line);
            ctx.log(line);
            if let Some(stage) = effects.stage {
                if stage != ctx.current_stage {
                    ctx.set_stage(stage);
                }
            }
            if let Some((done, total)) = effects.progress {
                ctx.emit(WorkerEvent::Progress {
                    done,
                    total,
                });
            }
        };
        build_plan(&request, &mut build_log)
    };
    let plan = match plan_result {
        Ok(plan) => plan,
        Err(e) => {
            if ctx.cancelled() {
                let stage = ctx.current_stage;
                ctx.cancelled_exit(stage);
            } else {
                let stage = ctx.current_stage;
                let message = e.to_string();
                ctx.log(&format!("error: {}: {message}", stage.label()));
                ctx.emit(WorkerEvent::Failed { stage, message });
            }
            return;
        }
    };
    if ctx.cancelled() {
        let stage = ctx.current_stage;
        ctx.cancelled_exit(stage);
        return;
    }

    // ---- Stage: Plan ------------------------------------------------------
    ctx.set_stage(Stage::Plan);
    ctx.log(&format!(
        "plan: {} classpath jars, {} libraries resolved ({} downloaded), {} natives files, {} assets ({} downloaded), java {}",
        plan.classpath.len(),
        plan.libraries_resolved,
        plan.libraries_downloaded,
        plan.natives_files,
        plan.assets_report.total,
        plan.assets_report.downloaded,
        plan.java.display()
    ));
    ctx.log(&format!(
        "plan: main {}  cwd {}",
        plan.main_class,
        plan.cwd.display()
    ));
    if ctx.cancelled() {
        ctx.cancelled_exit(Stage::Plan);
        return;
    }

    let mut plan = plan;
    if !job.extra_game_args.is_empty() {
        plan.args.extend(job.extra_game_args.iter().cloned());
        ctx.log(&format!(
            "quickplay: {} extra game args ({})",
            job.extra_game_args.len(),
            job.extra_game_args.join(" ")
        ));
    }

    // ---- Stage: Spawn -----------------------------------------------------
    ctx.set_stage(Stage::Spawn);
    ctx.log(&format!(
        "spawn: {} ({} args) in {}",
        plan.java.display(),
        plan.args.len(),
        plan.cwd.display()
    ));
    if ctx.cancelled() {
        ctx.cancelled_exit(Stage::Spawn);
        return;
    }

    run_spawned(&plan, &mut ctx, &game_log_path);
}

/// Spawn the JVM with piped stdout/stderr, pump both pipes and wait for exit (or Stop).
fn run_spawned(plan: &LaunchPlan, ctx: &mut Ctx, game_log_path: &Path) {
    let mut child = match spawn_piped(plan) {
        Ok(child) => child,
        Err(e) => {
            let message = format!("spawn: {e}");
            ctx.log(&format!("error: Spawn: {message}"));
            ctx.emit(WorkerEvent::Failed {
                stage: Stage::Spawn,
                message,
            });
            return;
        }
    };
    let pid = child.id();
    let java = plan.java.display().to_string();
    let spawned_at = Instant::now();
    ctx.emit(WorkerEvent::Spawned {
        pid,
        java: java.clone(),
    });
    let game_log = open_shared_game_log(game_log_path, ctx);
    ctx.log(&format!(
        "spawned: pid {pid} ({java}); game log {}",
        game_log_path.display()
    ));

    let mut readers: Vec<JoinHandle<()>> = Vec::new();
    if let Some(stdout) = child.stdout.take() {
        match spawn_reader(stdout, Stream::Stdout, ctx.tx.clone(), ctx.waker.clone(), game_log.clone()) {
            Some(h) => readers.push(h),
            None => ctx.log("warning: could not start stdout reader thread"),
        }
    }
    if let Some(stderr) = child.stderr.take() {
        match spawn_reader(stderr, Stream::Stderr, ctx.tx.clone(), ctx.waker.clone(), game_log.clone()) {
            Some(h) => readers.push(h),
            None => ctx.log("warning: could not start stderr reader thread"),
        }
    }

    let mut code: Option<i32> = None;
    let mut cancelled = false;
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                code = status.code();
                break;
            }
            Ok(None) => {
                if ctx.cancelled() {
                    cancelled = true;
                    ctx.log(&format!("stop: terminating game pid {pid}"));
                    let _ = child.kill();
                    match child.wait() {
                        Ok(status) => code = status.code(),
                        Err(e) => ctx.log(&format!("warning: waiting for killed pid {pid}: {e}")),
                    }
                    break;
                }
                thread::sleep(WAIT_POLL);
            }
            Err(e) => {
                ctx.log(&format!("error: waiting for game pid {pid}: {e}"));
                let _ = child.kill();
                let _ = child.wait();
                break;
            }
        }
    }
    // Pipes close when the child exits; joining readers flushes the final lines before Exited.
    for reader in readers {
        let _ = reader.join();
    }
    let secs = spawned_at.elapsed().as_secs_f32();
    if cancelled {
        ctx.log(&format!("stopped: pid {pid} terminated after {secs:.1}s"));
    } else {
        let code_text = match code {
            Some(c) => c.to_string(),
            None => "unknown".to_string(),
        };
        ctx.log(&format!(
            "exit: pid {pid} exited with {code_text} after {secs:.1}s"
        ));
    }
    ctx.emit(WorkerEvent::Exited { code, secs });
}

/// Choose the windowed JVM launcher next to `java`: `javaw.exe` (no console window, normal
/// LWJGL window creation). Falling back to `java.exe` keeps `CREATE_NO_WINDOW`, which has been
/// reported to hide LWJGL's window on Win11, so `javaw.exe` is strongly preferred whenever it
/// exists (it ships beside `java.exe` in every standard JRE/JDK).
pub fn windowed_java(java: &Path) -> (PathBuf, u32) {
    let sibling = java.with_file_name("javaw.exe");
    if sibling.is_file() {
        (sibling, 0)
    } else {
        (java.to_path_buf(), CREATE_NO_WINDOW)
    }
}

/// Spawn the planned JVM with no console window and piped stdout/stderr.
pub fn spawn_piped(plan: &LaunchPlan) -> Result<Child, String> {
    use std::os::windows::process::CommandExt;
    let (exe, flags) = windowed_java(&plan.java);
    let mut command = Command::new(&exe);
    command
        .args(&plan.args)
        .current_dir(&plan.cwd)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if flags != 0 {
        command.creation_flags(flags);
    }
    command.spawn().map_err(|e| e.to_string())
}

// ---------------------------------------------------------------------------
// Server ping worker
// ---------------------------------------------------------------------------

/// One finished server ping, tagged with the row it was started from.
#[derive(Debug, Clone)]
pub struct PingEvent {
    pub index: usize,
    /// Address the ping ran against (trimmed), so a row edited meanwhile can be ignored.
    pub address: String,
    pub port: u16,
    pub result: Result<ServerStatus, String>,
}

/// Handle for one background server ping. The UI drains `rx` on its pulse timer and joins
/// the thread once the channel disconnects.
pub struct PingHandle {
    pub rx: Receiver<PingEvent>,
    /// Row this ping was started from (kept so a dead channel can reset its cache slot).
    pub index: usize,
    pub address: String,
    pub port: u16,
    thread: Option<JoinHandle<()>>,
}

impl PingHandle {
    pub fn is_finished(&self) -> bool {
        self.thread.as_ref().map_or(true, JoinHandle::is_finished)
    }

    pub fn join(&mut self) {
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// Run one 1.8.9 status ping off the UI thread. `ping` is injected so tests stay offline;
/// the launcher passes [`servers::ping_server`] and the cache stores the event on the UI
/// thread.
pub fn start_ping<F>(index: usize, address: String, port: u16, ping: F) -> PingHandle
where
    F: FnOnce(&str, u16, Duration) -> Result<ServerStatus, String> + Send + 'static,
{
    let (tx, rx) = mpsc::channel();
    let handle_address = address.clone();
    let thread = thread::spawn(move || {
        let result = ping(&address, port, servers::PING_TIMEOUT);
        let _ = tx.send(PingEvent {
            index,
            address,
            port,
            result,
        });
    });
    PingHandle {
        rx,
        index,
        address: handle_address,
        port,
        thread: Some(thread),
    }
}

#[cfg(test)]
mod ping_worker_tests {
    use super::*;

    #[test]
    fn start_ping_runs_off_thread_and_reports_the_result() {
        let mut handle = start_ping(3, "mc.example.net".to_string(), 25566, |host, port, timeout| {
            assert_eq!(host, "mc.example.net");
            assert_eq!(port, 25566);
            assert_eq!(timeout, servers::PING_TIMEOUT);
            Ok(ServerStatus {
                version_name: "1.8.9".to_string(),
                protocol: 47,
                players_online: 2,
                players_max: 8,
                motd: "hi".to_string(),
                latency_ms: 12,
                ..Default::default()
            })
        });
        let event = handle
            .rx
            .recv_timeout(Duration::from_secs(5))
            .expect("ping event");
        assert_eq!(event.index, 3);
        assert_eq!(event.address, "mc.example.net");
        assert_eq!(event.port, 25566);
        assert_eq!(event.result.unwrap().players_online, 2);
        handle.join();
    }
}

#[cfg(test)]
mod windowed_java_tests {
    use super::*;

    #[test]
    fn prefers_javaw_sibling_and_falls_back_to_java() {
        let dir = std::env::temp_dir().join(format!("ojbs-javaw-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let java = dir.join("java.exe");
        fs::write(&java, b"stub").unwrap();

        let (exe, flags) = windowed_java(&java);
        assert_eq!(exe, java, "without javaw.exe, keep java.exe + CREATE_NO_WINDOW");
        assert_eq!(flags, CREATE_NO_WINDOW);

        let javaw = dir.join("javaw.exe");
        fs::write(&javaw, b"stub").unwrap();
        let (exe, flags) = windowed_java(&java);
        assert_eq!(exe, javaw, "javaw.exe preferred so LWJGL window is not hidden");
        assert_eq!(flags, 0);
        let _ = fs::remove_dir_all(&dir);
    }
}

/// Tee sink for one game log: an append-only file with a byte cap shared by both pipe readers,
/// so one noisy process cannot fill the disk with a single log.
struct GameLogSink {
    file: Option<File>,
    bytes: u64,
    cap: u64,
    cap_noted: bool,
}

impl GameLogSink {
    fn open(path: &Path) -> std::io::Result<Self> {
        let file = OpenOptions::new().create(true).append(true).open(path)?;
        let bytes = file.metadata().map(|meta| meta.len()).unwrap_or(0);
        Ok(Self {
            file: Some(file),
            bytes,
            cap: MAX_GAME_LOG_BYTES,
            cap_noted: false,
        })
    }

    fn disabled() -> Self {
        Self {
            file: None,
            bytes: 0,
            cap: MAX_GAME_LOG_BYTES,
            cap_noted: false,
        }
    }

    /// Append one line unless the file reached its cap; the cap note is written once.
    fn write_line(&mut self, line: &str) {
        let needed = line.len() as u64 + 1; // the newline writeln adds
        if self.bytes.saturating_add(needed) > self.cap {
            if let Some(file) = self.file.as_mut() {
                if !self.cap_noted {
                    let _ = writeln!(
                        file,
                        "… game log reached {} bytes; further lines are UI-only",
                        self.cap
                    );
                    let _ = file.flush();
                    self.cap_noted = true;
                }
                self.file = None;
            }
            return;
        }
        if let Some(file) = self.file.as_mut() {
            if writeln!(file, "{line}").is_ok() {
                self.bytes += needed;
                let _ = file.flush();
            }
        }
    }
}

fn open_shared_game_log(path: &Path, ctx: &mut Ctx) -> Arc<Mutex<GameLogSink>> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            let _ = fs::create_dir_all(parent);
        }
    }
    match GameLogSink::open(path) {
        Ok(sink) => Arc::new(Mutex::new(sink)),
        Err(e) => {
            ctx.log(&format!(
                "warning: could not open game log {}: {e}",
                path.display()
            ));
            Arc::new(Mutex::new(GameLogSink::disabled()))
        }
    }
}

/// Read one line into `buf`, keeping at most [`MAX_GAME_LOG_LINE_BYTES`] and discarding the
/// rest of an overlong line. Returns the kept byte count (0 at EOF) and whether it truncated.
fn read_capped_line<R: BufRead>(reader: &mut R, buf: &mut Vec<u8>) -> std::io::Result<(usize, bool)> {
    buf.clear();
    let mut truncated = false;
    loop {
        let room = MAX_GAME_LOG_LINE_BYTES - buf.len();
        // +1 so a line exactly at the cap plus its newline still fits, and one extra byte
        // proves the line is longer than the cap.
        let read = reader.by_ref().take(room as u64 + 1).read_until(b'\n', buf)?;
        if read == 0 || buf.last() == Some(&b'\n') {
            break;
        }
        if buf.len() > MAX_GAME_LOG_LINE_BYTES {
            buf.truncate(MAX_GAME_LOG_LINE_BYTES);
            truncated = true;
            // Drop the rest of the line in fixed-size chunks; it is never buffered.
            loop {
                let available = reader.fill_buf()?;
                if available.is_empty() {
                    break;
                }
                match available.iter().position(|&b| b == b'\n') {
                    Some(pos) => {
                        reader.consume(pos + 1);
                        break;
                    }
                    None => {
                        let len = available.len();
                        reader.consume(len);
                    }
                }
            }
            break;
        }
    }
    Ok((buf.len(), truncated))
}

/// Read one pipe line-by-line as bytes (lossy UTF-8 so cp1252 output never kills the reader),
/// tee each line into the game log and forward it to the UI. One line is capped at
/// [`MAX_GAME_LOG_LINE_BYTES`]; the rest of an overlong line is skipped.
fn spawn_reader<R: Read + Send + 'static>(
    pipe: R,
    stream: Stream,
    tx: SyncSender<WorkerEvent>,
    waker: Waker,
    game_log: Arc<Mutex<GameLogSink>>,
) -> Option<JoinHandle<()>> {
    thread::Builder::new()
        .name("ojbs-game-reader".to_string())
        .spawn(move || {
            let mut reader = BufReader::new(pipe);
            let mut buf: Vec<u8> = Vec::new();
            loop {
                let (kept, truncated) = match read_capped_line(&mut reader, &mut buf) {
                    Ok(result) => result,
                    Err(_) => break,
                };
                if kept == 0 {
                    break;
                }
                while matches!(buf.last(), Some(b'\n') | Some(b'\r')) {
                    buf.pop();
                }
                let mut line = String::from_utf8_lossy(&buf).into_owned();
                if truncated {
                    line.push_str(TRUNCATED_MARK);
                }
                if let Ok(mut sink) = game_log.lock() {
                    sink.write_line(&line);
                }
                waker.send(&tx, WorkerEvent::GameLine { stream, line });
            }
        })
        .ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gui::config::{ConfigPaths, ResolutionConfig};
    use crate::profile;

    static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

    struct TempDir(PathBuf);

    impl TempDir {
        fn new(tag: &str) -> Self {
            let n = NEXT.fetch_add(1, Ordering::Relaxed);
            let dir = std::env::temp_dir().join(format!(
                "ojbs-gui-worker-{}-{}-{}",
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

    fn test_paths(root: &Path) -> ConfigPaths {
        let data_dir = root.join("appdata").join("ojbs");
        let lunar_dir = root.join("lunar");
        ConfigPaths {
            own: data_dir.join("launcher.json"),
            logs_dir: data_dir.join("logs"),
            data_dir,
            lunar_settings: profile::launcher_settings_path(&lunar_dir),
            lunar_dir,
        }
    }

    #[test]
    fn timestamps_are_utc_and_filename_safe() {
        assert_eq!(utc_parts(0), (1970, 1, 1, 0, 0, 0));
        assert_eq!(file_stamp(0), "19700101-000000");
        assert_eq!(utc_parts(1_700_000_000), (2023, 11, 14, 22, 13, 20));
        assert_eq!(file_stamp(1_700_000_000), "20231114-221320");
        assert_eq!(clock_stamp(1_700_000_000), "22:13:20");
        let stamp = file_stamp(1_800_000_000);
        assert!(stamp.bytes().all(|b| b.is_ascii_digit() || b == b'-'));
        assert_eq!(stamp.len(), 15);
        // Leap day 2024-02-29 12:34:56 UTC = 1709210096.
        assert_eq!(file_stamp(1_709_210_096), "20240229-123456");
        let (launcher, game) = log_paths(Path::new("C:/logs"), 1_700_000_000);
        assert_eq!(launcher, Path::new("C:/logs/launcher-20231114-221320.log"));
        assert_eq!(game, Path::new("C:/logs/game-20231114-221320.log"));
    }

    #[test]
    fn reader_caps_one_line_and_skips_the_rest() {
        // 1 MiB without a newline: read_until grew the buffer to the whole write.
        let mut data = vec![b'x'; 1024 * 1024];
        data.extend_from_slice(b"\nshort line\n");
        let dir = TempDir::new("reader-cap");
        let log_path = dir.0.join("game.log");
        let game_log = Arc::new(Mutex::new(GameLogSink::open(&log_path).unwrap()));
        let (tx, rx) = mpsc::sync_channel(64 * 1024);
        let handle = spawn_reader(
            std::io::Cursor::new(data),
            Stream::Stdout,
            tx,
            Waker {
                hwnd: None,
                pending: Arc::new(AtomicBool::new(false)),
            },
            game_log,
        )
        .expect("reader thread");
        handle.join().unwrap();

        let lines: Vec<String> = rx
            .try_iter()
            .filter_map(|ev| match ev {
                WorkerEvent::GameLine { line, .. } => Some(line),
                _ => None,
            })
            .collect();
        assert_eq!(
            lines.len(),
            2,
            "line lengths: {:?}",
            lines.iter().map(String::len).collect::<Vec<_>>()
        );
        assert!(
            lines[0].len() <= MAX_GAME_LOG_LINE_BYTES + TRUNCATED_MARK.len(),
            "overlong line kept {} bytes",
            lines[0].len()
        );
        assert!(lines[0].ends_with(TRUNCATED_MARK));
        assert_eq!(lines[1], "short line");
        // The tee is capped too: the 1 MiB line never hits the file whole.
        let teed = fs::read_to_string(&log_path).unwrap();
        assert!(teed.len() < 1024 * 1024, "teed {} bytes", teed.len());
    }

    #[test]
    fn full_event_queue_drops_log_lines_instead_of_blocking() {
        let (tx, rx) = mpsc::sync_channel(1);
        tx.send(WorkerEvent::Stage(Stage::Plan)).unwrap();
        let waker = Waker {
            hwnd: None,
            pending: Arc::new(AtomicBool::new(false)),
        };
        waker.send(&tx, WorkerEvent::GameLine { stream: Stream::Stdout, line: "x".repeat(1024) });
        waker.send(&tx, WorkerEvent::Log("later".to_string()));
        waker.send(&tx, WorkerEvent::Progress { done: 1, total: 2 });
        assert_eq!(rx.try_iter().count(), 1, "log spam must not grow the queue");
    }

    #[test]
    fn game_log_tee_stops_at_the_file_cap() {
        let dir = TempDir::new("tee-cap");
        let path = dir.0.join("game.log");
        let file = File::create(&path).unwrap();
        let mut sink = GameLogSink {
            file: Some(file),
            bytes: 0,
            cap: 64,
            cap_noted: false,
        };
        for _ in 0..10 {
            sink.write_line("0123456789");
        }
        assert!(sink.file.is_none(), "the tee closes itself at the cap");
        let text = fs::read_to_string(&path).unwrap();
        // 11 bytes per line: five fit in 64, the sixth would pass the cap.
        assert_eq!(text.matches("0123456789\n").count(), 5, "{text}");
        assert!(text.contains("reached 64 bytes"), "{text}");
    }

    #[test]
    fn parses_known_build_plan_log_lines() {
        let fx = parse_log_line("libraries: 42 resolved, 38 classpath jars, 1 downloaded");
        assert_eq!(fx.stage, Some(Stage::Libraries));
        assert_eq!(fx.progress, None);

        let fx = parse_log_line("natives: 3 jars -> 14 files in C:\\mc\\versions\\1.8.9\\natives");
        assert_eq!(fx.stage, Some(Stage::Natives));
        assert_eq!(fx.progress, None);

        let fx = parse_log_line("assets: index 1.8 (1234 objects) at C:\\mc\\assets");
        assert_eq!(fx.stage, Some(Stage::Assets));
        assert_eq!(fx.progress, Some((0, 1234)));

        let fx = parse_log_line("assets: 250/1234 checked, 7 downloaded");
        assert_eq!(fx.stage, Some(Stage::Assets));
        assert_eq!(fx.progress, Some((250, 1234)));

        let fx = parse_log_line("assets: 1234/1234 checked, 12 downloaded");
        assert_eq!(fx.progress, Some((1234, 1234)));

        let fx = parse_log_line("java: no local runtime found; installing Mojang jre-legacy (Java 8)");
        assert_eq!(fx.stage, Some(Stage::Java));
        assert_eq!(fx.progress, None);
        assert_eq!(parse_log_line("java: installed jre-legacy 8u402 at C:\\mc\\runtime").stage, Some(Stage::Java));
        let fx = parse_log_line("runtime: jre-legacy 8u402 for windows-x64 -> https://x");
        assert_eq!(fx.stage, Some(Stage::Java));
        assert_eq!(fx.progress, None);
        let fx = parse_log_line("runtime: 3/120 entries, 2 files downloaded");
        assert_eq!(fx.stage, Some(Stage::Java));
        assert_eq!(fx.progress, Some((3, 120)));

        assert_eq!(parse_log_line("plan: 38 classpath jars").stage, Some(Stage::Plan));
        assert_eq!(parse_log_line("spawn: C:\\java.exe (40 args) in C:\\mc").stage, Some(Stage::Spawn));
        assert_eq!(parse_log_line("account: offline:Dev (offline)").stage, Some(Stage::Account));
        assert_eq!(parse_log_line("request: version 1.8.9").stage, None);
    }

    #[test]
    fn parser_accepts_clock_prefix_and_rejects_malformed_progress() {
        let fx = parse_log_line("[22:13:20] assets: 10/20 checked, 0 downloaded");
        assert_eq!(fx.stage, Some(Stage::Assets));
        assert_eq!(fx.progress, Some((10, 20)));

        let fx = parse_log_line("assets: 12/ checked");
        assert_eq!(fx.stage, Some(Stage::Assets));
        assert_eq!(fx.progress, None);
        let fx = parse_log_line("assets: 5/0 checked, 0 downloaded");
        assert_eq!(fx.stage, Some(Stage::Assets));
        assert_eq!(fx.progress, None);
        let fx = parse_log_line("assets: index 1.8 (0 objects) at C:\\mc\\assets");
        assert_eq!(fx.stage, Some(Stage::Assets));
        assert_eq!(fx.progress, None);
        assert_eq!(parse_log_line("unrelated line"), LogEffects::default());
    }

    #[test]
    fn request_mapping_covers_all_settings_fields() {
        let tmp = TempDir::new("map");
        let lunar_dir = tmp.0.join("lunar");
        let exe_dir = tmp.0.join("bin");
        fs::create_dir_all(&exe_dir).unwrap();
        fs::write(exe_dir.join(DEFAULT_AGENT_DLL), b"dll").unwrap();
        let mc_root = tmp.0.join("mc");

        let mut cfg = GuiConfig::default();
        cfg.memory_mb = Some(3072);
        cfg.version_id = "1.8.9".to_string();
        cfg.game_dir = "  ".to_string();
        cfg.resolution = ResolutionConfig {
            width: 1280,
            height: 720,
            fullscreen: true,
            apply: true,
        };
        cfg.extra_jvm_args = " -Dextra=\"a b\" -Xss2M ".to_string();
        cfg.java.path = " C:\\jre\\bin\\java.exe ".to_string();
        cfg.java.auto_download = false;
        cfg.java.extra_args = vec![
            " -XX:+UseG1GC ".to_string(),
            "   ".to_string(),
            "-Dfoo=bar".to_string(),
        ];
        cfg.java.agent_enabled = true;
        cfg.java.agent_dll = String::new();
        cfg.java.agent_options = " hooks=chat|send ".to_string();
        cfg.assets_mode = "default".to_string();

        let req = request_from_config(
            &cfg,
            &mc_root,
            &lunar_dir,
            Some(&exe_dir),
            Account::offline("Dev"),
            None,
        );
        assert_eq!(req.version_id, "1.8.9");
        assert_eq!(req.mc_root, mc_root);
        assert_eq!(req.game_dir, mc_root, "blank gameDir falls back to mc_root");
        assert_eq!(req.xmx, "3072M");
        assert_eq!(req.java.as_deref(), Some(Path::new("C:\\jre\\bin\\java.exe")));
        assert!(!req.auto_download_java);
        assert_eq!(
            req.extra_jvm_args,
            vec!["-XX:+UseG1GC", "-Dfoo=bar", "-Dextra=a b", "-Xss2M"]
        );
        assert_eq!(req.agent_path.as_deref(), Some(exe_dir.join(DEFAULT_AGENT_DLL).as_path()));
        assert_eq!(req.agent_options.as_deref(), Some("hooks=chat|send"));
        assert_eq!((req.width, req.height, req.fullscreen), (Some(1280), Some(720), true));
        assert_eq!(req.assets_dir, None);
        assert_eq!(req.account, Account::offline("Dev"));

        // Explicit game directory + zero resolution + disabled agent.
        cfg.game_dir = " D:\\instances\\pvp ".to_string();
        cfg.resolution = ResolutionConfig {
            width: 0,
            height: 900,
            fullscreen: false,
            apply: false,
        };
        cfg.java.agent_enabled = false;
        cfg.java.agent_options.clear();
        let req = request_from_config(
            &cfg,
            &mc_root,
            &lunar_dir,
            Some(&exe_dir),
            Account::offline("Dev"),
            None,
        );
        assert_eq!(req.game_dir, PathBuf::from("D:\\instances\\pvp"));
        assert_eq!((req.width, req.height, req.fullscreen), (None, Some(900), false));
        assert_eq!((req.agent_path, req.agent_options), (None, None));

        // Explicit agent DLL is forwarded even when enabled without executable dir.
        cfg.java.agent_enabled = true;
        cfg.java.agent_dll = " C:\\dlls\\my_agent.dll ".to_string();
        cfg.java.agent_options = "  ".to_string();
        let req = request_from_config(
            &cfg,
            &mc_root,
            &lunar_dir,
            None,
            Account::offline("Dev"),
            None,
        );
        assert_eq!(req.agent_path, Some(PathBuf::from("C:\\dlls\\my_agent.dll")));
        assert_eq!(req.agent_options, None);

        // Missing auto-detected DLL leaves the agent off.
        cfg.java.agent_dll.clear();
        let req = request_from_config(
            &cfg,
            &mc_root,
            &lunar_dir,
            Some(&tmp.0),
            Account::offline("Dev"),
            None,
        );
        assert_eq!(req.agent_path, None);
    }

    #[test]
    fn request_merges_low_latency_and_jvm_tuning_args() {
        let tmp = TempDir::new("latency");
        let lunar_dir = tmp.0.join("lunar");
        let mc_root = tmp.0.join("mc");
        let mut cfg = GuiConfig::default();
        cfg.memory_mb = Some(4096);
        cfg.game_dir = tmp.0.join("game").to_string_lossy().into_owned();
        cfg.java.agent_enabled = false;

        let req = request_from_config(
            &cfg,
            &mc_root,
            &lunar_dir,
            None,
            Account::offline("Dev"),
            None,
        );
        assert!(
            !req.extra_jvm_args.iter().any(|arg| arg.starts_with("-Dojbs.")),
            "mode off adds nothing: {:?}",
            req.extra_jvm_args
        );

        cfg.jvm_tuning.parallel_ref_proc = true;
        let req = request_from_config(
            &cfg,
            &mc_root,
            &lunar_dir,
            None,
            Account::offline("Dev"),
            None,
        );
        assert!(
            !req.extra_jvm_args
                .contains(&"-XX:+ParallelRefProcEnabled".to_string()),
            "tuning rides on low-latency mode"
        );

        cfg.low_latency.enabled = true;
        cfg.jvm_tuning.max_gc_pause_millis = Some(37);
        cfg.jvm_tuning.always_pre_touch = true;
        cfg.jvm_tuning.gc_log = true;
        let req = request_from_config(
            &cfg,
            &mc_root,
            &lunar_dir,
            None,
            Account::offline("Dev"),
            None,
        );
        let args = &req.extra_jvm_args;
        assert!(args.contains(&"-Dojbs.lowLatency=on".to_string()));
        assert!(args.contains(&"-XX:+UseG1GC".to_string()));
        assert!(args.contains(&"-XX:MaxGCPauseMillis=37".to_string()));
        assert!(args.contains(&"-XX:+ParallelRefProcEnabled".to_string()));
        assert!(args.contains(&"-Xms4096M".to_string()));
        assert!(args.contains(&"-XX:+AlwaysPreTouch".to_string()));
        assert!(args.iter().any(|arg| arg.starts_with("-Xloggc:")), "{args:?}");
        assert_eq!(
            args.iter()
                .filter(|arg| arg.starts_with("-Dojbs.lowLatency="))
                .count(),
            1
        );
        assert_eq!(
            args.iter()
                .filter(|arg| arg.starts_with("-XX:MaxGCPauseMillis="))
                .count(),
            1
        );
        assert_eq!(args.iter().filter(|arg| *arg == "-XX:+UseG1GC").count(), 1);

        // User args win, and nothing is emitted twice.
        cfg.extra_jvm_args =
            "-Dojbs.fpsCap=240 -XX:+ParallelRefProcEnabled -XX:MaxGCPauseMillis=50 -Xms2G"
                .to_string();
        let req = request_from_config(
            &cfg,
            &mc_root,
            &lunar_dir,
            None,
            Account::offline("Dev"),
            None,
        );
        let args = &req.extra_jvm_args;
        assert_eq!(
            args.iter()
                .filter(|arg| arg.starts_with("-Dojbs.fpsCap="))
                .count(),
            1
        );
        assert!(args.contains(&"-Dojbs.fpsCap=240".to_string()));
        assert_eq!(
            args.iter()
                .filter(|arg| *arg == "-XX:+ParallelRefProcEnabled")
                .count(),
            1
        );
        assert_eq!(
            args.iter()
                .filter(|arg| arg.starts_with("-XX:MaxGCPauseMillis="))
                .count(),
            1
        );
        assert!(args.contains(&"-XX:MaxGCPauseMillis=50".to_string()));
        assert_eq!(
            args.iter().filter(|arg| arg.starts_with("-Xms")).count(),
            1,
            "the user -Xms wins"
        );
        assert!(
            !args.contains(&"-XX:+AlwaysPreTouch".to_string()),
            "the pre-touch pair is dropped, not half-added"
        );
    }

    #[test]
    fn launch_options_resolve_profile_global_lunar_and_isolate_versions() {
        let tmp = TempDir::new("options");
        let lunar_dir = tmp.0.join("lunar");
        let mc_root = tmp.0.join("mc");

        let mut cfg = GuiConfig::default();
        cfg.memory_mb = Some(4096);
        cfg.resolution = ResolutionConfig {
            width: 1600,
            height: 900,
            fullscreen: false,
            apply: false,
        };
        cfg.extra_jvm_args = "-Dglobal=1".to_string();
        cfg.profile_name = "Arena PvP".to_string();
        cfg.version_id = "1.8.9".to_string();
        cfg.game_dir = tmp.0.join("game").to_string_lossy().into_owned();
        cfg.profile_overrides.insert(
            "Arena PvP".to_string(),
            crate::gui::launch_options::ProfileLaunchOptions {
                memory_mb: Some(6144),
                width: Some(1920),
                height: Some(1080),
                fullscreen: Some(true),
                extra_jvm_args: Some("-Dprofile=2".to_string()),
            },
        );

        let req = request_from_config(
            &cfg,
            &mc_root,
            &lunar_dir,
            None,
            Account::offline("Dev"),
            Some(3072),
        );
        assert_eq!(req.xmx, "6144M", "profile override beats global and Lunar");
        assert_eq!((req.width, req.height, req.fullscreen), (Some(1920), Some(1080), true));
        assert_eq!(req.extra_jvm_args, vec!["-Dprofile=2"]);

        // Exact spawn-argument assembly: heap first, extras after, then the display flags.
        let mut jvm = vec![format!("-Xmx{}", req.xmx)];
        jvm.extend(req.extra_jvm_args.iter().cloned());
        assert_eq!(jvm, vec!["-Xmx6144M", "-Dprofile=2"]);
        assert_eq!(
            crate::launch::display_args(req.width, req.height, req.fullscreen),
            vec!["--width", "1920", "--height", "1080", "--fullscreen"]
        );

        // Without the override the global value wins; without that, Lunar.
        cfg.profile_overrides.clear();
        let req = request_from_config(
            &cfg,
            &mc_root,
            &lunar_dir,
            None,
            Account::offline("Dev"),
            Some(3072),
        );
        assert_eq!(req.xmx, "4096M");
        let mut cfg_lunar = cfg.clone();
        cfg_lunar.memory_mb = None;
        let req = request_from_config(
            &cfg_lunar,
            &mc_root,
            &lunar_dir,
            None,
            Account::offline("Dev"),
            Some(3072),
        );
        assert_eq!(req.xmx, "3072M");
        let req = request_from_config(
            &cfg_lunar,
            &mc_root,
            &lunar_dir,
            None,
            Account::offline("Dev"),
            None,
        );
        assert_eq!(req.xmx, "2048M", "built-in default when nothing is set");
        // Out-of-range values clamp instead of reaching the JVM.
        cfg.memory_mb = Some(99_999);
        let req = request_from_config(
            &cfg,
            &mc_root,
            &lunar_dir,
            None,
            Account::offline("Dev"),
            None,
        );
        assert_eq!(req.xmx, "8192M");

        // isolateVersions moves the working directory under versions\<id>.
        let mut cfg = cfg.clone();
        cfg.memory_mb = Some(2048);
        cfg.isolate_versions = false;
        let req = request_from_config(
            &cfg,
            &mc_root,
            &lunar_dir,
            None,
            Account::offline("Dev"),
            None,
        );
        assert_eq!(req.game_dir, tmp.0.join("game"));
        cfg.isolate_versions = true;
        let req = request_from_config(
            &cfg,
            &mc_root,
            &lunar_dir,
            None,
            Account::offline("Dev"),
            None,
        );
        assert_eq!(req.game_dir, tmp.0.join("game").join("versions").join("1.8.9"));
    }

    #[test]
    fn launch_options_mode_defaults_to_fill_and_honours_no_options_write() {
        assert_eq!(launch_options_mode(&[]), OptionsMode::Fill);
        assert_eq!(
            launch_options_mode(&["-Dfoo=bar".to_string()]),
            OptionsMode::Fill
        );
        assert_eq!(
            launch_options_mode(&["-Dojbs.optionsWrite=off".to_string()]),
            OptionsMode::Off,
            "--no-options-write (property form) must disable the options step"
        );
        // seed/reset stay with build_plan so the overrides are not rewritten twice.
        assert_eq!(
            launch_options_mode(&["-Dojbs.optionsWrite=reset".to_string()]),
            OptionsMode::Fill
        );
    }

    #[test]
    fn launch_options_write_the_optifine_overrides() {
        let tmp = TempDir::new("optifine-write");
        let mut cfg = GuiConfig::default();
        cfg.optifine.fast_render = false;
        cfg.optifine.render_regions = false;
        cfg.optifine.aa_level = 8;
        cfg.optifine.smooth_fps = true;
        cfg.optifine.chunk_updates = 3;
        cfg.optifine.mipmap_levels = 2;
        cfg.optifine.use_vbo = false;
        let mut lines: Vec<String> = Vec::new();
        apply_launch_options(&cfg, &tmp.0, OptionsMode::Fill, &mut |line| {
            lines.push(line.to_string())
        })
        .unwrap();

        let of = fs::read_to_string(tmp.0.join("optionsof.txt")).unwrap();
        assert!(of.contains("ofFastRender:false"), "{of}");
        assert!(of.contains("ofRenderRegions:false"), "{of}");
        assert!(of.contains("ofAaLevel:8"), "{of}");
        assert!(of.contains("ofSmoothFps:true"), "{of}");
        assert!(of.contains("ofChunkUpdates:3"), "{of}");
        let vanilla = fs::read_to_string(tmp.0.join("options.txt")).unwrap();
        assert!(vanilla.contains("mipmapLevels:2"), "{vanilla}");
        assert!(vanilla.contains("useVbo:false"), "{vanilla}");
        assert!(
            lines.iter().any(|line| line.contains("optionsof.txt")),
            "plan lines are logged: {lines:?}"
        );
    }

    #[test]
    fn empty_overrides_match_the_plain_lunar_defaults() {
        let overridden = TempDir::new("empty-overrides");
        let plain = TempDir::new("plain-defaults");
        let mut with_overrides_log = Vec::new();
        ensure_lunar_defaults_with_overrides::<&str, &str>(
            &overridden.0,
            OptionsMode::Fill,
            &[],
            &mut |line| with_overrides_log.push(line.to_string()),
        )
        .unwrap();
        let mut plain_log = Vec::new();
        crate::launch::ensure_lunar_defaults(&plain.0, OptionsMode::Fill, &mut |line| {
            plain_log.push(line.to_string())
        })
        .unwrap();
        for name in ["options.txt", "optionsof.txt"] {
            assert_eq!(
                fs::read(overridden.0.join(name)).unwrap(),
                fs::read(plain.0.join(name)).unwrap(),
                "{name}"
            );
        }
        assert_eq!(with_overrides_log, plain_log);
    }

    #[test]
    fn no_options_write_leaves_the_options_files_untouched() {
        let tmp = TempDir::new("no-options-write");
        fs::write(tmp.0.join("options.txt"), "renderDistance:16\n").unwrap();
        let off = launch_options_mode(&["-Dojbs.optionsWrite=off".to_string()]);
        let mut lines = Vec::new();
        apply_launch_options(&GuiConfig::default(), &tmp.0, off, &mut |line| {
            lines.push(line.to_string())
        })
        .unwrap();
        assert_eq!(
            fs::read_to_string(tmp.0.join("options.txt")).unwrap(),
            "renderDistance:16\n"
        );
        assert!(!tmp.0.join("optionsof.txt").exists());
        assert!(
            !tmp.0.join("options.txt.ojbs-bak").exists(),
            "off never backs up or rewrites"
        );
        assert_eq!(
            lines,
            crate::launch::plan_options(&tmp.0, OptionsMode::Off)
                .unwrap()
                .plan_lines()
        );
    }

    #[test]
    fn assets_mode_maps_default_lunar_and_custom() {
        let tmp = TempDir::new("assets");
        let lunar_dir = tmp.0.join("lunar");
        let shared = lunar_dir.join("shared").join("assets");
        // Incomplete (no indexes/objects) -> None.
        fs::create_dir_all(&shared).unwrap();
        assert_eq!(resolve_assets_dir("lunar", &lunar_dir), None);
        // Complete once an index JSON and objects dir exist.
        fs::create_dir_all(shared.join("indexes")).unwrap();
        fs::create_dir_all(shared.join("objects")).unwrap();
        fs::write(shared.join("indexes").join("1.8.json"), b"{}").unwrap();
        assert_eq!(resolve_assets_dir("lunar", &lunar_dir), Some(shared.clone()));
        assert_eq!(resolve_assets_dir("lunar-shared", &lunar_dir), Some(shared));

        let custom = tmp.0.join("myassets");
        fs::create_dir_all(&custom).unwrap();
        assert_eq!(
            resolve_assets_dir(&format!("custom:{}", custom.display()), &lunar_dir),
            Some(custom.clone())
        );
        assert_eq!(resolve_assets_dir("custom:C:\\nope\\missing", &lunar_dir), None);
        assert_eq!(resolve_assets_dir("default", &lunar_dir), None);
        assert_eq!(resolve_assets_dir("", &lunar_dir), None);
        assert_eq!(resolve_assets_dir("bogus", &lunar_dir), None);
    }

    fn sample_job(root: &Path, paths: &ConfigPaths, mc_root: PathBuf) -> LaunchJob {
        let mut cfg = GuiConfig::default();
        cfg.account.mode = "offline".to_string();
        cfg.account.offline_name = "Dev".to_string();
        cfg.game_dir = root.join("game").to_string_lossy().into_owned();
        LaunchJob {
            config: cfg,
            paths: paths.clone(),
            mc_root,
            accounts_path: ojbs_accounts::lunar::accounts_path(&paths.lunar_dir),
            exe_dir: None,
            refresh_tokens: false,
            lunar_memory_mb: None,
            extra_game_args: Vec::new(),
        }
    }

    #[test]
    fn failed_path_reports_missing_version_and_tees_launcher_log_only() {
        let tmp = TempDir::new("failed");
        let paths = test_paths(&tmp.0);
        let mc_root = tmp.0.join("mc-empty");
        fs::create_dir_all(&mc_root).unwrap();
        let job = sample_job(&tmp.0, &paths, mc_root.clone());
        let (tx, rx) = mpsc::sync_channel(64 * 1024);
        let cancel = Arc::new(AtomicBool::new(false));
        run_job(job, tx, cancel, None, Arc::new(AtomicBool::new(false)));
        let events: Vec<WorkerEvent> = rx.try_iter().collect();

        assert!(matches!(events.first(), Some(WorkerEvent::Log(l)) if l.contains("launcher log:")));
        assert!(events.contains(&WorkerEvent::Stage(Stage::Account)));
        assert!(events.contains(&WorkerEvent::Stage(Stage::Libraries)));
        assert!(!events.iter().any(|e| matches!(e, WorkerEvent::Spawned { .. })));
        match events.last().expect("terminal event") {
            WorkerEvent::Failed { stage, message } => {
                assert_eq!(*stage, Stage::Libraries);
                assert!(message.contains("version manifest not found"), "{message}");
            }
            other => panic!("expected Failed, got {other:?}"),
        }
        assert!(events.iter().any(|e| matches!(e, WorkerEvent::Log(l) if l.contains("account: offline:Dev (offline)"))));
        assert!(events.iter().any(|e| matches!(e, WorkerEvent::Log(l) if l.contains("error: Libraries:"))));

        // Launcher log exists under logs_dir with content; no game log (nothing spawned).
        let entries: Vec<String> = fs::read_dir(&paths.logs_dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(entries.len(), 1, "only the launcher log is created: {entries:?}");
        assert!(entries[0].starts_with("launcher-") && entries[0].ends_with(".log"));
        let text = fs::read_to_string(paths.logs_dir.join(&entries[0])).unwrap();
        assert!(text.contains("account: offline:Dev (offline)"));
        assert!(text.contains("error: Libraries:"));
        assert!(text.contains("version manifest not found"));
        // Lunar directory was never created or written.
        assert!(!paths.lunar_dir.exists(), "worker must never write to .lunarclient");
    }

    #[test]
    fn cancel_before_start_stops_after_account_stage() {
        let tmp = TempDir::new("cancel-pre");
        let paths = test_paths(&tmp.0);
        let mc_root = tmp.0.join("mc-empty");
        fs::create_dir_all(&mc_root).unwrap();
        let job = sample_job(&tmp.0, &paths, mc_root);
        let (tx, rx) = mpsc::sync_channel(64 * 1024);
        let cancel = Arc::new(AtomicBool::new(true));
        run_job(job, tx, cancel, None, Arc::new(AtomicBool::new(false)));
        let events: Vec<WorkerEvent> = rx.try_iter().collect();
        assert_eq!(events.last(), Some(&WorkerEvent::Cancelled { stage: Stage::Account }));
        assert!(!events.iter().any(|e| matches!(e, WorkerEvent::Failed { .. } | WorkerEvent::Spawned { .. })));
        assert!(events.iter().any(|e| matches!(e, WorkerEvent::Log(l) if l.contains("cancel: launch cancelled during Account"))));
    }

    fn fake_plan(dir: &Path, java: &str, args: Vec<String>) -> LaunchPlan {
        LaunchPlan {
            java: PathBuf::from(java),
            args,
            cwd: dir.to_path_buf(),
            main_class: "Main".to_string(),
            client_jar: dir.join("client.jar"),
            natives_dir: dir.join("natives"),
            classpath: vec![dir.join("client.jar")],
            natives_files: 0,
            libraries_resolved: 0,
            libraries_downloaded: 0,
            assets_report: Default::default(),
            assets_dir: dir.join("assets"),
        }
    }

    #[test]
    fn spawned_process_streams_stdout_stderr_and_exit_code() {
        let tmp = TempDir::new("spawn");
        let game_log = tmp.0.join("logs").join("game-test.log");
        let plan = fake_plan(
            &tmp.0,
            "cmd.exe",
            vec![
                "/C".to_string(),
                "echo hello-out & echo hello-err 1>&2 & exit /b 3".to_string(),
            ],
        );
        let (tx, rx) = mpsc::sync_channel(64 * 1024);
        let cancel = Arc::new(AtomicBool::new(false));
        let mut ctx = Ctx::new(
            tx,
            Waker {
                hwnd: None,
                pending: Arc::new(AtomicBool::new(false)),
            },
            cancel,
            tmp.0.join("launcher-test.log"),
        );
        run_spawned(&plan, &mut ctx, &game_log);
        drop(ctx);
        let events: Vec<WorkerEvent> = rx.try_iter().collect();

        let pid = events
            .iter()
            .find_map(|e| match e {
                WorkerEvent::Spawned { pid, java } => {
                    assert!(java.ends_with("cmd.exe"));
                    Some(*pid)
                }
                _ => None,
            })
            .expect("Spawned event");
        assert!(pid > 0);
        let out: Vec<&str> = events
            .iter()
            .filter_map(|e| match e {
                WorkerEvent::GameLine { stream: Stream::Stdout, line } => Some(line.as_str()),
                _ => None,
            })
            .collect();
        let err: Vec<&str> = events
            .iter()
            .filter_map(|e| match e {
                WorkerEvent::GameLine { stream: Stream::Stderr, line } => Some(line.as_str()),
                _ => None,
            })
            .collect();
        assert!(out.iter().any(|l| l.contains("hello-out")), "stdout lines: {out:?}");
        assert!(err.iter().any(|l| l.contains("hello-err")), "stderr lines: {err:?}");
        match events.last().expect("terminal event") {
            WorkerEvent::Exited { code, secs } => {
                assert_eq!(*code, Some(3));
                assert!(*secs >= 0.0 && *secs < 30.0);
            }
            other => panic!("expected Exited, got {other:?}"),
        }
        let log_text = fs::read_to_string(&game_log).unwrap();
        assert!(log_text.contains("hello-out"));
        assert!(log_text.contains("hello-err"));
    }

    #[test]
    fn cancel_kills_running_child_and_emits_exited() {
        let tmp = TempDir::new("spawn-cancel");
        let game_log = tmp.0.join("logs").join("game-cancel.log");
        let plan = fake_plan(
            &tmp.0,
            "cmd.exe",
            vec!["/C".to_string(), "ping -n 30 127.0.0.1 >nul".to_string()],
        );
        let (tx, rx) = mpsc::sync_channel(64 * 1024);
        let cancel = Arc::new(AtomicBool::new(false));
        let cancel_thread = cancel.clone();
        let log_path = tmp.0.join("launcher-cancel.log");
        let worker = thread::spawn(move || {
            let mut ctx = Ctx::new(
                tx,
                Waker {
                    hwnd: None,
                    pending: Arc::new(AtomicBool::new(false)),
                },
                cancel_thread,
                log_path,
            );
            run_spawned(&plan, &mut ctx, &game_log);
        });

        // Wait for Spawned, then request Stop.
        let first = rx.recv_timeout(Duration::from_secs(10)).expect("spawn event");
        assert!(matches!(first, WorkerEvent::Spawned { .. }), "{first:?}");
        cancel.store(true, Ordering::SeqCst);

        let deadline = Instant::now() + Duration::from_secs(10);
        let mut terminal = None;
        while Instant::now() < deadline {
            match rx.recv_timeout(Duration::from_millis(500)) {
                Ok(WorkerEvent::Exited { code, secs }) => {
                    terminal = Some((code, secs));
                    break;
                }
                Ok(_) => {}
                Err(_) => {}
            }
        }
        worker.join().unwrap();
        let (code, secs) = terminal.expect("Exited after cancel");
        assert!(code.is_some());
        assert!(secs < 10.0, "child should die well before the 30 s ping ({secs}s)");
    }
}
