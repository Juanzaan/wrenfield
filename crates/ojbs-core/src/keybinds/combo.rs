//! Keybind values in both Lunar shapes, plus the V0 legacy flat form.
//!
//! [`KeyCombo`] is reused from [`crate::options::keybind`]: a canonical chord -
//! one or more value keys in press order plus shift/control/alt - and
//! [`KeybindAlternatives`] is the comma-separated list of chords. This module
//! adds the parts that are specific to the keybind system:
//!
//! - [`parse_combo`] canonicalises through the 1.8.9 key table,
//! - [`combo_from_json`] / [`combo_to_json`] read and write the simple string and the
//!   `{value, shift, control, alt}` object,
//! - [`alternatives_from_json`] / [`alternatives_to_json`] do the same for a bind with
//!   several alternatives,
//! - [`combo_from_legacy_flat`] / [`combo_to_legacy_flat`] handle the V0 document shape
//!   (`"toggleChat": "KEY_H"` with `toggleChatShift/Control/Alt` siblings),
//! - [`display_combo`] is Lunar's chip text.

use serde_json::{Map, Value};

pub use crate::options::keybind::{
    KeyCombo, KeyModifiers, KeybindAlternatives, ALTERNATIVE_SEPARATOR, KEY_SEPARATOR,
    MAX_ALTERNATIVES, MAX_CHORD_KEYS,
};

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

/// Canonicalises one chord through the 1.8.9 key table. Returns `None` when any
/// value key is not a key the game has.
fn canonical_chord(combo: &KeyCombo) -> Option<KeyCombo> {
    let mut keys: Vec<String> = Vec::new();
    for key in combo.keys() {
        let key = canonical_key_name(key)?;
        if key != KEY_NONE && !keys.contains(&key) {
            keys.push(key);
        }
    }
    if keys.is_empty() {
        return Some(KeyCombo::none());
    }
    if keys.len() > MAX_CHORD_KEYS {
        return None;
    }
    Some(KeyCombo {
        key: keys.join("+"),
        modifiers: combo.modifiers,
    })
}

/// Canonicalises every chord of a bind through the key table, deduping
/// alternatives. Returns `None` when any chord holds an unknown key.
fn canonical_alternatives(alternatives: &KeybindAlternatives) -> Option<KeybindAlternatives> {
    let mut out = KeybindAlternatives::new();
    for chord in alternatives.chords() {
        out.push(canonical_chord(chord)?);
    }
    Some(out)
}

/// Parses a keybind string: a bare key (`"KEY_Y"`, `"y"`, `"MOUSE_LEFT"`),
/// modifiers joined with `+` (`"ctrl+shift+y"`), or a multi-key chord
/// (`"ctrl+k+l"`), canonicalised through the 1.8.9 key table.
pub fn parse_combo(text: &str) -> Option<KeyCombo> {
    let text = text.trim();
    if text.is_empty() {
        return Some(KeyCombo::none());
    }
    canonical_chord(&KeyCombo::parse(text)?)
}

/// Parses comma-separated alternatives (`"a, ctrl+b"`), each chord
/// canonicalised through the key table.
pub fn parse_alternatives(text: &str) -> Option<KeybindAlternatives> {
    let text = text.trim();
    if text.is_empty() {
        return Some(KeybindAlternatives::new());
    }
    let mut out = KeybindAlternatives::new();
    for part in text.split(ALTERNATIVE_SEPARATOR) {
        let part = part.trim();
        if part.is_empty() {
            continue;
        }
        out.push(parse_combo(part)?);
    }
    Some(out)
}

/// Reads a keybind from JSON: a string, an array of key names, or an object
/// with `value` plus optional `shift` / `control` / `alt`. Unknown object
/// fields are ignored, matching the document-level tolerance. A missing or
/// malformed `value` fails closed.
pub fn combo_from_json(value: &Value) -> Option<KeyCombo> {
    canonical_chord(&KeyCombo::from_json(value)?)
}

/// Reads a bind from JSON: comma-separated text, one combo value, or an array
/// of combo values, each canonicalised through the key table.
pub fn alternatives_from_json(value: &Value) -> Option<KeybindAlternatives> {
    canonical_alternatives(&KeybindAlternatives::from_json(value)?)
}

