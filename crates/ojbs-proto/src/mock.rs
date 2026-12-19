//! A minimal 1.8.9 (protocol 47) mock Minecraft server.
//!
//! Enough of the vanilla conversation for a client or the agent to be exercised
//! without a real server:
//!
//! 1. **Status** - the server list ping: handshake, status request, the JSON
//!    response (version, players, MOTD, optional favicon), then the ping/pong
//!    round trip. The connection closes after the pong.
//! 2. **Login** - `Login Start`, then `Encryption Request` (fixed RSA-1024 test
//!    keypair, random 4-byte verify token), `Encryption Response` decrypted and
//!    checked, AES-128/CFB8 enabled on both directions from the shared secret
//!    (IV = key = shared secret, as in vanilla 1.8), optional `Set Compression`
//!    and `Login Success`. Offline by default: any well-formed response is
//!    accepted and the UUID is derived from the username (or `--uuid`). With
//!    `--online` the joinServer hash is checked against the Mojang session
//!    server (`--session-server` overrides the base URL for tests) and a
//!    failed or unreachable verification sends an encrypted `Login Disconnect`.
//!    Every later frame in both directions goes through the active cipher and
//!    the negotiated zlib threshold.
//! 3. **Play** - `Join Game`, `Spawn Position`, one flat chunk column and
//!    `Player Position And Look`, then the scripted traffic: a `REGISTER`
//!    exchange, Apollo fixtures on `lunar:apollo`, chat lines, and an optional
//!    keep-alive loop. The server reads movement, chat, plugin messages and
//!    keep-alive replies until the peer goes away.
//!
//! Bounds are the same ones the rest of the crate lives by: frames are capped
//! by [`MAX_PACKET_SIZE`](crate::frame::MAX_PACKET_SIZE) before allocation, a
//! timeout mid-frame closes the connection (the bytes already read are gone),
//! and a hostile handshake or frame is refused without touching the socket
//! again. Every connection is one thread pair (reader + writer) with ordered
//! teardown; [`MockHandle::shutdown`] joins both.

use std::io::{ErrorKind, Read, Write};
use std::net::{IpAddr, Ipv4Addr, Shutdown, SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use crate::crypto::{
    constant_time_eq, minecraft_server_hash, random_verify_token, test_private_key_decrypt,
    test_public_key_der, Cfb8,
};
use crate::frame::{read_frame, Frame, FrameCodec, FrameError, MAX_PACKET_SIZE};
use crate::packet::{Direction, NextState, Packet, State, PROTOCOL_VERSION};
use crate::play::{
    ChatPosition, ChunkColumn, ChunkData, ChunkSection, ClientboundPacket, JoinGame,
    ServerboundPacket, CHUNK_SECTION_BLOCKS,
};
use crate::varint::{BlockPos, Writer};

mod apollo;

pub use apollo::{
    ApolloFixture, FIXTURE_NAMES, CHANNEL as APOLLO_CHANNEL, JSON_CHANNEL as APOLLO_JSON_CHANNEL,
    LEGACY_CHANNEL as APOLLO_LEGACY_CHANNEL, REGISTER_CHANNEL,
};

/// Clientbound play `Spawn Position` (0x05), not modelled by [`crate::play`].
const SPAWN_POSITION_ID: i32 = 0x05;
/// The flat floor is four blocks tall: bedrock, two dirt, grass.
const FLOOR_TOP: i32 = 4;
/// How long login waits for a slow client (RSA handshake + online lookup).
const LOGIN_READ_TIMEOUT: Duration = Duration::from_secs(5);
/// Default mock port: away from the real-server default 25565.
pub const MOCK_PORT: u16 = 25599;
/// Default zlib threshold sent in `Set Compression` (vanilla's 256 bytes).
pub const DEFAULT_COMPRESSION_THRESHOLD: i32 = 256;
/// Mojang's session server base URL used when `--online` is set.
pub const DEFAULT_SESSION_SERVER: &str = "https://sessionserver.mojang.com";

/// Settings for one mock server.
#[derive(Debug, Clone)]
pub struct MockConfig {
    pub bind: IpAddr,
    pub port: u16,
    pub motd: String,
    /// `data:image/png;base64,...`, sent as-is in the status JSON.
    pub favicon: Option<String>,
    pub max_players: u8,
    pub online_players: i32,
    pub gamemode: u8,
    pub difficulty: u8,
    pub level_type: String,
    pub entity_id: i32,
    /// Player position the client is placed at; the chunk floor is at [`FLOOR_TOP`].
    pub spawn: [f64; 3],
    /// Apollo fixtures pushed on `lunar:apollo` after join, in order.
    pub apollo_fixtures: Vec<ApolloFixture>,
    /// Chat lines pushed after the Apollo fixtures, in order.
    pub chat: Vec<String>,
    pub keep_alive: bool,
    pub keep_alive_interval: Duration,
    /// Delay between scripted packets after join.
    pub script_delay: Duration,
    pub read_timeout: Duration,
    pub write_timeout: Duration,
    /// Concurrent connection cap; further connections are closed on accept.
    pub max_connections: usize,
    /// Per-connection logging to stdout.
    pub verbose: bool,
    /// Verify the joinServer hash against `session_server` instead of accepting
    /// the decrypted shared secret unconditionally.
    pub online: bool,
    /// Override the username sent back in `Login Success` (and used for the
    /// offline UUID when `uuid` is not set).
    pub username: Option<String>,
    /// Override the UUID sent back in `Login Success` (dashed, 36 chars).
    pub uuid: Option<String>,
    /// `Set Compression` threshold. `Some(256)` by default; `None` skips the
    /// packet entirely; a negative `Some(n)` disables compression the way
    /// 1.8 treats it (the packet is still sent with `n`).
    pub compression_threshold: Option<i32>,
    /// Base URL for the `hasJoined` check when `online` is true.
    pub session_server: String,
}

impl Default for MockConfig {
    fn default() -> Self {
        Self {
            bind: IpAddr::V4(Ipv4Addr::LOCALHOST),
            port: MOCK_PORT,
            motd: "ojbs mock server".to_string(),
            favicon: None,
            max_players: 20,
            online_players: 0,
            gamemode: 1,
            difficulty: 1,
            level_type: "flat".to_string(),
            entity_id: 1,
            spawn: [0.5, f64::from(FLOOR_TOP), 0.5],
            apollo_fixtures: Vec::new(),
            chat: Vec::new(),
            keep_alive: true,
            keep_alive_interval: Duration::from_secs(2),
            script_delay: Duration::from_millis(100),
            read_timeout: Duration::from_millis(50),
            write_timeout: Duration::from_secs(5),
            max_connections: 16,
            verbose: false,
            online: false,
            username: None,
            uuid: None,
            compression_threshold: Some(DEFAULT_COMPRESSION_THRESHOLD),
            session_server: DEFAULT_SESSION_SERVER.to_string(),
        }
    }
}

/// Counters shared by every connection of one mock server.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MockStats {
    pub connections: usize,
    pub refused_connections: usize,
    pub handshakes: usize,
    pub status_pings: usize,
    pub logins: usize,
    pub keep_alives_sent: usize,
    pub keep_alives_answered: usize,
    /// Last keep-alive id the client echoed.
    pub last_keep_alive: Option<i32>,
    pub plugin_messages_received: usize,
    pub chat_received: usize,
    pub positions_received: usize,
    /// Chunk Data packets written.
    pub chunks_sent: usize,
    /// Known-id packets whose payload did not decode.
    pub malformed_received: usize,
    /// Login handshakes that reached a decrypted `Encryption Response`.
    pub encryptions: usize,
    /// `Encryption Response` packets rejected (bad padding, token, key size).
    pub rejected_encryptions: usize,
    /// `--online` joinServer checks that returned a profile.
    pub online_verified: usize,
}

