//! Lunar cosmetic compatibility engine: both shipped `compat.json` schemas,
//! compiled presets, slot rules and pairwise conflict queries.
//!
//! Two schemas ship in the wild and they are **not** interchangeable:
//!
//! - **Legacy preset DAG** (`assets/lunar-metadata/.../cosmetics/compat.json`,
//!   1,397 B in the repo snapshot): `{"presets":[{name, parent?, compatible[],
//!   incompatible[]}]}` where entries are matcher strings `type:<category>`,
//!   `cosmetic:<id>` or `regex:<pattern>`. Presets inherit their parent's
//!   rules; the graph is compiled in topological order and a cycle is an
//!   error.
//! - **Slot presets** (current `textures/assets/lunar/cosmetics/compat.json`):
//!   `{"slots":{name:{description, limit?}}, "default_slots":{category:[slot]},
//!   "presets":[{name, slots[]}]}`.
//!
//! Mixing snapshots (a current `cosmetics.json` with a legacy `compat.json`, a
//! catalogue entry carrying `slots[]` against the legacy DAG, or one file
//! carrying both shapes) is a typed [`CompatError::MixedSchema`] instead of a
//! pile of silently unresolved presets. Parsing is bounded and fail-closed: an
//! unknown matcher prefix, an unknown parent, a cycle, a duplicate preset or a
//! referenced-but-absent preset is an error, never a partial rule set.
//!
//! Conflict queries implement the `CosmeticsBridge.method22` rules
//! (`research/78-lunar-cosmetics-ui-re.md` §3.7/3.9) on top of the slot model:
//! hat stacking through height-offset modules, backpack vs cloak, same-category
//! conflicts with the pet and held-item material exceptions, and per-slot
//! limits (pet/gadget hold two).

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

use serde::Deserialize;

/// File name of the compatibility table inside a Lunar install.
pub const COMPAT_FILE: &str = "compat.json";
/// Slot that holds shoulder pets (`limit: 2`).
pub const PET_SLOT: &str = "pet";
/// Slot that holds hand gadgets (`limit: 2`).
pub const GADGET_SLOT: &str = "gadget";
/// Default limit for a slot the table does not describe.
pub const SLOT_LIMIT_DEFAULT: usize = 1;
/// Backstop on regular-expression work per match (pattern tokens x text chars).
pub const MAX_REGEX_WORK: usize = 1_000_000;

/// Which compatibility schema a table was written in.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum CompatSchema {
    /// `presets` with `parent`/`compatible`/`incompatible` matchers.
    #[default]
    LegacyPresets,
    /// `slots` / `default_slots` / `presets` with slot lists.
    SlotPresets,
}

impl CompatSchema {
    pub fn label(self) -> &'static str {
        match self {
            Self::LegacyPresets => "legacy-presets",
            Self::SlotPresets => "slot-presets",
        }
    }
}

/// Why a compatibility table could not be used.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CompatError {
    /// The file could not be read.
    Io { path: PathBuf, error: String },
    /// The file is not valid JSON of the expected shape.
    Json { path: PathBuf, error: String },
    /// Neither schema marker was present.
    UnknownSchema,
    /// A legacy and a slot snapshot were mixed in one input.
    MixedSchema { detail: String },
    /// Two presets share a name.
    DuplicatePreset { name: String },
    /// A preset names a parent that is not in the file.
    UnknownParent { preset: String, parent: String },
    /// The parent graph has a cycle.
    PresetCycle { preset: String },
    /// A matcher string is not `type:`, `cosmetic:` or `regex:`.
    BadMatcher { matcher: String },
    /// A preset name was referenced but is not defined.
    UnresolvedPreset { preset: String },
}

impl fmt::Display for CompatError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io { path, error } => {
                write!(f, "cannot read compatibility table {}: {error}", path.display())
            }
            Self::Json { path, error } => {
                write!(f, "invalid compatibility table {}: {error}", path.display())
            }
            Self::UnknownSchema => f.write_str(
                "compatibility table has no recognizable schema (neither legacy preset matchers nor slot tables)",
            ),
            Self::MixedSchema { detail } => {
                write!(f, "mixed compatibility snapshots: {detail}")
            }
            Self::DuplicatePreset { name } => write!(f, "duplicate compatibility preset '{name}'"),
            Self::UnknownParent { preset, parent } => {
                write!(f, "preset '{preset}' names unknown parent '{parent}'")
            }
            Self::PresetCycle { preset } => {
                write!(f, "compatibility preset graph has a cycle at '{preset}'")
            }
            Self::BadMatcher { matcher } => write!(
                f,
                "invalid compatibility matcher '{matcher}' (expected type:, cosmetic: or regex:)"
            ),
            Self::UnresolvedPreset { preset } => {
                write!(f, "cosmetic references compatibility preset '{preset}' which is not defined")
            }
        }
    }
}

impl std::error::Error for CompatError {}

/// One legacy matcher string.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Matcher {
    /// `type:<category>`, matched against the cosmetic category (case-insensitive).
    Category(String),
    /// `cosmetic:<id>`, matched against the cosmetic id.
    Cosmetic(i64),
    /// `regex:<pattern>` matched against category, name and id text.
    Regex(String),
}

impl Matcher {
    /// Parse one matcher string; anything with an unknown prefix is an error.
    pub fn parse(raw: &str) -> Result<Self, CompatError> {
        let raw = raw.trim();
        let bad = || CompatError::BadMatcher {
            matcher: raw.to_string(),
        };
        if let Some(rest) = raw.strip_prefix("type:") {
            let rest = rest.trim();
            if rest.is_empty() {
                return Err(bad());
            }
            Ok(Self::Category(rest.to_ascii_lowercase()))
        } else if let Some(rest) = raw.strip_prefix("cosmetic:") {
            rest.trim().parse::<i64>().map(Self::Cosmetic).map_err(|_| bad())
        } else if let Some(rest) = raw.strip_prefix("regex:") {
            if rest.is_empty() {
                return Err(bad());
            }
            Ok(Self::Regex(rest.to_string()))
        } else {
            Err(bad())
        }
    }

    /// True when `profile` matches this matcher.
    pub fn matches(&self, profile: &CosmeticProfile) -> bool {
        match self {
            Self::Category(category) => profile.category.eq_ignore_ascii_case(category),
            Self::Cosmetic(id) => profile.id == *id,
            Self::Regex(pattern) => {
                simple_regex_matches(pattern, &profile.category)
                    || simple_regex_matches(pattern, &profile.name)
                    || simple_regex_matches(pattern, &profile.id.to_string())
            }
        }
    }
}

/// One token of the small regex subset (`^ $ . *` and escapes; everything else
/// is literal).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RegexToken {
    Literal(char),
    Any,
    ZeroOrMore(char),
    ZeroOrMoreAny,
}

