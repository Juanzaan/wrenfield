//! Feeding a replay into a live consumer: the player sink.
//!
//! [`PlaybackState`](crate::playback::PlaybackState) owns the timeline; this
//! module owns what happens when it is played into something that wants
//! packets. A [`ReplayTarget`] is that something - a game connection, a mock
//! server, a test recorder - and receives one call per Minecraft packet with
//! its direction, protocol state, wire id and payload.
//!
//! Pacing is wall-clock: by default the stream is fed in real time, one wait
//! before each record computed from the media timestamp and the playback speed
//! (`wall = media / speed`, rounded up so no record is ever early). A [`Pacer`]
//! performs the waits, so tests drive the same loop with a recording clock
//! instead of sleeping.
//!
//! Two outcomes are not delivery, and both are explicit:
//!
//! - **drop** - the record is filtered out (direction, or a Lunar event that
//!   carries no Minecraft packet) or the target refused it. Counted, never
//!   silently lost.
//! - **hold** - the target asked playback to stop at this record. The feed
//!   returns with the playhead on it and [`FeedReport::held`] naming it, so a
//!   caller can fix the connection and resume from the same cursor.
//!
//! Bodies are decoded the same way the reader stores them: a Rewind
//! `RawNetwork` event carries `id, byte[] data, direction, state`, while an
//! upstream `.mcpr` record is already `varint id + payload` and defaults to
//! clientbound play. A body that does not decode is counted as undecodable and
//! skipped - the feed keeps its place instead of resyncing on garbage.

use ojbs_proto::packet::{Direction, State};
use ojbs_proto::varint::read_varint;
use ojbs_proto::TcpClient;

use crate::error::{ReplayError, Result};
use crate::loader::{decode_raw_network, DIRECTION_CLIENTBOUND, DIRECTION_SERVERBOUND, STATE_PLAY};
use crate::playback::{PlaybackEvent, PlaybackState, ReplaySink, TickState};

/// Speed used when a feed does not choose one.
pub const DEFAULT_FEED_SPEED: f64 = 1.0;

// ---------------------------------------------------------------------------
// Delivery
// ---------------------------------------------------------------------------

/// What a target did with one packet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Delivery {
    /// The packet reached the consumer.
    Sent,
    /// The consumer cannot take this packet; the feed moves on.
    Dropped,
    /// The consumer wants the feed to stop here.
    Hold,
}

/// One consumer of replayed packets.
pub trait ReplayTarget {
    /// One Minecraft packet, already split from its replay envelope.
    fn on_packet(
        &mut self,
        direction: Direction,
        state: State,
        id: i32,
        body: &[u8],
    ) -> Result<Delivery>;
}

/// A target that forwards every packet to a closure.
pub struct CallbackTarget<F>(F);

impl<F> CallbackTarget<F>
where
    F: FnMut(Direction, State, i32, &[u8]) -> Result<Delivery>,
{
    pub fn new(callback: F) -> Self {
        Self(callback)
    }

    /// The wrapped closure.
    pub fn inner(&self) -> &F {
        &self.0
    }
}

impl<F> ReplayTarget for CallbackTarget<F>
where
    F: FnMut(Direction, State, i32, &[u8]) -> Result<Delivery>,
{
    fn on_packet(
        &mut self,
        direction: Direction,
        state: State,
        id: i32,
        body: &[u8],
    ) -> Result<Delivery> {
        (self.0)(direction, state, id, body)
    }
}

/// One packet a recording target saw.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordedPacket {
    pub direction: Direction,
    pub state: State,
    pub id: i32,
    pub body: Vec<u8>,
}

/// A target that keeps every packet, for tests and for `--dry-run` style
/// inspection.
#[derive(Debug, Clone, Default)]
pub struct RecordingTarget {
    packets: Vec<RecordedPacket>,
    /// Direction filter applied by the feed, not by the target.
    held_after: Option<usize>,
}

