//! Apollo event bus: a bounded, time-stamped queue of decoded messages plus the derived,
//! bounded module views the HUD reads.
//!
//! [`ApolloEventBus::push`] queues an [`ApolloEvent`] with its receive time (oldest event is
//! dropped at [`MAX_EVENTS`]); [`ApolloEventBus::drain`] hands back the fresh ones and discards
//! the expired; [`ApolloEventBus::apply`] folds a message into the module views (beams,
//! borders, cooldowns, notifications, team, staff mods, configurable settings) and
//! [`ApolloEventBus::expire`] prunes the views whose server-provided duration ran out.
//!
//! Bounded maps and lists keep the newest information: at cap, a new map key evicts the first
//! key in map order, notifications drop from the front, and a team update is a full
//! replacement truncated to the cap. Expiry is strict: an entry whose `end_ms` equals the
//! current time is already expired. Durations that a message does not carry leave the entry
//! without an expiry (`u64::MAX` / `None`), so it lives until it is removed or reset.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use serde::{Deserialize, Serialize};

use crate::apollo::{
    ApolloAnyMessage, BeamMessage, BorderMessage, Component, ConfigurableMessage,
    ConfigurableSettings, CooldownMessage, Cuboid2D, Duration, NotificationMessage,
    StaffModMessage, TeamMember, TeamMessage,
};

/// Maximum number of queued events; the oldest is dropped past this.
pub const MAX_EVENTS: usize = 256;
/// Maximum number of tracked beacon beams.
pub const MAX_BEAMS: usize = 64;
/// Maximum number of tracked world borders.
pub const MAX_BORDERS: usize = 8;
/// Maximum number of tracked cooldowns.
pub const MAX_COOLDOWNS: usize = 32;
/// Maximum number of tracked notifications.
pub const MAX_NOTIFICATIONS: usize = 8;
/// Maximum number of tracked team members.
pub const MAX_TEAM_MEMBERS: usize = 64;
/// Maximum number of tracked configurable targets.
pub const MAX_CONFIGURABLE_ENTRIES: usize = 128;

/// One decoded Apollo message with the time it was received (Unix milliseconds).
#[derive(Debug, Clone, PartialEq)]
pub struct ApolloEvent {
    pub received_ms: u64,
    pub message: ApolloAnyMessage,
}

/// Derived view of one beacon beam (`lunarclient.apollo.beam.v1.DisplayBeaconBeamMessage`).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct BeamView {
    pub x: i32,
    pub y: i32,
    pub z: i32,
    pub color: Option<u32>,
    /// `None` when the message carried no duration; such a beam lives until removed.
    pub expires_ms: Option<u64>,
}

/// Derived view of one world border (`lunarclient.apollo.border.v1.DisplayBorderMessage`).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct BorderView {
    pub world: String,
    pub color: Option<u32>,
    pub bounds: Option<Cuboid2D>,
    pub cancel_entry: bool,
    pub cancel_exit: bool,
    pub can_shrink_or_expand: bool,
    pub duration_ticks: i32,
}

/// Derived view of one cooldown (`lunarclient.apollo.cooldown.v1.DisplayCooldownMessage`).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct CooldownView {
    /// Unix milliseconds when the cooldown ends; `u64::MAX` when the message had no duration.
    pub end_ms: u64,
    pub text_color: Option<u32>,
    pub circle_start: Option<u32>,
    pub circle_end: Option<u32>,
}

/// Derived view of one HUD notification (`lunarclient.apollo.notification.v1`).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct NotificationView {
    pub title: String,
    pub description: String,
    /// Unix milliseconds when the notification ends; `u64::MAX` without a display time.
    pub end_ms: u64,
}

/// Derived view of one team member (`lunarclient.apollo.team.v1.TeamMember`).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct TeamView {
    /// `player_uuid` as one `u128` (high half first), `None` when the message omitted it.
    pub uuid: Option<u128>,
    pub name: String,
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub color: Option<u32>,
}

/// Serde-serializable debug snapshot of the bus; queued messages themselves stay in the
/// queue (only their count and the last summary are captured).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ApolloEventBusSnapshot {
    pub updated_ms: u64,
    pub queued_events: usize,
    pub last_event: Option<String>,
    pub beams: BTreeMap<String, BeamView>,
    pub borders: BTreeMap<String, BorderView>,
    pub cooldowns: BTreeMap<String, CooldownView>,
    pub notifications: VecDeque<NotificationView>,
    pub team: Vec<TeamView>,
    pub staff_mods: BTreeSet<i32>,
    pub configurable: BTreeMap<String, String>,
}

