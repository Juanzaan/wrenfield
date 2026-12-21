//! Minimap raster and waypoint helpers over [`WorldState`].
//!
//! [`MinimapData::from_world`] samples the loaded chunk columns around the
//! local player into a bounded, raster-ready model:
//!
//! - one RGBA colour per pixel, taken from the highest non-air block and
//!   shaded by its height,
//! - entity dots for players, mobs and items with per-class colours,
//! - an optional view rotated so the player's yaw points up.
//!
//! A missing chunk, an out-of-range column or a block the tracker could not
//! retain is drawn transparent instead of guessed (fail closed). Every
//! collection is bounded: [`MAX_RADIUS_CHUNKS`], [`MAX_RASTER_DIM`],
//! [`MAX_SCALE`], [`MAX_ENTITY_DOTS`], [`MAX_COLOR_TABLE_ENTRIES`] and
//! [`MAX_WAYPOINTS`].
//!
//! [`Waypoint`] projects a named world point into distance, compass bearing,
//! render-distance visibility and an edge-of-screen direction, and
//! [`sorted_waypoints`] returns the bounded list ordered visible-first then
//! nearest-first.

use std::cmp::Ordering;
use std::collections::BTreeMap;

use crate::world::{EntityKind, WorldState};

/// Hard ceiling on the chunk radius a minimap may sample.
pub const MAX_RADIUS_CHUNKS: usize = 16;
/// Hard ceiling on pixels per block.
pub const MAX_SCALE: usize = 4;
/// Hard ceiling on the raster edge, in pixels.
pub const MAX_RASTER_DIM: usize = 512;
/// Hard ceiling on entity dots per raster.
pub const MAX_ENTITY_DOTS: usize = 512;
/// Hard ceiling on the block colour table.
pub const MAX_COLOR_TABLE_ENTRIES: usize = 256;
/// Hard ceiling on a sorted waypoint list.
pub const MAX_WAYPOINTS: usize = 256;

/// Blocks along one chunk column edge.
const CHUNK_BLOCKS: usize = 16;
/// Sections in a 1.8.9 chunk column.
const CHUNK_SECTIONS: u8 = 16;

/// Drawn when a pixel's chunk is not loaded or its block is unknown.
pub const TRANSPARENT: MinimapColor = MinimapColor::rgba(0, 0, 0, 0);
/// Fallback for a fully air column.
pub const AIR_COLOR: MinimapColor = MinimapColor::rgba(0, 0, 0, 0);
/// Grass surface colour.
pub const GRASS_COLOR: MinimapColor = MinimapColor::rgb(95, 159, 53);
/// Stone surface colour.
pub const STONE_COLOR: MinimapColor = MinimapColor::rgb(128, 128, 128);
/// Water surface colour.
pub const WATER_COLOR: MinimapColor = MinimapColor::rgb(48, 80, 200);
/// Last-resort colour for a block id the table does not know.
pub const UNKNOWN_BLOCK_COLOR: MinimapColor = MinimapColor::rgb(96, 96, 96);

/// Player dot colour.
pub const PLAYER_DOT_COLOR: MinimapColor = MinimapColor::rgb(255, 255, 255);
/// Mob dot colour.
pub const MOB_DOT_COLOR: MinimapColor = MinimapColor::rgb(235, 80, 80);
/// Item (and experience orb) dot colour.
pub const ITEM_DOT_COLOR: MinimapColor = MinimapColor::rgb(255, 220, 70);
/// Anything else (objects, paintings, global entities).
pub const OTHER_DOT_COLOR: MinimapColor = MinimapColor::rgb(150, 150, 150);

// ---------------------------------------------------------------------------
// Colour
// ---------------------------------------------------------------------------

