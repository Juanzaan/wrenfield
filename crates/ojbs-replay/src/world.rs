//! Feeding a replay stream into the 1.8.9 world tracker.
//!
//! [`ReplayWorld`] consumes the main packet stream of either container
//! ([`Replay::packets`]) and applies every clientbound play packet to an
//! [`ojbs_proto::world::WorldState`]. A Rewind stream carries `RawNetwork`
//! events (`varint id, byte[] data, direction, state`); an upstream `.mcpr`
//! stream already stores `varint id + payload` and defaults to clientbound
//! play. Both are normalised to one [`Entry`] shape here, so stepping never
//! branches on the container again.
//!
//! Records are kept with their media time and replayed on demand:
//! [`ReplayWorld::step_to`] advances the tracker to a timestamp and returns a
//! [`WorldSnapshot`] - the local player, the nearest entities, the loaded
//! chunk count, the scoreboard and the team rows, plus what the step applied
//! and what it refused. Stepping backwards rebuilds the tracker from the
//! start, so `--at` times can be asked for in any order.
//!
//! Nothing from the file is trusted: a body that does not decode, a packet the
//! tracker refuses and a record the stream cannot read are counted and
//! skipped, never fatal. Serverbound traffic and non-play states are counted
//! and not applied - the tracker models what a client sees.

use std::fmt::Write as _;

use serde::Serialize;

use ojbs_proto::packet::{Direction, State};
use ojbs_proto::play::ClientboundPacket;
use ojbs_proto::varint::Cursor;
use ojbs_proto::world::{EntityClass, WorldConfig, WorldState};

use crate::error::Result;
use crate::feed::{direction_from_ordinal, state_from_ordinal};
use crate::loader::read_byte_array;
use crate::playback::snapshots_from_replay;
use crate::reader::{Replay, ReplayPacket};

/// Nearest entities listed per snapshot.
pub const NEAREST_LIMIT: usize = 5;
/// Records one [`ReplayWorld`] will hold before it stops collecting.
pub const MAX_WORLD_PACKETS: usize = 1_000_000;

// ---------------------------------------------------------------------------
// Collected records
// ---------------------------------------------------------------------------

/// One normalised record: a Minecraft packet, a Lunar-only event, or a body
/// that did not decode.
#[derive(Debug, Clone, PartialEq)]
enum Entry {
    Packet {
        id: i32,
        payload: Vec<u8>,
        clientbound: bool,
        play: bool,
    },
    /// A Lunar event that carries no Minecraft packet (tick markers, HUD
    /// state, ...).
    Lunar,
    /// A `RawNetwork` body that did not split into id, data, direction, state.
    Undecodable,
}

#[derive(Debug, Clone, PartialEq)]
struct WorldPacket {
    /// Milliseconds from the recording start; records before the first
    /// timestamp inherit zero, negative stamps clamp to zero.
    time_ms: i64,
    entry: Entry,
}

/// Split one replay record into the shape the tracker consumes.
fn decode_entry(packet: &ReplayPacket) -> Entry {
    match packet.event {
        Some("RawNetwork") => {
            let mut cursor = Cursor::new(&packet.body);
            let Ok(id) = cursor.read_varint() else {
                return Entry::Undecodable;
            };
            let Ok(data) = read_byte_array(&mut cursor) else {
                return Entry::Undecodable;
            };
            let Ok(direction) = cursor.read_varint() else {
                return Entry::Undecodable;
            };
            let Ok(state) = cursor.read_varint() else {
                return Entry::Undecodable;
            };
            Entry::Packet {
                id,
                payload: data.to_vec(),
                clientbound: direction_from_ordinal(direction) == Direction::Clientbound,
                play: state_from_ordinal(state) == State::Play,
            }
        }
        Some(_) => Entry::Lunar,
        // Upstream `.mcpr`: `varint id + payload`, clientbound play.
        None => Entry::Packet {
            id: packet.packet_id,
            payload: packet.body.clone(),
            clientbound: true,
            play: true,
        },
    }
}

// ---------------------------------------------------------------------------
// Snapshot views
// ---------------------------------------------------------------------------

