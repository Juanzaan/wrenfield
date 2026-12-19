//! One social session: the websocket client, the state machine and the
//! persistent store held together.
//!
//! [`SocialSession`] owns a [`SocialClient`] (which owns the [`SocialState`]),
//! a [`SocialStore`], and the file the store lives in:
//!
//! - **Pushes.** Every push the client routes is mirrored into the store
//!   through [`PushEvent`] -> [`SocialEvent`], and the store is written back
//!   atomically, debounced (one write per quiet window, only when something
//!   actually changed).
//! - **Startup / reconnect.** [`SocialSession::apply_login`] reconciles the
//!   loaded store with a fresh `FriendService.Login` + `ConversationService.Login`
//!   answer: the server wins presence, friend membership, pending requests and
//!   unread counts; the local file wins notes, favourites, groups, mute flags
//!   and cached message history. [`SocialSession::reconnect`] reconnects,
//!   re-logins and resyncs in one call.
//! - **Commands.** The typed methods ([`SocialSession::send_message`],
//!   [`SocialSession::accept_request`], [`SocialSession::set_privacy`], ...)
//!   each map to the one RPC that carries them, update the store optimistically
//!   and roll the store back when the RPC fails or the server rejects it.
//!
//! The module never opens a socket on its own: it drives whatever
//! [`WsTransport`] it was built with, so tests run the whole session over
//! [`MockRpcTransport`](crate::lunar_net::social::client::MockRpcTransport).

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use crate::lunar_net::proto::{ProtoError, Timestamp};
use crate::lunar_net::rpc::RichClose;
use crate::lunar_net::social::client::{SocialClient, SocialError, TypedMethod};
use crate::lunar_net::social::common::{PlayerId, PlayerRef};
use crate::lunar_net::social::conversation::{
    ConversationMessage, ConversationMessageContents, ConversationReference, LoginRequest as ConversationLoginRequest,
    LoginResponse as ConversationLogin, SendConversationMessageRequest,
    SendConversationMessageResponse, UnfocusConversationsRequest, UnfocusConversationsResponse,
};
use crate::lunar_net::social::friend::{
    AcceptFriendRequestRequest, AcceptFriendRequestResponse, AddFriendPinRequest, AddFriendPinResponse,
    CancelFriendRequestRequest, CancelFriendRequestResponse, CountryFlagVisibility,
    DenyFriendRequestRequest, DenyFriendRequestResponse, FriendRequest, FriendStatus,
    GroupChatInvitePrivacy, LastSeenVisibility, LoginResponse as FriendLogin,
    RemoveFriendPinRequest, RemoveFriendPinResponse, RemoveFriendRequest, RemoveFriendResponse,
    SendFriendRequestRequest, SendFriendRequestResponse, SetCountryFlagVisibilityRequest,
    SetCountryFlagVisibilityResponse, SetGroupChatInvitePrivacyRequest,
    SetGroupChatInvitePrivacyResponse, SetLastSeenVisibilityRequest, SetLastSeenVisibilityResponse,
    ToggleFriendRequestsRequest, ToggleFriendRequestsResponse,
};
use crate::lunar_net::social::services::{ServiceSpec, CONVERSATION_SERVICE, FRIEND_SERVICE};
use crate::lunar_net::social::state::{PushEvent, SocialState, StateError};
use crate::lunar_net::ws::WsTransport;
use crate::social_store::{
    PendingRequest, Presence, PrivacySettings, RequestDirection, SocialEvent, SocialStore,
    SocialStoreError, StoredConversation, StoredFriend, StoredMessage, MAX_CONVERSATIONS,
    MAX_FRIENDS, MAX_MESSAGE_BYTES, MAX_PENDING_REQUESTS, MAX_UNREAD,
};

/// Quiet window before a push-driven change is written to disk.
pub const DEFAULT_SAVE_DEBOUNCE: Duration = Duration::from_millis(500);
/// Most optimistic messages in flight at once.
pub const MAX_PENDING_MESSAGES: usize = 64;

// ---------------------------------------------------------------------------
// Errors
// ---------------------------------------------------------------------------

/// Everything a session operation can fail with.
#[derive(Debug)]
pub enum SessionError {
    Store(SocialStoreError),
    Social(SocialError),
    State(StateError),
    Proto(ProtoError),
    /// The server answered, but with a non-OK status.
    Rejected { method: &'static str, status: u64 },
    /// A reconnect was asked for before an endpoint was ever connected.
    NoEndpoint,
    UnknownFriend(String),
    UnknownConversation(String),
    Invalid { field: &'static str, message: String },
    InvalidPrivacy { field: &'static str, value: String },
    MessageTooLong { len: usize, max: usize },
    PendingLimit { max: usize },
}

impl fmt::Display for SessionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SessionError::Store(error) => write!(f, "{error}"),
            SessionError::Social(error) => write!(f, "{error}"),
            SessionError::State(error) => write!(f, "{error}"),
            SessionError::Proto(error) => write!(f, "social frame: {error}"),
            SessionError::Rejected { method, status } => {
                write!(f, "{method} was rejected with status {status}")
            }
            SessionError::NoEndpoint => {
                write!(f, "no social endpoint is saved; connect before reconnecting")
            }
            SessionError::UnknownFriend(uuid) => write!(f, "no friend {uuid} in the social store"),
            SessionError::UnknownConversation(id) => {
                write!(f, "no conversation {id} in the social store")
            }
            SessionError::Invalid { field, message } => write!(f, "invalid {field}: {message}"),
            SessionError::InvalidPrivacy { field, value } => {
                write!(f, "{field} has no wire value for {value:?}")
            }
            SessionError::MessageTooLong { len, max } => {
                write!(f, "message is {len} bytes; at most {max} are allowed")
            }
            SessionError::PendingLimit { max } => {
                write!(f, "already {max} messages are waiting for their server echo")
            }
        }
    }
}

impl std::error::Error for SessionError {}

impl From<SocialStoreError> for SessionError {
    fn from(error: SocialStoreError) -> Self {
        SessionError::Store(error)
    }
}

impl From<SocialError> for SessionError {
    fn from(error: SocialError) -> Self {
        SessionError::Social(error)
    }
}

impl From<StateError> for SessionError {
    fn from(error: StateError) -> Self {
        SessionError::State(error)
    }
}

impl From<ProtoError> for SessionError {
    fn from(error: ProtoError) -> Self {
        SessionError::Proto(error)
    }
}

// ---------------------------------------------------------------------------
// Reconcile report
// ---------------------------------------------------------------------------

/// What a login reconciliation changed in the store.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ReconcileReport {
    pub friends_added: usize,
    pub friends_removed: usize,
    pub friends_updated: usize,
    pub requests: usize,
    pub conversations_added: usize,
    pub conversations_removed: usize,
    pub conversations_updated: usize,
    /// Entries the server sent beyond a store cap (dropped like on load).
    pub truncated: usize,
}

// ---------------------------------------------------------------------------
// Session
// ---------------------------------------------------------------------------

/// The client, the state and the store as one object.
pub struct SocialSession<T: WsTransport> {
    client: SocialClient<T>,
    store: SocialStore,
    path: PathBuf,
    debounce: Duration,
    dirty_since: Option<Instant>,
    saves: u64,
    endpoint: Option<(String, Vec<(String, String)>)>,
    needs_resync: bool,
    refresh_requested: bool,
    self_id: Option<PlayerId>,
    pending_messages: usize,
    pending_counter: u64,
    pending_nonce: u64,
}

impl<T: WsTransport> SocialSession<T> {
    /// Loads the store at `path` (a missing file is a fresh store) and wraps
    /// `transport`. A malformed file is an error, never silently replaced.
    pub fn open(transport: T, path: impl Into<PathBuf>) -> Result<Self, SessionError> {
        let path = path.into();
        let store = SocialStore::load_or_default(&path)?;
        Ok(Self::with_store(transport, store, path))
    }

    /// Builds a session around an already-loaded store.
    pub fn with_store(transport: T, store: SocialStore, path: impl Into<PathBuf>) -> Self {
        let pending_nonce = unix_now();
        Self {
            client: SocialClient::new(transport),
            store,
            path: path.into(),
            debounce: DEFAULT_SAVE_DEBOUNCE,
            dirty_since: None,
            saves: 0,
            endpoint: None,
            needs_resync: false,
            refresh_requested: false,
            self_id: None,
            pending_messages: 0,
            pending_counter: 0,
            pending_nonce,
        }
    }