/// Tokenise the supported regex subset. `^`/`$` anchor only at the ends.
fn tokenize_pattern(pattern: &str) -> (bool, bool, Vec<RegexToken>) {
    let chars: Vec<char> = pattern.chars().collect();
    let start_anchor = chars.first() == Some(&'^');
    let end_anchor = chars.last() == Some(&'$') && (!start_anchor || chars.len() > 1);
    let begin = usize::from(start_anchor);
    let end = if end_anchor { chars.len() - 1 } else { chars.len() };
    let mut tokens = Vec::new();
    let mut i = begin;
    while i < end {
        match chars[i] {
            '\\' => {
                if i + 1 < end {
                    tokens.push(RegexToken::Literal(chars[i + 1]));
                    i += 2;
                } else {
                    tokens.push(RegexToken::Literal('\\'));
                    i += 1;
                }
            }
            '.' => {
                if i + 1 < end && chars[i + 1] == '*' {
                    tokens.push(RegexToken::ZeroOrMoreAny);
                    i += 2;
                } else {
                    tokens.push(RegexToken::Any);
                    i += 1;
                }
            }
            '*' => {
                match tokens.pop() {
                    Some(RegexToken::Literal(previous)) => {
                        tokens.push(RegexToken::ZeroOrMore(previous))
                    }
                    Some(RegexToken::Any) => tokens.push(RegexToken::ZeroOrMoreAny),
                    Some(other) => {
                        tokens.push(other);
                        tokens.push(RegexToken::Literal('*'));
                    }
                    None => tokens.push(RegexToken::Literal('*')),
                }
                i += 1;
            }
            other => {
                tokens.push(RegexToken::Literal(other));
                i += 1;
            }
        }
    }
    (start_anchor, end_anchor, tokens)
}

/// Match `text` against the supported regex subset: literals, `.`, `*`, `^`, `$`
/// and backslash escapes. Other regex metacharacters are literal. Bounded by
/// [`MAX_REGEX_WORK`]; over budget is a non-match (fail closed).
pub fn simple_regex_matches(pattern: &str, text: &str) -> bool {
    let (start_anchor, end_anchor, pattern_tokens) = tokenize_pattern(pattern);
    let text: Vec<char> = text.chars().collect();
    let mut tokens = Vec::with_capacity(pattern_tokens.len() + 2);
    if !start_anchor {
        tokens.push(RegexToken::ZeroOrMoreAny);
    }
    tokens.extend(pattern_tokens);
    if !end_anchor {
        tokens.push(RegexToken::ZeroOrMoreAny);
    }
    if tokens.len().saturating_mul(text.len().saturating_add(1)) > MAX_REGEX_WORK {
        return false;
    }
    let n = text.len();
    let mut dp = vec![false; n + 1];
    dp[0] = true;
    for token in tokens {
        let mut next = vec![false; n + 1];
        match token {
            RegexToken::ZeroOrMoreAny => {
                let mut carry = false;
                for slot in 0..=n {
                    carry = carry || dp[slot];
                    next[slot] = carry;
                }
            }
            RegexToken::ZeroOrMore(wanted) => {
                next[0] = dp[0];
                for slot in 1..=n {
                    next[slot] = dp[slot] || (next[slot - 1] && text[slot - 1] == wanted);
                }
            }
            RegexToken::Literal(wanted) => {
                for slot in 1..=n {
                    next[slot] = dp[slot - 1] && text[slot - 1] == wanted;
                }
            }
            RegexToken::Any => {
                for slot in 1..=n {
                    next[slot] = dp[slot - 1];
                }
            }
        }
        dp = next;
    }
    dp[n]
}

/// One entry of a `slots` table.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SlotRule {
    /// Human description from the file.
    pub description: String,
    /// How many items may occupy the slot at once.
    pub limit: usize,
}

impl SlotRule {
    pub fn new(description: impl Into<String>, limit: Option<usize>) -> Self {
        Self {
            description: description.into(),
            limit: limit.unwrap_or(SLOT_LIMIT_DEFAULT).max(SLOT_LIMIT_DEFAULT),
        }
    }
}

/// What one preset says, in whichever schema it came from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PresetRule {
    /// Legacy DAG result: matchers that admit and matchers that deny.
    Legacy {
        allowed: BTreeSet<Matcher>,
        denied: BTreeSet<Matcher>,
    },
    /// Slot preset: the slots the preset reserves.
    Slots { slots: Vec<String> },
}

impl PresetRule {
    pub fn is_legacy(&self) -> bool {
        matches!(self, Self::Legacy { .. })
    }

    pub fn slots(&self) -> &[String] {
        match self {
            Self::Slots { slots } => slots,
            Self::Legacy { .. } => &[],
        }
    }
}

/// A parsed `compat.json` in a unified model.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompatSnapshot {
    schema: CompatSchema,
    slots: BTreeMap<String, SlotRule>,
    default_slots: BTreeMap<String, Vec<String>>,
    presets: BTreeMap<String, PresetRule>,
}

impl Default for CompatSnapshot {
    fn default() -> Self {
        Self {
            schema: CompatSchema::LegacyPresets,
            slots: BTreeMap::new(),
            default_slots: BTreeMap::new(),
            presets: BTreeMap::new(),
        }
    }
}

impl CompatSnapshot {
    /// Load `<path>` (normally a `compat.json`).
    pub fn load(path: &Path) -> Result<Self, CompatError> {
        let text = fs::read_to_string(path).map_err(|error| CompatError::Io {
            path: path.to_path_buf(),
            error: error.to_string(),
        })?;
        Self::from_json_str(path, &text)
    }

    /// Parse a compatibility table, detecting (and rejecting) mixed schemas.
    pub fn from_json_str(path: &Path, text: &str) -> Result<Self, CompatError> {
        let text = text.strip_prefix('\u{feff}').unwrap_or(text);
        let json = |error: serde_json::Error| CompatError::Json {
            path: path.to_path_buf(),
            error: error.to_string(),
        };
        let value: serde_json::Value = serde_json::from_str(text).map_err(json)?;
        Self::from_json_value(&value).map_err(|error| match error {
            CompatError::Json { error, .. } => CompatError::Json {
                path: path.to_path_buf(),
                error,
            },
            other => other,
        })
    }

