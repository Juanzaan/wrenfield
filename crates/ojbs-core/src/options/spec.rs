//! The static spec layer: one `const`-friendly row per registry option.
//!
//! [`ConstOptionSpec`] holds only borrowed/`Copy` data so it can live in a `static`
//! table: the option key, its factory method, the default as JSON text, optional
//! numeric bounds/step and optional enum choices. The owned runtime shape
//! ([`super::OptionType`], [`super::OptionValue`]) is built from it on demand.
//!
//! [`from_legacy_pairs`] adapts the existing
//! `ModuleDef.default_options: &[(&str, &str)]` rows without changing them: the
//! factory is inferred from the key and the default text, and the default text is
//! kept verbatim so the old bridge keeps working.

use super::factory::{FactoryMethod, OptionType};
use super::value::OptionValue;

/// Static description of one registry option.
///
/// All fields are `const`-constructible; use the `with_*` builders in a `static`:
///
/// ```
/// use ojbs_core::options::{ConstOptionSpec, FactoryMethod};
///
/// const BACKGROUND: ConstOptionSpec = ConstOptionSpec::new("background", FactoryMethod::Method7)
///     .with_default("true");
/// assert_eq!(BACKGROUND.key, "background");
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ConstOptionSpec {
    /// Option id, as `mods.json` keys it.
    pub key: &'static str,
    /// The `OptionFactory` entry point that built it.
    pub factory: FactoryMethod,
    /// Default value as JSON text; bare words are treated as text.
    pub default: &'static str,
    /// Inclusive numeric minimum, when the call site set one.
    pub min: Option<f64>,
    /// Inclusive numeric maximum, when the call site set one.
    pub max: Option<f64>,
    /// Numeric increment (0.01 means hundredths), when the call site set one.
    pub step: Option<f64>,
    /// Allowed enum ids; empty when the call site recorded none.
    pub enum_values: &'static [&'static str],
}

impl ConstOptionSpec {
    /// A row with an empty default and no bounds.
    pub const fn new(key: &'static str, factory: FactoryMethod) -> Self {
        ConstOptionSpec {
            key,
            factory,
            default: "",
            min: None,
            max: None,
            step: None,
            enum_values: &[],
        }
    }

    /// Sets the default text.
    pub const fn with_default(mut self, default: &'static str) -> Self {
        self.default = default;
        self
    }

    /// Sets the inclusive numeric range.
    pub const fn with_range(mut self, min: f64, max: f64) -> Self {
        self.min = Some(min);
        self.max = Some(max);
        self
    }

    /// Sets the numeric increment.
    pub const fn with_step(mut self, step: f64) -> Self {
        self.step = Some(step);
        self
    }

    /// Sets the allowed enum ids.
    pub const fn with_enum_values(mut self, values: &'static [&'static str]) -> Self {
        self.enum_values = values;
        self
    }

    /// The semantic kind, from the factory.
    pub const fn option_type(&self) -> OptionType {
        self.factory.option_type()
    }

    /// Parses the default text into a value, using this row's schema.
    pub fn default_value(&self) -> Result<OptionValue, super::value::OptionError> {
        super::registry::option_from_spec(self, "")
    }

    /// Adapts one legacy `(key, default)` pair.
    pub fn from_legacy_pair(key: &'static str, default: &'static str) -> Self {
        ConstOptionSpec::new(key, infer_factory(key, default)).with_default(default)
    }
}

/// Adapts a whole `ModuleDef.default_options` slice.
pub fn from_legacy_pairs(
    pairs: &'static [(&'static str, &'static str)],
) -> Vec<ConstOptionSpec> {
    pairs
        .iter()
        .map(|(key, default)| ConstOptionSpec::from_legacy_pair(key, default))
        .collect()
}

/// Infers the factory method a legacy `(key, default)` pair most likely came from.
///
/// The legacy row carries no type, so the default text is the signal: booleans,
/// arrays, objects, colours, keybind names, integers and decimals in that order, and
/// text for everything else.
pub fn infer_factory(key: &str, default: &str) -> FactoryMethod {
    let text = default.trim();
    if is_bool_text(text) {
        return FactoryMethod::Method7;
    }
    if text.starts_with('[') {
        return FactoryMethod::Method29;
    }
    if text.starts_with('{') {
        return FactoryMethod::Method40;
    }
    if is_color_text(text) {
        return FactoryMethod::Method8;
    }
    if looks_like_keybind(key) || text.starts_with("KEY_") || text.starts_with("MOUSE_") {
        return FactoryMethod::Method17;
    }
    if text.parse::<i64>().is_ok() {
        return FactoryMethod::Method4;
    }
    if text.parse::<f64>().is_ok() {
        return FactoryMethod::Method2;
    }
    FactoryMethod::Method12
}

