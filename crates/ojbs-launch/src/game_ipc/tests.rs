//! GameIPC tests: codec round-trips for every harvested message, the
//! handshake state machine against an in-process server, and the failure
//! paths (version mismatch, malformed frame, timeout, reconnect).

use std::io::Write;
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::{mpsc, Arc, Mutex};
use std::thread;
use std::time::Duration as Timeout;

use super::client::{negotiate, ClientConfig, GameIpcClient, RetryPolicy, MAX_QUEUED_PUSHES};
use super::common::*;
use super::messages::*;
use super::server::{
    GameIpcHandler, GameIpcServer, Outbound, ServerConfig,
};
use super::services::*;
use super::transport::{read_frame, write_frame, TransportConfig};
use super::wire::{
    expect_wire, GameIpcMessage, Limits, Reader, WireError, Writer,
};
use super::{Error, Result, MAX_FRAME_BYTES, MIN_PROTOCOL_VERSION, PROTOCOL_VERSION};

// ---------------------------------------------------------------------------
// helpers
// ---------------------------------------------------------------------------

fn identity() -> Handshake {
    Handshake {
        launch_id: "launch-abc".to_string(),
        process_id: "4242".to_string(),
        installation_id: "install-xyz".to_string(),
    }
}

fn client_config(addr: SocketAddr) -> ClientConfig {
    let mut config = ClientConfig::new(identity()).with_addr(addr);
    config.transport.read_timeout = Timeout::from_millis(500);
    config
}

fn round_trip<M>(value: M)
where
    M: GameIpcMessage + PartialEq + std::fmt::Debug,
{
    let bytes = value.encode();
    let decoded = M::decode(&bytes).expect("message decodes");
    assert_eq!(decoded, value);
}

/// Server handler that answers every request with an empty
/// `LaunchGameResponse`, optionally after a push.
#[derive(Default)]
struct EchoHandler {
    handshake: Option<HandshakeResponse>,
    pushes: Vec<Any>,
    seen: Option<Arc<Mutex<Vec<Handshake>>>>,
}

impl GameIpcHandler for EchoHandler {
    fn handshake(&mut self, handshake: &Handshake) -> HandshakeResponse {
        if let Some(seen) = &self.seen {
            seen.lock().unwrap().push(handshake.clone());
        }
        self.handshake.clone().unwrap_or(HandshakeResponse {
            protocol_version: PROTOCOL_VERSION,
            minimum_protocol_version: MIN_PROTOCOL_VERSION,
        })
    }

    fn on_request(&mut self, request: &LauncherboundIpcMessage) -> Vec<Outbound> {
        let mut out = Vec::new();
        for push in &self.pushes {
            out.push(Outbound::Push(push.clone()));
        }
        out.push(Outbound::Response {
            request_id: request.request_id.clone(),
            output: LaunchGameResponse {}.encode(),
        });
        out
    }
}

fn spawn_server<F, H>(factory: F, accepts: usize) -> (SocketAddr, thread::JoinHandle<Vec<Result<()>>>)
where
    F: Fn() -> H + Send + 'static,
    H: GameIpcHandler + Send + 'static,
{
    let (tx, rx) = mpsc::channel();
    let join = thread::spawn(move || {
        let server = GameIpcServer::bind(
            SocketAddr::from(([127, 0, 0, 1], 0)),
            ServerConfig::default(),
        )
        .expect("bind test server");
        tx.send(server.local_addr().unwrap()).unwrap();
        let server = Arc::new(server);
        let mut workers = Vec::new();
        for _ in 0..accepts {
            let server = Arc::clone(&server);
            let mut handler = factory();
            workers.push(thread::spawn(move || -> Result<()> {
                let mut connection = server.accept(&mut handler)?;
                connection.serve(&mut handler)
            }));
        }
        workers
            .into_iter()
            .map(|worker| worker.join().expect("connection worker"))
            .collect()
    });
    let addr = rx.recv().expect("server address");
    (addr, join)
}

fn join_server(join: thread::JoinHandle<Vec<Result<()>>>) {
    for result in join.join().expect("server thread") {
        result.expect("server connection");
    }
}

/// Accept one connection and run `behaviour` on it, then close.
fn spawn_raw_server<F>(behaviour: F) -> SocketAddr
where
    F: FnOnce(TcpStream) + Send + 'static,
{
    let listener = TcpListener::bind(("127.0.0.1", 0)).expect("bind raw server");
    let addr = listener.local_addr().unwrap();
    thread::spawn(move || {
        if let Ok((stream, _)) = listener.accept() {
            behaviour(stream);
        }
    });
    addr
}