/// Straight RGBA colour, one byte per channel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct MinimapColor {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl MinimapColor {
    /// Fully opaque colour.
    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b, a: 255 }
    }

    /// Colour with an explicit alpha.
    pub const fn rgba(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }

    /// Nothing drawn.
    pub const fn transparent() -> Self {
        TRANSPARENT
    }

    /// True when the pixel draws nothing.
    pub const fn is_transparent(self) -> bool {
        self.a == 0
    }

    /// Same colour with a different alpha.
    pub const fn with_alpha(self, a: u8) -> Self {
        Self { a, ..self }
    }

    /// Multiply RGB by `factor` (clamped to `0.0..=1.0`), keeping alpha.
    /// Non-finite factors leave the colour unchanged.
    pub fn shade(self, factor: f32) -> Self {
        if !factor.is_finite() {
            return self;
        }
        let factor = factor.clamp(0.0, 1.0);
        let channel = |value: u8| (f32::from(value) * factor) as u8;
        Self {
            r: channel(self.r),
            g: channel(self.g),
            b: channel(self.b),
            a: self.a,
        }
    }
}

impl Default for MinimapColor {
    fn default() -> Self {
        TRANSPARENT
    }
}

/// Brightness multiplier for a surface at height `y`: low blocks darken,
/// high blocks stay near full brightness.
pub fn height_shade(y: u8) -> f32 {
    0.55 + 0.45 * (f32::from(y) / 255.0)
}

// ---------------------------------------------------------------------------
// Block colour table
// ---------------------------------------------------------------------------

/// 1.8.9 block id -> surface colour, capped at [`MAX_COLOR_TABLE_ENTRIES`].
///
/// Defaults cover the common terrain blocks; unknown ids fall back to
/// [`STONE_COLOR`] (or [`AIR_COLOR`] / [`WATER_COLOR`] for their ranges).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlockColorTable {
    entries: BTreeMap<u16, MinimapColor>,
    max_entries: usize,
}

