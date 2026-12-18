//! `lunarclient.apollo.packetenrichment.v1` — enriched copies of vanilla packets.
//!
//! `PacketInfo`: 1 `instantiation_time` (`google.protobuf.Timestamp`).
//! `PlayerInfo`: 1 `player_uuid` (`common.v1.Uuid`), 2 `location`
//! (`common.v1.PlayerLocation`), 3 `sneaking`, 4 `sprinting`, 5 `jumping` (bool),
//! 6 `forward_speed` (float), 7 `strafe_speed` (float).
//! `RayTraceResult`: oneof `hit` { 1 `block` (`BlockHit`), 2 `entity` (`EntityHit`),
//! 3 `miss` (`Miss`) }. `BlockHit`: 1 `hit_location` (`common.v1.Location`),
//! 2 `block_location` (`common.v1.BlockLocation`), 3 `direction` (`Direction`).
//! `EntityHit`: 1 `hit_location`, 2 `entity_id` (`common.v1.EntityId`). `Miss`: empty.
//! `PlayerUseItemMessage`: 1 `packet_info`, 2 `player_info`, 3 `main_hand`.
//! `PlayerUseItemBucketMessage`: 1 `packet_info`, 2 `player_info`, 3 `ray_trace_result`.
//! `PlayerInventoryOpenMessage` / `PlayerInventoryCloseMessage`:
//! 1 `player_info`, 2 `packet_info`.
//! `PlayerAttackMessage`: 1 `packet_info`, 2 `target_info`, 3 `attacker_info`,
//! 4 `distance` (double).
//! `PlayerChatOpenMessage` / `PlayerChatCloseMessage`: 1 `player_info`, 2 `packet_info`.

use serde::{Deserialize, Serialize};

use super::common::{
    decode_entity_id, decode_location, decode_player_location, decode_timestamp, decode_uuid,
    encode_entity_id, encode_location, encode_player_location, encode_timestamp, encode_uuid,
    EntityId, Location, PlayerLocation, Timestamp, Uuid,
};
use super::wire::{guard_len, put_double, read_message};
use super::{
    expect_wire, put_bool, put_float, put_int32, put_message, ApolloError, BlockLocation, Reader,
};

pub const PACKET_INFO_TYPE: &str = "lunarclient.apollo.packetenrichment.v1.PacketInfo";
pub const PLAYER_USE_ITEM_TYPE: &str =
    "lunarclient.apollo.packetenrichment.v1.PlayerUseItemMessage";
pub const PLAYER_USE_ITEM_BUCKET_TYPE: &str =
    "lunarclient.apollo.packetenrichment.v1.PlayerUseItemBucketMessage";
pub const RAY_TRACE_RESULT_TYPE: &str =
    "lunarclient.apollo.packetenrichment.v1.RayTraceResult";
pub const BLOCK_HIT_TYPE: &str = "lunarclient.apollo.packetenrichment.v1.BlockHit";
pub const ENTITY_HIT_TYPE: &str = "lunarclient.apollo.packetenrichment.v1.EntityHit";
pub const MISS_TYPE: &str = "lunarclient.apollo.packetenrichment.v1.Miss";
pub const PLAYER_INFO_TYPE: &str = "lunarclient.apollo.packetenrichment.v1.PlayerInfo";
pub const PLAYER_INVENTORY_OPEN_TYPE: &str =
    "lunarclient.apollo.packetenrichment.v1.PlayerInventoryOpenMessage";
pub const PLAYER_INVENTORY_CLOSE_TYPE: &str =
    "lunarclient.apollo.packetenrichment.v1.PlayerInventoryCloseMessage";
pub const PLAYER_ATTACK_TYPE: &str =
    "lunarclient.apollo.packetenrichment.v1.PlayerAttackMessage";
pub const PLAYER_CHAT_OPEN_TYPE: &str =
    "lunarclient.apollo.packetenrichment.v1.PlayerChatOpenMessage";
pub const PLAYER_CHAT_CLOSE_TYPE: &str =
    "lunarclient.apollo.packetenrichment.v1.PlayerChatCloseMessage";