/// Bounded Apollo event queue plus the derived module views.
#[derive(Debug, Clone, Default)]
pub struct ApolloEventBus {
    events: VecDeque<ApolloEvent>,
    beams: BTreeMap<String, BeamView>,
    borders: BTreeMap<String, BorderView>,
    cooldowns: BTreeMap<String, CooldownView>,
    notifications: VecDeque<NotificationView>,
    team: Vec<TeamView>,
    staff_mods: BTreeSet<i32>,
    configurable: BTreeMap<String, String>,
}

impl ApolloEventBus {
    pub fn new() -> Self {
        Self::default()
    }

    /// Queue one message received at `now_ms`. Returns `true` when the oldest event had to be
    /// dropped to make room.
    pub fn push(&mut self, message: ApolloAnyMessage, now_ms: u64) -> bool {
        let dropped = self.events.len() >= MAX_EVENTS;
        if dropped {
            self.events.pop_front();
        }
        self.events.push_back(ApolloEvent {
            received_ms: now_ms,
            message,
        });
        dropped
    }

    /// Remove every queued event and return the ones no older than `max_age_ms`, in arrival
    /// order. Expired events are discarded. A receive time in the future (clock went
    /// backwards) counts as age zero.
    pub fn drain(&mut self, now_ms: u64, max_age_ms: u64) -> Vec<ApolloEvent> {
        let events = std::mem::take(&mut self.events);
        events
            .into_iter()
            .filter(|event| now_ms.saturating_sub(event.received_ms) <= max_age_ms)
            .collect()
    }

    pub fn len(&self) -> usize {
        self.events.len()
    }

    pub fn is_empty(&self) -> bool {
        self.events.is_empty()
    }

    /// Drop every queued event. Derived views are untouched; send the module reset messages
    /// (or call the view-specific methods) to clear those.
    pub fn clear(&mut self) {
        self.events.clear();
    }

    /// Fold one message into the derived views. Waypoints are handled elsewhere;
    /// `Title`, `Cosmetic`, `PlayerWorld`, `PlayerHandshake` and unsupported types have no
    /// view here and are ignored.
    pub fn apply(&mut self, message: &ApolloAnyMessage, now_ms: u64) {
        match message {
            ApolloAnyMessage::Beam(message) => self.apply_beam(message),
            ApolloAnyMessage::Border(message) => self.apply_border(message),
            ApolloAnyMessage::Cooldown(message) => self.apply_cooldown(message, now_ms),
            ApolloAnyMessage::Notification(message) => self.apply_notification(message, now_ms),
            ApolloAnyMessage::Team(message) => self.apply_team(message),
            ApolloAnyMessage::StaffMod(message) => self.apply_staff_mod(message),
            ApolloAnyMessage::Configurable(message) => self.apply_configurable(message),
            ApolloAnyMessage::Waypoint(_)
            | ApolloAnyMessage::Title(_)
            | ApolloAnyMessage::Cosmetic(_)
            | ApolloAnyMessage::PlayerWorld(_)
            | ApolloAnyMessage::PlayerHandshake(_)
            | ApolloAnyMessage::Unsupported(_) => {}
        }
    }

    fn apply_beam(&mut self, message: &BeamMessage) {
        match message {
            BeamMessage::Display(display) => {
                let location = display.location.clone().unwrap_or_default();
                insert_capped(
                    &mut self.beams,
                    display.id.clone(),
                    BeamView {
                        x: location.x,
                        y: location.y,
                        z: location.z,
                        color: display.color,
                        expires_ms: None,
                    },
                    MAX_BEAMS,
                );
            }
            BeamMessage::Remove(id) => {
                self.beams.remove(id);
            }
            BeamMessage::Reset => self.beams.clear(),
        }
    }

