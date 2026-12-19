//! The Lunar Rewind packet registry, group 0.
//!
//! The id on disk is the ordinal into this table, not a Minecraft packet id.
//! Entry 1, `RawNetwork`, is the generic carrier: it holds a real MC packet
//! (id + body + direction + state) and is what makes the world render. The
//! other 49 entries are Lunar client events (HUD, modules, cosmetics, input),
//! so a replay can reproduce the client without a server.
//!
//! Upstream `.mcpr` uses ReplayStudio's per-protocol registry instead, which
//! this crate does not model: an `.mcpr` packet id is reported raw.

use std::borrow::Cow;
use std::collections::BTreeMap;
use std::fmt;

/// Ordinal of `TickMarker`: the timeline event.
pub const TICK_MARKER: i32 = 0;
/// Ordinal of `RawNetwork`: the Minecraft packet carrier.
pub const RAW_NETWORK: i32 = 1;
/// Entries in the group-0 registry.
pub const LUNAR_EVENT_COUNT: usize = 50;

/// Coarse category of an event, for reporting and for skipping whole classes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum EventKind {
    /// Timeline bookkeeping (`TickMarker`).
    Marker,
    /// A Minecraft packet inside `RawNetwork`.
    Network,
    /// Camera/player transform.
    Transform,
    /// Snapshot boundary or load.
    Snapshot,
    /// Player state: held item, sprinting, animation.
    Player,
    /// Keyboard/mouse/movement input.
    Input,
    /// Screen, chat, inventory, cursor.
    Ui,
    /// A click on the world or an entity.
    Interaction,
    /// World-level state: border, holograms, waypoints, level reset.
    World,
    /// Resource-pack plumbing.
    Pack,
    /// Lunar module/config/option events.
    Client,
    /// Session metadata and protocol handshakes.
    Meta,
}

impl EventKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Marker => "marker",
            Self::Network => "network",
            Self::Transform => "transform",
            Self::Snapshot => "snapshot",
            Self::Player => "player",
            Self::Input => "input",
            Self::Ui => "ui",
            Self::Interaction => "interaction",
            Self::World => "world",
            Self::Pack => "pack",
            Self::Client => "client",
            Self::Meta => "meta",
        }
    }
}

impl fmt::Display for EventKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// One registry row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EventInfo {
    pub id: i32,
    pub name: &'static str,
    pub kind: EventKind,
}

const fn row(id: i32, name: &'static str, kind: EventKind) -> EventInfo {
    EventInfo { id, name, kind }
}

/// The 50 group-0 entries, in ordinal order.
pub static LUNAR_EVENTS: [EventInfo; LUNAR_EVENT_COUNT] = [
    row(0, "TickMarker", EventKind::Marker),
    row(1, "RawNetwork", EventKind::Network),
    row(2, "Position", EventKind::Transform),
    row(3, "RelativePosition", EventKind::Transform),
    row(4, "Look", EventKind::Transform),
    row(5, "SnapshotStart", EventKind::Snapshot),
    row(6, "SnapshotEnd", EventKind::Snapshot),
    row(7, "HeldItem", EventKind::Player),
    row(8, "SwingHand", EventKind::Player),
    row(9, "SetSprinting", EventKind::Player),
    row(10, "OpenInventory", EventKind::Ui),
    row(11, "OpenChat", EventKind::Ui),
    row(12, "CloseScreen", EventKind::Ui),
    row(13, "MovementInput", EventKind::Input),
    row(14, "ScreenAlignment", EventKind::Ui),
    row(15, "CursorPosition", EventKind::Ui),
    row(16, "MouseInput", EventKind::Input),
    row(17, "Nameplate", EventKind::Ui),
    row(18, "PlayerAnimation", EventKind::Player),
    row(19, "UseItemOnBlock", EventKind::Interaction),
    row(20, "UseItem", EventKind::Interaction),
    row(21, "SetPaused", EventKind::Marker),
    row(22, "StartUsingItem", EventKind::Player),
    row(23, "StopUsingItem", EventKind::Player),
    row(24, "ResetLevel", EventKind::World),
    row(25, "ServerPack", EventKind::Pack),
    row(26, "ProtobufMessage", EventKind::Meta),
    row(27, "Keybind", EventKind::Input),
    row(28, "SettingValue", EventKind::Client),
    row(29, "ModuleConfig", EventKind::Client),
    row(30, "ButtonState", EventKind::Client),
    row(31, "HudPosition", EventKind::Client),
    row(32, "Disconnect", EventKind::Meta),
    row(33, "MouseWheel", EventKind::Input),
    row(34, "PickBlock", EventKind::Interaction),
    row(35, "DropItem", EventKind::Interaction),
    row(36, "MessageSignature", EventKind::Meta),
    row(37, "WorldBorder", EventKind::World),
    row(38, "ServerHologram", EventKind::World),
    row(39, "Waypoint", EventKind::World),
    row(40, "Beam", EventKind::World),
    row(41, "ClientPack", EventKind::Pack),
    row(42, "ServerSettingOverride", EventKind::Client),
    row(43, "AttackStrength", EventKind::Player),
    row(44, "Location", EventKind::World),
    row(45, "SnapshotLoad", EventKind::Snapshot),
    row(46, "Attack", EventKind::Interaction),
    row(47, "HypixelLocation", EventKind::World),
    row(48, "ClickHandler", EventKind::Interaction),
    row(49, "ItemSwap", EventKind::Player),
];

