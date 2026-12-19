//! The hosting side of GameIPC: the launcher's local socket.
//!
//! [`GameIpcServer`] binds a loopback address (the protocol has no
//! authentication, so non-loopback binds are rejected), accepts one game
//! connection at a time, validates the handshake, and dispatches RPC requests
//! to a [`GameIpcHandler`]. The handler returns [`Outbound`] actions - replies
//! and pushes - which the connection writes in order.

use std::net::{SocketAddr, TcpListener};
use std::time::Duration;

use super::messages::{
    Any, GameboundIpcMessage, Handshake, HandshakeResponse, IpcRpcResponse, LauncherboundIpcMessage,
};
use super::services::{push_any, Service, HANDSHAKE_METHOD, HANDSHAKE_SERVICE};
use super::transport::{TcpTransport, TransportConfig};
use super::wire::GameIpcMessage;
use super::{Error, Result, MIN_PROTOCOL_VERSION, PROTOCOL_VERSION};

/// Deadline for reading the first (handshake) frame.
pub const DEFAULT_HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(3);

/// Server knobs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ServerConfig {
    /// Framing and per-connection timeouts after the handshake.
    pub transport: TransportConfig,
    /// Deadline for the handshake frame.
    pub handshake_timeout: Duration,
}

impl Default for ServerConfig {
    fn default() -> Self {
        Self {
            transport: TransportConfig::default(),
            handshake_timeout: DEFAULT_HANDSHAKE_TIMEOUT,
        }
    }
}

/// Something the server should write back after a request.
#[derive(Debug, Clone, PartialEq)]
pub enum Outbound {
    /// Reply to an RPC (matched by request id).
    Response { request_id: Vec<u8>, output: Vec<u8> },
    /// Unsolicited push.
    Push(Any),
}

impl Outbound {
    /// Encode a typed reply.
    pub fn response<M: GameIpcMessage>(request_id: &[u8], message: &M) -> Self {
        Self::Response {
            request_id: request_id.to_vec(),
            output: message.encode(),
        }
    }

    /// Encode a typed push.
    pub fn push<M: GameIpcMessage>(service: Service, message: &M) -> Self {
        Self::Push(push_any(service, message))
    }
}

/// Application logic behind the socket.
pub trait GameIpcHandler {
    /// Decide the version range to announce for this handshake.
    ///
    /// The default accepts this build's protocol version.
    fn handshake(&mut self, _handshake: &Handshake) -> HandshakeResponse {
        HandshakeResponse {
            protocol_version: PROTOCOL_VERSION,
            minimum_protocol_version: MIN_PROTOCOL_VERSION,
        }
    }

    /// Handle one request and return everything to write back, in order.
    fn on_request(&mut self, request: &LauncherboundIpcMessage) -> Vec<Outbound>;
}

/// Listening socket for game connections.
#[derive(Debug)]
pub struct GameIpcServer {
    listener: TcpListener,
    config: ServerConfig,
}

impl GameIpcServer {
    /// Bind `addr`. Only loopback addresses are allowed.
    pub fn bind(addr: SocketAddr, config: ServerConfig) -> Result<Self> {
        if !addr.ip().is_loopback() {
            return Err(Error::NonLoopback(addr));
        }
        let listener = TcpListener::bind(addr)?;
        Ok(Self { listener, config })
    }

    /// The actually-bound address (useful with port 0 in tests).
    pub fn local_addr(&self) -> Result<SocketAddr> {
        Ok(self.listener.local_addr()?)
    }

    /// Accept one connection, perform the handshake and return it ready for
    /// [`GameIpcConnection::serve`].
    pub fn accept(&self, handler: &mut impl GameIpcHandler) -> Result<GameIpcConnection> {
        let (stream, peer) = self.listener.accept()?;
        let mut transport = TcpTransport::from_stream(stream, self.config.transport)?;
        transport.set_read_timeout(self.config.handshake_timeout)?;

        let frame = transport.recv()?;
        let request = LauncherboundIpcMessage::decode(&frame)?;
        if request.service != HANDSHAKE_SERVICE || request.method != HANDSHAKE_METHOD {
            return Err(Error::UnexpectedHandshake {
                service: request.service,
                method: request.method,
            });
        }
        let handshake = Handshake::decode(&request.input)?;
        let response = handler.handshake(&handshake);
        send_response(&mut transport, &request.request_id, &response)?;
        transport.set_read_timeout(self.config.transport.read_timeout)?;

        Ok(GameIpcConnection {
            transport,
            peer,
            handshake,
            response,
        })
    }
}

fn send_response<M: GameIpcMessage>(
    transport: &mut TcpTransport,
    request_id: &[u8],
    message: &M,
) -> Result<()> {
    let envelope = GameboundIpcMessage::RpcResponse(IpcRpcResponse {
        request_id: request_id.to_vec(),
        output: message.encode(),
    });
    transport.send(&envelope.encode())
}

/// One accepted game connection.
#[derive(Debug)]
pub struct GameIpcConnection {
    transport: TcpTransport,
    peer: SocketAddr,
    handshake: Handshake,
    response: HandshakeResponse,
}

impl GameIpcConnection {
    /// Address of the connected game process.
    pub fn peer_addr(&self) -> SocketAddr {
        self.peer
    }

    /// Identity the game presented.
    pub fn handshake(&self) -> &Handshake {
        &self.handshake
    }

    /// Version range announced to the game.
    pub fn negotiated(&self) -> &HandshakeResponse {
        &self.response
    }

    /// Reply to one request.
    pub fn send_response<M: GameIpcMessage>(
        &mut self,
        request_id: &[u8],
        message: &M,
    ) -> Result<()> {
        send_response(&mut self.transport, request_id, message)
    }

    /// Send a typed push.
    pub fn send_push<M: GameIpcMessage>(&mut self, service: Service, message: &M) -> Result<()> {
        self.send_any(&push_any(service, message))
    }

    /// Send a raw `Any` push.
    pub fn send_any(&mut self, any: &Any) -> Result<()> {
        let envelope = GameboundIpcMessage::PushNotification(any.clone());
        self.transport.send(&envelope.encode())
    }

    /// Read and dispatch requests until the peer closes the connection.
    ///
    /// A read that exceeds the configured timeout ends the connection with
    /// [`Error::Timeout`]; a peer close ends it with `Ok(())`.
    pub fn serve(&mut self, handler: &mut impl GameIpcHandler) -> Result<()> {
        loop {
            let frame = match self.transport.recv() {
                Ok(frame) => frame,
                Err(Error::Closed) => return Ok(()),
                Err(e) => return Err(e),
            };
            let request = LauncherboundIpcMessage::decode(&frame)?;
            for action in handler.on_request(&request) {
                match action {
                    Outbound::Response {
                        request_id,
                        output,
                    } => self
                        .transport
                        .send(&GameboundIpcMessage::RpcResponse(IpcRpcResponse {
                            request_id,
                            output,
                        })
                        .encode())?,
                    Outbound::Push(any) => self.send_any(&any)?,
                }
            }
        }
    }
}
