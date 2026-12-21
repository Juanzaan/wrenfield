//! Playback: the packet stream as a timeline.
//!
//! A [`PlaybackState`] owns the normalized event timeline of one replay. The
//! stream is read once, timestamps are made usable (missing ones inherit the
//! last known time, negative ones clamp to zero, records are stably sorted by
//! time), and from then on the state answers the questions a player asks:
//! where am I, what is next, how fast, and what does the world look like at
//! this instant.
//!
//! Time is split in two:
//!
//! - **media time** - milliseconds on the recording's own timeline, what
//!   [`PlaybackState::position_ms`] reports and what events are stamped with;
//! - **wall time** - milliseconds the consumer actually waited. `step` converts
//!   one into the other through [`PlaybackState::speed`].
//!
//! Between two records the state interpolates: [`TickState`] carries the record
//! before the playhead, the record after it and the fraction between them, so a
//! renderer can blend positions instead of snapping on every packet.
//!
//! Seeking is the reverse move. [`PlaybackState::seek`] clamps to the recording
//! length, drops the playhead after the target instant and selects the newest
//! snapshot at or before it - the keyframe a consumer restores before replaying
//! the gap forward (the selection reports that gap in milliseconds).
//!
//! Consumers implement [`ReplaySink`]: the game drives one to apply events, a
//! test drives one to assert the order. `Vec<PlaybackEvent>` is a sink already.

use crate::error::{ReplayError, Result};
use crate::reader::{Replay, ReplayPacket};
use crate::registry::{self, EventKind};

/// Slowest playback rate.
pub const MIN_SPEED: f64 = 0.25;
/// Fastest playback rate.
pub const MAX_SPEED: f64 = 4.0;
/// Rate when none is chosen.
pub const DEFAULT_SPEED: f64 = 1.0;
/// One Minecraft server tick.
pub const TICK_MS: i64 = 50;

// ---------------------------------------------------------------------------
// Events
// ---------------------------------------------------------------------------

/// Which half of the registry an event belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PacketClass {
    /// A Minecraft packet carrier: `RawNetwork`, or any upstream `.mcpr` record
    /// (upstream ids are ReplayStudio's and carry no Lunar event name).
    RawNetwork,
    /// A Lunar client event from the group-0 registry: HUD, input, transform,
    /// snapshot boundary, tick marker.
    Lunar,
}

impl PacketClass {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::RawNetwork => "raw-network",
            Self::Lunar => "lunar",
        }
    }
}

impl std::fmt::Display for PacketClass {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

/// One record on the timeline, timestamp normalized.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlaybackEvent {
    /// Record index in the source stream, kept across the timeline sort.
    pub index: usize,
    /// Media time in milliseconds.
    pub time_ms: i64,
    pub packet_id: i32,
    /// Lunar registry name, when the id resolves.
    pub event: Option<&'static str>,
    pub kind: Option<EventKind>,
    pub class: PacketClass,
    pub body_len: usize,
    pub body: Vec<u8>,
}

impl PlaybackEvent {
    /// Normalize one source record at `time_ms`.
    pub fn from_packet(packet: ReplayPacket, time_ms: i64) -> Self {
        // The named `RawNetwork` carrier and every upstream record (no Lunar
        // event name) are Minecraft packets; the rest are Lunar client events.
        let class = match packet.event {
            Some("RawNetwork") | None => PacketClass::RawNetwork,
            Some(_) => PacketClass::Lunar,
        };
        let kind = registry::lookup(packet.packet_id).map(|info| info.kind);
        Self {
            index: packet.index,
            time_ms,
            packet_id: packet.packet_id,
            event: packet.event,
            kind,
            class,
            body_len: packet.body_len,
            body: packet.body,
        }
    }
}

/// Which classes a consumer wants delivered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EventFilter {
    pub raw_network: bool,
    pub lunar_events: bool,
}

impl EventFilter {
    /// Everything.
    pub const ALL: Self = Self {
        raw_network: true,
        lunar_events: true,
    };
    /// Minecraft packets only.
    pub const RAW_ONLY: Self = Self {
        raw_network: true,
        lunar_events: false,
    };
    /// Lunar events only.
    pub const LUNAR_ONLY: Self = Self {
        raw_network: false,
        lunar_events: true,
    };

    pub fn accepts(&self, event: &PlaybackEvent) -> bool {
        match event.class {
            PacketClass::RawNetwork => self.raw_network,
            PacketClass::Lunar => self.lunar_events,
        }
    }