    fn apply_border(&mut self, message: &BorderMessage) {
        match message {
            BorderMessage::Display(display) => insert_capped(
                &mut self.borders,
                display.id.clone(),
                BorderView {
                    world: display.world.clone(),
                    color: display.color,
                    bounds: display.bounds.clone(),
                    cancel_entry: display.cancel_entry,
                    cancel_exit: display.cancel_exit,
                    can_shrink_or_expand: display.can_shrink_or_expand,
                    duration_ticks: display.duration_ticks,
                },
                MAX_BORDERS,
            ),
            BorderMessage::Remove(id) => {
                self.borders.remove(id);
            }
            BorderMessage::Reset => self.borders.clear(),
        }
    }

    fn apply_cooldown(&mut self, message: &CooldownMessage, now_ms: u64) {
        match message {
            CooldownMessage::Display(display) => {
                let style = display.style.clone().unwrap_or_default();
                insert_capped(
                    &mut self.cooldowns,
                    display.name.clone(),
                    CooldownView {
                        end_ms: expiry_from(now_ms, display.duration),
                        text_color: style.text_color,
                        circle_start: style.circle_start_color,
                        circle_end: style.circle_end_color,
                    },
                    MAX_COOLDOWNS,
                );
            }
            CooldownMessage::Remove(name) => {
                self.cooldowns.remove(name);
            }
            CooldownMessage::Reset => self.cooldowns.clear(),
        }
    }

    fn apply_notification(&mut self, message: &NotificationMessage, now_ms: u64) {
        match message {
            NotificationMessage::Display(display) => {
                if self.notifications.len() >= MAX_NOTIFICATIONS {
                    self.notifications.pop_front();
                }
                self.notifications.push_back(NotificationView {
                    title: first_non_empty(&display.title, &display.title_adventure_json_lines),
                    description: first_non_empty(
                        &display.description,
                        &display.description_adventure_json_lines,
                    ),
                    end_ms: expiry_from(now_ms, display.display_time),
                });
            }
            NotificationMessage::Reset => self.notifications.clear(),
        }
    }

    fn apply_team(&mut self, message: &TeamMessage) {
        match message {
            TeamMessage::Update(update) => {
                // The update is a full replacement snapshot, so the old list goes away.
                self.team = update
                    .members
                    .iter()
                    .take(MAX_TEAM_MEMBERS)
                    .map(team_view)
                    .collect();
            }
            TeamMessage::Reset => self.team.clear(),
        }
    }

    fn apply_staff_mod(&mut self, message: &StaffModMessage) {
        match message {
            StaffModMessage::Enable(enable) => {
                self.staff_mods.extend(enable.staff_mods.iter().copied());
            }
            StaffModMessage::Disable(disable) => {
                for staff_mod in &disable.staff_mods {
                    self.staff_mods.remove(staff_mod);
                }
            }
        }
    }

    fn apply_configurable(&mut self, message: &ConfigurableMessage) {
        match message {
            ConfigurableMessage::Override(overrides) => {
                for settings in &overrides.configurable_settings {
                    self.store_configurable(settings);
                }
            }
            ConfigurableMessage::Settings(settings) => self.store_configurable(settings),
        }
    }

    fn store_configurable(&mut self, settings: &ConfigurableSettings) {
        let Some(target) = settings.target_name() else {
            return;
        };
        insert_capped(
            &mut self.configurable,
            target.to_string(),
            configurable_summary(settings),
            MAX_CONFIGURABLE_ENTRIES,
        );
    }

    /// Prune cooldowns, notifications and beams whose expiry is at or before `now_ms`.
    pub fn expire(&mut self, now_ms: u64) {
        self.cooldowns.retain(|_, view| view.end_ms > now_ms);
        self.notifications.retain(|view| view.end_ms > now_ms);
        self.beams
            .retain(|_, view| view.expires_ms.map_or(true, |expires| expires > now_ms));
    }

    /// Compact one-line count of the queue and the views.
    pub fn summary(&self) -> String {
        format!(
            "apollo bus events={} beams={} borders={} cooldowns={} notifications={} team={} staffmods={} configurable={}",
            self.events.len(),
            self.beams.len(),
            self.borders.len(),
            self.cooldowns.len(),
            self.notifications.len(),
            self.team.len(),
            self.staff_mods.len(),
            self.configurable.len(),
        )
    }