const DEFAULT_BLOCK_COLORS: &[(u16, MinimapColor)] = &[
    (0, AIR_COLOR),
    (1, STONE_COLOR),
    (2, GRASS_COLOR),
    (3, MinimapColor::rgb(134, 96, 67)),
    (4, MinimapColor::rgb(122, 122, 122)),
    (5, MinimapColor::rgb(157, 128, 79)),
    (6, MinimapColor::rgb(90, 150, 50)),
    (7, MinimapColor::rgb(40, 40, 40)),
    (8, WATER_COLOR),
    (9, WATER_COLOR),
    (10, MinimapColor::rgb(255, 120, 20)),
    (11, MinimapColor::rgb(255, 140, 20)),
    (12, MinimapColor::rgb(219, 207, 163)),
    (13, MinimapColor::rgb(136, 126, 126)),
    (14, MinimapColor::rgb(145, 130, 80)),
    (15, MinimapColor::rgb(150, 130, 120)),
    (16, MinimapColor::rgb(100, 100, 100)),
    (17, MinimapColor::rgb(102, 81, 48)),
    (18, MinimapColor::rgb(60, 120, 40)),
    (19, MinimapColor::rgb(190, 190, 80)),
    (20, MinimapColor::rgba(200, 230, 240, 90)),
    (21, MinimapColor::rgb(60, 90, 160)),
    (22, MinimapColor::rgb(50, 80, 180)),
    (23, MinimapColor::rgb(110, 110, 110)),
    (24, MinimapColor::rgb(216, 203, 155)),
    (25, MinimapColor::rgb(120, 90, 70)),
    (26, MinimapColor::rgb(180, 40, 40)),
    (27, MinimapColor::rgb(200, 180, 100)),
    (28, MinimapColor::rgb(150, 140, 120)),
    (29, MinimapColor::rgb(110, 160, 80)),
    (30, MinimapColor::rgb(220, 220, 220)),
    (31, MinimapColor::rgb(100, 160, 60)),
    (32, MinimapColor::rgb(120, 100, 60)),
    (33, MinimapColor::rgb(130, 120, 100)),
    (35, MinimapColor::rgb(230, 230, 230)),
    (37, MinimapColor::rgb(240, 220, 60)),
    (38, MinimapColor::rgb(200, 50, 50)),
    (39, MinimapColor::rgb(150, 110, 80)),
    (40, MinimapColor::rgb(200, 60, 60)),
    (41, MinimapColor::rgb(250, 220, 60)),
    (42, MinimapColor::rgb(200, 200, 200)),
    (43, MinimapColor::rgb(140, 140, 140)),
    (44, MinimapColor::rgb(140, 140, 140)),
    (45, MinimapColor::rgb(150, 60, 45)),
    (46, MinimapColor::rgb(220, 60, 50)),
    (47, MinimapColor::rgb(150, 120, 80)),
    (48, MinimapColor::rgb(100, 130, 80)),
    (49, MinimapColor::rgb(25, 20, 35)),
    (50, MinimapColor::rgb(255, 220, 100)),
    (51, MinimapColor::rgb(255, 140, 30)),
    (52, MinimapColor::rgb(40, 50, 60)),
    (54, MinimapColor::rgb(170, 130, 80)),
    (56, MinimapColor::rgb(90, 200, 210)),
    (57, MinimapColor::rgb(100, 230, 230)),
    (58, MinimapColor::rgb(140, 100, 70)),
    (73, MinimapColor::rgb(150, 40, 40)),
    (74, MinimapColor::rgb(180, 60, 60)),
    (78, MinimapColor::rgb(240, 250, 250)),
    (79, MinimapColor::rgba(160, 200, 255, 180)),
    (80, MinimapColor::rgb(245, 250, 250)),
    (81, MinimapColor::rgb(60, 130, 50)),
    (82, MinimapColor::rgb(160, 170, 180)),
    (83, MinimapColor::rgb(140, 180, 80)),
    (86, MinimapColor::rgb(230, 150, 40)),
    (87, MinimapColor::rgb(120, 40, 40)),
    (88, MinimapColor::rgb(90, 70, 60)),
    (89, MinimapColor::rgb(250, 220, 130)),
    (90, MinimapColor::rgb(120, 40, 180)),
    (95, MinimapColor::rgba(220, 240, 250, 120)),
    (98, MinimapColor::rgb(130, 130, 130)),
    (102, MinimapColor::rgba(220, 240, 250, 80)),
    (103, MinimapColor::rgb(110, 170, 50)),
    (110, MinimapColor::rgb(140, 120, 140)),
    (111, MinimapColor::rgb(60, 140, 70)),
    (112, MinimapColor::rgb(60, 35, 40)),
    (121, MinimapColor::rgb(220, 220, 160)),
    (133, MinimapColor::rgb(80, 220, 120)),
    (138, MinimapColor::rgb(120, 230, 220)),
    (152, MinimapColor::rgb(170, 40, 40)),
    (153, MinimapColor::rgb(150, 90, 90)),
    (155, MinimapColor::rgb(235, 230, 225)),
    (159, MinimapColor::rgb(170, 110, 90)),
    (161, MinimapColor::rgb(80, 130, 45)),
    (162, MinimapColor::rgb(90, 70, 45)),
    (168, MinimapColor::rgb(100, 180, 170)),
    (169, MinimapColor::rgb(200, 240, 230)),
    (170, MinimapColor::rgb(200, 180, 60)),
    (172, MinimapColor::rgb(160, 90, 70)),
    (173, MinimapColor::rgb(30, 30, 30)),
    (174, MinimapColor::rgb(180, 210, 250)),
    (175, MinimapColor::rgb(90, 150, 60)),
    (179, MinimapColor::rgb(200, 110, 70)),
];

impl Default for BlockColorTable {
    fn default() -> Self {
        Self::new()
    }
}

impl BlockColorTable {
    /// Full default table.
    pub fn new() -> Self {
        Self::with_capacity(MAX_COLOR_TABLE_ENTRIES)
    }

    /// Default table capped at `max_entries` (itself capped by
    /// [`MAX_COLOR_TABLE_ENTRIES`]); defaults past the cap are dropped.
    pub fn with_capacity(max_entries: usize) -> Self {
        let mut table = Self {
            entries: BTreeMap::new(),
            max_entries: max_entries.min(MAX_COLOR_TABLE_ENTRIES),
        };
        for &(block_id, colour) in DEFAULT_BLOCK_COLORS {
            if !table.set(block_id, colour) {
                break;
            }
        }
        table
    }

    /// Number of explicit entries.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// True when no explicit entry is stored.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Configured ceiling.
    pub fn max_entries(&self) -> usize {
        self.max_entries
    }

