//! A blocking 1.8.9 client connection over `std::net`.
//!
//! [`TcpClient`] drives one connection through the phases the mock server (and a
//! real server) expects: handshake, status ping, login with the RSA/AES
//! encryption handshake, then play with the negotiated zlib threshold. In play
//! it answers keep-alives automatically, dispatches every decoded packet to an
//! optional callback, and queues [`ClientEvent`]s in a bounded [`EventQueue`].
//!
//! High-level entry points wrap the whole conversation:
//!
//! - [`ping_server`] reuses [`crate::status::ping`] for a server list entry.
//! - [`login_offline`] connects, handshakes, logs in (accepting encryption),
//!   and waits for `Join Game`.
//! - [`join_world`] additionally returns an [`EventStream`] iterator that runs
//!   for a fixed window, yielding events until the window expires.
//!
//! Every read is capped by [`crate::frame::MAX_PACKET_SIZE`] before allocation,
//! every loop is bounded by a deadline or a socket timeout, and every failure is
//! a [`ClientError`] - no panics on hostile input.

use std::collections::VecDeque;
use std::fmt;
use std::fs::File;
use std::io::{self, BufWriter, Read, Write};
use std::net::{Shutdown, SocketAddr, TcpStream, ToSocketAddrs};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use crate::capture::{
    direction_byte, state_byte, CaptureError, CAPTURE_HEADER_LEN, CAPTURE_MAGIC,
    CAPTURE_RECORD_HEADER_LEN, CAPTURE_VERSION, MAX_CAPTURE_BYTES, MAX_CAPTURE_PACKET,
    MAX_CAPTURE_RECORDS,
};
use crate::crypto::{encrypt_handshake_response, random_shared_secret, Cfb8, CryptoError};
use crate::frame::{read_frame, Frame, FrameCodec, FrameError};
use crate::metrics::{LatencyKind, PacketMetrics};
use crate::packet::{Direction, NextState, Packet, PacketError, State};
use crate::play::{ClientboundPacket, PlayError, ServerboundPacket};
use crate::status::{parse_status, StatusError, StatusInfo, DEFAULT_PORT};
use crate::varint::{varint_len, write_varint};

/// Default connect/read/write timeout for the convenience constructors.
pub const DEFAULT_TIMEOUT: Duration = Duration::from_secs(5);
/// Default cap on buffered [`ClientEvent`]s per client.
pub const DEFAULT_EVENT_CAPACITY: usize = 256;
/// How long one blocking poll waits before reporting an idle timeout while a
/// caller is watching a deadline.
const POLL_INTERVAL: Duration = Duration::from_millis(100);
/// The shortest timeout a socket accepts; zero is an invalid OS timeout.
const MIN_TIMEOUT: Duration = Duration::from_millis(1);

// ---------------------------------------------------------------------------
// Errors
// ---------------------------------------------------------------------------

/// Failures from a client connection.
#[derive(Debug)]
pub enum ClientError {
    Io(io::Error),
    /// DNS or address parsing produced no usable address.
    NoAddresses { addr: String },
    /// The address string was empty or carried a bad port.
    InvalidAddress { addr: String },
    Frame(FrameError),
    Packet(PacketError),
    Play(PlayError),
    Crypto(CryptoError),
    Status(StatusError),
    Capture(CaptureError),
    /// A read or write did not finish within the configured timeout.
    Timeout { after: Duration },
    /// The connection is closed and its events are drained.
    Closed,
    /// The server sent a `Login Disconnect` (or `Disconnect`).
    Disconnected { reason: String },
    /// The server asked for encryption but the caller refused it.
    EncryptionRequested,
    /// A packet arrived that the current phase does not model.
    UnexpectedLoginPacket { got: String },
    UnexpectedStatusPacket { got: String },
    /// A method ran in the wrong protocol phase.
    WrongState { expected: &'static str, state: State },
    /// An invariant the handler relies on broke; never expected on the wire.
    Protocol(&'static str),
}

impl fmt::Display for ClientError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(err) => write!(f, "network error: {err}"),
            Self::NoAddresses { addr } => write!(f, "no addresses resolved for {addr}"),
            Self::InvalidAddress { addr } => write!(f, "invalid server address {addr:?}"),
            Self::Frame(err) => write!(f, "framing error: {err}"),
            Self::Packet(err) => write!(f, "packet error: {err}"),
            Self::Play(err) => write!(f, "play packet error: {err}"),
            Self::Crypto(err) => write!(f, "crypto error: {err}"),
            Self::Status(err) => write!(f, "status error: {err}"),
            Self::Capture(err) => write!(f, "capture error: {err}"),
            Self::Timeout { after } => write!(f, "timed out after {after:?}"),
            Self::Closed => write!(f, "connection is closed"),
            Self::Disconnected { reason } => write!(f, "disconnected: {reason}"),
            Self::EncryptionRequested => write!(f, "server requested encryption but it was refused"),
            Self::UnexpectedLoginPacket { got } => {
                write!(f, "unexpected login packet: {got}")
            }
            Self::UnexpectedStatusPacket { got } => {
                write!(f, "unexpected status packet: {got}")
            }
            Self::WrongState { expected, state } => {
                write!(f, "expected {expected} phase, connection is in {state:?}")
            }
            Self::Protocol(detail) => write!(f, "protocol error: {detail}"),
        }
    }
}

