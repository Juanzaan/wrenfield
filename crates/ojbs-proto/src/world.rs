//! Client-side world tracker for the typed 1.8.9 clientbound play stream.
//!
//! [`WorldState::apply`] consumes a [`ClientboundPacket`] and folds it into a
//! bounded snapshot: the local player, the entity table, loaded chunk columns
//! (per-section non-air counts plus a compact sparse non-air map), the
//! scoreboard and team table, and world time / keep-alive counters.
//!
//! Every collection has a configurable ceiling in [`WorldConfig`]. A packet
//! that would exceed a ceiling, carry a non-finite coordinate, an out-of-range
//! enum byte, an invalid block state or a malformed chunk payload is refused
//! with [`WorldError`] and leaves the state unchanged (fail closed). A packet
//! that only updates untracked state (chat, inventory, sounds, particles,
//! `WindowItems`, ...) is accepted and ignored.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt;

use crate::play::{
    ChunkColumn, ClientboundPacket, MetadataEntry, MetadataValue, PlayError, CHUNK_SECTION_BLOCKS,
};
use crate::varint::{BlockPos, Cursor, CursorError};

/// Default entity ceiling (matches the protocol's Destroy Entities cap).
pub const DEFAULT_MAX_ENTITIES: usize = 4096;
/// Default loaded-chunk ceiling.
pub const DEFAULT_MAX_CHUNKS: usize = 1024;
/// Default total score entry ceiling across all objectives.
pub const DEFAULT_MAX_SCOREBOARD_ENTRIES: usize = 4096;
/// Default objective ceiling.
pub const DEFAULT_MAX_OBJECTIVES: usize = 16;
/// Default team ceiling.
pub const DEFAULT_MAX_TEAMS: usize = 256;
/// Default total team membership ceiling across all teams.
pub const DEFAULT_MAX_TEAM_MEMBERS: usize = 4096;
/// Default sparse non-air block entries kept per chunk (one full column is 65536).
pub const DEFAULT_MAX_BLOCKS_PER_CHUNK: usize = 65536;
/// Default metadata string length kept on an entity.
pub const DEFAULT_MAX_METADATA_STRING_CHARS: usize = 256;
/// Default active effect ceiling on one entity (or the local player).
pub const DEFAULT_MAX_EFFECTS: usize = 32;
/// Default local-palette ceiling per section (the full 8-bit palette range).
pub const DEFAULT_MAX_PALETTE_ENTRIES: usize = 256;
/// Default light-array byte ceiling per chunk column (all 16 sections, both nibble arrays).
pub const DEFAULT_MAX_LIGHT_BYTES_PER_CHUNK: usize = 65536;
/// Default ceiling on full block states retained across all chunks (64 full columns).
pub const DEFAULT_MAX_STORED_BLOCKS: usize = 64 * 65536;

/// Vanilla chunk section count per column (1.8 world height is 256).
pub const SECTIONS_PER_CHUNK: usize = 16;

/// How [`ChunkData::data`] sections are laid out.
///
/// `Auto` uses the legacy fixed 1.8.9 wire size when the byte length matches
/// exactly and the paletted section stream otherwise. Force one format when
/// trailing bytes make the two ambiguous.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SectionFormat {
    /// Exact legacy length selects legacy; every other payload is paletted.
    #[default]
    Auto,
    /// Fixed 1.8.9 layout: 4096 block shorts, metadata nibbles, light nibbles.
    Legacy,
    /// Bits-per-block + palette + packed longs + light flag/nibbles per section.
    Palette,
}

/// Ceilings for every tracked collection.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorldConfig {
    pub max_entities: usize,
    pub max_chunks: usize,
    pub max_scoreboard_entries: usize,
    pub max_objectives: usize,
    pub max_teams: usize,
    pub max_team_members: usize,
    pub max_blocks_per_chunk: usize,
    pub max_metadata_string_chars: usize,
    pub max_effects: usize,
    /// Retain a full 16x16x16 block-state array per decoded section. Default
    /// false: only the sparse non-air map and per-section counts are kept.
    pub store_full_sections: bool,
    /// Largest local palette accepted in one section.
    pub max_palette_entries: usize,
    /// Largest total of retained block/sky light nibble arrays per chunk.
    pub max_light_bytes_per_chunk: usize,
    /// Largest total of full section block entries retained across all chunks.
    pub max_stored_blocks: usize,
    /// Layout used when decoding `ChunkData` payloads.
    pub section_format: SectionFormat,
}

impl Default for WorldConfig {
    fn default() -> Self {
        Self {
            max_entities: DEFAULT_MAX_ENTITIES,
            max_chunks: DEFAULT_MAX_CHUNKS,
            max_scoreboard_entries: DEFAULT_MAX_SCOREBOARD_ENTRIES,
            max_objectives: DEFAULT_MAX_OBJECTIVES,
            max_teams: DEFAULT_MAX_TEAMS,
            max_team_members: DEFAULT_MAX_TEAM_MEMBERS,
            max_blocks_per_chunk: DEFAULT_MAX_BLOCKS_PER_CHUNK,
            max_metadata_string_chars: DEFAULT_MAX_METADATA_STRING_CHARS,
            max_effects: DEFAULT_MAX_EFFECTS,
            store_full_sections: false,
            max_palette_entries: DEFAULT_MAX_PALETTE_ENTRIES,
            max_light_bytes_per_chunk: DEFAULT_MAX_LIGHT_BYTES_PER_CHUNK,
            max_stored_blocks: DEFAULT_MAX_STORED_BLOCKS,
            section_format: SectionFormat::Auto,
        }
    }
}

/// Why a packet was refused. Refused packets never mutate [`WorldState`].
#[derive(Debug, Clone, PartialEq)]
pub enum WorldError {
    /// A new entity would exceed [`WorldConfig::max_entities`].
    EntityCap { max: usize },
    /// Loading a new chunk would exceed [`WorldConfig::max_chunks`].
    ChunkCap { max: usize },
    /// A new objective would exceed [`WorldConfig::max_objectives`].
    ObjectiveCap { max: usize },
    /// A new score entry would exceed [`WorldConfig::max_scoreboard_entries`].
    ScoreCap { max: usize },
    /// A new team would exceed [`WorldConfig::max_teams`].
    TeamCap { max: usize },
    /// Total team memberships would exceed [`WorldConfig::max_team_members`].
    TeamMemberCap { max: usize },
    /// Adding a new active effect would exceed [`WorldConfig::max_effects`].
    EffectCap { max: usize },
    /// A float field was NaN or infinite.
    NonFinite { field: &'static str },
    /// An enum/action/range field carried a value the tracker does not accept.
    InvalidValue { field: &'static str, value: i64 },
    /// A chunk coordinate could not be expanded into a block coordinate.
    CoordinateOutOfRange { field: &'static str },
    /// A block state VarInt was outside the 12-bit id + 4-bit metadata range.
    InvalidBlockState(i32),
    /// A metadata string exceeded the tracker's cap.
    StringTooLong { field: &'static str, len: usize, max: usize },
    /// A chunk section palette exceeded [`WorldConfig::max_palette_entries`].
    PaletteCap { len: usize, max: usize },
    /// A packed block index named an entry outside the section palette.
    PaletteIndexOutOfRange { index: usize, len: usize },
    /// A section region reserved more light nibble bytes than allowed.
    LightCap { bytes: usize, max: usize },
    /// Retaining full block arrays would exceed [`WorldConfig::max_stored_blocks`].
    StoredBlockCap { max: usize },
    /// A paletted section was structurally malformed.
    MalformedSection { field: &'static str },
    /// Chunk data could not be parsed (bad mask, short payload, bad zlib).
    Chunk(PlayError),
}

impl fmt::Display for WorldError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EntityCap { max } => write!(f, "entity cap {max} reached"),
            Self::ChunkCap { max } => write!(f, "chunk cap {max} reached"),
            Self::ObjectiveCap { max } => write!(f, "objective cap {max} reached"),
            Self::ScoreCap { max } => write!(f, "scoreboard entry cap {max} reached"),
            Self::TeamCap { max } => write!(f, "team cap {max} reached"),
            Self::TeamMemberCap { max } => write!(f, "team member cap {max} reached"),
            Self::EffectCap { max } => write!(f, "effect cap {max} reached"),
            Self::NonFinite { field } => write!(f, "field {field} is not finite"),
            Self::InvalidValue { field, value } => {
                write!(f, "field {field} has invalid value {value}")
            }
            Self::CoordinateOutOfRange { field } => {
                write!(f, "field {field} overflows block coordinates")
            }
            Self::InvalidBlockState(state) => write!(f, "invalid block state {state}"),
            Self::StringTooLong { field, len, max } => {
                write!(f, "field {field} is {len} chars, cap is {max}")
            }
            Self::PaletteCap { len, max } => {
                write!(f, "section palette of {len} entries exceeds {max}")
            }
            Self::PaletteIndexOutOfRange { index, len } => {
                write!(f, "palette index {index} out of range for {len} entries")
            }
            Self::LightCap { bytes, max } => {
                write!(f, "section light arrays total {bytes} bytes, cap is {max}")
            }
            Self::StoredBlockCap { max } => {
                write!(f, "stored full-section blocks cap {max} reached")
            }
            Self::MalformedSection { field } => {
                write!(f, "malformed chunk section field {field}")
            }
            Self::Chunk(err) => write!(f, "chunk parse failed: {err}"),
        }
    }
}

impl std::error::Error for WorldError {}

// ---------------------------------------------------------------------------
// Entities
// ---------------------------------------------------------------------------

/// What spawned an entity.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EntityKind {
    Player {
        uuid: [u8; 16],
        name: Option<String>,
        current_item: i16,
    },
    Mob {
        kind: u8,
    },
    Object {
        kind: i8,
        object_data: i32,
    },
    Painting {
        title: String,
        direction: u8,
    },
    ExperienceOrb {
        count: i16,
    },
    Global {
        kind: i8,
    },
}

/// Coarse entity class for [`WorldState::nearest_entity`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntityClass {
    Any,
    Player,
    Mob,
    Object,
    Painting,
    ExperienceOrb,
    Global,
}

