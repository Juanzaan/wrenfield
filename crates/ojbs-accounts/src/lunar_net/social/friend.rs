//! `lunarclient.websocket.friend.v1`: friends, presence, locations and the
//! `FriendService` request/response messages.
//!
//! Field numbers follow the harvested protos
//! (`research/data/lunar-protocol-protos/proto/extracted/lunarclient_websocket_friend_v1_*.proto`).
//! Every decoder takes a bounded slice: the protobuf codec caps a frame at 1 MiB,
//! 512 fields and 16 levels of nesting, so no length is trusted before it is
//! checked.

use crate::lunar_net::proto::{
    ProtoError, ProtoMessage, ProtoWriter, ServerRichStatus, Timestamp,
};

use super::common::{
    empty_message, get_bool, get_i32, get_opt_message, get_repeated, get_string, get_u64,
    put_message, put_string, Color, GameVersion, PlayerId, PlayerRef, UserSocial,
};
use crate::lunar_net::proto::PlayerModpack;

// ---------------------------------------------------------------------------
// Enums
// ---------------------------------------------------------------------------

/// `OnlineFriendStatus`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FriendStatus {
    #[default]
    Unspecified,
    Online,
    Away,
    Busy,
    Invisible,
}

impl FriendStatus {
    pub fn from_enum(value: u64) -> Self {
        match value {
            1 => FriendStatus::Online,
            2 => FriendStatus::Away,
            3 => FriendStatus::Busy,
            4 => FriendStatus::Invisible,
            _ => FriendStatus::Unspecified,
        }
    }

    pub fn as_enum(self) -> u64 {
        match self {
            FriendStatus::Unspecified => 0,
            FriendStatus::Online => 1,
            FriendStatus::Away => 2,
            FriendStatus::Busy => 3,
            FriendStatus::Invisible => 4,
        }
    }

    pub fn is_visible(self) -> bool {
        matches!(self, FriendStatus::Online | FriendStatus::Away | FriendStatus::Busy)
    }
}

/// `LastSeenVisibility`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LastSeenVisibility {
    #[default]
    Unspecified,
    Friends,
    Noone,
    Everyone,
}

impl LastSeenVisibility {
    pub fn from_enum(value: u64) -> Self {
        match value {
            1 => LastSeenVisibility::Friends,
            2 => LastSeenVisibility::Noone,
            3 => LastSeenVisibility::Everyone,
            _ => LastSeenVisibility::Unspecified,
        }
    }

    pub fn as_enum(self) -> u64 {
        match self {
            LastSeenVisibility::Unspecified => 0,
            LastSeenVisibility::Friends => 1,
            LastSeenVisibility::Noone => 2,
            LastSeenVisibility::Everyone => 3,
        }
    }
}

/// `CountryFlagVisibility`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CountryFlagVisibility {
    #[default]
    Unspecified,
    Everyone,
    Friends,
    Noone,
}

impl CountryFlagVisibility {
    pub fn from_enum(value: u64) -> Self {
        match value {
            1 => CountryFlagVisibility::Everyone,
            2 => CountryFlagVisibility::Friends,
            3 => CountryFlagVisibility::Noone,
            _ => CountryFlagVisibility::Unspecified,
        }
    }

    pub fn as_enum(self) -> u64 {
        match self {
            CountryFlagVisibility::Unspecified => 0,
            CountryFlagVisibility::Everyone => 1,
            CountryFlagVisibility::Friends => 2,
            CountryFlagVisibility::Noone => 3,
        }
    }
}

/// `GroupChatInvitePrivacy`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GroupChatInvitePrivacy {
    #[default]
    Unspecified,
    Friends,
    Noone,
}

impl GroupChatInvitePrivacy {
    pub fn from_enum(value: u64) -> Self {
        match value {
            1 => GroupChatInvitePrivacy::Friends,
            2 => GroupChatInvitePrivacy::Noone,
            _ => GroupChatInvitePrivacy::Unspecified,
        }
    }

    pub fn as_enum(self) -> u64 {
        match self {
            GroupChatInvitePrivacy::Unspecified => 0,
            GroupChatInvitePrivacy::Friends => 1,
            GroupChatInvitePrivacy::Noone => 2,
        }
    }
}

/// `BroadcastLocationChangeRequest.Trigger`.
pub const LOCATION_TRIGGER_UNSPECIFIED: u64 = 0;
pub const LOCATION_TRIGGER_JOIN_EVENT: u64 = 1;
pub const LOCATION_TRIGGER_DISCONNECT_EVENT: u64 = 2;
pub const LOCATION_TRIGGER_HOSTED_WORLD_START: u64 = 3;
pub const LOCATION_TRIGGER_HOSTED_WORLD_STOP: u64 = 4;
pub const LOCATION_TRIGGER_SERVER_RICH_STATUS: u64 = 5;

// ---------------------------------------------------------------------------
// Common friend models
// ---------------------------------------------------------------------------

/// `FriendSocials{1: hidden, 2: linked}`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FriendSocials {
    pub hidden: bool,
    pub linked: Vec<UserSocial>,
}

impl FriendSocials {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        w.bool(1, self.hidden);
        for social in &self.linked {
            w.message(2, &social.encode());
        }
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self {
            hidden: get_bool(&message, 1),
            linked: get_repeated(&message, 2, UserSocial::decode)?,
        })
    }
}

