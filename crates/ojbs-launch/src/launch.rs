//! Assemble and spawn the Minecraft 1.8.9 JVM command.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};

use crate::version::{self, VersionJson};
use crate::{assets, download, jre, natives, Error, Result};

/// Credentials and identity passed to the game on the command line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Account {
    pub username: String,
    /// 32 hex chars, no dashes.
    pub uuid: String,
    pub access_token: String,
    pub user_type: String,
    pub user_properties: String,
}

impl Account {
    pub fn offline(username: &str) -> Self {
        Self {
            username: username.to_string(),
            uuid: "00000000000000000000000000000000".to_string(),
            access_token: "0".to_string(),
            user_type: "legacy".to_string(),
            user_properties: "{}".to_string(),
        }
    }

    /// Build from a Lunar `accounts.json` entry (same token the official client uses).
    pub fn from_lunar(account: &ojbs_accounts::lunar::LunarAccount) -> Self {
        Self {
            username: account.profile_name.clone(),
            uuid: ojbs_accounts::lunar::normalize_uuid(&account.profile_id),
            access_token: account.access_token.clone(),
            user_type: "legacy".to_string(),
            user_properties: "{}".to_string(),
        }
    }

    /// Build from a refreshed Microsoft/Minecraft profile (fallback when a Lunar store entry
    /// cannot be updated in place).
    pub fn from_profile(profile: &ojbs_accounts::auth::MinecraftProfile) -> Self {
        Self {
            username: profile.name.clone(),
            uuid: ojbs_accounts::lunar::normalize_uuid(&profile.uuid),
            access_token: profile.access_token.clone(),
            user_type: "legacy".to_string(),
            user_properties: "{}".to_string(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct LaunchRequest {
    /// Version id also used as directory and jar name (1.8.9).
    pub version_id: String,
    /// `.minecraft` root: libraries/, versions/, assets/, runtime/.
    pub mc_root: PathBuf,
    /// Working directory and `--gameDir`.
    pub game_dir: PathBuf,
    /// Override asset root (defaults to `<mc_root>/assets`). Read-only when complete.
    pub assets_dir: Option<PathBuf>,
    /// Explicit Java executable; otherwise discovered by `jre::find_java`.
    pub java: Option<PathBuf>,
    pub account: Account,
    pub xmx: String,
    pub extra_jvm_args: Vec<String>,
    /// Native JVMTI/JNI agent DLL, passed as `-agentpath:<path>`.
    pub agent_path: Option<PathBuf>,
    /// Options appended after `=` in `-agentpath:<path>=<options>`.
    pub agent_options: Option<String>,
    /// Download Mojang's `jre-legacy` runtime when no Java is found (default true).
    pub auto_download_java: bool,
    /// Initial window width/height; 1.8.9 `Main` accepts `--width`/`--height`.
    pub width: Option<u32>,
    pub height: Option<u32>,
    /// Start the game fullscreen (`--fullscreen`).
    pub fullscreen: bool,
}

#[derive(Debug, Clone)]
pub struct LaunchPlan {
    pub java: PathBuf,
    pub args: Vec<String>,
    pub cwd: PathBuf,
    pub main_class: String,
    pub client_jar: PathBuf,
    pub natives_dir: PathBuf,
    pub classpath: Vec<PathBuf>,
    pub natives_files: usize,
    pub libraries_resolved: usize,
    pub libraries_downloaded: usize,
    pub assets_report: assets::AssetReport,
    pub assets_dir: PathBuf,
}

/// JVM property that forces the Lunar mod-menu classpath on (`on`) or off (`off`).
/// `--lunar-menu` / `--no-lunar-menu` on the CLI append it to the extra JVM args.
pub const LUNAR_MENU_PROPERTY: &str = "ojbs.lunarMenu";

/// Whole-name Lunar multiver jars (exact file names).
pub const LUNAR_MENU_JAR_NAMES: &[&str] = &["lunar.jar", "lunar-lang.jar"];

/// Versioned Lunar multiver jars (matched by file-name prefix so a release bump still works).
pub const LUNAR_MENU_JAR_PREFIXES: &[&str] = &[
    "genesis-",
    "common-",
    "legacy-",
    "lunar-platform-mappings-",
];

/// Lunar multiver jars under `<lunar_dir>/offline/multiver`, sorted, existing files only.
/// Empty when the Lunar install is absent, so a non-Lunar install still launches.
/// Third-party jars the multiver classes link against come from
/// [`lunar_dependency_jars`].
pub fn lunar_menu_jars(lunar_dir: &Path) -> Vec<PathBuf> {
    let dir = lunar_dir.join("offline").join("multiver");
    let entries = match std::fs::read_dir(&dir) {
        Ok(entries) => entries,
        Err(_) => return Vec::new(),
    };
    let mut jars: Vec<PathBuf> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.is_file())
        .filter(|path| {
            let name = path
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or("");
            LUNAR_MENU_JAR_NAMES.contains(&name)
                || LUNAR_MENU_JAR_PREFIXES
                    .iter()
                    .any(|prefix| name.starts_with(prefix))
        })
        .collect();
    jars.sort();
    jars
}

/// One third-party jar family the Lunar multiver classpath needs at runtime.
#[derive(Debug, Clone, Copy)]
pub struct LunarDependency {
    /// Jar file-name prefix, dash included ("fastutil-").
    pub artifact: &'static str,
    /// Version proved by a spike or shipped by Lunar; the newest available wins when absent.
    pub preferred: Option<&'static str>,
}

/// Third-party jars Lunar's multiver classes link against that the vanilla 1.8.9
/// classpath does not provide. The rest of Lunar's runtime set is already on it:
/// netty-all 4.0.23, guava 17.0, authlib 1.5.21, commons-lang3 3.3.2, commons-io 2.4,
/// log4j-api/core 2.0-beta9, lwjgl 2.9.4, jinput 2.0.5, jutils 1.0.0 (1.8.9 manifest
/// in `.minecraft`), plus gson 2.2.4 which is too old: genesis shades the gson
/// Lunar ships (2.11.0, `META-INF/maven/com.google.code.gson/gson/pom.properties`)
/// and the Lunar jars are ordered before the vanilla libraries so 2.11.0 wins.
pub const LUNAR_RUNTIME_DEPENDENCIES: &[LunarDependency] = &[
    // No 8.5.12 jar on this machine; `.minecraft` carries 8.5.6, which has
    // `Object2IntMap` (the class the real HUD died on).
    LunarDependency {
        artifact: "fastutil-",
        preferred: None,
    },
    // The menu spike proved 1.10.5 (`Vector3ic`).
    LunarDependency {
        artifact: "joml-",
        preferred: Some("1.10.5"),
    },
];

/// Library folder names under the Lunar install searched for third-party jars.
pub const LUNAR_LIBRARY_DIRS: &[&str] = &["jit/libs", "libraries", "cache"];

/// Cap on directories walked per library root.
const LUNAR_LIBRARY_SCAN_MAX_DIRS: usize = 4096;
/// Cap on directory depth under one root.
const LUNAR_LIBRARY_SCAN_MAX_DEPTH: usize = 12;

/// Library roots for Lunar's third-party jars: the Lunar install's own folders
/// first (its version wins a tie), then the vanilla `.minecraft/libraries`.
pub fn lunar_library_roots(mc_root: &Path, lunar_dir: &Path) -> Vec<PathBuf> {
    let mut roots: Vec<PathBuf> = LUNAR_LIBRARY_DIRS
        .iter()
        .map(|dir| lunar_dir.join(dir))
        .collect();
    roots.push(mc_root.join("libraries"));
    roots
}

/// Every `.jar` under `root`, depth and directory count bounded; unreadable
/// directories are skipped. A missing root yields nothing.
fn scan_jars(root: &Path) -> Vec<PathBuf> {
    let mut jars = Vec::new();
    if !root.is_dir() {
        return jars;
    }
    let mut stack = vec![(root.to_path_buf(), 0usize)];
    let mut dirs = 0usize;
    while let Some((dir, depth)) = stack.pop() {
        if depth > LUNAR_LIBRARY_SCAN_MAX_DEPTH || dirs >= LUNAR_LIBRARY_SCAN_MAX_DIRS {
            continue;
        }
        dirs += 1;
        let entries = match std::fs::read_dir(&dir) {
            Ok(entries) => entries,
            Err(_) => continue,
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push((path, depth + 1));
            } else if path.is_file()
                && path
                    .extension()
                    .and_then(|ext| ext.to_str())
                    .map_or(false, |ext| ext.eq_ignore_ascii_case("jar"))
            {
                jars.push(path);
            }
        }
    }
    jars
}

/// Version of one jar of `artifact` ("fastutil-8.5.6.jar" -> "8.5.6"), or `None`
/// for another artifact and for source/javadoc/native classifiers.
fn dependency_version<'a>(file_name: &'a str, artifact: &str) -> Option<&'a str> {
    let version = file_name.strip_prefix(artifact)?.strip_suffix(".jar")?;
    if version.is_empty()
        || version.contains("-sources")
        || version.contains("-javadoc")
        || version.contains("-natives-")
    {
        return None;
    }
    Some(version)
}

/// Segment-wise version order: numeric segments compare as numbers ("8.5.12" >
/// "8.5.6"), anything else case-insensitively as text.
fn version_cmp(a: &str, b: &str) -> std::cmp::Ordering {
    use std::cmp::Ordering;

    let mut a_parts = a.split(['.', '-', '_', '+']);
    let mut b_parts = b.split(['.', '-', '_', '+']);
    loop {
        match (a_parts.next(), b_parts.next()) {
            (None, None) => return Ordering::Equal,
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(x), Some(y)) => {
                let order = match (x.parse::<u64>(), y.parse::<u64>()) {
                    (Ok(xn), Ok(yn)) => xn.cmp(&yn),
                    _ => x.to_ascii_lowercase().cmp(&y.to_ascii_lowercase()),
                };
                if order != Ordering::Equal {
                    return order;
                }
            }
        }
    }
}

/// Best jar for every dependency in [`LUNAR_RUNTIME_DEPENDENCIES`] under `roots`:
/// the preferred version when present, the newest otherwise. A dependency whose
/// artifact is already on `classpath` (same file-name prefix) is skipped, so the
/// vanilla libraries are never duplicated. Existing files only, deterministic order.
pub fn lunar_dependency_jars(roots: &[PathBuf], classpath: &[PathBuf]) -> Vec<PathBuf> {
    let mut jars: Vec<PathBuf> = roots.iter().flat_map(|root| scan_jars(root)).collect();
    jars.sort();
    jars.dedup();
    let present: Vec<String> = classpath
        .iter()
        .filter_map(|path| path.file_name())
        .map(|name| name.to_string_lossy().to_ascii_lowercase())
        .collect();
    let mut selected = Vec::new();
    for dependency in LUNAR_RUNTIME_DEPENDENCIES {
        let artifact = dependency.artifact.to_ascii_lowercase();
        if present.iter().any(|name| name.starts_with(&artifact)) {
            continue;
        }
        // (is the preferred version, version, path); exact preferred first, then newest.
        let mut best: Option<(bool, String, &PathBuf)> = None;
        for jar in &jars {
            let file_name = match jar.file_name().and_then(|name| name.to_str()) {
                Some(name) => name,
                None => continue,
            };
            let version = match dependency_version(file_name, dependency.artifact) {
                Some(version) => version,
                None => continue,
            };
            let preferred = dependency
                .preferred
                .map_or(false, |wanted| wanted == version);
            let better = match &best {
                None => true,
                Some((best_preferred, best_version, _)) => {
                    (preferred && !best_preferred)
                        || (preferred == *best_preferred
                            && version_cmp(version, best_version)
                                == std::cmp::Ordering::Greater)
                }
            };
            if better {
                best = Some((preferred, version.to_string(), jar));
            }
        }
        if let Some((_, _, path)) = best {
            selected.push(path.clone());
        }
    }
    selected
}


/// `None` means automatic: on when the jars exist and the runtime can load them.
/// Forced Lunar-menu setting from `-Dojbs.lunarMenu=on|off` in the extra JVM args.
/// `None` means automatic: on when the jars exist and the runtime can load them.
pub fn lunar_menu_setting(jvm_args: &[String]) -> Option<bool> {
    let flag = format!("-D{LUNAR_MENU_PROPERTY}=");
    jvm_args
        .iter()
        .rev()
        .find_map(|arg| arg.strip_prefix(&flag))
        .and_then(|value| match value.trim().to_ascii_lowercase().as_str() {
            "on" | "true" | "1" => Some(true),
            "off" | "false" | "0" => Some(false),
            _ => None,
        })
}

/// True when `java` can load the Lunar menu classes (class-file major 61, Java 17+).
/// An undeterminable version is left to the class loader, which fails soft in the helper.
fn lunar_menu_runtime_ok(java: &Path) -> bool {
    jre::java_major(java).map_or(true, |major| major >= 17)
}

/// Substitute `${name}` placeholders in one argument token.
pub fn substitute_placeholders(token: &str, vars: &[(&str, &str)]) -> String {
    let mut out = token.to_string();
    for (key, value) in vars {
        out = out.replace(&format!("${{{key}}}"), value);
    }
    out
}

/// Expand the flat `minecraftArguments` template with launch values.
pub fn game_arguments(
    version: &VersionJson,
    account: &Account,
    game_dir: &Path,
    assets_dir: &Path,
    assets_index_id: &str,
) -> Result<Vec<String>> {
    let template = version.minecraft_arguments.as_deref().ok_or_else(|| {
        Error::Missing(format!(
            "version {} has no minecraftArguments (only 1.8.9-era manifests are supported)",
            version.id
        ))
    })?;
    let game_dir_s = game_dir.to_string_lossy();
    let assets_dir_s = assets_dir.to_string_lossy();
    let vars: Vec<(&str, &str)> = vec![
        ("auth_player_name", account.username.as_str()),
        ("auth_uuid", account.uuid.as_str()),
        ("auth_access_token", account.access_token.as_str()),
        ("auth_session", account.access_token.as_str()),
        ("user_properties", account.user_properties.as_str()),
        ("user_type", account.user_type.as_str()),
        ("version_name", version.id.as_str()),
        ("version_type", "release"),
        ("game_directory", game_dir_s.as_ref()),
        ("assets_root", assets_dir_s.as_ref()),
        ("assets_index_name", assets_index_id),
    ];
    let mut args = Vec::new();
    for token in version::template_tokens(template) {
        let value = substitute_placeholders(&token, &vars);
        if value.contains("${") {
            return Err(Error::Missing(format!(
                "unresolved placeholder in launch argument: {value}"
            )));
        }
        args.push(value);
    }
    Ok(args)
}

/// `--width` / `--height` / `--fullscreen` appended to the manifest's game arguments.
/// Zero sizes are ignored; 1.8.9 `Main` falls back to the persisted options when absent.
pub fn display_args(width: Option<u32>, height: Option<u32>, fullscreen: bool) -> Vec<String> {
    let mut args = Vec::new();
    if let Some(w) = width.filter(|w| *w > 0) {
        args.push("--width".to_string());
        args.push(w.to_string());
    }
    if let Some(h) = height.filter(|h| *h > 0) {
        args.push("--height".to_string());
        args.push(h.to_string());
    }
    if fullscreen {
        args.push("--fullscreen".to_string());
    }
    args
}

// ---------------------------------------------------------------------------
// Low-latency mode
//
// The launcher cannot move the game window, set its swap interval or its timer
// resolution: those live in the game process. It passes one property per knob on
// the JVM command line and the game-side helper (ojbs agent) reads them back.
// ---------------------------------------------------------------------------

/// `-Dojbs.lowLatency=on`: master switch for the game-side low-latency path.
pub const LOW_LATENCY_PROPERTY: &str = "ojbs.lowLatency";
/// `-Dojbs.fpsCap=<n>`: resolved frame cap (never 0; auto is resolved before launch).
pub const LOW_LATENCY_FPS_CAP_PROPERTY: &str = "ojbs.fpsCap";
/// `-Dojbs.vsync=on|off`: swap interval 1/0 for the game window.
pub const LOW_LATENCY_VSYNC_PROPERTY: &str = "ojbs.vsync";
/// `-Dojbs.prerenderedFrames=<n>`: driver pre-render queue guidance (default 1).
pub const LOW_LATENCY_PRERENDER_PROPERTY: &str = "ojbs.prerenderedFrames";
/// `-Dojbs.exclusiveFullscreen=on|off`: true exclusive fullscreen instead of borderless.
pub const LOW_LATENCY_EXCLUSIVE_PROPERTY: &str = "ojbs.exclusiveFullscreen";
/// `-Dojbs.timerResolution=on|off`: helper calls `timeBeginPeriod(1)` in the game process.
pub const LOW_LATENCY_TIMER_PROPERTY: &str = "ojbs.timerResolution";
/// `-Dojbs.rawInput=on|off`: helper registers `RIDEV_INPUTSINK`/raw mouse for the game window.
pub const LOW_LATENCY_RAW_INPUT_PROPERTY: &str = "ojbs.rawInput";
/// `-Dojbs.gcPreset=on|off`: the tuned G1 flag set was applied (informational).
pub const LOW_LATENCY_GC_PRESET_PROPERTY: &str = "ojbs.gcPreset";

/// Refresh rate assumed when `EnumDisplaySettingsW` is unavailable or reports 0/1.
pub const FALLBACK_REFRESH_HZ: u32 = 60;
/// The automatic cap sits this far under the refresh rate (frame-pacing headroom).
pub const FPS_CAP_HEADROOM: u32 = 3;
/// Upper bound for a user-set cap; the GUI config clamps to the same number.
pub const FPS_CAP_MAX: u32 = 1000;
/// Highest `ParallelGCThreads` the G1 preset asks for (1.8.9 world threads stay starved).
pub const GC_THREADS_MAX: u32 = 4;

/// One low-latency launch profile. Persisted by the GUI as
/// [`crate::gui::config::LowLatencyConfig`] and overridable per launch on the CLI.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LowLatencySettings {
    /// The mode itself; off by default (the owner's call: one toggle, opt-in).
    pub enabled: bool,
    /// Frame cap; 0 = automatic (refresh rate minus [`FPS_CAP_HEADROOM`]).
    pub fps_cap: u32,
    /// Vertical sync on the game window (default off).
    pub vsync: bool,
    /// Driver pre-render queue guidance (default 1).
    pub pre_rendered_frames: u32,
    /// Exclusive fullscreen instead of borderless (default off).
    pub exclusive_fullscreen: bool,
    /// Ask the helper for 1 ms timer resolution (default on).
    pub timer_resolution: bool,
    /// Apply the tuned G1 flag set (default on).
    pub gc_preset: bool,
    /// Ask the helper for raw input (default on).
    pub raw_input: bool,
}

impl Default for LowLatencySettings {
    fn default() -> Self {
        Self {
            enabled: false,
            fps_cap: 0,
            vsync: false,
            pre_rendered_frames: 1,
            exclusive_fullscreen: false,
            timer_resolution: true,
            gc_preset: true,
            raw_input: true,
        }
    }
}

impl LowLatencySettings {
    /// Cap actually passed to the game: the explicit cap (clamped to the panel and
    /// [`FPS_CAP_MAX`]) or the automatic `refresh - 3` with a floor of 1.
    pub fn resolved_fps_cap(&self, refresh_hz: u32) -> u32 {
        let refresh = refresh_or_fallback(refresh_hz);
        if self.fps_cap > 0 {
            return self.fps_cap.min(FPS_CAP_MAX).min(refresh);
        }
        refresh.saturating_sub(FPS_CAP_HEADROOM).max(1)
    }

    /// `ParallelGCThreads` for the G1 preset: one per core, never above
    /// [`GC_THREADS_MAX`], never zero.
    pub fn gc_threads(cores: u32) -> u32 {
        cores.clamp(1, GC_THREADS_MAX)
    }