impl RecordingTarget {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn packets(&self) -> &[RecordedPacket] {
        &self.packets
    }

    pub fn len(&self) -> usize {
        self.packets.len()
    }

    pub fn is_empty(&self) -> bool {
        self.packets.is_empty()
    }

    /// Ids in arrival order.
    pub fn ids(&self) -> Vec<i32> {
        self.packets.iter().map(|packet| packet.id).collect()
    }

    /// Make the target hold once `count` packets have been recorded.
    pub fn hold_after(mut self, count: usize) -> Self {
        self.held_after = Some(count);
        self
    }

    pub fn clear(&mut self) {
        self.packets.clear();
    }
}

impl ReplayTarget for RecordingTarget {
    fn on_packet(
        &mut self,
        direction: Direction,
        state: State,
        id: i32,
        body: &[u8],
    ) -> Result<Delivery> {
        if let Some(limit) = self.held_after {
            if self.packets.len() >= limit {
                return Ok(Delivery::Hold);
            }
        }
        self.packets.push(RecordedPacket {
            direction,
            state,
            id,
            body: body.to_vec(),
        });
        Ok(Delivery::Sent)
    }
}

/// A target over our 1.8.9 [`TcpClient`].
///
/// The client's play phase is already logged in and compressed; each packet is
/// written through it as an unknown-id play packet, which preserves the id and
/// payload byte for byte. Only serverbound packets can be injected into a
/// server connection, so clientbound records are dropped (or held, with
/// [`Delivery`]) by the direction filter before they reach this target.
pub struct TcpClientTarget<'a> {
    client: &'a mut TcpClient,
}

impl<'a> TcpClientTarget<'a> {
    pub fn new(client: &'a mut TcpClient) -> Self {
        Self { client }
    }

    pub fn client(&self) -> &TcpClient {
        self.client
    }
}

impl ReplayTarget for TcpClientTarget<'_> {
    fn on_packet(
        &mut self,
        direction: Direction,
        _state: State,
        id: i32,
        body: &[u8],
    ) -> Result<Delivery> {
        if direction != Direction::Serverbound {
            return Ok(Delivery::Dropped);
        }
        let packet = ojbs_proto::Packet::Unknown {
            id,
            payload: body.to_vec(),
        };
        self.client
            .send_packet(&packet)
            .map_err(|err| ReplayError::Format(format!("feed target: {err}")))?;
        Ok(Delivery::Sent)
    }
}

// ---------------------------------------------------------------------------
// Directions
// ---------------------------------------------------------------------------

/// Which directions a feed delivers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DirectionFilter {
    pub serverbound: bool,
    pub clientbound: bool,
}

impl DirectionFilter {
    pub const ALL: Self = Self {
        serverbound: true,
        clientbound: true,
    };
    pub const SERVERBOUND: Self = Self {
        serverbound: true,
        clientbound: false,
    };
    pub const CLIENTBOUND: Self = Self {
        serverbound: false,
        clientbound: true,
    };

    pub fn accepts(&self, direction: Direction) -> bool {
        match direction {
            Direction::Serverbound => self.serverbound,
            Direction::Clientbound => self.clientbound,
        }
    }

    /// Parse `all`, `serverbound`/`c2s`, `clientbound`/`s2c`.
    pub fn parse(value: &str) -> Result<Self> {
        match value.to_ascii_lowercase().as_str() {
            "all" => Ok(Self::ALL),
            "serverbound" | "server" | "c2s" => Ok(Self::SERVERBOUND),
            "clientbound" | "client" | "s2c" => Ok(Self::CLIENTBOUND),
            other => Err(ReplayError::Format(format!(
                "direction {other:?} is not all, serverbound or clientbound"
            ))),
        }
    }

    pub fn as_str(&self) -> &'static str {
        match (self.serverbound, self.clientbound) {
            (true, true) => "all",
            (true, false) => "serverbound",
            (false, true) => "clientbound",
            (false, false) => "none",
        }
    }
}

