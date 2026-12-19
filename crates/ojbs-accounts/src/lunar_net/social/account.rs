//! The smaller social families: chat, notifications, socials, subscription and
//! settings.
//!
//! - `lunarclient.websocket.chat.v1` - direct chat send/receive.
//! - `lunarclient.websocket.notification.v1` - the notification inbox and its
//!   display/removal pushes.
//! - `lunarclient.websocket.socials.v1` - linked social accounts and visibility.
//! - `lunarclient.websocket.subscription.v1` - per-player cosmetic/radio pushes.
//! - `lunarclient.websocket.setting.v1` - launcher/client setting updates.
//!
//! The subscription response embeds `cosmetic.v2.PlayerCosmeticsPushV2` and
//! `radio.v1.PlayerRadioPush`; both are modelled here because they are part of
//! the subscription payload. `google.protobuf.Struct` inside
//! `EquippedCosmetic.geckolib_metadata` stays opaque bytes: it is schemaless by
//! definition.

use crate::lunar_net::proto::{ProtoError, ProtoMessage, ProtoWriter, Timestamp};

use super::common::{
    empty_message, get_bool, get_i32, get_opt_message, get_repeated, get_string, get_u64,
    proto_enum, put_message, put_string, Color, PlayerId, UserSocial,
};

// ---------------------------------------------------------------------------
// Chat
// ---------------------------------------------------------------------------

/// `SendChatRequest{1: target_uuid, 2: chat_message}`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SendChatRequest {
    pub target_uuid: PlayerId,
    pub chat_message: String,
}

impl SendChatRequest {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        w.message(1, &self.target_uuid.encode());
        put_string(&mut w, 2, &self.chat_message);
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self {
            target_uuid: get_opt_message(&message, 1, PlayerId::decode)?.unwrap_or_default(),
            chat_message: get_string(&message, 2)?,
        })
    }
}

empty_message!(SendChatResponse, "`SendChatResponse{}`.");

/// `ReceiveChatPush{1: sender_uuid, 2: chat_message}`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ReceiveChatPush {
    pub sender_uuid: PlayerId,
    pub chat_message: String,
}

impl ReceiveChatPush {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        w.message(1, &self.sender_uuid.encode());
        put_string(&mut w, 2, &self.chat_message);
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self {
            sender_uuid: get_opt_message(&message, 1, PlayerId::decode)?.unwrap_or_default(),
            chat_message: get_string(&message, 2)?,
        })
    }
}

// ---------------------------------------------------------------------------
// Notifications
// ---------------------------------------------------------------------------

proto_enum! {
    /// `Notification.NotificationType`.
    NotificationType {
        Unspecified = 0,
        Announcement = 1,
        FriendRequest = 2,
        Purchase = 3,
        Gift = 4,
        General = 5,
        NowFriends = 6,
        Promotion = 7,
    }
}

/// `Notification{1: id, 2: title, 3: type, 4: sent_at, 5: read_at, 6: metadata}`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Notification {
    pub id: PlayerId,
    pub title: String,
    pub notification_type: NotificationType,
    pub sent_at: Option<Timestamp>,
    pub read_at: Option<Timestamp>,
    pub metadata: String,
}

impl Notification {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        w.message(1, &self.id.encode());
        put_string(&mut w, 2, &self.title);
        w.varint(3, self.notification_type.as_enum());
        put_message!(&mut w, 4, self.sent_at.as_ref());
        put_message!(&mut w, 5, self.read_at.as_ref());
        put_string(&mut w, 6, &self.metadata);
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self {
            id: get_opt_message(&message, 1, PlayerId::decode)?.unwrap_or_default(),
            title: get_string(&message, 2)?,
            notification_type: NotificationType::from_enum(get_u64(&message, 3)),
            sent_at: get_opt_message(&message, 4, Timestamp::decode)?,
            read_at: get_opt_message(&message, 5, Timestamp::decode)?,
            metadata: get_string(&message, 6)?,
        })
    }

    pub fn is_read(&self) -> bool {
        self.read_at.is_some()
    }
}

/// `DisplayNotificationPush{1: notification_title, 2: notification_message}`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DisplayNotificationPush {
    pub notification_title: String,
    pub notification_message: String,
}

impl DisplayNotificationPush {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        put_string(&mut w, 1, &self.notification_title);
        put_string(&mut w, 2, &self.notification_message);
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self {
            notification_title: get_string(&message, 1)?,
            notification_message: get_string(&message, 2)?,
        })
    }
}

