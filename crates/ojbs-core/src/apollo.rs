//! Apollo plugin-channel codec (`lunar:apollo`) for the waypoint messages, plus the live
//! server-waypoint state machine.
//!
//! Wire format (verified against `com.lunarclient.apollo.network.ApolloNetworkManager` and
//! the protobuf descriptors embedded in `lunar.jar`):
//!
//! - A plugin payload is a serialized `google.protobuf.Any`: field 1 `type_url` (string),
//!   field 2 `value` (bytes holding the encoded Apollo message). `Any.pack()` produces
//!   `type.googleapis.com/lunarclient.apollo.waypoint.v1.<MessageName>`.
//! - `lunarclient.apollo.waypoint.v1` messages:
//!   - `DisplayWaypointMessage`: 1 name, 2 location (`BlockLocation`), 3 color (`Color`),
//!     4 prevent_removal, 5 hidden, 6 show_beam, 7 highlight_block,
//!     8 highlight_block_line_width (float), 9 style (`WaypointTextStyle`)
//!   - `ShowWaypointMessage` / `HideWaypointMessage` / `RemoveWaypointMessage`: 1 name
//!   - `ResetWaypointsMessage`: empty
//!   - `BlockLocation`: 1 world, 2 x, 3 y, 4 z (`sint32`, zigzag)
//!   - `Color`: 1 color (`int32`, ARGB bits)
//!   - `WaypointTextStyle`: 1 show_text, 2 only_show_text_when_looking_near, 3 show_icons,
//!     4 text_icon_scale, 5 label_scale, 6 box_padding, 7 box_borders, 8 text_shadow,
//!     9 show_distance
//!
//! Extended codec (`decode_any_ext` / `encode_any_ext` / [`ApolloAnyMessage`]) covers the
//! module messages vendored under `research/apollo/protos/lunarclient/apollo/**`: beam,
//! border, cooldown, notification, title, configurable, team, staffmod, cosmetic, and player
//! (world update + handshake). [`decode_any`] / [`encode_any`] / [`ApolloMessage`] remain the
//! waypoint-only surface the agent uses today and keep their original behavior (non-waypoint
//! types still come back as [`ApolloMessage::Unsupported`] there).
//!
//! The remaining vendored families (hologram, marker, nametag, glow, limb, entity,
//! modsetting, chat, stopwatch, pingmarker, serverlink, inventory, button, nickhider,
//! richpresence, transfer, coloredfire, heightlimit, paynow, tebex, tntcountdown,
//! totemcounter, vignette, evnt and packetenrichment) decode through the same
//! [`decode_any_ext`] dispatch into their own [`ApolloAnyMessage`] variants.
//!
//! The protobuf wire subset covers varint, fixed32/float, fixed64/double, length-delimited
//! bytes/string/message, zigzag `sint32`, packed repeated scalars/enums, protobuf map entries,
//! oneofs, `google.protobuf.Duration`, and `google.protobuf.Value` / `ListValue` / `Struct`.
//! Unknown fields are skipped so a newer schema revision stays decodable; unknown message
//! types come back as `Unsupported` instead of an error. Repeated fields, map entries, nesting
//! depth, and payload size are capped (see [`MAX_MESSAGE_BYTES`], [`MAX_REPEATED_ITEMS`],
//! [`MAX_DEPTH`]).

use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

pub mod beam;
pub mod border;
pub mod button;
pub mod chat;
pub mod coloredfire;
pub mod common;
pub mod configurable;
pub mod cooldown;
pub mod cosmetic;
pub mod entity;
pub mod evnt;
pub mod event_bus;
pub mod glow;
pub mod heightlimit;
pub mod hologram;
pub mod hud;
pub mod inventory;
pub mod limb;
pub mod marker;
pub mod waypoint;
pub mod modsetting;
pub mod nametag;
pub mod nickhider;
pub mod notification;
pub mod packetenrichment;
pub mod paynow;
pub mod pingmarker;
pub mod player;
pub mod richpresence;
pub mod serverlink;
pub mod staffmod;
pub mod stopwatch;
pub mod team;
pub mod tebex;
pub mod tntcountdown;
pub mod title;
pub mod totemcounter;
pub mod transfer;
pub mod vignette;
mod wire;

