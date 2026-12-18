//! WebSocket transport abstraction.
//!
//! [`WsTransport`] is the whole surface the Lunar socket code needs: connect,
//! send a binary frame, receive one frame with a timeout, change the read
//! timeout and close. Two implementations exist:
//!
//! - [`MockWsTransport`] (always available): scripted inbound frames, recorded
//!   outbound frames. Every state-machine test in this crate drives it.
//! - `NativeWsTransport` behind the `native-ws` feature: a real RFC 6455 client
//!   over `std::net::TcpStream`, with rustls for `wss://`.
//!
//! Timeouts mirror the client: 30 s to connect, 45 s for the handshake/auth
//! phase, 30 s cap on DNS with a single lookup in flight ([`DnsGate`]).

use std::fmt;

/// WebSocket connect timeout (the Java client passes `30000` ms).
pub const CONNECT_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(30);
/// Deadline for the handshake/auth phase.
pub const HANDSHAKE_DEADLINE: std::time::Duration = std::time::Duration::from_secs(45);
/// Hard cap on one DNS lookup.
pub const DNS_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(30);
/// Largest binary frame accepted or sent.
pub const MAX_FRAME_BYTES: usize = 8 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WsMessage {
    Binary(Vec<u8>),
    Text(String),
    Ping(Vec<u8>),
    Pong(Vec<u8>),
    Close { code: u16, reason: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WsError {
    /// The peer closed the socket, or it was never open.
    Closed,
    /// The read timed out.
    Timeout,
    /// A socket-level failure (message has no secrets).
    Transport(String),
    /// The peer violated the protocol or sent something we refuse.
    Protocol(String),
    /// A frame exceeded [`MAX_FRAME_BYTES`].
    TooLarge { limit: usize },
    /// A feature this build does not include.
    Unsupported(&'static str),
}

impl fmt::Display for WsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            WsError::Closed => write!(f, "WebSocket is closed"),
            WsError::Timeout => write!(f, "WebSocket read timed out"),
            WsError::Transport(detail) => write!(f, "WebSocket transport error: {detail}"),
            WsError::Protocol(detail) => write!(f, "WebSocket protocol error: {detail}"),
            WsError::TooLarge { limit } => {
                write!(f, "WebSocket frame is larger than {limit} bytes")
            }
            WsError::Unsupported(what) => write!(f, "WebSocket feature is not built: {what}"),
        }
    }
}

impl std::error::Error for WsError {}

pub type WsResult<T> = Result<T, WsError>;

/// The transport the Lunar sockets run on.
pub trait WsTransport {
    /// Opens the connection. Header names/values are sent as given (callers
    /// sanitize them; implementations still reject CR/LF).
    fn connect(
        &mut self,
        url: &str,
        headers: &[(String, String)],
        timeout: std::time::Duration,
    ) -> WsResult<()>;

    fn send_binary(&mut self, payload: &[u8]) -> WsResult<()>;

    /// Receives the next data frame, waiting at most `timeout`.
    fn recv(&mut self, timeout: std::time::Duration) -> WsResult<WsMessage>;

    fn set_read_timeout(&mut self, timeout: Option<std::time::Duration>) -> WsResult<()>;

    fn close(&mut self, code: u16, reason: &str) -> WsResult<()>;
}

// ---------------------------------------------------------------------------
// DNS: one lookup in flight, hard 30 s cap
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DnsError {
    /// Another lookup is still running: "Another AssetServer DNS lookup is already active".
    Busy,
    Timeout(std::time::Duration),
    Resolve(String),
}

impl fmt::Display for DnsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DnsError::Busy => write!(f, "Another AssetServer DNS lookup is already active"),
            DnsError::Timeout(cap) => write!(f, "DNS lookup did not finish within {}s", cap.as_secs()),
            DnsError::Resolve(detail) => write!(f, "DNS lookup failed: {detail}"),
        }
    }
}

impl std::error::Error for DnsError {}

/// Serialises DNS lookups and caps each one at a deadline.
///
/// The in-flight flag is released by the worker when the lookup really ends
/// (not when the waiter gives up), so a slow resolver cannot be joined by a
/// second thread after a timeout.
#[derive(Debug, Clone, Default)]
pub struct DnsGate {
    in_flight: std::sync::Arc<std::sync::atomic::AtomicBool>,
}

