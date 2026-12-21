//! Lunar HUD element defaults, read from the checked-in research table.
//!
//! `research/data/lunar-hud-defaults.json` (documented by `research/117`) is the
//! single source for Lunar's HUD constructor defaults: enabled state, anchor,
//! offsets, scale and panel style. The table is embedded at build time so the
//! overlay binary carries the same values the tests check, and every mapped
//! module resolves its defaults from it instead of a hand-copied literal.
//!
//! Rows are only mapped when we port the exact Lunar element ([`LUNAR_TWINS`]).
//! Ours-only modules stay out of the table and keep their own layout with
//! `enabled: false`, so a Lunar default can never turn one on.

use std::collections::BTreeMap;
use std::sync::OnceLock;

use ojbs_core::{Anchor, ModuleConfig};
use serde_json::Value;

use crate::hud::{set_lunar_anchor, LunarAnchor};
use crate::hud_style::{
    HudStyle, DEFAULT_BACKGROUND, DEFAULT_BORDER, DEFAULT_ROUNDED, DEFAULT_SHADOW,
};

/// The checked-in Lunar HUD defaults table (`research/117`).
pub const LUNAR_HUD_DEFAULTS_JSON: &str =
    include_str!("../../../research/data/lunar-hud-defaults.json");

/// Our HUD module id -> the Lunar HUD element row it ports.
///
/// Core rows follow `ojbs-core`'s own mapping (`modules.rs`, `LUNAR_HUD_ROWS`);
/// HUD-only rows are listed only when they port an exact Lunar element. Ids that
/// are ours-only stay out and keep their documented layout, disabled.
pub const LUNAR_TWINS: &[(&str, &str)] = &[
    ("clock", "CLOCK"),
    ("cps", "CPS"),
    ("keystrokes", "KEYSTROKES"),
    ("coordinates", "COORDINATES"),
    ("direction", "DIRECTION_HUD"),
    ("fps", "FPS"),
    ("ping", "PING_HUD"),
    ("armor-status", "class:ArmorStatusHud"),
    ("potion-effects", "class:Potioneffects4"),
    ("saturation", "SATURATION_HUD_CHILD"),
    ("potion-counter", "POTION_COUNTER"),
    ("day-counter", "DAY_COUNTER"),
    ("server-address", "SERVER_ADDRESS"),
    ("memory", "MEMORY"),
    ("playtime", "PLAYTIME"),
    ("reach", "REACH_DISPLAY"),
    ("scoreboard", "SCOREBOARD"),
    ("item_counter", "ITEM_COUNTER"),
    ("item-tracker", "ITEM_TRACKER"),
];

/// One Lunar HUD element's constructor defaults.
///
/// `None` means the artifact did not declare the value; `research/117` keeps
/// those `null` rather than guessing. Consumers fill them from the framework
/// defaults documented in `research/117` §4.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct LunarElementDefault {
    pub enabled: Option<bool>,
    pub anchor: Option<LunarAnchor>,
    /// Raw Lunar GUI units; integral for every HUD row mapped here.
    pub dx: Option<f64>,
    pub dy: Option<f64>,
    pub scale: Option<f32>,
    pub background: Option<bool>,
    pub border: Option<bool>,
    pub shadow: Option<bool>,
    pub rounded: Option<bool>,
    pub chroma: Option<bool>,
}

impl LunarElementDefault {
    /// Lunar anchor, or our default corner when the row is unknown.
    pub fn anchor_or_default(&self) -> LunarAnchor {
        self.anchor.unwrap_or_default()
    }

    /// Inward offsets as the config stores them.
    pub fn offsets_or_default(&self) -> (i32, i32) {
        (
            self.dx.unwrap_or(0.0).round() as i32,
            self.dy.unwrap_or(0.0).round() as i32,
        )
    }

    /// Lunar's merge rule: an element never turns itself on without a value.
    pub fn enabled_or_default(&self) -> bool {
        self.enabled.unwrap_or(false)
    }

    /// Panel look from the row, with the missing values filled from the
    /// framework defaults (`research/117` §4) over the `research/112` tokens.
    pub fn style(&self) -> HudStyle {
        HudStyle {
            background: self.background.unwrap_or(DEFAULT_BACKGROUND),
            border: self.border.unwrap_or(DEFAULT_BORDER),
            shadow: self.shadow.unwrap_or(DEFAULT_SHADOW),
            rounded: self.rounded.unwrap_or(DEFAULT_ROUNDED),
            ..HudStyle::LUNAR_DEFAULT
        }
    }

