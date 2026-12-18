//! Lunar wardrobe: the 24-slot equip state, saved outfits ("Fits") and persistence.
//!
//! The slot set, per-slot limits and compatibility rules follow
//! `research/33-lunar-cosmetics-ui-re.md` §5 (compat table) and §6 (outfits):
//!
//! - 24 slot ids as the real catalogue spells them (`head`, `cloak`, `body_upper`,
//!   `held_sword_wood`, ...). `pet` and `gadget` hold two items, every other slot one;
//!   slot ids are the game's fixed set, not a cap on content.
//! - A cosmetic declares the slots it can occupy (`CosmeticCatalogEntry::slots`); an item
//!   may only occupy a declared slot. Declared slots may be templated
//!   (`held_sword_{material}`), the `dragon_wings` category alias maps to `wings`, and
//!   `any` matches every slot.
//! - Outfits are named looks, de-duplicated by case-insensitive name, with one tracked
//!   active outfit. There is no cap on how many outfits are saved.
//!
//! Everything here fails closed: an unknown cosmetic, an undeclared slot, a duplicate
//! cosmetic, a full slot, a hostile file or malformed JSON is a typed
//! [`WardrobeError`], never a partial state. Persistence is atomic (sibling
//! `.ojbs-tmp` then rename, the same idiom as the appearance cache in `ojbs-core`).

use std::collections::BTreeMap;
use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use ojbs_core::cosmetics::{now_ms, CosmeticCatalog};
use serde::{Deserialize, Serialize};

/// How many `pet` items fit at once.
pub const PET_LIMIT: usize = 2;
/// How many `gadget` items fit at once.
pub const GADGET_LIMIT: usize = 2;
/// How many items fit in a slot without an explicit limit.
pub const SLOT_LIMIT_DEFAULT: usize = 1;

/// One of Lunar's 24 cosmetic slots, spelled exactly as the catalogue spells it.
#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum Slot {
    #[default]
    Head,
    Halo,
    Eyes,
    Face,
    Neck,
    Chest,
    BodyUpper,
    BodyLower,
    Waist,
    Feet,
    Wrist,
    Back,
    Cloak,
    Wings,
    Shield,
    Aura,
    Companion,
    Pet,
    Gadget,
    HeldShovelDiamond,
    HeldShovelNetherite,
    HeldShovelStone,
    HeldSwordGold,
    HeldSwordWood,
}

impl Slot {
    /// Every slot, in display order.
    pub const ALL: [Slot; 24] = [
        Slot::Head,
        Slot::Halo,
        Slot::Eyes,
        Slot::Face,
        Slot::Neck,
        Slot::Chest,
        Slot::BodyUpper,
        Slot::BodyLower,
        Slot::Waist,
        Slot::Feet,
        Slot::Wrist,
        Slot::Back,
        Slot::Cloak,
        Slot::Wings,
        Slot::Shield,
        Slot::Aura,
        Slot::Companion,
        Slot::Pet,
        Slot::Gadget,
        Slot::HeldShovelDiamond,
        Slot::HeldShovelNetherite,
        Slot::HeldShovelStone,
        Slot::HeldSwordGold,
        Slot::HeldSwordWood,
    ];

    /// The catalogue spelling of this slot (`head`, `held_sword_wood`, ...).
    pub fn as_str(self) -> &'static str {
        match self {
            Slot::Head => "head",
            Slot::Halo => "halo",
            Slot::Eyes => "eyes",
            Slot::Face => "face",
            Slot::Neck => "neck",
            Slot::Chest => "chest",
            Slot::BodyUpper => "body_upper",
            Slot::BodyLower => "body_lower",
            Slot::Waist => "waist",
            Slot::Feet => "feet",
            Slot::Wrist => "wrist",
            Slot::Back => "back",
            Slot::Cloak => "cloak",
            Slot::Wings => "wings",
            Slot::Shield => "shield",
            Slot::Aura => "aura",
            Slot::Companion => "companion",
            Slot::Pet => "pet",
            Slot::Gadget => "gadget",
            Slot::HeldShovelDiamond => "held_shovel_diamond",
            Slot::HeldShovelNetherite => "held_shovel_netherite",
            Slot::HeldShovelStone => "held_shovel_stone",
            Slot::HeldSwordGold => "held_sword_gold",
            Slot::HeldSwordWood => "held_sword_wood",
        }
    }

    /// Case-insensitive lookup by catalogue spelling; `None` for anything unknown.
    pub fn from_lunar_name(name: &str) -> Option<Self> {
        let name = name.trim();
        Self::ALL
            .into_iter()
            .find(|slot| slot.as_str().eq_ignore_ascii_case(name))
    }
}

impl fmt::Display for Slot {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// One item occupying one slot, with the per-item options Lunar stores next to it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct EquippedItem {
    pub slot: Slot,
    pub cosmetic_id: i64,
    /// Cosmetic options (colour, material, ...) as Lunar's `updateCosmeticOption` stores them.
    pub options: BTreeMap<String, String>,
}

impl EquippedItem {
    pub fn new(slot: Slot, cosmetic_id: i64) -> Self {
        Self {
            slot,
            cosmetic_id,
            options: BTreeMap::new(),
        }
    }
}

/// One saved look ("Fit"): the equipped list captured under a name.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Outfit {
    pub name: String,
    pub items: Vec<EquippedItem>,
    pub created_ms: u64,
    pub updated_ms: u64,
    /// Starred in the outfit list (`setFavorite` callback).
    pub favorite: bool,
}

/// The whole wardrobe: what is equipped now plus every saved outfit.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Wardrobe {
    pub equipped: Vec<EquippedItem>,
    pub outfits: Vec<Outfit>,
    /// Name of the outfit last saved/loaded/renamed, if it still exists.
    pub active_outfit: Option<String>,
    /// The outfit new players start from (`defaultOutfitId` in `OutfitManager`).
    pub default_outfit: Option<String>,
}

