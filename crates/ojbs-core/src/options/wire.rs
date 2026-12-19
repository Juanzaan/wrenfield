//! Compact, lossless wire format for pushing Lunar option specs to the Java helper.
//!
//! One option is one line, nine fields, separated by `|`:
//!
//! ```text
//! type|key|display|value|min|max|step|enumValues|flags
//! ```
//!
//! | field | contents |
//! |---|---|
//! | `type` | [`OptionType::as_str`] token (`double`, `toggle`, `color`, `triState`, ...) |
//! | `key` | option id, escaped |
//! | `display` | menu label, escaped |
//! | `value` | the value, encoded per type (see below) |
//! | `min` / `max` / `step` | decimal numbers, empty when unset |
//! | `enumValues` | comma-separated choices for `enum`, empty otherwise |
//! | `flags` | `name=value` pairs joined by `;`, empty when none |
//!
//! ## Escaping
//!
//! Fields are escaped so one option is always one line: a literal backslash
//! becomes `\\`, a literal pipe becomes `\|`, a newline becomes `\n` and a
//! carriage return `\r`. Inside `enumValues` items a comma is `\,`; inside flag
//! values a semicolon is `\;` and an equals sign `\=`.
//!
//! An unknown escape, or a trailing backslash, is an error - never a guess.
//! Splitting is done on *unescaped* separators; `String::split('|')` on the Java
//! side would split inside a value that contains `\|`.
//!
//! ## Value encoding per type
//!
//! | [`OptionType`] | `value` field |
//! |---|---|
//! | `double`, `float`, `long`, `int`, `short`, `byte` | shortest round-trip decimal; NaN and infinities rejected |
//! | `toggle` | `true` / `false` |
//! | `color` | `#AARRGGBB`; chroma children travel in flags |
//! | `enum` | the chosen id; choices in `enumValues` |
//! | `triState` | `false`, `default` or `true` |
//! | `text`, `autoTextHotkey`, `dynamicDropdown` | escaped text |
//! | `sound` | the sound id; volume in the `volume` flag |
//! | `keybind`, `modifierKeybind` | the key name; modifiers in the `mods` flag |
//! | `button`, `label`, `unit` | empty |
//! | `multiNumber`, `list`, `set`, `map`, `multiSelect`, `itemSelect`, `dropdown`, `namedDropdown` | tagged JSON payload (below) |
//! | `simple` | the JSON text of the wrapped value |
//!
//! Numeric width is carried by the type token, so `short` stays a `short` and
//! `float` stays an `f32` - `float` is written from `f32`'s shortest text so it
//! reads back to the same bits, never to the `f64` expansion.
//!
//! ### Flags
//!
//! `name=value` pairs, `;`-separated, order preserved. Reserved names, owned by
//! the value for their type:
//!
//! | flag | type | meaning |
//! |---|---|---|
//! | `chroma` | colour | `1` / `0` |
//! | `chromaSpeed` | colour | `0..=255` |
//! | `chromaType` | colour | `wave` / `shift` |
//! | `mods` | keybind | `+`-joined subset of `shift`, `control`, `alt`; empty for none |
//! | `volume` | sound | `0..=100` |
//!
//! Any other name is preserved verbatim and ignored by consumers that do not
//! know it. A consumer must not reject a line for an unknown flag.
//!
//! ### Tagged JSON payloads
//!
//! Collection and wrapper values use a JSON payload where every nested
//! [`OptionValue`] keeps its variant:
//!
//! | variant | JSON |
//! |---|---|
//! | `Null` | `null` |
//! | `Boolean` | `true` / `false` |
//! | `Byte` | `{"b":5}` |
//! | `Short` | `{"h":-3}` |
//! | `Integer` | `7` |
//! | `Long` | `{"l":9000000000}` |
//! | `Float` | `{"f":"0.1"}` (the string keeps the exact `f32`) |
//! | `Double` | `{"d":"1.25"}` (the string keeps the exact `f64`) |
//! | `Text` | `"text"` |
//! | `Color` | `{"c":[signedArgb, chroma, speed, "wave"]}` |
//! | `Enum` | `{"e":["id", ["choices"]]}` |
//! | `Keybind` | `{"k":["KEY_Y", "shift+control"]}` |
//! | `ModifierKeybind` | `{"mk":["KEY_Y", "shift"]}` |
//! | `Sound` | `{"snd":["bell", 80]}` |
//! | `Button` / `Label` | `{"btn":1}` / `{"lbl":1}` |
//! | `Dropdown` / `NamedDropdown` | `{"dd":<inner>}` / `{"nd":<inner>}` |
//! | `MultiSelect` / `ItemSelect` | `{"ms":[...]}` / `{"is":[...]}` |
//! | `List` | `[...]` |
//! | `Set` / `MultiNumber` | `{"set":[...]}` / `{"mn":[...]}` |
//! | `Map` | `{"map":[[key, value], ...]}` (document order) |
//! | `DynamicDropdown` / `AutoTextHotkey` | `{"ddl":"..."}` / `{"ath":"..."}` |
//! | `TriState` | `{"tri":"default"}` |
//! | `Simple` | `{"simple":<json>}` |
//!
//! ## Batch document
//!
//! ```text
//! #ojbs-wire 1
//! 2
//! toggle|background|Background|true|||||
//! color|backgroundColor|Background|#FF112233|||||chroma=0;chromaSpeed=40;chromaType=wave
//! ```
//!
//! Line 1 is the header with the format version, line 2 is the count, then
//! exactly that many option lines. `\r\n` is accepted. The document is bounded:
//! [`MAX_LINE_BYTES`] per line, [`MAX_DOC_BYTES`] total, [`MAX_OPTIONS`] rows.
//! A bad header, count or size fails the whole document. A bad line is skipped
//! and reported in [`WireBatch::errors`] with its 1-based document line number;
//! parsing never panics, whatever the bytes are.
//!
//! ## Legacy rows
//!
//! The bridge's existing form is still read: exactly seven fields,
//! `key|type|value|default|min|max|label`, no escaping. Type aliases follow the
//! Java sanitiser (`boolean`, `int`, `long`, `short`, `byte`, `float`, `double`,
//! `number`, `enum`, `color`, `keybind`, `text`, ...). For `enum` the default
//! column is the comma-separated choice list. An unknown legacy type becomes a
//! toggle and the original token is kept in a `legacyType` flag. A legacy
//! `boolean` row whose value is not boolean recovers `keybind` for
//! `KEY_`/`MOUSE_` names and `text` otherwise, mirroring the Java sanitiser.
//! Encoding always produces the nine-field form, so legacy rows are upgraded on
//! the first round trip.
//!
//! ## Consuming this from Java (`OjbsHelper.sanitizeOptionSpec`)
//!
//! 1. Keep the existing seven-field branch untouched - old bridge rows still
//!    use it.
//! 2. For a nine-field row, split on *unescaped* `|` with a small scanner, not
//!    `String.split("\\|")`.
//! 3. Map field 0 through the type tokens above; an unknown token drops the row
//!    (there is no boolean fallback for the versioned form).
//! 4. Unescape each field (`\\`, `\|`, `\n`, `\r`, `\,`, `\;`, `\=`); reject an
//!    unknown escape.
//! 5. Numeric fields: `Double.parseDouble`, then reject `NaN` / `Infinite`.
//! 6. Split flags on unescaped `;` and the first unescaped `=`; read the
//!    reserved names, ignore the rest.
//! 7. `#AARRGGBB` is `Long.parseLong(hex, 16)` as an `int`; `enumValues` is the
//!    choice list behind the enum widget.
//! 8. Drop a line that fails any check and log its line number from the batch
//!    document - never substitute a default silently.

use std::fmt;
use std::str::FromStr;

use serde_json::Value;

use super::color::{ChromaType, ColorValue};
use super::factory::OptionType;
use super::keybind::{KeyCombo, KeyModifiers};
use super::spec::ConstOptionSpec;
use super::value::{OptionValue, SoundValue, TriState, DEFAULT_SOUND_VOLUME};

/// Header token of a batch document.
pub const HEADER: &str = "#ojbs-wire";
/// Wire format version written in the header.
pub const WIRE_VERSION: u32 = 1;
/// Fields in one versioned option line.
pub const FIELD_COUNT: usize = 9;
/// Fields in one legacy option row.
pub const LEGACY_FIELD_COUNT: usize = 7;
/// Longest single line accepted, in bytes.
pub const MAX_LINE_BYTES: usize = 64 * 1024;
/// Longest batch document accepted, in bytes.
pub const MAX_DOC_BYTES: usize = 1024 * 1024;
/// Most options accepted in one batch.
pub const MAX_OPTIONS: usize = 4096;

/// What went wrong reading or writing the wire format.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WireError {
    /// An escape sequence other than `\\`, `\|`, `\n`, `\r`, `\,`, `\;`, `\=`.
    BadEscape(String),
    /// The line is longer than [`MAX_LINE_BYTES`].
    LineTooLong { limit: usize, got: usize },
    /// The document is longer than [`MAX_DOC_BYTES`].
    DocumentTooLong { limit: usize, got: usize },
    /// A row did not have 9 (versioned) or 7 (legacy) fields.
    WrongFieldCount { got: usize },
    /// The versioned type token is not one of the 28 kinds.
    UnknownType(String),
    /// A value did not fit the type named in field 0.
    BadValue { field: &'static str, message: String },
    /// A number was NaN or infinite.
    NonFinite { field: &'static str, value: String },
    /// A `name=value` flag was empty, malformed or duplicated.
    BadFlag(String),
    /// The batch header is not `#ojbs-wire <version>`.
    BadHeader(String),
    /// The header names a version this build does not read.
    UnsupportedVersion { got: u32, supported: u32 },
    /// The count line is not a number.
    BadCount(String),
    /// The count line and the number of body lines disagree.
    CountMismatch { declared: usize, actual: usize },
    /// More rows than [`MAX_OPTIONS`].
    TooManyOptions { limit: usize, got: usize },
}

impl fmt::Display for WireError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            WireError::BadEscape(text) => write!(f, "bad escape {text:?}"),
            WireError::LineTooLong { limit, got } => {
                write!(f, "line is {got} bytes, limit is {limit}")
            }
            WireError::DocumentTooLong { limit, got } => {
                write!(f, "document is {got} bytes, limit is {limit}")
            }
            WireError::WrongFieldCount { got } => {
                write!(f, "expected 9 (wire) or 7 (legacy) fields, got {got}")
            }
            WireError::UnknownType(token) => write!(f, "unknown option type {token:?}"),
            WireError::BadValue { field, message } => write!(f, "bad {field}: {message}"),
            WireError::NonFinite { field, value } => {
                write!(f, "non-finite {field}: {value}")
            }
            WireError::BadFlag(message) => write!(f, "bad flag: {message}"),
            WireError::BadHeader(line) => write!(f, "bad batch header {line:?}"),
            WireError::UnsupportedVersion { got, supported } => {
                write!(f, "wire version {got}, this build reads {supported}")
            }
            WireError::BadCount(text) => write!(f, "bad count line {text:?}"),
            WireError::CountMismatch { declared, actual } => {
                write!(f, "count says {declared}, document has {actual} lines")
            }
            WireError::TooManyOptions { limit, got } => {
                write!(f, "{got} options, limit is {limit}")
            }
        }
    }
}

impl std::error::Error for WireError {}