impl Default for DirectionFilter {
    fn default() -> Self {
        Self::ALL
    }
}

// ---------------------------------------------------------------------------
// Pacing
// ---------------------------------------------------------------------------

/// Performs the wall-clock waits between records.
pub trait Pacer {
    /// Wait `wall_ms` milliseconds (a no-op for zero or negative).
    fn wait(&mut self, wall_ms: i64);
    /// Total milliseconds waited so far.
    fn waited_ms(&self) -> i64;
}

/// The real clock: sleeps.
#[derive(Debug, Clone, Default)]
pub struct RealPacer {
    waited: i64,
}

impl RealPacer {
    pub fn new() -> Self {
        Self::default()
    }
}

impl Pacer for RealPacer {
    fn wait(&mut self, wall_ms: i64) {
        let wall_ms = wall_ms.max(0);
        if wall_ms > 0 {
            std::thread::sleep(std::time::Duration::from_millis(wall_ms as u64));
        }
        self.waited = self.waited.saturating_add(wall_ms);
    }

    fn waited_ms(&self) -> i64 {
        self.waited
    }
}

/// The test clock: records the waits instead of sleeping.
#[derive(Debug, Clone, Default)]
pub struct RecordingPacer {
    waits: Vec<i64>,
}

impl RecordingPacer {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn waits(&self) -> &[i64] {
        &self.waits
    }

    pub fn total_ms(&self) -> i64 {
        self.waits.iter().sum()
    }
}

impl Pacer for RecordingPacer {
    fn wait(&mut self, wall_ms: i64) {
        self.waits.push(wall_ms.max(0));
    }

    fn waited_ms(&self) -> i64 {
        self.total_ms()
    }
}

// ---------------------------------------------------------------------------
// Feeding
// ---------------------------------------------------------------------------

/// How a feed runs.
#[derive(Debug, Clone, PartialEq)]
pub struct FeedConfig {
    /// Playback rate, in `MIN_SPEED..=MAX_SPEED`.
    pub speed: f64,
    /// Which directions reach the target.
    pub directions: DirectionFilter,
    /// Whether to wait on the pacer. `false` runs the same loop unthrottled.
    pub pace: bool,
}

impl FeedConfig {
    pub fn new(speed: f64) -> Self {
        Self {
            speed,
            directions: DirectionFilter::ALL,
            pace: true,
        }
    }

    pub fn directions(mut self, directions: DirectionFilter) -> Self {
        self.directions = directions;
        self
    }

    pub fn pace(mut self, pace: bool) -> Self {
        self.pace = pace;
        self
    }
}

impl Default for FeedConfig {
    fn default() -> Self {
        Self::new(DEFAULT_FEED_SPEED)
    }
}

/// A packet the feed stopped on because its target held.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeldPacket {
    /// Record index in the source stream.
    pub index: usize,
    pub time_ms: i64,
    pub direction: Direction,
    pub state: State,
    pub id: i32,
    pub body_len: usize,
}

/// What one feed run did.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FeedReport {
    /// Records the timeline delivered to the sink (Minecraft carriers only).
    pub packets: usize,
    pub delivered: usize,
    /// Filtered out or refused by the target.
    pub dropped: usize,
    /// Lunar events with no Minecraft packet inside.
    pub lunar_skipped: usize,
    /// Bodies that did not decode as a Minecraft packet.
    pub undecodable: usize,
    /// Set when the target held; the feed stopped on this record.
    pub held: Option<HeldPacket>,
    /// Media time of the playhead at the end.
    pub media_ms: i64,
    /// Wall time the pacer was asked for.
    pub wall_ms: i64,
}

impl FeedReport {
    /// Whether the whole timeline was played.
    pub fn complete(&self) -> bool {
        self.held.is_none()
    }
}

