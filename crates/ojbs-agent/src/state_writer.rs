//! World-tracker side of the `state=` snapshot.
//!
//! The inbound whole-packet breakpoint (`ek.a(ChannelHandlerContext, ff)`) hands one
//! re-serialized packet body per play packet to [`WorldTracker`] through a bounded channel;
//! the tracker thread decodes it with the typed [`ClientboundPacket`] decoder and folds it
//! into [`ojbs_proto::world::WorldState`]. Nothing on the Netty thread decodes or blocks:
//! the hook only does a `try_send`.
//!
//! [`TrackerSnapshot`] is the bounded projection the tick hook merges into the atomic
//! `state=` JSON: chunk count, entity count plus the nearest rows, the tracked player
//! position/dimension cross-checked against the direct JNI reads, the sidebar objective and
//! its top rows, `OjbsWorld.setTeamMarkers` rows derived from the scoreboard teams and the
//! player list, and the packet/tick counters.
//!
//! Ceilings come from [`WorldConfig`] (see [`default_world_config`]); full chunk sections
//! stay off, so a chunk is kept as per-section non-air counts plus a sparse block list.

use std::collections::HashMap;
use std::fmt::Write as _;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, SyncSender};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use ojbs_core::game_state::GameState;
use ojbs_proto::play::ClientboundPacket;
use ojbs_proto::world::{Entity, EntityKind, WorldConfig, WorldState};

/// Nearest-entity rows carried in the snapshot.
pub const NEAREST_ENTITY_ROWS: usize = 8;
/// Sidebar rows carried in the snapshot (vanilla sidebar limit).
pub const MAX_SCORE_ROWS: usize = 15;
/// Team marker rows kept (mirrors `OjbsWorld.MAX_TEAM_MARKERS` / `render::MAX_TEAM_MARKER_ROWS`).
pub const MAX_TEAM_MARKER_ROWS: usize = 64;
/// Longest name kept in a team marker row (mirrors `OjbsWorld.MAX_TEAM_NAME_CHARS`).
pub const MAX_TEAM_MARKER_NAME_CHARS: usize = 32;
/// Health / max health used when the tracker has no health for a marker entity.
pub const TEAM_MARKER_DEFAULT_HEALTH: f32 = 20.0;
/// Marker colour when the team has none (mirrors `OjbsWorld.TEAM_DEFAULT_COLOR`).
pub const TEAM_MARKER_DEFAULT_COLOR: u32 = 0xFFFF_FFFF;
/// Vanilla world coordinate limit; the Java parser drops rows outside it.
pub const MAX_TEAM_MARKER_COORD: f64 = 3.0e7;
/// Largest per-axis gap between the tracker position and the direct JNI read that still
/// counts as agreeing. The two reads happen at different moments (server packet vs. tick)
/// and a moving player covers a few blocks between them; a teleport or a desync is larger.
pub const POSITION_AGREE_TOLERANCE: f64 = 8.0;
/// Packets queued between the Netty breakpoint and the tracker thread.
pub const TRACKER_QUEUE_DEPTH: usize = 256;
/// Minimum wall-clock spacing between publishes of the tracker summary. The snapshot is
/// written every two ticks (10 Hz), so a 50 ms gate never makes it stale by a full write.
pub const SUMMARY_PUBLISH_INTERVAL: Duration = Duration::from_millis(50);

/// Tracker ceilings for the in-game agent.
///
/// WorldConfig is the single place every collection ceiling lives: the caps below are the
/// library defaults with the two collections that grow with the world (loaded chunks, sparse
/// non-air blocks per chunk) tightened, because the tracker shares the game's heap. Full
/// chunk sections stay off (`store_full_sections: false`): the snapshot reads summaries,
/// never block arrays, so only per-section counts and the sparse non-air list are kept.
pub fn default_world_config() -> WorldConfig {
    WorldConfig {
        max_entities: 2048,
        max_chunks: 512,
        max_blocks_per_chunk: 8192,
        max_scoreboard_entries: 1024,
        store_full_sections: false,
        ..WorldConfig::default()
    }
}

// ---------------------------------------------------------------------------
// Snapshot projection
// ---------------------------------------------------------------------------

/// One nearest-entity row.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct NearEntity {
    pub id: i32,
    /// Coarse kind: `player`, `mob`, `object`, `painting`, `experience_orb`, `global`.
    pub kind: String,
    /// Blocks from the local player, two decimals.
    pub distance: f64,
}

impl Default for NearEntity {
    fn default() -> Self {
        Self {
            id: 0,
            kind: String::new(),
            distance: 0.0,
        }
    }
}

/// Entity table summary: the count and the closest rows.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct EntitySummary {
    pub count: usize,
    pub nearest: Vec<NearEntity>,
}

