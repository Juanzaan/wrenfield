//! Keybind values: a `KeyCode` name plus shift/control/alt.
//!
//! `SimpleKeybindOption` is a single key and persists as a bare `"KEY_Y"` string.
//! `ModifierKeybindOption` is a `KeyCombo` and persists as
//! `{ "value": "KEY_Y", "shift": true }`, with false modifiers omitted the way
//! `RecordCodecBuilder.optionalFieldOf` writes them.

use std::fmt;

use serde::de::{self, MapAccess, Visitor};
use serde::ser::{SerializeMap, Serializer};
use serde::{Deserialize, Deserializer, Serialize};

/// The modifier flags of a keybind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, PartialOrd, Ord)]
pub struct KeyModifiers {
    pub shift: bool,
    pub control: bool,
    pub alt: bool,
}

impl KeyModifiers {
    pub const NONE: KeyModifiers = KeyModifiers {
        shift: false,
        control: false,
        alt: false,
    };

    /// True when no modifier is held.
    pub const fn is_empty(self) -> bool {
        !self.shift && !self.control && !self.alt
    }

    /// How many modifiers are held.
    pub const fn count(self) -> u8 {
        self.shift as u8 + self.control as u8 + self.alt as u8
    }

    /// The flags as `(name, held)` pairs in Lunar's persisted order.
    pub const fn fields(self) -> [(&'static str, bool); 3] {
        [
            ("shift", self.shift),
            ("control", self.control),
            ("alt", self.alt),
        ]
    }
}

impl fmt::Display for KeyModifiers {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut first = true;
        for (name, held) in self.fields() {
            if held {
                if !first {
                    f.write_str("+")?;
                }
                f.write_str(name)?;
                first = false;
            }
        }
        Ok(())
    }
}

/// Key plus modifiers, mirroring `KeyCombo` / `KeyBind`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
pub struct KeyCombo {
    /// `KeyCode` enum name, e.g. `KEY_NONE`, `KEY_Y`, `MOUSE_LEFT`.
    pub key: String,
    pub modifiers: KeyModifiers,
}

impl KeyCombo {
    /// The unbound combo (`KEY_NONE`, no modifiers).
    pub fn none() -> Self {
        KeyCombo {
            key: "KEY_NONE".to_owned(),
            modifiers: KeyModifiers::NONE,
        }
    }

    /// True when the key is `KEY_NONE` and no modifier is held.
    pub fn is_none(&self) -> bool {
        self.key == "KEY_NONE" && self.modifiers.is_empty()
    }

    /// Parses Lunar's key names, with lenient aliases:
    ///
    /// - `"KEY_Y"` / `"MOUSE_LEFT"` - already canonical, upper-cased.
    /// - `"y"` / `"f7"` - bare token, prefixed with `KEY_`.
    /// - `"ctrl+shift+y"` - modifiers joined with `+`, last token is the key.
    /// - `""` / `"none"` - `KEY_NONE`.
    ///
    /// Anything else (spaces, punctuation, an empty `KEY_`) is rejected.
    pub fn parse(text: &str) -> Option<Self> {
        let text = text.trim();
        if text.is_empty() || text.eq_ignore_ascii_case("none") {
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
                _ if key.is_none() => key = Some(token),
                _ => return None,
            }
        }
        let key = normalize_key_name(key?)?;
        Some(KeyCombo { key, modifiers })
    }

    /// Reads a string or the `{value, shift?, control?, alt?}` object.
    pub fn from_json(value: &serde_json::Value) -> Option<Self> {
        match value {
            serde_json::Value::String(text) => KeyCombo::parse(text),
            serde_json::Value::Object(entries) => {
                let key = match entries.get("value")? {
                    serde_json::Value::String(text) => normalize_key_name(text)?,
                    _ => return None,
                };
                let flag = |name: &str| {
                    entries.get(name).and_then(|value| match value {
                        serde_json::Value::Bool(flag) => Some(*flag),
                        serde_json::Value::String(text) => match text.trim().to_ascii_lowercase().as_str()
                        {
                            "true" | "1" | "yes" | "on" => Some(true),
                            "false" | "0" | "no" | "off" => Some(false),
                            _ => None,
                        },
                        serde_json::Value::Number(number) => number.as_i64().map(|value| value != 0),
                        _ => None,
                    })
                };
                Some(KeyCombo {
                    key,
                    modifiers: KeyModifiers {
                        shift: flag("shift").unwrap_or(false),
                        control: flag("control").unwrap_or(false),
                        alt: flag("alt").unwrap_or(false),
                    },
                })
            }
            _ => None,
        }
    }

    /// [`KeyCombo::from_json`] for an already-typed option value.
    pub fn from_option(value: &super::value::OptionValue) -> Option<Self> {
        use super::value::OptionValue;
        match value {
            OptionValue::Keybind(combo) | OptionValue::ModifierKeybind(combo) => Some(combo.clone()),
            OptionValue::Null => None,
            other => {
                let json = serde_json::to_value(other).ok()?;
                KeyCombo::from_json(&json)
            }
        }
    }

    /// Writes the minimal object form: `value` always, a modifier only when held.
    /// `None` when the combo equals `defaults`, matching default omission.
    pub fn to_option(&self, defaults: &KeyCombo) -> Option<super::value::OptionValue> {
        use super::value::OptionValue;
        if self == defaults {
            return None;
        }
        let mut entries = vec![(
            OptionValue::Text("value".to_owned()),
            OptionValue::Text(self.key.clone()),
        )];
        for (name, held) in self.modifiers.fields() {
            if held {
                entries.push((
                    OptionValue::Text(name.to_owned()),
                    OptionValue::Boolean(held),
                ));
            }
        }
        Some(OptionValue::Map(entries))
    }
}

