//! `lunarclient.apollo.evnt.v1` — Lunar Client event game HUD data.
//!
//! `EventPlayerStatusMessage`: 1 `player_uuid` (`common.v1.Uuid`), 2 `health` (float),
//! 3 `ultimate_percentage` (float), 4 `respawn_at` (int64).
//! `EventStatusOverviewMessage`: 1 / 2 `repeated EventPlayerStatusMessage team_one_status` /
//! `team_two_status`. `EventTeamStatusMessage`: 1..6 wither/crystal health floats,
//! 7 `dragon_health`. `EventGameOverviewMessage`: 1 / 2 `EventTeamStatusMessage team_*_status`,
//! 3 `tier_three_health` (float), 4 `game_start_time` (int64), 5 `wither_shields` (bool),
//! 6 `lock_game_time` (bool), 7 `mid_respawn_time` (int64).
//! `EventPlayerMessage`: 1 `player_uuid`, 2 `player_name_adventure`,
//! 3 `character_type` (`CharacterType`), 4 `team_one` (bool).
//! `EventOverviewMessage`: 1 `repeated EventPlayerMessage players`.
//! `OpenGuiMessage` / `CloseGuiMessage`: 1 `gui_type` (`GuiType`).
//! `OverrideHeartTextureMessage`: 1 `location_x` (int32), 2 `hardcore` (bool);
//! `ResetHeartTextureMessage`: empty.
//! `OverrideCosmeticResourcesMessage`: 1 `player_uuid`, 2 `character_type`,
//! 3 `model_path`, 4 `animation_path`, 5 `texture_path`.
//! `UpdateCosmeticsMessage`: 1 / 2 `repeated model_locations` / `animation_locations`.
//! `OverrideCharacterSuitResourcesMessage`: 1 `character_type`, 2 `repeated suit_names`.
//! `CharacterAbilityMessage`: 1 `character_type`, 2 `repeated abilities_adventure`.
//! `OverrideCharacterCosmeticMessage`: 1 `player_uuid`, 2 `character_type`, 3 `suit_name`.
//! `OverrideCharacterAbilityMessage`: 1 `repeated CharacterAbilityMessage abilities`.
//! `OverrideCharacterMessage`: 1 `character_type`, 2 `player_uuid`, 3 `color`
//! (`common.v1.Color`), 4 `equipped` (bool), 5 `suit_name`.

use serde::{Deserialize, Serialize};

use super::common::{
    decode_uuid, encode_uuid, put_color_field, read_color, Uuid,
};
use super::wire::{check_capacity, guard_len, put_int64, read_message, read_repeated_string};
use super::{
    expect_wire, put_bool, put_float, put_int32, put_message, put_string, validate_empty_message,
    ApolloError, Reader,
};

pub const EVENT_PLAYER_STATUS_TYPE: &str = "lunarclient.apollo.evnt.v1.EventPlayerStatusMessage";
pub const EVENT_STATUS_OVERVIEW_TYPE: &str =
    "lunarclient.apollo.evnt.v1.EventStatusOverviewMessage";
pub const EVENT_TEAM_STATUS_TYPE: &str = "lunarclient.apollo.evnt.v1.EventTeamStatusMessage";
pub const EVENT_GAME_OVERVIEW_TYPE: &str = "lunarclient.apollo.evnt.v1.EventGameOverviewMessage";
pub const EVENT_PLAYER_TYPE: &str = "lunarclient.apollo.evnt.v1.EventPlayerMessage";
pub const EVENT_OVERVIEW_TYPE: &str = "lunarclient.apollo.evnt.v1.EventOverviewMessage";
pub const OPEN_GUI_TYPE: &str = "lunarclient.apollo.evnt.v1.OpenGuiMessage";
pub const CLOSE_GUI_TYPE: &str = "lunarclient.apollo.evnt.v1.CloseGuiMessage";
pub const OVERRIDE_HEART_TEXTURE_TYPE: &str =
    "lunarclient.apollo.evnt.v1.OverrideHeartTextureMessage";
pub const RESET_HEART_TEXTURE_TYPE: &str = "lunarclient.apollo.evnt.v1.ResetHeartTextureMessage";
pub const OVERRIDE_COSMETIC_RESOURCES_TYPE: &str =
    "lunarclient.apollo.evnt.v1.OverrideCosmeticResourcesMessage";
pub const UPDATE_COSMETICS_TYPE: &str = "lunarclient.apollo.evnt.v1.UpdateCosmeticsMessage";
pub const OVERRIDE_CHARACTER_SUIT_RESOURCES_TYPE: &str =
    "lunarclient.apollo.evnt.v1.OverrideCharacterSuitResourcesMessage";
pub const CHARACTER_ABILITY_TYPE: &str = "lunarclient.apollo.evnt.v1.CharacterAbilityMessage";
pub const OVERRIDE_CHARACTER_COSMETIC_TYPE: &str =
    "lunarclient.apollo.evnt.v1.OverrideCharacterCosmeticMessage";