    /// JVM arguments for this profile with the default GC tuning on the pinned
    /// Java 8 runtime. [`Self::jvm_args_with`] is the full form.
    pub fn jvm_args(&self, refresh_hz: u32, cores: u32) -> Vec<String> {
        self.jvm_args_with(
            &JvmTuning::default(),
            &JvmPlanContext {
                java_major: Some(8),
                xmx: None,
                logs_dir: None,
                refresh_hz,
                cores,
            },
        )
    }

    /// JVM arguments for this profile. Empty when the mode is off. The caller merges
    /// them into the extra JVM args with [`merge_jvm_args`] so user flags are never
    /// duplicated (the user's value wins by being there first).
    pub fn jvm_args_with(&self, tuning: &JvmTuning, ctx: &JvmPlanContext<'_>) -> Vec<String> {
        if !self.enabled {
            return Vec::new();
        }
        let lane = JavaLane::from_major(ctx.java_major);
        let cap = self.resolved_fps_cap(ctx.refresh_hz);
        let mut args = Vec::new();
        if self.gc_preset {
            // G1 tuned for a 1.8.9 client: short pause target, a reserved old-gen slice
            // so a chunk rebuild does not force a full collection, and few GC threads
            // so the collector does not fight the render thread for cores.
            // G1NewSizePercent is experimental on 8u51 and on 17/21/25, hence the unlock.
            args.extend(gc_preset_args(tuning, lane, ctx.cores));
        }
        args.extend(gc_extra_args(tuning, ctx.cores, ctx.xmx));
        if tuning.gc_log {
            if let Some(logs_dir) = ctx.logs_dir {
                args.extend(gc_log_args(lane, &gc_log_path(logs_dir)));
            }
        }
        let properties = [
            (LOW_LATENCY_PROPERTY, "on".to_string()),
            (LOW_LATENCY_FPS_CAP_PROPERTY, cap.to_string()),
            (LOW_LATENCY_VSYNC_PROPERTY, on_off(self.vsync).to_string()),
            (
                LOW_LATENCY_PRERENDER_PROPERTY,
                self.pre_rendered_frames.max(1).to_string(),
            ),
            (
                LOW_LATENCY_EXCLUSIVE_PROPERTY,
                on_off(self.exclusive_fullscreen).to_string(),
            ),
            (
                LOW_LATENCY_TIMER_PROPERTY,
                on_off(self.timer_resolution).to_string(),
            ),
            (LOW_LATENCY_RAW_INPUT_PROPERTY, on_off(self.raw_input).to_string()),
            (LOW_LATENCY_GC_PRESET_PROPERTY, on_off(self.gc_preset).to_string()),
        ];
        for (key, value) in properties {
            args.push(format!("-D{key}={value}"));
        }
        args
    }

    /// One-line state for the GUI caption and `--print-latency-plan`.
    pub fn summary(&self, refresh_hz: u32) -> String {
        if !self.enabled {
            return "low-latency off".to_string();
        }
        format!(
            "low-latency on · {} Hz · cap {} · vsync {} · pre-render {} · exclusive {} · timer {} · G1 {} · raw input {}",
            refresh_or_fallback(refresh_hz),
            self.resolved_fps_cap(refresh_hz),
            on_off(self.vsync),
            self.pre_rendered_frames.max(1),
            on_off(self.exclusive_fullscreen),
            on_off(self.timer_resolution),
            on_off(self.gc_preset),
            on_off(self.raw_input),
        )
    }
}

// ---------------------------------------------------------------------------
// JVM flag hardening (research/100-intel-jvm-tuning.md §2-3, §8, §11-13)
//
// The base preset is validated against the pinned runtime, Mojang
// `jre-legacy` = Java 8u51-b16 (HotSpot 25.51-b03), with
//   java.exe -XX:+PrintFlagsFinal -version
// and by launching the exact flag set (exit 0). The observed values live in
// [`JRE_LEGACY_8U51_FLAGS`]; G1NewSizePercent is experimental there (default 5)
// and only listed with -XX:+UnlockExperimentalVMOptions, which the preset
// always passes. Every flag the preset emits exists on 8u51; the flags that
// are 17+ only (UseZGC, ZGenerational) are recorded as absent and are never
// emitted on the Java 8 lane.
//
// Tuning is a separate value ([`JvmTuning`]) so the persisted GUI profile
// keeps its existing JSON shape: the same knobs are reachable as -Dojbs.gc*
// JVM properties (CLI `--jvm-arg -Dojbs.gcPause=37`, or the GUI extra-JVM-args
// field) and through [`JvmTuningFlags`] for a future dedicated CLI switch.
// ---------------------------------------------------------------------------

/// The pinned runtime's exact build, the reference for the flag table below.
pub const JRE_LEGACY_VERSION: &str = "1.8.0_51-b16 (HotSpot 25.51-b03)";

/// Default `-XX:MaxGCPauseMillis` for the low-latency G1 preset.
pub const GC_PAUSE_DEFAULT_MS: u32 = 20;
/// A/B values the preset is tuned against (research/100 §13 action 2).
pub const GC_PAUSE_AB_MS: &[u32] = &[20, 37, 50];
/// Accepted range for a configured pause target, clamped on both ends.
pub const GC_PAUSE_MIN_MS: u32 = 5;
/// Upper bound of the pause target; a longer target is a different collector question.
pub const GC_PAUSE_MAX_MS: u32 = 200;
/// `ConcGCThreads` never exceeds this: concurrent marking competes with the render thread.
pub const CONC_GC_THREADS_MAX: u32 = 2;
/// GC log file name inside the game's `logs` directory.
pub const GC_LOG_FILE: &str = "gc.log";

/// `-Dojbs.gcPause=<ms>`: override `MaxGCPauseMillis` (A/B: 20 / 37 / 50).
pub const GC_PAUSE_PROPERTY: &str = "ojbs.gcPause";
/// `-Dojbs.gcParallelRefProc=on|off`.
pub const GC_PARALLEL_REF_PROC_PROPERTY: &str = "ojbs.gcParallelRefProc";
/// `-Dojbs.gcDisableExplicit=on|off`.
pub const GC_DISABLE_EXPLICIT_PROPERTY: &str = "ojbs.gcDisableExplicit";
/// `-Dojbs.gcPreTouch=on|off`: `-Xms` = `-Xmx` plus `AlwaysPreTouch`.
pub const GC_PRE_TOUCH_PROPERTY: &str = "ojbs.gcPreTouch";
/// `-Dojbs.gcConcThreads=on|off`: capped `ConcGCThreads`.
pub const GC_CONC_THREADS_PROPERTY: &str = "ojbs.gcConcThreads";
/// `-Dojbs.gcThreadPriority=on|off`: `ThreadPriorityPolicy=1` experiment.
pub const GC_THREAD_PRIORITY_PROPERTY: &str = "ojbs.gcThreadPriority";
/// `-Dojbs.gcAttach=on|off`: attach mechanism (off = `DisableAttachMechanism`).
pub const GC_ATTACH_PROPERTY: &str = "ojbs.gcAttach";
/// `-Dojbs.gcSecure=on|off`: `--secure` policy, attach off unless overridden.
pub const GC_SECURE_PROPERTY: &str = "ojbs.gcSecure";
/// `-Dojbs.gcLog=on|off`: write `<game_dir>/logs/gc.log`.
pub const GC_LOG_PROPERTY: &str = "ojbs.gcLog";

/// Runtime lane for JVM flags: the exact major, bucketed only for display.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct JavaLane {
    major: u32,
}

impl JavaLane {
    /// The pinned 1.8.9 runtime (`jre-legacy`, 8u51).
    pub const JAVA8: Self = Self { major: 8 };
    /// Lunar's own 1.8.9 runtime (Zulu 17).
    pub const JAVA17: Self = Self { major: 17 };

    /// Bucket a detected major. `None` (undeterminable) keeps the pinned Java 8
    /// lane, which is what 1.8.9 launches on today.
    pub fn from_major(major: Option<u32>) -> Self {
        Self {
            major: major.unwrap_or(8).max(1),
        }
    }

    /// Detect from a `java` executable via [`crate::jre::java_major`].
    pub fn detect(java: &Path) -> Self {
        Self::from_major(jre::java_major(java))
    }

    pub fn major(self) -> u32 {
        self.major
    }

    pub fn is_java8(self) -> bool {
        self.major <= 8
    }

    pub fn is_java17_plus(self) -> bool {
        self.major >= 17
    }

    /// Java 9+ has unified logging; the legacy `-Xloggc` string is for 8 only.
    pub fn uses_unified_gc_log(self) -> bool {
        self.major >= 9
    }

    pub fn label(self) -> &'static str {
        match self.major {
            0..=8 => "Java 8 (jre-legacy 8u51)",
            9..=16 => "Java 9-16",
            _ => "Java 17+",
        }
    }
}

/// Garbage collector the preset selects. ZGC needs Java 11+; the Java 8 lane
/// falls back to G1, the only collector the preset is validated on there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GcCollector {
    G1,
    Zgc,
}

impl Default for GcCollector {
    fn default() -> Self {
        Self::G1
    }
}

/// Clamp a configured pause target into [`GC_PAUSE_MIN_MS`]..=[`GC_PAUSE_MAX_MS`].
pub fn gc_pause_millis(ms: u32) -> u32 {
    ms.clamp(GC_PAUSE_MIN_MS, GC_PAUSE_MAX_MS)
}

/// Parse a pause target from text (CLI value or property).
pub fn parse_gc_pause(value: &str) -> Option<u32> {
    value.trim().parse::<u32>().ok().map(gc_pause_millis)
}

/// Parse the `on|off|true|false|1|0|yes|no` spelling the CLI and properties share.
pub fn parse_on_off(value: &str) -> Option<bool> {
    match value.trim().to_ascii_lowercase().as_str() {
        "on" | "true" | "1" | "yes" => Some(true),
        "off" | "false" | "0" | "no" => Some(false),
        _ => None,
    }
}

/// Opt-in GC/JVM tuning on top of the low-latency base preset.
///
/// Kept separate from [`LowLatencySettings`] so the persisted GUI profile keeps
/// its shape; [`JvmTuningFlags`] parses the CLI form and [`Self::from_properties`]
/// reads the `-Dojbs.gc*` form that `--jvm-arg` and the GUI extra-args field
/// already carry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JvmTuning {
    /// `-XX:MaxGCPauseMillis`; `None` keeps [`GC_PAUSE_DEFAULT_MS`].
    pub max_gc_pause_millis: Option<u32>,
    pub collector: GcCollector,
    pub parallel_ref_proc: bool,
    pub disable_explicit_gc: bool,
    /// `-Xms` = `-Xmx` plus `-XX:+AlwaysPreTouch`.
    pub always_pre_touch: bool,
    /// Emit a capped `-XX:ConcGCThreads`.
    pub conc_gc_threads: bool,
    /// `-XX:ThreadPriorityPolicy=1` experiment.
    pub thread_priority_policy: bool,
    /// `None` follows [`Self::secure`]; `Some` is an explicit override.
    pub disable_attach: Option<bool>,
    /// `--secure`: disables the attach mechanism unless overridden.
    pub secure: bool,
    /// Write `<logs_dir>/gc.log`.
    pub gc_log: bool,
}

impl Default for JvmTuning {
    fn default() -> Self {
        Self {
            max_gc_pause_millis: None,
            collector: GcCollector::G1,
            parallel_ref_proc: false,
            disable_explicit_gc: false,
            always_pre_touch: false,
            conc_gc_threads: false,
            thread_priority_policy: false,
            disable_attach: None,
            secure: false,
            gc_log: false,
        }
    }
}

impl JvmTuning {
    /// Resolved pause target: the explicit value clamped, or the 20 ms default.
    pub fn pause_millis(&self) -> u32 {
        gc_pause_millis(self.max_gc_pause_millis.unwrap_or(GC_PAUSE_DEFAULT_MS))
    }

    /// Attach mechanism disabled: explicit toggle first, `--secure` otherwise.
    pub fn attach_disabled(&self) -> bool {
        self.disable_attach.unwrap_or(self.secure)
    }

    /// Capped concurrent GC threads, or `None` when the toggle is off.
    pub fn conc_gc_threads_for(&self, cores: u32) -> Option<u32> {
        if !self.conc_gc_threads {
            return None;
        }
        Some(((cores.max(1) + 2) / 4).clamp(1, CONC_GC_THREADS_MAX))
    }

    /// Collector that can actually run on `lane`: ZGC is Java 11+ only.
    pub fn effective_collector(&self, lane: JavaLane) -> GcCollector {
        match self.collector {
            GcCollector::Zgc if lane.major() < 11 => GcCollector::G1,
            other => other,
        }
    }

    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }

    /// Read `-Dojbs.gc*` properties from an argument list. Later occurrences win;
    /// unknown values are ignored (the token stays a plain JVM property).
    pub fn from_properties(args: &[String]) -> Self {
        let mut tuning = Self::default();
        for arg in args {
            let Some(rest) = arg.strip_prefix("-D") else {
                continue;
            };
            let Some((name, value)) = rest.split_once('=') else {
                continue;
            };
            match name {
                GC_PAUSE_PROPERTY => {
                    if let Some(ms) = parse_gc_pause(value) {
                        tuning.max_gc_pause_millis = Some(ms);
                    }
                }
                GC_PARALLEL_REF_PROC_PROPERTY => {
                    if let Some(on) = parse_on_off(value) {
                        tuning.parallel_ref_proc = on;
                    }
                }
                GC_DISABLE_EXPLICIT_PROPERTY => {
                    if let Some(on) = parse_on_off(value) {
                        tuning.disable_explicit_gc = on;
                    }
                }
                GC_PRE_TOUCH_PROPERTY => {
                    if let Some(on) = parse_on_off(value) {
                        tuning.always_pre_touch = on;
                    }
                }
                GC_CONC_THREADS_PROPERTY => {
                    if let Some(on) = parse_on_off(value) {
                        tuning.conc_gc_threads = on;
                    }
                }
                GC_THREAD_PRIORITY_PROPERTY => {
                    if let Some(on) = parse_on_off(value) {
                        tuning.thread_priority_policy = on;
                    }
                }
                GC_ATTACH_PROPERTY => {
                    if let Some(on) = parse_on_off(value) {
                        tuning.disable_attach = Some(!on);
                    }
                }
                GC_SECURE_PROPERTY => {
                    if let Some(on) = parse_on_off(value) {
                        tuning.secure = on;
                    }
                }
                GC_LOG_PROPERTY => {
                    if let Some(on) = parse_on_off(value) {
                        tuning.gc_log = on;
                    }
                }
                _ => {}
            }
        }
        tuning
    }

    /// Tuning-only JVM arguments (pause target, opt-in extras, GC log). The G1
    /// base preset stays in [`LowLatencySettings::jvm_args_with`].
    pub fn flag_args(
        &self,
        lane: JavaLane,
        cores: u32,
        xmx: Option<&str>,
        logs_dir: Option<&Path>,
    ) -> Vec<String> {
        let mut args = Vec::new();
        if self.max_gc_pause_millis.is_some() {
            args.push(format!("-XX:MaxGCPauseMillis={}", self.pause_millis()));
        }
        args.extend(gc_extra_args(self, cores, xmx));
        if self.gc_log {
            if let Some(logs_dir) = logs_dir {
                args.extend(gc_log_args(lane, &gc_log_path(logs_dir)));
            }
        }
        args
    }

    /// One-line state for `--print-latency-plan`.
    pub fn summary(&self, lane: JavaLane, cores: u32, xmx: Option<&str>) -> String {
        let pre_touch = match (self.always_pre_touch, xmx) {
            (false, _) => "off".to_string(),
            (true, Some(xmx)) => format!("on (-Xms={xmx})"),
            (true, None) => "on (skipped: no -Xmx)".to_string(),
        };
        let conc = self
            .conc_gc_threads_for(cores)
            .map_or("off".to_string(), |threads| threads.to_string());
        format!(
            "tuning      {} · pause {} ms · {} · ref-proc {} · explicit-gc {} · pre-touch {} · conc {} · prio {} · attach {} · gc-log {}",
            lane.label(),
            self.pause_millis(),
            match self.effective_collector(lane) {
                GcCollector::G1 => "G1",
                GcCollector::Zgc => "ZGC",
            },
            on_off(self.parallel_ref_proc),
            on_off(self.disable_explicit_gc),
            pre_touch,
            conc,
            on_off(self.thread_priority_policy),
            on_off(self.attach_disabled()),
            on_off(self.gc_log),
        )
    }
}

/// Everything [`LowLatencySettings::jvm_args_with`] needs besides the profile:
/// runtime version, heap, log directory and the machine's core count.
#[derive(Debug, Clone, Default)]
pub struct JvmPlanContext<'a> {
    pub java_major: Option<u32>,
    /// `-Xmx` as configured ("4G", "3072M"); required for the `-Xms`/pre-touch pair.
    pub xmx: Option<&'a str>,
    /// Directory that receives `gc.log` when the log toggle is on.
    pub logs_dir: Option<&'a Path>,
    pub refresh_hz: u32,
    pub cores: u32,
}

/// Base G1/ZGC preset for one runtime lane.
pub fn gc_preset_args(tuning: &JvmTuning, lane: JavaLane, cores: u32) -> Vec<String> {
    let mut args = Vec::new();
    match tuning.effective_collector(lane) {
        GcCollector::G1 => {
            args.push("-XX:+UnlockExperimentalVMOptions".to_string());
            args.push("-XX:+UseG1GC".to_string());
            args.push(format!("-XX:MaxGCPauseMillis={}", tuning.pause_millis()));
            args.push("-XX:G1NewSizePercent=20".to_string());
            args.push("-XX:G1ReservePercent=20".to_string());
            args.push(format!(
                "-XX:ParallelGCThreads={}",
                LowLatencySettings::gc_threads(cores)
            ));
            // Keeps the JVM from mapping the perf-data page shared with other tools;
            // removes a known pause source on Windows.
            args.push("-XX:+PerfDisableSharedMem".to_string());
        }
        GcCollector::Zgc => {
            args.push("-XX:+UseZGC".to_string());
            // ZGenerational exists in 21u only: absent in 17u, removed from 25u
            // after JEP 474 made generational ZGC the default (never on Java 8).
            if lane.major() == 21 {
                args.push("-XX:+ZGenerational".to_string());
            }
        }
    }
    args
}

/// Opt-in extras, each independent of the base preset.
pub fn gc_extra_args(tuning: &JvmTuning, cores: u32, xmx: Option<&str>) -> Vec<String> {
    let mut args = Vec::new();
    if tuning.parallel_ref_proc {
        args.push("-XX:+ParallelRefProcEnabled".to_string());
    }
    if tuning.disable_explicit_gc {
        args.push("-XX:+DisableExplicitGC".to_string());
    }
    if tuning.always_pre_touch {
        // -Xms must equal -Xmx for pre-touch to commit the whole heap once.
        if let Some(xmx) = xmx {
            args.push(format!("-Xms{xmx}"));
            args.push("-XX:+AlwaysPreTouch".to_string());
        }
    }
    if let Some(threads) = tuning.conc_gc_threads_for(cores) {
        args.push(format!("-XX:ConcGCThreads={threads}"));
    }
    if tuning.thread_priority_policy {
        args.push("-XX:ThreadPriorityPolicy=1".to_string());
    }
    if tuning.attach_disabled() {
        args.push("-XX:+DisableAttachMechanism".to_string());
    }
    args
}

/// `gc.log` under the game's logs directory.
pub fn gc_log_path(logs_dir: &Path) -> PathBuf {
    logs_dir.join(GC_LOG_FILE)
}

/// Aikar's GC logging strings, split by runtime: `-Xloggc` plus rotation flags
/// for Java 8-10 (every flag verified on 8u51), unified `-Xlog:gc*` for Java 9+.
pub fn gc_log_args(lane: JavaLane, path: &Path) -> Vec<String> {
    let path = path.display();
    if lane.uses_unified_gc_log() {
        // `file=` keeps a Windows drive-letter colon from splitting the output field.
        vec![format!(
            "-Xlog:gc*:file={path}:time,uptime:filecount=5,filesize=1M"
        )]
    } else {
        vec![
            format!("-Xloggc:{path}"),
            "-verbose:gc".to_string(),
            "-XX:+PrintGCDetails".to_string(),
            "-XX:+PrintGCDateStamps".to_string(),
            "-XX:+PrintGCTimeStamps".to_string(),
            "-XX:+UseGCLogFileRotation".to_string(),
            "-XX:NumberOfGCLogFiles=5".to_string(),
            "-XX:GCLogFileSize=1M".to_string(),
        ]
    }
}

