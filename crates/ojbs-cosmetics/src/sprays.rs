//! Lunar sprays and badges: local catalogue parsing, lookup helpers, asset resolution
//! and the block-face quad geometry a spray renderer needs.
//!
//! Both indexes live under `<lunar_root>/textures/assets/lunar/`:
//!
//! - `sprays.json`: a JSON **array** of spray objects. On the install this was written
//!   against there are 7 entries (`id`, `name`, `resource`, `canCover`, `animated`,
//!   `glowing`, `particleColor`, `width`, `height`, `offsetX`, `offsetY`, `durationTicks`,
//!   `durationMilliseconds`); every entry has `width`/`height` 1 and null offsets and
//!   durations. The array may also be wrapped as `{"sprays": [...]}`; both shapes load.
//! - `badges.json`: a JSON **array** of badge objects (`id`, `name`, `description`,
//!   `resource`, `releasedAt`, `animated`); 46 entries here, latest id 357. Also accepted
//!   wrapped as `{"badges": [...]}`.
//!
//! Parsing is tolerant (unknown keys ignored, missing fields defaulted, `particleColor`
//! accepted as a hex string or a number); malformed JSON is a typed
//! [`CatalogError::Json`], with no cap on entry count or text length.
//!
//! Geometry follows Lunar's placement (`vlkwwbzvzhmsee.zspatfptjawjvu`,
//! `ctkcwonrpxcuve.giueeghnvtkste`, per `research/22-lunar-emotes-sprays-re.md` §4): a spray
//! sits on a block face, pushed `0.5` along the two axes that are not the face normal
//! (`0.1` in the alternate branch), and is sized from the catalogue `width`/`height`.

use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

use ojbs_core::cosmetics::asset_candidates;
use serde::{Deserialize, Serialize};

use crate::wheel::{LoadoutError, LoadoutOutcome, WheelLoadout};

/// One Minecraft block in model units. Spray `width`/`height` in `sprays.json` are in
/// blocks (all 1 on the real install), so a quad spans `width` blocks.
pub const BLOCK_UNITS: f32 = 1.0;
/// In-face centre offset: the quad is centred half a block across the face.
pub const FACE_OFFSET: f32 = 0.5;
/// Lift along the face normal so the quad sits just outside the block surface.
pub const FACE_OFFSET_ALT: f32 = 0.1;

/// Why a spray or badge catalogue could not be used.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CatalogError {
    /// The index file could not be read.
    Io { path: PathBuf, error: String },
    /// The index file is not valid JSON of the expected (tolerant) shape.
    Json { path: PathBuf, error: String },
    /// A container or text field exceeded its cap. Retained for API
    /// compatibility; parsing no longer enforces a cap.
    Limit {
        what: &'static str,
        count: usize,
        max: usize,
    },
}

impl fmt::Display for CatalogError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io { path, error } => {
                write!(f, "cannot read cosmetic index {}: {error}", path.display())
            }
            Self::Json { path, error } => {
                write!(f, "invalid cosmetic index {}: {error}", path.display())
            }
            Self::Limit { what, count, max } => write!(f, "{what} over cap: {count} > {max}"),
        }
    }
}

impl std::error::Error for CatalogError {}

/// One spray entry from `sprays.json`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SpraySpec {
    pub id: i32,
    pub name: String,
    /// `lunar:sprays/<file>.webp` resource path.
    pub resource: String,
    pub can_cover: bool,
    pub animated: bool,
    pub glowing: bool,
    /// `particleColor` as `0xRRGGBB` when present (the file stores a hex string).
    pub particle_color: Option<u32>,
    /// Quad width in blocks.
    pub width: u32,
    /// Quad height in blocks.
    pub height: u32,
    pub offset_x: f32,
    pub offset_y: f32,
    pub duration_ticks: i32,
    pub duration_ms: i32,
}

/// One badge entry from `badges.json`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BadgeSpec {
    pub id: i32,
    pub name: String,
    pub description: String,
    /// `lunar:badges/<file>.webp` resource path.
    pub resource: String,
    /// ISO-8601 release date as stored in the file.
    pub released_at: Option<String>,
    pub animated: bool,
}

/// Parsed `sprays.json`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SprayCatalog {
    pub sprays: Vec<SpraySpec>,
}

/// Parsed `badges.json`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BadgeCatalog {
    pub badges: Vec<BadgeSpec>,
}

/// `<lunar_root>/textures/assets/lunar/sprays.json`.
pub fn sprays_path(lunar_root: &Path) -> PathBuf {
    lunar_root
        .join("textures")
        .join("assets")
        .join("lunar")
        .join("sprays.json")
}

/// `<lunar_root>/textures/assets/lunar/badges.json`.
pub fn badges_path(lunar_root: &Path) -> PathBuf {
    lunar_root
        .join("textures")
        .join("assets")
        .join("lunar")
        .join("badges.json")
}

/// Read `<path>` as UTF-8 text with a BOM stripped.
fn read_text(path: &Path) -> Result<String, CatalogError> {
    let text = fs::read_to_string(path).map_err(|error| CatalogError::Io {
        path: path.to_path_buf(),
        error: error.to_string(),
    })?;
    Ok(text
        .strip_prefix('\u{feff}')
        .map(str::to_string)
        .unwrap_or(text))
}

fn json_error(path: &Path, error: impl ToString) -> CatalogError {
    CatalogError::Json {
        path: path.to_path_buf(),
        error: error.to_string(),
    }
}

/// One raw entry may be `null` inside the array; treat it as an empty object.
fn entry_object(value: serde_json::Value) -> serde_json::Value {
    if value.is_null() {
        serde_json::Value::Object(serde_json::Map::new())
    } else {
        value
    }
}

/// Accept either a bare array or `{"<key>": [...]}`.
fn entries_from(value: serde_json::Value, key: &str, path: &Path) -> Result<Vec<serde_json::Value>, CatalogError> {
    match value {
        serde_json::Value::Array(items) => Ok(items),
        serde_json::Value::Object(mut map) => match map.remove(key) {
            None | Some(serde_json::Value::Null) => Ok(Vec::new()),
            Some(serde_json::Value::Array(items)) => Ok(items),
            Some(_) => Err(json_error(path, format!("'{key}' must be an array"))),
        },
        _ => Err(json_error(path, "expected an array or an object")),
    }
}

fn finite_or_zero(value: f32) -> f32 {
    if value.is_finite() {
        value
    } else {
        0.0
    }
}

/// `"B11E31"` / `"#B11E31"` / `170_000` -> `0x00B11E31`.
fn parse_particle_color(value: serde_json::Value) -> Option<u32> {
    match value {
        serde_json::Value::String(raw) => {
            let hex = raw.trim().trim_start_matches('#');
            if hex.is_empty() || hex.len() > 6 || !hex.chars().all(|c| c.is_ascii_hexdigit()) {
                return None;
            }
            u32::from_str_radix(hex, 16).ok()
        }
        serde_json::Value::Number(number) => number.as_u64().and_then(|n| u32::try_from(n).ok()),
        _ => None,
    }
}

impl SprayCatalog {
    /// Load and validate `<root>/textures/assets/lunar/sprays.json`.
    pub fn load(lunar_root: &Path) -> Result<Self, CatalogError> {
        let path = sprays_path(lunar_root);
        let text = read_text(&path)?;
        Self::from_json_str(&path, &text)
    }

    fn from_json_str(path: &Path, text: &str) -> Result<Self, CatalogError> {
        let value: serde_json::Value = serde_json::from_str(text).map_err(|e| json_error(path, e))?;
        let raw_entries = entries_from(value, "sprays", path)?;
        let mut sprays = Vec::with_capacity(raw_entries.len());
        for entry in raw_entries {
            let raw: RawSpray = serde_json::from_value(entry_object(entry))
                .map_err(|e| json_error(path, e))?;
            let name = raw.name.unwrap_or_default();
            let resource = raw.resource.unwrap_or_default();
            sprays.push(SpraySpec {
                id: raw.id.unwrap_or(0),
                name,
                resource,
                can_cover: raw.can_cover.unwrap_or(false),
                animated: raw.animated.unwrap_or(false),
                glowing: raw.glowing.unwrap_or(false),
                particle_color: raw.particle_color.and_then(parse_particle_color),
                width: raw.width.unwrap_or(1).max(1),
                height: raw.height.unwrap_or(1).max(1),
                offset_x: finite_or_zero(raw.offset_x.unwrap_or(0.0)),
                offset_y: finite_or_zero(raw.offset_y.unwrap_or(0.0)),
                duration_ticks: raw.duration_ticks.unwrap_or(0).max(0),
                duration_ms: raw.duration_ms.unwrap_or(0).max(0),
            });
        }
        Ok(Self { sprays })
    }

    /// First spray with `id` (catalogue order).
    pub fn find(&self, id: i32) -> Option<&SpraySpec> {
        self.sprays.iter().find(|spray| spray.id == id)
    }

    /// First spray whose name matches `name` case-insensitively.
    pub fn by_name(&self, name: &str) -> Option<&SpraySpec> {
        self.sprays
            .iter()
            .find(|spray| spray.name.eq_ignore_ascii_case(name))
    }

    /// Every animated spray, in catalogue order.
    pub fn animated(&self) -> impl Iterator<Item = &SpraySpec> {
        self.sprays.iter().filter(|spray| spray.animated)
    }

    /// One-line counts: sprays, animated, glowing, coverable and particle colours.
    pub fn summary(&self) -> String {
        format!(
            "sprays={} animated={} glowing={} can_cover={} particle_color={}",
            self.sprays.len(),
            self.animated().count(),
            self.sprays.iter().filter(|s| s.glowing).count(),
            self.sprays.iter().filter(|s| s.can_cover).count(),
            self.sprays.iter().filter(|s| s.particle_color.is_some()).count(),
        )
    }

