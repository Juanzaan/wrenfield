//! The 1.8.9 (protocol 47) packet-id registry.
//!
//! [`PACKET_KINDS`] is generated at build time by `build.rs` from
//! `data/packets-1.8.9.tsv`, which is the single checked-in source of truth for
//! ids and names (its header documents where they came from). Ids are scoped per
//! state and direction, so a lookup always takes both.
//!
//! ```
//! use ojbs_proto::packet::{Direction, State};
//! use ojbs_proto::registry::lookup;
//!
//! let kind = lookup(State::Play, Direction::Clientbound, 0x08).unwrap();
//! assert_eq!(kind.name, "Player Position And Look");
//! assert_eq!(lookup(State::Play, Direction::Serverbound, 0x08).unwrap().name, "Player Block Placement");
//! assert!(lookup(State::Play, Direction::Clientbound, 0x99).is_none());
//! ```

use crate::packet::{Direction, State};

/// One registered packet: its id, the state and direction it is valid in, and
/// the 1.8.9 name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PacketKind {
    pub state: State,
    pub direction: Direction,
    pub id: i32,
    pub name: &'static str,
}

include!(concat!(env!("OUT_DIR"), "/packet_registry.rs"));

/// Look up one packet by state, direction and id.
///
/// The table is sorted by `(state, direction, id)`, so this is a binary search.
pub fn lookup(state: State, direction: Direction, id: i32) -> Option<&'static PacketKind> {
    PACKET_KINDS
        .binary_search_by_key(&(state as u8, direction as u8, id), |kind| {
            (kind.state as u8, kind.direction as u8, kind.id)
        })
        .ok()
        .map(|index| &PACKET_KINDS[index])
}

/// The registered name for one id, if any.
pub fn name_of(state: State, direction: Direction, id: i32) -> Option<&'static str> {
    lookup(state, direction, id).map(|kind| kind.name)
}

/// The id registered for one name, if any. Names are unique within a
/// state/direction pair.
pub fn id_of(state: State, direction: Direction, name: &str) -> Option<i32> {
    PACKET_KINDS
        .iter()
        .find(|kind| kind.state == state && kind.direction == direction && kind.name == name)
        .map(|kind| kind.id)
}

/// Every registered packet for one state and direction, in id order.
pub fn kinds(state: State, direction: Direction) -> impl Iterator<Item = &'static PacketKind> {
    PACKET_KINDS
        .iter()
        .filter(move |kind| kind.state == state && kind.direction == direction)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn registry_is_complete_and_duplicate_free() {
        let mut ids = HashSet::new();
        let mut names = HashSet::new();
        for kind in PACKET_KINDS {
            assert!(ids.insert((kind.state, kind.direction, kind.id)), "duplicate id {kind:?}");
            assert!(names.insert((kind.state, kind.direction, kind.name)), "duplicate name {kind:?}");
        }

        // Counts per state and direction, from the 1.8.9 protocol (the srg class
        // inventory cross-check in the data file header).
        let count = |state, direction| kinds(state, direction).count();
        assert_eq!(count(State::Handshake, Direction::Serverbound), 1);
        assert_eq!(count(State::Handshake, Direction::Clientbound), 0);
        assert_eq!(count(State::Status, Direction::Serverbound), 2);
        assert_eq!(count(State::Status, Direction::Clientbound), 2);
        assert_eq!(count(State::Login, Direction::Serverbound), 2);
        assert_eq!(count(State::Login, Direction::Clientbound), 4);
        assert_eq!(count(State::Play, Direction::Serverbound), 26);
        assert_eq!(count(State::Play, Direction::Clientbound), 74);
        assert_eq!(PACKET_KINDS.len(), 111);
    }

    #[test]
    fn ids_are_contiguous_where_1_8_9_defines_them() {
        for (state, direction) in [
            (State::Status, Direction::Serverbound),
            (State::Status, Direction::Clientbound),
            (State::Login, Direction::Serverbound),
            (State::Login, Direction::Clientbound),
            (State::Play, Direction::Serverbound),
            (State::Play, Direction::Clientbound),
        ] {
            let ids: Vec<i32> = kinds(state, direction).map(|kind| kind.id).collect();
            assert_eq!(
                ids,
                (0..ids.len() as i32).collect::<Vec<_>>(),
                "{state:?} {direction:?} ids are not 0..n"
            );
        }
    }

    #[test]
    fn lookups_are_scoped_per_state_and_direction() {
        assert_eq!(
            lookup(State::Play, Direction::Clientbound, 0x00).unwrap().name,
            "Keep Alive"
        );
        assert_eq!(
            lookup(State::Play, Direction::Serverbound, 0x00).unwrap().name,
            "Keep Alive"
        );
        assert_eq!(
            lookup(State::Status, Direction::Clientbound, 0x00).unwrap().name,
            "Response"
        );
        assert_eq!(
            lookup(State::Handshake, Direction::Serverbound, 0x00).unwrap().name,
            "Handshake"
        );
        assert!(lookup(State::Handshake, Direction::Clientbound, 0x00).is_none());
        assert!(lookup(State::Play, Direction::Clientbound, 0x4A).is_none());
        assert!(lookup(State::Play, Direction::Clientbound, -1).is_none());

        assert_eq!(name_of(State::Login, Direction::Clientbound, 0x03), Some("Set Compression"));
        assert_eq!(name_of(State::Play, Direction::Serverbound, 0x17), Some("Plugin Message"));
        assert_eq!(id_of(State::Play, Direction::Clientbound, "Disconnect"), Some(0x40));
        assert_eq!(id_of(State::Play, Direction::Clientbound, "Nope"), None);
    }
}
