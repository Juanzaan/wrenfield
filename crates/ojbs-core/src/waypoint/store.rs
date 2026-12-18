//! `waypoints.json`: the on-disk envelope, atomic save with a backup, and the live store.
//!
//! Envelope (verified against a real Lunar 44 file):
//!
//! ```json
//! {
//!   "version": 44, "coreVersion": 4, "totalDeaths": 0, "sortIndex": 0,
//!   "groups": { "<group-uuid>": { ...WaypointGroup } },
//!   "waypoints": {
//!     "mp:example.org": { "world": { "<waypoint name>": { ...Waypoint } } }
//!   }
//! }
//! ```
//!
//! Server keys are `mp:<host>`, `sp:<save>`, `realms[: <name>]` and `hostedworld:<id>`.
//! The third map key is the waypoint **name**, not its id, so names are unique inside one
//! server/world and imports rename duplicates.
//!
//! Rules kept from Lunar's `WaypointStore`:
//!
//! - `handled_by_server` waypoints are **never written**; the loader also forces the flag
//!   to `false` for everything it reads, because a disk file only holds local waypoints.
//! - Saving is atomic (temp sibling + rename) and keeps the previous file as `.bak`.
//! - Unknown JSON fields are ignored; a missing field takes its Lunar default.
//! - A file over [`MAX_FILE_BYTES`], more than [`MAX_WAYPOINTS`] waypoints or more than
//!   [`MAX_GROUPS`] groups is rejected instead of parsed into memory. Deep nesting fails
//!   through serde_json's own recursion limit. A malformed file is an error, never a
//!   half-loaded store.

use std::collections::BTreeMap;
use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::model::{Waypoint, WaypointGroup};
use crate::waypoints::{realms_key, server_key_hosted, server_key_mp, server_key_sp};
use crate::waypoints::{CORE_VERSION, FORMAT_VERSION};

/// Largest `waypoints.json` accepted, in bytes. A full 20k-waypoint file is well under it.
pub const MAX_FILE_BYTES: usize = 16 * 1024 * 1024;
/// Most waypoints one store may hold.
pub const MAX_WAYPOINTS: usize = 20_000;
/// Most groups one store may hold.
pub const MAX_GROUPS: usize = 2_000;
/// Deepest JSON nesting accepted. A hostile file with a 100k-deep array is refused before
/// serde can recurse into it.
pub const MAX_JSON_DEPTH: usize = 128;

/// Server key families.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ServerKind {
    Multiplayer,
    Singleplayer,
    Realms,
    HostedWorld,
    Unknown,
}

impl ServerKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Multiplayer => "mp",
            Self::Singleplayer => "sp",
            Self::Realms => "realms",
            Self::HostedWorld => "hostedworld",
            Self::Unknown => "unknown",
        }
    }
}

/// Classify a stored server key by its prefix.
pub fn classify_server_key(key: &str) -> ServerKind {
    let key = key.trim();
    if key == realms_key() || key.starts_with("realms:") || key == "realms " {
        ServerKind::Realms
    } else if key.starts_with("mp:") {
        ServerKind::Multiplayer
    } else if key.starts_with("sp:") {
        ServerKind::Singleplayer
    } else if key.starts_with("hostedworld:") {
        ServerKind::HostedWorld
    } else {
        ServerKind::Unknown
    }
}

/// `%USERPROFILE%\.lunarclient\offline\multiver\waypoints.json` (`$HOME` off Windows).
pub fn default_waypoints_path() -> Option<PathBuf> {
    let home = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME"))?;
    Some(
        PathBuf::from(home)
            .join(".lunarclient")
            .join("offline")
            .join("multiver")
            .join("waypoints.json"),
    )
}

