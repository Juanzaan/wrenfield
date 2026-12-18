//! Lunar profile view models and write management for the Profiles tab (report §4.5).
//!
//! Reads `%USERPROFILE%\.lunarclient\settings\game\profile_manager.json` tolerantly and
//! summarizes each profile folder's `general.json`, `controls.json`, `performance.json`,
//! `mods.json` and `mods\*.json` override files. [`load_profiles`] and [`summarize_profile`]
//! stay read-only; [`ProfileStore`] adds explicit create / rename / duplicate / delete /
//! settings-edit actions that mirror Lunar's game-side profile manager (8-profile cap,
//! built-in `Default` protected, new profiles cloned from the active one). Every write is
//! atomic (temp file + rename) and keeps the previous file as `<file>.ojbs.bak`; deleted
//! profile folders are moved to `settings\game\.ojbs-backups\` rather than erased.
//!
//! The only launcher-side effect of *picking* a profile is handled in `app.rs`
//! (`GuiConfig::profile_name`).

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::{Map, Value};

use super::config::atomic_write;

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
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ProfileEntry {
    pub name: String,
    pub display_name: String,
    pub default: bool,
    pub active: bool,
    pub icon_name: String,
    pub server: String,
    /// The object as read from disk, so unknown Lunar keys (`shareCode`, `shareHash`, ...)
    /// survive a rewrite by [`ProfileStore`].
    pub raw: Map<String, Value>,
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

    /// JSON object for `profile_manager.json`: known keys patched over the raw object.
    pub fn to_json(&self) -> Value {
        let mut map = self.raw.clone();
        map.insert("name".to_string(), Value::String(self.name.clone()));
        map.insert("displayName".to_string(), Value::String(self.display_name.clone()));
        map.insert("default".to_string(), Value::Bool(self.default));
        map.insert("active".to_string(), Value::Bool(self.active));
        map.insert("iconName".to_string(), Value::String(self.icon_name.clone()));
        map.insert("server".to_string(), Value::String(self.server.clone()));
        Value::Object(map)
    }
}

/// Read-only summary of one profile folder (report §4.5).
#[derive(Debug, Clone, PartialEq)]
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
#[derive(Debug, Clone, PartialEq, Default)]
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
            raw: obj.clone(),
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

/// True when a profile folder name is safe to join under `settings\game`.
fn safe_folder_name(name: &str) -> bool {
    let trimmed = name.trim();
    !trimmed.is_empty()
        && trimmed != "."
        && trimmed != ".."
        && !trimmed.contains(['/', '\\', ':', '\0'])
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

// ---------------------------------------------------------------------------
// Write management (create / rename / duplicate / delete / settings)
// ---------------------------------------------------------------------------

/// Lunar's profile rail is capped at 8 profiles (research 42 §5, 08, 35).
pub const MAX_PROFILES: usize = 8;
/// Longest profile name accepted; `name` doubles as the folder name under `settings\game`.
pub const MAX_PROFILE_NAME_CHARS: usize = 32;
/// Longest setting key accepted when editing a profile file.
pub const MAX_SETTING_KEY_CHARS: usize = 128;
/// The built-in profile Lunar always ships and falls back to.
pub const DEFAULT_PROFILE_NAME: &str = "Default";
/// One-level backup kept next to every file this module rewrites.
pub const BACKUP_SUFFIX: &str = ".ojbs.bak";
/// Deleted profile folders are moved here instead of being erased.
pub const BACKUP_DIR: &str = ".ojbs-backups";
/// Profile files this module edits. `version` / `coreVersion` headers live in these files but
/// are never edited here (see [`ProfileStore::set_setting`]).
pub const PROFILE_SETTING_FILES: [&str; 4] =
    ["general.json", "controls.json", "performance.json", "mods.json"];

/// True for the built-in profile: the `default` flag or the `Default` folder name itself.
/// This is the one profile [`ProfileStore`] refuses to delete or rename.
pub fn is_protected_entry(entry: &ProfileEntry) -> bool {
    entry.default || entry.name.eq_ignore_ascii_case(DEFAULT_PROFILE_NAME)
}

/// Validate a profile name before it is used as a folder name.
///
/// Rejects empty/whitespace names, control characters, Windows path separators and reserved
/// characters, `.`/`..`, trailing dots or spaces (Windows silently strips them) and reserved
/// device names (`CON`, `NUL`, `COM1`, ...). Returns the trimmed name.
pub fn validate_profile_name(name: &str) -> Result<String, String> {
    let name = name.trim();
    if name.is_empty() {
        return Err("Profile name is required.".to_string());
    }
    if name.chars().count() > MAX_PROFILE_NAME_CHARS {
        return Err(format!(
            "Profile name must be at most {MAX_PROFILE_NAME_CHARS} characters."
        ));
    }
    if name.chars().any(char::is_control) {
        return Err("Profile name cannot contain control characters.".to_string());
    }
    if name.chars().any(|c| matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|')) {
        return Err("Profile name cannot contain any of / \\ : * ? \" < > |.".to_string());
    }
    if name == "." || name == ".." {
        return Err("Profile name cannot be . or ..".to_string());
    }
    if name.ends_with('.') || name.ends_with(' ') {
        return Err("Profile name cannot end with a dot or a space.".to_string());
    }
    let stem = name.split('.').next().unwrap_or(name).trim().to_ascii_uppercase();
    let reserved = matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || (stem.len() == 4
            && (stem.starts_with("COM") || stem.starts_with("LPT"))
            && stem.as_bytes()[3].is_ascii_digit()
            && stem.as_bytes()[3] != b'0');
    if reserved {
        return Err(format!("Profile name \"{name}\" is reserved by Windows."));
    }
    Ok(name.to_string())
}

/// `<file>.ojbs.bak` next to `path`.
pub fn backup_path(path: &Path) -> PathBuf {
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "file".to_string());
    path.with_file_name(format!("{name}{BACKUP_SUFFIX}"))
}