/// Merge [`JvmTuning::flag_args`] into an existing argument list. The list's
/// flags always win, including a user `-Xms`: the paired `-Xms`/pre-touch
/// additions are dropped when one is already present. Returns how many were added.
pub fn merge_tuning_args(
    args: &mut Vec<String>,
    tuning: &JvmTuning,
    lane: JavaLane,
    cores: u32,
    xmx: Option<&str>,
    logs_dir: Option<&Path>,
) -> usize {
    let mut additions = tuning.flag_args(lane, cores, xmx, logs_dir);
    if args.iter().any(|arg| arg.starts_with("-Xms")) {
        additions.retain(|arg| !arg.starts_with("-Xms") && arg != "-XX:+AlwaysPreTouch");
    }
    merge_jvm_args(args, additions)
}

/// Lunar's documented heap targets (system RAM MiB -> heap MiB): 3 GB for 8 GB,
/// 4 GB for 16 GB, 6 GB for 32 GB+, and never more than half of system RAM.
pub const LUNAR_HEAP_GUIDANCE_MB: &[(u32, u32)] = &[(8192, 3072), (16384, 4096), (32768, 6144)];

/// Recommended heap for `system_ram_mb`, following [`LUNAR_HEAP_GUIDANCE_MB`]
/// and the never-more-than-half rule. Small or unknown RAM falls back to 2 GB,
/// then to half of RAM.
pub fn lunar_heap_guidance_mb(system_ram_mb: u32) -> u32 {
    let mut target = 2048;
    for &(ram, heap) in LUNAR_HEAP_GUIDANCE_MB {
        if system_ram_mb >= ram {
            target = heap;
        }
    }
    let half = system_ram_mb / 2;
    target.min(half).max(512.min(half))
}

fn gb_label(mb: u32) -> String {
    if mb % 1024 == 0 {
        format!("{} GB", mb / 1024)
    } else {
        format!("{:.1} GB", mb as f64 / 1024.0)
    }
}

/// The Lunar RAM guidance line for `--print-latency-plan`, printed when the heap
/// is user-set. Informational: an over-half heap is called out, never rejected.
pub fn heap_guidance_line(system_ram_mb: u32, heap_mb: u32) -> String {
    let recommended = lunar_heap_guidance_mb(system_ram_mb);
    let verdict = if heap_mb > system_ram_mb / 2 {
        "over half of RAM: lower it (the launch is not blocked)"
    } else if heap_mb > recommended {
        "above guidance, under half of RAM"
    } else if heap_mb < recommended / 2 {
        "well below guidance"
    } else {
        "within guidance"
    };
    format!(
        "heap        guidance 3 GB for 8 GB RAM, 4 GB for 16 GB, 6 GB for 32 GB+, never more than half of RAM; this machine {} -> {}, configured {} ({})",
        gb_label(system_ram_mb),
        gb_label(recommended),
        gb_label(heap_mb),
        verdict
    )
}

/// Parse an `-Xmx` value ("4G", "3072M") into MiB. A unit suffix is required.
pub fn heap_mb_from_xmx(xmx: &str) -> Option<u32> {
    let mut chars = xmx.trim().chars();
    let unit = chars.next_back()?.to_ascii_uppercase();
    let value: u32 = chars.as_str().trim().parse().ok()?;
    match unit {
        'M' => Some(value),
        'G' => Some(value.saturating_mul(1024)),
        'T' => Some(value.saturating_mul(1024 * 1024)),
        _ => None,
    }
}

/// Apply a requested pause target over the preset's own default. An explicit
/// user value (anything other than the 20 ms preset default) still wins.
/// Returns true when the list changed.
pub fn apply_pause_override(args: &mut Vec<String>, ms: Option<u32>) -> bool {
    let Some(ms) = ms else {
        return false;
    };
    let wanted = format!("-XX:MaxGCPauseMillis={}", gc_pause_millis(ms));
    let preset = format!("-XX:MaxGCPauseMillis={GC_PAUSE_DEFAULT_MS}");
    match args
        .iter()
        .position(|arg| arg.starts_with("-XX:MaxGCPauseMillis="))
    {
        Some(index) if args[index] == preset => {
            if args[index] == wanted {
                return false;
            }
            args[index] = wanted;
            true
        }
        Some(_) => false,
        None => {
            args.push(wanted);
            true
        }
    }
}

/// Lines `--print-latency-plan` adds beyond the existing profile dump: the GC
/// tuning state and, when the heap is user-set, Lunar's RAM guidance.
pub fn latency_plan_extras(
    tuning: &JvmTuning,
    java_major: Option<u32>,
    cores: u32,
    xmx: Option<&str>,
    system_ram_mb: Option<u32>,
) -> Vec<String> {
    let lane = JavaLane::from_major(java_major);
    let mut lines = vec![tuning.summary(lane, cores, xmx)];
    if let (Some(ram), Some(xmx)) = (system_ram_mb, xmx) {
        if let Some(heap) = heap_mb_from_xmx(xmx) {
            lines.push(heap_guidance_line(ram, heap));
        }
    }
    lines
}

/// CLI form of [`JvmTuning`], parsed like [`OptionsFlags`]: one flag at a time,
/// last one wins. `main.rs` can feed tokens through [`Self::apply`].
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct JvmTuningFlags {
    pub tuning: JvmTuning,
    pub explicit: bool,
}

impl JvmTuningFlags {
    /// Consume one flag, with the next token when it takes a value. Returns
    /// `Ok(true)` when it was ours, `Ok(false)` when not, `Err` on a bad value.
    pub fn apply(&mut self, flag: &str, value: Option<&str>) -> std::result::Result<bool, String> {
        let (flag, inline) = match flag.split_once('=') {
            Some((flag, inline)) => (flag, Some(inline)),
            None => (flag, None),
        };
        let value = inline.or(value);
        match flag {
            "--gc-pause" => {
                let raw = value.ok_or("--gc-pause needs a value in milliseconds")?;
                let ms = parse_gc_pause(raw)
                    .ok_or_else(|| format!("--gc-pause must be a number, got '{raw}'"))?;
                self.tuning.max_gc_pause_millis = Some(ms);
            }
            "--gc-g1" => self.tuning.collector = GcCollector::G1,
            "--gc-zgc" => self.tuning.collector = GcCollector::Zgc,
            "--gc-parallel-ref-proc" => self.tuning.parallel_ref_proc = true,
            "--no-gc-parallel-ref-proc" => self.tuning.parallel_ref_proc = false,
            "--gc-disable-explicit" => self.tuning.disable_explicit_gc = true,
            "--no-gc-disable-explicit" => self.tuning.disable_explicit_gc = false,
            "--gc-pretouch" => self.tuning.always_pre_touch = true,
            "--no-gc-pretouch" => self.tuning.always_pre_touch = false,
            "--gc-conc-threads" => self.tuning.conc_gc_threads = true,
            "--no-gc-conc-threads" => self.tuning.conc_gc_threads = false,
            "--gc-thread-priority" => self.tuning.thread_priority_policy = true,
            "--no-gc-thread-priority" => self.tuning.thread_priority_policy = false,
            "--secure" => self.tuning.secure = true,
            "--no-secure" => self.tuning.secure = false,
            "--disable-attach" => self.tuning.disable_attach = Some(true),
            "--enable-attach" => self.tuning.disable_attach = Some(false),
            "--gc-log" => self.tuning.gc_log = true,
            "--no-gc-log" => self.tuning.gc_log = false,
            _ => return Ok(false),
        }
        self.explicit = true;
        Ok(true)
    }

    pub fn usage() -> &'static [(&'static str, &'static str)] {
        &[
            (
                "--gc-pause <ms>",
                "MaxGCPauseMillis target for the G1 preset (default 20; A/B: 37, 50)",
            ),
            (
                "--gc-g1 | --gc-zgc",
                "collector for the preset (ZGC needs Java 11+, ignored on Java 8)",
            ),
            ("--gc-parallel-ref-proc", "add -XX:+ParallelRefProcEnabled"),
            ("--gc-disable-explicit", "add -XX:+DisableExplicitGC"),
            ("--gc-pretouch", "add -Xms=-Xmx and -XX:+AlwaysPreTouch"),
            ("--gc-conc-threads", "cap -XX:ConcGCThreads at 2"),
            (
                "--gc-thread-priority",
                "experiment: -XX:ThreadPriorityPolicy=1",
            ),
            (
                "--secure",
                "disable the JVM attach mechanism (-XX:+DisableAttachMechanism)",
            ),
            ("--gc-log", "write the GC log to <game_dir>/logs/gc.log"),
        ]
    }
}

/// One `-XX` flag checked against the pinned runtime.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VerifiedJvmFlag {
    pub name: &'static str,
    /// `PrintFlagsFinal` value, or `None` when the flag does not exist.
    pub observed: Option<&'static str>,
}

const fn vf(name: &'static str, observed: Option<&'static str>) -> VerifiedJvmFlag {
    VerifiedJvmFlag { name, observed }
}

/// `-XX` flags the preset can emit, verified on [`JRE_LEGACY_VERSION`] with
/// `java.exe -XX:+PrintFlagsFinal -version`. Experimental flags are only listed
/// by that command with `-XX:+UnlockExperimentalVMOptions`, which the preset
/// passes. `None` means the flag does not exist on 8u51 and must never be
/// emitted there. Values were read on an 8-core host (ergonomics like
/// `ParallelGCThreads=8` depend on the machine).
pub const JRE_LEGACY_8U51_FLAGS: &[VerifiedJvmFlag] = &[
    vf(
        "UnlockExperimentalVMOptions",
        Some("accepted; not listed by PrintFlagsFinal"),
    ),
    vf("UseG1GC", Some("false {product}")),
    vf("MaxGCPauseMillis", Some("4294967295 {product}")),
    vf(
        "G1NewSizePercent",
        Some("5 {experimental}; needs +UnlockExperimentalVMOptions"),
    ),
    vf("G1ReservePercent", Some("10 {product}")),
    vf("ParallelGCThreads", Some("8 {product} on this host")),
    vf("PerfDisableSharedMem", Some("false {product}")),
    vf("AlwaysPreTouch", Some("false {product}")),
    vf("DisableExplicitGC", Some("false {product}")),
    vf("ParallelRefProcEnabled", Some("false {product}")),
    vf("ConcGCThreads", Some("0 {product}")),
    vf("ThreadPriorityPolicy", Some("0 {product}")),
    vf("DisableAttachMechanism", Some("false {product}")),
    vf("UseGCLogFileRotation", Some("false {product}")),
    vf("NumberOfGCLogFiles", Some("0 {product}")),
    vf("GCLogFileSize", Some("8192 {product}")),
    vf("PrintGCDetails", Some("false {manageable}")),
    vf("PrintGCDateStamps", Some("false {manageable}")),
    vf("PrintGCTimeStamps", Some("false {manageable}")),
    vf("G1HeapRegionSize", Some("0 {product}")),
    vf("InitiatingHeapOccupancyPercent", Some("45 {product}")),
    vf("G1HeapWastePercent", Some("5 {product}")),
    vf("G1MixedGCCountTarget", Some("8 {product}")),
    vf(
        "G1MixedGCLiveThresholdPercent",
        Some("85 {experimental}"),
    ),
    vf("G1RSetUpdatingPauseTimePercent", Some("10 {product}")),
    vf("ReservedCodeCacheSize", Some("251658240 {pd product}")),
    vf("ExplicitGCInvokesConcurrent", Some("false {product}")),
    vf("UseDynamicNumberOfGCThreads", Some("false {product}")),
    vf("SurvivorRatio", Some("8 {product}")),
    vf("MaxTenuringThreshold", Some("15 {product}")),
    vf("GCTimeRatio", Some("99 {product}")),
    vf(
        "G1SATBBufferEnqueueingThresholdPercent",
        Some("60 {product}"),
    ),
    vf("G1ConcMarkStepDurationMillis", Some("10.000000 {product}")),
    vf("G1ConcRSHotCardLimit", Some("4 {product}")),
    vf(
        "G1ConcRefinementServiceIntervalMillis",
        Some("300 {product}"),
    ),
    vf("AggressiveOpts", Some("false {product}; absent on 17u+")),
    vf(
        "UseFastAccessorMethods",
        Some("false {product}; absent on 17u+"),
    ),
    vf("MaxInlineLevel", Some("9 {product}")),
    vf("MaxNodeLimit", Some("75000 {C2 product}")),
    vf("NodeLimitFudgeFactor", Some("2000 {C2 product}")),
    vf("DontCompileHugeMethods", Some("true {product}")),
    vf("NmethodSweepActivity", Some("10 {product}")),
    vf("UseFPUForSpilling", Some("true {C2 product}")),
    vf("UseXMMForArrayCopy", Some("true {product}")),
    vf("UseZGC", None),
    vf("ZGenerational", None),
];

/// Lookup in [`JRE_LEGACY_8U51_FLAGS`].
pub fn verified_flag_8u51(name: &str) -> Option<&'static VerifiedJvmFlag> {
    JRE_LEGACY_8U51_FLAGS.iter().find(|flag| flag.name == name)
}

/// `-XX` flag name from one argument (`-XX:+UseG1GC` -> `UseG1GC`), sign and
/// value dropped like [`jvm_flag_key`] does.
pub fn xx_flag_name(arg: &str) -> Option<&str> {
    let rest = arg.strip_prefix("-XX:")?;
    let rest = rest
        .strip_prefix('+')
        .or_else(|| rest.strip_prefix('-'))
        .unwrap_or(rest);
    let name = rest.split('=').next().unwrap_or(rest);
    if name.is_empty() {
        None
    } else {
        Some(name)
    }
}

/// `on` / `off`, the spelling every `-Dojbs.*` boolean property uses.
pub fn on_off(flag: bool) -> &'static str {
    if flag {
        "on"
    } else {
        "off"
    }
}

/// A reported refresh rate, or [`FALLBACK_REFRESH_HZ`] for the 0/1 "hardware default"
/// values some drivers return.
pub fn refresh_or_fallback(hz: u32) -> u32 {
    if hz <= 1 {
        FALLBACK_REFRESH_HZ
    } else {
        hz
    }
}

/// Current display refresh rate via `EnumDisplaySettingsW`, [`FALLBACK_REFRESH_HZ`]
/// when the query fails. Enumeration only: nothing is changed on the monitor.
#[cfg(windows)]
pub fn display_refresh_hz() -> u32 {
    use windows::core::PCWSTR;
    use windows::Win32::Graphics::Gdi::{EnumDisplaySettingsW, DEVMODEW, ENUM_CURRENT_SETTINGS};

    let mut mode = DEVMODEW {
        dmSize: std::mem::size_of::<DEVMODEW>() as u16,
        ..Default::default()
    };
    // SAFETY: `mode` is a live, correctly sized DEVMODEW with dmSize set.
    let ok = unsafe { EnumDisplaySettingsW(PCWSTR::null(), ENUM_CURRENT_SETTINGS, &mut mode) };
    if !ok.as_bool() {
        return FALLBACK_REFRESH_HZ;
    }
    refresh_or_fallback(mode.dmDisplayFrequency)
}

/// Non-Windows builds cannot query the display: always [`FALLBACK_REFRESH_HZ`].
#[cfg(not(windows))]
pub fn display_refresh_hz() -> u32 {
    FALLBACK_REFRESH_HZ
}

/// Duplicate-detection key of one JVM flag: `-Dname` for properties, `-XX:Name` for
/// `-XX` options (the `+`/`-` sign and any `=value` are not part of the key). `None`
/// for anything else, which then only matches an identical argument.
pub fn jvm_flag_key(arg: &str) -> Option<String> {
    if let Some(rest) = arg.strip_prefix("-D") {
        let name = rest.split('=').next().unwrap_or(rest);
        if name.is_empty() {
            return None;
        }
        return Some(format!("-D{name}"));
    }
    if let Some(rest) = arg.strip_prefix("-XX:") {
        let rest = rest
            .strip_prefix('+')
            .or_else(|| rest.strip_prefix('-'))
            .unwrap_or(rest);
        let name = rest.split('=').next().unwrap_or(rest);
        if name.is_empty() {
            return None;
        }
        return Some(format!("-XX:{name}"));
    }
    None
}

/// Append `additions` to `args`, skipping any flag whose key is already present.
/// Returns how many were appended. The existing argument always wins.
pub fn merge_jvm_args(args: &mut Vec<String>, additions: Vec<String>) -> usize {
    let mut added = 0;
    for addition in additions {
        let duplicate = match jvm_flag_key(&addition) {
            Some(key) => args
                .iter()
                .any(|existing| jvm_flag_key(existing).as_deref() == Some(key.as_str())),
            None => args.contains(&addition),
        };
        if !duplicate {
            args.push(addition);
            added += 1;
        }
    }
    added
}

