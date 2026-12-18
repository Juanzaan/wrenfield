//! Bounded client-side state for the Apollo module messages decoded from `lunar:apollo`.
//!
//! [`ApolloModuleState`] keeps the latest state for every Apollo module family: beacon beams,
//! borders, cooldowns, notifications, titles, team members, staff-mod toggles, configurable
//! settings, holograms, markers, nametag/glow/limb/entity overrides, height limits, TNT
//! countdowns, vignette, ping markers, stopwatches, buttons, chat, inventory, server links,
//! totem counters, nick hider, rich presence, player world, mod settings and transfer state.
//! Every collection has a hard cap (see the `MAX_*` constants), expiry is a Unix-millisecond
//! deadline derived from the message's `Duration` at receipt time (so it survives a JSON
//! snapshot round trip), and the whole state sits behind one `Mutex` that is never held across
//! JNI. Families without a typed view still land in `last_events`, so every decoded module
//! message is retained in bounded form.
//!
//! [`ApolloModuleSnapshot`] is the JSON form written by the agent when `apollo-state=<file>`
//! is configured; it is saved atomically (temp sibling + rename) like the waypoint snapshot.
//! [`ApolloRenderPush`] is the helper-ready projection (one lock, no JNI) used by the render
//! thread to call the `OjbsWorld` / `OjbsHelper` setters.

// The accessor surface and the snapshot loader are part of this module's API (and are
// exercised by the tests); the cdylib agent itself only uses a subset at runtime.
#![cfg_attr(not(test), allow(dead_code))]

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fs;
use std::io;
use std::ops::{Deref, DerefMut};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

use serde::{Deserialize, Serialize};

use ojbs_core::apollo::{
    self, AddStopwatch, AddTimer, ApolloAnyMessage, BeamMessage, BorderMessage, Button,
    ButtonMessage, ButtonUpdate, ChatButton, ChatMessage, ChatPopup, ChatTab, ColoredFireMessage,
    ConfigurableMessage, ConfigurableSettings, CooldownMessage, CosmeticMessage,
    DisplayBeaconBeam, DisplayBorder, DisplayCooldown, DisplayHologram, DisplayLiveChatMessage,
    DisplayMarker, DisplayNotification, DisplayPlayerPing, DisplayTitle, DisplayVignette, Duration,
    EntityId, EntityMessage, EvntMessage, GlowMessage, HeightLimitMessage, HologramMessage,
    InventoryButton, InventoryMessage, LimbMessage, MarkerDisplayCondition, MarkerFlagKind,
    MarkerMessage, MarkerTarget,
    MarkerTargetKind, ModGroup, ModOptionStatus, ModSettingMessage, NametagMessage,
    NickHiderMessage, NotificationMessage, OverrideHeightLimit, OverrideNametag, OverrideNickHider,
    OverrideServerRichPresence, PingMarkerMessage, RichPresenceMessage, ServerLink,
    ServerLinkMessage, SetPingMarkerType, StaffModMessage, StopwatchMessage, TeamMember, TeamMessage,
    TitleMessage, TntCountdownMessage, TotemCounterMessage, TransferMessage, UpdatePlayerWorld,
    Uuid, VignetteMessage,
};

/// Maximum retained beacon beams (keyed by id).
pub const MAX_BEAMS: usize = 64;
/// Maximum retained world borders (keyed by id).
pub const MAX_BORDERS: usize = 8;
/// Maximum retained cooldown HUD entries (keyed by name).
pub const MAX_COOLDOWNS: usize = 32;
/// Maximum retained notifications (oldest dropped first).
pub const MAX_NOTIFICATIONS: usize = 8;
/// Maximum retained title slots (`Unspecified`, `Title`, `Subtitle`).
pub const MAX_TITLE_TYPES: usize = 3;
/// Maximum retained team members (one full server snapshot).
pub const MAX_TEAM_MEMBERS: usize = 64;
/// Maximum retained staff-mod ids.
pub const MAX_STAFF_MODS: usize = 64;
/// Maximum retained configurable settings (keyed by target name).
pub const MAX_CONFIGURABLE: usize = 128;
/// Maximum retained holograms (mirrors `OjbsWorld.MAX_HOLOGRAMS`).
pub const MAX_HOLOGRAMS: usize = 16;
/// Maximum retained markers (mirrors `OjbsWorld.MAX_MARKERS`, Lunar's own cap).
pub const MAX_MARKERS: usize = 12;
/// Maximum retained nametag overrides (mirrors `OjbsWorld.MAX_NAMETAG_ENTRIES`).
pub const MAX_NAMETAGS: usize = 64;
/// Maximum retained glow colours (mirrors `OjbsWorld.MAX_GLOW_ENTRIES`).
pub const MAX_GLOW: usize = 64;
/// Maximum retained limb masks (mirrors `OjbsWorld.MAX_LIMB_ENTRIES`).
pub const MAX_LIMB: usize = 64;
/// Maximum retained entity overrides (mirrors `OjbsWorld.MAX_OVERRIDE_ENTRIES`).
pub const MAX_ENTITY_OVERRIDES: usize = 64;
/// Maximum retained coloured-fire overrides.
pub const MAX_COLORED_FIRE: usize = 64;
/// Maximum retained per-world height limits.
pub const MAX_HEIGHT_LIMITS: usize = 16;
/// Maximum retained TNT countdowns (mirrors `OjbsWorld.MAX_TNT_ENTRIES`).
pub const MAX_TNT: usize = 16;
/// Maximum retained ping-marker types.
pub const MAX_PING_TYPES: usize = 32;
/// Maximum retained player pings.
pub const MAX_PLAYER_PINGS: usize = 16;
/// Maximum retained stopwatch definitions.
pub const MAX_STOPWATCHES: usize = 16;
/// Maximum retained timer definitions.
pub const MAX_TIMERS: usize = 16;
/// Maximum retained Apollo buttons.
pub const MAX_BUTTONS: usize = 32;
/// Maximum retained chat buttons.
pub const MAX_CHAT_BUTTONS: usize = 16;
/// Maximum retained chat tabs.
pub const MAX_CHAT_TABS: usize = 16;
/// Maximum retained chat popups.
pub const MAX_CHAT_POPUPS: usize = 8;
/// Maximum retained live chat messages.
pub const MAX_LIVE_CHAT: usize = 64;
/// Maximum retained inventory buttons.
pub const MAX_INVENTORY_BUTTONS: usize = 16;
/// Maximum retained server links.
pub const MAX_SERVER_LINKS: usize = 16;
/// Maximum retained totem counters.
pub const MAX_TOTEM_COUNTERS: usize = 64;
/// Maximum retained mod groups from an `InstalledModsResponse`.
pub const MAX_MOD_GROUPS: usize = 32;
/// Maximum retained mod options from a `ModStatusResponse`.
pub const MAX_MOD_OPTIONS: usize = 128;
/// Maximum retained distinct module families in the last-event map.
pub const MAX_LAST_EVENTS: usize = 64;
/// Maximum retained raw recent messages (keyed by full type name).
pub const MAX_RECENT_MESSAGES: usize = 64;
/// Longest last-event summary kept (the wire text is server-controlled).
pub const MAX_EVENT_SUMMARY_CHARS: usize = 256;

/// One module entry plus its expiry deadline.
///
/// `expires_at_ms` is a Unix-millisecond deadline (`None` = no expiry). The deadline is
/// computed when the message is received, so it serializes and a restored snapshot keeps the
/// remaining lifetime.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct TimedEntry<T> {
    pub value: T,
    pub expires_at_ms: Option<u64>,
}

impl<T> TimedEntry<T> {
    fn new(value: T, expires_at_ms: Option<u64>) -> Self {
        Self {
            value,
            expires_at_ms,
        }
    }

    fn expired(&self, now_ms: u64) -> bool {
        matches!(self.expires_at_ms, Some(deadline) if deadline <= now_ms)
    }
}

/// The module state itself; every collection is capped.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ApolloModules {
    pub beams: Vec<DisplayBeaconBeam>,
    pub borders: Vec<DisplayBorder>,
    pub cooldowns: Vec<TimedEntry<DisplayCooldown>>,
    pub notifications: VecDeque<TimedEntry<DisplayNotification>>,
    /// Latest title per `TitleType` value (only the three schema values are tracked).
    /// String keys keep the flattened snapshot JSON shape (integer map keys do not
    /// survive `#[serde(flatten)]`); [`ApolloModuleState::titles`] returns the typed map.
    pub titles: BTreeMap<String, TimedEntry<DisplayTitle>>,
    pub team_members: Vec<TeamMember>,
    pub staff_mods: BTreeSet<i32>,
    pub configurable: BTreeMap<String, ConfigurableSettings>,

    // ---- modules with retained render state ------------------------------------------------
    pub holograms: Vec<DisplayHologram>,
    pub markers: Vec<TimedEntry<DisplayMarker>>,
    /// `uuid -> nametag override` (lines + visibility).
    pub nametags: BTreeMap<String, OverrideNametag>,
    /// `uuid -> ARGB`, `i32::MIN` for "glow with the default colour".
    pub glow: BTreeMap<String, i32>,
    /// `uuid -> body/armour bitmask` (the `OjbsWorld` bit layout).
    pub limb_masks: BTreeMap<String, i32>,
    pub rainbow_sheep: BTreeSet<String>,
    pub flipped_entities: BTreeSet<String>,
    /// `uuid -> ARGB` fire tint.
    pub colored_fire: BTreeMap<String, u32>,
    /// `world -> height limit override`.
    pub height_limits: BTreeMap<String, OverrideHeightLimit>,
    /// `entity key -> remaining fuse ticks`.
    pub tnt_countdowns: BTreeMap<String, i32>,
    pub vignette: Option<DisplayVignette>,
    pub ping_types: BTreeMap<String, SetPingMarkerType>,
    pub player_pings: Vec<TimedEntry<DisplayPlayerPing>>,
    pub stopwatches: BTreeMap<String, AddStopwatch>,
    pub timers: BTreeMap<String, AddTimer>,
    pub running_stopwatches: BTreeSet<String>,
    pub running_timers: BTreeSet<String>,
    pub buttons: BTreeMap<String, Button>,
    /// Latest `ButtonUpdate` (the update message carries no id of its own).
    pub button_update: Option<ButtonUpdate>,
    pub chat_buttons: BTreeMap<String, ChatButton>,
    pub chat_tabs: BTreeMap<String, ChatTab>,
    pub chat_popups: BTreeMap<String, ChatPopup>,
    pub live_chat: BTreeMap<String, DisplayLiveChatMessage>,
    pub inventory_buttons: BTreeMap<String, InventoryButton>,
    pub server_links: BTreeMap<String, ServerLink>,
    pub totem_counters: BTreeMap<String, i32>,
    pub nick_hider: Option<OverrideNickHider>,
    pub rich_presence: Option<OverrideServerRichPresence>,
    pub player_world: Option<UpdatePlayerWorld>,
    pub installed_mods: Vec<ModGroup>,
    pub mod_options: BTreeMap<String, ModOptionStatus>,
    pub transfer: Option<TransferMessage>,
    pub cosmetic: Option<CosmeticMessage>,
    pub evnt: Option<EvntMessage>,
    /// One-line summary per Apollo module family (every family lands here).
    pub last_events: BTreeMap<String, String>,
    /// Full most recent message per type, for typed getters. Snapshotting only keeps
    /// [`Self::last_events`], so a restored state has no raw messages.
    #[serde(skip)]
    recent: BTreeMap<String, ApolloAnyMessage>,
}

