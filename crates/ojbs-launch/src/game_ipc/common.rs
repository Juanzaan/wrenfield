//! `lunarclient.common.v1` value types embedded by the GameIPC messages.
//!
//! Only the types the `gameipc/*` schemas reference are modelled: identities
//! (`Uuid`, `UuidAndUsername`), modpacks, Minecraft versions, colours, the
//! `Location` / `InboundLocation` oneofs and `google.protobuf.Duration`.
//! Field numbers come from the harvested protos in
//! `research/data/lunar-protocol-protos/proto/extracted/`.

use super::wire::{expect_wire, message, GameIpcMessage, Reader, WireError, Writer};

/// `lunarclient.common.v1.MinecraftVersion.MinecraftVersionType` values.
#[repr(i32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MinecraftVersionType {
    Unspecified = 0,
    Release = 1,
    Snapshot = 2,
    OldBeta = 3,
    OldAlpha = 4,
}

impl MinecraftVersionType {
    pub const fn as_i32(self) -> i32 {
        self as i32
    }

    pub const fn from_i32(value: i32) -> Option<Self> {
        match value {
            0 => Some(Self::Unspecified),
            1 => Some(Self::Release),
            2 => Some(Self::Snapshot),
            3 => Some(Self::OldBeta),
            4 => Some(Self::OldAlpha),
            _ => None,
        }
    }
}

/// `lunarclient.common.v1.InboundRewindWorld.RewindWorldType` values.
#[repr(i32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RewindWorldType {
    Unspecified = 0,
    Project = 1,
    Preview = 2,
}

impl RewindWorldType {
    pub const fn as_i32(self) -> i32 {
        self as i32
    }

    pub const fn from_i32(value: i32) -> Option<Self> {
        match value {
            0 => Some(Self::Unspecified),
            1 => Some(Self::Project),
            2 => Some(Self::Preview),
            _ => None,
        }
    }
}

/// `lunarclient.common.v1.ServerRichStatus.Source` values.
#[repr(i32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RichStatusSource {
    Unspecified = 0,
    Apollo = 1,
    LunarClientParsed = 2,
}

impl RichStatusSource {
    pub const fn as_i32(self) -> i32 {
        self as i32
    }

    pub const fn from_i32(value: i32) -> Option<Self> {
        match value {
            0 => Some(Self::Unspecified),
            1 => Some(Self::Apollo),
            2 => Some(Self::LunarClientParsed),
            _ => None,
        }
    }
}

message! {
    /// `lunarclient.common.v1.Uuid` (two fixed64 halves).
    pub struct Uuid {
        1 => high64: u64 : fixed64,
        2 => low64: u64 : fixed64,
    }
}

message! {
    /// `lunarclient.common.v1.UuidAndUsername`.
    pub struct UuidAndUsername {
        1 => uuid: Option<Uuid> : message,
        2 => username: String : string,
    }
}

message! {
    /// `lunarclient.common.v1.PlayerModpack`.
    pub struct PlayerModpack {
        1 => modrinth_id: String : string,
        2 => name: String : string,
        3 => icon_url: String : string,
        4 => modrinth_version_id: String : string,
        5 => curseforge_id: String : string,
        6 => curseforge_file_id: String : string,
    }
}

message! {
    /// `lunarclient.common.v1.MinecraftVersion`. Proto field 1 is named
    /// `enum`, which is a Rust keyword; it is `enum_name` here.
    pub struct MinecraftVersion {
        1 => enum_name: String : string,
        2 => version_type: i32 : enum_i32,
        3 => id: String : string,
    }
}

message! {
    /// `lunarclient.common.v1.Color`.
    pub struct Color {
        1 => color: i32 : int32,
    }
}

message! {
    /// `lunarclient.common.v1.ServerRichStatus`.
    pub struct ServerRichStatus {
        8 => source: i32 : enum_i32,
        1 => game_name: String : string,
        9 => game_variant_name: String : string,
        2 => game_state: String : string,
        3 => player_state: String : string,
        4 => map_name: String : string,
        5 => sub_server: String : string,
        6 => team_current_size: i32 : int32,
        7 => team_max_size: i32 : int32,
    }
}

message! {
    /// `lunarclient.common.v1.PublicServerColors`.
    pub struct PublicServerColors {
        1 => primary: Option<Color> : message,
        2 => secondary: Option<Color> : message,
    }
}

