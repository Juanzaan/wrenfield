//! Read-only import of a Lunar Client install's user settings.
//!
//! Lunar keeps its user data under `%USERPROFILE%\.lunarclient\settings\game\`
//! (passed in as `lunar_root`). This module reads a bounded, documented subset and
//! never writes anything back:
//!
//! ```text
//! <root>/profile_manager.json            profiles: [{name, displayName, default, active, iconName, server}]
//! <root>/Default/mods.json               MOD_ID -> {enabled, position, x, y, panelIndex, options{...}}
//! <root>/Default/mods/<MOD_ID>.json      one mod's record, same shape plus version/coreVersion
//! <root>/waypoints.json                  version/coreVersion/totalDeaths/groups/waypoints (see waypoints.rs)
//! <root>/controls.json                  action -> "KEY_*"  (falls back to Default/controls.json)
//! <root>/saved_skins.json                texture URL -> {type: slim|classic, name}
//! ```
//!
//! Shapes verified against a real Lunar 44 install: `mods.json` is a flat map of
//! mod ids (children included, e.g. `KEYSTROKE_KEY_W`) whose HUD records carry an
//! `Anchor` string (`topLeft`, `bottomRight`, `middle_left`, ...) plus float `x`/`y`
//! offsets, or - for profiles saved by the pre-editor layout - only absolute `x`/`y`
//! pixels. `waypoints.json` is already exactly our [`WaypointStore`] shape.
//!
//! `accounts.json` (Microsoft access/refresh tokens) is **never read here**. Auth
//! material is not settings: the accounts crate owns it, and an import of HUD
//! layout, waypoints, keybinds or skins has no business touching it. `jams.json`
//! (the music library) is not settings either and is not imported.
//!
//! Every section is independent and fail-closed: a missing file leaves that
//! section at its default, and a malformed or oversized file leaves it at its
//! default with a warning in the [`ImportReport`]. Caps: [`MAX_PROFILES`],
//! [`MAX_WAYPOINTS`], [`MAX_INPUT_BYTES`] per file, [`MAX_CONTROLS`].

use std::collections::BTreeMap;
use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::config::{HudConfig, ModuleConfig};
use crate::modules::{Anchor, ModuleDef};
use crate::waypoints::{Waypoint, WaypointStore};

/// Hard ceiling on profiles kept from `profile_manager.json`.
pub const MAX_PROFILES: usize = 64;
/// Hard ceiling on waypoints kept from `waypoints.json`.
pub const MAX_WAYPOINTS: usize = 100_000;
/// Hard ceiling on one input file, checked before it is parsed.
pub const MAX_INPUT_BYTES: usize = 1024 * 1024;
/// Hard ceiling on keybind entries kept from `controls.json`.
pub const MAX_CONTROLS: usize = 4096;
/// Per-mod override files read from `<profile>/mods/` in one import.
pub const MAX_MOD_FILES: usize = 1024;
/// Per-element scale floor, matching Lunar's editor clamp.
pub const MIN_HUD_SCALE: f32 = 0.25;
/// Per-element scale ceiling, matching Lunar's editor clamp.
pub const MAX_HUD_SCALE: f32 = 5.0;

pub const PROFILE_MANAGER_FILE: &str = "profile_manager.json";
pub const MODS_FILE: &str = "mods.json";
pub const MODS_DIR: &str = "mods";
pub const WAYPOINTS_FILE: &str = "waypoints.json";
pub const CONTROLS_FILE: &str = "controls.json";
pub const SAVED_SKINS_FILE: &str = "saved_skins.json";
/// Profile whose `mods.json` / `mods/` / `controls.json` are read.
pub const DEFAULT_PROFILE: &str = "Default";

/// Waypoint file shape: identical to Lunar's, so our own store is reused.
pub type LunarWaypointFile = WaypointStore;

/// Why the import could not start. Per-file problems are warnings, not errors.
#[derive(Debug)]
pub enum ImportError {
    /// `lunar_root` does not exist.
    RootMissing(PathBuf),
    /// `lunar_root` exists but is not a directory.
    RootNotDir(PathBuf),
    /// `lunar_root` could not be inspected.
    Io(io::Error),
}

impl fmt::Display for ImportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ImportError::RootMissing(path) => {
                write!(f, "lunar settings directory not found: {}", path.display())
            }
            ImportError::RootNotDir(path) => {
                write!(f, "lunar settings path is not a directory: {}", path.display())
            }
            ImportError::Io(e) => write!(f, "lunar settings io error: {e}"),
        }
    }
}

impl std::error::Error for ImportError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            ImportError::Io(e) => Some(e),
            _ => None,
        }
    }
}

impl From<io::Error> for ImportError {
    fn from(e: io::Error) -> Self {
        ImportError::Io(e)
    }
}

/// What the import kept. HUD entries are raw Lunar mod records here; the
/// registry match count is only known once [`LunarSettings::to_module_configs`]
/// is given a registry.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ImportCounts {
    pub profiles: usize,
    pub hud_entries: usize,
    pub waypoints: usize,
    pub controls: usize,
    pub skins: usize,
}

/// Non-fatal import problems, one line per file or cap that was hit.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ImportReport {
    pub warnings: Vec<String>,
    pub imported: ImportCounts,
}

/// One profile row from `profile_manager.json`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct LunarProfile {
    pub name: String,
    pub display_name: String,
    pub default: bool,
    pub active: bool,
    pub icon_name: String,
    pub server: String,
}

