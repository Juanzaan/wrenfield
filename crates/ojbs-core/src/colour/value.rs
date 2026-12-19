//! [`ColourValue`]: ARGB plus the three chroma children, with Lunar's
//! `mods.json` wire shape.
//!
//! On disk a colour is `{"value": <Java int ARGB>, "chroma": true, ...}`; children
//! equal to their defaults are omitted, exactly like `AbstractOption#method1`.
//! Deserialisation also accepts a bare integer, `#AARRGGBB` / `#RRGGBB` text, a
//! `hex` field, and the legacy nested `"chroma": { ... }` object.

use serde::de::Error as _;
use serde::ser::SerializeMap;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use super::argb::{alpha, parse_argb, rgb, with_alpha};
use super::chroma::{Chroma, ChromaType, CHROMA_SPEED_DEFAULT};
use super::hsb::argb_to_hsb;

/// A colour option: `0xAARRGGBB` plus chroma state and speed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ColourValue {
    /// `0xAARRGGBB`.
    pub argb: u32,
    /// Whether chroma animation is enabled.
    pub chroma: bool,
    /// Chroma speed, `1..=100` once normalised.
    pub chroma_speed: u8,
    /// Chroma mode.
    pub chroma_type: ChromaType,
}

impl Default for ColourValue {
    fn default() -> Self {
        ColourValue {
            argb: 0xFF00_0000,
            chroma: false,
            chroma_speed: CHROMA_SPEED_DEFAULT,
            chroma_type: ChromaType::Wave,
        }
    }
}

impl ColourValue {
    /// Opaque black with chroma off.
    pub const fn new() -> Self {
        ColourValue {
            argb: 0xFF00_0000,
            chroma: false,
            chroma_speed: CHROMA_SPEED_DEFAULT,
            chroma_type: ChromaType::Wave,
        }
    }

    /// A colour with the default chroma children.
    pub const fn from_argb(argb: u32) -> Self {
        ColourValue {
            argb,
            ..ColourValue::new()
        }
    }

    /// Enables chroma, keeping the rest.
    pub const fn with_chroma(mut self, chroma: bool) -> Self {
        self.chroma = chroma;
        self
    }

    /// Sets the chroma speed (clamped on use, see [`ColourValue::normalize`]).
    pub const fn with_chroma_speed(mut self, speed: u8) -> Self {
        self.chroma_speed = speed;
        self
    }

    /// Sets the chroma mode.
    pub const fn with_chroma_type(mut self, kind: ChromaType) -> Self {
        self.chroma_type = kind;
        self
    }

    /// The alpha byte.
    pub const fn alpha(self) -> u8 {
        alpha(self.argb)
    }

    /// The RGB triplet with alpha cleared.
    pub const fn rgb(self) -> u32 {
        rgb(self.argb)
    }

    /// Replaces the alpha byte.
    pub const fn with_alpha(self, alpha: u8) -> Self {
        ColourValue {
            argb: with_alpha(self.argb, alpha),
            ..self
        }
    }

    /// Hue, saturation and brightness of the ARGB value.
    pub fn hsb(self) -> [f32; 3] {
        argb_to_hsb(self.argb)
    }

    /// Clamps the chroma speed into Lunar's `1..=100` range.
    pub fn normalize(mut self) -> Self {
        self.chroma_speed = Chroma::new(self.chroma_type, self.chroma_speed).speed();
        self
    }

    /// The chroma engine, whether or not chroma is enabled.
    pub fn chroma_engine(self) -> Chroma {
        Chroma::new(self.chroma_type, self.chroma_speed)
    }

    /// The colour as drawn: the stored ARGB when chroma is off, otherwise the
    /// chroma hue applied to it at `position` and `now_nanos`.
    ///
    /// `position` is the phase position from [`super::chroma::phase_position`].
    pub fn resolve(self, position: f32, now_nanos: i64) -> u32 {
        if self.chroma {
            self.chroma_engine().apply(self.argb, position, now_nanos)
        } else {
            self.argb
        }
    }
}

impl From<u32> for ColourValue {
    fn from(argb: u32) -> Self {
        ColourValue::from_argb(argb)
    }
}

impl From<ColourValue> for u32 {
    fn from(value: ColourValue) -> Self {
        value.argb
    }
}

impl Serialize for ColourValue {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut map = serializer.serialize_map(None)?;
        map.serialize_entry("value", &(self.argb as i32))?;
        if self.chroma {
            map.serialize_entry("chroma", &true)?;
        }
        if self.chroma_speed != CHROMA_SPEED_DEFAULT {
            map.serialize_entry("chromaSpeed", &self.chroma_speed)?;
        }
        if self.chroma_type != ChromaType::Wave {
            map.serialize_entry("chromaType", &self.chroma_type)?;
        }
        map.end()
    }
}