message! {
    /// `lunarclient.common.v1.PublicServerVersions`.
    pub struct PublicServerVersions {
        1 => supported: Vec<MinecraftVersion> : repeated_message,
        2 => recommended: Option<MinecraftVersion> : message,
    }
}

message! {
    /// `lunarclient.common.v1.PublicServer`.
    pub struct PublicServer {
        1 => server_mappings_id: String : string,
        2 => name: String : string,
        8 => logo_url: String : string,
        3 => primary_address: String : string,
        4 => colors: Option<PublicServerColors> : message,
        5 => versions: Option<PublicServerVersions> : message,
        7 => rich_status: Option<ServerRichStatus> : message,
    }
}

message! {
    /// `lunarclient.common.v1.PrivateServer`.
    pub struct PrivateServer {}
}

message! {
    /// `lunarclient.common.v1.LocalServer`.
    pub struct LocalServer {
        1 => rich_status: Option<ServerRichStatus> : message,
    }
}

message! {
    /// `lunarclient.common.v1.SinglePlayer`.
    pub struct SinglePlayer {}
}

message! {
    /// `lunarclient.common.v1.MinecraftRealms`.
    pub struct MinecraftRealms {}
}

message! {
    /// `lunarclient.common.v1.InMenus`.
    pub struct InMenus {}
}

message! {
    /// `lunarclient.common.v1.InLauncher`.
    pub struct InLauncher {}
}

message! {
    /// `lunarclient.common.v1.HostedWorld`.
    pub struct HostedWorld {
        1 => world_host: Option<UuidAndUsername> : message,
    }
}

message! {
    /// `lunarclient.common.v1.ReplayWorld`.
    pub struct ReplayWorld {}
}

message! {
    /// `lunarclient.common.v1.RewindWorld`.
    pub struct RewindWorld {}
}

message! {
    /// `lunarclient.common.v1.InGame`.
    pub struct InGame {
        1 => minecraft_version: Option<MinecraftVersion> : message,
        2 => modpack: Option<PlayerModpack> : message,
        3 => is_badlion: bool : bool,
    }
}

/// `lunarclient.common.v1.Location` - a oneof over the launcher's view of
/// where the player is.
///
/// An empty message (no oneof variant set) has no representation here and is
/// rejected as [`WireError::Truncated`]; embed it in `Option<Location>` when
/// absence matters.
#[derive(Debug, Clone, PartialEq)]
pub enum Location {
    PublicServer(PublicServer),
    PrivateServer(PrivateServer),
    LocalServer(LocalServer),
    SinglePlayer(SinglePlayer),
    MinecraftRealms(MinecraftRealms),
    InMenus(InMenus),
    InLauncher(InLauncher),
    HostedWorld(HostedWorld),
    ReplayWorld(ReplayWorld),
    InGame(InGame),
    RewindWorld(RewindWorld),
}

impl GameIpcMessage for Location {
    const NAME: &'static str = "Location";

