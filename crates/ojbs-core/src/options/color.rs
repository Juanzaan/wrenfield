//! Colour values (`ColorOption`): ARGB plus the three chroma children.
//!
//! `ColorOption extends IntegerOption`, so the value is a signed Java `int` holding
//! `0xAARRGGBB`. On disk a colour is a bare number, or a flat object with `value` and
//! the children `chroma` / `chromaSpeed` / `chromaType` as siblings. The legacy loader
//! also accepts a nested `chroma` object and the `hex` / `hue` / `saturation` /
//! `brightness` / `opacity` form. Children equal to their default are omitted on write,
//! exactly like `AbstractOption#method1`.

use serde_json::{Number, Value};

use super::value::OptionValue;

/// Animated colour mode, mirroring `Gui2Extension` (`wave`, `shift`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum ChromaType {
    #[default]
    Wave,
    Shift,
}

impl ChromaType {
    /// The lowercase id Lunar persists.
    pub const fn as_str(self) -> &'static str {
        match self {
            ChromaType::Wave => "wave",
            ChromaType::Shift => "shift",
        }
    }

    /// Parses `wave` / `shift` case-insensitively.
    pub fn parse(text: &str) -> Option<Self> {
        match text.trim().to_ascii_lowercase().as_str() {
            "wave" => Some(ChromaType::Wave),
            "shift" => Some(ChromaType::Shift),
            _ => None,
        }
    }
}

impl std::fmt::Display for ChromaType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Default chroma speed of `IntegerOption chromaSpeed` (range 1-100, step 1).
pub const DEFAULT_CHROMA_SPEED: u8 = 40;
/// Lowest legal chroma speed.
pub const MIN_CHROMA_SPEED: u8 = 1;
/// Highest legal chroma speed.
pub const MAX_CHROMA_SPEED: u8 = 100;

/// ARGB colour plus its three chroma children.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ColorValue {
    /// `0xAARRGGBB`; alpha is forced to `0xFF` when the option lacks alpha support.
    pub argb: u32,
    pub chroma: bool,
    pub chroma_speed: u8,
    pub chroma_type: ChromaType,
}

impl Default for ColorValue {
    fn default() -> Self {
        ColorValue {
            argb: 0xFF00_0000,
            chroma: false,
            chroma_speed: DEFAULT_CHROMA_SPEED,
            chroma_type: ChromaType::Wave,
        }
    }
}

impl ColorValue {
    /// Opaque colour with the default chroma children.
    pub const fn from_argb(argb: u32) -> Self {
        ColorValue {
            argb,
            chroma: false,
            chroma_speed: DEFAULT_CHROMA_SPEED,
            chroma_type: ChromaType::Wave,
        }
    }

    /// The alpha byte, `0..=255`.
    pub const fn alpha(self) -> u8 {
        (self.argb >> 24) as u8
    }

    /// The RGB triplet with alpha cleared.
    pub const fn rgb(self) -> u32 {
        self.argb & 0x00FF_FFFF
    }

    /// Replaces the alpha byte.
    pub const fn with_alpha(self, alpha: u8) -> Self {
        ColorValue {
            argb: (self.argb & 0x00FF_FFFF) | ((alpha as u32) << 24),
            ..self
        }
    }

    /// Forces opaque alpha when the option does not support transparency, and
    /// clamps the chroma speed to Lunar's 1-100 range.
    pub fn normalize(mut self, supports_alpha: bool) -> Self {
        if !supports_alpha {
            self.argb |= 0xFF00_0000;
        }
        self.chroma_speed = self.chroma_speed.clamp(MIN_CHROMA_SPEED, MAX_CHROMA_SPEED);
        self
    }