    pub fn is_all(&self) -> bool {
        *self == Self::ALL
    }

    pub fn is_empty(&self) -> bool {
        !self.raw_network && !self.lunar_events
    }
}

impl Default for EventFilter {
    fn default() -> Self {
        Self::ALL
    }
}

// ---------------------------------------------------------------------------
// Snapshots
// ---------------------------------------------------------------------------

/// One keyframe stream and the media time it belongs to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SnapshotPoint {
    /// Stream id: the `snapshots/<id>/packets.dat` directory name.
    pub id: String,
    pub time_ms: i64,
}

/// Keyframes a replay offers, in time order.
///
/// Rewind snapshot streams come first: the metadata map key is the snapshot
/// time in milliseconds; when it is not a number the per-snapshot `timestamp`
/// is used, and a snapshot with neither is pinned at zero rather than dropped.
///
/// Upstream `.mcpr` recordings have no snapshot streams, so their only
/// keyframes are markers named `KEYFRAME` - the same points, mapped by time.
/// A Rewind recording can carry those markers too; a marker whose time already
/// has a stream is not duplicated.
pub fn snapshots_from_replay(replay: &Replay) -> Vec<SnapshotPoint> {
    let mut out: Vec<SnapshotPoint> = replay
        .rewind
        .as_ref()
        .map(|meta| {
            meta.snapshots
                .iter()
                .map(|(id, data)| SnapshotPoint {
                    id: id.clone(),
                    time_ms: id.parse::<i64>().ok().or(data.timestamp).unwrap_or(0).max(0),
                })
                .collect()
        })
        .unwrap_or_default();
    for time_ms in crate::snapshot::keyframe_times(&replay.markers) {
        if !out.iter().any(|point| point.time_ms == time_ms) {
            out.push(SnapshotPoint {
                id: time_ms.to_string(),
                time_ms,
            });
        }
    }
    out.sort_by(|a, b| a.time_ms.cmp(&b.time_ms).then_with(|| a.id.cmp(&b.id)));
    out
}

/// The snapshot a seek would restore, and the gap it leaves.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SnapshotSelection {
    /// Stream id to load through [`Replay::snapshot_packets`].
    pub id: String,
    /// Media time of the keyframe.
    pub snapshot_ms: i64,
    /// Where the playhead was asked to land (clamped to the recording).
    pub target_ms: i64,
    /// `target_ms - snapshot_ms`: media time to replay forward after restoring.
    pub gap_ms: i64,
}

// ---------------------------------------------------------------------------
// Interpolation
// ---------------------------------------------------------------------------

/// The playhead between two records.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TickState {
    /// Playhead, clamped to the recording.
    pub time_ms: i64,
    /// `time_ms / 50`, the server tick the playhead is in.
    pub tick: i64,
    /// Timestamp of the last record at or before the playhead (0 if none).
    pub from_ms: i64,
    /// Timestamp of the next record, when one follows.
    pub to_ms: Option<i64>,
    /// Position between `from_ms` and `to_ms`, `0.0..=1.0`. Zero when the two
    /// records share a timestamp or nothing follows.
    pub fraction: f64,
}

impl TickState {
    /// Linear blend between the surrounding timestamps.
    pub fn interpolate(&self) -> f64 {
        match self.to_ms {
            Some(to) => self.from_ms as f64 + (to - self.from_ms) as f64 * self.fraction,
            None => self.from_ms as f64,
        }
    }
}

// ---------------------------------------------------------------------------
// Sink
// ---------------------------------------------------------------------------

/// A consumer of the timeline: a game applying packets, or a test recording
/// what came out in what order.
pub trait ReplaySink {
    /// One event that passed the filter, in timeline order.
    fn on_event(&mut self, event: &PlaybackEvent) -> Result<()>;
    /// The playhead after each step, interpolated between records.
    fn on_tick(&mut self, _tick: &TickState) -> Result<()> {
        Ok(())
    }
    /// A seek selected a keyframe to restore.
    fn on_snapshot(&mut self, _selection: &SnapshotSelection) -> Result<()> {
        Ok(())
    }
}

