//! `lunarclient.websocket.conversation.v1`: the messenger models, the
//! `ConversationService` request/response table and every conversation push.
//!
//! Field numbers follow `lunarclient_websocket_conversation_v1_{common,push,service}.proto`.
//! Repeated participant/message lists are decoded through the bounded protobuf
//! codec; the state machine applies its own caps on top.

use crate::lunar_net::proto::{ProtoError, ProtoMessage, ProtoWriter, Timestamp};

use super::common::{
    empty_message, get_bool, get_i32, get_opt_message, get_repeated, get_string, get_u64,
    proto_enum, put_message, put_string, Color, PlayerId, PlayerRef,
};

proto_enum! {
    /// `ConversationType`.
    ConversationType {
        Unspecified = 0,
        Friend = 1,
        GroupChat = 2,
    }
}

proto_enum! {
    /// `ConversationMessageKind`.
    MessageKind {
        Unspecified = 0,
        User = 1,
        System = 2,
    }
}

proto_enum! {
    /// `PreSendAction`.
    PreSendAction {
        Unspecified = 0,
        None = 1,
        Typing = 2,
    }
}

proto_enum! {
    /// `InvitePolicy`.
    InvitePolicy {
        Unspecified = 0,
        Everyone = 1,
        Owner = 2,
    }
}

proto_enum! {
    /// `NamePolicy`.
    NamePolicy {
        Unspecified = 0,
        Everyone = 1,
        Owner = 2,
    }
}

proto_enum! {
    /// `IconPolicy`.
    IconPolicy {
        Unspecified = 0,
        Everyone = 1,
        Owner = 2,
    }
}

proto_enum! {
    /// `MessagePinningPolicy`.
    MessagePinningPolicy {
        Unspecified = 0,
        Everyone = 1,
        Owner = 2,
    }
}

proto_enum! {
    /// `UploadUsage`.
    UploadUsage {
        Unspecified = 0,
        ConversationIcon = 1,
        Chat = 2,
    }
}

// ---------------------------------------------------------------------------
// Common conversation models
// ---------------------------------------------------------------------------

/// `ConversationReference` oneof `target`: 1 friend_uuid, 2 conversation_reference.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ConversationTarget {
    Friend(PlayerId),
    Conversation(PlayerId),
}

impl Default for ConversationTarget {
    fn default() -> Self {
        ConversationTarget::Conversation(PlayerId::default())
    }
}

impl ConversationTarget {
    pub fn id(&self) -> PlayerId {
        match self {
            ConversationTarget::Friend(id) | ConversationTarget::Conversation(id) => *id,
        }
    }
}

/// `ConversationReference`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct ConversationReference {
    pub target: ConversationTarget,
}

impl ConversationReference {
    pub fn friend(id: PlayerId) -> Self {
        Self { target: ConversationTarget::Friend(id) }
    }

    pub fn conversation(id: PlayerId) -> Self {
        Self { target: ConversationTarget::Conversation(id) }
    }

    pub fn id(&self) -> PlayerId {
        self.target.id()
    }

    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        match self.target {
            ConversationTarget::Friend(id) => w.message(1, &id.encode()),
            ConversationTarget::Conversation(id) => w.message(2, &id.encode()),
        };
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        if let Some(id) = get_opt_message(&message, 1, PlayerId::decode)? {
            return Ok(Self { target: ConversationTarget::Friend(id) });
        }
        if let Some(id) = get_opt_message(&message, 2, PlayerId::decode)? {
            return Ok(Self { target: ConversationTarget::Conversation(id) });
        }
        Err(ProtoError::WrongWireType {
            field: 1,
            expected: "friend_uuid or conversation_reference",
        })
    }
}

/// `ConversationParticipant{1..6}`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ConversationParticipant {
    pub player: PlayerRef,
    pub logo_color: Option<Color>,
    pub plus_color: Option<Color>,
    pub rank_name: String,
    pub is_radio_premium: bool,
    pub badge_id: i32,
}

impl ConversationParticipant {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        w.message(1, &self.player.encode());
        put_message!(&mut w, 2, self.logo_color.as_ref());
        put_message!(&mut w, 3, self.plus_color.as_ref());
        put_string(&mut w, 4, &self.rank_name);
        w.bool(5, self.is_radio_premium);
        w.int32(6, self.badge_id);
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self {
            player: get_opt_message(&message, 1, PlayerRef::decode)?.unwrap_or_default(),
            logo_color: get_opt_message(&message, 2, Color::decode)?,
            plus_color: get_opt_message(&message, 3, Color::decode)?,
            rank_name: get_string(&message, 4)?,
            is_radio_premium: get_bool(&message, 5),
            badge_id: get_i32(&message, 6),
        })
    }
}

/// `UserConversationState{1: last_seen_time, 2: unread_count, 3: pinned}`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct UserConversationState {
    pub last_seen_time: Option<Timestamp>,
    pub unread_count: i32,
    pub pinned: bool,
}

impl UserConversationState {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        put_message!(&mut w, 1, self.last_seen_time.as_ref());
        w.int32(2, self.unread_count);
        w.bool(3, self.pinned);
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self {
            last_seen_time: get_opt_message(&message, 1, Timestamp::decode)?,
            unread_count: get_i32(&message, 2),
            pinned: get_bool(&message, 3),
        })
    }
}

/// `ConversationSender` oneof `sender`: 1 player.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ConversationSender {
    pub player: Option<PlayerRef>,
}

impl ConversationSender {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        put_message!(&mut w, 1, self.player.as_ref());
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self { player: get_opt_message(&message, 1, PlayerRef::decode)? })
    }
}

/// `LunarSticker{1: id, 2: url, 3: name}`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LunarSticker {
    pub id: String,
    pub url: String,
    pub name: String,
}

impl LunarSticker {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        put_string(&mut w, 1, &self.id);
        put_string(&mut w, 2, &self.url);
        put_string(&mut w, 3, &self.name);
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self {
            id: get_string(&message, 1)?,
            url: get_string(&message, 2)?,
            name: get_string(&message, 3)?,
        })
    }
}

/// `ConversationImage{1: url}`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ConversationImage {
    pub url: String,
}

impl ConversationImage {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        put_string(&mut w, 1, &self.url);
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self { url: get_string(&message, 1)? })
    }
}

/// `ImageEmbed{1: raw_url, 2: normalized_url, 3: proxied_url, 4: mime_type,
/// 5: width, 6: height, 7: content_length}`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ImageEmbed {
    pub raw_url: String,
    pub normalized_url: String,
    pub proxied_url: String,
    pub mime_type: String,
    pub width: u32,
    pub height: u32,
    pub content_length: u64,
}

impl ImageEmbed {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        put_string(&mut w, 1, &self.raw_url);
        put_string(&mut w, 2, &self.normalized_url);
        put_string(&mut w, 3, &self.proxied_url);
        put_string(&mut w, 4, &self.mime_type);
        w.varint(5, u64::from(self.width));
        w.varint(6, u64::from(self.height));
        w.varint(7, self.content_length);
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self {
            raw_url: get_string(&message, 1)?,
            normalized_url: get_string(&message, 2)?,
            proxied_url: get_string(&message, 3)?,
            mime_type: get_string(&message, 4)?,
            width: get_u64(&message, 5) as u32,
            height: get_u64(&message, 6) as u32,
            content_length: get_u64(&message, 7),
        })
    }
}

/// `OgImage{1: url, 2: width, 3: height, 4: mime_type}`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct OgImage {
    pub url: String,
    pub width: u32,
    pub height: u32,
    pub mime_type: String,
}

impl OgImage {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        put_string(&mut w, 1, &self.url);
        w.varint(2, u64::from(self.width));
        w.varint(3, u64::from(self.height));
        put_string(&mut w, 4, &self.mime_type);
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self {
            url: get_string(&message, 1)?,
            width: get_u64(&message, 2) as u32,
            height: get_u64(&message, 3) as u32,
            mime_type: get_string(&message, 4)?,
        })
    }
}

/// `LinkPreviewEmbed{1..9}`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LinkPreviewEmbed {
    pub raw_url: String,
    pub normalized_url: String,
    pub proxied_url: String,
    pub site_name: String,
    pub title: String,
    pub description: String,
    pub image: Option<OgImage>,
    pub og_type: String,
    pub content_type: String,
}

