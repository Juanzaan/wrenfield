//! The `ojbs-proto status --json` output shape, end to end against a local listener.

mod common;

use std::process::Command;

use serde_json::Value;

const BIN: &str = env!("CARGO_BIN_EXE_ojbs-proto");

const STATUS_JSON: &str = r#"{
    "version": {"name": "1.8.9", "protocol": 47},
    "players": {"max": 10, "online": 2},
    "description": "§6Bench §fopen",
    "favicon": "data:image/png;base64,AAAA"
}"#;

#[test]
fn json_output_has_the_documented_shape() {
    let (addr, server) = common::spawn_status_server(STATUS_JSON);
    let output = Command::new(BIN)
        .args(["status", &format!("127.0.0.1:{}", addr.port()), "--json"])
        .output()
        .expect("run ojbs-proto");
    assert!(
        output.status.success(),
        "stderr={}",
        String::from_utf8_lossy(&output.stderr)
    );
    let value: Value = serde_json::from_slice(&output.stdout).expect("stdout is JSON");
    assert_eq!(value["versionName"], "1.8.9");
    assert_eq!(value["protocol"], 47);
    assert_eq!(value["playersOnline"], 2);
    assert_eq!(value["playersMax"], 10);
    assert_eq!(value["descriptionPlain"], "Bench open");
    assert_eq!(value["favicon"], "data:image/png;base64,AAAA");
    assert!(value["latencyMs"].is_u64());
    server.join().expect("server thread");
}

#[test]
fn human_output_names_the_target() {
    let (addr, server) = common::spawn_status_server(STATUS_JSON);
    let output = Command::new(BIN)
        .args(["status", &format!("127.0.0.1:{}", addr.port())])
        .output()
        .expect("run ojbs-proto");
    assert!(
        output.status.success(),
        "stderr={}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("127.0.0.1:"), "stdout={stdout}");
    assert!(stdout.contains("1.8.9 (protocol 47)"), "stdout={stdout}");
    assert!(stdout.contains("2/10"), "stdout={stdout}");
    assert!(stdout.contains("Bench open"), "stdout={stdout}");
    assert!(stdout.contains("latency:"), "stdout={stdout}");
    server.join().expect("server thread");
}

#[test]
fn help_and_bad_arguments_exit_correctly() {
    let output = Command::new(BIN).arg("--help").output().expect("run");
    assert!(output.status.success());
    assert!(String::from_utf8_lossy(&output.stdout).contains("usage:"));

    let output = Command::new(BIN).args(["status"]).output().expect("run");
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("usage:"));

    let output = Command::new(BIN).args(["status", "host", "--bogus"]).output().expect("run");
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("unknown flag"));
}
