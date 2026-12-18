//! `lunarclient.apollo.cosmetic.v1` — NPC cosmetics, emotes, and sprays.
//!
//! Field numbers follow `research/apollo/protos/lunarclient/apollo/cosmetic/v1/schema.proto`:
//!
//! - `EquipNpcCosmeticsMessage`: 1 `npc_uuid` (`Uuid`), 2 `repeated Cosmetic cosmetics`,
//!   3 `bool copy_local_cosmetics`
//! - `UnequipNpcCosmeticsMessage`: 1 `npc_uuid`, 2 `repeated int32 cosmetic_ids` (packed)
//! - `ResetNpcCosmeticsMessage`: 1 `npc_uuid`
//! - `Cosmetic`: 1 `int32 id`, oneof `options` { 2 `hat_options`, 3 `cloak_options`,
//!   4 `pet_options`, 5 `body_options` }
//! - `HatOptions`: 1 `show_over_helmet`, 2 `show_over_skin_layer`, 3 `height_offset` (float)
//! - `CloakOptions`: 1 `use_cloth_physics`; `PetOptions`: 1 `flip_shoulder`;
//!   `BodyOptions`: 1 `show_over_chestplate`, 2 `show_over_leggings`, 3 `show_over_boots`
//! - `StartNpcEmoteMessage`: 1 `npc_uuid`, 2 `emote` (`Emote { 1 id, 2 metadata }`)
//! - `StopNpcEmoteMessage`: 1 `npc_uuid`; `ResetNpcEmotesMessage`: empty
//! - `DisplaySprayMessage`: 1 `int32 spray_id`, 2 `location` (`BlockLocation`),
//!   3 `facing` (`packetenrichment.v1.Direction`), 4 `rotation` (float), 5 `duration`
//! - `RemoveSprayMessage`: 1 `int32 spray_id`, 2 `location`; `ResetSpraysMessage`: empty

use serde::{Deserialize, Serialize};

use super::common::{
    block_location_text, decode_duration, decode_uuid, encode_duration, encode_uuid,
    put_block_location_field, read_block_location, Duration, Uuid,
};
use super::wire::{
    check_capacity, guard_len, put_packed_i32, read_message, read_repeated_i32,
};
use super::{
    expect_wire, put_bool, put_float, put_int32, put_message, validate_empty_message, ApolloError,
    BlockLocation, Reader,
};

pub const EQUIP_NPC_COSMETICS_TYPE: &str =
    "lunarclient.apollo.cosmetic.v1.EquipNpcCosmeticsMessage";
pub const UNEQUIP_NPC_COSMETICS_TYPE: &str =
    "lunarclient.apollo.cosmetic.v1.UnequipNpcCosmeticsMessage";
pub const RESET_NPC_COSMETICS_TYPE: &str =
    "lunarclient.apollo.cosmetic.v1.ResetNpcCosmeticsMessage";
pub const START_NPC_EMOTE_TYPE: &str = "lunarclient.apollo.cosmetic.v1.StartNpcEmoteMessage";
pub const STOP_NPC_EMOTE_TYPE: &str = "lunarclient.apollo.cosmetic.v1.StopNpcEmoteMessage";
pub const RESET_NPC_EMOTES_TYPE: &str = "lunarclient.apollo.cosmetic.v1.ResetNpcEmotesMessage";
pub const DISPLAY_SPRAY_TYPE: &str = "lunarclient.apollo.cosmetic.v1.DisplaySprayMessage";
pub const REMOVE_SPRAY_TYPE: &str = "lunarclient.apollo.cosmetic.v1.RemoveSprayMessage";
pub const RESET_SPRAYS_TYPE: &str = "lunarclient.apollo.cosmetic.v1.ResetSpraysMessage";

/// `lunarclient.apollo.packetenrichment.v1.Direction` numeric values. `DisplaySpray.facing`
/// stores the raw `i32` so unknown enum values survive a round trip.
#[repr(i32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Direction {
    Unspecified = 0,
    Down = 1,
    Up = 2,
    North = 3,
    South = 4,
    West = 5,
    East = 6,
}