/// Local player as the packet tracker knows it, cross-checked against the direct JNI reads.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TrackerPlayer {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub dimension: i32,
    /// The tracker saw Join Game (a local entity id exists).
    pub known: bool,
    /// The tracker saw an absolute Player Position And Look.
    pub position_seen: bool,
    /// Largest per-axis gap to the direct read, three decimals.
    pub position_delta: f64,
    /// `position_delta` within [`POSITION_AGREE_TOLERANCE`].
    pub position_agrees: bool,
    /// Tracker dimension equals the direct read.
    pub dimension_agrees: bool,
}

impl Default for TrackerPlayer {
    fn default() -> Self {
        Self {
            x: 0.0,
            y: 0.0,
            z: 0.0,
            dimension: 0,
            known: false,
            position_seen: false,
            position_delta: 0.0,
            position_agrees: false,
            dimension_agrees: false,
        }
    }
}

impl TrackerPlayer {
    /// Fill the cross-check fields from the direct JNI read in `state`.
    pub fn cross_check(&mut self, state: &GameState) {
        self.dimension_agrees = self.known && self.dimension == state.dimension;
        if !self.known || !self.position_seen {
            // No tracked position yet: a delta would be measured against the origin and
            // read as a desync. `known` / `position_seen` say why nothing is compared.
            self.position_delta = 0.0;
            self.position_agrees = false;
            return;
        }
        let delta = (self.x - state.x)
            .abs()
            .max((self.y - state.y).abs())
            .max((self.z - state.z).abs());
        self.position_delta = (delta * 1000.0).round() / 1000.0;
        self.position_agrees = delta <= POSITION_AGREE_TOLERANCE;
    }
}

/// One sidebar row.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ScoreRow {
    pub entry: String,
    pub score: i32,
}

/// Sidebar summary: the displayed objective and its top rows.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ScoreboardSummary {
    /// Objective name (the internal id), empty when no sidebar is displayed.
    pub objective: String,
    /// Objective display name, as sent.
    pub title: String,
    /// Rows, highest score first, ties by entry name, capped at [`MAX_SCORE_ROWS`].
    pub rows: Vec<ScoreRow>,
}

/// Bounded world-tracker projection merged into the `state=` JSON.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct TrackerSnapshot {
    pub chunks_loaded: usize,
    pub entities: EntitySummary,
    pub player: TrackerPlayer,
    pub scoreboard: ScoreboardSummary,
    /// `OjbsWorld.setTeamMarkers` rows: `uuid|name|x|y|z|health|maxHealth|colorArgb|dimension`.
    pub team_markers: Vec<String>,
    /// Play packets folded into the tracker.
    pub packets: u64,
    /// Game ticks when the snapshot was taken (set by the tick hook).
    pub tick_counter: u64,
}

/// The `state=` JSON: every [`GameState`] field plus the tracker projection at the top
/// level. `GameState` deserializes with `#[serde(default)]` and ignores unknown fields, so
/// the HUD keeps reading the file it always read.
pub fn snapshot_json(state: &GameState, tracker: &TrackerSnapshot) -> serde_json::Value {
    let mut value = serde_json::to_value(state).unwrap_or(serde_json::Value::Null);
    let extra = serde_json::to_value(tracker).unwrap_or(serde_json::Value::Null);
    if let (serde_json::Value::Object(map), serde_json::Value::Object(extra)) = (&mut value, extra) {
        for (key, item) in extra {
            map.insert(key, item);
        }
    }
    value
}

/// Serialize and replace `path` atomically (temp sibling + rename), like `GameState::save`.
pub fn save(path: &Path, state: &GameState, tracker: &TrackerSnapshot) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)?;
        }
    }
    let bytes = serde_json::to_vec_pretty(&snapshot_json(state, tracker)).map_err(io::Error::other)?;
    let tmp = temp_sibling(path);
    std::fs::write(&tmp, &bytes)?;
    if let Err(first) = std::fs::rename(&tmp, path) {
        // Another process (the HUD) may hold the destination open on Windows.
        let removed = path.exists() && std::fs::remove_file(path).is_ok();
        if !removed || std::fs::rename(&tmp, path).is_err() {
            let _ = std::fs::remove_file(&tmp);
            return Err(first);
        }
    }
    Ok(())
}

/// Temp sibling next to `path` (twin of `ojbs_core::game_state`'s private helper).
fn temp_sibling(path: &Path) -> PathBuf {
    let mut name = path
        .file_name()
        .map(|s| s.to_os_string())
        .unwrap_or_default();
    name.push(".ojbs-tmp");
    path.with_file_name(name)
}

// ---------------------------------------------------------------------------
// Tracker
// ---------------------------------------------------------------------------

