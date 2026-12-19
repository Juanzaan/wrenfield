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
//!
//! The second half of this module reads Lunar's per-profile store
//! (`settings\game\profile_manager.json` plus `settings\game\<profile>\*.json`) for the
//! "Import from Lunar" action. It is the read-only source side: [`scan_lunar_profiles`] hands
//! every profile's manager object and settings files to `gui::profiles::ProfileStore`, which
//! owns the destination, conflict handling and writes.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde_json::{Map, Value};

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

// ---------------------------------------------------------------------------
// Lunar profile import (source side)
// ---------------------------------------------------------------------------

/// Per-profile settings files read from a Lunar profile folder.
pub const LUNAR_PROFILE_FILES: [&str; 4] =
    ["general.json", "controls.json", "performance.json", "mods.json"];
/// Per-mod override folder inside a Lunar profile.
pub const LUNAR_MODS_DIR: &str = "mods";
/// One imported JSON file is refused above this size.
pub const MAX_LUNAR_IMPORT_BYTES: usize = 4 * 1024 * 1024;
/// Per-mod override files read from one profile.
pub const MAX_LUNAR_MOD_FILES: usize = 1024;
/// Profiles kept from one `profile_manager.json`.
pub const MAX_LUNAR_PROFILES: usize = 64;

/// `<lunar_dir>/settings/game`: `profile_manager.json` plus one folder per profile.
pub fn lunar_game_dir(lunar_dir: &Path) -> PathBuf {
    lunar_dir.join("settings").join("game")
}

/// `<lunar_dir>/settings/game/profile_manager.json`.
pub fn lunar_profile_manager_path(lunar_dir: &Path) -> PathBuf {
    lunar_game_dir(lunar_dir).join("profile_manager.json")
}

/// True when a profile name is safe to join under `settings\game`.
pub fn is_safe_profile_folder(name: &str) -> bool {
    let trimmed = name.trim();
    !trimmed.is_empty()
        && trimmed != "."
        && trimmed != ".."
        && !trimmed.contains(['/', '\\', ':', '\0'])
}

/// `version` / `coreVersion` are Lunar's schema headers, not user settings.
pub fn is_lunar_header_key(key: &str) -> bool {
    key == "version" || key == "coreVersion"
}

/// Object items of a `profile_manager.json` document.
///
/// Accepts the observed bare array and the older `{"profiles": [...]}` wrapper; non-object
/// items are dropped. An unusable root is an error.
pub fn profile_manager_objects(root: &Value) -> Result<Vec<Map<String, Value>>, String> {
    let items = match root {
        Value::Array(items) => items,
        Value::Object(map) => match map.get("profiles") {
            Some(Value::Array(items)) => items,
            _ => return Err("expected an array of profiles".to_string()),
        },
        _ => return Err("expected an array of profiles".to_string()),
    };
    Ok(items.iter().filter_map(Value::as_object).cloned().collect())
}

/// `(name, displayName)` of one manager object, each falling back to the other; `None` when
/// both are empty. `name` doubles as the folder name under `settings\game`.
pub fn profile_object_name(obj: &Map<String, Value>) -> Option<(String, String)> {
    let text = |key: &str| {
        obj.get(key)
            .and_then(Value::as_str)
            .map(str::trim)
            .unwrap_or("")
            .to_string()
    };
    let name = text("name");
    let display = text("displayName");
    match (name.is_empty(), display.is_empty()) {
        (true, true) => None,
        (true, false) => Some((display.clone(), display)),
        (false, true) => Some((name.clone(), name)),
        (false, false) => Some((name, display)),
    }
}

/// One Lunar profile read for import.
///
/// `raw` is the manager object verbatim and `settings` / `mod_overrides` are the profile
/// folder's JSON objects verbatim, so every unknown Lunar key survives the import. A profile
/// with `error` set fails closed: it is reported but never imported, while the other profiles
/// still are.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LunarProfileSource {
    /// `name`, else `displayName` (Lunar's folder name).
    pub name: String,
    /// `displayName`, falling back to `name`.
    pub display_name: String,
    /// The `profile_manager.json` object as read.
    pub raw: Map<String, Value>,
    /// `<game_dir>/<name>`; `None` when the folder is absent or the name is unsafe.
    pub folder: Option<PathBuf>,
    /// Existing `general.json` / `controls.json` / `performance.json` / `mods.json`.
    pub settings: BTreeMap<String, Map<String, Value>>,
    /// Existing `mods/<ID>.json` overrides keyed by file stem.
    pub mod_overrides: BTreeMap<String, Map<String, Value>>,
    /// First malformed, unreadable or oversized file; the profile is not imported then.
    pub error: Option<String>,
}