    /// Resolve every spray's resource inside the install (JIT cache first, then the
    /// base textures tree). Returns `(resolved, unresolved)` counts; foreign
    /// namespaces and traversal paths are unresolved by construction.
    pub fn resolve_assets(&self, lunar_root: &Path) -> (usize, usize) {
        resolve_counted(lunar_root, self.sprays.iter().map(|spray| spray.resource.as_str()))
    }
}

impl BadgeCatalog {
    /// Load and validate `<root>/textures/assets/lunar/badges.json`.
    pub fn load(lunar_root: &Path) -> Result<Self, CatalogError> {
        let path = badges_path(lunar_root);
        let text = read_text(&path)?;
        Self::from_json_str(&path, &text)
    }

    fn from_json_str(path: &Path, text: &str) -> Result<Self, CatalogError> {
        let value: serde_json::Value = serde_json::from_str(text).map_err(|e| json_error(path, e))?;
        let raw_entries = entries_from(value, "badges", path)?;
        let mut badges = Vec::with_capacity(raw_entries.len());
        for entry in raw_entries {
            let raw: RawBadge = serde_json::from_value(entry_object(entry))
                .map_err(|e| json_error(path, e))?;
            let name = raw.name.unwrap_or_default();
            let description = raw.description.unwrap_or_default();
            let resource = raw.resource.unwrap_or_default();
            badges.push(BadgeSpec {
                id: raw.id.unwrap_or(0),
                name,
                description,
                resource,
                released_at: raw.released_at,
                animated: raw.animated.unwrap_or(false),
            });
        }
        Ok(Self { badges })
    }

    /// First badge with `id` (catalogue order).
    pub fn find(&self, id: i32) -> Option<&BadgeSpec> {
        self.badges.iter().find(|badge| badge.id == id)
    }

    /// First badge whose name matches `name` case-insensitively.
    pub fn by_name(&self, name: &str) -> Option<&BadgeSpec> {
        self.badges
            .iter()
            .find(|badge| badge.name.eq_ignore_ascii_case(name))
    }

    /// Every animated badge, in catalogue order.
    pub fn animated(&self) -> impl Iterator<Item = &BadgeSpec> {
        self.badges.iter().filter(|badge| badge.animated)
    }

    /// Highest badge id (ids are assigned in release order on the real install).
    pub fn latest(&self) -> Option<&BadgeSpec> {
        self.badges.iter().max_by_key(|badge| badge.id)
    }

    /// One-line counts: badges, animated, with a description.
    pub fn summary(&self) -> String {
        format!(
            "badges={} animated={} described={} latest={}",
            self.badges.len(),
            self.animated().count(),
            self.badges.iter().filter(|b| !b.description.is_empty()).count(),
            self.latest().map_or(0, |badge| badge.id),
        )
    }

    /// Resolve every badge's resource inside the install. Returns `(resolved, unresolved)`.
    pub fn resolve_assets(&self, lunar_root: &Path) -> (usize, usize) {
        resolve_counted(lunar_root, self.badges.iter().map(|badge| badge.resource.as_str()))
    }
}

/// Count how many `lunar:` resources resolve to a file on disk.
fn resolve_counted<'a>(lunar_root: &Path, resources: impl Iterator<Item = &'a str>) -> (usize, usize) {
    let mut resolved = 0usize;
    let mut unresolved = 0usize;
    for resource in resources {
        if asset_candidates(lunar_root, resource)
            .into_iter()
            .any(|candidate| candidate.is_file())
        {
            resolved += 1;
        } else {
            unresolved += 1;
        }
    }
    (resolved, unresolved)
}

/// Unit normal of a named block face, in Minecraft's coordinate space (`+y` up,
/// `north` is `-z`).
pub fn facing_normal(facing: &str) -> Option<[f32; 3]> {
    match facing.trim().to_ascii_lowercase().as_str() {
        "north" => Some([0.0, 0.0, -1.0]),
        "south" => Some([0.0, 0.0, 1.0]),
        "east" => Some([1.0, 0.0, 0.0]),
        "west" => Some([-1.0, 0.0, 0.0]),
        "up" => Some([0.0, 1.0, 0.0]),
        "down" => Some([0.0, -1.0, 0.0]),
        _ => None,
    }
}

/// The two in-face axes for a normal: `(right, up)` as seen looking at the face from
/// outside the block, wound so `right × up` points along the normal.
fn face_axes(normal: [f32; 3]) -> ([f32; 3], [f32; 3]) {
    if normal[1] != 0.0 {
        // up / down: the quad lies in the XZ plane.
        ([1.0, 0.0, 0.0], [0.0, 0.0, if normal[1] > 0.0 { -1.0 } else { 1.0 }])
    } else if normal[2] != 0.0 {
        // north / south: the quad lies in the XY plane.
        ([if normal[2] > 0.0 { 1.0 } else { -1.0 }, 0.0, 0.0], [0.0, 1.0, 0.0])
    } else {
        // east / west: the quad lies in the ZY plane.
        ([0.0, 0.0, if normal[0] > 0.0 { -1.0 } else { 1.0 }], [0.0, 1.0, 0.0])
    }
}

/// Four corners (bottom-left, bottom-right, top-right, top-left as seen from outside
/// the face) of a spray quad on a block face.
///
/// **Unit assumption:** the returned coordinates are in Minecraft model units, where
/// one block is [`BLOCK_UNITS`] (1.0) and the block occupies `[0, 1]` per axis. The quad
/// is centred [`FACE_OFFSET`] (0.5) across the face on the two axes that are not the
/// normal, lifted [`FACE_OFFSET_ALT`] (0.1) along the normal so it sits just outside the
/// block, then shifted inside the face by [`SpraySpec::offset_x`] / [`SpraySpec::offset_y`].
/// It spans `width × BLOCK_UNITS` by `height × BLOCK_UNITS`. An unknown face name falls
/// back to `north`.
pub fn spray_quad(spec: &SpraySpec, block_face: &str) -> [[f32; 3]; 4] {
    let normal = facing_normal(block_face).unwrap_or([0.0, 0.0, -1.0]);
    let (right, up) = face_axes(normal);
    let normal_axis = FACE_OFFSET + FACE_OFFSET_ALT;
    let centre = [
        FACE_OFFSET + normal[0] * normal_axis + right[0] * spec.offset_x + up[0] * spec.offset_y,
        FACE_OFFSET + normal[1] * normal_axis + right[1] * spec.offset_x + up[1] * spec.offset_y,
        FACE_OFFSET + normal[2] * normal_axis + right[2] * spec.offset_x + up[2] * spec.offset_y,
    ];
    let half_w = spec.width.max(1) as f32 * BLOCK_UNITS * 0.5;
    let half_h = spec.height.max(1) as f32 * BLOCK_UNITS * 0.5;
    let corner = |sx: f32, sy: f32| {
        [
            centre[0] + right[0] * half_w * sx + up[0] * half_h * sy,
            centre[1] + right[1] * half_w * sx + up[1] * half_h * sy,
            centre[2] + right[2] * half_w * sx + up[2] * half_h * sy,
        ]
    };
    [
        corner(-1.0, -1.0),
        corner(1.0, -1.0),
        corner(1.0, 1.0),
        corner(-1.0, 1.0),
    ]
}

/// Maximum stacked sprays on one face (`vlkwwbzvzhmsee.vvvovdssjxnrpb`).
pub const MAX_OVERLAP: u32 = 8;
/// Spray wheel slots (`spray1..8Keybind`, `SprayManager.field6`).
pub const SPRAY_SLOTS: usize = 8;
/// Default maximum simultaneously active sprays (`SprayManager.field14`).
pub const MAX_ACTIVE_SPRAYS_DEFAULT: usize = 1;
/// Maximum block count one spray may cover (`field6 <= 8`).
pub const MAX_COVERED_BLOCKS: usize = 8;
/// Degrees per mouse-wheel notch while placing (`method8`, `+-2`).
pub const ROTATION_WHEEL_STEP_DEGREES: f32 = 2.0;
/// Fraction of a quarter turn used by the rotation snap (5%).
pub const ROTATION_SNAP_FRACTION: f32 = 0.05;
/// Snap tolerance in degrees: 5% of 90.
pub const ROTATION_SNAP_TOLERANCE_DEGREES: f32 = 90.0 * ROTATION_SNAP_FRACTION;
/// Default spray lifetime in ticks when the catalogue has none (`600`).
pub const DEFAULT_DURATION_TICKS: u64 = 600;
/// Minimum milliseconds between two placements.
pub const PLACE_COOLDOWN_MS: u64 = 900;
/// Normal-offset thickness of the cloth-like quad lift, in blocks.
const SPRAY_NORMAL_LIFT: f32 = 0.005;
/// Backstop on occlusion cells scanned per axis (real sprays are one block).
pub const MAX_OCCLUSION_CELLS_PER_AXIS: i64 = 256;
/// Backstop on the total occlusion cells scanned for one quad.
pub const MAX_OCCLUSION_CELLS: usize = 65_536;

/// Java's `Math.round`: `floor(x + 0.5)`.
fn java_round(value: f32) -> f32 {
    (value + 0.5).floor()
}

fn finite(value: f32) -> f32 {
    if value.is_finite() {
        value
    } else {
        0.0
    }
}

/// Snap `value` to the `0.5` grid when it is within `0.1` of it
/// (`hkhiruxhyiargw(v, 0.5, 0.1)`).
pub fn snap_half_grid(value: f32) -> f32 {
    if !value.is_finite() {
        return 0.0;
    }
    let snapped = java_round(value / 0.5) * 0.5;
    if (value - snapped).abs() <= 0.1 {
        snapped
    } else {
        value
    }
}