impl LinkPreviewEmbed {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        put_string(&mut w, 1, &self.raw_url);
        put_string(&mut w, 2, &self.normalized_url);
        put_string(&mut w, 3, &self.proxied_url);
        put_string(&mut w, 4, &self.site_name);
        put_string(&mut w, 5, &self.title);
        put_string(&mut w, 6, &self.description);
        put_message!(&mut w, 7, self.image.as_ref());
        put_string(&mut w, 8, &self.og_type);
        put_string(&mut w, 9, &self.content_type);
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self {
            raw_url: get_string(&message, 1)?,
            normalized_url: get_string(&message, 2)?,
            proxied_url: get_string(&message, 3)?,
            site_name: get_string(&message, 4)?,
            title: get_string(&message, 5)?,
            description: get_string(&message, 6)?,
            image: get_opt_message(&message, 7, OgImage::decode)?,
            og_type: get_string(&message, 8)?,
            content_type: get_string(&message, 9)?,
        })
    }
}

/// `ConversationMessageEmbed` oneof `embed`: 1 image, 2 link_preview; 3 captured_at.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ConversationMessageEmbed {
    pub image: Option<ImageEmbed>,
    pub link_preview: Option<LinkPreviewEmbed>,
    pub captured_at: Option<Timestamp>,
}

impl ConversationMessageEmbed {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        put_message!(&mut w, 1, self.image.as_ref());
        put_message!(&mut w, 2, self.link_preview.as_ref());
        put_message!(&mut w, 3, self.captured_at.as_ref());
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self {
            image: get_opt_message(&message, 1, ImageEmbed::decode)?,
            link_preview: get_opt_message(&message, 2, LinkPreviewEmbed::decode)?,
            captured_at: get_opt_message(&message, 3, Timestamp::decode)?,
        })
    }
}

/// `SystemPinnedMessageEvent{1: pinned_message_id}`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SystemPinnedMessageEvent {
    pub pinned_message_id: PlayerId,
}

impl SystemPinnedMessageEvent {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        w.message(1, &self.pinned_message_id.encode());
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self {
            pinned_message_id: get_opt_message(&message, 1, PlayerId::decode)?
                .unwrap_or_default(),
        })
    }
}

/// `SystemInviteEvent{1: invitees}`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SystemInviteEvent {
    pub invitees: Vec<PlayerRef>,
}

impl SystemInviteEvent {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        for invitee in &self.invitees {
            w.message(1, &invitee.encode());
        }
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self { invitees: get_repeated(&message, 1, PlayerRef::decode)? })
    }
}

/// `SystemLeaveEvent{1: player}`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SystemLeaveEvent {
    pub player: PlayerRef,
}

impl SystemLeaveEvent {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        w.message(1, &self.player.encode());
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self {
            player: get_opt_message(&message, 1, PlayerRef::decode)?.unwrap_or_default(),
        })
    }
}

/// `SystemNameChangeEvent{1: new_name}`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SystemNameChangeEvent {
    pub new_name: String,
}

impl SystemNameChangeEvent {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        put_string(&mut w, 1, &self.new_name);
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self { new_name: get_string(&message, 1)? })
    }
}

/// `SystemIconChangeEvent{1: new_icon_url}`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SystemIconChangeEvent {
    pub new_icon_url: String,
}

impl SystemIconChangeEvent {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        put_string(&mut w, 1, &self.new_icon_url);
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self { new_icon_url: get_string(&message, 1)? })
    }
}

/// `SystemMessage` oneof `event`: 2 pinned, 3 invite, 4 leave, 5 name_change,
/// 6 icon_change; 1 actor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SystemEvent {
    PinnedMessage(SystemPinnedMessageEvent),
    Invite(SystemInviteEvent),
    Leave(SystemLeaveEvent),
    NameChange(SystemNameChangeEvent),
    IconChange(SystemIconChangeEvent),
}

impl SystemEvent {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        match self {
            SystemEvent::PinnedMessage(event) => w.message(2, &event.encode()),
            SystemEvent::Invite(event) => w.message(3, &event.encode()),
            SystemEvent::Leave(event) => w.message(4, &event.encode()),
            SystemEvent::NameChange(event) => w.message(5, &event.encode()),
            SystemEvent::IconChange(event) => w.message(6, &event.encode()),
        };
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Self::from_message(&message)?.ok_or(ProtoError::WrongWireType {
            field: 2,
            expected: "a SystemMessage event",
        })
    }

    /// Reads the event oneof directly from its parent message (the oneof lives
    /// on `SystemMessage`, fields 2-6, not in a nested message).
    pub fn from_message(message: &ProtoMessage) -> Result<Option<Self>, ProtoError> {
        if let Some(event) = get_opt_message(message, 2, SystemPinnedMessageEvent::decode)? {
            return Ok(Some(SystemEvent::PinnedMessage(event)));
        }
        if let Some(event) = get_opt_message(message, 3, SystemInviteEvent::decode)? {
            return Ok(Some(SystemEvent::Invite(event)));
        }
        if let Some(event) = get_opt_message(message, 4, SystemLeaveEvent::decode)? {
            return Ok(Some(SystemEvent::Leave(event)));
        }
        if let Some(event) = get_opt_message(message, 5, SystemNameChangeEvent::decode)? {
            return Ok(Some(SystemEvent::NameChange(event)));
        }
        if let Some(event) = get_opt_message(message, 6, SystemIconChangeEvent::decode)? {
            return Ok(Some(SystemEvent::IconChange(event)));
        }
        Ok(None)
    }
}

/// `SystemMessage{1: actor, 2-6: event oneof}`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SystemMessage {
    pub actor: Option<ConversationSender>,
    pub event: Option<SystemEvent>,
}

impl SystemMessage {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        put_message!(&mut w, 1, self.actor.as_ref());
        if let Some(event) = &self.event {
            match event {
                SystemEvent::PinnedMessage(event) => {
                    w.message(2, &event.encode());
                }
                SystemEvent::Invite(event) => {
                    w.message(3, &event.encode());
                }
                SystemEvent::Leave(event) => {
                    w.message(4, &event.encode());
                }
                SystemEvent::NameChange(event) => {
                    w.message(5, &event.encode());
                }
                SystemEvent::IconChange(event) => {
                    w.message(6, &event.encode());
                }
            }
        }
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self {
            actor: get_opt_message(&message, 1, ConversationSender::decode)?,
            event: SystemEvent::from_message(&message)?,
        })
    }
}

/// `ConversationMessageContents`: 1 plain_text, 2 sticker, 3 images, 4 embed,
/// 5 system.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ConversationMessageContents {
    pub plain_text: String,
    pub sticker: Option<LunarSticker>,
    pub images: Vec<ConversationImage>,
    pub embed: Option<ConversationMessageEmbed>,
    pub system: Option<SystemMessage>,
}

impl ConversationMessageContents {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        put_string(&mut w, 1, &self.plain_text);
        if let Some(sticker) = &self.sticker {
            w.message(2, &sticker.encode());
        }
        for image in &self.images {
            w.message(3, &image.encode());
        }
        put_message!(&mut w, 4, self.embed.as_ref());
        if let Some(system) = &self.system {
            w.message(5, &system.encode());
        }
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self {
            plain_text: get_string(&message, 1)?,
            sticker: get_opt_message(&message, 2, LunarSticker::decode)?,
            images: get_repeated(&message, 3, ConversationImage::decode)?,
            embed: get_opt_message(&message, 4, ConversationMessageEmbed::decode)?,
            system: get_opt_message(&message, 5, SystemMessage::decode)?,
        })
    }
}

/// `ConversationMessage{1: id, 2: sent_at, 3: sender, 4: contents, 5: kind,
/// 6: pinned}`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ConversationMessage {
    pub id: PlayerId,
    pub sent_at: Option<Timestamp>,
    pub sender: Option<ConversationSender>,
    pub contents: Option<ConversationMessageContents>,
    pub kind: MessageKind,
    pub pinned: bool,
}

impl ConversationMessage {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        w.message(1, &self.id.encode());
        put_message!(&mut w, 2, self.sent_at.as_ref());
        put_message!(&mut w, 3, self.sender.as_ref());
        put_message!(&mut w, 4, self.contents.as_ref());
        w.varint(5, self.kind.as_enum());
        w.bool(6, self.pinned);
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self {
            id: get_opt_message(&message, 1, PlayerId::decode)?.unwrap_or_default(),
            sent_at: get_opt_message(&message, 2, Timestamp::decode)?,
            sender: get_opt_message(&message, 3, ConversationSender::decode)?,
            contents: get_opt_message(&message, 4, ConversationMessageContents::decode)?,
            kind: MessageKind::from_enum(get_u64(&message, 5)),
            pinned: get_bool(&message, 6),
        })
    }

    /// The one-line body the UI shows in a list.
    pub fn preview(&self) -> String {
        let Some(contents) = &self.contents else {
            return String::new();
        };
        if !contents.plain_text.is_empty() {
            return contents.plain_text.clone();
        }
        if let Some(sticker) = &contents.sticker {
            return format!("[sticker: {}]", sticker.name);
        }
        if !contents.images.is_empty() {
            return format!("[{} image(s)]", contents.images.len());
        }
        if contents.embed.is_some() {
            return "[embed]".to_string();
        }
        if contents.system.is_some() {
            return "[system message]".to_string();
        }
        String::new()
    }
}