/// What one packet did to the tracker.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ApplyOutcome {
    /// Decoded and folded into the world.
    Applied,
    /// Decoded, but the world refused it (cap or invalid value); state unchanged.
    Refused,
    /// The payload did not decode; dropped.
    Malformed,
}

/// Typed packet -> bounded world state. Owned by the tracker thread; every method is pure
/// in-memory work and never touches JNI.
pub struct WorldTracker {
    world: WorldState,
    /// Packets folded in (includes ones the world accepted and ignored).
    packets: u64,
    /// Packets the world refused (cap / invalid value).
    refused: u64,
    /// Packets that did not decode.
    malformed: u64,
    /// An absolute position was applied at least once.
    position_seen: bool,
}

impl WorldTracker {
    pub fn new(config: WorldConfig) -> Self {
        Self {
            world: WorldState::with_config(config),
            packets: 0,
            refused: 0,
            malformed: 0,
            position_seen: false,
        }
    }

    /// The tracked world (bounded; query with the `WorldState` API).
    pub fn world(&self) -> &WorldState {
        &self.world
    }

    pub fn packets(&self) -> u64 {
        self.packets
    }

    pub fn refused(&self) -> u64 {
        self.refused
    }

    pub fn malformed(&self) -> u64 {
        self.malformed
    }

    /// Decode one clientbound play packet body and fold it into the world.
    ///
    /// A malformed body or a refused packet leaves the world unchanged; neither panics and
    /// neither grows a collection past the [`WorldConfig`] caps.
    pub fn apply_packet(&mut self, id: i32, body: &[u8]) -> ApplyOutcome {
        let packet = match ClientboundPacket::decode(id, body) {
            Ok(packet) => packet,
            Err(_) => {
                self.malformed = self.malformed.saturating_add(1);
                return ApplyOutcome::Malformed;
            }
        };
        let is_position = matches!(packet, ClientboundPacket::PlayerPositionLook { .. });
        match self.world.apply(&packet) {
            Ok(()) => {
                self.packets = self.packets.saturating_add(1);
                if is_position {
                    self.position_seen = true;
                }
                ApplyOutcome::Applied
            }
            Err(_) => {
                self.refused = self.refused.saturating_add(1);
                ApplyOutcome::Refused
            }
        }
    }

    /// Bounded projection of the tracked world. Rebuilt on demand; no allocation grows
    /// with server input beyond the fixed row caps.
    pub fn summary(&self) -> TrackerSnapshot {
        TrackerSnapshot {
            chunks_loaded: self.world.loaded_chunks(),
            entities: EntitySummary {
                count: self.world.entities.len(),
                nearest: nearest_entities(&self.world, NEAREST_ENTITY_ROWS),
            },
            player: TrackerPlayer {
                x: self.world.player.position[0],
                y: self.world.player.position[1],
                z: self.world.player.position[2],
                dimension: self.world.player.dimension,
                known: self.world.player.entity_id.is_some(),
                position_seen: self.position_seen,
                ..TrackerPlayer::default()
            },
            scoreboard: sidebar_summary(&self.world),
            team_markers: team_marker_rows(&self.world),
            packets: self.packets,
            tick_counter: 0,
        }
    }
}

/// Coarse label for an entity kind.
fn entity_kind_label(kind: &EntityKind) -> &'static str {
    match kind {
        EntityKind::Player { .. } => "player",
        EntityKind::Mob { .. } => "mob",
        EntityKind::Object { .. } => "object",
        EntityKind::Painting { .. } => "painting",
        EntityKind::ExperienceOrb { .. } => "experience_orb",
        EntityKind::Global { .. } => "global",
    }
}

fn round2(value: f64) -> f64 {
    (value * 100.0).round() / 100.0
}

/// The `cap` closest entities to the local player, nearest first, ties by id.
fn nearest_entities(world: &WorldState, cap: usize) -> Vec<NearEntity> {
    let origin = world.player.position;
    let mut rows: Vec<NearEntity> = Vec::with_capacity(cap);
    if !origin.iter().all(|v| v.is_finite()) {
        return rows;
    }
    for entity in world.entities.values() {
        let dx = entity.position[0] - origin[0];
        let dy = entity.position[1] - origin[1];
        let dz = entity.position[2] - origin[2];
        let distance = (dx * dx + dy * dy + dz * dz).sqrt();
        if !distance.is_finite() {
            continue;
        }
        let row = NearEntity {
            id: entity.id,
            kind: entity_kind_label(&entity.kind).to_string(),
            distance: round2(distance),
        };
        let at = rows.partition_point(|other| (other.distance, other.id) <= (row.distance, row.id));
        if rows.len() < cap {
            rows.insert(at, row);
        } else if at < cap {
            rows.insert(at, row);
            rows.truncate(cap);
        }
    }
    rows
}