/// One axis of the hit-point placement (`zspatfptjawjvu`):
/// the face-normal axis is kept, otherwise `floor(v + 0.5)` when snapping,
/// the `0.5` grid when the smooth option is on, and the raw value otherwise.
pub fn placement_axis(value: f32, normal_axis: bool, snap: bool, smooth: bool) -> f32 {
    let value = finite(value);
    if normal_axis {
        value
    } else if snap {
        (value + 0.5).floor()
    } else if smooth {
        snap_half_grid(value)
    } else {
        value
    }
}

/// The point a spray is anchored to (`lumeemnroqerun`):
/// `block + (negative ? normal : 0) + normal * 0.005 - (normal == 0 ? 0.5 : 0)`
/// per axis, then snapped by [`placement_axis`].
///
/// `facing` is a block-face name; an unknown name falls back to `north`.
pub fn placement_point(block: [i32; 3], facing: &str, snap: bool, smooth: bool) -> [f32; 3] {
    let normal = facing_normal(facing).unwrap_or([0.0, 0.0, -1.0]);
    let mut point = [0.0f32; 3];
    for axis in 0..3 {
        let offset = normal[axis];
        let mut value = block[axis] as f32;
        if offset < 0.0 {
            value += offset;
        }
        value += offset * SPRAY_NORMAL_LIFT;
        if offset == 0.0 {
            value -= 0.5;
        }
        point[axis] = placement_axis(value, offset != 0.0, snap, smooth);
    }
    point
}

/// Head yaw for a spray quad (`rhjeereivstxie`): only the up/down faces rotate,
/// interpolated between the previous and current head yaw, negated for `down`,
/// snapped to 90-degree steps when requested.
pub fn spray_rotation(
    facing: &str,
    previous_head_yaw: f32,
    head_yaw: f32,
    partial: f32,
    snap: bool,
) -> f32 {
    let normal = facing_normal(facing).unwrap_or([0.0, 0.0, -1.0]);
    if normal[1] == 0.0 {
        return 0.0;
    }
    let partial = if partial.is_finite() {
        partial.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let previous = finite(previous_head_yaw);
    let current = finite(head_yaw);
    let mut yaw = previous + (current - previous) * partial;
    if normal[1] < 0.0 {
        yaw = -yaw;
    }
    if snap {
        java_round(yaw / 90.0) * 90.0
    } else {
        yaw
    }
}

/// Snap a rotation to a multiple of 90 when it is within 5% of a quarter turn
/// ([`ROTATION_SNAP_TOLERANCE_DEGREES`], i.e. 4.5 degrees), including across the
/// wrap.
pub fn snap_rotation(rotation: f32, snap: bool) -> f32 {
    if !snap || !rotation.is_finite() {
        return rotation;
    }
    let remainder = rotation.rem_euclid(90.0);
    if remainder <= ROTATION_SNAP_TOLERANCE_DEGREES
        || remainder >= 90.0 - ROTATION_SNAP_TOLERANCE_DEGREES
    {
        java_round(rotation / 90.0) * 90.0
    } else {
        rotation
    }
}

/// Row-major 4x4 matrix (column-vector convention: `p' = M * p`).
pub type Mat4 = [[f32; 4]; 4];

pub const IDENTITY_MAT4: Mat4 = [
    [1.0, 0.0, 0.0, 0.0],
    [0.0, 1.0, 0.0, 0.0],
    [0.0, 0.0, 1.0, 0.0],
    [0.0, 0.0, 0.0, 1.0],
];

/// `a * b` (apply `b` first).
pub fn mat4_mul(a: &Mat4, b: &Mat4) -> Mat4 {
    let mut out = [[0.0f32; 4]; 4];
    for row in 0..4 {
        for col in 0..4 {
            let mut sum = 0.0f32;
            for k in 0..4 {
                sum += a[row][k] * b[k][col];
            }
            out[row][col] = sum;
        }
    }
    out
}

pub fn mat4_translate(x: f32, y: f32, z: f32) -> Mat4 {
    let mut m = IDENTITY_MAT4;
    m[0][3] = x;
    m[1][3] = y;
    m[2][3] = z;
    m
}

pub fn mat4_rotate_x(degrees: f32) -> Mat4 {
    let (sin, cos) = degrees.to_radians().sin_cos();
    let mut m = IDENTITY_MAT4;
    m[1][1] = cos;
    m[1][2] = -sin;
    m[2][1] = sin;
    m[2][2] = cos;
    m
}

pub fn mat4_rotate_y(degrees: f32) -> Mat4 {
    let (sin, cos) = degrees.to_radians().sin_cos();
    let mut m = IDENTITY_MAT4;
    m[0][0] = cos;
    m[0][2] = sin;
    m[2][0] = -sin;
    m[2][2] = cos;
    m
}

pub fn mat4_rotate_z(degrees: f32) -> Mat4 {
    let (sin, cos) = degrees.to_radians().sin_cos();
    let mut m = IDENTITY_MAT4;
    m[0][0] = cos;
    m[0][1] = -sin;
    m[1][0] = sin;
    m[1][1] = cos;
    m
}

/// The block face's `toYRot` (south 0, west 90, north 180, east 270).
fn facing_y_rot(facing: &str) -> f32 {
    match facing.trim().to_ascii_lowercase().as_str() {
        "south" => 0.0,
        "west" => 90.0,
        "north" => 180.0,
        "east" => 270.0,
        _ => 0.0,
    }
}

/// The placement matrix (`ctkcwonrpxcuve.giueeghnvtkste` / `method28`):
/// translate to the lifted face point, rotate (horizontal: Y then Z;
/// vertical: X by the direction, Y 180, Z), then translate by `-0.5` on every
/// axis so the quad's `[0, 1]` coordinates are centred on the anchor.
pub fn placement_matrix(pos: [f32; 3], facing: &str, rotation: f32) -> Mat4 {
    let normal = facing_normal(facing).unwrap_or([0.0, 0.0, -1.0]);
    let rotation = finite(rotation);
    let mut m = mat4_translate(
        pos[0] - 0.995 * normal[0] + 0.5,
        pos[1] - 0.995 * normal[1] + 0.5,
        pos[2] - 0.995 * normal[2] + 0.5,
    );
    if normal[1] == 0.0 {
        m = mat4_mul(&m, &mat4_rotate_y(180.0 - facing_y_rot(facing)));
        m = mat4_mul(&m, &mat4_rotate_z(180.0 + rotation));
    } else {
        let direction = if normal[1] > 0.0 { 1.0 } else { -1.0 };
        m = mat4_mul(&m, &mat4_rotate_x(-90.0 * direction));
        m = mat4_mul(&m, &mat4_rotate_y(180.0));
        m = mat4_mul(&m, &mat4_rotate_z(rotation));
    }
    mat4_mul(&m, &mat4_translate(-0.5, -0.5, -0.5))
}

fn column(m: &Mat4, col: usize) -> [f32; 3] {
    [m[0][col], m[1][col], m[2][col]]
}

fn translation(m: &Mat4) -> [f32; 3] {
    [m[0][3], m[1][3], m[2][3]]
}

fn normalize3(v: [f32; 3]) -> [f32; 3] {
    let length = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    if length > 0.0 && length.is_finite() {
        [v[0] / length, v[1] / length, v[2] / length]
    } else {
        [0.0, 0.0, 1.0]
    }
}

/// Quad corners from a placement matrix (`etxzepahdiifcv`): the matrix
/// translation is the centre, shifted by `offset + half size` along the
/// normalised right/up columns, then four corners at `± half` along them.
///
/// Corner order matches [`spray_quad`]: bottom-left, bottom-right, top-right,
/// top-left as seen from outside.
pub fn spray_quad_matrix(spec: &SpraySpec, matrix: &Mat4) -> [[f32; 3]; 4] {
    let right = normalize3(column(matrix, 0));
    let up = normalize3(column(matrix, 1));
    let mut centre = translation(matrix);
    let half_w = spec.width.max(1) as f32 * BLOCK_UNITS * 0.5;
    let half_h = spec.height.max(1) as f32 * BLOCK_UNITS * 0.5;
    for axis in 0..3 {
        centre[axis] += right[axis] * (spec.offset_x + half_w)
            + up[axis] * (spec.offset_y + half_h);
    }
    let corner = |sx: f32, sy: f32| {
        [
            centre[0] + right[0] * half_w * sx + up[0] * half_h * sy,
            centre[1] + right[1] * half_w * sx + up[1] * half_h * sy,
            centre[2] + right[2] * half_w * sx + up[2] * half_h * sy,
        ]
    };
    [
        corner(-1.0, -1.0),
        corner(1.0, -1.0),
        corner(1.0, 1.0),
        corner(-1.0, 1.0),
    ]
}

/// One drawn spray (`wgjdrjcomfmdfh`).
#[derive(Debug, Clone, PartialEq)]
pub struct SprayPlacement {
    pub spec_id: i32,
    pub pos: [f32; 3],
    /// Unit face normal.
    pub facing: [f32; 3],
    /// Degrees, `0..360`.
    pub rotation: f32,
    pub corners: [[f32; 3]; 4],
    pub expires_at_tick: u64,
    /// Overlapping-spray index, `1..=8`.
    pub layer: u32,
}

impl SprayPlacement {
    /// True once the world tick reaches the expiry.
    pub fn expired(&self, tick: u64) -> bool {
        tick >= self.expires_at_tick
    }

    /// The draw-time shrink factor `1 - age_ms * 0.001`, floored at zero.
    pub fn age_factor(&self, age_ms: f32) -> f32 {
        if !age_ms.is_finite() {
            return 1.0;
        }
        (1.0 - age_ms * 0.001).max(0.0)
    }

    /// The position the quad is drawn at, `age_ms` after placement:
    /// `pos - ageFactor * offset + 0.5` per axis (`research/51` §6.5).
    pub fn faded_position(&self, offset: [f32; 3], age_ms: f32) -> [f32; 3] {
        let factor = self.age_factor(age_ms);
        [
            self.pos[0] - factor * offset[0] + 0.5,
            self.pos[1] - factor * offset[1] + 0.5,
            self.pos[2] - factor * offset[2] + 0.5,
        ]
    }
}

/// Result of the per-cell occlusion walk.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Occlusion {
    /// True when no cell was clipped.
    pub all_kept: bool,
    /// Block cells that project inside the quad and are solid.
    pub kept: Vec<[i32; 3]>,
    /// A cell projected inside but was not solid (non-strict mode).
    pub clipped: bool,
    /// The scan hit the cell backstop.
    pub truncated: bool,
}

