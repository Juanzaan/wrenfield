//! Packet capture format, replay, raw-log import and decode output.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

use serde_json::Value;

use ojbs_proto::capture::{
    decode_capture, encode_capture, hex_preview, packet_id, read_capture_file, replay_capture,
    write_capture_file, CaptureError, CaptureReader, CaptureRecord, CaptureWriter, CAPTURE_HEADER_LEN,
    CAPTURE_MAGIC, CAPTURE_RECORD_HEADER_LEN, CAPTURE_VERSION, HEX_PREVIEW_CAP,
    MAX_CAPTURE_BYTES, MAX_CAPTURE_PACKET,
};
use ojbs_proto::import::{import_raw_log, raw_log_to_capture, ImportError};
use ojbs_proto::inspect::{capture_json, decode_records, DecodedBody};
use ojbs_proto::packet::{Direction, NextState, Packet, State};
use ojbs_proto::play::{
    ClientboundPacket, JoinGame, ServerboundPacket, SpawnObject,
};
use ojbs_proto::varint::write_varint;

const BIN: &str = env!("CARGO_BIN_EXE_ojbs-proto");
const UUID: &str = "069a79f4-44e9-4726-a5be-fca90e38aaf5";

fn raw_packet(id: i32, payload: &[u8]) -> Vec<u8> {
    let mut raw = Vec::new();
    write_varint(&mut raw, id);
    raw.extend_from_slice(payload);
    raw
}

fn packet_raw(packet: &Packet) -> Vec<u8> {
    let raw = packet.encode().expect("encode packet");
    raw_packet(raw.id, &raw.payload)
}

fn clientbound_raw(packet: &ClientboundPacket) -> Vec<u8> {
    raw_packet(packet.id(), &packet.encode().expect("encode clientbound"))
}

fn serverbound_raw(packet: &ServerboundPacket) -> Vec<u8> {
    raw_packet(packet.id(), &packet.encode().expect("encode serverbound"))
}

fn frame(raw: &[u8]) -> Vec<u8> {
    // Raw packet bytes are the frame body after the length prefix.
    let mut out = Vec::new();
    write_varint(&mut out, raw.len() as i32);
    out.extend_from_slice(raw);
    out
}

fn join_game() -> ClientboundPacket {
    ClientboundPacket::JoinGame(JoinGame {
        entity_id: 42,
        gamemode: 0,
        dimension: 0,
        difficulty: 1,
        max_players: 20,
        level_type: "default".into(),
        reduced_debug_info: false,
    })
}

/// A capture exercising handshake, status, login and play plus an unknown id.
fn synthetic_capture() -> Vec<CaptureRecord> {
    let mut records = vec![
        CaptureRecord::new(
            Direction::Serverbound,
            State::Handshake,
            1_000,
            packet_raw(&Packet::handshake("localhost", 25565, NextState::Login)),
        ),
        CaptureRecord::new(
            Direction::Serverbound,
            State::Login,
            1_010,
            packet_raw(&Packet::LoginStart {
                name: "killywilly".into(),
            }),
        ),
        CaptureRecord::new(
            Direction::Clientbound,
            State::Login,
            1_020,
            packet_raw(&Packet::SetCompression { threshold: 256 }),
        ),
        CaptureRecord::new(
            Direction::Clientbound,
            State::Login,
            1_030,
            packet_raw(&Packet::LoginSuccess {
                uuid: UUID.into(),
                username: "killywilly".into(),
            }),
        ),
        CaptureRecord::new(
            Direction::Clientbound,
            State::Play,
            1_040,
            clientbound_raw(&join_game()),
        ),
        CaptureRecord::new(
            Direction::Clientbound,
            State::Play,
            1_050,
            clientbound_raw(&ClientboundPacket::KeepAlive { id: 7 }),
        ),
        CaptureRecord::new(
            Direction::Serverbound,
            State::Play,
            1_055,
            serverbound_raw(&ServerboundPacket::KeepAlive { id: 7 }),
        ),
        CaptureRecord::new(
            Direction::Serverbound,
            State::Play,
            1_060,
            serverbound_raw(&ServerboundPacket::Chat {
                message: "hello bench".into(),
            }),
        ),
        // Registered but not modelled by a typed decoder.
        CaptureRecord::new(
            Direction::Clientbound,
            State::Play,
            1_070,
            raw_packet(0x03, &[0, 0, 0, 0, 0, 0, 0, 0]),
        ),
        // Not in the registry at all, with more bytes than the hex preview cap.
        CaptureRecord::new(
            Direction::Clientbound,
            State::Play,
            1_080,
            raw_packet(0x99, &vec![0xab; HEX_PREVIEW_CAP + 8]),
        ),
    ];
    // A status connection as its own first record.
    records.insert(
        0,
        CaptureRecord::new(
            Direction::Serverbound,
            State::Status,
            900,
            packet_raw(&Packet::StatusRequest),
        ),
    );
    records
}

