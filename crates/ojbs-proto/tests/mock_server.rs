//! In-process client (this crate's own framing and decoders) against the mock
//! server: status ping, offline login, join, chunk, keep-alive, scripted Apollo
//! and chat traffic, and hostile input failing closed.

use std::io::{ErrorKind, Read, Write};
use std::net::TcpStream;
use std::time::{Duration, Instant};

use ojbs_proto::frame::{read_frame, FrameCodec, MAX_PACKET_SIZE};
use ojbs_proto::mock::{self, ApolloFixture, MockConfig, MockHandle};
use ojbs_proto::packet::{Direction, NextState, Packet, State};
use ojbs_proto::play::{ChatPosition, ClientboundPacket, ServerboundPacket};
use ojbs_proto::status::ping;
use ojbs_proto::varint::{read_varint, write_varint, Writer};

fn test_config() -> MockConfig {
    MockConfig {
        port: 0,
        script_delay: Duration::from_millis(5),
        keep_alive_interval: Duration::from_millis(15),
        ..MockConfig::default()
    }
}

struct Client {
    stream: TcpStream,
    codec: FrameCodec,
}

impl Client {
    /// Handshake into login, send Login Start, and expect Login Success.
    fn login(server: &MockHandle, name: &str) -> Self {
        let mut stream = TcpStream::connect(server.addr()).expect("connect");
        stream
            .set_read_timeout(Some(Duration::from_secs(5)))
            .expect("read timeout");
        let codec = FrameCodec::new();
        write_packet(
            &mut stream,
            &codec,
            &Packet::handshake("127.0.0.1", server.port(), NextState::Login),
        );
        write_packet(
            &mut stream,
            &codec,
            &Packet::LoginStart { name: name.to_string() },
        );
        let mut client = Self { stream, codec };
        match client.read_login() {
            Packet::LoginSuccess { username, uuid } => {
                assert_eq!(username, name);
                assert_eq!(uuid.len(), 36);
            }
            other => panic!("expected login success, got {other:?}"),
        }
        client
    }

    fn read_login(&mut self) -> Packet {
        let frame = read_frame(&mut self.stream, &self.codec).expect("read login");
        Packet::decode(State::Login, Direction::Clientbound, frame.id, &frame.payload)
            .expect("decode login")
    }

    fn read_play(&mut self) -> ClientboundPacket {
        let frame = read_frame(&mut self.stream, &self.codec).expect("read play");
        ClientboundPacket::decode(frame.id, &frame.payload).expect("decode play")
    }

    fn send_play(&mut self, packet: &ServerboundPacket) {
        let payload = packet.encode().expect("encode serverbound");
        let wire = self
            .codec
            .encode(packet.id(), &payload)
            .expect("frame serverbound");
        self.stream.write_all(&wire).expect("write serverbound");
    }
}

fn write_packet(stream: &mut TcpStream, codec: &FrameCodec, packet: &Packet) {
    let raw = packet.encode().expect("encode packet");
    stream
        .write_all(&codec.encode(raw.id, &raw.payload).expect("frame packet"))
        .expect("write packet");
}

/// Read play packets until `pick` returns a value (skipping unrelated ones).
fn read_until<T>(
    client: &mut Client,
    mut pick: impl FnMut(&ClientboundPacket) -> Option<T>,
) -> T {
    for _ in 0..200 {
        let packet = client.read_play();
        if let Some(value) = pick(&packet) {
            return value;
        }
    }
    panic!("packet not seen after 200 frames");
}