fn aabb(corners: &[[f32; 3]; 4]) -> ([f32; 3], [f32; 3]) {
    let mut min = [f32::INFINITY; 3];
    let mut max = [f32::NEG_INFINITY; 3];
    for corner in corners {
        for axis in 0..3 {
            min[axis] = min[axis].min(corner[axis]);
            max[axis] = max[axis].max(corner[axis]);
        }
    }
    (min, max)
}

/// Walk every block cell the quad's AABB touches and test whether its centre
/// projects inside the quad.
///
/// `is_solid` decides whether a cell counts as blocking. In strict mode a
/// non-solid cell that projects inside returns `None` (the spray would float);
/// otherwise it marks [`Occlusion::clipped`]. Cells are scanned with a per-axis
/// and total backstop so a hostile huge `width` cannot hang the caller; real
/// one-block sprays never truncate.
pub fn occlusion_cells(
    corners: &[[f32; 3]; 4],
    is_solid: impl Fn([i32; 3]) -> bool,
    strict: bool,
) -> Option<Occlusion> {
    let (min, max) = aabb(corners);
    if !min.iter().chain(max.iter()).all(|value| value.is_finite()) {
        return Some(Occlusion {
            all_kept: true,
            ..Occlusion::default()
        });
    }
    let centre = [
        corners.iter().map(|c| c[0]).sum::<f32>() / 4.0,
        corners.iter().map(|c| c[1]).sum::<f32>() / 4.0,
        corners.iter().map(|c| c[2]).sum::<f32>() / 4.0,
    ];
    let right = normalize3([
        corners[1][0] - corners[0][0],
        corners[1][1] - corners[0][1],
        corners[1][2] - corners[0][2],
    ]);
    let up = normalize3([
        corners[3][0] - corners[0][0],
        corners[3][1] - corners[0][1],
        corners[3][2] - corners[0][2],
    ]);
    let half_w = 0.5 * ((corners[1][0] - corners[0][0]).powi(2)
        + (corners[1][1] - corners[0][1]).powi(2)
        + (corners[1][2] - corners[0][2]).powi(2))
    .sqrt();
    let half_h = 0.5 * ((corners[3][0] - corners[0][0]).powi(2)
        + (corners[3][1] - corners[0][1]).powi(2)
        + (corners[3][2] - corners[0][2]).powi(2))
    .sqrt();

    let mut result = Occlusion {
        all_kept: true,
        ..Occlusion::default()
    };
    let low = [
        min[0].floor() as i64,
        min[1].floor() as i64,
        min[2].floor() as i64,
    ];
    let mut high = [
        max[0].floor() as i64,
        max[1].floor() as i64,
        max[2].floor() as i64,
    ];
    for axis in 0..3 {
        let span = high[axis].saturating_sub(low[axis]).saturating_add(1);
        if span > MAX_OCCLUSION_CELLS_PER_AXIS {
            high[axis] = low[axis].saturating_add(MAX_OCCLUSION_CELLS_PER_AXIS - 1);
            result.truncated = true;
        }
    }
    let mut scanned = 0usize;
    let mut x = low[0];
    while x <= high[0] {
        let mut y = low[1];
        while y <= high[1] {
            let mut z = low[2];
            while z <= high[2] {
                if scanned >= MAX_OCCLUSION_CELLS {
                    result.truncated = true;
                    return Some(result);
                }
                scanned += 1;
                let cell = [x as i32, y as i32, z as i32];
                let point = [x as f32 + 0.5, y as f32 + 0.5, z as f32 + 0.5];
                let relative = [
                    point[0] - centre[0],
                    point[1] - centre[1],
                    point[2] - centre[2],
                ];
                let along_right = relative[0] * right[0]
                    + relative[1] * right[1]
                    + relative[2] * right[2];
                let along_up = relative[0] * up[0]
                    + relative[1] * up[1]
                    + relative[2] * up[2];
                if along_right.abs() <= half_w && along_up.abs() <= half_h {
                    if is_solid(cell) {
                        result.kept.push(cell);
                    } else if strict {
                        return None;
                    } else {
                        result.clipped = true;
                        result.all_kept = false;
                    }
                }
                z = z.saturating_add(1);
            }
            y = y.saturating_add(1);
        }
        x = x.saturating_add(1);
    }
    Some(result)
}

fn boxes_overlap(a: &[[f32; 3]; 4], b: &[[f32; 3]; 4], facing: [f32; 3]) -> bool {
    let (a_min, a_max) = aabb(a);
    let (b_min, b_max) = aabb(b);
    for axis in 0..3 {
        // Projected-box test: the face-normal axis is the stacking axis and
        // does not separate two sprays on the same face.
        if facing[axis].abs() > 0.5 {
            continue;
        }
        if a_min[axis] > b_max[axis] || b_min[axis] > a_max[axis] {
            return false;
        }
    }
    true
}

/// Overlap level for a new spray: one plus the number of already-placed sprays
/// on the same facing whose quads overlap it, short-circuiting to `MAX_OVERLAP + 1`
/// once eight overlap (`vibyyftmekqlqb`).
///
/// The source uses a projected-box test; this uses the corner AABBs, which is
/// conservative for axis-aligned sprays and never under-counts a true overlap
/// on the same plane.
pub fn overlap_level(
    existing: &[SprayPlacement],
    facing: [f32; 3],
    corners: &[[f32; 3]; 4],
) -> u32 {
    let mut overlapping = 0u32;
    for placed in existing {
        if placed.facing != facing {
            continue;
        }
        if boxes_overlap(corners, &placed.corners, facing) {
            overlapping += 1;
            if overlapping >= MAX_OVERLAP {
                return MAX_OVERLAP + 1;
            }
        }
    }
    overlapping + 1
}

/// Build a placement (`zxftppqtcixsbv`): overlap level first, then the strict
/// occlusion test, then expiry `duration` ticks out (`600` when the spec has
/// none). Returns `None` when the face is already full or the quad floats.
pub fn place(
    spec: &SpraySpec,
    pos: [f32; 3],
    facing: &str,
    rotation: f32,
    now_tick: u64,
    existing: &[SprayPlacement],
    is_solid: impl Fn([i32; 3]) -> bool,
) -> Option<SprayPlacement> {
    let normal = facing_normal(facing)?;
    let matrix = placement_matrix(pos, facing, rotation);
    let corners = spray_quad_matrix(spec, &matrix);
    let layer = overlap_level(existing, normal, &corners);
    if layer > MAX_OVERLAP {
        return None;
    }
    occlusion_cells(&corners, is_solid, true)?;
    let duration = if spec.duration_ticks > 0 {
        spec.duration_ticks as u64
    } else {
        DEFAULT_DURATION_TICKS
    };
    Some(SprayPlacement {
        spec_id: spec.id,
        pos,
        facing: normal,
        rotation: finite(rotation).rem_euclid(360.0),
        corners,
        expires_at_tick: now_tick.saturating_add(duration),
        layer,
    })
}

/// Keep at most `max` active sprays: drop from the front, then push
/// (`veqcetqhblgmbc`).
pub fn push_placement(list: &mut Vec<SprayPlacement>, placement: SprayPlacement, max: usize) {
    if max == 0 {
        return;
    }
    while list.len() >= max {
        list.remove(0);
    }
    list.push(placement);
}

/// One spray bound to a wheel slot (`equippedSprays[]`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct EquippedSpray {
    pub spray_id: i32,
    pub slot_id: u8,
}

/// The 8-slot equipped spray set.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SprayLoadout {
    slots: WheelLoadout<EquippedSpray>,
}

impl SprayLoadout {
    pub fn get(&self, slot: usize) -> Option<&EquippedSpray> {
        self.slots.get(slot)
    }

    /// Every equipped spray with a correct `slotId`, in slot order.
    pub fn equipped(&self) -> Vec<EquippedSpray> {
        self.slots.iter().map(|(_, spray)| spray.clone()).collect()
    }

    pub fn equipped_ids(&self) -> Vec<i32> {
        self.slots.iter().map(|(_, spray)| spray.spray_id).collect()
    }

    pub fn used_slots(&self) -> Vec<usize> {
        self.slots.used_slots()
    }

    pub fn first_free(&self) -> Option<usize> {
        self.slots.first_free()
    }

    pub fn len(&self) -> usize {
        self.slots.len()
    }

    pub fn is_empty(&self) -> bool {
        self.slots.is_empty()
    }