    /// Parse from an already-decoded JSON value (see [`Self::from_json_str`]).
    pub fn from_json_value(value: &serde_json::Value) -> Result<Self, CompatError> {
        let object = value.as_object().ok_or_else(|| CompatError::Json {
            path: PathBuf::new(),
            error: "expected a JSON object".to_string(),
        })?;
        let raw: RawCompatFile =
            serde_json::from_value(value.clone()).map_err(|error| CompatError::Json {
                path: PathBuf::new(),
                error: error.to_string(),
            })?;
        let _ = object;

        let raw_presets = raw.presets.unwrap_or_default();
        let has_slot_table = raw.slots.is_some() || raw.default_slots.is_some();
        let mut legacy_shape = false;
        let mut slot_shape = false;
        for preset in &raw_presets {
            let legacy = preset.parent.is_some()
                || preset.compatible.is_some()
                || preset.incompatible.is_some();
            let slots = preset.slots.is_some();
            if legacy && slots {
                return Err(CompatError::MixedSchema {
                    detail: format!(
                        "preset '{}' carries both legacy matchers and a slot list",
                        preset.name.as_deref().unwrap_or("?")
                    ),
                });
            }
            legacy_shape |= legacy;
            slot_shape |= slots;
        }
        if has_slot_table && legacy_shape {
            return Err(CompatError::MixedSchema {
                detail: "slot tables next to legacy preset matchers".to_string(),
            });
        }
        if legacy_shape && slot_shape {
            return Err(CompatError::MixedSchema {
                detail: "some presets use matchers and others use slot lists".to_string(),
            });
        }
        let schema = if has_slot_table || slot_shape {
            CompatSchema::SlotPresets
        } else if legacy_shape || !raw_presets.is_empty() {
            CompatSchema::LegacyPresets
        } else {
            return Err(CompatError::UnknownSchema);
        };

        let mut snapshot = Self {
            schema,
            ..Self::default()
        };
        if let Some(slots) = raw.slots {
            snapshot.slots = parse_slots(&slots)?;
        }
        if let Some(defaults) = raw.default_slots {
            snapshot.default_slots = parse_default_slots(&defaults)?;
        }
        match schema {
            CompatSchema::LegacyPresets => snapshot.presets = compile_legacy(&raw_presets)?,
            CompatSchema::SlotPresets => snapshot.presets = compile_slot_presets(&raw_presets)?,
        }
        Ok(snapshot)
    }

    pub fn schema(&self) -> CompatSchema {
        self.schema
    }

    /// Every preset name, sorted.
    pub fn preset_names(&self) -> impl Iterator<Item = &str> {
        self.presets.keys().map(String::as_str)
    }

    pub fn preset(&self, name: &str) -> Option<&PresetRule> {
        self.presets.get(name)
    }

    /// Every slot name in the table, sorted.
    pub fn slot_names(&self) -> impl Iterator<Item = &str> {
        self.slots.keys().map(String::as_str)
    }

    pub fn slot_rule(&self, slot: &str) -> Option<&SlotRule> {
        self.slots.get(&slot.trim().to_ascii_lowercase())
    }

    /// Limit for a (possibly templated) slot: the table's `limit`, else one.
    pub fn slot_limit(&self, slot: &str) -> usize {
        let slot = slot.trim().to_ascii_lowercase();
        if let Some(rule) = self.slots.get(&slot) {
            return rule.limit;
        }
        // A concrete held slot resolves through its family template.
        for (name, rule) in &self.slots {
            if let Some(prefix) = name.strip_suffix("{material}") {
                if slot.starts_with(prefix) {
                    return rule.limit;
                }
            }
        }
        SLOT_LIMIT_DEFAULT
    }

    pub fn default_slots_for(&self, category: &str) -> &[String] {
        self.default_slots
            .get(&category.trim().to_ascii_lowercase())
            .map(Vec::as_slice)
            .unwrap_or(&[])
    }

    /// Slots a cosmetic occupies: its own `slots[]`, else the category's
    /// `default_slots`, with `{material}` templates expanded when the item
    /// names a material. De-duplicated, order preserved.
    pub fn effective_slots(&self, profile: &CosmeticProfile) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        let mut seen: BTreeSet<String> = BTreeSet::new();
        let push = |raw: &str, out: &mut Vec<String>, seen: &mut BTreeSet<String>| {
            let slot = expand_slot_template(raw, profile.item_material.as_deref());
            if !slot.is_empty() && seen.insert(slot.clone()) {
                out.push(slot);
            }
        };
        for slot in &profile.slots {
            push(slot, &mut out, &mut seen);
        }
        if out.is_empty() {
            for slot in self.default_slots_for(&profile.category) {
                push(slot, &mut out, &mut seen);
            }
        }
        out
    }

    /// True when `preset` admits `profile`.
    ///
    /// - Legacy: any allowed matcher matches and no denied matcher matches.
    /// - Slots: the cosmetic occupies at least one slot the preset reserves.
    pub fn preset_admits(
        &self,
        preset: &str,
        profile: &CosmeticProfile,
    ) -> Result<bool, CompatError> {
        let rule = self
            .presets
            .get(preset)
            .ok_or_else(|| CompatError::UnresolvedPreset {
                preset: preset.to_string(),
            })?;
        Ok(match rule {
            PresetRule::Legacy { allowed, denied } => {
                !denied.iter().any(|matcher| matcher.matches(profile))
                    && allowed.iter().any(|matcher| matcher.matches(profile))
            }
            PresetRule::Slots { slots } => {
                let occupied = self.effective_slots(profile);
                slots.iter().any(|slot| occupied.contains(slot))
            }
        })
    }

    /// Join a catalogue entry (`slots[]` + optional `compatibilityPreset`) with
    /// this table, failing on a mixed snapshot instead of returning a partial
    /// slot list.
    pub fn resolve_catalog_entry(
        &self,
        entry: &CatalogCompatEntry,
    ) -> Result<Vec<String>, CompatError> {
        if self.schema == CompatSchema::LegacyPresets && !entry.slots.is_empty() {
            return Err(CompatError::MixedSchema {
                detail: format!(
                    "catalogue entry {} carries slots[] but compat.json is the legacy preset DAG",
                    entry.cosmetic_id
                ),
            });
        }
        let mut out: Vec<String> = entry
            .slots
            .iter()
            .map(|slot| slot.trim().to_ascii_lowercase())
            .filter(|slot| !slot.is_empty())
            .collect();
        if let Some(name) = &entry.compatibility_preset {
            match self.presets.get(name) {
                Some(PresetRule::Slots { slots }) => {
                    for slot in slots {
                        if !out.contains(slot) {
                            out.push(slot.clone());
                        }
                    }
                }
                Some(PresetRule::Legacy { .. }) => {
                    return Err(CompatError::MixedSchema {
                        detail: format!(
                            "catalogue entry {} uses compatibilityPreset '{name}' but compat.json defines it as a legacy matcher preset",
                            entry.cosmetic_id
                        ),
                    });
                }
                None => {
                    return Err(CompatError::UnresolvedPreset {
                        preset: name.clone(),
                    })
                }
            }
        }
        Ok(out)
    }

    /// Pairwise conflict between two equipped cosmetics, in `method22` order:
    /// hat height stacking, backpack vs cloak, same category (pet and held-item
    /// exceptions), emote dependency groups, then shared slots.
    pub fn pair_conflict(
        &self,
        a: &CosmeticProfile,
        b: &CosmeticProfile,
        limits: &ConflictLimits,
    ) -> Option<ConflictReason> {
        if a.id == b.id && a.id != 0 {
            return Some(ConflictReason::SameCosmetic { id: a.id });
        }
        if let (Some(left), Some(right)) = (&a.emote_group, &b.emote_group) {
            if left != right {
                return Some(ConflictReason::EmoteGroup {
                    group: right.clone(),
                });
            }
        }
        if a.render == RenderType::Hat
            && b.render == RenderType::Hat
            && !HeightOffsetModule::stack_ok(&a.height_offset, &b.height_offset)
        {
            return Some(ConflictReason::HatHeightStacking {
                left: a.id,
                right: b.id,
            });
        }
        if is_backpack_cloak(a, b) || is_backpack_cloak(b, a) {
            return Some(ConflictReason::BackpackCloak {
                backpack: if a.is_backpack() { a.id } else { b.id },
                cloak: if a.is_cloak() { a.id } else { b.id },
            });
        }
        if a.category.eq_ignore_ascii_case(&b.category) {
            let category = a.category.trim().to_ascii_lowercase();
            let exempt = is_pet_like(&category)
                || (is_held_item_category(&category) && held_material_equal(a, b));
            if !exempt {
                return Some(ConflictReason::SameCategory {
                    category,
                    left: a.id,
                    right: b.id,
                });
            }
        }
        let a_slots = self.effective_slots(a);
        let b_slots = self.effective_slots(b);
        for slot in &a_slots {
            if b_slots.iter().any(|other| other == slot) && limits.slot_limit(slot) <= 1 {
                return Some(ConflictReason::SameSlot { slot: slot.clone() });
            }
        }
        None
    }
}

