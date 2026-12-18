//! Validation and clamping for option values.
//!
//! Two rules, kept apart:
//!
//! - *Malformed* input is an error: a non-finite number, a keybind that is not a key
//!   name, an enum id outside the declared choices, a duplicate map key.
//! - *Out-of-range* input is clamped, because Lunar's setter clamps against the
//!   `NumberRule` and the UI expects a usable value back.
//!
//! Collections are bounded by content only: every element is validated recursively
//! and no arbitrary length cap is imposed. Map keys must be unique after rendering,
//! and set/multi-select elements must be unique, because those are set semantics.

use super::color::{ColorValue, MAX_CHROMA_SPEED, MIN_CHROMA_SPEED};
use super::keybind::KeyCombo;
use super::spec::ConstOptionSpec;
use super::value::{OptionError, OptionValue, MAX_SOUND_VOLUME};

/// Parses a keybind name, rejecting anything that is not a key.
pub fn parse_keybind(text: &str) -> Result<KeyCombo, OptionError> {
    KeyCombo::parse(text)
        .ok_or_else(|| OptionError::malformed(format!("not a keybind: {text:?}")))
}

/// Clamps to `min..=max` and rounds to the nearest `step` (anchored at `min`, or 0).
///
/// `step` is an increment: `0.01` means hundredths. Non-finite input, an inverted
/// range or a non-positive step is an error, never a silent pass-through.
pub fn clamp_f64(
    value: f64,
    min: Option<f64>,
    max: Option<f64>,
    step: Option<f64>,
) -> Result<f64, OptionError> {
    if !value.is_finite() {
        return Err(OptionError::malformed("non-finite number"));
    }
    if let (Some(min), Some(max)) = (min, max) {
        if min > max {
            return Err(OptionError::not_allowed(format!(
                "inverted range {min}..{max}"
            )));
        }
    }
    if let Some(step) = step {
        if !step.is_finite() || step <= 0.0 {
            return Err(OptionError::not_allowed(format!(
                "step must be positive, got {step}"
            )));
        }
    }
    let mut clamped = value;
    if let Some(min) = min {
        clamped = clamped.max(min);
    }
    if let Some(max) = max {
        clamped = clamped.min(max);
    }
    if let Some(step) = step {
        let base = min.unwrap_or(0.0);
        let steps = ((clamped - base) / step).round();
        clamped = steps * step + base;
    }
    if let Some(min) = min {
        clamped = clamped.max(min);
    }
    if let Some(max) = max {
        clamped = clamped.min(max);
    }
    Ok(clamped)
}

/// Clamps an integer to `min..=max`, rounding the bounds inward to whole numbers.
pub fn clamp_i64(value: i64, min: Option<f64>, max: Option<f64>) -> i64 {
    let mut clamped = value;
    if let Some(min) = min {
        if (clamped as f64) < min {
            clamped = min.ceil() as i64;
        }
    }
    if let Some(max) = max {
        if (clamped as f64) > max {
            clamped = max.floor() as i64;
        }
    }
    clamped
}

/// Forces opaque alpha when unsupported and clamps the chroma speed to 1-100.
pub fn normalize_color(color: ColorValue, supports_alpha: bool) -> ColorValue {
    color.normalize(supports_alpha)
}

/// Checks an enum id against the declared choices; an empty list accepts anything.
pub fn check_enum_membership(id: &str, allowed: &[&str]) -> Result<(), OptionError> {
    if allowed.is_empty() || allowed.contains(&id) {
        Ok(())
    } else {
        Err(OptionError::not_allowed(format!(
            "enum id {id:?} is not one of {allowed:?}"
        )))
    }
}

