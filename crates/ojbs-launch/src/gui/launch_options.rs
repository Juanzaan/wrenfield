//! Launch option resolution: global `launcher.json` settings, optional per-profile
//! overrides and Lunar's `launcher.json` memory default, in that order.
//!
//! Everything here is pure except [`physical_memory_mb`]: the resolver is a plain function of
//! its inputs so the precedence order, clamping and argument splitting are unit-testable
//! without a window, a file or a JVM.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::config::{
    GuiConfig, DEFAULT_MEMORY_MB, GAME_HEIGHT_MAX, GAME_HEIGHT_MIN, GAME_WIDTH_MAX,
    GAME_WIDTH_MIN, MAX_EXTRA_JVM_ARGS_CHARS, MEMORY_MAX_MB, MEMORY_MIN_MB,
};

/// Per-profile launch override (`profileOverrides` in `launcher.json`), keyed by profile
/// name. Every field is optional: `None` falls through to the global setting.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ProfileLaunchOptions {
    pub memory_mb: Option<u32>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub fullscreen: Option<bool>,
    pub extra_jvm_args: Option<String>,
}

impl ProfileLaunchOptions {
    /// Clamp every present value into the supported ranges and cap the args text.
    pub fn sanitize(&mut self) {
        self.memory_mb = self.memory_mb.map(clamped_memory);
        self.width = self.width.and_then(clamp_width);
        self.height = self.height.and_then(clamp_height);
        if let Some(args) = &mut self.extra_jvm_args {
            *args = cap_jvm_args_text(args);
        }
    }

    /// Snapshot of the currently effective options, used when the Profiles tab turns an
    /// override on.
    pub fn capture(global: &GuiConfig, lunar_defaults: Option<u32>) -> Self {
        let resolved = resolve_launch_options(global, None, lunar_defaults);
        Self {
            memory_mb: Some(resolved.memory_mb),
            width: resolved.width,
            height: resolved.height,
            fullscreen: Some(resolved.fullscreen),
            extra_jvm_args: if global.extra_jvm_args.trim().is_empty() {
                None
            } else {
                Some(global.extra_jvm_args.clone())
            },
        }
    }
}

/// One launch's fully resolved options.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LaunchOptions {
    pub memory_mb: u32,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub fullscreen: bool,
    pub extra_jvm_args: Vec<String>,
}

impl LaunchOptions {
    /// `-Xmx` value (`3072M`).
    pub fn xmx(&self) -> String {
        format!("{}M", self.memory_mb)
    }

    /// One-line summary for the Home hero / Settings caption.
    pub fn summary(&self) -> String {
        let res = match (self.width, self.height) {
            (Some(w), Some(h)) => format!("{w}×{h}"),
            (Some(w), None) => format!("{w}×auto"),
            (None, Some(h)) => format!("auto×{h}"),
            (None, None) => "game default".to_string(),
        };
        let mode = if self.fullscreen { "fullscreen" } else { "windowed" };
        format!(
            "{}m heap · {res} {mode} · {} extra JVM arg(s)",
            self.memory_mb,
            self.extra_jvm_args.len()
        )
    }
}

/// Clamp a heap size into the launch-option range.
pub fn clamped_memory(mb: u32) -> u32 {
    mb.clamp(MEMORY_MIN_MB, MEMORY_MAX_MB)
}

/// Width override: `0`/absent means "leave the game default"; non-zero is clamped.
pub fn clamp_width(width: u32) -> Option<u32> {
    (width > 0).then(|| width.clamp(GAME_WIDTH_MIN, GAME_WIDTH_MAX))
}

/// Height override: `0`/absent means "leave the game default"; non-zero is clamped.
pub fn clamp_height(height: u32) -> Option<u32> {
    (height > 0).then(|| height.clamp(GAME_HEIGHT_MIN, GAME_HEIGHT_MAX))
}

/// Memory precedence: profile override > global setting > Lunar `allocatedMemory` > 2048.
pub fn resolve_memory(
    global: Option<u32>,
    profile: Option<&ProfileLaunchOptions>,
    lunar_defaults: Option<u32>,
) -> u32 {
    clamped_memory(
        profile
            .and_then(|p| p.memory_mb)
            .or(global)
            .or(lunar_defaults)
            .unwrap_or(DEFAULT_MEMORY_MB),
    )
}

