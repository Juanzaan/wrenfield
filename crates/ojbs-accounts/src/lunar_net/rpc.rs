//! RPC channel for the asset socket.
//!
//! Every request is a [`RpcRequest`](crate::lunar_net::proto::RpcRequest)
//! `{request_id, service, method, input}` with a string id counted from 1.
//! Responses match on that id; pending callbacks expire after one minute
//! (`RpcChannel::expire`), mirroring the Guava cache in the client:
//! `"Timeout waiting for response to <service.method>"`.
//!
//! Pushes arrive as `google.protobuf.Any`. `WebSocketRichClosePush` is stored on
//! the channel (reconnect delay + optional reconnect JWT); everything else is
//! returned to the caller for handler dispatch. Malformed frames are errors, never
//! panics.

use std::collections::HashMap;
use std::fmt;
use std::time::{Duration, Instant};

use crate::lunar_net::proto::{
    AnyMessage, ClientboundMessage, ProtoError, RichClosePush, RpcRequest, RpcResponse,
    SessionIdentifyPush,
};

/// Lifetime of an unanswered RPC callback.
pub const RPC_CALLBACK_TTL: Duration = Duration::from_secs(60);
/// Most callbacks that may be pending at once.
pub const MAX_PENDING_CALLBACKS: usize = 256;
/// Largest RPC input accepted.
pub const MAX_RPC_INPUT_BYTES: usize = 4 * 1024 * 1024;

pub type RpcOutcome = Result<Vec<u8>, RpcError>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RpcError {
    Proto(ProtoError),
    Malformed(String),
    UnknownRequestId(String),
    CallbackTableFull { max: usize },
    Timeout { method: String },
    InputTooLarge { len: usize, max: usize },
    RequestIdExhausted,
}

impl fmt::Display for RpcError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RpcError::Proto(error) => write!(f, "RPC frame: {error}"),
            RpcError::Malformed(detail) => write!(f, "RPC frame is malformed: {detail}"),
            RpcError::UnknownRequestId(id) => {
                write!(f, "Failed to find associated request with ID {id}")
            }
            RpcError::CallbackTableFull { max } => {
                write!(f, "RPC callback table is full ({max} pending)")
            }
            RpcError::Timeout { method } => {
                write!(f, "Timeout waiting for response to {method}")
            }
            RpcError::InputTooLarge { len, max } => {
                write!(f, "RPC input is {len} bytes; at most {max} are allowed")
            }
            RpcError::RequestIdExhausted => write!(f, "RPC request id space is exhausted"),
        }
    }
}

impl std::error::Error for RpcError {}

impl From<ProtoError> for RpcError {
    fn from(error: ProtoError) -> Self {
        RpcError::Proto(error)
    }
}

/// Server-pinned reconnect behaviour from `WebSocketRichClosePush`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ReconnectDelay {
    #[default]
    Unspecified,
    Normal,
    Immediate,
}

impl ReconnectDelay {
    pub fn from_proto(value: u64) -> Self {
        match value {
            RichClosePush::DELAY_NORMAL => ReconnectDelay::Normal,
            RichClosePush::DELAY_IMMEDIATE => ReconnectDelay::Immediate,
            _ => ReconnectDelay::Unspecified,
        }
    }

    pub fn as_proto(self) -> u64 {
        match self {
            ReconnectDelay::Unspecified => RichClosePush::DELAY_UNSPECIFIED,
            ReconnectDelay::Normal => RichClosePush::DELAY_NORMAL,
            ReconnectDelay::Immediate => RichClosePush::DELAY_IMMEDIATE,
        }
    }
}

/// A decoded rich-close push: the server's reconnect hint and JWT.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RichClose {
    pub delay: ReconnectDelay,
    pub authenticator_jwt: String,
}

impl RichClose {
    pub fn from_push(push: &RichClosePush) -> Self {
        Self {
            delay: ReconnectDelay::from_proto(push.reconnect_delay),
            authenticator_jwt: push.reconnect_authenticator_jwt.clone(),
        }
    }

    pub fn encode(&self) -> Vec<u8> {
        RichClosePush {
            reconnect_delay: self.delay.as_proto(),
            reconnect_authenticator_jwt: self.authenticator_jwt.clone(),
            ..Default::default()
        }
        .encode()
    }

    pub fn decode(value: &[u8]) -> Result<Self, RpcError> {
        Ok(Self::from_push(&RichClosePush::decode(value)?))
    }
}