/// `lunarclient.apollo.packetenrichment.v1.Direction` numeric values (Mojang's direction
/// order, shifted by one for `DIRECTION_UNSPECIFIED`).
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

/// `lunarclient.apollo.packetenrichment.v1.PacketInfo`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct PacketInfo {
    pub instantiation_time: Option<Timestamp>,
}

pub fn decode_packet_info(bytes: &[u8]) -> Result<PacketInfo, ApolloError> {
    guard_len(bytes)?;
    let mut out = PacketInfo::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                let body = read_message(&mut r, field, wire)?;
                out.instantiation_time = Some(decode_timestamp(body)?);
            }
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_packet_info(msg: &PacketInfo) -> Vec<u8> {
    let mut out = Vec::new();
    if let Some(timestamp) = &msg.instantiation_time {
        put_message(&mut out, 1, &encode_timestamp(timestamp));
    }
    out
}

/// `lunarclient.apollo.packetenrichment.v1.PlayerInfo`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct PlayerInfo {
    pub player_uuid: Option<Uuid>,
    pub location: Option<PlayerLocation>,
    pub sneaking: bool,
    pub sprinting: bool,
    pub jumping: bool,
    pub forward_speed: f32,
    pub strafe_speed: f32,
}

pub fn decode_player_info(bytes: &[u8]) -> Result<PlayerInfo, ApolloError> {
    guard_len(bytes)?;
    let mut out = PlayerInfo::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                let body = read_message(&mut r, field, wire)?;
                out.player_uuid = Some(decode_uuid(body)?);
            }
            2 => {
                let body = read_message(&mut r, field, wire)?;
                out.location = Some(decode_player_location(body)?);
            }
            3 => {
                expect_wire(field, wire, 0)?;
                out.sneaking = r.varint()? != 0;
            }
            4 => {
                expect_wire(field, wire, 0)?;
                out.sprinting = r.varint()? != 0;
            }
            5 => {
                expect_wire(field, wire, 0)?;
                out.jumping = r.varint()? != 0;
            }
            6 => {
                expect_wire(field, wire, 5)?;
                out.forward_speed = r.float()?;
            }
            7 => {
                expect_wire(field, wire, 5)?;
                out.strafe_speed = r.float()?;
            }
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_player_info(msg: &PlayerInfo) -> Vec<u8> {
    let mut out = Vec::new();
    if let Some(uuid) = &msg.player_uuid {
        put_message(&mut out, 1, &encode_uuid(uuid));
    }
    if let Some(location) = &msg.location {
        put_message(&mut out, 2, &encode_player_location(location));
    }
    put_bool(&mut out, 3, msg.sneaking);
    put_bool(&mut out, 4, msg.sprinting);
    put_bool(&mut out, 5, msg.jumping);
    put_float(&mut out, 6, msg.forward_speed);
    put_float(&mut out, 7, msg.strafe_speed);
    out
}

/// `lunarclient.apollo.packetenrichment.v1.BlockHit`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct BlockHit {
    pub hit_location: Option<Location>,
    pub block_location: Option<BlockLocation>,
    pub direction: i32,
}

pub fn decode_block_hit(bytes: &[u8]) -> Result<BlockHit, ApolloError> {
    guard_len(bytes)?;
    let mut out = BlockHit::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                let body = read_message(&mut r, field, wire)?;
                out.hit_location = Some(decode_location(body)?);
            }
            2 => {
                let body = read_message(&mut r, field, wire)?;
                out.block_location = Some(super::decode_block_location(body)?);
            }
            3 => {
                expect_wire(field, wire, 0)?;
                out.direction = r.int32()?;
            }
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_block_hit(msg: &BlockHit) -> Vec<u8> {
    let mut out = Vec::new();
    if let Some(location) = &msg.hit_location {
        put_message(&mut out, 1, &encode_location(location));
    }
    if let Some(location) = &msg.block_location {
        put_message(&mut out, 2, &super::encode_block_location(location));
    }
    if msg.direction != 0 {
        put_int32(&mut out, 3, msg.direction);
    }
    out
}

