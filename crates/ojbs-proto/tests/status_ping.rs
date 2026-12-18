//! `ping` against a local listener: no external network in the test suite.

mod common;

use std::net::TcpListener;
use std::thread;
use std::time::{Duration, Instant};

use ojbs_proto::status::{ping, StatusError};

#[test]
fn ping_against_a_local_status_server() {
    let json = r#"{
        "version": {"name": "1.8.9", "protocol": 47},
        "players": {"max": 100, "online": 5},
        "description": {"text": "Hello ", "extra": [{"text": "§aWorld"}]}
    }"#;
    let (addr, server) = common::spawn_status_server(json);
    let info = ping("127.0.0.1", addr.port(), Duration::from_secs(5)).expect("ping");
    assert_eq!(info.version_name, "1.8.9");
    assert_eq!(info.protocol, 47);
    assert_eq!(info.players_online, 5);
    assert_eq!(info.players_max, 100);
    assert_eq!(info.description_plain, "Hello World");
    assert_eq!(info.favicon, None);
    server.join().expect("server thread");
}

#[test]
fn ping_reports_a_clean_error_for_a_refused_connection() {
    // Bind and drop to find a closed port. Another test running in parallel can
    // re-bind the just-released port (its listener then resets us), so retry with
    // a fresh port until the connection is really refused.
    let mut last = String::from("no attempt");
    for _ in 0..20 {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
        let port = listener.local_addr().expect("addr").port();
        drop(listener);
        match ping("127.0.0.1", port, Duration::from_millis(200)) {
            Err(StatusError::Io(_)) => return,
            other => last = format!("{other:?}"),
        }
    }
    panic!("no refused connection after 20 attempts; last = {last}");
}

#[test]
fn ping_times_out_when_the_server_stays_silent() {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
    let addr = listener.local_addr().expect("addr");
    let server = thread::spawn(move || {
        let (_stream, _) = listener.accept().expect("accept");
        thread::sleep(Duration::from_millis(400));
    });
    let started = Instant::now();
    let err = ping("127.0.0.1", addr.port(), Duration::from_millis(100)).unwrap_err();
    assert!(
        matches!(err, StatusError::Frame(_) | StatusError::Io(_)),
        "err={err:?}"
    );
    assert!(started.elapsed() < Duration::from_secs(2));
    server.join().expect("server thread");
}