/// Structural validation of one value, recursive over collections.
pub fn validate_value(value: &OptionValue) -> Result<(), OptionError> {
    match value {
        OptionValue::Null
        | OptionValue::Boolean(_)
        | OptionValue::Byte(_)
        | OptionValue::Short(_)
        | OptionValue::Integer(_)
        | OptionValue::Long(_)
        | OptionValue::Text(_)
        | OptionValue::Button
        | OptionValue::Label
        | OptionValue::DynamicDropdown(_)
        | OptionValue::AutoTextHotkey(_)
        | OptionValue::TriState(_)
        | OptionValue::Simple(_) => Ok(()),
        OptionValue::Float(value) => {
            if value.is_finite() {
                Ok(())
            } else {
                Err(OptionError::malformed("non-finite float"))
            }
        }
        OptionValue::Double(value) => {
            if value.is_finite() {
                Ok(())
            } else {
                Err(OptionError::malformed("non-finite double"))
            }
        }
        OptionValue::Color(color) => {
            if color.chroma_speed > MAX_CHROMA_SPEED {
                return Err(OptionError::not_allowed(format!(
                    "chroma speed {} above {MAX_CHROMA_SPEED}",
                    color.chroma_speed
                )));
            }
            if color.chroma_speed < MIN_CHROMA_SPEED {
                return Err(OptionError::not_allowed(format!(
                    "chroma speed {} below {MIN_CHROMA_SPEED}",
                    color.chroma_speed
                )));
            }
            Ok(())
        }
        OptionValue::Enum { id, values } => {
            let allowed: Vec<&str> = values.iter().map(String::as_str).collect();
            check_enum_membership(id, &allowed)
        }
        OptionValue::Keybind(combo) | OptionValue::ModifierKeybind(combo) => {
            parse_keybind(&combo.key).map(|_| ())
        }
        OptionValue::Sound(sound) => {
            if sound.volume > MAX_SOUND_VOLUME {
                Err(OptionError::not_allowed(format!(
                    "sound volume {} above {MAX_SOUND_VOLUME}",
                    sound.volume
                )))
            } else {
                Ok(())
            }
        }
        OptionValue::Dropdown(inner) | OptionValue::NamedDropdown(inner) => validate_value(inner),
        OptionValue::MultiSelect(items) | OptionValue::ItemSelect(items) => {
            check_unique(items.iter().map(String::as_str))
        }
        OptionValue::List(items) | OptionValue::MultiNumber(items) => {
            for item in items {
                validate_value(item)?;
            }
            Ok(())
        }
        OptionValue::Set(items) => {
            for item in items {
                validate_value(item)?;
            }
            let rendered: Vec<String> = items
                .iter()
                .map(|item| serde_json::to_string(item).unwrap_or_default())
                .collect();
            check_unique(rendered.iter().map(String::as_str))
        }
        OptionValue::Map(entries) => {
            let mut seen = Vec::with_capacity(entries.len());
            for (key, value) in entries {
                validate_value(key)?;
                validate_value(value)?;
                let text = match key {
                    OptionValue::Text(text) => text.clone(),
                    OptionValue::Enum { id, .. } => id.clone(),
                    other => serde_json::to_string(other).unwrap_or_default(),
                };
                if seen.contains(&text) {
                    return Err(OptionError::not_allowed(format!(
                        "duplicate map key {text:?}"
                    )));
                }
                seen.push(text);
            }
            Ok(())
        }
    }
}

fn check_unique<'a>(items: impl Iterator<Item = &'a str>) -> Result<(), OptionError> {
    let mut seen: Vec<&str> = Vec::new();
    for item in items {
        if seen.contains(&item) {
            return Err(OptionError::not_allowed(format!(
                "duplicate element {item:?}"
            )));
        }
        seen.push(item);
    }
    Ok(())
}

