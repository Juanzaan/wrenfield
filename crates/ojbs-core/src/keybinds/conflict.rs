//! The clash engine.
//!
//! Mirrors `ThreadModuleDump63` in Lunar: every keybind owner (Lunar option or
//! vanilla `KeyBinding`) is filed under a [`ClashKey`] - the sorted full set of
//! value keys plus `(shift, alt, control)` - and receives the whole set of owners
//! that share it. A set of one is unique; anything larger turns the chip red and
//! raises the badges. A bind with alternatives files under every chord it holds,
//! so any one shared chord clashes.
//!
//! Skips follow the client: `KEY_NONE` never clashes, hidden options and disabled
//! features are dropped, options can opt out per option, and whole categories can
//! be disabled. Badge updates are deferred: [`ConflictEngine::begin`] increments a
//! depth counter, [`ConflictEngine::end`] decrements it, and only the outermost
//! end recomputes and flushes.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use serde_json::{Map, Value};

use super::combo::{key_is_none, KeyCombo, KeyModifiers, KEY_SEPARATOR};
use super::keycode::KEY_NONE;
use super::registration::KeybindRegistry;

/// Where a clashing bind came from (`KeyBindingOrigin`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub enum KeybindOrigin {
    #[default]
    Lunar,
    Minecraft,
}

impl KeybindOrigin {
    pub const fn as_str(self) -> &'static str {
        match self {
            KeybindOrigin::Lunar => "LUNAR",
            KeybindOrigin::Minecraft => "MINECRAFT",
        }
    }
}

impl fmt::Display for KeybindOrigin {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// The clash key: the sorted full set of value keys plus the three modifier
/// flags. Two binds clash only when the whole set and every flag match, so
/// `K+L` clashes with `L+K` and with nothing less than both keys.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ClashKey {
    /// Sorted, deduped value keys joined with `+` (`"KEY_K+KEY_L"`).
    pub key: String,
    pub shift: bool,
    pub alt: bool,
    pub control: bool,
}

impl ClashKey {
    pub fn new(key: impl Into<String>, modifiers: KeyModifiers) -> Self {
        ClashKey {
            key: normalize_clash_keys(&key.into()),
            shift: modifiers.shift,
            alt: modifiers.alt,
            control: modifiers.control,
        }
    }

    pub fn simple(key: impl Into<String>) -> Self {
        ClashKey::new(key, KeyModifiers::NONE)
    }

    pub fn from_combo(combo: &KeyCombo) -> Self {
        ClashKey::new(combo.key.clone(), combo.modifiers)
    }

    /// The key without the unbound case: `KEY_NONE` never clashes.
    pub fn from_bound_combo(combo: &KeyCombo) -> Option<Self> {
        if key_is_none(combo) {
            None
        } else {
            Some(ClashKey::from_combo(combo))
        }
    }

    /// The sorted value keys, `KEY_NONE` alone for an unbound key.
    pub fn keys(&self) -> impl Iterator<Item = &str> {
        self.key
            .split(KEY_SEPARATOR)
            .map(str::trim)
            .filter(|key| !key.is_empty())
    }

    pub fn key_count(&self) -> usize {
        self.keys().count()
    }

    pub fn is_unbound(&self) -> bool {
        self.keys().all(|key| key == KEY_NONE)
    }
}

/// Sorts and dedupes the value keys of one chord. `KEY_NONE` is dropped beside a
/// real key: a modifier without a key cannot fire. Key order does not matter in
/// a chord, so this is the canonical text of the tuple's key half.
fn normalize_clash_keys(text: &str) -> String {
    let mut keys: Vec<&str> = text
        .split(KEY_SEPARATOR)
        .map(str::trim)
        .filter(|key| !key.is_empty())
        .collect();
    keys.sort_unstable();
    keys.dedup();
    if keys.len() > 1 {
        keys.retain(|key| *key != KEY_NONE);
    }
    keys.join("+")
}