pub use beam::{
    decode_display_beacon_beam, encode_display_beacon_beam, BeamMessage, DisplayBeaconBeam,
    DISPLAY_BEACON_BEAM_TYPE, REMOVE_BEACON_BEAM_TYPE, RESET_BEACON_BEAMS_TYPE,
};
pub use border::{
    decode_display_border, encode_display_border, BorderMessage, DisplayBorder, DISPLAY_BORDER_TYPE,
    REMOVE_BORDER_TYPE, RESET_BORDERS_TYPE,
};
pub use button::{
    decode_button, decode_button_content, decode_button_content_part, decode_button_size,
    decode_button_tooltip, decode_button_update, decode_select_chat_tab_action, encode_button,
    encode_button_content, encode_button_content_part, encode_button_size, encode_button_tooltip,
    encode_button_update, encode_select_chat_tab_action, Button, ButtonClientAction,
    ButtonContent, ButtonContentPart, ButtonContentPartKind, ButtonMessage, ButtonOnClick,
    ButtonShape, ButtonSize, ButtonTooltip, ButtonUpdate, SelectChatTabAction,
    BUTTON_CONTENT_PART_TYPE, BUTTON_CONTENT_TYPE, BUTTON_SIZE_TYPE, BUTTON_TOOLTIP_TYPE,
    BUTTON_TYPE, BUTTON_UPDATE_TYPE, SELECT_CHAT_TAB_ACTION_TYPE,
};
pub use chat::{
    decode_chat_button, decode_chat_popup, decode_chat_popup_option, decode_chat_popup_response,
    decode_chat_tab, decode_display_chat_buttons, decode_display_chat_popup,
    decode_display_chat_tabs, decode_remove_chat_button, decode_remove_chat_popup,
    decode_remove_chat_tab, decode_remove_live_chat_message, decode_display_live_chat_message,
    decode_update_chat_button, decode_update_chat_tab, encode_chat_button, encode_chat_popup,
    encode_chat_popup_option, encode_chat_popup_response, encode_chat_tab,
    encode_display_chat_buttons, encode_display_chat_popup, encode_display_chat_tabs,
    encode_remove_chat_button, encode_remove_chat_popup, encode_remove_chat_tab,
    encode_remove_live_chat_message, encode_display_live_chat_message, encode_update_chat_button,
    encode_update_chat_tab, ChatButton, ChatMessage, ChatPopup, ChatPopupOption,
    ChatPopupOptionOnClick, ChatPopupResponse, ChatPopupStatus, ChatTab, DisplayChatButtons,
    DisplayChatPopup, DisplayChatTabs, DisplayLiveChatMessage, RemoveChatButton, RemoveChatPopup,
    RemoveChatTab, RemoveLiveChatMessage, UpdateChatButton, UpdateChatTab,
    CHAT_BUTTON_TYPE, CHAT_POPUP_OPTION_TYPE, CHAT_POPUP_RESPONSE_TYPE, CHAT_POPUP_TYPE,
    CHAT_TAB_TYPE, DISPLAY_CHAT_BUTTONS_TYPE, DISPLAY_CHAT_POPUP_TYPE, DISPLAY_CHAT_TABS_TYPE,
    DISPLAY_LIVE_CHAT_MESSAGE_TYPE, REMOVE_CHAT_BUTTON_TYPE, REMOVE_CHAT_POPUP_TYPE,
    REMOVE_CHAT_TAB_TYPE, REMOVE_LIVE_CHAT_MESSAGE_TYPE, RESET_CHAT_BUTTONS_TYPE,
    RESET_CHAT_POPUPS_TYPE, RESET_CHAT_TABS_TYPE, UPDATE_CHAT_BUTTON_TYPE, UPDATE_CHAT_TAB_TYPE,
};
pub use common::*;
pub use configurable::{
    decode_configurable_settings, decode_override_configurable_settings,
    encode_configurable_settings, encode_override_configurable_settings, ConfigurableMessage,
    ConfigurableSettings, ConfigurableTarget, OverrideConfigurableSettings,
    CONFIGURABLE_SETTINGS_TYPE, OVERRIDE_CONFIGURABLE_SETTINGS_TYPE,
};
pub use cooldown::{
    decode_cooldown_style, decode_display_cooldown, encode_cooldown_style, encode_display_cooldown,
    CooldownMessage, CooldownStyle, DisplayCooldown, DISPLAY_COOLDOWN_TYPE, REMOVE_COOLDOWN_TYPE,
    RESET_COOLDOWNS_TYPE,
};
pub use event_bus::{
    ApolloEvent, ApolloEventBus, ApolloEventBusSnapshot, BeamView, BorderView, CooldownView,
    NotificationView, TeamView,
};
pub use cosmetic::{
    decode_body_options, decode_cloak_options, decode_cosmetic, decode_display_spray, decode_emote, decode_equip_npc_cosmetics, decode_hat_options, decode_pet_options,
    decode_remove_spray, decode_reset_npc_cosmetics, decode_start_npc_emote,
    decode_stop_npc_emote, decode_unequip_npc_cosmetics, encode_body_options,
    encode_cloak_options, encode_cosmetic, encode_display_spray, encode_emote,
    encode_equip_npc_cosmetics, encode_hat_options, encode_pet_options, encode_remove_spray,
    encode_reset_npc_cosmetics, encode_start_npc_emote, encode_stop_npc_emote,
    encode_unequip_npc_cosmetics, BodyOptions, CloakOptions, Cosmetic, CosmeticMessage,
    CosmeticOptions, Direction, DisplaySpray, Emote, EquipNpcCosmetics, HatOptions, PetOptions,
    RemoveSpray, ResetNpcCosmetics, StartNpcEmote, StopNpcEmote, UnequipNpcCosmetics,
    DISPLAY_SPRAY_TYPE, EQUIP_NPC_COSMETICS_TYPE, REMOVE_SPRAY_TYPE, RESET_NPC_COSMETICS_TYPE,
    RESET_NPC_EMOTES_TYPE, RESET_SPRAYS_TYPE, START_NPC_EMOTE_TYPE, STOP_NPC_EMOTE_TYPE,
    UNEQUIP_NPC_COSMETICS_TYPE,
};
pub use entity::{
    decode_flip_entity, decode_override_rainbow_sheep, decode_reset_fliped_entity,
    decode_reset_rainbow_sheep, encode_flip_entity, encode_override_rainbow_sheep,
    encode_reset_fliped_entity, encode_reset_rainbow_sheep, EntityMessage, FlipEntity,
    OverrideRainbowSheep, ResetFlipedEntity, ResetRainbowSheep, FLIP_ENTITY_TYPE,
    OVERRIDE_RAINBOW_SHEEP_TYPE, RESET_FLIPED_ENTITY_TYPE, RESET_RAINBOW_SHEEP_TYPE,
};
pub use evnt::{
    decode_character_ability, decode_close_gui, decode_event_game_overview,
    decode_event_overview, decode_event_player, decode_event_player_status,
    decode_event_status_overview, decode_event_team_status, decode_open_gui,
    decode_override_character, decode_override_character_ability, decode_override_character_cosmetic,
    decode_override_character_suit_resources, decode_override_cosmetic_resources,
    decode_override_heart_texture, decode_update_cosmetics, encode_character_ability,
    encode_close_gui, encode_event_game_overview, encode_event_overview, encode_event_player,
    encode_event_player_status, encode_event_status_overview, encode_event_team_status,
    encode_open_gui, encode_override_character, encode_override_character_ability,
    encode_override_character_cosmetic, encode_override_character_suit_resources,
    encode_override_cosmetic_resources, encode_override_heart_texture, encode_update_cosmetics,
    CharacterAbility, CharacterType, CloseGui, EventGameOverview, EventOverview, EventPlayer,
    EventPlayerStatus, EventStatusOverview, EventTeamStatus, EvntMessage, GuiType, OpenGui,
    OverrideCharacter, OverrideCharacterAbility, OverrideCharacterCosmetic,
    OverrideCharacterSuitResources, OverrideCosmeticResources, OverrideHeartTexture,
    UpdateCosmetics, CHARACTER_ABILITY_TYPE, CLOSE_GUI_TYPE, EVENT_GAME_OVERVIEW_TYPE,
    EVENT_OVERVIEW_TYPE, EVENT_PLAYER_STATUS_TYPE, EVENT_PLAYER_TYPE, EVENT_STATUS_OVERVIEW_TYPE,
    EVENT_TEAM_STATUS_TYPE, OPEN_GUI_TYPE, OVERRIDE_CHARACTER_ABILITY_TYPE,
    OVERRIDE_CHARACTER_COSMETIC_TYPE, OVERRIDE_CHARACTER_SUIT_RESOURCES_TYPE,
    OVERRIDE_CHARACTER_TYPE, OVERRIDE_COSMETIC_RESOURCES_TYPE, OVERRIDE_HEART_TEXTURE_TYPE,
    RESET_HEART_TEXTURE_TYPE, UPDATE_COSMETICS_TYPE,
};
pub use glow::{
    decode_override_glow_effect, decode_reset_glow_effect, encode_override_glow_effect,
    encode_reset_glow_effect, GlowMessage, OverrideGlowEffect, ResetGlowEffect,
    OVERRIDE_GLOW_EFFECT_TYPE, RESET_GLOW_EFFECTS_TYPE, RESET_GLOW_EFFECT_TYPE,
};
pub use hologram::{
    decode_display_hologram, encode_display_hologram, DisplayHologram, HologramMessage,
    DISPLAY_HOLOGRAM_TYPE, REMOVE_HOLOGRAM_TYPE, RESET_HOLOGRAMS_TYPE,
};
pub use hud::{decode_hud_position, encode_hud_position, HudPosition};
pub use inventory::{
    decode_display_inventory_buttons, decode_inventory_button, decode_remove_inventory_button,
    decode_update_inventory_button, encode_display_inventory_buttons, encode_inventory_button,
    encode_remove_inventory_button, encode_update_inventory_button, DisplayInventoryButtons,
    InventoryButton, InventoryButtonBox, InventoryMessage, InventoryType, RemoveInventoryButton,
    UpdateInventoryButton, DISPLAY_INVENTORY_BUTTONS_TYPE, INVENTORY_BUTTON_TYPE,
    REMOVE_INVENTORY_BUTTON_TYPE, RESET_INVENTORY_BUTTONS_TYPE, UPDATE_INVENTORY_BUTTON_TYPE,
};
pub use limb::{
    decode_hide_armor_pieces, decode_hide_body_part, decode_reset_armor_pieces,
    decode_reset_body_part, encode_hide_armor_pieces, encode_hide_body_part,
    encode_reset_armor_pieces, encode_reset_body_part, ArmorPiece, BodyPart, HideArmorPieces,
    HideBodyPart, LimbMessage, ResetArmorPieces, ResetBodyPart, HIDE_ARMOR_PIECES_TYPE,
    HIDE_BODY_PART_TYPE, RESET_ARMOR_PIECES_TYPE, RESET_BODY_PART_TYPE,
};
pub use marker::{
    decode_block_target, decode_danger_marker, decode_entity_target, decode_info_marker, decode_interest_marker, decode_item_target, decode_marker_color, decode_normal_marker,
    decode_marker_flag, decode_marker_style, decode_marker_target, decode_player_target,
    decode_display_marker, encode_block_target, encode_danger_marker, encode_entity_target, encode_info_marker, encode_interest_marker, encode_item_target, encode_normal_marker,
    encode_marker_color, encode_marker_flag, encode_marker_style, encode_marker_target,
    encode_player_target, encode_display_marker, BlockTarget, DisplayMarker, EntityTarget,
    ItemTarget, MarkerColor, MarkerDescriptionDisplay, MarkerDisplayCondition, MarkerFlag,
    MarkerFlagKind, MarkerMessage, MarkerOwnerDisplay, MarkerStyle, MarkerTarget,
    MarkerTargetKind, PlayerTarget, DISPLAY_MARKER_TYPE, REMOVE_MARKER_TYPE, RESET_MARKERS_TYPE,
};
pub use modsetting::{
    decode_installed_mods_request, decode_installed_mods_response, decode_mod,
    decode_mod_group, decode_mod_option_status, decode_mod_status_request,
    decode_mod_status_response, encode_installed_mods_request, encode_installed_mods_response,
    encode_mod, encode_mod_group, encode_mod_option_status, encode_mod_status_request,
    encode_mod_status_response, InstalledModsRequest, InstalledModsResponse, Mod, ModGroup,
    ModGroupType, ModOptionStatus, ModSettingMessage, ModStatusRequest, ModStatusResponse,
    INSTALLED_MODS_REQUEST_TYPE, INSTALLED_MODS_RESPONSE_TYPE, MOD_GROUP_TYPE,
    MOD_OPTION_STATUS_TYPE, MOD_STATUS_REQUEST_TYPE, MOD_STATUS_RESPONSE_TYPE, MOD_TYPE,
};
pub use nametag::{
    decode_override_nametag, decode_reset_nametag, encode_override_nametag, encode_reset_nametag,
    NametagMessage, NametagVisibilityOverride, OverrideNametag, ResetNametag,
    OVERRIDE_NAMETAG_TYPE, RESET_NAMETAGS_TYPE, RESET_NAMETAG_TYPE,
};
pub use nickhider::{
    decode_override_nick_hider, encode_override_nick_hider, NickHiderMessage, OverrideNickHider,
    OVERRIDE_NICK_HIDER_TYPE, RESET_NICK_HIDER_TYPE,
};
pub use notification::{
    decode_display_notification, encode_display_notification, DisplayNotification,
    NotificationMessage, DISPLAY_NOTIFICATION_TYPE, RESET_NOTIFICATIONS_TYPE,
};
pub use pingmarker::{
    decode_display_player_ping, decode_remove_ping_marker_type, decode_remove_player_ping,
    decode_request_player_ping, decode_set_ping_marker_type, decode_set_ping_marker_types,
    encode_display_player_ping, encode_remove_ping_marker_type, encode_remove_player_ping,
    encode_request_player_ping, encode_set_ping_marker_type, encode_set_ping_marker_types,
    DisplayPlayerPing, PingMarkerMessage, RemovePingMarkerType, RemovePlayerPing,
    RequestPlayerPing, SetPingMarkerType, SetPingMarkerTypes, DISPLAY_PLAYER_PING_TYPE,
    REMOVE_PING_MARKER_TYPE_TYPE, REMOVE_PLAYER_PING_TYPE, REQUEST_PLAYER_PING_TYPE,
    RESET_PING_MARKER_TYPES_TYPE, RESET_PLAYER_PING_TYPE, SET_PING_MARKER_TYPES_TYPE,
    SET_PING_MARKER_TYPE_TYPE,
};
pub use richpresence::{
    decode_override_server_rich_presence, encode_override_server_rich_presence,
    OverrideServerRichPresence, RichPresenceMessage, OVERRIDE_SERVER_RICH_PRESENCE_TYPE,
    RESET_SERVER_RICH_PRESENCE_TYPE,
};
pub use serverlink::{
    decode_add_server_link, decode_override_server_link_resource, decode_remove_server_link,
    decode_server_link, encode_add_server_link, encode_override_server_link_resource,
    encode_remove_server_link, encode_server_link, AddServerLink, OverrideServerLinkResource,
    RemoveServerLink, ServerLink, ServerLinkMessage, ADD_SERVER_LINK_TYPE,
    OVERRIDE_SERVER_LINK_RESOURCE_TYPE, REMOVE_SERVER_LINK_TYPE, RESET_SERVER_LINKS_TYPE,
    RESET_SERVER_LINK_RESOURCE_TYPE, SERVER_LINK_TYPE,
};
pub use stopwatch::{
    decode_add_stopwatch, decode_add_timer, decode_stopwatch_id, encode_add_stopwatch,
    encode_add_timer, encode_stopwatch_id, AddStopwatch, AddTimer, StopwatchId, StopwatchMessage,
    ADD_STOPWATCH_TYPE, ADD_TIMER_TYPE, REMOVE_STOPWATCH_TYPE, REMOVE_TIMER_TYPE,
    RESET_STOPWATCHES_TYPE, RESET_STOPWATCH_TYPE, RESET_TIMERS_TYPE, RESET_TIMER_TYPE,
    START_STOPWATCH_TYPE, START_TIMER_TYPE, STOP_STOPWATCH_TYPE, STOP_TIMER_TYPE,
};
pub use transfer::{
    decode_ping_data, decode_ping_request, decode_ping_response, decode_transfer_request,
    decode_transfer_response, encode_ping_data, encode_ping_request, encode_ping_response,
    encode_transfer_request, encode_transfer_response, PingData, PingRequest, PingResponse,
    PingStatus, TransferMessage, TransferRequest, TransferResponse, TransferStatus,
    PING_DATA_TYPE, PING_REQUEST_TYPE, PING_RESPONSE_TYPE, TRANSFER_REQUEST_TYPE,
    TRANSFER_RESPONSE_TYPE,
};
pub use player::{
    decode_lunar_client_version, decode_minecraft_version, decode_mod_message,
    decode_player_handshake, decode_update_player_world, encode_lunar_client_version,
    encode_minecraft_version, encode_mod_message, encode_player_handshake,
    encode_player_handshake_1_8_9, encode_update_player_world, EmbeddedCheckoutSupport,
    LunarClientVersion, MinecraftVersion, ModMessage, ModType, PlayerHandshake, UpdatePlayerWorld,
    MINECRAFT_VERSION_1_8_9, PLAYER_HANDSHAKE_TYPE, UPDATE_PLAYER_WORLD_TYPE,
};
pub use staffmod::{
    decode_disable_staff_mods, decode_enable_staff_mods, encode_disable_staff_mods,
    encode_enable_staff_mods, DisableStaffMods, EnableStaffMods, StaffMod, StaffModMessage,
    DISABLE_STAFF_MODS_TYPE, ENABLE_STAFF_MODS_TYPE,
};
pub use team::{
    decode_team_member, decode_update_team_members, encode_team_member,
    encode_update_team_members, TeamMember, TeamMessage, UpdateTeamMembers,
    RESET_TEAM_MEMBERS_TYPE, UPDATE_TEAM_MEMBERS_TYPE,
};
pub use title::{
    decode_display_title, encode_display_title, DisplayTitle, TitleMessage, TitleType,
    DISPLAY_TITLE_TYPE, RESET_TITLES_TYPE,
};
pub use coloredfire::{
    decode_override_colored_fire, decode_reset_colored_fire, encode_override_colored_fire,
    encode_reset_colored_fire, ColoredFireMessage, OverrideColoredFire, ResetColoredFire,
    OVERRIDE_COLORED_FIRE_TYPE, RESET_COLORED_FIRES_TYPE, RESET_COLORED_FIRE_TYPE,
};
pub use heightlimit::{
    decode_override_height_limit, decode_remove_height_limit, encode_override_height_limit,
    encode_remove_height_limit, HeightLimitMessage, OverrideHeightLimit, RemoveHeightLimit,
    OVERRIDE_HEIGHT_LIMIT_TYPE, REMOVE_HEIGHT_LIMIT_TYPE, RESET_HEIGHT_LIMITS_TYPE,
};
pub use packetenrichment::{
    decode_block_hit, decode_entity_hit, decode_packet_info, decode_player_attack,
    decode_player_chat_close, decode_player_chat_open, decode_player_info,
    decode_player_inventory_close, decode_player_inventory_open, decode_player_use_item,
    decode_player_use_item_bucket, decode_ray_trace_result, encode_block_hit, encode_entity_hit,
    encode_packet_info, encode_player_attack, encode_player_chat_close, encode_player_chat_open,
    encode_player_info, encode_player_inventory_close, encode_player_inventory_open,
    encode_player_use_item, encode_player_use_item_bucket, encode_ray_trace_result, BlockHit,
    EntityHit, PacketEnrichmentMessage, PacketInfo, PlayerAttack, PlayerChatClose,
    PlayerChatOpen, PlayerInfo, PlayerInventoryClose, PlayerInventoryOpen, PlayerUseItem,
    PlayerUseItemBucket, RayTraceHit, RayTraceResult, BLOCK_HIT_TYPE, ENTITY_HIT_TYPE, MISS_TYPE,
    PACKET_INFO_TYPE, PLAYER_ATTACK_TYPE, PLAYER_CHAT_CLOSE_TYPE, PLAYER_CHAT_OPEN_TYPE,
    PLAYER_INFO_TYPE, PLAYER_INVENTORY_CLOSE_TYPE, PLAYER_INVENTORY_OPEN_TYPE,
    PLAYER_USE_ITEM_BUCKET_TYPE, PLAYER_USE_ITEM_TYPE, RAY_TRACE_RESULT_TYPE,
};
pub use paynow::{
    decode_open_pay_now_embedded_checkout, encode_open_pay_now_embedded_checkout,
    OpenPayNowEmbeddedCheckout, PayNowMessage, OPEN_PAY_NOW_EMBEDDED_CHECKOUT_TYPE,
};
pub use tebex::{
    decode_open_tebex_embedded_checkout, encode_open_tebex_embedded_checkout,
    OpenTebexEmbeddedCheckout, TebexMessage, OPEN_TEBEX_EMBEDDED_CHECKOUT_TYPE,
};
pub use tntcountdown::{
    decode_set_tnt_countdown, encode_set_tnt_countdown, SetTntCountdown, TntCountdownMessage,
    SET_TNT_COUNTDOWN_TYPE,
};
pub use totemcounter::{
    decode_override_totem_counters, decode_reset_totem_counter, decode_totem_counter,
    encode_override_totem_counters, encode_reset_totem_counter, encode_totem_counter,
    OverrideTotemCounters, ResetTotemCounter, TotemCounter, TotemCounterMessage,
    OVERRIDE_TOTEM_COUNTERS_TYPE, RESET_TOTEM_COUNTERS_TYPE, RESET_TOTEM_COUNTER_TYPE,
    TOTEM_COUNTER_TYPE,
};
pub use vignette::{
    decode_display_vignette, encode_display_vignette, DisplayVignette, VignetteMessage,
    DISPLAY_VIGNETTE_TYPE, RESET_VIGNETTE_TYPE,
};
pub use wire::{MAX_DEPTH, MAX_REPEATED_ITEMS};

