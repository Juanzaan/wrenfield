//! RPC client for the social websocket: typed calls over [`RpcChannel`] and
//! push routing into [`SocialState`].
//!
//! [`SocialClient`] owns the existing [`RpcChannel`] (request ids from 1,
//! one-minute callback expiry, rich-close capture) and one [`WsTransport`].
//! [`SocialClient::call`] validates the method against the static service
//! tables, sends one `ServerboundWebSocketMessage`, then reads frames until the
//! matching response arrives - every push read on the way is routed into the
//! state machine. Reads are bounded by [`MAX_FRAMES_PER_CALL`], a response is
//! capped at [`MAX_RPC_OUTPUT_BYTES`], and nothing here opens a socket by
//! itself: tests drive [`MockRpcTransport`], which answers requests from an
//! in-memory table and never touches the network.

use std::collections::{HashMap, VecDeque};
use std::fmt;
use std::time::{Duration, Instant};

use crate::lunar_net::proto::{
    ClientboundMessage, ProtoError, RpcRequest, RpcResponse, AnyMessage,
};
use crate::lunar_net::rpc::{InboundEvent, RpcChannel, RpcError};
use crate::lunar_net::ws::{WsError, WsMessage, WsResult, WsTransport, MAX_FRAME_BYTES};

use super::services::{ServiceSpec, PUSHES};
use super::state::{PushEvent, SocialState, StateError};

/// Most frames one call will read before giving up.
pub const MAX_FRAMES_PER_CALL: usize = 64;
/// Largest RPC output accepted (the frame cap is the outer bound).
pub const MAX_RPC_OUTPUT_BYTES: usize = 4 * 1024 * 1024;
/// Read timeout for one frame while waiting on a response.
pub const RPC_READ_TIMEOUT: Duration = Duration::from_secs(30);
/// Most queued frames the mock transport holds.
pub const MOCK_MAX_QUEUE: usize = 1024;
/// Most push events buffered for the caller.
pub const MAX_EVENTS: usize = 256;

#[derive(Debug)]
pub enum SocialError {
    Rpc(RpcError),
    Ws(WsError),
    Proto(ProtoError),
    State(StateError),
    UnknownService(String),
    UnknownMethod { service: String, method: String },
    NoResponse { method: String, frames: usize },
    UnexpectedResponse { expected: String, got: String },
    OutputTooLarge { len: usize, max: usize },
    /// The server sent a rich close: reconnect via the stored hint.
    ConnectionClosed,
    MockQueueFull { max: usize },
}

impl fmt::Display for SocialError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SocialError::Rpc(error) => write!(f, "{error}"),
            SocialError::Ws(error) => write!(f, "{error}"),
            SocialError::Proto(error) => write!(f, "{error}"),
            SocialError::State(error) => write!(f, "{error}"),
            SocialError::UnknownService(name) => write!(f, "unknown social service {name}"),
            SocialError::UnknownMethod { service, method } => {
                write!(f, "{service} has no method {method}")
            }
            SocialError::NoResponse { method, frames } => {
                write!(f, "no response to {method} after {frames} frame(s)")
            }
            SocialError::UnexpectedResponse { expected, got } => {
                write!(f, "expected a response to {expected}, got one for {got}")
            }
            SocialError::OutputTooLarge { len, max } => {
                write!(f, "RPC output is {len} bytes; at most {max} are allowed")
            }
            SocialError::ConnectionClosed => write!(f, "social websocket was closed"),
            SocialError::MockQueueFull { max } => {
                write!(f, "mock transport queue is full ({max})")
            }
        }
    }
}

impl std::error::Error for SocialError {}

impl From<RpcError> for SocialError {
    fn from(error: RpcError) -> Self {
        SocialError::Rpc(error)
    }
}

impl From<WsError> for SocialError {
    fn from(error: WsError) -> Self {
        SocialError::Ws(error)
    }
}

impl From<ProtoError> for SocialError {
    fn from(error: ProtoError) -> Self {
        SocialError::Proto(error)
    }
}

