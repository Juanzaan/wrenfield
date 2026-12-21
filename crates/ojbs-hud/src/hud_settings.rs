//! Persisted per-element HUD configuration.
//!
//! The editor edits a live [`Config`]; this document is what survives a restart.
//! It is versioned (`version`), bounded (element/option counts, string lengths,
//! offsets, scale) and tolerant: unknown fields at the document and element level
//! are kept verbatim so a newer build's file survives an older one. Every named
//! field a row does not carry falls back to Lunar's own constructor defaults from
//! `research/data/lunar-hud-defaults.json` (through [`crate::lunar_defaults`]).
//!
//! Saves are atomic: a sibling `.tmp` file is written and synced, the previous
//! document is copied to `<path>.bak`, and the temp file is renamed over the
//! target.

use std::collections::BTreeMap;
use std::fmt;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use ojbs_core::{Anchor, Config, ModuleConfig};
use serde_json::{Map, Value};

use crate::editor::{MAX_SCALE, MIN_SCALE};
use crate::hud::{lunar_anchor, set_lunar_anchor, LunarAnchor};
use crate::hud_style::{DEFAULT_BACKGROUND, DEFAULT_BORDER, DEFAULT_SHADOW};
use crate::lunar_defaults;

/// Current document schema version.
pub const SETTINGS_VERSION: u32 = 1;
/// Default file name beside the overlay's `config.json`.
pub const SETTINGS_FILE_NAME: &str = "hud-settings.json";
/// Most elements one document may carry.
pub const MAX_ELEMENTS: usize = 512;
/// Most module-specific options one element may carry.
pub const MAX_OPTIONS: usize = 64;
/// Most unknown fields kept at one level.
pub const MAX_EXTRA_FIELDS: usize = 64;
/// Longest id, style or option string kept.
pub const MAX_STRING_CHARS: usize = 256;
/// Largest serialised array/object option value kept, in bytes.
pub const MAX_OPTION_VALUE_BYTES: usize = 4096;
/// Most items kept inside one array/object option value.
pub const MAX_CONTAINER_ITEMS: usize = 64;
/// Offsets are user data, but a runaway value would overflow the anchor math.
pub const POSITION_LIMIT: i32 = 1_000_000;

/// Option keys carried by named [`ElementSettings`] fields instead of `options`.
pub const NAMED_OPTION_KEYS: &[&str] = &[
    "scale",
    "background",
    "border",
    "textShadow",
    "chroma",
    "style",
];

const ELEMENT_KEYS: &[&str] = &[
    "enabled",
    "anchor",
    "dx",
    "dy",
    "scale",
    "background",
    "border",
    "textShadow",
    "chroma",
    "style",
    "options",
];

/// One element's persisted configuration.
///
/// `None` means the document does not say; readers fall back to Lunar's JSON
/// default for that element. `extra` keeps fields this build does not know.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ElementSettings {
    pub enabled: Option<bool>,
    pub anchor: Option<String>,
    pub dx: Option<i32>,
    pub dy: Option<i32>,
    pub scale: Option<f32>,
    pub background: Option<bool>,
    pub border: Option<bool>,
    pub text_shadow: Option<bool>,
    pub chroma: Option<bool>,
    /// The element's `style` option (Lunar's per-element style id).
    pub style: Option<String>,
    /// Module-specific options not carried by a named field.
    pub options: BTreeMap<String, Value>,
    /// Unknown fields, kept verbatim across a load/save.
    pub extra: BTreeMap<String, Value>,
}

