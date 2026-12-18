//! Launcher GUI state and painting (Day 3: launch worker, live logs, failure card).
//!
//! `App` owns the UI state and GDI painting; Win32 calls are confined to `win32.rs` and
//! `worker.rs`. External effects (opening folders, clipboard, starting the worker, after-launch
//! window action) are queued as [`External`] values and drained by `win32.rs`.

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::mpsc::TryRecvError;
use std::thread;
use std::time::{Duration, Instant};

use windows::Win32::Foundation::COLORREF;

use super::config::{ConfigPaths, GuiConfig, MEMORY_MAX_MB, MEMORY_MIN_MB, MEMORY_STEP_MB};
use super::render::{Align, FontRole, Rect, Renderer};
use super::theme::{self, Metrics};
use super::worker::{self, LaunchJob, Stage, Stream, WorkerEvent, WorkerHandle};
use crate::profile::LunarLauncherSettings;

/// Maximum number of log lines kept in memory for the Logs tab / Copy info tail.
pub const LOG_CAP: usize = 5000;
/// Number of trailing launcher lines captured in the failure card / Copy info block.
pub const TAIL_LINES: usize = 15;

/// Sidebar destinations. `Settings` sits at the bottom of the rail; the other three are the
/// main list. `Logs` becomes the Mission-Control-lite view on Day 3.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    Home,
    Profiles,
    Servers,
    Logs,
    Settings,
}

impl Screen {
    pub const TOP: [Screen; 4] = [Screen::Home, Screen::Profiles, Screen::Servers, Screen::Logs];

    pub fn label(self) -> &'static str {
        match self {
            Screen::Home => "Home",
            Screen::Profiles => "Profiles",
            Screen::Servers => "Servers",
            Screen::Logs => "Logs",
            Screen::Settings => "Settings",
        }
    }

    pub fn subtitle(self) -> &'static str {
        match self {
            Screen::Home => "Selected version, launch action and status at a glance.",
            Screen::Profiles => "Lunar profiles and per-profile mod summaries.",
            Screen::Servers => "Saved servers for quickplay joins.",
            Screen::Logs => "Live launcher and game log stream.",
            Screen::Settings => "Memory, paths and launcher defaults for this install.",
        }
    }

    pub fn placeholder_bullets(self) -> &'static [&'static str] {
        match self {
            Screen::Home => &[],
            Screen::Profiles => &[
                "Lists profiles from Lunar's profile_manager.json (read-only).",
                "Mod counts from mods.json and per-mod override files.",
                "Use profile switches the active launch profile.",
            ],
            Screen::Servers => &[
                "Editable list stored in %APPDATA%\\ojbs\\servers.json.",
                "Click a row to launch straight into the server.",
                "Default rows: Hypixel (mc.hypixel.net), astralmc.cc.",
            ],
            Screen::Logs => &[
                "Streams launcher stages and game stdout/stderr live.",
                "Filter box, Copy info, Open logs folder.",
                "Writes %APPDATA%\\ojbs\\logs\\launcher-*.log and game-*.log.",
            ],
            Screen::Settings => &[],
        }
    }

    pub fn placeholder_title(self) -> &'static str {
        match self {
            Screen::Profiles => "Profiles arrives with the Day 4 slice.",
            Screen::Servers => "Servers arrives with the Day 4 slice.",
            Screen::Logs => "Mission Control lite arrives with the Day 3 slice.",
            _ => "",
        }
    }
}

/// Every clickable region is registered with one of these during paint.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Nav(Screen),
    Play,
    CancelLaunch,
    CopyInfo,
    LogFilter(LogFilter),
    VersionChip,
    AccountChip,
    GoSettings,
    MemoryDown,
    MemoryUp,
    OpenDataFolder,
    OpenLogsFolder,
    OpenLunarFolder,
    ResetFromLunar,
}

/// Window behaviour on `Spawned` (report §4.7 `afterLaunch`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AfterLaunch {
    Hide,
    Minimize,
    Keep,
}

impl AfterLaunch {
    pub fn from_config(value: &str) -> Self {
        match value.trim().to_ascii_lowercase().as_str() {
            "hide" => AfterLaunch::Hide,
            "minimize" | "minimise" | "minimized" | "minimised" => AfterLaunch::Minimize,
            _ => AfterLaunch::Keep,
        }
    }
}

/// Side effects the Win32 layer performs after an input event or worker event.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum External {
    OpenPath(PathBuf),
    /// Start one launch worker; `win32.rs` attaches the returned handle back onto `App`.
    StartLaunch(Box<LaunchJob>),
    /// Hide / minimize / keep the launcher window when the game spawns.
    AfterLaunch(AfterLaunch),
    /// Copy text to the clipboard (failure card "Copy info").
    CopyText(String),
}

/// Status strip tone (drives the dot colour).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Idle,
    Info,
    Ok,
    Warn,
    Error,
}

/// Which stream a log line came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogKind {
    Launcher,
    GameOut,
    GameErr,
}

/// One line in the bounded Logs tab buffer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogEntry {
    pub kind: LogKind,
    pub text: String,
}

/// Logs tab filter chips.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogFilter {
    All,
    Launcher,
    Game,
}

impl LogFilter {
    pub fn label(self) -> &'static str {
        match self {
            LogFilter::All => "All",
            LogFilter::Launcher => "Launcher",
            LogFilter::Game => "Game",
        }
    }

    pub fn matches(self, kind: LogKind) -> bool {
        match self {
            LogFilter::All => true,
            LogFilter::Launcher => kind == LogKind::Launcher,
            LogFilter::Game => matches!(kind, LogKind::GameOut | LogKind::GameErr),
        }
    }
}

/// Launch state machine (report §4.9).
#[derive(Debug, Clone, PartialEq)]
pub enum LaunchState {
    Idle,
    Preparing {
        stage: Stage,
        /// Determinate asset progress `(done, total)`; `None` = pulsing bar.
        progress: Option<(u64, u64)>,
        started: Instant,
    },
    Launching {
        started: Instant,
    },
    Running {
        pid: u32,
        java: String,
        started: Instant,
    },
    Exiting {
        pid: u32,
        started: Instant,
    },
    Exited {
        code: Option<i32>,
        secs: f32,
        cancelled: bool,
    },
    Failed {
        stage: Stage,
        message: String,
        tail: Vec<String>,
    },
}

#[derive(Debug, Clone, Copy)]
struct Hit {
    rect: Rect,
    action: Action,
}

/// Pixel layout derived from the client size and DPI for one paint pass.
#[derive(Debug, Clone, Copy)]
struct Layout {
    w: i32,
    h: i32,
    m: Metrics,
    top_bar: Rect,
    rail: Rect,
    content: Rect,
    inner: Rect,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ButtonKind {
    Primary,
    Secondary,
}

pub struct App {
    pub config: GuiConfig,
    pub paths: ConfigPaths,
    pub screen: Screen,
    pub hover: Option<Action>,
    pub pressed: Option<Action>,
    pub status_title: &'static str,
    pub status: String,
    pub status_tone: Tone,
    pub launch: LaunchState,
    pub logs: VecDeque<LogEntry>,
    pub log_filter: LogFilter,
    pub last_line: Option<String>,
    pub cancel_requested: bool,
    pub worker: Option<WorkerHandle>,
    pulse: u32,
    lunar_defaults: LunarLauncherSettings,
    lunar_found: bool,
    hits: Vec<Hit>,
    layout: Option<Layout>,
    pending: Vec<External>,
}

impl App {
    pub fn new(config: GuiConfig, paths: ConfigPaths) -> Self {
        let lunar_defaults = crate::profile::load(&paths.lunar_settings);
        let lunar_found = paths.lunar_settings.is_file();
        Self {
            config,
            paths,
            screen: Screen::Home,
            hover: None,
            pressed: None,
            status_title: "Idle",
            status: "Ready. Press Play to launch Minecraft 1.8.9.".to_string(),
            status_tone: Tone::Idle,
            launch: LaunchState::Idle,
            logs: VecDeque::new(),
            log_filter: LogFilter::All,
            last_line: None,
            cancel_requested: false,
            worker: None,
            pulse: 0,
            lunar_defaults,
            lunar_found,
            hits: Vec::new(),
            layout: None,
            pending: Vec::new(),
        }
    }

    // -- launch state / worker plumbing -------------------------------------

    /// True while a worker or game process is active (Preparing..Exiting).
    pub fn launch_is_busy(&self) -> bool {
        matches!(
            self.launch,
            LaunchState::Preparing { .. }
                | LaunchState::Launching { .. }
                | LaunchState::Running { .. }
                | LaunchState::Exiting { .. }
        )
    }

    /// Play is enabled only when no launch is active.
    pub fn can_play(&self) -> bool {
        matches!(
            self.launch,
            LaunchState::Idle | LaunchState::Exited { .. } | LaunchState::Failed { .. }
        )
    }

    /// 33 ms pulse timer runs while the bar is indeterminate (Preparing / Launching).
    pub fn needs_pulse_timer(&self) -> bool {
        matches!(self.launch, LaunchState::Preparing { .. } | LaunchState::Launching { .. })
    }

    /// 1 s clock timer runs while the game is running / stopping.
    pub fn needs_clock_timer(&self) -> bool {
        matches!(self.launch, LaunchState::Running { .. } | LaunchState::Exiting { .. })
    }

    pub fn on_pulse_tick(&mut self) {
        self.pulse = self.pulse.wrapping_add(1);
    }

    pub fn launch_state_label(&self) -> &'static str {
        match &self.launch {
            LaunchState::Idle => "Idle",
            LaunchState::Preparing { .. } => "Preparing",
            LaunchState::Launching { .. } => "Launching",
            LaunchState::Running { .. } => "Running",
            LaunchState::Exiting { .. } => "Stopping",
            LaunchState::Exited { cancelled: true, .. } => "Stopped",
            LaunchState::Exited { .. } => "Exited",
            LaunchState::Failed { .. } => "Failed",
        }
    }

    /// Attach the worker started by `win32.rs` for an `External::StartLaunch`.
    pub fn attach_worker(&mut self, handle: WorkerHandle) {
        if let Some(mut old) = self.worker.take() {
            old.cancel.store(true, Ordering::SeqCst);
            if old.is_finished() {
                old.join();
            }
        }
        self.worker = Some(handle);
    }

    /// Drain every queued worker event (called on `WM_APP_WAKE`).
    pub fn drain_worker(&mut self) {
        let mut batch = Vec::new();
        let mut disconnected = false;
        if let Some(w) = &self.worker {
            loop {
                match w.rx.try_recv() {
                    Ok(ev) => batch.push(ev),
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => {
                        disconnected = true;
                        break;
                    }
                }
            }
        }
        for ev in batch {
            self.handle_worker_event(ev);
        }
        if disconnected && self.worker.is_some() {
            if self.launch_is_busy() {
                let stage = self.current_stage();
                self.handle_worker_event(WorkerEvent::Failed {
                    stage,
                    message: "launch worker stopped unexpectedly".to_string(),
                });
            } else {
                self.finish_worker();
            }
        }
    }

    fn current_stage(&self) -> Stage {
        match &self.launch {
            LaunchState::Preparing { stage, .. } | LaunchState::Failed { stage, .. } => *stage,
            LaunchState::Launching { .. } => Stage::Spawn,
            _ => Stage::Account,
        }
    }

    fn finish_worker(&mut self) {
        if let Some(mut w) = self.worker.take() {
            // Terminal events are the worker's last action; bounded join keeps the UI safe.
            let deadline = Instant::now() + Duration::from_millis(500);
            while !w.is_finished() && Instant::now() < deadline {
                thread::sleep(Duration::from_millis(5));
            }
            if w.is_finished() {
                w.join();
            }
        }
    }

    /// Request Stop/Cancel and wait (bounded) for the worker on window close.
    pub fn cancel_for_shutdown(&mut self) {
        if let Some(w) = &self.worker {
            w.cancel.store(true, Ordering::SeqCst);
        }
    }