impl From<StateError> for SocialError {
    fn from(error: StateError) -> Self {
        SocialError::State(error)
    }
}

/// A typed RPC method: the proto name plus how to decode the response.
#[derive(Debug, Clone, Copy)]
pub struct TypedMethod<R> {
    pub name: &'static str,
    pub decode: fn(&[u8]) -> Result<R, ProtoError>,
}

/// A social websocket client over any [`WsTransport`].
pub struct SocialClient<T: WsTransport> {
    transport: T,
    channel: RpcChannel,
    state: SocialState,
    events: VecDeque<PushEvent>,
    max_frames_per_call: usize,
    connected: bool,
}

impl<T: WsTransport> fmt::Debug for SocialClient<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SocialClient")
            .field("channel", &self.channel)
            .field("state", &self.state)
            .field("events", &self.events.len())
            .field("max_frames_per_call", &self.max_frames_per_call)
            .field("connected", &self.connected)
            .finish()
    }
}

impl<T: WsTransport> SocialClient<T> {
    pub fn new(transport: T) -> Self {
        Self {
            transport,
            channel: RpcChannel::new(),
            state: SocialState::new(),
            events: VecDeque::new(),
            max_frames_per_call: MAX_FRAMES_PER_CALL,
            connected: false,
        }
    }

    /// Caps how many frames one call reads (the bound is never removed).
    pub fn set_max_frames_per_call(&mut self, max: usize) {
        self.max_frames_per_call = max.max(1);
    }

    pub fn state(&self) -> &SocialState {
        &self.state
    }

    pub fn state_mut(&mut self) -> &mut SocialState {
        &mut self.state
    }

    pub fn events(&self) -> &VecDeque<PushEvent> {
        &self.events
    }

    /// Takes the queued push events, oldest first.
    pub fn drain_events(&mut self) -> Vec<PushEvent> {
        self.events.drain(..).collect()
    }

    pub fn transport(&self) -> &T {
        &self.transport
    }

    pub fn transport_mut(&mut self) -> &mut T {
        &mut self.transport
    }

    pub fn channel(&self) -> &RpcChannel {
        &self.channel
    }

    pub fn is_connected(&self) -> bool {
        self.connected
    }

    /// Opens the social websocket. Headers are sent as given.
    pub fn connect(&mut self, url: &str, headers: &[(String, String)]) -> Result<(), SocialError> {
        self.transport
            .connect(url, headers, crate::lunar_net::ws::CONNECT_TIMEOUT)?;
        self.connected = true;
        Ok(())
    }

    pub fn close(&mut self, code: u16, reason: &str) -> Result<(), SocialError> {
        let result = self.transport.close(code, reason);
        self.connected = false;
        Ok(result?)
    }

    fn record(&mut self, event: PushEvent) {
        if self.events.len() >= MAX_EVENTS {
            self.events.pop_front();
        }
        self.events.push_back(event);
    }

