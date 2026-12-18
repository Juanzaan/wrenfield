//! The 42 `OptionFactory` entry points and the 28 runtime kinds they produce.
//!
//! `OptionFactory` has `method1` through `method42`; the overload families collapse to
//! one semantic kind (four list builders, three set builders, ...). The numeric
//! primitives stay separate because their ranges and widths differ: six variants plus
//! the twenty-two non-numeric kinds is the 28 the research doc counts.

use std::fmt;

use serde::de::Error as _;
use serde::ser::Serializer;
use serde::{Deserialize, Deserializer, Serialize};

/// One `OptionFactory.methodN` entry point, in source order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum FactoryMethod {
    Method1,
    Method2,
    Method3,
    Method4,
    Method5,
    Method6,
    Method7,
    Method8,
    Method9,
    Method10,
    Method11,
    Method12,
    Method13,
    Method14,
    Method15,
    Method16,
    Method17,
    Method18,
    Method19,
    Method20,
    Method21,
    Method22,
    Method23,
    Method24,
    Method25,
    Method26,
    Method27,
    Method28,
    Method29,
    Method30,
    Method31,
    Method32,
    Method33,
    Method34,
    Method35,
    Method36,
    Method37,
    Method38,
    Method39,
    Method40,
    Method41,
    Method42,
}

impl FactoryMethod {
    /// Every method, in source order.
    pub const ALL: [FactoryMethod; 42] = [
        FactoryMethod::Method1,
        FactoryMethod::Method2,
        FactoryMethod::Method3,
        FactoryMethod::Method4,
        FactoryMethod::Method5,
        FactoryMethod::Method6,
        FactoryMethod::Method7,
        FactoryMethod::Method8,
        FactoryMethod::Method9,
        FactoryMethod::Method10,
        FactoryMethod::Method11,
        FactoryMethod::Method12,
        FactoryMethod::Method13,
        FactoryMethod::Method14,
        FactoryMethod::Method15,
        FactoryMethod::Method16,
        FactoryMethod::Method17,
        FactoryMethod::Method18,
        FactoryMethod::Method19,
        FactoryMethod::Method20,
        FactoryMethod::Method21,
        FactoryMethod::Method22,
        FactoryMethod::Method23,
        FactoryMethod::Method24,
        FactoryMethod::Method25,
        FactoryMethod::Method26,
        FactoryMethod::Method27,
        FactoryMethod::Method28,
        FactoryMethod::Method29,
        FactoryMethod::Method30,
        FactoryMethod::Method31,
        FactoryMethod::Method32,
        FactoryMethod::Method33,
        FactoryMethod::Method34,
        FactoryMethod::Method35,
        FactoryMethod::Method36,
        FactoryMethod::Method37,
        FactoryMethod::Method38,
        FactoryMethod::Method39,
        FactoryMethod::Method40,
        FactoryMethod::Method41,
        FactoryMethod::Method42,
    ];

    /// 1-based number as written in the source (`OptionFactory.method7` -> 7).
    pub const fn number(self) -> u8 {
        self as u8 + 1
    }

    /// Inverse of [`FactoryMethod::number`]; `None` outside 1..=42.
    pub const fn from_number(number: u8) -> Option<Self> {
        if number == 0 || number > 42 {
            return None;
        }
        Some(FactoryMethod::ALL[(number - 1) as usize])
    }

    /// The semantic kind this factory produces before call-site configuration.
    pub const fn option_type(self) -> OptionType {
        OptionType::from_factory(self)
    }
}

impl fmt::Display for FactoryMethod {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "method{}", self.number())
    }
}

impl Serialize for FactoryMethod {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for FactoryMethod {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        let number = text
            .trim()
            .strip_prefix("method")
            .and_then(|rest| rest.parse::<u8>().ok())
            .and_then(FactoryMethod::from_number)
            .ok_or_else(|| D::Error::custom(format!("not an OptionFactory method: {text:?}")))?;
        Ok(number)
    }
}

/// Primitive payload of a numeric option.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NumberKind {
    Byte,
    Short,
    Int,
    Long,
    Float,
    Double,
}

impl NumberKind {
    /// True for the two fractional primitives, where `step` matters.
    pub const fn is_fractional(self) -> bool {
        matches!(self, NumberKind::Float | NumberKind::Double)
    }

