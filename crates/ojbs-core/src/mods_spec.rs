//! Lunar/Apollo mod-options spec model.
//!
//! `research/apollo/mod-options-full.json` is the documentation extract for Lunar's
//! mod list: a catalog of mods keyed by id, each with a list of configurable options.
//! It is documentation data, not user config, so this model is deliberately tolerant:
//! unknown JSON keys are ignored, unrecognised option types fall back to
//! [`OptionKind::Unknown`], and stringly-typed defaults are coerced to typed JSON
//! values where the kind lets us recover a boolean or a number.

use std::collections::HashSet;
use std::fmt;
use std::fs;
use std::io;
use std::path::Path;

use serde::de::{self, Deserializer};
use serde::ser::Serializer;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Number, Value};

/// Hard ceiling on mods in one catalog.
pub const MAX_MODS: usize = 512;
/// Hard ceiling on options in one mod.
pub const MAX_OPTIONS_PER_MOD: usize = 1024;
/// Hard ceiling on any single text field, counted in chars rather than bytes.
pub const MAX_TEXT_CHARS: usize = 4096;

#[derive(Debug)]
pub enum ModSpecError {
    /// The catalog file could not be read.
    Io(io::Error),
    /// The file was not valid JSON, or its shape did not fit the model.
    Json(serde_json::Error),
    /// A catalog cap ([`MAX_MODS`], [`MAX_OPTIONS_PER_MOD`], [`MAX_TEXT_CHARS`]) was exceeded.
    Limit(String),
    /// A mod id or an option key appeared twice.
    DuplicateId(String),
}

impl fmt::Display for ModSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ModSpecError::Io(e) => write!(f, "mod spec io error: {e}"),
            ModSpecError::Json(e) => write!(f, "mod spec json error: {e}"),
            ModSpecError::Limit(msg) => write!(f, "mod spec limit exceeded: {msg}"),
            ModSpecError::DuplicateId(id) => write!(f, "duplicate mod spec id: {id}"),
        }
    }
}

impl std::error::Error for ModSpecError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            ModSpecError::Io(e) => Some(e),
            ModSpecError::Json(e) => Some(e),
            _ => None,
        }
    }
}

impl From<io::Error> for ModSpecError {
    fn from(e: io::Error) -> Self {
        ModSpecError::Io(e)
    }
}

impl From<serde_json::Error> for ModSpecError {
    fn from(e: serde_json::Error) -> Self {
        ModSpecError::Json(e)
    }
}

/// The configurable type of one mod option.
///
/// Apollo type names map case-insensitively onto these; anything unseen keeps its
/// original spelling inside [`OptionKind::Unknown`] instead of failing the parse.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum OptionKind {
    Boolean,
    Integer,
    Float,
    String,
    Enum,
    Color,
    Keybind,
    List,
    Unknown(String),
}

impl OptionKind {
    /// Maps a raw type name (`"Boolean"`, `"Long"`, `"colour"`, ...) onto a kind.
    pub fn from_type_name(name: &str) -> Self {
        let trimmed = name.trim();
        match trimmed.to_ascii_lowercase().as_str() {
            "boolean" | "bool" => OptionKind::Boolean,
            "integer" | "int" | "long" | "short" | "byte" => OptionKind::Integer,
            "float" | "double" | "number" | "decimal" => OptionKind::Float,
            "string" | "text" => OptionKind::String,
            "enum" | "choice" | "select" | "dropdown" => OptionKind::Enum,
            "color" | "colour" => OptionKind::Color,
            "keybind" | "key" | "keybinding" | "hotkey" => OptionKind::Keybind,
            "list" | "array" | "multi" | "multiselect" => OptionKind::List,
            _ => OptionKind::Unknown(trimmed.to_string()),
        }
    }

    /// The canonical lowercase name, or the original spelling for an unknown kind.
    pub fn as_str(&self) -> &str {
        match self {
            OptionKind::Boolean => "boolean",
            OptionKind::Integer => "integer",
            OptionKind::Float => "float",
            OptionKind::String => "string",
            OptionKind::Enum => "enum",
            OptionKind::Color => "color",
            OptionKind::Keybind => "keybind",
            OptionKind::List => "list",
            OptionKind::Unknown(name) => name,
        }
    }
}

impl fmt::Display for OptionKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl Serialize for OptionKind {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.as_str())
    }
}

impl<'de> Deserialize<'de> for OptionKind {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Ok(OptionKind::from_type_name(&String::deserialize(deserializer)?))
    }
}