impl fmt::Display for ClashKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut prefix = String::new();
        if self.control {
            prefix.push_str("CTRL+");
        }
        if self.alt {
            prefix.push_str("ALT+");
        }
        if self.shift {
            prefix.push_str("SHIFT+");
        }
        write!(f, "{prefix}{}", self.key)
    }
}

/// One owner in a clash set.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ClashEntry {
    /// Lunar option id, or the vanilla untranslated key description.
    pub id: String,
    /// Translated display name.
    pub display_name: String,
    pub origin: KeybindOrigin,
    /// Owning module id for Lunar entries.
    pub owner: Option<String>,
}

impl ClashEntry {
    pub fn lunar(option: &super::registration::KeybindOption) -> Self {
        ClashEntry {
            id: option.id.clone(),
            display_name: option.label.clone(),
            origin: KeybindOrigin::Lunar,
            owner: Some(option.owner.clone()),
        }
    }

    pub fn minecraft(binding: &VanillaKeyBinding) -> Self {
        ClashEntry {
            id: binding.name.clone(),
            display_name: binding.display_name.clone(),
            origin: KeybindOrigin::Minecraft,
            owner: None,
        }
    }
}

/// A vanilla Minecraft `KeyBinding` as the clash engine sees it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VanillaKeyBinding {
    /// Untranslated description, e.g. `"key.attack"`.
    pub name: String,
    /// Translated description, e.g. `"Attack/Destroy"`.
    pub display_name: String,
    pub combo: KeyCombo,
}

impl VanillaKeyBinding {
    pub fn new(name: impl Into<String>, display_name: impl Into<String>, combo: KeyCombo) -> Self {
        VanillaKeyBinding {
            name: name.into(),
            display_name: display_name.into(),
            combo,
        }
    }

    /// A plain key with no modifiers, the shape vanilla bindings have.
    pub fn simple(name: impl Into<String>, key: &str) -> Self {
        let name = name.into();
        VanillaKeyBinding {
            display_name: name.clone(),
            name,
            combo: KeyCombo {
                key: key.to_owned(),
                ..KeyCombo::none()
            },
        }
    }
}

/// The badges a clashing option shows: `ADVANCED` while it is not unique, and the
/// `DUPLICATE_KEY` alert refreshed by the option data provider.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ClashBadges {
    pub advanced: bool,
    pub duplicate_key: bool,
}

impl ClashBadges {
    pub fn for_set(size: usize) -> Self {
        let clashing = size > 1;
        ClashBadges {
            advanced: clashing,
            duplicate_key: clashing,
        }
    }

    pub fn is_empty(self) -> bool {
        !self.advanced && !self.duplicate_key
    }
}

/// One computation's worth of clash state.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ClashReport {
    /// Every bound clash key and its owners.
    pub clashes: BTreeMap<ClashKey, BTreeSet<ClashEntry>>,
    /// Per Lunar option, including the option itself (Lunar's sets do).
    pub option_clashes: BTreeMap<String, BTreeSet<ClashEntry>>,
    /// Per vanilla key description, including the binding itself.
    pub vanilla_clashes: BTreeMap<String, BTreeSet<ClashEntry>>,
    /// Per Lunar option badge state.
    pub badges: BTreeMap<String, ClashBadges>,
}

impl ClashReport {
    /// The other owners of an option's key, self excluded.
    pub fn conflicts_for(&self, id: &str) -> Vec<&ClashEntry> {
        self.option_clashes
            .get(id)
            .map(|set| set.iter().filter(|entry| entry.id.as_str() != id).collect())
            .unwrap_or_default()
    }

    /// The other owners of a vanilla binding's key, self excluded.
    pub fn vanilla_conflicts(&self, name: &str) -> Vec<&ClashEntry> {
        self.vanilla_clashes
            .get(name)
            .map(|set| set.iter().filter(|entry| entry.id.as_str() != name).collect())
            .unwrap_or_default()
    }