    /// The Java primitive name, as the catalog spells it.
    pub const fn as_str(self) -> &'static str {
        match self {
            NumberKind::Byte => "byte",
            NumberKind::Short => "short",
            NumberKind::Int => "int",
            NumberKind::Long => "long",
            NumberKind::Float => "float",
            NumberKind::Double => "double",
        }
    }
}

/// The 28 semantic kinds: six numeric primitives plus 22 non-numeric kinds.
///
/// This is a tag, not a value: ranges, choices and capability flags belong to the
/// registry spec ([`super::ConstOptionSpec`]), while the data belongs to
/// [`super::OptionValue`]. Keeping the tag payload-free makes it `const`-constructible
/// in a `static` table and `Copy` through every menu path.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum OptionType {
    /// method1
    Double,
    /// method2
    Float,
    /// method3
    Long,
    /// method4
    Int,
    /// method5
    Short,
    /// method6
    Byte,
    /// method7
    Toggle,
    /// method8
    Color,
    /// method9 / method10
    Enum,
    /// method11
    TriState,
    /// method12
    Text,
    /// method13
    Sound,
    /// method14
    Button,
    /// method15
    Label,
    /// method16
    AutoTextHotkey,
    /// method17
    Keybind,
    /// method18
    ModifierKeybind,
    /// method19
    DynamicDropdown,
    /// method20 / method21 / method22
    MultiNumber,
    /// method23 / method24
    Dropdown,
    /// method25 / method26
    NamedDropdown,
    /// method27
    MultiSelect,
    /// method28
    ItemSelect,
    /// method29 / method30 / method31 / method32
    List,
    /// method33 / method34 / method35
    Set,
    /// method36 / method37 / method38
    Map,
    /// method39
    Unit,
    /// method40 / method41 / method42
    Simple,
}

impl OptionType {
    /// All 28 kinds, numeric primitives first.
    pub const ALL: [OptionType; 28] = [
        OptionType::Double,
        OptionType::Float,
        OptionType::Long,
        OptionType::Int,
        OptionType::Short,
        OptionType::Byte,
        OptionType::Toggle,
        OptionType::Color,
        OptionType::Enum,
        OptionType::TriState,
        OptionType::Text,
        OptionType::Sound,
        OptionType::Button,
        OptionType::Label,
        OptionType::AutoTextHotkey,
        OptionType::Keybind,
        OptionType::ModifierKeybind,
        OptionType::DynamicDropdown,
        OptionType::MultiNumber,
        OptionType::Dropdown,
        OptionType::NamedDropdown,
        OptionType::MultiSelect,
        OptionType::ItemSelect,
        OptionType::List,
        OptionType::Set,
        OptionType::Map,
        OptionType::Unit,
        OptionType::Simple,
    ];

    /// Semantic kind of a bare factory call, before call-site configuration.
    pub const fn from_factory(method: FactoryMethod) -> Self {
        match method {
            FactoryMethod::Method1 => OptionType::Double,
            FactoryMethod::Method2 => OptionType::Float,
            FactoryMethod::Method3 => OptionType::Long,
            FactoryMethod::Method4 => OptionType::Int,
            FactoryMethod::Method5 => OptionType::Short,
            FactoryMethod::Method6 => OptionType::Byte,
            FactoryMethod::Method7 => OptionType::Toggle,
            FactoryMethod::Method8 => OptionType::Color,
            FactoryMethod::Method9 | FactoryMethod::Method10 => OptionType::Enum,
            FactoryMethod::Method11 => OptionType::TriState,
            FactoryMethod::Method12 => OptionType::Text,
            FactoryMethod::Method13 => OptionType::Sound,
            FactoryMethod::Method14 => OptionType::Button,
            FactoryMethod::Method15 => OptionType::Label,
            FactoryMethod::Method16 => OptionType::AutoTextHotkey,
            FactoryMethod::Method17 => OptionType::Keybind,
            FactoryMethod::Method18 => OptionType::ModifierKeybind,
            FactoryMethod::Method19 => OptionType::DynamicDropdown,
            FactoryMethod::Method20 | FactoryMethod::Method21 | FactoryMethod::Method22 => {
                OptionType::MultiNumber
            }
            FactoryMethod::Method23 | FactoryMethod::Method24 => OptionType::Dropdown,
            FactoryMethod::Method25 | FactoryMethod::Method26 => OptionType::NamedDropdown,
            FactoryMethod::Method27 => OptionType::MultiSelect,
            FactoryMethod::Method28 => OptionType::ItemSelect,
            FactoryMethod::Method29
            | FactoryMethod::Method30
            | FactoryMethod::Method31
            | FactoryMethod::Method32 => OptionType::List,
            FactoryMethod::Method33 | FactoryMethod::Method34 | FactoryMethod::Method35 => {
                OptionType::Set
            }
            FactoryMethod::Method36 | FactoryMethod::Method37 | FactoryMethod::Method38 => {
                OptionType::Map
            }
            FactoryMethod::Method39 => OptionType::Unit,
            FactoryMethod::Method40 | FactoryMethod::Method41 | FactoryMethod::Method42 => {
                OptionType::Simple
            }
        }
    }