impl std::error::Error for ClientError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(err) => Some(err),
            Self::Frame(err) => Some(err),
            Self::Packet(err) => Some(err),
            Self::Play(err) => Some(err),
            Self::Crypto(err) => Some(err),
            Self::Status(err) => Some(err),
            Self::Capture(err) => Some(err),
            _ => None,
        }
    }
}

impl From<io::Error> for ClientError {
    fn from(err: io::Error) -> Self {
        Self::Io(err)
    }
}

impl From<FrameError> for ClientError {
    fn from(err: FrameError) -> Self {
        Self::Frame(err)
    }
}

impl From<PacketError> for ClientError {
    fn from(err: PacketError) -> Self {
        Self::Packet(err)
    }
}

impl From<PlayError> for ClientError {
    fn from(err: PlayError) -> Self {
        Self::Play(err)
    }
}

impl From<CryptoError> for ClientError {
    fn from(err: CryptoError) -> Self {
        Self::Crypto(err)
    }
}

impl From<StatusError> for ClientError {
    fn from(err: StatusError) -> Self {
        Self::Status(err)
    }
}

impl From<CaptureError> for ClientError {
    fn from(err: CaptureError) -> Self {
        Self::Capture(err)
    }
}

// ---------------------------------------------------------------------------
// Events
// ---------------------------------------------------------------------------

/// One thing the client observed while reading the connection.
#[derive(Debug, Clone, PartialEq)]
pub enum ClientEvent {
    /// The TCP connection is up. Always the first event.
    Connected,
    /// `Join Game`: the client is in a world.
    Joined { entity_id: i32, gamemode: u8, dimension: i8 },
    /// A clientbound chat line, as its raw JSON component.
    Chat { json: String },
    /// A server or transport disconnect. No events follow it.
    Disconnected { reason: String },
    /// A keep-alive arrived; it has already been answered on the wire.
    KeepAlive { id: i32 },
    /// Any other clientbound packet, identified by its wire id. The decoded
    /// packet itself goes to the callback set with [`TcpClient::set_callback`].
    Packet { id: i32 },
    /// The read timed out with no bytes consumed; the connection is still open.
    Timeout,
    /// A non-fatal wrapper for an error surfaced through an iterator.
    Error { message: String },
}

/// A bounded FIFO of [`ClientEvent`]s. When it is full the oldest event is
/// dropped and counted, so a slow consumer loses history but never blocks the
/// reader or grows without limit.
#[derive(Debug, Clone)]
pub struct EventQueue {
    buffer: VecDeque<ClientEvent>,
    capacity: usize,
    dropped: usize,
}

impl EventQueue {
    /// An empty queue holding at most `capacity` events (at least one).
    pub fn with_capacity(capacity: usize) -> Self {
        Self {
            buffer: VecDeque::new(),
            capacity: capacity.max(1),
            dropped: 0,
        }
    }

    /// Push one event, dropping the oldest when the queue is full.
    pub fn push(&mut self, event: ClientEvent) {
        while self.buffer.len() >= self.capacity {
            self.buffer.pop_front();
            self.dropped += 1;
        }
        self.buffer.push_back(event);
    }

    pub fn pop(&mut self) -> Option<ClientEvent> {
        self.buffer.pop_front()
    }

    pub fn len(&self) -> usize {
        self.buffer.len()
    }

    pub fn is_empty(&self) -> bool {
        self.buffer.is_empty()
    }

    pub fn capacity(&self) -> usize {
        self.capacity
    }

    /// How many events were dropped because the consumer fell behind.
    pub fn dropped(&self) -> usize {
        self.dropped
    }
}

impl Default for EventQueue {
    fn default() -> Self {
        Self::with_capacity(DEFAULT_EVENT_CAPACITY)
    }
}

/// The identity the server accepted at login.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoginInfo {
    pub uuid: String,
    pub username: String,
}

/// Login identity plus the first `Join Game` fields.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Joined {
    pub uuid: String,
    pub username: String,
    pub entity_id: i32,
    pub gamemode: u8,
    pub dimension: i8,
}

// ---------------------------------------------------------------------------
// Capture tap
// ---------------------------------------------------------------------------

/// Where and how a [`CaptureTap`] writes its OJBSPCAP stream.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TapOptions {
    pub path: PathBuf,
    /// Hard cap on the whole capture file, clamped to [`MAX_CAPTURE_BYTES`].
    pub max_bytes: usize,
    /// Record play-phase keep-alives (id `0x00`) in both directions.
    pub include_keepalives: bool,
}

impl TapOptions {
    /// Options for `path` with the default caps and keep-alives omitted.
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self {
            path: path.into(),
            max_bytes: MAX_CAPTURE_BYTES,
            include_keepalives: false,
        }
    }
}

/// A live OJBSPCAP sink attached to a [`TcpClient`].
///
/// Every sent or received packet is appended as one record holding its
/// direction, the protocol state at that moment, a millisecond timestamp
/// relative to the tap's creation, and the uncompressed `varint id + payload`
/// bytes. The tap is bounded by its byte cap and [`MAX_CAPTURE_RECORDS`];
/// writes fail closed with [`ClientError::Capture`] instead of growing without
/// limit. Dropping the tap flushes its buffered writer.
pub struct CaptureTap {
    writer: BufWriter<File>,
    path: PathBuf,
    max_bytes: usize,
    include_keepalives: bool,
    records: usize,
    bytes: usize,
    epoch: Instant,
}

