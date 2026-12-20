//! Keybind values: an ordered chord of `KeyCode` names plus shift/control/alt.
//!
//! `SimpleKeybindOption` is a single chord and persists as a bare `"KEY_Y"` string.
//! `ModifierKeybindOption` is a `KeyCombo` and persists as
//! `{ "value": "KEY_Y", "shift": true }`, with false modifiers omitted the way
//! `RecordCodecBuilder.optionalFieldOf` writes them.
//!
//! The chord model mirrors the Java widget (`OjbsScreen` `bindChord` /
//! `bindNormalize`):
//!
//! - a **chord** is a set of modifier flags plus one or more value keys pressed
//!   together (`CTRL+K+L`) - [`KeyCombo`];
//! - a **bind** is one or more comma-separated chords (`A, CTRL+B`) -
//!   [`KeybindAlternatives`].
//!
//! [`KeyCombo::key`] keeps the canonical text of the value keys (`KEY_K+KEY_L`)
//! so every consumer that reads it as one string keeps working; [`KeyCombo::keys`]
//! is the ordered list, and key order never matters for a clash
//! ([`KeyCombo::clashes_with`]).

use std::fmt;

use serde::de::{self, MapAccess, Visitor};
use serde::ser::{SerializeMap, Serializer};
use serde::{Deserialize, Deserializer, Serialize};

/// Separator between the value keys of one chord (`CTRL+K+L`).
pub const KEY_SEPARATOR: char = '+';

/// Separator between the alternative chords of one bind (`K, L`).
pub const ALTERNATIVE_SEPARATOR: char = ',';

/// One chord holds at most this many value keys (the Java widget's
/// `MAX_CHORD_KEYS`).
pub const MAX_CHORD_KEYS: usize = 3;

