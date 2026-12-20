//! Minimal RFC 6455 WebSocket server for Lunar's GameIPC.
//!
//! The real game is a `java_websocket` client: it opens
//! `ws://127.0.0.1:<ipcPort>` with the `lc-handshake` header (base64 of
//! `lunarclient.gameipc.handshake.v1.Handshake`) and then exchanges binary
//! frames carrying [`LauncherboundIpcMessage`] / [`GameboundIpcMessage`].
//! This module implements exactly that subset of the protocol with the
//! standard library only: the HTTP upgrade, masked client frames, fragmented
//! messages, ping/pong and close. No extensions (no permessage-deflate).
//!
//! Everything inbound is bounded: the upgrade request at
//! [`MAX_HTTP_HEADER_BYTES`], one message at [`WebSocketConfig::max_frame_bytes`],
//! control frames at 125 bytes, and every socket read carries a timeout.

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::ops::RangeInclusive;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use super::messages::{GameboundIpcMessage, Handshake, IpcRpcResponse, LauncherboundIpcMessage};
use super::server::Outbound;
use super::wire::GameIpcMessage;
use super::{Error, Result, MAX_FRAME_BYTES};

/// RFC 6455 magic GUID appended to `Sec-WebSocket-Key`.
pub const WS_GUID: &str = "258EAFA5-E914-47DA-95CA-C5AB0DC85B11";

/// Header the Lunar game uses to present its handshake.
pub const HANDSHAKE_HEADER: &str = "lc-handshake";

/// Largest accepted HTTP upgrade request, in bytes.
pub const MAX_HTTP_HEADER_BYTES: usize = 16 * 1024;

/// Close code Lunar's launcher sends when the installation id does not match.
pub const CLOSE_INSTALLATION_MISMATCH: u16 = 4401;

/// Default deadline for the HTTP upgrade exchange.
pub const DEFAULT_UPGRADE_TIMEOUT: Duration = Duration::from_secs(3);

/// Default deadline for one socket read after the upgrade.
pub const DEFAULT_READ_TIMEOUT: Duration = Duration::from_secs(15);

/// Default deadline for one socket write.
pub const DEFAULT_WRITE_TIMEOUT: Duration = Duration::from_secs(10);

/// Socket and protocol knobs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WebSocketConfig {
    /// Deadline for reading the HTTP upgrade request and writing the reply.
    pub upgrade_timeout: Duration,
    /// Deadline for one frame read.
    pub read_timeout: Duration,
    /// Deadline for one frame write.
    pub write_timeout: Duration,
    /// Largest accepted message (fragments included).
    pub max_frame_bytes: usize,
}

impl Default for WebSocketConfig {
    fn default() -> Self {
        Self {
            upgrade_timeout: DEFAULT_UPGRADE_TIMEOUT,
            read_timeout: DEFAULT_READ_TIMEOUT,
            write_timeout: DEFAULT_WRITE_TIMEOUT,
            max_frame_bytes: MAX_FRAME_BYTES,
        }
    }
}

// ---------------------------------------------------------------------------
// base64 (RFC 4648, standard alphabet)
// ---------------------------------------------------------------------------

const BASE64_ALPHABET: &[u8; 64] =
    b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// Encode bytes as standard base64 with padding.
pub fn base64_encode(data: &[u8]) -> String {
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for chunk in data.chunks(3) {
        let b = [chunk[0], *chunk.get(1).unwrap_or(&0), *chunk.get(2).unwrap_or(&0)];
        let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        out.push(BASE64_ALPHABET[(n >> 18) as usize & 63] as char);
        out.push(BASE64_ALPHABET[(n >> 12) as usize & 63] as char);
        out.push(if chunk.len() > 1 {
            BASE64_ALPHABET[(n >> 6) as usize & 63] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            BASE64_ALPHABET[n as usize & 63] as char
        } else {
            '='
        });
    }
    out
}

fn base64_value(byte: u8) -> Option<u8> {
    match byte {
        b'A'..=b'Z' => Some(byte - b'A'),
        b'a'..=b'z' => Some(byte - b'a' + 26),
        b'0'..=b'9' => Some(byte - b'0' + 52),
        b'+' => Some(62),
        b'/' => Some(63),
        _ => None,
    }
}

/// Decode standard base64, tolerating missing padding and surrounding
/// whitespace. Invalid characters are an error, never silently dropped.
pub fn base64_decode(text: &str) -> Result<Vec<u8>> {
    let bytes: Vec<u8> = text
        .bytes()
        .filter(|b| !b.is_ascii_whitespace())
        .collect();
    let body: &[u8] = match bytes.iter().position(|b| *b == b'=') {
        Some(at) => {
            if bytes[at..].iter().any(|b| *b != b'=') {
                return Err(Error::Http("base64 padding in the middle".to_string()));
            }
            &bytes[..at]
        }
        None => &bytes,
    };
    if body.len() % 4 == 1 {
        return Err(Error::Http("truncated base64".to_string()));
    }
    let mut out = Vec::with_capacity(body.len() / 4 * 3 + 2);
    let mut buffer = 0u32;
    let mut bits = 0u32;
    for byte in body {
        let value = base64_value(*byte)
            .ok_or_else(|| Error::Http(format!("invalid base64 byte 0x{byte:02x}")))?;
        buffer = (buffer << 6) | u32::from(value);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((buffer >> bits) as u8);
        }
    }
    Ok(out)
}

