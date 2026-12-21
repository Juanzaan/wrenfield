//! Full world snapshots: what a keyframe stream holds and how a seek restores it.
//!
//! A Rewind keyframe stream (`snapshots/<id>/packets.dat`) is an ordinary
//! packet stream. Alongside the recorder's own events it can carry one
//! [`WorldSnapshot`] - the world-tracker state at that instant: the player, the
//! loaded entities, a chunk summary and the scoreboard. The block travels as
//! one record under [`WORLD_SNAPSHOT_ID`], an extension id outside the
//! 50-entry group-0 table so the existing event codec carries it verbatim.
//!
//! ```text
//! OJBSSNAP              magic, 8 bytes
//! version               u8, 1
//! encoding              u8, 1 = binary blocks, 2 = json
//! -- binary blocks only --
//! tag u8               1 player, 2 entities, 3 chunks, 4 scoreboard, 0 end
//! len varint           payload length
//! payload              len bytes
//! crc32 u32            big endian, over payload
//! ...
//! tag 0                end
//! ```
//!
//! The JSON encoding is the same header followed by the `WorldSnapshot`
//! document. Both encodings are checked against [`Limits`] before a length is
//! trusted, and a malformed block is an error - never a half-restored world.
//!
//! [`ReplaySession`] is the restore path: it owns a [`PlaybackState`], keeps
//! the decoded keyframe blocks, and on [`ReplaySession::seek`] loads the
//! snapshot the seek selected into the session's world state.
//!
//! Upstream `.mcpr` recordings have no snapshot streams. Their keyframes are
//! markers, and [`keyframe_times`] maps a marker named `KEYFRAME` onto the same
//! [`SnapshotPoint`] the Rewind side uses, so a seek behaves the same.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use ojbs_proto::varint::{Cursor, Writer};

use crate::error::{ReplayError, Result};
use crate::limits::Limits;
use crate::metadata::Marker;
use crate::playback::{snapshots_from_replay, PlaybackState, SnapshotPoint, SnapshotSelection};
use crate::reader::{snapshot_entry, Replay, ReplayPacket};
use crate::registry::{self, EventKind};
use crate::stream::StreamRecord;

/// Magic every snapshot block starts with.
pub const SNAPSHOT_MAGIC: [u8; 8] = *b"OJBSSNAP";
/// Block format version this build writes and reads.
pub const SNAPSHOT_VERSION: u8 = 1;

/// Registry id the world-snapshot block travels under in a keyframe stream.
///
/// Deliberately outside the group-0 table: ids 0-49 have documented bodies, and
/// an id this build has no codec for is carried verbatim by
/// [`EventBody::Unknown`](crate::event::EventBody). [`snapshot_registry`] layers
/// the name on top through [`EventRegistry::insert_with`].
pub const WORLD_SNAPSHOT_ID: i32 = 60;
/// Registry name of [`WORLD_SNAPSHOT_ID`].
pub const WORLD_SNAPSHOT_EVENT: &str = "WorldSnapshot";
/// Marker name that names a keyframe in an upstream `.mcpr`.
pub const KEYFRAME_MARKER: &str = "KEYFRAME";

const BLOCK_END: u8 = 0;
const BLOCK_PLAYER: u8 = 1;
const BLOCK_ENTITIES: u8 = 2;
const BLOCK_CHUNKS: u8 = 3;
const BLOCK_SCOREBOARD: u8 = 4;
const HEADER_LEN: usize = SNAPSHOT_MAGIC.len() + 2;

/// How a snapshot block's body is encoded.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SnapshotEncoding {
    /// `serde_json` document after the header.
    #[default]
    Json,
    /// Length-prefixed, CRC-checked blocks of primitive fields.
    Binary,
}

impl SnapshotEncoding {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Json => "json",
            Self::Binary => "binary",
        }
    }

    /// Byte stored in the block header.
    pub fn tag(&self) -> u8 {
        match self {
            Self::Json => 2,
            Self::Binary => 1,
        }
    }

    fn from_tag(tag: u8) -> Result<Self> {
        match tag {
            1 => Ok(Self::Binary),
            2 => Ok(Self::Json),
            other => Err(ReplayError::Format(format!(
                "snapshot block: unknown encoding tag {other}"
            ))),
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value.to_ascii_lowercase().as_str() {
            "json" => Some(Self::Json),
            "binary" | "bin" => Some(Self::Binary),
            _ => None,
        }
    }
}

impl std::fmt::Display for SnapshotEncoding {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

// ---------------------------------------------------------------------------
// World state
// ---------------------------------------------------------------------------

/// The local player at a keyframe.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerSnapshot {
    pub entity_id: i32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub uuid: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default)]
    pub x: f64,
    #[serde(default)]
    pub y: f64,
    #[serde(default)]
    pub z: f64,
    #[serde(default)]
    pub yaw: f32,
    #[serde(default)]
    pub pitch: f32,
    #[serde(default)]
    pub on_ground: bool,
    #[serde(default)]
    pub health: f32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dimension: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gamemode: Option<u8>,
}

impl Default for PlayerSnapshot {
    fn default() -> Self {
        Self {
            entity_id: 0,
            uuid: None,
            name: None,
            x: 0.0,
            y: 0.0,
            z: 0.0,
            yaw: 0.0,
            pitch: 0.0,
            on_ground: false,
            health: 20.0,
            dimension: None,
            gamemode: None,
        }
    }
}

/// One tracked entity.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EntitySnapshot {
    pub entity_id: i32,
    /// Tracker-side type label ("zombie", "item", "player", ...).
    #[serde(default)]
    pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub uuid: Option<String>,
    #[serde(default)]
    pub x: f64,
    #[serde(default)]
    pub y: f64,
    #[serde(default)]
    pub z: f64,
    #[serde(default)]
    pub yaw: f32,
    #[serde(default)]
    pub pitch: f32,
}

/// Loaded chunk columns, summarised.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChunkBounds {
    pub min_x: i32,
    pub min_z: i32,
    pub max_x: i32,
    pub max_z: i32,
}

impl ChunkBounds {
    /// Columns the bounds enclose.
    pub fn area(&self) -> u64 {
        let width = (i64::from(self.max_x) - i64::from(self.min_x) + 1).max(0) as u64;
        let depth = (i64::from(self.max_z) - i64::from(self.min_z) + 1).max(0) as u64;
        width.saturating_mul(depth)
    }
}