    // -----------------------------------------------------------------
    // Access
    // -----------------------------------------------------------------

    pub fn store(&self) -> &SocialStore {
        &self.store
    }

    /// The state machine the client routes pushes into.
    pub fn state(&self) -> &SocialState {
        self.client.state()
    }

    /// The client, for read-only inspection (transport, channel, events).
    pub fn client(&self) -> &SocialClient<T> {
        &self.client
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn is_connected(&self) -> bool {
        self.client.is_connected()
    }

    /// True after a rich close or a closed transport: reconnect and resync.
    pub fn needs_resync(&self) -> bool {
        self.needs_resync
    }

    /// The last reconnect hint the server sent, if any.
    pub fn rich_close(&self) -> Option<&RichClose> {
        self.client.channel().rich_close()
    }

    /// Whether a server push asked for conversations to be pulled again.
    /// Reading it clears the flag.
    pub fn take_refresh(&mut self) -> bool {
        std::mem::take(&mut self.refresh_requested)
    }

    pub fn self_id(&self) -> Option<PlayerId> {
        self.self_id
    }

    /// The logged-in player, used to label optimistic messages.
    pub fn set_self_id(&mut self, id: PlayerId) {
        self.self_id = Some(id);
    }

    pub fn debounce(&self) -> Duration {
        self.debounce
    }

    pub fn set_debounce(&mut self, debounce: Duration) {
        self.debounce = debounce;
    }

    pub fn is_dirty(&self) -> bool {
        self.dirty_since.is_some()
    }

    /// How many times this session wrote the store.
    pub fn saves(&self) -> u64 {
        self.saves
    }

    // -----------------------------------------------------------------
    // Connection
    // -----------------------------------------------------------------

    /// Opens the social websocket and remembers where, so
    /// [`SocialSession::reconnect`] can get back there.
    pub fn connect(
        &mut self,
        url: &str,
        headers: &[(String, String)],
    ) -> Result<(), SessionError> {
        self.client.connect(url, headers)?;
        self.endpoint = Some((url.to_string(), headers.to_vec()));
        self.needs_resync = false;
        Ok(())
    }

    pub fn disconnect(&mut self) -> Result<(), SessionError> {
        self.client.close(1000, "client close")?;
        Ok(())
    }

    /// Reconnects to the saved endpoint, re-runs both logins, and merges the
    /// server's answer into the store. Used after a rich close or a drop.
    pub fn reconnect(&mut self) -> Result<ReconcileReport, SessionError> {
        let Some((url, headers)) = self.endpoint.clone() else {
            return Err(SessionError::NoEndpoint);
        };
        self.client.connect(&url, &headers)?;
        let friend_output = self.call(&FRIEND_SERVICE, "Login", &[], FriendLogin::decode)?;
        let conversation_output = self.call(
            &CONVERSATION_SERVICE,
            "Login",
            &ConversationLoginRequest::default().encode(),
            ConversationLogin::decode,
        )?;
        let report = self.apply_login(&friend_output, &conversation_output)?;
        self.drain_pushes()?;
        self.maybe_save(Instant::now())?;
        self.needs_resync = false;
        Ok(report)
    }

    // -----------------------------------------------------------------
    // Pushes and persistence
    // -----------------------------------------------------------------

    /// Reads one push frame and mirrors it into the store.
    pub fn poll(&mut self, timeout: Duration) -> Result<Option<PushEvent>, SessionError> {
        let event = match self.client.poll_push(timeout) {
            Ok(event) => event,
            Err(error) => {
                self.note_social_error(&error);
                return Err(error.into());
            }
        };
        // poll_push recorded the event; draining routes each push exactly once.
        self.drain_pushes()?;
        self.maybe_save(Instant::now())?;
        Ok(event)
    }

    /// Mirrors one already-routed push into the store.
    pub fn on_push(
        &mut self,
        event: &PushEvent,
    ) -> Result<Option<SocialEvent>, SessionError> {
        let mapped = self.route_push(event)?;
        self.maybe_save(Instant::now())?;
        Ok(mapped)
    }

    /// Applies one store event and reports whether the store changed.
    pub fn apply_event(&mut self, event: SocialEvent) -> Result<bool, SessionError> {
        let before = self.store.clone();
        self.store.apply(event)?;
        let changed = self.store != before;
        if changed {
            self.mark_dirty(Instant::now());
        }
        Ok(changed)
    }

    /// Writes the store if it is dirty, right now.
    pub fn flush(&mut self) -> Result<bool, SessionError> {
        self.save_now()
    }

    /// Writes the store only when the debounce window has elapsed.
    pub fn flush_if_due(&mut self, now: Instant) -> Result<bool, SessionError> {
        if !self.save_due(now) {
            return Ok(false);
        }
        self.save_now()
    }

    fn route_push(&mut self, event: &PushEvent) -> Result<Option<SocialEvent>, SessionError> {
        match event {
            PushEvent::RefreshConversations | PushEvent::RefreshSocials => {
                self.refresh_requested = true;
                return Ok(None);
            }
            _ => {}
        }
        let Some(mapped) = self.map_push(event) else {
            return Ok(None);
        };
        self.apply_event(mapped.clone())?;
        Ok(Some(mapped))
    }

    fn drain_pushes(&mut self) -> Result<usize, SessionError> {
        let queued = self.client.drain_events();
        let count = queued.len();
        for push in &queued {
            self.route_push(push)?;
        }
        Ok(count)
    }

    fn mark_dirty(&mut self, now: Instant) {
        if self.dirty_since.is_none() {
            self.dirty_since = Some(now);
        }
    }

    fn save_due(&self, now: Instant) -> bool {
        match self.dirty_since {
            Some(since) => now.saturating_duration_since(since) >= self.debounce,
            None => false,
        }
    }

    fn maybe_save(&mut self, now: Instant) -> Result<bool, SessionError> {
        self.flush_if_due(now)
    }

    fn save_now(&mut self) -> Result<bool, SessionError> {
        if self.dirty_since.is_none() {
            return Ok(false);
        }
        self.store.save(&self.path)?;
        self.dirty_since = None;
        self.saves = self.saves.saturating_add(1);
        Ok(true)
    }

    /// Saves a local-only change, restoring `snapshot` if the write fails.
    fn persist_local(&mut self, snapshot: SocialStore) -> Result<(), SessionError> {
        match self.save_now() {
            Ok(_) => Ok(()),
            Err(error) => {
                self.store = snapshot;
                Err(error)
            }
        }
    }

    fn note_social_error(&mut self, error: &SocialError) {
        if matches!(error, SocialError::ConnectionClosed) {
            self.needs_resync = true;
        }
    }

    fn call<R>(
        &mut self,
        service: &ServiceSpec,
        method: &'static str,
        input: &[u8],
        decode: fn(&[u8]) -> Result<R, ProtoError>,
    ) -> Result<R, SessionError> {
        match self.client.call_typed(service, TypedMethod { name: method, decode }, input) {
            Ok(value) => Ok(value),
            Err(error) => {
                self.note_social_error(&error);
                Err(error.into())
            }
        }
    }

    /// Settles one command: replays the pushes read during the RPC, restores
    /// `snapshot` when the command failed, and writes the result once.
    fn finish(
        &mut self,
        snapshot: SocialStore,
        outcome: Result<(), SessionError>,
    ) -> Result<(), SessionError> {
        let queued = self.client.drain_events();
        if outcome.is_err() {
            self.store = snapshot.clone();
            self.mark_dirty(Instant::now());
        }
        let mut push_failure: Option<SessionError> = None;
        for push in &queued {
            if let Err(error) = self.route_push(push) {
                if push_failure.is_none() {
                    push_failure = Some(error);
                }
            }
        }
        if self.store != snapshot {
            self.mark_dirty(Instant::now());
            self.save_now()?;
        }
        match outcome {
            Ok(()) => match push_failure {
                Some(error) => Err(error),
                None => Ok(()),
            },
            Err(error) => Err(error),
        }
    }

    // -----------------------------------------------------------------
    // Login reconciliation
    // -----------------------------------------------------------------

    /// Merges a fresh pair of login responses into the state machine and the
    /// store, then saves. The server wins presence, membership, requests and
    /// unread counts; local notes, favourites, groups, mutes and cached
    /// messages survive.
    pub fn apply_login(
        &mut self,
        friend_login: &FriendLogin,
        conversation_login: &ConversationLogin,
    ) -> Result<ReconcileReport, SessionError> {
        let state_before = self.client.state().clone();
        let mut state_result = self.client.state_mut().apply_friend_login(friend_login);
        if state_result.is_ok() {
            state_result = self.client.state_mut().apply_conversation_login(conversation_login);
        }
        if let Err(error) = state_result {
            *self.client.state_mut() = state_before;
            return Err(error.into());
        }

        let before = self.store.clone();
        let mut report = ReconcileReport::default();

        // Friends: the server's list is authoritative, local metadata sticks.
        let mut existing: BTreeMap<String, StoredFriend> =
            std::mem::take(&mut self.store.friends)
                .into_iter()
                .map(|friend| (friend.uuid.clone(), friend))
                .collect();
        let mut presence: BTreeMap<String, (String, Presence, u64)> = BTreeMap::new();
        for offline in &friend_login.offline_friends {
            presence.insert(
                offline.player.id.to_uuid_string(),
                (
                    offline.player.username.clone(),
                    Presence::Offline,
                    timestamp_seconds(offline.last_visible_online.as_ref()),
                ),
            );
        }
        // Online entries overwrite offline ones for the same player.
        for online in &friend_login.online_friends {
            presence.insert(
                online.player.id.to_uuid_string(),
                (online.player.username.clone(), presence_of(online.status), 0),
            );
        }
        let mut friends = Vec::new();
        for (uuid, (name, status, at)) in presence {
            if friends.len() >= MAX_FRIENDS {
                report.truncated += 1;
                continue;
            }
            let mut friend = StoredFriend::new(uuid.clone(), name);
            friend.status = status;
            if let Some(old) = existing.remove(&uuid) {
                friend.note = old.note.clone();
                friend.favourite = old.favourite;
                friend.group = old.group.clone();
                friend.extra = old.extra.clone();
                // A login without a timestamp must not erase the last known one.
                friend.last_seen = if at > 0 { at } else { old.last_seen };
                if friend != old {
                    report.friends_updated += 1;
                }
            } else {
                friend.last_seen = at;
                report.friends_added += 1;
            }
            friends.push(friend);
        }
        report.friends_removed = existing.len();
        self.store.friends = friends;

        // Requests: rebuilt from the server, keeping unknown fields per key.
        let mut old_requests: BTreeMap<(String, RequestDirection), PendingRequest> =
            std::mem::take(&mut self.store.requests)
                .into_iter()
                .map(|request| ((request.uuid.clone(), request.direction), request))
                .collect();
        let mut requests = Vec::new();
        let mut request_keys = BTreeSet::new();
        for (direction, list) in [
            (RequestDirection::Outgoing, &friend_login.outbound_friend_add_requests),
            (RequestDirection::Incoming, &friend_login.inbound_friend_add_requests),
        ] {
            for request in list {
                let uuid = request.player.id.to_uuid_string();
                if !request_keys.insert((uuid.clone(), direction)) {
                    continue;
                }
                if requests.len() >= MAX_PENDING_REQUESTS {
                    report.truncated += 1;
                    continue;
                }
                let mut pending = old_requests
                    .remove(&(uuid.clone(), direction))
                    .unwrap_or_default();
                pending.uuid = uuid;
                pending.name = request.player.username.clone();
                pending.direction = direction;
                let at = timestamp_seconds(request.sent_at.as_ref());
                if at > 0 {
                    pending.sent_at = at;
                }
                requests.push(pending);
            }
        }
        self.store.requests = requests;
        report.requests = self.store.requests.len();

        // Conversations: server membership and unread, local history and mute.
        let mut existing_conversations = std::mem::take(&mut self.store.conversations);
        let mut conversations = BTreeMap::new();
        let mut seen_conversations = BTreeSet::new();
        for stub in &conversation_login.conversations {
            let Some(reference) = stub.conversation_reference.as_ref() else {
                continue;
            };
            let id = reference.id().to_uuid_string();
            if !seen_conversations.insert(id.clone()) {
                continue;
            }
            if conversations.len() >= MAX_CONVERSATIONS {
                report.truncated += 1;
                continue;
            }
            let unread = stub
                .user_state
                .as_ref()
                .map(|state| state.unread_count.max(0) as u32)
                .unwrap_or(0)
                .min(MAX_UNREAD);
            match existing_conversations.remove(&id) {
                Some(mut conversation) => {
                    if conversation.unread != unread {
                        report.conversations_updated += 1;
                    }
                    conversation.unread = unread;
                    conversations.insert(id, conversation);
                }
                None => {
                    report.conversations_added += 1;
                    conversations.insert(
                        id.clone(),
                        StoredConversation { id, unread, ..Default::default() },
                    );
                }
            }
        }
        report.conversations_removed = existing_conversations.len();
        self.store.conversations = conversations;

        // Privacy the server states on login; unspecified leaves the file alone.
        let privacy = &mut self.store.settings.privacy;
        privacy.allow_friend_requests = friend_login.allow_friend_requests;
        if let Some(text) = last_seen_text(friend_login.last_seen_visibility) {
            privacy.last_seen_visibility = text.to_string();
        }
        if let Some(text) = country_flag_text(friend_login.country_flag_visibility) {
            privacy.country_flag_visibility = text.to_string();
        }

        if self.store != before {
            self.mark_dirty(Instant::now());
            self.save_now()?;
        }
        Ok(report)
    }

    // -----------------------------------------------------------------
    // Push -> store mapping
    // -----------------------------------------------------------------

    /// Reduces one routed push to the store event it corresponds to. Pushes
    /// the store has no field for (radio, locations, chat lines, notifications,
    /// conversation names/policies) return `None`; the state machine already
    /// applied them.
    fn map_push(&self, event: &PushEvent) -> Option<SocialEvent> {
        let state = self.client.state();
        match event {
            PushEvent::FriendOnline(id) => {
                let friend = state.friends.get(id);
                Some(SocialEvent::FriendOnline {
                    uuid: id.to_uuid_string(),
                    name: friend.map(|friend| friend.username.clone()).unwrap_or_default(),
                    status: friend
                        .map(|friend| presence_of(friend.status))
                        .unwrap_or(Presence::Offline),
                    at: friend
                        .and_then(|friend| friend.last_seen.as_ref())
                        .map(|timestamp| timestamp_seconds(Some(timestamp)))
                        .unwrap_or(0),
                })
            }
            PushEvent::FriendOffline(id) => Some(SocialEvent::FriendOffline {
                uuid: id.to_uuid_string(),
                last_seen: state
                    .friends
                    .get(id)
                    .and_then(|friend| friend.last_seen.as_ref())
                    .map(|timestamp| timestamp_seconds(Some(timestamp)))
                    .unwrap_or(0),
            }),
            PushEvent::FriendRemoved(id) => {
                Some(SocialEvent::FriendRemoved { uuid: id.to_uuid_string() })
            }
            PushEvent::FriendRequestReceived(id) => Some(SocialEvent::RequestReceived {
                uuid: id.to_uuid_string(),
                name: state
                    .inbound_requests
                    .get(id)
                    .map(|request| request.player.username.clone())
                    .unwrap_or_default(),
                at: state
                    .inbound_requests
                    .get(id)
                    .and_then(|request| request.sent_at.as_ref())
                    .map(|timestamp| timestamp_seconds(Some(timestamp)))
                    .unwrap_or(0),
            }),
            PushEvent::FriendRequestAccepted(id) => Some(SocialEvent::RequestAccepted {
                uuid: id.to_uuid_string(),
                name: state
                    .friends
                    .get(id)
                    .map(|friend| friend.username.clone())
                    .unwrap_or_default(),
            }),
            PushEvent::FriendRequestDenied(id) => {
                Some(SocialEvent::RequestDenied { uuid: id.to_uuid_string() })
            }
            PushEvent::FriendRequestCanceled(id) => {
                Some(SocialEvent::RequestCanceled { uuid: id.to_uuid_string() })
            }
            PushEvent::ConversationMessage { conversation, message_id, .. } => {
                let message = state
                    .messages
                    .get(conversation)?
                    .iter()
                    .find(|message| message.id == *message_id)?;
                let sender = message
                    .sender
                    .as_ref()
                    .and_then(|sender| sender.player.as_ref())
                    .map(|player| player.id);
                let outgoing = match self.self_id {
                    Some(me) => sender == Some(me),
                    None => false,
                };
                let stored = stored_message(message);
                if outgoing {
                    Some(SocialEvent::MessageSent {
                        conversation: conversation.to_uuid_string(),
                        message: stored,
                    })
                } else {
                    Some(SocialEvent::MessageReceived {
                        conversation: conversation.to_uuid_string(),
                        message: stored,
                    })
                }
            }
            PushEvent::ConversationAdded(id)
            | PushEvent::ConversationParticipantsChanged(id) => {
                let participants = state
                    .conversations
                    .get(id)
                    .map(|entry| {
                        entry
                            .participants
                            .keys()
                            .map(|participant| participant.to_uuid_string())
                            .collect()
                    })
                    .unwrap_or_default();
                Some(SocialEvent::ConversationAdded {
                    id: id.to_uuid_string(),
                    participants,
                })
            }
            PushEvent::ConversationRemoved(id) => {
                Some(SocialEvent::ConversationRemoved { id: id.to_uuid_string() })
            }
            PushEvent::ConversationMessageRemoved { conversation, message_id } => {
                Some(SocialEvent::MessageRemoved {
                    conversation: conversation.to_uuid_string(),
                    message: message_id.to_uuid_string(),
                })
            }
            PushEvent::ConversationHistoryDeleted { conversation, sender } => {
                Some(SocialEvent::MessagesCleared {
                    conversation: conversation.to_uuid_string(),
                    sender: sender.map(|sender| sender.to_uuid_string()),
                })
            }
            PushEvent::FriendLocationChanged(_)
            | PushEvent::FriendRadioInfo(_)
            | PushEvent::ConversationPresendAction { .. }
            | PushEvent::ConversationOwnerUpdated(_)
            | PushEvent::ConversationNameUpdated(_)
            | PushEvent::ConversationIconUpdated(_)
            | PushEvent::ConversationPinnedMessage { .. }
            | PushEvent::ConversationPolicyUpdated(_)
            | PushEvent::RefreshConversations
            | PushEvent::ChatReceived { .. }
            | PushEvent::NotificationDisplayed { .. }
            | PushEvent::NotificationAdded(_)
            | PushEvent::NotificationRemoved(_)
            | PushEvent::RefreshSocials
            | PushEvent::Unhandled(_) => None,
        }
    }

    // -----------------------------------------------------------------
    // Commands
    // -----------------------------------------------------------------

    fn next_pending_id(&mut self) -> String {
        self.pending_counter = self.pending_counter.saturating_add(1);
        format!("pending-{:x}-{:x}", self.pending_nonce, self.pending_counter)
    }

    fn self_uuid(&self) -> String {
        self.self_id.map(|id| id.to_uuid_string()).unwrap_or_default()
    }

    fn drop_pending_message(&mut self, conversation: &str, pending_id: &str) {
        let Some(entry) = self.store.conversations.get_mut(conversation) else {
            return;
        };
        entry.messages.retain(|message| message.id != pending_id);
        let stale_last = entry
            .last_message
            .as_ref()
            .map(|last| last.id == pending_id)
            .unwrap_or(false);
        if stale_last {
            entry.last_message = entry.messages.last().cloned();
        }
    }

    /// Sends a conversation message. The store gets a pending echo (and unread
    /// clears) before the RPC; a failed or rejected send rolls it back, a
    /// successful one drops the echo until the server push arrives with the
    /// canonical message id.
    pub fn send_message(
        &mut self,
        conversation: PlayerId,
        text: &str,
    ) -> Result<(), SessionError> {
        if text.is_empty() {
            return Err(SessionError::Invalid {
                field: "message text",
                message: "is empty".to_string(),
            });
        }
        if text.len() > MAX_MESSAGE_BYTES {
            return Err(SessionError::MessageTooLong { len: text.len(), max: MAX_MESSAGE_BYTES });
        }
        if self.pending_messages >= MAX_PENDING_MESSAGES {
            return Err(SessionError::PendingLimit { max: MAX_PENDING_MESSAGES });
        }
        let snapshot = self.store.clone();
        let key = conversation.to_uuid_string();
        let pending_id = self.next_pending_id();
        let mut message = StoredMessage::new(pending_id.clone(), self.self_uuid(), text);
        message.at = unix_now();
        self.store.apply(SocialEvent::MessageSent {
            conversation: key.clone(),
            message,
        })?;
        self.pending_messages += 1;
        self.mark_dirty(Instant::now());

        let request = SendConversationMessageRequest {
            conversation_reference: Some(ConversationReference::conversation(conversation)),
            message_contents: Some(ConversationMessageContents {
                plain_text: text.to_string(),
                ..Default::default()
            }),
        };
        let outcome = self
            .call::<SendConversationMessageResponse>(
                &CONVERSATION_SERVICE,
                "SendConversationMessage",
                &request.encode(),
                SendConversationMessageResponse::decode,
            )
            .and_then(|response| {
                if response.status == SendConversationMessageResponse::STATUS_OK {
                    Ok(())
                } else {
                    Err(SessionError::Rejected {
                        method: "SendConversationMessage",
                        status: response.status,
                    })
                }
            });
        self.pending_messages = self.pending_messages.saturating_sub(1);
        if outcome.is_ok() {
            self.drop_pending_message(&key, &pending_id);
        }
        self.finish(snapshot, outcome)
    }

    /// Marks a conversation read. The RPC is `UnfocusConversations`, the one
    /// call the harvested service has for clearing focus/unread.
    pub fn mark_read(&mut self, conversation: PlayerId) -> Result<u32, SessionError> {
        let snapshot = self.store.clone();
        let key = conversation.to_uuid_string();
        let cleared = self.store.mark_read(&key);
        self.mark_dirty(Instant::now());
        let outcome = self
            .call::<UnfocusConversationsResponse>(
                &CONVERSATION_SERVICE,
                "UnfocusConversations",
                &UnfocusConversationsRequest {}.encode(),
                UnfocusConversationsResponse::decode,
            )
            .map(|_| ());
        if outcome.is_ok() {
            self.client.state_mut().mark_read(conversation);
        }
        self.finish(snapshot, outcome)?;
        Ok(cleared)
    }

    pub fn accept_request(&mut self, sender: PlayerId) -> Result<(), SessionError> {
        let snapshot = self.store.clone();
        let uuid = sender.to_uuid_string();
        let name = self
            .client
            .state()
            .inbound_requests
            .get(&sender)
            .map(|request| request.player.username.clone())
            .or_else(|| self.store.friend(&uuid).map(|friend| friend.name.clone()))
            .unwrap_or_default();
        self.store.apply(SocialEvent::RequestAccepted { uuid, name })?;
        self.mark_dirty(Instant::now());
        let outcome = self
            .call::<AcceptFriendRequestResponse>(
                &FRIEND_SERVICE,
                "AcceptFriendRequest",
                &AcceptFriendRequestRequest { sender_uuid: sender }.encode(),
                AcceptFriendRequestResponse::decode,
            )
            .and_then(|response| {
                if response.status == AcceptFriendRequestResponse::STATUS_OK {
                    Ok(())
                } else {
                    Err(SessionError::Rejected {
                        method: "AcceptFriendRequest",
                        status: response.status,
                    })
                }
            });
        if outcome.is_ok() {
            self.client.state_mut().accept_request(sender);
        }
        self.finish(snapshot, outcome)
    }

    pub fn deny_request(&mut self, sender: PlayerId) -> Result<(), SessionError> {
        let snapshot = self.store.clone();
        self.store.apply(SocialEvent::RequestDenied { uuid: sender.to_uuid_string() })?;
        self.mark_dirty(Instant::now());
        let outcome = self
            .call::<DenyFriendRequestResponse>(
                &FRIEND_SERVICE,
                "DenyFriendRequest",
                &DenyFriendRequestRequest { sender_uuid: sender }.encode(),
                DenyFriendRequestResponse::decode,
            )
            .map(|_| ());
        if outcome.is_ok() {
            self.client.state_mut().inbound_requests.remove(&sender);
        }
        self.finish(snapshot, outcome)
    }

    pub fn cancel_request(&mut self, target: PlayerId) -> Result<(), SessionError> {
        let snapshot = self.store.clone();
        self.store.apply(SocialEvent::RequestCanceled { uuid: target.to_uuid_string() })?;
        self.mark_dirty(Instant::now());
        let outcome = self
            .call::<CancelFriendRequestResponse>(
                &FRIEND_SERVICE,
                "CancelFriendRequest",
                &CancelFriendRequestRequest { target_uuid: target }.encode(),
                CancelFriendRequestResponse::decode,
            )
            .map(|_| ());
        if outcome.is_ok() {
            self.client.state_mut().outbound_requests.remove(&target);
        }
        self.finish(snapshot, outcome)
    }

    /// Sends a friend request. The optimistic pending entry needs the target's
    /// id, which the RPC itself does not carry (it sends the username), so the
    /// caller passes the resolved [`PlayerRef`].
    pub fn add_friend(&mut self, target: &PlayerRef) -> Result<(), SessionError> {
        let snapshot = self.store.clone();
        self.store.apply(SocialEvent::RequestSent {
            uuid: target.id.to_uuid_string(),
            name: target.username.clone(),
            at: unix_now(),
        })?;
        self.mark_dirty(Instant::now());
        let outcome = match self.call::<SendFriendRequestResponse>(
            &FRIEND_SERVICE,
            "SendFriendRequest",
            &SendFriendRequestRequest { target_username: target.username.clone() }.encode(),
            SendFriendRequestResponse::decode,
        ) {
            Ok(response) if response.status == SendFriendRequestResponse::STATUS_OK => {
                let mut replaced = Ok(());
                if let Some(server) = &response.target {
                    if server.id != target.id {
                        replaced = self
                            .store
                            .apply(SocialEvent::RequestCanceled {
                                uuid: target.id.to_uuid_string(),
                            })
                            .and_then(|_| {
                                self.store.apply(SocialEvent::RequestSent {
                                    uuid: server.id.to_uuid_string(),
                                    name: server.username.clone(),
                                    at: unix_now(),
                                })
                            })
                            .map(|_| ())
                            .map_err(SessionError::from);
                    }
                }
                if replaced.is_ok() {
                    let resolved = response.target.clone().unwrap_or_else(|| target.clone());
                    self.client.state_mut().outbound_requests.insert(
                        resolved.id,
                        FriendRequest { player: resolved, ..Default::default() },
                    );
                }
                replaced
            }
            Ok(response) => Err(SessionError::Rejected {
                method: "SendFriendRequest",
                status: response.status,
            }),
            Err(error) => Err(error),
        };
        self.finish(snapshot, outcome)
    }

    pub fn remove_friend(&mut self, friend: PlayerId) -> Result<(), SessionError> {
        let snapshot = self.store.clone();
        self.store.apply(SocialEvent::FriendRemoved { uuid: friend.to_uuid_string() })?;
        self.mark_dirty(Instant::now());
        let outcome = self
            .call::<RemoveFriendResponse>(
                &FRIEND_SERVICE,
                "RemoveFriend",
                &RemoveFriendRequest { friend_uuid: friend }.encode(),
                RemoveFriendResponse::decode,
            )
            .map(|_| ());
        if outcome.is_ok() {
            self.client.state_mut().remove_friend(friend);
            self.client.state_mut().pinned_friends.remove(&friend);
        }
        self.finish(snapshot, outcome)
    }

    /// Sets a friend note. Local-only: the social protos have no note RPC, so
    /// nothing goes on the wire and the change is saved directly.
    pub fn set_note(&mut self, friend: PlayerId, note: &str) -> Result<(), SessionError> {
        let snapshot = self.store.clone();
        let uuid = friend.to_uuid_string();
        if !self.store.set_note(&uuid, note) {
            return Err(SessionError::UnknownFriend(uuid));
        }
        self.mark_dirty(Instant::now());
        self.persist_local(snapshot)
    }

    /// Pins or unpins a friend (`AddFriendPin` / `RemoveFriendPin`).
    pub fn set_favourite(
        &mut self,
        friend: PlayerId,
        favourite: bool,
    ) -> Result<(), SessionError> {
        let snapshot = self.store.clone();
        let uuid = friend.to_uuid_string();
        if !self.store.set_favourite(&uuid, favourite) {
            return Err(SessionError::UnknownFriend(uuid));
        }
        self.mark_dirty(Instant::now());
        let outcome = if favourite {
            self.call::<AddFriendPinResponse>(
                &FRIEND_SERVICE,
                "AddFriendPin",
                &AddFriendPinRequest { target_uuid: friend }.encode(),
                AddFriendPinResponse::decode,
            )
            .and_then(|response| {
                if response.status == AddFriendPinResponse::STATUS_OK
                    || response.status == AddFriendPinResponse::STATUS_FRIEND_ALREADY_PINNED
                {
                    Ok(())
                } else {
                    Err(SessionError::Rejected {
                        method: "AddFriendPin",
                        status: response.status,
                    })
                }
            })
        } else {
            self.call::<RemoveFriendPinResponse>(
                &FRIEND_SERVICE,
                "RemoveFriendPin",
                &RemoveFriendPinRequest { target_uuid: friend }.encode(),
                RemoveFriendPinResponse::decode,
            )
            .and_then(|response| {
                if response.status == RemoveFriendPinResponse::STATUS_OK
                    || response.status == RemoveFriendPinResponse::STATUS_FRIEND_NOT_PINNED
                {
                    Ok(())
                } else {
                    Err(SessionError::Rejected {
                        method: "RemoveFriendPin",
                        status: response.status,
                    })
                }
            })
        };
        if outcome.is_ok() {
            if favourite {
                self.client.state_mut().pinned_friends.insert(friend);
            } else {
                self.client.state_mut().pinned_friends.remove(&friend);
            }
        }
        self.finish(snapshot, outcome)
    }

    /// Mutes or unmutes a conversation. Local-only: the harvested service has
    /// no mute RPC, so this never sends a frame and saves directly.
    pub fn mute_conversation(
        &mut self,
        conversation: PlayerId,
        muted: bool,
    ) -> Result<(), SessionError> {
        let snapshot = self.store.clone();
        let key = conversation.to_uuid_string();
        if !self.store.conversations.contains_key(&key) {
            return Err(SessionError::UnknownConversation(key));
        }
        if !self.store.set_muted(&key, muted) {
            return Ok(());
        }
        self.mark_dirty(Instant::now());
        self.persist_local(snapshot)
    }

    /// Applies privacy settings, sending the RPC for every field that changed:
    /// `ToggleFriendRequests`, `SetLastSeenVisibility`,
    /// `SetCountryFlagVisibility`, `SetGroupChatInvitePrivacy`. Any failure
    /// restores the whole local document (already-sent RPCs stay on the server).
    pub fn set_privacy(&mut self, privacy: &PrivacySettings) -> Result<(), SessionError> {
        let snapshot = self.store.clone();
        let previous = self.store.settings.privacy.clone();
        self.store.settings.privacy = privacy.clone();
        self.mark_dirty(Instant::now());

        let outcome = (|| -> Result<(), SessionError> {
            if previous.allow_friend_requests != privacy.allow_friend_requests {
                self.call::<ToggleFriendRequestsResponse>(
                    &FRIEND_SERVICE,
                    "ToggleFriendRequests",
                    &ToggleFriendRequestsRequest {
                        allow_friend_requests: privacy.allow_friend_requests,
                    }
                    .encode(),
                    ToggleFriendRequestsResponse::decode,
                )?;
            }
            if previous.last_seen_visibility != privacy.last_seen_visibility {
                let visibility = last_seen_from_text(&privacy.last_seen_visibility).ok_or_else(
                    || SessionError::InvalidPrivacy {
                        field: "lastSeenVisibility",
                        value: privacy.last_seen_visibility.clone(),
                    },
                )?;
                self.call::<SetLastSeenVisibilityResponse>(
                    &FRIEND_SERVICE,
                    "SetLastSeenVisibility",
                    &SetLastSeenVisibilityRequest { visibility }.encode(),
                    SetLastSeenVisibilityResponse::decode,
                )?;
            }
            if previous.country_flag_visibility != privacy.country_flag_visibility {
                let visibility =
                    country_flag_from_text(&privacy.country_flag_visibility).ok_or_else(
                        || SessionError::InvalidPrivacy {
                            field: "countryFlagVisibility",
                            value: privacy.country_flag_visibility.clone(),
                        },
                    )?;
                self.call::<SetCountryFlagVisibilityResponse>(
                    &FRIEND_SERVICE,
                    "SetCountryFlagVisibility",
                    &SetCountryFlagVisibilityRequest { visibility }.encode(),
                    SetCountryFlagVisibilityResponse::decode,
                )?;
            }
            if previous.group_invite_privacy != privacy.group_invite_privacy {
                let privacy_value =
                    group_invite_from_text(&privacy.group_invite_privacy).ok_or_else(|| {
                        SessionError::InvalidPrivacy {
                            field: "groupInvitePrivacy",
                            value: privacy.group_invite_privacy.clone(),
                        }
                    })?;
                self.call::<SetGroupChatInvitePrivacyResponse>(
                    &FRIEND_SERVICE,
                    "SetGroupChatInvitePrivacy",
                    &SetGroupChatInvitePrivacyRequest { privacy: privacy_value }.encode(),
                    SetGroupChatInvitePrivacyResponse::decode,
                )?;
            }
            Ok(())
        })();

        if outcome.is_ok() {
            self.client.state_mut().allow_friend_requests = privacy.allow_friend_requests;
        }
        self.finish(snapshot, outcome)
    }
}

// ---------------------------------------------------------------------------
// Conversions
// ---------------------------------------------------------------------------

/// The store's presence for one wire status.
pub fn presence_of(status: FriendStatus) -> Presence {
    match status {
        FriendStatus::Online => Presence::Online,
        FriendStatus::Away => Presence::Away,
        FriendStatus::Busy => Presence::Busy,
        FriendStatus::Invisible => Presence::Invisible,
        FriendStatus::Unspecified => Presence::Offline,
    }
}

fn timestamp_seconds(timestamp: Option<&Timestamp>) -> u64 {
    timestamp.map(|timestamp| timestamp.seconds.max(0) as u64).unwrap_or(0)
}

/// One conversation message as the store keeps it (id, sender, preview, time).
pub fn stored_message(message: &ConversationMessage) -> StoredMessage {
    let sender = message.sender.as_ref().and_then(|sender| sender.player.as_ref());
    let mut stored = StoredMessage::new(
        message.id.to_uuid_string(),
        sender.map(|player| player.id.to_uuid_string()).unwrap_or_default(),
        message.preview(),
    );
    stored.sender_name = sender.map(|player| player.username.clone()).unwrap_or_default();
    stored.at = timestamp_seconds(message.sent_at.as_ref());
    stored
}

fn last_seen_text(visibility: LastSeenVisibility) -> Option<&'static str> {
    match visibility {
        LastSeenVisibility::Unspecified => None,
        LastSeenVisibility::Friends => Some("friends"),
        LastSeenVisibility::Noone => Some("noone"),
        LastSeenVisibility::Everyone => Some("everyone"),
    }
}