impl ElementSettings {
    /// Lunar's constructor defaults for an element, from the checked-in table.
    pub fn lunar_default(id: &str) -> Self {
        let mut entry = if let Some(kind) = crate::editor_catalog::kind_for_row(id) {
            let state = crate::editor_catalog::ElementState::lunar_default(kind);
            ElementSettings {
                enabled: Some(state.enabled),
                anchor: Some(state.anchor.id().to_string()),
                dx: Some(state.dx),
                dy: Some(state.dy),
                scale: Some(state.scale),
                background: Some(state.background),
                border: Some(state.border),
                text_shadow: Some(state.shadow),
                chroma: Some(state.chroma),
                style: None,
                options: kind
                    .lunar_id()
                    .map(lunar_defaults::option_defaults)
                    .unwrap_or_default(),
                extra: BTreeMap::new(),
            }
        } else if let Some(default) = lunar_defaults::defaults_for(id) {
            let (dx, dy) = default.offsets_or_default();
            ElementSettings {
                enabled: Some(default.enabled_or_default()),
                anchor: Some(default.anchor_or_default().id().to_string()),
                dx: Some(dx),
                dy: Some(dy),
                scale: Some(default.scale.unwrap_or(1.0)),
                background: default.background,
                border: default.border,
                text_shadow: default.shadow,
                chroma: default.chroma,
                style: None,
                options: lunar_defaults::twin(id)
                    .map(lunar_defaults::option_defaults)
                    .unwrap_or_default(),
                extra: BTreeMap::new(),
            }
        } else {
            ElementSettings {
                enabled: Some(false),
                anchor: Some(LunarAnchor::default().id().to_string()),
                dx: Some(0),
                dy: Some(0),
                scale: Some(1.0),
                background: Some(DEFAULT_BACKGROUND),
                border: Some(DEFAULT_BORDER),
                text_shadow: Some(DEFAULT_SHADOW),
                chroma: Some(false),
                style: None,
                options: BTreeMap::new(),
                extra: BTreeMap::new(),
            }
        };
        entry.strip_named_options();
        entry
    }

    /// The element's values as a live config row sets them.
    pub fn from_module(module: &ModuleConfig) -> Self {
        let mut options = BTreeMap::new();
        for (key, value) in &module.options {
            if NAMED_OPTION_KEYS.contains(&key.as_str()) {
                continue;
            }
            if let Some(value) = bounded_value(value) {
                options.insert(key.clone(), value);
            }
        }
        ElementSettings {
            enabled: Some(module.enabled),
            anchor: Some(lunar_anchor(module).id().to_string()),
            dx: Some(module.dx.clamp(-POSITION_LIMIT, POSITION_LIMIT)),
            dy: Some(module.dy.clamp(-POSITION_LIMIT, POSITION_LIMIT)),
            scale: Some(
                module
                    .option_f32("scale")
                    .unwrap_or(1.0)
                    .clamp(MIN_SCALE, MAX_SCALE),
            ),
            background: module.option_bool("background"),
            border: module.option_bool("border"),
            text_shadow: module.option_bool("textShadow"),
            chroma: module.option_bool("chroma"),
            style: module.option_str("style").map(bounded_string),
            options,
            extra: BTreeMap::new(),
        }
    }

    /// Writes every value this entry carries onto `module`.
    ///
    /// Named fields win over an `options` entry with the same key, so a
    /// hand-edited document can never disagree with itself.
    pub fn apply_to(&self, module: &mut ModuleConfig) {
        for (key, value) in &self.options {
            if NAMED_OPTION_KEYS.contains(&key.as_str()) {
                continue;
            }
            module.options.insert(key.clone(), value.clone());
        }
        if let Some(enabled) = self.enabled {
            module.enabled = enabled;
        }
        if let Some(anchor) = self.anchor.as_deref().and_then(LunarAnchor::from_id) {
            set_lunar_anchor(module, anchor);
        }
        if let Some(dx) = self.dx {
            module.dx = dx.clamp(-POSITION_LIMIT, POSITION_LIMIT);
        }
        if let Some(dy) = self.dy {
            module.dy = dy.clamp(-POSITION_LIMIT, POSITION_LIMIT);
        }
        if let Some(scale) = self.scale {
            let scale = if scale.is_finite() {
                scale.clamp(MIN_SCALE, MAX_SCALE)
            } else {
                1.0
            };
            module
                .options
                .insert("scale".into(), Value::from(scale as f64));
        }
        for (key, value) in [
            ("background", self.background),
            ("border", self.border),
            ("textShadow", self.text_shadow),
            ("chroma", self.chroma),
        ] {
            if let Some(value) = value {
                module.options.insert(key.into(), Value::Bool(value));
            }
        }
        if let Some(style) = &self.style {
            module
                .options
                .insert("style".into(), Value::String(style.clone()));
        }
    }