/// `lunarclient.apollo.cosmetic.v1.HatOptions`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct HatOptions {
    pub show_over_helmet: bool,
    pub show_over_skin_layer: bool,
    pub height_offset: f32,
}

pub fn decode_hat_options(bytes: &[u8]) -> Result<HatOptions, ApolloError> {
    guard_len(bytes)?;
    let mut out = HatOptions::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                expect_wire(field, wire, 0)?;
                out.show_over_helmet = r.varint()? != 0;
            }
            2 => {
                expect_wire(field, wire, 0)?;
                out.show_over_skin_layer = r.varint()? != 0;
            }
            3 => {
                expect_wire(field, wire, 5)?;
                out.height_offset = r.float()?;
            }
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_hat_options(msg: &HatOptions) -> Vec<u8> {
    let mut out = Vec::new();
    put_bool(&mut out, 1, msg.show_over_helmet);
    put_bool(&mut out, 2, msg.show_over_skin_layer);
    put_float(&mut out, 3, msg.height_offset);
    out
}

/// `lunarclient.apollo.cosmetic.v1.CloakOptions`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct CloakOptions {
    pub use_cloth_physics: bool,
}

pub fn decode_cloak_options(bytes: &[u8]) -> Result<CloakOptions, ApolloError> {
    guard_len(bytes)?;
    let mut out = CloakOptions::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                expect_wire(field, wire, 0)?;
                out.use_cloth_physics = r.varint()? != 0;
            }
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_cloak_options(msg: &CloakOptions) -> Vec<u8> {
    let mut out = Vec::new();
    put_bool(&mut out, 1, msg.use_cloth_physics);
    out
}

/// `lunarclient.apollo.cosmetic.v1.PetOptions`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct PetOptions {
    pub flip_shoulder: bool,
}

pub fn decode_pet_options(bytes: &[u8]) -> Result<PetOptions, ApolloError> {
    guard_len(bytes)?;
    let mut out = PetOptions::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                expect_wire(field, wire, 0)?;
                out.flip_shoulder = r.varint()? != 0;
            }
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_pet_options(msg: &PetOptions) -> Vec<u8> {
    let mut out = Vec::new();
    put_bool(&mut out, 1, msg.flip_shoulder);
    out
}

/// `lunarclient.apollo.cosmetic.v1.BodyOptions`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct BodyOptions {
    pub show_over_chestplate: bool,
    pub show_over_leggings: bool,
    pub show_over_boots: bool,
}

pub fn decode_body_options(bytes: &[u8]) -> Result<BodyOptions, ApolloError> {
    guard_len(bytes)?;
    let mut out = BodyOptions::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                expect_wire(field, wire, 0)?;
                out.show_over_chestplate = r.varint()? != 0;
            }
            2 => {
                expect_wire(field, wire, 0)?;
                out.show_over_leggings = r.varint()? != 0;
            }
            3 => {
                expect_wire(field, wire, 0)?;
                out.show_over_boots = r.varint()? != 0;
            }
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_body_options(msg: &BodyOptions) -> Vec<u8> {
    let mut out = Vec::new();
    put_bool(&mut out, 1, msg.show_over_chestplate);
    put_bool(&mut out, 2, msg.show_over_leggings);
    put_bool(&mut out, 3, msg.show_over_boots);
    out
}

/// `Cosmetic.options` oneof; the last option field seen on the wire wins.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CosmeticOptions {
    Hat(HatOptions),
    Cloak(CloakOptions),
    Pet(PetOptions),
    Body(BodyOptions),
}

/// `lunarclient.apollo.cosmetic.v1.Cosmetic`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Cosmetic {
    pub id: i32,
    pub options: Option<CosmeticOptions>,
}