/// What one inbound frame turned into.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InboundEvent {
    Response { request_id: String, output: Vec<u8> },
    Push { type_url: String, value: Vec<u8> },
    RichClose(RichClose),
}

impl InboundEvent {
    /// When this push is a `SessionIdentifyPush`, decode it.
    pub fn session_identify(&self) -> Option<Result<SessionIdentifyPush, ProtoError>> {
        match self {
            InboundEvent::Push { type_url, value } if type_name_is(type_url, "SessionIdentifyPush") => {
                Some(SessionIdentifyPush::decode(value))
            }
            _ => None,
        }
    }
}

fn type_name_is(type_url: &str, name: &str) -> bool {
    let short = type_url.rsplit('/').next().unwrap_or(type_url);
    short == name || short.ends_with(&format!(".{name}"))
}

type Callback = Box<dyn FnOnce(RpcOutcome) + Send>;

struct Pending {
    method: String,
    created: Instant,
    callback: Callback,
}

/// Tracks in-flight requests and routes inbound frames.
pub struct RpcChannel {
    next_request_id: u64,
    pending: HashMap<String, Pending>,
    rich_close: Option<RichClose>,
    unknown_responses: u64,
    expired_callbacks: u64,
}

impl Default for RpcChannel {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Debug for RpcChannel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RpcChannel")
            .field("next_request_id", &self.next_request_id)
            .field("pending", &self.pending.len())
            .field("rich_close", &self.rich_close)
            .field("unknown_responses", &self.unknown_responses)
            .field("expired_callbacks", &self.expired_callbacks)
            .finish()
    }
}

impl RpcChannel {
    pub fn new() -> Self {
        Self {
            next_request_id: 1,
            pending: HashMap::new(),
            rich_close: None,
            unknown_responses: 0,
            expired_callbacks: 0,
        }
    }

    pub fn pending_len(&self) -> usize {
        self.pending.len()
    }

    pub fn unknown_responses(&self) -> u64 {
        self.unknown_responses
    }

    pub fn expired_callbacks(&self) -> u64 {
        self.expired_callbacks
    }

    pub fn rich_close(&self) -> Option<&RichClose> {
        self.rich_close.as_ref()
    }

    pub fn take_rich_close(&mut self) -> Option<RichClose> {
        self.rich_close.take()
    }

    /// Encodes the next request and registers its callback.
    pub fn build_request(
        &mut self,
        service: &str,
        method: &str,
        input: &[u8],
        callback: impl FnOnce(RpcOutcome) + Send + 'static,
    ) -> Result<Vec<u8>, RpcError> {
        self.build_request_at(Instant::now(), service, method, input, callback)
    }

    /// [`RpcChannel::build_request`] with an injected clock.
    pub fn build_request_at(
        &mut self,
        now: Instant,
        service: &str,
        method: &str,
        input: &[u8],
        callback: impl FnOnce(RpcOutcome) + Send + 'static,
    ) -> Result<Vec<u8>, RpcError> {
        if input.len() > MAX_RPC_INPUT_BYTES {
            return Err(RpcError::InputTooLarge { len: input.len(), max: MAX_RPC_INPUT_BYTES });
        }
        if self.pending.len() >= MAX_PENDING_CALLBACKS {
            return Err(RpcError::CallbackTableFull { max: MAX_PENDING_CALLBACKS });
        }
        let id = self.next_request_id;
        self.next_request_id = id.checked_add(1).ok_or(RpcError::RequestIdExhausted)?;
        let request_id = id.to_string();
        let frame = RpcRequest {
            request_id: request_id.clone(),
            service: service.to_string(),
            method: method.to_string(),
            input: input.to_vec(),
        }
        .encode();
        self.pending.insert(
            request_id,
            Pending {
                method: format!("{service}.{method}"),
                created: now,
                callback: Box::new(callback),
            },
        );
        Ok(frame)
    }

    /// Routes one inbound binary frame. The callback for a matching response is
    /// invoked exactly once.
    pub fn on_frame(&mut self, bytes: &[u8], now: Instant) -> Result<InboundEvent, RpcError> {
        let message = ClientboundMessage::decode(bytes)?;
        match message {
            ClientboundMessage::RpcResponse(response) => {
                self.dispatch_response(response, now)
            }
            ClientboundMessage::PushNotification(any) => self.dispatch_push(any),
        }
    }

