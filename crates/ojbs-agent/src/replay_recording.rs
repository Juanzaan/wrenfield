//! In-game replay recording fed by the agent's packet hooks.
//!
//! The recorder turns intercepted packets into the two containers
//! [`ojbs_replay`] reads: Lunar Rewind (`.rewind`) and upstream ReplayMod
//! (`.mcpr`). It is deliberately split from the JNI hooks: the hooks hand over
//! raw bytes plus a direction, everything below is pure state that can be
//! driven by a mock clock and a mock sink in tests.
//!
//! # Option
//!
//! `replay=<file.mcpr|file.rewind>[,limit=<records>][,snapshot=<seconds>]`
//!
//! - the extension picks the container ([`ReplayFormat`]),
//! - `limit` caps the captured records for one session (default
//!   [`DEFAULT_RECORD_LIMIT`]); reaching it stops the recording,
//! - `snapshot` is the keyframe cadence in seconds (default 30 s). A `.rewind`
//!   keyframe is a stream holding the prefix of the main stream at that time,
//!   which is exactly what a seek restores before replaying the gap forward.
//!   An `.mcpr` has no snapshot streams, so the cadence is written as a
//!   `KEYFRAME` marker instead.
//!
//! Unknown `key=value` fields are ignored so a newer launcher can pass options
//! an older agent does not know; a malformed field is reported, never guessed.
//!
//! # Lifecycle
//!
//! [`ReplayRecorder::on_world_join`] starts a session, [`on_tick`] drives the
//! snapshot cadence and the ring flush, and [`ReplayRecorder::stop`] ends it
//! (world leave, VM death, option off, record limit). [`ReplayRecorder::stop_detached`]
//! is the same end without waiting for the file: world leave uses it so the game
//! thread never waits on the write, while VM death / unload call `stop` and wait.
//! `stop` hands the final batch and the metadata to the writer and waits for the
//! atomic file write.
//!
//! # Wire mapping
//!
//! - `.rewind`: every packet is a group-0 `RawNetwork` event
//!   ([`RAW_NETWORK`]) built with [`ojbs_replay::loader::encode_raw_network`]
//!   (`varint mc_id, byte[] data, direction, state`). The state is the
//!   connection state the packet was captured in ([`PacketState`]).
//! - `.mcpr`: the record is the Minecraft packet id and body verbatim, which
//!   is what ReplayMod's `recording.tmcpr` stores. That container carries no
//!   state or direction per record, so both are dropped there.
//!
//! # Bounds
//!
//! The ring holds at most [`DEFAULT_RING_CAPACITY`] records /
//! [`MAX_RING_BYTES`] bytes, one record is at most [`MAX_RECORD_BYTES`], and a
//! session at most `limit` records. When the ring is full the oldest batch is
//! offered to the writer with a non-blocking send; if the writer is still busy
//! the incoming record is dropped and a `DROPPED` marker is recorded (an
//! in-band `TickMarker` for `.rewind`). The game thread never waits on the
//! writer.
//!
//! # Hook wiring
//!
//! The JNI callbacks in `lib.rs` are the only producers:
//!
//! - `on_packet_in` (inbound, breakpoint on `ek.a(ChannelHandlerContext, ff)`)
//!   and the outbound branch of `on_payload_out` (breakpoint on
//!   `bcy.a(Lff;)V`): [`ReplayRecorder::on_packet_state`] with the packet id
//!   from `el.a(fg, ff)`, the connection state from `el.a(ff).a()` and the
//!   body from `ff.b(em)` serialized into a fresh `PacketBuffer`,
//! - `on_payload_in` / `on_payload_out`: [`ReplayRecorder::on_custom_payload`]
//!   with the `gg` / `im` channel and byte buffer, used only while the
//!   full-packet hook for that direction is not armed,
//! - `on_tick`: [`ReplayRecorder::on_tick`],
//! - world join / leave: [`ReplayRecorder::on_world_join`] /
//!   [`ReplayRecorder::stop`] with [`StopReason::WorldLeave`],
//! - `vm_death` / `on_unload`: [`ReplayRecorder::stop`] with
//!   [`StopReason::VmDeath`].
//!
//! The recorder is created from [`ReplaySpec::parse`] and a
//! [`spawn_replay_writer`] sink; the option itself is read where the agent
//! options are parsed.

#![allow(dead_code)]

use std::collections::VecDeque;
use std::fmt;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, SyncSender, TrySendError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use ojbs_replay::loader::{
    self, RawNetworkPacket, DIRECTION_CLIENTBOUND, DIRECTION_SERVERBOUND, STATE_PLAY,
};
use ojbs_replay::metadata::{
    Marker, ReplayFormat, SnapshotData, MC_VERSION_1_8_9, PROTOCOL_1_8_9,
};
use ojbs_replay::registry::{RAW_NETWORK, TICK_MARKER};
use ojbs_replay::stream::{self, StreamRecord};
use ojbs_replay::writer::{self, ReplayDocument};

/// Version string written into both metadata headers.
const AGENT_VERSION: &str = env!("CARGO_PKG_VERSION");

/// Keyframe cadence when the option does not name one.
pub const DEFAULT_SNAPSHOT_INTERVAL_MS: u64 = 30_000;
/// Records captured per session when `limit=` is absent.
pub const DEFAULT_RECORD_LIMIT: u64 = 1_000_000;
/// Records the in-memory ring holds before it starts flushing.
pub const DEFAULT_RING_CAPACITY: usize = 4096;
/// Bytes the in-memory ring holds before it starts flushing.
pub const MAX_RING_BYTES: usize = 64 << 20;
/// One captured record after the format wrapper (Minecraft's own packet ceiling is 2 MiB).
pub const MAX_RECORD_BYTES: usize = 2 << 20;
/// Distinct overflow timestamps remembered (the rest are counted, not listed).
pub const MAX_OVERFLOW_MARKS: usize = 4096;
/// Keyframe streams one recording may carry (matches `ojbs_replay::Limits::max_snapshots`).
pub const MAX_SNAPSHOT_STREAMS: usize = 256;
/// Cumulative bytes of keyframe streams before further snapshots are skipped.
pub const MAX_SNAPSHOT_BYTES: usize = 256 << 20;
/// Jobs queued between the game thread and the writer thread.
pub const WRITER_QUEUE: usize = 64;
/// How long `stop` waits for the writer to finish the file.
pub const FLUSH_TIMEOUT: Duration = Duration::from_secs(5);
/// Longest server/world/player label kept from game memory.
pub const MAX_LABEL_CHARS: usize = 256;

/// `C17PacketCustomPayload` - client -> server plugin message.
pub const C17_CUSTOM_PAYLOAD: i32 = 0x17;
/// `S3FPacketCustomPayload` - server -> client plugin message.
pub const S3F_CUSTOM_PAYLOAD: i32 = 0x3f;

// ---------------------------------------------------------------------------
// Option
// ---------------------------------------------------------------------------

/// Why a `replay=` value was rejected.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReplayOptionError {
    /// Nothing before the first `,`.
    MissingPath,
    /// The extension is not `.mcpr` or `.rewind`.
    UnknownFormat(String),
    /// `limit=` was not a positive integer.
    InvalidLimit(String),
    /// `snapshot=` was not a positive number of seconds.
    InvalidSnapshot(String),
    /// A field after the path had no `=`.
    MalformedField(String),
}

impl fmt::Display for ReplayOptionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingPath => f.write_str("replay= needs a .mcpr or .rewind path"),
            Self::UnknownFormat(ext) => write!(
                f,
                "replay path extension {ext:?} is not .mcpr or .rewind"
            ),
            Self::InvalidLimit(value) => {
                write!(f, "replay limit={value:?} is not a positive record count")
            }
            Self::InvalidSnapshot(value) => {
                write!(f, "replay snapshot={value:?} is not a positive number of seconds")
            }
            Self::MalformedField(field) => {
                write!(f, "replay option field {field:?} is not key=value")
            }
        }
    }
}

impl std::error::Error for ReplayOptionError {}

/// A parsed `replay=` option.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReplaySpec {
    pub path: PathBuf,
    pub format: ReplayFormat,
    /// Captured records for the session; reaching it stops the recording.
    pub limit: u64,
    /// Keyframe cadence in milliseconds.
    pub snapshot_interval_ms: u64,
}