fn is_bool_text(text: &str) -> bool {
    matches!(
        text.to_ascii_lowercase().as_str(),
        "true" | "false" | "yes" | "no" | "on" | "off"
    )
}

fn is_color_text(text: &str) -> bool {
    let text = text.trim();
    if text.starts_with("0x") || text.starts_with("0X") {
        return text.len() > 2 && text[2..].chars().all(|c| c.is_ascii_hexdigit());
    }
    match text.strip_prefix('#') {
        Some(rest) => matches!(rest.len(), 6 | 8) && rest.chars().all(|c| c.is_ascii_hexdigit()),
        None => false,
    }
}

fn looks_like_keybind(key: &str) -> bool {
    let key = key.to_ascii_lowercase();
    key == "key"
        || key.ends_with("-key")
        || key.contains("keybind")
        || key.contains("hotkey")
        || key.contains("binding")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::options::value::OptionValue;

    const BACKGROUND: ConstOptionSpec =
        ConstOptionSpec::new("background", FactoryMethod::Method7).with_default("true");
    const SCALE: ConstOptionSpec = ConstOptionSpec::new("scale", FactoryMethod::Method2)
        .with_default("1.0")
        .with_range(0.25, 5.0)
        .with_step(0.01);
    const MODE: ConstOptionSpec = ConstOptionSpec::new("mode", FactoryMethod::Method9)
        .with_default("wave")
        .with_enum_values(&["wave", "shift"]);

    #[test]
    fn specs_are_const_constructible() {
        // The consts above are the test: they must compile in a static context.
        assert_eq!(BACKGROUND.key, "background");
        assert_eq!(BACKGROUND.option_type(), OptionType::Toggle);
        assert_eq!(SCALE.min, Some(0.25));
        assert_eq!(SCALE.max, Some(5.0));
        assert_eq!(SCALE.step, Some(0.01));
        assert_eq!(MODE.enum_values, &["wave", "shift"]);
        assert_eq!(MODE.option_type(), OptionType::Enum);
        assert_eq!(ConstOptionSpec::new("x", FactoryMethod::Method12).default, "");
    }

    #[test]
    fn legacy_factory_inference_covers_the_shapes() {
        for (key, default, want) in [
            ("background", "true", FactoryMethod::Method7),
            ("textShadow", "false", FactoryMethod::Method7),
            ("count", "3", FactoryMethod::Method4),
            ("scale", "1.5", FactoryMethod::Method2),
            ("text", "ojbs", FactoryMethod::Method12),
            ("color", "#FF00FF00", FactoryMethod::Method8),
            ("color2", "0x7F00FF00", FactoryMethod::Method8),
            ("bind", "KEY_Y", FactoryMethod::Method17),
            ("hotkey", "F7", FactoryMethod::Method17),
            ("items", "[1,2]", FactoryMethod::Method29),
            ("payload", "{\"a\":1}", FactoryMethod::Method40),
        ] {
            assert_eq!(infer_factory(key, default), want, "{key}={default}");
        }
    }

    #[test]
    fn legacy_pairs_adapt_to_specs() {
        let pairs: &'static [(&'static str, &'static str)] =
            &[("background", "true"), ("text", "ojbs")];
        let specs = from_legacy_pairs(pairs);
        assert_eq!(specs.len(), 2);
        assert_eq!(specs[0].key, "background");
        assert_eq!(specs[0].factory, FactoryMethod::Method7);
        assert_eq!(specs[0].default, "true");
        assert_eq!(specs[1].factory, FactoryMethod::Method12);
        assert_eq!(specs[1].default, "ojbs");
        assert!(from_legacy_pairs(&[]).is_empty());
    }

    #[test]
    fn default_value_round_trips_through_the_spec() {
        assert_eq!(BACKGROUND.default_value().unwrap(), OptionValue::Boolean(true));
        assert_eq!(
            SCALE.default_value().unwrap(),
            OptionValue::Float(1.0)
        );
        assert_eq!(
            MODE.default_value().unwrap(),
            OptionValue::Enum {
                id: "wave".into(),
                values: vec!["wave".into(), "shift".into()]
            }
        );
    }
}