/// Resolve everything, ensure files are present, and produce the exact command to run.
/// `log` receives progress lines (asset counts, extraction totals).
pub fn build_plan(req: &LaunchRequest, log: &mut dyn FnMut(&str)) -> Result<LaunchPlan> {
    let version_dir = req.mc_root.join("versions").join(&req.version_id);
    let version_json = version_dir.join(format!("{}.json", req.version_id));
    if !version_json.is_file() {
        return Err(Error::Missing(format!(
            "version manifest not found: {}",
            version_json.display()
        )));
    }
    let version = VersionJson::load(&version_json)?;

    // Client jar.
    let client_jar = version_dir.join(format!("{}.jar", version.id));
    if let Some(client) = &version.downloads.client {
        if let Some(url) = &client.url {
            download::ensure_file(
                &client_jar,
                url,
                client.sha1.as_deref(),
                client.size,
                true,
            )?;
        }
    }
    if !client_jar.is_file() {
        return Err(Error::Missing(format!(
            "client jar not found and could not be downloaded: {}",
            client_jar.display()
        )));
    }

    // Libraries: artifacts onto the classpath, native classifiers extracted.
    let libraries_dir = req.mc_root.join("libraries");
    let resolved = version::resolve_libraries(
        &version,
        &libraries_dir,
        version::os_name(),
        version::arch_bits(),
    );
    // The client jar leads the classpath; libraries follow.
    let mut classpath: Vec<PathBuf> = vec![client_jar.clone()];
    let mut seen: HashSet<PathBuf> = HashSet::new();
    seen.insert(client_jar.clone());
    let mut natives_jars: Vec<(PathBuf, Vec<String>)> = Vec::new();
    let mut libraries_downloaded = 0usize;

    for lib in &resolved {
        if let Some(artifact) = &lib.artifact {
            if download::ensure_file(
                &artifact.path,
                &artifact.url,
                artifact.sha1.as_deref(),
                artifact.size,
                true,
            )? {
                libraries_downloaded += 1;
            }
            if seen.insert(artifact.path.clone()) {
                classpath.push(artifact.path.clone());
            }
        }
        if let Some(native) = &lib.natives_jar {
            if download::ensure_file(
                &native.path,
                &native.url,
                native.sha1.as_deref(),
                native.size,
                true,
            )? {
                libraries_downloaded += 1;
            }
            natives_jars.push((native.path.clone(), lib.excludes.clone()));
        }
    }
    if classpath.is_empty() {
        return Err(Error::Missing(format!(
            "no libraries resolved from {}",
            version_json.display()
        )));
    }

    let natives_dir = version_dir.join("natives");
    let mut natives_files = 0usize;
    for (jar, excludes) in &natives_jars {
        natives_files += natives::extract_jar(jar, &natives_dir, excludes)?;
    }
    log(&format!(
        "libraries: {} resolved, {} classpath jars, {} downloaded",
        resolved.len(),
        classpath.len(),
        libraries_downloaded
    ));
    log(&format!(
        "natives: {} jars -> {} files in {}",
        natives_jars.len(),
        natives_files,
        natives_dir.display()
    ));

    // Log4j configuration referenced by the manifest.
    let mut jvm_args: Vec<String> = vec![format!("-Xmx{}", req.xmx)];
    if let Some(client) = version.logging.as_ref().and_then(|l| l.client.as_ref()) {
        if let (Some(arg), Some(file)) = (&client.argument, &client.file) {
            if let (Some(url), Some(id)) = (&file.url, &file.id) {
                let path = req
                    .mc_root
                    .join("assets")
                    .join("log_configs")
                    .join(id);
                download::ensure_file(&path, url, file.sha1.as_deref(), file.size, true)?;
                jvm_args.push(arg.replace("${path}", &path.to_string_lossy()));
            }
        }
    }

    // Assets.
    let assets_dir = req
        .assets_dir
        .clone()
        .unwrap_or_else(|| req.mc_root.join("assets"));
    let index_ref = match (&version.asset_index, &version.assets) {
        (Some(r), _) => r.clone(),
        (None, Some(id)) => version::AssetIndexRef {
            id: id.clone(),
            sha1: None,
            size: None,
            url: None,
            total_size: None,
        },
        (None, None) => {
            return Err(Error::Missing(
                "version manifest has no asset index".to_string(),
            ))
        }
    };
    let index = assets::ensure_index(&assets_dir, &index_ref)?;
    log(&format!(
        "assets: index {} ({} objects) at {}",
        index_ref.id,
        index.objects.len(),
        assets_dir.display()
    ));
    let mut progress = |done: usize, total: usize, downloaded: usize| {
        if done == total || done % 250 == 0 {
            log(&format!(
                "assets: {done}/{total} checked, {downloaded} downloaded"
            ));
        }
    };
    let assets_report = assets::ensure_objects(&assets_dir, &index, &mut progress)?;

    // Java runtime. 1.8.9 is pinned to Java 8 (`jre-legacy`): an explicit --java always wins,
    // then a bundled Java 8 under <mc-root>/runtime, then a system Java 8. Anything else
    // installs jre-legacy unless downloads are disabled, so a modern JDK never silently
    // launches 1.8.9.
    let java = if let Some(explicit) = req.java.as_deref() {
        let java = jre::find_java(Some(explicit), &req.mc_root)?;
        if !jre::is_java8(&java) {
            log(&format!(
                "java: warning: {} is not Java 8; 1.8.9 is pinned to Java 8 (--java wins)",
                java.display()
            ));
        }
        java
    } else if let Some(bundled) = jre::find_bundled_java(&req.mc_root) {
        log(&format!("java: using bundled Java 8 at {}", bundled.display()));
        bundled
    } else {
        let discovered = jre::find_java(None, &req.mc_root).ok();
        match discovered {
            Some(found) if jre::is_java8(&found) => {
                log(&format!("java: using system Java 8 at {}", found.display()));
                found
            }
            Some(found) if req.auto_download_java => {
                log(&format!(
                    "java: {} is not Java 8; installing Mojang jre-legacy for 1.8.9",
                    found.display()
                ));
                install_jre_legacy(&req.mc_root, log)?
            }
            Some(found) => {
                log(&format!(
                    "java: warning: {} is not Java 8; 1.8.9 expects Java 8 (pass --java to choose a runtime)",
                    found.display()
                ));
                found
            }
            None if req.auto_download_java => {
                log("java: no local runtime found; installing Mojang jre-legacy (Java 8)");
                install_jre_legacy(&req.mc_root, log)?
            }
            None => {
                return Err(Error::Missing(format!(
                    "no Java 8 runtime found. Pass --java <path>, allow the jre-legacy download, or let the official launcher populate {}/runtime",
                    req.mc_root.display()
                )))
            }
        }
    };

    // Lunar mod-menu classpath: the Lunar multiver jars are Java 17 class files, so they are
    // only added when the chosen runtime can load them. --no-lunar-menu (or
    // -Dojbs.lunarMenu=off) opts out; without a runtime flag the menu is on when jars exist.
    let lunar_setting = lunar_menu_setting(&req.extra_jvm_args);
    if lunar_setting == Some(false) {
        log("lunar-menu: disabled");
    } else {
        let lunar_root = crate::profile::default_lunar_dir();
        let lunar_jars = lunar_menu_jars(&lunar_root);
        if lunar_jars.is_empty() {
            if lunar_setting == Some(true) {
                log(&format!(
                    "lunar-menu: enabled but no Lunar jars under {}; using the ojbs menu",
                    lunar_root.join("offline").join("multiver").display()
                ));
            }
        } else if !lunar_menu_runtime_ok(&java) {
            log(&format!(
                "lunar-menu: skipped {} jar(s): {} is older than Java 17, the Lunar menu needs Java 17+; the game runs with the ojbs menu",
                lunar_jars.len(),
                java.display()
            ));
        } else {
            let mut lunar_classpath: Vec<PathBuf> = Vec::new();
            for jar in &lunar_jars {
                if seen.insert(jar.clone()) {
                    lunar_classpath.push(jar.clone());
                }
            }
            let library_roots = lunar_library_roots(&req.mc_root, &lunar_root);
            for jar in lunar_dependency_jars(&library_roots, &classpath) {
                if seen.insert(jar.clone()) {
                    lunar_classpath.push(jar);
                }
            }
            // Before the vanilla libraries: genesis shades the gson Lunar ships (2.11.0)
            // and it must win over the 1.8.9 manifest's gson 2.2.4.
            classpath.splice(1..1, lunar_classpath.iter().cloned());
            log(&format!(
                "lunar-menu: added {} jar(s): {}",
                lunar_classpath.len(),
                lunar_classpath
                    .iter()
                    .map(|jar| jar.display().to_string())
                    .collect::<Vec<_>>()
                    .join(";")
            ));
        }
    }

    // JVM flags.
    jvm_args.push(format!("-Djava.library.path={}", natives_dir.display()));
    jvm_args.push("-Dminecraft.launcher.brand=ojbs-launch".to_string());
    jvm_args.push(format!(
        "-Dminecraft.launcher.version={}",
        env!("CARGO_PKG_VERSION")
    ));
    if let Some(agent) = &req.agent_path {
        if !agent.is_file() {
            return Err(Error::Missing(format!(
                "agent DLL not found: {}",
                agent.display()
            )));
        }
        jvm_args.push(format!("-agentpath:{}", agent.display()));
        if let Some(options) = &req.agent_options {
            if !options.is_empty() {
                let last = jvm_args.last_mut().expect("agent arg just pushed");
                last.push('=');
                last.push_str(options);
            }
        }
    }
    jvm_args.extend(req.extra_jvm_args.iter().cloned());

    // Optional GC tuning carried as -Dojbs.gc* JVM properties (CLI --jvm-arg, or the
    // GUI's extra JVM args field). Appended after the user args with the same merge
    // rules, so an explicit -XX flag or -Xms still wins.
    let mut tuning = JvmTuning::from_properties(&req.extra_jvm_args);
    if !tuning.is_default() {
        let lane = JavaLane::from_major(jre::java_major(&java));
        let cores = std::thread::available_parallelism()
            .map(|n| n.get() as u32)
            .unwrap_or(1);
        let logs_dir = req.game_dir.join("logs");
        if tuning.gc_log {
            std::fs::create_dir_all(&logs_dir)?;
        }
        // The property beats our own preset default, never an explicit user flag.
        apply_pause_override(&mut jvm_args, tuning.max_gc_pause_millis.take());
        let added = merge_tuning_args(
            &mut jvm_args,
            &tuning,
            lane,
            cores,
            Some(req.xmx.as_str()),
            Some(&logs_dir),
        );
        if added > 0 {
            log(&format!(
                "gc-tuning: {added} flag(s) from -Dojbs.gc* properties ({})",
                lane.label()
            ));
        }
    }

    // Classpath.
    let classpath_string = std::env::join_paths(classpath.iter())
        .map_err(|e| Error::Missing(format!("invalid classpath entry: {e}")))?
        .to_string_lossy()
        .into_owned();

    // Game arguments.
    std::fs::create_dir_all(&req.game_dir)?;
    // Lunar/OptiFine option defaults, only when the caller asked through
    // -Dojbs.optionsWrite=seed|fill|reset|off in the extra JVM args. The CLI
    // applies its own flags through ensure_lunar_defaults instead.
    if let Some(options_mode) = options_mode_from_jvm_args(&req.extra_jvm_args) {
        if options_mode != OptionsMode::Off {
            let options_plan = plan_options(&req.game_dir, options_mode)?;
            if options_plan.will_write() {
                for line in options_plan.plan_lines() {
                    log(&line);
                }
                log(&apply_options(&options_plan)?.summary());
            }
        }
    }
    let game_args = game_arguments(
        &version,
        &req.account,
        &req.game_dir,
        &assets_dir,
        &index_ref.id,
    )?;
    let mut game_args = game_args;
    game_args.extend(display_args(req.width, req.height, req.fullscreen));

    let mut args = jvm_args;
    args.push("-cp".to_string());
    args.push(classpath_string);
    args.push(version.main_class.clone());
    args.extend(game_args);

    Ok(LaunchPlan {
        java,
        args,
        cwd: req.game_dir.clone(),
        main_class: version.main_class,
        client_jar,
        natives_dir,
        classpath,
        natives_files,
        libraries_resolved: resolved.len(),
        libraries_downloaded,
        assets_report,
        assets_dir,
    })
}

/// Spawn the plan as a child process with inherited stdio.
pub fn spawn(plan: &LaunchPlan) -> Result<Child> {
    Command::new(&plan.java)
        .args(&plan.args)
        .current_dir(&plan.cwd)
        .stdin(Stdio::inherit())
        .stdout(Stdio::inherit())
        .stderr(Stdio::inherit())
        .spawn()
        .map_err(Error::Io)
}

/// Install Mojang's `jre-legacy` under `<mc-root>/runtime` and return its `java` path.
fn install_jre_legacy(mc_root: &Path, log: &mut dyn FnMut(&str)) -> Result<PathBuf> {
    let report = crate::runtime::ensure_jre_legacy(mc_root, log)?;
    log(&format!(
        "java: installed {} {} at {} ({} files, {} downloaded)",
        report.component,
        report.version,
        report.java.display(),
        report.files_checked,
        report.files_downloaded
    ));
    Ok(report.java)
}

// ---------------------------------------------------------------------------
// Lunar / OptiFine option defaults
//
// Lunar ships no options.txt of its own: vanilla settings live in the
// instance's options.txt and OptiFine's in optionsof.txt (the 1.8.9 name; the
// later ofOptions.txt naming is 1.14+). `assets/lunar-config/game/Default/`
// therefore only carries Lunar's mod settings, and its sound_settings.txt has
// no overrides (`{"version":44,"coreVersion":4}`), so every sound category is
// the vanilla 1.0. What this section seeds:
//   - options.txt: vanilla 1.8.9 defaults, the baseline Lunar starts from
//     because it never rewrites the file;
//   - optionsof.txt: the OptiFine values Lunar forces at runtime
//     (research/70-lunar-performance-from-source.md §5).
// Other OptiFine keys are deliberately absent: an absent key means "OptiFine's
// own code default", which is exactly what Lunar's first run has too. Writing
// a guessed default would move the instance away from parity, not toward it.
// ---------------------------------------------------------------------------

/// Vanilla 1.8.9 `options.txt` (the file Lunar leaves to the instance).
pub const GAME_OPTIONS_FILE: &str = "options.txt";
/// OptiFine 1.8.9 settings file (the later `ofOptions.txt` naming is 1.14+).
pub const OPTIFINE_OPTIONS_FILE: &str = "optionsof.txt";
/// Suffix of the backup kept next to a file before it is replaced.
pub const OPTIONS_BACKUP_SUFFIX: &str = ".ojbs-bak";
/// JVM property that selects the options write mode (`seed`, `fill`, `reset`, `off`).
pub const OPTIONS_WRITE_PROPERTY: &str = "ojbs.optionsWrite";

/// One `key:value` default for an options file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OptionDefault {
    pub key: &'static str,
    pub value: &'static str,
}

const fn opt(key: &'static str, value: &'static str) -> OptionDefault {
    OptionDefault { key, value }
}

/// Vanilla 1.8.9 `options.txt` defaults, in the order the game saves them.
/// `saturation` is OptiFine's slider, stored in the same file.
pub const VANILLA_OPTIONS_DEFAULTS: &[OptionDefault] = &[
    opt("invertYMouse", "false"),
    opt("mouseSensitivity", "0.5"),
    opt("fov", "0.0"),
    opt("gamma", "0.0"),
    opt("saturation", "0.0"),
    opt("renderDistance", "8"),
    opt("guiScale", "0"),
    opt("particles", "0"),
    opt("bobView", "true"),
    opt("anaglyph3d", "false"),
    opt("maxFps", "120"),
    opt("fboEnable", "true"),
    opt("difficulty", "2"),
    opt("fancyGraphics", "true"),
    opt("ao", "2"),
    opt("renderClouds", "true"),
    opt("resourcePacks", "[]"),
    opt("incompatibleResourcePacks", "[]"),
    opt("lastServer", ""),
    opt("lang", "en_US"),
    opt("chatVisibility", "0"),
    opt("chatColors", "true"),
    opt("chatLinks", "true"),
    opt("chatLinksPrompt", "true"),
    opt("chatOpacity", "1.0"),
    opt("snooperEnabled", "true"),
    opt("fullscreen", "false"),
    opt("enableVsync", "false"),
    opt("useVbo", "true"),
    opt("hideServerAddress", "false"),
    opt("advancedItemTooltips", "false"),
    opt("pauseOnLostFocus", "true"),
    opt("touchscreen", "false"),
    opt("overrideWidth", "0"),
    opt("overrideHeight", "0"),
    opt("heldItemTooltips", "true"),
    opt("chatHeightFocused", "1.0"),
    opt("chatHeightUnfocused", "0.44366196"),
    opt("chatScale", "1.0"),
    opt("chatWidth", "1.0"),
    opt("showInventoryAchievementHint", "false"),
    opt("mipmapLevels", "4"),
    opt("streamBytesPerPixel", "0.5"),
    opt("streamMicVolume", "1.0"),
    opt("streamSystemVolume", "1.0"),
    opt("streamKbps", "0.5412844"),
    opt("streamFps", "0.31690142"),
    opt("streamCompression", "1"),
    opt("streamSendMetadata", "true"),
    opt("streamPreferredServer", ""),
    opt("streamChatEnabled", "0"),
    opt("streamChatUserFilter", "0"),
    opt("streamMicToggleBehavior", "0"),
    opt("forceUnicodeFont", "false"),
    opt("allowBlockAlternatives", "true"),
    opt("reducedDebugInfo", "false"),
    opt("useNativeTransport", "true"),
    opt("entityShadows", "true"),
    opt("realmsNotifications", "true"),
    opt("key_key.attack", "-100"),
    opt("key_key.use", "-99"),
    opt("key_key.forward", "17"),
    opt("key_key.left", "30"),
    opt("key_key.back", "31"),
    opt("key_key.right", "32"),
    opt("key_key.jump", "57"),
    opt("key_key.sneak", "42"),
    opt("key_key.sprint", "29"),
    opt("key_key.drop", "16"),
    opt("key_key.inventory", "18"),
    opt("key_key.chat", "20"),
    opt("key_key.playerlist", "15"),
    opt("key_key.pickItem", "-98"),
    opt("key_key.command", "53"),
    opt("key_key.screenshot", "60"),
    opt("key_key.togglePerspective", "63"),
    opt("key_key.smoothCamera", "0"),
    opt("key_key.streamStartStop", "64"),
    opt("key_key.streamPauseUnpause", "65"),
    opt("key_key.streamCommercial", "0"),
    opt("key_key.streamToggleMic", "0"),
    opt("key_key.fullscreen", "87"),
    opt("key_key.spectatorOutlines", "0"),
    opt("key_key.hotbar.1", "2"),
    opt("key_key.hotbar.2", "3"),
    opt("key_key.hotbar.3", "4"),
    opt("key_key.hotbar.4", "5"),
    opt("key_key.hotbar.5", "6"),
    opt("key_key.hotbar.6", "19"),
    opt("key_key.hotbar.7", "33"),
    opt("key_key.hotbar.8", "9"),
    opt("key_key.hotbar.9", "44"),
    opt("soundCategory_master", "1.0"),
    opt("soundCategory_music", "1.0"),
    opt("soundCategory_record", "1.0"),
    opt("soundCategory_weather", "1.0"),
    opt("soundCategory_block", "1.0"),
    opt("soundCategory_hostile", "1.0"),
    opt("soundCategory_neutral", "1.0"),
    opt("soundCategory_player", "1.0"),
    opt("soundCategory_ambient", "1.0"),
    opt("modelPart_cape", "true"),
    opt("modelPart_jacket", "true"),
    opt("modelPart_left_sleeve", "true"),
    opt("modelPart_right_sleeve", "true"),
    opt("modelPart_left_pants_leg", "true"),
    opt("modelPart_right_pants_leg", "true"),
    opt("modelPart_hat", "true"),
];

/// OptiFine 1.8.9 `optionsof.txt` values Lunar forces. Everything else is left
/// to OptiFine's code defaults; see the section comment above.
pub const OPTIFINE_OPTIONS_DEFAULTS: &[OptionDefault] = &[
    // Lunar leaves Fast Render on when no shader or replay export needs the
    // normal path; Fast Render is what makes 1.8.9 playable out of the box.
    opt("ofFastRender", "true"),
    // Lunar PerformanceSettings.renderRegions defaults to true and mirrors it
    // into ofRenderRegions (research/70 §5 O2).
    opt("ofRenderRegions", "true"),
    // Fast Render forces antialiasing off; Lunar restores the saved level when
    // it turns Fast Render back off (research/70 §5 O1/O3).
    opt("ofAaLevel", "0"),
    // Lunar's zoom mod drives OptiFine's zoom; the ZOOM mod is bound to LAlt
    // (KEY_LMENU = 56 in LWJGL, the mods.json default) (research/70 §5 O4).
    opt("key_of.key.zoom", "56"),
];

/// Line ending of an options file: preserved exactly on rewrite.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineEnding {
    Lf,
    Crlf,
}

impl LineEnding {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Lf => "\n",
            Self::Crlf => "\r\n",
        }
    }

    /// CRLF when the bytes contain at least one; LF otherwise (and for empty input).
    pub fn detect(bytes: &[u8]) -> Self {
        if bytes.windows(2).any(|pair| pair == b"\r\n") {
            Self::Crlf
        } else {
            Self::Lf
        }
    }
}

/// How the original bytes decoded. Java 8 on Windows writes options.txt in the
/// platform charset, so a non-UTF-8 file is kept byte-for-byte through Latin-1
/// (every byte maps to one char and back).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TextEncoding {
    Utf8,
    Latin1,
}

impl TextEncoding {
    fn decode(bytes: &[u8]) -> (String, Self) {
        match std::str::from_utf8(bytes) {
            Ok(text) => (text.to_string(), Self::Utf8),
            Err(_) => (
                bytes.iter().map(|&byte| byte as char).collect(),
                Self::Latin1,
            ),
        }
    }

    fn encode(self, text: &str) -> Vec<u8> {
        match self {
            Self::Utf8 => text.as_bytes().to_vec(),
            Self::Latin1 => text
                .chars()
                .map(|ch| {
                    if (ch as u32) < 256 {
                        ch as u32 as u8
                    } else {
                        b'?'
                    }
                })
                .collect(),
        }
    }
}

const UTF8_BOM: &[u8] = &[0xEF, 0xBB, 0xBF];

/// One options file in memory: every original line kept in order, with its
/// key/value split at the first colon (values may contain colons).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OptionsDocument {
    bom: bool,
    encoding: TextEncoding,
    line_ending: LineEnding,
    trailing_newline: bool,
    lines: Vec<OptionsLine>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct OptionsLine {
    raw: String,
    key: Option<String>,
    value: String,
}