/// Why a waypoint file could not be loaded.
#[derive(Debug)]
pub enum WaypointError {
    Io(io::Error),
    Parse(serde_json::Error),
    TooLarge { bytes: usize, max: usize },
    TooManyWaypoints { count: usize, max: usize },
    TooManyGroups { count: usize, max: usize },
    TooDeep { depth: usize, max: usize },
}

impl fmt::Display for WaypointError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(e) => write!(f, "waypoint io error: {e}"),
            Self::Parse(e) => write!(f, "waypoint parse error: {e}"),
            Self::TooLarge { bytes, max } => {
                write!(f, "waypoint file is {bytes} bytes, cap is {max}")
            }
            Self::TooManyWaypoints { count, max } => {
                write!(f, "{count} waypoints exceeds the cap of {max}")
            }
            Self::TooManyGroups { count, max } => {
                write!(f, "{count} groups exceeds the cap of {max}")
            }
            Self::TooDeep { depth, max } => {
                write!(f, "json nesting is {depth} levels deep, cap is {max}")
            }
        }
    }
}

impl std::error::Error for WaypointError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(e) => Some(e),
            Self::Parse(e) => Some(e),
            _ => None,
        }
    }
}

impl From<io::Error> for WaypointError {
    fn from(value: io::Error) -> Self {
        Self::Io(value)
    }
}

impl From<serde_json::Error> for WaypointError {
    fn from(value: serde_json::Error) -> Self {
        Self::Parse(value)
    }
}

/// What happened when a waypoint delete was requested.
#[derive(Debug, Clone, PartialEq)]
pub enum RemoveOutcome {
    Removed(Waypoint),
    Missing,
    /// `forced` (Apollo `prevent_removal`) or `unremovable`.
    Protected,
}

/// One server's worlds: `world folder -> (waypoint name -> waypoint)`.
pub type WorldMap = BTreeMap<String, BTreeMap<String, Waypoint>>;

/// The whole `waypoints.json` document plus the live in-memory waypoints.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct LunarWaypointStore {
    pub version: u32,
    pub core_version: u32,
    /// Counter behind death waypoint names (`"Player Death 6"`).
    pub total_deaths: u32,
    /// Active sort mode.
    pub sort_index: i32,
    pub groups: BTreeMap<String, WaypointGroup>,
    pub waypoints: BTreeMap<String, WorldMap>,
}

impl Default for LunarWaypointStore {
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

fn check_limits(groups: usize, waypoints: usize) -> Result<(), WaypointError> {
    if groups > MAX_GROUPS {
        return Err(WaypointError::TooManyGroups { count: groups, max: MAX_GROUPS });
    }
    if waypoints > MAX_WAYPOINTS {
        return Err(WaypointError::TooManyWaypoints { count: waypoints, max: MAX_WAYPOINTS });
    }
    Ok(())
}

/// Refuse JSON text nested deeper than `max` before handing it to serde.
///
/// Counts `{`/`[` outside string literals, so braces inside names or regexes are not
/// mistaken for structure. This is the explicit guard for hostile input; serde_json's own
/// recursion limit only covers the values it actually materialises.
pub(crate) fn check_json_depth(text: &str, max: usize) -> Result<(), WaypointError> {
    let mut depth = 0usize;
    let mut in_string = false;
    let mut escaped = false;
    for ch in text.chars() {
        if in_string {
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                in_string = false;
            }
            continue;
        }
        match ch {
            '"' => in_string = true,
            '{' | '[' => {
                depth += 1;
                if depth > max {
                    return Err(WaypointError::TooDeep { depth, max });
                }
            }
            '}' | ']' => depth = depth.saturating_sub(1),
            _ => {}
        }
    }
    Ok(())
}

impl LunarWaypointStore {
    pub fn from_json_str(text: &str) -> Result<Self, WaypointError> {
        Self::from_json_str_with_limit(text, MAX_FILE_BYTES)
    }