/// One option on the wire: the nine fields, decoded.
///
/// `flags` holds only names that are *not* owned by the value for this type -
/// reserved flags (`chroma*`, `mods`, `volume`) are regenerated from `value`
/// when encoding. `enum_values` is authoritative for [`OptionType::Enum`].
#[derive(Debug, Clone, PartialEq)]
pub struct WireOption {
    pub option_type: OptionType,
    pub key: String,
    pub display: String,
    pub value: OptionValue,
    pub min: Option<f64>,
    pub max: Option<f64>,
    pub step: Option<f64>,
    pub enum_values: Vec<String>,
    pub flags: Vec<(String, String)>,
}

/// One batch document, decoded.
///
/// `options` are the lines that parsed, in document order; `errors` are the
/// lines that did not, with their 1-based document line numbers.
#[derive(Debug, Clone, PartialEq)]
pub struct WireBatch {
    pub version: u32,
    pub options: Vec<WireOption>,
    pub errors: Vec<LineError>,
}

/// One skipped line of a batch document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LineError {
    /// 1-based line number in the document (the header is line 1).
    pub line: usize,
    /// The [`WireError`] rendered as text.
    pub message: String,
}

impl fmt::Display for LineError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "line {}: {}", self.line, self.message)
    }
}

impl WireOption {
    /// Builds a row from a typed value, seeding `enumValues` from an enum value.
    ///
    /// Fails when the value does not fit the type - a `text` row carrying a
    /// number is refused here, not written and rejected later.
    pub fn from_value(
        option_type: OptionType,
        key: impl Into<String>,
        display: impl Into<String>,
        value: OptionValue,
    ) -> Result<Self, WireError> {
        let enum_values = match &value {
            OptionValue::Enum { values, .. } => values.clone(),
            _ => Vec::new(),
        };
        let option = WireOption {
            option_type,
            key: key.into(),
            display: display.into(),
            value,
            min: None,
            max: None,
            step: None,
            enum_values,
            flags: Vec::new(),
        };
        option.value_field()?;
        Ok(option)
    }

    /// Builds a row from a registry spec, using `value` or the spec's default.
    pub fn from_spec(
        spec: &ConstOptionSpec,
        value: Option<OptionValue>,
    ) -> Result<Self, WireError> {
        let value = match value {
            Some(value) => value,
            None => spec.default_value().map_err(|err| WireError::BadValue {
                field: "default",
                message: err.to_string(),
            })?,
        };
        let mut option = WireOption::from_value(spec.option_type(), spec.key, spec.key, value)?;
        option.min = spec.min;
        option.max = spec.max;
        option.step = spec.step;
        if !spec.enum_values.is_empty() {
            option.enum_values = spec.enum_values.iter().map(|item| (*item).to_owned()).collect();
        }
        Ok(option)
    }

    /// Sets the inclusive numeric range.
    pub fn with_range(mut self, min: f64, max: f64) -> Self {
        self.min = Some(min);
        self.max = Some(max);
        self
    }

    /// Sets the numeric increment.
    pub fn with_step(mut self, step: f64) -> Self {
        self.step = Some(step);
        self
    }

    /// Replaces the enum choices.
    pub fn with_enum_values(mut self, values: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.enum_values = values.into_iter().map(Into::into).collect();
        self
    }

    /// Adds a consumer flag. Reserved names for this type are ignored when
    /// encoding, because they are derived from the value.
    pub fn with_flag(mut self, name: impl Into<String>, value: impl Into<String>) -> Self {
        self.flags.push((name.into(), value.into()));
        self
    }

    /// The first flag with this name.
    pub fn flag(&self, name: &str) -> Option<&str> {
        self.flags
            .iter()
            .find(|(candidate, _)| candidate == name)
            .map(|(_, value)| value.as_str())
    }

    /// Checks the value against the type without producing text.
    pub fn validate(&self) -> Result<(), WireError> {
        self.value_field().map(|_| ())
    }

    /// Encodes one line (no line terminator).
    pub fn encode(&self) -> Result<String, WireError> {
        let value = self.value_field()?;
        let flags = self.generated_flags()?;
        let mut flags_text = String::new();
        for (index, (name, flag)) in flags.iter().enumerate() {
            if index > 0 {
                flags_text.push(';');
            }
            flags_text.push_str(name);
            flags_text.push('=');
            flags_text.push_str(&escape_with(flag, &[';', '=']));
        }
        let mut enum_text = String::new();
        for (index, item) in self.enum_values.iter().enumerate() {
            if index > 0 {
                enum_text.push(',');
            }
            enum_text.push_str(&escape_with(item, &[',']));
        }
        let line = format!(
            "{}|{}|{}|{}|{}|{}|{}|{}|{}",
            self.option_type.as_str(),
            escape(&self.key),
            escape(&self.display),
            escape(&value),
            number_field("min", self.min)?,
            number_field("max", self.max)?,
            number_field("step", self.step)?,
            enum_text,
            flags_text,
        );
        if line.len() > MAX_LINE_BYTES {
            return Err(WireError::LineTooLong {
                limit: MAX_LINE_BYTES,
                got: line.len(),
            });
        }
        Ok(line)
    }

    /// Decodes one line: nine versioned fields, or seven legacy fields.
    pub fn parse(line: &str) -> Result<Self, WireError> {
        if line.len() > MAX_LINE_BYTES {
            return Err(WireError::LineTooLong {
                limit: MAX_LINE_BYTES,
                got: line.len(),
            });
        }
        if line.contains(['\n', '\r']) {
            return Err(WireError::BadValue {
                field: "line",
                message: "raw newline in a line".to_owned(),
            });
        }
        let fields = split_raw(line, '|')?;
        match fields.len() {
            FIELD_COUNT => Self::parse_wire(&fields),
            LEGACY_FIELD_COUNT => Self::parse_legacy(&fields),
            got => Err(WireError::WrongFieldCount { got }),
        }
    }

    /// The value as its field text, validating it against the type.
    fn value_field(&self) -> Result<String, WireError> {
        match self.option_type {
            OptionType::Double => finite_f64(&self.value).map(|value| value.to_string()),
            OptionType::Float => finite_f32(&self.value).map(|value| value.to_string()),
            OptionType::Long => integer(&self.value).map(|value| value.to_string()),
            OptionType::Int => integer(&self.value).map(|value| value.to_string()),
            OptionType::Short => integer(&self.value).and_then(|value| {
                i16::try_from(value)
                    .map(|value| value.to_string())
                    .map_err(|_| WireError::BadValue {
                        field: "value",
                        message: format!("{value} does not fit a short"),
                    })
            }),
            OptionType::Byte => integer(&self.value).and_then(|value| {
                i8::try_from(value)
                    .map(|value| value.to_string())
                    .map_err(|_| WireError::BadValue {
                        field: "value",
                        message: format!("{value} does not fit a byte"),
                    })
            }),
            OptionType::Toggle => match &self.value {
                OptionValue::Boolean(flag) => Ok(flag.to_string()),
                other => Err(mismatch("boolean", other)),
            },
            OptionType::Color => match &self.value {
                OptionValue::Color(color) => Ok(format!("#{:08X}", color.argb)),
                other => Err(mismatch("colour", other)),
            },
            OptionType::Enum => match &self.value {
                OptionValue::Enum { id, .. } => Ok(id.clone()),
                other => Err(mismatch("enum", other)),
            },
            OptionType::TriState => match &self.value {
                OptionValue::TriState(state) => Ok(state.as_str().to_owned()),
                other => Err(mismatch("tri-state", other)),
            },
            OptionType::Text => match &self.value {
                OptionValue::Text(text) => Ok(text.clone()),
                other => Err(mismatch("text", other)),
            },
            OptionType::Sound => match &self.value {
                OptionValue::Sound(sound) => Ok(sound.id.clone()),
                other => Err(mismatch("sound", other)),
            },
            OptionType::Button => unit(&self.value, &OptionValue::Button, "button"),
            OptionType::Label => unit(&self.value, &OptionValue::Label, "label"),
            OptionType::Unit => unit(&self.value, &OptionValue::Null, "unit"),
            OptionType::Keybind => match &self.value {
                OptionValue::Keybind(combo) => Ok(combo.key.clone()),
                other => Err(mismatch("keybind", other)),
            },
            OptionType::ModifierKeybind => match &self.value {
                OptionValue::ModifierKeybind(combo) => Ok(combo.key.clone()),
                other => Err(mismatch("modifier keybind", other)),
            },
            OptionType::DynamicDropdown => match &self.value {
                OptionValue::DynamicDropdown(text) => Ok(text.clone()),
                other => Err(mismatch("dynamic dropdown", other)),
            },
            OptionType::AutoTextHotkey => match &self.value {
                OptionValue::AutoTextHotkey(text) => Ok(text.clone()),
                other => Err(mismatch("auto text hotkey", other)),
            },
            OptionType::Simple => match &self.value {
                OptionValue::Simple(value) => {
                    serde_json::to_string(value).map_err(|err| WireError::BadValue {
                        field: "value",
                        message: err.to_string(),
                    })
                }
                other => Err(mismatch("simple", other)),
            },
            OptionType::MultiNumber => family(&self.value, "multi-number", |value| {
                matches!(value, OptionValue::MultiNumber(_))
            }),
            OptionType::List => family(&self.value, "list", |value| {
                matches!(value, OptionValue::List(_))
            }),
            OptionType::Set => family(&self.value, "set", |value| {
                matches!(value, OptionValue::Set(_))
            }),
            OptionType::Map => family(&self.value, "map", |value| {
                matches!(value, OptionValue::Map(_))
            }),
            OptionType::MultiSelect => family(&self.value, "multi-select", |value| {
                matches!(value, OptionValue::MultiSelect(_))
            }),
            OptionType::ItemSelect => family(&self.value, "item-select", |value| {
                matches!(value, OptionValue::ItemSelect(_))
            }),
            OptionType::Dropdown => tagged_payload(&self.value),
            OptionType::NamedDropdown => tagged_payload(&self.value),
        }
    }

    /// Flags derived from the value, then caller flags that do not collide.
    fn generated_flags(&self) -> Result<Vec<(String, String)>, WireError> {
        let mut flags: Vec<(String, String)> = Vec::new();
        match (&self.option_type, &self.value) {
            (OptionType::Color, OptionValue::Color(color)) => {
                flags.push((
                    "chroma".to_owned(),
                    if color.chroma { "1" } else { "0" }.to_owned(),
                ));
                flags.push(("chromaSpeed".to_owned(), color.chroma_speed.to_string()));
                flags.push((
                    "chromaType".to_owned(),
                    color.chroma_type.as_str().to_owned(),
                ));
            }
            (OptionType::Keybind, OptionValue::Keybind(combo))
            | (OptionType::ModifierKeybind, OptionValue::ModifierKeybind(combo)) => {
                flags.push(("mods".to_owned(), modifier_text(combo.modifiers)));
            }
            (OptionType::Sound, OptionValue::Sound(sound)) => {
                flags.push(("volume".to_owned(), sound.volume.to_string()));
            }
            _ => {}
        }
        for (name, value) in &self.flags {
            if flags.iter().any(|(existing, _)| existing == name) {
                continue;
            }
            flags.push((name.clone(), value.clone()));
        }
        Ok(flags)
    }

    fn parse_wire(fields: &[&str]) -> Result<Self, WireError> {
        let option_type = type_from_token(fields[0])
            .ok_or_else(|| WireError::UnknownType(fields[0].to_owned()))?;
        let key = unescape(fields[1])?;
        let display = unescape(fields[2])?;
        let value_text = unescape(fields[3])?;
        let min = parse_number_field(fields[4], "min")?;
        let max = parse_number_field(fields[5], "max")?;
        let step = parse_number_field(fields[6], "step")?;
        let enum_values = if fields[7].is_empty() {
            Vec::new()
        } else {
            split_raw(fields[7], ',')?
                .into_iter()
                .map(unescape)
                .collect::<Result<Vec<_>, _>>()?
        };
        let flags = parse_flags(fields[8])?;
        let value = parse_value_field(option_type, &value_text, &enum_values, &flags)?;
        let reserved = reserved_flags(option_type);
        let flags = flags
            .into_iter()
            .filter(|(name, _)| !reserved.contains(&name.as_str()))
            .collect();
        Ok(WireOption {
            option_type,
            key,
            display,
            value,
            min,
            max,
            step,
            enum_values,
            flags,
        })
    }