impl ApolloModules {
    /// Apply one decoded message. Returns `true` when the retained state changed.
    fn apply(&mut self, message: &ApolloAnyMessage, now_ms: u64) -> bool {
        let changed = match message {
            ApolloAnyMessage::Beam(message) => match message {
                BeamMessage::Display(beam) => {
                    upsert(&mut self.beams, beam.clone(), MAX_BEAMS, |b| b.id.clone())
                }
                BeamMessage::Remove(id) => remove_keyed(&mut self.beams, id, |b| b.id.clone()),
                BeamMessage::Reset => clear_vec(&mut self.beams),
            },
            ApolloAnyMessage::Border(message) => match message {
                BorderMessage::Display(border) => {
                    upsert(&mut self.borders, border.clone(), MAX_BORDERS, |b| b.id.clone())
                }
                BorderMessage::Remove(id) => remove_keyed(&mut self.borders, id, |b| b.id.clone()),
                BorderMessage::Reset => clear_vec(&mut self.borders),
            },
            ApolloAnyMessage::Cooldown(message) => match message {
                CooldownMessage::Display(cooldown) => {
                    let entry = TimedEntry::new(
                        cooldown.clone(),
                        deadline_ms(now_ms, cooldown.duration),
                    );
                    upsert(&mut self.cooldowns, entry, MAX_COOLDOWNS, |e| {
                        e.value.name.clone()
                    })
                }
                CooldownMessage::Remove(name) => {
                    remove_keyed(&mut self.cooldowns, name, |e| e.value.name.clone())
                }
                CooldownMessage::Reset => clear_vec(&mut self.cooldowns),
            },
            ApolloAnyMessage::Notification(message) => match message {
                NotificationMessage::Display(notification) => {
                    let entry = TimedEntry::new(
                        notification.clone(),
                        deadline_ms(now_ms, notification.display_time),
                    );
                    if self.notifications.len() >= MAX_NOTIFICATIONS {
                        self.notifications.pop_front();
                    }
                    self.notifications.push_back(entry);
                    true
                }
                NotificationMessage::Reset => {
                    let changed = !self.notifications.is_empty();
                    self.notifications.clear();
                    changed
                }
            },
            ApolloAnyMessage::Title(message) => match message {
                TitleMessage::Display(title) => {
                    if !(0..=2).contains(&title.title_type) {
                        return false;
                    }
                    let entry = TimedEntry::new(title.clone(), title_deadline_ms(now_ms, title));
                    let key = title.title_type.to_string();
                    match self.titles.get_mut(&key) {
                        Some(existing) if *existing == entry => false,
                        Some(existing) => {
                            *existing = entry;
                            true
                        }
                        None => {
                            if self.titles.len() >= MAX_TITLE_TYPES {
                                if let Some(first) = self.titles.keys().next().cloned() {
                                    self.titles.remove(&first);
                                }
                            }
                            self.titles.insert(key, entry);
                            true
                        }
                    }
                }
                TitleMessage::Reset => {
                    let changed = !self.titles.is_empty();
                    self.titles.clear();
                    changed
                }
            },
            ApolloAnyMessage::Team(message) => match message {
                TeamMessage::Update(update) => {
                    let capped: Vec<TeamMember> = update
                        .members
                        .iter()
                        .take(MAX_TEAM_MEMBERS)
                        .cloned()
                        .collect();
                    if self.team_members == capped {
                        false
                    } else {
                        self.team_members = capped;
                        true
                    }
                }
                TeamMessage::Reset => clear_vec(&mut self.team_members),
            },
            ApolloAnyMessage::StaffMod(message) => match message {
                StaffModMessage::Enable(enable) => {
                    let mut changed = false;
                    for id in &enable.staff_mods {
                        if self.staff_mods.contains(id) {
                            continue;
                        }
                        if self.staff_mods.len() >= MAX_STAFF_MODS {
                            break;
                        }
                        changed |= self.staff_mods.insert(*id);
                    }
                    changed
                }
                StaffModMessage::Disable(disable) => {
                    let mut changed = false;
                    for id in &disable.staff_mods {
                        changed |= self.staff_mods.remove(id);
                    }
                    changed
                }
            },
            ApolloAnyMessage::Configurable(message) => match message {
                ConfigurableMessage::Override(override_message) => {
                    let mut changed = false;
                    for settings in &override_message.configurable_settings {
                        changed |= insert_configurable(&mut self.configurable, settings);
                    }
                    changed
                }
                ConfigurableMessage::Settings(settings) => {
                    insert_configurable(&mut self.configurable, settings)
                }
            },
            ApolloAnyMessage::Hologram(message) => match message {
                HologramMessage::Display(display) => upsert(
                    &mut self.holograms,
                    display.clone(),
                    MAX_HOLOGRAMS,
                    |h| h.id.clone(),
                ),
                HologramMessage::Remove(id) => {
                    remove_keyed(&mut self.holograms, id, |h| h.id.clone())
                }
                HologramMessage::Reset => clear_vec(&mut self.holograms),
            },
            ApolloAnyMessage::Marker(message) => match message {
                MarkerMessage::Display(display) => {
                    let entry =
                        TimedEntry::new(display.clone(), deadline_ms(now_ms, display.duration));
                    upsert(&mut self.markers, entry, MAX_MARKERS, |e| e.value.id.clone())
                }
                MarkerMessage::Remove(id) => {
                    remove_keyed(&mut self.markers, id, |e| e.value.id.clone())
                }
                MarkerMessage::Reset => clear_vec(&mut self.markers),
            },
            ApolloAnyMessage::Nametag(message) => match message {
                NametagMessage::Override(override_message) => {
                    let Some(key) = uuid_key(override_message.player_uuid) else {
                        return false;
                    };
                    insert_capped(
                        &mut self.nametags,
                        key,
                        override_message.clone(),
                        MAX_NAMETAGS,
                    )
                }
                NametagMessage::Reset(reset) => match uuid_key(reset.player_uuid) {
                    Some(key) => self.nametags.remove(&key).is_some(),
                    None => false,
                },
                NametagMessage::ResetAll => clear_map(&mut self.nametags),
            },
            ApolloAnyMessage::Glow(message) => match message {
                GlowMessage::Override(override_message) => {
                    let Some(key) = uuid_key(override_message.player_uuid) else {
                        return false;
                    };
                    let color = override_message.color.map_or(i32::MIN, |c| c as i32);
                    insert_capped(&mut self.glow, key, color, MAX_GLOW)
                }
                GlowMessage::Reset(reset) => match uuid_key(reset.player_uuid) {
                    Some(key) => self.glow.remove(&key).is_some(),
                    None => false,
                },
                GlowMessage::ResetAll => clear_map(&mut self.glow),
            },
            ApolloAnyMessage::Limb(message) => match message {
                LimbMessage::HideArmor(hide) => update_limb_mask(
                    &mut self.limb_masks,
                    hide.player_uuid,
                    hide.armor_pieces.iter().fold(0, |mask, piece| {
                        if (1..=4).contains(piece) {
                            mask | (1 << (7 + piece))
                        } else {
                            mask
                        }
                    }),
                    0,
                ),
                LimbMessage::ResetArmor(reset) => update_limb_mask(
                    &mut self.limb_masks,
                    reset.player_uuid,
                    0,
                    reset.armor_pieces.iter().fold(0, |mask, piece| {
                        if (1..=4).contains(piece) {
                            mask | (1 << (7 + piece))
                        } else {
                            mask
                        }
                    }),
                ),
                LimbMessage::HideBody(hide) => update_limb_mask(
                    &mut self.limb_masks,
                    hide.player_uuid,
                    hide.body_parts.iter().fold(0, |mask, part| {
                        if (1..=6).contains(part) {
                            mask | (1 << (part - 1))
                        } else {
                            mask
                        }
                    }),
                    0,
                ),
                LimbMessage::ResetBody(reset) => update_limb_mask(
                    &mut self.limb_masks,
                    reset.player_uuid,
                    0,
                    reset.body_parts.iter().fold(0, |mask, part| {
                        if (1..=6).contains(part) {
                            mask | (1 << (part - 1))
                        } else {
                            mask
                        }
                    }),
                ),
            },
            ApolloAnyMessage::Entity(message) => match message {
                EntityMessage::OverrideRainbowSheep(list) => {
                    insert_entities(&mut self.rainbow_sheep, &list.entity_ids, true)
                }
                EntityMessage::ResetRainbowSheep(list) => {
                    insert_entities(&mut self.rainbow_sheep, &list.entity_ids, false)
                }
                EntityMessage::Flip(list) => {
                    insert_entities(&mut self.flipped_entities, &list.entity_ids, true)
                }
                EntityMessage::ResetFliped(list) => {
                    insert_entities(&mut self.flipped_entities, &list.entity_ids, false)
                }
            },
            ApolloAnyMessage::ColoredFire(message) => match message {
                ColoredFireMessage::Override(override_message) => {
                    let Some(key) = uuid_key(override_message.player_uuid) else {
                        return false;
                    };
                    insert_capped(
                        &mut self.colored_fire,
                        key,
                        override_message.color.unwrap_or(0),
                        MAX_COLORED_FIRE,
                    )
                }
                ColoredFireMessage::Reset(reset) => match uuid_key(reset.player_uuid) {
                    Some(key) => self.colored_fire.remove(&key).is_some(),
                    None => false,
                },
                ColoredFireMessage::ResetAll => clear_map(&mut self.colored_fire),
            },
            ApolloAnyMessage::HeightLimit(message) => match message {
                HeightLimitMessage::Override(override_message) => insert_capped(
                    &mut self.height_limits,
                    override_message.world.clone(),
                    override_message.clone(),
                    MAX_HEIGHT_LIMITS,
                ),
                HeightLimitMessage::Remove(remove) => {
                    self.height_limits.remove(&remove.world).is_some()
                }
                HeightLimitMessage::Reset => clear_map(&mut self.height_limits),
            },
            ApolloAnyMessage::TntCountdown(message) => match message {
                TntCountdownMessage::Set(set) => {
                    let Some(key) = entity_key(set.entity_id.as_ref()) else {
                        return false;
                    };
                    insert_capped(
                        &mut self.tnt_countdowns,
                        key,
                        set.duration_ticks.clamp(0, 80),
                        MAX_TNT,
                    )
                }
            },
            ApolloAnyMessage::Vignette(message) => match message {
                VignetteMessage::Display(display) => {
                    if self.vignette.as_ref() == Some(display) {
                        false
                    } else {
                        self.vignette = Some(display.clone());
                        true
                    }
                }
                VignetteMessage::Reset => self.vignette.take().is_some(),
            },
            ApolloAnyMessage::PingMarker(message) => match message {
                PingMarkerMessage::SetType(set) => insert_capped(
                    &mut self.ping_types,
                    set.id.clone(),
                    set.clone(),
                    MAX_PING_TYPES,
                ),
                PingMarkerMessage::SetTypes(set) => {
                    let mut changed = clear_map(&mut self.ping_types);
                    for marker_type in set.types.iter().take(MAX_PING_TYPES) {
                        changed |= self
                            .ping_types
                            .insert(marker_type.id.clone(), marker_type.clone())
                            .is_none();
                    }
                    changed
                }
                PingMarkerMessage::RemoveType(remove) => {
                    self.ping_types.remove(&remove.id).is_some()
                }
                PingMarkerMessage::ResetTypes => clear_map(&mut self.ping_types),
                PingMarkerMessage::Request(_) => false,
                PingMarkerMessage::Display(display) => {
                    let entry =
                        TimedEntry::new(display.clone(), deadline_ms(now_ms, display.duration));
                    upsert(&mut self.player_pings, entry, MAX_PLAYER_PINGS, |e| {
                        uuid_key(e.value.id).unwrap_or_else(|| "default".to_string())
                    })
                }
                PingMarkerMessage::Remove(remove) => {
                    let Some(key) = uuid_key(remove.id) else {
                        return false;
                    };
                    remove_keyed(&mut self.player_pings, &key, |e| {
                        uuid_key(e.value.id).unwrap_or_else(|| "default".to_string())
                    })
                }
                PingMarkerMessage::Reset => clear_vec(&mut self.player_pings),
            },
            ApolloAnyMessage::Stopwatch(message) => match message {
                StopwatchMessage::AddStopwatch(add) => insert_capped(
                    &mut self.stopwatches,
                    add.id.clone(),
                    add.clone(),
                    MAX_STOPWATCHES,
                ),
                StopwatchMessage::RemoveStopwatch(id) => {
                    let removed = self.stopwatches.remove(&id.id).is_some();
                    removed | self.running_stopwatches.remove(&id.id)
                }
                StopwatchMessage::StartStopwatch(id) => {
                    insert_set_capped(&mut self.running_stopwatches, id.id.clone(), MAX_STOPWATCHES)
                }
                StopwatchMessage::StopStopwatch(id) => self.running_stopwatches.remove(&id.id),
                StopwatchMessage::ResetStopwatch(id) => self.running_stopwatches.remove(&id.id),
                StopwatchMessage::ResetStopwatches => {
                    let changed = !self.stopwatches.is_empty() || !self.running_stopwatches.is_empty();
                    self.stopwatches.clear();
                    self.running_stopwatches.clear();
                    changed
                }
                StopwatchMessage::AddTimer(add) => {
                    insert_capped(&mut self.timers, add.id.clone(), add.clone(), MAX_TIMERS)
                }
                StopwatchMessage::RemoveTimer(id) => {
                    let removed = self.timers.remove(&id.id).is_some();
                    removed | self.running_timers.remove(&id.id)
                }
                StopwatchMessage::StartTimer(id) => {
                    insert_set_capped(&mut self.running_timers, id.id.clone(), MAX_TIMERS)
                }
                StopwatchMessage::StopTimer(id) => self.running_timers.remove(&id.id),
                StopwatchMessage::ResetTimer(id) => self.running_timers.remove(&id.id),
                StopwatchMessage::ResetTimers => {
                    let changed = !self.timers.is_empty() || !self.running_timers.is_empty();
                    self.timers.clear();
                    self.running_timers.clear();
                    changed
                }
            },
            ApolloAnyMessage::Button(message) => match message {
                ButtonMessage::Button(button) => {
                    insert_capped(&mut self.buttons, button.id.clone(), button.clone(), MAX_BUTTONS)
                }
                ButtonMessage::Update(update) => {
                    if self.button_update.as_ref() == Some(update) {
                        false
                    } else {
                        self.button_update = Some(update.clone());
                        true
                    }
                }
                _ => false,
            },
            ApolloAnyMessage::Chat(message) => self.apply_chat(message),
            ApolloAnyMessage::Inventory(message) => match message {
                InventoryMessage::Button(button) => {
                    let Some(id) = button.button.as_ref().map(|b| b.id.clone()) else {
                        return false;
                    };
                    insert_capped(
                        &mut self.inventory_buttons,
                        id,
                        button.clone(),
                        MAX_INVENTORY_BUTTONS,
                    )
                }
                InventoryMessage::Display(display) => {
                    let mut changed = clear_map(&mut self.inventory_buttons);
                    for button in display.inventory_buttons.iter().take(MAX_INVENTORY_BUTTONS) {
                        let Some(id) = button.button.as_ref().map(|b| b.id.clone()) else {
                            continue;
                        };
                        changed |= self
                            .inventory_buttons
                            .insert(id, button.clone())
                            .is_none();
                    }
                    changed
                }
                InventoryMessage::Remove(remove) => {
                    self.inventory_buttons.remove(&remove.id).is_some()
                }
                InventoryMessage::Reset => clear_map(&mut self.inventory_buttons),
                InventoryMessage::Update(update) => {
                    let Some(button) = self.inventory_buttons.get_mut(&update.id) else {
                        return false;
                    };
                    let Some(next) = update.update.as_ref() else {
                        return false;
                    };
                    let mut replacement = button.clone();
                    if let Some(content) = &next.content {
                        if let Some(inner) = replacement.button.as_mut() {
                            inner.content = Some(content.clone());
                        }
                    }
                    if let Some(tooltip) = &next.tooltip {
                        if let Some(inner) = replacement.button.as_mut() {
                            inner.tooltip = Some(tooltip.clone());
                        }
                    }
                    if replacement == *button {
                        false
                    } else {
                        *button = replacement;
                        true
                    }
                }
            },
            ApolloAnyMessage::ServerLink(message) => match message {
                ServerLinkMessage::Add(add) => {
                    let mut changed = false;
                    for link in add.server_links.iter().take(MAX_SERVER_LINKS) {
                        changed |= insert_capped(
                            &mut self.server_links,
                            link.id.clone(),
                            link.clone(),
                            MAX_SERVER_LINKS,
                        );
                    }
                    changed
                }
                ServerLinkMessage::Remove(remove) => {
                    let mut changed = false;
                    for id in &remove.server_link_ids {
                        changed |= self.server_links.remove(id).is_some();
                    }
                    changed
                }
                ServerLinkMessage::Reset => clear_map(&mut self.server_links),
                ServerLinkMessage::Link(link) => insert_capped(
                    &mut self.server_links,
                    link.id.clone(),
                    link.clone(),
                    MAX_SERVER_LINKS,
                ),
                ServerLinkMessage::OverrideResource(_) | ServerLinkMessage::ResetResource => false,
            },
            ApolloAnyMessage::TotemCounter(message) => match message {
                TotemCounterMessage::Counter(counter) => {
                    let Some(key) = uuid_key(counter.player_uuid) else {
                        return false;
                    };
                    insert_capped(
                        &mut self.totem_counters,
                        key,
                        counter.pops,
                        MAX_TOTEM_COUNTERS,
                    )
                }
                TotemCounterMessage::Override(override_message) => {
                    let mut changed = clear_map(&mut self.totem_counters);
                    for counter in override_message
                        .totem_counters
                        .iter()
                        .take(MAX_TOTEM_COUNTERS)
                    {
                        let Some(key) = uuid_key(counter.player_uuid) else {
                            continue;
                        };
                        changed |= self
                            .totem_counters
                            .insert(key, counter.pops)
                            .is_none();
                    }
                    changed
                }
                TotemCounterMessage::Reset(reset) => {
                    let mut changed = false;
                    for uuid in &reset.player_uuids {
                        if let Some(key) = uuid_key(Some(*uuid)) {
                            changed |= self.totem_counters.remove(&key).is_some();
                        }
                    }
                    changed
                }
                TotemCounterMessage::ResetAll => clear_map(&mut self.totem_counters),
            },
            ApolloAnyMessage::NickHider(message) => match message {
                NickHiderMessage::Override(override_message) => {
                    if self.nick_hider.as_ref() == Some(override_message) {
                        false
                    } else {
                        self.nick_hider = Some(override_message.clone());
                        true
                    }
                }
                NickHiderMessage::Reset => self.nick_hider.take().is_some(),
            },
            ApolloAnyMessage::RichPresence(message) => match message {
                RichPresenceMessage::Override(override_message) => {
                    if self.rich_presence.as_ref() == Some(override_message) {
                        false
                    } else {
                        self.rich_presence = Some(override_message.clone());
                        true
                    }
                }
                RichPresenceMessage::Reset => self.rich_presence.take().is_some(),
            },
            ApolloAnyMessage::PlayerWorld(world) => {
                if self.player_world.as_ref() == Some(world) {
                    false
                } else {
                    self.player_world = Some(world.clone());
                    true
                }
            }
            ApolloAnyMessage::ModSetting(message) => match message {
                ModSettingMessage::InstalledModsResponse(response) => {
                    let capped: Vec<ModGroup> = response
                        .mod_groups
                        .iter()
                        .take(MAX_MOD_GROUPS)
                        .cloned()
                        .collect();
                    if self.installed_mods == capped {
                        false
                    } else {
                        self.installed_mods = capped;
                        true
                    }
                }
                ModSettingMessage::ModStatusResponse(response) => {
                    let mut changed = false;
                    for option in response.mod_options.iter() {
                        changed |= insert_capped(
                            &mut self.mod_options,
                            option.key.clone(),
                            option.clone(),
                            MAX_MOD_OPTIONS,
                        );
                    }
                    changed
                }
                ModSettingMessage::ModOptionStatus(option) => insert_capped(
                    &mut self.mod_options,
                    option.key.clone(),
                    option.clone(),
                    MAX_MOD_OPTIONS,
                ),
                _ => false,
            },
            ApolloAnyMessage::Transfer(message) => replace_option(&mut self.transfer, message.clone()),
            ApolloAnyMessage::Cosmetic(message) => replace_option(&mut self.cosmetic, message.clone()),
            ApolloAnyMessage::Evnt(message) => replace_option(&mut self.evnt, message.clone()),
            // Waypoints are tracked by `ApolloWaypoints`; handshake/request-only families are
            // retained in `last_events`.
            _ => false,
        };
        let noted = self.note_event(message);
        changed || noted
    }