/// Why an equip or wardrobe operation was rejected.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WardrobeError {
    /// No catalogue entry for this cosmetic id.
    UnknownCosmetic { id: i64 },
    /// The cosmetic does not declare this slot.
    SlotMismatch {
        id: i64,
        slot: Slot,
        supported: Vec<String>,
    },
    /// The same cosmetic is already equipped.
    Duplicate { id: i64 },
    /// The slot already holds its limit of items.
    SlotFull { slot: Slot, limit: usize },
    /// A container or text field exceeded its cap. Retained for API
    /// compatibility; the wardrobe no longer enforces a cap.
    Limit {
        what: &'static str,
        count: usize,
        max: usize,
    },
    /// An outfit name is longer than a cap. Retained for API compatibility; names
    /// are no longer length-capped.
    NameTooLong { max: usize },
    /// An outfit name is empty after trimming.
    InvalidName,
    /// No outfit with that name.
    OutfitNotFound { name: String },
    /// Another outfit already uses that name (case-insensitive).
    OutfitExists { name: String },
    /// The wardrobe file could not be read or written.
    Io { path: PathBuf, error: String },
    /// The wardrobe file is not valid JSON of the expected (tolerant) shape.
    Json { path: PathBuf, error: String },
}

impl fmt::Display for WardrobeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownCosmetic { id } => write!(f, "unknown cosmetic id {id}"),
            Self::SlotMismatch {
                id,
                slot,
                supported,
            } => {
                let supported = if supported.is_empty() {
                    "-".to_string()
                } else {
                    supported.join(",")
                };
                write!(
                    f,
                    "cosmetic {id} does not support slot {slot} (supports: {supported})"
                )
            }
            Self::Duplicate { id } => write!(f, "cosmetic {id} is already equipped"),
            Self::SlotFull { slot, limit } => write!(f, "slot {slot} is full (limit {limit})"),
            Self::Limit { what, count, max } => write!(f, "{what} over cap: {count} > {max}"),
            Self::NameTooLong { max } => {
                write!(f, "outfit name longer than {max} characters")
            }
            Self::InvalidName => f.write_str("outfit name is empty"),
            Self::OutfitNotFound { name } => write!(f, "no outfit named '{name}'"),
            Self::OutfitExists { name } => write!(f, "an outfit named '{name}' already exists"),
            Self::Io { path, error } => {
                write!(f, "cannot read or write wardrobe {}: {error}", path.display())
            }
            Self::Json { path, error } => {
                write!(f, "invalid wardrobe {}: {error}", path.display())
            }
        }
    }
}

impl std::error::Error for WardrobeError {}

/// Trim and validate a name for the outfit API: non-empty, no length cap.
fn validated_name(name: &str) -> Result<&str, WardrobeError> {
    let name = name.trim();
    if name.is_empty() {
        return Err(WardrobeError::InvalidName);
    }
    Ok(name)
}

/// True when a catalogue-declared slot admits `item_slot`.
///
/// Handles the plain case, the `{material}` template (`held_sword_{material}`), the
/// `dragon_wings` category alias for `wings`, and `any`.
fn slot_matches(declared: &str, item_slot: Slot) -> bool {
    let declared = declared.trim().to_ascii_lowercase();
    let wanted = item_slot.as_str();
    if declared == wanted || declared == "any" {
        return true;
    }
    if declared == "dragon_wings" && wanted == "wings" {
        return true;
    }
    if let Some(prefix) = declared.strip_suffix("{material}") {
        return wanted.len() > prefix.len() && wanted.starts_with(prefix);
    }
    false
}

/// Write `text` via a sibling `<path>.ojbs-tmp` and rename it over `path`.
fn atomic_write_text(path: &Path, text: &str) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)?;
        }
    }
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".ojbs-tmp");
    let tmp = PathBuf::from(tmp);
    fs::write(&tmp, text)?;
    if let Err(first) = fs::rename(&tmp, path) {
        let removed = path.exists() && fs::remove_file(path).is_ok();
        if !removed || fs::rename(&tmp, path).is_err() {
            let _ = fs::remove_file(&tmp);
            return Err(first);
        }
    }
    Ok(())
}

impl Wardrobe {
    /// Per-slot item limits, one entry for every slot.
    pub fn compat_rules() -> BTreeMap<Slot, usize> {
        Slot::ALL
            .into_iter()
            .map(|slot| (slot, Self::slot_limit(slot)))
            .collect()
    }

    /// How many items `slot` holds at once (`pet` and `gadget` two, the rest one).
    pub fn slot_limit(slot: Slot) -> usize {
        match slot {
            Slot::Pet => PET_LIMIT,
            Slot::Gadget => GADGET_LIMIT,
            _ => SLOT_LIMIT_DEFAULT,
        }
    }

    /// First outfit whose name matches case-insensitively.
    pub fn outfit(&self, name: &str) -> Option<&Outfit> {
        self.outfits
            .iter()
            .find(|outfit| outfit.name.eq_ignore_ascii_case(name.trim()))
    }

    fn outfit_index(&self, name: &str) -> Option<usize> {
        self.outfits
            .iter()
            .position(|outfit| outfit.name.eq_ignore_ascii_case(name.trim()))
    }

    fn equipped_in_slot(&self, slot: Slot) -> usize {
        self.equipped.iter().filter(|item| item.slot == slot).count()
    }