fn wait_for(mut condition: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(5);
    while !condition() {
        assert!(
            Instant::now() < deadline,
            "condition not reached before the deadline"
        );
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn status_ping_answers_with_version_players_motd_and_favicon() {
    let mut config = test_config();
    config.motd = "bench open".to_string();
    config.favicon = Some("data:image/png;base64,AAAA".to_string());
    config.online_players = 3;
    let server = mock::spawn(config).expect("spawn");

    let info = ping("127.0.0.1", server.port(), Duration::from_secs(5)).expect("ping");
    assert_eq!(info.version_name, "1.8.9");
    assert_eq!(info.protocol, 47);
    assert_eq!(info.players_online, 3);
    assert_eq!(info.players_max, 20);
    assert_eq!(info.description_plain, "bench open");
    assert_eq!(info.favicon.as_deref(), Some("data:image/png;base64,AAAA"));
    wait_for(|| server.stats().status_pings == 1);
}

#[test]
fn login_joins_a_flat_world_and_places_the_player() {
    let server = mock::spawn(test_config()).expect("spawn");
    let mut client = Client::login(&server, "Tester");

    match client.read_play() {
        ClientboundPacket::JoinGame(join) => {
            assert_eq!(join.entity_id, 1);
            assert_eq!(join.gamemode, 1);
            assert_eq!(join.dimension, 0);
            assert_eq!(join.max_players, 20);
            assert_eq!(join.level_type, "flat");
        }
        other => panic!("expected join game, got {other:?}"),
    }

    match client.read_play() {
        // Spawn Position is not a typed play packet; the mock sends it raw.
        ClientboundPacket::Unknown { id, payload } => {
            assert_eq!(id, 0x05);
            assert_eq!(payload.len(), 8, "position is one fixed i64");
        }
        other => panic!("expected spawn position, got {other:?}"),
    }

    match client.read_play() {
        ClientboundPacket::ChunkData(data) => {
            assert!(data.ground_up);
            assert_eq!(data.primary_bit_mask, 1);
            let column = data.column(true).expect("overworld column parses");
            assert_eq!(column.sections.len(), 1);
            assert_eq!(column.biomes.map(|biomes| biomes[0]), Some(1));
            assert_eq!(column.sections[0].1.blocks[0], 7 << 4, "bedrock floor");
        }
        other => panic!("expected chunk data, got {other:?}"),
    }

    match client.read_play() {
        ClientboundPacket::PlayerPositionLook { x, y, z, flags, .. } => {
            assert_eq!(x, 0.5);
            assert_eq!(y, 4.0);
            assert_eq!(z, 0.5);
            assert_eq!(flags, 0);
        }
        other => panic!("expected player position, got {other:?}"),
    }

    client.send_play(&ServerboundPacket::PlayerPosition {
        x: 0.5,
        y: 4.0,
        z: 0.5,
        on_ground: true,
    });
    wait_for(|| server.stats().positions_received == 1);
    assert_eq!(server.stats().chunks_sent, 1);
}

#[test]
fn keep_alive_round_trips_and_ids_advance() {
    let mut config = test_config();
    config.keep_alive = true;
    config.keep_alive_interval = Duration::from_millis(10);
    let server = mock::spawn(config).expect("spawn");
    let mut client = Client::login(&server, "Tester");

    let first = read_until(&mut client, |packet| match packet {
        ClientboundPacket::KeepAlive { id } => Some(*id),
        _ => None,
    });
    client.send_play(&ServerboundPacket::KeepAlive { id: first });
    wait_for(|| server.stats().keep_alives_answered >= 1);
    assert_eq!(server.stats().last_keep_alive, Some(first));

    let second = read_until(&mut client, |packet| match packet {
        ClientboundPacket::KeepAlive { id } if *id != first => Some(*id),
        _ => None,
    });
    assert_ne!(first, second);
}

#[test]
fn scripted_apollo_fixture_and_chat_arrive_after_join() {
    let mut config = test_config();
    config.apollo_fixtures = vec![ApolloFixture::TeamUpdate];
    config.chat = vec!["hello".to_string()];
    let server = mock::spawn(config).expect("spawn");
    let mut client = Client::login(&server, "Tester");

    let register = read_until(&mut client, |packet| match packet {
        ClientboundPacket::PluginMessage { channel, data } if channel == "REGISTER" => {
            Some(data.clone())
        }
        _ => None,
    });
    assert_eq!(
        String::from_utf8(register).expect("utf8"),
        "lunar:apollo\0apollo:json\0lunarclient:pm"
    );

    let payload = read_until(&mut client, |packet| match packet {
        ClientboundPacket::PluginMessage { channel, data } if channel == "lunar:apollo" => {
            Some(data.clone())
        }
        _ => None,
    });
    // Any envelope: field 1 is the type URL.
    let (tag, used) = read_varint(&payload).expect("any tag");
    assert_eq!(tag, 0x0a);
    let (len, header) = read_varint(&payload[used..]).expect("url length");
    let url = std::str::from_utf8(&payload[used + header..used + header + len as usize])
        .expect("url utf8");
    assert_eq!(
        url,
        "type.googleapis.com/lunarclient.apollo.team.v1.UpdateTeamMembersMessage"
    );

    let (json, position) = read_until(&mut client, |packet| match packet {
        ClientboundPacket::Chat { json, position } => Some((json.clone(), *position)),
        _ => None,
    });
    assert_eq!(position, ChatPosition::Chat);
    let value: serde_json::Value = serde_json::from_str(&json).expect("chat json");
    assert_eq!(value["text"], "hello");
}

#[test]
fn hostile_input_fails_closed() {
    let server = mock::spawn(test_config()).expect("spawn");
    let codec = FrameCodec::new();

    // 1. Handshake with an invalid next state: refused at decode, socket closed.
    let mut stream = TcpStream::connect(server.addr()).expect("connect");
    stream
        .set_read_timeout(Some(Duration::from_secs(5)))
        .expect("timeout");
    let mut payload = Writer::new();
    payload.write_varint(47);
    payload.write_string("127.0.0.1");
    payload.write_ushort(server.port());
    payload.write_varint(3);
    stream
        .write_all(&codec.encode(0x00, &payload.into_inner()).expect("frame"))
        .expect("write");
    assert_closed(&mut stream);

    // 2. Oversized length prefix: refused before a body is allocated.
    let mut stream = TcpStream::connect(server.addr()).expect("connect");
    stream
        .set_read_timeout(Some(Duration::from_secs(5)))
        .expect("timeout");
    let mut prefix = Vec::new();
    write_varint(&mut prefix, (MAX_PACKET_SIZE + 1) as i32);
    stream.write_all(&prefix).expect("write");
    assert_closed(&mut stream);

    // 3. Malformed Login Start: a login disconnect, then close.
    let mut stream = TcpStream::connect(server.addr()).expect("connect");
    stream
        .set_read_timeout(Some(Duration::from_secs(5)))
        .expect("timeout");
    write_packet(
        &mut stream,
        &codec,
        &Packet::handshake("127.0.0.1", server.port(), NextState::Login),
    );
    let mut bad = Vec::new();
    write_varint(&mut bad, 100); // string of 100 chars...
    bad.extend_from_slice(b"ab"); // ...but only two bytes follow
    stream
        .write_all(&codec.encode(0x00, &bad).expect("frame"))
        .expect("write");
    let frame = read_frame(&mut stream, &codec).expect("login disconnect");
    assert!(matches!(
        Packet::decode(State::Login, Direction::Clientbound, frame.id, &frame.payload)
            .expect("decode disconnect"),
        Packet::LoginDisconnect { .. }
    ));
    assert_closed(&mut stream);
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
