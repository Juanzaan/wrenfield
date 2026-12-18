//! Read-only Lunar profile view models for the Profiles tab (report §4.5).
//!
//! Reads `%USERPROFILE%\.lunarclient\settings\game\profile_manager.json` tolerantly and
//! summarizes each profile folder's `general.json`, `controls.json`, `performance.json`,
//! `mods.json` and `mods\*.json` override files. Nothing in this module ever writes to
//! `.lunarclient`; the only launcher-side effect of picking a profile is handled in `app.rs`
//! (`GuiConfig::profile_name`).

use std::fs;
use std::path::{Path, PathBuf};

use serde_json::{Map, Value};

/// `<lunar_dir>\settings\game\profile_manager.json`.
pub fn profile_manager_path(lunar_dir: &Path) -> PathBuf {
    game_settings_dir(lunar_dir).join("profile_manager.json")
}

/// `<lunar_dir>\settings\game` — parent of `profile_manager.json` and every profile folder.
pub fn game_settings_dir(lunar_dir: &Path) -> PathBuf {
    lunar_dir.join("settings").join("game")
}

/// One entry of Lunar's `profile_manager.json` array (report §3.3). Every key is optional on
/// read; `name` doubles as the on-disk folder name under `settings\game\`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ProfileEntry {
    pub name: String,
    pub display_name: String,
    pub default: bool,
    pub active: bool,
    pub icon_name: String,
    pub server: String,
}

impl ProfileEntry {
    /// Short status caption for list rows: `active · default`, `active`, `default` or `profile`.
    pub fn status_label(&self) -> String {
        match (self.active, self.default) {
            (true, true) => "active · default".to_string(),
            (true, false) => "active".to_string(),
            (false, true) => "default".to_string(),
            (false, false) => "profile".to_string(),
        }
    }
}

/// Read-only summary of one profile folder (report §4.5).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProfileSummary {
    pub entry: ProfileEntry,
    pub folder: PathBuf,
    pub has_general: bool,
    pub general_keys: usize,
    pub control_bindings: usize,
    pub performance_keys: usize,
    pub mods_enabled: usize,
    pub mods_total: usize,
    /// Files in `mods\*.json` that carry settings beyond the `version`/`coreVersion` header.
    pub mod_overrides: usize,
}

/// Result of loading the profile list for the Profiles tab.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ProfilesView {
    pub profiles: Vec<ProfileSummary>,
    /// True when `profile_manager.json` existed and parsed as a profile array.
    pub found: bool,
    pub path: Option<PathBuf>,
    pub error: Option<String>,
}

impl ProfilesView {
    /// Index of the profile flagged `active`, else the `default` one, else `0`.
    pub fn preferred_index(&self) -> Option<usize> {
        if self.profiles.is_empty() {
            return None;
        }
        self.profiles
            .iter()
            .position(|p| p.entry.active)
            .or_else(|| self.profiles.iter().position(|p| p.entry.default))
            .or(Some(0))
    }
}

fn is_header_key(key: &str) -> bool {
    key == "version" || key == "coreVersion"
}

/// Parse a `profile_manager.json` document tolerantly.
///
/// Accepts the observed top-level array of objects, and also an object wrapping the array in
/// `"profiles"`. Non-object items and entries without a usable name are skipped. Never fails on
/// missing keys or unknown fields.
pub fn parse_profile_manager(root: &Value) -> Result<Vec<ProfileEntry>, String> {
    let items = match root {
        Value::Array(items) => items,
        Value::Object(map) => match map.get("profiles") {
            Some(Value::Array(items)) => items,
            _ => return Err("expected an array of profiles".to_string()),
        },
        _ => return Err("expected an array of profiles".to_string()),
    };
    let mut entries = Vec::new();
    for item in items {
        let Some(obj) = item.as_object() else {
            continue;
        };
        let text = |key: &str| -> String {
            obj.get(key)
                .and_then(Value::as_str)
                .map(str::trim)
                .unwrap_or("")
                .to_string()
        };
        let flag = |key: &str| obj.get(key).and_then(Value::as_bool).unwrap_or(false);
        let raw_name = text("name");
        let raw_display = text("displayName");
        if raw_name.is_empty() && raw_display.is_empty() {
            continue;
        }
        let (name, display_name) = if raw_name.is_empty() {
            (raw_display.clone(), raw_display)
        } else if raw_display.is_empty() {
            (raw_name.clone(), raw_name)
        } else {
            (raw_name, raw_display)
        };
        let server = match obj.get("server") {
            Some(Value::String(s)) => s.trim().to_string(),
            Some(Value::Object(m)) => {
                let addr = m.get("address").and_then(Value::as_str).map(str::trim).unwrap_or("");
                let sname = m.get("name").and_then(Value::as_str).map(str::trim).unwrap_or("");
                if !addr.is_empty() {
                    addr.to_string()
                } else {
                    sname.to_string()
                }
            }
            _ => String::new(),
        };
        entries.push(ProfileEntry {
            name,
            display_name,
            default: flag("default"),
            active: flag("active"),
            icon_name: text("iconName"),
            server,
        });
    }
    Ok(entries)
}

