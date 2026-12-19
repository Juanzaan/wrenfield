//! The connecting side of GameIPC.
//!
//! [`GameIpcClient`] opens the TCP socket, performs the handshake, negotiates
//! the protocol version, then does typed RPC calls and receives pushes. A
//! background session ([`GameIpcSession`]) moves the socket read loop onto its
//! own thread so a UI thread never blocks on the socket.
//!
//! # The handshake exchange
//!
//! The harvested schemas only define the handshake payload
//! (`Handshake{launch_id, process_id, installation_id}`) and the RPC envelope.
//! Our TCP transport models the exchange as the first RPC:
//!
//! 1. client connects to `127.0.0.1:28190` (or the configured address);
//! 2. client sends `LauncherboundIPCMessage{service:
//!    "lunarclient.gameipc.handshake.v1.HandshakeService", method: "Handshake",
//!    input: Handshake}`;
//! 3. server replies `GameboundIPCMessage{rpc_response{output:
//!    HandshakeResponse{protocol_version, minimum_protocol_version}}}`;
//! 4. client accepts when `minimum <= ours <= protocol_version`, otherwise
//!    fails with [`crate::game_ipc::Error::VersionMismatch`].
//!
//! Research says the real Lunar transport is a WebSocket and the handshake
//! travels in the `lc-handshake` subprotocol header instead; the payload is the
//! same protobuf, and the reply/version fields are ours (documented in
//! [`super::messages::HandshakeResponse`]).

use std::collections::{HashMap, VecDeque};
use std::net::{SocketAddr, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use super::messages::{
    AddAccountRequest, AddAccountResponse, Any, CheckPayNowCapabilitiesRequest,
    CheckPayNowCapabilitiesResponse, CheckPendingPromotionRequest, CheckPendingPromotionResponse,
    CheckTebexCapabilitiesRequest, CheckTebexCapabilitiesResponse, ExitGamePush,
    FetchPlaylistsRequest, FetchPlaylistsResponse, FetchStateRequest, FetchStateResponse,
    FocusGamePush, GameboundIpcMessage, Handshake, HandshakeResponse, LaunchGameRequest,
    LaunchGameResponse, NextTrackRequest, NextTrackResponse, OpenPayNowJsCheckoutRequest,
    OpenPayNowJsCheckoutResponse, OpenSelectorRequest, OpenSelectorResponse, OpenTebexJsCheckoutRequest,
    OpenTebexJsCheckoutResponse, OpenUrlRequest, OpenUrlResponse, PayNowJsCheckoutClosed,
    PendingPromotionUpdatePush, PlayPromotionRequest, PlayPromotionResponse, PlayServerPush,
    ReceiveMessageRequest, ReceiveMessageResponse, RefreshAccountRequest, RefreshAccountResponse,
    SendChatPush, SetMutedRequest, SetMutedResponse, SetPlayingRequest, SetPlayingResponse,
    SetVolumeRequest, SetVolumeResponse, StartPlaylistRequest, StartPlaylistResponse,
    StartStorePreviewSessionPush, StyngrTrackControlsUpdate, StyngrTrackProgressUpdate,
    StyngrTrackUpdate, TebexJsCheckoutClosed, ToggleLikedRequest, ToggleLikedResponse,
    UpdateFocusRequest, UpdateFocusResponse, UpdateLocationRequest, UpdateLocationResponse,
};
use super::services::{push_any, RpcCall, Service, HANDSHAKE_METHOD};
use super::transport::{read_frame, TcpTransport, TransportConfig};
use super::{Error, Result, DEFAULT_PORT, PROTOCOL_VERSION};
use super::wire::GameIpcMessage;

/// Pushes buffered before the oldest is dropped, so a silent peer cannot grow
/// memory without bound.
pub const MAX_QUEUED_PUSHES: usize = 256;

/// Backoff used when reconnecting.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RetryPolicy {
    /// Total connection attempts (at least one).
    pub max_attempts: u32,
    /// First wait between attempts.
    pub initial_backoff: Duration,
    /// Ceiling for the exponential wait.
    pub max_backoff: Duration,
}