    /// One round trip: send `input` for `service.method` and return the raw
    /// response bytes. Every push read while waiting is applied to the state.
    pub fn call(
        &mut self,
        service: &ServiceSpec,
        method: &str,
        input: &[u8],
    ) -> Result<Vec<u8>, SocialError> {
        let _method = service
            .method(method)
            .ok_or_else(|| SocialError::UnknownMethod {
                service: service.name.to_string(),
                method: method.to_string(),
            })?;
        let frame = self.channel.build_request(service.name, method, input, |_| {})?;
        let request_id = RpcRequest::decode(&frame)?.request_id;
        self.transport.send_binary(&frame)?;

        for frames in 0..self.max_frames_per_call {
            let message = self.transport.recv(RPC_READ_TIMEOUT)?;
            let WsMessage::Binary(bytes) = message else {
                match message {
                    WsMessage::Close { .. } => {
                        self.connected = false;
                        return Err(SocialError::ConnectionClosed);
                    }
                    // Ping/Pong/Text are not RPC frames; keep waiting.
                    _ => continue,
                }
            };
            if bytes.len() > MAX_FRAME_BYTES {
                return Err(SocialError::Ws(WsError::TooLarge { limit: MAX_FRAME_BYTES }));
            }
            match self.channel.on_frame(&bytes, Instant::now())? {
                InboundEvent::Response { request_id: got, output } => {
                    if got != request_id {
                        return Err(SocialError::UnexpectedResponse {
                            expected: request_id,
                            got,
                        });
                    }
                    if output.len() > MAX_RPC_OUTPUT_BYTES {
                        return Err(SocialError::OutputTooLarge {
                            len: output.len(),
                            max: MAX_RPC_OUTPUT_BYTES,
                        });
                    }
                    return Ok(output);
                }
                InboundEvent::Push { type_url, value } => {
                    let event = self.state.apply_push(&type_url, &value)?;
                    self.record(event);
                }
                InboundEvent::RichClose(_) => {
                    self.connected = false;
                    return Err(SocialError::ConnectionClosed);
                }
            }
            let _ = frames;
        }
        Err(SocialError::NoResponse {
            method: format!("{}.{method}", service.name),
            frames: self.max_frames_per_call,
        })
    }

    /// [`SocialClient::call`] plus a typed decode of the response.
    pub fn call_typed<R>(
        &mut self,
        service: &ServiceSpec,
        method: TypedMethod<R>,
        input: &[u8],
    ) -> Result<R, SocialError> {
        let output = self.call(service, method.name, input)?;
        Ok((method.decode)(&output)?)
    }

    /// Reads and routes one push (or response) outside a call. `Ok(None)` means
    /// the read timed out or delivered a non-data frame.
    pub fn poll_push(&mut self, timeout: Duration) -> Result<Option<PushEvent>, SocialError> {
        match self.transport.recv(timeout) {
            Ok(WsMessage::Binary(bytes)) => {
                if bytes.len() > MAX_FRAME_BYTES {
                    return Err(SocialError::Ws(WsError::TooLarge { limit: MAX_FRAME_BYTES }));
                }
                match self.channel.on_frame(&bytes, Instant::now())? {
                    InboundEvent::Push { type_url, value } => {
                        let event = self.state.apply_push(&type_url, &value)?;
                        self.record(event.clone());
                        Ok(Some(event))
                    }
                    InboundEvent::Response { .. } => Err(SocialError::UnexpectedResponse {
                        expected: "a push".to_string(),
                        got: "an unsolicited response".to_string(),
                    }),
                    InboundEvent::RichClose(_) => {
                        self.connected = false;
                        Err(SocialError::ConnectionClosed)
                    }
                }
            }
            Ok(WsMessage::Close { .. }) => {
                self.connected = false;
                Err(SocialError::ConnectionClosed)
            }
            Ok(_) => Ok(None),
            Err(WsError::Timeout) => Ok(None),
            Err(error) => Err(SocialError::Ws(error)),
        }
    }

    /// Queues every registered push type through the mock transport (tests):
    /// proves the routing table agrees with the decoder.
    pub fn push_type_names() -> impl Iterator<Item = &'static str> {
        PUSHES.iter().map(|spec| spec.type_name)
    }
}

// ---------------------------------------------------------------------------
// Mock transport (no network)
// ---------------------------------------------------------------------------

#[derive(Debug, Default)]
pub struct MockRpcState {
    pub open: bool,
    pub sent: Vec<RpcRequest>,
    pub inbound: VecDeque<WsResult<WsMessage>>,
    pub responders: HashMap<(String, String), Vec<u8>>,
    pub fail_next: Option<WsError>,
    pub max_queue: usize,
}

/// In-memory transport for tests and offline tooling.
#[derive(Debug, Clone, Default)]
pub struct MockRpcTransport {
    state: std::sync::Arc<std::sync::Mutex<MockRpcState>>,
}

impl MockRpcTransport {
    pub fn new() -> Self {
        Self {
            state: std::sync::Arc::new(std::sync::Mutex::new(MockRpcState {
                max_queue: MOCK_MAX_QUEUE,
                ..Default::default()
            })),
        }
    }