fn load_object(path: &Path) -> Option<Map<String, Value>> {
    let bytes = fs::read(path).ok()?;
    let value: Value = serde_json::from_slice(&bytes).ok()?;
    value.as_object().cloned()
}

fn content_key_count(map: &Map<String, Value>) -> usize {
    map.keys().filter(|k| !is_header_key(k)).count()
}

/// True when a profile folder name is safe to join under `settings\game` for reading.
fn safe_folder_name(name: &str) -> bool {
    let trimmed = name.trim();
    !trimmed.is_empty()
        && trimmed != "."
        && trimmed != ".."
        && !trimmed.contains(['/', '\\', ':'])
}

/// Summarize one profile folder read-only.
pub fn summarize_profile(game_dir: &Path, entry: &ProfileEntry) -> ProfileSummary {
    let folder = if safe_folder_name(&entry.name) {
        game_dir.join(entry.name.trim())
    } else {
        game_dir.join("\u{0}invalid")
    };
    let readable = safe_folder_name(&entry.name) && folder.is_dir();

    let general = if readable {
        load_object(&folder.join("general.json"))
    } else {
        None
    };
    let has_general = general.is_some();
    let general_keys = general.as_ref().map(content_key_count).unwrap_or(0);

    let control_bindings = if readable {
        load_object(&folder.join("controls.json"))
            .as_ref()
            .map(content_key_count)
            .unwrap_or(0)
    } else {
        0
    };
    let performance_keys = if readable {
        load_object(&folder.join("performance.json"))
            .as_ref()
            .map(content_key_count)
            .unwrap_or(0)
    } else {
        0
    };

    let mut mods_enabled = 0usize;
    let mut mods_total = 0usize;
    if readable {
        if let Some(mods) = load_object(&folder.join("mods.json")) {
            for (key, value) in &mods {
                if is_header_key(key) || !value.is_object() {
                    continue;
                }
                mods_total += 1;
                if value.get("enabled").and_then(Value::as_bool) == Some(true) {
                    mods_enabled += 1;
                }
            }
        }
    }

    let mut mod_overrides = 0usize;
    if readable {
        if let Ok(entries) = fs::read_dir(folder.join("mods")) {
            for entry in entries.flatten() {
                let path = entry.path();
                if !path.is_file() {
                    continue;
                }
                let is_json = path
                    .extension()
                    .and_then(|e| e.to_str())
                    .map_or(false, |ext| ext.eq_ignore_ascii_case("json"));
                if !is_json {
                    continue;
                }
                if let Some(obj) = load_object(&path) {
                    if content_key_count(&obj) > 0 {
                        mod_overrides += 1;
                    }
                }
            }
        }
    }

    ProfileSummary {
        entry: entry.clone(),
        folder,
        has_general,
        general_keys,
        control_bindings,
        performance_keys,
        mods_enabled,
        mods_total,
        mod_overrides,
    }
}

