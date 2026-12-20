//! Lunar GameIPC: the launcher <-> game bridge on the loopback interface.
//!
//! GameIPC is the local channel between the Lunar launcher and the running game.
//! The launcher hosts a socket (default `127.0.0.1:28190`, ports 28190-28219 per
//! `research/88`), the game connects to it, and both sides exchange protobuf
//! messages from `lunarclient.gameipc.*`. There is no authentication beyond the
//! identifiers in the handshake, which is why everything here is loopback-only.
//!
//! The pieces:
//!
//! - [`wire`] - a small bounded protobuf codec (no `prost`/`protoc` in this
//!   workspace) and the [`GameIpcMessage`] trait every message implements.
//! - [`common`] - the `lunarclient.common.v1` value types the GameIPC messages
//!   embed (`Uuid`, `PlayerModpack`, `Location`, ...).
//! - [`messages`] - every message from the harvested `gameipc/*` schemas,
//!   grouped by service, plus the [`LauncherboundIpcMessage`] /
//!   [`GameboundIpcMessage`] envelope.
//! - [`services`] - service names, [`RpcCall`] construction and push type URLs.
//! - [`client`] - [`GameIpcClient`], the connecting side: handshake, version
//!   negotiation, typed RPC calls, pushes, reconnect, and a background reader
//!   session so a UI thread never blocks on the socket.
//! - [`server`] - [`GameIpcServer`], the hosting side: accept, handshake,
//!   dispatch requests, send pushes.
//! - [`transport`] - length-prefixed framing over a `TcpStream` with bounded
//!   frames and read/write timeouts (the in-process transport for tests and
//!   our own launcher clients).
//! - [`websocket`] - the transport the real game speaks: an RFC 6455 server
//!   that reads the `lc-handshake` header, exchanges binary protobuf frames and
//!   serves the game's RPCs.
//!
//! # What the harvested schemas define, and what they do not
//!
//! From `research/93` and the protos in
//! `research/data/lunar-protocol-protos/proto/extracted/`:
//!
//! - the handshake payload `handshake.v1.Handshake{1 launch_id, 2 process_id,
//!   3 installation_id}`;
//! - the RPC envelope `protocol.v1.LauncherboundIPCMessage{request_id, service,
//!   method, input, full_method, input_name, input_full_name}` and
//!   `GameboundIPCMessage{rpc_response | push_notification Any}`;
//! - the launch, auth, browser, chat, location, paynow, promotion, store,
//!   styngr and tebex messages.
//!
//! The dump does **not** define: a server handshake reply, a protocol version
//! field, or the framing. Research says the real transport is a WebSocket with
//! the handshake in the `lc-handshake` subprotocol header (base64 protobuf).
//! This module therefore implements the protobuf payloads faithfully and adds
//! an explicit, documented transport of its own: a 4-byte big-endian length
//! prefix over TCP, the handshake carried as an RPC frame
//! ([`HANDSHAKE_SERVICE`] / `Handshake`), and a negotiation reply
//! ([`HandshakeResponse`]) whose fields are ours, not Lunar's. See
//! [`client`] for the exact exchange.
//!
//! Everything inbound is bounded: a frame is capped at
//! [`MAX_FRAME_BYTES`], every length-delimited field is checked against the
//! bytes that remain before allocation, varints are capped at 10 bytes, and
//! reads have a timeout. Hostile input fails closed with [`Error`].

pub mod client;
pub mod common;
pub mod messages;
pub mod server;
pub mod services;
pub mod transport;
pub mod websocket;
pub mod wire;

#[cfg(test)]
mod tests;

use std::fmt;
use std::io;
use std::net::SocketAddr;

pub use client::{ClientConfig, GameIpcClient, GameIpcSession, RetryPolicy};
pub use messages::{
    GameboundIpcMessage, Handshake, HandshakeResponse, IpcRpcResponse, LauncherboundIpcMessage,
};
pub use server::{GameIpcConnection, GameIpcHandler, GameIpcServer, Outbound, ServerConfig};
pub use services::{RpcCall, Service};
pub use transport::{TcpTransport, TransportConfig};
pub use websocket::{
    GameIpcWebSocketHandler, GameWebSocketConnection, GameWebSocketServer, WebSocketConfig,
    WebSocketHandshake, WebSocketStream, WsMessage,
};
pub use wire::{GameIpcMessage, WireError};