    /// Keep a bounded one-line summary per module family plus the raw latest message per type.
    fn note_event(&mut self, message: &ApolloAnyMessage) -> bool {
        if message.is_unsupported() {
            return false;
        }
        let type_name = message.type_name();
        let family = module_family(type_name);
        let summary = bounded_summary(&message.summary());
        let mut changed = false;
        if self.last_events.get(family) != Some(&summary) {
            insert_capped(
                &mut self.last_events,
                family.to_string(),
                summary,
                MAX_LAST_EVENTS,
            );
            changed = true;
        }
        if self.recent.get(type_name) != Some(message) {
            insert_capped(
                &mut self.recent,
                type_name.to_string(),
                message.clone(),
                MAX_RECENT_MESSAGES,
            );
            changed = true;
        }
        changed
    }

    fn apply_chat(&mut self, message: &ChatMessage) -> bool {
        match message {
            ChatMessage::DisplayLive(display) => insert_capped(
                &mut self.live_chat,
                display.message_id.to_string(),
                display.clone(),
                MAX_LIVE_CHAT,
            ),
            ChatMessage::RemoveLive(remove) => self
                .live_chat
                .remove(&remove.message_id.to_string())
                .is_some(),
            ChatMessage::Button(button) => {
                let Some(id) = button.button.as_ref().map(|b| b.id.clone()) else {
                    return false;
                };
                insert_capped(&mut self.chat_buttons, id, button.clone(), MAX_CHAT_BUTTONS)
            }
            ChatMessage::DisplayButtons(display) => {
                let mut changed = clear_map(&mut self.chat_buttons);
                for button in display.chat_buttons.iter().take(MAX_CHAT_BUTTONS) {
                    let Some(id) = button.button.as_ref().map(|b| b.id.clone()) else {
                        continue;
                    };
                    changed |= self.chat_buttons.insert(id, button.clone()).is_none();
                }
                changed
            }
            ChatMessage::RemoveButton(remove) => {
                self.chat_buttons.remove(&remove.id).is_some()
            }
            ChatMessage::ResetButtons => clear_map(&mut self.chat_buttons),
            ChatMessage::UpdateButton(update) => {
                let Some(button) = self.chat_buttons.get_mut(&update.id) else {
                    return false;
                };
                let Some(next) = update.update.as_ref() else {
                    return false;
                };
                let mut replacement = button.clone();
                if let Some(content) = &next.content {
                    if let Some(inner) = replacement.button.as_mut() {
                        inner.content = Some(content.clone());
                    }
                }
                if let Some(tooltip) = &next.tooltip {
                    if let Some(inner) = replacement.button.as_mut() {
                        inner.tooltip = Some(tooltip.clone());
                    }
                }
                if replacement == *button {
                    false
                } else {
                    *button = replacement;
                    true
                }
            }
            ChatMessage::Tab(tab) => {
                insert_capped(&mut self.chat_tabs, tab.id.clone(), tab.clone(), MAX_CHAT_TABS)
            }
            ChatMessage::UpdateTab(update) => {
                let Some(tab) = self.chat_tabs.get_mut(&update.id) else {
                    return false;
                };
                let Some(next) = update.update.as_ref() else {
                    return false;
                };
                let mut replacement = tab.clone();
                if let Some(content) = &next.content {
                    replacement.display_name = Some(content.clone());
                }
                if let Some(tooltip) = &next.tooltip {
                    replacement.tooltip = Some(tooltip.clone());
                }
                if replacement == *tab {
                    false
                } else {
                    *tab = replacement;
                    true
                }
            }
            ChatMessage::DisplayTabs(display) => {
                let mut changed = clear_map(&mut self.chat_tabs);
                for tab in display.chat_tabs.iter().take(MAX_CHAT_TABS) {
                    changed |= self.chat_tabs.insert(tab.id.clone(), tab.clone()).is_none();
                }
                changed
            }
            ChatMessage::RemoveTab(remove) => self.chat_tabs.remove(&remove.id).is_some(),
            ChatMessage::ResetTabs => clear_map(&mut self.chat_tabs),
            ChatMessage::Popup(popup) => insert_capped(
                &mut self.chat_popups,
                popup.id.clone(),
                popup.clone(),
                MAX_CHAT_POPUPS,
            ),
            ChatMessage::DisplayPopup(display) => {
                let Some(popup) = &display.chat_popup else {
                    return false;
                };
                insert_capped(
                    &mut self.chat_popups,
                    popup.id.clone(),
                    popup.clone(),
                    MAX_CHAT_POPUPS,
                )
            }
            ChatMessage::RemovePopup(remove) => self.chat_popups.remove(&remove.id).is_some(),
            ChatMessage::ResetPopups => clear_map(&mut self.chat_popups),
            ChatMessage::PopupOption(_) | ChatMessage::PopupResponse(_) => false,
        }
    }

    /// True when any typed module state is retained (last-event summaries excluded).
    fn has_state(&self) -> bool {
        !self.beams.is_empty()
            || !self.borders.is_empty()
            || !self.cooldowns.is_empty()
            || !self.notifications.is_empty()
            || !self.titles.is_empty()
            || !self.team_members.is_empty()
            || !self.staff_mods.is_empty()
            || !self.configurable.is_empty()
            || !self.holograms.is_empty()
            || !self.markers.is_empty()
            || !self.nametags.is_empty()
            || !self.glow.is_empty()
            || !self.limb_masks.is_empty()
            || !self.rainbow_sheep.is_empty()
            || !self.flipped_entities.is_empty()
            || !self.colored_fire.is_empty()
            || !self.height_limits.is_empty()
            || !self.tnt_countdowns.is_empty()
            || self.vignette.is_some()
            || !self.ping_types.is_empty()
            || !self.player_pings.is_empty()
            || !self.stopwatches.is_empty()
            || !self.timers.is_empty()
            || !self.running_stopwatches.is_empty()
            || !self.running_timers.is_empty()
            || !self.buttons.is_empty()
            || self.button_update.is_some()
            || !self.chat_buttons.is_empty()
            || !self.chat_tabs.is_empty()
            || !self.chat_popups.is_empty()
            || !self.live_chat.is_empty()
            || !self.inventory_buttons.is_empty()
            || !self.server_links.is_empty()
            || !self.totem_counters.is_empty()
            || self.nick_hider.is_some()
            || self.rich_presence.is_some()
            || self.player_world.is_some()
            || !self.installed_mods.is_empty()
            || !self.mod_options.is_empty()
            || self.transfer.is_some()
            || self.cosmetic.is_some()
            || self.evnt.is_some()
    }

    /// Drop expired cooldowns, notifications, titles, markers and pings.
    fn prune(&mut self, now_ms: u64) -> bool {
        let before = self.cooldowns.len()
            + self.notifications.len()
            + self.titles.len()
            + self.markers.len()
            + self.player_pings.len();
        self.cooldowns.retain(|entry| !entry.expired(now_ms));
        self.notifications.retain(|entry| !entry.expired(now_ms));
        self.titles.retain(|_, entry| !entry.expired(now_ms));
        self.markers.retain(|entry| !entry.expired(now_ms));
        self.player_pings.retain(|entry| !entry.expired(now_ms));
        before
            != self.cooldowns.len()
                + self.notifications.len()
                + self.titles.len()
                + self.markers.len()
                + self.player_pings.len()
    }

