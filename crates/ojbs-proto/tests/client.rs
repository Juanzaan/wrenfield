//! The blocking client against the in-process mock server: status ping, offline
//! login with the encryption handshake, join, scripted Apollo/chat traffic,
//! keep-alive auto-replies, plus timeout and malformed-server cases.

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use ojbs_proto::client::{
    join_world, login_offline, ping_server, ClientError, ClientEvent, TcpClient,
};
use ojbs_proto::frame::{FrameError, MAX_PACKET_SIZE};
use ojbs_proto::mock::{self, ApolloFixture, MockConfig};
use ojbs_proto::packet::NextState;
use ojbs_proto::play::ClientboundPacket;
use ojbs_proto::varint::write_varint;

fn test_config() -> MockConfig {
    MockConfig {
        port: 0,
        script_delay: Duration::from_millis(5),
        keep_alive_interval: Duration::from_millis(20),
        verbose: std::env::var_os("MOCK_VERBOSE").is_some(),
        ..MockConfig::default()
    }
}

fn addr_of(server: &mock::MockHandle) -> String {
    format!("127.0.0.1:{}", server.port())
}

fn wait_for(mut condition: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(5);
    while !condition() {
        assert!(
            Instant::now() < deadline,
            "condition not reached before the deadline"
        );
        thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn status_ping_works_through_the_client_and_the_helper() {
    let mut config = test_config();
    config.motd = "bench open".to_string();
    let server = mock::spawn(config).expect("spawn");

    let mut client = TcpClient::connect("127.0.0.1", server.port(), Duration::from_secs(5))
        .expect("connect");
    client.handshake(NextState::Status).expect("handshake");
    let info = client.status_ping().expect("status ping");
    assert_eq!(info.version_name, "1.8.9");
    assert_eq!(info.protocol, 47);
    assert_eq!(info.description_plain, "bench open");
    client.disconnect();
    wait_for(|| server.stats().status_pings == 1);

    let info = ping_server(&addr_of(&server)).expect("ping helper");
    assert_eq!(info.protocol, 47);
    wait_for(|| server.stats().status_pings == 2);
}

#[test]
fn offline_login_encrypts_joins_and_answers_keep_alives() {
    let mut config = test_config();
    config.apollo_fixtures = vec![ApolloFixture::TeamUpdate];
    config.chat = vec!["hello from mock".to_string()];
    let server = mock::spawn(config).expect("spawn");

    let mut client = TcpClient::connect("127.0.0.1", server.port(), Duration::from_secs(5))
        .expect("connect");

    // The dispatch callback sees every decoded packet, plugin messages included.
    let seen: Arc<Mutex<Vec<(String, Vec<u8>)>>> = Arc::new(Mutex::new(Vec::new()));
    let capture = seen.clone();
    client.set_callback(move |packet| {
        if let ClientboundPacket::PluginMessage { channel, data } = packet {
            if let Ok(mut seen) = capture.lock() {
                seen.push((channel.clone(), data.clone()));
            }
        }
    });

    client.handshake(NextState::Login).expect("handshake");
    client.login_start("Tester").expect("login start");
    let info = client.finish_login(true).expect("login");
    assert_eq!(info.username, "Tester");
    assert_eq!(info.uuid.len(), 36);
    assert_eq!(client.compression_threshold(), Some(256));

    let joined = client
        .wait_for_join(Duration::from_secs(5))
        .expect("join game");
    assert_eq!(joined.username, "Tester");
    assert_eq!(joined.entity_id, 1);
    assert_eq!(joined.gamemode, 1);
    assert_eq!(joined.dimension, 0);

    // Read until the scripted Apollo message and chat line have both landed and
    // at least two keep-alives were answered.
    let deadline = Instant::now() + Duration::from_secs(5);
    let (mut chat, mut apollo) = (false, false);
    while Instant::now() < deadline
        && !(chat && apollo && server.stats().keep_alives_answered >= 2)
    {
        client
            .set_read_timeout(Duration::from_millis(200))
            .expect("timeout");
        match client.next_event() {
            Ok(ClientEvent::Chat { json }) if json.contains("hello from mock") => chat = true,
            Ok(ClientEvent::Packet { id }) if id == 0x3F => apollo = true,
            Ok(_) => {}
            Err(ClientError::Closed) => break,
            Err(err) => panic!("client error: {err}"),
        }
    }
    assert!(chat, "chat line never arrived");
    assert!(apollo, "Apollo plugin message never arrived");
    assert!(server.stats().keep_alives_answered >= 2);

    let channels = seen.lock().expect("capture lock");
    assert!(
        channels.iter().any(|(channel, _)| channel == "lunar:apollo"),
        "callback saw: {channels:?}"
    );
    drop(channels);

    client.disconnect();
    assert!(client.is_closed());
    assert_eq!(server.stats().encryptions, 1);
    assert_eq!(server.stats().malformed_received, 0);
}

#[test]
fn join_world_iterates_events_for_the_window() {
    let mut config = test_config();
    config.chat = vec!["iterator chat".to_string()];
    let server = mock::spawn(config).expect("spawn");

    let (mut direct, joined) = login_offline(&addr_of(&server), "Direct").expect("login offline");
    assert_eq!(joined.username, "Direct");
    assert_eq!(direct.compression_threshold(), Some(256));
    direct.disconnect();

    let stream = join_world(&addr_of(&server), "Walker", Duration::from_millis(600))
        .expect("join world");
    let events: Vec<ClientEvent> = stream.collect();

    assert!(events.iter().any(|event| matches!(event, ClientEvent::Connected)));
    assert!(events
        .iter()
        .any(|event| matches!(event, ClientEvent::Joined { entity_id: 1, .. })));
    assert!(events.iter().any(
        |event| matches!(event, ClientEvent::Chat { json } if json.contains("iterator chat"))
    ));
    assert_eq!(events.last(), Some(&ClientEvent::Timeout));
    assert!(server.stats().keep_alives_answered >= 1);
}

#[test]
fn login_disconnect_after_encryption_is_reported() {
    let (session_addr, session) = spawn_rejecting_session_server();
    let mut config = test_config();
    config.online = true;
    config.session_server = format!("http://{session_addr}");
    let server = mock::spawn(config).expect("spawn");

    let mut client = TcpClient::connect("127.0.0.1", server.port(), Duration::from_secs(5))
        .expect("connect");
    client.handshake(NextState::Login).expect("handshake");
    client.login_start("Tester").expect("login start");
    let err = client.finish_login(true).expect_err("login must be refused");
    match err {
        ClientError::Disconnected { reason } => {
            assert!(reason.contains("Failed to verify username"), "reason={reason}");
        }
        other => panic!("expected a disconnect, got {other:?}"),
    }
    assert!(client.is_closed());
    client.disconnect();
    session.join().expect("session thread");
    assert!(server.stats().rejected_encryptions >= 1);
}

#[test]
fn refusing_encryption_errors_cleanly() {
    let server = mock::spawn(test_config()).expect("spawn");
    let mut client = TcpClient::connect("127.0.0.1", server.port(), Duration::from_secs(5))
        .expect("connect");
    client.handshake(NextState::Login).expect("handshake");
    client.login_start("Tester").expect("login start");
    let err = client
        .finish_login(false)
        .expect_err("encryption is required by the mock");
    assert!(matches!(err, ClientError::EncryptionRequested), "{err:?}");
    // Close so the mock's login read returns immediately instead of waiting
    // out its own timeout.
    client.disconnect();
}

#[test]
fn idle_server_times_out() {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
    let addr = listener.local_addr().expect("addr");
    let server = thread::spawn(move || {
        if let Ok((_stream, _)) = listener.accept() {
            thread::sleep(Duration::from_millis(400));
        }
    });

    let mut client = TcpClient::connect("127.0.0.1", addr.port(), Duration::from_millis(100))
        .expect("connect");
    client.handshake(NextState::Status).expect("handshake");
    let started = Instant::now();
    let err = client.status_ping().expect_err("silent server must time out");
    assert!(matches!(err, ClientError::Timeout { .. }), "err={err:?}");
    assert!(started.elapsed() < Duration::from_secs(2));
    client.disconnect();
    server.join().expect("server thread");
}

#[test]
fn malformed_server_frames_fail_closed() {
    // A zero-length frame has no packet id.
    let (addr, server) = spawn_garbage(vec![0x00]);
    let mut client = TcpClient::connect("127.0.0.1", addr.port(), Duration::from_secs(1))
        .expect("connect");
    client.handshake(NextState::Status).expect("handshake");
    let err = client.status_ping().expect_err("empty frame must fail");
    assert!(
        matches!(err, ClientError::Frame(FrameError::Empty)),
        "err={err:?}"
    );
    client.disconnect();
    server.join().expect("server thread");

    // An outer length above the packet cap is refused before allocation.
    let mut oversized = Vec::new();
    write_varint(&mut oversized, (MAX_PACKET_SIZE + 1) as i32);
    let (addr, server) = spawn_garbage(oversized);
    let mut client = TcpClient::connect("127.0.0.1", addr.port(), Duration::from_secs(1))
        .expect("connect");
    client.handshake(NextState::Status).expect("handshake");
    let err = client.status_ping().expect_err("oversized frame must fail");
    assert!(
        matches!(
            err,
            ClientError::Frame(FrameError::PacketTooLarge { .. })
        ),
        "err={err:?}"
    );
    client.disconnect();
    server.join().expect("server thread");
}

/// Write `bytes` to the first accepted connection and hold it open briefly.
fn spawn_garbage(bytes: Vec<u8>) -> (SocketAddr, JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
    let addr = listener.local_addr().expect("addr");
    let handle = thread::spawn(move || {
        if let Ok((mut stream, _)) = listener.accept() {
            let _ = stream.write_all(&bytes);
            let _ = stream.flush();
            thread::sleep(Duration::from_millis(50));
        }
    });
    (addr, handle)
}

/// A local session server that always answers 204, so the mock's online check
/// fails deterministically without touching the network.
fn spawn_rejecting_session_server() -> (SocketAddr, JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind session server");
    let addr = listener.local_addr().expect("addr");
    let handle = thread::spawn(move || {
        if let Ok((mut stream, _)) = listener.accept() {
            let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
            let mut request = Vec::new();
            let mut buf = [0u8; 1024];
            while !request.windows(4).any(|window| window == b"\r\n\r\n") {
                match stream.read(&mut buf) {
                    Ok(0) | Err(_) => break,
                    Ok(read) => request.extend_from_slice(&buf[..read]),
                }
            }
            let _ = stream.write_all(
                b"HTTP/1.1 204 No Content\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
            );
            let _ = stream.flush();
        }
    });
    (addr, handle)
}