/// `Conversation` (fields 1-14).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Conversation {
    pub conversation_reference: Option<ConversationReference>,
    pub participants: Vec<ConversationParticipant>,
    pub conversation_type: ConversationType,
    pub last_activity_time: Option<Timestamp>,
    pub name: String,
    pub conversation_image_url: String,
    pub owner_uuid: Option<PlayerId>,
    pub user_state: Option<UserConversationState>,
    pub participant_limit: i32,
    pub invite_policy: InvitePolicy,
    pub name_policy: NamePolicy,
    pub icon_policy: IconPolicy,
    pub message_pinning_policy: MessagePinningPolicy,
    pub latest_message: Option<ConversationMessage>,
}

impl Conversation {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        put_message!(&mut w, 1, self.conversation_reference.as_ref());
        for participant in &self.participants {
            w.message(2, &participant.encode());
        }
        w.varint(3, self.conversation_type.as_enum());
        put_message!(&mut w, 4, self.last_activity_time.as_ref());
        put_string(&mut w, 5, &self.name);
        put_string(&mut w, 6, &self.conversation_image_url);
        put_message!(&mut w, 7, self.owner_uuid.as_ref());
        put_message!(&mut w, 8, self.user_state.as_ref());
        w.int32(9, self.participant_limit);
        w.varint(10, self.invite_policy.as_enum());
        w.varint(11, self.name_policy.as_enum());
        w.varint(12, self.icon_policy.as_enum());
        w.varint(13, self.message_pinning_policy.as_enum());
        put_message!(&mut w, 14, self.latest_message.as_ref());
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self {
            conversation_reference: get_opt_message(
                &message,
                1,
                ConversationReference::decode,
            )?,
            participants: get_repeated(&message, 2, ConversationParticipant::decode)?,
            conversation_type: ConversationType::from_enum(get_u64(&message, 3)),
            last_activity_time: get_opt_message(&message, 4, Timestamp::decode)?,
            name: get_string(&message, 5)?,
            conversation_image_url: get_string(&message, 6)?,
            owner_uuid: get_opt_message(&message, 7, PlayerId::decode)?,
            user_state: get_opt_message(&message, 8, UserConversationState::decode)?,
            participant_limit: get_i32(&message, 9),
            invite_policy: InvitePolicy::from_enum(get_u64(&message, 10)),
            name_policy: NamePolicy::from_enum(get_u64(&message, 11)),
            icon_policy: IconPolicy::from_enum(get_u64(&message, 12)),
            message_pinning_policy: MessagePinningPolicy::from_enum(get_u64(&message, 13)),
            latest_message: get_opt_message(&message, 14, ConversationMessage::decode)?,
        })
    }

    pub fn unread_count(&self) -> i32 {
        self.user_state.as_ref().map(|state| state.unread_count).unwrap_or(0)
    }
}

/// `ConversationStub{1: conversation_reference, 2: user_state}`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ConversationStub {
    pub conversation_reference: Option<ConversationReference>,
    pub user_state: Option<UserConversationState>,
}

impl ConversationStub {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        put_message!(&mut w, 1, self.conversation_reference.as_ref());
        put_message!(&mut w, 2, self.user_state.as_ref());
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self {
            conversation_reference: get_opt_message(
                &message,
                1,
                ConversationReference::decode,
            )?,
            user_state: get_opt_message(&message, 2, UserConversationState::decode)?,
        })
    }
}

/// `LunarStickerPack{1: id, 2: name, 3: icon_url, 4: stickers}`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LunarStickerPack {
    pub id: String,
    pub name: String,
    pub icon_url: String,
    pub stickers: Vec<LunarSticker>,
}

impl LunarStickerPack {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        put_string(&mut w, 1, &self.id);
        put_string(&mut w, 2, &self.name);
        put_string(&mut w, 3, &self.icon_url);
        for sticker in &self.stickers {
            w.message(4, &sticker.encode());
        }
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self {
            id: get_string(&message, 1)?,
            name: get_string(&message, 2)?,
            icon_url: get_string(&message, 3)?,
            stickers: get_repeated(&message, 4, LunarSticker::decode)?,
        })
    }
}

/// `LunarEmoji{1: id, 2: url, 3: name}`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LunarEmoji {
    pub id: String,
    pub url: String,
    pub name: String,
}

impl LunarEmoji {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        put_string(&mut w, 1, &self.id);
        put_string(&mut w, 2, &self.url);
        put_string(&mut w, 3, &self.name);
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self {
            id: get_string(&message, 1)?,
            url: get_string(&message, 2)?,
            name: get_string(&message, 3)?,
        })
    }
}

/// `LunarEmojiCategory{1: id, 2: name, 3: icon_url, 4: emojis}`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LunarEmojiCategory {
    pub id: String,
    pub name: String,
    pub icon_url: String,
    pub emojis: Vec<LunarEmoji>,
}

impl LunarEmojiCategory {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        put_string(&mut w, 1, &self.id);
        put_string(&mut w, 2, &self.name);
        put_string(&mut w, 3, &self.icon_url);
        for emoji in &self.emojis {
            w.message(4, &emoji.encode());
        }
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self {
            id: get_string(&message, 1)?,
            name: get_string(&message, 2)?,
            icon_url: get_string(&message, 3)?,
            emojis: get_repeated(&message, 4, LunarEmoji::decode)?,
        })
    }
}

/// `UploadRequestItem{1: content_type, 2: expected_size_bytes}`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct UploadRequestItem {
    pub content_type: String,
    pub expected_size_bytes: u64,
}

impl UploadRequestItem {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        put_string(&mut w, 1, &self.content_type);
        w.varint(2, self.expected_size_bytes);
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self {
            content_type: get_string(&message, 1)?,
            expected_size_bytes: get_u64(&message, 2),
        })
    }
}

/// `PresignedUpload.RequiredHeadersEntry{1: key, 2: value}` (map entry).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RequiredHeadersEntry {
    pub key: String,
    pub value: String,
}

impl RequiredHeadersEntry {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        put_string(&mut w, 1, &self.key);
        put_string(&mut w, 2, &self.value);
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self { key: get_string(&message, 1)?, value: get_string(&message, 2)? })
    }
}

/// `PresignedUpload{1: upload_url, 2: required_headers, 3: max_bytes,
/// 4: accepted_content_type, 5: expires_at, 6: finished_url}`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PresignedUpload {
    pub upload_url: String,
    pub required_headers: Vec<RequiredHeadersEntry>,
    pub max_bytes: u64,
    pub accepted_content_type: String,
    pub expires_at: Option<Timestamp>,
    pub finished_url: String,
}

impl PresignedUpload {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        put_string(&mut w, 1, &self.upload_url);
        for entry in &self.required_headers {
            w.message(2, &entry.encode());
        }
        w.varint(3, self.max_bytes);
        put_string(&mut w, 4, &self.accepted_content_type);
        put_message!(&mut w, 5, self.expires_at.as_ref());
        put_string(&mut w, 6, &self.finished_url);
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self {
            upload_url: get_string(&message, 1)?,
            required_headers: get_repeated(&message, 2, RequiredHeadersEntry::decode)?,
            max_bytes: get_u64(&message, 3),
            accepted_content_type: get_string(&message, 4)?,
            expires_at: get_opt_message(&message, 5, Timestamp::decode)?,
            finished_url: get_string(&message, 6)?,
        })
    }
}

// ---------------------------------------------------------------------------
// ConversationService messages
// ---------------------------------------------------------------------------

/// `LoginRequest{1: using_satellite optional bool}`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct LoginRequest {
    pub using_satellite: Option<bool>,
}

impl LoginRequest {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        if let Some(value) = self.using_satellite {
            w.bool(1, value);
        }
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self { using_satellite: message.optional_bool(1) })
    }
}

/// `LoginResponse{1: conversations, 2: participant_limit, 3: sticker_packs,
/// 4: emoji_categories, 5: total_conversations, 6: max_message_length,
/// 7: pinned_conversation_limit}`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LoginResponse {
    pub conversations: Vec<ConversationStub>,
    pub participant_limit: i32,
    pub sticker_packs: Vec<LunarStickerPack>,
    pub emoji_categories: Vec<LunarEmojiCategory>,
    pub total_conversations: i32,
    pub max_message_length: i32,
    pub pinned_conversation_limit: i32,
}

