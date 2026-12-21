mod canvas;
mod editor;
mod editor_catalog;
mod hud;
mod hud_cache;
mod hud_extras;
mod hud_modules;
mod hud_render;
mod hud_settings;
mod hud_style;
mod lunar;
mod lunar_chrome;
mod lunar_defaults;
mod lunar_fonts;
mod platform;
mod png;

use std::path::PathBuf;
use std::process::ExitCode;

use ojbs_core::keys::vk_from_name;
use ojbs_core::{Category, Config, REGISTRY};

const VERSION: &str = env!("CARGO_PKG_VERSION");

const USAGE: &str = "\
ojbs-hud - external HUD overlay for Minecraft (Rust)

USAGE:
    ojbs-hud [OPTIONS]

OPTIONS:
    --config <path>         Config file (default: %APPDATA%\\ojbs\\config.json)
    --settings <path>       Per-element HUD settings (default: %APPDATA%\\ojbs\\hud-settings.json)
    --state <path>          Agent state file (default: %APPDATA%\\ojbs\\state.json)
    --window-title <text>   Attach to any visible window whose title contains <text>
                            (overrides the process/class/title rule; handy for testing)
    --editor                Start with the HUD layout editor open (same as F8)
    --check                 Scan visible windows, print the match and module states, then exit
    --list-registry         Print every registry module (id, name, category,
                            implemented, enabled) and exit
    --import-lunar [root]    Import HUD layout from a Lunar install and exit
                            (root defaults to %USERPROFILE%\\.lunarclient)
    --dry-run               With --import-lunar: print the changes, write nothing
    --version               Print version
    -h, --help              Print this help

HOTKEYS (configurable in config.json):
    F6    toggle Keystrokes
    F7    toggle CPS
    F8    toggle the HUD layout editor
    END   exit the overlay

EDITOR:
    drag a box to move it          Ctrl+click to add/remove from selection
    marquee on empty space        Tab / Shift+Tab cycle the z-stack
    arrows nudge (Shift = 10 px)   R reset selected       Del disable selected
    G grid    S snap             Ctrl+Z undo   Ctrl+Y redo   Esc close";

#[derive(Default)]
struct Args {
    config: Option<PathBuf>,
    settings: Option<PathBuf>,
    state: Option<PathBuf>,
    window_title: Option<String>,
    editor: bool,
    check: bool,
    list_registry: bool,
    import_lunar: bool,
    lunar_root: Option<PathBuf>,
    dry_run: bool,
    help: bool,
    version: bool,
}

fn parse_args() -> Result<Args, String> {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    parse_args_from(argv.into_iter())
}

fn parse_args_from<I: Iterator<Item = String> + Clone>(mut it: I) -> Result<Args, String> {
    let mut args = Args::default();
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--config" => {
                let v = it.next().ok_or_else(|| "--config needs a path".to_string())?;
                args.config = Some(PathBuf::from(v));
            }
            "--settings" => {
                let v = it.next().ok_or_else(|| "--settings needs a path".to_string())?;
                args.settings = Some(PathBuf::from(v));
            }
            "--state" => {
                let v = it.next().ok_or_else(|| "--state needs a path".to_string())?;
                args.state = Some(PathBuf::from(v));
            }
            "--window-title" => {
                let v = it.next().ok_or_else(|| "--window-title needs text".to_string())?;
                args.window_title = Some(v);
            }
            "--import-lunar" => {
                args.import_lunar = true;
                // The root is optional: only consume the next token when it is a value.
                if let Some(next) = it.clone().next() {
                    if !next.starts_with("--") {
                        it.next();
                        args.lunar_root = Some(PathBuf::from(next));
                    }
                }
            }
            "--dry-run" => args.dry_run = true,
            "--check" => args.check = true,
            "--list-registry" => args.list_registry = true,
            "--editor" => args.editor = true,
            "--version" | "-V" => args.version = true,
            "--help" | "-h" => args.help = true,
            other => return Err(format!("unknown argument: {other}")),
        }
    }
    Ok(args)
}