pub const OVERRIDE_CHARACTER_ABILITY_TYPE: &str =
    "lunarclient.apollo.evnt.v1.OverrideCharacterAbilityMessage";
pub const OVERRIDE_CHARACTER_TYPE: &str = "lunarclient.apollo.evnt.v1.OverrideCharacterMessage";

/// `lunarclient.apollo.evnt.v1.CharacterType` numeric values.
#[repr(i32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CharacterType {
    Unspecified = 0,
    Angel = 1,
    Axel = 2,
    Banjax = 3,
    Daedra = 4,
    Froska = 5,
    Granny = 6,
    GreatMage = 7,
    Ignus = 8,
    Tulabot = 9,
    SirBlock = 10,
    Harmony = 11,
}

/// `lunarclient.apollo.evnt.v1.GuiType` numeric values.
#[repr(i32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GuiType {
    Unspecified = 0,
    Suit = 1,
    CharacterSelection = 2,
    ObserverUi = 3,
    WelcomeUi = 4,
    Esc = 5,
    PlayerInventory = 6,
}

macro_rules! gui_message {
    ($struct_name:ident, $decode:ident, $encode:ident) => {
        /// `lunarclient.apollo.evnt.v1` GUI open/close message: 1 `gui_type` (`GuiType`).
        #[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
        #[serde(default, rename_all = "camelCase")]
        pub struct $struct_name {
            pub gui_type: i32,
        }

        pub fn $decode(bytes: &[u8]) -> Result<$struct_name, ApolloError> {
            guard_len(bytes)?;
            let mut out = $struct_name::default();
            let mut r = Reader::new(bytes);
            while let Some((field, wire)) = r.tag()? {
                match field {
                    1 => {
                        expect_wire(field, wire, 0)?;
                        out.gui_type = r.int32()?;
                    }
                    _ => r.skip(wire)?,
                }
            }
            Ok(out)
        }

        pub fn $encode(msg: &$struct_name) -> Vec<u8> {
            let mut out = Vec::new();
            if msg.gui_type != 0 {
                put_int32(&mut out, 1, msg.gui_type);
            }
            out
        }
    };
}

gui_message!(OpenGui, decode_open_gui, encode_open_gui);
gui_message!(CloseGui, decode_close_gui, encode_close_gui);

/// `lunarclient.apollo.evnt.v1.EventPlayerStatusMessage`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct EventPlayerStatus {
    pub player_uuid: Option<Uuid>,
    pub health: f32,
    pub ultimate_percentage: f32,
    pub respawn_at: i64,
}

pub fn decode_event_player_status(bytes: &[u8]) -> Result<EventPlayerStatus, ApolloError> {
    guard_len(bytes)?;
    let mut out = EventPlayerStatus::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                let body = read_message(&mut r, field, wire)?;
                out.player_uuid = Some(decode_uuid(body)?);
            }
            2 => {
                expect_wire(field, wire, 5)?;
                out.health = r.float()?;
            }
            3 => {
                expect_wire(field, wire, 5)?;
                out.ultimate_percentage = r.float()?;
            }
            4 => {
                expect_wire(field, wire, 0)?;
                out.respawn_at = r.int64()?;
            }
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_event_player_status(msg: &EventPlayerStatus) -> Vec<u8> {
    let mut out = Vec::new();
    if let Some(uuid) = &msg.player_uuid {
        put_message(&mut out, 1, &encode_uuid(uuid));
    }
    put_float(&mut out, 2, msg.health);
    put_float(&mut out, 3, msg.ultimate_percentage);
    put_int64(&mut out, 4, msg.respawn_at);
    out
}

/// `lunarclient.apollo.evnt.v1.EventStatusOverviewMessage`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct EventStatusOverview {
    pub team_one_status: Vec<EventPlayerStatus>,
    pub team_two_status: Vec<EventPlayerStatus>,
}

pub fn decode_event_status_overview(bytes: &[u8]) -> Result<EventStatusOverview, ApolloError> {
    guard_len(bytes)?;
    let mut out = EventStatusOverview::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                expect_wire(field, wire, 2)?;
                let body = r.bytes()?;
                check_capacity(out.team_one_status.len(), 1)?;
                out.team_one_status.push(decode_event_player_status(body)?);
            }
            2 => {
                expect_wire(field, wire, 2)?;
                let body = r.bytes()?;
                check_capacity(out.team_two_status.len(), 1)?;
                out.team_two_status.push(decode_event_player_status(body)?);
            }
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_event_status_overview(msg: &EventStatusOverview) -> Vec<u8> {
    let mut out = Vec::new();
    for status in &msg.team_one_status {
        put_message(&mut out, 1, &encode_event_player_status(status));
    }
    for status in &msg.team_two_status {
        put_message(&mut out, 2, &encode_event_player_status(status));
    }
    out
}