/// `lunarclient.apollo.packetenrichment.v1.EntityHit`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct EntityHit {
    pub hit_location: Option<Location>,
    pub entity_id: Option<EntityId>,
}

pub fn decode_entity_hit(bytes: &[u8]) -> Result<EntityHit, ApolloError> {
    guard_len(bytes)?;
    let mut out = EntityHit::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                let body = read_message(&mut r, field, wire)?;
                out.hit_location = Some(decode_location(body)?);
            }
            2 => {
                let body = read_message(&mut r, field, wire)?;
                out.entity_id = Some(decode_entity_id(body)?);
            }
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_entity_hit(msg: &EntityHit) -> Vec<u8> {
    let mut out = Vec::new();
    if let Some(location) = &msg.hit_location {
        put_message(&mut out, 1, &encode_location(location));
    }
    if let Some(entity) = &msg.entity_id {
        put_message(&mut out, 2, &encode_entity_id(entity));
    }
    out
}

/// `lunarclient.apollo.packetenrichment.v1.RayTraceResult.hit` oneof member.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RayTraceHit {
    Block(BlockHit),
    Entity(EntityHit),
    Miss,
}

/// `lunarclient.apollo.packetenrichment.v1.RayTraceResult`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct RayTraceResult {
    pub hit: Option<RayTraceHit>,
}

pub fn decode_ray_trace_result(bytes: &[u8]) -> Result<RayTraceResult, ApolloError> {
    guard_len(bytes)?;
    let mut out = RayTraceResult::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                let body = read_message(&mut r, field, wire)?;
                out.hit = Some(RayTraceHit::Block(decode_block_hit(body)?));
            }
            2 => {
                let body = read_message(&mut r, field, wire)?;
                out.hit = Some(RayTraceHit::Entity(decode_entity_hit(body)?));
            }
            3 => {
                let _ = read_message(&mut r, field, wire)?;
                out.hit = Some(RayTraceHit::Miss);
            }
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_ray_trace_result(msg: &RayTraceResult) -> Vec<u8> {
    let mut out = Vec::new();
    match &msg.hit {
        Some(RayTraceHit::Block(hit)) => put_message(&mut out, 1, &encode_block_hit(hit)),
        Some(RayTraceHit::Entity(hit)) => put_message(&mut out, 2, &encode_entity_hit(hit)),
        Some(RayTraceHit::Miss) => put_message(&mut out, 3, &[]),
        None => {}
    }
    out
}

/// `lunarclient.apollo.packetenrichment.v1.PlayerUseItemMessage`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct PlayerUseItem {
    pub packet_info: Option<PacketInfo>,
    pub player_info: Option<PlayerInfo>,
    pub main_hand: bool,
}

pub fn decode_player_use_item(bytes: &[u8]) -> Result<PlayerUseItem, ApolloError> {
    guard_len(bytes)?;
    let mut out = PlayerUseItem::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                let body = read_message(&mut r, field, wire)?;
                out.packet_info = Some(decode_packet_info(body)?);
            }
            2 => {
                let body = read_message(&mut r, field, wire)?;
                out.player_info = Some(decode_player_info(body)?);
            }
            3 => {
                expect_wire(field, wire, 0)?;
                out.main_hand = r.varint()? != 0;
            }
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_player_use_item(msg: &PlayerUseItem) -> Vec<u8> {
    let mut out = Vec::new();
    if let Some(info) = &msg.packet_info {
        put_message(&mut out, 1, &encode_packet_info(info));
    }
    if let Some(info) = &msg.player_info {
        put_message(&mut out, 2, &encode_player_info(info));
    }
    put_bool(&mut out, 3, msg.main_hand);
    out
}

/// `lunarclient.apollo.packetenrichment.v1.PlayerUseItemBucketMessage`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct PlayerUseItemBucket {
    pub packet_info: Option<PacketInfo>,
    pub player_info: Option<PlayerInfo>,
    pub ray_trace_result: Option<RayTraceResult>,
}