/// One HUD/mod record from `mods.json` or `mods/<MOD_ID>.json`.
///
/// Unknown keys (nested child records, `seen`, `lastModified`, colors, ...) are
/// ignored. Every field is optional so a partial or older record still loads.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct LunarModEntry {
    /// Absent means "Lunar's own default"; the registry default is used instead.
    pub enabled: Option<bool>,
    /// Raw `HudAnchor` string, kept verbatim for the layout translation.
    pub position: String,
    pub x: Option<f64>,
    pub y: Option<f64>,
    pub panel_index: Option<i32>,
    pub options: BTreeMap<String, Value>,
}

impl LunarModEntry {
    /// True when the record carries nothing worth importing.
    pub fn is_empty(&self) -> bool {
        self.enabled.is_none()
            && self.position.is_empty()
            && self.x.is_none()
            && self.y.is_none()
            && self.panel_index.is_none()
            && self.options.is_empty()
    }

    /// Overlays a per-mod file record on the aggregate record: set fields win,
    /// options are extended, unset fields keep the aggregate value.
    pub fn merge_from(&mut self, other: LunarModEntry) {
        self.enabled = other.enabled.or(self.enabled);
        if !other.position.is_empty() {
            self.position = other.position;
        }
        self.x = other.x.or(self.x);
        self.y = other.y.or(self.y);
        self.panel_index = other.panel_index.or(self.panel_index);
        self.options.extend(other.options);
    }

    /// Our anchor and inward offsets for this record.
    ///
    /// - Anchor model (`position` present): Lunar's `x` is measured inward from
    ///   left/right edges, `y` downward from top edges, so bottom anchors invert
    ///   `y` to match our "offsets always point inward" rule.
    /// - Absolute model (no `position`, pre-editor profiles): `x`/`y` are screen
    ///   pixels from the top-left; negative values are Lunar's "default corner"
    ///   sentinel and become 0.
    pub fn layout(&self) -> (Anchor, i32, i32) {
        let anchor = translate_anchor(&self.position);
        let absolute = self.position.trim().is_empty();
        let mut dx = round_offset(self.x.unwrap_or(0.0));
        let mut dy = round_offset(self.y.unwrap_or(0.0));
        if absolute {
            dx = dx.max(0);
            dy = dy.max(0);
        } else if matches!(anchor, Anchor::BottomLeft | Anchor::BottomRight) {
            dy = -dy;
        }
        (anchor, dx, dy)
    }

    /// Per-element scale from `options.scale` (number or numeric string),
    /// clamped to [`MIN_HUD_SCALE`]..=[`MAX_HUD_SCALE`].
    pub fn scale(&self) -> Option<f32> {
        let raw = match self.options.get("scale")? {
            Value::Number(n) => n.as_f64()?,
            Value::String(s) => s.trim().parse::<f64>().ok()?,
            _ => return None,
        };
        if !raw.is_finite() {
            return None;
        }
        Some((raw as f32).clamp(MIN_HUD_SCALE, MAX_HUD_SCALE))
    }

    /// Boolean option accepting JSON booleans and "true"/"false"/"1"/"0"/"on"/"off".
    pub fn option_bool(&self, key: &str) -> Option<bool> {
        match self.options.get(key)? {
            Value::Bool(b) => Some(*b),
            Value::String(s) => match s.trim().to_ascii_lowercase().as_str() {
                "true" | "1" | "yes" | "on" => Some(true),
                "false" | "0" | "no" | "off" => Some(false),
                _ => None,
            },
            _ => None,
        }
    }
}

/// The merged HUD records: aggregate `mods.json` overlaid by `mods/*.json`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct LunarHud {
    pub version: u32,
    pub core_version: u32,
    #[serde(flatten)]
    pub entries: BTreeMap<String, LunarModEntry>,
}

impl LunarHud {
    /// Lunar records whose id matches a registry module, in key order.
    pub fn matched_entries<'a>(
        &'a self,
        registry: &'a [ModuleDef],
    ) -> Vec<(&'a str, &'a LunarModEntry, &'a ModuleDef)> {
        self.entries
            .iter()
            .filter_map(|(id, entry)| {
                match_registry_module(id, registry).map(|def| (id.as_str(), entry, def))
            })
            .collect()
    }
}

/// One saved skin from `saved_skins.json`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct LunarSkin {
    /// Texture URL, the key in Lunar's file.
    pub texture: String,
    /// `slim` or `classic`.
    pub variant: String,
    pub name: String,
}

/// Everything imported from one Lunar install.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LunarSettings {
    pub profiles: Vec<LunarProfile>,
    pub hud: LunarHud,
    pub waypoints: LunarWaypointFile,
    /// Raw Lunar key names (`KEY_*`); [`Self::to_keybinds`] translates them.
    pub controls: BTreeMap<String, String>,
    pub skins: Vec<LunarSkin>,
}

impl LunarSettings {
    /// Global HUD block. Lunar keeps scale per element, not globally, so the
    /// global multiplier stays neutral; per-element layout comes from
    /// [`Self::to_module_configs`]. `registry` is accepted so both pieces of the
    /// import are produced from one call site.
    pub fn to_hud_config(&self, _registry: &[ModuleDef]) -> HudConfig {
        HudConfig::default()
    }

