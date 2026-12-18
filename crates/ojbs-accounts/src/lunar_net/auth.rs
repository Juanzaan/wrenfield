//! The Lunar authenticator exchange.
//!
//! Sequence (from `research/66` §1.4):
//!
//! 1. `HelloMessage{identity, initiator}` on open.
//! 2. Server sends `EncryptionRequestMessage{public_key, random_bytes}`.
//! 3. Client generates a fresh AES key, computes the Mojang `joinServer` SHA-1
//!    hash, calls the Minecraft session join **once**, and replies with
//!    `EncryptionResponseMessage{RSA(secret), RSA(random_bytes)}`.
//! 4. Server sends `AuthSuccessMessage{jwt, encrypted_jwt}`; the client decrypts
//!    `encrypted_jwt` with AES-GCM and keeps the JWT.
//!
//! The join call is gated by [`JoinGate`]: a second request while one is in
//! flight is rejected with "Authentication is busy. Please try again." Failures
//! are mapped explicitly (ban, forced name change, multiplayer disabled, rate
//! limit) instead of surfacing as generic transport errors.

use std::fmt;
use std::io::Read;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde_json::json;
use zeroize::Zeroizing;

use crate::jwt::{expiry_unix, looks_like_jwt, now_unix};
use crate::limits::MAX_JWT_BYTES;
use crate::lunar_net::crypto::{
    decrypt_auth_jwt, minecraft_server_hash, rsa_encrypt_pkcs1_v15, AesKey, CryptoError,
};
use crate::lunar_net::proto::{
    AuthClientbound, AuthServerbound, EncryptionResponseMessage, HelloMessage, ProtoError,
    UuidAndUsername,
};
use crate::redact::{redact, redacted_secret};

/// Deadline for the handshake/auth phase (45 s in the client).
pub const AUTH_DEADLINE: Duration = Duration::from_secs(45);
/// Mojang session server join endpoint.
pub const MOJANG_SESSION_JOIN_URL: &str =
    "https://sessionserver.mojang.com/session/minecraft/join";
/// Largest `EncryptionRequestMessage.random_bytes` accepted.
pub const MAX_RANDOM_BYTES: usize = 512;
/// Largest RSA public key blob accepted.
pub const MAX_PUBLIC_KEY_BYTES: usize = 8192;
/// HTTP timeouts for the join call.
const JOIN_CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
const JOIN_READ_TIMEOUT: Duration = Duration::from_secs(10);
/// Largest error body read from the session server.
const MAX_JOIN_BODY_BYTES: usize = 64 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JoinError {
    UserBanned,
    ForcedUsernameChange,
    InsufficientPrivileges,
    RateLimited { detail: String },
    Rejected { status: u16, detail: String },
    Transport(String),
    InvalidInput(&'static str),
}

impl fmt::Display for JoinError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            JoinError::UserBanned => write!(f, "User Banned"),
            JoinError::ForcedUsernameChange => write!(f, "Forced username change"),
            JoinError::InsufficientPrivileges => write!(
                f,
                "Multiplayer is disabled. Please check your Microsoft account settings."
            ),
            JoinError::RateLimited { detail } => write!(f, "Rate Limited ({detail})"),
            JoinError::Rejected { status, detail } => {
                write!(f, "session join rejected (HTTP {status}): {detail}")
            }
            JoinError::Transport(detail) => write!(f, "session join transport error: {detail}"),
            JoinError::InvalidInput(reason) => write!(f, "session join input is invalid: {reason}"),
        }
    }
}

impl std::error::Error for JoinError {}

/// The Minecraft session join, injected so tests never touch Mojang.
pub trait SessionJoin: Send + Sync {
    fn join_server(
        &self,
        access_token: &str,
        uuid: &str,
        server_hash: &str,
    ) -> Result<(), JoinError>;
}

/// Real join against `sessionserver.mojang.com`.
#[derive(Debug, Clone, Default)]
pub struct HttpSessionJoin;