pub fn decode_cosmetic(bytes: &[u8]) -> Result<Cosmetic, ApolloError> {
    guard_len(bytes)?;
    let mut out = Cosmetic::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                expect_wire(field, wire, 0)?;
                out.id = r.int32()?;
            }
            2 => {
                let body = read_message(&mut r, field, wire)?;
                out.options = Some(CosmeticOptions::Hat(decode_hat_options(body)?));
            }
            3 => {
                let body = read_message(&mut r, field, wire)?;
                out.options = Some(CosmeticOptions::Cloak(decode_cloak_options(body)?));
            }
            4 => {
                let body = read_message(&mut r, field, wire)?;
                out.options = Some(CosmeticOptions::Pet(decode_pet_options(body)?));
            }
            5 => {
                let body = read_message(&mut r, field, wire)?;
                out.options = Some(CosmeticOptions::Body(decode_body_options(body)?));
            }
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_cosmetic(msg: &Cosmetic) -> Vec<u8> {
    let mut out = Vec::new();
    if msg.id != 0 {
        put_int32(&mut out, 1, msg.id);
    }
    match &msg.options {
        Some(CosmeticOptions::Hat(o)) => put_message(&mut out, 2, &encode_hat_options(o)),
        Some(CosmeticOptions::Cloak(o)) => put_message(&mut out, 3, &encode_cloak_options(o)),
        Some(CosmeticOptions::Pet(o)) => put_message(&mut out, 4, &encode_pet_options(o)),
        Some(CosmeticOptions::Body(o)) => put_message(&mut out, 5, &encode_body_options(o)),
        None => {}
    }
    out
}

/// `lunarclient.apollo.cosmetic.v1.EquipNpcCosmeticsMessage`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct EquipNpcCosmetics {
    pub npc_uuid: Option<Uuid>,
    pub cosmetics: Vec<Cosmetic>,
    pub copy_local_cosmetics: bool,
}

pub fn decode_equip_npc_cosmetics(bytes: &[u8]) -> Result<EquipNpcCosmetics, ApolloError> {
    guard_len(bytes)?;
    let mut out = EquipNpcCosmetics::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                let body = read_message(&mut r, field, wire)?;
                out.npc_uuid = Some(decode_uuid(body)?);
            }
            2 => {
                let body = read_message(&mut r, field, wire)?;
                check_capacity(out.cosmetics.len(), 1)?;
                out.cosmetics.push(decode_cosmetic(body)?);
            }
            3 => {
                expect_wire(field, wire, 0)?;
                out.copy_local_cosmetics = r.varint()? != 0;
            }
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_equip_npc_cosmetics(msg: &EquipNpcCosmetics) -> Vec<u8> {
    let mut out = Vec::new();
    if let Some(uuid) = &msg.npc_uuid {
        put_message(&mut out, 1, &encode_uuid(uuid));
    }
    for cosmetic in &msg.cosmetics {
        put_message(&mut out, 2, &encode_cosmetic(cosmetic));
    }
    put_bool(&mut out, 3, msg.copy_local_cosmetics);
    out
}

/// `lunarclient.apollo.cosmetic.v1.UnequipNpcCosmeticsMessage`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct UnequipNpcCosmetics {
    pub npc_uuid: Option<Uuid>,
    pub cosmetic_ids: Vec<i32>,
}

pub fn decode_unequip_npc_cosmetics(bytes: &[u8]) -> Result<UnequipNpcCosmetics, ApolloError> {
    guard_len(bytes)?;
    let mut out = UnequipNpcCosmetics::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                let body = read_message(&mut r, field, wire)?;
                out.npc_uuid = Some(decode_uuid(body)?);
            }
            2 => read_repeated_i32(&mut r, field, wire, &mut out.cosmetic_ids, false)?,
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_unequip_npc_cosmetics(msg: &UnequipNpcCosmetics) -> Vec<u8> {
    let mut out = Vec::new();
    if let Some(uuid) = &msg.npc_uuid {
        put_message(&mut out, 1, &encode_uuid(uuid));
    }
    put_packed_i32(&mut out, 2, &msg.cosmetic_ids);
    out
}

/// `lunarclient.apollo.cosmetic.v1.ResetNpcCosmeticsMessage`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ResetNpcCosmetics {
    pub npc_uuid: Option<Uuid>,
}

