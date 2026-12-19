//! Service names and RPC call construction for GameIPC.
//!
//! Every request in the protocol envelope carries the service, the method, the
//! short input name and the fully-qualified input name. [`RpcCall`] fills all
//! of them from one typed request so call sites cannot drift from the schema.

use super::messages::{Any, LauncherboundIpcMessage};
use super::wire::GameIpcMessage;

/// Package that holds the IPC envelope messages.
pub const PROTOCOL_PACKAGE: &str = "lunarclient.gameipc.protocol.v1";

/// Prefix `google.protobuf.Any` uses for type URLs.
pub const ANY_TYPE_PREFIX: &str = "type.googleapis.com/";

/// Handshake service name.
///
/// The harvested schemas define the handshake *payload* but no service, so
/// this name and the `Handshake` method are ours; see [`super::client`].
pub const HANDSHAKE_SERVICE: &str = "lunarclient.gameipc.handshake.v1.HandshakeService";

/// Handshake method name.
pub const HANDSHAKE_METHOD: &str = "Handshake";

/// A GameIPC service, with the proto package it lives in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Service {
    Handshake,
    Launch,
    Auth,
    Browser,
    Chat,
    Location,
    PayNow,
    Promotion,
    Store,
    Styngr,
    Tebex,
}

impl Service {
    /// Proto package, e.g. `lunarclient.gameipc.launch.v1`.
    pub const fn package(self) -> &'static str {
        match self {
            Service::Handshake => "lunarclient.gameipc.handshake.v1",
            Service::Launch => "lunarclient.gameipc.launch.v1",
            Service::Auth => "lunarclient.gameipc.auth.v1",
            Service::Browser => "lunarclient.gameipc.browser.v1",
            Service::Chat => "lunarclient.gameipc.chat.v1",
            Service::Location => "lunarclient.gameipc.location.v1",
            Service::PayNow => "lunarclient.gameipc.paynow.v1",
            Service::Promotion => "lunarclient.gameipc.promotion.v1",
            Service::Store => "lunarclient.gameipc.store.v1",
            Service::Styngr => "lunarclient.gameipc.styngr.v1",
            Service::Tebex => "lunarclient.gameipc.tebex.v1",
        }
    }

    /// Short service name as it appears in the proto.
    pub const fn service_name(self) -> &'static str {
        match self {
            Service::Handshake => "HandshakeService",
            Service::Launch => "LaunchService",
            Service::Auth => "AuthService",
            Service::Browser => "BrowserService",
            Service::Chat => "ChatService",
            Service::Location => "LocationService",
            Service::PayNow => "PayNowService",
            Service::Promotion => "PromotionService",
            Service::Store => "StoreService",
            Service::Styngr => "StyngrRadioService",
            Service::Tebex => "TebexService",
        }
    }

    /// Fully-qualified service name, e.g.
    /// `lunarclient.gameipc.launch.v1.LaunchService`.
    pub fn full_name(self) -> String {
        format!("{}.{}", self.package(), self.service_name())
    }

    /// Fully-qualified name of a message in this service's package.
    pub fn message_name(self, short: &str) -> String {
        format!("{}.{short}", self.package())
    }

    /// `google.protobuf.Any` type URL for a push in this package.
    pub fn type_url(self, short: &str) -> String {
        format!("{ANY_TYPE_PREFIX}{}.{short}", self.package())
    }
}

/// One RPC request, ready to put in a [`LauncherboundIpcMessage`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RpcCall {
    /// Service the method belongs to.
    pub service: Service,
    /// Method name, e.g. `LaunchGame`.
    pub method: &'static str,
    /// Short request message name, e.g. `LaunchGameRequest`.
    pub input_name: &'static str,
    /// Fully-qualified request message name.
    pub input_full_name: String,
    /// Encoded request body.
    pub input: Vec<u8>,
}

impl RpcCall {
    /// Build a call from a typed request.
    pub fn new<M: GameIpcMessage>(service: Service, method: &'static str, input: &M) -> Self {
        Self {
            service,
            method,
            input_name: M::NAME,
            input_full_name: service.message_name(M::NAME),
            input: input.encode(),
        }
    }

    /// `package.Service/Method`, as carried in field 6.
    pub fn full_method(&self) -> String {
        format!("{}/{}", self.service.full_name(), self.method)
    }

    /// Wrap the call in the envelope with a request id.
    ///
    /// `service` carries the fully-qualified service name and `full_method`
    /// repeats it with the method. The dump does not say whether the server
    /// expects the short (`launch.v1.LaunchService`) or fully-qualified form
    /// in field 2 - `research/93` records the same ambiguity for the game
    /// websocket - so this is the documented assumption of this build.
    pub fn to_message(&self, request_id: &[u8]) -> LauncherboundIpcMessage {
        LauncherboundIpcMessage {
            request_id: request_id.to_vec(),
            service: self.service.full_name(),
            method: self.method.to_string(),
            input: self.input.clone(),
            full_method: self.full_method(),
            input_name: self.input_name.to_string(),
            input_full_name: self.input_full_name.clone(),
        }
    }
}

/// Build an `Any` for a push message.
pub fn push_any<M: GameIpcMessage>(service: Service, message: &M) -> Any {
    Any {
        type_url: service.type_url(M::NAME),
        value: message.encode(),
    }
}