// ---------------------------------------------------------------------------
// codec limits
// ---------------------------------------------------------------------------

#[test]
fn reader_rejects_an_oversized_frame() {
    let oversized = vec![0u8; Limits::default().max_bytes + 1];
    assert!(matches!(
        Reader::new(&oversized),
        Err(WireError::TooLarge { .. })
    ));
}

#[test]
fn length_delimited_field_cannot_exceed_the_frame() {
    // field 1, wire 2, length 5, only two bytes follow.
    let bytes = [0x0a, 0x05, 0x00, 0x00];
    let mut reader = Reader::new(&bytes).unwrap();
    assert_eq!(reader.tag().unwrap(), Some((1, 2)));
    assert_eq!(
        reader.bytes(),
        Err(WireError::LengthOutOfRange {
            len: 5,
            remaining: 2
        })
    );
}

#[test]
fn truncated_varint_fails_closed() {
    let mut reader = Reader::new(&[0x80]).unwrap();
    assert_eq!(reader.tag(), Err(WireError::Truncated));
}

#[test]
fn overlong_varint_fails_closed() {
    let mut reader = Reader::new(&[0x80; 10]).unwrap();
    assert_eq!(reader.varint(), Err(WireError::InvalidVarint));
}

#[test]
fn field_number_zero_fails_closed() {
    let mut reader = Reader::new(&[0x00]).unwrap();
    assert_eq!(reader.tag(), Err(WireError::FieldNumberZero));
}

#[test]
fn unknown_fields_are_skipped() {
    let mut writer = Writer::new();
    writer.string(1, "hello");
    writer.varint_field(99, 7);
    writer.bytes(100, b"ignored");
    writer.fixed64(101, 0xdead_beef);
    writer.float(102, 1.5);
    let decoded = SendChatPush::decode(&writer.finish()).unwrap();
    assert_eq!(decoded.message, "hello");
}

#[test]
fn nesting_depth_is_capped() {
    let limits = Limits {
        max_depth: 1,
        ..Default::default()
    };
    let bytes = [0x0a, 0x00];
    let mut outer = Reader::with_limits(&bytes, limits).unwrap();
    assert_eq!(outer.tag().unwrap(), Some((1, 2)));
    let body = outer.bytes().unwrap();
    let child = outer.child(body).unwrap();
    assert!(matches!(
        child.child(&[]),
        Err(WireError::NestedTooDeep { max: 1 })
    ));
}

#[test]
fn wrong_wire_type_fails_closed() {
    // SendChatPush field 1 is a string (wire 2); send a varint instead.
    let mut writer = Writer::new();
    writer.varint_field(1, 5);
    assert_eq!(
        SendChatPush::decode(&writer.finish()),
        Err(WireError::WrongWireType {
            field: 1,
            expected: 2,
            got: 0
        })
    );
}

#[test]
fn proto3_defaults_are_omitted() {
    assert!(LaunchGameRequest::default().encode().is_empty());
    assert!(Handshake::default().encode().is_empty());
    assert!(GameboundIpcMessage::RpcResponse(IpcRpcResponse::default())
        .encode()
        .len()
        > 0);
}

#[test]
fn packed_repeated_enum_accepts_the_unpacked_encoding() {
    let mut writer = Writer::new();
    writer.int32(2, PromotionType::Video.as_i32());
    writer.int32(2, PromotionType::Medal.as_i32());
    let decoded = CheckPendingPromotionResponse::decode(&writer.finish()).unwrap();
    assert_eq!(decoded.pending_promotions, vec![1, 3]);
}

#[test]
fn expect_wire_reports_the_mismatch() {
    assert_eq!(expect_wire(7, 2, 2), Ok(()));
    assert_eq!(
        expect_wire(7, 0, 2),
        Err(WireError::WrongWireType {
            field: 7,
            expected: 2,
            got: 0
        })
    );
}

// ---------------------------------------------------------------------------
// framing
// ---------------------------------------------------------------------------

#[test]
fn frames_round_trip() {
    let mut buffer = Vec::new();
    write_frame(&mut buffer, b"hello", MAX_FRAME_BYTES).unwrap();
    let mut cursor = std::io::Cursor::new(buffer);
    assert_eq!(read_frame(&mut cursor, MAX_FRAME_BYTES).unwrap(), b"hello");
}

