//! Keybind values in both Lunar shapes, plus the V0 legacy flat form.
//!
//! [`KeyCombo`] is reused from [`crate::options::keybind`]: a canonical key name
//! plus shift/control/alt. This module adds the parts that are specific to the
//! keybind system:
//!
//! - [`parse_combo`] canonicalises through the 1.8.9 key table,
//! - [`combo_from_json`] / [`combo_to_json`] read and write the simple string and the
//!   `{value, shift, control, alt}` object,
//! - [`combo_from_legacy_flat`] / [`combo_to_legacy_flat`] handle the V0 document shape
//!   (`"toggleChat": "KEY_H"` with `toggleChatShift/Control/Alt` siblings),
//! - [`display_combo`] is Lunar's chip text.

use serde_json::{Map, Value};

pub use crate::options::keybind::{KeyCombo, KeyModifiers};

use super::keycode::{canonical_key_name, display_name, KEY_NONE};

/// The persisted shape of one keybind option.
///
/// `Simple` mirrors `SimpleKeybindOption` (a bare `KeyCode` string) and `Modifier`
/// mirrors `ModifierKeybindOption` (a `KeyCombo` object). The kind decides the
/// serialized form; both kinds can still carry modifiers in memory.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum KeybindKind {
    #[default]
    Simple,
    Modifier,
}

impl KeybindKind {
    pub const fn is_modifier(self) -> bool {
        matches!(self, KeybindKind::Modifier)
    }
}

/// Parses a keybind string: a bare key (`"KEY_Y"`, `"y"`, `"MOUSE_LEFT"`) or
/// modifiers joined with `+` (`"ctrl+shift+y"`).
pub fn parse_combo(text: &str) -> Option<KeyCombo> {
    let text = text.trim();
    if text.is_empty() {
        return Some(KeyCombo::none());
    }
    let mut modifiers = KeyModifiers::NONE;
    let mut key = None;
    for token in text.split('+') {
        let token = token.trim();
        if token.is_empty() {
            return None;
        }
        match token.to_ascii_lowercase().as_str() {
            "shift" => modifiers.shift = true,
            "ctrl" | "control" => modifiers.control = true,
            "alt" | "option" => modifiers.alt = true,
            _ => {
                if key.is_some() {
                    return None;
                }
                key = Some(canonical_key_name(token)?);
            }
        }
    }
    Some(KeyCombo {
        key: key?,
        modifiers,
    })
}

/// Reads a keybind from JSON: a string, or an object with `value` plus optional
/// `shift` / `control` / `alt`. Unknown object fields are ignored, matching the
/// document-level tolerance. A missing or malformed `value` fails closed.
pub fn combo_from_json(value: &Value) -> Option<KeyCombo> {
    match value {
        Value::String(text) => parse_combo(text),
        Value::Object(entries) => {
            let key = entries.get("value").or_else(|| entries.get("key"))?;
            let key = canonical_key_name(key.as_str()?)?;
            if key == KEY_NONE {
                return Some(KeyCombo::none());
            }
            let flag = |name: &str| entries.get(name).and_then(json_bool).unwrap_or(false);
            Some(KeyCombo {
                key,
                modifiers: KeyModifiers {
                    shift: flag("shift"),
                    control: flag("control") || flag("ctrl"),
                    alt: flag("alt"),
                },
            })
        }
        _ => None,
    }
}

/// Writes a keybind in its persisted shape.
///
/// `Simple` with no modifiers is the bare key string; everything else is the
/// `{value, shift?, control?, alt?}` object with unheld modifiers omitted.
pub fn combo_to_json(combo: &KeyCombo, kind: KeybindKind) -> Value {
    if kind == KeybindKind::Simple && combo.modifiers.is_empty() {
        Value::String(combo.key.clone())
    } else {
        serde_json::to_value(combo).unwrap_or(Value::Null)
    }
}

