//! End-to-end tests over synthetic containers built byte by byte in the test.
//!
//! The fixtures are assembled here rather than through the crate's writer so
//! the reader is exercised against foreign bytes: zip framing, both metadata
//! schemas, both record framings, a Rewind stream compressed with zlib and a
//! snapshot stream.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use ojbs_replay::cli;
use ojbs_replay::codec::{self, Compression};
use ojbs_replay::loader::{self, RawNetworkPacket};
use ojbs_replay::stream;
use ojbs_replay::{Replay, ReplayError, ReplayFormat};
use ojbs_replay::zip::ZipWriter;

// ---------------------------------------------------------------------------
// helpers
// ---------------------------------------------------------------------------

fn temp_dir(name: &str) -> PathBuf {
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "ojbs-replay-{name}-{}-{nonce}",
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

/// Local LEB128 VarInt, so fixture framing does not lean on the crate.
fn varint(value: i32) -> Vec<u8> {
    let mut value = value as u32;
    let mut out = Vec::new();
    loop {
        if value & !0x7f == 0 {
            out.push(value as u8);
            return out;
        }
        out.push(((value & 0x7f) as u8) | 0x80);
        value >>= 7;
    }
}

/// One upstream `recording.tmcpr` record: `int32 time, int32 length, varint id + body`.
fn mcpr_record(time_ms: i32, packet_id: i32, body: &[u8]) -> Vec<u8> {
    let mut payload = varint(packet_id);
    payload.extend_from_slice(body);
    let mut out = Vec::new();
    out.extend_from_slice(&time_ms.to_be_bytes());
    out.extend_from_slice(&(payload.len() as i32).to_be_bytes());
    out.extend_from_slice(&payload);
    out
}

/// One Rewind record: `varint compressedLen [, varint rawLen], payload, int16 seek`.
fn rewind_record(payload: &[u8], compression: &Compression, level: u32) -> Vec<u8> {
    let packed = codec::compress(compression, payload, level).expect("fixture compression");
    let mut out = varint(packed.len() as i32);
    if compression.stores_raw_len() {
        out.extend_from_slice(&varint(payload.len() as i32));
    }
    out.extend_from_slice(&packed);
    let total = out.len() + 2;
    out.extend_from_slice(&(total as u16).to_be_bytes());
    out
}

fn rewind_event(packet_id: i32, body: &[u8]) -> Vec<u8> {
    let mut payload = varint(packet_id);
    payload.extend_from_slice(body);
    payload
}

fn tick_marker(time_ms: i64) -> Vec<u8> {
    let mut body = Vec::new();
    let mut value = time_ms as u64;
    loop {
        if value & !0x7f == 0 {
            body.push(value as u8);
            break;
        }
        body.push(((value & 0x7f) as u8) | 0x80);
        value >>= 7;
    }
    rewind_event(0, &body)
}

/// An upstream `.mcpr` archive, all entries written by the test.
fn build_mcpr() -> Vec<u8> {
    let meta = r#"{
  "singleplayer": true,
  "serverName": "mc.example.net",
  "duration": 1500,
  "date": 1700000000000,
  "mcversion": "1.8.9",
  "fileFormat": "MCPR",
  "fileFormatVersion": 14,
  "protocol": 47,
  "generator": "ReplayMod v2.6.19",
  "selfId": -1,
  "players": ["069a79f4-44e9-4726-a5be-fca90e38aaf5"],
  "someFutureField": {"a": 1}
}"#;
    let mut stream = Vec::new();
    stream.extend_from_slice(&mcpr_record(0, 0x26, &[0x01, 0x02, 0x03]));
    stream.extend_from_slice(&mcpr_record(50, 0x26, &[0x04]));
    stream.extend_from_slice(&mcpr_record(50, 0x12, &[]));
    stream.extend_from_slice(&mcpr_record(1500, 0x2c, &[0xff; 10]));

    let mut zip = ZipWriter::new();
    zip.add_best("metaData.json", meta.as_bytes()).unwrap();
    zip.add_deflated("recording.tmcpr", &stream, 6).unwrap();
    zip.add_stored(
        "recording.tmcpr.crc32",
        format!("{:08x}", crc32_of(&stream)).as_bytes(),
    )
    .unwrap();
    zip.add_best(
        "markers.json",
        br#"[{"time":0,"name":"START_CUT"},{"time":1200,"name":"END_CUT"}]"#,
    )
    .unwrap();
    zip.add_best("mods.json", br#"{"replaymod":"2.6.19"}"#).unwrap();
    zip.add_stored("resourcepack/index.json", b"{\"packs\":[]}").unwrap();
    zip.add_stored("thumb.jpg", &[0xff, 0xd8, 0xff, 0xe0, 0x00, 0x10]).unwrap();
    zip.finish()
}

/// A Rewind `.rewind` archive, written by the test.
fn build_rewind() -> Vec<u8> {
    let meta = r#"{
  "id": "6f1c8f0e-2a4b-4b9d-8c2e-3f0a5b7d9e11",
  "recorderVersion": 0,
  "rewindProtocolVersion": 0,
  "minecraftVersion": "1.8.9",
  "minecraftProtocolVersion": 47,
  "duration": 3000,
  "timestamp": 1700000000000,
  "markers": [0, 2000],
  "snapshots": {"0": {"id": "snap0", "duration": 3000}},
  "playerName": "killywilly",
  "playerUUID": "069a79f4-44e9-4726-a5be-fca90e38aaf5",
  "locations": {"LIVE_EXPERIENCE": "multiplayer"},
  "shadow": false,
  "externalMods": {"lunar": "2.0"},
  "mainCompression": "zlib",
  "snapshotsCompression": "zlib"
}"#;

    let raw = RawNetworkPacket::new(0x26, vec![0x01, 0x02, 0x03]);
    let raw_two = RawNetworkPacket::new(0x2c, vec![0xff; 10]);

    let mut packets = Vec::new();
    for payload in [
        tick_marker(0),
        rewind_event(1, &loader::encode_raw_network(&raw)),
        tick_marker(500),
        rewind_event(1, &loader::encode_raw_network(&raw_two)),
    ] {
        packets.extend_from_slice(&rewind_record(&payload, &Compression::Zlib, 1));
    }

    let mut snapshot = Vec::new();
    for payload in [
        tick_marker(0),
        rewind_event(1, &loader::encode_raw_network(&raw)),
    ] {
        snapshot.extend_from_slice(&rewind_record(&payload, &Compression::Zlib, 1));
    }

    let mut zip = ZipWriter::new();
    zip.add_best("metadata.json", meta.as_bytes()).unwrap();
    zip.add_stored("packets.dat", &packets).unwrap();
    zip.add_stored("snapshots/0/packets.dat", &snapshot).unwrap();
    zip.add_deflated("packs/pack1.zip", &[0x50, 0x4b, 0x03, 0x04, 0x00], 1)
        .unwrap();
    zip.finish()
}

