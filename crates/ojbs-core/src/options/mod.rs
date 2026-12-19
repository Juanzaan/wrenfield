//! Lunar's option type system, modelled from `research/69-lunar-option-type-system.md`.
//!
//! Three layers, kept apart on purpose:
//!
//! - [`FactoryMethod`] / [`OptionType`] describe *what an option is*: the 42
//!   `OptionFactory.methodN` entry points and the 28 runtime kinds they collapse to.
//! - [`OptionValue`] is the *value*: a typed, JSON-shaped enum that mirrors what
//!   `mods.json` carries for each kind. It keeps number width, string, bool, array and
//!   ordered object, and adds typed payloads ([`ColorValue`], [`KeyCombo`], ...) on top.
//! - [`ConstOptionSpec`] is the *registry row*: static, `const`-constructible metadata
//!   (factory, default text, range, choices) suitable for a `static` table.
//!
//! Persistence follows `AbstractOption#method1`: a key is the option id, the value is
//! written only when it differs from the default, and children (chroma, chroma speed,
//! chroma type, volume, keybind modifiers, ...) are written as flat siblings of
//! `"value"`. [`option_to_persisted`](registry::option_to_persisted) applies that rule;
//! plain `serde` serialization writes the always-loadable full form.
//!
//! Numeric input accepts both JSON numbers and Lunar's numeric strings (`"3.0"`,
//! `"-6000"`, `"1,4"`); output is always a JSON number. Booleans accept the lenient
//! `"true"` / `"1"` / `"on"` forms the stock profiles contain. Colour input accepts a
//! number, a `#AARRGGBB` / `#RRGGBB` / `0x...` / decimal string, the flat object form and
//! the legacy nested-chroma object. Malformed input is an error, never a guess.

pub mod color;
pub mod factory;
pub mod keybind;
pub mod registry;
pub mod spec;
pub mod tree;
pub mod validate;
pub mod value;
pub mod wire;

pub use color::{ChromaType, ColorValue};
pub use factory::{FactoryMethod, NumberKind, OptionType};
pub use keybind::{KeyCombo, KeyModifiers};
pub use registry::{
    option_from_spec, option_to_persisted, option_to_string, registry_option, registry_options,
    RegistryOption,
};
pub use spec::{from_legacy_pairs, infer_factory, ConstOptionSpec};
pub use tree::{ExpansionState, OptionNode, OptionTree, ParentHint, TreeError, UiRow};
pub use validate::{
    check_enum_membership, clamp_f64, clamp_i64, normalize_color, parse_keybind, validate_value,
    validate_value_for_spec,
};
pub use value::{OptionError, OptionValue, SoundValue, TriState};
pub use wire::{
    decode_batch, encode_batch, LineError, WireBatch, WireError, WireOption, MAX_DOC_BYTES,
    MAX_LINE_BYTES, MAX_OPTIONS, WIRE_VERSION,
};
