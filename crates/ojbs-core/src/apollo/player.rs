//! `lunarclient.apollo.player.v1` — player world updates (S→C) and the client handshake (C→S).
//!
//! `UpdatePlayerWorldMessage`: 1 `string world`.
//! `PlayerHandshakeMessage`: 1 `MinecraftVersion minecraft_version` (`{ 1 string enum }`),
//! 2 `LunarClientVersion lunar_client_version` (`{ 1 git_branch, 2 git_commit, 3 semver }`),
//! 3 `repeated ModMessage installed_mods` (deprecated), 4 `EmbeddedCheckoutSupport
//! embedded_checkout_support` (enum), 5 `map<string, google.protobuf.Value> mod_status`
//! (deprecated).
//!
//! 1.8.9 clients send `minecraft_version.enum = "v1_8"` (Moonlight `ApolloHandler.java:79`, and Lunar's own log prints `v1_8 (parsed from 1.8.9)`; no `v1_8_9` literal exists in `lunar.jar`); see [`PlayerHandshake::for_1_8_9`]
//! and [`encode_player_handshake_1_8_9`].

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::common::{put_string_value_map, read_string_value_map_field, Value};
use super::wire::{check_capacity, guard_len};
use super::{expect_wire, put_int32, put_message, put_string, ApolloError, Reader};

pub const UPDATE_PLAYER_WORLD_TYPE: &str =
    "lunarclient.apollo.player.v1.UpdatePlayerWorldMessage";
pub const PLAYER_HANDSHAKE_TYPE: &str = "lunarclient.apollo.player.v1.PlayerHandshakeMessage";

/// `MinecraftVersion.enum` value for Minecraft 1.8.9.
pub const MINECRAFT_VERSION_1_8_9: &str = "v1_8";
/// Alias with the honest name for the wire value.
pub const MINECRAFT_VERSION_1_8: &str = MINECRAFT_VERSION_1_8_9;

/// `lunarclient.apollo.common.v1.MinecraftVersion`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct MinecraftVersion {
    #[serde(rename = "enum")]
    pub r#enum: String,
}

impl MinecraftVersion {
    pub fn v1_8_9() -> Self {
        Self {
            r#enum: MINECRAFT_VERSION_1_8_9.to_string(),
        }
    }
}

pub fn decode_minecraft_version(bytes: &[u8]) -> Result<MinecraftVersion, ApolloError> {
    guard_len(bytes)?;
    let mut out = MinecraftVersion::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                expect_wire(field, wire, 2)?;
                out.r#enum = r.string()?;
            }
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_minecraft_version(msg: &MinecraftVersion) -> Vec<u8> {
    let mut out = Vec::new();
    put_string(&mut out, 1, &msg.r#enum);
    out
}

/// `lunarclient.apollo.common.v1.LunarClientVersion`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct LunarClientVersion {
    pub git_branch: String,
    pub git_commit: String,
    pub semver: String,
}

impl LunarClientVersion {
    pub fn new(semver: &str) -> Self {
        Self {
            git_branch: String::new(),
            git_commit: String::new(),
            semver: semver.to_string(),
        }
    }
}

pub fn decode_lunar_client_version(bytes: &[u8]) -> Result<LunarClientVersion, ApolloError> {
    guard_len(bytes)?;
    let mut out = LunarClientVersion::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                expect_wire(field, wire, 2)?;
                out.git_branch = r.string()?;
            }
            2 => {
                expect_wire(field, wire, 2)?;
                out.git_commit = r.string()?;
            }
            3 => {
                expect_wire(field, wire, 2)?;
                out.semver = r.string()?;
            }
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_lunar_client_version(msg: &LunarClientVersion) -> Vec<u8> {
    let mut out = Vec::new();
    put_string(&mut out, 1, &msg.git_branch);
    put_string(&mut out, 2, &msg.git_commit);
    put_string(&mut out, 3, &msg.semver);
    out
}

/// `ModMessage.Type` numeric values (deprecated in the schema, kept for handshake parity).
#[repr(i32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ModType {
    Unspecified = 0,
    FabricInternal = 1,
    FabricExternal = 2,
    ForgeInternal = 3,
    ForgeExternal = 4,
}

/// `EmbeddedCheckoutSupport` numeric values. `PlayerHandshake.embedded_checkout_support`
/// stores the raw `i32` so unknown enum values survive a round trip.
#[repr(i32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EmbeddedCheckoutSupport {
    Unspecified = 0,
    Overlay = 1,
    Window = 2,
}

/// `lunarclient.apollo.player.v1.ModMessage` (deprecated).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ModMessage {
    pub id: String,
    pub name: String,
    pub version: String,
    #[serde(rename = "type")]
    pub r#type: i32,
}