pub fn decode_player_use_item_bucket(bytes: &[u8]) -> Result<PlayerUseItemBucket, ApolloError> {
    guard_len(bytes)?;
    let mut out = PlayerUseItemBucket::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                let body = read_message(&mut r, field, wire)?;
                out.packet_info = Some(decode_packet_info(body)?);
            }
            2 => {
                let body = read_message(&mut r, field, wire)?;
                out.player_info = Some(decode_player_info(body)?);
            }
            3 => {
                let body = read_message(&mut r, field, wire)?;
                out.ray_trace_result = Some(decode_ray_trace_result(body)?);
            }
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_player_use_item_bucket(msg: &PlayerUseItemBucket) -> Vec<u8> {
    let mut out = Vec::new();
    if let Some(info) = &msg.packet_info {
        put_message(&mut out, 1, &encode_packet_info(info));
    }
    if let Some(info) = &msg.player_info {
        put_message(&mut out, 2, &encode_player_info(info));
    }
    if let Some(result) = &msg.ray_trace_result {
        put_message(&mut out, 3, &encode_ray_trace_result(result));
    }
    out
}

macro_rules! player_packet_pair {
    ($open:ident, $decode_open:ident, $encode_open:ident, $close:ident, $decode_close:ident, $encode_close:ident) => {
        /// `lunarclient.apollo.packetenrichment.v1` open message:
        /// 1 `player_info`, 2 `packet_info`.
        #[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
        #[serde(default, rename_all = "camelCase")]
        pub struct $open {
            pub player_info: Option<PlayerInfo>,
            pub packet_info: Option<PacketInfo>,
        }

        pub fn $decode_open(bytes: &[u8]) -> Result<$open, ApolloError> {
            guard_len(bytes)?;
            let mut out = $open::default();
            let mut r = Reader::new(bytes);
            while let Some((field, wire)) = r.tag()? {
                match field {
                    1 => {
                        let body = read_message(&mut r, field, wire)?;
                        out.player_info = Some(decode_player_info(body)?);
                    }
                    2 => {
                        let body = read_message(&mut r, field, wire)?;
                        out.packet_info = Some(decode_packet_info(body)?);
                    }
                    _ => r.skip(wire)?,
                }
            }
            Ok(out)
        }

        pub fn $encode_open(msg: &$open) -> Vec<u8> {
            let mut out = Vec::new();
            if let Some(info) = &msg.player_info {
                put_message(&mut out, 1, &encode_player_info(info));
            }
            if let Some(info) = &msg.packet_info {
                put_message(&mut out, 2, &encode_packet_info(info));
            }
            out
        }

        /// `lunarclient.apollo.packetenrichment.v1` close message:
        /// 1 `player_info`, 2 `packet_info`.
        #[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
        #[serde(default, rename_all = "camelCase")]
        pub struct $close {
            pub player_info: Option<PlayerInfo>,
            pub packet_info: Option<PacketInfo>,
        }

        pub fn $decode_close(bytes: &[u8]) -> Result<$close, ApolloError> {
            guard_len(bytes)?;
            let mut out = $close::default();
            let mut r = Reader::new(bytes);
            while let Some((field, wire)) = r.tag()? {
                match field {
                    1 => {
                        let body = read_message(&mut r, field, wire)?;
                        out.player_info = Some(decode_player_info(body)?);
                    }
                    2 => {
                        let body = read_message(&mut r, field, wire)?;
                        out.packet_info = Some(decode_packet_info(body)?);
                    }
                    _ => r.skip(wire)?,
                }
            }
            Ok(out)
        }

        pub fn $encode_close(msg: &$close) -> Vec<u8> {
            let mut out = Vec::new();
            if let Some(info) = &msg.player_info {
                put_message(&mut out, 1, &encode_player_info(info));
            }
            if let Some(info) = &msg.packet_info {
                put_message(&mut out, 2, &encode_packet_info(info));
            }
            out
        }
    };
}

