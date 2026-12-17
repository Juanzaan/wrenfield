//! Per-server / per-world waypoint store matching Lunar's `waypoints.json` on disk.
//!
//! Shape (verified against `qjiwccushmvpvl` and a real Lunar 44 file):
//! ```json
//! {
//!   "version": 44, "coreVersion": 4, "totalDeaths": 0, "sortIndex": 0,
//!   "groups": { "<uuid>": { ...WaypointGroup } },
//!   "waypoints": {
//!     "mp:example.org": {
//!       "world": { "<uuid>": { ...Waypoint } }
//!     }
//!   }
//! }
//! ```
//!
//! Server keys are `mp:<host>`, `sp:<save>`, `hostedworld:<name>` or `realms`. The world map
//! is keyed by world folder name. `dimension` lives on each waypoint (and group, `-999` = all
//! dimensions). Unknown fields are kept out of the struct; known fields default leniently so
//! Lunar files always load.

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::config::ConfigError;

pub const FORMAT_VERSION: u32 = 44;
pub const CORE_VERSION: u32 = 4;
/// Group dimension meaning "every dimension" (Lunar's death-group value).
pub const ALL_DIMENSIONS: i32 = -999;
pub const DEFAULT_ICON: &str = "PI_MAP_PIN_SOLID";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ColorValue {
    pub value: u32,
}