/// `OnlineFriend{1..15}`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct OnlineFriend {
    pub player: PlayerRef,
    pub status: FriendStatus,
    pub location: Option<FriendLocation>,
    pub minecraft_version: Option<GameVersion>,
    pub just_came_online: bool,
    /// `hostedworld.v1.Joinability` enum; 0 unspecified, 1 allowed, 2 full,
    /// 3 incompatible Minecraft version.
    pub hosted_world_joinability: u64,
    pub logo_color: Option<Color>,
    pub modpack: Option<PlayerModpack>,
    pub plus_color: Option<Color>,
    pub is_radio_premium: bool,
    pub friends_since: Option<Timestamp>,
    pub socials: Option<FriendSocials>,
    pub rank_name: String,
    pub country_code: String,
    pub badge_id: i32,
}

impl OnlineFriend {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        w.message(1, &self.player.encode());
        w.varint(2, self.status.as_enum());
        put_message!(&mut w, 3, self.location.as_ref());
        put_message!(&mut w, 4, self.minecraft_version.as_ref());
        w.bool(5, self.just_came_online);
        w.varint(6, self.hosted_world_joinability);
        put_message!(&mut w, 7, self.logo_color.as_ref());
        put_message!(&mut w, 8, self.modpack.as_ref());
        put_message!(&mut w, 9, self.plus_color.as_ref());
        w.bool(10, self.is_radio_premium);
        put_message!(&mut w, 11, self.friends_since.as_ref());
        put_message!(&mut w, 12, self.socials.as_ref());
        put_string(&mut w, 13, &self.rank_name);
        put_string(&mut w, 14, &self.country_code);
        w.int32(15, self.badge_id);
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self {
            player: get_opt_message(&message, 1, PlayerRef::decode)?.unwrap_or_default(),
            status: FriendStatus::from_enum(get_u64(&message, 2)),
            location: get_opt_message(&message, 3, FriendLocation::decode)?,
            minecraft_version: get_opt_message(&message, 4, GameVersion::decode)?,
            just_came_online: get_bool(&message, 5),
            hosted_world_joinability: get_u64(&message, 6),
            logo_color: get_opt_message(&message, 7, Color::decode)?,
            modpack: get_opt_message(&message, 8, PlayerModpack::decode)?,
            plus_color: get_opt_message(&message, 9, Color::decode)?,
            is_radio_premium: get_bool(&message, 10),
            friends_since: get_opt_message(&message, 11, Timestamp::decode)?,
            socials: get_opt_message(&message, 12, FriendSocials::decode)?,
            rank_name: get_string(&message, 13)?,
            country_code: get_string(&message, 14)?,
            badge_id: get_i32(&message, 15),
        })
    }
}

/// `OfflineFriend{1..10}`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct OfflineFriend {
    pub player: PlayerRef,
    pub last_visible_online: Option<Timestamp>,
    pub logo_color: Option<Color>,
    pub plus_color: Option<Color>,
    pub is_radio_premium: bool,
    pub friends_since: Option<Timestamp>,
    pub socials: Option<FriendSocials>,
    pub rank_name: String,
    pub country_code: String,
    pub badge_id: i32,
}

impl OfflineFriend {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        w.message(1, &self.player.encode());
        put_message!(&mut w, 2, self.last_visible_online.as_ref());
        put_message!(&mut w, 3, self.logo_color.as_ref());
        put_message!(&mut w, 4, self.plus_color.as_ref());
        w.bool(5, self.is_radio_premium);
        put_message!(&mut w, 6, self.friends_since.as_ref());
        put_message!(&mut w, 7, self.socials.as_ref());
        put_string(&mut w, 8, &self.rank_name);
        put_string(&mut w, 9, &self.country_code);
        w.int32(10, self.badge_id);
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self {
            player: get_opt_message(&message, 1, PlayerRef::decode)?.unwrap_or_default(),
            last_visible_online: get_opt_message(&message, 2, Timestamp::decode)?,
            logo_color: get_opt_message(&message, 3, Color::decode)?,
            plus_color: get_opt_message(&message, 4, Color::decode)?,
            is_radio_premium: get_bool(&message, 5),
            friends_since: get_opt_message(&message, 6, Timestamp::decode)?,
            socials: get_opt_message(&message, 7, FriendSocials::decode)?,
            rank_name: get_string(&message, 8)?,
            country_code: get_string(&message, 9)?,
            badge_id: get_i32(&message, 10),
        })
    }
}

/// `FriendRequest{1: player, 2: sent_at, 3: player_logo_color,
/// 4: player_plus_color, 5: player_rank_name, 6: player_badge_id}`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FriendRequest {
    pub player: PlayerRef,
    pub sent_at: Option<Timestamp>,
    pub player_logo_color: Option<Color>,
    pub player_plus_color: Option<Color>,
    pub player_rank_name: String,
    pub player_badge_id: i32,
}

impl FriendRequest {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        w.message(1, &self.player.encode());
        put_message!(&mut w, 2, self.sent_at.as_ref());
        put_message!(&mut w, 3, self.player_logo_color.as_ref());
        put_message!(&mut w, 4, self.player_plus_color.as_ref());
        put_string(&mut w, 5, &self.player_rank_name);
        w.int32(6, self.player_badge_id);
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self {
            player: get_opt_message(&message, 1, PlayerRef::decode)?.unwrap_or_default(),
            sent_at: get_opt_message(&message, 2, Timestamp::decode)?,
            player_logo_color: get_opt_message(&message, 3, Color::decode)?,
            player_plus_color: get_opt_message(&message, 4, Color::decode)?,
            player_rank_name: get_string(&message, 5)?,
            player_badge_id: get_i32(&message, 6),
        })
    }
}