#[test]
fn frame_length_prefix_is_big_endian() {
    let mut buffer = Vec::new();
    write_frame(&mut buffer, b"hi", MAX_FRAME_BYTES).unwrap();
    assert_eq!(&buffer[..4], &[0, 0, 0, 2]);
}

#[test]
fn oversized_frame_length_is_rejected_before_allocation() {
    let wire = ((MAX_FRAME_BYTES as u32) + 1).to_be_bytes().to_vec();
    let mut cursor = std::io::Cursor::new(wire);
    assert!(matches!(
        read_frame(&mut cursor, MAX_FRAME_BYTES),
        Err(Error::FrameTooLarge { .. })
    ));
}

#[test]
fn truncated_frame_body_is_an_error() {
    let mut cursor = std::io::Cursor::new(vec![0, 0, 0, 8, 1, 2, 3]);
    assert!(matches!(
        read_frame(&mut cursor, MAX_FRAME_BYTES),
        Err(Error::Closed)
    ));
}

#[test]
fn oversized_frame_write_is_rejected() {
    let mut buffer = Vec::new();
    let payload = vec![0u8; 8];
    assert!(matches!(
        write_frame(&mut buffer, &payload, 4),
        Err(Error::FrameTooLarge { len: 8, max: 4 })
    ));
}

// ---------------------------------------------------------------------------
// handshake and connection state machine
// ---------------------------------------------------------------------------

#[test]
fn handshake_succeeds_and_negotiates_the_version() {
    let (addr, join) = spawn_server(|| EchoHandler::default(), 1);
    let mut client = GameIpcClient::connect(client_config(addr)).expect("handshake");
    assert_eq!(client.negotiated().protocol_version, PROTOCOL_VERSION);
    assert_eq!(
        client.negotiated().minimum_protocol_version,
        MIN_PROTOCOL_VERSION
    );

    let response = client
        .launch_game(&LaunchGameRequest {
            version: "1.8.9".to_string(),
            module: "lunar".to_string(),
            ..Default::default()
        })
        .expect("rpc");
    assert_eq!(response, LaunchGameResponse {});
    drop(client);
    join_server(join);
}

#[test]
fn server_sees_the_exact_handshake_fields() {
    let seen = Arc::new(Mutex::new(Vec::new()));
    let seen_in_thread = Arc::clone(&seen);
    let (addr, join) = spawn_server(
        move || EchoHandler {
            seen: Some(Arc::clone(&seen_in_thread)),
            ..Default::default()
        },
        1,
    );
    let client = GameIpcClient::connect(client_config(addr)).expect("handshake");
    drop(client);
    join_server(join);
    assert_eq!(seen.lock().unwrap().as_slice(), &[identity()]);
}

#[test]
fn handshake_rejects_a_version_mismatch() {
    let (addr, join) = spawn_server(
        || EchoHandler {
            handshake: Some(HandshakeResponse {
                protocol_version: 2,
                minimum_protocol_version: 2,
            }),
            ..Default::default()
        },
        1,
    );
    let error = GameIpcClient::connect(client_config(addr)).unwrap_err();
    assert!(
        matches!(
            error,
            Error::VersionMismatch {
                client: 1,
                server_min: 2,
                server_max: 2
            }
        ),
        "{error:?}"
    );
    join_server(join);
}

#[test]
fn negotiate_accepts_a_range_containing_us() {
    assert!(negotiate(
        1,
        &HandshakeResponse {
            protocol_version: 1,
            minimum_protocol_version: 1
        }
    )
    .is_ok());
    assert!(negotiate(
        1,
        &HandshakeResponse {
            protocol_version: 3,
            minimum_protocol_version: 1
        }
    )
    .is_ok());
    assert!(matches!(
        negotiate(
            1,
            &HandshakeResponse {
                protocol_version: 0,
                minimum_protocol_version: 0
            }
        ),
        Err(Error::VersionMismatch { .. })
    ));
}

#[test]
fn oversized_frame_from_the_server_is_rejected() {
    let addr = spawn_raw_server(|mut stream| {
        let _ = stream.write_all(&((MAX_FRAME_BYTES as u32) + 1).to_be_bytes());
        thread::sleep(Timeout::from_millis(200));
    });
    let error = GameIpcClient::connect(client_config(addr)).unwrap_err();
    assert!(matches!(error, Error::FrameTooLarge { .. }), "{error:?}");
}

