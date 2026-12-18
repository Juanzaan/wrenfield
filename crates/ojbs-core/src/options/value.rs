//! The typed option value, shape-for-shape the JSON `mods.json` carries.
//!
//! One variant per runtime kind. The variant keeps the payload Lunar keeps: number
//! width, an ordered map (not a hash map, so a save reproduces key order), the enum id
//! together with its choices, the keybind key together with its modifiers.
//!
//! Serialization is the canonical persistence shape. Deserialization is best-effort
//! shape inference - a bare string cannot tell `text` from `enum` from `sound` - so
//! schema-aware loading goes through [`super::registry::option_from_spec`], which knows
//! the option's factory and applies the exact codec. The inferred forms are documented
//! on [`OptionValue`] and covered by tests.

use std::fmt;

use serde::de::{self, Deserializer, MapAccess, SeqAccess, Visitor};
use serde::ser::{SerializeMap, SerializeSeq, Serializer};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::color::ColorValue;
use super::keybind::KeyCombo;

/// What went wrong reading an option value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OptionError {
    /// The input did not fit the option's schema. The text names the field.
    Malformed(String),
    /// A well-formed value the option does not allow (enum id outside its choices,
    /// number outside its range after clamping, duplicate map key, ...).
    NotAllowed(String),
}

impl OptionError {
    /// A malformed-input error with a free-form explanation.
    pub fn malformed(message: impl Into<String>) -> Self {
        OptionError::Malformed(message.into())
    }

    /// A well-formed but disallowed value.
    pub fn not_allowed(message: impl Into<String>) -> Self {
        OptionError::NotAllowed(message.into())
    }
}

impl fmt::Display for OptionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            OptionError::Malformed(message) => write!(f, "malformed option value: {message}"),
            OptionError::NotAllowed(message) => write!(f, "option value not allowed: {message}"),
        }
    }
}

impl std::error::Error for OptionError {}

/// `DefaultedBoolean` as `TriStateOption` persists it: `"false"`, `"default"`, `"true"`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum TriState {
    False,
    #[default]
    Default,
    True,
}

impl TriState {
    /// Every choice, in menu order.
    pub const ALL: [TriState; 3] = [TriState::False, TriState::Default, TriState::True];

    /// The lowercase id Lunar persists.
    pub const fn as_str(self) -> &'static str {
        match self {
            TriState::False => "false",
            TriState::Default => "default",
            TriState::True => "true",
        }
    }

    /// Parses the persisted id, or `true`/`false` as booleans.
    pub fn parse(text: &str) -> Option<Self> {
        match text.trim().to_ascii_lowercase().as_str() {
            "false" => Some(TriState::False),
            "default" => Some(TriState::Default),
            "true" => Some(TriState::True),
            _ => None,
        }
    }

    /// Resolves `Default` to `fallback`, as `TriStateOption.orElse` does.
    pub fn or_else(self, fallback: TriState) -> TriState {
        match self {
            TriState::Default => fallback,
            other => other,
        }
    }
}

impl fmt::Display for TriState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Default volume child of `SoundOption`.
pub const DEFAULT_SOUND_VOLUME: u8 = 25;
/// Highest volume child of `SoundOption`.
pub const MAX_SOUND_VOLUME: u8 = 100;

/// A sound id plus the `volume` child.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SoundValue {
    /// `"none"`, a sound id, or `"file:<path>"`.
    pub id: String,
    pub volume: u8,
}

impl Default for SoundValue {
    fn default() -> Self {
        SoundValue {
            id: "none".to_owned(),
            volume: DEFAULT_SOUND_VOLUME,
        }
    }
}

impl SoundValue {
    /// True for the `file:` prefixed ids.
    pub fn is_file(&self) -> bool {
        self.id.starts_with("file:")
    }

    /// The file name when the id is a file, else the id itself.
    pub fn file_name(&self) -> &str {
        if self.is_file() {
            &self.id["file:".len()..]
        } else {
            &self.id
        }
    }