player_packet_pair!(
    PlayerInventoryOpen,
    decode_player_inventory_open,
    encode_player_inventory_open,
    PlayerInventoryClose,
    decode_player_inventory_close,
    encode_player_inventory_close
);
player_packet_pair!(
    PlayerChatOpen,
    decode_player_chat_open,
    encode_player_chat_open,
    PlayerChatClose,
    decode_player_chat_close,
    encode_player_chat_close
);

/// `lunarclient.apollo.packetenrichment.v1.PlayerAttackMessage`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct PlayerAttack {
    pub packet_info: Option<PacketInfo>,
    pub target_info: Option<PlayerInfo>,
    pub attacker_info: Option<PlayerInfo>,
    pub distance: f64,
}

pub fn decode_player_attack(bytes: &[u8]) -> Result<PlayerAttack, ApolloError> {
    guard_len(bytes)?;
    let mut out = PlayerAttack::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                let body = read_message(&mut r, field, wire)?;
                out.packet_info = Some(decode_packet_info(body)?);
            }
            2 => {
                let body = read_message(&mut r, field, wire)?;
                out.target_info = Some(decode_player_info(body)?);
            }
            3 => {
                let body = read_message(&mut r, field, wire)?;
                out.attacker_info = Some(decode_player_info(body)?);
            }
            4 => {
                expect_wire(field, wire, 1)?;
                out.distance = r.double()?;
            }
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_player_attack(msg: &PlayerAttack) -> Vec<u8> {
    let mut out = Vec::new();
    if let Some(info) = &msg.packet_info {
        put_message(&mut out, 1, &encode_packet_info(info));
    }
    if let Some(info) = &msg.target_info {
        put_message(&mut out, 2, &encode_player_info(info));
    }
    if let Some(info) = &msg.attacker_info {
        put_message(&mut out, 3, &encode_player_info(info));
    }
    put_double(&mut out, 4, msg.distance);
    out
}

/// Decoded `lunarclient.apollo.packetenrichment.v1` message.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PacketEnrichmentMessage {
    PacketInfo(PacketInfo),
    PlayerUseItem(PlayerUseItem),
    PlayerUseItemBucket(PlayerUseItemBucket),
    RayTraceResult(RayTraceResult),
    BlockHit(BlockHit),
    EntityHit(EntityHit),
    Miss,
    PlayerInfo(PlayerInfo),
    PlayerInventoryOpen(PlayerInventoryOpen),
    PlayerInventoryClose(PlayerInventoryClose),
    PlayerAttack(PlayerAttack),
    PlayerChatOpen(PlayerChatOpen),
    PlayerChatClose(PlayerChatClose),
}

pub fn type_name(msg: &PacketEnrichmentMessage) -> &'static str {
    match msg {
        PacketEnrichmentMessage::PacketInfo(_) => PACKET_INFO_TYPE,
        PacketEnrichmentMessage::PlayerUseItem(_) => PLAYER_USE_ITEM_TYPE,
        PacketEnrichmentMessage::PlayerUseItemBucket(_) => PLAYER_USE_ITEM_BUCKET_TYPE,
        PacketEnrichmentMessage::RayTraceResult(_) => RAY_TRACE_RESULT_TYPE,
        PacketEnrichmentMessage::BlockHit(_) => BLOCK_HIT_TYPE,
        PacketEnrichmentMessage::EntityHit(_) => ENTITY_HIT_TYPE,
        PacketEnrichmentMessage::Miss => MISS_TYPE,
        PacketEnrichmentMessage::PlayerInfo(_) => PLAYER_INFO_TYPE,
        PacketEnrichmentMessage::PlayerInventoryOpen(_) => PLAYER_INVENTORY_OPEN_TYPE,
        PacketEnrichmentMessage::PlayerInventoryClose(_) => PLAYER_INVENTORY_CLOSE_TYPE,
        PacketEnrichmentMessage::PlayerAttack(_) => PLAYER_ATTACK_TYPE,
        PacketEnrichmentMessage::PlayerChatOpen(_) => PLAYER_CHAT_OPEN_TYPE,
        PacketEnrichmentMessage::PlayerChatClose(_) => PLAYER_CHAT_CLOSE_TYPE,
    }
}