fn unique_path(tag: &str) -> PathBuf {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let id = NEXT.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!(
        "ojbs-proto-capture-{}-{}-{}.bin",
        std::process::id(),
        tag,
        id
    ))
}

struct TempFile(PathBuf);

impl TempFile {
    fn new(tag: &str, bytes: &[u8]) -> Self {
        let path = unique_path(tag);
        std::fs::write(&path, bytes).expect("write temp file");
        Self(path)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempFile {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

#[test]
fn header_is_magic_and_version() {
    let bytes = encode_capture(&[]).unwrap();
    assert_eq!(bytes.len(), CAPTURE_HEADER_LEN);
    assert_eq!(&bytes[..8], CAPTURE_MAGIC);
    assert_eq!(u16::from_le_bytes([bytes[8], bytes[9]]), CAPTURE_VERSION);
}

#[test]
fn synthetic_capture_round_trips_byte_for_byte() {
    let records = synthetic_capture();
    let bytes = encode_capture(&records).unwrap();
    let decoded = decode_capture(&bytes).unwrap();
    assert_eq!(decoded, records);

    // Replay is the exact same stream.
    let replayed = replay_capture(&bytes, &decoded).unwrap();
    assert_eq!(replayed, bytes);

    // Streaming writer and reader agree with the in-memory helpers.
    let mut writer = CaptureWriter::new(Vec::new()).unwrap();
    for record in &records {
        writer.push(record).unwrap();
    }
    assert_eq!(writer.records(), records.len());
    assert_eq!(writer.bytes(), bytes.len());
    let stream = writer.finish().unwrap();
    assert_eq!(stream, bytes);

    let mut reader = CaptureReader::new(stream.as_slice()).unwrap();
    let read = reader.read_all().unwrap();
    assert_eq!(read, records);

    // And through a file.
    let file = TempFile::new("roundtrip", &[]);
    let written = write_capture_file(file.path(), &records).unwrap();
    assert_eq!(written, bytes.len());
    assert_eq!(read_capture_file(file.path()).unwrap(), records);
}

#[test]
fn record_framing_is_stable() {
    let record = CaptureRecord::new(
        Direction::Clientbound,
        State::Play,
        0x0102_0304_0506_0708,
        raw_packet(0x01, &[0xaa, 0xbb]),
    );
    let bytes = encode_capture(&[record]).unwrap();
    assert_eq!(&bytes[..10], &[b'O', b'J', b'B', b'S', b'P', b'C', b'A', b'P', 1, 0]);
    let body = &bytes[CAPTURE_HEADER_LEN..];
    assert_eq!(body.len(), CAPTURE_RECORD_HEADER_LEN + 3);
    assert_eq!(body[0], 1, "clientbound");
    assert_eq!(body[1], 3, "play");
    assert_eq!(
        &body[2..10],
        &0x0102_0304_0506_0708u64.to_le_bytes(),
        "timestamp little-endian"
    );
    assert_eq!(&body[10..14], &3u32.to_le_bytes(), "raw length little-endian");
    assert_eq!(&body[14..], &[0x01, 0xaa, 0xbb]);
}

#[test]
fn replay_flags_a_diverged_stream() {
    let records = synthetic_capture();
    let bytes = encode_capture(&records).unwrap();
    let mut tampered = records.clone();
    tampered[2].timestamp_ms += 1;
    assert_eq!(
        replay_capture(&bytes, &tampered),
        Err(CaptureError::RoundTripMismatch { record: 2 })
    );
}

#[test]
fn raw_log_import_autodetects_status_and_login_play() {
    // Connection 1: status.
    let mut log = Vec::new();
    for packet in [
        packet_raw(&Packet::handshake("mc.example.net", 25565, NextState::Status)),
        packet_raw(&Packet::StatusRequest),
        packet_raw(&Packet::StatusResponse {
            json: "{\"description\":\"bench\"}".into(),
        }),
        packet_raw(&Packet::Ping { payload: 1234 }),
        packet_raw(&Packet::Pong { payload: 1234 }),
    ] {
        log.extend_from_slice(&frame(&packet));
    }

    // Connection 2: login (offline mode) into play.
    let login_packets = [
        (Direction::Serverbound, State::Handshake, packet_raw(&Packet::handshake("localhost", 25565, NextState::Login))),
        (Direction::Serverbound, State::Login, packet_raw(&Packet::LoginStart { name: "killywilly".into() })),
        (Direction::Clientbound, State::Login, packet_raw(&Packet::SetCompression { threshold: 256 })),
        (
            Direction::Clientbound,
            State::Login,
            packet_raw(&Packet::LoginSuccess { uuid: UUID.into(), username: "killywilly".into() }),
        ),
        (Direction::Clientbound, State::Play, clientbound_raw(&join_game())),
        (Direction::Clientbound, State::Play, clientbound_raw(&ClientboundPacket::KeepAlive { id: 7 })),
        (Direction::Serverbound, State::Play, serverbound_raw(&ServerboundPacket::KeepAlive { id: 7 })),
        (
            Direction::Serverbound,
            State::Play,
            serverbound_raw(&ServerboundPacket::Chat { message: "hi".into() }),
        ),
        (
            Direction::Clientbound,
            State::Play,
            clientbound_raw(&ClientboundPacket::PluginMessage {
                channel: "MC|Brand".into(),
                data: b"vanilla".to_vec(),
            }),
        ),
    ];
    for (_, _, raw) in &login_packets {
        log.extend_from_slice(&frame(raw));
    }

    let report = import_raw_log(&log).unwrap();
    assert_eq!(report.connections, 2);
    assert_eq!(report.handshake_packets, 2);
    assert_eq!(report.status_packets, 4);
    assert_eq!(report.login_packets, 3);
    assert_eq!(report.play_packets, 5);
    assert_eq!(report.compression_threshold, Some(256));

    let expected: Vec<(Direction, State)> = vec![
        (Direction::Serverbound, State::Handshake),
        (Direction::Serverbound, State::Status),
        (Direction::Clientbound, State::Status),
        (Direction::Serverbound, State::Status),
        (Direction::Clientbound, State::Status),
    ]
    .into_iter()
    .chain(login_packets.iter().map(|(direction, state, _)| (*direction, *state)))
    .collect();
    let observed: Vec<(Direction, State)> = report
        .records
        .iter()
        .map(|record| (record.direction, record.state))
        .collect();
    assert_eq!(observed, expected);

    // Converted records keep every frame byte for byte, in order.
    let captured: Vec<Vec<u8>> = report.records.iter().map(|record| record.raw.clone()).collect();
    let mut expected_raw: Vec<Vec<u8>> = Vec::new();
    for packet in [
        packet_raw(&Packet::handshake("mc.example.net", 25565, NextState::Status)),
        packet_raw(&Packet::StatusRequest),
        packet_raw(&Packet::StatusResponse {
            json: "{\"description\":\"bench\"}".into(),
        }),
        packet_raw(&Packet::Ping { payload: 1234 }),
        packet_raw(&Packet::Pong { payload: 1234 }),
    ] {
        expected_raw.push(packet);
    }
    expected_raw.extend(login_packets.iter().map(|(_, _, raw)| raw.clone()));
    assert_eq!(captured, expected_raw);
    assert!(report.records.iter().all(|record| record.timestamp_ms == 0));

    // The conversion is a valid capture and the decoded view agrees on states.
    let capture = raw_log_to_capture(&log).unwrap();
    assert_eq!(capture, encode_capture(&report.records).unwrap());
    let decoded = decode_capture(&capture).unwrap();
    let (views, summary) = decode_records(&decoded);
    assert_eq!(summary.records, 14);
    assert_eq!(summary.unknown, 0);
    assert_eq!(summary.malformed, 0);
    assert_eq!(views[0].name, Some("Handshake"));
    assert_eq!(views[1].name, Some("Request"));
    assert_eq!(views[5].name, Some("Handshake"));
    assert_eq!(views[6].name, Some("Login Start"));
    assert_eq!(views[9].name, Some("Join Game"));
    assert_eq!(views[12].name, Some("Chat Message"));
    assert_eq!(
        views[12].record.direction,
        Direction::Serverbound,
        "serverbound chat 0x01 must not be mistaken for Join Game"
    );
}

#[test]
fn raw_log_import_detects_online_mode_encryption_pair() {
    let mut log = Vec::new();
    for raw in [
        packet_raw(&Packet::handshake("localhost", 25565, NextState::Login)),
        packet_raw(&Packet::LoginStart { name: "killywilly".into() }),
        packet_raw(&Packet::EncryptionRequest {
            server_id: String::new(),
            public_key: vec![1, 2, 3],
            verify_token: vec![4, 5],
        }),
        packet_raw(&Packet::EncryptionResponse {
            shared_secret: vec![9; 128],
            verify_token: vec![8; 128],
        }),
        packet_raw(&Packet::LoginSuccess { uuid: UUID.into(), username: "killywilly".into() }),
    ] {
        log.extend_from_slice(&frame(&raw));
    }
    let report = import_raw_log(&log).unwrap();
    let observed: Vec<(Direction, State)> = report
        .records
        .iter()
        .map(|record| (record.direction, record.state))
        .collect();
    assert_eq!(
        observed,
        vec![
            (Direction::Serverbound, State::Handshake),
            (Direction::Serverbound, State::Login),
            (Direction::Clientbound, State::Login),
            (Direction::Serverbound, State::Login),
            (Direction::Clientbound, State::Login),
        ]
    );
}

#[test]
fn raw_log_import_fails_closed_on_junk() {
    assert_eq!(
        import_raw_log(&frame(&raw_packet(0x01, &[]))),
        Err(ImportError::ExpectedHandshake { id: 0x01 })
    );
    assert!(matches!(
        import_raw_log(&[0x0f, 0x00]),
        Err(ImportError::Frame(_))
    ));
    // Handshake -> status, then an id that exists in neither direction.
    let mut log = Vec::new();
    for raw in [
        packet_raw(&Packet::handshake("localhost", 25565, NextState::Status)),
        raw_packet(0x7f, &[]),
    ] {
        log.extend_from_slice(&frame(&raw));
    }
    assert_eq!(
        import_raw_log(&log),
        Err(ImportError::Unclassified {
            index: 1,
            state: State::Status,
            id: 0x7f
        })
    );
}

#[test]
fn decode_renders_typed_unknown_and_malformed() {
    let records = synthetic_capture();
    let (decoded, summary) = decode_records(&records);
    assert_eq!(summary.records, records.len());
    assert_eq!(summary.records, summary.typed + summary.unknown + summary.malformed);
    assert_eq!(summary.malformed, 0);
    assert_eq!(summary.unknown, 2);
    assert_eq!(summary.typed, records.len() - 2);
    assert_eq!(summary.duration_ms(), 1_080 - 900);

    // Typed: handshake.
    let handshake = &decoded[1];
    assert_eq!(handshake.name, Some("Handshake"));
    let DecodedBody::Typed(fields) = &handshake.body else {
        panic!("handshake should be typed: {:?}", handshake.body);
    };
    assert_eq!(fields["protocolVersion"], 47);
    assert_eq!(fields["serverAddress"], "localhost");
    assert_eq!(fields["serverPort"], 25565);
    assert_eq!(fields["nextState"], "login");

    // Typed play packet with nested data.
    let join = decoded
        .iter()
        .find(|record| record.name == Some("Join Game"))
        .expect("join game record");
    let DecodedBody::Typed(fields) = &join.body else {
        panic!("join game should be typed");
    };
    assert_eq!(fields["entityId"], 42);
    assert_eq!(fields["levelType"], "default");

    // Registered but unmodelled: registry name plus bounded hex.
    let time_update = decoded
        .iter()
        .find(|record| record.name == Some("Time Update"))
        .expect("time update record");
    let DecodedBody::Unknown { preview } = &time_update.body else {
        panic!("time update should be unknown: {:?}", time_update.body);
    };
    assert_eq!(preview.hex, "030000000000000000");
    assert!(!preview.truncated());
    assert!(time_update.human().contains("Time Update <unknown> 03"));

    // Unregistered id with a long payload: hex is capped.
    let unknown = decoded.last().unwrap();
    assert_eq!(unknown.name, None);
    let DecodedBody::Unknown { preview } = &unknown.body else {
        panic!("unknown id should be unknown");
    };
    assert_eq!(preview.shown, HEX_PREVIEW_CAP);
    assert_eq!(preview.hex.len(), HEX_PREVIEW_CAP * 2);
    // 0x99 is a two-byte varint, then the payload.
    assert_eq!(preview.total, 2 + HEX_PREVIEW_CAP + 8);
    assert!(preview.truncated());
    assert!(preview.hex.starts_with("9901abab"));
    assert!(unknown.human().contains("<unknown>"));
}

#[test]
fn malformed_payload_does_not_stop_the_decode() {
    let records = vec![
        // Modelled CB login Login Success with a truncated body.
        CaptureRecord::new(
            Direction::Clientbound,
            State::Login,
            5,
            raw_packet(0x02, &[0x24, b'a']),
        ),
        CaptureRecord::new(
            Direction::Serverbound,
            State::Status,
            6,
            packet_raw(&Packet::StatusRequest),
        ),
    ];
    let (decoded, summary) = decode_records(&records);
    assert_eq!(summary.malformed, 1);
    assert_eq!(summary.typed, 1);
    assert!(matches!(decoded[0].body, DecodedBody::Malformed { .. }));
    assert!(matches!(decoded[1].body, DecodedBody::Typed(_)));
    assert!(decoded[0].human().contains("<malformed"));
}

#[test]
fn hex_preview_is_capped() {
    let preview = hex_preview(&vec![0x0f; 100]);
    assert_eq!(preview.hex.len(), HEX_PREVIEW_CAP * 2);
    assert_eq!(preview.shown, HEX_PREVIEW_CAP);
    assert_eq!(preview.total, 100);
    assert!(preview.truncated());
    assert!(!hex_preview(&[0x01, 0x02]).truncated());
    assert_eq!(hex_preview(&[0x01, 0x02]).hex, "0102");
}

#[test]
fn truncated_and_hostile_captures_fail_closed() {
    let bytes = encode_capture(&synthetic_capture()).unwrap();

    // Every cut that does not land on a record boundary is a truncated
    // capture, never a short read. Prefixes at a boundary are valid captures
    // of the records before it.
    let records = synthetic_capture();
    let mut boundaries = vec![CAPTURE_HEADER_LEN];
    let mut end = CAPTURE_HEADER_LEN;
    for record in &records {
        end += CAPTURE_RECORD_HEADER_LEN + record.raw.len();
        boundaries.push(end);
    }
    assert_eq!(*boundaries.last().unwrap(), bytes.len());
    for cut in 0..bytes.len() {
        match boundaries.iter().position(|boundary| *boundary == cut) {
            Some(records_before) => {
                assert_eq!(decode_capture(&bytes[..cut]).unwrap().len(), records_before);
            }
            None => {
                let result = decode_capture(&bytes[..cut]);
                assert!(result.is_err(), "prefix of {cut} bytes decoded");
            }
        }
    }

    // Bad magic and unknown version.
    let mut bad_magic = bytes.clone();
    bad_magic[0] = b'X';
    assert_eq!(decode_capture(&bad_magic), Err(CaptureError::BadMagic));
    let mut bad_version = bytes.clone();
    bad_version[8] = 99;
    assert_eq!(
        decode_capture(&bad_version),
        Err(CaptureError::UnsupportedVersion(99))
    );

    // Record header with an impossible length fails before allocating.
    let mut header = Vec::new();
    header.extend_from_slice(CAPTURE_MAGIC);
    header.extend_from_slice(&CAPTURE_VERSION.to_le_bytes());
    header.extend_from_slice(&[0, 3, 0, 0, 0, 0, 0, 0, 0, 0]);
    header.extend_from_slice(&((MAX_CAPTURE_PACKET as u32) + 1).to_le_bytes());
    assert_eq!(
        decode_capture(&header),
        Err(CaptureError::PacketTooLarge {
            len: MAX_CAPTURE_PACKET + 1,
            max: MAX_CAPTURE_PACKET
        })
    );

    // Zero-length record, invalid direction and invalid state.
    let mut zero_len = header[..10].to_vec();
    zero_len.extend_from_slice(&[0, 3, 0, 0, 0, 0, 0, 0, 0, 0]);
    zero_len.extend_from_slice(&0u32.to_le_bytes());
    assert_eq!(decode_capture(&zero_len), Err(CaptureError::EmptyPacket));
    let mut bad_direction = header[..10].to_vec();
    bad_direction.extend_from_slice(&[9, 3, 0, 0, 0, 0, 0, 0, 0, 0]);
    bad_direction.extend_from_slice(&1u32.to_le_bytes());
    bad_direction.push(0x00);
    assert_eq!(
        decode_capture(&bad_direction),
        Err(CaptureError::InvalidDirection(9))
    );
    let mut bad_state = header[..10].to_vec();
    bad_state.extend_from_slice(&[0, 7, 0, 0, 0, 0, 0, 0, 0, 0]);
    bad_state.extend_from_slice(&1u32.to_le_bytes());
    bad_state.push(0x00);
    assert_eq!(
        decode_capture(&bad_state),
        Err(CaptureError::InvalidState(7))
    );

    // Reader over a file larger than the cap refuses it.
    let oversized = decode_capture(&vec![0u8; MAX_CAPTURE_BYTES + 1]);
    assert!(matches!(oversized, Err(CaptureError::CaptureTooLarge { .. })));
}

#[test]
fn packet_id_reads_the_varint_at_the_front() {
    assert_eq!(packet_id(&raw_packet(0x40, &[1, 2])), Ok(0x40));
    assert_eq!(packet_id(&[0x80, 0x01, 0xff]), Ok(128));
    assert!(packet_id(&[]).is_err());
    assert!(packet_id(&[0x80, 0x80]).is_err());
}

#[test]
fn json_output_has_the_documented_shape() {
    let records = synthetic_capture();
    let bytes = encode_capture(&records).unwrap();
    let decoded_records = decode_capture(&bytes).unwrap();
    let (views, summary) = decode_records(&decoded_records);
    let document = capture_json(&views, &summary);

    assert_eq!(document["format"], "ojbs-packet-capture");
    assert_eq!(document["version"], CAPTURE_VERSION);
    assert_eq!(document["summary"]["records"], records.len());
    assert_eq!(document["summary"]["typed"], records.len() - 2);
    assert_eq!(document["summary"]["unknown"], 2);
    assert_eq!(document["summary"]["malformed"], 0);
    assert_eq!(document["summary"]["durationMs"], 180);

    let list = document["records"].as_array().expect("records array");
    assert_eq!(list.len(), records.len());

    let first = &list[0];
    assert_eq!(first["index"], 0);
    assert_eq!(first["timestampMs"], 900);
    assert_eq!(first["direction"], "serverbound");
    assert_eq!(first["state"], "status");
    assert_eq!(first["id"], 0);
    assert_eq!(first["name"], "Request");
    assert_eq!(first["kind"], "typed");
    assert_eq!(first["decoded"], serde_json::json!({}));

    let handshake = &list[1];
    assert_eq!(handshake["state"], "handshake");
    assert_eq!(handshake["name"], "Handshake");
    assert_eq!(handshake["kind"], "typed");
    assert_eq!(handshake["decoded"]["protocolVersion"], 47);
    assert_eq!(handshake["decoded"]["nextState"], "login");
    assert_eq!(handshake["rawLength"], packet_raw(&Packet::handshake("localhost", 25565, NextState::Login)).len());

    let time_update = list
        .iter()
        .find(|entry| entry["name"] == "Time Update")
        .expect("time update");
    assert_eq!(time_update["kind"], "unknown");
    assert_eq!(time_update["decoded"]["hex"], "030000000000000000");
    assert_eq!(time_update["decoded"]["hexTruncated"], false);
    assert_eq!(time_update["decoded"]["bytes"], 9);

    let unknown = list.last().unwrap();
    assert_eq!(unknown["id"], 0x99);
    assert!(unknown["name"].is_null());
    assert_eq!(unknown["kind"], "unknown");
    assert_eq!(unknown["decoded"]["hex"].as_str().unwrap().len(), HEX_PREVIEW_CAP * 2);
    assert_eq!(unknown["decoded"]["hexTruncated"], true);
    assert_eq!(unknown["decoded"]["bytes"], 2 + HEX_PREVIEW_CAP + 8);
}

#[test]
fn cli_capture_json_matches_the_library_document() {
    let records = synthetic_capture();
    let file = TempFile::new("cli-json", &encode_capture(&records).unwrap());

    let output = Command::new(BIN)
        .args(["capture", file.path().to_str().unwrap(), "--json"])
        .output()
        .expect("run ojbs-proto capture");
    assert!(
        output.status.success(),
        "stderr={}",
        String::from_utf8_lossy(&output.stderr)
    );
    let value: Value = serde_json::from_slice(&output.stdout).expect("stdout is JSON");
    let (views, summary) = decode_records(&records);
    assert_eq!(value, capture_json(&views, &summary));
    assert_eq!(value["records"][1]["decoded"]["serverPort"], 25565);
    assert_eq!(value["records"].as_array().unwrap().len(), records.len());
}

#[test]
fn cli_capture_human_lists_every_record() {
    let records = synthetic_capture();
    let file = TempFile::new("cli-human", &encode_capture(&records).unwrap());
    let output = Command::new(BIN)
        .args(["capture", file.path().to_str().unwrap()])
        .output()
        .expect("run ojbs-proto capture");
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("0x00 Handshake"), "stdout={stdout}");
    assert!(stdout.contains("protocolVersion=47"), "stdout={stdout}");
    assert!(stdout.contains("0x01 Join Game"), "stdout={stdout}");
    assert!(stdout.contains("<unknown> 9901abab"), "stdout={stdout}");
    assert!(stdout.contains("2 unknown, 0 malformed"), "stdout={stdout}");
}

#[test]
fn cli_replay_to_file_and_stdout_round_trips() {
    let bytes = encode_capture(&synthetic_capture()).unwrap();
    let input = TempFile::new("replay-in", &bytes);
    let output_path = unique_path("replay-out");

    let output = Command::new(BIN)
        .args([
            "replay",
            input.path().to_str().unwrap(),
            "--to",
            output_path.to_str().unwrap(),
        ])
        .output()
        .expect("run ojbs-proto replay");
    assert!(
        output.status.success(),
        "stderr={}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("round-trip ok"), "stdout={stdout}");
    assert_eq!(std::fs::read(&output_path).unwrap(), bytes);
    let _ = std::fs::remove_file(&output_path);

    // Without --to, the exact stream goes to stdout and the note to stderr.
    let output = Command::new(BIN)
        .args(["replay", input.path().to_str().unwrap()])
        .output()
        .expect("run ojbs-proto replay");
    assert!(output.status.success());
    assert_eq!(output.stdout, bytes);
    assert!(String::from_utf8_lossy(&output.stderr).contains("round-trip ok"));
}

#[test]
fn cli_import_then_capture_round_trip() {
    let mut log = Vec::new();
    for raw in [
        packet_raw(&Packet::handshake("localhost", 25565, NextState::Login)),
        packet_raw(&Packet::LoginStart { name: "killywilly".into() }),
        packet_raw(&Packet::LoginSuccess { uuid: UUID.into(), username: "killywilly".into() }),
        clientbound_raw(&join_game()),
        clientbound_raw(&ClientboundPacket::SpawnObject(SpawnObject {
            entity_id: 9,
            kind: 60,
            position: [1.0, 2.0, 3.0],
            pitch: 0,
            yaw: 0,
            object_data: 0,
            velocity: [0; 3],
        })),
        serverbound_raw(&ServerboundPacket::Chat { message: "bench".into() }),
    ] {
        log.extend_from_slice(&frame(&raw));
    }
    let log_file = TempFile::new("import-log", &log);
    let capture_path = unique_path("import-out");

    let output = Command::new(BIN)
        .args([
            "import",
            log_file.path().to_str().unwrap(),
            "--out",
            capture_path.to_str().unwrap(),
        ])
        .output()
        .expect("run ojbs-proto import");
    assert!(
        output.status.success(),
        "stderr={}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("6 records"), "stdout={stdout}");
    assert!(stdout.contains("1 handshake, 0 status, 2 login, 3 play"), "stdout={stdout}");
    assert!(stdout.contains("compression none"), "stdout={stdout}");

    // The output decodes through `capture --json` with the expected states.
    let output = Command::new(BIN)
        .args(["capture", capture_path.to_str().unwrap(), "--json"])
        .output()
        .expect("run ojbs-proto capture");
    assert!(output.status.success());
    let value: Value = serde_json::from_slice(&output.stdout).unwrap();
    let states: Vec<&str> = value["records"]
        .as_array()
        .unwrap()
        .iter()
        .map(|record| record["state"].as_str().unwrap())
        .collect();
    assert_eq!(states, ["handshake", "login", "login", "play", "play", "play"]);
    assert_eq!(value["records"][3]["name"], "Join Game");
    assert_eq!(value["records"][4]["name"], "Spawn Object");
    assert_eq!(value["records"][4]["decoded"]["entityId"], 9);
    assert_eq!(value["records"][5]["decoded"]["message"], "bench");

    // And `replay --to` reproduces the imported capture byte for byte.
    let replayed = unique_path("import-replayed");
    let output = Command::new(BIN)
        .args([
            "replay",
            capture_path.to_str().unwrap(),
            "--to",
            replayed.to_str().unwrap(),
        ])
        .output()
        .expect("run ojbs-proto replay");
    assert!(output.status.success());
    assert_eq!(std::fs::read(&replayed).unwrap(), std::fs::read(&capture_path).unwrap());
    let _ = std::fs::remove_file(&capture_path);
    let _ = std::fs::remove_file(&replayed);
}

#[test]
fn cli_reports_bad_captures_without_writing() {
    let junk = TempFile::new("junk", b"not a capture at all");
    let output = Command::new(BIN)
        .args(["capture", junk.path().to_str().unwrap()])
        .output()
        .expect("run ojbs-proto capture");
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("bad magic"));

    let output = Command::new(BIN)
        .args(["replay", junk.path().to_str().unwrap()])
        .output()
        .expect("run ojbs-proto replay");
    assert!(!output.status.success());
    assert!(output.stdout.is_empty());

    let output = Command::new(BIN)
        .args(["capture", "definitely-missing-file.capture"])
        .output()
        .expect("run ojbs-proto capture");
    assert!(!output.status.success());

    let output = Command::new(BIN)
        .args(["import", junk.path().to_str().unwrap()])
        .output()
        .expect("run ojbs-proto import");
    assert!(!output.status.success());
}
