//! Launcher GUI configuration: `%APPDATA%\ojbs\launcher.json` (report Â§4.7).
//!
//! First run seeds `memoryMb` and `gameDir` from Lunar's `settings\launcher.json` (read-only,
//! via [`crate::profile::load`]). Lunar files are never written from here. Saves are atomic:
//! write `<name>.tmp`, `sync_all`, rename over the destination.

use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::launch_options::{cap_jvm_args_text, ProfileLaunchOptions};
use crate::profile::{self, LunarLauncherSettings};

pub const CONFIG_VERSION: u32 = 1;
pub const MEMORY_MIN_MB: u32 = 512;
pub const MEMORY_MAX_MB: u32 = 8192;
pub const MEMORY_STEP_MB: u32 = 512;
pub const DEFAULT_MEMORY_MB: u32 = 2048;
pub const GAME_WIDTH_MIN: u32 = 320;
pub const GAME_WIDTH_MAX: u32 = 3840;
pub const GAME_HEIGHT_MIN: u32 = 240;
pub const GAME_HEIGHT_MAX: u32 = 2160;
pub const GAME_RES_STEP: u32 = 10;
pub const MAX_EXTRA_JVM_ARGS_CHARS: usize = 512;
/// Longest Logs tab search text kept in `launcher.json`.
pub const LOG_SEARCH_MAX_CHARS: usize = 128;
pub const WINDOW_MIN_W: u32 = 940;
pub const WINDOW_MIN_H: u32 = 620;
pub const WINDOW_MAX_W: u32 = 3840;
pub const WINDOW_MAX_H: u32 = 2160;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ResolutionConfig {
    /// 0 = leave the game default (Lunar has no resolution setting to follow).
    pub width: u32,
    pub height: u32,
    pub fullscreen: bool,
    /// Legacy flag from older documents; forwarding only looks at width/height.
    pub apply: bool,
}

