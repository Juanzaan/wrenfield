//! End-to-end world analysis: a synthetic replay written through the writer,
//! then stepped through the world tracker.

use std::path::{Path, PathBuf};

use ojbs_proto::play::{ChunkData, ClientboundPacket, JoinGame, SpawnMob};
use ojbs_proto::world::WorldConfig;
use ojbs_replay::loader::{
    encode_raw_network, RawNetworkPacket, DIRECTION_CLIENTBOUND, DIRECTION_SERVERBOUND, STATE_PLAY,
};
use ojbs_replay::stream::StreamRecord;
use ojbs_replay::world::ReplayWorld;
use ojbs_replay::writer::{self, ReplayDocument};
use ojbs_replay::{cli, Replay, ReplayFormat};

fn temp_dir(name: &str) -> PathBuf {
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "ojbs-replay-world-{name}-{}-{nonce}",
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

/// One clientbound play packet in the container's own record shape.
fn push(doc: &mut ReplayDocument, time: i64, packet: &ClientboundPacket) {
    let payload = packet.encode().unwrap();
    match doc.format {
        ReplayFormat::LunarRewind => {
            let body = encode_raw_network(&RawNetworkPacket {
                packet_id: packet.id(),
                data: payload,
                direction: DIRECTION_CLIENTBOUND,
                state: STATE_PLAY,
            });
            doc.packets
                .push(StreamRecord::new(time, ojbs_replay::registry::RAW_NETWORK, body));
        }
        ReplayFormat::UpstreamMcpr => {
            doc.packets
                .push(StreamRecord::new(time, packet.id(), payload));
        }
    }
}

/// A raw Rewind record with an explicit envelope, for malformed tests.
fn push_raw(doc: &mut ReplayDocument, time: i64, id: i32, data: &[u8], direction: i32, state: i32) {
    let body = encode_raw_network(&RawNetworkPacket {
        packet_id: id,
        data: data.to_vec(),
        direction,
        state,
    });
    doc.packets
        .push(StreamRecord::new(time, ojbs_replay::registry::RAW_NETWORK, body));
}

fn chunk(x: i32, z: i32) -> ClientboundPacket {
    // Mask 0, ground-up: the payload is the 256 biome bytes.
    ClientboundPacket::ChunkData(ChunkData {
        x,
        z,
        ground_up: true,
        primary_bit_mask: 0,
        data: vec![1u8; 256],
    })
}

/// The scripted recording: join, position, chunk, spawn, scoreboard, team,
/// second chunk, move.
fn synthetic(dir: &Path, format: ReplayFormat, name: &str) -> PathBuf {
    let mut doc = ReplayDocument::new(format);
    doc.rewind.duration = 400;
    doc.upstream.duration = 400;

    let script: Vec<(i64, ClientboundPacket)> = vec![
        (
            0,
            ClientboundPacket::JoinGame(JoinGame {
                entity_id: 1,
                gamemode: 0,
                dimension: 0,
                difficulty: 2,
                max_players: 20,
                level_type: "default".into(),
                reduced_debug_info: false,
            }),
        ),
        (
            0,
            ClientboundPacket::PlayerPositionLook {
                x: 10.0,
                y: 64.0,
                z: -10.0,
                yaw: 90.0,
                pitch: 0.0,
                flags: 0,
            },
        ),
        (50, chunk(0, 0)),
        (
            100,
            ClientboundPacket::SpawnMob(SpawnMob {
                entity_id: 42,
                kind: 54,
                position: [12.0, 64.0, -10.0],
                yaw: 0,
                pitch: 0,
                head_pitch: 0,
                velocity: [0; 3],
                metadata: Vec::new(),
            }),
        ),
        (
            150,
            ClientboundPacket::ScoreboardObjective {
                name: "side".into(),
                display_name: "Sidebar".into(),
                action: 0,
                render_type: "integer".into(),
            },
        ),
        (
            150,
            ClientboundPacket::UpdateScore {
                player_name: "alice".into(),
                action: 0,
                objective_name: "side".into(),
                value: 5,
            },
        ),
        (
            150,
            ClientboundPacket::DisplayScoreboard {
                position: 1,
                objective_name: "side".into(),
            },
        ),
        (
            200,
            ClientboundPacket::Teams {
                name: "red".into(),
                mode: 0,
                display_name: "Red".into(),
                prefix: "\u{a7}c".into(),
                suffix: String::new(),
                friendly_fire: 3,
                name_tag_visibility: "always".into(),
                color: 12,
                players: vec!["alice".into()],
            },
        ),
        (200, chunk(1, 0)),
        (
            250,
            ClientboundPacket::PlayerPositionLook {
                x: 20.0,
                y: 65.0,
                z: -20.0,
                yaw: 0.0,
                pitch: 0.0,
                flags: 0,
            },
        ),
    ];
    for (time, packet) in &script {
        push(&mut doc, *time, packet);
    }

    let path = dir.join(name);
    writer::write(&doc, &path).unwrap();
    path
}

#[test]
fn snapshots_follow_join_chunk_spawn_position_and_scoreboard() {
    for (format, name) in [
        (ReplayFormat::LunarRewind, "world.rewind"),
        (ReplayFormat::UpstreamMcpr, "world.mcpr"),
    ] {
        let dir = temp_dir("script");
        let _cleanup = Cleanup(dir.clone());
        let path = synthetic(&dir, format, name);
        let replay = Replay::open(&path).unwrap();
        let mut world = ReplayWorld::from_replay(&replay);
        assert_eq!(world.stream_error(), None, "{format:?}");
        // The writer stamps a TickMarker per distinct time beside the ten
        // packets, so the stream carries more records than the script.
        assert!(world.packet_count() >= 10);

        // Join plus position land at t=0.
        let at0 = world.step_to(0);
        assert_eq!(at0.time_ms, 0);
        assert_eq!((at0.player.x, at0.player.y, at0.player.z), (10.0, 64.0, -10.0));
        assert_eq!(at0.chunks, 0);
        assert_eq!(at0.entity_count, 0);

        // The chunk arrives at 50.
        let at50 = world.step_to(50);
        assert_eq!(at50.chunks, 1);
        assert_eq!(at50.entity_count, 0);

        // The mob spawns at 100; it is 2 blocks away on x.
        let at120 = world.step_to(120);
        assert_eq!(at120.entity_count, 1);
        assert_eq!(at120.nearest.len(), 1);
        assert_eq!(at120.nearest[0].entity_id, 42);
        assert_eq!(at120.nearest[0].kind, "mob");
        assert!((at120.nearest[0].distance - 2.0).abs() < 1e-9);

        // Scoreboard and team at 200, second chunk loaded.
        let at200 = world.step_to(200);
        assert_eq!(at200.chunks, 2);
        let sidebar = at200.scoreboard.sidebar.as_ref().expect("sidebar set");
        assert_eq!(sidebar.objective, "side");
        assert_eq!(sidebar.title, "Sidebar");
        assert_eq!(sidebar.rows[0].entry, "alice");
        assert_eq!(sidebar.rows[0].value, 5);
        assert_eq!(at200.teams.len(), 1);
        assert_eq!(at200.teams[0].name, "red");
        assert_eq!(at200.teams[0].members, vec!["alice"]);

        // The move at 250 is absolute (flags 0).
        let at250 = world.step_to(250);
        assert_eq!((at250.player.x, at250.player.y, at250.player.z), (20.0, 65.0, -20.0));
        assert!(!at250.summary.is_empty());

        // Asking for an earlier time rebuilds instead of lying.
        let back = world.step_to(50);
        assert_eq!(back.time_ms, 50);
        assert_eq!(back.chunks, 1);
        assert_eq!(back.entity_count, 0);
        assert_eq!(back.scoreboard.objectives.len(), 0);
        assert!(back.applied < at250.applied);
    }
}

#[test]
fn malformed_and_wrong_direction_packets_are_counted_not_fatal() {
    let dir = temp_dir("malformed");
    let _cleanup = Cleanup(dir.clone());
    let mut doc = ReplayDocument::new(ReplayFormat::LunarRewind);
    doc.rewind.duration = 300;
    push(
        &mut doc,
        0,
        &ClientboundPacket::PlayerPositionLook {
            x: 1.0,
            y: 2.0,
            z: 3.0,
            yaw: 0.0,
            pitch: 0.0,
            flags: 0,
        },
    );
    // An undecodable RawNetwork body.
    push_raw(&mut doc, 75, 0x01, &[0xff], DIRECTION_CLIENTBOUND, STATE_PLAY);
    // A known id with a short payload.
    push_raw(&mut doc, 75, 0x08, &[], DIRECTION_CLIENTBOUND, STATE_PLAY);
    // Serverbound traffic is not the client's world.
    push_raw(&mut doc, 75, 0x01, b"hello", DIRECTION_SERVERBOUND, STATE_PLAY);
    // A non-play state is counted separately.
    push_raw(&mut doc, 75, 0x01, b"login", DIRECTION_CLIENTBOUND, 2);
    // A valid packet after the garbage still lands.
    push(
        &mut doc,
        100,
        &ClientboundPacket::PlayerPositionLook {
            x: 7.0,
            y: 8.0,
            z: 9.0,
            yaw: 0.0,
            pitch: 0.0,
            flags: 0,
        },
    );
    let path = dir.join("malformed.rewind");
    writer::write(&doc, &path).unwrap();

    let replay = Replay::open(&path).unwrap();
    let mut world = ReplayWorld::from_replay(&replay);
    let at90 = world.step_to(90);
    assert_eq!(at90.skipped, 2, "undecodable + short payload");
    assert_eq!(at90.serverbound, 1);
    assert_eq!(at90.non_play, 1);
    assert_eq!(at90.player.x, 1.0);
    assert!(world.last_skip().is_some());

    let at120 = world.step_to(120);
    assert_eq!(at120.player.x, 7.0);
    assert_eq!(at120.skipped, 2);
}

#[test]
fn tracker_caps_bound_the_state() {
    let dir = temp_dir("bounded");
    let _cleanup = Cleanup(dir.clone());
    let mut doc = ReplayDocument::new(ReplayFormat::LunarRewind);
    doc.rewind.duration = 100;
    for index in 0..10 {
        push(
            &mut doc,
            i64::from(index),
            &ClientboundPacket::SpawnMob(SpawnMob {
                entity_id: index,
                kind: 54,
                position: [f64::from(index), 64.0, 0.0],
                yaw: 0,
                pitch: 0,
                head_pitch: 0,
                velocity: [0; 3],
                metadata: Vec::new(),
            }),
        );
    }
    let path = dir.join("bounded.rewind");
    writer::write(&doc, &path).unwrap();

    let replay = Replay::open(&path).unwrap();
    let config = WorldConfig {
        max_entities: 4,
        ..WorldConfig::default()
    };
    let mut world = ReplayWorld::from_replay_with(&replay, config);
    let snapshot = world.step_to(100);
    assert_eq!(snapshot.entity_count, 4, "cap holds");
    assert_eq!(snapshot.applied, 4);
    assert_eq!(snapshot.skipped, 6);
    assert_eq!(snapshot.nearest.len(), 4);
}

#[test]
fn analyze_cli_prints_requested_times_and_json() {
    let dir = temp_dir("cli");
    let _cleanup = Cleanup(dir.clone());
    let path = synthetic(&dir, ReplayFormat::LunarRewind, "cli.rewind");
    let path_str = path.to_str().unwrap();

    let output = cli::execute(&args(&[
        "analyze", path_str, "--at", "0", "--at=120", "--json",
    ]))
    .unwrap();
    let value: serde_json::Value = serde_json::from_str(&output.rendered()).unwrap();
    let points = value["points"].as_array().unwrap();
    assert_eq!(points.len(), 2);
    assert_eq!(points[0]["timeMs"], 0);
    assert_eq!(points[1]["timeMs"], 120);
    assert_eq!(points[1]["entityCount"], 1);
    assert!(value["packets"].as_u64().unwrap() >= 10);
    assert_eq!(value["truncated"], false);

    let text = cli::execute(&args(&["analyze", path_str, "--at", "200"])).unwrap();
    assert!(text.text.contains("--- t=200 ms ---"));
    assert!(text.text.contains("sidebar:   side \"Sidebar\" (1 row(s))"));
    assert!(text.text.contains("team:      red \"Red\""));

    // No keyframes and no --at: the final world is the one point.
    let default = cli::execute(&args(&["analyze", path_str, "--json"])).unwrap();
    let value: serde_json::Value = serde_json::from_str(&default.rendered()).unwrap();
    let points = value["points"].as_array().unwrap();
    assert_eq!(points.len(), 1);
    assert_eq!(points[0]["timeMs"], 400);
    assert_eq!(points[0]["player"]["x"], 20.0);

    assert!(cli::execute(&args(&["analyze"])).is_err());
    assert!(cli::execute(&args(&["analyze", path_str, "--at"])).is_err());
}