/// Catalogue-side fields that participate in compatibility resolution.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CatalogCompatEntry {
    pub cosmetic_id: i64,
    pub name: String,
    pub category: String,
    /// The entry's own `slots[]`.
    pub slots: Vec<String>,
    /// The entry's `compatibilityPreset` (current schema only).
    pub compatibility_preset: Option<String>,
}

/// Render family a cosmetic is drawn as (`CosmeticType`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum RenderType {
    Hat,
    Cloak,
    Bodywear,
    Wings,
    #[default]
    Geckolib,
}

impl RenderType {
    /// `renderAs` for a category, from the `CosmeticCategoryType` tree.
    pub fn for_category(category: &str) -> Self {
        match category.trim().to_ascii_lowercase().as_str() {
            "hat" | "bandanna" | "glasses" | "mask" => Self::Hat,
            "cloak" => Self::Cloak,
            "dragon_wings" | "wings" => Self::Wings,
            "pet" | "companion" | "item" | "sword" | "pickaxe" | "axe" | "shovel" | "hoe"
            | "hand" | "wristwear" | "shields" | "dev_cosmetics" => Self::Geckolib,
            _ => Self::Bodywear,
        }
    }
}

/// One cosmetic as the conflict engine sees it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CosmeticProfile {
    pub id: i64,
    pub name: String,
    pub category: String,
    pub render: RenderType,
    /// Declared slots (may be templated, e.g. `held_sword_{material}`).
    pub slots: Vec<String>,
    /// Held-item material (`WOOD`, `IRON`, ...).
    pub item_material: Option<String>,
    /// Height-offset module of a hat, if any.
    pub height_offset: HeightOffsetModule,
    /// Emote dependency group, if the cosmetic is an emote.
    pub emote_group: Option<String>,
}

impl CosmeticProfile {
    pub fn new(id: i64, name: impl Into<String>, category: impl Into<String>) -> Self {
        let category = category.into();
        Self {
            id,
            name: name.into(),
            render: RenderType::for_category(&category),
            category,
            ..Self::default()
        }
    }

    pub fn with_slots(mut self, slots: &[&str]) -> Self {
        self.slots = slots.iter().map(|slot| slot.to_string()).collect();
        self
    }

    pub fn with_material(mut self, material: impl Into<String>) -> Self {
        self.item_material = Some(material.into());
        self
    }

    pub fn with_height_offset(mut self, module: HeightOffsetModule) -> Self {
        self.height_offset = module;
        self
    }

    pub fn with_emote_group(mut self, group: impl Into<String>) -> Self {
        self.emote_group = Some(group.into());
        self
    }

    pub fn is_pet(&self) -> bool {
        self.category.eq_ignore_ascii_case(PET_SLOT)
    }

    pub fn is_gadget(&self) -> bool {
        self.category.eq_ignore_ascii_case(GADGET_SLOT)
    }

    pub fn is_backpack(&self) -> bool {
        self.category.eq_ignore_ascii_case("backpack")
    }

    pub fn is_cloak(&self) -> bool {
        self.category.eq_ignore_ascii_case("cloak")
    }

    pub fn is_held_item(&self) -> bool {
        is_held_item_category(&self.category)
    }
}

fn is_pet_like(category: &str) -> bool {
    category.eq_ignore_ascii_case(PET_SLOT) || category.eq_ignore_ascii_case(GADGET_SLOT)
}

/// Categories in `HELD_ITEM_COSMETICS`.
pub const HELD_ITEM_CATEGORIES: [&str; 8] = [
    "shields", "item", "sword", "pickaxe", "axe", "shovel", "hoe", "hand",
];

pub fn is_held_item_category(category: &str) -> bool {
    HELD_ITEM_CATEGORIES
        .iter()
        .any(|known| known.eq_ignore_ascii_case(category.trim()))
}

fn held_material_equal(a: &CosmeticProfile, b: &CosmeticProfile) -> bool {
    match (&a.item_material, &b.item_material) {
        (Some(left), Some(right)) => left.eq_ignore_ascii_case(right),
        _ => false,
    }
}

fn is_backpack_cloak(a: &CosmeticProfile, b: &CosmeticProfile) -> bool {
    a.is_backpack() && b.is_cloak()
}

/// A height-offset module attached to a hat (`HeightOffsetModuleType`).
///
/// `stacks_with` is the set of module names this one reports as stackable
/// (`method3(other)`); the hat rule passes when either side reports the other
/// (`a.method3(b) || b.method3(a)`). An empty module stacks with nothing, so
/// two plain hats conflict.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HeightOffsetModule {
    pub kind: String,
    pub stacks_with: BTreeSet<String>,
}

impl HeightOffsetModule {
    pub fn none() -> Self {
        Self::default()
    }

    pub fn new(kind: impl Into<String>) -> Self {
        Self {
            kind: kind.into(),
            stacks_with: BTreeSet::new(),
        }
    }

    pub fn with_stacking(mut self, other: impl Into<String>) -> Self {
        self.stacks_with.insert(other.into());
        self
    }

    /// This module's `method3(other)` answer.
    pub fn allows(&self, other: &Self) -> bool {
        !self.kind.is_empty() && self.stacks_with.contains(&other.kind)
    }

    /// `a.method3(b) || b.method3(a)`.
    pub fn stack_ok(a: &Self, b: &Self) -> bool {
        a.allows(b) || b.allows(a)
    }
}

/// Why two cosmetics cannot be equipped together.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConflictReason {
    SameCosmetic {
        id: i64,
    },
    HatHeightStacking {
        left: i64,
        right: i64,
    },
    BackpackCloak {
        backpack: i64,
        cloak: i64,
    },
    SameCategory {
        category: String,
        left: i64,
        right: i64,
    },
    EmoteGroup {
        group: String,
    },
    SameSlot {
        slot: String,
    },
    /// The slot's limit was already reached (pet/gadget).
    SlotLimit {
        slot: String,
        limit: usize,
    },
}