    /// Re-apply the caps to a state restored from a snapshot.
    fn enforce_caps(&mut self) {
        self.beams.truncate(MAX_BEAMS);
        self.borders.truncate(MAX_BORDERS);
        self.cooldowns.truncate(MAX_COOLDOWNS);
        while self.notifications.len() > MAX_NOTIFICATIONS {
            self.notifications.pop_front();
        }
        self.titles.retain(|kind, _| {
            kind.parse::<i32>()
                .map(|kind| (0..=2).contains(&kind))
                .unwrap_or(false)
        });
        while self.titles.len() > MAX_TITLE_TYPES {
            if let Some(key) = self.titles.keys().next().cloned() {
                self.titles.remove(&key);
            }
        }
        self.team_members.truncate(MAX_TEAM_MEMBERS);
        while self.staff_mods.len() > MAX_STAFF_MODS {
            if let Some(first) = self.staff_mods.iter().next().copied() {
                self.staff_mods.remove(&first);
            }
        }
        while self.configurable.len() > MAX_CONFIGURABLE {
            if let Some(first) = self.configurable.keys().next().cloned() {
                self.configurable.remove(&first);
            }
        }
        self.holograms.truncate(MAX_HOLOGRAMS);
        self.markers.truncate(MAX_MARKERS);
        self.player_pings.truncate(MAX_PLAYER_PINGS);
        cap_map(&mut self.nametags, MAX_NAMETAGS);
        cap_map(&mut self.glow, MAX_GLOW);
        cap_map(&mut self.limb_masks, MAX_LIMB);
        cap_set(&mut self.rainbow_sheep, MAX_ENTITY_OVERRIDES);
        cap_set(&mut self.flipped_entities, MAX_ENTITY_OVERRIDES);
        cap_map(&mut self.colored_fire, MAX_COLORED_FIRE);
        cap_map(&mut self.height_limits, MAX_HEIGHT_LIMITS);
        cap_map(&mut self.tnt_countdowns, MAX_TNT);
        cap_map(&mut self.ping_types, MAX_PING_TYPES);
        cap_map(&mut self.stopwatches, MAX_STOPWATCHES);
        cap_map(&mut self.timers, MAX_TIMERS);
        cap_set(&mut self.running_stopwatches, MAX_STOPWATCHES);
        cap_set(&mut self.running_timers, MAX_TIMERS);
        cap_map(&mut self.buttons, MAX_BUTTONS);
        cap_map(&mut self.chat_buttons, MAX_CHAT_BUTTONS);
        cap_map(&mut self.chat_tabs, MAX_CHAT_TABS);
        cap_map(&mut self.chat_popups, MAX_CHAT_POPUPS);
        cap_map(&mut self.live_chat, MAX_LIVE_CHAT);
        cap_map(&mut self.inventory_buttons, MAX_INVENTORY_BUTTONS);
        cap_map(&mut self.server_links, MAX_SERVER_LINKS);
        cap_map(&mut self.totem_counters, MAX_TOTEM_COUNTERS);
        self.installed_mods.truncate(MAX_MOD_GROUPS);
        cap_map(&mut self.mod_options, MAX_MOD_OPTIONS);
        cap_map(&mut self.last_events, MAX_LAST_EVENTS);
        cap_map(&mut self.recent, MAX_RECENT_MESSAGES);
    }
}

/// One cooldown ready for `OjbsHelper.setCooldown(String, long, int)`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct CooldownPush {
    pub name: String,
    pub end_ms: u64,
    pub color: i32,
}

/// One notification ready for `OjbsHelper.setNotification(String, String, long)`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct NotificationPush {
    pub title: String,
    pub description: String,
    pub end_ms: u64,
}

/// Active title ready for `OjbsHelper.setTitle(String, long, float)`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct TitlePush {
    pub text: String,
    pub end_ms: u64,
    pub scale: f32,
}

/// Active height limit ready for `OjbsWorld.setHeightLimit(int, String)`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct HeightLimitPush {
    pub limit: i32,
    pub display_name: String,
}

/// Vignette ready for `OjbsWorld.setVignette(float, int)`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct VignettePush {
    pub opacity: f32,
    pub color: i32,
}

/// The bounded, helper-ready view of the Apollo module state.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ApolloRenderPush {
    pub team_members: Vec<String>,
    pub cooldowns: Vec<CooldownPush>,
    pub notifications: Vec<NotificationPush>,
    pub title: Option<TitlePush>,
    pub holograms: Vec<String>,
    pub markers: Vec<String>,
    pub nametags: Vec<String>,
    pub glow: Vec<String>,
    pub limb: Vec<String>,
    pub entity_overrides: Vec<String>,
    pub height_limit: Option<HeightLimitPush>,
    pub tnt: Vec<String>,
    pub vignette: Option<VignettePush>,
}

impl ApolloModules {
    /// Build the helper-ready view without touching JNI.
    fn render_push(&self, world: &str) -> ApolloRenderPush {
        let mut push = ApolloRenderPush::default();

        for member in &self.team_members {
            let name = if !member.adventure_json_player_name.is_empty() {
                adventure_text(&member.adventure_json_player_name)
            } else if let Some(display) = &member.player_display_name {
                display.content.clone()
            } else {
                member
                    .player_uuid
                    .map(|uuid| format!("{:032x}", uuid.to_u128()))
                    .unwrap_or_default()
            };
            let name = sanitize_field(&name, 64);
            if !name.is_empty() && push.team_members.len() < MAX_TEAM_MEMBERS {
                push.team_members.push(name);
            }
        }

        for entry in &self.cooldowns {
            push.cooldowns.push(CooldownPush {
                name: sanitize_field(&entry.value.name, 64),
                end_ms: entry.expires_at_ms.unwrap_or(0),
                color: entry
                    .value
                    .style
                    .as_ref()
                    .and_then(|style| style.text_color)
                    .map_or(0xFFFF_FFFFu32, |color| color) as i32,
            });
        }

        for entry in &self.notifications {
            push.notifications.push(NotificationPush {
                title: notification_text(&entry.value.title, &entry.value.title_adventure_json_lines),
                description: notification_text(
                    &entry.value.description,
                    &entry.value.description_adventure_json_lines,
                ),
                end_ms: entry.expires_at_ms.unwrap_or(0),
            });
        }

        push.title = self.active_title();

        for hologram in &self.holograms {
            let Some(location) = &hologram.location else {
                continue;
            };
            let mut lines: Vec<String> = hologram
                .lines
                .iter()
                .map(|line| sanitize_field(&line.content, 256))
                .filter(|line| !line.is_empty())
                .collect();
            if lines.is_empty() {
                lines = hologram
                    .adventure_json_lines
                    .iter()
                    .map(|line| sanitize_field(&adventure_text(line), 256))
                    .filter(|line| !line.is_empty())
                    .collect();
            }
            if lines.is_empty() {
                continue;
            }
            let flags = (hologram.show_through_walls as i32)
                | ((hologram.show_background as i32) << 1)
                | ((hologram.show_shadow as i32) << 2);
            push.holograms.push(format!(
                "{}|{}|{}|{}|{}\n{}",
                sanitize_field(&hologram.id, 64),
                coordinate(location.x),
                coordinate(location.y),
                coordinate(location.z),
                flags,
                lines.join("\n")
            ));
        }

        for entry in &self.markers {
            if let Some(line) = marker_entry(&entry.value) {
                push.markers.push(line);
            }
        }

        for override_message in self.nametags.values() {
            let Some(uuid) = override_message.player_uuid else {
                continue;
            };
            let mut lines: Vec<String> = override_message
                .lines
                .iter()
                .map(|line| sanitize_field(&line.content, 256))
                .filter(|line| !line.is_empty())
                .collect();
            if lines.is_empty() {
                lines = override_message
                    .adventure_json_lines
                    .iter()
                    .map(|line| sanitize_field(&adventure_text(line), 256))
                    .filter(|line| !line.is_empty())
                    .collect();
            }
            push.nametags.push(format!(
                "{}|{}\n{}",
                format!("{:032x}", uuid.to_u128()),
                override_message.visibility_override,
                lines.join("\n")
            ));
        }

        for (uuid, color) in &self.glow {
            push.glow.push(format!("{uuid}|{color}"));
        }
        for (uuid, mask) in &self.limb_masks {
            push.limb.push(format!("{uuid}|{mask}"));
        }
        for (uuid, color) in &self.colored_fire {
            if push.entity_overrides.len() < MAX_ENTITY_OVERRIDES {
                push.entity_overrides.push(format!("fire|{uuid}|{color}"));
            }
        }
        for uuid in &self.rainbow_sheep {
            if push.entity_overrides.len() < MAX_ENTITY_OVERRIDES {
                push.entity_overrides.push(format!("sheep|{uuid}|"));
            }
        }
        for uuid in &self.flipped_entities {
            if push.entity_overrides.len() < MAX_ENTITY_OVERRIDES {
                push.entity_overrides.push(format!("flip|{uuid}|"));
            }
        }

        if let Some(height) = self.active_height_limit(world) {
            push.height_limit = Some(HeightLimitPush {
                limit: height.limit,
                display_name: sanitize_field(
                    &adventure_text(&height.display_name_adventure_json_lines),
                    64,
                ),
            });
        }

        for (entity, ticks) in &self.tnt_countdowns {
            push.tnt.push(format!("{entity}|{ticks}"));
        }

        if let Some(vignette) = &self.vignette {
            if vignette.opacity > 0.0 {
                push.vignette = Some(VignettePush {
                    opacity: vignette.opacity.clamp(0.0, 1.0),
                    color: 0xFFFF_FFFFu32 as i32,
                });
            }
        }

        push
    }

    fn active_title(&self) -> Option<TitlePush> {
        let entry = [1, 2, 0].iter().find_map(|kind| {
            self.titles.get(&kind.to_string()).filter(|entry| {
                !entry.value.adventure_json_message.is_empty() || entry.value.message.is_some()
            })
        })?;
        let text = if !entry.value.adventure_json_message.is_empty() {
            adventure_text(&entry.value.adventure_json_message)
        } else {
            entry
                .value
                .message
                .as_ref()
                .map(|message| message.content.clone())
                .unwrap_or_default()
        };
        Some(TitlePush {
            text: sanitize_field(&text, 256),
            end_ms: entry.expires_at_ms.unwrap_or(0),
            scale: if entry.value.scale > 0.0 {
                entry.value.scale
            } else {
                1.0
            },
        })
    }

    fn active_height_limit(&self, world: &str) -> Option<&OverrideHeightLimit> {
        if let Some(height) = self.height_limits.get(world) {
            return Some(height);
        }
        if let Some(height) = self.height_limits.get("") {
            return Some(height);
        }
        if world.is_empty() {
            return self.height_limits.values().next();
        }
        None
    }
}

/// Thread-safe wrapper around [`ApolloModuleState`]'s capped module state.
#[derive(Debug, Default)]
pub struct ApolloModuleState {
    modules: Mutex<ApolloModules>,
}

impl ApolloModuleState {
    pub fn new() -> Self {
        Self::default()
    }

    fn lock(&self) -> MutexGuard<'_, ApolloModules> {
        // No panic can happen while the lock is held, so poison is not expected; recover rather
        // than permanently disabling Apollo state after an unrelated panic.
        self.modules
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Apply one decoded message using the current wall clock.
    pub fn apply(&self, message: &ApolloAnyMessage) -> bool {
        self.apply_at(message, apollo::now_ms())
    }

    /// Apply one decoded message with an explicit clock (deterministic tests).
    pub fn apply_at(&self, message: &ApolloAnyMessage, now_ms: u64) -> bool {
        self.lock().apply(message, now_ms)
    }

    /// Drop expired entries; returns `true` when anything was removed.
    pub fn prune(&self, now_ms: u64) -> bool {
        self.lock().prune(now_ms)
    }

    /// Clone the state (after pruning at the current clock) for the JSON snapshot writer.
    pub fn snapshot(&self) -> ApolloModuleSnapshot {
        self.snapshot_at(apollo::now_ms())
    }

    /// Snapshot with an explicit clock.
    pub fn snapshot_at(&self, now_ms: u64) -> ApolloModuleSnapshot {
        let mut modules = self.lock();
        modules.prune(now_ms);
        let mut snapshot = ApolloModuleSnapshot {
            updated_ms: now_ms,
            modules: modules.clone(),
        };
        // Raw messages are runtime-only; the JSON contract is the typed state + summaries.
        snapshot.modules.recent.clear();
        snapshot
    }

    /// Replace the state with a loaded snapshot, re-applying every cap.
    pub fn restore(&self, snapshot: &ApolloModuleSnapshot) {
        let mut modules = self.lock();
        *modules = snapshot.modules.clone();
        modules.recent.clear();
        modules.enforce_caps();
    }

    /// One lock, one coherent copy of the render-facing state.
    pub fn render_push(&self) -> ApolloRenderPush {
        self.render_push_for_world("")
    }

    /// Render-facing state for the given world (height limits are per world).
    pub fn render_push_for_world(&self, world: &str) -> ApolloRenderPush {
        self.lock().render_push(world)
    }

    pub fn beams(&self) -> Vec<DisplayBeaconBeam> {
        self.lock().beams.clone()
    }

    pub fn borders(&self) -> Vec<DisplayBorder> {
        self.lock().borders.clone()
    }

    pub fn cooldowns(&self) -> Vec<TimedEntry<DisplayCooldown>> {
        self.lock().cooldowns.clone()
    }

    pub fn notifications(&self) -> VecDeque<TimedEntry<DisplayNotification>> {
        self.lock().notifications.clone()
    }

    pub fn titles(&self) -> BTreeMap<i32, TimedEntry<DisplayTitle>> {
        self.lock()
            .titles
            .iter()
            .filter_map(|(kind, entry)| kind.parse().ok().map(|kind| (kind, entry.clone())))
            .collect()
    }

    pub fn team_members(&self) -> Vec<TeamMember> {
        self.lock().team_members.clone()
    }

    pub fn staff_mods(&self) -> BTreeSet<i32> {
        self.lock().staff_mods.clone()
    }