impl CaptureTap {
    /// Create (or truncate) the capture file and write its header.
    pub fn open(options: TapOptions) -> Result<Self, ClientError> {
        let max_bytes = options.max_bytes.min(MAX_CAPTURE_BYTES);
        let file = File::create(&options.path)?;
        let mut writer = BufWriter::new(file);
        writer.write_all(CAPTURE_MAGIC)?;
        writer.write_all(&CAPTURE_VERSION.to_le_bytes())?;
        writer.flush()?;
        Ok(Self {
            writer,
            path: options.path,
            max_bytes,
            include_keepalives: options.include_keepalives,
            records: 0,
            bytes: CAPTURE_HEADER_LEN,
            epoch: Instant::now(),
        })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Records written so far.
    pub fn records(&self) -> usize {
        self.records
    }

    /// Bytes accounted for so far, header included.
    pub fn bytes(&self) -> usize {
        self.bytes
    }

    /// Flush buffered records to the file.
    pub fn flush(&mut self) -> Result<(), ClientError> {
        self.writer.flush()?;
        Ok(())
    }

    fn timestamp_ms(&self) -> u64 {
        u64::try_from(self.epoch.elapsed().as_millis()).unwrap_or(u64::MAX)
    }

    fn record(
        &mut self,
        direction: Direction,
        state: State,
        id: i32,
        payload: &[u8],
    ) -> Result<(), ClientError> {
        if !self.include_keepalives && state == State::Play && id == 0x00 {
            return Ok(());
        }
        let id_len = varint_len(id);
        let raw_len = id_len
            .checked_add(payload.len())
            .ok_or(CaptureError::PacketTooLarge {
                len: usize::MAX,
                max: MAX_CAPTURE_PACKET,
            })?;
        if raw_len > MAX_CAPTURE_PACKET {
            return Err(CaptureError::PacketTooLarge {
                len: raw_len,
                max: MAX_CAPTURE_PACKET,
            }
            .into());
        }
        if self.records >= MAX_CAPTURE_RECORDS {
            return Err(CaptureError::TooManyRecords {
                count: self.records + 1,
                max: MAX_CAPTURE_RECORDS,
            }
            .into());
        }
        let added = CAPTURE_RECORD_HEADER_LEN.saturating_add(raw_len);
        let total = self.bytes.saturating_add(added);
        if total > self.max_bytes {
            return Err(CaptureError::CaptureTooLarge {
                len: total,
                max: self.max_bytes,
            }
            .into());
        }

        let mut header = [0u8; CAPTURE_RECORD_HEADER_LEN];
        header[0] = direction_byte(direction);
        header[1] = state_byte(state);
        header[2..10].copy_from_slice(&self.timestamp_ms().to_le_bytes());
        header[10..14].copy_from_slice(&(raw_len as u32).to_le_bytes());
        let mut id_bytes = Vec::with_capacity(id_len);
        write_varint(&mut id_bytes, id);
        self.writer.write_all(&header)?;
        self.writer.write_all(&id_bytes)?;
        self.writer.write_all(payload)?;
        self.records += 1;
        self.bytes = total;
        Ok(())
    }
}

impl Drop for CaptureTap {
    fn drop(&mut self) {
        let _ = self.writer.flush();
    }
}

// ---------------------------------------------------------------------------
// TcpClient
// ---------------------------------------------------------------------------

/// One blocking 1.8.9 connection.
pub struct TcpClient {
    stream: TcpStream,
    codec: FrameCodec,
    inbound: Option<Cfb8>,
    outbound: Option<Cfb8>,
    host: String,
    port: u16,
    timeout: Duration,
    state: State,
    events: EventQueue,
    callback: Option<Box<dyn FnMut(&ClientboundPacket)>>,
    login: Option<LoginInfo>,
    joined: Option<Joined>,
    tap: Option<CaptureTap>,
    /// Per-packet counters and RTT windows. `Some` by default; `None` costs one
    /// branch per packet and records nothing.
    metrics: Option<PacketMetrics>,
    closed: bool,
}

impl TcpClient {
    /// Connect to `host:port`, trying each resolved address within `timeout`.
    /// The same timeout applies to later reads and writes until changed with
    /// [`Self::set_read_timeout`].
    pub fn connect(host: &str, port: u16, timeout: Duration) -> Result<Self, ClientError> {
        let timeout = clamp_timeout(timeout);
        let mut last_error = None;
        let mut stream = None;
        for address in (host, port).to_socket_addrs()? {
            match TcpStream::connect_timeout(&address, timeout) {
                Ok(connected) => {
                    stream = Some(connected);
                    break;
                }
                Err(err) => last_error = Some(err),
            }
        }
        let stream = match (stream, last_error) {
            (Some(stream), _) => stream,
            (None, Some(err)) => return Err(ClientError::Io(err)),
            (None, None) => {
                return Err(ClientError::NoAddresses {
                    addr: format!("{host}:{port}"),
                })
            }
        };
        stream.set_nodelay(true)?;
        stream.set_read_timeout(Some(timeout))?;
        stream.set_write_timeout(Some(timeout))?;
        let mut events = EventQueue::default();
        events.push(ClientEvent::Connected);
        Ok(Self {
            stream,
            codec: FrameCodec::new(),
            inbound: None,
            outbound: None,
            host: host.to_string(),
            port,
            timeout,
            state: State::Handshake,
            events,
            callback: None,
            login: None,
            joined: None,
            tap: None,
            metrics: Some(PacketMetrics::default()),
            closed: false,
        })
    }

