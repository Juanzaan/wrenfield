//! Friend / conversation / chat state machine.
//!
//! Pure functions over decoded social messages: [`SocialState::apply_push`]
//! routes one `Any` push into map updates, [`SocialState::apply_friend_login`]
//! and friends seed the maps from RPC responses, and the small mutators
//! (`mark_read`, `focus_conversation`, `record_outgoing`, ...) model what the
//! UI does between pushes.
//!
//! Every collection is capped. A push that would grow a capped map past its
//! limit fails closed with [`StateError::LimitExceeded`] instead of silently
//! dropping data; the chat/notification banner logs are ring buffers that drop
//! the oldest line only when a new one is admitted.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fmt;

use crate::lunar_net::proto::{ProtoError, Timestamp};

use super::account::{
    DisplayNotificationPush, NewNotificationPush, Notification, PlayerCosmeticsPushV2,
    ReceiveChatPush, RemoveNotificationPush, SettingEntry, SocialsLoginResponse,
    SubscribeV2Response,
};
use super::common::{PlayerId, PlayerRef};
use super::conversation::{
    Conversation, ConversationAddedPush, ConversationMessage, ConversationMessageHistoryDeletedPush,
    ConversationMessagePush, ConversationPolicyPush, ConversationPreSendActionPush,
    ConversationReference, ConversationRemoveMessagePush, ConversationRemovedPush,
    ConversationType, GetConversationsResponse, InvitePolicy, LoginResponse as ConversationLogin,
    MessagePinningPolicy, NamePolicy, IconPolicy, PreSendAction, SendConversationMessageRequest,
    UserConversationState,
};
use super::friend::{
    FriendLocation, FriendRadioInfoPush, FriendRemovedYouPush, FriendRequest,
    FriendRequestAcceptedPush, FriendRequestCanceledPush, FriendRequestDeniedPush,
    FriendRequestReceivedPush, FriendStatus, FriendStatusPush, LoginResponse as FriendLogin,
    OnlineFriend,
};
use super::services::{push_kind, PushKind};

/// Caps on everything that grows from server data.
pub const MAX_FRIENDS: usize = 512;
pub const MAX_FRIEND_REQUESTS: usize = 256;
pub const MAX_CONVERSATIONS: usize = 512;
pub const MAX_MESSAGES_PER_CONVERSATION: usize = 500;
pub const MAX_CHAT_LINES: usize = 500;
pub const MAX_NOTIFICATIONS: usize = 256;
pub const MAX_NOTIFICATION_BANNERS: usize = 64;
pub const MAX_SETTINGS: usize = 1024;
pub const MAX_SUBSCRIPTIONS: usize = 512;
pub const MAX_PARTICIPANTS_PER_CONVERSATION: usize = 512;
pub const MAX_SUBSCRIPTION_COSMETICS: usize = 64;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StateError {
    Proto(ProtoError),
    LimitExceeded { collection: &'static str, max: usize },
}

impl fmt::Display for StateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            StateError::Proto(error) => write!(f, "social push: {error}"),
            StateError::LimitExceeded { collection, max } => {
                write!(f, "{collection} is full ({max} entries)")
            }
        }
    }
}

impl std::error::Error for StateError {}

impl From<ProtoError> for StateError {
    fn from(error: ProtoError) -> Self {
        StateError::Proto(error)
    }
}

/// What one push changed, for the UI to react to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PushEvent {
    FriendOnline(PlayerId),
    FriendOffline(PlayerId),
    FriendLocationChanged(PlayerId),
    FriendRadioInfo(PlayerId),
    FriendRemoved(PlayerId),
    FriendRequestReceived(PlayerId),
    FriendRequestAccepted(PlayerId),
    FriendRequestDenied(PlayerId),
    FriendRequestCanceled(PlayerId),
    ConversationMessage {
        conversation: PlayerId,
        message_id: PlayerId,
        updated: bool,
    },
    ConversationPresendAction {
        conversation: PlayerId,
        action: PreSendAction,
    },
    ConversationAdded(PlayerId),
    ConversationRemoved(PlayerId),
    ConversationMessageRemoved {
        conversation: PlayerId,
        message_id: PlayerId,
    },
    ConversationHistoryDeleted {
        conversation: PlayerId,
        sender: Option<PlayerId>,
    },
    ConversationOwnerUpdated(PlayerId),
    ConversationParticipantsChanged(PlayerId),
    ConversationNameUpdated(PlayerId),
    ConversationIconUpdated(PlayerId),
    ConversationPinnedMessage {
        conversation: PlayerId,
        message_id: PlayerId,
        added: bool,
    },
    ConversationPolicyUpdated(PlayerId),
    RefreshConversations,
    ChatReceived {
        sender: Option<PlayerId>,
        message: String,
    },
    NotificationDisplayed {
        title: String,
        message: String,
    },
    NotificationAdded(PlayerId),
    NotificationRemoved(PlayerId),
    RefreshSocials,
    /// A server push this client does not model (forward-compatible).
    Unhandled(String),
}

/// One friend as the social layer tracks them.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FriendPresence {
    pub id: PlayerId,
    pub username: String,
    pub status: FriendStatus,
    pub online: bool,
    pub location: Option<FriendLocation>,
    pub rank_name: String,
    pub country_code: String,
    pub badge_id: i32,
    pub last_seen: Option<Timestamp>,
    pub friends_since: Option<Timestamp>,
    /// Last `common.v1.RadioInfo` payload, bounded wire bytes.
    pub radio_info: Vec<u8>,
    pub radio_playing: bool,
}

/// One conversation as the social layer tracks it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ConversationEntry {
    pub id: PlayerId,
    pub reference: Option<ConversationReference>,
    pub conversation_type: ConversationType,
    pub name: String,
    pub icon_url: String,
    pub owner: Option<PlayerId>,
    pub participants: BTreeMap<PlayerId, PlayerRef>,
    pub unread: i32,
    pub pinned: bool,
    pub invite_policy: InvitePolicy,
    pub name_policy: NamePolicy,
    pub icon_policy: IconPolicy,
    pub message_pinning_policy: MessagePinningPolicy,
    pub latest_message: Option<ConversationMessage>,
    pub pinned_message_ids: BTreeSet<PlayerId>,
}

