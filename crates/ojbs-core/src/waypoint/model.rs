//! Lunar's waypoint data model.
//!
//! Mirrors `GuiHandler2` (the waypoint) and `GuiHandler` (the group) from Lunar's
//! `framework/feature/waypoints` package, including the fields that only appear in the
//! installed v44 `waypoints.json` (`id`, `unremovable`, `type`, group `dimension`/`type`).
//!
//! Two defaults are traps and are kept exactly:
//!
//! - `handled_by_server` defaults to **true** (Apollo pins are never persisted); the JSON
//!   loader and the quick-add path explicitly clear it.
//! - `dimension` defaults to [`ALL_DIMENSIONS`] (`-999`), which renders in every dimension.

use serde::{Deserialize, Deserializer, Serialize};

use crate::waypoints::{new_id, now_ms, ColorValue, Location, RenderConfig, ALL_DIMENSIONS, DEFAULT_ICON};

/// Waypoint `type` values seen in real files.
pub const WAYPOINT_TYPE: &str = "waypoint";
pub const DEATH_TYPE: &str = "death";
/// `type` on an Apollo-provided pin.
pub const SERVER_TYPE: &str = "server";
/// `type` on a group object.
pub const GROUP_TYPE: &str = "group";

/// Treat an explicit JSON `null` as the field's default. Missing fields are covered by the
/// container-level `#[serde(default)]`.
fn null_as_default<'de, D, T>(deserializer: D) -> Result<T, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de> + Default,
{
    Ok(Option::<T>::deserialize(deserializer)?.unwrap_or_default())
}

fn is_false(value: &bool) -> bool {
    !*value
}

/// One waypoint (`GuiHandler2`).
///
/// The live `distance` field is not stored: it is recomputed every tick from the camera and
/// exposed as [`Waypoint::distance_to`] instead.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Waypoint {
    pub id: String,
    /// Display name; also the key inside a world map, so it is unique per server/world.
    #[serde(deserialize_with = "null_as_default")]
    pub name: String,
    #[serde(deserialize_with = "null_as_default")]
    pub location: Location,
    /// World folder name (`"world"`, `"world_the_end"`, …).
    #[serde(deserialize_with = "null_as_default")]
    pub world: String,
    /// Dimension id; [`ALL_DIMENSIONS`] means every dimension.
    pub dimension: i32,
    /// SkyBlock island (map value string, `"None"` when unset).
    #[serde(rename = "skyBlockLocation", deserialize_with = "null_as_default")]
    pub skyblock_location: String,
    /// Only render on the matching SkyBlock island.
    #[serde(rename = "isSkyBlockWaypoint")]
    pub is_skyblock_waypoint: bool,
    /// Created on death; gated by the death-waypoint option.
    pub is_death_waypoint: bool,
    /// Dimension key for modded dimensions (written only outside dimension ids -1..=1).
    pub custom_dimension_key: Option<String>,
    pub visible: bool,
    /// Apollo `prevent_removal`: the UI delete is refused.
    pub forced: bool,
    /// Server key (`mp:…`, `sp:…`, `realms`, `hostedworld:…`).
    #[serde(deserialize_with = "null_as_default")]
    pub server: String,
    /// True for Apollo pins. Never written to `waypoints.json` (skipped when false, and
    /// server-handled waypoints are filtered out before a save).
    #[serde(default, skip_serializing_if = "is_false")]
    pub handled_by_server: bool,
    pub added_at_ms: u64,
    pub sort_index: i32,
    pub group_id: Option<String>,
    pub group_index: i32,
    #[serde(deserialize_with = "null_as_default")]
    pub render_config: RenderConfig,
    /// Local "cannot be deleted" flag (the real v44 file has it next to `forced`).
    pub unremovable: bool,
    /// `waypoint` / `death` / `server` / whatever a newer client wrote.
    #[serde(rename = "type", deserialize_with = "null_as_default")]
    pub kind: String,
}

