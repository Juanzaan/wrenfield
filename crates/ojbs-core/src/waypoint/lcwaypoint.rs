//! `.lcwaypoint` export / import.
//!
//! Lunar shares waypoints through one wrapper shape for both the clipboard and the
//! `.lcwaypoint` file:
//!
//! ```json
//! {
//!   "waypoints": { "<server>": { "<world>": { "<name>": { ...Waypoint } } } },
//!   "context":   { "<server>": { "<world>": { "<name>": { ...group context } } } }
//! }
//! ```
//!
//! `context` is optional on import. It is keyed exactly like `waypoints` and carries the
//! group a waypoint belonged to. The exact context object is not pinned down by the
//! decompiled client [INFERRED]; this module writes `groupId` plus the full group object, so
//! an import can recreate a group that the receiving client does not have yet.
//!
//! On a duplicate `(server, world, name)` the importer renames to `" (n)"` (Lunar tries up
//! to 100 times).

use std::collections::BTreeMap;
use std::path::Path;

use serde::{Deserialize, Serialize};

use super::model::{Waypoint, WaypointGroup};
use super::store::{
    check_json_depth, LunarWaypointStore, WaypointError, MAX_FILE_BYTES, MAX_JSON_DEPTH,
};

/// File extension for shared waypoint files.
pub const LCWAYPOINT_EXTENSION: &str = "lcwaypoint";

/// `server -> world -> name -> waypoint`.
pub type WaypointTree = BTreeMap<String, BTreeMap<String, BTreeMap<String, Waypoint>>>;
/// `server -> world -> name -> group context`.
pub type ContextTree = BTreeMap<String, BTreeMap<String, BTreeMap<String, GroupContext>>>;

/// Group a shared waypoint belonged to.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct GroupContext {
    pub group_id: Option<String>,
    /// The full group, so the importer can recreate it when it is missing.
    pub group: Option<WaypointGroup>,
}

/// The `.lcwaypoint` / clipboard document.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct LcWaypointFile {
    pub waypoints: WaypointTree,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub context: ContextTree,
}

/// What an import did.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ImportSummary {
    pub imported: usize,
    /// Waypoints renamed because `(server, world, name)` was taken.
    pub renamed: usize,
    pub groups_added: usize,
}

impl LcWaypointFile {
    /// Export every locally stored waypoint (server-handled pins are not shareable).
    pub fn from_store(store: &LunarWaypointStore) -> Self {
        Self::from_store_filtered(store, |_| true)
    }

    /// Export one server's waypoints (`mp:example.org`, `sp:My Save`, …).
    pub fn from_store_server(store: &LunarWaypointStore, server: &str) -> Self {
        Self::from_store_filtered(store, |key| key == server)
    }

    fn from_store_filtered(
        store: &LunarWaypointStore,
        keep_server: impl Fn(&str) -> bool,
    ) -> Self {
        let mut out = Self::default();
        for (server, worlds) in &store.waypoints {
            if !keep_server(server) {
                continue;
            }
            for (world, map) in worlds {
                for (name, wp) in map {
                    if wp.handled_by_server {
                        continue;
                    }
                    out.waypoints
                        .entry(server.clone())
                        .or_default()
                        .entry(world.clone())
                        .or_default()
                        .insert(name.clone(), wp.clone());
                    if let Some(group_id) = &wp.group_id {
                        out.context
                            .entry(server.clone())
                            .or_default()
                            .entry(world.clone())
                            .or_default()
                            .insert(
                                name.clone(),
                                GroupContext {
                                    group_id: Some(group_id.clone()),
                                    group: store.groups.get(group_id).cloned(),
                                },
                            );
                    }
                }
            }
        }
        out
    }

    /// Number of waypoints in the document.
    pub fn len(&self) -> usize {
        self.waypoints
            .values()
            .flat_map(|worlds| worlds.values())
            .map(BTreeMap::len)
            .sum()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn to_json_string(&self) -> String {
        serde_json::to_string(self).expect("lcwaypoint serialization cannot fail")
    }

    /// Parse with the same size cap and depth guard as `waypoints.json`.
    pub fn from_json_str(text: &str) -> Result<Self, WaypointError> {
        let text = text.strip_prefix('\u{feff}').unwrap_or(text);
        if text.len() > MAX_FILE_BYTES {
            return Err(WaypointError::TooLarge {
                bytes: text.len(),
                max: MAX_FILE_BYTES,
            });
        }
        check_json_depth(text, MAX_JSON_DEPTH)?;
        Ok(serde_json::from_str(text)?)
    }

    pub fn load(path: &Path) -> Result<Self, WaypointError> {
        let text = std::fs::read_to_string(path)?;
        Self::from_json_str(&text)
    }

    /// Atomic write (temp sibling + rename), no backup: a share file is regenerated.
    pub fn save(&self, path: &Path) -> Result<(), WaypointError> {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent)?;
            }
        }
        let mut tmp = path.as_os_str().to_owned();
        tmp.push(".tmp");
        std::fs::write(&tmp, self.to_json_string())?;
        std::fs::rename(&tmp, path)?;
        Ok(())
    }
}

