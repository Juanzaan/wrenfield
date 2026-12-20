//! Typed models for the 15 WebOSR baseline payloads.
//!
//! The app shell requests these at mount, before any route renders (`fB1([...])` in
//! `index.js`, research/134 section 0 and research/132 section 4.1):
//!
//! `metadata, language, accounts, mods, settings, skyblock, waypoints, assetsClient,
//! friends, conversations, hostedWorlds, colors, cosmeticPreview, uiState, notification`.
//!
//! Field names and nesting are `[LOCAL]` from research/134 (provider catalog and section
//! 3 baseline table). Where 134 only names a field, the leaf type here is `[INFERRED]`
//! from the name and is called out on the struct. Fields whose nested shape is not
//! documented stay [`serde_json::Value`] instead of being invented. Payloads described as
//! "opaque (pushed at runtime)" use [`OpaquePayload`], which round-trips any JSON.
//!
//! Replies are unwrapped (research/132 fixes 3.7/3.8): the reply *is* the Redux
//! `action.payload`, so `metadata` carries `lunarInfo` and `mods` carries `details`.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

/// `metadata.lunarInfo`: the reducers read `lunarInfo.scale` as a number
/// (research/132 fix 3.7). Unknown sibling keys are preserved.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct LunarInfo {
    /// GUI scale. Must be a JSON number, not a string.
    pub scale: f64,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// `metadata` provider.
///
/// `[LOCAL]` field list (134 section 2/3): branch, fullGitHash, legacy, lunarInfo,
/// minecraftVersion, minecraftVersionStr, modern, production, scale, sentrySendErrors,
/// uiBranch, uiGitHash, version. `minecraftVersion` stays a [`Value`] because 134 does
/// not say whether it is a number or a string.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct MetadataPayload {
    pub branch: String,
    pub full_git_hash: String,
    pub legacy: bool,
    pub lunar_info: LunarInfo,
    pub minecraft_version: Value,
    pub minecraft_version_str: String,
    pub modern: bool,
    pub production: bool,
    pub scale: f64,
    pub sentry_send_errors: bool,
    pub ui_branch: String,
    pub ui_git_hash: String,
    pub version: String,
}

impl MetadataPayload {
    /// The scale the Redux metadata reducer actually reads (`lunarInfo.scale`).
    pub fn lunar_scale(&self) -> f64 {
        self.lunar_info.scale
    }
}

/// `language` provider.
///
/// `[LOCAL]` field list (134): active, available, default, defaultLang, forceUnicode,
/// japaneseGlyphVariants, lang. `available` and `lang` stay [`Value`] - 134 does not
/// describe their nested shape.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct LanguagePayload {
    pub active: String,
    pub available: Vec<Value>,
    pub default: String,
    pub default_lang: String,
    pub force_unicode: bool,
    pub japanese_glyph_variants: bool,
    pub lang: Value,
}

/// `accounts` provider.
///
/// `[LOCAL]` field list (134): accounts, addingAccount, loggingIn, selectedAccount.
/// Account object shapes are not documented, so entries stay [`Value`];
/// `selectedAccount` is nullable.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct AccountsPayload {
    pub accounts: Vec<Value>,
    pub adding_account: bool,
    pub logging_in: bool,
    pub selected_account: Option<Value>,
}

/// `mods` provider.
///
/// `[LOCAL]` (134/132 fix 3.8): `initMods` does `e.mods = t.payload.details`, so the reply
/// must always carry a `details` array - `[]` is enough to boot the HUD editor.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct ModsPayload {
    pub details: Vec<Value>,
}

impl ModsPayload {
    /// The minimal reply that boots the app (research/132 fix 3.8).
    pub fn empty() -> Self {
        Self { details: Vec::new() }
    }
}

/// `settings` provider.
///
/// `[LOCAL]` top-level field list (134): controls, features, general, performance, rewind.
/// Each section's nested shape is read by the reducers and is not flattened in 134, so
/// sections stay [`Value`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct SettingsPayload {
    pub controls: Value,
    pub features: Value,
    pub general: Value,
    pub performance: Value,
    pub rewind: Value,
}