#[cfg(test)]
mod fixture_tests;

/// The plugin channel carrying Apollo traffic (`ApolloManager` registers this literal).
pub const CHANNEL: &str = "lunar:apollo";
pub const TYPE_URL_PREFIX: &str = "type.googleapis.com/";
pub const DISPLAY_TYPE: &str = "lunarclient.apollo.waypoint.v1.DisplayWaypointMessage";
pub const SHOW_TYPE: &str = "lunarclient.apollo.waypoint.v1.ShowWaypointMessage";
pub const HIDE_TYPE: &str = "lunarclient.apollo.waypoint.v1.HideWaypointMessage";
pub const REMOVE_TYPE: &str = "lunarclient.apollo.waypoint.v1.RemoveWaypointMessage";
pub const RESET_TYPE: &str = "lunarclient.apollo.waypoint.v1.ResetWaypointsMessage";
/// Upper bound on a single plugin payload we are willing to decode.
pub const MAX_MESSAGE_BYTES: usize = 1 << 20;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ApolloError {
    Truncated,
    VarintOverflow,
    InvalidWireType(u8),
    InvalidUtf8,
    InvalidFieldNumber,
    WrongWireType { field: u32, expected: u8, got: u8 },
    MissingTypeUrl,
    TooLarge(usize),
    /// A repeated field or map exceeded [`MAX_REPEATED_ITEMS`].
    TooManyItems(usize),
    /// Nested messages (`Component`, `google.protobuf.Value`) exceeded [`MAX_DEPTH`].
    RecursionLimit,
}

impl fmt::Display for ApolloError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Truncated => write!(f, "truncated protobuf payload"),
            Self::VarintOverflow => write!(f, "varint overflow"),
            Self::InvalidWireType(w) => write!(f, "invalid wire type {w}"),
            Self::InvalidUtf8 => write!(f, "string field is not valid UTF-8"),
            Self::InvalidFieldNumber => write!(f, "field number 0"),
            Self::WrongWireType { field, expected, got } => {
                write!(f, "field {field} has wire type {got}, expected {expected}")
            }
            Self::MissingTypeUrl => write!(f, "google.protobuf.Any has no type_url"),
            Self::TooLarge(n) => write!(f, "payload too large ({n} bytes)"),
            Self::TooManyItems(n) => write!(f, "too many repeated items ({n})"),
            Self::RecursionLimit => write!(f, "nested message depth limit exceeded"),
        }
    }
}

impl std::error::Error for ApolloError {}

struct Reader<'a> {
    buf: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    fn new(buf: &'a [u8]) -> Self {
        Self { buf, pos: 0 }
    }

    fn varint(&mut self) -> Result<u64, ApolloError> {
        let mut result = 0u64;
        let mut shift = 0u32;
        loop {
            let Some(&byte) = self.buf.get(self.pos) else {
                return Err(ApolloError::Truncated);
            };
            self.pos += 1;
            if shift == 63 && byte > 1 {
                return Err(ApolloError::VarintOverflow);
            }
            result |= ((byte & 0x7f) as u64) << shift;
            if byte & 0x80 == 0 {
                return Ok(result);
            }
            shift += 7;
            if shift >= 70 {
                return Err(ApolloError::VarintOverflow);
            }
        }
    }

    fn tag(&mut self) -> Result<Option<(u32, u8)>, ApolloError> {
        if self.pos >= self.buf.len() {
            return Ok(None);
        }
        let key = self.varint()?;
        let field = (key >> 3) as u32;
        let wire = (key & 0x07) as u8;
        if field == 0 {
            return Err(ApolloError::InvalidFieldNumber);
        }
        Ok(Some((field, wire)))
    }

    fn bytes(&mut self) -> Result<&'a [u8], ApolloError> {
        let len = self.varint()? as usize;
        let end = self.pos.checked_add(len).ok_or(ApolloError::Truncated)?;
        if end > self.buf.len() {
            return Err(ApolloError::Truncated);
        }
        let slice = &self.buf[self.pos..end];
        self.pos = end;
        Ok(slice)
    }

    fn string(&mut self) -> Result<String, ApolloError> {
        let bytes = self.bytes()?;
        std::str::from_utf8(bytes)
            .map(str::to_owned)
            .map_err(|_| ApolloError::InvalidUtf8)
    }

    fn float(&mut self) -> Result<f32, ApolloError> {
        if self.pos + 4 > self.buf.len() {
            return Err(ApolloError::Truncated);
        }
        let mut raw = [0u8; 4];
        raw.copy_from_slice(&self.buf[self.pos..self.pos + 4]);
        self.pos += 4;
        Ok(f32::from_le_bytes(raw))
    }

    fn skip(&mut self, wire: u8) -> Result<(), ApolloError> {
        match wire {
            0 => {
                self.varint()?;
                Ok(())
            }
            1 => self.skip_bytes(8),
            2 => {
                self.bytes()?;
                Ok(())
            }
            5 => self.skip_bytes(4),
            other => Err(ApolloError::InvalidWireType(other)),
        }
    }

    fn skip_bytes(&mut self, n: usize) -> Result<(), ApolloError> {
        let end = self.pos.checked_add(n).ok_or(ApolloError::Truncated)?;
        if end > self.buf.len() {
            return Err(ApolloError::Truncated);
        }
        self.pos = end;
        Ok(())
    }
}

fn expect_wire(field: u32, wire: u8, expected: u8) -> Result<(), ApolloError> {
    if wire == expected {
        Ok(())
    } else {
        Err(ApolloError::WrongWireType { field, expected, got: wire })
    }
}

fn zigzag_decode(value: u64) -> i32 {
    let n = value as u32;
    ((n >> 1) as i32) ^ -((n & 1) as i32)
}

fn zigzag_encode(value: i32) -> u32 {
    ((value << 1) ^ (value >> 31)) as u32
}

/// `lunarclient.apollo.common.v1.BlockLocation`. `world` is Apollo's world name; integers
/// are protobuf `sint32` (zigzag on the wire).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct BlockLocation {
    pub world: String,
    pub x: i32,
    pub y: i32,
    pub z: i32,
}

impl BlockLocation {
    /// 1.8.9 dimension id inferred from Apollo's world string.
    pub fn dimension(&self) -> i32 {
        dimension_for_world(&self.world)
    }
}

/// Map an Apollo `BlockLocation.world` value onto a 1.8.9 dimension id.
///
/// Apollo servers send world names (overworld `"world"`, `"world_nether"`, `"world_the_end"`,
/// or namespaced variants like `"minecraft:the_nether"`). Anything unrecognised is treated
/// as the overworld.
pub fn dimension_for_world(world: &str) -> i32 {
    let lower = world.trim().to_ascii_lowercase();
    if lower.is_empty() {
        return 0;
    }
    let bare = lower.rsplit(':').next().unwrap_or(lower.as_str());
    if matches!(
        bare,
        "-1" | "dim-1" | "nether" | "the_nether" | "world_nether" | "world_the_nether"
    ) || bare.ends_with("_nether")
    {
        -1
    } else if matches!(
        bare,
        "1" | "dim1" | "end" | "the_end" | "world_end" | "world_the_end"
    ) || bare.ends_with("_the_end")
        || bare.ends_with("_end")
    {
        1
    } else {
        0
    }
}

/// `lunarclient.apollo.waypoint.v1.WaypointTextStyle`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct WaypointTextStyle {
    pub show_text: bool,
    pub only_show_text_when_looking_near: bool,
    pub show_icons: bool,
    pub text_icon_scale: f32,
    pub label_scale: f32,
    pub box_padding: f32,
    pub box_borders: bool,
    pub text_shadow: bool,
    pub show_distance: bool,
}

/// `lunarclient.apollo.waypoint.v1.DisplayWaypointMessage`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct DisplayWaypoint {
    pub name: String,
    pub location: BlockLocation,
    /// ARGB colour from `Color.color` (`None` when the message carried no colour).
    pub color: Option<u32>,
    pub prevent_removal: bool,
    pub hidden: bool,
    pub show_beam: bool,
    pub highlight_block: bool,
    pub highlight_block_line_width: f32,
    pub style: Option<WaypointTextStyle>,
}

impl DisplayWaypoint {
    pub fn dimension(&self) -> i32 {
        self.location.dimension()
    }
}

/// A decoded Apollo message from the `lunar:apollo` channel.
#[derive(Debug, Clone, PartialEq)]
pub enum ApolloMessage {
    Display(DisplayWaypoint),
    Show(String),
    Hide(String),
    Remove(String),
    Reset,
    /// A valid `Any` carrying a message type this build does not handle.
    Unsupported(String),
}

impl ApolloMessage {
    /// Full protobuf message name (without the `type.googleapis.com/` prefix).
    pub fn type_name(&self) -> &str {
        match self {
            Self::Display(_) => DISPLAY_TYPE,
            Self::Show(_) => SHOW_TYPE,
            Self::Hide(_) => HIDE_TYPE,
            Self::Remove(_) => REMOVE_TYPE,
            Self::Reset => RESET_TYPE,
            Self::Unsupported(name) => name,
        }
    }

    /// Compact single-line description for logs.
    pub fn summary(&self) -> String {
        match self {
            Self::Display(wp) => format!(
                "display name=\"{}\" world={} xyz=({}, {}, {}) color={} hidden={} show_beam={} highlight={} prevent_removal={}",
                wp.name,
                wp.location.world,
                wp.location.x,
                wp.location.y,
                wp.location.z,
                wp.color
                    .map(|c| format!("{c:#010x}"))
                    .unwrap_or_else(|| "none".to_string()),
                wp.hidden,
                wp.show_beam,
                wp.highlight_block,
                wp.prevent_removal
            ),
            Self::Show(name) => format!("show name=\"{name}\""),
            Self::Hide(name) => format!("hide name=\"{name}\""),
            Self::Remove(name) => format!("remove name=\"{name}\""),
            Self::Reset => "reset".to_string(),
            Self::Unsupported(name) => format!("unsupported type={name}"),
        }
    }
}

fn decode_block_location(bytes: &[u8]) -> Result<BlockLocation, ApolloError> {
    let mut out = BlockLocation::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                expect_wire(field, wire, 2)?;
                out.world = r.string()?;
            }
            2 => {
                expect_wire(field, wire, 0)?;
                out.x = zigzag_decode(r.varint()?);
            }
            3 => {
                expect_wire(field, wire, 0)?;
                out.y = zigzag_decode(r.varint()?);
            }
            4 => {
                expect_wire(field, wire, 0)?;
                out.z = zigzag_decode(r.varint()?);
            }
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