/// A running mock server, bound to an ephemeral or chosen port.
pub struct MockHandle {
    addr: SocketAddr,
    shutdown: Arc<AtomicBool>,
    stats: Arc<Mutex<MockStats>>,
    accept: Option<JoinHandle<()>>,
    connections: Arc<Mutex<Vec<JoinHandle<()>>>>,
}

impl MockHandle {
    /// The address the listener actually bound (port 0 resolves to a real one).
    pub fn addr(&self) -> SocketAddr {
        self.addr
    }

    pub fn port(&self) -> u16 {
        self.addr.port()
    }

    /// A snapshot of the counters.
    pub fn stats(&self) -> MockStats {
        self.stats.lock().map(|stats| stats.clone()).unwrap_or_default()
    }

    /// Stop accepting, then join every connection thread.
    pub fn shutdown(&mut self) {
        self.shutdown.store(true, Ordering::SeqCst);
        if let Some(accept) = self.accept.take() {
            let _ = accept.join();
        }
        let handles: Vec<JoinHandle<()>> = self
            .connections
            .lock()
            .map(|mut connections| connections.drain(..).collect())
            .unwrap_or_default();
        for handle in handles {
            let _ = handle.join();
        }
    }
}

impl Drop for MockHandle {
    fn drop(&mut self) {
        self.shutdown();
    }
}

/// Bind and start a mock server in the background.
pub fn spawn(config: MockConfig) -> std::io::Result<MockHandle> {
    let listener = TcpListener::bind(SocketAddr::new(config.bind, config.port))?;
    let addr = listener.local_addr()?;
    listener.set_nonblocking(true)?;
    let shared = Shared::new(config);
    let connections: ConnectionRegistry = Arc::new(Mutex::new(Vec::new()));
    let shutdown = shared.shutdown.clone();
    let stats = shared.stats.clone();
    let verbose = shared.config.verbose;
    let accept = {
        let connections = connections.clone();
        thread::spawn(move || accept_nonblocking(listener, shared, connections))
    };
    if verbose {
        println!("[mock] listening on {addr}");
    }
    Ok(MockHandle {
        addr,
        shutdown,
        stats,
        accept: Some(accept),
        connections,
    })
}

/// Bind and serve forever (the CLI path).
pub fn serve(config: MockConfig) -> std::io::Result<()> {
    let listener = TcpListener::bind(SocketAddr::new(config.bind, config.port))?;
    let addr = listener.local_addr()?;
    let shared = Shared::new(config);
    if shared.config.verbose {
        println!("[mock] listening on {addr}");
    }
    let connections: ConnectionRegistry = Arc::new(Mutex::new(Vec::new()));
    loop {
        match listener.accept() {
            Ok((stream, peer)) => {
                let _ = stream.set_nonblocking(false);
                log(&shared.config, format!("accept {peer}"));
                spawn_connection(stream, &shared, &connections);
            }
            Err(err) if err.kind() == ErrorKind::Interrupted => continue,
            Err(err) => return Err(err),
        }
    }
}

type ConnectionRegistry = Arc<Mutex<Vec<JoinHandle<()>>>>;

#[derive(Clone)]
struct Shared {
    config: Arc<MockConfig>,
    shutdown: Arc<AtomicBool>,
    stats: Arc<Mutex<MockStats>>,
}

impl Shared {
    fn new(config: MockConfig) -> Self {
        Self {
            config: Arc::new(config),
            shutdown: Arc::new(AtomicBool::new(false)),
            stats: Arc::new(Mutex::new(MockStats::default())),
        }
    }

    fn stopped(&self) -> bool {
        self.shutdown.load(Ordering::SeqCst)
    }

    fn stat(&self, update: impl FnOnce(&mut MockStats)) {
        if let Ok(mut stats) = self.stats.lock() {
            update(&mut stats);
        }
    }
}