    pub fn configurable(&self) -> BTreeMap<String, ConfigurableSettings> {
        self.lock().configurable.clone()
    }

    pub fn holograms(&self) -> Vec<DisplayHologram> {
        self.lock().holograms.clone()
    }

    pub fn markers(&self) -> Vec<TimedEntry<DisplayMarker>> {
        self.lock().markers.clone()
    }

    pub fn nametags(&self) -> BTreeMap<String, OverrideNametag> {
        self.lock().nametags.clone()
    }

    pub fn glow(&self) -> BTreeMap<String, i32> {
        self.lock().glow.clone()
    }

    pub fn limb_masks(&self) -> BTreeMap<String, i32> {
        self.lock().limb_masks.clone()
    }

    pub fn rainbow_sheep(&self) -> BTreeSet<String> {
        self.lock().rainbow_sheep.clone()
    }

    pub fn flipped_entities(&self) -> BTreeSet<String> {
        self.lock().flipped_entities.clone()
    }

    pub fn colored_fire(&self) -> BTreeMap<String, u32> {
        self.lock().colored_fire.clone()
    }

    pub fn height_limits(&self) -> BTreeMap<String, OverrideHeightLimit> {
        self.lock().height_limits.clone()
    }

    pub fn tnt_countdowns(&self) -> BTreeMap<String, i32> {
        self.lock().tnt_countdowns.clone()
    }

    pub fn vignette(&self) -> Option<DisplayVignette> {
        self.lock().vignette.clone()
    }

    pub fn ping_types(&self) -> BTreeMap<String, SetPingMarkerType> {
        self.lock().ping_types.clone()
    }

    pub fn player_pings(&self) -> Vec<TimedEntry<DisplayPlayerPing>> {
        self.lock().player_pings.clone()
    }

    pub fn stopwatches(&self) -> BTreeMap<String, AddStopwatch> {
        self.lock().stopwatches.clone()
    }

    pub fn timers(&self) -> BTreeMap<String, AddTimer> {
        self.lock().timers.clone()
    }

    pub fn running_stopwatches(&self) -> BTreeSet<String> {
        self.lock().running_stopwatches.clone()
    }

    pub fn running_timers(&self) -> BTreeSet<String> {
        self.lock().running_timers.clone()
    }

    pub fn buttons(&self) -> BTreeMap<String, Button> {
        self.lock().buttons.clone()
    }

    pub fn button_update(&self) -> Option<ButtonUpdate> {
        self.lock().button_update.clone()
    }

    pub fn chat_buttons(&self) -> BTreeMap<String, ChatButton> {
        self.lock().chat_buttons.clone()
    }

    pub fn chat_tabs(&self) -> BTreeMap<String, ChatTab> {
        self.lock().chat_tabs.clone()
    }

    pub fn chat_popups(&self) -> BTreeMap<String, ChatPopup> {
        self.lock().chat_popups.clone()
    }

    pub fn live_chat(&self) -> BTreeMap<i32, DisplayLiveChatMessage> {
        self.lock()
            .live_chat
            .iter()
            .filter_map(|(id, message)| id.parse().ok().map(|id| (id, message.clone())))
            .collect()
    }

    pub fn inventory_buttons(&self) -> BTreeMap<String, InventoryButton> {
        self.lock().inventory_buttons.clone()
    }

    pub fn server_links(&self) -> BTreeMap<String, ServerLink> {
        self.lock().server_links.clone()
    }

    pub fn totem_counters(&self) -> BTreeMap<String, i32> {
        self.lock().totem_counters.clone()
    }

    pub fn nick_hider(&self) -> Option<OverrideNickHider> {
        self.lock().nick_hider.clone()
    }

    pub fn rich_presence(&self) -> Option<OverrideServerRichPresence> {
        self.lock().rich_presence.clone()
    }

    pub fn player_world(&self) -> Option<UpdatePlayerWorld> {
        self.lock().player_world.clone()
    }

    pub fn installed_mods(&self) -> Vec<ModGroup> {
        self.lock().installed_mods.clone()
    }

    pub fn mod_options(&self) -> BTreeMap<String, ModOptionStatus> {
        self.lock().mod_options.clone()
    }

    pub fn transfer(&self) -> Option<TransferMessage> {
        self.lock().transfer.clone()
    }

    pub fn cosmetic(&self) -> Option<CosmeticMessage> {
        self.lock().cosmetic.clone()
    }

    pub fn evnt(&self) -> Option<EvntMessage> {
        self.lock().evnt.clone()
    }

    /// Latest one-line summary for a module family (`beam`, `marker`, ...).
    pub fn last_event(&self, family: &str) -> Option<String> {
        self.lock().last_events.get(family).cloned()
    }

    /// Full most recent message for an exact protobuf type, when it is still in memory.
    pub fn recent(&self, type_name: &str) -> Option<ApolloAnyMessage> {
        self.lock().recent.get(type_name).cloned()
    }

    pub fn is_empty(&self) -> bool {
        !self.lock().has_state()
    }
}

/// JSON snapshot of [`ApolloModuleState`], written for the HUD / overlays / debugging.
///
/// The module fields are flattened into the top level of the JSON object, so the on-disk shape
/// stays the same as the earlier snapshot plus the newly tracked families. `Deref` keeps the
/// existing `snapshot.beams` field-style reads working.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ApolloModuleSnapshot {
    pub updated_ms: u64,
    #[serde(flatten)]
    pub modules: ApolloModules,
}

impl Deref for ApolloModuleSnapshot {
    type Target = ApolloModules;

    fn deref(&self) -> &Self::Target {
        &self.modules
    }
}

impl DerefMut for ApolloModuleSnapshot {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.modules
    }
}

impl ApolloModuleSnapshot {
    /// Serialize and replace `path` atomically (temp sibling + rename).
    pub fn save(&self, path: &Path) -> io::Result<()> {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent)?;
            }
        }
        let bytes = serde_json::to_vec_pretty(self).map_err(io::Error::other)?;
        let tmp = temp_sibling(path);
        fs::write(&tmp, &bytes)?;
        if let Err(first) = fs::rename(&tmp, path) {
            // Another process may hold the destination open on Windows.
            let removed = path.exists() && fs::remove_file(path).is_ok();
            if !removed || fs::rename(&tmp, path).is_err() {
                let _ = fs::remove_file(&tmp);
                return Err(first);
            }
        }
        Ok(())
    }

    /// Load a snapshot; `None` when the file is missing or unreadable/unparseable.
    pub fn load(path: &Path) -> Option<Self> {
        let bytes = fs::read(path).ok()?;
        serde_json::from_slice(&bytes).ok()
    }
}

fn temp_sibling(path: &Path) -> PathBuf {
    let mut name = path
        .file_name()
        .map(|s| s.to_os_string())
        .unwrap_or_default();
    name.push(".ojbs-tmp");
    path.with_file_name(name)
}

/// Unix-millisecond deadline for a protobuf `Duration`, `None` when absent.
fn deadline_ms(now_ms: u64, duration: Option<Duration>) -> Option<u64> {
    let duration = duration?;
    let millis = duration.as_millis().max(0) as u64;
    Some(now_ms.saturating_add(millis))
}

/// Title deadline: `display_time + fade_out_time` (the moment the title is fully gone).
fn title_deadline_ms(now_ms: u64, title: &DisplayTitle) -> Option<u64> {
    let display = title.display_time?;
    let fade_out = title.fade_out_time.unwrap_or_default();
    let millis = display.as_millis().max(0) as u64 + fade_out.as_millis().max(0) as u64;
    Some(now_ms.saturating_add(millis))
}

fn clear_vec<T>(list: &mut Vec<T>) -> bool {
    let changed = !list.is_empty();
    list.clear();
    changed
}

fn remove_keyed<T>(list: &mut Vec<T>, key: &str, key_of: impl Fn(&T) -> String) -> bool {
    let before = list.len();
    list.retain(|entry| key_of(entry) != key);
    list.len() != before
}

fn upsert<T: Clone + PartialEq>(
    list: &mut Vec<T>,
    value: T,
    cap: usize,
    key_of: impl Fn(&T) -> String,
) -> bool {
    let key = key_of(&value);
    if let Some(existing) = list.iter_mut().find(|entry| key_of(entry) == key) {
        if *existing == value {
            return false;
        }
        *existing = value;
        return true;
    }
    if cap == 0 {
        return false;
    }
    if list.len() >= cap {
        list.remove(0);
    }
    list.push(value);
    true
}

fn insert_configurable(
    map: &mut BTreeMap<String, ConfigurableSettings>,
    settings: &ConfigurableSettings,
) -> bool {
    let Some(name) = settings.target_name().map(str::to_string) else {
        return false;
    };
    if map.get(&name) == Some(settings) {
        return false;
    }
    if !map.contains_key(&name) && map.len() >= MAX_CONFIGURABLE {
        if let Some(first) = map.keys().next().cloned() {
            map.remove(&first);
        }
    }
    map.insert(name, settings.clone());
    true
}

fn uuid_key(uuid: Option<Uuid>) -> Option<String> {
    uuid.map(|uuid| format!("{:032x}", uuid.to_u128()))
}

fn entity_key(entity: Option<&EntityId>) -> Option<String> {
    let entity = entity?;
    if let Some(uuid) = entity.entity_uuid {
        return Some(format!("{:032x}", uuid.to_u128()));
    }
    Some(format!("entity:{}", entity.entity_id))
}

fn insert_capped<K: Ord + Clone, V: PartialEq>(
    map: &mut BTreeMap<K, V>,
    key: K,
    value: V,
    cap: usize,
) -> bool {
    if cap == 0 {
        return false;
    }
    if map.get(&key) == Some(&value) {
        return false;
    }
    if !map.contains_key(&key) && map.len() >= cap {
        if let Some(first) = map.keys().next().cloned() {
            map.remove(&first);
        }
    }
    map.insert(key, value);
    true
}

fn cap_map<K: Ord + Clone, V>(map: &mut BTreeMap<K, V>, cap: usize) {
    while map.len() > cap {
        if let Some(first) = map.keys().next().cloned() {
            map.remove(&first);
        } else {
            break;
        }
    }
}

fn cap_set<T: Ord + Clone>(set: &mut BTreeSet<T>, cap: usize) {
    while set.len() > cap {
        if let Some(first) = set.iter().next().cloned() {
            set.remove(&first);
        } else {
            break;
        }
    }
}

fn insert_set_capped<T: Ord + Clone>(set: &mut BTreeSet<T>, value: T, cap: usize) -> bool {
    if set.contains(&value) {
        return false;
    }
    if cap == 0 {
        return false;
    }
    if set.len() >= cap {
        if let Some(first) = set.iter().next().cloned() {
            set.remove(&first);
        }
    }
    set.insert(value)
}

fn clear_map<K: Ord, V>(map: &mut BTreeMap<K, V>) -> bool {
    let changed = !map.is_empty();
    map.clear();
    changed
}

fn replace_option<T: Clone + PartialEq>(slot: &mut Option<T>, value: T) -> bool {
    if slot.as_ref() == Some(&value) {
        return false;
    }
    *slot = Some(value);
    true
}

fn update_limb_mask(
    masks: &mut BTreeMap<String, i32>,
    player: Option<Uuid>,
    add: i32,
    remove: i32,
) -> bool {
    let Some(key) = uuid_key(player) else {
        return false;
    };
    let before = masks.get(&key).copied().unwrap_or(0);
    let after = (before | add) & !remove;
    if after == before {
        return false;
    }
    if after == 0 {
        masks.remove(&key);
    } else {
        insert_capped(masks, key, after, MAX_LIMB);
    }
    true
}

fn insert_entities(set: &mut BTreeSet<String>, entities: &[EntityId], add: bool) -> bool {
    let mut changed = false;
    for entity in entities {
        let Some(key) = entity_key(Some(entity)) else {
            continue;
        };
        if add {
            changed |= insert_set_capped(set, key, MAX_ENTITY_OVERRIDES);
        } else {
            changed |= set.remove(&key);
        }
    }
    changed
}

fn module_family(type_name: &str) -> &str {
    let after = type_name.split("apollo.").nth(1).unwrap_or(type_name);
    after.split('.').next().unwrap_or(after)
}

fn bounded_summary(summary: &str) -> String {
    let mut out = String::new();
    for ch in summary.chars().take(MAX_EVENT_SUMMARY_CHARS) {
        out.push(ch);
    }
    out
}

fn sanitize_field(value: &str, max_chars: usize) -> String {
    let mut out = String::new();
    for ch in value
        .replace(['\r', '\n', '|'], " ")
        .trim()
        .chars()
        .take(max_chars)
    {
        out.push(ch);
    }
    out
}

fn coordinate(value: f64) -> String {
    if value.is_finite() {
        format!("{value}")
    } else {
        "0".to_string()
    }
}

fn notification_text(plain: &str, adventure: &str) -> String {
    if !plain.is_empty() {
        sanitize_field(plain, 256)
    } else {
        sanitize_field(&adventure_text(adventure), 256)
    }
}