    fn decode_from(reader: &mut Reader<'_>) -> Result<Self, WireError> {
        let mut out: Option<Self> = None;
        while let Some((field, wire)) = reader.tag()? {
            match field {
                1 => {
                    expect_wire(field, wire, 2)?;
                    let body = reader.bytes()?;
                    let mut sub = reader.child(body)?;
                    out = Some(Location::PublicServer(GameIpcMessage::decode_from(
                        &mut sub,
                    )?));
                }
                2 => {
                    expect_wire(field, wire, 2)?;
                    let body = reader.bytes()?;
                    let mut sub = reader.child(body)?;
                    out = Some(Location::PrivateServer(GameIpcMessage::decode_from(
                        &mut sub,
                    )?));
                }
                3 => {
                    expect_wire(field, wire, 2)?;
                    let body = reader.bytes()?;
                    let mut sub = reader.child(body)?;
                    out = Some(Location::LocalServer(GameIpcMessage::decode_from(
                        &mut sub,
                    )?));
                }
                4 => {
                    expect_wire(field, wire, 2)?;
                    let body = reader.bytes()?;
                    let mut sub = reader.child(body)?;
                    out = Some(Location::SinglePlayer(GameIpcMessage::decode_from(
                        &mut sub,
                    )?));
                }
                5 => {
                    expect_wire(field, wire, 2)?;
                    let body = reader.bytes()?;
                    let mut sub = reader.child(body)?;
                    out = Some(Location::MinecraftRealms(GameIpcMessage::decode_from(
                        &mut sub,
                    )?));
                }
                6 => {
                    expect_wire(field, wire, 2)?;
                    let body = reader.bytes()?;
                    let mut sub = reader.child(body)?;
                    out = Some(Location::InMenus(GameIpcMessage::decode_from(&mut sub)?));
                }
                7 => {
                    expect_wire(field, wire, 2)?;
                    let body = reader.bytes()?;
                    let mut sub = reader.child(body)?;
                    out = Some(Location::InLauncher(GameIpcMessage::decode_from(
                        &mut sub,
                    )?));
                }
                8 => {
                    expect_wire(field, wire, 2)?;
                    let body = reader.bytes()?;
                    let mut sub = reader.child(body)?;
                    out = Some(Location::HostedWorld(GameIpcMessage::decode_from(
                        &mut sub,
                    )?));
                }
                9 => {
                    expect_wire(field, wire, 2)?;
                    let body = reader.bytes()?;
                    let mut sub = reader.child(body)?;
                    out = Some(Location::ReplayWorld(GameIpcMessage::decode_from(
                        &mut sub,
                    )?));
                }
                10 => {
                    expect_wire(field, wire, 2)?;
                    let body = reader.bytes()?;
                    let mut sub = reader.child(body)?;
                    out = Some(Location::InGame(GameIpcMessage::decode_from(&mut sub)?));
                }
                11 => {
                    expect_wire(field, wire, 2)?;
                    let body = reader.bytes()?;
                    let mut sub = reader.child(body)?;
                    out = Some(Location::RewindWorld(GameIpcMessage::decode_from(
                        &mut sub,
                    )?));
                }
                _ => reader.skip(wire)?,
            }
        }
        out.ok_or(WireError::Truncated)
    }

    fn encode(&self) -> Vec<u8> {
        let mut writer = Writer::new();
        match self {
            Location::PublicServer(v) => writer.message(1, &v.encode()),
            Location::PrivateServer(v) => writer.message(2, &v.encode()),
            Location::LocalServer(v) => writer.message(3, &v.encode()),
            Location::SinglePlayer(v) => writer.message(4, &v.encode()),
            Location::MinecraftRealms(v) => writer.message(5, &v.encode()),
            Location::InMenus(v) => writer.message(6, &v.encode()),
            Location::InLauncher(v) => writer.message(7, &v.encode()),
            Location::HostedWorld(v) => writer.message(8, &v.encode()),
            Location::ReplayWorld(v) => writer.message(9, &v.encode()),
            Location::InGame(v) => writer.message(10, &v.encode()),
            Location::RewindWorld(v) => writer.message(11, &v.encode()),
        }
        writer.finish()
    }
}

message! {
    /// `lunarclient.common.v1.InboundServer`.
    pub struct InboundServer {
        1 => server_ip: String : string,
        2 => rich_status: Option<ServerRichStatus> : message,
    }
}

message! {
    /// `lunarclient.common.v1.InboundSinglePlayer`.
    pub struct InboundSinglePlayer {}
}

message! {
    /// `lunarclient.common.v1.InboundMinecraftRealms`.
    pub struct InboundMinecraftRealms {}
}

message! {
    /// `lunarclient.common.v1.InboundInMenus`.
    pub struct InboundInMenus {}
}

message! {
    /// `lunarclient.common.v1.InboundInLauncher`.
    pub struct InboundInLauncher {}
}

message! {
    /// `lunarclient.common.v1.InboundHostedWorld`.
    pub struct InboundHostedWorld {
        1 => world_host: Option<Uuid> : message,
    }
}

message! {
    /// `lunarclient.common.v1.InboundReplayWorld`.
    pub struct InboundReplayWorld {}
}

message! {
    /// `lunarclient.common.v1.InboundRewindWorld`. Proto field 1 is named
    /// `type`; it is `rewind_type` here.
    pub struct InboundRewindWorld {
        1 => rewind_type: i32 : enum_i32,
    }
}

message! {
    /// `lunarclient.common.v1.InboundInGame`.
    pub struct InboundInGame {
        1 => minecraft_version: Option<MinecraftVersion> : message,
        2 => is_launch: bool : bool,
        3 => modpack: Option<PlayerModpack> : message,
        4 => is_badlion: bool : bool,
    }
}