    /// A complete config row: Lunar's row for the element, then this entry.
    pub fn to_module(&self, id: &str) -> ModuleConfig {
        let mut module = if let Some(kind) = crate::editor_catalog::kind_for_row(id) {
            crate::editor_catalog::ElementState::lunar_default(kind).to_module()
        } else if let Some(module) = lunar_defaults::module_config(id) {
            module
        } else {
            ModuleConfig {
                enabled: false,
                keybind: String::new(),
                anchor: Anchor::TopLeft,
                dx: 0,
                dy: 0,
                options: BTreeMap::new(),
            }
        };
        if let Some(lunar_id) = lunar_defaults::twin(id)
            .or_else(|| crate::editor_catalog::kind_for_row(id).and_then(|k| k.lunar_id()))
        {
            for (key, value) in lunar_defaults::option_defaults(lunar_id) {
                if NAMED_OPTION_KEYS.contains(&key.as_str()) {
                    continue;
                }
                module.options.entry(key).or_insert(value);
            }
        }
        self.apply_to(&mut module);
        module
    }

    fn strip_named_options(&mut self) {
        self.options
            .retain(|key, _| !NAMED_OPTION_KEYS.contains(&key.as_str()));
    }

    fn from_json(value: &Value) -> Option<Self> {
        let map = value.as_object()?;
        let mut entry = ElementSettings {
            enabled: map.get("enabled").and_then(Value::as_bool),
            anchor: map
                .get("anchor")
                .and_then(Value::as_str)
                .map(bounded_string)
                .filter(|id| LunarAnchor::from_id(id).is_some()),
            dx: map.get("dx").and_then(as_offset),
            dy: map.get("dy").and_then(as_offset),
            scale: map
                .get("scale")
                .and_then(Value::as_f64)
                .map(|v| v as f32)
                .filter(|v| v.is_finite())
                .map(|v| v.clamp(MIN_SCALE, MAX_SCALE)),
            background: map.get("background").and_then(Value::as_bool),
            border: map.get("border").and_then(Value::as_bool),
            text_shadow: map.get("textShadow").and_then(Value::as_bool),
            chroma: map.get("chroma").and_then(Value::as_bool),
            style: map.get("style").and_then(Value::as_str).map(bounded_string),
            options: BTreeMap::new(),
            extra: BTreeMap::new(),
        };
        if let Some(options) = map.get("options").and_then(Value::as_object) {
            for (key, value) in options.iter().take(MAX_OPTIONS) {
                if !valid_key(key) {
                    continue;
                }
                if let Some(value) = bounded_value(value) {
                    entry.options.insert(key.clone(), value);
                }
            }
        }
        for (key, value) in map {
            if ELEMENT_KEYS.contains(&key.as_str()) || entry.extra.len() >= MAX_EXTRA_FIELDS {
                continue;
            }
            if !valid_key(key) {
                continue;
            }
            if let Some(value) = bounded_value(value) {
                entry.extra.insert(key.clone(), value);
            }
        }
        Some(entry)
    }