/// One configurable option of a mod.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModOptionSpec {
    /// Config key, e.g. `render-distance-lod`.
    pub key: String,
    /// Optional human name; Apollo's `constant` is not a display name, so it is ignored.
    pub name: Option<String>,
    pub description: Option<String>,
    pub kind: OptionKind,
    /// Default value, coerced from the source's string form where the kind allows.
    pub default: Option<Value>,
    /// Allowed values for enum-like options; empty when the source lists none.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub values: Vec<String>,
    pub min: Option<Value>,
    pub max: Option<Value>,
}

impl ModOptionSpec {
    /// True when the option has a default and it equals `candidate`.
    pub fn default_matches(&self, candidate: &Value) -> bool {
        self.default.as_ref() == Some(candidate)
    }
}

/// Raw option shape; every field other than `type` is optional so a partial or
/// future Apollo extract still parses.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawOption {
    #[serde(default)]
    key: Option<String>,
    #[serde(default)]
    config_key: Option<String>,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    display_name: Option<String>,
    #[serde(default)]
    description: Option<Value>,
    #[serde(default, rename = "type")]
    type_name: Option<String>,
    /// Our own serialized form writes `kind`; accepting it keeps catalogs round-trippable.
    #[serde(default)]
    kind: Option<String>,
    #[serde(default)]
    default: Option<Value>,
    #[serde(default)]
    values: Option<Vec<Value>>,
    #[serde(default)]
    min: Option<Value>,
    #[serde(default)]
    max: Option<Value>,
}

impl From<RawOption> for ModOptionSpec {
    fn from(raw: RawOption) -> Self {
        let key = raw.key.or(raw.config_key).unwrap_or_default();
        let values: Vec<String> = raw
            .values
            .unwrap_or_default()
            .iter()
            .filter_map(label_of)
            .collect();
        let type_name = raw.type_name.or(raw.kind);
        let mut kind = match type_name
            .as_deref()
            .map(str::trim)
            .filter(|name| !name.is_empty())
        {
            Some(name) => OptionKind::from_type_name(name),
            None => infer_kind_from_value(raw.default.as_ref()),
        };
        if !values.is_empty() && kind != OptionKind::List {
            kind = OptionKind::Enum;
        }
        if kind == OptionKind::String {
            if raw
                .default
                .as_ref()
                .and_then(Value::as_str)
                .map(is_hex_color)
                .unwrap_or(false)
            {
                kind = OptionKind::Color;
            } else if looks_like_keybind(&key) {
                kind = OptionKind::Keybind;
            }
        }
        let default = raw.default.map(|value| coerce_value(value, &kind));
        let min = raw.min.map(|value| coerce_value(value, &kind));
        let max = raw.max.map(|value| coerce_value(value, &kind));
        ModOptionSpec {
            key,
            name: raw.name.or(raw.display_name),
            description: text_of(raw.description),
            kind,
            default,
            values,
            min,
            max,
        }
    }
}

impl<'de> Deserialize<'de> for ModOptionSpec {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Ok(RawOption::deserialize(deserializer)?.into())
    }
}

/// One mod and its options.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModSpec {
    /// Stable catalog id, e.g. `armorstatus`; taken from the map key when present.
    pub id: String,
    /// Display name, e.g. `Armor Status`.
    pub name: String,
    pub description: Option<String>,
    pub category: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub options: Vec<ModOptionSpec>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawMod {
    #[serde(default)]
    id: Option<String>,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    display_name: Option<String>,
    /// The docs extract calls the display name `title`.
    #[serde(default)]
    title: Option<String>,
    #[serde(default)]
    description: Option<Value>,
    #[serde(default)]
    category: Option<Value>,
    #[serde(default)]
    options: Option<Vec<ModOptionSpec>>,
}

impl From<RawMod> for ModSpec {
    fn from(raw: RawMod) -> Self {
        ModSpec {
            id: raw.id.unwrap_or_default(),
            name: raw.name.or(raw.display_name).or(raw.title).unwrap_or_default(),
            description: text_of(raw.description),
            category: text_of(raw.category),
            options: raw.options.unwrap_or_default(),
        }
    }
}

impl<'de> Deserialize<'de> for ModSpec {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Ok(RawMod::deserialize(deserializer)?.into())
    }
}

/// One option whose configured value differs from its default.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModDiff {
    pub mod_id: String,
    pub key: String,
    pub default: Value,
    pub current: Value,
}

/// The whole mod-options catalog.
#[derive(Debug, Clone, PartialEq, Default, Serialize)]
pub struct ModCatalog {
    pub mods: Vec<ModSpec>,
}