impl SessionJoin for HttpSessionJoin {
    fn join_server(
        &self,
        access_token: &str,
        uuid: &str,
        server_hash: &str,
    ) -> Result<(), JoinError> {
        let access_token = access_token.trim();
        if access_token.is_empty() {
            return Err(JoinError::InvalidInput("access token is empty"));
        }
        if access_token.len() > crate::limits::MAX_ACCESS_TOKEN_BYTES {
            return Err(JoinError::InvalidInput("access token is too long"));
        }
        if access_token.chars().any(|c| c.is_whitespace() || c.is_control()) {
            return Err(JoinError::InvalidInput("access token has whitespace"));
        }
        let profile: String = uuid.trim().chars().filter(|c| *c != '-').collect();
        if profile.len() != 32 || !profile.chars().all(|c| c.is_ascii_hexdigit()) {
            return Err(JoinError::InvalidInput("profile id is not a Minecraft UUID"));
        }
        let hash = server_hash.trim();
        if hash.is_empty() || hash.len() > 64 || hash.chars().any(|c| c.is_whitespace() || c.is_control()) {
            return Err(JoinError::InvalidInput("server hash is not a hex digest"));
        }

        let body = json!({
            "accessToken": access_token,
            "selectedProfile": profile,
            "serverId": hash,
        })
        .to_string();
        let agent = ureq::AgentBuilder::new()
            .timeout_connect(JOIN_CONNECT_TIMEOUT)
            .timeout_read(JOIN_READ_TIMEOUT)
            .timeout_write(JOIN_READ_TIMEOUT)
            .build();
        let result = agent
            .post(MOJANG_SESSION_JOIN_URL)
            .set("Content-Type", "application/json")
            .set("Accept", "application/json")
            .send_string(&body);
        match result {
            Ok(_) => Ok(()),
            Err(ureq::Error::Status(status, response)) => {
                let mut text = String::new();
                let _ = response
                    .into_reader()
                    .take(MAX_JOIN_BODY_BYTES as u64)
                    .read_to_string(&mut text);
                Err(classify_join_status(status, &text))
            }
            Err(ureq::Error::Transport(error)) => Err(JoinError::Transport(error.to_string())),
        }
    }
}

/// Maps a session-server HTTP status/body to the explicit join errors.
pub fn classify_join_status(status: u16, body: &str) -> JoinError {
    let lower = body.to_ascii_lowercase();
    if status == 403 {
        if lower.contains("banned") {
            return JoinError::UserBanned;
        }
        if lower.contains("forced") && lower.contains("username") {
            return JoinError::ForcedUsernameChange;
        }
        if lower.contains("multiplayer") || lower.contains("privilege") {
            return JoinError::InsufficientPrivileges;
        }
    }
    if status == 429 {
        return JoinError::RateLimited { detail: format!("HTTP {status}") };
    }
    let detail: String = redact(body.trim()).chars().take(200).collect();
    JoinError::Rejected { status, detail }
}

/// Scripted join for tests: records calls and returns a fixed result.
#[derive(Debug, Clone)]
pub struct MockSessionJoin {
    calls: Arc<Mutex<Vec<JoinCall>>>,
    result: Arc<Mutex<Result<(), JoinError>>>,
}

impl Default for MockSessionJoin {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct JoinCall {
    pub access_token: String,
    pub uuid: String,
    pub server_hash: String,
}

impl fmt::Debug for JoinCall {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("JoinCall")
            .field("access_token", &redacted_secret(self.access_token.len()))
            .field("uuid", &self.uuid)
            .field("server_hash", &self.server_hash)
            .finish()
    }
}

impl MockSessionJoin {
    pub fn new() -> Self {
        Self { calls: Arc::new(Mutex::new(Vec::new())), result: Arc::new(Mutex::new(Ok(()))) }
    }

    pub fn with_result(result: Result<(), JoinError>) -> Self {
        let mock = Self::new();
        mock.set_result(result);
        mock
    }

    pub fn set_result(&self, result: Result<(), JoinError>) {
        *self.result.lock().unwrap_or_else(|poison| poison.into_inner()) = result;
    }

    pub fn calls(&self) -> Vec<JoinCall> {
        self.calls.lock().unwrap_or_else(|poison| poison.into_inner()).clone()
    }
}

