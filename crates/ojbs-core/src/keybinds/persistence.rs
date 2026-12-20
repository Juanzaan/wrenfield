//! The keybinds JSON document.
//!
//! One document per scope, mirroring Lunar's files: a flat map for
//! `controls.json`, a `{"options": {...}}` tree for `mods/<MOD>.json`, and
//! `version` / `coreVersion` metadata beside them. The document keeps every entry it
//! reads - known or not - so a file written by a newer build survives a load/save
//! round trip. Values are only written when they differ from the default
//! (`AbstractOption.method1`), and saves go through a sibling temporary file and a
//! rename.

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde_json::Value;

use super::combo::{
    alternatives_from_json, alternatives_to_json, KeyCombo, KeybindAlternatives, KeybindKind,
};

/// A JSON object of keybind values, order-independent and lossless for unknown
/// fields.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct KeybindsDocument {
    entries: BTreeMap<String, Value>,
}

impl KeybindsDocument {
    pub fn new() -> Self {
        Self::default()
    }

    /// Wraps a JSON object. A non-object value is an empty document - nothing in it
    /// can be a keybind, and callers that need strictness use [`KeybindsDocument::load`].
    pub fn from_json(value: &Value) -> Self {
        match value {
            Value::Object(entries) => KeybindsDocument {
                entries: entries
                    .iter()
                    .map(|(key, value)| (key.clone(), value.clone()))
                    .collect(),
            },
            _ => KeybindsDocument::default(),
        }
    }

    /// Parses JSON text, tolerating a UTF-8 BOM.
    pub fn from_str(text: &str) -> Result<Self, serde_json::Error> {
        let text = text.strip_prefix('\u{feff}').unwrap_or(text);
        let value: Value = serde_json::from_str(text)?;
        Ok(KeybindsDocument::from_json(&value))
    }

    pub fn to_json(&self) -> Value {
        Value::Object(
            self.entries
                .iter()
                .map(|(key, value)| (key.clone(), value.clone()))
                .collect(),
        )
    }

    pub fn to_json_string(&self) -> String {
        serde_json::to_string(&self.to_json()).expect("a JSON value always serializes")
    }