fn marker_entry(marker: &DisplayMarker) -> Option<String> {
    let location = marker.location.as_ref()?;
    let (flag_style, flag_color) = match marker.flag.as_ref().and_then(|flag| flag.flag.as_ref()) {
        Some(MarkerFlagKind::Normal(color)) => (0, color.color),
        Some(MarkerFlagKind::Danger(color)) => (1, color.color),
        Some(MarkerFlagKind::Info(color)) => (2, color.color),
        Some(MarkerFlagKind::Interest(color)) => (3, color.color),
        None => (0, None),
    };
    let style = marker.style.as_ref();
    let scale = style.map(|style| style.scale).unwrap_or(1.0);
    let show_distance = style
        .map(|style| {
            style.show_distance != MarkerDisplayCondition::Never as i32
                && style.show_distance != 0
        })
        .unwrap_or(false);
    Some(format!(
        "{}|{}|{}|{}|{}|{}|{}|{}|{}|{}",
        sanitize_field(&marker.id, 64),
        coordinate(location.x),
        coordinate(location.y),
        coordinate(location.z),
        flag_style,
        flag_color.unwrap_or(0) as i32,
        if scale > 0.0 { scale } else { 1.0 },
        if show_distance { 1 } else { 0 },
        sanitize_field(&marker.owner_name, 64),
        marker_target_text(marker.target.as_ref())
    ))
}

fn marker_target_text(target: Option<&MarkerTarget>) -> String {
    let Some(target) = target.and_then(|target| target.target.as_ref()) else {
        return String::new();
    };
    match target {
        MarkerTargetKind::Item(_) => "item".to_string(),
        MarkerTargetKind::Block(_) => "block".to_string(),
        MarkerTargetKind::Entity(entity) => {
            sanitize_field(&format!("entity:{}", entity.entity_type), 64)
        }
        MarkerTargetKind::Player(player) => sanitize_field(&format!("player:{}", player.name), 64),
    }
}

fn adventure_text(raw: &str) -> String {
    let trimmed = raw.trim();
    if !(trimmed.starts_with('{') || trimmed.starts_with('[')) {
        return raw.to_string();
    }
    let Ok(value) = serde_json::from_str::<serde_json::Value>(trimmed) else {
        return raw.to_string();
    };
    let mut out = String::new();
    collect_adventure(&value, &mut out, 0);
    if out.is_empty() {
        raw.to_string()
    } else {
        out
    }
}