#[test]
fn malformed_proto_from_the_server_is_rejected() {
    let addr = spawn_raw_server(|mut stream| {
        let _ = stream.write_all(&4u32.to_be_bytes());
        let _ = stream.write_all(&[0xff, 0xff, 0xff, 0xff]);
        thread::sleep(Timeout::from_millis(200));
    });
    let error = GameIpcClient::connect(client_config(addr)).unwrap_err();
    assert!(matches!(error, Error::Wire(_)), "{error:?}");
}

#[test]
fn truncated_frame_from_the_server_is_rejected() {
    let addr = spawn_raw_server(|mut stream| {
        let _ = stream.write_all(&8u32.to_be_bytes());
        let _ = stream.write_all(&[0x0a, 0x00]);
    });
    let error = GameIpcClient::connect(client_config(addr)).unwrap_err();
    assert!(matches!(error, Error::Closed), "{error:?}");
}

#[test]
fn handshake_times_out_against_a_silent_server() {
    let addr = spawn_raw_server(|stream| {
        thread::sleep(Timeout::from_millis(400));
        drop(stream);
    });
    let config = ClientConfig::new(identity())
        .with_addr(addr)
        .with_transport(TransportConfig {
            read_timeout: Timeout::from_millis(100),
            ..Default::default()
        });
    let error = GameIpcClient::connect(config).unwrap_err();
    assert!(matches!(error, Error::Timeout), "{error:?}");
}

#[test]
fn reconnect_reopens_the_socket_and_rehandshakes() {
    let (addr, join) = spawn_server(|| EchoHandler::default(), 2);
    let mut client = GameIpcClient::connect(client_config(addr)).expect("first handshake");
    client.reconnect().expect("second handshake");
    let response = client
        .launch_game(&LaunchGameRequest::default())
        .expect("rpc after reconnect");
    assert_eq!(response, LaunchGameResponse {});
    drop(client);
    join_server(join);
}

#[test]
fn connect_with_retry_waits_for_the_server() {
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let addr = listener.local_addr().unwrap();
    drop(listener);

    let server = thread::spawn(move || -> Result<()> {
        thread::sleep(Timeout::from_millis(150));
        let server = GameIpcServer::bind(addr, ServerConfig::default())?;
        let mut handler = EchoHandler::default();
        let mut connection = server.accept(&mut handler)?;
        connection.serve(&mut handler)
    });

    let config = ClientConfig::new(identity())
        .with_addr(addr)
        .with_retry(RetryPolicy {
            max_attempts: 10,
            initial_backoff: Timeout::from_millis(20),
            max_backoff: Timeout::from_millis(80),
        });
    let mut client = GameIpcClient::connect_with_retry(config).expect("retry connects");
    client
        .launch_game(&LaunchGameRequest::default())
        .expect("rpc after retry");
    drop(client);
    server.join().unwrap().unwrap();
}

#[test]
fn retry_does_not_loop_on_a_version_mismatch() {
    let (addr, join) = spawn_server(
        || EchoHandler {
            handshake: Some(HandshakeResponse {
                protocol_version: 9,
                minimum_protocol_version: 9,
            }),
            ..Default::default()
        },
        1,
    );
    let config = client_config(addr).with_retry(RetryPolicy {
        max_attempts: 5,
        initial_backoff: Timeout::from_millis(1),
        max_backoff: Timeout::from_millis(2),
    });
    let error = GameIpcClient::connect_with_retry(config).unwrap_err();
    assert!(matches!(error, Error::VersionMismatch { .. }), "{error:?}");
    join_server(join);
}

#[test]
fn server_refuses_a_non_loopback_bind() {
    let error = GameIpcServer::bind(
        SocketAddr::from(([0, 0, 0, 0], 0)),
        ServerConfig::default(),
    )
    .unwrap_err();
    assert!(matches!(error, Error::NonLoopback(_)), "{error:?}");
}

#[test]
fn server_rejects_a_non_handshake_first_frame() {
    let (addr, join) = spawn_server(|| EchoHandler::default(), 1);
    // Speak the framing but not the handshake RPC.
    let mut stream = TcpStream::connect(addr).unwrap();
    let message = RpcCall::new(Service::Launch, "LaunchGame", &LaunchGameRequest::default())
        .to_message(&[1, 2, 3]);
    write_frame(&mut stream, &message.encode(), MAX_FRAME_BYTES).unwrap();
    drop(stream);
    let results = join.join().unwrap();
    assert!(matches!(
        results[0],
        Err(Error::UnexpectedHandshake { .. })
    ));
}