    /// Lunar's `AbstractKeybindOption.isUnique`: the set has at most itself.
    pub fn is_unique(&self, id: &str) -> bool {
        self.option_clashes
            .get(id)
            .map(|set| set.len() <= 1)
            .unwrap_or(true)
    }

    pub fn badges_for(&self, id: &str) -> ClashBadges {
        self.badges.get(id).copied().unwrap_or_default()
    }
}

/// Whether an option takes part in clash detection. Mirrors `ThreadModuleDump63`
/// `method23` + `method30`: bound, not hidden, not disabled, not opted out, and not
/// in a disabled category.
pub fn option_participates(
    option: &super::registration::KeybindOption,
    disabled_categories: &BTreeSet<String>,
) -> bool {
    !option.hidden
        && !option.disabled
        && !option.opt_out_of_clashes
        && !option.ignore_clashing
        && option.participates_in_clashes
        && !disabled_categories.contains(&option.category)
        && option.is_bound()
}

fn clash_set_for(
    map: &BTreeMap<ClashKey, BTreeSet<ClashEntry>>,
    combo: &KeyCombo,
) -> BTreeSet<ClashEntry> {
    ClashKey::from_bound_combo(combo)
        .and_then(|key| map.get(&key).cloned())
        .unwrap_or_default()
}

/// The union of the owners sharing any alternative chord of a bind.
fn clash_set_for_alternatives(
    map: &BTreeMap<ClashKey, BTreeSet<ClashEntry>>,
    alternatives: &super::combo::KeybindAlternatives,
) -> BTreeSet<ClashEntry> {
    let mut set = BTreeSet::new();
    for chord in alternatives.chords() {
        set.extend(clash_set_for(map, chord));
    }
    set
}

/// Recomputes every clash set and badge for `registry` and `vanilla`.
pub fn compute_clashes(
    registry: &KeybindRegistry,
    vanilla: &[VanillaKeyBinding],
    disabled_categories: &BTreeSet<String>,
) -> ClashReport {
    let mut map: BTreeMap<ClashKey, BTreeSet<ClashEntry>> = BTreeMap::new();

    for option in registry.iter() {
        if !option_participates(option, disabled_categories) {
            continue;
        }
        for chord in option.value.chords() {
            if let Some(key) = ClashKey::from_bound_combo(chord) {
                map.entry(key).or_default().insert(ClashEntry::lunar(option));
            }
        }
    }
    for binding in vanilla {
        if let Some(key) = ClashKey::from_bound_combo(&binding.combo) {
            map.entry(key).or_default().insert(ClashEntry::minecraft(binding));
        }
    }

    let mut report = ClashReport::default();

    // Every option is assigned a set, even a skipped one: skipped options get the
    // empty set, which clears their badges exactly like method19's else branch.
    for option in registry.iter() {
        let set = if option_participates(option, disabled_categories) {
            clash_set_for_alternatives(&map, &option.value)
        } else {
            BTreeSet::new()
        };
        report
            .badges
            .insert(option.id.clone(), ClashBadges::for_set(set.len()));
        report.option_clashes.insert(option.id.clone(), set);
    }
    for binding in vanilla {
        report
            .vanilla_clashes
            .insert(binding.name.clone(), clash_set_for(&map, &binding.combo));
    }

    report.clashes = map;
    report
}

/// Serialises a clash set the way `AbstractKeybindOption.Data.provide` does:
/// `[{"id": "<display name>", "source": "LUNAR" | "MINECRAFT"}]`.
pub fn clashes_to_json<'a>(entries: impl IntoIterator<Item = &'a ClashEntry>) -> Value {
    Value::Array(
        entries
            .into_iter()
            .map(|entry| {
                let mut object = Map::new();
                object.insert("id".to_owned(), Value::String(entry.display_name.clone()));
                object.insert(
                    "source".to_owned(),
                    Value::String(entry.origin.as_str().to_owned()),
                );
                Value::Object(object)
            })
            .collect(),
    )
}