    fn from_json_str_with_limit(text: &str, max_bytes: usize) -> Result<Self, WaypointError> {
        let text = text.strip_prefix('\u{feff}').unwrap_or(text);
        let bytes = text.len();
        if bytes > max_bytes {
            return Err(WaypointError::TooLarge { bytes, max: max_bytes });
        }
        check_json_depth(text, MAX_JSON_DEPTH)?;
        let mut store: Self = serde_json::from_str(text)?;
        check_limits(store.groups.len(), store.count_waypoints())?;
        store.normalize();
        Ok(store)
    }

    /// Force the loader's invariants: the map keys are the truth, and nothing read from
    /// disk is server-handled.
    fn normalize(&mut self) {
        for (server, worlds) in &mut self.waypoints {
            for (world, map) in worlds {
                for (name, wp) in map {
                    wp.handled_by_server = false;
                    if wp.name.is_empty() {
                        wp.name = name.clone();
                    }
                    if wp.server.is_empty() {
                        wp.server = server.clone();
                    }
                    if wp.world.is_empty() {
                        wp.world = world.clone();
                    }
                }
            }
        }
        for (id, group) in &mut self.groups {
            if group.id.is_empty() {
                group.id = id.clone();
            }
        }
    }

    fn count_waypoints(&self) -> usize {
        self.waypoints
            .values()
            .flat_map(|worlds| worlds.values())
            .map(BTreeMap::len)
            .sum()
    }

    pub fn total_waypoints(&self) -> usize {
        self.count_waypoints()
    }

    pub fn load(path: &Path) -> Result<Self, WaypointError> {
        let text = fs::read_to_string(path)?;
        Self::from_json_str(&text)
    }

    /// Missing file is an empty store; malformed JSON is still an error.
    pub fn load_or_default(path: &Path) -> Result<Self, WaypointError> {
        match Self::load(path) {
            Ok(store) => Ok(store),
            Err(WaypointError::Io(e)) if e.kind() == io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(e),
        }
    }

    /// Copy without server-handled waypoints (the only thing ever written to disk).
    pub fn retained(&self) -> Self {
        let mut out = self.clone();
        out.waypoints.retain(|_, worlds| {
            worlds.retain(|_, map| {
                map.retain(|_, wp| !wp.handled_by_server);
                !map.is_empty()
            });
            !worlds.is_empty()
        });
        out
    }

    pub fn to_json_string(&self) -> String {
        let mut text =
            serde_json::to_string(&self.retained()).expect("waypoint serialization cannot fail");
        text.push('\n');
        text
    }