pub fn decode_reset_npc_cosmetics(bytes: &[u8]) -> Result<ResetNpcCosmetics, ApolloError> {
    guard_len(bytes)?;
    let mut out = ResetNpcCosmetics::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                let body = read_message(&mut r, field, wire)?;
                out.npc_uuid = Some(decode_uuid(body)?);
            }
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_reset_npc_cosmetics(msg: &ResetNpcCosmetics) -> Vec<u8> {
    let mut out = Vec::new();
    if let Some(uuid) = &msg.npc_uuid {
        put_message(&mut out, 1, &encode_uuid(uuid));
    }
    out
}

/// `lunarclient.apollo.cosmetic.v1.Emote`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Emote {
    pub id: i32,
    pub metadata: i32,
}

pub fn decode_emote(bytes: &[u8]) -> Result<Emote, ApolloError> {
    guard_len(bytes)?;
    let mut out = Emote::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                expect_wire(field, wire, 0)?;
                out.id = r.int32()?;
            }
            2 => {
                expect_wire(field, wire, 0)?;
                out.metadata = r.int32()?;
            }
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_emote(msg: &Emote) -> Vec<u8> {
    let mut out = Vec::new();
    if msg.id != 0 {
        put_int32(&mut out, 1, msg.id);
    }
    if msg.metadata != 0 {
        put_int32(&mut out, 2, msg.metadata);
    }
    out
}

/// `lunarclient.apollo.cosmetic.v1.StartNpcEmoteMessage`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct StartNpcEmote {
    pub npc_uuid: Option<Uuid>,
    pub emote: Option<Emote>,
}

pub fn decode_start_npc_emote(bytes: &[u8]) -> Result<StartNpcEmote, ApolloError> {
    guard_len(bytes)?;
    let mut out = StartNpcEmote::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                let body = read_message(&mut r, field, wire)?;
                out.npc_uuid = Some(decode_uuid(body)?);
            }
            2 => {
                let body = read_message(&mut r, field, wire)?;
                out.emote = Some(decode_emote(body)?);
            }
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_start_npc_emote(msg: &StartNpcEmote) -> Vec<u8> {
    let mut out = Vec::new();
    if let Some(uuid) = &msg.npc_uuid {
        put_message(&mut out, 1, &encode_uuid(uuid));
    }
    if let Some(emote) = &msg.emote {
        put_message(&mut out, 2, &encode_emote(emote));
    }
    out
}

/// `lunarclient.apollo.cosmetic.v1.StopNpcEmoteMessage`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct StopNpcEmote {
    pub npc_uuid: Option<Uuid>,
}

pub fn decode_stop_npc_emote(bytes: &[u8]) -> Result<StopNpcEmote, ApolloError> {
    guard_len(bytes)?;
    let mut out = StopNpcEmote::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                let body = read_message(&mut r, field, wire)?;
                out.npc_uuid = Some(decode_uuid(body)?);
            }
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_stop_npc_emote(msg: &StopNpcEmote) -> Vec<u8> {
    let mut out = Vec::new();
    if let Some(uuid) = &msg.npc_uuid {
        put_message(&mut out, 1, &encode_uuid(uuid));
    }
    out
}

/// `lunarclient.apollo.cosmetic.v1.DisplaySprayMessage`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct DisplaySpray {
    pub spray_id: i32,
    pub location: Option<BlockLocation>,
    pub facing: i32,
    pub rotation: f32,
    pub duration: Option<Duration>,
}