impl ReplaySink for Vec<PlaybackEvent> {
    fn on_event(&mut self, event: &PlaybackEvent) -> Result<()> {
        self.push(event.clone());
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// State
// ---------------------------------------------------------------------------

/// What normalization had to fix while reading the stream.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PlaybackStats {
    pub records: usize,
    /// Records with no timestamp at all (a Rewind stream before its first
    /// `TickMarker`); they inherit the last known time.
    pub missing_timestamps: usize,
    /// Records stamped before zero; they clamp to zero.
    pub negative_timestamps: usize,
    /// Records stamped before the record that preceded them in the stream.
    pub out_of_order: usize,
}

impl PlaybackStats {
    /// Missing plus negative: the timestamps that could not be taken verbatim.
    pub fn malformed(&self) -> usize {
        self.missing_timestamps + self.negative_timestamps
    }
}

/// One `step`'s account of what moved.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StepReport {
    pub from_ms: i64,
    pub to_ms: i64,
    /// Events delivered to the sink (the filter may have dropped more).
    pub emitted: usize,
    pub tick: TickState,
}

/// A replay timeline with a playhead, a speed and a filter.
#[derive(Debug, Clone)]
pub struct PlaybackState {
    events: Vec<PlaybackEvent>,
    snapshots: Vec<SnapshotPoint>,
    filter: EventFilter,
    speed: f64,
    playing: bool,
    position_ms: i64,
    cursor: usize,
    duration_ms: i64,
    stats: PlaybackStats,
}

impl PlaybackState {
    /// Normalize a packet stream. The stream is taken in file order; missing
    /// timestamps inherit the last known one, negatives clamp to zero, and the
    /// result is stably sorted by time so equal stamps keep file order.
    pub fn from_packets(
        packets: impl IntoIterator<Item = ReplayPacket>,
        snapshots: Vec<SnapshotPoint>,
        filter: EventFilter,
    ) -> Self {
        let mut events = Vec::new();
        let mut stats = PlaybackStats::default();
        let mut last_time = 0i64;

        for packet in packets {
            let time_ms = match packet.time_ms {
                Some(time) if time >= 0 => time,
                Some(_) => {
                    stats.negative_timestamps += 1;
                    0
                }
                None => {
                    stats.missing_timestamps += 1;
                    last_time
                }
            };
            if time_ms < last_time {
                stats.out_of_order += 1;
            }
            last_time = time_ms;
            events.push(PlaybackEvent::from_packet(packet, time_ms));
        }
        stats.records = events.len();

        // Stable: records sharing a timestamp stay in file order.
        events.sort_by_key(|event| event.time_ms);

        let mut snapshots = snapshots;
        snapshots.sort_by(|a, b| a.time_ms.cmp(&b.time_ms).then_with(|| a.id.cmp(&b.id)));

        let duration_ms = events.last().map(|event| event.time_ms).unwrap_or(0);
        Self {
            events,
            snapshots,
            filter,
            speed: DEFAULT_SPEED,
            playing: false,
            position_ms: 0,
            cursor: 0,
            duration_ms,
            stats,
        }
    }

    /// A replay's main stream and snapshot table.
    pub fn from_replay(replay: &Replay) -> Result<Self> {
        Self::from_replay_with(replay, EventFilter::ALL)
    }

    /// Same, with a filter.
    pub fn from_replay_with(replay: &Replay, filter: EventFilter) -> Result<Self> {
        let packets = replay.packets()?.collect::<Result<Vec<_>>>()?;
        let snapshots = snapshots_from_replay(replay);
        // The declared duration can run past the last record (a recording cut
        // on a quiet tick); seeking should still reach it.
        let declared = replay.duration_ms()?.max(0);
        Ok(Self::from_packets(packets, snapshots, filter).with_duration(declared))
    }

    /// Extend the timeline to `duration_ms` when the last record is earlier.
    pub fn with_duration(mut self, duration_ms: i64) -> Self {
        self.duration_ms = self.duration_ms.max(duration_ms.max(0));
        self
    }

    // -- inspection ---------------------------------------------------------

    /// Events in timeline order.
    pub fn events(&self) -> &[PlaybackEvent] {
        &self.events
    }

    pub fn snapshots(&self) -> &[SnapshotPoint] {
        &self.snapshots
    }

    pub fn stats(&self) -> PlaybackStats {
        self.stats
    }

    pub fn filter(&self) -> EventFilter {
        self.filter
    }

    pub fn set_filter(&mut self, filter: EventFilter) {
        self.filter = filter;
    }

    pub fn speed(&self) -> f64 {
        self.speed
    }