impl Default for RetryPolicy {
    fn default() -> Self {
        Self {
            max_attempts: 5,
            initial_backoff: Duration::from_millis(100),
            max_backoff: Duration::from_secs(2),
        }
    }
}

impl RetryPolicy {
    /// Exponential backoff for `attempt` (0-based) plus up to 25% jitter.
    pub fn backoff(&self, attempt: u32) -> Duration {
        let factor = 1u32.checked_shl(attempt.min(16)).unwrap_or(u32::MAX);
        let capped = self
            .initial_backoff
            .saturating_mul(factor)
            .min(self.max_backoff);
        let span = (capped.as_nanos() / 4) as u64;
        let jitter = if span == 0 { 0 } else { entropy() % span };
        capped + Duration::from_nanos(jitter)
    }
}

fn entropy() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.subsec_nanos() as u64 ^ d.as_secs())
        .unwrap_or(0)
}

/// How to reach the GameIPC socket and who we claim to be.
#[derive(Debug, Clone, PartialEq)]
pub struct ClientConfig {
    /// Socket address, loopback by default.
    pub addr: SocketAddr,
    /// Framing and timeout knobs.
    pub transport: TransportConfig,
    /// Handshake identity.
    pub identity: Handshake,
    /// Protocol version this client speaks.
    pub protocol_version: u32,
    /// Reconnect behaviour.
    pub retry: RetryPolicy,
}

impl ClientConfig {
    /// Loopback:28190 with default timeouts and retry policy.
    pub fn new(identity: Handshake) -> Self {
        Self {
            addr: SocketAddr::from(([127, 0, 0, 1], DEFAULT_PORT)),
            transport: TransportConfig::default(),
            identity,
            protocol_version: PROTOCOL_VERSION,
            retry: RetryPolicy::default(),
        }
    }

    /// Override the address (tests use an ephemeral port).
    pub fn with_addr(mut self, addr: SocketAddr) -> Self {
        self.addr = addr;
        self
    }

    /// Override the transport knobs.
    pub fn with_transport(mut self, transport: TransportConfig) -> Self {
        self.transport = transport;
        self
    }

    /// Override the retry policy.
    pub fn with_retry(mut self, retry: RetryPolicy) -> Self {
        self.retry = retry;
        self
    }
}

/// Check the server's advertised range against ours.
pub fn negotiate(client: u32, server: &HandshakeResponse) -> Result<()> {
    if client < server.minimum_protocol_version || client > server.protocol_version {
        Err(Error::VersionMismatch {
            client,
            server_min: server.minimum_protocol_version,
            server_max: server.protocol_version,
        })
    } else {
        Ok(())
    }
}