    fn parse_legacy(fields: &[&str]) -> Result<Self, WireError> {
        let key = fields[0].to_owned();
        let raw_type = fields[1].trim();
        let mut flags: Vec<(String, String)> = Vec::new();
        let mut option_type = match legacy_type(raw_type) {
            Some(option_type) => option_type,
            None => {
                flags.push(("legacyType".to_owned(), raw_type.to_owned()));
                OptionType::Toggle
            }
        };
        let raw_value = fields[2];
        if option_type == OptionType::Toggle
            && !raw_value.is_empty()
            && !is_bool_text(raw_value)
        {
            // The old bridge coerced text and keybinds to "boolean"; recover the
            // widget from the value's shape the way the Java sanitiser does.
            option_type = if raw_value.starts_with("KEY_") || raw_value.starts_with("MOUSE_") {
                OptionType::Keybind
            } else {
                OptionType::Text
            };
        }
        let enum_values: Vec<String> = if option_type == OptionType::Enum {
            fields[3]
                .split(',')
                .map(str::trim)
                .filter(|item| !item.is_empty())
                .map(str::to_owned)
                .collect()
        } else {
            Vec::new()
        };
        let display = if fields[6].is_empty() {
            key.clone()
        } else {
            fields[6].to_owned()
        };
        let value = legacy_value(option_type, raw_value, &enum_values);
        let option = WireOption {
            option_type,
            key,
            display,
            value,
            min: legacy_number(fields[4]),
            max: legacy_number(fields[5]),
            step: None,
            enum_values,
            flags,
        };
        option.value_field()?;
        Ok(option)
    }
}

impl FromStr for WireOption {
    type Err = WireError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        WireOption::parse(text)
    }
}

impl fmt::Display for WireOption {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.encode() {
            Ok(line) => f.write_str(&line),
            Err(err) => write!(f, "<invalid option: {err}>"),
        }
    }
}

/// Encodes a batch document.
pub fn encode_batch(options: &[WireOption]) -> Result<String, WireError> {
    if options.len() > MAX_OPTIONS {
        return Err(WireError::TooManyOptions {
            limit: MAX_OPTIONS,
            got: options.len(),
        });
    }
    let mut document = String::new();
    document.push_str(HEADER);
    document.push(' ');
    document.push_str(&WIRE_VERSION.to_string());
    document.push('\n');
    document.push_str(&options.len().to_string());
    document.push('\n');
    for option in options {
        document.push_str(&option.encode()?);
        document.push('\n');
    }
    if document.len() > MAX_DOC_BYTES {
        return Err(WireError::DocumentTooLong {
            limit: MAX_DOC_BYTES,
            got: document.len(),
        });
    }
    Ok(document)
}

/// Decodes a batch document.
///
/// The header, count and size are all-or-nothing; individual lines are
/// collected into [`WireBatch::errors`] instead of failing the document.
pub fn decode_batch(document: &str) -> Result<WireBatch, WireError> {
    if document.len() > MAX_DOC_BYTES {
        return Err(WireError::DocumentTooLong {
            limit: MAX_DOC_BYTES,
            got: document.len(),
        });
    }
    let mut lines: Vec<&str> = document.split('\n').collect();
    if lines.last() == Some(&"") {
        lines.pop();
    }
    let lines: Vec<&str> = lines
        .into_iter()
        .map(|line| line.strip_suffix('\r').unwrap_or(line))
        .collect();
    if lines.len() < 2 {
        return Err(WireError::BadHeader(
            lines.first().copied().unwrap_or("").to_owned(),
        ));
    }
    let version = parse_header(lines[0])?;
    for line in lines.iter().take(2) {
        if line.len() > MAX_LINE_BYTES {
            return Err(WireError::LineTooLong {
                limit: MAX_LINE_BYTES,
                got: line.len(),
            });
        }
    }
    let count = lines[1]
        .trim()
        .parse::<usize>()
        .map_err(|_| WireError::BadCount(lines[1].to_owned()))?;
    if count > MAX_OPTIONS {
        return Err(WireError::TooManyOptions {
            limit: MAX_OPTIONS,
            got: count,
        });
    }
    let body = &lines[2..];
    if body.len() != count {
        return Err(WireError::CountMismatch {
            declared: count,
            actual: body.len(),
        });
    }
    let mut options = Vec::with_capacity(count);
    let mut errors = Vec::new();
    for (index, line) in body.iter().enumerate() {
        match WireOption::parse(line) {
            Ok(option) => options.push(option),
            Err(err) => errors.push(LineError {
                line: index + 3,
                message: err.to_string(),
            }),
        }
    }
    Ok(WireBatch {
        version,
        options,
        errors,
    })
}

fn parse_header(line: &str) -> Result<u32, WireError> {
    let rest = line
        .strip_prefix(HEADER)
        .ok_or_else(|| WireError::BadHeader(line.chars().take(64).collect()))?;
    let version = rest
        .trim()
        .parse::<u32>()
        .map_err(|_| WireError::BadHeader(line.chars().take(64).collect()))?;
    if version != WIRE_VERSION {
        return Err(WireError::UnsupportedVersion {
            got: version,
            supported: WIRE_VERSION,
        });
    }
    Ok(version)
}

// ---------------------------------------------------------------------------
// Escaping
// ---------------------------------------------------------------------------

fn escape(text: &str) -> String {
    escape_with(text, &[])
}

fn escape_with(text: &str, extra: &[char]) -> String {
    let mut out = String::with_capacity(text.len() + 8);
    for ch in text.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '|' => out.push_str("\\|"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            other if extra.contains(&other) => {
                out.push('\\');
                out.push(other);
            }
            other => out.push(other),
        }
    }
    out
}

fn unescape(text: &str) -> Result<String, WireError> {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars();
    while let Some(ch) = chars.next() {
        if ch != '\\' {
            out.push(ch);
            continue;
        }
        match chars.next() {
            Some('\\') => out.push('\\'),
            Some('|') => out.push('|'),
            Some('n') => out.push('\n'),
            Some('r') => out.push('\r'),
            Some(',') => out.push(','),
            Some(';') => out.push(';'),
            Some('=') => out.push('='),
            Some(other) => return Err(WireError::BadEscape(format!("\\{other}"))),
            None => return Err(WireError::BadEscape("trailing backslash".to_owned())),
        }
    }
    Ok(out)
}

/// Splits on unescaped `separator`, returning the still-escaped segments.
fn split_raw(text: &str, separator: char) -> Result<Vec<&str>, WireError> {
    let mut parts = Vec::new();
    let mut start = 0usize;
    let mut chars = text.char_indices();
    while let Some((index, ch)) = chars.next() {
        if ch == '\\' {
            if chars.next().is_none() {
                return Err(WireError::BadEscape("trailing backslash".to_owned()));
            }
        } else if ch == separator {
            parts.push(&text[start..index]);
            start = index + ch.len_utf8();
        }
    }
    parts.push(&text[start..]);
    Ok(parts)
}

// ---------------------------------------------------------------------------
// Field helpers
// ---------------------------------------------------------------------------

fn type_from_token(token: &str) -> Option<OptionType> {
    OptionType::ALL
        .iter()
        .copied()
        .find(|option_type| option_type.as_str() == token)
}

fn legacy_type(token: &str) -> Option<OptionType> {
    let token = token.trim().to_ascii_lowercase();
    Some(match token.as_str() {
        "" | "boolean" | "bool" | "toggle" => OptionType::Toggle,
        "int" | "integer" => OptionType::Int,
        "long" => OptionType::Long,
        "short" => OptionType::Short,
        "byte" => OptionType::Byte,
        "float" | "number" => OptionType::Float,
        "double" => OptionType::Double,
        "enum" | "choice" | "select" => OptionType::Enum,
        "color" | "colour" => OptionType::Color,
        "text" | "string" => OptionType::Text,
        "keybind" | "key" => OptionType::Keybind,
        "modifierkeybind" | "modifierkey" | "modifier" => OptionType::ModifierKeybind,
        "tristate" | "tri" => OptionType::TriState,
        "sound" => OptionType::Sound,
        "button" => OptionType::Button,
        "label" => OptionType::Label,
        "unit" => OptionType::Unit,
        "dynamicdropdown" | "dynamic" => OptionType::DynamicDropdown,
        "autotexthotkey" => OptionType::AutoTextHotkey,
        "multinumber" => OptionType::MultiNumber,
        "dropdown" => OptionType::Dropdown,
        "nameddropdown" => OptionType::NamedDropdown,
        "multiselect" => OptionType::MultiSelect,
        "itemselect" => OptionType::ItemSelect,
        "list" => OptionType::List,
        "set" => OptionType::Set,
        "map" => OptionType::Map,
        "simple" => OptionType::Simple,
        _ => return None,
    })
}

fn reserved_flags(option_type: OptionType) -> &'static [&'static str] {
    match option_type {
        OptionType::Color => &["chroma", "chromaSpeed", "chromaType"],
        OptionType::Keybind | OptionType::ModifierKeybind => &["mods"],
        OptionType::Sound => &["volume"],
        _ => &[],
    }
}

fn parse_flags(raw: &str) -> Result<Vec<(String, String)>, WireError> {
    if raw.is_empty() {
        return Ok(Vec::new());
    }
    let mut flags: Vec<(String, String)> = Vec::new();
    for part in split_raw(raw, ';')? {
        if part.is_empty() {
            return Err(WireError::BadFlag("empty flag".to_owned()));
        }
        let pair = split_raw(part, '=')?;
        if pair.len() != 2 {
            return Err(WireError::BadFlag(format!(
                "expected name=value, got {:?}",
                unescape(part)?
            )));
        }
        let name = pair[0];
        let valid_name = name
            .chars()
            .next()
            .is_some_and(|first| first.is_ascii_alphabetic())
            && name
                .chars()
                .all(|ch| ch.is_ascii_alphanumeric() || ch == '_');
        if !valid_name {
            return Err(WireError::BadFlag(format!("bad flag name {name:?}")));
        }
        if flags.iter().any(|(existing, _)| existing == name) {
            return Err(WireError::BadFlag(format!("duplicate flag {name:?}")));
        }
        flags.push((name.to_owned(), unescape(pair[1])?));
    }
    Ok(flags)
}

fn flag<'a>(flags: &'a [(String, String)], name: &str) -> Option<&'a str> {
    flags
        .iter()
        .find(|(candidate, _)| candidate == name)
        .map(|(_, value)| value.as_str())
}

fn flag_bool(flags: &[(String, String)], name: &str, default: bool) -> Result<bool, WireError> {
    match flag(flags, name) {
        None => Ok(default),
        Some(text) => match text.trim().to_ascii_lowercase().as_str() {
            "1" | "true" | "yes" | "on" => Ok(true),
            "0" | "false" | "no" | "off" => Ok(false),
            other => Err(WireError::BadFlag(format!(
                "{name} is not a boolean: {other:?}"
            ))),
        },
    }
}

fn flag_u8(flags: &[(String, String)], name: &str, default: u8) -> Result<u8, WireError> {
    match flag(flags, name) {
        None => Ok(default),
        Some(text) => text
            .trim()
            .parse::<u8>()
            .map_err(|_| WireError::BadFlag(format!("{name} is not a byte: {text:?}"))),
    }
}