/// Copy `path` to its one-level backup before it is rewritten (no-op when it does not exist).
fn backup_existing(path: &Path) -> Result<Option<PathBuf>, String> {
    if !path.is_file() {
        return Ok(None);
    }
    let backup = backup_path(path);
    fs::copy(path, &backup)
        .map_err(|e| format!("back up {} -> {}: {e}", path.display(), backup.display()))?;
    Ok(Some(backup))
}

fn unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Recursive copy that skips symlinks (a profile folder must not pull in targets outside it).
fn copy_tree(src: &Path, dst: &Path, depth: usize) -> Result<(), String> {
    if depth > 16 {
        return Err(format!("profile folder is nested too deeply: {}", src.display()));
    }
    fs::create_dir_all(dst).map_err(|e| format!("create {}: {e}", dst.display()))?;
    let entries = fs::read_dir(src).map_err(|e| format!("read {}: {e}", src.display()))?;
    for entry in entries {
        let entry = entry.map_err(|e| format!("read {}: {e}", src.display()))?;
        let kind = entry
            .file_type()
            .map_err(|e| format!("inspect {}: {e}", entry.path().display()))?;
        let target = dst.join(entry.file_name());
        if kind.is_symlink() {
            continue;
        }
        if kind.is_dir() {
            copy_tree(&entry.path(), &target, depth + 1)?;
        } else if kind.is_file() {
            fs::copy(entry.path(), &target)
                .map_err(|e| format!("copy {} -> {}: {e}", entry.path().display(), target.display()))?;
        }
    }
    Ok(())
}

/// Copy `src` into `dst` through a temp folder, then rename so a half-copy never appears as a
/// profile. `dst` must not exist.
fn copy_profile_dir(src: &Path, dst: &Path) -> Result<(), String> {
    if dst.exists() {
        return Err(format!("{} already exists.", dst.display()));
    }
    let name = dst
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "profile".to_string());
    let tmp = dst.with_file_name(format!("{name}.ojbs-tmp"));
    if tmp.exists() {
        fs::remove_dir_all(&tmp).map_err(|e| format!("remove {}: {e}", tmp.display()))?;
    }
    if let Err(e) = copy_tree(src, &tmp, 0) {
        let _ = fs::remove_dir_all(&tmp);
        return Err(e);
    }
    fs::rename(&tmp, dst).map_err(|e| {
        let _ = fs::remove_dir_all(&tmp);
        format!("rename {} -> {}: {e}", tmp.display(), dst.display())
    })
}

fn load_settings_object(path: &Path) -> Result<Map<String, Value>, String> {
    match fs::read(path) {
        Ok(bytes) => match serde_json::from_slice::<Value>(&bytes) {
            Ok(Value::Object(map)) => Ok(map),
            Ok(_) => Err(format!("{} is not a JSON object.", path.display())),
            Err(e) => Err(format!("{} is not valid JSON ({e}); not overwriting it.", path.display())),
        },
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Map::new()),
        Err(e) => Err(format!("could not read {}: {e}", path.display())),
    }
}

fn write_settings_object(path: &Path, map: &Map<String, Value>) -> Result<(), String> {
    let mut bytes = serde_json::to_vec_pretty(map)
        .map_err(|e| format!("serialize {}: {e}", path.display()))?;
    bytes.push(b'\n');
    backup_existing(path)?;
    atomic_write(path, &bytes)
}