/// `lunarclient.apollo.evnt.v1.EventTeamStatusMessage`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct EventTeamStatus {
    pub top_wither_health: f32,
    pub top_crystal_health: f32,
    pub middle_wither_health: f32,
    pub middle_crystal_health: f32,
    pub bottom_wither_health: f32,
    pub bottom_crystal_health: f32,
    pub dragon_health: f32,
}

pub fn decode_event_team_status(bytes: &[u8]) -> Result<EventTeamStatus, ApolloError> {
    guard_len(bytes)?;
    let mut out = EventTeamStatus::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1..=7 => {
                expect_wire(field, wire, 5)?;
                match field {
                    1 => out.top_wither_health = r.float()?,
                    2 => out.top_crystal_health = r.float()?,
                    3 => out.middle_wither_health = r.float()?,
                    4 => out.middle_crystal_health = r.float()?,
                    5 => out.bottom_wither_health = r.float()?,
                    6 => out.bottom_crystal_health = r.float()?,
                    _ => out.dragon_health = r.float()?,
                }
            }
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_event_team_status(msg: &EventTeamStatus) -> Vec<u8> {
    let mut out = Vec::new();
    put_float(&mut out, 1, msg.top_wither_health);
    put_float(&mut out, 2, msg.top_crystal_health);
    put_float(&mut out, 3, msg.middle_wither_health);
    put_float(&mut out, 4, msg.middle_crystal_health);
    put_float(&mut out, 5, msg.bottom_wither_health);
    put_float(&mut out, 6, msg.bottom_crystal_health);
    put_float(&mut out, 7, msg.dragon_health);
    out
}

/// `lunarclient.apollo.evnt.v1.EventGameOverviewMessage`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct EventGameOverview {
    pub team_one_status: Option<EventTeamStatus>,
    pub team_two_status: Option<EventTeamStatus>,
    pub tier_three_health: f32,
    pub game_start_time: i64,
    pub wither_shields: bool,
    pub lock_game_time: bool,
    pub mid_respawn_time: i64,
}

pub fn decode_event_game_overview(bytes: &[u8]) -> Result<EventGameOverview, ApolloError> {
    guard_len(bytes)?;
    let mut out = EventGameOverview::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                let body = read_message(&mut r, field, wire)?;
                out.team_one_status = Some(decode_event_team_status(body)?);
            }
            2 => {
                let body = read_message(&mut r, field, wire)?;
                out.team_two_status = Some(decode_event_team_status(body)?);
            }
            3 => {
                expect_wire(field, wire, 5)?;
                out.tier_three_health = r.float()?;
            }
            4 => {
                expect_wire(field, wire, 0)?;
                out.game_start_time = r.int64()?;
            }
            5 => {
                expect_wire(field, wire, 0)?;
                out.wither_shields = r.varint()? != 0;
            }
            6 => {
                expect_wire(field, wire, 0)?;
                out.lock_game_time = r.varint()? != 0;
            }
            7 => {
                expect_wire(field, wire, 0)?;
                out.mid_respawn_time = r.int64()?;
            }
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_event_game_overview(msg: &EventGameOverview) -> Vec<u8> {
    let mut out = Vec::new();
    if let Some(status) = &msg.team_one_status {
        put_message(&mut out, 1, &encode_event_team_status(status));
    }
    if let Some(status) = &msg.team_two_status {
        put_message(&mut out, 2, &encode_event_team_status(status));
    }
    put_float(&mut out, 3, msg.tier_three_health);
    put_int64(&mut out, 4, msg.game_start_time);
    put_bool(&mut out, 5, msg.wither_shields);
    put_bool(&mut out, 6, msg.lock_game_time);
    put_int64(&mut out, 7, msg.mid_respawn_time);
    out
}

/// `lunarclient.apollo.evnt.v1.EventPlayerMessage`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct EventPlayer {
    pub player_uuid: Option<Uuid>,
    pub player_name_adventure: String,
    pub character_type: i32,
    pub team_one: bool,
}

pub fn decode_event_player(bytes: &[u8]) -> Result<EventPlayer, ApolloError> {
    guard_len(bytes)?;
    let mut out = EventPlayer::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                let body = read_message(&mut r, field, wire)?;
                out.player_uuid = Some(decode_uuid(body)?);
            }
            2 => {
                expect_wire(field, wire, 2)?;
                out.player_name_adventure = r.string()?;
            }
            3 => {
                expect_wire(field, wire, 0)?;
                out.character_type = r.int32()?;
            }
            4 => {
                expect_wire(field, wire, 0)?;
                out.team_one = r.varint()? != 0;
            }
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_event_player(msg: &EventPlayer) -> Vec<u8> {
    let mut out = Vec::new();
    if let Some(uuid) = &msg.player_uuid {
        put_message(&mut out, 1, &encode_uuid(uuid));
    }
    put_string(&mut out, 2, &msg.player_name_adventure);
    if msg.character_type != 0 {
        put_int32(&mut out, 3, msg.character_type);
    }
    put_bool(&mut out, 4, msg.team_one);
    out
}