/// Turns timeline events into [`ReplayTarget`] calls.
struct TargetSink<'a, T: ReplayTarget> {
    target: &'a mut T,
    directions: DirectionFilter,
    report: FeedReport,
}

impl<'a, T: ReplayTarget> TargetSink<'a, T> {
    fn new(target: &'a mut T, directions: DirectionFilter) -> Self {
        Self {
            target,
            directions,
            report: FeedReport::default(),
        }
    }

    fn deliver(
        &mut self,
        event: &PlaybackEvent,
        direction: Direction,
        state: State,
        id: i32,
        body: &[u8],
    ) -> Result<()> {
        self.report.packets += 1;
        if !self.directions.accepts(direction) {
            self.report.dropped += 1;
            return Ok(());
        }
        match self.target.on_packet(direction, state, id, body)? {
            Delivery::Sent => self.report.delivered += 1,
            Delivery::Dropped => self.report.dropped += 1,
            Delivery::Hold => {
                self.report.held = Some(HeldPacket {
                    index: event.index,
                    time_ms: event.time_ms,
                    direction,
                    state,
                    id,
                    body_len: body.len(),
                });
            }
        }
        Ok(())
    }
}

impl<T: ReplayTarget> ReplaySink for TargetSink<'_, T> {
    fn on_event(&mut self, event: &PlaybackEvent) -> Result<()> {
        // A held feed stops delivering: the remaining records of the same step
        // stay on the cursor for the next run.
        if self.report.held.is_some() {
            return Ok(());
        }
        if event.class == crate::playback::PacketClass::Lunar {
            self.report.lunar_skipped += 1;
            return Ok(());
        }
        match decode_event(event) {
            Decoded::Packet {
                direction,
                state,
                id,
                body,
            } => self.deliver(event, direction, state, id, body),
            Decoded::Undecodable => {
                self.report.undecodable += 1;
                Ok(())
            }
        }
    }

    fn on_tick(&mut self, _tick: &TickState) -> Result<()> {
        Ok(())
    }
}

enum Decoded<'a> {
    Packet {
        direction: Direction,
        state: State,
        id: i32,
        body: &'a [u8],
    },
    Undecodable,
}

/// Split one timeline record into a Minecraft packet.
fn decode_event(event: &PlaybackEvent) -> Decoded<'_> {
    if event.event == Some("RawNetwork") {
        // Same layout as `decode_raw_network`, but borrowing the payload
        // instead of copying it out of the replay body.
        let mut cursor = ojbs_proto::varint::Cursor::new(&event.body);
        let Ok(id) = cursor.read_varint() else {
            return Decoded::Undecodable;
        };
        let Ok(body) = crate::loader::read_byte_array(&mut cursor) else {
            return Decoded::Undecodable;
        };
        let Ok(direction) = cursor.read_varint() else {
            return Decoded::Undecodable;
        };
        let Ok(state) = cursor.read_varint() else {
            return Decoded::Undecodable;
        };
        return Decoded::Packet {
            direction: direction_from_ordinal(direction),
            state: state_from_ordinal(state),
            id,
            body,
        };
    }
    // Upstream `.mcpr`: the body is already `varint id + payload`.
    match read_varint(&event.body) {
        Ok((id, used)) if used <= event.body.len() => Decoded::Packet {
            direction: Direction::Clientbound,
            state: State::Play,
            id,
            body: &event.body[used..],
        },
        _ => Decoded::Undecodable,
    }
}

/// `RawNetwork` direction ordinal to the wire direction.
///
/// The replay carries MCProtocolLib's `PacketDirection` order
/// (`0 = clientbound, 1 = serverbound`), the opposite of our `Direction`.
pub fn direction_from_ordinal(ordinal: i32) -> Direction {
    match ordinal {
        DIRECTION_SERVERBOUND => Direction::Serverbound,
        _ => Direction::Clientbound,
    }
}