pub fn summary(msg: &PacketEnrichmentMessage) -> String {
    match msg {
        PacketEnrichmentMessage::PacketInfo(m) => format!(
            "packetenrichment packet info time={:?}",
            m.instantiation_time
        ),
        PacketEnrichmentMessage::PlayerUseItem(m) => {
            format!("packetenrichment use item main_hand={}", m.main_hand)
        }
        PacketEnrichmentMessage::PlayerUseItemBucket(m) => format!(
            "packetenrichment use bucket ray_trace={}",
            m.ray_trace_result.is_some()
        ),
        PacketEnrichmentMessage::RayTraceResult(m) => {
            format!("packetenrichment ray trace hit={}", m.hit.is_some())
        }
        PacketEnrichmentMessage::BlockHit(m) => {
            format!("packetenrichment block hit direction={}", m.direction)
        }
        PacketEnrichmentMessage::EntityHit(m) => format!(
            "packetenrichment entity hit id={}",
            m.entity_id.as_ref().map(|e| e.entity_id).unwrap_or(0)
        ),
        PacketEnrichmentMessage::Miss => "packetenrichment miss".to_string(),
        PacketEnrichmentMessage::PlayerInfo(m) => format!(
            "packetenrichment player info uuid={} sneaking={} sprinting={}",
            m.player_uuid.map(|u| u.to_u128()).unwrap_or(0),
            m.sneaking,
            m.sprinting
        ),
        PacketEnrichmentMessage::PlayerInventoryOpen(m) => format!(
            "packetenrichment inventory open player={}",
            m.player_info.is_some()
        ),
        PacketEnrichmentMessage::PlayerInventoryClose(m) => format!(
            "packetenrichment inventory close player={}",
            m.player_info.is_some()
        ),
        PacketEnrichmentMessage::PlayerAttack(m) => {
            format!("packetenrichment attack distance={}", m.distance)
        }
        PacketEnrichmentMessage::PlayerChatOpen(m) => {
            format!("packetenrichment chat open player={}", m.player_info.is_some())
        }
        PacketEnrichmentMessage::PlayerChatClose(m) => {
            format!("packetenrichment chat close player={}", m.player_info.is_some())
        }
    }
}

pub fn decode_body(name: &str, body: &[u8]) -> Result<Option<PacketEnrichmentMessage>, ApolloError> {
    let msg = match name {
        PACKET_INFO_TYPE => PacketEnrichmentMessage::PacketInfo(decode_packet_info(body)?),
        PLAYER_USE_ITEM_TYPE => PacketEnrichmentMessage::PlayerUseItem(decode_player_use_item(body)?),
        PLAYER_USE_ITEM_BUCKET_TYPE => {
            PacketEnrichmentMessage::PlayerUseItemBucket(decode_player_use_item_bucket(body)?)
        }
        RAY_TRACE_RESULT_TYPE => {
            PacketEnrichmentMessage::RayTraceResult(decode_ray_trace_result(body)?)
        }
        BLOCK_HIT_TYPE => PacketEnrichmentMessage::BlockHit(decode_block_hit(body)?),
        ENTITY_HIT_TYPE => PacketEnrichmentMessage::EntityHit(decode_entity_hit(body)?),
        MISS_TYPE => {
            guard_len(body)?;
            super::validate_empty_message(body)?;
            PacketEnrichmentMessage::Miss
        }
        PLAYER_INFO_TYPE => PacketEnrichmentMessage::PlayerInfo(decode_player_info(body)?),
        PLAYER_INVENTORY_OPEN_TYPE => {
            PacketEnrichmentMessage::PlayerInventoryOpen(decode_player_inventory_open(body)?)
        }
        PLAYER_INVENTORY_CLOSE_TYPE => {
            PacketEnrichmentMessage::PlayerInventoryClose(decode_player_inventory_close(body)?)
        }
        PLAYER_ATTACK_TYPE => PacketEnrichmentMessage::PlayerAttack(decode_player_attack(body)?),
        PLAYER_CHAT_OPEN_TYPE => {
            PacketEnrichmentMessage::PlayerChatOpen(decode_player_chat_open(body)?)
        }
        PLAYER_CHAT_CLOSE_TYPE => {
            PacketEnrichmentMessage::PlayerChatClose(decode_player_chat_close(body)?)
        }
        _ => return Ok(None),
    };
    Ok(Some(msg))
}