    /// Registry modules laid out from Lunar's HUD records.
    ///
    /// Ids match case-insensitively with separators removed (the same rule as
    /// `mods_spec::ModCatalog::hud_registry_overlap`). When two Lunar ids map to
    /// one registry module, the first in key order wins.
    pub fn to_module_configs(&self, registry: &[ModuleDef]) -> BTreeMap<String, ModuleConfig> {
        let mut modules = BTreeMap::new();
        for (lunar_id, entry) in &self.hud.entries {
            let Some(def) = match_registry_module(lunar_id, registry) else {
                continue;
            };
            let mut module = ModuleConfig::from_def(def);
            if let Some(enabled) = entry.enabled {
                module.enabled = enabled;
            }
            let (anchor, dx, dy) = entry.layout();
            module.anchor = anchor;
            module.dx = dx;
            module.dy = dy;
            if let Some(scale) = entry.scale() {
                module.options.insert("scale".into(), Value::String(scale.to_string()));
            }
            for key in ["background", "textShadow"] {
                if let Some(flag) = entry.option_bool(key) {
                    module.options.insert(key.into(), Value::String(flag.to_string()));
                }
            }
            if let Some(index) = entry.panel_index {
                module
                    .options
                    .insert("panelIndex".into(), Value::String(index.to_string()));
            }
            if !entry.position.trim().is_empty() {
                module.options.insert(
                    "lunarPosition".into(),
                    Value::String(entry.position.trim().to_string()),
                );
            }
            modules.entry(def.id.to_string()).or_insert(module);
        }
        modules
    }

    /// Every waypoint in the file, flattened out of its server/world maps and
    /// capped at [`MAX_WAYPOINTS`] in deterministic map order.
    pub fn to_waypoints(&self) -> Vec<Waypoint> {
        self.waypoints
            .waypoints
            .values()
            .flat_map(|worlds| worlds.values())
            .flat_map(|map| map.values())
            .take(MAX_WAYPOINTS)
            .cloned()
            .collect()
    }

    /// Translated keybinds: action -> our key name. `KEY_NONE` and empty binds
    /// are dropped; unknown `KEY_*` names keep their suffix so nothing is lost.
    pub fn to_keybinds(&self) -> BTreeMap<String, String> {
        self.controls
            .iter()
            .filter_map(|(action, key)| translate_key(key).map(|key| (action.clone(), key)))
            .collect()
    }
}

/// Loads a Lunar install, dropping the [`ImportReport`].
///
/// Use [`load_with_report`] when the warnings matter.
pub fn load(lunar_root: &Path) -> Result<LunarSettings, ImportError> {
    load_with_report(lunar_root).map(|(settings, _report)| settings)
}

/// Loads every supported file under `lunar_root`, never failing on a bad file:
/// malformed, oversized or capped sections fall back to defaults and add a
/// warning to the returned [`ImportReport`].
///
/// Only [`ImportError`] when `lunar_root` itself is missing or not a directory.
pub fn load_with_report(
    lunar_root: &Path,
) -> Result<(LunarSettings, ImportReport), ImportError> {
    let metadata = match fs::metadata(lunar_root) {
        Ok(metadata) => metadata,
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            return Err(ImportError::RootMissing(lunar_root.to_path_buf()));
        }
        Err(e) => return Err(ImportError::Io(e)),
    };
    if !metadata.is_dir() {
        return Err(ImportError::RootNotDir(lunar_root.to_path_buf()));
    }

    let mut report = ImportReport::default();
    let profile_dir = lunar_root.join(DEFAULT_PROFILE);

    let profiles = load_profiles(&lunar_root.join(PROFILE_MANAGER_FILE), &mut report);
    let hud = load_hud(&profile_dir, &mut report);
    let waypoints = load_waypoints(&lunar_root.join(WAYPOINTS_FILE), &mut report);
    let controls = load_controls(lunar_root, &profile_dir, &mut report);
    let skins = load_skins(&lunar_root.join(SAVED_SKINS_FILE), &mut report);

    report.imported = ImportCounts {
        profiles: profiles.len(),
        hud_entries: hud.entries.len(),
        waypoints: waypoints.total_waypoints(),
        controls: controls.len(),
        skins: skins.len(),
    };

    Ok((
        LunarSettings {
            profiles,
            hud,
            waypoints,
            controls,
            skins,
        },
        report,
    ))
}

fn load_profiles(path: &Path, report: &mut ImportReport) -> Vec<LunarProfile> {
    let label = PROFILE_MANAGER_FILE;
    let Some(value) = read_json_file::<Value>(path, label, report) else {
        return Vec::new();
    };
    // Current files are a bare array; accept an older `{ "profiles": [...] }` wrapper too.
    let items = match value {
        Value::Array(items) => items,
        Value::Object(mut map) => match map.remove("profiles") {
            Some(Value::Array(items)) => items,
            _ => {
                warn(report, format!("{label}: no profiles array; section left at defaults"));
                return Vec::new();
            }
        },
        _ => {
            warn(report, format!("{label}: root is not an array; section left at defaults"));
            return Vec::new();
        }
    };
    let mut profiles: Vec<LunarProfile> = match serde_json::from_value(Value::Array(items)) {
        Ok(profiles) => profiles,
        Err(e) => {
            warn(report, format!("{label}: malformed profile entry ({e}); section left at defaults"));
            return Vec::new();
        }
    };
    if profiles.len() > MAX_PROFILES {
        warn(
            report,
            format!(
                "{label}: {} profiles exceeds the cap of {MAX_PROFILES}; keeping the first {MAX_PROFILES}",
                profiles.len()
            ),
        );
        profiles.truncate(MAX_PROFILES);
    }
    profiles
}