impl LoginResponse {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        for conversation in &self.conversations {
            w.message(1, &conversation.encode());
        }
        w.int32(2, self.participant_limit);
        for pack in &self.sticker_packs {
            w.message(3, &pack.encode());
        }
        for category in &self.emoji_categories {
            w.message(4, &category.encode());
        }
        w.int32(5, self.total_conversations);
        w.int32(6, self.max_message_length);
        w.int32(7, self.pinned_conversation_limit);
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self {
            conversations: get_repeated(&message, 1, ConversationStub::decode)?,
            participant_limit: get_i32(&message, 2),
            sticker_packs: get_repeated(&message, 3, LunarStickerPack::decode)?,
            emoji_categories: get_repeated(&message, 4, LunarEmojiCategory::decode)?,
            total_conversations: get_i32(&message, 5),
            max_message_length: get_i32(&message, 6),
            pinned_conversation_limit: get_i32(&message, 7),
        })
    }
}

/// `SendConversationMessageRequest{1: conversation_reference, 2: message_contents}`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SendConversationMessageRequest {
    pub conversation_reference: Option<ConversationReference>,
    pub message_contents: Option<ConversationMessageContents>,
}

impl SendConversationMessageRequest {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        put_message!(&mut w, 1, self.conversation_reference.as_ref());
        put_message!(&mut w, 2, self.message_contents.as_ref());
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self {
            conversation_reference: get_opt_message(
                &message,
                1,
                ConversationReference::decode,
            )?,
            message_contents: get_opt_message(
                &message,
                2,
                ConversationMessageContents::decode,
            )?,
        })
    }
}

/// `SendConversationMessageResponse.Status`.
impl SendConversationMessageResponse {
    pub const STATUS_UNSPECIFIED: u64 = 0;
    pub const STATUS_OK: u64 = 1;
    pub const STATUS_UNKNOWN_CONVERSATION: u64 = 2;
    pub const STATUS_INNAPPROPRIATE: u64 = 3;
    pub const STATUS_EXCEEDS_LIMIT: u64 = 4;
}

/// `SendConversationMessageResponse{1: status}`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SendConversationMessageResponse {
    pub status: u64,
}

impl SendConversationMessageResponse {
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

/// `PreSendActionRequest{1: conversation_reference, 2: action}`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PreSendActionRequest {
    pub conversation_reference: Option<ConversationReference>,
    pub action: PreSendAction,
}

impl PreSendActionRequest {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        if let Some(reference) = &self.conversation_reference {
            w.message(1, &reference.encode());
        }
        w.varint(2, self.action.as_enum());
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self {
            conversation_reference: get_opt_message(
                &message,
                1,
                ConversationReference::decode,
            )?,
            action: PreSendAction::from_enum(get_u64(&message, 2)),
        })
    }
}

/// `PreSendActionResponse.Status`.
impl PreSendActionResponse {
    pub const STATUS_UNSPECIFIED: u64 = 0;
    pub const STATUS_OK: u64 = 1;
    pub const STATUS_UNKNOWN_CONVERSATION: u64 = 2;
}

/// `PreSendActionResponse{1: status}`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PreSendActionResponse {
    pub status: u64,
}

impl PreSendActionResponse {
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

/// `LoadConversationRequest{1: conversation_reference, 2: before_message_id,
/// 3: after_message_id, 4: anchor_message_id}`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LoadConversationRequest {
    pub conversation_reference: Option<ConversationReference>,
    pub before_message_id: Option<PlayerId>,
    pub after_message_id: Option<PlayerId>,
    pub anchor_message_id: Option<PlayerId>,
}

impl LoadConversationRequest {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        put_message!(&mut w, 1, self.conversation_reference.as_ref());
        put_message!(&mut w, 2, self.before_message_id.as_ref());
        put_message!(&mut w, 3, self.after_message_id.as_ref());
        put_message!(&mut w, 4, self.anchor_message_id.as_ref());
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self {
            conversation_reference: get_opt_message(
                &message,
                1,
                ConversationReference::decode,
            )?,
            before_message_id: get_opt_message(&message, 2, PlayerId::decode)?,
            after_message_id: get_opt_message(&message, 3, PlayerId::decode)?,
            anchor_message_id: get_opt_message(&message, 4, PlayerId::decode)?,
        })
    }
}

/// `LoadConversationResponse{1: messages}`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LoadConversationResponse {
    pub messages: Vec<ConversationMessage>,
}

impl LoadConversationResponse {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        for message in &self.messages {
            w.message(1, &message.encode());
        }
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self { messages: get_repeated(&message, 1, ConversationMessage::decode)? })
    }
}

/// `CreateConversationRequest{1: type, 2: participant_uuids}`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CreateConversationRequest {
    pub conversation_type: ConversationType,
    pub participant_uuids: Vec<PlayerId>,
}

impl CreateConversationRequest {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        w.varint(1, self.conversation_type.as_enum());
        for id in &self.participant_uuids {
            w.message(2, &id.encode());
        }
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self {
            conversation_type: ConversationType::from_enum(get_u64(&message, 1)),
            participant_uuids: get_repeated(&message, 2, PlayerId::decode)?,
        })
    }
}

/// `CreateConversationResponse.Status`.
impl CreateConversationResponse {
    pub const STATUS_UNSPECIFIED: u64 = 0;
    pub const STATUS_OK: u64 = 1;
    pub const STATUS_LIMIT_REACHED: u64 = 2;
    pub const STATUS_INVALID_PARTICIPANTS: u64 = 3;
    pub const STATUS_CONVERSATION_ALREADY_EXISTS: u64 = 4;
}

/// `CreateConversationResponse{1: status, 2: conversation}`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CreateConversationResponse {
    pub status: u64,
    pub conversation: Option<Conversation>,
}

impl CreateConversationResponse {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        w.varint(1, self.status);
        put_message!(&mut w, 2, self.conversation.as_ref());
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self {
            status: get_u64(&message, 1),
            conversation: get_opt_message(&message, 2, Conversation::decode)?,
        })
    }
}

/// `DeleteConversationRequest{1: conversation_reference}`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct DeleteConversationRequest {
    pub conversation_reference: Option<ConversationReference>,
}

impl DeleteConversationRequest {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        if let Some(reference) = &self.conversation_reference {
            w.message(1, &reference.encode());
        }
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self {
            conversation_reference: get_opt_message(
                &message,
                1,
                ConversationReference::decode,
            )?,
        })
    }
}

/// `DeleteConversationResponse.Status`.
impl DeleteConversationResponse {
    pub const STATUS_UNSPECIFIED: u64 = 0;
    pub const STATUS_OK: u64 = 1;
    pub const STATUS_NOT_IN_CONVERSATION: u64 = 2;
    pub const STATUS_NOT_OWNER: u64 = 3;
    pub const STATUS_ALREADY_DELETED: u64 = 4;
}

/// `DeleteConversationResponse{1: status}`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct DeleteConversationResponse {
    pub status: u64,
}

impl DeleteConversationResponse {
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

/// `DeleteConversationMessageRequest{1: message_id, 2: conversation_reference}`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct DeleteConversationMessageRequest {
    pub message_id: Option<PlayerId>,
    pub conversation_reference: Option<ConversationReference>,
}

impl DeleteConversationMessageRequest {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        put_message!(&mut w, 1, self.message_id.as_ref());
        if let Some(reference) = &self.conversation_reference {
            w.message(2, &reference.encode());
        }
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self {
            message_id: get_opt_message(&message, 1, PlayerId::decode)?,
            conversation_reference: get_opt_message(
                &message,
                2,
                ConversationReference::decode,
            )?,
        })
    }
}

/// `DeleteConversationMessageResponse.Status`.
impl DeleteConversationMessageResponse {
    pub const STATUS_UNSPECIFIED: u64 = 0;
    pub const STATUS_OK: u64 = 1;
    pub const STATUS_NOT_USERS_MESSAGE: u64 = 2;
    pub const STATUS_ALREADY_DELETED: u64 = 3;
}

/// `DeleteConversationMessageResponse{1: status}`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct DeleteConversationMessageResponse {
    pub status: u64,
}

impl DeleteConversationMessageResponse {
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

/// `DeleteConversationMessageHistoryRequest{1: conversation_reference}`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct DeleteConversationMessageHistoryRequest {
    pub conversation_reference: Option<ConversationReference>,
}

impl DeleteConversationMessageHistoryRequest {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        if let Some(reference) = &self.conversation_reference {
            w.message(1, &reference.encode());
        }
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self {
            conversation_reference: get_opt_message(
                &message,
                1,
                ConversationReference::decode,
            )?,
        })
    }
}

/// `DeleteConversationMessageHistoryResponse.Status`.
impl DeleteConversationMessageHistoryResponse {
    pub const STATUS_UNSPECIFIED: u64 = 0;
    pub const STATUS_OK: u64 = 1;
    pub const STATUS_UNKNOWN_CONVERSATION: u64 = 2;
    pub const STATUS_NOT_IN_CONVERSATION: u64 = 3;
}