    /// Reads the number, string, flat-object or legacy-object form; omitted
    /// children come from `defaults` (omitted means "equal to default").
    pub fn from_json(value: &Value, defaults: ColorValue) -> Option<Self> {
        match value {
            Value::Number(number) => Some(ColorValue {
                argb: argb_from_number(number)?,
                ..defaults
            }),
            Value::String(text) => Some(ColorValue {
                argb: parse_argb_text(text)?,
                ..defaults
            }),
            Value::Object(entries) => {
                // Legacy nested form: "chroma" is an object carrying the children.
                let nested = entries.get("chroma").and_then(Value::as_object);
                let argb = match entries.get("value") {
                    Some(value) => value_from_json(value)?,
                    None => match entries.get("hex") {
                        Some(hex) => parse_argb_text(&text_field(hex)?)?,
                        None => match (
                            entries.get("hue").and_then(|v| number_field(Some(v))),
                            entries.get("saturation").and_then(|v| number_field(Some(v))),
                            entries.get("brightness").and_then(|v| number_field(Some(v))),
                        ) {
                            (Some(hue), Some(saturation), Some(brightness)) => {
                                let opacity = entries
                                    .get("opacity")
                                    .and_then(|value| number_field(Some(value)))
                                    .unwrap_or(255.0);
                                hsb_to_argb(
                                    hue as f32 / 360.0,
                                    saturation as f32 / 100.0,
                                    brightness as f32 / 100.0,
                                    opacity.clamp(0.0, 255.0) as u8,
                                )
                            }
                            _ => {
                                if entries.keys().any(|key| {
                                    matches!(
                                        key.as_str(),
                                        "hue" | "saturation" | "brightness" | "opacity"
                                    )
                                }) {
                                    return None;
                                }
                                defaults.argb
                            }
                        },
                    },
                };
                // When `chroma` is the legacy nested object, read the flag from inside it;
                // falling back to the object itself would always fail to parse as a bool
                // and drop the whole colour (e.g. `{"chroma": {"chromaSpeed": 60}}`).
                let chroma_source = match nested {
                    Some(nested) => nested.get("chroma"),
                    None => entries.get("chroma"),
                };
                let chroma = match chroma_source {
                    Some(value) => bool_field(value)?,
                    None => defaults.chroma,
                };
                let speed_source = nested
                    .and_then(|nested| nested.get("chromaSpeed"))
                    .or_else(|| entries.get("chromaSpeed"));
                let chroma_speed = match speed_source {
                    Some(value) => number_field(Some(value))
                        .map(|speed| speed.clamp(0.0, 255.0) as u8)
                        .unwrap_or(defaults.chroma_speed),
                    None => defaults.chroma_speed,
                };
                let type_source = nested
                    .and_then(|nested| nested.get("chromaType"))
                    .or_else(|| entries.get("chromaType"));
                let chroma_type = match type_source {
                    Some(value) => ChromaType::parse(&text_field(value)?)?,
                    None => defaults.chroma_type,
                };
                Some(ColorValue {
                    argb,
                    chroma,
                    chroma_speed,
                    chroma_type,
                })
            }
            _ => None,
        }
    }

    /// [`ColorValue::from_json`] for an already-typed option value.
    pub fn from_option(value: &OptionValue, defaults: ColorValue) -> Option<Self> {
        match value {
            OptionValue::Color(color) => Some(*color),
            OptionValue::Null => None,
            other => {
                let json = serde_json::to_value(other).ok()?;
                ColorValue::from_json(&json, defaults)
            }
        }
    }

    /// Writes only what differs from `defaults`, matching `AbstractOption#method1`:
    /// `None` when the whole option is default, otherwise an object holding the
    /// value and any changed children, `value` first.
    ///
    /// ARGB is written as a signed 32-bit number, the way `Codec.INT` does: a colour
    /// with alpha `0xFF` becomes negative in the JSON, exactly like Lunar's files.
    pub fn to_option(self, defaults: ColorValue) -> Option<OptionValue> {
        let mut entries = Vec::new();
        if self.argb != defaults.argb {
            entries.push((
                OptionValue::Text("value".to_owned()),
                OptionValue::Integer(i64::from(self.argb as i32)),
            ));
        }
        if self.chroma != defaults.chroma {
            entries.push((
                OptionValue::Text("chroma".to_owned()),
                OptionValue::Boolean(self.chroma),
            ));
        }
        if self.chroma_speed != defaults.chroma_speed {
            entries.push((
                OptionValue::Text("chromaSpeed".to_owned()),
                OptionValue::Integer(i64::from(self.chroma_speed)),
            ));
        }
        if self.chroma_type != defaults.chroma_type {
            entries.push((
                OptionValue::Text("chromaType".to_owned()),
                OptionValue::Text(self.chroma_type.as_str().to_owned()),
            ));
        }
        if entries.is_empty() {
            None
        } else {
            Some(OptionValue::Map(entries))
        }
    }