    /// Reads a bare id string or `{ "value": id, "volume": n }`.
    pub fn from_json(value: &Value) -> Option<Self> {
        match value {
            Value::String(id) => Some(SoundValue {
                id: id.clone(),
                volume: DEFAULT_SOUND_VOLUME,
            }),
            Value::Object(entries) => {
                let id = match entries.get("value").or_else(|| entries.get("id"))? {
                    Value::String(text) => text.clone(),
                    _ => return None,
                };
                let volume = match entries.get("volume") {
                    None => DEFAULT_SOUND_VOLUME,
                    Some(Value::Number(number)) => {
                        number.as_u64().unwrap_or(0).min(u64::from(MAX_SOUND_VOLUME)) as u8
                    }
                    Some(Value::String(text)) => text
                        .trim()
                        .parse::<u64>()
                        .ok()
                        .unwrap_or(u64::from(DEFAULT_SOUND_VOLUME))
                        .min(u64::from(MAX_SOUND_VOLUME)) as u8,
                    Some(_) => return None,
                };
                Some(SoundValue { id, volume })
            }
            _ => None,
        }
    }

    /// Minimal form: the bare id at the default volume, else `{value, volume}`.
    /// `None` when equal to `defaults`.
    pub fn to_option(self, defaults: SoundValue) -> Option<OptionValue> {
        if self == defaults {
            return None;
        }
        if self.volume == DEFAULT_SOUND_VOLUME {
            Some(OptionValue::Text(self.id))
        } else {
            Some(OptionValue::Map(vec![
                (OptionValue::Text("value".to_owned()), OptionValue::Text(self.id)),
                (
                    OptionValue::Text("volume".to_owned()),
                    OptionValue::Integer(i64::from(self.volume)),
                ),
            ]))
        }
    }

    fn serialize_compact<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        if self.volume == DEFAULT_SOUND_VOLUME {
            serializer.serialize_str(&self.id)
        } else {
            let mut map = serializer.serialize_map(Some(2))?;
            map.serialize_entry("value", &self.id)?;
            map.serialize_entry("volume", &self.volume)?;
            map.end()
        }
    }
}

/// One option's value.
///
/// Canonical serialization per variant: `Boolean` -> bool; numeric -> JSON number;
/// `Color` -> `{value, chroma, chromaSpeed, chromaType}`; `Enum` -> the id string;
/// `Keybind` -> the key string; `ModifierKeybind` -> `{value, shift?, control?, alt?}`;
/// `Text` / `DynamicDropdown` / `AutoTextHotkey` -> string; `Sound` -> string or
/// `{value, volume}`; `Button` / `Label` -> null (never persisted); `MultiSelect` /
/// `ItemSelect` -> string array; `List` / `Set` / `MultiNumber` -> array; `Map` ->
/// ordered object; `TriState` -> `"false"|"default"|"true"`; `Dropdown` /
/// `NamedDropdown` / `Simple` -> the wrapped value.
///
/// Inferred deserialization: bool -> `Boolean`, number -> `Integer`/`Double`,
/// string -> `Keybind` for `KEY_`/`MOUSE_` names, `Color` for `#`/`0x` colours, else
/// `Text`; array -> `List`; object -> `Color` for the colour fields, `ModifierKeybind`
/// for `{value, shift|control|alt}`, `Sound` for `{value, volume}`, else `Map`.
#[derive(Debug, Clone, PartialEq, Default)]
pub enum OptionValue {
    #[default]
    Null,
    Boolean(bool),
    Byte(i8),
    Short(i16),
    Integer(i64),
    Long(i64),
    Float(f32),
    Double(f64),
    Color(ColorValue),
    Enum {
        id: String,
        values: Vec<String>,
    },
    Keybind(KeyCombo),
    ModifierKeybind(KeyCombo),
    Text(String),
    Sound(SoundValue),
    Button,
    Label,
    Dropdown(Box<OptionValue>),
    NamedDropdown(Box<OptionValue>),
    MultiSelect(Vec<String>),
    ItemSelect(Vec<String>),
    List(Vec<OptionValue>),
    Set(Vec<OptionValue>),
    Map(Vec<(OptionValue, OptionValue)>),
    MultiNumber(Vec<OptionValue>),
    DynamicDropdown(String),
    AutoTextHotkey(String),
    TriState(TriState),
    Simple(Value),
}

impl OptionValue {
    /// True for [`OptionValue::Null`].
    pub fn is_null(&self) -> bool {
        matches!(self, OptionValue::Null)
    }

