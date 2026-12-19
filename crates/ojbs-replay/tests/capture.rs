//! End-to-end tests for capture -> replay conversion.
//!
//! Synthetic `OJBSPCAP` captures are built byte by byte through the proto
//! crate's encoder, converted through the CLI and the library, and read back
//! through `Replay` to check count, order, timestamps and metadata.

use std::path::{Path, PathBuf};

use ojbs_proto::capture::{encode_capture, CaptureRecord};
use ojbs_proto::{write_varint, Direction, State};
use ojbs_replay::capture::{self, CaptureConfig};
use ojbs_replay::cli;
use ojbs_replay::loader;
use ojbs_replay::{Replay, ReplayError, ReplayFormat};

fn temp_dir(name: &str) -> PathBuf {
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "ojbs-replay-capture-{name}-{}-{nonce}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

struct Cleanup(PathBuf);
impl Drop for Cleanup {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn args(values: &[&str]) -> Vec<String> {
    values.iter().map(|value| value.to_string()).collect()
}

fn raw_packet(id: i32, body: &[u8]) -> Vec<u8> {
    let mut raw = Vec::new();
    write_varint(&mut raw, id);
    raw.extend_from_slice(body);
    raw
}

/// Five records across all four states and both directions, timestamps
/// 0, 0, 50, 50, 120.
fn synthetic_records() -> Vec<CaptureRecord> {
    vec![
        CaptureRecord::new(
            Direction::Serverbound,
            State::Handshake,
            0,
            raw_packet(0x00, &[0x2f, 0x08]),
        ),
        CaptureRecord::new(
            Direction::Clientbound,
            State::Status,
            0,
            raw_packet(0x00, &[1, 2, 3]),
        ),
        CaptureRecord::new(
            Direction::Clientbound,
            State::Play,
            50,
            raw_packet(0x26, &[4, 5]),
        ),
        CaptureRecord::new(
            Direction::Serverbound,
            State::Play,
            50,
            raw_packet(0x03, &[]),
        ),
        CaptureRecord::new(
            Direction::Clientbound,
            State::Play,
            120,
            raw_packet(0x2c, &[0xff; 16]),
        ),
    ]
}

fn write_capture(dir: &Path, name: &str, records: &[CaptureRecord]) -> PathBuf {
    let path = dir.join(name);
    let bytes = encode_capture(records).expect("encode capture");
    std::fs::write(&path, bytes).unwrap();
    path
}

#[test]
fn capture_round_trips_into_rewind() {
    let dir = temp_dir("rewind");
    let _cleanup = Cleanup(dir.clone());
    let records = synthetic_records();
    let source = write_capture(&dir, "traffic.ojbscap", &records);
    let target = dir.join("out.rewind");

    let report = capture::from_capture(&source, &target, &CaptureConfig::default()).unwrap();
    assert_eq!(report.target_format, "lunar-rewind");
    assert_eq!(report.packets_in, 5);
    assert_eq!(report.packets_out, 8); // 5 RawNetwork + 3 TickMarker
    assert_eq!(report.tick_markers, 3);
    assert_eq!(report.bytes_out, std::fs::metadata(&target).unwrap().len() as usize);

    let replay = Replay::open(&target).unwrap();
    assert_eq!(replay.format, ReplayFormat::LunarRewind);
    assert_eq!(replay.count_packets().unwrap(), 8);

    let packets: Vec<_> = replay
        .packets()
        .unwrap()
        .collect::<Result<Vec<_>, _>>()
        .unwrap();
    assert_eq!(packets.len(), 8);
    assert_eq!(packets[0].event, Some("TickMarker"));
    assert_eq!(packets[0].time_ms, Some(0));
    assert_eq!(packets[1].event, Some("RawNetwork"));

    let raw_events: Vec<_> = packets
        .iter()
        .filter(|packet| packet.event == Some("RawNetwork"))
        .collect();
    assert_eq!(raw_events.len(), records.len());
    for (index, (event, record)) in raw_events.iter().zip(records.iter()).enumerate() {
        let expected_id = record.id().unwrap();
        let expected_payload = record.payload().unwrap();
        let raw = loader::decode_raw_network(&event.body).unwrap();
        assert_eq!(raw.packet_id, expected_id, "record {index} id");
        assert_eq!(raw.data, expected_payload, "record {index} payload");
        assert_eq!(
            raw.direction,
            capture::raw_direction(record.direction),
            "record {index} direction"
        );
        assert_eq!(
            raw.state,
            capture::raw_state(record.state),
            "record {index} state"
        );
        assert_eq!(
            event.time_ms,
            Some(record.timestamp_ms as i64),
            "record {index} timestamp"
        );
    }

    // TickMarker timestamps follow the distinct capture timestamps.
    let marker_times: Vec<_> = packets
        .iter()
        .filter(|packet| packet.event == Some("TickMarker"))
        .map(|packet| packet.time_ms.unwrap())
        .collect();
    assert_eq!(marker_times, vec![0, 50, 120]);

    let meta = replay.rewind.as_ref().unwrap();
    assert_eq!(meta.minecraft_version, "1.8.9");
    assert_eq!(meta.minecraft_protocol_version, 47);
    assert_eq!(meta.duration, 120);
    assert_eq!(meta.player_name, "Unknown");
}

#[test]
fn capture_round_trips_into_mcpr() {
    let dir = temp_dir("mcpr");
    let _cleanup = Cleanup(dir.clone());
    let records = synthetic_records();
    let source = write_capture(&dir, "traffic.ojbscap", &records);
    let target = dir.join("out.mcpr");
    let config = CaptureConfig::default()
        .with_server("mc.example.net")
        .with_user("killywilly");

    let report = capture::from_capture(&source, &target, &config).unwrap();
    assert_eq!(report.target_format, "upstream-mcpr");
    assert_eq!(report.packets_in, 5);
    assert_eq!(report.packets_out, 5);
    assert_eq!(report.server.as_deref(), Some("mc.example.net"));
    assert_eq!(report.user.as_deref(), Some("killywilly"));

    let replay = Replay::open(&target).unwrap();
    assert_eq!(replay.format, ReplayFormat::UpstreamMcpr);
    assert_eq!(replay.count_packets().unwrap(), 5);

    let packets: Vec<_> = replay
        .packets()
        .unwrap()
        .collect::<Result<Vec<_>, _>>()
        .unwrap();
    assert_eq!(packets.len(), records.len());
    for (index, (packet, record)) in packets.iter().zip(records.iter()).enumerate() {
        assert_eq!(packet.time_ms, Some(record.timestamp_ms as i64), "record {index} time");
        assert_eq!(packet.packet_id, record.id().unwrap(), "record {index} id");
        assert_eq!(packet.body, record.payload().unwrap(), "record {index} body");
        assert_eq!(packet.event, None);
    }

    // The raw recording.tmcpr framing is int32 time, int32 length, varint id + body.
    let stream = replay
        .container
        .read(ojbs_replay::reader::MCPR_STREAM, &replay.limits)
        .unwrap()
        .unwrap();
    assert_eq!(&stream[0..4], &0i32.to_be_bytes());
    assert_eq!(&stream[4..8], &3i32.to_be_bytes()); // varint id 0x00 + two body bytes
    assert_eq!(&stream[8..11], &[0x00, 0x2f, 0x08]);
    // Second record starts at 8 + 3 = 11: time 0, length 4, id 0 + three bytes.
    assert_eq!(&stream[11..15], &0i32.to_be_bytes());
    assert_eq!(&stream[15..19], &4i32.to_be_bytes());
    assert_eq!(&stream[19..23], &[0x00, 1, 2, 3]);

    let meta = replay.upstream.as_ref().unwrap();
    assert_eq!(meta.file_format, "MCPR");
    assert_eq!(meta.file_format_version, 14);
    assert_eq!(meta.server_name.as_deref(), Some("mc.example.net"));
    assert_eq!(meta.mcversion, "1.8.9");
    assert_eq!(meta.protocol, 47);
    assert_eq!(meta.duration, 120);
    assert_eq!(meta.generator.as_deref(), Some("ojbs-replay"));
}

#[test]
fn nonzero_capture_epoch_is_normalised_to_zero() {
    let dir = temp_dir("epoch");
    let _cleanup = Cleanup(dir.clone());
    let records = vec![
        CaptureRecord::new(
            Direction::Clientbound,
            State::Play,
            1_700_000_000_000,
            raw_packet(0x26, &[1]),
        ),
        CaptureRecord::new(
            Direction::Serverbound,
            State::Play,
            1_700_000_000_050,
            raw_packet(0x03, &[2]),
        ),
    ];
    let source = write_capture(&dir, "epoch.ojbscap", &records);

    for (name, format) in [
        ("out.rewind", ReplayFormat::LunarRewind),
        ("out.mcpr", ReplayFormat::UpstreamMcpr),
    ] {
        let target = dir.join(name);
        capture::from_capture(&source, &target, &CaptureConfig::default()).unwrap();
        let replay = Replay::open(&target).unwrap();
        assert_eq!(replay.format, format);
        let packets: Vec<_> = replay
            .packets()
            .unwrap()
            .collect::<Result<Vec<_>, _>>()
            .unwrap();
        let timed: Vec<_> = packets
            .iter()
            .filter(|packet| packet.event != Some("TickMarker"))
            .collect();
        assert_eq!(timed.len(), 2);
        assert_eq!(timed[0].time_ms, Some(0));
        assert_eq!(timed[1].time_ms, Some(50));
    }
}

#[test]
fn empty_capture_fails_closed() {
    let dir = temp_dir("empty");
    let _cleanup = Cleanup(dir.clone());
    let source = write_capture(&dir, "empty.ojbscap", &[]);

    for name in ["empty.rewind", "empty.mcpr"] {
        let target = dir.join(name);
        let result = capture::from_capture(&source, &target, &CaptureConfig::default());
        assert!(matches!(result, Err(ReplayError::Format(_))), "{name}: {result:?}");
        assert!(!target.exists(), "{name} should not be written");
    }
    assert!(matches!(
        capture::document_from_capture(&[], ReplayFormat::LunarRewind, &CaptureConfig::default()),
        Err(ReplayError::Format(_))
    ));
}

#[test]
fn bad_record_fails_closed() {
    let dir = temp_dir("bad");
    let _cleanup = Cleanup(dir.clone());
    let records = synthetic_records();

    // A capture whose final record body is cut short.
    let mut bytes = encode_capture(&records).unwrap();
    bytes.truncate(bytes.len() - 2);
    let truncated = dir.join("truncated.ojbscap");
    std::fs::write(&truncated, &bytes).unwrap();
    let target = dir.join("truncated.rewind");
    assert!(capture::from_capture(&truncated, &target, &CaptureConfig::default()).is_err());
    assert!(!target.exists());

    // A record whose raw packet id is not a valid varint.
    let mut bad = Vec::new();
    bad.extend_from_slice(b"OJBSPCAP");
    bad.extend_from_slice(&1u16.to_le_bytes());
    bad.push(0); // serverbound
    bad.push(3); // play
    bad.extend_from_slice(&0u64.to_le_bytes());
    bad.extend_from_slice(&1u32.to_le_bytes());
    bad.push(0xff); // unterminated varint
    let bad_path = dir.join("bad-varint.ojbscap");
    std::fs::write(&bad_path, &bad).unwrap();
    let target = dir.join("bad-varint.mcpr");
    assert!(capture::from_capture(&bad_path, &target, &CaptureConfig::default()).is_err());
    assert!(!target.exists());

    // Not a capture at all.
    let magic = dir.join("magic.ojbscap");
    std::fs::write(&magic, b"NOTACAP!").unwrap();
    let target = dir.join("magic.mcpr");
    assert!(capture::from_capture(&magic, &target, &CaptureConfig::default()).is_err());
    assert!(!target.exists());

    // Unknown output extension is refused before the capture is read.
    let target = dir.join("out.zip");
    assert!(matches!(
        capture::from_capture(&truncated, &target, &CaptureConfig::default()),
        Err(ReplayError::Format(_))
    ));
}

#[test]
fn cli_from_capture_writes_both_containers_and_metadata() {
    let dir = temp_dir("cli");
    let _cleanup = Cleanup(dir.clone());
    let source = write_capture(&dir, "traffic.ojbscap", &synthetic_records());
    let source_str = source.to_str().unwrap();

    let rewind = dir.join("cli.rewind");
    let output = cli::execute(&args(&[
        "from-capture",
        source_str,
        rewind.to_str().unwrap(),
        "--server",
        "mc.example.net",
        "--user",
        "killywilly",
        "--json",
    ]))
    .unwrap();
    let value: serde_json::Value = serde_json::from_str(&output.rendered()).unwrap();
    assert_eq!(value["targetFormat"], "lunar-rewind");
    assert_eq!(value["packetsIn"], 5);
    assert_eq!(value["packetsOut"], 8);
    assert_eq!(value["tickMarkers"], 3);
    assert_eq!(value["server"], "mc.example.net");
    assert_eq!(value["user"], "killywilly");
    assert_eq!(value["mcVersion"], "1.8.9");

    let replay = Replay::open(&rewind).unwrap();
    let meta = replay.rewind.as_ref().unwrap();
    assert_eq!(meta.player_name, "killywilly");
    assert_eq!(meta.minecraft_version, "1.8.9");
    assert_eq!(meta.minecraft_protocol_version, 47);

    let mcpr = dir.join("cli.mcpr");
    let text = cli::execute(&args(&[
        "from-capture",
        source_str,
        mcpr.to_str().unwrap(),
        "--server=mc.example.net",
        "--user=killywilly",
    ]))
    .unwrap();
    assert!(text.text.contains("lunar-rewind") || text.text.contains("upstream-mcpr"));
    assert!(text.text.contains("upstream-mcpr"));
    assert!(text.text.contains("mc.example.net"));
    assert!(text.text.contains("killywilly"));
    assert!(mcpr.exists());

    let replay = Replay::open(&mcpr).unwrap();
    let meta = replay.upstream.as_ref().unwrap();
    assert_eq!(meta.server_name.as_deref(), Some("mc.example.net"));
    assert_eq!(meta.mcversion, "1.8.9");
    assert_eq!(meta.protocol, 47);

    // Missing operands and bad flags are errors.
    assert!(cli::execute(&args(&["from-capture", source_str])).is_err());
    assert!(cli::execute(&args(&["from-capture"])).is_err());
    assert!(cli::execute(&args(&[
        "from-capture",
        source_str,
        dir.join("x.rewind").to_str().unwrap(),
        "--server",
    ]))
    .is_err());
    assert!(cli::execute(&args(&[
        "from-capture",
        source_str,
        dir.join("x.rewind").to_str().unwrap(),
        "--user",
    ]))
    .is_err());
}
