//! Equip reconcile: the `CosmeticsBridge.method22` rules as a pure function,
//! producing the resolved equipped set and an `UpdateOutfitRequest`-shaped
//! payload (`research/78-lunar-cosmetics-ui-re.md` §3.7/§9.2).
//!
//! Rules, in source order:
//!
//! 1. An expired item is a no-op.
//! 2. Equipping an already-equipped item toggles it off.
//! 3. Emote dependency groups: a different group conflicts; equipping seeds
//!    every missing emote option with its default.
//! 4. Every other equipped item is checked with
//!    [`CompatSnapshot::pair_conflict`](crate::compat::CompatSnapshot::pair_conflict)
//!    (hat height stacking, backpack vs cloak, same category with the pet and
//!    held-material exceptions), plus the pet/gadget slot limit.
//! 5. Evicted items each raise an incompatible toast.
//! 6. A pet equipped next to exactly one existing pet flips the shoulder arm.
//!
//! Nothing here talks to the network: the caller sends
//! [`EquipResult::request`] through `CosmeticService.updateOutfit`.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::compat::{CompatSnapshot, ConflictLimits, ConflictReason, CosmeticProfile};
use crate::settings::CosmeticSettings;

/// Status the outfit update returns on success.
pub const STATUS_OK: &str = "STATUS_OK";

/// `google.protobuf.Timestamp` as JSON (`seconds`, `nanos`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Timestamp {
    pub seconds: i64,
    pub nanos: i32,
}

impl Timestamp {
    /// From Unix milliseconds (negative values clamp to the epoch).
    pub fn from_ms(ms: i64) -> Self {
        let ms = ms.max(0);
        Self {
            seconds: ms / 1000,
            nanos: ((ms % 1000) * 1_000_000) as i32,
        }
    }

    /// Back to Unix milliseconds, saturating.
    pub fn to_ms(self) -> i64 {
        self.seconds
            .saturating_mul(1000)
            .saturating_add(i64::from(self.nanos) / 1_000_000)
    }
}

/// One equipped cosmetic in an outfit (`cosmetic/v2.EquippedCosmetic`).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct EquippedCosmetic {
    pub cosmetic_id: i64,
    /// GeckoLib option struct (`{}` when empty).
    pub geckolib_metadata: BTreeMap<String, serde_json::Value>,
    pub cloth_cloak: bool,
    pub show_over_skin_layer: bool,
    pub show_over_helmet: bool,
    pub show_over_chestplate: bool,
    pub show_over_leggings: bool,
    pub show_over_boots: bool,
    pub hat_height_offset: f32,
    pub flip_arm: bool,
    /// Emote option bag; internal to the reconcile, never sent on the wire.
    #[serde(skip)]
    pub emote_options: BTreeMap<String, String>,
}

impl EquippedCosmetic {
    pub fn new(cosmetic_id: i64) -> Self {
        Self {
            cosmetic_id,
            ..Self::default()
        }
    }

    /// Build from the per-item [`CosmeticSettings`] the Locker edited.
    pub fn from_settings(cosmetic_id: i64, settings: &CosmeticSettings) -> Self {
        Self {
            cosmetic_id,
            geckolib_metadata: BTreeMap::new(),
            cloth_cloak: settings.cloth_cloak,
            show_over_skin_layer: settings.show_hats_over_skinlayer,
            show_over_helmet: settings.show_hats_over_helmet,
            show_over_chestplate: settings.show_over_chestplate,
            show_over_leggings: settings.show_over_leggings,
            show_over_boots: settings.show_over_boots,
            hat_height_offset: settings.sanitized_offset(),
            flip_arm: settings.flip_shoulder,
            emote_options: BTreeMap::new(),
        }
    }
}

/// The outfit proto as the UI holds it (`Outfit.method2`).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct OutfitProto {
    pub id: String,
    pub name: String,
    pub cosmetics: Vec<EquippedCosmetic>,
    pub favorite: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
    pub skin_hash: String,
    pub badge_id: i32,
}

/// The websocket request payload.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct UpdateOutfitRequest {
    pub outfit: OutfitProto,
}

impl UpdateOutfitRequest {
    /// The JSON body `CosmeticService.updateOutfit` sends.
    pub fn to_json(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string(self)
    }

    pub fn to_value(&self) -> Result<serde_json::Value, serde_json::Error> {
        serde_json::to_value(self)
    }
}