/// Sidebar (display slot 1) objective and its top rows.
fn sidebar_summary(world: &WorldState) -> ScoreboardSummary {
    let Some(objective) = world.display_objective(1) else {
        return ScoreboardSummary::default();
    };
    let mut rows: Vec<ScoreRow> = objective
        .scores
        .iter()
        .map(|(entry, score)| ScoreRow {
            entry: entry.clone(),
            score: *score,
        })
        .collect();
    rows.sort_by(|a, b| b.score.cmp(&a.score).then_with(|| a.entry.cmp(&b.entry)));
    rows.truncate(MAX_SCORE_ROWS);
    ScoreboardSummary {
        objective: objective.name.clone(),
        title: objective.display_name.clone(),
        rows,
    }
}

/// ARGB for a 1.8.9 team colour id (chat colour 0..15). Unknown ids (and the `-1` "no
/// colour") fall back to white, the same default `render::team_marker_color` uses.
pub fn team_argb(color: i8) -> u32 {
    // Vanilla EnumChatFormatting colours, 0..15, opaque.
    const CHAT_COLORS: [u32; 16] = [
        0xFF00_0000, // 0 black
        0xFF00_00AA, // 1 dark blue
        0xFF00_AA00, // 2 dark green
        0xFF00_AAAA, // 3 dark aqua
        0xFFAA_0000, // 4 dark red
        0xFFAA_00AA, // 5 dark purple
        0xFFFF_AA00, // 6 gold
        0xFFAA_AAAA, // 7 gray
        0xFF55_5555, // 8 dark gray
        0xFF55_55FF, // 9 blue
        0xFF55_FF55, // 10 green
        0xFF55_FFFF, // 11 aqua
        0xFFFF_5555, // 12 red
        0xFFFF_55FF, // 13 light purple
        0xFFFF_FF55, // 14 yellow
        0xFFFF_FFFF, // 15 white
    ];
    usize::try_from(color)
        .ok()
        .and_then(|index| CHAT_COLORS.get(index))
        .copied()
        .unwrap_or(TEAM_MARKER_DEFAULT_COLOR)
}

/// Canonical dashed lowercase UUID.
pub fn dashed_uuid(uuid: [u8; 16]) -> String {
    let mut out = String::with_capacity(36);
    for (index, byte) in uuid.iter().enumerate() {
        if matches!(index, 4 | 6 | 8 | 10) {
            out.push('-');
        }
        let _ = write!(out, "{byte:02x}");
    }
    out
}

/// One row field: `|` and control characters removed, trimmed and capped. An empty name
/// falls back to the UUID (twin of `render::team_marker_name`, which is private there).
fn marker_name(name: &str, uuid: &str) -> String {
    let mut clean = String::with_capacity(MAX_TEAM_MARKER_NAME_CHARS);
    let mut kept = 0usize;
    for ch in name.chars() {
        if kept >= MAX_TEAM_MARKER_NAME_CHARS {
            break;
        }
        if ch == '|' || ch.is_control() {
            continue;
        }
        clean.push(ch);
        kept += 1;
    }
    let clean = clean.trim();
    if clean.is_empty() {
        uuid.chars().take(MAX_TEAM_MARKER_NAME_CHARS).collect()
    } else {
        clean.to_string()
    }
}

/// A world coordinate the Java parser accepts (finite, inside the vanilla border).
fn marker_coord(value: f64) -> Option<f64> {
    (value.is_finite() && value.abs() <= MAX_TEAM_MARKER_COORD).then_some(value)
}

/// `OjbsWorld.setTeamMarkers` rows derived from the scoreboard teams and the player list.
///
/// One row per team member that has a UUID in the player list and a spawned player entity
/// (the position source), capped at [`MAX_TEAM_MARKER_ROWS`]. Row format, shared with
/// `render::team_marker_row` and `OjbsWorld.setTeamMarkers`:
/// `uuid|name|x|y|z|health|maxHealth|colorArgb|dimension`.
pub fn team_marker_rows(world: &WorldState) -> Vec<String> {
    let mut by_uuid: HashMap<[u8; 16], &Entity> = HashMap::new();
    for entity in world.entities.values() {
        if let Some(uuid) = entity.uuid() {
            by_uuid.entry(uuid).or_insert(entity);
        }
    }
    let mut by_name: HashMap<&str, [u8; 16]> = HashMap::new();
    for (uuid, name) in &world.player_names {
        by_name.entry(name.as_str()).or_insert(*uuid);
    }
    let dimension = world.player.dimension;
    let mut rows = Vec::new();
    for team in world.scoreboard.teams.values() {
        for member in &team.members {
            if rows.len() >= MAX_TEAM_MARKER_ROWS {
                return rows;
            }
            let Some(uuid) = by_name.get(member.as_str()).copied() else {
                continue;
            };
            let Some(entity) = by_uuid.get(&uuid).copied() else {
                continue;
            };
            let Some(x) = marker_coord(entity.position[0]) else {
                continue;
            };
            let Some(y) = marker_coord(entity.position[1]) else {
                continue;
            };
            let Some(z) = marker_coord(entity.position[2]) else {
                continue;
            };
            let dashed = dashed_uuid(uuid);
            let name = marker_name(member, &dashed);
            let max_health = TEAM_MARKER_DEFAULT_HEALTH;
            let health = entity
                .health
                .filter(|h| h.is_finite() && *h >= 0.0)
                .unwrap_or(max_health)
                .min(max_health);
            rows.push(format!(
                "{dashed}|{name}|{x}|{y}|{z}|{health}|{max_health}|{}|{dimension}",
                team_argb(team.color)
            ));
        }
    }
    rows
}