    /// The semantic kind, when the variant names one. `Null` has none.
    pub fn option_type(&self) -> Option<super::factory::OptionType> {
        use super::factory::OptionType;
        Some(match self {
            OptionValue::Null => return None,
            OptionValue::Boolean(_) => OptionType::Toggle,
            OptionValue::Byte(_) => OptionType::Byte,
            OptionValue::Short(_) => OptionType::Short,
            OptionValue::Integer(_) => OptionType::Int,
            OptionValue::Long(_) => OptionType::Long,
            OptionValue::Float(_) => OptionType::Float,
            OptionValue::Double(_) => OptionType::Double,
            OptionValue::Color(_) => OptionType::Color,
            OptionValue::Enum { .. } => OptionType::Enum,
            OptionValue::Keybind(_) => OptionType::Keybind,
            OptionValue::ModifierKeybind(_) => OptionType::ModifierKeybind,
            OptionValue::Text(_) => OptionType::Text,
            OptionValue::Sound(_) => OptionType::Sound,
            OptionValue::Button => OptionType::Button,
            OptionValue::Label => OptionType::Label,
            OptionValue::Dropdown(_) => OptionType::Dropdown,
            OptionValue::NamedDropdown(_) => OptionType::NamedDropdown,
            OptionValue::MultiSelect(_) => OptionType::MultiSelect,
            OptionValue::ItemSelect(_) => OptionType::ItemSelect,
            OptionValue::List(_) => OptionType::List,
            OptionValue::Set(_) => OptionType::Set,
            OptionValue::Map(_) => OptionType::Map,
            OptionValue::MultiNumber(_) => OptionType::MultiNumber,
            OptionValue::DynamicDropdown(_) => OptionType::DynamicDropdown,
            OptionValue::AutoTextHotkey(_) => OptionType::AutoTextHotkey,
            OptionValue::TriState(_) => OptionType::TriState,
            OptionValue::Simple(_) => OptionType::Simple,
        })
    }

    pub fn as_bool(&self) -> Option<bool> {
        match self {
            OptionValue::Boolean(flag) => Some(*flag),
            _ => None,
        }
    }

    /// Exact integer view of the integer variants; fractional variants only when
    /// the value is integral.
    pub fn as_i64(&self) -> Option<i64> {
        match self {
            OptionValue::Byte(value) => Some(i64::from(*value)),
            OptionValue::Short(value) => Some(i64::from(*value)),
            OptionValue::Integer(value) | OptionValue::Long(value) => Some(*value),
            OptionValue::Float(value) if value.fract() == 0.0 => Some(i64::from(*value as i32)),
            OptionValue::Double(value) if value.fract() == 0.0 => Some(*value as i64),
            _ => None,
        }
    }

    /// Numeric view of every numeric variant.
    pub fn as_f64(&self) -> Option<f64> {
        match self {
            OptionValue::Byte(value) => Some(f64::from(*value)),
            OptionValue::Short(value) => Some(f64::from(*value)),
            OptionValue::Integer(value) | OptionValue::Long(value) => Some(*value as f64),
            OptionValue::Float(value) => Some(f64::from(*value)),
            OptionValue::Double(value) => Some(*value),
            _ => None,
        }
    }

    /// The payload of the string-carrying variants.
    pub fn as_text(&self) -> Option<&str> {
        match self {
            OptionValue::Text(text)
            | OptionValue::DynamicDropdown(text)
            | OptionValue::AutoTextHotkey(text) => Some(text),
            OptionValue::Enum { id, .. } => Some(id),
            OptionValue::Keybind(combo) | OptionValue::ModifierKeybind(combo) => Some(&combo.key),
            OptionValue::Sound(sound) => Some(&sound.id),
            _ => None,
        }
    }

    pub fn as_color(&self) -> Option<ColorValue> {
        match self {
            OptionValue::Color(color) => Some(*color),
            _ => None,
        }
    }

    pub fn as_keybind(&self) -> Option<&KeyCombo> {
        match self {
            OptionValue::Keybind(combo) | OptionValue::ModifierKeybind(combo) => Some(combo),
            _ => None,
        }
    }

    /// The elements of the array variants.
    pub fn as_array(&self) -> Option<&[OptionValue]> {
        match self {
            OptionValue::List(items)
            | OptionValue::Set(items)
            | OptionValue::MultiNumber(items) => Some(items),
            _ => None,
        }
    }

    /// The entries of [`OptionValue::Map`].
    pub fn as_map(&self) -> Option<&[(OptionValue, OptionValue)]> {
        match self {
            OptionValue::Map(entries) => Some(entries),
            _ => None,
        }
    }

    /// The string elements of the multi-select variants.
    pub fn as_string_set(&self) -> Option<&[String]> {
        match self {
            OptionValue::MultiSelect(items) | OptionValue::ItemSelect(items) => Some(items),
            _ => None,
        }
    }