// ---------------------------------------------------------------------------
// background session
// ---------------------------------------------------------------------------

#[test]
fn session_serves_concurrent_calls_and_pushes() {
    let push = push_any(
        Service::Launch,
        &PlayServerPush {
            auto_join_server_ip: "127.0.0.1:25565".to_string(),
        },
    );
    let (addr, join) = spawn_server(
        move || EchoHandler {
            pushes: vec![push.clone()],
            ..Default::default()
        },
        1,
    );

    let client = GameIpcClient::connect(client_config(addr)).expect("handshake");
    let session = Arc::new(client.into_session().expect("session"));

    let mut workers = Vec::new();
    for _ in 0..2 {
        let session = Arc::clone(&session);
        workers.push(thread::spawn(move || {
            session.call::<LaunchGameResponse>(RpcCall::new(
                Service::Launch,
                "LaunchGame",
                &LaunchGameRequest::default(),
            ))
        }));
    }
    for worker in workers {
        assert_eq!(worker.join().unwrap().unwrap(), LaunchGameResponse {});
    }

    let received = session
        .recv_push(Timeout::from_millis(500))
        .expect("push");
    assert_eq!(received.type_url, Service::Launch.type_url("PlayServerPush"));
    assert!(session.is_connected());
    drop(session);
    join_server(join);
}

#[test]
fn session_reports_a_closed_socket() {
    // A server that handshakes by hand and then hangs up.
    let addr = spawn_raw_server(|mut stream| {
        let frame = read_frame(&mut stream, MAX_FRAME_BYTES).unwrap();
        let request = LauncherboundIpcMessage::decode(&frame).unwrap();
        let reply = GameboundIpcMessage::RpcResponse(IpcRpcResponse {
            request_id: request.request_id,
            output: HandshakeResponse {
                protocol_version: PROTOCOL_VERSION,
                minimum_protocol_version: MIN_PROTOCOL_VERSION,
            }
            .encode(),
        });
        write_frame(&mut stream, &reply.encode(), MAX_FRAME_BYTES).unwrap();
    });

    let client = GameIpcClient::connect(client_config(addr)).expect("handshake");
    let session = client.into_session().expect("session");
    thread::sleep(Timeout::from_millis(100));
    assert!(!session.is_connected());
    assert!(matches!(
        session.recv_push(Timeout::from_millis(10)),
        Err(Error::Closed)
    ));
}

#[test]
fn push_queue_is_bounded_and_counts_drops() {
    let push = push_any(Service::Launch, &ExitGamePush {});
    let pushes = vec![push; MAX_QUEUED_PUSHES + 32];
    let (addr, join) = spawn_server(
        move || EchoHandler {
            pushes: pushes.clone(),
            ..Default::default()
        },
        1,
    );
    let client = GameIpcClient::connect(client_config(addr)).expect("handshake");
    let session = client.into_session().expect("session");
    session
        .call::<LaunchGameResponse>(RpcCall::new(
            Service::Launch,
            "LaunchGame",
            &LaunchGameRequest::default(),
        ))
        .expect("rpc");
    assert_eq!(session.dropped_pushes(), 32);
    drop(session);
    join_server(join);
}

#[test]
fn rpc_call_fills_the_envelope() {
    let call = RpcCall::new(Service::Launch, "LaunchGame", &LaunchGameRequest::default());
    assert_eq!(
        call.full_method(),
        "lunarclient.gameipc.launch.v1.LaunchService/LaunchGame"
    );
    let message = call.to_message(&[7, 7]);
    assert_eq!(message.request_id, vec![7, 7]);
    assert_eq!(message.service, "lunarclient.gameipc.launch.v1.LaunchService");
    assert_eq!(message.method, "LaunchGame");
    assert_eq!(message.input_name, "LaunchGameRequest");
    assert_eq!(
        message.input_full_name,
        "lunarclient.gameipc.launch.v1.LaunchGameRequest"
    );
    assert_eq!(
        message.full_method,
        "lunarclient.gameipc.launch.v1.LaunchService/LaunchGame"
    );
}

// ---------------------------------------------------------------------------
// every harvested message round-trips
// ---------------------------------------------------------------------------

fn sample_uuid() -> Uuid {
    Uuid {
        high64: 0x0123_4567_89ab_cdef,
        low64: 0xfedc_ba98_7654_3210,
    }
}

fn sample_user() -> UuidAndUsername {
    UuidAndUsername {
        uuid: Some(sample_uuid()),
        username: "killywilly".to_string(),
    }
}

