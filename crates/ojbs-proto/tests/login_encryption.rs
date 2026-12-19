//! Online-mode mock login: RSA encryption request/response with our own client
//! crypto, AES-128/CFB8 on both directions, Set Compression + compressed frames
//! after negotiation, --online joinServer verification against a local session
//! server, and malformed/tampered encryption responses failing closed.

use std::io::{ErrorKind, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

mod common;
use common::LoginClient;

use ojbs_proto::crypto::{
    encrypt_handshake_response, minecraft_server_hash, random_shared_secret, test_public_key_der,
};
use ojbs_proto::mock::{self, MockConfig};
use ojbs_proto::packet::Packet;
use ojbs_proto::play::{ClientboundPacket, ServerboundPacket};
use ojbs_proto::varint::BlockPos;

fn test_config() -> MockConfig {
    MockConfig {
        port: 0,
        script_delay: Duration::from_millis(5),
        keep_alive_interval: Duration::from_millis(15),
        verbose: std::env::var_os("MOCK_VERBOSE").is_some(),
        ..MockConfig::default()
    }
}

fn wait_for(mut condition: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(5);
    while !condition() {
        assert!(Instant::now() < deadline, "condition not reached before the deadline");
        thread::sleep(Duration::from_millis(5));
    }
}

fn assert_closed(stream: &mut TcpStream) {
    let mut buf = [0u8; 1];
    match stream.read(&mut buf) {
        Ok(0) => {}
        Err(err) => assert!(
            matches!(
                err.kind(),
                ErrorKind::ConnectionReset | ErrorKind::ConnectionAborted | ErrorKind::UnexpectedEof
            ),
            "expected a closed connection, got {err:?}"
        ),
        Ok(read) => panic!("expected close, got {read} bytes"),
    }
}

/// Minimal local session server: records the request target, answers 200 with
/// `body` when `serverId` equals `expected_hash` (or always if `None`), else 204.
fn spawn_session_server(
    expected_hash: Option<String>,
    body: &'static str,
) -> (SocketAddr, Arc<Mutex<Vec<String>>>, thread::JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind session server");
    let addr = listener.local_addr().expect("addr");
    let seen = Arc::new(Mutex::new(Vec::new()));
    let seen_clone = seen.clone();
    let handle = thread::spawn(move || {
        for _ in 0..1 {
            let (mut stream, _) = match listener.accept() {
                Ok(pair) => pair,
                Err(_) => break,
            };
            stream
                .set_read_timeout(Some(Duration::from_secs(5)))
                .expect("timeout");
            let mut request = Vec::new();
            let mut buf = [0u8; 512];
            loop {
                let read = stream.read(&mut buf).unwrap_or(0);
                if read == 0 {
                    break;
                }
                request.extend_from_slice(&buf[..read]);
                if request.windows(4).any(|window| window == b"\r\n\r\n") {
                    break;
                }
            }
            let text = String::from_utf8_lossy(&request).to_string();
            let target = text
                .lines()
                .next()
                .and_then(|line| line.split_whitespace().nth(1))
                .unwrap_or("")
                .to_string();
            seen_clone.lock().unwrap().push(target.clone());

            let server_id = target
                .split_once("serverId=")
                .and_then(|(_, rest)| rest.split('&').next())
                .unwrap_or("");
            let accept = match &expected_hash {
                Some(expected) => server_id == expected,
                None => true,
            };
            let response = if accept {
                format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    body.len(),
                    body
                )
            } else {
                "HTTP/1.1 204 No Content\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".to_string()
            };
            let _ = stream.write_all(response.as_bytes());
            let _ = stream.flush();
        }
    });
    (addr, seen, handle)
}

#[test]
fn encrypted_login_round_trips_with_compression_both_ways() {
    let server = mock::spawn(test_config()).expect("spawn");
    let mut client = LoginClient::login(&server, "Tester");

    // Set Compression (0x03, threshold 256) was consumed by login().
    assert_eq!(client.codec.compression_threshold, Some(256));
    assert!(client.inbound.is_some() && client.outbound.is_some());
    wait_for(|| server.stats().encryptions == 1);

    // Server -> client: Join Game, Spawn Position, Chunk Data (large enough to
    // be compressed) all arrive decrypted and inflated through the new codec.
    match client.read_play() {
        ClientboundPacket::JoinGame(join) => {
            assert_eq!(join.entity_id, 1);
            assert_eq!(join.level_type, "flat");
        }
        other => panic!("expected join game, got {other:?}"),
    }
    match client.read_play() {
        ClientboundPacket::SpawnPosition { position } => {
            assert_eq!(position, BlockPos::new(0, 4, 0));
        }
        other => panic!("expected spawn position, got {other:?}"),
    }
    match client.read_play() {
        ClientboundPacket::ChunkData(data) => {
            assert!(data.ground_up);
            assert_eq!(data.primary_bit_mask, 1);
            let column = data.column(true).expect("chunk parses");
            assert_eq!(column.sections.len(), 1);
            assert_eq!(column.sections[0].1.blocks[0], 7 << 4);
        }
        other => panic!("expected chunk data, got {other:?}"),
    }
    match client.read_play() {
        ClientboundPacket::PlayerPositionLook { x, y, z, .. } => {
            assert_eq!((x, y, z), (0.5, 4.0, 0.5));
        }
        other => panic!("expected player position, got {other:?}"),
    }

    // Client -> server: a small packet (plain marker) and a large packet
    // (zlib-compressed) both encrypted with the CFB8 stream.
    client.send_play(&ServerboundPacket::PlayerPosition {
        x: 0.5,
        y: 4.0,
        z: 0.5,
        on_ground: true,
    });
    let big_payload = vec![0x5a_u8; 2048];
    client.send_play(&ServerboundPacket::PluginMessage {
        channel: "lunar:test".to_string(),
        data: big_payload,
    });
    wait_for(|| server.stats().positions_received == 1);
    wait_for(|| server.stats().plugin_messages_received == 1);
    assert_eq!(server.stats().malformed_received, 0);
    assert_eq!(server.stats().rejected_encryptions, 0);
}

