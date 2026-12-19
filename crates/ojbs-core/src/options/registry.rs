//! Registry integration: spec + persisted text -> typed value, and back.
//!
//! [`registry_options`] flattens every `ModuleDef.default_options` row across
//! [`crate::modules::REGISTRY`] into typed specs; [`option_from_spec`] builds a value
//! from a spec and the text stored in config/`mods.json`; [`option_to_persisted`]
//! serializes it back with default omission. The legacy bridge keeps its string pairs
//! until it learns the richer rows - nothing here changes those tables.

use serde_json::Value;

use super::color::ColorValue;
use super::factory::{FactoryMethod, OptionType};
use super::keybind::KeyCombo;
use super::spec::ConstOptionSpec;
use super::validate::validate_value_for_spec;
use super::value::{OptionError, OptionValue, SoundValue, TriState};
use crate::modules::REGISTRY;

/// One option declared by the HUD registry, with its module id attached.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RegistryOption {
    /// `ModuleDef.id` of the owning module.
    pub module: &'static str,
    /// Option key, unique within the module.
    pub key: &'static str,
    /// Inferred factory method.
    pub factory: FactoryMethod,
    /// Default text, verbatim from `ModuleDef.default_options`.
    pub default: &'static str,
    pub min: Option<f64>,
    pub max: Option<f64>,
    pub step: Option<f64>,
}

impl RegistryOption {
    /// The `const`-friendly spec for this row.
    pub fn spec(&self) -> ConstOptionSpec {
        let mut spec = ConstOptionSpec::new(self.key, self.factory).with_default(self.default);
        if let (Some(min), Some(max)) = (self.min, self.max) {
            spec = spec.with_range(min, max);
        }
        if let Some(step) = self.step {
            spec = spec.with_step(step);
        }
        spec
    }
}

/// Every option across every module in [`REGISTRY`], in declaration order.
pub fn registry_options() -> Vec<RegistryOption> {
    REGISTRY
        .iter()
        .flat_map(|def| {
            def.default_options
                .iter()
                .map(move |(key, default)| RegistryOption {
                    module: def.id,
                    key,
                    factory: super::spec::infer_factory(key, default),
                    default,
                    min: None,
                    max: None,
                    step: None,
                })
        })
        .collect()
}

/// Looks up one registry option by module id and option key.
pub fn registry_option(module: &str, key: &str) -> Option<RegistryOption> {
    let def = REGISTRY.iter().find(|def| def.id == module)?;
    let (key, default) = def
        .default_options
        .iter()
        .find(|(candidate, _)| *candidate == key)?;
    Some(RegistryOption {
        module: def.id,
        key,
        factory: super::spec::infer_factory(key, default),
        default,
        min: None,
        max: None,
        step: None,
    })
}

/// Builds a typed value from a spec and persisted text.
///
/// Empty text means "use the default". A value that is not JSON is treated as a bare
/// string (Lunar stores `"ojbs"` unquoted in the legacy pair format). The result is
/// validated and clamped against the spec's range, step, choices and colour rules.
pub fn option_from_spec(
    spec: &ConstOptionSpec,
    persisted: &str,
) -> Result<OptionValue, OptionError> {
    let trimmed = persisted.trim();
    let raw = if trimmed.is_empty() {
        spec.default.trim()
    } else {
        trimmed
    };
    // A JSON null means "not set": fall back to the spec default, like a missing key.
    let text = if raw.eq_ignore_ascii_case("null") {
        spec.default.trim()
    } else {
        raw
    };
    let json: Option<Value> = if text.is_empty() {
        None
    } else {
        Some(
            serde_json::from_str::<Value>(text)
                .unwrap_or_else(|_| Value::String(text.to_owned())),
        )
    };
    let value = if spec.option_type() == OptionType::Map && !text.is_empty() {
        // The OptionValue visitor keeps document order; serde_json::Value's map does not.
        match serde_json::from_str::<OptionValue>(text) {
            Ok(OptionValue::Map(entries)) => OptionValue::Map(entries),
            _ => value_from_json(spec, json.as_ref())?,
        }
    } else {
        value_from_json(spec, json.as_ref())?
    };
    validate_value_for_spec(spec, value)
}