impl fmt::Display for ConflictReason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::SameCosmetic { id } => write!(f, "cosmetic {id} is already equipped"),
            Self::HatHeightStacking { left, right } => {
                write!(f, "hats {left} and {right} do not stack")
            }
            Self::BackpackCloak { backpack, cloak } => {
                write!(f, "backpack {backpack} conflicts with cloak {cloak}")
            }
            Self::SameCategory {
                category,
                left,
                right,
            } => write!(f, "{category} items {left} and {right} conflict"),
            Self::EmoteGroup { group } => write!(f, "emote group '{group}' conflicts"),
            Self::SameSlot { slot } => write!(f, "slot '{slot}' is already occupied"),
            Self::SlotLimit { slot, limit } => write!(f, "slot '{slot}' is full (limit {limit})"),
        }
    }
}

/// Per-slot limits used by conflict queries.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConflictLimits {
    pub pet: usize,
    pub gadget: usize,
    pub slots: BTreeMap<String, usize>,
}

impl Default for ConflictLimits {
    fn default() -> Self {
        Self {
            pet: 2,
            gadget: 2,
            slots: BTreeMap::new(),
        }
    }
}

impl ConflictLimits {
    /// Limits from the parsed table (pet/gadget defaults when absent).
    pub fn from_compat(compat: &CompatSnapshot) -> Self {
        let mut limits = Self::default();
        for (name, rule) in &compat.slots {
            limits.slots.insert(name.clone(), rule.limit);
        }
        if let Some(limit) = limits.slots.get(PET_SLOT) {
            limits.pet = *limit;
        }
        if let Some(limit) = limits.slots.get(GADGET_SLOT) {
            limits.gadget = *limit;
        }
        limits
    }

    /// How many items `slot` holds; held material slots are one each.
    pub fn slot_limit(&self, slot: &str) -> usize {
        let slot = slot.trim().to_ascii_lowercase();
        if let Some(limit) = self.slots.get(&slot) {
            return *limit;
        }
        for (name, limit) in &self.slots {
            if let Some(prefix) = name.strip_suffix("{material}") {
                if slot.starts_with(prefix) {
                    return *limit;
                }
            }
        }
        match slot.as_str() {
            PET_SLOT => self.pet,
            GADGET_SLOT => self.gadget,
            _ => SLOT_LIMIT_DEFAULT,
        }
    }
}

/// Expand a `{material}` slot template for an item that names a material.
pub fn expand_slot_template(slot: &str, material: Option<&str>) -> String {
    let slot = slot.trim().to_ascii_lowercase();
    match (slot.strip_suffix("{material}"), material) {
        (Some(prefix), Some(material)) if !material.trim().is_empty() => {
            format!("{prefix}{}", material.trim().to_ascii_lowercase())
        }
        _ => slot,
    }
}

fn parse_slots(value: &serde_json::Value) -> Result<BTreeMap<String, SlotRule>, CompatError> {
    let object = value.as_object().ok_or_else(|| CompatError::Json {
        path: PathBuf::new(),
        error: "'slots' must be an object".to_string(),
    })?;
    let mut out = BTreeMap::new();
    for (name, raw) in object {
        let name = name.trim().to_ascii_lowercase();
        if name.is_empty() {
            return Err(CompatError::Json {
                path: PathBuf::new(),
                error: "slot name is empty".to_string(),
            });
        }
        let rule = match raw {
            serde_json::Value::String(description) => {
                SlotRule::new(description.clone(), None)
            }
            serde_json::Value::Object(fields) => {
                let description = fields
                    .get("description")
                    .and_then(serde_json::Value::as_str)
                    .unwrap_or_default()
                    .to_string();
                let limit = match fields.get("limit") {
                    None | Some(serde_json::Value::Null) => None,
                    Some(value) => {
                        let number = value.as_u64().ok_or_else(|| CompatError::Json {
                            path: PathBuf::new(),
                            error: format!("slot '{name}' limit must be a non-negative integer"),
                        })?;
                        Some(usize::try_from(number).unwrap_or(usize::MAX).max(1))
                    }
                };
                SlotRule::new(description, limit)
            }
            _ => {
                return Err(CompatError::Json {
                    path: PathBuf::new(),
                    error: format!("slot '{name}' must be an object or a description string"),
                })
            }
        };
        out.insert(name, rule);
    }
    Ok(out)
}

fn parse_default_slots(value: &serde_json::Value) -> Result<BTreeMap<String, Vec<String>>, CompatError> {
    let object = value.as_object().ok_or_else(|| CompatError::Json {
        path: PathBuf::new(),
        error: "'default_slots' must be an object".to_string(),
    })?;
    let mut out = BTreeMap::new();
    for (category, raw) in object {
        let list = raw.as_array().ok_or_else(|| CompatError::Json {
            path: PathBuf::new(),
            error: format!("default_slots['{category}'] must be an array"),
        })?;
        let mut slots = Vec::with_capacity(list.len());
        for slot in list {
            let slot = slot.as_str().ok_or_else(|| CompatError::Json {
                path: PathBuf::new(),
                error: format!("default_slots['{category}'] entries must be strings"),
            })?;
            slots.push(slot.trim().to_ascii_lowercase());
        }
        out.insert(category.trim().to_ascii_lowercase(), slots);
    }
    Ok(out)
}

fn compile_slot_presets(
    presets: &[RawPreset],
) -> Result<BTreeMap<String, PresetRule>, CompatError> {
    let mut out = BTreeMap::new();
    for preset in presets {
        let name = preset
            .name
            .clone()
            .unwrap_or_default()
            .trim()
            .to_string();
        if name.is_empty() {
            return Err(CompatError::Json {
                path: PathBuf::new(),
                error: "slot preset without a name".to_string(),
            });
        }
        if out.contains_key(&name) {
            return Err(CompatError::DuplicatePreset { name });
        }
        let slots = preset
            .slots
            .clone()
            .unwrap_or_default()
            .iter()
            .map(|slot| slot.trim().to_ascii_lowercase())
            .filter(|slot| !slot.is_empty())
            .collect();
        out.insert(name, PresetRule::Slots { slots });
    }
    Ok(out)
}