    fn dispatch_response(
        &mut self,
        response: RpcResponse,
        _now: Instant,
    ) -> Result<InboundEvent, RpcError> {
        let Some(pending) = self.pending.remove(&response.request_id) else {
            self.unknown_responses = self.unknown_responses.saturating_add(1);
            return Err(RpcError::UnknownRequestId(response.request_id));
        };
        (pending.callback)(Ok(response.output.clone()));
        Ok(InboundEvent::Response {
            request_id: response.request_id,
            output: response.output,
        })
    }

    fn dispatch_push(&mut self, any: AnyMessage) -> Result<InboundEvent, RpcError> {
        let type_url = any.type_url.clone();
        if type_name_is(&type_url, "WebSocketRichClosePush") {
            let rich = RichClose::decode(&any.value)?;
            self.rich_close = Some(rich.clone());
            return Ok(InboundEvent::RichClose(rich));
        }
        Ok(InboundEvent::Push { type_url, value: any.value })
    }

    /// Fires every callback older than [`RPC_CALLBACK_TTL`] with a timeout and
    /// returns how many expired.
    pub fn expire(&mut self, now: Instant) -> usize {
        let expired: Vec<String> = self
            .pending
            .iter()
            .filter(|(_, pending)| now.saturating_duration_since(pending.created) >= RPC_CALLBACK_TTL)
            .map(|(id, _)| id.clone())
            .collect();
        for id in &expired {
            if let Some(pending) = self.pending.remove(id) {
                self.expired_callbacks = self.expired_callbacks.saturating_add(1);
                (pending.callback)(Err(RpcError::Timeout { method: pending.method }));
            }
        }
        expired.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lunar_net::proto::ProtoWriter;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{Arc, Mutex};

    fn response_frame(request_id: &str, output: &[u8]) -> Vec<u8> {
        ClientboundMessage::RpcResponse(RpcResponse {
            request_id: request_id.to_string(),
            output: output.to_vec(),
        })
        .encode()
    }

    fn push_frame(type_url: &str, value: &[u8]) -> Vec<u8> {
        ClientboundMessage::PushNotification(AnyMessage {
            type_url: type_url.to_string(),
            value: value.to_vec(),
        })
        .encode()
    }

    #[test]
    fn request_ids_start_at_one_and_increment() {
        let mut channel = RpcChannel::new();
        let now = Instant::now();
        let first = channel.build_request_at(now, "svc", "one", &[], |_| {}).unwrap();
        let second = channel.build_request_at(now, "svc", "two", &[], |_| {}).unwrap();
        assert_eq!(RpcRequest::decode(&first).unwrap().request_id, "1");
        assert_eq!(RpcRequest::decode(&second).unwrap().request_id, "2");
        assert_eq!(channel.pending_len(), 2);
    }

    #[test]
    fn response_invokes_the_callback_once() {
        let mut channel = RpcChannel::new();
        let now = Instant::now();
        let seen = Arc::new(Mutex::new(Vec::new()));
        let sink = seen.clone();
        let frame = channel
            .build_request_at(now, "heartbeat.v1.HeartbeatService", "gameHeartbeat", &[], move |outcome| {
                sink.lock().unwrap().push(outcome);
            })
            .unwrap();
        let id = RpcRequest::decode(&frame).unwrap().request_id;

        let event = channel.on_frame(&response_frame(&id, b"pong"), now).unwrap();
        assert_eq!(
            event,
            InboundEvent::Response { request_id: id.clone(), output: b"pong".to_vec() }
        );
        assert_eq!(channel.pending_len(), 0);
        assert_eq!(seen.lock().unwrap().len(), 1);
        assert_eq!(seen.lock().unwrap()[0], Ok(b"pong".to_vec()));

        // A duplicate response is unknown, not a second callback.
        assert_eq!(
            channel.on_frame(&response_frame(&id, b"again"), now),
            Err(RpcError::UnknownRequestId(id))
        );
        assert_eq!(seen.lock().unwrap().len(), 1);
        assert_eq!(channel.unknown_responses(), 1);
    }

    #[test]
    fn callbacks_expire_after_one_minute() {
        let mut channel = RpcChannel::new();
        let start = Instant::now();
        let timeouts = Arc::new(AtomicUsize::new(0));
        let counter = timeouts.clone();
        channel
            .build_request_at(start, "a.b", "c", &[], move |outcome| {
                if matches!(outcome, Err(RpcError::Timeout { .. })) {
                    counter.fetch_add(1, Ordering::SeqCst);
                }
            })
            .unwrap();

        assert_eq!(channel.expire(start + RPC_CALLBACK_TTL - Duration::from_millis(1)), 0);
        assert_eq!(timeouts.load(Ordering::SeqCst), 0);
        assert_eq!(channel.expire(start + RPC_CALLBACK_TTL), 1);
        assert_eq!(timeouts.load(Ordering::SeqCst), 1);
        assert_eq!(channel.pending_len(), 0);
        assert_eq!(channel.expired_callbacks(), 1);
        // Expiring again does nothing.
        assert_eq!(channel.expire(start + RPC_CALLBACK_TTL * 2), 0);
    }

    #[test]
    fn callback_table_is_bounded() {
        let mut channel = RpcChannel::new();
        let now = Instant::now();
        for _ in 0..MAX_PENDING_CALLBACKS {
            channel.build_request_at(now, "s", "m", &[], |_| {}).unwrap();
        }
        assert_eq!(
            channel.build_request_at(now, "s", "m", &[], |_| {}),
            Err(RpcError::CallbackTableFull { max: MAX_PENDING_CALLBACKS })
        );
        // Oversized input is refused before anything is registered.
        let mut channel = RpcChannel::new();
        assert!(matches!(
            channel.build_request_at(now, "s", "m", &vec![0u8; MAX_RPC_INPUT_BYTES + 1], |_| {}),
            Err(RpcError::InputTooLarge { .. })
        ));
    }

    #[test]
    fn rich_close_push_is_stored_and_returned() {
        let mut channel = RpcChannel::new();
        let rich = RichClose {
            delay: ReconnectDelay::Immediate,
            authenticator_jwt: "a.b.c".to_string(),
        };
        let frame = push_frame(
            "type.googleapis.com/com.lunarclient.websocket.session.v1.WebSocketRichClosePush",
            &rich.encode(),
        );
        assert_eq!(
            channel.on_frame(&frame, Instant::now()).unwrap(),
            InboundEvent::RichClose(rich.clone())
        );
        assert_eq!(channel.rich_close(), Some(&rich));
        assert_eq!(channel.take_rich_close(), Some(rich));
        assert_eq!(channel.rich_close(), None);
    }

    #[test]
    fn session_identify_push_decodes() {
        let mut channel = RpcChannel::new();
        let push = SessionIdentifyPush { session_id: "01234567-89ab-cdef-0123-456789abcdef".to_string() };
        let frame = push_frame(
            "type.googleapis.com/com.lunarclient.websocket.session.v1.SessionIdentifyPush",
            &push.encode(),
        );
        let event = channel.on_frame(&frame, Instant::now()).unwrap();
        assert_eq!(event.session_identify().unwrap().unwrap(), push);
        // Another push type does not decode as a session identify.
        let frame = push_frame("type.googleapis.com/pkg.OtherPush", &[1, 2]);
        let event = channel.on_frame(&frame, Instant::now()).unwrap();
        assert!(event.session_identify().is_none());
    }

    #[test]
    fn malformed_frames_are_errors_not_panics() {
        let mut channel = RpcChannel::new();
        let now = Instant::now();
        for frame in [
            &b""[..],
            &[0xff, 0xff][..],
            &[0x0a, 0x7f, 0x01][..],
            &[0x12, 0x02, 0x08, 0x01][..],
        ] {
            assert!(channel.on_frame(frame, now).is_err(), "{frame:?}");
        }
        // Truncated rich-close value: the Any decodes, the push payload does not.
        let mut writer = ProtoWriter::new();
        writer.message(
            2,
            &AnyMessage {
                type_url: "type.googleapis.com/x.WebSocketRichClosePush".to_string(),
                value: vec![0x0a, 0x05, 0x01],
            }
            .encode(),
        );
        assert!(channel.on_frame(&writer.finish(), now).is_err());
    }

    #[test]
    fn reconnect_delay_maps_the_proto_enum() {
        assert_eq!(ReconnectDelay::from_proto(0), ReconnectDelay::Unspecified);
        assert_eq!(ReconnectDelay::from_proto(1), ReconnectDelay::Immediate);
        assert_eq!(ReconnectDelay::from_proto(2), ReconnectDelay::Normal);
        assert_eq!(ReconnectDelay::from_proto(99), ReconnectDelay::Unspecified);
        for delay in [ReconnectDelay::Unspecified, ReconnectDelay::Normal, ReconnectDelay::Immediate] {
            assert_eq!(ReconnectDelay::from_proto(delay.as_proto()), delay);
        }
    }
}
