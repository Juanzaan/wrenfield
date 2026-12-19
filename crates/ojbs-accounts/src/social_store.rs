//! Persistent social state for the Lunar websocket social layer.
//!
//! [`crate::lunar_net::social`] keeps one session's friends, requests,
//! conversations and settings in memory. This module is the part that survives
//! a restart: the same data, serializable, capped, and written to
//! `%APPDATA%\ojbs\social.json` (or a configured path).
//!
//! - [`SocialStore`] - the whole document. Every collection has a hard cap
//!   ([`MAX_FRIENDS`], [`MAX_PENDING_REQUESTS`], [`MAX_CONVERSATIONS`], ...)
//!   and the encoded document is capped at [`MAX_SOCIAL_STORE_BYTES`].
//! - [`SocialEvent`] - one decoded server push or local UI action reduced to
//!   what the store keeps; [`SocialStore::apply`] is the pure transition.
//! - [`SocialStore::save`] - atomic replace: encode, write a temp file, fsync,
//!   copy the previous file to `social.json.bak`, rename over the original.
//!   A crash leaves either the old file or the new one, never half of each.
//!   [`SocialStore::load`] refuses oversized, over-deep or malformed files.
//!
//! Parsing is tolerant in exactly two ways: missing fields take their
//! documented default, and unknown fields are kept verbatim in each `extra`
//! map, so data written by a newer Lunar build survives a write from an older
//! one. Scalars are clamped on load; collections are truncated on load. What
//! cannot be understood at all (bad JSON, wrong types, an unsupported version)
//! is an error, never a guess.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::limits::{json_depth, MAX_JSON_DEPTH};

// ---------------------------------------------------------------------------
// Caps
// ---------------------------------------------------------------------------

/// Version written by this build. A newer file is refused, not downgraded.
pub const SOCIAL_STORE_VERSION: u32 = 1;

/// Largest social store file read or written (16 MiB).
pub const MAX_SOCIAL_STORE_BYTES: usize = 16 * 1024 * 1024;

pub const MAX_FRIENDS: usize = 512;
pub const MAX_PENDING_REQUESTS: usize = 256;
pub const MAX_CONVERSATIONS: usize = 512;
pub const MAX_MESSAGES_PER_CONVERSATION: usize = 500;
pub const MAX_PARTICIPANTS_PER_CONVERSATION: usize = 512;

/// Longest chat message text kept (the protobuf frame cap is larger).
pub const MAX_MESSAGE_BYTES: usize = 16 * 1024;
pub const MAX_NAME_BYTES: usize = 128;
pub const MAX_NOTE_BYTES: usize = 1024;
pub const MAX_GROUP_BYTES: usize = 64;
pub const MAX_STATUS_BYTES: usize = 64;
pub const MAX_ID_BYTES: usize = 64;
pub const MAX_SETTING_BYTES: usize = 64;

/// Unread counters match the in-memory state machine's `i32`.
pub const MAX_UNREAD: u32 = i32::MAX as u32;

// ---------------------------------------------------------------------------
// Errors
// ---------------------------------------------------------------------------

/// Everything that can go wrong reading, writing or bounding the store.
#[derive(Debug)]
pub enum SocialStoreError {
    Io { path: PathBuf, source: io::Error },
    Parse { path: PathBuf, message: String },
    LimitExceeded { collection: &'static str, max: usize },
    Invalid { field: &'static str, message: String },
}

impl SocialStoreError {
    fn parse(message: impl Into<String>) -> Self {
        Self::Parse { path: PathBuf::new(), message: message.into() }
    }

    fn invalid(field: &'static str, message: impl Into<String>) -> Self {
        Self::Invalid { field, message: message.into() }
    }

    /// Fills in the file path for errors raised by a path-less parser.
    fn with_path(self, path: &Path) -> Self {
        match self {
            Self::Parse { path: inner, message } if inner.as_os_str().is_empty() => {
                Self::Parse { path: path.to_path_buf(), message }
            }
            other => other,
        }
    }
}

impl fmt::Display for SocialStoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io { path, source } => write!(f, "{}: {source}", path.display()),
            Self::Parse { path, message } if path.as_os_str().is_empty() => {
                write!(f, "not a usable social store: {message}")
            }
            Self::Parse { path, message } => {
                write!(f, "{}: not a usable social store: {message}", path.display())
            }
            Self::LimitExceeded { collection, max } => {
                write!(f, "{collection} is full ({max} entries)")
            }
            Self::Invalid { field, message } => write!(f, "invalid {field}: {message}"),
        }
    }
}

impl std::error::Error for SocialStoreError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io { source, .. } => Some(source),
            _ => None,
        }
    }
}

// ---------------------------------------------------------------------------
// Presence
// ---------------------------------------------------------------------------

/// A friend's presence. Known Lunar values are typed; a status this build does
/// not know is kept as [`Presence::Unknown`] so a newer server never loses data
/// and an older file never fails to load.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(from = "String", into = "String")]
pub enum Presence {
    #[default]
    Offline,
    Online,
    Away,
    Busy,
    Invisible,
    Unknown(String),
}

impl Presence {
    /// Parses the wire name (`OnlineFriendStatus` names, case-insensitive).
    pub fn from_wire(value: &str) -> Self {
        let trimmed = value.trim();
        match trimmed.to_ascii_lowercase().as_str() {
            "" | "offline" => Presence::Offline,
            "online" => Presence::Online,
            "away" => Presence::Away,
            "busy" => Presence::Busy,
            "invisible" => Presence::Invisible,
            _ => Presence::Unknown(truncate(trimmed, MAX_STATUS_BYTES)),
        }
    }

    pub fn as_str(&self) -> &str {
        match self {
            Presence::Offline => "offline",
            Presence::Online => "online",
            Presence::Away => "away",
            Presence::Busy => "busy",
            Presence::Invisible => "invisible",
            Presence::Unknown(value) => value,
        }
    }

    /// Whether the friend is connected and visible in the list.
    pub fn is_online(&self) -> bool {
        matches!(self, Presence::Online | Presence::Away | Presence::Busy | Presence::Invisible)
    }

    fn normalize(&mut self) {
        let wire = self.as_str().to_string();
        *self = Presence::from_wire(&wire);
    }
}

impl fmt::Display for Presence {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl From<String> for Presence {
    fn from(value: String) -> Self {
        Presence::from_wire(&value)
    }
}

impl From<Presence> for String {
    fn from(value: Presence) -> Self {
        value.as_str().to_string()
    }
}

// ---------------------------------------------------------------------------
// Persisted records
// ---------------------------------------------------------------------------

/// One friend as persisted between sessions. Server-owned fields
/// (`name`, `status`, `last_seen`) are refreshed by pushes; the local-only
/// fields (`note`, `favourite`, `group`) are never touched by one.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StoredFriend {
    /// Canonical UUID text, lowercased.
    #[serde(default)]
    pub uuid: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub status: Presence,
    /// Unix seconds of the last presence update; 0 means unknown.
    #[serde(default)]
    pub last_seen: u64,
    /// Local-only free text the user attached.
    #[serde(default)]
    pub note: String,
    #[serde(default)]
    pub favourite: bool,
    /// Local-only grouping label.
    #[serde(default)]
    pub group: String,
    /// Fields written by a newer version, kept verbatim.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl StoredFriend {
    pub fn new(uuid: impl Into<String>, name: impl Into<String>) -> Self {
        let uuid = uuid.into();
        let name = name.into();
        Self {
            uuid: normalize_id(&uuid),
            name: truncate(name.trim(), MAX_NAME_BYTES),
            ..Self::default()
        }
    }

    pub fn is_online(&self) -> bool {
        self.status.is_online()
    }

    fn normalize(&mut self) {
        self.uuid = normalize_id(&self.uuid);
        self.name = truncate(self.name.trim(), MAX_NAME_BYTES);
        self.status.normalize();
        self.note = truncate(&self.note, MAX_NOTE_BYTES);
        self.group = truncate(self.group.trim(), MAX_GROUP_BYTES);
    }

    fn validate(&self) -> Result<(), SocialStoreError> {
        if self.uuid.is_empty() {
            return Err(SocialStoreError::invalid("friend uuid", "is empty"));
        }
        check_len("friend uuid", &self.uuid, MAX_ID_BYTES)?;
        check_len("friend name", &self.name, MAX_NAME_BYTES)?;
        check_len("friend note", &self.note, MAX_NOTE_BYTES)?;
        check_len("friend group", &self.group, MAX_GROUP_BYTES)?;
        check_len("friend status", self.status.as_str(), MAX_STATUS_BYTES)
    }
}

/// Which side of a friend request a pending entry is on.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default, Serialize, Deserialize,
)]
#[serde(rename_all = "lowercase")]
pub enum RequestDirection {
    #[default]
    Incoming,
    Outgoing,
}

impl RequestDirection {
    pub fn as_str(self) -> &'static str {
        match self {
            RequestDirection::Incoming => "incoming",
            RequestDirection::Outgoing => "outgoing",
        }
    }
}