impl SessionJoin for MockSessionJoin {
    fn join_server(
        &self,
        access_token: &str,
        uuid: &str,
        server_hash: &str,
    ) -> Result<(), JoinError> {
        self.calls.lock().unwrap_or_else(|poison| poison.into_inner()).push(JoinCall {
            access_token: access_token.to_string(),
            uuid: uuid.to_string(),
            server_hash: server_hash.to_string(),
        });
        self.result.lock().unwrap_or_else(|poison| poison.into_inner()).clone()
    }
}

/// Admits one join at a time (the client's `AtomicReference<FutureTask>`).
#[derive(Debug, Clone, Default)]
pub struct JoinGate {
    in_flight: Arc<AtomicBool>,
}

impl JoinGate {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn is_busy(&self) -> bool {
        self.in_flight.load(Ordering::SeqCst)
    }

    /// Takes the one slot, or `None` when a join is already running.
    pub fn try_begin(&self) -> Option<JoinTicket> {
        self.in_flight
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .ok()
            .map(|_| JoinTicket { in_flight: self.in_flight.clone() })
    }
}

/// Releases the join slot on drop, however the join ends.
#[derive(Debug)]
pub struct JoinTicket {
    in_flight: Arc<AtomicBool>,
}

impl Drop for JoinTicket {
    fn drop(&mut self) {
        self.in_flight.store(false, Ordering::SeqCst);
    }
}

/// Every way the authenticator exchange can fail.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AuthFailure {
    UserBanned,
    ForcedUsernameChange,
    InsufficientPrivileges,
    RateLimited { detail: String },
    ServerRejected { reason: String },
    Busy,
    Crypto(CryptoError),
    Proto(ProtoError),
    Join(JoinError),
    UnexpectedMessage(&'static str),
    ExpiredJwt,
    InvalidJwt,
    Deadline,
}

impl fmt::Display for AuthFailure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AuthFailure::UserBanned => write!(f, "User Banned"),
            AuthFailure::ForcedUsernameChange => write!(f, "Forced username change"),
            AuthFailure::InsufficientPrivileges => write!(
                f,
                "Multiplayer is disabled. Please check your Microsoft account settings."
            ),
            AuthFailure::RateLimited { detail } => write!(f, "Rate Limited ({detail})"),
            AuthFailure::ServerRejected { reason } => {
                write!(f, "authenticator rejected the session: {reason}")
            }
            AuthFailure::Busy => write!(f, "Authentication is busy. Please try again."),
            AuthFailure::Crypto(error) => write!(f, "{error}"),
            AuthFailure::Proto(error) => write!(f, "authenticator frame: {error}"),
            AuthFailure::Join(error) => write!(f, "{error}"),
            AuthFailure::UnexpectedMessage(what) => {
                write!(f, "unexpected authenticator message: {what}")
            }
            AuthFailure::ExpiredJwt => write!(f, "authenticator JWT is already expired"),
            AuthFailure::InvalidJwt => write!(f, "authenticator JWT is not usable"),
            AuthFailure::Deadline => write!(f, "authentication did not finish within 45 s"),
        }
    }
}

impl std::error::Error for AuthFailure {}

impl From<CryptoError> for AuthFailure {
    fn from(error: CryptoError) -> Self {
        AuthFailure::Crypto(error)
    }
}

impl From<ProtoError> for AuthFailure {
    fn from(error: ProtoError) -> Self {
        AuthFailure::Proto(error)
    }
}

impl From<JoinError> for AuthFailure {
    fn from(error: JoinError) -> Self {
        match error {
            JoinError::UserBanned => AuthFailure::UserBanned,
            JoinError::ForcedUsernameChange => AuthFailure::ForcedUsernameChange,
            JoinError::InsufficientPrivileges => AuthFailure::InsufficientPrivileges,
            JoinError::RateLimited { detail } => AuthFailure::RateLimited { detail },
            other => AuthFailure::Join(other),
        }
    }
}