fn load_hud(profile_dir: &Path, report: &mut ImportReport) -> LunarHud {
    let label = format!("{DEFAULT_PROFILE}/{MODS_FILE}");
    let mut hud: LunarHud =
        read_json_file(&profile_dir.join(MODS_FILE), &label, report).unwrap_or_default();

    let mods_dir = profile_dir.join(MODS_DIR);
    let entries = match fs::read_dir(&mods_dir) {
        Ok(entries) => entries,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return hud,
        Err(e) => {
            warn(report, format!("{DEFAULT_PROFILE}/{MODS_DIR}: {e}; per-mod overrides skipped"));
            return hud;
        }
    };
    let mut paths: Vec<PathBuf> = entries
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.path())
        .filter(|path| {
            path.extension()
                .and_then(|ext| ext.to_str())
                .map(|ext| ext.eq_ignore_ascii_case("json"))
                .unwrap_or(false)
        })
        .collect();
    paths.sort();
    if paths.len() > MAX_MOD_FILES {
        warn(
            report,
            format!(
                "{DEFAULT_PROFILE}/{MODS_DIR}: {} files exceeds the cap of {MAX_MOD_FILES}; reading the first {MAX_MOD_FILES}",
                paths.len()
            ),
        );
        paths.truncate(MAX_MOD_FILES);
    }
    for path in paths {
        let Some(id) = path.file_stem().and_then(|stem| stem.to_str()) else {
            continue;
        };
        let label = format!("{DEFAULT_PROFILE}/{MODS_DIR}/{id}.json");
        let Some(entry): Option<LunarModEntry> = read_json_file(&path, &label, report) else {
            continue;
        };
        if entry.is_empty() {
            continue;
        }
        match hud.entries.get_mut(id) {
            Some(existing) => existing.merge_from(entry),
            None => {
                hud.entries.insert(id.to_string(), entry);
            }
        }
    }
    hud
}

fn load_waypoints(path: &Path, report: &mut ImportReport) -> LunarWaypointFile {
    let mut store: LunarWaypointFile =
        read_json_file(path, WAYPOINTS_FILE, report).unwrap_or_default();
    if store.total_waypoints() > MAX_WAYPOINTS {
        let total = store.total_waypoints();
        trim_waypoints(&mut store, MAX_WAYPOINTS);
        warn(
            report,
            format!(
                "{WAYPOINTS_FILE}: {total} waypoints exceeds the cap of {MAX_WAYPOINTS}; kept the first {MAX_WAYPOINTS}"
            ),
        );
    }
    store
}

fn load_controls(
    lunar_root: &Path,
    profile_dir: &Path,
    report: &mut ImportReport,
) -> BTreeMap<String, String> {
    let root_path = lunar_root.join(CONTROLS_FILE);
    let path = if root_path.is_file() {
        root_path
    } else {
        profile_dir.join(CONTROLS_FILE)
    };
    let Some(value) = read_json_file::<Value>(&path, CONTROLS_FILE, report) else {
        return BTreeMap::new();
    };
    let Value::Object(map) = value else {
        warn(report, format!("{CONTROLS_FILE}: root is not an object; section left at defaults"));
        return BTreeMap::new();
    };
    // version/coreVersion are integers; only string binds are kept.
    let mut controls: BTreeMap<String, String> = map
        .into_iter()
        .filter_map(|(action, value)| match value {
            Value::String(key) if !key.trim().is_empty() => Some((action, key)),
            _ => None,
        })
        .collect();
    if controls.len() > MAX_CONTROLS {
        warn(
            report,
            format!(
                "{CONTROLS_FILE}: {} controls exceeds the cap of {MAX_CONTROLS}; keeping the first {MAX_CONTROLS}",
                controls.len()
            ),
        );
        while controls.len() > MAX_CONTROLS {
            controls.pop_last();
        }
    }
    controls
}

fn load_skins(path: &Path, report: &mut ImportReport) -> Vec<LunarSkin> {
    let records: BTreeMap<String, SkinRecord> =
        read_json_file(path, SAVED_SKINS_FILE, report).unwrap_or_default();
    records
        .into_iter()
        .map(|(texture, record)| LunarSkin {
            texture,
            variant: record.variant,
            name: record.name,
        })
        .collect()
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct SkinRecord {
    #[serde(rename = "type")]
    variant: String,
    name: String,
}

/// Reads one JSON file under the size cap. Missing files are not warnings.
fn read_json_file<T: DeserializeOwned>(
    path: &Path,
    label: &str,
    report: &mut ImportReport,
) -> Option<T> {
    let bytes = match fs::read(path) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return None,
        Err(e) => {
            warn(report, format!("{label}: {e}; section left at defaults"));
            return None;
        }
    };
    if bytes.len() > MAX_INPUT_BYTES {
        warn(
            report,
            format!(
                "{label}: {} bytes exceeds the {MAX_INPUT_BYTES} byte input cap; section left at defaults",
                bytes.len()
            ),
        );
        return None;
    }
    match serde_json::from_slice(strip_bom(&bytes)) {
        Ok(value) => Some(value),
        Err(e) => {
            warn(report, format!("{label}: malformed JSON ({e}); section left at defaults"));
            None
        }
    }
}

fn strip_bom(bytes: &[u8]) -> &[u8] {
    bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes)
}

fn warn(report: &mut ImportReport, message: String) {
    report.warnings.push(message);
}