// ---------------------------------------------------------------------------
// Location (`lunarclient.common.v1.Location`, outbound shape)
// ---------------------------------------------------------------------------

/// `lunarclient.common.v1.PublicServerColors{1: primary, 2: secondary}`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PublicServerColors {
    pub primary: Option<Color>,
    pub secondary: Option<Color>,
}

impl PublicServerColors {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        put_message!(&mut w, 1, self.primary.as_ref());
        put_message!(&mut w, 2, self.secondary.as_ref());
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self {
            primary: get_opt_message(&message, 1, Color::decode)?,
            secondary: get_opt_message(&message, 2, Color::decode)?,
        })
    }
}

/// `lunarclient.common.v1.PublicServerVersions{1: supported, 2: recommended}`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PublicServerVersions {
    pub supported: Vec<GameVersion>,
    pub recommended: Option<GameVersion>,
}

impl PublicServerVersions {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        for version in &self.supported {
            w.message(1, &version.encode());
        }
        put_message!(&mut w, 2, self.recommended.as_ref());
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self {
            supported: get_repeated(&message, 1, GameVersion::decode)?,
            recommended: get_opt_message(&message, 2, GameVersion::decode)?,
        })
    }
}

/// `lunarclient.common.v1.PublicServer`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PublicServer {
    pub server_mappings_id: String,
    pub name: String,
    pub logo_url: String,
    pub primary_address: String,
    pub colors: Option<PublicServerColors>,
    pub versions: Option<PublicServerVersions>,
    pub rich_status: Option<ServerRichStatus>,
}

impl PublicServer {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        put_string(&mut w, 1, &self.server_mappings_id);
        put_string(&mut w, 2, &self.name);
        put_string(&mut w, 3, &self.primary_address);
        put_message!(&mut w, 4, self.colors.as_ref());
        put_message!(&mut w, 5, self.versions.as_ref());
        put_message!(&mut w, 7, self.rich_status.as_ref());
        put_string(&mut w, 8, &self.logo_url);
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self {
            server_mappings_id: get_string(&message, 1)?,
            name: get_string(&message, 2)?,
            primary_address: get_string(&message, 3)?,
            colors: get_opt_message(&message, 4, PublicServerColors::decode)?,
            versions: get_opt_message(&message, 5, PublicServerVersions::decode)?,
            rich_status: get_opt_message(&message, 7, ServerRichStatus::decode)?,
            logo_url: get_string(&message, 8)?,
        })
    }
}

/// `lunarclient.common.v1.LocalServer{1: rich_status}`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LocalServer {
    pub rich_status: Option<ServerRichStatus>,
}

impl LocalServer {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        put_message!(&mut w, 1, self.rich_status.as_ref());
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self { rich_status: get_opt_message(&message, 1, ServerRichStatus::decode)? })
    }
}

/// `lunarclient.common.v1.HostedWorld{1: world_host}`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct HostedWorld {
    pub world_host: PlayerRef,
}

impl HostedWorld {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        w.message(1, &self.world_host.encode());
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self {
            world_host: get_opt_message(&message, 1, PlayerRef::decode)?.unwrap_or_default(),
        })
    }
}

/// `lunarclient.common.v1.InGame{1: minecraft_version, 2: modpack, 3: is_badlion}`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct InGame {
    pub minecraft_version: Option<GameVersion>,
    pub modpack: Option<PlayerModpack>,
    pub is_badlion: bool,
}

impl InGame {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        put_message!(&mut w, 1, self.minecraft_version.as_ref());
        put_message!(&mut w, 2, self.modpack.as_ref());
        w.bool(3, self.is_badlion);
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self {
            minecraft_version: get_opt_message(&message, 1, GameVersion::decode)?,
            modpack: get_opt_message(&message, 2, PlayerModpack::decode)?,
            is_badlion: get_bool(&message, 3),
        })
    }
}

/// `lunarclient.common.v1.Location` oneof (1-11), the shape a friend sees.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FriendLocation {
    PublicServer(PublicServer),
    PrivateServer,
    LocalServer(LocalServer),
    SinglePlayer,
    MinecraftRealms,
    InMenus,
    InLauncher,
    HostedWorld(HostedWorld),
    ReplayWorld,
    InGame(InGame),
    RewindWorld,
}