impl ModCatalog {
    /// Reads and validates a catalog file.
    pub fn load(path: &Path) -> Result<Self, ModSpecError> {
        let text = fs::read_to_string(path)?;
        ModCatalog::from_str(&text)
    }

    /// Parses a catalog from JSON text. Accepts either the full Apollo shape
    /// (`{"mods": {id: mod, ...}}`) or a bare array of mods with ids.
    pub fn from_str(text: &str) -> Result<Self, ModSpecError> {
        // Research extracts are edited on Windows; tolerate a UTF-8 BOM like config.rs does.
        let text = text.strip_prefix('\u{feff}').unwrap_or(text);
        let value: Value = serde_json::from_str(text)?;
        ModCatalog::from_value(value)
    }

    fn from_value(value: Value) -> Result<Self, ModSpecError> {
        let mods = match value {
            Value::Array(items) => serde_json::from_value::<Vec<ModSpec>>(Value::Array(items))?,
            Value::Object(mut root) => {
                let Some(mods_value) = root.remove("mods") else {
                    return Err(shape_error("catalog root must contain a \"mods\" field"));
                };
                match mods_value {
                    Value::Array(_) => serde_json::from_value::<Vec<ModSpec>>(mods_value)?,
                    Value::Object(entries) => {
                        let mut mods = Vec::with_capacity(entries.len());
                        for (id, entry) in entries {
                            let mut spec: ModSpec = serde_json::from_value(entry)?;
                            // The map key is the catalog identity, not an optional field.
                            spec.id = id;
                            mods.push(spec);
                        }
                        mods
                    }
                    _ => return Err(shape_error("\"mods\" must be an object or an array")),
                }
            }
            _ => return Err(shape_error("catalog root must be an object or an array")),
        };
        ModCatalog::from_mods(mods)
    }

    fn from_mods(mods: Vec<ModSpec>) -> Result<Self, ModSpecError> {
        if mods.len() > MAX_MODS {
            return Err(ModSpecError::Limit(format!(
                "{} mods exceeds MAX_MODS {MAX_MODS}",
                mods.len()
            )));
        }
        let mut seen_mods = HashSet::with_capacity(mods.len());
        for spec in &mods {
            if spec.id.is_empty() {
                return Err(shape_error("mod id must not be empty"));
            }
            if !seen_mods.insert(spec.id.clone()) {
                return Err(ModSpecError::DuplicateId(spec.id.clone()));
            }
            check_text(&spec.id)?;
            check_text(&spec.name)?;
            check_optional_text(spec.description.as_deref())?;
            check_optional_text(spec.category.as_deref())?;
            if spec.options.len() > MAX_OPTIONS_PER_MOD {
                return Err(ModSpecError::Limit(format!(
                    "mod {} has {} options, MAX_OPTIONS_PER_MOD is {MAX_OPTIONS_PER_MOD}",
                    spec.id,
                    spec.options.len()
                )));
            }
            let mut seen_options = HashSet::with_capacity(spec.options.len());
            for option in &spec.options {
                if option.key.is_empty() {
                    return Err(shape_error(format!(
                        "mod {} has an option without a key",
                        spec.id
                    )));
                }
                if !seen_options.insert(option.key.clone()) {
                    return Err(ModSpecError::DuplicateId(format!(
                        "{}:{}",
                        spec.id, option.key
                    )));
                }
                check_text(&option.key)?;
                check_optional_text(option.name.as_deref())?;
                check_optional_text(option.description.as_deref())?;
                check_text(option.kind.as_str())?;
                for value in &option.values {
                    check_text(value)?;
                }
                check_value_text(option.default.as_ref())?;
                check_value_text(option.min.as_ref())?;
                check_value_text(option.max.as_ref())?;
            }
        }
        Ok(ModCatalog { mods })
    }

    /// Exact-id lookup.
    pub fn find(&self, id: &str) -> Option<&ModSpec> {
        self.mods.iter().find(|spec| spec.id == id)
    }

    /// Looks up one option by mod id and option key.
    pub fn option(&self, mod_id: &str, key: &str) -> Option<&ModOptionSpec> {
        self.find(mod_id)?
            .options
            .iter()
            .find(|option| option.key == key)
    }

    /// `{ mod_id: { option_key: default } }` for the whole catalog; options
    /// without a default are skipped.
    pub fn defaults_json(&self) -> Value {
        let mut mods = Map::new();
        for spec in &self.mods {
            let mut options = Map::new();
            for option in &spec.options {
                if let Some(default) = &option.default {
                    options.insert(option.key.clone(), default.clone());
                }
            }
            mods.insert(spec.id.clone(), Value::Object(options));
        }
        Value::Object(mods)
    }