    /// `add(slot, newSlot, sprayId)`: same swap semantics as the emote wheel.
    pub fn add(
        &mut self,
        slot: usize,
        current: Option<usize>,
        spray_id: i32,
    ) -> Result<LoadoutOutcome<EquippedSpray>, LoadoutError> {
        let value = EquippedSpray {
            spray_id,
            slot_id: slot as u8,
        };
        let outcome = self.slots.add(slot, current, value)?;
        self.reindex();
        Ok(outcome)
    }

    pub fn remove(&mut self, slot: usize) -> Option<EquippedSpray> {
        self.slots.remove(slot)
    }

    pub fn clear(&mut self) {
        self.slots.clear();
    }

    fn reindex(&mut self) {
        for (slot, spray) in self.slots.iter_mut() {
            spray.slot_id = slot as u8;
        }
    }
}

/// Rotation after one mouse-wheel notch while placing: the source adds `+2`
/// for a non-negative wheel delta and `-2` for a negative one, wrapped to
/// `[0, 360)`.
pub fn wheel_rotation(rotation: f32, wheel_delta: i32) -> f32 {
    let rotation = finite(rotation).rem_euclid(360.0);
    let step = if wheel_delta < 0 {
        -ROTATION_WHEEL_STEP_DEGREES
    } else {
        ROTATION_WHEEL_STEP_DEGREES
    };
    (rotation + step).rem_euclid(360.0)
}

/// Block cells a spray of `width` x `height` blocks covers (at least one each).
pub fn covered_blocks(width: u32, height: u32) -> usize {
    (width.max(1) as usize).saturating_mul(height.max(1) as usize)
}

/// Placement validity: a real surface was hit, the quad covers at most
/// [`MAX_COVERED_BLOCKS`] cells, and every covered cell accepts it (with
/// `can_cover` the spray may paint over rejects instead of being refused).
pub fn spray_placement_valid(
    width: u32,
    height: u32,
    hit_valid_surface: bool,
    can_cover: bool,
    rejected_blocks: usize,
) -> bool {
    let blocks = covered_blocks(width, height);
    hit_valid_surface
        && blocks > 0
        && blocks <= MAX_COVERED_BLOCKS
        && (rejected_blocks == 0 || (can_cover && rejected_blocks <= blocks))
}

/// Effective active-spray limit: the runtime setting, or the default of one.
pub fn effective_max_active_sprays(configured: Option<usize>) -> usize {
    configured.unwrap_or(MAX_ACTIVE_SPRAYS_DEFAULT)
}

/// Tolerant wire shape: every field optional, unknown keys ignored by serde.
#[derive(Debug, Default, Deserialize)]
struct RawSpray {
    #[serde(default)]
    id: Option<i32>,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    resource: Option<String>,
    #[serde(default, rename = "canCover")]
    can_cover: Option<bool>,
    #[serde(default)]
    animated: Option<bool>,
    #[serde(default)]
    glowing: Option<bool>,
    #[serde(default, rename = "particleColor")]
    particle_color: Option<serde_json::Value>,
    #[serde(default)]
    width: Option<u32>,
    #[serde(default)]
    height: Option<u32>,
    #[serde(default, rename = "offsetX")]
    offset_x: Option<f32>,
    #[serde(default, rename = "offsetY")]
    offset_y: Option<f32>,
    #[serde(default, rename = "durationTicks")]
    duration_ticks: Option<i32>,
    #[serde(default, rename = "durationMilliseconds")]
    duration_ms: Option<i32>,
}

#[derive(Debug, Default, Deserialize)]
struct RawBadge {
    #[serde(default)]
    id: Option<i32>,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    description: Option<String>,
    #[serde(default)]
    resource: Option<String>,
    #[serde(default, rename = "releasedAt")]
    released_at: Option<String>,
    #[serde(default)]
    animated: Option<bool>,
}

#[cfg(test)]
mod tests {
    use super::*;