/// Resolve every launch option for one launch.
///
/// Precedence per field: profile override > global setting > Lunar launcher default.
/// Lunar only carries a heap size; resolution falls back to the game defaults when unset.
pub fn resolve_launch_options(
    global: &GuiConfig,
    profile: Option<&ProfileLaunchOptions>,
    lunar_defaults: Option<u32>,
) -> LaunchOptions {
    let memory_mb = resolve_memory(global.memory_mb, profile, lunar_defaults);
    let width = profile
        .and_then(|p| p.width)
        .unwrap_or(global.resolution.width);
    let height = profile
        .and_then(|p| p.height)
        .unwrap_or(global.resolution.height);
    let fullscreen = profile
        .and_then(|p| p.fullscreen)
        .unwrap_or(global.resolution.fullscreen);
    let raw_args = profile
        .and_then(|p| p.extra_jvm_args.as_deref())
        .unwrap_or(&global.extra_jvm_args);
    LaunchOptions {
        memory_mb,
        width: clamp_width(width),
        height: clamp_height(height),
        fullscreen,
        extra_jvm_args: split_jvm_args(raw_args),
    }
}

/// Working directory for one launch: `isolateVersions` puts the game under
/// `<base>\versions\<version>`, otherwise the base directory is used unchanged.
pub fn version_game_dir(base: &Path, version_id: &str, isolate: bool) -> PathBuf {
    if isolate {
        base.join("versions").join(version_id.trim())
    } else {
        base.to_path_buf()
    }
}

/// Cap free-form JVM args text to [`MAX_EXTRA_JVM_ARGS_CHARS`] characters.
pub fn cap_jvm_args_text(raw: &str) -> String {
    if raw.chars().count() <= MAX_EXTRA_JVM_ARGS_CHARS {
        raw.to_string()
    } else {
        raw.chars().take(MAX_EXTRA_JVM_ARGS_CHARS).collect()
    }
}

/// Split an extra-JVM-args string on whitespace, honouring `"..."` and `'...'` groups.
///
/// Minimal quoting: a quote character opens a group, the matching quote closes it, and inside
/// double quotes `\"` / `\\` are unescaped. Backslashes outside double quotes stay literal so
/// Windows paths survive (`-Dfoo=C:\mc`). Empty tokens are dropped and an unterminated quote
/// simply runs to the end of the string. No filtering beyond the length cap: these tokens go
/// to the JVM we spawn.
pub fn split_jvm_args(raw: &str) -> Vec<String> {
    let capped = cap_jvm_args_text(raw);
    let mut out = Vec::new();
    let mut token = String::new();
    let mut started = false;
    let mut quote: Option<char> = None;
    let mut chars = capped.chars().peekable();
    while let Some(c) = chars.next() {
        match quote {
            Some(q) => {
                if c == q {
                    quote = None;
                } else if c == '\\' && q == '"' {
                    match chars.peek() {
                        Some('"') | Some('\\') => token.push(chars.next().expect("peeked")),
                        _ => token.push(c),
                    }
                } else {
                    token.push(c);
                }
                started = true;
            }
            None => {
                if c == '"' || c == '\'' {
                    quote = Some(c);
                    started = true;
                } else if c.is_whitespace() {
                    if started {
                        let done = std::mem::take(&mut token);
                        if !done.is_empty() {
                            out.push(done);
                        }
                        started = false;
                    }
                } else {
                    token.push(c);
                    started = true;
                }
            }
        }
    }
    if started && !token.is_empty() {
        out.push(token);
    }
    out
}