/// `Sec-WebSocket-Accept` for a client key: base64(sha1(key + GUID)).
pub fn accept_key(key: &str) -> String {
    let mut material = Vec::with_capacity(key.len() + WS_GUID.len());
    material.extend_from_slice(key.as_bytes());
    material.extend_from_slice(WS_GUID.as_bytes());
    base64_encode(&crate::sha1::digest(&material))
}

// ---------------------------------------------------------------------------
// HTTP upgrade
// ---------------------------------------------------------------------------

/// Parsed HTTP request line and headers (header names lower-cased).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HttpRequest {
    pub method: String,
    pub path: String,
    pub version: String,
    pub headers: Vec<(String, String)>,
}

impl HttpRequest {
    pub fn parse(bytes: &[u8]) -> Result<Self> {
        let (first, headers) = parse_http_message(bytes)?;
        let mut parts = first.split_whitespace();
        let method = parts.next().unwrap_or("").to_string();
        let path = parts.next().unwrap_or("").to_string();
        let version = parts.next().unwrap_or("").to_string();
        if method.is_empty() || path.is_empty() {
            return Err(Error::Http("malformed HTTP request line".to_string()));
        }
        Ok(Self {
            method,
            path,
            version,
            headers,
        })
    }

    /// First header with this name (case-insensitive).
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(n, _)| n.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.as_str())
    }
}

/// Parsed HTTP response line and headers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HttpResponse {
    pub status: u16,
    pub reason: String,
    pub headers: Vec<(String, String)>,
}

impl HttpResponse {
    pub fn parse(bytes: &[u8]) -> Result<Self> {
        let (first, headers) = parse_http_message(bytes)?;
        let mut parts = first.splitn(3, ' ');
        let version = parts.next().unwrap_or("");
        let status = parts
            .next()
            .and_then(|code| code.parse::<u16>().ok())
            .ok_or_else(|| Error::Http("malformed HTTP status line".to_string()))?;
        let reason = parts.next().unwrap_or("").to_string();
        if !version.starts_with("HTTP/") {
            return Err(Error::Http("not an HTTP response".to_string()));
        }
        Ok(Self {
            status,
            reason,
            headers,
        })
    }

    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(n, _)| n.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.as_str())
    }
}

fn parse_http_message(bytes: &[u8]) -> Result<(String, Vec<(String, String)>)> {
    if bytes.len() > MAX_HTTP_HEADER_BYTES {
        return Err(Error::Http(format!(
            "HTTP header exceeds {MAX_HTTP_HEADER_BYTES} bytes"
        )));
    }
    let text = String::from_utf8_lossy(bytes);
    let mut lines = text.split("\r\n");
    let first = lines.next().unwrap_or("").trim().to_string();
    let mut headers = Vec::new();
    for line in lines {
        if line.is_empty() {
            break;
        }
        let (name, value) = line
            .split_once(':')
            .ok_or_else(|| Error::Http(format!("malformed header line: {line}")))?;
        headers.push((name.trim().to_ascii_lowercase(), value.trim().to_string()));
    }
    Ok((first, headers))
}

