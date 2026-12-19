//! Lunar websocket social layer: friends, conversations, chat, notifications,
//! socials, subscriptions and settings.
//!
//! Everything is reconstructed from the harvested protos in
//! `research/data/lunar-protocol-protos/proto/extracted/` (`research/93`
//! described them) and runs on the crate's existing bounded protobuf codec and
//! [`RpcChannel`](crate::lunar_net::rpc::RpcChannel):
//!
//! - [`common`] - player identities (`Uuid{high64, low64}`), colours, versions,
//!   linked socials.
//! - [`friend`] - presence, locations, friend requests and the 15
//!   `FriendService` messages.
//! - [`conversation`] - messenger models, the 24 `ConversationService`
//!   messages and every conversation push.
//! - [`account`] - chat, notifications, socials, subscription and settings.
//! - [`services`] - the static service RPC tables and the push registry.
//! - [`client`] - [`SocialClient`], typed calls over the RPC channel, push
//!   routing, and [`MockRpcTransport`] for offline tests.
//! - [`state`] - [`SocialState`], the friend/conversation/chat state machine.
//!
//! Nothing in this module opens a socket by itself. Every frame is bounded by
//! the 1 MiB protobuf codec and the WebSocket frame cap, and every malformed
//! frame is an error, never a panic.

pub mod account;
pub mod client;
pub mod common;
pub mod conversation;
pub mod friend;
pub mod services;
pub mod state;

pub use account::{
    Notification, NotificationType, PlayerCosmeticsPushV2, PlayerRadioPush, ReceiveChatPush,
    SendChatRequest, SendChatResponse, SettingEntry, SocialsLoginResponse, SubscribeV2Request,
    SubscribeV2Response, UnsubscribeRequest, UpdateClientSettingRequest,
    UpdateLauncherSettingRequest,
};
pub use client::{
    MockRpcTransport, SocialClient, SocialError, TypedMethod, MAX_FRAMES_PER_CALL,
    MAX_RPC_OUTPUT_BYTES, RPC_READ_TIMEOUT,
};
pub use common::{Color, GameVersion, PlayerId, PlayerRef, UserSocial};
pub use conversation::{
    Conversation, ConversationMessage, ConversationMessageContents, ConversationReference,
    ConversationType, MessageKind, PreSendAction,
};
pub use friend::{
    FriendLocation, FriendRequest, FriendStatus, LoginResponse as FriendLoginResponse,
    OfflineFriend, OnlineFriend,
};
pub use services::{
    push_kind, service, MethodSpec, PushKind, PushSpec, ServiceSpec, CHAT_SERVICE,
    CONVERSATION_SERVICE, FRIEND_SERVICE, NOTIFICATION_SERVICE, PUSHES, SERVICES,
    SETTING_SERVICE, SOCIALS_SERVICE, SUBSCRIBER_SERVICE,
};
pub use state::{
    ChatLine, ConversationEntry, DirtyFlags, FriendPresence, PushEvent, SocialState, StateError,
    MAX_CHAT_LINES, MAX_CONVERSATIONS, MAX_FRIENDS, MAX_MESSAGES_PER_CONVERSATION,
    MAX_NOTIFICATIONS, MAX_SETTINGS,
};