/// Clash state with the deferred badge refresh: `begin` raises the depth, `end`
/// lowers it, and only the outermost `end` recomputes.
#[derive(Debug, Clone, Default)]
pub struct ConflictEngine {
    disabled_categories: BTreeSet<String>,
    depth: u32,
    dirty: bool,
    refresh_count: u64,
    report: ClashReport,
}

impl ConflictEngine {
    pub fn new() -> Self {
        Self::default()
    }

    /// Hides a whole category from clash detection (`method23`'s disabled-mod list).
    pub fn disable_category(&mut self, category: impl Into<String>) {
        self.disabled_categories.insert(category.into());
        self.dirty = true;
    }

    pub fn enable_category(&mut self, category: &str) {
        if self.disabled_categories.remove(category) {
            self.dirty = true;
        }
    }

    pub fn disabled_categories(&self) -> &BTreeSet<String> {
        &self.disabled_categories
    }

    /// Current refresh depth. Non-zero means badges are deferred.
    pub fn depth(&self) -> u32 {
        self.depth
    }

    /// How many times the report was actually recomputed.
    pub fn refresh_count(&self) -> u64 {
        self.refresh_count
    }

    pub fn report(&self) -> &ClashReport {
        &self.report
    }

    /// Enters a deferred section; pair with [`ConflictEngine::end`].
    pub fn begin(&mut self) {
        self.depth += 1;
    }

    pub fn mark_dirty(&mut self) {
        self.dirty = true;
    }

    /// Leaves a deferred section. Returns the fresh report only when this was the
    /// outermost end and something was marked dirty.
    pub fn end(
        &mut self,
        registry: &KeybindRegistry,
        vanilla: &[VanillaKeyBinding],
    ) -> Option<&ClashReport> {
        self.depth = self.depth.saturating_sub(1);
        if self.depth == 0 && self.dirty {
            self.report = compute_clashes(registry, vanilla, &self.disabled_categories);
            self.dirty = false;
            self.refresh_count += 1;
            Some(&self.report)
        } else {
            None
        }
    }

    /// One deferred refresh: `begin`, mark dirty, `end`. Nested calls return `None`
    /// until the outermost section closes.
    pub fn request_refresh(
        &mut self,
        registry: &KeybindRegistry,
        vanilla: &[VanillaKeyBinding],
    ) -> Option<&ClashReport> {
        self.begin();
        self.mark_dirty();
        self.end(registry, vanilla)
    }

