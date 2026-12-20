//! Keybind options and automatic registration.
//!
//! Every module and HUD element owns one toggle bind, built the way Lunar's
//! `FeatureToggleKeybind` builds it: the id is the owner id in lower camel case plus
//! `ToggleKeybind` (`zoom` -> `zoomToggleKeybind`), the default is `KEY_NONE`, and the
//! category is `"Lunar Client"` unless a mod overrides it. [`RegistrationPolicy`] is
//! the per-owner opt-out and override hook; [`KeybindOption`]'s own flags are the
//! per-option opt-outs the clash engine and the controls list read.

use std::collections::{BTreeSet, HashMap};

use crate::hud_model::HudElement;
use crate::modules::ModuleDef;

use super::combo::{KeyCombo, KeybindAlternatives, KeybindKind};

/// Default keybind category (`SimpleKeybindOption.category`).
pub const DEFAULT_CATEGORY: &str = "Lunar Client";

/// Suffix of every automatic toggle bind.
pub const TOGGLE_KEYBIND_SUFFIX: &str = "ToggleKeybind";

/// `CaseFormat.UPPER_UNDERSCORE.to(LOWER_CAMEL, modId) + "ToggleKeybind"`.
///
/// Separators (`-`, `_`, spaces) split words, the first word is lowercased and later
/// words are capitalised: `"armor-status"` -> `"armorStatusToggleKeybind"`,
/// `"staff_list"` -> `"staffListToggleKeybind"`, `"FPS"` -> `"fpsToggleKeybind"`.
pub fn mod_id_to_option_id(mod_id: &str) -> String {
    let mut out = String::new();
    for (index, token) in mod_id
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|token| !token.is_empty())
        .enumerate()
    {
        if index == 0 {
            out.push_str(&token.to_ascii_lowercase());
        } else {
            let mut chars = token.chars();
            if let Some(first) = chars.next() {
                out.push(first.to_ascii_uppercase());
                out.push_str(&chars.as_str().to_ascii_lowercase());
            }
        }
    }
    out.push_str(TOGGLE_KEYBIND_SUFFIX);
    out
}

/// One keybind row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeybindOption {
    pub id: String,
    /// Display name, e.g. `"Toggle Zoom"`.
    pub label: String,
    pub category: String,
    /// Module or HUD element id this bind belongs to.
    pub owner: String,
    pub kind: KeybindKind,
    pub default: KeybindAlternatives,
    pub value: KeybindAlternatives,
    pub hidden: bool,
    /// The owning feature is disabled.
    pub disabled: bool,
    /// Excluded from clash detection (the option-level opt-out).
    pub opt_out_of_clashes: bool,
    /// `SimpleKeybindOption.ignoreClashing`.
    pub ignore_clashing: bool,
    /// `SimpleKeybindOption.showInControls`: listed in the vanilla controls screen.
    pub show_in_controls: bool,
    /// Suppressed while any screen is open.
    pub disabled_in_gui: bool,
    /// Ignore a press that arrived in the same frame the screen closed.
    pub ignore_recent_key_press: bool,
    /// `ModifierKeybindOption.field16`: participates in clash detection.
    pub participates_in_clashes: bool,
}

impl KeybindOption {
    pub fn new(
        id: impl Into<String>,
        label: impl Into<String>,
        owner: impl Into<String>,
        default: impl Into<KeybindAlternatives>,
    ) -> Self {
        let default = default.into();
        KeybindOption {
            id: id.into(),
            label: label.into(),
            category: DEFAULT_CATEGORY.to_owned(),
            owner: owner.into(),
            kind: KeybindKind::Modifier,
            value: default.clone(),
            default,
            hidden: false,
            disabled: false,
            opt_out_of_clashes: false,
            ignore_clashing: false,
            show_in_controls: false,
            disabled_in_gui: false,
            ignore_recent_key_press: false,
            participates_in_clashes: true,
        }
    }

    /// The automatic `<modId>ToggleKeybind` row.
    pub fn toggle(owner: &str, label: &str) -> Self {
        KeybindOption::new(mod_id_to_option_id(owner), format!("Toggle {label}"), owner, KeyCombo::none())
    }

    pub fn with_category(mut self, category: impl Into<String>) -> Self {
        self.category = category.into();
        self
    }

    pub fn with_kind(mut self, kind: KeybindKind) -> Self {
        self.kind = kind;
        self
    }