/// `skyblock` provider.
///
/// `[LOCAL]` field list (134): isOnSkyBlock, locationId, locations, spiritLeap.
/// `isOnSkyBlock` is modelled as a bool `[INFERRED]` from the name.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct SkyblockPayload {
    pub is_on_sky_block: bool,
    pub location_id: String,
    pub locations: Value,
    pub spirit_leap: Value,
}

/// `waypoints` provider.
///
/// `[LOCAL]` field list (134): activeSortIndex, groups, knownDimensions, loadedWorld,
/// server, waypoints. The reducer indexes `waypoints[world][dimension][]` (134 section 2
/// note), so the nested maps stay [`Value`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct WaypointsPayload {
    pub active_sort_index: i32,
    pub groups: Vec<Value>,
    pub known_dimensions: Vec<Value>,
    pub loaded_world: Value,
    pub server: Value,
    pub waypoints: Value,
}

/// `conversations` provider.
///
/// `[LOCAL]` field list (134): service, threads.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct ConversationsPayload {
    pub service: Value,
    pub threads: Vec<Value>,
}

/// `colors` provider.
///
/// `[LOCAL]` field list (134): colors.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct ColorsPayload {
    pub colors: Value,
}

/// One entry of `uiState.windows`.
///
/// `[LOCAL]` shape (134 section 1.6 / claim 11): `{x,y,width,height,fullscreen,shown}`.
/// Coordinates are `f64` so integer and fractional JSON both deserialize.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct WindowState {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub fullscreen: bool,
    pub shown: bool,
}

/// `uiState` provider.
///
/// `[LOCAL]` field list (134): quickNavigation, sorts, windows. Window ids are
/// host-chosen; the JS registry mounts whatever id the host sends (134 section 1.6).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct UiStatePayload {
    pub quick_navigation: Value,
    pub sorts: Value,
    pub windows: std::collections::BTreeMap<String, WindowState>,
}

impl UiStatePayload {
    pub fn window(&self, id: &str) -> Option<&WindowState> {
        self.windows.get(id)
    }
}

/// A payload 134 describes as "opaque (pushed at runtime)" - any JSON round-trips.
///
/// Used for `assetsClient`, `friends`, `hostedWorlds`, `cosmeticPreview` and
/// `notification`: their nested shapes live in the JS reducers and are not flattened in
/// the research.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(transparent)]
pub struct OpaquePayload(pub Value);

impl OpaquePayload {
    pub fn new(value: Value) -> Self {
        Self(value)
    }

    pub fn value(&self) -> &Value {
        &self.0
    }

    pub fn into_value(self) -> Value {
        self.0
    }
}

impl From<Value> for OpaquePayload {
    fn from(value: Value) -> Self {
        Self(value)
    }
}

/// The 15 baseline payloads as one tagged-by-variant model.
///
/// The provider name is the wire name from 134 section 3; [`BaselinePayload::into_value`]
/// produces the unwrapped JSON reply.
#[derive(Debug, Clone, PartialEq)]
pub enum BaselinePayload {
    Metadata(MetadataPayload),
    Language(LanguagePayload),
    Accounts(AccountsPayload),
    Mods(ModsPayload),
    Settings(SettingsPayload),
    Skyblock(SkyblockPayload),
    Waypoints(WaypointsPayload),
    AssetsClient(OpaquePayload),
    Friends(OpaquePayload),
    Conversations(ConversationsPayload),
    HostedWorlds(OpaquePayload),
    Colors(ColorsPayload),
    CosmeticPreview(OpaquePayload),
    UiState(UiStatePayload),
    Notification(OpaquePayload),
}

