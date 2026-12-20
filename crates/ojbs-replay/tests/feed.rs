//! End-to-end feed tests: a real `.rewind` written through the writer, then
//! played into a recording target and into the 1.8.9 mock server.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use ojbs_proto::play::ServerboundPacket;
use ojbs_proto::{Direction, MockConfig, State};
use ojbs_replay::feed::{
    self, FeedConfig, DirectionFilter, RecordingPacer, RecordingTarget,
};
use ojbs_replay::loader::{encode_raw_network, RawNetworkPacket, DIRECTION_CLIENTBOUND, DIRECTION_SERVERBOUND, STATE_PLAY};
use ojbs_replay::stream::StreamRecord;
use ojbs_replay::writer::{self, ReplayDocument};
use ojbs_replay::{cli, ReplayFormat};

fn temp_dir(name: &str) -> PathBuf {
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "ojbs-replay-feed-{name}-{}-{nonce}",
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

fn raw(id: i32, payload: &[u8], direction: i32) -> Vec<u8> {
    encode_raw_network(&RawNetworkPacket {
        packet_id: id,
        data: payload.to_vec(),
        direction,
        state: STATE_PLAY,
    })
}

/// A replay with one clientbound and two serverbound Minecraft packets.
fn build_replay(dir: &std::path::Path) -> PathBuf {
    let mut doc = ReplayDocument::new(ReplayFormat::LunarRewind);
    doc.rewind.duration = 200;
    for (time, body) in [
        (0i64, raw(0x02, b"{\"text\":\"hi\"}", DIRECTION_CLIENTBOUND)),
        (50, raw(0x01, b"hello", DIRECTION_SERVERBOUND)),
        (100, raw(0x04, &[0u8; 25], DIRECTION_SERVERBOUND)),
    ] {
        doc.packets.push(StreamRecord::new(
            time,
            ojbs_replay::registry::RAW_NETWORK,
            body,
        ));
    }
    let path = dir.join("feed.rewind");
    writer::write(&doc, &path).unwrap();
    path
}

/// A replay of real serverbound play packets the mock server understands.
fn build_live_replay(dir: &std::path::Path) -> PathBuf {
    let mut doc = ReplayDocument::new(ReplayFormat::LunarRewind);
    doc.rewind.duration = 60;
    let packets = [
        ServerboundPacket::Chat {
            message: "bench".into(),
        },
        ServerboundPacket::PluginMessage {
            channel: "REGISTER".into(),
            data: b"lunarclient:pm\0".to_vec(),
        },
        ServerboundPacket::PlayerPosition {
            x: 1.5,
            y: 4.0,
            z: -1.5,
            on_ground: true,
        },
    ];
    for (index, packet) in packets.iter().enumerate() {
        let body = raw(
            packet.id(),
            &packet.encode().unwrap(),
            DIRECTION_SERVERBOUND,
        );
        doc.packets.push(StreamRecord::new(
            (index as i64) * 10,
            ojbs_replay::registry::RAW_NETWORK,
            body,
        ));
    }
    let path = dir.join("live.rewind");
    writer::write(&doc, &path).unwrap();
    path
}

#[test]
fn feed_replays_packets_into_a_recording_target_with_pacing() {
    let dir = temp_dir("record");
    let _cleanup = Cleanup(dir.clone());
    let path = build_replay(&dir);
    let replay = ojbs_replay::Replay::open(&path).unwrap();

    let mut target = RecordingTarget::new();
    let mut pacer = RecordingPacer::new();
    let report = feed::feed_replay(
        &replay,
        &mut target,
        &mut pacer,
        &FeedConfig::new(1.0),
    )
    .unwrap();

    assert_eq!(report.packets, 3);
    assert_eq!(report.delivered, 3);
    assert_eq!(report.dropped, 0);
    assert!(report.complete());
    assert_eq!(target.ids(), vec![0x02, 0x01, 0x04]);
    assert_eq!(target.packets()[0].direction, Direction::Clientbound);
    assert_eq!(target.packets()[1].direction, Direction::Serverbound);
    assert_eq!(target.packets()[1].state, State::Play);
    assert_eq!(target.packets()[1].body, b"hello");
    // The first record needs one step (to 1 ms), then 49 and 50 at 1x.
    assert_eq!(pacer.waits(), &[1, 49, 50]);
    assert_eq!(report.wall_ms, 100);
}

#[test]
fn feed_cli_prints_the_paced_stream_and_reports_json() {
    let dir = temp_dir("cli");
    let _cleanup = Cleanup(dir.clone());
    let path = build_replay(&dir);
    let path_str = path.to_str().unwrap();

    let output = cli::execute(&args(&[
        "feed",
        path_str,
        "--speed",
        "4",
        "--direction",
        "serverbound",
        "--json",
    ]))
    .unwrap();
    let value: serde_json::Value = serde_json::from_str(&output.rendered()).unwrap();
    assert_eq!(value["speed"], 4.0);
    assert_eq!(value["direction"], "serverbound");
    assert_eq!(value["pacing"], true);
    assert_eq!(value["packets"], 3);
    assert_eq!(value["delivered"], 2);
    assert_eq!(value["dropped"], 1);
    assert_eq!(value["held"], serde_json::Value::Null);
    assert_eq!(value["lines"].as_array().unwrap().len(), 2);
    // The first record forces a 1 ms step (4 ms of media at 4x), then the
    // remaining 46 and 48 ms each round up to 12 ms of wall.
    assert_eq!(value["wallMs"], 1 + 12 + 12);

    let text = cli::execute(&args(&["feed", path_str, "--speed", "4"])).unwrap();
    assert!(text.text.contains("pacing:    real-time at 4x (all)"));
    assert!(text.text.contains("packets:   3 sent, 0 dropped"));
    assert!(text.text.contains("serverbound  play"));
    assert!(text.text.contains("0x01"));
}

#[test]
fn feed_injects_into_the_mock_server() {
    let dir = temp_dir("mock");
    let _cleanup = Cleanup(dir.clone());
    let path = build_live_replay(&dir);
    let path_str = path.to_str().unwrap();

    let mut config = MockConfig::default();
    config.port = 0;
    config.keep_alive = false;
    config.script_delay = Duration::from_millis(1);
    let mock = ojbs_proto::spawn_mock(config).unwrap();
    let addr = format!("127.0.0.1:{}", mock.port());

    let output = cli::execute(&args(&[
        "feed",
        path_str,
        "--to",
        &addr,
        "--speed",
        "4",
        "--json",
    ]))
    .unwrap();
    let value: serde_json::Value = serde_json::from_str(&output.rendered()).unwrap();
    assert_eq!(value["target"], addr);
    assert_eq!(value["direction"], "serverbound");
    assert_eq!(value["delivered"], 3);

    // The mock server handles the injected packets on its reader thread.
    let deadline = Instant::now() + Duration::from_secs(5);
    let stats = loop {
        let stats = mock.stats();
        if (stats.chat_received >= 1
            && stats.plugin_messages_received >= 1
            && stats.positions_received >= 1)
            || Instant::now() > deadline
        {
            break stats;
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    assert_eq!(stats.chat_received, 1, "chat reached the server: {stats:?}");
    assert_eq!(stats.plugin_messages_received, 1);
    assert_eq!(stats.positions_received, 1);
    assert_eq!(stats.malformed_received, 0);
}

#[test]
fn feed_direction_filter_is_parsed_and_bounded() {
    assert_eq!(DirectionFilter::parse("all").unwrap(), DirectionFilter::ALL);
    assert!(DirectionFilter::parse("sideways").is_err());
}