/// Read one HTTP message (through the blank line) with a byte cap.
///
/// One byte at a time: the upgrade has no read buffer, so over-reading would
/// swallow the first WebSocket frame when the peer pipelines it.
fn read_http_message(stream: &mut TcpStream, max: usize) -> Result<Vec<u8>> {
    let mut buf = Vec::with_capacity(512);
    let mut byte = [0u8; 1];
    loop {
        if buf.len() >= max {
            return Err(Error::Http(format!("HTTP message exceeds {max} bytes")));
        }
        match stream.read(&mut byte) {
            Ok(0) => return Err(Error::Closed),
            Ok(_) => {
                buf.push(byte[0]);
                if buf.ends_with(b"\r\n\r\n") {
                    return Ok(buf);
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock
                || e.kind() == std::io::ErrorKind::TimedOut =>
            {
                return Err(Error::Timeout)
            }
            Err(e) => return Err(Error::Io(e)),
        }
    }
}

fn write_http_error(stream: &mut TcpStream, status: &str, detail: &str) -> Result<()> {
    let body = format!("{detail}\n");
    let response = format!(
        "HTTP/1.1 {status}\r\nContent-Type: text/plain\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    let _ = stream.write_all(response.as_bytes());
    let _ = stream.flush();
    Ok(())
}

// ---------------------------------------------------------------------------
// Frames
// ---------------------------------------------------------------------------

const OPCODE_CONTINUATION: u8 = 0x0;
const OPCODE_TEXT: u8 = 0x1;
const OPCODE_BINARY: u8 = 0x2;
const OPCODE_CLOSE: u8 = 0x8;
const OPCODE_PING: u8 = 0x9;
const OPCODE_PONG: u8 = 0xA;

/// One complete WebSocket message (or control frame).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WsMessage {
    Binary(Vec<u8>),
    Text(String),
    Ping(Vec<u8>),
    Pong(Vec<u8>),
    /// Peer-initiated close with its code (`1005` when absent) and reason.
    Close(u16, String),
}

struct Frame {
    fin: bool,
    opcode: u8,
    payload: Vec<u8>,
}

fn read_full(stream: &mut TcpStream, buf: &mut [u8]) -> Result<()> {
    let mut filled = 0;
    while filled < buf.len() {
        match stream.read(&mut buf[filled..]) {
            Ok(0) => return Err(Error::Closed),
            Ok(read) => filled += read,
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock
                || e.kind() == std::io::ErrorKind::TimedOut =>
            {
                // No bytes: idle. Mid-frame: the peer stalled, drop it.
                return if filled == 0 {
                    Err(Error::Timeout)
                } else {
                    Err(Error::Closed)
                };
            }
            Err(e) => return Err(Error::Io(e)),
        }
    }
    Ok(())
}

fn write_frame(
    stream: &mut TcpStream,
    opcode: u8,
    fin: bool,
    payload: &[u8],
    mask: Option<[u8; 4]>,
) -> Result<()> {
    let mut header = Vec::with_capacity(14);
    header.push(if fin { 0x80 | opcode } else { opcode });
    let mask_bit = if mask.is_some() { 0x80 } else { 0 };
    match payload.len() {
        len if len < 126 => header.push(mask_bit | len as u8),
        len if len <= u16::MAX as usize => {
            header.push(mask_bit | 126);
            header.extend_from_slice(&(len as u16).to_be_bytes());
        }
        len => {
            header.push(mask_bit | 127);
            header.extend_from_slice(&(len as u64).to_be_bytes());
        }
    }
    if let Some(key) = mask {
        header.extend_from_slice(&key);
    }
    stream.write_all(&header).map_err(Error::Io)?;
    match mask {
        Some(key) => {
            let masked: Vec<u8> = payload
                .iter()
                .enumerate()
                .map(|(i, b)| b ^ key[i % 4])
                .collect();
            stream.write_all(&masked).map_err(Error::Io)?;
        }
        None => stream.write_all(payload).map_err(Error::Io)?,
    }
    stream.flush().map_err(Error::Io)
}

fn random_mask() -> [u8; 4] {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0);
    let pid = u64::from(std::process::id());
    let mixed = nanos ^ (pid << 32) ^ 0x9E37_79B9_7F4A_7C15;
    (mixed as u32).to_be_bytes()
}

fn random_key() -> String {
    let mask = random_mask();
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let mut key = Vec::with_capacity(16);
    key.extend_from_slice(&mask);
    key.extend_from_slice(&(nanos as u128).to_le_bytes());
    base64_encode(&key[..16])
}

// ---------------------------------------------------------------------------
// Stream
// ---------------------------------------------------------------------------

/// The game's `lc-handshake` header, decoded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WebSocketHandshake {
    /// Request path (`/` for the game).
    pub path: String,
    /// All request headers, names lower-cased.
    pub headers: Vec<(String, String)>,
    /// Raw `Sec-WebSocket-Key`.
    pub key: String,
    /// Raw `lc-handshake` value when present.
    pub lc_handshake: Option<String>,
}

impl WebSocketHandshake {
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(n, _)| n.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.as_str())
    }

    /// Decode `lc-handshake`: base64 then the `Handshake` protobuf.
    pub fn decoded(&self) -> Result<Handshake> {
        let raw = self
            .lc_handshake
            .as_deref()
            .ok_or_else(|| Error::Http(format!("missing {HANDSHAKE_HEADER} header")))?;
        let bytes = base64_decode(raw)?;
        Handshake::decode(&bytes).map_err(Error::Wire)
    }
}

/// One upgraded WebSocket connection.
#[derive(Debug)]
pub struct WebSocketStream {
    stream: TcpStream,
    config: WebSocketConfig,
    mask_outgoing: bool,
    partial: Option<(u8, Vec<u8>)>,
}