    fn to_json(&self) -> Value {
        let mut map = Map::new();
        if let Some(value) = self.enabled {
            map.insert("enabled".into(), Value::Bool(value));
        }
        if let Some(value) = &self.anchor {
            map.insert("anchor".into(), Value::String(value.clone()));
        }
        if let Some(value) = self.dx {
            map.insert("dx".into(), Value::from(value));
        }
        if let Some(value) = self.dy {
            map.insert("dy".into(), Value::from(value));
        }
        if let Some(value) = self.scale {
            map.insert("scale".into(), Value::from(value as f64));
        }
        for (key, value) in [
            ("background", self.background),
            ("border", self.border),
            ("textShadow", self.text_shadow),
            ("chroma", self.chroma),
        ] {
            if let Some(value) = value {
                map.insert(key.into(), Value::Bool(value));
            }
        }
        if let Some(value) = &self.style {
            map.insert("style".into(), Value::String(value.clone()));
        }
        if !self.options.is_empty() {
            map.insert(
                "options".into(),
                Value::Object(self.options.iter().map(|(k, v)| (k.clone(), v.clone())).collect()),
            );
        }
        for (key, value) in &self.extra {
            map.entry(key.clone()).or_insert_with(|| value.clone());
        }
        Value::Object(map)
    }
}

/// The whole persisted document: a schema version, one entry per element and
/// any fields a newer build wrote.
#[derive(Debug, Clone, PartialEq)]
pub struct HudSettings {
    pub version: u32,
    pub elements: BTreeMap<String, ElementSettings>,
    /// Unknown top-level fields, kept verbatim across a load/save.
    pub extra: BTreeMap<String, Value>,
}

impl Default for HudSettings {
    fn default() -> Self {
        HudSettings {
            version: SETTINGS_VERSION,
            elements: BTreeMap::new(),
            extra: BTreeMap::new(),
        }
    }
}

impl HudSettings {
    /// The document for a live config: every row captured, unknown fields from a
    /// previously loaded document kept.
    pub fn from_config(cfg: &Config) -> Self {
        let mut settings = HudSettings::default();
        settings.capture(cfg);
        settings
    }

    /// Re-reads every config row into the document.
    ///
    /// Per-element unknown fields survive for ids that still exist; top-level
    /// unknown fields always survive.
    pub fn capture(&mut self, cfg: &Config) {
        let mut elements = BTreeMap::new();
        for (id, module) in cfg.modules.iter().take(MAX_ELEMENTS) {
            let mut entry = ElementSettings::from_module(module);
            if let Some(previous) = self.elements.get(id) {
                entry.extra = previous.extra.clone();
            }
            elements.insert(id.clone(), entry);
        }
        self.elements = elements;
    }

    /// Applies every entry onto the live config, materialising rows the editor
    /// knows about but the config does not carry yet.
    pub fn apply(&self, cfg: &mut Config) {
        for (id, entry) in &self.elements {
            if let Some(module) = cfg.modules.get_mut(id) {
                entry.apply_to(module);
                continue;
            }
            if let Some(kind) = crate::editor_catalog::kind_for_row(id) {
                let module = crate::editor_catalog::ensure_row(cfg, kind);
                entry.apply_to(module);
                continue;
            }
            if ojbs_core::find(id).is_some() || crate::hud_extras::extra_def(id).is_some() {
                cfg.modules.insert(id.clone(), entry.to_module(id));
            }
        }
    }

    pub fn element(&self, id: &str) -> Option<&ElementSettings> {
        self.elements.get(id)
    }

    /// One element's Lunar constructor defaults, resolved from the table.
    pub fn element_default(id: &str) -> ElementSettings {
        ElementSettings::lunar_default(id)
    }