/// `RawNetwork` state ordinal (`HANDSHAKING, STATUS, LOGIN, PLAY`) to `State`.
pub fn state_from_ordinal(ordinal: i32) -> State {
    match ordinal {
        0 => State::Handshake,
        1 => State::Status,
        2 => State::Login,
        _ => State::Play,
    }
}

/// The wire id of a `RawNetwork` body, without copying the payload.
pub fn raw_network_id(body: &[u8]) -> Option<i32> {
    decode_raw_network(body).ok().map(|packet| packet.packet_id)
}

/// Whether a body is the `RawNetwork` carrier for a given direction and state.
pub fn is_raw_network(body: &[u8], direction: Direction, state: State) -> bool {
    match decode_raw_network(body) {
        Ok(packet) => {
            direction_from_ordinal(packet.direction) == direction
                && state_from_ordinal(packet.state) == state
        }
        Err(_) => false,
    }
}

/// The direction ordinal a `Direction` is stored as.
pub fn direction_ordinal(direction: Direction) -> i32 {
    match direction {
        Direction::Clientbound => DIRECTION_CLIENTBOUND,
        Direction::Serverbound => DIRECTION_SERVERBOUND,
    }
}

/// The state ordinal a `State` is stored as.
pub fn state_ordinal(state: State) -> i32 {
    match state {
        State::Handshake => 0,
        State::Status => 1,
        State::Login => 2,
        State::Play => STATE_PLAY,
    }
}

/// Wall milliseconds for a media delta at `speed`, never zero when media moved.
fn wall_delta(media_ms: i64, speed: f64) -> i64 {
    if media_ms <= 0 {
        // Records sharing a timestamp still need one step to be delivered.
        return 1;
    }
    (((media_ms as f64) / speed).ceil() as i64).max(1)
}

/// Play `state` into `target`, pacing with `pacer`.
///
/// The state is played from its current playhead and speed is set from
/// `config`. Records are delivered in timeline order; the loop stops early
/// only when the target holds or errors. The cursor is left on the held record.
pub fn feed_playback<T: ReplayTarget, P: Pacer>(
    state: &mut PlaybackState,
    target: &mut T,
    pacer: &mut P,
    config: &FeedConfig,
) -> Result<FeedReport> {
    state.set_speed(config.speed)?;
    state.play();

    let mut sink = TargetSink::new(target, config.directions);
    while state.cursor() < state.events().len() {
        let next_time = state.events()[state.cursor()].time_ms;
        let needed = next_time - state.position_ms();
        let wall = wall_delta(needed, state.speed());
        if config.pace {
            pacer.wait(wall);
        } else {
            pacer.wait(0);
        }
        state.step(wall, &mut sink)?;
        if let Some(held) = &sink.report.held {
            // `step` advances the cursor before delivering; put it back on the
            // held record so a resumed feed does not lose it.
            if let Some(position) = state.events().iter().position(|event| event.index == held.index)
            {
                state.set_cursor(position);
            }
            break;
        }
    }

    let mut report = sink.report;
    report.media_ms = state.position_ms();
    report.wall_ms = pacer.waited_ms();
    Ok(report)
}