/// The local player at a snapshot.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerView {
    pub entity_id: Option<i32>,
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub yaw: f32,
    pub pitch: f32,
    pub health: f32,
    pub food: i32,
    pub saturation: f32,
    pub xp_level: i32,
    pub xp_bar: f32,
    pub gamemode: u8,
    pub dimension: i32,
    pub difficulty: u8,
    pub level_type: String,
    pub effects: usize,
}

/// One entity near the player.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NearbyEntity {
    pub entity_id: i32,
    pub kind: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub distance: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub health: Option<f32>,
}

/// One scoreboard row.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScoreRow {
    pub entry: String,
    pub value: i32,
}

/// One objective with its rows.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ObjectiveView {
    pub name: String,
    pub display_name: String,
    pub render_type: String,
    pub rows: Vec<ScoreRow>,
}

/// The objective in the sidebar slot.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SidebarView {
    pub objective: String,
    pub title: String,
    pub rows: Vec<ScoreRow>,
}

/// The scoreboard at a snapshot.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScoreboardView {
    pub objectives: Vec<ObjectiveView>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sidebar: Option<SidebarView>,
    pub score_count: usize,
}

/// One team and its members.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TeamView {
    pub name: String,
    pub display_name: String,
    pub prefix: String,
    pub suffix: String,
    pub color: i8,
    pub friendly_fire: u8,
    pub name_tag_visibility: String,
    pub members: Vec<String>,
}

/// The tracked world at one media time.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorldSnapshot {
    pub time_ms: i64,
    pub player: PlayerView,
    /// Nearest entities to the player, capped at [`NEAREST_LIMIT`].
    pub nearest: Vec<NearbyEntity>,
    pub entity_count: usize,
    pub chunks: usize,
    pub scoreboard: ScoreboardView,
    pub teams: Vec<TeamView>,
    /// Records applied to the tracker by the time of this snapshot.
    pub applied: usize,
    /// Records refused: undecodable bodies, bad payloads, tracker caps.
    pub skipped: usize,
    /// Serverbound records, counted and not applied.
    pub serverbound: usize,
    /// Non-play-state records, counted and not applied.
    pub non_play: usize,
    /// Lunar events with no Minecraft packet inside.
    pub lunar: usize,
    /// One-line rendering of the whole snapshot.
    pub summary: String,
}

fn class_label(class: EntityClass) -> &'static str {
    match class {
        EntityClass::Any => "any",
        EntityClass::Player => "player",
        EntityClass::Mob => "mob",
        EntityClass::Object => "object",
        EntityClass::Painting => "painting",
        EntityClass::ExperienceOrb => "experience_orb",
        EntityClass::Global => "global",
    }
}

/// Rows sorted the way the sidebar draws them: highest score first, ties by
/// entry name.
fn score_rows(scores: &std::collections::BTreeMap<String, i32>) -> Vec<ScoreRow> {
    let mut rows: Vec<ScoreRow> = scores
        .iter()
        .map(|(entry, value)| ScoreRow {
            entry: entry.clone(),
            value: *value,
        })
        .collect();
    rows.sort_by(|a, b| b.value.cmp(&a.value).then_with(|| a.entry.cmp(&b.entry)));
    rows
}

// ---------------------------------------------------------------------------
// ReplayWorld
// ---------------------------------------------------------------------------

/// A replay stream plus the world tracker it steps.
#[derive(Debug)]
pub struct ReplayWorld {
    packets: Vec<WorldPacket>,
    world: WorldState,
    cursor: usize,
    media_ms: i64,
    points: Vec<i64>,
    applied: usize,
    skipped: usize,
    serverbound: usize,
    non_play: usize,
    lunar: usize,
    truncated: bool,
    last_skip: Option<String>,
    stream_error: Option<String>,
}

impl ReplayWorld {
    fn new(world: WorldState, points: Vec<i64>) -> Self {
        Self {
            packets: Vec::new(),
            world,
            cursor: 0,
            media_ms: 0,
            points,
            applied: 0,
            skipped: 0,
            serverbound: 0,
            non_play: 0,
            lunar: 0,
            truncated: false,
            last_skip: None,
            stream_error: None,
        }
    }

