//! End-to-end state machine over the mock transport: handshake -> session
//! identify -> RPC request/response -> callback expiry -> authenticator
//! exchange -> rich-close reconnect -> close sequence -> heartbeat.
//!
//! No socket is opened: both "connections" are `MockWsTransport`, and the
//! Mojang join is `MockSessionJoin`.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use ojbs_accounts::jwt::now_unix;
use ojbs_accounts::lunar_net::auth::{Authenticator, MockSessionJoin};
use ojbs_accounts::lunar_net::endpoints::{
    asset_headers, authenticator_headers, resolve_endpoints, user_agent, BuildMode, MapSource,
    GAME_WEBSOCKET_INITIATOR,
};
use ojbs_accounts::lunar_net::proto::{
    AnyMessage, AuthClientbound, AuthSuccessMessage, ClientboundMessage, EncryptionRequestMessage,
    GameHandshake, GameHeartbeatRequest, Handshake, IdentityType, LunarClientVersion,
    MinecraftIdentity, MinecraftVersion, RpcRequest, RpcResponse, SessionIdentifyPush,
    Timestamp, UuidAndUsername,
};
use ojbs_accounts::lunar_net::reconnect::{
    CloseAction, CloseSequence, Heartbeat, ReconnectState,
};
use ojbs_accounts::lunar_net::rpc::{InboundEvent, ReconnectDelay, RichClose, RpcChannel, RpcError};
use ojbs_accounts::lunar_net::ws::{MockWsTransport, WsTransport, CONNECT_TIMEOUT};

const UUID: &str = "0123456789abcdef0123456789abcdef";

fn rsa_der() -> Vec<u8> {
    let hex: String = include_str!("data/test_rsa_public.der.hex")
        .chars()
        .filter(|c| c.is_ascii_hexdigit())
        .collect();
    (0..hex.len() / 2)
        .map(|i| u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16).unwrap())
        .collect()
}