/// `Color.color` is an `int32` holding the ARGB bits; negative values arrive as 10-byte
/// sign-extended varints and the low 32 bits are the colour.
fn decode_color(bytes: &[u8]) -> Result<u32, ApolloError> {
    let mut argb = 0u32;
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                expect_wire(field, wire, 0)?;
                argb = r.varint()? as i32 as u32;
            }
            _ => r.skip(wire)?,
        }
    }
    Ok(argb)
}

fn decode_style(bytes: &[u8]) -> Result<WaypointTextStyle, ApolloError> {
    let mut out = WaypointTextStyle::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                expect_wire(field, wire, 0)?;
                out.show_text = r.varint()? != 0;
            }
            2 => {
                expect_wire(field, wire, 0)?;
                out.only_show_text_when_looking_near = r.varint()? != 0;
            }
            3 => {
                expect_wire(field, wire, 0)?;
                out.show_icons = r.varint()? != 0;
            }
            4 => {
                expect_wire(field, wire, 5)?;
                out.text_icon_scale = r.float()?;
            }
            5 => {
                expect_wire(field, wire, 5)?;
                out.label_scale = r.float()?;
            }
            6 => {
                expect_wire(field, wire, 5)?;
                out.box_padding = r.float()?;
            }
            7 => {
                expect_wire(field, wire, 0)?;
                out.box_borders = r.varint()? != 0;
            }
            8 => {
                expect_wire(field, wire, 0)?;
                out.text_shadow = r.varint()? != 0;
            }
            9 => {
                expect_wire(field, wire, 0)?;
                out.show_distance = r.varint()? != 0;
            }
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

fn decode_display(bytes: &[u8]) -> Result<DisplayWaypoint, ApolloError> {
    let mut out = DisplayWaypoint::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                expect_wire(field, wire, 2)?;
                out.name = r.string()?;
            }
            2 => {
                expect_wire(field, wire, 2)?;
                let body = r.bytes()?;
                out.location = decode_block_location(body)?;
            }
            3 => {
                expect_wire(field, wire, 2)?;
                let body = r.bytes()?;
                out.color = Some(decode_color(body)?);
            }
            4 => {
                expect_wire(field, wire, 0)?;
                out.prevent_removal = r.varint()? != 0;
            }
            5 => {
                expect_wire(field, wire, 0)?;
                out.hidden = r.varint()? != 0;
            }
            6 => {
                expect_wire(field, wire, 0)?;
                out.show_beam = r.varint()? != 0;
            }
            7 => {
                expect_wire(field, wire, 0)?;
                out.highlight_block = r.varint()? != 0;
            }
            8 => {
                expect_wire(field, wire, 5)?;
                out.highlight_block_line_width = r.float()?;
            }
            9 => {
                expect_wire(field, wire, 2)?;
                let body = r.bytes()?;
                out.style = Some(decode_style(body)?);
            }
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

/// Decode `ShowWaypointMessage` / `HideWaypointMessage` / `RemoveWaypointMessage` (field 1
/// `name`).
fn decode_name_message(bytes: &[u8]) -> Result<String, ApolloError> {
    let mut name = String::new();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                expect_wire(field, wire, 2)?;
                name = r.string()?;
            }
            _ => r.skip(wire)?,
        }
    }
    Ok(name)
}

fn validate_empty_message(bytes: &[u8]) -> Result<(), ApolloError> {
    let mut r = Reader::new(bytes);
    while let Some((_, wire)) = r.tag()? {
        r.skip(wire)?;
    }
    Ok(())
}

/// Parse the `google.protobuf.Any` envelope: bounds-checked, returns `(type_url, value)`.
fn parse_any_envelope(payload: &[u8]) -> Result<(String, &[u8]), ApolloError> {
    if payload.len() > MAX_MESSAGE_BYTES {
        return Err(ApolloError::TooLarge(payload.len()));
    }
    let mut type_url = String::new();
    let mut value: &[u8] = &[];
    let mut r = Reader::new(payload);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                expect_wire(field, wire, 2)?;
                type_url = r.string()?;
            }
            2 => {
                expect_wire(field, wire, 2)?;
                value = r.bytes()?;
            }
            _ => r.skip(wire)?,
        }
    }
    if type_url.is_empty() {
        return Err(ApolloError::MissingTypeUrl);
    }
    Ok((type_url, value))
}

fn short_type_name(type_url: &str) -> &str {
    type_url.strip_prefix(TYPE_URL_PREFIX).unwrap_or(type_url)
}

/// Decode the waypoint message body for `name`, or `None` when `name` is not a waypoint type.
fn decode_waypoint_body(name: &str, value: &[u8]) -> Result<Option<ApolloMessage>, ApolloError> {
    let message = match name {
        DISPLAY_TYPE => ApolloMessage::Display(decode_display(value)?),
        SHOW_TYPE => ApolloMessage::Show(decode_name_message(value)?),
        HIDE_TYPE => ApolloMessage::Hide(decode_name_message(value)?),
        REMOVE_TYPE => ApolloMessage::Remove(decode_name_message(value)?),
        RESET_TYPE => {
            validate_empty_message(value)?;
            ApolloMessage::Reset
        }
        _ => return Ok(None),
    };
    Ok(Some(message))
}

/// Decode the full plugin payload: a `google.protobuf.Any` wrapping one Apollo message.
///
/// Waypoint messages decode into their [`ApolloMessage`] variants; every other type comes back
/// as [`ApolloMessage::Unsupported`]. Use [`decode_any_ext`] for the module messages.
pub fn decode_any(payload: &[u8]) -> Result<ApolloMessage, ApolloError> {
    let (type_url, value) = parse_any_envelope(payload)?;
    let name = short_type_name(&type_url);
    match decode_waypoint_body(name, value)? {
        Some(message) => Ok(message),
        None => Ok(ApolloMessage::Unsupported(name.to_string())),
    }
}

/// A decoded Apollo message from the `lunar:apollo` channel, including the module messages.
#[derive(Debug, Clone, PartialEq)]
pub enum ApolloAnyMessage {
    Waypoint(ApolloMessage),
    Beam(BeamMessage),
    Border(BorderMessage),
    Cooldown(CooldownMessage),
    Notification(NotificationMessage),
    Title(TitleMessage),
    Configurable(ConfigurableMessage),
    Team(TeamMessage),
    StaffMod(StaffModMessage),
    Cosmetic(CosmeticMessage),
    PlayerWorld(UpdatePlayerWorld),
    PlayerHandshake(PlayerHandshake),
    Hologram(hologram::HologramMessage),
    Marker(marker::MarkerMessage),
    Nametag(nametag::NametagMessage),
    Glow(glow::GlowMessage),
    Limb(limb::LimbMessage),
    Entity(entity::EntityMessage),
    ModSetting(modsetting::ModSettingMessage),
    Chat(chat::ChatMessage),
    Stopwatch(stopwatch::StopwatchMessage),
    PingMarker(pingmarker::PingMarkerMessage),
    ServerLink(serverlink::ServerLinkMessage),
    Inventory(inventory::InventoryMessage),
    Button(button::ButtonMessage),
    NickHider(nickhider::NickHiderMessage),
    RichPresence(richpresence::RichPresenceMessage),
    Transfer(transfer::TransferMessage),
    ColoredFire(coloredfire::ColoredFireMessage),
    HeightLimit(heightlimit::HeightLimitMessage),
    PayNow(paynow::PayNowMessage),
    Tebex(tebex::TebexMessage),
    TntCountdown(tntcountdown::TntCountdownMessage),
    TotemCounter(totemcounter::TotemCounterMessage),
    Vignette(vignette::VignetteMessage),
    Evnt(evnt::EvntMessage),
    PacketEnrichment(packetenrichment::PacketEnrichmentMessage),
    /// A valid `Any` carrying a message type this build does not handle.
    Unsupported(String),
}

impl ApolloAnyMessage {
    /// Full protobuf message name (without the `type.googleapis.com/` prefix).
    pub fn type_name(&self) -> &str {
        match self {
            Self::Waypoint(message) => message.type_name(),
            Self::Beam(message) => beam::type_name(message),
            Self::Border(message) => border::type_name(message),
            Self::Cooldown(message) => cooldown::type_name(message),
            Self::Notification(message) => notification::type_name(message),
            Self::Title(message) => title::type_name(message),
            Self::Configurable(message) => configurable::type_name(message),
            Self::Team(message) => team::type_name(message),
            Self::StaffMod(message) => staffmod::type_name(message),
            Self::Cosmetic(message) => cosmetic::type_name(message),
            Self::PlayerWorld(_) => player::UPDATE_PLAYER_WORLD_TYPE,
            Self::PlayerHandshake(_) => player::PLAYER_HANDSHAKE_TYPE,
            Self::Hologram(message) => hologram::type_name(message),
            Self::Marker(message) => marker::type_name(message),
            Self::Nametag(message) => nametag::type_name(message),
            Self::Glow(message) => glow::type_name(message),
            Self::Limb(message) => limb::type_name(message),
            Self::Entity(message) => entity::type_name(message),
            Self::ModSetting(message) => modsetting::type_name(message),
            Self::Chat(message) => chat::type_name(message),
            Self::Stopwatch(message) => stopwatch::type_name(message),
            Self::PingMarker(message) => pingmarker::type_name(message),
            Self::ServerLink(message) => serverlink::type_name(message),
            Self::Inventory(message) => inventory::type_name(message),
            Self::Button(message) => button::type_name(message),
            Self::NickHider(message) => nickhider::type_name(message),
            Self::RichPresence(message) => richpresence::type_name(message),
            Self::Transfer(message) => transfer::type_name(message),
            Self::ColoredFire(message) => coloredfire::type_name(message),
            Self::HeightLimit(message) => heightlimit::type_name(message),
            Self::PayNow(message) => paynow::type_name(message),
            Self::Tebex(message) => tebex::type_name(message),
            Self::TntCountdown(message) => tntcountdown::type_name(message),
            Self::TotemCounter(message) => totemcounter::type_name(message),
            Self::Vignette(message) => vignette::type_name(message),
            Self::Evnt(message) => evnt::type_name(message),
            Self::PacketEnrichment(message) => packetenrichment::type_name(message),
            Self::Unsupported(name) => name,
        }
    }