pub fn decode_mod_message(bytes: &[u8]) -> Result<ModMessage, ApolloError> {
    guard_len(bytes)?;
    let mut out = ModMessage::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                expect_wire(field, wire, 2)?;
                out.id = r.string()?;
            }
            2 => {
                expect_wire(field, wire, 2)?;
                out.name = r.string()?;
            }
            3 => {
                expect_wire(field, wire, 2)?;
                out.version = r.string()?;
            }
            4 => {
                expect_wire(field, wire, 0)?;
                out.r#type = r.int32()?;
            }
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_mod_message(msg: &ModMessage) -> Vec<u8> {
    let mut out = Vec::new();
    put_string(&mut out, 1, &msg.id);
    put_string(&mut out, 2, &msg.name);
    put_string(&mut out, 3, &msg.version);
    if msg.r#type != 0 {
        put_int32(&mut out, 4, msg.r#type);
    }
    out
}

/// `lunarclient.apollo.player.v1.PlayerHandshakeMessage` (client → server).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct PlayerHandshake {
    pub minecraft_version: Option<MinecraftVersion>,
    pub lunar_client_version: Option<LunarClientVersion>,
    pub installed_mods: Vec<ModMessage>,
    pub embedded_checkout_support: i32,
    pub mod_status: BTreeMap<String, Value>,
}

impl PlayerHandshake {
    /// Handshake for Minecraft 1.8.9 with no installed mods and no deprecated mod status.
    pub fn for_1_8_9(
        lunar_client_version: LunarClientVersion,
        embedded_checkout_support: i32,
    ) -> Self {
        Self {
            minecraft_version: Some(MinecraftVersion::v1_8_9()),
            lunar_client_version: Some(lunar_client_version),
            installed_mods: Vec::new(),
            embedded_checkout_support,
            mod_status: BTreeMap::new(),
        }
    }
}

pub fn decode_player_handshake(bytes: &[u8]) -> Result<PlayerHandshake, ApolloError> {
    guard_len(bytes)?;
    let mut out = PlayerHandshake::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                expect_wire(field, wire, 2)?;
                let body = r.bytes()?;
                out.minecraft_version = Some(decode_minecraft_version(body)?);
            }
            2 => {
                expect_wire(field, wire, 2)?;
                let body = r.bytes()?;
                out.lunar_client_version = Some(decode_lunar_client_version(body)?);
            }
            3 => {
                expect_wire(field, wire, 2)?;
                let body = r.bytes()?;
                check_capacity(out.installed_mods.len(), 1)?;
                out.installed_mods.push(decode_mod_message(body)?);
            }
            4 => {
                expect_wire(field, wire, 0)?;
                out.embedded_checkout_support = r.int32()?;
            }
            5 => read_string_value_map_field(&mut r, field, wire, &mut out.mod_status)?,
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_player_handshake(msg: &PlayerHandshake) -> Vec<u8> {
    let mut out = Vec::new();
    if let Some(version) = &msg.minecraft_version {
        put_message(&mut out, 1, &encode_minecraft_version(version));
    }
    if let Some(version) = &msg.lunar_client_version {
        put_message(&mut out, 2, &encode_lunar_client_version(version));
    }
    for installed in &msg.installed_mods {
        put_message(&mut out, 3, &encode_mod_message(installed));
    }
    if msg.embedded_checkout_support != 0 {
        put_int32(&mut out, 4, msg.embedded_checkout_support);
    }
    put_string_value_map(&mut out, 5, &msg.mod_status);
    out
}

/// Build the full `Any` plugin payload for a 1.8.9 client handshake with no installed mods.
pub fn encode_player_handshake_1_8_9(
    lunar_client_version: &LunarClientVersion,
    embedded_checkout_support: i32,
) -> Vec<u8> {
    let msg = PlayerHandshake::for_1_8_9(lunar_client_version.clone(), embedded_checkout_support);
    super::encode_any_envelope(PLAYER_HANDSHAKE_TYPE, &encode_player_handshake(&msg))
}

/// `lunarclient.apollo.player.v1.UpdatePlayerWorldMessage` (server → client).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct UpdatePlayerWorld {
    pub world: String,
}

pub fn decode_update_player_world(bytes: &[u8]) -> Result<UpdatePlayerWorld, ApolloError> {
    guard_len(bytes)?;
    let mut out = UpdatePlayerWorld::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                expect_wire(field, wire, 2)?;
                out.world = r.string()?;
            }
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_update_player_world(msg: &UpdatePlayerWorld) -> Vec<u8> {
    let mut out = Vec::new();
    put_string(&mut out, 1, &msg.world);
    out
}