/// A writable view of Lunar's game-side profile store.
///
/// Every mutation updates `profile_manager.json` atomically (previous file kept as
/// `profile_manager.json.ojbs.bak`) and the matching profile folder. `Default` is protected:
/// [`Self::delete`] and [`Self::rename`] refuse it. Creating/duplicating a profile clones the
/// source folder (the active profile by default), and [`MAX_PROFILES`] is enforced.
///
/// This is purely a file-layer type: the Profiles tab in `app.rs` still has to call it (see the
/// wiring note at the bottom of this file).
#[derive(Debug, Clone)]
pub struct ProfileStore {
    game_dir: PathBuf,
    manager_path: PathBuf,
    entries: Vec<ProfileEntry>,
}

impl ProfileStore {
    /// Load the manager from `<lunar_dir>\settings\game`. A missing file yields a store with
    /// the built-in `Default` entry in memory; nothing is written until a mutation runs. A
    /// corrupt file is an error (it is never silently replaced).
    pub fn open(lunar_dir: &Path) -> Result<Self, String> {
        let game_dir = game_settings_dir(lunar_dir);
        let manager_path = profile_manager_path(lunar_dir);
        let entries = match fs::read(&manager_path) {
            Ok(bytes) => {
                let root: Value = serde_json::from_slice(&bytes).map_err(|e| {
                    format!("{} is not valid JSON ({e}); not overwriting it.", manager_path.display())
                })?;
                let mut entries = parse_profile_manager(&root)?;
                if entries.is_empty() {
                    entries.push(default_entry());
                }
                normalize_entries(&mut entries);
                entries
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => vec![default_entry()],
            Err(e) => return Err(format!("could not read {}: {e}", manager_path.display())),
        };
        Ok(Self { game_dir, manager_path, entries })
    }

    pub fn entries(&self) -> &[ProfileEntry] {
        &self.entries
    }

    pub fn game_dir(&self) -> &Path {
        &self.game_dir
    }

    pub fn manager_path(&self) -> &Path {
        &self.manager_path
    }

    /// Summaries for the Profiles tab, shaped like [`load_profiles`].
    pub fn view(&self) -> ProfilesView {
        ProfilesView {
            profiles: self
                .entries
                .iter()
                .map(|entry| summarize_profile(&self.game_dir, entry))
                .collect(),
            found: self.manager_path.is_file(),
            path: Some(self.manager_path.clone()),
            error: None,
        }
    }

    /// True when the entry at `index` is the protected built-in profile.
    pub fn is_protected(&self, index: usize) -> bool {
        self.entries.get(index).map_or(false, is_protected_entry)
    }

    /// Folder for the entry at `index`.
    pub fn folder_at(&self, index: usize) -> Result<PathBuf, String> {
        let entry = self
            .entries
            .get(index)
            .ok_or_else(|| "profile index out of range.".to_string())?;
        self.entry_folder(entry)
    }

    /// Folder for one entry, refusing a name that could escape `settings\game`.
    fn entry_folder(&self, entry: &ProfileEntry) -> Result<PathBuf, String> {
        if !safe_folder_name(&entry.name) {
            return Err(format!(
                "Profile \"{}\" has an unsafe folder name; fix profile_manager.json first.",
                entry.name
            ));
        }
        Ok(self.game_dir.join(entry.name.trim()))
    }

    fn ensure_room(&self) -> Result<(), String> {
        if self.entries.len() >= MAX_PROFILES {
            return Err(format!(
                "Lunar keeps at most {MAX_PROFILES} profiles; delete one first."
            ));
        }
        Ok(())
    }

    fn name_taken(&self, name: &str, ignore: Option<usize>) -> bool {
        self.entries.iter().enumerate().any(|(i, entry)| {
            Some(i) != ignore && entry.name.eq_ignore_ascii_case(name.trim())
        })
    }

    fn checked_new_name(&self, name: &str, ignore: Option<usize>) -> Result<String, String> {
        let name = validate_profile_name(name)?;
        if name.eq_ignore_ascii_case(DEFAULT_PROFILE_NAME) {
            return Err(format!(
                "\"{DEFAULT_PROFILE_NAME}\" is reserved for the built-in profile."
            ));
        }
        if self.name_taken(&name, ignore) {
            return Err(format!("A profile named \"{name}\" already exists."));
        }
        Ok(name)
    }

    /// Base name with a free `N` suffix, truncated to the name limit.
    fn unique_name(&self, base: &str) -> String {
        let stem: String = base
            .trim()
            .chars()
            .take(MAX_PROFILE_NAME_CHARS.saturating_sub(4))
            .collect();
        let stem = stem.trim_end().to_string();
        if !stem.is_empty() && !self.name_taken(&stem, None) {
            return stem;
        }
        for n in 2..=(MAX_PROFILES + 2) {
            let candidate = format!("{stem} {n}");
            if !self.name_taken(&candidate, None) {
                return candidate;
            }
        }
        format!("{stem} 99")
    }

    /// Write `profile_manager.json` atomically after backing the previous file up.
    fn save(&self) -> Result<(), String> {
        let values: Vec<Value> = self.entries.iter().map(ProfileEntry::to_json).collect();
        let mut bytes = serde_json::to_vec_pretty(&values)
            .map_err(|e| format!("serialize profiles: {e}"))?;
        bytes.push(b'\n');
        backup_existing(&self.manager_path)?;
        atomic_write(&self.manager_path, &bytes)
    }

    fn backup_dir(&self) -> PathBuf {
        self.game_dir.join(BACKUP_DIR)
    }

    fn unique_backup_path(&self, name: &str) -> PathBuf {
        let stamp = unix_secs();
        let base = format!("{}-{stamp}", name.trim());
        let mut path = self.backup_dir().join(&base);
        let mut n = 2;
        while path.exists() {
            path = self.backup_dir().join(format!("{base}-{n}"));
            n += 1;
        }
        path
    }

    /// Create a profile, cloning `clone_from` (default: the active profile, else `Default`,
    /// else the first). Returns the new index.
    pub fn create(&mut self, display_name: &str, clone_from: Option<usize>) -> Result<usize, String> {
        self.ensure_room()?;
        let name = self.checked_new_name(display_name, None)?;
        let source = clone_from
            .filter(|i| *i < self.entries.len())
            .or_else(|| self.entries.iter().position(|e| e.active))
            .or_else(|| self.entries.iter().position(|e| e.default))
            .unwrap_or(0);
        let dst = self.game_dir.join(&name);
        if dst.exists() {
            return Err(format!("{} already exists.", dst.display()));
        }
        match self.entries.get(source).and_then(|e| self.entry_folder(e).ok()) {
            Some(src) if src.is_dir() => copy_profile_dir(&src, &dst)?,
            _ => fs::create_dir_all(&dst).map_err(|e| format!("create {}: {e}", dst.display()))?,
        }
        let raw = self
            .entries
            .get(source)
            .map(|e| raw_for_copy(&e.raw))
            .unwrap_or_default();
        self.entries.push(ProfileEntry {
            name: name.clone(),
            display_name: name,
            default: false,
            active: false,
            icon_name: String::new(),
            server: String::new(),
            raw,
        });
        if let Err(e) = self.save() {
            self.entries.pop();
            let _ = fs::remove_dir_all(&dst);
            return Err(e);
        }
        Ok(self.entries.len() - 1)
    }

    /// Clone the profile at `index` right after it. Returns the new index.
    pub fn duplicate(&mut self, index: usize) -> Result<usize, String> {
        self.ensure_room()?;
        let source = self
            .entries
            .get(index)
            .cloned()
            .ok_or_else(|| "profile index out of range.".to_string())?;
        let name = self.unique_name(&format!("{} copy", source.display_name));
        let name = self.checked_new_name(&name, None)?;
        let src_dir = self.entry_folder(&source)?;
        let dst = self.game_dir.join(&name);
        if src_dir.is_dir() {
            copy_profile_dir(&src_dir, &dst)?;
        } else {
            fs::create_dir_all(&dst).map_err(|e| format!("create {}: {e}", dst.display()))?;
        }
        let mut entry = source;
        entry.name = name.clone();
        entry.display_name = name;
        entry.default = false;
        entry.active = false;
        entry.raw = raw_for_copy(&entry.raw);
        let at = index + 1;
        self.entries.insert(at, entry);
        if let Err(e) = self.save() {
            self.entries.remove(at);
            let _ = fs::remove_dir_all(&dst);
            return Err(e);
        }
        Ok(at)
    }

    /// Rename the profile at `index` (display name and folder). Refuses the protected profile.
    pub fn rename(&mut self, index: usize, new_name: &str) -> Result<(), String> {
        let old = self
            .entries
            .get(index)
            .cloned()
            .ok_or_else(|| "profile index out of range.".to_string())?;
        if is_protected_entry(&old) {
            return Err(format!("The built-in {DEFAULT_PROFILE_NAME} profile cannot be renamed."));
        }
        let name = self.checked_new_name(new_name, Some(index))?;
        if name == old.name {
            return Ok(());
        }
        let old_dir = self.entry_folder(&old)?;
        let new_dir = self.game_dir.join(&name);
        if new_dir.exists() {
            return Err(format!("{} already exists.", new_dir.display()));
        }
        let moved = if old_dir.is_dir() {
            fs::rename(&old_dir, &new_dir)
                .map_err(|e| format!("rename {} -> {}: {e}", old_dir.display(), new_dir.display()))?;
            true
        } else {
            false
        };
        self.entries[index].name = name.clone();
        self.entries[index].display_name = name;
        if let Err(e) = self.save() {
            self.entries[index] = old;
            if moved {
                let _ = fs::rename(&new_dir, &old_dir);
            }
            return Err(e);
        }
        Ok(())
    }

    /// Delete the profile at `index`, moving its folder into `.ojbs-backups`. Refuses the
    /// protected profile and the last remaining one. Reassigns `active` when needed.
    /// Returns the backup folder when one was made.
    pub fn delete(&mut self, index: usize) -> Result<Option<PathBuf>, String> {
        let before = self.entries.clone();
        let entry = self
            .entries
            .get(index)
            .cloned()
            .ok_or_else(|| "profile index out of range.".to_string())?;
        if is_protected_entry(&entry) {
            return Err(format!("The built-in {DEFAULT_PROFILE_NAME} profile cannot be deleted."));
        }
        if self.entries.len() <= 1 {
            return Err("At least one profile must remain.".to_string());
        }
        let folder = self.entry_folder(&entry)?;
        let backup = if folder.is_dir() {
            let target = self.unique_backup_path(&entry.name);
            fs::create_dir_all(self.backup_dir())
                .map_err(|e| format!("create {}: {e}", self.backup_dir().display()))?;
            fs::rename(&folder, &target)
                .map_err(|e| format!("move {} -> {}: {e}", folder.display(), target.display()))?;
            Some(target)
        } else {
            None
        };
        self.entries.remove(index);
        if entry.active {
            if let Some(fallback) = self
                .entries
                .iter()
                .position(|e| e.default)
                .or_else(|| self.entries.iter().position(|e| e.name.eq_ignore_ascii_case(DEFAULT_PROFILE_NAME)))
                .or(Some(0))
            {
                for (i, e) in self.entries.iter_mut().enumerate() {
                    e.active = i == fallback;
                }
            }
        }
        if let Err(e) = self.save() {
            self.entries = before;
            if let Some(target) = &backup {
                let _ = fs::rename(target, &folder);
            }
            return Err(e);
        }
        Ok(backup)
    }

    /// Make the profile at `index` the active one (exactly one `active: true`).
    pub fn set_active(&mut self, index: usize) -> Result<(), String> {
        if index >= self.entries.len() {
            return Err("profile index out of range.".to_string());
        }
        let before = self.entries.clone();
        for (i, entry) in self.entries.iter_mut().enumerate() {
            entry.active = i == index;
        }
        if let Err(e) = self.save() {
            self.entries = before;
            return Err(e);
        }
        Ok(())
    }

    /// Edit the icon slug / bound server of a profile.
    pub fn set_meta(&mut self, index: usize, icon_name: &str, server: &str) -> Result<(), String> {
        if index >= self.entries.len() {
            return Err("profile index out of range.".to_string());
        }
        let icon = icon_name.trim();
        let server = server.trim();
        if icon.chars().count() > 48 {
            return Err("Profile icon name must be at most 48 characters.".to_string());
        }
        if server.chars().count() > 128 {
            return Err("Profile server must be at most 128 characters.".to_string());
        }
        if icon.chars().chain(server.chars()).any(char::is_control) {
            return Err("Profile icon/server cannot contain control characters.".to_string());
        }
        let before = self.entries[index].clone();
        self.entries[index].icon_name = icon.to_string();
        self.entries[index].server = server.to_string();
        if let Err(e) = self.save() {
            self.entries[index] = before;
            return Err(e);
        }
        Ok(())
    }

    fn setting_path(&self, index: usize, file: &str) -> Result<(PathBuf, &'static str), String> {
        let file = validate_profile_file(file)?;
        let folder = self.folder_at(index)?;
        Ok((folder.join(file), file))
    }

    /// Read one setting from a profile file (`None` when the file or key is absent).
    pub fn setting(&self, index: usize, file: &str, key: &str) -> Result<Option<Value>, String> {
        let (path, _) = self.setting_path(index, file)?;
        let key = validate_setting_key(key)?;
        let map = load_settings_object(&path)?;
        Ok(map.get(&key).cloned())
    }

    /// Set one key in `general.json` / `controls.json` / `performance.json` / `mods.json`.
    /// The file is backed up and rewritten atomically. A corrupt file is an error, never
    /// overwritten.
    pub fn set_setting(
        &self,
        index: usize,
        file: &str,
        key: &str,
        value: Value,
    ) -> Result<(), String> {
        let (path, _) = self.setting_path(index, file)?;
        let folder = self.folder_at(index)?;
        if !folder.is_dir() {
            fs::create_dir_all(&folder)
                .map_err(|e| format!("create {}: {e}", folder.display()))?;
        }
        let key = validate_setting_key(key)?;
        let mut map = load_settings_object(&path)?;
        map.insert(key, value);
        write_settings_object(&path, &map)
    }

    /// Remove one key from a profile file. Returns false when it was not there.
    pub fn remove_setting(&self, index: usize, file: &str, key: &str) -> Result<bool, String> {
        let (path, _) = self.setting_path(index, file)?;
        let key = validate_setting_key(key)?;
        let mut map = load_settings_object(&path)?;
        if map.remove(&key).is_none() {
            return Ok(false);
        }
        write_settings_object(&path, &map)?;
        Ok(true)
    }
}

/// Supported profile file, canonical spelling.
pub fn validate_profile_file(file: &str) -> Result<&'static str, String> {
    let trimmed = file.trim();
    PROFILE_SETTING_FILES
        .iter()
        .copied()
        .find(|known| known.eq_ignore_ascii_case(trimmed))
        .ok_or_else(|| {
            format!(
                "Unsupported profile file \"{file}\" (expected one of {}).",
                PROFILE_SETTING_FILES.join(", ")
            )
        })
}