impl EntityKind {
    pub fn class(&self) -> EntityClass {
        match self {
            Self::Player { .. } => EntityClass::Player,
            Self::Mob { .. } => EntityClass::Mob,
            Self::Object { .. } => EntityClass::Object,
            Self::Painting { .. } => EntityClass::Painting,
            Self::ExperienceOrb { .. } => EntityClass::ExperienceOrb,
            Self::Global { .. } => EntityClass::Global,
        }
    }

    pub fn uuid(&self) -> Option<[u8; 16]> {
        match self {
            Self::Player { uuid, .. } => Some(*uuid),
            _ => None,
        }
    }

    pub fn is_living(&self) -> bool {
        matches!(self, Self::Player { .. } | Self::Mob { .. })
    }
}

/// Compact metadata value. Slots, vectors and rotations are reduced to
/// [`MetaValue::Other`] so entity state never retains item NBT.
#[derive(Debug, Clone, PartialEq)]
pub enum MetaValue {
    Byte(i8),
    Short(i16),
    Int(i32),
    Float(f32),
    String(String),
    Other,
}

/// One active status effect on an entity or the local player.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActiveEffect {
    pub effect_id: i8,
    pub amplifier: i8,
    pub duration: i32,
    pub hide_particles: bool,
}

/// A tracked non-local entity.
#[derive(Debug, Clone, PartialEq)]
pub struct Entity {
    pub id: i32,
    pub kind: EntityKind,
    pub position: [f64; 3],
    /// Blocks per tick (`short / 8000`).
    pub velocity: [f64; 3],
    /// Degrees (`byte * 360 / 256`).
    pub yaw: f32,
    pub pitch: f32,
    pub head_yaw: f32,
    pub on_ground: bool,
    /// DataWatcher index 0 byte flags.
    pub flags: u8,
    pub metadata: BTreeMap<u8, MetaValue>,
    /// Known for living entities once metadata index 6, spawn defaults or a
    /// death status supplies it.
    pub health: Option<f32>,
    pub effects: BTreeMap<i8, ActiveEffect>,
    pub last_status: Option<u8>,
}

impl Entity {
    pub fn is_living(&self) -> bool {
        self.kind.is_living()
    }

    pub fn name(&self) -> Option<&str> {
        match &self.kind {
            EntityKind::Player { name, .. } => name.as_deref(),
            _ => None,
        }
    }

    pub fn uuid(&self) -> Option<[u8; 16]> {
        self.kind.uuid()
    }
}

fn byte_angle(angle: i8) -> f32 {
    f32::from(angle) * 360.0 / 256.0
}

fn short_velocity(value: i16) -> f64 {
    f64::from(value) / 8000.0
}

fn velocity_vec(velocity: [i16; 3]) -> [f64; 3] {
    [
        short_velocity(velocity[0]),
        short_velocity(velocity[1]),
        short_velocity(velocity[2]),
    ]
}

fn finite_vec3(field: &'static str, position: [f64; 3]) -> Result<[f64; 3], WorldError> {
    for value in position {
        if !value.is_finite() {
            return Err(WorldError::NonFinite { field });
        }
    }
    Ok(position)
}

fn check_metadata(
    entries: &[MetadataEntry],
    max_string: usize,
) -> Result<(BTreeMap<u8, MetaValue>, Option<u8>, Option<f32>), WorldError> {
    let mut metadata = BTreeMap::new();
    let mut flags = None;
    let mut health = None;
    for entry in entries {
        let value = match &entry.value {
            MetadataValue::Byte(v) => {
                if entry.index == 0 {
                    flags = Some(*v as u8);
                }
                MetaValue::Byte(*v)
            }
            MetadataValue::Short(v) => MetaValue::Short(*v),
            MetadataValue::Int(v) => MetaValue::Int(*v),
            MetadataValue::Float(v) => {
                if !v.is_finite() {
                    return Err(WorldError::NonFinite {
                        field: "metadata float",
                    });
                }
                if entry.index == 6 {
                    health = Some(*v);
                }
                MetaValue::Float(*v)
            }
            MetadataValue::String(s) => {
                let len = s.chars().count();
                if len > max_string {
                    return Err(WorldError::StringTooLong {
                        field: "metadata string",
                        len,
                        max: max_string,
                    });
                }
                MetaValue::String(s.clone())
            }
            MetadataValue::Slot(_) | MetadataValue::Vector3i { .. } => MetaValue::Other,
            MetadataValue::Rotation { x, y, z } => {
                if !x.is_finite() || !y.is_finite() || !z.is_finite() {
                    return Err(WorldError::NonFinite {
                        field: "metadata rotation",
                    });
                }
                MetaValue::Other
            }
        };
        metadata.insert(entry.index, value);
    }
    Ok((metadata, flags, health))
}

// ---------------------------------------------------------------------------
// Chunks
// ---------------------------------------------------------------------------

/// Per-section summary: the count of non-air blocks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SectionSummary {
    pub non_air: u16,
}

/// One decoded section kept when [`WorldConfig::store_full_sections`] is on.
/// `blocks` is a 4096-entry 16x16x16 array of 1.8.9 block states
/// (`(block_id << 4) | metadata`) indexed `x | (z << 4) | (y << 8)`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SectionData {
    pub bits_per_block: u8,
    /// Decoded palette (empty for a direct/global section).
    pub palette: Vec<u16>,
    pub blocks: Vec<u16>,
}

/// Nibble light arrays retained for one section (2048 bytes each when present).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SectionLight {
    pub block_light: Option<Vec<u8>>,
    pub sky_light: Option<Vec<u8>>,
}

impl SectionLight {
    fn byte_len(&self) -> usize {
        self.block_light.as_ref().map_or(0, Vec::len) + self.sky_light.as_ref().map_or(0, Vec::len)
    }
}

fn nibble(array: &[u8], index: usize) -> Option<u8> {
    let byte = *array.get(index >> 1)?;
    Some(if index & 1 == 0 { byte & 0x0F } else { byte >> 4 })
}

/// One loaded chunk column. Blocks are always summarised as per-section
/// non-air counts plus a sorted sparse list of `(local_index, block_state)`;
/// when [`WorldConfig::store_full_sections`] is set the decoded 16^3 block
/// arrays are retained alongside it. Light arrays are retained when present.
///
/// `local_index = x | (z << 4) | (y << 8)` (0..=65535), and `block_state` is
/// `(block_id << 4) | metadata`, the same layout as `BlockChange`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChunkState {
    pub x: i32,
    pub z: i32,
    pub ground_up: bool,
    pub primary_bit_mask: u16,
    pub biomes: Option<[u8; 256]>,
    pub dominant_biome: Option<u8>,
    /// Section index (0..=15) -> non-air count.
    pub sections: BTreeMap<u8, SectionSummary>,
    /// Sorted by local index; contains only non-air entries.
    pub non_air_blocks: Vec<(u16, u16)>,
    /// False when the column had more non-air blocks than the configured
    /// sparse cap; `block_at` then returns `None` for blocks it could not keep.
    pub sparse_complete: bool,
    /// Full 4096-entry block-state arrays, populated only when
    /// `store_full_sections` is enabled.
    pub full_sections: BTreeMap<u8, SectionData>,
    /// Retained nibble light arrays per section.
    pub lights: BTreeMap<u8, SectionLight>,
}

impl ChunkState {
    /// Non-air block count in one section (0 when the section was absent).
    pub fn non_air_in_section(&self, section_y: u8) -> u16 {
        self.sections.get(&section_y).map_or(0, |s| s.non_air)
    }

    /// Total non-air blocks across all sections.
    pub fn total_non_air(&self) -> u32 {
        self.sections.values().map(|s| u32::from(s.non_air)).sum()
    }

    /// Biome id at local column coordinates (0..16).
    pub fn biome_at(&self, local_x: u8, local_z: u8) -> Option<u8> {
        let biomes = self.biomes?;
        if local_x >= 16 || local_z >= 16 {
            return None;
        }
        Some(biomes[(usize::from(local_z) << 4) | usize::from(local_x)])
    }

    /// Full decoded section storage, when enabled and decoded.
    pub fn section_data(&self, section_y: u8) -> Option<&SectionData> {
        self.full_sections.get(&section_y)
    }

    /// Full stored block array entry count across this chunk.
    pub fn stored_blocks(&self) -> usize {
        self.full_sections
            .values()
            .map(|section| section.blocks.len())
            .sum()
    }