impl ColorValue {
    pub const fn new(argb: u32) -> Self {
        Self { value: argb }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct RenderConfig {
    pub show_beam: bool,
    pub show_text: bool,
    pub show_distance: bool,
    pub highlight_block: bool,
    pub icon: String,
    pub color: Option<ColorValue>,
}

impl Default for RenderConfig {
    fn default() -> Self {
        Self {
            show_beam: true,
            show_text: true,
            show_distance: true,
            highlight_block: false,
            icon: DEFAULT_ICON.to_string(),
            color: None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Location {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl Default for Location {
    fn default() -> Self {
        Self { x: 0.0, y: 0.0, z: 0.0 }
    }
}

impl Location {
    pub const fn new(x: f64, y: f64, z: f64) -> Self {
        Self { x, y, z }
    }

    pub fn distance_sq(&self, other: &Location) -> f64 {
        let dx = self.x - other.x;
        let dy = self.y - other.y;
        let dz = self.z - other.z;
        dx * dx + dy * dy + dz * dz
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Waypoint {
    pub id: String,
    pub name: String,
    pub added_at_ms: u64,
    pub icon: String,
    pub location: Location,
    pub dimension: i32,
    pub is_legacy_waypoint: bool,
    pub group_id: Option<String>,
    #[serde(rename = "isSkyBlockWaypoint")]
    pub is_skyblock_waypoint: bool,
    #[serde(rename = "skyBlockLocation")]
    pub skyblock_location: String,
    pub sort_index: i32,
    pub group_index: i32,
    pub visible: bool,
    pub unremovable: bool,
    pub render_config: RenderConfig,
    pub is_death_waypoint: bool,
    #[serde(rename = "type")]
    pub kind: String,
}

impl Default for Waypoint {
    fn default() -> Self {
        let now = now_ms();
        Self {
            id: new_id(),
            name: "Waypoint".to_string(),
            added_at_ms: now,
            icon: DEFAULT_ICON.to_string(),
            location: Location::default(),
            dimension: 0,
            is_legacy_waypoint: false,
            group_id: None,
            is_skyblock_waypoint: false,
            skyblock_location: "None".to_string(),
            sort_index: -1,
            group_index: -1,
            visible: true,
            unremovable: false,
            render_config: RenderConfig::default(),
            is_death_waypoint: false,
            kind: "waypoint".to_string(),
        }
    }
}

impl Waypoint {
    pub fn new(name: impl Into<String>, location: Location, dimension: i32) -> Self {
        Self {
            name: name.into(),
            location,
            dimension,
            ..Self::default()
        }
    }

    pub fn with_color(mut self, argb: u32) -> Self {
        self.render_config.color = Some(ColorValue::new(argb));
        self
    }

    pub fn with_kind(mut self, kind: impl Into<String>) -> Self {
        self.kind = kind.into();
        self
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct WaypointGroup {
    pub id: String,
    pub added_at_ms: u64,
    pub name: String,
    pub server: String,
    pub world: String,
    pub dimension: i32,
    pub sort_index: i32,
    pub visible: bool,
    pub is_default: bool,
    pub render_options_override_members: bool,
    pub render_config: RenderConfig,
    #[serde(rename = "type")]
    pub kind: String,
}

impl Default for WaypointGroup {
    fn default() -> Self {
        Self {
            id: new_id(),
            added_at_ms: now_ms(),
            name: "Group".to_string(),
            server: String::new(),
            world: String::new(),
            dimension: ALL_DIMENSIONS,
            sort_index: 0,
            visible: true,
            is_default: false,
            render_options_override_members: false,
            render_config: RenderConfig::default(),
            kind: "group".to_string(),
        }
    }
}

/// One server's worlds: `world folder -> (waypoint id -> waypoint)`.
pub type ServerData = BTreeMap<String, BTreeMap<String, Waypoint>>;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct WaypointStore {
    pub version: u32,
    pub core_version: u32,
    pub total_deaths: u32,
    pub sort_index: i32,
    pub groups: BTreeMap<String, WaypointGroup>,
    pub waypoints: BTreeMap<String, ServerData>,
}

impl Default for WaypointStore {
    fn default() -> Self {
        Self {
            version: FORMAT_VERSION,
            core_version: CORE_VERSION,
            total_deaths: 0,
            sort_index: 0,
            groups: BTreeMap::new(),
            waypoints: BTreeMap::new(),
        }
    }
}

/// Server key helpers matching Lunar's `mp:` / `sp:` / `hostedworld:` / `realms` prefixes.
pub fn server_key_mp(host: &str) -> String {
    format!("mp:{}", host.trim().to_ascii_lowercase())
}

pub fn server_key_sp(save_name: &str) -> String {
    format!("sp:{}", save_name.trim())
}

pub fn server_key_hosted(name: &str) -> String {
    format!("hostedworld:{}", name.trim())
}

pub fn realms_key() -> &'static str {
    "realms"
}

impl WaypointStore {
    pub fn from_json_str(text: &str) -> Result<Self, ConfigError> {
        let text = text.strip_prefix('\u{feff}').unwrap_or(text);
        let store: WaypointStore = serde_json::from_str(text)?;
        Ok(store)
    }

    pub fn load(path: &Path) -> Result<Self, ConfigError> {
        let text = fs::read_to_string(path)?;
        Self::from_json_str(&text)
    }

    /// Missing file is an empty store; malformed JSON is still an error.
    pub fn load_or_default(path: &Path) -> Result<Self, ConfigError> {
        match Self::load(path) {
            Ok(store) => Ok(store),
            Err(ConfigError::Io(e)) if e.kind() == io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(e),
        }
    }

    pub fn to_json_string(&self) -> String {
        let mut text = serde_json::to_string(self).expect("waypoint serialization cannot fail");
        text.push('\n');
        text
    }

    /// Atomic save: sibling `.tmp`, then rename over the target (creates parent dirs).
    pub fn save(&self, path: &Path) -> io::Result<()> {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent)?;
            }
        }
        let mut tmp = path.as_os_str().to_owned();
        tmp.push(".tmp");
        let tmp = PathBuf::from(tmp);
        fs::write(&tmp, self.to_json_string())?;
        fs::rename(&tmp, path)
    }

    /// Insert a waypoint under `server` / `world` (by id). Returns the id.
    pub fn insert(&mut self, server: &str, world: &str, waypoint: Waypoint) -> String {
        let id = waypoint.id.clone();
        self.waypoints
            .entry(server.to_string())
            .or_default()
            .entry(world.to_string())
            .or_default()
            .insert(id.clone(), waypoint);
        id
    }

    /// Chat-derived waypoint: adds unless a waypoint already sits within 1 block in the same
    /// dimension. `text` becomes the name when non-empty, otherwise a coordinate label.
    pub fn add_from_chat(
        &mut self,
        server: &str,
        world: &str,
        dimension: i32,
        location: Location,
        text: &str,
    ) -> Option<Waypoint> {
        let duplicate = self
            .list(server, world)
            .into_iter()
            .any(|wp| wp.dimension == dimension && wp.location.distance_sq(&location) <= 1.0);
        if duplicate {
            return None;
        }
        let name = {
            let trimmed = text.trim();
            if trimmed.is_empty() {
                format!("Waypoint {:.0}, {:.0}, {:.0}", location.x, location.y, location.z)
            } else {
                trimmed.to_string()
            }
        };
        let waypoint = Waypoint::new(name, location, dimension);
        self.insert(server, world, waypoint.clone());
        Some(waypoint)
    }

    pub fn list(&self, server: &str, world: &str) -> Vec<&Waypoint> {
        self.waypoints
            .get(server)
            .and_then(|data| data.get(world))
            .map(|map| map.values().collect())
            .unwrap_or_default()
    }

    pub fn get(&self, server: &str, world: &str, id: &str) -> Option<&Waypoint> {
        self.waypoints
            .get(server)
            .and_then(|data| data.get(world))
            .and_then(|map| map.get(id))
    }

    pub fn get_mut(&mut self, server: &str, world: &str, id: &str) -> Option<&mut Waypoint> {
        self.waypoints
            .get_mut(server)
            .and_then(|data| data.get_mut(world))
            .and_then(|map| map.get_mut(id))
    }

    pub fn remove(&mut self, server: &str, world: &str, id: &str) -> Option<Waypoint> {
        let data = self.waypoints.get_mut(server)?;
        let map = data.get_mut(world)?;
        let removed = map.remove(id)?;
        if map.is_empty() {
            data.remove(world);
        }
        if data.is_empty() {
            self.waypoints.remove(server);
        }
        Some(removed)
    }

    pub fn rename(&mut self, server: &str, world: &str, id: &str, name: &str) -> bool {
        let Some(wp) = self.get_mut(server, world, id) else {
            return false;
        };
        wp.name = name.to_string();
        true
    }

    pub fn set_visible(&mut self, server: &str, world: &str, id: &str, visible: bool) -> bool {
        let Some(wp) = self.get_mut(server, world, id) else {
            return false;
        };
        wp.visible = visible;
        true
    }

    pub fn total_waypoints(&self) -> usize {
        self.waypoints
            .values()
            .flat_map(|worlds| worlds.values())
            .map(BTreeMap::len)
            .sum()
    }
}

/// Current Unix time in milliseconds (0 if the clock predates 1970).
pub fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// Random-looking, globally unique UUID string (version 4 / RFC 4122 variant layout).
/// No RNG dependency: mixes the wall clock with a process-wide counter.
pub fn new_id() -> String {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0);
    let hi = mix64(nanos ^ n.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ pid_tag());
    let lo = mix64(hi ^ 0xD1B5_4A32_D192_ED03);
    format!(
        "{:08x}-{:04x}-{:04x}-{:04x}-{:012x}",
        (hi >> 32) as u32,
        (hi >> 16) as u16,
        (hi as u16 & 0x0FFF) | 0x4000,
        ((lo >> 48) as u16 & 0x3FFF) | 0x8000,
        lo & 0x0000_FFFF_FFFF_FFFF
    )
}

fn pid_tag() -> u64 {
    std::process::id() as u64
}

fn mix64(mut z: u64) -> u64 {
    z = z.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

#[cfg(test)]
mod tests {
    use super::*;

    const REAL_SNIPPET: &str = r#"{"version":44,"coreVersion":4,"totalDeaths":7,"sortIndex":0,"groups":{"1cc0d0a7-7371-4a87-b3be-d1065d5f0da8":{"id":"1cc0d0a7-7371-4a87-b3be-d1065d5f0da8","addedAtMs":1797014785181,"name":"Deaths","server":"mp:astralmc.cc","world":"world","dimension":-999,"sortIndex":0,"visible":true,"isDefault":false,"renderOptionsOverrideMembers":false,"renderConfig":{"showBeam":true,"showText":true,"showDistance":true,"highlightBlock":false,"icon":"PI_MAP_PIN_SOLID"},"type":"death"}},"waypoints":{"mp:astralmc.cc":{"world":{"d4494968-fbf7-42e5-a06e-a85f03881498":{"id":"d4494968-fbf7-42e5-a06e-a85f03881498","name":"Player Death 6","addedAtMs":1797482992241,"icon":"PI_MAP_PIN_SOLID","location":{"x":-50.7,"y":69.0,"z":200.7},"dimension":0,"isLegacyWaypoint":false,"groupId":"1cc0d0a7-7371-4a87-b3be-d1065d5f0da8","isSkyBlockWaypoint":false,"skyBlockLocation":"None","sortIndex":-1,"groupIndex":-1,"visible":true,"unremovable":false,"renderConfig":{"showBeam":true,"showText":true,"showDistance":true,"highlightBlock":false,"icon":"PI_MAP_PIN_SOLID","color":{"value":16212287}},"isDeathWaypoint":true,"type":"death"}}}}}"#;

    #[test]
    fn parses_real_lunar_waypoints_file() {
        let store = WaypointStore::from_json_str(REAL_SNIPPET).unwrap();
        assert_eq!(store.version, 44);
        assert_eq!(store.core_version, 4);
        assert_eq!(store.total_deaths, 7);
        assert_eq!(store.groups.len(), 1);
        let group = store.groups.values().next().unwrap();
        assert_eq!(group.name, "Deaths");
        assert_eq!(group.dimension, ALL_DIMENSIONS);
        assert_eq!(group.kind, "death");
        let list = store.list("mp:astralmc.cc", "world");
        assert_eq!(list.len(), 1);
        let wp = list[0];
        assert_eq!(wp.id, "d4494968-fbf7-42e5-a06e-a85f03881498");
        assert_eq!(wp.name, "Player Death 6");
        assert_eq!(wp.location, Location::new(-50.7, 69.0, 200.7));
        assert_eq!(wp.group_id.as_deref(), Some("1cc0d0a7-7371-4a87-b3be-d1065d5f0da8"));
        assert!(wp.is_death_waypoint && wp.visible && !wp.unremovable);
        assert_eq!(wp.kind, "death");
        assert_eq!(wp.render_config.color, Some(ColorValue::new(16212287)));
        // Serialization keeps Lunar's exact camelCase keys, including skyBlockLocation.
        let json = store.to_json_string();
        assert!(json.contains("\"skyBlockLocation\":\"None\""));
        assert!(json.contains("\"isSkyBlockWaypoint\":false"));
        assert!(json.contains("\"addedAtMs\":1797482992241"));
        let round = WaypointStore::from_json_str(&json).unwrap();
        assert_eq!(round, store);
    }

    #[test]
    fn lenient_on_missing_fields_and_unknown_keys() {
        let store = WaypointStore::from_json_str(
            r#"{"version":44,"coreVersion":4,"futureField":true,"waypoints":{"mp:a.b":{"world":{"w":{"id":"w","name":"Home","location":{"x":1,"y":2,"z":3}}}}}}"#,
        )
        .unwrap();
        assert_eq!(store.total_deaths, 0);
        let wp = store.get("mp:a.b", "world", "w").unwrap();
        assert_eq!(wp.name, "Home");
        assert_eq!(wp.dimension, 0);
        assert!(wp.visible);
        assert_eq!(wp.kind, "waypoint");
    }

    #[test]
    fn add_from_chat_dedupes_by_location_and_dimension() {
        let mut store = WaypointStore::default();
        let added = store
            .add_from_chat("mp:example.org", "world", 0, Location::new(10.0, 64.0, -20.0), "[F] rally");
        assert!(added.is_some());
        // Same spot (within 1 block) is a duplicate.
        assert!(store
            .add_from_chat("mp:example.org", "world", 0, Location::new(10.4, 64.0, -20.4), "again")
            .is_none());
        // Different dimension or different server is its own waypoint.
        assert!(store
            .add_from_chat("mp:example.org", "world", -1, Location::new(10.0, 64.0, -20.0), "nether")
            .is_some());
        assert!(store
            .add_from_chat("mp:other.org", "world", 0, Location::new(10.0, 64.0, -20.0), "other")
            .is_some());
        assert_eq!(store.total_waypoints(), 3);
        let list = store.list("mp:example.org", "world");
        assert_eq!(list.len(), 2);
        let ids: std::collections::BTreeSet<_> = list.iter().map(|w| w.id.clone()).collect();
        assert_eq!(ids.len(), 2, "ids must be unique");
        // Empty text falls back to coordinates.
        let named = store
            .add_from_chat("mp:example.org", "world", 0, Location::new(1.0, 2.0, 3.0), "  ")
            .unwrap();
        assert_eq!(named.name, "Waypoint 1, 2, 3");
    }

    #[test]
    fn remove_rename_visibility_and_pruning() {
        let mut store = WaypointStore::default();
        let wp = Waypoint::new("Home", Location::new(1.0, 2.0, 3.0), 0);
        let id = store.insert("sp:world", "world", wp);
        assert!(store.rename("sp:world", "world", &id, "Base"));
        assert!(store.set_visible("sp:world", "world", &id, false));
        let got = store.get("sp:world", "world", &id).unwrap();
        assert_eq!(got.name, "Base");
        assert!(!got.visible);
        assert!(!store.rename("sp:world", "world", "missing", "x"));
        let removed = store.remove("sp:world", "world", &id).unwrap();
        assert_eq!(removed.name, "Base");
        // Empty server/world maps are pruned so the JSON doesn't accumulate husks.
        assert!(store.waypoints.is_empty());
        assert!(store.remove("sp:world", "world", &id).is_none());
    }

    #[test]
    fn atomic_save_load_round_trip_with_bom() {
        let dir = std::env::temp_dir().join(format!("ojbs-waypoint-store-test-{}", new_id()));
        let path = dir.join("waypoints.json");
        let mut store = WaypointStore::default();
        store.add_from_chat(
            &server_key_mp("Example.ORG"),
            "world",
            0,
            Location::new(-12.5, 64.0, 30.25),
            "Rally",
        );
        store.save(&path).unwrap();
        assert!(!dir.join("waypoints.json.tmp").exists());
        let loaded = WaypointStore::load(&path).unwrap();
        assert_eq!(loaded, store);
        // BOM-prefixed files still load.
        let text = fs::read_to_string(&path).unwrap();
        fs::write(&path, format!("\u{feff}{text}")).unwrap();
        assert_eq!(WaypointStore::load(&path).unwrap(), store);
        // Missing path -> default, malformed -> error.
        assert_eq!(WaypointStore::load_or_default(&dir.join("nope.json")).unwrap(), WaypointStore::default());
        fs::write(&path, "{ broken").unwrap();
        assert!(matches!(WaypointStore::load(&path), Err(ConfigError::Parse(_))));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn ids_are_uuid_shaped_and_unique() {
        let a = new_id();
        let b = new_id();
        assert_ne!(a, b);
        assert_eq!(a.len(), 36);
        let parts: Vec<&str> = a.split('-').collect();
        assert_eq!(parts.iter().map(|p| p.len()).collect::<Vec<_>>(), vec![8, 4, 4, 4, 12]);
        assert!(a.chars().all(|c| c.is_ascii_hexdigit() || c == '-'));
        assert_eq!(&a[14..15], "4");
        assert!(matches!(&a[19..20], "8" | "9" | "a" | "b"));
    }

    #[test]
    fn server_key_prefixes() {
        assert_eq!(server_key_mp(" AstralMC.cc "), "mp:astralmc.cc");
        assert_eq!(server_key_sp("My World"), "sp:My World");
        assert_eq!(server_key_hosted("friend"), "hostedworld:friend");
        assert_eq!(realms_key(), "realms");
    }
}