impl OptionsLine {
    fn parse(raw: &str) -> Self {
        match raw.find(':') {
            Some(colon) => Self {
                raw: raw.to_string(),
                key: Some(raw[..colon].to_string()),
                value: raw[colon + 1..].to_string(),
            },
            None => Self {
                raw: raw.to_string(),
                key: None,
                value: String::new(),
            },
        }
    }

    fn set_value(&mut self, value: &str) {
        let Some(key) = self.key.clone() else {
            return;
        };
        self.value = value.to_string();
        self.raw = format!("{key}:{value}");
    }
}

impl OptionsDocument {
    pub fn new() -> Self {
        Self {
            bom: false,
            encoding: TextEncoding::Utf8,
            line_ending: LineEnding::Lf,
            trailing_newline: true,
            lines: Vec::new(),
        }
    }

    pub fn parse(bytes: &[u8]) -> Self {
        let bom = bytes.starts_with(UTF8_BOM);
        let body = if bom { &bytes[UTF8_BOM.len()..] } else { bytes };
        let line_ending = LineEnding::detect(body);
        let (text, encoding) = TextEncoding::decode(body);
        let trailing_newline = text.ends_with('\n');
        let mut lines = Vec::new();
        if !text.is_empty() {
            let mut raw_lines: Vec<&str> = text.split('\n').collect();
            if trailing_newline {
                raw_lines.pop();
            }
            lines = raw_lines
                .into_iter()
                .map(|line| line.strip_suffix('\r').unwrap_or(line))
                .map(OptionsLine::parse)
                .collect();
        }
        Self {
            bom,
            encoding,
            line_ending,
            trailing_newline,
            lines,
        }
    }

    pub fn to_bytes(&self) -> Vec<u8> {
        let separator = self.line_ending.as_str();
        let mut text = String::new();
        for (index, line) in self.lines.iter().enumerate() {
            if index > 0 {
                text.push_str(separator);
            }
            text.push_str(&line.raw);
        }
        if self.trailing_newline && !self.lines.is_empty() {
            text.push_str(separator);
        }
        let mut bytes = Vec::new();
        if self.bom {
            bytes.extend_from_slice(UTF8_BOM);
        }
        bytes.extend_from_slice(&self.encoding.encode(&text));
        bytes
    }

    pub fn bom(&self) -> bool {
        self.bom
    }

    pub fn line_ending(&self) -> LineEnding {
        self.line_ending
    }

    /// Last value for `key`, like the game's map-based loader.
    pub fn get(&self, key: &str) -> Option<&str> {
        self.lines
            .iter()
            .rev()
            .find(|line| line.key.as_deref() == Some(key))
            .map(|line| line.value.as_str())
    }

    pub fn contains(&self, key: &str) -> bool {
        self.lines.iter().any(|line| line.key.as_deref() == Some(key))
    }

    pub fn keys(&self) -> impl Iterator<Item = &str> {
        self.lines.iter().filter_map(|line| line.key.as_deref())
    }

    /// Append `key:value` only when the key appears nowhere. False when present.
    pub fn insert_missing(&mut self, key: &str, value: &str) -> bool {
        if self.contains(key) {
            return false;
        }
        self.lines.push(OptionsLine {
            raw: format!("{key}:{value}"),
            key: Some(key.to_string()),
            value: value.to_string(),
        });
        true
    }

    /// Set every occurrence of `key`; returns how many lines actually changed.
    pub fn set(&mut self, key: &str, value: &str) -> usize {
        let mut changed = 0;
        for line in &mut self.lines {
            if line.key.as_deref() == Some(key) && line.value != value {
                line.set_value(value);
                changed += 1;
            }
        }
        changed
    }
}

impl Default for OptionsDocument {
    fn default() -> Self {
        Self::new()
    }
}

/// Longest accepted key (characters) in a per-key options override.
pub const OPTION_OVERRIDE_KEY_MAX_CHARS: usize = 64;
/// Longest accepted value (characters) in a per-key options override.
pub const OPTION_OVERRIDE_VALUE_MAX_CHARS: usize = 256;

/// Where an override key belongs among the two options files.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum OverrideTarget {
    Vanilla,
    OptiFine,
    Unknown,
}

fn override_target(key: &str) -> OverrideTarget {
    if VANILLA_OPTIONS_DEFAULTS.iter().any(|default| default.key == key) {
        OverrideTarget::Vanilla
    } else if OPTIFINE_OPTIONS_DEFAULTS
        .iter()
        .any(|default| default.key == key)
        || key.starts_with("of")
    {
        // `of*` keys live in optionsof.txt; this also admits the extra
        // OptiFine keys the settings GUI writes (ofSmoothFps, ofChunkUpdates).
        OverrideTarget::OptiFine
    } else {
        OverrideTarget::Unknown
    }
}

fn validate_option_key(key: &str) -> Result<()> {
    if key.is_empty() {
        return Err(Error::Missing("option override key is empty".to_string()));
    }
    if key.chars().count() > OPTION_OVERRIDE_KEY_MAX_CHARS {
        return Err(Error::Missing(format!(
            "option override key exceeds {OPTION_OVERRIDE_KEY_MAX_CHARS} characters"
        )));
    }
    if key.contains(':') {
        return Err(Error::Missing(format!(
            "option override key contains ':': {key:?}"
        )));
    }
    if key.chars().any(|ch| ch.is_control() || ch.is_whitespace()) {
        return Err(Error::Missing(format!(
            "option override key contains control or whitespace: {key:?}"
        )));
    }
    Ok(())
}

fn validate_option_value(key: &str, value: &str) -> Result<()> {
    if value.chars().count() > OPTION_OVERRIDE_VALUE_MAX_CHARS {
        return Err(Error::Missing(format!(
            "option override value for '{key}' exceeds {OPTION_OVERRIDE_VALUE_MAX_CHARS} characters"
        )));
    }
    if value.chars().any(char::is_control) {
        return Err(Error::Missing(format!(
            "option override value for '{key}' contains a control character"
        )));
    }
    Ok(())
}

/// Validate and dedupe per-key overrides. Repeated keys keep the last value
/// (at the first key's position). Keys reject empty, `:`, whitespace/control
/// characters and more than [`OPTION_OVERRIDE_KEY_MAX_CHARS`]; values reject
/// control characters and more than [`OPTION_OVERRIDE_VALUE_MAX_CHARS`].
pub fn normalize_option_overrides<K: AsRef<str>, V: AsRef<str>>(
    overrides: &[(K, V)],
) -> Result<Vec<(String, String)>> {
    let mut normalized: Vec<(String, String)> = Vec::new();
    for (raw_key, raw_value) in overrides {
        let key = raw_key.as_ref();
        let value = raw_value.as_ref();
        validate_option_key(key)?;
        validate_option_value(key, value)?;
        if let Some(entry) = normalized.iter_mut().find(|(existing, _)| existing == key) {
            entry.1 = value.to_string();
        } else {
            normalized.push((key.to_string(), value.to_string()));
        }
    }
    Ok(normalized)
}

fn effective_defaults(
    defaults: &[OptionDefault],
    overrides: &[(String, String)],
) -> Vec<(String, String)> {
    let mut table: Vec<(String, String)> = defaults
        .iter()
        .map(|default| (default.key.to_string(), default.value.to_string()))
        .collect();
    for (key, value) in overrides {
        if let Some(entry) = table.iter_mut().find(|(existing, _)| existing == key) {
            entry.1 = value.clone();
        } else {
            table.push((key.clone(), value.clone()));
        }
    }
    table
}

fn default_value<'a>(defaults: &'a [(String, String)], key: &str) -> Option<&'a str> {
    defaults
        .iter()
        .find(|(existing, _)| existing == key)
        .map(|(_, value)| value.as_str())
}

fn plan_options_file(
    path: PathBuf,
    label: &'static str,
    defaults: &[(String, String)],
    mode: OptionsMode,
) -> Result<OptionsFilePlan> {
    let existed = path.is_file();
    let document = if existed {
        OptionsDocument::parse(&std::fs::read(&path)?)
    } else {
        OptionsDocument::new()
    };
    let mut changes = Vec::new();
    let mut kept = 0;
    if !existed || mode != OptionsMode::Seed {
        for (key, value) in defaults {
            match document.get(key) {
                None => changes.push(OptionsChange {
                    key: key.clone(),
                    previous: None,
                    value: value.clone(),
                    action: OptionsAction::Fill,
                }),
                Some(current) => {
                    if mode == OptionsMode::Reset && current != value {
                        changes.push(OptionsChange {
                            key: key.clone(),
                            previous: Some(current.to_string()),
                            value: value.clone(),
                            action: OptionsAction::Reset,
                        });
                    } else {
                        kept += 1;
                    }
                }
            }
        }
    } else {
        kept = defaults
            .iter()
            .filter(|(key, _)| document.contains(key))
            .count();
    }
    let mut unknown_keys: Vec<&str> = document
        .keys()
        .filter(|key| default_value(defaults, key).is_none())
        .collect();
    unknown_keys.sort_unstable();
    unknown_keys.dedup();
    Ok(OptionsFilePlan {
        path,
        label,
        existed,
        changes,
        kept,
        unknown: unknown_keys.len(),
    })
}

/// Plan the options writes for `game_dir` with per-key overrides merged over the
/// default tables. Vanilla keys (`VANILLA_OPTIONS_DEFAULTS`) land in `options.txt`;
/// OptiFine keys (`OPTIFINE_OPTIONS_DEFAULTS` or any `of*` key) land in
/// `optionsof.txt`. Unknown keys are reported in [`OptionsPlan::unknown_overrides`]
/// and in [`OptionsPlan::plan_lines`] without failing. Empty `overrides` is
/// identical to [`plan_options`].
///
/// GUI wiring (one line, e.g. from `gui::worker` before `build_plan`):
/// `ensure_lunar_defaults_with_overrides(game_dir, mode, &cfg.optifine.option_overrides(), &mut log)?;`
pub fn plan_options_with_overrides<K: AsRef<str>, V: AsRef<str>>(
    game_dir: &Path,
    mode: OptionsMode,
    overrides: &[(K, V)],
) -> Result<OptionsPlan> {
    let normalized = normalize_option_overrides(overrides)?;
    let mut vanilla: Vec<(String, String)> = Vec::new();
    let mut optifine: Vec<(String, String)> = Vec::new();
    let mut unknown_overrides: Vec<String> = Vec::new();
    for (key, value) in normalized {
        match override_target(&key) {
            OverrideTarget::Vanilla => vanilla.push((key, value)),
            OverrideTarget::OptiFine => optifine.push((key, value)),
            OverrideTarget::Unknown => {
                if !unknown_overrides.contains(&key) {
                    unknown_overrides.push(key);
                }
            }
        }
    }
    if mode == OptionsMode::Off {
        return Ok(OptionsPlan {
            game_dir: game_dir.to_path_buf(),
            mode,
            files: Vec::new(),
            unknown_overrides,
        });
    }
    let vanilla_defaults = effective_defaults(VANILLA_OPTIONS_DEFAULTS, &vanilla);
    let optifine_defaults = effective_defaults(OPTIFINE_OPTIONS_DEFAULTS, &optifine);
    let files = vec![
        plan_options_file(
            game_dir.join(GAME_OPTIONS_FILE),
            GAME_OPTIONS_FILE,
            &vanilla_defaults,
            mode,
        )?,
        plan_options_file(
            game_dir.join(OPTIFINE_OPTIONS_FILE),
            OPTIFINE_OPTIONS_FILE,
            &optifine_defaults,
            mode,
        )?,
    ];
    Ok(OptionsPlan {
        game_dir: game_dir.to_path_buf(),
        mode,
        files,
        unknown_overrides,
    })
}

/// Plan the options writes for `game_dir` without touching anything.
pub fn plan_options(game_dir: &Path, mode: OptionsMode) -> Result<OptionsPlan> {
    plan_options_with_overrides::<&str, &str>(game_dir, mode, &[])
}

/// Plan options using the GUI's persisted OptiFine toggles as per-key overrides
/// (mirrors `OptiFineConfig::option_overrides()` in `gui::config`).
#[cfg(windows)]
pub fn plan_options_for_optifine_config(
    game_dir: &Path,
    mode: OptionsMode,
    config: &crate::gui::config::OptiFineConfig,
) -> Result<OptionsPlan> {
    let overrides = config.option_overrides();
    plan_options_with_overrides(game_dir, mode, &overrides)
}

/// What to do with the options files.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OptionsMode {
    /// Create the files when they are absent; leave existing files untouched.
    Seed,
    /// Fill in only the keys that are missing.
    Fill,
    /// Rewrite every known key to its default (unknown keys and order kept).
    Reset,
    /// Do not touch the files.
    Off,
}

impl Default for OptionsMode {
    fn default() -> Self {
        Self::Seed
    }
}

impl OptionsMode {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Seed => "seed",
            Self::Fill => "fill",
            Self::Reset => "reset",
            Self::Off => "off",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "seed" | "first-run" | "firstrun" => Some(Self::Seed),
            "fill" | "apply" | "on" => Some(Self::Fill),
            "reset" => Some(Self::Reset),
            "off" | "none" => Some(Self::Off),
            _ => None,
        }
    }
}

/// The options flags as the CLI parses them. `main.rs` feeds each flag through
/// [`OptionsFlags::apply_flag`]; the last flag wins, like every other CLI toggle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct OptionsFlags {
    pub mode: OptionsMode,
    /// True when one of the flags appeared.
    pub explicit: bool,
}

impl OptionsFlags {
    pub const APPLY_FLAG: &'static str = "--apply-lunar-defaults";
    pub const RESET_FLAG: &'static str = "--reset-options";
    pub const NO_WRITE_FLAG: &'static str = "--no-options-write";

    /// Consume one flag; false when it is not an options flag.
    pub fn apply_flag(&mut self, flag: &str) -> bool {
        let mode = match flag {
            Self::APPLY_FLAG => OptionsMode::Fill,
            Self::RESET_FLAG => OptionsMode::Reset,
            Self::NO_WRITE_FLAG => OptionsMode::Off,
            _ => return false,
        };
        self.mode = mode;
        self.explicit = true;
        true
    }

    /// Parse a whole argument list, ignoring everything that is not ours.
    pub fn parse(args: impl IntoIterator<Item = String>) -> Self {
        let mut flags = Self::default();
        for arg in args {
            flags.apply_flag(&arg);
        }
        flags
    }

    pub fn usage() -> &'static [(&'static str, &'static str)] {
        &[
            (
                Self::APPLY_FLAG,
                "fill missing options.txt/optionsof.txt keys with the Lunar defaults (default: seed on first run)",
            ),
            (
                Self::RESET_FLAG,
                "rewrite every known options key to its default; the previous file is kept as .ojbs-bak",
            ),
            (Self::NO_WRITE_FLAG, "never write options.txt/optionsof.txt"),
        ]
    }
}

/// What happens to one planned key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OptionsAction {
    Fill,
    Reset,
}

/// One key the plan will touch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OptionsChange {
    pub key: String,
    pub previous: Option<String>,
    pub value: String,
    pub action: OptionsAction,
}

impl OptionsChange {
    /// Compact form for a plan line: `key=value` or `key=old->new`.
    pub fn preview(&self) -> String {
        match (&self.previous, self.action) {
            (Some(previous), OptionsAction::Reset) => {
                format!("{}={}->{}", self.key, previous, self.value)
            }
            _ => format!("{}={}", self.key, self.value),
        }
    }
}

/// Planned work for one options file.
#[derive(Debug, Clone)]
pub struct OptionsFilePlan {
    pub path: PathBuf,
    pub label: &'static str,
    pub existed: bool,
    pub changes: Vec<OptionsChange>,
    /// Known keys already present and left alone.
    pub kept: usize,
    /// Distinct keys the defaults table does not know about (always preserved).
    pub unknown: usize,
}

impl OptionsFilePlan {
    pub fn will_write(&self) -> bool {
        !self.existed || !self.changes.is_empty()
    }

    pub fn backup_path(&self) -> PathBuf {
        let name = self
            .path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        self.path
            .with_file_name(format!("{name}{OPTIONS_BACKUP_SUFFIX}"))
    }

    pub fn summary(&self) -> String {
        let preview = |changes: &[OptionsChange]| {
            let mut text = changes
                .iter()
                .take(6)
                .map(OptionsChange::preview)
                .collect::<Vec<_>>()
                .join(", ");
            if changes.len() > 6 {
                text.push_str(&format!(", +{} more", changes.len() - 6));
            }
            text
        };
        if !self.existed {
            return format!(
                "{:<7} {} default key(s): {}",
                "create",
                self.changes.len(),
                preview(&self.changes)
            );
        }
        if self.changes.is_empty() {
            return format!(
                "{:<7} {} known key(s), {} unknown preserved",
                "keep", self.kept, self.unknown
            );
        }
        let action = if self
            .changes
            .iter()
            .any(|change| change.action == OptionsAction::Reset)
        {
            "reset"
        } else {
            "fill"
        };
        format!(
            "{:<7} {} change(s): {} (backup {})",
            action,
            self.changes.len(),
            preview(&self.changes),
            self.backup_path().display()
        )
    }

    pub fn plan_line(&self) -> String {
        format!("options     {:<13} {}", self.label, self.summary())
    }
}

/// Everything the options step would do for one game directory.
#[derive(Debug, Clone)]
pub struct OptionsPlan {
    pub game_dir: PathBuf,
    pub mode: OptionsMode,
    pub files: Vec<OptionsFilePlan>,
    /// Override keys that belong to neither table (reported, never written).
    pub unknown_overrides: Vec<String>,
}

impl OptionsPlan {
    fn unknown_overrides_line(&self) -> String {
        format!(
            "options     ignored unknown override key(s): {}",
            self.unknown_overrides.join(", ")
        )
    }

    pub fn plan_lines(&self) -> Vec<String> {
        if self.mode == OptionsMode::Off {
            let mut lines = vec!["options     off".to_string()];
            if !self.unknown_overrides.is_empty() {
                lines.push(self.unknown_overrides_line());
            }
            return lines;
        }
        let mut lines: Vec<String> = self
            .files
            .iter()
            .map(OptionsFilePlan::plan_line)
            .collect();
        if !self.unknown_overrides.is_empty() {
            lines.push(self.unknown_overrides_line());
        }
        lines
    }

    pub fn will_write(&self) -> bool {
        self.files.iter().any(OptionsFilePlan::will_write)
    }
}

/// One file that was written.
#[derive(Debug, Clone)]
pub struct OptionsWritten {
    pub path: PathBuf,
    pub filled: usize,
    pub reset: usize,
    pub backup: Option<PathBuf>,
}

/// Result of applying an [`OptionsPlan`].
#[derive(Debug, Clone, Default)]
pub struct OptionsReport {
    pub written: Vec<OptionsWritten>,
    pub skipped: Vec<PathBuf>,
}

impl OptionsReport {
    pub fn changed(&self) -> usize {
        self.written
            .iter()
            .map(|written| written.filled + written.reset)
            .sum()
    }

    pub fn summary(&self) -> String {
        if self.written.is_empty() {
            return "options     no changes".to_string();
        }
        let filled: usize = self.written.iter().map(|written| written.filled).sum();
        let reset: usize = self.written.iter().map(|written| written.reset).sum();
        format!(
            "options     {} file(s) written, {filled} filled, {reset} reset",
            self.written.len()
        )
    }
}

/// Write `bytes` to `path` through a sibling temp file, keeping the previous
/// contents as `<name>.ojbs-bak` when the file already existed.
pub fn write_options_atomic(path: &Path, bytes: &[u8]) -> Result<Option<PathBuf>> {
    use std::io::Write;

    let parent = path.parent().ok_or_else(|| {
        Error::Missing(format!("options path has no parent: {}", path.display()))
    })?;
    std::fs::create_dir_all(parent)?;
    let name = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .ok_or_else(|| Error::Missing(format!("options path has no file name: {}", path.display())))?;
    let temp = parent.join(format!(".{name}.ojbs-tmp"));
    {
        let mut file = std::fs::File::create(&temp)?;
        file.write_all(bytes)?;
        file.sync_all()?;
    }
    let backup = if path.is_file() {
        let backup = parent.join(format!("{name}{OPTIONS_BACKUP_SUFFIX}"));
        std::fs::copy(path, &backup)?;
        Some(backup)
    } else {
        None
    };
    // rename replaces on Unix; Windows refuses an existing target, so the old
    // file (already backed up) is dropped and the rename retried.
    if std::fs::rename(&temp, path).is_err() {
        if path.exists() {
            std::fs::remove_file(path)?;
        }
        if let Err(error) = std::fs::rename(&temp, path) {
            let _ = std::fs::remove_file(&temp);
            return Err(Error::Io(error));
        }
    }
    Ok(backup)
}