/// Total physical memory in MiB, or `None` when the query fails.
///
/// `GlobalMemoryStatusEx` lives in kernel32, which std already links on Windows; the call is
/// declared directly so no extra Cargo feature is needed.
pub fn physical_memory_mb() -> Option<u32> {
    #[cfg(windows)]
    {
        #[repr(C)]
        struct MemoryStatusEx {
            length: u32,
            memory_load: u32,
            total_phys: u64,
            avail_phys: u64,
            total_page_file: u64,
            avail_page_file: u64,
            total_virtual: u64,
            avail_virtual: u64,
            avail_extended_virtual: u64,
        }

        extern "system" {
            #[link_name = "GlobalMemoryStatusEx"]
            fn global_memory_status_ex(buffer: *mut MemoryStatusEx) -> i32;
        }

        let mut status = MemoryStatusEx {
            length: std::mem::size_of::<MemoryStatusEx>() as u32,
            memory_load: 0,
            total_phys: 0,
            avail_phys: 0,
            total_page_file: 0,
            avail_page_file: 0,
            total_virtual: 0,
            avail_virtual: 0,
            avail_extended_virtual: 0,
        };
        let ok = unsafe { global_memory_status_ex(&mut status) };
        if ok == 0 {
            return None;
        }
        let mb = status.total_phys / (1024 * 1024);
        Some(mb.min(u32::MAX as u64) as u32)
    }
    #[cfg(not(windows))]
    {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gui::config::ResolutionConfig;

    fn global(memory: Option<u32>, width: u32, height: u32, fullscreen: bool, args: &str) -> GuiConfig {
        let mut cfg = GuiConfig::default();
        cfg.memory_mb = memory;
        cfg.resolution = ResolutionConfig {
            width,
            height,
            fullscreen,
            apply: false,
        };
        cfg.extra_jvm_args = args.to_string();
        cfg
    }

    #[test]
    fn resolution_order_is_profile_then_global_then_lunar_then_default() {
        let cfg = global(Some(4096), 1600, 900, false, "-Dglobal=1");
        let profile = ProfileLaunchOptions {
            memory_mb: Some(2048),
            width: Some(1920),
            height: Some(1080),
            fullscreen: Some(true),
            extra_jvm_args: Some("-Dprofile=2".to_string()),
        };
        let opts = resolve_launch_options(&cfg, Some(&profile), Some(3072));
        assert_eq!(opts.memory_mb, 2048, "profile wins over global and Lunar");
        assert_eq!((opts.width, opts.height), (Some(1920), Some(1080)));
        assert!(opts.fullscreen);
        assert_eq!(opts.extra_jvm_args, vec!["-Dprofile=2"]);

        let opts = resolve_launch_options(&cfg, None, Some(3072));
        assert_eq!(opts.memory_mb, 4096, "global wins over Lunar");
        assert_eq!((opts.width, opts.height), (Some(1600), Some(900)));
        assert!(!opts.fullscreen);
        assert_eq!(opts.extra_jvm_args, vec!["-Dglobal=1"]);

        let cfg = global(None, 0, 0, false, "");
        assert_eq!(
            resolve_launch_options(&cfg, None, Some(3072)).memory_mb,
            3072,
            "Lunar is the last real default"
        );
        assert_eq!(
            resolve_launch_options(&cfg, None, None).memory_mb,
            DEFAULT_MEMORY_MB
        );
        let opts = resolve_launch_options(&cfg, None, None);
        assert_eq!((opts.width, opts.height), (None, None), "zero means game default");
    }

    #[test]
    fn profile_fields_set_to_none_fall_through_individually() {
        let cfg = global(Some(4096), 1280, 720, true, "-Da=1 -Db=2");
        let profile = ProfileLaunchOptions {
            memory_mb: Some(6144),
            width: Some(800),
            height: None,
            fullscreen: Some(false),
            extra_jvm_args: Some(String::new()),
        };
        let opts = resolve_launch_options(&cfg, Some(&profile), Some(3072));
        assert_eq!(opts.memory_mb, 6144);
        assert_eq!(opts.width, Some(800));
        assert_eq!(opts.height, Some(720), "height inherits the global value");
        assert!(!opts.fullscreen, "explicit false overrides global true");
        assert!(
            opts.extra_jvm_args.is_empty(),
            "an explicit empty profile string clears the global args"
        );
    }

    #[test]
    fn every_value_is_clamped_into_range() {
        assert_eq!(clamped_memory(0), MEMORY_MIN_MB);
        assert_eq!(clamped_memory(100), MEMORY_MIN_MB);
        assert_eq!(clamped_memory(4096), 4096);
        assert_eq!(clamped_memory(u32::MAX), MEMORY_MAX_MB);
        assert_eq!(clamp_width(0), None);
        assert_eq!(clamp_width(1), Some(GAME_WIDTH_MIN));
        assert_eq!(clamp_width(1920), Some(1920));
        assert_eq!(clamp_width(99999), Some(GAME_WIDTH_MAX));
        assert_eq!(clamp_height(0), None);
        assert_eq!(clamp_height(1), Some(GAME_HEIGHT_MIN));
        assert_eq!(clamp_height(1080), Some(1080));
        assert_eq!(clamp_height(99999), Some(GAME_HEIGHT_MAX));

        let cfg = global(Some(99999), u32::MAX, u32::MAX, false, "");
        let opts = resolve_launch_options(&cfg, None, Some(1));
        assert_eq!(opts.memory_mb, MEMORY_MAX_MB);
        assert_eq!(opts.width, Some(GAME_WIDTH_MAX));
        assert_eq!(opts.height, Some(GAME_HEIGHT_MAX));

        let profile = ProfileLaunchOptions {
            memory_mb: Some(0),
            width: Some(0),
            height: Some(1),
            ..Default::default()
        };
        let opts = resolve_launch_options(&cfg, Some(&profile), Some(3072));
        assert_eq!(opts.memory_mb, MEMORY_MIN_MB);
        assert_eq!(opts.width, None, "profile zero clears the global width");
        assert_eq!(opts.height, Some(GAME_HEIGHT_MIN));
    }

    #[test]
    fn arg_splitting_respects_quotes_and_keeps_windows_paths() {
        assert_eq!(
            split_jvm_args(r#"-Dfoo="bar baz" -Xmx1G 'single quoted' -Dpath=C:\mc\bin"#),
            vec![
                "-Dfoo=bar baz",
                "-Xmx1G",
                "single quoted",
                r"-Dpath=C:\mc\bin",
            ]
        );
        assert_eq!(split_jvm_args(r#" "-Dquoted=\"inner\"" "#), vec![r#"-Dquoted="inner""#]);
        assert_eq!(split_jvm_args(r#"-Dbackslash=\\server\share"#), vec![r"-Dbackslash=\\server\share"]);
        assert_eq!(split_jvm_args(r#"unterminated="one two"#), vec!["unterminated=one two"]);
        assert_eq!(split_jvm_args("   \t  "), Vec::<String>::new());
        assert_eq!(split_jvm_args("\"\" empty"), vec!["empty"]);
        assert_eq!(
            split_jvm_args("-XX:+UseG1GC\t-XX:MaxGCPauseMillis=50\n-Dx=1"),
            vec!["-XX:+UseG1GC", "-XX:MaxGCPauseMillis=50", "-Dx=1"]
        );
    }

    #[test]
    fn args_text_is_capped_at_512_chars() {
        let long = "a".repeat(MAX_EXTRA_JVM_ARGS_CHARS + 40);
        let capped = cap_jvm_args_text(&long);
        assert_eq!(capped.chars().count(), MAX_EXTRA_JVM_ARGS_CHARS);
        assert_eq!(cap_jvm_args_text("short"), "short");
        let split = split_jvm_args(&long);
        assert_eq!(split.len(), 1);
        assert_eq!(split[0].chars().count(), MAX_EXTRA_JVM_ARGS_CHARS);
    }

    #[test]
    fn fullscreen_flag_and_xmx_follow_the_resolution() {
        let cfg = global(Some(4096), 1280, 720, true, "");
        let opts = resolve_launch_options(&cfg, None, None);
        assert!(opts.fullscreen);
        assert_eq!(opts.xmx(), "4096M");
        assert_eq!(opts.summary(), "4096m heap · 1280×720 fullscreen · 0 extra JVM arg(s)");

        let profile = ProfileLaunchOptions {
            fullscreen: Some(false),
            width: Some(800),
            height: Some(600),
            ..Default::default()
        };
        let opts = resolve_launch_options(&cfg, Some(&profile), None);
        assert!(!opts.fullscreen, "profile toggle wins");
        assert_eq!((opts.width, opts.height), (Some(800), Some(600)));
    }

    #[test]
    fn version_isolation_only_joins_versions_when_enabled() {
        let base = Path::new(r"C:\Users\dev\AppData\Roaming\.minecraft");
        assert_eq!(version_game_dir(base, "1.8.9", false), base.to_path_buf());
        assert_eq!(
            version_game_dir(base, "1.8.9", true),
            base.join("versions").join("1.8.9")
        );
        assert_eq!(
            version_game_dir(base, "  1.20.1  ", true),
            base.join("versions").join("1.20.1")
        );
    }

    #[test]
    fn profile_override_sanitizes_every_field() {
        let mut profile = ProfileLaunchOptions {
            memory_mb: Some(1),
            width: Some(1),
            height: Some(99999),
            fullscreen: Some(true),
            extra_jvm_args: Some("x".repeat(MAX_EXTRA_JVM_ARGS_CHARS + 5)),
        };
        profile.sanitize();
        assert_eq!(profile.memory_mb, Some(MEMORY_MIN_MB));
        assert_eq!(profile.width, Some(GAME_WIDTH_MIN));
        assert_eq!(profile.height, Some(GAME_HEIGHT_MAX));
        assert_eq!(profile.fullscreen, Some(true));
        assert_eq!(
            profile.extra_jvm_args.as_ref().unwrap().chars().count(),
            MAX_EXTRA_JVM_ARGS_CHARS
        );
        let mut empty = ProfileLaunchOptions::default();
        empty.sanitize();
        assert_eq!(empty, ProfileLaunchOptions::default());
    }

    #[test]
    fn capture_snapshots_the_effective_global_options() {
        let cfg = global(Some(4096), 1600, 900, true, "-Dx=1");
        let captured = ProfileLaunchOptions::capture(&cfg, Some(3072));
        assert_eq!(captured.memory_mb, Some(4096));
        assert_eq!(captured.width, Some(1600));
        assert_eq!(captured.height, Some(900));
        assert_eq!(captured.fullscreen, Some(true));
        assert_eq!(captured.extra_jvm_args.as_deref(), Some("-Dx=1"));
    }

    #[test]
    fn physical_memory_is_positive_when_available() {
        if let Some(mb) = physical_memory_mb() {
            assert!(mb >= 256, "reported {mb} MB");
        }
    }
}