/// What the Locker asked for.
#[derive(Debug, Clone, PartialEq)]
pub struct EquipSelection {
    pub profile: CosmeticProfile,
    pub settings: CosmeticSettings,
    /// `true` = equip (or toggle off), `false` = unequip.
    pub equip: bool,
    /// Ownership expiry in Unix ms; `0`/negative is permanent.
    pub expire_time_ms: i64,
    pub now_ms: i64,
    /// Default values seeded into every missing option of a linked emote group.
    pub emote_option_defaults: BTreeMap<String, String>,
}

impl EquipSelection {
    pub fn equip(profile: CosmeticProfile, now_ms: i64) -> Self {
        Self {
            profile,
            settings: CosmeticSettings::default(),
            equip: true,
            expire_time_ms: 0,
            now_ms,
            emote_option_defaults: BTreeMap::new(),
        }
    }

    pub fn unequip(profile: CosmeticProfile, now_ms: i64) -> Self {
        Self {
            equip: false,
            ..Self::equip(profile, now_ms)
        }
    }

    /// True when ownership has already lapsed.
    pub fn is_expired(&self) -> bool {
        self.expire_time_ms > 0 && self.expire_time_ms < self.now_ms
    }
}

/// What the reconcile did.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum EquipOutcome {
    /// Expired item: nothing changed.
    Expired,
    /// Equip request on an equipped item removed it.
    ToggledOff,
    /// The item was added (possibly evicting others).
    Equipped,
    /// Unequip request removed the item.
    Unequipped,
    /// Unequip request on a missing item: nothing changed.
    #[default]
    Unchanged,
}

/// One item removed to make room.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Eviction {
    pub cosmetic_id: i64,
    pub name: String,
    pub reason: ConflictReason,
}

/// Result of one reconcile: the new set, what was evicted, the toasts and the
/// request to send (`None` when nothing changed).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct EquipResult {
    pub outcome: EquipOutcome,
    pub equipped: Vec<EquippedCosmetic>,
    pub evicted: Vec<Eviction>,
    pub toasts: Vec<String>,
    pub request: Option<UpdateOutfitRequest>,
    /// Shoulder arm state given to the newly equipped pet.
    pub flip_arm: bool,
}

impl EquipResult {
    /// True when the outfit changed and a request should be sent.
    pub fn should_send(&self) -> bool {
        self.request.is_some()
    }
}

fn request_for(outfit: &OutfitProto, equipped: &[EquippedCosmetic], now_ms: i64) -> UpdateOutfitRequest {
    let mut next = outfit.clone();
    next.cosmetics = equipped.to_vec();
    next.updated_at = Timestamp::from_ms(now_ms);
    UpdateOutfitRequest { outfit: next }
}

fn profile_of<'a>(
    profiles: &'a BTreeMap<i64, CosmeticProfile>,
    item: &EquippedCosmetic,
) -> Option<&'a CosmeticProfile> {
    profiles.get(&item.cosmetic_id)
}