impl ConversationEntry {
    fn from_proto(conversation: &Conversation) -> Self {
        let id = conversation
            .conversation_reference
            .as_ref()
            .map(ConversationReference::id)
            .unwrap_or_default();
        let mut participants = BTreeMap::new();
        for participant in &conversation.participants {
            participants.insert(participant.player.id, participant.player.clone());
        }
        let (unread, pinned) = conversation
            .user_state
            .as_ref()
            .map(|state: &UserConversationState| (state.unread_count, state.pinned))
            .unwrap_or((0, false));
        ConversationEntry {
            id,
            reference: conversation.conversation_reference,
            conversation_type: conversation.conversation_type,
            name: conversation.name.clone(),
            icon_url: conversation.conversation_image_url.clone(),
            owner: conversation.owner_uuid,
            participants,
            unread,
            pinned,
            invite_policy: conversation.invite_policy,
            name_policy: conversation.name_policy,
            icon_policy: conversation.icon_policy,
            message_pinning_policy: conversation.message_pinning_policy,
            latest_message: conversation.latest_message.clone(),
            pinned_message_ids: BTreeSet::new(),
        }
    }
}

/// One chat line (direct chat or a notification chat display).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatLine {
    pub sender: Option<PlayerId>,
    pub message: String,
}

/// A notification banner shown once and then expired.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotificationBanner {
    pub title: String,
    pub message: String,
}

/// Linked social accounts, refreshed by the socials login and push.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SocialsState {
    pub visibility: u64,
    pub linked: Vec<super::account::LinkedSocial>,
}

/// Per-player subscription data (radio flag + cosmetics).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SubscriptionEntry {
    pub radio_playing: bool,
    pub cosmetics: Vec<PlayerCosmeticsPushV2>,
}

/// Which pull-based lists a push invalidated.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct DirtyFlags {
    pub friends: bool,
    pub conversations: bool,
    pub notifications: bool,
    pub socials: bool,
}

/// All social state for one session.
#[derive(Debug, Clone, Default)]
pub struct SocialState {
    pub self_id: Option<PlayerId>,
    pub status: FriendStatus,
    pub allow_friend_requests: bool,
    pub friends: BTreeMap<PlayerId, FriendPresence>,
    pub inbound_requests: BTreeMap<PlayerId, FriendRequest>,
    pub outbound_requests: BTreeMap<PlayerId, FriendRequest>,
    pub pinned_friends: BTreeSet<PlayerId>,
    pub conversations: BTreeMap<PlayerId, ConversationEntry>,
    pub messages: BTreeMap<PlayerId, VecDeque<ConversationMessage>>,
    pub focused_conversation: Option<PlayerId>,
    pub chat: VecDeque<ChatLine>,
    pub notifications: BTreeMap<PlayerId, Notification>,
    pub notification_banners: VecDeque<NotificationBanner>,
    pub settings: BTreeMap<String, SettingEntry>,
    pub socials: SocialsState,
    pub subscriptions: BTreeMap<PlayerId, SubscriptionEntry>,
    pub dirty: DirtyFlags,
}

fn cap(collection: &'static str, len: usize, max: usize) -> Result<(), StateError> {
    if len >= max {
        return Err(StateError::LimitExceeded { collection, max });
    }
    Ok(())
}

impl SocialState {
    pub fn new() -> Self {
        Self::default()
    }

    // -----------------------------------------------------------------
    // Seeding from RPC responses
    // -----------------------------------------------------------------

    /// Replaces the friend maps from `FriendService.Login`.
    pub fn apply_friend_login(&mut self, login: &FriendLogin) -> Result<(), StateError> {
        self.friends.clear();
        self.inbound_requests.clear();
        self.outbound_requests.clear();
        self.status = login.current_status;
        self.allow_friend_requests = login.allow_friend_requests;
        if login.pinned_friends.len() > MAX_FRIENDS {
            return Err(StateError::LimitExceeded {
                collection: "pinned friends",
                max: MAX_FRIENDS,
            });
        }
        self.pinned_friends = login.pinned_friends.iter().copied().collect();

        for friend in &login.online_friends {
            if self.friends.len() >= MAX_FRIENDS {
                return Err(StateError::LimitExceeded {
                    collection: "friends",
                    max: MAX_FRIENDS,
                });
            }
            self.insert_online_friend(friend);
        }
        for friend in &login.offline_friends {
            if self.friends.len() >= MAX_FRIENDS {
                return Err(StateError::LimitExceeded {
                    collection: "friends",
                    max: MAX_FRIENDS,
                });
            }
            let id = friend.player.id;
            self.friends.insert(
                id,
                FriendPresence {
                    id,
                    username: friend.player.username.clone(),
                    online: false,
                    last_seen: friend.last_visible_online,
                    friends_since: friend.friends_since,
                    rank_name: friend.rank_name.clone(),
                    country_code: friend.country_code.clone(),
                    badge_id: friend.badge_id,
                    ..Default::default()
                },
            );
        }
        for request in &login.inbound_friend_add_requests {
            if self.inbound_requests.len() >= MAX_FRIEND_REQUESTS {
                return Err(StateError::LimitExceeded {
                    collection: "inbound friend requests",
                    max: MAX_FRIEND_REQUESTS,
                });
            }
            self.inbound_requests.insert(request.player.id, request.clone());
        }
        for request in &login.outbound_friend_add_requests {
            if self.outbound_requests.len() >= MAX_FRIEND_REQUESTS {
                return Err(StateError::LimitExceeded {
                    collection: "outbound friend requests",
                    max: MAX_FRIEND_REQUESTS,
                });
            }
            self.outbound_requests.insert(request.player.id, request.clone());
        }
        Ok(())
    }

    /// Replaces the conversation map from `ConversationService.Login` stubs.
    pub fn apply_conversation_login(
        &mut self,
        login: &ConversationLogin,
    ) -> Result<(), StateError> {
        self.conversations.clear();
        self.messages.clear();
        for stub in &login.conversations {
            if self.conversations.len() >= MAX_CONVERSATIONS {
                return Err(StateError::LimitExceeded {
                    collection: "conversations",
                    max: MAX_CONVERSATIONS,
                });
            }
            let Some(reference) = stub.conversation_reference else {
                continue;
            };
            let id = reference.id();
            let (unread, pinned) = stub
                .user_state
                .as_ref()
                .map(|state| (state.unread_count, state.pinned))
                .unwrap_or((0, false));
            self.conversations.insert(
                id,
                ConversationEntry {
                    id,
                    reference: Some(reference),
                    unread,
                    pinned,
                    ..Default::default()
                },
            );
        }
        Ok(())
    }