impl FriendLocation {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        match self {
            FriendLocation::PublicServer(server) => w.message(1, &server.encode()),
            FriendLocation::PrivateServer => w.message(2, &[]),
            FriendLocation::LocalServer(server) => w.message(3, &server.encode()),
            FriendLocation::SinglePlayer => w.message(4, &[]),
            FriendLocation::MinecraftRealms => w.message(5, &[]),
            FriendLocation::InMenus => w.message(6, &[]),
            FriendLocation::InLauncher => w.message(7, &[]),
            FriendLocation::HostedWorld(world) => w.message(8, &world.encode()),
            FriendLocation::ReplayWorld => w.message(9, &[]),
            FriendLocation::InGame(game) => w.message(10, &game.encode()),
            FriendLocation::RewindWorld => w.message(11, &[]),
        };
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        if let Some(server) = get_opt_message(&message, 1, PublicServer::decode)? {
            return Ok(FriendLocation::PublicServer(server));
        }
        for (number, variant) in [
            (2, FriendLocation::PrivateServer),
            (4, FriendLocation::SinglePlayer),
            (5, FriendLocation::MinecraftRealms),
            (6, FriendLocation::InMenus),
            (7, FriendLocation::InLauncher),
            (9, FriendLocation::ReplayWorld),
            (11, FriendLocation::RewindWorld),
        ] {
            if message.bytes(number)?.is_some() {
                return Ok(variant);
            }
        }
        if let Some(server) = get_opt_message(&message, 3, LocalServer::decode)? {
            return Ok(FriendLocation::LocalServer(server));
        }
        if let Some(world) = get_opt_message(&message, 8, HostedWorld::decode)? {
            return Ok(FriendLocation::HostedWorld(world));
        }
        if let Some(game) = get_opt_message(&message, 10, InGame::decode)? {
            return Ok(FriendLocation::InGame(game));
        }
        Err(ProtoError::WrongWireType {
            field: 1,
            expected: "a Location variant",
        })
    }

    /// The one-line human label the location implies.
    pub fn label(&self) -> String {
        match self {
            FriendLocation::PublicServer(server) => {
                if server.name.is_empty() {
                    server.primary_address.clone()
                } else {
                    server.name.clone()
                }
            }
            FriendLocation::PrivateServer => "Private Server".to_string(),
            FriendLocation::LocalServer(_) => "Local Server".to_string(),
            FriendLocation::SinglePlayer => "Singleplayer".to_string(),
            FriendLocation::MinecraftRealms => "Realms".to_string(),
            FriendLocation::InMenus => "Menus".to_string(),
            FriendLocation::InLauncher => "Launcher".to_string(),
            FriendLocation::HostedWorld(_) => "Hosted World".to_string(),
            FriendLocation::ReplayWorld => "Replay".to_string(),
            FriendLocation::InGame(_) => "In Game".to_string(),
            FriendLocation::RewindWorld => "Rewind".to_string(),
        }
    }
}

// ---------------------------------------------------------------------------
// FriendService request/response messages
// ---------------------------------------------------------------------------

empty_message!(LoginRequest, "`LoginRequest{}`.");
empty_message!(BroadcastStatusChangeResponse, "`BroadcastStatusChangeResponse{}`.");
empty_message!(BroadcastServerKickResponse, "`BroadcastServerKickResponse{}`.");
empty_message!(RemoveFriendResponse, "`RemoveFriendResponse{}`.");
empty_message!(ToggleFriendRequestsResponse, "`ToggleFriendRequestsResponse{}`.");
empty_message!(CancelFriendRequestResponse, "`CancelFriendRequestResponse{}`.");
empty_message!(DenyFriendRequestResponse, "`DenyFriendRequestResponse{}`.");
empty_message!(SetLastSeenVisibilityResponse, "`SetLastSeenVisibilityResponse{}`.");
empty_message!(SetCountryFlagVisibilityResponse, "`SetCountryFlagVisibilityResponse{}`.");
empty_message!(
    SetGroupChatInvitePrivacyResponse,
    "`SetGroupChatInvitePrivacyResponse{}`."
);

/// `LoginResponse{1: current_status, 2: offline_friends, 3: allow_friend_requests,
/// 6: outbound_friend_add_requests, 7: inbound_friend_add_requests,
/// 8: pinned_friends, 9: last_seen_visibility, 10: country_flag_visibility,
/// 11: online_friends, 12: user_created_at}`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LoginResponse {
    pub current_status: FriendStatus,
    pub offline_friends: Vec<OfflineFriend>,
    pub allow_friend_requests: bool,
    pub outbound_friend_add_requests: Vec<FriendRequest>,
    pub inbound_friend_add_requests: Vec<FriendRequest>,
    pub pinned_friends: Vec<PlayerId>,
    pub last_seen_visibility: LastSeenVisibility,
    pub country_flag_visibility: CountryFlagVisibility,
    pub online_friends: Vec<OnlineFriend>,
    pub user_created_at: Option<Timestamp>,
}

impl LoginResponse {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        w.varint(1, self.current_status.as_enum());
        for friend in &self.offline_friends {
            w.message(2, &friend.encode());
        }
        w.bool(3, self.allow_friend_requests);
        for request in &self.outbound_friend_add_requests {
            w.message(6, &request.encode());
        }
        for request in &self.inbound_friend_add_requests {
            w.message(7, &request.encode());
        }
        for pinned in &self.pinned_friends {
            w.message(8, &pinned.encode());
        }
        w.varint(9, self.last_seen_visibility.as_enum());
        w.varint(10, self.country_flag_visibility.as_enum());
        for friend in &self.online_friends {
            w.message(11, &friend.encode());
        }
        put_message!(&mut w, 12, self.user_created_at.as_ref());
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self {
            current_status: FriendStatus::from_enum(get_u64(&message, 1)),
            offline_friends: get_repeated(&message, 2, OfflineFriend::decode)?,
            allow_friend_requests: get_bool(&message, 3),
            outbound_friend_add_requests: get_repeated(&message, 6, FriendRequest::decode)?,
            inbound_friend_add_requests: get_repeated(&message, 7, FriendRequest::decode)?,
            pinned_friends: get_repeated(&message, 8, PlayerId::decode)?,
            last_seen_visibility: LastSeenVisibility::from_enum(get_u64(&message, 9)),
            country_flag_visibility: CountryFlagVisibility::from_enum(get_u64(&message, 10)),
            online_friends: get_repeated(&message, 11, OnlineFriend::decode)?,
            user_created_at: get_opt_message(&message, 12, Timestamp::decode)?,
        })
    }
}