    /// Shape inference from arbitrary JSON. Ambiguous strings become `Text`;
    /// schema-aware code uses [`super::registry::option_from_spec`].
    pub fn from_json(value: &Value) -> Result<Self, OptionError> {
        match value {
            Value::Null => Ok(OptionValue::Null),
            Value::Bool(flag) => Ok(OptionValue::Boolean(*flag)),
            Value::Number(number) => {
                if let Some(value) = number.as_i64() {
                    Ok(OptionValue::Integer(value))
                } else if let Some(value) = number.as_u64() {
                    i64::try_from(value)
                        .map(OptionValue::Integer)
                        .map_err(|_| OptionError::malformed(format!("integer {value} overflows i64")))
                } else {
                    number
                        .as_f64()
                        .filter(|value| value.is_finite())
                        .map(OptionValue::Double)
                        .ok_or_else(|| OptionError::malformed("non-finite number"))
                }
            }
            Value::String(text) => infer_string(text),
            Value::Array(items) => items
                .iter()
                .map(OptionValue::from_json)
                .collect::<Result<Vec<_>, _>>()
                .map(OptionValue::List),
            Value::Object(entries) => {
                let entries: Vec<(String, OptionValue)> = entries
                    .iter()
                    .map(|(key, value)| Ok((key.clone(), OptionValue::from_json(value)?)))
                    .collect::<Result<_, OptionError>>()?;
                infer_object(entries)
            }
        }
    }

    /// Minimal persistence form against `default`: `None` when the value equals the
    /// default, otherwise the value with default-equal children stripped.
    pub fn to_persisted(&self, default: &OptionValue) -> Option<OptionValue> {
        match (self, default) {
            (OptionValue::Color(value), OptionValue::Color(default)) => value.to_option(*default),
            (OptionValue::Sound(value), OptionValue::Sound(default)) => {
                value.clone().to_option(default.clone())
            }
            (OptionValue::ModifierKeybind(value), OptionValue::ModifierKeybind(default)) => {
                value.to_option(default)
            }
            _ if self == default => None,
            _ => Some(self.clone()),
        }
    }
}

/// String inference: key names, colour literals, otherwise text.
fn infer_string(text: &str) -> Result<OptionValue, OptionError> {
    let trimmed = text.trim();
    if trimmed.starts_with("KEY_") || trimmed.starts_with("MOUSE_") {
        return KeyCombo::parse(trimmed)
            .map(OptionValue::Keybind)
            .ok_or_else(|| OptionError::malformed(format!("invalid keybind {text:?}")));
    }
    if trimmed.starts_with('#') || trimmed.starts_with("0x") || trimmed.starts_with("0X") {
        return ColorValue::from_json(&Value::String(trimmed.to_owned()), ColorValue::default())
            .map(OptionValue::Color)
            .ok_or_else(|| OptionError::malformed(format!("invalid colour {text:?}")));
    }
    Ok(OptionValue::Text(text.to_owned()))
}

/// Object inference for already-ordered entries.
fn infer_object(entries: Vec<(String, OptionValue)>) -> Result<OptionValue, OptionError> {
    let has = |name: &str| entries.iter().any(|(key, _)| key == name);
    let get = |name: &str| {
        entries
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value)
    };
    let color_like = ["chroma", "chromaSpeed", "chromaType", "hex", "hue", "opacity"]
        .iter()
        .any(|name| has(name));
    if color_like || (has("value") && entries.len() == 1 && get("value").and_then(OptionValue::as_f64).is_some()) {
        let object: serde_json::Map<String, Value> = entries
            .iter()
            .map(|(key, value)| Ok((key.clone(), serde_json::to_value(value).map_err(|err| {
                OptionError::malformed(err.to_string())
            })?)))
            .collect::<Result<_, OptionError>>()?;
        let color = ColorValue::from_json(&Value::Object(object), ColorValue::default())
            .ok_or_else(|| OptionError::malformed("invalid colour object"))?;
        return Ok(OptionValue::Color(color));
    }
    if has("value") && ["shift", "control", "alt"].iter().any(|name| has(name)) {
        let object: serde_json::Map<String, Value> = entries
            .iter()
            .map(|(key, value)| {
                serde_json::to_value(value)
                    .map(|value| (key.clone(), value))
                    .map_err(|err| OptionError::malformed(err.to_string()))
            })
            .collect::<Result<_, OptionError>>()?;
        let combo = KeyCombo::from_json(&Value::Object(object))
            .ok_or_else(|| OptionError::malformed("invalid modifier keybind object"))?;
        return Ok(OptionValue::ModifierKeybind(combo));
    }
    if has("value") && has("volume") {
        let object: serde_json::Map<String, Value> = entries
            .iter()
            .map(|(key, value)| {
                serde_json::to_value(value)
                    .map(|value| (key.clone(), value))
                    .map_err(|err| OptionError::malformed(err.to_string()))
            })
            .collect::<Result<_, OptionError>>()?;
        let sound = SoundValue::from_json(&Value::Object(object))
            .ok_or_else(|| OptionError::malformed("invalid sound object"))?;
        return Ok(OptionValue::Sound(sound));
    }
    if has("value") && entries.len() == 1 && get("value").and_then(|v| v.as_text()).is_some_and(|t| t.starts_with("KEY_") || t.starts_with("MOUSE_")) {
        let text = get("value").and_then(OptionValue::as_text).unwrap_or_default();
        let combo = KeyCombo::parse(text)
            .ok_or_else(|| OptionError::malformed("invalid modifier keybind object"))?;
        return Ok(OptionValue::ModifierKeybind(combo));
    }
    Ok(OptionValue::Map(
        entries
            .into_iter()
            .map(|(key, value)| (OptionValue::Text(key), value))
            .collect(),
    ))
}