/// How many chunk columns were loaded and where.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChunksSummary {
    #[serde(default)]
    pub count: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bounds: Option<ChunkBounds>,
}

/// One scoreboard objective.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScoreboardObjective {
    pub name: String,
    #[serde(default)]
    pub display_name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub criterion: Option<String>,
}

/// One tracked score.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScoreSnapshot {
    pub objective: String,
    pub entry: String,
    #[serde(default)]
    pub value: i32,
}

/// One scoreboard team.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TeamSnapshot {
    pub name: String,
    #[serde(default)]
    pub display_name: String,
    #[serde(default)]
    pub members: Vec<String>,
}

/// The scoreboard at a keyframe.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScoreboardSnapshot {
    #[serde(default)]
    pub objectives: Vec<ScoreboardObjective>,
    #[serde(default)]
    pub scores: Vec<ScoreSnapshot>,
    #[serde(default)]
    pub teams: Vec<TeamSnapshot>,
    /// Objective shown in the sidebar, when one is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub displayed: Option<String>,
}

/// The whole tracked world at one instant.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorldSnapshot {
    /// Media time in milliseconds this state belongs to.
    #[serde(default)]
    pub time_ms: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player: Option<PlayerSnapshot>,
    #[serde(default)]
    pub entities: Vec<EntitySnapshot>,
    #[serde(default)]
    pub chunks: ChunksSummary,
    #[serde(default)]
    pub scoreboard: ScoreboardSnapshot,
}

impl WorldSnapshot {
    /// A snapshot with only a timestamp.
    pub fn at(time_ms: i64) -> Self {
        Self {
            time_ms,
            ..Self::default()
        }
    }

    /// Whether any world state is present beyond the timestamp.
    pub fn is_empty(&self) -> bool {
        self.player.is_none()
            && self.entities.is_empty()
            && self.chunks.count == 0
            && self.scoreboard.objectives.is_empty()
            && self.scoreboard.scores.is_empty()
            && self.scoreboard.teams.is_empty()
            && self.scoreboard.displayed.is_none()
    }

    /// Bounded, finite, encodable: the check every writer and reader makes.
    ///
    /// JSON has no representation for NaN or infinity, and a count that a
    /// reader will refuse should never be written, so both encodings share
    /// one gate.
    pub fn validate(&self, limits: &Limits) -> Result<()> {
        limits.check(
            "snapshot entities",
            self.entities.len(),
            limits.max_snapshot_entities,
        )?;
        limits.check(
            "snapshot objectives",
            self.scoreboard.objectives.len(),
            limits.max_snapshot_objectives,
        )?;
        limits.check(
            "snapshot scores",
            self.scoreboard.scores.len(),
            limits.max_snapshot_scores,
        )?;
        limits.check(
            "snapshot teams",
            self.scoreboard.teams.len(),
            limits.max_snapshot_objectives,
        )?;

        if let Some(player) = &self.player {
            finite("player.x", player.x)?;
            finite("player.y", player.y)?;
            finite("player.z", player.z)?;
            finite("player.yaw", f64::from(player.yaw))?;
            finite("player.pitch", f64::from(player.pitch))?;
            finite("player.health", f64::from(player.health))?;
            check_opt_str(limits, &player.uuid)?;
            check_opt_str(limits, &player.name)?;
        }
        for entity in &self.entities {
            check_str(limits, "entity kind", &entity.kind)?;
            check_opt_str(limits, &entity.uuid)?;
            finite("entity.x", entity.x)?;
            finite("entity.y", entity.y)?;
            finite("entity.z", entity.z)?;
            finite("entity.yaw", f64::from(entity.yaw))?;
            finite("entity.pitch", f64::from(entity.pitch))?;
        }
        for objective in &self.scoreboard.objectives {
            check_str(limits, "objective name", &objective.name)?;
            check_str(limits, "objective display name", &objective.display_name)?;
            if let Some(criterion) = &objective.criterion {
                check_str(limits, "objective criterion", criterion)?;
            }
        }
        for score in &self.scoreboard.scores {
            check_str(limits, "score objective", &score.objective)?;
            check_str(limits, "score entry", &score.entry)?;
        }
        for team in &self.scoreboard.teams {
            check_str(limits, "team name", &team.name)?;
            check_str(limits, "team display name", &team.display_name)?;
            for member in &team.members {
                check_str(limits, "team member", member)?;
            }
        }
        if let Some(displayed) = &self.scoreboard.displayed {
            check_str(limits, "displayed objective", displayed)?;
        }
        Ok(())
    }

    /// What the CLI lists without holding the world.
    pub fn summary(&self) -> SnapshotSummary {
        SnapshotSummary {
            time_ms: self.time_ms,
            player: self.player.as_ref().map(PlayerSummary::from),
            entities: self.entities.len(),
            chunks: self.chunks.count,
            chunk_bounds: self.chunks.bounds,
            objectives: self.scoreboard.objectives.len(),
            scores: self.scoreboard.scores.len(),
            teams: self.scoreboard.teams.len(),
        }
    }
}

fn finite(what: &str, value: f64) -> Result<()> {
    if !value.is_finite() {
        return Err(ReplayError::Format(format!(
            "snapshot {what} is {value}, which no encoding can carry"
        )));
    }
    Ok(())
}

fn check_str(limits: &Limits, what: &'static str, value: &str) -> Result<()> {
    limits.check(what, value.chars().count(), limits.max_snapshot_string)
}

fn check_opt_str(limits: &Limits, value: &Option<String>) -> Result<()> {
    if let Some(value) = value {
        check_str(limits, "snapshot string", value)?;
    }
    Ok(())
}

/// A player in a summary: who and where.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerSummary {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl From<&PlayerSnapshot> for PlayerSummary {
    fn from(player: &PlayerSnapshot) -> Self {
        Self {
            name: player.name.clone(),
            x: player.x,
            y: player.y,
            z: player.z,
        }
    }
}

/// Counts and the player position, for a listing.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SnapshotSummary {
    pub time_ms: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub player: Option<PlayerSummary>,
    pub entities: usize,
    pub chunks: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub chunk_bounds: Option<ChunkBounds>,
    pub objectives: usize,
    pub scores: usize,
    pub teams: usize,
}

// ---------------------------------------------------------------------------
// Blocks in streams
// ---------------------------------------------------------------------------

/// Anything a keyframe stream yields that can carry a snapshot block.
pub trait SnapshotRecord {
    fn packet_id(&self) -> i32;
    fn time_ms(&self) -> Option<i64>;
    fn body(&self) -> &[u8];
}