    /// Check `item` against the catalogue and the current state without mutating anything:
    /// the cosmetic must exist, declare the slot, not be equipped twice, and the slot and
    /// the equipped list must have room.
    pub fn validate_equip(
        &self,
        item: &EquippedItem,
        catalog: &CosmeticCatalog,
    ) -> Result<(), WardrobeError> {
        let entry = catalog
            .get(item.cosmetic_id)
            .ok_or(WardrobeError::UnknownCosmetic { id: item.cosmetic_id })?;
        if self
            .equipped
            .iter()
            .any(|equipped| equipped.cosmetic_id == item.cosmetic_id)
        {
            return Err(WardrobeError::Duplicate {
                id: item.cosmetic_id,
            });
        }
        if !entry
            .slots
            .iter()
            .any(|declared| slot_matches(declared, item.slot))
        {
            return Err(WardrobeError::SlotMismatch {
                id: item.cosmetic_id,
                slot: item.slot,
                supported: entry.slots.clone(),
            });
        }
        let slot_limit = Self::slot_limit(item.slot);
        if self.equipped_in_slot(item.slot) >= slot_limit {
            return Err(WardrobeError::SlotFull {
                slot: item.slot,
                limit: slot_limit,
            });
        }
        Ok(())
    }

    /// Validate and equip one item.
    pub fn equip(
        &mut self,
        item: EquippedItem,
        catalog: &CosmeticCatalog,
    ) -> Result<(), WardrobeError> {
        self.validate_equip(&item, catalog)?;
        self.equipped.push(item);
        Ok(())
    }

    /// Remove the item with `id` from `slot`; returns whether anything was removed.
    pub fn unequip(&mut self, slot: Slot, id: i64) -> bool {
        let before = self.equipped.len();
        self.equipped
            .retain(|item| !(item.slot == slot && item.cosmetic_id == id));
        self.equipped.len() != before
    }

    /// Snapshot the equipped list under `name`.
    ///
    /// Saving an existing name (case-insensitive) replaces that outfit's items and keeps
    /// its original spelling and creation time, so names stay unique.
    pub fn save_outfit(&mut self, name: &str) -> Result<(), WardrobeError> {
        let name = validated_name(name)?;
        let now = now_ms();
        let items = self.equipped.clone();
        if let Some(index) = self.outfit_index(name) {
            let outfit = &mut self.outfits[index];
            outfit.items = items;
            outfit.updated_ms = now;
            return Ok(());
        }
        self.outfits.push(Outfit {
            name: name.to_string(),
            items,
            created_ms: now,
            updated_ms: now,
            favorite: false,
        });
        Ok(())
    }

    /// Replace the equipped list with a saved outfit and mark it active.
    pub fn load_outfit(&mut self, name: &str) -> Result<(), WardrobeError> {
        let index = self
            .outfit_index(name)
            .ok_or_else(|| WardrobeError::OutfitNotFound {
                name: name.trim().to_string(),
            })?;
        let (items, stored_name) = {
            let outfit = &self.outfits[index];
            (outfit.items.clone(), outfit.name.clone())
        };
        self.equipped = items;
        self.active_outfit = Some(stored_name);
        Ok(())
    }

    /// Delete a saved outfit, clearing it as active when it was.
    pub fn delete_outfit(&mut self, name: &str) -> Result<(), WardrobeError> {
        let index = self
            .outfit_index(name)
            .ok_or_else(|| WardrobeError::OutfitNotFound {
                name: name.trim().to_string(),
            })?;
        let removed = self.outfits.remove(index);
        if self
            .active_outfit
            .as_deref()
            .is_some_and(|active| active.eq_ignore_ascii_case(&removed.name))
        {
            self.active_outfit = None;
        }
        if self
            .default_outfit
            .as_deref()
            .is_some_and(|default| default.eq_ignore_ascii_case(&removed.name))
        {
            self.default_outfit = None;
        }
        Ok(())
    }

    /// Rename an outfit, keeping the active marker pointed at it.
    pub fn rename_outfit(&mut self, old: &str, new: &str) -> Result<(), WardrobeError> {
        let new = validated_name(new)?;
        let index = self
            .outfit_index(old)
            .ok_or_else(|| WardrobeError::OutfitNotFound {
                name: old.trim().to_string(),
            })?;
        if let Some(other) = self.outfit_index(new) {
            if other != index {
                return Err(WardrobeError::OutfitExists {
                    name: new.to_string(),
                });
            }
        }
        let previous = self.outfits[index].name.clone();
        self.outfits[index].name = new.to_string();
        self.outfits[index].updated_ms = now_ms();
        if self
            .active_outfit
            .as_deref()
            .is_some_and(|active| active.eq_ignore_ascii_case(&previous))
        {
            self.active_outfit = Some(new.to_string());
        }
        if self
            .default_outfit
            .as_deref()
            .is_some_and(|default| default.eq_ignore_ascii_case(&previous))
        {
            self.default_outfit = Some(new.to_string());
        }
        Ok(())
    }

    /// `add` bridge callback: create an empty outfit. The first outfit becomes
    /// the default (as `OutfitManager.method7` does); there is no cap.
    pub fn add_outfit(&mut self, name: &str) -> Result<(), WardrobeError> {
        let name = validated_name(name)?;
        if self.outfit_index(name).is_some() {
            return Err(WardrobeError::OutfitExists {
                name: name.to_string(),
            });
        }
        let now = now_ms();
        self.outfits.push(Outfit {
            name: name.to_string(),
            items: Vec::new(),
            created_ms: now,
            updated_ms: now,
            favorite: false,
        });
        if self.default_outfit.is_none() {
            self.default_outfit = Some(name.to_string());
        }
        Ok(())
    }

    /// `setDefault` bridge callback: point the default tree at a stored outfit.
    pub fn set_default_outfit(&mut self, name: &str) -> Result<(), WardrobeError> {
        let stored = self
            .outfit(name)
            .map(|outfit| outfit.name.clone())
            .ok_or_else(|| WardrobeError::OutfitNotFound {
                name: name.trim().to_string(),
            })?;
        self.default_outfit = Some(stored);
        Ok(())
    }

    /// Drop the default marker (the UI never leaves it dangling).
    pub fn clear_default_outfit(&mut self) {
        self.default_outfit = None;
    }