/// Apply a plan: fill missing keys, reset known keys where asked, keep unknown
/// keys and line order, preserve BOM/CRLF/charset, back up before replacing.
pub fn apply_options(plan: &OptionsPlan) -> Result<OptionsReport> {
    let mut report = OptionsReport::default();
    if plan.mode == OptionsMode::Off {
        return Ok(report);
    }
    for file in &plan.files {
        if !file.will_write() {
            report.skipped.push(file.path.clone());
            continue;
        }
        let mut document = if file.path.is_file() {
            OptionsDocument::parse(&std::fs::read(&file.path)?)
        } else {
            OptionsDocument::new()
        };
        let mut filled = 0;
        let mut reset = 0;
        for change in &file.changes {
            match change.action {
                OptionsAction::Fill => {
                    if document.insert_missing(&change.key, &change.value) {
                        filled += 1;
                    }
                }
                OptionsAction::Reset => {
                    let changed = document.set(&change.key, &change.value);
                    if changed == 0 {
                        if document.insert_missing(&change.key, &change.value) {
                            filled += 1;
                        }
                    } else {
                        reset += changed;
                    }
                }
            }
        }
        let backup = write_options_atomic(&file.path, &document.to_bytes())?;
        report.written.push(OptionsWritten {
            path: file.path.clone(),
            filled,
            reset,
            backup,
        });
    }
    Ok(report)
}

/// Plan, log the plan lines, then apply. The launcher calls this once the CLI
/// has resolved the mode. Silent when there is nothing to write (except `Off`,
/// which prints the one line saying so).
pub fn ensure_lunar_defaults(
    game_dir: &Path,
    mode: OptionsMode,
    log: &mut dyn FnMut(&str),
) -> Result<OptionsReport> {
    ensure_lunar_defaults_with_overrides::<&str, &str>(game_dir, mode, &[], log)
}

/// [`ensure_lunar_defaults`] with per-key overrides merged over the default
/// tables (see [`plan_options_with_overrides`]). The GUI worker calls this once
/// per launch with `&cfg.optifine.option_overrides()`:
/// `ensure_lunar_defaults_with_overrides(game_dir, mode, &cfg.optifine.option_overrides(), &mut log)?;`
pub fn ensure_lunar_defaults_with_overrides<K: AsRef<str>, V: AsRef<str>>(
    game_dir: &Path,
    mode: OptionsMode,
    overrides: &[(K, V)],
    log: &mut dyn FnMut(&str),
) -> Result<OptionsReport> {
    let plan = plan_options_with_overrides(game_dir, mode, overrides)?;
    if plan.will_write() || mode == OptionsMode::Off || !plan.unknown_overrides.is_empty() {
        for line in plan.plan_lines() {
            log(&line);
        }
    }
    let report = apply_options(&plan)?;
    if plan.will_write() {
        log(&report.summary());
    }
    Ok(report)
}

/// [`ensure_lunar_defaults_with_overrides`] fed from the GUI's persisted
/// OptiFine toggles (`gui::config::OptiFineConfig::option_overrides`).
#[cfg(windows)]
pub fn ensure_lunar_defaults_for_optifine_config(
    game_dir: &Path,
    mode: OptionsMode,
    config: &crate::gui::config::OptiFineConfig,
    log: &mut dyn FnMut(&str),
) -> Result<OptionsReport> {
    let overrides = config.option_overrides();
    ensure_lunar_defaults_with_overrides(game_dir, mode, &overrides, log)
}