    /// A config row carrying every default this Lunar row declares.
    pub fn module_config(&self) -> ModuleConfig {
        let mut m = ModuleConfig {
            enabled: self.enabled_or_default(),
            keybind: String::new(),
            anchor: Anchor::TopLeft,
            dx: 0,
            dy: 0,
            options: BTreeMap::new(),
        };
        set_lunar_anchor(&mut m, self.anchor_or_default());
        let (dx, dy) = self.offsets_or_default();
        m.dx = dx;
        m.dy = dy;
        if let Some(scale) = self.scale {
            m.options.insert("scale".into(), Value::from(scale as f64));
        }
        for (key, value) in [
            ("background", self.background),
            ("border", self.border),
            ("textShadow", self.shadow),
            ("roundedCorners", self.rounded),
        ] {
            if let Some(value) = value {
                m.options.insert(key.into(), Value::Bool(value));
            }
        }
        m
    }
}

fn parse_default(default: &Value) -> LunarElementDefault {
    let boolean = |key: &str| default.get(key).and_then(Value::as_bool);
    let number = |key: &str| {
        default
            .get(key)
            .and_then(Value::as_f64)
            .filter(|v| v.is_finite())
    };
    LunarElementDefault {
        enabled: boolean("enabled"),
        anchor: default
            .get("anchor")
            .and_then(Value::as_str)
            .and_then(LunarAnchor::from_id),
        dx: number("dx"),
        dy: number("dy"),
        scale: number("scale").map(|v| v as f32),
        background: boolean("background"),
        border: boolean("border"),
        shadow: boolean("textShadow"),
        rounded: boolean("rounded"),
        chroma: boolean("chroma"),
    }
}

fn table() -> &'static BTreeMap<String, LunarElementDefault> {
    static TABLE: OnceLock<BTreeMap<String, LunarElementDefault>> = OnceLock::new();
    TABLE.get_or_init(|| {
        let root: Value = serde_json::from_str(LUNAR_HUD_DEFAULTS_JSON)
            .expect("the embedded Lunar HUD defaults parse");
        root.get("elements")
            .and_then(Value::as_array)
            .expect("the Lunar HUD defaults carry an elements array")
            .iter()
            .filter_map(|element| {
                let id = element.get("id")?.as_str()?;
                let default = element.get("default")?;
                Some((id.to_string(), parse_default(default)))
            })
            .collect()
    })
}

/// One Lunar element by its table id (`CLOCK`, `class:ArmorStatusHud`, ...).
pub fn element(id: &str) -> Option<LunarElementDefault> {
    table().get(id).copied()
}

fn categories() -> &'static BTreeMap<String, String> {
    static CATEGORIES: OnceLock<BTreeMap<String, String>> = OnceLock::new();
    CATEGORIES.get_or_init(|| {
        let root: Value = serde_json::from_str(LUNAR_HUD_DEFAULTS_JSON)
            .expect("the embedded Lunar HUD defaults parse");
        root.get("elements")
            .and_then(Value::as_array)
            .expect("the Lunar HUD defaults carry an elements array")
            .iter()
            .filter_map(|element| {
                let id = element.get("id")?.as_str()?;
                let category = element.get("category")?.as_str()?;
                Some((id.to_string(), category.to_string()))
            })
            .collect()
    })
}

/// Lunar's category for an element id, as the defaults table files it
/// (`armorstatus`, `combat`, `hud`, `misc`, `render`, `skyblock`, ...).
pub fn category(id: &str) -> Option<&'static str> {
    categories().get(id).map(String::as_str)
}

/// The Lunar element id our module ports, when it has one.
pub fn twin(id: &str) -> Option<&'static str> {
    LUNAR_TWINS
        .iter()
        .find(|(ours, _)| *ours == id)
        .map(|(_, lunar)| *lunar)
}

/// The Lunar defaults for one of our module ids, when it has a twin.
pub fn defaults_for(id: &str) -> Option<LunarElementDefault> {
    twin(id).and_then(element)
}

/// A full default config row for one of our module ids, when it has a twin.
pub fn module_config(id: &str) -> Option<ModuleConfig> {
    defaults_for(id).map(|d| d.module_config())
}