    /// Connect to `addr`, either `host:port` or a bare host (default port).
    pub fn connect_addr(addr: &str, timeout: Duration) -> Result<Self, ClientError> {
        let (host, port) = split_addr(addr)?;
        Self::connect(&host, port, timeout)
    }

    // -- accessors ---------------------------------------------------------

    pub fn peer_addr(&self) -> io::Result<SocketAddr> {
        self.stream.peer_addr()
    }

    pub fn local_addr(&self) -> io::Result<SocketAddr> {
        self.stream.local_addr()
    }

    pub fn host(&self) -> &str {
        &self.host
    }

    pub fn port(&self) -> u16 {
        self.port
    }

    /// The active zlib threshold, once `Set Compression` has been seen.
    pub fn compression_threshold(&self) -> Option<usize> {
        self.codec.compression_threshold
    }

    pub fn is_closed(&self) -> bool {
        self.closed
    }

    pub fn login_info(&self) -> Option<&LoginInfo> {
        self.login.as_ref()
    }

    pub fn joined(&self) -> Option<&Joined> {
        self.joined.as_ref()
    }

    /// The bounded event queue.
    pub fn events(&self) -> &EventQueue {
        &self.events
    }

    /// Pop one already-queued event without touching the socket.
    pub fn pop_event(&mut self) -> Option<ClientEvent> {
        self.events.pop()
    }

    /// Install the packet dispatch callback. It runs for every decoded
    /// clientbound play packet, before the matching event is returned.
    pub fn set_callback<F>(&mut self, callback: F)
    where
        F: FnMut(&ClientboundPacket) + 'static,
    {
        self.callback = Some(Box::new(callback));
    }

    pub fn clear_callback(&mut self) {
        self.callback = None;
    }

    /// Install or remove the packet capture tap. Replacing an existing tap
    /// flushes it first; any I/O or bound failure is returned as a
    /// [`ClientError`].
    pub fn set_capture_tap(&mut self, tap: Option<CaptureTap>) -> Result<(), ClientError> {
        if let Some(existing) = &mut self.tap {
            existing.flush()?;
        }
        self.tap = tap;
        Ok(())
    }

    /// Borrow the installed capture tap, if any.
    pub fn capture_tap(&self) -> Option<&CaptureTap> {
        self.tap.as_ref()
    }

    /// Flush the installed capture tap, if any.
    pub fn flush_capture_tap(&mut self) -> Result<(), ClientError> {
        if let Some(tap) = &mut self.tap {
            tap.flush()?;
        }
        Ok(())
    }

    /// Install or remove the packet metrics. They are on by default with a
    /// [`PacketMetrics::default`] window; `None` disables collection entirely.
    pub fn set_packet_metrics(&mut self, metrics: Option<PacketMetrics>) {
        self.metrics = metrics;
    }

    /// Turn collection on (with `metrics`) or off.
    pub fn set_metrics_enabled(&mut self, enabled: bool) {
        if enabled {
            if self.metrics.is_none() {
                self.metrics = Some(PacketMetrics::default());
            }
        } else {
            self.metrics = None;
        }
    }

    /// Borrow the collected metrics, or `None` when disabled.
    pub fn packet_metrics(&self) -> Option<&PacketMetrics> {
        self.metrics.as_ref()
    }

    /// Drop every counter and latency sample, keeping collection enabled.
    pub fn reset_packet_metrics(&mut self) {
        if let Some(metrics) = &mut self.metrics {
            metrics.clear();
        }
    }

    /// The metrics as their JSON export, or `None` when disabled.
    pub fn packet_metrics_json(&self) -> Option<serde_json::Value> {
        self.metrics.as_ref().map(PacketMetrics::to_json)
    }

    /// Change the read timeout (and the stored default) in one step.
    pub fn set_read_timeout(&mut self, timeout: Duration) -> Result<(), ClientError> {
        let timeout = clamp_timeout(timeout);
        self.stream.set_read_timeout(Some(timeout))?;
        self.timeout = timeout;
        Ok(())
    }

    // -- phases ------------------------------------------------------------

    /// Send the handshake and move to the chosen phase.
    pub fn handshake(&mut self, next_state: NextState) -> Result<(), ClientError> {
        let packet = Packet::handshake(self.host.clone(), self.port, next_state);
        self.send_packet(&packet)?;
        self.state = match next_state {
            NextState::Status => State::Status,
            NextState::Login => State::Login,
        };
        Ok(())
    }