    /// Parses a document. Structural garbage is an error; the caller decides
    /// whether to fall back to defaults ([`Self::load_or_default`]).
    pub fn parse(text: &str) -> Result<Self, SettingsError> {
        let text = text.strip_prefix('\u{feff}').unwrap_or(text);
        let root: Value = serde_json::from_str(text)?;
        let map = root
            .as_object()
            .ok_or(SettingsError::Shape("settings root must be a JSON object"))?;
        let version = match map.get("version") {
            None => SETTINGS_VERSION,
            Some(value) => value
                .as_u64()
                .filter(|v| *v <= u64::from(u32::MAX))
                .map(|v| v as u32)
                .ok_or(SettingsError::Shape("version must be a non-negative integer"))?,
        };
        if version == 0 || version > SETTINGS_VERSION {
            return Err(SettingsError::UnsupportedVersion(version));
        }
        let mut elements = BTreeMap::new();
        if let Some(value) = map.get("elements") {
            let rows = value
                .as_object()
                .ok_or(SettingsError::Shape("elements must be a JSON object"))?;
            for (id, value) in rows {
                if elements.len() >= MAX_ELEMENTS {
                    break;
                }
                if !valid_key(id) {
                    continue;
                }
                if let Some(entry) = ElementSettings::from_json(value) {
                    elements.insert(id.clone(), entry);
                }
            }
        }
        let mut extra = BTreeMap::new();
        for (key, value) in map {
            if key == "version" || key == "elements" || extra.len() >= MAX_EXTRA_FIELDS {
                continue;
            }
            if let Some(value) = bounded_value(value) {
                extra.insert(key.clone(), value);
            }
        }
        Ok(HudSettings {
            version,
            elements,
            extra,
        })
    }

    pub fn to_json(&self) -> Value {
        let mut map = Map::new();
        map.insert("version".into(), Value::from(self.version));
        map.insert(
            "elements".into(),
            Value::Object(
                self.elements
                    .iter()
                    .map(|(id, entry)| (id.clone(), entry.to_json()))
                    .collect(),
            ),
        );
        for (key, value) in &self.extra {
            map.entry(key.clone()).or_insert_with(|| value.clone());
        }
        Value::Object(map)
    }

    pub fn to_json_string(&self) -> String {
        let mut text =
            serde_json::to_string_pretty(&self.to_json()).expect("settings serialisation cannot fail");
        text.push('\n');
        text
    }

    pub fn load(path: &Path) -> Result<Self, SettingsError> {
        let text = fs::read_to_string(path)?;
        Self::parse(&text)
    }

    /// Loads a document, falling back to the empty default on a missing,
    /// unreadable or malformed file. The warning is for the caller to log; the
    /// file is left untouched.
    pub fn load_or_default(path: &Path) -> (Self, Option<String>) {
        match fs::read_to_string(path) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => (Self::default(), None),
            Err(e) => (
                Self::default(),
                Some(format!("read {}: {e}", path.display())),
            ),
            Ok(text) => match Self::parse(&text) {
                Ok(settings) => (settings, None),
                Err(e) => (
                    Self::default(),
                    Some(format!("{}: {e}", path.display())),
                ),
            },
        }
    }

    /// Atomic save with a backup of the previous document.
    pub fn save(&self, path: &Path) -> io::Result<()> {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent)?;
            }
        }
        let tmp = with_suffix(path, ".tmp");
        {
            let mut file = fs::File::create(&tmp)?;
            file.write_all(self.to_json_string().as_bytes())?;
            file.sync_all()?;
        }
        if path.is_file() {
            fs::copy(path, with_suffix(path, ".bak"))?;
        }
        match fs::rename(&tmp, path) {
            Ok(()) => Ok(()),
            Err(e) => {
                let _ = fs::remove_file(&tmp);
                Err(e)
            }
        }
    }
}

/// `path` with `suffix` appended to its file name (`hud-settings.json.bak`).
pub fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(suffix);
    PathBuf::from(name)
}

/// Why a settings document could not be read.
#[derive(Debug)]
pub enum SettingsError {
    Io(io::Error),
    Json(serde_json::Error),
    /// The document parsed but has the wrong shape.
    Shape(&'static str),
    /// A version this build does not understand.
    UnsupportedVersion(u32),
}

impl fmt::Display for SettingsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SettingsError::Io(e) => write!(f, "{e}"),
            SettingsError::Json(e) => write!(f, "{e}"),
            SettingsError::Shape(why) => write!(f, "{why}"),
            SettingsError::UnsupportedVersion(v) => {
                write!(f, "unsupported settings version {v} (this build reads {SETTINGS_VERSION})")
            }
        }
    }
}