fn accept_nonblocking(
    listener: TcpListener,
    shared: Shared,
    connections: ConnectionRegistry,
) {
    while !shared.stopped() {
        match listener.accept() {
            Ok((stream, peer)) => {
                let _ = stream.set_nonblocking(false);
                log(&shared.config, format!("accept {peer}"));
                spawn_connection(stream, &shared, &connections);
            }
            Err(err) if err.kind() == ErrorKind::WouldBlock => {
                thread::sleep(Duration::from_millis(2));
            }
            Err(err) if err.kind() == ErrorKind::Interrupted => {}
            Err(err) => {
                log(&shared.config, format!("accept failed: {err}"));
                break;
            }
        }
    }
}

fn spawn_connection(stream: TcpStream, shared: &Shared, connections: &ConnectionRegistry) {
    let active = connections
        .lock()
        .map(|mut handles| {
            handles.retain(|handle| !handle.is_finished());
            handles.len()
        })
        .unwrap_or(0);
    if active >= shared.config.max_connections {
        shared.stat(|stats| stats.refused_connections += 1);
        log(
            &shared.config,
            format!("refused connection: {active} already open (cap {})", shared.config.max_connections),
        );
        drop(stream);
        return;
    }
    shared.stat(|stats| stats.connections += 1);
    let connection = shared.clone();
    let handle = thread::spawn(move || handle_client(stream, connection));
    if let Ok(mut handles) = connections.lock() {
        handles.push(handle);
    }
}

fn log(config: &MockConfig, message: impl AsRef<str>) {
    if config.verbose {
        println!("[mock] {}", message.as_ref());
    }
}

// ---------------------------------------------------------------------------
// Connection
// ---------------------------------------------------------------------------

/// Serverbound byte stream: counts wire bytes and decrypts once the handshake
/// switches the connection to AES-128/CFB8.
struct InStream {
    inner: CountingReader<TcpStream>,
    cipher: Option<Cfb8>,
}

impl InStream {
    fn consumed(&self) -> u64 {
        self.inner.consumed
    }
}

impl Read for InStream {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let read = self.inner.read(buf)?;
        if let Some(cipher) = &mut self.cipher {
            cipher.process(&mut buf[..read]);
        }
        Ok(read)
    }
}

/// Clientbound byte stream: encrypts with AES-128/CFB8 once the handshake
/// switches encryption on. The writer thread gets its own clone plus a clone of
/// the cipher state at the split point, so both sides of the socket stay in step.
struct OutStream {
    stream: TcpStream,
    cipher: Option<Cfb8>,
}

impl Write for OutStream {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        match &mut self.cipher {
            Some(cipher) => {
                let mut encrypted = buf.to_vec();
                cipher.process(&mut encrypted);
                self.stream.write_all(&encrypted)?;
            }
            None => self.stream.write_all(buf)?,
        }
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.stream.flush()
    }
}

fn handle_client(stream: TcpStream, shared: Shared) {
    let peer_ip = stream
        .peer_addr()
        .map(|addr| addr.ip().to_string())
        .unwrap_or_else(|_| "?".to_string());
    let peer = stream
        .peer_addr()
        .map(|addr| addr.to_string())
        .unwrap_or_else(|_| "?".to_string());
    let _ = stream.set_nodelay(true);
    let _ = stream.set_read_timeout(Some(shared.config.read_timeout));
    let _ = stream.set_write_timeout(Some(shared.config.write_timeout));

    let mut reader = InStream {
        inner: CountingReader {
            inner: match stream.try_clone() {
                Ok(clone) => clone,
                Err(err) => {
                    log(&shared.config, format!("{peer} clone failed: {err}"));
                    return;
                }
            },
            consumed: 0,
        },
        cipher: None,
    };
    let codec = FrameCodec::new();
    let mut stream = OutStream {
        stream,
        cipher: None,
    };

    let frame = match read_frame(&mut reader, &codec) {
        Ok(frame) => frame,
        Err(err) => {
            log(&shared.config, format!("{peer} handshake read failed: {err}"));
            return;
        }
    };
    let handshake = match Packet::decode(
        State::Handshake,
        Direction::Serverbound,
        frame.id,
        &frame.payload,
    ) {
        Ok(Packet::Handshake {
            protocol_version,
            server_address,
            server_port,
            next_state,
        }) => (protocol_version, server_address, server_port, next_state),
        Ok(other) => {
            log(&shared.config, format!("{peer} expected handshake, got {other:?}"));
            return;
        }
        Err(err) => {
            // Hostile or truncated handshake: close without another write.
            log(&shared.config, format!("{peer} bad handshake: {err}"));
            return;
        }
    };
    shared.stat(|stats| stats.handshakes += 1);
    log(
        &shared.config,
        format!(
            "{peer} handshake protocol={} address={}:{} next={:?}",
            handshake.0, handshake.1, handshake.2, handshake.3
        ),
    );

    match handshake.3 {
        NextState::Status => handle_status(&mut stream, &mut reader, &codec, &shared, &peer),
        NextState::Login => handle_login(stream, reader, codec, shared, peer, peer_ip),
    }
}