fn country_flag_text(visibility: CountryFlagVisibility) -> Option<&'static str> {
    match visibility {
        CountryFlagVisibility::Unspecified => None,
        CountryFlagVisibility::Everyone => Some("everyone"),
        CountryFlagVisibility::Friends => Some("friends"),
        CountryFlagVisibility::Noone => Some("noone"),
    }
}

fn last_seen_from_text(text: &str) -> Option<LastSeenVisibility> {
    match text.trim().to_ascii_lowercase().as_str() {
        "everyone" => Some(LastSeenVisibility::Everyone),
        "friends" => Some(LastSeenVisibility::Friends),
        "noone" | "none" | "nobody" => Some(LastSeenVisibility::Noone),
        _ => None,
    }
}

fn country_flag_from_text(text: &str) -> Option<CountryFlagVisibility> {
    match text.trim().to_ascii_lowercase().as_str() {
        "everyone" => Some(CountryFlagVisibility::Everyone),
        "friends" => Some(CountryFlagVisibility::Friends),
        "noone" | "none" | "nobody" => Some(CountryFlagVisibility::Noone),
        _ => None,
    }
}

fn group_invite_from_text(text: &str) -> Option<GroupChatInvitePrivacy> {
    match text.trim().to_ascii_lowercase().as_str() {
        "friends" => Some(GroupChatInvitePrivacy::Friends),
        "noone" | "none" | "nobody" => Some(GroupChatInvitePrivacy::Noone),
        _ => None,
    }
}

fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_secs())
        .unwrap_or(0)
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    use crate::lunar_net::rpc::ReconnectDelay;
    use crate::lunar_net::social::client::MockRpcTransport;
    use crate::lunar_net::social::conversation::{
        ConversationMessagePush, ConversationStub, UserConversationState,
    };
    use crate::lunar_net::social::friend::{FriendStatusPush, OnlineFriend};
    use crate::lunar_net::ws::{WsError, WsMessage};

    const ALPHA: &str = "aaaaaaaa-aaaa-aaaa-aaaa-aaaaaaaaaaaa";
    const BETA: &str = "bbbbbbbb-bbbb-bbbb-bbbb-bbbbbbbbbbbb";
    const GAMMA: &str = "cccccccc-cccc-cccc-cccc-cccccccccccc";
    const DELTA: &str = "dddddddd-dddd-dddd-dddd-dddddddddddd";

    fn alpha() -> PlayerId {
        PlayerId::new(0xaaaa_aaaa_aaaa_aaaa, 0xaaaa_aaaa_aaaa_aaaa)
    }

    fn beta() -> PlayerId {
        PlayerId::new(0xbbbb_bbbb_bbbb_bbbb, 0xbbbb_bbbb_bbbb_bbbb)
    }

    fn gamma() -> PlayerId {
        PlayerId::new(0xcccc_cccc_cccc_cccc, 0xcccc_cccc_cccc_cccc)
    }

    fn delta() -> PlayerId {
        PlayerId::new(0xdddd_dddd_dddd_dddd, 0xdddd_dddd_dddd_dddd)
    }

    static NEXT_ID: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

    struct TempDir(PathBuf);

    impl TempDir {
        fn new(tag: &str) -> Self {
            let id = NEXT_ID.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            let dir = std::env::temp_dir()
                .join(format!("ojbs-social-session-{tag}-{}-{id}", std::process::id()));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).unwrap();
            TempDir(dir)
        }

        fn store_path(&self) -> PathBuf {
            self.0.join("social.json")
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn session(
        tag: &str,
    ) -> (SocialSession<MockRpcTransport>, MockRpcTransport, TempDir) {
        let dir = TempDir::new(tag);
        let mock = MockRpcTransport::new();
        let session = SocialSession::open(mock.clone(), dir.store_path()).unwrap();
        (session, mock, dir)
    }

    fn session_with_store(
        tag: &str,
        store: SocialStore,
    ) -> (SocialSession<MockRpcTransport>, MockRpcTransport, TempDir) {
        let dir = TempDir::new(tag);
        let mock = MockRpcTransport::new();
        let session =
            SocialSession::with_store(mock.clone(), store, dir.store_path());
        (session, mock, dir)
    }

    fn connect(session: &mut SocialSession<MockRpcTransport>) {
        session.connect("wss://social.example/ws", &[]).unwrap();
    }

    fn push_online(mock: &MockRpcTransport, id: PlayerId, name: &str) {
        mock.push(
            "lunarclient.websocket.friend.v1.FriendStatusPush",
            &FriendStatusPush::OnlineFriend(OnlineFriend {
                player: PlayerRef::new(id, name),
                status: FriendStatus::Online,
                ..Default::default()
            })
            .encode(),
        )
        .unwrap();
    }

    fn conversation_message(id: PlayerId, sender: PlayerId, text: &str) -> ConversationMessage {
        ConversationMessage {
            id,
            sender: Some(crate::lunar_net::social::conversation::ConversationSender {
                player: Some(PlayerRef::new(sender, "sender")),
            }),
            contents: Some(ConversationMessageContents {
                plain_text: text.to_string(),
                ..Default::default()
            }),
            ..Default::default()
        }
    }

    fn push_message(
        mock: &MockRpcTransport,
        conversation: PlayerId,
        message: ConversationMessage,
    ) {
        mock.push(
            "lunarclient.websocket.conversation.v1.ConversationMessagePush",
            &ConversationMessagePush {
                conversation_reference: Some(ConversationReference::conversation(conversation)),
                message: Some(message),
                updated: false,
            }
            .encode(),
        )
        .unwrap();
    }

    fn store_with_conversation(id: &str) -> SocialStore {
        let mut store = SocialStore::default();
        store
            .apply(SocialEvent::ConversationAdded {
                id: id.to_string(),
                participants: vec![ALPHA.to_string()],
            })
            .unwrap();
        store
    }

    #[test]
    fn open_loads_an_existing_store() {
        let dir = TempDir::new("load");
        let mut store = SocialStore::default();
        store
            .apply(SocialEvent::FriendOnline {
                uuid: ALPHA.to_string(),
                name: "Alpha".to_string(),
                status: Presence::Online,
                at: 10,
            })
            .unwrap();
        store.save(&dir.store_path()).unwrap();

        let mock = MockRpcTransport::new();
        let session = SocialSession::open(mock, dir.store_path()).unwrap();
        assert_eq!(session.store().friend(ALPHA).unwrap().name, "Alpha");
        assert_eq!(session.store().friend(ALPHA).unwrap().status, Presence::Online);
        assert_eq!(session.path(), dir.store_path());
    }

    #[test]
    fn push_routes_through_state_and_persists() {
        let (mut session, mock, dir) = session("push");
        connect(&mut session);
        session.set_debounce(Duration::ZERO);

        push_online(&mock, alpha(), "Alpha");
        let event = session.poll(Duration::from_millis(1)).unwrap().unwrap();
        assert_eq!(event, PushEvent::FriendOnline(alpha()));
        assert!(session.state().friends.contains_key(&alpha()));

        let stored = SocialStore::load(&dir.store_path()).unwrap();
        assert_eq!(stored.friend(ALPHA).unwrap().name, "Alpha");
        assert_eq!(stored.friend(ALPHA).unwrap().status, Presence::Online);
    }

    #[test]
    fn saves_are_debounced_until_the_window_elapses() {
        let (mut session, mock, dir) = session("debounce");
        connect(&mut session);
        session.set_debounce(Duration::from_secs(60));

        push_online(&mock, alpha(), "Alpha");
        session.poll(Duration::from_millis(1)).unwrap().unwrap();
        assert!(session.is_dirty());
        assert!(!dir.store_path().exists());
        assert_eq!(session.saves(), 0);

        let saved = session
            .flush_if_due(Instant::now() + Duration::from_secs(61))
            .unwrap();
        assert!(saved);
        assert!(!session.is_dirty());
        assert!(dir.store_path().exists());
        assert_eq!(session.saves(), 1);
    }

    #[test]
    fn message_push_counts_unread_once_and_persists() {
        let (mut session, mock, dir) =
            session_with_store("message", store_with_conversation(GAMMA));
        connect(&mut session);
        session.set_debounce(Duration::ZERO);

        push_message(&mock, gamma(), conversation_message(delta(), alpha(), "hello"));
        session.poll(Duration::from_millis(1)).unwrap().unwrap();

        assert_eq!(session.store().conversation(GAMMA).unwrap().unread, 1);
        assert_eq!(session.store().conversation(GAMMA).unwrap().messages.len(), 1);
        let stored = SocialStore::load(&dir.store_path()).unwrap();
        assert_eq!(stored.conversation(GAMMA).unwrap().unread, 1);
        assert_eq!(
            stored.conversation(GAMMA).unwrap().messages[0].text,
            "hello"
        );
    }

    #[test]
    fn accept_request_sends_the_rpc_and_updates_the_store() {
        let mut store = SocialStore::default();
        store
            .apply(SocialEvent::RequestReceived {
                uuid: ALPHA.to_string(),
                name: "Alpha".to_string(),
                at: 1,
            })
            .unwrap();
        let (mut session, mock, dir) = session_with_store("accept", store);
        connect(&mut session);
        mock.on_request(
            FRIEND_SERVICE.name,
            "AcceptFriendRequest",
            AcceptFriendRequestResponse {
                status: AcceptFriendRequestResponse::STATUS_OK,
                offline_friend: None,
            }
            .encode(),
        );

        session.accept_request(alpha()).unwrap();

        let sent = mock.sent();
        assert_eq!(sent.len(), 1);
        assert_eq!(sent[0].service, FRIEND_SERVICE.name);
        assert_eq!(sent[0].method, "AcceptFriendRequest");
        assert_eq!(
            AcceptFriendRequestRequest::decode(&sent[0].input).unwrap().sender_uuid,
            alpha()
        );
        assert!(session.store().friend(ALPHA).is_some());
        assert!(session.store().request(ALPHA, RequestDirection::Incoming).is_none());
        let stored = SocialStore::load(&dir.store_path()).unwrap();
        assert!(stored.friend(ALPHA).is_some());
    }

    #[test]
    fn send_message_round_trips_and_clears_unread() {
        let mut store = store_with_conversation(GAMMA);
        for _ in 0..3 {
            store.mark_unread(GAMMA);
        }
        let (mut session, mock, _dir) = session_with_store("send", store);
        connect(&mut session);
        mock.on_request(
            CONVERSATION_SERVICE.name,
            "SendConversationMessage",
            SendConversationMessageResponse {
                status: SendConversationMessageResponse::STATUS_OK,
            }
            .encode(),
        );

        session.send_message(gamma(), "hello").unwrap();

        let sent = mock.sent();
        assert_eq!(sent.len(), 1);
        assert_eq!(sent[0].method, "SendConversationMessage");
        let request = SendConversationMessageRequest::decode(&sent[0].input).unwrap();
        assert_eq!(
            request.conversation_reference,
            Some(ConversationReference::conversation(gamma()))
        );
        assert_eq!(request.message_contents.unwrap().plain_text, "hello");
        assert_eq!(session.store().conversation(GAMMA).unwrap().unread, 0);
        // The pending echo is dropped once the server acknowledged the send.
        assert!(session.store().conversation(GAMMA).unwrap().messages.is_empty());
    }

    #[test]
    fn failed_rpc_rolls_the_store_back() {
        let mut store = SocialStore::default();
        store
            .apply(SocialEvent::FriendOnline {
                uuid: ALPHA.to_string(),
                name: "Alpha".to_string(),
                status: Presence::Online,
                at: 1,
            })
            .unwrap();
        let (mut session, mock, _dir) = session_with_store("rollback", store);
        connect(&mut session);
        mock.fail_next(WsError::Closed);

        assert!(session.remove_friend(alpha()).is_err());

        assert!(session.store().friend(ALPHA).is_some());
        assert!(mock.sent().is_empty());
    }

    #[test]
    fn rejected_status_rolls_the_store_back() {
        let mut store = SocialStore::default();
        store
            .apply(SocialEvent::RequestReceived {
                uuid: ALPHA.to_string(),
                name: "Alpha".to_string(),
                at: 1,
            })
            .unwrap();
        let (mut session, mock, _dir) = session_with_store("rejected", store);
        connect(&mut session);
        mock.on_request(
            FRIEND_SERVICE.name,
            "AcceptFriendRequest",
            AcceptFriendRequestResponse {
                status: AcceptFriendRequestResponse::STATUS_FRIEND_REQUEST_NOT_FOUND,
                offline_friend: None,
            }
            .encode(),
        );

        let error = session.accept_request(alpha()).unwrap_err();
        assert!(matches!(error, SessionError::Rejected { .. }));
        assert!(session.store().request(ALPHA, RequestDirection::Incoming).is_some());
        assert!(session.store().friend(ALPHA).is_none());
    }

    #[test]
    fn privacy_change_sends_only_the_changed_rpcs() {
        let (mut session, mock, _dir) = session("privacy");
        connect(&mut session);
        mock.on_request(FRIEND_SERVICE.name, "SetLastSeenVisibility", Vec::new());

        let mut privacy = session.store().settings.privacy.clone();
        privacy.last_seen_visibility = "noone".to_string();
        session.set_privacy(&privacy).unwrap();

        let sent = mock.sent();
        assert_eq!(sent.len(), 1);
        assert_eq!(sent[0].method, "SetLastSeenVisibility");
        assert_eq!(
            SetLastSeenVisibilityRequest::decode(&sent[0].input).unwrap().visibility,
            LastSeenVisibility::Noone
        );
        assert_eq!(
            session.store().settings.privacy.last_seen_visibility,
            "noone"
        );

        // An unknown visibility is refused and the store keeps the old value.
        let mut bad = privacy.clone();
        bad.last_seen_visibility = "sometimes".to_string();
        assert!(matches!(
            session.set_privacy(&bad),
            Err(SessionError::InvalidPrivacy { .. })
        ));
        assert_eq!(
            session.store().settings.privacy.last_seen_visibility,
            "noone"
        );
    }

    #[test]
    fn muting_is_local_and_persisted() {
        let (mut session, mock, dir) =
            session_with_store("mute", store_with_conversation(GAMMA));
        connect(&mut session);

        session.mute_conversation(gamma(), true).unwrap();

        assert!(mock.sent().is_empty());
        assert!(session.store().conversation(GAMMA).unwrap().muted);
        let stored = SocialStore::load(&dir.store_path()).unwrap();
        assert!(stored.conversation(GAMMA).unwrap().muted);

        // Unmuting an existing conversation is a second write, muting twice is not.
        session.mute_conversation(gamma(), true).unwrap();
        assert_eq!(session.saves(), 1);
        session.mute_conversation(gamma(), false).unwrap();
        assert!(!session.store().conversation(GAMMA).unwrap().muted);
        assert_eq!(session.saves(), 2);

        assert!(matches!(
            session.mute_conversation(delta(), true),
            Err(SessionError::UnknownConversation(_))
        ));
    }

    #[test]
    fn login_merge_keeps_local_fields_and_takes_server_presence() {
        let mut store = SocialStore::default();
        store
            .apply(SocialEvent::FriendOnline {
                uuid: ALPHA.to_string(),
                name: "Alpha".to_string(),
                status: Presence::Online,
                at: 10,
            })
            .unwrap();
        store.set_note(ALPHA, "keep me");
        store.set_favourite(ALPHA, true);
        store
            .apply(SocialEvent::FriendOffline { uuid: BETA.to_string(), last_seen: 5 })
            .unwrap();
        store
            .apply(SocialEvent::FriendOnline {
                uuid: GAMMA.to_string(),
                name: "Gamma".to_string(),
                status: Presence::Online,
                at: 1,
            })
            .unwrap();
        store
            .apply(SocialEvent::ConversationAdded {
                id: DELTA.to_string(),
                participants: vec![ALPHA.to_string()],
            })
            .unwrap();
        store
            .apply(SocialEvent::MessageReceived {
                conversation: DELTA.to_string(),
                message: StoredMessage::new("m1", ALPHA, "old"),
            })
            .unwrap();
        store.set_muted(DELTA, true);
        store.mark_read(DELTA);

        let (mut session, _mock, _dir) = session_with_store("merge", store);
        let friend_login = FriendLogin {
            current_status: FriendStatus::Online,
            online_friends: vec![
                OnlineFriend {
                    player: PlayerRef::new(alpha(), "Alpha"),
                    status: FriendStatus::Away,
                    ..Default::default()
                },
                OnlineFriend {
                    player: PlayerRef::new(beta(), "Beta"),
                    status: FriendStatus::Online,
                    ..Default::default()
                },
            ],
            allow_friend_requests: false,
            ..Default::default()
        };
        let conversation_login = ConversationLogin {
            conversations: vec![ConversationStub {
                conversation_reference: Some(ConversationReference::conversation(delta())),
                user_state: Some(UserConversationState { unread_count: 2, ..Default::default() }),
            }],
            ..Default::default()
        };

        let report = session.apply_login(&friend_login, &conversation_login).unwrap();

        let alpha = session.store().friend(ALPHA).unwrap();
        assert_eq!(alpha.status, Presence::Away, "server wins presence");
        assert_eq!(alpha.last_seen, 10, "a timeless online entry keeps last seen");
        assert_eq!(alpha.note, "keep me", "local note survives");
        assert!(alpha.favourite, "local favourite survives");
        assert_eq!(session.store().friend(BETA).unwrap().status, Presence::Online);
        assert_eq!(session.store().friend(BETA).unwrap().last_seen, 5);

        assert!(session.store().friend(GAMMA).is_none(), "server wins membership");
        assert_eq!(report.friends_removed, 1);
        assert_eq!(report.friends_updated, 2);

        let delta = session.store().conversation(DELTA).unwrap();
        assert_eq!(delta.unread, 2, "server wins unread");
        assert!(delta.muted, "local mute survives");
        assert_eq!(delta.messages.len(), 1, "local history survives");
        assert_eq!(report.conversations_updated, 1);

        assert!(!session.store().settings.privacy.allow_friend_requests);
    }

    #[test]
    fn rich_close_marks_the_session_for_resync_and_reconnect_resyncs() {
        let (mut session, mock, _dir) = session("reconnect");
        connect(&mut session);
        mock.push(
            "com.lunarclient.websocket.session.v1.WebSocketRichClosePush",
            &RichClose {
                delay: ReconnectDelay::Immediate,
                authenticator_jwt: String::new(),
            }
            .encode(),
        )
        .unwrap();

        let error = session.poll(Duration::from_millis(1)).unwrap_err();
        assert!(matches!(error, SessionError::Social(SocialError::ConnectionClosed)));
        assert!(session.needs_resync());
        assert!(session.rich_close().is_some());

        mock.on_request(
            FRIEND_SERVICE.name,
            "Login",
            FriendLogin {
                online_friends: vec![OnlineFriend {
                    player: PlayerRef::new(alpha(), "Alpha"),
                    status: FriendStatus::Online,
                    ..Default::default()
                }],
                ..Default::default()
            }
            .encode(),
        );
        mock.on_request(
            CONVERSATION_SERVICE.name,
            "Login",
            ConversationLogin::default().encode(),
        );

        let report = session.reconnect().unwrap();
        assert_eq!(report.friends_added, 1);
        assert!(!session.needs_resync());
        assert!(session.store().friend(ALPHA).is_some());
        let methods: Vec<String> = mock.sent().iter().map(|request| request.method.clone()).collect();
        assert_eq!(methods, vec!["Login".to_string(), "Login".to_string()]);
    }

    #[test]
    fn caps_refuse_before_sending() {
        let mut store = store_with_conversation(GAMMA);
        for index in 0..crate::social_store::MAX_MESSAGES_PER_CONVERSATION {
            store
                .apply(SocialEvent::MessageReceived {
                    conversation: GAMMA.to_string(),
                    message: StoredMessage::new(format!("m{index}"), ALPHA, "x"),
                })
                .unwrap();
        }
        let (mut session, mock, _dir) = session_with_store("caps", store);
        connect(&mut session);

        let error = session.send_message(gamma(), "overflow").unwrap_err();
        assert!(matches!(
            error,
            SessionError::Store(SocialStoreError::LimitExceeded {
                collection: "conversation messages",
                ..
            })
        ));
        assert!(mock.sent().is_empty());
    }

    #[test]
    fn malformed_frames_fail_closed_without_touching_the_store() {
        let (mut session, mock, _dir) = session("malformed");
        connect(&mut session);

        mock.push_raw(WsMessage::Binary(vec![0xff, 0xff])).unwrap();
        assert!(session.poll(Duration::from_millis(1)).is_err());
        assert!(session.store().friends.is_empty());

        mock.push("lunarclient.websocket.friend.v1.FriendStatusPush", &[0x0a, 0x7f])
            .unwrap();
        assert!(session.poll(Duration::from_millis(1)).is_err());
        assert!(session.store().friends.is_empty());
    }

    #[test]
    fn history_delete_and_message_remove_map_into_the_store() {
        let (mut session, mock, _dir) =
            session_with_store("history", store_with_conversation(GAMMA));
        connect(&mut session);
        session.set_debounce(Duration::ZERO);

        push_message(&mock, gamma(), conversation_message(delta(), alpha(), "one"));
        session.poll(Duration::from_millis(1)).unwrap().unwrap();
        assert_eq!(session.store().conversation(GAMMA).unwrap().messages.len(), 1);

        mock.push(
            "lunarclient.websocket.conversation.v1.ConversationRemoveMessagePush",
            &crate::lunar_net::social::conversation::ConversationRemoveMessagePush {
                conversation_reference: Some(ConversationReference::conversation(gamma())),
                id: Some(delta()),
            }
            .encode(),
        )
        .unwrap();
        session.poll(Duration::from_millis(1)).unwrap().unwrap();
        assert!(session.store().conversation(GAMMA).unwrap().messages.is_empty());

        push_message(&mock, gamma(), conversation_message(alpha(), beta(), "two"));
        session.poll(Duration::from_millis(1)).unwrap().unwrap();
        mock.push(
            "lunarclient.websocket.conversation.v1.ConversationMessageHistoryDeletedPush",
            &crate::lunar_net::social::conversation::ConversationMessageHistoryDeletedPush {
                conversation_reference: Some(ConversationReference::conversation(gamma())),
                sender_uuid: None,
            }
            .encode(),
        )
        .unwrap();
        session.poll(Duration::from_millis(1)).unwrap().unwrap();
        assert!(session.store().conversation(GAMMA).unwrap().messages.is_empty());
    }

    #[test]
    fn refresh_push_sets_the_pull_flag() {
        let (mut session, mock, _dir) = session("refresh");
        connect(&mut session);
        mock.push("lunarclient.websocket.conversation.v1.RefreshConversationsPush", &[])
            .unwrap();
        session.poll(Duration::from_millis(1)).unwrap().unwrap();
        assert!(session.take_refresh());
        assert!(!session.take_refresh());
    }
}