    pub fn wait_worker(&mut self, timeout: Duration) {
        let Some(mut w) = self.worker.take() else {
            return;
        };
        let deadline = Instant::now() + timeout;
        while !w.is_finished() && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(20));
        }
        if w.is_finished() {
            w.join();
        }
    }

    /// Process one worker event. Public so tests can drive the state machine without threads.
    pub fn handle_worker_event(&mut self, ev: WorkerEvent) {
        match ev {
            WorkerEvent::Stage(stage) => self.apply_stage(stage),
            WorkerEvent::Progress { done, total } => self.apply_progress(done, total),
            WorkerEvent::Log(line) => {
                let effects = worker::parse_log_line(&line);
                if let Some(stage) = effects.stage {
                    self.apply_stage(stage);
                }
                if let Some((done, total)) = effects.progress {
                    self.apply_progress(done, total);
                }
                self.push_log(LogKind::Launcher, line.clone());
                self.last_line = Some(line);
            }
            WorkerEvent::Spawned { pid, java } => {
                let started = Instant::now();
                if self.cancel_requested || matches!(self.launch, LaunchState::Exiting { .. }) {
                    self.launch = LaunchState::Exiting { pid, started };
                } else {
                    self.launch = LaunchState::Running { pid, java, started };
                    let action = AfterLaunch::from_config(&self.config.after_launch);
                    if action != AfterLaunch::Keep {
                        self.pending.push(External::AfterLaunch(action));
                    }
                }
                self.refresh_status();
            }
            WorkerEvent::GameLine { stream, line } => {
                let (kind, text) = match stream {
                    Stream::Stdout => (LogKind::GameOut, format!("[game] {line}")),
                    Stream::Stderr => (LogKind::GameErr, format!("[game:err] {line}")),
                };
                self.push_log(kind, text.clone());
                self.last_line = Some(text);
            }
            WorkerEvent::Exited { code, secs } => {
                let cancelled =
                    self.cancel_requested || matches!(self.launch, LaunchState::Exiting { .. });
                self.launch = LaunchState::Exited {
                    code,
                    secs,
                    cancelled,
                };
                self.cancel_requested = false;
                self.refresh_status();
                self.finish_worker();
            }
            WorkerEvent::Failed { stage, message } => {
                let tail: Vec<String> = self
                    .logs
                    .iter()
                    .rev()
                    .take(TAIL_LINES)
                    .rev()
                    .map(|e| e.text.clone())
                    .collect();
                self.launch = LaunchState::Failed {
                    stage,
                    message,
                    tail,
                };
                self.cancel_requested = false;
                self.refresh_status();
                self.finish_worker();
            }
            WorkerEvent::Cancelled { stage: _ } => {
                let secs = match &self.launch {
                    LaunchState::Preparing { started, .. } | LaunchState::Launching { started } => {
                        started.elapsed().as_secs_f32()
                    }
                    LaunchState::Running { started, .. } | LaunchState::Exiting { started, .. } => {
                        started.elapsed().as_secs_f32()
                    }
                    _ => 0.0,
                };
                self.launch = LaunchState::Exited {
                    code: None,
                    secs,
                    cancelled: true,
                };
                self.cancel_requested = false;
                self.refresh_status();
                self.finish_worker();
            }
        }
    }

    fn apply_stage(&mut self, stage: Stage) {
        match &mut self.launch {
            LaunchState::Preparing {
                stage: current,
                progress,
                ..
            } => {
                if stage == Stage::Spawn {
                    self.launch = LaunchState::Launching {
                        started: Instant::now(),
                    };
                } else if *current != stage {
                    *current = stage;
                    *progress = None;
                }
            }
            LaunchState::Idle | LaunchState::Exited { .. } | LaunchState::Failed { .. } => {
                if stage == Stage::Spawn {
                    self.launch = LaunchState::Launching {
                        started: Instant::now(),
                    };
                } else {
                    self.launch = LaunchState::Preparing {
                        stage,
                        progress: None,
                        started: Instant::now(),
                    };
                }
            }
            _ => {}
        }
        self.refresh_status();
    }

    fn apply_progress(&mut self, done: u64, total: u64) {
        if let LaunchState::Preparing { progress, .. } = &mut self.launch {
            *progress = Some((done, total));
            self.refresh_status();
        }
    }

    fn push_log(&mut self, kind: LogKind, text: String) {
        if self.logs.len() >= LOG_CAP {
            self.logs.pop_front();
        }
        self.logs.push_back(LogEntry { kind, text });
    }

    /// Filtered log lines for the Logs tab (and tests).
    pub fn filtered_logs(&self) -> Vec<&LogEntry> {
        self.logs
            .iter()
            .filter(|e| self.log_filter.matches(e.kind))
            .collect()
    }

    fn refresh_status(&mut self) {
        if self.cancel_requested && self.launch_is_busy() {
            self.status_title = "Cancelling";
            self.status = match &self.launch {
                LaunchState::Running { pid, .. } | LaunchState::Exiting { pid, .. } => {
                    format!("Terminating game pid {pid}…")
                }
                _ => "Stopping after the current step…".to_string(),
            };
            self.status_tone = Tone::Warn;
            return;
        }
        let (title, msg, tone) = match &self.launch {
            LaunchState::Idle => (
                "Idle",
                "Ready. Press Play to launch Minecraft 1.8.9.".to_string(),
                Tone::Idle,
            ),
            LaunchState::Preparing { stage, progress, .. } => (
                "Preparing",
                stage_status_line(*stage, *progress),
                Tone::Info,
            ),
            LaunchState::Launching { .. } => (
                "Launching",
                "Spawn — starting the JVM…".to_string(),
                Tone::Info,
            ),
            LaunchState::Running { pid, java, .. } => (
                "Running",
                format!("Game running (pid {pid}) — {}", short_java(java)),
                Tone::Ok,
            ),
            LaunchState::Exiting { pid, .. } => (
                "Stopping",
                format!("Terminating game (pid {pid})…"),
                Tone::Warn,
            ),
            LaunchState::Exited {
                code,
                secs,
                cancelled,
            } => {
                if *cancelled {
                    ("Stopped", format!("Launch stopped after {secs:.1}s."), Tone::Info)
                } else if *code == Some(0) {
                    (
                        "Exited",
                        format!("Game closed after {secs:.1}s (exit code 0)."),
                        Tone::Idle,
                    )
                } else {
                    let code_text = code
                        .map(|c| c.to_string())
                        .unwrap_or_else(|| "unknown".to_string());
                    (
                        "Exited",
                        format!("Game exited with code {code_text} after {secs:.1}s."),
                        Tone::Warn,
                    )
                }
            }
            LaunchState::Failed { stage, message, .. } => (
                "Failed",
                format!("{}: {message}", stage.label()),
                Tone::Error,
            ),
        };
        self.status_title = title;
        self.status = msg;
        self.status_tone = tone;
    }

    fn request_stop(&mut self) {
        let running = match &self.launch {
            LaunchState::Running { pid, started, .. } => Some((*pid, *started)),
            _ => None,
        };
        if let Some((pid, started)) = running {
            if let Some(w) = &self.worker {
                w.cancel.store(true, Ordering::SeqCst);
            }
            self.cancel_requested = true;
            self.launch = LaunchState::Exiting { pid, started };
            self.refresh_status();
            return;
        }
        if matches!(self.launch, LaunchState::Preparing { .. } | LaunchState::Launching { .. }) {
            if self.cancel_requested {
                return;
            }
            self.cancel_requested = true;
            if let Some(w) = &self.worker {
                w.cancel.store(true, Ordering::SeqCst);
            }
            self.refresh_status();
        }
    }

    fn start_launch_job(&mut self) {
        if !self.can_play() {
            return;
        }
        let mut cfg = self.config.clone();
        cfg.sanitize();
        let exe_dir = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(Path::to_path_buf));
        let job = LaunchJob::from_config(cfg, self.paths.clone(), exe_dir);
        self.launch = LaunchState::Preparing {
            stage: Stage::Account,
            progress: None,
            started: Instant::now(),
        };
        self.cancel_requested = false;
        self.last_line = None;
        // The Logs tab is per launch; previous sessions stay on disk as launcher-*.log.
        self.logs.clear();
        self.refresh_status();
        self.pending.push(External::StartLaunch(Box::new(job)));
    }

    fn account_summary(&self) -> String {
        let mode = self.config.account.mode.trim().to_ascii_lowercase();
        if mode == "offline" {
            format!("offline:{}", self.config.account.offline_name.trim())
        } else {
            let query = self.config.account.query.trim();
            if query.is_empty() {
                "lunar:active".to_string()
            } else {
                format!("lunar:{query}")
            }
        }
    }

    /// Classic "Copy info" block for the failure card: environment, state, error and the last
    /// 15 log lines. Never includes account tokens.
    pub fn build_copy_info(&self) -> String {
        let mut out = String::new();
        out.push_str(&format!("{} — launch report\n", theme::VERSION_LABEL));
        out.push_str(&format!("state: {}\n", self.launch_state_label()));
        out.push_str(&format!("os: windows ({})\n", std::env::consts::ARCH));
        out.push_str(&format!("version: {}\n", self.config.version_id));
        out.push_str(&format!("profile: {}\n", self.config.profile_name));
        out.push_str(&format!("heap: {} MB\n", self.config.memory_mb));
        out.push_str(&format!("gameDir: {}\n", self.config.effective_game_dir()));
        out.push_str(&format!("account: {}\n", self.account_summary()));
        out.push_str(&format!("logs: {}\n", self.paths.logs_dir.display()));
        match &self.launch {
            LaunchState::Failed {
                stage,
                message,
                tail,
            } => {
                out.push_str(&format!("stage: {}\n", stage.label()));
                out.push_str(&format!("error: {message}\n"));
                out.push_str(&format!("last {} log lines:\n", tail.len()));
                for line in tail {
                    out.push_str("  ");
                    out.push_str(line);
                    out.push('\n');
                }
            }
            LaunchState::Exited {
                code,
                secs,
                cancelled,
            } => {
                let code_text = code
                    .map(|c| c.to_string())
                    .unwrap_or_else(|| "unknown".to_string());
                out.push_str(&format!(
                    "exit: {code_text} after {secs:.1}s{}\n",
                    if *cancelled { " (stopped by user)" } else { "" }
                ));
            }
            LaunchState::Running { pid, java, .. } => {
                out.push_str(&format!("pid: {pid}\njava: {java}\n"));
            }
            LaunchState::Preparing {
                stage, progress, ..
            } => {
                out.push_str(&format!("stage: {}\n", stage.label()));
                if let Some((done, total)) = progress {
                    out.push_str(&format!("progress: {done}/{total}\n"));
                }
            }
            _ => {}
        }
        if let Some(last) = &self.last_line {
            out.push_str(&format!("last line: {last}\n"));
        }
        out
    }

    // -- external effects ---------------------------------------------------

    pub fn take_external(&mut self) -> Vec<External> {
        std::mem::take(&mut self.pending)
    }

    pub fn set_error(&mut self, message: impl Into<String>) {
        self.status_title = "Error";
        self.status = message.into();
        self.status_tone = Tone::Error;
    }

    fn set_status(&mut self, title: &'static str, message: impl Into<String>, tone: Tone) {
        self.status_title = title;
        self.status = message.into();
        self.status_tone = tone;
    }

    // -- input --------------------------------------------------------------

    fn action_at(&self, x: i32, y: i32) -> Option<Action> {
        self.hits
            .iter()
            .rev()
            .find(|h| h.rect.contains(x, y))
            .map(|h| h.action)
    }

    /// Cursor kind at a client pixel: true when over a clickable region.
    pub fn wants_hand_cursor(&self) -> bool {
        self.hover.is_some()
    }

    pub fn on_mouse_move(&mut self, x: i32, y: i32) -> bool {
        let now = self.action_at(x, y);
        if now != self.hover {
            self.hover = now;
            return true;
        }
        false
    }

    pub fn on_mouse_leave(&mut self) -> bool {
        if self.hover.is_some() {
            self.hover = None;
            return true;
        }
        false
    }

    pub fn on_mouse_down(&mut self, x: i32, y: i32) -> bool {
        let hit = self.action_at(x, y);
        let changed = hit != self.pressed || hit != self.hover;
        self.pressed = hit;
        self.hover = hit;
        changed
    }

    pub fn on_mouse_up(&mut self, x: i32, y: i32) -> bool {
        let pressed = self.pressed.take();
        let now = self.action_at(x, y);
        self.hover = now;
        if let (Some(a), Some(b)) = (pressed, now) {
            if a == b {
                self.perform(b);
            }
        }
        true
    }

    /// Run a click action. Public so tests can drive it without a window.
    pub fn perform(&mut self, action: Action) {
        match action {
            Action::Nav(screen) => {
                self.screen = screen;
                self.hover = None;
                self.pressed = None;
            }
            Action::GoSettings => {
                self.screen = Screen::Settings;
                self.hover = None;
                self.pressed = None;
            }
            Action::Play => self.start_launch_job(),
            Action::CancelLaunch => self.request_stop(),
            Action::CopyInfo => {
                let text = self.build_copy_info();
                self.pending.push(External::CopyText(text));
                if !matches!(self.launch, LaunchState::Failed { .. }) {
                    self.set_status("Copied", "Launch info copied to the clipboard.", Tone::Ok);
                }
            }
            Action::LogFilter(filter) => self.log_filter = filter,
            Action::VersionChip => self.set_status(
                "Version",
                "Only Minecraft 1.8.9 is wired in this slice; version picking arrives with Profiles on Day 4.",
                Tone::Info,
            ),
            Action::AccountChip => self.set_status(
                "Accounts",
                "The account chip is a placeholder; the Lunar account drawer lands on Day 4.",
                Tone::Info,
            ),
            Action::MemoryDown => self.step_memory(-(MEMORY_STEP_MB as i32)),
            Action::MemoryUp => self.step_memory(MEMORY_STEP_MB as i32),
            Action::ResetFromLunar => {
                self.config.memory_mb = self
                    .lunar_defaults
                    .allocated_memory_mb
                    .unwrap_or(super::config::DEFAULT_MEMORY_MB);
                self.config.game_dir = self
                    .lunar_defaults
                    .game_directory
                    .as_ref()
                    .map(|p| p.to_string_lossy().into_owned())
                    .unwrap_or_default();
                self.config.sanitize();
                self.persist("Memory and game directory reset from Lunar defaults.");
            }
            Action::OpenDataFolder => {
                let dir = self.paths.data_dir.clone();
                self.open_folder(dir, "Data folder");
            }
            Action::OpenLogsFolder => {
                let dir = self.paths.logs_dir.clone();
                self.open_folder(dir, "Logs folder");
            }
            Action::OpenLunarFolder => {
                let dir = self.paths.lunar_dir.clone();
                if self.lunar_found {
                    self.pending.push(External::OpenPath(dir.clone()));
                    self.set_status(
                        "Launcher",
                        format!("Opened {} (read-only).", dir.display()),
                        Tone::Info,
                    );
                } else {
                    self.set_status(
                        "Launcher",
                        format!("Lunar folder not found at {}.", dir.display()),
                        Tone::Error,
                    );
                }
            }
        }
    }

    fn step_memory(&mut self, delta: i32) {
        let next = step_memory(self.config.memory_mb, delta);
        if next == self.config.memory_mb {
            return;
        }
        self.config.memory_mb = next;
        self.persist(&format!("Memory set to {next} MB."));
    }

    fn open_folder(&mut self, dir: PathBuf, label: &str) {
        if let Err(e) = std::fs::create_dir_all(&dir) {
            self.set_status(
                "Error",
                format!("Could not create {label} at {}: {e}", dir.display()),
                Tone::Error,
            );
            return;
        }
        self.pending.push(External::OpenPath(dir.clone()));
        self.set_status(
            "Launcher",
            format!("Opened {label}: {}", dir.display()),
            Tone::Info,
        );
    }

    fn persist(&mut self, ok_message: &str) {
        self.config.sanitize();
        match self.config.save(&self.paths.own) {
            Ok(()) => {
                let msg = format!("{ok_message} Saved to {}.", self.paths.own.display());
                self.set_status("Settings", msg, Tone::Ok);
            }
            Err(e) => self.set_status(
                "Error",
                format!("Could not save {}: {e}", self.paths.own.display()),
                Tone::Error,
            ),
        }
    }

    // -- painting -----------------------------------------------------------

    fn compute_layout(&self, r: &Renderer, w: i32, h: i32) -> Layout {
        let m = r.metrics();
        let top_h = m.px(theme::TOP_BAR_H);
        let rail_w = m.px(theme::RAIL_W);
        let pad = m.px(theme::CONTENT_PAD);
        let top_bar = Rect::new(0, 0, w, top_h);
        let rail = Rect::new(0, top_bar.bottom(), rail_w, (h - top_bar.bottom()).max(0));
        let content = Rect::new(
            rail.right(),
            top_bar.bottom(),
            (w - rail.right()).max(0),
            (h - top_bar.bottom()).max(0),
        );
        let inner = content.inset(pad, pad);
        Layout {
            w,
            h,
            m,
            top_bar,
            rail,
            content,
            inner,
        }
    }

    /// Paint one frame into `r`. Rebuilds the hit-region table from the same layout pass.
    pub fn paint(&mut self, r: &mut Renderer, w: i32, h: i32) {
        self.hits.clear();
        r.clear(theme::BG);
        let layout = self.compute_layout(r, w, h);
        self.paint_top_bar(r, &layout);
        self.paint_rail(r, &layout);
        let saved = r.push_clip(layout.content);
        match self.screen {
            Screen::Home => self.paint_home(r, &layout),
            Screen::Logs => self.paint_logs(r, &layout),
            Screen::Settings => self.paint_settings(r, &layout),
            other => self.paint_placeholder(r, &layout, other),
        }
        r.pop_clip(saved);
        self.layout = Some(layout);
    }

    fn register(&mut self, rect: Rect, action: Action) {
        self.hits.push(Hit { rect, action });
    }

    fn button_state(&self, action: Action) -> (bool, bool) {
        let hovered = self.hover == Some(action);
        let pressed = hovered && self.pressed == Some(action);
        (hovered, pressed)
    }

    fn button(
        &mut self,
        r: &mut Renderer,
        rect: Rect,
        label: &str,
        kind: ButtonKind,
        role: FontRole,
        action: Action,
    ) {
        let m = r.metrics();
        let (hovered, pressed) = self.button_state(action);
        let (bg, fg, border) = match kind {
            ButtonKind::Primary => {
                let bg = if pressed {
                    theme::ACCENT_PRESSED
                } else if hovered {
                    theme::ACCENT_HOVER
                } else {
                    theme::ACCENT
                };
                (bg, theme::BG, None)
            }
            ButtonKind::Secondary => {
                let bg = if pressed {
                    theme::RAISED
                } else if hovered {
                    theme::HOVER
                } else {
                    theme::RAISED
                };
                (bg, theme::TEXT, Some(theme::BORDER))
            }
        };
        let radius = m.px(theme::RADIUS_BUTTON);
        r.fill_round_rect(rect, radius, bg);
        if let Some(b) = border {
            r.stroke_round_rect(rect, radius, b, 1);
        }
        r.text(label, rect, role, fg, Align::Center);
        self.register(rect, action);
    }

    fn button_width(&mut self, r: &mut Renderer, label: &str) -> i32 {
        let m = r.metrics();
        r.text_width(label, FontRole::BodySemibold) + m.px(28)
    }

    fn paint_card(&mut self, r: &mut Renderer, rect: Rect) {
        let m = r.metrics();
        let radius = m.px(theme::RADIUS_CARD);
        r.fill_round_rect(rect, radius, theme::PANEL);
        r.stroke_round_rect(rect, radius, theme::BORDER, 1);
    }

    fn paint_top_bar(&mut self, r: &mut Renderer, l: &Layout) {
        let m = l.m;
        let bar = l.top_bar;
        r.fill_rect(bar, theme::BG);
        r.line(bar.x, bar.bottom() - 1, bar.right(), bar.bottom() - 1, theme::BORDER);

        // Brand: accent ring + "ojbs" + muted "launcher".
        let pad = m.px(20);
        let logo_size = m.px(26);
        let logo = Rect::new(
            bar.x + pad,
            bar.y + (bar.h - logo_size) / 2,
            logo_size,
            logo_size,
        );
        r.fill_round_rect(logo, m.px(7), theme::ACCENT);
        let hole = m.px(10);
        r.fill_round_rect(
            Rect::new(
                logo.x + (logo.w - hole) / 2,
                logo.y + (logo.h - hole) / 2,
                hole,
                hole,
            ),
            m.px(3),
            theme::BG,
        );
        let brand_x = logo.right() + m.px(10);
        let brand_w = r.text_width(theme::BRAND, FontRole::Brand);
        r.text(
            theme::BRAND,
            Rect::new(brand_x, bar.y, brand_w + m.px(4), bar.h),
            FontRole::Brand,
            theme::TEXT,
            Align::Left,
        );
        let sub_x = brand_x + brand_w + m.px(8);
        r.text(
            "launcher",
            Rect::new(sub_x, bar.y, m.px(100), bar.h),
            FontRole::Caption,
            theme::TEXT_MUTED,
            Align::Left,
        );

        // Account chip placeholder (top right).
        let account_label = if self.config.account.mode == "offline" {
            self.config.account.offline_name.clone()
        } else {
            "Guest".to_string()
        };
        let chip_h = m.px(32);
        let chip_w = m.px(34) + r.text_width(&account_label, FontRole::BodySemibold) + m.px(36);
        let chip = Rect::new(
            bar.right() - pad - chip_w,
            bar.y + (bar.h - chip_h) / 2,
            chip_w,
            chip_h,
        );
        let (hovered, pressed) = self.button_state(Action::AccountChip);
        let chip_bg = if pressed {
            theme::RAISED
        } else if hovered {
            theme::HOVER
        } else {
            theme::RAISED
        };
        r.fill_round_rect(chip, chip_h / 2, chip_bg);
        r.stroke_round_rect(chip, chip_h / 2, theme::BORDER, 1);
        let avatar_r = m.px(11);
        let avatar_cx = chip.x + m.px(14) + avatar_r;
        let avatar_cy = chip.y + chip.h / 2;
        r.fill_circle(avatar_cx, avatar_cy, avatar_r, theme::ACCENT);
        let name_x = avatar_cx + avatar_r + m.px(8);
        let name_w = r.text_width(&account_label, FontRole::BodySemibold);
        r.text(
            &account_label,
            Rect::new(name_x, chip.y, name_w + m.px(2), chip.h),
            FontRole::BodySemibold,
            theme::TEXT,
            Align::Left,
        );
        // Chevron "v".
        let cx = chip.right() - m.px(16);
        let cy = chip.y + chip.h / 2;
        let arm = m.px(4);
        let drop = m.px(2);
        r.line(cx - arm, cy - drop, cx, cy + drop, theme::TEXT_DIM);
        r.line(cx, cy + drop, cx + arm, cy - drop, theme::TEXT_DIM);
        self.register(chip, Action::AccountChip);
    }

    fn paint_rail(&mut self, r: &mut Renderer, l: &Layout) {
        let m = l.m;
        let rail = l.rail;
        r.fill_rect(rail, theme::PANEL);
        r.line(rail.right() - 1, rail.y, rail.right() - 1, rail.bottom(), theme::BORDER);

        let side = m.px(10);
        let item_h = m.px(theme::RAIL_ITEM_H);
        let gap = m.px(6);
        let mut y = rail.y + m.px(16);
        for screen in Screen::TOP {
            let row = Rect::new(rail.x + side, y, rail.w - side * 2, item_h);
            self.paint_rail_item(r, row, screen);
            y += item_h + gap;
        }

        // Bottom: Settings above the version caption.
        let caption_h = m.px(22);
        let caption_y = rail.bottom() - m.px(14) - caption_h;
        let settings_row = Rect::new(
            rail.x + side,
            caption_y - m.px(10) - item_h,
            rail.w - side * 2,
            item_h,
        );
        self.paint_rail_item(r, settings_row, Screen::Settings);
        r.text(
            theme::VERSION_LABEL,
            Rect::new(rail.x + m.px(20), caption_y, rail.w - m.px(30), caption_h),
            FontRole::Caption,
            theme::TEXT_MUTED,
            Align::Left,
        );
    }

    fn paint_rail_item(&mut self, r: &mut Renderer, row: Rect, screen: Screen) {
        let m = r.metrics();
        let action = Action::Nav(screen);
        let active = self.screen == screen;
        let (hovered, pressed) = self.button_state(action);
        let radius = m.px(8);
        if active || hovered {
            let bg = if pressed {
                theme::RAISED
            } else if hovered {
                theme::HOVER
            } else {
                theme::RAISED
            };
            r.fill_round_rect(row, radius, bg);
        }
        if active {
            let bar_w = m.px(3);
            let bar_h = (row.h - m.px(16)).max(m.px(8));
            r.fill_round_rect(
                Rect::new(row.x, row.y + (row.h - bar_h) / 2, bar_w, bar_h),
                m.px(2),
                theme::ACCENT,
            );
        }
        let icon_size = m.px(16);
        let icon = Rect::new(
            row.x + m.px(14),
            row.y + (row.h - icon_size) / 2,
            icon_size,
            icon_size,
        );
        let icon_color = if active {
            theme::ACCENT
        } else if hovered {
            theme::TEXT
        } else {
            theme::TEXT_DIM
        };
        paint_nav_icon(r, screen, icon, icon_color);
        let text_color = if active {
            theme::TEXT
        } else if hovered {
            theme::TEXT
        } else {
            theme::TEXT_DIM
        };
        let role = if active {
            FontRole::BodySemibold
        } else {
            FontRole::Body
        };
        let tx = icon.right() + m.px(12);
        r.text(
            screen.label(),
            Rect::new(tx, row.y, (row.right() - tx - m.px(8)).max(0), row.h),
            role,
            text_color,
            Align::Left,
        );
        self.register(row, action);
    }

    fn paint_screen_header(&mut self, r: &mut Renderer, l: &Layout, title: &str, subtitle: &str) -> i32 {
        let m = l.m;
        let inner = l.inner;
        let head_h = m.px(32);
        r.text(
            title,
            Rect::new(inner.x, inner.y, inner.w, head_h),
            FontRole::Heading,
            theme::TEXT,
            Align::Left,
        );
        let sub_h = m.px(18);
        let sub_y = inner.y + head_h + m.px(2);
        r.text(
            subtitle,
            Rect::new(inner.x, sub_y, inner.w, sub_h),
            FontRole::Caption,
            theme::TEXT_DIM,
            Align::Left,
        );
        sub_y + sub_h + m.px(10)
    }

    fn paint_disabled_button(&mut self, r: &mut Renderer, rect: Rect, label: &str, role: FontRole) {
        let m = r.metrics();
        let radius = m.px(theme::RADIUS_BUTTON);
        r.fill_round_rect(rect, radius, theme::PANEL);
        r.stroke_round_rect(rect, radius, theme::BORDER, 1);
        r.text(label, rect, role, theme::TEXT_MUTED, Align::Center);
    }

    fn chip_button(
        &mut self,
        r: &mut Renderer,
        rect: Rect,
        label: &str,
        active: bool,
        action: Action,
    ) {
        let m = r.metrics();
        let (hovered, pressed) = self.button_state(action);
        let (bg, fg) = if active {
            let bg = if pressed {
                theme::ACCENT_PRESSED
            } else if hovered {
                theme::ACCENT_HOVER
            } else {
                theme::ACCENT
            };
            (bg, theme::BG)
        } else {
            let bg = if pressed {
                theme::RAISED
            } else if hovered {
                theme::HOVER
            } else {
                theme::RAISED
            };
            (bg, theme::TEXT)
        };
        let radius = m.px(theme::RADIUS_BUTTON);
        r.fill_round_rect(rect, radius, bg);
        if !active {
            r.stroke_round_rect(rect, radius, theme::BORDER, 1);
        }
        r.text(label, rect, FontRole::BodySemibold, fg, Align::Center);
        self.register(rect, action);
    }

    fn state_pill(&self) -> (&'static str, COLORREF) {
        match &self.launch {
            LaunchState::Idle => ("READY", theme::SUCCESS),
            LaunchState::Preparing { .. } => ("PREPARING", theme::ACCENT),
            LaunchState::Launching { .. } => ("LAUNCHING", theme::ACCENT),
            LaunchState::Running { .. } => ("RUNNING", theme::SUCCESS),
            LaunchState::Exiting { .. } => ("STOPPING", theme::WARNING),
            LaunchState::Exited { cancelled: true, .. } => ("STOPPED", theme::TEXT_DIM),
            LaunchState::Exited { .. } => ("EXITED", theme::WARNING),
            LaunchState::Failed { .. } => ("FAILED", theme::DANGER),
        }
    }

    fn session_clock_text(&self) -> String {
        match &self.launch {
            LaunchState::Idle => "no session".to_string(),
            LaunchState::Preparing { started, .. } | LaunchState::Launching { started } => {
                format_mmss(started.elapsed().as_secs())
            }
            LaunchState::Running { started, .. } | LaunchState::Exiting { started, .. } => {
                format_mmss(started.elapsed().as_secs())
            }
            LaunchState::Exited { secs, .. } => format_mmss(*secs as u64),
            LaunchState::Failed { .. } => "failed".to_string(),
        }
    }

    fn progress_caption(&self) -> String {
        match &self.launch {
            LaunchState::Preparing {
                stage, progress, ..
            } => match progress {
                Some((done, total)) if *total > 0 => progress_text(*stage, *done, *total),
                _ => format!("{} — {}", stage.label(), stage_blurb(*stage)),
            },
            LaunchState::Launching { .. } => "Spawn — starting the JVM…".to_string(),
            LaunchState::Running { pid, java, .. } => {
                format!("Running — pid {pid} · {}", short_java(java))
            }
            LaunchState::Exiting { pid, .. } => format!("Stopping — terminating pid {pid}…"),
            _ => String::new(),
        }
    }

    fn paint_home(&mut self, r: &mut Renderer, l: &Layout) {
        let m = l.m;
        let inner = l.inner;
        let pad = m.px(theme::CARD_PAD);
        let title = self.config.profile_name.clone();
        let version = self.config.version_id.clone();
        let memory = self.config.memory_mb;
        let resolution = self.config.resolution_summary();
        let agent = if self.config.java.agent_enabled {
            "agent on"
        } else {
            "agent off"
        };
        let status_title = self.status_title;
        let status = self.status.clone();
        let tone = self.status_tone;
        let lunar_line = lunar_summary(
            self.lunar_found,
            &self.lunar_defaults,
            &self.paths.lunar_settings,
        );
        let config_line = format!("Config: {}", self.paths.own.display());

        // ---- hero card ----------------------------------------------------
        let hero_h = m.px(238);
        let hero = Rect::new(inner.x, inner.y, inner.w, hero_h.min(inner.h.max(0)));
        self.paint_card(r, hero);

        // Eyebrow.
        let eyebrow_y = hero.y + pad;
        let eyebrow_h = m.px(16);
        r.text(
            &format!("MINECRAFT {}  ·  VANILLA", version.to_uppercase()),
            Rect::new(hero.x + pad, eyebrow_y, hero.w / 2, eyebrow_h),
            FontRole::CaptionSemibold,
            theme::ACCENT,
            Align::Left,
        );

        // State pill (top right).
        let (pill_text, pill_dot) = self.state_pill();
        let pill_h = m.px(24);
        let pill_w = m.px(14) * 2 + m.px(8) * 2 + r.text_width(pill_text, FontRole::CaptionSemibold);
        let pill = Rect::new(hero.right() - pad - pill_w, eyebrow_y - m.px(4), pill_w, pill_h);
        r.fill_round_rect(pill, pill_h / 2, theme::RAISED);
        let dot_r = m.px(4);
        let dot_cx = pill.x + m.px(12) + dot_r;
        let dot_cy = pill.y + pill.h / 2;
        r.fill_circle(dot_cx, dot_cy, dot_r, pill_dot);
        r.text(
            pill_text,
            Rect::new(dot_cx + dot_r + m.px(6), pill.y, pill.w, pill.h),
            FontRole::CaptionSemibold,
            theme::TEXT_DIM,
            Align::Left,
        );

        // Profile title.
        let title_y = eyebrow_y + eyebrow_h + m.px(10);
        let title_h = m.px(42);
        r.text(
            &title,
            Rect::new(hero.x + pad, title_y, hero.w - pad * 2, title_h),
            FontRole::Title,
            theme::TEXT,
            Align::Left,
        );

        // Sub line + meta line.
        let sub_y = title_y + title_h + m.px(4);
        let sub_h = m.px(22);
        r.text(
            &format!("Profile {title}  ·  Version {version}  ·  {agent}"),
            Rect::new(hero.x + pad, sub_y, hero.w - pad * 2, sub_h),
            FontRole::Body,
            theme::TEXT_DIM,
            Align::Left,
        );
        let meta_y = sub_y + sub_h + m.px(2);
        r.text(
            &format!("Heap {memory} MB  ·  {resolution}"),
            Rect::new(hero.x + pad, meta_y, hero.w - pad * 2, sub_h),
            FontRole::Body,
            theme::TEXT_DIM,
            Align::Left,
        );

        // Action row: PLAY/PLAY AGAIN/RETRY, STOP/CANCEL while busy, version chip, Settings.
        let btn_h = m.px(48);
        let btn_y = hero.bottom() - pad - btn_h;
        let play = Rect::new(hero.x + pad, btn_y, m.px(196), btn_h);
        let can_play = self.can_play();
        let play_label = match &self.launch {
            LaunchState::Exited { .. } => "PLAY AGAIN",
            LaunchState::Failed { .. } => "RETRY",
            _ => "PLAY",
        };
        if can_play {
            self.button(r, play, play_label, ButtonKind::Primary, FontRole::Brand, Action::Play);
        } else {
            self.paint_disabled_button(r, play, play_label, FontRole::Brand);
        }
        let mut next_x = play.right() + m.px(12);
        if self.launch_is_busy() {
            let stop = Rect::new(next_x, btn_y, m.px(132), btn_h);
            let running = matches!(
                self.launch,
                LaunchState::Running { .. } | LaunchState::Exiting { .. }
            );
            if self.cancel_requested {
                self.paint_disabled_button(r, stop, "STOPPING…", FontRole::BodySemibold);
            } else if running {
                self.button(
                    r,
                    stop,
                    "STOP",
                    ButtonKind::Secondary,
                    FontRole::BodySemibold,
                    Action::CancelLaunch,
                );
            } else {
                self.button(
                    r,
                    stop,
                    "CANCEL",
                    ButtonKind::Secondary,
                    FontRole::BodySemibold,
                    Action::CancelLaunch,
                );
            }
            next_x = stop.right() + m.px(12);
        }
        let chip = Rect::new(next_x, btn_y, m.px(128), btn_h);
        self.button(
            r,
            chip,
            &format!("{version}  ▾"),
            ButtonKind::Secondary,
            FontRole::BodySemibold,
            Action::VersionChip,
        );
        let settings = Rect::new(chip.right() + m.px(12), btn_y, m.px(120), btn_h);
        self.button(
            r,
            settings,
            "Settings",
            ButtonKind::Secondary,
            FontRole::BodySemibold,
            Action::GoSettings,
        );

        // ---- status strip -------------------------------------------------
        let gap = m.px(theme::CARD_GAP);
        let strip_h = m.px(156);
        let strip_y = hero.bottom() + gap;
        let strip = Rect::new(
            inner.x,
            strip_y,
            inner.w,
            strip_h.min((inner.bottom() - strip_y).max(0)),
        );
        self.paint_card(r, strip);

        let sx = strip.x + pad;
        let sy = strip.y + m.px(16);
        let row_h = m.px(22);
        let dot_color = tone_color(tone);
        let d_r = m.px(4);
        r.fill_circle(sx + d_r, sy + row_h / 2, d_r, dot_color);
        let title_x = sx + d_r * 2 + m.px(10);
        let title_w = r.text_width(status_title, FontRole::BodySemibold);
        r.text(
            status_title,
            Rect::new(title_x, sy, title_w + m.px(4), row_h),
            FontRole::BodySemibold,
            theme::TEXT,
            Align::Left,
        );
        let session = self.session_clock_text();
        let session_w = m.px(124);
        let session_x = strip.right() - pad - session_w;
        let msg_x = title_x + title_w + m.px(10);
        let msg_w = (session_x - m.px(12) - msg_x).max(0);
        r.text(
            &status,
            Rect::new(msg_x, sy, msg_w, row_h),
            FontRole::Body,
            theme::TEXT_DIM,
            Align::Left,
        );
        r.text(
            &session,
            Rect::new(session_x, sy, session_w, row_h),
            FontRole::Mono,
            theme::TEXT_DIM,
            Align::Right,
        );

        // Progress row + caption + last line, then the Lunar/config lines.
        let track_x = sx;
        let track_w = (strip.w - pad * 2).max(0);
        let bar_y = sy + row_h + m.px(8);
        let bar_h = m.px(8);
        let caption_y = bar_y + bar_h + m.px(6);
        let cap_h = m.px(18);
        let last_y = caption_y + m.px(20);
        if self.launch_is_busy() {
            let track = Rect::new(track_x, bar_y, track_w, bar_h);
            let radius = bar_h / 2;
            r.fill_round_rect(track, radius, theme::RAISED);
            let determinate = match &self.launch {
                LaunchState::Preparing {
                    progress: Some((done, total)),
                    ..
                } if *total > 0 => Some((*done, *total)),
                _ => None,
            };
            if let Some((done, total)) = determinate {
                let frac = (done as f32 / total as f32).clamp(0.0, 1.0);
                let fill_w = if done == 0 {
                    0
                } else {
                    ((track_w as f32) * frac).round().max(bar_h as f32) as i32
                };
                let fill_w = fill_w.clamp(0, track_w);
                if fill_w > 0 {
                    r.fill_round_rect(
                        Rect::new(track_x, bar_y, fill_w, bar_h),
                        radius,
                        theme::ACCENT,
                    );
                }
            } else {
                // Indeterminate pulse: 30% segment bouncing with the 33 ms timer.
                let seg_w = (track_w * 30 / 100).max(bar_h * 2).min(track_w.max(0));
                let phase = (self.pulse % 64) as i32;
                let tri = if phase < 32 { phase } else { 64 - phase };
                let x = track_x + (track_w - seg_w).max(0) * tri / 32;
                r.fill_round_rect(Rect::new(x, bar_y, seg_w, bar_h), radius, theme::ACCENT);
            }
            let caption = self.progress_caption();
            r.text(
                &caption,
                Rect::new(track_x, caption_y, track_w, cap_h),
                FontRole::Caption,
                theme::TEXT_DIM,
                Align::Left,
            );
            if let Some(last) = self.last_line.clone() {
                r.text(
                    &last,
                    Rect::new(track_x, last_y, track_w, cap_h),
                    FontRole::Mono,
                    theme::TEXT_MUTED,
                    Align::Left,
                );
            }
        } else {
            let last = self
                .last_line
                .clone()
                .unwrap_or_else(|| "No launch output yet.".to_string());
            r.text(
                &last,
                Rect::new(track_x, caption_y, track_w, cap_h),
                FontRole::Mono,
                theme::TEXT_MUTED,
                Align::Left,
            );
        }

        let lunar_y = sy + m.px(88);
        r.text(
            &lunar_line,
            Rect::new(sx, lunar_y, track_w, m.px(18)),
            FontRole::Caption,
            theme::TEXT_MUTED,
            Align::Left,
        );
        let config_y = lunar_y + m.px(20);
        r.text(
            &config_line,
            Rect::new(sx, config_y, track_w, m.px(20)),
            FontRole::Mono,
            theme::TEXT_MUTED,
            Align::Left,
        );

        // ---- failure card (Failed only) / footer ----------------------------
        let failure = match &self.launch {
            LaunchState::Failed {
                stage,
                message,
                tail,
            } => Some((*stage, message.clone(), tail.last().cloned())),
            _ => None,
        };
        if let Some((stage, message, tail_last)) = failure {
            let card_y = strip.bottom() + gap;
            let card_h = m.px(176).min((inner.bottom() - card_y).max(0));
            if card_h >= m.px(120) {
                let card = Rect::new(inner.x, card_y, inner.w, card_h);
                self.paint_card(r, card);
                let fx = card.x + pad;
                let fw = (card.w - pad * 2).max(0);
                let mut fy = card.y + m.px(14);
                r.text(
                    &format!("LAUNCH FAILED  ·  {}", stage.label().to_uppercase()),
                    Rect::new(fx, fy, fw, m.px(16)),
                    FontRole::CaptionSemibold,
                    theme::DANGER,
                    Align::Left,
                );
                fy += m.px(16) + m.px(8);
                let msg_h = m.px(40);
                r.text_block(&message, Rect::new(fx, fy, fw, msg_h), FontRole::Body, theme::TEXT);
                fy += msg_h + m.px(4);
                if let Some(last) = &tail_last {
                    r.text(
                        last,
                        Rect::new(fx, fy, fw, m.px(18)),
                        FontRole::Mono,
                        theme::TEXT_MUTED,
                        Align::Left,
                    );
                }
                fy += m.px(18) + m.px(10);
                let btn_h = m.px(34);
                let mut bx = fx;
                for (label, action, kind) in [
                    ("Copy info", Action::CopyInfo, ButtonKind::Secondary),
                    ("Open logs", Action::OpenLogsFolder, ButtonKind::Secondary),
                    ("Retry", Action::Play, ButtonKind::Primary),
                ] {
                    let w = if kind == ButtonKind::Primary {
                        m.px(96)
                    } else {
                        self.button_width(r, label)
                    };
                    let rect = Rect::new(bx, fy, w, btn_h);
                    self.button(r, rect, label, kind, FontRole::BodySemibold, action);
                    bx += w + m.px(8);
                }
                let hint = "Copy info includes the last 15 log lines.";
                let hint_w = r.text_width(hint, FontRole::Caption);
                if bx + m.px(12) + hint_w <= card.right() - pad {
                    r.text(
                        hint,
                        Rect::new(
                            card.right() - pad - hint_w - m.px(2),
                            fy,
                            hint_w + m.px(4),
                            btn_h,
                        ),
                        FontRole::Caption,
                        theme::TEXT_MUTED,
                        Align::Right,
                    );
                }
            }
        } else {
            let footer_y = strip.bottom() + m.px(16);
            if footer_y + m.px(18) <= inner.bottom() {
                r.text(
                    &format!("{}  ·  pure Win32/GDI  ·  launch worker live", theme::VERSION_LABEL),
                    Rect::new(inner.x + m.px(4), footer_y, inner.w - m.px(8), m.px(18)),
                    FontRole::Caption,
                    theme::TEXT_MUTED,
                    Align::Left,
                );
            }
        }
    }

    fn paint_logs(&mut self, r: &mut Renderer, l: &Layout) {
        let m = l.m;
        let inner = l.inner;
        let mut y = self.paint_screen_header(r, l, "Logs", Screen::Logs.subtitle());

        // Toolbar: filter chips on the left, Open logs folder on the right.
        let chip_h = m.px(30);
        let mut cx = inner.x;
        for filter in [LogFilter::All, LogFilter::Launcher, LogFilter::Game] {
            let label = filter.label();
            let active = self.log_filter == filter;
            let w = m.px(28) + r.text_width(label, FontRole::BodySemibold);
            let rect = Rect::new(cx, y, w, chip_h);
            self.chip_button(r, rect, label, active, Action::LogFilter(filter));
            cx = rect.right() + m.px(8);
        }
        let open_label = "Open logs folder";
        let ow = self.button_width(r, open_label);
        let open_rect = Rect::new(inner.right() - ow, y, ow, chip_h);
        self.button(
            r,
            open_rect,
            open_label,
            ButtonKind::Secondary,
            FontRole::BodySemibold,
            Action::OpenLogsFolder,
        );
        // Count caption between chips and the open button, when it fits.
        let counts = format!(
            "{} shown · {} kept (cap {})",
            self.filtered_logs().len(),
            self.logs.len(),
            LOG_CAP
        );
        let counts_x = cx + m.px(12);
        let counts_w = (open_rect.x - m.px(12) - counts_x).max(0);
        if counts_w > m.px(120) {
            r.text(
                &counts,
                Rect::new(counts_x, y, counts_w, chip_h),
                FontRole::Caption,
                theme::TEXT_MUTED,
                Align::Left,
            );
        }
        y += chip_h + m.px(10);

        // Dark log surface, bottom-aligned so the newest line is always visible.
        let log_rect = Rect::new(inner.x, y, inner.w, (inner.bottom() - y).max(0));
        if log_rect.h < m.px(40) {
            return;
        }
        r.fill_round_rect(log_rect, m.px(theme::RADIUS_CARD), theme::LOG_BG);
        r.stroke_round_rect(log_rect, m.px(theme::RADIUS_CARD), theme::BORDER, 1);
        let line_h = m.px(18);
        let text_pad = m.px(12);
        let viewport = log_rect.inset(text_pad, text_pad);
        let rows = (viewport.h / line_h).max(0) as usize;
        if rows == 0 || viewport.w <= 0 {
            return;
        }
        let entries = self.filtered_logs();
        let saved = r.push_clip(viewport);
        let mut ly = viewport.y;
        if entries.is_empty() {
            let hint = if self.logs.is_empty() {
                "No log lines yet. Press Play on Home to start a launch."
            } else {
                "No lines match this filter."
            };
            r.text(
                hint,
                Rect::new(viewport.x, ly, viewport.w, line_h),
                FontRole::Mono,
                theme::TEXT_MUTED,
                Align::Left,
            );
        } else {
            let start = entries.len().saturating_sub(rows);
            for entry in &entries[start..] {
                let color = match entry.kind {
                    LogKind::Launcher => theme::LOG_FG,
                    LogKind::GameOut => theme::TEXT_DIM,
                    LogKind::GameErr => theme::DANGER,
                };
                r.text(
                    &entry.text,
                    Rect::new(viewport.x, ly, viewport.w, line_h),
                    FontRole::Mono,
                    color,
                    Align::Left,
                );
                ly += line_h;
            }
        }
        r.pop_clip(saved);
    }

    fn paint_placeholder(&mut self, r: &mut Renderer, l: &Layout, screen: Screen) {
        let m = l.m;
        let inner = l.inner;
        let y = self.paint_screen_header(r, l, screen.label(), screen.subtitle());
        let pad = m.px(theme::CARD_PAD);
        let card_h = m.px(300).min((inner.bottom() - y).max(0));
        let card = Rect::new(inner.x, y, inner.w, card_h);
        self.paint_card(r, card);

        let x = card.x + pad;
        let mut cy = card.y + pad;
        r.text(
            "PLANNED  ·  DAY 3–4",
            Rect::new(x, cy, card.w - pad * 2, m.px(16)),
            FontRole::CaptionSemibold,
            theme::ACCENT,
            Align::Left,
        );
        cy += m.px(16) + m.px(10);
        r.text(
            screen.placeholder_title(),
            Rect::new(x, cy, card.w - pad * 2, m.px(24)),
            FontRole::BodySemibold,
            theme::TEXT,
            Align::Left,
        );
        cy += m.px(24) + m.px(10);

        for bullet in screen.placeholder_bullets() {
            let d_r = m.px(3);
            r.fill_circle(x + d_r + m.px(2), cy + m.px(11), d_r, theme::TEXT_MUTED);
            r.text(
                bullet,
                Rect::new(x + m.px(18), cy, card.w - pad * 2 - m.px(18), m.px(22)),
                FontRole::Body,
                theme::TEXT_DIM,
                Align::Left,
            );
            cy += m.px(26);
        }

        if screen == Screen::Logs {
            // Preview of the dark log surface reserved for Mission Control lite.
            cy += m.px(6);
            let log_h = m.px(92);
            if cy + log_h <= card.bottom() - pad {
                let log = Rect::new(x, cy, card.w - pad * 2, log_h);
                r.fill_round_rect(log, m.px(theme::RADIUS_BUTTON), theme::LOG_BG);
                r.stroke_round_rect(log, m.px(theme::RADIUS_BUTTON), theme::BORDER, 1);
                let lines = [
                    "launcher  waiting for Day 3 worker",
                    "game      stdout / stderr stream placeholder",
                    "logs      %APPDATA%\\ojbs\\logs\\",
                ];
                let mut ly = log.y + m.px(12);
                for line in lines {
                    r.text(
                        line,
                        Rect::new(log.x + m.px(14), ly, log.w - m.px(28), m.px(20)),
                        FontRole::Mono,
                        theme::LOG_FG,
                        Align::Left,
                    );
                    ly += m.px(22);
                }
            }
        } else {
            cy += m.px(6);
            r.text(
                "Use the rail to return to Home or Settings in this shell.",
                Rect::new(x, cy, card.w - pad * 2, m.px(18)),
                FontRole::Caption,
                theme::TEXT_MUTED,
                Align::Left,
            );
        }
    }

    fn paint_settings(&mut self, r: &mut Renderer, l: &Layout) {
        let m = l.m;
        let inner = l.inner;
        let pad = m.px(16);

        let memory = self.config.memory_mb;
        let version = self.config.version_id.clone();
        let profile = self.config.profile_name.clone();
        let game_dir = self.config.effective_game_dir();
        let own_path = self.paths.own.display().to_string();
        let lunar_dir = self.paths.lunar_dir.display().to_string();
        let lunar_found = self.lunar_found;
        let lunar_mem = self.lunar_defaults.allocated_memory_mb;

        let mut y = self.paint_screen_header(r, l, "Settings", Screen::Settings.subtitle());

        // ---- GAME card ----------------------------------------------------
        let row_h = m.px(36);
        let eyebrow_h = m.px(16);
        let hint_h = m.px(18);
        let game_h = pad + eyebrow_h + m.px(6) + row_h * 3 + m.px(2) + hint_h + m.px(14);
        let game = Rect::new(inner.x, y, inner.w, game_h);
        self.paint_card(r, game);
        let gx = game.x + pad;
        let gw = game.w - pad * 2;
        let mut gy = game.y + pad;
        r.text(
            "GAME",
            Rect::new(gx, gy, gw, eyebrow_h),
            FontRole::CaptionSemibold,
            theme::ACCENT,
            Align::Left,
        );
        gy += eyebrow_h + m.px(6);

        // Row 1: Allocated memory with stepper.
        let row1 = Rect::new(gx, gy, gw, row_h);
        r.text(
            "Allocated memory",
            Rect::new(row1.x, row1.y, m.px(200), row_h),
            FontRole::Body,
            theme::TEXT_DIM,
            Align::Left,
        );
        let step = m.px(34);
        let value_w = m.px(112);
        let plus = Rect::new(row1.right() - step, row1.y + (row_h - step) / 2, step, step);
        let minus = Rect::new(
            plus.x - m.px(6) - value_w - m.px(6) - step,
            plus.y,
            step,
            step,
        );
        let value = Rect::new(minus.right() + m.px(6), row1.y, value_w, row_h);
        let can_down = memory > MEMORY_MIN_MB;
        let can_up = memory < MEMORY_MAX_MB;
        self.stepper_button(r, minus, "-", Action::MemoryDown, can_down);
        r.text(
            &format!("{memory} MB"),
            value,
            FontRole::BodySemibold,
            theme::TEXT,
            Align::Center,
        );
        self.stepper_button(r, plus, "+", Action::MemoryUp, can_up);
        gy += row_h;

        // Row 2: Game directory.
        let row2 = Rect::new(gx, gy, gw, row_h);
        r.text(
            "Game directory",
            Rect::new(row2.x, row2.y, m.px(200), row_h),
            FontRole::Body,
            theme::TEXT_DIM,
            Align::Left,
        );
        let val_x = row2.x + m.px(180);
        r.text(
            &game_dir,
            Rect::new(val_x, row2.y, row2.right() - val_x, row_h),
            FontRole::Mono,
            theme::TEXT_DIM,
            Align::Right,
        );
        gy += row_h;

        // Row 3: version / profile.
        let row3 = Rect::new(gx, gy, gw, row_h);
        r.text(
            "Version / profile",
            Rect::new(row3.x, row3.y, m.px(200), row_h),
            FontRole::Body,
            theme::TEXT_DIM,
            Align::Left,
        );
        r.text(
            &format!("{version}  ·  {profile}"),
            Rect::new(val_x, row3.y, row3.right() - val_x, row_h),
            FontRole::BodySemibold,
            theme::TEXT,
            Align::Right,
        );
        gy += row_h + m.px(2);

        let lunar_mem_text = match lunar_mem {
            Some(mb) => format!("{mb} MB"),
            None => "not found".to_string(),
        };
        r.text(
            &format!(
                "Steps of {MEMORY_STEP_MB} MB ({MEMORY_MIN_MB}–{MEMORY_MAX_MB}). Lunar launcher.json allocatedMemory: {lunar_mem_text} (read-only default)."
            ),
            Rect::new(gx, gy, gw, hint_h),
            FontRole::Caption,
            theme::TEXT_MUTED,
            Align::Left,
        );

        // ---- LAUNCHER card ------------------------------------------------
        y = game.bottom() + m.px(10);
        let btn_h = m.px(34);
        let path_h = m.px(18);
        let launcher_h = pad + eyebrow_h + m.px(6) + btn_h + m.px(8) + btn_h + m.px(8) + path_h + m.px(14);
        let launcher = Rect::new(inner.x, y, inner.w, launcher_h);
        self.paint_card(r, launcher);
        let lx = launcher.x + pad;
        let lw = launcher.w - pad * 2;
        let mut ly = launcher.y + pad;
        r.text(
            "LAUNCHER",
            Rect::new(lx, ly, lw, eyebrow_h),
            FontRole::CaptionSemibold,
            theme::ACCENT,
            Align::Left,
        );
        ly += eyebrow_h + m.px(6);

        let mut bx = lx;
        for (label, action) in [
            ("Open data folder", Action::OpenDataFolder),
            ("Open logs folder", Action::OpenLogsFolder),
            ("Open Lunar folder", Action::OpenLunarFolder),
        ] {
            let w = self.button_width(r, label);
            let rect = Rect::new(bx, ly, w, btn_h);
            self.button(r, rect, label, ButtonKind::Secondary, FontRole::BodySemibold, action);
            bx += w + m.px(8);
        }
        ly += btn_h + m.px(8);

        let reset_label = "Reset from Lunar defaults";
        let rw = self.button_width(r, reset_label);
        let reset = Rect::new(lx, ly, rw, btn_h);
        self.button(
            r,
            reset,
            reset_label,
            ButtonKind::Secondary,
            FontRole::BodySemibold,
            Action::ResetFromLunar,
        );
        let lunar_state = if lunar_found {
            "Lunar folder found — read-only"
        } else {
            "Lunar folder not found — built-in defaults"
        };
        let state_x = reset.right() + m.px(12);
        r.text(
            lunar_state,
            Rect::new(state_x, ly, (launcher.right() - pad - state_x).max(0), btn_h),
            FontRole::Caption,
            if lunar_found { theme::SUCCESS } else { theme::TEXT_MUTED },
            Align::Left,
        );
        ly += btn_h + m.px(8);

        r.text(
            &own_path,
            Rect::new(lx, ly, lw, path_h),
            FontRole::Mono,
            theme::TEXT_MUTED,
            Align::Left,
        );

        // ---- ABOUT card ---------------------------------------------------
        y = launcher.bottom() + m.px(10);
        let line_h = m.px(20);
        let about_h = pad + eyebrow_h + m.px(6) + line_h * 2 + m.px(14);
        let about = Rect::new(inner.x, y, inner.w, about_h);
        self.paint_card(r, about);
        let ax = about.x + pad;
        let aw = about.w - pad * 2;
        let mut ay = about.y + pad;
        r.text(
            "ABOUT",
            Rect::new(ax, ay, aw, eyebrow_h),
            FontRole::CaptionSemibold,
            theme::ACCENT,
            Align::Left,
        );
        ay += eyebrow_h + m.px(6);
        r.text(
            &format!(
                "{}  ·  pure Win32/GDI (windows 0.58)  ·  Minecraft {version}  ·  profile {profile}",
                theme::VERSION_LABEL
            ),
            Rect::new(ax, ay, aw, line_h),
            FontRole::Caption,
            theme::TEXT_DIM,
            Align::Left,
        );
        ay += line_h;
        let scale_pct = (m.scale() * 100.0).round() as i32;
        let lunar_about = if lunar_found {
            format!("found at {lunar_dir}")
        } else {
            "not found".to_string()
        };
        r.text(
            &format!(
                "Client {}×{} px at {} DPI ({}%)  ·  Lunar: {}",
                l.w, l.h, m.dpi(), scale_pct, lunar_about
            ),
            Rect::new(ax, ay, aw, line_h),
            FontRole::Caption,
            theme::TEXT_MUTED,
            Align::Left,
        );
    }

    fn stepper_button(
        &mut self,
        r: &mut Renderer,
        rect: Rect,
        glyph: &str,
        action: Action,
        enabled: bool,
    ) {
        let m = r.metrics();
        let (hovered, pressed) = if enabled {
            self.button_state(action)
        } else {
            (false, false)
        };
        let bg = if !enabled {
            theme::PANEL
        } else if pressed {
            theme::RAISED
        } else if hovered {
            theme::HOVER
        } else {
            theme::RAISED
        };
        let fg = if !enabled {
            theme::TEXT_MUTED
        } else {
            theme::TEXT
        };
        let radius = m.px(theme::RADIUS_BUTTON);
        r.fill_round_rect(rect, radius, bg);
        r.stroke_round_rect(rect, radius, theme::BORDER, 1);
        r.text(glyph, rect, FontRole::Brand, fg, Align::Center);
        if enabled {
            self.register(rect, action);
        }
    }
}