    /// Every field, in Lunar's order: `value`, `chroma`, `chromaSpeed`, `chromaType`.
    /// This is the always-loadable form; `to_option` is the exact-minimal one.
    pub fn fields(self) -> [(&'static str, OptionValue); 4] {
        [
            (
                "value",
                OptionValue::Integer(i64::from(self.argb as i32)),
            ),
            ("chroma", OptionValue::Boolean(self.chroma)),
            (
                "chromaSpeed",
                OptionValue::Integer(i64::from(self.chroma_speed)),
            ),
            (
                "chromaType",
                OptionValue::Text(self.chroma_type.as_str().to_owned()),
            ),
        ]
    }
}

fn text_field(value: &Value) -> Option<String> {
    match value {
        Value::String(text) => Some(text.clone()),
        Value::Number(number) => Some(number.to_string()),
        _ => None,
    }
}

fn bool_field(value: &Value) -> Option<bool> {
    match value {
        Value::Bool(flag) => Some(*flag),
        Value::String(text) => match text.trim().to_ascii_lowercase().as_str() {
            "true" | "1" | "yes" | "on" => Some(true),
            "false" | "0" | "no" | "off" => Some(false),
            _ => None,
        },
        _ => None,
    }
}

fn number_field(value: Option<&Value>) -> Option<f64> {
    match value? {
        Value::Number(number) => number.as_f64(),
        Value::String(text) => parse_f64_text(text),
        _ => None,
    }
}

fn value_from_json(value: &Value) -> Option<u32> {
    match value {
        Value::Number(number) => argb_from_number(number),
        Value::String(text) => parse_argb_text(text),
        _ => None,
    }
}

/// ARGB from a JSON number: unsigned values pass through, signed values wrap
/// (Java's `int` is signed, so `-1627389952` is `0x9F000000`).
pub fn argb_from_number(number: &Number) -> Option<u32> {
    if let Some(value) = number.as_u64() {
        Some(value as u32)
    } else {
        number.as_i64().map(|value| value as i32 as u32)
    }
}

/// ARGB from text: `#AARRGGBB`, `#RRGGBB` (alpha 0, as Lunar's `Long.parseLong` path
/// produces), `0x...` hex or decimal, with a trailing `L` tolerated.
pub fn parse_argb_text(text: &str) -> Option<u32> {
    let text = text.trim();
    if let Some(rest) = text.strip_prefix('#') {
        return match rest.len() {
            8 => u32::from_str_radix(rest, 16).ok(),
            6 => u32::from_str_radix(rest, 16).ok(),
            _ => None,
        };
    }
    let text = text.strip_suffix(['l', 'L']).unwrap_or(text);
    if let Some(rest) = text.strip_prefix("0x").or_else(|| text.strip_prefix("0X")) {
        return u32::from_str_radix(rest, 16).ok();
    }
    text.parse::<i64>().ok().map(|value| value as i32 as u32)
}

/// Parses a decimal with either `.` or `,` as the separator, tolerating a `F`/`D` suffix.
pub fn parse_f64_text(text: &str) -> Option<f64> {
    let text = text.trim();
    let text = text.trim_end_matches(['f', 'F', 'd', 'D']);
    let normalized = if text.contains('.') {
        text.replace(',', "")
    } else {
        text.replace(',', ".")
    };
    normalized.parse::<f64>().ok()
}

/// Java's `Color.HSBtoRGB`, with an explicit alpha byte.
pub fn hsb_to_argb(hue: f32, saturation: f32, brightness: f32, alpha: u8) -> u32 {
    let hue = hue.rem_euclid(1.0) * 6.0;
    let saturation = saturation.clamp(0.0, 1.0);
    let brightness = brightness.clamp(0.0, 1.0);
    let sector = hue.floor() as i32;
    let fraction = hue - sector as f32;
    let p = brightness * (1.0 - saturation);
    let q = brightness * (1.0 - saturation * fraction);
    let t = brightness * (1.0 - saturation * (1.0 - fraction));
    let (red, green, blue) = match sector.rem_euclid(6) {
        0 => (brightness, t, p),
        1 => (q, brightness, p),
        2 => (p, brightness, t),
        3 => (p, q, brightness),
        4 => (t, p, brightness),
        _ => (brightness, p, q),
    };
    let byte = |channel: f32| (channel * 255.0).round().clamp(0.0, 255.0) as u32;
    ((alpha as u32) << 24) | (byte(red) << 16) | (byte(green) << 8) | byte(blue)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn reads_bare_numbers_and_signed_argb() {
        let defaults = ColorValue::default();
        let color = ColorValue::from_json(&json!(1543767044u32), defaults).unwrap();
        assert_eq!(color.argb, 1543767044);
        assert_eq!(color.chroma_speed, DEFAULT_CHROMA_SPEED);
        // Lunar writes Java ints; a high alpha is a negative JSON number.
        let color = ColorValue::from_json(&json!(-1627389952i64), defaults).unwrap();
        assert_eq!(color.argb, 0x9F00_0000);
        assert_eq!(color.alpha(), 0x9F);
    }

    #[test]
    fn reads_flat_object_and_keeps_defaults_for_omitted_children() {
        let defaults = ColorValue::from_argb(0xFF11_2233);
        let color = ColorValue::from_json(
            &json!({"value": 1543767044u32, "chroma": true}),
            defaults,
        )
        .unwrap();
        assert_eq!(color.argb, 1543767044);
        assert!(color.chroma);
        assert_eq!(color.chroma_speed, DEFAULT_CHROMA_SPEED);
        assert_eq!(color.chroma_type, ChromaType::Wave);

        let color = ColorValue::from_json(&json!({"chromaSpeed": 60}), defaults).unwrap();
        assert_eq!(color.argb, defaults.argb);
        assert_eq!(color.chroma_speed, 60);

        let color = ColorValue::from_json(&json!({"value": 1, "chromaType": "SHIFT"}), defaults)
            .unwrap();
        assert_eq!(color.chroma_type, ChromaType::Shift);
    }

    #[test]
    fn reads_legacy_nested_chroma_object() {
        let defaults = ColorValue::from_argb(0xFF00_0000);
        let color = ColorValue::from_json(
            &json!({
                "value": 255,
                "chroma": {"chroma": true, "chromaSpeed": 60, "chromaType": "shift"}
            }),
            defaults,
        )
        .unwrap();
        assert_eq!(color.argb, 255);
        assert!(color.chroma);
        assert_eq!(color.chroma_speed, 60);
        assert_eq!(color.chroma_type, ChromaType::Shift);
    }

    #[test]
    fn legacy_nested_chroma_keeps_the_colour_when_the_inner_flag_is_absent() {
        let defaults = ColorValue::from_argb(0xFF00_0000);
        let color = ColorValue::from_json(
            &json!({"value": 255, "chroma": {"chromaSpeed": 60, "chromaType": "shift"}}),
            defaults,
        )
        .expect("a nested chroma object without the inner flag still parses");
        assert_eq!(color.argb, 255);
        assert!(!color.chroma, "missing inner flag keeps the default");
        assert_eq!(color.chroma_speed, 60);
        assert_eq!(color.chroma_type, ChromaType::Shift);
    }

    #[test]
    fn reads_legacy_hex_and_hsb_forms() {
        let defaults = ColorValue::default();
        assert_eq!(
            ColorValue::from_json(&json!("#FF00FF00"), defaults).unwrap().argb,
            0xFF00_FF00
        );
        assert_eq!(
            ColorValue::from_json(&json!("0x7F00FF00"), defaults).unwrap().argb,
            0x7F00_FF00
        );
        assert_eq!(
            ColorValue::from_json(&json!({"hex": "#000000FF"}), defaults)
                .unwrap()
                .argb,
            0x0000_00FF
        );
        // Pure red in HSB, fully opaque.
        let red = ColorValue::from_json(
            &json!({"hue": 0, "saturation": 100, "brightness": 100, "opacity": 255}),
            defaults,
        )
        .unwrap();
        assert_eq!(red.argb, 0xFFFF_0000);
        let half = ColorValue::from_json(
            &json!({"hue": 120, "saturation": 100, "brightness": 100, "opacity": 128}),
            defaults,
        )
        .unwrap();
        assert_eq!(half.argb, 0x8000_FF00);
    }

    #[test]
    fn writes_only_changed_fields_in_order() {
        let defaults = ColorValue::from_argb(0xFF00_0000);
        assert_eq!(defaults.to_option(defaults), None);

        let chroma = ColorValue {
            chroma: true,
            ..defaults
        };
        assert_eq!(
            chroma.to_option(defaults),
            Some(OptionValue::Map(vec![(
                OptionValue::Text("chroma".into()),
                OptionValue::Boolean(true)
            )]))
        );

        let changed = ColorValue {
            argb: 0xFF11_2233,
            chroma: true,
            chroma_speed: 60,
            chroma_type: ChromaType::Shift,
        };
        let entries = match changed.to_option(defaults).unwrap() {
            OptionValue::Map(entries) => entries,
            other => panic!("expected map, got {other:?}"),
        };
        let keys: Vec<&str> = entries
            .iter()
            .map(|(key, _)| key.as_text().unwrap())
            .collect();
        assert_eq!(keys, ["value", "chroma", "chromaSpeed", "chromaType"]);
        assert_eq!(entries[0].1, OptionValue::Integer(i64::from(0xFF11_2233u32 as i32)));
        assert_eq!(entries[3].1, OptionValue::Text("shift".into()));
    }

    #[test]
    fn normalizes_alpha_and_speed() {
        let color = ColorValue {
            argb: 0x0011_2233,
            chroma_speed: 0,
            ..ColorValue::default()
        };
        let opaque = color.normalize(true);
        assert_eq!(opaque.argb, 0x0011_2233);
        assert_eq!(opaque.chroma_speed, MIN_CHROMA_SPEED);

        let forced = color.normalize(false);
        assert_eq!(forced.argb, 0xFF11_2233);

        let fast = ColorValue {
            chroma_speed: 255,
            ..color
        }
        .normalize(true);
        assert_eq!(fast.chroma_speed, MAX_CHROMA_SPEED);
        assert_eq!(fast.alpha(), 0x00);
        assert_eq!(fast.rgb(), 0x0011_2233);
        assert_eq!(fast.with_alpha(0xAB).argb, 0xAB11_2233);
    }

    #[test]
    fn malformed_colours_fail_closed() {
        let defaults = ColorValue::default();
        for bad in [
            json!(null),
            json!(true),
            json!([1, 2]),
            json!("#GGGGGG"),
            json!("#12345"),
            json!("not a colour"),
            json!({"value": "nope"}),
            json!({"opacity": 10}),
        ] {
            assert_eq!(ColorValue::from_json(&bad, defaults), None, "{bad}");
        }
    }

    #[test]
    fn chroma_type_parses_case_insensitively() {
        assert_eq!(ChromaType::parse("wave"), Some(ChromaType::Wave));
        assert_eq!(ChromaType::parse(" SHIFT "), Some(ChromaType::Shift));
        assert_eq!(ChromaType::parse("spin"), None);
        assert_eq!(ChromaType::default(), ChromaType::Wave);
        assert_eq!(ChromaType::Shift.to_string(), "shift");
    }

    #[test]
    fn from_option_reads_typed_and_json_map_values() {
        let defaults = ColorValue::default();
        let typed = OptionValue::Color(ColorValue::from_argb(0xFFAA_BBCC));
        assert_eq!(
            ColorValue::from_option(&typed, defaults).unwrap().argb,
            0xFFAA_BBCC
        );
        let map = OptionValue::Map(vec![
            (OptionValue::Text("value".into()), OptionValue::Integer(7)),
            (OptionValue::Text("chroma".into()), OptionValue::Boolean(true)),
        ]);
        let color = ColorValue::from_option(&map, defaults).unwrap();
        assert_eq!(color.argb, 7);
        assert!(color.chroma);
        assert_eq!(ColorValue::from_option(&OptionValue::Null, defaults), None);
    }
}