pub fn decode_display_spray(bytes: &[u8]) -> Result<DisplaySpray, ApolloError> {
    guard_len(bytes)?;
    let mut out = DisplaySpray::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                expect_wire(field, wire, 0)?;
                out.spray_id = r.int32()?;
            }
            2 => out.location = Some(read_block_location(&mut r, field, wire)?),
            3 => {
                expect_wire(field, wire, 0)?;
                out.facing = r.int32()?;
            }
            4 => {
                expect_wire(field, wire, 5)?;
                out.rotation = r.float()?;
            }
            5 => {
                let body = read_message(&mut r, field, wire)?;
                out.duration = Some(decode_duration(body)?);
            }
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_display_spray(msg: &DisplaySpray) -> Vec<u8> {
    let mut out = Vec::new();
    if msg.spray_id != 0 {
        put_int32(&mut out, 1, msg.spray_id);
    }
    if let Some(location) = &msg.location {
        put_block_location_field(&mut out, 2, location);
    }
    if msg.facing != 0 {
        put_int32(&mut out, 3, msg.facing);
    }
    put_float(&mut out, 4, msg.rotation);
    if let Some(duration) = &msg.duration {
        put_message(&mut out, 5, &encode_duration(duration));
    }
    out
}

/// `lunarclient.apollo.cosmetic.v1.RemoveSprayMessage`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct RemoveSpray {
    pub spray_id: i32,
    pub location: Option<BlockLocation>,
}

pub fn decode_remove_spray(bytes: &[u8]) -> Result<RemoveSpray, ApolloError> {
    guard_len(bytes)?;
    let mut out = RemoveSpray::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                expect_wire(field, wire, 0)?;
                out.spray_id = r.int32()?;
            }
            2 => out.location = Some(read_block_location(&mut r, field, wire)?),
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_remove_spray(msg: &RemoveSpray) -> Vec<u8> {
    let mut out = Vec::new();
    if msg.spray_id != 0 {
        put_int32(&mut out, 1, msg.spray_id);
    }
    if let Some(location) = &msg.location {
        put_block_location_field(&mut out, 2, location);
    }
    out
}

/// Decoded `lunarclient.apollo.cosmetic.v1` message.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CosmeticMessage {
    EquipNpcCosmetics(EquipNpcCosmetics),
    UnequipNpcCosmetics(UnequipNpcCosmetics),
    ResetNpcCosmetics(ResetNpcCosmetics),
    StartNpcEmote(StartNpcEmote),
    StopNpcEmote(StopNpcEmote),
    ResetNpcEmotes,
    DisplaySpray(DisplaySpray),
    RemoveSpray(RemoveSpray),
    ResetSprays,
}

pub fn type_name(msg: &CosmeticMessage) -> &'static str {
    match msg {
        CosmeticMessage::EquipNpcCosmetics(_) => EQUIP_NPC_COSMETICS_TYPE,
        CosmeticMessage::UnequipNpcCosmetics(_) => UNEQUIP_NPC_COSMETICS_TYPE,
        CosmeticMessage::ResetNpcCosmetics(_) => RESET_NPC_COSMETICS_TYPE,
        CosmeticMessage::StartNpcEmote(_) => START_NPC_EMOTE_TYPE,
        CosmeticMessage::StopNpcEmote(_) => STOP_NPC_EMOTE_TYPE,
        CosmeticMessage::ResetNpcEmotes => RESET_NPC_EMOTES_TYPE,
        CosmeticMessage::DisplaySpray(_) => DISPLAY_SPRAY_TYPE,
        CosmeticMessage::RemoveSpray(_) => REMOVE_SPRAY_TYPE,
        CosmeticMessage::ResetSprays => RESET_SPRAYS_TYPE,
    }
}