/// One bind holds at most this many alternatives (the Java widget's
/// `bindChords` cap).
pub const MAX_ALTERNATIVES: usize = 8;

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

    /// The flags as `(name, held)` pairs in Lunar's persisted order
    /// (`shift`, `control`, `alt` - the `RecordCodecBuilder` field order).
    pub const fn fields(self) -> [(&'static str, bool); 3] {
        [
            ("shift", self.shift),
            ("control", self.control),
            ("alt", self.alt),
        ]
    }

    /// The flags as `(name, held)` pairs in Lunar's display order
    /// (`CTRL`, `ALT`, `SHIFT` - the `ModifierKeybindOption` chip prefix order).
    ///
    /// Flags are booleans, so a repeated modifier is already collapsed: the
    /// canonical order is the only normalisation a modifier set needs.
    pub const fn display_fields(self) -> [(&'static str, bool); 3] {
        [
            ("CTRL", self.control),
            ("ALT", self.alt),
            ("SHIFT", self.shift),
        ]
    }

    /// Every modifier held by either side.
    pub const fn union(self, other: KeyModifiers) -> KeyModifiers {
        KeyModifiers {
            shift: self.shift || other.shift,
            control: self.control || other.control,
            alt: self.alt || other.alt,
        }
    }

    /// True when every modifier of `other` is held here.
    pub const fn contains(self, other: KeyModifiers) -> bool {
        (!other.shift || self.shift)
            && (!other.control || self.control)
            && (!other.alt || self.alt)
    }
}

impl fmt::Display for KeyModifiers {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut first = true;
        for (name, held) in self.display_fields() {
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

/// A chord: modifiers plus one or more value keys, mirroring `KeyCombo` /
/// `KeyBind` and the Java widget's chord text.
///
/// `key` is canonical text - `KeyCode` names joined with `+` in press order
/// (`"KEY_Y"`, `"KEY_K+KEY_L"`). Press order is kept for display; clash
/// comparisons sort it ([`KeyCombo::clashes_with`]).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
pub struct KeyCombo {
    /// `KeyCode` enum name(s), e.g. `KEY_NONE`, `KEY_Y`, `KEY_K+KEY_L`.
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

    /// One value key, normalised, with no modifiers.
    pub fn from_key(key: impl AsRef<str>) -> Self {
        let mut combo = KeyCombo {
            key: key.as_ref().to_owned(),
            modifiers: KeyModifiers::NONE,
        };
        combo.normalize();
        combo
    }

    /// An ordered chord from value keys plus modifiers. Invalid keys are
    /// dropped, duplicates collapse, and an unbound chord loses its modifiers.
    pub fn from_keys<I, S>(modifiers: KeyModifiers, keys: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        let mut combo = KeyCombo {
            key: String::new(),
            modifiers,
        };
        for key in keys {
            combo.push_key(key.as_ref());
        }
        combo.normalize();
        combo
    }

    /// The ordered value keys. `KEY_NONE` is yielded as-is; check
    /// [`KeyCombo::is_unbound`] first when the unbound case must not count.
    pub fn keys(&self) -> impl Iterator<Item = &str> {
        self.key
            .split(KEY_SEPARATOR)
            .map(str::trim)
            .filter(|key| !key.is_empty())
    }

    /// [`KeyCombo::keys`] collected.
    pub fn key_list(&self) -> Vec<&str> {
        self.keys().collect()
    }

    pub fn key_count(&self) -> usize {
        self.keys().count()
    }

    /// The first value key, or `KEY_NONE` when the chord is empty.
    pub fn primary_key(&self) -> &str {
        self.keys().next().unwrap_or("KEY_NONE")
    }

    /// True when more than one value key is held (a chord like `K+L`).
    pub fn is_chord(&self) -> bool {
        self.key_count() > 1
    }

    /// The value keys sorted and deduped - the key half of a clash tuple.
    /// Key order does not matter in a chord, so `K+L` and `L+K` match here.
    pub fn sorted_keys(&self) -> Vec<&str> {
        let mut keys = self.key_list();
        keys.sort_unstable();
        keys.dedup();
        keys
    }

    /// [`KeyCombo::sorted_keys`] joined back into canonical text.
    pub fn sorted_key_text(&self) -> String {
        self.sorted_keys().join("+")
    }

    /// True when `key` is one of the chord's value keys (canonical compare).
    pub fn contains_key(&self, key: &str) -> bool {
        let Some(key) = normalize_key_name(key) else {
            return false;
        };
        self.keys().any(|existing| existing == key)
    }

    /// True when no real key is held: empty, or only `KEY_NONE`.
    pub fn is_unbound(&self) -> bool {
        self.keys().all(|key| key == "KEY_NONE")
    }

    /// True when a real key is held, whatever the modifiers.
    pub fn is_bound(&self) -> bool {
        !self.is_unbound()
    }

    /// True when the key is `KEY_NONE` and no modifier is held.
    pub fn is_none(&self) -> bool {
        self.is_unbound() && self.modifiers.is_empty()
    }

    /// Clash equality: same modifier set and the same value keys, in any
    /// order. Unbound chords never clash.
    pub fn clashes_with(&self, other: &KeyCombo) -> bool {
        !self.is_unbound()
            && !other.is_unbound()
            && self.modifiers == other.modifiers
            && self.sorted_keys() == other.sorted_keys()
    }

    /// Adds one value key (canonicalised, deduped, capped). Returns whether it
    /// was added. `KEY_NONE` is never added beside a real key.
    pub fn push_key(&mut self, key: &str) -> bool {
        let Some(key) = normalize_key_name(key) else {
            return false;
        };
        if key == "KEY_NONE" {
            return false;
        }
        if self.keys().any(|existing| existing == key) {
            return false;
        }
        if self.is_unbound() {
            self.key = key;
            return true;
        }
        if self.key_count() >= MAX_CHORD_KEYS {
            return false;
        }
        self.key.push(KEY_SEPARATOR);
        self.key.push_str(&key);
        true
    }

    /// Canonicalises the chord in place: keys uppercased and prefixed,
    /// duplicates collapsed, `KEY_NONE` dropped beside real keys, capped at
    /// [`MAX_CHORD_KEYS`], and an unbound chord loses its modifiers.
    pub fn normalize(&mut self) {
        let mut keys: Vec<String> = Vec::new();
        for token in self.key.split(KEY_SEPARATOR) {
            let token = token.trim();
            if token.is_empty() {
                continue;
            }
            let Some(key) = normalize_key_name(token) else {
                continue;
            };
            if key == "KEY_NONE" || keys.iter().any(|existing| existing == &key) {
                continue;
            }
            if keys.len() >= MAX_CHORD_KEYS {
                break;
            }
            keys.push(key);
        }
        self.key = if keys.is_empty() {
            "KEY_NONE".to_owned()
        } else {
            keys.join("+")
        };
        if self.is_unbound() {
            self.modifiers = KeyModifiers::NONE;
        }
    }

    pub fn with_modifiers(mut self, modifiers: KeyModifiers) -> Self {
        self.modifiers = modifiers;
        self.normalize();
        self
    }

    pub fn with_key(mut self, key: impl AsRef<str>) -> Self {
        self.key = key.as_ref().to_owned();
        self.normalize();
        self
    }

    /// Parses Lunar's key names, with lenient aliases:
    ///
    /// - `"KEY_Y"` / `"MOUSE_LEFT"` - already canonical, upper-cased.
    /// - `"y"` / `"f7"` - bare token, prefixed with `KEY_`.
    /// - `"ctrl+shift+y"` - modifiers joined with `+`; every other token is a
    ///   value key, so `"k+l"` is the chord `KEY_K+KEY_L`.
    /// - `""` / `"none"` - `KEY_NONE`.
    ///
    /// Modifiers dedupe by flag, value keys dedupe by name (first occurrence
    /// wins, order kept), and at most [`MAX_CHORD_KEYS`] value keys survive.
    /// Anything else (spaces, an empty `KEY_`, an empty token) is rejected.
    pub fn parse(text: &str) -> Option<Self> {
        let text = text.trim();
        if text.is_empty() || text.eq_ignore_ascii_case("none") {
            return Some(KeyCombo::none());
        }
        let mut modifiers = KeyModifiers::NONE;
        let mut keys: Vec<String> = Vec::new();
        for token in text.split(KEY_SEPARATOR) {
            let token = token.trim();
            if token.is_empty() {
                return None;
            }
            match token.to_ascii_lowercase().as_str() {
                "shift" => modifiers.shift = true,
                "ctrl" | "control" => modifiers.control = true,
                "alt" | "option" => modifiers.alt = true,
                _ => {
                    let key = normalize_key_name(token)?;
                    if !keys.iter().any(|existing| existing == &key) {
                        keys.push(key);
                    }
                }
            }
        }
        let real = keys.iter().filter(|key| *key != "KEY_NONE").count();
        if real > MAX_CHORD_KEYS {
            return None;
        }
        keys.retain(|key| key != "KEY_NONE");
        if keys.is_empty() {
            keys.push("KEY_NONE".to_owned());
        }
        let mut combo = KeyCombo {
            key: keys.join("+"),
            modifiers,
        };
        combo.normalize();
        Some(combo)
    }

    /// Reads a string (chord text), an array of key names, or the
    /// `{value, shift?, control?, alt?}` object. `value` may itself be chord
    /// text or an array of keys, and a `keys` / `values` array is appended.
    /// Unknown object fields are ignored, matching the document-level
    /// tolerance. A missing or malformed value fails closed.
    pub fn from_json(value: &serde_json::Value) -> Option<Self> {
        use serde_json::Value;
        match value {
            Value::String(text) => KeyCombo::parse(text),
            Value::Array(items) => {
                let mut keys = Vec::with_capacity(items.len());
                for item in items {
                    keys.push(item.as_str()?);
                }
                Some(KeyCombo::from_keys(KeyModifiers::NONE, keys))
            }
            Value::Object(entries) => {
                let flag = |name: &str| entries.get(name).and_then(json_bool).unwrap_or(false);
                let modifiers = KeyModifiers {
                    shift: flag("shift"),
                    control: flag("control") || flag("ctrl"),
                    alt: flag("alt"),
                };
                let mut combo = match entries.get("value").or_else(|| entries.get("key"))? {
                    Value::String(text) => KeyCombo::parse(text)?,
                    Value::Array(items) => {
                        let mut keys = Vec::with_capacity(items.len());
                        for item in items {
                            keys.push(item.as_str()?);
                        }
                        KeyCombo::from_keys(KeyModifiers::NONE, keys)
                    }
                    _ => return None,
                };
                for name in ["values", "keys"] {
                    match entries.get(name) {
                        None => {}
                        Some(Value::Array(items)) => {
                            for item in items {
                                combo.push_key(item.as_str()?);
                            }
                        }
                        Some(_) => return None,
                    }
                }
                combo.modifiers = modifiers.union(combo.modifiers);
                combo.normalize();
                Some(combo)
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

/// A bind: one or more alternative chords, comma-separated in text
/// (`"A, CTRL+B"`). Any alternative firing triggers the bind, and any chord
/// shared with another bind is a clash.
///
/// The empty list is the unbound bind, matching the Java widget's empty string.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
pub struct KeybindAlternatives {
    chords: Vec<KeyCombo>,
}

impl KeybindAlternatives {
    pub fn new() -> Self {
        Self::default()
    }

    /// One alternative.
    pub fn from_combo(combo: KeyCombo) -> Self {
        Self::from_chords([combo])
    }

    /// Every alternative, normalised: unbound chords dropped, duplicates
    /// collapsed, capped at [`MAX_ALTERNATIVES`].
    pub fn from_chords(chords: impl IntoIterator<Item = KeyCombo>) -> Self {
        let mut alternatives = Self::new();
        for chord in chords {
            alternatives.push(chord);
        }
        alternatives
    }

    /// Parses comma-separated chord text (`"A, CTRL+B"`, `"K+L"`). An empty
    /// string or `NONE` is the unbound bind. Malformed chords reject the whole
    /// bind; empty parts are skipped the way the widget skips them.
    pub fn parse(text: &str) -> Option<Self> {
        let text = text.trim();
        if text.is_empty() {
            return Some(Self::new());
        }
        let parts: Vec<&str> = text
            .split(ALTERNATIVE_SEPARATOR)
            .map(str::trim)
            .filter(|part| !part.is_empty())
            .collect();
        if parts.len() > MAX_ALTERNATIVES {
            return None;
        }
        let mut alternatives = Self::new();
        for part in parts {
            alternatives.push(KeyCombo::parse(part)?);
        }
        Some(alternatives)
    }

    /// Adds one alternative. Unbound chords are ignored, exact duplicates
    /// collapse, and the list is capped at [`MAX_ALTERNATIVES`].
    pub fn push(&mut self, chord: KeyCombo) {
        let mut chord = chord;
        chord.normalize();
        if chord.is_unbound() {
            return;
        }
        if self.chords.iter().any(|existing| existing == &chord) {
            return;
        }
        if self.chords.len() >= MAX_ALTERNATIVES {
            return;
        }
        self.chords.push(chord);
    }

    pub fn chords(&self) -> &[KeyCombo] {
        &self.chords
    }

    pub fn iter(&self) -> std::slice::Iter<'_, KeyCombo> {
        self.chords.iter()
    }

    /// The first alternative, the one the legacy single-value API sees.
    pub fn primary(&self) -> Option<&KeyCombo> {
        self.chords.first()
    }

    pub fn len(&self) -> usize {
        self.chords.len()
    }

    pub fn is_empty(&self) -> bool {
        self.chords.is_empty()
    }

    /// True when at least one alternative is bound.
    pub fn is_bound(&self) -> bool {
        !self.is_empty()
    }

    /// Every value key of every alternative, in order.
    pub fn keys(&self) -> impl Iterator<Item = &str> {
        self.chords.iter().flat_map(KeyCombo::keys)
    }

    /// Canonical text: alternatives joined with `", "`, empty when unbound.
    pub fn canonical_text(&self) -> String {
        self.chords
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join(", ")
    }

    /// Chip text: [`KeybindAlternatives::canonical_text`], or `NONE`.
    pub fn display(&self) -> String {
        if self.chords.is_empty() {
            "NONE".to_owned()
        } else {
            self.canonical_text()
        }
    }

    /// True when any chord of `self` clashes with any chord of `other`.
    pub fn clashes_with(&self, other: &KeybindAlternatives) -> bool {
        self.chords
            .iter()
            .any(|mine| other.chords.iter().any(|theirs| mine.clashes_with(theirs)))
    }

    /// Reads a string (comma-separated chord text), a single combo value, or
    /// an array of combo values.
    pub fn from_json(value: &serde_json::Value) -> Option<Self> {
        use serde_json::Value;
        match value {
            Value::String(text) => KeybindAlternatives::parse(text),
            Value::Array(items) => {
                let mut alternatives = KeybindAlternatives::new();
                for item in items {
                    alternatives.push(KeyCombo::from_json(item)?);
                }
                Some(alternatives)
            }
            Value::Object(_) => KeyCombo::from_json(value).map(KeybindAlternatives::from_combo),
            _ => None,
        }
    }

    /// Writes a single alternative as the legacy combo value and several as an
    /// array; an empty bind is `KEY_NONE`.
    pub fn to_json(&self) -> serde_json::Value {
        use serde_json::Value;
        match self.chords.as_slice() {
            [] => Value::String("KEY_NONE".to_owned()),
            [one] => serde_json::to_value(one).unwrap_or(Value::Null),
            many => Value::Array(
                many.iter()
                    .map(|chord| serde_json::to_value(chord).unwrap_or(Value::Null))
                    .collect(),
            ),
        }
    }
}

impl From<KeyCombo> for KeybindAlternatives {
    fn from(combo: KeyCombo) -> Self {
        KeybindAlternatives::from_combo(combo)
    }
}

impl From<&KeyCombo> for KeybindAlternatives {
    fn from(combo: &KeyCombo) -> Self {
        KeybindAlternatives::from_combo(combo.clone())
    }
}

impl From<&KeybindAlternatives> for KeybindAlternatives {
    fn from(alternatives: &KeybindAlternatives) -> Self {
        alternatives.clone()
    }
}

impl FromIterator<KeyCombo> for KeybindAlternatives {
    fn from_iter<I: IntoIterator<Item = KeyCombo>>(iter: I) -> Self {
        KeybindAlternatives::from_chords(iter)
    }
}

impl fmt::Display for KeybindAlternatives {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.display())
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

fn json_bool(value: &serde_json::Value) -> Option<bool> {
    use serde_json::Value;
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
                let mut extra_keys: Vec<String> = Vec::new();
                let mut modifiers = KeyModifiers::NONE;
                while let Some(field) = map.next_key::<String>()? {
                    match field.as_str() {
                        "value" | "key" => key = Some(map.next_value()?),
                        "keys" | "values" => extra_keys = map.next_value()?,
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
                    .and_then(|text| KeyCombo::parse(&text))
                    .ok_or_else(|| de::Error::custom("keybind object has no valid value"))?;
                let mut combo = KeyCombo {
                    key: key.key,
                    modifiers: modifiers.union(key.modifiers),
                };
                for extra in extra_keys {
                    combo.push_key(&extra);
                }
                combo.normalize();
                Ok(combo)
            }
        }

        deserializer.deserialize_any(ComboVisitor)
    }
}

impl Serialize for KeybindAlternatives {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self.chords.as_slice() {
            [] => serializer.serialize_str("KEY_NONE"),
            [one] => one.serialize(serializer),
            many => {
                use serde::ser::SerializeSeq;
                let mut seq = serializer.serialize_seq(Some(many.len()))?;
                for chord in many {
                    seq.serialize_element(chord)?;
                }
                seq.end()
            }
        }
    }
}

impl<'de> Deserialize<'de> for KeybindAlternatives {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Repr {
            Text(String),
            Many(Vec<KeyCombo>),
            One(KeyCombo),
        }

        match Repr::deserialize(deserializer)? {
            Repr::Text(text) => KeybindAlternatives::parse(&text)
                .ok_or_else(|| de::Error::custom(format!("not a keybind: {text:?}"))),
            Repr::Many(chords) => Ok(KeybindAlternatives::from_chords(chords)),
            Repr::One(combo) => Ok(KeybindAlternatives::from_combo(combo)),
        }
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
        // Display order is Lunar's chip order: CTRL, ALT, SHIFT.
        assert_eq!(combo.to_string(), "CTRL+SHIFT+KEY_Y");
        let combo = KeyCombo::parse("ALT+F4").unwrap();
        assert_eq!(combo.key, "KEY_F4");
        assert!(combo.modifiers.alt);
    }

    #[test]
    fn parses_multi_key_chords() {
        let combo = KeyCombo::parse("k+l").unwrap();
        assert_eq!(combo.key, "KEY_K+KEY_L");
        assert_eq!(combo.key_list(), ["KEY_K", "KEY_L"]);
        assert_eq!(combo.key_count(), 2);
        assert_eq!(combo.primary_key(), "KEY_K");
        assert!(combo.is_chord());
        assert!(combo.is_bound());

        let combo = KeyCombo::parse("ctrl+shift+k+l").unwrap();
        assert_eq!(combo.key, "KEY_K+KEY_L");
        assert_eq!(combo.modifiers, KeyModifiers { shift: true, control: true, alt: false });
        assert_eq!(combo.to_string(), "CTRL+SHIFT+KEY_K+KEY_L");
        assert_eq!(KeyCombo::parse(&combo.to_string()).unwrap(), combo);
    }

    #[test]
    fn chords_dedupe_keys_and_modifiers() {
        let combo = KeyCombo::parse("shift+SHIFT+a+A+b").unwrap();
        assert_eq!(combo.key, "KEY_A+KEY_B");
        assert_eq!(combo.modifiers, KeyModifiers { shift: true, control: false, alt: false });
        let combo = KeyCombo::parse("KEY_NONE+y").unwrap();
        assert_eq!(combo.key, "KEY_Y");
        assert_eq!(
            KeyCombo::parse("shift+KEY_NONE").unwrap(),
            KeyCombo::none(),
            "a modifier without a key cannot fire"
        );
    }

    #[test]
    fn chord_key_order_is_irrelevant_for_clashes() {
        let kl = KeyCombo::parse("k+l").unwrap();
        let lk = KeyCombo::parse("l+k").unwrap();
        assert_ne!(kl.key, lk.key, "display keeps press order");
        assert_eq!(kl.sorted_key_text(), lk.sorted_key_text());
        assert!(kl.clashes_with(&lk));
        assert!(lk.clashes_with(&kl));

        let shifted_kl = KeyCombo::parse("shift+k+l").unwrap();
        assert!(!kl.clashes_with(&shifted_kl), "modifiers are part of the tuple");
        let kl_extra = KeyCombo::parse("k+l+m").unwrap();
        assert!(!kl.clashes_with(&kl_extra), "the full set must match");
        assert!(!KeyCombo::none().clashes_with(&KeyCombo::none()));
        assert!(!kl.clashes_with(&KeyCombo::none()));
    }

    #[test]
    fn rejects_malformed_key_names() {
        for bad in ["KEY_", "hello world", "key;drop", "+", "shift+", "ctrl++y"] {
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
    fn reads_multi_key_object_forms() {
        let from_text = KeyCombo::from_json(&json!({"value": "KEY_K+KEY_L", "alt": true})).unwrap();
        assert_eq!(from_text.key, "KEY_K+KEY_L");
        assert!(from_text.modifiers.alt);
        let from_array = KeyCombo::from_json(&json!({"value": ["k", "l"], "shift": true})).unwrap();
        assert_eq!(from_array.key, "KEY_K+KEY_L");
        assert!(from_array.modifiers.shift);
        let from_keys = KeyCombo::from_json(&json!({"value": "KEY_K", "keys": ["l", "k"]})).unwrap();
        assert_eq!(from_keys.key, "KEY_K+KEY_L", "duplicates collapse");
        assert_eq!(KeyCombo::from_json(&json!(["k", "l"])).unwrap().key, "KEY_K+KEY_L");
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
        let chord: KeyCombo = serde_json::from_str("\"KEY_K+KEY_L\"").unwrap();
        assert_eq!(chord.key, "KEY_K+KEY_L");
        assert!(serde_json::from_str::<KeyCombo>("\"not a key\"").is_err());
        assert!(serde_json::from_str::<KeyCombo>("{}").is_err());
        assert!(serde_json::from_str::<KeyCombo>("7").is_err());
    }

    #[test]
    fn legacy_single_key_json_loads_unchanged() {
        let legacy: KeyCombo = serde_json::from_str("\"KEY_Y\"").unwrap();
        assert_eq!(legacy, combo("KEY_Y", false, false, false));
        let legacy_object: KeyCombo =
            serde_json::from_str(r#"{"value": "KEY_Y", "shift": true, "alt": false}"#).unwrap();
        assert_eq!(legacy_object, combo("KEY_Y", true, false, false));
        assert_eq!(
            KeyCombo::from_json(&json!({"value": "KEY_Y"})),
            Some(combo("KEY_Y", false, false, false))
        );
    }

    #[test]
    fn alternatives_parse_and_display() {
        let alternatives = KeybindAlternatives::parse("a, ctrl+b").unwrap();
        assert_eq!(alternatives.len(), 2);
        assert_eq!(alternatives.chords()[0].key, "KEY_A");
        assert_eq!(alternatives.chords()[1].key, "KEY_B");
        assert!(alternatives.chords()[1].modifiers.control);
        assert_eq!(alternatives.canonical_text(), "KEY_A, CTRL+KEY_B");
        assert_eq!(alternatives.display(), "KEY_A, CTRL+KEY_B");
        assert_eq!(
            KeybindAlternatives::parse(&alternatives.canonical_text()).unwrap(),
            alternatives
        );
        // A multi-key chord is one alternative, not two.
        let chord = KeybindAlternatives::parse("k+l").unwrap();
        assert_eq!(chord.len(), 1);
        assert_eq!(chord.chords()[0].key, "KEY_K+KEY_L");
        assert_eq!(KeybindAlternatives::parse("").unwrap(), KeybindAlternatives::default());
        assert_eq!(KeybindAlternatives::parse("none").unwrap(), KeybindAlternatives::default());
        assert_eq!(KeybindAlternatives::default().display(), "NONE");
        assert_eq!(KeybindAlternatives::parse("a,,b").unwrap().len(), 2);
        assert_eq!(KeybindAlternatives::parse("a, not a key"), None);
    }

    #[test]
    fn alternatives_dedupe_and_cap() {
        let alternatives = KeybindAlternatives::parse("a, A, b").unwrap();
        assert_eq!(alternatives.len(), 2);
        assert_eq!(alternatives.primary().unwrap().key, "KEY_A");
        let many: Vec<String> = (0..12).map(|index| format!("F{index}")).collect();
        let alternatives =
            KeybindAlternatives::from_chords(many.iter().map(|key| KeyCombo::from_key(key)));
        assert_eq!(alternatives.len(), MAX_ALTERNATIVES);
        let over = (0..=MAX_ALTERNATIVES)
            .map(|index| format!("F{index}"))
            .collect::<Vec<_>>()
            .join(",");
        assert_eq!(KeybindAlternatives::parse(&over), None);
    }

    #[test]
    fn alternatives_clash_on_any_shared_chord() {
        let a = KeybindAlternatives::parse("k, l").unwrap();
        let b = KeybindAlternatives::parse("l+m").unwrap();
        let c = KeybindAlternatives::parse("m").unwrap();
        assert!(!a.clashes_with(&b), "K or L vs L+M: L+M is a different full set");
        let d = KeybindAlternatives::parse("l, m").unwrap();
        assert!(a.clashes_with(&d), "the L alternative matches");
        assert!(!a.clashes_with(&KeybindAlternatives::parse("shift+l").unwrap()),
            "modifiers are part of the chord tuple");
        assert!(!a.clashes_with(&c));
        assert!(KeybindAlternatives::parse("l, k").unwrap().clashes_with(
            &KeybindAlternatives::parse("k").unwrap()
        ));
    }

    #[test]
    fn alternatives_json_round_trips_both_forms() {
        let single = KeybindAlternatives::parse("shift+y").unwrap();
        let json = single.to_json();
        assert_eq!(json, json!({"value": "KEY_Y", "shift": true}));
        assert_eq!(KeybindAlternatives::from_json(&json), Some(single));

        let many = KeybindAlternatives::parse("a, ctrl+b").unwrap();
        let json = many.to_json();
        assert_eq!(json, json!([{"value": "KEY_A"}, {"value": "KEY_B", "control": true}]));
        assert_eq!(KeybindAlternatives::from_json(&json), Some(many.clone()));

        let text = KeybindAlternatives::from_json(&json!("a, b")).unwrap();
        assert_eq!(text.len(), 2);

        // Serde keeps the same shapes.
        let back: KeybindAlternatives = serde_json::from_value(many.to_json()).unwrap();
        assert_eq!(back, many);
        let back: KeybindAlternatives = serde_json::from_str("\"a, b\"").unwrap();
        assert_eq!(back.len(), 2);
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