fn next_request_id(seq: &AtomicU64) -> Vec<u8> {
    let n = seq.fetch_add(1, Ordering::Relaxed).wrapping_add(1);
    let id = (u64::from(std::process::id()) << 32) | (n & 0xffff_ffff);
    id.to_be_bytes().to_vec()
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Run the handshake RPC over a transport and return the negotiated range.
fn handshake_over(
    transport: &mut TcpTransport,
    config: &ClientConfig,
    request_id: &[u8],
    pushes: &mut VecDeque<Any>,
) -> Result<HandshakeResponse> {
    let call = RpcCall::new(Service::Handshake, HANDSHAKE_METHOD, &config.identity);
    transport.send(&call.to_message(request_id).encode())?;
    loop {
        let frame = transport.recv()?;
        match GameboundIpcMessage::decode(&frame)? {
            GameboundIpcMessage::RpcResponse(response) => {
                if response.request_id != request_id {
                    continue;
                }
                let negotiated = HandshakeResponse::decode(&response.output)?;
                negotiate(config.protocol_version, &negotiated)?;
                return Ok(negotiated);
            }
            GameboundIpcMessage::PushNotification(push) => {
                if pushes.len() >= MAX_QUEUED_PUSHES {
                    pushes.pop_front();
                }
                pushes.push_back(push);
            }
        }
    }
}

/// A connected, handshaken GameIPC client.
#[derive(Debug)]
pub struct GameIpcClient {
    transport: TcpTransport,
    config: ClientConfig,
    request_seq: AtomicU64,
    negotiated: HandshakeResponse,
    pushes: VecDeque<Any>,
}

impl GameIpcClient {
    /// Connect and handshake once.
    pub fn connect(config: ClientConfig) -> Result<Self> {
        let transport = TcpTransport::connect(config.addr, &config.transport)?;
        let mut client = Self {
            transport,
            config,
            request_seq: AtomicU64::new(0),
            negotiated: HandshakeResponse::default(),
            pushes: VecDeque::new(),
        };
        client.perform_handshake()?;
        Ok(client)
    }

    /// Connect and handshake, retrying recoverable failures with backoff.
    ///
    /// Protocol errors (version mismatch, malformed handshake) are not
    /// retried: another attempt cannot fix them.
    pub fn connect_with_retry(config: ClientConfig) -> Result<Self> {
        let attempts = config.retry.max_attempts.max(1);
        let mut last = None;
        for attempt in 0..attempts {
            match Self::connect(config.clone()) {
                Ok(client) => return Ok(client),
                Err(e) => {
                    let fatal = matches!(
                        e,
                        Error::VersionMismatch { .. }
                            | Error::Wire(_)
                            | Error::UnexpectedHandshake { .. }
                    );
                    if fatal || attempt + 1 == attempts {
                        return Err(e);
                    }
                    last = Some(e);
                    thread::sleep(config.retry.backoff(attempt));
                }
            }
        }
        Err(last.unwrap_or(Error::Closed))
    }

    fn perform_handshake(&mut self) -> Result<()> {
        let request_id = next_request_id(&self.request_seq);
        let negotiated = handshake_over(
            &mut self.transport,
            &self.config,
            &request_id,
            &mut self.pushes,
        )?;
        self.negotiated = negotiated;
        Ok(())
    }

    /// Re-open the socket and handshake again, keeping the identity and the
    /// request-id sequence. The old connection is closed only after the new
    /// handshake succeeds.
    pub fn reconnect(&mut self) -> Result<()> {
        let mut transport = TcpTransport::connect(self.config.addr, &self.config.transport)?;
        let request_id = next_request_id(&self.request_seq);
        let mut pushes = VecDeque::new();
        let negotiated = handshake_over(&mut transport, &self.config, &request_id, &mut pushes)?;
        let _ = self.transport.shutdown();
        self.transport = transport;
        self.negotiated = negotiated;
        for push in pushes {
            self.queue_push(push);
        }
        Ok(())
    }

    /// The client's handshake identity.
    pub fn identity(&self) -> &Handshake {
        &self.config.identity
    }

    /// The version range the server announced.
    pub fn negotiated(&self) -> &HandshakeResponse {
        &self.negotiated
    }

    /// Send an RPC and decode its reply as `Res`.
    pub fn call<Res: GameIpcMessage>(&mut self, call: RpcCall) -> Result<Res> {
        let output = self.call_raw(call)?;
        Res::decode(&output).map_err(Error::Wire)
    }

    /// Send an RPC and return the raw reply bytes.
    pub fn call_raw(&mut self, call: RpcCall) -> Result<Vec<u8>> {
        let request_id = next_request_id(&self.request_seq);
        self.transport
            .send(&call.to_message(&request_id).encode())?;
        loop {
            let frame = self.transport.recv()?;
            match GameboundIpcMessage::decode(&frame)? {
                GameboundIpcMessage::RpcResponse(response)
                    if response.request_id == request_id =>
                {
                    return Ok(response.output);
                }
                GameboundIpcMessage::RpcResponse(_) => continue,
                GameboundIpcMessage::PushNotification(push) => self.queue_push(push),
            }
        }
    }

    /// Send an arbitrary launcherbound envelope (the full-control path).
    pub fn send_message(&mut self, message: &super::messages::LauncherboundIpcMessage) -> Result<()> {
        self.transport.send(&message.encode())
    }

    /// Send a `google.protobuf.Any` push to the peer.
    pub fn send_any(&mut self, any: &Any) -> Result<()> {
        let message = GameboundIpcMessage::PushNotification(any.clone());
        self.transport.send(&message.encode())
    }

    /// Encode and send a typed push.
    pub fn send_push<M: GameIpcMessage>(&mut self, service: Service, message: &M) -> Result<()> {
        self.send_any(&push_any(service, message))
    }

    /// Next buffered push, if any.
    pub fn try_recv_push(&mut self) -> Option<Any> {
        self.pushes.pop_front()
    }

    /// Number of buffered pushes.
    pub fn queued_pushes(&self) -> usize {
        self.pushes.len()
    }

    /// Wait for the next push, reading from the socket if the buffer is empty.
    pub fn recv_push(&mut self) -> Result<Any> {
        if let Some(push) = self.pushes.pop_front() {
            return Ok(push);
        }
        loop {
            let frame = self.transport.recv()?;
            match GameboundIpcMessage::decode(&frame)? {
                GameboundIpcMessage::PushNotification(push) => return Ok(push),
                // A reply with no outstanding call: drop it.
                GameboundIpcMessage::RpcResponse(_) => continue,
            }
        }
    }

    /// Move the read loop to a background thread.
    ///
    /// The returned session can issue calls from any thread and receive
    /// pushes without ever blocking on the socket in the caller's thread.
    pub fn into_session(self) -> Result<GameIpcSession> {
        let max_frame = self.transport.config().max_frame_bytes;
        let read_stream = self.transport.try_clone()?;
        // The reader blocks until a frame or shutdown arrives: an idle session
        // must not die after the per-read timeout. Socket options are shared
        // across the clone, and only the reader thread reads.
        read_stream.set_read_timeout(None)?;
        let pending: Pending = Arc::new(Mutex::new(HashMap::new()));
        let (push_tx, push_rx) = mpsc::sync_channel(MAX_QUEUED_PUSHES);
        let dropped = Arc::new(AtomicU64::new(0));
        let closed = Arc::new(AtomicBool::new(false));

        let reader_pending = Arc::clone(&pending);
        let reader_dropped = Arc::clone(&dropped);
        let reader_closed = Arc::clone(&closed);
        let reader = thread::Builder::new()
            .name("gameipc-reader".to_string())
            .spawn(move || {
                reader_loop(
                    read_stream,
                    max_frame,
                    reader_pending,
                    push_tx,
                    reader_dropped,
                    reader_closed,
                )
            })
            .map_err(Error::Io)?;

        let timeout = self.transport.config().read_timeout;
        let session = GameIpcSession {
            writer: Mutex::new(self.transport),
            pending,
            pushes: Mutex::new(push_rx),
            dropped,
            closed,
            request_seq: self.request_seq,
            timeout,
            reader: Some(reader),
        };
        Ok(session)
    }

    fn queue_push(&mut self, push: Any) {
        if self.pushes.len() >= MAX_QUEUED_PUSHES {
            self.pushes.pop_front();
        }
        self.pushes.push_back(push);
    }
}

type Pending = Arc<Mutex<HashMap<Vec<u8>, mpsc::Sender<std::result::Result<Vec<u8>, String>>>>>;

fn fail_pending(pending: &Pending, closed: &AtomicBool, detail: String) {
    closed.store(true, Ordering::SeqCst);
    let waiters: Vec<_> = {
        let mut map = lock(pending);
        map.drain().map(|(_, sender)| sender).collect()
    };
    for waiter in waiters {
        let _ = waiter.send(Err(detail.clone()));
    }
}

fn reader_loop(
    mut stream: TcpStream,
    max_frame: usize,
    pending: Pending,
    push_tx: mpsc::SyncSender<Any>,
    dropped: Arc<AtomicU64>,
    closed: Arc<AtomicBool>,
) {
    loop {
        let frame = match read_frame(&mut stream, max_frame) {
            Ok(frame) => frame,
            Err(e) => {
                fail_pending(&pending, &closed, e.to_string());
                return;
            }
        };
        match GameboundIpcMessage::decode(&frame) {
            Ok(GameboundIpcMessage::RpcResponse(response)) => {
                let waiter = lock(&pending).remove(&response.request_id);
                if let Some(waiter) = waiter {
                    let _ = waiter.send(Ok(response.output));
                }
            }
            Ok(GameboundIpcMessage::PushNotification(push)) => {
                if push_tx.try_send(push).is_err() {
                    dropped.fetch_add(1, Ordering::SeqCst);
                }
            }
            Err(e) => {
                fail_pending(&pending, &closed, format!("malformed frame: {e}"));
                return;
            }
        }
    }
}

/// A client whose read loop runs on its own thread.
///
/// Calls can be made from any thread concurrently; replies are routed back by
/// request id. Pushes are delivered through a bounded queue; a push that
/// arrives while the queue is full is dropped and counted by
/// [`GameIpcSession::dropped_pushes`], so a slow consumer never stalls replies.
#[derive(Debug)]
pub struct GameIpcSession {
    writer: Mutex<TcpTransport>,
    pending: Pending,
    pushes: Mutex<mpsc::Receiver<Any>>,
    dropped: Arc<AtomicU64>,
    closed: Arc<AtomicBool>,
    request_seq: AtomicU64,
    timeout: Duration,
    reader: Option<JoinHandle<()>>,
}

impl GameIpcSession {
    /// True while the reader thread is alive and the socket has not failed.
    pub fn is_connected(&self) -> bool {
        !self.closed.load(Ordering::SeqCst)
    }

    /// Pushes discarded because the queue was full.
    pub fn dropped_pushes(&self) -> u64 {
        self.dropped.load(Ordering::SeqCst)
    }

    /// Send an RPC and decode its reply.
    pub fn call<Res: GameIpcMessage>(&self, call: RpcCall) -> Result<Res> {
        let output = self.call_raw(call, self.timeout)?;
        Res::decode(&output).map_err(Error::Wire)
    }

    /// Send an RPC and wait for its reply with an explicit timeout.
    pub fn call_raw(&self, call: RpcCall, timeout: Duration) -> Result<Vec<u8>> {
        if !self.is_connected() {
            return Err(Error::Closed);
        }
        let request_id = next_request_id(&self.request_seq);
        let (tx, rx) = mpsc::channel();
        lock(&self.pending).insert(request_id.clone(), tx);

        let frame = call.to_message(&request_id).encode();
        if let Err(e) = lock(&self.writer).send(&frame) {
            lock(&self.pending).remove(&request_id);
            return Err(e);
        }

        match rx.recv_timeout(timeout) {
            Ok(Ok(output)) => Ok(output),
            Ok(Err(detail)) => Err(Error::Disconnected(detail)),
            Err(mpsc::RecvTimeoutError::Timeout) => {
                lock(&self.pending).remove(&request_id);
                Err(Error::Timeout)
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => Err(Error::Closed),
        }
    }

    /// Send a typed push from the session's writer.
    pub fn send_push<M: GameIpcMessage>(&self, service: Service, message: &M) -> Result<()> {
        let frame = GameboundIpcMessage::PushNotification(push_any(service, message)).encode();
        lock(&self.writer).send(&frame)
    }

    /// Next push if one is already queued.
    pub fn try_recv_push(&self) -> Option<Any> {
        lock(&self.pushes).try_recv().ok()
    }

    /// Wait for a push.
    pub fn recv_push(&self, timeout: Duration) -> Result<Any> {
        match lock(&self.pushes).recv_timeout(timeout) {
            Ok(push) => Ok(push),
            Err(mpsc::RecvTimeoutError::Timeout) => Err(Error::Timeout),
            Err(mpsc::RecvTimeoutError::Disconnected) => Err(Error::Closed),
        }
    }

    /// Close the socket and join the reader.
    pub fn shutdown(&mut self) -> Result<()> {
        let _ = lock(&self.writer).shutdown();
        self.closed.store(true, Ordering::SeqCst);
        if let Some(reader) = self.reader.take() {
            let _ = reader.join();
        }
        Ok(())
    }
}

impl Drop for GameIpcSession {
    fn drop(&mut self) {
        let _ = self.shutdown();
    }
}

macro_rules! rpc_methods {
    ($( fn $name:ident($req:ty) -> $res:ty = $service:ident::$method:literal; )*) => {
        $(
            /// Typed RPC convenience wrapper; see the service schema.
            pub fn $name(&mut self, request: &$req) -> Result<$res> {
                self.call(RpcCall::new(Service::$service, $method, request))
            }
        )*
    };
}

impl GameIpcClient {
    rpc_methods! {
        fn refresh_account(RefreshAccountRequest) -> RefreshAccountResponse = Auth::"RefreshAccount";
        fn add_account(AddAccountRequest) -> AddAccountResponse = Auth::"AddAccount";
        fn open_url(OpenUrlRequest) -> OpenUrlResponse = Browser::"OpenUrl";
        fn receive_message(ReceiveMessageRequest) -> ReceiveMessageResponse = Chat::"ReceiveMessage";
        fn launch_game(LaunchGameRequest) -> LaunchGameResponse = Launch::"LaunchGame";
        fn update_focus(UpdateFocusRequest) -> UpdateFocusResponse = Location::"UpdateFocus";
        fn update_location(UpdateLocationRequest) -> UpdateLocationResponse = Location::"UpdateLocation";
        fn open_pay_now_js_checkout(OpenPayNowJsCheckoutRequest) -> OpenPayNowJsCheckoutResponse = PayNow::"OpenPayNowJsCheckout";
        fn check_pay_now_capabilities(CheckPayNowCapabilitiesRequest) -> CheckPayNowCapabilitiesResponse = PayNow::"CheckPayNowCapabilities";
        fn check_pending_promotion(CheckPendingPromotionRequest) -> CheckPendingPromotionResponse = Promotion::"CheckPendingPromotion";
        fn play_promotion(PlayPromotionRequest) -> PlayPromotionResponse = Promotion::"PlayPromotion";
        fn styngr_fetch_state(FetchStateRequest) -> FetchStateResponse = Styngr::"FetchState";
        fn styngr_fetch_playlists(FetchPlaylistsRequest) -> FetchPlaylistsResponse = Styngr::"FetchPlaylists";
        fn styngr_start_playlist(StartPlaylistRequest) -> StartPlaylistResponse = Styngr::"StartPlaylist";
        fn styngr_next_track(NextTrackRequest) -> NextTrackResponse = Styngr::"NextTrack";
        fn styngr_set_playing(SetPlayingRequest) -> SetPlayingResponse = Styngr::"SetPlaying";
        fn styngr_set_muted(SetMutedRequest) -> SetMutedResponse = Styngr::"SetMuted";
        fn styngr_set_volume(SetVolumeRequest) -> SetVolumeResponse = Styngr::"SetVolume";
        fn styngr_toggle_liked(ToggleLikedRequest) -> ToggleLikedResponse = Styngr::"ToggleLiked";
        fn styngr_open_selector(OpenSelectorRequest) -> OpenSelectorResponse = Styngr::"OpenSelector";
        fn open_tebex_js_checkout(OpenTebexJsCheckoutRequest) -> OpenTebexJsCheckoutResponse = Tebex::"OpenTebexJsCheckout";
        fn check_tebex_capabilities(CheckTebexCapabilitiesRequest) -> CheckTebexCapabilitiesResponse = Tebex::"CheckTebexCapabilities";
    }
}

macro_rules! push_methods {
    ($( fn $name:ident($ty:ty) = $service:ident; )*) => {
        $(
            /// Typed push convenience wrapper; see the push schema.
            pub fn $name(&mut self, push: &$ty) -> Result<()> {
                self.send_push(Service::$service, push)
            }
        )*
    };
}

impl GameIpcClient {
    push_methods! {
        fn send_play_server_push(PlayServerPush) = Launch;
        fn send_exit_game_push(ExitGamePush) = Launch;
        fn send_chat_push(SendChatPush) = Chat;
        fn send_focus_game_push(FocusGamePush) = Location;
        fn send_pay_now_js_checkout_closed(PayNowJsCheckoutClosed) = PayNow;
        fn send_pending_promotion_update_push(PendingPromotionUpdatePush) = Promotion;
        fn send_start_store_preview_session_push(StartStorePreviewSessionPush) = Store;
        fn send_styngr_track_controls_update(StyngrTrackControlsUpdate) = Styngr;
        fn send_styngr_track_progress_update(StyngrTrackProgressUpdate) = Styngr;
        fn send_styngr_track_update(StyngrTrackUpdate) = Styngr;
        fn send_tebex_js_checkout_closed(TebexJsCheckoutClosed) = Tebex;
    }
}