/// The module-specific option defaults Lunar declares for an element
/// (`default.options[].default`), keyed by option name.
///
/// Options the framework or the HUD editor names explicitly (`enabled`, `scale`,
/// `background`, ...) are included here too; callers that carry them as named
/// fields filter them out.
pub fn option_defaults(id: &str) -> BTreeMap<String, Value> {
    option_table().get(id).cloned().unwrap_or_default()
}

fn option_table() -> &'static BTreeMap<String, BTreeMap<String, Value>> {
    static OPTIONS: OnceLock<BTreeMap<String, BTreeMap<String, Value>>> = OnceLock::new();
    OPTIONS.get_or_init(|| {
        let root: Value = serde_json::from_str(LUNAR_HUD_DEFAULTS_JSON)
            .expect("the embedded Lunar HUD defaults parse");
        root.get("elements")
            .and_then(Value::as_array)
            .expect("the Lunar HUD defaults carry an elements array")
            .iter()
            .filter_map(|element| {
                let id = element.get("id")?.as_str()?;
                let options = element
                    .get("default")?
                    .get("options")
                    .and_then(Value::as_array)
                    .map(|options| {
                        options
                            .iter()
                            .filter_map(|option| {
                                let name = option.get("name")?.as_str()?;
                                let default = option.get("default")?;
                                if default.is_null() {
                                    return None;
                                }
                                Some((name.to_string(), default.clone()))
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                Some((id.to_string(), options))
            })
            .collect()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hud::{element_scale, lunar_anchor};
    use crate::hud_extras::extra_def;
    use crate::hud_modules::extended_registry;
    use ojbs_core::Config;

    /// Core rows that deliberately keep the sparse HUD profile against the
    /// element's own constructor default; mirrors `ojbs-core`'s
    /// `SPARSE_PROFILE_OVERRIDES`.
    const CORE_ENABLED_OVERRIDES: &[(&str, bool)] = &[("ping", false), ("saturation", true)];

    #[test]
    fn every_twin_resolves_to_a_complete_json_row() {
        let registry = extended_registry();
        let mut seen = std::collections::HashSet::new();
        for (id, lunar_id) in LUNAR_TWINS {
            assert!(seen.insert(*id), "{id} is mapped once");
            assert!(
                registry.get(id).is_some() || crate::hud_render::native_kind(id).is_some(),
                "{id} is drawn by a HUD path"
            );
            assert_eq!(twin(id), Some(*lunar_id));
            let d = element(lunar_id)
                .unwrap_or_else(|| panic!("{lunar_id} is missing from the JSON"));
            assert!(d.anchor.is_some(), "{lunar_id} has a parsed anchor");
            assert!(d.dx.is_some() && d.dy.is_some(), "{lunar_id} has offsets");
            assert_eq!(d.scale, Some(1.0), "{lunar_id} scale is Lunar's 1.0");
        }
        // A HUD-only row that claims a twin must be in the mapping, and vice versa.
        for def in crate::hud_extras::EXTRAS {
            assert_eq!(
                def.twin.is_some(),
                twin(def.id).is_some(),
                "{} twin mapping is in sync",
                def.id
            );
        }
    }

    #[test]
    fn embedded_table_matches_the_checked_in_json() {        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../research/data/lunar-hud-defaults.json");
        let Ok(on_disk) = std::fs::read_to_string(&path) else {
            eprintln!("skip: {} is not present", path.display());
            return;
        };
        assert_eq!(
            on_disk, LUNAR_HUD_DEFAULTS_JSON,
            "the embedded table is the checked-in artifact"
        );
    }

    #[test]
    fn categories_come_from_the_checked_in_table() {
        assert_eq!(category("FPS"), Some("hud"));
        assert_eq!(category("NOT_A_REAL_ELEMENT"), None);
        assert_eq!(category("COMBO"), Some("combat"));
        assert_eq!(category("class:ArmorStatusHud"), Some("armorstatus"));
        assert_eq!(category("SKYBLOCK_SPEED_HUD"), Some("skyblock"));
        // Every element id in the table has a category.
        let root: Value = serde_json::from_str(LUNAR_HUD_DEFAULTS_JSON).unwrap();
        for element in root.get("elements").and_then(Value::as_array).unwrap() {
            let id = element.get("id").and_then(Value::as_str).unwrap();
            assert!(category(id).is_some(), "{id} has no category");
        }
    }

    #[test]
    fn every_mapped_module_takes_its_defaults_from_the_json() {
        let cfg = Config::new();
        let mut checked = 0usize;
        for (id, lunar_id) in LUNAR_TWINS {
            let d = element(lunar_id).unwrap_or_else(|| panic!("{lunar_id} row"));
            for (field, raw) in [("dx", d.dx), ("dy", d.dy)] {
                if let Some(raw) = raw {
                    assert_eq!(raw.fract(), 0.0, "{lunar_id} {field} is integral");
                }
            }

            if let Some(def) = extra_def(id) {
                // HUD-only row: this crate owns every default, so all of them
                // must come from the JSON row.
                let m = def.module_config();
                assert_eq!(lunar_anchor(&m), d.anchor_or_default(), "{id} anchor");
                assert_eq!((m.dx, m.dy), d.offsets_or_default(), "{id} offsets");
                assert_eq!(m.enabled, d.enabled_or_default(), "{id} enabled");
                assert_eq!(
                    element_scale(1.0, &m),
                    d.scale.unwrap_or(1.0),
                    "{id} scale"
                );
                let style = HudStyle::from_module_for(id, &m);
                assert_eq!(
                    style.background,
                    d.background.unwrap_or(DEFAULT_BACKGROUND),
                    "{id} background"
                );
                assert_eq!(
                    style.border,
                    d.border.unwrap_or(DEFAULT_BORDER),
                    "{id} border"
                );
                assert_eq!(
                    style.shadow,
                    d.shadow.unwrap_or(DEFAULT_SHADOW),
                    "{id} shadow"
                );
                assert_eq!(
                    style.rounded,
                    d.rounded.unwrap_or(DEFAULT_ROUNDED),
                    "{id} rounded"
                );
            } else {
                // Core row: `ojbs-core` owns the config row; the JSON is the
                // outside reference it is checked against there too. Here we
                // verify the overlay resolves the same values and that the
                // style fallback reads the JSON when the row has no option.
                let m = cfg.module(id).unwrap_or_else(|| panic!("{id} core row"));
                assert_eq!(
                    LunarAnchor::from_anchor(m.anchor),
                    LunarAnchor::from_anchor(ojbs_core::lunar_import::translate_anchor(
                        d.anchor_or_default().id()
                    )),
                    "{id} anchor"
                );
                assert_eq!((m.dx, m.dy), d.offsets_or_default(), "{id} offsets");
                if let Some(enabled) = d.enabled {
                    let expected = CORE_ENABLED_OVERRIDES
                        .iter()
                        .find(|(row, _)| *row == *id)
                        .map(|(_, value)| *value)
                        .unwrap_or(enabled);
                    assert_eq!(m.enabled, expected, "{id} enabled");
                }
                assert_eq!(
                    element_scale(cfg.hud.scale, m),
                    d.scale.unwrap_or(1.0),
                    "{id} scale"
                );
                let style = HudStyle::from_module_for(id, m);
                for (key, from_json, actual) in [
                    ("background", d.background, style.background),
                    ("border", d.border, style.border),
                    ("textShadow", d.shadow, style.shadow),
                    ("roundedCorners", d.rounded, style.rounded),
                ] {
                    match m.option_bool(key) {
                        Some(configured) => {
                            assert_eq!(actual, configured, "{id} {key} keeps the row value")
                        }
                        None => {
                            if let Some(value) = from_json {
                                assert_eq!(actual, value, "{id} {key} falls back to the JSON");
                            }
                        }
                    }
                }
            }
            checked += 1;
        }
        assert_eq!(checked, LUNAR_TWINS.len());
        eprintln!("Lunar HUD defaults: {checked} mapped modules checked");
    }

    #[test]
    fn modules_without_a_lunar_twin_stay_off() {
        let cfg = Config::new();
        let registry = extended_registry();
        let mut unmapped = 0usize;
        for id in registry.ids() {
            if twin(id).is_some() {
                continue;
            }
            unmapped += 1;
            let enabled = crate::hud_extras::module_config(&cfg, id)
                .map(|m| m.enabled)
                .unwrap_or(false);
            assert!(!enabled, "{id} has no Lunar twin and must stay off");
        }
        assert!(unmapped > 0, "some modules are ours-only");
    }
}
