//! Packet metrics against the in-process mock server: per-id counters, keep-alive
//! and ping RTT samples, rolling window rollover and the JSON export shape.

use std::time::{Duration, Instant};

use ojbs_proto::client::{ClientError, TcpClient};
use ojbs_proto::metrics::{LatencyKind, PacketKey, PacketMetrics, DEFAULT_METRICS_WINDOW};
use ojbs_proto::mock::{self, MockConfig};
use ojbs_proto::packet::{Direction, NextState, State};

fn test_config() -> MockConfig {
    MockConfig {
        port: 0,
        script_delay: Duration::from_millis(5),
        keep_alive_interval: Duration::from_millis(20),
        verbose: std::env::var_os("MOCK_VERBOSE").is_some(),
        ..MockConfig::default()
    }
}

/// Connect, log in offline and wait for the join, leaving the client in play.
fn login(server: &mock::MockHandle, username: &str) -> TcpClient {
    let mut client =
        TcpClient::connect("127.0.0.1", server.port(), Duration::from_secs(5)).expect("connect");
    client.handshake(NextState::Login).expect("handshake");
    client.login_start(username).expect("login start");
    client.finish_login(true).expect("login");
    client
        .wait_for_join(Duration::from_secs(5))
        .expect("join game");
    client
}

/// Read events until the server answered `count` keep-alives (so the client
/// has handled at least that many).
fn read_until_keep_alives(client: &mut TcpClient, server: &mock::MockHandle, count: usize) {
    let deadline = Instant::now() + Duration::from_secs(5);
    while Instant::now() < deadline && server.stats().keep_alives_answered < count {
        client
            .set_read_timeout(Duration::from_millis(200))
            .expect("timeout");
        match client.next_event() {
            Ok(_) => {}
            Err(ClientError::Closed) => break,
            Err(err) => panic!("client error: {err}"),
        }
    }
    assert!(
        server.stats().keep_alives_answered >= count,
        "only {} keep-alives answered",
        server.stats().keep_alives_answered
    );
}

#[test]
fn metrics_are_on_by_default_and_count_each_packet_id_and_direction() {
    let server = mock::spawn(test_config()).expect("spawn");
    let mut client = login(&server, "Meter");
    read_until_keep_alives(&mut client, &server, 2);

    let metrics = client.packet_metrics().expect("metrics are on by default");
    assert_eq!(metrics.window(), DEFAULT_METRICS_WINDOW);

    let count = |direction, state, id| {
        metrics
            .packet(&PacketKey::new(direction, state, id))
            .map(|counters| counters.count)
            .unwrap_or(0)
    };

    // Handshake and login traffic, each direction.
    assert_eq!(count(Direction::Serverbound, State::Handshake, 0x00), 1);
    assert_eq!(count(Direction::Serverbound, State::Login, 0x00), 1);
    assert!(count(Direction::Clientbound, State::Login, 0x01) >= 1); // Encryption Request
    assert_eq!(count(Direction::Clientbound, State::Login, 0x02), 1); // Login Success
    assert!(count(Direction::Clientbound, State::Play, 0x01) >= 1); // Join Game
    // Keep-alives travel both ways and are counted per direction.
    assert!(count(Direction::Clientbound, State::Play, 0x00) >= 2);
    assert!(count(Direction::Serverbound, State::Play, 0x00) >= 2);

    let keep_alive = metrics
        .packet(&PacketKey::new(Direction::Clientbound, State::Play, 0x00))
        .expect("keep-alive counters");
    assert!(keep_alive.bytes > 0);
    assert!(keep_alive.min_bytes <= keep_alive.max_bytes);
    assert_eq!(keep_alive.min_bytes, keep_alive.max_bytes); // fixed-size id payload

    let (packets, bytes) = metrics.packets().fold((0u64, 0u64), |(packets, bytes), (_, c)| {
        (packets + c.count, bytes + c.bytes)
    });
    assert_eq!(metrics.total_packets(), packets);
    assert_eq!(metrics.total_bytes(), bytes);
    assert_eq!(metrics.dropped_ids(), 0);
}

#[test]
fn keep_alive_and_ping_round_trips_feed_the_latency_windows() {
    let server = mock::spawn(test_config()).expect("spawn");
    let mut client = login(&server, "Rtt");
    read_until_keep_alives(&mut client, &server, 3);

    let metrics = client.packet_metrics().expect("metrics");
    let keep_alive = metrics.latency(LatencyKind::KeepAlive);
    assert!(keep_alive.samples() >= 3, "samples={}", keep_alive.samples());
    assert_eq!(keep_alive.total(), keep_alive.samples() as u64);
    let stats = keep_alive.stats();
    let (min, max) = (stats.min_ms.expect("min"), stats.max_ms.expect("max"));
    let mean = stats.mean_ms.expect("mean");
    let p95 = stats.p95_ms.expect("p95");
    assert!(min <= mean && mean <= max, "min={min} mean={mean} max={max}");
    assert!(min <= p95 && p95 <= max, "p95={p95}");
    assert!(stats.last_ms.is_some());
    client.disconnect();

    // The status ping is the other RTT conversation.
    let mut pinger =
        TcpClient::connect("127.0.0.1", server.port(), Duration::from_secs(5)).expect("connect");
    pinger.handshake(NextState::Status).expect("handshake");
    pinger.status_ping().expect("status ping");
    let metrics = pinger.packet_metrics().expect("metrics");
    let ping = metrics.latency(LatencyKind::Ping);
    assert_eq!(ping.samples(), 1);
    assert!(ping.p95().is_some());
    assert!(metrics.latency(LatencyKind::KeepAlive).samples() == 0);
}