    /// Block-state array for local coordinates (0..16).
    pub fn block_state_at_local(&self, local_x: u8, y: u8, local_z: u8) -> Option<u16> {
        if local_x >= 16 || local_z >= 16 {
            return None;
        }
        let section = self.full_sections.get(&(y >> 4))?;
        let idx = usize::from(local_x) | (usize::from(local_z) << 4) | (usize::from(y & 0x0F) << 8);
        section.blocks.get(idx).copied()
    }

    /// Block light nibble at local coordinates, when an array was supplied.
    pub fn block_light_at(&self, local_x: u8, y: u8, local_z: u8) -> Option<u8> {
        if local_x >= 16 || local_z >= 16 {
            return None;
        }
        let light = self.lights.get(&(y >> 4))?;
        let idx = usize::from(local_x) | (usize::from(local_z) << 4) | (usize::from(y & 0x0F) << 8);
        nibble(light.block_light.as_ref()?, idx)
    }

    /// Sky light nibble at local coordinates, when an array was supplied.
    pub fn sky_light_at(&self, local_x: u8, y: u8, local_z: u8) -> Option<u8> {
        if local_x >= 16 || local_z >= 16 {
            return None;
        }
        let light = self.lights.get(&(y >> 4))?;
        let idx = usize::from(local_x) | (usize::from(local_z) << 4) | (usize::from(y & 0x0F) << 8);
        nibble(light.sky_light.as_ref()?, idx)
    }

    /// Block state at local coordinates. `None` means unknown (chunk sparse
    /// storage was truncated and full sections are off); `Some(0)` means air.
    pub fn block_at_local(&self, local_x: u8, y: u8, local_z: u8) -> Option<u16> {
        if local_x >= 16 || local_z >= 16 {
            return None;
        }
        if let Some(state) = self.block_state_at_local(local_x, y, local_z) {
            return Some(state);
        }
        let idx = u16::from(local_x) | (u16::from(local_z) << 4) | (u16::from(y) << 8);
        match self.non_air_blocks.binary_search_by_key(&idx, |entry| entry.0) {
            Ok(pos) => Some(self.non_air_blocks[pos].1),
            Err(_) => {
                if self.sparse_complete {
                    Some(0)
                } else if self
                    .sections
                    .get(&(y >> 4))
                    .is_none_or(|section| section.non_air == 0)
                {
                    Some(0)
                } else {
                    None
                }
            }
        }
    }

    fn inc_section(&mut self, section_y: u8) {
        let section = self
            .sections
            .entry(section_y)
            .or_insert(SectionSummary { non_air: 0 });
        section.non_air = section.non_air.saturating_add(1);
    }

    fn dec_section(&mut self, section_y: u8) {
        if let Some(section) = self.sections.get_mut(&section_y) {
            section.non_air = section.non_air.saturating_sub(1);
        }
    }

    fn set_local_block(&mut self, idx: u16, state: u16, max_blocks: usize) {
        let section_y = (idx >> 12) as u8;
        if let Some(section) = self.full_sections.get_mut(&section_y) {
            let offset = usize::from(idx & 0x0FFF);
            if let Some(slot) = section.blocks.get_mut(offset) {
                *slot = state;
            }
        }
        let non_air = (state >> 4) != 0;
        match self.non_air_blocks.binary_search_by_key(&idx, |entry| entry.0) {
            Ok(pos) => {
                if non_air {
                    self.non_air_blocks[pos].1 = state;
                } else {
                    self.non_air_blocks.remove(pos);
                    self.dec_section(section_y);
                }
            }
            Err(pos) => {
                if !non_air {
                    return;
                }
                let known_air = self.sparse_complete
                    || self
                        .sections
                        .get(&section_y)
                        .is_none_or(|section| section.non_air == 0);
                if self.non_air_blocks.len() >= max_blocks {
                    self.sparse_complete = false;
                    if known_air {
                        self.inc_section(section_y);
                    }
                    return;
                }
                self.non_air_blocks.insert(pos, (idx, state));
                if known_air {
                    self.inc_section(section_y);
                }
            }
        }
    }

    fn dominant_of(biomes: &[u8; 256]) -> u8 {
        let mut counts = [0u32; 256];
        for &biome in biomes {
            counts[usize::from(biome)] += 1;
        }
        let mut best = 0u8;
        let mut best_count = 0u32;
        for (id, &count) in counts.iter().enumerate() {
            if count > best_count {
                best = id as u8;
                best_count = count;
            }
        }
        best
    }

    fn from_decoded(
        decoded: DecodedColumn,
        existing: Option<&ChunkState>,
        config: &WorldConfig,
    ) -> Result<ChunkState, WorldError> {
        let max_blocks = config.max_blocks_per_chunk;
        let mut sections = BTreeMap::new();
        let mut sparse = Vec::new();
        let mut total_non_air = 0usize;
        for (&section_y, section) in &decoded.sections {
            let mut non_air: u16 = 0;
            let base = u16::from(section_y) << 12;
            for (index, &state) in section.blocks.iter().enumerate().take(CHUNK_SECTION_BLOCKS) {
                if state >> 4 == 0 {
                    continue;
                }
                non_air = non_air.saturating_add(1);
                total_non_air += 1;
                if sparse.len() < max_blocks {
                    sparse.push((base | index as u16, state));
                }
            }
            sections.insert(section_y, SectionSummary { non_air });
        }
        let mut complete = total_non_air <= max_blocks;
        let mut biomes = None;
        let mut mask = decoded.primary_bit_mask;
        let mut full_sections = BTreeMap::new();
        let mut lights = BTreeMap::new();
        if config.store_full_sections {
            for (&section_y, section) in &decoded.sections {
                full_sections.insert(
                    section_y,
                    SectionData {
                        bits_per_block: section.bits_per_block,
                        palette: section.palette.clone(),
                        blocks: section.blocks.clone(),
                    },
                );
            }
        }
        for (&section_y, section) in &decoded.sections {
            let light = SectionLight {
                block_light: section.block_light.clone(),
                sky_light: section.sky_light.clone(),
            };
            if light.block_light.is_some() || light.sky_light.is_some() {
                lights.insert(section_y, light);
            }
        }
        if decoded.ground_up {
            biomes = decoded.biomes;
        } else if let Some(old) = existing {
            let new_mask = decoded.primary_bit_mask;
            for (&section_y, &summary) in &old.sections {
                if new_mask & (1u16 << section_y) == 0 {
                    sections.insert(section_y, summary);
                }
            }
            let retained_incomplete = !old.sparse_complete
                && old
                    .sections
                    .keys()
                    .any(|&section_y| new_mask & (1u16 << section_y) == 0);
            complete = complete && !retained_incomplete;
            for &(idx, state) in &old.non_air_blocks {
                let section_y = (idx >> 12) as u8;
                if new_mask & (1u16 << section_y) == 0 {
                    sparse.push((idx, state));
                }
            }
            sparse.sort_unstable_by_key(|entry| entry.0);
            if sparse.len() > max_blocks {
                sparse.truncate(max_blocks);
                complete = false;
            }
            for (&section_y, data) in &old.full_sections {
                if new_mask & (1u16 << section_y) == 0 {
                    full_sections.insert(section_y, data.clone());
                }
            }
            for (&section_y, light) in &old.lights {
                if new_mask & (1u16 << section_y) == 0 {
                    lights.insert(section_y, light.clone());
                }
            }
            biomes = old.biomes;
            mask = sections.keys().fold(0u16, |acc, &section_y| {
                if section_y < 16 {
                    acc | (1u16 << section_y)
                } else {
                    acc
                }
            });
        }
        let light_bytes: usize = lights.values().map(SectionLight::byte_len).sum();
        if light_bytes > config.max_light_bytes_per_chunk {
            return Err(WorldError::LightCap {
                bytes: light_bytes,
                max: config.max_light_bytes_per_chunk,
            });
        }
        let dominant_biome = biomes.as_ref().map(Self::dominant_of);
        Ok(ChunkState {
            x: decoded.x,
            z: decoded.z,
            ground_up: decoded.ground_up,
            primary_bit_mask: mask,
            biomes,
            dominant_biome,
            sections,
            non_air_blocks: sparse,
            sparse_complete: complete,
            full_sections,
            lights,
        })
    }

}

// ---------------------------------------------------------------------------
// Section decoder
// ---------------------------------------------------------------------------

/// Internal intermediate decoded from either wire layout.
struct DecodedColumn {
    x: i32,
    z: i32,
    ground_up: bool,
    primary_bit_mask: u16,
    sections: BTreeMap<u8, DecodedSection>,
    biomes: Option<[u8; 256]>,
}

struct DecodedSection {
    blocks: Vec<u16>,
    palette: Vec<u16>,
    bits_per_block: u8,
    block_light: Option<Vec<u8>>,
    sky_light: Option<Vec<u8>>,
}

impl DecodedColumn {
    fn from_legacy(column: &ChunkColumn) -> DecodedColumn {
        let mut sections = BTreeMap::new();
        for (section_y, section) in &column.sections {
            sections.insert(*section_y, decode_legacy_section(section));
        }
        DecodedColumn {
            x: column.x,
            z: column.z,
            ground_up: column.ground_up,
            primary_bit_mask: column.primary_bit_mask,
            sections,
            biomes: column.biomes,
        }
    }
}