fn handle_status(
    stream: &mut OutStream,
    reader: &mut InStream,
    codec: &FrameCodec,
    shared: &Shared,
    peer: &str,
) {
    let frame = match read_frame(reader, codec) {
        Ok(frame) => frame,
        Err(err) => {
            log(&shared.config, format!("{peer} status request failed: {err}"));
            return;
        }
    };
    match Packet::decode(State::Status, Direction::Serverbound, frame.id, &frame.payload) {
        Ok(Packet::StatusRequest) => {}
        Ok(other) => {
            log(&shared.config, format!("{peer} expected status request, got {other:?}"));
            return;
        }
        Err(err) => {
            log(&shared.config, format!("{peer} bad status request: {err}"));
            return;
        }
    }

    if let Err(err) = send_packet(
        stream,
        codec,
        &Packet::StatusResponse {
            json: status_json(&shared.config),
        },
    ) {
        log(&shared.config, format!("{peer} status response failed: {err}"));
        return;
    }

    // The ping is optional: a client may read the status and hang up.
    let frame = match read_frame(reader, codec) {
        Ok(frame) => frame,
        Err(FrameError::Io {
            kind: ErrorKind::UnexpectedEof | ErrorKind::ConnectionReset | ErrorKind::ConnectionAborted,
            ..
        }) => return,
        Err(err) => {
            log(&shared.config, format!("{peer} ping read failed: {err}"));
            return;
        }
    };
    match Packet::decode(State::Status, Direction::Serverbound, frame.id, &frame.payload) {
        Ok(Packet::Ping { payload }) => {
            if let Err(err) = send_packet(stream, codec, &Packet::Pong { payload }) {
                log(&shared.config, format!("{peer} pong failed: {err}"));
                return;
            }
            shared.stat(|stats| stats.status_pings += 1);
        }
        Ok(other) => log(&shared.config, format!("{peer} expected ping, got {other:?}")),
        Err(err) => log(&shared.config, format!("{peer} bad ping: {err}")),
    }
    let _ = stream.stream.shutdown(Shutdown::Both);
}

fn send_login_disconnect(stream: &mut OutStream, codec: &FrameCodec, reason: &str) {
    let _ = send_packet(
        stream,
        codec,
        &Packet::LoginDisconnect {
            reason: chat_component(reason),
        },
    );
}

fn handle_login(
    mut stream: OutStream,
    mut reader: InStream,
    mut codec: FrameCodec,
    shared: Shared,
    peer: String,
    peer_ip: String,
) {
    // The 50 ms play poll timeout is too tight for a client doing RSA in debug
    // builds or for the session server round trip; login gets a real timeout,
    // and read_play switches back once the join sequence is out.
    let _ = stream.stream.set_read_timeout(Some(LOGIN_READ_TIMEOUT));
    let _ = reader.inner.inner.set_read_timeout(Some(LOGIN_READ_TIMEOUT));
    let frame = match read_frame(&mut reader, &codec) {
        Ok(frame) => frame,
        Err(err) => {
            log(&shared.config, format!("{peer} login start read failed: {err}"));
            return;
        }
    };
    let name = match Packet::decode(State::Login, Direction::Serverbound, frame.id, &frame.payload) {
        Ok(Packet::LoginStart { name }) => name,
        Ok(other) => {
            log(&shared.config, format!("{peer} expected login start, got {other:?}"));
            return;
        }
        Err(err) => {
            log(&shared.config, format!("{peer} bad login start: {err}"));
            send_login_disconnect(&mut stream, &codec, "malformed login start");
            return;
        }
    };
    shared.stat(|stats| stats.logins += 1);

    // Encryption Request: empty server id (vanilla 1.8), fixed test RSA key,
    // fresh 4-byte verify token per connection.
    let verify_token = match random_verify_token() {
        Ok(token) => token,
        Err(err) => {
            log(&shared.config, format!("{peer} verify token failed: {err}"));
            return;
        }
    };
    let server_id = String::new();
    let public_key = test_public_key_der();
    if let Err(err) = send_packet(
        &mut stream,
        &codec,
        &Packet::EncryptionRequest {
            server_id: server_id.clone(),
            public_key: public_key.clone(),
            verify_token: verify_token.to_vec(),
        },
    ) {
        log(&shared.config, format!("{peer} encryption request failed: {err}"));
        return;
    }

    let frame = match read_frame(&mut reader, &codec) {
        Ok(frame) => frame,
        Err(err) => {
            log(&shared.config, format!("{peer} encryption response read failed: {err}"));
            return;
        }
    };
    let (encrypted_secret, encrypted_token) = match Packet::decode(
        State::Login,
        Direction::Serverbound,
        frame.id,
        &frame.payload,
    ) {
        Ok(Packet::EncryptionResponse {
            shared_secret,
            verify_token,
        }) => (shared_secret, verify_token),
        Ok(other) => {
            log(&shared.config, format!("{peer} expected encryption response, got {other:?}"));
            shared.stat(|stats| stats.rejected_encryptions += 1);
            send_login_disconnect(&mut stream, &codec, "malformed encryption response");
            return;
        }
        Err(err) => {
            log(&shared.config, format!("{peer} bad encryption response: {err}"));
            shared.stat(|stats| stats.rejected_encryptions += 1);
            send_login_disconnect(&mut stream, &codec, "malformed encryption response");
            return;
        }
    };

    // RSA PKCS#1 v1.5 decrypt both fields; any padding or length failure fails closed.
    let shared_secret = match test_private_key_decrypt(&encrypted_secret) {
        Ok(secret) if secret.len() == 16 => secret,
        Ok(_) => {
            log(&shared.config, format!("{peer} encryption response: shared secret is not 16 bytes"));
            shared.stat(|stats| stats.rejected_encryptions += 1);
            send_login_disconnect(&mut stream, &codec, "Invalid encryption response");
            return;
        }
        Err(err) => {
            log(&shared.config, format!("{peer} encryption response: shared secret decrypt failed: {err}"));
            shared.stat(|stats| stats.rejected_encryptions += 1);
            send_login_disconnect(&mut stream, &codec, "Invalid encryption response");
            return;
        }
    };
    let decrypted_token = match test_private_key_decrypt(&encrypted_token) {
        Ok(token) => token,
        Err(err) => {
            log(&shared.config, format!("{peer} encryption response: verify token decrypt failed: {err}"));
            shared.stat(|stats| stats.rejected_encryptions += 1);
            send_login_disconnect(&mut stream, &codec, "Invalid verify token");
            return;
        }
    };
    if !constant_time_eq(&decrypted_token, &verify_token) {
        log(&shared.config, format!("{peer} encryption response: verify token mismatch"));
        shared.stat(|stats| stats.rejected_encryptions += 1);
        send_login_disconnect(&mut stream, &codec, "Invalid verify token");
        return;
    }
    let mut key = [0u8; 16];
    key.copy_from_slice(&shared_secret);
    // Both directions use the shared secret as key and IV (1.8 behaviour).
    stream.cipher = Some(Cfb8::encryptor(&key, &key));
    reader.cipher = Some(Cfb8::decryptor(&key, &key));
    shared.stat(|stats| stats.encryptions += 1);
    log(&shared.config, format!("{peer} encryption enabled"));

    let mut username = shared.config.username.clone().unwrap_or_else(|| name.clone());
    let mut uuid = shared
        .config
        .uuid
        .clone()
        .unwrap_or_else(|| offline_uuid(&username));

    if shared.config.online {
        let server_hash = minecraft_server_hash(&server_id, &key, &public_key);
        match verify_online(&shared.config, &name, &server_hash, &peer_ip) {
            Ok(profile) => {
                if shared.config.username.is_none() {
                    username = profile.name;
                }
                if shared.config.uuid.is_none() {
                    uuid = profile.uuid;
                }
                shared.stat(|stats| stats.online_verified += 1);
                log(&shared.config, format!("{peer} online verified {username} uuid={uuid}"));
            }
            Err(detail) => {
                shared.stat(|stats| stats.rejected_encryptions += 1);
                log(&shared.config, format!("{peer} online verification failed: {detail}"));
                send_login_disconnect(&mut stream, &codec, "Failed to verify username!");
                return;
            }
        }
    }

    if let Some(threshold) = shared.config.compression_threshold {
        if let Err(err) = send_packet(&mut stream, &codec, &Packet::SetCompression { threshold }) {
            log(&shared.config, format!("{peer} set compression failed: {err}"));
            return;
        }
        codec.apply_compression(threshold);
        log(&shared.config, format!("{peer} compression threshold={threshold}"));
    }

    if let Err(err) = send_packet(
        &mut stream,
        &codec,
        &Packet::LoginSuccess {
            uuid: uuid.clone(),
            username: username.clone(),
        },
    ) {
        log(&shared.config, format!("{peer} login success failed: {err}"));
        return;
    }
    log(&shared.config, format!("{peer} login {username} uuid={uuid}"));

    if let Err(err) = send_join(&mut stream, &codec, &shared) {
        log(&shared.config, format!("{peer} join sequence failed: {err}"));
        return;
    }

    let control = Arc::new(StopFlag::new());
    let writer = {
        let control = control.clone();
        let shared = shared.clone();
        match stream.stream.try_clone() {
            Ok(writer_stream) => {
                let codec = codec.clone();
                let writer_stream = OutStream {
                    stream: writer_stream,
                    cipher: stream.cipher.clone(),
                };
                Some(thread::spawn(move || {
                    writer_loop(writer_stream, codec, shared, control)
                }))
            }
            Err(err) => {
                log(&shared.config, format!("{peer} writer clone failed: {err}"));
                None
            }
        }
    };

    let _ = reader
        .inner
        .inner
        .set_read_timeout(Some(shared.config.read_timeout));
    read_play(&mut reader, &codec, &shared);
    control.stop();
    if let Some(writer) = writer {
        let _ = writer.join();
    }
    let _ = stream.stream.shutdown(Shutdown::Both);
    log(&shared.config, format!("{peer} disconnected"));
}