/// Reads the V0 flat form: `<id>` holds the key and `<id>Shift` / `<id>Control` /
/// `<id>Alt` hold the modifier flags, e.g.
/// `{"toggleChat": "KEY_H", "toggleChatShift": false}`.
///
/// An object at `<id>` is read as the V1 form instead. `KEY_NONE` always comes back
/// with no modifiers - a modifier without a key cannot fire.
pub fn combo_from_legacy_flat(entries: &Map<String, Value>, id: &str) -> Option<KeyCombo> {
    let base = entries.get(id)?;
    if base.is_object() {
        return combo_from_json(base);
    }
    let key = canonical_key_name(base.as_str()?)?;
    if key == KEY_NONE {
        return Some(KeyCombo::none());
    }
    let flag = |suffix: &str| {
        entries
            .get(&format!("{id}{suffix}"))
            .and_then(Value::as_bool)
            .unwrap_or(false)
    };
    Some(KeyCombo {
        key,
        modifiers: KeyModifiers {
            shift: flag("Shift"),
            control: flag("Control"),
            alt: flag("Alt"),
        },
    })
}

/// Writes the V0 flat form, all three modifier flags present so the document reads
/// the same whether or not the key is bound.
pub fn combo_to_legacy_flat(id: &str, combo: &KeyCombo) -> Map<String, Value> {
    let mut entries = Map::new();
    entries.insert(id.to_owned(), Value::String(combo.key.clone()));
    entries.insert(format!("{id}Shift"), Value::Bool(combo.modifiers.shift));
    entries.insert(format!("{id}Control"), Value::Bool(combo.modifiers.control));
    entries.insert(format!("{id}Alt"), Value::Bool(combo.modifiers.alt));
    entries
}

/// Lunar's chip text for a key: `CTRL + ` / `ALT + ` / `SHIFT + ` prefix, then the
/// key name. Like `ModifierKeybindOption.method17`, the prefix is an else-if chain,
/// so only the highest-priority held modifier is shown.
pub fn display_combo(combo: &KeyCombo) -> String {
    let prefix = if combo.modifiers.control {
        "CTRL + "
    } else if combo.modifiers.alt {
        "ALT + "
    } else if combo.modifiers.shift {
        "SHIFT + "
    } else {
        ""
    };
    format!("{prefix}{}", key_display_name(&combo.key))
}

/// [`display_name`] for an already-canonical key.
pub fn key_display_name(key: &str) -> String {
    display_name(key)
}

/// True when the key itself is `KEY_NONE`, ignoring modifiers. The clash engine uses
/// this: `KEY_NONE` never clashes, whatever flags ride on it.
pub fn key_is_none(combo: &KeyCombo) -> bool {
    combo.key == KEY_NONE
}