/// `DisplayChatMessagePush{1: chat_message}`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DisplayChatMessagePush {
    pub chat_message: String,
}

impl DisplayChatMessagePush {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        put_string(&mut w, 1, &self.chat_message);
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self { chat_message: get_string(&message, 1)? })
    }
}

/// `NewNotificationPush{1: notification}`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct NewNotificationPush {
    pub notification: Option<Notification>,
}

impl NewNotificationPush {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        put_message!(&mut w, 1, self.notification.as_ref());
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self { notification: get_opt_message(&message, 1, Notification::decode)? })
    }
}

/// `RemoveNotificationPush{1: id}`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct RemoveNotificationPush {
    pub id: PlayerId,
}

impl RemoveNotificationPush {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        w.message(1, &self.id.encode());
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self {
            id: get_opt_message(&message, 1, PlayerId::decode)?.unwrap_or_default(),
        })
    }
}

empty_message!(OpenNotificationResponse, "`OpenNotificationResponse{}`.");

/// `OpenNotificationRequest{1: notification_id}`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct OpenNotificationRequest {
    pub notification_id: PlayerId,
}

impl OpenNotificationRequest {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        w.message(1, &self.notification_id.encode());
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self {
            notification_id: get_opt_message(&message, 1, PlayerId::decode)?
                .unwrap_or_default(),
        })
    }
}

/// `OpenAlertRequest{1: alert_id}`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct OpenAlertRequest {
    pub alert_id: i32,
}

impl OpenAlertRequest {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        w.int32(1, self.alert_id);
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self { alert_id: message.int32(1).unwrap_or(0) })
    }
}

empty_message!(OpenAlertResponse, "`OpenAlertResponse{}`.");
empty_message!(NotificationLoginRequest, "`LoginRequest{}` for the notification service.");

/// `LoginResponse{1: notifications}`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct NotificationLoginResponse {
    pub notifications: Vec<Notification>,
}

impl NotificationLoginResponse {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        for notification in &self.notifications {
            w.message(1, &notification.encode());
        }
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self { notifications: get_repeated(&message, 1, Notification::decode)? })
    }
}

/// `DeleteNotificationRequest{1: notification_id}`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct DeleteNotificationRequest {
    pub notification_id: PlayerId,
}

impl DeleteNotificationRequest {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        w.message(1, &self.notification_id.encode());
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self {
            notification_id: get_opt_message(&message, 1, PlayerId::decode)?
                .unwrap_or_default(),
        })
    }
}

empty_message!(
    DeleteNotificationResponse,
    "`DeleteNotificationResponse{}`."
);
empty_message!(
    MarkAllNotificationsAsReadRequest,
    "`MarkAllNotificationsAsReadRequest{}`."
);
empty_message!(
    MarkAllNotificationsAsReadResponse,
    "`MarkAllNotificationsAsReadResponse{}`."
);

// ---------------------------------------------------------------------------
// Socials
// ---------------------------------------------------------------------------

proto_enum! {
    /// `SocialsVisibility`.
    SocialsVisibility {
        Unspecified = 0,
        Friends = 1,
        Noone = 2,
        Everyone = 3,
    }
}

/// `LinkedSocialCommunity{1: is_member, 2: joined_at, 3: left_at, 4: has_flair}`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LinkedSocialCommunity {
    pub is_member: bool,
    pub joined_at: Option<Timestamp>,
    pub left_at: Option<Timestamp>,
    pub has_flair: bool,
}

impl LinkedSocialCommunity {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        w.bool(1, self.is_member);
        put_message!(&mut w, 2, self.joined_at.as_ref());
        put_message!(&mut w, 3, self.left_at.as_ref());
        w.bool(4, self.has_flair);
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self {
            is_member: get_bool(&message, 1),
            joined_at: get_opt_message(&message, 2, Timestamp::decode)?,
            left_at: get_opt_message(&message, 3, Timestamp::decode)?,
            has_flair: get_bool(&message, 4),
        })
    }
}

/// `LinkedSocial{1: social, 2: linked_at, 3: community}`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LinkedSocial {
    pub social: Option<UserSocial>,
    pub linked_at: Option<Timestamp>,
    pub community: Option<LinkedSocialCommunity>,
}