impl LunarProfileSource {
    pub fn is_usable(&self) -> bool {
        self.error.is_none()
    }

    /// `controls.json` keybinds: action -> `KEY_*` name, `KEY_NONE` and empty binds dropped.
    pub fn keybinds(&self) -> BTreeMap<String, String> {
        self.settings
            .get("controls.json")
            .map(|map| {
                map.iter()
                    .filter_map(|(action, value)| match value {
                        Value::String(key)
                            if !key.trim().is_empty()
                                && !key.trim().eq_ignore_ascii_case("KEY_NONE") =>
                        {
                            Some((action.clone(), key.trim().to_string()))
                        }
                        _ => None,
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Mods enabled / listed in `mods.json` (header keys and non-objects excluded).
    pub fn mod_counts(&self) -> (usize, usize) {
        let mut enabled = 0;
        let mut total = 0;
        if let Some(mods) = self.settings.get("mods.json") {
            for (key, value) in mods {
                if is_lunar_header_key(key) || !value.is_object() {
                    continue;
                }
                total += 1;
                if value.get("enabled").and_then(Value::as_bool) == Some(true) {
                    enabled += 1;
                }
            }
        }
        (enabled, total)
    }

    /// Keys in one settings file, header keys excluded.
    pub fn content_keys(&self, file: &str) -> usize {
        self.settings
            .get(file)
            .map(|map| map.keys().filter(|k| !is_lunar_header_key(k)).count())
            .unwrap_or(0)
    }
}

/// Result of scanning one Lunar install for import.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LunarProfileScan {
    /// `<lunar_dir>/settings/game`.
    pub game_dir: PathBuf,
    /// True when `profile_manager.json` existed and parsed as a profile list.
    pub found: bool,
    /// Source-level error (missing, unreadable or corrupt manager); `profiles` is empty then.
    pub error: Option<String>,
    pub profiles: Vec<LunarProfileSource>,
}

impl LunarProfileScan {
    /// Profiles that read whole and can be imported.
    pub fn usable(&self) -> impl Iterator<Item = &LunarProfileSource> {
        self.profiles.iter().filter(|p| p.is_usable())
    }

    /// Profiles failed closed by a malformed file.
    pub fn failed(&self) -> usize {
        self.profiles.iter().filter(|p| !p.is_usable()).count()
    }
}

/// Read `profile_manager.json` and every listed profile folder under
/// `<lunar_dir>/settings/game`. Nothing is written. A missing or malformed manager is a
/// source-level `error`; a malformed profile file fails only that profile closed.
pub fn scan_lunar_profiles(lunar_dir: &Path) -> LunarProfileScan {
    let game_dir = lunar_game_dir(lunar_dir);
    let manager_path = game_dir.join("profile_manager.json");
    let mut scan = LunarProfileScan {
        game_dir: game_dir.clone(),
        ..LunarProfileScan::default()
    };
    let bytes = match std::fs::read(&manager_path) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            scan.error = Some(format!(
                "profile_manager.json not found at {}",
                manager_path.display()
            ));
            return scan;
        }
        Err(e) => {
            scan.error = Some(format!("could not read {}: {e}", manager_path.display()));
            return scan;
        }
    };
    let root: Value = match serde_json::from_slice(&bytes) {
        Ok(value) => value,
        Err(e) => {
            scan.error = Some(format!("{} is not valid JSON: {e}", manager_path.display()));
            return scan;
        }
    };
    let objects = match profile_manager_objects(&root) {
        Ok(objects) => objects,
        Err(e) => {
            scan.error = Some(format!("{}: {e}", manager_path.display()));
            return scan;
        }
    };
    scan.found = true;
    for object in objects.into_iter().take(MAX_LUNAR_PROFILES) {
        let Some((name, display_name)) = profile_object_name(&object) else {
            continue;
        };
        let mut source = LunarProfileSource {
            name,
            display_name,
            raw: object,
            ..LunarProfileSource::default()
        };
        if is_safe_profile_folder(&source.name) {
            let folder = game_dir.join(source.name.trim());
            if folder.is_dir() {
                read_lunar_profile_folder(&folder, &mut source);
                source.folder = Some(folder);
            }
        }
        scan.profiles.push(source);
    }
    scan
}

/// Read one profile folder into `source`, failing the profile closed on the first bad file.
/// Missing files are not errors; only regular files are read (symlinks are skipped).
fn read_lunar_profile_folder(folder: &Path, source: &mut LunarProfileSource) {
    for file in LUNAR_PROFILE_FILES {
        match read_lunar_object(&folder.join(file)) {
            Ok(Some(map)) => {
                source.settings.insert(file.to_string(), map);
            }
            Ok(None) => {}
            Err(e) => {
                source.error = Some(e);
                return;
            }
        }
    }
    let mods_dir = folder.join(LUNAR_MODS_DIR);
    let entries = match std::fs::read_dir(&mods_dir) {
        Ok(entries) => entries,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return,
        Err(e) => {
            source.error = Some(format!("{}: {e}", mods_dir.display()));
            return;
        }
    };
    let mut paths: Vec<PathBuf> = entries
        .flatten()
        .filter(|entry| entry.file_type().map(|kind| kind.is_file()).unwrap_or(false))
        .map(|entry| entry.path())
        .filter(|path| {
            path.extension()
                .and_then(|ext| ext.to_str())
                .map_or(false, |ext| ext.eq_ignore_ascii_case("json"))
        })
        .collect();
    paths.sort();
    if paths.len() > MAX_LUNAR_MOD_FILES {
        source.error = Some(format!(
            "{}: {} mod files exceeds the cap of {MAX_LUNAR_MOD_FILES}",
            mods_dir.display(),
            paths.len()
        ));
        return;
    }
    for path in paths {
        let Some(stem) = path.file_stem().and_then(|stem| stem.to_str()) else {
            continue;
        };
        if !is_safe_profile_folder(stem) {
            continue;
        }
        match read_lunar_object(&path) {
            Ok(Some(map)) => {
                source.mod_overrides.insert(stem.to_string(), map);
            }
            Ok(None) => {}
            Err(e) => {
                source.error = Some(e);
                return;
            }
        }
    }
}

/// Read one JSON object file: missing is `Ok(None)`, everything unusable is `Err`.
fn read_lunar_object(path: &Path) -> Result<Option<Map<String, Value>>, String> {
    let bytes = match std::fs::read(path) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(format!("{}: {e}", path.display())),
    };
    if bytes.len() > MAX_LUNAR_IMPORT_BYTES {
        return Err(format!(
            "{}: {} bytes exceeds the {MAX_LUNAR_IMPORT_BYTES} byte import cap",
            path.display(),
            bytes.len()
        ));
    }
    let value: Value = serde_json::from_slice(&bytes)
        .map_err(|e| format!("{} is not valid JSON ({e})", path.display()))?;
    match value {
        Value::Object(map) => Ok(Some(map)),
        _ => Err(format!("{} is not a JSON object", path.display())),
    }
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

    // --- profile import source ---------------------------------------------

    fn temp_root(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "ojbs-profile-import-{}-{tag}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn write_file(root: &Path, relative: &str, text: &str) {
        let path = root.join(relative);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    /// A synthetic Lunar install: three profiles, one with every settings file and a mod
    /// override, plus a non-JSON file that must be ignored.
    fn synthetic_lunar(root: &Path) -> PathBuf {
        let lunar = root.join("lunar");
        write_file(
            &lunar,
            "settings/game/profile_manager.json",
            r#"[
                {"name":"Default","displayName":"Default","default":true,"active":true,"shareCode":"abc"},
                {"name":"Arena PvP","displayName":"Arena PvP","iconName":"crossed-swords","futureKey":[1,2]},
                {"name":"UHC","displayName":"UHC"}
            ]"#,
        );
        write_file(
            &lunar,
            "settings/game/Default/general.json",
            r#"{"version":44,"coreVersion":4,"nametag":true}"#,
        );
        write_file(
            &lunar,
            "settings/game/Arena PvP/general.json",
            r#"{"version":44,"coreVersion":4,"nametag":false,"futureOption":{"value":7}}"#,
        );
        write_file(
            &lunar,
            "settings/game/Arena PvP/controls.json",
            r#"{"version":44,"coreVersion":4,"emoteWheelKeybind":"KEY_G","toggleChat":"KEY_H","toggleChatShift":false,"addWaypoint":"KEY_NONE"}"#,
        );
        write_file(
            &lunar,
            "settings/game/Arena PvP/performance.json",
            r#"{"version":44,"coreVersion":4,"renderRegions":true}"#,
        );
        write_file(
            &lunar,
            "settings/game/Arena PvP/mods.json",
            r#"{"version":44,"coreVersion":4,"FPS":{"enabled":true},"CPS":{"enabled":false},"junk":7}"#,
        );
        write_file(
            &lunar,
            "settings/game/Arena PvP/mods/FPS.json",
            r#"{"version":44,"coreVersion":4,"enabled":true,"options":{"scale":1.09}}"#,
        );
        write_file(&lunar, "settings/game/Arena PvP/mods/.monolithic-sha256", "deadbeef");
        lunar
    }

    #[test]
    fn scan_reads_manager_and_profile_folders() {
        let root = temp_root("scan");
        let lunar = synthetic_lunar(&root);
        let scan = scan_lunar_profiles(&lunar);
        assert!(scan.found);
        assert!(scan.error.is_none());
        assert_eq!(scan.profiles.len(), 3);
        assert_eq!(scan.usable().count(), 3);
        assert_eq!(scan.failed(), 0);

        let arena = &scan.profiles[1];
        assert_eq!(arena.name, "Arena PvP");
        assert_eq!(arena.display_name, "Arena PvP");
        assert_eq!(arena.raw["futureKey"][1], 2, "manager keys are kept verbatim");
        assert_eq!(arena.content_keys("general.json"), 2, "header keys excluded");
        assert_eq!(arena.content_keys("performance.json"), 1);
        assert_eq!(arena.mod_counts(), (1, 2), "header keys and non-objects excluded");
        let binds = arena.keybinds();
        assert_eq!(binds.get("emoteWheelKeybind").map(String::as_str), Some("KEY_G"));
        assert_eq!(binds.get("toggleChat").map(String::as_str), Some("KEY_H"));
        assert!(!binds.contains_key("addWaypoint"), "KEY_NONE is not a bind");
        assert!(!binds.contains_key("toggleChatShift"), "booleans are not binds");
        assert_eq!(arena.mod_overrides.len(), 1, "non-JSON files are ignored");
        assert_eq!(arena.mod_overrides["FPS"]["options"]["scale"], 1.09);
        assert_eq!(scan.profiles[0].settings["general.json"]["nametag"], true);
        assert!(scan.profiles[1].folder.is_some());
        assert!(scan.profiles[2].folder.is_none(), "a missing folder is not an error");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn scan_fails_closed_per_profile_and_reports_source_errors() {
        let root = temp_root("scan-bad");
        let lunar = synthetic_lunar(&root);
        write_file(&lunar, "settings/game/Arena PvP/general.json", "{ not json");
        write_file(&lunar, "settings/game/UHC/mods/PING.json", "nope");
        let scan = scan_lunar_profiles(&lunar);
        assert_eq!(scan.profiles.len(), 3, "every listed profile is reported");
        assert_eq!(scan.usable().count(), 1, "only Default survives");
        assert_eq!(scan.failed(), 2);
        assert!(scan.profiles[1].error.as_deref().unwrap().contains("not valid JSON"));
        assert!(scan.profiles[2].error.as_deref().unwrap().contains("PING.json"));

        // Missing and corrupt manager are source-level errors with no profiles.
        let absent = scan_lunar_profiles(&root.join("no-lunar"));
        assert!(!absent.found);
        assert!(absent.profiles.is_empty());
        assert!(absent.error.unwrap().contains("profile_manager.json not found"));
        assert!(!root.join("no-lunar").exists(), "scanning creates nothing");
        write_file(&lunar, "settings/game/profile_manager.json", "{ nope");
        let corrupt = scan_lunar_profiles(&lunar);
        assert!(!corrupt.found);
        assert!(corrupt.profiles.is_empty());
        assert!(corrupt.error.unwrap().contains("not valid JSON"));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn profile_manager_objects_accepts_both_roots() {
        let array = json!([{"name":"A"}, 7, {"name":"B"}]);
        assert_eq!(profile_manager_objects(&array).unwrap().len(), 2);
        let wrapped = json!({"profiles":[{"name":"W"}]});
        assert_eq!(profile_manager_objects(&wrapped).unwrap()[0]["name"], "W");
        assert!(profile_manager_objects(&json!({"nope":[]})).is_err());
        assert!(profile_manager_objects(&json!(42)).is_err());

        let display_only = json!({"displayName":"D"});
        assert_eq!(
            profile_object_name(display_only.as_object().unwrap()),
            Some(("D".to_string(), "D".to_string()))
        );
        assert_eq!(profile_object_name(&Map::new()), None);
        assert!(!is_safe_profile_folder("..\\escape"));
        assert!(is_safe_profile_folder("Arena PvP"));
        assert!(is_lunar_header_key("coreVersion"));
        assert!(!is_lunar_header_key("nametag"));
    }
}