    /// Applies a `GetConversations` page, replacing the loaded conversations.
    pub fn apply_conversations_page(
        &mut self,
        page: &GetConversationsResponse,
    ) -> Result<(), StateError> {
        for conversation in &page.conversations {
            let entry = ConversationEntry::from_proto(conversation);
            if !self.conversations.contains_key(&entry.id) {
                cap("conversations", self.conversations.len(), MAX_CONVERSATIONS)?;
            }
            self.conversations.insert(entry.id, entry);
        }
        Ok(())
    }

    /// Replaces notifications from `NotificationService.Login`.
    pub fn apply_notification_login(
        &mut self,
        notifications: &[Notification],
    ) -> Result<(), StateError> {
        self.notifications.clear();
        for notification in notifications {
            cap("notifications", self.notifications.len(), MAX_NOTIFICATIONS)?;
            self.notifications.insert(notification.id, notification.clone());
        }
        Ok(())
    }

    /// Applies `SocialsService.Login`.
    pub fn apply_socials_login(&mut self, login: &SocialsLoginResponse) {
        self.socials.visibility = login.socials_visibility.as_enum();
        self.socials.linked = login.linked_socials.clone();
    }

    /// Applies `SubscriptionService.SubscribeV2`.
    pub fn apply_subscription(&mut self, response: &SubscribeV2Response) -> Result<(), StateError> {
        for radio in &response.radio_pushes {
            self.ensure_subscription(radio.player_uuid)?;
            self.subscriptions
                .get_mut(&radio.player_uuid)
                .expect("just inserted")
                .radio_playing = radio.radio_playing;
        }
        for cosmetics in &response.cosmetic_pushes {
            self.ensure_subscription(cosmetics.player_uuid)?;
            let entry = self
                .subscriptions
                .get_mut(&cosmetics.player_uuid)
                .expect("just inserted");
            if entry.cosmetics.len() >= MAX_SUBSCRIPTION_COSMETICS {
                return Err(StateError::LimitExceeded {
                    collection: "subscription cosmetics",
                    max: MAX_SUBSCRIPTION_COSMETICS,
                });
            }
            entry.cosmetics.push(cosmetics.clone());
        }
        Ok(())
    }

    fn ensure_subscription(&mut self, player: PlayerId) -> Result<(), StateError> {
        if !self.subscriptions.contains_key(&player) {
            cap("subscriptions", self.subscriptions.len(), MAX_SUBSCRIPTIONS)?;
            self.subscriptions.insert(player, SubscriptionEntry::default());
        }
        Ok(())
    }

    /// Records a setting the server acknowledged.
    pub fn apply_setting(&mut self, setting: &SettingEntry) -> Result<(), StateError> {
        if !self.settings.contains_key(&setting.id) {
            cap("settings", self.settings.len(), MAX_SETTINGS)?;
        }
        self.settings.insert(setting.id.clone(), setting.clone());
        Ok(())
    }

    fn insert_online_friend(&mut self, friend: &OnlineFriend) {
        let id = friend.player.id;
        let entry = self.friends.entry(id).or_default();
        entry.id = id;
        entry.username = friend.player.username.clone();
        entry.status = friend.status;
        entry.online = friend.status.is_visible();
        entry.location = friend.location.clone();
        entry.rank_name = friend.rank_name.clone();
        entry.country_code = friend.country_code.clone();
        entry.badge_id = friend.badge_id;
        entry.friends_since = friend.friends_since;
    }

    // -----------------------------------------------------------------
    // Push routing
    // -----------------------------------------------------------------

