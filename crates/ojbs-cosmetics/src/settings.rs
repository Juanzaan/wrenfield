//! Cosmetics display settings: per-category show toggles, render modes,
//! general render switches and the per-item [`CosmeticSettings`] option bag.
//!
//! The per-item JSON round-trip deliberately fixes a bug in Lunar's
//! `CosmeticSettings.method2`: the original writes `showHatsOverHelmet: true`
//! (and the same for the armour overlays) when the value is **false**, and
//! removes the key when it is true, while `method1` defaults an absent key to
//! true. A disable -> enable round-trip therefore comes back enabled. Here
//! every field is written with its real value, and an absent key still parses
//! as the documented default (true for the overlay flags).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// `CosmeticRenderMode` ids from the wire (`everyone`, `self_only`, `friends`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RenderMode {
    #[default]
    Everyone,
    SelfOnly,
    Friends,
}

impl RenderMode {
    pub const ALL: [RenderMode; 3] = [Self::Everyone, Self::SelfOnly, Self::Friends];

    pub fn id(self) -> &'static str {
        match self {
            Self::Everyone => "everyone",
            Self::SelfOnly => "self_only",
            Self::Friends => "friends",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Everyone => "Everyone",
            Self::SelfOnly => "Self only",
            Self::Friends => "Friends",
        }
    }

    /// Tolerant id lookup (case and whitespace insensitive).
    pub fn from_id(id: &str) -> Option<Self> {
        let id = id.trim().to_ascii_lowercase();
        Self::ALL.into_iter().find(|mode| mode.id() == id)
    }
}

/// The render decision inputs for one cosmetic scope: the configured mode plus
/// who the rendered entity is.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct RenderFilter {
    pub mode: RenderMode,
    /// The entity is the local player.
    pub is_self: bool,
    /// The entity is on the friends list.
    pub is_friend: bool,
}

impl RenderFilter {
    /// True when the scope should render. A scope that is not present (feature
    /// disabled, unknown scope) never renders - fail closed.
    pub fn should_render(self, scope_present: bool) -> bool {
        if !scope_present {
            return false;
        }
        match self.mode {
            RenderMode::Everyone => true,
            RenderMode::SelfOnly => self.is_self,
            RenderMode::Friends => self.is_self || self.is_friend,
        }
    }
}

/// `GeneralSettings` render switches (`research/78` §7).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct GeneralSettings {
    pub render_cosmetic_particles: bool,
    pub render_sprays: bool,
    pub render_cloth_cloaks: bool,
    pub render_emotes: bool,
    pub render_emote_particles: bool,
    pub use_simple_emote_models: bool,
    pub show_cloak_on_elytra: bool,
    pub scale_hat_with_skin_layer: bool,
    pub cosmetic_render_mode: RenderMode,
    pub emote_render_mode: RenderMode,
    pub spray_render_mode: RenderMode,
    pub tab_logo: bool,
    pub tab_badge: bool,
    pub nametag_logo: bool,
    pub nametag_badge: bool,
    pub play_jams: bool,
    /// UI-only transparency, `0.0..=1.0`.
    pub ingame_ui_transparency: f32,
}

impl Default for GeneralSettings {
    fn default() -> Self {
        Self {
            render_cosmetic_particles: true,
            render_sprays: true,
            render_cloth_cloaks: true,
            render_emotes: true,
            render_emote_particles: true,
            use_simple_emote_models: true,
            show_cloak_on_elytra: true,
            scale_hat_with_skin_layer: true,
            cosmetic_render_mode: RenderMode::Everyone,
            emote_render_mode: RenderMode::Everyone,
            spray_render_mode: RenderMode::Everyone,
            tab_logo: true,
            tab_badge: true,
            nametag_logo: true,
            nametag_badge: true,
            play_jams: true,
            ingame_ui_transparency: 0.0,
        }
    }
}

impl GeneralSettings {
    /// Clamp the UI transparency into its valid range (non-finite -> 0).
    pub fn transparency(&self) -> f32 {
        if self.ingame_ui_transparency.is_finite() {
            self.ingame_ui_transparency.clamp(0.0, 1.0)
        } else {
            0.0
        }
    }

    /// The render filter for cosmetic layers.
    pub fn cosmetic_filter(&self, is_self: bool, is_friend: bool) -> RenderFilter {
        RenderFilter {
            mode: self.cosmetic_render_mode,
            is_self,
            is_friend,
        }
    }

    /// The render filter for emote layers.
    pub fn emote_filter(&self, is_self: bool, is_friend: bool) -> RenderFilter {
        RenderFilter {
            mode: self.emote_render_mode,
            is_self,
            is_friend,
        }
    }