fn validate_setting_key(key: &str) -> Result<String, String> {
    let key = key.trim();
    if key.is_empty() {
        return Err("Setting key is required.".to_string());
    }
    if key.chars().count() > MAX_SETTING_KEY_CHARS {
        return Err(format!(
            "Setting key must be at most {MAX_SETTING_KEY_CHARS} characters."
        ));
    }
    if key.chars().any(char::is_control) {
        return Err("Setting key cannot contain control characters.".to_string());
    }
    if is_header_key(key) {
        return Err(format!(
            "\"{key}\" is a Lunar schema header, not a user setting."
        ));
    }
    Ok(key.to_string())
}

/// Raw object for a copied profile: unknown keys are kept, but share identity is not.
fn raw_for_copy(raw: &Map<String, Value>) -> Map<String, Value> {
    let mut map = raw.clone();
    map.remove("shareCode");
    map.remove("shareHash");
    map
}

fn default_entry() -> ProfileEntry {
    ProfileEntry {
        name: DEFAULT_PROFILE_NAME.to_string(),
        display_name: DEFAULT_PROFILE_NAME.to_string(),
        default: true,
        active: true,
        icon_name: String::new(),
        server: String::new(),
        raw: Map::new(),
    }
}

/// Keep exactly one `default` marker (the `Default` entry wins) and at most one `active`.
fn normalize_entries(entries: &mut [ProfileEntry]) {
    if !entries.iter().any(|e| e.default) {
        let at = entries
            .iter()
            .position(|e| e.name.eq_ignore_ascii_case(DEFAULT_PROFILE_NAME))
            .unwrap_or(0);
        entries[at].default = true;
    }
    let mut seen_active = false;
    for entry in entries.iter_mut() {
        if entry.active {
            if seen_active {
                entry.active = false;
            }
            seen_active = true;
        }
    }
}

