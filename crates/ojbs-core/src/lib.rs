//! Platform-free core for ojbs: module registry, config, input tracking, hotkey dispatch.
//!
//! Everything here is deterministic and testable without a Windows session. The HUD binary
//! feeds input events in and renders from the state this crate produces.

pub mod apollo;
pub mod clock;
pub mod commands;
pub mod chatmodel;
pub mod chat_patterns;
pub mod colour;
pub mod config;
pub mod cosmetics;
pub mod event_bus;
pub mod game_state;
pub mod hcf;
pub mod hud_content;
pub mod hud_layout;
pub mod hud_model;
pub mod hypixel;
pub mod input;
pub mod keybinds;
pub mod keys;
pub mod lunar_import;
pub mod modules;
pub mod mods_spec;
pub mod options;
pub mod osr;
pub mod server_mappings;
pub mod serverdata;
pub mod sound;
pub mod staff;
pub mod teamview;
pub mod warp;
pub mod waypoint;
pub mod waypoints;

pub use clock::{format_clock, LocalTime};
pub use colour::{Chroma, ChromaType, ColourValue};
pub use config::{Config, ConfigError, GeneralConfig, HotkeyAction, HudConfig, ModuleConfig, Theme};
pub use game_state::{GameState, PotionEffect};
pub use hcf::{
    clamp_dtr, dtr_color, format_dtr, format_dtr_value, is_raidable, parse_dtr_float,
    parse_dtr_token, parse_money, parse_sidebar_lines, parse_tab_entry, raidable_state,
    strip_colour_codes, DtrToken, HcfConfig, HcfRoster, HcfRosterEntry, HcfSidebar,
    RaidableState,
};
pub use hud_layout::{
    clamp_to_screen, hit_test, merge_hud, resolve_and_merge, resolve_element, snap_axis, snap_rect,
    ElementLayout, HudAnchor, HudElementSpec, HudLayoutConfig, MergeMode, MergeSnapshot, Rect,
    TextAlign, VanillaFootprint, VanillaHudId,
};
pub use input::{CpsTracker, InputState, MouseButton};
pub use keybinds::{
    CaptureAction, ClashKey, ConflictEngine, KeybindKind, KeybindOption, KeybindOrigin,
    KeybindRegistry, KeybindsDocument,
};
pub use modules::{find, Anchor, Category, ModuleDef, REGISTRY};
pub use options::{ConstOptionSpec, FactoryMethod, OptionType, OptionValue};
pub use osr::{
    lunar_internal_accept, parse_invoke, Bridge, BridgeError, InvokeMessage, InvokeReply,
    PayloadRegistry, ProviderRequest, PushEvent,
};
pub use sound::{SoundCatalog, SoundEvent, SoundIdMap, SoundOption, SoundOptionKind};
pub use staff::{Badge, BadgeCatalogue, BadgeExpiry, DisplayElements, DisplayModel, DisplaySettings, EquipBadgeRequest, KnownRank, OwnedBadge, RankDisplay, Rgb, StaffError, StaffMod, StaffModState, StaffModUpdate, StaffMods, StaffModsConfig};
pub use teamview::{
    compute_indicators, CoordinateScale, EdgeIndicator, EdgeSide, LocalPlayerState, Position,
    TeamMemberSnapshot, TeamViewConfig, TeammateIndicator,
};
pub use warp::{Approx2d, Camera, CameraPair, Depth, Reprojection, WarpParams};
pub use waypoint::{ApolloWaypointBridge, LcWaypointFile, LunarWaypointStore, WaypointChatPatterns};
pub use waypoints::{Location, RenderConfig, Waypoint, WaypointGroup, WaypointStore};
