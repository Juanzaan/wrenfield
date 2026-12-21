//! End-to-end snapshot tests: a world snapshot written into a Rewind keyframe
//! stream, restored by a seek, mapped from `.mcpr` keyframe markers, listed by
//! the CLI, and refused when malformed.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use ojbs_replay::cli;
use ojbs_replay::metadata::Marker;
use ojbs_replay::playback::{snapshots_from_replay, PlaybackState};
use ojbs_replay::snapshot::{
    SnapshotCatalog, SnapshotReader, SnapshotWriter, WorldSnapshot, WORLD_SNAPSHOT_ID,
};
use ojbs_replay::stream::StreamRecord;
use ojbs_replay::writer::{self, ReplayDocument};
use ojbs_replay::{Limits, Replay, ReplayError, ReplayFormat, ReplaySession};

fn temp_dir(name: &str) -> PathBuf {
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "ojbs-replay-snap-{name}-{}-{nonce}",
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

/// A world with one player, one mob, chunks and a scoreboard.
fn world_at(time_ms: i64, x: f64) -> WorldSnapshot {
    let mut world = WorldSnapshot::at(time_ms);
    world.player = Some(ojbs_replay::PlayerSnapshot {
        entity_id: 7,
        uuid: None,
        name: Some("killywilly".into()),
        x,
        y: 64.0,
        z: -3.5,
        yaw: 90.0,
        pitch: 0.0,
        on_ground: true,
        health: 20.0,
        dimension: Some(0),
        gamemode: Some(0),
    });
    world.entities = vec![ojbs_replay::EntitySnapshot {
        entity_id: 21,
        kind: "zombie".into(),
        uuid: None,
        x: x + 1.0,
        y: 64.0,
        z: -3.0,
        yaw: 0.0,
        pitch: 0.0,
    }];
    world.chunks = ojbs_replay::ChunksSummary {
        count: 49,
        bounds: Some(ojbs_replay::ChunkBounds {
            min_x: -3,
            min_z: -3,
            max_x: 3,
            max_z: 3,
        }),
    };
    world.scoreboard = ojbs_replay::ScoreboardSnapshot {
        objectives: vec![ojbs_replay::ScoreboardObjective {
            name: "health".into(),
            display_name: "Health".into(),
            criterion: Some("health".into()),
        }],
        scores: vec![ojbs_replay::ScoreSnapshot {
            objective: "health".into(),
            entry: "killywilly".into(),
            value: 20,
        }],
        teams: Vec::new(),
        displayed: Some("health".into()),
    };
    world
}

/// A 400 ms Rewind recording with keyframes at 0 and 100 ms.
fn build_rewind(dir: &Path) -> PathBuf {
    let mut doc = ReplayDocument::new(ReplayFormat::LunarRewind);
    doc.rewind.duration = 400;
    for (time, body) in [(0i64, 1u8), (100, 2), (200, 3), (350, 4)] {
        doc.packets.push(StreamRecord::new(time, 1, vec![body]));
    }
    let snapshots = SnapshotWriter::binary();
    doc.snapshots.push((
        "0".to_owned(),
        snapshots.snapshot_stream(&world_at(0, 1.0)).unwrap(),
    ));
    doc.snapshots.push((
        "100".to_owned(),
        snapshots.snapshot_stream(&world_at(100, 50.0)).unwrap(),
    ));
    let path = dir.join("world.rewind");
    writer::write(&doc, &path).unwrap();
    path
}

/// An upstream `.mcpr` with keyframe markers and one plain cut marker.
fn build_mcpr(dir: &Path) -> PathBuf {
    let mut doc = ReplayDocument::new(ReplayFormat::UpstreamMcpr);
    doc.packets.push(StreamRecord::new(0, 0x26, vec![1, 2]));
    doc.packets.push(StreamRecord::new(200, 0x26, vec![3]));
    let marker = |time: i64, name: &str| Marker {
        time,
        name: name.to_owned(),
        extra: BTreeMap::new(),
    };
    doc.markers = vec![
        marker(0, "KEYFRAME"),
        marker(50, "CUT"),
        marker(200, "KEYFRAME"),
    ];
    let path = dir.join("keyframes.mcpr");
    writer::write(&doc, &path).unwrap();
    path
}

#[test]
fn world_snapshot_round_trips_through_a_rewind_snapshot_stream() {
    let dir = temp_dir("roundtrip");
    let _cleanup = Cleanup(dir.clone());
    let path = build_rewind(&dir);
    let expected = world_at(100, 50.0);

    let replay = Replay::open(&path).unwrap();
    let (bytes, packets) = replay.snapshot_stream("100").unwrap().unwrap();
    assert!(bytes > 0);
    let scan = SnapshotReader::new(Limits::default()).scan(packets).unwrap();
    assert_eq!(scan.blocks, 1);
    assert_eq!(scan.time_mismatches, 0);
    let block = scan.snapshot.unwrap();
    assert_eq!(block.snapshot, expected);
    assert_eq!(block.time_ms, 100);
    assert_eq!(block.encoding.as_str(), "binary");

    // The same block alone decodes to the same world.
    let encoded = SnapshotWriter::binary().encode(&expected).unwrap();
    assert_eq!(SnapshotReader::new(Limits::default()).decode(&encoded).unwrap(), expected);

    // A missing snapshot stream is `None`, not an error, and the strict accessor
    // still fails.
    assert!(replay.snapshot_stream("nope").unwrap().is_none());
    assert!(replay.snapshot_packets("nope").is_err());
}

#[test]
fn seek_restores_the_selected_snapshot_into_the_session() {
    let dir = temp_dir("seek");
    let _cleanup = Cleanup(dir.clone());
    let path = build_rewind(&dir);
    let replay = Replay::open(&path).unwrap();
    let mut session = ReplaySession::from_replay(&replay).unwrap();

    assert!(session.world().is_none());
    assert_eq!(session.blocks().len(), 2);

    // Between the two keyframes: the first one is restored.
    let report = session.seek(50);
    assert!(report.restored);
    assert_eq!(report.selection.as_ref().unwrap().id, "0");
    assert_eq!(report.selection.as_ref().unwrap().gap_ms, 50);
    assert_eq!(report.world_time_ms, Some(0));
    assert_eq!(report.world_entities, 1);
    let world = session.world().unwrap();
    assert_eq!(world.player.as_ref().unwrap().x, 1.0);
    assert_eq!(world.time_ms, 0);
    assert_eq!(session.playback().position_ms(), 50);

    // Past the second keyframe: the newer one.
    let report = session.seek(150);
    assert!(report.restored);
    assert_eq!(report.selection.as_ref().unwrap().id, "100");
    assert_eq!(session.world().unwrap().player.as_ref().unwrap().x, 50.0);

    // Backwards restores the older state, not the stale one.
    session.seek(0);
    assert_eq!(session.world().unwrap().player.as_ref().unwrap().x, 1.0);

    // Seeking to the end keeps the newest keyframe and reports the gap.
    let report = session.seek(400);
    assert_eq!(report.selection.as_ref().unwrap().id, "100");
    assert_eq!(report.selection.as_ref().unwrap().gap_ms, 300);

    // A direct restore does not move the playhead.
    let position = session.playback().position_ms();
    assert!(session.restore("0").is_some());
    assert_eq!(session.playback().position_ms(), position);
    assert_eq!(session.world().unwrap().player.as_ref().unwrap().x, 1.0);
    assert!(session.restore("nope").is_none());
    assert_eq!(session.restores(), 5);
}

#[test]
fn mcpr_keyframe_markers_map_to_snapshot_points() {
    let dir = temp_dir("mcpr");
    let _cleanup = Cleanup(dir.clone());
    let path = build_mcpr(&dir);
    let replay = Replay::open(&path).unwrap();
    assert_eq!(replay.format, ReplayFormat::UpstreamMcpr);

    let points = snapshots_from_replay(&replay);
    assert_eq!(points.len(), 2, "KEYFRAME markers only, the CUT is not one");
    assert_eq!(points[0].time_ms, 0);
    assert_eq!(points[1].time_ms, 200);
    assert_eq!(points[0].id, "0");

    let mut state = PlaybackState::from_replay(&replay).unwrap();
    assert_eq!(state.seek(100).unwrap().id, "0");
    assert_eq!(state.seek(250).unwrap().id, "200");
    assert_eq!(state.snapshots().len(), 2);

    // An .mcpr has no embedded world state: the point exists, the restore does
    // not, and the session says so instead of inventing a world.
    let mut session = ReplaySession::from_replay(&replay).unwrap();
    assert!(session.blocks().is_empty());
    let report = session.seek(250);
    assert!(!report.restored);
    assert_eq!(report.selection.unwrap().id, "200");
    assert!(session.world().is_none());
}

#[test]
fn cli_snapshots_lists_points_and_contents() {
    let dir = temp_dir("cli");
    let _cleanup = Cleanup(dir.clone());
    let path = build_rewind(&dir);
    let path_str = path.to_str().unwrap();

    let output = cli::execute(&args(&["snapshots", path_str, "--json"])).unwrap();
    let value: serde_json::Value = serde_json::from_str(&output.rendered()).unwrap();
    assert_eq!(value["format"], "lunar-rewind");
    assert_eq!(value["count"], 2);
    let points = value["points"].as_array().unwrap();
    assert_eq!(points.len(), 2);
    assert_eq!(points[0]["id"], "0");
    assert_eq!(points[0]["timeMs"], 0);
    assert_eq!(points[0]["entry"], "snapshots/0/packets.dat");
    assert_eq!(points[0]["encoding"], "binary");
    assert!(points[0]["bytes"].as_u64().unwrap() > 0);
    assert!(points[0]["packets"].as_u64().unwrap() >= 3);
    assert_eq!(points[0]["summary"]["player"]["name"], "killywilly");
    assert_eq!(points[0]["summary"]["player"]["x"], 1.0);
    assert_eq!(points[0]["summary"]["entities"], 1);
    assert_eq!(points[0]["summary"]["chunks"], 49);
    assert_eq!(points[0]["summary"]["chunkBounds"]["maxX"], 3);
    assert_eq!(points[0]["summary"]["objectives"], 1);
    assert_eq!(points[0]["summary"]["scores"], 1);
    assert_eq!(points[1]["summary"]["player"]["x"], 50.0);

    let text = cli::execute(&args(&["snapshots", path_str])).unwrap();
    assert!(!text.json_selected);
    assert!(text.text.contains("snapshots: 2"));
    assert!(text.text.contains("binary"));
    assert!(text.text.contains("killywilly"));

    // Upstream lists its keyframe markers with no contents.
    let mcpr = build_mcpr(&dir);
    let output = cli::execute(&args(&["snapshots", mcpr.to_str().unwrap(), "--json"])).unwrap();
    let value: serde_json::Value = serde_json::from_str(&output.rendered()).unwrap();
    assert_eq!(value["format"], "upstream-mcpr");
    assert_eq!(value["count"], 2);
    let points = value["points"].as_array().unwrap();
    assert!(points[0].get("entry").is_none());
    assert!(points[0].get("summary").is_none());
    assert_eq!(points[1]["timeMs"], 200);

    // Missing path is an error like every other command.
    assert!(cli::execute(&args(&["snapshots"])).is_err());
}

#[test]
fn malformed_snapshot_in_a_stream_fails_closed() {
    let dir = temp_dir("broken");
    let _cleanup = Cleanup(dir.clone());

    // Not a block at all.
    let mut doc = ReplayDocument::new(ReplayFormat::LunarRewind);
    doc.packets.push(StreamRecord::new(0, 1, vec![1]));
    doc.snapshots.push((
        "0".to_owned(),
        vec![StreamRecord::new(0, WORLD_SNAPSHOT_ID, b"garbage".to_vec())],
    ));
    let path = dir.join("garbage.rewind");
    writer::write(&doc, &path).unwrap();
    let replay = Replay::open(&path).unwrap();
    assert!(matches!(
        SnapshotCatalog::from_replay(&replay),
        Err(ReplayError::Truncated { .. }) | Err(ReplayError::Format(_))
    ));
    assert!(matches!(
        ReplaySession::from_replay(&replay),
        Err(ReplayError::Truncated { .. }) | Err(ReplayError::Format(_))
    ));

    // A valid block cut short.
    let world = world_at(0, 1.0);
    let mut encoded = SnapshotWriter::json().encode(&world).unwrap();
    encoded.truncate(encoded.len() - 4);
    let mut doc = ReplayDocument::new(ReplayFormat::LunarRewind);
    doc.snapshots.push((
        "0".to_owned(),
        vec![StreamRecord::new(0, WORLD_SNAPSHOT_ID, encoded)],
    ));
    let path = dir.join("cut.rewind");
    writer::write(&doc, &path).unwrap();
    let replay = Replay::open(&path).unwrap();
    assert!(SnapshotCatalog::from_replay(&replay).is_err());
}

#[test]
fn snapshot_count_is_capped_by_limits() {
    let dir = temp_dir("caps");
    let _cleanup = Cleanup(dir.clone());
    let path = build_rewind(&dir);

    let mut limits = Limits::default();
    limits.max_snapshots = 1;
    let replay = Replay::open_with(&path, limits).unwrap();
    assert!(matches!(
        ReplaySession::from_replay(&replay),
        Err(ReplayError::Bounds { .. })
    ));
    assert!(matches!(
        SnapshotCatalog::from_replay(&replay),
        Err(ReplayError::Bounds { .. })
    ));

    // A session keeps every decoded keyframe: the total is capped too, while
    // the catalog (which retains nothing) still lists them.
    let mut limits = Limits::default();
    limits.max_snapshot_total_bytes = 1;
    let replay = Replay::open_with(&path, limits).unwrap();
    assert!(matches!(
        ReplaySession::from_replay(&replay),
        Err(ReplayError::Bounds { .. })
    ));
    assert_eq!(SnapshotCatalog::from_replay(&replay).unwrap().count, 2);

    // One block past its own cap is refused while scanning.
    let mut limits = Limits::default();
    limits.max_snapshot_bytes = 8;
    let replay = Replay::open_with(&path, limits).unwrap();
    assert!(matches!(
        SnapshotCatalog::from_replay(&replay),
        Err(ReplayError::Bounds { .. })
    ));
}