    /// Set the rate, in `0.25..=4.0`. Rejects NaN, infinities and anything out
    /// of range instead of silently clamping.
    pub fn set_speed(&mut self, speed: f64) -> Result<f64> {
        if !speed.is_finite() || !(MIN_SPEED..=MAX_SPEED).contains(&speed) {
            return Err(ReplayError::Format(format!(
                "speed {speed} is outside {MIN_SPEED}..={MAX_SPEED}"
            )));
        }
        self.speed = speed;
        Ok(speed)
    }

    pub fn is_playing(&self) -> bool {
        self.playing
    }

    pub fn play(&mut self) {
        self.playing = true;
    }

    pub fn pause(&mut self) {
        self.playing = false;
    }

    pub fn toggle(&mut self) -> bool {
        self.playing = !self.playing;
        self.playing
    }

    /// Media time of the playhead.
    pub fn position_ms(&self) -> i64 {
        self.position_ms
    }

    /// Length of the timeline.
    pub fn duration_ms(&self) -> i64 {
        self.duration_ms
    }

    /// Index of the next event `step` may deliver.
    pub fn cursor(&self) -> usize {
        self.cursor
    }

    /// Place the delivery cursor at `cursor`, clamped to the timeline.
    ///
    /// `step` moves the cursor past each record it hands to the sink, so a
    /// consumer that stopped mid-step (a held feed) uses this to put the
    /// cursor back on the first record it did not deliver.
    pub fn set_cursor(&mut self, cursor: usize) -> usize {
        self.cursor = cursor.min(self.events.len());
        self.cursor
    }

    /// Milliseconds left on the timeline.
    pub fn remaining_ms(&self) -> i64 {
        (self.duration_ms - self.position_ms).max(0)
    }

    /// `0.0..=1.0`.
    pub fn progress(&self) -> f64 {
        if self.duration_ms <= 0 {
            return 0.0;
        }
        self.position_ms as f64 / self.duration_ms as f64
    }

    /// Media milliseconds as wall milliseconds at the current speed.
    pub fn wall_time_ms(&self, media_ms: i64) -> i64 {
        ((media_ms as f64) / self.speed).round() as i64
    }