impl std::error::Error for SettingsError {}

impl From<io::Error> for SettingsError {
    fn from(e: io::Error) -> Self {
        SettingsError::Io(e)
    }
}

impl From<serde_json::Error> for SettingsError {
    fn from(e: serde_json::Error) -> Self {
        SettingsError::Json(e)
    }
}

fn valid_key(key: &str) -> bool {
    !key.is_empty() && key.chars().count() <= MAX_STRING_CHARS && !key.chars().any(char::is_control)
}

fn bounded_string(text: &str) -> String {
    text.chars().take(MAX_STRING_CHARS).collect()
}

/// Keeps one option/extra value only when it is small and well-formed.
fn bounded_value(value: &Value) -> Option<Value> {
    match value {
        Value::Null => None,
        Value::Bool(_) => Some(value.clone()),
        Value::Number(number) => number
            .as_f64()
            .filter(|v| v.is_finite())
            .map(|_| value.clone()),
        Value::String(text) => Some(Value::String(bounded_string(text))),
        Value::Array(items) => {
            if items.len() > MAX_CONTAINER_ITEMS {
                return None;
            }
            let size = serde_json::to_string(value).ok()?.len();
            (size <= MAX_OPTION_VALUE_BYTES).then(|| value.clone())
        }
        Value::Object(map) => {
            if map.len() > MAX_CONTAINER_ITEMS {
                return None;
            }
            let size = serde_json::to_string(value).ok()?.len();
            (size <= MAX_OPTION_VALUE_BYTES).then(|| value.clone())
        }
    }
}