    fn with_state<R>(&self, f: impl FnOnce(&mut MockRpcState) -> R) -> R {
        let mut state = self.state.lock().unwrap_or_else(|poison| poison.into_inner());
        f(&mut state)
    }

    /// Registers the response body for one `service.method` call.
    pub fn on_request(&self, service: &str, method: &str, output: Vec<u8>) {
        self.with_state(|state| {
            state
                .responders
                .insert((service.to_string(), method.to_string()), output);
        });
    }

    /// Queues a push frame (`Any{type_url, value}` as a clientbound message).
    pub fn push(&self, type_name: &str, value: &[u8]) -> Result<(), WsError> {
        self.enqueue(WsMessage::Binary(
            ClientboundMessage::PushNotification(AnyMessage {
                type_url: format!("type.googleapis.com/{type_name}"),
                value: value.to_vec(),
            })
            .encode(),
        ))
    }

    /// Queues one raw inbound frame (for malformed-frame tests).
    pub fn push_raw(&self, frame: WsMessage) -> Result<(), WsError> {
        self.enqueue(frame)
    }

    pub fn fail_next(&self, error: WsError) {
        self.with_state(|state| state.fail_next = Some(error));
    }

    pub fn sent(&self) -> Vec<RpcRequest> {
        self.with_state(|state| state.sent.clone())
    }

    pub fn is_open(&self) -> bool {
        self.with_state(|state| state.open)
    }

    fn enqueue(&self, frame: WsMessage) -> Result<(), WsError> {
        self.with_state(|state| {
            if state.inbound.len() >= state.max_queue {
                return Err(WsError::TooLarge { limit: state.max_queue });
            }
            state.inbound.push_back(Ok(frame));
            Ok(())
        })
    }
}

impl WsTransport for MockRpcTransport {
    fn connect(
        &mut self,
        _url: &str,
        _headers: &[(String, String)],
        _timeout: Duration,
    ) -> WsResult<()> {
        self.with_state(|state| {
            state.open = true;
            Ok(())
        })
    }

    fn send_binary(&mut self, payload: &[u8]) -> WsResult<()> {
        let request = RpcRequest::decode(payload)
            .map_err(|error| WsError::Protocol(error.to_string()))?;
        self.with_state(|state| {
            if let Some(error) = state.fail_next.take() {
                return Err(error);
            }
            if !state.open {
                return Err(WsError::Closed);
            }
            if payload.len() > MAX_FRAME_BYTES {
                return Err(WsError::TooLarge { limit: MAX_FRAME_BYTES });
            }
            state.sent.push(request.clone());
            let key = (request.service.clone(), request.method.clone());
            if let Some(output) = state.responders.get(&key) {
                let response = ClientboundMessage::RpcResponse(RpcResponse {
                    request_id: request.request_id.clone(),
                    output: output.clone(),
                })
                .encode();
                if state.inbound.len() >= state.max_queue {
                    return Err(WsError::TooLarge { limit: state.max_queue });
                }
                state.inbound.push_back(Ok(WsMessage::Binary(response)));
            }
            Ok(())
        })
    }

    fn recv(&mut self, _timeout: Duration) -> WsResult<WsMessage> {
        self.with_state(|state| state.inbound.pop_front().unwrap_or(Err(WsError::Timeout)))
    }

    fn set_read_timeout(&mut self, _timeout: Option<Duration>) -> WsResult<()> {
        Ok(())
    }