/// CRC-32 without pulling a dependency into the test crate: table-less
/// bitwise, fine for a few hundred fixture bytes.
fn crc32_of(data: &[u8]) -> u32 {
    let mut crc = 0xffff_ffffu32;
    for byte in data {
        crc ^= u32::from(*byte);
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xedb8_8320 & mask);
        }
    }
    !crc
}

// ---------------------------------------------------------------------------
// reading
// ---------------------------------------------------------------------------

#[test]
fn upstream_container_reads() {
    let dir = temp_dir("mcpr");
    let _cleanup = Cleanup(dir.clone());
    let path = dir.join("sample.mcpr");
    std::fs::write(&path, build_mcpr()).unwrap();

    let replay = Replay::open(&path).unwrap();
    assert_eq!(replay.format, ReplayFormat::UpstreamMcpr);

    let meta = replay.upstream.as_ref().unwrap();
    assert_eq!(meta.file_format, "MCPR");
    assert_eq!(meta.file_format_version, 14);
    assert_eq!(meta.protocol, 47);
    assert_eq!(meta.generator.as_deref(), Some("ReplayMod v2.6.19"));
    assert!(meta.server_label() == Some("mc.example.net"));
    assert!(meta.extra.contains_key("someFutureField"));

    assert_eq!(replay.markers.len(), 2);
    assert_eq!(replay.markers[1].name, "END_CUT");
    assert_eq!(replay.mods.get("replaymod").map(String::as_str), Some("2.6.19"));
    assert_eq!(replay.thumbnail.as_deref(), Some(&[0xff, 0xd8, 0xff, 0xe0, 0x00, 0x10][..]));
    assert!(replay.rewind.is_none());
    assert!(replay.snapshots().unwrap().is_empty());

    let packets: Vec<_> = replay
        .packets()
        .unwrap()
        .collect::<Result<Vec<_>, _>>()
        .unwrap();
    assert_eq!(packets.len(), 4);
    assert_eq!(packets[0].time_ms, Some(0));
    assert_eq!(packets[0].packet_id, 0x26);
    assert_eq!(packets[0].body, vec![1, 2, 3]);
    assert_eq!(packets[2].time_ms, Some(50));
    assert_eq!(packets[2].packet_id, 0x12);
    assert!(packets[2].body.is_empty());
    assert_eq!(packets[3].time_ms, Some(1500));
    assert_eq!(packets[3].body_len, 10);
    // Upstream ids are ReplayStudio's, not Lunar events: no event name.
    assert!(packets.iter().all(|packet| packet.event.is_none()));
    assert!(!packets[0].is_raw_network());

    assert_eq!(replay.count_packets().unwrap(), 4);
    assert_eq!(replay.duration_ms().unwrap(), 1500);

    let info = replay.info().unwrap();
    assert_eq!(info.format, "upstream-mcpr");
    assert_eq!(info.container, "zip");
    assert_eq!(info.packet_count, 4);
    assert_eq!(info.marker_count, 2);
    assert_eq!(info.snapshot_count, 0);
    assert!(info.thumbnail);
    assert_eq!(info.mod_count, 1);
}