/// `lunarclient.apollo.evnt.v1.EventOverviewMessage`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct EventOverview {
    pub players: Vec<EventPlayer>,
}

pub fn decode_event_overview(bytes: &[u8]) -> Result<EventOverview, ApolloError> {
    guard_len(bytes)?;
    let mut out = EventOverview::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                expect_wire(field, wire, 2)?;
                let body = r.bytes()?;
                check_capacity(out.players.len(), 1)?;
                out.players.push(decode_event_player(body)?);
            }
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_event_overview(msg: &EventOverview) -> Vec<u8> {
    let mut out = Vec::new();
    for player in &msg.players {
        put_message(&mut out, 1, &encode_event_player(player));
    }
    out
}

/// `lunarclient.apollo.evnt.v1.OverrideHeartTextureMessage`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct OverrideHeartTexture {
    pub location_x: i32,
    pub hardcore: bool,
}

pub fn decode_override_heart_texture(bytes: &[u8]) -> Result<OverrideHeartTexture, ApolloError> {
    guard_len(bytes)?;
    let mut out = OverrideHeartTexture::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                expect_wire(field, wire, 0)?;
                out.location_x = r.int32()?;
            }
            2 => {
                expect_wire(field, wire, 0)?;
                out.hardcore = r.varint()? != 0;
            }
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_override_heart_texture(msg: &OverrideHeartTexture) -> Vec<u8> {
    let mut out = Vec::new();
    if msg.location_x != 0 {
        put_int32(&mut out, 1, msg.location_x);
    }
    put_bool(&mut out, 2, msg.hardcore);
    out
}

/// `lunarclient.apollo.evnt.v1.OverrideCosmeticResourcesMessage`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct OverrideCosmeticResources {
    pub player_uuid: Option<Uuid>,
    pub character_type: i32,
    pub model_path: String,
    pub animation_path: String,
    pub texture_path: String,
}

pub fn decode_override_cosmetic_resources(
    bytes: &[u8],
) -> Result<OverrideCosmeticResources, ApolloError> {
    guard_len(bytes)?;
    let mut out = OverrideCosmeticResources::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                let body = read_message(&mut r, field, wire)?;
                out.player_uuid = Some(decode_uuid(body)?);
            }
            2 => {
                expect_wire(field, wire, 0)?;
                out.character_type = r.int32()?;
            }
            3 => {
                expect_wire(field, wire, 2)?;
                out.model_path = r.string()?;
            }
            4 => {
                expect_wire(field, wire, 2)?;
                out.animation_path = r.string()?;
            }
            5 => {
                expect_wire(field, wire, 2)?;
                out.texture_path = r.string()?;
            }
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_override_cosmetic_resources(msg: &OverrideCosmeticResources) -> Vec<u8> {
    let mut out = Vec::new();
    if let Some(uuid) = &msg.player_uuid {
        put_message(&mut out, 1, &encode_uuid(uuid));
    }
    if msg.character_type != 0 {
        put_int32(&mut out, 2, msg.character_type);
    }
    put_string(&mut out, 3, &msg.model_path);
    put_string(&mut out, 4, &msg.animation_path);
    put_string(&mut out, 5, &msg.texture_path);
    out
}

/// `lunarclient.apollo.evnt.v1.UpdateCosmeticsMessage`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct UpdateCosmetics {
    pub model_locations: Vec<String>,
    pub animation_locations: Vec<String>,
}

pub fn decode_update_cosmetics(bytes: &[u8]) -> Result<UpdateCosmetics, ApolloError> {
    guard_len(bytes)?;
    let mut out = UpdateCosmetics::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => read_repeated_string(&mut r, field, wire, &mut out.model_locations)?,
            2 => read_repeated_string(&mut r, field, wire, &mut out.animation_locations)?,
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_update_cosmetics(msg: &UpdateCosmetics) -> Vec<u8> {
    let mut out = Vec::new();
    for location in &msg.model_locations {
        super::put_bytes_field(&mut out, 1, location.as_bytes());
    }
    for location in &msg.animation_locations {
        super::put_bytes_field(&mut out, 2, location.as_bytes());
    }
    out
}

/// `lunarclient.apollo.evnt.v1.OverrideCharacterSuitResourcesMessage`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct OverrideCharacterSuitResources {
    pub character_type: i32,
    pub suit_names: Vec<String>,
}

pub fn decode_override_character_suit_resources(
    bytes: &[u8],
) -> Result<OverrideCharacterSuitResources, ApolloError> {
    guard_len(bytes)?;
    let mut out = OverrideCharacterSuitResources::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                expect_wire(field, wire, 0)?;
                out.character_type = r.int32()?;
            }
            2 => read_repeated_string(&mut r, field, wire, &mut out.suit_names)?,
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_override_character_suit_resources(msg: &OverrideCharacterSuitResources) -> Vec<u8> {
    let mut out = Vec::new();
    if msg.character_type != 0 {
        put_int32(&mut out, 1, msg.character_type);
    }
    for name in &msg.suit_names {
        super::put_bytes_field(&mut out, 2, name.as_bytes());
    }
    out
}

