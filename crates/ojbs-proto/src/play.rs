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
use crate::varint::{Cursor, CursorError, Slot, Writer};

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
            ClientboundPacket::Unknown { id: 0x49, payload: vec![1, 2, 3] },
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
            ServerboundPacket::Unknown { id: 0x19, payload: vec![9, 8, 7] },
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
        let expected_clientbound = [
            (0x00, "Keep Alive"),
            (0x01, "Join Game"),
            (0x02, "Chat Message"),
            (0x07, "Respawn"),
            (0x08, "Player Position And Look"),
            (0x0C, "Spawn Player"),
            (0x0E, "Spawn Object"),
            (0x0F, "Spawn Mob"),
            (0x12, "Entity Velocity"),
            (0x13, "Destroy Entities"),
            (0x14, "Entity"),
            (0x15, "Entity Relative Move"),
            (0x16, "Entity Look"),
            (0x17, "Entity Look And Relative Move"),
            (0x18, "Entity Teleport"),
            (0x21, "Chunk Data"),
            (0x26, "Map Chunk Bulk"),
            (0x3F, "Plugin Message"),
            (0x40, "Disconnect"),
        ];
        for packet in clientbound_samples() {
            if matches!(packet, ClientboundPacket::Unknown { .. }) {
                continue;
            }
            let kind = registry::lookup(State::Play, Direction::Clientbound, packet.id())
                .unwrap_or_else(|| panic!("id {:#04x} missing from registry", packet.id()));
            assert!(
                expected_clientbound.contains(&(packet.id(), kind.name)),
                "unexpected registry name for {packet:?}: {}",
                kind.name
            );
        }

        let expected_serverbound = [
            (0x00, "Keep Alive"),
            (0x01, "Chat Message"),
            (0x03, "Player"),
            (0x04, "Player Position"),
            (0x05, "Player Look"),
            (0x06, "Player Position And Look"),
            (0x17, "Plugin Message"),
        ];
        for packet in serverbound_samples() {
            if matches!(packet, ServerboundPacket::Unknown { .. }) {
                continue;
            }
            let kind = registry::lookup(State::Play, Direction::Serverbound, packet.id())
                .unwrap_or_else(|| panic!("id {:#04x} missing from registry", packet.id()));
            assert!(
                expected_serverbound.contains(&(packet.id(), kind.name)),
                "unexpected registry name for {packet:?}: {}",
                kind.name
            );
        }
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