    /// Routes one `Any` push. Unknown type names are reported as
    /// [`PushEvent::Unhandled`]; a malformed payload is an error.
    pub fn apply_push(&mut self, type_url: &str, value: &[u8]) -> Result<PushEvent, StateError> {
        let Some(kind) = push_kind(type_url) else {
            return Ok(PushEvent::Unhandled(type_url.to_string()));
        };
        match kind {
            PushKind::FriendStatus => {
                let push = FriendStatusPush::decode(value)?;
                match push {
                    FriendStatusPush::OnlineFriend(friend) => {
                        let id = friend.player.id;
                        if !self.friends.contains_key(&id) {
                            cap("friends", self.friends.len(), MAX_FRIENDS)?;
                        }
                        self.insert_online_friend(&friend);
                        Ok(PushEvent::FriendOnline(id))
                    }
                    FriendStatusPush::OfflineFriend(friend) => {
                        let id = friend.player.id;
                        if !self.friends.contains_key(&id) {
                            cap("friends", self.friends.len(), MAX_FRIENDS)?;
                        }
                        let entry = self.friends.entry(id).or_default();
                        entry.id = id;
                        entry.username = friend.player.username.clone();
                        entry.online = false;
                        entry.status = FriendStatus::Unspecified;
                        entry.location = None;
                        entry.last_seen = friend.last_visible_online;
                        Ok(PushEvent::FriendOffline(id))
                    }
                }
            }
            PushKind::FriendRadioInfo => {
                let push = FriendRadioInfoPush::decode(value)?;
                if !self.friends.contains_key(&push.friend_uuid) {
                    cap("friends", self.friends.len(), MAX_FRIENDS)?;
                }
                let entry = self.friends.entry(push.friend_uuid).or_default();
                entry.id = push.friend_uuid;
                entry.radio_playing = !push.radio_info.is_empty();
                entry.radio_info = push.radio_info;
                Ok(PushEvent::FriendRadioInfo(push.friend_uuid))
            }
            PushKind::FriendRemovedYou => {
                let push = FriendRemovedYouPush::decode(value)?;
                self.friends.remove(&push.friend_uuid);
                Ok(PushEvent::FriendRemoved(push.friend_uuid))
            }
            PushKind::FriendRequestReceived => {
                let push = FriendRequestReceivedPush::decode(value)?;
                let id = push.sender.id;
                if !self.inbound_requests.contains_key(&id) {
                    cap("inbound friend requests", self.inbound_requests.len(), MAX_FRIEND_REQUESTS)?;
                }
                self.inbound_requests.insert(
                    id,
                    FriendRequest {
                        player: push.sender,
                        player_logo_color: push.sender_logo_color,
                        player_plus_color: push.sender_plus_color,
                        player_rank_name: push.sender_rank_name,
                        player_badge_id: push.sender_badge_id,
                        ..Default::default()
                    },
                );
                Ok(PushEvent::FriendRequestReceived(id))
            }
            PushKind::FriendRequestAccepted => {
                let push = FriendRequestAcceptedPush::decode(value)?;
                let id = push.new_friend.id;
                self.outbound_requests.remove(&id);
                self.inbound_requests.remove(&id);
                if !self.friends.contains_key(&id) {
                    cap("friends", self.friends.len(), MAX_FRIENDS)?;
                    self.friends.insert(
                        id,
                        FriendPresence {
                            id,
                            username: push.new_friend.username,
                            ..Default::default()
                        },
                    );
                }
                Ok(PushEvent::FriendRequestAccepted(id))
            }
            PushKind::FriendRequestDenied => {
                let push = FriendRequestDeniedPush::decode(value)?;
                self.outbound_requests.remove(&push.denier_uuid);
                Ok(PushEvent::FriendRequestDenied(push.denier_uuid))
            }
            PushKind::FriendRequestCanceled => {
                let push = FriendRequestCanceledPush::decode(value)?;
                self.inbound_requests.remove(&push.sender_uuid);
                Ok(PushEvent::FriendRequestCanceled(push.sender_uuid))
            }
            PushKind::ConversationMessage => {
                let push = ConversationMessagePush::decode(value)?;
                let conversation = push
                    .conversation_reference
                    .map(|reference| reference.id())
                    .unwrap_or_default();
                let Some(message) = push.message else {
                    return Err(StateError::Proto(ProtoError::WrongWireType {
                        field: 2,
                        expected: "a ConversationMessage",
                    }));
                };
                let message_id = message.id;
                if !self.messages.contains_key(&conversation) {
                    cap("conversation message queues", self.messages.len(), MAX_CONVERSATIONS)?;
                }
                let queue = self.messages.entry(conversation).or_default();
                let existing = queue.iter().position(|queued| queued.id == message_id);
                match existing {
                    Some(index) => queue[index] = message.clone(),
                    None => {
                        if queue.len() >= MAX_MESSAGES_PER_CONVERSATION {
                            return Err(StateError::LimitExceeded {
                                collection: "conversation messages",
                                max: MAX_MESSAGES_PER_CONVERSATION,
                            });
                        }
                        queue.push_back(message.clone());
                    }
                }
                if let Some(entry) = self.conversations.get_mut(&conversation) {
                    entry.latest_message = Some(message);
                    if !push.updated && self.focused_conversation != Some(conversation) {
                        entry.unread = entry.unread.saturating_add(1);
                    }
                }
                Ok(PushEvent::ConversationMessage {
                    conversation,
                    message_id,
                    updated: push.updated || existing.is_some(),
                })
            }
            PushKind::ConversationPreSendAction => {
                let push = ConversationPreSendActionPush::decode(value)?;
                let conversation = push
                    .conversation_reference
                    .map(|reference| reference.id())
                    .unwrap_or_default();
                Ok(PushEvent::ConversationPresendAction {
                    conversation,
                    action: push.action,
                })
            }
            PushKind::ConversationOwnerUpdate => {
                let push = super::conversation::ConversationOwnerUpdatePush::decode(value)?;
                let conversation = push
                    .conversation_reference
                    .map(|reference| reference.id())
                    .unwrap_or_default();
                if let Some(entry) = self.conversations.get_mut(&conversation) {
                    entry.owner = push.owner_uuid;
                }
                Ok(PushEvent::ConversationOwnerUpdated(conversation))
            }
            PushKind::ConversationAddParticipants => {
                let push = super::conversation::ConversationAddParticipantsPush::decode(value)?;
                let conversation = push
                    .conversation_reference
                    .map(|reference| reference.id())
                    .unwrap_or_default();
                if let Some(entry) = self.conversations.get_mut(&conversation) {
                    for participant in push.participants {
                        if !entry.participants.contains_key(&participant.player.id)
                            && entry.participants.len() >= MAX_PARTICIPANTS_PER_CONVERSATION
                        {
                            return Err(StateError::LimitExceeded {
                                collection: "conversation participants",
                                max: MAX_PARTICIPANTS_PER_CONVERSATION,
                            });
                        }
                        entry
                            .participants
                            .insert(participant.player.id, participant.player);
                    }
                }
                Ok(PushEvent::ConversationParticipantsChanged(conversation))
            }
            PushKind::ConversationRemoveParticipant => {
                let push =
                    super::conversation::ConversationRemoveParticipantPush::decode(value)?;
                let conversation = push
                    .conversation_reference
                    .map(|reference| reference.id())
                    .unwrap_or_default();
                if let Some(entry) = self.conversations.get_mut(&conversation) {
                    if let Some(participant) = push.participant {
                        entry.participants.remove(&participant.id);
                    }
                }
                Ok(PushEvent::ConversationParticipantsChanged(conversation))
            }
            PushKind::ConversationUpdateName => {
                let push = super::conversation::ConversationUpdateNamePush::decode(value)?;
                let conversation = push
                    .conversation_reference
                    .map(|reference| reference.id())
                    .unwrap_or_default();
                if let Some(entry) = self.conversations.get_mut(&conversation) {
                    entry.name = push.name;
                }
                Ok(PushEvent::ConversationNameUpdated(conversation))
            }
            PushKind::ConversationUpdateIcon => {
                let push = super::conversation::ConversationUpdateIconPush::decode(value)?;
                let conversation = push
                    .conversation_reference
                    .map(|reference| reference.id())
                    .unwrap_or_default();
                if let Some(entry) = self.conversations.get_mut(&conversation) {
                    entry.icon_url = push.image_url;
                }
                Ok(PushEvent::ConversationIconUpdated(conversation))
            }
            PushKind::ConversationAddPinnedMessage | PushKind::ConversationRemovePinnedMessage => {
                let push = super::conversation::ConversationPinnedMessagePush::decode(value)?;
                let conversation = push
                    .conversation_reference
                    .map(|reference| reference.id())
                    .unwrap_or_default();
                let added = kind == PushKind::ConversationAddPinnedMessage;
                if let (Some(entry), Some(message_id)) =
                    (self.conversations.get_mut(&conversation), push.message_id)
                {
                    if added {
                        entry.pinned_message_ids.insert(message_id);
                    } else {
                        entry.pinned_message_ids.remove(&message_id);
                    }
                    Ok(PushEvent::ConversationPinnedMessage {
                        conversation,
                        message_id,
                        added,
                    })
                } else {
                    Ok(PushEvent::ConversationPinnedMessage {
                        conversation,
                        message_id: push.message_id.unwrap_or_default(),
                        added,
                    })
                }
            }
            PushKind::ConversationUpdateInvitePolicy
            | PushKind::ConversationUpdateNamePolicy
            | PushKind::ConversationUpdateIconPolicy
            | PushKind::ConversationUpdateMessagePinningPolicy => {
                let push = ConversationPolicyPush::decode(value)?;
                let conversation = push
                    .conversation_reference
                    .map(|reference| reference.id())
                    .unwrap_or_default();
                if let Some(entry) = self.conversations.get_mut(&conversation) {
                    match kind {
                        PushKind::ConversationUpdateInvitePolicy => {
                            entry.invite_policy = InvitePolicy::from_enum(push.policy);
                        }
                        PushKind::ConversationUpdateNamePolicy => {
                            entry.name_policy = NamePolicy::from_enum(push.policy);
                        }
                        PushKind::ConversationUpdateIconPolicy => {
                            entry.icon_policy = IconPolicy::from_enum(push.policy);
                        }
                        _ => {
                            entry.message_pinning_policy =
                                MessagePinningPolicy::from_enum(push.policy);
                        }
                    }
                }
                Ok(PushEvent::ConversationPolicyUpdated(conversation))
            }
            PushKind::ConversationAdded => {
                let push = ConversationAddedPush::decode(value)?;
                let Some(conversation) = push.conversation else {
                    return Err(StateError::Proto(ProtoError::WrongWireType {
                        field: 1,
                        expected: "a Conversation",
                    }));
                };
                let entry = ConversationEntry::from_proto(&conversation);
                if !self.conversations.contains_key(&entry.id) {
                    cap("conversations", self.conversations.len(), MAX_CONVERSATIONS)?;
                }
                let id = entry.id;
                self.conversations.insert(id, entry);
                Ok(PushEvent::ConversationAdded(id))
            }
            PushKind::ConversationRemoved => {
                let push = ConversationRemovedPush::decode(value)?;
                let conversation = push
                    .conversation_reference
                    .map(|reference| reference.id())
                    .unwrap_or_default();
                self.conversations.remove(&conversation);
                self.messages.remove(&conversation);
                if self.focused_conversation == Some(conversation) {
                    self.focused_conversation = None;
                }
                Ok(PushEvent::ConversationRemoved(conversation))
            }
            PushKind::ConversationRemoveMessage => {
                let push = ConversationRemoveMessagePush::decode(value)?;
                let conversation = push
                    .conversation_reference
                    .map(|reference| reference.id())
                    .unwrap_or_default();
                let message_id = push.id.unwrap_or_default();
                if let Some(queue) = self.messages.get_mut(&conversation) {
                    queue.retain(|message| message.id != message_id);
                }
                if let Some(entry) = self.conversations.get_mut(&conversation) {
                    if entry.latest_message.as_ref().map(|message| message.id) == Some(message_id)
                    {
                        entry.latest_message =
                            self.messages.get(&conversation).and_then(|queue| queue.back().cloned());
                    }
                }
                Ok(PushEvent::ConversationMessageRemoved {
                    conversation,
                    message_id,
                })
            }
            PushKind::ConversationMessageHistoryDeleted => {
                let push = ConversationMessageHistoryDeletedPush::decode(value)?;
                let conversation = push
                    .conversation_reference
                    .map(|reference| reference.id())
                    .unwrap_or_default();
                if let Some(queue) = self.messages.get_mut(&conversation) {
                    match push.sender_uuid {
                        Some(sender) => queue.retain(|message| {
                            message
                                .sender
                                .as_ref()
                                .and_then(|sender| sender.player.as_ref())
                                .map(|player| player.id)
                                != Some(sender)
                        }),
                        None => queue.clear(),
                    }
                }
                Ok(PushEvent::ConversationHistoryDeleted {
                    conversation,
                    sender: push.sender_uuid,
                })
            }
            PushKind::RefreshConversations => {
                self.dirty.conversations = true;
                Ok(PushEvent::RefreshConversations)
            }
            PushKind::ReceiveChat => {
                let push = ReceiveChatPush::decode(value)?;
                self.push_chat(Some(push.sender_uuid), push.chat_message.clone());
                Ok(PushEvent::ChatReceived {
                    sender: Some(push.sender_uuid),
                    message: push.chat_message,
                })
            }
            PushKind::DisplayNotification => {
                let push = DisplayNotificationPush::decode(value)?;
                if self.notification_banners.len() >= MAX_NOTIFICATION_BANNERS {
                    self.notification_banners.pop_front();
                }
                self.notification_banners.push_back(NotificationBanner {
                    title: push.notification_title.clone(),
                    message: push.notification_message.clone(),
                });
                Ok(PushEvent::NotificationDisplayed {
                    title: push.notification_title,
                    message: push.notification_message,
                })
            }
            PushKind::DisplayChatMessage => {
                let push = super::account::DisplayChatMessagePush::decode(value)?;
                self.push_chat(None, push.chat_message.clone());
                Ok(PushEvent::ChatReceived { sender: None, message: push.chat_message })
            }
            PushKind::NewNotification => {
                let push = NewNotificationPush::decode(value)?;
                let Some(notification) = push.notification else {
                    return Err(StateError::Proto(ProtoError::WrongWireType {
                        field: 1,
                        expected: "a Notification",
                    }));
                };
                if !self.notifications.contains_key(&notification.id) {
                    cap("notifications", self.notifications.len(), MAX_NOTIFICATIONS)?;
                }
                let id = notification.id;
                self.notifications.insert(id, notification);
                Ok(PushEvent::NotificationAdded(id))
            }
            PushKind::RemoveNotification => {
                let push = RemoveNotificationPush::decode(value)?;
                self.notifications.remove(&push.id);
                Ok(PushEvent::NotificationRemoved(push.id))
            }
            PushKind::RefreshSocials => {
                self.dirty.socials = true;
                Ok(PushEvent::RefreshSocials)
            }
        }
    }