#[test]
fn threshold_zero_compresses_every_frame_both_ways() {
    let mut config = test_config();
    config.compression_threshold = Some(0);
    let server = mock::spawn(config).expect("spawn");
    let mut client = LoginClient::login(&server, "Tester");
    assert_eq!(client.codec.compression_threshold, Some(0));

    // Small frames: Join Game and Spawn Position are compressed at threshold 0.
    assert!(matches!(client.read_play(), ClientboundPacket::JoinGame(_)));
    assert!(matches!(
        client.read_play(),
        ClientboundPacket::SpawnPosition { .. }
    ));
    client.send_play(&ServerboundPacket::Chat {
        message: "compressed chat".to_string(),
    });
    wait_for(|| server.stats().chat_received == 1);
    assert_eq!(server.stats().malformed_received, 0);
}

#[test]
fn no_compression_omits_set_compression_and_keeps_frames_plain() {
    let mut config = test_config();
    config.compression_threshold = None;
    let server = mock::spawn(config).expect("spawn");
    let mut client = LoginClient::login(&server, "Tester");
    assert_eq!(client.codec.compression_threshold, None);
    assert!(matches!(client.read_play(), ClientboundPacket::JoinGame(_)));
    client.send_play(&ServerboundPacket::Chat {
        message: "plain".to_string(),
    });
    wait_for(|| server.stats().chat_received == 1);
}

#[test]
fn username_and_uuid_flags_override_the_login_success_identity() {
    let mut config = test_config();
    config.username = Some("Override".to_string());
    config.uuid = Some("069a79f4-44e9-4726-a5be-fca90e38aaf5".to_string());
    let server = mock::spawn(config).expect("spawn");

    let mut client = LoginClient::connect(server.addr());
    client.start_login(&server, "Tester");
    match client.read_login() {
        Packet::EncryptionRequest {
            public_key,
            verify_token,
            ..
        } => {
            let secret = random_shared_secret().unwrap();
            let (shared_secret, verify_token) =
                encrypt_handshake_response(&public_key, &secret, &verify_token).unwrap();
            client.write_packet(&Packet::EncryptionResponse {
                shared_secret,
                verify_token,
            });
            client.enable_encryption(&secret);
        }
        other => panic!("expected encryption request, got {other:?}"),
    }
    match client.read_login() {
        Packet::LoginSuccess { username, uuid } => {
            assert_eq!(username, "Override");
            assert_eq!(uuid, "069a79f4-44e9-4726-a5be-fca90e38aaf5");
        }
        other => panic!("expected login success, got {other:?}"),
    }
}

#[test]
fn online_mode_verifies_the_join_hash_and_uses_the_profile() {
    const PROFILE: &str = r#"{"id":"069a79f444e94726a5befca90e38aaf5","name":"MojangUser"}"#;
    let (session_addr, seen, session_handle) = spawn_session_server(None, PROFILE);
    let mut config = test_config();
    config.online = true;
    config.session_server = format!("http://{session_addr}");
    let server = mock::spawn(config).expect("spawn");

    let mut client = LoginClient::connect(server.addr());
    client.start_login(&server, "Tester");
    let public_key = match client.read_login() {
        Packet::EncryptionRequest {
            public_key,
            verify_token,
            ..
        } => {
            let secret = [0x42u8; 16];
            let (shared_secret, verify_token) =
                encrypt_handshake_response(&public_key, &secret, &verify_token).unwrap();
            client.write_packet(&Packet::EncryptionResponse {
                shared_secret,
                verify_token,
            });
            client.enable_encryption(&secret);
            public_key
        }
        other => panic!("expected encryption request, got {other:?}"),
    };
    match client.read_login() {
        Packet::LoginSuccess { username, uuid } => {
            assert_eq!(username, "MojangUser");
            assert_eq!(uuid, "069a79f4-44e9-4726-a5be-fca90e38aaf5");
        }
        other => panic!("expected login success, got {other:?}"),
    }
    wait_for(|| server.stats().online_verified == 1);

    let expected_hash = minecraft_server_hash("", &[0x42u8; 16], &public_key);
    let requests = seen.lock().unwrap().clone();
    assert_eq!(requests.len(), 1);
    let target = &requests[0];
    assert!(target.starts_with("/session/minecraft/hasJoined?username=Tester&serverId="));
    assert!(target.contains(&format!("serverId={expected_hash}")));
    assert!(target.contains("&ip=127.0.0.1"));
    drop(session_handle);
}

