//! Group CRUD on the waypoint store.
//!
//! Lunar's `GuiHandler` groups are keyed by UUID and hold `name`, `server`, `visible`,
//! `sortIndex`, `isDefault`, `addedAtMs`, `isOrdered`, a render config and
//! `renderOptionsOverrideMembers`. Deleting a group is the rule that matters:
//! `WaypointStore.method26(uuid, deleteMembers)` removes the members when the flag is true
//! and otherwise just detaches them (`group = null`).
//!
//! Waypoints point at their group through `group_id`, with `group_index` as the order inside
//! the group.

use super::model::WaypointGroup;
use super::store::LunarWaypointStore;

/// Result of a group delete.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GroupDelete {
    Deleted {
        members_removed: usize,
        members_detached: usize,
    },
    Missing,
}

impl LunarWaypointStore {
    /// Add a group and return its id.
    pub fn create_group(&mut self, name: &str, server: &str) -> String {
        let name = if name.trim().is_empty() { "Group" } else { name.trim() };
        let group = WaypointGroup::new(name, server);
        let id = group.id.clone();
        self.groups.insert(id.clone(), group);
        id
    }

    /// Replace a group by id (id must already exist). Returns `false` when it does not.
    pub fn update_group(&mut self, group: WaypointGroup) -> bool {
        if !self.groups.contains_key(&group.id) {
            return false;
        }
        self.groups.insert(group.id.clone(), group);
        true
    }

    pub fn rename_group(&mut self, id: &str, name: &str) -> bool {
        let name = name.trim();
        if name.is_empty() {
            return false;
        }
        match self.groups.get_mut(id) {
            Some(group) => {
                group.name = name.to_string();
                true
            }
            None => false,
        }
    }

    pub fn set_group_visible(&mut self, id: &str, visible: bool) -> bool {
        match self.groups.get_mut(id) {
            Some(group) => {
                group.visible = visible;
                true
            }
            None => false,
        }
    }

    /// Delete a group. With `delete_members` the waypoints are removed; without it they are
    /// detached (`group_id = None`, `group_index = -1`).
    pub fn delete_group(&mut self, id: &str, delete_members: bool) -> GroupDelete {
        if self.groups.remove(id).is_none() {
            return GroupDelete::Missing;
        }
        let mut members_removed = 0;
        let mut members_detached = 0;
        for worlds in self.waypoints.values_mut() {
            for map in worlds.values_mut() {
                if delete_members {
                    let before = map.len();
                    map.retain(|_, wp| wp.group_id.as_deref() != Some(id));
                    members_removed += before - map.len();
                } else {
                    for wp in map.values_mut() {
                        if wp.group_id.as_deref() == Some(id) {
                            wp.group_id = None;
                            wp.group_index = -1;
                            members_detached += 1;
                        }
                    }
                }
            }
            worlds.retain(|_, map| !map.is_empty());
        }
        self.waypoints.retain(|_, worlds| !worlds.is_empty());
        GroupDelete::Deleted {
            members_removed,
            members_detached,
        }
    }

    /// Assign a waypoint to a group (`None` detaches it). The group must exist.
    pub fn assign_group(
        &mut self,
        server: &str,
        world: &str,
        name: &str,
        group_id: Option<&str>,
    ) -> bool {
        if let Some(id) = group_id {
            if !self.groups.contains_key(id) {
                return false;
            }
        }
        let next_index = match group_id {
            Some(id) => {
                self.waypoints
                    .values()
                    .flat_map(|worlds| worlds.values())
                    .flat_map(|map| map.values())
                    .filter(|wp| wp.group_id.as_deref() == Some(id))
                    .map(|wp| wp.group_index)
                    .max()
                    .unwrap_or(-1)
                    .saturating_add(1)
            }
            None => -1,
        };
        match self.get_mut(server, world, name) {
            Some(wp) => {
                wp.group_id = group_id.map(str::to_string);
                wp.group_index = next_index;
                true
            }
            None => false,
        }
    }

    /// Every waypoint in a group, as `(server, world, waypoint)`, ordered by `group_index`.
    pub fn group_members(&self, group_id: &str) -> Vec<(&str, &str, &super::model::Waypoint)> {
        let mut members: Vec<_> = self
            .waypoints
            .iter()
            .flat_map(|(server, worlds)| {
                worlds.iter().flat_map(move |(world, map)| {
                    map.values()
                        .filter(move |wp| wp.group_id.as_deref() == Some(group_id))
                        .map(move |wp| (server.as_str(), world.as_str(), wp))
                })
            })
            .collect();
        members.sort_by(|a, b| {
            a.2.group_index
                .cmp(&b.2.group_index)
                .then_with(|| a.2.name.cmp(&b.2.name))
        });
        members
    }