    /// The common case, returning the report whether or not this call flushed it.
    pub fn refresh(
        &mut self,
        registry: &KeybindRegistry,
        vanilla: &[VanillaKeyBinding],
    ) -> &ClashReport {
        self.request_refresh(registry, vanilla);
        &self.report
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keybinds::combo::parse_combo;
    use crate::keybinds::registration::KeybindOption;

    fn option(id: &str, combo: &str) -> KeybindOption {
        KeybindOption::new(id, format!("Option {id}"), id, KeyCombo::none())
            .with_value(parse_combo(combo).unwrap())
    }

    fn registry(options: &[KeybindOption]) -> KeybindRegistry {
        let mut registry = KeybindRegistry::new();
        for option in options {
            assert!(registry.register(option.clone()), "{}", option.id);
        }
        registry
    }

    fn categories() -> BTreeSet<String> {
        BTreeSet::new()
    }

    #[test]
    fn identical_binds_clash() {
        let registry = registry(&[option("a", "KEY_Y"), option("b", "KEY_Y"), option("c", "KEY_Z")]);
        let report = compute_clashes(&registry, &[], &categories());
        assert_eq!(report.conflicts_for("a").len(), 1);
        assert_eq!(report.conflicts_for("a")[0].id, "b");
        assert_eq!(report.conflicts_for("b")[0].id, "a");
        assert!(report.conflicts_for("c").is_empty());
        assert!(!report.is_unique("a"));
        assert!(report.is_unique("c"));
        assert_eq!(report.badges_for("a"), ClashBadges { advanced: true, duplicate_key: true });
        assert!(report.badges_for("c").is_empty());
    }

    #[test]
    fn modifier_permutations_are_distinct_clash_keys() {
        let registry = registry(&[
            option("shift_y", "shift+KEY_Y"),
            option("shift_y_2", "shift+KEY_Y"),
            option("alt_y", "alt+KEY_Y"),
            option("ctrl_y", "ctrl+KEY_Y"),
            option("plain_y", "KEY_Y"),
            option("shift_alt_y", "shift+alt+KEY_Y"),
        ]);
        let report = compute_clashes(&registry, &[], &categories());
        assert_eq!(report.conflicts_for("shift_y").len(), 1);
        assert_eq!(report.conflicts_for("shift_y")[0].id, "shift_y_2");
        for other in ["alt_y", "ctrl_y", "plain_y", "shift_alt_y"] {
            assert!(
                report.conflicts_for("shift_y").iter().all(|entry| entry.id != other),
                "shift_y must not clash with {other}"
            );
        }
        // Every permutation is its own bucket: five single binds and one pair.
        assert_eq!(report.badges_for("alt_y"), ClashBadges::default());
        assert_eq!(report.badges_for("plain_y"), ClashBadges::default());
        assert_eq!(report.badges_for("shift_alt_y"), ClashBadges::default());
    }

    #[test]
    fn chord_key_order_is_one_clash_key() {
        let kl = parse_combo("k+l").unwrap();
        let lk = parse_combo("l+k").unwrap();
        assert_eq!(ClashKey::from_combo(&kl), ClashKey::from_combo(&lk));
        assert_eq!(ClashKey::from_combo(&kl).to_string(), "KEY_K+KEY_L");
        assert_ne!(
            ClashKey::from_combo(&kl),
            ClashKey::from_combo(&parse_combo("k").unwrap()),
            "the full set must match"
        );
        assert_ne!(
            ClashKey::from_combo(&kl),
            ClashKey::from_combo(&parse_combo("shift+k+l").unwrap()),
            "modifiers are part of the tuple"
        );

        let registry = registry(&[option("kl", "k+l"), option("lk", "l+k"), option("k", "k")]);
        let report = compute_clashes(&registry, &[], &categories());
        assert_eq!(report.conflicts_for("kl").len(), 1);
        assert_eq!(report.conflicts_for("kl")[0].id, "lk");
        assert!(report.conflicts_for("k").is_empty());
    }

    #[test]
    fn every_alternative_chord_participates_in_clashes() {
        let mut multi = option("multi", "k");
        multi.set_value(super::super::combo::KeybindAlternatives::parse("k, l").unwrap());
        let registry_a = registry(&[multi, option("b", "l"), option("c", "k"), option("d", "m")]);
        let report = compute_clashes(&registry_a, &[], &categories());

        let conflicts: Vec<&str> = report
            .conflicts_for("multi")
            .iter()
            .map(|entry| entry.id.as_str())
            .collect();
        assert_eq!(conflicts, ["b", "c"]);
        assert_eq!(report.conflicts_for("b")[0].id, "multi");
        assert_eq!(report.conflicts_for("c")[0].id, "multi");
        assert!(report.conflicts_for("d").is_empty());
        assert_eq!(
            report.badges_for("multi"),
            ClashBadges { advanced: true, duplicate_key: true }
        );

        // No shared chord, no clash.
        let mut other = option("other", "m");
        other.set_value(super::super::combo::KeybindAlternatives::parse("n, o").unwrap());
        let registry2 = registry(&[other, option("plain", "m")]);
        let report = compute_clashes(&registry2, &[], &categories());
        assert!(report.conflicts_for("other").is_empty());
    }

    #[test]
    fn key_none_never_clashes() {
        let registry = registry(&[
            option("a", "KEY_NONE"),
            option("b", "KEY_NONE"),
            KeybindOption::new("c", "C", "c", KeyCombo::none()),
        ]);
        let report = compute_clashes(&registry, &[], &categories());
        for id in ["a", "b", "c"] {
            assert!(report.conflicts_for(id).is_empty(), "{id}");
            assert!(report.is_unique(id), "{id}");
            assert!(report.badges_for(id).is_empty(), "{id}");
        }
        assert!(report.clashes.is_empty());
    }

    #[test]
    fn skip_rules_drop_hidden_disabled_and_opted_out() {
        let mut hidden = option("hidden", "KEY_Y");
        hidden.hidden = true;
        let mut disabled = option("disabled", "KEY_Y");
        disabled.disabled = true;
        let mut opted_out = option("opted_out", "KEY_Y");
        opted_out.opt_out_of_clashes = true;
        let mut ignoring = option("ignoring", "KEY_Y");
        ignoring.ignore_clashing = true;
        let mut non_participating = option("non_participating", "KEY_Y");
        non_participating.participates_in_clashes = false;
        let normal = option("normal", "KEY_Y");

        let registry = registry(&[
            hidden,
            disabled,
            opted_out,
            ignoring,
            non_participating,
            normal,
        ]);
        let report = compute_clashes(&registry, &[], &categories());
        for id in ["hidden", "disabled", "opted_out", "ignoring", "non_participating"] {
            assert!(report.conflicts_for(id).is_empty(), "{id}");
            assert!(report.is_unique(id), "{id}");
            assert!(report.badges_for(id).is_empty(), "{id}");
        }
        assert!(report.conflicts_for("normal").is_empty());
        assert!(report.is_unique("normal"));
    }

    #[test]
    fn disabled_categories_are_skipped() {
        let mut other = option("other", "KEY_Y");
        other.category = "Other".to_owned();
        let registry = registry(&[other, option("normal", "KEY_Y")]);
        let mut disabled = BTreeSet::new();
        disabled.insert("Other".to_owned());
        let report = compute_clashes(&registry, &[], &disabled);
        assert!(report.conflicts_for("other").is_empty());
        assert!(report.conflicts_for("normal").is_empty());
        // With the category enabled they clash again.
        let report = compute_clashes(&registry, &[], &categories());
        assert_eq!(report.conflicts_for("normal").len(), 1);
        assert_eq!(report.conflicts_for("normal")[0].id, "other");
    }

    #[test]
    fn clashes_propagate_to_vanilla_bindings() {
        let registry = registry(&[option("lunar_bind", "KEY_Y")]);
        let vanilla = vec![VanillaKeyBinding::new(
            "key.attack",
            "Attack/Destroy",
            parse_combo("KEY_Y").unwrap(),
        )];
        let report = compute_clashes(&registry, &vanilla, &categories());

        let lunar_conflicts = report.conflicts_for("lunar_bind");
        assert_eq!(lunar_conflicts.len(), 1);
        assert_eq!(lunar_conflicts[0].id, "key.attack");
        assert_eq!(lunar_conflicts[0].origin, KeybindOrigin::Minecraft);
        assert_eq!(lunar_conflicts[0].display_name, "Attack/Destroy");

        let vanilla_conflicts = report.vanilla_conflicts("key.attack");
        assert_eq!(vanilla_conflicts.len(), 1);
        assert_eq!(vanilla_conflicts[0].id, "lunar_bind");
        assert_eq!(vanilla_conflicts[0].origin, KeybindOrigin::Lunar);
        assert_eq!(vanilla_conflicts[0].owner.as_deref(), Some("lunar_bind"));

        let json = clashes_to_json(&report.option_clashes["lunar_bind"]);
        let sources: Vec<&str> = json
            .as_array()
            .unwrap()
            .iter()
            .map(|entry| entry["source"].as_str().unwrap())
            .collect();
        // Entries sort by id: "key.attack" before "lunar_bind".
        assert_eq!(sources, ["MINECRAFT", "LUNAR"]);
    }

    #[test]
    fn vanilla_bindings_can_clash_with_each_other() {
        let vanilla = vec![
            VanillaKeyBinding::simple("key.attack", "KEY_Y"),
            VanillaKeyBinding::simple("key.use", "KEY_Y"),
        ];
        let report = compute_clashes(&KeybindRegistry::new(), &vanilla, &categories());
        assert_eq!(report.vanilla_conflicts("key.attack").len(), 1);
        assert_eq!(report.vanilla_conflicts("key.attack")[0].id, "key.use");
    }

    #[test]
    fn badge_refresh_is_deferred_by_depth() {
        let registry = registry(&[option("a", "KEY_Y"), option("b", "KEY_Y")]);
        let mut engine = ConflictEngine::new();

        engine.begin();
        assert!(engine.request_refresh(&registry, &[]).is_none());
        assert_eq!(engine.depth(), 1);
        assert_eq!(engine.refresh_count(), 0);
        assert!(engine.report().option_clashes.is_empty());

        let report = engine
            .end(&registry, &[])
            .expect("outermost end flushes")
            .clone();
        assert_eq!(engine.depth(), 0);
        assert_eq!(engine.refresh_count(), 1);
        assert!(!report.is_unique("a"));
        assert_eq!(engine.report().badges_for("a").duplicate_key, true);
    }

    #[test]
    fn nested_sections_compute_once() {
        let registry = registry(&[option("a", "KEY_Y"), option("b", "KEY_Y")]);
        let mut engine = ConflictEngine::new();
        engine.begin();
        engine.begin();
        assert!(engine.request_refresh(&registry, &[]).is_none());
        assert!(engine.end(&registry, &[]).is_none());
        assert_eq!(engine.refresh_count(), 0);
        assert!(engine.end(&registry, &[]).is_some());
        assert_eq!(engine.refresh_count(), 1);
        // Nothing was marked dirty since, so another end is a no-op.
        engine.begin();
        assert!(engine.end(&registry, &[]).is_none());
        assert_eq!(engine.refresh_count(), 1);
    }

    #[test]
    fn refresh_returns_the_report_and_disabled_categories_apply() {
        let mut other = option("other", "KEY_Y");
        other.category = "Other".to_owned();
        let registry = registry(&[other, option("normal", "KEY_Y")]);
        let mut engine = ConflictEngine::new();
        engine.disable_category("Other");
        let report = engine.refresh(&registry, &[]);
        assert!(report.conflicts_for("normal").is_empty());
        engine.enable_category("Other");
        let report = engine.refresh(&registry, &[]);
        assert_eq!(report.conflicts_for("normal").len(), 1);
        assert_eq!(engine.refresh_count(), 2);
    }

    #[test]
    fn clash_key_ordering_and_display() {
        let key = ClashKey::from_combo(&parse_combo("ctrl+alt+shift+y").unwrap());
        assert_eq!(key.key, "KEY_Y");
        assert!(key.shift && key.alt && key.control);
        assert_eq!(key.to_string(), "CTRL+ALT+SHIFT+KEY_Y");
        assert_eq!(ClashKey::simple("KEY_Y").to_string(), "KEY_Y");
        assert!(ClashKey::simple("KEY_NONE").is_unbound());
        assert_eq!(ClashKey::from_bound_combo(&KeyCombo::none()), None);
    }

    #[test]
    fn origin_names_match_the_persisted_sources() {
        assert_eq!(KeybindOrigin::Lunar.to_string(), "LUNAR");
        assert_eq!(KeybindOrigin::Minecraft.to_string(), "MINECRAFT");
    }
}