impl ReplaySpec {
    /// Parse `replay=<path>[,limit=<records>][,snapshot=<seconds>]`.
    pub fn parse(value: &str) -> Result<Self, ReplayOptionError> {
        let value = value.trim();
        if value.is_empty() {
            return Err(ReplayOptionError::MissingPath);
        }
        let mut parts = value.split(',');
        let path_text = parts.next().unwrap_or("").trim();
        if path_text.is_empty() {
            return Err(ReplayOptionError::MissingPath);
        }
        let path = PathBuf::from(path_text);
        let extension = path
            .extension()
            .and_then(|ext| ext.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        let format = ReplayFormat::from_extension(&extension)
            .ok_or_else(|| ReplayOptionError::UnknownFormat(extension.clone()))?;

        let mut spec = Self {
            path,
            format,
            limit: DEFAULT_RECORD_LIMIT,
            snapshot_interval_ms: DEFAULT_SNAPSHOT_INTERVAL_MS,
        };
        for field in parts {
            let field = field.trim();
            if field.is_empty() {
                continue;
            }
            let Some((key, raw)) = field.split_once('=') else {
                return Err(ReplayOptionError::MalformedField(field.to_owned()));
            };
            let raw = raw.trim();
            match key.trim().to_ascii_lowercase().as_str() {
                "limit" => {
                    let limit: u64 = raw
                        .parse()
                        .map_err(|_| ReplayOptionError::InvalidLimit(raw.to_owned()))?;
                    if limit == 0 {
                        return Err(ReplayOptionError::InvalidLimit(raw.to_owned()));
                    }
                    spec.limit = limit;
                }
                "snapshot" | "snapshot-interval" => {
                    let seconds: u64 = raw
                        .parse()
                        .map_err(|_| ReplayOptionError::InvalidSnapshot(raw.to_owned()))?;
                    if seconds == 0 {
                        return Err(ReplayOptionError::InvalidSnapshot(raw.to_owned()));
                    }
                    spec.snapshot_interval_ms = seconds.saturating_mul(1000);
                }
                // Forward compatible: a newer launcher may pass keys we do not know.
                _ => {}
            }
        }
        Ok(spec)
    }
}

// ---------------------------------------------------------------------------
// Clock
// ---------------------------------------------------------------------------

/// Time source for the recorder: monotonic for timestamps, wall clock for the
/// metadata header. Tests substitute a mock.
pub trait Clock {
    /// Monotonic milliseconds; never goes backwards.
    fn monotonic_ms(&self) -> u64;
    /// Wall-clock milliseconds since the Unix epoch (0 when unavailable).
    fn wall_ms(&self) -> u64;
}

/// The real clock: `Instant` for timestamps, `SystemTime` for the header.
#[derive(Debug)]
pub struct SystemClock {
    start: Instant,
}

impl SystemClock {
    pub fn new() -> Self {
        Self {
            start: Instant::now(),
        }
    }
}

impl Default for SystemClock {
    fn default() -> Self {
        Self::new()
    }
}

impl Clock for SystemClock {
    fn monotonic_ms(&self) -> u64 {
        u64::try_from(self.start.elapsed().as_millis()).unwrap_or(u64::MAX)
    }

    fn wall_ms(&self) -> u64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|elapsed| u64::try_from(elapsed.as_millis()).unwrap_or(u64::MAX))
            .unwrap_or(0)
    }
}

// ---------------------------------------------------------------------------
// Metadata
// ---------------------------------------------------------------------------

/// Packet direction as the hooks see it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    /// Server -> client (`S3FPacketCustomPayload`, `gg`).
    Inbound,
    /// Client -> server (`C17PacketCustomPayload`, `im`).
    Outbound,
}

impl Direction {
    /// `RawNetwork`'s direction ordinal (MCProtocolLib order).
    pub fn replay_ordinal(self) -> i32 {
        match self {
            Self::Inbound => DIRECTION_CLIENTBOUND,
            Self::Outbound => DIRECTION_SERVERBOUND,
        }
    }
}

/// Connection state a captured packet belongs to.
///
/// The JVM reports it as `el.a(ff).a()` (`EnumConnectionState`), whose ids are
/// `-1` handshake, `0` play, `1` status, `2` login; [`Self::replay_state`] maps
/// those onto MCProtocolLib's `NetworkState` ordinals, which is what a
/// `RawNetwork` event carries.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PacketState {
    Handshake,
    Status,
    Login,
    Play,
}

/// MCProtocolLib `NetworkState` ordinals: `HANDSHAKING, STATUS, LOGIN, PLAY`.
pub const STATE_HANDSHAKE: i32 = 0;
pub const STATE_STATUS: i32 = 1;
pub const STATE_LOGIN: i32 = 2;

impl PacketState {
    /// Map `EnumConnectionState.stateId` (see the type doc) to a packet state.
    /// An id outside the four known ones has no state and is refused.
    pub fn from_connection_state_id(id: i32) -> Option<Self> {
        match id {
            -1 => Some(Self::Handshake),
            0 => Some(Self::Play),
            1 => Some(Self::Status),
            2 => Some(Self::Login),
            _ => None,
        }
    }

    /// `RawNetwork`'s state ordinal.
    pub fn replay_state(self) -> i32 {
        match self {
            Self::Handshake => STATE_HANDSHAKE,
            Self::Status => STATE_STATUS,
            Self::Login => STATE_LOGIN,
            Self::Play => STATE_PLAY,
        }
    }
}

/// What the agent could read when the world finished loading.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct JoinInfo {
    /// Multiplayer server address / label.
    pub server: Option<String>,
    /// Level name (`WorldInfo.getWorldName`).
    pub world: Option<String>,
    /// Local player UUID, when readable.
    pub player_uuid: Option<String>,
    /// Local player name, when readable.
    pub player_name: Option<String>,
}

/// The metadata header of one recording.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordingMetadata {
    /// Agent build string (`ojbs-agent 0.1.0`).
    pub version: String,
    pub server: Option<String>,
    pub world: Option<String>,
    pub player_uuid: Option<String>,
    pub player_name: Option<String>,
    /// Recording start, wall clock milliseconds since the epoch (0 = unknown).
    pub started_wall_ms: u64,
    /// Minecraft version the packet ids belong to.
    pub minecraft_version: String,
}

impl Default for RecordingMetadata {
    fn default() -> Self {
        Self {
            version: version_string(),
            server: None,
            world: None,
            player_uuid: None,
            player_name: None,
            started_wall_ms: 0,
            minecraft_version: MC_VERSION_1_8_9.to_owned(),
        }
    }
}

fn version_string() -> String {
    format!("ojbs-agent {AGENT_VERSION}")
}

/// Trim, strip control characters and cap one untrusted label from game memory.
fn bounded_label(value: Option<String>) -> Option<String> {
    let value = value?;
    let cleaned: String = value
        .trim()
        .chars()
        .filter(|ch| !ch.is_control())
        .take(MAX_LABEL_CHARS)
        .collect();
    if cleaned.is_empty() {
        None
    } else {
        Some(cleaned)
    }
}

impl RecordingMetadata {
    /// Assemble the header from the join reads plus the recording start time.
    pub fn at_join(join: JoinInfo, started_wall_ms: u64) -> Self {
        Self {
            version: version_string(),
            server: bounded_label(join.server),
            world: bounded_label(join.world),
            player_uuid: bounded_label(join.player_uuid),
            player_name: bounded_label(join.player_name),
            started_wall_ms,
            minecraft_version: MC_VERSION_1_8_9.to_owned(),
        }
    }

    /// Write the header into both schemas of a [`ReplayDocument`]. Whichever
    /// format the writer emits takes its half; the other is ignored.
    pub fn apply_to(&self, document: &mut ReplayDocument) {
        let wall = i64::try_from(self.started_wall_ms)
            .map(|value| if value == 0 { -1 } else { value })
            .unwrap_or(i64::MAX);

        document.upstream.server_name = self.server.clone().or_else(|| self.world.clone());
        document.upstream.date = (wall >= 0).then_some(wall);
        document.upstream.mcversion = self.minecraft_version.clone();
        document.upstream.protocol = PROTOCOL_1_8_9;
        document.upstream.generator = Some(version_string());
        document.upstream.players = self.player_uuid.iter().cloned().collect();

        document.rewind.timestamp = wall;
        document.rewind.minecraft_version = self.minecraft_version.clone();
        document.rewind.minecraft_protocol_version = PROTOCOL_1_8_9;
        document.rewind.player_name = self
            .player_name
            .clone()
            .unwrap_or_else(|| "Unknown".to_owned());
        document.rewind.player_uuid = self.player_uuid.clone();
        let environment = if self.server.is_some() {
            "multiplayer"
        } else {
            "singleplayer"
        };
        document
            .rewind
            .locations
            .insert("LIVE_EXPERIENCE".to_owned(), environment.to_owned());
        document
            .rewind
            .external_mods
            .insert("ojbs".to_owned(), AGENT_VERSION.to_owned());

        if let Some(world) = &self.world {
            let value = serde_json::Value::String(world.clone());
            document
                .upstream
                .extra
                .insert("ojbsWorld".to_owned(), value.clone());
            document.rewind.extra.insert("ojbsWorld".to_owned(), value);
        }
    }
}