/// One memory-stepper click, clamped to the supported range.
pub fn step_memory(current: u32, delta: i32) -> u32 {
    let next = current as i64 + delta as i64;
    next.clamp(MEMORY_MIN_MB as i64, MEMORY_MAX_MB as i64) as u32
}

fn tone_color(tone: Tone) -> COLORREF {
    match tone {
        Tone::Idle | Tone::Ok => theme::SUCCESS,
        Tone::Info => theme::ACCENT,
        Tone::Warn => theme::WARNING,
        Tone::Error => theme::DANGER,
    }
}

fn stage_blurb(stage: Stage) -> &'static str {
    match stage {
        Stage::Account => "resolving account",
        Stage::Libraries => "resolving libraries",
        Stage::Natives => "extracting natives",
        Stage::Assets => "checking assets",
        Stage::Java => "checking Java 8 runtime",
        Stage::Plan => "assembling launch command",
        Stage::Spawn => "starting the JVM",
    }
}

fn progress_text(stage: Stage, done: u64, total: u64) -> String {
    let done_c = done.min(total);
    let verb = if stage == Stage::Assets {
        "checked"
    } else {
        "done"
    };
    format!(
        "{} — {done_c} / {total} {verb} ({}%)",
        stage.label(),
        done_c * 100 / total
    )
}

