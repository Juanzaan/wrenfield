//! Per-packet counters and round-trip latency for one client connection.
//!
//! [`PacketMetrics`] is the bookkeeping a [`TcpClient`](crate::client::TcpClient)
//! keeps when metrics are enabled (the default): a counter, a byte total and the
//! smallest/largest packet per `(direction, state, packet id)`, plus a rolling
//! window of round-trip samples for the two request/response conversations the
//! protocol has - the status `Ping`/`Pong` nonce and the play `Keep Alive` id.
//!
//! Everything is bounded: the packet table caps at [`MAX_METRIC_KEYS`] distinct
//! ids (further ids are counted in `droppedIds` instead of growing the map), the
//! in-flight RTT table caps at [`MAX_PENDING_RTTS`], and each latency window
//! holds at most its configured number of samples (older samples roll off).
//!
//! [`PacketMetrics::to_json`] exports the whole thing as one JSON object for
//! tooling; the shape is documented on the method.

use std::collections::{BTreeMap, HashMap, VecDeque};
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use crate::packet::{Direction, State};
use crate::registry;

/// Samples kept per latency window when a client is built with defaults.
pub const DEFAULT_METRICS_WINDOW: usize = 128;
/// Cap on distinct `(direction, state, id)` entries; further ids are dropped
/// and counted.
pub const MAX_METRIC_KEYS: usize = 4096;
/// Cap on in-flight RTT requests waiting for their reply.
pub const MAX_PENDING_RTTS: usize = 1024;

// ---------------------------------------------------------------------------
// Packet table
// ---------------------------------------------------------------------------

/// The identity of one counted packet: direction, protocol state and wire id.
/// The state is part of the key because an id means different things per state
/// (`0x00` is the handshake, but also a keep-alive in play).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PacketKey {
    pub direction: Direction,
    pub state: State,
    pub id: i32,
}

impl PacketKey {
    pub fn new(direction: Direction, state: State, id: i32) -> Self {
        Self {
            direction,
            state,
            id,
        }
    }

    /// The registry name for this id, if the crate knows it.
    pub fn name(&self) -> Option<&'static str> {
        registry::name_of(self.state, self.direction, self.id)
    }
}

impl Ord for PacketKey {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        (self.direction as u8, self.state as u8, self.id).cmp(&(
            other.direction as u8,
            other.state as u8,
            other.id,
        ))
    }
}

impl PartialOrd for PacketKey {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

/// Counters for one [`PacketKey`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PacketCounters {
    pub count: u64,
    /// Sum of uncompressed `varint id + payload` lengths.
    pub bytes: u64,
    pub min_bytes: Option<usize>,
    pub max_bytes: Option<usize>,
}

impl PacketCounters {
    fn record(&mut self, bytes: usize) {
        self.count += 1;
        self.bytes = self.bytes.saturating_add(bytes as u64);
        self.min_bytes = Some(self.min_bytes.map_or(bytes, |min| min.min(bytes)));
        self.max_bytes = Some(self.max_bytes.map_or(bytes, |max| max.max(bytes)));
    }

    /// The mean packet size, or `None` before the first packet.
    pub fn mean_bytes(&self) -> Option<f64> {
        if self.count == 0 {
            None
        } else {
            Some(self.bytes as f64 / self.count as f64)
        }
    }
}

// ---------------------------------------------------------------------------
// Latency
// ---------------------------------------------------------------------------

/// Which request/response conversation an RTT sample belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum LatencyKind {
    /// Status `Ping`/`Pong`, matched on the nonce payload.
    Ping,
    /// Play `Keep Alive` echoed back, matched on the id.
    KeepAlive,
}

impl LatencyKind {
    /// Lower-case JSON key: `ping` or `keepAlive`.
    pub fn name(self) -> &'static str {
        match self {
            Self::Ping => "ping",
            Self::KeepAlive => "keepAlive",
        }
    }
}

/// Summary of one latency window.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct LatencyStats {
    /// Samples currently in the window.
    pub samples: usize,
    /// Samples ever recorded, window rollovers included.
    pub total: u64,
    pub min_ms: Option<f64>,
    pub max_ms: Option<f64>,
    pub mean_ms: Option<f64>,
    pub p95_ms: Option<f64>,
    pub last_ms: Option<f64>,
}

/// A fixed-capacity ring of RTT samples. Pushing past the capacity drops the
/// oldest sample, so the statistics always describe the most recent window.
#[derive(Debug, Clone)]
pub struct LatencyWindow {
    samples: VecDeque<Duration>,
    capacity: usize,
    total: u64,
    last: Option<Duration>,
}