impl SnapshotRecord for StreamRecord {
    fn packet_id(&self) -> i32 {
        self.packet_id
    }
    fn time_ms(&self) -> Option<i64> {
        Some(self.time_ms)
    }
    fn body(&self) -> &[u8] {
        &self.body
    }
}

impl SnapshotRecord for ReplayPacket {
    fn packet_id(&self) -> i32 {
        self.packet_id
    }
    fn time_ms(&self) -> Option<i64> {
        self.time_ms
    }
    fn body(&self) -> &[u8] {
        &self.body
    }
}

/// One decoded block as it sat in a stream.
#[derive(Debug, Clone, PartialEq)]
pub struct SnapshotBlock {
    /// Media time of the block (its own timestamp).
    pub time_ms: i64,
    pub encoding: SnapshotEncoding,
    /// Encoded size in the stream.
    pub bytes: usize,
    pub snapshot: WorldSnapshot,
}

/// What scanning one keyframe stream found.
#[derive(Debug, Clone, Default)]
pub struct SnapshotScan {
    /// Records walked.
    pub records: usize,
    /// Snapshot blocks seen; the last one is the one kept.
    pub blocks: usize,
    /// Blocks whose stream timestamp disagreed with the block's own.
    pub time_mismatches: usize,
    pub snapshot: Option<SnapshotBlock>,
}

impl SnapshotScan {
    pub fn is_empty(&self) -> bool {
        self.snapshot.is_none()
    }
}

// ---------------------------------------------------------------------------
// Writer / reader
// ---------------------------------------------------------------------------

/// Encodes [`WorldSnapshot`]s into block bytes and stream records.
#[derive(Debug, Clone)]
pub struct SnapshotWriter {
    encoding: SnapshotEncoding,
    limits: Limits,
}

impl SnapshotWriter {
    pub fn new(encoding: SnapshotEncoding) -> Self {
        Self {
            encoding,
            limits: Limits::default(),
        }
    }

    pub fn with_limits(encoding: SnapshotEncoding, limits: Limits) -> Self {
        Self { encoding, limits }
    }

    pub fn json() -> Self {
        Self::new(SnapshotEncoding::Json)
    }

    pub fn binary() -> Self {
        Self::new(SnapshotEncoding::Binary)
    }

    pub fn encoding(&self) -> SnapshotEncoding {
        self.encoding
    }

    pub fn limits(&self) -> Limits {
        self.limits
    }

    /// The block bytes for `snapshot`.
    pub fn encode(&self, snapshot: &WorldSnapshot) -> Result<Vec<u8>> {
        snapshot.validate(&self.limits)?;
        let mut out = Vec::new();
        out.extend_from_slice(&SNAPSHOT_MAGIC);
        out.push(SNAPSHOT_VERSION);
        out.push(self.encoding.tag());
        match self.encoding {
            SnapshotEncoding::Json => {
                out.extend_from_slice(&serde_json::to_vec(snapshot)?);
            }
            SnapshotEncoding::Binary => encode_blocks(&mut out, snapshot),
        }
        self.limits
            .check("snapshot block", out.len(), self.limits.max_snapshot_bytes)?;
        Ok(out)
    }

    /// One stream record holding `snapshot`.
    pub fn record(&self, snapshot: &WorldSnapshot) -> Result<StreamRecord> {
        Ok(StreamRecord::new(
            snapshot.time_ms,
            WORLD_SNAPSHOT_ID,
            self.encode(snapshot)?,
        ))
    }

    /// A keyframe stream in the shape a recorder writes: the block between
    /// `SnapshotStart` and `SnapshotEnd`. A `TickMarker` is not included;
    /// [`encode_rewind`](crate::stream::encode_rewind) adds one per time change.
    pub fn snapshot_stream(&self, snapshot: &WorldSnapshot) -> Result<Vec<StreamRecord>> {
        let time = snapshot.time_ms;
        let start = crate::event::EventBody::SnapshotStart {
            id: time.to_string(),
        };
        let end = crate::event::EventBody::SnapshotEnd;
        Ok(vec![
            StreamRecord::new(time, start.id(), start.encode()?),
            self.record(snapshot)?,
            StreamRecord::new(time, end.id(), end.encode()?),
        ])
    }
}

/// Decodes block bytes back into [`WorldSnapshot`]s, bounded by [`Limits`].
#[derive(Debug, Clone)]
pub struct SnapshotReader {
    limits: Limits,
}

impl SnapshotReader {
    pub fn new(limits: Limits) -> Self {
        Self { limits }
    }

    pub fn limits(&self) -> Limits {
        self.limits
    }

    /// Decode one block. Fails closed: bad magic, a version this build does not
    /// know, a length past the caps, a truncated or CRC-broken block is an
    /// error, never a partially filled snapshot.
    pub fn decode(&self, bytes: &[u8]) -> Result<WorldSnapshot> {
        self.limits
            .check("snapshot block", bytes.len(), self.limits.max_snapshot_bytes)?;
        let (encoding, body) = split_header(bytes)?;
        let snapshot = match encoding {
            SnapshotEncoding::Json => {
                let snapshot: WorldSnapshot = serde_json::from_slice(body)?;
                snapshot.validate(&self.limits)?;
                snapshot
            }
            SnapshotEncoding::Binary => decode_blocks(body, &self.limits)?,
        };
        Ok(snapshot)
    }

    /// Decode the block bytes and the encoding tag that names them.
    pub fn decode_block(&self, bytes: &[u8]) -> Result<(SnapshotEncoding, WorldSnapshot)> {
        let (encoding, _) = split_header(bytes)?;
        Ok((encoding, self.decode(bytes)?))
    }

    /// Walk a keyframe stream and decode its snapshot block, if it has one.
    ///
    /// A malformed block ends the scan with an error; it is never skipped in
    /// favour of a later record.
    pub fn scan<R: SnapshotRecord>(
        &self,
        records: impl IntoIterator<Item = Result<R>>,
    ) -> Result<SnapshotScan> {
        let mut scan = SnapshotScan::default();
        for record in records {
            let record = record?;
            scan.records += 1;
            if record.packet_id() != WORLD_SNAPSHOT_ID {
                continue;
            }
            let body = record.body();
            let (encoding, snapshot) = self.decode_block(body)?;
            let time_ms = snapshot.time_ms;
            if let Some(stream_time) = record.time_ms() {
                if stream_time != time_ms {
                    scan.time_mismatches += 1;
                }
            }
            scan.blocks += 1;
            scan.snapshot = Some(SnapshotBlock {
                time_ms,
                encoding,
                bytes: body.len(),
                snapshot,
            });
        }
        Ok(scan)
    }
}