/// Validates a value and applies the spec's range, step, enum choices and colour
/// normalization. Returns the normalized value.
pub fn validate_value_for_spec(
    spec: &ConstOptionSpec,
    value: OptionValue,
) -> Result<OptionValue, OptionError> {
    let mut value = value;
    // Range checks belong to the clamping pass, not the structural one: normalize
    // the two ranges that have children before validating the shape.
    if let OptionValue::Color(color) = value {
        value = OptionValue::Color(normalize_color(color, true));
    }
    if let OptionValue::Sound(mut sound) = value {
        sound.volume = sound.volume.min(MAX_SOUND_VOLUME);
        value = OptionValue::Sound(sound);
    }
    validate_value(&value)?;
    let min = spec.min;
    let max = spec.max;
    let step = spec.step;
    if let Some(kind) = spec.option_type().number_kind() {
        return numeric_value(kind, &value, min, max, step);
    }
    let normalized = match value {
        OptionValue::Double(number) => OptionValue::Double(clamp_f64(number, min, max, step)?),
        OptionValue::Float(number) => OptionValue::Float(clamp_f64(f64::from(number), min, max, step)? as f32),
        OptionValue::Long(number) => OptionValue::Long(clamp_i64(number, min, max)),
        OptionValue::Integer(number) => OptionValue::Integer(clamp_i64(number, min, max)),
        OptionValue::Short(number) => {
            OptionValue::Short(clamp_i64(i64::from(number), min, max).clamp(i64::from(i16::MIN), i64::from(i16::MAX)) as i16)
        }
        OptionValue::Byte(number) => {
            OptionValue::Byte(clamp_i64(i64::from(number), min, max).clamp(i64::from(i8::MIN), i64::from(i8::MAX)) as i8)
        }
        OptionValue::Color(color) => {
            let mut color = normalize_color(color, true);
            if min.is_some() || max.is_some() {
                let signed = i64::from(color.argb as i32);
                color.argb = clamp_i64(signed, min, max) as i32 as u32;
            }
            OptionValue::Color(color)
        }
        OptionValue::Enum { id, values } => {
            check_enum_membership(&id, spec.enum_values)?;
            let values = if spec.enum_values.is_empty() {
                values
            } else {
                spec.enum_values.iter().map(|value| (*value).to_owned()).collect()
            };
            OptionValue::Enum { id, values }
        }
        OptionValue::Keybind(combo) => {
            parse_keybind(&combo.key)?;
            OptionValue::Keybind(combo)
        }
        OptionValue::ModifierKeybind(combo) => {
            parse_keybind(&combo.key)?;
            OptionValue::ModifierKeybind(combo)
        }
        OptionValue::Sound(mut sound) => {
            sound.volume = sound.volume.min(MAX_SOUND_VOLUME);
            OptionValue::Sound(sound)
        }
        OptionValue::MultiSelect(items) => {
            for item in &items {
                if item.is_empty() {
                    return Err(OptionError::malformed("empty multi-select id"));
                }
            }
            OptionValue::MultiSelect(items)
        }
        OptionValue::ItemSelect(items) => {
            for item in &items {
                if item.is_empty() {
                    return Err(OptionError::malformed("empty item id"));
                }
            }
            OptionValue::ItemSelect(items)
        }
        OptionValue::List(items) => {
            OptionValue::List(validate_children(spec, items)?)
        }
        OptionValue::MultiNumber(items) => {
            OptionValue::MultiNumber(validate_children(spec, items)?)
        }
        OptionValue::Set(items) => OptionValue::Set(validate_children(spec, items)?),
        OptionValue::Map(entries) => {
            let mut normalized = Vec::with_capacity(entries.len());
            for (key, value) in entries {
                normalized.push((
                    validate_value_for_spec(spec, key)?,
                    validate_value_for_spec(spec, value)?,
                ));
            }
            OptionValue::Map(normalized)
        }
        OptionValue::Dropdown(inner) => {
            OptionValue::Dropdown(Box::new(validate_value_for_spec(spec, *inner)?))
        }
        OptionValue::NamedDropdown(inner) => {
            OptionValue::NamedDropdown(Box::new(validate_value_for_spec(spec, *inner)?))
        }
        other => other,
    };
    Ok(normalized)
}

fn numeric_value(
    kind: super::factory::NumberKind,
    value: &OptionValue,
    min: Option<f64>,
    max: Option<f64>,
    step: Option<f64>,
) -> Result<OptionValue, OptionError> {
    use super::factory::NumberKind;
    if value.is_null() {
        return Ok(match kind {
            NumberKind::Double => OptionValue::Double(0.0),
            NumberKind::Float => OptionValue::Float(0.0),
            NumberKind::Long => OptionValue::Long(0),
            NumberKind::Int => OptionValue::Integer(0),
            NumberKind::Short => OptionValue::Short(0),
            NumberKind::Byte => OptionValue::Byte(0),
        });
    }
    match kind {
        NumberKind::Double => {
            let number = value
                .as_f64()
                .ok_or_else(|| OptionError::malformed("not a number"))?;
            Ok(OptionValue::Double(clamp_f64(number, min, max, step)?))
        }
        NumberKind::Float => {
            let number = value
                .as_f64()
                .ok_or_else(|| OptionError::malformed("not a number"))?;
            Ok(OptionValue::Float(
                clamp_f64(number, min, max, step)? as f32
            ))
        }
        NumberKind::Long => Ok(OptionValue::Long(clamped_integer(value, min, max)?)),
        NumberKind::Int => Ok(OptionValue::Integer(clamped_integer(value, min, max)?)),
        NumberKind::Short => Ok(OptionValue::Short(
            clamped_integer(value, min, max)?
                .clamp(i64::from(i16::MIN), i64::from(i16::MAX)) as i16,
        )),
        NumberKind::Byte => Ok(OptionValue::Byte(
            clamped_integer(value, min, max)?.clamp(i64::from(i8::MIN), i64::from(i8::MAX)) as i8,
        )),
    }
}