impl fmt::Display for RequestDirection {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// One pending friend request, inbound or outbound.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PendingRequest {
    #[serde(default)]
    pub uuid: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub direction: RequestDirection,
    /// Unix seconds the request was sent; 0 means unknown.
    #[serde(default)]
    pub sent_at: u64,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl PendingRequest {
    fn normalize(&mut self) {
        self.uuid = normalize_id(&self.uuid);
        self.name = truncate(self.name.trim(), MAX_NAME_BYTES);
    }

    fn validate(&self) -> Result<(), SocialStoreError> {
        if self.uuid.is_empty() {
            return Err(SocialStoreError::invalid("friend request uuid", "is empty"));
        }
        check_len("friend request uuid", &self.uuid, MAX_ID_BYTES)?;
        check_len("friend request name", &self.name, MAX_NAME_BYTES)
    }
}

/// One chat message as persisted. Kept in [`StoredConversation::messages`]
/// and duplicated as [`StoredConversation::last_message`] for list previews.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StoredMessage {
    /// Server message id; the dedupe key.
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub sender: String,
    #[serde(default)]
    pub sender_name: String,
    /// Unix seconds; 0 means unknown.
    #[serde(default)]
    pub at: u64,
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub edited: bool,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl StoredMessage {
    pub fn new(
        id: impl Into<String>,
        sender: impl Into<String>,
        text: impl Into<String>,
    ) -> Self {
        let id = id.into();
        let sender = sender.into();
        let text = text.into();
        Self {
            id: normalize_id(&id),
            sender: normalize_id(&sender),
            text: truncate(&text, MAX_MESSAGE_BYTES),
            ..Self::default()
        }
    }

    fn normalize(&mut self) {
        self.id = normalize_id(&self.id);
        self.sender = normalize_id(&self.sender);
        self.sender_name = truncate(self.sender_name.trim(), MAX_NAME_BYTES);
        self.text = truncate(&self.text, MAX_MESSAGE_BYTES);
    }

    fn validate(&self) -> Result<(), SocialStoreError> {
        if self.id.is_empty() {
            return Err(SocialStoreError::invalid("message id", "is empty"));
        }
        check_len("message id", &self.id, MAX_ID_BYTES)?;
        check_len("message sender", &self.sender, MAX_ID_BYTES)?;
        check_len("message sender name", &self.sender_name, MAX_NAME_BYTES)?;
        check_len("message text", &self.text, MAX_MESSAGE_BYTES)
    }
}

/// One conversation with its unread counter, mute flag and bounded history.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StoredConversation {
    #[serde(default)]
    pub id: String,
    /// Participant UUIDs, deduplicated.
    #[serde(default)]
    pub participants: Vec<String>,
    #[serde(default)]
    pub unread: u32,
    #[serde(default)]
    pub last_message: Option<StoredMessage>,
    #[serde(default)]
    pub muted: bool,
    /// Oldest first, capped at [`MAX_MESSAGES_PER_CONVERSATION`].
    #[serde(default)]
    pub messages: Vec<StoredMessage>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl StoredConversation {
    fn normalize(&mut self) {
        self.id = normalize_id(&self.id);
        self.participants = normalize_participants(std::mem::take(&mut self.participants));
        self.participants.truncate(MAX_PARTICIPANTS_PER_CONVERSATION);
        self.unread = self.unread.min(MAX_UNREAD);
        self.messages = dedupe_keep_last(std::mem::take(&mut self.messages), |message| {
            message.id.trim().to_ascii_lowercase()
        });
        for message in &mut self.messages {
            message.normalize();
        }
        self.messages.retain(|message| !message.id.is_empty());
        if self.messages.len() > MAX_MESSAGES_PER_CONVERSATION {
            let excess = self.messages.len() - MAX_MESSAGES_PER_CONVERSATION;
            self.messages.drain(..excess);
        }
        if let Some(mut last) = self.last_message.take() {
            last.normalize();
            self.last_message = if self.messages.iter().any(|message| message.id == last.id) {
                Some(last)
            } else {
                self.messages.last().cloned().or(Some(last))
            };
        }
        if self.last_message.is_none() {
            self.last_message = self.messages.last().cloned();
        }
    }

    fn validate(&self) -> Result<(), SocialStoreError> {
        if self.id.is_empty() {
            return Err(SocialStoreError::invalid("conversation id", "is empty"));
        }
        check_len("conversation id", &self.id, MAX_ID_BYTES)?;
        if self.participants.len() > MAX_PARTICIPANTS_PER_CONVERSATION {
            return Err(SocialStoreError::LimitExceeded {
                collection: "conversation participants",
                max: MAX_PARTICIPANTS_PER_CONVERSATION,
            });
        }
        for participant in &self.participants {
            if participant.is_empty() {
                return Err(SocialStoreError::invalid("conversation participant", "is empty"));
            }
            check_len("conversation participant", participant, MAX_ID_BYTES)?;
        }
        if self.messages.len() > MAX_MESSAGES_PER_CONVERSATION {
            return Err(SocialStoreError::LimitExceeded {
                collection: "conversation messages",
                max: MAX_MESSAGES_PER_CONVERSATION,
            });
        }
        for message in &self.messages {
            message.validate()?;
        }
        if let Some(last) = &self.last_message {
            last.validate()?;
        }
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// Settings
// ---------------------------------------------------------------------------

fn default_true() -> bool {
    true
}

fn default_visibility() -> String {
    "friends".to_string()
}

/// Who may see presence, country flags, and send group invites.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PrivacySettings {
    #[serde(default = "default_true")]
    pub allow_friend_requests: bool,
    /// `everyone`, `friends` or `noone` (kept as text for forward compatibility).
    #[serde(default = "default_visibility")]
    pub last_seen_visibility: String,
    #[serde(default = "default_visibility")]
    pub country_flag_visibility: String,
    #[serde(default = "default_visibility")]
    pub group_invite_privacy: String,
    #[serde(default = "default_true")]
    pub show_status: bool,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl Default for PrivacySettings {
    fn default() -> Self {
        Self {
            allow_friend_requests: true,
            last_seen_visibility: default_visibility(),
            country_flag_visibility: default_visibility(),
            group_invite_privacy: default_visibility(),
            show_status: true,
            extra: Map::new(),
        }
    }
}

impl PrivacySettings {
    fn normalize(&mut self) {
        self.last_seen_visibility = normalize_choice(&self.last_seen_visibility, "friends");
        self.country_flag_visibility = normalize_choice(&self.country_flag_visibility, "friends");
        self.group_invite_privacy = normalize_choice(&self.group_invite_privacy, "friends");
    }

    fn validate(&self) -> Result<(), SocialStoreError> {
        check_len("last seen visibility", &self.last_seen_visibility, MAX_SETTING_BYTES)?;
        check_len("country flag visibility", &self.country_flag_visibility, MAX_SETTING_BYTES)?;
        check_len("group invite privacy", &self.group_invite_privacy, MAX_SETTING_BYTES)
    }
}

/// Which social events raise a notification.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NotificationSettings {
    #[serde(default)]
    pub friend_online: bool,
    #[serde(default = "default_true")]
    pub friend_requests: bool,
    #[serde(default = "default_true")]
    pub messages: bool,
    #[serde(default = "default_true")]
    pub mentions: bool,
    #[serde(default)]
    pub sounds: bool,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl Default for NotificationSettings {
    fn default() -> Self {
        Self {
            friend_online: false,
            friend_requests: true,
            messages: true,
            mentions: true,
            sounds: false,
            extra: Map::new(),
        }
    }
}

/// Privacy plus notifications, the two setting groups the social layer owns.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SocialSettings {
    #[serde(default)]
    pub privacy: PrivacySettings,
    #[serde(default)]
    pub notifications: NotificationSettings,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl SocialSettings {
    fn normalize(&mut self) {
        self.privacy.normalize();
    }

    fn validate(&self) -> Result<(), SocialStoreError> {
        self.privacy.validate()
    }
}

// ---------------------------------------------------------------------------
// The store
// ---------------------------------------------------------------------------

fn default_version() -> u32 {
    SOCIAL_STORE_VERSION
}

/// The whole persisted social document.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SocialStore {
    #[serde(default = "default_version")]
    pub version: u32,
    #[serde(default)]
    pub friends: Vec<StoredFriend>,
    #[serde(default)]
    pub requests: Vec<PendingRequest>,
    #[serde(default)]
    pub conversations: BTreeMap<String, StoredConversation>,
    #[serde(default)]
    pub settings: SocialSettings,
    /// Fields written by a newer version, kept verbatim.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl Default for SocialStore {
    fn default() -> Self {
        Self {
            version: SOCIAL_STORE_VERSION,
            friends: Vec::new(),
            requests: Vec::new(),
            conversations: BTreeMap::new(),
            settings: SocialSettings::default(),
            extra: Map::new(),
        }
    }
}

impl SocialStore {
    pub fn new() -> Self {
        Self::default()
    }

    /// `%APPDATA%\ojbs\social.json`, or a relative fallback when APPDATA is
    /// unset (matching the account store).
    pub fn default_path() -> PathBuf {
        default_social_path()
    }

    // -----------------------------------------------------------------
    // Queries
    // -----------------------------------------------------------------

    pub fn friend(&self, uuid: &str) -> Option<&StoredFriend> {
        let uuid = normalize_id(uuid);
        self.friends.iter().find(|friend| friend.uuid == uuid)
    }

    pub fn request(&self, uuid: &str, direction: RequestDirection) -> Option<&PendingRequest> {
        let uuid = normalize_id(uuid);
        self.requests
            .iter()
            .find(|request| request.uuid == uuid && request.direction == direction)
    }

    pub fn conversation(&self, id: &str) -> Option<&StoredConversation> {
        let id = normalize_id(id);
        self.conversations.get(&id)
    }

    /// Connected friends, sorted by name then UUID.
    pub fn online_friends(&self) -> Vec<&StoredFriend> {
        let mut online: Vec<&StoredFriend> =
            self.friends.iter().filter(|friend| friend.is_online()).collect();
        online.sort_by(|a, b| a.name.cmp(&b.name).then_with(|| a.uuid.cmp(&b.uuid)));
        online
    }

    /// Unread messages across every conversation, saturated.
    pub fn total_unread(&self) -> u32 {
        self.conversations.values().fold(0u32, |total, conversation| {
            total.saturating_add(conversation.unread).min(MAX_UNREAD)
        })
    }

    // -----------------------------------------------------------------
    // Local mutators (UI actions the server does not push back)
    // -----------------------------------------------------------------

    /// Attaches a note to a friend. Returns false when the friend is unknown.
    /// The note is clamped to [`MAX_NOTE_BYTES`].
    pub fn set_note(&mut self, uuid: &str, note: &str) -> bool {
        let uuid = normalize_id(uuid);
        match self.friends.iter_mut().find(|friend| friend.uuid == uuid) {
            Some(friend) => {
                friend.note = truncate(note, MAX_NOTE_BYTES);
                true
            }
            None => false,
        }
    }

    /// Pins or unpins a friend. Returns false when the friend is unknown.
    pub fn set_favourite(&mut self, uuid: &str, favourite: bool) -> bool {
        let uuid = normalize_id(uuid);
        match self.friends.iter_mut().find(|friend| friend.uuid == uuid) {
            Some(friend) => {
                friend.favourite = favourite;
                true
            }
            None => false,
        }
    }

    /// Sets a friend's group label, clamped to [`MAX_GROUP_BYTES`].
    pub fn set_group(&mut self, uuid: &str, group: &str) -> bool {
        let uuid = normalize_id(uuid);
        match self.friends.iter_mut().find(|friend| friend.uuid == uuid) {
            Some(friend) => {
                friend.group = truncate(group.trim(), MAX_GROUP_BYTES);
                true
            }
            None => false,
        }
    }

    /// Marks a conversation read; returns the count that was cleared.
    pub fn mark_read(&mut self, id: &str) -> u32 {
        let id = normalize_id(id);
        match self.conversations.get_mut(&id) {
            Some(conversation) => std::mem::take(&mut conversation.unread),
            None => 0,
        }
    }

    /// Forces at least one unread; returns the new count (0 if unknown).
    pub fn mark_unread(&mut self, id: &str) -> u32 {
        let id = normalize_id(id);
        match self.conversations.get_mut(&id) {
            Some(conversation) => {
                if conversation.unread == 0 {
                    conversation.unread = 1;
                }
                conversation.unread
            }
            None => 0,
        }
    }

    /// Mutes or unmutes a conversation; returns whether anything changed.
    pub fn set_muted(&mut self, id: &str, muted: bool) -> bool {
        let id = normalize_id(id);
        match self.conversations.get_mut(&id) {
            Some(conversation) if conversation.muted != muted => {
                conversation.muted = muted;
                true
            }
            _ => false,
        }
    }

    // -----------------------------------------------------------------
    // Pure transitions
    // -----------------------------------------------------------------

    /// Applies one decoded push or local action. On error the store is left
    /// exactly as it was: every cap is checked before anything is inserted.
    pub fn apply(&mut self, event: SocialEvent) -> Result<EventOutcome, SocialStoreError> {
        match event {
            SocialEvent::FriendOnline { uuid, name, status, at } => {
                let (index, created) = self.upsert_friend(&uuid, &name)?;
                let friend = &mut self.friends[index];
                if !name.trim().is_empty() {
                    friend.name = truncate(name.trim(), MAX_NAME_BYTES);
                }
                friend.status = status;
                friend.last_seen = at;
                Ok(EventOutcome::Friend { uuid: friend.uuid.clone(), created })
            }
            SocialEvent::FriendOffline { uuid, last_seen } => {
                let (index, created) = self.upsert_friend(&uuid, "")?;
                let friend = &mut self.friends[index];
                friend.status = Presence::Offline;
                // A push without a timestamp must not erase the last known one.
                if last_seen > 0 {
                    friend.last_seen = last_seen;
                }
                Ok(EventOutcome::Friend { uuid: friend.uuid.clone(), created })
            }
            SocialEvent::FriendRemoved { uuid } => {
                let uuid = normalize_id(&uuid);
                let removed = match self.friends.iter().position(|friend| friend.uuid == uuid) {
                    Some(index) => {
                        self.friends.remove(index);
                        true
                    }
                    None => false,
                };
                Ok(EventOutcome::FriendRemoved { uuid, removed })
            }
            SocialEvent::RequestReceived { uuid, name, at } => {
                let created =
                    self.upsert_request(&uuid, &name, RequestDirection::Incoming, at)?;
                Ok(EventOutcome::Request {
                    uuid: normalize_id(&uuid),
                    direction: RequestDirection::Incoming,
                    created,
                })
            }
            SocialEvent::RequestSent { uuid, name, at } => {
                let created =
                    self.upsert_request(&uuid, &name, RequestDirection::Outgoing, at)?;
                Ok(EventOutcome::Request {
                    uuid: normalize_id(&uuid),
                    direction: RequestDirection::Outgoing,
                    created,
                })
            }
            SocialEvent::RequestAccepted { uuid, name } => {
                let uuid = normalize_id(&uuid);
                if uuid.is_empty() {
                    return Err(SocialStoreError::invalid("friend request uuid", "is empty"));
                }
                // The new friend must fit before any request is cleared.
                if !self.friends.iter().any(|friend| friend.uuid == uuid) {
                    cap("friends", self.friends.len(), MAX_FRIENDS)?;
                }
                let cleared = self.clear_requests(&uuid);
                let (index, created) = self.upsert_friend(&uuid, &name)?;
                if !name.trim().is_empty() {
                    self.friends[index].name = truncate(name.trim(), MAX_NAME_BYTES);
                }
                Ok(EventOutcome::FriendAccepted { uuid, created, cleared })
            }
            SocialEvent::RequestDenied { uuid } | SocialEvent::RequestCanceled { uuid } => {
                let uuid = normalize_id(&uuid);
                let cleared = self.clear_requests(&uuid);
                Ok(EventOutcome::RequestCleared { uuid, cleared })
            }
            SocialEvent::ConversationAdded { id, participants } => {
                let id = normalize_id(&id);
                if id.is_empty() {
                    return Err(SocialStoreError::invalid("conversation id", "is empty"));
                }
                let incoming = normalize_participants(participants);
                if incoming.len() > MAX_PARTICIPANTS_PER_CONVERSATION {
                    return Err(SocialStoreError::LimitExceeded {
                        collection: "conversation participants",
                        max: MAX_PARTICIPANTS_PER_CONVERSATION,
                    });
                }
                if let Some(conversation) = self.conversations.get_mut(&id) {
                    let mut merged = conversation.participants.clone();
                    for participant in &incoming {
                        if !merged.contains(participant) {
                            merged.push(participant.clone());
                        }
                    }
                    if merged.len() > MAX_PARTICIPANTS_PER_CONVERSATION {
                        return Err(SocialStoreError::LimitExceeded {
                            collection: "conversation participants",
                            max: MAX_PARTICIPANTS_PER_CONVERSATION,
                        });
                    }
                    conversation.participants = merged;
                    Ok(EventOutcome::Conversation { id, created: false })
                } else {
                    cap("conversations", self.conversations.len(), MAX_CONVERSATIONS)?;
                    self.conversations.insert(
                        id.clone(),
                        StoredConversation {
                            id: id.clone(),
                            participants: incoming,
                            ..Default::default()
                        },
                    );
                    Ok(EventOutcome::Conversation { id, created: true })
                }
            }
            SocialEvent::ConversationRemoved { id } => {
                let id = normalize_id(&id);
                let removed = self.conversations.remove(&id).is_some();
                Ok(EventOutcome::ConversationRemoved { id, removed })
            }
            SocialEvent::MessageReceived { conversation, message } => {
                self.append_message(&conversation, message, false)
            }
            SocialEvent::MessageSent { conversation, message } => {
                self.append_message(&conversation, message, true)
            }
            SocialEvent::MessageRemoved { conversation, message } => {
                let conversation = normalize_id(&conversation);
                let message = normalize_id(&message);
                let mut removed = false;
                if let Some(entry) = self.conversations.get_mut(&conversation) {
                    let before = entry.messages.len();
                    entry.messages.retain(|queued| queued.id != message);
                    removed = entry.messages.len() != before;
                    let stale_last = entry
                        .last_message
                        .as_ref()
                        .map(|last| !entry.messages.iter().any(|queued| queued.id == last.id))
                        .unwrap_or(false);
                    if stale_last {
                        entry.last_message = entry.messages.last().cloned();
                    }
                }
                Ok(EventOutcome::MessageRemoved { conversation, message, removed })
            }
            SocialEvent::MessagesCleared { conversation, sender } => {
                let conversation = normalize_id(&conversation);
                let sender = sender.map(|sender| normalize_id(&sender));
                let mut cleared = 0;
                if let Some(entry) = self.conversations.get_mut(&conversation) {
                    let before = entry.messages.len();
                    match &sender {
                        Some(sender) => {
                            entry.messages.retain(|queued| &queued.sender != sender)
                        }
                        None => entry.messages.clear(),
                    }
                    cleared = before - entry.messages.len();
                    let stale_last = entry
                        .last_message
                        .as_ref()
                        .map(|last| !entry.messages.iter().any(|queued| queued.id == last.id))
                        .unwrap_or(false);
                    if stale_last {
                        entry.last_message = entry.messages.last().cloned();
                    }
                }
                Ok(EventOutcome::MessagesCleared { conversation, sender, cleared })
            }
            SocialEvent::ConversationRead { id } => {
                let id = normalize_id(&id);
                let cleared = self.mark_read(&id);
                let unread = self.conversations.get(&id).map(|c| c.unread).unwrap_or(0);
                Ok(EventOutcome::UnreadChanged { conversation: id, unread, cleared })
            }
            SocialEvent::ConversationUnread { id } => {
                let id = normalize_id(&id);
                let unread = self.mark_unread(&id);
                Ok(EventOutcome::UnreadChanged { conversation: id, unread, cleared: 0 })
            }
        }
    }

    fn upsert_friend(&mut self, uuid: &str, name: &str) -> Result<(usize, bool), SocialStoreError> {
        let uuid = normalize_id(uuid);
        if uuid.is_empty() {
            return Err(SocialStoreError::invalid("friend uuid", "is empty"));
        }
        if let Some(index) = self.friends.iter().position(|friend| friend.uuid == uuid) {
            return Ok((index, false));
        }
        cap("friends", self.friends.len(), MAX_FRIENDS)?;
        self.friends.push(StoredFriend::new(uuid, truncate(name.trim(), MAX_NAME_BYTES)));
        Ok((self.friends.len() - 1, true))
    }

    fn upsert_request(
        &mut self,
        uuid: &str,
        name: &str,
        direction: RequestDirection,
        at: u64,
    ) -> Result<bool, SocialStoreError> {
        let uuid = normalize_id(uuid);
        if uuid.is_empty() {
            return Err(SocialStoreError::invalid("friend request uuid", "is empty"));
        }
        if let Some(request) = self
            .requests
            .iter_mut()
            .find(|request| request.uuid == uuid && request.direction == direction)
        {
            if !name.trim().is_empty() {
                request.name = truncate(name.trim(), MAX_NAME_BYTES);
            }
            if at > 0 {
                request.sent_at = at;
            }
            return Ok(false);
        }
        cap("pending friend requests", self.requests.len(), MAX_PENDING_REQUESTS)?;
        self.requests.push(PendingRequest {
            uuid,
            name: truncate(name.trim(), MAX_NAME_BYTES),
            direction,
            sent_at: at,
            extra: Map::new(),
        });
        Ok(true)
    }

    /// Removes every pending request for one player, both directions, and
    /// returns which ones were there.
    fn clear_requests(&mut self, uuid: &str) -> Vec<RequestDirection> {
        let mut cleared = Vec::new();
        let mut kept = Vec::new();
        for request in std::mem::take(&mut self.requests) {
            if request.uuid == uuid {
                cleared.push(request.direction);
            } else {
                kept.push(request);
            }
        }
        self.requests = kept;
        cleared.sort();
        cleared
    }

    fn ensure_conversation(&mut self, id: &str) -> Result<(), SocialStoreError> {
        if self.conversations.contains_key(id) {
            return Ok(());
        }
        cap("conversations", self.conversations.len(), MAX_CONVERSATIONS)?;
        self.conversations.insert(
            id.to_string(),
            StoredConversation { id: id.to_string(), ..Default::default() },
        );
        Ok(())
    }

    fn append_message(
        &mut self,
        conversation: &str,
        mut message: StoredMessage,
        outgoing: bool,
    ) -> Result<EventOutcome, SocialStoreError> {
        let conversation = normalize_id(conversation);
        if conversation.is_empty() {
            return Err(SocialStoreError::invalid("conversation id", "is empty"));
        }
        message.normalize();
        if message.id.is_empty() {
            return Err(SocialStoreError::invalid("message id", "is empty"));
        }
        self.ensure_conversation(&conversation)?;
        let entry = self
            .conversations
            .get_mut(&conversation)
            .expect("conversation was just ensured");
        if let Some(index) =
            entry.messages.iter().position(|queued| queued.id == message.id)
        {
            // Same id: an edit, never a second message or an unread bump.
            entry.messages[index] = message.clone();
            if entry.last_message.as_ref().map(|last| last.id.as_str())
                == Some(message.id.as_str())
            {
                entry.last_message = Some(message.clone());
            }
            return Ok(EventOutcome::Message {
                conversation,
                message: message.id,
                updated: true,
            });
        }
        if entry.messages.len() >= MAX_MESSAGES_PER_CONVERSATION {
            return Err(SocialStoreError::LimitExceeded {
                collection: "conversation messages",
                max: MAX_MESSAGES_PER_CONVERSATION,
            });
        }
        entry.messages.push(message.clone());
        entry.last_message = Some(message.clone());
        if outgoing {
            entry.unread = 0;
        } else {
            entry.unread = entry.unread.saturating_add(1).min(MAX_UNREAD);
        }
        Ok(EventOutcome::Message { conversation, message: message.id, updated: false })
    }

    // -----------------------------------------------------------------
    // Persistence
    // -----------------------------------------------------------------

    /// Parses, bounds and repairs one JSON document. Unknown fields survive.
    pub fn from_json_str(text: &str) -> Result<Self, SocialStoreError> {
        let text = text.strip_prefix('\u{feff}').unwrap_or(text);
        if text.len() > MAX_SOCIAL_STORE_BYTES {
            return Err(SocialStoreError::parse(format!(
                "social store is larger than {MAX_SOCIAL_STORE_BYTES} bytes"
            )));
        }
        let value: Value = serde_json::from_str(text)
            .map_err(|error| SocialStoreError::parse(error.to_string()))?;
        if !value.is_object() {
            return Err(SocialStoreError::parse("the document is not a JSON object"));
        }
        if json_depth(&value) > MAX_JSON_DEPTH {
            return Err(SocialStoreError::parse(format!(
                "nested deeper than {MAX_JSON_DEPTH} levels"
            )));
        }
        let mut store: SocialStore = serde_json::from_value(value)
            .map_err(|error| SocialStoreError::parse(error.to_string()))?;
        store.normalize()?;
        Ok(store)
    }

    /// Serializes to pretty JSON with a trailing newline, refusing a document
    /// over [`MAX_SOCIAL_STORE_BYTES`].
    pub fn to_json_string(&self) -> Result<String, SocialStoreError> {
        let mut encoded = serde_json::to_string_pretty(self)
            .map_err(|error| SocialStoreError::parse(error.to_string()))?;
        encoded.push('\n');
        if encoded.len() > MAX_SOCIAL_STORE_BYTES {
            return Err(SocialStoreError::parse(format!(
                "social store is larger than {MAX_SOCIAL_STORE_BYTES} bytes"
            )));
        }
        Ok(encoded)
    }

    /// Reads one store file. Missing or malformed is an error; use
    /// [`SocialStore::load_or_default`] for the "first run" case.
    pub fn load(path: &Path) -> Result<Self, SocialStoreError> {
        let metadata = fs::metadata(path)
            .map_err(|source| SocialStoreError::Io { path: path.to_path_buf(), source })?;
        if metadata.len() > MAX_SOCIAL_STORE_BYTES as u64 {
            return Err(SocialStoreError::Parse {
                path: path.to_path_buf(),
                message: format!("file is larger than {MAX_SOCIAL_STORE_BYTES} bytes"),
            });
        }
        let text = fs::read_to_string(path)
            .map_err(|source| SocialStoreError::Io { path: path.to_path_buf(), source })?;
        Self::from_json_str(&text).map_err(|error| error.with_path(path))
    }

    /// Like [`SocialStore::load`], but a missing file is a fresh store. A
    /// malformed file is still an error, never silently replaced.
    pub fn load_or_default(path: &Path) -> Result<Self, SocialStoreError> {
        match Self::load(path) {
            Ok(store) => Ok(store),
            Err(SocialStoreError::Io { source, .. })
                if source.kind() == io::ErrorKind::NotFound =>
            {
                Ok(Self::default())
            }
            Err(error) => Err(error),
        }
    }

    /// Writes the store atomically, keeping the previous file as
    /// `social.json.bak`. Fails closed on any cap violation.
    pub fn save(&self, path: &Path) -> Result<(), SocialStoreError> {
        self.validate()?;
        let encoded = self.to_json_string()?;
        if let Some(parent) = path.parent().filter(|parent| !parent.as_os_str().is_empty()) {
            fs::create_dir_all(parent)
                .map_err(|source| SocialStoreError::Io { path: path.to_path_buf(), source })?;
        }
        let temporary = temporary_path(path);
        let result = (|| -> io::Result<()> {
            let mut file = fs::File::create(&temporary)?;
            file.write_all(encoded.as_bytes())?;
            file.sync_all()?;
            drop(file);
            if path.exists() {
                fs::copy(path, backup_path(path))?;
            }
            fs::rename(&temporary, path)
        })();
        if let Err(source) = result {
            let _ = fs::remove_file(&temporary);
            return Err(SocialStoreError::Io { path: path.to_path_buf(), source });
        }
        Ok(())
    }

    /// Checks every cap and identifier without touching the disk.
    pub fn validate(&self) -> Result<(), SocialStoreError> {
        if self.version == 0 || self.version > SOCIAL_STORE_VERSION {
            return Err(SocialStoreError::parse(format!(
                "unsupported social store version {}",
                self.version
            )));
        }
        if self.friends.len() > MAX_FRIENDS {
            return Err(SocialStoreError::LimitExceeded {
                collection: "friends",
                max: MAX_FRIENDS,
            });
        }
        let mut friend_ids = BTreeSet::new();
        for friend in &self.friends {
            friend.validate()?;
            if !friend_ids.insert(friend.uuid.clone()) {
                return Err(SocialStoreError::invalid(
                    "friend uuid",
                    "appears more than once",
                ));
            }
        }
        if self.requests.len() > MAX_PENDING_REQUESTS {
            return Err(SocialStoreError::LimitExceeded {
                collection: "pending friend requests",
                max: MAX_PENDING_REQUESTS,
            });
        }
        let mut request_keys = BTreeSet::new();
        for request in &self.requests {
            request.validate()?;
            if !request_keys.insert((request.uuid.clone(), request.direction)) {
                return Err(SocialStoreError::invalid(
                    "friend request",
                    "appears more than once for one direction",
                ));
            }
        }
        if self.conversations.len() > MAX_CONVERSATIONS {
            return Err(SocialStoreError::LimitExceeded {
                collection: "conversations",
                max: MAX_CONVERSATIONS,
            });
        }
        for (key, conversation) in &self.conversations {
            if key != &conversation.id {
                return Err(SocialStoreError::invalid(
                    "conversation id",
                    "does not match its map key",
                ));
            }
            conversation.validate()?;
        }
        self.settings.validate()
    }

    /// Repairs a loaded document: clamps scalars, deduplicates and truncates
    /// collections, and refuses a version this build cannot read.
    fn normalize(&mut self) -> Result<(), SocialStoreError> {
        if self.version == 0 {
            self.version = SOCIAL_STORE_VERSION;
        }
        if self.version > SOCIAL_STORE_VERSION {
            return Err(SocialStoreError::parse(format!(
                "unsupported social store version {}",
                self.version
            )));
        }

        // Friends: last entry for a UUID wins, then the cap keeps the first N.
        self.friends = dedupe_keep_last(std::mem::take(&mut self.friends), |friend| {
            friend.uuid.trim().to_ascii_lowercase()
        });
        for friend in &mut self.friends {
            friend.normalize();
        }
        self.friends.retain(|friend| !friend.uuid.is_empty());
        self.friends.truncate(MAX_FRIENDS);

        // Requests: one entry per (UUID, direction).
        self.requests = dedupe_keep_last(std::mem::take(&mut self.requests), |request| {
            (request.uuid.trim().to_ascii_lowercase(), request.direction)
        });
        for request in &mut self.requests {
            request.normalize();
        }
        self.requests.retain(|request| !request.uuid.is_empty());
        self.requests.truncate(MAX_PENDING_REQUESTS);

        // Conversations: normalize entries, fold duplicate keys, keep recent.
        for conversation in self.conversations.values_mut() {
            conversation.normalize();
        }
        let conversations = std::mem::take(&mut self.conversations);
        for (key, mut conversation) in conversations {
            let id = normalize_id(&key);
            if id.is_empty() {
                continue;
            }
            conversation.id = id.clone();
            let replace = match self.conversations.get(&id) {
                Some(existing) => activity(&conversation) > activity(existing),
                None => true,
            };
            if replace {
                self.conversations.insert(id, conversation);
            }
        }
        if self.conversations.len() > MAX_CONVERSATIONS {
            let mut ids: Vec<String> = self.conversations.keys().cloned().collect();
            ids.sort_by_key(|id| std::cmp::Reverse(activity(&self.conversations[id])));
            for id in ids.drain(MAX_CONVERSATIONS..) {
                self.conversations.remove(&id);
            }
        }

        self.settings.normalize();
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// Events
// ---------------------------------------------------------------------------

/// One decoded server push or local action, reduced to what the store keeps.
#[derive(Debug, Clone, PartialEq)]
pub enum SocialEvent {
    /// `FriendStatusPush` online: presence, name and timestamp.
    FriendOnline { uuid: String, name: String, status: Presence, at: u64 },
    /// `FriendStatusPush` offline: presence drops, `last_seen` is kept when 0.
    FriendOffline { uuid: String, last_seen: u64 },
    /// `FriendRemovedYouPush`.
    FriendRemoved { uuid: String },
    /// `FriendRequestReceivedPush`.
    RequestReceived { uuid: String, name: String, at: u64 },
    /// A request this client sent.
    RequestSent { uuid: String, name: String, at: u64 },
    /// Accepted from either side: clears both directions and adds the friend.
    RequestAccepted { uuid: String, name: String },
    /// `FriendRequestDeniedPush` or a local deny.
    RequestDenied { uuid: String },
    /// `FriendRequestCanceledPush` or a local cancel.
    RequestCanceled { uuid: String },
    /// `ConversationAddedPush`.
    ConversationAdded { id: String, participants: Vec<String> },
    /// `ConversationRemovedPush`.
    ConversationRemoved { id: String },
    /// A chat message from the server (unread grows, duplicates are edits).
    MessageReceived { conversation: String, message: StoredMessage },
    /// A message this client sent (unread clears).
    MessageSent { conversation: String, message: StoredMessage },
    /// `ConversationRemoveMessagePush`: one message was deleted.
    MessageRemoved { conversation: String, message: String },
    /// `ConversationMessageHistoryDeletedPush`: all history, or one sender's.
    MessagesCleared { conversation: String, sender: Option<String> },
    /// The user opened a conversation.
    ConversationRead { id: String },
    /// The user marked a conversation unread.
    ConversationUnread { id: String },
}

/// What one [`SocialEvent`] changed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EventOutcome {
    Friend { uuid: String, created: bool },
    FriendRemoved { uuid: String, removed: bool },
    Request { uuid: String, direction: RequestDirection, created: bool },
    RequestCleared { uuid: String, cleared: Vec<RequestDirection> },
    FriendAccepted { uuid: String, created: bool, cleared: Vec<RequestDirection> },
    Conversation { id: String, created: bool },
    ConversationRemoved { id: String, removed: bool },
    Message { conversation: String, message: String, updated: bool },
    MessageRemoved { conversation: String, message: String, removed: bool },
    MessagesCleared { conversation: String, sender: Option<String>, cleared: usize },
    UnreadChanged { conversation: String, unread: u32, cleared: u32 },
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

/// `%APPDATA%\ojbs\social.json`; relative fallback when APPDATA is unset.
pub fn default_social_path() -> PathBuf {
    if let Ok(appdata) = std::env::var("APPDATA") {
        if !appdata.is_empty() {
            return PathBuf::from(appdata).join("ojbs").join("social.json");
        }
    }
    PathBuf::from("ojbs-social.json")
}

/// `social.json.bak`, next to the store.
pub fn backup_path(path: &Path) -> PathBuf {
    with_suffix(path, ".bak")
}

fn temporary_path(path: &Path) -> PathBuf {
    with_suffix(path, ".ojbs.tmp")
}

fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path
        .file_name()
        .map(|name| name.to_os_string())
        .unwrap_or_else(|| "social.json".into());
    name.push(suffix);
    path.with_file_name(name)
}

fn cap(collection: &'static str, len: usize, max: usize) -> Result<(), SocialStoreError> {
    if len >= max {
        return Err(SocialStoreError::LimitExceeded { collection, max });
    }
    Ok(())
}

fn check_len(field: &'static str, value: &str, max: usize) -> Result<(), SocialStoreError> {
    if value.len() > max {
        return Err(SocialStoreError::invalid(
            field,
            format!("{} bytes exceeds the {max} byte cap", value.len()),
        ));
    }
    Ok(())
}

/// Trims at a char boundary so a clamped string is always valid UTF-8.
fn truncate(value: &str, max: usize) -> String {
    if value.len() <= max {
        return value.to_string();
    }
    let mut end = max;
    while end > 0 && !value.is_char_boundary(end) {
        end -= 1;
    }
    value[..end].to_string()
}

/// UUIDs are compared canonically: trimmed and lowercased.
fn normalize_id(value: &str) -> String {
    truncate(value.trim(), MAX_ID_BYTES).to_ascii_lowercase()
}

fn normalize_choice(value: &str, default: &str) -> String {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        default.to_string()
    } else {
        truncate(trimmed, MAX_SETTING_BYTES)
    }
}

fn normalize_participants(participants: Vec<String>) -> Vec<String> {
    let mut seen = BTreeSet::new();
    let mut kept = Vec::new();
    for participant in participants {
        let id = normalize_id(&participant);
        if id.is_empty() || !seen.insert(id.clone()) {
            continue;
        }
        kept.push(id);
    }
    kept
}

fn activity(conversation: &StoredConversation) -> u64 {
    conversation.last_message.as_ref().map(|message| message.at).unwrap_or(0)
}

/// Keeps the last occurrence of each key, preserving their relative order.
fn dedupe_keep_last<T, K: Ord>(items: Vec<T>, key: impl Fn(&T) -> K) -> Vec<T> {
    let mut seen = BTreeSet::new();
    let mut kept: Vec<T> = items
        .into_iter()
        .rev()
        .filter(|item| seen.insert(key(item)))
        .collect();
    kept.reverse();
    kept
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    static NEXT_ID: AtomicU64 = AtomicU64::new(0);

    struct TempDir(PathBuf);

    impl TempDir {
        fn new(tag: &str) -> Self {
            let id = NEXT_ID.fetch_add(1, Ordering::SeqCst);
            let dir = std::env::temp_dir()
                .join(format!("ojbs-social-{tag}-{}-{id}", std::process::id()));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).unwrap();
            TempDir(dir)
        }

        fn path(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    const ALPHA: &str = "aaaaaaaa-aaaa-aaaa-aaaa-aaaaaaaaaaaa";
    const BETA: &str = "bbbbbbbb-bbbb-bbbb-bbbb-bbbbbbbbbbbb";
    const GAMMA: &str = "cccccccc-cccc-cccc-cccc-cccccccccccc";

    fn message(id: &str, text: &str) -> StoredMessage {
        StoredMessage::new(id, ALPHA, text)
    }

    fn online(uuid: &str, name: &str, status: Presence, at: u64) -> SocialEvent {
        SocialEvent::FriendOnline {
            uuid: uuid.to_string(),
            name: name.to_string(),
            status,
            at,
        }
    }

    #[test]
    fn default_path_is_under_appdata() {
        let path = default_social_path();
        assert_eq!(path.file_name().unwrap(), "social.json");
        if let Ok(appdata) = std::env::var("APPDATA") {
            if !appdata.is_empty() {
                assert!(path.starts_with(PathBuf::from(appdata).join("ojbs")));
            }
        }
        assert_eq!(SocialStore::default_path(), path);
    }

    #[test]
    fn json_round_trip_preserves_everything() {
        let mut store = SocialStore::new();
        store.apply(online(ALPHA, "Alpha", Presence::Online, 10)).unwrap();
        assert!(store.set_note(ALPHA, "cool person"));
        assert!(store.set_favourite(ALPHA, true));
        assert!(store.set_group(ALPHA, "best"));
        store
            .apply(SocialEvent::RequestReceived {
                uuid: BETA.into(),
                name: "Beta".into(),
                at: 20,
            })
            .unwrap();
        store
            .apply(SocialEvent::ConversationAdded {
                id: GAMMA.into(),
                participants: vec![ALPHA.into(), BETA.into()],
            })
            .unwrap();
        store
            .apply(SocialEvent::MessageReceived {
                conversation: GAMMA.into(),
                message: message("m1", "hello"),
            })
            .unwrap();
        store.settings.privacy.allow_friend_requests = false;
        store.settings.notifications.messages = false;

        let encoded = store.to_json_string().unwrap();
        let decoded = SocialStore::from_json_str(&encoded).unwrap();
        assert_eq!(decoded, store);
        assert_eq!(decoded.friends[0].status, Presence::Online);
        assert_eq!(decoded.friends[0].note, "cool person");
        assert!(decoded.friends[0].favourite);
        assert_eq!(decoded.conversations[GAMMA].unread, 1);
    }

    #[test]
    fn unknown_fields_are_kept_at_every_level() {
        let text = r#"{
            "version": 1,
            "futureTopLevel": {"nested": [1, 2, 3]},
            "friends": [{
                "uuid": "AAAAAAAA-AAAA-AAAA-AAAA-AAAAAAAAAAAA",
                "name": "Alpha",
                "futureFriend": "keep me"
            }],
            "requests": [{
                "uuid": "bbbbbbbb-bbbb-bbbb-bbbb-bbbbbbbbbbbb",
                "name": "Beta",
                "direction": "incoming",
                "futureRequest": 7
            }],
            "conversations": {
                "cccccccc-cccc-cccc-cccc-cccccccccccc": {
                    "id": "cccccccc-cccc-cccc-cccc-cccccccccccc",
                    "participants": ["aaaaaaaa-aaaa-aaaa-aaaa-aaaaaaaaaaaa"],
                    "unread": 2,
                    "muted": true,
                    "futureConversation": true,
                    "messages": [{
                        "id": "m1",
                        "sender": "aaaaaaaa-aaaa-aaaa-aaaa-aaaaaaaaaaaa",
                        "text": "hi",
                        "futureMessage": [1, 2]
                    }]
                }
            },
            "settings": {
                "futureSettings": null,
                "privacy": {"allowFriendRequests": false, "futurePrivacy": "x"},
                "notifications": {"messages": false, "futureNotification": 7}
            }
        }"#;

        let store = SocialStore::from_json_str(text).unwrap();
        assert_eq!(store.friends[0].uuid, ALPHA);
        assert_eq!(store.friends[0].extra["futureFriend"], Value::String("keep me".into()));
        assert_eq!(store.requests[0].extra["futureRequest"], Value::from(7));
        let conversation = &store.conversations[GAMMA];
        assert_eq!(conversation.extra["futureConversation"], Value::Bool(true));
        assert_eq!(conversation.messages[0].extra["futureMessage"], serde_json::json!([1, 2]));
        assert_eq!(store.settings.privacy.extra["futurePrivacy"], Value::String("x".into()));
        assert_eq!(store.settings.notifications.extra["futureNotification"], Value::from(7));
        assert_eq!(store.extra["futureTopLevel"], serde_json::json!({"nested": [1, 2, 3]}));
        assert!(!store.settings.privacy.allow_friend_requests);
        assert!(!store.settings.notifications.messages);

        // A save keeps them for the next reader.
        let reloaded = SocialStore::from_json_str(&store.to_json_string().unwrap()).unwrap();
        assert_eq!(reloaded, store);
        assert_eq!(
            reloaded.friends[0].extra["futureFriend"],
            Value::String("keep me".into())
        );
    }

    #[test]
    fn malformed_input_fails_closed() {
        for text in [
            "",
            "{broken",
            "[]",
            "null",
            "\"nope\"",
            r#"{"friends": "no"}"#,
            r#"{"friends": [42]}"#,
            r#"{"version": 99}"#,
            r#"{"version": "one"}"#,
            r#"{"requests": [{"direction": "sideways"}]}"#,
        ] {
            assert!(SocialStore::from_json_str(text).is_err(), "{text:?}");
        }

        let deep = format!(
            "{{\"future\": {}{}}}",
            "[".repeat(MAX_JSON_DEPTH + 2),
            "]".repeat(MAX_JSON_DEPTH + 2)
        );
        assert!(SocialStore::from_json_str(&deep).is_err());

        let oversized = "a".repeat(MAX_SOCIAL_STORE_BYTES + 1);
        assert!(SocialStore::from_json_str(&oversized).is_err());
    }

    #[test]
    fn missing_file_defaults_but_malformed_does_not() {
        let dir = TempDir::new("missing");
        let path = dir.path().join("social.json");
        assert_eq!(SocialStore::load_or_default(&path).unwrap(), SocialStore::default());
        assert!(matches!(SocialStore::load(&path), Err(SocialStoreError::Io { .. })));

        fs::write(&path, "{broken").unwrap();
        assert!(matches!(
            SocialStore::load_or_default(&path),
            Err(SocialStoreError::Parse { .. })
        ));
    }

    #[test]
    fn save_is_atomic_and_keeps_the_previous_file_as_backup() {
        let dir = TempDir::new("save");
        let path = dir.path().join("nested").join("social.json");
        let mut store = SocialStore::default();
        store.apply(online(ALPHA, "First", Presence::Online, 1)).unwrap();
        store.save(&path).unwrap();
        assert!(!backup_path(&path).exists());
        assert!(!temporary_path(&path).exists());
        let first = SocialStore::load(&path).unwrap();

        store.apply(online(BETA, "Second", Presence::Away, 2)).unwrap();
        store.save(&path).unwrap();
        assert!(backup_path(&path).exists());
        assert_eq!(SocialStore::load(&backup_path(&path)).unwrap(), first);
        assert_eq!(SocialStore::load(&path).unwrap(), store);
        assert!(!temporary_path(&path).exists());
    }

    #[test]
    fn friend_presence_transitions_keep_local_metadata() {
        let mut store = SocialStore::default();
        let outcome =
            store.apply(online(ALPHA, "Alpha", Presence::Away, 100)).unwrap();
        assert_eq!(outcome, EventOutcome::Friend { uuid: ALPHA.into(), created: true });
        assert!(store.friends[0].is_online());

        assert!(store.set_note(ALPHA, "note"));
        assert!(store.set_favourite(ALPHA, true));
        assert!(store.set_group(ALPHA, "best"));

        store.apply(online(ALPHA, "Alpha2", Presence::Online, 200)).unwrap();
        assert_eq!(store.friends.len(), 1);
        let friend = &store.friends[0];
        assert_eq!(friend.name, "Alpha2");
        assert_eq!(friend.note, "note");
        assert!(friend.favourite);
        assert_eq!(friend.group, "best");
        assert_eq!(friend.last_seen, 200);

        store
            .apply(SocialEvent::FriendOffline { uuid: ALPHA.into(), last_seen: 300 })
            .unwrap();
        assert!(!store.friends[0].is_online());
        assert_eq!(store.friends[0].last_seen, 300);

        // A timestamp-less offline push does not wipe the last known time.
        store
            .apply(SocialEvent::FriendOffline { uuid: ALPHA.into(), last_seen: 0 })
            .unwrap();
        assert_eq!(store.friends[0].last_seen, 300);

        // An unknown friend is still tracked so a later online push lands.
        store
            .apply(SocialEvent::FriendOffline { uuid: BETA.into(), last_seen: 5 })
            .unwrap();
        assert_eq!(store.friends.len(), 2);

        assert_eq!(
            store.apply(SocialEvent::FriendRemoved { uuid: ALPHA.into() }).unwrap(),
            EventOutcome::FriendRemoved { uuid: ALPHA.into(), removed: true }
        );
        assert_eq!(store.friends.len(), 1);
        assert_eq!(
            store.apply(SocialEvent::FriendRemoved { uuid: ALPHA.into() }).unwrap(),
            EventOutcome::FriendRemoved { uuid: ALPHA.into(), removed: false }
        );
    }

    #[test]
    fn request_lifecycle() {
        let mut store = SocialStore::default();
        store
            .apply(SocialEvent::RequestReceived {
                uuid: ALPHA.into(),
                name: "Alpha".into(),
                at: 1,
            })
            .unwrap();
        // The same request twice updates the entry instead of duplicating it.
        store
            .apply(SocialEvent::RequestReceived {
                uuid: ALPHA.into(),
                name: "Alpha".into(),
                at: 2,
            })
            .unwrap();
        assert_eq!(store.requests.len(), 1);
        assert_eq!(store.requests[0].sent_at, 2);
        assert_eq!(store.requests[0].direction, RequestDirection::Incoming);

        store
            .apply(SocialEvent::RequestSent { uuid: BETA.into(), name: "Beta".into(), at: 3 })
            .unwrap();

        let outcome = store
            .apply(SocialEvent::RequestAccepted { uuid: ALPHA.into(), name: "Alpha".into() })
            .unwrap();
        assert_eq!(
            outcome,
            EventOutcome::FriendAccepted {
                uuid: ALPHA.into(),
                created: true,
                cleared: vec![RequestDirection::Incoming],
            }
        );
        assert!(store.friends.iter().any(|friend| friend.uuid == ALPHA));
        assert!(store.requests.iter().all(|request| request.uuid != ALPHA));

        // A denial clears the outgoing request and never adds a friend.
        let outcome =
            store.apply(SocialEvent::RequestDenied { uuid: BETA.into() }).unwrap();
        assert_eq!(
            outcome,
            EventOutcome::RequestCleared {
                uuid: BETA.into(),
                cleared: vec![RequestDirection::Outgoing],
            }
        );
        assert!(store.requests.is_empty());
        assert_eq!(store.friends.len(), 1);

        // A cancellation clears the incoming request.
        store
            .apply(SocialEvent::RequestReceived {
                uuid: GAMMA.into(),
                name: "Gamma".into(),
                at: 4,
            })
            .unwrap();
        store.apply(SocialEvent::RequestCanceled { uuid: GAMMA.into() }).unwrap();
        assert!(store.requests.is_empty());
    }

    #[test]
    fn conversation_read_unread_mute_and_remove() {
        let mut store = SocialStore::default();
        let id = "dddddddd-dddd-dddd-dddd-dddddddddddd";
        store
            .apply(SocialEvent::ConversationAdded {
                id: id.into(),
                participants: vec![ALPHA.into(), BETA.into(), ALPHA.into()],
            })
            .unwrap();
        assert_eq!(store.conversations[id].participants, vec![ALPHA, BETA]);
        assert_eq!(store.conversations[id].participants.len(), 2);

        store
            .apply(SocialEvent::MessageReceived {
                conversation: id.into(),
                message: message("m1", "one"),
            })
            .unwrap();
        store
            .apply(SocialEvent::MessageReceived {
                conversation: id.into(),
                message: message("m2", "two"),
            })
            .unwrap();
        assert_eq!(store.conversations[id].unread, 2);
        assert_eq!(store.total_unread(), 2);

        assert_eq!(store.mark_read(id), 2);
        assert_eq!(store.conversations[id].unread, 0);
        assert_eq!(store.mark_unread(id), 1);
        assert_eq!(store.mark_unread(id), 1);

        assert!(store.set_muted(id, true));
        assert!(!store.set_muted(id, true));
        assert!(store.conversations[id].muted);
        assert!(!store.set_muted("missing", true));

        store
            .apply(SocialEvent::MessageSent {
                conversation: id.into(),
                message: message("m3", "three"),
            })
            .unwrap();
        assert_eq!(store.conversations[id].unread, 0);
        assert_eq!(store.conversations[id].last_message.as_ref().unwrap().id, "m3");

        let outcome =
            store.apply(SocialEvent::ConversationRead { id: id.into() }).unwrap();
        assert_eq!(
            outcome,
            EventOutcome::UnreadChanged { conversation: id.into(), unread: 0, cleared: 0 }
        );

        store.apply(SocialEvent::ConversationRemoved { id: id.into() }).unwrap();
        assert!(store.conversations.is_empty());
    }

    #[test]
    fn message_append_dedupes_by_id() {
        let mut store = SocialStore::default();
        let id = "eeeeeeee-eeee-eeee-eeee-eeeeeeeeeeee";
        store
            .apply(SocialEvent::MessageReceived {
                conversation: id.into(),
                message: message("m1", "original"),
            })
            .unwrap();
        let edited = StoredMessage { text: "edited".into(), edited: true, ..message("m1", "x") };
        let outcome = store
            .apply(SocialEvent::MessageReceived { conversation: id.into(), message: edited })
            .unwrap();
        assert_eq!(
            outcome,
            EventOutcome::Message { conversation: id.into(), message: "m1".into(), updated: true }
        );
        assert_eq!(store.conversations[id].messages.len(), 1);
        assert_eq!(store.conversations[id].messages[0].text, "edited");
        assert_eq!(store.conversations[id].unread, 1, "an edit is not a new unread");
        assert_eq!(store.conversations[id].last_message.as_ref().unwrap().text, "edited");
    }

    #[test]
    fn message_removal_and_history_clearing() {
        let mut store = SocialStore::default();
        let id = "ffffffff-6666-6666-6666-666666666666";
        for (message_id, sender) in [("m1", ALPHA), ("m2", BETA), ("m3", ALPHA)] {
            store
                .apply(SocialEvent::MessageReceived {
                    conversation: id.into(),
                    message: StoredMessage::new(message_id, sender, message_id),
                })
                .unwrap();
        }
        assert_eq!(store.conversations[id].last_message.as_ref().unwrap().id, "m3");

        let outcome = store
            .apply(SocialEvent::MessageRemoved {
                conversation: id.into(),
                message: "m3".into(),
            })
            .unwrap();
        assert_eq!(
            outcome,
            EventOutcome::MessageRemoved {
                conversation: id.into(),
                message: "m3".into(),
                removed: true
            }
        );
        // The preview falls back to the newest message that is still there.
        assert_eq!(store.conversations[id].last_message.as_ref().unwrap().id, "m2");

        store
            .apply(SocialEvent::MessagesCleared {
                conversation: id.into(),
                sender: Some(ALPHA.into()),
            })
            .unwrap();
        assert_eq!(store.conversations[id].messages.len(), 1);
        assert_eq!(store.conversations[id].messages[0].id, "m2");

        let outcome = store
            .apply(SocialEvent::MessagesCleared {
                conversation: id.into(),
                sender: None,
            })
            .unwrap();
        assert_eq!(
            outcome,
            EventOutcome::MessagesCleared {
                conversation: id.into(),
                sender: None,
                cleared: 1
            }
        );
        assert!(store.conversations[id].messages.is_empty());
        assert!(store.conversations[id].last_message.is_none());
    }

    #[test]
    fn friend_cap_fails_closed() {
        let mut store = SocialStore::default();
        for index in 0..MAX_FRIENDS {
            store
                .apply(SocialEvent::FriendOffline {
                    uuid: format!("{index:08x}-0000-0000-0000-000000000000"),
                    last_seen: 0,
                })
                .unwrap();
        }
        let error = store
            .apply(online("ffffffff-0000-0000-0000-000000000000", "overflow", Presence::Online, 1))
            .unwrap_err();
        assert!(matches!(
            error,
            SocialStoreError::LimitExceeded { collection: "friends", max: MAX_FRIENDS }
        ));
        assert_eq!(store.friends.len(), MAX_FRIENDS);
    }

    #[test]
    fn request_cap_fails_closed_and_accept_keeps_the_request() {
        let mut store = SocialStore::default();
        for index in 0..MAX_PENDING_REQUESTS {
            store
                .apply(SocialEvent::RequestReceived {
                    uuid: format!("{index:08x}-1111-1111-1111-111111111111"),
                    name: "x".into(),
                    at: 1,
                })
                .unwrap();
        }
        let error = store
            .apply(SocialEvent::RequestReceived {
                uuid: "ffffffff-1111-1111-1111-111111111111".into(),
                name: "overflow".into(),
                at: 1,
            })
            .unwrap_err();
        assert!(matches!(
            error,
            SocialStoreError::LimitExceeded {
                collection: "pending friend requests",
                max: MAX_PENDING_REQUESTS
            }
        ));

        // Accepting into a full friend list fails and leaves the request alone.
        let mut store = SocialStore::default();
        for index in 0..MAX_FRIENDS {
            store
                .apply(SocialEvent::FriendOffline {
                    uuid: format!("{index:08x}-2222-2222-2222-222222222222"),
                    last_seen: 0,
                })
                .unwrap();
        }
        store
            .apply(SocialEvent::RequestReceived {
                uuid: ALPHA.into(),
                name: "Alpha".into(),
                at: 1,
            })
            .unwrap();
        assert!(matches!(
            store.apply(SocialEvent::RequestAccepted {
                uuid: ALPHA.into(),
                name: "Alpha".into()
            }),
            Err(SocialStoreError::LimitExceeded { collection: "friends", .. })
        ));
        assert!(store.request(ALPHA, RequestDirection::Incoming).is_some());
    }

    #[test]
    fn conversation_caps_fail_closed() {
        let mut store = SocialStore::default();
        for index in 0..MAX_CONVERSATIONS {
            store
                .apply(SocialEvent::ConversationAdded {
                    id: format!("{index:08x}-3333-3333-3333-333333333333"),
                    participants: Vec::new(),
                })
                .unwrap();
        }
        assert!(matches!(
            store.apply(SocialEvent::ConversationAdded {
                id: "ffffffff-3333-3333-3333-333333333333".into(),
                participants: Vec::new()
            }),
            Err(SocialStoreError::LimitExceeded { collection: "conversations", .. })
        ));

        // One conversation cannot exceed its participant cap, by add or merge.
        let mut store = SocialStore::default();
        let id = "eeeeeeee-3333-3333-3333-333333333333";
        let participants: Vec<String> = (0..=MAX_PARTICIPANTS_PER_CONVERSATION)
            .map(|index| format!("{index:08x}-4444-4444-4444-444444444444"))
            .collect();
        assert!(matches!(
            store.apply(SocialEvent::ConversationAdded {
                id: id.into(),
                participants
            }),
            Err(SocialStoreError::LimitExceeded {
                collection: "conversation participants",
                ..
            })
        ));
        let full: Vec<String> = (0..MAX_PARTICIPANTS_PER_CONVERSATION)
            .map(|index| format!("{index:08x}-5555-5555-5555-555555555555"))
            .collect();
        store
            .apply(SocialEvent::ConversationAdded {
                id: id.into(),
                participants: full,
            })
            .unwrap();
        assert!(matches!(
            store.apply(SocialEvent::ConversationAdded {
                id: id.into(),
                participants: vec!["ffffffff-5555-5555-5555-555555555555".into()]
            }),
            Err(SocialStoreError::LimitExceeded {
                collection: "conversation participants",
                ..
            })
        ));
    }

    #[test]
    fn message_caps_fail_closed_but_edits_still_fit() {
        let mut store = SocialStore::default();
        let id = "dddddddd-5555-5555-5555-555555555555";
        for index in 0..MAX_MESSAGES_PER_CONVERSATION {
            store
                .apply(SocialEvent::MessageReceived {
                    conversation: id.into(),
                    message: message(&format!("m{index}"), "x"),
                })
                .unwrap();
        }
        assert!(matches!(
            store.apply(SocialEvent::MessageReceived {
                conversation: id.into(),
                message: message("overflow", "x")
            }),
            Err(SocialStoreError::LimitExceeded {
                collection: "conversation messages",
                ..
            })
        ));
        assert_eq!(store.conversations[id].messages.len(), MAX_MESSAGES_PER_CONVERSATION);
        assert!(store
            .apply(SocialEvent::MessageReceived {
                conversation: id.into(),
                message: message("m0", "edited")
            })
            .is_ok());
    }

    #[test]
    fn presence_keeps_unknown_values() {
        assert_eq!(Presence::from_wire("online"), Presence::Online);
        assert_eq!(Presence::from_wire(" BUSY "), Presence::Busy);
        assert_eq!(Presence::from_wire(""), Presence::Offline);
        assert_eq!(Presence::from_wire("streaming"), Presence::Unknown("streaming".into()));
        assert!(Presence::Online.is_online());
        assert!(Presence::Invisible.is_online());
        assert!(!Presence::Offline.is_online());
        assert!(!Presence::Unknown("streaming".into()).is_online());

        let encoded = serde_json::to_string(&Presence::Unknown("streaming".into())).unwrap();
        assert_eq!(encoded, "\"streaming\"");
        assert_eq!(
            serde_json::from_str::<Presence>(&encoded).unwrap(),
            Presence::Unknown("streaming".into())
        );
    }

    #[test]
    fn local_metadata_is_clamped() {
        let mut store = SocialStore::default();
        store.apply(online(ALPHA, "Alpha", Presence::Online, 1)).unwrap();
        store.set_note(ALPHA, &"n".repeat(MAX_NOTE_BYTES + 10));
        assert_eq!(store.friends[0].note.len(), MAX_NOTE_BYTES);
        store.set_group(ALPHA, &"g".repeat(MAX_GROUP_BYTES + 10));
        assert_eq!(store.friends[0].group.len(), MAX_GROUP_BYTES);
        assert!(!store.set_note("missing", "x"));
        assert!(!store.set_favourite("missing", true));
        assert!(!store.set_group("missing", "x"));
        assert_eq!(store.friend(&ALPHA.to_ascii_uppercase()).unwrap().name, "Alpha");
        assert!(store.friend("missing").is_none());
        assert_eq!(store.online_friends().len(), 1);
    }

    #[test]
    fn settings_round_trip_with_defaults() {
        let settings = SocialSettings::default();
        assert!(settings.privacy.allow_friend_requests);
        assert!(settings.privacy.show_status);
        assert_eq!(settings.privacy.last_seen_visibility, "friends");
        assert!(settings.notifications.messages);
        assert!(settings.notifications.friend_requests);
        assert!(!settings.notifications.friend_online);
        assert!(!settings.notifications.sounds);

        let encoded = serde_json::to_string(&settings).unwrap();
        assert_eq!(serde_json::from_str::<SocialSettings>(&encoded).unwrap(), settings);
        assert_eq!(serde_json::from_str::<SocialSettings>("{}").unwrap(), settings);
        // An empty visibility falls back to the documented default on load.
        let parsed = SocialStore::from_json_str(
            r#"{"settings":{"privacy":{"lastSeenVisibility":""}}}"#,
        )
        .unwrap();
        assert_eq!(parsed.settings.privacy.last_seen_visibility, "friends");
    }

    #[test]
    fn over_cap_file_is_truncated_not_trusted() {
        let friends: Vec<String> = (0..MAX_FRIENDS + 1)
            .map(|index| format!("{{\"uuid\":\"{index:036x}\",\"name\":\"f{index}\"}}"))
            .collect();
        let text = format!("{{\"friends\":[{}]}}", friends.join(","));
        let store = SocialStore::from_json_str(&text).unwrap();
        assert_eq!(store.friends.len(), MAX_FRIENDS);
        assert_eq!(store.friends[0].name, "f0");

        let messages: Vec<String> = (0..MAX_MESSAGES_PER_CONVERSATION + 1)
            .map(|index| format!("{{\"id\":\"m{index}\",\"text\":\"t{index}\"}}"))
            .collect();
        let text = format!(
            "{{\"conversations\":{{\"aaaa\":{{\"id\":\"aaaa\",\"messages\":[{}]}}}}}}",
            messages.join(",")
        );
        let store = SocialStore::from_json_str(&text).unwrap();
        let conversation = &store.conversations["aaaa"];
        assert_eq!(conversation.messages.len(), MAX_MESSAGES_PER_CONVERSATION);
        assert_eq!(conversation.messages[0].id, "m1", "the oldest message is dropped");
        assert_eq!(conversation.last_message.as_ref().unwrap().id, format!(
            "m{}",
            MAX_MESSAGES_PER_CONVERSATION
        ));
    }

    #[test]
    fn duplicate_ids_keep_the_last_entry() {
        let store = SocialStore::from_json_str(
            r#"{"friends":[
                {"uuid":"aaaa","name":"old"},
                {"uuid":"AAAA","name":"new"}
            ]}"#,
        )
        .unwrap();
        assert_eq!(store.friends.len(), 1);
        assert_eq!(store.friends[0].uuid, "aaaa");
        assert_eq!(store.friends[0].name, "new");
    }