impl LinkedSocial {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        put_message!(&mut w, 1, self.social.as_ref());
        put_message!(&mut w, 2, self.linked_at.as_ref());
        put_message!(&mut w, 3, self.community.as_ref());
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self {
            social: get_opt_message(&message, 1, UserSocial::decode)?,
            linked_at: get_opt_message(&message, 2, Timestamp::decode)?,
            community: get_opt_message(&message, 3, LinkedSocialCommunity::decode)?,
        })
    }
}

empty_message!(SocialsLoginRequest, "`LoginRequest{}` for the socials service.");

/// `LoginResponse{1: linked_socials, 2: socials_visibility}`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SocialsLoginResponse {
    pub linked_socials: Vec<LinkedSocial>,
    pub socials_visibility: SocialsVisibility,
}

impl SocialsLoginResponse {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        for social in &self.linked_socials {
            w.message(1, &social.encode());
        }
        w.varint(2, self.socials_visibility.as_enum());
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self {
            linked_socials: get_repeated(&message, 1, LinkedSocial::decode)?,
            socials_visibility: SocialsVisibility::from_enum(get_u64(&message, 2)),
        })
    }
}

/// `SetSocialsVisibilityRequest{1: visibility}`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SetSocialsVisibilityRequest {
    pub visibility: SocialsVisibility,
}

impl SetSocialsVisibilityRequest {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        w.varint(1, self.visibility.as_enum());
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self { visibility: SocialsVisibility::from_enum(get_u64(&message, 1)) })
    }
}

empty_message!(
    SetSocialsVisibilityResponse,
    "`SetSocialsVisibilityResponse{}`."
);

/// `UnlinkSocialRequest{1: platform}`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct UnlinkSocialRequest {
    pub platform: u64,
}

impl UnlinkSocialRequest {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        w.varint(1, self.platform);
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self { platform: get_u64(&message, 1) })
    }
}

/// `UnlinkSocialResponse.Status`.
impl UnlinkSocialResponse {
    pub const STATUS_UNSPECIFIED: u64 = 0;
    pub const STATUS_OK: u64 = 1;
    pub const STATUS_TARGET_NOT_LINKED: u64 = 2;
}

/// `UnlinkSocialResponse{1: status, 2: platform}`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct UnlinkSocialResponse {
    pub status: u64,
    pub platform: u64,
}

impl UnlinkSocialResponse {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        w.varint(1, self.status);
        w.varint(2, self.platform);
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self { status: get_u64(&message, 1), platform: get_u64(&message, 2) })
    }
}

empty_message!(RefreshSocialsPush, "`RefreshSocialsPush{}`.");

// ---------------------------------------------------------------------------
// Subscription
// ---------------------------------------------------------------------------

/// `SubscribeV2Request{1: target_uuids}`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SubscribeV2Request {
    pub target_uuids: Vec<PlayerId>,
}

impl SubscribeV2Request {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        for id in &self.target_uuids {
            w.message(1, &id.encode());
        }
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self { target_uuids: get_repeated(&message, 1, PlayerId::decode)? })
    }
}

/// `EquippedCosmetic{1: cosmetic_id, 2: geckolib_metadata (opaque Struct),
/// 3: cloth_cloak, 4-8: show_over_* flags, 9: hat_height_offset float,
/// 10: flip_arm}`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct EquippedCosmetic {
    pub cosmetic_id: i32,
    /// `google.protobuf.Struct` is schemaless; kept as bounded wire bytes.
    pub geckolib_metadata: Vec<u8>,
    pub cloth_cloak: bool,
    pub show_over_skin_layer: bool,
    pub show_over_helmet: bool,
    pub show_over_chestplate: bool,
    pub show_over_leggings: bool,
    pub show_over_boots: bool,
    pub hat_height_offset: f32,
    pub flip_arm: bool,
}

