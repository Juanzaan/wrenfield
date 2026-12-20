//! WebOSR host data plane: payload models, provider registry and the JS bridge.
//!
//! Ported from `research/134-webosr-payload-providers.md` (with `research/131` and
//! `research/132` for the bridge contract). Every field name marked `[LOCAL]` below comes
//! from 134; leaf types that the research only names (never shows) are `[INFERRED]` and
//! are documented on the struct that owns them.
//!
//! The pieces:
//!
//! - [`payloads`] - typed models for the 15 baseline payloads the app shell requests at
//!   mount: `metadata, language, accounts, mods, settings, skyblock, waypoints,
//!   assetsClient, friends, conversations, hostedWorlds, colors, cosmeticPreview,
//!   uiState, notification` (134 section 0/3).
//! - [`routes`] - the per-route requirement table from 134 section 3: route -> extra
//!   provider names and payload types on top of the baseline.
//! - [`events`] - the Java -> JS push events `data:<provider>`, `route`, `overlay`,
//!   `option:update`, `pickedColor` (134 section 1.5).
//! - [`registry`] - a named provider registry (`requestPayload`), route resolution and
//!   the bounded push queue.
//! - [`bridge`] - `lunarInternalInvoke` parsing into a typed [`bridge::ProviderRequest`]
//!   and `lunarInternalAccept` response building.
//!
//! Reply rule that shapes everything here (134 section 1.4, spike fixes 3.7/3.8): payload
//! replies are the payload object itself, never `{"payload": ...}`, and `mods` must carry
//! `details`.

pub mod bridge;
pub mod events;
pub mod payloads;
pub mod registry;
pub mod routes;

pub use bridge::{
    lunar_internal_accept, parse_invoke, AcceptResponse, Bridge, BridgeError, InvokeMessage,
    InvokeReply, ProviderRequest, MAX_ARG_CHARS, MAX_INVOKE_ARGS,
};
pub use events::{AcceptError, OptionUpdate, PickedColor, PushEvent, RouteState};
pub use payloads::{
    AccountsPayload, BaselinePayload, ColorsPayload, ConversationsPayload, LanguagePayload,
    LunarInfo, MetadataPayload, ModsPayload, OpaquePayload, SettingsPayload, SkyblockPayload,
    UiStatePayload, WaypointsPayload, WindowState,
};
pub use registry::{PayloadRegistry, RegistryError, MAX_PROVIDERS, MAX_PUSH_QUEUE};
pub use routes::{
    baseline_requirements, route_requirements, route_spec, PayloadType, ProviderRequirement,
    RouteSpec, BASELINE, ROUTES,
};