impl fmt::Display for KeyCombo {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.modifiers.is_empty() {
            f.write_str(&self.key)
        } else {
            write!(f, "{}+{}", self.modifiers, self.key)
        }
    }
}

/// Canonicalises a key name: upper case, `KEY_` prefix when missing, only
/// `A-Z 0-9 _` allowed, and never an empty suffix.
fn normalize_key_name(text: &str) -> Option<String> {
    let text = text.trim().to_ascii_uppercase();
    if text.is_empty() {
        return None;
    }
    let name = if text.starts_with("KEY_") || text.starts_with("MOUSE_") {
        text
    } else {
        format!("KEY_{text}")
    };
    let suffix = name
        .strip_prefix("KEY_")
        .or_else(|| name.strip_prefix("MOUSE_"))?;
    if suffix.is_empty() || !suffix.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
        return None;
    }
    Some(name)
}

impl Serialize for KeyCombo {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let fields: Vec<(&str, bool)> = self
            .modifiers
            .fields()
            .into_iter()
            .filter(|(_, held)| *held)
            .collect();
        let mut map = serializer.serialize_map(Some(1 + fields.len()))?;
        map.serialize_entry("value", &self.key)?;
        for (name, held) in fields {
            map.serialize_entry(name, &held)?;
        }
        map.end()
    }
}

impl<'de> Deserialize<'de> for KeyCombo {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct ComboVisitor;

        impl<'de> Visitor<'de> for ComboVisitor {
            type Value = KeyCombo;

            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("a key name string or a {value, shift, control, alt} object")
            }

            fn visit_str<E: de::Error>(self, text: &str) -> Result<Self::Value, E> {
                KeyCombo::parse(text)
                    .ok_or_else(|| E::custom(format!("not a keybind: {text:?}")))
            }