    fn push_chat(&mut self, sender: Option<PlayerId>, message: String) {
        if self.chat.len() >= MAX_CHAT_LINES {
            self.chat.pop_front();
        }
        self.chat.push_back(ChatLine { sender, message });
    }

    // -----------------------------------------------------------------
    // Local transitions
    // -----------------------------------------------------------------

    /// Marks a conversation as read and returns the count that was cleared.
    pub fn mark_read(&mut self, conversation: PlayerId) -> i32 {
        let Some(entry) = self.conversations.get_mut(&conversation) else {
            return 0;
        };
        let cleared = entry.unread;
        entry.unread = 0;
        cleared
    }

    /// Focuses one conversation; a focused conversation never accrues unread.
    pub fn focus_conversation(&mut self, conversation: Option<PlayerId>) -> i32 {
        self.focused_conversation = conversation;
        match conversation {
            Some(id) => self.mark_read(id),
            None => 0,
        }
    }

    /// Records an outgoing message locally: appends it and clears unread.
    pub fn record_outgoing(
        &mut self,
        conversation: PlayerId,
        message: ConversationMessage,
    ) -> Result<(), StateError> {
        if !self.messages.contains_key(&conversation) {
            cap("conversation message queues", self.messages.len(), MAX_CONVERSATIONS)?;
        }
        let queue = self.messages.entry(conversation).or_default();
        if queue.len() >= MAX_MESSAGES_PER_CONVERSATION {
            return Err(StateError::LimitExceeded {
                collection: "conversation messages",
                max: MAX_MESSAGES_PER_CONVERSATION,
            });
        }
        queue.push_back(message.clone());
        if let Some(entry) = self.conversations.get_mut(&conversation) {
            entry.latest_message = Some(message);
            entry.unread = 0;
        }
        Ok(())
    }