fn modifier_text(modifiers: KeyModifiers) -> String {
    let mut parts = Vec::new();
    if modifiers.shift {
        parts.push("shift");
    }
    if modifiers.control {
        parts.push("control");
    }
    if modifiers.alt {
        parts.push("alt");
    }
    parts.join("+")
}

fn parse_modifiers(text: &str) -> Result<KeyModifiers, WireError> {
    let mut modifiers = KeyModifiers::NONE;
    for token in text.split('+') {
        let token = token.trim();
        if token.is_empty() {
            continue;
        }
        match token.to_ascii_lowercase().as_str() {
            "shift" => modifiers.shift = true,
            "ctrl" | "control" => modifiers.control = true,
            "alt" | "option" => modifiers.alt = true,
            other => {
                return Err(WireError::BadFlag(format!(
                    "unknown modifier {other:?} in mods"
                )))
            }
        }
    }
    Ok(modifiers)
}

fn number_field(name: &'static str, value: Option<f64>) -> Result<String, WireError> {
    match value {
        None => Ok(String::new()),
        Some(value) if value.is_finite() => Ok(value.to_string()),
        Some(value) => Err(WireError::NonFinite {
            field: name,
            value: value.to_string(),
        }),
    }
}

fn parse_number_field(text: &str, name: &'static str) -> Result<Option<f64>, WireError> {
    if text.is_empty() {
        return Ok(None);
    }
    let value = text.parse::<f64>().map_err(|_| WireError::BadValue {
        field: name,
        message: format!("not a number: {text:?}"),
    })?;
    if !value.is_finite() {
        return Err(WireError::NonFinite {
            field: name,
            value: text.to_owned(),
        });
    }
    Ok(Some(value))
}

// ---------------------------------------------------------------------------
// Type / value agreement
// ---------------------------------------------------------------------------

fn mismatch(expected: &str, got: &OptionValue) -> WireError {
    WireError::BadValue {
        field: "value",
        message: format!("expected {expected}, got {got:?}"),
    }
}

fn numeric_f64(value: &OptionValue) -> Option<f64> {
    match value {
        OptionValue::Byte(value) => Some(f64::from(*value)),
        OptionValue::Short(value) => Some(f64::from(*value)),
        OptionValue::Integer(value) | OptionValue::Long(value) => Some(*value as f64),
        OptionValue::Float(value) => Some(f64::from(*value)),
        OptionValue::Double(value) => Some(*value),
        _ => None,
    }
}

fn numeric_i64(value: &OptionValue) -> Option<i64> {
    match value {
        OptionValue::Byte(value) => Some(i64::from(*value)),
        OptionValue::Short(value) => Some(i64::from(*value)),
        OptionValue::Integer(value) | OptionValue::Long(value) => Some(*value),
        OptionValue::Float(value) => {
            let value = f64::from(*value);
            integral_i64(value)
        }
        OptionValue::Double(value) => integral_i64(*value),
        _ => None,
    }
}

fn integral_i64(value: f64) -> Option<i64> {
    if value.is_finite() && value.fract() == 0.0 && value >= i64::MIN as f64 && value <= i64::MAX as f64
    {
        Some(value as i64)
    } else {
        None
    }
}

fn finite_f64(value: &OptionValue) -> Result<f64, WireError> {
    match numeric_f64(value).filter(|value| value.is_finite()) {
        Some(value) => Ok(value),
        None => Err(mismatch("finite number", value)),
    }
}

fn finite_f32(original: &OptionValue) -> Result<f32, WireError> {
    let converted = match original {
        OptionValue::Float(value) => Some(*value),
        other => numeric_f64(other).map(|value| value as f32),
    };
    match converted.filter(|value| value.is_finite()) {
        Some(value) => Ok(value),
        None => Err(mismatch("finite float", original)),
    }
}

fn integer(value: &OptionValue) -> Result<i64, WireError> {
    numeric_i64(value).ok_or_else(|| mismatch("integer", value))
}

fn unit(value: &OptionValue, expected: &OptionValue, name: &str) -> Result<String, WireError> {
    if value == expected {
        Ok(String::new())
    } else {
        Err(mismatch(name, value))
    }
}

fn family(
    value: &OptionValue,
    name: &str,
    check: impl Fn(&OptionValue) -> bool,
) -> Result<String, WireError> {
    if !check(value) {
        return Err(mismatch(name, value));
    }
    tagged_payload(value)
}

fn tagged_payload(value: &OptionValue) -> Result<String, WireError> {
    let json = value_to_json(value)?;
    serde_json::to_string(&json).map_err(|err| WireError::BadValue {
        field: "value",
        message: err.to_string(),
    })
}

// ---------------------------------------------------------------------------
// Value text -> OptionValue
// ---------------------------------------------------------------------------

fn parse_value_field(
    option_type: OptionType,
    text: &str,
    enum_values: &[String],
    flags: &[(String, String)],
) -> Result<OptionValue, WireError> {
    match option_type {
        OptionType::Double => parse_finite_f64(text).map(OptionValue::Double),
        OptionType::Float => parse_finite_f32(text).map(OptionValue::Float),
        OptionType::Long => parse_i64(text).map(OptionValue::Long),
        OptionType::Int => parse_i64(text).map(OptionValue::Integer),
        OptionType::Short => i16::try_from(parse_i64(text)?)
            .map(OptionValue::Short)
            .map_err(|_| WireError::BadValue {
                field: "value",
                message: format!("{text:?} does not fit a short"),
            }),
        OptionType::Byte => i8::try_from(parse_i64(text)?)
            .map(OptionValue::Byte)
            .map_err(|_| WireError::BadValue {
                field: "value",
                message: format!("{text:?} does not fit a byte"),
            }),
        OptionType::Toggle => parse_bool_text(text)
            .map(OptionValue::Boolean)
            .ok_or_else(|| WireError::BadValue {
                field: "value",
                message: format!("not a boolean: {text:?}"),
            }),
        OptionType::Color => {
            let argb = super::color::parse_argb_text(text).ok_or_else(|| WireError::BadValue {
                field: "value",
                message: format!("not a colour: {text:?}"),
            })?;
            let chroma_type = match flag(flags, "chromaType") {
                None => ChromaType::Wave,
                Some(text) => ChromaType::parse(text).ok_or_else(|| {
                    WireError::BadFlag(format!("chromaType is not wave/shift: {text:?}"))
                })?,
            };
            Ok(OptionValue::Color(ColorValue {
                argb,
                chroma: flag_bool(flags, "chroma", false)?,
                chroma_speed: flag_u8(flags, "chromaSpeed", super::color::DEFAULT_CHROMA_SPEED)?,
                chroma_type,
            }))
        }
        OptionType::Enum => Ok(OptionValue::Enum {
            id: text.to_owned(),
            values: enum_values.to_vec(),
        }),
        OptionType::TriState => TriState::parse(text)
            .map(OptionValue::TriState)
            .ok_or_else(|| WireError::BadValue {
                field: "value",
                message: format!("not a tri-state: {text:?}"),
            }),
        OptionType::Text => Ok(OptionValue::Text(text.to_owned())),
        OptionType::Sound => Ok(OptionValue::Sound(SoundValue {
            id: text.to_owned(),
            volume: flag_u8(flags, "volume", DEFAULT_SOUND_VOLUME)?,
        })),
        OptionType::Button => {
            expect_empty_value(text, "button")?;
            Ok(OptionValue::Button)
        }
        OptionType::Label => {
            expect_empty_value(text, "label")?;
            Ok(OptionValue::Label)
        }
        OptionType::Unit => {
            expect_empty_value(text, "unit")?;
            Ok(OptionValue::Null)
        }
        OptionType::Keybind => {
            let mut combo = parse_combo(text)?;
            if let Some(mods) = flag(flags, "mods") {
                combo.modifiers = parse_modifiers(mods)?;
            }
            Ok(OptionValue::Keybind(combo))
        }
        OptionType::ModifierKeybind => {
            let mut combo = parse_combo(text)?;
            if let Some(mods) = flag(flags, "mods") {
                combo.modifiers = parse_modifiers(mods)?;
            }
            Ok(OptionValue::ModifierKeybind(combo))
        }
        OptionType::DynamicDropdown => Ok(OptionValue::DynamicDropdown(text.to_owned())),
        OptionType::AutoTextHotkey => Ok(OptionValue::AutoTextHotkey(text.to_owned())),
        OptionType::MultiNumber => expect_collection(text, "multi-number", |value| {
            matches!(value, OptionValue::MultiNumber(_))
        }),
        OptionType::List => expect_collection(text, "list", |value| {
            matches!(value, OptionValue::List(_))
        }),
        OptionType::Set => expect_collection(text, "set", |value| {
            matches!(value, OptionValue::Set(_))
        }),
        OptionType::Map => expect_collection(text, "map", |value| {
            matches!(value, OptionValue::Map(_))
        }),
        OptionType::MultiSelect => expect_collection(text, "multi-select", |value| {
            matches!(value, OptionValue::MultiSelect(_))
        }),
        OptionType::ItemSelect => expect_collection(text, "item-select", |value| {
            matches!(value, OptionValue::ItemSelect(_))
        }),
        OptionType::Dropdown => expect_collection(text, "dropdown", |value| {
            matches!(value, OptionValue::Dropdown(_))
        }),
        OptionType::NamedDropdown => expect_collection(text, "named dropdown", |value| {
            matches!(value, OptionValue::NamedDropdown(_))
        }),
        OptionType::Simple => {
            let json = parse_json(text)?;
            Ok(OptionValue::Simple(json))
        }
    }
}

fn parse_json(text: &str) -> Result<Value, WireError> {
    serde_json::from_str::<Value>(text).map_err(|err| WireError::BadValue {
        field: "value",
        message: format!("bad JSON: {err}"),
    })
}

fn parse_tagged_text(text: &str) -> Result<OptionValue, WireError> {
    let json = parse_json(text)?;
    value_from_json(&json)
}

fn expect_collection(
    text: &str,
    name: &str,
    check: impl Fn(&OptionValue) -> bool,
) -> Result<OptionValue, WireError> {
    let value = parse_tagged_text(text)?;
    if check(&value) {
        Ok(value)
    } else {
        Err(mismatch(name, &value))
    }
}

fn parse_combo(text: &str) -> Result<KeyCombo, WireError> {
    if text.is_empty() {
        return Ok(KeyCombo::none());
    }
    KeyCombo::parse(text).ok_or_else(|| WireError::BadValue {
        field: "value",
        message: format!("not a keybind: {text:?}"),
    })
}

fn expect_empty_value(text: &str, name: &str) -> Result<(), WireError> {
    if text.is_empty() || text == "null" {
        Ok(())
    } else {
        Err(WireError::BadValue {
            field: "value",
            message: format!("{name} takes no value, got {text:?}"),
        })
    }
}

fn parse_bool_text(text: &str) -> Option<bool> {
    match text.trim().to_ascii_lowercase().as_str() {
        "true" | "1" | "yes" | "on" => Some(true),
        "false" | "0" | "no" | "off" => Some(false),
        _ => None,
    }
}

fn is_bool_text(text: &str) -> bool {
    parse_bool_text(text).is_some()
}

fn parse_i64(text: &str) -> Result<i64, WireError> {
    text.trim().parse::<i64>().map_err(|_| WireError::BadValue {
        field: "value",
        message: format!("not an integer: {text:?}"),
    })
}

fn parse_finite_f64(text: &str) -> Result<f64, WireError> {
    let value = text.parse::<f64>().map_err(|_| WireError::BadValue {
        field: "value",
        message: format!("not a number: {text:?}"),
    })?;
    if !value.is_finite() {
        return Err(WireError::NonFinite {
            field: "value",
            value: text.to_owned(),
        });
    }
    Ok(value)
}