impl LatencyWindow {
    pub fn new(capacity: usize) -> Self {
        Self {
            samples: VecDeque::new(),
            capacity: capacity.max(1),
            total: 0,
            last: None,
        }
    }

    pub fn capacity(&self) -> usize {
        self.capacity
    }

    /// Record one round trip, rolling the oldest sample out when full.
    pub fn push(&mut self, sample: Duration) {
        while self.samples.len() >= self.capacity {
            self.samples.pop_front();
        }
        self.samples.push_back(sample);
        self.total = self.total.saturating_add(1);
        self.last = Some(sample);
    }

    pub fn samples(&self) -> usize {
        self.samples.len()
    }

    pub fn total(&self) -> u64 {
        self.total
    }

    pub fn is_empty(&self) -> bool {
        self.samples.is_empty()
    }

    pub fn last(&self) -> Option<Duration> {
        self.last
    }

    pub fn min(&self) -> Option<Duration> {
        self.samples.iter().copied().min()
    }

    pub fn max(&self) -> Option<Duration> {
        self.samples.iter().copied().max()
    }

    pub fn mean(&self) -> Option<Duration> {
        if self.samples.is_empty() {
            return None;
        }
        let sum: u128 = self.samples.iter().map(|s| s.as_nanos()).sum();
        let mean = sum / self.samples.len() as u128;
        Some(Duration::from_nanos(u64::try_from(mean).unwrap_or(u64::MAX)))
    }

    /// Nearest-rank percentile for `p` in `(0, 100]`: the sample at rank
    /// `ceil(p / 100 * n)`, 1-based. `p` outside the range is clamped.
    pub fn percentile(&self, p: f64) -> Option<Duration> {
        if self.samples.is_empty() {
            return None;
        }
        let mut sorted: Vec<Duration> = self.samples.iter().copied().collect();
        sorted.sort_unstable();
        let n = sorted.len();
        let p = p.clamp(0.0, 100.0);
        let rank = ((p / 100.0) * n as f64).ceil() as usize;
        let rank = rank.clamp(1, n);
        Some(sorted[rank - 1])
    }

    pub fn p95(&self) -> Option<Duration> {
        self.percentile(95.0)
    }

    pub fn stats(&self) -> LatencyStats {
        LatencyStats {
            samples: self.samples(),
            total: self.total,
            min_ms: self.min().map(duration_ms),
            max_ms: self.max().map(duration_ms),
            mean_ms: self.mean().map(duration_ms),
            p95_ms: self.p95().map(duration_ms),
            last_ms: self.last().map(duration_ms),
        }
    }

    pub fn clear(&mut self) {
        self.samples.clear();
        self.total = 0;
        self.last = None;
    }
}

impl Default for LatencyWindow {
    fn default() -> Self {
        Self::new(DEFAULT_METRICS_WINDOW)
    }
}

fn duration_ms(duration: Duration) -> f64 {
    duration.as_secs_f64() * 1000.0
}

fn opt_ms(value: Option<f64>) -> Value {
    value.map_or(Value::Null, |ms| json!(ms))
}

// ---------------------------------------------------------------------------
// Metrics
// ---------------------------------------------------------------------------

/// Counters and RTT windows for one connection. See the module docs.
#[derive(Debug, Clone)]
pub struct PacketMetrics {
    window: usize,
    packets: BTreeMap<PacketKey, PacketCounters>,
    dropped_keys: u64,
    ping: LatencyWindow,
    keep_alive: LatencyWindow,
    /// Requests sent (or received) whose reply has not landed yet.
    pending: HashMap<(LatencyKind, i64), Instant>,
    dropped_pending: u64,
}

impl PacketMetrics {
    /// Empty metrics keeping `window` RTT samples per latency kind (at least
    /// one).
    pub fn new(window: usize) -> Self {
        let window = window.max(1);
        Self {
            window,
            packets: BTreeMap::new(),
            dropped_keys: 0,
            ping: LatencyWindow::new(window),
            keep_alive: LatencyWindow::new(window),
            pending: HashMap::new(),
            dropped_pending: 0,
        }
    }

    /// Samples kept per latency kind.
    pub fn window(&self) -> usize {
        self.window
    }