impl BaselinePayload {
    /// Wire name of the provider this payload answers.
    pub fn provider_name(&self) -> &'static str {
        match self {
            BaselinePayload::Metadata(_) => "metadata",
            BaselinePayload::Language(_) => "language",
            BaselinePayload::Accounts(_) => "accounts",
            BaselinePayload::Mods(_) => "mods",
            BaselinePayload::Settings(_) => "settings",
            BaselinePayload::Skyblock(_) => "skyblock",
            BaselinePayload::Waypoints(_) => "waypoints",
            BaselinePayload::AssetsClient(_) => "assetsClient",
            BaselinePayload::Friends(_) => "friends",
            BaselinePayload::Conversations(_) => "conversations",
            BaselinePayload::HostedWorlds(_) => "hostedWorlds",
            BaselinePayload::Colors(_) => "colors",
            BaselinePayload::CosmeticPreview(_) => "cosmeticPreview",
            BaselinePayload::UiState(_) => "uiState",
            BaselinePayload::Notification(_) => "notification",
        }
    }

    /// The unwrapped JSON reply for `requestPayload`.
    pub fn into_value(self) -> Value {
        match self {
            BaselinePayload::Metadata(p) => to_value(p),
            BaselinePayload::Language(p) => to_value(p),
            BaselinePayload::Accounts(p) => to_value(p),
            BaselinePayload::Mods(p) => to_value(p),
            BaselinePayload::Settings(p) => to_value(p),
            BaselinePayload::Skyblock(p) => to_value(p),
            BaselinePayload::Waypoints(p) => to_value(p),
            BaselinePayload::AssetsClient(p) => to_value(p),
            BaselinePayload::Friends(p) => to_value(p),
            BaselinePayload::Conversations(p) => to_value(p),
            BaselinePayload::HostedWorlds(p) => to_value(p),
            BaselinePayload::Colors(p) => to_value(p),
            BaselinePayload::CosmeticPreview(p) => to_value(p),
            BaselinePayload::UiState(p) => to_value(p),
            BaselinePayload::Notification(p) => to_value(p),
        }
    }
}

