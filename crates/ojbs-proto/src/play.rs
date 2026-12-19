//! Typed 1.8.9 play-phase packets, both directions.
//!
//! [`ClientboundPacket`] and [`ServerboundPacket`] are the decoded form; each
//! knows its wire id (validated against [`crate::registry`] by the tests),
//! encodes to a payload, and decodes from one. Ids this module does not model
//! come back as `Unknown { id, payload }` so a connection can keep running.
//!
//! Every length is bounded before it is used: strings by their 1.8 cap, plugin
//! payloads by the frame cap (serverbound also by its `short` length), entity
//! metadata by an entry cap, chunk sections by the 16-bit mask, and the bulk
//! chunk inflate by [`MAX_PACKET_SIZE`]. Hostile input fails with
//! [`PlayError`], never a panic or a hang.

use std::fmt;
use std::io::{Read, Write};

use flate2::read::ZlibDecoder;
use flate2::write::ZlibEncoder;
use flate2::Compression;

use crate::frame::{FrameCodec, FrameError, MAX_PACKET_SIZE};
use crate::packet::MAX_STRING_CHARS;
use crate::varint::{BlockPos, Cursor, CursorError, Slot, Writer};

/// Vanilla's cap on a plugin channel name in 1.8 (`readStringFromBuffer(20)`).
pub const MAX_CHANNEL_CHARS: usize = 20;
/// Vanilla's cap on a serverbound chat message.
pub const MAX_CHAT_CHARS: usize = 100;
/// A serverbound plugin message payload is prefixed with a signed `short`.
pub const MAX_SERVERBOUND_PLUGIN_DATA: usize = i16::MAX as usize;
/// Cap on entity metadata entries (vanilla's DataWatcher holds 32).
pub const MAX_METADATA_ENTRIES: usize = 128;
/// Cap on the entity count of one Destroy Entities packet.
pub const MAX_DESTROYED_ENTITIES: usize = 4096;
/// Blocks in one 16x16x16 chunk section.
pub const CHUNK_SECTION_BLOCKS: usize = 4096;
/// Vanilla's cap on a painting title (`readStringFromBuffer(13)`).
pub const MAX_PAINTING_TITLE_CHARS: usize = 13;
/// Vanilla's cap on a resource pack hash (`readStringFromBuffer(40)`).
pub const MAX_RESOURCE_HASH_CHARS: usize = 40;
/// Vanilla's cap on the client locale (`readStringFromBuffer(7)`).
pub const MAX_LOCALE_CHARS: usize = 7;
/// House cap on the particle count of one Particle packet. A larger count is
/// refused before anything is reserved for it.
pub const MAX_PARTICLES: usize = 16384;
/// The face byte of a Player Block Placement that means "use item" in air: the
/// wire carries `255`, which reads back as `-1`.
pub const USE_ITEM_FACE: i8 = -1;

/// Failure while encoding or decoding a play packet.
#[derive(Debug, Clone, PartialEq)]
pub enum PlayError {
    Cursor(CursorError),
    Frame(FrameError),
    /// A string field exceeded its wire cap.
    StringTooLong { field: &'static str, len: usize, max: usize },
    /// A counted collection exceeded a cap or the bytes that could hold it.
    CountTooLarge { field: &'static str, count: usize, max: usize },
    /// Chat position byte outside 0..=2.
    InvalidChatPosition(u8),
    /// Entity metadata type outside 0..=7.
    InvalidMetadataType(u8),
    /// Entity metadata index outside 0..=31.
    MetadataIndex(u8),
    /// Inflated chunk data exceeded [`MAX_PACKET_SIZE`].
    DecompressedTooLarge { len: usize, max: usize },
    /// The zlib stream was malformed.
    Zlib(String),
    /// A coordinate to encode was NaN or infinite.
    NonFiniteCoordinate(f64),
    /// A coordinate to encode did not fit the 1/32 fixed-point range.
    CoordinateOutOfRange(f64),
    /// A section list did not line up with the packet's bit mask.
    SectionMaskMismatch { mask: u16, sections: usize },
    /// A section carried sky light when the packet's context says it does not (or the reverse).
    SkyLightMismatch { expected: bool },
    /// A fixed-size section array had the wrong length.
    SectionFieldLength { field: &'static str, len: usize, expected: usize },
    /// Map Chunk Bulk data ended before a column's 256 biome bytes.
    MissingBiomes,
    /// A non-ground-up column carried biome bytes, which would be dropped on the wire.
    UnexpectedBiomes,
    /// A Spawn Object carried velocity with non-positive object data, which the wire omits.
    UnexpectedVelocity,
    /// A Combat Event id outside 0..=2.
    InvalidCombatEvent(i32),
    /// A World Border action outside 0..=5.
    InvalidWorldBorderAction(i32),
    /// A Title action outside 0..=4.
    InvalidTitleAction(i32),
    /// A Use Entity action outside 0..=2.
    InvalidUseEntityAction(i32),
    /// A Particle's per-particle data did not carry exactly one VarInt per particle.
    ParticleDataLength { count: usize, len: usize },
    /// A Particle carried per-particle data for a particle id that takes none.
    UnexpectedParticleData,
}

impl fmt::Display for PlayError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Cursor(err) => write!(f, "{err}"),
            Self::Frame(err) => write!(f, "{err}"),
            Self::StringTooLong { field, len, max } => {
                write!(f, "field {field} is {len} chars, cap is {max}")
            }
            Self::CountTooLarge { field, count, max } => {
                write!(f, "{field} count {count} exceeds {max}")
            }
            Self::InvalidChatPosition(value) => write!(f, "invalid chat position {value}"),
            Self::InvalidMetadataType(value) => write!(f, "invalid entity metadata type {value}"),
            Self::MetadataIndex(index) => write!(f, "entity metadata index {index} out of range"),
            Self::DecompressedTooLarge { len, max } => {
                write!(f, "inflated chunk data of {len} bytes exceeds the {max} byte cap")
            }
            Self::Zlib(message) => write!(f, "zlib error: {message}"),
            Self::NonFiniteCoordinate(value) => write!(f, "coordinate {value} is not finite"),
            Self::CoordinateOutOfRange(value) => {
                write!(f, "coordinate {value} does not fit 1/32 fixed point")
            }
            Self::SectionMaskMismatch { mask, sections } => {
                write!(f, "bit mask {mask:#06x} does not match {sections} sections")
            }
            Self::SkyLightMismatch { expected } => {
                write!(f, "section sky light does not match the expected {expected}")
            }
            Self::SectionFieldLength { field, len, expected } => {
                write!(f, "section field {field} is {len} bytes, expected {expected}")
            }
            Self::MissingBiomes => write!(f, "map chunk bulk column is missing its 256 biome bytes"),
            Self::UnexpectedBiomes => {
                write!(f, "a non-ground-up chunk column carries biome bytes")
            }
            Self::UnexpectedVelocity => {
                write!(f, "spawn object velocity requires positive object data")
            }
            Self::InvalidCombatEvent(event) => write!(f, "invalid combat event {event}"),
            Self::InvalidWorldBorderAction(action) => {
                write!(f, "invalid world border action {action}")
            }
            Self::InvalidTitleAction(action) => write!(f, "invalid title action {action}"),
            Self::InvalidUseEntityAction(action) => {
                write!(f, "invalid use entity action {action}")
            }
            Self::ParticleDataLength { count, len } => {
                write!(f, "particle count {count} carries {len} data values")
            }
            Self::UnexpectedParticleData => {
                write!(f, "particle id takes no per-particle data")
            }
        }
    }
}

impl std::error::Error for PlayError {}

impl From<CursorError> for PlayError {
    fn from(err: CursorError) -> Self {
        Self::Cursor(err)
    }
}

impl From<FrameError> for PlayError {
    fn from(err: FrameError) -> Self {
        Self::Frame(err)
    }
}

fn check_string(field: &'static str, value: &str, max: usize) -> Result<(), PlayError> {
    let len = value.chars().count();
    if len > max {
        return Err(PlayError::StringTooLong { field, len, max });
    }
    Ok(())
}

/// Pre-size a collection from a wire count only as far as the unread payload
/// could possibly hold entries, `min_entry` being the smallest encoded size of
/// one entry. A hostile count then reserves nothing instead of asking the
/// allocator for gigabytes before the first field is read; the read loop still
/// fails closed on truncation.
fn counted_capacity(c: &Cursor<'_>, count: i32, min_entry: usize) -> usize {
    let count = usize::try_from(count).unwrap_or(0);
    count.min(c.remaining() / min_entry.max(1))
}

// ---------------------------------------------------------------------------
// Shared field codecs
// ---------------------------------------------------------------------------

/// A 1.8 position on the entity wire: fixed point, 1/32 of a block.
fn read_fixed(c: &mut Cursor<'_>) -> Result<f64, CursorError> {
    Ok(f64::from(c.read_int()?) / 32.0)
}

fn write_fixed(w: &mut Writer, value: f64) -> Result<(), PlayError> {
    if !value.is_finite() {
        return Err(PlayError::NonFiniteCoordinate(value));
    }
    let scaled = (value * 32.0).floor();
    if scaled < f64::from(i32::MIN) || scaled > f64::from(i32::MAX) {
        return Err(PlayError::CoordinateOutOfRange(value));
    }
    w.write_int(scaled as i32);
    Ok(())
}

fn read_fixed_vec3(c: &mut Cursor<'_>) -> Result<[f64; 3], CursorError> {
    Ok([read_fixed(c)?, read_fixed(c)?, read_fixed(c)?])
}

fn write_fixed_vec3(w: &mut Writer, value: [f64; 3]) -> Result<(), PlayError> {
    write_fixed(w, value[0])?;
    write_fixed(w, value[1])?;
    write_fixed(w, value[2])
}

/// One entry of the 1.8 DataWatcher stream.
#[derive(Debug, Clone, PartialEq)]
pub struct MetadataEntry {
    /// 0..=31, the `index` half of the header byte.
    pub index: u8,
    pub value: MetadataValue,
}

/// The 1.8 DataWatcher value types.
#[derive(Debug, Clone, PartialEq)]
pub enum MetadataValue {
    Byte(i8),
    Short(i16),
    Int(i32),
    Float(f32),
    String(String),
    Slot(Option<Slot>),
    Vector3i { x: i32, y: i32, z: i32 },
    Rotation { x: f32, y: f32, z: f32 },
}

fn read_metadata(c: &mut Cursor<'_>) -> Result<Vec<MetadataEntry>, PlayError> {
    let mut entries = Vec::new();
    loop {
        let header = c.read_u8()?;
        if header == 0x7f {
            return Ok(entries);
        }
        if entries.len() >= MAX_METADATA_ENTRIES {
            return Err(PlayError::CountTooLarge {
                field: "entity metadata entries",
                count: entries.len() + 1,
                max: MAX_METADATA_ENTRIES,
            });
        }
        let index = header >> 5;
        let value = match header & 0x07 {
            0 => MetadataValue::Byte(c.read_u8()? as i8),
            1 => MetadataValue::Short(c.read_short()?),
            2 => MetadataValue::Int(c.read_int()?),
            3 => MetadataValue::Float(c.read_float()?),
            4 => MetadataValue::String(c.read_string(MAX_STRING_CHARS)?),
            5 => MetadataValue::Slot(c.read_slot()?),
            6 => MetadataValue::Vector3i {
                x: c.read_int()?,
                y: c.read_int()?,
                z: c.read_int()?,
            },
            7 => MetadataValue::Rotation {
                x: c.read_float()?,
                y: c.read_float()?,
                z: c.read_float()?,
            },
            other => return Err(PlayError::InvalidMetadataType(other)),
        };
        entries.push(MetadataEntry { index, value });
    }
}

fn write_metadata(w: &mut Writer, entries: &[MetadataEntry]) -> Result<(), PlayError> {
    if entries.len() > MAX_METADATA_ENTRIES {
        return Err(PlayError::CountTooLarge {
            field: "entity metadata entries",
            count: entries.len(),
            max: MAX_METADATA_ENTRIES,
        });
    }
    for entry in entries {
        if entry.index >= 32 {
            return Err(PlayError::MetadataIndex(entry.index));
        }
        let type_id = match &entry.value {
            MetadataValue::Byte(_) => 0,
            MetadataValue::Short(_) => 1,
            MetadataValue::Int(_) => 2,
            MetadataValue::Float(_) => 3,
            MetadataValue::String(_) => 4,
            MetadataValue::Slot(_) => 5,
            MetadataValue::Vector3i { .. } => 6,
            MetadataValue::Rotation { .. } => 7,
        };
        w.write_u8((entry.index << 5) | type_id);
        match &entry.value {
            MetadataValue::Byte(value) => w.write_u8(*value as u8),
            MetadataValue::Short(value) => w.write_short(*value),
            MetadataValue::Int(value) => w.write_int(*value),
            MetadataValue::Float(value) => w.write_float(*value),
            MetadataValue::String(value) => {
                check_string("metadata string", value, MAX_STRING_CHARS)?;
                w.write_string(value);
            }
            MetadataValue::Slot(slot) => w.write_slot(slot.as_ref()),
            MetadataValue::Vector3i { x, y, z } => {
                w.write_int(*x);
                w.write_int(*y);
                w.write_int(*z);
            }
            MetadataValue::Rotation { x, y, z } => {
                w.write_float(*x);
                w.write_float(*y);
                w.write_float(*z);
            }
        }
    }
    w.write_u8(0x7f);
    Ok(())
}

// ---------------------------------------------------------------------------
// Chunk data
// ---------------------------------------------------------------------------

/// One 16x16x16 section of 1.8 chunk data. Block ids are decoded from their
/// little-endian shorts; metadata and light stay as the packed nibble arrays the
/// wire uses (2048 bytes each).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChunkSection {
    pub blocks: Vec<u16>,
    pub metadata: Vec<u8>,
    pub block_light: Vec<u8>,
    pub sky_light: Option<Vec<u8>>,
}

/// One chunk column: header fields, the sections named by the bit mask, and the
/// optional 256 biome bytes (present when the column is ground-up).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChunkColumn {
    pub x: i32,
    pub z: i32,
    pub primary_bit_mask: u16,
    pub ground_up: bool,
    /// `(section_y, section)` in ascending `section_y`; exactly the set bits of `primary_bit_mask`.
    pub sections: Vec<(u8, ChunkSection)>,
    pub biomes: Option<[u8; 256]>,
}

fn read_sections(
    c: &mut Cursor<'_>,
    mask: u16,
    sky_light: bool,
) -> Result<Vec<(u8, ChunkSection)>, PlayError> {
    let mut sections = Vec::with_capacity(mask.count_ones() as usize);
    for index in 0..16u8 {
        if mask & (1 << index) == 0 {
            continue;
        }
        let block_bytes = c.read_bytes(CHUNK_SECTION_BLOCKS * 2)?;
        let blocks = block_bytes
            .chunks_exact(2)
            .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
            .collect();
        let metadata = c.read_bytes(2048)?.to_vec();
        let block_light = c.read_bytes(2048)?.to_vec();
        let sky_light = if sky_light {
            Some(c.read_bytes(2048)?.to_vec())
        } else {
            None
        };
        sections.push((
            index,
            ChunkSection {
                blocks,
                metadata,
                block_light,
                sky_light,
            },
        ));
    }
    Ok(sections)
}

fn write_sections(
    w: &mut Writer,
    mask: u16,
    sections: &[(u8, ChunkSection)],
    sky_light: bool,
) -> Result<(), PlayError> {
    if sections.len() != mask.count_ones() as usize {
        return Err(PlayError::SectionMaskMismatch {
            mask,
            sections: sections.len(),
        });
    }
    let mut iter = sections.iter();
    for index in 0..16u8 {
        if mask & (1 << index) == 0 {
            continue;
        }
        let (section_y, section) = iter.next().expect("length checked above");
        if *section_y != index {
            return Err(PlayError::SectionMaskMismatch {
                mask,
                sections: sections.len(),
            });
        }
        if section.blocks.len() != CHUNK_SECTION_BLOCKS {
            return Err(PlayError::SectionFieldLength {
                field: "blocks",
                len: section.blocks.len(),
                expected: CHUNK_SECTION_BLOCKS,
            });
        }
        for field in [
            ("metadata", section.metadata.len(), 2048),
            ("block_light", section.block_light.len(), 2048),
        ] {
            if field.1 != field.2 {
                return Err(PlayError::SectionFieldLength {
                    field: field.0,
                    len: field.1,
                    expected: field.2,
                });
            }
        }
        if section.sky_light.is_some() != sky_light {
            return Err(PlayError::SkyLightMismatch { expected: sky_light });
        }
        if let Some(sky) = &section.sky_light {
            if sky.len() != 2048 {
                return Err(PlayError::SectionFieldLength {
                    field: "sky_light",
                    len: sky.len(),
                    expected: 2048,
                });
            }
        }
        for block in &section.blocks {
            // Chunk block arrays are little-endian shorts, unlike the rest of the protocol.
            w.write_bytes(&block.to_le_bytes());
        }
        w.write_bytes(&section.metadata);
        w.write_bytes(&section.block_light);
        if let Some(sky) = &section.sky_light {
            w.write_bytes(sky);
        }
    }
    Ok(())
}

fn read_biomes(c: &mut Cursor<'_>) -> Result<[u8; 256], CursorError> {
    let bytes = c.read_bytes(256)?;
    let mut biomes = [0u8; 256];
    biomes.copy_from_slice(bytes);
    Ok(biomes)
}

fn read_column(
    c: &mut Cursor<'_>,
    x: i32,
    z: i32,
    mask: u16,
    ground_up: bool,
    sky_light: bool,
) -> Result<ChunkColumn, PlayError> {
    let sections = read_sections(c, mask, sky_light)?;
    let biomes = if ground_up { Some(read_biomes(c)?) } else { None };
    Ok(ChunkColumn {
        x,
        z,
        primary_bit_mask: mask,
        ground_up,
        sections,
        biomes,
    })
}

fn write_column(
    w: &mut Writer,
    column: &ChunkColumn,
    sky_light: bool,
) -> Result<(), PlayError> {
    write_sections(w, column.primary_bit_mask, &column.sections, sky_light)?;
    if column.ground_up {
        let biomes = column.biomes.as_ref().ok_or(PlayError::MissingBiomes)?;
        w.write_bytes(biomes);
    } else if column.biomes.is_some() {
        return Err(PlayError::UnexpectedBiomes);
    }
    Ok(())
}

/// The envelope of Chunk Data (`0x21`): header fields plus the section byte
/// array. Whether sections carry sky light depends on the dimension, which the
/// packet does not say, so parsing is a separate step: [`ChunkData::column`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChunkData {
    pub x: i32,
    pub z: i32,
    pub ground_up: bool,
    pub primary_bit_mask: u16,
    pub data: Vec<u8>,
}