            fn visit_string<E: de::Error>(self, text: String) -> Result<Self::Value, E> {
                self.visit_str(&text)
            }

            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
                let mut key: Option<String> = None;
                let mut modifiers = KeyModifiers::NONE;
                while let Some(field) = map.next_key::<String>()? {
                    match field.as_str() {
                        "value" | "key" => key = Some(map.next_value()?),
                        "shift" => modifiers.shift = map.next_value()?,
                        "control" | "ctrl" => modifiers.control = map.next_value()?,
                        "alt" => modifiers.alt = map.next_value()?,
                        other => {
                            let _: de::IgnoredAny = map.next_value()?;
                            return Err(de::Error::custom(format!(
                                "unknown keybind field {other:?}"
                            )));
                        }
                    }
                }
                let key = key
                    .and_then(|text| normalize_key_name(&text))
                    .ok_or_else(|| de::Error::custom("keybind object has no valid value"))?;
                Ok(KeyCombo { key, modifiers })
            }
        }

        deserializer.deserialize_any(ComboVisitor)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parses_key_names_leniently() {
        let combo = KeyCombo::parse("KEY_Y").unwrap();
        assert_eq!(combo.key, "KEY_Y");
        assert!(combo.modifiers.is_empty());
        assert_eq!(KeyCombo::parse("y").unwrap().key, "KEY_Y");
        assert_eq!(KeyCombo::parse("f7").unwrap().key, "KEY_F7");
        assert_eq!(KeyCombo::parse("MOUSE_LEFT").unwrap().key, "MOUSE_LEFT");
        assert_eq!(KeyCombo::parse("").unwrap(), KeyCombo::none());
        assert_eq!(KeyCombo::parse("none").unwrap(), KeyCombo::none());
        assert!(KeyCombo::none().is_none());
    }

    #[test]
    fn parses_modifier_combinations() {
        let combo = KeyCombo::parse("ctrl+shift+y").unwrap();
        assert_eq!(combo.key, "KEY_Y");
        assert!(combo.modifiers.control);
        assert!(combo.modifiers.shift);
        assert!(!combo.modifiers.alt);
        assert_eq!(combo.modifiers.count(), 2);
        assert_eq!(combo.to_string(), "shift+control+KEY_Y");
        let combo = KeyCombo::parse("ALT+F4").unwrap();
        assert_eq!(combo.key, "KEY_F4");
        assert!(combo.modifiers.alt);
    }

    #[test]
    fn rejects_malformed_key_names() {
        for bad in ["KEY_", "hello world", "key;drop", "+", "shift+", "y+z"] {
            assert_eq!(KeyCombo::parse(bad), None, "{bad}");
        }
    }

    #[test]
    fn reads_string_and_object_forms() {
        let combo = KeyCombo::from_json(&json!("KEY_Y")).unwrap();
        assert_eq!(combo.key, "KEY_Y");
        let combo = KeyCombo::from_json(&json!({"value": "KEY_Y", "shift": true})).unwrap();
        assert_eq!(combo.key, "KEY_Y");
        assert!(combo.modifiers.shift);
        assert!(!combo.modifiers.control);
        assert_eq!(KeyCombo::from_json(&json!({"shift": true})), None);
        assert_eq!(KeyCombo::from_json(&json!({"value": "KEY_"})), None);
        assert_eq!(KeyCombo::from_json(&json!(7)), None);
    }

    #[test]
    fn serde_writes_object_and_omits_false_modifiers() {
        let combo = KeyCombo {
            key: "KEY_Y".into(),
            modifiers: KeyModifiers {
                shift: true,
                ..KeyModifiers::NONE
            },
        };
        assert_eq!(
            serde_json::to_value(&combo).unwrap(),
            json!({"value": "KEY_Y", "shift": true})
        );
        let back: KeyCombo = serde_json::from_value(json!({"value": "KEY_Y", "shift": true})).unwrap();
        assert_eq!(back, combo);
        let bare: KeyCombo = serde_json::from_str("\"KEY_Y\"").unwrap();
        assert_eq!(bare.key, "KEY_Y");
        assert!(bare.modifiers.is_empty());
        assert!(serde_json::from_str::<KeyCombo>("\"not a key\"").is_err());
        assert!(serde_json::from_str::<KeyCombo>("{}").is_err());
        assert!(serde_json::from_str::<KeyCombo>("7").is_err());
    }

    #[test]
    fn to_option_omits_defaults() {
        let combo = KeyCombo {
            key: "KEY_Y".into(),
            modifiers: KeyModifiers {
                control: true,
                ..KeyModifiers::NONE
            },
        };
        assert_eq!(combo.to_option(&combo), None);
        let entries = match combo.to_option(&KeyCombo::none()).unwrap() {
            super::super::value::OptionValue::Map(entries) => entries,
            other => panic!("expected map, got {other:?}"),
        };
        assert_eq!(entries.len(), 2);
        assert_eq!(
            entries[0].1,
            super::super::value::OptionValue::Text("KEY_Y".into())
        );
        assert_eq!(
            entries[1].1,
            super::super::value::OptionValue::Boolean(true)
        );
    }

    #[test]
    fn from_option_accepts_both_keybind_variants() {
        use super::super::value::OptionValue;
        let combo = KeyCombo::parse("shift+y").unwrap();
        assert_eq!(
            KeyCombo::from_option(&OptionValue::Keybind(combo.clone())),
            Some(combo.clone())
        );
        assert_eq!(
            KeyCombo::from_option(&OptionValue::ModifierKeybind(combo.clone())),
            Some(combo)
        );
        assert_eq!(KeyCombo::from_option(&OptionValue::Null), None);
    }
}