pub fn encode_body(msg: &PacketEnrichmentMessage) -> (&'static str, Vec<u8>) {
    match msg {
        PacketEnrichmentMessage::PacketInfo(m) => (PACKET_INFO_TYPE, encode_packet_info(m)),
        PacketEnrichmentMessage::PlayerUseItem(m) => (PLAYER_USE_ITEM_TYPE, encode_player_use_item(m)),
        PacketEnrichmentMessage::PlayerUseItemBucket(m) => (PLAYER_USE_ITEM_BUCKET_TYPE, encode_player_use_item_bucket(m)),
        PacketEnrichmentMessage::RayTraceResult(m) => (RAY_TRACE_RESULT_TYPE, encode_ray_trace_result(m)),
        PacketEnrichmentMessage::BlockHit(m) => (BLOCK_HIT_TYPE, encode_block_hit(m)),
        PacketEnrichmentMessage::EntityHit(m) => (ENTITY_HIT_TYPE, encode_entity_hit(m)),
        PacketEnrichmentMessage::Miss => (MISS_TYPE, Vec::new()),
        PacketEnrichmentMessage::PlayerInfo(m) => (PLAYER_INFO_TYPE, encode_player_info(m)),
        PacketEnrichmentMessage::PlayerInventoryOpen(m) => (PLAYER_INVENTORY_OPEN_TYPE, encode_player_inventory_open(m)),
        PacketEnrichmentMessage::PlayerInventoryClose(m) => (PLAYER_INVENTORY_CLOSE_TYPE, encode_player_inventory_close(m)),
        PacketEnrichmentMessage::PlayerAttack(m) => (PLAYER_ATTACK_TYPE, encode_player_attack(m)),
        PacketEnrichmentMessage::PlayerChatOpen(m) => (PLAYER_CHAT_OPEN_TYPE, encode_player_chat_open(m)),
        PacketEnrichmentMessage::PlayerChatClose(m) => (PLAYER_CHAT_CLOSE_TYPE, encode_player_chat_close(m)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_player() -> PlayerInfo {
        PlayerInfo {
            player_uuid: Some(Uuid { high64: 1, low64: 2 }),
            location: Some(PlayerLocation {
                location: Some(Location {
                    world: "world".to_string(),
                    x: 1.0,
                    y: 2.0,
                    z: 3.0,
                }),
                yaw: 90.0,
                pitch: -10.0,
            }),
            sneaking: true,
            sprinting: true,
            jumping: false,
            forward_speed: 0.5,
            strafe_speed: -0.25,
        }
    }

    #[test]
    fn packetenrichment_messages_round_trip() {
        let player = sample_player();
        let bytes = encode_player_info(&player);
        assert_eq!(decode_player_info(&bytes).unwrap(), player);
        assert_eq!(encode_player_info(&decode_player_info(&bytes).unwrap()), bytes);

        let bucket = PlayerUseItemBucket {
            packet_info: Some(PacketInfo {
                instantiation_time: Some(Timestamp {
                    seconds: 1_700_000_000,
                    nanos: 5,
                }),
            }),
            player_info: Some(player.clone()),
            ray_trace_result: Some(RayTraceResult {
                hit: Some(RayTraceHit::Block(BlockHit {
                    hit_location: Some(Location::default()),
                    block_location: Some(BlockLocation {
                        world: "world".to_string(),
                        x: -1,
                        y: 2,
                        z: -3,
                    }),
                    direction: Direction::West as i32,
                })),
            }),
        };
        let bytes = encode_player_use_item_bucket(&bucket);
        assert_eq!(decode_player_use_item_bucket(&bytes).unwrap(), bucket);

        let attack = PlayerAttack {
            packet_info: Some(PacketInfo::default()),
            target_info: Some(player.clone()),
            attacker_info: Some(player),
            distance: 2.5,
        };
        let bytes = encode_player_attack(&attack);
        assert_eq!(decode_player_attack(&bytes).unwrap(), attack);
        assert_eq!(
            decode_body(PLAYER_ATTACK_TYPE, &bytes).unwrap(),
            Some(PacketEnrichmentMessage::PlayerAttack(attack))
        );

        for message in [
            PacketEnrichmentMessage::Miss,
            PacketEnrichmentMessage::EntityHit(EntityHit {
                hit_location: None,
                entity_id: Some(EntityId { entity_id: 9, entity_uuid: None }),
            }),
            PacketEnrichmentMessage::PlayerChatOpen(PlayerChatOpen {
                player_info: Some(sample_player()),
                packet_info: None,
            }),
            PacketEnrichmentMessage::RayTraceResult(RayTraceResult {
                hit: Some(RayTraceHit::Miss),
            }),
        ] {
            let (name, bytes) = encode_body(&message);
            assert_eq!(decode_body(name, &bytes).unwrap(), Some(message));
        }
    }

    #[test]
    fn packetenrichment_matches_golden_bytes() {
        let info = PacketInfo {
            instantiation_time: Some(Timestamp::from_seconds(1)),
        };
        assert_eq!(encode_packet_info(&info), vec![0x0a, 0x02, 0x08, 0x01]);
        let player = PlayerInfo {
            sneaking: true,
            ..Default::default()
        };
        assert_eq!(encode_player_info(&player), vec![0x18, 0x01]);
        // Miss keeps oneof presence as an empty message.
        let result = RayTraceResult {
            hit: Some(RayTraceHit::Miss),
        };
        assert_eq!(encode_ray_trace_result(&result), vec![0x1a, 0x00]);
        assert_eq!(decode_ray_trace_result(&[0x1a, 0x00]).unwrap(), result);
        // Last oneof member wins.
        let mut body = Vec::new();
        put_message(&mut body, 1, &encode_block_hit(&BlockHit::default()));
        put_message(&mut body, 3, &[]);
        assert_eq!(
            decode_ray_trace_result(&body).unwrap().hit,
            Some(RayTraceHit::Miss)
        );
    }

    #[test]
    fn packetenrichment_empty_message_uses_defaults() {
        assert_eq!(decode_player_info(&[]).unwrap(), PlayerInfo::default());
        assert_eq!(decode_packet_info(&[]).unwrap(), PacketInfo::default());
        assert_eq!(decode_ray_trace_result(&[]).unwrap(), RayTraceResult::default());
        assert!(encode_player_attack(&PlayerAttack::default()).is_empty());
        assert_eq!(decode_block_hit(&[]).unwrap(), BlockHit::default());
        assert_eq!(decode_body(MISS_TYPE, &[]).unwrap(), Some(PacketEnrichmentMessage::Miss));
    }

    #[test]
    fn packetenrichment_rejects_malformed_input() {
        assert_eq!(
            decode_player_info(&[0x08, 0x01]),
            Err(ApolloError::WrongWireType { field: 1, expected: 2, got: 0 })
        );
        assert_eq!(decode_player_info(&[0x32, 0x00]), Err(ApolloError::WrongWireType { field: 6, expected: 5, got: 2 }));
        assert_eq!(decode_player_attack(&[0x21, 0x00]), Err(ApolloError::Truncated));
        assert_eq!(
            decode_block_hit(&[0x0a, 0x01, 0x08]),
            Err(ApolloError::WrongWireType { field: 1, expected: 2, got: 0 })
        );
        assert_eq!(decode_body(MISS_TYPE, &[0x08]), Err(ApolloError::Truncated));
    }
}