impl<'de> Deserialize<'de> for ColourValue {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let repr = Repr::deserialize(deserializer)?;
        match repr {
            Repr::Number(value) => Ok(ColourValue::from_argb(value as i32 as u32)),
            Repr::Unsigned(value) => Ok(ColourValue::from_argb(value as u32)),
            Repr::Text(text) => {
                let argb = parse_argb(&text)
                    .ok_or_else(|| D::Error::custom(format!("invalid colour text: {text}")))?;
                Ok(ColourValue::from_argb(argb))
            }
            Repr::Object(object) => object.into_value().map_err(D::Error::custom),
        }
    }
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Repr {
    Number(i64),
    Unsigned(u64),
    Text(String),
    Object(ObjectRepr),
}

#[derive(Deserialize)]
#[serde(untagged)]
enum ArgbRepr {
    Number(i64),
    Unsigned(u64),
    Text(String),
}

impl ArgbRepr {
    fn argb(self) -> Option<u32> {
        match self {
            ArgbRepr::Number(value) => Some(value as i32 as u32),
            ArgbRepr::Unsigned(value) => Some(value as u32),
            ArgbRepr::Text(text) => parse_argb(&text),
        }
    }
}

#[derive(Deserialize)]
#[serde(untagged)]
enum ChromaRepr {
    Flag(bool),
    Detail(ChromaDetail),
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct ChromaDetail {
    chroma: Option<bool>,
    chroma_speed: Option<u8>,
    chroma_type: Option<ChromaType>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct ObjectRepr {
    value: Option<ArgbRepr>,
    chroma: Option<ChromaRepr>,
    chroma_speed: Option<u8>,
    chroma_type: Option<ChromaType>,
    hex: Option<String>,
}

impl ObjectRepr {
    fn into_value(self) -> Result<ColourValue, String> {
        let defaults = ColourValue::default();
        let argb = match self.value {
            Some(value) => value
                .argb()
                .ok_or_else(|| "invalid colour value".to_string())?,
            None => match self.hex.as_deref() {
                Some(hex) => {
                    parse_hex_field(hex).ok_or_else(|| format!("invalid colour hex: {hex}"))?
                }
                None => defaults.argb,
            },
        };
        let (chroma, nested_speed, nested_type) = match self.chroma {
            Some(ChromaRepr::Flag(flag)) => (flag, None, None),
            Some(ChromaRepr::Detail(detail)) => (
                detail.chroma.unwrap_or(defaults.chroma),
                detail.chroma_speed,
                detail.chroma_type,
            ),
            None => (defaults.chroma, None, None),
        };
        Ok(ColourValue {
            argb,
            chroma,
            chroma_speed: nested_speed
                .or(self.chroma_speed)
                .unwrap_or(defaults.chroma_speed),
            chroma_type: nested_type.or(self.chroma_type).unwrap_or(defaults.chroma_type),
        })
    }
}

/// Bare hex from the `hex` field (`%08x` of the ARGB int); 6 digits become opaque.
fn parse_hex_field(text: &str) -> Option<u32> {
    let text = text.trim();
    let text = text.strip_prefix('#').unwrap_or(text);
    let text = text
        .strip_prefix("0x")
        .or_else(|| text.strip_prefix("0X"))
        .unwrap_or(text);
    let value = u32::from_str_radix(text, 16).ok()?;
    Some(match text.len() {
        6 => value | 0xFF00_0000,
        8 => value,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn defaults_are_black_with_wave_40() {
        let value = ColourValue::default();
        assert_eq!(value.argb, 0xFF00_0000);
        assert!(!value.chroma);
        assert_eq!(value.chroma_speed, 40);
        assert_eq!(value.chroma_type, ChromaType::Wave);
        assert_eq!(value, ColourValue::new());
        assert_eq!(value.with_alpha(0x12).alpha(), 0x12);
        assert_eq!(value.with_alpha(0x12).rgb(), 0x0000_0000);
    }

    #[test]
    fn resolve_is_identity_without_chroma() {
        let value = ColourValue::from_argb(0x8057_88D2);
        assert_eq!(value.resolve(37.5, 123_456_789), 0x8057_88D2);
        assert_eq!(u32::from(value), 0x8057_88D2);
        assert_eq!(ColourValue::from(0x8057_88D2), value);
    }

    #[test]
    fn resolve_applies_chroma_when_enabled() {
        let value = ColourValue {
            chroma: true,
            ..ColourValue::from_argb(0x8057_88D2)
        };
        assert_eq!(
            value.resolve(0.0, 0),
            Chroma::new(ChromaType::Wave, 40).apply(0x8057_88D2, 0.0, 0)
        );
        assert_eq!(value.resolve(0.0, 0), 0x80D2_5757);
    }

    #[test]
    fn normalize_clamps_speed() {
        let value = ColourValue::from_argb(0).with_chroma_speed(0).normalize();
        assert_eq!(value.chroma_speed, 1);
        let value = ColourValue::from_argb(0).with_chroma_speed(255).normalize();
        assert_eq!(value.chroma_speed, 100);
        let value = ColourValue::from_argb(0).with_chroma_speed(60).normalize();
        assert_eq!(value.chroma_speed, 60);
    }

    #[test]
    fn serialises_to_the_mods_json_shape() {
        assert_eq!(
            serde_json::to_value(ColourValue::from_argb(1543767044)).unwrap(),
            json!({"value": 1543767044i64})
        );
        assert_eq!(
            serde_json::to_value(ColourValue::from_argb(1543767044).with_chroma(true)).unwrap(),
            json!({"value": 1543767044i64, "chroma": true})
        );
        assert_eq!(
            serde_json::to_value(
                ColourValue::from_argb(0xFF57_88D2)
                    .with_chroma(true)
                    .with_chroma_speed(60)
                    .with_chroma_type(ChromaType::Shift)
            )
            .unwrap(),
            json!({
                "value": 0xFF57_88D2u32 as i32,
                "chroma": true,
                "chromaSpeed": 60,
                "chromaType": "shift"
            })
        );
        // High alpha is a negative Java int.
        assert_eq!(
            serde_json::to_value(ColourValue::from_argb(0xFFFF_FFFF)).unwrap(),
            json!({"value": -1})
        );
    }

    #[test]
    fn deserialises_mods_json_values() {
        let value: ColourValue =
            serde_json::from_value(json!({"value": 1543767044, "chroma": true})).unwrap();
        assert_eq!(value.argb, 1543767044);
        assert!(value.chroma);
        assert_eq!(value.chroma_speed, 40);
        assert_eq!(value.chroma_type, ChromaType::Wave);

        let value: ColourValue = serde_json::from_value(json!(-1627389952i64)).unwrap();
        assert_eq!(value.argb, 0x9F00_0000);

        let value: ColourValue = serde_json::from_value(json!("#FF00FF00")).unwrap();
        assert_eq!(value.argb, 0xFF00_FF00);

        let value: ColourValue = serde_json::from_value(json!({"hex": "7f112233"})).unwrap();
        assert_eq!(value.argb, 0x7F11_2233);

        let value: ColourValue = serde_json::from_value(json!({
            "value": 255,
            "chroma": {"chroma": true, "chromaSpeed": 60, "chromaType": "SHIFT"}
        }))
        .unwrap();
        assert_eq!(value.argb, 255);
        assert!(value.chroma);
        assert_eq!(value.chroma_speed, 60);
        assert_eq!(value.chroma_type, ChromaType::Shift);

        let value: ColourValue = serde_json::from_value(json!({
            "value": 7, "chromaSpeed": 70, "chromaType": "wave"
        }))
        .unwrap();
        assert_eq!(value.chroma_speed, 70);
        assert!(!value.chroma);
    }

    #[test]
    fn serde_round_trips() {
        for value in [
            ColourValue::from_argb(0),
            ColourValue::from_argb(0xFFFF_FFFF),
            ColourValue::from_argb(0x8057_88D2).with_chroma(true),
            ColourValue::from_argb(0x1234_5678)
                .with_chroma(true)
                .with_chroma_speed(99)
                .with_chroma_type(ChromaType::Shift),
            ColourValue::from_argb(0x0011_2233).with_chroma_speed(1),
        ] {
            let json = serde_json::to_string(&value).unwrap();
            let back: ColourValue = serde_json::from_str(&json).unwrap();
            assert_eq!(back, value, "{json}");
        }
    }

    #[test]
    fn malformed_values_fail_closed() {
        for bad in [
            json!(null),
            json!(true),
            json!([1, 2]),
            json!({"value": "nope"}),
            json!({"value": 1, "chromaType": "spin"}),
            json!({"hex": "xyz"}),
            json!({"hex": "#12345"}),
        ] {
            assert!(
                serde_json::from_value::<ColourValue>(bad.clone()).is_err(),
                "{bad}"
            );
        }
    }

    #[test]
    fn hsb_reads_the_argb() {
        assert_eq!(
            ColourValue::from_argb(0xFFFF_0000).hsb(),
            super::super::hsb::rgb_to_hsb(255, 0, 0)
        );
    }
}
