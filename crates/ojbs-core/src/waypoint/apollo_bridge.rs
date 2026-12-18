//! Apollo server-waypoint binding.
//!
//! Lunar's `WaypointApolloHandler` subscribes to the five waypoint messages and keeps the
//! pins in the same live set as local waypoints, flagged `handledByServer = true`, so a save
//! never writes them. This bridge wraps the codec state machine in
//! [`crate::apollo::ApolloWaypoints`] and maps each decoded pin onto the [`Waypoint`] model:
//!
//! - `Display` → insert/replace by name, at the **block centre** (`x + 0.5`, `y`, `z + 0.5`),
//!   `visible = !hidden`, `forced = prevent_removal`, `handled_by_server = true`.
//! - `Show` / `Hide` → toggle `visible`.
//! - `Remove` → delete by name (server-handled only); a `forced` pin refuses a UI delete.
//! - `Reset` → clear every pin.
//!
//! `onEnable` **and** `onDisable` both drop every server pin in Lunar, so [`enable`] and
//! [`disable`] both clear here too. Messages arriving while disabled are ignored.
//!
//! [`enable`]: ApolloWaypointBridge::enable
//! [`disable`]: ApolloWaypointBridge::disable

use crate::apollo::{
    ApolloAnyMessage, ApolloMessage, ApolloWaypointSnapshot, ApolloWaypoints, DisplayWaypoint,
};

use super::model::{Waypoint, SERVER_TYPE};
use super::store::LunarWaypointStore;
use crate::waypoints::{ColorValue, Location, RenderConfig};

/// Binds the Apollo waypoint messages to the waypoint model.
#[derive(Debug, Clone)]
pub struct ApolloWaypointBridge {
    enabled: bool,
    /// Current server key stamped on pins (`mp:…`, `sp:…`, `realms`, `hostedworld:…`).
    server: String,
    state: ApolloWaypoints,
}

impl Default for ApolloWaypointBridge {
    fn default() -> Self {
        Self::new("")
    }
}

impl ApolloWaypointBridge {
    pub fn new(server: impl Into<String>) -> Self {
        Self {
            enabled: true,
            server: server.into(),
            state: ApolloWaypoints::new(),
        }
    }

    pub fn is_enabled(&self) -> bool {
        self.enabled
    }

    pub fn server(&self) -> &str {
        &self.server
    }

    pub fn set_server(&mut self, server: impl Into<String>) {
        self.server = server.into();
    }

    /// Module enabled: drop the pins left over from the previous session (Lunar clears on
    /// enable as well as on disable). Returns `true` when anything changed.
    pub fn enable(&mut self) -> bool {
        let changed = !self.enabled || !self.state.is_empty();
        self.enabled = true;
        self.state = ApolloWaypoints::new();
        changed
    }

    /// Module disabled: drop every server pin. Returns `true` when pins were dropped.
    pub fn disable(&mut self) -> bool {
        let changed = self.enabled || !self.state.is_empty();
        self.enabled = false;
        self.state = ApolloWaypoints::new();
        changed
    }

    /// Apply one decoded waypoint message. Ignored (returns `false`) while disabled.
    pub fn apply(&mut self, message: &ApolloMessage) -> bool {
        if !self.enabled {
            return false;
        }
        self.state.apply(message)
    }

    /// Apply a message from the full Apollo decoder; non-waypoint messages are ignored.
    pub fn apply_any(&mut self, message: &ApolloAnyMessage) -> bool {
        match message.as_waypoint() {
            Some(message) => self.apply(message),
            None => false,
        }
    }

    /// Raw codec state (keeps the Apollo-only text style fields the model drops).
    pub fn state(&self) -> &ApolloWaypoints {
        &self.state
    }

    /// The raw Apollo pin for `name`, when one exists.
    pub fn display(&self, name: &str) -> Option<&DisplayWaypoint> {
        self.state.get(name)
    }

    /// Every pin as a [`Waypoint`], hidden ones included.
    pub fn waypoints(&self) -> Vec<Waypoint> {
        self.state
            .list()
            .iter()
            .map(|display| self.to_waypoint(display))
            .collect()
    }

    /// Pins that should render (`visible = !hidden`).
    pub fn visible_waypoints(&self) -> Vec<Waypoint> {
        self.waypoints().into_iter().filter(|wp| wp.visible).collect()
    }

    /// UI delete: refuses `forced` (`prevent_removal`) pins, removes the rest.
    pub fn remove(&mut self, name: &str) -> bool {
        match self.state.get(name) {
            Some(display) if display.prevent_removal => false,
            Some(_) => self.state.apply(&ApolloMessage::Remove(name.to_string())),
            None => false,
        }
    }

    /// Clear every pin (`ResetWaypointsMessage`).
    pub fn reset(&mut self) -> bool {
        self.state.apply(&ApolloMessage::Reset)
    }