    /// Add or replace one block id's colour. Returns false (and changes
    /// nothing) when a new id would exceed the cap.
    pub fn set(&mut self, block_id: u16, colour: MinimapColor) -> bool {
        if !self.entries.contains_key(&block_id) && self.entries.len() >= self.max_entries {
            return false;
        }
        self.entries.insert(block_id, colour);
        true
    }

    /// Colour for a block id: explicit entry, then the range fallback.
    pub fn color_of(&self, block_id: u16) -> MinimapColor {
        self.entries
            .get(&block_id)
            .copied()
            .unwrap_or_else(|| fallback_color(block_id))
    }

    /// Colour for a wire block state (`(block_id << 4) | metadata`).
    pub fn color_of_state(&self, block_state: u16) -> MinimapColor {
        self.color_of(block_state >> 4)
    }
}

fn fallback_color(block_id: u16) -> MinimapColor {
    match block_id {
        0 => AIR_COLOR,
        1 | 3..=7 => STONE_COLOR,
        2 => GRASS_COLOR,
        8 | 9 => WATER_COLOR,
        _ => UNKNOWN_BLOCK_COLOR,
    }
}

// ---------------------------------------------------------------------------
// Raster model
// ---------------------------------------------------------------------------

/// One raster cell: the shaded surface colour plus what produced it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MinimapPixel {
    /// Shaded RGBA colour; alpha 0 when nothing is known.
    pub color: MinimapColor,
    /// Surface block state, `None` when the column is unknown (missing
    /// chunk, out-of-range coordinate or a block the tracker dropped).
    pub block_state: Option<u16>,
    /// Surface height, `None` when unknown or the column is all air.
    pub height: Option<u8>,
}

impl MinimapPixel {
    /// Unknown column: transparent, no state, no height.
    pub const fn unknown() -> Self {
        Self {
            color: TRANSPARENT,
            block_state: None,
            height: None,
        }
    }

    /// True when the column could not be resolved.
    pub const fn is_unknown(self) -> bool {
        self.block_state.is_none()
    }
}

impl Default for MinimapPixel {
    fn default() -> Self {
        Self::unknown()
    }
}

/// Coarse entity class for a dot.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MinimapDotKind {
    Player,
    Mob,
    Item,
    Other,
}

impl MinimapDotKind {
    /// Class colour used for this dot.
    pub const fn color(self) -> MinimapColor {
        match self {
            Self::Player => PLAYER_DOT_COLOR,
            Self::Mob => MOB_DOT_COLOR,
            Self::Item => ITEM_DOT_COLOR,
            Self::Other => OTHER_DOT_COLOR,
        }
    }

    /// Map a tracked entity kind onto a dot class.
    pub fn from_entity_kind(kind: &EntityKind) -> Self {
        match kind {
            EntityKind::Player { .. } => Self::Player,
            EntityKind::Mob { .. } => Self::Mob,
            EntityKind::ExperienceOrb { .. } => Self::Item,
            // 1.8 object ids 1 (XP orb) and 2 (dropped item) are the items.
            EntityKind::Object { kind, .. } if *kind == 1 || *kind == 2 => Self::Item,
            _ => Self::Other,
        }
    }
}

/// One entity dot, already projected into raster pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MinimapDot {
    pub entity_id: i32,
    pub kind: MinimapDotKind,
    pub color: MinimapColor,
    pub x: i32,
    pub y: i32,
}

/// Raster options.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MinimapConfig {
    /// Chunk radius sampled around the player (clamped to
    /// [`MAX_RADIUS_CHUNKS`]).
    pub radius_chunks: usize,
    /// Pixels per block (clamped to [`MAX_SCALE`], reduced further when the
    /// raster would exceed [`MAX_RASTER_DIM`]).
    pub scale: usize,
    /// Rotate the view so the player's yaw points up.
    pub rotate: bool,
    /// Entity dot ceiling (clamped to [`MAX_ENTITY_DOTS`]).
    pub max_entities: usize,
}

impl MinimapConfig {
    /// Unrotated view at the given radius and scale.
    pub fn new(radius_chunks: usize, scale: usize) -> Self {
        Self {
            radius_chunks,
            scale,
            rotate: false,
            max_entities: MAX_ENTITY_DOTS,
        }
    }