    /// The render filter for spray layers.
    pub fn spray_filter(&self, is_self: bool, is_friend: bool) -> RenderFilter {
        RenderFilter {
            mode: self.spray_render_mode,
            is_self,
            is_friend,
        }
    }
}

/// The 27-node `CosmeticCategoryType` tree as `(category, parent)` pairs, in the
/// order the enum registers them. `wings` is the node; the catalogue alias
/// `dragon_wings` resolves to it.
pub const CATEGORY_TREE: [(&str, Option<&str>); 27] = [
    ("cloak", None),
    ("headwear", None),
    ("hat", Some("headwear")),
    ("bandanna", Some("headwear")),
    ("glasses", Some("headwear")),
    ("mask", Some("headwear")),
    ("pet", None),
    ("companion", None),
    ("bodywear_ui", None),
    ("backpack", Some("bodywear_ui")),
    ("bodywear", Some("bodywear_ui")),
    ("neckwear", Some("bodywear_ui")),
    ("wings", Some("bodywear_ui")),
    ("belts", Some("bodywear_ui")),
    ("shoes", Some("bodywear_ui")),
    ("wristwear", Some("backpack")),
    ("shields", Some("backpack")),
    ("auras", None),
    ("suits", None),
    ("item", None),
    ("sword", Some("item")),
    ("pickaxe", Some("item")),
    ("axe", Some("item")),
    ("shovel", Some("item")),
    ("hoe", Some("item")),
    ("hand", Some("item")),
    ("dev_cosmetics", None),
];

/// Catalogue alias normalisation for the category tree.
pub fn normalize_category(category: &str) -> String {
    let category = category.trim().to_ascii_lowercase();
    match category.as_str() {
        "dragon_wings" => "wings".to_string(),
        other => other.to_string(),
    }
}

/// Parent of a category in the show-toggle tree.
pub fn category_parent(category: &str) -> Option<&'static str> {
    let category = normalize_category(category);
    CATEGORY_TREE
        .iter()
        .find(|(name, _)| *name == category)
        .and_then(|(_, parent)| *parent)
}

/// Per-category `show<Category>` toggles. Absent means shown (default true), and
/// a child is only shown when every ancestor is shown too.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ShowToggles {
    values: BTreeMap<String, bool>,
}

/// How far the ancestor walk may go before giving up (the table is acyclic).
const SHOW_WALK_LIMIT: usize = 64;

impl ShowToggles {
    pub fn get(&self, category: &str) -> bool {
        self.values
            .get(&normalize_category(category))
            .copied()
            .unwrap_or(true)
    }

    /// Set one toggle; returns the previous value.
    pub fn set(&mut self, category: &str, shown: bool) -> bool {
        let category = normalize_category(category);
        self.values.insert(category, shown).unwrap_or(true)
    }

    /// Set every node of the tree to `shown`.
    pub fn set_all(&mut self, shown: bool) {
        for (category, _) in CATEGORY_TREE {
            self.values.insert(category.to_string(), shown);
        }
    }

    /// True when the category and every ancestor are shown.
    pub fn can_show(&self, category: &str) -> bool {
        let mut current = Some(normalize_category(category));
        let mut steps = 0;
        while let Some(category) = current {
            if !self.get(&category) {
                return false;
            }
            steps += 1;
            if steps > SHOW_WALK_LIMIT {
                return false;
            }
            current = category_parent(&category).map(str::to_string);
        }
        true
    }

    /// The option name Lunar gives this toggle: `show` + Capitalized category.
    pub fn option_name(category: &str) -> String {
        let category = normalize_category(category);
        let mut chars = category.chars();
        match chars.next() {
            Some(first) => format!("show{}{}", first.to_ascii_uppercase(), chars.as_str()),
            None => "show".to_string(),
        }
    }
}

/// Per-item options, stored in a cosmetic's `metadata` JSON.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct CosmeticSettings {
    pub cloth_cloak: bool,
    pub flip_shoulder: bool,
    pub hat_height_offset: f32,
    pub show_hats_over_helmet: bool,
    pub show_over_chestplate: bool,
    pub show_over_leggings: bool,
    pub show_over_boots: bool,
    pub show_hats_over_skinlayer: bool,
    /// Unknown options are preserved verbatim.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Default for CosmeticSettings {
    fn default() -> Self {
        Self {
            cloth_cloak: false,
            flip_shoulder: false,
            hat_height_offset: 0.0,
            show_hats_over_helmet: true,
            show_over_chestplate: true,
            show_over_leggings: true,
            show_over_boots: true,
            show_hats_over_skinlayer: true,
            extra: BTreeMap::new(),
        }
    }
}