fn split_header(bytes: &[u8]) -> Result<(SnapshotEncoding, &[u8])> {
    if bytes.len() < HEADER_LEN {
        return Err(ReplayError::Truncated {
            what: "snapshot block header",
            needed: HEADER_LEN,
            remaining: bytes.len(),
        });
    }
    if bytes[..SNAPSHOT_MAGIC.len()] != SNAPSHOT_MAGIC {
        return Err(ReplayError::Format(
            "snapshot block: bad magic, expected OJBSSNAP".into(),
        ));
    }
    let version = bytes[SNAPSHOT_MAGIC.len()];
    if version != SNAPSHOT_VERSION {
        return Err(ReplayError::UnsupportedVersion {
            format: "snapshot block",
            version: i64::from(version),
        });
    }
    let encoding = SnapshotEncoding::from_tag(bytes[SNAPSHOT_MAGIC.len() + 1])?;
    Ok((encoding, &bytes[HEADER_LEN..]))
}

fn encode_blocks(out: &mut Vec<u8>, snapshot: &WorldSnapshot) {
    // The block's own timestamp leads, so a stream that loses its TickMarker
    // still restores the world at the right instant.
    ojbs_proto::varint::write_varlong(out, snapshot.time_ms);
    if let Some(player) = &snapshot.player {
        push_block(out, BLOCK_PLAYER, &encode_player(player));
    }
    push_block(out, BLOCK_ENTITIES, &encode_entities(&snapshot.entities));
    push_block(out, BLOCK_CHUNKS, &encode_chunks(&snapshot.chunks));
    push_block(
        out,
        BLOCK_SCOREBOARD,
        &encode_scoreboard(&snapshot.scoreboard),
    );
    out.push(BLOCK_END);
}

fn push_block(out: &mut Vec<u8>, tag: u8, payload: &[u8]) {
    out.push(tag);
    ojbs_proto::varint::write_varint(out, payload.len() as i32);
    out.extend_from_slice(payload);
    out.extend_from_slice(&crc32fast::hash(payload).to_be_bytes());
}

fn decode_blocks(body: &[u8], limits: &Limits) -> Result<WorldSnapshot> {
    let mut cursor = Cursor::new(body);
    let mut snapshot = WorldSnapshot {
        time_ms: cursor.read_varlong()?,
        ..WorldSnapshot::default()
    };
    let mut seen = [false; 5];
    loop {
        let tag = cursor.read_u8()?;
        if tag == BLOCK_END {
            break;
        }
        let index = tag as usize;
        if index >= seen.len() {
            return Err(ReplayError::Format(format!(
                "snapshot block: unknown tag {tag}"
            )));
        }
        if seen[index] {
            return Err(ReplayError::Format(format!(
                "snapshot block: duplicate tag {tag}"
            )));
        }
        seen[index] = true;

        let len = cursor.read_varint()?;
        if len < 0 {
            return Err(ReplayError::Format(format!(
                "snapshot block {tag}: negative length {len}"
            )));
        }
        let len = len as usize;
        limits.check("snapshot block", len, limits.max_snapshot_bytes)?;
        let payload = cursor.read_bytes(len)?;
        let raw_crc = cursor.read_bytes(4)?;
        let crc = u32::from_be_bytes([raw_crc[0], raw_crc[1], raw_crc[2], raw_crc[3]]);
        let actual = crc32fast::hash(payload);
        if crc != actual {
            return Err(ReplayError::Format(format!(
                "snapshot block {tag}: crc {crc:08x} does not match payload {actual:08x}"
            )));
        }

        let mut block = Cursor::new(payload);
        match tag {
            BLOCK_PLAYER => snapshot.player = Some(decode_player(&mut block, limits)?),
            BLOCK_ENTITIES => snapshot.entities = decode_entities(&mut block, limits)?,
            BLOCK_CHUNKS => snapshot.chunks = decode_chunks(&mut block)?,
            BLOCK_SCOREBOARD => snapshot.scoreboard = decode_scoreboard(&mut block, limits)?,
            _ => unreachable!("tag range checked above"),
        }
        if !block.is_empty() {
            return Err(ReplayError::Format(format!(
                "snapshot block {tag}: {} trailing bytes",
                block.remaining()
            )));
        }
    }
    if !cursor.is_empty() {
        return Err(ReplayError::Format(format!(
            "snapshot block: {} bytes after the end tag",
            cursor.remaining()
        )));
    }
    snapshot.validate(limits)?;
    Ok(snapshot)
}

fn write_opt_string(w: &mut Writer, value: Option<&str>) {
    match value {
        Some(value) => {
            w.write_bool(true);
            w.write_string(value);
        }
        None => w.write_bool(false),
    }
}

fn read_opt_string(c: &mut Cursor, max: usize) -> Result<Option<String>> {
    if c.read_bool()? {
        Ok(Some(c.read_string(max)?))
    } else {
        Ok(None)
    }
}

fn read_count(c: &mut Cursor, max: usize, what: &'static str) -> Result<usize> {
    let value = c.read_varint()?;
    if value < 0 {
        return Err(ReplayError::Format(format!("{what}: negative count {value}")));
    }
    let value = value as usize;
    if value > max {
        return Err(ReplayError::Bounds {
            what,
            len: value,
            max,
        });
    }
    Ok(value)
}

fn encode_player(player: &PlayerSnapshot) -> Vec<u8> {
    let mut w = Writer::new();
    w.write_varint(player.entity_id);
    write_opt_string(&mut w, player.uuid.as_deref());
    write_opt_string(&mut w, player.name.as_deref());
    w.write_double(player.x);
    w.write_double(player.y);
    w.write_double(player.z);
    w.write_float(player.yaw);
    w.write_float(player.pitch);
    w.write_bool(player.on_ground);
    w.write_float(player.health);
    match player.dimension {
        Some(dimension) => {
            w.write_bool(true);
            w.write_varint(dimension);
        }
        None => w.write_bool(false),
    }
    match player.gamemode {
        Some(gamemode) => {
            w.write_bool(true);
            w.write_u8(gamemode);
        }
        None => w.write_bool(false),
    }
    w.into_inner()
}