/// Open `replay` and feed its Minecraft packets in real time.
pub fn feed_replay<T: ReplayTarget, P: Pacer>(
    replay: &crate::reader::Replay,
    target: &mut T,
    pacer: &mut P,
    config: &FeedConfig,
) -> Result<FeedReport> {
    let mut state = PlaybackState::from_replay_with(replay, crate::playback::EventFilter::RAW_ONLY)?;
    feed_playback(&mut state, target, pacer, config)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::playback::{EventFilter, SnapshotPoint};
    use crate::reader::ReplayPacket;

    fn packet(index: usize, time: i64, id: i32, body: Vec<u8>) -> ReplayPacket {
        ReplayPacket {
            index,
            time_ms: Some(time),
            packet_id: id,
            event: crate::registry::lookup(id).map(|info| info.name),
            body_len: body.len(),
            body,
        }
    }

    fn raw(id: i32, data: &[u8], direction: i32) -> Vec<u8> {
        crate::loader::encode_raw_network(&crate::loader::RawNetworkPacket {
            packet_id: id,
            data: data.to_vec(),
            direction,
            state: STATE_PLAY,
        })
    }

    fn state() -> PlaybackState {
        PlaybackState::from_packets(
            vec![
                packet(0, 0, crate::registry::RAW_NETWORK, raw(0x01, b"one", DIRECTION_CLIENTBOUND)),
                packet(1, 100, crate::registry::RAW_NETWORK, raw(0x02, b"two", DIRECTION_SERVERBOUND)),
                packet(2, 300, crate::registry::RAW_NETWORK, raw(0x03, b"three", DIRECTION_CLIENTBOUND)),
            ],
            vec![SnapshotPoint {
                id: "0".into(),
                time_ms: 0,
            }],
            EventFilter::RAW_ONLY,
        )
        .with_duration(400)
    }

    #[test]
    fn ordinals_map_to_wire_directions_and_states() {
        assert_eq!(direction_from_ordinal(0), Direction::Clientbound);
        assert_eq!(direction_from_ordinal(1), Direction::Serverbound);
        assert_eq!(direction_from_ordinal(9), Direction::Clientbound);
        assert_eq!(state_from_ordinal(0), State::Handshake);
        assert_eq!(state_from_ordinal(2), State::Login);
        assert_eq!(state_from_ordinal(3), State::Play);
        assert_eq!(state_from_ordinal(7), State::Play);
        assert_eq!(direction_ordinal(Direction::Serverbound), 1);
        assert_eq!(state_ordinal(State::Play), 3);
    }

    #[test]
    fn real_time_pacing_waits_before_each_record_at_speed() {
        let mut slow = state();
        let mut target = RecordingTarget::new();
        let mut pacer = RecordingPacer::new();
        let report = feed_playback(
            &mut slow,
            &mut target,
            &mut pacer,
            &FeedConfig::new(1.0),
        )
        .unwrap();
        assert_eq!(target.ids(), vec![0x01, 0x02, 0x03]);
        assert_eq!(report.delivered, 3);
        assert_eq!(report.dropped, 0);
        assert_eq!(report.wall_ms, 300);
        // The first record needs one step (to 1 ms); then 99, then 200.
        assert_eq!(pacer.waits(), &[1, 99, 200]);
        assert!(report.complete());

        // Twice the speed halves the media waits.
        let mut faster = state();
        let mut pacer = RecordingPacer::new();
        let mut target = RecordingTarget::new();
        feed_playback(&mut faster, &mut target, &mut pacer, &FeedConfig::new(2.0)).unwrap();
        assert_eq!(pacer.waits(), &[1, 49, 100]);
        assert_eq!(pacer.total_ms(), 150);
    }

    #[test]
    fn direction_filter_drops_before_the_target() {
        let mut state = state();
        let mut target = RecordingTarget::new();
        let mut pacer = RecordingPacer::new();
        let config = FeedConfig::new(1.0).directions(DirectionFilter::SERVERBOUND);
        let report = feed_playback(&mut state, &mut target, &mut pacer, &config).unwrap();
        assert_eq!(target.ids(), vec![0x02]);
        assert_eq!(report.packets, 3);
        assert_eq!(report.delivered, 1);
        assert_eq!(report.dropped, 2);
        assert!(target
            .packets()
            .iter()
            .all(|packet| packet.direction == Direction::Serverbound));
    }

    #[test]
    fn hold_stops_the_feed_on_the_record() {
        let mut state = state();
        let mut target = RecordingTarget::new().hold_after(1);
        let mut pacer = RecordingPacer::new();
        let report = feed_playback(&mut state, &mut target, &mut pacer, &FeedConfig::new(1.0))
            .unwrap();
        assert_eq!(target.ids(), vec![0x01]);
        let held = report.held.as_ref().expect("held record");
        assert_eq!(held.index, 1);
        assert_eq!(held.id, 0x02);
        assert_eq!(held.time_ms, 100);
        assert!(!report.complete());
        // The cursor is on the held record, ready to resume.
        assert_eq!(state.cursor(), 1);
    }

    #[test]
    fn unthrottled_feed_does_not_wait() {
        let mut state = state();
        let mut target = RecordingTarget::new();
        let mut pacer = RecordingPacer::new();
        let report =
            feed_playback(&mut state, &mut target, &mut pacer, &FeedConfig::new(1.0).pace(false))
                .unwrap();
        assert_eq!(target.len(), 3);
        assert_eq!(pacer.waits(), &[0, 0, 0]);
        assert_eq!(report.wall_ms, 0);
    }

    #[test]
    fn lunar_events_are_skipped_not_delivered() {
        let mut state = PlaybackState::from_packets(
            vec![
                packet(0, 0, crate::registry::TICK_MARKER, vec![0, 0, 0, 0]),
                packet(1, 10, crate::registry::RAW_NETWORK, raw(0x01, b"x", DIRECTION_SERVERBOUND)),
            ],
            Vec::new(),
            EventFilter::ALL,
        );
        let mut target = RecordingTarget::new();
        let mut pacer = RecordingPacer::new();
        let report = feed_playback(&mut state, &mut target, &mut pacer, &FeedConfig::default())
            .unwrap();
        assert_eq!(target.ids(), vec![0x01]);
        assert_eq!(report.lunar_skipped, 1);
        assert_eq!(report.delivered, 1);
    }

    #[test]
    fn undecodable_bodies_are_counted_and_skipped() {
        let mut state = PlaybackState::from_packets(
            vec![
                packet(0, 0, crate::registry::RAW_NETWORK, vec![0xff]),
                packet(1, 10, crate::registry::RAW_NETWORK, raw(0x05, b"ok", DIRECTION_SERVERBOUND)),
            ],
            Vec::new(),
            EventFilter::RAW_ONLY,
        );
        let mut target = RecordingTarget::new();
        let mut pacer = RecordingPacer::new();
        let report = feed_playback(&mut state, &mut target, &mut pacer, &FeedConfig::default())
            .unwrap();
        assert_eq!(report.undecodable, 1);
        assert_eq!(target.ids(), vec![0x05]);
    }

    #[test]
    fn upstream_bodies_default_to_clientbound_play() {
        let mut state = PlaybackState::from_packets(
            vec![ReplayPacket {
                index: 0,
                time_ms: Some(0),
                packet_id: 0x26,
                event: None,
                body_len: 3,
                body: vec![0x26, 0xaa, 0xbb],
            }],
            Vec::new(),
            EventFilter::RAW_ONLY,
        );
        let mut target = RecordingTarget::new();
        let mut pacer = RecordingPacer::new();
        feed_playback(&mut state, &mut target, &mut pacer, &FeedConfig::default()).unwrap();
        assert_eq!(
            target.packets(),
            &[RecordedPacket {
                direction: Direction::Clientbound,
                state: State::Play,
                id: 0x26,
                body: vec![0xaa, 0xbb],
            }]
        );
    }

    #[test]
    fn direction_filter_parses_and_reports() {
        assert_eq!(DirectionFilter::parse("ALL").unwrap(), DirectionFilter::ALL);
        assert_eq!(DirectionFilter::parse("c2s").unwrap(), DirectionFilter::SERVERBOUND);
        assert_eq!(DirectionFilter::parse("s2c").unwrap(), DirectionFilter::CLIENTBOUND);
        assert!(DirectionFilter::parse("sideways").is_err());
        assert_eq!(DirectionFilter::SERVERBOUND.as_str(), "serverbound");
    }
}