fn to_value<T: Serialize>(value: T) -> Value {
    serde_json::to_value(value).unwrap_or(Value::Null)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::de::DeserializeOwned;
    use serde_json::json;

    fn round_trip<T>(sample: Value)
    where
        T: Serialize + DeserializeOwned + PartialEq + std::fmt::Debug,
    {
        let typed: T = serde_json::from_value(sample.clone()).expect("sample deserializes");
        let back = serde_json::to_value(&typed).expect("typed payload serializes");
        assert_eq!(back, sample, "round-trip changed the payload");
    }

    #[test]
    fn every_baseline_payload_round_trips() {
        round_trip::<MetadataPayload>(json!({
            "branch": "main",
            "fullGitHash": "0123abcd",
            "legacy": false,
            "lunarInfo": {"scale": 2.0, "logoColor": "#b57bff"},
            "minecraftVersion": "1.8.9",
            "minecraftVersionStr": "1.8.9",
            "modern": false,
            "production": true,
            "scale": 2.0,
            "sentrySendErrors": true,
            "uiBranch": "ui-main",
            "uiGitHash": "89abcdef",
            "version": "3.8.9"
        }));
        round_trip::<LanguagePayload>(json!({
            "active": "en_US",
            "available": [{"code": "en_US", "name": "English"}],
            "default": "en_US",
            "defaultLang": "en_US",
            "forceUnicode": false,
            "japaneseGlyphVariants": false,
            "lang": "en_US"
        }));
        round_trip::<AccountsPayload>(json!({
            "accounts": [{"id": "acc-1", "username": "Steve"}],
            "addingAccount": false,
            "loggingIn": true,
            "selectedAccount": {"id": "acc-1"}
        }));
        round_trip::<ModsPayload>(json!({
            "details": [{"id": "fps", "name": "FPS", "enabled": true}]
        }));
        round_trip::<SettingsPayload>(json!({
            "controls": {"keybinds": []},
            "features": [{"id": "hud", "enabled": true}],
            "general": {"theme": "dark"},
            "performance": {"fpsCap": 120},
            "rewind": {"enabled": false}
        }));
        round_trip::<SkyblockPayload>(json!({
            "isOnSkyBlock": true,
            "locationId": "hub",
            "locations": ["hub", "private_island"],
            "spiritLeap": {"enabled": true}
        }));
        round_trip::<WaypointsPayload>(json!({
            "activeSortIndex": 0,
            "groups": [{"id": "group-1", "name": "Deaths"}],
            "knownDimensions": [0, -1, 1],
            "loadedWorld": {"name": "world", "dimension": 0},
            "server": "mp:hypixel.net",
            "waypoints": {"world": {"0": [{"name": "home", "x": 1.0}]}}
        }));
        round_trip::<ConversationsPayload>(json!({
            "service": {"connected": true},
            "threads": [{"id": "thread-1", "unread": 2}]
        }));
        round_trip::<ColorsPayload>(json!({
            "colors": [{"id": "red", "value": -65536}]
        }));
        round_trip::<UiStatePayload>(json!({
            "quickNavigation": {"expanded": false},
            "sorts": {"waypoints": {"index": 0, "ascending": true}},
            "windows": {
                "settings": {
                    "x": 10.0, "y": 20.0, "width": 800.0, "height": 600.0,
                    "fullscreen": false, "shown": true
                }
            }
        }));
        round_trip::<OpaquePayload>(json!({"notifications": [], "unread": 0}));
        round_trip::<OpaquePayload>(json!({"friends": [{"uuid": "f1", "online": true}]}));
        round_trip::<OpaquePayload>(json!({"worlds": [{"id": "w1", "players": 3}]}));
        round_trip::<OpaquePayload>(json!({"preview": null, "equipped": ["cape"]}));
        round_trip::<OpaquePayload>(json!([{"id": "n1", "type": "info", "title": "Hi"}]));
    }

    #[test]
    fn metadata_scale_is_read_from_lunar_info() {
        let meta: MetadataPayload = serde_json::from_value(json!({
            "lunarInfo": {"scale": 3.0},
            "scale": 0.0
        }))
        .unwrap();
        assert_eq!(meta.lunar_scale(), 3.0);
        // Missing fields fall back to defaults instead of failing the mount.
        assert_eq!(meta.branch, "");
        assert!(!meta.production);
    }

    #[test]
    fn mods_empty_boots_the_screen() {
        let mods = ModsPayload::empty();
        assert!(mods.details.is_empty());
        assert_eq!(serde_json::to_value(&mods).unwrap(), json!({"details": []}));
    }

    #[test]
    fn ui_state_windows_are_looked_up_by_host_chosen_id() {
        let ui: UiStatePayload = serde_json::from_value(json!({
            "windows": {"friends": {"x": 1.0, "y": 2.0, "width": 300.0, "height": 200.0,
                                     "fullscreen": false, "shown": true}}
        }))
        .unwrap();
        let friends = ui.window("friends").expect("window id mounts");
        assert!(friends.shown);
        assert_eq!(friends.width, 300.0);
        assert!(ui.window("missing").is_none());
        // Defaults for absent keys keep the window mountable.
        let minimal: WindowState = serde_json::from_value(json!({"shown": true})).unwrap();
        assert_eq!(minimal, WindowState { shown: true, ..WindowState::default() });
    }

    #[test]
    fn baseline_variants_name_their_provider_and_reply_unwrapped() {
        let payload = BaselinePayload::Mods(ModsPayload::empty());
        assert_eq!(payload.provider_name(), "mods");
        let value = payload.into_value();
        assert_eq!(value, json!({"details": []}));
        assert!(value.get("payload").is_none(), "reply must not be wrapped");

        let all = [
            BaselinePayload::Metadata(MetadataPayload::default()),
            BaselinePayload::Language(LanguagePayload::default()),
            BaselinePayload::Accounts(AccountsPayload::default()),
            BaselinePayload::Mods(ModsPayload::default()),
            BaselinePayload::Settings(SettingsPayload::default()),
            BaselinePayload::Skyblock(SkyblockPayload::default()),
            BaselinePayload::Waypoints(WaypointsPayload::default()),
            BaselinePayload::AssetsClient(OpaquePayload::default()),
            BaselinePayload::Friends(OpaquePayload::default()),
            BaselinePayload::Conversations(ConversationsPayload::default()),
            BaselinePayload::HostedWorlds(OpaquePayload::default()),
            BaselinePayload::Colors(ColorsPayload::default()),
            BaselinePayload::CosmeticPreview(OpaquePayload::default()),
            BaselinePayload::UiState(UiStatePayload::default()),
            BaselinePayload::Notification(OpaquePayload::default()),
        ];
        assert_eq!(all.len(), 15);
        let names: Vec<_> = all.iter().map(BaselinePayload::provider_name).collect();
        assert_eq!(names.len(), 15);
        assert_eq!(names[0], "metadata");
        assert_eq!(names[14], "notification");
    }
}