/// `lunarclient.apollo.evnt.v1.CharacterAbilityMessage`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct CharacterAbility {
    pub character_type: i32,
    pub abilities_adventure: Vec<String>,
}

pub fn decode_character_ability(bytes: &[u8]) -> Result<CharacterAbility, ApolloError> {
    guard_len(bytes)?;
    let mut out = CharacterAbility::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                expect_wire(field, wire, 0)?;
                out.character_type = r.int32()?;
            }
            2 => read_repeated_string(&mut r, field, wire, &mut out.abilities_adventure)?,
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_character_ability(msg: &CharacterAbility) -> Vec<u8> {
    let mut out = Vec::new();
    if msg.character_type != 0 {
        put_int32(&mut out, 1, msg.character_type);
    }
    for ability in &msg.abilities_adventure {
        super::put_bytes_field(&mut out, 2, ability.as_bytes());
    }
    out
}

/// `lunarclient.apollo.evnt.v1.OverrideCharacterCosmeticMessage`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct OverrideCharacterCosmetic {
    pub player_uuid: Option<Uuid>,
    pub character_type: i32,
    pub suit_name: String,
}

pub fn decode_override_character_cosmetic(
    bytes: &[u8],
) -> Result<OverrideCharacterCosmetic, ApolloError> {
    guard_len(bytes)?;
    let mut out = OverrideCharacterCosmetic::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                let body = read_message(&mut r, field, wire)?;
                out.player_uuid = Some(decode_uuid(body)?);
            }
            2 => {
                expect_wire(field, wire, 0)?;
                out.character_type = r.int32()?;
            }
            3 => {
                expect_wire(field, wire, 2)?;
                out.suit_name = r.string()?;
            }
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_override_character_cosmetic(msg: &OverrideCharacterCosmetic) -> Vec<u8> {
    let mut out = Vec::new();
    if let Some(uuid) = &msg.player_uuid {
        put_message(&mut out, 1, &encode_uuid(uuid));
    }
    if msg.character_type != 0 {
        put_int32(&mut out, 2, msg.character_type);
    }
    put_string(&mut out, 3, &msg.suit_name);
    out
}

/// `lunarclient.apollo.evnt.v1.OverrideCharacterAbilityMessage`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct OverrideCharacterAbility {
    pub abilities: Vec<CharacterAbility>,
}

pub fn decode_override_character_ability(
    bytes: &[u8],
) -> Result<OverrideCharacterAbility, ApolloError> {
    guard_len(bytes)?;
    let mut out = OverrideCharacterAbility::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                expect_wire(field, wire, 2)?;
                let body = r.bytes()?;
                check_capacity(out.abilities.len(), 1)?;
                out.abilities.push(decode_character_ability(body)?);
            }
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_override_character_ability(msg: &OverrideCharacterAbility) -> Vec<u8> {
    let mut out = Vec::new();
    for ability in &msg.abilities {
        put_message(&mut out, 1, &encode_character_ability(ability));
    }
    out
}

/// `lunarclient.apollo.evnt.v1.OverrideCharacterMessage`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct OverrideCharacter {
    pub character_type: i32,
    pub player_uuid: Option<Uuid>,
    pub color: Option<u32>,
    pub equipped: bool,
    pub suit_name: String,
}

pub fn decode_override_character(bytes: &[u8]) -> Result<OverrideCharacter, ApolloError> {
    guard_len(bytes)?;
    let mut out = OverrideCharacter::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                expect_wire(field, wire, 0)?;
                out.character_type = r.int32()?;
            }
            2 => {
                let body = read_message(&mut r, field, wire)?;
                out.player_uuid = Some(decode_uuid(body)?);
            }
            3 => out.color = Some(read_color(&mut r, field, wire)?),
            4 => {
                expect_wire(field, wire, 0)?;
                out.equipped = r.varint()? != 0;
            }
            5 => {
                expect_wire(field, wire, 2)?;
                out.suit_name = r.string()?;
            }
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_override_character(msg: &OverrideCharacter) -> Vec<u8> {
    let mut out = Vec::new();
    if msg.character_type != 0 {
        put_int32(&mut out, 1, msg.character_type);
    }
    if let Some(uuid) = &msg.player_uuid {
        put_message(&mut out, 2, &encode_uuid(uuid));
    }
    if let Some(color) = msg.color {
        put_color_field(&mut out, 3, color);
    }
    put_bool(&mut out, 4, msg.equipped);
    put_string(&mut out, 5, &msg.suit_name);
    out
}