    /// Encodes a send request for a conversation.
    pub fn outgoing_request(
        conversation: PlayerId,
        contents: super::conversation::ConversationMessageContents,
    ) -> SendConversationMessageRequest {
        SendConversationMessageRequest {
            conversation_reference: Some(ConversationReference::conversation(conversation)),
            message_contents: Some(contents),
        }
    }

    /// Marks one friend as removed locally (mirrors the server ack).
    pub fn remove_friend(&mut self, friend: PlayerId) -> Option<FriendPresence> {
        self.friends.remove(&friend)
    }

    /// Marks one friend request as accepted locally; returns the pending entry.
    pub fn accept_request(&mut self, sender: PlayerId) -> Option<FriendRequest> {
        self.inbound_requests.remove(&sender)
    }

    /// Marks one outbound request as cancelled locally.
    pub fn cancel_request(&mut self, target: PlayerId) -> Option<FriendRequest> {
        self.outbound_requests.remove(&target)
    }

    /// Total unread across every conversation.
    pub fn total_unread(&self) -> i32 {
        self.conversations
            .values()
            .fold(0i32, |total, entry| total.saturating_add(entry.unread))
    }

    /// Friend usernames currently online, sorted.
    pub fn online_friends(&self) -> Vec<&FriendPresence> {
        let mut online: Vec<&FriendPresence> =
            self.friends.values().filter(|friend| friend.online).collect();
        online.sort_by(|a, b| a.username.cmp(&b.username));
        online
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lunar_net::proto::Timestamp;
    use crate::lunar_net::social::account::{
        DisplayChatMessagePush, DisplayNotificationPush, Notification, NotificationType,
        RemoveNotificationPush,
    };
    use crate::lunar_net::social::conversation::{
        ConversationMessageContents, ConversationSender, MessageKind, SystemEvent,
        SystemMessage, SystemNameChangeEvent,
    };
    use crate::lunar_net::social::friend::{
        OfflineFriend, OnlineFriend, FriendStatus as FriendStatusEnum,
    };

    fn online(id: PlayerId, name: &str) -> OnlineFriend {
        OnlineFriend {
            player: PlayerRef::new(id, name),
            status: FriendStatusEnum::Online,
            ..Default::default()
        }
    }

    fn conversation_push(id: PlayerId, message: ConversationMessage, updated: bool) -> Vec<u8> {
        ConversationMessagePush {
            conversation_reference: Some(ConversationReference::conversation(id)),
            message: Some(message),
            updated,
        }
        .encode()
    }

    fn message(id: PlayerId, sender: PlayerId, text: &str) -> ConversationMessage {
        ConversationMessage {
            id,
            sender: Some(ConversationSender {
                player: Some(PlayerRef::new(sender, "sender")),
            }),
            contents: Some(ConversationMessageContents {
                plain_text: text.to_string(),
                ..Default::default()
            }),
            kind: MessageKind::User,
            ..Default::default()
        }
    }

    #[test]
    fn friend_login_seeds_presence_and_requests() {
        let mut state = SocialState::new();
        let login = FriendLogin {
            current_status: FriendStatusEnum::Online,
            online_friends: vec![online(PlayerId::new(1, 1), "a")],
            offline_friends: vec![OfflineFriend {
                player: PlayerRef::new(PlayerId::new(2, 2), "b"),
                last_visible_online: Some(Timestamp::new(5, 0)),
                ..Default::default()
            }],
            allow_friend_requests: true,
            inbound_friend_add_requests: vec![FriendRequest {
                player: PlayerRef::new(PlayerId::new(3, 3), "c"),
                ..Default::default()
            }],
            outbound_friend_add_requests: vec![FriendRequest {
                player: PlayerRef::new(PlayerId::new(4, 4), "d"),
                ..Default::default()
            }],
            pinned_friends: vec![PlayerId::new(1, 1)],
            ..Default::default()
        };
        state.apply_friend_login(&login).unwrap();
        assert_eq!(state.friends.len(), 2);
        assert!(state.friends[&PlayerId::new(1, 1)].online);
        assert!(!state.friends[&PlayerId::new(2, 2)].online);
        assert_eq!(state.inbound_requests.len(), 1);
        assert_eq!(state.outbound_requests.len(), 1);
        assert!(state.pinned_friends.contains(&PlayerId::new(1, 1)));
        assert_eq!(state.online_friends().len(), 1);

        // Re-applying replaces instead of appending.
        state.apply_friend_login(&login).unwrap();
        assert_eq!(state.friends.len(), 2);
    }

    #[test]
    fn friend_presence_transitions() {
        let mut state = SocialState::new();
        let id = PlayerId::new(7, 7);
        let push = FriendStatusPush::OnlineFriend(online(id, "killywilly"));
        let event = state
            .apply_push(
                "type.googleapis.com/lunarclient.websocket.friend.v1.FriendStatusPush",
                &push.encode(),
            )
            .unwrap();
        assert_eq!(event, PushEvent::FriendOnline(id));
        assert!(state.friends[&id].online);

        let offline = FriendStatusPush::OfflineFriend(OfflineFriend {
            player: PlayerRef::new(id, "killywilly"),
            last_visible_online: Some(Timestamp::new(10, 0)),
            ..Default::default()
        });
        let event = state
            .apply_push(
                "type.googleapis.com/lunarclient.websocket.friend.v1.FriendStatusPush",
                &offline.encode(),
            )
            .unwrap();
        assert_eq!(event, PushEvent::FriendOffline(id));
        assert!(!state.friends[&id].online);
        assert_eq!(state.friends[&id].last_seen, Some(Timestamp::new(10, 0)));

        let removed = FriendRemovedYouPush { friend_uuid: id };
        state
            .apply_push(
                "type.googleapis.com/lunarclient.websocket.friend.v1.FriendRemovedYouPush",
                &removed.encode(),
            )
            .unwrap();
        assert!(!state.friends.contains_key(&id));
    }

    #[test]
    fn friend_request_lifecycle() {
        let mut state = SocialState::new();
        let sender = PlayerId::new(1, 2);
        let received = FriendRequestReceivedPush {
            sender: PlayerRef::new(sender, "sender"),
            ..Default::default()
        };
        state
            .apply_push(
                "type.googleapis.com/lunarclient.websocket.friend.v1.FriendRequestReceivedPush",
                &received.encode(),
            )
            .unwrap();
        assert!(state.inbound_requests.contains_key(&sender));

        let accepted = FriendRequestAcceptedPush {
            new_friend: PlayerRef::new(sender, "sender"),
        };
        state
            .apply_push(
                "type.googleapis.com/lunarclient.websocket.friend.v1.FriendRequestAcceptedPush",
                &accepted.encode(),
            )
            .unwrap();
        assert!(!state.inbound_requests.contains_key(&sender));
        assert!(state.friends.contains_key(&sender));

        let target = PlayerId::new(3, 4);
        state.outbound_requests.insert(
            target,
            FriendRequest { player: PlayerRef::new(target, "target"), ..Default::default() },
        );
        let denied = FriendRequestDeniedPush { denier_uuid: target };
        state
            .apply_push(
                "type.googleapis.com/lunarclient.websocket.friend.v1.FriendRequestDeniedPush",
                &denied.encode(),
            )
            .unwrap();
        assert!(state.outbound_requests.is_empty());
    }

    #[test]
    fn conversation_messages_accumulate_and_dedupe() {
        let mut state = SocialState::new();
        let conversation = PlayerId::new(9, 9);
        state
            .conversations
            .insert(conversation, ConversationEntry { id: conversation, ..Default::default() });
        let type_url =
            "type.googleapis.com/lunarclient.websocket.conversation.v1.ConversationMessagePush";

        let first = message(PlayerId::new(1, 1), PlayerId::new(2, 2), "one");
        let event = state
            .apply_push(type_url, &conversation_push(conversation, first.clone(), false))
            .unwrap();
        assert_eq!(
            event,
            PushEvent::ConversationMessage {
                conversation,
                message_id: first.id,
                updated: false
            }
        );
        assert_eq!(state.conversations[&conversation].unread, 1);
        assert_eq!(state.total_unread(), 1);

        // The same id again is an update, not a second message or unread bump.
        let edited = message(PlayerId::new(1, 1), PlayerId::new(2, 2), "one edited");
        let event = state
            .apply_push(type_url, &conversation_push(conversation, edited.clone(), true))
            .unwrap();
        assert_eq!(
            event,
            PushEvent::ConversationMessage {
                conversation,
                message_id: edited.id,
                updated: true
            }
        );
        assert_eq!(state.messages[&conversation].len(), 1);
        assert_eq!(state.conversations[&conversation].unread, 1);

        // A focused conversation does not accrue unread.
        state.focus_conversation(Some(conversation));
        let second = message(PlayerId::new(3, 3), PlayerId::new(2, 2), "two");
        state
            .apply_push(type_url, &conversation_push(conversation, second, false))
            .unwrap();
        assert_eq!(state.conversations[&conversation].unread, 0);
        assert_eq!(state.messages[&conversation].len(), 2);
    }

    #[test]
    fn conversation_removal_and_message_removal() {
        let mut state = SocialState::new();
        let conversation = PlayerId::new(1, 1);
        state
            .conversations
            .insert(conversation, ConversationEntry { id: conversation, ..Default::default() });
        state
            .messages
            .entry(conversation)
            .or_default()
            .push_back(message(PlayerId::new(5, 5), PlayerId::new(2, 2), "hi"));
        let remove = ConversationRemoveMessagePush {
            conversation_reference: Some(ConversationReference::conversation(conversation)),
            id: Some(PlayerId::new(5, 5)),
        };
        state
            .apply_push(
                "type.googleapis.com/lunarclient.websocket.conversation.v1.ConversationRemoveMessagePush",
                &remove.encode(),
            )
            .unwrap();
        assert!(state.messages[&conversation].is_empty());

        let removed = ConversationRemovedPush {
            conversation_reference: Some(ConversationReference::conversation(conversation)),
        };
        state
            .apply_push(
                "type.googleapis.com/lunarclient.websocket.conversation.v1.ConversationRemovedPush",
                &removed.encode(),
            )
            .unwrap();
        assert!(!state.conversations.contains_key(&conversation));
        assert!(!state.messages.contains_key(&conversation));
    }

    #[test]
    fn conversation_metadata_pushes_update_the_entry() {
        let mut state = SocialState::new();
        let conversation = PlayerId::new(1, 1);
        state
            .conversations
            .insert(conversation, ConversationEntry { id: conversation, ..Default::default() });

        let name = super::super::conversation::ConversationUpdateNamePush {
            conversation_reference: Some(ConversationReference::conversation(conversation)),
            invoker: None,
            name: "new name".into(),
        };
        state
            .apply_push(
                "type.googleapis.com/lunarclient.websocket.conversation.v1.ConversationUpdateNamePush",
                &name.encode(),
            )
            .unwrap();
        assert_eq!(state.conversations[&conversation].name, "new name");

        let policy = ConversationPolicyPush {
            conversation_reference: Some(ConversationReference::conversation(conversation)),
            policy: 2,
        };
        state
            .apply_push(
                "type.googleapis.com/lunarclient.websocket.conversation.v1.ConversationUpdateInvitePolicyPush",
                &policy.encode(),
            )
            .unwrap();
        assert_eq!(
            state.conversations[&conversation].invite_policy,
            InvitePolicy::Owner
        );
    }

    #[test]
    fn chat_and_notifications_are_bounded_logs() {
        let mut state = SocialState::new();
        let type_url = "type.googleapis.com/lunarclient.websocket.chat.v1.ReceiveChatPush";
        for index in 0..(MAX_CHAT_LINES + 10) {
            let push = ReceiveChatPush {
                sender_uuid: PlayerId::new(index as u64, 0),
                chat_message: format!("line {index}"),
            };
            state.apply_push(type_url, &push.encode()).unwrap();
        }
        assert_eq!(state.chat.len(), MAX_CHAT_LINES);
        assert_eq!(state.chat.front().unwrap().message, "line 10");

        let notification = Notification {
            id: PlayerId::new(1, 1),
            title: "title".into(),
            notification_type: NotificationType::General,
            ..Default::default()
        };
        let new = NewNotificationPush { notification: Some(notification) };
        state
            .apply_push(
                "type.googleapis.com/lunarclient.websocket.notification.v1.NewNotificationPush",
                &new.encode(),
            )
            .unwrap();
        assert_eq!(state.notifications.len(), 1);
        state
            .apply_push(
                "type.googleapis.com/lunarclient.websocket.notification.v1.RemoveNotificationPush",
                &RemoveNotificationPush { id: PlayerId::new(1, 1) }.encode(),
            )
            .unwrap();
        assert!(state.notifications.is_empty());
    }

    #[test]
    fn display_pushes_land_in_the_logs() {
        let mut state = SocialState::new();
        let display = DisplayNotificationPush {
            notification_title: "t".into(),
            notification_message: "m".into(),
        };
        let event = state
            .apply_push(
                "type.googleapis.com/lunarclient.websocket.notification.v1.DisplayNotificationPush",
                &display.encode(),
            )
            .unwrap();
        assert_eq!(
            event,
            PushEvent::NotificationDisplayed { title: "t".into(), message: "m".into() }
        );
        assert_eq!(state.notification_banners.len(), 1);

        let chat = DisplayChatMessagePush { chat_message: "system line".into() };
        state
            .apply_push(
                "type.googleapis.com/lunarclient.websocket.notification.v1.DisplayChatMessagePush",
                &chat.encode(),
            )
            .unwrap();
        assert_eq!(state.chat.back().unwrap().message, "system line");
        assert_eq!(state.chat.back().unwrap().sender, None);
    }

    #[test]
    fn system_message_event_decodes() {
        let system = SystemMessage {
            actor: None,
            event: Some(SystemEvent::NameChange(SystemNameChangeEvent {
                new_name: "renamed".into(),
            })),
        };
        let mut contents_message = ConversationMessage::default();
        contents_message.contents = Some(ConversationMessageContents {
            system: Some(system.clone()),
            ..Default::default()
        });
        let decoded = ConversationMessage::decode(&contents_message.encode()).unwrap();
        assert_eq!(
            decoded.contents.unwrap().system.unwrap().event,
            Some(SystemEvent::NameChange(SystemNameChangeEvent {
                new_name: "renamed".into()
            }))
        );
    }

    #[test]
    fn refresh_pushes_set_dirty_flags() {
        let mut state = SocialState::new();
        state
            .apply_push(
                "type.googleapis.com/lunarclient.websocket.conversation.v1.RefreshConversationsPush",
                &[],
            )
            .unwrap();
        assert!(state.dirty.conversations);
        state
            .apply_push(
                "type.googleapis.com/lunarclient.websocket.socials.v1.RefreshSocialsPush",
                &[],
            )
            .unwrap();
        assert!(state.dirty.socials);
    }

    #[test]
    fn unknown_push_is_reported_not_fatal() {
        let mut state = SocialState::new();
        assert_eq!(
            state.apply_push("type.googleapis.com/other.NewPush", &[1, 2, 3]).unwrap(),
            PushEvent::Unhandled("type.googleapis.com/other.NewPush".into())
        );
    }

    #[test]
    fn local_send_and_read_transitions() {
        let mut state = SocialState::new();
        let conversation = PlayerId::new(4, 4);
        state
            .conversations
            .insert(conversation, ConversationEntry { id: conversation, unread: 7, ..Default::default() });

        let request = SocialState::outgoing_request(
            conversation,
            ConversationMessageContents { plain_text: "hello".into(), ..Default::default() },
        );
        assert_eq!(
            request.conversation_reference,
            Some(ConversationReference::conversation(conversation))
        );

        let outgoing = message(PlayerId::new(8, 8), PlayerId::new(4, 4), "hello");
        state.record_outgoing(conversation, outgoing.clone()).unwrap();
        assert_eq!(state.messages[&conversation].back(), Some(&outgoing));
        assert_eq!(state.conversations[&conversation].unread, 0);

        state.conversations.get_mut(&conversation).unwrap().unread = 3;
        assert_eq!(state.total_unread(), 3);
        assert_eq!(state.mark_read(conversation), 3);
        assert_eq!(state.total_unread(), 0);
        assert_eq!(state.mark_read(PlayerId::new(0, 0)), 0);

        state.conversations.get_mut(&conversation).unwrap().unread = 2;
        assert_eq!(state.focus_conversation(Some(conversation)), 2);
        assert_eq!(state.focused_conversation, Some(conversation));
        assert_eq!(state.focus_conversation(None), 0);
        assert_eq!(state.focused_conversation, None);
    }

    #[test]
    fn friend_cap_fails_closed() {
        let mut state = SocialState::new();
        for index in 0..MAX_FRIENDS {
            state.friends.insert(
                PlayerId::new(index as u64, 0),
                FriendPresence::default(),
            );
        }
        let overflow = FriendStatusPush::OnlineFriend(online(PlayerId::new(9999, 0), "overflow"));
        assert!(matches!(
            state.apply_push(
                "type.googleapis.com/lunarclient.websocket.friend.v1.FriendStatusPush",
                &overflow.encode()
            ),
            Err(StateError::LimitExceeded { collection: "friends", max: MAX_FRIENDS })
        ));
    }

    #[test]
    fn malformed_push_fails_closed() {
        let mut state = SocialState::new();
        for value in [&b""[..], &[0xff, 0xff][..], &[0x0a, 0x7f, 0x01][..]] {
            assert!(state
                .apply_push(
                    "type.googleapis.com/lunarclient.websocket.friend.v1.FriendStatusPush",
                    value
                )
                .is_err());
            assert!(state
                .apply_push(
                    "type.googleapis.com/lunarclient.websocket.conversation.v1.ConversationMessagePush",
                    value
                )
                .is_err());
        }
    }
}