    #[test]
    fn save_refuses_an_unbounded_store() {
        let mut store = SocialStore::default();
        for _ in 0..=MAX_FRIENDS {
            store.friends.push(StoredFriend::new(ALPHA, "x"));
        }
        let dir = TempDir::new("validate");
        let path = dir.path().join("social.json");
        assert!(matches!(
            store.save(&path),
            Err(SocialStoreError::LimitExceeded { collection: "friends", .. })
        ));
        assert!(!path.exists());

        // A duplicate friend uuid is not a valid document either.
        let mut store = SocialStore::default();
        store.friends.push(StoredFriend::new(ALPHA, "a"));
        store.friends.push(StoredFriend::new(ALPHA, "b"));
        assert!(matches!(
            store.validate(),
            Err(SocialStoreError::Invalid { field: "friend uuid", .. })
        ));

        // A message over the text cap is refused at save, not silently cut.
        let mut store = SocialStore::default();
        let mut conversation =
            StoredConversation { id: GAMMA.into(), ..Default::default() };
        conversation.messages.push(StoredMessage {
            id: "m1".into(),
            text: "x".repeat(MAX_MESSAGE_BYTES + 1),
            ..Default::default()
        });
        store.conversations.insert(GAMMA.into(), conversation);
        assert!(matches!(
            store.validate(),
            Err(SocialStoreError::Invalid { field: "message text", .. })
        ));
    }