    const SYNTHETIC: &str = r##"[
        {"id": 103, "name": "Happy Holidays!", "resource": "lunar:sprays/happy_holiday.webp",
         "canCover": true, "animated": false, "glowing": false, "particleColor": "B11E31",
         "width": 1, "height": 1, "offsetX": null, "offsetY": null,
         "durationTicks": null, "durationMilliseconds": null},
        {"id": 34, "name": "Rocket", "resource": "lunar:sprays/rocket.webp",
         "canCover": false, "animated": true, "glowing": true, "particleColor": "#E18D43",
         "width": 2, "height": 3, "offsetX": 0.25, "offsetY": -0.5,
         "durationTicks": 200, "durationMilliseconds": 10000},
        {"id": 1, "name": "FX's Logo", "resource": "lunar:sprays/fx.webp",
         "particleColor": 170000, "extra": [1, 2, 3]},
        {}
    ]"##;

    const BADGES: &str = r#"[
        {"id": 357, "name": "Translator", "description": "", "resource": "lunar:badges/translators.webp",
         "releasedAt": "2026-11-25T20:16:58.537Z", "animated": false},
        {"id": 1, "name": "Trophy", "description": "OG badge", "resource": "lunar:badges/trophy.webp",
         "releasedAt": "2025-09-01T04:00:00.000Z", "animated": true},
        {"id": 9, "name": "Plain", "unknown": {"ignored": true}}
    ]"#;

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "ojbs-cosmetics-sprays-{tag}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn write_file(root: &Path, path: PathBuf, json: &str) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, json).unwrap();
        let _ = root;
    }

    fn root_with(dir: &Path, sprays: &str, badges: &str) -> PathBuf {
        let root = dir.join("lunar");
        write_file(&root, sprays_path(&root), sprays);
        write_file(&root, badges_path(&root), badges);
        root
    }

    fn load_sprays(dir: &Path, json: &str) -> Result<SprayCatalog, CatalogError> {
        let root = dir.join("lunar");
        write_file(&root, sprays_path(&root), json);
        SprayCatalog::load(&root)
    }

    fn load_badges(dir: &Path, json: &str) -> Result<BadgeCatalog, CatalogError> {
        let root = dir.join("lunar");
        write_file(&root, badges_path(&root), json);
        BadgeCatalog::load(&root)
    }

    #[test]
    fn parses_synthetic_sprays_and_every_helper() {
        let dir = temp_dir("spray-helpers");
        let catalog = load_sprays(&dir, SYNTHETIC).unwrap();
        assert_eq!(catalog.sprays.len(), 4);

        let holiday = catalog.find(103).unwrap();
        assert_eq!(holiday.name, "Happy Holidays!");
        assert_eq!(holiday.resource, "lunar:sprays/happy_holiday.webp");
        assert!(holiday.can_cover);
        assert!(!holiday.animated);
        assert!(!holiday.glowing);
        assert_eq!(holiday.particle_color, Some(0xB11E31));
        assert_eq!((holiday.width, holiday.height), (1, 1));
        assert_eq!((holiday.offset_x, holiday.offset_y), (0.0, 0.0));
        assert_eq!((holiday.duration_ticks, holiday.duration_ms), (0, 0));

        let rocket = catalog.find(34).unwrap();
        assert_eq!(rocket.particle_color, Some(0xE18D43), "leading # accepted");
        assert_eq!((rocket.width, rocket.height), (2, 3));
        assert_eq!((rocket.offset_x, rocket.offset_y), (0.25, -0.5));
        assert_eq!((rocket.duration_ticks, rocket.duration_ms), (200, 10_000));

        assert_eq!(catalog.find(1).unwrap().particle_color, Some(170_000), "numeric colour accepted");
        let empty = catalog.find(0).unwrap();
        assert!(empty.name.is_empty());
        assert_eq!((empty.width, empty.height), (1, 1), "missing size defaults to one block");

        let animated: Vec<i32> = catalog.animated().map(|spray| spray.id).collect();
        assert_eq!(animated, vec![34]);
        assert_eq!(catalog.by_name("HAPPY holidays!").unwrap().id, 103);
        assert!(catalog.by_name("nope").is_none());
        assert!(catalog.find(999).is_none());
        assert_eq!(
            catalog.summary(),
            "sprays=4 animated=1 glowing=1 can_cover=1 particle_color=3"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn parses_synthetic_badges_and_every_helper() {
        let dir = temp_dir("badge-helpers");
        let catalog = load_badges(&dir, BADGES).unwrap();
        assert_eq!(catalog.badges.len(), 3);

        let translator = catalog.find(357).unwrap();
        assert_eq!(translator.name, "Translator");
        assert_eq!(translator.resource, "lunar:badges/translators.webp");
        assert_eq!(translator.released_at.as_deref(), Some("2026-11-25T20:16:58.537Z"));
        assert!(!translator.animated);

        assert!(catalog.find(1).unwrap().animated);
        assert_eq!(catalog.by_name("trophy").unwrap().id, 1);
        assert!(catalog.by_name("nope").is_none());
        assert!(catalog.find(999).is_none());
        assert_eq!(catalog.animated().map(|b| b.id).collect::<Vec<_>>(), vec![1]);
        assert_eq!(catalog.latest().unwrap().id, 357);

        let plain = catalog.find(9).unwrap();
        assert!(plain.description.is_empty());
        assert!(plain.released_at.is_none());
        assert_eq!(
            catalog.summary(),
            "badges=3 animated=1 described=1 latest=357"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn wrapped_object_shape_and_empty_files_load() {
        let dir = temp_dir("wrapped");
        let sprays = load_sprays(&dir, r#"{"sprays": [{"id": 5, "name": "w"}]}"#).unwrap();
        assert_eq!(sprays.find(5).unwrap().name, "w");
        let badges = load_badges(&dir, r#"{"badges": [{"id": 6}]}"#).unwrap();
        assert_eq!(badges.find(6).unwrap().id, 6);

        assert!(load_sprays(&dir, "[]").unwrap().sprays.is_empty());
        assert!(load_badges(&dir, "{}").unwrap().badges.is_empty());
        assert_eq!(SprayCatalog::default().summary(), "sprays=0 animated=0 glowing=0 can_cover=0 particle_color=0");
        assert_eq!(BadgeCatalog::default().summary(), "badges=0 animated=0 described=0 latest=0");
        assert!(BadgeCatalog::default().latest().is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn missing_files_are_io_errors() {
        let dir = temp_dir("missing");
        let root = dir.join("lunar");
        match SprayCatalog::load(&root).unwrap_err() {
            CatalogError::Io { path, .. } => assert_eq!(path, sprays_path(&root)),
            other => panic!("expected Io, got {other:?}"),
        }
        match BadgeCatalog::load(&root).unwrap_err() {
            CatalogError::Io { path, .. } => assert_eq!(path, badges_path(&root)),
            other => panic!("expected Io, got {other:?}"),
        }
        assert!(CatalogError::Io { path: PathBuf::from("x"), error: "denied".into() }
            .to_string()
            .contains("cannot read"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn malformed_json_is_a_json_error() {
        let dir = temp_dir("malformed");
        for (tag, text) in [
            ("empty", ""),
            ("truncated", "[{\"id\": 1"),
            ("number", "42"),
            ("string", "\"nope\""),
            ("entries-not-array", "{\"sprays\": \"nope\"}"),
            ("bad-id", "[{\"id\": \"seven\"}]"),
            ("bad-width", "[{\"width\": -1}]"),
        ] {
            match load_sprays(&dir, text) {
                Err(CatalogError::Json { path, .. }) => {
                    assert_eq!(path, sprays_path(&dir.join("lunar")), "{tag}")
                }
                other => panic!("{tag}: expected Json error, got {other:?}"),
            }
        }
        for (tag, text) in [
            ("empty", ""),
            ("top-level-object-of-wrong-type", "{\"badges\": 4}"),
            ("bad-id", "[{\"id\": \"x\"}]"),
        ] {
            match load_badges(&dir, text) {
                Err(CatalogError::Json { path, .. }) => {
                    assert_eq!(path, badges_path(&dir.join("lunar")), "{tag}")
                }
                other => panic!("{tag}: expected Json error, got {other:?}"),
            }
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn sprays_json(count: usize) -> String {
        let entries: Vec<String> = (0..count)
            .map(|i| format!(r#"{{"id":{i},"name":"s{i}","resource":"lunar:sprays/{i}.webp"}}"#))
            .collect();
        format!("[{}]", entries.join(","))
    }

    fn badges_json(count: usize) -> String {
        let entries: Vec<String> = (0..count)
            .map(|i| format!(r#"{{"id":{i},"name":"b{i}"}}"#))
            .collect();
        format!("[{}]", entries.join(","))
    }

    #[test]
    fn no_caps_on_entries_or_text() {
        let dir = temp_dir("caps");

        // Far past the old 256/512-entry ceilings: everything parses.
        assert_eq!(load_sprays(&dir, &sprays_json(2000)).unwrap().sprays.len(), 2000);
        assert_eq!(load_badges(&dir, &badges_json(2000)).unwrap().badges.len(), 2000);

        // Text is not capped: multi-byte and long fields round-trip whole.
        let long = "x".repeat(5000);
        let catalog = load_sprays(&dir, &format!(r#"[{{"id":1,"name":"{long}","resource":"{long}"}}]"#)).unwrap();
        assert_eq!(catalog.sprays[0].name.chars().count(), 5000);
        assert_eq!(catalog.sprays[0].resource.chars().count(), 5000);

        let exact = "é".repeat(5000);
        let catalog = load_badges(
            &dir,
            &format!(r#"[{{"name":"{exact}","description":"{long}","resource":"{long}","releasedAt":"{long}"}}]"#),
        )
        .unwrap();
        assert_eq!(catalog.badges[0].name.chars().count(), 5000);
        assert_eq!(catalog.badges[0].description.chars().count(), 5000);
        assert_eq!(catalog.badges[0].resource.chars().count(), 5000);
        assert_eq!(catalog.badges[0].released_at.as_deref().unwrap().chars().count(), 5000);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn resolves_lunar_assets_and_rejects_unsafe_paths() {
        let dir = temp_dir("assets");
        let root = root_with(&dir, SYNTHETIC, BADGES);
        let catalog = SprayCatalog::load(&root).unwrap();

        // Base textures tree: two of four sprays exist (one via JIT only).
        let base = root.join("textures/assets/lunar/sprays");
        std::fs::create_dir_all(&base).unwrap();
        std::fs::write(base.join("happy_holiday.webp"), b"webp").unwrap();
        std::fs::write(base.join("fx.webp"), b"webp").unwrap();
        assert_eq!(catalog.resolve_assets(&root), (2, 2));

        // JIT cache wins for the rocket spray.
        let jit = root.join("jit/assets/lunar-jit/sprays");
        std::fs::create_dir_all(&jit).unwrap();
        std::fs::write(jit.join("rocket.webp"), b"jit").unwrap();
        assert_eq!(catalog.resolve_assets(&root), (3, 1));

        // Badges: trophy exists, translators does not.
        let badge_base = root.join("textures/assets/lunar/badges");
        std::fs::create_dir_all(&badge_base).unwrap();
        std::fs::write(badge_base.join("trophy.webp"), b"webp").unwrap();
        let badges = BadgeCatalog::load(&root).unwrap();
        assert_eq!(badges.resolve_assets(&root), (1, 2));

        // Unsafe resources never resolve, even if a same-named file exists.
        let hostile = SprayCatalog {
            sprays: vec![
                SpraySpec { id: 1, resource: "minecraft:sprays/fx.webp".into(), ..Default::default() },
                SpraySpec { id: 2, resource: "lunar:../fx.webp".into(), ..Default::default() },
                SpraySpec { id: 3, resource: "lunar:sprays\\fx.webp".into(), ..Default::default() },
                SpraySpec { id: 4, resource: "lunar:C:/Windows/win.ini".into(), ..Default::default() },
                SpraySpec { id: 5, resource: String::new(), ..Default::default() },
            ],
        };
        assert_eq!(hostile.resolve_assets(&root), (0, 5));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn facing_normals_for_all_six_faces() {
        assert_eq!(facing_normal("north"), Some([0.0, 0.0, -1.0]));
        assert_eq!(facing_normal("south"), Some([0.0, 0.0, 1.0]));
        assert_eq!(facing_normal("east"), Some([1.0, 0.0, 0.0]));
        assert_eq!(facing_normal("west"), Some([-1.0, 0.0, 0.0]));
        assert_eq!(facing_normal("up"), Some([0.0, 1.0, 0.0]));
        assert_eq!(facing_normal("down"), Some([0.0, -1.0, 0.0]));
        assert_eq!(facing_normal(" NORTH "), Some([0.0, 0.0, -1.0]));
        assert_eq!(facing_normal("sideways"), None);
        assert_eq!(facing_normal(""), None);
    }

    fn assert_quad(actual: [[f32; 3]; 4], expected: [[f32; 3]; 4]) {
        for (index, (got, want)) in actual.iter().zip(expected.iter()).enumerate() {
            for axis in 0..3 {
                assert!(
                    (got[axis] - want[axis]).abs() < 1e-5,
                    "corner {index} axis {axis}: got {got:?}, want {want:?}"
                );
            }
        }
    }

    /// 1x1 spray at the block-face centre, offsets zero, hand-computed corners.
    #[test]
    fn quad_math_all_six_faces() {
        let spec = SpraySpec { width: 1, height: 1, ..Default::default() };

        // north (-z): right = -x, up = +y, quad lifted to z = -0.1.
        assert_quad(
            spray_quad(&spec, "north"),
            [
                [1.0, 0.0, -0.1],
                [0.0, 0.0, -0.1],
                [0.0, 1.0, -0.1],
                [1.0, 1.0, -0.1]
            ]
        );
        // south (+z): right = +x, up = +y.
        assert_quad(
            spray_quad(&spec, "south"),
            [
                [0.0, 0.0, 1.1],
                [1.0, 0.0, 1.1],
                [1.0, 1.0, 1.1],
                [0.0, 1.0, 1.1]
            ]
        );
        // east (+x): right = -z, up = +y.
        assert_quad(
            spray_quad(&spec, "east"),
            [
                [1.1, 0.0, 1.0],
                [1.1, 0.0, 0.0],
                [1.1, 1.0, 0.0],
                [1.1, 1.0, 1.0]
            ]
        );
        // west (-x): right = +z, up = +y.
        assert_quad(
            spray_quad(&spec, "west"),
            [
                [-0.1, 0.0, 0.0],
                [-0.1, 0.0, 1.0],
                [-0.1, 1.0, 1.0],
                [-0.1, 1.0, 0.0]
            ]
        );
        // up (+y): right = +x, up = -z.
        assert_quad(
            spray_quad(&spec, "up"),
            [
                [0.0, 1.1, 1.0],
                [1.0, 1.1, 1.0],
                [1.0, 1.1, 0.0],
                [0.0, 1.1, 0.0]
            ]
        );
        // down (-y): right = +x, up = +z.
        assert_quad(
            spray_quad(&spec, "down"),
            [
                [0.0, -0.1, 0.0],
                [1.0, -0.1, 0.0],
                [1.0, -0.1, 1.0],
                [0.0, -0.1, 1.0]
            ]
        );
        // Unknown face falls back to north.
        assert_eq!(spray_quad(&spec, "sideways"), spray_quad(&spec, "north"));
    }

    #[test]
    fn quad_math_sizes_and_offsets() {
        let spec = SpraySpec { width: 2, height: 4, offset_x: 0.25, offset_y: -0.5, ..Default::default() };
        // north: centre = (0.5 - 0.25, 0.5 - 0.5, -0.1) = (0.25, 0.0, -0.1), half = (1, 2),
        // right = -x so the first corner is the +x edge.
        assert_quad(
            spray_quad(&spec, "north"),
            [
                [1.25, -2.0, -0.1],
                [-0.75, -2.0, -0.1],
                [-0.75, 2.0, -0.1],
                [1.25, 2.0, -0.1]
            ]
        );
        // Winding: (b - a) x (c - a) points along the face normal for every face.
        for face in ["north", "south", "east", "west", "up", "down"] {
            let q = spray_quad(&SpraySpec::default(), face);
            let edge1 = [q[1][0] - q[0][0], q[1][1] - q[0][1], q[1][2] - q[0][2]];
            let edge2 = [q[2][0] - q[0][0], q[2][1] - q[0][1], q[2][2] - q[0][2]];
            let cross = [
                edge1[1] * edge2[2] - edge1[2] * edge2[1],
                edge1[2] * edge2[0] - edge1[0] * edge2[2],
                edge1[0] * edge2[1] - edge1[1] * edge2[0],
            ];
            let normal = facing_normal(face).unwrap();
            let dot = cross[0] * normal[0] + cross[1] * normal[1] + cross[2] * normal[2];
            assert!(dot > 0.0, "{face}: winding faces the normal, dot={dot}");
        }
    }

    #[test]
    fn spray_placement_point_math() {
        // North: normal -z, so z = block - 1 - 0.005 and x/y sit at -0.5.
        assert_eq!(
            placement_point([3, -60, 7], "north", false, false),
            [2.5, -60.5, 5.995]
        );
        // Snapping rounds the two non-normal axes, the normal axis stays exact.
        assert_eq!(
            placement_point([3, -60, 7], "north", true, false),
            [3.0, -60.0, 5.995]
        );
        // South: normal +z.
        assert_eq!(
            placement_point([3, -60, 7], "south", false, false),
            [2.5, -60.5, 7.005]
        );
        // Up: normal +y, so y gets the tiny lift instead.
        assert_eq!(
            placement_point([3, -60, 7], "up", false, false),
            [2.5, -59.995, 6.5]
        );
        assert_eq!(
            placement_point([3, -60, 7], "up", true, false),
            [3.0, -59.995, 7.0]
        );
        // Smooth mode only rounds to the half grid within 0.1.
        assert_eq!(placement_point([3, -60, 7], "north", false, true), [2.5, -60.5, 5.995]);
        assert_eq!(placement_axis(2.44, false, false, true), 2.5);
        assert_eq!(placement_axis(2.39, false, false, true), 2.39);
        assert_eq!(placement_axis(2.39, true, false, true), 2.39);
        assert_eq!(snap_half_grid(0.4), 0.5);
        assert_eq!(snap_half_grid(0.39), 0.39);
        assert_eq!(snap_half_grid(-0.44), -0.5);
        assert_eq!(snap_half_grid(f32::NAN), 0.0);
    }

    #[test]
    fn spray_rotation_and_snapping() {
        // Horizontal faces never rotate.
        assert_eq!(spray_rotation("north", 10.0, 30.0, 0.5, false), 0.0);
        assert_eq!(spray_rotation("south", 10.0, 30.0, 0.5, true), 0.0);
        // Up: interpolated head yaw.
        assert_eq!(spray_rotation("up", 10.0, 30.0, 0.5, false), 20.0);
        assert_eq!(spray_rotation("up", 10.0, 30.0, 0.25, false), 15.0);
        // Down negates it.
        assert_eq!(spray_rotation("down", 10.0, 30.0, 0.5, false), -20.0);
        // Snap rounds to 90-degree steps.
        assert_eq!(spray_rotation("up", 20.0, 20.0, 0.0, true), 0.0);
        assert_eq!(spray_rotation("up", 50.0, 50.0, 0.0, true), 90.0);
        // Hostile partial clamps.
        assert_eq!(spray_rotation("up", 0.0, 10.0, f32::NAN, false), 0.0);

        assert_eq!(snap_rotation(90.03, true), 90.0);
        assert_eq!(snap_rotation(89.97, true), 90.0);
        assert_eq!(snap_rotation(45.0, true), 45.0);
        assert_eq!(snap_rotation(0.02, true), 0.0);
        assert_eq!(snap_rotation(359.99, true), 360.0);
        assert_eq!(snap_rotation(89.97, false), 89.97);
        assert!(snap_rotation(f32::NAN, true).is_nan());
    }

    #[test]
    fn placement_matrix_and_quad_geometry() {
        // South, rotation 0: origin maps to (x, y+1, z+0.005).
        let m = placement_matrix([0.0, 64.0, 10.0], "south", 0.0);
        let t = [m[0][3], m[1][3], m[2][3]];
        assert!((t[0] - 0.0).abs() < 1e-5);
        assert!((t[1] - 65.0).abs() < 1e-5);
        assert!((t[2] - 10.005).abs() < 1e-4);

        // North: the normal lift flips and the Y rotation is zero.
        let m = placement_matrix([0.0, 0.0, 0.0], "north", 0.0);
        assert!((m[0][3] - 1.0).abs() < 1e-5);
        assert!((m[1][3] - 1.0).abs() < 1e-5);
        assert!((m[2][3] - 0.995).abs() < 1e-4);

        // Every face yields an orthonormal right/up basis with col2 = right x up.
        for face in ["north", "south", "east", "west", "up", "down"] {
            let m = placement_matrix([1.0, 2.0, 3.0], face, 27.0);
            let right = normalize3(column(&m, 0));
            let up = normalize3(column(&m, 1));
            let forward = normalize3(column(&m, 2));
            let dot = right[0] * up[0] + right[1] * up[1] + right[2] * up[2];
            assert!(dot.abs() < 1e-5, "{face}: right . up = {dot}");
            for v in [right, up, forward] {
                let length = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
                assert!((length - 1.0).abs() < 1e-5, "{face}: unit");
            }
            let cross = [
                right[1] * up[2] - right[2] * up[1],
                right[2] * up[0] - right[0] * up[2],
                right[0] * up[1] - right[1] * up[0],
            ];
            for axis in 0..3 {
                assert!((cross[axis] - forward[axis]).abs() < 1e-5, "{face}: col2 = right x up");
            }
        }

        // Quad: 2x1 at the south face; corners are a rectangle with the
        // catalogue's width and height.
        let spec = SpraySpec {
            width: 2,
            height: 1,
            ..Default::default()
        };
        let m = placement_matrix([0.0, 64.0, 10.0], "south", 0.0);
        let q = spray_quad_matrix(&spec, &m);
        let edge = |a: [f32; 3], b: [f32; 3]| {
            ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
        };
        assert!((edge(q[0], q[1]) - 2.0).abs() < 1e-5, "width edge");
        assert!((edge(q[1], q[2]) - 1.0).abs() < 1e-5, "height edge");
        assert!((edge(q[0], q[2]) - edge(q[1], q[3])).abs() < 1e-5, "rectangle diagonals");
        for corner in &q {
            assert!((corner[2] - 10.005).abs() < 1e-4, "all corners on the face plane");
        }
        // Offsets move the whole quad along the face axes.
        let shifted = SpraySpec {
            offset_x: 0.25,
            offset_y: -0.5,
            ..spec
        };
        let q2 = spray_quad_matrix(&shifted, &m);
        assert!((q2[0][0] - (q[0][0] + 0.25)).abs() < 1e-5);
        assert!((q2[0][1] - (q[0][1] + 0.5)).abs() < 1e-5);
    }

    #[test]
    fn occlusion_walks_cells_and_respects_strict() {
        let corners = [
            [0.0, 0.0, 0.005],
            [2.0, 0.0, 0.005],
            [2.0, 2.0, 0.005],
            [0.0, 2.0, 0.005],
        ];
        let result = occlusion_cells(&corners, |_| true, true).unwrap();
        assert!(result.all_kept);
        assert!(!result.clipped);
        assert_eq!(result.kept.len(), 4, "cells 0..1 x 0..1 project inside");
        assert!(result.kept.contains(&[0, 0, 0]));
        assert!(result.kept.contains(&[1, 1, 0]));

        // One non-solid cell: strict refuses, lenient marks clipped.
        let hole = |cell: [i32; 3]| cell != [0, 1, 0];
        assert!(occlusion_cells(&corners, hole, true).is_none());
        let lenient = occlusion_cells(&corners, hole, false).unwrap();
        assert!(!lenient.all_kept);
        assert!(lenient.clipped);
        assert_eq!(lenient.kept.len(), 3);

        // Nothing solid at all, lenient: no kept cells.
        let empty = occlusion_cells(&corners, |_| false, false).unwrap();
        assert!(empty.kept.is_empty());
        assert!(empty.clipped);

        // A hostile huge quad is bounded and flagged as truncated.
        let huge = [
            [0.0, 0.0, 0.0],
            [1000.0, 0.0, 0.0],
            [1000.0, 0.001, 0.0],
            [0.0, 0.001, 0.0],
        ];
        let bounded = occlusion_cells(&huge, |_| true, false).unwrap();
        assert!(bounded.truncated);
        assert!(bounded.kept.len() <= MAX_OCCLUSION_CELLS_PER_AXIS as usize);

        // Non-finite corners: nothing to test, nothing kept.
        let invalid = [[f32::NAN; 3], [1.0; 3], [2.0; 3], [3.0; 3]];
        let result = occlusion_cells(&invalid, |_| true, true).unwrap();
        assert!(result.all_kept && result.kept.is_empty());
    }

    fn placement_at(corners: [[f32; 3]; 4], facing: [f32; 3]) -> SprayPlacement {
        SprayPlacement {
            spec_id: 1,
            pos: [0.0, 0.0, 0.0],
            facing,
            rotation: 0.0,
            corners,
            expires_at_tick: 600,
            layer: 1,
        }
    }

    #[test]
    fn overlap_levels_cap_at_eight_and_place_enforces_it() {
        let corners = [
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [1.0, 1.0, 0.0],
            [0.0, 1.0, 0.0],
        ];
        let south = [0.0, 0.0, 1.0];
        assert_eq!(overlap_level(&[], south, &corners), 1);
        let one = vec![placement_at(corners, south)];
        assert_eq!(overlap_level(&one, south, &corners), 2);
        // Another facing does not count.
        assert_eq!(overlap_level(&one, [0.0, 0.0, -1.0], &corners), 1);
        // Non-overlapping quads do not count.
        let far = [
            [10.0, 10.0, 0.0],
            [11.0, 10.0, 0.0],
            [11.0, 11.0, 0.0],
            [10.0, 11.0, 0.0],
        ];
        assert_eq!(overlap_level(&one, south, &far), 1);
        // Seven overlapping -> level 8 accepted; eight -> 9 rejected.
        let seven = vec![placement_at(corners, south); 7];
        assert_eq!(overlap_level(&seven, south, &corners), 8);
        let eight = vec![placement_at(corners, south); 8];
        assert_eq!(overlap_level(&eight, south, &corners), 9);

        let spec = SpraySpec {
            id: 42,
            width: 1,
            height: 1,
            ..Default::default()
        };
        let placed = place(&spec, [0.0, 0.0, 0.0], "south", 45.0, 100, &[], |_| true).unwrap();
        assert_eq!(placed.spec_id, 42);
        assert_eq!(placed.expires_at_tick, 700, "default 600 ticks");
        assert_eq!(placed.layer, 1);
        assert!((placed.rotation - 45.0).abs() < 1e-6);
        assert!(place(&spec, [0.0, 0.0, 0.0], "south", 0.0, 0, &eight, |_| true).is_none());
        // Strict occlusion: a floating quad is refused.
        assert!(place(&spec, [0.0, 0.0, 0.0], "south", 0.0, 0, &[], |_| false).is_none());
        // Unknown facing is refused.
        assert!(place(&spec, [0.0, 0.0, 0.0], "sideways", 0.0, 0, &[], |_| true).is_none());
        // A catalogue duration wins over the default.
        let timed = SpraySpec {
            duration_ticks: 200,
            ..spec
        };
        assert_eq!(
            place(&timed, [0.0, 0.0, 0.0], "south", 0.0, 5, &[], |_| true)
                .unwrap()
                .expires_at_tick,
            205
        );
    }

    #[test]
    fn placement_expiry_fade_and_list_trim() {
        let placed = placement_at([[0.0; 3]; 4], [0.0, 0.0, 1.0]);
        assert!(!placed.expired(599));
        assert!(placed.expired(600));
        assert!(placed.expired(601));
        assert_eq!(placed.age_factor(0.0), 1.0);
        assert!((placed.age_factor(250.0) - 0.75).abs() < 1e-6);
        assert_eq!(placed.age_factor(2000.0), 0.0);
        assert_eq!(placed.age_factor(f32::NAN), 1.0);
        let faded = placed.faded_position([1.0, 2.0, 3.0], 250.0);
        assert!((faded[0] + 0.25).abs() < 1e-6);
        assert!((faded[1] + 1.0).abs() < 1e-6);
        assert!((faded[2] + 1.75).abs() < 1e-6);

        let mut list = Vec::new();
        for id in 0..3 {
            push_placement(
                &mut list,
                SprayPlacement {
                    spec_id: id,
                    ..placed.clone()
                },
                2,
            );
        }
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].spec_id, 1, "oldest dropped");
        assert_eq!(list[1].spec_id, 2);
        // A zero max keeps nothing.
        push_placement(&mut list, placed.clone(), 0);
        assert_eq!(list.len(), 2);
    }

    /// Reads the real Lunar indexes when this machine has them; skips otherwise.
    /// Counts are printed, not pinned: a Lunar update may change them.
    #[test]
    fn real_lunar_sprays_and_badges_when_present() {
        let Some(root) = ojbs_core::cosmetics::default_lunar_root() else {
            eprintln!("skipping real spray test: no home directory");
            return;
        };

        let spray_file = sprays_path(&root);
        if !spray_file.is_file() {
            eprintln!("skipping real spray test: {} not present", spray_file.display());
        } else {
            let catalog = SprayCatalog::load(&root).expect("real spray catalogue loads");
            assert!(!catalog.sprays.is_empty(), "real spray catalogue is not empty");
            for spray in &catalog.sprays {
                assert!(catalog.find(spray.id).is_some());
                assert!(spray.width >= 1 && spray.height >= 1);
            }
            let (resolved, unresolved) = catalog.resolve_assets(&root);
            eprintln!(
                "spray scan: summary={:?} resolved={resolved} unresolved={unresolved}",
                catalog.summary()
            );
        }

        let badge_file = badges_path(&root);
        if !badge_file.is_file() {
            eprintln!("skipping real badge test: {} not present", badge_file.display());
            return;
        }
        let catalog = BadgeCatalog::load(&root).expect("real badge catalogue loads");
        assert!(!catalog.badges.is_empty(), "real badge catalogue is not empty");
        let first = &catalog.badges[0];
        assert!(catalog.find(first.id).is_some());
        assert!(catalog.by_name(&first.name).is_some());
        let latest = catalog.latest().expect("real badge catalogue has ids");
        assert!(latest.id >= 357, "latest real badge id moved backwards: {}", latest.id);
        let (resolved, unresolved) = catalog.resolve_assets(&root);
        eprintln!(
            "badge scan: summary={:?} resolved={resolved} unresolved={unresolved}",
            catalog.summary()
        );
        assert!(resolved > 0, "real badge resources resolve on disk");
    }

    #[test]
    fn spray_loadout_wheel_rotation_and_validity_math() {
        assert_eq!(SPRAY_SLOTS, 8);
        let mut loadout = SprayLoadout::default();
        assert!(loadout.is_empty());
        loadout.add(0, None, 7).unwrap();
        loadout.add(1, None, 8).unwrap();
        assert_eq!(loadout.equipped_ids(), vec![7, 8]);
        assert_eq!(loadout.get(1).unwrap().slot_id, 1);
        // Moving the slot-1 spray into slot 0 swaps.
        loadout.add(0, Some(1), 9).unwrap();
        assert_eq!(loadout.equipped_ids(), vec![9, 7]);
        assert_eq!(loadout.equipped()[1].slot_id, 1);
        assert_eq!(
            loadout.add(SPRAY_SLOTS, None, 1),
            Err(LoadoutError::SlotOutOfRange { slot: SPRAY_SLOTS })
        );
        let mut full = SprayLoadout::default();
        for slot in 0..SPRAY_SLOTS {
            full.add(slot, None, slot as i32).unwrap();
        }
        assert_eq!(full.first_free(), None);
        assert_eq!(full.add(0, None, 99), Err(LoadoutError::NoFreeSlot));
        full.remove(2);
        assert_eq!(full.first_free(), Some(2));
        full.clear();
        assert!(full.is_empty());
        let text = serde_json::to_string(&EquippedSpray { spray_id: 4, slot_id: 2 }).unwrap();
        assert_eq!(text, r#"{"sprayId":4,"slotId":2}"#);

        // Wheel notches: +-2 degrees, wrapped; the source's ternary adds +2
        // even for a zero delta.
        assert_eq!(wheel_rotation(10.0, -1), 8.0);
        assert_eq!(wheel_rotation(10.0, 1), 12.0);
        assert_eq!(wheel_rotation(10.0, 0), 12.0);
        assert_eq!(wheel_rotation(359.0, 1), 1.0);
        assert_eq!(wheel_rotation(f32::NAN, 1), 2.0);

        // Snap to 90 within 5% of a quarter turn (4.5 degrees).
        assert_eq!(ROTATION_SNAP_TOLERANCE_DEGREES, 4.5);
        assert_eq!(snap_rotation(86.0, true), 90.0);
        assert_eq!(snap_rotation(84.0, true), 84.0);
        assert_eq!(snap_rotation(274.5, true), 270.0);
        assert_eq!(snap_rotation(274.6, true), 274.6);
        assert_eq!(snap_rotation(86.0, false), 86.0);

        // Covered blocks and the 8-block ceiling.
        assert_eq!(covered_blocks(1, 1), 1);
        assert_eq!(covered_blocks(2, 4), 8);
        assert_eq!(covered_blocks(0, 0), 1, "at least one block");
        assert_eq!(covered_blocks(3, 3), 9);
        assert!(covered_blocks(u32::MAX, u32::MAX) >= MAX_COVERED_BLOCKS, "saturates");
        assert!(spray_placement_valid(2, 4, true, false, 0));
        assert!(!spray_placement_valid(3, 3, true, false, 0), "9 blocks is too many");
        assert!(!spray_placement_valid(2, 4, false, false, 0), "needs a surface");
        assert!(!spray_placement_valid(2, 4, true, false, 1), "rejected block refuses");
        assert!(spray_placement_valid(2, 4, true, true, 2), "canCover paints over");
        assert!(!spray_placement_valid(2, 4, true, false, 9), "rejects are bounded by the quad");

        // Max active sprays is runtime-adjustable, default one.
        assert_eq!(effective_max_active_sprays(None), 1);
        assert_eq!(effective_max_active_sprays(Some(3)), 3);
        assert_eq!(effective_max_active_sprays(Some(0)), 0);
    }
}