impl EquippedCosmetic {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        w.int32(1, self.cosmetic_id);
        if !self.geckolib_metadata.is_empty() {
            w.bytes(2, &self.geckolib_metadata);
        }
        w.bool(3, self.cloth_cloak);
        w.bool(4, self.show_over_skin_layer);
        w.bool(5, self.show_over_helmet);
        w.bool(6, self.show_over_chestplate);
        w.bool(7, self.show_over_leggings);
        w.bool(8, self.show_over_boots);
        w.fixed32_f32(9, self.hat_height_offset);
        w.bool(10, self.flip_arm);
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self {
            cosmetic_id: get_i32(&message, 1),
            geckolib_metadata: message.bytes(2)?.unwrap_or_default().to_vec(),
            cloth_cloak: get_bool(&message, 3),
            show_over_skin_layer: get_bool(&message, 4),
            show_over_helmet: get_bool(&message, 5),
            show_over_chestplate: get_bool(&message, 6),
            show_over_leggings: get_bool(&message, 7),
            show_over_boots: get_bool(&message, 8),
            hat_height_offset: message.get(9).and_then(|value| match value {
                crate::lunar_net::proto::ProtoValue::Fixed32(bytes) => {
                    Some(f32::from_le_bytes(*bytes))
                }
                _ => None,
            }).unwrap_or(0.0),
            flip_arm: get_bool(&message, 10),
        })
    }
}

/// `EquipCondition` oneof `condition` (fields 1-10); only the discriminant and
/// small payload are needed to describe the condition.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EquipCondition {
    Dimension(String),
    Weather(u64),
    BiomeTemperature(u64),
    PassengerOfEntity(String),
    MovementState(u64),
    InLiquid(u64),
    RadioPlaying,
    OnFire,
    Server(String),
    Time(u64),
}

impl EquipCondition {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        match self {
            EquipCondition::Dimension(value) => {
                let mut inner = ProtoWriter::new();
                inner.string(1, value);
                w.message(1, inner.as_bytes());
            }
            EquipCondition::Weather(value) => {
                let mut inner = ProtoWriter::new();
                inner.varint(1, *value);
                w.message(2, inner.as_bytes());
            }
            EquipCondition::BiomeTemperature(value) => {
                let mut inner = ProtoWriter::new();
                inner.varint(1, *value);
                w.message(3, inner.as_bytes());
            }
            EquipCondition::PassengerOfEntity(value) => {
                let mut inner = ProtoWriter::new();
                inner.string(1, value);
                w.message(4, inner.as_bytes());
            }
            EquipCondition::MovementState(value) => {
                let mut inner = ProtoWriter::new();
                inner.varint(1, *value);
                w.message(5, inner.as_bytes());
            }
            EquipCondition::InLiquid(value) => {
                let mut inner = ProtoWriter::new();
                inner.varint(1, *value);
                w.message(6, inner.as_bytes());
            }
            EquipCondition::RadioPlaying => {
                w.message(7, &[]);
            }
            EquipCondition::OnFire => {
                w.message(8, &[]);
            }
            EquipCondition::Server(value) => {
                let mut inner = ProtoWriter::new();
                inner.string(1, value);
                w.message(9, inner.as_bytes());
            }
            EquipCondition::Time(value) => {
                let mut inner = ProtoWriter::new();
                inner.varint(1, *value);
                w.message(10, inner.as_bytes());
            }
        }
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        if let Some(inner) = get_opt_message(&message, 1, ProtoMessage::decode)? {
            return Ok(EquipCondition::Dimension(get_string(&inner, 1)?));
        }
        if let Some(inner) = get_opt_message(&message, 2, ProtoMessage::decode)? {
            return Ok(EquipCondition::Weather(get_u64(&inner, 1)));
        }
        if let Some(inner) = get_opt_message(&message, 3, ProtoMessage::decode)? {
            return Ok(EquipCondition::BiomeTemperature(get_u64(&inner, 1)));
        }
        if let Some(inner) = get_opt_message(&message, 4, ProtoMessage::decode)? {
            return Ok(EquipCondition::PassengerOfEntity(get_string(&inner, 1)?));
        }
        if let Some(inner) = get_opt_message(&message, 5, ProtoMessage::decode)? {
            return Ok(EquipCondition::MovementState(get_u64(&inner, 1)));
        }
        if let Some(inner) = get_opt_message(&message, 6, ProtoMessage::decode)? {
            return Ok(EquipCondition::InLiquid(get_u64(&inner, 1)));
        }
        if message.bytes(7)?.is_some() {
            return Ok(EquipCondition::RadioPlaying);
        }
        if message.bytes(8)?.is_some() {
            return Ok(EquipCondition::OnFire);
        }
        if let Some(inner) = get_opt_message(&message, 9, ProtoMessage::decode)? {
            return Ok(EquipCondition::Server(get_string(&inner, 1)?));
        }
        if let Some(inner) = get_opt_message(&message, 10, ProtoMessage::decode)? {
            return Ok(EquipCondition::Time(get_u64(&inner, 1)));
        }
        Err(ProtoError::WrongWireType { field: 1, expected: "an EquipCondition" })
    }
}