/// `BroadcastLocationChangeRequest{1: new_location, 2: trigger}`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct BroadcastLocationChangeRequest {
    /// `lunarclient.common.v1.InboundLocation` (the game's own report).
    pub new_location: Option<crate::lunar_net::proto::InboundLocation>,
    pub trigger: u64,
}

impl BroadcastLocationChangeRequest {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        if let Some(location) = &self.new_location {
            w.message(1, &location.encode());
        }
        w.varint(2, self.trigger);
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self {
            new_location: get_opt_message(
                &message,
                1,
                crate::lunar_net::proto::InboundLocation::decode,
            )?,
            trigger: get_u64(&message, 2),
        })
    }
}

/// `BroadcastLocationChangeResponse{1: new_location}`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct BroadcastLocationChangeResponse {
    pub new_location: Option<FriendLocation>,
}

impl BroadcastLocationChangeResponse {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        put_message!(&mut w, 1, self.new_location.as_ref());
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self { new_location: get_opt_message(&message, 1, FriendLocation::decode)? })
    }
}

/// `BroadcastStatusChangeRequest{1: new_status}`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct BroadcastStatusChangeRequest {
    pub new_status: FriendStatus,
}

impl BroadcastStatusChangeRequest {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        w.varint(1, self.new_status.as_enum());
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self { new_status: FriendStatus::from_enum(get_u64(&message, 1)) })
    }
}

/// `BroadcastServerKickRequest{1: kick_reason}`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct BroadcastServerKickRequest {
    pub kick_reason: String,
}

impl BroadcastServerKickRequest {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        put_string(&mut w, 1, &self.kick_reason);
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self { kick_reason: get_string(&message, 1)? })
    }
}

/// `RemoveFriendRequest{1: friend_uuid}`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct RemoveFriendRequest {
    pub friend_uuid: PlayerId,
}

impl RemoveFriendRequest {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        w.message(1, &self.friend_uuid.encode());
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self {
            friend_uuid: get_opt_message(&message, 1, PlayerId::decode)?.unwrap_or_default(),
        })
    }
}

/// `ToggleFriendRequestsRequest{1: allow_friend_requests}`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ToggleFriendRequestsRequest {
    pub allow_friend_requests: bool,
}

impl ToggleFriendRequestsRequest {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        w.bool(1, self.allow_friend_requests);
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self { allow_friend_requests: get_bool(&message, 1) })
    }
}

/// `SendFriendRequestRequest{1: target_username}`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SendFriendRequestRequest {
    pub target_username: String,
}

impl SendFriendRequestRequest {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        put_string(&mut w, 1, &self.target_username);
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self { target_username: get_string(&message, 1)? })
    }
}

/// `SendFriendRequestResponse.Status`.
impl SendFriendRequestResponse {
    pub const STATUS_UNSPECIFIED: u64 = 0;
    pub const STATUS_OK: u64 = 1;
    pub const STATUS_TARGET_INVALID_USERNAME: u64 = 2;
    pub const STATUS_TARGET_NOT_FOUND: u64 = 3;
    pub const STATUS_TARGET_FRIEND_REQUESTS_DISABLED: u64 = 4;
    pub const STATUS_TARGET_IS_SENDER: u64 = 5;
    pub const STATUS_ALREADY_FRIENDS: u64 = 6;
    pub const STATUS_ALREADY_HAVE_INBOUND_REQUEST: u64 = 7;
    pub const STATUS_ALREADY_HAVE_OUTBOUND_REQUEST: u64 = 8;
}

/// `SendFriendRequestResponse{1: status, 2: target, 3: target_logo_color,
/// 4: target_plus_color, 5: target_rank_name, 6: target_badge_id}`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SendFriendRequestResponse {
    pub status: u64,
    pub target: Option<PlayerRef>,
    pub target_logo_color: Option<Color>,
    pub target_plus_color: Option<Color>,
    pub target_rank_name: String,
    pub target_badge_id: i32,
}

impl SendFriendRequestResponse {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        w.varint(1, self.status);
        put_message!(&mut w, 2, self.target.as_ref());
        put_message!(&mut w, 3, self.target_logo_color.as_ref());
        put_message!(&mut w, 4, self.target_plus_color.as_ref());
        put_string(&mut w, 5, &self.target_rank_name);
        w.int32(6, self.target_badge_id);
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self {
            status: get_u64(&message, 1),
            target: get_opt_message(&message, 2, PlayerRef::decode)?,
            target_logo_color: get_opt_message(&message, 3, Color::decode)?,
            target_plus_color: get_opt_message(&message, 4, Color::decode)?,
            target_rank_name: get_string(&message, 5)?,
            target_badge_id: get_i32(&message, 6),
        })
    }
}