    /// Sets the default and starts the value at it.
    pub fn with_default(mut self, combo: impl Into<KeybindAlternatives>) -> Self {
        let combo = combo.into();
        self.value = combo.clone();
        self.default = combo;
        self
    }

    pub fn with_value(mut self, combo: impl Into<KeybindAlternatives>) -> Self {
        self.value = combo.into();
        self
    }

    pub fn set_value(&mut self, combo: impl Into<KeybindAlternatives>) {
        self.value = combo.into();
    }

    /// The first alternative, for the legacy single-value callers.
    pub fn primary(&self) -> Option<&KeyCombo> {
        self.value.primary()
    }

    pub fn reset(&mut self) {
        self.value = self.default.clone();
    }

    pub fn is_default(&self) -> bool {
        self.value == self.default
    }

    /// True when a key is assigned (`KEY_NONE` means unbound even with modifiers).
    pub fn is_bound(&self) -> bool {
        self.value.is_bound()
    }
}

/// Per-owner registration overrides.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegistrationPolicy {
    /// Register the automatic toggle bind. `false` is the per-owner opt-out.
    pub auto_toggle: bool,
    pub category: Option<String>,
    pub default: Option<KeybindAlternatives>,
    pub kind: KeybindKind,
    pub hidden: bool,
    pub opt_out_of_clashes: bool,
}

impl Default for RegistrationPolicy {
    fn default() -> Self {
        RegistrationPolicy {
            auto_toggle: true,
            category: None,
            default: None,
            kind: KeybindKind::Modifier,
            hidden: false,
            opt_out_of_clashes: false,
        }
    }
}

impl RegistrationPolicy {
    /// Opt this owner out of the automatic toggle bind.
    pub fn opt_out() -> Self {
        RegistrationPolicy {
            auto_toggle: false,
            ..RegistrationPolicy::default()
        }
    }
}

/// The option table, insertion ordered with an id index.
#[derive(Debug, Clone, Default)]
pub struct KeybindRegistry {
    options: Vec<KeybindOption>,
    index: HashMap<String, usize>,
}

impl KeybindRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds an option. Returns `false` for an empty or already-registered id.
    pub fn register(&mut self, option: KeybindOption) -> bool {
        if option.id.is_empty() || self.index.contains_key(&option.id) {
            return false;
        }
        self.index.insert(option.id.clone(), self.options.len());
        self.options.push(option);
        true
    }

    pub fn register_module(&mut self, def: &ModuleDef) -> bool {
        self.register_module_with(def, &RegistrationPolicy::default())
    }

    pub fn register_module_with(&mut self, def: &ModuleDef, policy: &RegistrationPolicy) -> bool {
        if def.id.is_empty() || !policy.auto_toggle {
            return false;
        }
        let default = policy.default.clone().unwrap_or_default();
        let mut option = KeybindOption::toggle(def.id, def.name)
            .with_kind(policy.kind)
            .with_default(default)
            .with_category(
                policy
                    .category
                    .clone()
                    .unwrap_or_else(|| DEFAULT_CATEGORY.to_owned()),
            );
        option.hidden = policy.hidden;
        option.opt_out_of_clashes = policy.opt_out_of_clashes;
        self.register(option)
    }

    pub fn register_hud_element(&mut self, element: &HudElement) -> bool {
        self.register_hud_element_with(element, &RegistrationPolicy::default())
    }

    pub fn register_hud_element_with(
        &mut self,
        element: &HudElement,
        policy: &RegistrationPolicy,
    ) -> bool {
        if element.id.is_empty() || !policy.auto_toggle {
            return false;
        }
        let default = policy.default.clone().unwrap_or_default();
        let mut option = KeybindOption::toggle(&element.id, &humanize_id(&element.id))
            .with_kind(policy.kind)
            .with_default(default)
            .with_category(
                policy
                    .category
                    .clone()
                    .unwrap_or_else(|| DEFAULT_CATEGORY.to_owned()),
            );
        option.hidden = policy.hidden;
        option.opt_out_of_clashes = policy.opt_out_of_clashes;
        self.register(option)
    }

    /// Registers every module and HUD element with the default policy. Returns how
    /// many new options were added (duplicates and empty ids are skipped).
    pub fn register_all<'a>(
        &mut self,
        modules: impl IntoIterator<Item = &'a ModuleDef>,
        hud_elements: impl IntoIterator<Item = &'a HudElement>,
    ) -> usize {
        let mut added = 0;
        for def in modules {
            if self.register_module(def) {
                added += 1;
            }
        }
        for element in hud_elements {
            if self.register_hud_element(element) {
                added += 1;
            }
        }
        added
    }

    pub fn get(&self, id: &str) -> Option<&KeybindOption> {
        self.index.get(id).map(|index| &self.options[*index])
    }

    pub fn get_mut(&mut self, id: &str) -> Option<&mut KeybindOption> {
        self.index
            .get(id)
            .copied()
            .map(move |index| &mut self.options[index])
    }

    pub fn contains(&self, id: &str) -> bool {
        self.index.contains_key(id)
    }

    pub fn remove(&mut self, id: &str) -> Option<KeybindOption> {
        let index = self.index.remove(id)?;
        let option = self.options.remove(index);
        for slot in self.index.values_mut() {
            if *slot > index {
                *slot -= 1;
            }
        }
        Some(option)
    }

    pub fn set_value(&mut self, id: &str, combo: KeyCombo) -> bool {
        match self.get_mut(id) {
            Some(option) => {
                option.set_value(combo);
                true
            }
            None => false,
        }
    }

    pub fn reset(&mut self, id: &str) -> bool {
        match self.get_mut(id) {
            Some(option) => {
                option.reset();
                true
            }
            None => false,
        }
    }

    pub fn options(&self) -> &[KeybindOption] {
        &self.options
    }

    pub fn iter(&self) -> std::slice::Iter<'_, KeybindOption> {
        self.options.iter()
    }

    pub fn len(&self) -> usize {
        self.options.len()
    }

    pub fn is_empty(&self) -> bool {
        self.options.is_empty()
    }

    pub fn categories(&self) -> BTreeSet<&str> {
        self.options
            .iter()
            .map(|option| option.category.as_str())
            .collect()
    }

    pub fn by_category<'a>(&'a self, category: &'a str) -> impl Iterator<Item = &'a KeybindOption> {
        self.options
            .iter()
            .filter(move |option| option.category == category)
    }
}