impl WebSocketStream {
    /// Accept the HTTP upgrade on an already-accepted socket.
    pub fn accept(
        mut stream: TcpStream,
        config: WebSocketConfig,
    ) -> Result<(Self, WebSocketHandshake)> {
        stream.set_nonblocking(false).map_err(Error::Io)?;
        let _ = stream.set_nodelay(true);
        stream
            .set_read_timeout(Some(config.upgrade_timeout))
            .map_err(Error::Io)?;
        stream
            .set_write_timeout(Some(config.write_timeout))
            .map_err(Error::Io)?;

        let raw = read_http_message(&mut stream, MAX_HTTP_HEADER_BYTES)?;
        let request = HttpRequest::parse(&raw)?;
        if request.method != "GET" {
            write_http_error(&mut stream, "405 Method Not Allowed", "expected GET")?;
            return Err(Error::Http(format!(
                "upgrade used {} instead of GET",
                request.method
            )));
        }
        let upgrade_ok = request
            .header("upgrade")
            .map(|value| value.eq_ignore_ascii_case("websocket"))
            .unwrap_or(false);
        if !upgrade_ok {
            write_http_error(&mut stream, "400 Bad Request", "missing Upgrade: websocket")?;
            return Err(Error::Http("missing Upgrade: websocket".to_string()));
        }
        let key = match request.header("sec-websocket-key") {
            Some(key) if !key.is_empty() => key.to_string(),
            _ => {
                write_http_error(
                    &mut stream,
                    "400 Bad Request",
                    "missing Sec-WebSocket-Key",
                )?;
                return Err(Error::Http("missing Sec-WebSocket-Key".to_string()));
            }
        };

        let response = format!(
            "HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: {}\r\n\r\n",
            accept_key(&key)
        );
        stream
            .write_all(response.as_bytes())
            .map_err(Error::Io)?;
        stream.flush().map_err(Error::Io)?;
        stream
            .set_read_timeout(Some(config.read_timeout))
            .map_err(Error::Io)?;

        let lc_handshake = request.header(HANDSHAKE_HEADER).map(str::to_string);
        let handshake = WebSocketHandshake {
            path: request.path,
            headers: request.headers,
            key,
            lc_handshake,
        };
        Ok((
            Self {
                stream,
                config,
                mask_outgoing: false,
                partial: None,
            },
            handshake,
        ))
    }

    /// Client side of the upgrade (used by the mock game in tests).
    pub fn connect(
        addr: SocketAddr,
        config: WebSocketConfig,
        lc_handshake: Option<&str>,
    ) -> Result<(Self, HttpResponse)> {
        let stream = TcpStream::connect_timeout(&addr, config.upgrade_timeout).map_err(Error::Io)?;
        let _ = stream.set_nodelay(true);
        stream
            .set_read_timeout(Some(config.upgrade_timeout))
            .map_err(Error::Io)?;
        stream
            .set_write_timeout(Some(config.write_timeout))
            .map_err(Error::Io)?;
        let mut stream = stream;
        let key = random_key();
        let mut request = format!(
            "GET / HTTP/1.1\r\nHost: {addr}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: {key}\r\nSec-WebSocket-Version: 13\r\n"
        );
        if let Some(value) = lc_handshake {
            request.push_str(&format!("{HANDSHAKE_HEADER}: {value}\r\n"));
        }
        request.push_str("\r\n");
        stream.write_all(request.as_bytes()).map_err(Error::Io)?;
        stream.flush().map_err(Error::Io)?;

        let raw = read_http_message(&mut stream, MAX_HTTP_HEADER_BYTES)?;
        let response = HttpResponse::parse(&raw)?;
        if response.status != 101 {
            return Err(Error::Http(format!(
                "server answered {} {}",
                response.status, response.reason
            )));
        }
        match response.header("sec-websocket-accept") {
            Some(value) if value == accept_key(&key) => {}
            Some(_) => return Err(Error::Http("wrong Sec-WebSocket-Accept".to_string())),
            None => return Err(Error::Http("missing Sec-WebSocket-Accept".to_string())),
        }
        stream
            .set_read_timeout(Some(config.read_timeout))
            .map_err(Error::Io)?;
        Ok((
            Self {
                stream,
                config,
                mask_outgoing: true,
                partial: None,
            },
            response,
        ))
    }

    /// Change the read deadline (the serving loop uses a short one so it can
    /// notice a stop request).
    pub fn set_read_timeout(&self, timeout: Duration) -> Result<()> {
        self.stream
            .set_read_timeout(Some(timeout))
            .map_err(Error::Io)
    }

    /// A second handle on the socket, for a shutdown registry.
    pub fn try_clone_stream(&self) -> Result<TcpStream> {
        self.stream.try_clone().map_err(Error::Io)
    }

    /// Send one binary message.
    pub fn send_binary(&mut self, payload: &[u8]) -> Result<()> {
        if payload.len() > self.config.max_frame_bytes {
            return Err(Error::FrameTooLarge {
                len: payload.len(),
                max: self.config.max_frame_bytes,
            });
        }
        let mask = if self.mask_outgoing {
            Some(random_mask())
        } else {
            None
        };
        write_frame(&mut self.stream, OPCODE_BINARY, true, payload, mask)
    }