/// `CancelFriendRequestRequest{1: target_uuid}`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CancelFriendRequestRequest {
    pub target_uuid: PlayerId,
}

impl CancelFriendRequestRequest {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        w.message(1, &self.target_uuid.encode());
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self {
            target_uuid: get_opt_message(&message, 1, PlayerId::decode)?.unwrap_or_default(),
        })
    }
}

/// `AcceptFriendRequestRequest{1: sender_uuid}`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct AcceptFriendRequestRequest {
    pub sender_uuid: PlayerId,
}

impl AcceptFriendRequestRequest {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        w.message(1, &self.sender_uuid.encode());
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self {
            sender_uuid: get_opt_message(&message, 1, PlayerId::decode)?.unwrap_or_default(),
        })
    }
}

/// `AcceptFriendRequestResponse.Status`.
impl AcceptFriendRequestResponse {
    pub const STATUS_UNSPECIFIED: u64 = 0;
    pub const STATUS_OK: u64 = 1;
    pub const STATUS_YOUR_FRIEND_LIST_FULL: u64 = 2;
    pub const STATUS_TARGET_FRIEND_LIST_FULL: u64 = 3;
    pub const STATUS_ALREADY_FRIENDS: u64 = 4;
    pub const STATUS_FRIEND_REQUEST_NOT_FOUND: u64 = 5;
}

/// `AcceptFriendRequestResponse{1: status, 2: offline_friend}`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AcceptFriendRequestResponse {
    pub status: u64,
    pub offline_friend: Option<OfflineFriend>,
}

impl AcceptFriendRequestResponse {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        w.varint(1, self.status);
        put_message!(&mut w, 2, self.offline_friend.as_ref());
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self {
            status: get_u64(&message, 1),
            offline_friend: get_opt_message(&message, 2, OfflineFriend::decode)?,
        })
    }
}

/// `DenyFriendRequestRequest{1: sender_uuid}`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct DenyFriendRequestRequest {
    pub sender_uuid: PlayerId,
}

impl DenyFriendRequestRequest {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        w.message(1, &self.sender_uuid.encode());
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self {
            sender_uuid: get_opt_message(&message, 1, PlayerId::decode)?.unwrap_or_default(),
        })
    }
}

/// `AddFriendPinResponse.Status`.
impl AddFriendPinResponse {
    pub const STATUS_UNSPECIFIED: u64 = 0;
    pub const STATUS_OK: u64 = 1;
    pub const STATUS_FRIEND_ALREADY_PINNED: u64 = 2;
    pub const STATUS_TARGET_IS_NOT_FRIEND: u64 = 3;
    pub const STATUS_TARGET_NOT_FOUND: u64 = 4;
    pub const STATUS_LIMIT_REACHED: u64 = 5;
}

/// `AddFriendPinRequest{1: target_uuid}`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct AddFriendPinRequest {
    pub target_uuid: PlayerId,
}

impl AddFriendPinRequest {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        w.message(1, &self.target_uuid.encode());
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self {
            target_uuid: get_opt_message(&message, 1, PlayerId::decode)?.unwrap_or_default(),
        })
    }
}

/// `AddFriendPinResponse{1: status}`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct AddFriendPinResponse {
    pub status: u64,
}

impl AddFriendPinResponse {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        w.varint(1, self.status);
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self { status: get_u64(&message, 1) })
    }
}

/// `RemoveFriendPinResponse.Status`.
impl RemoveFriendPinResponse {
    pub const STATUS_UNSPECIFIED: u64 = 0;
    pub const STATUS_OK: u64 = 1;
    pub const STATUS_FRIEND_NOT_PINNED: u64 = 2;
    pub const STATUS_TARGET_IS_NOT_FRIEND: u64 = 3;
    pub const STATUS_TARGET_NOT_FOUND: u64 = 4;
}

/// `RemoveFriendPinRequest{1: target_uuid}`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct RemoveFriendPinRequest {
    pub target_uuid: PlayerId,
}

impl RemoveFriendPinRequest {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        w.message(1, &self.target_uuid.encode());
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self {
            target_uuid: get_opt_message(&message, 1, PlayerId::decode)?.unwrap_or_default(),
        })
    }
}

/// `RemoveFriendPinResponse{1: status}`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct RemoveFriendPinResponse {
    pub status: u64,
}

impl RemoveFriendPinResponse {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        w.varint(1, self.status);
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self { status: get_u64(&message, 1) })
    }
}

/// `SetLastSeenVisibilityRequest{1: visibility}`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SetLastSeenVisibilityRequest {
    pub visibility: LastSeenVisibility,
}

impl SetLastSeenVisibilityRequest {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        w.varint(1, self.visibility.as_enum());
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self { visibility: LastSeenVisibility::from_enum(get_u64(&message, 1)) })
    }
}

/// `SetCountryFlagVisibilityRequest{1: visibility}`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SetCountryFlagVisibilityRequest {
    pub visibility: CountryFlagVisibility,
}

impl SetCountryFlagVisibilityRequest {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        w.varint(1, self.visibility.as_enum());
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self { visibility: CountryFlagVisibility::from_enum(get_u64(&message, 1)) })
    }
}

/// `SetGroupChatInvitePrivacyRequest{1: privacy}`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SetGroupChatInvitePrivacyRequest {
    pub privacy: GroupChatInvitePrivacy,
}