/// Writes a keybind in its persisted shape.
///
/// `Simple` with no modifiers is the bare key string; everything else is the
/// `{value, shift?, control?, alt?}` object with unheld modifiers omitted. A
/// multi-key chord writes its canonical text in `value` (`"KEY_K+KEY_L"`).
pub fn combo_to_json(combo: &KeyCombo, kind: KeybindKind) -> Value {
    if kind == KeybindKind::Simple && combo.modifiers.is_empty() {
        Value::String(combo.key.clone())
    } else {
        serde_json::to_value(combo).unwrap_or(Value::Null)
    }
}

/// Writes a bind in its persisted shape: the legacy single-combo form for one
/// alternative, canonical comma-separated text for several, and the unbound
/// combo for none.
pub fn alternatives_to_json(alternatives: &KeybindAlternatives, kind: KeybindKind) -> Value {
    match alternatives.chords() {
        [] => combo_to_json(&KeyCombo::none(), kind),
        [one] => combo_to_json(one, kind),
        _ => Value::String(alternatives.canonical_text()),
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
    if base.is_object() || base.is_array() {
        return combo_from_json(base);
    }
    let combo = parse_combo(base.as_str()?)?;
    if combo.is_unbound() {
        return Some(KeyCombo::none());
    }
    let flag = |suffix: &str| {
        entries
            .get(&format!("{id}{suffix}"))
            .and_then(Value::as_bool)
            .unwrap_or(false)
    };
    Some(KeyCombo {
        key: combo.key,
        modifiers: KeyModifiers {
            shift: flag("Shift"),
            control: flag("Control"),
            alt: flag("Alt"),
        },
    })
}

/// Reads the V0 flat form as a bind. V0 predates alternatives, so the base field
/// is one chord; a `<id>Alternatives` text written by
/// [`alternatives_to_legacy_flat`] restores the full list.
pub fn alternatives_from_legacy_flat(
    entries: &Map<String, Value>,
    id: &str,
) -> Option<KeybindAlternatives> {
    if let Some(Value::String(text)) = entries.get(&format!("{id}Alternatives")) {
        if let Some(alternatives) = parse_alternatives(text) {
            return Some(alternatives);
        }
    }
    combo_from_legacy_flat(entries, id).map(KeybindAlternatives::from_combo)
}

/// Writes the V0 flat form, all three modifier flags present so the document reads
/// the same whether or not the key is bound. A bind with alternatives writes its
/// primary chord - V0 cannot express the rest - and the full text under
/// `<id>Alternatives` so nothing is lost.
pub fn combo_to_legacy_flat(id: &str, combo: &KeyCombo) -> Map<String, Value> {
    let mut entries = Map::new();
    entries.insert(id.to_owned(), Value::String(combo.key.clone()));
    entries.insert(format!("{id}Shift"), Value::Bool(combo.modifiers.shift));
    entries.insert(format!("{id}Control"), Value::Bool(combo.modifiers.control));
    entries.insert(format!("{id}Alt"), Value::Bool(combo.modifiers.alt));
    entries
}

/// [`combo_to_legacy_flat`] for a bind with alternatives.
pub fn alternatives_to_legacy_flat(
    id: &str,
    alternatives: &KeybindAlternatives,
) -> Map<String, Value> {
    let primary = alternatives.primary().cloned().unwrap_or_else(KeyCombo::none);
    let mut entries = combo_to_legacy_flat(id, &primary);
    if alternatives.len() > 1 {
        entries.insert(
            format!("{id}Alternatives"),
            Value::String(alternatives.canonical_text()),
        );
    }
    entries
}

/// Lunar's chip text for a key: `CTRL + ` / `ALT + ` / `SHIFT + ` prefix, then the
/// key name. Like `ModifierKeybindOption.method17`, the prefix is an else-if chain,
/// so only the highest-priority held modifier is shown. Chord keys are joined with
/// `" + "`.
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
    let keys: Vec<String> = combo.keys().map(display_name).collect();
    let keys = if keys.is_empty() {
        display_name(KEY_NONE)
    } else {
        keys.join(" + ")
    };
    format!("{prefix}{keys}")
}

/// Chip text for a whole bind: alternatives joined with `", "`, `NONE` unbound.
pub fn display_alternatives(alternatives: &KeybindAlternatives) -> String {
    if alternatives.is_empty() {
        return display_name(KEY_NONE);
    }
    alternatives
        .chords()
        .iter()
        .map(display_combo)
        .collect::<Vec<_>>()
        .join(", ")
}

/// [`display_name`] for an already-canonical key.
pub fn key_display_name(key: &str) -> String {
    display_name(key)
}