/// `PlayerCosmeticsPushV2.ConditionalCosmetics{1: equip_condition, 2: cosmetics}`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ConditionalCosmetics {
    pub equip_condition: Option<EquipCondition>,
    pub cosmetics: Vec<EquippedCosmetic>,
}

impl ConditionalCosmetics {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        if let Some(condition) = &self.equip_condition {
            w.message(1, &condition.encode());
        }
        for cosmetic in &self.cosmetics {
            w.message(2, &cosmetic.encode());
        }
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self {
            equip_condition: get_opt_message(&message, 1, EquipCondition::decode)?,
            cosmetics: get_repeated(&message, 2, EquippedCosmetic::decode)?,
        })
    }
}

/// `PlayerCosmeticsPushV2{1: player_uuid, 2: logo_color, 3: logo_always_show,
/// 4: plus_color, 5: conditional_cosmetics, 6: default_cosmetics, 7: badge_id,
/// 8: outfit_uuid}`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PlayerCosmeticsPushV2 {
    pub player_uuid: PlayerId,
    pub logo_color: Option<Color>,
    pub logo_always_show: bool,
    pub plus_color: Option<Color>,
    pub conditional_cosmetics: Vec<ConditionalCosmetics>,
    pub default_cosmetics: Vec<EquippedCosmetic>,
    pub badge_id: i32,
    pub outfit_uuid: Option<PlayerId>,
}

impl Eq for PlayerCosmeticsPushV2 {}

impl PlayerCosmeticsPushV2 {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        w.message(1, &self.player_uuid.encode());
        put_message!(&mut w, 2, self.logo_color.as_ref());
        w.bool(3, self.logo_always_show);
        put_message!(&mut w, 4, self.plus_color.as_ref());
        for conditional in &self.conditional_cosmetics {
            w.message(5, &conditional.encode());
        }
        for cosmetic in &self.default_cosmetics {
            w.message(6, &cosmetic.encode());
        }
        w.int32(7, self.badge_id);
        if let Some(outfit) = &self.outfit_uuid {
            w.message(8, &outfit.encode());
        }
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self {
            player_uuid: get_opt_message(&message, 1, PlayerId::decode)?.unwrap_or_default(),
            logo_color: get_opt_message(&message, 2, Color::decode)?,
            logo_always_show: get_bool(&message, 3),
            plus_color: get_opt_message(&message, 4, Color::decode)?,
            conditional_cosmetics: get_repeated(&message, 5, ConditionalCosmetics::decode)?,
            default_cosmetics: get_repeated(&message, 6, EquippedCosmetic::decode)?,
            badge_id: get_i32(&message, 7),
            outfit_uuid: get_opt_message(&message, 8, PlayerId::decode)?,
        })
    }
}

/// `PlayerRadioPush{1: player_uuid, 2: radio_playing}`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PlayerRadioPush {
    pub player_uuid: PlayerId,
    pub radio_playing: bool,
}

impl PlayerRadioPush {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        w.message(1, &self.player_uuid.encode());
        w.bool(2, self.radio_playing);
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self {
            player_uuid: get_opt_message(&message, 1, PlayerId::decode)?.unwrap_or_default(),
            radio_playing: get_bool(&message, 2),
        })
    }
}

/// `SubscribeV2Response{1: cosmetic_pushes, 2: radio_pushes}`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SubscribeV2Response {
    pub cosmetic_pushes: Vec<PlayerCosmeticsPushV2>,
    pub radio_pushes: Vec<PlayerRadioPush>,
}

impl SubscribeV2Response {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        for push in &self.cosmetic_pushes {
            w.message(1, &push.encode());
        }
        for push in &self.radio_pushes {
            w.message(2, &push.encode());
        }
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self {
            cosmetic_pushes: get_repeated(&message, 1, PlayerCosmeticsPushV2::decode)?,
            radio_pushes: get_repeated(&message, 2, PlayerRadioPush::decode)?,
        })
    }
}

/// `UnsubscribeRequest{1: target_uuids}`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct UnsubscribeRequest {
    pub target_uuids: Vec<PlayerId>,
}

impl UnsubscribeRequest {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        for id in &self.target_uuids {
            w.message(1, &id.encode());
        }
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self { target_uuids: get_repeated(&message, 1, PlayerId::decode)? })
    }
}