#[test]
fn online_mode_rejects_a_wrong_hash_with_encrypted_disconnect() {
    // The session server only accepts the hash of a different shared secret, so
    // the client's real hash comes back 204 and the mock must refuse the login.
    let wrong_secret = [0x99u8; 16];
    let expected = minecraft_server_hash("", &wrong_secret, &test_public_key_der());
    let (session_addr, seen, session_handle) = spawn_session_server(Some(expected), "{}");
    let mut config = test_config();
    config.online = true;
    config.session_server = format!("http://{session_addr}");
    let server = mock::spawn(config).expect("spawn");

    let mut client = LoginClient::connect(server.addr());
    client.start_login(&server, "Tester");
    match client.read_login() {
        Packet::EncryptionRequest {
            public_key,
            verify_token,
            ..
        } => {
            let secret = random_shared_secret().unwrap();
            let (shared_secret, verify_token) =
                encrypt_handshake_response(&public_key, &secret, &verify_token).unwrap();
            client.write_packet(&Packet::EncryptionResponse {
                shared_secret,
                verify_token,
            });
            client.enable_encryption(&secret);
        }
        other => panic!("expected encryption request, got {other:?}"),
    }
    match client.read_login() {
        Packet::LoginDisconnect { reason } => {
            assert!(reason.contains("Failed to verify username"), "reason={reason}");
        }
        other => panic!("expected login disconnect, got {other:?}"),
    }
    assert_closed(&mut client.stream);
    let stats = server.stats();
    assert_eq!(stats.online_verified, 0);
    assert!(stats.rejected_encryptions >= 1);
    assert_eq!(seen.lock().unwrap().len(), 1);
    drop(session_handle);
}

#[test]
fn malformed_encryption_response_fails_closed() {
    let server = mock::spawn(test_config()).expect("spawn");

    // 1. Truncated payload: byte-array length promises bytes that never arrive.
    let mut client = LoginClient::connect(server.addr());
    client.start_login(&server, "Tester");
    assert!(matches!(
        client.read_login(),
        Packet::EncryptionRequest { .. }
    ));
    client.write_raw(0x01, &[0x80]);
    match client.read_login() {
        Packet::LoginDisconnect { reason } => {
            assert!(reason.contains("malformed encryption response"), "reason={reason}");
        }
        other => panic!("expected login disconnect, got {other:?}"),
    }
    assert_closed(&mut client.stream);

    // 2. Well-formed lengths, garbage RSA ciphertext (bad PKCS#1 padding).
    let mut client = LoginClient::connect(server.addr());
    client.start_login(&server, "Tester");
    assert!(matches!(
        client.read_login(),
        Packet::EncryptionRequest { .. }
    ));
    let mut payload = Vec::new();
    payload.push(128);
    payload.extend_from_slice(&[0u8; 128]);
    payload.push(128);
    payload.extend_from_slice(&[0xffu8; 128]);
    client.write_raw(0x01, &payload);
    match client.read_login() {
        Packet::LoginDisconnect { reason } => {
            assert!(reason.contains("Invalid encryption response"), "reason={reason}");
        }
        other => panic!("expected login disconnect, got {other:?}"),
    }
    assert_closed(&mut client.stream);

    // 3. Valid shared secret but the verify token is wrong.
    let mut client = LoginClient::connect(server.addr());
    client.start_login(&server, "Tester");
    match client.read_login() {
        Packet::EncryptionRequest { public_key, .. } => {
            let secret = random_shared_secret().unwrap();
            let (shared_secret, verify_token) =
                encrypt_handshake_response(&public_key, &secret, &[0u8; 4]).unwrap();
            client.write_packet(&Packet::EncryptionResponse {
                shared_secret,
                verify_token,
            });
        }
        other => panic!("expected encryption request, got {other:?}"),
    }
    match client.read_login() {
        Packet::LoginDisconnect { reason } => {
            assert!(reason.contains("Invalid verify token"), "reason={reason}");
        }
        other => panic!("expected login disconnect, got {other:?}"),
    }
    assert_closed(&mut client.stream);

    let stats = server.stats();
    assert_eq!(stats.logins, 3);
    assert_eq!(stats.encryptions, 0);
    assert_eq!(stats.rejected_encryptions, 3);
}