impl ChunkData {
    /// Parse the section array. `sky_light` is true in the overworld, false in
    /// the nether and the end (callers know the dimension from Join Game /
    /// Respawn). Trailing bytes in `data` are ignored, as vanilla does.
    pub fn column(&self, sky_light: bool) -> Result<ChunkColumn, PlayError> {
        let mut c = Cursor::new(&self.data);
        read_column(
            &mut c,
            self.x,
            self.z,
            self.primary_bit_mask,
            self.ground_up,
            sky_light,
        )
    }

    /// Build the envelope from a parsed column. `sky_light` must match the
    /// sections' `sky_light` fields.
    pub fn from_column(column: &ChunkColumn, sky_light: bool) -> Result<Self, PlayError> {
        let mut w = Writer::new();
        write_column(&mut w, column, sky_light)?;
        Ok(Self {
            x: column.x,
            z: column.z,
            ground_up: column.ground_up,
            primary_bit_mask: column.primary_bit_mask,
            data: w.into_inner(),
        })
    }
}

/// Map Chunk Bulk (`0x26`): one zlib stream holding several ground-up columns.
/// The packet carries the sky-light flag itself, so it decodes fully without
/// knowing the dimension.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MapChunkBulk {
    pub sky_light_sent: bool,
    pub columns: Vec<ChunkColumn>,
}

fn inflate(data: &[u8]) -> Result<Vec<u8>, PlayError> {
    let mut out = Vec::new();
    ZlibDecoder::new(data)
        .take((MAX_PACKET_SIZE as u64) + 1)
        .read_to_end(&mut out)
        .map_err(|err| PlayError::Zlib(err.to_string()))?;
    if out.len() > MAX_PACKET_SIZE {
        return Err(PlayError::DecompressedTooLarge {
            len: out.len(),
            max: MAX_PACKET_SIZE,
        });
    }
    Ok(out)
}

fn deflate(data: &[u8]) -> Result<Vec<u8>, PlayError> {
    let mut encoder = ZlibEncoder::new(Vec::new(), Compression::default());
    encoder
        .write_all(data)
        .map_err(|err| PlayError::Zlib(err.to_string()))?;
    encoder.finish().map_err(|err| PlayError::Zlib(err.to_string()))
}

// ---------------------------------------------------------------------------
// Packet bodies
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JoinGame {
    pub entity_id: i32,
    pub gamemode: u8,
    pub dimension: i8,
    pub difficulty: u8,
    pub max_players: u8,
    pub level_type: String,
    pub reduced_debug_info: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Respawn {
    pub dimension: i32,
    pub difficulty: u8,
    pub gamemode: u8,
    pub level_type: String,
}

/// Where a clientbound chat line is shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChatPosition {
    Chat,
    System,
    ActionBar,
}

impl TryFrom<u8> for ChatPosition {
    type Error = PlayError;

    fn try_from(value: u8) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(Self::Chat),
            1 => Ok(Self::System),
            2 => Ok(Self::ActionBar),
            other => Err(PlayError::InvalidChatPosition(other)),
        }
    }
}