impl DnsGate {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn is_busy(&self) -> bool {
        self.in_flight.load(std::sync::atomic::Ordering::SeqCst)
    }

    pub fn resolve<F>(
        &self,
        timeout: std::time::Duration,
        resolve: F,
    ) -> Result<Vec<std::net::IpAddr>, DnsError>
    where
        F: FnOnce() -> std::io::Result<Vec<std::net::IpAddr>> + Send + 'static,
    {
        use std::sync::atomic::Ordering;
        if self
            .in_flight
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .is_err()
        {
            return Err(DnsError::Busy);
        }
        let flag = self.in_flight.clone();
        let (sender, receiver) = std::sync::mpsc::channel();
        std::thread::Builder::new()
            .name("ojbs-dns".to_string())
            .spawn(move || {
                let result = resolve().map_err(|error| error.to_string());
                flag.store(false, Ordering::SeqCst);
                let _ = sender.send(result);
            })
            .map_err(|error| {
                self.in_flight.store(false, Ordering::SeqCst);
                DnsError::Resolve(error.to_string())
            })?;
        match receiver.recv_timeout(timeout) {
            Ok(Ok(addresses)) => Ok(addresses),
            Ok(Err(detail)) => Err(DnsError::Resolve(detail)),
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => Err(DnsError::Timeout(timeout)),
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {
                Err(DnsError::Resolve("resolver thread ended without a result".to_string()))
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Mock transport
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MockConnect {
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub timeout: std::time::Duration,
}

#[derive(Debug, Default)]
pub struct MockWsState {
    pub connects: Vec<MockConnect>,
    pub sent: Vec<Vec<u8>>,
    pub closes: Vec<(u16, String)>,
    pub read_timeouts: Vec<Option<std::time::Duration>>,
    pub inbound: std::collections::VecDeque<WsResult<WsMessage>>,
    pub open: bool,
    pub fail_connect: Option<WsError>,
    pub fail_send: Option<WsError>,
}

/// Scripted transport for tests: no network, fully inspectable.
#[derive(Debug, Clone, Default)]
pub struct MockWsTransport {
    state: std::sync::Arc<std::sync::Mutex<MockWsState>>,
}

impl MockWsTransport {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn handle(&self) -> std::sync::Arc<std::sync::Mutex<MockWsState>> {
        self.state.clone()
    }

    fn with_state<T>(&self, f: impl FnOnce(&mut MockWsState) -> T) -> T {
        let mut state = self.state.lock().unwrap_or_else(|poison| poison.into_inner());
        f(&mut state)
    }

    /// Queues inbound frames (or errors) in order.
    pub fn script(&self, frames: impl IntoIterator<Item = WsResult<WsMessage>>) {
        self.with_state(|state| state.inbound.extend(frames));
    }

    pub fn push_inbound(&self, frame: WsResult<WsMessage>) {
        self.with_state(|state| state.inbound.push_back(frame));
    }

    pub fn fail_connect(&self, error: WsError) {
        self.with_state(|state| state.fail_connect = Some(error));
    }

    pub fn fail_send(&self, error: WsError) {
        self.with_state(|state| state.fail_send = Some(error));
    }

    pub fn sent(&self) -> Vec<Vec<u8>> {
        self.with_state(|state| state.sent.clone())
    }

    pub fn connects(&self) -> Vec<MockConnect> {
        self.with_state(|state| state.connects.clone())
    }

    pub fn closes(&self) -> Vec<(u16, String)> {
        self.with_state(|state| state.closes.clone())
    }

    pub fn read_timeouts(&self) -> Vec<Option<std::time::Duration>> {
        self.with_state(|state| state.read_timeouts.clone())
    }

    pub fn is_open(&self) -> bool {
        self.with_state(|state| state.open)
    }
}

impl WsTransport for MockWsTransport {
    fn connect(
        &mut self,
        url: &str,
        headers: &[(String, String)],
        timeout: std::time::Duration,
    ) -> WsResult<()> {
        self.with_state(|state| {
            if let Some(error) = state.fail_connect.clone() {
                return Err(error);
            }
            state.connects.push(MockConnect {
                url: url.to_string(),
                headers: headers.to_vec(),
                timeout,
            });
            state.open = true;
            Ok(())
        })
    }

    fn send_binary(&mut self, payload: &[u8]) -> WsResult<()> {
        self.with_state(|state| {
            if let Some(error) = state.fail_send.clone() {
                return Err(error);
            }
            if !state.open {
                return Err(WsError::Closed);
            }
            if payload.len() > MAX_FRAME_BYTES {
                return Err(WsError::TooLarge { limit: MAX_FRAME_BYTES });
            }
            state.sent.push(payload.to_vec());
            Ok(())
        })
    }

    fn recv(&mut self, _timeout: std::time::Duration) -> WsResult<WsMessage> {
        self.with_state(|state| {
            state
                .inbound
                .pop_front()
                .unwrap_or(Err(WsError::Timeout))
        })
    }

    fn set_read_timeout(&mut self, timeout: Option<std::time::Duration>) -> WsResult<()> {
        self.with_state(|state| {
            state.read_timeouts.push(timeout);
            Ok(())
        })
    }

    fn close(&mut self, code: u16, reason: &str) -> WsResult<()> {
        self.with_state(|state| {
            state.closes.push((code, reason.to_string()));
            state.open = false;
            Ok(())
        })
    }
}

// ---------------------------------------------------------------------------
// Native transport (feature `native-ws`)
// ---------------------------------------------------------------------------

#[cfg(feature = "native-ws")]
pub use native::NativeWsTransport;

#[cfg(feature = "native-ws")]
mod native {
    use super::*;
    use std::io::{Read, Write};
    use std::net::{SocketAddr, TcpStream, ToSocketAddrs};
    use std::time::{Duration, Instant};

    const WS_GUID: &str = "258EAFA5-E914-47DA-95CA-C5AB0DC85B11";
    const MAX_HANDSHAKE_BYTES: usize = 16 * 1024;

    enum WsStream {
        Plain(TcpStream),
        Tls(Box<rustls::StreamOwned<rustls::ClientConnection, TcpStream>>),
    }

    impl Read for WsStream {
        fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
            match self {
                WsStream::Plain(stream) => stream.read(buf),
                WsStream::Tls(stream) => stream.read(buf),
            }
        }
    }

    impl std::fmt::Debug for WsStream {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            match self {
                WsStream::Plain(_) => f.write_str("WsStream::Plain"),
                WsStream::Tls(_) => f.write_str("WsStream::Tls"),
            }
        }
    }

    impl Write for WsStream {
        fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
            match self {
                WsStream::Plain(stream) => stream.write(buf),
                WsStream::Tls(stream) => stream.write(buf),
            }
        }

        fn flush(&mut self) -> std::io::Result<()> {
            match self {
                WsStream::Plain(stream) => stream.flush(),
                WsStream::Tls(stream) => stream.flush(),
            }
        }
    }

    impl WsStream {
        fn set_read_timeout(&self, timeout: Option<Duration>) -> std::io::Result<()> {
            match self {
                WsStream::Plain(stream) => stream.set_read_timeout(timeout),
                WsStream::Tls(stream) => stream.sock.set_read_timeout(timeout),
            }
        }
    }

    #[derive(Debug)]
    struct WsUrl {
        secure: bool,
        host: String,
        port: u16,
        path: String,
    }

    fn parse_url(url: &str) -> WsResult<WsUrl> {
        let url = url.trim();
        let (secure, rest) = if let Some(rest) = url.strip_prefix("wss://") {
            (true, rest)
        } else if let Some(rest) = url.strip_prefix("ws://") {
            (false, rest)
        } else {
            return Err(WsError::Protocol("only ws:// and wss:// URLs are supported".to_string()));
        };
        if rest.chars().any(|c| c.is_whitespace() || c.is_control()) {
            return Err(WsError::Protocol("URL contains whitespace or control characters".to_string()));
        }
        let (authority, path) = match rest.find('/') {
            Some(index) => (&rest[..index], &rest[index..]),
            None => (rest, "/"),
        };
        if authority.is_empty() {
            return Err(WsError::Protocol("URL has no host".to_string()));
        }
        if authority.contains('@') {
            return Err(WsError::Protocol("URL userinfo is not supported".to_string()));
        }
        let (host, port) = if let Some(stripped) = authority.strip_prefix('[') {
            let end = stripped
                .find(']')
                .ok_or_else(|| WsError::Protocol("unterminated IPv6 literal".to_string()))?;
            let host = stripped[..end].to_string();
            let port = match &stripped[end + 1..] {
                "" => default_port(secure),
                rest => rest
                    .strip_prefix(':')
                    .and_then(|port| port.parse::<u16>().ok())
                    .ok_or_else(|| WsError::Protocol("invalid port".to_string()))?,
            };
            (host, port)
        } else if let Some((host, port)) = authority.rsplit_once(':') {
            let port = port
                .parse::<u16>()
                .map_err(|_| WsError::Protocol("invalid port".to_string()))?;
            (host.to_string(), port)
        } else {
            (authority.to_string(), default_port(secure))
        };
        if host.is_empty() {
            return Err(WsError::Protocol("URL has no host".to_string()));
        }
        Ok(WsUrl { secure, host, port, path: path.to_string() })
    }

    fn default_port(secure: bool) -> u16 {
        if secure {
            443
        } else {
            80
        }
    }

    fn io_error(error: std::io::Error) -> WsError {
        match error.kind() {
            std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut => WsError::Timeout,
            std::io::ErrorKind::UnexpectedEof
            | std::io::ErrorKind::ConnectionReset
            | std::io::ErrorKind::ConnectionAborted
            | std::io::ErrorKind::BrokenPipe
            | std::io::ErrorKind::NotConnected => WsError::Closed,
            _ => WsError::Transport(error.to_string()),
        }
    }

    /// RFC 6455 client over TCP/TLS.
    #[derive(Debug)]
    pub struct NativeWsTransport {
        stream: Option<WsStream>,
        read_timeout: Option<Duration>,
        dns: DnsGate,
        closed: bool,
    }

    impl Default for NativeWsTransport {
        fn default() -> Self {
            Self::new()
        }
    }

    impl NativeWsTransport {
        pub fn new() -> Self {
            Self { stream: None, read_timeout: None, dns: DnsGate::new(), closed: false }
        }

        fn stream(&mut self) -> WsResult<&mut WsStream> {
            self.stream.as_mut().ok_or(WsError::Closed)
        }

        fn connect_tcp(&self, url: &WsUrl, timeout: Duration) -> WsResult<TcpStream> {
            let deadline = Instant::now() + timeout;
            let addresses = match url.host.parse::<std::net::IpAddr>() {
                Ok(ip) => vec![ip],
                Err(_) => {
                    let host = url.host.clone();
                    let port = url.port;
                    self.dns
                        .resolve(timeout.min(DNS_TIMEOUT), move || {
                            (host.as_str(), port)
                                .to_socket_addrs()
                                .map(|iter| iter.map(|addr| addr.ip()).collect::<Vec<_>>())
                        })
                        .map_err(|error| WsError::Transport(error.to_string()))?
                }
            };
            if addresses.is_empty() {
                return Err(WsError::Transport("DNS returned no addresses".to_string()));
            }
            let mut last = None;
            for address in addresses {
                let remaining = deadline.saturating_duration_since(Instant::now());
                if remaining.is_zero() {
                    break;
                }
                match TcpStream::connect_timeout(&SocketAddr::new(address, url.port), remaining) {
                    Ok(stream) => {
                        let _ = stream.set_nodelay(true);
                        return Ok(stream);
                    }
                    Err(error) => last = Some(error),
                }
            }
            Err(WsError::Transport(match last {
                Some(error) => format!("could not connect: {error}"),
                None => "connect timeout".to_string(),
            }))
        }

        #[allow(deprecated)] // ring is the only offline crypto provider here; no PQ support
        fn wrap_tls(host: &str, tcp: TcpStream) -> WsResult<WsStream> {
            let mut roots = rustls::RootCertStore::empty();
            roots.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
            let provider = std::sync::Arc::new(rustls::crypto::ring::default_provider());
            let config = rustls::ClientConfig::builder_with_provider(provider)
                .with_safe_default_protocol_versions()
                .map_err(|error| WsError::Transport(error.to_string()))?
                .with_root_certificates(roots)
                .with_no_client_auth();
            let server_name = rustls::pki_types::ServerName::try_from(host.to_string())
                .map_err(|_| WsError::Protocol("invalid TLS server name".to_string()))?;
            let connection = rustls::ClientConnection::new(std::sync::Arc::new(config), server_name)
                .map_err(|error| WsError::Transport(error.to_string()))?;
            Ok(WsStream::Tls(Box::new(rustls::StreamOwned::new(connection, tcp))))
        }

        fn handshake(
            stream: &mut WsStream,
            url: &WsUrl,
            headers: &[(String, String)],
        ) -> WsResult<()> {
            let mut key_bytes = [0u8; 16];
            ring::rand::SecureRandom::fill(&ring::rand::SystemRandom::new(), &mut key_bytes)
                .map_err(|_| WsError::Transport("random source failed".to_string()))?;
            let key = base64::Engine::encode(
                &base64::engine::general_purpose::STANDARD,
                key_bytes,
            );
            let host_header = if url.port == default_port(url.secure) {
                url.host.clone()
            } else {
                format!("{}:{}", url.host, url.port)
            };
            let mut request = format!(
                "GET {} HTTP/1.1\r\nHost: {host_header}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: {key}\r\nSec-WebSocket-Version: 13\r\n",
                url.path
            );
            for (name, value) in headers {
                let name_ok = !name.is_empty()
                    && name
                        .chars()
                        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'));
                let value_ok = !value.contains(['\r', '\n']);
                if !name_ok || !value_ok {
                    return Err(WsError::Protocol("invalid header for WebSocket handshake".to_string()));
                }
                request.push_str(&format!("{name}: {value}\r\n"));
            }
            request.push_str("\r\n");
            stream.write_all(request.as_bytes()).map_err(io_error)?;
            stream.flush().map_err(io_error)?;

            let mut response = Vec::new();
            let mut buffer = [0u8; 1024];
            loop {
                let read = stream.read(&mut buffer).map_err(io_error)?;
                if read == 0 {
                    return Err(WsError::Closed);
                }
                response.extend_from_slice(&buffer[..read]);
                if response.windows(4).any(|window| window == b"\r\n\r\n") {
                    break;
                }
                if response.len() > MAX_HANDSHAKE_BYTES {
                    return Err(WsError::TooLarge { limit: MAX_HANDSHAKE_BYTES });
                }
            }
            let text = std::str::from_utf8(&response)
                .map_err(|_| WsError::Protocol("handshake response is not UTF-8".to_string()))?;
            let mut lines = text.split("\r\n");
            let status = lines.next().unwrap_or("");
            if !status.starts_with("HTTP/1.1 101") && !status.starts_with("HTTP/1.0 101") {
                return Err(WsError::Protocol(format!("unexpected handshake status: {status}")));
            }
            let mut upgrade = false;
            let mut connection = false;
            let mut accept = None;
            for line in lines {
                if line.is_empty() {
                    break;
                }
                if let Some((name, value)) = line.split_once(':') {
                    let value = value.trim();
                    match name.trim().to_ascii_lowercase().as_str() {
                        "upgrade" => upgrade = value.eq_ignore_ascii_case("websocket"),
                        "connection" => {
                            connection = value
                                .split(',')
                                .any(|token| token.trim().eq_ignore_ascii_case("upgrade"))
                        }
                        "sec-websocket-accept" => accept = Some(value.to_string()),
                        _ => {}
                    }
                }
            }
            let expected = {
                let mut data = key.into_bytes();
                data.extend_from_slice(WS_GUID.as_bytes());
                let digest = super::super::crypto::sha1(&data);
                base64::Engine::encode(&base64::engine::general_purpose::STANDARD, digest)
            };
            if !upgrade || !connection {
                return Err(WsError::Protocol("handshake response is not a WebSocket upgrade".to_string()));
            }
            if accept.as_deref() != Some(expected.as_str()) {
                return Err(WsError::Protocol("handshake accept key mismatch".to_string()));
            }
            Ok(())
        }

        fn write_frame(&mut self, opcode: u8, payload: &[u8]) -> WsResult<()> {
            if payload.len() > MAX_FRAME_BYTES {
                return Err(WsError::TooLarge { limit: MAX_FRAME_BYTES });
            }
            let mut mask = [0u8; 4];
            ring::rand::SecureRandom::fill(&ring::rand::SystemRandom::new(), &mut mask)
                .map_err(|_| WsError::Transport("random source failed".to_string()))?;
            let mut frame = Vec::with_capacity(payload.len() + 14);
            frame.push(0x80 | opcode);
            match payload.len() {
                len if len < 126 => frame.push(0x80 | len as u8),
                len if len <= u16::MAX as usize => {
                    frame.push(0x80 | 126);
                    frame.extend_from_slice(&(len as u16).to_be_bytes());
                }
                len => {
                    frame.push(0x80 | 127);
                    frame.extend_from_slice(&(len as u64).to_be_bytes());
                }
            }
            frame.extend_from_slice(&mask);
            for (index, byte) in payload.iter().enumerate() {
                frame.push(byte ^ mask[index % 4]);
            }
            let stream = self.stream()?;
            stream.write_all(&frame).map_err(io_error)?;
            stream.flush().map_err(io_error)
        }

        fn read_exact(stream: &mut WsStream, buffer: &mut [u8]) -> WsResult<()> {
            let mut filled = 0;
            while filled < buffer.len() {
                match stream.read(&mut buffer[filled..]) {
                    Ok(0) => return Err(WsError::Closed),
                    Ok(read) => filled += read,
                    Err(error) => return Err(io_error(error)),
                }
            }
            Ok(())
        }

        fn read_frame(&mut self) -> WsResult<(bool, u8, Vec<u8>)> {
            let mut header = [0u8; 2];
            Self::read_exact(self.stream()?, &mut header)?;
            let fin = header[0] & 0x80 != 0;
            if header[0] & 0x70 != 0 {
                return Err(WsError::Protocol("reserved bits set".to_string()));
            }
            let opcode = header[0] & 0x0f;
            let masked = header[1] & 0x80 != 0;
            if masked {
                return Err(WsError::Protocol("server frames must not be masked".to_string()));
            }
            let mut length = u64::from(header[1] & 0x7f);
            if length == 126 {
                let mut extended = [0u8; 2];
                Self::read_exact(self.stream()?, &mut extended)?;
                length = u64::from(u16::from_be_bytes(extended));
            } else if length == 127 {
                let mut extended = [0u8; 8];
                Self::read_exact(self.stream()?, &mut extended)?;
                length = u64::from_be_bytes(extended);
                if length >> 63 != 0 {
                    return Err(WsError::Protocol("frame length has the high bit set".to_string()));
                }
            }
            let is_control = opcode & 0x08 != 0;
            if is_control && (!fin || length > 125) {
                return Err(WsError::Protocol("invalid control frame".to_string()));
            }
            if length > MAX_FRAME_BYTES as u64 {
                return Err(WsError::TooLarge { limit: MAX_FRAME_BYTES });
            }
            let mut payload = vec![0u8; length as usize];
            Self::read_exact(self.stream()?, &mut payload)?;
            Ok((fin, opcode, payload))
        }
    }

    impl WsTransport for NativeWsTransport {
        fn connect(
            &mut self,
            url: &str,
            headers: &[(String, String)],
            timeout: Duration,
        ) -> WsResult<()> {
            let parsed = parse_url(url)?;
            let tcp = self.connect_tcp(&parsed, timeout)?;
            let mut stream = if parsed.secure {
                Self::wrap_tls(&parsed.host, tcp)?
            } else {
                WsStream::Plain(tcp)
            };
            stream
                .set_read_timeout(Some(timeout))
                .map_err(io_error)?;
            Self::handshake(&mut stream, &parsed, headers)?;
            stream.set_read_timeout(self.read_timeout).map_err(io_error)?;
            self.stream = Some(stream);
            self.closed = false;
            Ok(())
        }

        fn send_binary(&mut self, payload: &[u8]) -> WsResult<()> {
            if self.closed {
                return Err(WsError::Closed);
            }
            self.write_frame(0x2, payload)
        }

        fn recv(&mut self, timeout: Duration) -> WsResult<WsMessage> {
            if self.closed {
                return Err(WsError::Closed);
            }
            self.stream()?.set_read_timeout(Some(timeout)).map_err(io_error)?;
            let mut fragments: Vec<u8> = Vec::new();
            let mut text = false;
            loop {
                let (fin, opcode, payload) = self.read_frame()?;
                match opcode {
                    0x0 => {
                        if fragments.is_empty() && !text {
                            return Err(WsError::Protocol("unexpected continuation frame".to_string()));
                        }
                        if fragments.len() + payload.len() > MAX_FRAME_BYTES {
                            return Err(WsError::TooLarge { limit: MAX_FRAME_BYTES });
                        }
                        fragments.extend_from_slice(&payload);
                        if fin {
                            return finish_message(text, fragments);
                        }
                    }
                    0x1 | 0x2 => {
                        if !fragments.is_empty() {
                            return Err(WsError::Protocol("new message inside a fragmented one".to_string()));
                        }
                        text = opcode == 0x1;
                        fragments = payload;
                        if fin {
                            return finish_message(text, fragments);
                        }
                    }
                    0x8 => {
                        let (code, reason) = if payload.len() >= 2 {
                            let code = u16::from_be_bytes([payload[0], payload[1]]);
                            let reason = String::from_utf8_lossy(&payload[2..]).into_owned();
                            (code, reason)
                        } else {
                            (1005, String::new())
                        };
                        self.closed = true;
                        return Ok(WsMessage::Close { code, reason });
                    }
                    0x9 => {
                        self.write_frame(0xa, &payload)?;
                        return Ok(WsMessage::Ping(payload));
                    }
                    0xa => return Ok(WsMessage::Pong(payload)),
                    other => {
                        return Err(WsError::Protocol(format!("unsupported opcode {other}")))
                    }
                }
            }
        }

        fn set_read_timeout(&mut self, timeout: Option<Duration>) -> WsResult<()> {
            self.read_timeout = timeout;
            self.stream()?.set_read_timeout(timeout).map_err(io_error)
        }

        fn close(&mut self, code: u16, reason: &str) -> WsResult<()> {
            if self.closed {
                return Ok(());
            }
            let mut payload = code.to_be_bytes().to_vec();
            payload.extend_from_slice(reason.as_bytes());
            payload.truncate(125);
            let result = self.write_frame(0x8, &payload);
            self.closed = true;
            result
        }
    }

    fn finish_message(text: bool, payload: Vec<u8>) -> WsResult<WsMessage> {
        if text {
            String::from_utf8(payload)
                .map(WsMessage::Text)
                .map_err(|_| WsError::Protocol("text frame is not UTF-8".to_string()))
        } else {
            Ok(WsMessage::Binary(payload))
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn parses_websocket_urls() {
            let url = parse_url("wss://websocket.lunarclientprod.com/game").unwrap();
            assert!(url.secure);
            assert_eq!(url.host, "websocket.lunarclientprod.com");
            assert_eq!(url.port, 443);
            assert_eq!(url.path, "/game");

            let url = parse_url("ws://127.0.0.1:9001").unwrap();
            assert!(!url.secure);
            assert_eq!(url.host, "127.0.0.1");
            assert_eq!(url.port, 9001);
            assert_eq!(url.path, "/");

            let url = parse_url("ws://[::1]:9001/game").unwrap();
            assert_eq!(url.host, "::1");
            assert_eq!(url.port, 9001);

            for bad in [
                "https://x/game",
                "ws://",
                "ws://host:notaport",
                "wss://host:99999",
                "ws://user@host/",
                "ws://host/a b",
            ] {
                assert!(parse_url(bad).is_err(), "{bad}");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::Duration;

    #[test]
    fn mock_records_connect_send_recv_close() {
        let mut transport = MockWsTransport::new();
        transport
            .connect(
                "wss://websocket.example/game",
                &[("User-Agent".to_string(), "Lunar Client 3.6.3".to_string())],
                CONNECT_TIMEOUT,
            )
            .unwrap();
        transport
            .script([Ok(WsMessage::Binary(vec![1, 2])), Err(WsError::Timeout)]);
        transport.send_binary(&[9, 9]).unwrap();
        assert_eq!(transport.recv(Duration::from_secs(1)).unwrap(), WsMessage::Binary(vec![1, 2]));
        assert_eq!(transport.recv(Duration::from_secs(1)), Err(WsError::Timeout));
        transport.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        transport.close(1000, "bye").unwrap();

        let state = transport.handle();
        let state = state.lock().unwrap();
        assert_eq!(state.connects.len(), 1);
        assert_eq!(state.connects[0].url, "wss://websocket.example/game");
        assert_eq!(state.connects[0].timeout, CONNECT_TIMEOUT);
        assert_eq!(state.sent, vec![vec![9, 9]]);
        assert_eq!(state.closes, vec![(1000, "bye".to_string())]);
        assert_eq!(state.read_timeouts, vec![Some(Duration::from_secs(5))]);
        assert!(!state.open);
    }

    #[test]
    fn mock_send_fails_closed_when_not_connected() {
        let mut transport = MockWsTransport::new();
        assert_eq!(transport.send_binary(&[1]), Err(WsError::Closed));
    }

    #[test]
    fn dns_gate_runs_one_lookup_at_a_time() {
        let gate = std::sync::Arc::new(DnsGate::new());
        let started = std::sync::Arc::new(std::sync::Barrier::new(2));
        let release = std::sync::Arc::new(std::sync::Barrier::new(2));
        let worker_gate = gate.clone();
        let worker_started = started.clone();
        let worker_release = release.clone();
        let worker = std::thread::spawn(move || {
            worker_gate.resolve(Duration::from_secs(5), move || {
                worker_started.wait();
                worker_release.wait();
                Ok(vec![std::net::IpAddr::from([127, 0, 0, 1])])
            })
        });
        started.wait();
        assert_eq!(
            gate.resolve(Duration::from_secs(5), || Ok(vec![])),
            Err(DnsError::Busy)
        );
        release.wait();
        assert_eq!(
            worker.join().unwrap().unwrap(),
            vec![std::net::IpAddr::from([127, 0, 0, 1])]
        );
        // The flag is released once the worker really finishes.
        assert!(!gate.is_busy());
    }

    #[test]
    fn dns_gate_times_out_but_keeps_the_lookup_single_flight() {
        let gate = DnsGate::new();
        let result = gate.resolve(Duration::from_millis(20), || {
            std::thread::sleep(Duration::from_millis(150));
            Ok(vec![])
        });
        assert_eq!(result, Err(DnsError::Timeout(Duration::from_millis(20))));
        // The worker is still running: a second lookup is refused, not raced.
        assert!(gate.is_busy());
        assert_eq!(gate.resolve(Duration::from_secs(5), || Ok(vec![])), Err(DnsError::Busy));
        // After the worker ends the gate is usable again.
        let deadline = std::time::Instant::now() + Duration::from_secs(2);
        while gate.is_busy() && std::time::Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(!gate.is_busy());
    }

    #[test]
    fn dns_gate_propagates_resolver_errors() {
        let gate = DnsGate::new();
        let result = gate.resolve(Duration::from_secs(5), || {
            Err(std::io::Error::other("no such host"))
        });
        assert_eq!(result, Err(DnsError::Resolve("no such host".to_string())));
        assert!(!gate.is_busy());
    }

    #[test]
    fn dns_gate_counts_calls() {
        let gate = DnsGate::new();
        let calls = std::sync::Arc::new(AtomicUsize::new(0));
        let worker_calls = calls.clone();
        let result = gate.resolve(Duration::from_secs(5), move || {
            worker_calls.fetch_add(1, Ordering::SeqCst);
            Ok(vec![std::net::IpAddr::from([10, 0, 0, 1])])
        });
        assert!(result.is_ok());
        assert_eq!(calls.load(Ordering::SeqCst), 1);
    }
}