    /// Collect a replay's main stream with the default tracker caps.
    ///
    /// A stream that cannot be opened is recorded in [`Self::stream_error`]
    /// instead of failing; the world then stays empty.
    pub fn from_replay(replay: &Replay) -> Self {
        match Self::try_from_replay(replay) {
            Ok(mut world) => {
                world.stream_error = None;
                world
            }
            Err(err) => {
                let mut world = Self::new(WorldState::new(), snapshot_times(replay));
                world.stream_error = Some(err.to_string());
                world
            }
        }
    }

    /// Same, with explicit tracker caps.
    pub fn from_replay_with(replay: &Replay, config: WorldConfig) -> Self {
        let mut world = Self::new(WorldState::with_config(config), snapshot_times(replay));
        if let Err(err) = world.collect(replay) {
            world.stream_error = Some(err.to_string());
        }
        world
    }

    /// Fallible form of [`Self::from_replay`].
    pub fn try_from_replay(replay: &Replay) -> Result<Self> {
        let mut world = Self::new(WorldState::new(), snapshot_times(replay));
        world.collect(replay)?;
        Ok(world)
    }

    fn collect(&mut self, replay: &Replay) -> Result<()> {
        let mut last_time = 0i64;
        for packet in replay.packets()? {
            if self.packets.len() >= MAX_WORLD_PACKETS {
                self.truncated = true;
                break;
            }
            let packet = match packet {
                Ok(packet) => packet,
                Err(err) => {
                    // A malformed record ends the stream; keep what was read.
                    self.skipped += 1;
                    self.last_skip = Some(err.to_string());
                    break;
                }
            };
            let time_ms = packet.time_ms.unwrap_or(last_time).max(0);
            last_time = time_ms;
            self.packets.push(WorldPacket {
                time_ms,
                entry: decode_entry(&packet),
            });
        }
        Ok(())
    }

    /// Keyframe times the replay carries, in order.
    pub fn snapshot_points(&self) -> &[i64] {
        &self.points
    }

    /// The tracker as it stands.
    pub fn world(&self) -> &WorldState {
        &self.world
    }

    /// Collected records.
    pub fn packet_count(&self) -> usize {
        self.packets.len()
    }

    /// Where the playhead is.
    pub fn media_ms(&self) -> i64 {
        self.media_ms
    }

    /// Whether collection stopped at [`MAX_WORLD_PACKETS`].
    pub fn truncated(&self) -> bool {
        self.truncated
    }

    /// Why the stream could not be opened or where it stopped decoding.
    pub fn stream_error(&self) -> Option<&str> {
        self.stream_error.as_deref()
    }

    /// The last record that was refused, for one-line diagnostics.
    pub fn last_skip(&self) -> Option<&str> {
        self.last_skip.as_deref()
    }

    /// Rebuild the tracker and reset the playhead to zero.
    pub fn rewind(&mut self) {
        let config = self.world.config.clone();
        self.world = WorldState::with_config(config);
        self.cursor = 0;
        self.media_ms = 0;
        self.applied = 0;
        self.skipped = 0;
        self.serverbound = 0;
        self.non_play = 0;
        self.lunar = 0;
        self.last_skip = None;
    }

    /// Advance to `media_ms` and return the world at that instant.
    ///
    /// Records stamped at or before the target are applied in stream order.
    /// A target before the current playhead rebuilds from the start first, so
    /// times may be requested in any order.
    pub fn step_to(&mut self, media_ms: i64) -> WorldSnapshot {
        let target = media_ms.max(0);
        if target < self.media_ms {
            self.rewind();
        }
        while self.cursor < self.packets.len() && self.packets[self.cursor].time_ms <= target {
            self.apply_cursor();
            self.cursor += 1;
        }
        self.media_ms = target;
        self.snapshot()
    }