    /// Reads a file. A missing file is an error; use [`KeybindsDocument::load_or_default`]
    /// when absence means "no overrides".
    ///
    /// Unlike [`KeybindsDocument::from_json`], a file whose root is not a JSON object is an
    /// error: silently treating a corrupt controls file as "no overrides" would drop every
    /// user bind on the next save.
    pub fn load(path: &Path) -> io::Result<Self> {
        let text = fs::read_to_string(path)?;
        let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
        let value: Value = serde_json::from_str(text)
            .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
        match value {
            Value::Object(_) => Ok(KeybindsDocument::from_json(&value)),
            _ => Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "keybinds document root must be a JSON object",
            )),
        }
    }

    pub fn load_or_default(path: &Path) -> io::Result<Self> {
        match KeybindsDocument::load(path) {
            Ok(document) => Ok(document),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(KeybindsDocument::default()),
            Err(error) => Err(error),
        }
    }

    /// Atomic save: write a sibling `.tmp`, then rename it over the target. Parent
    /// directories are created first.
    pub fn save_atomic(&self, path: &Path) -> io::Result<()> {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent)?;
            }
        }
        let mut tmp = path.as_os_str().to_owned();
        tmp.push(".tmp");
        let tmp = PathBuf::from(tmp);
        fs::write(&tmp, self.to_json_string())?;
        match fs::rename(&tmp, path) {
            Ok(()) => Ok(()),
            Err(first) => {
                // A reader holding the target open can block the replace on Windows;
                // retry once after clearing it, and never leave the temp behind.
                let cleared = fs::remove_file(path).is_ok() || !path.exists();
                if cleared && fs::rename(&tmp, path).is_ok() {
                    Ok(())
                } else {
                    let _ = fs::remove_file(&tmp);
                    Err(first)
                }
            }
        }
    }

    pub fn get_raw(&self, id: &str) -> Option<&Value> {
        self.entries.get(id)
    }

    /// The first alternative as a combo, for the legacy single-value callers.
    /// [`KeybindsDocument::get_alternatives`] is the lossless read.
    pub fn get(&self, id: &str) -> Option<KeyCombo> {
        self.get_alternatives(id)
            .and_then(|alternatives| alternatives.primary().cloned())
    }

    /// The full bind at `id`: one or more alternative chords.
    pub fn get_alternatives(&self, id: &str) -> Option<KeybindAlternatives> {
        self.entries.get(id).and_then(alternatives_from_json)
    }

    pub fn set_raw(&mut self, id: impl Into<String>, value: Value) -> Option<Value> {
        self.entries.insert(id.into(), value)
    }

    pub fn remove(&mut self, id: &str) -> Option<Value> {
        self.entries.remove(id)
    }

    /// Writes a bind only when it differs from the default; a default value removes
    /// the entry instead. Accepts a `KeyCombo` or a `KeybindAlternatives` for both
    /// the value and the default. Returns whether something was written.
    pub fn set<V, D>(&mut self, id: &str, value: V, kind: KeybindKind, default: D) -> bool
    where
        V: Into<KeybindAlternatives>,
        D: Into<KeybindAlternatives>,
    {
        let value = value.into();
        let default = default.into();
        if value == default {
            self.entries.remove(id);
            false
        } else {
            self.entries
                .insert(id.to_owned(), alternatives_to_json(&value, kind));
            true
        }
    }

    /// Merges another document into this one. Objects merge recursively, so a
    /// nested `options` map keeps entries only one side knows about; everything
    /// else is replaced by the incoming value.
    pub fn merge(&mut self, other: &KeybindsDocument) {
        for (key, incoming) in &other.entries {
            match self.entries.get_mut(key) {
                Some(existing) => merge_value(existing, incoming),
                None => {
                    self.entries.insert(key.clone(), incoming.clone());
                }
            }
        }
    }

    pub fn merge_json(&mut self, value: &Value) {
        self.merge(&KeybindsDocument::from_json(value));
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn ids(&self) -> impl Iterator<Item = &str> {
        self.entries.keys().map(String::as_str)
    }
}