fn parse_finite_f32(text: &str) -> Result<f32, WireError> {
    let value = text.parse::<f32>().map_err(|_| WireError::BadValue {
        field: "value",
        message: format!("not a number: {text:?}"),
    })?;
    if !value.is_finite() {
        return Err(WireError::NonFinite {
            field: "value",
            value: text.to_owned(),
        });
    }
    Ok(value)
}

// ---------------------------------------------------------------------------
// Legacy rows
// ---------------------------------------------------------------------------

fn legacy_number(text: &str) -> Option<f64> {
    super::color::parse_f64_text(text).filter(|value| value.is_finite())
}

fn legacy_json(text: &str) -> Option<Value> {
    serde_json::from_str::<Value>(text).ok()
}

fn legacy_value(option_type: OptionType, text: &str, enum_values: &[String]) -> OptionValue {
    match option_type {
        OptionType::Toggle => OptionValue::Boolean(
            // An empty legacy value means "on", as the Java sanitiser normalizes it.
            parse_bool_text(text).unwrap_or(text.is_empty()),
        ),
        OptionType::Byte => OptionValue::Byte(
            legacy_number(text)
                .unwrap_or(0.0)
                .round()
                .clamp(f64::from(i8::MIN), f64::from(i8::MAX)) as i8,
        ),
        OptionType::Short => OptionValue::Short(
            legacy_number(text)
                .unwrap_or(0.0)
                .round()
                .clamp(f64::from(i16::MIN), f64::from(i16::MAX)) as i16,
        ),
        OptionType::Int => OptionValue::Integer(legacy_number(text).unwrap_or(0.0).round() as i64),
        OptionType::Long => OptionValue::Long(legacy_number(text).unwrap_or(0.0).round() as i64),
        OptionType::Float => OptionValue::Float(
            (legacy_number(text).unwrap_or(0.0) as f32).clamp(f32::MIN, f32::MAX),
        ),
        OptionType::Double => OptionValue::Double(legacy_number(text).unwrap_or(0.0)),
        OptionType::Color => OptionValue::Color(
            legacy_json(text)
                .as_ref()
                .and_then(|json| ColorValue::from_json(json, ColorValue::default()))
                .or_else(|| {
                    ColorValue::from_json(&Value::String(text.to_owned()), ColorValue::default())
                })
                .unwrap_or_default(),
        ),
        OptionType::Enum => OptionValue::Enum {
            id: text.to_owned(),
            values: enum_values.to_vec(),
        },
        OptionType::TriState => {
            OptionValue::TriState(TriState::parse(text).unwrap_or_default())
        }
        OptionType::Text => OptionValue::Text(text.to_owned()),
        OptionType::Keybind => OptionValue::Keybind(KeyCombo::parse(text).unwrap_or_else(KeyCombo::none)),
        OptionType::ModifierKeybind => OptionValue::ModifierKeybind(
            KeyCombo::from_json(&legacy_json(text).unwrap_or(Value::String(text.to_owned())))
                .unwrap_or_else(KeyCombo::none),
        ),
        OptionType::Sound => OptionValue::Sound(
            legacy_json(text)
                .as_ref()
                .and_then(SoundValue::from_json)
                .unwrap_or_else(|| SoundValue {
                    id: text.to_owned(),
                    volume: DEFAULT_SOUND_VOLUME,
                }),
        ),
        OptionType::Button => OptionValue::Button,
        OptionType::Label => OptionValue::Label,
        OptionType::Unit => OptionValue::Null,
        OptionType::DynamicDropdown => OptionValue::DynamicDropdown(text.to_owned()),
        OptionType::AutoTextHotkey => OptionValue::AutoTextHotkey(text.to_owned()),
        OptionType::MultiNumber => legacy_collection(OptionType::MultiNumber, text),
        OptionType::List => legacy_collection(OptionType::List, text),
        OptionType::Set => legacy_collection(OptionType::Set, text),
        OptionType::Map => legacy_collection(OptionType::Map, text),
        OptionType::MultiSelect => legacy_collection(OptionType::MultiSelect, text),
        OptionType::ItemSelect => legacy_collection(OptionType::ItemSelect, text),
        OptionType::Dropdown => legacy_collection(OptionType::Dropdown, text),
        OptionType::NamedDropdown => legacy_collection(OptionType::NamedDropdown, text),
        OptionType::Simple => OptionValue::Simple(legacy_json(text).unwrap_or(Value::String(text.to_owned()))),
    }
}

fn legacy_collection(option_type: OptionType, text: &str) -> OptionValue {
    let typed = serde_json::from_str::<OptionValue>(text).ok();
    let into_items = |value: Option<OptionValue>| match value {
        Some(OptionValue::List(items)) => items,
        Some(other) => vec![other],
        None => Vec::new(),
    };
    match option_type {
        OptionType::List => OptionValue::List(into_items(typed)),
        OptionType::Set => OptionValue::Set(into_items(typed)),
        OptionType::MultiNumber => OptionValue::MultiNumber(into_items(typed)),
        OptionType::MultiSelect => OptionValue::MultiSelect(
            into_items(typed)
                .iter()
                .filter_map(|item| item.as_text().map(str::to_owned))
                .collect(),
        ),
        OptionType::ItemSelect => OptionValue::ItemSelect(
            into_items(typed)
                .iter()
                .filter_map(|item| item.as_text().map(str::to_owned))
                .collect(),
        ),
        OptionType::Map => match typed {
            Some(OptionValue::Map(entries)) => OptionValue::Map(entries),
            _ => OptionValue::Map(Vec::new()),
        },
        OptionType::Dropdown => OptionValue::Dropdown(Box::new(typed.unwrap_or(OptionValue::Null))),
        OptionType::NamedDropdown => {
            OptionValue::NamedDropdown(Box::new(typed.unwrap_or(OptionValue::Null)))
        }
        _ => OptionValue::Text(text.to_owned()),
    }
}

// ---------------------------------------------------------------------------
// Nested OptionValue <-> tagged JSON
// ---------------------------------------------------------------------------

fn value_to_json(value: &OptionValue) -> Result<Value, WireError> {
    use serde_json::json;
    let nested = |items: &[OptionValue]| -> Result<Vec<Value>, WireError> {
        items.iter().map(value_to_json).collect()
    };
    Ok(match value {
        OptionValue::Null => Value::Null,
        OptionValue::Boolean(flag) => json!(flag),
        OptionValue::Byte(number) => json!({ "b": number }),
        OptionValue::Short(number) => json!({ "h": number }),
        OptionValue::Integer(number) => json!(number),
        OptionValue::Long(number) => json!({ "l": number }),
        OptionValue::Float(number) => {
            if !number.is_finite() {
                return Err(WireError::NonFinite {
                    field: "value",
                    value: number.to_string(),
                });
            }
            json!({ "f": number.to_string() })
        }
        OptionValue::Double(number) => {
            if !number.is_finite() {
                return Err(WireError::NonFinite {
                    field: "value",
                    value: number.to_string(),
                });
            }
            // JSON numbers do not survive serde_json's float parser at every
            // exponent; the shortest round-trip text does.
            json!({ "d": number.to_string() })
        }
        OptionValue::Color(color) => json!({
            "c": [i64::from(color.argb as i32), color.chroma, color.chroma_speed, color.chroma_type.as_str()]
        }),
        OptionValue::Enum { id, values } => json!({ "e": [id, values] }),
        OptionValue::Keybind(combo) => json!({ "k": [combo.key, modifier_text(combo.modifiers)] }),
        OptionValue::ModifierKeybind(combo) => {
            json!({ "mk": [combo.key, modifier_text(combo.modifiers)] })
        }
        OptionValue::Text(text) => json!(text),
        OptionValue::Sound(sound) => json!({ "snd": [sound.id, sound.volume] }),
        OptionValue::Button => json!({ "btn": 1 }),
        OptionValue::Label => json!({ "lbl": 1 }),
        OptionValue::Dropdown(inner) => json!({ "dd": value_to_json(inner)? }),
        OptionValue::NamedDropdown(inner) => json!({ "nd": value_to_json(inner)? }),
        OptionValue::MultiSelect(items) => json!({ "ms": items }),
        OptionValue::ItemSelect(items) => json!({ "is": items }),
        OptionValue::List(items) => Value::Array(nested(items)?),
        OptionValue::Set(items) => json!({ "set": nested(items)? }),
        OptionValue::MultiNumber(items) => json!({ "mn": nested(items)? }),
        OptionValue::Map(entries) => {
            let mut pairs = Vec::with_capacity(entries.len());
            for (key, item) in entries {
                pairs.push(json!([value_to_json(key)?, value_to_json(item)?]));
            }
            json!({ "map": pairs })
        }
        OptionValue::DynamicDropdown(text) => json!({ "ddl": text }),
        OptionValue::AutoTextHotkey(text) => json!({ "ath": text }),
        OptionValue::TriState(state) => json!({ "tri": state.as_str() }),
        OptionValue::Simple(inner) => json!({ "simple": inner }),
    })
}

fn value_from_json(value: &Value) -> Result<OptionValue, WireError> {
    match value {
        Value::Null => Ok(OptionValue::Null),
        Value::Bool(flag) => Ok(OptionValue::Boolean(*flag)),
        Value::Number(number) => match number.as_i64() {
            Some(integer) => Ok(OptionValue::Integer(integer)),
            None => match number.as_f64().filter(|value| value.is_finite()) {
                Some(float) => Ok(OptionValue::Double(float)),
                None => Err(WireError::NonFinite {
                    field: "value",
                    value: number.to_string(),
                }),
            },
        },
        Value::String(text) => Ok(OptionValue::Text(text.clone())),
        Value::Array(items) => Ok(OptionValue::List(
            items
                .iter()
                .map(value_from_json)
                .collect::<Result<Vec<_>, _>>()?,
        )),
        Value::Object(entries) => {
            if entries.len() != 1 {
                return Err(WireError::BadValue {
                    field: "value",
                    message: "tagged payload needs exactly one key".to_owned(),
                });
            }
            let (tag, payload) = entries.iter().next().expect("len checked");
            tagged_from_json(tag, payload)
        }
    }
}

