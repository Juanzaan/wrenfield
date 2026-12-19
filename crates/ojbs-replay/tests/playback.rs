//! End-to-end playback tests: a real `.rewind` written through the crate's
//! writer, then walked by the CLI with a window, a speed and a limit.

use std::path::PathBuf;

use ojbs_replay::cli;
use ojbs_replay::stream::StreamRecord;
use ojbs_replay::writer::{self, ReplayDocument};
use ojbs_replay::ReplayFormat;

fn temp_dir(name: &str) -> PathBuf {
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "ojbs-replay-play-{name}-{}-{nonce}",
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

/// A 400 ms Rewind recording: records at 0, 0, 50, 100, 100 and 200, with
/// keyframes at 0 and 100 ms.
fn build_replay(dir: &std::path::Path) -> PathBuf {
    let mut doc = ReplayDocument::new(ReplayFormat::LunarRewind);
    doc.rewind.duration = 400;
    for (time, id, body) in [
        (0i64, 1i32, vec![0x01]),
        (0, 2, vec![0x02]),
        (50, 1, vec![0x03]),
        (100, 2, vec![0x04]),
        (100, 1, vec![0x05]),
        (200, 1, vec![0x06]),
    ] {
        doc.packets.push(StreamRecord::new(time, id, body));
    }
    doc.snapshots.push((
        "0".to_owned(),
        vec![StreamRecord::new(0, 1, vec![0x10])],
    ));
    doc.snapshots.push((
        "100".to_owned(),
        vec![StreamRecord::new(100, 1, vec![0x11])],
    ));

    let path = dir.join("playback.rewind");
    writer::write(&doc, &path).unwrap();
    path
}

#[test]
fn cli_play_dry_run_prints_the_ordered_timeline() {
    let dir = temp_dir("dry");
    let _cleanup = Cleanup(dir.clone());
    let path = build_replay(&dir);
    let path_str = path.to_str().unwrap();

    let output = cli::execute(&args(&["play", path_str, "--dry-run", "--json"])).unwrap();
    let value: serde_json::Value = serde_json::from_str(&output.rendered()).unwrap();
    assert_eq!(value["format"], "lunar-rewind");
    assert_eq!(value["durationMs"], 400);
    assert_eq!(value["speed"], 1.0);
    assert_eq!(value["fromMs"], 0);
    assert_eq!(value["toMs"], 400);
    assert_eq!(value["truncated"], false);
    assert_eq!(value["snapshot"]["id"], "0");
    assert_eq!(value["snapshot"]["gapMs"], 0);

    let events = value["events"].as_array().unwrap();
    // Six records plus one tick marker per distinct timestamp (0, 50, 100, 200).
    assert_eq!(events.len(), 10);
    let times: Vec<i64> = events
        .iter()
        .map(|event| event["timeMs"].as_i64().unwrap())
        .collect();
    let mut sorted = times.clone();
    sorted.sort_unstable();
    assert_eq!(times, sorted, "timeline is in timestamp order");
    assert_eq!(value["records"], 10);
    assert_eq!(value["inWindow"], 10);

    // Text mode names the window, the snapshot and the rows.
    let text = cli::execute(&args(&["play", path_str, "--dry-run"])).unwrap();
    assert!(text.text.contains("duration:  00:00:00.400 (400 ms)"));
    assert!(text.text.contains("window:    0..400 ms at 1x"));
    assert!(text.text.contains("snapshot:  0 at 0 ms"));
    assert!(text.text.contains("RawNetwork"));
    assert!(text.text.contains("Position"));
}

#[test]
fn cli_play_window_and_speed_scale_the_timeline() {
    let dir = temp_dir("window");
    let _cleanup = Cleanup(dir.clone());
    let path = build_replay(&dir);
    let path_str = path.to_str().unwrap();

    let output = cli::execute(&args(&[
        "play", path_str, "--dry-run", "--speed", "2", "--from", "60", "--to", "150", "--json",
    ]))
    .unwrap();
    let value: serde_json::Value = serde_json::from_str(&output.rendered()).unwrap();
    assert_eq!(value["speed"], 2.0);
    assert_eq!(value["fromMs"], 60);
    assert_eq!(value["toMs"], 150);
    // The seek at 60 restores the keyframe at 0 and leaves a 60 ms gap.
    assert_eq!(value["snapshot"]["id"], "0");
    assert_eq!(value["snapshot"]["targetMs"], 60);
    assert_eq!(value["snapshot"]["gapMs"], 60);

    let events = value["events"].as_array().unwrap();
    assert_eq!(events.len(), 3, "tick marker and two records at 100 ms");
    for event in events {
        let time = event["timeMs"].as_i64().unwrap();
        assert!((60..=150).contains(&time), "event at {time} is outside the window");
        assert_eq!(event["wallMs"].as_i64().unwrap(), (time as f64 / 2.0).round() as i64);
    }

    // A later seek point picks the newer keyframe.
    let output = cli::execute(&args(&[
        "play", path_str, "--dry-run", "--from", "120", "--to", "300", "--json",
    ]))
    .unwrap();
    let value: serde_json::Value = serde_json::from_str(&output.rendered()).unwrap();
    assert_eq!(value["snapshot"]["id"], "100");
    assert_eq!(value["snapshot"]["gapMs"], 20);
}

#[test]
fn cli_play_bounds_the_timeline_and_rejects_bad_flags() {
    let dir = temp_dir("bounds");
    let _cleanup = Cleanup(dir.clone());
    let path = build_replay(&dir);
    let path_str = path.to_str().unwrap();

    let output = cli::execute(&args(&[
        "play", path_str, "--dry-run", "--limit", "2", "--json",
    ]))
    .unwrap();
    let value: serde_json::Value = serde_json::from_str(&output.rendered()).unwrap();
    assert_eq!(value["events"].as_array().unwrap().len(), 2);
    assert_eq!(value["inWindow"], 10);
    assert_eq!(value["truncated"], true);

    let text = cli::execute(&args(&["play", path_str, "--dry-run", "--limit", "2"])).unwrap();
    assert!(text.text.contains("showing 2 of 10 event(s)"));

    // --all prints everything.
    let all = cli::execute(&args(&["play", path_str, "--dry-run", "--all", "--json"])).unwrap();
    let value: serde_json::Value = serde_json::from_str(&all.rendered()).unwrap();
    assert_eq!(value["events"].as_array().unwrap().len(), 10);
    assert_eq!(value["truncated"], false);

    assert!(cli::execute(&args(&["play", path_str, "--dry-run", "--speed", "8"])).is_err());
    assert!(cli::execute(&args(&[
        "play", path_str, "--dry-run", "--from", "200", "--to", "100",
    ]))
    .is_err());
    assert!(cli::execute(&args(&["play", path_str])).is_err());
    assert!(cli::execute(&args(&["play", path_str, "--dry-run", "--from", "nope"])).is_err());
}