fn decode_player(c: &mut Cursor, limits: &Limits) -> Result<PlayerSnapshot> {
    let max = limits.max_snapshot_string;
    Ok(PlayerSnapshot {
        entity_id: c.read_varint()?,
        uuid: read_opt_string(c, max)?,
        name: read_opt_string(c, max)?,
        x: c.read_double()?,
        y: c.read_double()?,
        z: c.read_double()?,
        yaw: c.read_float()?,
        pitch: c.read_float()?,
        on_ground: c.read_bool()?,
        health: c.read_float()?,
        dimension: if c.read_bool()? {
            Some(c.read_varint()?)
        } else {
            None
        },
        gamemode: if c.read_bool()? {
            Some(c.read_u8()?)
        } else {
            None
        },
    })
}

fn encode_entities(entities: &[EntitySnapshot]) -> Vec<u8> {
    let mut w = Writer::new();
    w.write_varint(entities.len() as i32);
    for entity in entities {
        w.write_varint(entity.entity_id);
        w.write_string(&entity.kind);
        write_opt_string(&mut w, entity.uuid.as_deref());
        w.write_double(entity.x);
        w.write_double(entity.y);
        w.write_double(entity.z);
        w.write_float(entity.yaw);
        w.write_float(entity.pitch);
    }
    w.into_inner()
}

fn decode_entities(c: &mut Cursor, limits: &Limits) -> Result<Vec<EntitySnapshot>> {
    let count = read_count(c, limits.max_snapshot_entities, "snapshot entities")?;
    let max = limits.max_snapshot_string;
    let mut entities = Vec::with_capacity(count);
    for _ in 0..count {
        entities.push(EntitySnapshot {
            entity_id: c.read_varint()?,
            kind: c.read_string(max)?,
            uuid: read_opt_string(c, max)?,
            x: c.read_double()?,
            y: c.read_double()?,
            z: c.read_double()?,
            yaw: c.read_float()?,
            pitch: c.read_float()?,
        });
    }
    Ok(entities)
}

fn encode_chunks(chunks: &ChunksSummary) -> Vec<u8> {
    let mut w = Writer::new();
    w.write_varint(chunks.count.min(i32::MAX as usize) as i32);
    match &chunks.bounds {
        Some(bounds) => {
            w.write_bool(true);
            w.write_varint(bounds.min_x);
            w.write_varint(bounds.min_z);
            w.write_varint(bounds.max_x);
            w.write_varint(bounds.max_z);
        }
        None => w.write_bool(false),
    }
    w.into_inner()
}

fn decode_chunks(c: &mut Cursor) -> Result<ChunksSummary> {
    let count = read_count(c, i32::MAX as usize, "snapshot chunks")?;
    let bounds = if c.read_bool()? {
        Some(ChunkBounds {
            min_x: c.read_varint()?,
            min_z: c.read_varint()?,
            max_x: c.read_varint()?,
            max_z: c.read_varint()?,
        })
    } else {
        None
    };
    Ok(ChunksSummary { count, bounds })
}

fn encode_scoreboard(scoreboard: &ScoreboardSnapshot) -> Vec<u8> {
    let mut w = Writer::new();
    w.write_varint(scoreboard.objectives.len() as i32);
    for objective in &scoreboard.objectives {
        w.write_string(&objective.name);
        w.write_string(&objective.display_name);
        write_opt_string(&mut w, objective.criterion.as_deref());
    }
    w.write_varint(scoreboard.scores.len() as i32);
    for score in &scoreboard.scores {
        w.write_string(&score.objective);
        w.write_string(&score.entry);
        w.write_int(score.value);
    }
    w.write_varint(scoreboard.teams.len() as i32);
    for team in &scoreboard.teams {
        w.write_string(&team.name);
        w.write_string(&team.display_name);
        w.write_varint(team.members.len() as i32);
        for member in &team.members {
            w.write_string(member);
        }
    }
    write_opt_string(&mut w, scoreboard.displayed.as_deref());
    w.into_inner()
}

fn decode_scoreboard(c: &mut Cursor, limits: &Limits) -> Result<ScoreboardSnapshot> {
    let max = limits.max_snapshot_string;

    let count = read_count(c, limits.max_snapshot_objectives, "snapshot objectives")?;
    let mut objectives = Vec::with_capacity(count);
    for _ in 0..count {
        objectives.push(ScoreboardObjective {
            name: c.read_string(max)?,
            display_name: c.read_string(max)?,
            criterion: read_opt_string(c, max)?,
        });
    }

    let count = read_count(c, limits.max_snapshot_scores, "snapshot scores")?;
    let mut scores = Vec::with_capacity(count);
    for _ in 0..count {
        scores.push(ScoreSnapshot {
            objective: c.read_string(max)?,
            entry: c.read_string(max)?,
            value: c.read_int()?,
        });
    }

    let count = read_count(c, limits.max_snapshot_objectives, "snapshot teams")?;
    let mut teams = Vec::with_capacity(count);
    for _ in 0..count {
        let name = c.read_string(max)?;
        let display_name = c.read_string(max)?;
        let members = read_count(c, limits.max_snapshot_scores, "team members")?;
        let mut list = Vec::with_capacity(members);
        for _ in 0..members {
            list.push(c.read_string(max)?);
        }
        teams.push(TeamSnapshot {
            name,
            display_name,
            members: list,
        });
    }

    Ok(ScoreboardSnapshot {
        objectives,
        scores,
        teams,
        displayed: read_opt_string(c, max)?,
    })
}

// ---------------------------------------------------------------------------
// Registry extension
// ---------------------------------------------------------------------------

/// The group-0 registry with [`WORLD_SNAPSHOT_ID`] layered on, opaque so the
/// block's bytes are carried verbatim.
pub fn snapshot_registry() -> crate::registry::EventRegistry {
    let mut registry = crate::registry::EventRegistry::lunar();
    registry.insert_with(
        WORLD_SNAPSHOT_ID,
        WORLD_SNAPSHOT_EVENT,
        EventKind::Snapshot,
        crate::event::EventCodec::Opaque,
    );
    registry
}

// ---------------------------------------------------------------------------
// Keyframe markers
// ---------------------------------------------------------------------------

/// Whether a marker names a keyframe (`KEYFRAME`, case-insensitive).
pub fn is_keyframe_marker(marker: &Marker) -> bool {
    marker.name.eq_ignore_ascii_case(KEYFRAME_MARKER)
}