/// Load and summarize every profile from `<lunar_dir>\settings\game\profile_manager.json`.
/// Missing or malformed files yield an empty view with `error` set; nothing is written.
pub fn load_profiles(lunar_dir: &Path) -> ProfilesView {
    let path = profile_manager_path(lunar_dir);
    let game_dir = game_settings_dir(lunar_dir);
    let bytes = match fs::read(&path) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return ProfilesView {
                profiles: Vec::new(),
                found: false,
                path: Some(path.clone()),
                error: Some(format!("profile_manager.json not found at {}", path.display())),
            };
        }
        Err(e) => {
            return ProfilesView {
                profiles: Vec::new(),
                found: false,
                path: Some(path.clone()),
                error: Some(format!("could not read {}: {e}", path.display())),
            };
        }
    };
    let root: Value = match serde_json::from_slice(&bytes) {
        Ok(value) => value,
        Err(e) => {
            return ProfilesView {
                profiles: Vec::new(),
                found: false,
                path: Some(path.clone()),
                error: Some(format!("{} is not valid JSON: {e}", path.display())),
            };
        }
    };
    match parse_profile_manager(&root) {
        Ok(entries) => {
            let profiles = entries
                .iter()
                .map(|entry| summarize_profile(&game_dir, entry))
                .collect();
            ProfilesView {
                profiles,
                found: true,
                path: Some(path),
                error: None,
            }
        }
        Err(e) => ProfilesView {
            profiles: Vec::new(),
            found: false,
            path: Some(path.clone()),
            error: Some(format!("{}: {e}", path.display())),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::sync::atomic::{AtomicU32, Ordering};

    static NEXT: AtomicU32 = AtomicU32::new(0);

    struct TempDir(PathBuf);

    impl TempDir {
        fn new(tag: &str) -> Self {
            let n = NEXT.fetch_add(1, Ordering::Relaxed);
            let dir = std::env::temp_dir().join(format!(
                "ojbs-gui-profiles-{}-{}-{}",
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

    #[test]
    fn parses_observed_profile_manager_array() {
        let root = json!([
            {"name":"Default","displayName":"Default","default":true,"active":true,"iconName":"","server":""},
            {"name":"Arena PvP","displayName":"Arena PvP","default":false,"active":false,"iconName":"crossed-swords","server":""},
            {"name":"UHC","displayName":"UHC","default":false,"active":false,"iconName":"apple","server":"mc.hypixel.net"}
        ]);
        let entries = parse_profile_manager(&root).unwrap();
        assert_eq!(entries.len(), 3);
        assert_eq!(entries[0].name, "Default");
        assert!(entries[0].default && entries[0].active);
        assert_eq!(entries[0].status_label(), "active · default");
        assert_eq!(entries[1].icon_name, "crossed-swords");
        assert_eq!(entries[1].status_label(), "profile");
        assert_eq!(entries[2].server, "mc.hypixel.net");
    }

    #[test]
    fn profile_parser_is_tolerant_of_missing_keys_and_junk_items() {
        let root = json!([
            "not-an-object",
            {"name": "OnlyName"},
            {"displayName": "Only Display", "default": true},
            {"name": "Typed", "displayName": 7, "active": "yes", "iconName": null, "server": {"address": "astralmc.cc"}, "extra": 1},
            {"name": "  ", "displayName": "  "}
        ]);
        let entries = parse_profile_manager(&root).unwrap();
        assert_eq!(entries.len(), 3);
        assert_eq!(entries[0].name, "OnlyName");
        assert_eq!(entries[0].display_name, "OnlyName");
        assert_eq!(entries[1].name, "Only Display");
        assert_eq!(entries[1].display_name, "Only Display");
        assert!(entries[1].default && !entries[1].active);
        assert_eq!(entries[1].status_label(), "default");
        let typed = &entries[2];
        assert_eq!(typed.display_name, "Typed");
        assert!(!typed.active, "non-boolean active is ignored");
        assert_eq!(typed.icon_name, "");
        assert_eq!(typed.server, "astralmc.cc");

        // Object wrapper with "profiles" is accepted; other roots produce an error.
        let wrapped = json!({"profiles": [{"name": "W"}]});
        assert_eq!(parse_profile_manager(&wrapped).unwrap()[0].name, "W");
        assert!(parse_profile_manager(&json!({"nope": []})).is_err());
        assert!(parse_profile_manager(&json!(42)).is_err());
        assert!(parse_profile_manager(&json!([{"other": true}])).unwrap().is_empty());
    }

    #[test]
    fn summary_counts_profile_files_and_overrides() {
        let tmp = TempDir::new("summary");
        let game = tmp.0.join("settings").join("game");
        let prof = game.join("Arena PvP");
        fs::create_dir_all(prof.join("mods")).unwrap();

        // general: 2 header keys + 3 content keys.
        fs::write(
            prof.join("general.json"),
            serde_json::to_vec(&json!({
                "version": 44, "coreVersion": 4,
                "nametag": true, "chatHeight": true, "backgroundColor": {"value": 1}
            }))
            .unwrap(),
        )
        .unwrap();
        fs::write(
            prof.join("controls.json"),
            serde_json::to_vec(&json!({"emoteWheelKeybind": "KEY_G", "toggleChat": "KEY_H"})).unwrap(),
        )
        .unwrap();
        fs::write(prof.join("performance.json"), b"{}").unwrap();
        fs::write(
            prof.join("mods.json"),
            serde_json::to_vec(&json!({
                "version": 44, "coreVersion": 4,
                "FPS": {"enabled": true, "options": {}},
                "CPS": {"enabled": true},
                "COORDS": {"enabled": false},
                "TOGGLE_SNEAK": {"options": {}},
                "weird": 7
            }))
            .unwrap(),
        )
        .unwrap();
        // mods/*.json: header-only does not count; real override counts; non-json ignored.
        fs::write(prof.join("mods").join("FPS.json"), br#"{"version":44,"coreVersion":4}"#).unwrap();
        fs::write(
            prof.join("mods").join("CPS.json"),
            br#"{"version":44,"coreVersion":4,"enabled":true,"options":{"scale":1.0}}"#,
        )
        .unwrap();
        fs::write(prof.join("mods").join(".monolithic-sha256"), b"deadbeef").unwrap();
        fs::write(prof.join("mods").join("broken.json"), b"{ not json").unwrap();

        let entry = ProfileEntry {
            name: "Arena PvP".to_string(),
            display_name: "Arena PvP".to_string(),
            ..Default::default()
        };
        let s = summarize_profile(&game, &entry);
        assert!(s.has_general);
        assert_eq!(s.general_keys, 3);
        assert_eq!(s.control_bindings, 2);
        assert_eq!(s.performance_keys, 0);
        assert_eq!(s.mods_enabled, 2);
        assert_eq!(s.mods_total, 4, "non-object values and header keys are excluded");
        assert_eq!(s.mod_overrides, 1);
        assert_eq!(s.folder, prof);

        // Missing folder / unsafe name -> all zeros, no panic.
        let missing = summarize_profile(&game, &ProfileEntry { name: "Nope".into(), ..Default::default() });
        assert!(!missing.has_general);
        assert_eq!((missing.mods_enabled, missing.mods_total, missing.mod_overrides), (0, 0, 0));
        let unsafe_name = summarize_profile(&game, &ProfileEntry { name: "..\\Default".into(), ..Default::default() });
        assert_eq!(unsafe_name.general_keys, 0);
    }

    #[test]
    fn load_profiles_reads_real_layout_without_writing() {
        let tmp = TempDir::new("load");
        let lunar = tmp.0.join("lunar");
        let game = game_settings_dir(&lunar);
        fs::create_dir_all(&game).unwrap();
        fs::create_dir_all(game.join("Default")).unwrap();
        fs::write(
            profile_manager_path(&lunar),
            serde_json::to_vec(&json!([
                {"name": "Default", "displayName": "Default", "default": true, "active": true},
                {"name": "UHC", "displayName": "UHC", "iconName": "apple"}
            ]))
            .unwrap(),
        )
        .unwrap();
        fs::write(game.join("Default").join("general.json"), br#"{"nametag":true}"#).unwrap();
        let before = fs::read(profile_manager_path(&lunar)).unwrap();
        let entries_before: Vec<_> = fs::read_dir(&game)
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();

        let view = load_profiles(&lunar);
        assert!(view.found);
        assert!(view.error.is_none());
        assert_eq!(view.profiles.len(), 2);
        assert_eq!(view.preferred_index(), Some(0));
        assert_eq!(view.profiles[0].general_keys, 1);
        assert_eq!(view.profiles[1].entry.icon_name, "apple");
        assert_eq!(view.profiles[1].general_keys, 0);
        // Nothing was created or modified under the Lunar fixture.
        assert_eq!(fs::read(profile_manager_path(&lunar)).unwrap(), before);
        let entries_after: Vec<_> = fs::read_dir(&game)
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        assert_eq!(entries_before.len(), entries_after.len());

        // Missing file: found=false, error set, directory untouched.
        let absent = load_profiles(&tmp.0.join("no-lunar"));
        assert!(!absent.found);
        assert!(absent.profiles.is_empty());
        assert!(absent.error.unwrap().contains("profile_manager.json not found"));
        assert!(!tmp.0.join("no-lunar").exists());

        // Corrupt file: found=false, error set, file left alone.
        fs::write(profile_manager_path(&lunar), b"{ nope").unwrap();
        let corrupt = load_profiles(&lunar);
        assert!(!corrupt.found);
        assert!(corrupt.error.unwrap().contains("not valid JSON"));
        assert_eq!(fs::read(profile_manager_path(&lunar)).unwrap(), b"{ nope");
    }
}