/// Map keys are text in JSON; a non-text key is rendered as its JSON text.
fn key_to_text(key: &OptionValue) -> String {
    match key {
        OptionValue::Text(text) => text.clone(),
        OptionValue::Enum { id, .. } => id.clone(),
        OptionValue::Keybind(combo) | OptionValue::ModifierKeybind(combo) => combo.key.clone(),
        OptionValue::Sound(sound) => sound.id.clone(),
        other => serde_json::to_string(other).unwrap_or_default(),
    }
}

impl Serialize for OptionValue {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            OptionValue::Null => serializer.serialize_none(),
            OptionValue::Boolean(flag) => serializer.serialize_bool(*flag),
            OptionValue::Byte(value) => serializer.serialize_i8(*value),
            OptionValue::Short(value) => serializer.serialize_i16(*value),
            OptionValue::Integer(value) | OptionValue::Long(value) => {
                serializer.serialize_i64(*value)
            }
            OptionValue::Float(value) => {
                if !value.is_finite() {
                    return Err(serde::ser::Error::custom("non-finite float"));
                }
                // Rust's f32 Display is the shortest round-trip text; parse it as f64
                // so serde_json writes `0.1`, not `0.10000000149011612`.
                let shortest: f64 = value.to_string().parse().map_err(serde::ser::Error::custom)?;
                serializer.serialize_f64(shortest)
            }
            OptionValue::Double(value) => {
                if !value.is_finite() {
                    return Err(serde::ser::Error::custom("non-finite double"));
                }
                serializer.serialize_f64(*value)
            }
            OptionValue::Color(color) => {
                let fields = color.fields();
                let mut map = serializer.serialize_map(Some(fields.len()))?;
                for (name, value) in fields {
                    map.serialize_entry(name, &value)?;
                }
                map.end()
            }
            OptionValue::Enum { id, .. } => serializer.serialize_str(id),
            OptionValue::Keybind(combo) => serializer.serialize_str(&combo.key),
            OptionValue::ModifierKeybind(combo) => combo.serialize(serializer),
            OptionValue::Text(text)
            | OptionValue::DynamicDropdown(text)
            | OptionValue::AutoTextHotkey(text) => serializer.serialize_str(text),
            OptionValue::Sound(sound) => sound.serialize_compact(serializer),
            OptionValue::Button | OptionValue::Label => serializer.serialize_none(),
            OptionValue::Dropdown(inner) | OptionValue::NamedDropdown(inner) => {
                inner.serialize(serializer)
            }
            OptionValue::Simple(inner) => inner.serialize(serializer),
            OptionValue::MultiSelect(items) | OptionValue::ItemSelect(items) => {
                let mut seq = serializer.serialize_seq(Some(items.len()))?;
                for item in items {
                    seq.serialize_element(item)?;
                }
                seq.end()
            }
            OptionValue::List(items)
            | OptionValue::Set(items)
            | OptionValue::MultiNumber(items) => {
                let mut seq = serializer.serialize_seq(Some(items.len()))?;
                for item in items {
                    seq.serialize_element(item)?;
                }
                seq.end()
            }
            OptionValue::Map(entries) => {
                let mut map = serializer.serialize_map(Some(entries.len()))?;
                for (key, value) in entries {
                    map.serialize_entry(&key_to_text(key), value)?;
                }
                map.end()
            }
            OptionValue::TriState(state) => serializer.serialize_str(state.as_str()),
        }
    }
}