fn decode_legacy_section(section: &crate::play::ChunkSection) -> DecodedSection {
    let mut blocks = Vec::with_capacity(CHUNK_SECTION_BLOCKS);
    for (index, &raw_id) in section.blocks.iter().enumerate().take(CHUNK_SECTION_BLOCKS) {
        let block_id = raw_id & 0x0FFF;
        let byte = section
            .metadata
            .get(index >> 1)
            .copied()
            .unwrap_or(0);
        let meta = if index & 1 == 0 { byte & 0x0F } else { byte >> 4 };
        blocks.push((block_id << 4) | u16::from(meta));
    }
    let palette: Vec<u16> = blocks
        .iter()
        .copied()
        .collect::<BTreeSet<u16>>()
        .into_iter()
        .collect();
    DecodedSection {
        blocks,
        palette,
        bits_per_block: 16,
        block_light: Some(section.block_light.clone()),
        sky_light: section.sky_light.clone(),
    }
}

fn cursor_chunk(err: CursorError) -> WorldError {
    WorldError::Chunk(PlayError::Cursor(err))
}

/// Decode one paletted section from the start of `data` and return how many
/// bytes it consumed.
///
/// Layout: `u8 bits_per_block` (4..=8 local palette, 13 direct/global),
/// `VarInt palette_len` + `palette_len` state VarInts (local only), packed
/// little-endian i64 words (`floor(64 / bits)` entries per word, low bits
/// first, entries never straddle a word), then `u8 light_flags` (bit 0 block
/// light, bit 1 sky light) followed by the flagged 2048-byte nibble arrays.
/// Values are 1.8.9 block states `(block_id << 4) | metadata`; a global value
/// is the state id itself.
fn decode_palette_section_cursor(
    c: &mut Cursor<'_>,
    sky_light: bool,
    config: &WorldConfig,
) -> Result<DecodedSection, WorldError> {
    let bits = c.read_u8().map_err(cursor_chunk)?;
    let global = match bits {
        4..=8 => false,
        13 => true,
        other => {
            return Err(WorldError::InvalidValue {
                field: "bits per block",
                value: i64::from(other),
            })
        }
    };
    let palette = if global {
        Vec::new()
    } else {
        let len = c.read_varint().map_err(cursor_chunk)?;
        if len < 0 {
            return Err(cursor_chunk(CursorError::NegativeLength(len)));
        }
        let len = len as usize;
        if len == 0 {
            return Err(WorldError::MalformedSection {
                field: "empty palette",
            });
        }
        if len > config.max_palette_entries {
            return Err(WorldError::PaletteCap {
                len,
                max: config.max_palette_entries,
            });
        }
        let mut palette = Vec::with_capacity(len);
        for _ in 0..len {
            let value = c.read_varint().map_err(cursor_chunk)?;
            let state = u16::try_from(value).map_err(|_| WorldError::InvalidBlockState(value))?;
            palette.push(state);
        }
        palette
    };
    let bits_usize = usize::from(bits);
    let per_long = 64 / bits_usize;
    let words = (CHUNK_SECTION_BLOCKS + per_long - 1) / per_long;
    let mask = (1u64 << bits) - 1;
    let byte_len = words * 8;
    if c.remaining() < byte_len {
        return Err(cursor_chunk(CursorError::Truncated {
            needed: byte_len,
            remaining: c.remaining(),
        }));
    }
    let mut blocks = Vec::with_capacity(CHUNK_SECTION_BLOCKS);
    for _ in 0..words {
        let raw = c.read_bytes(8).map_err(cursor_chunk)?;
        let mut word = u64::from_le_bytes([raw[0], raw[1], raw[2], raw[3], raw[4], raw[5], raw[6], raw[7]]);
        for _ in 0..per_long {
            if blocks.len() >= CHUNK_SECTION_BLOCKS {
                break;
            }
            let value = word & mask;
            word >>= bits;
            if global {
                blocks.push(value as u16);
            } else {
                let index = value as usize;
                let state = *palette.get(index).ok_or(WorldError::PaletteIndexOutOfRange {
                    index,
                    len: palette.len(),
                })?;
                blocks.push(state);
            }
        }
    }
    let flags = c.read_u8().map_err(cursor_chunk)?;
    if flags & !0x03 != 0 {
        return Err(WorldError::InvalidValue {
            field: "light flags",
            value: i64::from(flags),
        });
    }
    let block_light = if flags & 0x01 != 0 {
        Some(c.read_bytes(2048).map_err(cursor_chunk)?.to_vec())
    } else {
        None
    };
    let sky = if flags & 0x02 != 0 {
        if !sky_light {
            return Err(WorldError::Chunk(PlayError::SkyLightMismatch {
                expected: sky_light,
            }));
        }
        Some(c.read_bytes(2048).map_err(cursor_chunk)?.to_vec())
    } else {
        None
    };
    Ok(DecodedSection {
        blocks,
        palette,
        bits_per_block: bits,
        block_light,
        sky_light: sky,
    })
}

/// Decode one paletted section payload (see the layout in the module docs).
/// Trailing bytes after the section are ignored.
pub fn decode_paletted_section(
    data: &[u8],
    sky_light: bool,
    config: &WorldConfig,
) -> Result<(SectionData, SectionLight), WorldError> {
    let mut c = Cursor::new(data);
    let section = decode_palette_section_cursor(&mut c, sky_light, config)?;
    Ok((
        SectionData {
            bits_per_block: section.bits_per_block,
            palette: section.palette,
            blocks: section.blocks,
        },
        SectionLight {
            block_light: section.block_light,
            sky_light: section.sky_light,
        },
    ))
}

fn decode_paletted_column(
    data: &[u8],
    x: i32,
    z: i32,
    mask: u16,
    ground_up: bool,
    sky_light: bool,
    config: &WorldConfig,
) -> Result<DecodedColumn, WorldError> {
    let mut c = Cursor::new(data);
    let mut sections = BTreeMap::new();
    for section_y in 0..16u8 {
        if mask & (1u16 << section_y) == 0 {
            continue;
        }
        sections.insert(
            section_y,
            decode_palette_section_cursor(&mut c, sky_light, config)?,
        );
    }
    let biomes = if ground_up {
        let bytes = c.read_bytes(256).map_err(cursor_chunk)?;
        let mut biomes = [0u8; 256];
        biomes.copy_from_slice(bytes);
        Some(biomes)
    } else {
        None
    };
    Ok(DecodedColumn {
        x,
        z,
        ground_up,
        primary_bit_mask: mask,
        sections,
        biomes,
    })
}

fn legacy_chunk_data_len(mask: u16, ground_up: bool, sky_light: bool) -> usize {
    let per_section = CHUNK_SECTION_BLOCKS * 2 + 2048 + 2048 + if sky_light { 2048 } else { 0 };
    mask.count_ones() as usize * per_section + if ground_up { 256 } else { 0 }
}

fn block_state_u16(state: i32) -> Result<u16, WorldError> {
    u16::try_from(state).map_err(|_| WorldError::InvalidBlockState(state))
}

// ---------------------------------------------------------------------------
// Local player
// ---------------------------------------------------------------------------

/// The client's own player.
#[derive(Debug, Clone, PartialEq)]
pub struct LocalPlayer {
    pub entity_id: Option<i32>,
    pub position: [f64; 3],
    pub yaw: f32,
    pub pitch: f32,
    pub health: f32,
    pub food: i32,
    pub saturation: f32,
    pub xp_bar: f32,
    pub xp_level: i32,
    pub xp_total: i32,
    pub gamemode: u8,
    pub dimension: i32,
    pub difficulty: u8,
    pub level_type: String,
    pub effects: BTreeMap<i8, ActiveEffect>,
}

impl LocalPlayer {
    fn fresh(entity_id: Option<i32>, gamemode: u8, dimension: i32) -> Self {
        Self {
            entity_id,
            position: [0.0; 3],
            yaw: 0.0,
            pitch: 0.0,
            health: 20.0,
            food: 20,
            saturation: 5.0,
            xp_bar: 0.0,
            xp_level: 0,
            xp_total: 0,
            gamemode,
            dimension,
            difficulty: 0,
            level_type: String::new(),
            effects: BTreeMap::new(),
        }
    }

    fn reset_vitals(&mut self) {
        self.position = [0.0; 3];
        self.yaw = 0.0;
        self.pitch = 0.0;
        self.health = 20.0;
        self.food = 20;
        self.saturation = 5.0;
        self.xp_bar = 0.0;
        self.xp_level = 0;
        self.xp_total = 0;
        self.level_type.clear();
        self.effects.clear();
    }
}