pub fn summary(msg: &CosmeticMessage) -> String {
    match msg {
        CosmeticMessage::EquipNpcCosmetics(m) => format!(
            "cosmetic equip npc cosmetics={} copy_local={}",
            m.cosmetics.len(),
            m.copy_local_cosmetics
        ),
        CosmeticMessage::UnequipNpcCosmetics(m) => {
            format!("cosmetic unequip npc ids={:?}", m.cosmetic_ids)
        }
        CosmeticMessage::ResetNpcCosmetics(_) => "cosmetic reset npc".to_string(),
        CosmeticMessage::StartNpcEmote(m) => {
            let emote = m
                .emote
                .as_ref()
                .map(|e| format!("id={} metadata={}", e.id, e.metadata))
                .unwrap_or_else(|| "none".to_string());
            format!("cosmetic start npc emote {emote}")
        }
        CosmeticMessage::StopNpcEmote(_) => "cosmetic stop npc emote".to_string(),
        CosmeticMessage::ResetNpcEmotes => "cosmetic reset npc emotes".to_string(),
        CosmeticMessage::DisplaySpray(m) => {
            let duration = m
                .duration
                .map(|d| format!("{}s+{}ns", d.seconds, d.nanos))
                .unwrap_or_else(|| "none".to_string());
            format!(
                "cosmetic display spray id={} location={} facing={} rotation={} duration={}",
                m.spray_id,
                block_location_text(m.location.as_ref()),
                m.facing,
                m.rotation,
                duration
            )
        }
        CosmeticMessage::RemoveSpray(m) => format!(
            "cosmetic remove spray id={} location={}",
            m.spray_id,
            block_location_text(m.location.as_ref())
        ),
        CosmeticMessage::ResetSprays => "cosmetic reset sprays".to_string(),
    }
}

pub fn decode_body(name: &str, body: &[u8]) -> Result<Option<CosmeticMessage>, ApolloError> {
    let msg = match name {
        EQUIP_NPC_COSMETICS_TYPE => {
            CosmeticMessage::EquipNpcCosmetics(decode_equip_npc_cosmetics(body)?)
        }
        UNEQUIP_NPC_COSMETICS_TYPE => {
            CosmeticMessage::UnequipNpcCosmetics(decode_unequip_npc_cosmetics(body)?)
        }
        RESET_NPC_COSMETICS_TYPE => {
            CosmeticMessage::ResetNpcCosmetics(decode_reset_npc_cosmetics(body)?)
        }
        START_NPC_EMOTE_TYPE => CosmeticMessage::StartNpcEmote(decode_start_npc_emote(body)?),
        STOP_NPC_EMOTE_TYPE => CosmeticMessage::StopNpcEmote(decode_stop_npc_emote(body)?),
        RESET_NPC_EMOTES_TYPE => {
            guard_len(body)?;
            validate_empty_message(body)?;
            CosmeticMessage::ResetNpcEmotes
        }
        DISPLAY_SPRAY_TYPE => CosmeticMessage::DisplaySpray(decode_display_spray(body)?),
        REMOVE_SPRAY_TYPE => CosmeticMessage::RemoveSpray(decode_remove_spray(body)?),
        RESET_SPRAYS_TYPE => {
            guard_len(body)?;
            validate_empty_message(body)?;
            CosmeticMessage::ResetSprays
        }
        _ => return Ok(None),
    };
    Ok(Some(msg))
}

pub fn encode_body(msg: &CosmeticMessage) -> (&'static str, Vec<u8>) {
    match msg {
        CosmeticMessage::EquipNpcCosmetics(m) => {
            (EQUIP_NPC_COSMETICS_TYPE, encode_equip_npc_cosmetics(m))
        }
        CosmeticMessage::UnequipNpcCosmetics(m) => (
            UNEQUIP_NPC_COSMETICS_TYPE,
            encode_unequip_npc_cosmetics(m),
        ),
        CosmeticMessage::ResetNpcCosmetics(m) => (
            RESET_NPC_COSMETICS_TYPE,
            encode_reset_npc_cosmetics(m),
        ),
        CosmeticMessage::StartNpcEmote(m) => (START_NPC_EMOTE_TYPE, encode_start_npc_emote(m)),
        CosmeticMessage::StopNpcEmote(m) => (STOP_NPC_EMOTE_TYPE, encode_stop_npc_emote(m)),
        CosmeticMessage::ResetNpcEmotes => (RESET_NPC_EMOTES_TYPE, Vec::new()),
        CosmeticMessage::DisplaySpray(m) => (DISPLAY_SPRAY_TYPE, encode_display_spray(m)),
        CosmeticMessage::RemoveSpray(m) => (REMOVE_SPRAY_TYPE, encode_remove_spray(m)),
        CosmeticMessage::ResetSprays => (RESET_SPRAYS_TYPE, Vec::new()),
    }
}