/// Keyframe times named by `.mcpr` markers, in file order, negatives clamped.
pub fn keyframe_times(markers: &[Marker]) -> Vec<i64> {
    markers
        .iter()
        .filter(|marker| is_keyframe_marker(marker))
        .map(|marker| marker.time.max(0))
        .collect()
}

/// The marker that represents a snapshot point upstream.
pub fn keyframe_marker(time_ms: i64) -> Marker {
    Marker {
        time: time_ms,
        name: KEYFRAME_MARKER.to_owned(),
        extra: BTreeMap::new(),
    }
}

// ---------------------------------------------------------------------------
// Catalog
// ---------------------------------------------------------------------------

/// One snapshot point as listed by `ojbs-replay snapshots`.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SnapshotPointInfo {
    /// Stream id: the `snapshots/<id>/` directory name, or the keyframe time
    /// as a string for an upstream marker.
    pub id: String,
    pub time_ms: i64,
    /// Container entry holding the stream, when there is one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub entry: Option<String>,
    pub bytes: usize,
    /// Records walked in the stream.
    pub packets: usize,
    /// Encoding of the snapshot block, when the stream carries one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub encoding: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub summary: Option<SnapshotSummary>,
}

/// Every snapshot point of one replay with its contents summary.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SnapshotCatalog {
    pub path: String,
    pub format: String,
    pub count: usize,
    pub points: Vec<SnapshotPointInfo>,
}

impl SnapshotCatalog {
    /// List a replay's snapshot points. An upstream recording contributes its
    /// `KEYFRAME` markers (no embedded state); a Rewind contributes its
    /// snapshot streams, decoded when they carry a block.
    pub fn from_replay(replay: &Replay) -> Result<Self> {
        let points = snapshots_from_replay(replay);
        replay
            .limits
            .check("snapshots", points.len(), replay.limits.max_snapshots)?;
        let reader = SnapshotReader::new(replay.limits);
        let mut rows = Vec::with_capacity(points.len());
        for point in points {
            let mut row = SnapshotPointInfo {
                id: point.id.clone(),
                time_ms: point.time_ms,
                entry: None,
                bytes: 0,
                packets: 0,
                encoding: None,
                summary: None,
            };
            if let Some((bytes, packets)) = replay.snapshot_stream(&point.id)? {
                row.entry = Some(snapshot_entry(&point.id));
                row.bytes = bytes;
                let scan = reader.scan(packets)?;
                row.packets = scan.records;
                if let Some(block) = scan.snapshot {
                    row.encoding = Some(block.encoding.as_str());
                    row.summary = Some(block.snapshot.summary());
                }
            }
            rows.push(row);
        }
        Ok(Self {
            path: replay.source().display().to_string(),
            format: replay.format.as_str().to_owned(),
            count: rows.len(),
            points: rows,
        })
    }
}

// ---------------------------------------------------------------------------
// Session
// ---------------------------------------------------------------------------

/// What one seek restored.
#[derive(Debug, Clone, PartialEq)]
pub struct SeekReport {
    /// The keyframe the playhead selected, if any.
    pub selection: Option<SnapshotSelection>,
    /// Whether a world snapshot was loaded.
    pub restored: bool,
    /// Media time of the restored snapshot.
    pub world_time_ms: Option<i64>,
    /// Entities in the restored world.
    pub world_entities: usize,
}

/// A playback timeline plus the decoded keyframes it seeks into.
///
/// [`ReplaySession::seek`] moves the playhead and replaces the session world
/// with the selected keyframe's snapshot. A keyframe with no embedded block
/// (an upstream marker, or a stream that only holds recorder events) leaves
/// the world empty rather than stale.
#[derive(Debug, Clone)]
pub struct ReplaySession {
    playback: PlaybackState,
    blocks: BTreeMap<String, SnapshotBlock>,
    world: Option<WorldSnapshot>,
    restores: usize,
}

impl ReplaySession {
    /// Load a replay's timeline and keyframes.
    pub fn from_replay(replay: &Replay) -> Result<Self> {
        let playback = PlaybackState::from_replay(replay)?;
        let points: Vec<SnapshotPoint> = playback.snapshots().to_vec();
        replay
            .limits
            .check("snapshots", points.len(), replay.limits.max_snapshots)?;
        let reader = SnapshotReader::new(replay.limits);
        let mut blocks = BTreeMap::new();
        let mut retained = 0usize;
        for point in points {
            if let Some((_, packets)) = replay.snapshot_stream(&point.id)? {
                let scan = reader.scan(packets)?;
                if let Some(block) = scan.snapshot {
                    // Every decoded keyframe stays in memory for the life of
                    // the session; cap the sum, not just each block.
                    retained = retained.saturating_add(block.bytes);
                    replay.limits.check(
                        "retained snapshots",
                        retained,
                        replay.limits.max_snapshot_total_bytes,
                    )?;
                    blocks.insert(point.id, block);
                }
            }
        }
        Ok(Self {
            playback,
            blocks,
            world: None,
            restores: 0,
        })
    }

    /// Build from an already normalised timeline.
    pub fn from_playback(playback: PlaybackState) -> Self {
        Self {
            playback,
            blocks: BTreeMap::new(),
            world: None,
            restores: 0,
        }
    }

    pub fn playback(&self) -> &PlaybackState {
        &self.playback
    }

    pub fn playback_mut(&mut self) -> &mut PlaybackState {
        &mut self.playback
    }

    /// The world state restored by the last seek.
    pub fn world(&self) -> Option<&WorldSnapshot> {
        self.world.as_ref()
    }

    /// Keyframe blocks loaded, by stream id.
    pub fn blocks(&self) -> &BTreeMap<String, SnapshotBlock> {
        &self.blocks
    }

    pub fn block(&self, id: &str) -> Option<&SnapshotBlock> {
        self.blocks.get(id)
    }

    /// Successful restores so far.
    pub fn restores(&self) -> usize {
        self.restores
    }

    /// Move the playhead to `target_ms` and restore the selected keyframe.
    pub fn seek(&mut self, target_ms: i64) -> SeekReport {
        let selection = self.playback.seek(target_ms);
        let mut report = SeekReport {
            selection,
            restored: false,
            world_time_ms: None,
            world_entities: 0,
        };
        self.world = None;
        if let Some(selection) = &report.selection {
            if let Some(block) = self.blocks.get(&selection.id) {
                self.world = Some(block.snapshot.clone());
                report.restored = true;
                report.world_time_ms = Some(block.time_ms);
                report.world_entities = block.snapshot.entities.len();
                self.restores += 1;
            }
        }
        report
    }