// ---------------------------------------------------------------------------
// Sink
// ---------------------------------------------------------------------------

/// Result of offering a batch to the writer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PushOutcome {
    /// The batch was queued.
    Accepted,
    /// The writer queue is full; the records are handed back untouched.
    Busy(Vec<StreamRecord>),
    /// The writer is gone; the recording cannot continue.
    Closed,
}

/// Where finished batches go. [`ReplaySink`] is the disk-backed one; tests use
/// an in-memory mock.
pub trait RecordSink {
    /// Offer main-stream records. Must not block.
    fn push(&mut self, records: Vec<StreamRecord>) -> PushOutcome;

    /// Final batch at stop; may block briefly on a bounded writer queue.
    fn push_final(&mut self, records: Vec<StreamRecord>) -> bool {
        matches!(self.push(records), PushOutcome::Accepted)
    }

    /// Mark a keyframe boundary. `id` is the timeline position in milliseconds.
    fn snapshot(&mut self, id: String, time_ms: i64) -> bool;

    /// Write the finished recording. Called once per session.
    fn finish(&mut self, metadata: RecordingMetadata, summary: RecordingSummary) -> bool;

    /// Like [`Self::finish`], but the write is left to the writer thread.
    /// Default: wait, like [`Self::finish`].
    fn finish_detached(&mut self, metadata: RecordingMetadata, summary: RecordingSummary) -> bool {
        self.finish(metadata, summary)
    }

    /// Whether the sink can still take work.
    fn is_open(&self) -> bool {
        true
    }
}

// ---------------------------------------------------------------------------
// Summary
// ---------------------------------------------------------------------------

/// Why a recording stopped.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StopReason {
    WorldLeave,
    VmDeath,
    OptionOff,
    /// `limit=` reached.
    Limit,
    /// The writer thread is gone.
    SinkClosed,
}

/// Per-session counters, written into the metadata markers at stop.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RecordingSummary {
    /// Captured records accepted (format markers excluded).
    pub records: u64,
    /// Records dropped because the ring or the writer was full.
    pub dropped_records: u64,
    /// Bytes of the dropped records.
    pub dropped_bytes: u64,
    /// Keyframe streams requested.
    pub snapshots: u64,
    /// Last captured timestamp in milliseconds.
    pub duration_ms: i64,
    pub stop_reason: Option<StopReason>,
    /// Timestamps where records were dropped (bounded by [`MAX_OVERFLOW_MARKS`]).
    pub overflow_marks: Vec<i64>,
}

// ---------------------------------------------------------------------------
// Recorder
// ---------------------------------------------------------------------------

/// Recording or not.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecorderState {
    Idle,
    Recording,
}

/// Bounded capture state machine: hooks in, batches out, no I/O on the caller.
pub struct ReplayRecorder<C: Clock, S: RecordSink> {
    spec: ReplaySpec,
    clock: C,
    sink: S,
    state: RecorderState,
    metadata: Option<RecordingMetadata>,
    /// Monotonic value `time_ms` is measured from.
    session_start_ms: u64,
    last_snapshot_ms: u64,
    ring: VecDeque<StreamRecord>,
    ring_bytes: usize,
    /// Overflow times whose in-band marker has not reached the writer yet.
    pending_marks: Vec<i64>,
    ring_capacity: usize,
    summary: RecordingSummary,
}

impl<C: Clock, S: RecordSink> ReplayRecorder<C, S> {
    pub fn new(spec: ReplaySpec, clock: C, sink: S) -> Self {
        Self {
            spec,
            clock,
            sink,
            state: RecorderState::Idle,
            metadata: None,
            session_start_ms: 0,
            last_snapshot_ms: 0,
            ring: VecDeque::new(),
            ring_bytes: 0,
            pending_marks: Vec::new(),
            ring_capacity: DEFAULT_RING_CAPACITY,
            summary: RecordingSummary::default(),
        }
    }

    /// Override the ring capacity (tests and future options).
    pub fn with_ring_capacity(mut self, capacity: usize) -> Self {
        self.ring_capacity = capacity.max(1);
        self
    }

    pub fn state(&self) -> RecorderState {
        self.state
    }

    pub fn spec(&self) -> &ReplaySpec {
        &self.spec
    }

    pub fn metadata(&self) -> Option<&RecordingMetadata> {
        self.metadata.as_ref()
    }

    pub fn summary(&self) -> &RecordingSummary {
        &self.summary
    }

    pub fn clock(&self) -> &C {
        &self.clock
    }

    pub fn clock_mut(&mut self) -> &mut C {
        &mut self.clock
    }

    pub fn sink(&self) -> &S {
        &self.sink
    }

    pub fn sink_mut(&mut self) -> &mut S {
        &mut self.sink
    }

    /// Records buffered in the ring right now.
    pub fn ring_len(&self) -> usize {
        self.ring.len()
    }

    fn flush_threshold(&self) -> usize {
        (self.ring_capacity / 2).max(1)
    }

    fn elapsed_ms(&self) -> i64 {
        let elapsed = self.clock.monotonic_ms().saturating_sub(self.session_start_ms);
        i64::try_from(elapsed).unwrap_or(i64::MAX)
    }

    /// Start a recording session. Joining while already recording is ignored
    /// (a dimension change re-fires join; one session stays one file).
    pub fn on_world_join(&mut self, join: JoinInfo) -> bool {
        if self.state == RecorderState::Recording || !self.sink.is_open() {
            return false;
        }
        self.summary = RecordingSummary::default();
        self.ring.clear();
        self.ring_bytes = 0;
        self.pending_marks.clear();
        self.metadata = Some(RecordingMetadata::at_join(join, self.clock.wall_ms()));
        self.session_start_ms = self.clock.monotonic_ms();
        self.last_snapshot_ms = self.session_start_ms;
        self.state = RecorderState::Recording;
        true
    }

    /// One raw Minecraft packet (id plus body) from the packet hook. State is
    /// `Play`; use [`Self::on_packet_state`] when the packet was captured in
    /// another connection state (login, status, handshake).
    pub fn on_packet(&mut self, direction: Direction, packet_id: i32, data: &[u8]) -> bool {
        self.on_packet_state(direction, PacketState::Play, packet_id, data)
    }

    /// One raw Minecraft packet with the connection state it was captured in.
    pub fn on_packet_state(
        &mut self,
        direction: Direction,
        state: PacketState,
        packet_id: i32,
        data: &[u8],
    ) -> bool {
        if self.state != RecorderState::Recording {
            return false;
        }
        let time = self.elapsed_ms();
        if data.len() > MAX_RECORD_BYTES {
            self.mark_drop(time, data.len());
            return false;
        }
        if !self.reserve(time, data.len()) {
            return false;
        }
        let record = self.record_for(time, direction, state, packet_id, data);
        if record.body.len() > MAX_RECORD_BYTES {
            self.mark_drop(time, data.len());
            return false;
        }
        self.ring_bytes += record.body.len() + 8;
        self.ring.push_back(record);
        self.summary.records += 1;
        self.after_record()
    }

    /// One intercepted plugin message (`gg` inbound, `im` outbound): the
    /// channel plus the payload buffer become the matching MC packet body.
    pub fn on_custom_payload(
        &mut self,
        direction: Direction,
        channel: &str,
        payload: &[u8],
    ) -> bool {
        if self.state != RecorderState::Recording {
            return false;
        }
        let packet_id = match direction {
            Direction::Inbound => S3F_CUSTOM_PAYLOAD,
            Direction::Outbound => C17_CUSTOM_PAYLOAD,
        };
        let mut body = Vec::with_capacity(channel.len() + payload.len() + 5);
        write_varint(&mut body, channel.len() as i32);
        body.extend_from_slice(channel.as_bytes());
        body.extend_from_slice(payload);
        self.on_packet(direction, packet_id, &body)
    }

    /// Advance the clock: snapshot cadence plus opportunistic ring flush.
    pub fn on_tick(&mut self) -> bool {
        if self.state != RecorderState::Recording {
            return false;
        }
        let now = self.clock.monotonic_ms();
        if now.saturating_sub(self.last_snapshot_ms) >= self.spec.snapshot_interval_ms {
            // The keyframe is built from what the writer already holds: flush
            // first, retry next tick while it is busy.
            if self.try_flush() {
                let time = self.elapsed_ms();
                let id = time.to_string();
                if self.sink.snapshot(id, time) {
                    self.summary.snapshots += 1;
                    self.last_snapshot_ms = now;
                } else if !self.sink.is_open() {
                    self.stop(StopReason::SinkClosed);
                    return false;
                }
            }
        } else if self.ring.len() >= self.flush_threshold() {
            self.try_flush();
        }
        self.state == RecorderState::Recording
    }