impl<'de> Deserialize<'de> for OptionValue {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct ValueVisitor;

        impl<'de> Visitor<'de> for ValueVisitor {
            type Value = OptionValue;

            fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
                formatter.write_str("any JSON value")
            }

            fn visit_bool<E>(self, value: bool) -> Result<Self::Value, E> {
                Ok(OptionValue::Boolean(value))
            }

            fn visit_i64<E>(self, value: i64) -> Result<Self::Value, E> {
                Ok(OptionValue::Integer(value))
            }

            fn visit_u64<E: de::Error>(self, value: u64) -> Result<Self::Value, E> {
                i64::try_from(value)
                    .map(OptionValue::Integer)
                    .map_err(|_| E::custom(format!("integer {value} overflows i64")))
            }

            fn visit_f64<E: de::Error>(self, value: f64) -> Result<Self::Value, E> {
                if value.is_finite() {
                    Ok(OptionValue::Double(value))
                } else {
                    Err(E::custom("non-finite number"))
                }
            }

            fn visit_str<E: de::Error>(self, value: &str) -> Result<Self::Value, E> {
                infer_string(value).map_err(E::custom)
            }

            fn visit_string<E: de::Error>(self, value: String) -> Result<Self::Value, E> {
                self.visit_str(&value)
            }

            fn visit_none<E>(self) -> Result<Self::Value, E> {
                Ok(OptionValue::Null)
            }

            fn visit_unit<E>(self) -> Result<Self::Value, E> {
                Ok(OptionValue::Null)
            }

            fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Self::Value, A::Error> {
                let mut items = Vec::new();
                while let Some(item) = seq.next_element()? {
                    items.push(item);
                }
                Ok(OptionValue::List(items))
            }

            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
                let mut entries = Vec::new();
                while let Some((key, value)) = map.next_entry::<String, OptionValue>()? {
                    entries.push((key, value));
                }
                infer_object(entries).map_err(<A::Error as de::Error>::custom)
            }
        }

        deserializer.deserialize_any(ValueVisitor)
    }
}

impl From<Value> for OptionValue {
    /// Infallible shape conversion for callers holding parsed JSON; unsupported
    /// shapes degrade to [`OptionValue::Null`] rather than guessing.
    fn from(value: Value) -> Self {
        OptionValue::from_json(&value).unwrap_or(OptionValue::Null)
    }
}