/// `DeleteConversationMessageHistoryResponse{1: status}`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct DeleteConversationMessageHistoryResponse {
    pub status: u64,
}

impl DeleteConversationMessageHistoryResponse {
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

/// `UpdateConversationOwnerRequest{1: conversation_reference, 2: target_uuid}`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct UpdateConversationOwnerRequest {
    pub conversation_reference: Option<ConversationReference>,
    pub target_uuid: Option<PlayerId>,
}

impl UpdateConversationOwnerRequest {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        if let Some(reference) = &self.conversation_reference {
            w.message(1, &reference.encode());
        }
        put_message!(&mut w, 2, self.target_uuid.as_ref());
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self {
            conversation_reference: get_opt_message(
                &message,
                1,
                ConversationReference::decode,
            )?,
            target_uuid: get_opt_message(&message, 2, PlayerId::decode)?,
        })
    }
}

/// `UpdateConversationOwnerResponse.Status`.
impl UpdateConversationOwnerResponse {
    pub const STATUS_UNSPECIFIED: u64 = 0;
    pub const STATUS_OK: u64 = 1;
    pub const STATUS_NOT_IN_CONVERSATION: u64 = 2;
    pub const STATUS_NOT_OWNER: u64 = 3;
    pub const STATUS_TARGET_ALREADY_OWNER: u64 = 4;
    pub const STATUS_TARGET_NOT_FOUND: u64 = 5;
}

/// `UpdateConversationOwnerResponse{1: status}`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct UpdateConversationOwnerResponse {
    pub status: u64,
}

impl UpdateConversationOwnerResponse {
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

/// `AddConversationParticipantsRequest{1: conversation_reference, 2: targets}`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AddConversationParticipantsRequest {
    pub conversation_reference: Option<ConversationReference>,
    pub targets: Vec<PlayerRef>,
}

impl AddConversationParticipantsRequest {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        if let Some(reference) = &self.conversation_reference {
            w.message(1, &reference.encode());
        }
        for target in &self.targets {
            w.message(2, &target.encode());
        }
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self {
            conversation_reference: get_opt_message(
                &message,
                1,
                ConversationReference::decode,
            )?,
            targets: get_repeated(&message, 2, PlayerRef::decode)?,
        })
    }
}

/// `AddConversationParticipantsResponse.Status`.
impl AddConversationParticipantsResponse {
    pub const STATUS_UNSPECIFIED: u64 = 0;
    pub const STATUS_OK: u64 = 1;
    pub const STATUS_NOT_IN_CONVERSATION: u64 = 2;
    pub const STATUS_TARGET_ALREADY_IN_CONVERSATION: u64 = 3;
    pub const STATUS_TARGET_NOT_FOUND: u64 = 4;
    pub const STATUS_TARGET_INVITES_DISABLED: u64 = 5;
    pub const STATUS_TARGET_NOT_FRIEND: u64 = 6;
    pub const STATUS_LIMIT_REACHED: u64 = 7;
}

/// `AddConversationParticipantsResponse{1: status}`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct AddConversationParticipantsResponse {
    pub status: u64,
}

impl AddConversationParticipantsResponse {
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

/// `RemoveConversationParticipantRequest{1: conversation_reference, 2: target}`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RemoveConversationParticipantRequest {
    pub conversation_reference: Option<ConversationReference>,
    pub target: Option<PlayerRef>,
}

impl RemoveConversationParticipantRequest {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        if let Some(reference) = &self.conversation_reference {
            w.message(1, &reference.encode());
        }
        put_message!(&mut w, 2, self.target.as_ref());
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self {
            conversation_reference: get_opt_message(
                &message,
                1,
                ConversationReference::decode,
            )?,
            target: get_opt_message(&message, 2, PlayerRef::decode)?,
        })
    }
}

/// `RemoveConversationParticipantResponse.Status`.
impl RemoveConversationParticipantResponse {
    pub const STATUS_UNSPECIFIED: u64 = 0;
    pub const STATUS_OK: u64 = 1;
    pub const STATUS_NOT_IN_CONVERSATION: u64 = 2;
    pub const STATUS_TARGET_NOT_IN_CONVERSATION: u64 = 3;
    pub const STATUS_TARGET_NOT_FOUND: u64 = 4;
    pub const STATUS_TARGET_IS_OWNER: u64 = 5;
    pub const STATUS_NOT_OWNER: u64 = 6;
}

/// `RemoveConversationParticipantResponse{1: status}`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct RemoveConversationParticipantResponse {
    pub status: u64,
}

impl RemoveConversationParticipantResponse {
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

/// `UpdateConversationNameRequest{1: conversation_reference, 2: name}`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct UpdateConversationNameRequest {
    pub conversation_reference: Option<ConversationReference>,
    pub name: String,
}

impl UpdateConversationNameRequest {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        if let Some(reference) = &self.conversation_reference {
            w.message(1, &reference.encode());
        }
        put_string(&mut w, 2, &self.name);
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self {
            conversation_reference: get_opt_message(
                &message,
                1,
                ConversationReference::decode,
            )?,
            name: get_string(&message, 2)?,
        })
    }
}

/// `UpdateConversationNameResponse.Status`.
impl UpdateConversationNameResponse {
    pub const STATUS_UNSPECIFIED: u64 = 0;
    pub const STATUS_OK: u64 = 1;
    pub const STATUS_NOT_IN_CONVERSATION: u64 = 2;
    pub const STATUS_INVALID_INPUT: u64 = 3;
    pub const STATUS_NAME_POLICY_DISABLED: u64 = 4;
    pub const STATUS_INNAPPROPRIATE: u64 = 5;
}

/// `UpdateConversationNameResponse{1: status}`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct UpdateConversationNameResponse {
    pub status: u64,
}

impl UpdateConversationNameResponse {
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

/// `UpdateConversationIconRequest{1: conversation_reference, 2: image}`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct UpdateConversationIconRequest {
    pub conversation_reference: Option<ConversationReference>,
    pub image: Option<ConversationImage>,
}

impl UpdateConversationIconRequest {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        if let Some(reference) = &self.conversation_reference {
            w.message(1, &reference.encode());
        }
        put_message!(&mut w, 2, self.image.as_ref());
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self {
            conversation_reference: get_opt_message(
                &message,
                1,
                ConversationReference::decode,
            )?,
            image: get_opt_message(&message, 2, ConversationImage::decode)?,
        })
    }
}

/// `UpdateConversationIconResponse.Status`.
impl UpdateConversationIconResponse {
    pub const STATUS_UNSPECIFIED: u64 = 0;
    pub const STATUS_OK: u64 = 1;
    pub const STATUS_NOT_IN_CONVERSATION: u64 = 2;
    pub const STATUS_ICON_POLICY_DISABLED: u64 = 3;
    pub const STATUS_INNAPPROPRIATE: u64 = 4;
}

/// `UpdateConversationIconResponse{1: status}`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct UpdateConversationIconResponse {
    pub status: u64,
}

impl UpdateConversationIconResponse {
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

/// `LoadPinnedMessagesRequest{1: conversation_reference}`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct LoadPinnedMessagesRequest {
    pub conversation_reference: Option<ConversationReference>,
}

impl LoadPinnedMessagesRequest {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        if let Some(reference) = &self.conversation_reference {
            w.message(1, &reference.encode());
        }
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self {
            conversation_reference: get_opt_message(
                &message,
                1,
                ConversationReference::decode,
            )?,
        })
    }
}

/// `LoadPinnedMessagesResponse.Status`.
impl LoadPinnedMessagesResponse {
    pub const STATUS_UNSPECIFIED: u64 = 0;
    pub const STATUS_OK: u64 = 1;
    pub const STATUS_NOT_IN_CONVERSATION: u64 = 2;
}

/// `LoadPinnedMessagesResponse{1: status, 2: messages}`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LoadPinnedMessagesResponse {
    pub status: u64,
    pub messages: Vec<ConversationMessage>,
}

impl LoadPinnedMessagesResponse {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        w.varint(1, self.status);
        for message in &self.messages {
            w.message(2, &message.encode());
        }
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self {
            status: get_u64(&message, 1),
            messages: get_repeated(&message, 2, ConversationMessage::decode)?,
        })
    }
}

/// `AddPinnedMessageRequest{1: conversation_reference, 2: message_id}`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct AddPinnedMessageRequest {
    pub conversation_reference: Option<ConversationReference>,
    pub message_id: Option<PlayerId>,
}