/// Decoded `lunarclient.apollo.evnt.v1` message.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum EvntMessage {
    EventPlayerStatus(EventPlayerStatus),
    EventStatusOverview(EventStatusOverview),
    EventTeamStatus(EventTeamStatus),
    EventGameOverview(EventGameOverview),
    EventPlayer(EventPlayer),
    EventOverview(EventOverview),
    OpenGui(OpenGui),
    CloseGui(CloseGui),
    OverrideHeartTexture(OverrideHeartTexture),
    ResetHeartTexture,
    OverrideCosmeticResources(OverrideCosmeticResources),
    UpdateCosmetics(UpdateCosmetics),
    OverrideCharacterSuitResources(OverrideCharacterSuitResources),
    CharacterAbility(CharacterAbility),
    OverrideCharacterCosmetic(OverrideCharacterCosmetic),
    OverrideCharacterAbility(OverrideCharacterAbility),
    OverrideCharacter(OverrideCharacter),
}

pub fn type_name(msg: &EvntMessage) -> &'static str {
    match msg {
        EvntMessage::EventPlayerStatus(_) => EVENT_PLAYER_STATUS_TYPE,
        EvntMessage::EventStatusOverview(_) => EVENT_STATUS_OVERVIEW_TYPE,
        EvntMessage::EventTeamStatus(_) => EVENT_TEAM_STATUS_TYPE,
        EvntMessage::EventGameOverview(_) => EVENT_GAME_OVERVIEW_TYPE,
        EvntMessage::EventPlayer(_) => EVENT_PLAYER_TYPE,
        EvntMessage::EventOverview(_) => EVENT_OVERVIEW_TYPE,
        EvntMessage::OpenGui(_) => OPEN_GUI_TYPE,
        EvntMessage::CloseGui(_) => CLOSE_GUI_TYPE,
        EvntMessage::OverrideHeartTexture(_) => OVERRIDE_HEART_TEXTURE_TYPE,
        EvntMessage::ResetHeartTexture => RESET_HEART_TEXTURE_TYPE,
        EvntMessage::OverrideCosmeticResources(_) => OVERRIDE_COSMETIC_RESOURCES_TYPE,
        EvntMessage::UpdateCosmetics(_) => UPDATE_COSMETICS_TYPE,
        EvntMessage::OverrideCharacterSuitResources(_) => OVERRIDE_CHARACTER_SUIT_RESOURCES_TYPE,
        EvntMessage::CharacterAbility(_) => CHARACTER_ABILITY_TYPE,
        EvntMessage::OverrideCharacterCosmetic(_) => OVERRIDE_CHARACTER_COSMETIC_TYPE,
        EvntMessage::OverrideCharacterAbility(_) => OVERRIDE_CHARACTER_ABILITY_TYPE,
        EvntMessage::OverrideCharacter(_) => OVERRIDE_CHARACTER_TYPE,
    }
}

pub fn summary(msg: &EvntMessage) -> String {
    match msg {
        EvntMessage::EventPlayerStatus(m) => format!(
            "evnt player status health={} ultimate={} respawn_at={}",
            m.health, m.ultimate_percentage, m.respawn_at
        ),
        EvntMessage::EventStatusOverview(m) => format!(
            "evnt status overview team_one={} team_two={}",
            m.team_one_status.len(),
            m.team_two_status.len()
        ),
        EvntMessage::EventTeamStatus(m) => {
            format!("evnt team status dragon_health={}", m.dragon_health)
        }
        EvntMessage::EventGameOverview(m) => format!(
            "evnt game overview start={} tier_three={} shields={} lock_time={} mid_respawn={}",
            m.game_start_time, m.tier_three_health, m.wither_shields, m.lock_game_time,
            m.mid_respawn_time
        ),
        EvntMessage::EventPlayer(m) => format!(
            "evnt player name=\"{}\" character={} team_one={}",
            m.player_name_adventure, m.character_type, m.team_one
        ),
        EvntMessage::EventOverview(m) => format!("evnt overview players={}", m.players.len()),
        EvntMessage::OpenGui(m) => format!("evnt open gui type={}", m.gui_type),
        EvntMessage::CloseGui(m) => format!("evnt close gui type={}", m.gui_type),
        EvntMessage::OverrideHeartTexture(m) => {
            format!("evnt heart texture x={} hardcore={}", m.location_x, m.hardcore)
        }
        EvntMessage::ResetHeartTexture => "evnt reset heart texture".to_string(),
        EvntMessage::OverrideCosmeticResources(m) => format!(
            "evnt cosmetic resources character={} model=\"{}\"",
            m.character_type, m.model_path
        ),
        EvntMessage::UpdateCosmetics(m) => format!(
            "evnt update cosmetics models={} animations={}",
            m.model_locations.len(),
            m.animation_locations.len()
        ),
        EvntMessage::OverrideCharacterSuitResources(m) => format!(
            "evnt suit resources character={} suits={}",
            m.character_type,
            m.suit_names.len()
        ),
        EvntMessage::CharacterAbility(m) => format!(
            "evnt character ability character={} abilities={}",
            m.character_type,
            m.abilities_adventure.len()
        ),
        EvntMessage::OverrideCharacterCosmetic(m) => format!(
            "evnt character cosmetic character={} suit=\"{}\"",
            m.character_type, m.suit_name
        ),
        EvntMessage::OverrideCharacterAbility(m) => {
            format!("evnt character abilities count={}", m.abilities.len())
        }
        EvntMessage::OverrideCharacter(m) => format!(
            "evnt character type={} equipped={} suit=\"{}\"",
            m.character_type, m.equipped, m.suit_name
        ),
    }
}