/// Serializes a value to its canonical JSON text.
pub fn option_to_string(value: &OptionValue) -> Result<String, OptionError> {
    serde_json::to_string(value).map_err(|err| OptionError::malformed(err.to_string()))
}

/// Serializes a value the way `mods.json` stores it: the empty string when it equals
/// the spec's default, otherwise the minimal form with default-equal children dropped.
pub fn option_to_persisted(
    spec: &ConstOptionSpec,
    value: &OptionValue,
) -> Result<String, OptionError> {
    let default = option_from_spec(spec, "")?;
    match value.to_persisted(&default) {
        None => Ok(String::new()),
        Some(value) => option_to_string(&value),
    }
}

fn value_from_json(
    spec: &ConstOptionSpec,
    json: Option<&Value>,
) -> Result<OptionValue, OptionError> {
    let ty = spec.option_type();
    let Some(json) = json.filter(|json| !json.is_null()) else {
        return default_value(ty, spec);
    };
    // AbstractOption#load: with children, the wrapper holds the value under "value".
    let json = match json {
        Value::Object(entries)
            if ty.takes_bare_value_wrapper() && entries.contains_key("value") =>
        {
            entries.get("value").unwrap()
        }
        other => other,
    };
    match ty {
        OptionType::Double => Ok(OptionValue::Double(number_f64(json)?)),
        OptionType::Float => Ok(OptionValue::Float(number_f64(json)? as f32)),
        OptionType::Long => Ok(OptionValue::Long(number_i64(json)?)),
        OptionType::Int => Ok(OptionValue::Integer(number_i64(json)?)),
        OptionType::Short => Ok(OptionValue::Short(
            number_i64(json)?.clamp(i64::from(i16::MIN), i64::from(i16::MAX)) as i16,
        )),
        OptionType::Byte => Ok(OptionValue::Byte(
            number_i64(json)?.clamp(i64::from(i8::MIN), i64::from(i8::MAX)) as i8,
        )),
        OptionType::Toggle => Ok(OptionValue::Boolean(bool_value(json)?)),
        OptionType::Color => {
            let defaults = color_defaults(spec);
            ColorValue::from_json(json, defaults)
                .map(OptionValue::Color)
                .ok_or_else(|| OptionError::malformed(format!("not a colour: {json}")))
        }
        OptionType::Enum => {
            let id = text_value(json)?;
            Ok(OptionValue::Enum {
                id,
                values: spec
                    .enum_values
                    .iter()
                    .map(|value| (*value).to_owned())
                    .collect(),
            })
        }
        OptionType::TriState => tri_state_value(json).map(OptionValue::TriState),
        // A text option stores any text: a bare `true` / `false` is a JSON bool, but
        // Lunar's string codec reads it back as the text it was written as.
        OptionType::Text => Ok(OptionValue::Text(match json {
            Value::Bool(flag) => flag.to_string(),
            other => text_value(other)?,
        })),
        OptionType::Sound => SoundValue::from_json(json)
            .map(OptionValue::Sound)
            .ok_or_else(|| OptionError::malformed(format!("not a sound: {json}"))),
        OptionType::Button => Ok(OptionValue::Button),
        OptionType::Label => Ok(OptionValue::Label),
        OptionType::AutoTextHotkey => Ok(OptionValue::AutoTextHotkey(text_value(json)?)),
        OptionType::Keybind => KeyCombo::from_json(json)
            .map(OptionValue::Keybind)
            .ok_or_else(|| OptionError::malformed(format!("not a keybind: {json}"))),
        OptionType::ModifierKeybind => KeyCombo::from_json(json)
            .map(OptionValue::ModifierKeybind)
            .ok_or_else(|| OptionError::malformed(format!("not a keybind: {json}"))),
        OptionType::DynamicDropdown => Ok(OptionValue::DynamicDropdown(text_value(json)?)),
        OptionType::MultiNumber => Ok(OptionValue::MultiNumber(elements(json)?)),
        OptionType::List => Ok(OptionValue::List(elements(json)?)),
        OptionType::Set => Ok(OptionValue::Set(elements(json)?)),
        OptionType::Dropdown => Ok(OptionValue::Dropdown(Box::new(
            OptionValue::from_json(json)?,
        ))),
        OptionType::NamedDropdown => Ok(OptionValue::NamedDropdown(Box::new(
            OptionValue::from_json(json)?,
        ))),
        OptionType::MultiSelect => Ok(OptionValue::MultiSelect(string_elements(json)?)),
        OptionType::ItemSelect => Ok(OptionValue::ItemSelect(string_elements(json)?)),
        OptionType::Map => {
            // Re-read the text directly when it was JSON: the OptionValue visitor
            // keeps document order, which serde_json::Value's map does not.
            if let Value::Object(entries) = json {
                let mut map = Vec::with_capacity(entries.len());
                for (key, value) in entries {
                    map.push((
                        OptionValue::Text(key.clone()),
                        OptionValue::from_json(value)?,
                    ));
                }
                Ok(OptionValue::Map(map))
            } else {
                Err(OptionError::malformed(format!("not a map: {json}")))
            }
        }
        OptionType::Unit => Ok(OptionValue::Null),
        OptionType::Simple => Ok(OptionValue::Simple(json.clone())),
    }
}