/// Compile the legacy preset DAG iteratively (hostile depth cannot overflow
/// the stack) with an explicit cycle check.
fn compile_legacy(presets: &[RawPreset]) -> Result<BTreeMap<String, PresetRule>, CompatError> {
    let mut by_name: BTreeMap<String, &RawPreset> = BTreeMap::new();
    for preset in presets {
        let name = preset
            .name
            .clone()
            .unwrap_or_default()
            .trim()
            .to_string();
        if name.is_empty() {
            return Err(CompatError::Json {
                path: PathBuf::new(),
                error: "legacy preset without a name".to_string(),
            });
        }
        if by_name.insert(name.clone(), preset).is_some() {
            return Err(CompatError::DuplicatePreset { name });
        }
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum State {
        Visiting,
        Done,
    }
    let mut state: BTreeMap<String, State> = BTreeMap::new();
    let mut compiled: BTreeMap<String, PresetRule> = BTreeMap::new();
    for root in by_name.keys() {
        if state.get(root) == Some(&State::Done) {
            continue;
        }
        let mut stack: Vec<(String, bool)> = vec![(root.clone(), false)];
        while let Some((name, exiting)) = stack.pop() {
            if exiting {
                let raw = by_name[&name];
                let mut allowed: BTreeSet<Matcher> = BTreeSet::new();
                let mut denied: BTreeSet<Matcher> = BTreeSet::new();
                if let Some(parent) = raw.parent.as_deref() {
                    let parent = parent.trim();
                    match compiled.get(parent) {
                        Some(PresetRule::Legacy {
                            allowed: pa,
                            denied: pd,
                        }) => {
                            allowed = pa.clone();
                            denied = pd.clone();
                        }
                        Some(_) => {
                            return Err(CompatError::MixedSchema {
                                detail: format!("preset '{name}' inherits from slot preset '{parent}'"),
                            })
                        }
                        None => {
                            return Err(CompatError::UnknownParent {
                                preset: name,
                                parent: parent.to_string(),
                            })
                        }
                    }
                }
                for matcher in raw.compatible.as_deref().unwrap_or_default() {
                    let matcher = Matcher::parse(matcher)?;
                    denied.remove(&matcher);
                    allowed.insert(matcher);
                }
                for matcher in raw.incompatible.as_deref().unwrap_or_default() {
                    let matcher = Matcher::parse(matcher)?;
                    allowed.remove(&matcher);
                    denied.insert(matcher);
                }
                compiled.insert(name.clone(), PresetRule::Legacy { allowed, denied });
                state.insert(name, State::Done);
                continue;
            }
            match state.get(&name) {
                Some(State::Done) => continue,
                Some(State::Visiting) => return Err(CompatError::PresetCycle { preset: name }),
                _ => {}
            }
            state.insert(name.clone(), State::Visiting);
            stack.push((name.clone(), true));
            if let Some(parent) = by_name[&name].parent.as_deref() {
                let parent = parent.trim().to_string();
                if !by_name.contains_key(&parent) {
                    return Err(CompatError::UnknownParent {
                        preset: name,
                        parent,
                    });
                }
                match state.get(&parent) {
                    Some(State::Visiting) => return Err(CompatError::PresetCycle { preset: parent }),
                    Some(State::Done) => {}
                    _ => stack.push((parent, false)),
                }
            }
        }
    }
    Ok(compiled)
}

/// Tolerant wire shape for one preset entry.
#[derive(Debug, Default, Deserialize)]
struct RawPreset {
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    parent: Option<String>,
    #[serde(default)]
    compatible: Option<Vec<String>>,
    #[serde(default)]
    incompatible: Option<Vec<String>>,
    #[serde(default)]
    slots: Option<Vec<String>>,
}

/// Tolerant top-level wire shape; unknown keys are ignored.
#[derive(Debug, Default, Deserialize)]
struct RawCompatFile {
    #[serde(default)]
    slots: Option<serde_json::Value>,
    #[serde(default, rename = "default_slots")]
    default_slots: Option<serde_json::Value>,
    #[serde(default)]
    presets: Option<Vec<RawPreset>>,
}

#[cfg(test)]
mod tests {
    use super::*;

    const LEGACY: &str = r#"{
        "presets": [
            {"name": "allow_all", "compatible": ["type:suits", "type:hat", "type:cloak"]},
            {"name": "disallow_headwear", "parent": "allow_all",
             "incompatible": ["type:hat"]},
            {"name": "suits_only", "parent": "allow_all",
             "compatible": ["type:suits"], "incompatible": ["type:hat", "type:cloak"]},
            {"name": "regex_ids", "parent": "allow_all", "incompatible": ["regex:^hat_.*"]},
            {"name": "by_id", "compatible": ["cosmetic:42"]}
        ]
    }"#;

    const SLOTS: &str = r#"{
        "slots": {
            "head": {"description": "Top and sides of the head"},
            "pet": {"description": "Shoulder pets", "limit": 2},
            "held_sword_{material}": {"description": "Sword skins"}
        },
        "default_slots": {"hat": ["head"], "suits": ["body_upper", "body_lower"]},
        "presets": [
            {"name": "suits_full_coverage", "slots": ["head", "face", "chest"]},
            {"name": "headwear_full", "slots": ["head", "eyes", "face"]}
        ]
    }"#;

    fn parse(text: &str) -> CompatSnapshot {
        CompatSnapshot::from_json_str(Path::new("compat.json"), text).unwrap()
    }

    fn profile(category: &str) -> CosmeticProfile {
        CosmeticProfile::new(1, "item", category)
    }

    #[test]
    fn parses_legacy_dag_with_inheritance_and_overrides() {
        let compat = parse(LEGACY);
        assert_eq!(compat.schema(), CompatSchema::LegacyPresets);
        assert_eq!(compat.preset_names().count(), 5);
        assert!(compat.slot_names().next().is_none());

        let hat = profile("hat");
        let cloak = profile("cloak");
        let suits = profile("suits");
        assert!(compat.preset_admits("allow_all", &hat).unwrap());
        assert!(!compat.preset_admits("disallow_headwear", &hat).unwrap());
        assert!(compat.preset_admits("disallow_headwear", &cloak).unwrap());
        // Child compatible overrides the parent denial, own incompatible wins.
        assert!(compat.preset_admits("suits_only", &suits).unwrap());
        assert!(!compat.preset_admits("suits_only", &hat).unwrap());
        assert!(!compat.preset_admits("suits_only", &cloak).unwrap());
        // A preset without a parent starts from nothing.
        assert!(compat.preset_admits("by_id", &CosmeticProfile::new(42, "x", "hat")).unwrap());
        assert!(!compat.preset_admits("by_id", &CosmeticProfile::new(7, "x", "hat")).unwrap());
        assert_eq!(
            compat.preset_admits("nope", &hat),
            Err(CompatError::UnresolvedPreset {
                preset: "nope".to_string()
            })
        );
    }

    #[test]
    fn legacy_regex_matcher_supports_anchors_dot_and_star() {
        let compat = parse(LEGACY);
        let hat = CosmeticProfile::new(5, "hat_red", "hat");
        assert!(!compat.preset_admits("regex_ids", &hat).unwrap());
        let cloak = CosmeticProfile::new(5, "cloak_red", "cloak");
        assert!(compat.preset_admits("regex_ids", &cloak).unwrap());

        assert!(simple_regex_matches("^hat.*", "hat_red"));
        assert!(simple_regex_matches("hat", "a_hat_red"));
        assert!(!simple_regex_matches("^hat", "red_hat"));
        assert!(simple_regex_matches("a.c", "abc"));
        assert!(simple_regex_matches("ab*c", "ac"));
        assert!(simple_regex_matches("ab*c", "abbbc"));
        assert!(simple_regex_matches("^$", ""));
        assert!(!simple_regex_matches("^$", "x"));
        // Unsupported metacharacters are literal, not a crash.
        assert!(simple_regex_matches("a+b", "a+b"));
        // Over-budget input is a non-match, never a hang.
        let huge = "x".repeat(MAX_REGEX_WORK);
        assert!(!simple_regex_matches(".*y.*z", &huge));
    }

    #[test]
    fn legacy_graph_errors_fail_closed() {
        let cases = [
            (
                r#"{"presets":[{"name":"a","parent":"b"},{"name":"b","parent":"a"}]}"#,
                "cycle",
            ),
            (
                r#"{"presets":[{"name":"a","parent":"missing"}]}"#,
                "parent",
            ),
            (
                r#"{"presets":[{"name":"a","compatible":["nope:hat"]}]}"#,
                "matcher",
            ),
            (
                r#"{"presets":[{"name":"a"},{"name":"a"}]}"#,
                "duplicate",
            ),
            (r#"{"presets":[{"name":""}]}"#, "name"),
            (r#"{}"#, "schema"),
            (r#"[]"#, "object"),
            (r#"not json"#, "invalid"),
        ];
        for (text, needle) in cases {
            let error = CompatSnapshot::from_json_str(Path::new("compat.json"), text)
                .unwrap_err();
            assert!(
                error.to_string().contains(needle),
                "{text}: expected '{needle}' in '{error}'"
            );
        }
    }

    #[test]
    fn parses_slot_schema_with_limits_and_defaults() {
        let compat = parse(SLOTS);
        assert_eq!(compat.schema(), CompatSchema::SlotPresets);
        assert_eq!(compat.slot_names().count(), 3);
        assert_eq!(compat.slot_limit("head"), 1);
        assert_eq!(compat.slot_limit("pet"), 2);
        // A concrete held slot resolves through the family template.
        assert_eq!(compat.slot_limit("held_sword_wood"), 1);
        assert_eq!(compat.slot_limit("unknown"), 1);
        assert_eq!(compat.default_slots_for("hat"), &["head".to_string()]);
        assert!(compat.default_slots_for("pet").is_empty());

        let hat = profile("hat");
        assert_eq!(compat.effective_slots(&hat), vec!["head".to_string()]);
        let explicit = CosmeticProfile::new(9, "suit", "suits").with_slots(&["feet"]);
        assert_eq!(compat.effective_slots(&explicit), vec!["feet".to_string()]);
        let sword = CosmeticProfile::new(10, "sword", "sword").with_slots(&["held_sword_{material}"]).with_material("WOOD");
        assert_eq!(compat.effective_slots(&sword), vec!["held_sword_wood".to_string()]);

        assert!(compat.preset_admits("headwear_full", &hat).unwrap());
        assert!(!compat.preset_admits("headwear_full", &profile("cloak")).unwrap());
        let suit = CosmeticProfile::new(11, "suit", "suits").with_slots(&["chest"]);
        assert!(compat.preset_admits("suits_full_coverage", &suit).unwrap());
        let legs = CosmeticProfile::new(12, "legs", "suits").with_slots(&["body_lower"]);
        assert!(!compat.preset_admits("suits_full_coverage", &legs).unwrap());
    }

    #[test]
    fn mixed_snapshots_are_a_clear_error() {
        let cases = [
            // Slot table next to legacy matchers.
            r#"{"slots":{"head":{}},"presets":[{"name":"a","incompatible":["type:hat"]}]}"#,
            // One preset with both shapes.
            r#"{"presets":[{"name":"a","slots":["head"],"compatible":["type:hat"]}]}"#,
            // Matcher preset and slot preset side by side.
            r#"{"presets":[{"name":"a","compatible":["type:hat"]},{"name":"b","slots":["head"]}]}"#,
        ];
        for text in cases {
            assert!(
                matches!(
                    CompatSnapshot::from_json_str(Path::new("compat.json"), text),
                    Err(CompatError::MixedSchema { .. })
                ),
                "must reject mixed {text}"
            );
        }

        // Catalogue-side mixing: slots[] against the legacy DAG.
        let legacy = parse(LEGACY);
        let entry = CatalogCompatEntry {
            cosmetic_id: 1,
            slots: vec!["head".to_string()],
            ..Default::default()
        };
        assert!(matches!(
            legacy.resolve_catalog_entry(&entry),
            Err(CompatError::MixedSchema { .. })
        ));

        // Current compat with a preset the catalogue references but the file lacks.
        let slots = parse(SLOTS);
        let entry = CatalogCompatEntry {
            cosmetic_id: 2,
            compatibility_preset: Some("missing_preset".to_string()),
            ..Default::default()
        };
        assert_eq!(
            slots.resolve_catalog_entry(&entry),
            Err(CompatError::UnresolvedPreset {
                preset: "missing_preset".to_string()
            })
        );

        // Current catalogue entry against the legacy DAG with a legacy preset name.
        let entry = CatalogCompatEntry {
            cosmetic_id: 3,
            compatibility_preset: Some("allow_all".to_string()),
            ..Default::default()
        };
        assert!(matches!(
            legacy.resolve_catalog_entry(&entry),
            Err(CompatError::MixedSchema { .. })
        ));
    }

    #[test]
    fn resolves_catalogue_slots_and_preset_union() {
        let compat = parse(SLOTS);
        let entry = CatalogCompatEntry {
            cosmetic_id: 7,
            name: "Suit".to_string(),
            category: "suits".to_string(),
            slots: vec!["body_upper".to_string()],
            compatibility_preset: Some("headwear_full".to_string()),
        };
        assert_eq!(
            compat.resolve_catalog_entry(&entry).unwrap(),
            vec![
                "body_upper".to_string(),
                "head".to_string(),
                "eyes".to_string(),
                "face".to_string()
            ]
        );
        // No preset: the entry's own slots survive.
        let plain = CatalogCompatEntry {
            slots: vec!["head".to_string()],
            compatibility_preset: None,
            ..entry
        };
        assert_eq!(compat.resolve_catalog_entry(&plain).unwrap(), vec!["head".to_string()]);
    }

    #[test]
    fn hat_stacking_uses_height_offset_modules_either_direction() {
        let compat = parse(SLOTS);
        let limits = ConflictLimits::from_compat(&compat);
        // Both render as HAT but sit on different slots (hat -> head, glasses -> eyes).
        let base = CosmeticProfile::new(1, "hat a", "hat").with_slots(&["head"]);
        let other = CosmeticProfile::new(2, "glasses b", "glasses").with_slots(&["eyes"]);
        // Two plain hats/headwear do not stack.
        assert!(matches!(
            compat.pair_conflict(&base, &other, &limits),
            Some(ConflictReason::HatHeightStacking { .. })
        ));

        let tall = CosmeticProfile {
            height_offset: HeightOffsetModule::new("tall").with_stacking("small"),
            ..base.clone()
        };
        let small = CosmeticProfile {
            height_offset: HeightOffsetModule::new("small"),
            ..other.clone()
        };
        // One side reporting is enough.
        assert!(HeightOffsetModule::stack_ok(&tall.height_offset, &small.height_offset));
        assert_eq!(compat.pair_conflict(&tall, &small, &limits), None);
        // The relation is directional per module but OR-ed by the rule.
        assert!(!HeightOffsetModule::new("small").allows(&HeightOffsetModule::new("tall")));
    }

    #[test]
    fn backpack_and_cloak_conflict_in_either_order() {
        let compat = parse(SLOTS);
        let limits = ConflictLimits::from_compat(&compat);
        let backpack = CosmeticProfile::new(1, "pack", "backpack").with_slots(&["back"]);
        let cloak = CosmeticProfile::new(2, "cloak", "cloak").with_slots(&["cloak"]);
        assert!(matches!(
            compat.pair_conflict(&backpack, &cloak, &limits),
            Some(ConflictReason::BackpackCloak { .. })
        ));
        assert!(matches!(
            compat.pair_conflict(&cloak, &backpack, &limits),
            Some(ConflictReason::BackpackCloak { .. })
        ));
        // Two backpacks conflict by category/slot, not the backpack-cloak rule.
        let other = CosmeticProfile::new(3, "pack 2", "backpack").with_slots(&["back"]);
        assert!(!matches!(
            compat.pair_conflict(&backpack, &other, &limits),
            Some(ConflictReason::BackpackCloak { .. })
        ));
    }

    #[test]
    fn same_category_exceptions_for_pet_and_held_materials() {
        let compat = parse(SLOTS);
        let limits = ConflictLimits::from_compat(&compat);
        let pet_a = CosmeticProfile::new(1, "pet a", "pet").with_slots(&["pet"]);
        let pet_b = CosmeticProfile::new(2, "pet b", "pet").with_slots(&["pet"]);
        // Pets never pair-conflict; the limit is enforced by the equip reconcile.
        assert_eq!(compat.pair_conflict(&pet_a, &pet_b, &limits), None);
        assert_eq!(limits.slot_limit("pet"), 2);

        // Same held category and material: the category rule is exempt, the
        // shared material slot still conflicts.
        let sword_wood = CosmeticProfile::new(10, "wood sword", "sword")
            .with_slots(&["held_sword_{material}"])
            .with_material("WOOD");
        let sword_wood_b = CosmeticProfile::new(11, "wood sword 2", "sword")
            .with_slots(&["held_sword_{material}"])
            .with_material("wood");
        assert!(matches!(
            compat.pair_conflict(&sword_wood, &sword_wood_b, &limits),
            Some(ConflictReason::SameSlot { .. })
        ));
        // Different materials: the category rule conflicts (documented method22).
        let sword_iron = CosmeticProfile::new(12, "iron sword", "sword")
            .with_slots(&["held_sword_{material}"])
            .with_material("IRON");
        assert!(matches!(
            compat.pair_conflict(&sword_wood, &sword_iron, &limits),
            Some(ConflictReason::SameCategory { .. })
        ));
        // Different held categories with the same material do not conflict.
        let hand_wood = CosmeticProfile::new(13, "wood hand", "hand")
            .with_slots(&["held_hand_{material}"])
            .with_material("WOOD");
        assert_eq!(compat.pair_conflict(&sword_wood, &hand_wood, &limits), None);
    }

    #[test]
    fn same_slot_and_emote_group_conflicts() {
        let compat = parse(SLOTS);
        let limits = ConflictLimits::from_compat(&compat);
        let a = CosmeticProfile::new(1, "a", "hat").with_slots(&["head"]);
        let b = CosmeticProfile::new(2, "b", "glasses").with_slots(&["head"]);
        // Both render HAT, so the stacking rule fires before the slot rule.
        assert!(matches!(
            compat.pair_conflict(&a, &b, &limits),
            Some(ConflictReason::HatHeightStacking { .. })
        ));
        let halo = CosmeticProfile::new(3, "halo", "halo").with_slots(&["head"]);
        let aura = CosmeticProfile::new(4, "aura", "auras").with_slots(&["head"]);
        assert_eq!(
            compat.pair_conflict(&halo, &aura, &limits),
            Some(ConflictReason::SameSlot {
                slot: "head".to_string()
            })
        );
        let emote_a = CosmeticProfile::new(3, "emote a", "emote")
            .with_slots(&["aura"])
            .with_emote_group("wave");
        let emote_b = CosmeticProfile::new(4, "emote b", "emote")
            .with_slots(&["aura"])
            .with_emote_group("dance");
        assert_eq!(
            compat.pair_conflict(&emote_a, &emote_b, &limits),
            Some(ConflictReason::EmoteGroup {
                group: "dance".to_string()
            })
        );
        assert_eq!(compat.pair_conflict(&emote_a, &emote_a, &limits), Some(ConflictReason::SameCosmetic { id: 3 }));
    }

    #[test]
    fn reads_the_bundled_legacy_table() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..")
            .join("assets")
            .join("lunar-metadata")
            .join("reversal-2.22.35")
            .join("cosmetics")
            .join("compat.json");
        if !path.is_file() {
            eprintln!("skipping bundled compat test: {} not present", path.display());
            return;
        }
        let compat = CompatSnapshot::load(&path).unwrap();
        assert_eq!(compat.schema(), CompatSchema::LegacyPresets);
        let names: Vec<&str> = compat.preset_names().collect();
        assert_eq!(names.len(), 7);
        for expected in [
            "allow_all",
            "disallow_headwear",
            "disallow_backwear",
            "suits_full_coverage",
            "suits_use_other",
            "suits_upper_coverage",
            "headwear_only",
        ] {
            assert!(names.contains(&expected), "{expected}");
        }
        assert!(!compat.preset_admits("disallow_headwear", &profile("hat")).unwrap());
        assert!(compat.preset_admits("headwear_only", &profile("hat")).unwrap());
        assert!(!compat.preset_admits("headwear_only", &profile("pet")).unwrap());
    }

    #[test]
    fn reads_the_installed_slot_table_when_present() {
        let Some(root) = ojbs_core::cosmetics::default_lunar_root() else {
            return;
        };
        let path = root
            .join("textures")
            .join("assets")
            .join("lunar")
            .join("cosmetics")
            .join(COMPAT_FILE);
        if !path.is_file() {
            eprintln!("skipping installed compat test: {} not present", path.display());
            return;
        }
        let compat = CompatSnapshot::load(&path).unwrap();
        assert_eq!(compat.schema(), CompatSchema::SlotPresets);
        assert!(compat.slot_names().count() >= 20);
        assert_eq!(compat.slot_limit("pet"), 2);
        assert_eq!(compat.slot_limit("gadget"), 2);
        assert!(compat.preset("headwear_full").is_some());
    }
}