    #[test]
    fn empty_ids_are_rejected() {
        let mut store = SocialStore::default();
        assert!(matches!(
            store.apply(online("  ", "x", Presence::Online, 1)),
            Err(SocialStoreError::Invalid { field: "friend uuid", .. })
        ));
        assert!(matches!(
            store.apply(SocialEvent::RequestReceived {
                uuid: "".into(),
                name: "x".into(),
                at: 1
            }),
            Err(SocialStoreError::Invalid { field: "friend request uuid", .. })
        ));
        assert!(matches!(
            store.apply(SocialEvent::MessageReceived {
                conversation: "".into(),
                message: message("m1", "x")
            }),
            Err(SocialStoreError::Invalid { field: "conversation id", .. })
        ));
        assert!(matches!(
            store.apply(SocialEvent::MessageReceived {
                conversation: GAMMA.into(),
                message: message("", "x")
            }),
            Err(SocialStoreError::Invalid { field: "message id", .. })
        ));
        // A failed transition leaves nothing behind.
        assert!(store.conversations.is_empty());
        assert!(store.friends.is_empty());
    }

    #[test]
    fn unread_saturates() {
        let mut store = SocialStore::default();
        store
            .apply(SocialEvent::ConversationAdded { id: GAMMA.into(), participants: Vec::new() })
            .unwrap();
        store.conversations.get_mut(GAMMA).unwrap().unread = MAX_UNREAD;
        store
            .apply(SocialEvent::MessageReceived {
                conversation: GAMMA.into(),
                message: message("m1", "x"),
            })
            .unwrap();
        assert_eq!(store.conversations[GAMMA].unread, MAX_UNREAD);
        assert_eq!(store.total_unread(), MAX_UNREAD);
    }
}