impl CosmeticSettings {
    /// Non-finite height offsets become `0`, matching the source default.
    pub fn sanitized_offset(&self) -> f32 {
        if self.hat_height_offset.is_finite() {
            self.hat_height_offset
        } else {
            0.0
        }
    }

    /// Clamp the height offset into the item's exposed range (inclusive). A
    /// missing or inverted range leaves the value sanitized only.
    pub fn clamped_hat_height_offset(&self, range: Option<(f32, f32)>) -> f32 {
        let value = self.sanitized_offset();
        match range {
            Some((low, high)) if low.is_finite() && high.is_finite() && low <= high => {
                value.clamp(low, high)
            }
            _ => value,
        }
    }

    /// Parse from a metadata object. Absent overlay flags default to true.
    pub fn from_json_value(value: &serde_json::Value) -> Result<Self, serde_json::Error> {
        serde_json::from_value(value.clone())
    }

    /// Serialise to a metadata object. Every field is written explicitly with
    /// its real value - no inversion, no "remove when true" - so a
    /// disable/enable round-trip is stable.
    pub fn to_json_value(&self) -> serde_json::Value {
        let mut clean = self.clone();
        clean.hat_height_offset = self.sanitized_offset();
        serde_json::to_value(clean).unwrap_or(serde_json::Value::Null)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn category_tree_is_the_27_nodes_with_parents() {
        assert_eq!(CATEGORY_TREE.len(), 27);
        assert_eq!(category_parent("hat"), Some("headwear"));
        assert_eq!(category_parent("wristwear"), Some("backpack"));
        assert_eq!(category_parent("sword"), Some("item"));
        assert_eq!(category_parent("cloak"), None);
        assert_eq!(category_parent("dragon_wings"), Some("bodywear_ui"));
        assert_eq!(category_parent("nope"), None);
    }

    #[test]
    fn show_toggles_default_true_and_respect_parents() {
        let mut toggles = ShowToggles::default();
        assert!(toggles.can_show("hat"));
        assert!(toggles.get("hat"));
        assert_eq!(ShowToggles::option_name("hat"), "showHat");
        assert_eq!(ShowToggles::option_name("dragon_wings"), "showWings");

        toggles.set("headwear", false);
        assert!(!toggles.can_show("hat"), "parent off hides child");
        assert!(!toggles.can_show("headwear"));
        assert!(toggles.can_show("cloak"), "sibling branch unaffected");
        toggles.set("headwear", true);
        assert!(toggles.can_show("hat"), "restoring the parent restores the child");

        toggles.set("hat", false);
        assert!(!toggles.can_show("hat"));
        assert!(toggles.can_show("headwear"), "child off does not hide parent");
        assert!(toggles.get("glasses"), "sibling keeps its own toggle");

        toggles.set_all(false);
        assert!(!toggles.can_show("pet"));
        toggles.set_all(true);
        assert!(toggles.can_show("pet"));

        // Serialises as a plain id -> bool map and round-trips.
        let mut toggles = ShowToggles::default();
        toggles.set("hat", false);
        let text = serde_json::to_string(&toggles).unwrap();
        assert_eq!(text, r#"{"hat":false}"#);
        assert_eq!(serde_json::from_str::<ShowToggles>(&text).unwrap(), toggles);
    }

    #[test]
    fn render_modes_parse_and_filters_fail_closed() {
        assert_eq!(RenderMode::default(), RenderMode::Everyone);
        for mode in RenderMode::ALL {
            assert_eq!(RenderMode::from_id(mode.id()), Some(mode));
            assert_eq!(RenderMode::from_id(&mode.id().to_ascii_uppercase()), Some(mode));
            assert!(!mode.label().is_empty());
        }
        assert_eq!(RenderMode::from_id("nobody"), None);
        assert_eq!(
            serde_json::to_string(&RenderMode::SelfOnly).unwrap(),
            "\"self_only\""
        );

        let everyone = RenderFilter {
            mode: RenderMode::Everyone,
            is_self: false,
            is_friend: false,
        };
        assert!(everyone.should_render(true));
        assert!(!everyone.should_render(false), "absent scope never renders");

        let self_only = RenderFilter {
            mode: RenderMode::SelfOnly,
            is_self: true,
            is_friend: false,
        };
        assert!(self_only.should_render(true));
        assert!(!RenderFilter { is_self: false, ..self_only }.should_render(true));

        let friends = RenderFilter {
            mode: RenderMode::Friends,
            is_self: false,
            is_friend: true,
        };
        assert!(friends.should_render(true));
        assert!(RenderFilter { is_self: true, ..friends }.should_render(true));
        assert!(!RenderFilter { is_friend: false, ..friends }.should_render(true));
    }

    #[test]
    fn general_settings_defaults_and_filters() {
        let settings = GeneralSettings::default();
        assert!(settings.render_sprays);
        assert!(settings.render_emotes);
        for mode in [
            settings.cosmetic_render_mode,
            settings.emote_render_mode,
            settings.spray_render_mode,
        ] {
            assert_eq!(mode, RenderMode::Everyone);
        }
        assert_eq!(settings.transparency(), 0.0);
        assert_eq!(
            GeneralSettings {
                ingame_ui_transparency: 4.0,
                ..Default::default()
            }
            .transparency(),
            1.0
        );
        assert_eq!(
            GeneralSettings {
                ingame_ui_transparency: f32::NAN,
                ..Default::default()
            }
            .transparency(),
            0.0
        );
        // camelCase JSON, unknown keys tolerated, defaults fill gaps.
        let parsed: GeneralSettings = serde_json::from_str(
            r#"{"renderSprays":false,"cosmeticRenderMode":"friends","future":1}"#,
        )
        .unwrap();
        assert!(!parsed.render_sprays);
        assert!(parsed.render_emotes, "missing flag defaults true");
        assert_eq!(parsed.cosmetic_render_mode, RenderMode::Friends);
        let json = serde_json::to_value(&parsed).unwrap();
        assert_eq!(json["renderSprays"], json!(false));
        assert_eq!(json["cosmeticRenderMode"], json!("friends"));
        assert!(json.get("future").is_none(), "unknown keys are not echoed");
    }

    #[test]
    fn cosmetic_settings_round_trip_does_not_invert() {
        // The Lunar bug: false was written as true and true was removed.
        let mut settings = CosmeticSettings::default();
        settings.show_hats_over_helmet = false;
        settings.show_over_chestplate = false;
        settings.show_over_leggings = false;
        settings.show_over_boots = false;
        settings.show_hats_over_skinlayer = false;
        settings.cloth_cloak = true;
        settings.flip_shoulder = true;
        settings.hat_height_offset = 0.25;
        settings
            .extra
            .insert("custom".to_string(), json!({"a": 1}));

        let json = settings.to_json_value();
        for key in [
            "showHatsOverHelmet",
            "showOverChestplate",
            "showOverLeggings",
            "showOverBoots",
            "showHatsOverSkinlayer",
        ] {
            assert_eq!(json[key], json!(false), "{key} keeps its real value");
        }
        assert_eq!(json["clothCloak"], json!(true));
        assert_eq!(json["hatHeightOffset"], json!(0.25));
        assert_eq!(json["custom"], json!({"a": 1}), "unknown options survive");

        let parsed = CosmeticSettings::from_json_value(&json).unwrap();
        assert_eq!(parsed, settings);
        // And a second round-trip is stable (the bug came back as enabled).
        assert_eq!(
            CosmeticSettings::from_json_value(&parsed.to_json_value()).unwrap(),
            parsed
        );
    }

    #[test]
    fn cosmetic_settings_absent_defaults_true_and_range_clamps() {
        let parsed = CosmeticSettings::from_json_value(&json!({})).unwrap();
        assert_eq!(parsed, CosmeticSettings::default());
        assert!(parsed.show_hats_over_helmet);
        assert!(parsed.show_over_chestplate);
        assert!(!parsed.cloth_cloak);

        let parsed =
            CosmeticSettings::from_json_value(&json!({"showHatsOverHelmet": false})).unwrap();
        assert!(!parsed.show_hats_over_helmet);
        assert!(parsed.show_over_chestplate);

        let settings = CosmeticSettings {
            hat_height_offset: 9.0,
            ..Default::default()
        };
        assert_eq!(settings.clamped_hat_height_offset(Some((-1.0, 2.0))), 2.0);
        assert_eq!(settings.clamped_hat_height_offset(Some((5.0, 2.0))), 9.0);
        assert_eq!(settings.clamped_hat_height_offset(None), 9.0);
        let nan = CosmeticSettings {
            hat_height_offset: f32::NAN,
            ..Default::default()
        };
        assert_eq!(nan.sanitized_offset(), 0.0);
        assert_eq!(nan.to_json_value()["hatHeightOffset"], json!(0.0));
    }
}