    /// Compact single-line description for logs.
    pub fn summary(&self) -> String {
        match self {
            Self::Waypoint(message) => format!("waypoint {}", message.summary()),
            Self::Beam(message) => beam::summary(message),
            Self::Border(message) => border::summary(message),
            Self::Cooldown(message) => cooldown::summary(message),
            Self::Notification(message) => notification::summary(message),
            Self::Title(message) => title::summary(message),
            Self::Configurable(message) => configurable::summary(message),
            Self::Team(message) => team::summary(message),
            Self::StaffMod(message) => staffmod::summary(message),
            Self::Cosmetic(message) => cosmetic::summary(message),
            Self::PlayerWorld(message) => format!("player world=\"{}\"", message.world),
            Self::PlayerHandshake(message) => {
                let mc = message
                    .minecraft_version
                    .as_ref()
                    .map(|v| v.r#enum.as_str())
                    .unwrap_or("none");
                let semver = message
                    .lunar_client_version
                    .as_ref()
                    .map(|v| v.semver.as_str())
                    .unwrap_or("none");
                format!(
                    "player handshake mc={} semver={} mods={} checkout={}",
                    mc,
                    semver,
                    message.installed_mods.len(),
                    message.embedded_checkout_support
                )
            }
            Self::Hologram(message) => hologram::summary(message),
            Self::Marker(message) => marker::summary(message),
            Self::Nametag(message) => nametag::summary(message),
            Self::Glow(message) => glow::summary(message),
            Self::Limb(message) => limb::summary(message),
            Self::Entity(message) => entity::summary(message),
            Self::ModSetting(message) => modsetting::summary(message),
            Self::Chat(message) => chat::summary(message),
            Self::Stopwatch(message) => stopwatch::summary(message),
            Self::PingMarker(message) => pingmarker::summary(message),
            Self::ServerLink(message) => serverlink::summary(message),
            Self::Inventory(message) => inventory::summary(message),
            Self::Button(message) => button::summary(message),
            Self::NickHider(message) => nickhider::summary(message),
            Self::RichPresence(message) => richpresence::summary(message),
            Self::Transfer(message) => transfer::summary(message),
            Self::ColoredFire(message) => coloredfire::summary(message),
            Self::HeightLimit(message) => heightlimit::summary(message),
            Self::PayNow(message) => paynow::summary(message),
            Self::Tebex(message) => tebex::summary(message),
            Self::TntCountdown(message) => tntcountdown::summary(message),
            Self::TotemCounter(message) => totemcounter::summary(message),
            Self::Vignette(message) => vignette::summary(message),
            Self::Evnt(message) => evnt::summary(message),
            Self::PacketEnrichment(message) => packetenrichment::summary(message),
            Self::Unsupported(name) => format!("unsupported type={name}"),
        }
    }

    pub fn as_waypoint(&self) -> Option<&ApolloMessage> {
        match self {
            Self::Waypoint(message) => Some(message),
            _ => None,
        }
    }

    pub fn is_unsupported(&self) -> bool {
        matches!(self, Self::Unsupported(_))
    }
}

/// Decode a plugin payload with the full Apollo codec: waypoints and every module message in
/// the vendored schema. Unknown types come back as [`ApolloAnyMessage::Unsupported`].
pub fn decode_any_ext(payload: &[u8]) -> Result<ApolloAnyMessage, ApolloError> {
    let (type_url, value) = parse_any_envelope(payload)?;
    let name = short_type_name(&type_url);
    if let Some(message) = decode_waypoint_body(name, value)? {
        return Ok(ApolloAnyMessage::Waypoint(message));
    }
    if let Some(message) = beam::decode_body(name, value)? {
        return Ok(ApolloAnyMessage::Beam(message));
    }
    if let Some(message) = border::decode_body(name, value)? {
        return Ok(ApolloAnyMessage::Border(message));
    }
    if let Some(message) = cooldown::decode_body(name, value)? {
        return Ok(ApolloAnyMessage::Cooldown(message));
    }
    if let Some(message) = notification::decode_body(name, value)? {
        return Ok(ApolloAnyMessage::Notification(message));
    }
    if let Some(message) = title::decode_body(name, value)? {
        return Ok(ApolloAnyMessage::Title(message));
    }
    if let Some(message) = configurable::decode_body(name, value)? {
        return Ok(ApolloAnyMessage::Configurable(message));
    }
    if let Some(message) = team::decode_body(name, value)? {
        return Ok(ApolloAnyMessage::Team(message));
    }
    if let Some(message) = staffmod::decode_body(name, value)? {
        return Ok(ApolloAnyMessage::StaffMod(message));
    }
    if let Some(message) = cosmetic::decode_body(name, value)? {
        return Ok(ApolloAnyMessage::Cosmetic(message));
    }
    if let Some(message) = hologram::decode_body(name, value)? {
        return Ok(ApolloAnyMessage::Hologram(message));
    }
    if let Some(message) = marker::decode_body(name, value)? {
        return Ok(ApolloAnyMessage::Marker(message));
    }
    if let Some(message) = nametag::decode_body(name, value)? {
        return Ok(ApolloAnyMessage::Nametag(message));
    }
    if let Some(message) = glow::decode_body(name, value)? {
        return Ok(ApolloAnyMessage::Glow(message));
    }
    if let Some(message) = limb::decode_body(name, value)? {
        return Ok(ApolloAnyMessage::Limb(message));
    }
    if let Some(message) = entity::decode_body(name, value)? {
        return Ok(ApolloAnyMessage::Entity(message));
    }
    if let Some(message) = modsetting::decode_body(name, value)? {
        return Ok(ApolloAnyMessage::ModSetting(message));
    }
    if let Some(message) = chat::decode_body(name, value)? {
        return Ok(ApolloAnyMessage::Chat(message));
    }
    if let Some(message) = stopwatch::decode_body(name, value)? {
        return Ok(ApolloAnyMessage::Stopwatch(message));
    }
    if let Some(message) = pingmarker::decode_body(name, value)? {
        return Ok(ApolloAnyMessage::PingMarker(message));
    }
    if let Some(message) = serverlink::decode_body(name, value)? {
        return Ok(ApolloAnyMessage::ServerLink(message));
    }
    if let Some(message) = inventory::decode_body(name, value)? {
        return Ok(ApolloAnyMessage::Inventory(message));
    }
    if let Some(message) = button::decode_body(name, value)? {
        return Ok(ApolloAnyMessage::Button(message));
    }
    if let Some(message) = nickhider::decode_body(name, value)? {
        return Ok(ApolloAnyMessage::NickHider(message));
    }
    if let Some(message) = richpresence::decode_body(name, value)? {
        return Ok(ApolloAnyMessage::RichPresence(message));
    }
    if let Some(message) = transfer::decode_body(name, value)? {
        return Ok(ApolloAnyMessage::Transfer(message));
    }
    if let Some(message) = coloredfire::decode_body(name, value)? {
        return Ok(ApolloAnyMessage::ColoredFire(message));
    }
    if let Some(message) = heightlimit::decode_body(name, value)? {
        return Ok(ApolloAnyMessage::HeightLimit(message));
    }
    if let Some(message) = paynow::decode_body(name, value)? {
        return Ok(ApolloAnyMessage::PayNow(message));
    }
    if let Some(message) = tebex::decode_body(name, value)? {
        return Ok(ApolloAnyMessage::Tebex(message));
    }
    if let Some(message) = tntcountdown::decode_body(name, value)? {
        return Ok(ApolloAnyMessage::TntCountdown(message));
    }
    if let Some(message) = totemcounter::decode_body(name, value)? {
        return Ok(ApolloAnyMessage::TotemCounter(message));
    }
    if let Some(message) = vignette::decode_body(name, value)? {
        return Ok(ApolloAnyMessage::Vignette(message));
    }
    if let Some(message) = evnt::decode_body(name, value)? {
        return Ok(ApolloAnyMessage::Evnt(message));
    }
    if let Some(message) = packetenrichment::decode_body(name, value)? {
        return Ok(ApolloAnyMessage::PacketEnrichment(message));
    }
    match name {
        player::UPDATE_PLAYER_WORLD_TYPE => Ok(ApolloAnyMessage::PlayerWorld(
            player::decode_update_player_world(value)?,
        )),
        player::PLAYER_HANDSHAKE_TYPE => Ok(ApolloAnyMessage::PlayerHandshake(
            player::decode_player_handshake(value)?,
        )),
        other => Ok(ApolloAnyMessage::Unsupported(other.to_string())),
    }
}

fn put_varint(out: &mut Vec<u8>, mut value: u64) {
    loop {
        if value < 0x80 {
            out.push(value as u8);
            return;
        }
        out.push((value as u8 & 0x7f) | 0x80);
        value >>= 7;
    }
}

fn put_tag(out: &mut Vec<u8>, field: u32, wire: u8) {
    put_varint(out, ((field as u64) << 3) | wire as u64);
}

fn put_bool(out: &mut Vec<u8>, field: u32, value: bool) {
    if value {
        put_tag(out, field, 0);
        put_varint(out, 1);
    }
}

fn put_int32(out: &mut Vec<u8>, field: u32, value: i32) {
    put_tag(out, field, 0);
    put_varint(out, value as i64 as u64);
}

fn put_sint32(out: &mut Vec<u8>, field: u32, value: i32) {
    put_tag(out, field, 0);
    put_varint(out, zigzag_encode(value) as u64);
}

fn put_float(out: &mut Vec<u8>, field: u32, value: f32) {
    if value != 0.0 {
        put_tag(out, field, 5);
        out.extend_from_slice(&value.to_le_bytes());
    }
}

fn put_bytes_field(out: &mut Vec<u8>, field: u32, value: &[u8]) {
    put_tag(out, field, 2);
    put_varint(out, value.len() as u64);
    out.extend_from_slice(value);
}

fn put_string(out: &mut Vec<u8>, field: u32, value: &str) {
    if !value.is_empty() {
        put_bytes_field(out, field, value.as_bytes());
    }
}

fn put_message(out: &mut Vec<u8>, field: u32, body: &[u8]) {
    put_bytes_field(out, field, body);
}

fn encode_block_location(location: &BlockLocation) -> Vec<u8> {
    let mut out = Vec::new();
    put_string(&mut out, 1, &location.world);
    if location.x != 0 {
        put_sint32(&mut out, 2, location.x);
    }
    if location.y != 0 {
        put_sint32(&mut out, 3, location.y);
    }
    if location.z != 0 {
        put_sint32(&mut out, 4, location.z);
    }
    out
}

fn encode_style(style: &WaypointTextStyle) -> Vec<u8> {
    let mut out = Vec::new();
    put_bool(&mut out, 1, style.show_text);
    put_bool(&mut out, 2, style.only_show_text_when_looking_near);
    put_bool(&mut out, 3, style.show_icons);
    put_float(&mut out, 4, style.text_icon_scale);
    put_float(&mut out, 5, style.label_scale);
    put_float(&mut out, 6, style.box_padding);
    put_bool(&mut out, 7, style.box_borders);
    put_bool(&mut out, 8, style.text_shadow);
    put_bool(&mut out, 9, style.show_distance);
    out
}

fn encode_display(wp: &DisplayWaypoint) -> Vec<u8> {
    let mut out = Vec::new();
    put_string(&mut out, 1, &wp.name);
    put_message(&mut out, 2, &encode_block_location(&wp.location));
    if let Some(argb) = wp.color {
        let mut color = Vec::new();
        put_int32(&mut color, 1, argb as i32);
        put_message(&mut out, 3, &color);
    }
    put_bool(&mut out, 4, wp.prevent_removal);
    put_bool(&mut out, 5, wp.hidden);
    put_bool(&mut out, 6, wp.show_beam);
    put_bool(&mut out, 7, wp.highlight_block);
    put_float(&mut out, 8, wp.highlight_block_line_width);
    if let Some(style) = &wp.style {
        put_message(&mut out, 9, &encode_style(style));
    }
    out
}

fn encode_name_message(name: &str) -> Vec<u8> {
    let mut out = Vec::new();
    put_string(&mut out, 1, name);
    out
}

/// Wrap a raw message body in a serialized `google.protobuf.Any` envelope. `type_name` is the
/// full protobuf message name, with or without the `type.googleapis.com/` prefix. Proto3 omits
/// the default empty `value` field (matches Java `Any.pack` for empty reset messages).
pub fn encode_any_envelope(type_name: &str, body: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    let url = if type_name.starts_with(TYPE_URL_PREFIX) {
        type_name.to_string()
    } else {
        format!("{TYPE_URL_PREFIX}{type_name}")
    };
    put_string(&mut out, 1, &url);
    if !body.is_empty() {
        put_message(&mut out, 2, body);
    }
    out
}

/// Encode an Apollo message as the serialized `google.protobuf.Any` plugin payload.
/// `None` for [`ApolloMessage::Unsupported`] (the raw message body is not retained).
pub fn encode_any(message: &ApolloMessage) -> Option<Vec<u8>> {
    let (body, type_name) = match message {
        ApolloMessage::Display(wp) => (encode_display(wp), DISPLAY_TYPE),
        ApolloMessage::Show(name) => (encode_name_message(name), SHOW_TYPE),
        ApolloMessage::Hide(name) => (encode_name_message(name), HIDE_TYPE),
        ApolloMessage::Remove(name) => (encode_name_message(name), REMOVE_TYPE),
        ApolloMessage::Reset => (Vec::new(), RESET_TYPE),
        ApolloMessage::Unsupported(_) => return None,
    };
    Some(encode_any_envelope(type_name, &body))
}

/// Encode any message handled by the extended codec as a serialized `google.protobuf.Any`
/// plugin payload. `None` for [`ApolloAnyMessage::Unsupported`].
pub fn encode_any_ext(message: &ApolloAnyMessage) -> Option<Vec<u8>> {
    match message {
        ApolloAnyMessage::Waypoint(message) => encode_any(message),
        ApolloAnyMessage::Beam(message) => {
            let (name, body) = beam::encode_body(message);
            Some(encode_any_envelope(name, &body))
        }
        ApolloAnyMessage::Border(message) => {
            let (name, body) = border::encode_body(message);
            Some(encode_any_envelope(name, &body))
        }
        ApolloAnyMessage::Cooldown(message) => {
            let (name, body) = cooldown::encode_body(message);
            Some(encode_any_envelope(name, &body))
        }
        ApolloAnyMessage::Notification(message) => {
            let (name, body) = notification::encode_body(message);
            Some(encode_any_envelope(name, &body))
        }
        ApolloAnyMessage::Title(message) => {
            let (name, body) = title::encode_body(message);
            Some(encode_any_envelope(name, &body))
        }
        ApolloAnyMessage::Configurable(message) => {
            let (name, body) = configurable::encode_body(message);
            Some(encode_any_envelope(name, &body))
        }
        ApolloAnyMessage::Team(message) => {
            let (name, body) = team::encode_body(message);
            Some(encode_any_envelope(name, &body))
        }
        ApolloAnyMessage::StaffMod(message) => {
            let (name, body) = staffmod::encode_body(message);
            Some(encode_any_envelope(name, &body))
        }
        ApolloAnyMessage::Cosmetic(message) => {
            let (name, body) = cosmetic::encode_body(message);
            Some(encode_any_envelope(name, &body))
        }
        ApolloAnyMessage::PlayerWorld(message) => Some(encode_any_envelope(
            player::UPDATE_PLAYER_WORLD_TYPE,
            &player::encode_update_player_world(message),
        )),
        ApolloAnyMessage::PlayerHandshake(message) => Some(encode_any_envelope(
            player::PLAYER_HANDSHAKE_TYPE,
            &player::encode_player_handshake(message),
        )),
        ApolloAnyMessage::Hologram(message) => {
            let (name, body) = hologram::encode_body(message);
            Some(encode_any_envelope(name, &body))
        }
        ApolloAnyMessage::Marker(message) => {
            let (name, body) = marker::encode_body(message);
            Some(encode_any_envelope(name, &body))
        }
        ApolloAnyMessage::Nametag(message) => {
            let (name, body) = nametag::encode_body(message);
            Some(encode_any_envelope(name, &body))
        }
        ApolloAnyMessage::Glow(message) => {
            let (name, body) = glow::encode_body(message);
            Some(encode_any_envelope(name, &body))
        }
        ApolloAnyMessage::Limb(message) => {
            let (name, body) = limb::encode_body(message);
            Some(encode_any_envelope(name, &body))
        }
        ApolloAnyMessage::Entity(message) => {
            let (name, body) = entity::encode_body(message);
            Some(encode_any_envelope(name, &body))
        }
        ApolloAnyMessage::ModSetting(message) => {
            let (name, body) = modsetting::encode_body(message);
            Some(encode_any_envelope(name, &body))
        }
        ApolloAnyMessage::Chat(message) => {
            let (name, body) = chat::encode_body(message);
            Some(encode_any_envelope(name, &body))
        }
        ApolloAnyMessage::Stopwatch(message) => {
            let (name, body) = stopwatch::encode_body(message);
            Some(encode_any_envelope(name, &body))
        }
        ApolloAnyMessage::PingMarker(message) => {
            let (name, body) = pingmarker::encode_body(message);
            Some(encode_any_envelope(name, &body))
        }
        ApolloAnyMessage::ServerLink(message) => {
            let (name, body) = serverlink::encode_body(message);
            Some(encode_any_envelope(name, &body))
        }
        ApolloAnyMessage::Inventory(message) => {
            let (name, body) = inventory::encode_body(message);
            Some(encode_any_envelope(name, &body))
        }
        ApolloAnyMessage::Button(message) => {
            let (name, body) = button::encode_body(message);
            Some(encode_any_envelope(name, &body))
        }
        ApolloAnyMessage::NickHider(message) => {
            let (name, body) = nickhider::encode_body(message);
            Some(encode_any_envelope(name, &body))
        }
        ApolloAnyMessage::RichPresence(message) => {
            let (name, body) = richpresence::encode_body(message);
            Some(encode_any_envelope(name, &body))
        }
        ApolloAnyMessage::Transfer(message) => {
            let (name, body) = transfer::encode_body(message);
            Some(encode_any_envelope(name, &body))
        }
        ApolloAnyMessage::ColoredFire(message) => {
            let (name, body) = coloredfire::encode_body(message);
            Some(encode_any_envelope(name, &body))
        }
        ApolloAnyMessage::HeightLimit(message) => {
            let (name, body) = heightlimit::encode_body(message);
            Some(encode_any_envelope(name, &body))
        }
        ApolloAnyMessage::PayNow(message) => {
            let (name, body) = paynow::encode_body(message);
            Some(encode_any_envelope(name, &body))
        }
        ApolloAnyMessage::Tebex(message) => {
            let (name, body) = tebex::encode_body(message);
            Some(encode_any_envelope(name, &body))
        }
        ApolloAnyMessage::TntCountdown(message) => {
            let (name, body) = tntcountdown::encode_body(message);
            Some(encode_any_envelope(name, &body))
        }
        ApolloAnyMessage::TotemCounter(message) => {
            let (name, body) = totemcounter::encode_body(message);
            Some(encode_any_envelope(name, &body))
        }
        ApolloAnyMessage::Vignette(message) => {
            let (name, body) = vignette::encode_body(message);
            Some(encode_any_envelope(name, &body))
        }
        ApolloAnyMessage::Evnt(message) => {
            let (name, body) = evnt::encode_body(message);
            Some(encode_any_envelope(name, &body))
        }
        ApolloAnyMessage::PacketEnrichment(message) => {
            let (name, body) = packetenrichment::encode_body(message);
            Some(encode_any_envelope(name, &body))
        }
        ApolloAnyMessage::Unsupported(_) => None,
    }
}

/// Serde-friendly aggregate of the module families, kept for the `apollo:json` module
/// channel (`ojbs-apollo-mock` deserializes this type). The binary `lunar:apollo` channel
/// uses [`ApolloAnyMessage`] / [`decode_any_ext`] instead.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ApolloModuleMessage {
    Hologram(hologram::HologramMessage),
    Marker(marker::MarkerMessage),
    Nametag(nametag::NametagMessage),
    Glow(glow::GlowMessage),
    Limb(limb::LimbMessage),
    Entity(entity::EntityMessage),
    ModSetting(modsetting::ModSettingMessage),
    Chat(chat::ChatMessage),
    Stopwatch(stopwatch::StopwatchMessage),
    PingMarker(pingmarker::PingMarkerMessage),
    ServerLink(serverlink::ServerLinkMessage),
    Inventory(inventory::InventoryMessage),
    Button(button::ButtonMessage),
    NickHider(nickhider::NickHiderMessage),
    RichPresence(richpresence::RichPresenceMessage),
    Transfer(transfer::TransferMessage),
    ColoredFire(coloredfire::ColoredFireMessage),
    HeightLimit(heightlimit::HeightLimitMessage),
    PayNow(paynow::PayNowMessage),
    Tebex(tebex::TebexMessage),
    TntCountdown(tntcountdown::TntCountdownMessage),
    TotemCounter(totemcounter::TotemCounterMessage),
    Vignette(vignette::VignetteMessage),
    /// A valid `Any` carrying a message type this surface does not handle.
    Unsupported(String),
}