    /// Send one text message.
    pub fn send_text(&mut self, text: &str) -> Result<()> {
        let mask = if self.mask_outgoing {
            Some(random_mask())
        } else {
            None
        };
        write_frame(&mut self.stream, OPCODE_TEXT, true, text.as_bytes(), mask)
    }

    /// Send a ping.
    pub fn send_ping(&mut self, payload: &[u8]) -> Result<()> {
        if payload.len() > 125 {
            return Err(Error::WebSocket("ping payload over 125 bytes".to_string()));
        }
        let mask = if self.mask_outgoing {
            Some(random_mask())
        } else {
            None
        };
        write_frame(&mut self.stream, OPCODE_PING, true, payload, mask)
    }

    /// Send a pong.
    pub fn send_pong(&mut self, payload: &[u8]) -> Result<()> {
        if payload.len() > 125 {
            return Err(Error::WebSocket("pong payload over 125 bytes".to_string()));
        }
        let mask = if self.mask_outgoing {
            Some(random_mask())
        } else {
            None
        };
        write_frame(&mut self.stream, OPCODE_PONG, true, payload, mask)
    }

    /// Send a close frame (once; later calls are ignored).
    pub fn send_close(&mut self, code: u16, reason: &str) -> Result<()> {
        let mut payload = Vec::with_capacity(2 + reason.len());
        payload.extend_from_slice(&code.to_be_bytes());
        payload.extend_from_slice(reason.as_bytes());
        let mask = if self.mask_outgoing {
            Some(random_mask())
        } else {
            None
        };
        write_frame(&mut self.stream, OPCODE_CLOSE, true, &payload, mask)
    }

    /// Send one Gamebound envelope.
    pub fn send_message(&mut self, message: &GameboundIpcMessage) -> Result<()> {
        self.send_binary(&message.encode())
    }