    /// Lists catalog options whose configured value differs from the default.
    /// Unknown mods and keys in `configured` are ignored, and a `null` value is
    /// treated as "not set", matching how config merging keeps defaults.
    pub fn diff(&self, configured: &Value) -> Vec<ModDiff> {
        let mut diffs = Vec::new();
        for spec in &self.mods {
            let Some(section) = configured.get(spec.id.as_str()).and_then(Value::as_object) else {
                continue;
            };
            for option in &spec.options {
                let Some(default) = &option.default else {
                    continue;
                };
                let Some(current) = section.get(option.key.as_str()) else {
                    continue;
                };
                if current.is_null() || current == default {
                    continue;
                }
                diffs.push(ModDiff {
                    mod_id: spec.id.clone(),
                    key: option.key.clone(),
                    default: default.clone(),
                    current: current.clone(),
                });
            }
        }
        diffs
    }

    /// Catalog ids that correspond to a HUD registry entry. Ids are compared
    /// case-insensitively with separators removed, against both the catalog id
    /// and the display name, so `fps` matches `FPS` and `armor-status` matches
    /// `armorstatus`. Inert catalog rows (`implemented: false`) do not count:
    /// they mirror the catalog rather than covering it.
    pub fn hud_registry_overlap(&self, registry: &[crate::modules::ModuleDef]) -> Vec<String> {
        let wanted: HashSet<String> = registry
            .iter()
            .filter(|def| def.implemented)
            .map(|def| normalize_id(def.id))
            .collect();
        let mut seen = HashSet::new();
        let mut overlap = Vec::new();
        for spec in &self.mods {
            let matches = wanted.contains(&normalize_id(&spec.id))
                || wanted.contains(&normalize_id(&spec.name));
            if matches && seen.insert(spec.id.clone()) {
                overlap.push(spec.id.clone());
            }
        }
        overlap
    }
}

impl<'de> Deserialize<'de> for ModCatalog {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = Value::deserialize(deserializer)?;
        ModCatalog::from_value(value).map_err(|err| de::Error::custom(err))
    }
}

fn shape_error(message: impl Into<String>) -> ModSpecError {
    ModSpecError::Json(serde_json::Error::io(io::Error::new(
        io::ErrorKind::InvalidData,
        message.into(),
    )))
}

fn check_text(text: &str) -> Result<(), ModSpecError> {
    let chars = text.chars().count();
    if chars > MAX_TEXT_CHARS {
        return Err(ModSpecError::Limit(format!(
            "text of {chars} chars exceeds MAX_TEXT_CHARS {MAX_TEXT_CHARS}"
        )));
    }
    Ok(())
}

fn check_optional_text(text: Option<&str>) -> Result<(), ModSpecError> {
    match text {
        Some(text) => check_text(text),
        None => Ok(()),
    }
}

fn check_value_text(value: Option<&Value>) -> Result<(), ModSpecError> {
    match value {
        Some(Value::String(text)) => check_text(text),
        Some(Value::Array(items)) => {
            for item in items {
                check_value_text(Some(item))?;
            }
            Ok(())
        }
        Some(Value::Object(entries)) => {
            for (key, item) in entries {
                check_text(key)?;
                check_value_text(Some(item))?;
            }
            Ok(())
        }
        _ => Ok(()),
    }
}

/// Turns an optional JSON scalar into text without rejecting non-string shapes.
fn text_of(value: Option<Value>) -> Option<String> {
    match value? {
        Value::String(text) => Some(text),
        Value::Null => None,
        other => Some(other.to_string()),
    }
}

fn label_of(value: &Value) -> Option<String> {
    match value {
        Value::String(text) => Some(text.clone()),
        Value::Number(number) => Some(number.to_string()),
        Value::Bool(flag) => Some(flag.to_string()),
        Value::Null => None,
        other => Some(other.to_string()),
    }
}

fn infer_kind_from_value(value: Option<&Value>) -> OptionKind {
    match value {
        Some(Value::Bool(_)) => OptionKind::Boolean,
        Some(Value::Number(number)) if number.is_i64() || number.is_u64() => OptionKind::Integer,
        Some(Value::Number(_)) => OptionKind::Float,
        Some(Value::Array(_)) => OptionKind::List,
        Some(Value::String(text)) if is_hex_color(text) => OptionKind::Color,
        Some(Value::String(_)) => OptionKind::String,
        _ => OptionKind::Unknown(String::new()),
    }
}