fn clamped_integer(
    value: &OptionValue,
    min: Option<f64>,
    max: Option<f64>,
) -> Result<i64, OptionError> {
    let raw = match value.as_i64() {
        Some(number) => number,
        None => value
            .as_f64()
            .filter(|number| number.is_finite())
            .ok_or_else(|| OptionError::malformed("not an integer"))?
            .round() as i64,
    };
    Ok(clamp_i64(raw, min, max))
}

fn validate_children(
    spec: &ConstOptionSpec,
    items: Vec<OptionValue>,
) -> Result<Vec<OptionValue>, OptionError> {
    items
        .into_iter()
        .map(|item| validate_value_for_spec(spec, item))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::options::factory::FactoryMethod;
    use crate::options::ChromaType;

    #[test]
    fn clamps_to_range_and_rounds_to_step() {
        assert_eq!(clamp_f64(5.0, Some(0.0), Some(1.0), None).unwrap(), 1.0);
        assert_eq!(clamp_f64(-5.0, Some(0.0), Some(1.0), None).unwrap(), 0.0);
        assert_eq!(clamp_f64(0.5, None, None, None).unwrap(), 0.5);
        let stepped = clamp_f64(0.333, Some(0.0), Some(1.0), Some(0.01)).unwrap();
        assert!((stepped - 0.33).abs() < 1e-9, "{stepped}");
        let anchored = clamp_f64(1.26, Some(0.25), Some(5.0), Some(0.5)).unwrap();
        assert!((anchored - 1.25).abs() < 1e-9, "{anchored}");
        assert_eq!(clamp_f64(7.0, Some(0.0), Some(5.0), Some(1.0)).unwrap(), 5.0);
    }

    #[test]
    fn rejects_non_finite_inverted_and_bad_step() {
        assert!(clamp_f64(f64::NAN, None, None, None).is_err());
        assert!(clamp_f64(f64::INFINITY, None, None, None).is_err());
        assert!(clamp_f64(1.0, Some(2.0), Some(1.0), None).is_err());
        assert!(clamp_f64(1.0, None, None, Some(0.0)).is_err());
        assert!(clamp_f64(1.0, None, None, Some(-1.0)).is_err());
    }

    #[test]
    fn clamps_integers_with_inward_bounds() {
        assert_eq!(clamp_i64(5, Some(0.0), Some(3.0)), 3);
        assert_eq!(clamp_i64(-5, Some(0.0), None), 0);
        assert_eq!(clamp_i64(2, Some(2.5), None), 3);
        assert_eq!(clamp_i64(2, None, Some(1.5)), 1);
        assert_eq!(clamp_i64(2, None, None), 2);
    }

    #[test]
    fn enum_membership_fails_closed() {
        assert!(check_enum_membership("wave", &["wave", "shift"]).is_ok());
        assert!(check_enum_membership("spin", &["wave", "shift"]).is_err());
        assert!(check_enum_membership("anything", &[]).is_ok());
    }

    #[test]
    fn validates_collections_by_content_without_a_length_cap() {
        let big: Vec<OptionValue> = (0..10_000)
            .map(|index| OptionValue::Integer(index))
            .collect();
        assert!(validate_value(&OptionValue::List(big)).is_ok());

        let bad = OptionValue::List(vec![OptionValue::Double(f64::NAN)]);
        assert!(validate_value(&bad).is_err());

        let duplicate_set = OptionValue::Set(vec![
            OptionValue::Text("a".into()),
            OptionValue::Text("a".into()),
        ]);
        assert!(validate_value(&duplicate_set).is_err());

        let duplicate_map = OptionValue::Map(vec![
            (OptionValue::Text("k".into()), OptionValue::Integer(1)),
            (OptionValue::Text("k".into()), OptionValue::Integer(2)),
        ]);
        assert!(validate_value(&duplicate_map).is_err());

        let repeated_list = OptionValue::List(vec![
            OptionValue::Text("a".into()),
            OptionValue::Text("a".into()),
        ]);
        assert!(validate_value(&repeated_list).is_ok());
    }

    #[test]
    fn validates_keybinds_and_sounds() {
        assert!(validate_value(&OptionValue::Keybind(KeyCombo::parse("KEY_Y").unwrap())).is_ok());
        assert!(validate_value(&OptionValue::Keybind(KeyCombo {
            key: "not a key".into(),
            ..KeyCombo::none()
        }))
        .is_err());
        assert!(validate_value(&OptionValue::Sound(super::super::value::SoundValue {
            id: "bell".into(),
            volume: 101
        }))
        .is_err());
    }

    #[test]
    fn spec_validation_clamps_and_normalizes() {
        let spec = ConstOptionSpec::new("scale", FactoryMethod::Method2)
            .with_range(0.25, 5.0)
            .with_step(0.01);
        let value = validate_value_for_spec(&spec, OptionValue::Float(9.0)).unwrap();
        assert_eq!(value, OptionValue::Float(5.0));
        let value = validate_value_for_spec(&spec, OptionValue::Float(0.333)).unwrap();
        match value {
            OptionValue::Float(number) => assert!((number - 0.33).abs() < 1e-6, "{number}"),
            other => panic!("expected float, got {other:?}"),
        }

        let bytes = ConstOptionSpec::new("byte", FactoryMethod::Method6);
        assert_eq!(
            validate_value_for_spec(&bytes, OptionValue::Integer(9999)).unwrap(),
            OptionValue::Byte(127)
        );
        assert_eq!(
            validate_value_for_spec(&bytes, OptionValue::Integer(-9999)).unwrap(),
            OptionValue::Byte(-128)
        );

        let shorts = ConstOptionSpec::new("short", FactoryMethod::Method5);
        assert_eq!(
            validate_value_for_spec(&shorts, OptionValue::Integer(70000)).unwrap(),
            OptionValue::Short(i16::MAX)
        );

        let colors = ConstOptionSpec::new("color", FactoryMethod::Method8);
        let color = ColorValue {
            argb: 0x0011_2233,
            chroma_speed: 0,
            ..ColorValue::default()
        };
        let value = validate_value_for_spec(&colors, OptionValue::Color(color)).unwrap();
        match value {
            OptionValue::Color(color) => {
                assert_eq!(color.argb, 0x0011_2233);
                assert_eq!(color.chroma_speed, MIN_CHROMA_SPEED);
            }
            other => panic!("expected colour, got {other:?}"),
        }
    }

    #[test]
    fn spec_validation_checks_enum_choices_and_fills_them() {
        let spec = ConstOptionSpec::new("mode", FactoryMethod::Method9)
            .with_enum_values(&["wave", "shift"]);
        let value = validate_value_for_spec(
            &spec,
            OptionValue::Enum {
                id: "wave".into(),
                values: Vec::new(),
            },
        )
        .unwrap();
        assert_eq!(
            value,
            OptionValue::Enum {
                id: "wave".into(),
                values: vec!["wave".into(), "shift".into()]
            }
        );
        let bad = validate_value_for_spec(
            &spec,
            OptionValue::Enum {
                id: "spin".into(),
                values: Vec::new(),
            },
        );
        assert!(bad.is_err());
    }

    #[test]
    fn spec_validation_recurses_into_collections() {
        let spec = ConstOptionSpec::new("list", FactoryMethod::Method29).with_range(0.0, 10.0);
        let value = OptionValue::List(vec![
            OptionValue::Double(-1.0),
            OptionValue::Double(99.0),
        ]);
        assert_eq!(
            validate_value_for_spec(&spec, value).unwrap(),
            OptionValue::List(vec![
                OptionValue::Double(0.0),
                OptionValue::Double(10.0)
            ])
        );
    }

    #[test]
    fn normalizes_colour_alpha_flag() {
        let color = ColorValue {
            argb: 0x0011_2233,
            ..ColorValue::default()
        };
        assert_eq!(normalize_color(color, true).argb, 0x0011_2233);
        assert_eq!(normalize_color(color, false).argb, 0xFF11_2233);
        assert_eq!(
            normalize_color(
                ColorValue {
                    chroma_type: ChromaType::Shift,
                    ..color
                },
                true
            )
            .chroma_type,
            ChromaType::Shift
        );
    }
}