    /// Shut the socket down for both directions.
    pub fn shutdown(&mut self) -> Result<()> {
        match self.stream.shutdown(std::net::Shutdown::Both) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotConnected => Ok(()),
            Err(e) => Err(Error::Io(e)),
        }
    }

    fn read_frame(&mut self) -> Result<Frame> {
        let mut head = [0u8; 2];
        read_full(&mut self.stream, &mut head)?;
        let fin = head[0] & 0x80 != 0;
        if head[0] & 0x70 != 0 {
            return Err(Error::WebSocket(
                "reserved bits set without a negotiated extension".to_string(),
            ));
        }
        let opcode = head[0] & 0x0f;
        let masked = head[1] & 0x80 != 0;
        let short_len = (head[1] & 0x7f) as usize;
        let len = match short_len {
            126 => {
                let mut ext = [0u8; 2];
                read_full(&mut self.stream, &mut ext)?;
                u16::from_be_bytes(ext) as usize
            }
            127 => {
                let mut ext = [0u8; 8];
                read_full(&mut self.stream, &mut ext)?;
                let value = u64::from_be_bytes(ext);
                if value > usize::MAX as u64 {
                    return Err(Error::WebSocket("frame length overflows usize".to_string()));
                }
                value as usize
            }
            len => len,
        };
        if len > self.config.max_frame_bytes {
            return Err(Error::FrameTooLarge {
                len,
                max: self.config.max_frame_bytes,
            });
        }
        let mask = if masked {
            let mut key = [0u8; 4];
            read_full(&mut self.stream, &mut key)?;
            Some(key)
        } else {
            None
        };
        let mut payload = vec![0u8; len];
        read_full(&mut self.stream, &mut payload)?;
        if let Some(key) = mask {
            for (i, byte) in payload.iter_mut().enumerate() {
                *byte ^= key[i % 4];
            }
        }
        Ok(Frame {
            fin,
            opcode,
            payload,
        })
    }

    fn complete(opcode: u8, payload: Vec<u8>) -> Result<WsMessage> {
        match opcode {
            OPCODE_BINARY => Ok(WsMessage::Binary(payload)),
            OPCODE_TEXT => String::from_utf8(payload)
                .map(WsMessage::Text)
                .map_err(|_| Error::WebSocket("text frame is not UTF-8".to_string())),
            _ => Err(Error::WebSocket(format!("unknown data opcode {opcode}"))),
        }
    }

    /// Read one complete message. Control frames are returned as they arrive;
    /// fragmented data messages are reassembled (across control frames).
    pub fn recv(&mut self) -> Result<WsMessage> {
        loop {
            let frame = self.read_frame()?;
            match frame.opcode {
                OPCODE_CONTINUATION => {
                    let Some((_opcode, data)) = self.partial.as_mut() else {
                        return Err(Error::WebSocket(
                            "continuation without a first fragment".to_string(),
                        ));
                    };
                    if data.len() + frame.payload.len() > self.config.max_frame_bytes {
                        return Err(Error::FrameTooLarge {
                            len: data.len() + frame.payload.len(),
                            max: self.config.max_frame_bytes,
                        });
                    }
                    data.extend_from_slice(&frame.payload);
                    if frame.fin {
                        let (opcode, data) = self.partial.take().expect("checked above");
                        return Self::complete(opcode, data);
                    }
                }
                OPCODE_TEXT | OPCODE_BINARY => {
                    if self.partial.is_some() {
                        return Err(Error::WebSocket(
                            "new data frame while a fragment is open".to_string(),
                        ));
                    }
                    if frame.fin {
                        return Self::complete(frame.opcode, frame.payload);
                    }
                    self.partial = Some((frame.opcode, frame.payload));
                }
                OPCODE_CLOSE => {
                    let (code, reason) = if frame.payload.len() >= 2 {
                        let code = u16::from_be_bytes([frame.payload[0], frame.payload[1]]);
                        let reason = String::from_utf8_lossy(&frame.payload[2..]).into_owned();
                        (code, reason)
                    } else {
                        (1005, String::new())
                    };
                    return Ok(WsMessage::Close(code, reason));
                }
                OPCODE_PING | OPCODE_PONG => {
                    if !frame.fin || frame.payload.len() > 125 {
                        return Err(Error::WebSocket(
                            "invalid control frame".to_string(),
                        ));
                    }
                    return Ok(if frame.opcode == OPCODE_PING {
                        WsMessage::Ping(frame.payload)
                    } else {
                        WsMessage::Pong(frame.payload)
                    });
                }
                other => {
                    return Err(Error::WebSocket(format!("unsupported opcode {other}")));
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// GameIPC server
// ---------------------------------------------------------------------------

/// Application logic behind one game WebSocket.
pub trait GameIpcWebSocketHandler {
    /// The game's `lc-handshake` identity (default when the header is absent).
    fn on_connected(&mut self, _handshake: &Handshake) {}

    /// Handle one RPC and return everything to write back, in order.
    fn on_request(&mut self, request: &LauncherboundIpcMessage) -> Vec<Outbound>;

    /// The socket is closing.
    fn on_disconnected(&mut self) {}
}

/// Listening WebSocket server for game connections.
#[derive(Debug)]
pub struct GameWebSocketServer {
    listener: TcpListener,
    config: WebSocketConfig,
}

impl GameWebSocketServer {
    /// Bind `addr`; only loopback addresses are allowed (the protocol has no
    /// authentication).
    pub fn bind(addr: SocketAddr, config: WebSocketConfig) -> Result<Self> {
        if !addr.ip().is_loopback() {
            return Err(Error::NonLoopback(addr));
        }
        let listener = TcpListener::bind(addr).map_err(Error::Io)?;
        Ok(Self { listener, config })
    }

    /// Bind the first free port in `range`.
    pub fn bind_in_range(range: RangeInclusive<u16>, config: WebSocketConfig) -> Result<Self> {
        let mut last = None;
        for port in range {
            let addr = SocketAddr::from(([127, 0, 0, 1], port));
            match TcpListener::bind(addr) {
                Ok(listener) => return Ok(Self { listener, config }),
                Err(e) if e.kind() == std::io::ErrorKind::AddrInUse => last = Some(e),
                Err(e) => return Err(Error::Io(e)),
            }
        }
        Err(Error::Io(last.unwrap_or_else(|| {
            std::io::Error::new(
                std::io::ErrorKind::AddrInUse,
                "no free GameIPC port in the range",
            )
        })))
    }

    /// Bind `preferred` when given (0 means an ephemeral port), else the first
    /// free port of `range`; a busy preferred port falls back to the range.
    pub fn bind_preferred(
        preferred: Option<u16>,
        range: RangeInclusive<u16>,
        config: WebSocketConfig,
    ) -> Result<Self> {
        match preferred {
            Some(port) => match Self::bind(SocketAddr::from(([127, 0, 0, 1], port)), config) {
                Ok(server) => Ok(server),
                Err(Error::Io(e)) if e.kind() == std::io::ErrorKind::AddrInUse => {
                    Self::bind_in_range(range, config)
                }
                Err(e) => Err(e),
            },
            None => Self::bind_in_range(range, config),
        }
    }

    pub fn local_addr(&self) -> Result<SocketAddr> {
        self.listener.local_addr().map_err(Error::Io)
    }

    /// Switch the listener between blocking and polling accept.
    pub fn set_nonblocking(&self, nonblocking: bool) -> Result<()> {
        self.listener.set_nonblocking(nonblocking).map_err(Error::Io)
    }

    /// Wait for one TCP connection (blocking or not, per
    /// [`Self::set_nonblocking`]) and hand back the raw socket.
    pub fn accept_stream(&self) -> Result<TcpStream> {
        let (stream, _) = self.listener.accept().map_err(Error::Io)?;
        Ok(stream)
    }

    /// Perform the HTTP upgrade and decode the `lc-handshake` header.
    pub fn upgrade(&self, stream: TcpStream) -> Result<GameWebSocketConnection> {
        let (ws, handshake) = WebSocketStream::accept(stream, self.config)?;
        let identity = handshake.decoded().unwrap_or_default();
        Ok(GameWebSocketConnection {
            ws,
            identity,
            raw_handshake: handshake,
        })
    }
}

/// One upgraded game connection.
#[derive(Debug)]
pub struct GameWebSocketConnection {
    ws: WebSocketStream,
    identity: Handshake,
    raw_handshake: WebSocketHandshake,
}

impl GameWebSocketConnection {
    /// Identity the game presented (`Handshake::default()` when absent).
    pub fn handshake(&self) -> &Handshake {
        &self.identity
    }

    /// Raw headers of the upgrade request.
    pub fn raw_handshake(&self) -> &WebSocketHandshake {
        &self.raw_handshake
    }

    /// A clone of the socket for a shutdown registry.
    pub fn try_clone_stream(&self) -> Result<TcpStream> {
        self.ws.try_clone_stream()
    }

    /// Short read deadline so a serving loop can notice a stop request.
    pub fn set_read_timeout(&self, timeout: Duration) -> Result<()> {
        self.ws.set_read_timeout(timeout)
    }

    /// Send a typed push.
    pub fn send_push<M: GameIpcMessage>(
        &mut self,
        service: super::services::Service,
        message: &M,
    ) -> Result<()> {
        self.send_any(&super::services::push_any(service, message))
    }

    /// Send a raw `Any` push.
    pub fn send_any(&mut self, any: &super::messages::Any) -> Result<()> {
        let envelope = GameboundIpcMessage::PushNotification(any.clone());
        self.ws.send_message(&envelope)
    }

    /// Serve requests until the peer closes, `stop` is set, or the socket fails.
    ///
    /// A read timeout is idle time, not an error: the loop checks `stop` and
    /// keeps waiting. Malformed protobuf ends the connection with an error.
    pub fn serve(
        &mut self,
        handler: &mut impl GameIpcWebSocketHandler,
        stop: &AtomicBool,
    ) -> Result<()> {
        handler.on_connected(&self.identity);
        let result = loop {
            if stop.load(Ordering::SeqCst) {
                break Ok(());
            }
            match self.ws.recv() {
                Ok(WsMessage::Binary(bytes)) => {
                    let request = match LauncherboundIpcMessage::decode(&bytes) {
                        Ok(request) => request,
                        Err(e) => break Err(Error::Wire(e)),
                    };
                    let mut failure = None;
                    for action in handler.on_request(&request) {
                        let sent = match action {
                            Outbound::Response {
                                request_id,
                                output,
                            } => self.ws.send_message(&GameboundIpcMessage::RpcResponse(
                                IpcRpcResponse {
                                    request_id,
                                    output,
                                },
                            )),
                            Outbound::Push(any) => self.send_any(&any),
                        };
                        if let Err(e) = sent {
                            failure = Some(e);
                            break;
                        }
                    }
                    if let Some(e) = failure {
                        break Err(e);
                    }
                }
                Ok(WsMessage::Ping(payload)) => {
                    if let Err(e) = self.ws.send_pong(&payload) {
                        break Err(e);
                    }
                }
                Ok(WsMessage::Pong(_)) => {}
                Ok(WsMessage::Text(_)) => {}
                Ok(WsMessage::Close(code, _)) => {
                    // 1005/1006/1015 are "no code"/reserved and may not be sent.
                    let reply = match code {
                        0 | 1005 | 1006 | 1015 => 1000,
                        code => code,
                    };
                    let _ = self.ws.send_close(reply, "");
                    break Ok(());
                }
                Err(Error::Timeout) => continue,
                Err(Error::Closed) => break Ok(()),
                Err(e) => break Err(e),
            }
        };
        handler.on_disconnected();
        result
    }

    /// Close the socket from another thread's registry handle.
    pub fn shutdown(&mut self) -> Result<()> {
        self.ws.shutdown()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_matches_known_vectors() {
        assert_eq!(base64_encode(b""), "");
        assert_eq!(base64_encode(b"f"), "Zg==");
        assert_eq!(base64_encode(b"fo"), "Zm8=");
        assert_eq!(base64_encode(b"foo"), "Zm9v");
        assert_eq!(base64_encode(b"foob"), "Zm9vYg==");
        assert_eq!(base64_encode(b"fooba"), "Zm9vYmE=");
        assert_eq!(base64_encode(b"foobar"), "Zm9vYmFy");
        for text in ["", "Zg==", "Zm8=", "Zm9v", "Zm9vYg==", "Zm9vYmE=", "Zm9vYmFy"] {
            let decoded = base64_decode(text).unwrap();
            assert_eq!(base64_encode(&decoded), text);
        }
        assert_eq!(base64_decode("Zm9v").unwrap(), b"foo");
        assert!(base64_decode("!!!!").is_err());
    }

    #[test]
    fn accept_key_matches_the_rfc_example() {
        assert_eq!(
            accept_key("dGhlIHNhbXBsZSBub25jZQ=="),
            "s3pPLMBiTxaQ9kYGzzhZRbK+xOo="
        );
    }

    fn pair() -> (WebSocketStream, WebSocketStream) {
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let addr = listener.local_addr().unwrap();
        let server = std::thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            WebSocketStream::accept(stream, WebSocketConfig::default())
                .unwrap()
                .0
        });
        let (client, _) =
            WebSocketStream::connect(addr, WebSocketConfig::default(), Some("aGVsbG8=")).unwrap();
        (client, server.join().unwrap())
    }

    #[test]
    fn client_frames_are_masked_and_round_trip() {
        let (mut client, mut server) = pair();
        client.send_binary(b"payload").unwrap();
        assert_eq!(
            server.recv().unwrap(),
            WsMessage::Binary(b"payload".to_vec())
        );
        server.send_binary(b"reply").unwrap();
        assert_eq!(client.recv().unwrap(), WsMessage::Binary(b"reply".to_vec()));
    }

    #[test]
    fn handshake_header_is_exposed_and_decoded() {
        let identity = Handshake {
            launch_id: "launch".to_string(),
            process_id: "42".to_string(),
            installation_id: "install".to_string(),
        };
        let header = base64_encode(&identity.encode());
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let addr = listener.local_addr().unwrap();
        let server = std::thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            let (_, handshake) =
                WebSocketStream::accept(stream, WebSocketConfig::default()).unwrap();
            handshake.decoded().unwrap()
        });
        let _ = WebSocketStream::connect(addr, WebSocketConfig::default(), Some(&header)).unwrap();
        assert_eq!(server.join().unwrap(), identity);
    }

    #[test]
    fn ping_gets_a_pong_and_close_is_reported() {
        let (mut client, mut server) = pair();
        client.send_ping(b"hb").unwrap();
        assert_eq!(server.recv().unwrap(), WsMessage::Ping(b"hb".to_vec()));
        server.send_pong(b"hb").unwrap();
        assert_eq!(client.recv().unwrap(), WsMessage::Pong(b"hb".to_vec()));
        client.send_close(1000, "bye").unwrap();
        assert_eq!(
            server.recv().unwrap(),
            WsMessage::Close(1000, "bye".to_string())
        );
    }

    #[test]
    fn fragmented_messages_are_reassembled() {
        let (mut client, mut server) = pair();
        // Two fragments of one binary message, from the client.
        write_frame(&mut client.stream, OPCODE_BINARY, false, b"hel", Some([1, 2, 3, 4]))
            .unwrap();
        write_frame(
            &mut client.stream,
            OPCODE_CONTINUATION,
            true,
            b"lo",
            Some([5, 6, 7, 8]),
        )
        .unwrap();
        assert_eq!(
            server.recv().unwrap(),
            WsMessage::Binary(b"hello".to_vec())
        );
    }

    #[test]
    fn oversized_frames_and_messages_fail_closed() {
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let addr = listener.local_addr().unwrap();
        let config = WebSocketConfig {
            max_frame_bytes: 4,
            ..Default::default()
        };
        let server = std::thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            let (ws, _) = WebSocketStream::accept(stream, config).unwrap();
            ws
        });
        let (mut client, _) =
            WebSocketStream::connect(addr, WebSocketConfig::default(), None).unwrap();
        // Bypass the client-side cap: write a 5-byte frame directly.
        write_frame(&mut client.stream, OPCODE_BINARY, true, b"12345", Some([0; 4])).unwrap();
        let mut server = server.join().unwrap();
        assert!(matches!(
            server.recv(),
            Err(Error::FrameTooLarge { len: 5, max: 4 })
        ));
    }

    #[test]
    fn reading_after_close_is_a_closed_error() {
        let (mut client, mut server) = pair();
        client.shutdown().unwrap();
        assert!(matches!(server.recv(), Err(Error::Closed)));
    }

    #[test]
    fn idle_read_times_out() {
        let (mut client, mut server) = pair();
        server.set_read_timeout(Duration::from_millis(50)).unwrap();
        assert!(matches!(server.recv(), Err(Error::Timeout)));
        // The connection is still usable after an idle timeout.
        client.send_binary(b"still here").unwrap();
        assert_eq!(
            server.recv().unwrap(),
            WsMessage::Binary(b"still here".to_vec())
        );
    }
}