// Wiring note for `app.rs` (owned by the parent session, not edited here):
// - keep `profiles: Vec<ProfileSummary>` fed by `reload_profiles`, but hold a
//   `ProfileStore` so the new actions can run;
// - add `Action::CreateProfile / DuplicateProfile(idx) / RenameProfile(idx) / DeleteProfile(idx) /
//   SetProfileIcon(idx) / EditProfileSetting(idx, file, key)` and dispatch each to the matching
//   `ProfileStore` method, then `reload_profiles()` on success;
// - render the new buttons in `paint_profiles` and surface `Err(String)` in the status line;
// - the detail card's "profile_manager.json (read-only)" caption and the module doc in
//   `gui/mod.rs` are now stale.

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

    /// A Lunar fixture with `Default` (active) + `Arena PvP`, each with one general.json.
    fn profile_fixture(tag: &str) -> (TempDir, PathBuf, ProfileStore) {
        let tmp = TempDir::new(tag);
        let lunar = tmp.0.join("lunar");
        let game = game_settings_dir(&lunar);
        fs::create_dir_all(game.join("Default")).unwrap();
        fs::create_dir_all(game.join("Arena PvP")).unwrap();
        fs::write(game.join("Default").join("general.json"), br#"{"nametag":true}"#).unwrap();
        fs::write(game.join("Arena PvP").join("performance.json"), b"{}").unwrap();
        fs::write(
            profile_manager_path(&lunar),
            serde_json::to_vec(&json!([
                {"name":"Default","displayName":"Default","default":true,"active":true,"iconName":"","server":""},
                {"name":"Arena PvP","displayName":"Arena PvP","default":false,"active":false,"iconName":"crossed-swords","server":""}
            ]))
            .unwrap(),
        )
        .unwrap();
        let store = ProfileStore::open(&lunar).unwrap();
        (tmp, lunar, store)
    }

    fn manager_on_disk(lunar: &Path) -> Vec<Value> {
        let root: Value = serde_json::from_slice(&fs::read(profile_manager_path(lunar)).unwrap()).unwrap();
        root.as_array().unwrap().clone()
    }

    #[test]
    fn create_clones_a_profile_and_enforces_the_cap() {
        let (tmp, lunar, mut store) = profile_fixture("create");
        let game = game_settings_dir(&lunar);
        let first = fs::read(profile_manager_path(&lunar)).unwrap();

        let index = store.create("PvP", None).unwrap();
        assert_eq!(index, 2);
        assert_eq!(store.entries()[2].display_name, "PvP");
        // Cloned the active (Default) folder, header file included.
        assert_eq!(
            fs::read(game.join("PvP").join("general.json")).unwrap(),
            br#"{"nametag":true}"#
        );
        assert_eq!(manager_on_disk(&lunar).len(), 3);
        assert_eq!(fs::read(backup_path(&profile_manager_path(&lunar))).unwrap(), first);

        // Explicit clone source and duplicate-name rejection.
        let clone = store.create("From Arena", Some(1)).unwrap();
        assert!(game.join("From Arena").join("performance.json").is_file());
        assert_eq!(clone, 3);
        let err = store.create("pvp", None).unwrap_err();
        assert!(err.contains("already exists"), "{err}");

        // Fill to the 8-profile cap.
        while store.entries().len() < MAX_PROFILES {
            let name = format!("P{}", store.entries().len());
            store.create(&name, None).unwrap();
        }
        let err = store.create("Overflow", None).unwrap_err();
        assert!(err.contains("at most 8"), "{err}");
        assert_eq!(manager_on_disk(&lunar).len(), MAX_PROFILES);
        drop(tmp);
    }

    #[test]
    fn duplicate_rename_settings_and_active_pointer() {
        let (tmp, lunar, mut store) = profile_fixture("dup");
        let game = game_settings_dir(&lunar);

        let dup = store.duplicate(1).unwrap();
        assert_eq!(dup, 2, "duplicate lands right after the source");
        assert!(game.join("Arena PvP copy").is_dir());
        assert!(!store.entries()[2].default, "a copy is never the default");
        assert!(!store.entries()[2].active, "a copy is never active");

        store.rename(2, "My PvP").unwrap();
        assert!(!game.join("Arena PvP copy").exists());
        assert!(game.join("My PvP").is_dir());
        assert_eq!(store.entries()[2].name, "My PvP");

        store.set_setting(2, "general.json", "nametag", json!(true)).unwrap();
        store.set_setting(2, "general.json", "nametag", json!(false)).unwrap();
        assert_eq!(
            store.setting(2, "general.json", "nametag").unwrap(),
            Some(json!(false))
        );
        let backup: Value =
            serde_json::from_slice(&fs::read(game.join("My PvP").join("general.json.ojbs.bak")).unwrap())
                .unwrap();
        assert_eq!(backup["nametag"], json!(true), "backup holds the previous file");
        assert!(store.remove_setting(2, "general.json", "nametag").unwrap());
        assert!(!store.remove_setting(2, "general.json", "nametag").unwrap());

        store.set_active(2).unwrap();
        assert_eq!(
            store.entries().iter().filter(|e| e.active).count(),
            1,
            "exactly one active profile"
        );
        assert!(store.entries()[2].active);
        assert!(!store.entries()[0].active);
        store.set_meta(2, "apple", "mc.hypixel.net").unwrap();
        assert_eq!(store.entries()[2].icon_name, "apple");
        assert_eq!(manager_on_disk(&lunar)[2]["server"], "mc.hypixel.net");
        drop(tmp);
    }

    #[test]
    fn default_profile_is_protected() {
        let (tmp, lunar, mut store) = profile_fixture("protect");
        let err = store.delete(0).unwrap_err();
        assert!(err.contains("Default"), "{err}");
        let err = store.rename(0, "NotDefault").unwrap_err();
        assert!(err.contains("Default"), "{err}");
        assert!(store.is_protected(0));
        assert!(!store.is_protected(1));
        assert!(game_settings_dir(&lunar).join("Default").is_dir());

        // Protection follows the name even if the `default` flag is missing on disk.
        fs::write(
            profile_manager_path(&lunar),
            br#"[{"name":"Default","displayName":"Default"},{"name":"Second","displayName":"Second"}]"#,
        )
        .unwrap();
        let mut store = ProfileStore::open(&lunar).unwrap();
        assert!(store.is_protected(0));
        assert!(store.delete(0).is_err());
        assert!(store.rename(0, "X").is_err());
        drop(tmp);
    }

    #[test]
    fn delete_backs_up_the_folder_and_reassigns_active() {
        let (tmp, lunar, mut store) = profile_fixture("delete");
        let game = game_settings_dir(&lunar);
        store.set_active(1).unwrap();

        let backup = store.delete(1).unwrap().expect("folder moved to backup");
        assert!(backup.is_dir());
        assert!(backup.starts_with(game.join(BACKUP_DIR)));
        assert!(backup.join("performance.json").is_file());
        assert!(!game.join("Arena PvP").exists());
        assert_eq!(manager_on_disk(&lunar).len(), 1);
        assert!(store.entries()[0].active, "active falls back to Default");

        let err = store.delete(0).unwrap_err();
        assert!(err.contains("Default"), "{err}");
        drop(tmp);
    }

    #[test]
    fn saves_are_atomic_and_keep_the_previous_file_as_backup() {
        let (tmp, lunar, mut store) = profile_fixture("atomic");
        let path = profile_manager_path(&lunar);
        let before = fs::read(&path).unwrap();
        store.set_active(1).unwrap();

        let backup = backup_path(&path);
        assert_eq!(fs::read(&backup).unwrap(), before, "backup is the pre-write file");
        serde_json::from_slice::<Value>(&fs::read(&backup).unwrap()).unwrap();
        assert!(
            !path.with_file_name("profile_manager.json.tmp").exists(),
            "no temp file left behind"
        );
        serde_json::from_slice::<Value>(&fs::read(&path).unwrap()).unwrap();
        drop(tmp);
    }

    #[test]
    fn manager_round_trip_preserves_unknown_keys() {
        let tmp = TempDir::new("raw");
        let lunar = tmp.0.join("lunar");
        let game = game_settings_dir(&lunar);
        fs::create_dir_all(&game).unwrap();
        fs::write(
            profile_manager_path(&lunar),
            br#"[{"name":"Default","displayName":"Default","default":true,"active":true,"shareCode":"abc","shareHash":"def","extra":{"x":1}}]"#,
        )
        .unwrap();
        let mut store = ProfileStore::open(&lunar).unwrap();
        store.set_meta(0, "hypixel", "astralmc.cc").unwrap();
        let saved = manager_on_disk(&lunar);
        assert_eq!(saved[0]["shareCode"], "abc");
        assert_eq!(saved[0]["shareHash"], "def");
        assert_eq!(saved[0]["extra"]["x"], 1);
        assert_eq!(saved[0]["iconName"], "hypixel");

        // A copy keeps unknown keys but not the share identity.
        store.duplicate(0).unwrap();
        let saved = manager_on_disk(&lunar);
        assert_eq!(saved[1]["extra"]["x"], 1);
        assert!(saved[1].get("shareCode").is_none(), "copies do not inherit share codes");
        assert!(saved[1].get("shareHash").is_none());
        drop(tmp);
    }

    #[test]
    fn invalid_names_and_settings_are_rejected() {
        assert!(validate_profile_name("").is_err());
        assert!(validate_profile_name("   ").is_err());
        assert!(validate_profile_name("a/b").is_err());
        assert!(validate_profile_name("a\\b").is_err());
        assert!(validate_profile_name("a:b").is_err());
        assert!(validate_profile_name("..").is_err());
        assert!(validate_profile_name("name.").is_err());
        assert_eq!(
            validate_profile_name("name ").unwrap(),
            "name",
            "outer whitespace is trimmed before the trailing-space check"
        );
        assert!(validate_profile_name("con").is_err());
        assert!(validate_profile_name("COM1").is_err());
        assert!(validate_profile_name(&"x".repeat(MAX_PROFILE_NAME_CHARS + 1)).is_err());
        assert_eq!(validate_profile_name("  PvP  ").unwrap(), "PvP");
        assert_eq!(validate_profile_name("com10").unwrap(), "com10", "COM10 is not reserved");

        let (tmp, lunar, store) = profile_fixture("invalid");
        let game = game_settings_dir(&lunar);
        assert!(store.set_setting(0, "accounts.json", "x", json!(1)).is_err());
        assert!(store.set_setting(0, "general.json", "version", json!(1)).is_err());
        assert!(store.set_setting(0, "general.json", "  ", json!(1)).is_err());
        assert!(store.setting(9, "general.json", "x").is_err(), "index bound");
        assert!(
            ProfileStore::open(&lunar)
                .unwrap()
                .create("default", None)
                .unwrap_err()
                .contains("reserved"),
            "Default is reserved"
        );

        // A corrupt profile file is reported and never overwritten.
        fs::write(game.join("Default").join("controls.json"), b"{ nope").unwrap();
        let err = store
            .set_setting(0, "controls.json", "toggleChat", json!("KEY_H"))
            .unwrap_err();
        assert!(err.contains("not valid JSON"), "{err}");
        assert_eq!(fs::read(game.join("Default").join("controls.json")).unwrap(), b"{ nope");

        // A manager name that could escape settings\game is refused before any write.
        fs::write(
            profile_manager_path(&lunar),
            br#"[{"name":"..\\escape","displayName":"X","default":true,"active":true}]"#,
        )
        .unwrap();
        let hostile = ProfileStore::open(&lunar).unwrap();
        assert!(hostile.folder_at(0).is_err());
        assert!(hostile.set_setting(0, "general.json", "k", json!(1)).is_err());
        assert!(
            !lunar.join("settings").join("escape").exists(),
            "nothing was created outside the profile folder"
        );
        drop(tmp);
    }
}