fn tagged_from_json(tag: &str, payload: &Value) -> Result<OptionValue, WireError> {
    let bad = |message: &str| WireError::BadValue {
        field: "value",
        message: format!("{tag}: {message}"),
    };
    match tag {
        "b" => i8::try_from(as_i64(payload).ok_or_else(|| bad("not an integer"))?)
            .map(OptionValue::Byte)
            .map_err(|_| bad("does not fit a byte")),
        "h" => i16::try_from(as_i64(payload).ok_or_else(|| bad("not an integer"))?)
            .map(OptionValue::Short)
            .map_err(|_| bad("does not fit a short")),
        "l" => Ok(OptionValue::Long(
            as_i64(payload).ok_or_else(|| bad("not an integer"))?,
        )),
        "f" => {
            let text = payload.as_str().ok_or_else(|| bad("expected a string"))?;
            parse_finite_f32(text).map(OptionValue::Float)
        }
        "d" => {
            let text = payload.as_str().ok_or_else(|| bad("expected a string"))?;
            parse_finite_f64(text).map(OptionValue::Double)
        }
        "c" => {
            let items = payload
                .as_array()
                .filter(|items| items.len() == 4)
                .ok_or_else(|| bad("colour needs 4 fields"))?;
            let argb = i32::try_from(as_i64(&items[0]).ok_or_else(|| bad("bad argb"))?)
                .map_err(|_| bad("argb does not fit an int"))?
                as u32;
            let chroma = items[1].as_bool().ok_or_else(|| bad("chroma is not a bool"))?;
            let speed = u8::try_from(
                items[2]
                    .as_u64()
                    .ok_or_else(|| bad("chroma speed is not a byte"))?,
            )
            .map_err(|_| bad("chroma speed does not fit a byte"))?;
            let chroma_type = items[3]
                .as_str()
                .and_then(ChromaType::parse)
                .ok_or_else(|| bad("chroma type is not wave/shift"))?;
            Ok(OptionValue::Color(ColorValue {
                argb,
                chroma,
                chroma_speed: speed,
                chroma_type,
            }))
        }
        "e" => {
            let items = payload
                .as_array()
                .filter(|items| items.len() == 2)
                .ok_or_else(|| bad("enum needs [id, values]"))?;
            let id = items[0]
                .as_str()
                .ok_or_else(|| bad("enum id is not a string"))?
                .to_owned();
            let values = as_string_array(&items[1])?;
            Ok(OptionValue::Enum { id, values })
        }
        "k" | "mk" => {
            let items = payload
                .as_array()
                .filter(|items| items.len() == 2)
                .ok_or_else(|| bad("keybind needs [key, mods]"))?;
            let key = items[0]
                .as_str()
                .ok_or_else(|| bad("key is not a string"))?
                .to_owned();
            let modifiers =
                parse_modifiers(items[1].as_str().ok_or_else(|| bad("mods is not a string"))?)?;
            let combo = KeyCombo { key, modifiers };
            Ok(if tag == "k" {
                OptionValue::Keybind(combo)
            } else {
                OptionValue::ModifierKeybind(combo)
            })
        }
        "snd" => {
            let items = payload
                .as_array()
                .filter(|items| items.len() == 2)
                .ok_or_else(|| bad("sound needs [id, volume]"))?;
            let id = items[0]
                .as_str()
                .ok_or_else(|| bad("sound id is not a string"))?
                .to_owned();
            let volume = u8::try_from(
                items[1]
                    .as_u64()
                    .ok_or_else(|| bad("volume is not a byte"))?,
            )
            .map_err(|_| bad("volume does not fit a byte"))?;
            Ok(OptionValue::Sound(SoundValue { id, volume }))
        }
        "btn" => Ok(OptionValue::Button),
        "lbl" => Ok(OptionValue::Label),
        "dd" => Ok(OptionValue::Dropdown(Box::new(value_from_json(payload)?))),
        "nd" => Ok(OptionValue::NamedDropdown(Box::new(value_from_json(
            payload,
        )?))),
        "ms" => Ok(OptionValue::MultiSelect(as_string_array(payload)?)),
        "is" => Ok(OptionValue::ItemSelect(as_string_array(payload)?)),
        "set" => Ok(OptionValue::Set(as_value_array(payload)?)),
        "mn" => Ok(OptionValue::MultiNumber(as_value_array(payload)?)),
        "map" => {
            let pairs = payload
                .as_array()
                .ok_or_else(|| bad("map is not an array"))?;
            let mut entries = Vec::with_capacity(pairs.len());
            for pair in pairs {
                let pair = pair
                    .as_array()
                    .filter(|pair| pair.len() == 2)
                    .ok_or_else(|| bad("map entry is not a [key, value] pair"))?;
                entries.push((value_from_json(&pair[0])?, value_from_json(&pair[1])?));
            }
            Ok(OptionValue::Map(entries))
        }
        "ddl" => Ok(OptionValue::DynamicDropdown(
            payload
                .as_str()
                .ok_or_else(|| bad("not a string"))?
                .to_owned(),
        )),
        "ath" => Ok(OptionValue::AutoTextHotkey(
            payload
                .as_str()
                .ok_or_else(|| bad("not a string"))?
                .to_owned(),
        )),
        "tri" => TriState::parse(payload.as_str().ok_or_else(|| bad("not a string"))?)
            .map(OptionValue::TriState)
            .ok_or_else(|| bad("not a tri-state")),
        "simple" => Ok(OptionValue::Simple(payload.clone())),
        other => Err(WireError::BadValue {
            field: "value",
            message: format!("unknown payload tag {other:?}"),
        }),
    }
}

fn as_i64(value: &Value) -> Option<i64> {
    value.as_i64()
}

fn as_string_array(value: &Value) -> Result<Vec<String>, WireError> {
    value
        .as_array()
        .ok_or_else(|| WireError::BadValue {
            field: "value",
            message: "expected a string array".to_owned(),
        })?
        .iter()
        .map(|item| {
            item.as_str().map(str::to_owned).ok_or_else(|| WireError::BadValue {
                field: "value",
                message: format!("expected a string, got {item}"),
            })
        })
        .collect()
}