impl ApolloModuleMessage {
    /// Full protobuf message name (without the `type.googleapis.com/` prefix).
    pub fn type_name(&self) -> &str {
        match self {
            Self::Hologram(message) => hologram::type_name(message),
            Self::Marker(message) => marker::type_name(message),
            Self::Nametag(message) => nametag::type_name(message),
            Self::Glow(message) => glow::type_name(message),
            Self::Limb(message) => limb::type_name(message),
            Self::Entity(message) => entity::type_name(message),
            Self::ModSetting(message) => modsetting::type_name(message),
            Self::Chat(message) => chat::type_name(message),
            Self::Stopwatch(message) => stopwatch::type_name(message),
            Self::PingMarker(message) => pingmarker::type_name(message),
            Self::ServerLink(message) => serverlink::type_name(message),
            Self::Inventory(message) => inventory::type_name(message),
            Self::Button(message) => button::type_name(message),
            Self::NickHider(message) => nickhider::type_name(message),
            Self::RichPresence(message) => richpresence::type_name(message),
            Self::Transfer(message) => transfer::type_name(message),
            Self::ColoredFire(message) => coloredfire::type_name(message),
            Self::HeightLimit(message) => heightlimit::type_name(message),
            Self::PayNow(message) => paynow::type_name(message),
            Self::Tebex(message) => tebex::type_name(message),
            Self::TntCountdown(message) => tntcountdown::type_name(message),
            Self::TotemCounter(message) => totemcounter::type_name(message),
            Self::Vignette(message) => vignette::type_name(message),
            Self::Unsupported(name) => name,
        }
    }

    /// Compact single-line description for logs.
    pub fn summary(&self) -> String {
        match self {
            Self::Hologram(message) => hologram::summary(message),
            Self::Marker(message) => marker::summary(message),
            Self::Nametag(message) => nametag::summary(message),
            Self::Glow(message) => glow::summary(message),
            Self::Limb(message) => limb::summary(message),
            Self::Entity(message) => entity::summary(message),
            Self::ModSetting(message) => modsetting::summary(message),
            Self::Chat(message) => chat::summary(message),
            Self::Stopwatch(message) => stopwatch::summary(message),
            Self::PingMarker(message) => pingmarker::summary(message),
            Self::ServerLink(message) => serverlink::summary(message),
            Self::Inventory(message) => inventory::summary(message),
            Self::Button(message) => button::summary(message),
            Self::NickHider(message) => nickhider::summary(message),
            Self::RichPresence(message) => richpresence::summary(message),
            Self::Transfer(message) => transfer::summary(message),
            Self::ColoredFire(message) => coloredfire::summary(message),
            Self::HeightLimit(message) => heightlimit::summary(message),
            Self::PayNow(message) => paynow::summary(message),
            Self::Tebex(message) => tebex::summary(message),
            Self::TntCountdown(message) => tntcountdown::summary(message),
            Self::TotemCounter(message) => totemcounter::summary(message),
            Self::Vignette(message) => vignette::summary(message),
            Self::Unsupported(name) => format!("unsupported type={name}"),
        }
    }
}

/// Decode a plugin payload into the serde-friendly module aggregate. Unknown types come
/// back as [`ApolloModuleMessage::Unsupported`].
pub fn decode_any_module(payload: &[u8]) -> Result<ApolloModuleMessage, ApolloError> {
    let (type_url, value) = parse_any_envelope(payload)?;
    let name = short_type_name(&type_url);
    let message = if let Some(message) = hologram::decode_body(name, value)? {
        ApolloModuleMessage::Hologram(message)
    } else if let Some(message) = marker::decode_body(name, value)? {
        ApolloModuleMessage::Marker(message)
    } else if let Some(message) = nametag::decode_body(name, value)? {
        ApolloModuleMessage::Nametag(message)
    } else if let Some(message) = glow::decode_body(name, value)? {
        ApolloModuleMessage::Glow(message)
    } else if let Some(message) = limb::decode_body(name, value)? {
        ApolloModuleMessage::Limb(message)
    } else if let Some(message) = entity::decode_body(name, value)? {
        ApolloModuleMessage::Entity(message)
    } else if let Some(message) = modsetting::decode_body(name, value)? {
        ApolloModuleMessage::ModSetting(message)
    } else if let Some(message) = chat::decode_body(name, value)? {
        ApolloModuleMessage::Chat(message)
    } else if let Some(message) = stopwatch::decode_body(name, value)? {
        ApolloModuleMessage::Stopwatch(message)
    } else if let Some(message) = pingmarker::decode_body(name, value)? {
        ApolloModuleMessage::PingMarker(message)
    } else if let Some(message) = serverlink::decode_body(name, value)? {
        ApolloModuleMessage::ServerLink(message)
    } else if let Some(message) = inventory::decode_body(name, value)? {
        ApolloModuleMessage::Inventory(message)
    } else if let Some(message) = button::decode_body(name, value)? {
        ApolloModuleMessage::Button(message)
    } else if let Some(message) = nickhider::decode_body(name, value)? {
        ApolloModuleMessage::NickHider(message)
    } else if let Some(message) = richpresence::decode_body(name, value)? {
        ApolloModuleMessage::RichPresence(message)
    } else if let Some(message) = transfer::decode_body(name, value)? {
        ApolloModuleMessage::Transfer(message)
    } else if let Some(message) = coloredfire::decode_body(name, value)? {
        ApolloModuleMessage::ColoredFire(message)
    } else if let Some(message) = heightlimit::decode_body(name, value)? {
        ApolloModuleMessage::HeightLimit(message)
    } else if let Some(message) = paynow::decode_body(name, value)? {
        ApolloModuleMessage::PayNow(message)
    } else if let Some(message) = tebex::decode_body(name, value)? {
        ApolloModuleMessage::Tebex(message)
    } else if let Some(message) = tntcountdown::decode_body(name, value)? {
        ApolloModuleMessage::TntCountdown(message)
    } else if let Some(message) = totemcounter::decode_body(name, value)? {
        ApolloModuleMessage::TotemCounter(message)
    } else if let Some(message) = vignette::decode_body(name, value)? {
        ApolloModuleMessage::Vignette(message)
    } else {
        ApolloModuleMessage::Unsupported(name.to_string())
    };
    Ok(message)
}