    /// Same view, rotated by the player's yaw.
    pub fn rotated(mut self) -> Self {
        self.rotate = true;
        self
    }
}

impl Default for MinimapConfig {
    fn default() -> Self {
        Self::new(4, 1)
    }
}

/// Bounded, raster-ready minimap snapshot.
#[derive(Debug, Clone, PartialEq)]
pub struct MinimapData {
    pub width: u32,
    pub height: u32,
    /// Effective pixels per block after clamping.
    pub scale: u32,
    /// Effective chunk radius after clamping.
    pub radius_chunks: u32,
    /// True when the view was rotated by yaw.
    pub rotated: bool,
    /// Yaw used for rotation, degrees (0 when unrotated).
    pub yaw: f32,
    pub dimension: i32,
    /// World position the raster centres on.
    pub center: [f64; 3],
    /// Row-major, `width * height` entries.
    pub pixels: Vec<MinimapPixel>,
    /// Entity dots inside the raster, ordered by entity id.
    pub dots: Vec<MinimapDot>,
}

impl MinimapData {
    /// Raster for the world around the local player, unrotated, using the
    /// default block colour table.
    pub fn from_world(world: &WorldState, radius_chunks: usize, scale: usize) -> Self {
        Self::from_world_with(world, MinimapConfig::new(radius_chunks, scale))
    }

    /// Raster rotated so the player's yaw points up.
    pub fn from_world_rotated(world: &WorldState, radius_chunks: usize, scale: usize) -> Self {
        Self::from_world_with(world, MinimapConfig::new(radius_chunks, scale).rotated())
    }

    /// Raster with explicit options and the default block colour table.
    pub fn from_world_with(world: &WorldState, config: MinimapConfig) -> Self {
        Self::from_world_with_colors(world, config, &BlockColorTable::new())
    }

    /// Raster with explicit options and a caller-supplied colour table.
    pub fn from_world_with_colors(
        world: &WorldState,
        config: MinimapConfig,
        colors: &BlockColorTable,
    ) -> Self {
        let radius = config.radius_chunks.clamp(1, MAX_RADIUS_CHUNKS);
        let mut scale = config.scale.clamp(1, MAX_SCALE);
        let span_blocks = radius * CHUNK_BLOCKS * 2;
        if span_blocks * scale > MAX_RASTER_DIM {
            scale = (MAX_RASTER_DIM / span_blocks).max(1);
        }
        let dim = span_blocks * scale;

        let center = [
            finite_or_zero(world.player.position[0]),
            finite_or_zero(world.player.position[1]),
            finite_or_zero(world.player.position[2]),
        ];
        let rotated = config.rotate;
        let yaw = if rotated && world.player.yaw.is_finite() {
            world.player.yaw.rem_euclid(360.0)
        } else {
            0.0
        };
        let view = View {
            center,
            center_px: (dim / 2) as f64,
            scale: scale as f64,
            rotated,
            yaw,
            dim,
        };

        let mut pixels = Vec::with_capacity(dim * dim);
        for py in 0..dim {
            for px in 0..dim {
                let sx = (px as f64 + 0.5 - view.center_px) / view.scale;
                let sy = (py as f64 + 0.5 - view.center_px) / view.scale;
                let (dx, dz) = view.unproject(sx, sy);
                let pixel = match (block_coord(center[0] + dx), block_coord(center[2] + dz)) {
                    (Some(x), Some(z)) => sample_surface(world, x, z, colors),
                    _ => MinimapPixel::unknown(),
                };
                pixels.push(pixel);
            }
        }

        let max_dots = config.max_entities.min(MAX_ENTITY_DOTS);
        let dots = collect_dots(world, view, max_dots);

        Self {
            width: dim as u32,
            height: dim as u32,
            scale: scale as u32,
            radius_chunks: radius as u32,
            rotated,
            yaw,
            dimension: world.player.dimension,
            center,
            pixels,
            dots,
        }
    }

    /// Pixel at `(x, y)`, `None` outside the raster.
    pub fn pixel_at(&self, x: u32, y: u32) -> Option<&MinimapPixel> {
        if x >= self.width || y >= self.height {
            return None;
        }
        self.pixels.get(y as usize * self.width as usize + x as usize)
    }