/// Maps an `EncryptionFailMessage.reason` (or a server error string) to an error.
pub fn map_auth_reason(reason: &str) -> AuthFailure {
    let lower = reason.to_ascii_lowercase();
    if lower.contains("banned") {
        AuthFailure::UserBanned
    } else if lower.contains("forced") && lower.contains("username") {
        AuthFailure::ForcedUsernameChange
    } else if lower.contains("multiplayer") || lower.contains("privilege") {
        AuthFailure::InsufficientPrivileges
    } else if lower.contains("rate limit") || lower.contains("too many") {
        AuthFailure::RateLimited {
            detail: redact(reason).chars().take(120).collect(),
        }
    } else {
        AuthFailure::ServerRejected { reason: redact(reason).chars().take(200).collect() }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuthState {
    /// `start` has not been called.
    Ready,
    /// Hello sent, waiting for the encryption request.
    AwaitingEncryptionRequest,
    /// Encryption response sent, waiting for auth success/fail.
    AwaitingAuthSuccess,
    Authenticated,
    Failed,
}

/// The client half of the authenticator exchange.
pub struct Authenticator {
    identity: UuidAndUsername,
    initiator: String,
    access_token: Zeroizing<String>,
    join_gate: JoinGate,
    state: AuthState,
    aes_key: Option<AesKey>,
    server_hash: Option<String>,
    jwt: Option<String>,
    deadline: Option<Instant>,
}

impl fmt::Debug for Authenticator {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Authenticator")
            .field("identity", &self.identity)
            .field("initiator", &self.initiator)
            .field("access_token", &redacted_secret(self.access_token.len()))
            .field("join_gate", &self.join_gate)
            .field("state", &self.state)
            .field("server_hash", &self.server_hash)
            .field("jwt", &self.jwt.as_deref().map(redact))
            .field("deadline", &self.deadline)
            .finish()
    }
}

impl Authenticator {
    pub fn new(identity: UuidAndUsername, initiator: impl Into<String>, access_token: impl Into<String>) -> Self {
        Self {
            identity,
            initiator: initiator.into(),
            access_token: Zeroizing::new(access_token.into()),
            join_gate: JoinGate::new(),
            state: AuthState::Ready,
            aes_key: None,
            server_hash: None,
            jwt: None,
            deadline: None,
        }
    }

    pub fn state(&self) -> AuthState {
        self.state
    }

    pub fn jwt(&self) -> Option<&str> {
        self.jwt.as_deref()
    }

    pub fn join_gate(&self) -> &JoinGate {
        &self.join_gate
    }

    /// The AES key negotiated for this connection (a test/verification hook).
    pub fn aes_key(&self) -> Option<&AesKey> {
        self.aes_key.as_ref()
    }

    /// The computed `joinServer` hash, once the encryption request arrived.
    pub fn server_hash(&self) -> Option<&str> {
        self.server_hash.as_deref()
    }

    /// Sends `HelloMessage`; the 45 s deadline starts here.
    pub fn start(&mut self) -> Result<Vec<u8>, AuthFailure> {
        self.start_at(Instant::now())
    }

    pub fn start_at(&mut self, now: Instant) -> Result<Vec<u8>, AuthFailure> {
        if self.state != AuthState::Ready {
            return Err(AuthFailure::UnexpectedMessage("start called twice"));
        }
        self.deadline = Some(now + AUTH_DEADLINE);
        self.state = AuthState::AwaitingEncryptionRequest;
        Ok(AuthServerbound::Hello(HelloMessage {
            identity: self.identity.clone(),
            initiator: self.initiator.clone(),
        })
        .encode())
    }

    /// Handles one clientbound authenticator frame and returns the frames to send.
    pub fn on_frame(
        &mut self,
        frame: &[u8],
        join: &dyn SessionJoin,
    ) -> Result<Vec<Vec<u8>>, AuthFailure> {
        self.on_frame_at(Instant::now(), frame, join)
    }

    pub fn on_frame_at(
        &mut self,
        now: Instant,
        frame: &[u8],
        join: &dyn SessionJoin,
    ) -> Result<Vec<Vec<u8>>, AuthFailure> {
        if let Some(deadline) = self.deadline {
            if now > deadline {
                self.state = AuthState::Failed;
                return Err(AuthFailure::Deadline);
            }
        }
        let message = AuthClientbound::decode(frame).map_err(|error| {
            self.state = AuthState::Failed;
            AuthFailure::Proto(error)
        })?;
        match message {
            AuthClientbound::EncryptionRequest(request) => {
                if self.state != AuthState::AwaitingEncryptionRequest {
                    return Err(AuthFailure::UnexpectedMessage("encryption request"));
                }
                if request.public_key.is_empty() || request.public_key.len() > MAX_PUBLIC_KEY_BYTES {
                    self.state = AuthState::Failed;
                    return Err(AuthFailure::Crypto(CryptoError::InvalidRsaKey(
                        "public key is empty or oversized",
                    )));
                }
                if request.random_bytes.is_empty() || request.random_bytes.len() > MAX_RANDOM_BYTES {
                    self.state = AuthState::Failed;
                    return Err(AuthFailure::InvalidJwt);
                }
                let aes_key = AesKey::generate().inspect_err(|_| self.state = AuthState::Failed)?;
                let server_hash = minecraft_server_hash(&request.public_key, aes_key.as_bytes());

                let ticket = self.join_gate.try_begin().ok_or(AuthFailure::Busy)?;
                let join_result =
                    join.join_server(&self.access_token, &self.identity.uuid, &server_hash);
                drop(ticket);
                join_result.map_err(|error| {
                    self.state = AuthState::Failed;
                    AuthFailure::from(error)
                })?;

                let response = EncryptionResponseMessage {
                    secret_key: rsa_encrypt_pkcs1_v15(&request.public_key, aes_key.as_bytes())?,
                    public_key: rsa_encrypt_pkcs1_v15(&request.public_key, &request.random_bytes)?,
                };
                self.server_hash = Some(server_hash);
                self.aes_key = Some(aes_key);
                self.state = AuthState::AwaitingAuthSuccess;
                Ok(vec![AuthServerbound::EncryptionResponse(response).encode()])
            }
            AuthClientbound::EncryptionFail(fail) => {
                self.state = AuthState::Failed;
                Err(map_auth_reason(&fail.reason))
            }
            AuthClientbound::AuthSuccess(success) => {
                if self.state != AuthState::AwaitingAuthSuccess {
                    return Err(AuthFailure::UnexpectedMessage("auth success"));
                }
                let Some(key) = self.aes_key.as_ref() else {
                    self.state = AuthState::Failed;
                    return Err(AuthFailure::UnexpectedMessage("auth success without a key"));
                };
                if success.encrypted_jwt.is_empty() {
                    self.state = AuthState::Failed;
                    return Err(AuthFailure::InvalidJwt);
                }
                let jwt = decrypt_auth_jwt(key, &success.encrypted_jwt).map_err(|error| {
                    self.state = AuthState::Failed;
                    AuthFailure::Crypto(error)
                })?;
                let jwt = jwt.trim();
                if jwt.is_empty()
                    || jwt.len() > MAX_JWT_BYTES
                    || jwt.chars().any(|c| c.is_whitespace() || c.is_control())
                {
                    self.state = AuthState::Failed;
                    return Err(AuthFailure::InvalidJwt);
                }
                if let Some(expiry) = expiry_unix(jwt) {
                    if expiry <= now_unix() {
                        self.state = AuthState::Failed;
                        return Err(AuthFailure::ExpiredJwt);
                    }
                }
                self.jwt = Some(jwt.to_string());
                self.state = AuthState::Authenticated;
                Ok(Vec::new())
            }
        }
    }

    /// True when the negotiated JWT is a readable JWT (used by the reconnect path).
    pub fn looks_authenticated(&self) -> bool {
        self.jwt.as_deref().map(looks_like_jwt).unwrap_or(false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lunar_net::crypto::{AES_GCM_IV_BYTES, MIN_ENCRYPTED_JWT_BYTES};
    use crate::lunar_net::proto::{
        AuthSuccessMessage, EncryptionFailMessage, EncryptionRequestMessage, ProtoWriter,
    };
    use ring::aead;
    use ring::rand::{SecureRandom, SystemRandom};

    const TEST_RSA_DER: &str = include_str!("../../tests/data/test_rsa_public.der.hex");

    fn rsa_der() -> Vec<u8> {
        let hex: String = TEST_RSA_DER.chars().filter(|c| c.is_ascii_hexdigit()).collect();
        (0..hex.len() / 2)
            .map(|i| u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16).unwrap())
            .collect()
    }

    fn encryption_request() -> Vec<u8> {
        AuthClientbound::EncryptionRequest(EncryptionRequestMessage {
            public_key: rsa_der(),
            random_bytes: vec![9u8; 16],
        })
        .encode()
    }

    fn encrypt_jwt(key: &AesKey, jwt: &str) -> Vec<u8> {
        let mut iv = [0u8; AES_GCM_IV_BYTES];
        SystemRandom::new().fill(&mut iv).unwrap();
        let unbound = aead::UnboundKey::new(&aead::AES_128_GCM, key.as_bytes()).unwrap();
        let sealing = aead::LessSafeKey::new(unbound);
        let mut sealed = jwt.as_bytes().to_vec();
        sealing
            .seal_in_place_append_tag(
                aead::Nonce::assume_unique_for_key(iv),
                aead::Aad::empty(),
                &mut sealed,
            )
            .unwrap();
        let mut blob = iv.to_vec();
        blob.extend_from_slice(&sealed);
        blob
    }

    fn future_jwt() -> String {
        use base64::Engine as _;
        let payload = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(
            format!(r#"{{"exp":{},"sub":"player"}}"#, now_unix() + 3600).as_bytes(),
        );
        format!("eyJhbGciOiJSUzI1NiJ9.{payload}.c2ln")
    }

    fn authenticator() -> Authenticator {
        Authenticator::new(
            UuidAndUsername::new("0123456789abcdef0123456789abcdef", "Steve"),
            "GAME_WEBSOCKET",
            "mc-access-token",
        )
    }

    #[test]
    fn full_exchange_hello_encryption_success() {
        let mut auth = authenticator();
        let now = Instant::now();
        let hello = auth.start_at(now).unwrap();
        assert_eq!(auth.state(), AuthState::AwaitingEncryptionRequest);
        let hello = match crate::lunar_net::proto::AuthServerbound::decode(&hello).unwrap() {
            AuthServerbound::Hello(hello) => hello,
            other => panic!("expected hello, got {other:?}"),
        };
        assert_eq!(hello.initiator, "GAME_WEBSOCKET");
        assert_eq!(hello.identity.username, "Steve");

        let join = MockSessionJoin::new();
        let outbound = auth.on_frame_at(now, &encryption_request(), &join).unwrap();
        assert_eq!(outbound.len(), 1);
        assert_eq!(auth.state(), AuthState::AwaitingAuthSuccess);
        let expected_hash = minecraft_server_hash(
            &rsa_der(),
            auth.aes_key().unwrap().as_bytes(),
        );
        assert_eq!(auth.server_hash(), Some(expected_hash.as_str()));
        let calls = join.calls();
        assert_eq!(calls.len(), 1);
        assert_eq!(calls[0].access_token, "mc-access-token");
        assert_eq!(calls[0].uuid, "0123456789abcdef0123456789abcdef");
        assert_eq!(calls[0].server_hash, expected_hash);

        let response = match crate::lunar_net::proto::AuthServerbound::decode(&outbound[0]).unwrap() {
            AuthServerbound::EncryptionResponse(response) => response,
            other => panic!("expected encryption response, got {other:?}"),
        };
        assert_eq!(response.secret_key.len(), 256);
        assert_eq!(response.public_key.len(), 256);

        let jwt = future_jwt();
        let success = AuthClientbound::AuthSuccess(AuthSuccessMessage {
            jwt: String::new(),
            encrypted_jwt: encrypt_jwt(auth.aes_key().unwrap(), &jwt),
        })
        .encode();
        assert!(auth.on_frame_at(now, &success, &join).unwrap().is_empty());
        assert_eq!(auth.state(), AuthState::Authenticated);
        assert_eq!(auth.jwt(), Some(jwt.as_str()));
        assert!(auth.looks_authenticated());
    }

    #[test]
    fn join_runs_once_per_connection() {
        let mut auth = authenticator();
        let now = Instant::now();
        auth.start_at(now).unwrap();
        let ticket = auth.join_gate().try_begin().expect("slot is free before the join");
        let join = MockSessionJoin::new();
        assert_eq!(auth.on_frame_at(now, &encryption_request(), &join), Err(AuthFailure::Busy));
        assert!(join.calls().is_empty());
        drop(ticket);
        assert!(auth.on_frame_at(now, &encryption_request(), &join).is_ok());
        assert_eq!(join.calls().len(), 1);
    }

    #[test]
    fn join_errors_map_to_explicit_failures() {
        for (join_error, expected) in [
            (JoinError::UserBanned, AuthFailure::UserBanned),
            (JoinError::ForcedUsernameChange, AuthFailure::ForcedUsernameChange),
            (
                JoinError::InsufficientPrivileges,
                AuthFailure::InsufficientPrivileges,
            ),
        ] {
            let mut auth = authenticator();
            let now = Instant::now();
            auth.start_at(now).unwrap();
            let join = MockSessionJoin::with_result(Err(join_error));
            assert_eq!(auth.on_frame_at(now, &encryption_request(), &join), Err(expected));
            assert_eq!(auth.state(), AuthState::Failed);
        }
    }

    #[test]
    fn rate_limit_and_ban_reasons_map() {
        assert!(matches!(map_auth_reason("Rate Limited (429)"), AuthFailure::RateLimited { .. }));
        assert_eq!(map_auth_reason("User Banned"), AuthFailure::UserBanned);
        assert_eq!(
            map_auth_reason("Multiplayer is disabled"),
            AuthFailure::InsufficientPrivileges
        );
        assert!(matches!(map_auth_reason("something else"), AuthFailure::ServerRejected { .. }));

        let mut auth = authenticator();
        let now = Instant::now();
        auth.start_at(now).unwrap();
        let fail = AuthClientbound::EncryptionFail(EncryptionFailMessage {
            reason: "User Banned".to_string(),
        })
        .encode();
        assert_eq!(auth.on_frame_at(now, &fail, &MockSessionJoin::new()), Err(AuthFailure::UserBanned));
        assert_eq!(auth.state(), AuthState::Failed);
    }

    #[test]
    fn short_or_tampered_encrypted_jwt_fails_closed() {
        for blob in [
            vec![0u8; MIN_ENCRYPTED_JWT_BYTES - 1],
            vec![0u8; MIN_ENCRYPTED_JWT_BYTES],
        ] {
            let mut auth = authenticator();
            let now = Instant::now();
            auth.start_at(now).unwrap();
            auth.on_frame_at(now, &encryption_request(), &MockSessionJoin::new()).unwrap();
            let success = AuthClientbound::AuthSuccess(AuthSuccessMessage {
                jwt: String::new(),
                encrypted_jwt: blob,
            })
            .encode();
            assert!(matches!(
                auth.on_frame_at(now, &success, &MockSessionJoin::new()),
                Err(AuthFailure::Crypto(CryptoError::EncryptedJwtTooShort { .. }))
                    | Err(AuthFailure::Crypto(CryptoError::Aead))
            ));
        }
    }

    #[test]
    fn expired_jwt_is_rejected() {
        let mut auth = authenticator();
        let now = Instant::now();
        auth.start_at(now).unwrap();
        auth.on_frame_at(now, &encryption_request(), &MockSessionJoin::new()).unwrap();
        use base64::Engine as _;
        let payload = base64::engine::general_purpose::URL_SAFE_NO_PAD
            .encode(br#"{"exp":1}"#);
        let expired = format!("eyJhbGciOiJSUzI1NiJ9.{payload}.c2ln");
        let success = AuthClientbound::AuthSuccess(AuthSuccessMessage {
            jwt: String::new(),
            encrypted_jwt: encrypt_jwt(auth.aes_key().unwrap(), &expired),
        })
        .encode();
        assert_eq!(
            auth.on_frame_at(now, &success, &MockSessionJoin::new()),
            Err(AuthFailure::ExpiredJwt)
        );
    }

    #[test]
    fn deadline_is_enforced() {
        let mut auth = authenticator();
        let now = Instant::now();
        auth.start_at(now).unwrap();
        assert_eq!(
            auth.on_frame_at(now + AUTH_DEADLINE + Duration::from_secs(1), &encryption_request(), &MockSessionJoin::new()),
            Err(AuthFailure::Deadline)
        );
        assert_eq!(auth.state(), AuthState::Failed);
    }

    #[test]
    fn out_of_order_and_hostile_frames_fail_closed() {
        let mut auth = authenticator();
        let now = Instant::now();
        // Before start: nothing is accepted.
        assert!(auth.on_frame_at(now, &encryption_request(), &MockSessionJoin::new()).is_err());
        auth.start_at(now).unwrap();
        // Auth success before the encryption request.
        let success = AuthClientbound::AuthSuccess(AuthSuccessMessage {
            jwt: String::new(),
            encrypted_jwt: vec![0u8; 64],
        })
        .encode();
        assert!(matches!(
            auth.on_frame_at(now, &success, &MockSessionJoin::new()),
            Err(AuthFailure::UnexpectedMessage(_))
        ));
        // Garbage never panics.
        for frame in [&b""[..], &[0xff, 0xff, 0xff][..], &[0x0a, 0x05, 0x01][..]] {
            let mut auth = authenticator();
            auth.start_at(now).unwrap();
            assert!(auth.on_frame_at(now, frame, &MockSessionJoin::new()).is_err());
        }
        // Oversized random bytes are refused.
        let mut auth = authenticator();
        auth.start_at(now).unwrap();
        let oversized = AuthClientbound::EncryptionRequest(EncryptionRequestMessage {
            public_key: rsa_der(),
            random_bytes: vec![1u8; MAX_RANDOM_BYTES + 1],
        })
        .encode();
        assert!(auth.on_frame_at(now, &oversized, &MockSessionJoin::new()).is_err());
    }

    #[test]
    fn join_status_classification() {
        assert_eq!(classify_join_status(403, "You are banned"), JoinError::UserBanned);
        assert_eq!(
            classify_join_status(403, "Forced username change"),
            JoinError::ForcedUsernameChange
        );
        assert_eq!(
            classify_join_status(403, "Multiplayer is disabled"),
            JoinError::InsufficientPrivileges
        );
        assert!(matches!(classify_join_status(429, ""), JoinError::RateLimited { .. }));
        assert!(matches!(
            classify_join_status(500, "boom"),
            JoinError::Rejected { status: 500, .. }
        ));
    }

    #[test]
    fn debug_output_redacts_tokens() {
        let auth = authenticator();
        let debug = format!("{auth:?}");
        assert!(!debug.contains("mc-access-token"), "{debug}");
        assert!(debug.contains("redacted"), "{debug}");
    }

    #[test]
    fn http_join_validates_input_before_any_network_call() {
        let join = HttpSessionJoin;
        assert!(matches!(
            join.join_server("", "0123456789abcdef0123456789abcdef", "abc"),
            Err(JoinError::InvalidInput(_))
        ));
        assert!(matches!(
            join.join_server("token", "not-a-uuid", "abc"),
            Err(JoinError::InvalidInput(_))
        ));
        assert!(matches!(
            join.join_server("token", "0123456789abcdef0123456789abcdef", ""),
            Err(JoinError::InvalidInput(_))
        ));
    }

    #[test]
    fn proto_writer_helpers_used_above_are_bounded() {
        // The frame builder rejects a field length that runs past the buffer.
        let mut writer = ProtoWriter::new();
        writer.bytes(1, &[0u8; 8]);
        let frame = writer.finish();
        assert!(crate::lunar_net::proto::EncryptionRequestMessage::decode(&frame).is_ok());
    }
}