fn default_value(ty: OptionType, spec: &ConstOptionSpec) -> Result<OptionValue, OptionError> {
    Ok(match ty {
        OptionType::Double => OptionValue::Double(0.0),
        OptionType::Float => OptionValue::Float(0.0),
        OptionType::Long => OptionValue::Long(0),
        OptionType::Int => OptionValue::Integer(0),
        OptionType::Short => OptionValue::Short(0),
        OptionType::Byte => OptionValue::Byte(0),
        OptionType::Toggle => OptionValue::Boolean(false),
        OptionType::Color => OptionValue::Color(color_defaults(spec)),
        OptionType::Enum => OptionValue::Enum {
            id: String::new(),
            values: spec
                .enum_values
                .iter()
                .map(|value| (*value).to_owned())
                .collect(),
        },
        OptionType::TriState => OptionValue::TriState(TriState::Default),
        OptionType::Text => OptionValue::Text(String::new()),
        OptionType::Sound => OptionValue::Sound(SoundValue::default()),
        OptionType::Button => OptionValue::Button,
        OptionType::Label => OptionValue::Label,
        OptionType::AutoTextHotkey => OptionValue::AutoTextHotkey(String::new()),
        OptionType::Keybind => OptionValue::Keybind(KeyCombo::none()),
        OptionType::ModifierKeybind => OptionValue::ModifierKeybind(KeyCombo::none()),
        OptionType::DynamicDropdown => OptionValue::DynamicDropdown(String::new()),
        OptionType::MultiNumber => OptionValue::MultiNumber(Vec::new()),
        OptionType::Dropdown => OptionValue::Dropdown(Box::new(OptionValue::Null)),
        OptionType::NamedDropdown => OptionValue::NamedDropdown(Box::new(OptionValue::Null)),
        OptionType::MultiSelect => OptionValue::MultiSelect(Vec::new()),
        OptionType::ItemSelect => OptionValue::ItemSelect(Vec::new()),
        OptionType::List => OptionValue::List(Vec::new()),
        OptionType::Set => OptionValue::Set(Vec::new()),
        OptionType::Map => OptionValue::Map(Vec::new()),
        OptionType::Unit => OptionValue::Null,
        OptionType::Simple => OptionValue::Simple(Value::Null),
    })
}

fn color_defaults(spec: &ConstOptionSpec) -> ColorValue {
    let base = ColorValue::default();
    if spec.default.trim().is_empty() {
        return base;
    }
    let value = serde_json::from_str::<Value>(spec.default)
        .unwrap_or_else(|_| Value::String(spec.default.to_owned()));
    ColorValue::from_json(&value, base).unwrap_or(base)
}