/// `"armor-status-helmet"` -> `"Armor Status Helmet"`, for HUD rows that have an id
/// but no display name of their own.
fn humanize_id(id: &str) -> String {
    id.split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|token| !token.is_empty())
        .map(|token| {
            let mut chars = token.chars();
            match chars.next() {
                Some(first) => format!(
                    "{}{}",
                    first.to_ascii_uppercase(),
                    chars.as_str().to_ascii_lowercase()
                ),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modules::{Anchor, Category, REGISTRY};

    fn module(id: &'static str, name: &'static str) -> ModuleDef {
        ModuleDef {
            id,
            name,
            description: "test module",
            category: Category::Hud,
            default_enabled: false,
            default_keybind: "",
            default_anchor: Anchor::TopLeft,
            default_dx: 0,
            default_dy: 0,
            default_options: &[],
            implemented: true,
            lunar_id: "",
        }
    }

    fn hud(id: &str) -> HudElement {
        HudElement {
            id: id.to_owned(),
            ..HudElement::default()
        }
    }

    #[test]
    fn option_ids_are_lower_camel_plus_the_suffix() {
        assert_eq!(mod_id_to_option_id("zoom"), "zoomToggleKeybind");
        assert_eq!(mod_id_to_option_id("FPS"), "fpsToggleKeybind");
        assert_eq!(mod_id_to_option_id("armor-status"), "armorStatusToggleKeybind");
        assert_eq!(mod_id_to_option_id("staff_list"), "staffListToggleKeybind");
        assert_eq!(mod_id_to_option_id("POTION_EFFECTS"), "potionEffectsToggleKeybind");
        assert_eq!(mod_id_to_option_id("2ditems"), "2ditemsToggleKeybind");
        assert_eq!(mod_id_to_option_id(""), TOGGLE_KEYBIND_SUFFIX);
    }

    #[test]
    fn modules_and_hud_elements_register_automatically() {
        let mut registry = KeybindRegistry::new();
        let added = registry.register_all(
            [&module("zoom", "Zoom"), &module("cps", "CPS")],
            [&hud("armor-status-helmet"), &hud("cps")],
        );
        // "cps" HUD is a duplicate of the "cps" module id.
        assert_eq!(added, 3);
        assert_eq!(registry.len(), 3);
        for id in ["zoomToggleKeybind", "cpsToggleKeybind", "armorStatusHelmetToggleKeybind"] {
            let option = registry.get(id).unwrap_or_else(|| panic!("missing {id}"));
            assert_eq!(option.category, DEFAULT_CATEGORY);
            assert_eq!(option.kind, KeybindKind::Modifier);
            assert_eq!(option.default, KeybindAlternatives::default());
            assert_eq!(option.value, KeybindAlternatives::default());
            assert!(option.participates_in_clashes);
        }
        assert_eq!(registry.get("zoomToggleKeybind").unwrap().label, "Toggle Zoom");
        assert_eq!(
            registry.get("armorStatusHelmetToggleKeybind").unwrap().label,
            "Toggle Armor Status Helmet"
        );
    }

    #[test]
    fn every_registry_module_gets_exactly_one_bind() {
        let mut registry = KeybindRegistry::new();
        let added = registry.register_all(REGISTRY, []);
        assert_eq!(added, REGISTRY.len());
        assert_eq!(registry.len(), REGISTRY.len());
        let mut ids: Vec<&str> = registry.iter().map(|option| option.id.as_str()).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), REGISTRY.len());
        for def in REGISTRY {
            assert!(registry.contains(&mod_id_to_option_id(def.id)), "{}", def.id);
        }
    }

    #[test]
    fn empty_owners_are_skipped() {
        let mut registry = KeybindRegistry::new();
        assert!(!registry.register_module(&module("", "Empty")));
        assert!(!registry.register_hud_element(&hud("")));
        assert!(registry.is_empty());
    }

    #[test]
    fn per_owner_opt_out_skips_registration() {
        let mut registry = KeybindRegistry::new();
        let policy = RegistrationPolicy::opt_out();
        assert!(!registry.register_module_with(&module("zoom", "Zoom"), &policy));
        assert!(!registry.register_hud_element_with(&hud("cps"), &policy));
        assert!(registry.is_empty());
    }

    #[test]
    fn policy_overrides_category_default_and_flags() {
        let mut registry = KeybindRegistry::new();
        let policy = RegistrationPolicy {
            category: Some("My Mod".to_owned()),
            default: Some(
                KeyCombo {
                    key: "KEY_Z".to_owned(),
                    ..KeyCombo::none()
                }
                .into(),
            ),
            hidden: true,
            opt_out_of_clashes: true,
            ..RegistrationPolicy::default()
        };
        assert!(registry.register_module_with(&module("zoom", "Zoom"), &policy));
        let option = registry.get("zoomToggleKeybind").unwrap();
        assert_eq!(option.category, "My Mod");
        assert_eq!(option.primary().unwrap().key, "KEY_Z");
        assert_eq!(option.value.primary().unwrap().key, "KEY_Z");
        assert!(option.hidden);
        assert!(option.opt_out_of_clashes);
    }

    #[test]
    fn duplicate_ids_are_rejected() {
        let mut registry = KeybindRegistry::new();
        assert!(registry.register(KeybindOption::toggle("zoom", "Zoom")));
        assert!(!registry.register(KeybindOption::toggle("zoom", "Zoom again")));
        assert_eq!(registry.len(), 1);
    }

    #[test]
    fn values_set_reset_and_remove() {
        let mut registry = KeybindRegistry::new();
        registry.register(KeybindOption::toggle("zoom", "Zoom"));
        let combo = KeyCombo {
            key: "KEY_Z".to_owned(),
            ..KeyCombo::none()
        };
        assert!(registry.set_value("zoomToggleKeybind", combo.clone()));
        assert!(!registry.get("zoomToggleKeybind").unwrap().is_default());
        assert!(registry.get("zoomToggleKeybind").unwrap().is_bound());
        assert!(registry.reset("zoomToggleKeybind"));
        assert!(registry.get("zoomToggleKeybind").unwrap().is_default());
        assert!(!registry.set_value("nope", combo));
        assert!(registry.remove("zoomToggleKeybind").is_some());
        assert!(registry.is_empty());
        assert!(registry.get("zoomToggleKeybind").is_none());
    }

    #[test]
    fn categories_group_options() {
        let mut registry = KeybindRegistry::new();
        registry.register(KeybindOption::toggle("a", "A"));
        registry.register(KeybindOption::toggle("b", "B").with_category("Other"));
        registry.register(KeybindOption::toggle("c", "C"));
        let categories: Vec<&str> = registry.categories().into_iter().collect();
        assert_eq!(categories, [DEFAULT_CATEGORY, "Other"]);
        let count = registry.by_category(DEFAULT_CATEGORY).count();
        assert_eq!(count, 2);
        assert_eq!(registry.by_category("Other").count(), 1);
        assert_eq!(registry.by_category("Missing").count(), 0);
    }
}