impl LunarWaypointStore {
    /// Build the share document for every local waypoint.
    pub fn export_lcwaypoint(&self) -> LcWaypointFile {
        LcWaypointFile::from_store(self)
    }

    /// Build the share document for one server key.
    pub fn export_lcwaypoint_server(&self, server: &str) -> LcWaypointFile {
        LcWaypointFile::from_store_server(self, server)
    }

    /// Merge a share document into the store.
    ///
    /// Groups referenced by the context are created when absent (existing ids win, so a
    /// local group is never overwritten). Duplicate waypoint names are renamed, matching
    /// Lunar's import.
    pub fn import_lcwaypoint(&mut self, file: &LcWaypointFile) -> ImportSummary {
        let mut summary = ImportSummary::default();

        for worlds in file.context.values() {
            for contexts in worlds.values() {
                for context in contexts.values() {
                    let Some(group) = &context.group else { continue };
                    if group.id.is_empty() || self.groups.contains_key(&group.id) {
                        continue;
                    }
                    self.groups.insert(group.id.clone(), group.clone());
                    summary.groups_added += 1;
                }
            }
        }

        for (server, worlds) in &file.waypoints {
            for (world, map) in worlds {
                for (name, wp) in map {
                    let mut wp = wp.clone();
                    // Disk data is local data, whatever the file says.
                    wp.handled_by_server = false;
                    // The map key is the waypoint name (the store's own invariant); a
                    // waypoint that omits the embedded name must not be renamed to the
                    // default when the key already names it.
                    if wp.name.is_empty() {
                        wp.name = name.clone();
                    }
                    if wp.server.is_empty() {
                        wp.server = server.clone();
                    }
                    if wp.world.is_empty() {
                        wp.world = world.clone();
                    }
                    if let Some(context) = file
                        .context
                        .get(server)
                        .and_then(|w| w.get(world))
                        .and_then(|c| c.get(name))
                    {
                        wp.group_id = context
                            .group_id
                            .clone()
                            .filter(|id| self.groups.contains_key(id));
                    }
                    let stored_name = self.insert(server, world, wp);
                    if stored_name != *name {
                        summary.renamed += 1;
                    }
                    summary.imported += 1;
                }
            }
        }
        summary
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::waypoints::{new_id, Location};

    fn populated_store() -> (LunarWaypointStore, String) {
        let mut store = LunarWaypointStore::default();
        let group_id = store.create_group("Deaths", "mp:astralmc.cc");
        let mut death = Waypoint::local(
            "Player Death 6",
            Location::new(-50.7, 69.0, 200.7),
            0,
            "mp:astralmc.cc",
        )
        .with_world("world")
        .with_color(0xFFAB_CDEF);
        death.group_id = Some(group_id.clone());
        death.kind = "death".to_string();
        store.insert("mp:astralmc.cc", "world", death);
        store.insert(
            "sp:My Save",
            "world",
            Waypoint::local("Spawn", Location::new(0.0, 70.0, 0.0), 0, "sp:My Save"),
        );
        (store, group_id)
    }

    #[test]
    fn export_import_round_trip() {
        let (store, group_id) = populated_store();
        let file = store.export_lcwaypoint();
        assert_eq!(file.len(), 2);
        assert_eq!(file.context.len(), 1);

        // The JSON keeps the wrapper shape and the context block.
        let json = file.to_json_string();
        assert!(json.contains("\"waypoints\""));
        assert!(json.contains("\"context\""));
        let parsed = LcWaypointFile::from_json_str(&json).unwrap();
        assert_eq!(parsed, file);

        let mut target = LunarWaypointStore::default();
        let summary = target.import_lcwaypoint(&parsed);
        assert_eq!(
            summary,
            ImportSummary {
                imported: 2,
                renamed: 0,
                groups_added: 1
            }
        );
        assert_eq!(target.groups.len(), 1);
        assert_eq!(target.groups.get(&group_id).unwrap().name, "Deaths");
        let death = target.get("mp:astralmc.cc", "world", "Player Death 6").unwrap();
        assert_eq!(death.location, Location::new(-50.7, 69.0, 200.7));
        assert_eq!(death.color(), Some(0xFFAB_CDEF));
        assert_eq!(death.group_id.as_deref(), Some(group_id.as_str()));
        assert!(!death.handled_by_server);
        assert!(target.get("sp:My Save", "world", "Spawn").is_some());
    }

    #[test]
    fn import_renames_duplicates_and_keeps_existing_groups() {
        let (store, group_id) = populated_store();
        let file = store.export_lcwaypoint();
        let mut target = store.clone();
        // A local group with the same id but a different name wins over the context.
        target.groups.get_mut(&group_id).unwrap().name = "Local".to_string();
        let summary = target.import_lcwaypoint(&file);
        assert_eq!(summary.imported, 2);
        assert_eq!(summary.renamed, 2);
        assert_eq!(summary.groups_added, 0);
        assert_eq!(target.groups.get(&group_id).unwrap().name, "Local");
        assert!(target
            .get("mp:astralmc.cc", "world", "Player Death 6 (1)")
            .is_some());
        assert!(target.get("sp:My Save", "world", "Spawn (1)").is_some());
    }

    #[test]
    fn context_is_optional_and_unknown_fields_tolerated() {
        let text = r#"{"waypoints":{"mp:a.b":{"world":{"Home":{
            "name":"Home","location":{"x":1,"y":2,"z":3},"future":true}}}}}"#;
        let file = LcWaypointFile::from_json_str(text).unwrap();
        assert!(file.context.is_empty());
        let mut store = LunarWaypointStore::default();
        let summary = store.import_lcwaypoint(&file);
        assert_eq!(summary.imported, 1);
        assert_eq!(summary.groups_added, 0);
        assert!(store.get("mp:a.b", "world", "Home").unwrap().group_id.is_none());

        // A context that points at a group not present and not included is dropped.
        let text = r#"{"waypoints":{"mp:a.b":{"world":{"Home":{"name":"Home"}}}},
            "context":{"mp:a.b":{"world":{"Home":{"groupId":"gone"}}}}}"#;
        let file = LcWaypointFile::from_json_str(text).unwrap();
        let mut store = LunarWaypointStore::default();
        store.import_lcwaypoint(&file);
        assert!(store.get("mp:a.b", "world", "Home").unwrap().group_id.is_none());
    }

    #[test]
    fn import_keeps_the_map_key_when_the_waypoint_omits_its_name() {
        let text = r#"{"waypoints":{"mp:a.b":{"world":{"Home":{
            "location":{"x":1,"y":2,"z":3}}}}}}"#;
        let file = LcWaypointFile::from_json_str(text).unwrap();
        let mut store = LunarWaypointStore::default();
        let summary = store.import_lcwaypoint(&file);
        assert_eq!(summary.imported, 1);
        assert_eq!(summary.renamed, 0, "the map key already names the waypoint");
        assert!(store.get("mp:a.b", "world", "Home").is_some());
    }

    #[test]
    fn file_round_trip_and_hostile_json() {
        let (store, _) = populated_store();
        let file = store.export_lcwaypoint();
        let dir = std::env::temp_dir().join(format!("ojbs-lcwaypoint-{}", new_id()));
        let path = dir.join(format!("share.{LCWAYPOINT_EXTENSION}"));
        file.save(&path).unwrap();
        assert!(path.exists());
        let tmp = std::path::PathBuf::from(format!("{}.tmp", path.display()));
        assert!(!tmp.exists());
        assert_eq!(LcWaypointFile::load(&path).unwrap(), file);
        let _ = std::fs::remove_dir_all(&dir);

        // Deep nesting fails closed through the depth guard.
        let deep = format!(r#"{{"context":{}{}}}"#, "[".repeat(200), "]".repeat(200));
        assert!(matches!(
            LcWaypointFile::from_json_str(&deep),
            Err(WaypointError::TooDeep { .. })
        ));
        // Wrong shape is an error, not a silent empty file.
        assert!(LcWaypointFile::from_json_str(r#"{"waypoints":[1,2,3]}"#).is_err());
    }
}