impl SetGroupChatInvitePrivacyRequest {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        w.varint(1, self.privacy.as_enum());
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self { privacy: GroupChatInvitePrivacy::from_enum(get_u64(&message, 1)) })
    }
}

// ---------------------------------------------------------------------------
// Friend pushes
// ---------------------------------------------------------------------------

/// `FriendStatusPush` oneof `friend`: 1 online, 2 offline.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FriendStatusPush {
    OnlineFriend(OnlineFriend),
    OfflineFriend(OfflineFriend),
}

impl FriendStatusPush {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        match self {
            FriendStatusPush::OnlineFriend(friend) => w.message(1, &friend.encode()),
            FriendStatusPush::OfflineFriend(friend) => w.message(2, &friend.encode()),
        };
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        if let Some(friend) = get_opt_message(&message, 1, OnlineFriend::decode)? {
            return Ok(FriendStatusPush::OnlineFriend(friend));
        }
        if let Some(friend) = get_opt_message(&message, 2, OfflineFriend::decode)? {
            return Ok(FriendStatusPush::OfflineFriend(friend));
        }
        Err(ProtoError::WrongWireType {
            field: 1,
            expected: "online_friend or offline_friend",
        })
    }

    pub fn player(&self) -> &PlayerRef {
        match self {
            FriendStatusPush::OnlineFriend(friend) => &friend.player,
            FriendStatusPush::OfflineFriend(friend) => &friend.player,
        }
    }
}

/// `FriendRadioInfoPush{1: friend_uuid, 2: radio_info}`.
///
/// `lunarclient.common.v1.RadioInfo` is modelled by the radio family; the
/// payload is kept as bounded bytes here and re-encoded verbatim.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FriendRadioInfoPush {
    pub friend_uuid: PlayerId,
    pub radio_info: Vec<u8>,
}

impl FriendRadioInfoPush {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        w.message(1, &self.friend_uuid.encode());
        if !self.radio_info.is_empty() {
            w.bytes(2, &self.radio_info);
        }
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self {
            friend_uuid: get_opt_message(&message, 1, PlayerId::decode)?.unwrap_or_default(),
            radio_info: message.bytes(2)?.unwrap_or_default().to_vec(),
        })
    }
}

/// `FriendRemovedYouPush{1: friend_uuid}`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct FriendRemovedYouPush {
    pub friend_uuid: PlayerId,
}

impl FriendRemovedYouPush {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        w.message(1, &self.friend_uuid.encode());
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self {
            friend_uuid: get_opt_message(&message, 1, PlayerId::decode)?.unwrap_or_default(),
        })
    }
}

/// `FriendRequestReceivedPush{1: sender, 3: sender_logo_color,
/// 4: sender_plus_color, 5: sender_rank_name, 6: sender_badge_id}`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FriendRequestReceivedPush {
    pub sender: PlayerRef,
    pub sender_logo_color: Option<Color>,
    pub sender_plus_color: Option<Color>,
    pub sender_rank_name: String,
    pub sender_badge_id: i32,
}

impl FriendRequestReceivedPush {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        w.message(1, &self.sender.encode());
        put_message!(&mut w, 3, self.sender_logo_color.as_ref());
        put_message!(&mut w, 4, self.sender_plus_color.as_ref());
        put_string(&mut w, 5, &self.sender_rank_name);
        w.int32(6, self.sender_badge_id);
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self {
            sender: get_opt_message(&message, 1, PlayerRef::decode)?.unwrap_or_default(),
            sender_logo_color: get_opt_message(&message, 3, Color::decode)?,
            sender_plus_color: get_opt_message(&message, 4, Color::decode)?,
            sender_rank_name: get_string(&message, 5)?,
            sender_badge_id: get_i32(&message, 6),
        })
    }
}

/// `FriendRequestAcceptedPush{2: new_friend}`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FriendRequestAcceptedPush {
    pub new_friend: PlayerRef,
}

impl FriendRequestAcceptedPush {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        w.message(2, &self.new_friend.encode());
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self {
            new_friend: get_opt_message(&message, 2, PlayerRef::decode)?.unwrap_or_default(),
        })
    }
}

/// `FriendRequestDeniedPush{1: denier_uuid}`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct FriendRequestDeniedPush {
    pub denier_uuid: PlayerId,
}

impl FriendRequestDeniedPush {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        w.message(1, &self.denier_uuid.encode());
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self {
            denier_uuid: get_opt_message(&message, 1, PlayerId::decode)?.unwrap_or_default(),
        })
    }
}

/// `FriendRequestCanceledPush{1: sender_uuid}`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct FriendRequestCanceledPush {
    pub sender_uuid: PlayerId,
}