/// Default GameIPC port (`--ipcPort` in Lunar's launch arguments).
pub const DEFAULT_PORT: u16 = 28190;

/// Ports GameIPC is known to use (the launcher walks this range).
pub const PORT_RANGE: std::ops::RangeInclusive<u16> = 28190..=28219;

/// Largest protobuf frame accepted from the peer, in bytes.
pub const MAX_FRAME_BYTES: usize = 1024 * 1024;

/// Width of the length prefix on this module's TCP transport.
pub const LENGTH_PREFIX_BYTES: usize = 4;

/// Protocol version this build speaks.
///
/// The harvested schemas have no version field; this is our transport's
/// negotiation number and starts at 1.
pub const PROTOCOL_VERSION: u32 = 1;

/// Oldest protocol version this build still speaks.
pub const MIN_PROTOCOL_VERSION: u32 = 1;

/// Everything that can go wrong talking GameIPC.
#[derive(Debug)]
pub enum Error {
    /// Socket, framing or shutdown failure. Read/write timeouts are mapped to
    /// [`Error::Timeout`] instead.
    Io(io::Error),
    /// A protobuf payload was malformed, truncated or over the codec limits.
    Wire(WireError),
    /// The 4-byte length prefix announced more than the frame cap.
    FrameTooLarge { len: usize, max: usize },
    /// A connect, read or write deadline expired.
    Timeout,
    /// The peer closed the connection.
    Closed,
    /// The background session ended before a reply arrived.
    Disconnected(String),
    /// The server announced a protocol range that does not contain ours.
    VersionMismatch {
        client: u32,
        server_min: u32,
        server_max: u32,
    },
    /// The first frame on a server connection was not the handshake RPC.
    UnexpectedHandshake { service: String, method: String },
    /// A server was asked to listen on a non-loopback address.
    NonLoopback(SocketAddr),
    /// The WebSocket HTTP upgrade request was malformed or refused.
    Http(String),
    /// A WebSocket frame violated RFC 6455.
    WebSocket(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Io(e) => write!(f, "io: {e}"),
            Error::Wire(e) => write!(f, "gameipc wire: {e}"),
            Error::FrameTooLarge { len, max } => {
                write!(f, "gameipc frame of {len} bytes exceeds the {max}-byte cap")
            }
            Error::Timeout => write!(f, "gameipc operation timed out"),
            Error::Closed => write!(f, "gameipc connection closed"),
            Error::Disconnected(detail) => write!(f, "gameipc session disconnected: {detail}"),
            Error::VersionMismatch {
                client,
                server_min,
                server_max,
            } => write!(
                f,
                "gameipc protocol mismatch: client speaks {client}, server accepts {server_min}-{server_max}"
            ),
            Error::UnexpectedHandshake { service, method } => write!(
                f,
                "expected the GameIPC handshake, got {service}/{method}"
            ),
            Error::NonLoopback(addr) => {
                write!(f, "gameipc is unauthenticated and binds loopback only, not {addr}")
            }
            Error::Http(detail) => write!(f, "gameipc websocket upgrade: {detail}"),
            Error::WebSocket(detail) => write!(f, "gameipc websocket frame: {detail}"),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Error::Io(e) => Some(e),
            Error::Wire(e) => Some(e),
            _ => None,
        }
    }
}

impl From<io::Error> for Error {
    fn from(e: io::Error) -> Self {
        match e.kind() {
            io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock => Error::Timeout,
            io::ErrorKind::UnexpectedEof
            | io::ErrorKind::ConnectionReset
            | io::ErrorKind::ConnectionAborted
            | io::ErrorKind::NotConnected
            | io::ErrorKind::BrokenPipe => Error::Closed,
            _ => Error::Io(e),
        }
    }
}

impl From<WireError> for Error {
    fn from(e: WireError) -> Self {
        Error::Wire(e)
    }
}

/// Result alias for the GameIPC modules.
pub type Result<T> = std::result::Result<T, Error>;