impl AddPinnedMessageRequest {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        if let Some(reference) = &self.conversation_reference {
            w.message(1, &reference.encode());
        }
        put_message!(&mut w, 2, self.message_id.as_ref());
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self {
            conversation_reference: get_opt_message(
                &message,
                1,
                ConversationReference::decode,
            )?,
            message_id: get_opt_message(&message, 2, PlayerId::decode)?,
        })
    }
}

/// `AddPinnedMessageResponse.Status`.
impl AddPinnedMessageResponse {
    pub const STATUS_UNSPECIFIED: u64 = 0;
    pub const STATUS_OK: u64 = 1;
    pub const STATUS_NOT_IN_CONVERSATION: u64 = 2;
    pub const STATUS_MESSAGE_PINNING_POLICY_DISABLED: u64 = 3;
    pub const STATUS_MESSAGE_NOT_FOUND: u64 = 4;
}

/// `AddPinnedMessageResponse{1: status}`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct AddPinnedMessageResponse {
    pub status: u64,
}

impl AddPinnedMessageResponse {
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

/// `RemovePinnedMessageRequest{1: conversation_reference, 2: message_id}`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct RemovePinnedMessageRequest {
    pub conversation_reference: Option<ConversationReference>,
    pub message_id: Option<PlayerId>,
}

impl RemovePinnedMessageRequest {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        if let Some(reference) = &self.conversation_reference {
            w.message(1, &reference.encode());
        }
        put_message!(&mut w, 2, self.message_id.as_ref());
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self {
            conversation_reference: get_opt_message(
                &message,
                1,
                ConversationReference::decode,
            )?,
            message_id: get_opt_message(&message, 2, PlayerId::decode)?,
        })
    }
}

/// `RemovePinnedMessageResponse.Status`.
impl RemovePinnedMessageResponse {
    pub const STATUS_UNSPECIFIED: u64 = 0;
    pub const STATUS_OK: u64 = 1;
    pub const STATUS_NOT_IN_CONVERSATION: u64 = 2;
    pub const STATUS_MESSAGE_PINNING_POLICY_DISABLED: u64 = 3;
    pub const STATUS_MESSAGE_NOT_FOUND: u64 = 4;
}

/// `RemovePinnedMessageResponse{1: status}`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct RemovePinnedMessageResponse {
    pub status: u64,
}

impl RemovePinnedMessageResponse {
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

/// A policy-set request shared by the four policy RPCs: 1 reference, 2 policy.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SetPolicyRequest {
    pub conversation_reference: Option<ConversationReference>,
    pub policy: u64,
}

impl SetPolicyRequest {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        if let Some(reference) = &self.conversation_reference {
            w.message(1, &reference.encode());
        }
        w.varint(2, self.policy);
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self {
            conversation_reference: get_opt_message(
                &message,
                1,
                ConversationReference::decode,
            )?,
            policy: get_u64(&message, 2),
        })
    }
}

/// `SetInvitePolicyRequest`.
pub type SetInvitePolicyRequest = SetPolicyRequest;
/// `SetNamePolicyRequest`.
pub type SetNamePolicyRequest = SetPolicyRequest;
/// `SetIconPolicyRequest`.
pub type SetIconPolicyRequest = SetPolicyRequest;
/// `SetMessagePinningPolicyRequest`.
pub type SetMessagePinningPolicyRequest = SetPolicyRequest;

macro_rules! policy_response {
    ($name:ident, $doc:literal) => {
        #[doc = $doc]
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
        pub struct $name {
            pub status: u64,
        }

        impl $name {
            pub const STATUS_UNSPECIFIED: u64 = 0;
            pub const STATUS_OK: u64 = 1;
            pub const STATUS_NOT_IN_CONVERSATION: u64 = 2;
            pub const STATUS_NOT_OWNER: u64 = 3;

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
    };
}

policy_response!(SetInvitePolicyResponse, "`SetInvitePolicyResponse{1: status}`.");
policy_response!(SetNamePolicyResponse, "`SetNamePolicyResponse{1: status}`.");
policy_response!(SetIconPolicyResponse, "`SetIconPolicyResponse{1: status}`.");
policy_response!(
    SetMessagePinningPolicyResponse,
    "`SetMessagePinningPolicyResponse{1: status}`."
);

/// `SetConversationPinnedRequest{1: conversation_reference, 2: pinned}`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SetConversationPinnedRequest {
    pub conversation_reference: Option<ConversationReference>,
    pub pinned: bool,
}

impl SetConversationPinnedRequest {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        if let Some(reference) = &self.conversation_reference {
            w.message(1, &reference.encode());
        }
        w.bool(2, self.pinned);
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self {
            conversation_reference: get_opt_message(
                &message,
                1,
                ConversationReference::decode,
            )?,
            pinned: get_bool(&message, 2),
        })
    }
}

/// `SetConversationPinnedResponse.Status`.
impl SetConversationPinnedResponse {
    pub const STATUS_UNSPECIFIED: u64 = 0;
    pub const STATUS_OK: u64 = 1;
    pub const STATUS_NOT_IN_CONVERSATION: u64 = 2;
    pub const STATUS_LIMIT_REACHED: u64 = 3;
}

/// `SetConversationPinnedResponse{1: status}`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SetConversationPinnedResponse {
    pub status: u64,
}

impl SetConversationPinnedResponse {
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

/// `GetUploadUrlsRequest{1: conversation_reference, 2: usage, 3: items}`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct GetUploadUrlsRequest {
    pub conversation_reference: Option<ConversationReference>,
    pub usage: UploadUsage,
    pub items: Vec<UploadRequestItem>,
}

impl GetUploadUrlsRequest {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        if let Some(reference) = &self.conversation_reference {
            w.message(1, &reference.encode());
        }
        w.varint(2, self.usage.as_enum());
        for item in &self.items {
            w.message(3, &item.encode());
        }
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self {
            conversation_reference: get_opt_message(
                &message,
                1,
                ConversationReference::decode,
            )?,
            usage: UploadUsage::from_enum(get_u64(&message, 2)),
            items: get_repeated(&message, 3, UploadRequestItem::decode)?,
        })
    }
}

/// `GetUploadUrlsResponse.Status`.
impl GetUploadUrlsResponse {
    pub const STATUS_UNSPECIFIED: u64 = 0;
    pub const STATUS_OK: u64 = 1;
    pub const STATUS_NOT_IN_CONVERSATION: u64 = 2;
    pub const STATUS_ICON_POLICY_DISABLED: u64 = 3;
}

/// `GetUploadUrlsResponse{1: status, 2: uploads}`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct GetUploadUrlsResponse {
    pub status: u64,
    pub uploads: Vec<PresignedUpload>,
}

impl GetUploadUrlsResponse {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        w.varint(1, self.status);
        for upload in &self.uploads {
            w.message(2, &upload.encode());
        }
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self {
            status: get_u64(&message, 1),
            uploads: get_repeated(&message, 2, PresignedUpload::decode)?,
        })
    }
}

empty_message!(
    UnfocusConversationsRequest,
    "`UnfocusConversationsRequest{}`."
);
empty_message!(
    UnfocusConversationsResponse,
    "`UnfocusConversationsResponse{}`."
);

/// `GetConversationsRequest{1: limit, 2: cursor, 3: conversation_reference}`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct GetConversationsRequest {
    pub limit: Option<i32>,
    pub cursor: Option<Timestamp>,
    pub conversation_reference: Option<ConversationReference>,
}

impl GetConversationsRequest {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        if let Some(limit) = self.limit {
            w.int32(1, limit);
        }
        if let Some(cursor) = &self.cursor {
            w.message(2, &cursor.encode());
        }
        if let Some(reference) = &self.conversation_reference {
            w.message(3, &reference.encode());
        }
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self {
            limit: message.int32(1),
            cursor: get_opt_message(&message, 2, Timestamp::decode)?,
            conversation_reference: get_opt_message(
                &message,
                3,
                ConversationReference::decode,
            )?,
        })
    }
}

/// `GetConversationsResponse.Status`.
impl GetConversationsResponse {
    pub const STATUS_UNSPECIFIED: u64 = 0;
    pub const STATUS_OK: u64 = 1;
    pub const STATUS_CONVERSATION_NOT_FOUND: u64 = 2;
    pub const STATUS_NOT_IN_CONVERSATION: u64 = 3;
}

/// `GetConversationsResponse{1: status, 2: conversations, 3: total_conversations}`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct GetConversationsResponse {
    pub status: u64,
    pub conversations: Vec<Conversation>,
    pub total_conversations: i32,
}

impl GetConversationsResponse {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        w.varint(1, self.status);
        for conversation in &self.conversations {
            w.message(2, &conversation.encode());
        }
        w.int32(3, self.total_conversations);
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self {
            status: get_u64(&message, 1),
            conversations: get_repeated(&message, 2, Conversation::decode)?,
            total_conversations: get_i32(&message, 3),
        })
    }
}