    /// Send the status request, read the JSON response, then measure the
    /// ping/pong round trip. Requires [`Self::handshake`] with
    /// [`NextState::Status`] first.
    pub fn status_ping(&mut self) -> Result<StatusInfo, ClientError> {
        self.require_state(State::Status, "status")?;
        self.send_packet(&Packet::StatusRequest)?;

        let frame = self.read_frame_blocking()?;
        let json = match Packet::decode(State::Status, Direction::Clientbound, frame.id, &frame.payload)? {
            Packet::StatusResponse { json } => json,
            other => {
                return Err(ClientError::UnexpectedStatusPacket {
                    got: format!("{other:?}"),
                })
            }
        };
        let mut info = parse_status(&json)?;

        let payload = nonce();
        let started = Instant::now();
        if let Some(metrics) = &mut self.metrics {
            metrics.start_rtt(LatencyKind::Ping, payload);
        }
        self.send_packet(&Packet::Ping { payload })?;
        let frame = self.read_frame_blocking()?;
        match Packet::decode(State::Status, Direction::Clientbound, frame.id, &frame.payload)? {
            Packet::Pong { payload: received } if received == payload => {
                if let Some(metrics) = &mut self.metrics {
                    metrics.finish_rtt(LatencyKind::Ping, payload);
                }
            }
            Packet::Pong { payload: received } => {
                if let Some(metrics) = &mut self.metrics {
                    metrics.cancel_rtt(LatencyKind::Ping, payload);
                }
                return Err(ClientError::Status(StatusError::PongMismatch {
                    sent: payload,
                    received,
                }));
            }
            other => {
                if let Some(metrics) = &mut self.metrics {
                    metrics.cancel_rtt(LatencyKind::Ping, payload);
                }
                return Err(ClientError::UnexpectedStatusPacket {
                    got: format!("{other:?}"),
                });
            }
        }
        info.latency_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
        Ok(info)
    }

    /// Send `Login Start`. Follow with [`Self::finish_login`].
    pub fn login_start(&mut self, username: &str) -> Result<(), ClientError> {
        self.require_state(State::Login, "login")?;
        self.send_packet(&Packet::LoginStart {
            name: username.to_string(),
        })
    }

    /// Read login packets until `Login Success`, answering the encryption
    /// request when `allow_encryption` is set and applying `Set Compression` as
    /// it arrives. A `Login Disconnect` becomes [`ClientError::Disconnected`].
    pub fn finish_login(&mut self, allow_encryption: bool) -> Result<LoginInfo, ClientError> {
        self.require_state(State::Login, "login")?;
        loop {
            let frame = self.read_frame_blocking()?;
            match Packet::decode(State::Login, Direction::Clientbound, frame.id, &frame.payload)? {
                Packet::EncryptionRequest {
                    public_key,
                    verify_token,
                    ..
                } => {
                    if !allow_encryption {
                        return Err(ClientError::EncryptionRequested);
                    }
                    let secret = random_shared_secret()?;
                    let (shared_secret, verify_token) =
                        encrypt_handshake_response(&public_key, &secret, &verify_token)?;
                    // The response itself goes out in the clear; the switch to
                    // AES-128/CFB8 happens after it, IV = key = shared secret.
                    self.send_packet(&Packet::EncryptionResponse {
                        shared_secret,
                        verify_token,
                    })?;
                    self.inbound = Some(Cfb8::decryptor(&secret, &secret));
                    self.outbound = Some(Cfb8::encryptor(&secret, &secret));
                }
                Packet::SetCompression { threshold } => {
                    self.codec.apply_compression(threshold);
                }
                Packet::LoginSuccess { uuid, username } => {
                    let info = LoginInfo { uuid, username };
                    self.login = Some(info.clone());
                    self.state = State::Play;
                    return Ok(info);
                }
                Packet::LoginDisconnect { reason } => {
                    self.closed = true;
                    return Err(ClientError::Disconnected {
                        reason: chat_plain(&reason),
                    });
                }
                // Unknown login ids are tolerated: a server may add packets
                // this crate does not model and vanilla skips unknown ids.
                Packet::Unknown { .. } => {}
                other => {
                    return Err(ClientError::UnexpectedLoginPacket {
                        got: format!("{other:?}"),
                    })
                }
            }
        }
    }

    /// Read play packets until `Join Game` (or `timeout`), handling
    /// keep-alives and queueing every event on the way. Returns the join
    /// identity; the join sequence's remaining packets stay for later reads.
    pub fn wait_for_join(&mut self, timeout: Duration) -> Result<Joined, ClientError> {
        self.require_state(State::Play, "play")?;
        if let Some(joined) = &self.joined {
            return Ok(joined.clone());
        }
        let timeout = clamp_timeout(timeout);
        let deadline = Instant::now()
            .checked_add(timeout)
            .unwrap_or_else(Instant::now);
        let saved = self.timeout;
        let result = loop {
            if let Some(joined) = &self.joined {
                break Ok(joined.clone());
            }
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                break Err(ClientError::Timeout { after: timeout });
            }
            if let Err(err) = self
                .stream
                .set_read_timeout(Some(remaining.min(POLL_INTERVAL)))
            {
                break Err(ClientError::Io(err));
            }
            match self.read_frame_raw() {
                Ok(FrameRead::Timeout) => continue,
                Ok(FrameRead::Closed) => {
                    break Err(ClientError::Disconnected {
                        reason: "connection closed by server".to_string(),
                    })
                }
                Ok(FrameRead::Frame(frame)) => self.handle_play_frame(frame)?,
                Err(err) => break Err(err),
            }
        };
        let _ = self.stream.set_read_timeout(Some(saved));
        result
    }