pub fn decode_body(name: &str, body: &[u8]) -> Result<Option<EvntMessage>, ApolloError> {
    let msg = match name {
        EVENT_PLAYER_STATUS_TYPE => EvntMessage::EventPlayerStatus(decode_event_player_status(body)?),
        EVENT_STATUS_OVERVIEW_TYPE => {
            EvntMessage::EventStatusOverview(decode_event_status_overview(body)?)
        }
        EVENT_TEAM_STATUS_TYPE => EvntMessage::EventTeamStatus(decode_event_team_status(body)?),
        EVENT_GAME_OVERVIEW_TYPE => EvntMessage::EventGameOverview(decode_event_game_overview(body)?),
        EVENT_PLAYER_TYPE => EvntMessage::EventPlayer(decode_event_player(body)?),
        EVENT_OVERVIEW_TYPE => EvntMessage::EventOverview(decode_event_overview(body)?),
        OPEN_GUI_TYPE => EvntMessage::OpenGui(decode_open_gui(body)?),
        CLOSE_GUI_TYPE => EvntMessage::CloseGui(decode_close_gui(body)?),
        OVERRIDE_HEART_TEXTURE_TYPE => {
            EvntMessage::OverrideHeartTexture(decode_override_heart_texture(body)?)
        }
        RESET_HEART_TEXTURE_TYPE => {
            guard_len(body)?;
            validate_empty_message(body)?;
            EvntMessage::ResetHeartTexture
        }
        OVERRIDE_COSMETIC_RESOURCES_TYPE => {
            EvntMessage::OverrideCosmeticResources(decode_override_cosmetic_resources(body)?)
        }
        UPDATE_COSMETICS_TYPE => EvntMessage::UpdateCosmetics(decode_update_cosmetics(body)?),
        OVERRIDE_CHARACTER_SUIT_RESOURCES_TYPE => EvntMessage::OverrideCharacterSuitResources(
            decode_override_character_suit_resources(body)?,
        ),
        CHARACTER_ABILITY_TYPE => EvntMessage::CharacterAbility(decode_character_ability(body)?),
        OVERRIDE_CHARACTER_COSMETIC_TYPE => {
            EvntMessage::OverrideCharacterCosmetic(decode_override_character_cosmetic(body)?)
        }
        OVERRIDE_CHARACTER_ABILITY_TYPE => {
            EvntMessage::OverrideCharacterAbility(decode_override_character_ability(body)?)
        }
        OVERRIDE_CHARACTER_TYPE => EvntMessage::OverrideCharacter(decode_override_character(body)?),
        _ => return Ok(None),
    };
    Ok(Some(msg))
}