    /// The numeric primitive this kind carries, if any.
    pub const fn number_kind(self) -> Option<NumberKind> {
        match self {
            OptionType::Double => Some(NumberKind::Double),
            OptionType::Float => Some(NumberKind::Float),
            OptionType::Long => Some(NumberKind::Long),
            OptionType::Int => Some(NumberKind::Int),
            OptionType::Short => Some(NumberKind::Short),
            OptionType::Byte => Some(NumberKind::Byte),
            _ => None,
        }
    }

    /// True for the six numeric primitives.
    pub const fn is_numeric(self) -> bool {
        self.number_kind().is_some()
    }

    /// True for kinds that are never written to `mods.json` (codec null).
    pub const fn is_display_only(self) -> bool {
        matches!(self, OptionType::Button | OptionType::Label | OptionType::Unit)
    }

    /// True when the persisted value is a scalar the `{ "value": ... }` wrapper
    /// can be unwrapped for (everything except the collection, colour, sound and
    /// keybind kinds that read the wrapper themselves).
    pub const fn takes_bare_value_wrapper(self) -> bool {
        !matches!(
            self,
            OptionType::Color
                | OptionType::Sound
                | OptionType::ModifierKeybind
                | OptionType::Keybind
                | OptionType::Map
                | OptionType::Simple
                | OptionType::Button
                | OptionType::Label
                | OptionType::Unit
        )
    }

    /// Every factory method that produces this kind, in source order.
    pub fn factory_methods(self) -> Vec<FactoryMethod> {
        FactoryMethod::ALL
            .iter()
            .copied()
            .filter(|method| method.option_type() == self)
            .collect()
    }

    /// The kind's lowercase name, matching its serde form.
    pub const fn as_str(self) -> &'static str {
        match self {
            OptionType::Double => "double",
            OptionType::Float => "float",
            OptionType::Long => "long",
            OptionType::Int => "int",
            OptionType::Short => "short",
            OptionType::Byte => "byte",
            OptionType::Toggle => "toggle",
            OptionType::Color => "color",
            OptionType::Enum => "enum",
            OptionType::TriState => "triState",
            OptionType::Text => "text",
            OptionType::Sound => "sound",
            OptionType::Button => "button",
            OptionType::Label => "label",
            OptionType::AutoTextHotkey => "autoTextHotkey",
            OptionType::Keybind => "keybind",
            OptionType::ModifierKeybind => "modifierKeybind",
            OptionType::DynamicDropdown => "dynamicDropdown",
            OptionType::MultiNumber => "multiNumber",
            OptionType::Dropdown => "dropdown",
            OptionType::NamedDropdown => "namedDropdown",
            OptionType::MultiSelect => "multiSelect",
            OptionType::ItemSelect => "itemSelect",
            OptionType::List => "list",
            OptionType::Set => "set",
            OptionType::Map => "map",
            OptionType::Unit => "unit",
            OptionType::Simple => "simple",
        }
    }
}