fn number_f64(json: &Value) -> Result<f64, OptionError> {
    match json {
        Value::Number(number) => number
            .as_f64()
            .filter(|value| value.is_finite())
            .ok_or_else(|| OptionError::malformed(format!("not a finite number: {json}"))),
        Value::String(text) => super::color::parse_f64_text(text)
            .filter(|value| value.is_finite())
            .ok_or_else(|| OptionError::malformed(format!("not a number: {text:?}"))),
        other => Err(OptionError::malformed(format!("not a number: {other}"))),
    }
}

fn number_i64(json: &Value) -> Result<i64, OptionError> {
    match json {
        Value::Number(number) => {
            if let Some(value) = number.as_i64() {
                Ok(value)
            } else if let Some(value) = number.as_u64() {
                i64::try_from(value)
                    .map_err(|_| OptionError::malformed(format!("integer {value} overflows i64")))
            } else {
                let value = number
                    .as_f64()
                    .filter(|value| value.is_finite())
                    .ok_or_else(|| OptionError::malformed(format!("not a number: {json}")))?;
                Ok(value.round() as i64)
            }
        }
        Value::String(text) => {
            let value = super::color::parse_f64_text(text).ok_or_else(|| {
                OptionError::malformed(format!("not an integer: {text:?}"))
            })?;
            if !value.is_finite() {
                return Err(OptionError::malformed(format!("not finite: {text:?}")));
            }
            Ok(value.round() as i64)
        }
        other => Err(OptionError::malformed(format!("not a number: {other}"))),
    }
}

fn bool_value(json: &Value) -> Result<bool, OptionError> {
    match json {
        Value::Bool(flag) => Ok(*flag),
        Value::String(text) => match text.trim().to_ascii_lowercase().as_str() {
            "true" | "1" | "yes" | "on" => Ok(true),
            "false" | "0" | "no" | "off" => Ok(false),
            _ => Err(OptionError::malformed(format!("not a boolean: {text:?}"))),
        },
        Value::Number(number) => number
            .as_f64()
            .map(|value| value != 0.0)
            .ok_or_else(|| OptionError::malformed(format!("not a boolean: {json}"))),
        other => Err(OptionError::malformed(format!("not a boolean: {other}"))),
    }
}

fn text_value(json: &Value) -> Result<String, OptionError> {
    match json {
        Value::String(text) => Ok(text.clone()),
        Value::Number(number) => Ok(number.to_string()),
        other => Err(OptionError::malformed(format!("not text: {other}"))),
    }
}

fn tri_state_value(json: &Value) -> Result<TriState, OptionError> {
    match json {
        Value::Bool(true) => Ok(TriState::True),
        Value::Bool(false) => Ok(TriState::False),
        other => {
            let text = text_value(other)?;
            TriState::parse(&text)
                .ok_or_else(|| OptionError::malformed(format!("not a tri-state: {text:?}")))
        }
    }
}

fn elements(json: &Value) -> Result<Vec<OptionValue>, OptionError> {
    match json {
        Value::Array(items) => items.iter().map(OptionValue::from_json).collect(),
        other => Err(OptionError::malformed(format!("not an array: {other}"))),
    }
}

