//! Lunar Client's network/auth stack, reconstructed from `research/66` §1.
//!
//! The pieces map one-to-one onto the client:
//!
//! - [`endpoints`] - production/development service URLs, `serviceOverride*`
//!   resolution, the release-build dev lock, `User-Agent` and `X-Initiator`.
//! - [`proto`] - bounded hand-written protobuf codec plus the handshake,
//!   authenticator and RPC envelopes.
//! - [`ws`] - the [`ws::WsTransport`] trait, a scripted mock, and the real
//!   RFC 6455 client behind the `native-ws` feature; DNS is single-flight with a
//!   30 s cap.
//! - [`rpc`] - request ids, one-minute callback expiry, push routing and the
//!   rich-close reconnect hint/JWT.
//! - [`crypto`] - SHA-1 server hash, AES-GCM JWT decryption and RSA PKCS#1 v1.5
//!   public-key encryption.
//! - [`auth`] - the Hello -> RSA/AES -> joinServer -> AuthSuccess exchange and
//!   its explicit error mapping.
//! - [`reconnect`] - 15 s/1 s exponential backoff to 120 s with no jitter,
//!   30 s heartbeat, and the 1000-then-1006 close sequence.
//!
//! Nothing here contacts a live service by itself: the transport is injected
//! and the tests drive [`ws::MockWsTransport`] only.

pub mod auth;
pub mod crypto;
pub mod endpoints;
pub mod proto;
pub mod reconnect;
pub mod rpc;
pub mod social;
pub mod ws;

pub use auth::{AuthFailure, AuthState, Authenticator, JoinGate, SessionJoin};
pub use endpoints::{
    resolve_endpoints, BuildMode, EndpointEnvironment, EndpointSource, ServiceEndpoints, ServiceKind,
    GAME_WEBSOCKET_INITIATOR, X_INITIATOR_HEADER,
};
pub use proto::{
    AuthClientbound, AuthServerbound, ClientboundMessage, Handshake, RpcRequest, RpcResponse,
    SessionIdentifyPush,
};
pub use reconnect::{
    CloseAction, CloseSequence, Heartbeat, ReconnectPolicy, ReconnectState, HEARTBEAT_PERIOD,
    RECONNECT_CAP,
};
pub use rpc::{InboundEvent, ReconnectDelay, RichClose, RpcChannel, RpcError, RPC_CALLBACK_TTL};
pub use ws::{
    DnsError, DnsGate, MockWsTransport, WsError, WsMessage, WsTransport, CONNECT_TIMEOUT,
    DNS_TIMEOUT, HANDSHAKE_DEADLINE,
};