impl FriendRequestCanceledPush {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        w.message(1, &self.sender_uuid.encode());
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self {
            sender_uuid: get_opt_message(&message, 1, PlayerId::decode)?.unwrap_or_default(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn player_id_round_trips_and_prints_uuid() {
        let id = PlayerId::new(0x0123456789abcdef, 0xfedcba9876543210);
        assert_eq!(PlayerId::decode(&id.encode()).unwrap(), id);
        assert_eq!(id.to_uuid_string(), "01234567-89ab-cdef-fedc-ba9876543210");
        assert_eq!(PlayerId::decode(&[]).unwrap(), PlayerId::default());
    }

    #[test]
    fn online_friend_round_trips() {
        let friend = OnlineFriend {
            player: PlayerRef::new(PlayerId::new(1, 2), "killywilly"),
            status: FriendStatus::Away,
            location: Some(FriendLocation::PublicServer(PublicServer {
                name: "lunar.gg".into(),
                primary_address: "play.lunar.gg".into(),
                ..Default::default()
            })),
            minecraft_version: Some(GameVersion {
                enum_name: "1.8.9".into(),
                version_type: GameVersion::TYPE_RELEASE,
                id: "1.8.9".into(),
            }),
            just_came_online: true,
            hosted_world_joinability: 1,
            is_radio_premium: true,
            rank_name: "Plus".into(),
            country_code: "US".into(),
            badge_id: 7,
            ..Default::default()
        };
        assert_eq!(OnlineFriend::decode(&friend.encode()).unwrap(), friend);
    }

    #[test]
    fn friend_location_variants_round_trip() {
        let variants = [
            FriendLocation::PublicServer(PublicServer::default()),
            FriendLocation::PrivateServer,
            FriendLocation::LocalServer(LocalServer::default()),
            FriendLocation::SinglePlayer,
            FriendLocation::MinecraftRealms,
            FriendLocation::InMenus,
            FriendLocation::InLauncher,
            FriendLocation::HostedWorld(HostedWorld::default()),
            FriendLocation::ReplayWorld,
            FriendLocation::InGame(InGame::default()),
            FriendLocation::RewindWorld,
        ];
        for variant in variants {
            assert_eq!(FriendLocation::decode(&variant.encode()).unwrap(), variant);
        }
        assert!(FriendLocation::decode(&[]).is_err());
    }

    #[test]
    fn friend_login_response_round_trips() {
        let response = LoginResponse {
            current_status: FriendStatus::Online,
            offline_friends: vec![OfflineFriend::default()],
            allow_friend_requests: true,
            outbound_friend_add_requests: vec![FriendRequest::default()],
            inbound_friend_add_requests: vec![FriendRequest::default()],
            pinned_friends: vec![PlayerId::new(3, 4)],
            last_seen_visibility: LastSeenVisibility::Friends,
            country_flag_visibility: CountryFlagVisibility::Noone,
            online_friends: vec![OnlineFriend::default()],
            user_created_at: Some(Timestamp::new(100, 0)),
        };
        assert_eq!(LoginResponse::decode(&response.encode()).unwrap(), response);
    }

    #[test]
    fn friend_request_response_statuses_are_named() {
        let response = SendFriendRequestResponse {
            status: SendFriendRequestResponse::STATUS_ALREADY_FRIENDS,
            target: Some(PlayerRef::new(PlayerId::new(9, 9), "someone")),
            ..Default::default()
        };
        let decoded = SendFriendRequestResponse::decode(&response.encode()).unwrap();
        assert_eq!(decoded.status, SendFriendRequestResponse::STATUS_ALREADY_FRIENDS);
        assert_eq!(decoded.target.unwrap().username, "someone");

        let accept = AcceptFriendRequestResponse {
            status: AcceptFriendRequestResponse::STATUS_OK,
            offline_friend: Some(OfflineFriend::default()),
        };
        assert_eq!(AcceptFriendRequestResponse::decode(&accept.encode()).unwrap(), accept);
    }

    #[test]
    fn friend_status_push_requires_a_variant() {
        let push = FriendStatusPush::OnlineFriend(OnlineFriend::default());
        assert_eq!(FriendStatusPush::decode(&push.encode()).unwrap(), push);
        let offline = FriendStatusPush::OfflineFriend(OfflineFriend::default());
        assert_eq!(FriendStatusPush::decode(&offline.encode()).unwrap(), offline);
        assert!(FriendStatusPush::decode(&[]).is_err());
    }

    #[test]
    fn friend_pushes_round_trip() {
        let received = FriendRequestReceivedPush {
            sender: PlayerRef::new(PlayerId::new(5, 6), "sender"),
            sender_rank_name: "MVP".into(),
            sender_badge_id: 2,
            ..Default::default()
        };
        assert_eq!(
            FriendRequestReceivedPush::decode(&received.encode()).unwrap(),
            received
        );
        let accepted = FriendRequestAcceptedPush {
            new_friend: PlayerRef::new(PlayerId::new(7, 8), "friend"),
        };
        assert_eq!(
            FriendRequestAcceptedPush::decode(&accepted.encode()).unwrap(),
            accepted
        );
        let removed = FriendRemovedYouPush { friend_uuid: PlayerId::new(9, 10) };
        assert_eq!(FriendRemovedYouPush::decode(&removed.encode()).unwrap(), removed);
    }

    #[test]
    fn malformed_friend_frames_fail_closed() {
        for frame in [&[0xff, 0xff][..], &[0x0a, 0x7f, 0x01][..]] {
            assert!(LoginResponse::decode(frame).is_err(), "{frame:?}");
            assert!(FriendStatusPush::decode(frame).is_err(), "{frame:?}");
        }
        // A push with no variant is refused, not defaulted.
        assert!(FriendStatusPush::decode(&[]).is_err());
        // A field with the wrong wire type is refused where it is required.
        assert!(FriendRequest::decode(&[0x08, 0x01]).is_err());
    }
}