    fn apply_cursor(&mut self) {
        let entry = &self.packets[self.cursor].entry;
        match entry {
            Entry::Lunar => self.lunar += 1,
            Entry::Undecodable => {
                self.skipped += 1;
                self.last_skip = Some("RawNetwork body did not decode".to_owned());
            }
            Entry::Packet {
                id,
                payload,
                clientbound,
                play,
            } => {
                if !*clientbound {
                    self.serverbound += 1;
                    return;
                }
                if !*play {
                    self.non_play += 1;
                    return;
                }
                match ClientboundPacket::decode(*id, payload) {
                    Ok(packet) => match self.world.apply(&packet) {
                        Ok(()) => self.applied += 1,
                        Err(err) => {
                            self.skipped += 1;
                            self.last_skip = Some(err.to_string());
                        }
                    },
                    Err(err) => {
                        self.skipped += 1;
                        self.last_skip = Some(err.to_string());
                    }
                }
            }
        }
    }

    /// The world at the current playhead, without stepping.
    pub fn snapshot(&self) -> WorldSnapshot {
        let world = &self.world;
        let position = world.player.position;
        let player = PlayerView {
            entity_id: world.player.entity_id,
            x: position[0],
            y: position[1],
            z: position[2],
            yaw: world.player.yaw,
            pitch: world.player.pitch,
            health: world.player.health,
            food: world.player.food,
            saturation: world.player.saturation,
            xp_level: world.player.xp_level,
            xp_bar: world.player.xp_bar,
            gamemode: world.player.gamemode,
            dimension: world.player.dimension,
            difficulty: world.player.difficulty,
            level_type: world.player.level_type.clone(),
            effects: world.player.effects.len(),
        };

        let mut nearest: Vec<NearbyEntity> = world
            .entities
            .values()
            .map(|entity| {
                let dx = entity.position[0] - position[0];
                let dy = entity.position[1] - position[1];
                let dz = entity.position[2] - position[2];
                NearbyEntity {
                    entity_id: entity.id,
                    kind: class_label(entity.kind.class()),
                    name: entity.name().map(str::to_owned),
                    x: entity.position[0],
                    y: entity.position[1],
                    z: entity.position[2],
                    distance: (dx * dx + dy * dy + dz * dz).sqrt(),
                    health: entity.health,
                }
            })
            .collect();
        nearest.sort_by(|a, b| {
            a.distance
                .total_cmp(&b.distance)
                .then_with(|| a.entity_id.cmp(&b.entity_id))
        });
        nearest.truncate(NEAREST_LIMIT);

        let objectives: Vec<ObjectiveView> = world
            .scoreboard
            .objectives
            .values()
            .map(|objective| ObjectiveView {
                name: objective.name.clone(),
                display_name: objective.display_name.clone(),
                render_type: objective.render_type.clone(),
                rows: score_rows(&objective.scores),
            })
            .collect();
        let sidebar = world
            .display_objective(1)
            .map(|objective| SidebarView {
                objective: objective.name.clone(),
                title: objective.display_name.clone(),
                rows: score_rows(&objective.scores),
            });
        let score_count = world
            .scoreboard
            .objectives
            .values()
            .map(|objective| objective.scores.len())
            .sum();
        let teams: Vec<TeamView> = world
            .scoreboard
            .teams
            .values()
            .map(|team| TeamView {
                name: team.name.clone(),
                display_name: team.display_name.clone(),
                prefix: team.prefix.clone(),
                suffix: team.suffix.clone(),
                color: team.color,
                friendly_fire: team.friendly_fire,
                name_tag_visibility: team.name_tag_visibility.clone(),
                members: team.members.iter().cloned().collect(),
            })
            .collect();

        let mut snapshot = WorldSnapshot {
            time_ms: self.media_ms,
            player,
            nearest,
            entity_count: world.entities.len(),
            chunks: world.loaded_chunks(),
            scoreboard: ScoreboardView {
                objectives,
                sidebar,
                score_count,
            },
            teams,
            applied: self.applied,
            skipped: self.skipped,
            serverbound: self.serverbound,
            non_play: self.non_play,
            lunar: self.lunar,
            summary: String::new(),
        };
        snapshot.summary = render_summary(&snapshot);
        snapshot
    }
}

fn snapshot_times(replay: &Replay) -> Vec<i64> {
    snapshots_from_replay(replay)
        .into_iter()
        .map(|point| point.time_ms)
        .collect()
}