    /// Restore one named keyframe without moving the playhead.
    pub fn restore(&mut self, id: &str) -> Option<&WorldSnapshot> {
        match self.blocks.get(id) {
            Some(block) => {
                self.world = Some(block.snapshot.clone());
                self.restores += 1;
                self.world.as_ref()
            }
            None => None,
        }
    }
}

// ---------------------------------------------------------------------------
// Naming
// ---------------------------------------------------------------------------

/// The registry name of `id`, including this module's extension.
pub fn event_name(id: i32) -> std::borrow::Cow<'static, str> {
    if id == WORLD_SNAPSHOT_ID {
        std::borrow::Cow::Borrowed(WORLD_SNAPSHOT_EVENT)
    } else {
        registry::name_of(id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn limits() -> Limits {
        Limits::default()
    }

    fn sample() -> WorldSnapshot {
        let mut snapshot = WorldSnapshot::at(1_500);
        snapshot.player = Some(PlayerSnapshot {
            entity_id: 7,
            uuid: Some("069a79f4-44e9-4726-a5be-fca90e38aaf5".into()),
            name: Some("killywilly".into()),
            x: 1.5,
            y: 64.0,
            z: -3.25,
            yaw: 90.0,
            pitch: -12.5,
            on_ground: true,
            health: 18.5,
            dimension: Some(0),
            gamemode: Some(1),
        });
        snapshot.entities = vec![
            EntitySnapshot {
                entity_id: 12,
                kind: "zombie".into(),
                uuid: None,
                x: 2.0,
                y: 63.0,
                z: -3.0,
                yaw: 0.0,
                pitch: 0.0,
            },
            EntitySnapshot {
                entity_id: 13,
                kind: "item".into(),
                uuid: Some("00000000-0000-0000-0000-00000000000d".into()),
                x: 1.0,
                y: 64.0,
                z: -2.0,
                yaw: 45.0,
                pitch: 5.0,
            },
        ];
        snapshot.chunks = ChunksSummary {
            count: 49,
            bounds: Some(ChunkBounds {
                min_x: -3,
                min_z: -4,
                max_x: 3,
                max_z: 2,
            }),
        };
        snapshot.scoreboard = ScoreboardSnapshot {
            objectives: vec![ScoreboardObjective {
                name: "health".into(),
                display_name: "Health".into(),
                criterion: Some("health".into()),
            }],
            scores: vec![ScoreSnapshot {
                objective: "health".into(),
                entry: "killywilly".into(),
                value: 18,
            }],
            teams: vec![TeamSnapshot {
                name: "red".into(),
                display_name: "Red".into(),
                members: vec!["killywilly".into()],
            }],
            displayed: Some("health".into()),
        };
        snapshot
    }

    #[test]
    fn both_encodings_round_trip() {
        let source = sample();
        for encoding in [SnapshotEncoding::Json, SnapshotEncoding::Binary] {
            let writer = SnapshotWriter::new(encoding);
            let bytes = writer.encode(&source).unwrap();
            assert_eq!(&bytes[..8], &SNAPSHOT_MAGIC);
            assert_eq!(bytes[8], SNAPSHOT_VERSION);
            assert_eq!(bytes[9], encoding.tag());
            let (read_encoding, decoded) = SnapshotReader::new(limits()).decode_block(&bytes).unwrap();
            assert_eq!(read_encoding, encoding);
            assert_eq!(decoded, source, "{encoding}");
            // The summary count and the bounds agree: 7x7 columns.
            assert_eq!(decoded.chunks.bounds.unwrap().area(), 49);
        }
    }

    #[test]
    fn binary_is_smaller_than_json_for_the_same_world() {
        let source = sample();
        let json = SnapshotWriter::json().encode(&source).unwrap();
        let binary = SnapshotWriter::binary().encode(&source).unwrap();
        assert!(binary.len() < json.len(), "{} vs {}", binary.len(), json.len());
    }

    #[test]
    fn empty_world_round_trips_and_summarises() {
        let source = WorldSnapshot::at(0);
        assert!(source.is_empty());
        let bytes = SnapshotWriter::binary().encode(&source).unwrap();
        let decoded = SnapshotReader::new(limits()).decode(&bytes).unwrap();
        assert_eq!(decoded, source);
        let summary = decoded.summary();
        assert_eq!(summary.time_ms, 0);
        assert!(summary.player.is_none());
        assert_eq!(summary.entities, 0);
    }

    #[test]
    fn malformed_blocks_fail_closed() {
        let reader = SnapshotReader::new(limits());
        let world = sample();

        // Bad magic.
        assert!(matches!(
            reader.decode(b"XXXXXXXX\x01\x02payload"),
            Err(ReplayError::Format(_))
        ));
        // Too short for a header.
        assert!(matches!(
            reader.decode(b"OJB"),
            Err(ReplayError::Truncated { .. })
        ));
        // Wrong version.
        let mut bytes = SnapshotWriter::json().encode(&world).unwrap();
        bytes[8] = 99;
        assert!(matches!(
            reader.decode(&bytes),
            Err(ReplayError::UnsupportedVersion { .. })
        ));
        // Unknown encoding.
        bytes[8] = SNAPSHOT_VERSION;
        bytes[9] = 9;
        assert!(matches!(reader.decode(&bytes), Err(ReplayError::Format(_))));

        // Truncated at every meaningful boundary.
        let full = SnapshotWriter::binary().encode(&world).unwrap();
        for cut in [HEADER_LEN, HEADER_LEN + 1, full.len() - 1] {
            assert!(reader.decode(&full[..cut]).is_err(), "cut at {cut}");
        }

        // Corrupted CRC (the four bytes before the end tag).
        let mut corrupt = full.clone();
        let crc_byte = corrupt.len() - 2;
        corrupt[crc_byte] ^= 0xff;
        assert!(matches!(reader.decode(&corrupt), Err(ReplayError::Format(_))));

        // JSON trailing garbage.
        let mut json = SnapshotWriter::json().encode(&world).unwrap();
        json.extend_from_slice(b"x");
        assert!(reader.decode(&json).is_err());

        // JSON that is not a snapshot at all.
        let mut json = SnapshotWriter::json().encode(&world).unwrap();
        json.truncate(HEADER_LEN);
        json.extend_from_slice(b"{\"player\":");
        assert!(reader.decode(&json).is_err());
    }

    fn binary_header() -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(&SNAPSHOT_MAGIC);
        out.push(SNAPSHOT_VERSION);
        out.push(SnapshotEncoding::Binary.tag());
        // The block timestamp leads the block table.
        ojbs_proto::varint::write_varlong(&mut out, 0);
        out
    }

    fn frame(tag: u8, payload: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        out.push(tag);
        ojbs_proto::varint::write_varint(&mut out, payload.len() as i32);
        out.extend_from_slice(payload);
        out.extend_from_slice(&crc32fast::hash(payload).to_be_bytes());
        out
    }

    #[test]
    fn block_table_errors_fail_closed() {
        let reader = SnapshotReader::new(limits());

        // Unknown tag.
        let mut bytes = binary_header();
        bytes.extend(frame(9, &[]));
        bytes.push(BLOCK_END);
        assert!(matches!(reader.decode(&bytes), Err(ReplayError::Format(_))));

        // Duplicate tag.
        let mut bytes = binary_header();
        bytes.extend(frame(BLOCK_ENTITIES, &encode_entities(&[])));
        bytes.extend(frame(BLOCK_ENTITIES, &encode_entities(&[])));
        bytes.push(BLOCK_END);
        assert!(matches!(reader.decode(&bytes), Err(ReplayError::Format(_))));

        // Missing end tag.
        let mut bytes = binary_header();
        bytes.extend(frame(BLOCK_ENTITIES, &encode_entities(&[])));
        assert!(matches!(reader.decode(&bytes), Err(ReplayError::Truncated { .. })));

        // Bytes after the end tag.
        let mut bytes = binary_header();
        bytes.push(BLOCK_END);
        bytes.push(0);
        assert!(matches!(reader.decode(&bytes), Err(ReplayError::Format(_))));

        // A block whose payload has trailing bytes.
        let mut payload = encode_entities(&[]);
        payload.push(0xff);
        let mut bytes = binary_header();
        bytes.extend(frame(BLOCK_ENTITIES, &payload));
        bytes.push(BLOCK_END);
        assert!(matches!(reader.decode(&bytes), Err(ReplayError::Format(_))));
    }

    #[test]
    fn counts_are_capped_before_allocation() {
        let world = sample();
        let mut tight = Limits::default();
        tight.max_snapshot_entities = 1;
        let bytes = SnapshotWriter::binary().encode(&world).unwrap();
        assert!(matches!(
            SnapshotReader::new(tight).decode(&bytes),
            Err(ReplayError::Bounds { .. })
        ));

        // The writer refuses what the reader would refuse.
        assert!(matches!(
            SnapshotWriter::with_limits(SnapshotEncoding::Binary, tight).encode(&world),
            Err(ReplayError::Bounds { .. })
        ));

        // A byte-length cap smaller than the block.
        let mut small = Limits::default();
        small.max_snapshot_bytes = 8;
        assert!(matches!(
            SnapshotReader::new(small).decode(&bytes),
            Err(ReplayError::Bounds { .. })
        ));
    }

    #[test]
    fn non_finite_positions_are_refused() {
        let mut world = sample();
        world.player.as_mut().unwrap().x = f64::NAN;
        assert!(matches!(
            SnapshotWriter::json().encode(&world),
            Err(ReplayError::Format(_))
        ));
        assert!(matches!(
            SnapshotWriter::binary().encode(&world),
            Err(ReplayError::Format(_))
        ));
    }

    #[test]
    fn scan_finds_the_block_and_counts_time_mismatches() {
        let world = sample();
        let records = SnapshotWriter::binary().snapshot_stream(&world).unwrap();
        let scan = SnapshotReader::new(limits())
            .scan(records.into_iter().map(Ok))
            .unwrap();
        assert_eq!(scan.records, 3);
        assert_eq!(scan.blocks, 1);
        assert_eq!(scan.time_mismatches, 0);
        let block = scan.snapshot.unwrap();
        assert_eq!(block.time_ms, 1_500);
        assert_eq!(block.encoding, SnapshotEncoding::Binary);
        assert_eq!(block.snapshot, world);

        // A stream record stamped elsewhere than the block is counted, and the
        // block's own time wins.
        let body = SnapshotWriter::binary().encode(&world).unwrap();
        let record = StreamRecord::new(99, WORLD_SNAPSHOT_ID, body);
        let scan = SnapshotReader::new(limits())
            .scan([Ok(record)])
            .unwrap();
        assert_eq!(scan.time_mismatches, 1);
        assert_eq!(scan.snapshot.unwrap().time_ms, 1_500);
    }

    #[test]
    fn scan_fails_closed_on_a_malformed_block() {
        let records = vec![
            Ok(StreamRecord::new(0, WORLD_SNAPSHOT_ID, b"garbage".to_vec())),
            Ok(StreamRecord::new(0, registry::TICK_MARKER, vec![])),
        ];
        assert!(SnapshotReader::new(limits()).scan(records).is_err());
    }

    #[test]
    fn keyframe_markers_map_by_name_only() {
        let markers = vec![
            Marker {
                time: 0,
                name: "KEYFRAME".into(),
                extra: BTreeMap::new(),
            },
            Marker {
                time: 250,
                name: "keyframe".into(),
                extra: BTreeMap::new(),
            },
            Marker {
                time: 400,
                name: "CUT".into(),
                extra: BTreeMap::new(),
            },
            Marker {
                time: -5,
                name: "KeyFrame".into(),
                extra: BTreeMap::new(),
            },
        ];
        assert_eq!(keyframe_times(&markers), vec![0, 250, 0]);
        assert!(is_keyframe_marker(&markers[0]));
        assert!(!is_keyframe_marker(&markers[2]));
        assert_eq!(keyframe_marker(700).name, KEYFRAME_MARKER);
    }

    #[test]
    fn registry_extension_names_the_block_without_touching_group_0() {
        let registry = snapshot_registry();
        assert_eq!(registry.name(WORLD_SNAPSHOT_ID), WORLD_SNAPSHOT_EVENT);
        assert_eq!(registry.kind(WORLD_SNAPSHOT_ID), Some(EventKind::Snapshot));
        assert_eq!(registry.len(), crate::registry::LUNAR_EVENT_COUNT + 1);
        // Group 0 is untouched.
        assert_eq!(crate::registry::lookup(WORLD_SNAPSHOT_ID), None);
        assert_eq!(event_name(WORLD_SNAPSHOT_ID), WORLD_SNAPSHOT_EVENT);
        assert_eq!(event_name(registry::TICK_MARKER), "TickMarker");
    }
}