fn as_value_array(value: &Value) -> Result<Vec<OptionValue>, WireError> {
    value
        .as_array()
        .ok_or_else(|| WireError::BadValue {
            field: "value",
            message: "expected an array".to_owned(),
        })?
        .iter()
        .map(value_from_json)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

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

    fn round_trip(option: &WireOption) {
        let line = option.encode().unwrap_or_else(|err| panic!("{option:?}: {err}"));
        let back = WireOption::parse(&line).unwrap_or_else(|err| panic!("{line}: {err}"));
        assert_eq!(&back, option, "{line}");
        let again = back.encode().unwrap();
        assert_eq!(again, line, "encoding is not stable");
    }

    // One representative value per OptionType. Every type appears exactly once.
    fn representative(option_type: OptionType) -> OptionValue {
        match option_type {
            OptionType::Double => OptionValue::Double(1.25),
            OptionType::Float => OptionValue::Float(0.1),
            OptionType::Long => OptionValue::Long(9_000_000_000),
            OptionType::Int => OptionValue::Integer(-7),
            OptionType::Short => OptionValue::Short(-3),
            OptionType::Byte => OptionValue::Byte(127),
            OptionType::Toggle => OptionValue::Boolean(true),
            OptionType::Color => OptionValue::Color(ColorValue {
                argb: 0xFF11_2233,
                chroma: true,
                chroma_speed: 60,
                chroma_type: ChromaType::Shift,
            }),
            OptionType::Enum => OptionValue::Enum {
                id: "wave".to_owned(),
                values: vec!["wave".to_owned(), "shift".to_owned()],
            },
            OptionType::TriState => OptionValue::TriState(TriState::Default),
            OptionType::Text => OptionValue::Text("ojbs".to_owned()),
            OptionType::Sound => OptionValue::Sound(SoundValue {
                id: "bell".to_owned(),
                volume: 80,
            }),
            OptionType::Button => OptionValue::Button,
            OptionType::Label => OptionValue::Label,
            OptionType::AutoTextHotkey => OptionValue::AutoTextHotkey("hello".to_owned()),
            OptionType::Keybind => OptionValue::Keybind(combo("KEY_Y", true, false, false)),
            OptionType::ModifierKeybind => {
                OptionValue::ModifierKeybind(combo("KEY_F4", false, true, true))
            }
            OptionType::DynamicDropdown => OptionValue::DynamicDropdown("choice".to_owned()),
            OptionType::MultiNumber => OptionValue::MultiNumber(vec![
                OptionValue::Double(1.5),
                OptionValue::Double(2.5),
            ]),
            OptionType::Dropdown => OptionValue::Dropdown(Box::new(OptionValue::Integer(5))),
            OptionType::NamedDropdown => {
                OptionValue::NamedDropdown(Box::new(OptionValue::Text("x".to_owned())))
            }
            OptionType::MultiSelect => {
                OptionValue::MultiSelect(vec!["Visitors".to_owned(), "Pests".to_owned()])
            }
            OptionType::ItemSelect => {
                OptionValue::ItemSelect(vec!["minecraft:stone".to_owned()])
            }
            OptionType::List => OptionValue::List(vec![
                OptionValue::Integer(1),
                OptionValue::Text("two".to_owned()),
            ]),
            OptionType::Set => OptionValue::Set(vec![OptionValue::Text("a".to_owned())]),
            OptionType::Map => OptionValue::Map(vec![(
                OptionValue::Text("z".to_owned()),
                OptionValue::Integer(1),
            )]),
            OptionType::Unit => OptionValue::Null,
            OptionType::Simple => OptionValue::Simple(json!("x")),
        }
    }

    #[test]
    fn every_option_type_round_trips() {
        let mut seen = HashSet::new();
        for option_type in OptionType::ALL {
            seen.insert(option_type);
            let value = representative(option_type);
            let option = WireOption::from_value(option_type, "k", "D", value)
                .unwrap_or_else(|err| panic!("{option_type}: {err}"));
            assert_eq!(option.option_type, option_type);
            round_trip(&option);
        }
        assert_eq!(seen.len(), OptionType::ALL.len());
    }

    #[test]
    fn every_option_value_variant_round_trips() {
        // OptionValue::option_type maps all but Null; Unit stands in for Null.
        let all = OptionType::ALL
            .iter()
            .map(|option_type| (*option_type, representative(*option_type)))
            .collect::<Vec<_>>();
        let mut variants = HashSet::new();
        for (option_type, value) in all {
            variants.insert(std::mem::discriminant(&value));
            let option = WireOption::from_value(option_type, "k", "D", value.clone()).unwrap();
            round_trip(&option);
        }
        // Every variant in the enum must appear above.
        let every = [
            OptionValue::Null,
            OptionValue::Boolean(true),
            OptionValue::Byte(1),
            OptionValue::Short(1),
            OptionValue::Integer(1),
            OptionValue::Long(1),
            OptionValue::Float(1.0),
            OptionValue::Double(1.0),
            OptionValue::Color(ColorValue::default()),
            OptionValue::Enum {
                id: String::new(),
                values: Vec::new(),
            },
            OptionValue::Keybind(KeyCombo::none()),
            OptionValue::ModifierKeybind(KeyCombo::none()),
            OptionValue::Text(String::new()),
            OptionValue::Sound(SoundValue::default()),
            OptionValue::Button,
            OptionValue::Label,
            OptionValue::Dropdown(Box::new(OptionValue::Null)),
            OptionValue::NamedDropdown(Box::new(OptionValue::Null)),
            OptionValue::MultiSelect(Vec::new()),
            OptionValue::ItemSelect(Vec::new()),
            OptionValue::List(Vec::new()),
            OptionValue::Set(Vec::new()),
            OptionValue::Map(Vec::new()),
            OptionValue::MultiNumber(Vec::new()),
            OptionValue::DynamicDropdown(String::new()),
            OptionValue::AutoTextHotkey(String::new()),
            OptionValue::TriState(TriState::Default),
            OptionValue::Simple(Value::Null),
        ];
        for value in every {
            assert!(
                variants.contains(&std::mem::discriminant(&value)),
                "{value:?} is not covered"
            );
        }
    }

    #[test]
    fn golden_line_per_type() {
        let golden: &[(OptionType, &str)] = &[
            (OptionType::Double, "double|k|D|1.25|||||"),
            (OptionType::Float, "float|k|D|0.1|||||"),
            (OptionType::Long, "long|k|D|9000000000|||||"),
            (OptionType::Int, "int|k|D|-7|||||"),
            (OptionType::Short, "short|k|D|-3|||||"),
            (OptionType::Byte, "byte|k|D|127|||||"),
            (OptionType::Toggle, "toggle|k|D|true|||||"),
            (
                OptionType::Color,
                "color|k|D|#FF112233|||||chroma=1;chromaSpeed=60;chromaType=shift",
            ),
            (OptionType::Enum, "enum|k|D|wave||||wave,shift|"),
            (OptionType::TriState, "triState|k|D|default|||||"),
            (OptionType::Text, "text|k|D|ojbs|||||"),
            (OptionType::Sound, "sound|k|D|bell|||||volume=80"),
            (OptionType::Button, "button|k|D||||||"),
            (OptionType::Label, "label|k|D||||||"),
            (OptionType::AutoTextHotkey, "autoTextHotkey|k|D|hello|||||"),
            (OptionType::Keybind, "keybind|k|D|KEY_Y|||||mods=shift"),
            (
                OptionType::ModifierKeybind,
                "modifierKeybind|k|D|KEY_F4|||||mods=control+alt",
            ),
            (
                OptionType::DynamicDropdown,
                "dynamicDropdown|k|D|choice|||||",
            ),
            (OptionType::MultiNumber, "multiNumber|k|D|{\"mn\":[{\"d\":\"1.5\"},{\"d\":\"2.5\"}]}|||||"),
            (OptionType::Dropdown, "dropdown|k|D|{\"dd\":5}|||||"),
            (OptionType::NamedDropdown, "namedDropdown|k|D|{\"nd\":\"x\"}|||||"),
            (
                OptionType::MultiSelect,
                "multiSelect|k|D|{\"ms\":[\"Visitors\",\"Pests\"]}|||||",
            ),
            (
                OptionType::ItemSelect,
                "itemSelect|k|D|{\"is\":[\"minecraft:stone\"]}|||||",
            ),
            (OptionType::List, "list|k|D|[1,\"two\"]|||||"),
            (OptionType::Set, "set|k|D|{\"set\":[\"a\"]}|||||"),
            (OptionType::Map, "map|k|D|{\"map\":[[\"z\",1]]}|||||"),
            (OptionType::Unit, "unit|k|D||||||"),
            (OptionType::Simple, "simple|k|D|\"x\"|||||"),
        ];
        assert_eq!(golden.len(), OptionType::ALL.len());
        for (option_type, line) in golden {
            let option = WireOption::from_value(*option_type, "k", "D", representative(*option_type))
                .unwrap();
            assert_eq!(&option.encode().unwrap(), line, "{option_type}");
            let back = WireOption::parse(line).unwrap();
            assert_eq!(&back, &option, "{option_type}");
        }
    }

    #[test]
    fn numeric_widths_survive_the_round_trip() {
        // f32 shortest text, not the f64 expansion.
        let option = WireOption::from_value(OptionType::Float, "k", "D", OptionValue::Float(0.1))
            .unwrap();
        let line = option.encode().unwrap();
        assert_eq!(line, "float|k|D|0.1|||||");
        match WireOption::parse(&line).unwrap().value {
            OptionValue::Float(value) => assert_eq!(value.to_bits(), 0.1f32.to_bits()),
            other => panic!("expected float, got {other:?}"),
        }

        // short and byte keep their own variants and ranges.
        for (option_type, value, text) in [
            (OptionType::Short, OptionValue::Short(-3), "-3"),
            (OptionType::Byte, OptionValue::Byte(127), "127"),
            (OptionType::Long, OptionValue::Long(9_000_000_000), "9000000000"),
            (OptionType::Int, OptionValue::Integer(-7), "-7"),
        ] {
            let line = WireOption::from_value(option_type, "k", "D", value.clone())
                .unwrap()
                .encode()
                .unwrap();
            assert_eq!(line, format!("{option_type}|k|D|{text}|||||"));
            assert_eq!(WireOption::parse(&line).unwrap().value, value);
        }
    }

    #[test]
    fn escaping_round_trips_pipes_newlines_and_backslashes() {
        let text = "a|b\nc\rd\\e, f; g=h";
        let option = WireOption::from_value(
            OptionType::Text,
            "key|with\nnewline",
            "label\\with|pipe",
            OptionValue::Text(text.to_owned()),
        )
        .unwrap();
        round_trip(&option);
        let line = option.encode().unwrap();
        assert!(!line[..line.rfind('|').unwrap_or(0)].contains('\n'));
        assert!(line.contains("\\|"));
        assert!(line.contains("\\n"));
        assert!(line.contains("\\\\"));

        let enum_value = WireOption::from_value(
            OptionType::Enum,
            "k",
            "D",
            OptionValue::Enum {
                id: "a|b".to_owned(),
                values: vec!["x,y".to_owned(), "z|w".to_owned(), "q\\r".to_owned()],
            },
        )
        .unwrap();
        round_trip(&enum_value);

        let flagged = WireOption::from_value(OptionType::Int, "k", "D", OptionValue::Integer(1))
            .unwrap()
            .with_flag("note", "a;b=c|d\\e");
        round_trip(&flagged);
    }

    #[test]
    fn legacy_rows_upgrade_to_the_wire_form() {
        let legacy = "show|boolean|true|true|0|1|Show";
        let option = WireOption::parse(legacy).unwrap();
        assert_eq!(option.option_type, OptionType::Toggle);
        assert_eq!(option.key, "show");
        assert_eq!(option.display, "Show");
        assert_eq!(option.value, OptionValue::Boolean(true));
        assert_eq!(option.min, Some(0.0));
        assert_eq!(option.max, Some(1.0));
        round_trip(&option);

        let mode = WireOption::parse("mode|enum|Normal|Normal,Compact,Minimal|0|2|Mode").unwrap();
        assert_eq!(mode.option_type, OptionType::Enum);
        assert_eq!(mode.enum_values, ["Normal", "Compact", "Minimal"]);
        assert_eq!(
            mode.value,
            OptionValue::Enum {
                id: "Normal".to_owned(),
                values: vec![
                    "Normal".to_owned(),
                    "Compact".to_owned(),
                    "Minimal".to_owned()
                ]
            }
        );
        round_trip(&mode);

        let scale = WireOption::parse("scale|float|1.0|1.0|0.5|2.0|Scale").unwrap();
        assert_eq!(scale.value, OptionValue::Float(1.0));
        round_trip(&scale);

        // A string option the old bridge coerced to boolean recovers its widget.
        let text = WireOption::parse("greeting|boolean|hello|hello|0|1|Greeting").unwrap();
        assert_eq!(text.option_type, OptionType::Text);
        assert_eq!(text.value, OptionValue::Text("hello".to_owned()));
        round_trip(&text);

        let bind = WireOption::parse("bind|boolean|KEY_Y|KEY_Y|0|1|Bind").unwrap();
        assert_eq!(bind.option_type, OptionType::Keybind);
        round_trip(&bind);

        // Unknown legacy types stay representable.
        let odd = WireOption::parse("weird|wat|1|1|0|1|Weird").unwrap();
        assert_eq!(odd.option_type, OptionType::Toggle);
        assert_eq!(odd.flag("legacyType"), Some("wat"));
        round_trip(&odd);

        // The enum default column is not a value for non-enum rows.
        let number = WireOption::parse("n|int|7|3|0|10|N").unwrap();
        assert_eq!(number.value, OptionValue::Integer(7));
    }

    #[test]
    fn hostile_lines_fail_closed() {
        let cases: &[(&str, &str)] = &[
            ("empty", ""),
            ("one field", "int"),
            ("short", "int|k|D"),
            ("eight fields", "int|k|D|1||||"),
            ("ten fields", "int|k|D|1||||||"),
            ("unknown type", "nope|k|D|1|||||"),
            ("bad escape in value", "int|k|D|1\\q|||||"),
            ("trailing backslash", "int|k|D|1\\"),
            ("bad escape in key", "int|k\\q|D|1|||||"),
            ("bad escape in enum", "enum|k|D|id||||a\\qb|"),
            ("bad flag", "int|k|D|1|||||chroma"),
            ("duplicate flag", "color|k|D|#FF000000|||||chroma=1;chroma=0"),
            ("flag without name", "int|k|D|1|||||=1"),
            ("nan double", "double|k|D|NaN|||||"),
            ("inf double", "double|k|D|inf|||||"),
            ("overflow float", "float|k|D|1e999|||||"),
            ("overflow double", "double|k|D|1e999|||||"),
            ("nan min", "int|k|D|1|NaN||||"),
            ("bad byte", "byte|k|D|999|||||"),
            ("bad short", "short|k|D|99999|||||"),
            ("bad colour", "color|k|D|nope|||||"),
            ("bad tristate", "triState|k|D|maybe|||||"),
            ("bad enum speed", "color|k|D|#FF000000|||||chromaSpeed=300"),
            ("bad chroma type", "color|k|D|#FF000000|||||chromaType=spin"),
            ("bad mods", "keybind|k|D|KEY_Y|||||mods=hyper"),
            ("bad collection json", "list|k|D|[1,|||||"),
            ("wrong collection family", "list|k|D|{\"set\":[]}|||||"),
            ("bad tagged tag", "list|k|D|{\"nope\":1}|||||"),
            ("bad nested byte", "list|k|D|[{\"b\":999}]|||||"),
            ("button with a value", "button|k|D|junk|||||"),
        ];
        for (name, line) in cases {
            assert!(
                WireOption::parse(line).is_err(),
                "{name}: {line:?} should be refused"
            );
        }

        let huge = format!("int|k|D|{}", "1".repeat(MAX_LINE_BYTES));
        assert!(matches!(
            WireOption::parse(&huge),
            Err(WireError::LineTooLong { .. })
        ));

        // Whatever the bytes, parsing returns and never panics.
        for line in [
            "\u{0}\u{1}\u{2}",
            "||||||||",
            "int||||||||",
            "\\",
            "int|k|D|\\",
            "é|🎺|D|1|||||",
            "int|k|D|1|||||é=🎺",
        ] {
            let _ = WireOption::parse(line);
        }
    }

    #[test]
    fn non_finite_values_are_refused_on_encode() {
        for value in [
            OptionValue::Double(f64::NAN),
            OptionValue::Double(f64::INFINITY),
            OptionValue::Float(f32::NAN),
        ] {
            let option_type = value.option_type().unwrap();
            let option = WireOption {
                option_type,
                key: "k".to_owned(),
                display: "D".to_owned(),
                value,
                min: None,
                max: None,
                step: None,
                enum_values: Vec::new(),
                flags: Vec::new(),
            };
            assert!(option.encode().is_err());
        }
        let option = WireOption::from_value(OptionType::Int, "k", "D", OptionValue::Integer(1))
            .unwrap()
            .with_range(f64::NAN, 1.0);
        assert!(matches!(
            option.encode(),
            Err(WireError::NonFinite { field: "min", .. })
        ));
    }

    #[test]
    fn spec_rows_carry_bounds_and_choices() {
        let spec = ConstOptionSpec::new("scale", super::super::FactoryMethod::Method2)
            .with_default("1.0")
            .with_range(0.25, 5.0)
            .with_step(0.01);
        let option = WireOption::from_spec(&spec, None).unwrap();
        assert_eq!(option.option_type, OptionType::Float);
        assert_eq!(option.value, OptionValue::Float(1.0));
        assert_eq!(option.min, Some(0.25));
        assert_eq!(option.max, Some(5.0));
        assert_eq!(option.step, Some(0.01));
        round_trip(&option);

        let choices = ConstOptionSpec::new("mode", super::super::FactoryMethod::Method9)
            .with_default("wave")
            .with_enum_values(&["wave", "shift"]);
        let option = WireOption::from_spec(&choices, None).unwrap();
        assert_eq!(option.enum_values, ["wave", "shift"]);
        round_trip(&option);
    }

    #[test]
    fn batch_round_trips() {
        let options = OptionType::ALL
            .iter()
            .map(|option_type| {
                WireOption::from_value(*option_type, "k", "D", representative(*option_type))
                    .unwrap()
            })
            .collect::<Vec<_>>();
        let document = encode_batch(&options).unwrap();
        assert!(document.starts_with("#ojbs-wire 1\n"));
        assert!(document.ends_with('\n'));
        let batch = decode_batch(&document).unwrap();
        assert_eq!(batch.version, WIRE_VERSION);
        assert_eq!(batch.options, options);
        assert!(batch.errors.is_empty());

        // CRLF and a missing final newline are both accepted.
        let crlf = document.replace('\n', "\r\n");
        assert_eq!(decode_batch(&crlf).unwrap().options, options);
        let bare = document.trim_end_matches('\n');
        assert_eq!(decode_batch(bare).unwrap().options, options);

        let empty = encode_batch(&[]).unwrap();
        assert_eq!(empty, "#ojbs-wire 1\n0\n");
        let batch = decode_batch(&empty).unwrap();
        assert!(batch.options.is_empty());
        assert!(batch.errors.is_empty());
    }

    #[test]
    fn batch_skips_bad_lines_and_reports_numbers() {
        let good = WireOption::from_value(OptionType::Toggle, "a", "A", OptionValue::Boolean(true))
            .unwrap();
        let document = format!(
            "#ojbs-wire 1\n4\n{}\nnope|k|D|1|||||\n{}\nint|k|D|\\q|||||\n",
            good.encode().unwrap(),
            good.encode().unwrap()
        );
        let batch = decode_batch(&document).unwrap();
        assert_eq!(batch.options.len(), 2);
        assert_eq!(batch.errors.len(), 2);
        assert_eq!(batch.errors[0].line, 4);
        assert!(batch.errors[0].message.contains("unknown option type"));
        assert_eq!(batch.errors[1].line, 6);
        assert!(batch.errors[1].message.contains("bad escape"));
    }

    #[test]
    fn batch_documents_fail_closed() {
        assert!(matches!(
            decode_batch(""),
            Err(WireError::BadHeader(_))
        ));
        assert!(matches!(
            decode_batch("#ojbs-wire 2\n0\n"),
            Err(WireError::UnsupportedVersion { got: 2, .. })
        ));
        assert!(matches!(
            decode_batch("#ojbs-wire x\n0\n"),
            Err(WireError::BadHeader(_))
        ));
        assert!(matches!(
            decode_batch("#ojbs-wire 1\nnope\n"),
            Err(WireError::BadCount(_))
        ));
        assert!(matches!(
            decode_batch("#ojbs-wire 1\n2\nint|k|D|1|||||\n"),
            Err(WireError::CountMismatch {
                declared: 2,
                actual: 1
            })
        ));
        assert!(matches!(
            decode_batch("#ojbs-wire 1\n1\nint|k|D|1|||||\nint|k|D|2|||||\n"),
            Err(WireError::CountMismatch {
                declared: 1,
                actual: 2
            })
        ));
        let too_many = format!("#ojbs-wire 1\n{}\n", MAX_OPTIONS + 1);
        assert!(matches!(
            decode_batch(&too_many),
            Err(WireError::TooManyOptions { .. })
        ));
        let huge = "x".repeat(MAX_DOC_BYTES + 1);
        assert!(matches!(
            decode_batch(&huge),
            Err(WireError::DocumentTooLong { .. })
        ));
        assert!(matches!(
            encode_batch(&vec![
                WireOption::from_value(OptionType::Int, "k", "D", OptionValue::Integer(1)).unwrap();
                MAX_OPTIONS + 1
            ]),
            Err(WireError::TooManyOptions { .. })
        ));
    }

    #[test]
    fn batch_line_limit_applies_per_line() {
        let huge = format!("int|k|D|{}", "1".repeat(MAX_LINE_BYTES));
        let document = format!("#ojbs-wire 1\n1\n{huge}\n");
        let batch = decode_batch(&document).unwrap();
        assert!(batch.options.is_empty());
        assert_eq!(batch.errors.len(), 1);
        assert_eq!(batch.errors[0].line, 3);
        assert!(batch.errors[0].message.contains("limit"));
    }

    // Deterministic property loop: no extra dependency, wide value space.
    struct Lcg(u64);

    impl Lcg {
        fn new(seed: u64) -> Self {
            Lcg(seed)
        }

        fn next(&mut self) -> u64 {
            self.0 = self
                .0
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            self.0
        }

        fn below(&mut self, limit: u64) -> u64 {
            assert!(limit > 0);
            self.next() % limit
        }

        fn pick<'a, T>(&mut self, items: &'a [T]) -> &'a T {
            let index = self.below(items.len() as u64) as usize;
            &items[index]
        }

        fn text(&mut self) -> String {
            const ALPHABET: &[char] = &[
                'a', 'Z', '0', '|', '\\', '\n', '\r', ',', ';', '=', ' ', '-', '_', 'é', '🎺', '#',
                '[', ']', '{', '}', '"',
            ];
            let len = self.below(12) as usize;
            (0..len).map(|_| *self.pick(ALPHABET)).collect()
        }

        fn flag_name(&mut self) -> String {
            const FIRST: &[char] = &['a', 'b', 'n', 'x', 'Z'];
            const REST: &[char] = &['a', 'b', '0', '_', 'X'];
            let mut name = String::new();
            name.push(*self.pick(FIRST));
            for _ in 0..self.below(6) {
                name.push(*self.pick(REST));
            }
            name
        }

        fn finite_f32(&mut self) -> f32 {
            for _ in 0..16 {
                let value = f32::from_bits(self.next() as u32);
                if value.is_finite() {
                    return value;
                }
            }
            0.5
        }

        fn finite_f64(&mut self) -> f64 {
            for _ in 0..16 {
                let value = f64::from_bits(self.next());
                if value.is_finite() {
                    return value;
                }
            }
            0.5
        }

        fn color(&mut self) -> ColorValue {
            ColorValue {
                argb: self.next() as u32,
                chroma: self.next() & 1 == 1,
                chroma_speed: self.next() as u8,
                chroma_type: if self.next() & 1 == 1 {
                    ChromaType::Wave
                } else {
                    ChromaType::Shift
                },
            }
        }

        fn combo(&mut self) -> KeyCombo {
            const KEYS: &[&str] = &["KEY_Y", "KEY_NONE", "MOUSE_LEFT", "KEY_F4"];
            KeyCombo {
                key: (*self.pick(KEYS)).to_owned(),
                modifiers: KeyModifiers {
                    shift: self.next() & 1 == 1,
                    control: self.next() & 1 == 1,
                    alt: self.next() & 1 == 1,
                },
            }
        }

        fn scalar(&mut self) -> OptionValue {
            match self.below(13) {
                0 => OptionValue::Null,
                1 => OptionValue::Boolean(self.next() & 1 == 1),
                2 => OptionValue::Byte(self.next() as i8),
                3 => OptionValue::Short(self.next() as i16),
                4 => OptionValue::Integer(self.next() as i64),
                5 => OptionValue::Long(self.next() as i64),
                6 => OptionValue::Float(self.finite_f32()),
                7 => OptionValue::Double(self.finite_f64()),
                8 => OptionValue::Text(self.text()),
                9 => OptionValue::Color(self.color()),
                10 => OptionValue::Keybind(self.combo()),
                11 => OptionValue::TriState(TriState::ALL[self.below(3) as usize]),
                _ => OptionValue::Set(vec![
                    OptionValue::Integer(self.next() as i64),
                    OptionValue::Text(self.text()),
                ]),
            }
        }

        fn items(&mut self) -> Vec<OptionValue> {
            let len = self.below(4) as usize;
            (0..len).map(|_| self.scalar()).collect()
        }

        fn value(&mut self, option_type: OptionType) -> OptionValue {
            match option_type {
                OptionType::Double => OptionValue::Double(self.finite_f64()),
                OptionType::Float => OptionValue::Float(self.finite_f32()),
                OptionType::Long => OptionValue::Long(self.next() as i64),
                OptionType::Int => OptionValue::Integer(self.next() as i64),
                OptionType::Short => OptionValue::Short(self.next() as i16),
                OptionType::Byte => OptionValue::Byte(self.next() as i8),
                OptionType::Toggle => OptionValue::Boolean(self.next() & 1 == 1),
                OptionType::Color => OptionValue::Color(self.color()),
                OptionType::Enum => OptionValue::Enum {
                    id: self.text(),
                    values: vec![self.text(), self.text()],
                },
                OptionType::TriState => {
                    OptionValue::TriState(TriState::ALL[self.below(3) as usize])
                }
                OptionType::Text => OptionValue::Text(self.text()),
                OptionType::Sound => OptionValue::Sound(SoundValue {
                    id: self.text(),
                    volume: self.below(101) as u8,
                }),
                OptionType::Button => OptionValue::Button,
                OptionType::Label => OptionValue::Label,
                OptionType::AutoTextHotkey => OptionValue::AutoTextHotkey(self.text()),
                OptionType::Keybind => OptionValue::Keybind(self.combo()),
                OptionType::ModifierKeybind => OptionValue::ModifierKeybind(self.combo()),
                OptionType::DynamicDropdown => OptionValue::DynamicDropdown(self.text()),
                OptionType::MultiNumber => OptionValue::MultiNumber(self.items()),
                OptionType::Dropdown => OptionValue::Dropdown(Box::new(self.scalar())),
                OptionType::NamedDropdown => OptionValue::NamedDropdown(Box::new(self.scalar())),
                OptionType::MultiSelect => OptionValue::MultiSelect(
                    self.items()
                        .iter()
                        .filter_map(|item| item.as_text().map(str::to_owned))
                        .collect(),
                ),
                OptionType::ItemSelect => OptionValue::ItemSelect(
                    self.items()
                        .iter()
                        .filter_map(|item| item.as_text().map(str::to_owned))
                        .collect(),
                ),
                OptionType::List => OptionValue::List(self.items()),
                OptionType::Set => OptionValue::Set(self.items()),
                OptionType::Map => {
                    let len = self.below(4) as usize;
                    OptionValue::Map((0..len).map(|_| (self.scalar(), self.scalar())).collect())
                }
                OptionType::Unit => OptionValue::Null,
                OptionType::Simple => OptionValue::Simple(json!({
                    "text": self.text(),
                    "n": self.next() as i64,
                    "flags": [true, false, null],
                })),
            }
        }
    }

    #[test]
    fn property_round_trip_every_type() {
        let mut rng = Lcg::new(0x0B_15_0B_15);
        for option_type in OptionType::ALL {
            for _ in 0..64 {
                let value = rng.value(option_type);
                let mut option = WireOption::from_value(
                    option_type,
                    rng.text(),
                    rng.text(),
                    value,
                )
                .unwrap_or_else(|err| panic!("{option_type}: {err}"));
                if rng.next() & 1 == 1 {
                    option.min = Some(rng.finite_f64());
                    option.max = Some(rng.finite_f64());
                    option.step = Some(rng.finite_f64());
                }
                for _ in 0..rng.below(3) {
                    let name = rng.flag_name();
                    let value = rng.text();
                    option = option.with_flag(name, value);
                }
                round_trip(&option);
            }
        }
    }

    #[test]
    fn property_batch_round_trip() {
        let mut rng = Lcg::new(0xC0_FF_EE);
        for _ in 0..8 {
            let len = rng.below(12) as usize;
            let options = (0..len)
                .map(|_| {
                    let option_type = OptionType::ALL[rng.below(28) as usize];
                    WireOption::from_value(
                        option_type,
                        rng.text(),
                        rng.text(),
                        rng.value(option_type),
                    )
                    .unwrap()
                })
                .collect::<Vec<_>>();
            let document = encode_batch(&options).unwrap();
            let batch = decode_batch(&document).unwrap();
            assert_eq!(batch.options, options);
            assert!(batch.errors.is_empty());
        }
    }
}