fn sample_modpack() -> PlayerModpack {
    PlayerModpack {
        modrinth_id: "fabulously-optimized".to_string(),
        name: "Fabulously Optimized".to_string(),
        icon_url: "https://cdn.modrinth.com/icon.png".to_string(),
        modrinth_version_id: "abc123".to_string(),
        curseforge_id: "123456".to_string(),
        curseforge_file_id: "7890".to_string(),
    }
}

fn sample_version() -> MinecraftVersion {
    MinecraftVersion {
        enum_name: "1.8.9".to_string(),
        version_type: MinecraftVersionType::Release.as_i32(),
        id: "1.8.9".to_string(),
    }
}

fn sample_rich_status() -> ServerRichStatus {
    ServerRichStatus {
        source: RichStatusSource::LunarClientParsed.as_i32(),
        game_name: "Minecraft".to_string(),
        game_variant_name: "Vanilla".to_string(),
        game_state: "Playing".to_string(),
        player_state: "In Game".to_string(),
        map_name: "world".to_string(),
        sub_server: "lobby".to_string(),
        team_current_size: 2,
        team_max_size: 8,
    }
}

#[test]
fn common_messages_round_trip() {
    round_trip(sample_uuid());
    round_trip(sample_user());
    round_trip(sample_modpack());
    round_trip(sample_version());
    round_trip(Color { color: -16_777_216 });
    round_trip(sample_rich_status());
    round_trip(PublicServerColors {
        primary: Some(Color { color: 1 }),
        secondary: Some(Color { color: 2 }),
    });
    round_trip(PublicServerVersions {
        supported: vec![sample_version(), sample_version()],
        recommended: Some(sample_version()),
    });
    round_trip(PublicServer {
        server_mappings_id: "mc.hypixel.net".to_string(),
        name: "Hypixel".to_string(),
        logo_url: "https://cdn/logo.png".to_string(),
        primary_address: "mc.hypixel.net".to_string(),
        colors: Some(PublicServerColors {
            primary: Some(Color { color: 3 }),
            secondary: None,
        }),
        versions: Some(PublicServerVersions::default()),
        rich_status: Some(sample_rich_status()),
    });
    round_trip(PrivateServer {});
    round_trip(LocalServer {
        rich_status: Some(sample_rich_status()),
    });
    round_trip(SinglePlayer {});
    round_trip(MinecraftRealms {});
    round_trip(InMenus {});
    round_trip(InLauncher {});
    round_trip(HostedWorld {
        world_host: Some(sample_user()),
    });
    round_trip(ReplayWorld {});
    round_trip(RewindWorld {});
    round_trip(InGame {
        minecraft_version: Some(sample_version()),
        modpack: Some(sample_modpack()),
        is_badlion: true,
    });
    round_trip(Duration {
        seconds: 1234,
        nanos: 567_000_000,
    });
}

#[test]
fn location_oneof_variants_round_trip() {
    let locations = vec![
        Location::PublicServer(PublicServer::default()),
        Location::PrivateServer(PrivateServer {}),
        Location::LocalServer(LocalServer::default()),
        Location::SinglePlayer(SinglePlayer {}),
        Location::MinecraftRealms(MinecraftRealms {}),
        Location::InMenus(InMenus {}),
        Location::InLauncher(InLauncher {}),
        Location::HostedWorld(HostedWorld::default()),
        Location::ReplayWorld(ReplayWorld {}),
        Location::InGame(InGame {
            is_badlion: true,
            ..Default::default()
        }),
        Location::RewindWorld(RewindWorld {}),
    ];
    for location in locations {
        round_trip(location);
    }
}

#[test]
fn inbound_location_oneof_variants_round_trip() {
    let locations = vec![
        InboundLocation::Server(InboundServer::default()),
        InboundLocation::SinglePlayer(InboundSinglePlayer {}),
        InboundLocation::MinecraftRealms(InboundMinecraftRealms {}),
        InboundLocation::InMenus(InboundInMenus {}),
        InboundLocation::InLauncher(InboundInLauncher {}),
        InboundLocation::HostedWorld(InboundHostedWorld::default()),
        InboundLocation::ReplayWorld(InboundReplayWorld {}),
        InboundLocation::InGame(InboundInGame {
            is_launch: true,
            ..Default::default()
        }),
        InboundLocation::RewindWorld(InboundRewindWorld {
            rewind_type: RewindWorldType::Preview.as_i32(),
        }),
    ];
    for location in locations {
        round_trip(location);
    }
    round_trip(InboundServer {
        server_ip: "127.0.0.1:25565".to_string(),
        rich_status: Some(sample_rich_status()),
    });
    round_trip(InboundHostedWorld {
        world_host: Some(sample_uuid()),
    });
}