impl fmt::Display for OptionType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn factory_numbers_round_trip() {
        assert_eq!(FactoryMethod::ALL.len(), 42);
        for (index, method) in FactoryMethod::ALL.iter().copied().enumerate() {
            let number = (index + 1) as u8;
            assert_eq!(method.number(), number, "{method}");
            assert_eq!(FactoryMethod::from_number(number), Some(method));
            assert_eq!(method.to_string(), format!("method{number}"));
        }
        assert_eq!(FactoryMethod::from_number(0), None);
        assert_eq!(FactoryMethod::from_number(43), None);
    }

    #[test]
    fn every_factory_has_exactly_one_kind() {
        let kinds: HashSet<OptionType> = FactoryMethod::ALL
            .iter()
            .map(|method| method.option_type())
            .collect();
        assert_eq!(kinds.len(), 28, "42 methods collapse to 28 runtime kinds");
        for kind in OptionType::ALL {
            assert!(kinds.contains(&kind), "{kind} is unreachable from a factory");
            assert!(!kind.factory_methods().is_empty(), "{kind} has no factory");
        }
    }

    #[test]
    fn overload_families_share_a_kind() {
        for methods in [
            &[FactoryMethod::Method9, FactoryMethod::Method10][..],
            &[FactoryMethod::Method20, FactoryMethod::Method21, FactoryMethod::Method22][..],
            &[FactoryMethod::Method23, FactoryMethod::Method24][..],
            &[FactoryMethod::Method25, FactoryMethod::Method26][..],
            &[
                FactoryMethod::Method29,
                FactoryMethod::Method30,
                FactoryMethod::Method31,
                FactoryMethod::Method32,
            ][..],
            &[FactoryMethod::Method33, FactoryMethod::Method34, FactoryMethod::Method35][..],
            &[FactoryMethod::Method36, FactoryMethod::Method37, FactoryMethod::Method38][..],
            &[FactoryMethod::Method40, FactoryMethod::Method41, FactoryMethod::Method42][..],
        ] {
            let kind = methods[0].option_type();
            for method in methods {
                assert_eq!(method.option_type(), kind, "{method}");
            }
        }
    }

    #[test]
    fn numeric_kinds_are_the_first_six_methods() {
        let expected = [
            (FactoryMethod::Method1, NumberKind::Double),
            (FactoryMethod::Method2, NumberKind::Float),
            (FactoryMethod::Method3, NumberKind::Long),
            (FactoryMethod::Method4, NumberKind::Int),
            (FactoryMethod::Method5, NumberKind::Short),
            (FactoryMethod::Method6, NumberKind::Byte),
        ];
        for (method, number) in expected {
            assert_eq!(method.option_type().number_kind(), Some(number));
            assert!(method.option_type().is_numeric());
        }
        assert_eq!(FactoryMethod::Method7.option_type().number_kind(), None);
        assert!(NumberKind::Float.is_fractional());
        assert!(!NumberKind::Int.is_fractional());
        assert_eq!(NumberKind::Byte.as_str(), "byte");
    }

    #[test]
    fn display_only_kinds_are_never_persisted() {
        for kind in OptionType::ALL {
            let display_only = kind.is_display_only();
            assert_eq!(
                display_only,
                matches!(kind, OptionType::Button | OptionType::Label | OptionType::Unit)
            );
        }
        assert!(OptionType::Button.is_display_only());
        assert!(OptionType::Label.is_display_only());
        assert!(OptionType::Unit.is_display_only());
        assert!(!OptionType::Text.is_display_only());
    }

    #[test]
    fn factory_method_serde_round_trips() {
        for method in FactoryMethod::ALL {
            let json = serde_json::to_string(&method).unwrap();
            assert_eq!(json, format!("\"method{}\"", method.number()));
            let back: FactoryMethod = serde_json::from_str(&json).unwrap();
            assert_eq!(back, method);
        }
        assert!(serde_json::from_str::<FactoryMethod>("\"method43\"").is_err());
        assert!(serde_json::from_str::<FactoryMethod>("\"method0\"").is_err());
        assert!(serde_json::from_str::<FactoryMethod>("\"nope\"").is_err());
        assert!(serde_json::from_str::<FactoryMethod>("7").is_err());
    }

    #[test]
    fn option_type_serde_round_trips() {
        for kind in OptionType::ALL {
            let json = serde_json::to_string(&kind).unwrap();
            let back: OptionType = serde_json::from_str(&json).unwrap();
            assert_eq!(back, kind);
            assert_eq!(json, format!("\"{}\"", kind.as_str()));
        }
    }
}