    /// Count of pixels whose column was resolved.
    pub fn known_pixels(&self) -> usize {
        self.pixels.iter().filter(|pixel| !pixel.is_unknown()).count()
    }

    /// Dot for a protocol entity id, if it landed inside the raster.
    pub fn dot_for(&self, entity_id: i32) -> Option<&MinimapDot> {
        self.dots.iter().find(|dot| dot.entity_id == entity_id)
    }
}

/// Projection shared by the raster and the entity dots.
#[derive(Debug, Clone, Copy)]
struct View {
    center: [f64; 3],
    center_px: f64,
    scale: f64,
    rotated: bool,
    yaw: f32,
    dim: usize,
}

impl View {
    /// World XZ offset -> screen XZ offset (x right, y down).
    fn project(&self, dx: f64, dz: f64) -> (f64, f64) {
        project(dx, dz, self.rotated, self.yaw)
    }

    /// Screen XZ offset -> world XZ offset.
    fn unproject(&self, sx: f64, sy: f64) -> (f64, f64) {
        unproject(sx, sy, self.rotated, self.yaw)
    }

    /// Screen block offset -> integer pixel inside the raster.
    fn to_pixel(&self, sx: f64, sy: f64) -> Option<(i32, i32)> {
        let px = self.center_px + sx * self.scale;
        let py = self.center_px + sy * self.scale;
        let limit = self.dim as f64;
        if !(0.0..limit).contains(&px) || !(0.0..limit).contains(&py) {
            return None;
        }
        Some((px.floor() as i32, py.floor() as i32))
    }
}

/// Rotate a world XZ offset into screen space. `yaw` follows Minecraft
/// conventions (0 faces +Z, 90 faces -X); the rotated view puts the facing
/// direction up (screen -Y).
fn project(dx: f64, dz: f64, rotated: bool, yaw: f32) -> (f64, f64) {
    if !rotated {
        return (dx, dz);
    }
    let theta = f64::from(yaw).to_radians();
    let (sin, cos) = theta.sin_cos();
    (-(dx * cos + dz * sin), dx * sin - dz * cos)
}

/// Inverse of [`project`].
fn unproject(sx: f64, sy: f64, rotated: bool, yaw: f32) -> (f64, f64) {
    if !rotated {
        return (sx, sy);
    }
    let theta = f64::from(yaw).to_radians();
    let (sin, cos) = theta.sin_cos();
    (-sx * cos + sy * sin, -sx * sin - sy * cos)
}

fn finite_or_zero(value: f64) -> f64 {
    if value.is_finite() {
        value
    } else {
        0.0
    }
}

fn block_coord(value: f64) -> Option<i32> {
    if !value.is_finite() {
        return None;
    }
    let floored = value.floor();
    if floored < f64::from(i32::MIN) || floored > f64::from(i32::MAX) {
        return None;
    }
    Some(floored as i32)
}

/// Highest non-air block in one column, failing closed on unknown storage.
fn sample_surface(
    world: &WorldState,
    x: i32,
    z: i32,
    colors: &BlockColorTable,
) -> MinimapPixel {
    let chunk = match world.chunks.get(&(x.div_euclid(16), z.div_euclid(16))) {
        Some(chunk) => chunk,
        None => return MinimapPixel::unknown(),
    };
    let local_x = x.rem_euclid(16) as u8;
    let local_z = z.rem_euclid(16) as u8;
    // Empty-section skipping is only sound when the sparse map is complete.
    let skip_empty = chunk.sparse_complete;
    for section_y in (0..CHUNK_SECTIONS).rev() {
        if skip_empty && chunk.non_air_in_section(section_y) == 0 {
            continue;
        }
        for local_y in (0..16u8).rev() {
            let y = section_y * 16 + local_y;
            match chunk.block_at_local(local_x, y, local_z) {
                Some(0) => continue,
                Some(state) => {
                    let color = colors.color_of_state(state).shade(height_shade(y));
                    return MinimapPixel {
                        color,
                        block_state: Some(state),
                        height: Some(y),
                    };
                }
                None => return MinimapPixel::unknown(),
            }
        }
    }
    // Loaded, fully air column.
    MinimapPixel {
        color: AIR_COLOR,
        block_state: Some(0),
        height: None,
    }
}