fn merge_value(existing: &mut Value, incoming: &Value) {
    match (existing, incoming) {
        (Value::Object(base), Value::Object(overlay)) => {
            for (key, value) in overlay {
                match base.get_mut(key) {
                    Some(existing) => merge_value(existing, value),
                    None => {
                        base.insert(key.clone(), value.clone());
                    }
                }
            }
        }
        (existing, incoming) => *existing = incoming.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::sync::atomic::{AtomicU64, Ordering};

    fn parse(text: &str) -> KeyCombo {
        super::super::combo::parse_combo(text).unwrap()
    }

    fn temp_dir(tag: &str) -> PathBuf {
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let count = COUNTER.fetch_add(1, Ordering::Relaxed);
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|duration| duration.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!(
            "ojbs-keybinds-{tag}-{}-{count}-{nanos}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn non_default_values_are_written_and_defaults_removed() {
        let mut document = KeybindsDocument::new();
        let none = KeyCombo::none();
        let y = parse("KEY_Y");
        assert!(document.set("zoomToggleKeybind", &y, KeybindKind::Modifier, &none));
        assert_eq!(
            document.get_raw("zoomToggleKeybind"),
            Some(&json!({"value": "KEY_Y"}))
        );
        assert_eq!(document.get("zoomToggleKeybind"), Some(y.clone()));
        // Writing the default back removes the key.
        assert!(!document.set("zoomToggleKeybind", &none, KeybindKind::Modifier, &none));
        assert!(document.get_raw("zoomToggleKeybind").is_none());
        assert!(document.is_empty());
    }

    #[test]
    fn simple_binds_persist_as_strings() {
        let mut document = KeybindsDocument::new();
        let y = parse("KEY_Y");
        assert!(document.set("modMenu", &y, KeybindKind::Simple, &KeyCombo::none()));
        assert_eq!(document.get_raw("modMenu"), Some(&json!("KEY_Y")));
        assert_eq!(document.get("modMenu"), Some(y));
    }

    #[test]
    fn multi_key_chords_persist_as_chord_text() {
        let mut document = KeybindsDocument::new();
        let chord = parse("ctrl+k+l");
        assert!(document.set("bind", &chord, KeybindKind::Modifier, &KeyCombo::none()));
        assert_eq!(
            document.get_raw("bind"),
            Some(&json!({"value": "KEY_K+KEY_L", "control": true}))
        );
        let back = document.get("bind").unwrap();
        assert_eq!(back.key_list(), ["KEY_K", "KEY_L"]);
        assert!(back.modifiers.control);
    }

    #[test]
    fn alternatives_persist_both_forms() {
        let mut document = KeybindsDocument::new();
        let alternatives = super::super::combo::parse_alternatives("a, ctrl+b").unwrap();
        assert!(document.set(
            "bind",
            &alternatives,
            KeybindKind::Modifier,
            &KeybindAlternatives::default()
        ));
        assert_eq!(document.get_raw("bind"), Some(&json!("KEY_A, CTRL+KEY_B")));
        assert_eq!(document.get_alternatives("bind"), Some(alternatives.clone()));
        // The legacy single-value read sees the primary chord.
        assert_eq!(document.get("bind").unwrap().key, "KEY_A");
        // Writing the default back removes the entry.
        assert!(!document.set(
            "bind",
            &alternatives,
            KeybindKind::Modifier,
            &alternatives
        ));
        assert!(document.get_raw("bind").is_none());
    }

    #[test]
    fn legacy_single_key_json_loads_unchanged() {
        let document = KeybindsDocument::from_str(
            r#"{
                "modMenu": "KEY_Y",
                "zoomToggleKeybind": {"value": "KEY_Z", "shift": true},
                "friendMenuKey": "SHIFT+TAB"
            }"#,
        )
        .unwrap();
        assert_eq!(document.get("modMenu").unwrap().key, "KEY_Y");
        let zoom = document.get("zoomToggleKeybind").unwrap();
        assert_eq!(zoom.key, "KEY_Z");
        assert!(zoom.modifiers.shift);
        let friend = document.get("friendMenuKey").unwrap();
        assert_eq!(friend.key, "KEY_TAB");
        assert!(friend.modifiers.shift);
        // Re-saving keeps the same shapes.
        let reparsed = KeybindsDocument::from_str(&document.to_json_string()).unwrap();
        assert_eq!(reparsed, document);
    }

    #[test]
    fn document_round_trips_unknown_fields() {
        let text = r#"{
            "version": 44,
            "coreVersion": 4,
            "futureThing": {"nested": [1, true, "x"]},
            "zoomToggleKeybind": {"value": "KEY_Y", "shift": true}
        }"#;
        let document = KeybindsDocument::from_str(text).unwrap();
        assert_eq!(document.len(), 4);
        assert_eq!(
            document.get("zoomToggleKeybind"),
            Some(KeyCombo {
                key: "KEY_Y".to_owned(),
                modifiers: super::super::combo::KeyModifiers {
                    shift: true,
                    ..Default::default()
                }
            })
        );
        let reparsed = KeybindsDocument::from_str(&document.to_json_string()).unwrap();
        assert_eq!(reparsed, document);
        assert_eq!(document.get_raw("futureThing"), Some(&json!({"nested": [1, true, "x"]})));
    }

    #[test]
    fn merge_keeps_unknown_fields_and_deep_merges_objects() {
        let mut base = KeybindsDocument::from_str(
            r#"{
                "version": 44,
                "unknown": {"keep": true},
                "options": {"a": "KEY_A", "b": "KEY_B"},
                "overridden": "KEY_C"
            }"#,
        )
        .unwrap();
        let incoming = KeybindsDocument::from_str(
            r#"{
                "options": {"b": "KEY_Z", "c": "KEY_D"},
                "overridden": "KEY_E",
                "new": 1
            }"#,
        )
        .unwrap();
        base.merge(&incoming);
        assert_eq!(base.get_raw("version"), Some(&json!(44)));
        assert_eq!(base.get_raw("unknown"), Some(&json!({"keep": true})));
        assert_eq!(
            base.get_raw("options"),
            Some(&json!({"a": "KEY_A", "b": "KEY_Z", "c": "KEY_D"}))
        );
        assert_eq!(base.get_raw("overridden"), Some(&json!("KEY_E")));
        assert_eq!(base.get_raw("new"), Some(&json!(1)));
    }

    #[test]
    fn merge_json_works_on_parsed_values() {
        let mut document = KeybindsDocument::new();
        document.merge_json(&json!({"a": "KEY_A"}));
        document.merge_json(&json!({"b": "KEY_B", "a": "KEY_C"}));
        assert_eq!(document.get_raw("a"), Some(&json!("KEY_C")));
        assert_eq!(document.get_raw("b"), Some(&json!("KEY_B")));
    }

    #[test]
    fn malformed_values_stay_raw_but_read_as_none() {
        let document = KeybindsDocument::from_str(r#"{"broken": {"value": "not a key"}}"#).unwrap();
        assert_eq!(document.get("broken"), None);
        assert!(document.get_raw("broken").is_some());
    }

    #[test]
    fn non_object_json_is_an_empty_document() {
        assert_eq!(KeybindsDocument::from_json(&json!([1, 2])), KeybindsDocument::default());
        assert_eq!(KeybindsDocument::from_json(&json!("x")), KeybindsDocument::default());
    }

    #[test]
    fn atomic_save_load_round_trip() {
        let dir = temp_dir("save");
        let path = dir.join("nested").join("keybinds.json");
        let mut document = KeybindsDocument::new();
        document.set(
            "zoomToggleKeybind",
            &parse("shift+KEY_Y"),
            KeybindKind::Modifier,
            &KeyCombo::none(),
        );
        let _ = document.set_raw("version", json!(44));
        document.save_atomic(&path).unwrap();        assert!(!dir.join("nested").join("keybinds.json.tmp").exists());
        assert_eq!(KeybindsDocument::load(&path).unwrap(), document);
        // A second save replaces the first one.
        document.set(
            "zoomToggleKeybind",
            &parse("KEY_Z"),
            KeybindKind::Modifier,
            &KeyCombo::none(),
        );
        document.save_atomic(&path).unwrap();
        assert_eq!(KeybindsDocument::load(&path).unwrap(), document);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn missing_files_are_default_only_through_load_or_default() {
        let dir = temp_dir("missing");
        let path = dir.join("nope.json");
        assert_eq!(KeybindsDocument::load(&path).unwrap_err().kind(), io::ErrorKind::NotFound);
        assert_eq!(KeybindsDocument::load_or_default(&path).unwrap(), KeybindsDocument::default());
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn load_rejects_a_non_object_document() {
        let dir = temp_dir("non-object");
        let path = dir.join("keybinds.json");
        fs::write(&path, "[1,2]").unwrap();
        assert_eq!(
            KeybindsDocument::load(&path).unwrap_err().kind(),
            io::ErrorKind::InvalidData
        );
        // The tolerant text entry point keeps accepting it.
        assert_eq!(
            KeybindsDocument::from_str("[1,2]").unwrap(),
            KeybindsDocument::default()
        );
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn bom_prefixed_files_load() {
        let dir = temp_dir("bom");
        let path = dir.join("keybinds.json");
        fs::write(&path, "\u{feff}{\"a\":\"KEY_A\"}").unwrap();
        let document = KeybindsDocument::load(&path).unwrap();
        assert_eq!(document.get_raw("a"), Some(&json!("KEY_A")));
        fs::remove_dir_all(&dir).unwrap();
    }
}