impl Default for ResolutionConfig {
    fn default() -> Self {
        Self {
            width: 0,
            height: 0,
            fullscreen: false,
            apply: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct AccountConfig {
    /// `lunar` or `offline`.
    pub mode: String,
    pub query: String,
    pub offline_name: String,
}

impl Default for AccountConfig {
    fn default() -> Self {
        Self {
            mode: "lunar".to_string(),
            query: String::new(),
            offline_name: "Player".to_string(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct JavaConfig {
    pub path: String,
    pub auto_download: bool,
    pub extra_args: Vec<String>,
    pub agent_enabled: bool,
    pub agent_dll: String,
    pub agent_options: String,
}

impl Default for JavaConfig {
    fn default() -> Self {
        Self {
            path: String::new(),
            auto_download: true,
            extra_args: Vec::new(),
            agent_enabled: true,
            agent_dll: String::new(),
            agent_options: "hooks=chat|payload|send".to_string(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct WindowConfig {
    pub width: u32,
    pub height: u32,
}

impl Default for WindowConfig {
    fn default() -> Self {
        Self {
            width: 1120,
            height: 720,
        }
    }
}

/// Low-latency launch profile persisted with the other settings (Settings tab toggle).
/// Mirrors [`crate::launch::LowLatencySettings`]; the launch code owns the semantics and
/// this type only owns the JSON shape and its clamping.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct LowLatencyConfig {
    pub enabled: bool,
    /// 0 = automatic (refresh rate minus headroom).
    pub fps_cap: u32,
    pub vsync: bool,
    pub pre_rendered_frames: u32,
    pub exclusive_fullscreen: bool,
    pub timer_resolution: bool,
    pub gc_preset: bool,
    pub raw_input: bool,
}

impl Default for LowLatencyConfig {
    fn default() -> Self {
        Self::from(&crate::launch::LowLatencySettings::default())
    }
}

impl From<&crate::launch::LowLatencySettings> for LowLatencyConfig {
    fn from(settings: &crate::launch::LowLatencySettings) -> Self {
        Self {
            enabled: settings.enabled,
            fps_cap: settings.fps_cap,
            vsync: settings.vsync,
            pre_rendered_frames: settings.pre_rendered_frames,
            exclusive_fullscreen: settings.exclusive_fullscreen,
            timer_resolution: settings.timer_resolution,
            gc_preset: settings.gc_preset,
            raw_input: settings.raw_input,
        }
    }
}

impl From<&LowLatencyConfig> for crate::launch::LowLatencySettings {
    fn from(config: &LowLatencyConfig) -> Self {
        Self {
            enabled: config.enabled,
            fps_cap: config.fps_cap,
            vsync: config.vsync,
            pre_rendered_frames: config.pre_rendered_frames,
            exclusive_fullscreen: config.exclusive_fullscreen,
            timer_resolution: config.timer_resolution,
            gc_preset: config.gc_preset,
            raw_input: config.raw_input,
        }
    }
}

impl LowLatencyConfig {
    /// Clamp the cap and the pre-render guidance into supported ranges.
    pub fn sanitize(&mut self) {
        self.fps_cap = self.fps_cap.min(crate::launch::FPS_CAP_MAX);
        self.pre_rendered_frames = self.pre_rendered_frames.clamp(1, 8);
    }

    /// One-line state for the Settings caption (`refresh_hz` comes from the monitor).
    pub fn summary(&self, refresh_hz: u32) -> String {
        crate::launch::LowLatencySettings::from(self).summary(refresh_hz)
    }
}

/// Collector spelling persisted in `launcher.json`.
pub const COLLECTOR_G1: &str = "g1";
pub const COLLECTOR_ZGC: &str = "zgc";

/// Opt-in JVM tuning persisted with the other settings (Settings tab toggles).
/// Mirrors [`crate::launch::JvmTuning`]; the launch code owns the semantics and
/// this type only owns the JSON shape and its clamping.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct JvmTuningConfig {
    /// `None` keeps the preset default ([`crate::launch::GC_PAUSE_DEFAULT_MS`]).
    pub max_gc_pause_millis: Option<u32>,
    /// [`COLLECTOR_G1`] or [`COLLECTOR_ZGC`]; ZGC is ignored below Java 11.
    pub collector: String,
    pub parallel_ref_proc: bool,
    pub disable_explicit_gc: bool,
    /// `-Xms` = `-Xmx` plus `-XX:+AlwaysPreTouch`.
    pub always_pre_touch: bool,
    pub conc_gc_threads: bool,
    pub thread_priority_policy: bool,
    /// `None` follows [`Self::secure`]; `Some` is an explicit override.
    pub disable_attach: Option<bool>,
    pub secure: bool,
    pub gc_log: bool,
}

impl Default for JvmTuningConfig {
    fn default() -> Self {
        Self::from(&crate::launch::JvmTuning::default())
    }
}

impl From<&crate::launch::JvmTuning> for JvmTuningConfig {
    fn from(tuning: &crate::launch::JvmTuning) -> Self {
        Self {
            max_gc_pause_millis: tuning.max_gc_pause_millis,
            collector: match tuning.collector {
                crate::launch::GcCollector::G1 => COLLECTOR_G1,
                crate::launch::GcCollector::Zgc => COLLECTOR_ZGC,
            }
            .to_string(),
            parallel_ref_proc: tuning.parallel_ref_proc,
            disable_explicit_gc: tuning.disable_explicit_gc,
            always_pre_touch: tuning.always_pre_touch,
            conc_gc_threads: tuning.conc_gc_threads,
            thread_priority_policy: tuning.thread_priority_policy,
            disable_attach: tuning.disable_attach,
            secure: tuning.secure,
            gc_log: tuning.gc_log,
        }
    }
}

impl From<&JvmTuningConfig> for crate::launch::JvmTuning {
    fn from(config: &JvmTuningConfig) -> Self {
        Self {
            max_gc_pause_millis: config.max_gc_pause_millis,
            collector: if config
                .collector
                .trim()
                .eq_ignore_ascii_case(COLLECTOR_ZGC)
            {
                crate::launch::GcCollector::Zgc
            } else {
                crate::launch::GcCollector::G1
            },
            parallel_ref_proc: config.parallel_ref_proc,
            disable_explicit_gc: config.disable_explicit_gc,
            always_pre_touch: config.always_pre_touch,
            conc_gc_threads: config.conc_gc_threads,
            thread_priority_policy: config.thread_priority_policy,
            disable_attach: config.disable_attach,
            secure: config.secure,
            gc_log: config.gc_log,
        }
    }
}

impl JvmTuningConfig {
    /// Clamp the pause target and normalise the collector spelling.
    pub fn sanitize(&mut self) {
        self.max_gc_pause_millis = self.max_gc_pause_millis.map(crate::launch::gc_pause_millis);
        self.collector = if self
            .collector
            .trim()
            .eq_ignore_ascii_case(COLLECTOR_ZGC)
        {
            COLLECTOR_ZGC
        } else {
            COLLECTOR_G1
        }
        .to_string();
    }

    /// Attach mechanism disabled: explicit toggle first, secure mode otherwise.
    pub fn attach_disabled(&self) -> bool {
        self.disable_attach.unwrap_or(self.secure)
    }

    /// One-line state for the Settings caption.
    pub fn summary(&self, cores: u32, xmx: Option<&str>) -> String {
        crate::launch::JvmTuning::from(self).summary(
            crate::launch::JavaLane::from_major(None),
            cores,
            xmx,
        )
    }
}

/// Boolean JVM tuning knobs, one Settings row each. The GUI keeps them as plain
/// toggles; the pause target and the collector are steppers/cycles of their own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JvmTuningField {
    Secure,
    ParallelRefProc,
    DisableExplicitGc,
    PreTouch,
    ConcThreads,
    ThreadPriority,
    Attach,
    GcLog,
}

impl JvmTuningField {
    pub const ALL: [Self; 8] = [
        Self::Secure,
        Self::ParallelRefProc,
        Self::DisableExplicitGc,
        Self::PreTouch,
        Self::ConcThreads,
        Self::ThreadPriority,
        Self::Attach,
        Self::GcLog,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Secure => "Secure mode (no attach)",
            Self::ParallelRefProc => "Parallel reference processing",
            Self::DisableExplicitGc => "Disable explicit GC",
            Self::PreTouch => "Pre-touch heap",
            Self::ConcThreads => "Cap concurrent GC threads",
            Self::ThreadPriority => "Thread priority policy",
            Self::Attach => "Disable JVM attach",
            Self::GcLog => "GC log",
        }
    }

    pub fn get(self, cfg: &JvmTuningConfig) -> bool {
        match self {
            Self::Secure => cfg.secure,
            Self::ParallelRefProc => cfg.parallel_ref_proc,
            Self::DisableExplicitGc => cfg.disable_explicit_gc,
            Self::PreTouch => cfg.always_pre_touch,
            Self::ConcThreads => cfg.conc_gc_threads,
            Self::ThreadPriority => cfg.thread_priority_policy,
            Self::Attach => cfg.attach_disabled(),
            Self::GcLog => cfg.gc_log,
        }
    }

    pub fn set(self, cfg: &mut JvmTuningConfig, value: bool) {
        match self {
            Self::Secure => cfg.secure = value,
            Self::ParallelRefProc => cfg.parallel_ref_proc = value,
            Self::DisableExplicitGc => cfg.disable_explicit_gc = value,
            Self::PreTouch => cfg.always_pre_touch = value,
            Self::ConcThreads => cfg.conc_gc_threads = value,
            Self::ThreadPriority => cfg.thread_priority_policy = value,
            // The explicit override wins over secure mode on both sides.
            Self::Attach => cfg.disable_attach = Some(value),
            Self::GcLog => cfg.gc_log = value,
        }
    }
}

/// OptiFine performance toggles persisted in `launcher.json` (Settings tab).
/// Mirrors the `optionsof.txt` / `options.txt` keys Lunar forces; the launch code owns
/// the actual file writes and this type only owns the JSON shape and its clamping.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct OptiFineConfig {
    pub fast_render: bool,
    pub render_regions: bool,
    /// 0 = off, otherwise 2/4/8/16.
    pub aa_level: u32,
    pub smooth_fps: bool,
    /// 1..=5 chunk update passes per frame.
    pub chunk_updates: u32,
    /// 0..=4 mipmap levels (vanilla `mipmapLevels`).
    pub mipmap_levels: u32,
    pub use_vbo: bool,
}

impl Default for OptiFineConfig {
    fn default() -> Self {
        Self {
            fast_render: true,
            render_regions: true,
            aa_level: 0,
            smooth_fps: false,
            chunk_updates: 1,
            mipmap_levels: 4,
            use_vbo: true,
        }
    }
}

impl OptiFineConfig {
    pub fn sanitize(&mut self) {
        self.aa_level = self.aa_level.min(OPTIFINE_AA_LEVEL_MAX);
        self.chunk_updates = self
            .chunk_updates
            .clamp(OPTIFINE_CHUNK_UPDATES_MIN, OPTIFINE_CHUNK_UPDATES_MAX);
        self.mipmap_levels = self.mipmap_levels.min(OPTIFINE_MIPMAP_LEVELS_MAX);
    }

    /// Per-key overrides for the options writer (`launch.rs` consumes these when an
    /// override API is available; today they are reported for wiring).
    pub fn option_overrides(&self) -> Vec<(String, String)> {
        vec![
            ("ofFastRender".to_string(), self.fast_render.to_string()),
            ("ofRenderRegions".to_string(), self.render_regions.to_string()),
            ("ofAaLevel".to_string(), self.aa_level.to_string()),
            ("ofSmoothFps".to_string(), self.smooth_fps.to_string()),
            ("ofChunkUpdates".to_string(), self.chunk_updates.to_string()),
            ("mipmapLevels".to_string(), self.mipmap_levels.to_string()),
            ("useVbo".to_string(), self.use_vbo.to_string()),
        ]
    }
}

pub const OPTIFINE_AA_LEVEL_MAX: u32 = 16;
pub const OPTIFINE_CHUNK_UPDATES_MIN: u32 = 1;
pub const OPTIFINE_CHUNK_UPDATES_MAX: u32 = 5;
pub const OPTIFINE_MIPMAP_LEVELS_MAX: u32 = 4;

/// Boolean sub-options of the OptiFine profile, each one a Settings toggle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OptiFineField {
    FastRender,
    RenderRegions,
    SmoothFps,
    UseVbo,
    Vbo,
}

impl OptiFineField {
    pub const ALL: [Self; 5] = [
        Self::FastRender,
        Self::RenderRegions,
        Self::SmoothFps,
        Self::UseVbo,
        Self::Vbo,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::FastRender => "Fast Render",
            Self::RenderRegions => "Render Regions",
            Self::SmoothFps => "Smooth FPS",
            Self::UseVbo => "VBOs",
            Self::Vbo => "VBOs",
        }
    }

    pub fn get(self, cfg: &OptiFineConfig) -> bool {
        match self {
            Self::FastRender => cfg.fast_render,
            Self::RenderRegions => cfg.render_regions,
            Self::SmoothFps => cfg.smooth_fps,
            Self::UseVbo | Self::Vbo => cfg.use_vbo,
        }
    }

    pub fn set(self, cfg: &mut OptiFineConfig, value: bool) {
        match self {
            Self::FastRender => cfg.fast_render = value,
            Self::RenderRegions => cfg.render_regions = value,
            Self::SmoothFps => cfg.smooth_fps = value,
            Self::UseVbo | Self::Vbo => cfg.use_vbo = value,
        }
    }
}

/// Full GUI configuration document. Unknown keys are rejected on purpose? No: serde ignores
/// unknown keys by default, so a newer launcher's file still loads on an older build.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct GuiConfig {
    pub version: u32,
    pub profile_name: String,
    pub version_id: String,
    /// Heap override; `None` follows Lunar's `allocatedMemory` (then 2048 MB).
    pub memory_mb: Option<u32>,
    pub resolution: ResolutionConfig,
    /// Free-form extra JVM args (`-XX:+UseG1GC -Dfoo="bar baz"`), appended after ours.
    pub extra_jvm_args: String,
    /// Put each version's game files under `<gameDir>\versions\<version>`.
    pub isolate_versions: bool,
    /// Per-profile launch overrides keyed by profile name (Profiles tab toggle).
    pub profile_overrides: BTreeMap<String, ProfileLaunchOptions>,
    pub game_dir: String,
    pub assets_mode: String,
    pub account: AccountConfig,
    pub java: JavaConfig,
    pub after_launch: String,
    /// Close button hides to the tray instead of exiting (tray icon exists either way).
    pub hide_to_tray: bool,
    pub auto_update: bool,
    pub update_channel: String,
    pub mirror_to_lunar: bool,
    pub window: WindowConfig,
    /// Low-latency launch profile (Settings tab): mode plus its sub-options.
    pub low_latency: LowLatencyConfig,
    /// Opt-in JVM tuning on top of the low-latency preset (Settings tab).
    pub jvm_tuning: JvmTuningConfig,
    /// OptiFine performance toggles (Settings tab).
    pub optifine: OptiFineConfig,
    /// Logs tab search text (substring, or a regex when [`Self::log_regex`] is set).
    pub log_search: String,
    /// Treat `logSearch` as a regex instead of a plain substring.
    pub log_regex: bool,
    /// Local update manifest (`update --check <manifest.json>` reads the same file).
    pub update_manifest_path: String,
    /// Staged release folder `apply_update` copies verified files from.
    pub update_source_dir: String,
    /// Install root override; empty = `%APPDATA%\ojbs` ([`crate::packaging::default_root`]).
    pub install_dir: String,
}

impl Default for GuiConfig {
    fn default() -> Self {
        Self {
            version: CONFIG_VERSION,
            profile_name: "Default".to_string(),
            version_id: "1.8.9".to_string(),
            memory_mb: None,
            resolution: ResolutionConfig::default(),
            extra_jvm_args: String::new(),
            isolate_versions: false,
            profile_overrides: BTreeMap::new(),
            game_dir: String::new(),
            assets_mode: "default".to_string(),
            account: AccountConfig::default(),
            java: JavaConfig::default(),
            after_launch: "hide".to_string(),
            hide_to_tray: true,
            auto_update: true,
            update_channel: "stable".to_string(),
            mirror_to_lunar: false,
            window: WindowConfig::default(),
            low_latency: LowLatencyConfig::default(),
            jvm_tuning: JvmTuningConfig::default(),
            optifine: OptiFineConfig::default(),
            log_search: String::new(),
            log_regex: false,
            update_manifest_path: String::new(),
            update_source_dir: String::new(),
            install_dir: String::new(),
        }
    }
}

impl GuiConfig {
    /// Built-in defaults with `gameDir` seeded from Lunar's launcher settings. `memoryMb`
    /// stays empty so the heap keeps following Lunar's `allocatedMemory` until the user
    /// steps it.
    pub fn defaults_from(lunar: &LunarLauncherSettings) -> Self {
        let mut cfg = Self::default();
        if let Some(dir) = &lunar.game_directory {
            cfg.game_dir = dir.to_string_lossy().into_owned();
        }
        cfg.sanitize();
        cfg
    }

    /// Load our own config, or seed defaults from `lunar_settings_path` when it is missing or
    /// unreadable. Reading never creates or modifies any file.
    pub fn load(own_path: &Path, lunar_settings_path: &Path) -> Self {
        if let Ok(bytes) = fs::read(own_path) {
            if let Ok(mut cfg) = serde_json::from_slice::<GuiConfig>(&bytes) {
                cfg.sanitize();
                return cfg;
            }
        }
        let lunar = profile::load(lunar_settings_path);
        Self::defaults_from(&lunar)
    }

    /// Clamp user-editable values into supported ranges.
    pub fn sanitize(&mut self) {
        self.version = CONFIG_VERSION;
        if let Some(mb) = self.memory_mb {
            self.memory_mb = Some(mb.clamp(MEMORY_MIN_MB, MEMORY_MAX_MB));
        }
        if self.resolution.width > 0 {
            self.resolution.width = self.resolution.width.clamp(GAME_WIDTH_MIN, GAME_WIDTH_MAX);
        }
        if self.resolution.height > 0 {
            self.resolution.height = self.resolution.height.clamp(GAME_HEIGHT_MIN, GAME_HEIGHT_MAX);
        }
        self.extra_jvm_args = cap_jvm_args_text(&self.extra_jvm_args);
        self.profile_overrides.retain(|name, _| !name.trim().is_empty());
        for options in self.profile_overrides.values_mut() {
            options.sanitize();
        }
        self.window.width = self.window.width.clamp(WINDOW_MIN_W, WINDOW_MAX_W);
        self.window.height = self.window.height.clamp(WINDOW_MIN_H, WINDOW_MAX_H);
        self.low_latency.sanitize();
        self.jvm_tuning.sanitize();
        self.optifine.sanitize();
        if self.log_search.chars().count() > LOG_SEARCH_MAX_CHARS {
            self.log_search = self.log_search.chars().take(LOG_SEARCH_MAX_CHARS).collect();
        }
        if self.version_id.trim().is_empty() {
            self.version_id = "1.8.9".to_string();
        }
        if self.profile_name.trim().is_empty() {
            self.profile_name = "Default".to_string();
        }
    }

    /// Atomic save: temp file in the same directory, `sync_all`, rename over the target.
    pub fn save(&self, path: &Path) -> Result<(), String> {
        let mut clean = self.clone();
        clean.sanitize();
        let json = serde_json::to_vec_pretty(&clean).map_err(|e| format!("serialize config: {e}"))?;
        atomic_write(path, &json)
    }

    /// Effective game window text for the Home card ("1280Ã—720 windowed (game default)").
    pub fn resolution_summary(&self) -> String {
        let r = &self.resolution;
        let (w, h) = if r.width == 0 || r.height == 0 {
            (1280, 720)
        } else {
            (r.width, r.height)
        };
        let mode = if r.fullscreen { "fullscreen" } else { "windowed" };
        format!("{w}Ã—{h} {mode}")
    }

    /// Game directory to show in the UI (configured value or the default `.minecraft`).
    pub fn effective_game_dir(&self) -> String {
        if !self.game_dir.trim().is_empty() {
            return self.game_dir.clone();
        }
        default_mc_dir()
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_else(|| r"%APPDATA%\.minecraft".to_string())
    }
}

/// Write `bytes` to `path` via `<path>.tmp` + rename. Creates parent directories.
pub fn atomic_write(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("create {}: {e}", parent.display()))?;
        }
    }
    let file_name = path
        .file_name()
        .ok_or_else(|| format!("invalid config path: {}", path.display()))?
        .to_string_lossy()
        .into_owned();
    let tmp = path.with_file_name(format!("{file_name}.tmp"));
    let write_tmp = || -> Result<(), String> {
        let mut f = File::create(&tmp).map_err(|e| format!("create {}: {e}", tmp.display()))?;
        f.write_all(bytes)
            .map_err(|e| format!("write {}: {e}", tmp.display()))?;
        f.sync_all()
            .map_err(|e| format!("sync {}: {e}", tmp.display()))?;
        Ok(())
    };
    if let Err(e) = write_tmp() {
        let _ = fs::remove_file(&tmp);
        return Err(e);
    }
    if let Err(first) = fs::rename(&tmp, path) {
        // Some filesystems refuse to rename over an existing file; retry once after removing it.
        let _ = fs::remove_file(path);
        fs::rename(&tmp, path).map_err(|second| {
            let _ = fs::remove_file(&tmp);
            format!("rename {} -> {}: {first}; retry: {second}", tmp.display(), path.display())
        })?;
    }
    Ok(())
}