#[test]
fn rewind_container_reads() {
    let dir = temp_dir("rewind");
    let _cleanup = Cleanup(dir.clone());
    let path = dir.join("sample.rewind");
    std::fs::write(&path, build_rewind()).unwrap();

    let replay = Replay::open(&path).unwrap();
    assert_eq!(replay.format, ReplayFormat::LunarRewind);

    let meta = replay.rewind.as_ref().unwrap();
    assert_eq!(meta.minecraft_version, "1.8.9");
    assert_eq!(meta.minecraft_protocol_version, 47);
    assert_eq!(meta.duration, 3000);
    assert_eq!(meta.player_name, "killywilly");
    assert_eq!(meta.markers, vec![0, 2000]);
    assert_eq!(meta.main_compression, Compression::Zlib);
    assert_eq!(meta.snapshot_ids(), vec!["0"]);
    assert_eq!(meta.external_mods.get("lunar").map(String::as_str), Some("2.0"));
    assert!(!meta.shadow);

    let packets: Vec<_> = replay
        .packets()
        .unwrap()
        .collect::<Result<Vec<_>, _>>()
        .unwrap();
    assert_eq!(packets.len(), 4);

    // TickMarker, RawNetwork at t=0, TickMarker at 500, RawNetwork at t=500.
    assert_eq!(packets[0].packet_id, 0);
    assert_eq!(packets[0].event, Some("TickMarker"));
    assert_eq!(packets[0].time_ms, Some(0));
    assert_eq!(packets[1].packet_id, 1);
    assert_eq!(packets[1].event, Some("RawNetwork"));
    assert!(packets[1].is_raw_network());
    assert_eq!(packets[1].time_ms, Some(0));

    let raw = loader::decode_raw_network(&packets[1].body).unwrap();
    assert_eq!(raw.packet_id, 0x26);
    assert_eq!(raw.data, vec![1, 2, 3]);
    assert_eq!(raw.direction, loader::DIRECTION_CLIENTBOUND);
    assert_eq!(raw.state, loader::STATE_PLAY);

    assert_eq!(packets[2].event, Some("TickMarker"));
    assert_eq!(packets[2].time_ms, Some(500));
    assert_eq!(packets[3].time_ms, Some(500));
    let raw = loader::decode_raw_network(&packets[3].body).unwrap();
    assert_eq!(raw.packet_id, 0x2c);
    assert_eq!(raw.data.len(), 10);

    assert_eq!(replay.count_packets().unwrap(), 4);
    assert_eq!(replay.duration_ms().unwrap(), 3000);

    let snapshots = replay.snapshots().unwrap();
    assert_eq!(snapshots.len(), 1);
    assert_eq!(snapshots[0].id, "0");
    assert_eq!(snapshots[0].entry, "snapshots/0/packets.dat");
    assert_eq!(snapshots[0].packets, 2);
    assert!(snapshots[0].bytes > 0);
    let snapshot_packets: Vec<_> = replay
        .snapshot_packets("0")
        .unwrap()
        .collect::<Result<Vec<_>, _>>()
        .unwrap();
    assert_eq!(snapshot_packets.len(), 2);
    assert_eq!(snapshot_packets[1].event, Some("RawNetwork"));

    let info = replay.info().unwrap();
    assert_eq!(info.format, "lunar-rewind");
    assert_eq!(info.snapshot_count, 1);
    assert_eq!(info.main_compression.as_deref(), Some("zlib"));
    // markers come from metadata.json markers[], not markers.json
    assert_eq!(info.marker_count, 2);
}