// ---------------------------------------------------------------------------
// Scoreboard
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Objective {
    pub name: String,
    pub display_name: String,
    pub render_type: String,
    pub scores: BTreeMap<String, i32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Team {
    pub name: String,
    pub display_name: String,
    pub prefix: String,
    pub suffix: String,
    pub friendly_fire: u8,
    pub name_tag_visibility: String,
    pub color: i8,
    pub members: BTreeSet<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Scoreboard {
    pub objectives: BTreeMap<String, Objective>,
    /// Display slot (0 list, 1 sidebar, 2 below name) -> objective name.
    pub display_slots: BTreeMap<u8, String>,
    pub teams: BTreeMap<String, Team>,
    /// Player name -> team name.
    pub player_team: HashMap<String, String>,
}

impl Scoreboard {
    fn total_scores(&self) -> usize {
        self.objectives.values().map(|o| o.scores.len()).sum()
    }

    fn total_members(&self) -> usize {
        self.teams.values().map(|t| t.members.len()).sum()
    }

    fn detach_player(&mut self, player: &str) {
        if let Some(team_name) = self.player_team.remove(player) {
            if let Some(team) = self.teams.get_mut(&team_name) {
                team.members.remove(player);
            }
        }
    }

    fn attach_player(&mut self, team_name: &str, player: &str) {
        self.detach_player(player);
        if let Some(team) = self.teams.get_mut(team_name) {
            team.members.insert(player.to_string());
            self.player_team
                .insert(player.to_string(), team_name.to_string());
        }
    }

    fn apply_objective(
        &mut self,
        name: &str,
        display_name: &str,
        action: u8,
        render_type: &str,
        max_objectives: usize,
    ) -> Result<(), WorldError> {
        match action {
            0 => {
                if !self.objectives.contains_key(name) && self.objectives.len() >= max_objectives {
                    return Err(WorldError::ObjectiveCap { max: max_objectives });
                }
                let objective = self
                    .objectives
                    .entry(name.to_string())
                    .or_insert_with(|| Objective {
                        name: name.to_string(),
                        display_name: String::new(),
                        render_type: String::new(),
                        scores: BTreeMap::new(),
                    });
                objective.display_name = display_name.to_string();
                objective.render_type = render_type.to_string();
                Ok(())
            }
            1 => {
                self.objectives.remove(name);
                self.display_slots.retain(|_, objective| objective != name);
                Ok(())
            }
            2 => {
                if let Some(objective) = self.objectives.get_mut(name) {
                    objective.display_name = display_name.to_string();
                    objective.render_type = render_type.to_string();
                }
                Ok(())
            }
            other => Err(WorldError::InvalidValue {
                field: "objective action",
                value: i64::from(other),
            }),
        }
    }

    fn apply_score(
        &mut self,
        player_name: &str,
        action: u8,
        objective_name: &str,
        value: i32,
        max_entries: usize,
    ) -> Result<(), WorldError> {
        match action {
            0 => {
                if !self.objectives.contains_key(objective_name) {
                    return Ok(());
                }
                if self.total_scores() >= max_entries {
                    // Updating an existing entry is still allowed at the cap.
                    let exists = self
                        .objectives
                        .get(objective_name)
                        .is_some_and(|objective| objective.scores.contains_key(player_name));
                    if !exists {
                        return Err(WorldError::ScoreCap { max: max_entries });
                    }
                }
                if let Some(objective) = self.objectives.get_mut(objective_name) {
                    objective.scores.insert(player_name.to_string(), value);
                }
                Ok(())
            }
            1 => {
                if let Some(objective) = self.objectives.get_mut(objective_name) {
                    objective.scores.remove(player_name);
                }
                Ok(())
            }
            other => Err(WorldError::InvalidValue {
                field: "score action",
                value: i64::from(other),
            }),
        }
    }

    fn apply_display(&mut self, position: u8, objective_name: &str) -> Result<(), WorldError> {
        if position > 2 {
            return Err(WorldError::InvalidValue {
                field: "display slot",
                value: i64::from(position),
            });
        }
        if objective_name.is_empty() {
            self.display_slots.remove(&position);
        } else {
            self.display_slots
                .insert(position, objective_name.to_string());
        }
        Ok(())
    }

    fn apply_team(
        &mut self,
        name: &str,
        mode: u8,
        display_name: &str,
        prefix: &str,
        suffix: &str,
        friendly_fire: u8,
        name_tag_visibility: &str,
        color: i8,
        players: &[String],
        max_teams: usize,
        max_members: usize,
    ) -> Result<(), WorldError> {
        match mode {
            0 => {
                if !self.teams.contains_key(name) && self.teams.len() >= max_teams {
                    return Err(WorldError::TeamCap { max: max_teams });
                }
                // Replacing a team drops its old membership first.
                if let Some(old) = self.teams.remove(name) {
                    for member in old.members {
                        if self.player_team.get(&member).is_some_and(|t| t == name) {
                            self.player_team.remove(&member);
                        }
                    }
                }
                self.teams.insert(
                    name.to_string(),
                    Team {
                        name: name.to_string(),
                        display_name: display_name.to_string(),
                        prefix: prefix.to_string(),
                        suffix: suffix.to_string(),
                        friendly_fire,
                        name_tag_visibility: name_tag_visibility.to_string(),
                        color,
                        members: BTreeSet::new(),
                    },
                );
                for player in players {
                    self.attach_player(name, player);
                }
                if self.total_members() > max_members {
                    return Err(WorldError::TeamMemberCap { max: max_members });
                }
                Ok(())
            }
            1 => {
                if let Some(old) = self.teams.remove(name) {
                    for member in old.members {
                        if self.player_team.get(&member).is_some_and(|t| t == name) {
                            self.player_team.remove(&member);
                        }
                    }
                }
                Ok(())
            }
            2 => {
                if let Some(team) = self.teams.get_mut(name) {
                    team.display_name = display_name.to_string();
                    team.prefix = prefix.to_string();
                    team.suffix = suffix.to_string();
                    team.friendly_fire = friendly_fire;
                    team.name_tag_visibility = name_tag_visibility.to_string();
                    team.color = color;
                }
                Ok(())
            }
            3 => {
                if !self.teams.contains_key(name) {
                    return Ok(());
                }
                for player in players {
                    self.attach_player(name, player);
                }
                if self.total_members() > max_members {
                    return Err(WorldError::TeamMemberCap { max: max_members });
                }
                Ok(())
            }
            4 => {
                if let Some(team) = self.teams.get_mut(name) {
                    for player in players {
                        team.members.remove(player);
                        if self.player_team.get(player).is_some_and(|t| t == name) {
                            self.player_team.remove(player);
                        }
                    }
                }
                Ok(())
            }
            other => Err(WorldError::InvalidValue {
                field: "team mode",
                value: i64::from(other),
            }),
        }
    }
}

// ---------------------------------------------------------------------------
// WorldState
// ---------------------------------------------------------------------------

/// Bounded client-side world snapshot built from clientbound play packets.
#[derive(Debug, Clone)]
pub struct WorldState {
    pub config: WorldConfig,
    pub player: LocalPlayer,
    pub entities: BTreeMap<i32, Entity>,
    /// Chunk column key `(chunk_x, chunk_z)`.
    pub chunks: HashMap<(i32, i32), ChunkState>,
    pub scoreboard: Scoreboard,
    /// Player list UUID -> username, used to resolve team membership.
    pub player_names: HashMap<[u8; 16], String>,
    pub world_time: i64,
    pub total_world_time: i64,
    /// Count of KeepAlive packets applied.
    pub keep_alive_ticks: u64,
    pub last_keep_alive_id: Option<i32>,
    /// Count of play packets handed to `apply`.
    pub received_packets: u64,
}

impl Default for WorldState {
    fn default() -> Self {
        Self::new()
    }
}

impl WorldState {
    pub fn new() -> Self {
        Self::with_config(WorldConfig::default())
    }

    pub fn with_config(config: WorldConfig) -> Self {
        Self {
            config,
            player: LocalPlayer::fresh(None, 0, 0),
            entities: BTreeMap::new(),
            chunks: HashMap::new(),
            scoreboard: Scoreboard::default(),
            player_names: HashMap::new(),
            world_time: 0,
            total_world_time: 0,
            keep_alive_ticks: 0,
            last_keep_alive_id: None,
            received_packets: 0,
        }
    }

    /// Fold one typed clientbound play packet into the state.
    pub fn apply(&mut self, packet: &ClientboundPacket) -> Result<(), WorldError> {
        self.received_packets = self.received_packets.saturating_add(1);
        match packet {
            ClientboundPacket::KeepAlive { id } => {
                self.keep_alive_ticks = self.keep_alive_ticks.saturating_add(1);
                self.last_keep_alive_id = Some(*id);
                Ok(())
            }
            ClientboundPacket::JoinGame(join) => {
                self.player = LocalPlayer::fresh(
                    Some(join.entity_id),
                    join.gamemode,
                    i32::from(join.dimension),
                );
                self.player.difficulty = join.difficulty;
                self.player.level_type = join.level_type.clone();
                self.entities.clear();
                self.chunks.clear();
                self.scoreboard = Scoreboard::default();
                self.player_names.clear();
                self.world_time = 0;
                self.total_world_time = 0;
                self.keep_alive_ticks = 0;
                self.last_keep_alive_id = None;
                Ok(())
            }
            ClientboundPacket::Respawn(respawn) => {
                self.player.dimension = respawn.dimension;
                self.player.difficulty = respawn.difficulty;
                self.player.gamemode = respawn.gamemode;
                self.player.reset_vitals();
                self.player.level_type = respawn.level_type.clone();
                self.entities.clear();
                self.chunks.clear();
                self.world_time = 0;
                self.total_world_time = 0;
                Ok(())
            }
            ClientboundPacket::PlayerPositionLook {
                x,
                y,
                z,
                yaw,
                pitch,
                flags,
            } => {
                let position = finite_vec3("position", [*x, *y, *z])?;
                if !yaw.is_finite() {
                    return Err(WorldError::NonFinite { field: "yaw" });
                }
                if !pitch.is_finite() {
                    return Err(WorldError::NonFinite { field: "pitch" });
                }
                if flags & 0x01 != 0 {
                    self.player.position[0] += position[0];
                } else {
                    self.player.position[0] = position[0];
                }
                if flags & 0x02 != 0 {
                    self.player.position[1] += position[1];
                } else {
                    self.player.position[1] = position[1];
                }
                if flags & 0x04 != 0 {
                    self.player.position[2] += position[2];
                } else {
                    self.player.position[2] = position[2];
                }
                if flags & 0x08 != 0 {
                    self.player.yaw += *yaw;
                } else {
                    self.player.yaw = *yaw;
                }
                if flags & 0x10 != 0 {
                    self.player.pitch += *pitch;
                } else {
                    self.player.pitch = *pitch;
                }
                if !self.player.position.iter().all(|v| v.is_finite()) {
                    return Err(WorldError::NonFinite {
                        field: "position",
                    });
                }
                Ok(())
            }
            ClientboundPacket::SpawnPlayer(spawn) => {
                let position = finite_vec3("spawn position", spawn.position)?;
                let (metadata, flags, health) =
                    check_metadata(&spawn.metadata, self.config.max_metadata_string_chars)?;
                let name = self.player_names.get(&spawn.uuid).cloned();
                let entity = Entity {
                    id: spawn.entity_id,
                    kind: EntityKind::Player {
                        uuid: spawn.uuid,
                        name,
                        current_item: spawn.current_item,
                    },
                    position,
                    velocity: [0.0; 3],
                    yaw: byte_angle(spawn.yaw),
                    pitch: byte_angle(spawn.pitch),
                    head_yaw: byte_angle(spawn.yaw),
                    on_ground: false,
                    flags: flags.unwrap_or(0),
                    metadata,
                    health: Some(health.unwrap_or(20.0)),
                    effects: BTreeMap::new(),
                    last_status: None,
                };
                self.insert_entity(entity)
            }
            ClientboundPacket::SpawnMob(spawn) => {
                let position = finite_vec3("spawn position", spawn.position)?;
                let (metadata, flags, health) =
                    check_metadata(&spawn.metadata, self.config.max_metadata_string_chars)?;
                let entity = Entity {
                    id: spawn.entity_id,
                    kind: EntityKind::Mob { kind: spawn.kind },
                    position,
                    velocity: velocity_vec(spawn.velocity),
                    yaw: byte_angle(spawn.yaw),
                    pitch: byte_angle(spawn.pitch),
                    head_yaw: byte_angle(spawn.head_pitch),
                    on_ground: false,
                    flags: flags.unwrap_or(0),
                    metadata,
                    health,
                    effects: BTreeMap::new(),
                    last_status: None,
                };
                self.insert_entity(entity)
            }
            ClientboundPacket::SpawnObject(spawn) => {
                let position = finite_vec3("spawn position", spawn.position)?;
                let entity = Entity {
                    id: spawn.entity_id,
                    kind: EntityKind::Object {
                        kind: spawn.kind,
                        object_data: spawn.object_data,
                    },
                    position,
                    velocity: velocity_vec(spawn.velocity),
                    yaw: byte_angle(spawn.yaw),
                    pitch: byte_angle(spawn.pitch),
                    head_yaw: byte_angle(spawn.yaw),
                    on_ground: false,
                    flags: 0,
                    metadata: BTreeMap::new(),
                    health: None,
                    effects: BTreeMap::new(),
                    last_status: None,
                };
                self.insert_entity(entity)
            }
            ClientboundPacket::SpawnPainting(painting) => {
                let yaw = match painting.direction {
                    0 => 0.0,
                    1 => 90.0,
                    2 => 180.0,
                    3 => 270.0,
                    _ => 0.0,
                };
                let entity = Entity {
                    id: painting.entity_id,
                    kind: EntityKind::Painting {
                        title: painting.title.clone(),
                        direction: painting.direction,
                    },
                    position: [
                        f64::from(painting.position.x),
                        f64::from(painting.position.y),
                        f64::from(painting.position.z),
                    ],
                    velocity: [0.0; 3],
                    yaw,
                    pitch: 0.0,
                    head_yaw: yaw,
                    on_ground: false,
                    flags: 0,
                    metadata: BTreeMap::new(),
                    health: None,
                    effects: BTreeMap::new(),
                    last_status: None,
                };
                self.insert_entity(entity)
            }
            ClientboundPacket::SpawnExperienceOrb {
                entity_id,
                position,
                count,
            } => {
                let position = finite_vec3("spawn position", *position)?;
                let entity = Entity {
                    id: *entity_id,
                    kind: EntityKind::ExperienceOrb { count: *count },
                    position,
                    velocity: [0.0; 3],
                    yaw: 0.0,
                    pitch: 0.0,
                    head_yaw: 0.0,
                    on_ground: false,
                    flags: 0,
                    metadata: BTreeMap::new(),
                    health: None,
                    effects: BTreeMap::new(),
                    last_status: None,
                };
                self.insert_entity(entity)
            }
            ClientboundPacket::SpawnGlobalEntity {
                entity_id,
                kind,
                position,
            } => {
                let position = [
                    f64::from(position[0]) / 32.0,
                    f64::from(position[1]) / 32.0,
                    f64::from(position[2]) / 32.0,
                ];
                let finite = finite_vec3("spawn position", position)?;
                let entity = Entity {
                    id: *entity_id,
                    kind: EntityKind::Global { kind: *kind },
                    position: finite,
                    velocity: [0.0; 3],
                    yaw: 0.0,
                    pitch: 0.0,
                    head_yaw: 0.0,
                    on_ground: false,
                    flags: 0,
                    metadata: BTreeMap::new(),
                    health: None,
                    effects: BTreeMap::new(),
                    last_status: None,
                };
                self.insert_entity(entity)
            }
            ClientboundPacket::EntityRelativeMove {
                entity_id,
                delta,
                on_ground,
            } => {
                if let Some(entity) = self.entities.get_mut(entity_id) {
                    entity.position[0] += f64::from(delta[0]) / 32.0;
                    entity.position[1] += f64::from(delta[1]) / 32.0;
                    entity.position[2] += f64::from(delta[2]) / 32.0;
                    entity.on_ground = *on_ground;
                }
                Ok(())
            }
            ClientboundPacket::EntityLook {
                entity_id,
                yaw,
                pitch,
                on_ground,
            } => {
                if let Some(entity) = self.entities.get_mut(entity_id) {
                    entity.yaw = byte_angle(*yaw);
                    entity.pitch = byte_angle(*pitch);
                    entity.on_ground = *on_ground;
                }
                Ok(())
            }
            ClientboundPacket::EntityLookAndRelativeMove {
                entity_id,
                delta,
                yaw,
                pitch,
                on_ground,
            } => {
                if let Some(entity) = self.entities.get_mut(entity_id) {
                    entity.position[0] += f64::from(delta[0]) / 32.0;
                    entity.position[1] += f64::from(delta[1]) / 32.0;
                    entity.position[2] += f64::from(delta[2]) / 32.0;
                    entity.yaw = byte_angle(*yaw);
                    entity.pitch = byte_angle(*pitch);
                    entity.on_ground = *on_ground;
                }
                Ok(())
            }
            ClientboundPacket::EntityTeleport {
                entity_id,
                position,
                yaw,
                pitch,
                on_ground,
            } => {
                let position = finite_vec3("teleport position", *position)?;
                if let Some(entity) = self.entities.get_mut(entity_id) {
                    entity.position = position;
                    entity.yaw = byte_angle(*yaw);
                    entity.pitch = byte_angle(*pitch);
                    entity.on_ground = *on_ground;
                }
                Ok(())
            }
            ClientboundPacket::EntityVelocity { entity_id, velocity } => {
                if let Some(entity) = self.entities.get_mut(entity_id) {
                    entity.velocity = velocity_vec(*velocity);
                }
                Ok(())
            }
            ClientboundPacket::Entity { entity_id } => {
                // 1.8.9 empty entity packet; nothing to update.
                let _ = entity_id;
                Ok(())
            }
            ClientboundPacket::DestroyEntities { entity_ids } => {
                for id in entity_ids {
                    self.entities.remove(id);
                }
                Ok(())
            }
            ClientboundPacket::CollectItem {
                collected_entity_id,
                ..
            } => {
                self.entities.remove(collected_entity_id);
                Ok(())
            }
            ClientboundPacket::EntityHeadLook {
                entity_id,
                head_yaw,
            } => {
                if let Some(entity) = self.entities.get_mut(entity_id) {
                    entity.head_yaw = byte_angle(*head_yaw);
                }
                Ok(())
            }
            ClientboundPacket::EntityMetadata {
                entity_id,
                metadata,
            } => {
                let (parsed, flags, health) =
                    check_metadata(metadata, self.config.max_metadata_string_chars)?;
                if let Some(entity) = self.entities.get_mut(entity_id) {
                    for (index, value) in parsed {
                        entity.metadata.insert(index, value);
                    }
                    if let Some(flags) = flags {
                        entity.flags = flags;
                    }
                    if let Some(health) = health {
                        entity.health = Some(health);
                    }
                }
                Ok(())
            }
            ClientboundPacket::EntityStatus { entity_id, status } => {
                if self.player.entity_id == Some(*entity_id) {
                    if *status == 3 {
                        self.player.health = 0.0;
                    }
                } else if let Some(entity) = self.entities.get_mut(entity_id) {
                    entity.last_status = Some(*status);
                    if *status == 3 {
                        entity.health = Some(0.0);
                    }
                }
                Ok(())
            }
            ClientboundPacket::EntityEffect {
                entity_id,
                effect_id,
                amplifier,
                duration,
                hide_particles,
            } => {
                let effect = ActiveEffect {
                    effect_id: *effect_id,
                    amplifier: *amplifier,
                    duration: *duration,
                    hide_particles: *hide_particles,
                };
                if self.player.entity_id == Some(*entity_id) {
                    Self::insert_effect(
                        &mut self.player.effects,
                        effect,
                        self.config.max_effects,
                    )?;
                } else if let Some(entity) = self.entities.get_mut(entity_id) {
                    Self::insert_effect(&mut entity.effects, effect, self.config.max_effects)?;
                }
                Ok(())
            }
            ClientboundPacket::RemoveEntityEffect {
                entity_id,
                effect_id,
            } => {
                if self.player.entity_id == Some(*entity_id) {
                    self.player.effects.remove(effect_id);
                } else if let Some(entity) = self.entities.get_mut(entity_id) {
                    entity.effects.remove(effect_id);
                }
                Ok(())
            }
            ClientboundPacket::UpdateHealth {
                health,
                food,
                saturation,
            } => {
                if !health.is_finite() || *health < 0.0 {
                    return Err(if health.is_finite() {
                        WorldError::InvalidValue {
                            field: "health",
                            value: i64::from(*health as i32),
                        }
                    } else {
                        WorldError::NonFinite { field: "health" }
                    });
                }
                if !(*food >= 0 && *food <= 20) {
                    return Err(WorldError::InvalidValue {
                        field: "food",
                        value: i64::from(*food),
                    });
                }
                if !saturation.is_finite() {
                    return Err(WorldError::NonFinite { field: "saturation" });
                }
                self.player.health = *health;
                self.player.food = *food;
                self.player.saturation = *saturation;
                Ok(())
            }
            ClientboundPacket::SetExperience {
                experience_bar,
                level,
                total_experience,
            } => {
                if !experience_bar.is_finite() {
                    return Err(WorldError::NonFinite {
                        field: "experience bar",
                    });
                }
                if *level < 0 {
                    return Err(WorldError::InvalidValue {
                        field: "experience level",
                        value: i64::from(*level),
                    });
                }
                if *total_experience < 0 {
                    return Err(WorldError::InvalidValue {
                        field: "total experience",
                        value: i64::from(*total_experience),
                    });
                }
                self.player.xp_bar = *experience_bar;
                self.player.xp_level = *level;
                self.player.xp_total = *total_experience;
                Ok(())
            }
            ClientboundPacket::TimeUpdate {
                total_world_time,
                world_time,
            } => {
                self.total_world_time = *total_world_time;
                self.world_time = *world_time;
                Ok(())
            }
            ClientboundPacket::ChunkData(chunk) => {
                let sky_light = self.player.dimension == 0;
                let legacy_len =
                    legacy_chunk_data_len(chunk.primary_bit_mask, chunk.ground_up, sky_light);
                let paletted = match self.config.section_format {
                    SectionFormat::Legacy => false,
                    SectionFormat::Palette => true,
                    SectionFormat::Auto => {
                        chunk.data.len() != legacy_len
                            && matches!(chunk.data.first(), Some(4..=8 | 13))
                    }
                };
                let decoded = if paletted {
                    vec![decode_paletted_column(
                        &chunk.data,
                        chunk.x,
                        chunk.z,
                        chunk.primary_bit_mask,
                        chunk.ground_up,
                        sky_light,
                        &self.config,
                    )?]
                } else {
                    let column = chunk.column(sky_light).map_err(WorldError::Chunk)?;
                    vec![DecodedColumn::from_legacy(&column)]
                };
                self.apply_decoded_columns(decoded)
            }
            ClientboundPacket::MapChunkBulk(bulk) => {
                let decoded = bulk
                    .columns
                    .iter()
                    .map(DecodedColumn::from_legacy)
                    .collect();
                self.apply_decoded_columns(decoded)
            }
            ClientboundPacket::BlockChange {
                position,
                block_state,
            } => {
                let state = block_state_u16(*block_state)?;
                if let Some(chunk) = self
                    .chunks
                    .get_mut(&(position.x.div_euclid(16), position.z.div_euclid(16)))
                {
                    if (0..256).contains(&position.y) {
                        let idx = u16::from(position.x.rem_euclid(16) as u8)
                            | (u16::from(position.z.rem_euclid(16) as u8) << 4)
                            | ((position.y as u16) << 8);
                        chunk.set_local_block(idx, state, self.config.max_blocks_per_chunk);
                    }
                }
                Ok(())
            }
            ClientboundPacket::MultiBlockChange {
                chunk_x,
                chunk_z,
                records,
            } => {
                // Validate every record before touching the chunk.
                let mut updates = Vec::with_capacity(records.len());
                for record in records {
                    let state = block_state_u16(record.block_state)?;
                    let local_x = (record.horizontal_pos >> 4) & 0x0F;
                    let local_z = record.horizontal_pos & 0x0F;
                    let block_x =
                        i64::from(*chunk_x) * 16 + i64::from(local_x);
                    let block_z =
                        i64::from(*chunk_z) * 16 + i64::from(local_z);
                    if i32::try_from(block_x).is_err() {
                        return Err(WorldError::CoordinateOutOfRange { field: "block x" });
                    }
                    if i32::try_from(block_z).is_err() {
                        return Err(WorldError::CoordinateOutOfRange { field: "block z" });
                    }
                    let idx = u16::from(local_x as u8)
                        | (u16::from(local_z as u8) << 4)
                        | (u16::from(record.y) << 8);
                    updates.push((idx, state));
                }
                if let Some(chunk) = self.chunks.get_mut(&(*chunk_x, *chunk_z)) {
                    for (idx, state) in updates {
                        chunk.set_local_block(idx, state, self.config.max_blocks_per_chunk);
                    }
                }
                Ok(())
            }
            ClientboundPacket::ScoreboardObjective {
                name,
                display_name,
                action,
                render_type,
            } => {
                let mut next = self.scoreboard.clone();
                next.apply_objective(
                    name,
                    display_name,
                    *action,
                    render_type,
                    self.config.max_objectives,
                )?;
                self.scoreboard = next;
                Ok(())
            }
            ClientboundPacket::UpdateScore {
                player_name,
                action,
                objective_name,
                value,
            } => {
                let mut next = self.scoreboard.clone();
                next.apply_score(
                    player_name,
                    *action,
                    objective_name,
                    *value,
                    self.config.max_scoreboard_entries,
                )?;
                self.scoreboard = next;
                Ok(())
            }
            ClientboundPacket::DisplayScoreboard {
                position,
                objective_name,
            } => {
                let mut next = self.scoreboard.clone();
                next.apply_display(*position, objective_name)?;
                self.scoreboard = next;
                Ok(())
            }
            ClientboundPacket::Teams {
                name,
                mode,
                display_name,
                prefix,
                suffix,
                friendly_fire,
                name_tag_visibility,
                color,
                players,
            } => {
                let mut next = self.scoreboard.clone();
                next.apply_team(
                    name,
                    *mode,
                    display_name,
                    prefix,
                    suffix,
                    *friendly_fire,
                    name_tag_visibility,
                    *color,
                    players,
                    self.config.max_teams,
                    self.config.max_team_members,
                )?;
                self.scoreboard = next;
                Ok(())
            }
            ClientboundPacket::PlayerListItem { action, entries } => {
                match *action {
                    0 => {
                        let mut new_uuids = 0usize;
                        for entry in entries {
                            if let Some(name) = &entry.name {
                                if name.is_empty() {
                                    continue;
                                }
                                if !self.player_names.contains_key(&entry.uuid) {
                                    new_uuids += 1;
                                }
                            }
                        }
                        if self.player_names.len() + new_uuids > self.config.max_entities {
                            return Err(WorldError::EntityCap {
                                max: self.config.max_entities,
                            });
                        }
                        for entry in entries {
                            if let Some(name) = &entry.name {
                                if name.is_empty() {
                                    continue;
                                }
                                self.player_names.insert(entry.uuid, name.clone());
                                for entity in self.entities.values_mut() {
                                    if let EntityKind::Player { uuid, name: entity_name, .. } =
                                        &mut entity.kind
                                    {
                                        if *uuid == entry.uuid {
                                            *entity_name = Some(name.clone());
                                        }
                                    }
                                }
                            }
                        }
                        Ok(())
                    }
                    4 => {
                        for entry in entries {
                            self.player_names.remove(&entry.uuid);
                        }
                        Ok(())
                    }
                    _ => Ok(()),
                }
            }
            // WindowItems, chat, inventory, sounds, particles, effects on the
            // world and every other packet do not change tracked state.
            _ => Ok(()),
        }
    }

    fn insert_effect(
        effects: &mut BTreeMap<i8, ActiveEffect>,
        effect: ActiveEffect,
        max: usize,
    ) -> Result<(), WorldError> {
        if !effects.contains_key(&effect.effect_id) && effects.len() >= max {
            return Err(WorldError::EffectCap { max });
        }
        effects.insert(effect.effect_id, effect);
        Ok(())
    }

    fn insert_entity(&mut self, entity: Entity) -> Result<(), WorldError> {
        if !self.entities.contains_key(&entity.id) && self.entities.len() >= self.config.max_entities {
            return Err(WorldError::EntityCap {
                max: self.config.max_entities,
            });
        }
        self.entities.insert(entity.id, entity);
        Ok(())
    }

    fn apply_decoded_columns(&mut self, columns: Vec<DecodedColumn>) -> Result<(), WorldError> {
        // Cap check first: count distinct keys not already loaded.
        let mut fresh: BTreeSet<(i32, i32)> = BTreeSet::new();
        for column in &columns {
            let key = (column.x, column.z);
            if !self.chunks.contains_key(&key) {
                fresh.insert(key);
                if self.chunks.len() + fresh.len() > self.config.max_chunks {
                    return Err(WorldError::ChunkCap {
                        max: self.config.max_chunks,
                    });
                }
            }
        }
        // Build everything before inserting so a column never half-lands.
        let mut pending = Vec::with_capacity(columns.len());
        let mut stored_after = self
            .chunks
            .values()
            .map(ChunkState::stored_blocks)
            .sum::<usize>();
        for column in columns {
            let key = (column.x, column.z);
            let existing = self.chunks.get(&key);
            if let Some(old) = existing {
                stored_after = stored_after.saturating_sub(old.stored_blocks());
            }
            let state = ChunkState::from_decoded(column, existing, &self.config)?;
            stored_after = stored_after.saturating_add(state.stored_blocks());
            pending.push((key, state));
        }
        if stored_after > self.config.max_stored_blocks {
            return Err(WorldError::StoredBlockCap {
                max: self.config.max_stored_blocks,
            });
        }
        for (key, state) in pending {
            self.chunks.insert(key, state);
        }
        Ok(())
    }

    // -- Query API ----------------------------------------------------------

    /// Entity by protocol id.
    pub fn entity_by_id(&self, id: i32) -> Option<&Entity> {
        self.entities.get(&id)
    }

    /// Number of loaded chunks.
    pub fn loaded_chunks(&self) -> usize {
        self.chunks.len()
    }

    /// The chunk column currently holding the local player.
    pub fn player_chunk(&self) -> (i32, i32) {
        let x = self.player.position[0].floor() as i64;
        let z = self.player.position[2].floor() as i64;
        // 1.8 protocol positions fit in 26-bit signed; clamp defensively if not.
        let cx = (x.div_euclid(16)).clamp(i64::from(i32::MIN), i64::from(i32::MAX));
        let cz = (z.div_euclid(16)).clamp(i64::from(i32::MIN), i64::from(i32::MAX));
        (cx as i32, cz as i32)
    }

    /// Entities whose centre is within `radius` blocks of `center`, ordered
    /// by entity id. Non-finite input or a negative radius yields no matches.
    pub fn entities_in_range(&self, center: [f64; 3], radius: f64) -> Vec<&Entity> {
        if !radius.is_finite() || radius < 0.0 || !center.iter().all(|v| v.is_finite()) {
            return Vec::new();
        }
        let limit = radius * radius;
        self.entities
            .values()
            .filter(|entity| {
                let dx = entity.position[0] - center[0];
                let dy = entity.position[1] - center[1];
                let dz = entity.position[2] - center[2];
                dx * dx + dy * dy + dz * dz <= limit
            })
            .collect()
    }

    /// Block state at world coordinates. `None` when the chunk is not loaded,
    /// `y` is outside 0..=255, or the chunk's sparse storage was truncated and
    /// does not know the block; `Some(0)` means air.
    pub fn block_at(&self, x: i32, y: i32, z: i32) -> Option<u16> {
        if !(0..256).contains(&y) {
            return None;
        }
        let chunk = self
            .chunks
            .get(&(x.div_euclid(16), z.div_euclid(16)))?;
        chunk.block_at_local(
            x.rem_euclid(16) as u8,
            y as u8,
            z.rem_euclid(16) as u8,
        )
    }

    /// Block light nibble at world coordinates, when the column supplied one.
    pub fn block_light_at(&self, x: i32, y: i32, z: i32) -> Option<u8> {
        if !(0..256).contains(&y) {
            return None;
        }
        let chunk = self
            .chunks
            .get(&(x.div_euclid(16), z.div_euclid(16)))?;
        chunk.block_light_at(
            x.rem_euclid(16) as u8,
            y as u8,
            z.rem_euclid(16) as u8,
        )
    }

    /// Sky light nibble at world coordinates, when the column supplied one.
    pub fn sky_light_at(&self, x: i32, y: i32, z: i32) -> Option<u8> {
        if !(0..256).contains(&y) {
            return None;
        }
        let chunk = self
            .chunks
            .get(&(x.div_euclid(16), z.div_euclid(16)))?;
        chunk.sky_light_at(
            x.rem_euclid(16) as u8,
            y as u8,
            z.rem_euclid(16) as u8,
        )
    }

    /// Nearest entity of a class to the local player, ties broken by lowest id.
    pub fn nearest_entity(&self, class: EntityClass) -> Option<&Entity> {
        self.nearest_entity_from(class, self.player.position)
    }

    /// Nearest entity of a class to an explicit origin.
    pub fn nearest_entity_from(&self, class: EntityClass, origin: [f64; 3]) -> Option<&Entity> {
        if !origin.iter().all(|v| v.is_finite()) {
            return None;
        }
        let mut best: Option<(f64, &Entity)> = None;
        for entity in self.entities.values() {
            if class != EntityClass::Any && entity.kind.class() != class {
                continue;
            }
            let dx = entity.position[0] - origin[0];
            let dy = entity.position[1] - origin[1];
            let dz = entity.position[2] - origin[2];
            let distance = dx * dx + dy * dy + dz * dz;
            if best.is_none_or(|(best_distance, _)| distance < best_distance) {
                best = Some((distance, entity));
            }
        }
        best.map(|(_, entity)| entity)
    }

    /// Resolve a player UUID to its username (player list first, then a
    /// spawned player entity).
    pub fn player_name_for_uuid(&self, uuid: &[u8; 16]) -> Option<&str> {
        if let Some(name) = self.player_names.get(uuid) {
            return Some(name.as_str());
        }
        self.entities.values().find_map(|entity| match &entity.kind {
            EntityKind::Player {
                uuid: entity_uuid,
                name: Some(name),
                ..
            } if entity_uuid == uuid => Some(name.as_str()),
            _ => None,
        })
    }

    /// The team the player with this UUID belongs to.
    pub fn team_of(&self, uuid: &[u8; 16]) -> Option<&Team> {
        let name = self.player_name_for_uuid(uuid)?;
        self.team_of_player(name)
    }

    /// The team a username belongs to.
    pub fn team_of_player(&self, player_name: &str) -> Option<&Team> {
        let team_name = self.scoreboard.player_team.get(player_name)?;
        self.scoreboard.teams.get(team_name)
    }

    /// Score of `entry` on `objective`, if both exist.
    pub fn score_of(&self, objective: &str, entry: &str) -> Option<i32> {
        self.scoreboard
            .objectives
            .get(objective)?
            .scores
            .get(entry)
            .copied()
    }

    /// The objective shown in the given display slot (0 list, 1 sidebar,
    /// 2 below name), if any exists.
    pub fn display_objective(&self, slot: u8) -> Option<&Objective> {
        let name = self.scoreboard.display_slots.get(&slot)?;
        self.scoreboard.objectives.get(name)
    }

    /// One-line debugging summary of the tracked state.
    pub fn summary(&self) -> String {
        let (players, mobs, objects, others) = self.entities.values().fold(
            (0usize, 0usize, 0usize, 0usize),
            |(p, m, o, x), entity| match entity.kind {
                EntityKind::Player { .. } => (p + 1, m, o, x),
                EntityKind::Mob { .. } => (p, m + 1, o, x),
                EntityKind::Object { .. } => (p, m, o + 1, x),
                _ => (p, m, o, x + 1),
            },
        );
        let total_scores: usize = self
            .scoreboard
            .objectives
            .values()
            .map(|objective| objective.scores.len())
            .sum();
        format!(
            "dim={} gm={} pos=({:.2},{:.2},{:.2}) yaw={:.1} pitch={:.1} hp={:.1} food={} xp={}lvl/{:.1}bar | entities={}/{}(p{} m{} o{} x{}) chunks={}/{} ticks={} world_time={} packets={} | objectives={}/{} scores={}/{} teams={}/{} display={:?}",
            self.player.dimension,
            self.player.gamemode,
            self.player.position[0],
            self.player.position[1],
            self.player.position[2],
            self.player.yaw,
            self.player.pitch,
            self.player.health,
            self.player.food,
            self.player.xp_level,
            self.player.xp_bar,
            self.entities.len(),
            self.config.max_entities,
            players,
            mobs,
            objects,
            others,
            self.chunks.len(),
            self.config.max_chunks,
            self.keep_alive_ticks,
            self.world_time,
            self.received_packets,
            self.scoreboard.objectives.len(),
            self.config.max_objectives,
            total_scores,
            self.config.max_scoreboard_entries,
            self.scoreboard.teams.len(),
            self.config.max_teams,
            self.scoreboard.display_slots,
        )
    }
}

/// Convenience: world position helper for a `BlockPos`.
pub fn block_pos_center(position: BlockPos) -> [f64; 3] {
    [
        f64::from(position.x) + 0.5,
        f64::from(position.y),
        f64::from(position.z) + 0.5,
    ]
}