    /// Merge the pins into a store's live set. They keep `handled_by_server = true`, so a
    /// later save drops them again. Returns how many were merged.
    pub fn merge_into(&self, store: &mut LunarWaypointStore) -> usize {
        store.apply_apollo_pins(&self.waypoints())
    }

    pub fn snapshot(&self) -> ApolloWaypointSnapshot {
        self.state.snapshot()
    }

    pub fn restore(&mut self, snapshot: &ApolloWaypointSnapshot) {
        self.state = ApolloWaypoints::restore(snapshot);
    }

    pub fn len(&self) -> usize {
        self.state.len()
    }

    pub fn is_empty(&self) -> bool {
        self.state.is_empty()
    }

    pub fn to_waypoint(&self, display: &DisplayWaypoint) -> Waypoint {
        waypoint_from_display(display, &self.server)
    }
}

/// Convert an Apollo `DisplayWaypointMessage` into the waypoint model.
///
/// The message carries block coordinates; the waypoint sits at the centre of that block.
pub fn waypoint_from_display(display: &DisplayWaypoint, server: &str) -> Waypoint {
    let dimension = display.dimension();
    let world = display.location.world.clone();
    let mut render = RenderConfig {
        show_beam: display.show_beam,
        highlight_block: display.highlight_block,
        ..RenderConfig::default()
    };
    if let Some(color) = display.color {
        render.color = Some(ColorValue::new(color));
    }
    if let Some(style) = &display.style {
        render.show_text = style.show_text;
        render.show_distance = style.show_distance;
    }
    Waypoint {
        name: display.name.clone(),
        location: Location::new(
            display.location.x as f64 + 0.5,
            display.location.y as f64,
            display.location.z as f64 + 0.5,
        ),
        world: world.clone(),
        dimension,
        // Apollo block locations only carry vanilla dimension ids (-1..=1); a modded
        // dimension key is written by the disk format instead.
        custom_dimension_key: None,
        visible: !display.hidden,
        forced: display.prevent_removal,
        server: server.to_string(),
        handled_by_server: true,
        kind: SERVER_TYPE.to_string(),
        render_config: render,
        ..Waypoint::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::apollo::{BlockLocation, WaypointTextStyle};
    use crate::waypoint::store::RemoveOutcome;
    use crate::waypoints::ALL_DIMENSIONS;

    fn display(name: &str, x: i32, y: i32, z: i32) -> DisplayWaypoint {
        DisplayWaypoint {
            name: name.to_string(),
            location: BlockLocation {
                world: "world".to_string(),
                x,
                y,
                z,
            },
            color: Some(0xFF11_2233),
            prevent_removal: false,
            hidden: false,
            show_beam: true,
            highlight_block: true,
            highlight_block_line_width: 2.0,
            style: Some(WaypointTextStyle {
                show_text: true,
                show_distance: false,
                ..WaypointTextStyle::default()
            }),
        }
    }

    #[test]
    fn binds_display_show_hide_remove_reset() {
        let mut bridge = ApolloWaypointBridge::new("mp:example.org");
        assert!(bridge.apply(&ApolloMessage::Display(display("Spawn", 10, 64, -3))));
        let pin = bridge.waypoints().pop().unwrap();
        // Block centre, ARGB colour, style flags, server stamp, server-handled.
        assert_eq!(pin.location, Location::new(10.5, 64.0, -2.5));
        assert_eq!(pin.dimension, 0);
        assert_eq!(pin.color(), Some(0xFF11_2233));
        assert_eq!(pin.server, "mp:example.org");
        assert!(pin.handled_by_server);
        assert!(pin.visible);
        assert!(pin.render_config.show_beam && pin.render_config.highlight_block);
        assert!(pin.render_config.show_text);
        assert!(!pin.render_config.show_distance, "style overrides the default");
        assert_eq!(pin.kind, SERVER_TYPE);
        assert_eq!(bridge.len(), 1);

        // Display with the same name replaces.
        assert!(bridge.apply(&ApolloMessage::Display(display("Spawn", 1, 2, 3))));
        assert_eq!(bridge.len(), 1);
        assert_eq!(bridge.waypoints()[0].location, Location::new(1.5, 2.0, 3.5));

        // Hide / show toggle visible.
        assert!(bridge.apply(&ApolloMessage::Hide("Spawn".into())));
        assert!(!bridge.waypoints()[0].visible);
        assert!(bridge.visible_waypoints().is_empty());
        assert!(bridge.apply(&ApolloMessage::Show("Spawn".into())));
        assert!(bridge.waypoints()[0].visible);

        // Remove by name, then reset.
        assert!(bridge.apply(&ApolloMessage::Remove("Spawn".into())));
        assert!(bridge.is_empty());
        bridge.apply(&ApolloMessage::Display(display("A", 0, 0, 0)));
        bridge.apply(&ApolloMessage::Display(display("B", 1, 0, 0)));
        assert!(bridge.apply(&ApolloMessage::Reset));
        assert!(bridge.is_empty());
        assert!(!bridge.apply(&ApolloMessage::Reset), "nothing left to clear");
        assert!(!bridge.apply(&ApolloMessage::Show("missing".into())));
    }

    #[test]
    fn forced_pins_refuse_a_ui_delete() {
        let mut bridge = ApolloWaypointBridge::new("mp:a.b");
        let mut forced = display("Protected", 0, 0, 0);
        forced.prevent_removal = true;
        forced.hidden = true;
        bridge.apply(&ApolloMessage::Display(forced));
        let pin = bridge.waypoints().pop().unwrap();
        assert!(pin.forced);
        assert!(!pin.visible);
        assert!(!pin.is_removable());
        assert!(!bridge.remove("Protected"), "forced pins refuse removal");
        assert_eq!(bridge.len(), 1);
        // A normal pin goes.
        bridge.apply(&ApolloMessage::Display(display("Normal", 0, 0, 0)));
        assert!(bridge.remove("Normal"));
        assert_eq!(bridge.len(), 1);
        assert!(!bridge.remove("Normal"));
    }

    #[test]
    fn enable_and_disable_clear_pins() {
        let mut bridge = ApolloWaypointBridge::new("mp:a.b");
        bridge.apply(&ApolloMessage::Display(display("Pin", 0, 0, 0)));
        assert!(bridge.disable());
        assert!(bridge.is_empty());
        assert!(!bridge.is_enabled());
        assert!(!bridge.disable(), "already disabled and empty");
        // Messages are ignored while disabled.
        assert!(!bridge.apply(&ApolloMessage::Display(display("Pin", 0, 0, 0))));
        assert!(bridge.is_empty());
        assert!(bridge.enable());
        assert!(bridge.is_enabled());
        bridge.apply(&ApolloMessage::Display(display("Pin", 0, 0, 0)));
        assert!(bridge.enable(), "enable also clears leftovers");
        assert!(bridge.is_empty());
    }

    #[test]
    fn pins_merge_into_the_store_but_never_persist() {
        let mut bridge = ApolloWaypointBridge::new("mp:a.b");
        bridge.apply(&ApolloMessage::Display(display("Spawn", 4, 70, 4)));
        let mut store = LunarWaypointStore::default();
        store.insert(
            "mp:a.b",
            "world",
            Waypoint::local("Home", Location::new(0.0, 0.0, 0.0), 0, "mp:a.b"),
        );
        assert_eq!(bridge.merge_into(&mut store), 1);
        assert_eq!(store.total_waypoints(), 2);
        // Apollo pins are protected from the ordinary delete path when forced; here the
        // store removes it as a normal waypoint and the bridge keeps its own copy.
        assert!(matches!(
            store.remove_waypoint("mp:a.b", "world", "Spawn"),
            RemoveOutcome::Removed(_)
        ));
        bridge.merge_into(&mut store);
        let dir = std::env::temp_dir().join(format!("ojbs-apollo-bridge-{}", crate::waypoints::new_id()));
        let path = dir.join("waypoints.json");
        store.save(&path).unwrap();
        let reloaded = LunarWaypointStore::load(&path).unwrap();
        assert_eq!(reloaded.total_waypoints(), 1);
        assert!(reloaded.get("mp:a.b", "world", "Spawn").is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn dimensions_and_custom_keys() {
        let mut bridge = ApolloWaypointBridge::new("mp:a.b");
        let mut nether = display("Nether", 0, 0, 0);
        nether.location.world = "world_nether".into();
        bridge.apply(&ApolloMessage::Display(nether));
        assert_eq!(bridge.waypoints()[0].dimension, -1);
        // Apollo block locations only carry vanilla-sized dimension ids, so no modded
        // dimension key is written for them.
        assert_eq!(bridge.waypoints()[0].custom_dimension_key, None);

        let mut unknown = display("Unknown", 0, 0, 0);
        unknown.location.world = "minecraft:moon".into();
        bridge.apply(&ApolloMessage::Display(unknown));
        let pin = bridge.waypoints().into_iter().find(|w| w.name == "Unknown").unwrap();
        assert_eq!(pin.dimension, 0);
        assert_eq!(pin.custom_dimension_key, None);

        // The model keeps the key for modded dimensions loaded from disk.
        let mut modded = Waypoint::default();
        modded.dimension = 42;
        modded.custom_dimension_key = Some("minecraft:moon".into());
        assert_eq!(modded.dimension, 42);
        // A waypoint without a dimension filter is the model's own default.
        assert_eq!(Waypoint::default().dimension, ALL_DIMENSIONS);
    }

    #[test]
    fn any_message_binding() {
        let mut bridge = ApolloWaypointBridge::new("mp:a.b");
        let any = ApolloAnyMessage::Waypoint(ApolloMessage::Display(display("Pin", 0, 0, 0)));
        assert!(bridge.apply_any(&any));
        let unsupported = ApolloAnyMessage::Unsupported("x.y.Z".into());
        assert!(!bridge.apply_any(&unsupported));
        assert_eq!(bridge.len(), 1);
    }
}