    /// Serde-serializable debug view of the derived state.
    pub fn snapshot(&self) -> ApolloEventBusSnapshot {
        ApolloEventBusSnapshot {
            updated_ms: crate::apollo::now_ms(),
            queued_events: self.events.len(),
            last_event: self.events.back().map(|event| event.message.summary()),
            beams: self.beams.clone(),
            borders: self.borders.clone(),
            cooldowns: self.cooldowns.clone(),
            notifications: self.notifications.clone(),
            team: self.team.clone(),
            staff_mods: self.staff_mods.clone(),
            configurable: self.configurable.clone(),
        }
    }
}

/// Insert into a bounded map; a new key at cap evicts the first key in map order.
fn insert_capped<K: Ord + Clone, V>(map: &mut BTreeMap<K, V>, key: K, value: V, cap: usize) {
    if cap == 0 {
        return;
    }
    if !map.contains_key(&key) && map.len() >= cap {
        if let Some(first) = map.keys().next().cloned() {
            map.remove(&first);
        }
    }
    map.insert(key, value);
}

/// `now_ms + duration` as Unix milliseconds; `u64::MAX` (no expiry) when absent.
fn expiry_from(now_ms: u64, duration: Option<Duration>) -> u64 {
    match duration {
        Some(duration) => now_ms.saturating_add(duration.as_millis().max(0) as u64),
        None => u64::MAX,
    }
}

fn first_non_empty(primary: &str, fallback: &str) -> String {
    if primary.is_empty() {
        fallback.to_string()
    } else {
        primary.to_string()
    }
}

fn configurable_summary(settings: &ConfigurableSettings) -> String {
    format!(
        "enable={} props={}",
        settings.enable,
        settings.properties.len()
    )
}

fn team_view(member: &TeamMember) -> TeamView {
    let name = if member.adventure_json_player_name.is_empty() {
        member
            .player_display_name
            .as_ref()
            .map(component_text)
            .unwrap_or_default()
    } else {
        member.adventure_json_player_name.clone()
    };
    let (x, y, z) = match &member.location {
        Some(location) => (location.x, location.y, location.z),
        None => (0.0, 0.0, 0.0),
    };
    TeamView {
        uuid: member.player_uuid.map(|uuid| uuid.to_u128()),
        name,
        x,
        y,
        z,
        color: member.marker_color,
    }
}

