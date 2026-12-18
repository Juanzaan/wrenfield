//! Bounded client-side state for the Apollo module messages decoded from `lunar:apollo`.
//!
//! [`ApolloModuleState`] keeps the latest state for the modules a client cares about: beacon
//! beams, borders, cooldowns, notifications, titles, team members, staff-mod toggles and
//! configurable settings. Every collection has a hard cap (see the `MAX_*` constants), expiry
//! is a Unix-millisecond deadline derived from the message's `Duration` at receipt time (so it
//! survives a JSON snapshot round trip), and the whole state sits behind one `Mutex` that is
//! never held across JNI.
//!
//! [`ApolloModuleSnapshot`] is the JSON form written by the agent when `apollo-state=<file>`
//! is configured; it is saved atomically (temp sibling + rename) like the waypoint snapshot.

// The accessor surface and the snapshot loader are part of this module's API (and are
// exercised by the tests); the cdylib agent itself only uses a subset at runtime.
#![cfg_attr(not(test), allow(dead_code))]

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

use serde::{Deserialize, Serialize};

use ojbs_core::apollo::{
    self, ApolloAnyMessage, BeamMessage, BorderMessage, ConfigurableMessage, ConfigurableSettings,
    CooldownMessage, DisplayBeaconBeam, DisplayBorder, DisplayCooldown, DisplayNotification,
    DisplayTitle, Duration, NotificationMessage, StaffModMessage, TeamMember, TeamMessage,
    TitleMessage,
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
    pub titles: BTreeMap<i32, TimedEntry<DisplayTitle>>,
    pub team_members: Vec<TeamMember>,
    pub staff_mods: BTreeSet<i32>,
    pub configurable: BTreeMap<String, ConfigurableSettings>,
}

impl ApolloModules {
    /// Apply one decoded message. Returns `true` when the retained state changed.
    fn apply(&mut self, message: &ApolloAnyMessage, now_ms: u64) -> bool {
        match message {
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
                    match self.titles.get_mut(&title.title_type) {
                        Some(existing) if *existing == entry => false,
                        Some(existing) => {
                            *existing = entry;
                            true
                        }
                        None => {
                            if self.titles.len() >= MAX_TITLE_TYPES {
                                if let Some(key) = self.titles.keys().next().copied() {
                                    self.titles.remove(&key);
                                }
                            }
                            self.titles.insert(title.title_type, entry);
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
            // Waypoints are tracked by `ApolloWaypoints`; the rest is not client module state.
            ApolloAnyMessage::Waypoint(_)
            | ApolloAnyMessage::Cosmetic(_)
            | ApolloAnyMessage::PlayerWorld(_)
            | ApolloAnyMessage::PlayerHandshake(_)
            | ApolloAnyMessage::Unsupported(_) => false,
        }
    }

    /// Drop expired cooldowns, notifications and titles.
    fn prune(&mut self, now_ms: u64) -> bool {
        let before = self.cooldowns.len() + self.notifications.len() + self.titles.len();
        self.cooldowns.retain(|entry| !entry.expired(now_ms));
        self.notifications.retain(|entry| !entry.expired(now_ms));
        self.titles.retain(|_, entry| !entry.expired(now_ms));
        before != self.cooldowns.len() + self.notifications.len() + self.titles.len()
    }

    /// Re-apply the caps to a state restored from a snapshot.
    fn enforce_caps(&mut self) {
        self.beams.truncate(MAX_BEAMS);
        self.borders.truncate(MAX_BORDERS);
        self.cooldowns.truncate(MAX_COOLDOWNS);
        while self.notifications.len() > MAX_NOTIFICATIONS {
            self.notifications.pop_front();
        }
        self.titles.retain(|kind, _| (0..=2).contains(kind));
        while self.titles.len() > MAX_TITLE_TYPES {
            if let Some(key) = self.titles.keys().next().copied() {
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
        ApolloModuleSnapshot {
            updated_ms: now_ms,
            beams: modules.beams.clone(),
            borders: modules.borders.clone(),
            cooldowns: modules.cooldowns.clone(),
            notifications: modules.notifications.clone(),
            titles: modules.titles.clone(),
            team_members: modules.team_members.clone(),
            staff_mods: modules.staff_mods.clone(),
            configurable: modules.configurable.clone(),
        }
    }

    /// Replace the state with a loaded snapshot, re-applying every cap.
    pub fn restore(&self, snapshot: &ApolloModuleSnapshot) {
        let mut modules = self.lock();
        *modules = ApolloModules {
            beams: snapshot.beams.clone(),
            borders: snapshot.borders.clone(),
            cooldowns: snapshot.cooldowns.clone(),
            notifications: snapshot.notifications.clone(),
            titles: snapshot.titles.clone(),
            team_members: snapshot.team_members.clone(),
            staff_mods: snapshot.staff_mods.clone(),
            configurable: snapshot.configurable.clone(),
        };
        modules.enforce_caps();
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
        self.lock().titles.clone()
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

    pub fn is_empty(&self) -> bool {
        let modules = self.lock();
        modules.beams.is_empty()
            && modules.borders.is_empty()
            && modules.cooldowns.is_empty()
            && modules.notifications.is_empty()
            && modules.titles.is_empty()
            && modules.team_members.is_empty()
            && modules.staff_mods.is_empty()
            && modules.configurable.is_empty()
    }
}

/// JSON snapshot of [`ApolloModuleState`], written for the HUD / overlays / debugging.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ApolloModuleSnapshot {
    pub updated_ms: u64,
    pub beams: Vec<DisplayBeaconBeam>,
    pub borders: Vec<DisplayBorder>,
    pub cooldowns: Vec<TimedEntry<DisplayCooldown>>,
    pub notifications: VecDeque<TimedEntry<DisplayNotification>>,
    pub titles: BTreeMap<i32, TimedEntry<DisplayTitle>>,
    pub team_members: Vec<TeamMember>,
    pub staff_mods: BTreeSet<i32>,
    pub configurable: BTreeMap<String, ConfigurableSettings>,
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
        assert!(!state.apply_at(&beam("a"), 0), "identical display is not a change");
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
                staff_mods: vec![1],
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
    fn unsupported_and_non_module_messages_are_ignored() {
        let state = ApolloModuleState::new();
        assert!(!state.apply_at(&ApolloAnyMessage::Unsupported("x.Y".into()), 0));
        assert!(!state.apply_at(
            &ApolloAnyMessage::PlayerWorld(ojbs_core::apollo::UpdatePlayerWorld {
                world: "world".into()
            }),
            0
        ));
        assert!(state.is_empty());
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
            99,
            TimedEntry::new(DisplayTitle::default(), None),
        );
        let state = ApolloModuleState::new();
        state.restore(&snapshot);
        assert_eq!(state.beams().len(), MAX_BEAMS);
        assert_eq!(state.team_members().len(), MAX_TEAM_MEMBERS);
        assert!(state.titles().is_empty(), "unknown title types dropped on restore");
    }
}