/// Mode from `-Dojbs.optionsWrite=...` in the extra JVM args (same property
/// pattern as the Lunar menu switch). The last one wins; `None` when absent, so
/// a caller that does not ask never gets a write.
pub fn options_mode_from_jvm_args(jvm_args: &[String]) -> Option<OptionsMode> {
    let prefix = format!("-D{OPTIONS_WRITE_PROPERTY}=");
    jvm_args
        .iter()
        .rev()
        .find_map(|arg| arg.strip_prefix(&prefix))
        .and_then(OptionsMode::parse)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn placeholder_substitution() {
        let version = VersionJson::parse(
            r#"{"id":"1.8.9","mainClass":"net.minecraft.client.main.Main",
                "minecraftArguments":"--username ${auth_player_name} --version ${version_name} --gameDir ${game_directory} --assetsDir ${assets_root} --assetIndex ${assets_index_name} --uuid ${auth_uuid} --accessToken ${auth_access_token} --userProperties ${user_properties} --userType ${user_type}"}"#,
        )
        .unwrap();
        let account = Account {
            username: "Steve".into(),
            uuid: "0123456789abcdef0123456789abcdef".into(),
            access_token: "tok123".into(),
            user_type: "legacy".into(),
            user_properties: "{}".into(),
        };
        let args = game_arguments(
            &version,
            &account,
            Path::new("C:/game"),
            Path::new("C:/assets"),
            "1.8",
        )
        .unwrap();
        assert_eq!(
            args,
            vec![
                "--username",
                "Steve",
                "--version",
                "1.8.9",
                "--gameDir",
                "C:/game",
                "--assetsDir",
                "C:/assets",
                "--assetIndex",
                "1.8",
                "--uuid",
                "0123456789abcdef0123456789abcdef",
                "--accessToken",
                "tok123",
                "--userProperties",
                "{}",
                "--userType",
                "legacy",
            ]
        );
    }

    #[test]
    fn display_args_cover_size_and_fullscreen() {
        assert_eq!(display_args(None, None, false), Vec::<String>::new());
        assert_eq!(
            display_args(Some(1280), Some(720), false),
            vec!["--width", "1280", "--height", "720"]
        );
        assert_eq!(
            display_args(Some(1920), None, true),
            vec!["--width", "1920", "--fullscreen"]
        );
        assert_eq!(
            display_args(Some(0), Some(0), true),
            vec!["--fullscreen"],
            "zero sizes are dropped"
        );
    }

    #[test]
    fn lunar_menu_jars_match_multiver_names_only() {
        let root = std::env::temp_dir().join(format!("ojbs-lunar-jars-{}", std::process::id()));
        let multiver = root.join("offline").join("multiver");
        std::fs::create_dir_all(&multiver).unwrap();
        for name in [
            "lunar.jar",
            "lunar-lang.jar",
            "genesis-0.1.0-SNAPSHOT-all.jar",
            "common-0.1.0-SNAPSHOT-all-nomappings.jar",
            "legacy-0.1.0-SNAPSHOT-all-nomappings.jar",
            "lunar-platform-mappings-v1_8.jar",
            "optifine-0.1.0-SNAPSHOT-all.jar",
            "tier-tagger.json",
        ] {
            std::fs::write(multiver.join(name), b"stub").unwrap();
        }
        let jars = lunar_menu_jars(&root);
        let names: Vec<String> = jars
            .iter()
            .map(|jar| jar.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        assert_eq!(
            names,
            vec![
                "common-0.1.0-SNAPSHOT-all-nomappings.jar",
                "genesis-0.1.0-SNAPSHOT-all.jar",
                "legacy-0.1.0-SNAPSHOT-all-nomappings.jar",
                "lunar-lang.jar",
                "lunar-platform-mappings-v1_8.jar",
                "lunar.jar",
            ],
            "sorted, existing files, no optifine/json entries"
        );
        assert!(lunar_menu_jars(Path::new("C:/definitely/not/here")).is_empty());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn version_cmp_orders_numeric_segments() {
        use std::cmp::Ordering;
        assert_eq!(version_cmp("8.5.12", "8.5.6"), Ordering::Greater);
        assert_eq!(version_cmp("1.10.5", "1.10.5"), Ordering::Equal);
        assert_eq!(version_cmp("4.0.23.Final", "4.1.0"), Ordering::Less);
        assert_eq!(version_cmp("2.0-beta9", "2.22.1"), Ordering::Less);
    }

    #[test]
    fn lunar_dependency_jars_prefer_proved_versions_and_skip_present_artifacts() {
        let root = std::env::temp_dir().join(format!("ojbs-lunar-deps-{}", std::process::id()));
        let libraries = root.join("libraries");
        for rel in [
            "it/unimi/dsi/fastutil/8.5.6/fastutil-8.5.6.jar",
            "it/unimi/dsi/fastutil/8.5.12/fastutil-8.5.12.jar",
            "org/joml/joml/1.10.4/joml-1.10.4.jar",
            "org/joml/joml/1.10.5/joml-1.10.5.jar",
            "org/joml/joml/1.10.5/joml-1.10.5-sources.jar",
            "org/joml/joml/1.10.6/joml-1.10.6.jar",
        ] {
            let path = libraries.join(rel);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, b"stub").unwrap();
        }
        let roots = vec![libraries.clone()];
        let names = |jars: &[PathBuf]| -> Vec<String> {
            jars.iter()
                .map(|jar| jar.file_name().unwrap().to_string_lossy().into_owned())
                .collect()
        };
        assert_eq!(
            names(&lunar_dependency_jars(&roots, &[])),
            vec!["fastutil-8.5.12.jar", "joml-1.10.5.jar"],
            "newest fastutil, the proved joml over a newer one, sources excluded"
        );
        let present = vec![libraries.join("it/unimi/dsi/fastutil/8.5.6/fastutil-8.5.6.jar")];
        assert_eq!(
            names(&lunar_dependency_jars(&roots, &present)),
            vec!["joml-1.10.5.jar"],
            "fastutil is already on the classpath: never duplicated"
        );
        assert!(lunar_dependency_jars(&[root.join("absent")], &[]).is_empty());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn lunar_menu_setting_reads_forced_property() {
        let on = vec![format!("-D{LUNAR_MENU_PROPERTY}=on")];
        let off = vec![format!("-D{LUNAR_MENU_PROPERTY}=off")];
        assert_eq!(lunar_menu_setting(&on), Some(true));
        assert_eq!(lunar_menu_setting(&off), Some(false));
        assert_eq!(lunar_menu_setting(&[]), None, "automatic by default");
        assert_eq!(
            lunar_menu_setting(&[format!("-D{LUNAR_MENU_PROPERTY}=maybe")]),
            None,
            "unknown value stays automatic"
        );
        assert_eq!(
            lunar_menu_setting(&[
                format!("-D{LUNAR_MENU_PROPERTY}=on"),
                format!("-D{LUNAR_MENU_PROPERTY}=off"),
            ]),
            Some(false),
            "the last flag wins"
        );
    }

    #[test]
    fn unresolved_placeholder_is_an_error() {
        let version = VersionJson::parse(
            r#"{"id":"1.8.9","mainClass":"M","minecraftArguments":"--x ${nope}"}"#,
        )
        .unwrap();
        let err = game_arguments(
            &version,
            &Account::offline("Dev"),
            Path::new("C:/game"),
            Path::new("C:/assets"),
            "1.8",
        )
        .unwrap_err();
        assert!(matches!(err, Error::Missing(_)));
    }

    #[test]
    fn refresh_fallback_covers_failed_and_bogus_queries() {
        assert_eq!(refresh_or_fallback(0), FALLBACK_REFRESH_HZ);
        assert_eq!(refresh_or_fallback(1), FALLBACK_REFRESH_HZ, "driver 'default' value");
        assert_eq!(refresh_or_fallback(60), 60);
        assert_eq!(refresh_or_fallback(144), 144);
        assert_eq!(FALLBACK_REFRESH_HZ, 60);
        // The live query either succeeds or falls back; it never returns 0.
        assert!(display_refresh_hz() >= 1);
    }

    #[test]
    fn auto_fps_cap_is_refresh_minus_headroom() {
        let settings = LowLatencySettings {
            enabled: true,
            ..Default::default()
        };
        assert_eq!(settings.resolved_fps_cap(60), 57);
        assert_eq!(settings.resolved_fps_cap(144), 141);
        assert_eq!(settings.resolved_fps_cap(240), 237);
        assert_eq!(settings.resolved_fps_cap(0), 57, "failed detection uses 60");
        assert_eq!(settings.resolved_fps_cap(2), 1, "never negative, never zero");
    }

    #[test]
    fn explicit_fps_cap_wins_but_stays_under_the_panel() {
        let mut settings = LowLatencySettings {
            enabled: true,
            fps_cap: 120,
            ..Default::default()
        };
        assert_eq!(settings.resolved_fps_cap(144), 120);
        assert_eq!(settings.resolved_fps_cap(60), 60, "capped at the refresh rate");
        settings.fps_cap = FPS_CAP_MAX + 500;
        assert_eq!(settings.resolved_fps_cap(1000), FPS_CAP_MAX);
    }

    #[test]
    fn jvm_args_are_empty_when_the_mode_is_off() {
        let settings = LowLatencySettings::default();
        assert!(!settings.enabled);
        assert_eq!(settings.jvm_args(144, 8), Vec::<String>::new());
        assert_eq!(settings.summary(144), "low-latency off");
    }

    #[test]
    fn jvm_args_carry_every_property_and_the_g1_preset() {
        let settings = LowLatencySettings {
            enabled: true,
            ..Default::default()
        };
        let args = settings.jvm_args(144, 16);
        assert!(args.contains(&"-XX:+UseG1GC".to_string()));
        assert!(args.contains(&"-XX:MaxGCPauseMillis=20".to_string()));
        assert!(args.contains(&"-XX:G1NewSizePercent=20".to_string()));
        assert!(args.contains(&"-XX:G1ReservePercent=20".to_string()));
        assert!(
            args.contains(&"-XX:ParallelGCThreads=4".to_string()),
            "min(4, cores)"
        );
        assert!(args.contains(&"-Dojbs.lowLatency=on".to_string()));
        assert!(args.contains(&"-Dojbs.fpsCap=141".to_string()));
        assert!(args.contains(&"-Dojbs.vsync=off".to_string()));
        assert!(args.contains(&"-Dojbs.prerenderedFrames=1".to_string()));
        assert!(args.contains(&"-Dojbs.exclusiveFullscreen=off".to_string()));
        assert!(args.contains(&"-Dojbs.timerResolution=on".to_string()));
        assert!(args.contains(&"-Dojbs.rawInput=on".to_string()));
        assert!(args.contains(&"-Dojbs.gcPreset=on".to_string()));
        // No key appears twice inside one generated set.
        let mut keys: Vec<String> = args.iter().filter_map(|a| jvm_flag_key(a)).collect();
        let before = keys.len();
        keys.sort_unstable();
        keys.dedup();
        assert_eq!(keys.len(), before);
        // Fewer cores lowers the GC thread count, never to zero.
        assert!(settings
            .jvm_args(144, 2)
            .contains(&"-XX:ParallelGCThreads=2".to_string()));
        assert!(settings
            .jvm_args(144, 0)
            .contains(&"-XX:ParallelGCThreads=1".to_string()));
    }

    #[test]
    fn toggles_drop_their_flags() {
        let settings = LowLatencySettings {
            enabled: true,
            vsync: true,
            exclusive_fullscreen: true,
            timer_resolution: false,
            gc_preset: false,
            raw_input: false,
            pre_rendered_frames: 0,
            ..Default::default()
        };
        let args = settings.jvm_args(60, 4);
        assert!(!args.iter().any(|a| a.starts_with("-XX:")));
        assert!(args.contains(&"-Dojbs.vsync=on".to_string()));
        assert!(args.contains(&"-Dojbs.exclusiveFullscreen=on".to_string()));
        assert!(args.contains(&"-Dojbs.timerResolution=off".to_string()));
        assert!(args.contains(&"-Dojbs.gcPreset=off".to_string()));
        assert!(args.contains(&"-Dojbs.rawInput=off".to_string()));
        assert!(
            args.contains(&"-Dojbs.prerenderedFrames=1".to_string()),
            "zero pre-render clamps to the guidance default"
        );
    }

    #[test]
    fn merge_never_duplicates_a_flag_key() {
        let mut existing = vec![
            "-XX:+UseG1GC".to_string(),
            "-XX:MaxGCPauseMillis=50".to_string(),
            "-Dojbs.fpsCap=200".to_string(),
            "-Xmx4G".to_string(),
        ];
        let additions = vec![
            "-XX:+UseG1GC".to_string(),
            "-XX:MaxGCPauseMillis=20".to_string(),
            "-Dojbs.fpsCap=141".to_string(),
            "-Dojbs.vsync=off".to_string(),
            "-Xmx4G".to_string(),
        ];
        let added = merge_jvm_args(&mut existing, additions);
        assert_eq!(added, 1, "only vsync is new");
        assert_eq!(existing[0], "-XX:+UseG1GC", "user flags keep their slot");
        assert_eq!(existing[1], "-XX:MaxGCPauseMillis=50", "user value wins");
        assert_eq!(existing[2], "-Dojbs.fpsCap=200");
        assert!(existing.contains(&"-Dojbs.vsync=off".to_string()));
        assert_eq!(existing.iter().filter(|a| *a == "-Xmx4G").count(), 1);
    }

    #[test]
    fn jvm_flag_keys_ignore_sign_and_value() {
        assert_eq!(jvm_flag_key("-XX:+UseG1GC").as_deref(), Some("-XX:UseG1GC"));
        assert_eq!(jvm_flag_key("-XX:-UseG1GC").as_deref(), Some("-XX:UseG1GC"));
        assert_eq!(
            jvm_flag_key("-XX:MaxGCPauseMillis=20").as_deref(),
            Some("-XX:MaxGCPauseMillis")
        );
        assert_eq!(jvm_flag_key("-Dojbs.fpsCap=141").as_deref(), Some("-Dojbs.fpsCap"));
        assert_eq!(jvm_flag_key("-Dflag").as_deref(), Some("-Dflag"));
        assert_eq!(jvm_flag_key("-Xmx4G"), None);
        assert_eq!(jvm_flag_key("-cp"), None);
        assert_eq!(jvm_flag_key("-D=1"), None);
        assert_eq!(jvm_flag_key("-XX:+"), None);
    }

    #[test]
    fn summary_names_the_resolved_values() {
        let settings = LowLatencySettings {
            enabled: true,
            ..Default::default()
        };
        let summary = settings.summary(144);
        assert!(summary.contains("144 Hz"), "{summary}");
        assert!(summary.contains("cap 141"), "{summary}");
        assert!(summary.contains("vsync off"), "{summary}");
    }

    // -- JVM flag hardening (research/100) -----------------------------------

    fn java8_tuning_all_on() -> JvmTuning {
        JvmTuning {
            max_gc_pause_millis: Some(37),
            parallel_ref_proc: true,
            disable_explicit_gc: true,
            always_pre_touch: true,
            conc_gc_threads: true,
            thread_priority_policy: true,
            disable_attach: Some(true),
            gc_log: true,
            ..Default::default()
        }
    }

    #[test]
    fn java_lanes_split_at_8_9_and_17() {
        assert_eq!(JavaLane::from_major(Some(8)), JavaLane::JAVA8);
        assert_eq!(JavaLane::from_major(Some(17)), JavaLane::JAVA17);
        assert!(JavaLane::from_major(Some(8)).is_java8());
        assert!(JavaLane::from_major(None).is_java8(), "unknown keeps the pin");
        assert!(JavaLane::from_major(Some(9)).uses_unified_gc_log());
        assert!(!JavaLane::from_major(Some(8)).uses_unified_gc_log());
        assert!(JavaLane::from_major(Some(17)).is_java17_plus());
        assert!(!JavaLane::from_major(Some(16)).is_java17_plus());
        assert_eq!(JavaLane::from_major(Some(21)).major(), 21);
        assert_eq!(JavaLane::from_major(Some(21)).label(), "Java 17+");
        assert_eq!(JavaLane::from_major(Some(8)).label(), "Java 8 (jre-legacy 8u51)");
    }

    #[test]
    fn every_emitted_java8_flag_is_verified_on_8u51() {
        let tuning = java8_tuning_all_on();
        let mut args = gc_preset_args(&tuning, JavaLane::JAVA8, 8);
        args.extend(gc_extra_args(&tuning, 8, Some("4G")));
        args.extend(gc_log_args(JavaLane::JAVA8, Path::new("logs/gc.log")));
        assert!(args.iter().filter(|arg| arg.starts_with("-XX:")).count() >= 10);
        for arg in &args {
            let Some(name) = xx_flag_name(arg) else {
                continue;
            };
            let verified = verified_flag_8u51(name)
                .unwrap_or_else(|| panic!("{name} missing from JRE_LEGACY_8U51_FLAGS"));
            assert!(
                verified.observed.is_some(),
                "{name} does not exist on 8u51: {verified:?}"
            );
        }
        assert!(verified_flag_8u51("UseZGC").unwrap().observed.is_none());
        assert!(verified_flag_8u51("ZGenerational").unwrap().observed.is_none());
        assert!(verified_flag_8u51("NoSuchFlag").is_none());
        assert!(JRE_LEGACY_VERSION.contains("8u51") || JRE_LEGACY_VERSION.contains("1.8.0_51"));
    }

    #[test]
    fn pause_target_is_ab_configurable_and_clamped() {
        assert_eq!(GC_PAUSE_AB_MS, &[20, 37, 50]);
        assert_eq!(JvmTuning::default().pause_millis(), GC_PAUSE_DEFAULT_MS);
        for ms in GC_PAUSE_AB_MS {
            let tuning = JvmTuning {
                max_gc_pause_millis: Some(*ms),
                ..Default::default()
            };
            assert_eq!(tuning.pause_millis(), *ms);
            assert!(gc_preset_args(&tuning, JavaLane::JAVA8, 4)
                .contains(&format!("-XX:MaxGCPauseMillis={ms}")));
        }
        assert_eq!(gc_pause_millis(0), GC_PAUSE_MIN_MS);
        assert_eq!(gc_pause_millis(9999), GC_PAUSE_MAX_MS);
        assert_eq!(parse_gc_pause("37"), Some(37));
        assert_eq!(parse_gc_pause("nope"), None);
    }

    #[test]
    fn extras_are_off_by_default_and_toggle_individually() {
        assert!(gc_extra_args(&JvmTuning::default(), 8, Some("4G")).is_empty());
        let cases: [(JvmTuning, &str); 4] = [
            (
                JvmTuning {
                    parallel_ref_proc: true,
                    ..Default::default()
                },
                "-XX:+ParallelRefProcEnabled",
            ),
            (
                JvmTuning {
                    disable_explicit_gc: true,
                    ..Default::default()
                },
                "-XX:+DisableExplicitGC",
            ),
            (
                JvmTuning {
                    thread_priority_policy: true,
                    ..Default::default()
                },
                "-XX:ThreadPriorityPolicy=1",
            ),
            (
                JvmTuning {
                    disable_attach: Some(true),
                    ..Default::default()
                },
                "-XX:+DisableAttachMechanism",
            ),
        ];
        for (tuning, expected) in cases {
            assert_eq!(
                gc_extra_args(&tuning, 8, None),
                vec![expected.to_string()],
                "{expected}"
            );
        }
    }

    #[test]
    fn pre_touch_pairs_xms_with_xmx() {
        let tuning = JvmTuning {
            always_pre_touch: true,
            ..Default::default()
        };
        assert_eq!(
            gc_extra_args(&tuning, 8, Some("4G")),
            vec!["-Xms4G".to_string(), "-XX:+AlwaysPreTouch".to_string()]
        );
        assert!(
            gc_extra_args(&tuning, 8, None).is_empty(),
            "no -Xmx means no half pair"
        );
        // A user -Xms wins: both paired additions are dropped on merge.
        let mut args = vec!["-Xms2G".to_string()];
        let added = merge_tuning_args(&mut args, &tuning, JavaLane::JAVA8, 8, Some("4G"), None);
        assert_eq!(added, 0);
        assert_eq!(args, vec!["-Xms2G"]);
    }

    #[test]
    fn conc_threads_are_capped() {
        let tuning = JvmTuning {
            conc_gc_threads: true,
            ..Default::default()
        };
        assert_eq!(tuning.conc_gc_threads_for(0), Some(1));
        assert_eq!(tuning.conc_gc_threads_for(4), Some(1));
        assert_eq!(tuning.conc_gc_threads_for(8), Some(2));
        assert_eq!(tuning.conc_gc_threads_for(64), Some(CONC_GC_THREADS_MAX));
        assert!(gc_extra_args(&tuning, 8, None).contains(&"-XX:ConcGCThreads=2".to_string()));
        assert!(gc_extra_args(&JvmTuning::default(), 8, None).is_empty());
    }

    #[test]
    fn secure_disables_attach_unless_overridden() {
        let secure = JvmTuning {
            secure: true,
            ..Default::default()
        };
        assert!(secure.attach_disabled());
        assert!(gc_extra_args(&secure, 4, None).contains(&"-XX:+DisableAttachMechanism".to_string()));
        let overridden = JvmTuning {
            secure: true,
            disable_attach: Some(false),
            ..Default::default()
        };
        assert!(!overridden.attach_disabled());
        assert!(gc_extra_args(&overridden, 4, None).is_empty());
        let explicit = JvmTuning {
            disable_attach: Some(true),
            ..Default::default()
        };
        assert!(explicit.attach_disabled());
    }

    #[test]
    fn gc_log_uses_the_runtime_syntax_and_the_logs_dir() {
        let path = gc_log_path(Path::new("game/logs"));
        assert_eq!(path, PathBuf::from("game/logs").join("gc.log"));
        let java8 = gc_log_args(JavaLane::JAVA8, &path);
        assert!(java8[0].starts_with("-Xloggc:"));
        assert!(java8.contains(&"-XX:+PrintGCDateStamps".to_string()));
        assert!(java8.contains(&"-XX:+UseGCLogFileRotation".to_string()));
        assert!(!java8.iter().any(|arg| arg.starts_with("-Xlog:")));
        for lane in [JavaLane::from_major(Some(11)), JavaLane::JAVA17] {
            let unified = gc_log_args(lane, &path);
            assert_eq!(unified.len(), 1);
            assert!(unified[0].starts_with("-Xlog:gc*:file="));
            assert!(unified[0].ends_with(":time,uptime:filecount=5,filesize=1M"));
            assert!(!unified[0].contains("-Xloggc"));
        }
        // Off by default; the log only appears with the toggle and a logs dir.
        let settings = LowLatencySettings {
            enabled: true,
            ..Default::default()
        };
        let ctx = JvmPlanContext {
            java_major: Some(8),
            xmx: Some("4G"),
            logs_dir: Some(Path::new("game/logs")),
            refresh_hz: 60,
            cores: 8,
        };
        assert!(!settings
            .jvm_args_with(&JvmTuning::default(), &ctx)
            .iter()
            .any(|arg| arg.starts_with("-Xloggc:")));
        let tuning = JvmTuning {
            gc_log: true,
            ..Default::default()
        };
        assert!(settings
            .jvm_args_with(&tuning, &ctx)
            .iter()
            .any(|arg| arg.starts_with("-Xloggc:")));
        // No logs directory: the log flag is skipped, the rest still applies.
        let no_dir = JvmPlanContext {
            logs_dir: None,
            ..ctx
        };
        assert!(!settings
            .jvm_args_with(&tuning, &no_dir)
            .iter()
            .any(|arg| arg.starts_with("-Xloggc:")));
    }

    #[test]
    fn collector_flags_follow_the_runtime() {
        let zgc = JvmTuning {
            collector: GcCollector::Zgc,
            ..Default::default()
        };
        let java8 = gc_preset_args(&zgc, JavaLane::JAVA8, 4);
        assert!(java8.contains(&"-XX:+UseG1GC".to_string()));
        assert!(!java8.iter().any(|arg| arg.contains("UseZGC")));
        let java17 = gc_preset_args(&zgc, JavaLane::from_major(Some(17)), 4);
        assert!(java17.contains(&"-XX:+UseZGC".to_string()));
        assert!(!java17.iter().any(|arg| arg.contains("ZGenerational")));
        let java21 = gc_preset_args(&zgc, JavaLane::from_major(Some(21)), 4);
        assert!(java21.contains(&"-XX:+ZGenerational".to_string()));
        let java25 = gc_preset_args(&zgc, JavaLane::from_major(Some(25)), 4);
        assert!(!java25.iter().any(|arg| arg.contains("ZGenerational")));
        // No Java-8-only flags on the 17+ lane.
        let g1 = gc_preset_args(&JvmTuning::default(), JavaLane::JAVA17, 4);
        assert!(!g1
            .iter()
            .any(|arg| arg.contains("AggressiveOpts") || arg.contains("UseFastAccessorMethods")));
    }

    #[test]
    fn heap_guidance_matches_lunar_and_never_blocks() {
        assert_eq!(lunar_heap_guidance_mb(8192), 3072);
        assert_eq!(lunar_heap_guidance_mb(16384), 4096);
        assert_eq!(lunar_heap_guidance_mb(32768), 6144);
        assert_eq!(lunar_heap_guidance_mb(65536), 6144, "rarely more than 6 GB");
        assert_eq!(lunar_heap_guidance_mb(4096), 2048, "never more than half");
        assert_eq!(lunar_heap_guidance_mb(2048), 1024);
        let line = heap_guidance_line(16384, 3072);
        assert!(line.contains("3 GB for 8 GB RAM"), "{line}");
        assert!(line.contains("4 GB for 16 GB"), "{line}");
        assert!(line.contains("6 GB for 32 GB+"), "{line}");
        assert!(line.contains("never more than half"), "{line}");
        assert!(line.contains("within guidance"), "{line}");
        let over = heap_guidance_line(8192, 6144);
        assert!(over.contains("over half of RAM"), "{over}");
        assert!(over.contains("not blocked"), "{over}");
        let extras = latency_plan_extras(&JvmTuning::default(), Some(8), 8, Some("4G"), Some(16384));
        assert_eq!(extras.len(), 2);
        assert!(extras[1].contains("configured 4 GB"), "{extras:?}");
        assert_eq!(
            latency_plan_extras(&JvmTuning::default(), Some(8), 8, None, Some(16384)).len(),
            1,
            "heap not user-set: tuning line only"
        );
    }

    #[test]
    fn xmx_parses_to_mebibytes() {
        assert_eq!(heap_mb_from_xmx("4G"), Some(4096));
        assert_eq!(heap_mb_from_xmx("3072M"), Some(3072));
        assert_eq!(heap_mb_from_xmx("2g"), Some(2048));
        assert_eq!(heap_mb_from_xmx("1T"), Some(1024 * 1024));
        assert_eq!(heap_mb_from_xmx("4096"), None, "unit required");
        assert_eq!(heap_mb_from_xmx(""), None);
        assert_eq!(heap_mb_from_xmx("G"), None);
    }

    #[test]
    fn tuning_properties_are_opt_in_and_last_wins() {
        assert!(JvmTuning::from_properties(&[]).is_default());
        let args = vec![
            format!("-D{GC_PAUSE_PROPERTY}=37"),
            format!("-D{GC_PAUSE_PROPERTY}=50"),
            format!("-D{GC_PRE_TOUCH_PROPERTY}=on"),
            format!("-D{GC_ATTACH_PROPERTY}=off"),
            "-Dunrelated=1".to_string(),
        ];
        let tuning = JvmTuning::from_properties(&args);
        assert_eq!(tuning.max_gc_pause_millis, Some(50), "last property wins");
        assert!(tuning.always_pre_touch);
        assert!(tuning.attach_disabled());
        assert!(!tuning.is_default());
        let flags = tuning.flag_args(JavaLane::JAVA8, 8, Some("4G"), Some(Path::new("logs")));
        assert!(flags.contains(&"-XX:MaxGCPauseMillis=50".to_string()));
        assert!(flags.contains(&"-XX:+AlwaysPreTouch".to_string()));
        assert!(flags.contains(&"-Xms4G".to_string()));
        assert!(flags.contains(&"-XX:+DisableAttachMechanism".to_string()));
    }

    #[test]
    fn tuning_flag_parser_covers_every_toggle() {
        let mut flags = JvmTuningFlags::default();
        assert!(!flags.apply("--not-ours", None).unwrap());
        assert!(!flags.explicit);
        assert!(flags.apply("--gc-pause", Some("37")).unwrap());
        assert!(flags.apply("--gc-parallel-ref-proc", None).unwrap());
        assert!(flags.apply("--gc-disable-explicit", None).unwrap());
        assert!(flags.apply("--gc-pretouch", None).unwrap());
        assert!(flags.apply("--gc-conc-threads", None).unwrap());
        assert!(flags.apply("--gc-thread-priority", None).unwrap());
        assert!(flags.apply("--secure", None).unwrap());
        assert!(flags.apply("--gc-log", None).unwrap());
        assert!(flags.apply("--gc-zgc", None).unwrap());
        let tuning = &flags.tuning;
        assert_eq!(tuning.max_gc_pause_millis, Some(37));
        assert!(tuning.parallel_ref_proc && tuning.disable_explicit_gc && tuning.always_pre_touch);
        assert!(tuning.conc_gc_threads && tuning.thread_priority_policy && tuning.attach_disabled());
        assert!(tuning.gc_log);
        assert_eq!(tuning.collector, GcCollector::Zgc);
        // Explicit toggles and the last flag win.
        assert!(flags.apply("--no-gc-log", None).unwrap());
        assert!(flags.apply("--enable-attach", None).unwrap());
        assert!(flags.apply("--no-secure", None).unwrap());
        assert!(!flags.tuning.gc_log);
        assert!(!flags.tuning.attach_disabled());
        assert!(flags.apply("--gc-pause=50", None).unwrap());
        assert_eq!(flags.tuning.max_gc_pause_millis, Some(50));
        assert!(flags.apply("--gc-pause", Some("nope")).is_err());
        assert!(flags.apply("--gc-pause", None).is_err());
        assert_eq!(JvmTuningFlags::usage().len(), 9);
    }

    #[test]
    fn pause_property_overrides_the_preset_default_only() {
        let mut args = vec!["-XX:MaxGCPauseMillis=20".to_string()];
        assert!(apply_pause_override(&mut args, Some(37)));
        assert_eq!(args, vec!["-XX:MaxGCPauseMillis=37"]);
        let mut user = vec!["-XX:MaxGCPauseMillis=50".to_string()];
        assert!(!apply_pause_override(&mut user, Some(37)));
        assert_eq!(user, vec!["-XX:MaxGCPauseMillis=50"], "user value wins");
        let mut empty: Vec<String> = Vec::new();
        assert!(apply_pause_override(&mut empty, Some(50)));
        assert_eq!(empty, vec!["-XX:MaxGCPauseMillis=50"]);
        assert!(!apply_pause_override(&mut empty, None));
        assert!(!apply_pause_override(&mut args, Some(37)), "already there");
    }

    #[test]
    fn merge_keeps_user_tuning_flags() {
        let tuning = JvmTuning {
            max_gc_pause_millis: Some(20),
            disable_explicit_gc: true,
            ..Default::default()
        };
        let mut args = vec![
            "-XX:MaxGCPauseMillis=50".to_string(),
            "-XX:+DisableExplicitGC".to_string(),
        ];
        let added = merge_tuning_args(&mut args, &tuning, JavaLane::JAVA8, 8, None, None);
        assert_eq!(added, 0);
        assert_eq!(
            args,
            vec![
                "-XX:MaxGCPauseMillis=50".to_string(),
                "-XX:+DisableExplicitGC".to_string(),
            ]
        );
    }

    // -- options.txt / optionsof.txt -----------------------------------------

    fn temp_options_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("ojbs-options-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn options_document_roundtrips_bom_and_crlf() {
        let bytes = b"\xEF\xBB\xBFrenderDistance:8\r\nkey_key.attack:-100\r\n";
        let document = OptionsDocument::parse(bytes);
        assert!(document.bom());
        assert_eq!(document.line_ending(), LineEnding::Crlf);
        assert_eq!(document.get("renderDistance"), Some("8"));
        assert_eq!(document.to_bytes(), bytes.to_vec(), "bytes round-trip exactly");
    }

    #[test]
    fn options_document_preserves_unknown_keys_and_order() {
        let mut document = OptionsDocument::parse(b"first:1\ncustomThing:keep\nlast:2\n");
        assert!(document.insert_missing("appended", "3"));
        assert!(!document.insert_missing("customThing", "other"));
        assert_eq!(
            document.keys().collect::<Vec<_>>(),
            vec!["first", "customThing", "last", "appended"],
            "existing order kept, new keys appended"
        );
        assert_eq!(document.get("customThing"), Some("keep"));
    }

    #[test]
    fn fill_adds_only_missing_keys() {
        let dir = temp_options_dir("fill");
        let path = dir.join(OPTIFINE_OPTIONS_FILE);
        std::fs::write(&path, "ofFastRender:false\n").unwrap();
        let plan = plan_options(&dir, OptionsMode::Fill).unwrap();
        let file = plan
            .files
            .iter()
            .find(|file| file.label == OPTIFINE_OPTIONS_FILE)
            .unwrap();
        let keys: Vec<&str> = file.changes.iter().map(|change| change.key.as_str()).collect();
        assert_eq!(keys, vec!["ofRenderRegions", "ofAaLevel", "key_of.key.zoom"]);
        apply_options(&plan).unwrap();
        let document = OptionsDocument::parse(&std::fs::read(&path).unwrap());
        assert_eq!(document.get("ofFastRender"), Some("false"), "user value kept");
        assert_eq!(document.get("ofRenderRegions"), Some("true"));
        assert_eq!(document.get("ofAaLevel"), Some("0"));
        assert_eq!(document.get("key_of.key.zoom"), Some("56"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn fill_never_overwrites_user_values() {
        let dir = temp_options_dir("no-overwrite");
        let path = dir.join(GAME_OPTIONS_FILE);
        std::fs::write(&path, "renderDistance:16\nfov:0.5\n").unwrap();
        let plan = plan_options(&dir, OptionsMode::Fill).unwrap();
        apply_options(&plan).unwrap();
        let document = OptionsDocument::parse(&std::fs::read(&path).unwrap());
        assert_eq!(document.get("renderDistance"), Some("16"));
        assert_eq!(document.get("fov"), Some("0.5"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn reset_rewrites_known_keys_and_keeps_unknown() {
        let dir = temp_options_dir("reset");
        let path = dir.join(GAME_OPTIONS_FILE);
        std::fs::write(&path, "renderDistance:16\nmyCustomKey:hello\nofFastRender:false\n").unwrap();
        let original = std::fs::read(&path).unwrap();
        let plan = plan_options(&dir, OptionsMode::Reset).unwrap();
        let report = apply_options(&plan).unwrap();
        let document = OptionsDocument::parse(&std::fs::read(&path).unwrap());
        assert_eq!(document.get("renderDistance"), Some("8"), "known key reset");
        assert_eq!(document.get("myCustomKey"), Some("hello"), "unknown key kept");
        assert_eq!(
            document.get("ofFastRender"),
            Some("false"),
            "optionsof key is unknown in options.txt and stays"
        );
        let backup = dir.join(format!("{GAME_OPTIONS_FILE}{OPTIONS_BACKUP_SUFFIX}"));
        assert_eq!(std::fs::read(&backup).unwrap(), original);
        assert!(report.written.iter().any(|written| {
            written.path == path && written.backup.as_deref() == Some(backup.as_path())
        }));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn seed_leaves_existing_files_alone() {
        let dir = temp_options_dir("seed");
        std::fs::write(dir.join(GAME_OPTIONS_FILE), "renderDistance:16\n").unwrap();
        std::fs::write(dir.join(OPTIFINE_OPTIONS_FILE), "ofFastRender:false\n").unwrap();
        let plan = plan_options(&dir, OptionsMode::Seed).unwrap();
        assert!(plan.files.iter().all(|file| file.changes.is_empty()));
        assert!(!plan.will_write());
        let report = apply_options(&plan).unwrap();
        assert!(report.written.is_empty());
        assert_eq!(
            std::fs::read_to_string(dir.join(GAME_OPTIONS_FILE)).unwrap(),
            "renderDistance:16\n"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn off_writes_nothing() {
        let dir = temp_options_dir("off");
        let plan = plan_options(&dir, OptionsMode::Off).unwrap();
        assert!(plan.files.is_empty());
        assert_eq!(plan.plan_lines(), vec!["options     off".to_string()]);
        let report = apply_options(&plan).unwrap();
        assert!(report.written.is_empty());
        assert!(std::fs::read_dir(&dir).unwrap().next().is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn atomic_write_keeps_a_backup_and_leaves_no_temp_file() {
        let dir = temp_options_dir("atomic");
        let path = dir.join(GAME_OPTIONS_FILE);
        std::fs::write(&path, "renderDistance:16\n").unwrap();
        let original = std::fs::read(&path).unwrap();
        let backup = write_options_atomic(&path, b"renderDistance:8\n")
            .unwrap()
            .unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"renderDistance:8\n");
        assert_eq!(std::fs::read(&backup).unwrap(), original);
        let leftovers: Vec<String> = std::fs::read_dir(&dir)
            .unwrap()
            .flatten()
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .filter(|name| name.contains("ojbs-tmp"))
            .collect();
        assert!(leftovers.is_empty(), "{leftovers:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn plan_lines_show_what_would_change() {
        let dir = temp_options_dir("plan");
        std::fs::write(dir.join(OPTIFINE_OPTIONS_FILE), "ofFastRender:false\n").unwrap();
        let fill = plan_options(&dir, OptionsMode::Fill).unwrap();
        let lines = fill.plan_lines().join("\n");
        assert!(lines.contains(GAME_OPTIONS_FILE), "{lines}");
        assert!(lines.contains("create"), "{lines}");
        assert!(lines.contains(OPTIFINE_OPTIONS_FILE), "{lines}");
        assert!(lines.contains("fill"), "{lines}");
        assert!(lines.contains("ofRenderRegions=true"), "{lines}");

        let reset = plan_options(&dir, OptionsMode::Reset).unwrap();
        let lines = reset.plan_lines().join("\n");
        assert!(lines.contains("reset"), "{lines}");
        assert!(lines.contains("ofFastRender=false->true"), "{lines}");
        assert!(lines.contains("backup"), "{lines}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn first_run_seeds_both_files() {
        let dir = temp_options_dir("first-run");
        let plan = plan_options(&dir, OptionsMode::Seed).unwrap();
        assert!(plan.will_write());
        let report = apply_options(&plan).unwrap();
        assert_eq!(report.written.len(), 2);
        assert!(
            report.written.iter().all(|written| written.backup.is_none()),
            "new files have nothing to back up"
        );
        let options = OptionsDocument::parse(&std::fs::read(dir.join(GAME_OPTIONS_FILE)).unwrap());
        assert_eq!(options.get("renderDistance"), Some("8"));
        assert_eq!(options.get("soundCategory_master"), Some("1.0"));
        let of = OptionsDocument::parse(&std::fs::read(dir.join(OPTIFINE_OPTIONS_FILE)).unwrap());
        assert_eq!(of.get("ofRenderRegions"), Some("true"));
        assert_eq!(of.get("ofAaLevel"), Some("0"));
        assert_eq!(of.get("key_of.key.zoom"), Some("56"));
        let second = plan_options(&dir, OptionsMode::Seed).unwrap();
        assert!(!second.will_write(), "the second run is a no-op");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn non_utf8_values_survive_a_rewrite() {
        let dir = temp_options_dir("latin1");
        let path = dir.join(GAME_OPTIONS_FILE);
        let original = b"resourcePacks:[\"Caf\xE9\"]\r\n".to_vec();
        std::fs::write(&path, &original).unwrap();
        let plan = plan_options(&dir, OptionsMode::Fill).unwrap();
        apply_options(&plan).unwrap();
        let written = std::fs::read(&path).unwrap();
        assert!(
            written.starts_with(&original),
            "the legacy-charset value stayed byte-exact"
        );
        for (index, byte) in written.iter().enumerate() {
            if *byte == b'\n' {
                assert!(index > 0 && written[index - 1] == b'\r', "CRLF preserved");
            }
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn options_flags_parse_with_last_one_wins() {
        let flags = OptionsFlags::parse(vec![
            "--reset-options".to_string(),
            "--no-options-write".to_string(),
        ]);
        assert_eq!(flags.mode, OptionsMode::Off);
        assert!(flags.explicit);
        let flags = OptionsFlags::parse(vec![
            "--no-options-write".to_string(),
            "--apply-lunar-defaults".to_string(),
        ]);
        assert_eq!(flags.mode, OptionsMode::Fill);
        let flags = OptionsFlags::parse(Vec::<String>::new());
        assert_eq!(flags.mode, OptionsMode::Seed);
        assert!(!flags.explicit);
        assert_eq!(OptionsFlags::usage().len(), 3);
    }

    #[test]
    fn options_write_property_is_opt_in_and_last_wins() {
        assert_eq!(options_mode_from_jvm_args(&[]), None, "absent property = no write");
        let args = vec![
            "-Dojbs.optionsWrite=reset".to_string(),
            "-Dojbs.optionsWrite=off".to_string(),
        ];
        assert_eq!(options_mode_from_jvm_args(&args), Some(OptionsMode::Off));
        assert_eq!(
            options_mode_from_jvm_args(&["-Dojbs.optionsWrite=nonsense".to_string()]),
            None
        );
        assert_eq!(OptionsMode::parse("first-run"), Some(OptionsMode::Seed));
        assert_eq!(OptionsMode::parse("APPLY"), Some(OptionsMode::Fill));
    }

    #[test]
    fn default_tables_have_no_duplicate_keys() {
        for defaults in [VANILLA_OPTIONS_DEFAULTS, OPTIFINE_OPTIONS_DEFAULTS] {
            let mut keys: Vec<&str> = defaults.iter().map(|default| default.key).collect();
            keys.sort_unstable();
            keys.dedup();
            assert_eq!(keys.len(), defaults.len());
        }
        assert_eq!(VANILLA_OPTIONS_DEFAULTS.len(), 108);
        assert_eq!(OPTIFINE_OPTIONS_DEFAULTS.len(), 4);
    }

    // -- per-key overrides ----------------------------------------------------

    #[test]
    fn empty_overrides_are_identical_to_plan_options() {
        let dir = temp_options_dir("overrides-empty");
        std::fs::write(dir.join(OPTIFINE_OPTIONS_FILE), "ofFastRender:false\n").unwrap();
        for mode in [OptionsMode::Seed, OptionsMode::Fill, OptionsMode::Reset, OptionsMode::Off] {
            let plain = plan_options(&dir, mode).unwrap();
            let with_empty: OptionsPlan =
                plan_options_with_overrides(&dir, mode, &[] as &[(&str, &str)]).unwrap();
            assert_eq!(with_empty.mode, plain.mode);
            assert_eq!(with_empty.plan_lines(), plain.plan_lines());
            assert_eq!(with_empty.will_write(), plain.will_write());
            assert!(with_empty.unknown_overrides.is_empty());
            assert_eq!(with_empty.files.len(), plain.files.len());
            for (a, b) in with_empty.files.iter().zip(plain.files.iter()) {
                assert_eq!(a.path, b.path);
                assert_eq!(a.label, b.label);
                assert_eq!(a.existed, b.existed);
                assert_eq!(a.changes, b.changes);
                assert_eq!(a.kept, b.kept);
                assert_eq!(a.unknown, b.unknown);
            }
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn each_override_is_applied_to_its_file() {
        let dir = temp_options_dir("overrides-apply");
        let overrides = [
            ("ofFastRender", "false"),
            ("ofAaLevel", "8"),
            ("ofSmoothFps", "true"),
            ("mipmapLevels", "2"),
            ("useVbo", "false"),
            ("renderDistance", "12"),
        ];
        let plan = plan_options_with_overrides(&dir, OptionsMode::Fill, &overrides).unwrap();
        assert!(plan.unknown_overrides.is_empty(), "{:?}", plan.unknown_overrides);
        apply_options(&plan).unwrap();

        let of = OptionsDocument::parse(&std::fs::read(dir.join(OPTIFINE_OPTIONS_FILE)).unwrap());
        assert_eq!(of.get("ofFastRender"), Some("false"));
        assert_eq!(of.get("ofAaLevel"), Some("8"));
        assert_eq!(of.get("ofSmoothFps"), Some("true"));
        assert_eq!(of.get("ofRenderRegions"), Some("true"), "untouched default kept");
        assert_eq!(of.get("key_of.key.zoom"), Some("56"), "untouched default kept");

        let vanilla = OptionsDocument::parse(&std::fs::read(dir.join(GAME_OPTIONS_FILE)).unwrap());
        assert_eq!(vanilla.get("mipmapLevels"), Some("2"));
        assert_eq!(vanilla.get("useVbo"), Some("false"));
        assert_eq!(vanilla.get("renderDistance"), Some("12"));
        assert_eq!(vanilla.get("fov"), Some("0.0"), "untouched default kept");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn duplicate_override_keys_dedupe_with_last_winner() {
        let dir = temp_options_dir("overrides-dedupe");
        let overrides = [
            ("ofFastRender", "false"),
            ("ofAaLevel", "4"),
            ("ofFastRender", "true"),
        ];
        let normalized = normalize_option_overrides(&overrides).unwrap();
        assert_eq!(
            normalized,
            vec![
                ("ofFastRender".to_string(), "true".to_string()),
                ("ofAaLevel".to_string(), "4".to_string()),
            ]
        );
        let plan = plan_options_with_overrides(&dir, OptionsMode::Fill, &overrides).unwrap();
        let of = plan
            .files
            .iter()
            .find(|file| file.label == OPTIFINE_OPTIONS_FILE)
            .unwrap();
        let fast: Vec<_> = of
            .changes
            .iter()
            .filter(|change| change.key == "ofFastRender")
            .collect();
        assert_eq!(fast.len(), 1);
        assert_eq!(fast[0].value, "true");
        apply_options(&plan).unwrap();
        let document =
            OptionsDocument::parse(&std::fs::read(dir.join(OPTIFINE_OPTIONS_FILE)).unwrap());
        assert_eq!(document.get("ofFastRender"), Some("true"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn invalid_override_keys_and_values_are_rejected() {
        let dir = temp_options_dir("overrides-invalid");
        let long_key = "k".repeat(OPTION_OVERRIDE_KEY_MAX_CHARS + 1);
        let long_value = "v".repeat(OPTION_OVERRIDE_VALUE_MAX_CHARS + 1);
        let bad: Vec<(&str, &str)> = vec![
            ("", "true"),
            ("of:FastRender", "true"),
            ("ofFast\nRender", "true"),
            ("ofFast\rRender", "true"),
            ("ofFastRender\t", "true"),
            ("ofFastRender ", "true"),
            ("ofFast\0Render", "true"),
            (long_key.as_str(), "true"),
            ("ofFastRender", "false\nrenderDistance:16"),
            ("ofFastRender", "false\r"),
            ("ofFastRender", "false\0"),
            ("ofFastRender", long_value.as_str()),
        ];
        for (key, value) in bad {
            let error = plan_options_with_overrides(&dir, OptionsMode::Fill, &[(key, value)])
                .expect_err(&format!("must reject key={key:?} value={value:?}"));
            assert!(matches!(error, Error::Missing(_)), "{error:?}");
        }
        // Boundary lengths are accepted and do not fail planning.
        let boundary_key = "k".repeat(OPTION_OVERRIDE_KEY_MAX_CHARS);
        let boundary_value = "v".repeat(OPTION_OVERRIDE_VALUE_MAX_CHARS);
        let plan =
            plan_options_with_overrides(&dir, OptionsMode::Fill, &[(boundary_key.as_str(), boundary_value.as_str())])
                .unwrap();
        assert_eq!(plan.unknown_overrides.len(), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn plan_lines_show_overrides_and_report_unknown_keys() {
        let dir = temp_options_dir("overrides-plan");
        std::fs::write(dir.join(OPTIFINE_OPTIONS_FILE), "ofFastRender:false\n").unwrap();
        let overrides = [
            ("ofFastRender", "true"),
            ("ofAaLevel", "8"),
            ("ofSmoothFps", "true"),
            ("mysteryKey", "1"),
            ("mysteryKey", "2"),
        ];
        let plan = plan_options_with_overrides(&dir, OptionsMode::Fill, &overrides).unwrap();
        assert_eq!(plan.unknown_overrides, vec!["mysteryKey".to_string()]);
        let lines = plan.plan_lines().join("\n");
        assert!(lines.contains("ofAaLevel=8"), "{lines}");
        assert!(lines.contains("ofSmoothFps=true"), "{lines}");
        assert!(
            lines.contains("ignored unknown override key(s): mysteryKey"),
            "{lines}"
        );
        assert!(!lines.contains("mysteryKey=2"), "{lines}");

        let report = apply_options(&plan).unwrap();
        assert!(!report.written.is_empty());
        let of = OptionsDocument::parse(&std::fs::read(dir.join(OPTIFINE_OPTIONS_FILE)).unwrap());
        assert_eq!(
            of.get("ofFastRender"),
            Some("false"),
            "fill keeps an existing user value"
        );
        assert_eq!(of.get("ofAaLevel"), Some("8"));
        assert_eq!(of.get("ofSmoothFps"), Some("true"));
        assert!(!of.contains("mysteryKey"));
        let vanilla = OptionsDocument::parse(&std::fs::read(dir.join(GAME_OPTIONS_FILE)).unwrap());
        assert!(!vanilla.contains("mysteryKey"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn reset_mode_resets_to_overridden_values() {
        let dir = temp_options_dir("overrides-reset");
        let path = dir.join(OPTIFINE_OPTIONS_FILE);
        std::fs::write(
            &path,
            "ofFastRender:true\nofAaLevel:4\nkey_of.key.zoom:56\n",
        )
        .unwrap();
        let overrides = [("ofFastRender", "false"), ("ofAaLevel", "8")];
        let plan = plan_options_with_overrides(&dir, OptionsMode::Reset, &overrides).unwrap();
        let lines = plan.plan_lines().join("\n");
        assert!(lines.contains("ofFastRender=true->false"), "{lines}");
        assert!(lines.contains("ofAaLevel=4->8"), "{lines}");
        assert!(lines.contains("reset"), "{lines}");

        apply_options(&plan).unwrap();
        let document = OptionsDocument::parse(&std::fs::read(&path).unwrap());
        assert_eq!(document.get("ofFastRender"), Some("false"));
        assert_eq!(document.get("ofAaLevel"), Some("8"));
        assert_eq!(document.get("key_of.key.zoom"), Some("56"));
        let backup = dir.join(format!("{OPTIFINE_OPTIONS_FILE}{OPTIONS_BACKUP_SUFFIX}"));
        assert!(backup.is_file());

        // A reset to a value already present produces no change for that key.
        let again = plan_options_with_overrides(&dir, OptionsMode::Reset, &overrides).unwrap();
        let of = again
            .files
            .iter()
            .find(|file| file.label == OPTIFINE_OPTIONS_FILE)
            .unwrap();
        assert!(!of.changes.iter().any(|change| change.key == "ofFastRender"));
        assert!(!of.changes.iter().any(|change| change.key == "ofAaLevel"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn seed_leaves_existing_files_alone_with_overrides() {
        let dir = temp_options_dir("overrides-seed");
        let path = dir.join(OPTIFINE_OPTIONS_FILE);
        std::fs::write(dir.join(GAME_OPTIONS_FILE), "renderDistance:16\n").unwrap();
        std::fs::write(&path, "ofFastRender:false\n").unwrap();
        let plan = plan_options_with_overrides(
            &dir,
            OptionsMode::Seed,
            &[("ofFastRender", "true")],
        )
        .unwrap();
        assert!(plan.files.iter().all(|file| file.changes.is_empty()));
        assert!(!plan.will_write());
        apply_options(&plan).unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "ofFastRender:false\n");
        assert_eq!(
            std::fs::read_to_string(dir.join(GAME_OPTIONS_FILE)).unwrap(),
            "renderDistance:16\n"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn ensure_lunar_defaults_with_overrides_writes_and_logs() {
        let dir = temp_options_dir("overrides-ensure");
        let mut lines = Vec::new();
        let mut log = |line: &str| lines.push(line.to_string());
        ensure_lunar_defaults_with_overrides(
            &dir,
            OptionsMode::Fill,
            &[("ofFastRender", "false"), ("ofSmoothFps", "true")],
            &mut log,
        )
        .unwrap();
        let text = lines.join("\n");
        assert!(text.contains("ofFastRender=false"), "{text}");
        assert!(text.contains("ofSmoothFps=true"), "{text}");
        assert!(text.contains("file(s) written"), "{text}");
        let of = OptionsDocument::parse(&std::fs::read(dir.join(OPTIFINE_OPTIONS_FILE)).unwrap());
        assert_eq!(of.get("ofFastRender"), Some("false"));
        assert_eq!(of.get("ofSmoothFps"), Some("true"));

        // The plain entry point still behaves like an empty override list.
        let mut plain_lines = Vec::new();
        let mut plain_log = |line: &str| plain_lines.push(line.to_string());
        ensure_lunar_defaults(&dir, OptionsMode::Fill, &mut plain_log).unwrap();
        assert!(plain_lines.is_empty(), "second fill writes nothing: {plain_lines:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn options_write_property_route_still_plans_without_overrides() {
        let dir = temp_options_dir("overrides-property");
        let mode = options_mode_from_jvm_args(&["-Dojbs.optionsWrite=fill".to_string()]).unwrap();
        assert_eq!(mode, OptionsMode::Fill);
        let plan = plan_options(&dir, mode).unwrap();
        assert!(plan.unknown_overrides.is_empty());
        apply_options(&plan).unwrap();
        let of = OptionsDocument::parse(&std::fs::read(dir.join(OPTIFINE_OPTIONS_FILE)).unwrap());
        assert_eq!(of.get("ofFastRender"), Some("true"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(windows)]
    #[test]
    fn gui_optifine_config_values_flow_into_the_plan() {
        let dir = temp_options_dir("overrides-gui");
        let config = crate::gui::config::OptiFineConfig {
            fast_render: false,
            render_regions: false,
            aa_level: 8,
            smooth_fps: true,
            chunk_updates: 3,
            mipmap_levels: 2,
            use_vbo: false,
        };
        let plan = plan_options_for_optifine_config(&dir, OptionsMode::Fill, &config).unwrap();
        assert!(plan.unknown_overrides.is_empty(), "{:?}", plan.unknown_overrides);
        apply_options(&plan).unwrap();

        let of = OptionsDocument::parse(&std::fs::read(dir.join(OPTIFINE_OPTIONS_FILE)).unwrap());
        assert_eq!(of.get("ofFastRender"), Some("false"));
        assert_eq!(of.get("ofRenderRegions"), Some("false"));
        assert_eq!(of.get("ofAaLevel"), Some("8"));
        assert_eq!(of.get("ofSmoothFps"), Some("true"));
        assert_eq!(of.get("ofChunkUpdates"), Some("3"));
        let vanilla = OptionsDocument::parse(&std::fs::read(dir.join(GAME_OPTIONS_FILE)).unwrap());
        assert_eq!(vanilla.get("mipmapLevels"), Some("2"));
        assert_eq!(vanilla.get("useVbo"), Some("false"));

        let mut lines = Vec::new();
        let mut log = |line: &str| lines.push(line.to_string());
        let second = ensure_lunar_defaults_for_optifine_config(
            &dir,
            OptionsMode::Reset,
            &config,
            &mut log,
        )
        .unwrap();
        assert_eq!(second.changed(), 0);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