    /// Read the next event: a queued one first, otherwise one frame off the
    /// socket. Idle reads yield [`ClientEvent::Timeout`]; after a disconnect the
    /// queue drains and then this returns [`ClientError::Closed`].
    pub fn next_event(&mut self) -> Result<ClientEvent, ClientError> {
        if let Some(event) = self.events.pop() {
            return Ok(event);
        }
        if self.closed {
            return Err(ClientError::Closed);
        }
        self.require_state(State::Play, "play")?;
        match self.read_frame_raw()? {
            FrameRead::Timeout => Ok(ClientEvent::Timeout),
            FrameRead::Closed => {
                self.closed = true;
                Ok(ClientEvent::Disconnected {
                    reason: "connection closed by server".to_string(),
                })
            }
            FrameRead::Frame(frame) => {
                self.handle_play_frame(frame)?;
                self.events
                    .pop()
                    .ok_or(ClientError::Protocol("packet handler produced no event"))
            }
        }
    }

    // -- writing -----------------------------------------------------------

    /// Send one handshake/status/login packet through the current codec and
    /// cipher.
    pub fn send_packet(&mut self, packet: &Packet) -> Result<(), ClientError> {
        let raw = packet.encode()?;
        self.send_raw(raw.id, &raw.payload)
    }

    /// Send one play packet through the current codec and cipher.
    pub fn send_play(&mut self, packet: &ServerboundPacket) -> Result<(), ClientError> {
        self.send_raw(packet.id(), &packet.encode()?)
    }

    pub fn send_chat(&mut self, message: &str) -> Result<(), ClientError> {
        self.send_play(&ServerboundPacket::Chat {
            message: message.to_string(),
        })
    }

    pub fn send_plugin_message(&mut self, channel: &str, data: &[u8]) -> Result<(), ClientError> {
        self.send_play(&ServerboundPacket::PluginMessage {
            channel: channel.to_string(),
            data: data.to_vec(),
        })
    }

    /// Half-close and mark the client closed. Later sends fail with
    /// [`ClientError::Closed`]; dropping the client closes the socket anyway.
    /// The capture tap, if installed, is flushed.
    pub fn disconnect(&mut self) {
        if let Some(tap) = &mut self.tap {
            let _ = tap.flush();
        }
        if self.closed {
            return;
        }
        let _ = self.stream.shutdown(Shutdown::Both);
        self.closed = true;
    }

    // -- internals ---------------------------------------------------------

    fn require_state(&self, expected: State, name: &'static str) -> Result<(), ClientError> {
        if self.state == expected {
            Ok(())
        } else {
            Err(ClientError::WrongState {
                expected: name,
                state: self.state,
            })
        }
    }

    fn send_raw(&mut self, id: i32, payload: &[u8]) -> Result<(), ClientError> {
        if self.closed {
            return Err(ClientError::Closed);
        }
        let mut wire = self.codec.encode(id, payload)?;
        if let Some(cipher) = &mut self.outbound {
            cipher.process(&mut wire);
        }
        self.stream.write_all(&wire)?;
        let state = self.state;
        if let Some(tap) = &mut self.tap {
            tap.record(Direction::Serverbound, state, id, payload)?;
        }
        if let Some(metrics) = &mut self.metrics {
            metrics.record(
                Direction::Serverbound,
                state,
                id,
                varint_len(id).saturating_add(payload.len()),
            );
        }
        Ok(())
    }

    /// Read one frame, distinguishing an idle read timeout (no bytes consumed)
    /// from a peer close and from a real error. A timeout mid-frame is an error:
    /// the stream is desynchronised and cannot continue.
    fn read_frame_raw(&mut self) -> Result<FrameRead, ClientError> {
        if self.closed {
            return Ok(FrameRead::Closed);
        }
        let (result, consumed, cipher) = {
            let mut reader = ClientReader {
                stream: &mut self.stream,
                cipher: self.inbound.take(),
                consumed: 0,
            };
            let result = read_frame(&mut reader, &self.codec);
            (result, reader.consumed, reader.cipher)
        };
        self.inbound = cipher;
        match result {
            Ok(frame) => {
                let state = self.state;
                if let Some(tap) = &mut self.tap {
                    tap.record(Direction::Clientbound, state, frame.id, &frame.payload)?;
                }
                if let Some(metrics) = &mut self.metrics {
                    metrics.record(
                        Direction::Clientbound,
                        state,
                        frame.id,
                        varint_len(frame.id).saturating_add(frame.payload.len()),
                    );
                }
                Ok(FrameRead::Frame(frame))
            }
            Err(FrameError::Io { kind, .. })
                if matches!(kind, io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut)
                    && consumed == 0 =>
            {
                Ok(FrameRead::Timeout)
            }
            Err(FrameError::Io { kind, .. })
                if matches!(
                    kind,
                    io::ErrorKind::UnexpectedEof
                        | io::ErrorKind::ConnectionReset
                        | io::ErrorKind::ConnectionAborted
                        | io::ErrorKind::BrokenPipe
                ) =>
            {
                self.closed = true;
                Ok(FrameRead::Closed)
            }
            Err(err) => Err(ClientError::Frame(err)),
        }
    }