fn collect_dots(world: &WorldState, view: View, max: usize) -> Vec<MinimapDot> {
    let mut dots = Vec::new();
    for (&entity_id, entity) in &world.entities {
        if dots.len() >= max {
            break;
        }
        let dx = entity.position[0] - view.center[0];
        let dz = entity.position[2] - view.center[2];
        if !dx.is_finite() || !dz.is_finite() {
            continue;
        }
        let (sx, sy) = view.project(dx, dz);
        let Some((x, y)) = view.to_pixel(sx, sy) else {
            continue;
        };
        let kind = MinimapDotKind::from_entity_kind(&entity.kind);
        dots.push(MinimapDot {
            entity_id,
            kind,
            color: kind.color(),
            x,
            y,
        });
    }
    dots
}

// ---------------------------------------------------------------------------
// Waypoints
// ---------------------------------------------------------------------------

/// Named point of interest in one dimension.
#[derive(Debug, Clone, PartialEq)]
pub struct Waypoint {
    pub name: String,
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub colour: MinimapColor,
    pub dimension: i32,
}

impl Waypoint {
    pub fn new(
        name: impl Into<String>,
        x: f64,
        y: f64,
        z: f64,
        colour: MinimapColor,
        dimension: i32,
    ) -> Self {
        Self {
            name: name.into(),
            x,
            y,
            z,
            colour,
            dimension,
        }
    }

    /// Position as `[x, y, z]`.
    pub fn position(&self) -> [f64; 3] {
        [self.x, self.y, self.z]
    }

    /// Straight-line distance from `origin`; infinite when either side is
    /// non-finite.
    pub fn distance_from(&self, origin: [f64; 3]) -> f64 {
        let dx = self.x - origin[0];
        let dy = self.y - origin[1];
        let dz = self.z - origin[2];
        if !dx.is_finite() || !dy.is_finite() || !dz.is_finite() {
            return f64::INFINITY;
        }
        (dx * dx + dy * dy + dz * dz).sqrt()
    }

    /// Horizontal (XZ) distance from `origin`; infinite when non-finite.
    pub fn horizontal_distance_from(&self, origin: [f64; 3]) -> f64 {
        let dx = self.x - origin[0];
        let dz = self.z - origin[2];
        if !dx.is_finite() || !dz.is_finite() {
            return f64::INFINITY;
        }
        (dx * dx + dz * dz).sqrt()
    }

    /// Compass bearing in degrees: 0 north (-Z), 90 east (+X), 180 south,
    /// 270 west. 0 when the waypoint sits exactly on the origin.
    pub fn bearing_from(&self, origin: [f64; 3]) -> f32 {
        let dx = self.x - origin[0];
        let dz = self.z - origin[2];
        if !dx.is_finite() || !dz.is_finite() || (dx == 0.0 && dz == 0.0) {
            return 0.0;
        }
        normalize_bearing(dx.atan2(-dz).to_degrees())
    }

    /// Bearing relative to the player's facing: 0 ahead, 90 right, 180
    /// behind, 270 left. `yaw` is Minecraft's (0 faces +Z).
    pub fn relative_bearing_from(&self, origin: [f64; 3], yaw: f32) -> f32 {
        let heading = (f64::from(yaw) + 180.0).rem_euclid(360.0);
        (f64::from(self.bearing_from(origin)) - heading).rem_euclid(360.0) as f32
    }

    /// True when the waypoint is in the same dimension and within
    /// `render_distance` blocks horizontally.
    pub fn is_visible(
        &self,
        origin: [f64; 3],
        player_dimension: i32,
        render_distance: f64,
    ) -> bool {
        if self.dimension != player_dimension {
            return false;
        }
        if !render_distance.is_finite() || render_distance < 0.0 {
            return false;
        }
        let distance = self.horizontal_distance_from(origin);
        distance.is_finite() && distance <= render_distance
    }