#[test]
fn version_detection_picks_the_right_reader() {
    let dir = temp_dir("detect");
    let _cleanup = Cleanup(dir.clone());

    // Bare `metadata.json` (no packets.dat) plus `recording.tmcpr`: the folder
    // holds a Rewind-shaped metadata file but only one complete container, and
    // `metaData.json` names MCPR. The MCPR side must win because the Rewind
    // pair is incomplete.
    let mut zip = ZipWriter::new();
    zip.add_stored("metaData.json", br#"{"fileFormat":"MCPR","fileFormatVersion":14}"#)
        .unwrap();
    zip.add_stored("recording.tmcpr", &[]).unwrap();
    zip.add_stored("metadata.json", br#"{"rewindProtocolVersion":0}"#).unwrap();
    let path = dir.join("mixed.mcpr");
    std::fs::write(&path, zip.finish()).unwrap();
    assert_eq!(Replay::open(&path).unwrap().format, ReplayFormat::UpstreamMcpr);

    // Both complete pairs present: metadata.json declaring Rewind wins.
    let mut zip = ZipWriter::new();
    zip.add_stored(
        "metadata.json",
        br#"{"rewindProtocolVersion":0,"mainCompression":"zlib"}"#,
    )
    .unwrap();
    zip.add_stored("packets.dat", &[]).unwrap();
    zip.add_stored("metaData.json", br#"{"fileFormat":"MCPR"}"#).unwrap();
    zip.add_stored("recording.tmcpr", &[]).unwrap();
    let path = dir.join("both.rewind");
    std::fs::write(&path, zip.finish()).unwrap();
    assert_eq!(Replay::open(&path).unwrap().format, ReplayFormat::LunarRewind);
}

#[test]
fn neither_format_fails_closed() {
    let dir = temp_dir("unknown");
    let _cleanup = Cleanup(dir.clone());

    let mut zip = ZipWriter::new();
    zip.add_stored("readme.txt", b"not a replay").unwrap();
    zip.add_stored("metadata.json.bak", b"{}").unwrap();
    let path = dir.join("junk.zip");
    std::fs::write(&path, zip.finish()).unwrap();
    match Replay::open(&path) {
        Err(ReplayError::UnsupportedFormat { entries }) => {
            assert!(entries.contains(&"readme.txt".to_string()));
        }
        other => panic!("expected UnsupportedFormat, got {other:?}"),
    }

    // A zip is not required: plain garbage is refused at the zip layer.
    let path = dir.join("garbage.mcpr");
    std::fs::write(&path, b"PK\x03\x04 this is not a zip").unwrap();
    assert!(matches!(Replay::open(&path), Err(ReplayError::Zip(_)) | Err(ReplayError::Truncated { .. })));

    // A metaData.json that is not MCPR is refused even though the entry exists.
    let mut zip = ZipWriter::new();
    zip.add_stored("metaData.json", br#"{"fileFormat":"OTHER"}"#).unwrap();
    let path = dir.join("wrong-format.mcpr");
    std::fs::write(&path, zip.finish()).unwrap();
    assert!(matches!(Replay::open(&path), Err(ReplayError::Format(_))));
}

#[test]
fn malformed_and_truncated_streams_fail_closed() {
    let dir = temp_dir("broken");
    let _cleanup = Cleanup(dir.clone());

    // Truncated mcpr record.
    let mut stream = mcpr_record(0, 0x26, &[1, 2, 3]);
    stream.extend_from_slice(&mcpr_record(50, 0x26, &[4, 5]));
    stream.truncate(stream.len() - 1);
    let mut zip = ZipWriter::new();
    zip.add_best("metaData.json", br#"{"fileFormat":"MCPR","fileFormatVersion":14}"#)
        .unwrap();
    zip.add_stored("recording.tmcpr", &stream).unwrap();
    let path = dir.join("cut.mcpr");
    std::fs::write(&path, zip.finish()).unwrap();
    let replay = Replay::open(&path).unwrap();
    let mut iter = replay.packets().unwrap();
    assert!(iter.next().unwrap().is_ok());
    assert!(matches!(iter.next(), Some(Err(ReplayError::Truncated { .. }))));
    // Fail closed: the iterator stops instead of resyncing.
    assert!(iter.next().is_none());
    assert!(replay.count_packets().is_err());

    // Rewind record declaring a compressed length past its payload.
    let mut bad = varint(4096);
    bad.extend_from_slice(&[0u8; 8]);
    let mut zip = ZipWriter::new();
    zip.add_best(
        "metadata.json",
        br#"{"mainCompression":"zlib","rewindProtocolVersion":0}"#,
    )
    .unwrap();
    zip.add_stored("packets.dat", &bad).unwrap();
    let path = dir.join("cut.rewind");
    std::fs::write(&path, zip.finish()).unwrap();
    let replay = Replay::open(&path).unwrap();
    assert!(matches!(
        replay.packets().unwrap().next(),
        Some(Err(ReplayError::Truncated { .. }))
    ));

    // Rewind metadata claiming zstd: framing is valid (compressedLen 3, rawLen
    // 3, three payload bytes, 2-byte seek), so the refusal must come from the
    // missing decoder and nothing earlier.
    let mut payload = Vec::new();
    payload.extend_from_slice(&varint(3)); // compressed length
    payload.extend_from_slice(&varint(3)); // raw length, carried for zstd
    payload.extend_from_slice(&[0x28, 0xb5, 0x2f]);
    let total = payload.len() + 2;
    payload.extend_from_slice(&(total as u16).to_be_bytes());
    let mut zip = ZipWriter::new();
    zip.add_best(
        "metadata.json",
        br#"{"mainCompression":"zstd","rewindProtocolVersion":0}"#,
    )
    .unwrap();
    zip.add_stored("packets.dat", &payload).unwrap();
    let path = dir.join("zstd.rewind");
    std::fs::write(&path, zip.finish()).unwrap();
    let replay = Replay::open(&path).unwrap();
    match replay.packets().unwrap().next() {
        Some(Err(ReplayError::CompressionUnavailable { algorithm, .. })) => {
            assert_eq!(algorithm, "zstd")
        }
        other => panic!("expected CompressionUnavailable, got {other:?}"),
    }
}

#[test]
fn rewind_stream_from_foreign_bytes_uses_the_two_byte_seek_record() {
    // Hand-built single record: one RawNetwork event, zlib, seek = total length.
    let raw = RawNetworkPacket::new(0x26, vec![0xaa, 0xbb]);
    let payload = rewind_event(1, &loader::encode_raw_network(&raw));
    let record = rewind_record(&payload, &Compression::Zlib, 1);
    let len = record.len();
    assert!(len < 65535);
    assert_eq!(u16::from_be_bytes([record[len - 2], record[len - 1]]), len as u16);

    let stream = stream::RewindRecords::new(
        record.clone(),
        Compression::Zlib,
        ojbs_replay::Limits::default(),
    );
    let records: Vec<_> = stream.collect::<Result<Vec<_>, _>>().unwrap();
    assert_eq!(records.len(), 1);
    assert_eq!(records[0].packet_id, 1);
    assert_eq!(records[0].len, len);
    assert!(records[0].seek_matches());
    assert_eq!(records[0].compression, Compression::Zlib);
    assert_eq!(records[0].raw_len, None);

    // Two records: the second one's trailer walks back to offset 0.
    let mut two = record.clone();
    two.extend_from_slice(&record);
    let second_start = len;
    assert_eq!(stream::record_start_before(&two, second_start).unwrap(), 0);
    let offsets = stream::record_offsets(&two, &Compression::Zlib, &ojbs_replay::Limits::default()).unwrap();
    assert_eq!(offsets, vec![0, second_start]);
}

// ---------------------------------------------------------------------------
// converting
// ---------------------------------------------------------------------------

#[test]
fn mcpr_to_rewind_to_mcpr_preserves_packets_and_times() {
    let dir = temp_dir("roundtrip");
    let _cleanup = Cleanup(dir.clone());
    let source = dir.join("source.mcpr");
    let middle = dir.join("middle.rewind");
    let back = dir.join("back.mcpr");
    std::fs::write(&source, build_mcpr()).unwrap();

    let forward = ojbs_replay::convert::convert(&source, &middle).unwrap();
    assert_eq!(forward.source_format, "upstream-mcpr");
    assert_eq!(forward.target_format, "lunar-rewind");
    assert_eq!(forward.packets_in, 4);
    assert_eq!(forward.packets_out, 7); // 4 records + tick markers at 0, 50 and 1500
    assert!(forward.skipped.is_empty());
    assert_eq!(forward.markers, 2);
    assert!(forward.thumbnail);
    assert!(forward.bytes_out > 0);

    let middle_replay = Replay::open(&middle).unwrap();
    assert_eq!(middle_replay.format, ReplayFormat::LunarRewind);
    let rw = middle_replay.rewind.as_ref().unwrap();
    assert_eq!(rw.duration, 1500);
    assert_eq!(rw.markers, vec![0, 1200]);
    assert_eq!(rw.minecraft_protocol_version, 47);

    let reverse = ojbs_replay::convert::convert(&middle, &back).unwrap();
    assert_eq!(reverse.source_format, "lunar-rewind");
    assert_eq!(reverse.target_format, "upstream-mcpr");
    assert_eq!(reverse.packets_out, 4);
    assert!(reverse.skipped.is_empty());

    let original: Vec<_> = Replay::open(&source)
        .unwrap()
        .packets()
        .unwrap()
        .collect::<Result<Vec<_>, _>>()
        .unwrap();
    let restored: Vec<_> = Replay::open(&back)
        .unwrap()
        .packets()
        .unwrap()
        .collect::<Result<Vec<_>, _>>()
        .unwrap();
    assert_eq!(original.len(), restored.len());
    for (before, after) in original.iter().zip(restored.iter()) {
        assert_eq!(before.time_ms, after.time_ms);
        assert_eq!(before.packet_id, after.packet_id);
        assert_eq!(before.body, after.body);
    }

    let up = Replay::open(&back).unwrap().upstream.unwrap();
    assert_eq!(up.file_format_version, 14);
    assert_eq!(up.duration, 1500);
    assert_eq!(up.mcversion, "1.8.9");
    assert_eq!(up.protocol, 47);
}

#[test]
fn rewind_to_mcpr_drops_lunar_events_and_counts_them() {
    let dir = temp_dir("drop");
    let _cleanup = Cleanup(dir.clone());
    let source = dir.join("source.rewind");
    let target = dir.join("out.mcpr");

    // Build a Rewind stream holding one RawNetwork at 40 ms and one Position
    // event (id 2) that upstream cannot carry.
    let raw = RawNetworkPacket::new(0x26, vec![7, 8, 9]);
    let mut packets = Vec::new();
    for payload in [
        tick_marker(40),
        rewind_event(1, &loader::encode_raw_network(&raw)),
        rewind_event(2, &[0x01, 0x02, 0x03, 0x04]),
        tick_marker(80),
        rewind_event(1, &loader::encode_raw_network(&RawNetworkPacket::new(0x2c, vec![1]))),
    ] {
        packets.extend_from_slice(&rewind_record(&payload, &Compression::Zlib, 1));
    }

    let mut zip = ZipWriter::new();
    zip.add_best(
        "metadata.json",
        br#"{"rewindProtocolVersion":0,"mainCompression":"zlib","snapshotsCompression":"zlib","duration":80,"timestamp":1700000000000,"minecraftVersion":"1.8.9","minecraftProtocolVersion":47,"playerName":"killywilly","markers":[],"snapshots":{}}"#,
    )
    .unwrap();
    zip.add_stored("packets.dat", &packets).unwrap();
    std::fs::write(&source, zip.finish()).unwrap();

    let report = ojbs_replay::convert::convert(&source, &target).unwrap();
    assert_eq!(report.target_format, "upstream-mcpr");
    assert_eq!(report.packets_in, 5);
    assert_eq!(report.packets_out, 2);
    assert_eq!(report.skipped.get("Position"), Some(&1));
    assert_eq!(report.skipped.len(), 1);

    let out = Replay::open(&target).unwrap();
    let packets: Vec<_> = out.packets().unwrap().collect::<Result<Vec<_>, _>>().unwrap();
    assert_eq!(packets.len(), 2);
    assert_eq!(packets[0].time_ms, Some(40));
    assert_eq!(packets[0].packet_id, 0x26);
    assert_eq!(packets[0].body, vec![7, 8, 9]);
    assert_eq!(packets[1].time_ms, Some(80));
    assert_eq!(packets[1].packet_id, 0x2c);
    assert_eq!(out.upstream.as_ref().unwrap().mcversion, "1.8.9");
    assert_eq!(out.upstream.as_ref().unwrap().duration, 80);
}

#[test]
fn rewind_to_rewind_carries_snapshots_packs_and_events() {
    let dir = temp_dir("rewind-copy");
    let _cleanup = Cleanup(dir.clone());
    let source = dir.join("source.rewind");
    let target = dir.join("copy.rewind");
    std::fs::write(&source, build_rewind()).unwrap();

    let report = ojbs_replay::convert::convert(&source, &target).unwrap();
    assert_eq!(report.target_format, "lunar-rewind");
    assert_eq!(report.snapshots, 1);
    assert_eq!(report.packs, 1);
    assert!(report.thumbnail == false);
    assert_eq!(report.packets_out, report.packets_in);

    let copy = Replay::open(&target).unwrap();
    assert_eq!(copy.format, ReplayFormat::LunarRewind);
    let packets: Vec<_> = copy.packets().unwrap().collect::<Result<Vec<_>, _>>().unwrap();
    assert_eq!(packets.len(), 4);
    assert_eq!(packets[1].event, Some("RawNetwork"));
    assert_eq!(packets[3].time_ms, Some(500));
    assert_eq!(copy.snapshots().unwrap().len(), 1);
    let packs = copy
        .container
        .read_prefixed(ojbs_replay::reader::REWIND_PACKS, &copy.limits)
        .unwrap();
    assert_eq!(packs.len(), 1);
    assert_eq!(packs[0].0, "packs/pack1.zip");
    assert_eq!(packs[0].1, vec![0x50, 0x4b, 0x03, 0x04, 0x00]);
}

#[test]
fn convert_accepts_an_extracted_directory_as_input() {
    let dir = temp_dir("dir-source");
    let _cleanup = Cleanup(dir.clone());
    let folder = dir.join("unpacked");
    std::fs::create_dir_all(&folder).unwrap();

    // Write the MCPR entries as loose files, skipping the zip layer entirely.
    let mut stream = Vec::new();
    stream.extend_from_slice(&mcpr_record(0, 0x26, &[1, 2, 3]));
    stream.extend_from_slice(&mcpr_record(25, 0x2c, &[9, 9]));
    std::fs::write(
        folder.join("metaData.json"),
        br#"{"fileFormat":"MCPR","fileFormatVersion":14,"duration":25}"#,
    )
    .unwrap();
    std::fs::write(folder.join("recording.tmcpr"), &stream).unwrap();

    let replay = Replay::open(&folder).unwrap();
    assert_eq!(replay.format, ReplayFormat::UpstreamMcpr);
    assert_eq!(replay.container_kind().as_str(), "directory");
    assert_eq!(replay.count_packets().unwrap(), 2);

    let target = dir.join("from-dir.rewind");
    let report = ojbs_replay::convert::convert(&folder, &target).unwrap();
    assert_eq!(report.source_format, "upstream-mcpr");
    assert_eq!(report.target_format, "lunar-rewind");
    assert_eq!(report.packets_out, 4); // 2 records + tick markers at 0 and 25

    let back: Vec<_> = Replay::open(&target)
        .unwrap()
        .packets()
        .unwrap()
        .collect::<Result<Vec<_>, _>>()
        .unwrap();
    assert_eq!(back.len(), 4);
    assert_eq!(back[1].event, Some("RawNetwork"));
    assert_eq!(back[3].time_ms, Some(25));
}

#[test]
fn convert_rejects_an_extensionless_target() {
    let dir = temp_dir("bad-target");
    let _cleanup = Cleanup(dir.clone());
    let source = dir.join("s.mcpr");
    std::fs::write(&source, build_mcpr()).unwrap();
    assert!(matches!(
        ojbs_replay::convert::convert(&source, dir.join("out.zip")),
        Err(ReplayError::Format(_))
    ));
}

// ---------------------------------------------------------------------------
// CLI
// ---------------------------------------------------------------------------

fn args(values: &[&str]) -> Vec<String> {
    values.iter().map(|value| value.to_string()).collect()
}

#[test]
fn cli_info_json_and_text() {
    let dir = temp_dir("cli-info");
    let _cleanup = Cleanup(dir.clone());
    let path = dir.join("sample.mcpr");
    std::fs::write(&path, build_mcpr()).unwrap();
    let path_str = path.to_str().unwrap();

    let output = cli::execute(&args(&["info", path_str, "--json"])).unwrap();
    assert!(output.json_selected);
    let value: serde_json::Value = serde_json::from_str(&output.rendered()).unwrap();
    assert_eq!(value["format"], "upstream-mcpr");
    assert_eq!(value["container"], "zip");
    assert_eq!(value["packetCount"], 4);
    assert_eq!(value["durationMs"], 1500);
    assert_eq!(value["markerCount"], 2);
    assert_eq!(value["snapshotCount"], 0);
    assert_eq!(value["thumbnail"], true);
    assert_eq!(value["modCount"], 1);
    assert_eq!(value["upstream"]["fileFormat"], "MCPR");
    assert_eq!(value["upstream"]["fileFormatVersion"], 14);
    assert_eq!(value["upstream"]["mcversion"], "1.8.9");
    assert_eq!(value["upstream"]["protocol"], 47);
    assert_eq!(value["upstream"]["someFutureField"]["a"], 1);
    assert!(value.get("rewind").is_none());

    let text = cli::execute(&args(&["info", path_str])).unwrap();
    assert!(!text.json_selected);
    assert!(text.text.contains("format:     upstream-mcpr"));
    assert!(text.text.contains("records:    4"));
    assert!(text.text.contains("00:00:01.500"));
    assert!(text.text.contains("mc.example.net"));
}

#[test]
fn cli_dump_packets_and_snapshots_json() {
    let dir = temp_dir("cli-dump");
    let _cleanup = Cleanup(dir.clone());
    let rewind = dir.join("sample.rewind");
    std::fs::write(&rewind, build_rewind()).unwrap();
    let rewind_str = rewind.to_str().unwrap();

    let output = cli::execute(&args(&["dump", rewind_str, "--packets", "--json"])).unwrap();
    let value: serde_json::Value = serde_json::from_str(&output.rendered()).unwrap();
    assert_eq!(value["format"], "lunar-rewind");
    assert_eq!(value["packetCount"], 4);
    assert_eq!(value["truncated"], false);
    let packets = value["packets"].as_array().unwrap();
    assert_eq!(packets.len(), 4);
    assert_eq!(packets[1]["event"], "RawNetwork");
    assert_eq!(packets[1]["packetId"], 1);
    assert_eq!(packets[1]["timeMs"], 0);
    assert_eq!(packets[3]["timeMs"], 500);
    assert!(packets[1]["bytes"].as_u64().unwrap() > 0);

    // --limit truncates the printed rows but the total still counts every record.
    let limited = cli::execute(&args(&["dump", rewind_str, "--packets", "--limit", "2", "--json"]))
        .unwrap();
    let value: serde_json::Value = serde_json::from_str(&limited.rendered()).unwrap();
    assert_eq!(value["packets"].as_array().unwrap().len(), 2);
    assert_eq!(value["packetCount"], 4);
    assert_eq!(value["truncated"], true);

    let text = cli::execute(&args(&["dump", rewind_str, "--packets", "--limit", "2"])).unwrap();
    assert!(text.text.contains("showing 2 of 4 record(s)"));

    let snapshots = cli::execute(&args(&["dump", rewind_str, "--snapshots", "--json"])).unwrap();
    let value: serde_json::Value = serde_json::from_str(&snapshots.rendered()).unwrap();
    assert!(value.get("packets").is_none());
    let rows = value["snapshots"].as_array().unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0]["id"], "0");
    assert_eq!(rows[0]["packets"], 2);
    assert_eq!(rows[0]["entry"], "snapshots/0/packets.dat");

    // Snapshot-only text output names the entry.
    let snapshots_text = cli::execute(&args(&["dump", rewind_str, "--snapshots"])).unwrap();
    assert!(snapshots_text.text.contains("snapshots: 1"));
    assert!(snapshots_text.text.contains("snapshots/0/packets.dat"));
}

#[test]
fn cli_convert_json_reports_what_it_did() {
    let dir = temp_dir("cli-convert");
    let _cleanup = Cleanup(dir.clone());
    let source = dir.join("a.mcpr");
    let target = dir.join("a.rewind");
    std::fs::write(&source, build_mcpr()).unwrap();

    let output = cli::execute(&args(&[
        "convert",
        source.to_str().unwrap(),
        target.to_str().unwrap(),
        "--json",
    ]))
    .unwrap();
    let value: serde_json::Value = serde_json::from_str(&output.rendered()).unwrap();
    assert_eq!(value["sourceFormat"], "upstream-mcpr");
    assert_eq!(value["targetFormat"], "lunar-rewind");
    assert_eq!(value["packetsIn"], 4);
    assert_eq!(value["packetsOut"], 7);
    assert_eq!(value["markers"], 2);
    assert_eq!(value["thumbnail"], true);
    assert_eq!(value["bytesOut"].as_u64().unwrap(), std::fs::metadata(&target).unwrap().len());
    assert!(value["skipped"].as_object().unwrap().is_empty());
    assert!(target.exists());

    // The written file reads back through the CLI as a Rewind container.
    let info = cli::execute(&args(&["info", target.to_str().unwrap(), "--json"])).unwrap();
    let value: serde_json::Value = serde_json::from_str(&info.rendered()).unwrap();
    assert_eq!(value["format"], "lunar-rewind");
    assert_eq!(value["packetCount"], 7);
    assert_eq!(value["rewind"]["minecraftVersion"], "1.8.9");
    assert_eq!(value["mainCompression"], "zlib");

    // Text output for convert names both sides and the byte count.
    let back = dir.join("b.mcpr");
    let text = cli::execute(&args(&[
        "convert",
        target.to_str().unwrap(),
        back.to_str().unwrap(),
    ]))
    .unwrap();
    assert!(text.text.contains("lunar-rewind"));
    assert!(text.text.contains("upstream-mcpr"));
    assert!(text.text.contains("wrote"));
}

#[test]
fn cli_reports_errors_instead_of_panicking() {
    let dir = temp_dir("cli-errors");
    let _cleanup = Cleanup(dir.clone());
    let missing = dir.join("nope.mcpr");
    assert!(cli::execute(&args(&["info", missing.to_str().unwrap()])).is_err());
    assert!(cli::execute(&args(&["dump", missing.to_str().unwrap()])).is_err());
    assert!(cli::execute(&args(&["convert", missing.to_str().unwrap(), "x.rewind"])).is_err());
    assert!(cli::execute(&args(&["info"])).is_err());
    assert!(cli::execute(&args(&["info", "a", "--bogus"])).is_err());
}

/// The metadata structs dropped nothing on a write/read cycle of the unknown
/// upstream field.
#[test]
fn unknown_metadata_fields_survive_a_conversion() {
    let dir = temp_dir("extra");
    let _cleanup = Cleanup(dir.clone());
    let source = Path::new(&dir).join("s.mcpr");
    let target = dir.join("t.mcpr");
    std::fs::write(&source, build_mcpr()).unwrap();
    ojbs_replay::convert::convert(&source, &target).unwrap();

    let replay = Replay::open(&target).unwrap();
    let meta = replay.upstream.as_ref().unwrap();
    assert_eq!(meta.extra.get("someFutureField").and_then(|v| v["a"].as_i64()), Some(1));
    let mut expected = BTreeMap::new();
    expected.insert("replaymod".to_string(), "2.6.19".to_string());
    assert_eq!(replay.mods, expected);
}

/// Snapshot streams and pack entries do not exist upstream, so a Rewind source
/// converted to `.mcpr` reports zero of each.
#[test]
fn upstream_has_no_snapshots_or_packs() {
    let dir = temp_dir("nosnap");
    let _cleanup = Cleanup(dir.clone());
    let source = dir.join("s.rewind");
    let target = dir.join("t.mcpr");
    std::fs::write(&source, build_rewind()).unwrap();
    let report = ojbs_replay::convert::convert(&source, &target).unwrap();
    assert_eq!(report.snapshots, 0);
    assert_eq!(report.packs, 0);
    let replay = Replay::open(&target).unwrap();
    assert!(replay.snapshots().unwrap().is_empty());
}
