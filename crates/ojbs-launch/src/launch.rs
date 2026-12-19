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

    /// JVM arguments for this profile. Empty when the mode is off. The caller merges
    /// them into the extra JVM args with [`merge_jvm_args`] so user flags are never
    /// duplicated (the user's value wins by being there first).
    pub fn jvm_args(&self, refresh_hz: u32, cores: u32) -> Vec<String> {
        if !self.enabled {
            return Vec::new();
        }
        let cap = self.resolved_fps_cap(refresh_hz);
        let mut args = Vec::new();
        if self.gc_preset {
            // G1 tuned for a 1.8.9 client: short pause target, a reserved old-gen slice
            // so a chunk rebuild does not force a full collection, and few GC threads
            // so the collector does not fight the render thread for cores.
            // G1NewSizePercent is experimental in JDK 8, hence the unlock flag.
            args.push("-XX:+UnlockExperimentalVMOptions".to_string());
            args.push("-XX:+UseG1GC".to_string());
            args.push("-XX:MaxGCPauseMillis=20".to_string());
            args.push("-XX:G1NewSizePercent=20".to_string());
            args.push("-XX:G1ReservePercent=20".to_string());
            args.push(format!(
                "-XX:ParallelGCThreads={}",
                Self::gc_threads(cores)
            ));
            // Keeps the JVM from mapping the perf-data page shared with other tools;
            // removes a known pause source on Windows.
            args.push("-XX:+PerfDisableSharedMem".to_string());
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
            for jar in &lunar_jars {
                if seen.insert(jar.clone()) {
                    classpath.push(jar.clone());
                }
            }
            log(&format!(
                "lunar-menu: added {} jar(s): {}",
                lunar_jars.len(),
                lunar_jars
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

fn default_value(defaults: &[OptionDefault], key: &str) -> Option<&'static str> {
    defaults
        .iter()
        .find(|default| default.key == key)
        .map(|default| default.value)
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
}

impl OptionsPlan {
    pub fn plan_lines(&self) -> Vec<String> {
        if self.mode == OptionsMode::Off {
            return vec!["options     off".to_string()];
        }
        self.files.iter().map(OptionsFilePlan::plan_line).collect()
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

fn plan_options_file(
    path: PathBuf,
    label: &'static str,
    defaults: &[OptionDefault],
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
        for default in defaults {
            match document.get(default.key) {
                None => changes.push(OptionsChange {
                    key: default.key.to_string(),
                    previous: None,
                    value: default.value.to_string(),
                    action: OptionsAction::Fill,
                }),
                Some(current) => {
                    if mode == OptionsMode::Reset && current != default.value {
                        changes.push(OptionsChange {
                            key: default.key.to_string(),
                            previous: Some(current.to_string()),
                            value: default.value.to_string(),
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
            .filter(|default| document.contains(default.key))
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

/// Plan the options writes for `game_dir` without touching anything.
pub fn plan_options(game_dir: &Path, mode: OptionsMode) -> Result<OptionsPlan> {
    if mode == OptionsMode::Off {
        return Ok(OptionsPlan {
            game_dir: game_dir.to_path_buf(),
            mode,
            files: Vec::new(),
        });
    }
    let files = vec![
        plan_options_file(
            game_dir.join(GAME_OPTIONS_FILE),
            GAME_OPTIONS_FILE,
            VANILLA_OPTIONS_DEFAULTS,
            mode,
        )?,
        plan_options_file(
            game_dir.join(OPTIFINE_OPTIONS_FILE),
            OPTIFINE_OPTIONS_FILE,
            OPTIFINE_OPTIONS_DEFAULTS,
            mode,
        )?,
    ];
    Ok(OptionsPlan {
        game_dir: game_dir.to_path_buf(),
        mode,
        files,
    })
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
    let plan = plan_options(game_dir, mode)?;
    if plan.will_write() || mode == OptionsMode::Off {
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
}