empty_message!(UnsubscribeResponse, "`UnsubscribeResponse{}`.");

// ---------------------------------------------------------------------------
// Settings
// ---------------------------------------------------------------------------

/// `UpdateLauncherSettingRequest.Initiator` / `UpdateClientSettingRequest.Initiator`.
pub const SETTING_INITIATOR_UNSPECIFIED: u64 = 0;
pub const SETTING_INITIATOR_RESET: u64 = 1;
pub const SETTING_INITIATOR_SET: u64 = 2;

/// `setting.v1.LauncherSetting` / `ClientSetting`:
/// `{1: id, 2: value Any, 3: changed_value, 4: default_value}`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SettingEntry {
    pub id: String,
    pub value: Option<crate::lunar_net::proto::AnyMessage>,
    pub changed_value: bool,
    pub default_value: bool,
}

impl SettingEntry {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        put_string(&mut w, 1, &self.id);
        if let Some(value) = &self.value {
            w.message(2, &value.encode());
        }
        w.bool(3, self.changed_value);
        w.bool(4, self.default_value);
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self {
            id: get_string(&message, 1)?,
            value: get_opt_message(&message, 2, crate::lunar_net::proto::AnyMessage::decode)?,
            changed_value: get_bool(&message, 3),
            default_value: get_bool(&message, 4),
        })
    }
}

/// `UpdateLauncherSettingRequest{1: setting, 2: initiator}`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct UpdateLauncherSettingRequest {
    pub setting: Option<SettingEntry>,
    pub initiator: u64,
}

impl UpdateLauncherSettingRequest {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        put_message!(&mut w, 1, self.setting.as_ref());
        w.varint(2, self.initiator);
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self {
            setting: get_opt_message(&message, 1, SettingEntry::decode)?,
            initiator: get_u64(&message, 2),
        })
    }
}

empty_message!(
    UpdateLauncherSettingResponse,
    "`UpdateLauncherSettingResponse{}`."
);

/// `UpdateClientSettingRequest{1: setting, 2: initiator}`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct UpdateClientSettingRequest {
    pub setting: Option<SettingEntry>,
    pub initiator: u64,
}

impl UpdateClientSettingRequest {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        put_message!(&mut w, 1, self.setting.as_ref());
        w.varint(2, self.initiator);
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self {
            setting: get_opt_message(&message, 1, SettingEntry::decode)?,
            initiator: get_u64(&message, 2),
        })
    }
}