fn json_bool(value: &Value) -> Option<bool> {
    match value {
        Value::Bool(flag) => Some(*flag),
        Value::String(text) => match text.trim().to_ascii_lowercase().as_str() {
            "true" | "1" | "yes" | "on" => Some(true),
            "false" | "0" | "no" | "off" => Some(false),
            _ => None,
        },
        Value::Number(number) => number.as_i64().map(|value| value != 0),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn combo(key: &str, shift: bool, control: bool, alt: bool) -> KeyCombo {
        KeyCombo {
            key: key.to_owned(),
            modifiers: KeyModifiers {
                shift,
                control,
                alt,
            },
        }
    }

    #[test]
    fn parses_simple_key_forms() {
        assert_eq!(parse_combo("KEY_Y"), Some(combo("KEY_Y", false, false, false)));
        assert_eq!(parse_combo("y"), Some(combo("KEY_Y", false, false, false)));
        assert_eq!(parse_combo("F7"), Some(combo("KEY_F7", false, false, false)));
        assert_eq!(parse_combo("MOUSE_LEFT"), Some(combo("KEY_MOUSE1", false, false, false)));
        assert_eq!(parse_combo(""), Some(KeyCombo::none()));
        assert_eq!(parse_combo("none"), Some(KeyCombo::none()));
    }

    #[test]
    fn parses_modifier_forms() {
        assert_eq!(
            parse_combo("ctrl+shift+y"),
            Some(combo("KEY_Y", true, true, false))
        );
        assert_eq!(parse_combo("ALT+F4"), Some(combo("KEY_F4", false, false, true)));
        assert_eq!(
            parse_combo("shift+control+alt+KEY_SPACE"),
            Some(combo("KEY_SPACE", true, true, true))
        );
    }

    #[test]
    fn rejects_malformed_combos() {
        for bad in ["KEY_", "hello world", "y+z", "+", "shift+", "ctrl++y"] {
            assert_eq!(parse_combo(bad), None, "{bad}");
        }
    }

    #[test]
    fn reads_string_and_object_json_forms() {
        assert_eq!(
            combo_from_json(&json!("KEY_Y")),
            Some(combo("KEY_Y", false, false, false))
        );
        assert_eq!(
            combo_from_json(&json!({"value": "KEY_Y", "shift": true})),
            Some(combo("KEY_Y", true, false, false))
        );
        assert_eq!(
            combo_from_json(&json!({
                "alt": true,
                "shift": false,
                "control": true,
                "value": "KEY_Y",
                "futureField": {"nested": 1}
            })),
            Some(combo("KEY_Y", false, true, true))
        );
        assert_eq!(
            combo_from_json(&json!({"value": "KEY_NONE", "shift": true})),
            Some(KeyCombo::none())
        );
        assert_eq!(combo_from_json(&json!({"shift": true})), None);
        assert_eq!(combo_from_json(&json!({"value": "not a key"})), None);
        assert_eq!(combo_from_json(&json!(7)), None);
    }

    #[test]
    fn serializes_simple_and_modifier_shapes() {
        let y = combo("KEY_Y", false, false, false);
        assert_eq!(combo_to_json(&y, KeybindKind::Simple), json!("KEY_Y"));
        assert_eq!(
            combo_to_json(&y, KeybindKind::Modifier),
            json!({"value": "KEY_Y"})
        );
        let shifted = combo("KEY_Y", true, false, false);
        assert_eq!(
            combo_to_json(&shifted, KeybindKind::Modifier),
            json!({"value": "KEY_Y", "shift": true})
        );
        // A "simple" option that still carries modifiers keeps them in the object.
        assert_eq!(
            combo_to_json(&shifted, KeybindKind::Simple),
            json!({"value": "KEY_Y", "shift": true})
        );
    }

    #[test]
    fn v0_flat_form_reads_key_and_flags() {
        let entries = json!({
            "toggleChat": "KEY_H",
            "toggleChatShift": true,
            "toggleChatControl": false,
            "toggleChatAlt": true,
            "other": "KEY_Y"
        });
        let entries = entries.as_object().unwrap();
        assert_eq!(
            combo_from_legacy_flat(entries, "toggleChat"),
            Some(combo("KEY_H", true, false, true))
        );
        assert_eq!(
            combo_from_legacy_flat(entries, "other"),
            Some(combo("KEY_Y", false, false, false))
        );
        assert_eq!(combo_from_legacy_flat(entries, "missing"), None);
        // Missing flags default to false.
        let bare = json!({"bind": "KEY_Y"}).as_object().unwrap().clone();
        assert_eq!(
            combo_from_legacy_flat(&bare, "bind"),
            Some(combo("KEY_Y", false, false, false))
        );
        // KEY_NONE drops its modifiers.
        let unbound = json!({"bind": "KEY_NONE", "bindShift": true})
            .as_object()
            .unwrap()
            .clone();
        assert_eq!(combo_from_legacy_flat(&unbound, "bind"), Some(KeyCombo::none()));
    }

    #[test]
    fn v0_flat_form_round_trips_every_modifier_permutation() {
        for mask in 0..8u8 {
            let original = combo(
                "KEY_Y",
                mask & 1 != 0,
                mask & 2 != 0,
                mask & 4 != 0,
            );
            let flat = combo_to_legacy_flat("toggleChat", &original);
            assert_eq!(combo_from_legacy_flat(&flat, "toggleChat"), Some(original));
        }
    }

    #[test]
    fn display_follows_lunar_priority_order() {
        assert_eq!(display_combo(&combo("KEY_Y", false, false, false)), "Y");
        assert_eq!(display_combo(&combo("KEY_Y", true, false, false)), "SHIFT + Y");
        assert_eq!(display_combo(&combo("KEY_Y", false, true, false)), "CTRL + Y");
        assert_eq!(display_combo(&combo("KEY_Y", false, false, true)), "ALT + Y");
        // The else-if chain shows only the highest-priority modifier.
        assert_eq!(display_combo(&combo("KEY_Y", true, true, true)), "CTRL + Y");
        assert_eq!(display_combo(&combo("KEY_LMENU", false, false, false)), "LALT");
    }

    #[test]
    fn key_none_check_ignores_modifiers() {
        assert!(key_is_none(&KeyCombo::none()));
        assert!(key_is_none(&combo("KEY_NONE", true, true, true)));
        assert!(!key_is_none(&combo("KEY_Y", true, false, false)));
    }
}