/// Keeps the first `cap` waypoints in map order, pruning empty worlds/servers.
fn trim_waypoints(store: &mut LunarWaypointFile, cap: usize) {
    let keys: Vec<(String, String, String)> = store
        .waypoints
        .iter()
        .flat_map(|(server, worlds)| {
            worlds.iter().flat_map(move |(world, map)| {
                map.keys()
                    .map(move |id| (server.clone(), world.clone(), id.clone()))
            })
        })
        .collect();
    for (server, world, id) in keys.into_iter().skip(cap) {
        store.remove(&server, &world, &id);
    }
}

/// Maps a Lunar anchor string onto our five-anchor model.
///
/// Lunar has eleven `HudAnchor` values; corner anchors are kept exactly, the
/// middle row maps to [`Anchor::Center`], and center-top / center-bottom fall
/// back to the nearest corner. Because the raw string is also kept as a module
/// option, no information is lost by the approximation.
pub fn translate_anchor(lunar_position: &str) -> Anchor {
    // Lunar is inconsistent about separators (`middle_left` in files, `middleLeft`
    // in the enum), so compare with separators removed.
    let key: String = lunar_position
        .chars()
        .filter(|c| c.is_alphanumeric())
        .collect::<String>()
        .to_ascii_lowercase();
    match key.as_str() {
        "topright" => Anchor::TopRight,
        "bottomleft" => Anchor::BottomLeft,
        "bottomright" => Anchor::BottomRight,
        "middleleft" | "middlecenter" | "middleright" => Anchor::Center,
        "bottomcenterleft" | "bottomcenter" | "bottomcenterright" => Anchor::BottomLeft,
        // topLeft, topCenter and the absolute model (empty string).
        _ => Anchor::TopLeft,
    }
}

/// Maps a Lunar `KEY_*` name onto a key name our `keys::vk_from_name` accepts,
/// keeping unsupported names (e.g. `MOUSE5`) as their suffix. `KEY_NONE` and
/// empty binds return `None`.
pub fn translate_key(lunar_key: &str) -> Option<String> {
    let trimmed = lunar_key.trim();
    if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("KEY_NONE") {
        return None;
    }
    let raw = trimmed
        .strip_prefix("KEY_")
        .or_else(|| trimmed.strip_prefix("key_"))
        .unwrap_or(trimmed);
    let upper = raw.to_ascii_uppercase();
    let mapped = match upper.as_str() {
        "LMENU" => "LALT".to_string(),
        "RMENU" => "RALT".to_string(),
        "LCONTROL" => "LCTRL".to_string(),
        "RCONTROL" => "RCTRL".to_string(),
        "RETURN" => "ENTER".to_string(),
        "ESCAPE" => "ESC".to_string(),
        "PRIOR" => "PAGEUP".to_string(),
        "NEXT" => "PAGEDOWN".to_string(),
        "GRAVE" => "BACKTICK".to_string(),
        "BRACKETLEFT" => "LBRACKET".to_string(),
        "BRACKETRIGHT" => "RBRACKET".to_string(),
        other => other.to_string(),
    };
    Some(mapped)
}

/// Case-insensitive, separator-stripped id, the same rule as `mods_spec`'s
/// catalog overlap.
fn normalize_id(text: &str) -> String {
    text.chars()
        .filter(|c| c.is_alphanumeric())
        .collect::<String>()
        .to_lowercase()
}

/// Registry module for a Lunar mod id (`FPS`, `ARMORSTATUS`, `POTION_EFFECTS`,
/// ...), matched against `ModuleDef::id` and `ModuleDef::lunar_id`.
pub fn match_registry_module<'a>(
    lunar_id: &str,
    registry: &'a [ModuleDef],
) -> Option<&'a ModuleDef> {
    let wanted = normalize_id(lunar_id);
    if wanted.is_empty() {
        return None;
    }
    registry.iter().find(|def| {
        normalize_id(def.id) == wanted
            || (!def.lunar_id.is_empty() && normalize_id(def.lunar_id) == wanted)
    })
}