// ---------------------------------------------------------------------------
// Conversation pushes
// ---------------------------------------------------------------------------

/// `ConversationMessagePush{1: conversation_reference, 2: message, 3: updated}`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ConversationMessagePush {
    pub conversation_reference: Option<ConversationReference>,
    pub message: Option<ConversationMessage>,
    pub updated: bool,
}

impl ConversationMessagePush {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        if let Some(reference) = &self.conversation_reference {
            w.message(1, &reference.encode());
        }
        put_message!(&mut w, 2, self.message.as_ref());
        w.bool(3, self.updated);
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self {
            conversation_reference: get_opt_message(
                &message,
                1,
                ConversationReference::decode,
            )?,
            message: get_opt_message(&message, 2, ConversationMessage::decode)?,
            updated: get_bool(&message, 3),
        })
    }
}

/// `ConversationPreSendActionPush{1: conversation_reference, 2: action, 3: sender}`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ConversationPreSendActionPush {
    pub conversation_reference: Option<ConversationReference>,
    pub action: PreSendAction,
    pub sender: Option<ConversationSender>,
}

impl ConversationPreSendActionPush {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        if let Some(reference) = &self.conversation_reference {
            w.message(1, &reference.encode());
        }
        w.varint(2, self.action.as_enum());
        put_message!(&mut w, 3, self.sender.as_ref());
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self {
            conversation_reference: get_opt_message(
                &message,
                1,
                ConversationReference::decode,
            )?,
            action: PreSendAction::from_enum(get_u64(&message, 2)),
            sender: get_opt_message(&message, 3, ConversationSender::decode)?,
        })
    }
}

/// The shared shape of the "invoker changed something" pushes:
/// 1 conversation_reference, 2 invoker.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ConversationActionPush {
    pub conversation_reference: Option<ConversationReference>,
    pub invoker: Option<PlayerRef>,
}

impl ConversationActionPush {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        if let Some(reference) = &self.conversation_reference {
            w.message(1, &reference.encode());
        }
        put_message!(&mut w, 2, self.invoker.as_ref());
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self {
            conversation_reference: get_opt_message(
                &message,
                1,
                ConversationReference::decode,
            )?,
            invoker: get_opt_message(&message, 2, PlayerRef::decode)?,
        })
    }
}

/// `ConversationOwnerUpdatePush{1: conversation_reference, 2: invoker,
/// 3: previous_owner_uuid, 4: owner_uuid}`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ConversationOwnerUpdatePush {
    pub conversation_reference: Option<ConversationReference>,
    pub invoker: Option<PlayerRef>,
    pub previous_owner_uuid: Option<PlayerId>,
    pub owner_uuid: Option<PlayerId>,
}

impl ConversationOwnerUpdatePush {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        if let Some(reference) = &self.conversation_reference {
            w.message(1, &reference.encode());
        }
        put_message!(&mut w, 2, self.invoker.as_ref());
        put_message!(&mut w, 3, self.previous_owner_uuid.as_ref());
        put_message!(&mut w, 4, self.owner_uuid.as_ref());
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self {
            conversation_reference: get_opt_message(
                &message,
                1,
                ConversationReference::decode,
            )?,
            invoker: get_opt_message(&message, 2, PlayerRef::decode)?,
            previous_owner_uuid: get_opt_message(&message, 3, PlayerId::decode)?,
            owner_uuid: get_opt_message(&message, 4, PlayerId::decode)?,
        })
    }
}

/// `ConversationAddParticipantsPush{1: conversation_reference, 2: invoker,
/// 3: participants}`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ConversationAddParticipantsPush {
    pub conversation_reference: Option<ConversationReference>,
    pub invoker: Option<PlayerRef>,
    pub participants: Vec<ConversationParticipant>,
}

impl ConversationAddParticipantsPush {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        if let Some(reference) = &self.conversation_reference {
            w.message(1, &reference.encode());
        }
        put_message!(&mut w, 2, self.invoker.as_ref());
        for participant in &self.participants {
            w.message(3, &participant.encode());
        }
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self {
            conversation_reference: get_opt_message(
                &message,
                1,
                ConversationReference::decode,
            )?,
            invoker: get_opt_message(&message, 2, PlayerRef::decode)?,
            participants: get_repeated(&message, 3, ConversationParticipant::decode)?,
        })
    }
}

/// `ConversationRemoveParticipantPush{1: conversation_reference, 2: invoker,
/// 3: participant}`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ConversationRemoveParticipantPush {
    pub conversation_reference: Option<ConversationReference>,
    pub invoker: Option<PlayerRef>,
    pub participant: Option<PlayerRef>,
}

impl ConversationRemoveParticipantPush {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        if let Some(reference) = &self.conversation_reference {
            w.message(1, &reference.encode());
        }
        put_message!(&mut w, 2, self.invoker.as_ref());
        put_message!(&mut w, 3, self.participant.as_ref());
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self {
            conversation_reference: get_opt_message(
                &message,
                1,
                ConversationReference::decode,
            )?,
            invoker: get_opt_message(&message, 2, PlayerRef::decode)?,
            participant: get_opt_message(&message, 3, PlayerRef::decode)?,
        })
    }
}

/// `ConversationUpdateNamePush{1: conversation_reference, 2: invoker, 3: name}`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ConversationUpdateNamePush {
    pub conversation_reference: Option<ConversationReference>,
    pub invoker: Option<PlayerRef>,
    pub name: String,
}

impl ConversationUpdateNamePush {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        if let Some(reference) = &self.conversation_reference {
            w.message(1, &reference.encode());
        }
        put_message!(&mut w, 2, self.invoker.as_ref());
        put_string(&mut w, 3, &self.name);
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self {
            conversation_reference: get_opt_message(
                &message,
                1,
                ConversationReference::decode,
            )?,
            invoker: get_opt_message(&message, 2, PlayerRef::decode)?,
            name: get_string(&message, 3)?,
        })
    }
}

/// `ConversationUpdateIconPush{1: conversation_reference, 2: invoker, 3: image_url}`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ConversationUpdateIconPush {
    pub conversation_reference: Option<ConversationReference>,
    pub invoker: Option<PlayerRef>,
    pub image_url: String,
}

impl ConversationUpdateIconPush {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        if let Some(reference) = &self.conversation_reference {
            w.message(1, &reference.encode());
        }
        put_message!(&mut w, 2, self.invoker.as_ref());
        put_string(&mut w, 3, &self.image_url);
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self {
            conversation_reference: get_opt_message(
                &message,
                1,
                ConversationReference::decode,
            )?,
            invoker: get_opt_message(&message, 2, PlayerRef::decode)?,
            image_url: get_string(&message, 3)?,
        })
    }
}

/// `ConversationAddPinnedMessagePush` / `ConversationRemovePinnedMessagePush`
/// share `{1: conversation_reference, 2: invoker, 3: message_id}`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ConversationPinnedMessagePush {
    pub conversation_reference: Option<ConversationReference>,
    pub invoker: Option<PlayerRef>,
    pub message_id: Option<PlayerId>,
}

impl ConversationPinnedMessagePush {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        if let Some(reference) = &self.conversation_reference {
            w.message(1, &reference.encode());
        }
        put_message!(&mut w, 2, self.invoker.as_ref());
        put_message!(&mut w, 3, self.message_id.as_ref());
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self {
            conversation_reference: get_opt_message(
                &message,
                1,
                ConversationReference::decode,
            )?,
            invoker: get_opt_message(&message, 2, PlayerRef::decode)?,
            message_id: get_opt_message(&message, 3, PlayerId::decode)?,
        })
    }
}

/// `ConversationUpdate*PolicyPush{1: conversation_reference, 2: policy}`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ConversationPolicyPush {
    pub conversation_reference: Option<ConversationReference>,
    pub policy: u64,
}

impl ConversationPolicyPush {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        if let Some(reference) = &self.conversation_reference {
            w.message(1, &reference.encode());
        }
        w.varint(2, self.policy);
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self {
            conversation_reference: get_opt_message(
                &message,
                1,
                ConversationReference::decode,
            )?,
            policy: get_u64(&message, 2),
        })
    }
}

/// `ConversationAddedPush{1: conversation, 2: sender, 3: added_at}`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ConversationAddedPush {
    pub conversation: Option<Conversation>,
    pub sender: Option<PlayerRef>,
    pub added_at: Option<Timestamp>,
}