    /// Flush buffered records without stopping.
    pub fn flush(&mut self) -> bool {
        if self.state != RecorderState::Recording {
            return false;
        }
        self.try_flush()
    }

    /// End the session and write the file. Idempotent: a second call is a no-op.
    pub fn stop(&mut self, reason: StopReason) -> bool {
        self.end_session(reason, true)
    }

    /// End the session like [`Self::stop`], but hand the final write to the
    /// writer thread instead of waiting for the file: the game thread only
    /// enqueues. Use on world leave; use [`Self::stop`] on VM death / unload,
    /// where the process may exit before the writer finishes.
    pub fn stop_detached(&mut self, reason: StopReason) -> bool {
        self.end_session(reason, false)
    }

    fn end_session(&mut self, reason: StopReason, wait: bool) -> bool {
        if self.state != RecorderState::Recording {
            return false;
        }
        let time = self.elapsed_ms();
        let mut batch: Vec<StreamRecord> = self.ring.drain(..).collect();
        if self.spec.format == ReplayFormat::LunarRewind {
            for mark in self.pending_marks.drain(..) {
                batch.push(StreamRecord::new(
                    mark,
                    TICK_MARKER,
                    stream::encode_tick_marker(mark),
                ));
            }
        } else {
            self.pending_marks.clear();
        }
        let delivered = batch.is_empty() || self.sink.push_final(batch);
        self.ring_bytes = 0;
        self.summary.duration_ms = self.summary.duration_ms.max(time);
        self.summary.stop_reason = Some(reason);
        let metadata = self.metadata.take().unwrap_or_default();
        let written = if wait {
            self.sink.finish(metadata, self.summary.clone())
        } else {
            self.sink.finish_detached(metadata, self.summary.clone())
        };
        self.state = RecorderState::Idle;
        eprintln!(
            "[ojbs-agent] replay: stopped reason={reason:?} records={} dropped={} snapshots={} duration={}ms written={written}",
            self.summary.records,
            self.summary.dropped_records,
            self.summary.snapshots,
            self.summary.duration_ms,
        );
        delivered && written
    }

    fn after_record(&mut self) -> bool {
        if self.summary.records >= self.spec.limit {
            // Detached: the game thread must never wait for the final file write.
            self.stop_detached(StopReason::Limit);
            return true;
        }
        if self.ring.len() >= self.flush_threshold() {
            self.try_flush();
        }
        self.state == RecorderState::Recording
    }

    /// Make room for one record: flush once, drop with a marker when still full.
    fn reserve(&mut self, time: i64, len: usize) -> bool {
        if self.ring_has_room(len) {
            return true;
        }
        self.try_flush();
        if self.state != RecorderState::Recording {
            return false;
        }
        if self.ring_has_room(len) {
            return true;
        }
        self.mark_drop(time, len);
        false
    }

    fn ring_has_room(&self, len: usize) -> bool {
        self.ring.len() < self.ring_capacity && self.ring_bytes + len <= MAX_RING_BYTES
    }

    fn mark_drop(&mut self, time: i64, bytes: usize) {
        self.summary.dropped_records += 1;
        self.summary.dropped_bytes = self.summary.dropped_bytes.saturating_add(bytes as u64);
        if self.spec.format == ReplayFormat::LunarRewind
            && self.pending_marks.len() < MAX_OVERFLOW_MARKS
            && self.pending_marks.last() != Some(&time)
        {
            self.pending_marks.push(time);
        }
        if self.summary.overflow_marks.len() < MAX_OVERFLOW_MARKS
            && self.summary.overflow_marks.last() != Some(&time)
        {
            self.summary.overflow_marks.push(time);
        }
    }

    fn record_for(
        &self,
        time: i64,
        direction: Direction,
        state: PacketState,
        packet_id: i32,
        data: &[u8],
    ) -> StreamRecord {
        match self.spec.format {
            ReplayFormat::LunarRewind => {
                let raw = RawNetworkPacket {
                    packet_id,
                    data: data.to_vec(),
                    direction: direction.replay_ordinal(),
                    state: state.replay_state(),
                };
                StreamRecord::new(time, RAW_NETWORK, loader::encode_raw_network(&raw))
            }
            ReplayFormat::UpstreamMcpr => StreamRecord::new(time, packet_id, data.to_vec()),
        }
    }

    /// Hand the ring to the writer without blocking. Returns whether the ring
    /// is empty afterwards.
    fn try_flush(&mut self) -> bool {
        if self.ring.is_empty() && self.pending_marks.is_empty() {
            return true;
        }
        let mut batch: Vec<StreamRecord> = self.ring.drain(..).collect();
        let marks: Vec<i64> = self.pending_marks.drain(..).collect();
        if self.spec.format == ReplayFormat::LunarRewind {
            for mark in marks {
                batch.push(StreamRecord::new(
                    mark,
                    TICK_MARKER,
                    stream::encode_tick_marker(mark),
                ));
            }
        }
        match self.sink.push(batch) {
            PushOutcome::Accepted => {
                self.ring_bytes = 0;
                true
            }
            PushOutcome::Busy(returned) => {
                for record in returned.into_iter().rev() {
                    self.ring.push_front(record);
                }
                self.ring_bytes = self
                    .ring
                    .iter()
                    .map(|record| record.body.len() + 8)
                    .sum();
                false
            }
            PushOutcome::Closed => {
                self.ring.clear();
                self.ring_bytes = 0;
                self.state = RecorderState::Idle;
                false
            }
        }
    }
}

/// Minimal unsigned VarInt writer (the agent does not depend on `ojbs-proto`).
fn write_varint(out: &mut Vec<u8>, value: i32) {
    let mut value = value as u32;
    loop {
        if value & !0x7f == 0 {
            out.push(value as u8);
            return;
        }
        out.push(((value & 0x7f) | 0x80) as u8);
        value >>= 7;
    }
}

// ---------------------------------------------------------------------------
// Disk-backed sink
// ---------------------------------------------------------------------------

/// One job for the replay writer thread.
enum WriteJob {
    Records(Vec<StreamRecord>),
    Snapshot { id: String, time_ms: i64 },
    Finish {
        metadata: RecordingMetadata,
        summary: RecordingSummary,
        ack: mpsc::Sender<()>,
    },
}

/// The writer-thread handle: batches are queued, the file is written at stop.
pub struct ReplaySink {
    tx: SyncSender<WriteJob>,
    worker: Option<JoinHandle<()>>,
}

impl RecordSink for ReplaySink {
    fn push(&mut self, records: Vec<StreamRecord>) -> PushOutcome {
        match self.tx.try_send(WriteJob::Records(records)) {
            Ok(()) => PushOutcome::Accepted,
            Err(TrySendError::Full(job)) => match job {
                WriteJob::Records(records) => PushOutcome::Busy(records),
                // `try_send` hands back exactly what was sent.
                _ => PushOutcome::Closed,
            },
            Err(TrySendError::Disconnected(_)) => PushOutcome::Closed,
        }
    }

    fn push_final(&mut self, records: Vec<StreamRecord>) -> bool {
        // Stop is not the hot path: a bounded wait is better than losing the tail.
        self.tx.send(WriteJob::Records(records)).is_ok()
    }

    fn snapshot(&mut self, id: String, time_ms: i64) -> bool {
        self.tx
            .try_send(WriteJob::Snapshot { id, time_ms })
            .is_ok()
    }

    fn finish(&mut self, metadata: RecordingMetadata, summary: RecordingSummary) -> bool {
        let (ack_tx, ack_rx) = mpsc::channel();
        if self
            .tx
            .send(WriteJob::Finish {
                metadata,
                summary,
                ack: ack_tx,
            })
            .is_err()
        {
            return false;
        }
        let written = ack_rx.recv_timeout(FLUSH_TIMEOUT).is_ok();
        if written {
            if let Some(worker) = self.worker.take() {
                let _ = worker.join();
            }
        } else {
            eprintln!("[ojbs-agent] replay: writer did not finish in time; leaving it to complete");
        }
        written
    }

    fn finish_detached(&mut self, metadata: RecordingMetadata, summary: RecordingSummary) -> bool {
        // The ack receiver is dropped: the writer completes the file on its own
        // thread and its `ack.send` failure is ignored. The worker handle stays in
        // the sink (dropped with it), so the thread is never joined here.
        let (ack_tx, _ack_rx) = mpsc::channel();
        self.tx
            .send(WriteJob::Finish {
                metadata,
                summary,
                ack: ack_tx,
            })
            .is_ok()
    }