/// `%APPDATA%\ojbs` (falls back to `<temp>\ojbs` when APPDATA is absent).
pub fn data_dir() -> PathBuf {
    match std::env::var("APPDATA") {
        Ok(appdata) if !appdata.trim().is_empty() => PathBuf::from(appdata).join("ojbs"),
        _ => std::env::temp_dir().join("ojbs"),
    }
}

pub fn logs_dir() -> PathBuf {
    data_dir().join("logs")
}

pub fn default_config_path() -> PathBuf {
    data_dir().join("launcher.json")
}

pub fn default_mc_dir() -> Option<PathBuf> {
    match std::env::var("APPDATA") {
        Ok(appdata) if !appdata.trim().is_empty() => Some(PathBuf::from(appdata).join(".minecraft")),
        _ => None,
    }
}

/// Resolved on-disk locations the GUI touches. Lunar paths are read-only.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfigPaths {
    pub own: PathBuf,
    pub data_dir: PathBuf,
    pub logs_dir: PathBuf,
    pub lunar_dir: PathBuf,
    pub lunar_settings: PathBuf,
}

impl ConfigPaths {
    pub fn discover() -> Self {
        let data_dir = data_dir();
        let lunar_dir = profile::default_lunar_dir();
        let lunar_settings = profile::launcher_settings_path(&lunar_dir);
        Self {
            own: data_dir.join("launcher.json"),
            logs_dir: data_dir.join("logs"),
            data_dir,
            lunar_dir,
            lunar_settings,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering};

    static NEXT_ID: AtomicU32 = AtomicU32::new(0);

    struct TempDir(PathBuf);

    impl TempDir {
        fn new(tag: &str) -> Self {
            let n = NEXT_ID.fetch_add(1, Ordering::Relaxed);
            let dir = std::env::temp_dir().join(format!(
                "ojbs-gui-config-{}-{}-{}",
                std::process::id(),
                tag,
                n
            ));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }

        fn path(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn write_lunar_fixture(root: &Path, memory: u32, game_dir: &str) -> PathBuf {
        let path = profile::launcher_settings_path(root);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        let doc = serde_json::json!({
            "settings": {
                "allocatedMemory": memory,
                "gameDirectory": game_dir,
                "language": "en_US"
            }
        });
        fs::write(&path, serde_json::to_vec_pretty(&doc).unwrap()).unwrap();
        path
    }

    #[test]
    fn default_config_matches_schema() {
        let cfg = GuiConfig::default();
        assert_eq!(cfg.version, 1);
        assert_eq!(cfg.version_id, "1.8.9");
        assert_eq!(cfg.profile_name, "Default");
        assert_eq!(cfg.memory_mb, None, "empty heap follows Lunar's launcher.json");
        assert_eq!(cfg.extra_jvm_args, "");
        assert!(!cfg.isolate_versions);
        assert!(cfg.profile_overrides.is_empty());
        assert_eq!(cfg.game_dir, "");
        assert_eq!(cfg.assets_mode, "default");
        assert_eq!(cfg.account.mode, "lunar");
        assert_eq!(cfg.account.offline_name, "Player");
        assert!(cfg.java.auto_download && cfg.java.agent_enabled);
        assert_eq!(cfg.java.agent_options, "hooks=chat|payload|send");
        assert_eq!(cfg.after_launch, "hide");
        assert!(cfg.hide_to_tray);
        assert!(cfg.auto_update);
        assert_eq!(cfg.update_channel, "stable");
        assert!(!cfg.mirror_to_lunar);
        assert_eq!((cfg.window.width, cfg.window.height), (1120, 720));
        assert_eq!(cfg.log_search, "");
        assert!(!cfg.log_regex);
        assert_eq!(cfg.resolution_summary(), "1280Ã—720 windowed");
    }

    #[test]
    fn missing_own_config_seeds_from_lunar_read_only() {
        let tmp = TempDir::new("seed");
        let lunar_root = tmp.path().join("lunar");
        let lunar_file = write_lunar_fixture(&lunar_root, 3072, r"C:\Users\dev\AppData\Roaming\.minecraft");
        let before = fs::read(&lunar_file).unwrap();
        let own = tmp.path().join("appdata").join("ojbs").join("launcher.json");

        let cfg = GuiConfig::load(&own, &lunar_file);
        assert_eq!(cfg.memory_mb, None);
        assert_eq!(
            crate::gui::launch_options::resolve_memory(cfg.memory_mb, None, Some(3072)),
            3072,
            "empty memoryMb follows Lunar's allocatedMemory"
        );
        assert_eq!(cfg.game_dir, r"C:\Users\dev\AppData\Roaming\.minecraft");
        assert!(!own.exists(), "loading must not create our config file");
        assert_eq!(fs::read(&lunar_file).unwrap(), before, "Lunar file untouched");
    }

    #[test]
    fn missing_lunar_falls_back_to_builtin_defaults() {
        let tmp = TempDir::new("nolunar");
        let own = tmp.path().join("launcher.json");
        let lunar = tmp.path().join("absent").join("launcher.json");
        let cfg = GuiConfig::load(&own, &lunar);
        assert_eq!(cfg, GuiConfig::default());
        assert!(!lunar.exists());
    }

    #[test]
    fn save_round_trips_and_leaves_no_temp_file() {
        let tmp = TempDir::new("roundtrip");
        let own = tmp.path().join("nested").join("ojbs").join("launcher.json");
        let mut cfg = GuiConfig::default();
        cfg.memory_mb = Some(4096);
        cfg.game_dir = r"D:\mc".to_string();
        cfg.profile_name = "Arena PvP".to_string();
        cfg.resolution.width = 1600;
        cfg.resolution.height = 900;
        cfg.window.width = 1280;
        cfg.window.height = 800;
        cfg.java.extra_args = vec!["-XX:+UseG1GC".to_string()];
        cfg.extra_jvm_args = "-Dfoo=\"bar baz\" -Xss1M".to_string();
        cfg.isolate_versions = true;
        cfg.log_search = "assets".to_string();
        cfg.log_regex = true;
        cfg.profile_overrides.insert(
            "Arena PvP".to_string(),
            ProfileLaunchOptions {
                memory_mb: Some(6144),
                width: Some(1920),
                height: Some(1080),
                fullscreen: Some(true),
                extra_jvm_args: Some("-Dprofile=1".to_string()),
            },
        );
        cfg.save(&own).unwrap();

        let loaded = GuiConfig::load(&own, &tmp.path().join("absent.json"));
        assert_eq!(loaded, cfg);
        assert_eq!(loaded.profile_overrides["Arena PvP"].memory_mb, Some(6144));
        assert!(loaded.isolate_versions);
        assert_eq!(loaded.log_search, "assets");
        assert!(loaded.log_regex);
        let leftovers: Vec<_> = fs::read_dir(own.parent().unwrap())
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(leftovers, vec!["launcher.json".to_string()]);

        // A second save over the existing file replaces it atomically.
        cfg.memory_mb = Some(2560);
        cfg.save(&own).unwrap();
        assert_eq!(
            GuiConfig::load(&own, &tmp.path().join("absent.json")).memory_mb,
            Some(2560)
        );
    }

    #[test]
    fn saving_own_config_never_touches_lunar_files() {
        let tmp = TempDir::new("nowrite");
        let lunar_root = tmp.path().join("lunar");
        let lunar_file = write_lunar_fixture(&lunar_root, 3072, r"C:\mc");
        let before = fs::read(&lunar_file).unwrap();
        let own = tmp.path().join("own").join("launcher.json");

        let mut cfg = GuiConfig::load(&own, &lunar_file);
        cfg.memory_mb = Some(5120);
        cfg.save(&own).unwrap();

        assert_eq!(fs::read(&lunar_file).unwrap(), before);
        let entries: Vec<_> = fs::read_dir(lunar_root.join("settings"))
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(entries, vec!["launcher.json".to_string()]);
    }

    #[test]
    fn corrupt_own_file_falls_back_to_lunar_defaults() {
        let tmp = TempDir::new("corrupt");
        let lunar_file = write_lunar_fixture(&tmp.path().join("lunar"), 3584, r"E:\game");
        let own = tmp.path().join("launcher.json");
        fs::write(&own, b"{ not json").unwrap();
        let cfg = GuiConfig::load(&own, &lunar_file);
        assert_eq!(cfg.memory_mb, None, "corrupt own file falls back to Lunar-following defaults");
        assert_eq!(
            crate::gui::launch_options::resolve_memory(cfg.memory_mb, None, Some(3584)),
            3584
        );
        assert_eq!(cfg.game_dir, r"E:\game");
        // The corrupt file is left in place until the user saves.
        assert_eq!(fs::read(&own).unwrap(), b"{ not json");
    }

    #[test]
    fn partial_document_uses_field_defaults_and_sanitizes() {
        let tmp = TempDir::new("partial");
        let own = tmp.path().join("launcher.json");
        fs::write(
            &own,
            br#"{"memoryMb": 100, "window": {"width": 200, "height": 99999}, "profileName": "  "}"#,
        )
        .unwrap();
        let cfg = GuiConfig::load(&own, &tmp.path().join("absent.json"));
        assert_eq!(cfg.memory_mb, Some(MEMORY_MIN_MB));
        assert_eq!(cfg.window.width, WINDOW_MIN_W);
        assert_eq!(cfg.window.height, WINDOW_MAX_H);
        assert_eq!(cfg.profile_name, "Default");
        assert_eq!(cfg.version_id, "1.8.9");
        assert_eq!(cfg.java.agent_options, "hooks=chat|payload|send");
        assert!(cfg.hide_to_tray, "older documents get the default toggle");
        assert_eq!(cfg.version, CONFIG_VERSION);
        assert_eq!(cfg.update_manifest_path, "", "new update fields default empty");
        assert_eq!(cfg.update_source_dir, "");
        assert_eq!(cfg.install_dir, "");
        assert_eq!(cfg.extra_jvm_args, "");
        assert!(!cfg.isolate_versions);
        assert!(cfg.profile_overrides.is_empty());
        assert_eq!(cfg.log_search, "", "new log search defaults empty");
        assert!(!cfg.log_regex, "regex mode is opt-in");
    }

    #[test]
    fn log_search_caps_and_round_trips() {
        let tmp = TempDir::new("logsearch");
        let own = tmp.path().join("launcher.json");
        let mut cfg = GuiConfig::default();
        cfg.log_search = "x".repeat(LOG_SEARCH_MAX_CHARS + 40);
        cfg.log_regex = true;
        cfg.save(&own).unwrap();

        let loaded = GuiConfig::load(&own, &tmp.path().join("absent.json"));
        assert_eq!(loaded.log_search.chars().count(), LOG_SEARCH_MAX_CHARS);
        assert!(loaded.log_regex);
        let doc: serde_json::Value = serde_json::from_slice(&fs::read(&own).unwrap()).unwrap();
        assert_eq!(doc["logRegex"], true);

        // Old documents without the keys still load with the defaults.
        fs::write(&own, br#"{"profileName": "Default"}"#).unwrap();
        let old = GuiConfig::load(&own, &tmp.path().join("absent.json"));
        assert_eq!(old.log_search, "");
        assert!(!old.log_regex);
    }

    #[test]
    fn legacy_launcher_json_still_loads() {
        let tmp = TempDir::new("legacy");
        let own = tmp.path().join("launcher.json");
        // Shape written by the previous launcher: numeric memoryMb, resolution with apply.
        fs::write(
            &own,
            br#"{
                "version": 1,
                "profileName": "Default",
                "versionId": "1.8.9",
                "memoryMb": 3072,
                "resolution": {"width": 1600, "height": 900, "fullscreen": true, "apply": true},
                "gameDir": "C:\\mc",
                "afterLaunch": "hide"
            }"#,
        )
        .unwrap();
        let cfg = GuiConfig::load(&own, &tmp.path().join("absent.json"));
        assert_eq!(cfg.memory_mb, Some(3072), "a number loads as Some(number)");
        assert_eq!(
            cfg.resolution,
            ResolutionConfig {
                width: 1600,
                height: 900,
                fullscreen: true,
                apply: true
            }
        );
        assert_eq!(cfg.extra_jvm_args, "", "new string field defaults empty");
        assert!(!cfg.isolate_versions, "new bool defaults false");
        assert!(cfg.profile_overrides.is_empty(), "new map defaults empty");

        // A null memoryMb is the explicit "follow Lunar" spelling.
        fs::write(&own, br#"{"memoryMb": null}"#).unwrap();
        assert_eq!(
            GuiConfig::load(&own, &tmp.path().join("absent.json")).memory_mb,
            None
        );
    }

    #[test]
    fn sanitize_clamps_memory_and_window() {
        let mut cfg = GuiConfig::default();
        cfg.memory_mb = Some(u32::MAX);
        cfg.resolution.width = u32::MAX;
        cfg.resolution.height = 1;
        cfg.extra_jvm_args = "x".repeat(MAX_EXTRA_JVM_ARGS_CHARS + 10);
        cfg.window.width = 0;
        cfg.window.height = 0;
        cfg.version_id = " ".to_string();
        cfg.sanitize();
        assert_eq!(cfg.memory_mb, Some(MEMORY_MAX_MB));
        assert_eq!((cfg.window.width, cfg.window.height), (WINDOW_MIN_W, WINDOW_MIN_H));
        assert_eq!(cfg.resolution.width, GAME_WIDTH_MAX);
        assert_eq!(cfg.resolution.height, GAME_HEIGHT_MIN);
        assert_eq!(cfg.extra_jvm_args.chars().count(), MAX_EXTRA_JVM_ARGS_CHARS);
        assert_eq!(cfg.version_id, "1.8.9");
        // An unset heap stays unset through sanitize.
        cfg.memory_mb = None;
        cfg.sanitize();
        assert_eq!(cfg.memory_mb, None);
    }

    #[test]
    fn resolution_summary_reflects_overrides() {
        let mut cfg = GuiConfig::default();
        cfg.resolution.width = 1920;
        cfg.resolution.height = 1080;
        cfg.resolution.fullscreen = true;
        assert_eq!(cfg.resolution_summary(), "1920Ã—1080 fullscreen");
        cfg.resolution.width = 0;
        cfg.resolution.height = 0;
        cfg.resolution.fullscreen = false;
        assert_eq!(cfg.resolution_summary(), "1280Ã—720 windowed");
    }

    #[test]
    fn low_latency_defaults_match_the_launch_profile() {
        let cfg = GuiConfig::default();
        assert_eq!(cfg.low_latency, LowLatencyConfig::default());
        assert!(!cfg.low_latency.enabled, "the mode is opt-in");
        assert_eq!(cfg.low_latency.fps_cap, 0, "0 = auto (refresh - 3)");
        assert!(!cfg.low_latency.vsync);
        assert_eq!(cfg.low_latency.pre_rendered_frames, 1);
        assert!(!cfg.low_latency.exclusive_fullscreen);
        assert!(cfg.low_latency.timer_resolution);
        assert!(cfg.low_latency.gc_preset);
        assert!(cfg.low_latency.raw_input);
        let mut enabled = cfg.low_latency.clone();
        enabled.enabled = true;
        assert!(enabled.summary(144).contains("cap 141"));
    }

    #[test]
    fn low_latency_round_trips_through_launcher_json() {
        let tmp = TempDir::new("lowlatency");
        let own = tmp.path().join("launcher.json");
        let mut cfg = GuiConfig::default();
        cfg.low_latency.enabled = true;
        cfg.low_latency.fps_cap = 240;
        cfg.low_latency.vsync = true;
        cfg.low_latency.pre_rendered_frames = 2;
        cfg.low_latency.exclusive_fullscreen = true;
        cfg.low_latency.timer_resolution = false;
        cfg.low_latency.gc_preset = false;
        cfg.low_latency.raw_input = false;
        cfg.save(&own).unwrap();

        let loaded = GuiConfig::load(&own, &tmp.path().join("absent.json"));
        assert_eq!(loaded.low_latency, cfg.low_latency);
        let doc: serde_json::Value = serde_json::from_slice(&fs::read(&own).unwrap()).unwrap();
        assert_eq!(doc["lowLatency"]["enabled"], true);
        assert_eq!(doc["lowLatency"]["fpsCap"], 240);
        assert_eq!(doc["lowLatency"]["preRenderedFrames"], 2);
    }

    #[test]
    fn low_latency_sanitizes_cap_and_prerender() {
        let mut cfg = GuiConfig::default();
        cfg.low_latency.fps_cap = u32::MAX;
        cfg.low_latency.pre_rendered_frames = 0;
        cfg.sanitize();
        assert_eq!(cfg.low_latency.fps_cap, crate::launch::FPS_CAP_MAX);
        assert_eq!(cfg.low_latency.pre_rendered_frames, 1);
        cfg.low_latency.pre_rendered_frames = 99;
        cfg.sanitize();
        assert_eq!(cfg.low_latency.pre_rendered_frames, 8);
    }

    #[test]
    fn older_documents_get_low_latency_defaults() {
        let tmp = TempDir::new("noll");
        let own = tmp.path().join("launcher.json");
        fs::write(&own, br#"{"memoryMb": 3072}"#).unwrap();
        let cfg = GuiConfig::load(&own, &tmp.path().join("absent.json"));
        assert_eq!(cfg.low_latency, LowLatencyConfig::default());
        assert_eq!(cfg.log_search, "");
        assert!(!cfg.log_regex);
        // Unknown-to-this-build keys from a newer launcher are ignored, not fatal.
        fs::write(&own, br#"{"lowLatency": {"enabled": true, "futureKnob": 7}}"#).unwrap();
        let cfg = GuiConfig::load(&own, &tmp.path().join("absent.json"));
        assert!(cfg.low_latency.enabled);
        assert_eq!(cfg.low_latency.fps_cap, 0);
    }

    #[test]
    fn jvm_tuning_defaults_match_the_launch_tuning() {
        let cfg = GuiConfig::default();
        assert_eq!(cfg.jvm_tuning, JvmTuningConfig::default());
        assert_eq!(
            crate::launch::JvmTuning::from(&cfg.jvm_tuning),
            crate::launch::JvmTuning::default()
        );
        assert_eq!(cfg.jvm_tuning.collector, COLLECTOR_G1);
        assert_eq!(cfg.jvm_tuning.max_gc_pause_millis, None, "preset default");
        assert!(!cfg.jvm_tuning.secure);
        assert!(!cfg.jvm_tuning.attach_disabled());
        assert!(!cfg.jvm_tuning.gc_log);
    }

    #[test]
    fn jvm_tuning_round_trips_through_launcher_json() {
        let tmp = TempDir::new("jvmtuning");
        let own = tmp.path().join("launcher.json");
        let mut cfg = GuiConfig::default();
        cfg.jvm_tuning.max_gc_pause_millis = Some(37);
        cfg.jvm_tuning.collector = COLLECTOR_ZGC.to_string();
        cfg.jvm_tuning.parallel_ref_proc = true;
        cfg.jvm_tuning.disable_explicit_gc = true;
        cfg.jvm_tuning.always_pre_touch = true;
        cfg.jvm_tuning.conc_gc_threads = true;
        cfg.jvm_tuning.thread_priority_policy = true;
        cfg.jvm_tuning.disable_attach = Some(true);
        cfg.jvm_tuning.secure = true;
        cfg.jvm_tuning.gc_log = true;
        cfg.save(&own).unwrap();

        let loaded = GuiConfig::load(&own, &tmp.path().join("absent.json"));
        assert_eq!(loaded.jvm_tuning, cfg.jvm_tuning);
        let tuning = crate::launch::JvmTuning::from(&loaded.jvm_tuning);
        assert_eq!(tuning.max_gc_pause_millis, Some(37));
        assert_eq!(tuning.collector, crate::launch::GcCollector::Zgc);
        assert!(tuning.parallel_ref_proc && tuning.disable_explicit_gc && tuning.always_pre_touch);
        assert!(tuning.conc_gc_threads && tuning.thread_priority_policy && tuning.secure);
        assert!(tuning.attach_disabled() && tuning.gc_log);

        let doc: serde_json::Value = serde_json::from_slice(&fs::read(&own).unwrap()).unwrap();
        assert_eq!(doc["jvmTuning"]["maxGcPauseMillis"], 37);
        assert_eq!(doc["jvmTuning"]["collector"], "zgc");
        assert_eq!(doc["jvmTuning"]["disableAttach"], true);
    }

    #[test]
    fn jvm_tuning_sanitizes_pause_and_collector() {
        let mut cfg = GuiConfig::default();
        cfg.jvm_tuning.max_gc_pause_millis = Some(0);
        cfg.jvm_tuning.collector = "  ZGC ".to_string();
        cfg.sanitize();
        assert_eq!(
            cfg.jvm_tuning.max_gc_pause_millis,
            Some(crate::launch::GC_PAUSE_MIN_MS)
        );
        assert_eq!(cfg.jvm_tuning.collector, COLLECTOR_ZGC);
        cfg.jvm_tuning.max_gc_pause_millis = Some(u32::MAX);
        cfg.jvm_tuning.collector = "serial".to_string();
        cfg.sanitize();
        assert_eq!(
            cfg.jvm_tuning.max_gc_pause_millis,
            Some(crate::launch::GC_PAUSE_MAX_MS)
        );
        assert_eq!(cfg.jvm_tuning.collector, COLLECTOR_G1);
        // Unset pause stays unset through sanitize.
        cfg.jvm_tuning.max_gc_pause_millis = None;
        cfg.sanitize();
        assert_eq!(cfg.jvm_tuning.max_gc_pause_millis, None);
    }

    #[test]
    fn older_documents_get_jvm_tuning_defaults() {
        let tmp = TempDir::new("nojvmtuning");
        let own = tmp.path().join("launcher.json");
        fs::write(&own, br#"{"memoryMb": 3072, "lowLatency": {"enabled": true}}"#).unwrap();
        let cfg = GuiConfig::load(&own, &tmp.path().join("absent.json"));
        assert_eq!(cfg.jvm_tuning, JvmTuningConfig::default());
        assert!(cfg.low_latency.enabled, "the older block still loads");
    }

    #[test]
    fn optifine_defaults_and_round_trip() {
        let cfg = GuiConfig::default();
        assert_eq!(cfg.optifine, OptiFineConfig::default());
        assert!(cfg.optifine.fast_render);
        assert!(cfg.optifine.render_regions);
        assert_eq!(cfg.optifine.aa_level, 0);
        assert!(!cfg.optifine.smooth_fps);
        assert_eq!(cfg.optifine.chunk_updates, 1);
        assert_eq!(cfg.optifine.mipmap_levels, 4);
        assert!(cfg.optifine.use_vbo);

        let tmp = TempDir::new("optifine");
        let own = tmp.path().join("launcher.json");
        let mut cfg = GuiConfig::default();
        cfg.optifine.fast_render = false;
        cfg.optifine.render_regions = false;
        cfg.optifine.aa_level = 8;
        cfg.optifine.smooth_fps = true;
        cfg.optifine.chunk_updates = 3;
        cfg.optifine.mipmap_levels = 2;
        cfg.optifine.use_vbo = false;
        cfg.save(&own).unwrap();
        let loaded = GuiConfig::load(&own, &tmp.path().join("absent.json"));
        assert_eq!(loaded.optifine, cfg.optifine);
    }

    #[test]
    fn optifine_sanitizes_ranges() {
        let mut cfg = GuiConfig::default();
        cfg.optifine.aa_level = u32::MAX;
        cfg.optifine.chunk_updates = 0;
        cfg.optifine.mipmap_levels = u32::MAX;
        cfg.sanitize();
        assert_eq!(cfg.optifine.aa_level, OPTIFINE_AA_LEVEL_MAX);
        assert_eq!(cfg.optifine.chunk_updates, OPTIFINE_CHUNK_UPDATES_MIN);
        assert_eq!(cfg.optifine.mipmap_levels, OPTIFINE_MIPMAP_LEVELS_MAX);

        cfg.optifine.chunk_updates = 999;
        cfg.sanitize();
        assert_eq!(cfg.optifine.chunk_updates, OPTIFINE_CHUNK_UPDATES_MAX);
    }

    #[test]
    fn optifine_fields_toggle_the_config() {
        let mut cfg = OptiFineConfig::default();
        for field in OptiFineField::ALL {
            let before = field.get(&cfg);
            field.set(&mut cfg, !before);
            assert_eq!(field.get(&cfg), !before, "{}", field.label());
        }
    }

    #[test]
    fn jvm_tuning_fields_toggle_the_config() {
        let mut cfg = JvmTuningConfig::default();
        for field in JvmTuningField::ALL {
            let before = field.get(&cfg);
            field.set(&mut cfg, !before);
            assert_eq!(field.get(&cfg), !before, "{}", field.label());
        }
        assert!(cfg.max_gc_pause_millis.is_none(), "toggles leave the pause alone");
        // Attach is the resolved value: secure mode is the fallback.
        cfg.secure = true;
        cfg.disable_attach = None;
        assert!(JvmTuningField::Attach.get(&cfg));
        JvmTuningField::Attach.set(&mut cfg, false);
        assert!(!JvmTuningField::Attach.get(&cfg), "explicit override wins");
        assert_eq!(cfg.disable_attach, Some(false));
        assert!(cfg.summary(8, Some("4G")).contains("tuning"));
    }
}