empty_message!(
    UpdateClientSettingResponse,
    "`UpdateClientSettingResponse{}`."
);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chat_messages_round_trip() {
        let send = SendChatRequest {
            target_uuid: PlayerId::new(1, 2),
            chat_message: "hello".into(),
        };
        assert_eq!(SendChatRequest::decode(&send.encode()).unwrap(), send);
        let receive = ReceiveChatPush {
            sender_uuid: PlayerId::new(3, 4),
            chat_message: "hi back".into(),
        };
        assert_eq!(ReceiveChatPush::decode(&receive.encode()).unwrap(), receive);
        assert_eq!(SendChatResponse::decode(&[]).unwrap(), SendChatResponse);
    }

    #[test]
    fn notification_messages_round_trip() {
        let notification = Notification {
            id: PlayerId::new(1, 2),
            title: "friend request".into(),
            notification_type: NotificationType::FriendRequest,
            sent_at: Some(Timestamp::new(100, 0)),
            read_at: Some(Timestamp::new(200, 0)),
            metadata: "{\"sender\":\"x\"}".into(),
        };
        assert!(notification.is_read());
        assert_eq!(Notification::decode(&notification.encode()).unwrap(), notification);

        let new = NewNotificationPush { notification: Some(notification) };
        assert_eq!(NewNotificationPush::decode(&new.encode()).unwrap(), new);
        let display = DisplayNotificationPush {
            notification_title: "title".into(),
            notification_message: "message".into(),
        };
        assert_eq!(
            DisplayNotificationPush::decode(&display.encode()).unwrap(),
            display
        );
        let chat = DisplayChatMessagePush { chat_message: "line".into() };
        assert_eq!(DisplayChatMessagePush::decode(&chat.encode()).unwrap(), chat);
        let remove = RemoveNotificationPush { id: PlayerId::new(5, 6) };
        assert_eq!(RemoveNotificationPush::decode(&remove.encode()).unwrap(), remove);

        let login = NotificationLoginResponse {
            notifications: vec![Notification::default()],
        };
        assert_eq!(
            NotificationLoginResponse::decode(&login.encode()).unwrap(),
            login
        );
    }

    #[test]
    fn socials_messages_round_trip() {
        let social = LinkedSocial {
            social: Some(UserSocial {
                platform: super::super::common::SOCIAL_PLATFORM_DISCORD,
                username: "user".into(),
                avatar: "https://avatar".into(),
            }),
            linked_at: Some(Timestamp::new(1, 0)),
            community: Some(LinkedSocialCommunity {
                is_member: true,
                joined_at: Some(Timestamp::new(2, 0)),
                left_at: None,
                has_flair: true,
            }),
        };
        assert_eq!(LinkedSocial::decode(&social.encode()).unwrap(), social);

        let login = SocialsLoginResponse {
            linked_socials: vec![social],
            socials_visibility: SocialsVisibility::Friends,
        };
        assert_eq!(SocialsLoginResponse::decode(&login.encode()).unwrap(), login);

        let unlink = UnlinkSocialResponse {
            status: UnlinkSocialResponse::STATUS_TARGET_NOT_LINKED,
            platform: super::super::common::SOCIAL_PLATFORM_DISCORD,
        };
        assert_eq!(UnlinkSocialResponse::decode(&unlink.encode()).unwrap(), unlink);
    }

    #[test]
    fn subscription_messages_round_trip() {
        let subscribe = SubscribeV2Request {
            target_uuids: vec![PlayerId::new(1, 2), PlayerId::new(3, 4)],
        };
        assert_eq!(SubscribeV2Request::decode(&subscribe.encode()).unwrap(), subscribe);

        let response = SubscribeV2Response {
            cosmetic_pushes: vec![PlayerCosmeticsPushV2 {
                player_uuid: PlayerId::new(5, 6),
                logo_color: Some(Color::new(0x00ff00)),
                logo_always_show: true,
                plus_color: Some(Color::new(0xff00ff)),
                conditional_cosmetics: vec![ConditionalCosmetics {
                    equip_condition: Some(EquipCondition::Server("play.example".into())),
                    cosmetics: vec![EquippedCosmetic {
                        cosmetic_id: 42,
                        hat_height_offset: 0.25,
                        ..Default::default()
                    }],
                }],
                default_cosmetics: vec![EquippedCosmetic::default()],
                badge_id: 3,
                outfit_uuid: Some(PlayerId::new(7, 8)),
            }],
            radio_pushes: vec![PlayerRadioPush {
                player_uuid: PlayerId::new(9, 10),
                radio_playing: true,
            }],
        };
        assert_eq!(SubscribeV2Response::decode(&response.encode()).unwrap(), response);

        let unsubscribe = UnsubscribeRequest { target_uuids: vec![PlayerId::new(11, 12)] };
        assert_eq!(
            UnsubscribeRequest::decode(&unsubscribe.encode()).unwrap(),
            unsubscribe
        );
    }

    #[test]
    fn setting_messages_round_trip() {
        let update = UpdateClientSettingRequest {
            setting: Some(SettingEntry {
                id: "theme".into(),
                value: Some(crate::lunar_net::proto::AnyMessage {
                    type_url: "type.googleapis.com/x.Theme".into(),
                    value: vec![1, 2, 3],
                }),
                changed_value: true,
                default_value: false,
            }),
            initiator: SETTING_INITIATOR_SET,
        };
        assert_eq!(
            UpdateClientSettingRequest::decode(&update.encode()).unwrap(),
            update
        );
        let launcher = UpdateLauncherSettingRequest {
            setting: Some(SettingEntry::default()),
            initiator: SETTING_INITIATOR_RESET,
        };
        assert_eq!(
            UpdateLauncherSettingRequest::decode(&launcher.encode()).unwrap(),
            launcher
        );
    }

    #[test]
    fn malformed_account_frames_fail_closed() {
        for frame in [&[0xff, 0xff][..], &[0x0a, 0x7f, 0x01][..]] {
            assert!(Notification::decode(frame).is_err(), "{frame:?}");
            assert!(SendChatRequest::decode(frame).is_err(), "{frame:?}");
        }
        // Wrong wire type where a message is required.
        assert!(SendChatRequest::decode(&[0x08, 0x01]).is_err());
    }
}