fn collect_adventure(value: &serde_json::Value, out: &mut String, depth: usize) {
    if depth > 8 || out.chars().count() >= MAX_EVENT_SUMMARY_CHARS {
        return;
    }
    match value {
        serde_json::Value::String(text) => out.push_str(text),
        serde_json::Value::Array(items) => {
            for item in items {
                collect_adventure(item, out, depth + 1);
            }
        }
        serde_json::Value::Object(map) => {
            if let Some(serde_json::Value::String(text)) = map.get("text") {
                out.push_str(text);
            }
            if let Some(serde_json::Value::String(translate)) = map.get("translate") {
                out.push_str(translate);
            }
            if let Some(extra) = map.get("extra") {
                collect_adventure(extra, out, depth + 1);
            }
            if let Some(with) = map.get("with") {
                collect_adventure(with, out, depth + 1);
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ojbs_core::apollo::{
        ConfigurableSettings, ConfigurableTarget, DisplayBeaconBeam, DisplayBorder,
        DisplayCooldown, DisplayNotification, DisplayTitle, EnableStaffMods, OverrideConfigurableSettings,
        TeamMember, UpdateTeamMembers,
    };

    fn beam(id: &str) -> ApolloAnyMessage {
        ApolloAnyMessage::Beam(BeamMessage::Display(DisplayBeaconBeam {
            id: id.to_string(),
            ..Default::default()
        }))
    }

    fn border(id: &str) -> ApolloAnyMessage {
        ApolloAnyMessage::Border(BorderMessage::Display(DisplayBorder {
            id: id.to_string(),
            ..Default::default()
        }))
    }

    fn cooldown(name: &str, millis: i64) -> ApolloAnyMessage {
        ApolloAnyMessage::Cooldown(CooldownMessage::Display(DisplayCooldown {
            name: name.to_string(),
            duration: Some(Duration::from_millis(millis)),
            ..Default::default()
        }))
    }

    fn notification(title: &str, millis: i64) -> ApolloAnyMessage {
        ApolloAnyMessage::Notification(NotificationMessage::Display(DisplayNotification {
            title: title.to_string(),
            display_time: Some(Duration::from_millis(millis)),
            ..Default::default()
        }))
    }

    fn title(kind: i32, text: &str, millis: i64) -> ApolloAnyMessage {
        ApolloAnyMessage::Title(TitleMessage::Display(DisplayTitle {
            title_type: kind,
            adventure_json_message: text.to_string(),
            display_time: Some(Duration::from_millis(millis)),
            ..Default::default()
        }))
    }

    fn team(names: &[&str]) -> ApolloAnyMessage {
        ApolloAnyMessage::Team(TeamMessage::Update(UpdateTeamMembers {
            members: names
                .iter()
                .map(|name| TeamMember {
                    adventure_json_player_name: (*name).to_string(),
                    ..Default::default()
                })
                .collect(),
        }))
    }

    fn settings(name: &str, enable: bool) -> ConfigurableSettings {
        ConfigurableSettings {
            target: Some(ConfigurableTarget::ApolloModule(name.to_string())),
            enable,
            properties: BTreeMap::new(),
        }
    }

    #[test]
    fn module_state_is_send_and_sync() {
        fn assert_send_sync<T: Send + Sync>() {}
        assert_send_sync::<ApolloModuleState>();
    }

    #[test]
    fn beams_upsert_remove_reset_and_cap() {
        let state = ApolloModuleState::new();
        assert!(state.apply_at(&beam("a"), 0));
        assert!(
            !state.apply_at(&beam("a"), 0),
            "identical display is not a change: {:?}",
            state.last_event("beam")
        );
        for i in 0..(MAX_BEAMS + 5) {
            state.apply_at(&beam(&format!("b{i}")), 0);
        }
        let beams = state.beams();
        assert_eq!(beams.len(), MAX_BEAMS);
        assert_eq!(beams.first().unwrap().id, "b5", "oldest evicted first");
        assert_eq!(beams.last().unwrap().id, format!("b{}", MAX_BEAMS + 4));

        assert!(state.apply_at(
            &ApolloAnyMessage::Beam(BeamMessage::Remove("b5".into())),
            0
        ));
        assert!(!state.apply_at(
            &ApolloAnyMessage::Beam(BeamMessage::Remove("b5".into())),
            0
        ));
        assert!(state.apply_at(&ApolloAnyMessage::Beam(BeamMessage::Reset), 0));
        assert!(!state.apply_at(&ApolloAnyMessage::Beam(BeamMessage::Reset), 0));
        assert!(state.beams().is_empty());
    }

    #[test]
    fn borders_are_capped_tighter_and_reset() {
        let state = ApolloModuleState::new();
        for i in 0..(MAX_BORDERS + 3) {
            state.apply_at(&border(&format!("z{i}")), 0);
        }
        let borders = state.borders();
        assert_eq!(borders.len(), MAX_BORDERS);
        assert_eq!(borders.last().unwrap().id, format!("z{}", MAX_BORDERS + 2));
        state.apply_at(&ApolloAnyMessage::Border(BorderMessage::Reset), 0);
        assert!(state.borders().is_empty());
    }

    #[test]
    fn cooldowns_replace_by_name_and_expire() {
        let state = ApolloModuleState::new();
        assert!(state.apply_at(&cooldown("dash", 5_000), 1_000));
        assert!(!state.apply_at(&cooldown("dash", 5_000), 1_000));
        assert_eq!(state.cooldowns().len(), 1);
        assert_eq!(state.cooldowns()[0].expires_at_ms, Some(6_000));

        // A newer duration replaces the entry (and its deadline).
        assert!(state.apply_at(&cooldown("dash", 2_000), 4_000));
        assert_eq!(state.cooldowns()[0].expires_at_ms, Some(6_000));
        assert!(!state.prune(5_999));
        assert_eq!(state.cooldowns().len(), 1);
        assert!(state.prune(6_000));
        assert!(state.cooldowns().is_empty());

        // No duration: retained until remove/reset.
        state.apply_at(
            &ApolloAnyMessage::Cooldown(CooldownMessage::Display(DisplayCooldown {
                name: "static".into(),
                ..Default::default()
            })),
            0,
        );
        assert_eq!(state.cooldowns()[0].expires_at_ms, None);
        assert!(!state.prune(u64::MAX / 2));
        assert!(state.apply_at(
            &ApolloAnyMessage::Cooldown(CooldownMessage::Remove("static".into())),
            0
        ));
        assert!(state.cooldowns().is_empty());
    }

    #[test]
    fn cooldowns_are_capped_by_name() {
        let state = ApolloModuleState::new();
        for i in 0..(MAX_COOLDOWNS + 4) {
            state.apply_at(&cooldown(&format!("c{i}"), 1_000), 0);
        }
        let cooldowns = state.cooldowns();
        assert_eq!(cooldowns.len(), MAX_COOLDOWNS);
        assert_eq!(cooldowns.last().unwrap().value.name, format!("c{}", MAX_COOLDOWNS + 3));
    }

    #[test]
    fn notifications_ring_buffer_and_expire() {
        let state = ApolloModuleState::new();
        for i in 0..(MAX_NOTIFICATIONS + 2) {
            state.apply_at(&notification(&format!("n{i}"), 1_000), 0);
        }
        let notifications = state.notifications();
        assert_eq!(notifications.len(), MAX_NOTIFICATIONS);
        assert_eq!(notifications.front().unwrap().value.title, "n2");
        assert_eq!(notifications.back().unwrap().value.title, format!("n{}", MAX_NOTIFICATIONS + 1));
        assert_eq!(notifications.back().unwrap().expires_at_ms, Some(1_000));
        assert!(state.prune(1_000));
        assert!(state.notifications().is_empty());
        state.apply_at(&notification("again", 1_000), 0);
        state.apply_at(&ApolloAnyMessage::Notification(NotificationMessage::Reset), 0);
        assert!(state.notifications().is_empty());
    }

    #[test]
    fn titles_keep_latest_per_type_and_expire() {
        let state = ApolloModuleState::new();
        assert!(state.apply_at(&title(1, "first", 1_000), 0));
        assert!(state.apply_at(&title(2, "sub", 1_000), 0));
        assert!(state.apply_at(&title(1, "second", 2_000), 500));
        let titles = state.titles();
        assert_eq!(titles.len(), 2);
        assert_eq!(titles[&1].value.adventure_json_message, "second");
        assert_eq!(titles[&1].expires_at_ms, Some(2_500));
        assert_eq!(titles[&2].expires_at_ms, Some(1_000));

        // Unknown title types are ignored (bounded map).
        assert!(!state.apply_at(&title(99, "rogue", 1_000), 0));
        assert_eq!(state.titles().len(), 2);

        assert!(state.prune(1_500));
        let titles = state.titles();
        assert_eq!(titles.len(), 1);
        assert_eq!(titles[&1].value.adventure_json_message, "second");
        state.apply_at(&ApolloAnyMessage::Title(TitleMessage::Reset), 0);
        assert!(state.titles().is_empty());
    }

    #[test]
    fn team_update_replaces_whole_snapshot_and_caps() {
        let state = ApolloModuleState::new();
        assert!(state.apply_at(&team(&["a", "b"]), 0));
        assert!(!state.apply_at(&team(&["a", "b"]), 0), "same snapshot");
        assert_eq!(state.team_members().len(), 2);
        let members = state.team_members();
        let names: Vec<&str> = members
            .iter()
            .map(|m| m.adventure_json_player_name.as_str())
            .collect();
        assert_eq!(names, vec!["a", "b"]);

        let many: Vec<String> = (0..(MAX_TEAM_MEMBERS + 10)).map(|i| format!("p{i}")).collect();
        let refs: Vec<&str> = many.iter().map(String::as_str).collect();
        state.apply_at(&team(&refs), 0);
        assert_eq!(state.team_members().len(), MAX_TEAM_MEMBERS);
        assert_eq!(state.team_members()[0].adventure_json_player_name, "p0");

        state.apply_at(&ApolloAnyMessage::Team(TeamMessage::Reset), 0);
        assert!(state.team_members().is_empty());
    }

    #[test]
    fn staff_mods_enable_disable_and_cap() {
        let state = ApolloModuleState::new();
        assert!(state.apply_at(
            &ApolloAnyMessage::StaffMod(StaffModMessage::Enable(EnableStaffMods {
                staff_mods: vec![1, 2, 2],
                enabled_by_default: false,
            })),
            0
        ));
        assert_eq!(state.staff_mods(), BTreeSet::from([1, 2]));
        assert!(!state.apply_at(
            &ApolloAnyMessage::StaffMod(StaffModMessage::Enable(EnableStaffMods {
                staff_mods: vec![1, 2, 2],
                enabled_by_default: false,
            })),
            0
        ));
        assert!(state.apply_at(
            &ApolloAnyMessage::StaffMod(StaffModMessage::Disable(ojbs_core::apollo::DisableStaffMods {
                staff_mods: vec![1],
            })),
            0
        ));
        assert_eq!(state.staff_mods(), BTreeSet::from([2]));

        let overflow: Vec<i32> = (100..(100 + MAX_STAFF_MODS as i32 + 5)).collect();
        state.apply_at(
            &ApolloAnyMessage::StaffMod(StaffModMessage::Enable(EnableStaffMods {
                staff_mods: overflow,
                enabled_by_default: false,
            })),
            0
        );
        assert_eq!(state.staff_mods().len(), MAX_STAFF_MODS);
    }

    #[test]
    fn configurable_records_server_modules_and_caps() {
        let state = ApolloModuleState::new();
        assert!(state.apply_at(
            &ApolloAnyMessage::Configurable(ConfigurableMessage::Override(
                OverrideConfigurableSettings {
                    configurable_settings: vec![settings("beam", true), settings("border", false)],
                }
            )),
            0
        ));
        let map = state.configurable();
        assert_eq!(map.len(), 2);
        assert!(map["beam"].enable);
        assert!(!map["border"].enable);

        for i in 0..(MAX_CONFIGURABLE + 3) {
            state.apply_at(
                &ApolloAnyMessage::Configurable(ConfigurableMessage::Settings(settings(
                    &format!("m{i}"),
                    true,
                ))),
                0,
            );
        }
        assert_eq!(state.configurable().len(), MAX_CONFIGURABLE);
        assert!(state.configurable().contains_key(&format!("m{}", MAX_CONFIGURABLE + 2)));
    }

    #[test]
    fn unsupported_is_ignored_and_player_world_is_stored() {
        let state = ApolloModuleState::new();
        assert!(!state.apply_at(&ApolloAnyMessage::Unsupported("x.Y".into()), 0));
        assert!(state.is_empty(), "unexpected state: {:?}", state.snapshot_at(0));
        assert!(state.apply_at(
            &ApolloAnyMessage::PlayerWorld(ojbs_core::apollo::UpdatePlayerWorld {
                world: "world".into()
            }),
            0
        ));
        assert_eq!(state.player_world().unwrap().world, "world");
        assert!(!state.is_empty());
    }

    #[test]
    fn snapshot_round_trips_through_disk_and_restore() {
        let state = ApolloModuleState::new();
        state.apply_at(&beam("spawn"), 1_000);
        state.apply_at(&border("arena"), 1_000);
        state.apply_at(&cooldown("dash", 5_000), 1_000);
        state.apply_at(&notification("hello", 2_000), 1_000);
        state.apply_at(&title(1, "big", 3_000), 1_000);
        state.apply_at(&team(&["a", "b"]), 1_000);
        state.apply_at(
            &ApolloAnyMessage::StaffMod(StaffModMessage::Enable(EnableStaffMods {
                staff_mods: vec![3],
                enabled_by_default: true,
            })),
            1_000,
        );
        state.apply_at(
            &ApolloAnyMessage::Configurable(ConfigurableMessage::Settings(settings("beam", true))),
            1_000,
        );

        let snapshot = state.snapshot_at(1_000);
        assert_eq!(snapshot.updated_ms, 1_000);
        assert_eq!(snapshot.beams.len(), 1);
        assert_eq!(snapshot.cooldowns[0].expires_at_ms, Some(6_000));

        let dir = std::env::temp_dir().join(format!(
            "ojbs-apollo-modules-{}-{}",
            std::process::id(),
            apollo::now_ms()
        ));
        let _ = fs::remove_dir_all(&dir);
        let path = dir.join("apollo-state.json");
        snapshot.save(&path).unwrap();
        let loaded = ApolloModuleSnapshot::load(&path).unwrap();
        assert_eq!(loaded, snapshot);

        let restored = ApolloModuleState::new();
        restored.restore(&loaded);
        assert_eq!(restored.snapshot_at(1_000), snapshot);
        assert_eq!(restored.beams()[0].id, "spawn");
        assert_eq!(restored.titles()[&1].value.adventure_json_message, "big");
        assert!(restored.staff_mods().contains(&3));
        assert!(restored.configurable().contains_key("beam"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn restore_reapplies_caps() {
        let mut snapshot = ApolloModuleSnapshot::default();
        snapshot.beams = (0..(MAX_BEAMS + 10))
            .map(|i| DisplayBeaconBeam {
                id: format!("b{i}"),
                ..Default::default()
            })
            .collect();
        snapshot.team_members = vec![TeamMember::default(); MAX_TEAM_MEMBERS + 10];
        snapshot.titles.insert(
            "99".into(),
            TimedEntry::new(DisplayTitle::default(), None),
        );
        let state = ApolloModuleState::new();
        state.restore(&snapshot);
        assert_eq!(state.beams().len(), MAX_BEAMS);
        assert_eq!(state.team_members().len(), MAX_TEAM_MEMBERS);
        assert!(state.titles().is_empty(), "unknown title types dropped on restore");
    }

    fn uuid(bits: u128) -> Uuid {
        Uuid::from_u128(bits)
    }

    fn ukey(uuid: Uuid) -> String {
        format!("{:032x}", uuid.to_u128())
    }

    fn snapshot_json(state: &ApolloModuleState, now_ms: u64) -> serde_json::Value {
        serde_json::to_value(state.snapshot_at(now_ms)).expect("snapshot serializes")
    }

    #[test]
    fn holograms_store_push_snapshot_remove_and_reset() {
        let state = ApolloModuleState::new();
        let display = ApolloAnyMessage::Hologram(HologramMessage::Display(DisplayHologram {
            id: "spawn".into(),
            location: Some(apollo::Location {
                world: "world".into(),
                x: 1.0,
                y: 64.0,
                z: -2.0,
            }),
            adventure_json_lines: vec!["{\"text\":\"hello\"}".into()],
            show_through_walls: true,
            show_background: true,
            ..Default::default()
        }));
        assert!(state.apply_at(&display, 0));
        assert!(!state.apply_at(&display, 0), "identical display is not a change");
        assert_eq!(state.holograms().len(), 1);
        assert_eq!(
            state.render_push().holograms,
            vec!["spawn|1|64|-2|3\nhello".to_string()]
        );
        let json = snapshot_json(&state, 0);
        assert_eq!(json["holograms"].as_array().unwrap().len(), 1, "flattened snapshot field");

        assert!(state.apply_at(
            &ApolloAnyMessage::Hologram(HologramMessage::Remove("spawn".into())),
            0
        ));
        assert!(state.holograms().is_empty());
        state.apply_at(&display, 0);
        assert!(state.apply_at(
            &ApolloAnyMessage::Hologram(HologramMessage::Reset),
            0
        ));
        assert!(state.holograms().is_empty());
    }

    #[test]
    fn markers_store_expire_and_push_helper_entry() {
        let state = ApolloModuleState::new();
        let display = ApolloAnyMessage::Marker(MarkerMessage::Display(
            apollo::DisplayMarker {
                id: "raid".into(),
                location: Some(apollo::Location {
                    world: "world".into(),
                    x: 1.0,
                    y: 2.0,
                    z: 3.0,
                }),
                owner_name: "Steve".into(),
                duration: Some(Duration::from_millis(1_000)),
                flag: Some(apollo::MarkerFlag {
                    flag: Some(MarkerFlagKind::Danger(apollo::MarkerColor {
                        color: Some(0xFFFF_0000),
                    })),
                }),
                style: Some(apollo::MarkerStyle {
                    scale: 1.5,
                    show_distance: MarkerDisplayCondition::Always as i32,
                    ..Default::default()
                }),
                ..Default::default()
            },
        ));
        assert!(state.apply_at(&display, 100));
        assert_eq!(state.markers().len(), 1);
        let push = state.render_push();
        assert_eq!(push.markers.len(), 1);
        assert!(push.markers[0].starts_with("raid|1|2|3|1|-65536|1.5|1|Steve|"));
        assert!(!state.prune(1_099));
        assert!(state.prune(1_100), "duration deadline expires the marker");
        assert!(state.markers().is_empty());
        assert!(state.render_push().markers.is_empty());
    }

    #[test]
    fn nametag_overrides_store_reset_and_push() {
        let state = ApolloModuleState::new();
        let uuid = uuid(7);
        let message = ApolloAnyMessage::Nametag(NametagMessage::Override(OverrideNametag {
            player_uuid: Some(uuid),
            adventure_json_lines: vec!["{\"text\":\"Nick\"}".into()],
            visibility_override: apollo::NametagVisibilityOverride::Shown as i32,
            ..Default::default()
        }));
        assert!(state.apply_at(&message, 0));
        assert!(state.nametags().contains_key(&ukey(uuid)));
        assert_eq!(
            state.render_push().nametags,
            vec![format!("{}|2\nNick", ukey(uuid))]
        );
        assert!(state.apply_at(
            &ApolloAnyMessage::Nametag(NametagMessage::Reset(apollo::ResetNametag {
                player_uuid: Some(uuid),
            })),
            0
        ));
        assert!(state.nametags().is_empty());
    }

    #[test]
    fn glow_store_remove_and_default_color_sentinel() {
        let state = ApolloModuleState::new();
        let uuid = uuid(8);
        assert!(state.apply_at(
            &ApolloAnyMessage::Glow(GlowMessage::Override(apollo::OverrideGlowEffect {
                player_uuid: Some(uuid),
                color: None,
            })),
            0
        ));
        assert_eq!(state.glow()[&ukey(uuid)], i32::MIN);
        assert_eq!(
            state.render_push().glow,
            vec![format!("{}|-2147483648", ukey(uuid))]
        );
        assert!(state.apply_at(
            &ApolloAnyMessage::Glow(GlowMessage::Reset(apollo::ResetGlowEffect {
                player_uuid: Some(uuid),
            })),
            0
        ));
        assert!(state.glow().is_empty());
    }

    #[test]
    fn limb_masks_merge_hide_and_reset() {
        let state = ApolloModuleState::new();
        let uuid = uuid(9);
        assert!(state.apply_at(
            &ApolloAnyMessage::Limb(LimbMessage::HideBody(apollo::HideBodyPart {
                player_uuid: Some(uuid),
                body_parts: vec![1, 2],
            })),
            0
        ));
        assert_eq!(state.limb_masks()[&ukey(uuid)], 0b11);
        assert!(state.apply_at(
            &ApolloAnyMessage::Limb(LimbMessage::HideArmor(apollo::HideArmorPieces {
                player_uuid: Some(uuid),
                armor_pieces: vec![1],
            })),
            0
        ));
        assert_eq!(state.limb_masks()[&ukey(uuid)], 0b1_0000_0011);
        assert!(state.apply_at(
            &ApolloAnyMessage::Limb(LimbMessage::ResetBody(apollo::ResetBodyPart {
                player_uuid: Some(uuid),
                body_parts: vec![1],
            })),
            0
        ));
        assert_eq!(state.limb_masks()[&ukey(uuid)], 0b1_0000_0010);
        assert_eq!(
            state.render_push().limb,
            vec![format!("{}|258", ukey(uuid))]
        );
        state.apply_at(
            &ApolloAnyMessage::Limb(LimbMessage::ResetArmor(apollo::ResetArmorPieces {
                player_uuid: Some(uuid),
                armor_pieces: vec![1],
            })),
            0,
        );
        assert_eq!(state.limb_masks()[&ukey(uuid)], 0b10);
    }

    #[test]
    fn entity_overrides_store_and_reset() {
        let state = ApolloModuleState::new();
        let uuid = uuid(10);
        let entity = EntityId {
            entity_id: 42,
            entity_uuid: Some(uuid),
        };
        assert!(state.apply_at(
            &ApolloAnyMessage::Entity(EntityMessage::Flip(apollo::FlipEntity {
                entity_ids: vec![entity.clone()],
            })),
            0
        ));
        assert!(state.apply_at(
            &ApolloAnyMessage::Entity(EntityMessage::OverrideRainbowSheep(
                apollo::OverrideRainbowSheep {
                    entity_ids: vec![entity.clone()],
                }
            )),
            0
        ));
        let push = state.render_push();
        assert!(state.rainbow_sheep().contains(&ukey(uuid)));
        assert!(push
            .entity_overrides
            .contains(&format!("sheep|{}|", ukey(uuid))));
        assert!(push
            .entity_overrides
            .contains(&format!("flip|{}|", ukey(uuid))));
        state.apply_at(
            &ApolloAnyMessage::Entity(EntityMessage::ResetFliped(apollo::ResetFlipedEntity {
                entity_ids: vec![entity],
            })),
            0,
        );
        assert!(state.flipped_entities().is_empty());
    }

    #[test]
    fn colored_fire_store_and_push_as_entity_override() {
        let state = ApolloModuleState::new();
        let uuid = uuid(11);
        assert!(state.apply_at(
            &ApolloAnyMessage::ColoredFire(ColoredFireMessage::Override(
                apollo::OverrideColoredFire {
                    player_uuid: Some(uuid),
                    color: Some(0xFF00_FF00),
                }
            )),
            0
        ));
        assert_eq!(state.colored_fire()[&ukey(uuid)], 0xFF00_FF00);
        assert_eq!(
            state.render_push().entity_overrides,
            vec![format!("fire|{}|4278255360", ukey(uuid))]
        );
        state.apply_at(
            &ApolloAnyMessage::ColoredFire(ColoredFireMessage::ResetAll),
            0,
        );
        assert!(state.colored_fire().is_empty());
    }

    #[test]
    fn height_limits_are_per_world_and_pushed() {
        let state = ApolloModuleState::new();
        assert!(state.apply_at(
            &ApolloAnyMessage::HeightLimit(HeightLimitMessage::Override(
                OverrideHeightLimit {
                    world: "world_nether".into(),
                    limit: 120,
                    display_name_adventure_json_lines: "{\"text\":\"Nether roof\"}".into(),
                }
            )),
            0
        ));
        assert_eq!(state.height_limits().len(), 1);
        assert_eq!(
            state.render_push_for_world("world_nether").height_limit,
            Some(HeightLimitPush {
                limit: 120,
                display_name: "Nether roof".into()
            })
        );
        assert!(state.render_push_for_world("world").height_limit.is_none());
        assert!(state.apply_at(
            &ApolloAnyMessage::HeightLimit(HeightLimitMessage::Reset),
            0
        ));
        assert!(state.height_limits().is_empty());
    }

    #[test]
    fn tnt_countdown_and_vignette_store_and_push() {
        let state = ApolloModuleState::new();
        let uuid = uuid(12);
        assert!(state.apply_at(
            &ApolloAnyMessage::TntCountdown(TntCountdownMessage::Set(
                apollo::SetTntCountdown {
                    entity_id: Some(EntityId {
                        entity_id: 1,
                        entity_uuid: Some(uuid),
                    }),
                    duration_ticks: 120,
                }
            )),
            0
        ));
        assert_eq!(state.tnt_countdowns()[&ukey(uuid)], 80, "clamped");
        state.apply_at(
            &ApolloAnyMessage::Vignette(VignetteMessage::Display(DisplayVignette {
                resource_location: "textures/misc/vignette.png".into(),
                opacity: 0.5,
            })),
            0,
        );
        let push = state.render_push();
        assert_eq!(push.tnt, vec![format!("{}|80", ukey(uuid))]);
        assert_eq!(
            push.vignette,
            Some(VignettePush {
                opacity: 0.5,
                color: -1
            })
        );
        state.apply_at(&ApolloAnyMessage::Vignette(VignetteMessage::Reset), 0);
        assert!(state.vignette().is_none());
    }

    #[test]
    fn ping_marker_and_stopwatch_state() {
        let state = ApolloModuleState::new();
        let uuid = uuid(13);
        assert!(state.apply_at(
            &ApolloAnyMessage::PingMarker(PingMarkerMessage::SetType(SetPingMarkerType {
                id: "arrow".into(),
                ..Default::default()
            })),
            0
        ));
        assert!(state.apply_at(
            &ApolloAnyMessage::PingMarker(PingMarkerMessage::Display(DisplayPlayerPing {
                id: Some(uuid),
                duration: Some(Duration::from_millis(1_000)),
                ..Default::default()
            })),
            0
        ));
        assert!(state.ping_types().contains_key("arrow"));
        assert_eq!(state.player_pings().len(), 1);

        assert!(state.apply_at(
            &ApolloAnyMessage::Stopwatch(StopwatchMessage::AddStopwatch(AddStopwatch {
                id: "sw".into(),
                name: "Run".into(),
                ..Default::default()
            })),
            0
        ));
        assert!(state.apply_at(
            &ApolloAnyMessage::Stopwatch(StopwatchMessage::StartStopwatch(
                apollo::StopwatchId { id: "sw".into() }
            )),
            0
        ));
        assert!(state.stopwatches().contains_key("sw"));
        assert!(state.running_stopwatches().contains("sw"));
        assert!(state.apply_at(
            &ApolloAnyMessage::Stopwatch(StopwatchMessage::AddTimer(AddTimer {
                id: "timer".into(),
                name: "Bomb".into(),
                ..Default::default()
            })),
            0
        ));
        assert!(state.apply_at(
            &ApolloAnyMessage::Stopwatch(StopwatchMessage::StartTimer(
                apollo::StopwatchId {
                    id: "timer".into()
                }
            )),
            0
        ));
        assert!(state.timers().contains_key("timer"));
        assert!(state.running_timers().contains("timer"));
        state.apply_at(
            &ApolloAnyMessage::Stopwatch(StopwatchMessage::ResetStopwatches),
            0,
        );
        state.apply_at(
            &ApolloAnyMessage::Stopwatch(StopwatchMessage::ResetTimers),
            0,
        );
        assert!(state.stopwatches().is_empty());
        assert!(state.running_stopwatches().is_empty());
        assert!(state.timers().is_empty());
        assert!(state.running_timers().is_empty());
    }

    #[test]
    fn button_chat_and_inventory_state() {
        let state = ApolloModuleState::new();
        let button = Button {
            id: "b1".into(),
            ..Default::default()
        };
        assert!(state.apply_at(
            &ApolloAnyMessage::Button(ButtonMessage::Button(button.clone())),
            0
        ));
        assert!(state.buttons().contains_key("b1"));
        assert!(state.apply_at(
            &ApolloAnyMessage::Button(ButtonMessage::Update(ButtonUpdate::default())),
            0
        ));
        assert!(state.button_update().is_some());

        assert!(state.apply_at(
            &ApolloAnyMessage::Chat(ChatMessage::Button(ChatButton {
                button: Some(button.clone()),
            })),
            0
        ));
        assert!(state.chat_buttons().contains_key("b1"));

        assert!(state.apply_at(
            &ApolloAnyMessage::Chat(ChatMessage::Tab(ChatTab {
                id: "tab".into(),
                ..Default::default()
            })),
            0
        ));
        assert!(state.apply_at(
            &ApolloAnyMessage::Chat(ChatMessage::DisplayLive(DisplayLiveChatMessage {
                message_id: 5,
                ..Default::default()
            })),
            0
        ));
        assert!(state.chat_tabs().contains_key("tab"));
        assert!(state.live_chat().contains_key(&5));

        assert!(state.apply_at(
            &ApolloAnyMessage::Inventory(InventoryMessage::Button(InventoryButton {
                button: Some(button),
                ..Default::default()
            })),
            0
        ));
        assert!(state.inventory_buttons().contains_key("b1"));
        state.apply_at(&ApolloAnyMessage::Chat(ChatMessage::ResetTabs), 0);
        state.apply_at(&ApolloAnyMessage::Inventory(InventoryMessage::Reset), 0);
        assert!(state.chat_tabs().is_empty());
        assert!(state.inventory_buttons().is_empty());
    }

    #[test]
    fn server_link_totem_nick_rich_presence_and_world_state() {
        let state = ApolloModuleState::new();
        let uuid = uuid(14);
        assert!(state.apply_at(
            &ApolloAnyMessage::ServerLink(ServerLinkMessage::Link(ServerLink {
                id: "site".into(),
                url: "https://example.invalid".into(),
                ..Default::default()
            })),
            0
        ));
        assert!(state.apply_at(
            &ApolloAnyMessage::TotemCounter(TotemCounterMessage::Counter(apollo::TotemCounter {
                player_uuid: Some(uuid),
                pops: 3,
            })),
            0
        ));
        assert!(state.apply_at(
            &ApolloAnyMessage::NickHider(NickHiderMessage::Override(OverrideNickHider {
                nick: "hidden".into(),
            })),
            0
        ));
        assert!(state.apply_at(
            &ApolloAnyMessage::RichPresence(RichPresenceMessage::Override(
                OverrideServerRichPresence {
                    game_name: "Minecraft".into(),
                    ..Default::default()
                }
            )),
            0
        ));
        assert!(state.apply_at(
            &ApolloAnyMessage::PlayerWorld(UpdatePlayerWorld {
                world: "world_nether".into(),
            }),
            0
        ));
        assert!(state.server_links().contains_key("site"));
        assert_eq!(state.totem_counters()[&ukey(uuid)], 3);
        assert_eq!(state.nick_hider().unwrap().nick, "hidden");
        assert_eq!(state.rich_presence().unwrap().game_name, "Minecraft");
        assert_eq!(state.player_world().unwrap().world, "world_nether");
        assert!(state.last_event("serverlink").is_some());
    }

    #[test]
    fn mod_setting_responses_store_bounded_views() {
        let state = ApolloModuleState::new();
        assert!(state.apply_at(
            &ApolloAnyMessage::ModSetting(ModSettingMessage::InstalledModsResponse(
                apollo::InstalledModsResponse {
                    mod_groups: vec![ModGroup {
                        mods: vec![apollo::Mod {
                            id: "mod".into(),
                            ..Default::default()
                        }],
                        ..Default::default()
                    }],
                    ..Default::default()
                }
            )),
            0
        ));
        assert!(state.apply_at(
            &ApolloAnyMessage::ModSetting(ModSettingMessage::ModStatusResponse(
                apollo::ModStatusResponse {
                    mod_options: vec![ModOptionStatus {
                        key: "option".into(),
                        value: None,
                    }],
                    ..Default::default()
                }
            )),
            0
        ));
        assert_eq!(state.installed_mods().len(), 1);
        assert!(state.mod_options().contains_key("option"));
    }

    #[test]
    fn malformed_frames_fail_closed_without_mutating_state() {
        let state = ApolloModuleState::new();
        state.apply_at(
            &ApolloAnyMessage::Glow(GlowMessage::Override(apollo::OverrideGlowEffect {
                player_uuid: Some(uuid(15)),
                color: Some(0xFF00_00FF),
            })),
            0,
        );
        let before = state.snapshot_at(0);
        assert!(apollo::decode_any_ext(&[0x0a, 0x05, b'x']).is_err());
        assert_eq!(state.snapshot_at(0), before, "a failed decode never reaches state");
    }

    #[test]
    fn repeated_fields_and_maps_stay_bounded() {
        let state = ApolloModuleState::new();
        let counters: Vec<apollo::TotemCounter> = (0..(MAX_TOTEM_COUNTERS + 10))
            .map(|i| apollo::TotemCounter {
                player_uuid: Some(uuid(i as u128)),
                pops: i as i32,
            })
            .collect();
        state.apply_at(
            &ApolloAnyMessage::TotemCounter(TotemCounterMessage::Override(
                apollo::OverrideTotemCounters {
                    totem_counters: counters,
                },
            )),
            0,
        );
        assert_eq!(state.totem_counters().len(), MAX_TOTEM_COUNTERS);

        let mut snapshot = ApolloModuleSnapshot::default();
        for i in 0..(MAX_HOLOGRAMS + 4) {
            snapshot.holograms.push(DisplayHologram {
                id: format!("h{i}"),
                ..Default::default()
            });
        }
        for i in 0..(MAX_GLOW + 4) {
            snapshot.glow.insert(format!("u{i}"), i as i32);
        }
        state.restore(&snapshot);
        assert_eq!(state.holograms().len(), MAX_HOLOGRAMS);
        assert_eq!(state.glow().len(), MAX_GLOW);
    }

    #[test]
    fn render_push_carries_hud_data() {
        let state = ApolloModuleState::new();
        state.apply_at(&cooldown("dash", 5_000), 1_000);
        state.apply_at(&notification("hello", 1_000), 1_000);
        state.apply_at(&title(1, "big", 1_000), 1_000);
        state.apply_at(&team(&["a", "b"]), 1_000);
        let push = state.render_push();
        assert_eq!(push.cooldowns[0].name, "dash");
        assert_eq!(push.cooldowns[0].end_ms, 6_000);
        assert_eq!(push.notifications[0].title, "hello");
        assert_eq!(push.title.unwrap().text, "big");
        assert_eq!(push.team_members, vec!["a", "b"]);
    }

    #[test]
    fn remaining_family_getters_and_recent_messages() {
        let state = ApolloModuleState::new();
        let popup = ApolloAnyMessage::Chat(ChatMessage::Popup(ChatPopup {
            id: "popup".into(),
            ..Default::default()
        }));
        assert!(state.apply_at(&popup, 0));
        assert!(state.chat_popups().contains_key("popup"));

        let transfer = ApolloAnyMessage::Transfer(apollo::TransferMessage::PingData(
            apollo::PingData {
                server_ip: "127.0.0.1".into(),
                ping: 12,
                ..Default::default()
            },
        ));
        assert!(state.apply_at(&transfer, 0));
        assert!(state.transfer().is_some());
        assert!(state.recent(transfer.type_name()).is_some());

        assert!(state.apply_at(
            &ApolloAnyMessage::Cosmetic(apollo::CosmeticMessage::ResetSprays),
            0
        ));
        assert!(state.cosmetic().is_some());
        assert!(state.apply_at(
            &ApolloAnyMessage::Evnt(apollo::EvntMessage::CloseGui(apollo::CloseGui::default())),
            0
        ));
        assert!(state.evnt().is_some());
    }

    #[test]
    fn new_family_snapshot_round_trips_through_disk() {
        let state = ApolloModuleState::new();
        state.apply_at(
            &ApolloAnyMessage::Hologram(HologramMessage::Display(DisplayHologram {
                id: "h".into(),
                location: Some(apollo::Location::default()),
                adventure_json_lines: vec!["line".into()],
                ..Default::default()
            })),
            0,
        );
        state.apply_at(
            &ApolloAnyMessage::Glow(GlowMessage::Override(apollo::OverrideGlowEffect {
                player_uuid: Some(uuid(16)),
                color: Some(1),
            })),
            0,
        );
        state.apply_at(
            &ApolloAnyMessage::HeightLimit(HeightLimitMessage::Override(OverrideHeightLimit {
                world: "world".into(),
                limit: 256,
                ..Default::default()
            })),
            0,
        );
        let snapshot = state.snapshot_at(0);
        let dir = std::env::temp_dir().join(format!(
            "ojbs-apollo-new-families-{}-{}",
            std::process::id(),
            apollo::now_ms()
        ));
        let _ = fs::remove_dir_all(&dir);
        let path = dir.join("apollo-state.json");
        snapshot.save(&path).unwrap();
        let loaded = ApolloModuleSnapshot::load(&path).unwrap();
        assert_eq!(loaded, snapshot);
        let restored = ApolloModuleState::new();
        restored.restore(&loaded);
        assert_eq!(restored.snapshot_at(0), snapshot);
        let _ = fs::remove_dir_all(&dir);
    }
}