impl From<ChatPosition> for u8 {
    fn from(value: ChatPosition) -> Self {
        match value {
            ChatPosition::Chat => 0,
            ChatPosition::System => 1,
            ChatPosition::ActionBar => 2,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpawnPlayer {
    pub entity_id: i32,
    pub uuid: [u8; 16],
    pub position: [f64; 3],
    pub yaw: i8,
    pub pitch: i8,
    pub current_item: i16,
    pub metadata: Vec<MetadataEntry>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpawnObject {
    pub entity_id: i32,
    pub kind: i8,
    pub position: [f64; 3],
    pub pitch: i8,
    pub yaw: i8,
    /// Object-specific data; velocity is only on the wire when this is positive.
    pub object_data: i32,
    pub velocity: [i16; 3],
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpawnMob {
    pub entity_id: i32,
    pub kind: u8,
    pub position: [f64; 3],
    pub yaw: i8,
    pub pitch: i8,
    pub head_pitch: i8,
    pub velocity: [i16; 3],
    pub metadata: Vec<MetadataEntry>,
}

// ---------------------------------------------------------------------------
// New packet field structs
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MultiBlockChangeRecord {
    pub horizontal_pos: u8,
    pub y: u8,
    pub block_state: i32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MapIcon {
    pub icon_type: u8,
    pub x: i8,
    pub z: i8,
    pub rotation: u8,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PropertyModifier {
    pub uuid: [u8; 16],
    pub amount: f64,
    pub operation: u8,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EntityProperty {
    pub key: String,
    pub value: f64,
    pub modifiers: Vec<PropertyModifier>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PlayerListItemEntry {
    pub uuid: [u8; 16],
    pub name: Option<String>,
    pub properties: Vec<(String, String, Option<String>)>,
    pub gamemode: i32,
    pub ping: i32,
    pub display_name: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExplosionRecord {
    pub x: i8,
    pub y: i8,
    pub z: i8,
}

/// Spawn Painting (`0x10`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpawnPainting {
    pub entity_id: i32,
    pub title: String,
    pub position: BlockPos,
    /// 0 south, 1 west, 2 north, 3 east.
    pub direction: u8,
}

/// Whether a Particle id carries one VarInt of data per particle on the wire.
/// 36 = item crack, 37 = block crack, 38 = block dust; every other id carries none.
pub fn particle_takes_data(particle_id: i32) -> bool {
    matches!(particle_id, 36 | 37 | 38)
}

/// Particle (`0x2A`). `data` is one VarInt per particle for ids 36, 37 and 38
/// (exactly `count` entries) and empty for every other id.
#[derive(Debug, Clone, PartialEq)]
pub struct Particle {
    pub particle_id: i32,
    pub long_distance: bool,
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub offset: [f32; 3],
    pub speed: f32,
    pub count: i32,
    pub data: Vec<i32>,
}

/// Combat Event (`0x42`). The variant selects which trailing fields are on the wire.
#[derive(Debug, Clone, PartialEq)]
pub enum CombatEvent {
    /// Event 0: an entity entered combat; no trailing fields.
    EnterCombat,
    /// Event 1: combat ended after `duration` ticks.
    EndCombat { duration: i32, entity_id: i32 },
    /// Event 2: `player_id` killed `entity_id`; `message` is the death chat JSON.
    EntityDead { player_id: i32, entity_id: i32, message: String },
}

impl CombatEvent {
    /// The wire event id.
    pub fn action(&self) -> i32 {
        match self {
            Self::EnterCombat => 0,
            Self::EndCombat { .. } => 1,
            Self::EntityDead { .. } => 2,
        }
    }
}

/// World Border (`0x44`). The variant selects the action id and its trailing fields.
#[derive(Debug, Clone, PartialEq)]
pub enum WorldBorder {
    /// Action 0.
    SetSize { diameter: f64 },
    /// Action 1.
    LerpSize { old_diameter: f64, new_diameter: f64, speed: i64 },
    /// Action 2.
    SetCenter { x: f64, z: f64 },
    /// Action 3: the full border state sent on join and dimension change.
    Initialize {
        x: f64,
        z: f64,
        old_diameter: f64,
        new_diameter: f64,
        speed: i64,
        portal_teleport_boundary: i32,
        warning_time: i32,
        warning_blocks: i32,
    },
    /// Action 4.
    SetWarningTime { warning_time: i32 },
    /// Action 5.
    SetWarningBlocks { warning_blocks: i32 },
}

impl WorldBorder {
    /// The wire action id.
    pub fn action(&self) -> i32 {
        match self {
            Self::SetSize { .. } => 0,
            Self::LerpSize { .. } => 1,
            Self::SetCenter { .. } => 2,
            Self::Initialize { .. } => 3,
            Self::SetWarningTime { .. } => 4,
            Self::SetWarningBlocks { .. } => 5,
        }
    }
}

/// Title (`0x45`). The variant selects the action id and its trailing fields.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Title {
    /// Action 0: the title JSON.
    Title { text: String },
    /// Action 1: the subtitle JSON.
    Subtitle { text: String },
    /// Action 2: fade in, stay and fade out in ticks.
    Times { fade_in: i32, stay: i32, fade_out: i32 },
    /// Action 3: clear the title.
    Hide,
    /// Action 4: reset the title timings.
    Reset,
}

impl Title {
    /// The wire action id.
    pub fn action(&self) -> i32 {
        match self {
            Self::Title { .. } => 0,
            Self::Subtitle { .. } => 1,
            Self::Times { .. } => 2,
            Self::Hide => 3,
            Self::Reset => 4,
        }
    }
}

/// Use Entity (`0x02`, serverbound) action. Interact At carries the hit point.
#[derive(Debug, Clone, PartialEq)]
pub enum UseEntityAction {
    /// 0: right click (interact).
    Interact,
    /// 1: left click (attack).
    Attack,
    /// 2: interact at a specific point.
    InteractAt { x: f32, y: f32, z: f32 },
}

impl UseEntityAction {
    /// The wire action id.
    pub fn id(&self) -> i32 {
        match self {
            Self::Interact => 0,
            Self::Attack => 1,
            Self::InteractAt { .. } => 2,
        }
    }
}

// ---------------------------------------------------------------------------
// Clientbound
// ---------------------------------------------------------------------------

/// A decoded play packet sent by the server.
#[derive(Debug, Clone, PartialEq)]
pub enum ClientboundPacket {
    KeepAlive { id: i32 },
    JoinGame(JoinGame),
    Chat { json: String, position: ChatPosition },
    Respawn(Respawn),
    PlayerPositionLook { x: f64, y: f64, z: f64, yaw: f32, pitch: f32, flags: u8 },
    SpawnPlayer(SpawnPlayer),
    SpawnObject(SpawnObject),
    SpawnMob(SpawnMob),
    EntityVelocity { entity_id: i32, velocity: [i16; 3] },
    DestroyEntities { entity_ids: Vec<i32> },
    Entity { entity_id: i32 },
    EntityRelativeMove { entity_id: i32, delta: [i8; 3], on_ground: bool },
    EntityLook { entity_id: i32, yaw: i8, pitch: i8, on_ground: bool },
    EntityLookAndRelativeMove { entity_id: i32, delta: [i8; 3], yaw: i8, pitch: i8, on_ground: bool },
    EntityTeleport { entity_id: i32, position: [f64; 3], yaw: i8, pitch: i8, on_ground: bool },
    ChunkData(ChunkData),
    MapChunkBulk(MapChunkBulk),
    PluginMessage { channel: String, data: Vec<u8> },
    Disconnect { json: String },
    BlockChange { position: BlockPos, block_state: i32 },
    MultiBlockChange { chunk_x: i32, chunk_z: i32, records: Vec<MultiBlockChangeRecord> },
    SoundEffect { sound_name: String, x: i32, y: i32, z: i32, volume: f32, pitch: u8 },
    /// `0x29` Sound Effect with the 1.7 name. Same wire form as
    /// [`Self::SoundEffect`], which is what the decoder returns.
    NamedSound { sound_name: String, x: i32, y: i32, z: i32, volume: f32, pitch: u8 },
    ScoreboardObjective { name: String, display_name: String, action: u8, render_type: String },
    UpdateScore { player_name: String, action: u8, objective_name: String, value: i32 },
    DisplayScoreboard { position: u8, objective_name: String },
    Teams { name: String, mode: u8, display_name: String, prefix: String, suffix: String, friendly_fire: u8, name_tag_visibility: String, color: i8, players: Vec<String> },
    PlayerListItem { action: i32, entries: Vec<PlayerListItemEntry> },
    EntityEquipment { entity_id: i32, slot: i16, item: Option<Slot> },
    UseBed { entity_id: i32, bed_position: BlockPos },
    WindowItems { window_id: i8, items: Vec<Option<Slot>> },
    OpenWindow { window_id: u8, window_type: String, window_title: String, slot_count: u8, entity_id: Option<i32> },
    CloseWindow { window_id: u8 },
    Statistics { entries: Vec<(String, i32)> },
    TabComplete { matches: Vec<String> },
    UpdateSign { position: BlockPos, lines: [String; 4] },
    Map { map_id: i32, scale: i8, icons: Vec<MapIcon>, columns: u8, rows: u8, x: u8, z: u8, data: Vec<u8> },
    /// `0x28` Effect under its 1.7 name. Same wire form as [`Self::Effect`],
    /// which is what the decoder returns.
    WorldEvent { effect_id: i32, position: BlockPos, data: i32, global: bool },
    Effect { effect_id: i32, position: BlockPos, data: i32, global: bool },
    Explosion { x: f32, y: f32, z: f32, radius: f32, records: Vec<ExplosionRecord>, player_motion_x: f32, player_motion_y: f32, player_motion_z: f32 },
    SpawnExperienceOrb { entity_id: i32, position: [f64; 3], count: i16 },
    EntityProperties { entity_id: i32, properties: Vec<EntityProperty> },
    /// `0x1B` Attach Entity. `holding_entity_id` is the vehicle id, or the leash
    /// holder when `attached_entity_id` is the leashed entity. 1.8.9 has no Set
    /// Passengers packet; this is the whole passenger/leash model.
    AttachEntity { attached_entity_id: i32, holding_entity_id: i32 },
    Camera { entity_id: i32 },
    HeldItemChange { slot: i8 },
    SetExperience { experience_bar: f32, level: i32, total_experience: i32 },
    UpdateHealth { health: f32, food: i32, saturation: f32 },
    TimeUpdate { total_world_time: i64, world_time: i64 },
    /// `0x05` Spawn Position: the compass / bed target.
    SpawnPosition { position: BlockPos },
    /// `0x0D` Collect Item: the item entity and who picked it up.
    CollectItem { collected_entity_id: i32, collector_entity_id: i32 },
    /// `0x35` Update Block Entity: action selects what `nbt` means (mob spawner,
    /// command block, beacon, skull, flower pot, banner).
    UpdateBlockEntity { position: BlockPos, action: u8, nbt: Vec<u8> },
    /// `0x36` Open Sign Editor.
    OpenSignEditor { position: BlockPos },
    // -- Remaining 1.8.9 clientbound play packets ---------------------------
    /// `0x0B` Animation: entity id, animation byte (0 swing arm, 1 damage, 2
    /// leave bed, 3 eat, 4 critical, 5 magic critical).
    Animation { entity_id: i32, animation: u8 },
    /// `0x10` Spawn Painting.
    SpawnPainting(SpawnPainting),
    /// `0x19` Entity Head Look.
    EntityHeadLook { entity_id: i32, head_yaw: i8 },
    /// `0x1A` Entity Status. 1.8.9 sends the entity id as a plain `Int`.
    EntityStatus { entity_id: i32, status: u8 },
    /// `0x1C` Entity Metadata: the DataWatcher stream.
    EntityMetadata { entity_id: i32, metadata: Vec<MetadataEntry> },
    /// `0x1D` Entity Effect.
    EntityEffect { entity_id: i32, effect_id: i8, amplifier: i8, duration: i32, hide_particles: bool },
    /// `0x1E` Remove Entity Effect.
    RemoveEntityEffect { entity_id: i32, effect_id: i8 },
    /// `0x24` Block Action (chest open, note block, piston, etc.).
    BlockAction { position: BlockPos, data1: u8, data2: u8, block_type: i32 },
    /// `0x25` Block Break Animation.
    BlockBreakAnimation { entity_id: i32, position: BlockPos, destroy_stage: i8 },
    /// `0x2A` Particle.
    Particle(Particle),
    /// `0x2B` Change Game State. Reason 1/2 begin/end rain and 7/8 set rain and
    /// thunder level - 1.8.9 has no Spawn Weather packet; weather comes through
    /// here, lightning through [`Self::SpawnGlobalEntity`] kind 1.
    ChangeGameState { reason: u8, value: f32 },
    /// `0x2C` Spawn Global Entity: fixed-point (1/32 block) position; kind 1 is
    /// the lightning bolt, the only global entity 1.8.9 has.
    SpawnGlobalEntity { entity_id: i32, kind: i8, position: [i32; 3] },
    /// `0x2F` Set Slot.
    SetSlot { window_id: i8, slot: i16, item: Option<Slot> },
    /// `0x31` Window Property (enchantment table seed, furnace progress).
    WindowProperty { window_id: u8, property: i16, value: i16 },
    /// `0x32` Confirm Transaction.
    ConfirmTransaction { window_id: i8, action_number: i16, accepted: bool },
    /// `0x39` Player Abilities.
    PlayerAbilities { flags: u8, flying_speed: f32, walking_speed: f32 },
    /// `0x41` Server Difficulty.
    ServerDifficulty { difficulty: u8 },
    /// `0x42` Combat Event: enter combat, end combat, or entity dead.
    CombatEvent(CombatEvent),
    /// `0x44` World Border.
    WorldBorder(WorldBorder),
    /// `0x45` Title.
    Title(Title),
    /// `0x46` Set Compression: the play-state threshold switch.
    SetCompression { threshold: i32 },
    /// `0x47` Player List Header And Footer.
    PlayerListHeaderFooter { header: String, footer: String },
    /// `0x48` Resource Pack Send.
    ResourcePackSend { url: String, hash: String },
    /// `0x49` Update Entity NBT: entity id plus the raw NBT tag.
    UpdateEntityNbt { entity_id: i32, nbt: Vec<u8> },
    /// An id this module does not model, payload intact.
    Unknown { id: i32, payload: Vec<u8> },
}

impl ClientboundPacket {
    /// The 1.8.9 wire id.
    pub fn id(&self) -> i32 {
        match self {
            Self::KeepAlive { .. } => 0x00,
            Self::JoinGame(_) => 0x01,
            Self::Chat { .. } => 0x02,
            Self::Respawn(_) => 0x07,
            Self::PlayerPositionLook { .. } => 0x08,
            Self::SpawnPlayer(_) => 0x0C,
            Self::SpawnObject(_) => 0x0E,
            Self::SpawnMob(_) => 0x0F,
            Self::EntityVelocity { .. } => 0x12,
            Self::DestroyEntities { .. } => 0x13,
            Self::Entity { .. } => 0x14,
            Self::EntityRelativeMove { .. } => 0x15,
            Self::EntityLook { .. } => 0x16,
            Self::EntityLookAndRelativeMove { .. } => 0x17,
            Self::EntityTeleport { .. } => 0x18,
            Self::ChunkData(_) => 0x21,
            Self::MapChunkBulk(_) => 0x26,
            Self::PluginMessage { .. } => 0x3F,
            Self::Disconnect { .. } => 0x40,
            Self::BlockChange { .. } => 0x23,
            Self::MultiBlockChange { .. } => 0x22,
            Self::SoundEffect { .. } => 0x29,
            Self::NamedSound { .. } => 0x29,
            Self::ScoreboardObjective { .. } => 0x3B,
            Self::UpdateScore { .. } => 0x3C,
            Self::DisplayScoreboard { .. } => 0x3D,
            Self::Teams { .. } => 0x3E,
            Self::PlayerListItem { .. } => 0x38,
            Self::EntityEquipment { .. } => 0x04,
            Self::UseBed { .. } => 0x0A,
            Self::WindowItems { .. } => 0x30,
            Self::OpenWindow { .. } => 0x2D,
            Self::CloseWindow { .. } => 0x2E,
            Self::Statistics { .. } => 0x37,
            Self::TabComplete { .. } => 0x3A,
            Self::UpdateSign { .. } => 0x33,
            Self::Map { .. } => 0x34,
            Self::WorldEvent { .. } => 0x28,
            Self::Effect { .. } => 0x28,
            Self::Explosion { .. } => 0x27,
            Self::SpawnExperienceOrb { .. } => 0x11,
            Self::EntityProperties { .. } => 0x20,
            Self::AttachEntity { .. } => 0x1B,
            Self::Camera { .. } => 0x43,
            Self::HeldItemChange { .. } => 0x09,
            Self::SetExperience { .. } => 0x1F,
            Self::UpdateHealth { .. } => 0x06,
            Self::TimeUpdate { .. } => 0x03,
            Self::SpawnPosition { .. } => 0x05,
            Self::CollectItem { .. } => 0x0D,
            Self::UpdateBlockEntity { .. } => 0x35,
            Self::OpenSignEditor { .. } => 0x36,
            Self::Animation { .. } => 0x0B,
            Self::SpawnPainting(_) => 0x10,
            Self::EntityHeadLook { .. } => 0x19,
            Self::EntityStatus { .. } => 0x1A,
            Self::EntityMetadata { .. } => 0x1C,
            Self::EntityEffect { .. } => 0x1D,
            Self::RemoveEntityEffect { .. } => 0x1E,
            Self::BlockAction { .. } => 0x24,
            Self::BlockBreakAnimation { .. } => 0x25,
            Self::Particle(_) => 0x2A,
            Self::ChangeGameState { .. } => 0x2B,
            Self::SpawnGlobalEntity { .. } => 0x2C,
            Self::SetSlot { .. } => 0x2F,
            Self::WindowProperty { .. } => 0x31,
            Self::ConfirmTransaction { .. } => 0x32,
            Self::PlayerAbilities { .. } => 0x39,
            Self::ServerDifficulty { .. } => 0x41,
            Self::CombatEvent(_) => 0x42,
            Self::WorldBorder(_) => 0x44,
            Self::Title(_) => 0x45,
            Self::SetCompression { .. } => 0x46,
            Self::PlayerListHeaderFooter { .. } => 0x47,
            Self::ResourcePackSend { .. } => 0x48,
            Self::UpdateEntityNbt { .. } => 0x49,
            Self::Unknown { id, .. } => *id,
        }
    }

    pub fn encode(&self) -> Result<Vec<u8>, PlayError> {
        let mut w = Writer::new();
        match self {
            Self::KeepAlive { id } => w.write_int(*id),
            Self::JoinGame(join) => {
                w.write_int(join.entity_id);
                w.write_u8(join.gamemode);
                w.write_u8(join.dimension as u8);
                w.write_u8(join.difficulty);
                w.write_u8(join.max_players);
                check_string("level_type", &join.level_type, MAX_STRING_CHARS)?;
                w.write_string(&join.level_type);
                w.write_bool(join.reduced_debug_info);
            }
            Self::Chat { json, position } => {
                check_string("chat json", json, MAX_STRING_CHARS)?;
                w.write_string(json);
                w.write_u8((*position).into());
            }
            Self::Respawn(respawn) => {
                w.write_int(respawn.dimension);
                w.write_u8(respawn.difficulty);
                w.write_u8(respawn.gamemode);
                check_string("level_type", &respawn.level_type, MAX_STRING_CHARS)?;
                w.write_string(&respawn.level_type);
            }
            Self::PlayerPositionLook { x, y, z, yaw, pitch, flags } => {
                w.write_double(*x);
                w.write_double(*y);
                w.write_double(*z);
                w.write_float(*yaw);
                w.write_float(*pitch);
                w.write_u8(*flags);
            }
            Self::SpawnPlayer(spawn) => {
                w.write_varint(spawn.entity_id);
                w.write_uuid(&spawn.uuid);
                write_fixed_vec3(&mut w, spawn.position)?;
                w.write_u8(spawn.yaw as u8);
                w.write_u8(spawn.pitch as u8);
                w.write_short(spawn.current_item);
                write_metadata(&mut w, &spawn.metadata)?;
            }
            Self::SpawnObject(spawn) => {
                w.write_varint(spawn.entity_id);
                w.write_u8(spawn.kind as u8);
                write_fixed_vec3(&mut w, spawn.position)?;
                w.write_u8(spawn.pitch as u8);
                w.write_u8(spawn.yaw as u8);
                w.write_int(spawn.object_data);
                if spawn.object_data > 0 {
                    for value in spawn.velocity {
                        w.write_short(value);
                    }
                } else if spawn.velocity != [0; 3] {
                    return Err(PlayError::UnexpectedVelocity);
                }
            }
            Self::SpawnMob(spawn) => {
                w.write_varint(spawn.entity_id);
                w.write_u8(spawn.kind);
                write_fixed_vec3(&mut w, spawn.position)?;
                w.write_u8(spawn.yaw as u8);
                w.write_u8(spawn.pitch as u8);
                w.write_u8(spawn.head_pitch as u8);
                for value in spawn.velocity {
                    w.write_short(value);
                }
                write_metadata(&mut w, &spawn.metadata)?;
            }
            Self::EntityVelocity { entity_id, velocity } => {
                w.write_varint(*entity_id);
                for value in velocity {
                    w.write_short(*value);
                }
            }
            Self::DestroyEntities { entity_ids } => {
                if entity_ids.len() > MAX_DESTROYED_ENTITIES {
                    return Err(PlayError::CountTooLarge {
                        field: "destroyed entities",
                        count: entity_ids.len(),
                        max: MAX_DESTROYED_ENTITIES,
                    });
                }
                w.write_varint(entity_ids.len() as i32);
                for id in entity_ids {
                    w.write_varint(*id);
                }
            }
            Self::Entity { entity_id } => w.write_varint(*entity_id),
            Self::EntityRelativeMove { entity_id, delta, on_ground } => {
                w.write_varint(*entity_id);
                for value in delta {
                    w.write_u8(*value as u8);
                }
                w.write_bool(*on_ground);
            }
            Self::EntityLook { entity_id, yaw, pitch, on_ground } => {
                w.write_varint(*entity_id);
                w.write_u8(*yaw as u8);
                w.write_u8(*pitch as u8);
                w.write_bool(*on_ground);
            }
            Self::EntityLookAndRelativeMove { entity_id, delta, yaw, pitch, on_ground } => {
                w.write_varint(*entity_id);
                for value in delta {
                    w.write_u8(*value as u8);
                }
                w.write_u8(*yaw as u8);
                w.write_u8(*pitch as u8);
                w.write_bool(*on_ground);
            }
            Self::EntityTeleport { entity_id, position, yaw, pitch, on_ground } => {
                w.write_varint(*entity_id);
                write_fixed_vec3(&mut w, *position)?;
                w.write_u8(*yaw as u8);
                w.write_u8(*pitch as u8);
                w.write_bool(*on_ground);
            }
            Self::ChunkData(chunk) => {
                if chunk.data.len() > MAX_PACKET_SIZE {
                    return Err(PlayError::CountTooLarge {
                        field: "chunk data",
                        count: chunk.data.len(),
                        max: MAX_PACKET_SIZE,
                    });
                }
                w.write_int(chunk.x);
                w.write_int(chunk.z);
                w.write_bool(chunk.ground_up);
                w.write_ushort(chunk.primary_bit_mask);
                w.write_byte_array(&chunk.data);
            }
            Self::MapChunkBulk(bulk) => {
                if bulk.columns.len() > i16::MAX as usize {
                    return Err(PlayError::CountTooLarge {
                        field: "map chunk bulk columns",
                        count: bulk.columns.len(),
                        max: i16::MAX as usize,
                    });
                }
                let mut data = Writer::new();
                for column in &bulk.columns {
                    data.write_int(column.x);
                    data.write_int(column.z);
                    data.write_ushort(column.primary_bit_mask);
                    write_column(&mut data, column, bulk.sky_light_sent)?;
                }
                if data.len() > MAX_PACKET_SIZE {
                    return Err(PlayError::DecompressedTooLarge {
                        len: data.len(),
                        max: MAX_PACKET_SIZE,
                    });
                }
                let compressed = deflate(data.as_slice())?;
                w.write_short(bulk.columns.len() as i16);
                w.write_int(compressed.len() as i32);
                w.write_bool(bulk.sky_light_sent);
                w.write_bytes(&compressed);
            }
            Self::PluginMessage { channel, data } => {
                check_string("channel", channel, MAX_CHANNEL_CHARS)?;
                w.write_string(channel);
                w.write_bytes(data);
            }
            Self::Disconnect { json } => {
                check_string("disconnect json", json, MAX_STRING_CHARS)?;
                w.write_string(json);
            }
            Self::BlockChange { position, block_state } => {
                w.write_position(*position);
                w.write_varint(*block_state);
            }
            Self::MultiBlockChange { chunk_x, chunk_z, records } => {
                w.write_int(*chunk_x);
                w.write_int(*chunk_z);
                w.write_varint(records.len() as i32);
                for r in records {
                    let x = (r.horizontal_pos >> 4) & 0x0F;
                    let z = r.horizontal_pos & 0x0F;
                    let crammed = (r.y as i16) | ((x as i16) << 12) | ((z as i16) << 8);
                    w.write_short(crammed);
                    w.write_varint(r.block_state);
                }
            }
            Self::SoundEffect { sound_name, x, y, z, volume, pitch } => {
                check_string("sound name", sound_name, 256)?;
                w.write_string(sound_name);
                w.write_int(*x);
                w.write_int(*y);
                w.write_int(*z);
                w.write_float(*volume);
                w.write_u8(*pitch);
            }
            Self::NamedSound { sound_name, x, y, z, volume, pitch } => {
                check_string("sound name", sound_name, 256)?;
                w.write_string(sound_name);
                w.write_int(*x);
                w.write_int(*y);
                w.write_int(*z);
                w.write_float(*volume);
                w.write_u8(*pitch);
            }
            Self::ScoreboardObjective { name, display_name, action, render_type } => {
                check_string("objective name", name, 16)?;
                w.write_string(name);
                w.write_u8(*action);
                if *action == 0 || *action == 2 {
                    check_string("display name", display_name, 32)?;
                    w.write_string(display_name);
                    check_string("render type", render_type, 16)?;
                    w.write_string(render_type);
                }
            }
            Self::UpdateScore { player_name, action, objective_name, value } => {
                check_string("player name", player_name, 40)?;
                w.write_string(player_name);
                w.write_u8(*action);
                check_string("objective name", objective_name, 16)?;
                w.write_string(objective_name);
                if *action != 1 {
                    w.write_int(*value);
                }
            }
            Self::DisplayScoreboard { position, objective_name } => {
                w.write_u8(*position);
                check_string("objective name", objective_name, 16)?;
                w.write_string(objective_name);
            }
            Self::Teams { name, mode, display_name, prefix, suffix, friendly_fire, name_tag_visibility, color, players } => {
                check_string("team name", name, 16)?;
                w.write_string(name);
                w.write_u8(*mode);
                if *mode == 0 || *mode == 2 {
                    check_string("display name", display_name, 32)?;
                    w.write_string(display_name);
                    check_string("prefix", prefix, 16)?;
                    w.write_string(prefix);
                    check_string("suffix", suffix, 16)?;
                    w.write_string(suffix);
                    w.write_u8(*friendly_fire);
                    check_string("visibility", name_tag_visibility, 32)?;
                    w.write_string(name_tag_visibility);
                    w.write_u8(*color as u8);
                }
                if *mode == 0 || *mode == 3 || *mode == 4 {
                    w.write_varint(players.len() as i32);
                    for p in players {
                        check_string("player", p, 16)?;
                        w.write_string(p);
                    }
                }
            }
            Self::PlayerListItem { action, entries } => {
                w.write_varint(*action);
                w.write_varint(entries.len() as i32);
                for e in entries {
                    w.write_uuid(&e.uuid);
                    match *action {
                        0 => {
                            if let Some(name) = &e.name { check_string("name", name, 16)?; w.write_string(name); }
                            else { w.write_string(""); }
                            w.write_varint(e.properties.len() as i32);
                            for (k,v,sig) in &e.properties {
                                w.write_string(k);
                                w.write_string(v);
                                if let Some(s)=sig { w.write_bool(true); w.write_string(s); }
                                else { w.write_bool(false); }
                            }
                            w.write_varint(e.gamemode);
                            w.write_varint(e.ping);
                            if let Some(dn)=&e.display_name { w.write_bool(true); check_string("display name", dn, MAX_STRING_CHARS)?; w.write_string(dn); }
                            else { w.write_bool(false); }
                        }
                        1 => { w.write_varint(e.gamemode); }
                        2 => { w.write_varint(e.ping); }
                        3 => {
                            if let Some(dn)=&e.display_name { w.write_bool(true); check_string("display name", dn, MAX_STRING_CHARS)?; w.write_string(dn); }
                            else { w.write_bool(false); }
                        }
                        4 => {}
                        _ => {}
                    }
                }
            }
            Self::EntityEquipment { entity_id, slot, item } => {
                w.write_varint(*entity_id);
                w.write_short(*slot);
                w.write_slot(item.as_ref());
            }
            Self::UseBed { entity_id, bed_position } => {
                w.write_varint(*entity_id);
                w.write_position(*bed_position);
            }
            Self::WindowItems { window_id, items } => {
                w.write_u8(*window_id as u8);
                w.write_short(items.len() as i16);
                for it in items { w.write_slot(it.as_ref()); }
            }
            Self::OpenWindow { window_id, window_type, window_title, slot_count, entity_id } => {
                w.write_u8(*window_id);
                check_string("window type", window_type, 32)?;
                w.write_string(window_type);
                check_string("window title", window_title, MAX_STRING_CHARS)?;
                w.write_string(window_title);
                w.write_u8(*slot_count);
                if window_type == "EntityHorse" {
                    if let Some(id)=entity_id { w.write_int(*id); }
                    else { w.write_int(0); }
                }
            }
            Self::CloseWindow { window_id } => { w.write_u8(*window_id); }
            Self::Statistics { entries } => {
                w.write_varint(entries.len() as i32);
                for (k,v) in entries {
                    check_string("stat", k, MAX_STRING_CHARS)?;
                    w.write_string(k);
                    w.write_varint(*v);
                }
            }
            Self::TabComplete { matches } => {
                w.write_varint(matches.len() as i32);
                for m in matches { check_string("match", m, MAX_STRING_CHARS)?; w.write_string(m); }
            }
            Self::UpdateSign { position, lines } => {
                w.write_position(*position);
                for l in lines { check_string("sign line", l, 100)?; w.write_string(l); }
            }
            Self::Map { map_id, scale, icons, columns, rows, x, z, data } => {
                w.write_varint(*map_id);
                w.write_u8(*scale as u8);
                w.write_varint(icons.len() as i32);
                for ic in icons {
                    w.write_u8((ic.icon_type & 15) << 4 | (ic.rotation & 15));
                    w.write_u8(ic.x as u8);
                    w.write_u8(ic.z as u8);
                }
                w.write_u8(*columns);
                if *columns > 0 {
                    w.write_u8(*rows);
                    w.write_u8(*x);
                    w.write_u8(*z);
                    w.write_byte_array(data);
                }
            }
            Self::WorldEvent { effect_id, position, data, global } => {
                w.write_int(*effect_id);
                w.write_position(*position);
                w.write_int(*data);
                w.write_bool(*global);
            }
            Self::Effect { effect_id, position, data, global } => {
                w.write_int(*effect_id);
                w.write_position(*position);
                w.write_int(*data);
                w.write_bool(*global);
            }
            Self::Explosion { x, y, z, radius, records, player_motion_x, player_motion_y, player_motion_z } => {
                w.write_float(*x);
                w.write_float(*y);
                w.write_float(*z);
                w.write_float(*radius);
                w.write_int(records.len() as i32);
                for r in records { w.write_u8(r.x as u8); w.write_u8(r.y as u8); w.write_u8(r.z as u8); }
                w.write_float(*player_motion_x);
                w.write_float(*player_motion_y);
                w.write_float(*player_motion_z);
            }
            Self::SpawnExperienceOrb { entity_id, position, count } => {
                w.write_varint(*entity_id);
                write_fixed_vec3(&mut w, *position)?;
                w.write_short(*count);
            }
            Self::EntityProperties { entity_id, properties } => {
                w.write_varint(*entity_id);
                w.write_int(properties.len() as i32);
                for p in properties {
                    check_string("property key", &p.key, MAX_STRING_CHARS)?;
                    w.write_string(&p.key);
                    w.write_double(p.value);
                    w.write_varint(p.modifiers.len() as i32);
                    for m in &p.modifiers {
                        w.write_uuid(&m.uuid);
                        w.write_double(m.amount);
                        w.write_u8(m.operation);
                    }
                }
            }
            Self::AttachEntity { attached_entity_id, holding_entity_id } => {
                w.write_int(*attached_entity_id);
                w.write_int(*holding_entity_id);
            }
            Self::Camera { entity_id } => { w.write_varint(*entity_id); }
            Self::HeldItemChange { slot } => { w.write_u8(*slot as u8); }
            Self::SetExperience { experience_bar, level, total_experience } => {
                w.write_float(*experience_bar);
                w.write_varint(*level);
                w.write_varint(*total_experience);
            }
            Self::UpdateHealth { health, food, saturation } => {
                w.write_float(*health);
                w.write_varint(*food);
                w.write_float(*saturation);
            }
            Self::TimeUpdate { total_world_time, world_time } => {
                w.write_long(*total_world_time);
                w.write_long(*world_time);
            }
            Self::SpawnPosition { position } => w.write_position(*position),
            Self::CollectItem { collected_entity_id, collector_entity_id } => {
                w.write_varint(*collected_entity_id);
                w.write_varint(*collector_entity_id);
            }
            Self::UpdateBlockEntity { position, action, nbt } => {
                w.write_position(*position);
                w.write_u8(*action);
                w.write_bytes(nbt);
            }
            Self::OpenSignEditor { position } => w.write_position(*position),
            Self::Animation { entity_id, animation } => {
                w.write_varint(*entity_id);
                w.write_u8(*animation);
            }
            Self::SpawnPainting(painting) => {
                w.write_varint(painting.entity_id);
                check_string("painting title", &painting.title, MAX_PAINTING_TITLE_CHARS)?;
                w.write_string(&painting.title);
                w.write_position(painting.position);
                w.write_u8(painting.direction);
            }
            Self::EntityHeadLook { entity_id, head_yaw } => {
                w.write_varint(*entity_id);
                w.write_u8(*head_yaw as u8);
            }
            Self::EntityStatus { entity_id, status } => {
                w.write_int(*entity_id);
                w.write_u8(*status);
            }
            Self::EntityMetadata { entity_id, metadata } => {
                w.write_varint(*entity_id);
                write_metadata(&mut w, metadata)?;
            }
            Self::EntityEffect { entity_id, effect_id, amplifier, duration, hide_particles } => {
                w.write_varint(*entity_id);
                w.write_u8(*effect_id as u8);
                w.write_u8(*amplifier as u8);
                w.write_varint(*duration);
                w.write_bool(*hide_particles);
            }
            Self::RemoveEntityEffect { entity_id, effect_id } => {
                w.write_varint(*entity_id);
                w.write_u8(*effect_id as u8);
            }
            Self::BlockAction { position, data1, data2, block_type } => {
                w.write_position(*position);
                w.write_u8(*data1);
                w.write_u8(*data2);
                w.write_varint(*block_type);
            }
            Self::BlockBreakAnimation { entity_id, position, destroy_stage } => {
                w.write_varint(*entity_id);
                w.write_position(*position);
                w.write_u8(*destroy_stage as u8);
            }
            Self::Particle(particle) => {
                if particle.count < 0 {
                    return Err(PlayError::Cursor(CursorError::NegativeLength(particle.count)));
                }
                let count = particle.count as usize;
                if count > MAX_PARTICLES {
                    return Err(PlayError::CountTooLarge {
                        field: "particles",
                        count,
                        max: MAX_PARTICLES,
                    });
                }
                w.write_int(particle.particle_id);
                w.write_bool(particle.long_distance);
                w.write_float(particle.x);
                w.write_float(particle.y);
                w.write_float(particle.z);
                for offset in particle.offset {
                    w.write_float(offset);
                }
                w.write_float(particle.speed);
                w.write_int(particle.count);
                if particle_takes_data(particle.particle_id) {
                    if particle.data.len() != count {
                        return Err(PlayError::ParticleDataLength {
                            count,
                            len: particle.data.len(),
                        });
                    }
                    for value in &particle.data {
                        w.write_varint(*value);
                    }
                } else if !particle.data.is_empty() {
                    return Err(PlayError::UnexpectedParticleData);
                }
            }
            Self::ChangeGameState { reason, value } => {
                w.write_u8(*reason);
                w.write_float(*value);
            }
            Self::SpawnGlobalEntity { entity_id, kind, position } => {
                w.write_varint(*entity_id);
                w.write_u8(*kind as u8);
                for value in position {
                    w.write_int(*value);
                }
            }
            Self::SetSlot { window_id, slot, item } => {
                w.write_u8(*window_id as u8);
                w.write_short(*slot);
                w.write_slot(item.as_ref());
            }
            Self::WindowProperty { window_id, property, value } => {
                w.write_u8(*window_id);
                w.write_short(*property);
                w.write_short(*value);
            }
            Self::ConfirmTransaction { window_id, action_number, accepted } => {
                w.write_u8(*window_id as u8);
                w.write_short(*action_number);
                w.write_bool(*accepted);
            }
            Self::PlayerAbilities { flags, flying_speed, walking_speed } => {
                w.write_u8(*flags);
                w.write_float(*flying_speed);
                w.write_float(*walking_speed);
            }
            Self::ServerDifficulty { difficulty } => w.write_u8(*difficulty),
            Self::CombatEvent(event) => {
                w.write_varint(event.action());
                match event {
                    CombatEvent::EnterCombat => {}
                    CombatEvent::EndCombat { duration, entity_id } => {
                        w.write_varint(*duration);
                        w.write_int(*entity_id);
                    }
                    CombatEvent::EntityDead { player_id, entity_id, message } => {
                        w.write_varint(*player_id);
                        w.write_int(*entity_id);
                        check_string("death message", message, MAX_STRING_CHARS)?;
                        w.write_string(message);
                    }
                }
            }
            Self::WorldBorder(border) => {
                w.write_varint(border.action());
                match border {
                    WorldBorder::SetSize { diameter } => w.write_double(*diameter),
                    WorldBorder::LerpSize { old_diameter, new_diameter, speed } => {
                        w.write_double(*old_diameter);
                        w.write_double(*new_diameter);
                        w.write_varlong(*speed);
                    }
                    WorldBorder::SetCenter { x, z } => {
                        w.write_double(*x);
                        w.write_double(*z);
                    }
                    WorldBorder::Initialize {
                        x,
                        z,
                        old_diameter,
                        new_diameter,
                        speed,
                        portal_teleport_boundary,
                        warning_time,
                        warning_blocks,
                    } => {
                        w.write_double(*x);
                        w.write_double(*z);
                        w.write_double(*old_diameter);
                        w.write_double(*new_diameter);
                        w.write_varlong(*speed);
                        w.write_varint(*portal_teleport_boundary);
                        w.write_varint(*warning_time);
                        w.write_varint(*warning_blocks);
                    }
                    WorldBorder::SetWarningTime { warning_time } => {
                        w.write_varint(*warning_time);
                    }
                    WorldBorder::SetWarningBlocks { warning_blocks } => {
                        w.write_varint(*warning_blocks);
                    }
                }
            }
            Self::Title(title) => {
                w.write_varint(title.action());
                match title {
                    Title::Title { text } | Title::Subtitle { text } => {
                        check_string("title text", text, MAX_STRING_CHARS)?;
                        w.write_string(text);
                    }
                    Title::Times { fade_in, stay, fade_out } => {
                        w.write_int(*fade_in);
                        w.write_int(*stay);
                        w.write_int(*fade_out);
                    }
                    Title::Hide | Title::Reset => {}
                }
            }
            Self::SetCompression { threshold } => w.write_varint(*threshold),
            Self::PlayerListHeaderFooter { header, footer } => {
                check_string("header", header, MAX_STRING_CHARS)?;
                w.write_string(header);
                check_string("footer", footer, MAX_STRING_CHARS)?;
                w.write_string(footer);
            }
            Self::ResourcePackSend { url, hash } => {
                check_string("resource pack url", url, MAX_STRING_CHARS)?;
                w.write_string(url);
                check_string("resource pack hash", hash, MAX_RESOURCE_HASH_CHARS)?;
                w.write_string(hash);
            }
            Self::UpdateEntityNbt { entity_id, nbt } => {
                w.write_varint(*entity_id);
                w.write_bytes(nbt);
            }
            Self::Unknown { payload, .. } => w.write_bytes(payload),
        }
        Ok(w.into_inner())
    }

    /// Decode one play packet. Ids this module does not model become
    /// [`ClientboundPacket::Unknown`]; known ids with malformed payloads fail.
    pub fn decode(id: i32, payload: &[u8]) -> Result<Self, PlayError> {
        let mut c = Cursor::new(payload);
        let packet = match id {
            0x00 => Self::KeepAlive { id: c.read_int()? },
            0x01 => Self::JoinGame(JoinGame {
                entity_id: c.read_int()?,
                gamemode: c.read_u8()?,
                dimension: c.read_u8()? as i8,
                difficulty: c.read_u8()?,
                max_players: c.read_u8()?,
                level_type: c.read_string(MAX_STRING_CHARS)?,
                reduced_debug_info: c.read_bool()?,
            }),
            0x02 => Self::Chat {
                json: c.read_string(MAX_STRING_CHARS)?,
                position: ChatPosition::try_from(c.read_u8()?)?,
            },
            0x07 => Self::Respawn(Respawn {
                dimension: c.read_int()?,
                difficulty: c.read_u8()?,
                gamemode: c.read_u8()?,
                level_type: c.read_string(MAX_STRING_CHARS)?,
            }),
            0x08 => Self::PlayerPositionLook {
                x: c.read_double()?,
                y: c.read_double()?,
                z: c.read_double()?,
                yaw: c.read_float()?,
                pitch: c.read_float()?,
                flags: c.read_u8()?,
            },
            0x0C => Self::SpawnPlayer(SpawnPlayer {
                entity_id: c.read_varint()?,
                uuid: c.read_uuid()?,
                position: read_fixed_vec3(&mut c)?,
                yaw: c.read_u8()? as i8,
                pitch: c.read_u8()? as i8,
                current_item: c.read_short()?,
                metadata: read_metadata(&mut c)?,
            }),
            0x0E => {
                let entity_id = c.read_varint()?;
                let kind = c.read_u8()? as i8;
                let position = read_fixed_vec3(&mut c)?;
                let pitch = c.read_u8()? as i8;
                let yaw = c.read_u8()? as i8;
                let object_data = c.read_int()?;
                let velocity = if object_data > 0 {
                    [c.read_short()?, c.read_short()?, c.read_short()?]
                } else {
                    [0; 3]
                };
                Self::SpawnObject(SpawnObject {
                    entity_id,
                    kind,
                    position,
                    pitch,
                    yaw,
                    object_data,
                    velocity,
                })
            }
            0x0F => Self::SpawnMob(SpawnMob {
                entity_id: c.read_varint()?,
                kind: c.read_u8()?,
                position: read_fixed_vec3(&mut c)?,
                yaw: c.read_u8()? as i8,
                pitch: c.read_u8()? as i8,
                head_pitch: c.read_u8()? as i8,
                velocity: [c.read_short()?, c.read_short()?, c.read_short()?],
                metadata: read_metadata(&mut c)?,
            }),
            0x12 => Self::EntityVelocity {
                entity_id: c.read_varint()?,
                velocity: [c.read_short()?, c.read_short()?, c.read_short()?],
            },
            0x13 => {
                let count = c.read_varint()?;
                if count < 0 {
                    return Err(PlayError::Cursor(CursorError::NegativeLength(count)));
                }
                let count = count as usize;
                if count > MAX_DESTROYED_ENTITIES {
                    return Err(PlayError::CountTooLarge {
                        field: "destroyed entities",
                        count,
                        max: MAX_DESTROYED_ENTITIES,
                    });
                }
                let mut entity_ids = Vec::with_capacity(count);
                for _ in 0..count {
                    entity_ids.push(c.read_varint()?);
                }
                Self::DestroyEntities { entity_ids }
            }
            0x14 => Self::Entity { entity_id: c.read_varint()? },
            0x15 => Self::EntityRelativeMove {
                entity_id: c.read_varint()?,
                delta: [c.read_u8()? as i8, c.read_u8()? as i8, c.read_u8()? as i8],
                on_ground: c.read_bool()?,
            },
            0x16 => Self::EntityLook {
                entity_id: c.read_varint()?,
                yaw: c.read_u8()? as i8,
                pitch: c.read_u8()? as i8,
                on_ground: c.read_bool()?,
            },
            0x17 => Self::EntityLookAndRelativeMove {
                entity_id: c.read_varint()?,
                delta: [c.read_u8()? as i8, c.read_u8()? as i8, c.read_u8()? as i8],
                yaw: c.read_u8()? as i8,
                pitch: c.read_u8()? as i8,
                on_ground: c.read_bool()?,
            },
            0x18 => Self::EntityTeleport {
                entity_id: c.read_varint()?,
                position: read_fixed_vec3(&mut c)?,
                yaw: c.read_u8()? as i8,
                pitch: c.read_u8()? as i8,
                on_ground: c.read_bool()?,
            },
            0x21 => Self::ChunkData(ChunkData {
                x: c.read_int()?,
                z: c.read_int()?,
                ground_up: c.read_bool()?,
                primary_bit_mask: c.read_ushort()?,
                data: c.read_byte_array_capped(MAX_PACKET_SIZE)?.to_vec(),
            }),
            0x26 => {
                let count = c.read_short()?;
                if count < 0 {
                    return Err(PlayError::Cursor(CursorError::NegativeLength(i32::from(count))));
                }
                let count = count as usize;
                let data_length = c.read_int()?;
                if data_length < 0 {
                    return Err(PlayError::Cursor(CursorError::NegativeLength(data_length)));
                }
                let data_length = data_length as usize;
                if data_length > MAX_PACKET_SIZE {
                    return Err(PlayError::CountTooLarge {
                        field: "map chunk bulk data",
                        count: data_length,
                        max: MAX_PACKET_SIZE,
                    });
                }
                let sky_light_sent = c.read_bool()?;
                let compressed = c.read_bytes(data_length)?;
                let inflated = inflate(compressed)?;
                // The smallest possible column is a 9-byte header plus 256 biome
                // bytes; refuse a count the data could not possibly hold before
                // reserving for it.
                if count > inflated.len() / (9 + 256) {
                    return Err(PlayError::CountTooLarge {
                        field: "map chunk bulk columns",
                        count,
                        max: inflated.len() / (9 + 256),
                    });
                }
                let mut cc = Cursor::new(&inflated);
                let mut columns = Vec::with_capacity(count);
                for _ in 0..count {
                    let x = cc.read_int()?;
                    let z = cc.read_int()?;
                    let mask = cc.read_ushort()?;
                    // Bulk columns are always ground-up.
                    columns.push(read_column(&mut cc, x, z, mask, true, sky_light_sent)?);
                }
                Self::MapChunkBulk(MapChunkBulk { sky_light_sent, columns })
            }
            0x3F => Self::PluginMessage {
                channel: c.read_string(MAX_CHANNEL_CHARS)?,
                data: c.read_remaining_capped(MAX_PACKET_SIZE)?.to_vec(),
            },
            0x40 => Self::Disconnect { json: c.read_string(MAX_STRING_CHARS)? },
            0x23 => Self::BlockChange { position: c.read_position()?, block_state: c.read_varint()? },
            0x22 => {
                let chunk_x = c.read_int()?;
                let chunk_z = c.read_int()?;
                let count = c.read_varint()?;
                if count < 0 { return Err(PlayError::Cursor(CursorError::NegativeLength(count))); }
                let mut records = Vec::with_capacity(counted_capacity(&c, count, 3));
                for _ in 0..count {
                    let crammed = c.read_short()?;
                    let y = (crammed & 0xFF) as u8;
                    let z = ((crammed >> 8) & 0x0F) as u8;
                    let x = ((crammed >> 12) & 0x0F) as u8;
                    let horizontal_pos = (x << 4) | z;
                    let block_state = c.read_varint()?;
                    records.push(MultiBlockChangeRecord { horizontal_pos, y, block_state });
                }
                Self::MultiBlockChange { chunk_x, chunk_z, records }
            }
            0x29 => Self::SoundEffect { sound_name: c.read_string(256)?, x: c.read_int()?, y: c.read_int()?, z: c.read_int()?, volume: c.read_float()?, pitch: c.read_u8()? },
            0x04 => Self::EntityEquipment { entity_id: c.read_varint()?, slot: c.read_short()?, item: c.read_slot()? },
            0x0A => Self::UseBed { entity_id: c.read_varint()?, bed_position: c.read_position()? },
            0x30 => {
                let window_id = c.read_u8()? as i8;
                let count = c.read_short()?;
                if count < 0 { return Err(PlayError::Cursor(CursorError::NegativeLength(i32::from(count)))); }
                let mut items = Vec::with_capacity(counted_capacity(&c, i32::from(count), 2));
                for _ in 0..count { items.push(c.read_slot()?); }
                Self::WindowItems { window_id, items }
            }
            0x2D => {
                let window_id = c.read_u8()?;
                let window_type = c.read_string(32)?;
                let window_title = c.read_string(MAX_STRING_CHARS)?;
                let slot_count = c.read_u8()?;
                let entity_id = if window_type == "EntityHorse" { Some(c.read_int()?) } else { None };
                Self::OpenWindow { window_id, window_type, window_title, slot_count, entity_id }
            }
            0x2E => Self::CloseWindow { window_id: c.read_u8()? },
            0x37 => {
                let count = c.read_varint()?;
                if count < 0 { return Err(PlayError::Cursor(CursorError::NegativeLength(count))); }
                let mut entries = Vec::with_capacity(counted_capacity(&c, count, 2));
                for _ in 0..count {
                    let k = c.read_string(MAX_STRING_CHARS)?;
                    let v = c.read_varint()?;
                    entries.push((k,v));
                }
                Self::Statistics { entries }
            }
            0x3A => {
                let count = c.read_varint()?;
                if count < 0 { return Err(PlayError::Cursor(CursorError::NegativeLength(count))); }
                let mut matches = Vec::with_capacity(counted_capacity(&c, count, 1));
                for _ in 0..count { matches.push(c.read_string(MAX_STRING_CHARS)?); }
                Self::TabComplete { matches }
            }
            0x33 => {
                let position = c.read_position()?;
                let mut lines = [String::new(), String::new(), String::new(), String::new()];
                for line in &mut lines { *line = c.read_string(100)?; }
                Self::UpdateSign { position, lines }
            }
            0x34 => {
                let map_id = c.read_varint()?;
                let scale = c.read_u8()? as i8;
                let icon_count = c.read_varint()?;
                if icon_count < 0 { return Err(PlayError::Cursor(CursorError::NegativeLength(icon_count))); }
                let mut icons = Vec::with_capacity(counted_capacity(&c, icon_count, 3));
                for _ in 0..icon_count {
                    let packed = c.read_u8()?;
                    let icon_type = packed >> 4;
                    let rotation = packed & 0x0F;
                    let x = c.read_u8()? as i8;
                    let z = c.read_u8()? as i8;
                    icons.push(MapIcon { icon_type, x, z, rotation });
                }
                let columns = c.read_u8()?;
                let (rows,x,z,data) = if columns > 0 {
                    let rows = c.read_u8()?;
                    let x = c.read_u8()?;
                    let z = c.read_u8()?;
                    let data = c.read_byte_array_capped(MAX_PACKET_SIZE)?.to_vec();
                    (rows,x,z,data)
                } else { (0u8,0u8,0u8,Vec::new()) };
                Self::Map { map_id, scale, icons, columns, rows, x, z, data }
            }
            0x28 => Self::Effect { effect_id: c.read_int()?, position: c.read_position()?, data: c.read_int()?, global: c.read_bool()? },
            0x27 => {
                let x = c.read_float()?;
                let y = c.read_float()?;
                let z = c.read_float()?;
                let radius = c.read_float()?;
                let count = c.read_int()?;
                if count < 0 { return Err(PlayError::Cursor(CursorError::NegativeLength(count))); }
                let mut records = Vec::with_capacity(counted_capacity(&c, count, 3));
                for _ in 0..count { records.push(ExplosionRecord { x: c.read_u8()? as i8, y: c.read_u8()? as i8, z: c.read_u8()? as i8 }); }
                let pmx = c.read_float()?;
                let pmy = c.read_float()?;
                let pmz = c.read_float()?;
                Self::Explosion { x, y, z, radius, records, player_motion_x: pmx, player_motion_y: pmy, player_motion_z: pmz }
            }
            0x11 => Self::SpawnExperienceOrb { entity_id: c.read_varint()?, position: [read_fixed(&mut c)?, read_fixed(&mut c)?, read_fixed(&mut c)?], count: c.read_short()? },
            0x20 => {
                let entity_id = c.read_varint()?;
                let count = c.read_int()?;
                if count < 0 { return Err(PlayError::Cursor(CursorError::NegativeLength(count))); }
                let mut properties = Vec::with_capacity(counted_capacity(&c, count, 10));
                for _ in 0..count {
                    let key = c.read_string(MAX_STRING_CHARS)?;
                    let value = c.read_double()?;
                    let mcount = c.read_varint()?;
                    if mcount < 0 { return Err(PlayError::Cursor(CursorError::NegativeLength(mcount))); }
                    let mut modifiers = Vec::with_capacity(counted_capacity(&c, mcount, 25));
                    for _ in 0..mcount {
                        let uuid = c.read_uuid()?;
                        let amount = c.read_double()?;
                        let operation = c.read_u8()?;
                        modifiers.push(PropertyModifier { uuid, amount, operation });
                    }
                    properties.push(EntityProperty { key, value, modifiers });
                }
                Self::EntityProperties { entity_id, properties }
            }
            0x1B => Self::AttachEntity { attached_entity_id: c.read_int()?, holding_entity_id: c.read_int()? },
            0x43 => Self::Camera { entity_id: c.read_varint()? },
            0x09 => Self::HeldItemChange { slot: c.read_u8()? as i8 },
            0x1F => Self::SetExperience { experience_bar: c.read_float()?, level: c.read_varint()?, total_experience: c.read_varint()? },
            0x06 => Self::UpdateHealth { health: c.read_float()?, food: c.read_varint()?, saturation: c.read_float()? },
            0x03 => Self::TimeUpdate { total_world_time: c.read_long()?, world_time: c.read_long()? },
            0x05 => Self::SpawnPosition { position: c.read_position()? },
            0x0D => Self::CollectItem {
                collected_entity_id: c.read_varint()?,
                collector_entity_id: c.read_varint()?,
            },
            0x35 => Self::UpdateBlockEntity {
                position: c.read_position()?,
                action: c.read_u8()?,
                nbt: c.read_nbt_raw()?,
            },
            0x36 => Self::OpenSignEditor { position: c.read_position()? },
            0x3B => {
                let name = c.read_string(16)?;
                let action = c.read_u8()?;
                let (display_name, render_type) = if action == 0 || action == 2 {
                    (c.read_string(32)?, c.read_string(16)?)
                } else { (String::new(), String::new()) };
                Self::ScoreboardObjective { name, display_name, action, render_type }
            }
            0x3C => {
                let player_name = c.read_string(40)?;
                let action = c.read_u8()?;
                let objective_name = c.read_string(16)?;
                let value = if action != 1 { c.read_int()? } else { 0 };
                Self::UpdateScore { player_name, action, objective_name, value }
            }
            0x3D => Self::DisplayScoreboard { position: c.read_u8()?, objective_name: c.read_string(16)? },
            0x3E => {
                let name = c.read_string(16)?;
                let mode = c.read_u8()?;
                let (display_name, prefix, suffix, friendly_fire, name_tag_visibility, color) = if mode == 0 || mode == 2 {
                    (c.read_string(32)?, c.read_string(16)?, c.read_string(16)?, c.read_u8()?, c.read_string(32)?, c.read_u8()? as i8)
                } else { (String::new(), String::new(), String::new(), 0, String::new(), 0) };
                let players = if mode == 0 || mode == 3 || mode == 4 {
                    let cnt = c.read_varint()?;
                    if cnt < 0 { return Err(PlayError::Cursor(CursorError::NegativeLength(cnt))); }
                    let mut v = Vec::with_capacity(counted_capacity(&c, cnt, 1));
                    for _ in 0..cnt { v.push(c.read_string(16)?); }
                    v
                } else { Vec::new() };
                Self::Teams { name, mode, display_name, prefix, suffix, friendly_fire, name_tag_visibility, color, players }
            }
            0x38 => {
                let action = c.read_varint()?;
                let count = c.read_varint()?;
                if count < 0 { return Err(PlayError::Cursor(CursorError::NegativeLength(count))); }
                let mut entries = Vec::with_capacity(counted_capacity(&c, count, 16));
                for _ in 0..count {
                    let uuid = c.read_uuid()?;
                    match action {
                        0 => {
                            let name = c.read_string(16)?;
                            let prop_count = c.read_varint()?;
                            if prop_count < 0 { return Err(PlayError::Cursor(CursorError::NegativeLength(prop_count))); }
                            let mut properties = Vec::with_capacity(counted_capacity(&c, prop_count, 3));
                            for _ in 0..prop_count {
                                let k = c.read_string(32767)?;
                                let v = c.read_string(32767)?;
                                let has_sig = c.read_bool()?;
                                let sig = if has_sig { Some(c.read_string(32767)?) } else { None };
                                properties.push((k,v,sig));
                            }
                            let gamemode = c.read_varint()?;
                            let ping = c.read_varint()?;
                            let has_dn = c.read_bool()?;
                            let display_name = if has_dn { Some(c.read_string(MAX_STRING_CHARS)?) } else { None };
                            entries.push(PlayerListItemEntry { uuid, name: Some(name), properties, gamemode, ping, display_name });
                        }
                        1 => {
                            let gamemode = c.read_varint()?;
                            entries.push(PlayerListItemEntry { uuid, name: None, properties: Vec::new(), gamemode, ping: 0, display_name: None });
                        }
                        2 => {
                            let ping = c.read_varint()?;
                            entries.push(PlayerListItemEntry { uuid, name: None, properties: Vec::new(), gamemode: 0, ping, display_name: None });
                        }
                        3 => {
                            let has_dn = c.read_bool()?;
                            let display_name = if has_dn { Some(c.read_string(MAX_STRING_CHARS)?) } else { None };
                            entries.push(PlayerListItemEntry { uuid, name: None, properties: Vec::new(), gamemode: 0, ping: 0, display_name });
                        }
                        4 => {
                            entries.push(PlayerListItemEntry { uuid, name: None, properties: Vec::new(), gamemode: 0, ping: 0, display_name: None });
                        }
                        _ => { entries.push(PlayerListItemEntry { uuid, name: None, properties: Vec::new(), gamemode: 0, ping: 0, display_name: None }); }
                    }
                }
                Self::PlayerListItem { action, entries }
            }
            0x0B => Self::Animation {
                entity_id: c.read_varint()?,
                animation: c.read_u8()?,
            },
            0x10 => Self::SpawnPainting(SpawnPainting {
                entity_id: c.read_varint()?,
                title: c.read_string(MAX_PAINTING_TITLE_CHARS)?,
                position: c.read_position()?,
                direction: c.read_u8()?,
            }),
            0x19 => Self::EntityHeadLook {
                entity_id: c.read_varint()?,
                head_yaw: c.read_u8()? as i8,
            },
            0x1A => Self::EntityStatus {
                entity_id: c.read_int()?,
                status: c.read_u8()?,
            },
            0x1C => Self::EntityMetadata {
                entity_id: c.read_varint()?,
                metadata: read_metadata(&mut c)?,
            },
            0x1D => Self::EntityEffect {
                entity_id: c.read_varint()?,
                effect_id: c.read_u8()? as i8,
                amplifier: c.read_u8()? as i8,
                duration: c.read_varint()?,
                hide_particles: c.read_bool()?,
            },
            0x1E => Self::RemoveEntityEffect {
                entity_id: c.read_varint()?,
                effect_id: c.read_u8()? as i8,
            },
            0x24 => Self::BlockAction {
                position: c.read_position()?,
                data1: c.read_u8()?,
                data2: c.read_u8()?,
                block_type: c.read_varint()?,
            },
            0x25 => Self::BlockBreakAnimation {
                entity_id: c.read_varint()?,
                position: c.read_position()?,
                destroy_stage: c.read_u8()? as i8,
            },
            0x2A => {
                let particle_id = c.read_int()?;
                let long_distance = c.read_bool()?;
                let x = c.read_float()?;
                let y = c.read_float()?;
                let z = c.read_float()?;
                let offset = [c.read_float()?, c.read_float()?, c.read_float()?];
                let speed = c.read_float()?;
                let count = c.read_int()?;
                if count < 0 {
                    return Err(PlayError::Cursor(CursorError::NegativeLength(count)));
                }
                let count = count as usize;
                if count > MAX_PARTICLES {
                    return Err(PlayError::CountTooLarge {
                        field: "particles",
                        count,
                        max: MAX_PARTICLES,
                    });
                }
                let data = if particle_takes_data(particle_id) {
                    // One VarInt per particle takes at least a byte, so a count
                    // past the remaining payload reserves nothing and the read
                    // loop fails closed on the first missing VarInt.
                    let mut data = Vec::with_capacity(count.min(c.remaining()));
                    for _ in 0..count {
                        data.push(c.read_varint()?);
                    }
                    data
                } else {
                    Vec::new()
                };
                Self::Particle(Particle {
                    particle_id,
                    long_distance,
                    x,
                    y,
                    z,
                    offset,
                    speed,
                    count: count as i32,
                    data,
                })
            }
            0x2B => Self::ChangeGameState {
                reason: c.read_u8()?,
                value: c.read_float()?,
            },
            0x2C => Self::SpawnGlobalEntity {
                entity_id: c.read_varint()?,
                kind: c.read_u8()? as i8,
                position: [c.read_int()?, c.read_int()?, c.read_int()?],
            },
            0x2F => Self::SetSlot {
                window_id: c.read_u8()? as i8,
                slot: c.read_short()?,
                item: c.read_slot()?,
            },
            0x31 => Self::WindowProperty {
                window_id: c.read_u8()?,
                property: c.read_short()?,
                value: c.read_short()?,
            },
            0x32 => Self::ConfirmTransaction {
                window_id: c.read_u8()? as i8,
                action_number: c.read_short()?,
                accepted: c.read_bool()?,
            },
            0x39 => Self::PlayerAbilities {
                flags: c.read_u8()?,
                flying_speed: c.read_float()?,
                walking_speed: c.read_float()?,
            },
            0x41 => Self::ServerDifficulty {
                difficulty: c.read_u8()?,
            },
            0x42 => {
                let event = c.read_varint()?;
                Self::CombatEvent(match event {
                    0 => CombatEvent::EnterCombat,
                    1 => CombatEvent::EndCombat {
                        duration: c.read_varint()?,
                        entity_id: c.read_int()?,
                    },
                    2 => CombatEvent::EntityDead {
                        player_id: c.read_varint()?,
                        entity_id: c.read_int()?,
                        message: c.read_string(MAX_STRING_CHARS)?,
                    },
                    other => return Err(PlayError::InvalidCombatEvent(other)),
                })
            }
            0x44 => {
                let action = c.read_varint()?;
                Self::WorldBorder(match action {
                    0 => WorldBorder::SetSize {
                        diameter: c.read_double()?,
                    },
                    1 => WorldBorder::LerpSize {
                        old_diameter: c.read_double()?,
                        new_diameter: c.read_double()?,
                        speed: c.read_varlong()?,
                    },
                    2 => WorldBorder::SetCenter {
                        x: c.read_double()?,
                        z: c.read_double()?,
                    },
                    3 => WorldBorder::Initialize {
                        x: c.read_double()?,
                        z: c.read_double()?,
                        old_diameter: c.read_double()?,
                        new_diameter: c.read_double()?,
                        speed: c.read_varlong()?,
                        portal_teleport_boundary: c.read_varint()?,
                        warning_time: c.read_varint()?,
                        warning_blocks: c.read_varint()?,
                    },
                    4 => WorldBorder::SetWarningTime {
                        warning_time: c.read_varint()?,
                    },
                    5 => WorldBorder::SetWarningBlocks {
                        warning_blocks: c.read_varint()?,
                    },
                    other => return Err(PlayError::InvalidWorldBorderAction(other)),
                })
            }
            0x45 => {
                let action = c.read_varint()?;
                Self::Title(match action {
                    0 => Title::Title {
                        text: c.read_string(MAX_STRING_CHARS)?,
                    },
                    1 => Title::Subtitle {
                        text: c.read_string(MAX_STRING_CHARS)?,
                    },
                    2 => Title::Times {
                        fade_in: c.read_int()?,
                        stay: c.read_int()?,
                        fade_out: c.read_int()?,
                    },
                    3 => Title::Hide,
                    4 => Title::Reset,
                    other => return Err(PlayError::InvalidTitleAction(other)),
                })
            }
            0x46 => Self::SetCompression {
                threshold: c.read_varint()?,
            },
            0x47 => Self::PlayerListHeaderFooter {
                header: c.read_string(MAX_STRING_CHARS)?,
                footer: c.read_string(MAX_STRING_CHARS)?,
            },
            0x48 => Self::ResourcePackSend {
                url: c.read_string(MAX_STRING_CHARS)?,
                hash: c.read_string(MAX_RESOURCE_HASH_CHARS)?,
            },
            0x49 => Self::UpdateEntityNbt {
                entity_id: c.read_varint()?,
                nbt: c.read_nbt_raw()?,
            },
            _ => Self::Unknown { id, payload: payload.to_vec() },
        };
        Ok(packet)
    }

    pub fn encode_frame(&self, codec: &FrameCodec) -> Result<Vec<u8>, PlayError> {
        Ok(codec.encode(self.id(), &self.encode()?)?)
    }

    pub fn decode_frame(codec: &FrameCodec, bytes: &[u8]) -> Result<Self, PlayError> {
        let frame = codec.decode(bytes)?;
        Self::decode(frame.id, &frame.payload)
    }
}

// ---------------------------------------------------------------------------
// Serverbound
// ---------------------------------------------------------------------------

/// A decoded play packet sent by the client.
#[derive(Debug, Clone, PartialEq)]
pub enum ServerboundPacket {
    KeepAlive { id: i32 },
    Chat { message: String },
    Player { on_ground: bool },
    PlayerPosition { x: f64, y: f64, z: f64, on_ground: bool },
    PlayerLook { yaw: f32, pitch: f32, on_ground: bool },
    PlayerPositionLook { x: f64, y: f64, z: f64, yaw: f32, pitch: f32, on_ground: bool },
    PluginMessage { channel: String, data: Vec<u8> },
    HeldItemChange { slot: i16 },
    CloseWindow { window_id: i8 },
    UpdateSign { position: BlockPos, lines: [String; 4] },
    TabComplete { text: String, target: Option<BlockPos> },
    // -- Remaining 1.8.9 serverbound play packets ---------------------------
    /// `0x02` Use Entity.
    UseEntity { target: i32, action: UseEntityAction },
    /// `0x07` Player Digging: status 0..=6 (start, cancel, finish, drop stack,
    /// drop item, shoot arrow / finish eating, swap hand), block, face 0..=5.
    PlayerDigging { status: i32, position: BlockPos, face: u8 },
    /// `0x08` Player Block Placement. The 1.8.9 "use item" (right click in air)
    /// is this packet with position `(-1, -1, -1)` and face [`USE_ITEM_FACE`].
    PlayerBlockPlacement { position: BlockPos, face: i8, item: Option<Slot>, cursor: [u8; 3] },
    /// `0x0A` Animation: 0 swing arm, 1 damage, 2 leave bed, 3 eat, 4 critical,
    /// 5 magic critical.
    Animation { animation: u8 },
    /// `0x0B` Entity Action: action 0 crouch, 1 uncrouch, 2 leave bed, 3 start
    /// sprinting, 4 stop sprinting.
    EntityAction { entity_id: i32, action: i32, jump_boost: i32 },
    /// `0x0C` Steer Vehicle: sideways and forward in -1..=1, flags 0x1 jump,
    /// 0x2 unmount.
    SteerVehicle { sideways: f32, forward: f32, flags: u8 },
    /// `0x0E` Click Window: mode 0 click, 1 shift click, 2 number key, 3 middle
    /// click, 4 drop, 5 drag, 6 double click.
    ClickWindow { window_id: u8, slot: i16, button: i8, action_number: i16, mode: i8, item: Option<Slot> },
    /// `0x0F` Confirm Transaction.
    ConfirmTransaction { window_id: i8, action_number: i16, accepted: bool },
    /// `0x10` Creative Inventory Action: slot -1 drops the item.
    CreativeInventoryAction { slot: i16, item: Option<Slot> },
    /// `0x11` Enchant Item.
    EnchantItem { window_id: i8, enchantment: i8 },
    /// `0x13` Player Abilities.
    PlayerAbilities { flags: u8, flying_speed: f32, walking_speed: f32 },
    /// `0x15` Client Settings. `chat_mode` 0 enabled, 1 commands only, 2 hidden.
    ClientSettings { locale: String, view_distance: i8, chat_mode: u8, chat_colors: bool, skin_parts: u8 },
    /// `0x16` Client Status: 0 respawn, 1 request stats, 2 open inventory.
    ClientStatus { action: i32 },
    /// `0x18` Spectate: the teleport target player's UUID.
    Spectate { target: [u8; 16] },
    /// `0x19` Resource Pack Status: result 0 loaded, 1 declined, 2 failed
    /// download, 3 accepted.
    ResourcePackStatus { hash: String, result: i32 },
    /// An id this module does not model, payload intact.
    Unknown { id: i32, payload: Vec<u8> },
}

impl ServerboundPacket {
    /// The 1.8.9 wire id.
    pub fn id(&self) -> i32 {
        match self {
            Self::KeepAlive { .. } => 0x00,
            Self::Chat { .. } => 0x01,
            Self::Player { .. } => 0x03,
            Self::PlayerPosition { .. } => 0x04,
            Self::PlayerLook { .. } => 0x05,
            Self::PlayerPositionLook { .. } => 0x06,
            Self::PluginMessage { .. } => 0x17,
            Self::HeldItemChange { .. } => 0x09,
            Self::CloseWindow { .. } => 0x0D,
            Self::UpdateSign { .. } => 0x12,
            Self::TabComplete { .. } => 0x14,
            Self::UseEntity { .. } => 0x02,
            Self::PlayerDigging { .. } => 0x07,
            Self::PlayerBlockPlacement { .. } => 0x08,
            Self::Animation { .. } => 0x0A,
            Self::EntityAction { .. } => 0x0B,
            Self::SteerVehicle { .. } => 0x0C,
            Self::ClickWindow { .. } => 0x0E,
            Self::ConfirmTransaction { .. } => 0x0F,
            Self::CreativeInventoryAction { .. } => 0x10,
            Self::EnchantItem { .. } => 0x11,
            Self::PlayerAbilities { .. } => 0x13,
            Self::ClientSettings { .. } => 0x15,
            Self::ClientStatus { .. } => 0x16,
            Self::Spectate { .. } => 0x18,
            Self::ResourcePackStatus { .. } => 0x19,
            Self::Unknown { id, .. } => *id,
        }
    }

    pub fn encode(&self) -> Result<Vec<u8>, PlayError> {
        let mut w = Writer::new();
        match self {
            Self::KeepAlive { id } => w.write_int(*id),
            Self::Chat { message } => {
                check_string("chat message", message, MAX_CHAT_CHARS)?;
                w.write_string(message);
            }
            Self::Player { on_ground } => w.write_bool(*on_ground),
            Self::PlayerPosition { x, y, z, on_ground } => {
                w.write_double(*x);
                w.write_double(*y);
                w.write_double(*z);
                w.write_bool(*on_ground);
            }
            Self::PlayerLook { yaw, pitch, on_ground } => {
                w.write_float(*yaw);
                w.write_float(*pitch);
                w.write_bool(*on_ground);
            }
            Self::PlayerPositionLook { x, y, z, yaw, pitch, on_ground } => {
                w.write_double(*x);
                w.write_double(*y);
                w.write_double(*z);
                w.write_float(*yaw);
                w.write_float(*pitch);
                w.write_bool(*on_ground);
            }
            Self::PluginMessage { channel, data } => {
                check_string("channel", channel, MAX_CHANNEL_CHARS)?;
                if data.len() > MAX_SERVERBOUND_PLUGIN_DATA {
                    return Err(PlayError::CountTooLarge {
                        field: "plugin message data",
                        count: data.len(),
                        max: MAX_SERVERBOUND_PLUGIN_DATA,
                    });
                }
                w.write_string(channel);
                w.write_short(data.len() as i16);
                w.write_bytes(data);
            }
            Self::HeldItemChange { slot } => { w.write_short(*slot); }
            Self::CloseWindow { window_id } => { w.write_u8(*window_id as u8); }
            Self::UpdateSign { position, lines } => {
                w.write_position(*position);
                for l in lines { check_string("sign line", l, 100)?; w.write_string(l); }
            }
            Self::TabComplete { text, target } => {
                check_string("tab complete", text, MAX_CHAT_CHARS)?;
                w.write_string(text);
                let has = target.is_some();
                w.write_bool(has);
                if let Some(pos) = target { w.write_position(*pos); }
            }
            Self::UseEntity { target, action } => {
                w.write_varint(*target);
                w.write_varint(action.id());
                if let UseEntityAction::InteractAt { x, y, z } = action {
                    w.write_float(*x);
                    w.write_float(*y);
                    w.write_float(*z);
                }
            }
            Self::PlayerDigging { status, position, face } => {
                w.write_varint(*status);
                w.write_position(*position);
                w.write_u8(*face);
            }
            Self::PlayerBlockPlacement { position, face, item, cursor } => {
                w.write_position(*position);
                w.write_u8(*face as u8);
                w.write_slot(item.as_ref());
                for value in cursor {
                    w.write_u8(*value);
                }
            }
            Self::Animation { animation } => w.write_u8(*animation),
            Self::EntityAction { entity_id, action, jump_boost } => {
                w.write_varint(*entity_id);
                w.write_varint(*action);
                w.write_varint(*jump_boost);
            }
            Self::SteerVehicle { sideways, forward, flags } => {
                w.write_float(*sideways);
                w.write_float(*forward);
                w.write_u8(*flags);
            }
            Self::ClickWindow { window_id, slot, button, action_number, mode, item } => {
                w.write_u8(*window_id);
                w.write_short(*slot);
                w.write_u8(*button as u8);
                w.write_short(*action_number);
                w.write_u8(*mode as u8);
                w.write_slot(item.as_ref());
            }
            Self::ConfirmTransaction { window_id, action_number, accepted } => {
                w.write_u8(*window_id as u8);
                w.write_short(*action_number);
                w.write_bool(*accepted);
            }
            Self::CreativeInventoryAction { slot, item } => {
                w.write_short(*slot);
                w.write_slot(item.as_ref());
            }
            Self::EnchantItem { window_id, enchantment } => {
                w.write_u8(*window_id as u8);
                w.write_u8(*enchantment as u8);
            }
            Self::PlayerAbilities { flags, flying_speed, walking_speed } => {
                w.write_u8(*flags);
                w.write_float(*flying_speed);
                w.write_float(*walking_speed);
            }
            Self::ClientSettings { locale, view_distance, chat_mode, chat_colors, skin_parts } => {
                check_string("locale", locale, MAX_LOCALE_CHARS)?;
                w.write_string(locale);
                w.write_u8(*view_distance as u8);
                w.write_u8(*chat_mode);
                w.write_bool(*chat_colors);
                w.write_u8(*skin_parts);
            }
            Self::ClientStatus { action } => w.write_varint(*action),
            Self::Spectate { target } => w.write_uuid(target),
            Self::ResourcePackStatus { hash, result } => {
                check_string("resource pack hash", hash, MAX_RESOURCE_HASH_CHARS)?;
                w.write_string(hash);
                w.write_varint(*result);
            }
            Self::Unknown { payload, .. } => w.write_bytes(payload),
        }
        Ok(w.into_inner())
    }

    /// Decode one play packet. Ids this module does not model become
    /// [`ServerboundPacket::Unknown`]; known ids with malformed payloads fail.
    pub fn decode(id: i32, payload: &[u8]) -> Result<Self, PlayError> {
        let mut c = Cursor::new(payload);
        let packet = match id {
            0x00 => Self::KeepAlive { id: c.read_int()? },
            0x01 => Self::Chat { message: c.read_string(MAX_CHAT_CHARS)? },
            0x03 => Self::Player { on_ground: c.read_bool()? },
            0x04 => Self::PlayerPosition {
                x: c.read_double()?,
                y: c.read_double()?,
                z: c.read_double()?,
                on_ground: c.read_bool()?,
            },
            0x05 => Self::PlayerLook {
                yaw: c.read_float()?,
                pitch: c.read_float()?,
                on_ground: c.read_bool()?,
            },
            0x06 => Self::PlayerPositionLook {
                x: c.read_double()?,
                y: c.read_double()?,
                z: c.read_double()?,
                yaw: c.read_float()?,
                pitch: c.read_float()?,
                on_ground: c.read_bool()?,
            },
            0x17 => {
                let channel = c.read_string(MAX_CHANNEL_CHARS)?;
                let len = c.read_short()?;
                if len < 0 {
                    return Err(PlayError::Cursor(CursorError::NegativeLength(i32::from(len))));
                }
                let data = c.read_bytes(len as usize)?.to_vec();
                Self::PluginMessage { channel, data }
            }
            0x09 => Self::HeldItemChange { slot: c.read_short()? },
            0x0D => Self::CloseWindow { window_id: c.read_u8()? as i8 },
            0x12 => {
                let position = c.read_position()?;
                let mut lines = [String::new(), String::new(), String::new(), String::new()];
                for line in &mut lines { *line = c.read_string(100)?; }
                Self::UpdateSign { position, lines }
            }
            0x14 => {
                let text = c.read_string(MAX_CHAT_CHARS)?;
                let has = c.read_bool()?;
                let target = if has { Some(c.read_position()?) } else { None };
                Self::TabComplete { text, target }
            }
            0x02 => {
                let target = c.read_varint()?;
                let action = match c.read_varint()? {
                    0 => UseEntityAction::Interact,
                    1 => UseEntityAction::Attack,
                    2 => UseEntityAction::InteractAt {
                        x: c.read_float()?,
                        y: c.read_float()?,
                        z: c.read_float()?,
                    },
                    other => return Err(PlayError::InvalidUseEntityAction(other)),
                };
                Self::UseEntity { target, action }
            }
            0x07 => Self::PlayerDigging {
                status: c.read_varint()?,
                position: c.read_position()?,
                face: c.read_u8()?,
            },
            0x08 => Self::PlayerBlockPlacement {
                position: c.read_position()?,
                face: c.read_u8()? as i8,
                item: c.read_slot()?,
                cursor: [c.read_u8()?, c.read_u8()?, c.read_u8()?],
            },
            0x0A => Self::Animation {
                animation: c.read_u8()?,
            },
            0x0B => Self::EntityAction {
                entity_id: c.read_varint()?,
                action: c.read_varint()?,
                jump_boost: c.read_varint()?,
            },
            0x0C => Self::SteerVehicle {
                sideways: c.read_float()?,
                forward: c.read_float()?,
                flags: c.read_u8()?,
            },
            0x0E => Self::ClickWindow {
                window_id: c.read_u8()?,
                slot: c.read_short()?,
                button: c.read_u8()? as i8,
                action_number: c.read_short()?,
                mode: c.read_u8()? as i8,
                item: c.read_slot()?,
            },
            0x0F => Self::ConfirmTransaction {
                window_id: c.read_u8()? as i8,
                action_number: c.read_short()?,
                accepted: c.read_bool()?,
            },
            0x10 => Self::CreativeInventoryAction {
                slot: c.read_short()?,
                item: c.read_slot()?,
            },
            0x11 => Self::EnchantItem {
                window_id: c.read_u8()? as i8,
                enchantment: c.read_u8()? as i8,
            },
            0x13 => Self::PlayerAbilities {
                flags: c.read_u8()?,
                flying_speed: c.read_float()?,
                walking_speed: c.read_float()?,
            },
            0x15 => Self::ClientSettings {
                locale: c.read_string(MAX_LOCALE_CHARS)?,
                view_distance: c.read_u8()? as i8,
                chat_mode: c.read_u8()?,
                chat_colors: c.read_bool()?,
                skin_parts: c.read_u8()?,
            },
            0x16 => Self::ClientStatus {
                action: c.read_varint()?,
            },
            0x18 => Self::Spectate {
                target: c.read_uuid()?,
            },
            0x19 => Self::ResourcePackStatus {
                hash: c.read_string(MAX_RESOURCE_HASH_CHARS)?,
                result: c.read_varint()?,
            },
            _ => Self::Unknown { id, payload: payload.to_vec() },
        };
        Ok(packet)
    }

    pub fn encode_frame(&self, codec: &FrameCodec) -> Result<Vec<u8>, PlayError> {
        Ok(codec.encode(self.id(), &self.encode()?)?)
    }

    pub fn decode_frame(codec: &FrameCodec, bytes: &[u8]) -> Result<Self, PlayError> {
        let frame = codec.decode(bytes)?;
        Self::decode(frame.id, &frame.payload)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::packet::{Direction, State};
    use crate::registry;

    fn section(seed: u8, sky_light: bool) -> ChunkSection {
        ChunkSection {
            blocks: (0..CHUNK_SECTION_BLOCKS)
                .map(|index| ((index as u16) << 4 | u16::from(seed)) & 0x0FFF)
                .collect(),
            metadata: vec![seed; 2048],
            block_light: vec![seed.wrapping_add(1); 2048],
            sky_light: sky_light.then(|| vec![seed.wrapping_add(2); 2048]),
        }
    }

    fn column(x: i32, z: i32, mask: u16, sky_light: bool) -> ChunkColumn {
        let sections = (0..16u8)
            .filter(|index| mask & (1 << index) != 0)
            .map(|index| (index, section(index, sky_light)))
            .collect();
        ChunkColumn {
            x,
            z,
            primary_bit_mask: mask,
            ground_up: true,
            sections,
            biomes: Some([7u8; 256]),
        }
    }

    fn metadata() -> Vec<MetadataEntry> {
        vec![
            MetadataEntry { index: 0, value: MetadataValue::Byte(3) },
            MetadataEntry { index: 1, value: MetadataValue::Short(-2) },
            MetadataEntry { index: 2, value: MetadataValue::Int(70_000) },
            MetadataEntry { index: 3, value: MetadataValue::Float(1.5) },
            MetadataEntry { index: 4, value: MetadataValue::String("hi".into()) },
            MetadataEntry {
                index: 5,
                value: MetadataValue::Slot(Some(Slot { id: 5, count: 2, damage: 1, nbt: None })),
            },
            MetadataEntry { index: 6, value: MetadataValue::Vector3i { x: 1, y: -2, z: 3 } },
            MetadataEntry { index: 7, value: MetadataValue::Rotation { x: 0.5, y: -0.5, z: 90.0 } },
        ]
    }

    fn clientbound_samples() -> Vec<ClientboundPacket> {
        let mut chunk_column = column(1, -2, 0b1010_0000_0000_0101, true);
        chunk_column.ground_up = true;
        let chunk = ChunkData::from_column(&chunk_column, true).unwrap();
        vec![
            ClientboundPacket::KeepAlive { id: -1 },
            ClientboundPacket::JoinGame(JoinGame {
                entity_id: 42,
                gamemode: 1,
                dimension: -1,
                difficulty: 2,
                max_players: 20,
                level_type: "default".into(),
                reduced_debug_info: true,
            }),
            ClientboundPacket::Chat { json: "{\"text\":\"hi\"}".into(), position: ChatPosition::ActionBar },
            ClientboundPacket::Respawn(Respawn {
                dimension: 0,
                difficulty: 1,
                gamemode: 0,
                level_type: "flat".into(),
            }),
            ClientboundPacket::PlayerPositionLook {
                x: 8.5,
                y: 64.0,
                z: -8.25,
                yaw: 90.0,
                pitch: -10.5,
                flags: 0x1F,
            },
            ClientboundPacket::SpawnPlayer(SpawnPlayer {
                entity_id: 7,
                uuid: [0xAB; 16],
                position: [1.0, 2.5, -3.25],
                yaw: -1,
                pitch: 2,
                current_item: 276,
                metadata: metadata(),
            }),
            ClientboundPacket::SpawnObject(SpawnObject {
                entity_id: 8,
                kind: 60,
                position: [0.0, -1.0, 1.0],
                pitch: 3,
                yaw: -4,
                object_data: 1,
                velocity: [1, -2, 3],
            }),
            ClientboundPacket::SpawnObject(SpawnObject {
                entity_id: 9,
                kind: 1,
                position: [0.0, 0.0, 0.0],
                pitch: 0,
                yaw: 0,
                object_data: 0,
                velocity: [0; 3],
            }),
            ClientboundPacket::SpawnMob(SpawnMob {
                entity_id: 10,
                kind: 90,
                position: [10.0, 20.0, 30.0],
                yaw: 1,
                pitch: 2,
                head_pitch: 3,
                velocity: [4, 5, 6],
                metadata: metadata(),
            }),
            ClientboundPacket::EntityVelocity { entity_id: 11, velocity: [-1, 0, 1] },
            ClientboundPacket::DestroyEntities { entity_ids: vec![1, 2, 300] },
            ClientboundPacket::Entity { entity_id: 12 },
            ClientboundPacket::EntityRelativeMove { entity_id: 13, delta: [1, -1, 2], on_ground: true },
            ClientboundPacket::EntityLook { entity_id: 14, yaw: -1, pitch: 2, on_ground: false },
            ClientboundPacket::EntityLookAndRelativeMove {
                entity_id: 15,
                delta: [1, 2, 3],
                yaw: 4,
                pitch: 5,
                on_ground: true,
            },
            ClientboundPacket::EntityTeleport {
                entity_id: 16,
                position: [1.0, -2.5, 3.25],
                yaw: 6,
                pitch: -7,
                on_ground: false,
            },
            ClientboundPacket::ChunkData(chunk),
            ClientboundPacket::MapChunkBulk(MapChunkBulk {
                sky_light_sent: true,
                columns: vec![column(1, 2, 0b11, true), column(-3, 4, 0b1000_0000_0000_0000, true)],
            }),
            ClientboundPacket::MapChunkBulk(MapChunkBulk {
                sky_light_sent: false,
                columns: vec![column(0, 0, 0b1, false)],
            }),
            ClientboundPacket::PluginMessage { channel: "MC|Brand".into(), data: b"vanilla".to_vec() },
            ClientboundPacket::Disconnect { json: "{\"text\":\"bye\"}".into() },
            ClientboundPacket::BlockChange { position: BlockPos::new(1, 2, 3), block_state: 5 },
            ClientboundPacket::SpawnPosition { position: BlockPos::new(0, 64, -16) },
            ClientboundPacket::CollectItem { collected_entity_id: 40, collector_entity_id: 41 },
            ClientboundPacket::UpdateBlockEntity {
                position: BlockPos::new(-1, 70, 2),
                action: 1,
                nbt: vec![0x0a, 0x00, 0x00, 0x00],
            },
            ClientboundPacket::OpenSignEditor { position: BlockPos::new(3, 65, -3) },
            ClientboundPacket::Unknown { id: 0x4A, payload: vec![1, 2, 3] },
            ClientboundPacket::Animation { entity_id: 17, animation: 3 },
            ClientboundPacket::SpawnPainting(SpawnPainting {
                entity_id: 18,
                title: "Kebab".into(),
                position: BlockPos::new(-10, 64, 20),
                direction: 2,
            }),
            ClientboundPacket::EntityHeadLook { entity_id: 19, head_yaw: -90 },
            ClientboundPacket::EntityStatus { entity_id: 20, status: 3 },
            ClientboundPacket::EntityMetadata { entity_id: 21, metadata: metadata() },
            ClientboundPacket::EntityEffect {
                entity_id: 22,
                effect_id: 1,
                amplifier: 2,
                duration: 600,
                hide_particles: false,
            },
            ClientboundPacket::RemoveEntityEffect { entity_id: 22, effect_id: 1 },
            ClientboundPacket::BlockAction {
                position: BlockPos::new(1, 2, 3),
                data1: 1,
                data2: 0,
                block_type: 54,
            },
            ClientboundPacket::BlockBreakAnimation {
                entity_id: 23,
                position: BlockPos::new(4, 5, 6),
                destroy_stage: 7,
            },
            ClientboundPacket::Particle(Particle {
                particle_id: 37,
                long_distance: true,
                x: 1.0,
                y: 2.0,
                z: 3.0,
                offset: [0.5, -0.5, 0.25],
                speed: 0.1,
                count: 2,
                data: vec![1, 2],
            }),
            ClientboundPacket::Particle(Particle {
                particle_id: 11,
                long_distance: false,
                x: 0.0,
                y: 0.0,
                z: 0.0,
                offset: [0.0; 3],
                speed: 0.0,
                count: 0,
                data: Vec::new(),
            }),
            ClientboundPacket::ChangeGameState { reason: 1, value: 0.0 },
            ClientboundPacket::SpawnGlobalEntity {
                entity_id: 24,
                kind: 1,
                position: [32, 2048, -96],
            },
            ClientboundPacket::SetSlot {
                window_id: 0,
                slot: 36,
                item: Some(Slot { id: 276, count: 1, damage: 0, nbt: None }),
            },
            ClientboundPacket::SetSlot { window_id: -1, slot: 5, item: None },
            ClientboundPacket::WindowProperty { window_id: 1, property: 0, value: 3 },
            ClientboundPacket::ConfirmTransaction { window_id: 1, action_number: 7, accepted: false },
            ClientboundPacket::PlayerAbilities { flags: 0x0F, flying_speed: 0.05, walking_speed: 0.1 },
            ClientboundPacket::ServerDifficulty { difficulty: 2 },
            ClientboundPacket::CombatEvent(CombatEvent::EnterCombat),
            ClientboundPacket::CombatEvent(CombatEvent::EndCombat { duration: 20, entity_id: 30 }),
            ClientboundPacket::CombatEvent(CombatEvent::EntityDead {
                player_id: 31,
                entity_id: 32,
                message: "{\"text\":\"slain\"}".into(),
            }),
            ClientboundPacket::WorldBorder(WorldBorder::SetSize { diameter: 29_999_984.0 }),
            ClientboundPacket::WorldBorder(WorldBorder::LerpSize {
                old_diameter: 1.0,
                new_diameter: 2.0,
                speed: 1000,
            }),
            ClientboundPacket::WorldBorder(WorldBorder::SetCenter { x: 0.5, z: -0.5 }),
            ClientboundPacket::WorldBorder(WorldBorder::Initialize {
                x: 0.0,
                z: 0.0,
                old_diameter: 10.0,
                new_diameter: 20.0,
                speed: 0,
                portal_teleport_boundary: 29_999_984,
                warning_time: 15,
                warning_blocks: 5,
            }),
            ClientboundPacket::WorldBorder(WorldBorder::SetWarningTime { warning_time: 10 }),
            ClientboundPacket::WorldBorder(WorldBorder::SetWarningBlocks { warning_blocks: 4 }),
            ClientboundPacket::Title(Title::Title { text: "{\"text\":\"hi\"}".into() }),
            ClientboundPacket::Title(Title::Subtitle { text: "{\"text\":\"sub\"}".into() }),
            ClientboundPacket::Title(Title::Times { fade_in: 10, stay: 70, fade_out: 20 }),
            ClientboundPacket::Title(Title::Hide),
            ClientboundPacket::Title(Title::Reset),
            ClientboundPacket::SetCompression { threshold: 256 },
            ClientboundPacket::PlayerListHeaderFooter {
                header: "{\"text\":\"h\"}".into(),
                footer: "{\"text\":\"f\"}".into(),
            },
            ClientboundPacket::ResourcePackSend {
                url: "https://example.invalid/pack.zip".into(),
                hash: "0123456789abcdef0123456789abcdef01234567".into(),
            },
            ClientboundPacket::UpdateEntityNbt { entity_id: 25, nbt: vec![0] },
            ClientboundPacket::TimeUpdate { total_world_time: 1, world_time: 6000 },
            ClientboundPacket::UpdateHealth { health: 20.0, food: 20, saturation: 5.0 },
            ClientboundPacket::HeldItemChange { slot: 8 },
            ClientboundPacket::SpawnExperienceOrb { entity_id: 28, position: [1.5, 2.0, -0.5], count: 3 },
            ClientboundPacket::AttachEntity { attached_entity_id: 30, holding_entity_id: 29 },
            ClientboundPacket::SetExperience { experience_bar: 0.5, level: 10, total_experience: 500 },
            ClientboundPacket::EntityProperties {
                entity_id: 31,
                properties: vec![EntityProperty {
                    key: "generic.maxHealth".into(),
                    value: 20.0,
                    modifiers: vec![PropertyModifier { uuid: [0x22; 16], amount: 2.0, operation: 0 }],
                }],
            },
            ClientboundPacket::Explosion {
                x: 1.0,
                y: 2.0,
                z: 3.0,
                radius: 4.0,
                records: vec![ExplosionRecord { x: -1, y: 2, z: -3 }],
                player_motion_x: 0.5,
                player_motion_y: 0.0,
                player_motion_z: -0.5,
            },
            ClientboundPacket::Camera { entity_id: 32 },
            ClientboundPacket::UseBed { entity_id: 26, bed_position: BlockPos::new(7, 63, -7) },
            ClientboundPacket::EntityEquipment {
                entity_id: 27,
                slot: 4,
                item: Some(Slot { id: 276, count: 1, damage: 0, nbt: None }),
            },
            ClientboundPacket::MultiBlockChange {
                chunk_x: 2,
                chunk_z: -3,
                records: vec![
                    MultiBlockChangeRecord { horizontal_pos: (3 << 4) | 5, y: 64, block_state: 1 },
                    MultiBlockChangeRecord { horizontal_pos: 0x0F, y: 0, block_state: 159 },
                ],
            },
            ClientboundPacket::SoundEffect {
                sound_name: "random.click".into(),
                x: 1,
                y: -2,
                z: 3,
                volume: 0.5,
                pitch: 2,
            },
            // NamedSound and WorldEvent encode to the same wire form as
            // SoundEffect and Effect and decode back as those, so they are
            // encode-only aliases and cannot appear in the round-trip samples.
            ClientboundPacket::Effect {
                effect_id: 1000,
                position: BlockPos::new(-1, -2, -3),
                data: 5,
                global: false,
            },
            ClientboundPacket::OpenWindow {
                window_id: 2,
                window_type: "minecraft:chest".into(),
                window_title: "{\"text\":\"Chest\"}".into(),
                slot_count: 27,
                entity_id: None,
            },
            ClientboundPacket::OpenWindow {
                window_id: 3,
                window_type: "EntityHorse".into(),
                window_title: "{\"text\":\"Horse\"}".into(),
                slot_count: 2,
                entity_id: Some(99),
            },
            ClientboundPacket::CloseWindow { window_id: 2 },
            ClientboundPacket::WindowItems {
                window_id: 2,
                items: vec![None, Some(Slot { id: 1, count: 64, damage: 0, nbt: None })],
            },
            ClientboundPacket::Statistics {
                entries: vec![("stat.mineBlock".into(), 3), ("stat.walkOneCm".into(), 1200)],
            },
            ClientboundPacket::TabComplete { matches: vec!["alpha".into(), "beta".into()] },
            ClientboundPacket::UpdateSign {
                position: BlockPos::new(4, 5, 6),
                lines: ["one".into(), "two".into(), "three".into(), "four".into()],
            },
            ClientboundPacket::Map {
                map_id: 3,
                scale: 2,
                icons: vec![MapIcon { icon_type: 1, x: -10, z: 20, rotation: 3 }],
                columns: 2,
                rows: 1,
                x: 4,
                z: 5,
                data: vec![0xAB, 0xCD],
            },
            ClientboundPacket::ScoreboardObjective {
                name: "obj".into(),
                display_name: "Objective".into(),
                action: 0,
                render_type: "integer".into(),
            },
            ClientboundPacket::UpdateScore {
                player_name: "steve".into(),
                action: 0,
                objective_name: "obj".into(),
                value: 5,
            },
            ClientboundPacket::DisplayScoreboard { position: 1, objective_name: "obj".into() },
            ClientboundPacket::Teams {
                name: "team".into(),
                mode: 0,
                display_name: "Team".into(),
                prefix: "[".into(),
                suffix: "]".into(),
                friendly_fire: 1,
                name_tag_visibility: "always".into(),
                color: 2,
                players: vec!["steve".into()],
            },
            ClientboundPacket::PlayerListItem {
                action: 0,
                entries: vec![PlayerListItemEntry {
                    uuid: [0x11; 16],
                    name: Some("steve".into()),
                    properties: vec![("textures".into(), "value".into(), Some("sig".into()))],
                    gamemode: 1,
                    ping: 50,
                    display_name: Some("{\"text\":\"Steve\"}".into()),
                }],
            },
            ClientboundPacket::PlayerListItem {
                action: 1,
                entries: vec![PlayerListItemEntry {
                    uuid: [0x11; 16],
                    name: None,
                    properties: Vec::new(),
                    gamemode: 2,
                    ping: 0,
                    display_name: None,
                }],
            },
        ]
    }

    fn serverbound_samples() -> Vec<ServerboundPacket> {
        vec![
            ServerboundPacket::KeepAlive { id: 12345 },
            ServerboundPacket::Chat { message: "hello".into() },
            ServerboundPacket::Player { on_ground: true },
            ServerboundPacket::PlayerPosition { x: 1.5, y: 64.0, z: -1.5, on_ground: false },
            ServerboundPacket::PlayerLook { yaw: 90.0, pitch: -90.0, on_ground: true },
            ServerboundPacket::PlayerPositionLook {
                x: 1.0,
                y: 2.0,
                z: 3.0,
                yaw: 4.0,
                pitch: 5.0,
                on_ground: false,
            },
            ServerboundPacket::PluginMessage { channel: "REGISTER".into(), data: b"lunarclient:pm\0".to_vec() },
            ServerboundPacket::HeldItemChange { slot: 2 },
            // 0x1A not modelled serverbound, so it stays intact as Unknown.
            ServerboundPacket::Unknown { id: 0x1A, payload: vec![9, 8, 7] },
            ServerboundPacket::UseEntity { target: 5, action: UseEntityAction::Interact },
            ServerboundPacket::UseEntity { target: 6, action: UseEntityAction::Attack },
            ServerboundPacket::UseEntity {
                target: 7,
                action: UseEntityAction::InteractAt { x: 1.0, y: 2.0, z: 3.0 },
            },
            ServerboundPacket::PlayerDigging { status: 0, position: BlockPos::new(1, 64, -1), face: 1 },
            ServerboundPacket::PlayerBlockPlacement {
                position: BlockPos::new(1, 64, -1),
                face: 1,
                item: Some(Slot { id: 1, count: 64, damage: 0, nbt: None }),
                cursor: [8, 16, 8],
            },
            ServerboundPacket::PlayerBlockPlacement {
                position: BlockPos::new(-1, -1, -1),
                face: USE_ITEM_FACE,
                item: None,
                cursor: [0, 0, 0],
            },
            ServerboundPacket::Animation { animation: 0 },
            ServerboundPacket::EntityAction { entity_id: 8, action: 1, jump_boost: 0 },
            ServerboundPacket::SteerVehicle { sideways: 0.5, forward: -0.25, flags: 1 },
            ServerboundPacket::ClickWindow {
                window_id: 0,
                slot: 36,
                button: 0,
                action_number: 3,
                mode: 0,
                item: None,
            },
            ServerboundPacket::ConfirmTransaction { window_id: 0, action_number: 3, accepted: true },
            ServerboundPacket::CreativeInventoryAction { slot: -1, item: None },
            ServerboundPacket::EnchantItem { window_id: 2, enchantment: 1 },
            ServerboundPacket::PlayerAbilities { flags: 0x02, flying_speed: 0.05, walking_speed: 0.1 },
            ServerboundPacket::ClientSettings {
                locale: "en_US".into(),
                view_distance: 8,
                chat_mode: 0,
                chat_colors: true,
                skin_parts: 0x7F,
            },
            ServerboundPacket::ClientStatus { action: 0 },
            ServerboundPacket::Spectate { target: [0xCD; 16] },
            ServerboundPacket::ResourcePackStatus {
                hash: "0123456789abcdef0123456789abcdef01234567".into(),
                result: 3,
            },
            ServerboundPacket::CloseWindow { window_id: 1 },
            ServerboundPacket::UpdateSign {
                position: BlockPos::new(1, 2, 3),
                lines: ["a".into(), "b".into(), "c".into(), "d".into()],
            },
            ServerboundPacket::TabComplete { text: "he".into(), target: Some(BlockPos::new(-1, 2, -3)) },
            ServerboundPacket::TabComplete { text: "".into(), target: None },
        ]
    }

    #[test]
    fn every_clientbound_packet_round_trips() {
        for packet in clientbound_samples() {
            let payload = packet.encode().expect("encodes");
            assert_eq!(
                ClientboundPacket::decode(packet.id(), &payload),
                Ok(packet.clone()),
                "packet={packet:?}"
            );
        }
    }

    #[test]
    fn every_serverbound_packet_round_trips() {
        for packet in serverbound_samples() {
            let payload = packet.encode().expect("encodes");
            assert_eq!(
                ServerboundPacket::decode(packet.id(), &payload),
                Ok(packet.clone()),
                "packet={packet:?}"
            );
        }
    }

    #[test]
    fn typed_packet_ids_match_the_registry() {
        // Every play id in both directions is sampled, so a variant wired to the
        // wrong id shows up as one id carrying two registry names.
        let mut clientbound_names = std::collections::BTreeMap::new();
        let mut clientbound_ids = std::collections::BTreeSet::new();
        for packet in clientbound_samples() {
            if matches!(packet, ClientboundPacket::Unknown { .. }) {
                continue;
            }
            let id = packet.id();
            let kind = registry::lookup(State::Play, Direction::Clientbound, id)
                .unwrap_or_else(|| panic!("id {id:#04x} missing from registry"));
            let first = *clientbound_names.entry(id).or_insert(kind.name);
            assert_eq!(first, kind.name, "id {id:#04x} has two registry names");
            clientbound_ids.insert(id);
        }
        assert_eq!(
            clientbound_ids,
            (0..=0x49).collect(),
            "every clientbound play id must be sampled"
        );

        let mut serverbound_names = std::collections::BTreeMap::new();
        let mut serverbound_ids = std::collections::BTreeSet::new();
        for packet in serverbound_samples() {
            if matches!(packet, ServerboundPacket::Unknown { .. }) {
                continue;
            }
            let id = packet.id();
            let kind = registry::lookup(State::Play, Direction::Serverbound, id)
                .unwrap_or_else(|| panic!("id {id:#04x} missing from registry"));
            let first = *serverbound_names.entry(id).or_insert(kind.name);
            assert_eq!(first, kind.name, "id {id:#04x} has two registry names");
            serverbound_ids.insert(id);
        }
        assert_eq!(
            serverbound_ids,
            (0..=0x19).collect(),
            "every serverbound play id must be sampled"
        );
    }

    #[test]
    fn golden_wire_bytes() {
        assert_eq!(
            ClientboundPacket::KeepAlive { id: 42 }.encode().unwrap(),
            [0, 0, 0, 42]
        );
        assert_eq!(
            ClientboundPacket::Chat { json: "{}".into(), position: ChatPosition::System }
                .encode()
                .unwrap(),
            [0x02, b'{', b'}', 0x01]
        );
        assert_eq!(
            ServerboundPacket::PlayerPositionLook {
                x: 1.0,
                y: 2.0,
                z: 3.0,
                yaw: 4.0,
                pitch: 5.0,
                on_ground: true,
            }
            .encode()
            .unwrap(),
            [
                0x3f, 0xf0, 0, 0, 0, 0, 0, 0, // 1.0
                0x40, 0, 0, 0, 0, 0, 0, 0, // 2.0
                0x40, 0x08, 0, 0, 0, 0, 0, 0, // 3.0
                0x40, 0x80, 0, 0, // 4.0
                0x40, 0xa0, 0, 0, // 5.0
                0x01,
            ]
        );
        // Serverbound plugin messages carry their own short length...
        assert_eq!(
            ServerboundPacket::PluginMessage { channel: "a".into(), data: vec![1, 2] }
                .encode()
                .unwrap(),
            [1, b'a', 0, 2, 1, 2]
        );
        // ...while clientbound ones run to the end of the packet.
        assert_eq!(
            ClientboundPacket::PluginMessage { channel: "a".into(), data: vec![1, 2] }
                .encode()
                .unwrap(),
            [1, b'a', 1, 2]
        );
    }

    #[test]
    fn remaining_packet_golden_bytes() {
        // Animation 0x0B: VarInt entity id, unsigned byte animation.
        assert_eq!(
            ClientboundPacket::Animation { entity_id: 1, animation: 2 }.encode().unwrap(),
            [0x01, 0x02]
        );
        // Entity Head Look 0x19.
        assert_eq!(
            ClientboundPacket::EntityHeadLook { entity_id: 1, head_yaw: -1 }.encode().unwrap(),
            [0x01, 0xff]
        );
        // Entity Status 0x1A: a plain Int entity id in 1.8.9.
        assert_eq!(
            ClientboundPacket::EntityStatus { entity_id: 1, status: 3 }.encode().unwrap(),
            [0, 0, 0, 1, 0x03]
        );
        // Entity Metadata 0x1C: index 1, type 0, byte 7, terminator.
        assert_eq!(
            ClientboundPacket::EntityMetadata {
                entity_id: 5,
                metadata: vec![MetadataEntry { index: 1, value: MetadataValue::Byte(7) }],
            }
            .encode()
            .unwrap(),
            [0x05, 0x20, 0x07, 0x7f]
        );
        // Entity Effect 0x1D: VarInt id, byte effect, byte amplifier, VarInt
        // duration, bool hide particles.
        assert_eq!(
            ClientboundPacket::EntityEffect {
                entity_id: 1,
                effect_id: 2,
                amplifier: 3,
                duration: 300,
                hide_particles: true,
            }
            .encode()
            .unwrap(),
            [0x01, 0x02, 0x03, 0xac, 0x02, 0x01]
        );
        // Remove Entity Effect 0x1E.
        assert_eq!(
            ClientboundPacket::RemoveEntityEffect { entity_id: 5, effect_id: 2 }.encode().unwrap(),
            [0x05, 0x02]
        );
        // Block Action 0x24: Position, two bytes, VarInt block type.
        assert_eq!(
            ClientboundPacket::BlockAction {
                position: BlockPos::new(0, 0, 0),
                data1: 1,
                data2: 2,
                block_type: 54,
            }
            .encode()
            .unwrap(),
            [0, 0, 0, 0, 0, 0, 0, 0, 0x01, 0x02, 0x36]
        );
        // Block Break Animation 0x25: VarInt id, Position, byte stage.
        assert_eq!(
            ClientboundPacket::BlockBreakAnimation {
                entity_id: 1,
                position: BlockPos::new(0, 0, 0),
                destroy_stage: 4,
            }
            .encode()
            .unwrap(),
            [0x01, 0, 0, 0, 0, 0, 0, 0, 0, 0x04]
        );
        // Change Game State 0x2B: reason byte, float value.
        assert_eq!(
            ClientboundPacket::ChangeGameState { reason: 1, value: 0.0 }.encode().unwrap(),
            [0x01, 0, 0, 0, 0]
        );
        // Spawn Global Entity 0x2C: VarInt id, kind, three absolute ints.
        assert_eq!(
            ClientboundPacket::SpawnGlobalEntity { entity_id: 1, kind: 1, position: [1, 2, 3] }
                .encode()
                .unwrap(),
            [0x01, 0x01, 0, 0, 0, 1, 0, 0, 0, 2, 0, 0, 0, 3]
        );
        // Player Abilities 0x39: flags byte, two floats.
        assert_eq!(
            ClientboundPacket::PlayerAbilities { flags: 0x0F, flying_speed: 0.05, walking_speed: 0.1 }
                .encode()
                .unwrap(),
            [0x0F, 0x3d, 0x4c, 0xcc, 0xcd, 0x3d, 0xcc, 0xcc, 0xcd]
        );
        // Server Difficulty 0x41.
        assert_eq!(ClientboundPacket::ServerDifficulty { difficulty: 2 }.encode().unwrap(), [0x02]);
        // Combat Event 0x42: only the event id for enter-combat, then the
        // variant's own fields.
        assert_eq!(
            ClientboundPacket::CombatEvent(CombatEvent::EnterCombat).encode().unwrap(),
            [0x00]
        );
        assert_eq!(
            ClientboundPacket::CombatEvent(CombatEvent::EndCombat { duration: 20, entity_id: 7 })
                .encode()
                .unwrap(),
            [0x01, 0x14, 0, 0, 0, 7]
        );
        // World Border 0x44: action VarInt plus its fields.
        assert_eq!(
            ClientboundPacket::WorldBorder(WorldBorder::SetWarningTime { warning_time: 20 })
                .encode()
                .unwrap(),
            [0x04, 0x14]
        );
        // Title 0x45.
        assert_eq!(
            ClientboundPacket::Title(Title::Times { fade_in: 1, stay: 2, fade_out: 3 })
                .encode()
                .unwrap(),
            [0x02, 0, 0, 0, 1, 0, 0, 0, 2, 0, 0, 0, 3]
        );
        assert_eq!(ClientboundPacket::Title(Title::Reset).encode().unwrap(), [0x04]);
        // Player List Header And Footer 0x47.
        assert_eq!(
            ClientboundPacket::PlayerListHeaderFooter { header: "h".into(), footer: "f".into() }
                .encode()
                .unwrap(),
            [0x01, b'h', 0x01, b'f']
        );
        // Window Property 0x31: window byte, two shorts.
        assert_eq!(
            ClientboundPacket::WindowProperty { window_id: 1, property: 2, value: 3 }
                .encode()
                .unwrap(),
            [0x01, 0x00, 0x02, 0x00, 0x03]
        );
        // Confirm Transaction 0x32: window byte, short action, bool.
        assert_eq!(
            ClientboundPacket::ConfirmTransaction { window_id: 1, action_number: 2, accepted: true }
                .encode()
                .unwrap(),
            [0x01, 0x00, 0x02, 0x01]
        );
        // Spawn Position 0x05 uses the packed Position.
        assert_eq!(
            ClientboundPacket::SpawnPosition { position: BlockPos::new(0, 64, 0) }.encode().unwrap(),
            [0, 0, 0, 1, 0, 0, 0, 0]
        );
        // Collect Item 0x0D: two VarInts.
        assert_eq!(
            ClientboundPacket::CollectItem { collected_entity_id: 300, collector_entity_id: 1 }
                .encode()
                .unwrap(),
            [0xac, 0x02, 0x01]
        );
        // Open Sign Editor 0x36: Position (1, 2, 3) packs to 0x4008000003.
        assert_eq!(
            ClientboundPacket::OpenSignEditor { position: BlockPos::new(1, 2, 3) }
                .encode()
                .unwrap(),
            [0x00, 0x00, 0x00, 0x40, 0x08, 0x00, 0x00, 0x03]
        );

        // Serverbound golden bytes for the remaining families.
        assert_eq!(
            ServerboundPacket::EnchantItem { window_id: 2, enchantment: 1 }.encode().unwrap(),
            [0x02, 0x01]
        );
        assert_eq!(
            ServerboundPacket::SteerVehicle { sideways: 0.5, forward: -0.25, flags: 1 }
                .encode()
                .unwrap(),
            [0x3f, 0x00, 0x00, 0x00, 0xbe, 0x80, 0x00, 0x00, 0x01]
        );
        // Right click in air is block placement at (-1,-1,-1) with face -1.
        assert_eq!(
            ServerboundPacket::PlayerBlockPlacement {
                position: BlockPos::new(-1, -1, -1),
                face: USE_ITEM_FACE,
                item: None,
                cursor: [0, 0, 0],
            }
            .encode()
            .unwrap(),
            [
                0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, // position (-1,-1,-1)
                0xff, // face
                0xff, 0xff, // empty slot
                0, 0, 0, // cursor
            ]
        );
        assert_eq!(
            ServerboundPacket::UseEntity { target: 6, action: UseEntityAction::Attack }
                .encode()
                .unwrap(),
            [0x06, 0x01]
        );
    }

    #[test]
    fn chunk_data_parses_and_rebuilds() {
        let original = column(3, -4, 0b1010_0000_0000_0101, true);
        let packet = ChunkData::from_column(&original, true).unwrap();
        let parsed = packet.column(true).unwrap();
        assert_eq!(parsed, original);
        assert_eq!(ChunkData::from_column(&parsed, true).unwrap(), packet);

        // Without sky light the same mask consumes less data.
        let no_sky = column(0, 0, 0b1, false);
        let packet = ChunkData::from_column(&no_sky, false).unwrap();
        assert_eq!(packet.column(false).unwrap(), no_sky);
        // Reading it as an overworld column runs out of bytes (fail closed).
        assert!(packet.column(true).is_err());
    }

    #[test]
    fn map_chunk_bulk_inflates_and_round_trips() {
        for sky_light_sent in [true, false] {
            let bulk = MapChunkBulk {
                sky_light_sent,
                columns: vec![
                    column(5, 6, 0b1, sky_light_sent),
                    column(-7, 8, 0b1000_0000_0000_0000, sky_light_sent),
                ],
            };
            let packet = ClientboundPacket::MapChunkBulk(bulk.clone());
            let payload = packet.encode().unwrap();
            assert_eq!(ClientboundPacket::decode(0x26, &payload), Ok(packet));
        }
    }

    #[test]
    fn hostile_lengths_fail_closed() {
        // String length beyond the 32767 cap.
        let mut payload = Vec::new();
        payload.push(0x80);
        payload.push(0x80);
        payload.push(0x02); // 32768
        payload.extend(std::iter::repeat(b'a').take(32768));
        assert!(matches!(
            ClientboundPacket::decode(0x02, &payload),
            Err(PlayError::Cursor(CursorError::StringTooLong { max: MAX_STRING_CHARS, .. }))
        ));

        // Serverbound plugin message: short length promises more than is present.
        let payload = [1, b'a', 0x00, 0x0a, 1, 2];
        assert!(matches!(
            ServerboundPacket::decode(0x17, &payload),
            Err(PlayError::Cursor(CursorError::Truncated { .. }))
        ));
        // Negative short length.
        let payload = [1, b'a', 0xff, 0xff];
        assert!(matches!(
            ServerboundPacket::decode(0x17, &payload),
            Err(PlayError::Cursor(CursorError::NegativeLength(-1)))
        ));

        // Chunk data: mask promises a section, array is empty. The envelope is
        // valid (sky light depends on the dimension, so sections parse later);
        // parsing the column is what fails.
        let mut payload = Vec::new();
        payload.extend_from_slice(&0i32.to_be_bytes());
        payload.extend_from_slice(&0i32.to_be_bytes());
        payload.push(1); // ground up
        payload.extend_from_slice(&1u16.to_be_bytes());
        payload.push(0); // zero-length data
        let chunk = match ClientboundPacket::decode(0x21, &payload) {
            Ok(ClientboundPacket::ChunkData(chunk)) => chunk,
            other => panic!("expected chunk envelope, got {other:?}"),
        };
        assert!(matches!(
            chunk.column(true),
            Err(PlayError::Cursor(CursorError::Truncated { .. }))
        ));

        // Map chunk bulk: data length past the payload.
        let mut payload = Vec::new();
        payload.extend_from_slice(&1i16.to_be_bytes());
        payload.extend_from_slice(&100i32.to_be_bytes());
        payload.push(0);
        payload.extend_from_slice(&[0u8; 4]);
        assert!(matches!(
            ClientboundPacket::decode(0x26, &payload),
            Err(PlayError::Cursor(CursorError::Truncated { .. }))
        ));

        // Map chunk bulk: a zlib bomb is cut at the packet cap.
        let bomb = deflate(&vec![0u8; MAX_PACKET_SIZE + 1]).unwrap();
        let mut payload = Vec::new();
        payload.extend_from_slice(&1i16.to_be_bytes());
        payload.extend_from_slice(&(bomb.len() as i32).to_be_bytes());
        payload.push(0);
        payload.extend_from_slice(&bomb);
        assert!(matches!(
            ClientboundPacket::decode(0x26, &payload),
            Err(PlayError::DecompressedTooLarge { max: MAX_PACKET_SIZE, .. })
        ));

        // Metadata with no terminator.
        let payload = [0x00, 0x01];
        assert!(matches!(
            ClientboundPacket::decode(0x0C, &{
                let mut bytes = Vec::new();
                bytes.extend_from_slice(&[0x07]); // entity id
                bytes.extend_from_slice(&[0u8; 16]); // uuid
                bytes.extend_from_slice(&[0u8; 12]); // fixed position
                bytes.extend_from_slice(&[0, 0, 0, 0]); // yaw, pitch, item
                bytes.extend_from_slice(&payload);
                bytes
            }),
            Err(PlayError::Cursor(CursorError::Truncated { .. }))
        ));

        // Destroy Entities with a negative count.
        let payload = [0xff, 0xff, 0xff, 0xff, 0x0f];
        assert!(matches!(
            ClientboundPacket::decode(0x13, &payload),
            Err(PlayError::Cursor(CursorError::NegativeLength(-1)))
        ));

        // Chat position outside 0..=2.
        let payload = [0x01, b'{', 0x07];
        assert!(matches!(
            ClientboundPacket::decode(0x02, &payload),
            Err(PlayError::InvalidChatPosition(7))
        ));
    }

    #[test]
    fn remaining_packets_fail_closed_on_hostile_input() {
        // Entity metadata: a header promises a short but the payload ends.
        assert!(matches!(
            ClientboundPacket::decode(0x1C, &[0x01, 0x01, 0x00]),
            Err(PlayError::Cursor(CursorError::Truncated { .. }))
        ));
        // Entity metadata: no terminator.
        assert!(matches!(
            ClientboundPacket::decode(0x1C, &[0x01, 0x00]),
            Err(PlayError::Cursor(CursorError::Truncated { .. }))
        ));
        // Entity metadata: one entry past the cap.
        let mut payload = vec![0x01];
        for _ in 0..=MAX_METADATA_ENTRIES {
            payload.extend_from_slice(&[0x00, 0x00]);
        }
        assert!(matches!(
            ClientboundPacket::decode(0x1C, &payload),
            Err(PlayError::CountTooLarge { max: MAX_METADATA_ENTRIES, .. })
        ));
        // Entity metadata on encode: an index outside 0..=31.
        assert!(matches!(
            ClientboundPacket::EntityMetadata {
                entity_id: 1,
                metadata: vec![MetadataEntry { index: 32, value: MetadataValue::Byte(0) }],
            }
            .encode(),
            Err(PlayError::MetadataIndex(32))
        ));

        // Particle: everything before the count, so the count is the hostile field.
        let particle_prefix = |count: i32, id: i32| {
            let mut bytes = Vec::new();
            bytes.extend_from_slice(&id.to_be_bytes());
            bytes.push(0); // long distance
            bytes.extend_from_slice(&[0u8; 12]); // x, y, z
            bytes.extend_from_slice(&[0u8; 12]); // offsets
            bytes.extend_from_slice(&0f32.to_be_bytes()); // speed
            bytes.extend_from_slice(&count.to_be_bytes());
            bytes
        };
        assert!(matches!(
            ClientboundPacket::decode(0x2A, &particle_prefix(-1, 1)),
            Err(PlayError::Cursor(CursorError::NegativeLength(-1)))
        ));
        assert!(matches!(
            ClientboundPacket::decode(0x2A, &particle_prefix(MAX_PARTICLES as i32 + 1, 1)),
            Err(PlayError::CountTooLarge { max: MAX_PARTICLES, .. })
        ));
        // Block crack promises one VarInt per particle; the payload ends early.
        let mut payload = particle_prefix(2, 37);
        payload.push(0x01);
        assert!(matches!(
            ClientboundPacket::decode(0x2A, &payload),
            Err(PlayError::Cursor(CursorError::VarInt(_) | CursorError::Truncated { .. }))
        ));
        // Particle on encode: data for an id that takes none, or a count mismatch.
        let particle = |id, count, data| Particle {
            particle_id: id,
            long_distance: false,
            x: 0.0,
            y: 0.0,
            z: 0.0,
            offset: [0.0; 3],
            speed: 0.0,
            count,
            data,
        };
        assert!(matches!(
            ClientboundPacket::Particle(particle(1, 0, vec![1])).encode(),
            Err(PlayError::UnexpectedParticleData)
        ));
        assert!(matches!(
            ClientboundPacket::Particle(particle(37, 2, vec![1])).encode(),
            Err(PlayError::ParticleDataLength { count: 2, len: 1 })
        ));

        // Action discriminants: an unknown id is refused, never defaulted.
        assert!(matches!(
            ClientboundPacket::decode(0x42, &[0x03]),
            Err(PlayError::InvalidCombatEvent(3))
        ));
        assert!(matches!(
            ClientboundPacket::decode(0x44, &[0x06]),
            Err(PlayError::InvalidWorldBorderAction(6))
        ));
        assert!(matches!(
            ClientboundPacket::decode(0x45, &[0x05]),
            Err(PlayError::InvalidTitleAction(5))
        ));
        assert!(matches!(
            ServerboundPacket::decode(0x02, &[0x01, 0x03]),
            Err(PlayError::InvalidUseEntityAction(3))
        ));

        // String caps on encode: painting title, resource pack hash, locale.
        assert!(matches!(
            ClientboundPacket::SpawnPainting(SpawnPainting {
                entity_id: 1,
                title: "x".repeat(MAX_PAINTING_TITLE_CHARS + 1),
                position: BlockPos::new(0, 0, 0),
                direction: 0,
            })
            .encode(),
            Err(PlayError::StringTooLong { field: "painting title", .. })
        ));
        assert!(matches!(
            ClientboundPacket::ResourcePackSend {
                url: "u".into(),
                hash: "h".repeat(MAX_RESOURCE_HASH_CHARS + 1),
            }
            .encode(),
            Err(PlayError::StringTooLong { field: "resource pack hash", .. })
        ));
        assert!(matches!(
            ServerboundPacket::ClientSettings {
                locale: "toolong!".into(),
                view_distance: 8,
                chat_mode: 0,
                chat_colors: true,
                skin_parts: 0,
            }
            .encode(),
            Err(PlayError::StringTooLong { field: "locale", .. })
        ));
        // The same cap holds on the wire: a hash length past 40 is refused
        // before its bytes are touched.
        let mut payload = vec![0x01, b'u'];
        payload.push(0x80);
        payload.push(0x80);
        payload.push(0x02); // 32768 chars
        payload.extend(std::iter::repeat(b'h').take(32768));
        assert!(matches!(
            ClientboundPacket::decode(0x48, &payload),
            Err(PlayError::Cursor(CursorError::StringTooLong { max: MAX_RESOURCE_HASH_CHARS, .. }))
        ));
    }

    #[test]
    fn every_truncated_packet_fails_closed() {
        // A payload cut anywhere inside a typed packet must be an error, never a
        // silently shorter packet. Clientbound plugin message is the exception:
        // its data field is defined as the rest of the packet.
        for packet in clientbound_samples() {
            if matches!(
                packet,
                ClientboundPacket::Unknown { .. } | ClientboundPacket::PluginMessage { .. }
            ) {
                continue;
            }
            let payload = packet.encode().unwrap();
            for cut in 0..payload.len() {
                assert!(
                    ClientboundPacket::decode(packet.id(), &payload[..cut]).is_err(),
                    "{packet:?} decoded from a {cut}-byte prefix"
                );
            }
        }
        for packet in serverbound_samples() {
            if matches!(packet, ServerboundPacket::Unknown { .. }) {
                continue;
            }
            let payload = packet.encode().unwrap();
            for cut in 0..payload.len() {
                assert!(
                    ServerboundPacket::decode(packet.id(), &payload[..cut]).is_err(),
                    "{packet:?} decoded from a {cut}-byte prefix"
                );
            }
        }
    }

    #[test]
    fn non_finite_and_out_of_range_positions_are_refused() {
        for (value, err) in [
            (f64::NAN, PlayError::NonFiniteCoordinate(f64::NAN)),
            (f64::INFINITY, PlayError::NonFiniteCoordinate(f64::INFINITY)),
            (1.0e12, PlayError::CoordinateOutOfRange(1.0e12)),
        ] {
            let packet = ClientboundPacket::EntityTeleport {
                entity_id: 1,
                position: [value, 0.0, 0.0],
                yaw: 0,
                pitch: 0,
                on_ground: false,
            };
            match (packet.encode(), err) {
                (Err(PlayError::NonFiniteCoordinate(a)), PlayError::NonFiniteCoordinate(b)) => {
                    assert_eq!(a.is_nan(), b.is_nan());
                    if !a.is_nan() {
                        assert_eq!(a, b);
                    }
                }
                (got, expected) => assert_eq!(got, Err(expected)),
            }
        }
    }

    #[test]
    fn framed_round_trip_with_compression() {
        let codec = FrameCodec::with_compression(8);
        for packet in clientbound_samples() {
            let wire = packet.encode_frame(&codec).unwrap();
            assert_eq!(ClientboundPacket::decode_frame(&codec, &wire), Ok(packet));
        }
        for packet in serverbound_samples() {
            let wire = packet.encode_frame(&codec).unwrap();
            assert_eq!(ServerboundPacket::decode_frame(&codec, &wire), Ok(packet));
        }
    }
}