/// Encode an [`ApolloModuleMessage`] as a `google.protobuf.Any` plugin payload.
/// `None` for [`ApolloModuleMessage::Unsupported`].
pub fn encode_any_module(message: &ApolloModuleMessage) -> Option<Vec<u8>> {
    let (name, body) = match message {
        ApolloModuleMessage::Hologram(m) => hologram::encode_body(m),
        ApolloModuleMessage::Marker(m) => marker::encode_body(m),
        ApolloModuleMessage::Nametag(m) => nametag::encode_body(m),
        ApolloModuleMessage::Glow(m) => glow::encode_body(m),
        ApolloModuleMessage::Limb(m) => limb::encode_body(m),
        ApolloModuleMessage::Entity(m) => entity::encode_body(m),
        ApolloModuleMessage::ModSetting(m) => modsetting::encode_body(m),
        ApolloModuleMessage::Chat(m) => chat::encode_body(m),
        ApolloModuleMessage::Stopwatch(m) => stopwatch::encode_body(m),
        ApolloModuleMessage::PingMarker(m) => pingmarker::encode_body(m),
        ApolloModuleMessage::ServerLink(m) => serverlink::encode_body(m),
        ApolloModuleMessage::Inventory(m) => inventory::encode_body(m),
        ApolloModuleMessage::Button(m) => button::encode_body(m),
        ApolloModuleMessage::NickHider(m) => nickhider::encode_body(m),
        ApolloModuleMessage::RichPresence(m) => richpresence::encode_body(m),
        ApolloModuleMessage::Transfer(m) => transfer::encode_body(m),
        ApolloModuleMessage::ColoredFire(m) => coloredfire::encode_body(m),
        ApolloModuleMessage::HeightLimit(m) => heightlimit::encode_body(m),
        ApolloModuleMessage::PayNow(m) => paynow::encode_body(m),
        ApolloModuleMessage::Tebex(m) => tebex::encode_body(m),
        ApolloModuleMessage::TntCountdown(m) => tntcountdown::encode_body(m),
        ApolloModuleMessage::TotemCounter(m) => totemcounter::encode_body(m),
        ApolloModuleMessage::Vignette(m) => vignette::encode_body(m),
        ApolloModuleMessage::Unsupported(_) => return None,
    };
    Some(encode_any_envelope(name, &body))
}

/// Live server-provided waypoints from Apollo, keyed by display name, in arrival order.
///
/// `DisplayWaypoint` inserts or replaces by name; `Show`/`Hide` toggle `hidden`; `Remove`
/// deletes by name; `Reset` clears everything.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ApolloWaypoints {
    waypoints: Vec<DisplayWaypoint>,
}

impl ApolloWaypoints {
    pub fn new() -> Self {
        Self::default()
    }

    /// Apply one decoded message. Returns `true` when the visible state changed.
    pub fn apply(&mut self, message: &ApolloMessage) -> bool {
        match message {
            ApolloMessage::Display(wp) => {
                if let Some(existing) = self.waypoints.iter_mut().find(|w| w.name == wp.name) {
                    *existing = wp.clone();
                } else {
                    self.waypoints.push(wp.clone());
                }
                true
            }
            ApolloMessage::Show(name) => self.set_hidden(name, false),
            ApolloMessage::Hide(name) => self.set_hidden(name, true),
            ApolloMessage::Remove(name) => {
                let before = self.waypoints.len();
                self.waypoints.retain(|w| w.name != *name);
                self.waypoints.len() != before
            }
            ApolloMessage::Reset => {
                let changed = !self.waypoints.is_empty();
                self.waypoints.clear();
                changed
            }
            ApolloMessage::Unsupported(_) => false,
        }
    }

    fn set_hidden(&mut self, name: &str, hidden: bool) -> bool {
        match self.waypoints.iter_mut().find(|w| w.name == name) {
            Some(w) if w.hidden != hidden => {
                w.hidden = hidden;
                true
            }
            _ => false,
        }
    }

    pub fn list(&self) -> &[DisplayWaypoint] {
        &self.waypoints
    }

    pub fn visible(&self) -> impl Iterator<Item = &DisplayWaypoint> {
        self.waypoints.iter().filter(|w| !w.hidden)
    }

    pub fn get(&self, name: &str) -> Option<&DisplayWaypoint> {
        self.waypoints.iter().find(|w| w.name == name)
    }

    pub fn len(&self) -> usize {
        self.waypoints.len()
    }

    pub fn is_empty(&self) -> bool {
        self.waypoints.is_empty()
    }

    pub fn snapshot(&self) -> ApolloWaypointSnapshot {
        ApolloWaypointSnapshot {
            updated_ms: now_ms(),
            waypoints: self.waypoints.clone(),
        }
    }

    pub fn restore(snapshot: &ApolloWaypointSnapshot) -> Self {
        Self {
            waypoints: snapshot.waypoints.clone(),
        }
    }
}

/// JSON snapshot of the live Apollo waypoints, written for the HUD / overlays.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ApolloWaypointSnapshot {
    pub updated_ms: u64,
    pub waypoints: Vec<DisplayWaypoint>,
}

impl ApolloWaypointSnapshot {
    /// Serialize and replace `path` atomically (temp sibling + rename).
    pub fn save(&self, path: &Path) -> io::Result<()> {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent)?;
            }
        }
        let bytes = serde_json::to_vec_pretty(self).map_err(io::Error::other)?;
        let tmp = temp_sibling(path);
        fs::write(&tmp, &bytes)?;
        if let Err(first) = fs::rename(&tmp, path) {
            // Another process (the HUD) may hold the destination open on Windows.
            let removed = path.exists() && fs::remove_file(path).is_ok();
            if !removed || fs::rename(&tmp, path).is_err() {
                let _ = fs::remove_file(&tmp);
                return Err(first);
            }
        }
        Ok(())
    }

    /// Load a snapshot; `None` when the file is missing or unreadable/unparseable.
    pub fn load(path: &Path) -> Option<Self> {
        let bytes = fs::read(path).ok()?;
        serde_json::from_slice(&bytes).ok()
    }
}

fn temp_sibling(path: &Path) -> PathBuf {
    let mut name = path
        .file_name()
        .map(|s| s.to_os_string())
        .unwrap_or_default();
    name.push(".ojbs-tmp");
    path.with_file_name(name)
}