#[test]
fn handshake_and_protocol_messages_round_trip() {
    round_trip(identity());
    round_trip(HandshakeResponse {
        protocol_version: 3,
        minimum_protocol_version: 1,
    });
    let request = LauncherboundIpcMessage {
        request_id: vec![1, 2, 3],
        service: "lunarclient.gameipc.launch.v1.LaunchService".to_string(),
        method: "LaunchGame".to_string(),
        input: vec![0x0a, 0x03, b'1', b'.', b'8'],
        full_method: "lunarclient.gameipc.launch.v1.LaunchService/LaunchGame".to_string(),
        input_name: "LaunchGameRequest".to_string(),
        input_full_name: "lunarclient.gameipc.launch.v1.LaunchGameRequest".to_string(),
    };
    round_trip(request);
    round_trip(Any {
        type_url: Service::Chat.type_url("SendChatPush"),
        value: vec![0x0a, 0x01, b'x'],
    });
    round_trip(IpcRpcResponse {
        request_id: vec![9, 9],
        output: vec![8, 7, 6],
    });
    round_trip(GameboundIpcMessage::RpcResponse(IpcRpcResponse {
        request_id: vec![9, 9],
        output: vec![8, 7, 6],
    }));
    round_trip(GameboundIpcMessage::PushNotification(Any {
        type_url: Service::Launch.type_url("ExitGamePush"),
        value: Vec::new(),
    }));
}

#[test]
fn launch_messages_round_trip() {
    round_trip(LaunchGameRequest {
        version: "1.8.9".to_string(),
        module: "lunar".to_string(),
        auto_join_server_ip: "127.0.0.1:25565".to_string(),
        launch_source: LaunchSource::ServerKickPrompt.as_i32(),
        modpack: Some(sample_modpack()),
    });
    round_trip(LaunchGameResponse {});
    round_trip(PlayServerPush {
        auto_join_server_ip: "hypixel.net:25565".to_string(),
    });
    round_trip(ExitGamePush {});
}

#[test]
fn auth_messages_round_trip() {
    round_trip(OpenMicrosoftPopupRequest {});
    round_trip(OpenMicrosoftPopupResponse {
        status: OpenMicrosoftPopupStatus::MatchedTargetUrl.as_i32(),
        url: "https://login.live.com/oauth20_authorize.srf".to_string(),
    });
    round_trip(RefreshAccountRequest {
        uuid: Some(sample_uuid()),
    });
    round_trip(RefreshAccountResponse {
        success: true,
        error: RefreshAccountError::MissingRefreshToken.as_i32(),
    });
    round_trip(AddAccountRequest {});
    round_trip(AddAccountResponse {
        success: false,
        error: AddAccountError::NotPurchasedMinecraft.as_i32(),
    });
    round_trip(NotifySwitchAccountRequest {
        uuid: Some(sample_uuid()),
    });
    round_trip(NotifySwitchAccountResponse {});
}

#[test]
fn browser_and_chat_messages_round_trip() {
    round_trip(OpenUrlRequest {
        url: "https://store.lunarclient.com".to_string(),
        initiator: OpenUrlInitiator::StorePreview.as_i32(),
        open_type: OpenUrlType::ForceEmbedded.as_i32(),
    });
    round_trip(OpenUrlResponse {});
    round_trip(ReceiveMessageRequest {
        sender: Some(sample_user()),
        content: "gg".to_string(),
    });
    round_trip(ReceiveMessageResponse {});
    round_trip(SendChatPush {
        message: "hello from the launcher".to_string(),
    });
}

#[test]
fn location_messages_round_trip() {
    round_trip(UpdateLocationRequest {
        location: Some(Location::InMenus(InMenus {})),
        inbound_location: Some(InboundLocation::InMenus(InboundInMenus {})),
    });
    round_trip(UpdateLocationResponse {});
    round_trip(UpdateFocusRequest { focused: true });
    round_trip(UpdateFocusResponse {});
    round_trip(FocusGamePush {});
}