    /// Count one packet of `bytes` (the uncompressed `varint id + payload`).
    pub fn record(&mut self, direction: Direction, state: State, id: i32, bytes: usize) {
        let key = PacketKey::new(direction, state, id);
        if let Some(counters) = self.packets.get_mut(&key) {
            counters.record(bytes);
            return;
        }
        if self.packets.len() >= MAX_METRIC_KEYS {
            self.dropped_keys = self.dropped_keys.saturating_add(1);
            return;
        }
        let mut counters = PacketCounters::default();
        counters.record(bytes);
        self.packets.insert(key, counters);
    }

    /// Start the clock for one request, keyed by its nonce or keep-alive id.
    /// A token already in flight restarts its clock; a full table drops the
    /// new one and counts it.
    pub fn start_rtt(&mut self, kind: LatencyKind, token: i64) {
        let now = Instant::now();
        if self.pending.contains_key(&(kind, token)) {
            self.pending.insert((kind, token), now);
            return;
        }
        if self.pending.len() >= MAX_PENDING_RTTS {
            self.dropped_pending = self.dropped_pending.saturating_add(1);
            return;
        }
        self.pending.insert((kind, token), now);
    }

    /// Close the clock for one request and push the round trip into its
    /// window. Returns the sample, or `None` when the token was not in flight.
    pub fn finish_rtt(&mut self, kind: LatencyKind, token: i64) -> Option<Duration> {
        let started = self.pending.remove(&(kind, token))?;
        let sample = started.elapsed();
        self.window_mut(kind).push(sample);
        Some(sample)
    }

    /// Drop an in-flight request without recording a sample.
    pub fn cancel_rtt(&mut self, kind: LatencyKind, token: i64) {
        self.pending.remove(&(kind, token));
    }

    pub fn latency(&self, kind: LatencyKind) -> &LatencyWindow {
        self.window_ref(kind)
    }

    pub fn packet(&self, key: &PacketKey) -> Option<&PacketCounters> {
        self.packets.get(key)
    }

    /// Entries in the packet table, in `(direction, state, id)` order.
    pub fn packets(&self) -> impl Iterator<Item = (&PacketKey, &PacketCounters)> {
        self.packets.iter()
    }

    pub fn packet_ids(&self) -> usize {
        self.packets.len()
    }

    /// Total packets counted.
    pub fn total_packets(&self) -> u64 {
        self.packets.values().map(|counters| counters.count).sum()
    }

    /// Total bytes counted.
    pub fn total_bytes(&self) -> u64 {
        self.packets.values().map(|counters| counters.bytes).sum()
    }

    /// Ids refused because the table was full.
    pub fn dropped_ids(&self) -> u64 {
        self.dropped_keys
    }

    /// RTT clocks refused because the in-flight table was full.
    pub fn dropped_rtts(&self) -> u64 {
        self.dropped_pending
    }

    pub fn clear(&mut self) {
        self.packets.clear();
        self.dropped_keys = 0;
        self.ping.clear();
        self.keep_alive.clear();
        self.pending.clear();
        self.dropped_pending = 0;
    }

    /// The JSON export:
    ///
    /// ```json
    /// {
    ///   "window": 128,
    ///   "totals": { "packets": 12, "bytes": 640, "packetIds": 6,
    ///               "droppedIds": 0, "droppedRtts": 0, "pendingRtts": 0 },
    ///   "packets": [
    ///     { "direction": "serverbound", "state": "play", "id": 0,
    ///       "name": "Keep Alive", "count": 2, "bytes": 90,
    ///       "minBytes": 45, "maxBytes": 45, "meanBytes": 45.0 }
    ///   ],
    ///   "latency": {
    ///     "ping":      { "samples": 1, "total": 1, "window": 128,
    ///                    "minMs": 0.4, "maxMs": 0.4, "meanMs": 0.4,
    ///                    "p95Ms": 0.4, "lastMs": 0.4 },
    ///     "keepAlive": { ... }
    ///   }
    /// }
    /// ```
    pub fn to_json(&self) -> Value {
        let packets: Vec<Value> = self
            .packets
            .iter()
            .map(|(key, counters)| {
                json!({
                    "direction": direction_name(key.direction),
                    "state": state_name(key.state),
                    "id": key.id,
                    "name": key.name(),
                    "count": counters.count,
                    "bytes": counters.bytes,
                    "minBytes": counters.min_bytes,
                    "maxBytes": counters.max_bytes,
                    "meanBytes": counters.mean_bytes(),
                })
            })
            .collect();
        json!({
            "window": self.window,
            "totals": {
                "packets": self.total_packets(),
                "bytes": self.total_bytes(),
                "packetIds": self.packets.len(),
                "droppedIds": self.dropped_keys,
                "droppedRtts": self.dropped_pending,
                "pendingRtts": self.pending.len(),
            },
            "packets": packets,
            "latency": {
                "ping": latency_json(&self.ping),
                "keepAlive": latency_json(&self.keep_alive),
            },
        })
    }

