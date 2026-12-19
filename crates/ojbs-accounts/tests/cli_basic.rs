//! CLI smoke tests (no network).

use std::fs;
use std::process::Command;

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_ojbs-accounts")
}

#[test]
fn help_exits_zero() {
    let out = Command::new(bin()).arg("--help").output().unwrap();
    assert!(out.status.success());
}

#[test]
fn social_requires_live_and_token() {
    let out = Command::new(bin()).args(["social", "status"]).output().unwrap();
    assert!(!out.status.success());
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("network disabled"));
}

#[test]
fn lunar_api_offline_no_network() {
    let out = Command::new(bin())
        .args(["lunar-api", "appearance", "0123456789abcdef0123456789abcdef", "--offline"])
        .output()
        .unwrap();
    assert!(out.status.success());
}

#[test]
fn alt_round_trip() {
    let base = std::env::temp_dir().join("ojbs-accounts-cli-alt-test");
    let _ = fs::remove_dir_all(&base);
    fs::create_dir_all(&base).unwrap();
    let lunar = base.join("lunarclient");
    let binp = bin();
    let add = Command::new(binp)
        .args(["--lunar-dir", lunar.to_str().unwrap(), "alt", "add", "Steve"])
        .output()
        .unwrap();
    assert!(add.status.success(), "{}", String::from_utf8_lossy(&add.stderr));
    let list = Command::new(binp)
        .args(["--lunar-dir", lunar.to_str().unwrap(), "alt", "list", "--json"])
        .output()
        .unwrap();
    assert!(list.status.success());
    let v: serde_json::Value = serde_json::from_slice(&list.stdout).unwrap();
    assert_eq!(v["accounts"][0]["username"], "Steve");
    let _ = fs::remove_dir_all(&base);
}