fn as_offset(value: &Value) -> Option<i32> {
    let raw = match value {
        Value::Number(number) => number
            .as_i64()
            .or_else(|| number.as_f64().map(|v| v.round() as i64)),
        Value::String(text) => text.trim().parse::<i64>().ok(),
        _ => None,
    }?;
    Some(raw.clamp(i64::from(-POSITION_LIMIT), i64::from(POSITION_LIMIT)) as i32)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::{Debounce, SAVE_DEBOUNCE};
    use std::time::{Duration, Instant};

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "ojbs-hud-settings-{}-{name}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn edited_config() -> Config {
        let mut cfg = Config::new();
        let m = cfg.modules.get_mut("fps").unwrap();
        m.enabled = true;
        set_lunar_anchor(m, LunarAnchor::BottomRight);
        m.dx = 17;
        m.dy = -9;
        for (key, value) in [
            ("scale", Value::from(1.5)),
            ("background", Value::Bool(false)),
            ("border", Value::Bool(true)),
            ("textShadow", Value::Bool(false)),
            ("chroma", Value::Bool(true)),
            ("style", Value::String("modern".into())),
            ("reverseOrder", Value::Bool(true)),
            ("roundedCorners", Value::Bool(false)),
        ] {
            m.options.insert(key.into(), value);
        }
        cfg
    }

    #[test]
    fn round_trips_every_edited_field() {
        let cfg = edited_config();
        let mut original = HudSettings::default();
        original.capture(&cfg);

        let text = original.to_json_string();
        let parsed = HudSettings::parse(&text).unwrap();
        assert_eq!(parsed, original, "a load/save cycle is lossless");
        assert_eq!(parsed.version, SETTINGS_VERSION);

        let mut restored = Config::new();
        parsed.apply(&mut restored);
        let m = restored.module("fps").unwrap();
        let edited = cfg.module("fps").unwrap();
        assert_eq!(m.enabled, edited.enabled);
        assert_eq!(lunar_anchor(m), lunar_anchor(edited));
        assert_eq!((m.dx, m.dy), (edited.dx, edited.dy));
        assert_eq!(m.option_f32("scale"), Some(1.5));
        assert_eq!(m.option_bool("background"), Some(false));
        assert_eq!(m.option_bool("border"), Some(true));
        assert_eq!(m.option_bool("textShadow"), Some(false));
        assert_eq!(m.option_bool("chroma"), Some(true));
        assert_eq!(m.option_str("style"), Some("modern"));
        assert_eq!(m.option_bool("reverseOrder"), Some(true));
        assert_eq!(m.option_bool("roundedCorners"), Some(false));
    }

    #[test]
    fn unknown_fields_survive_a_round_trip_and_capture() {
        let text = r#"{
            "version": 1,
            "futureTop": {"a": 1},
            "elements": {
                "fps": {
                    "enabled": true,
                    "customField": "keep",
                    "options": {"reverseOrder": true, "mystery": [1, 2]}
                }
            }
        }"#;
        let mut doc = HudSettings::parse(text).unwrap();
        assert!(doc.extra.contains_key("futureTop"));
        let entry = doc.element("fps").unwrap();
        assert_eq!(entry.extra.get("customField"), Some(&Value::String("keep".into())));
        assert_eq!(
            entry.options.get("mystery"),
            Some(&serde_json::json!([1, 2]))
        );

        // Capture over a live row keeps the unknown element field.
        doc.capture(&Config::new());
        assert!(doc.element("fps").unwrap().extra.contains_key("customField"));

        let again = HudSettings::parse(&doc.to_json_string()).unwrap();
        assert_eq!(again, doc);
        assert!(again.extra.contains_key("futureTop"));
    }

    #[test]
    fn malformed_input_fails_closed_to_defaults() {
        for bad in ["not json", "{", "[]", r#"{"version": "one"}"#, r#"{"version": 0}"#, r#"{"version": 999}"#, r#"{"elements": 3}"#] {
            assert!(HudSettings::parse(bad).is_err(), "{bad} must not parse");
        }
        assert_eq!(HudSettings::parse("{}").unwrap(), HudSettings::default());

        let dir = temp_dir("malformed");
        let path = dir.join(SETTINGS_FILE_NAME);
        fs::write(&path, "{ this is not json").unwrap();
        let (doc, warning) = HudSettings::load_or_default(&path);
        assert_eq!(doc, HudSettings::default());
        assert!(warning.is_some(), "the caller is told why defaults are in use");
        assert_eq!(fs::read_to_string(&path).unwrap(), "{ this is not json", "the bad file is untouched");

        let (missing, warning) = HudSettings::load_or_default(&dir.join("absent.json"));
        assert_eq!(missing, HudSettings::default());
        assert!(warning.is_none());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn save_is_atomic_with_a_backup() {
        let dir = temp_dir("save");
        let path = dir.join(SETTINGS_FILE_NAME);

        let mut doc = HudSettings::default();
        doc.capture(&Config::new());
        doc.save(&path).unwrap();
        let first = fs::read_to_string(&path).unwrap();
        assert!(!with_suffix(&path, ".tmp").exists(), "no temp file is left behind");

        doc.capture(&edited_config());
        doc.save(&path).unwrap();
        let second = fs::read_to_string(&path).unwrap();
        assert_ne!(first, second);
        assert_eq!(
            fs::read_to_string(with_suffix(&path, ".bak")).unwrap(),
            first,
            "the previous document is the backup"
        );
        assert_eq!(HudSettings::load(&path).unwrap(), doc);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn values_are_bounded() {
        let text = r#"{
            "version": 1,
            "elements": {
                "fps": {"dx": 999999999, "dy": -999999999, "scale": 50.0},
                "cps": {"scale": -3.0, "anchor": "notAnAnchor"}
            }
        }"#;
        let doc = HudSettings::parse(text).unwrap();
        let fps = doc.element("fps").unwrap();
        assert_eq!(fps.dx, Some(POSITION_LIMIT));
        assert_eq!(fps.dy, Some(-POSITION_LIMIT));
        assert_eq!(fps.scale, Some(MAX_SCALE));
        let cps = doc.element("cps").unwrap();
        assert_eq!(cps.scale, Some(MIN_SCALE));
        assert_eq!(cps.anchor, None, "an unknown anchor is dropped");

        // Element count is capped.
        let mut elements = Map::new();
        for i in 0..(MAX_ELEMENTS + 10) {
            elements.insert(format!("element{i}"), Value::Object(Map::new()));
        }
        let mut root = Map::new();
        root.insert("version".into(), Value::from(1));
        root.insert("elements".into(), Value::Object(elements));
        let doc = HudSettings::parse(&Value::Object(root).to_string()).unwrap();
        assert_eq!(doc.elements.len(), MAX_ELEMENTS);
    }

    #[test]
    fn per_element_defaults_come_from_the_lunar_table() {
        use crate::hud_style::{DEFAULT_BACKGROUND, DEFAULT_BORDER, DEFAULT_SHADOW};

        for id in ["fps", "clock"] {
            let entry = ElementSettings::lunar_default(id);
            let default = lunar_defaults::defaults_for(id).unwrap();
            assert_eq!(entry.enabled, Some(default.enabled_or_default()), "{id} enabled");
            assert_eq!(
                entry.anchor.as_deref(),
                Some(default.anchor_or_default().id()),
                "{id} anchor"
            );
            assert_eq!(entry.dx, Some(default.offsets_or_default().0), "{id} dx");
            assert_eq!(entry.dy, Some(default.offsets_or_default().1), "{id} dy");
            assert_eq!(entry.scale, Some(default.scale.unwrap_or(1.0)), "{id} scale");
            assert_eq!(
                entry.background.unwrap_or(DEFAULT_BACKGROUND),
                default.background.unwrap_or(DEFAULT_BACKGROUND),
                "{id} background"
            );
            assert_eq!(
                entry.border.unwrap_or(DEFAULT_BORDER),
                default.border.unwrap_or(DEFAULT_BORDER),
                "{id} border"
            );
            assert_eq!(
                entry.text_shadow.unwrap_or(DEFAULT_SHADOW),
                default.shadow.unwrap_or(DEFAULT_SHADOW),
                "{id} text shadow"
            );
            assert_eq!(entry.chroma, default.chroma, "{id} chroma");
        }

        // A raster-only row defaults from the same table through the catalog.
        let kind = crate::editor_catalog::kind_for_row("TAB_LIST").expect("TAB_LIST is a row");
        let state = crate::editor_catalog::ElementState::lunar_default(kind);
        let entry = ElementSettings::lunar_default("TAB_LIST");
        assert_eq!(entry.enabled, Some(state.enabled));
        assert_eq!(entry.anchor.as_deref(), Some(state.anchor.id()));
        assert_eq!((entry.dx, entry.dy), (Some(state.dx), Some(state.dy)));
        assert_eq!(entry.scale, Some(state.scale));
        assert_eq!(entry.background, Some(state.background));
        assert_eq!(entry.chroma, Some(state.chroma));

        // Module-specific options are Lunar's declared option defaults.
        let fps = ElementSettings::lunar_default("fps");
        assert_eq!(
            fps.options.get("reverseOrder"),
            Some(&Value::Bool(false)),
            "FPS's own option comes from the table"
        );
        assert!(!fps.options.contains_key("scale"), "named fields are not duplicated");
    }

    #[test]
    fn save_debounce_is_trailing_edge() {
        let t0 = Instant::now();
        let mut debounce = Debounce::default();
        debounce.mark(t0);
        assert!(!debounce.due(t0 + SAVE_DEBOUNCE - Duration::from_millis(1)));
        assert!(debounce.pending());
        debounce.mark(t0 + Duration::from_millis(100));
        assert!(!debounce.due(t0 + Duration::from_millis(100) + SAVE_DEBOUNCE - Duration::from_millis(1)));
        assert!(debounce.due(t0 + Duration::from_millis(100) + SAVE_DEBOUNCE));
        assert!(!debounce.due(t0 + Duration::from_secs(5)), "fires once");
        assert!(!debounce.pending());
    }
}