fn render_summary(snapshot: &WorldSnapshot) -> String {
    let player = &snapshot.player;
    let nearest = snapshot
        .nearest
        .first()
        .map(|entity| match &entity.name {
            Some(name) => format!("{name}#{} {:.1}b", entity.entity_id, entity.distance),
            None => format!("{}#{} {:.1}b", entity.kind, entity.entity_id, entity.distance),
        })
        .unwrap_or_else(|| "-".to_owned());
    let sidebar = match &snapshot.scoreboard.sidebar {
        Some(sidebar) => format!("{} ({} row(s))", sidebar.objective, sidebar.rows.len()),
        None => "-".to_owned(),
    };
    let mut out = String::new();
    write!(
        out,
        "t={}ms pos=({:.2},{:.2},{:.2}) yaw={:.1} pitch={:.1} hp={:.1} food={} chunks={} entities={} nearest={} sidebar={} scores={} teams={} applied={} skipped={} c2s={} lunar={} nonplay={}",
        snapshot.time_ms,
        player.x,
        player.y,
        player.z,
        player.yaw,
        player.pitch,
        player.health,
        player.food,
        snapshot.chunks,
        snapshot.entity_count,
        nearest,
        sidebar,
        snapshot.scoreboard.score_count,
        snapshot.teams.len(),
        snapshot.applied,
        snapshot.skipped,
        snapshot.serverbound,
        snapshot.lunar,
        snapshot.non_play,
    )
    .unwrap();
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::loader::{encode_raw_network, RawNetworkPacket, DIRECTION_CLIENTBOUND, STATE_PLAY};

    fn packet(index: usize, time: Option<i64>, id: i32, body: Vec<u8>) -> ReplayPacket {
        ReplayPacket {
            index,
            time_ms: time,
            packet_id: id,
            event: crate::registry::lookup(id).map(|info| info.name),
            body_len: body.len(),
            body,
        }
    }

    fn raw(id: i32, payload: &[u8]) -> Vec<u8> {
        encode_raw_network(&RawNetworkPacket {
            packet_id: id,
            data: payload.to_vec(),
            direction: DIRECTION_CLIENTBOUND,
            state: STATE_PLAY,
        })
    }

    #[test]
    fn entries_normalise_both_containers() {
        // Rewind: RawNetwork envelope.
        let entry = decode_entry(&packet(
            0,
            Some(0),
            crate::registry::RAW_NETWORK,
            raw(0x01, b"body"),
        ));
        assert_eq!(
            entry,
            Entry::Packet {
                id: 0x01,
                payload: b"body".to_vec(),
                clientbound: true,
                play: true,
            }
        );

        // Upstream: `varint id + payload` already.
        let entry = decode_entry(&ReplayPacket {
            index: 0,
            time_ms: Some(0),
            packet_id: 0x26,
            event: None,
            body_len: 3,
            body: vec![0xaa, 0xbb, 0xcc],
        });
        assert_eq!(
            entry,
            Entry::Packet {
                id: 0x26,
                payload: vec![0xaa, 0xbb, 0xcc],
                clientbound: true,
                play: true,
            }
        );

        // Lunar-only event.
        assert_eq!(
            decode_entry(&packet(0, Some(0), crate::registry::TICK_MARKER, vec![])),
            Entry::Lunar
        );

        // A RawNetwork body that stops mid-field.
        assert_eq!(
            decode_entry(&packet(0, Some(0), crate::registry::RAW_NETWORK, vec![0x01])),
            Entry::Undecodable
        );
    }

    #[test]
    fn score_rows_sort_high_first_ties_by_name() {
        let scores: std::collections::BTreeMap<String, i32> =
            [("b".to_owned(), 2), ("a".to_owned(), 2), ("c".to_owned(), 9)]
                .into_iter()
                .collect();
        let rows = score_rows(&scores);
        assert_eq!(
            rows,
            vec![
                ScoreRow {
                    entry: "c".into(),
                    value: 9
                },
                ScoreRow {
                    entry: "a".into(),
                    value: 2
                },
                ScoreRow {
                    entry: "b".into(),
                    value: 2
                },
            ]
        );
    }
}