struct OnlineProfile {
    uuid: String,
    name: String,
}

/// Ask the session server whether `username` joined with `server_hash`.
/// 200 returns the profile; 204, any other status, or a transport error is a
/// rejection (fail closed, never accept on a failed lookup).
fn verify_online(
    config: &MockConfig,
    username: &str,
    server_hash: &str,
    peer_ip: &str,
) -> Result<OnlineProfile, String> {
    let base = config.session_server.trim_end_matches('/');
    let url = format!(
        "{base}/session/minecraft/hasJoined?username={}&serverId={}&ip={}",
        percent_encode(username),
        percent_encode(server_hash),
        percent_encode(peer_ip)
    );
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(5))
        .timeout(Duration::from_secs(5))
        .build();
    let response = match agent.get(&url).call() {
        Ok(response) => response,
        Err(ureq::Error::Status(status, _)) => {
            return Err(format!("session server answered HTTP {status}"));
        }
        Err(ureq::Error::Transport(err)) => return Err(format!("session server unreachable: {err}")),
    };
    if response.status() != 200 {
        return Err(format!("session server answered HTTP {}", response.status()));
    }
    let body = response
        .into_string()
        .map_err(|err| format!("session server body: {err}"))?;
    let value: serde_json::Value =
        serde_json::from_str(&body).map_err(|err| format!("session server JSON: {err}"))?;
    let id = value
        .get("id")
        .and_then(|id| id.as_str())
        .ok_or_else(|| "session server profile has no id".to_string())?;
    let name = value
        .get("name")
        .and_then(|name| name.as_str())
        .ok_or_else(|| "session server profile has no name".to_string())?;
    let uuid = uuid_from_undashed(id).ok_or_else(|| format!("session server id {id:?} is not 32 hex"))?;
    Ok(OnlineProfile {
        uuid,
        name: name.to_string(),
    })
}