impl Default for Waypoint {
    fn default() -> Self {
        Self {
            id: new_id(),
            name: String::new(),
            location: Location::default(),
            world: String::new(),
            dimension: ALL_DIMENSIONS,
            skyblock_location: "None".to_string(),
            is_skyblock_waypoint: false,
            is_death_waypoint: false,
            custom_dimension_key: None,
            visible: true,
            forced: false,
            server: String::new(),
            // Apollo pins are the default: a local waypoint must opt out explicitly.
            handled_by_server: true,
            added_at_ms: now_ms(),
            sort_index: -1,
            group_id: None,
            group_index: -1,
            render_config: RenderConfig::default(),
            unremovable: false,
            kind: WAYPOINT_TYPE.to_string(),
        }
    }
}

impl Waypoint {
    /// A locally owned waypoint (persisted).
    pub fn local(
        name: impl Into<String>,
        location: Location,
        dimension: i32,
        server: impl Into<String>,
    ) -> Self {
        Self {
            name: name.into(),
            location,
            dimension,
            server: server.into(),
            handled_by_server: false,
            ..Self::default()
        }
    }

    /// A server-provided waypoint (never persisted).
    pub fn server_handled(
        name: impl Into<String>,
        location: Location,
        dimension: i32,
        server: impl Into<String>,
    ) -> Self {
        Self {
            name: name.into(),
            location,
            dimension,
            server: server.into(),
            handled_by_server: true,
            kind: SERVER_TYPE.to_string(),
            ..Self::default()
        }
    }

    pub fn with_world(mut self, world: impl Into<String>) -> Self {
        self.world = world.into();
        self
    }

    pub fn with_color(mut self, argb: u32) -> Self {
        self.render_config.color = Some(ColorValue::new(argb));
        self
    }

    pub fn with_group(mut self, group_id: impl Into<String>) -> Self {
        self.group_id = Some(group_id.into());
        self
    }

    /// ARGB colour, when one is configured.
    pub fn color(&self) -> Option<u32> {
        self.render_config.color.as_ref().map(|c| c.value)
    }

    /// First character of the name uppercased; `"W"` for an empty name.
    pub fn label(&self) -> String {
        match self.name.chars().next() {
            Some(first) => first.to_uppercase().collect(),
            None => "W".to_string(),
        }
    }

    /// The loose world check used for duplicate detection (`world` empty matches anything).
    pub fn matches_world(&self, world: &str) -> bool {
        world.is_empty() || self.world.is_empty() || self.world == world
    }

    /// The render gate, without the SkyBlock island checks this repo does not model.
    pub fn should_render(
        &self,
        current_server: &str,
        current_world: &str,
        current_dimension: i32,
        death_waypoints_enabled: bool,
    ) -> bool {
        self.visible
            && self.matches_world(current_world)
            && (self.dimension == ALL_DIMENSIONS || self.dimension == current_dimension)
            && (self.is_skyblock_waypoint || self.server == current_server)
            && (!self.is_death_waypoint || death_waypoints_enabled)
    }

    /// Distance in blocks from this waypoint to `other`.
    pub fn distance_to(&self, other: &Location) -> f64 {
        self.location.distance_sq(other).sqrt()
    }

    /// Snap to the centre of the block (Apollo sends integer block coordinates).
    pub fn centred_in_block(mut self) -> Self {
        self.location.x += 0.5;
        self.location.z += 0.5;
        self
    }

    /// Whether the delete action may remove this waypoint.
    pub fn is_removable(&self) -> bool {
        !self.forced && !self.unremovable
    }

    /// Icon default for a waypoint with no render config icon.
    pub fn icon_or_default(&self) -> &str {
        if self.render_config.icon.is_empty() {
            DEFAULT_ICON
        } else {
            self.render_config.icon.as_str()
        }
    }
}

/// A waypoint group (`GuiHandler`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct WaypointGroup {
    pub id: String,
    pub name: String,
    /// Server the group belongs to; empty means every server.
    #[serde(deserialize_with = "null_as_default")]
    pub server: String,
    pub world: String,
    /// [`ALL_DIMENSIONS`] means every dimension.
    pub dimension: i32,
    pub visible: bool,
    pub sort_index: i32,
    pub is_default: bool,
    pub added_at_ms: u64,
    pub is_ordered: bool,
    pub render_config: RenderConfig,
    pub render_options_override_members: bool,
    #[serde(rename = "type", deserialize_with = "null_as_default")]
    pub kind: String,
}