pub fn encode_body(msg: &EvntMessage) -> (&'static str, Vec<u8>) {
    match msg {
        EvntMessage::EventPlayerStatus(m) => (EVENT_PLAYER_STATUS_TYPE, encode_event_player_status(m)),
        EvntMessage::EventStatusOverview(m) => (EVENT_STATUS_OVERVIEW_TYPE, encode_event_status_overview(m)),
        EvntMessage::EventTeamStatus(m) => (EVENT_TEAM_STATUS_TYPE, encode_event_team_status(m)),
        EvntMessage::EventGameOverview(m) => (EVENT_GAME_OVERVIEW_TYPE, encode_event_game_overview(m)),
        EvntMessage::EventPlayer(m) => (EVENT_PLAYER_TYPE, encode_event_player(m)),
        EvntMessage::EventOverview(m) => (EVENT_OVERVIEW_TYPE, encode_event_overview(m)),
        EvntMessage::OpenGui(m) => (OPEN_GUI_TYPE, encode_open_gui(m)),
        EvntMessage::CloseGui(m) => (CLOSE_GUI_TYPE, encode_close_gui(m)),
        EvntMessage::OverrideHeartTexture(m) => (OVERRIDE_HEART_TEXTURE_TYPE, encode_override_heart_texture(m)),
        EvntMessage::ResetHeartTexture => (RESET_HEART_TEXTURE_TYPE, Vec::new()),
        EvntMessage::OverrideCosmeticResources(m) => (OVERRIDE_COSMETIC_RESOURCES_TYPE, encode_override_cosmetic_resources(m)),
        EvntMessage::UpdateCosmetics(m) => (UPDATE_COSMETICS_TYPE, encode_update_cosmetics(m)),
        EvntMessage::OverrideCharacterSuitResources(m) => (OVERRIDE_CHARACTER_SUIT_RESOURCES_TYPE, encode_override_character_suit_resources(m)),
        EvntMessage::CharacterAbility(m) => (CHARACTER_ABILITY_TYPE, encode_character_ability(m)),
        EvntMessage::OverrideCharacterCosmetic(m) => (OVERRIDE_CHARACTER_COSMETIC_TYPE, encode_override_character_cosmetic(m)),
        EvntMessage::OverrideCharacterAbility(m) => (OVERRIDE_CHARACTER_ABILITY_TYPE, encode_override_character_ability(m)),
        EvntMessage::OverrideCharacter(m) => (OVERRIDE_CHARACTER_TYPE, encode_override_character(m)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_overview() -> EventGameOverview {
        EventGameOverview {
            team_one_status: Some(EventTeamStatus {
                top_wither_health: 100.0,
                dragon_health: 20.5,
                ..Default::default()
            }),
            team_two_status: Some(EventTeamStatus::default()),
            tier_three_health: 50.0,
            game_start_time: 1_700_000_000,
            wither_shields: true,
            lock_game_time: true,
            mid_respawn_time: -1,
        }
    }

    #[test]
    fn evnt_messages_round_trip() {
        let overview = sample_overview();
        let bytes = encode_event_game_overview(&overview);
        assert_eq!(decode_event_game_overview(&bytes).unwrap(), overview);
        assert_eq!(
            encode_event_game_overview(&decode_event_game_overview(&bytes).unwrap()),
            bytes
        );

        let messages = vec![
            EvntMessage::EventGameOverview(overview),
            EvntMessage::EventStatusOverview(EventStatusOverview {
                team_one_status: vec![EventPlayerStatus {
                    player_uuid: Some(Uuid { high64: 1, low64: 2 }),
                    health: 10.0,
                    ultimate_percentage: 0.5,
                    respawn_at: 0,
                }],
                team_two_status: vec![EventPlayerStatus::default()],
            }),
            EvntMessage::EventOverview(EventOverview {
                players: vec![EventPlayer {
                    player_uuid: Some(Uuid { high64: 3, low64: 4 }),
                    player_name_adventure: "{\"text\":\"Axel\"}".to_string(),
                    character_type: CharacterType::Axel as i32,
                    team_one: true,
                }],
            }),
            EvntMessage::OpenGui(OpenGui {
                gui_type: GuiType::Suit as i32,
            }),
            EvntMessage::OverrideHeartTexture(OverrideHeartTexture {
                location_x: -3,
                hardcore: true,
            }),
            EvntMessage::UpdateCosmetics(UpdateCosmetics {
                model_locations: vec!["models/a".to_string(), String::new()],
                animation_locations: vec!["anim/a".to_string()],
            }),
            EvntMessage::OverrideCharacterAbility(OverrideCharacterAbility {
                abilities: vec![CharacterAbility {
                    character_type: CharacterType::Harmony as i32,
                    abilities_adventure: vec!["{\"text\":\"Heal\"}".to_string()],
                }],
            }),
            EvntMessage::OverrideCharacter(OverrideCharacter {
                character_type: CharacterType::Ignus as i32,
                player_uuid: Some(Uuid { high64: 5, low64: 6 }),
                color: Some(0xffff_0000),
                equipped: true,
                suit_name: "default".to_string(),
            }),
            EvntMessage::ResetHeartTexture,
        ];
        for message in messages {
            let (name, bytes) = encode_body(&message);
            assert_eq!(decode_body(name, &bytes).unwrap(), Some(message));
        }
    }

    #[test]
    fn evnt_matches_golden_bytes() {
        assert_eq!(
            encode_open_gui(&OpenGui {
                gui_type: GuiType::CharacterSelection as i32
            }),
            vec![0x08, 0x02]
        );
        assert_eq!(
            encode_override_heart_texture(&OverrideHeartTexture {
                location_x: 1,
                hardcore: true
            }),
            vec![0x08, 0x01, 0x10, 0x01]
        );
    }

    #[test]
    fn evnt_empty_message_uses_defaults() {
        assert_eq!(decode_event_game_overview(&[]).unwrap(), EventGameOverview::default());
        assert!(encode_event_player(&EventPlayer::default()).is_empty());
        assert_eq!(decode_event_player_status(&[]).unwrap(), EventPlayerStatus::default());
        assert_eq!(
            decode_body(RESET_HEART_TEXTURE_TYPE, &[]).unwrap(),
            Some(EvntMessage::ResetHeartTexture)
        );
    }

    #[test]
    fn evnt_rejects_malformed_input() {
        assert_eq!(
            decode_event_player(&[0x10, 0x01]),
            Err(ApolloError::WrongWireType { field: 2, expected: 2, got: 0 })
        );
        assert_eq!(decode_event_overview(&[0x0a, 0x02, 0x08]), Err(ApolloError::Truncated));
        assert_eq!(decode_open_gui(&[0x08]), Err(ApolloError::Truncated));
        assert_eq!(
            decode_update_cosmetics(&[0x0a, 0x01, 0xff]),
            Err(ApolloError::InvalidUtf8)
        );
    }
}