    /// Unit direction from the player to the waypoint on screen (x right,
    /// y down, facing up). `None` when the waypoint is at the origin or the
    /// input is not finite.
    pub fn screen_direction_from(&self, origin: [f64; 3], yaw: f32) -> Option<[f32; 2]> {
        let dx = self.x - origin[0];
        let dz = self.z - origin[2];
        if !dx.is_finite() || !dz.is_finite() {
            return None;
        }
        let yaw = if yaw.is_finite() { yaw } else { 0.0 };
        let (sx, sy) = project(dx, dz, true, yaw.rem_euclid(360.0));
        let length = (sx * sx + sy * sy).sqrt();
        if !length.is_finite() || length <= f64::EPSILON {
            return None;
        }
        Some([(sx / length) as f32, (sy / length) as f32])
    }

    /// Integer pixel where the direction ray leaves a `width` x `height`
    /// raster, clamped inside its bounds.
    pub fn edge_position_from(
        &self,
        origin: [f64; 3],
        yaw: f32,
        width: u32,
        height: u32,
    ) -> Option<(i32, i32)> {
        let direction = self.screen_direction_from(origin, yaw)?;
        edge_point(direction, width, height)
    }
}

fn normalize_bearing(degrees: f64) -> f32 {
    if !degrees.is_finite() {
        return 0.0;
    }
    degrees.rem_euclid(360.0) as f32
}

fn edge_point(direction: [f32; 2], width: u32, height: u32) -> Option<(i32, i32)> {
    if width == 0 || height == 0 {
        return None;
    }
    if !direction[0].is_finite() || !direction[1].is_finite() {
        return None;
    }
    let center_x = width as f32 / 2.0;
    let center_y = height as f32 / 2.0;
    let half_w = (center_x - 1.0).max(0.0);
    let half_h = (center_y - 1.0).max(0.0);
    let tx = if direction[0].abs() > f32::EPSILON {
        half_w / direction[0].abs()
    } else {
        f32::INFINITY
    };
    let ty = if direction[1].abs() > f32::EPSILON {
        half_h / direction[1].abs()
    } else {
        f32::INFINITY
    };
    let travel = tx.min(ty);
    if !travel.is_finite() {
        return None;
    }
    let x = (center_x + direction[0] * travel).clamp(0.0, (width - 1) as f32);
    let y = (center_y + direction[1] * travel).clamp(0.0, (height - 1) as f32);
    Some((x.floor() as i32, y.floor() as i32))
}

/// One waypoint with its projection from a player position.
#[derive(Debug, Clone, PartialEq)]
pub struct WaypointInfo<'a> {
    pub waypoint: &'a Waypoint,
    pub distance: f64,
    /// Compass bearing, 0 north.
    pub bearing: f32,
    /// Bearing relative to facing, 0 ahead.
    pub relative_bearing: f32,
    /// Same dimension and inside the render distance.
    pub visible: bool,
    /// Unit screen direction, `None` at the origin.
    pub screen_direction: Option<[f32; 2]>,
}

/// Project every waypoint, order visible-first then nearest-first (ties by
/// name), and truncate to [`MAX_WAYPOINTS`].
pub fn sorted_waypoints<'a>(
    waypoints: &'a [Waypoint],
    origin: [f64; 3],
    player_yaw: f32,
    player_dimension: i32,
    render_distance: f64,
) -> Vec<WaypointInfo<'a>> {
    let mut entries: Vec<WaypointInfo<'a>> = waypoints
        .iter()
        .map(|waypoint| WaypointInfo {
            waypoint,
            distance: waypoint.distance_from(origin),
            bearing: waypoint.bearing_from(origin),
            relative_bearing: waypoint.relative_bearing_from(origin, player_yaw),
            visible: waypoint.is_visible(origin, player_dimension, render_distance),
            screen_direction: waypoint.screen_direction_from(origin, player_yaw),
        })
        .collect();
    entries.sort_by(|a, b| {
        b.visible
            .cmp(&a.visible)
            .then_with(|| {
                a.distance
                    .partial_cmp(&b.distance)
                    .unwrap_or(Ordering::Equal)
            })
            .then_with(|| a.waypoint.name.cmp(&b.waypoint.name))
    });
    entries.truncate(MAX_WAYPOINTS);
    entries
}