fn component_text(component: &Component) -> String {
    let mut out = component.content.clone();
    for child in &component.children {
        out.push_str(&component_text(child));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::apollo::{
        ApolloMessage, BlockLocation, CooldownStyle, ConfigurableTarget, DisableStaffMods,
        DisplayBeaconBeam, DisplayBorder, DisplayCooldown, DisplayNotification, EnableStaffMods,
        Location, OverrideConfigurableSettings, TitleMessage, UpdatePlayerWorld, UpdateTeamMembers,
        Uuid, Value,
    };

    fn unsupported() -> ApolloAnyMessage {
        ApolloAnyMessage::Unsupported("test.UnknownMessage".to_string())
    }

    fn beam(id: &str, x: i32) -> ApolloAnyMessage {
        ApolloAnyMessage::Beam(BeamMessage::Display(DisplayBeaconBeam {
            id: id.to_string(),
            color: Some(0xff00_00ff),
            location: Some(BlockLocation {
                world: "world".to_string(),
                x,
                y: 64,
                z: -x,
            }),
        }))
    }

    fn cooldown(name: &str, millis: i64) -> ApolloAnyMessage {
        ApolloAnyMessage::Cooldown(CooldownMessage::Display(DisplayCooldown {
            name: name.to_string(),
            duration: Some(Duration::from_millis(millis)),
            icon: None,
            style: Some(CooldownStyle {
                circle_start_color: Some(0xff00_ff00),
                circle_end_color: Some(0xffff_0000),
                circle_edge_color: None,
                text_color: Some(0xffff_ffff),
            }),
        }))
    }

    fn notification(title: &str, millis: i64) -> ApolloAnyMessage {
        ApolloAnyMessage::Notification(NotificationMessage::Display(DisplayNotification {
            title: title.to_string(),
            description: format!("{title} body"),
            display_time: Some(Duration::from_millis(millis)),
            ..Default::default()
        }))
    }

    fn team_member(name: &str, uuid: u128) -> TeamMember {
        TeamMember {
            player_uuid: Some(Uuid::from_u128(uuid)),
            location: Some(Location {
                world: "world".to_string(),
                x: 1.5,
                y: 64.0,
                z: -2.5,
            }),
            marker_color: Some(0xff12_3456),
            adventure_json_player_name: name.to_string(),
            ..Default::default()
        }
    }

    fn team_update(members: Vec<TeamMember>) -> ApolloAnyMessage {
        ApolloAnyMessage::Team(TeamMessage::Update(UpdateTeamMembers { members }))
    }

    fn configurable_settings(target: &str, enable: bool, properties: usize) -> ApolloAnyMessage {
        let properties = (0..properties)
            .map(|i| (format!("key{i}"), Value::Number(i as f64)))
            .collect();
        ApolloAnyMessage::Configurable(ConfigurableMessage::Settings(ConfigurableSettings {
            target: Some(ConfigurableTarget::ApolloModule(target.to_string())),
            enable,
            properties,
        }))
    }

    #[test]
    fn event_queue_caps_and_drops_oldest() {
        let mut bus = ApolloEventBus::new();
        for i in 0..MAX_EVENTS {
            assert!(!bus.push(unsupported(), i as u64), "no drop before the cap");
        }
        assert_eq!(bus.len(), MAX_EVENTS);
        assert!(!bus.is_empty());

        assert!(bus.push(unsupported(), 999), "push at cap drops the oldest");
        assert_eq!(bus.len(), MAX_EVENTS, "length stays bounded");

        let drained = bus.drain(u64::MAX, u64::MAX);
        assert_eq!(drained.len(), MAX_EVENTS);
        assert_eq!(drained[0].received_ms, 1, "oldest event was dropped");
        assert_eq!(drained[MAX_EVENTS - 1].received_ms, 999);
        assert!(bus.is_empty(), "drain empties the queue");

        bus.push(unsupported(), 5);
        bus.clear();
        assert!(bus.is_empty());
    }

    #[test]
    fn drain_returns_fresh_events_and_discards_expired() {
        let mut bus = ApolloEventBus::new();
        bus.push(unsupported(), 1_000);
        bus.push(unsupported(), 2_000);

        let fresh = bus.drain(2_500, 600);
        assert_eq!(fresh.len(), 1);
        assert_eq!(fresh[0].received_ms, 2_000);
        assert!(bus.is_empty());

        // Exactly max_age is still fresh.
        bus.push(unsupported(), 5_000);
        assert_eq!(bus.drain(5_600, 600).len(), 1);

        // A receive time in the future (clock went backwards) counts as age zero.
        bus.push(unsupported(), 5_000);
        assert_eq!(bus.drain(4_000, 10).len(), 1);
    }

    #[test]
    fn expire_prunes_cooldowns_notifications_and_beams() {
        let mut bus = ApolloEventBus::new();
        bus.apply(&cooldown("dash", 5_000), 1_000);
        bus.apply(&notification("hub", 1_500), 1_000);
        bus.apply(&beam("marker", 3), 1_000);
        // Beams carry no duration in the schema; seed the expiry the field exists for.
        bus.beams.get_mut("marker").unwrap().expires_ms = Some(2_500);

        assert_eq!(bus.cooldowns["dash"].end_ms, 6_000);
        assert_eq!(bus.notifications[0].end_ms, 2_500);

        bus.expire(2_499);
        assert_eq!(bus.beams.len(), 1);
        bus.expire(2_500);
        assert!(bus.beams.is_empty(), "beams prune at their expiry");
        assert!(bus.notifications.is_empty(), "notifications prune at theirs");
        assert_eq!(bus.cooldowns.len(), 1, "cooldowns outlive them");
        bus.expire(6_000);
        assert!(bus.cooldowns.is_empty(), "strict: end_ms == now is expired");
    }

    #[test]
    fn remove_and_reset_clear_views() {
        let mut bus = ApolloEventBus::new();

        bus.apply(&beam("a", 1), 0);
        bus.apply(&beam("b", 2), 0);
        bus.apply(&ApolloAnyMessage::Beam(BeamMessage::Remove("a".into())), 0);
        assert_eq!(bus.beams.len(), 1);
        assert!(bus.beams.contains_key("b"));
        bus.apply(&ApolloAnyMessage::Beam(BeamMessage::Reset), 0);
        assert!(bus.beams.is_empty());

        bus.apply(&cooldown("x", 100), 0);
        bus.apply(&cooldown("y", 100), 0);
        bus.apply(
            &ApolloAnyMessage::Cooldown(CooldownMessage::Remove("x".into())),
            0,
        );
        assert_eq!(bus.cooldowns.len(), 1);
        assert!(bus.cooldowns.contains_key("y"));
        bus.apply(&ApolloAnyMessage::Cooldown(CooldownMessage::Reset), 0);
        assert!(bus.cooldowns.is_empty());

        let border = ApolloAnyMessage::Border(BorderMessage::Display(DisplayBorder {
            id: "edge".to_string(),
            world: "world".to_string(),
            ..Default::default()
        }));
        bus.apply(&border, 0);
        bus.apply(
            &ApolloAnyMessage::Border(BorderMessage::Remove("edge".into())),
            0,
        );
        assert!(bus.borders.is_empty());
        bus.apply(&border, 0);
        bus.apply(&ApolloAnyMessage::Border(BorderMessage::Reset), 0);
        assert!(bus.borders.is_empty());

        bus.apply(&notification("n1", 100), 0);
        bus.apply(&notification("n2", 100), 0);
        assert_eq!(bus.notifications.len(), 2);
        bus.apply(&ApolloAnyMessage::Notification(NotificationMessage::Reset), 0);
        assert!(bus.notifications.is_empty());
    }

    #[test]
    fn team_update_replaces_members() {
        let mut bus = ApolloEventBus::new();
        bus.apply(&team_update(vec![team_member("Alice", 1), team_member("Bob", 2)]), 0);
        assert_eq!(bus.team.len(), 2);
        assert_eq!(bus.team[0].uuid, Some(1));
        assert_eq!(bus.team[0].name, "Alice");
        assert_eq!(bus.team[0].x, 1.5);
        assert_eq!(bus.team[0].color, Some(0xff12_3456));

        bus.apply(&team_update(vec![team_member("Carol", 3)]), 0);
        assert_eq!(bus.team.len(), 1);
        assert_eq!(bus.team[0].name, "Carol");

        let many: Vec<TeamMember> = (0..MAX_TEAM_MEMBERS + 5)
            .map(|i| team_member(&format!("p{i}"), i as u128))
            .collect();
        bus.apply(&team_update(many), 0);
        assert_eq!(bus.team.len(), MAX_TEAM_MEMBERS);

        bus.apply(&ApolloAnyMessage::Team(TeamMessage::Reset), 0);
        assert!(bus.team.is_empty());
    }

    #[test]
    fn configurable_views_are_keyed_by_target() {
        let mut bus = ApolloEventBus::new();
        bus.apply(&configurable_settings("waypoints", true, 1), 0);
        assert_eq!(bus.configurable["waypoints"], "enable=true props=1");

        let overrides = ApolloAnyMessage::Configurable(ConfigurableMessage::Override(
            OverrideConfigurableSettings {
                configurable_settings: vec![
                    ConfigurableSettings {
                        target: Some(ConfigurableTarget::LunarClientMod(
                            "scoreboard".to_string(),
                        )),
                        enable: false,
                        properties: BTreeMap::new(),
                    },
                    ConfigurableSettings {
                        target: Some(ConfigurableTarget::ApolloModule(
                            "waypoints".to_string(),
                        )),
                        enable: false,
                        properties: BTreeMap::from([
                            ("a".to_string(), Value::Number(1.0)),
                            ("b".to_string(), Value::String("x".to_string())),
                        ]),
                    },
                ],
            },
        ));
        bus.apply(&overrides, 0);
        assert_eq!(bus.configurable.len(), 2);
        assert_eq!(bus.configurable["scoreboard"], "enable=false props=0");
        assert_eq!(bus.configurable["waypoints"], "enable=false props=2");

        // A settings message with no target has nothing to key on.
        bus.apply(
            &ApolloAnyMessage::Configurable(ConfigurableMessage::Settings(
                ConfigurableSettings::default(),
            )),
            0,
        );
        assert_eq!(bus.configurable.len(), 2);
    }

    #[test]
    fn bounded_views_evict_at_cap() {
        let mut bus = ApolloEventBus::new();
        for i in 0..MAX_BEAMS + 6 {
            bus.apply(&beam(&format!("beam-{i:02}"), i as i32), 0);
        }
        assert_eq!(bus.beams.len(), MAX_BEAMS);
        assert!(!bus.beams.contains_key("beam-00"), "first key evicted");
        assert!(bus.beams.contains_key(&format!("beam-{:02}", MAX_BEAMS + 5)));

        for i in 0..MAX_CONFIGURABLE_ENTRIES + 4 {
            bus.apply(&configurable_settings(&format!("mod-{i:03}"), true, 0), 0);
        }
        assert_eq!(bus.configurable.len(), MAX_CONFIGURABLE_ENTRIES);

        for i in 0..MAX_NOTIFICATIONS + 3 {
            bus.apply(&notification(&format!("n{i}"), 1_000), 0);
        }
        assert_eq!(bus.notifications.len(), MAX_NOTIFICATIONS);
        assert_eq!(
            bus.notifications.back().unwrap().title,
            format!("n{}", MAX_NOTIFICATIONS + 2),
            "notifications drop from the front"
        );
    }

    #[test]
    fn staff_mods_track_enable_and_disable() {
        let mut bus = ApolloEventBus::new();
        bus.apply(
            &ApolloAnyMessage::StaffMod(StaffModMessage::Enable(EnableStaffMods {
                staff_mods: vec![1, 3],
                enabled_by_default: true,
            })),
            0,
        );
        assert_eq!(bus.staff_mods, BTreeSet::from([1, 3]));
        bus.apply(
            &ApolloAnyMessage::StaffMod(StaffModMessage::Disable(DisableStaffMods {
                staff_mods: vec![3],
            })),
            0,
        );
        assert_eq!(bus.staff_mods, BTreeSet::from([1]));
    }

    #[test]
    fn ignored_messages_leave_views_alone() {
        let mut bus = ApolloEventBus::new();
        bus.apply(&beam("a", 1), 0);
        bus.apply(&cooldown("dash", 1_000), 0);
        let before = bus.snapshot();

        for message in [
            ApolloAnyMessage::Waypoint(ApolloMessage::Reset),
            ApolloAnyMessage::Title(TitleMessage::Reset),
            ApolloAnyMessage::PlayerWorld(UpdatePlayerWorld::default()),
            ApolloAnyMessage::PlayerHandshake(Default::default()),
            unsupported(),
        ] {
            bus.apply(&message, 1_000);
        }

        let after = bus.snapshot();
        assert_eq!(after.beams, before.beams);
        assert_eq!(after.cooldowns, before.cooldowns);
        assert_eq!(after.notifications, before.notifications);
        assert_eq!(after.team, before.team);
        assert_eq!(after.staff_mods, before.staff_mods);
        assert_eq!(after.configurable, before.configurable);
    }

    #[test]
    fn summary_counts_queue_and_views() {
        let mut bus = ApolloEventBus::new();
        bus.push(unsupported(), 0);
        bus.apply(&beam("a", 1), 0);
        bus.apply(&cooldown("c", 100), 0);
        let summary = bus.summary();
        assert!(summary.starts_with("apollo bus events=1"), "{summary}");
        assert!(summary.contains("beams=1"), "{summary}");
        assert!(summary.contains("cooldowns=1"), "{summary}");
        assert!(summary.contains("team=0"), "{summary}");
    }

    #[test]
    fn snapshot_round_trips_through_json() {
        let mut bus = ApolloEventBus::new();
        bus.push(unsupported(), 1_234);
        bus.apply(&beam("beacon", 5), 1_000);
        bus.apply(&cooldown("dash", 2_000), 1_000);
        bus.apply(&notification("hub", 500), 1_000);
        bus.apply(&team_update(vec![team_member("Alice", 1)]), 1_000);
        bus.apply(&configurable_settings("waypoints", true, 2), 1_000);
        bus.apply(
            &ApolloAnyMessage::StaffMod(StaffModMessage::Enable(EnableStaffMods {
                staff_mods: vec![2],
                enabled_by_default: false,
            })),
            1_000,
        );

        let snapshot = bus.snapshot();
        assert_eq!(snapshot.queued_events, 1);
        assert!(snapshot.last_event.as_deref().unwrap().contains("unsupported"));

        let json = serde_json::to_string(&snapshot).unwrap();
        assert!(json.contains("\"queuedEvents\""), "{json}");
        let decoded: ApolloEventBusSnapshot = serde_json::from_str(&json).unwrap();
        assert_eq!(decoded, snapshot);
    }
}