    fn is_open(&self) -> bool {
        self.worker
            .as_ref()
            .is_some_and(|worker| !worker.is_finished())
    }
}

/// Spawn the replay writer thread for `spec`. The thread owns the document and
/// writes the container atomically on [`WriteJob::Finish`].
pub fn spawn_replay_writer(spec: ReplaySpec) -> ReplaySink {
    let (tx, rx) = mpsc::sync_channel::<WriteJob>(WRITER_QUEUE);
    let spawned = std::thread::Builder::new()
        .name("ojbs-replay".to_owned())
        .spawn(move || run_writer(spec, rx));
    match spawned {
        Ok(worker) => ReplaySink {
            tx,
            worker: Some(worker),
        },
        Err(error) => {
            eprintln!("[ojbs-agent] replay writer failed to start: {error}");
            ReplaySink { tx, worker: None }
        }
    }
}

fn run_writer(spec: ReplaySpec, rx: mpsc::Receiver<WriteJob>) {
    let mut document = ReplayDocument::new(spec.format);
    // Bytes in the main stream, for the keyframe budget.
    let mut main_bytes = 0usize;
    let mut snapshot_bytes = 0usize;
    let mut snapshots_skipped = 0u64;

    while let Ok(job) = rx.recv() {
        match job {
            WriteJob::Records(records) => {
                for record in &records {
                    main_bytes = main_bytes.saturating_add(record.body.len() + 8);
                }
                document.packets.extend(records);
            }
            WriteJob::Snapshot { id, time_ms } => match spec.format {
                ReplayFormat::LunarRewind => {
                    let within_streams = document.snapshots.len() < MAX_SNAPSHOT_STREAMS;
                    let within_bytes =
                        snapshot_bytes.saturating_add(main_bytes) <= MAX_SNAPSHOT_BYTES;
                    if within_streams
                        && within_bytes
                        && !document.rewind.snapshots.contains_key(&id)
                    {
                        snapshot_bytes = snapshot_bytes.saturating_add(main_bytes);
                        document.snapshots.push((id.clone(), document.packets.clone()));
                        document.rewind.snapshots.insert(
                            id.clone(),
                            SnapshotData {
                                id: Some(id),
                                timestamp: Some(time_ms),
                                name: Some("auto".to_owned()),
                                ..SnapshotData::default()
                            },
                        );
                    } else if snapshots_skipped == 0 {
                        snapshots_skipped += 1;
                        eprintln!(
                            "[ojbs-agent] replay: snapshot budget reached; later keyframes are skipped"
                        );
                    } else {
                        snapshots_skipped += 1;
                    }
                }
                // ReplayMod has no keyframe streams: the cadence is a timeline marker.
                ReplayFormat::UpstreamMcpr => document.markers.push(Marker {
                    time: time_ms,
                    name: "KEYFRAME".to_owned(),
                    ..Marker::default()
                }),
            },
            WriteJob::Finish {
                metadata,
                summary,
                ack,
            } => {
                metadata.apply_to(&mut document);
                for time in &summary.overflow_marks {
                    document.markers.push(Marker {
                        time: *time,
                        name: "DROPPED".to_owned(),
                        ..Marker::default()
                    });
                }
                let duration = summary
                    .duration_ms
                    .max(document.last_time_ms())
                    .max(0);
                if document.rewind.duration <= 0 {
                    document.rewind.duration = duration;
                }
                if document.upstream.duration <= 0 {
                    document.upstream.duration = duration;
                }
                match write_atomic(&document, &spec.path) {
                    Ok(bytes) => eprintln!(
                        "[ojbs-agent] replay: wrote {} ({bytes} bytes, {} records, {} snapshots, {} dropped)",
                        spec.path.display(),
                        document.packets.len(),
                        document.snapshots.len(),
                        summary.dropped_records,
                    ),
                    Err(error) => eprintln!(
                        "[ojbs-agent] replay: write {} failed: {error}",
                        spec.path.display()
                    ),
                }
                let _ = ack.send(());
                break;
            }
        }
    }
}

/// Encode and replace `path`: write `<path>.tmp`, fsync, then rename over the
/// target. On Windows `rename` does not replace, so the old file is removed
/// first; the temporary name keeps a crash from leaving a half-written replay
/// under the real name.
fn write_atomic(document: &ReplayDocument, path: &Path) -> ojbs_replay::Result<usize> {
    let bytes = writer::to_bytes(document)?;
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)?;
        }
    }
    let mut tmp_name = path.as_os_str().to_owned();
    tmp_name.push(".tmp");
    let tmp = PathBuf::from(tmp_name);
    let staged = (|| -> std::io::Result<()> {
        let mut file = std::fs::File::create(&tmp)?;
        file.write_all(&bytes)?;
        file.sync_all()
    })();
    if let Err(error) = staged {
        let _ = std::fs::remove_file(&tmp);
        return Err(error.into());
    }
    if path.exists() {
        std::fs::remove_file(path)?;
    }
    std::fs::rename(&tmp, path)?;
    Ok(bytes.len())
}

#[cfg(test)]
mod tests {
    use super::*;
    use ojbs_replay::Replay;

    // -- mock clock / sink ---------------------------------------------------

    #[derive(Debug, Default)]
    struct MockClock {
        monotonic: u64,
        wall: u64,
    }

    impl Clock for MockClock {
        fn monotonic_ms(&self) -> u64 {
            self.monotonic
        }

        fn wall_ms(&self) -> u64 {
            self.wall
        }
    }

    #[derive(Debug, Default)]
    struct MockSink {
        pushed: Vec<StreamRecord>,
        snapshots: Vec<(String, i64)>,
        finished: Vec<(RecordingMetadata, RecordingSummary)>,
        /// Pushes to refuse before accepting again.
        busy: usize,
        closed: bool,
    }

    impl RecordSink for MockSink {
        fn push(&mut self, records: Vec<StreamRecord>) -> PushOutcome {
            if self.closed {
                return PushOutcome::Closed;
            }
            if self.busy > 0 {
                self.busy -= 1;
                return PushOutcome::Busy(records);
            }
            self.pushed.extend(records);
            PushOutcome::Accepted
        }

        fn snapshot(&mut self, id: String, time_ms: i64) -> bool {
            if self.closed {
                return false;
            }
            self.snapshots.push((id, time_ms));
            true
        }

        fn finish(&mut self, metadata: RecordingMetadata, summary: RecordingSummary) -> bool {
            self.finished.push((metadata, summary));
            true
        }

        fn is_open(&self) -> bool {
            !self.closed
        }
    }

    fn recorder(spec: &str) -> ReplayRecorder<MockClock, MockSink> {
        ReplayRecorder::new(
            ReplaySpec::parse(spec).expect("valid spec"),
            MockClock::default(),
            MockSink::default(),
        )
    }