    /// `setFavorite` bridge callback: star or unstar an outfit.
    pub fn set_outfit_favorite(
        &mut self,
        name: &str,
        favorite: bool,
    ) -> Result<(), WardrobeError> {
        let index = self
            .outfit_index(name)
            .ok_or_else(|| WardrobeError::OutfitNotFound {
                name: name.trim().to_string(),
            })?;
        self.outfits[index].favorite = favorite;
        self.outfits[index].updated_ms = now_ms();
        Ok(())
    }

    /// Flip an outfit's star; returns the new value.
    pub fn toggle_outfit_favorite(&mut self, name: &str) -> Result<bool, WardrobeError> {
        let index = self
            .outfit_index(name)
            .ok_or_else(|| WardrobeError::OutfitNotFound {
                name: name.trim().to_string(),
            })?;
        let favorite = !self.outfits[index].favorite;
        self.set_outfit_favorite(name, favorite)?;
        Ok(favorite)
    }

    /// `apply` bridge callback: load the outfit and make it the default.
    pub fn apply_outfit(&mut self, name: &str) -> Result<(), WardrobeError> {
        self.load_outfit(name)?;
        self.set_default_outfit(name)
    }

    /// Outfits sorted favourite-first, then case-insensitive name (the Locker order).
    pub fn sorted_outfits(&self) -> Vec<&Outfit> {
        let mut outfits: Vec<&Outfit> = self.outfits.iter().collect();
        outfits.sort_by(|left, right| {
            right
                .favorite
                .cmp(&left.favorite)
                .then_with(|| left.name.to_ascii_lowercase().cmp(&right.name.to_ascii_lowercase()))
                .then_with(|| left.name.cmp(&right.name))
        });
        outfits
    }

    /// Normalise a loaded value: drop duplicate outfit names (first wins) and keep
    /// `active_outfit` only when it names a stored outfit (adopting its spelling).
    fn normalize(&mut self) -> Result<(), WardrobeError> {
        let mut kept: Vec<Outfit> = Vec::with_capacity(self.outfits.len());
        for outfit in self.outfits.drain(..) {
            if !kept
                .iter()
                .any(|existing| existing.name.eq_ignore_ascii_case(&outfit.name))
            {
                kept.push(outfit);
            }
        }
        self.outfits = kept;
        if let Some(active) = &self.active_outfit {
            match self
                .outfits
                .iter()
                .find(|outfit| outfit.name.eq_ignore_ascii_case(active))
            {
                Some(outfit) => self.active_outfit = Some(outfit.name.clone()),
                None => self.active_outfit = None,
            }
        }
        if let Some(default) = &self.default_outfit {
            match self
                .outfits
                .iter()
                .find(|outfit| outfit.name.eq_ignore_ascii_case(default))
            {
                Some(outfit) => self.default_outfit = Some(outfit.name.clone()),
                None => self.default_outfit = None,
            }
        }
        Ok(())
    }

    /// Atomic save: pretty JSON, sibling `.ojbs-tmp`, rename over the target.
    pub fn save(&self, path: &Path) -> Result<(), WardrobeError> {
        let mut text =
            serde_json::to_string_pretty(self).map_err(|error| WardrobeError::Json {
                path: path.to_path_buf(),
                error: error.to_string(),
            })?;
        text.push('\n');
        atomic_write_text(path, &text).map_err(|error| WardrobeError::Io {
            path: path.to_path_buf(),
            error: error.to_string(),
        })
    }

    /// Load a wardrobe file. Tolerant of unknown/missing fields, strict about shape.
    pub fn load(path: &Path) -> Result<Self, WardrobeError> {
        let text = fs::read_to_string(path).map_err(|error| WardrobeError::Io {
            path: path.to_path_buf(),
            error: error.to_string(),
        })?;
        Self::from_json_str(path, &text)
    }

    /// Missing file is an empty wardrobe; malformed content is still an error.
    pub fn load_or_default(path: &Path) -> Result<Self, WardrobeError> {
        match Self::load(path) {
            Ok(wardrobe) => Ok(wardrobe),
            Err(WardrobeError::Io { .. }) if !path.exists() => Ok(Self::default()),
            Err(error) => Err(error),
        }
    }

    fn from_json_str(path: &Path, text: &str) -> Result<Self, WardrobeError> {
        let text = text.strip_prefix('\u{feff}').unwrap_or(text);
        let json = |error: serde_json::Error| WardrobeError::Json {
            path: path.to_path_buf(),
            error: error.to_string(),
        };
        let value: serde_json::Value = serde_json::from_str(text).map_err(json)?;
        // serde would happily read a struct from a JSON array; a wardrobe is an object.
        if !value.is_object() {
            return Err(WardrobeError::Json {
                path: path.to_path_buf(),
                error: "expected a JSON object".to_string(),
            });
        }
        let mut wardrobe: Self = serde_json::from_value(value).map_err(json)?;
        wardrobe.normalize()?;
        Ok(wardrobe)
    }