impl ConversationAddedPush {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        put_message!(&mut w, 1, self.conversation.as_ref());
        put_message!(&mut w, 2, self.sender.as_ref());
        put_message!(&mut w, 3, self.added_at.as_ref());
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self {
            conversation: get_opt_message(&message, 1, Conversation::decode)?,
            sender: get_opt_message(&message, 2, PlayerRef::decode)?,
            added_at: get_opt_message(&message, 3, Timestamp::decode)?,
        })
    }
}

/// `ConversationRemovedPush{1: conversation_reference}`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ConversationRemovedPush {
    pub conversation_reference: Option<ConversationReference>,
}

impl ConversationRemovedPush {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        if let Some(reference) = &self.conversation_reference {
            w.message(1, &reference.encode());
        }
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self {
            conversation_reference: get_opt_message(
                &message,
                1,
                ConversationReference::decode,
            )?,
        })
    }
}

/// `ConversationRemoveMessagePush{1: conversation_reference, 2: id}`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ConversationRemoveMessagePush {
    pub conversation_reference: Option<ConversationReference>,
    pub id: Option<PlayerId>,
}

impl ConversationRemoveMessagePush {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        if let Some(reference) = &self.conversation_reference {
            w.message(1, &reference.encode());
        }
        if let Some(id) = &self.id {
            w.message(2, &id.encode());
        }
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self {
            conversation_reference: get_opt_message(
                &message,
                1,
                ConversationReference::decode,
            )?,
            id: get_opt_message(&message, 2, PlayerId::decode)?,
        })
    }
}

/// `ConversationMessageHistoryDeletedPush{1: conversation_reference, 2: sender_uuid}`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ConversationMessageHistoryDeletedPush {
    pub conversation_reference: Option<ConversationReference>,
    pub sender_uuid: Option<PlayerId>,
}

impl ConversationMessageHistoryDeletedPush {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        if let Some(reference) = &self.conversation_reference {
            w.message(1, &reference.encode());
        }
        if let Some(sender) = &self.sender_uuid {
            w.message(2, &sender.encode());
        }
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self {
            conversation_reference: get_opt_message(
                &message,
                1,
                ConversationReference::decode,
            )?,
            sender_uuid: get_opt_message(&message, 2, PlayerId::decode)?,
        })
    }
}

empty_message!(RefreshConversationsPush, "`RefreshConversationsPush{}`.");

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn conversation_reference_round_trips() {
        let friend = ConversationReference::friend(PlayerId::new(1, 2));
        assert_eq!(ConversationReference::decode(&friend.encode()).unwrap(), friend);
        let conversation = ConversationReference::conversation(PlayerId::new(3, 4));
        assert_eq!(
            ConversationReference::decode(&conversation.encode()).unwrap(),
            conversation
        );
        assert!(ConversationReference::decode(&[]).is_err());
    }

    #[test]
    fn conversation_message_round_trips() {
        let message = ConversationMessage {
            id: PlayerId::new(5, 6),
            sent_at: Some(Timestamp::new(1_700_000_000, 0)),
            sender: Some(ConversationSender {
                player: Some(PlayerRef::new(PlayerId::new(7, 8), "sender")),
            }),
            contents: Some(ConversationMessageContents {
                plain_text: "hello".into(),
                images: vec![ConversationImage { url: "https://x/i.png".into() }],
                ..Default::default()
            }),
            kind: MessageKind::User,
            pinned: true,
        };
        let decoded = ConversationMessage::decode(&message.encode()).unwrap();
        assert_eq!(decoded, message);
        assert_eq!(decoded.preview(), "hello");
    }

    #[test]
    fn conversation_round_trips() {
        let conversation = Conversation {
            conversation_reference: Some(ConversationReference::conversation(PlayerId::new(
                1, 1,
            ))),
            participants: vec![ConversationParticipant::default()],
            conversation_type: ConversationType::GroupChat,
            last_activity_time: Some(Timestamp::new(9, 0)),
            name: "group".into(),
            conversation_image_url: "https://x/icon.png".into(),
            owner_uuid: Some(PlayerId::new(2, 2)),
            user_state: Some(UserConversationState {
                last_seen_time: None,
                unread_count: 3,
                pinned: true,
            }),
            participant_limit: 10,
            invite_policy: InvitePolicy::Owner,
            name_policy: NamePolicy::Everyone,
            icon_policy: IconPolicy::Owner,
            message_pinning_policy: MessagePinningPolicy::Everyone,
            latest_message: Some(ConversationMessage::default()),
        };
        let decoded = Conversation::decode(&conversation.encode()).unwrap();
        assert_eq!(decoded, conversation);
        assert_eq!(decoded.unread_count(), 3);
    }

    #[test]
    fn conversation_login_response_round_trips() {
        let response = LoginResponse {
            conversations: vec![ConversationStub::default()],
            participant_limit: 50,
            sticker_packs: vec![LunarStickerPack {
                id: "p".into(),
                stickers: vec![LunarSticker::default()],
                ..Default::default()
            }],
            emoji_categories: vec![LunarEmojiCategory {
                id: "c".into(),
                emojis: vec![LunarEmoji::default()],
                ..Default::default()
            }],
            total_conversations: 1,
            max_message_length: 2000,
            pinned_conversation_limit: 5,
        };
        assert_eq!(LoginResponse::decode(&response.encode()).unwrap(), response);
    }

    #[test]
    fn conversation_service_messages_round_trip() {
        let send = SendConversationMessageRequest {
            conversation_reference: Some(ConversationReference::friend(PlayerId::new(1, 2))),
            message_contents: Some(ConversationMessageContents {
                plain_text: "hi".into(),
                ..Default::default()
            }),
        };
        assert_eq!(
            SendConversationMessageRequest::decode(&send.encode()).unwrap(),
            send
        );
        let load = LoadConversationResponse {
            messages: vec![ConversationMessage::default()],
        };
        assert_eq!(LoadConversationResponse::decode(&load.encode()).unwrap(), load);
        let create = CreateConversationResponse {
            status: CreateConversationResponse::STATUS_OK,
            conversation: Some(Conversation::default()),
        };
        assert_eq!(
            CreateConversationResponse::decode(&create.encode()).unwrap(),
            create
        );
        let uploads = GetUploadUrlsResponse {
            status: GetUploadUrlsResponse::STATUS_OK,
            uploads: vec![PresignedUpload {
                upload_url: "https://upload".into(),
                required_headers: vec![RequiredHeadersEntry {
                    key: "Content-Type".into(),
                    value: "image/png".into(),
                }],
                max_bytes: 1024,
                accepted_content_type: "image/png".into(),
                expires_at: Some(Timestamp::new(10, 0)),
                finished_url: "https://done".into(),
            }],
        };
        assert_eq!(GetUploadUrlsResponse::decode(&uploads.encode()).unwrap(), uploads);
        let conversations = GetConversationsResponse {
            status: GetConversationsResponse::STATUS_OK,
            conversations: vec![Conversation::default()],
            total_conversations: 1,
        };
        assert_eq!(
            GetConversationsResponse::decode(&conversations.encode()).unwrap(),
            conversations
        );
    }

    #[test]
    fn conversation_pushes_round_trip() {
        let message = ConversationMessagePush {
            conversation_reference: Some(ConversationReference::friend(PlayerId::new(1, 2))),
            message: Some(ConversationMessage::default()),
            updated: true,
        };
        assert_eq!(
            ConversationMessagePush::decode(&message.encode()).unwrap(),
            message
        );
        let added = ConversationAddedPush {
            conversation: Some(Conversation::default()),
            sender: Some(PlayerRef::new(PlayerId::new(3, 4), "adder")),
            added_at: Some(Timestamp::new(5, 0)),
        };
        assert_eq!(ConversationAddedPush::decode(&added.encode()).unwrap(), added);
        let policy = ConversationPolicyPush {
            conversation_reference: Some(ConversationReference::conversation(PlayerId::new(
                6, 7,
            ))),
            policy: 2,
        };
        assert_eq!(
            ConversationPolicyPush::decode(&policy.encode()).unwrap(),
            policy
        );
        let removed = ConversationRemoveMessagePush {
            conversation_reference: Some(ConversationReference::friend(PlayerId::new(8, 9))),
            id: Some(PlayerId::new(10, 11)),
        };
        assert_eq!(
            ConversationRemoveMessagePush::decode(&removed.encode()).unwrap(),
            removed
        );
    }

    #[test]
    fn malformed_conversation_frames_fail_closed() {
        for frame in [&[0xff, 0xff][..], &[0x0a, 0x7f, 0x01][..]] {
            assert!(Conversation::decode(frame).is_err(), "{frame:?}");
            assert!(ConversationMessage::decode(frame).is_err(), "{frame:?}");
        }
        // A reference with no target is refused, not defaulted.
        assert!(ConversationReference::decode(&[]).is_err());
        assert!(SystemEvent::decode(&[]).is_err());
    }
}