fn round_offset(value: f64) -> i32 {
    if !value.is_finite() {
        return 0;
    }
    value.round().clamp(i32::MIN as f64, i32::MAX as f64) as i32
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modules::REGISTRY;
    use crate::waypoints::Location;
    use serde_json::json;
    use std::sync::atomic::{AtomicU32, Ordering};

    static COUNTER: AtomicU32 = AtomicU32::new(0);

    fn temp_root(tag: &str) -> PathBuf {
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "ojbs-lunar-import-{tag}-{}-{n}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn write_file(root: &Path, relative: &str, text: &str) {
        let path = root.join(relative);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        fs::write(path, text).unwrap();
    }

    fn real_lunar_root() -> PathBuf {
        let home = std::env::var_os("USERPROFILE")
            .or_else(|| std::env::var_os("HOME"))
            .map(PathBuf::from)
            .unwrap_or_default();
        home.join(".lunarclient").join("settings").join("game")
    }

    const WAYPOINT_SNIPPET: &str = r#"{"version":44,"coreVersion":4,"totalDeaths":1,"sortIndex":0,"groups":{},"waypoints":{"mp:example.org":{"world":{"wp-1":{"id":"wp-1","name":"Rally","addedAtMs":1,"icon":"PI_MAP_PIN_SOLID","location":{"x":1.5,"y":64.0,"z":-2.5},"dimension":0,"visible":true,"renderConfig":{"showBeam":true,"showText":true,"showDistance":true,"highlightBlock":false,"icon":"PI_MAP_PIN_SOLID"},"type":"waypoint"}}}}}"#;

    fn synthetic_install() -> PathBuf {
        let root = temp_root("synthetic");
        write_file(
            &root,
            "profile_manager.json",
            r#"[{"name":"Default","displayName":"Default","default":true,"active":true,"iconName":"","server":""},{"name":"PvP","displayName":"PvP","default":false,"active":false,"iconName":"crossed-swords","server":"mc.example.org"}]"#,
        );
        write_file(
            &root,
            "Default/mods.json",
            r#"{
                "FPS":{"enabled":true,"options":{"scale":1.05,"textShadow":false,"background":false},"x":-0.099999905,"y":27.9,"position":"topLeft","seen":true,"panelIndex":1},
                "ARMORSTATUS":{"enabled":false,"x":0.5,"y":-96.0,"position":"bottomRight","panelIndex":10},
                "PING":{"x":94.0,"y":19.0,"panelIndex":23},
                "CPS":{"enabled":true,"options":{"scale":9.0},"position":"topRight","x":10.0,"y":20.0},
                "UNKNOWN_MOD":{"panelIndex":5},
                "FREELOOK":{"options":{"freelook":"KEY_LMENU"},"panelIndex":13}
            }"#,
        );
        write_file(
            &root,
            "Default/mods/FPS.json",
            r#"{"version":44,"coreVersion":4,"options":{"scale":1.09,"background":true},"x":12.0,"y":28.0,"position":"topLeft","panelIndex":7}"#,
        );
        write_file(
            &root,
            "Default/mods/MEMORY.json",
            r#"{"version":44,"coreVersion":4,"enabled":true,"position":"topRight","x":4.0,"y":6.0,"panelIndex":38}"#,
        );
        write_file(&root, "waypoints.json", WAYPOINT_SNIPPET);
        write_file(
            &root,
            "Default/controls.json",
            r#"{"version":44,"coreVersion":4,"addWaypoint":"KEY_NONE","waypointsKeybind":"KEY_RBRACKET","emoteWheelKeybind":"KEY_G","zoom":"KEY_LMENU"}"#,
        );
        write_file(
            &root,
            "saved_skins.json",
            r#"{"http://textures.minecraft.net/texture/aaa":{"type":"slim","name":"Steve's skin"},"http://textures.minecraft.net/texture/bbb":{"type":"classic","name":"Alex's skin"}}"#,
        );
        // Must never surface: load() does not read this file.
        write_file(
            &root,
            "accounts.json",
            r#"[{"accessToken":"SECRET-TOKEN-MARKER","refreshToken":"SECRET-REFRESH-MARKER"}]"#,
        );
        write_file(&root, "jams.json", r#"{"jams":[{"id":1,"name":"song"}]}"#);
        root
    }

    #[test]
    fn real_shapes_load_into_every_section() {
        let root = synthetic_install();
        let (settings, report) = load_with_report(&root).unwrap();
        assert!(report.warnings.is_empty(), "warnings: {:?}", report.warnings);

        assert_eq!(settings.profiles.len(), 2);
        assert_eq!(settings.profiles[0].name, "Default");
        assert!(settings.profiles[0].default && settings.profiles[0].active);
        assert_eq!(settings.profiles[1].icon_name, "crossed-swords");
        assert_eq!(settings.profiles[1].server, "mc.example.org");

        assert_eq!(settings.hud.version, 0);
        assert_eq!(settings.hud.entries.len(), 7);
        let fps = &settings.hud.entries["FPS"];
        assert_eq!(fps.panel_index, Some(7));
        assert_eq!(fps.x, Some(12.0));
        assert_eq!(fps.enabled, Some(true));
        assert_eq!(fps.scale(), Some(1.09));
        assert_eq!(fps.option_bool("background"), Some(true));
        // Per-mod file for an id absent from the aggregate is still imported.
        assert!(settings.hud.entries.contains_key("MEMORY"));

        assert_eq!(settings.waypoints.total_waypoints(), 1);
        let waypoints = settings.to_waypoints();
        assert_eq!(waypoints.len(), 1);
        assert_eq!(waypoints[0].name, "Rally");
        assert_eq!(waypoints[0].location, Location::new(1.5, 64.0, -2.5));

        assert_eq!(settings.controls.len(), 4);
        let binds = settings.to_keybinds();
        assert_eq!(binds.get("waypointsKeybind").map(String::as_str), Some("RBRACKET"));
        assert_eq!(binds.get("emoteWheelKeybind").map(String::as_str), Some("G"));
        assert_eq!(binds.get("zoom").map(String::as_str), Some("LALT"));
        assert!(!binds.contains_key("addWaypoint"), "KEY_NONE is not a bind");

        assert_eq!(settings.skins.len(), 2);
        let slim = settings.skins.iter().find(|s| s.variant == "slim").unwrap();
        assert_eq!(slim.name, "Steve's skin");

        assert_eq!(report.imported.profiles, 2);
        assert_eq!(report.imported.hud_entries, 7);
        assert_eq!(report.imported.waypoints, 1);
        assert_eq!(report.imported.controls, 4);
        assert_eq!(report.imported.skins, 2);

        // Tokens from accounts.json are never read into the model.
        let debug = format!("{settings:?}");
        assert!(!debug.contains("SECRET-TOKEN-MARKER"));
        assert!(!debug.contains("SECRET-REFRESH-MARKER"));

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn hud_records_convert_to_module_configs() {
        let root = synthetic_install();
        let settings = load(&root).unwrap();
        let modules = settings.to_module_configs(REGISTRY);

        let fps = &modules["fps"];
        assert!(fps.enabled);
        assert_eq!(fps.anchor, Anchor::TopLeft);
        assert_eq!((fps.dx, fps.dy), (12, 28));
        assert_eq!(fps.option_str("scale"), Some("1.09"));
        assert_eq!(fps.option_bool("background"), Some(true));
        assert_eq!(fps.option_str("panelIndex"), Some("7"));
        assert_eq!(fps.option_str("lunarPosition"), Some("topLeft"));

        // bottomRight y is inverted to our inward convention: Lunar -96 -> 96.
        let armor = &modules["armor-status"];
        assert!(!armor.enabled);
        assert_eq!(armor.anchor, Anchor::BottomRight);
        assert_eq!(armor.dy, 96);
        assert_eq!(armor.dx, 1);

        // Absolute model: top-left pixels, negative sentinel clamped to 0.
        let ping = &modules["ping"];
        assert_eq!(ping.anchor, Anchor::TopLeft);
        assert_eq!((ping.dx, ping.dy), (94, 19));

        // Scale is clamped to 0.25..=5.0.
        assert_eq!(modules["cps"].option_str("scale"), Some("5"));

        // Catalog-only / unknown ids never create a module.
        assert!(!modules.contains_key("unknown-mod"));

        // Every converted module id is a real registry id.
        for id in modules.keys() {
            assert!(crate::modules::find(id).is_some(), "{id}");
        }

        // The global block has no Lunar counterpart and stays at our defaults.
        assert_eq!(settings.to_hud_config(REGISTRY), HudConfig::default());

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn anchor_and_key_translation() {
        assert_eq!(translate_anchor("topLeft"), Anchor::TopLeft);
        assert_eq!(translate_anchor(" TOPRIGHT "), Anchor::TopRight);
        assert_eq!(translate_anchor("bottomLeft"), Anchor::BottomLeft);
        assert_eq!(translate_anchor("bottomRight"), Anchor::BottomRight);
        assert_eq!(translate_anchor("middle_left"), Anchor::Center);
        assert_eq!(translate_anchor("middleCenter"), Anchor::Center);
        assert_eq!(translate_anchor("topCenter"), Anchor::TopLeft);
        assert_eq!(translate_anchor("bottomCenterRight"), Anchor::BottomLeft);
        assert_eq!(translate_anchor("someNewAnchor"), Anchor::TopLeft);
        assert_eq!(translate_anchor(""), Anchor::TopLeft);

        assert_eq!(translate_key("KEY_NONE"), None);
        assert_eq!(translate_key("  "), None);
        assert_eq!(translate_key("KEY_RBRACKET").as_deref(), Some("RBRACKET"));
        assert_eq!(translate_key("key_g").as_deref(), Some("G"));
        assert_eq!(translate_key("KEY_LMENU").as_deref(), Some("LALT"));
        assert_eq!(translate_key("KEY_RETURN").as_deref(), Some("ENTER"));
        assert_eq!(translate_key("KEY_MOUSE5").as_deref(), Some("MOUSE5"));
        assert_eq!(translate_key("V").as_deref(), Some("V"));
    }

    #[test]
    fn malformed_files_default_their_section_with_warnings() {
        let root = temp_root("malformed");
        for file in [
            "profile_manager.json",
            "Default/mods.json",
            "waypoints.json",
            "Default/controls.json",
            "saved_skins.json",
        ] {
            write_file(&root, file, "{ this is not json");
        }
        write_file(&root, "Default/mods/BROKEN.json", "nope");
        let (settings, report) = load_with_report(&root).unwrap();
        assert_eq!(settings, LunarSettings::default());
        assert_eq!(report.imported, ImportCounts::default());
        let joined = report.warnings.join("\n");
        for file in [
            "profile_manager.json",
            "Default/mods.json",
            "waypoints.json",
            "controls.json",
            "saved_skins.json",
            "Default/mods/BROKEN.json",
        ] {
            assert!(joined.contains(file), "no warning for {file}: {joined}");
        }
        assert!(joined.contains("malformed JSON"));
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn missing_root_is_an_error_and_missing_files_are_not() {
        let missing = std::env::temp_dir().join("ojbs-lunar-import-does-not-exist-xyz");
        assert!(matches!(load(&missing), Err(ImportError::RootMissing(_))));

        let root = temp_root("empty");
        let (settings, report) = load_with_report(&root).unwrap();
        assert_eq!(settings, LunarSettings::default());
        assert!(report.warnings.is_empty());
        assert_eq!(report.imported, ImportCounts::default());

        // A file path is not a directory.
        let file = root.join("not-a-dir");
        fs::write(&file, "x").unwrap();
        assert!(matches!(load(&file), Err(ImportError::RootNotDir(_))));
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn oversized_input_is_refused_before_parsing() {
        let root = temp_root("oversized");
        let padding = "x".repeat(MAX_INPUT_BYTES);
        write_file(
            &root,
            "Default/mods.json",
            &format!(r#"{{"PADDING":"{padding}"}}"#),
        );
        let (settings, report) = load_with_report(&root).unwrap();
        assert!(settings.hud.entries.is_empty());
        let joined = report.warnings.join("\n");
        assert!(joined.contains("Default/mods.json"), "{joined}");
        assert!(joined.contains("input cap"), "{joined}");
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn profile_and_control_caps_are_enforced() {
        let root = temp_root("caps");
        let profiles: Vec<Value> = (0..MAX_PROFILES + 1)
            .map(|i| json!({"name": format!("profile-{i}")}))
            .collect();
        write_file(
            &root,
            "profile_manager.json",
            &serde_json::to_string(&Value::Array(profiles)).unwrap(),
        );
        let mut controls = serde_json::Map::new();
        for i in 0..MAX_CONTROLS + 1 {
            controls.insert(format!("action-{i:05}"), json!("KEY_A"));
        }
        write_file(
            &root,
            "Default/controls.json",
            &serde_json::to_string(&Value::Object(controls)).unwrap(),
        );
        let (settings, report) = load_with_report(&root).unwrap();
        assert_eq!(settings.profiles.len(), MAX_PROFILES);
        assert_eq!(settings.controls.len(), MAX_CONTROLS);
        let joined = report.warnings.join("\n");
        assert!(joined.contains("profile_manager.json"), "{joined}");
        assert!(joined.contains("trimmed") || joined.contains("cap"), "{joined}");
        assert!(joined.contains("controls.json"), "{joined}");
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn waypoint_cap_trims_deterministically() {
        let mut store = LunarWaypointFile::default();
        for i in 0..MAX_WAYPOINTS + 5 {
            let mut waypoint = Waypoint::new(
                format!("w{i}"),
                Location::new(i as f64, 64.0, 0.0),
                0,
            );
            waypoint.id = format!("w{i}");
            store.insert("mp:example.org", "world", waypoint);
        }
        assert_eq!(store.total_waypoints(), MAX_WAYPOINTS + 5);

        let settings = LunarSettings {
            waypoints: store.clone(),
            ..LunarSettings::default()
        };
        assert_eq!(settings.to_waypoints().len(), MAX_WAYPOINTS);

        let all_ids: Vec<String> = store
            .waypoints
            .values()
            .flat_map(|worlds| worlds.values())
            .flat_map(|map| map.keys().cloned())
            .collect();
        let expected: std::collections::BTreeSet<String> =
            all_ids.iter().take(MAX_WAYPOINTS).cloned().collect();

        trim_waypoints(&mut store, MAX_WAYPOINTS);
        assert_eq!(store.total_waypoints(), MAX_WAYPOINTS);
        // Exactly the first ids in map order survive.
        let kept: std::collections::BTreeSet<String> = store
            .waypoints
            .values()
            .flat_map(|worlds| worlds.values())
            .flat_map(|map| map.keys().cloned())
            .collect();
        assert_eq!(kept, expected);
    }

    #[test]
    fn old_and_partial_files_load_leniently() {
        let root = temp_root("old");
        write_file(&root, "profile_manager.json", r#"[{"name":"Old"}]"#);
        write_file(
            &root,
            "Default/mods.json",
            r#"{"version":44,"coreVersion":4,"FPS":{"panelIndex":2}}"#,
        );
        write_file(&root, "waypoints.json", r#"{"version":30}"#);
        write_file(&root, "Default/controls.json", r#"{}"#);
        let (settings, report) = load_with_report(&root).unwrap();
        assert!(report.warnings.is_empty(), "{:?}", report.warnings);
        assert_eq!(settings.profiles.len(), 1);
        assert_eq!(settings.profiles[0].name, "Old");
        assert_eq!(settings.profiles[0].display_name, "");
        assert_eq!(settings.hud.version, 44);
        let fps = &settings.hud.entries["FPS"];
        assert_eq!(fps.panel_index, Some(2));
        assert_eq!(fps.layout(), (Anchor::TopLeft, 0, 0));
        assert_eq!(fps.scale(), None);
        assert_eq!(settings.waypoints.version, 30);
        assert_eq!(settings.waypoints.total_waypoints(), 0);
        assert!(settings.controls.is_empty());
        assert!(settings.skins.is_empty());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn profile_wrapper_shape_is_accepted() {
        let root = temp_root("wrapper");
        write_file(
            &root,
            "profile_manager.json",
            r#"{"profiles":[{"name":"Wrapped","active":true}]}"#,
        );
        let settings = load(&root).unwrap();
        assert_eq!(settings.profiles.len(), 1);
        assert_eq!(settings.profiles[0].name, "Wrapped");
        assert!(settings.profiles[0].active);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn real_install_imports_when_present() {
        let root = real_lunar_root();
        if !root.is_dir() {
            eprintln!("skip: no Lunar install at {}", root.display());
            return;
        }
        let (settings, report) = load_with_report(&root).unwrap();
        let modules = settings.to_module_configs(REGISTRY);
        let waypoints = settings.waypoints.total_waypoints();
        eprintln!(
            "lunar import: profiles={} hud_entries={} hud_modules={} waypoints={} controls={} skins={} warnings={}",
            settings.profiles.len(),
            settings.hud.entries.len(),
            modules.len(),
            waypoints,
            settings.controls.len(),
            settings.skins.len(),
            report.warnings.len()
        );
        assert!(settings.profiles.len() >= 1, "profile_manager.json should yield a profile");
        assert!(!modules.is_empty(), "at least one Lunar HUD mod should match the registry");
        // Waypoints are optional on a fresh install; parsed or empty both pass.
        assert!(waypoints < MAX_WAYPOINTS);
        for warning in &report.warnings {
            eprintln!("warning: {warning}");
        }
    }
}