/// Look up one group-0 entry.
pub fn lookup(id: i32) -> Option<&'static EventInfo> {
    usize::try_from(id)
        .ok()
        .and_then(|index| LUNAR_EVENTS.get(index))
}

/// `RawNetwork` for a known id, `Unknown(<id>)` otherwise.
pub fn name_of(id: i32) -> Cow<'static, str> {
    match lookup(id) {
        Some(info) => Cow::Borrowed(info.name),
        None => Cow::Owned(format!("Unknown({id})")),
    }
}

/// Ordinal for a registry name.
pub fn id_of(name: &str) -> Option<i32> {
    LUNAR_EVENTS
        .iter()
        .find(|info| info.name == name)
        .map(|info| info.id)
}

/// An extensible id -> (name, kind) model.
///
/// [`EventRegistry::lunar`] is the group-0 table. The map exists so a caller can
/// layer a newer recorder's table on top without editing the static one, and so
/// an unknown id still resolves to something printable.
#[derive(Debug, Clone, Default)]
pub struct EventRegistry {
    entries: BTreeMap<i32, (String, EventKind)>,
}

impl EventRegistry {
    /// An empty registry.
    pub fn new() -> Self {
        Self::default()
    }

    /// The 50-entry group-0 table.
    pub fn lunar() -> Self {
        let mut entries = BTreeMap::new();
        for info in LUNAR_EVENTS.iter() {
            entries.insert(info.id, (info.name.to_owned(), info.kind));
        }
        Self { entries }
    }

    pub fn insert(&mut self, id: i32, name: impl Into<String>, kind: EventKind) {
        self.entries.insert(id, (name.into(), kind));
    }

    pub fn get(&self, id: i32) -> Option<(&str, EventKind)> {
        self.entries.get(&id).map(|(name, kind)| (name.as_str(), *kind))
    }

    pub fn name(&self, id: i32) -> Cow<'static, str> {
        match self.entries.get(&id) {
            Some((name, _)) => Cow::Owned(name.clone()),
            None => Cow::Owned(format!("Unknown({id})")),
        }
    }

    pub fn kind(&self, id: i32) -> Option<EventKind> {
        self.entries.get(&id).map(|(_, kind)| *kind)
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Ids in ordinal order.
    pub fn ids(&self) -> impl Iterator<Item = i32> + '_ {
        self.entries.keys().copied()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn table_is_fifty_entries_in_ordinal_order() {
        assert_eq!(LUNAR_EVENTS.len(), LUNAR_EVENT_COUNT);
        for (index, info) in LUNAR_EVENTS.iter().enumerate() {
            assert_eq!(info.id, index as i32, "row {index} is {}", info.name);
        }
    }

    #[test]
    fn named_entries_match_the_re_table() {
        let expected = [
            (0, "TickMarker"),
            (1, "RawNetwork"),
            (2, "Position"),
            (3, "RelativePosition"),
            (4, "Look"),
            (5, "SnapshotStart"),
            (6, "SnapshotEnd"),
            (7, "HeldItem"),
            (21, "SetPaused"),
            (26, "ProtobufMessage"),
            (41, "ClientPack"),
            (45, "SnapshotLoad"),
            (49, "ItemSwap"),
        ];
        for (id, name) in expected {
            assert_eq!(name_of(id), name, "id {id}");
            assert_eq!(id_of(name), Some(id), "{name}");
            assert_eq!(lookup(id).unwrap().name, name);
        }
    }

    #[test]
    fn raw_network_and_tick_marker_are_where_the_reader_expects_them() {
        assert_eq!(LUNAR_EVENTS[TICK_MARKER as usize].name, "TickMarker");
        assert_eq!(LUNAR_EVENTS[RAW_NETWORK as usize].name, "RawNetwork");
        assert_eq!(lookup(RAW_NETWORK).unwrap().kind, EventKind::Network);
    }

    #[test]
    fn unknown_ids_do_not_panic() {
        assert_eq!(name_of(50), "Unknown(50)");
        assert_eq!(name_of(-1), "Unknown(-1)");
        assert!(lookup(i32::MAX).is_none());
    }

    #[test]
    fn the_owned_registry_mirrors_and_extends() {
        let mut registry = EventRegistry::lunar();
        assert_eq!(registry.len(), 50);
        assert_eq!(registry.name(1), "RawNetwork");
        assert_eq!(registry.kind(1), Some(EventKind::Network));

        registry.insert(60, "Custom", EventKind::Client);
        assert_eq!(registry.name(60), "Custom");
        assert_eq!(registry.len(), 51);
        assert_eq!(registry.ids().count(), 51);
        assert_eq!(registry.name(99), "Unknown(99)");
        assert!(EventRegistry::new().is_empty());
    }
}