#[test]
fn paynow_messages_round_trip() {
    round_trip(CheckPayNowCapabilitiesRequest {});
    round_trip(CheckPayNowCapabilitiesResponse {
        embedded_checkout: PayNowEmbeddedCheckout::ElectronWindow.as_i32(),
    });
    round_trip(OpenPayNowJsCheckoutRequest {
        checkout_token: "tok_123".to_string(),
    });
    round_trip(OpenPayNowJsCheckoutResponse {
        status: PayNowCheckoutStatus::Ok.as_i32(),
        open_minecraft_screen: true,
    });
    round_trip(PayNowJsCheckoutClosed {});
}

#[test]
fn promotion_and_store_messages_round_trip() {
    round_trip(PendingPromotionUpdatePush {
        pending_promotions: vec![PromotionType::Video.as_i32(), PromotionType::Medal.as_i32()],
    });
    round_trip(CheckPendingPromotionRequest {});
    round_trip(CheckPendingPromotionResponse {
        pending_promotions: vec![PromotionType::Outplayed.as_i32()],
    });
    round_trip(PlayPromotionRequest {
        promotion_type: PromotionType::Outplayed.as_i32(),
    });
    round_trip(PlayPromotionResponse {});
    round_trip(StartStorePreviewSessionPush {
        basket_ident: "basket".to_string(),
        currency: "USD".to_string(),
        package_id: Some(42),
    });
}

#[test]
fn styngr_messages_round_trip() {
    let track = StyngrTrackState {
        image_url: "https://img/cover.png".to_string(),
        title: "Track".to_string(),
        artist_names: vec!["Artist A".to_string(), "Artist B".to_string()],
        liked: true,
        remaining_skips: 3,
        playlist_id: "playlist-1".to_string(),
        playlist_name: "Chill".to_string(),
    };
    round_trip(track.clone());
    round_trip(StyngrControlsState {
        playing: true,
        muted: false,
        volume: 0.75,
    });
    round_trip(StyngrProgressState {
        duration: 180.5,
        position: 12.25,
    });
    round_trip(StyngrTrackControlsUpdate {
        playing: false,
        muted: true,
        volume: 0.5,
    });
    round_trip(StyngrTrackProgressUpdate {
        duration: 200.0,
        position: 10.0,
    });
    round_trip(StyngrTrackUpdate {
        track: Some(track.clone()),
    });
    round_trip(FetchStateRequest {});
    round_trip(FetchStateResponse {
        track: Some(track),
        controls: Some(StyngrControlsState::default()),
        progress: Some(StyngrProgressState::default()),
    });
    round_trip(FetchPlaylistsRequest {});
    round_trip(FetchPlaylistsResponse {
        playlists: vec![Playlist {
            id: "playlist-1".to_string(),
            name: "Chill".to_string(),
            description: Some("slow ones".to_string()),
            track_count: 20,
            duration: Some(Duration {
                seconds: 3600,
                nanos: 0,
            }),
            license: PlaylistLicense::RoyaltyFree.as_i32(),
            monetization: PlaylistMonetization::Premium.as_i32(),
        }],
        premium: true,
    });
    round_trip(StartPlaylistRequest {
        playlist_type: PlaylistLicense::Licensed.as_i32(),
        playlist_id: "playlist-1".to_string(),
    });
    round_trip(StartPlaylistResponse {});
    round_trip(NextTrackRequest {});
    round_trip(NextTrackResponse {});
    round_trip(SetPlayingRequest { playing: true });
    round_trip(SetPlayingResponse {});
    round_trip(SetMutedRequest { muted: true });
    round_trip(SetMutedResponse {});
    round_trip(SetVolumeRequest { volume: 0.25 });
    round_trip(SetVolumeResponse {});
    round_trip(ToggleLikedRequest {});
    round_trip(ToggleLikedResponse {});
    round_trip(OpenSelectorRequest {});
    round_trip(OpenSelectorResponse {});
}

#[test]
fn tebex_messages_round_trip() {
    round_trip(CheckTebexCapabilitiesRequest {});
    round_trip(CheckTebexCapabilitiesResponse {
        embedded_checkout: TebexEmbeddedCheckout::OverwolfOverlay.as_i32(),
    });
    round_trip(OpenTebexJsCheckoutRequest {
        basket_ident: "basket-1".to_string(),
        locale: "en_US".to_string(),
    });
    round_trip(OpenTebexJsCheckoutResponse {
        status: TebexCheckoutStatus::ServerNotAllowed.as_i32(),
        open_minecraft_screen: false,
    });
    round_trip(TebexJsCheckoutClosed {});
}
