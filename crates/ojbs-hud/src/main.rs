mod canvas;
mod editor;
mod hud;
mod platform;

use std::path::PathBuf;
use std::process::ExitCode;

use ojbs_core::keys::vk_from_name;
use ojbs_core::{Config, REGISTRY};

const VERSION: &str = env!("CARGO_PKG_VERSION");

const USAGE: &str = "\
ojbs-hud - external HUD overlay for Minecraft (Rust)

USAGE:
    ojbs-hud [OPTIONS]

OPTIONS:
    --config <path>         Config file (default: %APPDATA%\\ojbs\\config.json)
    --state <path>          Agent state file (default: %APPDATA%\\ojbs\\state.json)
    --window-title <text>   Attach to any visible window whose title contains <text>
                            (overrides the process/class/title rule; handy for testing)
    --editor                Start with the HUD layout editor open (same as F8)
    --check                 Scan visible windows, print the match and module states, then exit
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
    state: Option<PathBuf>,
    window_title: Option<String>,
    editor: bool,
    check: bool,
    help: bool,
    version: bool,
}

fn parse_args() -> Result<Args, String> {
    let mut args = Args::default();
    let mut it = std::env::args().skip(1);
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--config" => {
                let v = it.next().ok_or_else(|| "--config needs a path".to_string())?;
                args.config = Some(PathBuf::from(v));
            }
            "--state" => {
                let v = it.next().ok_or_else(|| "--state needs a path".to_string())?;
                args.state = Some(PathBuf::from(v));
            }
            "--window-title" => {
                let v = it.next().ok_or_else(|| "--window-title needs text".to_string())?;
                args.window_title = Some(v);
            }
            "--check" => args.check = true,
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
    let cfg = if first_run {
        Config::new()
    } else {
        match Config::load(&cfg_path) {
            Ok(c) => c,
            Err(e) => {
                eprintln!("ojbs-hud: {e}; using built-in defaults, existing file left untouched");
                config_warning = Some(e.to_string());
                Config::new()
            }
        }
    };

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
    match platform::run(
        cfg,
        cfg_path,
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
                .find(|l| l.trim_start().starts_with(def.id))
                .unwrap_or_else(|| panic!("{} missing from the report", def.id));
            let status_on = line.split_whitespace().nth(1) == Some("on");
            assert_eq!(status_on, def.default_enabled, "{} status: {line}", def.id);
            assert!(line.contains(def.name), "{} missing its display name", def.id);
        }
        // Default hotkeys still resolve to their virtual-key codes.
        assert!(report.contains("[F6"));
        assert!(report.contains("[F7"));
    }
}