fn future_jwt() -> String {
    use base64::Engine as _;
    let payload = base64::engine::general_purpose::URL_SAFE_NO_PAD
        .encode(format!(r#"{{"exp":{},"sub":"{UUID}"}}"#, now_unix() + 3600).as_bytes());
    format!("eyJhbGciOiJSUzI1NiJ9.{payload}.c2ln")
}

fn encrypt_jwt(key: &ojbs_accounts::lunar_net::crypto::AesKey, jwt: &str) -> Vec<u8> {
    use ring::aead;
    use ring::rand::{SecureRandom, SystemRandom};
    let mut iv = [0u8; 12];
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

#[test]
fn mock_transport_drives_the_full_lunar_state_machine() {
    let t0 = Instant::now();
    let agent = user_agent("3.6.3");

    // --- Endpoints and headers -------------------------------------------
    let endpoints = resolve_endpoints(&MapSource::new(), BuildMode::Debug).unwrap();
    assert_eq!(endpoints.asset_websocket_url(), "wss://websocket.lunarclientprod.com/game");
    let asset_headers = asset_headers(&agent, Some("sentry-trace=1"));
    let auth_headers =
        authenticator_headers(&agent, None, GAME_WEBSOCKET_INITIATOR);

    // --- Asset socket: handshake is the first frame -----------------------
    let mut asset = MockWsTransport::new();
    asset
        .connect(&endpoints.asset_websocket_url(), &asset_headers, CONNECT_TIMEOUT)
        .unwrap();
    let handshake = Handshake {
        identity: Some(MinecraftIdentity {
            player: UuidAndUsername::new(UUID, "Steve"),
            identity_type: IdentityType::Microsoft,
            authenticator_jwt: "authenticator.jwt.value".to_string(),
            created_at: Some(Timestamp::new(1_700_000_000, 0)),
            owns_bedrock_edition: Some(true),
            ..Default::default()
        }),
        installation_id: "installation".to_string(),
        hwid: "hwid".to_string(),
        operating_system: "Windows 11".to_string(),
        cpu_architecture: "x86_64".to_string(),
        language: Some(ojbs_accounts::lunar_net::proto::Language {
            minecraft_code: "en_us".to_string(),
        }),
        game_handshake: Some(GameHandshake {
            minecraft_version: MinecraftVersion::new(47),
            lunar_client_version: LunarClientVersion {
                git_branch: "main".to_string(),
                git_commit: "deadbeef".to_string(),
                semver: "3.6.3".to_string(),
            },
            launch_id: "launch".to_string(),
            ..Default::default()
        }),
        ..Default::default()
    };
    asset.send_binary(&handshake.encode()).unwrap();
    let sent = asset.sent();
    assert_eq!(sent.len(), 1);
    assert_eq!(Handshake::decode(&sent[0]).unwrap(), handshake);

    // --- Session identify push ------------------------------------------
    let mut rpc = RpcChannel::new();
    let session = SessionIdentifyPush {
        session_id: "01234567-89ab-cdef-0123-456789abcdef".to_string(),
    };
    let frame = ClientboundMessage::PushNotification(AnyMessage {
        type_url:
            "type.googleapis.com/com.lunarclient.websocket.session.v1.SessionIdentifyPush"
                .to_string(),
        value: session.encode(),
    })
    .encode();
    let event = rpc.on_frame(&frame, t0).unwrap();
    assert_eq!(event.session_identify().unwrap().unwrap(), session);

    // --- RPC request -> response ------------------------------------------
    let replies: Arc<Mutex<Vec<Result<Vec<u8>, RpcError>>>> = Arc::new(Mutex::new(Vec::new()));
    let sink = replies.clone();
    let request = rpc
        .build_request_at(
            t0,
            "heartbeat.v1.HeartbeatService",
            "gameHeartbeat",
            &GameHeartbeatRequest.encode(),
            move |outcome| sink.lock().unwrap().push(outcome),
        )
        .unwrap();
    asset.send_binary(&request).unwrap();
    let request_id = RpcRequest::decode(&request).unwrap().request_id;
    assert_eq!(request_id, "1");
    let response = ClientboundMessage::RpcResponse(RpcResponse {
        request_id: request_id.clone(),
        output: vec![7, 8, 9],
    })
    .encode();
    assert_eq!(
        rpc.on_frame(&response, t0 + Duration::from_secs(1)).unwrap(),
        InboundEvent::Response { request_id, output: vec![7, 8, 9] }
    );
    assert_eq!(replies.lock().unwrap().len(), 1);
    assert_eq!(replies.lock().unwrap()[0], Ok(vec![7, 8, 9]));

    // --- One-minute callback expiry --------------------------------------
    let timeouts = Arc::new(AtomicUsize::new(0));
    let counter = timeouts.clone();
    rpc.build_request_at(t0, "some.Service", "slowMethod", &[], move |outcome| {
        if matches!(outcome, Err(RpcError::Timeout { .. })) {
            counter.fetch_add(1, Ordering::SeqCst);
        }
    })
    .unwrap();
    assert_eq!(rpc.expire(t0 + Duration::from_secs(59)), 0);
    assert_eq!(rpc.expire(t0 + Duration::from_secs(61)), 1);
    assert_eq!(timeouts.load(Ordering::SeqCst), 1);

    // --- Authenticator exchange over its own mock socket ------------------
    let mut authenticator_socket = MockWsTransport::new();
    authenticator_socket
        .connect(&endpoints.authenticator_websocket_url(), &auth_headers, CONNECT_TIMEOUT)
        .unwrap();
    let join = MockSessionJoin::new();
    let mut authenticator =
        Authenticator::new(UuidAndUsername::new(UUID, "Steve"), GAME_WEBSOCKET_INITIATOR, "mc-token");
    let hello = authenticator.start_at(t0).unwrap();
    authenticator_socket.send_binary(&hello).unwrap();
    let request = AuthClientbound::EncryptionRequest(EncryptionRequestMessage {
        public_key: rsa_der(),
        random_bytes: vec![7u8; 16],
    })
    .encode();
    let outbound = authenticator.on_frame_at(t0, &request, &join).unwrap();
    assert_eq!(outbound.len(), 1);
    authenticator_socket.send_binary(&outbound[0]).unwrap();
    assert_eq!(join.calls().len(), 1);
    assert_eq!(join.calls()[0].uuid, UUID);
    assert_eq!(join.calls()[0].server_hash, authenticator.server_hash().unwrap());

    let jwt = future_jwt();
    let success = AuthClientbound::AuthSuccess(AuthSuccessMessage {
        jwt: String::new(),
        encrypted_jwt: encrypt_jwt(authenticator.aes_key().unwrap(), &jwt),
    })
    .encode();
    assert!(authenticator.on_frame_at(t0, &success, &join).unwrap().is_empty());
    assert_eq!(authenticator.jwt(), Some(jwt.as_str()));

    // --- Rich close: immediate hint, JWT reuse, doubling backoff ----------
    let now = now_unix();
    let mut reconnect = ReconnectState::new();
    reconnect.on_rich_close(
        &RichClose { delay: ReconnectDelay::Immediate, authenticator_jwt: jwt.clone() },
        now,
    );
    assert_eq!(reconnect.next_delay(), Duration::from_secs(1));
    assert_eq!(reconnect.next_delay(), Duration::from_secs(2));
    assert_eq!(reconnect.next_delay(), Duration::from_secs(4));
    assert_eq!(reconnect.take_jwt(now).as_deref(), Some(jwt.as_str()));
    // Once connected the policy resets to 15 s.
    reconnect.on_connected();
    assert_eq!(reconnect.next_delay(), Duration::from_secs(15));

    // An already-expired reconnect JWT is never reused.
    let expired = {
        use base64::Engine as _;
        let payload = base64::engine::general_purpose::URL_SAFE_NO_PAD
            .encode(format!(r#"{{"exp":{}}}"#, now - 1).as_bytes());
        format!("eyJhbGciOiJSUzI1NiJ9.{payload}.c2ln")
    };
    reconnect.on_rich_close(
        &RichClose { delay: ReconnectDelay::Normal, authenticator_jwt: expired },
        now,
    );
    assert_eq!(reconnect.take_jwt(now), None);

    // --- Close sequence ---------------------------------------------------
    let mut close = CloseSequence::begin(t0, "reconnecting");
    assert_eq!(
        close.poll(t0),
        CloseAction::Graceful { code: 1000, reason: "reconnecting".to_string() }
    );
    assert_eq!(close.poll(t0 + Duration::from_millis(1_500)), CloseAction::Waiting);
    assert_eq!(
        close.poll(t0 + Duration::from_secs(2)),
        CloseAction::Forced { code: 1006, reason: "reconnecting".to_string() }
    );

    // --- Heartbeat, skipped on genesis ------------------------------------
    let mut heartbeat = Heartbeat::default();
    heartbeat.on_connected(t0);
    assert!(!heartbeat.poll(t0 + Duration::from_secs(30), "genesis"));
    assert!(heartbeat.poll(t0 + Duration::from_secs(60), "windows"));

    // Both mock sockets saw a clean open/close lifecycle.
    assert!(asset.is_open());
    assert!(authenticator_socket.is_open());
}