    /// Groups in display order: `sortIndex`, then creation time, then name.
    pub fn groups_sorted(&self) -> Vec<&WaypointGroup> {
        let mut groups: Vec<_> = self.groups.values().collect();
        groups.sort_by(|a, b| a.sort_key().cmp(&b.sort_key()));
        groups
    }

    /// Rewrite every `sortIndex` from the current display order (0..n).
    pub fn sort_groups(&mut self) {
        let ids: Vec<String> = self
            .groups_sorted()
            .into_iter()
            .map(|group| group.id.clone())
            .collect();
        for (index, id) in ids.into_iter().enumerate() {
            if let Some(group) = self.groups.get_mut(&id) {
                group.sort_index = index as i32;
            }
        }
    }

    /// Copy a group under a new name (members are not copied).
    pub fn copy_group(&mut self, id: &str, new_name: &str) -> Option<String> {
        let mut copy = self.groups.get(id)?.clone();
        copy.id = crate::waypoints::new_id();
        let base = if new_name.trim().is_empty() { copy.name.as_str() } else { new_name.trim() };
        let mut name = base.to_string();
        let mut n = 1;
        while self.groups.values().any(|group| group.name == name) {
            name = format!("{base} ({n})");
            n += 1;
        }
        copy.name = name;
        copy.is_default = false;
        copy.added_at_ms = crate::waypoints::now_ms();
        let new_id = copy.id.clone();
        self.groups.insert(new_id.clone(), copy);
        Some(new_id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::waypoint::model::Waypoint;
    use crate::waypoint::store::RemoveOutcome;
    use crate::waypoints::Location;

    fn store_with_members() -> (LunarWaypointStore, String) {
        let mut store = LunarWaypointStore::default();
        let group_id = store.create_group("Deaths", "mp:a.b");
        for (index, name) in ["Death 1", "Death 2"].iter().enumerate() {
            let mut wp =
                Waypoint::local(*name, Location::new(index as f64, 0.0, 0.0), 0, "mp:a.b");
            wp.group_id = Some(group_id.clone());
            wp.group_index = index as i32;
            store.insert("mp:a.b", "world", wp);
        }
        (store, group_id)
    }

    #[test]
    fn create_update_and_sort_groups() {
        let mut store = LunarWaypointStore::default();
        let first = store.create_group("Base", "mp:a.b");
        let second = store.create_group("Deaths", "mp:a.b");
        assert_eq!(store.groups.len(), 2);
        // Both start at sortIndex -1; give them distinct creation times so ordering is
        // deterministic (the same millisecond would fall through to the name).
        store.groups.get_mut(&first).unwrap().added_at_ms = 1;
        store.groups.get_mut(&second).unwrap().added_at_ms = 2;
        assert_eq!(store.groups_sorted()[0].id, first);
        // Lower sortIndex sorts first.
        store.groups.get_mut(&first).unwrap().sort_index = 1;
        assert_eq!(store.groups_sorted()[0].id, second);
        store.sort_groups();
        let sorted = store.groups_sorted();
        assert_eq!(sorted[0].id, second);
        assert_eq!(sorted[1].id, first);
        assert_eq!(sorted[0].sort_index, 0);
        assert_eq!(sorted[1].sort_index, 1);
        assert!(store.rename_group(&first, "Spawn"));
        assert!(!store.rename_group(&first, "  "));
        assert!(store.set_group_visible(&first, false));
        let updated = store.groups.get(&first).unwrap().clone();
        assert!(store.update_group(updated));
        assert!(!store.update_group(WaypointGroup::default()), "unknown id");
        assert!(!store.rename_group("missing", "x"));
    }

    #[test]
    fn delete_group_with_and_without_members() {
        let (mut store, group_id) = store_with_members();
        assert_eq!(store.group_members(&group_id).len(), 2);
        assert_eq!(
            store.delete_group(&group_id, false),
            GroupDelete::Deleted {
                members_removed: 0,
                members_detached: 2
            }
        );
        assert_eq!(store.groups.len(), 0);
        assert_eq!(store.total_waypoints(), 2, "members stay when detached");
        for wp in store.list("mp:a.b", "world") {
            assert!(wp.group_id.is_none());
            assert_eq!(wp.group_index, -1);
        }
        assert_eq!(store.delete_group(&group_id, false), GroupDelete::Missing);

        let (mut store, group_id) = store_with_members();
        assert_eq!(
            store.delete_group(&group_id, true),
            GroupDelete::Deleted {
                members_removed: 2,
                members_detached: 0
            }
        );
        assert_eq!(store.total_waypoints(), 0);
        assert!(store.waypoints.is_empty(), "empty server/world maps are pruned");
    }

    #[test]
    fn assign_group_orders_members() {
        let mut store = LunarWaypointStore::default();
        let group_id = store.create_group("Base", "mp:a.b");
        for name in ["A", "B", "C"] {
            store.insert(
                "mp:a.b",
                "world",
                Waypoint::local(name, Location::new(0.0, 0.0, 0.0), 0, "mp:a.b"),
            );
        }
        assert!(!store.assign_group("mp:a.b", "world", "A", Some("missing")));
        assert!(store.assign_group("mp:a.b", "world", "B", Some(&group_id)));
        assert!(store.assign_group("mp:a.b", "world", "A", Some(&group_id)));
        let members = store.group_members(&group_id);
        assert_eq!(
            members.iter().map(|(_, _, wp)| wp.name.as_str()).collect::<Vec<_>>(),
            vec!["B", "A"]
        );
        assert_eq!(members[0].2.group_index, 0);
        assert_eq!(members[1].2.group_index, 1);
        assert!(store.assign_group("mp:a.b", "world", "B", None));
        assert_eq!(store.group_members(&group_id).len(), 1);
        assert!(!store.assign_group("mp:a.b", "world", "missing", Some(&group_id)));
    }

    #[test]
    fn assign_group_saturates_at_the_index_cap() {
        // `groupIndex` comes straight from disk, so a hostile file can carry i32::MAX;
        // `max + 1` must saturate instead of overflowing (a debug build panics).
        let mut store = LunarWaypointStore::default();
        let group_id = store.create_group("Base", "mp:a.b");
        for name in ["A", "B"] {
            store.insert(
                "mp:a.b",
                "world",
                Waypoint::local(name, Location::new(0.0, 0.0, 0.0), 0, "mp:a.b"),
            );
        }
        let first = store.get_mut("mp:a.b", "world", "A").unwrap();
        first.group_id = Some(group_id.clone());
        first.group_index = i32::MAX;

        assert!(store.assign_group("mp:a.b", "world", "B", Some(&group_id)));
        assert_eq!(
            store.get("mp:a.b", "world", "B").unwrap().group_index,
            i32::MAX
        );
    }

    #[test]
    fn copy_group_gets_a_new_id_and_unique_name() {
        let (mut store, group_id) = store_with_members();
        store.groups.get_mut(&group_id).unwrap().sort_index = 3;
        let copy_id = store.copy_group(&group_id, "Deaths").unwrap();
        assert_ne!(copy_id, group_id);
        let copy = store.groups.get(&copy_id).unwrap();
        assert_eq!(copy.name, "Deaths (1)");
        assert_eq!(copy.sort_index, 3);
        assert!(!copy.is_default);
        assert_eq!(store.group_members(&copy_id).len(), 0, "members are not copied");
        assert!(store.copy_group("missing", "x").is_none());
    }

    #[test]
    fn deleting_a_group_waypoint_still_respects_the_store_guard() {
        let (mut store, group_id) = store_with_members();
        let name = store.group_members(&group_id)[0].2.name.clone();
        store.get_mut("mp:a.b", "world", &name).unwrap().unremovable = true;
        // Group delete with members ignores the per-waypoint guard (Lunar removes by filter).
        assert_eq!(
            store.delete_group(&group_id, true),
            GroupDelete::Deleted {
                members_removed: 2,
                members_detached: 0
            }
        );
        // Ordinary delete still refuses protected waypoints.
        let mut store = LunarWaypointStore::default();
        store.insert(
            "mp:a.b",
            "world",
            Waypoint::local("Pinned", Location::new(0.0, 0.0, 0.0), 0, "mp:a.b"),
        );
        store.get_mut("mp:a.b", "world", "Pinned").unwrap().forced = true;
        assert_eq!(
            store.remove_waypoint("mp:a.b", "world", "Pinned"),
            RemoveOutcome::Protected
        );
    }
}