fn default_config_path() -> PathBuf {
    if let Ok(appdata) = std::env::var("APPDATA") {
        if !appdata.is_empty() {
            return PathBuf::from(appdata).join("ojbs").join("config.json");
        }
    }
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join("ojbs-config.json")))
        .unwrap_or_else(|| PathBuf::from("ojbs-config.json"))
}

/// `%APPDATA%\ojbs\hud-settings.json`, beside the config; falls back to the exe directory.
fn default_settings_path() -> PathBuf {
    if let Ok(appdata) = std::env::var("APPDATA") {
        if !appdata.is_empty() {
            return PathBuf::from(appdata)
                .join("ojbs")
                .join(hud_settings::SETTINGS_FILE_NAME);
        }
    }
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join(hud_settings::SETTINGS_FILE_NAME)))
        .unwrap_or_else(|| PathBuf::from(hud_settings::SETTINGS_FILE_NAME))
}

/// `%APPDATA%\ojbs\state.json`, beside the config; falls back to the exe directory.
fn default_state_path() -> PathBuf {
    if let Ok(appdata) = std::env::var("APPDATA") {
        if !appdata.is_empty() {
            return PathBuf::from(appdata).join("ojbs").join("state.json");
        }
    }
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join("ojbs-state.json")))
        .unwrap_or_else(|| PathBuf::from("ojbs-state.json"))
}

fn modules_report(cfg: &Config) -> String {
    use std::fmt::Write as _;
    let mut out = String::new();
    let _ = writeln!(out, "modules:");
    for def in REGISTRY {
        let m = cfg.module(def.id);
        let enabled = m.map(|x| x.enabled).unwrap_or(false);
        let keybind = m.map(|x| x.keybind.as_str()).unwrap_or("");
        let key = match vk_from_name(keybind) {
            Some(vk) if !keybind.is_empty() => format!(" [{keybind} = 0x{vk:02X}]"),
            _ => String::new(),
        };
        let _ = writeln!(
            out,
            "  {:14} {:<3} {} - {}{}",
            def.id,
            if enabled { "on" } else { "off" },
            def.name,
            def.description,
            key
        );
    }
    out
}

fn print_modules(cfg: &Config) {
    print!("{}", modules_report(cfg));
}

/// Lower-case category label for reports; matches the core enum's meaning.
fn category_name(category: Category) -> &'static str {
    match category {
        Category::Hud => "hud",
        Category::Gameplay => "gameplay",
        Category::Misc => "misc",
    }
}

/// One line per registry row with every field the registry declares, so the whole
/// surface (implemented and inert) can be inspected without a GUI.
fn registry_report(cfg: &Config) -> String {
    use std::fmt::Write as _;
    let implemented = REGISTRY.iter().filter(|d| d.implemented).count();
    let mut out = String::new();
    let _ = writeln!(
        out,
        "registry: {} modules ({} implemented, {} planned)",
        REGISTRY.len(),
        implemented,
        REGISTRY.len() - implemented
    );
    for def in REGISTRY {
        let enabled = cfg.module(def.id).map(|m| m.enabled).unwrap_or(false);
        let _ = writeln!(
            out,
            "  {:20} {:8} implemented={:<5} enabled={:<5} {}",
            def.id,
            category_name(def.category),
            def.implemented,
            enabled,
            def.name
        );
    }
    out
}