// ---------------------------------------------------------------------------
// Background worker
// ---------------------------------------------------------------------------

/// One job for the tracker thread.
pub enum TrackerJob {
    /// One inbound play packet: wire id plus the bounded re-serialized body.
    Packet { id: i32, body: Vec<u8> },
    /// Publish the final summary, acknowledge and stop.
    Stop(mpsc::Sender<()>),
}

/// Handle to the tracker thread. The packet hook only calls `try_send`.
pub struct TrackerSink {
    pub(crate) tx: SyncSender<TrackerJob>,
    pub(crate) worker: Option<JoinHandle<()>>,
}

/// Spawn the tracker thread. It owns the [`WorldState`]; the hook side only enqueues into
/// the bounded channel, and the latest summary is published to `shared` for the tick hook.
pub fn spawn_tracker_worker(
    config: WorldConfig,
    shared: Arc<Mutex<TrackerSnapshot>>,
) -> TrackerSink {
    let (tx, rx) = mpsc::sync_channel::<TrackerJob>(TRACKER_QUEUE_DEPTH);
    let spawned = std::thread::Builder::new()
        .name("ojbs-tracker".to_string())
        .spawn(move || {
            let mut tracker = WorldTracker::new(config);
            let mut last_publish: Option<Instant> = None;
            while let Ok(job) = rx.recv() {
                match job {
                    TrackerJob::Packet { id, body } => {
                        tracker.apply_packet(id, &body);
                        let due = last_publish
                            .map(|at| at.elapsed() >= SUMMARY_PUBLISH_INTERVAL)
                            .unwrap_or(true);
                        if due {
                            publish(&shared, &tracker);
                            last_publish = Some(Instant::now());
                        }
                    }
                    TrackerJob::Stop(ack) => {
                        // The final summary is the one the last state snapshot sees.
                        publish(&shared, &tracker);
                        let _ = ack.send(());
                        break;
                    }
                }
            }
        });
    match spawned {
        Ok(worker) => TrackerSink {
            tx,
            worker: Some(worker),
        },
        Err(e) => {
            eprintln!("[ojbs-agent] tracker worker failed to start: {e}");
            TrackerSink { tx, worker: None }
        }
    }
}