    /// One-line state: equipped count, outfit count, active outfit and occupied slots.
    pub fn summary(&self) -> String {
        let active = self.active_outfit.as_deref().unwrap_or("-");
        let slots = if self.equipped.is_empty() {
            "-".to_string()
        } else {
            self.equipped
                .iter()
                .map(|item| item.slot.as_str())
                .collect::<Vec<_>>()
                .join(",")
        };
        format!(
            "equipped={} outfits={} active={active} slots={slots}",
            self.equipped.len(),
            self.outfits.len()
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ojbs_core::cosmetics::{catalog_path, default_lunar_root, CosmeticCatalogEntry};

    fn entry(id: i64, name: &str, slots: &[&str]) -> CosmeticCatalogEntry {
        CosmeticCatalogEntry {
            id,
            name: name.to_string(),
            slots: slots.iter().map(|slot| slot.to_string()).collect(),
            ..Default::default()
        }
    }

    fn test_catalog() -> CosmeticCatalog {
        CosmeticCatalog::from_entries(vec![
            entry(1, "Alpha Cloak", &["cloak"]),
            entry(2, "Beta Wings", &["wings", "back"]),
            entry(3, "Gamma Pet", &["pet"]),
            entry(4, "Delta Pet", &["pet"]),
            entry(5, "Epsilon Pet", &["pet"]),
            entry(6, "Zeta Gadget", &["gadget"]),
            entry(7, "Eta Gadget", &["gadget"]),
            entry(8, "Theta Gadget", &["gadget"]),
            entry(9, "Iota Suit", &["head", "body_upper", "body_lower"]),
            entry(10, "Kappa Sword", &["held_sword_{material}"]),
            entry(11, "Lambda Dragon", &["dragon_wings"]),
            entry(12, "Mu Anywhere", &["any"]),
            entry(13, "Nu Helmet", &["head"]),
            entry(14, "Xi Shoes", &["feet"]),
            entry(15, "Omicron Hat", &["head"]),
            entry(16, "Pi Cloak", &["cloak"]),
        ])
    }

    /// One cosmetic per slot (id 100 + index) plus an extra pet (id 200).
    fn full_slot_catalog() -> CosmeticCatalog {
        let mut entries: Vec<CosmeticCatalogEntry> = Slot::ALL
            .iter()
            .enumerate()
            .map(|(index, slot)| {
                entry(
                    100 + index as i64,
                    &format!("{} item", slot.as_str()),
                    &[slot.as_str()],
                )
            })
            .collect();
        entries.push(entry(200, "Extra Pet", &["pet"]));
        entries.push(entry(201, "Third Pet", &["pet"]));
        CosmeticCatalog::from_entries(entries)
    }

    fn item(slot: Slot, id: i64) -> EquippedItem {
        EquippedItem::new(slot, id)
    }

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "ojbs-cosmetics-wardrobe-{tag}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn load_str(text: &str) -> Result<Wardrobe, WardrobeError> {
        Wardrobe::from_json_str(Path::new("test-wardrobe.json"), text)
    }

    #[test]
    fn slot_names_round_trip_all_24() {
        assert_eq!(Slot::ALL.len(), 24);
        let mut seen = std::collections::BTreeSet::new();
        for slot in Slot::ALL {
            let name = slot.as_str();
            assert!(seen.insert(name), "duplicate slot name {name}");
            assert_eq!(Slot::from_lunar_name(name), Some(slot));
            assert_eq!(Slot::from_lunar_name(&name.to_ascii_uppercase()), Some(slot));
            assert_eq!(Slot::from_lunar_name(&format!(" {name} ")), Some(slot));
            assert_eq!(slot.to_string(), name);
            assert_eq!(
                serde_json::to_string(&slot).unwrap(),
                format!("\"{name}\"")
            );
            assert_eq!(
                serde_json::from_str::<Slot>(&format!("\"{name}\"")).unwrap(),
                slot
            );
        }
        assert_eq!(seen.len(), 24);
        assert_eq!(Slot::from_lunar_name("tail"), None);
        assert_eq!(Slot::from_lunar_name(""), None);
        assert_eq!(Slot::default(), Slot::Head);
    }

    #[test]
    fn compat_rules_document_the_limits() {
        let rules = Wardrobe::compat_rules();
        assert_eq!(rules.len(), 24);
        assert_eq!(rules[&Slot::Pet], PET_LIMIT);
        assert_eq!(rules[&Slot::Gadget], GADGET_LIMIT);
        assert_eq!(rules[&Slot::Head], SLOT_LIMIT_DEFAULT);
        assert_eq!(rules[&Slot::HeldSwordWood], SLOT_LIMIT_DEFAULT);
        assert_eq!(rules.values().filter(|limit| **limit == 2).count(), 2);
        assert_eq!(Wardrobe::slot_limit(Slot::Pet), 2);
        assert_eq!(Wardrobe::slot_limit(Slot::Cloak), 1);
    }

    #[test]
    fn validate_rejects_unknown_mismatch_and_duplicate() {
        let catalog = test_catalog();
        let mut wardrobe = Wardrobe::default();

        assert_eq!(
            wardrobe.validate_equip(&item(Slot::Cloak, 999), &catalog),
            Err(WardrobeError::UnknownCosmetic { id: 999 })
        );

        let mismatch = wardrobe
            .validate_equip(&item(Slot::Head, 1), &catalog)
            .unwrap_err();
        assert_eq!(
            mismatch,
            WardrobeError::SlotMismatch {
                id: 1,
                slot: Slot::Head,
                supported: vec!["cloak".to_string()]
            }
        );
        assert!(mismatch.to_string().contains("does not support slot head"));

        wardrobe.equip(item(Slot::Cloak, 1), &catalog).unwrap();
        assert_eq!(
            wardrobe.validate_equip(&item(Slot::Cloak, 1), &catalog),
            Err(WardrobeError::Duplicate { id: 1 })
        );
        // Duplicate is rejected regardless of slot.
        assert_eq!(
            wardrobe.validate_equip(&item(Slot::Back, 1), &catalog),
            Err(WardrobeError::Duplicate { id: 1 })
        );

        // Multi-slot cosmetic may use any declared slot.
        assert!(wardrobe.validate_equip(&item(Slot::Back, 2), &catalog).is_ok());

        // {material} template, dragon_wings alias and `any`.
        assert!(wardrobe
            .validate_equip(&item(Slot::HeldSwordWood, 10), &catalog)
            .is_ok());
        assert!(wardrobe
            .validate_equip(&item(Slot::Wings, 11), &catalog)
            .is_ok());
        assert!(wardrobe
            .validate_equip(&item(Slot::Wrist, 12), &catalog)
            .is_ok());
        // The template only admits its own family.
        assert!(matches!(
            wardrobe.validate_equip(&item(Slot::Head, 10), &catalog),
            Err(WardrobeError::SlotMismatch { .. })
        ));
    }

    #[test]
    fn per_slot_limits_for_pet_and_gadget() {
        let catalog = test_catalog();
        let mut wardrobe = Wardrobe::default();
        wardrobe.equip(item(Slot::Pet, 3), &catalog).unwrap();
        wardrobe.equip(item(Slot::Pet, 4), &catalog).unwrap();
        assert_eq!(
            wardrobe.equip(item(Slot::Pet, 5), &catalog),
            Err(WardrobeError::SlotFull {
                slot: Slot::Pet,
                limit: PET_LIMIT
            })
        );
        wardrobe.equip(item(Slot::Gadget, 6), &catalog).unwrap();
        wardrobe.equip(item(Slot::Gadget, 7), &catalog).unwrap();
        assert_eq!(
            wardrobe.equip(item(Slot::Gadget, 8), &catalog),
            Err(WardrobeError::SlotFull {
                slot: Slot::Gadget,
                limit: GADGET_LIMIT
            })
        );
        // A one-item slot fills after one.
        wardrobe.equip(item(Slot::Head, 13), &catalog).unwrap();
        assert_eq!(
            wardrobe.equip(item(Slot::Head, 15), &catalog),
            Err(WardrobeError::SlotFull {
                slot: Slot::Head,
                limit: 1
            })
        );

        assert!(wardrobe.unequip(Slot::Pet, 3));
        assert!(!wardrobe.unequip(Slot::Pet, 3), "second removal is a no-op");
        assert!(!wardrobe.unequip(Slot::Feet, 14), "wrong slot does not remove");
        wardrobe.equip(item(Slot::Pet, 5), &catalog).unwrap();
    }

    #[test]
    fn slot_limits_govern_without_a_global_cap() {
        let catalog = full_slot_catalog();
        let mut wardrobe = Wardrobe::default();
        for (index, slot) in Slot::ALL.into_iter().enumerate() {
            wardrobe
                .equip(item(slot, 100 + index as i64), &catalog)
                .unwrap_or_else(|error| panic!("{slot}: {error}"));
        }
        // Every slot is filled, and a second pet still fits: no global 24-item ceiling.
        wardrobe.equip(item(Slot::Pet, 200), &catalog).unwrap();
        assert_eq!(wardrobe.equipped.len(), Slot::ALL.len() + 1);
        assert_eq!(wardrobe.equipped_in_slot(Slot::Pet), PET_LIMIT);
        // The pet slot itself is still governed by its own game limit.
        assert_eq!(
            wardrobe.equip(item(Slot::Pet, 201), &catalog),
            Err(WardrobeError::SlotFull {
                slot: Slot::Pet,
                limit: PET_LIMIT
            })
        );
        wardrobe.unequip(Slot::Pet, 100 + 17);
        wardrobe.equip(item(Slot::Pet, 201), &catalog).unwrap();
        assert_eq!(wardrobe.equipped_in_slot(Slot::Pet), PET_LIMIT);
    }

    #[test]
    fn outfit_lifecycle() {
        let catalog = test_catalog();
        let mut wardrobe = Wardrobe::default();
        wardrobe.equip(item(Slot::Cloak, 1), &catalog).unwrap();
        wardrobe.save_outfit("Main").unwrap();
        assert_eq!(wardrobe.outfits.len(), 1);
        assert_eq!(wardrobe.active_outfit, None);

        // Same name in another case is the same outfit: items replaced, spelling kept.
        wardrobe.equip(item(Slot::Head, 13), &catalog).unwrap();
        wardrobe.save_outfit("main").unwrap();
        assert_eq!(wardrobe.outfits.len(), 1);
        assert_eq!(wardrobe.outfits[0].name, "Main");
        assert_eq!(wardrobe.outfits[0].items.len(), 2);

        wardrobe.equip(item(Slot::Feet, 14), &catalog).unwrap();
        wardrobe.save_outfit("Alt").unwrap();
        assert_eq!(wardrobe.outfits.len(), 2);

        wardrobe.load_outfit("MAIN").unwrap();
        assert_eq!(wardrobe.equipped.len(), 2);
        assert_eq!(wardrobe.active_outfit.as_deref(), Some("Main"));
        assert_eq!(
            wardrobe.summary(),
            "equipped=2 outfits=2 active=Main slots=cloak,head"
        );

        wardrobe.rename_outfit("main", "Primary").unwrap();
        assert_eq!(wardrobe.active_outfit.as_deref(), Some("Primary"));
        assert_eq!(
            wardrobe.rename_outfit("Alt", "PRIMARY"),
            Err(WardrobeError::OutfitExists {
                name: "PRIMARY".to_string()
            })
        );
        assert_eq!(
            wardrobe.rename_outfit("nope", "X"),
            Err(WardrobeError::OutfitNotFound {
                name: "nope".to_string()
            })
        );

        wardrobe.delete_outfit("primary").unwrap();
        assert_eq!(wardrobe.active_outfit, None);
        assert_eq!(wardrobe.outfits.len(), 1);
        assert_eq!(
            wardrobe.delete_outfit("Primary"),
            Err(WardrobeError::OutfitNotFound {
                name: "Primary".to_string()
            })
        );
        assert_eq!(
            wardrobe.load_outfit("Primary"),
            Err(WardrobeError::OutfitNotFound {
                name: "Primary".to_string()
            })
        );
        assert!(wardrobe.outfit("alt").is_some());
    }

    #[test]
    fn outfit_names_have_no_cap_and_must_be_non_empty() {
        let mut wardrobe = Wardrobe::default();
        // Far past the old 32-outfit ceiling.
        for index in 0..200 {
            wardrobe.save_outfit(&format!("fit {index}")).unwrap();
        }
        assert_eq!(wardrobe.outfits.len(), 200);
        // Saving an existing name still updates in place.
        wardrobe.save_outfit("FIT 0").unwrap();
        assert_eq!(wardrobe.outfits.len(), 200);

        assert_eq!(wardrobe.save_outfit(""), Err(WardrobeError::InvalidName));
        assert_eq!(
            wardrobe.save_outfit("   "),
            Err(WardrobeError::InvalidName)
        );
        // Names are not length-capped.
        let long = "x".repeat(5000);
        wardrobe.save_outfit(&long).unwrap();
        assert_eq!(wardrobe.outfits.last().unwrap().name, long);
        wardrobe.rename_outfit(&long, &format!("{long}y")).unwrap();
        assert_eq!(wardrobe.outfits.last().unwrap().name, format!("{long}y"));
    }

    #[test]
    fn persistence_round_trip() {
        let dir = temp_dir("round-trip");
        let path = dir.join("nested").join("wardrobe.json");
        let catalog = test_catalog();

        let mut wardrobe = Wardrobe::default();
        let mut cloak = item(Slot::Cloak, 1);
        cloak.options.insert("color".to_string(), "red".to_string());
        cloak
            .options
            .insert("material".to_string(), "velvet".to_string());
        wardrobe.equip(cloak, &catalog).unwrap();
        wardrobe.equip(item(Slot::Head, 13), &catalog).unwrap();
        wardrobe.save_outfit("Main").unwrap();
        wardrobe.equip(item(Slot::Feet, 14), &catalog).unwrap();
        wardrobe.save_outfit("Alt").unwrap();
        wardrobe.load_outfit("Alt").unwrap();

        wardrobe.save(&path).unwrap();
        assert!(path.is_file());
        assert!(
            !path.with_extension("json.ojbs-tmp").exists(),
            "the temporary file is renamed away"
        );
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("\"cosmeticId\""));
        assert!(text.contains("\"activeOutfit\": \"Alt\""));
        assert!(text.ends_with('\n'));

        let loaded = Wardrobe::load(&path).unwrap();
        assert_eq!(loaded, wardrobe);
        assert_eq!(loaded.equipped[0].options.get("color").unwrap(), "red");

        // Saving over an existing file replaces it atomically.
        let mut changed = loaded.clone();
        changed.unequip(Slot::Feet, 14);
        changed.save(&path).unwrap();
        assert_eq!(Wardrobe::load(&path).unwrap(), changed);

        // Missing file: load fails closed, load_or_default starts empty.
        let missing = dir.join("absent.json");
        assert!(matches!(
            Wardrobe::load(&missing),
            Err(WardrobeError::Io { .. })
        ));
        assert_eq!(
            Wardrobe::load_or_default(&missing).unwrap(),
            Wardrobe::default()
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn malformed_and_hostile_files_fail_closed() {
        // Malformed shapes are JSON errors, never partial state.
        for text in [
            "",
            "not json",
            "[]",
            "null",
            "42",
            r#"{"outfits": 4}"#,
            r#"{"equipped":[{"slot":"tail","cosmeticId":1}]}"#,
            r#"{"equipped":[{"slot":"head","cosmeticId":"seven"}]}"#,
            r#"{"outfits":[{"items":"nope"}]}"#,
        ] {
            assert!(
                matches!(load_str(text), Err(WardrobeError::Json { .. })),
                "must reject {text:?}"
            );
        }

        // Unknown keys and missing fields are tolerated; a BOM is stripped.
        let tolerant = load_str("\u{feff}{\"mystery\":true,\"equipped\":[{\"slot\":\"head\"}]}")
            .unwrap();
        assert_eq!(tolerant.equipped.len(), 1);
        assert_eq!(tolerant.equipped[0].cosmetic_id, 0);
        assert!(tolerant.equipped[0].options.is_empty());
        assert_eq!(load_str("{}").unwrap(), Wardrobe::default());

        // No container or text caps: large values load whole.
        let big = Wardrobe {
            equipped: (0..500)
                .map(|index| item(Slot::Pet, index as i64))
                .collect(),
            outfits: (0..500)
                .map(|index| Outfit {
                    name: format!("o{index}"),
                    items: (0..500)
                        .map(|item_index| item(Slot::Pet, item_index as i64))
                        .collect(),
                    ..Default::default()
                })
                .collect(),
            active_outfit: Some("x".repeat(5000)),
            ..Default::default()
        };
        let loaded = load_str(&serde_json::to_string(&big).unwrap()).unwrap();
        assert_eq!(loaded.equipped.len(), 500);
        assert_eq!(loaded.outfits.len(), 500);
        assert_eq!(loaded.outfits[0].items.len(), 500);
        // The dangling 5000-char active name does not match an outfit, so it is dropped.
        assert!(loaded.active_outfit.is_none());

        // Duplicate outfit names collapse (first wins) and a dangling active is cleared.
        let messy = Wardrobe {
            outfits: vec![
                Outfit {
                    name: "Main".to_string(),
                    ..Default::default()
                },
                Outfit {
                    name: "main".to_string(),
                    ..Default::default()
                },
            ],
            active_outfit: Some("MAIN".to_string()),
            ..Default::default()
        };
        let loaded = load_str(&serde_json::to_string(&messy).unwrap()).unwrap();
        assert_eq!(loaded.outfits.len(), 1);
        assert_eq!(loaded.outfits[0].name, "Main");
        assert_eq!(loaded.active_outfit.as_deref(), Some("Main"));
        let dangling = Wardrobe {
            active_outfit: Some("ghost".to_string()),
            ..Default::default()
        };
        assert_eq!(
            load_str(&serde_json::to_string(&dangling).unwrap())
                .unwrap()
                .active_outfit,
            None
        );
    }

    /// Reads the real Lunar catalogue when this machine has one; skips otherwise.
    /// Counts are not pinned: a Lunar update changes them, which is not a failure.
    #[test]
    fn real_lunar_catalog_cloak_when_present() {
        let Some(root) = default_lunar_root() else {
            eprintln!("skipping real wardrobe test: no home directory");
            return;
        };
        let path = catalog_path(&root);
        if !path.is_file() {
            eprintln!("skipping real wardrobe test: {} not present", path.display());
            return;
        }
        let catalog = CosmeticCatalog::load(&path).expect("real catalogue loads");
        let cloak = catalog
            .entries()
            .find(|entry| {
                entry
                    .slots
                    .iter()
                    .any(|slot| slot.eq_ignore_ascii_case("cloak"))
            })
            .expect("a real catalogue has a cloak");
        let item = item(Slot::Cloak, cloak.id);

        let mut wardrobe = Wardrobe::default();
        wardrobe
            .validate_equip(&item, &catalog)
            .expect("a real cloak validates in the cloak slot");
        wardrobe.equip(item.clone(), &catalog).unwrap();
        assert_eq!(wardrobe.equipped, vec![item.clone()]);
        assert!(wardrobe.summary().contains("slots=cloak"));
        assert_eq!(
            wardrobe.equip(item, &catalog),
            Err(WardrobeError::Duplicate { id: cloak.id })
        );
        eprintln!(
            "wardrobe scan: catalogue={} cloak={} ({}) summary={:?}",
            catalog.len(),
            cloak.id,
            cloak.name,
            wardrobe.summary()
        );
    }

    #[test]
    fn outfit_callback_api_matches_the_outfit_bridge() {
        let catalog = test_catalog();
        let mut wardrobe = Wardrobe::default();

        // add: first outfit becomes the default, later ones do not.
        wardrobe.add_outfit("Fit A").unwrap();
        assert_eq!(wardrobe.default_outfit.as_deref(), Some("Fit A"));
        wardrobe.add_outfit("Fit B").unwrap();
        assert_eq!(wardrobe.default_outfit.as_deref(), Some("Fit A"));
        assert_eq!(
            wardrobe.add_outfit("fit a"),
            Err(WardrobeError::OutfitExists {
                name: "fit a".to_string()
            })
        );
        assert_eq!(wardrobe.add_outfit("  "), Err(WardrobeError::InvalidName));

        // setDefault adopts the stored spelling.
        wardrobe.set_default_outfit("fit b").unwrap();
        assert_eq!(wardrobe.default_outfit.as_deref(), Some("Fit B"));
        assert_eq!(
            wardrobe.set_default_outfit("ghost"),
            Err(WardrobeError::OutfitNotFound {
                name: "ghost".to_string()
            })
        );

        // setFavorite / toggle, and the Locker sort order.
        wardrobe.set_outfit_favorite("Fit B", true).unwrap();
        assert!(wardrobe.outfit("fit b").unwrap().favorite);
        assert_eq!(wardrobe.toggle_outfit_favorite("Fit B").unwrap(), false);
        wardrobe.set_outfit_favorite("Fit B", true).unwrap();
        let sorted: Vec<&str> = wardrobe
            .sorted_outfits()
            .into_iter()
            .map(|outfit| outfit.name.as_str())
            .collect();
        assert_eq!(sorted, vec!["Fit B", "Fit A"], "favourite first, then name");

        // rename keeps the default marker pointed at the outfit.
        wardrobe.rename_outfit("Fit B", "Renamed").unwrap();
        assert_eq!(wardrobe.default_outfit.as_deref(), Some("Renamed"));

        // apply = load + default.
        wardrobe.equip(item(Slot::Cloak, 1), &catalog).unwrap();
        wardrobe.save_outfit("Worn").unwrap();
        wardrobe.unequip(Slot::Cloak, 1);
        wardrobe.apply_outfit("Worn").unwrap();
        assert_eq!(wardrobe.equipped, vec![item(Slot::Cloak, 1)]);
        assert_eq!(wardrobe.active_outfit.as_deref(), Some("Worn"));
        assert_eq!(wardrobe.default_outfit.as_deref(), Some("Worn"));

        // delete clears both markers when it was the stored one.
        wardrobe.delete_outfit("Worn").unwrap();
        assert_eq!(wardrobe.active_outfit, None);
        assert_eq!(wardrobe.default_outfit, None);
        wardrobe.clear_default_outfit();
        assert_eq!(wardrobe.default_outfit, None);

        // No arbitrary cap on the callback-created outfits.
        for index in 0..200 {
            wardrobe.add_outfit(&format!("callback {index}")).unwrap();
        }
        assert_eq!(wardrobe.outfits.len(), 202);
    }

    #[test]
    fn outfit_fields_persist_and_tolerate_old_files() {
        let dir = temp_dir("outfit-fields");
        let path = dir.join("wardrobe.json");
        let mut wardrobe = Wardrobe::default();
        wardrobe.add_outfit("Main").unwrap();
        wardrobe.set_outfit_favorite("Main", true).unwrap();
        wardrobe.set_default_outfit("Main").unwrap();
        wardrobe.save(&path).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("\"favorite\": true"));
        assert!(text.contains("\"defaultOutfit\": \"Main\""));
        let loaded = Wardrobe::load(&path).unwrap();
        assert_eq!(loaded, wardrobe);
        assert!(loaded.outfit("main").unwrap().favorite);

        // An old file without the new fields still loads.
        let old = r#"{"equipped":[],"outfits":[{"name":"Old","items":[]}],"activeOutfit":null}"#;
        let loaded = load_str(old).unwrap();
        assert_eq!(loaded.outfits.len(), 1);
        assert!(!loaded.outfits[0].favorite);
        assert_eq!(loaded.default_outfit, None);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