#[test]
fn the_latency_window_rolls_over_under_live_traffic() {
    let server = mock::spawn(test_config()).expect("spawn");
    let mut client = login(&server, "Window");
    client.set_packet_metrics(Some(PacketMetrics::new(2)));

    read_until_keep_alives(&mut client, &server, 5);

    let window = client
        .packet_metrics()
        .expect("metrics")
        .latency(LatencyKind::KeepAlive);
    assert_eq!(window.capacity(), 2);
    assert_eq!(window.samples(), 2, "the window keeps only its newest samples");
    assert!(window.total() >= 5, "total={}", window.total());
    // The cumulative packet counters are unaffected by the RTT window.
    let counters = client
        .packet_metrics()
        .expect("metrics")
        .packet(&PacketKey::new(Direction::Clientbound, State::Play, 0x00))
        .expect("keep-alive counters");
    assert!(counters.count >= 5);
}

#[test]
fn json_export_from_live_traffic_has_the_documented_shape() {
    let server = mock::spawn(test_config()).expect("spawn");
    let mut client = login(&server, "Json");
    read_until_keep_alives(&mut client, &server, 2);

    let value = client.packet_metrics_json().expect("json");
    assert_eq!(value["window"], DEFAULT_METRICS_WINDOW);
    assert!(value["totals"]["packets"].as_u64().unwrap_or(0) > 0);
    assert!(value["totals"]["bytes"].as_u64().unwrap_or(0) > 0);
    assert!(value["totals"]["packetIds"].as_u64().unwrap_or(0) > 0);
    assert_eq!(value["totals"]["droppedIds"], 0);
    assert_eq!(value["totals"]["droppedRtts"], 0);
    assert_eq!(value["totals"]["pendingRtts"], 0);

    let packets = value["packets"].as_array().expect("packets array");
    assert!(!packets.is_empty());
    for entry in packets {
        for field in [
            "direction",
            "state",
            "id",
            "name",
            "count",
            "bytes",
            "minBytes",
            "maxBytes",
            "meanBytes",
        ] {
            assert!(!entry[field].is_null(), "packet entry missing {field}: {entry}");
        }
        assert!(matches!(
            entry["direction"].as_str(),
            Some("serverbound" | "clientbound")
        ));
        assert!(entry["count"].as_u64().unwrap_or(0) >= 1);
    }

    for kind in ["ping", "keepAlive"] {
        let latency = &value["latency"][kind];
        for field in [
            "samples", "total", "window", "minMs", "maxMs", "meanMs", "p95Ms", "lastMs",
        ] {
            assert!(
                latency.get(field).is_some(),
                "latency {kind} missing {field}"
            );
        }
        assert_eq!(latency["window"], DEFAULT_METRICS_WINDOW);
    }
    let keep_alive = &value["latency"]["keepAlive"];
    assert!(keep_alive["samples"].as_u64().unwrap_or(0) >= 2);
    assert!(keep_alive["minMs"].is_number());
    assert!(keep_alive["p95Ms"].is_number());
    // Ping never ran on this connection, so its window is empty and null.
    assert_eq!(value["latency"]["ping"]["samples"], 0);
    assert!(value["latency"]["ping"]["minMs"].is_null());

    // The export is valid JSON text that round-trips unchanged.
    let text = serde_json::to_string(&value).expect("serialize");
    let parsed: serde_json::Value = serde_json::from_str(&text).expect("parse");
    assert_eq!(parsed, value);
}

#[test]
fn disabling_metrics_stops_collection_without_touching_the_connection() {
    let server = mock::spawn(test_config()).expect("spawn");
    let mut client =
        TcpClient::connect("127.0.0.1", server.port(), Duration::from_secs(5)).expect("connect");
    client.set_metrics_enabled(false);
    assert!(client.packet_metrics().is_none());
    assert!(client.packet_metrics_json().is_none());

    client.handshake(NextState::Login).expect("handshake");
    client.login_start("Off").expect("login start");
    client.finish_login(true).expect("login");
    client
        .wait_for_join(Duration::from_secs(5))
        .expect("join game");
    read_until_keep_alives(&mut client, &server, 1);
    assert!(client.packet_metrics().is_none(), "disabled records nothing");

    // Re-enabling starts a fresh table; the connection keeps working.
    client.set_metrics_enabled(true);
    let before = client
        .packet_metrics()
        .map(|metrics| metrics.total_packets())
        .unwrap_or(0);
    assert_eq!(before, 0);
    read_until_keep_alives(&mut client, &server, 3);
    let metrics = client.packet_metrics().expect("metrics");
    assert!(metrics.total_packets() > 0);
    assert!(metrics.latency(LatencyKind::KeepAlive).samples() >= 2);
}