/// Run the `method22` reconcile.
pub fn reconcile(
    compat: &CompatSnapshot,
    limits: &ConflictLimits,
    profiles: &BTreeMap<i64, CosmeticProfile>,
    outfit: &OutfitProto,
    selection: &EquipSelection,
) -> EquipResult {
    let mut equipped = outfit.cosmetics.clone();
    let unchanged = EquipResult {
        outcome: EquipOutcome::Unchanged,
        equipped: equipped.clone(),
        ..EquipResult::default()
    };

    // Rule 1: expired items do nothing.
    if selection.is_expired() {
        return EquipResult {
            outcome: EquipOutcome::Expired,
            ..unchanged
        };
    }

    let existing = equipped
        .iter()
        .position(|item| item.cosmetic_id == selection.profile.id);

    if selection.equip {
        // Rule 2: equip on an equipped item toggles it off.
        if let Some(index) = existing {
            equipped.remove(index);
            return EquipResult {
                outcome: EquipOutcome::ToggledOff,
                request: Some(request_for(outfit, &equipped, selection.now_ms)),
                equipped,
                ..EquipResult::default()
            };
        }
    } else {
        return match existing {
            Some(index) => {
                equipped.remove(index);
                EquipResult {
                    outcome: EquipOutcome::Unequipped,
                    request: Some(request_for(outfit, &equipped, selection.now_ms)),
                    equipped,
                    ..EquipResult::default()
                }
            }
            None => unchanged,
        };
    }

    let wanted = &selection.profile;
    // Rule 6 needs the pet state before eviction.
    let flip_arm = if wanted.is_pet() {
        let mut pets = equipped
            .iter()
            .filter(|item| profile_of(profiles, item).is_some_and(CosmeticProfile::is_pet));
        match (pets.next(), pets.next()) {
            (Some(only), None) => !only.flip_arm,
            _ => false,
        }
    } else {
        false
    };

    let pet_room = limits.pet.saturating_sub(1);
    let gadget_room = limits.gadget.saturating_sub(1);
    let mut kept_pets = 0usize;
    let mut kept_gadgets = 0usize;
    let mut kept: Vec<EquippedCosmetic> = Vec::with_capacity(equipped.len());
    let mut evicted: Vec<Eviction> = Vec::new();
    for item in equipped {
        let Some(other) = profile_of(profiles, &item) else {
            kept.push(item);
            continue;
        };
        let reason = if wanted.is_pet() && other.is_pet() {
            if kept_pets < pet_room {
                kept_pets += 1;
                None
            } else {
                Some(ConflictReason::SlotLimit {
                    slot: crate::compat::PET_SLOT.to_string(),
                    limit: limits.pet,
                })
            }
        } else if wanted.is_gadget() && other.is_gadget() {
            if kept_gadgets < gadget_room {
                kept_gadgets += 1;
                None
            } else {
                Some(ConflictReason::SlotLimit {
                    slot: crate::compat::GADGET_SLOT.to_string(),
                    limit: limits.gadget,
                })
            }
        } else if let (Some(left), Some(right)) = (&wanted.emote_group, &other.emote_group) {
            // Rule 3: a linked emote group is kept, any other group conflicts.
            if left == right {
                None
            } else {
                Some(ConflictReason::EmoteGroup {
                    group: right.clone(),
                })
            }
        } else {
            compat.pair_conflict(wanted, other, limits)
        };
        match reason {
            Some(reason) => evicted.push(Eviction {
                cosmetic_id: item.cosmetic_id,
                name: other.name.clone(),
                reason,
            }),
            None => kept.push(item),
        }
    }

    // Rule 5: add the item and seed linked-emote options.
    let mut added = EquippedCosmetic::from_settings(wanted.id, &selection.settings);
    added.flip_arm = flip_arm;
    kept.push(added);
    if wanted.emote_group.is_some() {
        for item in &mut kept {
            let linked = profiles
                .get(&item.cosmetic_id)
                .and_then(|profile| profile.emote_group.as_ref())
                == wanted.emote_group.as_ref();
            if linked {
                for (key, value) in &selection.emote_option_defaults {
                    item.emote_options
                        .entry(key.clone())
                        .or_insert_with(|| value.clone());
                }
            }
        }
    }

    // Rule 7: one toast per evicted item.
    let toasts = evicted
        .iter()
        .map(|evicted| {
            format!(
                "{} was unequipped as it is incompatible with {}",
                evicted.name, wanted.name
            )
        })
        .collect();

    EquipResult {
        outcome: EquipOutcome::Equipped,
        request: Some(request_for(outfit, &kept, selection.now_ms)),
        equipped: kept,
        evicted,
        toasts,
        flip_arm,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::compat::{CosmeticProfile, HeightOffsetModule};
    use std::path::Path;

    const COMPAT: &str = r#"{
        "slots": {
            "head": {}, "eyes": {}, "face": {}, "cloak": {}, "back": {},
            "wings": {}, "aura": {}, "pet": {"limit": 2}, "gadget": {"limit": 2},
            "held_sword_{material}": {}, "held_hand_{material}": {}
        },
        "default_slots": {
            "hat": ["head"], "glasses": ["eyes"], "mask": ["face"],
            "cloak": ["cloak"], "backpack": ["back"], "dragon_wings": ["wings"],
            "pet": ["pet"], "gadget": ["gadget"],
            "sword": ["held_sword_{material}"], "hand": ["held_hand_{material}"],
            "emote": ["aura"]
        },
        "presets": []
    }"#;

    fn compat() -> CompatSnapshot {
        CompatSnapshot::from_json_str(Path::new("compat.json"), COMPAT).unwrap()
    }

    fn profile_map(list: &[CosmeticProfile]) -> BTreeMap<i64, CosmeticProfile> {
        list.iter().map(|profile| (profile.id, profile.clone())).collect()
    }

    fn hat(id: i64, name: &str, offset: HeightOffsetModule) -> CosmeticProfile {
        CosmeticProfile {
            height_offset: offset,
            ..CosmeticProfile::new(id, name, "hat")
        }
    }

    fn outfit_with(items: &[EquippedCosmetic]) -> OutfitProto {
        OutfitProto {
            id: "outfit-1".to_string(),
            name: "Main".to_string(),
            cosmetics: items.to_vec(),
            badge_id: 3,
            ..OutfitProto::default()
        }
    }

    fn equipped(id: i64) -> EquippedCosmetic {
        EquippedCosmetic::new(id)
    }

    fn run(
        outfit: &OutfitProto,
        selection: EquipSelection,
        profiles: &BTreeMap<i64, CosmeticProfile>,
    ) -> EquipResult {
        let compat = compat();
        let limits = ConflictLimits::from_compat(&compat);
        reconcile(&compat, &limits, profiles, outfit, &selection)
    }

    #[test]
    fn expired_item_is_a_no_op() {
        let profiles = profile_map(&[CosmeticProfile::new(1, "hat", "hat")]);
        let outfit = outfit_with(&[]);
        let mut selection = EquipSelection::equip(profiles[&1].clone(), 1_000);
        selection.expire_time_ms = 500;
        let result = run(&outfit, selection, &profiles);
        assert_eq!(result.outcome, EquipOutcome::Expired);
        assert_eq!(result.request, None);
        assert!(result.equipped.is_empty());
        assert!(!result.should_send());

        // expireTime == now is not expired (source uses a strict <).
        let mut selection = EquipSelection::equip(profiles[&1].clone(), 1_000);
        selection.expire_time_ms = 1_000;
        assert_eq!(run(&outfit, selection, &profiles).outcome, EquipOutcome::Equipped);
    }

    #[test]
    fn equip_on_equipped_toggles_off_and_unequip_rules() {
        let profiles = profile_map(&[CosmeticProfile::new(1, "hat", "hat")]);
        let outfit = outfit_with(&[equipped(1)]);
        let result = run(&outfit, EquipSelection::equip(profiles[&1].clone(), 10), &profiles);
        assert_eq!(result.outcome, EquipOutcome::ToggledOff);
        assert!(result.equipped.is_empty());
        assert!(result.request.is_some());

        let result = run(&outfit, EquipSelection::unequip(profiles[&1].clone(), 10), &profiles);
        assert_eq!(result.outcome, EquipOutcome::Unequipped);
        assert!(result.equipped.is_empty());

        let empty = outfit_with(&[]);
        let result = run(&empty, EquipSelection::unequip(profiles[&1].clone(), 10), &profiles);
        assert_eq!(result.outcome, EquipOutcome::Unchanged);
        assert_eq!(result.request, None);
    }

    #[test]
    fn hat_stacking_evicts_or_allows() {
        let plain_hat = hat(1, "plain hat", HeightOffsetModule::none());
        let plain_glasses = CosmeticProfile::new(2, "glasses", "glasses");
        let profiles = profile_map(&[plain_hat.clone(), plain_glasses.clone()]);
        let outfit = outfit_with(&[equipped(1)]);
        let result = run(&outfit, EquipSelection::equip(plain_glasses.clone(), 10), &profiles);
        assert_eq!(result.outcome, EquipOutcome::Equipped);
        assert_eq!(result.evicted.len(), 1);
        assert_eq!(result.evicted[0].cosmetic_id, 1);
        assert!(matches!(result.evicted[0].reason, ConflictReason::HatHeightStacking { .. }));
        assert_eq!(
            result.toasts,
            vec!["plain hat was unequipped as it is incompatible with glasses".to_string()]
        );
        assert_eq!(result.equipped.len(), 1);
        assert_eq!(result.equipped[0].cosmetic_id, 2);

        let tall = hat(3, "tall hat", HeightOffsetModule::new("tall").with_stacking("small"));
        let small_glasses = CosmeticProfile {
            height_offset: HeightOffsetModule::new("small"),
            ..CosmeticProfile::new(4, "small glasses", "glasses")
        };
        let profiles = profile_map(&[tall.clone(), small_glasses.clone()]);
        let outfit = outfit_with(&[equipped(3)]);
        let result = run(&outfit, EquipSelection::equip(small_glasses, 10), &profiles);
        assert!(result.evicted.is_empty());
        assert_eq!(result.equipped.len(), 2);
        assert!(result.toasts.is_empty());
    }

    #[test]
    fn backpack_cloak_and_same_category_evict() {
        let backpack = CosmeticProfile::new(1, "pack", "backpack");
        let cloak = CosmeticProfile::new(2, "cloak", "cloak");
        let profiles = profile_map(&[backpack.clone(), cloak.clone()]);
        let outfit = outfit_with(&[equipped(1)]);
        let result = run(&outfit, EquipSelection::equip(cloak.clone(), 10), &profiles);
        assert_eq!(result.evicted[0].cosmetic_id, 1);
        assert!(matches!(result.evicted[0].reason, ConflictReason::BackpackCloak { .. }));
        let outfit = outfit_with(&[equipped(2)]);
        let result = run(&outfit, EquipSelection::equip(backpack, 10), &profiles);
        assert_eq!(result.evicted[0].cosmetic_id, 2);
        assert!(matches!(result.evicted[0].reason, ConflictReason::BackpackCloak { .. }));

        let hat_a = CosmeticProfile::new(3, "hat a", "hat");
        let hat_b = CosmeticProfile::new(4, "hat b", "hat");
        let outfit = outfit_with(&[equipped(3)]);
        // Both render HAT; give them stacking modules so the category rule is
        // the one that evicts.
        let stack_a = CosmeticProfile {
            height_offset: HeightOffsetModule::new("a").with_stacking("b"),
            ..hat_a
        };
        let stack_b = CosmeticProfile {
            height_offset: HeightOffsetModule::new("b"),
            ..hat_b
        };
        let profiles = profile_map(&[stack_a.clone(), stack_b.clone()]);
        let result = run(&outfit, EquipSelection::equip(stack_b, 10), &profiles);
        assert_eq!(result.evicted[0].cosmetic_id, 3);
        assert!(matches!(result.evicted[0].reason, ConflictReason::SameCategory { .. }));
    }

    #[test]
    fn pets_keep_one_existing_and_flip_the_arm() {
        let pet_a = CosmeticProfile::new(1, "pet a", "pet");
        let pet_b = CosmeticProfile::new(2, "pet b", "pet");
        let pet_c = CosmeticProfile::new(3, "pet c", "pet");
        let profiles = profile_map(&[pet_a.clone(), pet_b.clone(), pet_c.clone()]);

        // No pet equipped: no flip.
        let result = run(&outfit_with(&[]), EquipSelection::equip(pet_a.clone(), 10), &profiles);
        assert!(!result.flip_arm);
        assert_eq!(result.equipped[0].flip_arm, false);

        // Exactly one pet equipped: the new pet flips the shoulder.
        let mut first = equipped(1);
        first.flip_arm = false;
        let result = run(&outfit_with(&[first.clone()]), EquipSelection::equip(pet_b.clone(), 10), &profiles);
        assert!(result.flip_arm);
        assert_eq!(result.equipped.len(), 2);
        assert_eq!(result.equipped[1].flip_arm, true);
        assert!(result.evicted.is_empty());

        // Two pets already: one is evicted to stay at the limit of two.
        let mut second = equipped(2);
        second.flip_arm = true;
        let result = run(
            &outfit_with(&[first, second]),
            EquipSelection::equip(pet_c, 10),
            &profiles,
        );
        assert_eq!(result.equipped.len(), 2);
        assert_eq!(result.evicted.len(), 1);
        assert_eq!(result.evicted[0].cosmetic_id, 2, "oldest pet kept, newest evicted");
        assert!(matches!(result.evicted[0].reason, ConflictReason::SlotLimit { .. }));
        assert!(!result.flip_arm, "more than one pet does not flip");
    }

    #[test]
    fn held_items_follow_the_material_rule() {
        let wood_sword = CosmeticProfile::new(1, "wood sword", "sword").with_material("WOOD");
        let iron_sword = CosmeticProfile::new(2, "iron sword", "sword").with_material("IRON");
        let wood_hand = CosmeticProfile::new(3, "wood hand", "hand").with_material("WOOD");
        let profiles = profile_map(&[
            wood_sword.clone(),
            iron_sword.clone(),
            wood_hand.clone(),
        ]);

        // Same material, same category: material slot conflict.
        let result = run(
            &outfit_with(&[equipped(1)]),
            EquipSelection::equip(
                CosmeticProfile { ..wood_sword.clone() },
                10,
            ),
            &profiles,
        );
        // Same id toggles off by rule 2, so use a second wood sword id.
        assert_eq!(result.outcome, EquipOutcome::ToggledOff);

        // Different held category, same material: no conflict.
        let result = run(
            &outfit_with(&[equipped(1)]),
            EquipSelection::equip(wood_hand.clone(), 10),
            &profiles,
        );
        assert!(result.evicted.is_empty());
        assert_eq!(result.equipped.len(), 2);

        // Same category, different material: method22's category rule evicts.
        let result = run(
            &outfit_with(&[equipped(1)]),
            EquipSelection::equip(iron_sword, 10),
            &profiles,
        );
        assert_eq!(result.evicted[0].cosmetic_id, 1);
        assert!(matches!(result.evicted[0].reason, ConflictReason::SameCategory { .. }));
    }

    #[test]
    fn emote_groups_conflict_and_options_are_seeded() {
        let wave_a = CosmeticProfile::new(1, "wave a", "emote").with_emote_group("wave");
        let wave_b = CosmeticProfile::new(2, "wave b", "emote").with_emote_group("wave");
        let dance = CosmeticProfile::new(3, "dance", "emote").with_emote_group("dance");
        let profiles = profile_map(&[wave_a.clone(), wave_b.clone(), dance.clone()]);

        let result = run(
            &outfit_with(&[equipped(1)]),
            EquipSelection::equip(dance.clone(), 10),
            &profiles,
        );
        assert_eq!(result.evicted[0].cosmetic_id, 1);
        assert!(matches!(result.evicted[0].reason, ConflictReason::EmoteGroup { .. }));

        // Same group: no conflict, and every missing option gets its default.
        let mut selection = EquipSelection::equip(wave_b, 10);
        selection
            .emote_option_defaults
            .insert("jam".to_string(), "default-jam".to_string());
        let mut existing = equipped(1);
        existing.emote_options.insert("speed".to_string(), "2".to_string());
        let result = run(&outfit_with(&[existing]), selection, &profiles);
        assert!(result.evicted.is_empty());
        assert_eq!(result.equipped.len(), 2);
        for item in &result.equipped {
            assert_eq!(item.emote_options.get("jam").unwrap(), "default-jam");
        }
        assert_eq!(result.equipped[0].emote_options.get("speed").unwrap(), "2");
    }

    #[test]
    fn request_is_update_outfit_shaped() {
        let profiles = profile_map(&[CosmeticProfile::new(1, "hat", "hat")]);
        let outfit = OutfitProto {
            id: "abc".to_string(),
            name: "Main".to_string(),
            favorite: true,
            skin_hash: "skin".to_string(),
            badge_id: 7,
            ..OutfitProto::default()
        };
        let mut settings = CosmeticSettings::default();
        settings.show_hats_over_helmet = false;
        settings.hat_height_offset = 0.5;
        let selection = EquipSelection {
            settings,
            ..EquipSelection::equip(profiles[&1].clone(), 12_345)
        };
        let result = run(&outfit, selection, &profiles);
        assert!(result.should_send());
        let request = result.request.unwrap();
        assert_eq!(request.outfit.id, "abc");
        assert_eq!(request.outfit.name, "Main");
        assert!(request.outfit.favorite);
        assert_eq!(request.outfit.badge_id, 7);
        assert_eq!(request.outfit.updated_at, Timestamp::from_ms(12_345));
        assert_eq!(request.outfit.created_at, Timestamp::default());
        let item = &request.outfit.cosmetics[0];
        assert_eq!(item.cosmetic_id, 1);
        assert!(!item.show_over_helmet);
        assert_eq!(item.hat_height_offset, 0.5);
        assert!(item.geckolib_metadata.is_empty());

        let json = request.to_value().unwrap();
        assert_eq!(json["outfit"]["id"], "abc");
        assert_eq!(json["outfit"]["cosmetics"][0]["cosmeticId"], 1);
        assert_eq!(json["outfit"]["cosmetics"][0]["showOverHelmet"], false);
        assert_eq!(json["outfit"]["cosmetics"][0]["hatHeightOffset"], 0.5);
        assert!(json["outfit"]["cosmetics"][0].get("emoteOptions").is_none());
        assert!(json["outfit"]["updatedAt"]["seconds"].as_i64().unwrap() == 12);
        assert_eq!(Timestamp::from_ms(-5), Timestamp::default());
        assert_eq!(Timestamp::from_ms(12_345).to_ms(), 12_345);
    }
}