    fn window_ref(&self, kind: LatencyKind) -> &LatencyWindow {
        match kind {
            LatencyKind::Ping => &self.ping,
            LatencyKind::KeepAlive => &self.keep_alive,
        }
    }

    fn window_mut(&mut self, kind: LatencyKind) -> &mut LatencyWindow {
        match kind {
            LatencyKind::Ping => &mut self.ping,
            LatencyKind::KeepAlive => &mut self.keep_alive,
        }
    }
}

impl Default for PacketMetrics {
    fn default() -> Self {
        Self::new(DEFAULT_METRICS_WINDOW)
    }
}

fn latency_json(window: &LatencyWindow) -> Value {
    let stats = window.stats();
    json!({
        "samples": stats.samples,
        "total": stats.total,
        "window": window.capacity(),
        "minMs": opt_ms(stats.min_ms),
        "maxMs": opt_ms(stats.max_ms),
        "meanMs": opt_ms(stats.mean_ms),
        "p95Ms": opt_ms(stats.p95_ms),
        "lastMs": opt_ms(stats.last_ms),
    })
}

fn direction_name(direction: Direction) -> &'static str {
    match direction {
        Direction::Serverbound => "serverbound",
        Direction::Clientbound => "clientbound",
    }
}

fn state_name(state: State) -> &'static str {
    match state {
        State::Handshake => "handshake",
        State::Status => "status",
        State::Login => "login",
        State::Play => "play",
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn ms(value: u64) -> Duration {
        Duration::from_millis(value)
    }

    #[test]
    fn counters_accumulate_per_key() {
        let mut metrics = PacketMetrics::default();
        metrics.record(Direction::Serverbound, State::Play, 0x00, 10);
        metrics.record(Direction::Serverbound, State::Play, 0x00, 30);
        metrics.record(Direction::Clientbound, State::Play, 0x00, 20);
        let serverbound = metrics
            .packet(&PacketKey::new(Direction::Serverbound, State::Play, 0))
            .expect("serverbound keep-alive");
        assert_eq!(serverbound.count, 2);
        assert_eq!(serverbound.bytes, 40);
        assert_eq!(serverbound.min_bytes, Some(10));
        assert_eq!(serverbound.max_bytes, Some(30));
        assert_eq!(serverbound.mean_bytes(), Some(20.0));
        assert_eq!(metrics.packet_ids(), 2);
        assert_eq!(metrics.total_packets(), 3);
        assert_eq!(metrics.total_bytes(), 60);
    }

    #[test]
    fn the_key_table_is_bounded_and_counts_drops() {
        let mut metrics = PacketMetrics::default();
        for id in 0..MAX_METRIC_KEYS as i32 {
            metrics.record(Direction::Clientbound, State::Play, id, 1);
        }
        assert_eq!(metrics.packet_ids(), MAX_METRIC_KEYS);
        metrics.record(Direction::Clientbound, State::Play, i32::MAX, 1);
        assert_eq!(metrics.packet_ids(), MAX_METRIC_KEYS);
        assert_eq!(metrics.dropped_ids(), 1);
    }

    #[test]
    fn the_window_rolls_over_and_stats_follow_the_newest_samples() {
        let mut window = LatencyWindow::new(3);
        for sample in [10, 20, 30, 40, 50] {
            window.push(ms(sample));
        }
        assert_eq!(window.samples(), 3);
        assert_eq!(window.total(), 5);
        assert_eq!(window.min(), Some(ms(30)));
        assert_eq!(window.max(), Some(ms(50)));
        assert_eq!(window.mean(), Some(Duration::from_millis(40)));
        assert_eq!(window.p95(), Some(ms(50)));
        assert_eq!(window.last(), Some(ms(50)));
    }

    #[test]
    fn a_zero_window_still_keeps_one_sample() {
        let mut window = LatencyWindow::new(0);
        assert_eq!(window.capacity(), 1);
        window.push(ms(5));
        window.push(ms(9));
        assert_eq!(window.samples(), 1);
        assert_eq!(window.last(), Some(ms(9)));
    }

    #[test]
    fn percentile_uses_nearest_rank() {
        let mut window = LatencyWindow::new(20);
        for sample in 1..=20 {
            window.push(ms(sample));
        }
        // n = 20: rank = ceil(0.95 * 20) = 19 -> the 19th smallest.
        assert_eq!(window.p95(), Some(ms(19)));
        assert_eq!(window.percentile(100.0), Some(ms(20)));
        assert_eq!(window.percentile(0.0), Some(ms(1)));
        assert_eq!(window.percentile(50.0), Some(ms(10)));
        assert_eq!(LatencyWindow::new(4).p95(), None);
    }

    #[test]
    fn rtt_samples_need_a_start_and_finish() {
        let mut metrics = PacketMetrics::default();
        assert_eq!(metrics.finish_rtt(LatencyKind::KeepAlive, 7), None);
        metrics.start_rtt(LatencyKind::KeepAlive, 7);
        assert!(metrics.finish_rtt(LatencyKind::KeepAlive, 7).is_some());
        assert_eq!(metrics.finish_rtt(LatencyKind::KeepAlive, 7), None);
        assert_eq!(metrics.latency(LatencyKind::KeepAlive).samples(), 1);
        assert_eq!(metrics.latency(LatencyKind::Ping).samples(), 0);

        metrics.start_rtt(LatencyKind::Ping, 1);
        metrics.cancel_rtt(LatencyKind::Ping, 1);
        assert_eq!(metrics.finish_rtt(LatencyKind::Ping, 1), None);
        assert!(matches!(
            metrics.latency(LatencyKind::Ping).stats(),
            LatencyStats {
                samples: 0,
                min_ms: None,
                p95_ms: None,
                ..
            }
        ));
    }

    #[test]
    fn the_pending_table_is_bounded_and_counts_drops() {
        let mut metrics = PacketMetrics::default();
        for token in 0..MAX_PENDING_RTTS as i64 {
            metrics.start_rtt(LatencyKind::Ping, token);
        }
        metrics.start_rtt(LatencyKind::Ping, i64::MAX);
        assert_eq!(metrics.dropped_rtts(), 1);
        assert_eq!(metrics.pending.len(), MAX_PENDING_RTTS);
    }

    #[test]
    fn json_export_has_the_documented_shape() {
        let mut metrics = PacketMetrics::new(4);
        metrics.record(Direction::Clientbound, State::Login, 0x02, 36);
        metrics.record(Direction::Serverbound, State::Play, 0x00, 9);
        metrics.start_rtt(LatencyKind::KeepAlive, 3);
        metrics.finish_rtt(LatencyKind::KeepAlive, 3);

        let value = metrics.to_json();
        assert_eq!(value["window"], 4);
        assert_eq!(value["totals"]["packets"], 2);
        assert_eq!(value["totals"]["bytes"], 45);
        assert_eq!(value["totals"]["packetIds"], 2);
        assert_eq!(value["totals"]["droppedIds"], 0);
        assert_eq!(value["totals"]["pendingRtts"], 0);

        let packets = value["packets"].as_array().expect("packets array");
        assert_eq!(packets.len(), 2);
        // BTreeMap order: serverbound first (direction, then state, then id).
        assert_eq!(packets[0]["direction"], "serverbound");
        assert_eq!(packets[0]["state"], "play");
        assert_eq!(packets[0]["id"], 0x00);
        assert_eq!(packets[0]["name"], "Keep Alive");
        assert_eq!(packets[0]["count"], 1);
        assert_eq!(packets[0]["bytes"], 9);
        assert_eq!(packets[0]["minBytes"], 9);
        assert_eq!(packets[0]["maxBytes"], 9);
        assert_eq!(packets[0]["meanBytes"], 9.0);
        assert_eq!(packets[1]["direction"], "clientbound");
        assert_eq!(packets[1]["state"], "login");
        assert_eq!(packets[1]["id"], 0x02);
        assert_eq!(packets[1]["name"], "Login Success");
        assert_eq!(packets[1]["count"], 1);
        assert_eq!(packets[1]["bytes"], 36);

        let keep_alive = &value["latency"]["keepAlive"];
        assert_eq!(keep_alive["samples"], 1);
        assert_eq!(keep_alive["total"], 1);
        assert_eq!(keep_alive["window"], 4);
        assert!(keep_alive["minMs"].is_number());
        assert!(keep_alive["maxMs"].is_number());
        assert!(keep_alive["meanMs"].is_number());
        assert!(keep_alive["p95Ms"].is_number());
        assert!(keep_alive["lastMs"].is_number());

        let ping = &value["latency"]["ping"];
        assert_eq!(ping["samples"], 0);
        assert!(ping["minMs"].is_null());
        assert!(ping["p95Ms"].is_null());
    }
}