    /// Events inside `[from_ms, to_ms]`, timeline order, filter not applied.
    pub fn window(&self, from_ms: i64, to_ms: i64) -> impl Iterator<Item = &PlaybackEvent> + '_ {
        let from = from_ms.max(0);
        self.events
            .iter()
            .filter(move |event| event.time_ms >= from && event.time_ms <= to_ms)
    }

    // -- seeking ------------------------------------------------------------

    /// The snapshot a seek to `target_ms` restores: the newest one at or before
    /// the target.
    pub fn snapshot_at(&self, target_ms: i64) -> Option<SnapshotSelection> {
        let target = target_ms.clamp(0, self.duration_ms);
        self.snapshots
            .iter()
            .rev()
            .find(|snapshot| snapshot.time_ms <= target)
            .map(|snapshot| SnapshotSelection {
                id: snapshot.id.clone(),
                snapshot_ms: snapshot.time_ms,
                target_ms: target,
                gap_ms: target - snapshot.time_ms,
            })
    }

    /// Move the playhead to `target_ms` (clamped to the recording).
    ///
    /// The cursor lands after the target instant: events stamped exactly at
    /// the target are treated as already applied, matching the snapshot
    /// keyframe semantics. Returns the snapshot a consumer should restore
    /// before replaying the gap forward.
    pub fn seek(&mut self, target_ms: i64) -> Option<SnapshotSelection> {
        self.position_ms = target_ms.clamp(0, self.duration_ms);
        self.cursor = self
            .events
            .partition_point(|event| event.time_ms <= self.position_ms);
        self.snapshot_at(self.position_ms)
    }

    /// Seek and hand the selection to the sink's `on_snapshot`.
    pub fn seek_with(
        &mut self,
        target_ms: i64,
        sink: &mut impl ReplaySink,
    ) -> Result<Option<SnapshotSelection>> {
        let selection = self.seek(target_ms);
        if let Some(selection) = &selection {
            sink.on_snapshot(selection)?;
        }
        Ok(selection)
    }

    // -- interpolation ------------------------------------------------------

    /// The playhead between records at `time_ms`.
    pub fn tick_at(&self, time_ms: i64) -> TickState {
        let time_ms = time_ms.clamp(0, self.duration_ms);
        let next = self.events.partition_point(|event| event.time_ms <= time_ms);
        let from_ms = if next == 0 {
            0
        } else {
            self.events[next - 1].time_ms
        };
        let to_ms = self.events.get(next).map(|event| event.time_ms);
        let fraction = match to_ms {
            Some(to) if to > from_ms => (time_ms - from_ms) as f64 / (to - from_ms) as f64,
            _ => 0.0,
        };
        TickState {
            time_ms,
            tick: time_ms / TICK_MS,
            from_ms,
            to_ms,
            fraction,
        }
    }

    // -- stepping -----------------------------------------------------------

    /// Advance by `wall_delta_ms` of real time, scaled by the speed.
    ///
    /// Does nothing while paused or when the delta is not positive (seeking is
    /// the way backwards). Delivers every event at or before the new playhead
    /// that the filter accepts, then reports the interpolated tick.
    pub fn step(&mut self, wall_delta_ms: i64, sink: &mut impl ReplaySink) -> Result<StepReport> {
        let from_ms = self.position_ms;
        if !self.playing || wall_delta_ms <= 0 {
            let tick = self.tick_at(from_ms);
            sink.on_tick(&tick)?;
            return Ok(StepReport {
                from_ms,
                to_ms: from_ms,
                emitted: 0,
                tick,
            });
        }

        let media_delta = ((wall_delta_ms as f64) * self.speed).round() as i64;
        let to_ms = from_ms.saturating_add(media_delta).min(self.duration_ms);
        self.position_ms = to_ms;

        let mut emitted = 0;
        while self.cursor < self.events.len() && self.events[self.cursor].time_ms <= to_ms {
            let event = &self.events[self.cursor];
            self.cursor += 1;
            if self.filter.accepts(event) {
                sink.on_event(event)?;
                emitted += 1;
            }
        }

        let tick = self.tick_at(to_ms);
        sink.on_tick(&tick)?;
        Ok(StepReport {
            from_ms,
            to_ms,
            emitted,
            tick,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn packet(index: usize, time: Option<i64>, id: i32) -> ReplayPacket {
        ReplayPacket {
            index,
            time_ms: time,
            packet_id: id,
            event: registry::lookup(id).map(|info| info.name),
            body_len: 2,
            body: vec![index as u8, 0],
        }
    }

    fn state() -> PlaybackState {
        PlaybackState::from_packets(
            vec![
                packet(0, Some(0), 1),
                packet(1, Some(100), 1),
                packet(2, Some(200), 2),
            ],
            vec![
                SnapshotPoint {
                    id: "0".into(),
                    time_ms: 0,
                },
                SnapshotPoint {
                    id: "100".into(),
                    time_ms: 100,
                },
                SnapshotPoint {
                    id: "2000".into(),
                    time_ms: 2000,
                },
            ],
            EventFilter::ALL,
        )
        .with_duration(3000)
    }

    #[derive(Default)]
    struct RecordingSink {
        events: Vec<usize>,
        ticks: Vec<TickState>,
        snapshots: Vec<String>,
    }

    impl ReplaySink for RecordingSink {
        fn on_event(&mut self, event: &PlaybackEvent) -> Result<()> {
            self.events.push(event.index);
            Ok(())
        }

        fn on_tick(&mut self, tick: &TickState) -> Result<()> {
            self.ticks.push(*tick);
            Ok(())
        }

        fn on_snapshot(&mut self, selection: &SnapshotSelection) -> Result<()> {
            self.snapshots.push(selection.id.clone());
            Ok(())
        }
    }

    #[test]
    fn records_are_stably_sorted_and_disorder_is_counted() {
        let state = PlaybackState::from_packets(
            vec![
                packet(0, Some(50), 1),
                packet(1, Some(10), 2),
                packet(2, Some(50), 1),
                packet(3, Some(0), 2),
            ],
            Vec::new(),
            EventFilter::ALL,
        );
        let times: Vec<i64> = state.events().iter().map(|event| event.time_ms).collect();
        assert_eq!(times, vec![0, 10, 50, 50]);
        // Equal stamps keep file order.
        let equal: Vec<usize> = state
            .events()
            .iter()
            .filter(|event| event.time_ms == 50)
            .map(|event| event.index)
            .collect();
        assert_eq!(equal, vec![0, 2]);
        assert_eq!(state.stats().out_of_order, 2);
        assert_eq!(state.duration_ms(), 50);
    }

    #[test]
    fn missing_and_negative_timestamps_are_normalised() {
        let state = PlaybackState::from_packets(
            vec![
                packet(0, Some(10), 1),
                packet(1, None, 1),
                packet(2, None, 1),
                packet(3, Some(-5), 2),
                packet(4, Some(20), 1),
            ],
            Vec::new(),
            EventFilter::ALL,
        );
        let times: Vec<i64> = state.events().iter().map(|event| event.time_ms).collect();
        assert_eq!(times, vec![0, 10, 10, 10, 20]);
        let stats = state.stats();
        assert_eq!(stats.records, 5);
        assert_eq!(stats.missing_timestamps, 2);
        assert_eq!(stats.negative_timestamps, 1);
        assert_eq!(stats.malformed(), 3);
        assert_eq!(stats.out_of_order, 1);
    }

    #[test]
    fn speed_scales_wall_time_and_stays_in_range() {
        let mut state = state();
        state.play();

        state.set_speed(2.0).unwrap();
        state.step(100, &mut RecordingSink::default()).unwrap();
        assert_eq!(state.position_ms(), 200);

        state.set_speed(0.5).unwrap();
        state.step(100, &mut RecordingSink::default()).unwrap();
        assert_eq!(state.position_ms(), 250);

        state.set_speed(0.25).unwrap();
        state.step(100, &mut RecordingSink::default()).unwrap();
        assert_eq!(state.position_ms(), 275);

        state.set_speed(4.0).unwrap();
        state.step(100, &mut RecordingSink::default()).unwrap();
        assert_eq!(state.position_ms(), 675);
        assert_eq!(state.wall_time_ms(400), 100);

        assert!(state.set_speed(0.1).is_err());
        assert!(state.set_speed(4.5).is_err());
        assert!(state.set_speed(f64::NAN).is_err());
        assert!(state.set_speed(f64::INFINITY).is_err());
        assert_eq!(state.speed(), 4.0);
    }

    #[test]
    fn seek_lands_before_after_and_inside_a_tick() {
        let mut state = state();

        // Before the first record.
        assert_eq!(state.seek(50).unwrap().id, "0");
        assert_eq!(state.seek(50).unwrap().gap_ms, 50);
        assert_eq!(state.position_ms(), 50);
        // The record at 0 is behind the playhead now.
        assert_eq!(state.cursor(), 1);

        // Inside a tick, between the 100 and 200 records.
        state.seek(150);
        assert_eq!(state.position_ms(), 150);
        assert_eq!(state.cursor(), 2);
        let tick = state.tick_at(150);
        assert_eq!(tick.tick, 3);
        assert_eq!(tick.from_ms, 100);
        assert_eq!(tick.to_ms, Some(200));
        assert_eq!(tick.fraction, 0.5);
        assert_eq!(tick.interpolate(), 150.0);

        // Exactly on a record: it counts as applied.
        state.seek(200);
        assert_eq!(state.cursor(), 3);

        // After the end: clamped to the recording length.
        state.seek(10_000);
        assert_eq!(state.position_ms(), 3000);
        assert_eq!(state.cursor(), 3);
        assert_eq!(state.remaining_ms(), 0);
        assert_eq!(state.progress(), 1.0);

        // Negative: clamped to the start, where the 0 record counts as applied.
        state.seek(-5);
        assert_eq!(state.position_ms(), 0);
        assert_eq!(state.cursor(), 1);
    }

    #[test]
    fn seek_selects_the_newest_snapshot_at_or_before_the_target() {
        let mut state = state();

        let selection = state.seek(500).unwrap();
        assert_eq!(selection.id, "100");
        assert_eq!(selection.snapshot_ms, 100);
        assert_eq!(selection.target_ms, 500);
        assert_eq!(selection.gap_ms, 400);

        assert_eq!(state.seek(0).unwrap().id, "0");
        assert_eq!(state.seek(100).unwrap().id, "100");
        assert_eq!(state.seek(100).unwrap().gap_ms, 0);
        assert_eq!(state.seek(2500).unwrap().id, "2000");
        assert_eq!(state.seek(2500).unwrap().gap_ms, 500);

        // Past the declared duration the snapshot is still the latest one.
        let selection = state.seek(5000).unwrap();
        assert_eq!(selection.target_ms, 3000);
        assert_eq!(selection.id, "2000");
        assert_eq!(selection.gap_ms, 1000);

        // Nothing at or before the target.
        let mut early = PlaybackState::from_packets(
            vec![packet(0, Some(0), 1)],
            vec![SnapshotPoint {
                id: "1000".into(),
                time_ms: 1000,
            }],
            EventFilter::ALL,
        );
        assert!(early.seek(500).is_none());
    }

    #[test]
    fn seek_notifies_the_sink_only_when_a_snapshot_is_selected() {
        let mut state = state();
        let mut sink = RecordingSink::default();
        assert!(state.seek_with(1500, &mut sink).unwrap().is_some());
        assert_eq!(sink.snapshots, vec!["100"]);
        state.seek_with(0, &mut sink).unwrap();
        assert_eq!(sink.snapshots, vec!["100", "0"]);
    }

    #[test]
    fn filters_split_raw_network_from_lunar_events() {
        let base = vec![
            packet(0, Some(0), 1),  // RawNetwork
            packet(1, Some(10), 2), // Position
            packet(2, Some(20), 0), // TickMarker
            packet(3, Some(30), 1), // RawNetwork
        ];

        for (filter, expected) in [
            (EventFilter::ALL, vec![0, 1, 2, 3]),
            (EventFilter::RAW_ONLY, vec![0, 3]),
            (EventFilter::LUNAR_ONLY, vec![1, 2]),
        ] {
            let mut state = PlaybackState::from_packets(base.clone(), Vec::new(), filter)
                .with_duration(30);
            state.play();
            let mut sink = RecordingSink::default();
            state.step(1_000, &mut sink).unwrap();
            assert_eq!(sink.events, expected, "filter {filter:?}");
            // The cursor advanced past everything either way.
            assert_eq!(state.cursor(), 4);
        }

        let mut none = PlaybackState::from_packets(
            base,
            Vec::new(),
            EventFilter {
                raw_network: false,
                lunar_events: false,
            },
        );
        none.play();
        let mut sink = RecordingSink::default();
        none.step(1_000, &mut sink).unwrap();
        assert!(sink.events.is_empty());
        assert!(none.filter().is_empty());
    }

    #[test]
    fn step_interpolates_between_records_and_reports_ticks() {
        let mut state = PlaybackState::from_packets(
            vec![packet(0, Some(0), 1), packet(1, Some(100), 1)],
            Vec::new(),
            EventFilter::ALL,
        );
        state.play();
        let mut sink = RecordingSink::default();

        let report = state.step(50, &mut sink).unwrap();
        assert_eq!(report.from_ms, 0);
        assert_eq!(report.to_ms, 50);
        assert_eq!(report.emitted, 1); // the record at 0
        assert_eq!(report.tick.from_ms, 0);
        assert_eq!(report.tick.to_ms, Some(100));
        assert_eq!(report.tick.fraction, 0.5);
        assert_eq!(report.tick.tick, 1);
        assert_eq!(sink.ticks.len(), 1);

        let report = state.step(50, &mut sink).unwrap();
        assert_eq!(report.to_ms, 100);
        assert_eq!(report.emitted, 1); // the record at 100
        assert_eq!(report.tick.to_ms, None);
        assert_eq!(report.tick.fraction, 0.0);
        assert_eq!(sink.events, vec![0, 1]);

        // At the end the playhead holds.
        let report = state.step(500, &mut sink).unwrap();
        assert_eq!(report.to_ms, 100);
        assert_eq!(report.emitted, 0);
    }

    #[test]
    fn paused_playback_does_not_advance() {
        let mut state = state();
        let mut sink = RecordingSink::default();
        let report = state.step(100, &mut sink).unwrap();
        assert_eq!(report.to_ms, 0);
        assert_eq!(state.position_ms(), 0);
        assert_eq!(state.cursor(), 0);
        assert!(sink.events.is_empty());
        // Exactly one tick report: the playhead, unmoved.
        assert_eq!(sink.ticks.len(), 1);

        assert!(state.toggle());
        state.step(100, &mut sink).unwrap();
        assert_eq!(state.position_ms(), 100);
        assert!(!state.toggle());
    }

    #[test]
    fn window_is_inclusive_and_bounded() {
        let state = state();
        let times: Vec<i64> = state.window(100, 200).map(|event| event.time_ms).collect();
        assert_eq!(times, vec![100, 200]);
        let times: Vec<i64> = state.window(-10, 0).map(|event| event.time_ms).collect();
        assert_eq!(times, vec![0]);
        assert!(state.window(201, 1999).next().is_none());
    }
}