fn percent_encode(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for byte in value.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            out.push(byte as char);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

fn uuid_from_undashed(hex: &str) -> Option<String> {
    if hex.len() != 32 || !hex.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    let lower = hex.to_ascii_lowercase();
    Some(format!(
        "{}-{}-{}-{}-{}",
        &lower[0..8],
        &lower[8..12],
        &lower[12..16],
        &lower[16..20],
        &lower[20..32]
    ))
}

fn send_join(stream: &mut OutStream, codec: &FrameCodec, shared: &Shared) -> Result<(), String> {
    let config = &shared.config;
    send_packet(
        stream,
        codec,
        &ClientboundPacket::JoinGame(JoinGame {
            entity_id: config.entity_id,
            gamemode: config.gamemode,
            dimension: 0,
            difficulty: config.difficulty,
            max_players: config.max_players,
            level_type: config.level_type.clone(),
            reduced_debug_info: false,
        }),
    )?;

    // Spawn Position (0x05) is not modelled as a typed play packet.
    let mut position = Writer::new();
    position.write_position(BlockPos::new(
        config.spawn[0] as i32,
        config.spawn[1] as i32,
        config.spawn[2] as i32,
    ));
    send_raw(stream, codec, SPAWN_POSITION_ID, &position.into_inner())?;

    send_packet(stream, codec, &flat_chunk(0, 0)?)?;
    shared.stat(|stats| stats.chunks_sent += 1);

    send_packet(
        stream,
        codec,
        &ClientboundPacket::PlayerPositionLook {
            x: config.spawn[0],
            y: config.spawn[1],
            z: config.spawn[2],
            yaw: 0.0,
            pitch: 0.0,
            flags: 0,
        },
    )?;
    Ok(())
}

/// One chunk column with a four-block flat floor in section 0 (bedrock, two
/// dirt, grass); everything above is air and the biome is plains. The rest of
/// the column is empty, which is the whole world this mock needs.
fn flat_chunk(x: i32, z: i32) -> Result<ClientboundPacket, String> {
    let mut blocks = vec![0u16; CHUNK_SECTION_BLOCKS];
    for y in 0..u16::from(FLOOR_TOP as u8) {
        let state: u16 = match y {
            0 => 7 << 4,      // bedrock
            1 | 2 => 3 << 4,  // dirt
            _ => 2 << 4,      // grass
        };
        for z in 0..16usize {
            for x in 0..16usize {
                blocks[(usize::from(y) << 8) | (z << 4) | x] = state;
            }
        }
    }
    let section = ChunkSection {
        blocks,
        metadata: vec![0u8; 2048],
        block_light: vec![0u8; 2048],
        // Overworld: every section carries sky light. Full daylight.
        sky_light: Some(vec![0xffu8; 2048]),
    };
    let column = ChunkColumn {
        x,
        z,
        primary_bit_mask: 1,
        ground_up: true,
        sections: vec![(0, section)],
        biomes: Some([1u8; 256]), // plains
    };
    let data = ChunkData::from_column(&column, true).map_err(|err| err.to_string())?;
    Ok(ClientboundPacket::ChunkData(data))
}

// ---------------------------------------------------------------------------
// Scripted traffic (writer thread)
// ---------------------------------------------------------------------------

enum ScriptStep {
    Plugin {
        channel: String,
        payload: Vec<u8>,
        label: String,
    },
    Chat(String),
}

fn build_script(config: &MockConfig) -> std::collections::VecDeque<ScriptStep> {
    let mut script = std::collections::VecDeque::new();
    script.push_back(ScriptStep::Plugin {
        channel: REGISTER_CHANNEL.to_string(),
        payload: apollo::register_payload(),
        label: "channels".to_string(),
    });
    for fixture in &config.apollo_fixtures {
        script.push_back(ScriptStep::Plugin {
            channel: apollo::CHANNEL.to_string(),
            payload: fixture.encode(),
            label: fixture.label().to_string(),
        });
    }
    for line in &config.chat {
        script.push_back(ScriptStep::Chat(line.clone()));
    }
    script
}

/// `now + delay`, clamped when the sum would overflow an `Instant`.
///
/// The delays come from `--script-delay` (any `u64` millis) and
/// `--keep-alive-interval` (any non-negative `f64` seconds), so an absurd value
/// must saturate far in the future instead of panicking the connection thread.
fn deadline(now: Instant, delay: Duration) -> Instant {
    const FAR: Duration = Duration::from_secs(365 * 24 * 60 * 60);
    now.checked_add(delay)
        .unwrap_or_else(|| now.checked_add(FAR).unwrap_or(now))
}

fn writer_loop(
    mut stream: OutStream,
    codec: FrameCodec,
    shared: Shared,
    control: Arc<StopFlag>,
) {
    let mut script = build_script(&shared.config);
    let mut next_script = deadline(Instant::now(), shared.config.script_delay);
    let mut next_keep_alive = deadline(Instant::now(), shared.config.keep_alive_interval);
    let mut keep_alive_id: i32 = 1;

    while !control.is_stopped() && !shared.stopped() {
        let now = Instant::now();
        if !script.is_empty() && now >= next_script {
            let step = script.pop_front().expect("checked non-empty");
            if let Err(err) = send_step(&mut stream, &codec, &shared, &step) {
                log(&shared.config, format!("script step failed: {err}"));
                break;
            }
            next_script = deadline(now, shared.config.script_delay);
            continue;
        }
        if shared.config.keep_alive && now >= next_keep_alive {
            if let Err(err) = send_packet(
                &mut stream,
                &codec,
                &ClientboundPacket::KeepAlive { id: keep_alive_id },
            ) {
                log(&shared.config, format!("keep-alive failed: {err}"));
                break;
            }
            shared.stat(|stats| stats.keep_alives_sent += 1);
            keep_alive_id = keep_alive_id.wrapping_add(1);
            next_keep_alive = deadline(now, shared.config.keep_alive_interval);
            continue;
        }

        let mut wait = Duration::from_millis(25);
        if !script.is_empty() {
            wait = wait.min(next_script.saturating_duration_since(now));
        }
        if shared.config.keep_alive {
            wait = wait.min(next_keep_alive.saturating_duration_since(now));
        }
        control.wait_timeout(wait.max(Duration::from_millis(1)));
    }
}

fn send_step(
    stream: &mut OutStream,
    codec: &FrameCodec,
    shared: &Shared,
    step: &ScriptStep,
) -> Result<(), String> {
    match step {
        ScriptStep::Plugin {
            channel,
            payload,
            label,
        } => {
            send_packet(
                stream,
                codec,
                &ClientboundPacket::PluginMessage {
                    channel: channel.clone(),
                    data: payload.clone(),
                },
            )?;
            log(
                &shared.config,
                format!("out plugin {channel} {label} ({} bytes)", payload.len()),
            );
        }
        ScriptStep::Chat(line) => {
            send_packet(
                stream,
                codec,
                &ClientboundPacket::Chat {
                    json: chat_component(line),
                    position: ChatPosition::Chat,
                },
            )?;
            log(&shared.config, format!("out chat {line:?}"));
        }
    }
    Ok(())
}

fn read_play(reader: &mut InStream, codec: &FrameCodec, shared: &Shared) {
    loop {
        if shared.stopped() {
            return;
        }
        let before = reader.consumed();
        match read_frame(reader, codec) {
            Ok(frame) => handle_serverbound(frame, shared),
            Err(FrameError::Io {
                kind: ErrorKind::WouldBlock | ErrorKind::TimedOut,
                ..
            }) if reader.consumed() == before => continue,
            Err(FrameError::Io {
                kind: ErrorKind::UnexpectedEof | ErrorKind::ConnectionReset | ErrorKind::ConnectionAborted,
                ..
            }) => return,
            Err(err) => {
                // Oversized, malformed, or a timeout mid-frame: close.
                log(&shared.config, format!("frame refused: {err}"));
                return;
            }
        }
    }
}

fn handle_serverbound(frame: Frame, shared: &Shared) {
    match ServerboundPacket::decode(frame.id, &frame.payload) {
        Ok(ServerboundPacket::KeepAlive { id }) => {
            shared.stat(|stats| {
                stats.keep_alives_answered += 1;
                stats.last_keep_alive = Some(id);
            });
        }
        Ok(ServerboundPacket::Chat { message }) => {
            shared.stat(|stats| stats.chat_received += 1);
            log(&shared.config, format!("in chat {message:?}"));
        }
        Ok(ServerboundPacket::PluginMessage { channel, data }) => {
            shared.stat(|stats| stats.plugin_messages_received += 1);
            if channel == REGISTER_CHANNEL {
                let channels = String::from_utf8_lossy(&data).replace('\0', ",");
                log(&shared.config, format!("in REGISTER channels={channels}"));
            } else {
                log(
                    &shared.config,
                    format!("in plugin {channel} ({} bytes)", data.len()),
                );
            }
        }
        Ok(
            ServerboundPacket::Player { .. }
            | ServerboundPacket::PlayerPosition { .. }
            | ServerboundPacket::PlayerLook { .. }
            | ServerboundPacket::PlayerPositionLook { .. },
        ) => shared.stat(|stats| stats.positions_received += 1),
        Ok(_) => {}
        Err(err) => {
            shared.stat(|stats| stats.malformed_received += 1);
            log(&shared.config, format!("malformed play packet: {err}"));
        }
    }
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

/// `Chat Message` JSON: a plain text component.
fn chat_component(text: &str) -> String {
    serde_json::json!({ "text": text }).to_string()
}

fn status_json(config: &MockConfig) -> String {
    let mut value = serde_json::json!({
        "version": { "name": "1.8.9", "protocol": PROTOCOL_VERSION },
        "players": { "max": i32::from(config.max_players), "online": config.online_players },
        "description": { "text": config.motd },
    });
    if let Some(favicon) = &config.favicon {
        value["favicon"] = serde_json::Value::String(favicon.clone());
    }
    value.to_string()
}

/// A deterministic, well-formed UUID per name. Deliberately not Mojang's
/// offline UUID (`MD5("OfflinePlayer:" + name)`): this crate has no MD5 and a
/// mock only needs something stable and correctly shaped.
fn offline_uuid(name: &str) -> String {
    let mut high = 0xcbf2_9ce4_8422_2325u64;
    let mut low = 0x8422_2325_cbf2_9ce4u64;
    for byte in name.bytes() {
        high = (high ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3);
        low = (low ^ u64::from(byte))
            .wrapping_mul(0x0000_0100_0000_01b3)
            .rotate_left(7);
    }
    let mut bytes = [0u8; 16];
    bytes[..8].copy_from_slice(&high.to_be_bytes());
    bytes[8..].copy_from_slice(&low.to_be_bytes());
    bytes[6] = (bytes[6] & 0x0f) | 0x30; // version 3
    bytes[8] = (bytes[8] & 0x3f) | 0x80; // RFC 4122 variant
    format_uuid(&bytes)
}

fn format_uuid(bytes: &[u8; 16]) -> String {
    let mut out = String::with_capacity(36);
    for (index, byte) in bytes.iter().enumerate() {
        if matches!(index, 4 | 6 | 8 | 10) {
            out.push('-');
        }
        out.push_str(&format!("{byte:02x}"));
    }
    out
}

/// One packet type the mock knows how to put on the wire.
trait WirePacket {
    fn to_wire(&self) -> Result<(i32, Vec<u8>), String>;
}

impl WirePacket for Packet {
    fn to_wire(&self) -> Result<(i32, Vec<u8>), String> {
        let raw = self.encode().map_err(|err| err.to_string())?;
        Ok((raw.id, raw.payload))
    }
}

impl WirePacket for ClientboundPacket {
    fn to_wire(&self) -> Result<(i32, Vec<u8>), String> {
        Ok((self.id(), self.encode().map_err(|err| err.to_string())?))
    }
}

fn send_packet<T: WirePacket>(
    stream: &mut impl Write,
    codec: &FrameCodec,
    packet: &T,
) -> Result<(), String> {
    let (id, payload) = packet.to_wire()?;
    send_raw(stream, codec, id, &payload)
}

fn send_raw(
    stream: &mut impl Write,
    codec: &FrameCodec,
    id: i32,
    payload: &[u8],
) -> Result<(), String> {
    if payload.len() > MAX_PACKET_SIZE {
        return Err(format!("payload of {} bytes exceeds the frame cap", payload.len()));
    }
    let wire = codec.encode(id, payload).map_err(|err| err.to_string())?;
    stream.write_all(&wire).map_err(|err| err.to_string())
}

/// Counts bytes read, so a read timeout can be told apart from a timeout in the
/// middle of a frame (the latter must close the connection).
struct CountingReader<R> {
    inner: R,
    consumed: u64,
}

impl<R: Read> Read for CountingReader<R> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let read = self.inner.read(buf)?;
        self.consumed += read as u64;
        Ok(read)
    }
}