    /// One blocking frame read for the phase drivers: an idle timeout or a
    /// closed peer becomes an error, because the driver has a deadline.
    fn read_frame_blocking(&mut self) -> Result<Frame, ClientError> {
        match self.read_frame_raw()? {
            FrameRead::Frame(frame) => Ok(frame),
            FrameRead::Timeout => Err(ClientError::Timeout { after: self.timeout }),
            FrameRead::Closed => Err(ClientError::Disconnected {
                reason: "connection closed by server".to_string(),
            }),
        }
    }

    /// Decode one play frame, run its side effects (keep-alive reply, join
    /// bookkeeping, compression switch), queue its event and dispatch it.
    fn handle_play_frame(&mut self, frame: Frame) -> Result<(), ClientError> {
        let packet = ClientboundPacket::decode(frame.id, &frame.payload)?;
        match &packet {
            ClientboundPacket::KeepAlive { id } => {
                let id = *id;
                if let Some(metrics) = &mut self.metrics {
                    metrics.start_rtt(LatencyKind::KeepAlive, i64::from(id));
                }
                self.send_play(&ServerboundPacket::KeepAlive { id })?;
                if let Some(metrics) = &mut self.metrics {
                    metrics.finish_rtt(LatencyKind::KeepAlive, i64::from(id));
                }
                self.events.push(ClientEvent::KeepAlive { id });
            }
            ClientboundPacket::JoinGame(join) => {
                let info = self.login.clone().unwrap_or(LoginInfo {
                    uuid: String::new(),
                    username: String::new(),
                });
                let joined = Joined {
                    uuid: info.uuid,
                    username: info.username,
                    entity_id: join.entity_id,
                    gamemode: join.gamemode,
                    dimension: join.dimension,
                };
                self.events.push(ClientEvent::Joined {
                    entity_id: joined.entity_id,
                    gamemode: joined.gamemode,
                    dimension: joined.dimension,
                });
                self.joined = Some(joined);
            }
            ClientboundPacket::Chat { json, .. } => {
                self.events.push(ClientEvent::Chat { json: json.clone() });
            }
            ClientboundPacket::Disconnect { json } => {
                let reason = chat_plain(json);
                self.closed = true;
                self.events.push(ClientEvent::Disconnected { reason });
            }
            ClientboundPacket::SetCompression { threshold } => {
                self.codec.apply_compression(*threshold);
            }
            other => self.events.push(ClientEvent::Packet { id: other.id() }),
        }
        if let Some(callback) = &mut self.callback {
            callback(&packet);
        }
        Ok(())
    }
}

enum FrameRead {
    Frame(Frame),
    Timeout,
    Closed,
}

/// A socket read that decrypts with the connection's CFB8 state and counts the
/// bytes it consumed, so an idle timeout can be told from a mid-frame one.
struct ClientReader<'a> {
    stream: &'a mut TcpStream,
    cipher: Option<Cfb8>,
    consumed: u64,
}

impl Read for ClientReader<'_> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let read = self.stream.read(buf)?;
        if let Some(cipher) = &mut self.cipher {
            cipher.process(&mut buf[..read]);
        }
        self.consumed += read as u64;
        Ok(read)
    }
}

// ---------------------------------------------------------------------------
// High-level helpers
// ---------------------------------------------------------------------------

/// Server list ping for `addr` (`host:port` or a bare host), reusing
/// [`crate::status::ping`].
pub fn ping_server(addr: &str) -> Result<StatusInfo, ClientError> {
    let (host, port) = split_addr(addr)?;
    crate::status::ping(&host, port, DEFAULT_TIMEOUT).map_err(ClientError::Status)
}

/// Connect, log in offline (accepting the encryption handshake) and wait for
/// `Join Game`. Returns the live client plus its join identity; queued events
/// (including [`ClientEvent::Joined`]) are waiting on the client.
pub fn login_offline(addr: &str, username: &str) -> Result<(TcpClient, Joined), ClientError> {
    let mut client = TcpClient::connect_addr(addr, DEFAULT_TIMEOUT)?;
    client.handshake(NextState::Login)?;
    client.login_start(username)?;
    let _info = client.finish_login(true)?;
    let joined = client.wait_for_join(DEFAULT_TIMEOUT)?;
    Ok((client, joined))
}

/// Log in to `addr` and return an event iterator that runs for `duration`,
/// answering keep-alives as it reads. The iterator yields a final
/// [`ClientEvent::Timeout`] when the window expires.
pub fn join_world(
    addr: &str,
    username: &str,
    duration: Duration,
) -> Result<EventStream, ClientError> {
    let (client, _joined) = login_offline(addr, username)?;
    Ok(EventStream::new(client, duration))
}

/// An iterator over a joined world's events for a fixed window.
pub struct EventStream {
    client: TcpClient,
    deadline: Instant,
    finished: bool,
}

impl EventStream {
    pub fn new(client: TcpClient, duration: Duration) -> Self {
        let deadline = Instant::now()
            .checked_add(duration)
            .unwrap_or_else(|| Instant::now() + Duration::from_secs(365 * 24 * 60 * 60));
        Self {
            client,
            deadline,
            finished: false,
        }
    }

    pub fn client(&self) -> &TcpClient {
        &self.client
    }