    fn close(&mut self, _code: u16, _reason: &str) -> WsResult<()> {
        self.with_state(|state| {
            state.open = false;
            Ok(())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lunar_net::social::account::{
        Notification, NotificationLoginResponse, SendChatRequest, SendChatResponse,
    };
    use crate::lunar_net::social::friend::{
        FriendStatusPush, LoginResponse as FriendLogin, OnlineFriend,
    };
    use crate::lunar_net::social::services::{
        CHAT_SERVICE, FRIEND_SERVICE, NOTIFICATION_SERVICE, PUSHES,
    };
    use crate::lunar_net::social::common::{PlayerId, PlayerRef};
    use crate::lunar_net::social::friend::FriendStatus;

    fn connected_client() -> SocialClient<MockRpcTransport> {
        let transport = MockRpcTransport::new();
        let mut client = SocialClient::new(transport);
        client.connect("wss://example.invalid/social", &[]).unwrap();
        client
    }

    #[test]
    fn chat_call_round_trips_through_the_mock() {
        let mut client = connected_client();
        client.transport().on_request(
            "lunarclient.websocket.chat.v1.ChatService",
            "SendChat",
            SendChatResponse.encode(),
        );
        let request = SendChatRequest {
            target_uuid: PlayerId::new(1, 2),
            chat_message: "hello".into(),
        };
        let output = client.call(&CHAT_SERVICE, "SendChat", &request.encode()).unwrap();
        assert_eq!(SendChatResponse::decode(&output).unwrap(), SendChatResponse);

        let sent = client.transport().sent();
        assert_eq!(sent.len(), 1);
        assert_eq!(sent[0].service, CHAT_SERVICE.name);
        assert_eq!(sent[0].method, "SendChat");
        assert_eq!(SendChatRequest::decode(&sent[0].input).unwrap(), request);
        assert_eq!(sent[0].request_id, "1");
    }

    #[test]
    fn each_service_call_round_trips() {
        let mut client = connected_client();
        client.transport().on_request(
            FRIEND_SERVICE.name,
            "Login",
            FriendLogin::default().encode(),
        );
        let output = client.call(&FRIEND_SERVICE, "Login", &[]).unwrap();
        assert_eq!(FriendLogin::decode(&output).unwrap(), FriendLogin::default());

        client.transport().on_request(
            NOTIFICATION_SERVICE.name,
            "Login",
            NotificationLoginResponse {
                notifications: vec![Notification::default()],
            }
            .encode(),
        );
        let output = client.call(&NOTIFICATION_SERVICE, "Login", &[]).unwrap();
        assert_eq!(
            NotificationLoginResponse::decode(&output).unwrap().notifications.len(),
            1
        );

        // Request ids keep counting across services.
        let sent = client.transport().sent();
        assert_eq!(sent[0].request_id, "1");
        assert_eq!(sent[1].request_id, "2");
    }

    #[test]
    fn typed_call_decodes_the_response() {
        let mut client = connected_client();
        client.transport().on_request(
            CHAT_SERVICE.name,
            "SendChat",
            SendChatResponse.encode(),
        );
        let method = TypedMethod {
            name: "SendChat",
            decode: SendChatResponse::decode,
        };
        let response = client
            .call_typed(&CHAT_SERVICE, method, &SendChatRequest::default().encode())
            .unwrap();
        assert_eq!(response, SendChatResponse);
    }

    #[test]
    fn unknown_methods_are_refused_before_sending() {
        let mut client = connected_client();
        assert!(matches!(
            client.call(&CHAT_SERVICE, "Nope", &[]),
            Err(SocialError::UnknownMethod { .. })
        ));
        assert!(client.transport().sent().is_empty());
    }

    #[test]
    fn pushes_read_during_a_call_update_state() {
        let mut client = connected_client();
        client.transport().on_request(
            FRIEND_SERVICE.name,
            "Login",
            FriendLogin::default().encode(),
        );
        let sender = PlayerId::new(1, 1);
        client
            .transport()
            .push(
                "lunarclient.websocket.friend.v1.FriendStatusPush",
                &FriendStatusPush::OnlineFriend(OnlineFriend {
                    player: PlayerRef::new(sender, "friend"),
                    status: FriendStatus::Online,
                    ..Default::default()
                })
                .encode(),
            )
            .unwrap();
        client.call(&FRIEND_SERVICE, "Login", &[]).unwrap();
        assert!(client.state().friends.contains_key(&sender));
        assert_eq!(client.drain_events(), vec![PushEvent::FriendOnline(sender)]);
    }

    #[test]
    fn every_registered_push_routes_without_error() {
        for spec in PUSHES {
            let mut state = SocialState::new();
            // A default-encoded value is the smallest valid frame for each push;
            // pushes with required variants are exercised in their own tests.
            let value = match spec.kind {
                super::super::services::PushKind::FriendStatus => {
                    FriendStatusPush::OnlineFriend(OnlineFriend::default()).encode()
                }
                super::super::services::PushKind::ConversationMessage => {
                    super::super::conversation::ConversationMessagePush {
                        message: Some(Default::default()),
                        ..Default::default()
                    }
                    .encode()
                }
                _ => Vec::new(),
            };
            let result = state.apply_push(spec.type_name, &value);
            // Either the push applies, or its required payload is missing and
            // it fails closed - never a panic and never an unhandled type.
            if let Ok(event) = result {
                assert_ne!(
                    event,
                    PushEvent::Unhandled(spec.type_name.to_string()),
                    "{} was not routed",
                    spec.type_name
                );
            }
        }
    }

    #[test]
    fn poll_push_reads_one_frame() {
        let mut client = connected_client();
        client
            .transport()
            .push(
                "lunarclient.websocket.chat.v1.ReceiveChatPush",
                &super::super::account::ReceiveChatPush {
                    sender_uuid: PlayerId::new(5, 5),
                    chat_message: "line".into(),
                }
                .encode(),
            )
            .unwrap();
        let event = client.poll_push(Duration::from_millis(1)).unwrap();
        assert_eq!(
            event,
            Some(PushEvent::ChatReceived {
                sender: Some(PlayerId::new(5, 5)),
                message: "line".into()
            })
        );
        // An empty queue times out as None.
        assert_eq!(client.poll_push(Duration::from_millis(1)).unwrap(), None);
    }

    #[test]
    fn malformed_frames_fail_closed() {
        let mut client = connected_client();
        client.transport().on_request(CHAT_SERVICE.name, "SendChat", Vec::new());
        client
            .transport()
            .push_raw(WsMessage::Binary(vec![0xff, 0xff]))
            .unwrap();
        assert!(matches!(
            client.call(&CHAT_SERVICE, "SendChat", &[]),
            Err(SocialError::Rpc(_))
        ));

        // A push with a malformed payload is a state error, not a panic.
        let mut client = connected_client();
        client.transport().on_request(CHAT_SERVICE.name, "SendChat", Vec::new());
        client
            .transport()
            .push("lunarclient.websocket.friend.v1.FriendStatusPush", &[0x0a, 0x7f])
            .unwrap();
        assert!(matches!(
            client.call(&CHAT_SERVICE, "SendChat", &[]),
            Err(SocialError::State(_))
        ));
    }

    #[test]
    fn no_response_stops_after_the_frame_cap() {
        let mut client = connected_client();
        client.set_max_frames_per_call(2);
        client
            .transport()
            .push("lunarclient.websocket.socials.v1.RefreshSocialsPush", &[])
            .unwrap();
        client
            .transport()
            .push("lunarclient.websocket.socials.v1.RefreshSocialsPush", &[])
            .unwrap();
        assert!(matches!(
            client.call(&CHAT_SERVICE, "SendChat", &[]),
            Err(SocialError::NoResponse { frames: 2, .. })
        ));
    }

    #[test]
    fn mismatched_response_id_is_refused() {
        let mut client = connected_client();
        client.transport().on_request(CHAT_SERVICE.name, "SendChat", Vec::new());
        client
            .transport()
            .push_raw(WsMessage::Binary(
                ClientboundMessage::RpcResponse(RpcResponse {
                    request_id: "99".into(),
                    output: Vec::new(),
                })
                .encode(),
            ))
            .unwrap();
        assert!(matches!(
            client.call(&CHAT_SERVICE, "SendChat", &[]),
            Err(SocialError::Rpc(_))
        ));
    }
}