/// Current Unix time in milliseconds (0 if the clock predates 1970).
pub fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn sample_display() -> DisplayWaypoint {
        DisplayWaypoint {
            name: "Rally".to_string(),
            location: BlockLocation {
                world: "world".to_string(),
                x: 120,
                y: 64,
                z: -340,
            },
            color: Some(0xffff_5500),
            prevent_removal: true,
            hidden: false,
            show_beam: true,
            highlight_block: true,
            highlight_block_line_width: 2.5,
            style: Some(WaypointTextStyle {
                show_text: true,
                only_show_text_when_looking_near: false,
                show_icons: true,
                text_icon_scale: 1.5,
                label_scale: 0.75,
                box_padding: 4.0,
                box_borders: true,
                text_shadow: true,
                show_distance: true,
            }),
        }
    }

    #[test]
    fn display_round_trips_through_any() {
        let original = ApolloMessage::Display(sample_display());
        let bytes = encode_any(&original).expect("display encodes");
        let decoded = decode_any(&bytes).expect("display decodes");
        assert_eq!(decoded, original);
        let ApolloMessage::Display(wp) = decoded else {
            panic!("expected display");
        };
        assert_eq!(wp.location.dimension(), 0);
        assert_eq!(wp.color, Some(0xffff_5500), "negative int32 colour survives");
        assert_eq!(wp.highlight_block_line_width, 2.5);
        let style = wp.style.unwrap();
        assert!(style.show_text && style.show_icons && style.box_borders);
        assert_eq!(style.label_scale, 0.75);
        assert!(style.show_distance);
    }

    #[test]
    fn show_hide_remove_reset_round_trip() {
        for (message, expected_type) in [
            (ApolloMessage::Show("A".into()), SHOW_TYPE),
            (ApolloMessage::Hide("A".into()), HIDE_TYPE),
            (ApolloMessage::Remove("A".into()), REMOVE_TYPE),
            (ApolloMessage::Reset, RESET_TYPE),
        ] {
            assert_eq!(message.type_name(), expected_type);
            let bytes = encode_any(&message).unwrap();
            let decoded = decode_any(&bytes).unwrap();
            assert_eq!(decoded, message);
        }
    }

    #[test]
    fn any_type_url_prefix_is_required_for_known_types() {
        let body = encode_name_message("Rally");
        let mut out = Vec::new();
        put_string(&mut out, 1, SHOW_TYPE);
        put_message(&mut out, 2, &body);
        // Full name without type.googleapis.com/ still resolves.
        let decoded = decode_any(&out).unwrap();
        assert_eq!(decoded, ApolloMessage::Show("Rally".into()));

        let mut missing = Vec::new();
        put_message(&mut missing, 2, &body);
        assert_eq!(decode_any(&missing), Err(ApolloError::MissingTypeUrl));
    }

    #[test]
    fn unknown_message_type_is_unsupported_not_an_error() {
        let mut out = Vec::new();
        put_string(
            &mut out,
            1,
            "type.googleapis.com/lunarclient.apollo.beam.v1.DisplayBeaconBeamMessage",
        );
        put_bytes_field(&mut out, 2, &[0x08, 0x96, 0x01]);
        let decoded = decode_any(&out).unwrap();
        assert_eq!(
            decoded,
            ApolloMessage::Unsupported(
                "lunarclient.apollo.beam.v1.DisplayBeaconBeamMessage".to_string()
            )
        );
        assert!(encode_any(&decoded).is_none());
        assert!(decoded.summary().contains("unsupported"));
    }

    #[test]
    fn unknown_fields_are_skipped() {
        let mut display = encode_display(&sample_display());
        // Field 12 varint 7; field 13 length-delimited "future"; field 14 fixed32.
        display.extend_from_slice(&[0x60, 0x07]);
        display.push((13 << 3) | 2);
        display.push(6);
        display.extend_from_slice(b"future");
        display.push((14 << 3) | 5);
        display.extend_from_slice(&[1, 2, 3, 4]);
        let mut any = Vec::new();
        put_string(&mut any, 1, &format!("{TYPE_URL_PREFIX}{DISPLAY_TYPE}"));
        put_message(&mut any, 2, &display);
        let decoded = decode_any(&any).unwrap();
        assert_eq!(decoded, ApolloMessage::Display(sample_display()));
    }

    /// Hex fixtures produced by the real `lunar.jar` protobuf classes
    /// (`Any.pack(DisplayWaypointMessage.newBuilder()...)` with the sample fields above,
    /// SHOW/HIDE/REMOVE with name "A", RESET default instance). Our encoder must match
    /// them byte for byte and decode them to the same values.
    const JAVA_DISPLAY: &str = "0a49747970652e676f6f676c65617069732e636f6d2f6c756e6172636c69656e742e61706f6c6c6f2e776179706f696e742e76312e446973706c6179576179706f696e744d657373616765124c0a0552616c6c7912100a05776f726c6410f00118800120a7051a0b0880aafdffffffffffff0120013001380145000020404a1908011801250000c03f2d0000403f3500008040380140014801";
    const JAVA_SHOW: &str = "0a46747970652e676f6f676c65617069732e636f6d2f6c756e6172636c69656e742e61706f6c6c6f2e776179706f696e742e76312e53686f77576179706f696e744d65737361676512030a0141";
    const JAVA_RESET: &str = "0a48747970652e676f6f676c65617069732e636f6d2f6c756e6172636c69656e742e61706f6c6c6f2e776179706f696e742e76312e5265736574576179706f696e74734d657373616765";

    fn from_hex(text: &str) -> Vec<u8> {
        (0..text.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&text[i..i + 2], 16).unwrap())
            .collect()
    }

    #[test]
    fn matches_java_protobuf_any_bytes() {
        let display = ApolloMessage::Display(sample_display());
        assert_eq!(encode_any(&display).unwrap(), from_hex(JAVA_DISPLAY));
        assert_eq!(decode_any(&from_hex(JAVA_DISPLAY)).unwrap(), display);

        let show = ApolloMessage::Show("A".into());
        assert_eq!(encode_any(&show).unwrap(), from_hex(JAVA_SHOW));
        assert_eq!(decode_any(&from_hex(JAVA_SHOW)).unwrap(), show);

        let reset = ApolloMessage::Reset;
        assert_eq!(encode_any(&reset).unwrap(), from_hex(JAVA_RESET));
        assert_eq!(decode_any(&from_hex(JAVA_RESET)).unwrap(), reset);
    }

    #[test]
    fn rejects_malformed_payloads() {
        assert_eq!(decode_any(&[]), Err(ApolloError::MissingTypeUrl));
        // type_url length runs past the end.
        assert_eq!(decode_any(&[0x0a, 0x7f, b'a']), Err(ApolloError::Truncated));
        // field number 0.
        assert_eq!(decode_any(&[0x00]), Err(ApolloError::InvalidFieldNumber));
        // Invalid varint (11 continuation bytes).
        assert_eq!(
            decode_any(&[0xff; 11]),
            Err(ApolloError::VarintOverflow)
        );
        // Wrong wire type for type_url (varint instead of length-delimited).
        assert_eq!(
            decode_any(&[0x08, 0x01]),
            Err(ApolloError::WrongWireType { field: 1, expected: 2, got: 0 })
        );
        // Invalid UTF-8 in type_url.
        assert_eq!(
            decode_any(&[0x0a, 0x01, 0xff]),
            Err(ApolloError::InvalidUtf8)
        );
        // Oversized payload.
        let big = vec![0u8; MAX_MESSAGE_BYTES + 1];
        assert_eq!(decode_any(&big), Err(ApolloError::TooLarge(big.len())));
    }

    #[test]
    fn zigzag_handles_negative_block_coordinates() {
        let wp = DisplayWaypoint {
            name: "Neg".into(),
            location: BlockLocation { world: "world_nether".into(), x: -5, y: 0, z: -1234567 },
            ..Default::default()
        };
        let bytes = encode_any(&ApolloMessage::Display(wp.clone())).unwrap();
        let ApolloMessage::Display(decoded) = decode_any(&bytes).unwrap() else {
            panic!("expected display");
        };
        assert_eq!(decoded, wp);
        assert_eq!(decoded.location.dimension(), -1);
        // x = -5 -> zigzag 9 on the wire: tag 0x10, value 0x09 inside the BlockLocation.
        // y = 0 is the proto3 default and is omitted.
        let body = encode_block_location(&decoded.location);
        assert_eq!(&body[..14], &[0x0a, 0x0c, b'w', b'o', b'r', b'l', b'd', b'_', b'n', b'e', b't', b'h', b'e', b'r']);
        assert_eq!(&body[14..16], &[0x10, 0x09], "x = -5 zigzags to 9");
        assert!(!body.windows(2).any(|w| w == [0x18, 0x00]), "y = 0 is omitted");
        for value in [-1, 1, -5, 120, -1234567, i32::MIN, i32::MAX] {
            assert_eq!(zigzag_decode(zigzag_encode(value) as u64), value, "value={value}");
        }
    }

    #[test]
    fn state_machine_applies_waypoint_messages() {
        let mut state = ApolloWaypoints::new();
        let mut a = sample_display();
        a.name = "A".into();
        let mut b = sample_display();
        b.name = "B".into();
        b.hidden = true;

        assert!(state.apply(&ApolloMessage::Display(a.clone())));
        assert!(state.apply(&ApolloMessage::Display(b.clone())));
        assert_eq!(state.len(), 2);
        assert_eq!(state.visible().count(), 1);
        assert_eq!(state.get("B").unwrap().hidden, true);

        // Re-displaying replaces in place rather than duplicating the name.
        let mut a2 = a.clone();
        a2.location.x = 999;
        assert!(state.apply(&ApolloMessage::Display(a2.clone())));
        assert_eq!(state.len(), 2);
        assert_eq!(state.get("A").unwrap().location.x, 999);

        assert!(state.apply(&ApolloMessage::Show("B".into())));
        assert!(!state.apply(&ApolloMessage::Show("B".into())), "already visible");
        assert_eq!(state.visible().count(), 2);

        assert!(state.apply(&ApolloMessage::Hide("A".into())));
        assert!(!state.apply(&ApolloMessage::Hide("missing".into())));
        assert_eq!(state.visible().count(), 1);

        assert!(state.apply(&ApolloMessage::Remove("A".into())));
        assert!(!state.apply(&ApolloMessage::Remove("A".into())));
        assert_eq!(state.len(), 1);
        assert!(state.get("A").is_none());

        assert!(state.apply(&ApolloMessage::Reset));
        assert!(!state.apply(&ApolloMessage::Reset));
        assert!(state.is_empty());
        assert!(!state.apply(&ApolloMessage::Unsupported("x".into())));
    }

    #[test]
    fn snapshot_round_trips_through_disk() {
        let mut state = ApolloWaypoints::new();
        state.apply(&ApolloMessage::Display(sample_display()));
        let snapshot = state.snapshot();
        assert!(snapshot.updated_ms > 0);

        let dir = std::env::temp_dir().join(format!("ojbs-apollo-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let path = dir.join("apollo-waypoints.json");
        snapshot.save(&path).unwrap();
        let loaded = ApolloWaypointSnapshot::load(&path).unwrap();
        assert_eq!(loaded.updated_ms, snapshot.updated_ms);
        assert_eq!(loaded.waypoints, snapshot.waypoints);
        let restored = ApolloWaypoints::restore(&loaded);
        assert_eq!(restored.get("Rally").unwrap().location.x, 120);
        // Temp sibling is renamed away, not left behind.
        assert!(!dir.join("apollo-waypoints.json.ojbs-tmp").exists());
        // The JSON uses camelCase keys overlays can read.
        let text = fs::read_to_string(&path).unwrap();
        let value: serde_json::Value = serde_json::from_str(&text).unwrap();
        assert_eq!(value["waypoints"][0]["location"]["world"], "world");
        assert_eq!(value["waypoints"][0]["showBeam"], true);
        assert_eq!(value["waypoints"][0]["style"]["showDistance"], true);
        assert!(ApolloWaypointSnapshot::load(&dir.join("missing.json")).is_none());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn snapshot_tolerates_missing_fields() {
        let value = json!({ "waypoints": [{ "name": "Old", "location": { "world": "world", "x": 1 } }] });
        let snapshot: ApolloWaypointSnapshot = serde_json::from_value(value).unwrap();
        assert_eq!(snapshot.updated_ms, 0);
        let wp = &snapshot.waypoints[0];
        assert_eq!(wp.name, "Old");
        assert_eq!(wp.location.x, 1);
        assert_eq!(wp.location.y, 0);
        assert!(!wp.show_beam);
        assert_eq!(wp.style, None);
    }

    #[test]
    fn extended_dispatch_round_trips_every_module_family() {
        let messages = [
            ApolloAnyMessage::Hologram(hologram::HologramMessage::Display(DisplayHologram {
                id: "holo".to_string(),
                show_shadow: true,
                adventure_json_lines: vec!["{\"text\":\"line\"}".to_string()],
                ..Default::default()
            })),
            ApolloAnyMessage::Marker(marker::MarkerMessage::Reset),
            ApolloAnyMessage::Nametag(nametag::NametagMessage::ResetAll),
            ApolloAnyMessage::Glow(glow::GlowMessage::ResetAll),
            ApolloAnyMessage::Limb(limb::LimbMessage::HideBody(limb::HideBodyPart {
                player_uuid: None,
                body_parts: vec![limb::BodyPart::Head as i32],
            })),
            ApolloAnyMessage::Entity(entity::EntityMessage::Flip(entity::FlipEntity::default())),
            ApolloAnyMessage::ModSetting(modsetting::ModSettingMessage::Mod(
                modsetting::Mod {
                    id: "sodium".to_string(),
                    version: "1.0".to_string(),
                },
            )),
            ApolloAnyMessage::Chat(chat::ChatMessage::ResetTabs),
            ApolloAnyMessage::Stopwatch(stopwatch::StopwatchMessage::StartTimer(
                stopwatch::StopwatchId {
                    id: "t".to_string(),
                },
            )),
            ApolloAnyMessage::PingMarker(pingmarker::PingMarkerMessage::Reset),
            ApolloAnyMessage::ServerLink(serverlink::ServerLinkMessage::Reset),
            ApolloAnyMessage::Inventory(inventory::InventoryMessage::Reset),
            ApolloAnyMessage::Button(button::ButtonMessage::SelectChatTabAction(
                button::SelectChatTabAction::default(),
            )),
            ApolloAnyMessage::NickHider(nickhider::NickHiderMessage::Reset),
            ApolloAnyMessage::RichPresence(richpresence::RichPresenceMessage::Reset),
            ApolloAnyMessage::Transfer(transfer::TransferMessage::TransferRequest(
                transfer::TransferRequest::default(),
            )),
            ApolloAnyMessage::ColoredFire(coloredfire::ColoredFireMessage::ResetAll),
            ApolloAnyMessage::HeightLimit(heightlimit::HeightLimitMessage::Reset),
            ApolloAnyMessage::PayNow(paynow::PayNowMessage::Open(
                paynow::OpenPayNowEmbeddedCheckout::default(),
            )),
            ApolloAnyMessage::Tebex(tebex::TebexMessage::Open(
                tebex::OpenTebexEmbeddedCheckout::default(),
            )),
            ApolloAnyMessage::TntCountdown(tntcountdown::TntCountdownMessage::Set(
                tntcountdown::SetTntCountdown::default(),
            )),
            ApolloAnyMessage::TotemCounter(totemcounter::TotemCounterMessage::ResetAll),
            ApolloAnyMessage::Vignette(vignette::VignetteMessage::Reset),
            ApolloAnyMessage::Evnt(evnt::EvntMessage::ResetHeartTexture),
            ApolloAnyMessage::PacketEnrichment(packetenrichment::PacketEnrichmentMessage::Miss),
        ];
        assert_eq!(messages.len(), 25);
        for message in messages {
            let bytes = encode_any_ext(&message).expect("encodes");
            let decoded = decode_any_ext(&bytes).unwrap();
            assert_eq!(decoded, message);
            assert_eq!(decoded.type_name(), message.type_name());
            assert!(!decoded.summary().is_empty());
            assert_eq!(encode_any_ext(&decoded).unwrap(), bytes);
        }

        let unknown = encode_any_envelope("lunarclient.apollo.future.v1.NewMessage", &[]);
        let decoded = decode_any_ext(&unknown).unwrap();
        assert_eq!(
            decoded,
            ApolloAnyMessage::Unsupported("lunarclient.apollo.future.v1.NewMessage".to_string())
        );
        assert!(encode_any_ext(&decoded).is_none());
        assert_eq!(decode_any_ext(&[]), Err(ApolloError::MissingTypeUrl));
    }

    #[test]
    fn dimension_for_world_maps_known_names() {
        for (world, expected) in [
            ("world", 0),
            ("overworld", 0),
            ("", 0),
            ("world_nether", -1),
            ("the_nether", -1),
            ("minecraft:the_nether", -1),
            ("DIM-1", -1),
            ("world_the_end", 1),
            ("the_end", 1),
            ("minecraft:the_end", 1),
            ("DIM1", 1),
            ("custom_end", 1),
        ] {
            assert_eq!(dimension_for_world(world), expected, "world={world}");
        }
    }
}