fn stage_status_line(stage: Stage, progress: Option<(u64, u64)>) -> String {
    match progress {
        Some((done, total)) if total > 0 => progress_text(stage, done, total),
        _ => format!("{} — {}", stage.label(), stage_blurb(stage)),
    }
}

fn short_java(java: &str) -> &str {
    java.rsplit(['\\', '/'])
        .next()
        .filter(|s| !s.is_empty())
        .unwrap_or(java)
}

fn format_mmss(secs: u64) -> String {
    format!("{:02}:{:02}", secs / 60, secs % 60)
}

fn lunar_summary(found: bool, lunar: &LunarLauncherSettings, path: &std::path::Path) -> String {
    if !found {
        return format!(
            "Lunar launcher.json not found at {} — using built-in defaults (2048 MB).",
            path.display()
        );
    }
    let mem = lunar
        .allocated_memory_mb
        .map(|mb| format!("{mb} MB"))
        .unwrap_or_else(|| "unset".to_string());
    let dir = lunar
        .game_directory
        .as_ref()
        .map(|p| p.display().to_string())
        .unwrap_or_else(|| "unset".to_string());
    format!("Lunar defaults (read-only): allocatedMemory {mem}  ·  gameDirectory {dir}")
}

/// Small geometric rail glyphs, drawn inside `r` (16 DIP square) with `color`.
fn paint_nav_icon(r: &mut Renderer, screen: Screen, rect: Rect, color: COLORREF) {
    let m = r.metrics();
    let t = m.px(2).max(1);
    let x = rect.x;
    let y = rect.y;
    let w = rect.w;
    let h = rect.h;
    match screen {
        Screen::Home => {
            // Outline body + inner door.
            r.stroke_round_rect(rect, m.px(4), color, t);
            let inset = m.px(5);
            r.fill_round_rect(
                Rect::new(x + inset, y + inset + m.px(2), w - inset * 2, h - inset * 2 - m.px(2)),
                m.px(2),
                color,
            );
        }
        Screen::Profiles => {
            // Three list bars with a leading dot on the first.
            let bar_h = t.max(m.px(2));
            let rows = [0.28, 0.5, 0.74];
            for (i, frac) in rows.iter().enumerate() {
                let by = y + (h as f32 * frac) as i32 - bar_h / 2;
                let start = if i == 0 { x + m.px(5) } else { x };
                if i == 0 {
                    r.fill_circle(x + m.px(2), by + bar_h / 2, m.px(2).max(1), color);
                }
                r.fill_round_rect(
                    Rect::new(start, by, (x + w - start).max(0), bar_h),
                    bar_h / 2,
                    color,
                );
            }
        }
        Screen::Servers => {
            // Two stacked server slabs.
            let slab_h = m.px(6);
            let gap = m.px(2);
            for i in 0..2 {
                let sy = y + i * (slab_h + gap) + m.px(1);
                let slab = Rect::new(x, sy, w, slab_h);
                r.stroke_round_rect(slab, m.px(2), color, 1);
                r.fill_circle(x + m.px(4), sy + slab_h / 2, m.px(2).max(1), color);
            }
        }
        Screen::Logs => {
            // Bullet + line rows.
            let bar_h = t.max(m.px(2));
            for i in 0..3 {
                let cy = y + m.px(2) + i * ((h - m.px(4)) / 2);
                r.fill_circle(x + m.px(2), cy, m.px(2).max(1), color);
                r.fill_round_rect(
                    Rect::new(x + m.px(6), cy - bar_h / 2, (w - m.px(6)).max(0), bar_h),
                    bar_h / 2,
                    color,
                );
            }
        }
        Screen::Settings => {
            // Ring with a hub.
            let cx = x + w / 2;
            let cy = y + h / 2;
            let rad = w.min(h) / 2;
            r.stroke_circle(cx, cy, rad - t.max(1) / 2, color, t);
            r.fill_circle(cx, cy, m.px(3).max(1), color);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gui::config::{ConfigPaths, GuiConfig};
    use std::path::Path;
    use std::sync::atomic::{AtomicU32, Ordering};

    static NEXT: AtomicU32 = AtomicU32::new(0);

    struct TempRoot(PathBuf);

    impl TempRoot {
        fn new(tag: &str) -> Self {
            let n = NEXT.fetch_add(1, Ordering::Relaxed);
            let dir = std::env::temp_dir().join(format!(
                "ojbs-gui-app-{}-{}-{}",
                std::process::id(),
                tag,
                n
            ));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }
    }

    impl Drop for TempRoot {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn test_paths(root: &Path) -> ConfigPaths {
        let lunar_dir = root.join("lunar");
        ConfigPaths {
            own: root.join("appdata").join("ojbs").join("launcher.json"),
            data_dir: root.join("appdata").join("ojbs"),
            logs_dir: root.join("appdata").join("ojbs").join("logs"),
            lunar_settings: crate::profile::launcher_settings_path(&lunar_dir),
            lunar_dir,
        }
    }

    fn write_lunar(paths: &ConfigPaths, memory: u32, game_dir: &str) {
        let settings = paths.lunar_settings.parent().unwrap();
        std::fs::create_dir_all(settings).unwrap();
        let doc = serde_json::json!({
            "settings": { "allocatedMemory": memory, "gameDirectory": game_dir }
        });
        std::fs::write(&paths.lunar_settings, serde_json::to_vec(&doc).unwrap()).unwrap();
    }

    #[test]
    fn screen_metadata_is_complete() {
        assert_eq!(Screen::TOP.len(), 4);
        assert_eq!(Screen::TOP[0], Screen::Home);
        for s in [Screen::Home, Screen::Profiles, Screen::Servers, Screen::Logs, Screen::Settings] {
            assert!(!s.label().is_empty());
            assert!(!s.subtitle().is_empty());
        }
        assert!(Screen::Profiles.placeholder_bullets().len() >= 3);
        assert!(Screen::Servers.placeholder_bullets().len() >= 3);
        assert!(Screen::Logs.placeholder_bullets().len() >= 3);
    }

    #[test]
    fn step_memory_clamps_and_steps() {
        assert_eq!(step_memory(3072, 256), 3328);
        assert_eq!(step_memory(3072, -256), 2816);
        assert_eq!(step_memory(MEMORY_MIN_MB, -256), MEMORY_MIN_MB);
        assert_eq!(step_memory(MEMORY_MAX_MB, 256), MEMORY_MAX_MB);
        assert_eq!(step_memory(MEMORY_MIN_MB, 0), MEMORY_MIN_MB);
    }

    #[test]
    fn app_starts_on_home_with_lunar_defaults_and_nav_switches() {
        let root = TempRoot::new("nav");
        let paths = test_paths(&root.0);
        write_lunar(&paths, 3072, r"C:\mc");
        let cfg = GuiConfig::load(&paths.own, &paths.lunar_settings);
        let mut app = App::new(cfg, paths.clone());
        assert_eq!(app.screen, Screen::Home);
        assert_eq!(app.config.memory_mb, 3072);
        assert_eq!(app.status_tone, Tone::Idle);
        assert!(!paths.own.exists());

        app.perform(Action::Nav(Screen::Profiles));
        assert_eq!(app.screen, Screen::Profiles);
        app.perform(Action::GoSettings);
        assert_eq!(app.screen, Screen::Settings);
        app.perform(Action::Nav(Screen::Logs));
        assert_eq!(app.screen, Screen::Logs);
    }

    #[test]
    fn memory_stepper_persists_own_config_only() {
        let root = TempRoot::new("mem");
        let paths = test_paths(&root.0);
        write_lunar(&paths, 3072, r"C:\mc");
        let lunar_before = std::fs::read(&paths.lunar_settings).unwrap();
        let cfg = GuiConfig::load(&paths.own, &paths.lunar_settings);
        let mut app = App::new(cfg, paths.clone());

        app.perform(Action::MemoryUp);
        assert_eq!(app.config.memory_mb, 3328);
        assert_eq!(app.status_tone, Tone::Ok);
        assert!(paths.own.is_file());
        let saved = GuiConfig::load(&paths.own, &paths.lunar_settings);
        assert_eq!(saved.memory_mb, 3328);
        assert_eq!(saved.game_dir, r"C:\mc");

        app.perform(Action::MemoryDown);
        app.perform(Action::MemoryDown);
        assert_eq!(app.config.memory_mb, 2816);
        assert_eq!(
            GuiConfig::load(&paths.own, &paths.lunar_settings).memory_mb,
            2816
        );
        assert_eq!(
            std::fs::read(&paths.lunar_settings).unwrap(),
            lunar_before,
            "Lunar launcher.json is read-only"
        );
    }

    #[test]
    fn reset_restores_lunar_defaults_and_saves() {
        let root = TempRoot::new("reset");
        let paths = test_paths(&root.0);
        write_lunar(&paths, 3072, r"C:\mc");
        let mut cfg = GuiConfig::load(&paths.own, &paths.lunar_settings);
        cfg.memory_mb = 8192;
        cfg.game_dir = r"D:\other".to_string();
        let mut app = App::new(cfg, paths.clone());

        app.perform(Action::ResetFromLunar);
        assert_eq!(app.config.memory_mb, 3072);
        assert_eq!(app.config.game_dir, r"C:\mc");
        let saved = GuiConfig::load(&paths.own, &paths.lunar_settings);
        assert_eq!(saved.memory_mb, 3072);
        assert_eq!(saved.game_dir, r"C:\mc");
    }

    #[test]
    fn placeholders_report_status_and_folders_queue_external_opens() {
        let root = TempRoot::new("ext");
        let paths = test_paths(&root.0);
        let cfg = GuiConfig::load(&paths.own, &paths.lunar_settings);
        let mut app = App::new(cfg, paths.clone());

        app.perform(Action::OpenLogsFolder);
        assert!(paths.logs_dir.is_dir(), "logs folder created on demand");
        assert_eq!(
            app.take_external(),
            vec![External::OpenPath(paths.logs_dir.clone())]
        );
        assert!(app.take_external().is_empty());

        // Lunar folder missing -> error, nothing queued.
        app.perform(Action::OpenLunarFolder);
        assert_eq!(app.status_tone, Tone::Error);
        assert!(app.take_external().is_empty());

        // Lunar folder present (fixture) -> queued read-only open.
        write_lunar(&paths, 2048, r"C:\mc");
        let cfg = GuiConfig::load(&paths.own, &paths.lunar_settings);
        let mut app = App::new(cfg, paths.clone());
        app.perform(Action::OpenLunarFolder);
        assert_eq!(
            app.take_external(),
            vec![External::OpenPath(paths.lunar_dir.clone())]
        );
    }

    #[test]
    fn config_paths_discover_keeps_lunar_paths_separate() {
        let paths = ConfigPaths::discover();
        assert_eq!(paths.own, paths.data_dir.join("launcher.json"));
        assert!(paths.own != paths.lunar_settings);
        assert!(paths.lunar_dir.ends_with(".lunarclient"));
        assert_eq!(paths.lunar_settings, paths.lunar_dir.join("settings").join("launcher.json"));
    }

    fn fresh_app(tag: &str) -> (TempRoot, ConfigPaths, App) {
        let root = TempRoot::new(tag);
        let paths = test_paths(&root.0);
        let cfg = GuiConfig::load(&paths.own, &paths.lunar_settings);
        let app = App::new(cfg, paths.clone());
        (root, paths, app)
    }

    #[test]
    fn play_queues_launch_job_and_enters_preparing() {
        let (_root, paths, mut app) = fresh_app("play");
        app.config.memory_mb = 3072;
        app.perform(Action::Play);
        assert_eq!(app.status_title, "Preparing");
        assert_eq!(app.status_tone, Tone::Info);
        assert!(app.launch_is_busy());
        assert!(!app.can_play());
        assert!(app.needs_pulse_timer());
        assert!(!app.needs_clock_timer());
        assert!(matches!(
            app.launch,
            LaunchState::Preparing {
                stage: Stage::Account,
                progress: None,
                ..
            }
        ));
        let ops = app.take_external();
        assert_eq!(ops.len(), 1, "one StartLaunch op expected: {ops:?}");
        match &ops[0] {
            External::StartLaunch(job) => {
                assert_eq!(job.config.memory_mb, 3072);
                assert_eq!(job.paths.own, paths.own);
                assert_eq!(job.accounts_path, paths.lunar_dir.join("settings").join("game").join("accounts.json"));
                assert!(job.refresh_tokens);
                assert!(job.mc_root.ends_with(".minecraft"));
                assert!(job.extra_game_args.is_empty());
            }
            other => panic!("expected StartLaunch, got {other:?}"),
        }
        // A second Play while busy is ignored.
        app.perform(Action::Play);
        assert!(app.take_external().is_empty());
        assert_eq!(app.status_title, "Preparing");
    }

    #[test]
    fn worker_events_drive_preparing_launching_running_and_exited() {
        let (_root, _paths, mut app) = fresh_app("events");
        app.config.after_launch = "hide".to_string();
        app.perform(Action::Play);
        let _ = app.take_external();

        app.handle_worker_event(WorkerEvent::Log("[10:00:00] account: offline:Player (offline)".into()));
        assert!(matches!(
            app.launch,
            LaunchState::Preparing { stage: Stage::Account, .. }
        ));

        app.handle_worker_event(WorkerEvent::Stage(Stage::Libraries));
        app.handle_worker_event(WorkerEvent::Log("[10:00:01] assets: index 1.8 (400 objects) at C:\\mc\\assets".into()));
        assert!(matches!(
            app.launch,
            LaunchState::Preparing {
                stage: Stage::Assets,
                progress: Some((0, 400)),
                ..
            }
        ));
        assert!(app.needs_pulse_timer());
        assert_eq!(app.status_title, "Preparing");

        app.handle_worker_event(WorkerEvent::Log("[10:00:02] assets: 100/400 checked, 3 downloaded".into()));
        assert!(matches!(
            app.launch,
            LaunchState::Preparing {
                stage: Stage::Assets,
                progress: Some((100, 400)),
                ..
            }
        ));
        assert!(app.status.contains("100 / 400 checked (25%)"), "{}", app.status);
        assert_eq!(app.progress_caption(), "Assets — 100 / 400 checked (25%)");

        app.handle_worker_event(WorkerEvent::Log("[10:00:03] java: using bundled Java 8 at C:\\jre\\bin\\java.exe".into()));
        assert!(matches!(
            app.launch,
            LaunchState::Preparing { stage: Stage::Java, progress: None, .. }
        ));
        app.handle_worker_event(WorkerEvent::Log("[10:00:04] runtime: 3/120 entries, 2 files downloaded".into()));
        assert!(matches!(
            app.launch,
            LaunchState::Preparing { stage: Stage::Java, progress: Some((3, 120)), .. }
        ));
        assert_eq!(app.progress_caption(), "Java — 3 / 120 done (2%)");

        app.handle_worker_event(WorkerEvent::Stage(Stage::Plan));
        app.handle_worker_event(WorkerEvent::Stage(Stage::Spawn));
        app.handle_worker_event(WorkerEvent::Stage(Stage::Spawn)); // idempotent
        assert!(matches!(app.launch, LaunchState::Launching { .. }));
        assert_eq!(app.status_title, "Launching");
        assert!(app.needs_pulse_timer());

        app.handle_worker_event(WorkerEvent::Spawned {
            pid: 4242,
            java: "C:\\jre\\bin\\java.exe".to_string(),
        });
        assert!(matches!(
            app.launch,
            LaunchState::Running { pid: 4242, .. }
        ));
        assert_eq!(app.status_title, "Running");
        assert_eq!(app.status_tone, Tone::Ok);
        assert!(app.status.contains("java.exe"));
        assert!(!app.needs_pulse_timer());
        assert!(app.needs_clock_timer());
        assert_eq!(
            app.take_external(),
            vec![External::AfterLaunch(AfterLaunch::Hide)],
            "afterLaunch action fires once on Spawned"
        );

        app.handle_worker_event(WorkerEvent::GameLine {
            stream: Stream::Stdout,
            line: "Sound engine started".to_string(),
        });
        app.handle_worker_event(WorkerEvent::GameLine {
            stream: Stream::Stderr,
            line: "LWJGL warning".to_string(),
        });
        assert_eq!(app.filtered_logs().len(), app.logs.len());
        assert_eq!(app.last_line.as_deref(), Some("[game:err] LWJGL warning"));

        app.handle_worker_event(WorkerEvent::Exited {
            code: Some(0),
            secs: 12.5,
        });
        assert!(matches!(
            app.launch,
            LaunchState::Exited { code: Some(0), cancelled: false, .. }
        ));
        assert_eq!(app.status_title, "Exited");
        assert_eq!(app.status_tone, Tone::Idle);
        assert!(app.status.contains("12.5s"));
        assert!(app.can_play(), "Play again enabled after exit");
        assert!(!app.needs_clock_timer());

        // Play again queues a fresh job.
        app.perform(Action::Play);
        assert_eq!(app.take_external().len(), 1);
        assert!(matches!(app.launch, LaunchState::Preparing { stage: Stage::Account, .. }));
    }

    #[test]
    fn non_zero_exit_uses_warning_tone_and_after_launch_variants() {
        let (_root, _paths, mut app) = fresh_app("nz");
        app.config.after_launch = "keep".to_string();
        app.perform(Action::Play);
        let _ = app.take_external();
        app.handle_worker_event(WorkerEvent::Spawned { pid: 7, java: "java.exe".into() });
        assert!(app.take_external().is_empty(), "keep does not queue a window action");
        app.handle_worker_event(WorkerEvent::Exited { code: Some(1), secs: 0.4 });
        assert!(matches!(
            app.launch,
            LaunchState::Exited { code: Some(1), cancelled: false, .. }
        ));
        assert_eq!(app.status_tone, Tone::Warn);
        assert_eq!(app.status_title, "Exited");

        app.perform(Action::Play);
        let _ = app.take_external();
        app.config.after_launch = "MINIMIZE".to_string();
        app.handle_worker_event(WorkerEvent::Spawned { pid: 8, java: "java.exe".into() });
        assert_eq!(app.take_external(), vec![External::AfterLaunch(AfterLaunch::Minimize)]);

        assert_eq!(AfterLaunch::from_config("hide"), AfterLaunch::Hide);
        assert_eq!(AfterLaunch::from_config(" Minimize "), AfterLaunch::Minimize);
        assert_eq!(AfterLaunch::from_config("keep"), AfterLaunch::Keep);
        assert_eq!(AfterLaunch::from_config("bogus"), AfterLaunch::Keep);
    }

    #[test]
    fn failed_event_shows_failure_card_copy_info_and_retry() {
        let (_root, _paths, mut app) = fresh_app("fail");
        app.config.account.mode = "lunar".to_string();
        app.perform(Action::Play);
        let _ = app.take_external();
        app.handle_worker_event(WorkerEvent::Stage(Stage::Libraries));
        app.handle_worker_event(WorkerEvent::Log(
            "[10:00:01] request: version 1.8.9  heap 2048M".into(),
        ));
        app.handle_worker_event(WorkerEvent::Log(
            "[10:00:02] error: Libraries: missing: version manifest not found: C:\\mc\\versions\\1.8.9\\1.8.9.json".into(),
        ));
        app.handle_worker_event(WorkerEvent::Failed {
            stage: Stage::Libraries,
            message: "missing: version manifest not found: C:\\mc\\versions\\1.8.9\\1.8.9.json".into(),
        });
        match &app.launch {
            LaunchState::Failed { stage, message, tail } => {
                assert_eq!(*stage, Stage::Libraries);
                assert!(message.contains("version manifest not found"));
                assert_eq!(tail.len(), 2, "tail carries the last log lines");
                assert!(tail.last().unwrap().contains("error: Libraries:"));
            }
            other => panic!("expected Failed, got {other:?}"),
        }
        assert_eq!(app.status_title, "Failed");
        assert_eq!(app.status_tone, Tone::Error);
        assert!(app.status.contains("Libraries"));
        assert!(app.can_play());
        assert_eq!(app.state_pill().0, "FAILED");

        // Copy info queues clipboard text with stage/error/tail and never token material.
        app.perform(Action::CopyInfo);
        let ops = app.take_external();
        assert_eq!(ops.len(), 1);
        let text = match &ops[0] {
            External::CopyText(t) => t.clone(),
            other => panic!("expected CopyText, got {other:?}"),
        };
        assert!(text.contains("state: Failed"));
        assert!(text.contains("stage: Libraries"));
        assert!(text.contains("error: missing: version manifest not found"));
        assert!(text.contains("last 2 log lines:"));
        assert!(text.contains("account: lunar:active"));
        assert!(!text.to_ascii_lowercase().contains("accesstoken"));
        assert!(!text.to_ascii_lowercase().contains("access_token"));
        assert_eq!(app.status_title, "Failed", "copy keeps the failure status visible");
        assert_eq!(app.build_copy_info(), text);

        // Retry starts a fresh launch.
        app.perform(Action::Play);
        let ops = app.take_external();
        assert!(matches!(ops.as_slice(), [External::StartLaunch(_)]));
        assert!(matches!(app.launch, LaunchState::Preparing { stage: Stage::Account, .. }));
    }

    #[test]
    fn cancel_preparing_and_running_transitions() {
        let (_root, _paths, mut app) = fresh_app("cancel");
        app.perform(Action::Play);
        let _ = app.take_external();
        app.perform(Action::CancelLaunch);
        assert!(app.cancel_requested);
        assert_eq!(app.status_title, "Cancelling");
        assert_eq!(app.status_tone, Tone::Warn);
        app.handle_worker_event(WorkerEvent::Cancelled { stage: Stage::Libraries });
        assert!(matches!(
            app.launch,
            LaunchState::Exited { cancelled: true, code: None, .. }
        ));
        assert_eq!(app.status_title, "Stopped");
        assert_eq!(app.status_tone, Tone::Info);
        assert!(app.can_play());

        // Running -> Stop -> Exiting -> Exited(cancelled) never shows an error tone.
        app.perform(Action::Play);
        let _ = app.take_external();
        app.handle_worker_event(WorkerEvent::Spawned { pid: 99, java: "java.exe".into() });
        let _ = app.take_external();
        app.perform(Action::CancelLaunch);
        assert!(matches!(app.launch, LaunchState::Exiting { pid: 99, .. }));
        assert_eq!(app.status_title, "Cancelling");
        app.handle_worker_event(WorkerEvent::Exited { code: Some(1), secs: 1.0 });
        assert!(matches!(
            app.launch,
            LaunchState::Exited { cancelled: true, code: Some(1), .. }
        ));
        assert_eq!(app.status_title, "Stopped");
        assert_eq!(app.status_tone, Tone::Info);
    }

    #[test]
    fn log_buffer_is_bounded_and_filterable() {
        let (_root, _paths, mut app) = fresh_app("logs");
        app.perform(Action::Play);
        let _ = app.take_external();
        for i in 0..(LOG_CAP + 25) {
            app.handle_worker_event(WorkerEvent::GameLine {
                stream: Stream::Stdout,
                line: format!("game line {i}"),
            });
        }
        assert_eq!(app.logs.len(), LOG_CAP);
        assert!(app.logs.front().unwrap().text.contains(&format!("game line {}", 25)));
        assert!(app.logs.back().unwrap().text.contains(&format!("game line {}", LOG_CAP + 24)));

        app.handle_worker_event(WorkerEvent::Log("[10:00:00] launcher line".into()));
        assert_eq!(app.logs.len(), LOG_CAP, "launcher lines share the same cap");
        app.handle_worker_event(WorkerEvent::GameLine {
            stream: Stream::Stderr,
            line: "stderr line".into(),
        });

        app.perform(Action::LogFilter(LogFilter::Game));
        assert_eq!(app.log_filter, LogFilter::Game);
        let game = app.filtered_logs();
        assert_eq!(game.len(), LOG_CAP - 1, "one launcher line pushed out one game line");
        assert!(game.iter().all(|e| e.kind != LogKind::Launcher));

        app.perform(Action::LogFilter(LogFilter::Launcher));
        let launcher = app.filtered_logs();
        assert_eq!(launcher.len(), 1);
        assert!(launcher[0].text.contains("launcher line"));

        app.perform(Action::LogFilter(LogFilter::All));
        assert_eq!(app.filtered_logs().len(), LOG_CAP);
    }

    #[test]
    fn paint_smoke_all_screens_and_states() {
        let (_root, _paths, mut app) = fresh_app("paint");
        // Renderer construction needs a GDI DC; skip silently only if the test host has none.
        let Ok(mut r) = Renderer::new(1120, 720, 96) else {
            return;
        };
        app.paint(&mut r, 1120, 720); // Home, Idle

        app.perform(Action::Play);
        let _ = app.take_external();
        app.paint(&mut r, 1120, 720); // Preparing, pulsing bar
        app.handle_worker_event(WorkerEvent::Log(
            "[10:00:00] assets: index 1.8 (400 objects) at C:\\mc\\assets".into(),
        ));
        app.on_pulse_tick();
        app.paint(&mut r, 1120, 720); // Preparing, determinate bar
        app.handle_worker_event(WorkerEvent::Progress { done: 100, total: 400 });
        app.paint(&mut r, 1120, 720);
        app.handle_worker_event(WorkerEvent::Stage(Stage::Spawn));
        app.paint(&mut r, 1120, 720); // Launching
        app.handle_worker_event(WorkerEvent::Spawned { pid: 1, java: "java.exe".into() });
        let _ = app.take_external();
        app.handle_worker_event(WorkerEvent::GameLine { stream: Stream::Stderr, line: "err line".into() });
        app.paint(&mut r, 1120, 720); // Running
        app.perform(Action::CancelLaunch);
        app.paint(&mut r, 1120, 720); // Exiting
        app.handle_worker_event(WorkerEvent::Exited { code: Some(1), secs: 1.2 });
        app.paint(&mut r, 1120, 720); // Exited

        app.perform(Action::Play);
        let _ = app.take_external();
        app.handle_worker_event(WorkerEvent::Log(
            "[10:00:01] error: Libraries: missing: version manifest not found".into(),
        ));
        app.handle_worker_event(WorkerEvent::Failed {
            stage: Stage::Libraries,
            message: "missing: version manifest not found".into(),
        });
        app.paint(&mut r, 1120, 720); // Failed with card

        // Smallest supported client (940x620 DIP) still paints the failure card path.
        if let Ok(mut small) = Renderer::new(940, 620, 96) {
            app.paint(&mut small, 940, 620);
        }

        for filter in [LogFilter::Game, LogFilter::Launcher, LogFilter::All] {
            app.perform(Action::LogFilter(filter));
            app.screen = Screen::Logs;
            app.paint(&mut r, 1120, 720);
        }
        for screen in [Screen::Settings, Screen::Profiles, Screen::Servers, Screen::Home] {
            app.screen = screen;
            app.paint(&mut r, 1120, 720);
        }
        // Empty Logs tab paints its hint.
        let (_root2, _paths2, mut empty) = fresh_app("paint-empty");
        empty.screen = Screen::Logs;
        empty.paint(&mut r, 1120, 720);
    }

    #[test]
    fn real_worker_failed_path_drains_through_app() {
        use windows::Win32::Foundation::HWND;

        let (root, paths, mut app) = fresh_app("realworker");
        let mc_root = root.0.join("mc-empty");
        std::fs::create_dir_all(&mc_root).unwrap();
        let mut cfg = app.config.clone();
        cfg.account.mode = "offline".to_string();
        cfg.account.offline_name = "Dev".to_string();
        let job = LaunchJob {
            config: cfg,
            paths: paths.clone(),
            mc_root,
            accounts_path: paths.lunar_dir.join("settings").join("game").join("accounts.json"),
            exe_dir: None,
            refresh_tokens: false,
            extra_game_args: Vec::new(),
        };
        // Null HWND: the wake PostMessage fails harmlessly; the test polls the worker instead.
        app.attach_worker(worker::start_launch(HWND::default(), job));
        let deadline = Instant::now() + Duration::from_secs(10);
        while !app.worker.as_ref().map_or(true, |w| w.is_finished()) {
            assert!(Instant::now() < deadline, "worker did not finish in time");
            thread::sleep(Duration::from_millis(10));
        }
        app.drain_worker();
        assert!(matches!(
            app.launch,
            LaunchState::Failed { stage: Stage::Libraries, .. }
        ));
        assert!(app.worker.is_none(), "terminal event reclaims the worker handle");
        assert!(app.status_tone == Tone::Error);
        assert!(app.logs.iter().any(|e| e.text.contains("account: offline:Dev (offline)")));
        assert!(app.logs.iter().any(|e| e.text.contains("version manifest not found")));
        assert!(!paths.lunar_dir.exists(), "no writes under .lunarclient");
        assert!(paths.logs_dir.is_dir(), "launcher log directory created");
    }
}