/// Coerces the source's stringly-typed values into typed JSON where the kind
/// makes the intended type unambiguous (`"1.15F"` -> `1.15`, `"false"` -> `false`).
fn coerce_value(value: Value, kind: &OptionKind) -> Value {
    match kind {
        OptionKind::Boolean => {
            if let Value::String(text) = &value {
                if let Some(flag) = parse_bool(text) {
                    return Value::Bool(flag);
                }
            }
        }
        OptionKind::Integer => {
            if let Value::String(text) = &value {
                if let Some(number) = parse_i64(text) {
                    return Value::Number(number.into());
                }
            }
        }
        OptionKind::Float => {
            if let Value::String(text) = &value {
                if let Some(number) = parse_f64(text).and_then(Number::from_f64) {
                    return Value::Number(number);
                }
            }
        }
        OptionKind::List => {
            if let Value::String(text) = &value {
                if text.trim_start().starts_with('[') {
                    if let Ok(parsed) = serde_json::from_str::<Value>(text) {
                        return parsed;
                    }
                }
            }
        }
        _ => {}
    }
    value
}

fn parse_bool(text: &str) -> Option<bool> {
    match text.trim().to_ascii_lowercase().as_str() {
        "true" | "1" | "yes" | "on" => Some(true),
        "false" | "0" | "no" | "off" => Some(false),
        _ => None,
    }
}

fn parse_i64(text: &str) -> Option<i64> {
    let text = text.trim();
    let text = text.trim_end_matches(|c| c == 'l' || c == 'L');
    text.parse().ok()
}

fn parse_f64(text: &str) -> Option<f64> {
    let text = text.trim();
    let text = text.trim_end_matches(|c| matches!(c, 'f' | 'F' | 'd' | 'D'));
    text.parse().ok()
}

fn is_hex_color(text: &str) -> bool {
    let Some(rest) = text.trim().strip_prefix('#') else {
        return false;
    };
    matches!(rest.len(), 6 | 8) && rest.bytes().all(|b| b.is_ascii_hexdigit())
}

fn looks_like_keybind(key: &str) -> bool {
    let key = key.to_ascii_lowercase();
    key == "key" || key.ends_with("-key") || key.contains("keybind") || key.contains("hotkey")
}