    /// Atomic save with a backup.
    ///
    /// Writes `<path>.tmp`, moves the previous file to `<path>.bak`, then renames the temp
    /// file into place. On Windows a rename over an existing file fails, so the destination
    /// is moved away first; if the final rename fails the backup is restored.
    pub fn save(&self, path: &Path) -> Result<(), WaypointError> {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent)?;
            }
        }
        let tmp = sibling(path, ".tmp");
        let bak = sibling(path, ".bak");
        fs::write(&tmp, self.to_json_string())?;

        let had_previous = path.exists();
        if had_previous {
            if bak.exists() {
                fs::remove_file(&bak)?;
            }
            if let Err(e) = fs::rename(path, &bak) {
                let _ = fs::remove_file(&tmp);
                return Err(e.into());
            }
        }
        if let Err(e) = fs::rename(&tmp, path) {
            if had_previous {
                let _ = fs::rename(&bak, path);
            }
            let _ = fs::remove_file(&tmp);
            return Err(e.into());
        }
        Ok(())
    }

    /// The `.bak` left by the last save, if any.
    pub fn load_backup(path: &Path) -> Result<Option<Self>, WaypointError> {
        let bak = sibling(path, ".bak");
        if !bak.exists() {
            return Ok(None);
        }
        Self::load(&bak).map(Some)
    }

    // -- waypoint access ----------------------------------------------------

    pub fn get(&self, server: &str, world: &str, name: &str) -> Option<&Waypoint> {
        self.waypoints.get(server)?.get(world)?.get(name)
    }

    pub fn get_mut(&mut self, server: &str, world: &str, name: &str) -> Option<&mut Waypoint> {
        self.waypoints.get_mut(server)?.get_mut(world)?.get_mut(name)
    }

    pub fn list(&self, server: &str, world: &str) -> Vec<&Waypoint> {
        self.waypoints
            .get(server)
            .and_then(|worlds| worlds.get(world))
            .map(|map| map.values().collect())
            .unwrap_or_default()
    }

    /// Every waypoint, server-handled ones included, as `(server, world, waypoint)`.
    pub fn list_all(&self) -> Vec<(&str, &str, &Waypoint)> {
        self.waypoints
            .iter()
            .flat_map(|(server, worlds)| {
                worlds.iter().flat_map(move |(world, map)| {
                    map.values().map(move |wp| (server.as_str(), world.as_str(), wp))
                })
            })
            .collect()
    }

    /// A name that is free inside `server`/`world`: `base`, then `base (1)`, `base (2)` …
    pub fn unique_name(&self, server: &str, world: &str, base: &str) -> String {
        let base = if base.trim().is_empty() { "Waypoint" } else { base.trim() };
        if self.get(server, world, base).is_none() {
            return base.to_string();
        }
        for n in 1..100 {
            let candidate = format!("{base} ({n})");
            if self.get(server, world, &candidate).is_none() {
                return candidate;
            }
        }
        format!("{base} ({})", crate::waypoints::new_id())
    }

    /// Insert keyed by name (renaming to a free name when taken). Returns the stored name.
    pub fn insert(&mut self, server: &str, world: &str, waypoint: Waypoint) -> String {
        let name = self.unique_name(server, world, &waypoint.name);
        let mut waypoint = waypoint;
        waypoint.name = name.clone();
        if waypoint.server.is_empty() {
            waypoint.server = server.to_string();
        }
        if waypoint.world.is_empty() {
            waypoint.world = world.to_string();
        }
        self.waypoints
            .entry(server.to_string())
            .or_default()
            .entry(world.to_string())
            .or_default()
            .insert(name.clone(), waypoint);
        name
    }

    /// Replace an existing waypoint in place (same name), or insert it.
    pub fn upsert(&mut self, server: &str, world: &str, waypoint: Waypoint) -> bool {
        let existing = self.waypoints.entry(server.to_string()).or_default();
        let map = existing.entry(world.to_string()).or_default();
        let replaced = map.insert(waypoint.name.clone(), waypoint).is_some();
        replaced
    }

    /// Delete by name, refusing `forced` / `unremovable` waypoints.
    pub fn remove_waypoint(&mut self, server: &str, world: &str, name: &str) -> RemoveOutcome {
        let Some(wp) = self.get(server, world, name) else {
            return RemoveOutcome::Missing;
        };
        if !wp.is_removable() {
            return RemoveOutcome::Protected;
        }
        let removed = self.remove_unchecked(server, world, name);
        match removed {
            Some(wp) => RemoveOutcome::Removed(wp),
            None => RemoveOutcome::Missing,
        }
    }

    /// Delete regardless of the guards (Apollo remove/reset path).
    pub fn remove_unchecked(&mut self, server: &str, world: &str, name: &str) -> Option<Waypoint> {
        let worlds = self.waypoints.get_mut(server)?;
        let map = worlds.get_mut(world)?;
        let removed = map.remove(name)?;
        if map.is_empty() {
            worlds.remove(world);
        }
        if worlds.is_empty() {
            self.waypoints.remove(server);
        }
        Some(removed)
    }

    /// Rename in place; refuses when the new name is already taken.
    pub fn rename(&mut self, server: &str, world: &str, name: &str, new_name: &str) -> bool {
        let new_name = new_name.trim();
        if new_name.is_empty() || new_name == name || self.get(server, world, new_name).is_some() {
            return false;
        }
        let Some(mut wp) = self.remove_unchecked(server, world, name) else {
            return false;
        };
        wp.name = new_name.to_string();
        self.upsert(server, world, wp);
        true
    }

    pub fn set_visible(&mut self, server: &str, world: &str, name: &str, visible: bool) -> bool {
        match self.get_mut(server, world, name) {
            Some(wp) => {
                wp.visible = visible;
                true
            }
            None => false,
        }
    }

    /// Merge Apollo pins into the live map. They stay `handled_by_server`, so a save drops
    /// them. Returns how many were inserted or replaced.
    pub fn apply_apollo_pins(&mut self, pins: &[Waypoint]) -> usize {
        let mut count = 0;
        for pin in pins {
            if !pin.handled_by_server {
                continue;
            }
            let world = if pin.world.is_empty() { "world" } else { pin.world.as_str() };
            let server = if pin.server.is_empty() { "unknown" } else { pin.server.as_str() };
            self.upsert(server, world, pin.clone());
            count += 1;
        }
        count
    }

    /// Drop every server-handled waypoint (module enable/disable and Apollo reset).
    pub fn clear_server_waypoints(&mut self) -> usize {
        let before = self.count_waypoints();
        self.waypoints.retain(|_, worlds| {
            worlds.retain(|_, map| {
                map.retain(|_, wp| !wp.handled_by_server);
                !map.is_empty()
            });
            !worlds.is_empty()
        });
        before - self.count_waypoints()
    }

    /// Server keys present in the file.
    pub fn server_keys(&self) -> Vec<&str> {
        self.waypoints.keys().map(String::as_str).collect()
    }
}