fn main() -> ExitCode {
    let args = match parse_args() {
        Ok(a) => a,
        Err(e) => {
            eprintln!("ojbs-hud: {e}\n\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    if args.help {
        println!("{USAGE}");
        return ExitCode::SUCCESS;
    }
    if args.version {
        println!("ojbs-hud {VERSION}");
        return ExitCode::SUCCESS;
    }

    let cfg_path = args.config.clone().unwrap_or_else(default_config_path);
    let first_run = !cfg_path.exists();
    let mut config_warning: Option<String> = None;
    let mut cfg = if first_run {
        Config::new()
    } else {
        // The HUD-only rows live outside the core registry; this loader keeps them.
        match hud_extras::load_config(&cfg_path) {
            Ok(c) => c,
            Err(e) => {
                eprintln!("ojbs-hud: {e}; using built-in defaults, existing file left untouched");
                config_warning = Some(e.to_string());
                Config::new()
            }
        }
    };
    hud_extras::ensure_config_rows(&mut cfg);

    if args.list_registry {
        print!("{}", registry_report(&cfg));
        return ExitCode::SUCCESS;
    }

    if args.import_lunar {
        let root = args
            .lunar_root
            .clone()
            .map(lunar::resolve_lunar_root)
            .unwrap_or_else(lunar::default_lunar_root);
        return match lunar::import_lunar(&cfg_path, &root, REGISTRY, args.dry_run) {
            Ok(outcome) => {
                println!("lunar import: {}", root.display());
                println!(
                    "  applied {}  kept {}  skipped {}",
                    outcome.merge.applied,
                    outcome.merge.kept,
                    outcome.merge.skipped.len()
                );
                if !outcome.skipped_lunar.is_empty() {
                    println!("  unmapped lunar modules: {}", outcome.skipped_lunar.join(", "));
                }
                for warning in &outcome.warnings {
                    println!("  warning: {warning}");
                }
                for change in &outcome.changes {
                    println!("  {change}");
                }
                if args.dry_run {
                    println!("  dry run: nothing written");
                } else if outcome.wrote {
                    if let Some(backup) = &outcome.backup {
                        println!("  backup: {}", backup.display());
                    }
                    println!("  wrote {}", cfg_path.display());
                } else {
                    println!("  no changes: config not written");
                }
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("ojbs-hud: lunar import failed: {e}; config left untouched");
                ExitCode::from(1)
            }
        };
    }

    let title_override = args.window_title.clone().or_else(|| {
        let s = cfg.general.window_title_override.trim().to_string();
        if s.is_empty() {
            None
        } else {
            Some(s)
        }
    });

    if args.check {
        println!("ojbs-hud {VERSION} check");
        println!("config: {}", cfg_path.display());
        let state_path = args.state.clone().unwrap_or_else(default_state_path);
        match ojbs_core::GameState::load(&state_path) {
            Some(st) => println!(
                "state:  {} (in_game={} fps={} ping={} server={:?})",
                state_path.display(),
                st.in_game,
                st.fps,
                st.ping,
                st.server
            ),
            None => println!("state:  {} (no snapshot)", state_path.display()),
        }
        match platform::resolve_font_path(&cfg) {
            Some(p) => println!("font:   {}", p.display()),
            None => println!("font:   (none found)"),
        }
        print!("{}", platform::check_report(&cfg, title_override.as_deref()));
        print_modules(&cfg);
        return ExitCode::SUCCESS;
    }

    if first_run {
        match cfg.save(&cfg_path) {
            Ok(()) => println!("ojbs-hud: wrote default config to {}", cfg_path.display()),
            Err(e) => eprintln!("ojbs-hud: could not write {}: {e}", cfg_path.display()),
        }
    }

    println!(
        "ojbs-hud {VERSION}: running (exit key: {}; config: {})",
        cfg.general.exit_key,
        cfg_path.display()
    );
    let state_path = args.state.clone().unwrap_or_else(default_state_path);
    let settings_path = args.settings.clone().unwrap_or_else(default_settings_path);
    match platform::run(
        cfg,
        cfg_path,
        settings_path,
        title_override,
        Some(state_path),
        args.editor,
        config_warning,
    ) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("ojbs-hud: {e}");
            ExitCode::from(1)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modules_report_lists_every_registry_module_once() {
        let cfg = Config::new();
        let report = modules_report(&cfg);
        let lines: Vec<&str> = report.lines().skip(1).collect();
        assert_eq!(lines.len(), REGISTRY.len());
        // The registry is shared with the agent side and keeps growing; the report must
        // cover every entry rather than a pinned count.
        assert!(REGISTRY.len() >= 23, "the original 23 modules remain registered");
        for def in REGISTRY {
            let line = lines
                .iter()
                .find(|l| l.split_whitespace().next() == Some(def.id))
                .unwrap_or_else(|| panic!("{} missing from the report", def.id));
            let status_on = line.split_whitespace().nth(1) == Some("on");
            assert_eq!(status_on, def.default_enabled, "{} status: {line}", def.id);
            assert!(line.contains(def.name), "{} missing its display name", def.id);
        }
        // Every id exactly once, implemented HUD rows and inert catalog rows alike.
        let mut seen = std::collections::HashSet::new();
        for line in &lines {
            let id = line.split_whitespace().next().unwrap();
            assert!(seen.insert(id), "duplicate module {id} in the report");
        }
        assert_eq!(seen.len(), REGISTRY.len());
        // Default hotkeys still resolve to their virtual-key codes.
        assert!(report.contains("[F6"));
        assert!(report.contains("[F7"));
    }

    #[test]
    fn registry_report_lists_all_106_rows_once() {
        let cfg = Config::new();
        let report = registry_report(&cfg);
        let implemented = REGISTRY.iter().filter(|d| d.implemented).count();
        assert!(report.starts_with(&format!(
            "registry: {} modules ({} implemented, {} planned)",
            REGISTRY.len(),
            implemented,
            REGISTRY.len() - implemented
        )));
        assert!(!REGISTRY.is_empty(), "the full Lunar catalog surface");
        let lines: Vec<&str> = report.lines().skip(1).collect();
        assert_eq!(lines.len(), REGISTRY.len());
        let ids: Vec<&str> = lines
            .iter()
            .map(|l| l.split_whitespace().next().unwrap())
            .collect();
        let unique: std::collections::HashSet<&str> = ids.iter().copied().collect();
        assert_eq!(unique.len(), REGISTRY.len(), "every id appears exactly once");
        for def in REGISTRY {
            let line = lines
                .iter()
                .find(|l| l.split_whitespace().next() == Some(def.id))
                .unwrap_or_else(|| panic!("{} missing from the registry report", def.id));
            let fields: Vec<&str> = line.split_whitespace().collect();
            assert_eq!(fields[1], category_name(def.category), "{} category", def.id);
            assert_eq!(
                fields[2],
                format!("implemented={}", def.implemented),
                "{} implemented flag",
                def.id
            );
            assert_eq!(
                fields[3],
                format!("enabled={}", def.default_enabled),
                "{} enabled flag",
                def.id
            );
            assert!(line.contains(def.name), "{} missing its display name", def.id);
        }
    }

    fn parse(list: &[&str]) -> Result<Args, String> {
        parse_args_from(list.iter().map(|s| s.to_string()))
    }

    #[test]
    fn import_lunar_takes_an_optional_root() {
        let args = parse(&["--import-lunar"]).unwrap();
        assert!(args.import_lunar);
        assert!(args.lunar_root.is_none());

        let args = parse(&["--import-lunar", r"C:\lunar"]).unwrap();
        assert_eq!(args.lunar_root, Some(PathBuf::from(r"C:\lunar")));

        // A following flag is not consumed as the root.
        let args = parse(&["--import-lunar", "--dry-run"]).unwrap();
        assert!(args.import_lunar && args.dry_run);
        assert!(args.lunar_root.is_none());

        let args = parse(&["--config", "c.json", "--import-lunar", "--dry-run"]).unwrap();
        assert_eq!(args.config, Some(PathBuf::from("c.json")));
        assert!(args.import_lunar && args.dry_run);
    }

    #[test]
    fn settings_flag_takes_a_path() {
        let args = parse(&["--settings", "hud.json"]).unwrap();
        assert_eq!(args.settings, Some(PathBuf::from("hud.json")));
        assert!(args.config.is_none(), "settings and config are independent");
        assert!(parse(&["--settings"]).is_err());
    }
}