    pub fn client_mut(&mut self) -> &mut TcpClient {
        &mut self.client
    }

    /// Stop early and disconnect.
    pub fn finish(&mut self) {
        self.finished = true;
        self.client.disconnect();
    }
}

impl Iterator for EventStream {
    type Item = ClientEvent;

    fn next(&mut self) -> Option<ClientEvent> {
        loop {
            if self.finished {
                return None;
            }
            if let Some(event) = self.client.pop_event() {
                return Some(self.classify(event));
            }
            let remaining = self.deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                self.finished = true;
                self.client.disconnect();
                return Some(ClientEvent::Timeout);
            }
            let poll = remaining.min(POLL_INTERVAL);
            if self.client.stream.set_read_timeout(Some(poll)).is_err() {
                self.finished = true;
                return Some(ClientEvent::Error {
                    message: "failed to set the read timeout".to_string(),
                });
            }
            match self.client.next_event() {
                // An idle poll is not an event while the window is open.
                Ok(ClientEvent::Timeout) => continue,
                Ok(event) => return Some(self.classify(event)),
                Err(ClientError::Closed) => {
                    self.finished = true;
                    return None;
                }
                Err(err) => {
                    self.finished = true;
                    return Some(ClientEvent::Error {
                        message: err.to_string(),
                    });
                }
            }
        }
    }
}

impl EventStream {
    fn classify(&mut self, event: ClientEvent) -> ClientEvent {
        if matches!(event, ClientEvent::Disconnected { .. }) {
            self.finished = true;
        }
        event
    }
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

/// Split `host:port`, `[v6]:port` or a bare host (default 25565).
fn split_addr(addr: &str) -> Result<(String, u16), ClientError> {
    let addr = addr.trim();
    if addr.is_empty() {
        return Err(ClientError::InvalidAddress {
            addr: addr.to_string(),
        });
    }
    if let Ok(socket) = addr.parse::<SocketAddr>() {
        return Ok((socket.ip().to_string(), socket.port()));
    }
    if let Some((host, port)) = addr.rsplit_once(':') {
        // A bare IPv6 literal also contains ':', so only split when the host
        // part is not itself colon-separated.
        if !host.is_empty() && !host.contains(':') {
            let port = port.parse::<u16>().map_err(|_| ClientError::InvalidAddress {
                addr: addr.to_string(),
            })?;
            return Ok((host.to_string(), port));
        }
    }
    Ok((addr.to_string(), DEFAULT_PORT))
}

fn clamp_timeout(timeout: Duration) -> Duration {
    timeout.max(MIN_TIMEOUT)
}

fn nonce() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|elapsed| elapsed.as_millis() as i64)
        .unwrap_or(0)
}

/// Flatten a chat component to plain text; a non-JSON reason is kept as-is.
fn chat_plain(json: &str) -> String {
    match serde_json::from_str::<serde_json::Value>(json) {
        Ok(value) => crate::status::motd_plain(&value),
        Err(_) => json.to_string(),
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn event_queue_is_bounded_and_drops_the_oldest() {
        let mut queue = EventQueue::with_capacity(2);
        queue.push(ClientEvent::Connected);
        queue.push(ClientEvent::Timeout);
        queue.push(ClientEvent::KeepAlive { id: 1 });
        assert_eq!(queue.len(), 2);
        assert_eq!(queue.dropped(), 1);
        assert_eq!(queue.pop(), Some(ClientEvent::Timeout));
        assert_eq!(queue.pop(), Some(ClientEvent::KeepAlive { id: 1 }));
        assert_eq!(queue.pop(), None);
    }

    #[test]
    fn event_queue_capacity_zero_still_holds_one() {
        let mut queue = EventQueue::with_capacity(0);
        assert_eq!(queue.capacity(), 1);
        queue.push(ClientEvent::Connected);
        assert_eq!(queue.len(), 1);
    }

    #[test]
    fn split_addr_accepts_host_port_and_bare_host() {
        assert_eq!(
            split_addr("127.0.0.1:25599").unwrap(),
            ("127.0.0.1".to_string(), 25599)
        );
        assert_eq!(
            split_addr("example.net").unwrap(),
            ("example.net".to_string(), DEFAULT_PORT)
        );
        assert_eq!(
            split_addr("[::1]:1234").unwrap(),
            ("::1".to_string(), 1234)
        );
        assert_eq!(split_addr("::1").unwrap(), ("::1".to_string(), DEFAULT_PORT));
        assert!(matches!(
            split_addr("host:notaport"),
            Err(ClientError::InvalidAddress { .. })
        ));
        assert!(matches!(
            split_addr("   "),
            Err(ClientError::InvalidAddress { .. })
        ));
    }

    #[test]
    fn timeouts_are_clamped_to_a_valid_socket_value() {
        assert_eq!(clamp_timeout(Duration::ZERO), MIN_TIMEOUT);
        assert_eq!(
            clamp_timeout(Duration::from_millis(250)),
            Duration::from_millis(250)
        );
    }

    #[test]
    fn chat_plain_flattens_components_and_keeps_garbage() {
        assert_eq!(chat_plain(r#"{"text":"bye","color":"red"}"#), "bye");
        assert_eq!(chat_plain("not json"), "not json");
    }
}