/// A one-way stop flag with a wakeable wait, used to end the writer thread as
/// soon as the reader is done instead of waiting out its next deadline.
struct StopFlag {
    flag: Mutex<bool>,
    wake: Condvar,
}

impl StopFlag {
    fn new() -> Self {
        Self {
            flag: Mutex::new(false),
            wake: Condvar::new(),
        }
    }

    fn stop(&self) {
        if let Ok(mut flag) = self.flag.lock() {
            *flag = true;
        }
        self.wake.notify_all();
    }

    fn is_stopped(&self) -> bool {
        self.flag.lock().map(|flag| *flag).unwrap_or(true)
    }

    fn wait_timeout(&self, timeout: Duration) {
        match self.flag.lock() {
            Ok(flag) => {
                let _ = self.wake.wait_timeout(flag, timeout);
            }
            Err(_) => thread::sleep(timeout),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::play::ChunkData;

    #[test]
    fn flat_chunk_is_a_standable_column() {
        let ClientboundPacket::ChunkData(data) = flat_chunk(0, 0).unwrap() else {
            panic!("expected chunk data");
        };
        assert!(data.ground_up);
        assert_eq!(data.primary_bit_mask, 1);
        let column = data.column(true).expect("overworld column parses");
        assert_eq!(column.sections.len(), 1);
        let (y, section) = &column.sections[0];
        assert_eq!(*y, 0);
        assert_eq!(section.blocks.len(), CHUNK_SECTION_BLOCKS);
        // Floor layers, top-down: grass at y=3, dirt below it, bedrock at y=0.
        assert_eq!(section.blocks[3 << 8], 2 << 4);
        assert_eq!(section.blocks[2 << 8], 3 << 4);
        assert_eq!(section.blocks[0], 7 << 4);
        // Above the floor: air.
        assert_eq!(section.blocks[4 << 8], 0);
        assert!(section.sky_light.is_some());
        assert_eq!(column.biomes, Some([1u8; 256]));
    }

    #[test]
    fn status_json_carries_the_motd_and_optional_favicon() {
        let mut config = MockConfig::default();
        config.motd = "bench open".into();
        let value: serde_json::Value = serde_json::from_str(&status_json(&config)).unwrap();
        assert_eq!(value["version"]["protocol"], 47);
        assert_eq!(value["description"]["text"], "bench open");
        assert!(value.get("favicon").is_none());

        config.favicon = Some("data:image/png;base64,AAAA".into());
        let value: serde_json::Value = serde_json::from_str(&status_json(&config)).unwrap();
        assert_eq!(value["favicon"], "data:image/png;base64,AAAA");
    }

    #[test]
    fn huge_deadlines_saturate_instead_of_panicking() {
        // --script-delay takes any u64 millis and --keep-alive-interval any
        // f64 seconds, so the interval can be larger than an Instant can hold.
        let now = Instant::now();
        assert!(deadline(now, Duration::MAX) >= now);
        assert!(deadline(now, Duration::from_millis(1)) >= now);
    }

    #[test]
    fn offline_uuid_is_stable_and_well_formed() {
        let one = offline_uuid("Tester");
        assert_eq!(one, offline_uuid("Tester"));
        assert_ne!(one, offline_uuid("Other"));
        assert_eq!(one.len(), 36);
        let parts: Vec<&str> = one.split('-').collect();
        assert_eq!(parts.iter().map(|part| part.len()).collect::<Vec<_>>(), [8, 4, 4, 4, 12]);
        assert_eq!(&parts[2][..1], "3");
        assert!(matches!(&parts[3][..1], "8" | "9" | "a" | "b"));
    }

    #[test]
    fn chunk_data_is_framed_within_the_cap() {
        let ClientboundPacket::ChunkData(ChunkData { data, .. }) = flat_chunk(0, 0).unwrap() else {
            panic!("expected chunk data");
        };
        assert!(data.len() < MAX_PACKET_SIZE);
    }

    #[test]
    fn script_lists_register_fixtures_then_chat() {
        let mut config = MockConfig::default();
        config.apollo_fixtures = vec![ApolloFixture::TeamUpdate, ApolloFixture::TitleDisplay];
        config.chat = vec!["one".into(), "two".into()];
        let script = build_script(&config);
        assert_eq!(script.len(), 5);
        assert!(matches!(&script[0], ScriptStep::Plugin { channel, .. } if channel == REGISTER_CHANNEL));
        assert!(matches!(&script[1], ScriptStep::Plugin { channel, .. } if channel == apollo::CHANNEL));
        assert!(matches!(&script[4], ScriptStep::Chat(line) if line == "two"));
    }
}
