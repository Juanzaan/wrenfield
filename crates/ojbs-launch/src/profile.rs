//! Lunar launcher settings interop.
//!
//! The official launcher keeps its launch-wide settings in
//! `%APPDATA%\.lunarclient\settings\launcher.json`:
//!
//! ```json
//! { "settings": { "allocatedMemory": 3072, "gameDirectory": "C:\\...\\.minecraft", ... } }
//! ```
//!
//! `ojbs-launch` uses `allocatedMemory` as the default `-Xmx` and `gameDirectory` as the default
//! working directory when the caller did not pass `--xmx` / `--game-dir`, so a launch picks up
//! the same heap and instance directory the official client is configured with. Parsing is
//! tolerant: a missing file, missing `settings` object or wrong types fall back to `None` and
//! the caller's own defaults.

use std::path::{Path, PathBuf};

use serde_json::Value;

/// The launcher-wide values ojbs cares about.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LunarLauncherSettings {
    /// `settings.allocatedMemory` in MB, when present and positive.
    pub allocated_memory_mb: Option<u32>,
    /// `settings.gameDirectory`, when present and non-empty.
    pub game_directory: Option<PathBuf>,
}

impl LunarLauncherSettings {
    /// `-Xmx` value for the configured heap (`3072M`), if any.
    pub fn xmx(&self) -> Option<String> {
        self.allocated_memory_mb.map(|mb| format!("{mb}M"))
    }
}

/// `<lunar_dir>/settings/launcher.json`.
pub fn launcher_settings_path(lunar_dir: &Path) -> PathBuf {
    lunar_dir.join("settings").join("launcher.json")
}

/// Parse a `launcher.json` document. Never fails: unusable values become `None`.
pub fn parse(root: &Value) -> LunarLauncherSettings {
    let settings = root.get("settings");
    let allocated_memory_mb = settings
        .and_then(|s| s.get("allocatedMemory"))
        .and_then(memory_mb)
        .filter(|mb| *mb > 0);
    let game_directory = settings
        .and_then(|s| s.get("gameDirectory"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(PathBuf::from);
    LunarLauncherSettings {
        allocated_memory_mb,
        game_directory,
    }
}

/// `allocatedMemory` is an integer in Lunar's file; accept a float as well.
fn memory_mb(value: &Value) -> Option<u32> {
    let mb = match value {
        Value::Number(n) => n
            .as_u64()
            .or_else(|| n.as_f64().map(|f| f.round().max(0.0) as u64))?,
        Value::String(s) => s.trim().parse::<u64>().ok()?,
        _ => return None,
    };
    Some(mb.min(u32::MAX as u64) as u32)
}

/// Load and parse `path`; a missing or unreadable file yields the defaults.
pub fn load(path: impl AsRef<Path>) -> LunarLauncherSettings {
    let bytes = match std::fs::read(path.as_ref()) {
        Ok(bytes) => bytes,
        Err(_) => return LunarLauncherSettings::default(),
    };
    let root: Value = match serde_json::from_slice(&bytes) {
        Ok(value) => value,
        Err(_) => return LunarLauncherSettings::default(),
    };
    parse(&root)
}

/// `%APPDATA%\.lunarclient`, the official launcher's root (shared with `ojbs-accounts`).
pub fn default_lunar_dir() -> PathBuf {
    ojbs_accounts::lunar::default_lunar_dir()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parses_lunar_launcher_document() {
        let root = json!({
            "settings": {
                "allocatedMemory": 3072,
                "language": "en_US",
                "gameDirectory": "C:\\Users\\dev\\AppData\\Roaming\\.minecraft",
                "discordRichPresence": { "enabled": true }
            },
            "trackingIds": { "ga4": "" }
        });
        let parsed = parse(&root);
        assert_eq!(parsed.allocated_memory_mb, Some(3072));
        assert_eq!(parsed.xmx().as_deref(), Some("3072M"));
        assert_eq!(
            parsed.game_directory.as_deref(),
            Some(Path::new("C:\\Users\\dev\\AppData\\Roaming\\.minecraft"))
        );
    }

    #[test]
    fn tolerates_missing_and_unusable_values() {
        assert_eq!(parse(&json!({})), LunarLauncherSettings::default());
        assert_eq!(parse(&json!({ "settings": null })), LunarLauncherSettings::default());
        let zero = parse(&json!({ "settings": { "allocatedMemory": 0, "gameDirectory": "  " } }));
        assert_eq!(zero, LunarLauncherSettings::default());
        let wrong = parse(&json!({ "settings": { "allocatedMemory": true, "gameDirectory": 7 } }));
        assert_eq!(wrong, LunarLauncherSettings::default());
        let float = parse(&json!({ "settings": { "allocatedMemory": 4096.0 } }));
        assert_eq!(float.allocated_memory_mb, Some(4096));
        let text = parse(&json!({ "settings": { "allocatedMemory": "2048" } }));
        assert_eq!(text.allocated_memory_mb, Some(2048));
    }

    #[test]
    fn loads_files_and_degrades_to_defaults() {
        let dir = std::env::temp_dir().join(format!("ojbs-profile-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = launcher_settings_path(&dir);
        assert_eq!(load(&path), LunarLauncherSettings::default());
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, br#"{ not json"#).unwrap();
        assert_eq!(load(&path), LunarLauncherSettings::default());
        std::fs::write(
            &path,
            br#"{"settings":{"allocatedMemory":5120,"gameDirectory":"D:\\mc"}}"#,
        )
        .unwrap();
        let parsed = load(&path);
        assert_eq!(parsed.allocated_memory_mb, Some(5120));
        assert_eq!(parsed.game_directory.as_deref(), Some(Path::new("D:\\mc")));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn path_uses_settings_subdirectory() {
        let p = launcher_settings_path(Path::new("C:/lunar"));
        assert_eq!(p, Path::new("C:/lunar").join("settings").join("launcher.json"));
    }
}