/// True when the chord holds no real key, ignoring modifiers. The clash engine uses
/// this: `KEY_NONE` never clashes, whatever flags ride on it.
pub fn key_is_none(combo: &KeyCombo) -> bool {
    combo.is_unbound()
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
    fn parses_multi_key_chords() {
        let chord = parse_combo("ctrl+k+l").unwrap();
        assert_eq!(chord.key, "KEY_K+KEY_L");
        assert_eq!(chord.modifiers, KeyModifiers { shift: false, control: true, alt: false });
        assert_eq!(chord.key_list(), ["KEY_K", "KEY_L"]);
        // Aliases canonicalise to the same key and dedupe.
        assert_eq!(parse_combo("MOUSE_LEFT+MOUSE1").unwrap().key, "KEY_MOUSE1");
        assert_eq!(parse_combo("k+l").unwrap().to_string(), "KEY_K+KEY_L");
    }

    #[test]
    fn rejects_malformed_combos() {
        for bad in ["KEY_", "hello world", "+", "shift+", "ctrl++y", "y+NOTAKEY"] {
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
    fn reads_multi_key_json_forms() {
        let from_array = combo_from_json(&json!({"value": ["k", "l"], "alt": true})).unwrap();
        assert_eq!(from_array.key, "KEY_K+KEY_L");
        assert!(from_array.modifiers.alt);
        assert_eq!(
            combo_from_json(&json!("ctrl+k+l")).unwrap().key,
            "KEY_K+KEY_L"
        );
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
        let chord = combo("KEY_K+KEY_L", false, true, false);
        assert_eq!(
            combo_to_json(&chord, KeybindKind::Simple),
            json!({"value": "KEY_K+KEY_L", "control": true})
        );
    }

    #[test]
    fn alternatives_round_trip_through_json() {
        let single = KeybindAlternatives::parse("shift+y").unwrap();
        assert_eq!(
            alternatives_to_json(&single, KeybindKind::Modifier),
            json!({"value": "KEY_Y", "shift": true})
        );
        assert_eq!(alternatives_from_json(&json!({"value": "KEY_Y", "shift": true})), Some(single));

        let many = KeybindAlternatives::parse("a, ctrl+b").unwrap();
        let json = alternatives_to_json(&many, KeybindKind::Modifier);
        assert_eq!(json, json!("KEY_A, CTRL+KEY_B"));
        assert_eq!(alternatives_from_json(&json), Some(many));

        let as_array = alternatives_from_json(&json!(["a", {"value": "b", "control": true}])).unwrap();
        assert_eq!(as_array, KeybindAlternatives::parse("a, ctrl+b").unwrap());

        let unbound = KeybindAlternatives::new();
        assert_eq!(
            alternatives_to_json(&unbound, KeybindKind::Modifier),
            json!({"value": "KEY_NONE"})
        );
        assert_eq!(alternatives_from_json(&json!({"value": "KEY_NONE"})), Some(unbound));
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
    fn v0_flat_form_keeps_alternatives_beside_the_primary() {
        let alternatives = KeybindAlternatives::parse("a, b").unwrap();
        let flat = alternatives_to_legacy_flat("bind", &alternatives);
        assert_eq!(flat.get("bind"), Some(&json!("KEY_A")));
        assert_eq!(flat.get("bindAlternatives"), Some(&json!("KEY_A, KEY_B")));
        assert_eq!(
            alternatives_from_legacy_flat(&flat, "bind"),
            Some(alternatives)
        );
        // Without the side field the base chord is all V0 can say.
        let single = json!({"bind": "KEY_A"}).as_object().unwrap().clone();
        assert_eq!(
            alternatives_from_legacy_flat(&single, "bind"),
            Some(KeybindAlternatives::parse("a").unwrap())
        );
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
        // Chord keys are joined in press order.
        assert_eq!(display_combo(&combo("KEY_K+KEY_L", false, true, false)), "CTRL + K + L");
        assert_eq!(
            display_alternatives(&KeybindAlternatives::parse("a, ctrl+b").unwrap()),
            "A, CTRL + B"
        );
        assert_eq!(display_alternatives(&KeybindAlternatives::new()), "NONE");
    }

    #[test]
    fn key_none_check_ignores_modifiers() {
        assert!(key_is_none(&KeyCombo::none()));
        assert!(key_is_none(&combo("KEY_NONE", true, true, true)));
        assert!(!key_is_none(&combo("KEY_Y", true, false, false)));
    }
}
