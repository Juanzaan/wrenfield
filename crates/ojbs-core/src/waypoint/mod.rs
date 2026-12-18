//! Lunar's waypoint system, rebuilt from `research/68-lunar-waypoints-shared-data-re.md`.
//!
//! This module owns the pieces the older `waypoints` module does not: the full
//! `GuiHandler2`/`GuiHandler` data model with the server-handled flag, `waypoints.json`
//! loading with backup and hostile-input limits, Apollo server-waypoint binding, runtime
//! `waypoint-patterns.json` matching for chat coordinates, group CRUD, and the
//! `.lcwaypoint` share format.
//!
//! ```
//! use ojbs_core::waypoint::{LunarWaypointStore, WaypointChatPatterns};
//!
//! let patterns = WaypointChatPatterns::defaults();
//! let hit = patterns.first_match("base at X: 100, Y: 64, Z: -200").unwrap();
//! assert_eq!(hit.click_command, "/lc_waypoint_chat [100, 64, -200]");
//!
//! let store = LunarWaypointStore::default();
//! assert_eq!(store.total_waypoints(), 0);
//! ```
//!
//! Layout:
//!
//! - [`model`] — `Waypoint` (18 Lunar fields) and `WaypointGroup`.
//! - [`store`] — the `waypoints.json` envelope, atomic save with `.bak`, name-keyed CRUD.
//! - [`apollo_bridge`] — Display/Hide/Show/Remove/Reset binding, block-centre pins.
//! - [`patterns`] — `waypoint-patterns.json` loading and chat coordinate candidates.
//! - [`groups`] — group create/update/delete/sort/copy and member assignment.
//! - [`lcwaypoint`] — export/import of the `.lcwaypoint` share wrapper.

pub mod apollo_bridge;
pub mod groups;
pub mod lcwaypoint;
pub mod model;
pub mod patterns;
pub mod store;

pub use apollo_bridge::{waypoint_from_display, ApolloWaypointBridge};
pub use groups::GroupDelete;
pub use lcwaypoint::{
    ContextTree, GroupContext, ImportSummary, LcWaypointFile, WaypointTree, LCWAYPOINT_EXTENSION,
};
pub use model::{Waypoint, WaypointGroup, DEATH_TYPE, GROUP_TYPE, SERVER_TYPE, WAYPOINT_TYPE};
pub use patterns::{
    click_command, format_coord, parse_chat_command, parse_triple, WaypointCandidate,
    WaypointChatPatterns, CHAT_COMMAND, DEFAULT_PATTERNS_JSON,
};
pub use store::{
    classify_server_key, default_waypoints_path, LunarWaypointStore, RemoveOutcome, ServerKind,
    WaypointError, WorldMap, MAX_FILE_BYTES, MAX_GROUPS, MAX_WAYPOINTS,
};