/// `lunarclient.common.v1.InboundLocation` - the oneof the game reports to
/// the launcher.
#[derive(Debug, Clone, PartialEq)]
pub enum InboundLocation {
    Server(InboundServer),
    SinglePlayer(InboundSinglePlayer),
    MinecraftRealms(InboundMinecraftRealms),
    InMenus(InboundInMenus),
    InLauncher(InboundInLauncher),
    HostedWorld(InboundHostedWorld),
    ReplayWorld(InboundReplayWorld),
    InGame(InboundInGame),
    RewindWorld(InboundRewindWorld),
}

impl GameIpcMessage for InboundLocation {
    const NAME: &'static str = "InboundLocation";

    fn decode_from(reader: &mut Reader<'_>) -> Result<Self, WireError> {
        let mut out: Option<Self> = None;
        while let Some((field, wire)) = reader.tag()? {
            match field {
                1 => {
                    expect_wire(field, wire, 2)?;
                    let body = reader.bytes()?;
                    let mut sub = reader.child(body)?;
                    out = Some(InboundLocation::Server(GameIpcMessage::decode_from(
                        &mut sub,
                    )?));
                }
                2 => {
                    expect_wire(field, wire, 2)?;
                    let body = reader.bytes()?;
                    let mut sub = reader.child(body)?;
                    out = Some(InboundLocation::SinglePlayer(GameIpcMessage::decode_from(
                        &mut sub,
                    )?));
                }
                3 => {
                    expect_wire(field, wire, 2)?;
                    let body = reader.bytes()?;
                    let mut sub = reader.child(body)?;
                    out = Some(InboundLocation::MinecraftRealms(
                        GameIpcMessage::decode_from(&mut sub)?,
                    ));
                }
                4 => {
                    expect_wire(field, wire, 2)?;
                    let body = reader.bytes()?;
                    let mut sub = reader.child(body)?;
                    out = Some(InboundLocation::InMenus(GameIpcMessage::decode_from(
                        &mut sub,
                    )?));
                }
                5 => {
                    expect_wire(field, wire, 2)?;
                    let body = reader.bytes()?;
                    let mut sub = reader.child(body)?;
                    out = Some(InboundLocation::InLauncher(GameIpcMessage::decode_from(
                        &mut sub,
                    )?));
                }
                6 => {
                    expect_wire(field, wire, 2)?;
                    let body = reader.bytes()?;
                    let mut sub = reader.child(body)?;
                    out = Some(InboundLocation::HostedWorld(GameIpcMessage::decode_from(
                        &mut sub,
                    )?));
                }
                7 => {
                    expect_wire(field, wire, 2)?;
                    let body = reader.bytes()?;
                    let mut sub = reader.child(body)?;
                    out = Some(InboundLocation::ReplayWorld(GameIpcMessage::decode_from(
                        &mut sub,
                    )?));
                }
                8 => {
                    expect_wire(field, wire, 2)?;
                    let body = reader.bytes()?;
                    let mut sub = reader.child(body)?;
                    out = Some(InboundLocation::InGame(GameIpcMessage::decode_from(
                        &mut sub,
                    )?));
                }
                9 => {
                    expect_wire(field, wire, 2)?;
                    let body = reader.bytes()?;
                    let mut sub = reader.child(body)?;
                    out = Some(InboundLocation::RewindWorld(GameIpcMessage::decode_from(
                        &mut sub,
                    )?));
                }
                _ => reader.skip(wire)?,
            }
        }
        out.ok_or(WireError::Truncated)
    }

    fn encode(&self) -> Vec<u8> {
        let mut writer = Writer::new();
        match self {
            InboundLocation::Server(v) => writer.message(1, &v.encode()),
            InboundLocation::SinglePlayer(v) => writer.message(2, &v.encode()),
            InboundLocation::MinecraftRealms(v) => writer.message(3, &v.encode()),
            InboundLocation::InMenus(v) => writer.message(4, &v.encode()),
            InboundLocation::InLauncher(v) => writer.message(5, &v.encode()),
            InboundLocation::HostedWorld(v) => writer.message(6, &v.encode()),
            InboundLocation::ReplayWorld(v) => writer.message(7, &v.encode()),
            InboundLocation::InGame(v) => writer.message(8, &v.encode()),
            InboundLocation::RewindWorld(v) => writer.message(9, &v.encode()),
        }
        writer.finish()
    }
}

message! {
    /// `google.protobuf.Duration`, as embedded by the styngr playlist message.
    pub struct Duration {
        1 => seconds: i64 : int64,
        2 => nanos: i32 : int32,
    }
}