fn publish(shared: &Mutex<TrackerSnapshot>, tracker: &WorldTracker) {
    let summary = tracker.summary();
    if let Ok(mut shared) = shared.lock() {
        *shared = summary;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ojbs_proto::play::{
        ChunkColumn, ChunkData, JoinGame, PlayerListItemEntry, SpawnMob, SpawnPlayer,
    };

    fn feed(tracker: &mut WorldTracker, packet: ClientboundPacket) -> ApplyOutcome {
        let body = packet.encode().expect("packet encodes");
        tracker.apply_packet(packet.id(), &body)
    }

    fn join(entity_id: i32, dimension: i8) -> ClientboundPacket {
        ClientboundPacket::JoinGame(JoinGame {
            entity_id,
            gamemode: 0,
            dimension,
            difficulty: 1,
            max_players: 20,
            level_type: "default".into(),
            reduced_debug_info: false,
        })
    }

    fn position(x: f64, y: f64, z: f64) -> ClientboundPacket {
        ClientboundPacket::PlayerPositionLook {
            x,
            y,
            z,
            yaw: 0.0,
            pitch: 0.0,
            flags: 0,
        }
    }

    fn spawn_player(id: i32, uuid: [u8; 16], pos: [f64; 3]) -> ClientboundPacket {
        ClientboundPacket::SpawnPlayer(SpawnPlayer {
            entity_id: id,
            uuid,
            position: pos,
            yaw: 0,
            pitch: 0,
            current_item: 0,
            metadata: Vec::new(),
        })
    }

    fn spawn_mob(id: i32, pos: [f64; 3]) -> ClientboundPacket {
        ClientboundPacket::SpawnMob(SpawnMob {
            entity_id: id,
            kind: 50,
            position: pos,
            yaw: 0,
            pitch: 0,
            head_pitch: 0,
            velocity: [0; 3],
            metadata: Vec::new(),
        })
    }

    fn player_list(uuid: [u8; 16], name: &str) -> ClientboundPacket {
        ClientboundPacket::PlayerListItem {
            action: 0,
            entries: vec![PlayerListItemEntry {
                uuid,
                name: Some(name.into()),
                properties: Vec::new(),
                gamemode: 0,
                ping: 10,
                display_name: None,
            }],
        }
    }

    fn team(name: &str, color: i8, players: &[&str]) -> ClientboundPacket {
        ClientboundPacket::Teams {
            name: name.into(),
            mode: 0,
            display_name: name.to_uppercase(),
            prefix: String::new(),
            suffix: String::new(),
            friendly_fire: 0,
            name_tag_visibility: "always".into(),
            color,
            players: players.iter().map(|p| p.to_string()).collect(),
        }
    }

    fn empty_chunk(x: i32, z: i32) -> ClientboundPacket {
        let column = ChunkColumn {
            x,
            z,
            primary_bit_mask: 0,
            ground_up: false,
            sections: Vec::new(),
            biomes: None,
        };
        ClientboundPacket::ChunkData(ChunkData::from_column(&column, true).unwrap())
    }

    #[test]
    fn packet_sequence_feeds_tracker_and_snapshot() {
        let mut tracker = WorldTracker::new(default_world_config());
        let alice = [7u8; 16];
        for packet in [
            join(42, 0),
            position(10.0, 64.0, 0.0),
            spawn_player(8, alice, [13.0, 64.0, 4.0]),
            spawn_mob(9, [10.0, 64.0, 3.0]),
            player_list(alice, "Alice"),
            ClientboundPacket::ScoreboardObjective {
                name: "side".into(),
                display_name: "Stats".into(),
                action: 0,
                render_type: "integer".into(),
            },
            ClientboundPacket::DisplayScoreboard {
                position: 1,
                objective_name: "side".into(),
            },
            ClientboundPacket::UpdateScore {
                player_name: "Alice".into(),
                action: 0,
                objective_name: "side".into(),
                value: 5,
            },
            ClientboundPacket::UpdateScore {
                player_name: "Bob".into(),
                action: 0,
                objective_name: "side".into(),
                value: 9,
            },
            team("red", 1, &["Alice"]),
            empty_chunk(0, 0),
            ClientboundPacket::TimeUpdate {
                total_world_time: 2_400,
                world_time: 600,
            },
            ClientboundPacket::KeepAlive { id: 1 },
        ] {
            assert_eq!(feed(&mut tracker, packet), ApplyOutcome::Applied);
        }

        let summary = tracker.summary();
        assert_eq!(summary.chunks_loaded, 1);
        assert_eq!(summary.entities.count, 2);
        assert_eq!(summary.entities.nearest.len(), 2);
        assert_eq!(summary.entities.nearest[0].id, 9, "mob at 3 blocks is first");
        assert_eq!(summary.entities.nearest[0].distance, 3.0);
        assert_eq!(summary.entities.nearest[1].id, 8);
        assert_eq!(summary.entities.nearest[1].distance, 5.0);
        assert_eq!(summary.player.x, 10.0);
        assert_eq!(summary.player.y, 64.0);
        assert_eq!(summary.player.z, 0.0);
        assert_eq!(summary.player.dimension, 0);
        assert!(summary.player.known && summary.player.position_seen);
        assert_eq!(summary.scoreboard.objective, "side");
        assert_eq!(summary.scoreboard.title, "Stats");
        assert_eq!(
            summary.scoreboard.rows,
            vec![
                ScoreRow { entry: "Bob".into(), score: 9 },
                ScoreRow { entry: "Alice".into(), score: 5 },
            ]
        );
        assert_eq!(summary.team_markers.len(), 1);
        assert_eq!(summary.packets, 13);

        // Cross-check against the direct JNI read: same spot agrees, a teleport does not.
        let mut direct = GameState {
            x: 10.2,
            y: 64.0,
            z: -0.4,
            dimension: 0,
            ..Default::default()
        };
        let mut checked = summary.clone();
        checked.player.cross_check(&direct);
        assert!(checked.player.position_agrees);
        assert!(checked.player.dimension_agrees);
        assert!(checked.player.position_delta <= 0.5);

        direct.x = 400.0;
        direct.dimension = -1;
        let mut checked = summary.clone();
        checked.player.cross_check(&direct);
        assert!(!checked.player.position_agrees);
        assert!(!checked.player.dimension_agrees);

        // The merged JSON is the old GameState plus the tracker fields, and reads back.
        direct.x = 10.2;
        direct.dimension = 0;
        let mut checked = summary.clone();
        checked.player.cross_check(&direct);
        checked.tick_counter = 1_234;
        let json = snapshot_json(&direct, &checked);
        assert_eq!(json["in_game"], false, "GameState fields stay top-level");
        assert_eq!(json["x"], 10.2);
        assert_eq!(json["chunks_loaded"], 1);
        assert_eq!(json["tick_counter"], 1_234);
        assert_eq!(json["entities"]["nearest"][0]["id"], 9);
        assert_eq!(json["scoreboard"]["objective"], "side");
        let back: TrackerSnapshot = serde_json::from_value(json).expect("tracker fields parse");
        assert_eq!(back.chunks_loaded, 1);
        assert_eq!(back.entities.count, 2);
        assert_eq!(back.team_markers, checked.team_markers);
        assert_eq!(back.tick_counter, 1_234);
    }

    #[test]
    fn snapshot_saves_atomically_and_leaves_no_temp_file() {
        let dir = std::env::temp_dir().join(format!("ojbs-agent-state-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join("state.json");
        let state = GameState {
            in_game: true,
            x: 1.5,
            ..Default::default()
        };
        let tracker = TrackerSnapshot {
            chunks_loaded: 3,
            tick_counter: 7,
            ..Default::default()
        };
        save(&path, &state, &tracker).unwrap();
        assert!(!temp_sibling(&path).exists());
        let loaded = GameState::load(&path).expect("HUD reads it as a GameState");
        assert!(loaded.in_game);
        assert_eq!(loaded.x, 1.5);
        let raw: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        assert_eq!(raw["chunks_loaded"], 3);
        assert_eq!(raw["tick_counter"], 7);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn caps_come_from_world_config() {
        let config = WorldConfig {
            max_entities: 1,
            max_chunks: 1,
            ..WorldConfig::default()
        };
        let mut tracker = WorldTracker::new(config);
        assert_eq!(feed(&mut tracker, join(42, 0)), ApplyOutcome::Applied);
        assert_eq!(feed(&mut tracker, spawn_mob(1, [0.0, 64.0, 0.0])), ApplyOutcome::Applied);
        assert_eq!(
            feed(&mut tracker, spawn_mob(2, [1.0, 64.0, 0.0])),
            ApplyOutcome::Refused,
            "the entity cap refuses the second spawn"
        );
        assert_eq!(tracker.summary().entities.count, 1);
        assert_eq!(tracker.refused(), 1);

        assert_eq!(feed(&mut tracker, empty_chunk(0, 0)), ApplyOutcome::Applied);
        assert_eq!(
            feed(&mut tracker, empty_chunk(1, 0)),
            ApplyOutcome::Refused,
            "the chunk cap refuses the second column"
        );
        assert_eq!(tracker.summary().chunks_loaded, 1);
        assert_eq!(tracker.refused(), 2);
    }

    #[test]
    fn tracker_stays_sparse_by_default() {
        let tracker = WorldTracker::new(default_world_config());
        assert!(!tracker.world().config.store_full_sections, "full sections off");
        assert_eq!(tracker.world().config.max_entities, 2048);
        assert_eq!(tracker.world().config.max_chunks, 512);
        assert_eq!(tracker.summary().entities.nearest.len(), 0);
        assert!(tracker.summary().team_markers.is_empty());
    }

    #[test]
    fn nearest_entities_are_capped_and_ordered() {
        let mut tracker = WorldTracker::new(WorldConfig::default());
        feed(&mut tracker, join(42, 0));
        feed(&mut tracker, position(0.0, 0.0, 0.0));
        for id in 1..=20 {
            feed(&mut tracker, spawn_mob(id, [f64::from(id), 0.0, 0.0]));
        }
        let nearest = tracker.summary().entities.nearest;
        assert_eq!(nearest.len(), NEAREST_ENTITY_ROWS);
        assert_eq!(nearest[0].id, 1);
        assert_eq!(nearest[0].distance, 1.0);
        assert_eq!(nearest[NEAREST_ENTITY_ROWS - 1].id, 8);
        assert!(nearest.windows(2).all(|pair| pair[0].distance <= pair[1].distance));
    }

    #[test]
    fn malformed_packets_do_not_panic_or_grow_state() {
        let mut tracker = WorldTracker::new(WorldConfig::default());
        assert_eq!(tracker.apply_packet(0x0C, &[0x01]), ApplyOutcome::Malformed);
        assert_eq!(tracker.apply_packet(0x08, &[]), ApplyOutcome::Malformed);
        // Join Game with a string length past the payload.
        assert_eq!(
            tracker.apply_packet(0x01, &[0, 0, 0, 1, 0, 0, 0, 0, 0xFF, 0xFF, 0xFF, 0xFF, 0x07]),
            ApplyOutcome::Malformed
        );
        // An unmodelled id decodes as Unknown and is accepted as a no-op.
        assert_eq!(tracker.apply_packet(0x77, &[0xAA; 16]), ApplyOutcome::Applied);
        assert_eq!(tracker.summary().entities.count, 0);
        assert_eq!(tracker.malformed(), 3);

        // Arbitrary bodies for every modelled id: never a panic, and every call lands in
        // exactly one counter.
        let mut fed = 0u64;
        for id in 0..=0x50 {
            for len in [0usize, 1, 7, 64] {
                let body: Vec<u8> = (0..len).map(|i| ((id * 31 + i * 17) & 0xFF) as u8).collect();
                tracker.apply_packet(id as i32, &body);
                fed += 1;
            }
        }
        assert_eq!(tracker.packets() + tracker.refused() + tracker.malformed(), fed + 4);
    }

    #[test]
    fn team_marker_rows_follow_the_set_team_markers_format() {
        let mut tracker = WorldTracker::new(WorldConfig::default());
        let alice = [7u8; 16];
        let bob = [9u8; 16];
        for packet in [
            join(42, -1),
            position(0.0, 64.0, 0.0),
            spawn_player(8, alice, [13.0, 70.5, -4.0]),
            spawn_player(9, bob, [1.0, 64.0, 2.0]),
            player_list(alice, "Alice"),
            player_list(bob, "Bob"),
            team("red", 1, &["Alice"]),
            team("blue", -1, &["Bob"]),
        ] {
            assert_eq!(feed(&mut tracker, packet), ApplyOutcome::Applied);
        }
        let rows = tracker.summary().team_markers;
        assert_eq!(rows.len(), 2, "one row per team member with a spawned entity");

        // Teams iterate in name order (blue before red); pick rows by name.
        let red: Vec<&str> = rows
            .iter()
            .find(|row| row.contains("|Alice|"))
            .expect("Alice's row")
            .split('|')
            .collect();
        assert_eq!(red.len(), 9, "uuid|name|x|y|z|health|maxHealth|color|dim");
        assert_eq!(red[0], "07070707-0707-0707-0707-070707070707");
        assert_eq!(red[1], "Alice");
        assert_eq!(&red[2..5], ["13", "70.5", "-4"]);
        assert_eq!(red[5], "20");
        assert_eq!(red[6], "20");
        assert_eq!(red[7], "4278190250", "dark blue as decimal ARGB");
        assert_eq!(red[8], "-1", "tracker dimension");

        let blue: Vec<&str> = rows
            .iter()
            .find(|row| row.contains("|Bob|"))
            .expect("Bob's row")
            .split('|')
            .collect();
        assert_eq!(blue[0], "09090909-0909-0909-0909-090909090909");
        assert_eq!(blue[1], "Bob");
        assert_eq!(blue[7], "4294967295", "no team colour is white");
    }

    #[test]
    fn team_marker_rows_skip_unknown_members_and_stay_capped() {
        let mut tracker = WorldTracker::new(WorldConfig::default());
        feed(&mut tracker, join(42, 0));
        let known = [5u8; 16];
        feed(&mut tracker, spawn_player(8, known, [0.0, 64.0, 0.0]));
        feed(&mut tracker, player_list(known, "Known"));
        // A member with no player-list entry and one with no spawned entity: both skipped.
        feed(&mut tracker, team("mixed", 0, &["Known", "Ghost", "Offline"]));
        let rows = tracker.summary().team_markers;
        assert_eq!(rows.len(), 1);
        assert!(rows[0].contains("|Known|"));

        // More team members than the row cap: the set stays at the cap.
        let mut tracker = WorldTracker::new(WorldConfig::default());
        feed(&mut tracker, join(42, 0));
        let mut names = Vec::new();
        for i in 0..(MAX_TEAM_MARKER_ROWS + 4) {
            let mut uuid = [0u8; 16];
            uuid[0] = i as u8;
            uuid[1] = (i >> 8) as u8;
            let name = format!("P{i}");
            feed(&mut tracker, spawn_player(i as i32 + 100, uuid, [0.0, 64.0, 0.0]));
            feed(&mut tracker, player_list(uuid, &name));
            names.push(name);
        }
        let refs: Vec<&str> = names.iter().map(String::as_str).collect();
        feed(&mut tracker, team("big", 2, &refs));
        assert_eq!(tracker.summary().team_markers.len(), MAX_TEAM_MARKER_ROWS);
    }

    #[test]
    fn marker_name_sanitises_and_falls_back_to_uuid() {
        assert_eq!(marker_name("a|b\nc", "uuid"), "abc");
        assert_eq!(marker_name("   ", "0707"), "0707");
        let long = "x".repeat(100);
        assert_eq!(marker_name(&long, "uuid").chars().count(), MAX_TEAM_MARKER_NAME_CHARS);
    }
}