    fn join() -> JoinInfo {
        JoinInfo {
            server: Some("mc.example.net".to_owned()),
            world: Some("world".to_owned()),
            player_uuid: Some("069a79f4-44e9-4726-a5be-fca90e38aaf5".to_owned()),
            player_name: Some("killywilly".to_owned()),
        }
    }

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "ojbs-replay-recording-{tag}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("temp dir");
        dir
    }

    // -- option parsing ------------------------------------------------------

    #[test]
    fn option_parsing_accepts_both_formats_and_keys() {
        let rewind = ReplaySpec::parse("C:/replays/session.rewind").unwrap();
        assert_eq!(rewind.path, PathBuf::from("C:/replays/session.rewind"));
        assert_eq!(rewind.format, ReplayFormat::LunarRewind);
        assert_eq!(rewind.limit, DEFAULT_RECORD_LIMIT);
        assert_eq!(rewind.snapshot_interval_ms, DEFAULT_SNAPSHOT_INTERVAL_MS);

        let mcpr = ReplaySpec::parse(" session.MCPR , limit=120 , snapshot=5 ").unwrap();
        assert_eq!(mcpr.format, ReplayFormat::UpstreamMcpr);
        assert_eq!(mcpr.limit, 120);
        assert_eq!(mcpr.snapshot_interval_ms, 5_000);

        // Unknown keys are forward compatible; empty fields are skipped.
        let unknown = ReplaySpec::parse("a.rewind,color=blue,,").unwrap();
        assert_eq!(unknown.limit, DEFAULT_RECORD_LIMIT);
        assert_eq!(unknown.snapshot_interval_ms, DEFAULT_SNAPSHOT_INTERVAL_MS);
    }

    #[test]
    fn option_parsing_rejects_malformed_values() {
        assert_eq!(ReplaySpec::parse(""), Err(ReplayOptionError::MissingPath));
        assert_eq!(ReplaySpec::parse("  ,limit=5"), Err(ReplayOptionError::MissingPath));
        assert_eq!(
            ReplaySpec::parse("session.mp4"),
            Err(ReplayOptionError::UnknownFormat("mp4".to_owned()))
        );
        assert_eq!(
            ReplaySpec::parse("session"),
            Err(ReplayOptionError::UnknownFormat(String::new()))
        );
        for value in ["0", "-1", "abc", "1.5", ""] {
            assert_eq!(
                ReplaySpec::parse(&format!("a.rewind,limit={value}")),
                Err(ReplayOptionError::InvalidLimit(value.to_owned())),
                "limit={value}"
            );
        }
        for value in ["0", "-3", "soon", ""] {
            assert_eq!(
                ReplaySpec::parse(&format!("a.mcpr,snapshot={value}")),
                Err(ReplayOptionError::InvalidSnapshot(value.to_owned())),
                "snapshot={value}"
            );
        }
        assert_eq!(
            ReplaySpec::parse("a.rewind,limit"),
            Err(ReplayOptionError::MalformedField("limit".to_owned()))
        );
    }

    // -- metadata ------------------------------------------------------------

    #[test]
    fn metadata_header_carries_the_join_reads_and_start_time() {
        let metadata = RecordingMetadata::at_join(join(), 1_700_000_000_000);
        assert_eq!(metadata.version, format!("ojbs-agent {AGENT_VERSION}"));
        assert_eq!(metadata.minecraft_version, "1.8.9");
        assert_eq!(metadata.server.as_deref(), Some("mc.example.net"));
        assert_eq!(metadata.world.as_deref(), Some("world"));
        assert_eq!(metadata.player_name.as_deref(), Some("killywilly"));

        let mut document = ReplayDocument::new(ReplayFormat::LunarRewind);
        metadata.apply_to(&mut document);
        assert_eq!(document.rewind.timestamp, 1_700_000_000_000);
        assert_eq!(document.rewind.minecraft_version, "1.8.9");
        assert_eq!(document.rewind.minecraft_protocol_version, PROTOCOL_1_8_9);
        assert_eq!(document.rewind.player_name, "killywilly");
        assert_eq!(
            document.rewind.player_uuid.as_deref(),
            Some("069a79f4-44e9-4726-a5be-fca90e38aaf5")
        );
        assert_eq!(
            document.rewind.locations.get("LIVE_EXPERIENCE").map(String::as_str),
            Some("multiplayer")
        );
        assert_eq!(
            document.rewind.external_mods.get("ojbs").map(String::as_str),
            Some(AGENT_VERSION)
        );
        assert_eq!(
            document.rewind.extra.get("ojbsWorld").and_then(|v| v.as_str()),
            Some("world")
        );
        assert_eq!(document.upstream.server_name.as_deref(), Some("mc.example.net"));
        assert_eq!(document.upstream.date, Some(1_700_000_000_000));
        assert_eq!(document.upstream.protocol, PROTOCOL_1_8_9);
        assert_eq!(
            document.upstream.players,
            vec!["069a79f4-44e9-4726-a5be-fca90e38aaf5"]
        );
        assert!(document
            .upstream
            .generator
            .as_deref()
            .unwrap_or("")
            .contains(AGENT_VERSION));
    }

    #[test]
    fn metadata_defaults_are_honest_when_nothing_was_readable() {
        let metadata = RecordingMetadata::at_join(JoinInfo::default(), 0);
        let mut document = ReplayDocument::new(ReplayFormat::UpstreamMcpr);
        metadata.apply_to(&mut document);
        assert_eq!(document.rewind.player_name, "Unknown");
        assert!(document.rewind.player_uuid.is_none());
        assert_eq!(document.rewind.timestamp, -1, "unknown start stays -1, not epoch 0");
        assert_eq!(document.upstream.date, None);
        assert_eq!(document.upstream.server_name, None);
        assert_eq!(
            document.rewind.locations.get("LIVE_EXPERIENCE").map(String::as_str),
            Some("singleplayer")
        );
        assert!(document.upstream.players.is_empty());
        assert!(!document.rewind.extra.contains_key("ojbsWorld"));
    }

    #[test]
    fn metadata_labels_are_trimmed_stripped_and_capped() {
        let long = "s".repeat(MAX_LABEL_CHARS * 3);
        let metadata = RecordingMetadata::at_join(
            JoinInfo {
                server: Some(format!("  {long}\n")),
                world: Some("   ".to_owned()),
                player_uuid: None,
                player_name: Some("bad\u{0}name".to_owned()),
            },
            1,
        );
        let server = metadata.server.unwrap();
        assert_eq!(server.chars().count(), MAX_LABEL_CHARS);
        assert_eq!(metadata.world, None);
        assert_eq!(metadata.player_name.as_deref(), Some("badname"));
    }

    // -- state machine -------------------------------------------------------

    #[test]
    fn starts_on_join_and_stops_on_leave() {
        let mut rec = recorder("C:/replays/run.rewind");
        assert_eq!(rec.state(), RecorderState::Idle);
        assert!(
            !rec.on_packet(Direction::Inbound, S3F_CUSTOM_PAYLOAD, &[1]),
            "packets before a join are ignored"
        );

        assert!(rec.on_world_join(join()));
        assert_eq!(rec.state(), RecorderState::Recording);
        assert!(rec.metadata().is_some());
        assert!(!rec.on_world_join(join()), "a second join is ignored while recording");

        assert!(rec.on_packet(Direction::Inbound, S3F_CUSTOM_PAYLOAD, &[1, 2, 3]));
        rec.clock_mut().monotonic = 100;
        assert!(rec.on_packet(Direction::Outbound, C17_CUSTOM_PAYLOAD, &[4]));

        assert!(rec.stop(StopReason::WorldLeave));
        assert_eq!(rec.state(), RecorderState::Idle);
        assert_eq!(rec.sink().pushed.len(), 2);
        assert_eq!(rec.sink().pushed[0].time_ms, 0);
        assert_eq!(rec.sink().pushed[1].time_ms, 100);
        assert_eq!(rec.sink().finished.len(), 1);
        let (metadata, summary) = &rec.sink().finished[0];
        assert_eq!(metadata.server.as_deref(), Some("mc.example.net"));
        assert_eq!(summary.records, 2);
        assert_eq!(summary.duration_ms, 100);
        assert_eq!(summary.stop_reason, Some(StopReason::WorldLeave));

        assert!(!rec.stop(StopReason::VmDeath), "stop is idempotent");
        assert_eq!(rec.sink().finished.len(), 1);
        assert!(!rec.on_packet(Direction::Inbound, 1, &[9]));

        // The next join starts a fresh session.
        assert!(rec.on_world_join(JoinInfo::default()));
        assert_eq!(rec.state(), RecorderState::Recording);
        assert_eq!(rec.summary().records, 0);
    }

    #[test]
    fn a_closed_sink_never_starts() {
        let mut rec = recorder("C:/replays/run.rewind");
        rec.sink_mut().closed = true;
        assert!(!rec.on_world_join(join()));
        assert_eq!(rec.state(), RecorderState::Idle);
    }

    #[test]
    fn vm_death_and_option_off_both_finish() {
        for reason in [StopReason::VmDeath, StopReason::OptionOff] {
            let mut rec = recorder("C:/replays/run.mcpr");
            assert!(rec.on_world_join(join()));
            assert!(rec.on_packet(Direction::Inbound, S3F_CUSTOM_PAYLOAD, &[7]));
            assert!(rec.stop(reason));
            assert_eq!(rec.sink().finished.len(), 1);
            assert_eq!(rec.sink().finished[0].1.stop_reason, Some(reason));
        }
    }

    #[test]
    fn detached_stop_ends_the_session_without_waiting() {
        let mut rec = recorder("C:/replays/run.rewind");
        rec.on_world_join(join());
        rec.on_packet(Direction::Inbound, S3F_CUSTOM_PAYLOAD, &[1, 2]);
        assert!(rec.stop_detached(StopReason::WorldLeave));
        assert_eq!(rec.state(), RecorderState::Idle);
        assert_eq!(rec.sink().pushed.len(), 1, "the tail reached the sink");
        assert_eq!(rec.sink().finished.len(), 1);
        assert_eq!(
            rec.sink().finished[0].1.stop_reason,
            Some(StopReason::WorldLeave)
        );
        assert!(!rec.stop_detached(StopReason::WorldLeave), "idempotent");
    }

    #[test]
    fn ring_flushes_to_the_writer_at_the_threshold() {
        let mut rec = recorder("C:/replays/run.rewind").with_ring_capacity(8);
        rec.on_world_join(join());
        for index in 0..3u8 {
            assert!(rec.on_packet(Direction::Inbound, S3F_CUSTOM_PAYLOAD, &[index]));
        }
        assert!(rec.sink().pushed.is_empty(), "below the threshold nothing moves");
        assert_eq!(rec.ring_len(), 3);

        assert!(rec.on_packet(Direction::Inbound, S3F_CUSTOM_PAYLOAD, &[3]));
        assert_eq!(rec.ring_len(), 0, "half-full ring is handed over");
        assert_eq!(rec.sink().pushed.len(), 4);
    }

    #[test]
    fn a_busy_writer_keeps_records_buffered_and_never_blocks() {
        let mut rec = recorder("C:/replays/run.rewind").with_ring_capacity(4);
        rec.on_world_join(join());
        rec.sink_mut().busy = 1;
        assert!(rec.on_packet(Direction::Inbound, S3F_CUSTOM_PAYLOAD, &[0]));
        assert!(rec.on_packet(Direction::Inbound, S3F_CUSTOM_PAYLOAD, &[1]));
        // The push at the threshold was refused; both records are still here.
        assert_eq!(rec.ring_len(), 2);
        assert_eq!(rec.summary().dropped_records, 0);

        rec.clock_mut().monotonic = 1;
        assert!(rec.on_packet(Direction::Inbound, S3F_CUSTOM_PAYLOAD, &[2]));
        assert_eq!(rec.sink().pushed.len(), 3, "the retry drains the ring");
        assert_eq!(rec.ring_len(), 0);
    }

    #[test]
    fn snapshots_follow_the_interval() {
        let mut rec = recorder("C:/replays/run.rewind,snapshot=1");
        rec.on_world_join(join());
        rec.on_packet(Direction::Inbound, S3F_CUSTOM_PAYLOAD, &[0]);

        rec.clock_mut().monotonic = 999;
        assert!(rec.on_tick());
        assert!(rec.sink().snapshots.is_empty(), "snapshot is not due yet");

        rec.clock_mut().monotonic = 1_000;
        assert!(rec.on_tick());
        assert_eq!(rec.sink().snapshots, vec![("1000".to_owned(), 1_000)]);

        rec.clock_mut().monotonic = 1_500;
        rec.on_tick();
        assert_eq!(rec.sink().snapshots.len(), 1, "no extra snapshot inside the interval");

        rec.clock_mut().monotonic = 2_000;
        rec.on_tick();
        assert_eq!(rec.sink().snapshots.len(), 2);
        assert_eq!(rec.sink().snapshots[1].0, "2000");
        assert_eq!(rec.summary().snapshots, 2);
    }

    #[test]
    fn snapshot_waits_while_the_writer_is_busy() {
        let mut rec = recorder("C:/replays/run.rewind,snapshot=1").with_ring_capacity(4);
        rec.on_world_join(join());
        rec.on_packet(Direction::Inbound, S3F_CUSTOM_PAYLOAD, &[0]);
        // One refusal for the flush the due snapshot has to make.
        rec.sink_mut().busy = 1;

        rec.clock_mut().monotonic = 1_000;
        assert!(rec.on_tick());
        assert!(rec.sink().snapshots.is_empty(), "keyframe waits for the flush");
        assert_eq!(rec.ring_len(), 1, "nothing was lost");

        rec.clock_mut().monotonic = 1_001;
        assert!(rec.on_tick());
        assert_eq!(rec.sink().snapshots.len(), 1);
    }

    #[test]
    fn overflow_drops_with_a_marker_instead_of_blocking() {
        let mut rec = recorder("C:/replays/run.rewind").with_ring_capacity(2);
        rec.on_world_join(join());
        rec.sink_mut().busy = u32::MAX as usize;

        assert!(rec.on_packet(Direction::Inbound, S3F_CUSTOM_PAYLOAD, &[0]));
        assert!(rec.on_packet(Direction::Inbound, S3F_CUSTOM_PAYLOAD, &[1]));
        rec.clock_mut().monotonic = 10;
        assert!(
            !rec.on_packet(Direction::Inbound, S3F_CUSTOM_PAYLOAD, &[2]),
            "the overflowing record is dropped, not queued"
        );
        assert_eq!(rec.ring_len(), 2, "the ring stays bounded");
        assert_eq!(rec.summary().dropped_records, 1);
        assert_eq!(rec.summary().overflow_marks, vec![10]);

        // The writer frees up: the in-band marker rides the next flush.
        rec.sink_mut().busy = 0;
        rec.clock_mut().monotonic = 20;
        assert!(rec.flush());
        let markers: Vec<i64> = rec
            .sink()
            .pushed
            .iter()
            .filter(|record| record.packet_id == TICK_MARKER)
            .map(|record| stream::decode_tick_marker(&record.body).unwrap().unwrap())
            .collect();
        assert_eq!(markers, vec![10]);

        rec.stop(StopReason::WorldLeave);
        let (_, summary) = rec.sink().finished.last().unwrap();
        assert_eq!(summary.overflow_marks, vec![10]);
        assert_eq!(summary.dropped_records, 1);
    }

    #[test]
    fn an_mcpr_records_no_in_band_marker() {
        let mut rec = recorder("C:/replays/run.mcpr").with_ring_capacity(1);
        rec.on_world_join(join());
        rec.sink_mut().busy = u32::MAX as usize;
        assert!(rec.on_packet(Direction::Inbound, S3F_CUSTOM_PAYLOAD, &[0]));
        assert!(!rec.on_packet(Direction::Inbound, S3F_CUSTOM_PAYLOAD, &[1]));
        assert_eq!(rec.summary().overflow_marks, vec![0]);
        rec.sink_mut().busy = 0;
        assert!(rec.flush());
        assert!(
            rec.sink().pushed.iter().all(|record| record.packet_id != TICK_MARKER),
            "upstream ids are real MC ids; the marker lives in markers.json"
        );
    }

    #[test]
    fn limit_stops_the_recording() {
        let mut rec = recorder("C:/replays/run.mcpr,limit=3");
        rec.on_world_join(join());
        assert!(rec.on_packet(Direction::Inbound, S3F_CUSTOM_PAYLOAD, &[0]));
        assert!(rec.on_packet(Direction::Inbound, S3F_CUSTOM_PAYLOAD, &[1]));
        assert_eq!(rec.state(), RecorderState::Recording);
        assert!(rec.on_packet(Direction::Inbound, S3F_CUSTOM_PAYLOAD, &[2]));
        assert_eq!(rec.state(), RecorderState::Idle, "the third record hits the limit");
        let (_, summary) = &rec.sink().finished[0];
        assert_eq!(summary.records, 3);
        assert_eq!(summary.stop_reason, Some(StopReason::Limit));
        assert!(!rec.on_packet(Direction::Inbound, S3F_CUSTOM_PAYLOAD, &[3]));
    }

    #[test]
    fn oversized_records_are_dropped_before_they_are_buffered() {
        let mut rec = recorder("C:/replays/run.rewind");
        rec.on_world_join(join());
        let big = vec![0u8; MAX_RECORD_BYTES + 1];
        assert!(!rec.on_packet(Direction::Inbound, S3F_CUSTOM_PAYLOAD, &big));
        assert_eq!(rec.ring_len(), 0);
        assert_eq!(rec.summary().dropped_records, 1);
        assert_eq!(rec.summary().dropped_bytes, (MAX_RECORD_BYTES + 1) as u64);
    }

    #[test]
    fn custom_payloads_become_raw_network_events() {
        let mut rec = recorder("C:/replays/run.rewind");
        rec.on_world_join(join());
        assert!(rec.on_custom_payload(Direction::Inbound, "MC|Brand", &[1, 2, 3]));
        assert!(rec.on_custom_payload(Direction::Outbound, "lunar:apollo", &[9]));
        rec.stop(StopReason::WorldLeave);

        let records = &rec.sink().pushed;
        assert_eq!(records.len(), 2);
        let inbound = loader::decode_raw_network(&records[0].body).unwrap();
        assert_eq!(inbound.packet_id, S3F_CUSTOM_PAYLOAD);
        assert_eq!(inbound.direction, DIRECTION_CLIENTBOUND);
        assert_eq!(inbound.state, STATE_PLAY);
        assert_eq!(inbound.data[0], "MC|Brand".len() as u8);
        assert_eq!(&inbound.data[1..9], b"MC|Brand");
        assert_eq!(&inbound.data[9..], &[1, 2, 3]);

        let outbound = loader::decode_raw_network(&records[1].body).unwrap();
        assert_eq!(outbound.packet_id, C17_CUSTOM_PAYLOAD);
        assert_eq!(outbound.direction, DIRECTION_SERVERBOUND);
    }

    #[test]
    fn mcpr_records_are_plain_minecraft_packets() {
        let mut rec = recorder("C:/replays/run.mcpr");
        rec.on_world_join(join());
        assert!(rec.on_custom_payload(Direction::Inbound, "X", &[7]));
        rec.stop(StopReason::WorldLeave);
        let record = &rec.sink().pushed[0];
        assert_eq!(record.packet_id, S3F_CUSTOM_PAYLOAD);
        assert_eq!(record.body[0], 1, "channel length");
        assert_eq!(&record.body[1..2], b"X");
        assert_eq!(&record.body[2..], &[7]);
    }

    // -- full-packet capture (id + serialized body + state) ------------------

    #[test]
    fn packet_state_ids_follow_the_jvm_and_mcprotocollib() {
        // RawNetwork carries MCProtocolLib NetworkState ordinals.
        assert_eq!(PacketState::Handshake.replay_state(), STATE_HANDSHAKE);
        assert_eq!(PacketState::Status.replay_state(), STATE_STATUS);
        assert_eq!(PacketState::Login.replay_state(), STATE_LOGIN);
        assert_eq!(PacketState::Play.replay_state(), STATE_PLAY);

        // EnumConnectionState stateId: -1 handshake, 0 play, 1 status, 2 login.
        assert_eq!(
            PacketState::from_connection_state_id(-1),
            Some(PacketState::Handshake)
        );
        assert_eq!(
            PacketState::from_connection_state_id(0),
            Some(PacketState::Play)
        );
        assert_eq!(
            PacketState::from_connection_state_id(1),
            Some(PacketState::Status)
        );
        assert_eq!(
            PacketState::from_connection_state_id(2),
            Some(PacketState::Login)
        );
        assert_eq!(
            PacketState::from_connection_state_id(3),
            None,
            "no fifth connection state exists"
        );
    }

    #[test]
    fn records_keep_the_captured_direction_and_state() {
        let mut rec = recorder("C:/replays/run.rewind");
        rec.on_world_join(join());
        assert!(rec.on_packet_state(Direction::Inbound, PacketState::Login, 0x02, &[0xAA]));
        assert!(rec.on_packet_state(Direction::Outbound, PacketState::Play, 0x17, &[0xBB]));
        // on_packet is the play-state shorthand used by the plugin-message path.
        assert!(rec.on_packet(Direction::Inbound, S3F_CUSTOM_PAYLOAD, &[0xCC]));
        rec.stop(StopReason::WorldLeave);

        let decoded: Vec<_> = rec
            .sink()
            .pushed
            .iter()
            .map(|record| loader::decode_raw_network(&record.body).unwrap())
            .collect();
        assert_eq!(decoded.len(), 3);
        assert_eq!(decoded[0].packet_id, 0x02);
        assert_eq!(decoded[0].direction, DIRECTION_CLIENTBOUND);
        assert_eq!(decoded[0].state, STATE_LOGIN);
        assert_eq!(decoded[0].data, vec![0xAA]);
        assert_eq!(decoded[1].packet_id, C17_CUSTOM_PAYLOAD);
        assert_eq!(decoded[1].direction, DIRECTION_SERVERBOUND);
        assert_eq!(decoded[1].state, STATE_PLAY);
        assert_eq!(decoded[2].state, STATE_PLAY);
    }

    #[test]
    fn mcpr_keeps_id_and_body_but_has_no_state_field() {
        let mut rec = recorder("C:/replays/run.mcpr");
        rec.on_world_join(join());
        assert!(rec.on_packet_state(Direction::Outbound, PacketState::Login, 0x01, &[9, 9]));
        rec.stop(StopReason::WorldLeave);
        let record = &rec.sink().pushed[0];
        assert_eq!(record.packet_id, 0x01);
        assert_eq!(record.body, vec![9, 9]);
    }

    // -- writer sink end to end (synthetic records) --------------------------

    #[test]
    fn writer_sink_writes_a_readable_rewind_with_keyframes() {
        let dir = temp_dir("rewind");
        let path = dir.join("session.rewind");
        let spec = ReplaySpec::parse(&format!("{},snapshot=1", path.display())).unwrap();
        let mut rec = ReplayRecorder::new(spec.clone(), MockClock::default(), spawn_replay_writer(spec));
        rec.clock_mut().wall = 1_700_000_000_000;

        assert!(rec.on_world_join(join()));
        assert!(rec.on_custom_payload(Direction::Inbound, "MC|Brand", &[1, 2, 3]));
        rec.clock_mut().monotonic = 1_000;
        assert!(rec.on_tick(), "snapshot at 1 s");
        assert!(rec.on_custom_payload(Direction::Outbound, "lunar:apollo", &[4]));
        assert!(rec.stop(StopReason::WorldLeave));

        assert!(path.exists());
        assert!(!dir.join("session.rewind.tmp").exists(), "no temp file is left behind");
        let replay = Replay::open(&path).unwrap();
        assert_eq!(replay.format, ReplayFormat::LunarRewind);
        let meta = replay.rewind.as_ref().unwrap();
        assert_eq!(meta.minecraft_version, "1.8.9");
        assert_eq!(meta.minecraft_protocol_version, PROTOCOL_1_8_9);
        assert_eq!(meta.player_name, "killywilly");
        assert_eq!(meta.timestamp, 1_700_000_000_000);
        assert_eq!(
            meta.extra.get("ojbsWorld").and_then(|v| v.as_str()),
            Some("world")
        );

        let packets: Vec<_> = replay.packets().unwrap().collect::<Result<Vec<_>, _>>().unwrap();
        let raw: Vec<_> = packets.iter().filter(|p| p.packet_id == RAW_NETWORK).collect();
        assert_eq!(raw.len(), 2);
        let directions: Vec<i32> = raw
            .iter()
            .map(|p| loader::decode_raw_network(&p.body).unwrap().direction)
            .collect();
        assert_eq!(directions, vec![DIRECTION_CLIENTBOUND, DIRECTION_SERVERBOUND]);

        let snapshots = replay.snapshots().unwrap();
        assert_eq!(snapshots.len(), 1);
        assert_eq!(snapshots[0].id, "1000");
        assert_eq!(
            snapshots[0].metadata.as_ref().and_then(|m| m.timestamp),
            Some(1_000)
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn writer_sink_writes_a_readable_mcpr_with_keyframe_markers() {
        let dir = temp_dir("mcpr");
        let path = dir.join("session.mcpr");
        let spec = ReplaySpec::parse(&format!("{},snapshot=1", path.display())).unwrap();
        let mut rec = ReplayRecorder::new(spec.clone(), MockClock::default(), spawn_replay_writer(spec));
        assert!(rec.on_world_join(join()));
        assert!(rec.on_custom_payload(Direction::Inbound, "MC|Brand", &[5, 6]));
        rec.clock_mut().monotonic = 1_000;
        assert!(rec.on_tick());
        assert!(rec.stop(StopReason::WorldLeave));

        let replay = Replay::open(&path).unwrap();
        assert_eq!(replay.format, ReplayFormat::UpstreamMcpr);
        let meta = replay.upstream.as_ref().unwrap();
        assert_eq!(meta.server_name.as_deref(), Some("mc.example.net"));
        assert_eq!(meta.mcversion, "1.8.9");
        assert_eq!(meta.protocol, PROTOCOL_1_8_9);
        assert_eq!(meta.file_format_version, 14);
        assert_eq!(replay.markers.len(), 1);
        assert_eq!(replay.markers[0].name, "KEYFRAME");
        assert_eq!(replay.markers[0].time, 1_000);
        let packets: Vec<_> = replay.packets().unwrap().collect::<Result<Vec<_>, _>>().unwrap();
        assert_eq!(packets.len(), 1);
        assert_eq!(packets[0].packet_id, S3F_CUSTOM_PAYLOAD);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn writer_sink_survives_a_busy_queue_without_losing_the_tail() {
        let dir = temp_dir("busy");
        let path = dir.join("session.rewind");
        let spec = ReplaySpec::parse(&path.to_string_lossy()).unwrap();
        let mut rec = ReplayRecorder::new(spec.clone(), MockClock::default(), spawn_replay_writer(spec));
        rec.on_world_join(join());
        for index in 0..200u16 {
            rec.clock_mut().monotonic = u64::from(index);
            assert!(rec.on_packet(Direction::Inbound, S3F_CUSTOM_PAYLOAD, &index.to_be_bytes()));
        }
        assert!(rec.stop(StopReason::VmDeath));
        let replay = Replay::open(&path).unwrap();
        let packets: Vec<_> = replay.packets().unwrap().collect::<Result<Vec<_>, _>>().unwrap();
        let raw = packets.iter().filter(|p| p.packet_id == RAW_NETWORK).count();
        assert_eq!(raw, 200, "every record reached the file");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