fn normalize_id(text: &str) -> String {
    text.chars()
        .filter(|c| c.is_alphanumeric())
        .collect::<String>()
        .to_lowercase()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modules::REGISTRY;
    use serde_json::json;

    fn real_catalog_path() -> std::path::PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../research/apollo/mod-options-full.json")
    }

    fn real_catalog() -> Option<ModCatalog> {
        let path = real_catalog_path();
        if !path.exists() {
            eprintln!("skip: {} is not present", path.display());
            return None;
        }
        Some(ModCatalog::load(&path).expect("the real mod-options file parses"))
    }

    fn synthetic_catalog() -> ModCatalog {
        ModCatalog::from_str(
            r##"{
                "source": "test",
                "mods": {
                    "FPS": {
                        "displayName": "FPS",
                        "description": "Frames.",
                        "options": [
                            {"configKey":"enabled","type":"Boolean","default":"true","min":null,"max":null,"description":null},
                            {"configKey":"scale","type":"Float","default":"1.0F","min":"0.25F","max":"5.0F"},
                            {"configKey":"text-color","type":"String","default":"#FFFFFFFF"},
                            {"configKey":"mode","type":"String","default":"a","values":["a","b"]},
                            {"configKey":"mystery","type":"Wobble","default":"x"},
                            {"configKey":"no-default","type":"Boolean"},
                            {"configKey":"bind","type":"Keybind","default":"F7"},
                            {"configKey":"long-value","type":"Long","default":"75L","min":"0L","max":"500L"}
                        ]
                    },
                    "armorstatus": {
                        "displayName": "Armor Status",
                        "options": [
                            {"configKey":"enabled","type":"Boolean","default":"false"}
                        ]
                    },
                    "ghost": { "displayName": "Ghost", "options": [] }
                }
            }"##,
        )
        .expect("synthetic catalog parses")
    }

    #[test]
    fn option_kinds_parse_known_names_and_keep_unknown_ones() {
        for (name, want) in [
            ("Boolean", OptionKind::Boolean),
            ("bool", OptionKind::Boolean),
            ("Integer", OptionKind::Integer),
            ("Long", OptionKind::Integer),
            ("Float", OptionKind::Float),
            ("Double", OptionKind::Float),
            ("String", OptionKind::String),
            ("Enum", OptionKind::Enum),
            ("Color", OptionKind::Color),
            ("Keybind", OptionKind::Keybind),
            ("List", OptionKind::List),
        ] {
            assert_eq!(OptionKind::from_type_name(name), want, "kind for {name}");
        }
        assert_eq!(
            OptionKind::from_type_name("Wobble"),
            OptionKind::Unknown("Wobble".into())
        );
        assert_eq!(OptionKind::Boolean.as_str(), "boolean");
        assert_eq!(OptionKind::Unknown("Wobble".into()).as_str(), "Wobble");
        assert_eq!(OptionKind::from_type_name("").as_str(), "");

        let round: OptionKind = serde_json::from_str("\"Double\"").unwrap();
        assert_eq!(round, OptionKind::Float);
        assert_eq!(
            serde_json::to_string(&OptionKind::Color).unwrap(),
            "\"color\""
        );
    }

    #[test]
    fn real_catalog_parses_with_expected_counts() {
        let Some(catalog) = real_catalog() else {
            return;
        };
        assert_eq!(catalog.mods.len(), 99, "mod count");
        let options: usize = catalog.mods.iter().map(|m| m.options.len()).sum();
        assert_eq!(options, 1312, "option count");

        let enabled = catalog.option("fps", "enabled").expect("fps.enabled");
        assert_eq!(enabled.kind, OptionKind::Boolean);
        assert_eq!(enabled.default, Some(Value::Bool(false)));

        let scale = catalog.option("fps", "scale").expect("fps.scale");
        assert_eq!(scale.kind, OptionKind::Float);
        assert_eq!(scale.default, Some(json!(1.0)));
        assert_eq!(scale.min, Some(json!(0.25)));
        assert_eq!(scale.max, Some(json!(5.0)));

        let color = catalog.option("fps", "text-color").expect("fps.text-color");
        assert_eq!(color.kind, OptionKind::Color);
        assert_eq!(color.default, Some(Value::String("#FFFFFFFF".into())));

        let long = catalog
            .option("keystrokes", "key-fade-delay")
            .expect("keystrokes.key-fade-delay");
        assert_eq!(long.kind, OptionKind::Integer);
        assert_eq!(long.default, Some(json!(75)));

        for spec in &catalog.mods {
            assert!(!spec.id.is_empty());
            assert!(!spec.name.is_empty(), "{} has no name", spec.id);
            for option in &spec.options {
                assert!(!option.key.is_empty(), "{} has a keyless option", spec.id);
                assert!(
                    !matches!(option.kind, OptionKind::Unknown(_)),
                    "{}.{} has an unknown kind {:?}",
                    spec.id,
                    option.key,
                    option.kind
                );
            }
        }
    }

    #[test]
    fn real_catalog_defaults_diff_and_registry_overlap() {
        let Some(catalog) = real_catalog() else {
            return;
        };
        let defaults = catalog.defaults_json();
        assert_eq!(defaults.as_object().unwrap().len(), catalog.mods.len());
        let fps = defaults.get("fps").and_then(Value::as_object).unwrap();
        assert_eq!(fps.get("enabled"), Some(&Value::Bool(false)));
        assert_eq!(fps.get("scale"), Some(&json!(1.0)));

        assert!(catalog.diff(&defaults).is_empty());
        let diffs = catalog.diff(&json!({ "fps": { "enabled": true } }));
        assert_eq!(diffs.len(), 1);
        assert_eq!(diffs[0].mod_id, "fps");
        assert_eq!(diffs[0].key, "enabled");
        assert_eq!(diffs[0].default, Value::Bool(false));
        assert_eq!(diffs[0].current, Value::Bool(true));

        let overlap = catalog.hud_registry_overlap(REGISTRY);
        assert_eq!(overlap.len(), 16, "overlap: {overlap:?}");
        for want in [
            "armorstatus",
            "clock",
            "coordinates",
            "cps",
            "daycounter",
            "fps",
            "itemcounter",
            "keystrokes",
            "memory",
            "ping",
            "playtime",
            "potioncounter",
            "potioneffects",
            "saturation",
            "scoreboard",
            "serveraddress",
        ] {
            assert!(overlap.contains(&want.to_string()), "missing {want}");
        }
        assert!(!overlap.contains(&"hitbox".to_string()));
    }

    #[test]
    fn synthetic_catalog_models_options_and_defaults() {
        let catalog = synthetic_catalog();
        assert_eq!(catalog.mods.len(), 3);
        let fps = catalog.find("FPS").expect("FPS mod");
        assert_eq!(fps.name, "FPS");
        assert_eq!(fps.description.as_deref(), Some("Frames."));
        assert_eq!(fps.options.len(), 8);

        assert_eq!(
            catalog.option("FPS", "enabled").unwrap().default,
            Some(Value::Bool(true))
        );
        let scale = catalog.option("FPS", "scale").unwrap();
        assert_eq!(scale.kind, OptionKind::Float);
        assert_eq!(scale.default, Some(json!(1.0)));
        assert_eq!(scale.min, Some(json!(0.25)));
        assert_eq!(scale.max, Some(json!(5.0)));

        assert_eq!(
            catalog.option("FPS", "text-color").unwrap().kind,
            OptionKind::Color
        );
        let mode = catalog.option("FPS", "mode").unwrap();
        assert_eq!(mode.kind, OptionKind::Enum);
        assert_eq!(mode.values, vec!["a".to_string(), "b".to_string()]);
        assert_eq!(
            catalog.option("FPS", "mystery").unwrap().kind,
            OptionKind::Unknown("Wobble".into())
        );
        assert_eq!(
            catalog.option("FPS", "bind").unwrap().kind,
            OptionKind::Keybind
        );
        let long = catalog.option("FPS", "long-value").unwrap();
        assert_eq!(long.kind, OptionKind::Integer);
        assert_eq!(long.default, Some(json!(75)));
        assert_eq!(long.max, Some(json!(500)));

        assert_eq!(catalog.option("FPS", "no-default").unwrap().default, None);
        assert!(catalog.find("nope").is_none());
        assert!(catalog.option("nope", "enabled").is_none());
        assert!(catalog.option("FPS", "nope").is_none());

        let defaults = catalog.defaults_json();
        let fps_defaults = defaults.get("FPS").unwrap().as_object().unwrap();
        assert_eq!(fps_defaults.get("enabled"), Some(&Value::Bool(true)));
        assert!(!fps_defaults.contains_key("no-default"));
        assert!(defaults.get("ghost").unwrap().as_object().unwrap().is_empty());
    }

    #[test]
    fn diff_reports_only_changed_catalog_options() {
        let catalog = synthetic_catalog();
        let configured = json!({
            "FPS": { "enabled": false, "scale": 1.0, "text-color": "#00FF00", "unknown": 1 },
            "armorstatus": { "enabled": false },
            "ghost": { "whatever": null },
            "not-a-mod": { "enabled": true }
        });
        let diffs = catalog.diff(&configured);
        assert_eq!(diffs.len(), 2);
        assert_eq!(
            (diffs[0].mod_id.as_str(), diffs[0].key.as_str()),
            ("FPS", "enabled")
        );
        assert_eq!(diffs[0].default, Value::Bool(true));
        assert_eq!(diffs[0].current, Value::Bool(false));
        assert_eq!(
            (diffs[1].mod_id.as_str(), diffs[1].key.as_str()),
            ("FPS", "text-color")
        );

        // null means unset, and a wrong-shaped section is ignored rather than panicking.
        assert!(catalog.diff(&json!({ "FPS": { "enabled": null } })).is_empty());
        assert!(catalog.diff(&json!({ "FPS": 7 })).is_empty());
        assert!(catalog.diff(&json!({})).is_empty());
    }

    #[test]
    fn hud_overlap_matches_case_and_separators() {
        let catalog = synthetic_catalog();
        let overlap = catalog.hud_registry_overlap(REGISTRY);
        assert_eq!(overlap, vec!["FPS".to_string(), "armorstatus".to_string()]);
        assert!(catalog.hud_registry_overlap(&[]).is_empty());
    }

    #[test]
    fn malformed_input_is_rejected() {
        assert!(matches!(
            ModCatalog::from_str("{ nope"),
            Err(ModSpecError::Json(_))
        ));
        assert!(matches!(
            ModCatalog::from_str("\"loud\""),
            Err(ModSpecError::Json(_))
        ));
        assert!(matches!(
            ModCatalog::from_str(r#"{"mods": 7}"#),
            Err(ModSpecError::Json(_))
        ));
        assert!(matches!(
            ModCatalog::from_str(r#"{"nope": {}}"#),
            Err(ModSpecError::Json(_))
        ));
        assert!(matches!(
            ModCatalog::from_str(r#"{"mods":{"a":{"options":[{"type":"Boolean"}]}}}"#),
            Err(ModSpecError::Json(_))
        ));
        assert!(matches!(
            ModCatalog::from_str(r#"{"mods":[{"id":"a"},{"id":"a"}]}"#),
            Err(ModSpecError::DuplicateId(id)) if id == "a"
        ));
        assert!(matches!(
            ModCatalog::from_str(r#"{"mods":{"a":{"options":[{"key":"x"},{"key":"x"}]}}}"#),
            Err(ModSpecError::DuplicateId(id)) if id == "a:x"
        ));
        let empty: ModCatalog = ModCatalog::from_str(r#"{"mods":[]}"#).unwrap();
        assert!(empty.mods.is_empty());
    }

    #[test]
    fn caps_are_enforced() {
        let mods = |count: usize| {
            (0..count)
                .map(|i| format!(r#"{{"id":"m{i}"}}"#))
                .collect::<Vec<_>>()
                .join(",")
        };
        let over = format!(r#"{{"mods":[{}]}}"#, mods(MAX_MODS + 1));
        assert!(matches!(ModCatalog::from_str(&over), Err(ModSpecError::Limit(_))));
        let at = format!(r#"{{"mods":[{}]}}"#, mods(MAX_MODS));
        assert!(ModCatalog::from_str(&at).is_ok());

        let options = (0..=MAX_OPTIONS_PER_MOD)
            .map(|i| format!(r#"{{"key":"k{i}"}}"#))
            .collect::<Vec<_>>()
            .join(",");
        let over = format!(r#"{{"mods":{{"a":{{"options":[{options}]}}}}}}"#);
        assert!(matches!(ModCatalog::from_str(&over), Err(ModSpecError::Limit(_))));

        let long = "x".repeat(MAX_TEXT_CHARS + 1);
        let over = format!(r#"{{"mods":{{"a":{{"name":"{long}"}}}}}}"#);
        assert!(matches!(ModCatalog::from_str(&over), Err(ModSpecError::Limit(_))));

        // The cap counts chars, not UTF-8 bytes.
        let multibyte = "é".repeat(MAX_TEXT_CHARS);
        let at = format!(r#"{{"mods":{{"a":{{"name":"{multibyte}"}}}}}}"#);
        assert!(ModCatalog::from_str(&at).is_ok());
        let over = format!(r#"{{"mods":{{"a":{{"name":"{}"}}}}}}"#, "é".repeat(MAX_TEXT_CHARS + 1));
        assert!(matches!(ModCatalog::from_str(&over), Err(ModSpecError::Limit(_))));
    }

    #[test]
    fn unknown_keys_and_partial_fields_are_ignored() {
        let catalog = ModCatalog::from_str(
            r#"{
                "source": "x",
                "extracted": "y",
                "flavor": {"a": 1},
                "mods": {
                    "a": {
                        "displayName": "A",
                        "classPrefix": "ModA",
                        "docsUrl": "https://example.invalid",
                        "future": [1, 2],
                        "options": [
                            {
                                "configKey": "x",
                                "constant": "ModA.X",
                                "type": "Boolean",
                                "default": "true",
                                "min": null,
                                "max": null,
                                "description": null,
                                "extra": "ignored"
                            }
                        ]
                    }
                }
            }"#,
        )
        .unwrap();
        assert_eq!(catalog.mods.len(), 1);
        let option = catalog.option("a", "x").unwrap();
        assert_eq!(option.default, Some(Value::Bool(true)));
        assert_eq!(option.min, None);
        assert_eq!(option.max, None);
        assert_eq!(option.description, None);
    }

    #[test]
    fn docs_style_aliases_are_understood() {
        let catalog = ModCatalog::from_str(
            r#"{"mods":{"2ditems":{"title":"2D Items","options":[{"key":"enabled","type":"Boolean","default":"false"}]}}}"#,
        )
        .unwrap();
        let spec = catalog.find("2ditems").unwrap();
        assert_eq!(spec.name, "2D Items");
        assert_eq!(
            catalog.option("2ditems", "enabled").unwrap().default,
            Some(Value::Bool(false))
        );
    }

    #[test]
    fn catalog_round_trips_through_json() {
        let catalog = synthetic_catalog();
        let text = serde_json::to_string(&catalog).unwrap();
        let back = ModCatalog::from_str(&text).unwrap();
        assert_eq!(back.mods.len(), catalog.mods.len());
        for spec in &catalog.mods {
            assert_eq!(back.find(&spec.id), Some(spec));
        }
    }

    #[test]
    fn missing_file_is_an_io_error() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/definitely-missing.json");
        assert!(!path.exists());
        assert!(matches!(ModCatalog::load(&path), Err(ModSpecError::Io(_))));
    }

    #[test]
    fn option_helpers_compare_defaults() {
        let catalog = synthetic_catalog();
        let option = catalog.option("FPS", "enabled").unwrap();
        assert!(option.default_matches(&Value::Bool(true)));
        assert!(!option.default_matches(&Value::Bool(false)));
        let no_default = catalog.option("FPS", "no-default").unwrap();
        assert!(!no_default.default_matches(&Value::Null));
    }
}