impl From<OptionValue> for Value {
    fn from(value: OptionValue) -> Self {
        serde_json::to_value(value).unwrap_or(Value::Null)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn round_trip(value: &OptionValue) -> Value {
        let json = serde_json::to_value(value).unwrap();
        serde_json::from_value::<OptionValue>(json.clone()).unwrap();
        json
    }

    #[test]
    fn boolean_and_numeric_shapes_are_plain_json() {
        assert_eq!(round_trip(&OptionValue::Boolean(true)), json!(true));
        assert_eq!(round_trip(&OptionValue::Integer(-7)), json!(-7));
        assert_eq!(round_trip(&OptionValue::Long(9_000_000_000i64)), json!(9_000_000_000i64));
        assert_eq!(round_trip(&OptionValue::Short(-3)), json!(-3));
        assert_eq!(round_trip(&OptionValue::Byte(127)), json!(127));
        assert_eq!(round_trip(&OptionValue::Float(0.1)), json!(0.1));
        assert_eq!(round_trip(&OptionValue::Double(1.25)), json!(1.25));
    }

    #[test]
    fn float_writes_shortest_text_not_the_f64_expansion() {
        let text = serde_json::to_string(&OptionValue::Float(0.1)).unwrap();
        assert_eq!(text, "0.1");
        let text = serde_json::to_string(&OptionValue::Float(1.5)).unwrap();
        assert_eq!(text, "1.5");
    }

    #[test]
    fn text_enum_and_keybind_shapes() {
        assert_eq!(round_trip(&OptionValue::Text("ojbs".into())), json!("ojbs"));
        assert_eq!(
            round_trip(&OptionValue::Enum {
                id: "wave".into(),
                values: vec!["wave".into(), "shift".into()]
            }),
            json!("wave")
        );
        assert_eq!(
            round_trip(&OptionValue::Keybind(KeyCombo::parse("KEY_Y").unwrap())),
            json!("KEY_Y")
        );
        assert_eq!(
            round_trip(&OptionValue::DynamicDropdown("choice".into())),
            json!("choice")
        );
        assert_eq!(
            round_trip(&OptionValue::AutoTextHotkey("hello".into())),
            json!("hello")
        );
    }

    #[test]
    fn modifier_keybind_shape_omits_false_flags() {
        let combo = KeyCombo::parse("shift+ctrl+y").unwrap();
        let json = serde_json::to_value(OptionValue::ModifierKeybind(combo)).unwrap();
        assert_eq!(json, json!({"value": "KEY_Y", "shift": true, "control": true}));
    }

    #[test]
    fn sound_shape_is_string_or_value_volume_object() {
        let quiet = OptionValue::Sound(SoundValue {
            id: "bell".into(),
            volume: DEFAULT_SOUND_VOLUME,
        });
        assert_eq!(serde_json::to_value(&quiet).unwrap(), json!("bell"));
        let loud = OptionValue::Sound(SoundValue {
            id: "bell".into(),
            volume: 80,
        });
        assert_eq!(
            serde_json::to_value(&loud).unwrap(),
            json!({"value": "bell", "volume": 80})
        );
        let inferred: OptionValue = serde_json::from_value(json!({"value": "bell", "volume": 80})).unwrap();
        assert_eq!(inferred, loud);
        assert!(SoundValue {
            id: "file:/tmp/a.ogg".into(),
            volume: 25
        }
        .is_file());
        assert_eq!(SoundValue::from_json(&json!(7)), None);
    }

    #[test]
    fn color_shape_is_the_flat_object() {
        let color = ColorValue {
            argb: 0xFF11_2233,
            chroma: true,
            chroma_speed: 60,
            chroma_type: super::super::color::ChromaType::Shift,
        };
        let json = serde_json::to_value(OptionValue::Color(color)).unwrap();
        assert_eq!(
            json,
            json!({
                "value": i64::from(0xFF11_2233u32 as i32),
                "chroma": true,
                "chromaSpeed": 60,
                "chromaType": "shift"
            })
        );
        let back: OptionValue = serde_json::from_value(json).unwrap();
        assert_eq!(back, OptionValue::Color(color));
    }

    #[test]
    fn display_only_options_serialize_to_null() {
        assert_eq!(serde_json::to_value(OptionValue::Button).unwrap(), Value::Null);
        assert_eq!(serde_json::to_value(OptionValue::Label).unwrap(), Value::Null);
        assert_eq!(serde_json::to_value(OptionValue::Null).unwrap(), Value::Null);
    }

    #[test]
    fn collection_shapes() {
        assert_eq!(
            round_trip(&OptionValue::MultiSelect(vec!["Visitors".into(), "Pests".into()])),
            json!(["Visitors", "Pests"])
        );
        assert_eq!(
            round_trip(&OptionValue::ItemSelect(vec!["minecraft:stone".into()])),
            json!(["minecraft:stone"])
        );
        assert_eq!(
            round_trip(&OptionValue::List(vec![
                OptionValue::Integer(1),
                OptionValue::Text("two".into())
            ])),
            json!([1, "two"])
        );
        assert_eq!(
            round_trip(&OptionValue::MultiNumber(vec![
                OptionValue::Double(1.5),
                OptionValue::Double(2.5)
            ])),
            json!([1.5, 2.5])
        );
        assert_eq!(
            round_trip(&OptionValue::Set(vec![OptionValue::Text("a".into())])),
            json!(["a"])
        );
        assert_eq!(
            round_trip(&OptionValue::Map(vec![
                (OptionValue::Text("z".into()), OptionValue::Integer(1)),
                (OptionValue::Text("a".into()), OptionValue::Integer(2))
            ])),
            json!({"z": 1, "a": 2})
        );
    }

    #[test]
    fn map_keeps_document_order_through_deserialization() {
        let value: OptionValue = serde_json::from_str(r#"{"z":1,"a":2,"m":3}"#).unwrap();
        let entries = value.as_map().unwrap();
        let keys: Vec<&str> = entries
            .iter()
            .map(|(key, _)| key.as_text().unwrap())
            .collect();
        assert_eq!(keys, ["z", "a", "m"]);
    }

    #[test]
    fn tristate_shapes() {
        for state in TriState::ALL {
            let json = serde_json::to_value(OptionValue::TriState(state)).unwrap();
            assert_eq!(json, json!(state.as_str()));
            assert_eq!(TriState::parse(state.as_str()), Some(state));
        }
        assert_eq!(TriState::parse("DEFAULT"), Some(TriState::Default));
        assert_eq!(TriState::parse("maybe"), None);
        assert_eq!(TriState::Default.or_else(TriState::True), TriState::True);
        assert_eq!(TriState::False.or_else(TriState::True), TriState::False);
    }

    #[test]
    fn wrappers_delegate_to_the_inner_value() {
        let inner = OptionValue::Integer(5);
        assert_eq!(
            serde_json::to_value(OptionValue::Dropdown(Box::new(inner.clone()))).unwrap(),
            json!(5)
        );
        assert_eq!(
            serde_json::to_value(OptionValue::NamedDropdown(Box::new(inner.clone()))).unwrap(),
            json!(5)
        );
        assert_eq!(
            serde_json::to_value(OptionValue::Simple(Value::String("x".into()))).unwrap(),
            json!("x")
        );
    }

    #[test]
    fn inferred_strings_split_keybind_color_and_text() {
        assert_eq!(
            serde_json::from_str::<OptionValue>("\"KEY_Y\"").unwrap(),
            OptionValue::Keybind(KeyCombo::parse("KEY_Y").unwrap())
        );
        assert_eq!(
            serde_json::from_str::<OptionValue>("\"#FF00FF00\"").unwrap(),
            OptionValue::Color(ColorValue::from_argb(0xFF00_FF00))
        );
        assert_eq!(
            serde_json::from_str::<OptionValue>("\"ojbs\"").unwrap(),
            OptionValue::Text("ojbs".into())
        );
    }

    #[test]
    fn malformed_input_fails_closed() {
        assert!(serde_json::from_str::<OptionValue>("\"KEY_\"").is_err());
        assert!(serde_json::from_str::<OptionValue>("\"#GGGGGG\"").is_err());
        assert!(serde_json::from_str::<OptionValue>("{\"chroma\": 3}").is_err());
        assert!(serde_json::from_str::<OptionValue>("{\"value\": \"not a key\", \"shift\": true}").is_err());
        assert!(serde_json::from_str::<OptionValue>("1e999").is_err());
        // A number too large for i64 is refused, not wrapped.
        assert!(serde_json::from_str::<OptionValue>("18446744073709551615").is_err());
    }

    #[test]
    fn accessor_views() {
        assert_eq!(OptionValue::Boolean(false).as_bool(), Some(false));
        assert_eq!(OptionValue::Byte(-2).as_i64(), Some(-2));
        assert_eq!(OptionValue::Float(2.0).as_i64(), Some(2));
        assert_eq!(OptionValue::Float(2.5).as_i64(), None);
        assert_eq!(OptionValue::Double(2.5).as_f64(), Some(2.5));
        assert_eq!(OptionValue::Text("x".into()).as_text(), Some("x"));
        assert_eq!(
            OptionValue::Enum { id: "a".into(), values: vec![] }.as_text(),
            Some("a")
        );
        assert_eq!(OptionValue::Null.option_type(), None);
        assert_eq!(
            OptionValue::Boolean(true).option_type(),
            Some(super::super::factory::OptionType::Toggle)
        );
        assert_eq!(
            OptionValue::List(vec![]).as_array(),
            Some(&[][..])
        );
        assert!(OptionValue::Null.is_null());
    }

    #[test]
    fn to_persisted_omits_defaults_and_children() {
        let default = OptionValue::Color(ColorValue::from_argb(0xFF00_0000));
        assert_eq!(default.to_persisted(&default), None);

        let chroma = OptionValue::Color(ColorValue {
            chroma: true,
            ..ColorValue::from_argb(0xFF00_0000)
        });
        let persisted = chroma.to_persisted(&default).unwrap();
        assert_eq!(
            persisted,
            OptionValue::Map(vec![(
                OptionValue::Text("chroma".into()),
                OptionValue::Boolean(true)
            )])
        );

        let text_default = OptionValue::Text("a".into());
        assert_eq!(text_default.to_persisted(&text_default), None);
        assert_eq!(
            OptionValue::Text("b".into()).to_persisted(&text_default),
            Some(OptionValue::Text("b".into()))
        );
    }

    #[test]
    fn value_and_option_value_convert() {
        let json = json!({"z": [1, true, "x"]});
        let value = OptionValue::from_json(&json).unwrap();
        let back: Value = value.into();
        assert_eq!(back, json);
        assert_eq!(OptionValue::from(Value::Null), OptionValue::Null);
    }
}