fn string_elements(json: &Value) -> Result<Vec<String>, OptionError> {
    match json {
        Value::Array(items) => items
            .iter()
            .map(|item| match item {
                Value::String(text) => Ok(text.clone()),
                other => Err(OptionError::malformed(format!(
                    "multi-select element is not a string: {other}"
                ))),
            })
            .collect(),
        other => Err(OptionError::malformed(format!("not an array: {other}"))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modules::REGISTRY;

    fn spec(key: &'static str, factory: FactoryMethod) -> ConstOptionSpec {
        ConstOptionSpec::new(key, factory)
    }

    #[test]
    fn registry_listing_covers_every_declared_option() {
        let expected: usize = REGISTRY
            .iter()
            .map(|def| def.default_options.len())
            .sum();
        let all = registry_options();
        assert_eq!(all.len(), expected);
        assert!(expected > 0);
        let mut seen = std::collections::HashSet::new();
        for option in &all {
            assert!(
                seen.insert((option.module, option.key)),
                "duplicate registry option {}:{}",
                option.module,
                option.key
            );
            assert!(!option.key.is_empty());
        }
        for def in REGISTRY {
            for (key, _) in def.default_options {
                assert!(
                    all.iter()
                        .any(|option| option.module == def.id && option.key == *key),
                    "{}:{key} missing from the listing",
                    def.id
                );
            }
        }
    }

    #[test]
    fn registry_lookup_finds_and_misses() {
        let option = registry_option("watermark", "text").expect("watermark.text");
        assert_eq!(option.factory, FactoryMethod::Method12);
        assert_eq!(option.default, "ojbs");
        assert_eq!(option.spec().key, "text");
        assert!(registry_option("watermark", "nope").is_none());
        assert!(registry_option("nope", "text").is_none());
    }

    #[test]
    fn every_registry_option_builds_and_round_trips() {
        for option in registry_options() {
            let spec = option.spec();
            let value = option_from_spec(&spec, option.default)
                .unwrap_or_else(|err| panic!("{}:{} default: {err}", option.module, option.key));
            let text = option_to_string(&value)
                .unwrap_or_else(|err| panic!("{}:{} serialize: {err}", option.module, option.key));
            let back = option_from_spec(&spec, &text)
                .unwrap_or_else(|err| panic!("{}:{} reparse {text}: {err}", option.module, option.key));
            assert_eq!(back, value, "{}:{}", option.module, option.key);
            assert_eq!(
                option_to_persisted(&spec, &value).unwrap(),
                "",
                "{}:{} default must be omitted",
                option.module,
                option.key
            );
        }
    }

    #[test]
    fn changed_registry_text_options_persist_the_change() {
        let option = registry_option("watermark", "text").unwrap();
        let spec = option.spec();
        let default = option_from_spec(&spec, "").unwrap();
        assert_eq!(default, OptionValue::Text("ojbs".into()));
        let changed = option_from_spec(&spec, "bench").unwrap();
        assert_eq!(changed, OptionValue::Text("bench".into()));
        assert_eq!(
            option_to_persisted(&spec, &changed).unwrap(),
            "\"bench\""
        );
    }

    #[test]
    fn empty_text_uses_the_default_and_null_is_the_default() {
        let toggle = ConstOptionSpec::new("background", FactoryMethod::Method7).with_default("true");
        assert_eq!(option_from_spec(&toggle, "").unwrap(), OptionValue::Boolean(true));
        assert_eq!(
            option_from_spec(&toggle, "null").unwrap(),
            OptionValue::Boolean(true)
        );
        let text = ConstOptionSpec::new("text", FactoryMethod::Method12).with_default("ojbs");
        assert_eq!(option_from_spec(&text, "").unwrap(), OptionValue::Text("ojbs".into()));
        assert_eq!(
            option_from_spec(&text, "bare words").unwrap(),
            OptionValue::Text("bare words".into())
        );
        let number = ConstOptionSpec::new("scale", FactoryMethod::Method2).with_default("1.0");
        assert_eq!(option_from_spec(&number, "").unwrap(), OptionValue::Float(1.0));
    }

    #[test]
    fn numeric_strings_and_wrappers_load() {
        let integer = ConstOptionSpec::new("value", FactoryMethod::Method4);
        assert_eq!(option_from_spec(&integer, "7").unwrap(), OptionValue::Integer(7));
        assert_eq!(option_from_spec(&integer, "\"7\"").unwrap(), OptionValue::Integer(7));
        assert_eq!(option_from_spec(&integer, "7.0").unwrap(), OptionValue::Integer(7));
        assert_eq!(option_from_spec(&integer, "\"1,001\"").unwrap(), OptionValue::Integer(1));
        assert_eq!(
            option_from_spec(&integer, "{\"value\": 7}").unwrap(),
            OptionValue::Integer(7)
        );
        let float = ConstOptionSpec::new("value", FactoryMethod::Method2);
        assert_eq!(option_from_spec(&float, "\"1,4\"").unwrap(), OptionValue::Float(1.4));
        assert_eq!(option_from_spec(&float, "\"3.0F\"").unwrap(), OptionValue::Float(3.0));
    }

    #[test]
    fn text_options_accept_json_scalar_tokens() {
        let text = ConstOptionSpec::new("text", FactoryMethod::Method12);
        assert_eq!(
            option_from_spec(&text, "true").unwrap(),
            OptionValue::Text("true".into())
        );
        assert_eq!(
            option_from_spec(&text, "false").unwrap(),
            OptionValue::Text("false".into())
        );
    }

    #[test]
    fn ranges_steps_and_choices_are_applied() {
        let ranged = ConstOptionSpec::new("scale", FactoryMethod::Method2)
            .with_range(0.25, 5.0)
            .with_step(0.01);
        match option_from_spec(&ranged, "9.0").unwrap() {
            OptionValue::Float(value) => assert_eq!(value, 5.0),
            other => panic!("expected float, got {other:?}"),
        }
        let choices = ConstOptionSpec::new("mode", FactoryMethod::Method9)
            .with_enum_values(&["wave", "shift"]);
        assert!(option_from_spec(&choices, "wave").is_ok());
        assert!(option_from_spec(&choices, "spin").is_err());
    }

    #[test]
    fn colour_specs_read_all_forms_and_omit_defaults() {
        let color = ConstOptionSpec::new("backgroundColor", FactoryMethod::Method8)
            .with_default("#FF112233");
        let default = option_from_spec(&color, "").unwrap();
        assert_eq!(default, OptionValue::Color(ColorValue::from_argb(0xFF11_2233)));
        assert_eq!(option_to_persisted(&color, &default).unwrap(), "");

        // Lunar's flat object, written with a signed int.
        let flat = format!(
            "{{\"value\": {}, \"chroma\": true}}",
            i32::from(0xFF11_2233u32 as i32)
        );
        let value = option_from_spec(&color, &flat).unwrap();
        match &value {
            OptionValue::Color(color) => {
                assert_eq!(color.argb, 0xFF11_2233);
                assert!(color.chroma);
            }
            other => panic!("expected colour, got {other:?}"),
        }
        assert_eq!(
            option_to_persisted(&color, &value).unwrap(),
            "{\"chroma\":true}"
        );

        let speed = option_from_spec(&color, "{\"chromaSpeed\": 60}").unwrap();
        assert_eq!(
            option_to_persisted(&color, &speed).unwrap(),
            "{\"chromaSpeed\":60}"
        );

        let legacy = option_from_spec(
            &color,
            "{\"chroma\": {\"chroma\": true, \"chromaSpeed\": 60, \"chromaType\": \"shift\"}}",
        )
        .unwrap();
        match legacy {
            OptionValue::Color(color) => {
                assert!(color.chroma);
                assert_eq!(color.chroma_speed, 60);
                assert_eq!(color.chroma_type, super::super::ChromaType::Shift);
            }
            other => panic!("expected colour, got {other:?}"),
        }

        assert!(option_from_spec(&color, "{\"value\": \"nope\"}").is_err());
    }

    #[test]
    fn keybind_specs_read_string_and_object_forms() {
        let bind = ConstOptionSpec::new("bind", FactoryMethod::Method17).with_default("KEY_NONE");
        assert!(option_from_spec(&bind, "").unwrap().as_keybind().unwrap().is_none());
        let value = option_from_spec(&bind, "KEY_Y").unwrap();
        assert_eq!(value.as_keybind().unwrap().key, "KEY_Y");
        let value = option_from_spec(&bind, "\"y\"").unwrap();
        assert_eq!(value.as_keybind().unwrap().key, "KEY_Y");
        assert!(option_from_spec(&bind, "not a key").is_err());

        let modifier = ConstOptionSpec::new("mod", FactoryMethod::Method18);
        let value = option_from_spec(&modifier, "{\"value\": \"KEY_Y\", \"shift\": true}").unwrap();
        let combo = value.as_keybind().unwrap();
        assert!(combo.modifiers.shift);
        assert_eq!(
            option_to_persisted(&modifier, &value).unwrap(),
            "{\"value\":\"KEY_Y\",\"shift\":true}"
        );
    }

    #[test]
    fn sound_and_tristate_specs() {
        let sound = ConstOptionSpec::new("sound", FactoryMethod::Method13).with_default("none");
        let value = option_from_spec(&sound, "{\"value\": \"bell\", \"volume\": 80}").unwrap();
        assert_eq!(
            value,
            OptionValue::Sound(SoundValue {
                id: "bell".into(),
                volume: 80
            })
        );
        assert_eq!(
            option_to_persisted(&sound, &value).unwrap(),
            "{\"value\":\"bell\",\"volume\":80}"
        );
        assert!(option_from_spec(&sound, "[1]").is_err());

        let tri = ConstOptionSpec::new("tri", FactoryMethod::Method11);
        assert_eq!(option_from_spec(&tri, "true").unwrap(), OptionValue::TriState(TriState::True));
        assert_eq!(option_from_spec(&tri, "default").unwrap(), OptionValue::TriState(TriState::Default));
        assert!(option_from_spec(&tri, "maybe").is_err());
    }

    #[test]
    fn collection_specs_have_no_arbitrary_cap() {
        let list = ConstOptionSpec::new("list", FactoryMethod::Method29);
        let items: Vec<String> = (0..2_000).map(|index| index.to_string()).collect();
        let text = format!("[{}]", items.join(","));
        let value = option_from_spec(&list, &text).unwrap();
        assert_eq!(value.as_array().unwrap().len(), 2_000);

        let select = ConstOptionSpec::new("select", FactoryMethod::Method27);
        let value = option_from_spec(&select, "[\"a\", \"b\"]").unwrap();
        assert_eq!(
            value.as_string_set().unwrap(),
            ["a".to_string(), "b".to_string()]
        );
        assert!(option_from_spec(&select, "[1]").is_err());
        assert!(option_from_spec(&select, "[\"a\", \"a\"]").is_err());
    }

    #[test]
    fn map_specs_keep_document_order() {
        let map = ConstOptionSpec::new("map", FactoryMethod::Method36);
        let value = option_from_spec(&map, "{\"z\": 1, \"a\": 2}").unwrap();
        let entries = value.as_map().unwrap();
        let keys: Vec<&str> = entries
            .iter()
            .map(|(key, _)| key.as_text().unwrap())
            .collect();
        assert_eq!(keys, ["z", "a"]);
        assert!(option_from_spec(&map, "[1]").is_err());
    }

    #[test]
    fn display_only_specs_are_not_persisted() {
        for factory in [FactoryMethod::Method14, FactoryMethod::Method15, FactoryMethod::Method39] {
            let spec = spec("display", factory);
            let value = option_from_spec(&spec, "").unwrap();
            assert_eq!(option_to_persisted(&spec, &value).unwrap(), "");
        }
    }

    #[test]
    fn malformed_input_fails_closed() {
        let toggle = ConstOptionSpec::new("flag", FactoryMethod::Method7);
        assert!(option_from_spec(&toggle, "maybe").is_err());
        assert!(option_from_spec(&toggle, "[1]").is_err());
        let text = ConstOptionSpec::new("text", FactoryMethod::Method12);
        assert!(option_from_spec(&text, "{\"a\": 1}").is_err());
        let number = ConstOptionSpec::new("n", FactoryMethod::Method4);
        assert!(option_from_spec(&number, "\"abc\"").is_err());
        assert!(option_from_spec(&number, "nullish").is_err());
        let enum_spec = ConstOptionSpec::new("mode", FactoryMethod::Method9)
            .with_enum_values(&["wave", "shift"]);
        assert!(option_from_spec(&enum_spec, "spin").is_err());
    }

    #[test]
    fn option_to_string_is_canonical() {
        assert_eq!(
            option_to_string(&OptionValue::Boolean(true)).unwrap(),
            "true"
        );
        assert_eq!(
            option_to_string(&OptionValue::Text("x".into())).unwrap(),
            "\"x\""
        );
        assert_eq!(
            option_to_string(&OptionValue::MultiSelect(vec!["a".into()])).unwrap(),
            "[\"a\"]"
        );
        assert_eq!(option_to_string(&OptionValue::Button).unwrap(), "null");
    }
}