fn sibling(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(suffix);
    PathBuf::from(name)
}

/// Convenience: the four server key builders, re-exported from the older store module.
pub fn server_keys(host: &str, save: &str, hosted: &str) -> [String; 3] {
    [server_key_mp(host), server_key_sp(save), server_key_hosted(hosted)]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::waypoints::{new_id, Location};

    fn temp_dir(tag: &str) -> PathBuf {
        std::env::temp_dir().join(format!("ojbs-waypoint-{tag}-{}", new_id()))
    }

    #[test]
    fn round_trip_storage_with_backup() {
        let dir = temp_dir("roundtrip");
        let path = dir.join("waypoints.json");

        let mut store = LunarWaypointStore::default();
        store.total_deaths = 3;
        let group = WaypointGroup::new("Deaths", "mp:astralmc.cc");
        store.groups.insert(group.id.clone(), group.clone());
        let mut home = Waypoint::local(
            "Home",
            Location::new(10.5, 64.0, -20.25),
            0,
            "mp:astralmc.cc",
        )
        .with_world("world");
        home.group_id = Some(group.id.clone());
        home.render_config.color = Some(crate::waypoints::ColorValue::new(0xFF00_00FF));
        store.insert("mp:astralmc.cc", "world", home);
        store.insert(
            "sp:My Save",
            "world",
            Waypoint::local("Spawn", Location::new(0.0, 70.0, 0.0), 0, "sp:My Save"),
        );

        store.save(&path).unwrap();
        assert!(!sibling(&path, ".tmp").exists());
        assert_eq!(LunarWaypointStore::load(&path).unwrap(), store);
        assert_eq!(LunarWaypointStore::load_backup(&path).unwrap(), None);

        // Second save keeps the first file as the backup.
        store.total_deaths = 4;
        store.save(&path).unwrap();
        assert_eq!(LunarWaypointStore::load(&path).unwrap(), store);
        let backup = LunarWaypointStore::load_backup(&path).unwrap().unwrap();
        assert_eq!(backup.total_deaths, 3);
        assert_eq!(backup.groups.len(), 1);

        // Missing file -> default, malformed -> error.
        assert_eq!(
            LunarWaypointStore::load_or_default(&dir.join("nope.json")).unwrap(),
            LunarWaypointStore::default()
        );
        fs::write(&path, "{ broken").unwrap();
        assert!(matches!(LunarWaypointStore::load(&path), Err(WaypointError::Parse(_))));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn server_handled_waypoints_are_never_persisted() {
        let dir = temp_dir("server-handled");
        let path = dir.join("waypoints.json");
        let mut store = LunarWaypointStore::default();
        store.insert(
            "mp:a.b",
            "world",
            Waypoint::local("Local", Location::new(1.0, 2.0, 3.0), 0, "mp:a.b"),
        );
        let pins = vec![Waypoint::server_handled(
            "Pin",
            Location::new(4.5, 5.0, 6.5),
            0,
            "mp:a.b",
        )
        .with_world("world")];
        assert_eq!(store.apply_apollo_pins(&pins), 1);
        assert_eq!(store.total_waypoints(), 2);

        store.save(&path).unwrap();
        let reloaded = LunarWaypointStore::load(&path).unwrap();
        assert_eq!(reloaded.total_waypoints(), 1, "only the local waypoint persists");
        assert!(reloaded.get("mp:a.b", "world", "Pin").is_none());
        assert!(reloaded.get("mp:a.b", "world", "Local").is_some());
        // Even a hand-edited file that says handledByServer:true loads as local.
        let text = fs::read_to_string(&path).unwrap();
        assert!(!text.contains("handledByServer"), "local waypoints never write the flag");
        let hand_edited = text.replace(
            "\"type\":\"waypoint\"",
            "\"type\":\"waypoint\",\"handledByServer\":true",
        );
        fs::write(&path, hand_edited).unwrap();
        let reloaded = LunarWaypointStore::load(&path).unwrap();
        assert!(!reloaded
            .get("mp:a.b", "world", "Local")
            .unwrap()
            .handled_by_server);

        // Clearing server waypoints keeps local ones.
        let mut store = reloaded;
        store.apply_apollo_pins(&pins);
        assert_eq!(store.clear_server_waypoints(), 1);
        assert_eq!(store.total_waypoints(), 1);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn remove_guard_and_unique_names() {
        let mut store = LunarWaypointStore::default();
        let name = store.insert(
            "mp:a.b",
            "world",
            Waypoint::local("Base", Location::new(0.0, 0.0, 0.0), 0, "mp:a.b"),
        );
        assert_eq!(name, "Base");
        let second = store.insert(
            "mp:a.b",
            "world",
            Waypoint::local("Base", Location::new(1.0, 0.0, 0.0), 0, "mp:a.b"),
        );
        assert_eq!(second, "Base (1)");
        assert_eq!(store.unique_name("mp:a.b", "world", "Base"), "Base (2)");

        // Protected waypoints refuse deletion, then delete once unprotected.
        store.get_mut("mp:a.b", "world", "Base").unwrap().forced = true;
        assert_eq!(
            store.remove_waypoint("mp:a.b", "world", "Base"),
            RemoveOutcome::Protected
        );
        store.get_mut("mp:a.b", "world", "Base").unwrap().forced = false;
        store.get_mut("mp:a.b", "world", "Base").unwrap().unremovable = true;
        assert_eq!(
            store.remove_waypoint("mp:a.b", "world", "Base"),
            RemoveOutcome::Protected
        );
        store.get_mut("mp:a.b", "world", "Base").unwrap().unremovable = false;
        assert!(matches!(
            store.remove_waypoint("mp:a.b", "world", "Base"),
            RemoveOutcome::Removed(_)
        ));
        assert_eq!(
            store.remove_waypoint("mp:a.b", "world", "Base"),
            RemoveOutcome::Missing
        );

        // Rename refuses collisions.
        assert!(!store.rename("mp:a.b", "world", "Base (1)", "Base (1)"));
        assert!(store.rename("mp:a.b", "world", "Base (1)", "Rally"));
        assert!(store.get("mp:a.b", "world", "Rally").is_some());
        assert!(store.get("mp:a.b", "world", "Base (1)").is_none());
    }

    #[test]
    fn hostile_json_fails_closed_or_tolerates() {
        // Unknown fields and the newer keys are tolerated.
        let store = LunarWaypointStore::from_json_str(
            r#"{"version":44,"coreVersion":4,"futureTop":1,
                "waypoints":{"mp:a.b":{"world":{"Home":{
                    "id":"x","name":"Home","location":{"x":1,"y":2,"z":3},
                    "dimension":0,"visible":true,"unremovable":false,
                    "isLegacyWaypoint":true,"type":"waypoint",
                    "renderConfig":{"icon":"PI_MAP_PIN_SOLID","futureFlag":true},
                    "unknownObject":{"deep":[1,2,3]}}}}},
                "groups":{"g":{"id":"g","name":"G","type":"death","dimension":-999}}}"#,
        )
        .unwrap();
        assert_eq!(store.total_waypoints(), 1);
        assert_eq!(store.get("mp:a.b", "world", "Home").unwrap().name, "Home");
        assert_eq!(store.groups.len(), 1);

        // Null where Lunar writes a value falls back to the default.
        let store = LunarWaypointStore::from_json_str(
            r#"{"waypoints":{"mp:a.b":{"world":{"X":{"name":null,"server":null,
                "world":null,"skyBlockLocation":null,"type":null,"location":null}}}}}"#,
        )
        .unwrap();
        let wp = store.get("mp:a.b", "world", "X").unwrap();
        assert_eq!(wp.name, "X");
        assert_eq!(wp.server, "mp:a.b");
        assert_eq!(wp.world, "world");

        // Deep nesting is refused by the depth guard (an unknown field would otherwise be
        // parsed recursively).
        let deep = format!(
            r#"{{"futureField":{}{}}}"#,
            "[".repeat(200),
            "]".repeat(200)
        );
        assert!(matches!(
            LunarWaypointStore::from_json_str(&deep),
            Err(WaypointError::TooDeep { .. })
        ));
        // Braces inside strings are not structure.
        let deep_string = format!(r#"{{"groups":{{"g":{{"name":"{}"}}}}}}"#, "{[".repeat(300));
        assert!(LunarWaypointStore::from_json_str(&deep_string).is_ok());

        // Oversize text is refused before parsing.
        assert!(matches!(
            LunarWaypointStore::from_json_str_with_limit("{}", 1),
            Err(WaypointError::TooLarge { .. })
        ));

        // Count caps.
        assert!(matches!(
            check_limits(MAX_GROUPS + 1, 0),
            Err(WaypointError::TooManyGroups { .. })
        ));
        assert!(matches!(
            check_limits(0, MAX_WAYPOINTS + 1),
            Err(WaypointError::TooManyWaypoints { .. })
        ));
        assert!(check_limits(MAX_GROUPS, MAX_WAYPOINTS).is_ok());
    }

    #[test]
    fn server_key_classification() {
        assert_eq!(classify_server_key("mp:AstralMC.cc"), ServerKind::Multiplayer);
        assert_eq!(classify_server_key("sp:My World"), ServerKind::Singleplayer);
        assert_eq!(classify_server_key("realms"), ServerKind::Realms);
        assert_eq!(classify_server_key("realms: friend"), ServerKind::Realms);
        assert_eq!(
            classify_server_key("hostedworld:abc"),
            ServerKind::HostedWorld
        );
        assert_eq!(classify_server_key("something"), ServerKind::Unknown);
        let keys = server_keys("Example.ORG", "Save", "friend");
        assert_eq!(keys[0], "mp:example.org");
        assert_eq!(keys[1], "sp:Save");
        assert_eq!(keys[2], "hostedworld:friend");
    }
}