impl Default for WaypointGroup {
    fn default() -> Self {
        Self {
            id: new_id(),
            name: "Group".to_string(),
            server: String::new(),
            world: String::new(),
            dimension: ALL_DIMENSIONS,
            visible: true,
            sort_index: -1,
            is_default: false,
            added_at_ms: now_ms(),
            is_ordered: false,
            render_config: RenderConfig::default(),
            render_options_override_members: false,
            kind: GROUP_TYPE.to_string(),
        }
    }
}

impl WaypointGroup {
    pub fn new(name: impl Into<String>, server: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            server: server.into(),
            ..Self::default()
        }
    }

    pub fn with_color(mut self, argb: u32) -> Self {
        self.render_config.color = Some(ColorValue::new(argb));
        self
    }

    /// Ordering key: manual sort index first, then creation time, then name.
    pub fn sort_key(&self) -> (i32, u64, &str) {
        (self.sort_index, self.added_at_ms, self.name.as_str())
    }

    /// Whether this group applies to `server` / `dimension`.
    pub fn applies_to(&self, server: &str, dimension: i32) -> bool {
        (self.server.is_empty() || self.server == server)
            && (self.dimension == ALL_DIMENSIONS || self.dimension == dimension)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_match_lunar_traps() {
        let wp = Waypoint::default();
        assert!(wp.handled_by_server, "server-handled defaults to true");
        assert_eq!(wp.dimension, ALL_DIMENSIONS);
        assert!(wp.visible);
        assert_eq!(wp.sort_index, -1);
        assert_eq!(wp.group_index, -1);
        assert_eq!(wp.kind, WAYPOINT_TYPE);
        assert!(wp.added_at_ms > 0);
        assert_eq!(wp.skyblock_location, "None");
        assert_eq!(wp.label(), "W");

        let local = Waypoint::local("Home", Location::new(1.0, 2.0, 3.0), 0, "sp:world");
        assert!(!local.handled_by_server);
        let server = Waypoint::server_handled("Pin", Location::new(0.0, 0.0, 0.0), 0, "mp:a.b");
        assert!(server.handled_by_server);
        assert_eq!(server.kind, SERVER_TYPE);
    }

    #[test]
    fn label_and_render_gate() {
        let mut wp = Waypoint::local("home", Location::new(0.0, 64.0, 0.0), 0, "mp:a.b");
        assert_eq!(wp.label(), "H");
        assert!(wp.should_render("mp:a.b", "world", 0, true));
        // Other server, other dimension, hidden, death gate.
        assert!(!wp.should_render("mp:other", "world", 0, true));
        assert!(!wp.should_render("mp:a.b", "world", -1, true));
        wp.dimension = ALL_DIMENSIONS;
        assert!(wp.should_render("mp:a.b", "world", -1, true));
        wp.visible = false;
        assert!(!wp.should_render("mp:a.b", "world", 0, true));
        wp.visible = true;
        wp.is_death_waypoint = true;
        assert!(!wp.should_render("mp:a.b", "world", 0, false));
        assert!(wp.should_render("mp:a.b", "world", 0, true));
        // Empty world on either side matches.
        wp.world = "world".into();
        assert!(wp.matches_world(""));
        assert!(!wp.matches_world("world_nether"));
    }

    #[test]
    fn block_centre_and_removability() {
        let wp = Waypoint::local("x", Location::new(10.0, 64.0, -3.0), 0, "sp:w")
            .centred_in_block();
        assert_eq!(wp.location, Location::new(10.5, 64.0, -2.5));
        assert!(wp.is_removable());
        let mut forced = wp.clone();
        forced.forced = true;
        assert!(!forced.is_removable());
        let mut unremovable = wp;
        unremovable.unremovable = true;
        assert!(!unremovable.is_removable());
    }

    #[test]
    fn group_ordering_and_applicability() {
        let mut group = WaypointGroup::new("Deaths", "mp:a.b");
        group.sort_index = 2;
        let other = WaypointGroup::new("Base", "mp:a.b");
        assert!(other.sort_key() < group.sort_key());
        assert!(group.applies_to("mp:a.b", 0));
        assert!(!group.applies_to("mp:other", 0));
        group.dimension = 0;
        assert!(!group.applies_to("mp:a.b", -1));
    }
}
