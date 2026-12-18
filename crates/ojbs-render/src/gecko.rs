//! GeckoLib/Bedrock model loading and posing: `.geo.json` geometry, `.anim.json`
//! animations and `.gek.json` descriptors, evaluated with the Molang subset in
//! [`crate::molang`].
//!
//! Produces render-ready quads: every cube is expanded to faces with corner positions in
//! block units (Bedrock's 16 model units = 1 block) and signed UV rectangles in texture
//! pixels.
//!
//! # Lunar conventions (`research/38` §1.2, §2.1, §4)
//!
//! - Bone and cube pivots have X negated before use, and Euler rotations are converted as
//!   `(-x, -y, +z)` degrees to radians.
//! - Euler rotations compose `Rz * Ry * Rx` (so X is applied to the point first).
//! - A bone's local transform is `T(pivot) * T(position) * S(scale) * Rz * Ry * Rx *
//!   T(-pivot)`; a cube's is `T(pivot) * Rz * Ry * Rx * T(-pivot)` under its bone.
//! - Channels are evaluated scale, rotation, translation (each X, Y, Z), matching the
//!   `SCALE(0) / ROTATION(1) / TRANSLATION(2)` stack order, so Molang assignments in one
//!   channel are visible to later ones.
//! - Texture dimensions are rounded to integers for UV math (`jetbmbffqokedr` rounds the
//!   option min/max), and UV rectangles are signed: Lunar swaps U start/end for
//!   non-mirrored faces and flips V for the down face (`swkvvhhscckmcu`).
//! - Keyframe values may be the vector form, a `{"0.0": ...}` timestamp map, per-axis
//!   lists, or `pre`/`post` objects; `catmullrom` segments rewrite their easing args from
//!   neighbouring keyframes (`meixzlmxnidcvr.imqemruczavcwb`).
//! - `loop` is honoured at pose time (`play_once` clamps, `hold_on_last_frame` pins,
//!   `loop` rewraps), and a zero/missing `animation_length` is derived from the keyframes.
//!
//! # Deliberately skipped (needs GL or the live game, `research/38` §7)
//!
//! - Gap 9, per-part split and `attached_bone` matrices: consumes `ModelRenderer` pivots
//!   from the live game and drives GL upload.
//! - Gap 10, CPU skinning (`vw` weights, IK, rest-inverse): that is the BOBJ armature
//!   loader, not GeckoLib; see [`crate::bobj`].
//! - Gap 11, cloth physics: solver plus shader-cloak pipeline.
//! - Gap 12, render types (translucent/outline/shader cloak, light/ARGB packing): GL state.
//! - Gap 15's dispatch half: instruction keyframes are parsed and queryable here, but the
//!   sound/particle handlers are game hooks.
//!
//! All parsing is fail-closed: bad JSON returns a typed error, never a panic. Unknown
//! keys are ignored so newer schema revisions stay loadable. Bone, cube, animation,
//! keyframe and instruction counts have no roof; containers grow via overflow-checked
//! allocation and the only rejections are malformed data and hierarchy cycles.

use std::collections::BTreeMap;
use std::path::Path;

use serde_json::Value;

use crate::molang::{self, MolangContext, MolangError};

/// Bedrock model units per block.
pub const UNITS_PER_BLOCK: f32 = 16.0;
/// Lunar's default transition length for every state machine (`aivoomjxwzijha`).
pub const DEFAULT_TRANSITION_TICKS: u32 = 10;

/// Why a GeckoLib asset could not be loaded or posed.
#[derive(Debug, Clone, PartialEq)]
pub enum GeckoError {
    /// File could not be read.
    Io(String),
    /// JSON was malformed or had the wrong shape.
    Json(String),
    /// A bound was exceeded. Retained for API compatibility; parsing no longer
    /// enforces a count cap.
    Limit(String),
    /// Bone hierarchy references a missing parent or contains a cycle.
    Hierarchy(String),
    /// A Molang expression failed to evaluate.
    Molang(MolangError),
}

impl std::fmt::Display for GeckoError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io(reason) => write!(f, "io: {reason}"),
            Self::Json(reason) => write!(f, "json: {reason}"),
            Self::Limit(reason) => write!(f, "limit: {reason}"),
            Self::Hierarchy(reason) => write!(f, "hierarchy: {reason}"),
            Self::Molang(err) => write!(f, "molang: {err}"),
        }
    }
}

impl std::error::Error for GeckoError {}

impl From<MolangError> for GeckoError {
    fn from(err: MolangError) -> Self {
        Self::Molang(err)
    }
}

/// One bone from a `.geo.json`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct GeoBone {
    pub name: String,
    pub parent: Option<String>,
    /// Pivot in model units, raw Bedrock space (X is negated when posed).
    pub pivot: [f32; 3],
    /// Rest rotation in degrees, raw Bedrock space.
    pub rotation: [f32; 3],
    /// Bone-level mirror flag; combined with each cube's own flag.
    pub mirror: bool,
    /// Bone-level inflate, used when a cube does not name its own.
    pub inflate: f32,
    pub cubes: Vec<GeoCube>,
}

/// One cube (box) from a `.geo.json`, all in model units.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct GeoCube {
    pub origin: [f32; 3],
    pub size: [f32; 3],
    pub pivot: [f32; 3],
    pub rotation: [f32; 3],
    /// Cube inflate; falls back to the owning bone's when absent.
    pub inflate: Option<f32>,
    /// Cube mirror; falls back to the owning bone's when absent.
    pub mirror: Option<bool>,
    /// Explicit per-face UV rects `[u, v, w, h]` in texture pixels, keyed by face name.
    /// When `None` the cube uses `box_uv`. Faces missing from the map are skipped
    /// (`igorarjafpguqu.oxuyrdmgvvawee` returns null).
    pub face_uv: Option<BTreeMap<String, [f32; 4]>>,
    /// Box UV origin `[u, v]` for the standard unwrap.
    pub box_uv: [f32; 2],
}

/// A parsed `.geo.json` (first geometry entry).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct GeoModel {
    pub identifier: String,
    /// Rounded to whole pixels: Lunar's UV math uses integer texture dimensions.
    pub texture_width: f32,
    pub texture_height: f32,
    pub bones: Vec<GeoBone>,
}

/// One keyframe segment: `from` at `time`, easing to `to` over `length` seconds.
#[derive(Debug, Clone, PartialEq)]
pub struct Keyframe {
    pub time: f32,
    pub length: f32,
    /// Molang value (JSON number, string expression, or boolean).
    pub from: Value,
    pub to: Value,
    /// Normalized easing name (`linear`, `easeinoutsine`, `catmullrom`, ...).
    pub easing: String,
    /// Easing arguments (`easingArgs`); `catmullrom` holds the neighbouring values.
    pub args: Vec<Value>,
}

/// The keyframe segments of one bone/channel/axis.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct KeyframeAxis {
    pub frames: Vec<Keyframe>,
}

impl KeyframeAxis {
    pub fn is_empty(&self) -> bool {
        self.frames.is_empty()
    }

    /// Value at `time`: the first keyframe's value before the first keyframe, `to` past
    /// the last, otherwise the eased interpolation of the segment that ends at the first
    /// keyframe at or after `time` (`wqovdxwzocifbj.tjpfyqpmhvdqgc`: the later keyframe
    /// carries the segment's `from`/`to`/easing).
    pub fn sample(&self, time: f32, ctx: &mut MolangContext) -> Result<Option<f32>, MolangError> {
        if self.frames.is_empty() {
            return Ok(None);
        }
        if time <= self.frames[0].time {
            return Ok(Some(molang::eval_value(&self.frames[0].from, ctx)?));
        }
        let index = match self.frames.iter().position(|frame| frame.time >= time) {
            Some(index) => index,
            None => {
                let last = &self.frames[self.frames.len() - 1];
                return Ok(Some(molang::eval_value(&last.to, ctx)?));
            }
        };
        let frame = &self.frames[index];
        let from = molang::eval_value(&frame.from, ctx)?;
        if frame.length <= 0.0 {
            return Ok(Some(molang::eval_value(&frame.to, ctx)?));
        }
        let progress = ((time - (frame.time - frame.length)) / frame.length).clamp(0.0, 1.0);
        if progress <= 0.0 {
            return Ok(Some(from));
        }
        let to = molang::eval_value(&frame.to, ctx)?;
        if frame.easing.eq_ignore_ascii_case("catmullrom") {
            // Catmull-Rom interpolates the value itself, not a 0..1 factor.
            let prev = match frame.args.first() {
                Some(value) => molang::eval_value(value, ctx)?,
                None => from,
            };
            let next = match frame.args.get(1) {
                Some(value) => molang::eval_value(value, ctx)?,
                None => to,
            };
            return Ok(Some(molang::hermite(progress, prev, from, to, next)));
        }
        let args: Vec<f32> = frame
            .args
            .iter()
            .map(|value| molang::eval_value(value, ctx))
            .collect::<Result<_, _>>()?;
        let eased = molang::ease(&frame.easing, progress, &args);
        Ok(Some(from + (to - from) * eased))
    }
}

/// Animation channels for one bone, each axis sampled independently.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct BoneChannels {
    pub position: Option<[KeyframeAxis; 3]>,
    pub rotation: Option<[KeyframeAxis; 3]>,
    pub scale: Option<[KeyframeAxis; 3]>,
}

/// Kind of animation instruction marker.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InstructionKind {
    Sound,
    Particle,
    Timeline,
}

/// A sound/particle/timeline marker at a time in an animation.
#[derive(Debug, Clone, PartialEq)]
pub struct Instruction {
    pub time: f32,
    pub kind: InstructionKind,
    /// Effect name (or timeline expression).
    pub effect: String,
}

/// One named animation.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct GeoAnimation {
    pub name: String,
    pub looped: AnimLoop,
    pub animation_length: f32,
    pub bones: BTreeMap<String, BoneChannels>,
    /// Instruction keyframes in time order (dispatch is a game hook, parsing is here).
    pub instructions: Vec<Instruction>,
}

impl GeoAnimation {
    /// Time inside the animation for a wall-clock time and playback speed, honouring
    /// `loop`: `play_once` clamps, `hold_on_last_frame` pins to the end, `loop` rewraps
    /// (`research/38` §4.2).
    pub fn time_at(&self, time_seconds: f32, speed: f32) -> f32 {
        let time = time_seconds * speed;
        let length = self.animation_length.max(0.0);
        if length <= 0.0 {
            return time.max(0.0);
        }
        match self.looped {
            AnimLoop::Loop => time.rem_euclid(length),
            AnimLoop::Once => time.clamp(0.0, length),
            AnimLoop::HoldOnLastFrame => time.clamp(0.0, length),
        }
    }

    /// Instruction markers inside `[start, end]`, in time order.
    pub fn instructions_between(&self, start: f32, end: f32) -> Vec<&Instruction> {
        self.instructions
            .iter()
            .filter(|instruction| instruction.time >= start && instruction.time <= end)
            .collect()
    }
}

/// Bedrock `loop` values.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum AnimLoop {
    #[default]
    Once,
    Loop,
    HoldOnLastFrame,
}

/// A parsed `.anim.json`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct AnimFile {
    pub animations: BTreeMap<String, GeoAnimation>,
}

impl AnimFile {
    /// Animation time for `anim` at `time_seconds`, honouring loop/once/hold semantics.
    pub fn time_for(&self, anim: &GeoAnimation, time_seconds: f32) -> f32 {
        anim.time_at(time_seconds, 1.0)
    }

    /// [`Self::time_for`] with a playback speed multiplier.
    pub fn time_for_speed(&self, anim: &GeoAnimation, time_seconds: f32, speed: f32) -> f32 {
        anim.time_at(time_seconds, speed)
    }
}

/// One state of a Molang state machine (`bbwploolahqjlx.rmxezjkhncxzbk`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct StateEntry {
    pub anim: String,
    pub plays_when: String,
    /// Molang expression for playback speed; defaults to 1.
    pub animation_speed: Option<String>,
    /// Molang expression overriding the controller's transition length.
    pub transition_ticks: Option<String>,
    pub transition_args: Vec<Value>,
    /// Normalized easing name; defaults to `linear`.
    pub transition_easing: String,
}

/// One Molang state-machine controller.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct MolangController {
    pub name: String,
    pub default_transition_ticks: u32,
    pub states: Vec<StateEntry>,
}

/// How a `.gek.json` chooses animations (`aivoomjxwzijha` and its six machines).
#[derive(Debug, Clone, Default, PartialEq)]
pub enum StateMachine {
    #[default]
    None,
    Single {
        anim: String,
        transition_tick_length: u32,
    },
    SimpleMovement {
        idle_anim: String,
        move_anim: String,
        transition_tick_length: u32,
    },
    Attacking {
        idle_anim: String,
        entering_attack_anim: String,
        leaving_attack_anim: String,
        attack_anim_length: f32,
        transition_tick_length: u32,
    },
    OccasionalBlended {
        idle_anim: String,
        occasional_anim: String,
        anim_delay: f32,
        occasional_anim_length: f32,
        transition_tick_length: u32,
    },
    Layered {
        anims: Vec<String>,
        transition_tick_length: u32,
    },
    Molang {
        controllers: Vec<MolangController>,
    },
}

/// One entry of an animation chain (`.gek.json` `animation`).
#[derive(Debug, Clone, PartialEq)]
pub struct ChainEntry {
    pub name: String,
    pub loop_mode: AnimLoop,
}

impl ChainEntry {
    pub fn new(name: impl Into<String>, loop_mode: AnimLoop) -> Self {
        Self {
            name: name.into(),
            loop_mode,
        }
    }
}

/// A segment of the resolved animation chain timeline. `anim` is `None` for the wait
/// segments Lunar inserts before each chained animation (`brsfvnboedguxj`).
#[derive(Debug, Clone, PartialEq)]
pub struct ChainSegment {
    pub anim: Option<String>,
    pub loop_mode: AnimLoop,
    pub start: f32,
    pub end: f32,
}

impl ChainSegment {
    pub fn length(&self) -> f32 {
        (self.end - self.start).max(0.0)
    }

    pub fn is_wait(&self) -> bool {
        self.anim.is_none()
    }
}

/// The chain resolved at a time.
#[derive(Debug, Clone, PartialEq)]
pub struct ChainSample {
    pub anim: String,
    pub time: f32,
    pub loop_mode: AnimLoop,
    pub in_wait: bool,
}

/// A parsed `.gek.json` descriptor.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct GekDescriptor {
    pub kind: String,
    pub attached_bone: String,
    pub model: String,
    pub texture: String,
    /// Primary animation name (first chain entry).
    pub animation: String,
    pub default_anim: String,
    pub state_machine: StateMachine,
    /// Full animation chain in `.gek.json` order.
    pub animation_chain: Vec<ChainEntry>,
}

/// Inputs the pure state-machine selection needs from the live game.
#[derive(Debug, Clone, Copy, Default)]
pub struct SelectionInputs {
    /// Horizontal player speed for `simple_movement` (`abs(speed) > 0.01`).
    pub speed: f32,
    /// Seconds since the current attack started; `None` when not attacking.
    pub attack_age: Option<f32>,
}

/// One animation chosen by a state machine.
#[derive(Debug, Clone, PartialEq)]
pub struct SelectedAnimation {
    pub anim: String,
    pub speed: f32,
    pub transition_ticks: u32,
    pub transition_easing: String,
    pub transition_args: Vec<Value>,
}

/// The state machine's output for one frame.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct AnimationSelection {
    pub animations: Vec<SelectedAnimation>,
    /// True when no controller produced an animation (Lunar's `STOP`).
    pub stopped: bool,
}

impl AnimationSelection {
    pub fn primary(&self) -> Option<&SelectedAnimation> {
        self.animations.first()
    }
}

/// A render-ready face: four corners (block units, model space) and a signed UV rect in
/// pixels (`[u, v, w, h]` spans `u..u+w`, `v..v+h`).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct GeoQuad {
    pub corners: [[f32; 3]; 4],
    /// `[u, v, w, h]` in texture pixels; `w`/`h` are signed to match corner order.
    pub uv: [f32; 4],
}

/// One posed cube, ready to draw with a texture of the model's dimensions.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PosedCube {
    pub bone: usize,
    pub quads: Vec<GeoQuad>,
}

/// The result of posing a model at a time.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PosedModel {
    pub texture_width: f32,
    pub texture_height: f32,
    pub cubes: Vec<PosedCube>,
}

impl PosedModel {
    /// Flatten the posed cubes into quads, stopping at `max_quads`. Callers that
    /// want no ceiling pass `usize::MAX`; the stop is the caller's own bound, not
    /// a cap on how many quads a model may carry.
    pub fn flatten_quads(&self, max_quads: usize) -> Vec<GeoQuad> {
        let mut out = Vec::new();
        for cube in &self.cubes {
            for quad in &cube.quads {
                if out.len() >= max_quads {
                    return out;
                }
                out.push(*quad);
            }
        }
        out
    }
}

type Mat4 = [[f32; 4]; 4];

const IDENTITY: Mat4 = [
    [1.0, 0.0, 0.0, 0.0],
    [0.0, 1.0, 0.0, 0.0],
    [0.0, 0.0, 1.0, 0.0],
    [0.0, 0.0, 0.0, 1.0],
];

fn mul(a: &Mat4, b: &Mat4) -> Mat4 {
    let mut out = [[0.0f32; 4]; 4];
    for (row, out_row) in out.iter_mut().enumerate() {
        for (col, cell) in out_row.iter_mut().enumerate() {
            *cell = (0..4).map(|k| a[row][k] * b[k][col]).sum();
        }
    }
    out
}

fn translate(x: f32, y: f32, z: f32) -> Mat4 {
    let mut m = IDENTITY;
    m[0][3] = x;
    m[1][3] = y;
    m[2][3] = z;
    m
}

fn scale_matrix(x: f32, y: f32, z: f32) -> Mat4 {
    let mut m = IDENTITY;
    m[0][0] = x;
    m[1][1] = y;
    m[2][2] = z;
    m
}

/// Lunar's geometry convention: pivot X is negated (`koprtwnyxexbnr.pnbmgpqiftfztm`).
pub fn lunar_pivot(pivot: [f32; 3]) -> [f32; 3] {
    [-pivot[0], pivot[1], pivot[2]]
}

/// Lunar's rotation convention in radians: `(-x, -y, +z)` degrees (`research/38` §1.2).
pub fn lunar_rotation(degrees: [f32; 3]) -> [f32; 3] {
    [
        -degrees[0].to_radians(),
        -degrees[1].to_radians(),
        degrees[2].to_radians(),
    ]
}

/// `Rz * Ry * Rx` in radians: X is applied to the point first, then Y, then Z.
fn rotate_z_y_x(radians: [f32; 3]) -> Mat4 {
    let (sx, cx) = radians[0].sin_cos();
    let (sy, cy) = radians[1].sin_cos();
    let (sz, cz) = radians[2].sin_cos();
    let rx = [
        [1.0, 0.0, 0.0, 0.0],
        [0.0, cx, -sx, 0.0],
        [0.0, sx, cx, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ];
    let ry = [
        [cy, 0.0, sy, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [-sy, 0.0, cy, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ];
    let rz = [
        [cz, -sz, 0.0, 0.0],
        [sz, cz, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ];
    mul(&mul(&rz, &ry), &rx)
}

fn transform_point(m: &Mat4, p: [f32; 3]) -> [f32; 3] {
    [
        m[0][0] * p[0] + m[0][1] * p[1] + m[0][2] * p[2] + m[0][3],
        m[1][0] * p[0] + m[1][1] * p[1] + m[1][2] * p[2] + m[1][3],
        m[2][0] * p[0] + m[2][1] * p[1] + m[2][2] * p[2] + m[2][3],
    ]
}

fn vec3(value: Option<&Value>) -> [f32; 3] {
    let Some(Value::Array(items)) = value else {
        return [0.0; 3];
    };
    let mut out = [0.0f32; 3];
    for (slot, item) in out.iter_mut().zip(items.iter()) {
        *slot = item.as_f64().unwrap_or(0.0) as f32;
    }
    out
}

fn json_f32(value: &Value, key: &str) -> f32 {
    value.get(key).and_then(Value::as_f64).unwrap_or(0.0) as f32
}

/// A face's size along its normal axis, used for zero-size culling.
fn face_axis(face: &str) -> usize {
    match face {
        "west" | "east" => 0,
        "down" | "up" => 1,
        _ => 2,
    }
}

/// Parse a `.geo.json` string. The first `minecraft:geometry` entry is used.
pub fn parse_geo(json: &str) -> Result<GeoModel, GeckoError> {
    let root: Value = serde_json::from_str(json).map_err(|e| GeckoError::Json(e.to_string()))?;
    let geometry = match root.get("minecraft:geometry") {
        Some(Value::Array(items)) => items.first().cloned().unwrap_or_default(),
        Some(value @ Value::Object(_)) => value.clone(),
        _ => return Err(GeckoError::Json("missing \"minecraft:geometry\"".into())),
    };
    let description = geometry.get("description").cloned().unwrap_or_default();
    let mut model = GeoModel {
        identifier: description
            .get("identifier")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string(),
        // Lunar's UV math takes integer texture dimensions (jetbmbffqkedr rounds them).
        texture_width: json_f32(&description, "texture_width").max(1.0).round(),
        texture_height: json_f32(&description, "texture_height").max(1.0).round(),
        bones: Vec::new(),
    };
    let bones = geometry
        .get("bones")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    for bone in bones {
        let name = bone
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string();
        let mut parsed = GeoBone {
            name,
            parent: bone
                .get("parent")
                .and_then(Value::as_str)
                .map(str::to_string),
            pivot: vec3(bone.get("pivot")),
            rotation: vec3(bone.get("rotation")),
            mirror: bone.get("mirror").and_then(Value::as_bool).unwrap_or(false),
            inflate: json_f32(&bone, "inflate"),
            cubes: Vec::new(),
        };
        if let Some(cubes) = bone.get("cubes").and_then(Value::as_array) {
            for cube in cubes {
                let size = vec3(cube.get("size"));
                let mut parsed_cube = GeoCube {
                    origin: vec3(cube.get("origin")),
                    size,
                    pivot: vec3(cube.get("pivot")),
                    rotation: vec3(cube.get("rotation")),
                    inflate: cube.get("inflate").and_then(Value::as_f64).map(|v| v as f32),
                    mirror: cube.get("mirror").and_then(Value::as_bool),
                    face_uv: None,
                    box_uv: [0.0; 2],
                };
                match cube.get("uv") {
                    Some(Value::Array(items)) => {
                        parsed_cube.box_uv = [
                            items.first().and_then(Value::as_f64).unwrap_or(0.0) as f32,
                            items.get(1).and_then(Value::as_f64).unwrap_or(0.0) as f32,
                        ];
                    }
                    Some(Value::Object(faces)) => {
                        let mut map = BTreeMap::new();
                        for (face, spec) in faces {
                            let uv = spec.get("uv").map(|v| vec3(Some(v))).unwrap_or([0.0; 3]);
                            let uv_size = match spec.get("uv_size") {
                                Some(value) => vec3(Some(value)),
                                // Bedrock requires uv_size for per-face UVs; fall back to
                                // the face's box dimensions rather than dropping it.
                                None => face_size(face, size),
                            };
                            map.insert(face.clone(), [uv[0], uv[1], uv_size[0], uv_size[1]]);
                        }
                        parsed_cube.face_uv = Some(map);
                    }
                    _ => {}
                }
                parsed.cubes.push(parsed_cube);
            }
        }
        model.bones.push(parsed);
    }
    validate_hierarchy(&model)?;
    Ok(model)
}

/// Size of one face in texture pixels: `[w, h]`.
fn face_size(face: &str, size: [f32; 3]) -> [f32; 3] {
    let (w, h, d) = (size[0], size[1], size[2]);
    match face {
        "east" | "west" => [d, h, 0.0],
        "north" | "south" => [w, h, 0.0],
        _ => [w, d, 0.0],
    }
}

/// Ensures every parent exists and the parent graph is acyclic.
///
/// Iterative with a resolved/unresolved colouring so each bone is walked once:
/// bone chains have no length cap, so a per-bone walk would be quadratic.
fn validate_hierarchy(model: &GeoModel) -> Result<(), GeckoError> {
    let index: BTreeMap<&str, usize> = model
        .bones
        .iter()
        .enumerate()
        .map(|(i, bone)| (bone.name.as_str(), i))
        .collect();
    // 0 = unvisited, 1 = on the current walk, 2 = resolved up to a root.
    let mut state = vec![0u8; model.bones.len()];
    let mut path: Vec<usize> = Vec::new();
    for start in 0..model.bones.len() {
        if state[start] == 2 {
            continue;
        }
        path.clear();
        let mut current = start;
        loop {
            if state[current] == 2 {
                break;
            }
            if state[current] == 1 {
                return Err(GeckoError::Hierarchy(format!(
                    "cycle through bone {:?}",
                    model.bones[start].name
                )));
            }
            state[current] = 1;
            path.push(current);
            let Some(parent) = &model.bones[current].parent else {
                break;
            };
            let Some(&next) = index.get(parent.as_str()) else {
                return Err(GeckoError::Hierarchy(format!(
                    "bone {:?} has missing parent {parent:?}",
                    model.bones[start].name
                )));
            };
            current = next;
        }
        for bone in &path {
            state[*bone] = 2;
        }
    }
    Ok(())
}

/// One raw keyframe before it is split into per-axis segments.
#[derive(Debug, Clone)]
struct RawKey {
    time: f32,
    values: [Option<Value>; 3],
    easing: Option<String>,
    args: Vec<Value>,
}

/// Slots for a vector value: a scalar applies to all axes, an array maps per axis
/// (`iboajgenkqdyoa`: 1 element broadcasts, 3 elements are X/Y/Z).
fn vector_slots(value: &Value) -> [Option<Value>; 3] {
    match value {
        Value::Array(items) => {
            let mut out = [None, None, None];
            match items.len() {
                0 => {}
                1 => {
                    out = [Some(items[0].clone()), Some(items[0].clone()), Some(items[0].clone())];
                }
                _ => {
                    for (slot, item) in out.iter_mut().zip(items.iter()) {
                        *slot = Some(item.clone());
                    }
                }
            }
            out
        }
        other => [Some(other.clone()), Some(other.clone()), Some(other.clone())],
    }
}

fn collect_keys(value: &Value, time: f32, out: &mut Vec<RawKey>) -> Result<(), GeckoError> {
    match value {
        Value::Object(map) => {
            let easing = map
                .get("easing")
                .or_else(|| map.get("lerp_mode"))
                .and_then(Value::as_str)
                .map(str::to_string);
            let args = map
                .get("easingArgs")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            if let Some(pre) = map.get("pre") {
                collect_keys(pre, time - 1.0e-5, out)?;
            }
            if let Some(vector) = map.get("vector") {
                out.push(RawKey {
                    time,
                    values: vector_slots(vector),
                    easing: easing.clone(),
                    args: args.clone(),
                });
            } else if !map.contains_key("pre") && !map.contains_key("post") {
                // Timestamp map form: {"0.0": <entry>, "1.0": <entry>}.
                let mut stamps = Vec::new();
                for (key, entry) in map {
                    if let Ok(stamp) = key.parse::<f32>() {
                        stamps.push((stamp, entry));
                    }
                }
                for (stamp, entry) in stamps {
                    collect_keys(entry, stamp, out)?;
                }
            }
            if let Some(post) = map.get("post") {
                collect_keys(post, time + 1.0e-5, out)?;
            }
        }
        Value::Array(_) => out.push(RawKey {
            time,
            values: vector_slots(value),
            easing: None,
            args: Vec::new(),
        }),
        other => out.push(RawKey {
            time,
            values: [Some(other.clone()), Some(other.clone()), Some(other.clone())],
            easing: None,
            args: Vec::new(),
        }),
    }
    Ok(())
}

/// Build one axis's segments: each entry's `to` is its own value, `from` is the previous
/// entry's `to`, and `length` spans from the previous timestamp
/// (`ypfxeorijlhfzm.xfqerjfidmfveb`, `wqovdxwzocifbj.tjpfyqpmhvdqgc`).
fn build_axis(raw: &mut [RawKey], axis: usize) -> KeyframeAxis {
    raw.sort_by(|a, b| a.time.partial_cmp(&b.time).unwrap_or(std::cmp::Ordering::Equal));
    let mut frames: Vec<Keyframe> = Vec::new();
    let mut previous: Option<(f32, Value)> = None;
    let entries: Vec<(f32, Value, Option<String>, Vec<Value>)> = raw
        .iter()
        .filter_map(|entry| {
            entry.values[axis]
                .clone()
                .map(|value| (entry.time, value, entry.easing.clone(), entry.args.clone()))
        })
        .collect();
    for (time, value, easing, args) in entries {
        let (from, length) = match &previous {
            Some((prev_time, prev_value)) => (prev_value.clone(), (time - prev_time).max(0.0)),
            None => (value.clone(), 0.0),
        };
        frames.push(Keyframe {
            time,
            length,
            from,
            to: value.clone(),
            easing: easing.unwrap_or_else(|| "linear".to_string()),
            args,
        });
        previous = Some((time, value));
    }
    // meixzlmxnidcvr.imqemruczavcwb.modifyKeyframes: catmullrom args are the values of
    // the keyframe two back and one ahead.
    let snapshot = frames.clone();
    for (index, frame) in frames.iter_mut().enumerate() {
        if frame.easing.eq_ignore_ascii_case("catmullrom") {
            let before = if index < 2 {
                snapshot[index].from.clone()
            } else {
                snapshot[index - 2].to.clone()
            };
            let after = if index + 1 >= snapshot.len() {
                snapshot[index].to.clone()
            } else {
                snapshot[index + 1].to.clone()
            };
            frame.args = vec![before, after];
        }
    }
    KeyframeAxis { frames }
}

fn parse_channel(value: &Value) -> Result<[KeyframeAxis; 3], GeckoError> {
    let mut raw = Vec::new();
    collect_keys(value, 0.0, &mut raw)?;
    Ok([
        build_axis(&mut raw, 0),
        build_axis(&mut raw, 1),
        build_axis(&mut raw, 2),
    ])
}

fn channel(value: Option<&Value>) -> Result<Option<[KeyframeAxis; 3]>, GeckoError> {
    match value {
        Some(value) => Ok(Some(parse_channel(value)?)),
        None => Ok(None),
    }
}

/// Longest keyframe end across all bones/channels.
fn longest_keyframe(bones: &BTreeMap<String, BoneChannels>) -> f32 {
    let mut end = 0.0f32;
    for channels in bones.values() {
        for stack in [
            channels.position.as_ref(),
            channels.rotation.as_ref(),
            channels.scale.as_ref(),
        ]
        .into_iter()
        .flatten()
        {
            for axis in stack {
                if let Some(frame) = axis.frames.last() {
                    // A frame's segment *ends* at its own time; `length` spans
                    // backwards to the previous frame.
                    end = end.max(frame.time);
                }
            }
        }
    }
    end
}

fn parse_loop(value: Option<&Value>) -> AnimLoop {
    match value {
        Some(Value::Bool(true)) => AnimLoop::Loop,
        Some(Value::Bool(false)) | None => AnimLoop::Once,
        Some(Value::String(text)) if text == "hold_on_last_frame" => AnimLoop::HoldOnLastFrame,
        Some(Value::Number(number)) if number.as_f64().unwrap_or(0.0) != 0.0 => AnimLoop::Loop,
        // Any other expression string is treated as truthy only if it is a non-zero
        // literal; unknown loop expressions fall back to play-once.
        Some(Value::String(text)) => match text.trim().parse::<f64>() {
            Ok(number) if number != 0.0 => AnimLoop::Loop,
            _ => AnimLoop::Once,
        },
        _ => AnimLoop::Once,
    }
}

fn parse_instructions(anim: &Value, out: &mut Vec<Instruction>) -> Result<(), GeckoError> {
    let tables = [
        ("sound_effects", InstructionKind::Sound),
        ("particle_effects", InstructionKind::Particle),
        ("timeline", InstructionKind::Timeline),
    ];
    for (key, kind) in tables {
        let Some(Value::Object(entries)) = anim.get(key) else {
            continue;
        };
        for (time, entry) in entries {
            let Ok(time) = time.parse::<f32>() else {
                continue;
            };
            let effects: Vec<String> = match entry {
                Value::String(effect) => vec![effect.clone()],
                Value::Object(map) => match map.get("effect") {
                    Some(Value::String(effect)) => vec![effect.clone()],
                    Some(Value::Array(items)) => items
                        .iter()
                        .filter_map(Value::as_str)
                        .map(str::to_string)
                        .collect(),
                    _ => Vec::new(),
                },
                Value::Array(items) => items
                    .iter()
                    .filter_map(|item| match item {
                        Value::String(effect) => Some(effect.clone()),
                        Value::Object(map) => map.get("effect")?.as_str().map(str::to_string),
                        _ => None,
                    })
                    .collect(),
                _ => Vec::new(),
            };
            for effect in effects {
                out.push(Instruction { time, kind, effect });
            }
        }
    }
    Ok(())
}

/// Parse a `.anim.json` string.
pub fn parse_anim(json: &str) -> Result<AnimFile, GeckoError> {
    let root: Value = serde_json::from_str(json).map_err(|e| GeckoError::Json(e.to_string()))?;
    let animations = root
        .get("animations")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    let mut out = AnimFile::default();
    for (name, anim) in animations {
        let mut parsed = GeoAnimation {
            name: name.clone(),
            looped: parse_loop(anim.get("loop")),
            animation_length: json_f32(&anim, "animation_length").max(0.0),
            bones: BTreeMap::new(),
            instructions: Vec::new(),
        };
        if let Some(bones) = anim.get("bones").and_then(Value::as_object) {
            for (bone, channels) in bones {
                parsed.bones.insert(
                    bone.clone(),
                    BoneChannels {
                        position: channel(channels.get("position"))?,
                        rotation: channel(channels.get("rotation"))?,
                        scale: channel(channels.get("scale"))?,
                    },
                );
            }
        }
        parse_instructions(&anim, &mut parsed.instructions)?;
        parsed.instructions.sort_by(|a, b| {
            a.time
                .partial_cmp(&b.time)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        // animation_length is optional; derive it from the keyframes when absent.
        if parsed.animation_length <= 0.0 {
            parsed.animation_length = longest_keyframe(&parsed.bones);
        }
        out.animations.insert(name, parsed);
    }
    Ok(out)
}

fn transition_ticks(sm: &Value) -> u32 {
    sm.get("transition_tick_length")
        .and_then(Value::as_f64)
        .map(|ticks| ticks.max(0.0).round() as u32)
        .unwrap_or(DEFAULT_TRANSITION_TICKS)
}

fn parse_state_entry(entry: &Value) -> StateEntry {
    StateEntry {
        anim: entry
            .get("anim")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string(),
        plays_when: entry
            .get("plays_when")
            .and_then(Value::as_str)
            .unwrap_or("1")
            .to_string(),
        animation_speed: entry
            .get("animation_speed")
            .and_then(Value::as_str)
            .map(str::to_string),
        transition_ticks: entry
            .get("transition_ticks")
            .and_then(Value::as_str)
            .map(str::to_string),
        transition_args: entry
            .get("transition_args")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default(),
        transition_easing: entry
            .get("transition_easing")
            .and_then(Value::as_str)
            .unwrap_or("linear")
            .to_string(),
    }
}

fn parse_chain_entry(value: &Value) -> Option<ChainEntry> {
    match value {
        Value::String(name) => Some(ChainEntry::new(name.clone(), AnimLoop::Loop)),
        Value::Object(map) => {
            let name = map.get("name")?.as_str()?.to_string();
            let loop_mode = match map.get("loop") {
                Some(Value::Bool(false)) => AnimLoop::Once,
                Some(Value::String(text)) if text == "hold_on_last_frame" => {
                    AnimLoop::HoldOnLastFrame
                }
                Some(Value::String(text)) if text == "false" => AnimLoop::Once,
                _ => AnimLoop::Loop,
            };
            Some(ChainEntry::new(name, loop_mode))
        }
        _ => None,
    }
}

fn parse_animation_chain(value: Option<&Value>) -> Vec<ChainEntry> {
    let mut chain = Vec::new();
    match value {
        Some(Value::String(name)) => chain.push(ChainEntry::new(name.clone(), AnimLoop::Loop)),
        Some(Value::Array(items)) => chain.extend(items.iter().filter_map(parse_chain_entry)),
        Some(Value::Object(map)) => {
            if map.contains_key("name") {
                chain.extend(parse_chain_entry(value.unwrap()));
            } else {
                for (name, entry) in map {
                    if let Some(mut parsed) = parse_chain_entry(entry) {
                        parsed.name = name.clone();
                        chain.push(parsed);
                    } else {
                        chain.push(ChainEntry::new(name.clone(), AnimLoop::Loop));
                    }
                }
            }
        }
        _ => {}
    }
    chain
}

/// Resolve the `model` field: a plain resource path, or Lunar's variant map
/// (`{"...geo.json": "!q.is_slim_model", ...}`) evaluated as a classic player
/// (`is_slim_model = 0`); the first true entry wins, otherwise the first key.
fn parse_model_field(value: Option<&Value>) -> String {
    match value {
        Some(Value::String(name)) => name.clone(),
        Some(Value::Object(variants)) => {
            let mut ctx = MolangContext::new();
            ctx.set_query("is_slim_model", 0.0);
            let mut fallback = String::new();
            for (resource, condition) in variants {
                if fallback.is_empty() {
                    fallback = resource.clone();
                }
                if molang::eval_value(condition, &mut ctx)
                    .map(|v| v != 0.0)
                    .unwrap_or(false)
                {
                    return resource.clone();
                }
            }
            fallback
        }
        _ => String::new(),
    }
}

/// Parse a `.gek.json` descriptor.
pub fn parse_gek(json: &str) -> Result<GekDescriptor, GeckoError> {
    let root: Value = serde_json::from_str(json).map_err(|e| GeckoError::Json(e.to_string()))?;
    let text = |key: &str| {
        root.get(key)
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string()
    };
    let state_machine = match root.get("state_machine") {
        Some(Value::Object(sm)) => match sm.get("name").and_then(Value::as_str) {
            Some("single") => StateMachine::Single {
                anim: sm
                    .get("anim")
                    .and_then(Value::as_str)
                    .unwrap_or("main")
                    .to_string(),
                transition_tick_length: transition_ticks(&Value::Object(sm.clone())),
            },
            Some("simple_movement") => StateMachine::SimpleMovement {
                idle_anim: sm
                    .get("idle_anim")
                    .and_then(Value::as_str)
                    .unwrap_or("idle")
                    .to_string(),
                move_anim: sm
                    .get("move_anim")
                    .and_then(Value::as_str)
                    .unwrap_or("walk")
                    .to_string(),
                transition_tick_length: transition_ticks(&Value::Object(sm.clone())),
            },
            Some("attacking") => StateMachine::Attacking {
                idle_anim: sm
                    .get("idle_anim")
                    .and_then(Value::as_str)
                    .unwrap_or("idle")
                    .to_string(),
                entering_attack_anim: sm
                    .get("entering_attack_anim")
                    .and_then(Value::as_str)
                    .unwrap_or("attack")
                    .to_string(),
                leaving_attack_anim: sm
                    .get("leaving_attack_anim")
                    .and_then(Value::as_str)
                    .unwrap_or("attack_end")
                    .to_string(),
                attack_anim_length: json_f32(&Value::Object(sm.clone()), "attack_anim_length"),
                transition_tick_length: transition_ticks(&Value::Object(sm.clone())),
            },
            Some("occasional_blended") => StateMachine::OccasionalBlended {
                idle_anim: sm
                    .get("idle_anim")
                    .and_then(Value::as_str)
                    .unwrap_or("idle")
                    .to_string(),
                occasional_anim: sm
                    .get("occasional_anim")
                    .and_then(Value::as_str)
                    .unwrap_or("occasional")
                    .to_string(),
                anim_delay: json_f32(&Value::Object(sm.clone()), "anim_delay"),
                occasional_anim_length: json_f32(
                    &Value::Object(sm.clone()),
                    "occasional_anim_length",
                ),
                transition_tick_length: transition_ticks(&Value::Object(sm.clone())),
            },
            Some("layered") => StateMachine::Layered {
                anims: sm
                    .get("anims")
                    .and_then(Value::as_array)
                    .map(|items| {
                        items
                            .iter()
                            .map(|item| match item {
                                Value::String(name) => name.clone(),
                                Value::Object(map) => map
                                    .get("name")
                                    .and_then(Value::as_str)
                                    .unwrap_or_default()
                                    .to_string(),
                                _ => String::new(),
                            })
                            .filter(|name| !name.is_empty())
                            .collect()
                    })
                    .unwrap_or_default(),
                transition_tick_length: transition_ticks(&Value::Object(sm.clone())),
            },
            Some("molang") => {
                let mut controllers = Vec::new();
                if let Some(list) = sm.get("controllers").and_then(Value::as_array) {
                    for controller in list {
                        let mut states = Vec::new();
                        if let Some(entries) = controller.get("states").and_then(Value::as_array) {
                            states.extend(entries.iter().map(parse_state_entry));
                        }
                        controllers.push(MolangController {
                            name: controller
                                .get("name")
                                .and_then(Value::as_str)
                                .unwrap_or_default()
                                .to_string(),
                            default_transition_ticks: controller
                                .get("default_transition_ticks")
                                .and_then(Value::as_f64)
                                .map(|ticks| ticks.max(0.0).round() as u32)
                                .unwrap_or(DEFAULT_TRANSITION_TICKS),
                            states,
                        });
                    }
                }
                StateMachine::Molang { controllers }
            }
            _ => StateMachine::None,
        },
        _ => StateMachine::None,
    };
    let animation_chain = parse_animation_chain(root.get("animation"));
    let animation = animation_chain
        .first()
        .map(|entry| entry.name.clone())
        .unwrap_or_default();
    Ok(GekDescriptor {
        kind: text("type"),
        attached_bone: text("attached_bone"),
        model: parse_model_field(root.get("model")),
        texture: text("texture"),
        animation,
        default_anim: text("default_anim"),
        state_machine,
        animation_chain,
    })
}

impl GekDescriptor {
    /// Chosen animation name for a time, evaluating Molang `plays_when` predicates in order
    /// (first state whose value is exactly `1.0` wins) and falling back to
    /// `default_anim`/`"main"`.
    pub fn animation_at(&self, ctx: &mut MolangContext) -> String {
        self.selection(SelectionInputs::default(), ctx)
            .primary()
            .map(|selected| selected.anim.clone())
            .unwrap_or_else(|| self.fallback_anim())
    }

    fn fallback_anim(&self) -> String {
        if !self.default_anim.is_empty() {
            self.default_anim.clone()
        } else {
            "main".to_string()
        }
    }

    /// Full state-machine selection. Pure: the live game inputs (speed, attack age) are
    /// passed in, Molang predicates read `ctx`.
    pub fn selection(
        &self,
        inputs: SelectionInputs,
        ctx: &mut MolangContext,
    ) -> AnimationSelection {
        let simple = |anim: &str, ticks: u32| SelectedAnimation {
            anim: anim.to_string(),
            speed: 1.0,
            transition_ticks: ticks,
            transition_easing: "linear".to_string(),
            transition_args: Vec::new(),
        };
        match &self.state_machine {
            StateMachine::None => AnimationSelection {
                animations: vec![simple(&self.fallback_anim(), DEFAULT_TRANSITION_TICKS)],
                stopped: false,
            },
            StateMachine::Single {
                anim,
                transition_tick_length,
            } => AnimationSelection {
                animations: vec![simple(anim, *transition_tick_length)],
                stopped: false,
            },
            StateMachine::SimpleMovement {
                idle_anim,
                move_anim,
                transition_tick_length,
            } => AnimationSelection {
                animations: vec![simple(
                    if inputs.speed.abs() > 0.01 {
                        move_anim
                    } else {
                        idle_anim
                    },
                    *transition_tick_length,
                )],
                stopped: false,
            },
            StateMachine::Attacking {
                idle_anim,
                entering_attack_anim,
                leaving_attack_anim,
                attack_anim_length,
                transition_tick_length,
            } => {
                let anim = match inputs.attack_age {
                    None => idle_anim,
                    Some(age) if age as f64 > f64::from(*attack_anim_length) => {
                        leaving_attack_anim
                    }
                    Some(_) => entering_attack_anim,
                };
                AnimationSelection {
                    animations: vec![simple(anim, *transition_tick_length)],
                    stopped: false,
                }
            }
            StateMachine::OccasionalBlended {
                idle_anim,
                occasional_anim,
                transition_tick_length,
                ..
            } => AnimationSelection {
                // Controller order matches the source: occasional first, idle second.
                animations: vec![
                    simple(occasional_anim, *transition_tick_length),
                    simple(idle_anim, *transition_tick_length),
                ],
                stopped: false,
            },
            StateMachine::Layered {
                anims,
                transition_tick_length,
            } => AnimationSelection {
                animations: anims
                    .iter()
                    .map(|anim| simple(anim, *transition_tick_length))
                    .collect(),
                stopped: false,
            },
            StateMachine::Molang { controllers } => {
                let mut selection = AnimationSelection::default();
                for controller in controllers {
                    let mut matched = false;
                    for state in &controller.states {
                        if state.anim.is_empty() {
                            continue;
                        }
                        if molang::eval_or_zero(&state.plays_when, ctx) == 1.0 {
                            let ticks = state
                                .transition_ticks
                                .as_deref()
                                .map(|src| molang::eval_or_zero(src, ctx).round().max(0.0) as u32)
                                .unwrap_or(controller.default_transition_ticks);
                            selection.animations.push(SelectedAnimation {
                                anim: state.anim.clone(),
                                speed: state
                                    .animation_speed
                                    .as_deref()
                                    .map(|src| molang::eval_or_zero(src, ctx))
                                    .unwrap_or(1.0),
                                transition_ticks: ticks,
                                transition_easing: state.transition_easing.clone(),
                                transition_args: state.transition_args.clone(),
                            });
                            matched = true;
                            break;
                        }
                    }
                    if !matched {
                        // Controller returns STOP; nothing is layered from it.
                        selection.stopped = selection.animations.is_empty();
                    }
                }
                if selection.animations.is_empty() {
                    selection.stopped = true;
                }
                selection
            }
        }
    }

    /// Resolve the animation chain into a timeline: a wait of `transition_ticks/20` s
    /// before every entry and one after the last (`ssvruxwvedctoe`).
    pub fn chain_segments(&self, anims: &AnimFile, transition_ticks: u32) -> Vec<ChainSegment> {
        let wait = transition_ticks as f32 / 20.0;
        let mut segments = Vec::new();
        let mut cursor = 0.0f32;
        for entry in &self.animation_chain {
            if wait > 0.0 {
                segments.push(ChainSegment {
                    anim: None,
                    loop_mode: AnimLoop::Once,
                    start: cursor,
                    end: cursor + wait,
                });
                cursor += wait;
            }
            let length = anims
                .animations
                .get(&entry.name)
                .map(|anim| anim.animation_length.max(0.0))
                .unwrap_or(0.0);
            segments.push(ChainSegment {
                anim: Some(entry.name.clone()),
                loop_mode: entry.loop_mode,
                start: cursor,
                end: cursor + length,
            });
            cursor += length;
        }
        if wait > 0.0 {
            if let Some(last) = segments
                .iter()
                .rev()
                .find(|segment| segment.anim.is_some())
                .cloned()
            {
                segments.push(ChainSegment {
                    anim: last.anim,
                    loop_mode: last.loop_mode,
                    start: cursor,
                    end: cursor + wait,
                });
            }
        }
        segments
    }

    /// Sample the chain timeline at `time`: the active animation, its local time after
    /// loop handling, and whether the time falls in a wait segment.
    pub fn sample_chain(
        &self,
        anims: &AnimFile,
        time: f32,
        transition_ticks: u32,
    ) -> Option<ChainSample> {
        let segments = self.chain_segments(anims, transition_ticks);
        let index = segments
            .iter()
            .position(|segment| time < segment.end)
            .unwrap_or(segments.len().checked_sub(1)?);
        let segment = &segments[index];
        if segment.is_wait() {
            // A wait segment holds the previous pose; report the animation it precedes.
            let anim = segments[index..]
                .iter()
                .find_map(|segment| segment.anim.clone())
                .or_else(|| segments[..index].iter().rev().find_map(|s| s.anim.clone()))?;
            return Some(ChainSample {
                anim,
                time: 0.0,
                loop_mode: segment.loop_mode,
                in_wait: true,
            });
        }
        let anim = segment.anim.clone()?;
        let length = segment.length();
        let local = (time - segment.start).max(0.0);
        let time = match segment.loop_mode {
            AnimLoop::Loop if length > 0.0 => local.rem_euclid(length),
            _ => local.clamp(0.0, length),
        };
        Some(ChainSample {
            anim,
            time,
            loop_mode: segment.loop_mode,
            in_wait: false,
        })
    }
}

/// Load and parse a file from disk.
pub fn load_geo(path: &Path) -> Result<GeoModel, GeckoError> {
    let text = std::fs::read_to_string(path).map_err(|e| GeckoError::Io(e.to_string()))?;
    parse_geo(&text)
}

/// Load and parse a `.anim.json` from disk.
pub fn load_anim(path: &Path) -> Result<AnimFile, GeckoError> {
    let text = std::fs::read_to_string(path).map_err(|e| GeckoError::Io(e.to_string()))?;
    parse_anim(&text)
}

/// Load and parse a `.gek.json` from disk.
pub fn load_gek(path: &Path) -> Result<GekDescriptor, GeckoError> {
    let text = std::fs::read_to_string(path).map_err(|e| GeckoError::Io(e.to_string()))?;
    parse_gek(&text)
}

/// One animation blended into a pose.
#[derive(Debug, Clone, Copy)]
pub struct AnimationLayer<'a> {
    pub anim: &'a GeoAnimation,
    pub weight: f32,
    pub speed: f32,
}

impl<'a> AnimationLayer<'a> {
    pub fn new(anim: &'a GeoAnimation) -> Self {
        Self {
            anim,
            weight: 1.0,
            speed: 1.0,
        }
    }
}

/// A crossfade between an outgoing and an incoming animation
/// (`research/38` §4.1: `transition_ticks`, easing and args; default 10 ticks).
#[derive(Debug, Clone, PartialEq)]
pub struct Transition {
    pub from: ChainEntry,
    pub to: ChainEntry,
    /// Transition length in ticks (20 per second).
    pub ticks: u32,
    /// Normalized easing name.
    pub easing: String,
    pub args: Vec<Value>,
}

impl Transition {
    pub fn new(from: ChainEntry, to: ChainEntry) -> Self {
        Self {
            from,
            to,
            ticks: DEFAULT_TRANSITION_TICKS,
            easing: "linear".to_string(),
            args: Vec::new(),
        }
    }

    /// Transition length in seconds.
    pub fn duration(&self) -> f32 {
        self.ticks as f32 / 20.0
    }

    /// Weight of the incoming animation at `elapsed` seconds, eased. The outgoing
    /// animation gets `1 - weight`.
    pub fn weight_at(&self, elapsed: f32) -> f32 {
        let duration = self.duration();
        if duration <= 0.0 {
            return 1.0;
        }
        let progress = (elapsed / duration).clamp(0.0, 1.0);
        let args: Vec<f32> = self
            .args
            .iter()
            .map(|value| match value {
                Value::Number(number) => number.as_f64().unwrap_or(0.0) as f32,
                _ => 0.0,
            })
            .collect();
        molang::ease(&self.easing, progress, &args)
    }
}

/// Poses `model` with `anim` at `time_seconds`, returning transformed quads.
///
/// `ctx` supplies query/context values; `query.anim_time` is set to the loop-adjusted
/// animation time before each layer is sampled and `query.life_time` to the raw time.
pub fn evaluate_pose(
    model: &GeoModel,
    anim: Option<&GeoAnimation>,
    time_seconds: f32,
    ctx: &mut MolangContext,
) -> Result<PosedModel, GeckoError> {
    match anim {
        Some(anim) => evaluate_pose_layers(model, &[AnimationLayer::new(anim)], time_seconds, ctx),
        None => evaluate_pose_layers(model, &[], time_seconds, ctx),
    }
}

/// Poses `model` by blending several animation layers at `time_seconds`.
///
/// Channel values are sampled per layer (each with its own loop-adjusted time and
/// playback speed) and mixed by weight; layers whose animation lacks a channel do not
/// contribute to it. This models Lunar's old/new timeline overlap (`research/38` §4.1):
/// the caller passes the outgoing animation with weight `1 - w` and the incoming one with
/// `w`, where `w` grows over the transition.
pub fn evaluate_pose_layers(
    model: &GeoModel,
    layers: &[AnimationLayer<'_>],
    time_seconds: f32,
    ctx: &mut MolangContext,
) -> Result<PosedModel, GeckoError> {
    ctx.set_query("life_time", time_seconds.max(0.0));
    let layer_times: Vec<f32> = layers
        .iter()
        .map(|layer| layer.anim.time_at(time_seconds, layer.speed))
        .collect();
    ctx.set_query("anim_time", layer_times.first().copied().unwrap_or(0.0));

    let index: BTreeMap<&str, usize> = model
        .bones
        .iter()
        .enumerate()
        .map(|(i, bone)| (bone.name.as_str(), i))
        .collect();
    let mut globals: Vec<Option<Mat4>> = vec![None; model.bones.len()];

    fn global_for(
        i: usize,
        model: &GeoModel,
        index: &BTreeMap<&str, usize>,
        globals: &mut Vec<Option<Mat4>>,
        layers: &[AnimationLayer<'_>],
        layer_times: &[f32],
        ctx: &mut MolangContext,
    ) -> Result<Mat4, GeckoError> {
        if let Some(m) = globals[i] {
            return Ok(m);
        }
        // Walk up to the first resolved ancestor (or the root) iteratively: bone
        // chains have no length cap, so recursion here would overflow the stack.
        let mut chain: Vec<usize> = Vec::new();
        let mut current = i;
        let mut global = IDENTITY;
        loop {
            if let Some(m) = globals[current] {
                global = m;
                break;
            }
            chain.push(current);
            let Some(parent) = &model.bones[current].parent else {
                break;
            };
            let &next = index.get(parent.as_str()).ok_or_else(|| {
                GeckoError::Hierarchy(format!("missing parent {parent:?}"))
            })?;
            if chain.len() > model.bones.len() {
                // A cycle in a hand-built model: fail closed instead of looping.
                return Err(GeckoError::Hierarchy(format!(
                    "cycle through bone {:?}",
                    model.bones[i].name
                )));
            }
            current = next;
        }

        // Resolve top-down so Molang channel side effects run parent first,
        // exactly like the recursive walk did.
        for &bone_index in chain.iter().rev() {
            let bone = &model.bones[bone_index];
            // Channel order is SCALE, ROTATION, TRANSLATION (research/38 §4.2): Molang
            // assignments made by one channel are visible to the next.
            let scale = blend_channel(bone, ChannelKind::Scale, layers, layer_times, ctx)?
                .unwrap_or([1.0; 3]);
            let rotation_degrees =
                blend_channel(bone, ChannelKind::Rotation, layers, layer_times, ctx)?
                    .unwrap_or(bone.rotation);
            let position = blend_channel(bone, ChannelKind::Position, layers, layer_times, ctx)?
                .unwrap_or([0.0; 3]);

            let pivot = lunar_pivot(bone.pivot);
            let local = mul(
                &mul(
                    &mul(
                        &mul(
                            &translate(pivot[0], pivot[1], pivot[2]),
                            &translate(position[0], position[1], position[2]),
                        ),
                        &scale_matrix(scale[0], scale[1], scale[2]),
                    ),
                    &rotate_z_y_x(lunar_rotation(rotation_degrees)),
                ),
                &translate(-pivot[0], -pivot[1], -pivot[2]),
            );
            global = mul(&global, &local);
            globals[bone_index] = Some(global);
        }
        Ok(global)
    }

    /// Which channel of [`BoneChannels`] to sample.
    #[derive(Clone, Copy)]
    enum ChannelKind {
        Scale,
        Rotation,
        Position,
    }

    impl ChannelKind {
        fn stack(self, channels: &BoneChannels) -> Option<&[KeyframeAxis; 3]> {
            match self {
                ChannelKind::Scale => channels.scale.as_ref(),
                ChannelKind::Rotation => channels.rotation.as_ref(),
                ChannelKind::Position => channels.position.as_ref(),
            }
        }
    }

    /// Weighted average of one channel across layers. Each layer samples its own stack
    /// (so two animations blending a bone read their own keyframes), and layers whose
    /// animation lacks the channel simply do not contribute.
    fn blend_channel(
        bone: &GeoBone,
        kind: ChannelKind,
        layers: &[AnimationLayer<'_>],
        layer_times: &[f32],
        ctx: &mut MolangContext,
    ) -> Result<Option<[f32; 3]>, GeckoError> {
        let mut out = [0.0f32; 3];
        let mut any = false;
        for axis in 0..3 {
            let mut total = 0.0f32;
            let mut weighted = 0.0f32;
            for (layer, time) in layers.iter().zip(layer_times) {
                let Some(channels) = layer.anim.bones.get(&bone.name) else {
                    continue;
                };
                let Some(stack) = kind.stack(channels) else {
                    continue;
                };
                ctx.set_query("anim_time", *time);
                if let Some(value) = stack[axis].sample(*time, ctx)? {
                    weighted += value * layer.weight;
                    total += layer.weight;
                }
            }
            if total != 0.0 {
                out[axis] = weighted / total;
                any = true;
            }
        }
        Ok(any.then_some(out))
    }

    let mut posed = PosedModel {
        texture_width: model.texture_width,
        texture_height: model.texture_height,
        cubes: Vec::new(),
    };
    for (i, bone) in model.bones.iter().enumerate() {
        let bone_global = global_for(
            i,
            model,
            &index,
            &mut globals,
            layers,
            &layer_times,
            ctx,
        )?;
        for cube in &bone.cubes {
            let pivot = lunar_pivot(cube.pivot);
            let cube_local = mul(
                &mul(
                    &translate(pivot[0], pivot[1], pivot[2]),
                    &rotate_z_y_x(lunar_rotation(cube.rotation)),
                ),
                &translate(-pivot[0], -pivot[1], -pivot[2]),
            );
            let transform = mul(&bone_global, &cube_local);
            let inflate = cube.inflate.unwrap_or(bone.inflate);
            let half = [
                cube.size[0] * 0.5 + inflate,
                cube.size[1] * 0.5 + inflate,
                cube.size[2] * 0.5 + inflate,
            ];
            let center = [
                cube.origin[0] + cube.size[0] * 0.5,
                cube.origin[1] + cube.size[1] * 0.5,
                cube.origin[2] + cube.size[2] * 0.5,
            ];
            let min = [center[0] - half[0], center[1] - half[1], center[2] - half[2]];
            let max = [center[0] + half[0], center[1] + half[1], center[2] + half[2]];
            let mirror = cube.mirror.unwrap_or(bone.mirror);
            let mut quads = Vec::with_capacity(6);
            for face in FACES {
                let Some((rect, corners)) = face_rect(cube, face, min, max, mirror) else {
                    continue;
                };
                let mut out = [[0.0f32; 3]; 4];
                for (slot, corner) in out.iter_mut().zip(corners.iter()) {
                    let posed_corner = transform_point(&transform, *corner);
                    *slot = [
                        posed_corner[0] / UNITS_PER_BLOCK,
                        posed_corner[1] / UNITS_PER_BLOCK,
                        posed_corner[2] / UNITS_PER_BLOCK,
                    ];
                }
                quads.push(GeoQuad { corners: out, uv: rect });
            }
            posed.cubes.push(PosedCube { bone: i, quads });
        }
    }
    Ok(posed)
}

/// Face order used by [`evaluate_pose`]: west, east, down, up, north, south.
pub const FACES: [&str; 6] = ["west", "east", "down", "up", "north", "south"];

/// UV rect and four corners (in model units) for one cube face, or `None` when the face
/// is culled: zero-size boxes keep only the faces on their zero axis, and a per-face UV
/// map that lacks this face skips it (`zeyyipykrxcnuk`).
fn face_rect(
    cube: &GeoCube,
    face: &str,
    min: [f32; 3],
    max: [f32; 3],
    mirror: bool,
) -> Option<([f32; 4], [[f32; 3]; 4])> {
    // lmkjfmemkwtpxv: the first zero dimension keeps only faces perpendicular to it.
    let zero_axis = [cube.size[0], cube.size[1], cube.size[2]]
        .iter()
        .position(|size| *size == 0.0);
    if let Some(axis) = zero_axis {
        if face_axis(face) != axis {
            return None;
        }
    }

    // Lunar uses integer sizes and texture dimensions for UV math (swkvvhhscckmcu).
    let size = [cube.size[0].round(), cube.size[1].round(), cube.size[2].round()];
    let (sx, sy, sz) = (size[0], size[1], size[2]);
    let (u, v) = (cube.box_uv[0], cube.box_uv[1]);
    let (start_u, start_v, width, height) = match cube.face_uv.as_ref() {
        Some(map) => {
            let [u, v, w, h] = *map.get(face)?;
            (u, v, w, h)
        }
        None => match face {
            "east" => (u, v + sz, sz, sy),
            "west" => (u + sz + sx, v + sz, sz, sy),
            "north" => (u + sz, v + sz, sx, sy),
            "south" => (u + sz + sx + sz, v + sz, sx, sy),
            "up" => (u + sz, v, sx, sz),
            // The down face's V runs backwards (swkvvhhscckmcu.gvxiqwibkfhras).
            _ => (u + sz + sx, v + sz, sx, -sz),
        },
    };
    // yocolciybnmjby: non-mirrored faces swap the U start/end.
    let uv = if mirror {
        [start_u, start_v, width, height]
    } else {
        [start_u + width, start_v, -width, height]
    };

    let mut corners = match face {
        "west" => [
            [min[0], min[1], max[2]],
            [min[0], min[1], min[2]],
            [min[0], max[1], min[2]],
            [min[0], max[1], max[2]],
        ],
        "east" => [
            [max[0], min[1], min[2]],
            [max[0], min[1], max[2]],
            [max[0], max[1], max[2]],
            [max[0], max[1], min[2]],
        ],
        "down" => [
            [min[0], min[1], min[2]],
            [max[0], min[1], min[2]],
            [max[0], min[1], max[2]],
            [min[0], min[1], max[2]],
        ],
        "up" => [
            [min[0], max[1], max[2]],
            [max[0], max[1], max[2]],
            [max[0], max[1], min[2]],
            [min[0], max[1], min[2]],
        ],
        "north" => [
            [max[0], min[1], min[2]],
            [min[0], min[1], min[2]],
            [min[0], max[1], min[2]],
            [max[0], max[1], min[2]],
        ],
        _ => [
            [min[0], min[1], max[2]],
            [max[0], min[1], max[2]],
            [max[0], max[1], max[2]],
            [min[0], max[1], max[2]],
        ],
    };
    if mirror {
        // Reverse winding, keeping the first corner: (0, 1, 2, 3) -> (0, 3, 2, 1).
        corners = [corners[0], corners[3], corners[2], corners[1]];
    }
    Some((uv, corners))
}

#[cfg(test)]
mod tests {
    use super::*;

    const GEO: &str = r#"{
        "format_version": "1.12.0",
        "minecraft:geometry": [{
            "description": {"identifier": "geometry.test", "texture_width": 16, "texture_height": 16},
            "bones": [
                {"name": "root", "pivot": [0, 0, 0]},
                {"name": "child", "parent": "root", "pivot": [0, 8, 0], "cubes": [
                    {"origin": [-2, 6, -1], "size": [4, 4, 2], "uv": [0, 0]}
                ]},
                {"name": "child2", "parent": "child", "pivot": [0, 0, 0]}
            ]
        }]
    }"#;

    const ANIM: &str = r#"{
        "format_version": "1.8.0",
        "animations": {
            "main": {"loop": true, "animation_length": 2.0, "bones": {
                "child": {"rotation": {"vector": [0, "q.anim_time * 90", 0]},
                          "position": {"vector": [0, "math.cos(q.anim_time) * 2", 0]}}
            }},
            "hold": {"loop": "hold_on_last_frame", "animation_length": 1.0, "bones": {}},
            "rot": {"loop": true, "animation_length": 4.0, "bones": {
                "child": {"rotation": {"vector": [0, "q.anim_time * 90", 0]}}
            }},
            "once": {"loop": false, "animation_length": 1.0, "bones": {
                "child": {"rotation": {"0.0": [0, 0, 0], "1.0": [0, 90, 0]}}
            }}
        }
    }"#;

    #[test]
    fn parses_geo_hierarchy_and_cube() {
        let model = parse_geo(GEO).unwrap();
        assert_eq!(model.identifier, "geometry.test");
        assert_eq!((model.texture_width, model.texture_height), (16.0, 16.0));
        assert_eq!(model.bones.len(), 3);
        assert_eq!(model.bones[1].parent.as_deref(), Some("root"));
        assert_eq!(model.bones[1].cubes[0].size, [4.0, 4.0, 2.0]);
    }

    #[test]
    fn rejects_missing_parent_and_cycles() {
        let missing = GEO.replace("\"parent\": \"root\"", "\"parent\": \"ghost\"");
        assert!(matches!(parse_geo(&missing), Err(GeckoError::Hierarchy(_))));
        let cycle = GEO.replace("\"name\": \"root\", \"pivot\": [0, 0, 0]", "\"name\": \"root\", \"parent\": \"child2\", \"pivot\": [0, 0, 0]");
        assert!(matches!(parse_geo(&cycle), Err(GeckoError::Hierarchy(_))));
    }

    #[test]
    fn rejects_bad_json_and_accepts_many_bones() {
        assert!(matches!(parse_geo("{"), Err(GeckoError::Json(_))));
        // No bone roof: far past the old 4096 cap still parses.
        let bones: Vec<String> = (0..5000).map(|i| format!("{{\"name\": \"b{i}\"}}")).collect();
        let huge = format!(
            "{{\"minecraft:geometry\": [{{\"description\": {{}}, \"bones\": [{}]}}]}}",
            bones.join(",")
        );
        assert_eq!(parse_geo(&huge).unwrap().bones.len(), 5000);
    }

    #[test]
    fn deep_bone_chain_parses_and_poses_without_recursing() {
        // Bone counts have no roof: a 100k-long parent chain must not recurse
        // (validation is per-bone coloured, posing walks the chain iteratively).
        let count = 100_000;
        let mut bones = String::from(r#"{"name":"b0"}"#);
        for i in 1..count {
            bones.push_str(&format!(r#",{{"name":"b{i}","parent":"b{}"}}"#, i - 1));
        }
        let json = format!(
            r#"{{"minecraft:geometry":[{{"description":{{}},"bones":[{bones}]}}]}}"#
        );
        let model = parse_geo(&json).unwrap();
        assert_eq!(model.bones.len(), count);
        let mut ctx = MolangContext::new();
        let posed = evaluate_pose(&model, None, 0.0, &mut ctx).unwrap();
        assert!(posed.cubes.is_empty());
    }

    #[test]
    fn parses_animations_and_loop_semantics() {
        let file = parse_anim(ANIM).unwrap();
        assert_eq!(file.animations.len(), 4);
        let main = &file.animations["main"];
        assert_eq!(main.looped, AnimLoop::Loop);
        assert_eq!(file.time_for(main, 2.5), 0.5);
        let hold = &file.animations["hold"];
        assert_eq!(hold.looped, AnimLoop::HoldOnLastFrame);
        assert_eq!(file.time_for(hold, 5.0), 1.0);
        let once = &file.animations["once"];
        assert_eq!(once.looped, AnimLoop::Once);
        // Once clamps to the end instead of wrapping (research/38 §4.2 / gap 14).
        assert_eq!(file.time_for(once, 5.0), 1.0);
    }

    #[test]
    fn poses_bone_hierarchy() {
        let model = parse_geo(GEO).unwrap();
        let mut ctx = MolangContext::new();
        // No animation channels: geometry defaults only. The cube is 4x4x2 centered at
        // (0,8,0) in model units.
        let posed = evaluate_pose(&model, None, 0.0, &mut ctx).unwrap();
        assert_eq!(posed.cubes.len(), 1);
        let quad = posed.cubes[0].quads[0];
        // x = -2/16 = -0.125 in block units.
        assert!((quad.corners[0][0] - -0.125).abs() < 1e-5, "{:?}", quad.corners);
        // y spans 6..10 model units -> 0.375..0.625.
        let ys: Vec<f32> = quad.corners.iter().map(|c| c[1]).collect();
        assert!(ys.iter().any(|y| (*y - 0.375).abs() < 1e-5));
        assert!(ys.iter().any(|y| (*y - 0.625).abs() < 1e-5));
        // Every face exists and carries a finite, non-degenerate UV rect.
        assert_eq!(posed.cubes[0].quads.len(), 6);
        assert!(posed.cubes[0]
            .quads
            .iter()
            .all(|q| q.uv.iter().all(|value| value.is_finite()) && q.uv[2] != 0.0 && q.uv[3] != 0.0));
    }

    #[test]
    fn ninety_degree_rotation_around_pivot() {
        let model = parse_geo(GEO).unwrap();
        let anims = parse_anim(ANIM).unwrap();
        let mut ctx = MolangContext::new();
        // t=1 on the rotation-only anim: child rotated 90 degrees around Y at pivot (0,8,0).
        // The cube's x extent rotates into z, so corners swap x/z magnitudes.
        let posed = evaluate_pose(&model, Some(&anims.animations["rot"]), 1.0, &mut ctx).unwrap();
        let quad = posed.cubes[0].quads[0];
        let xs: Vec<f32> = quad.corners.iter().map(|c| c[0].abs()).collect();
        let zs: Vec<f32> = quad.corners.iter().map(|c| c[2].abs()).collect();
        // Before rotation the west face sat at x = -2 with z spanning -1..1. After 90 deg
        // around Y, x' = z (so |x| = 1 unit) and z' = -x (so |z| = 2 units).
        assert!(xs.iter().any(|x| (*x - 0.0625).abs() < 1e-4), "{xs:?}");
        assert!(zs.iter().any(|z| (*z - 0.125).abs() < 1e-4), "{zs:?}");
    }

    #[test]
    fn pose_honours_once_and_hold_loop_semantics() {
        let model = parse_geo(GEO).unwrap();
        let anims = parse_anim(ANIM).unwrap();
        let mut ctx = MolangContext::new();
        let once = &anims.animations["once"];
        let at_end = evaluate_pose(&model, Some(once), 1.0, &mut ctx).unwrap();
        let past_end = evaluate_pose(&model, Some(once), 9.0, &mut ctx).unwrap();
        assert_eq!(at_end, past_end);
        let main = &anims.animations["main"];
        let wrapped = evaluate_pose(&model, Some(main), 2.5, &mut ctx).unwrap();
        let inside = evaluate_pose(&model, Some(main), 0.5, &mut ctx).unwrap();
        assert_eq!(wrapped, inside);
    }

    #[test]
    fn pivot_and_rotation_conventions_match_lunar() {
        assert_eq!(lunar_pivot([2.0, 3.0, 4.0]), [-2.0, 3.0, 4.0]);
        let radians = lunar_rotation([10.0, 20.0, 30.0]);
        assert!((radians[0] - (-10.0f32).to_radians()).abs() < 1e-6);
        assert!((radians[1] - (-20.0f32).to_radians()).abs() < 1e-6);
        assert!((radians[2] - 30.0f32.to_radians()).abs() < 1e-6);
    }

    #[test]
    fn rotation_order_is_z_then_y_then_x() {
        // With Rz*Ry*Rx, X applies first: (1,0,0) -> Ry(90) -> (0,0,-1) -> Rz(90) -> (0,0,-1).
        let m = rotate_z_y_x([90.0f32.to_radians(), 90.0f32.to_radians(), 90.0f32.to_radians()]);
        let p = transform_point(&m, [1.0, 0.0, 0.0]);
        assert!(p[0].abs() < 1e-5 && p[1].abs() < 1e-5 && (p[2] + 1.0).abs() < 1e-5, "{p:?}");
        // The opposite order would land on (0, 0, 1) instead.
        let opposite = mul(&mul(
            &rotate_z_y_x([90.0f32.to_radians(), 0.0, 0.0]),
            &rotate_z_y_x([0.0, 90.0f32.to_radians(), 0.0]),
        ), &rotate_z_y_x([0.0, 0.0, 90.0f32.to_radians()]));
        let q = transform_point(&opposite, [1.0, 0.0, 0.0]);
        assert!((q[2] - 1.0).abs() < 1e-5, "{q:?}");
    }

    #[test]
    fn keyframe_map_form_interpolates() {
        let anim = parse_anim(ANIM).unwrap();
        let axis = anim.animations["once"].bones["child"].rotation.as_ref().unwrap()[1].clone();
        let mut ctx = MolangContext::new();
        assert_eq!(axis.sample(0.0, &mut ctx).unwrap(), Some(0.0));
        assert!((axis.sample(0.5, &mut ctx).unwrap().unwrap() - 45.0).abs() < 1e-4);
        assert_eq!(axis.sample(1.0, &mut ctx).unwrap(), Some(90.0));
    }

    #[test]
    fn derived_animation_length_is_the_last_keyframe_time() {
        let anim = parse_anim(
            r#"{"animations": {"a": {"bones": {"b": {"rotation":
                {"0.0": [0, 0, 0], "1.0": [0, 90, 0]}}}}}}"#,
        )
        .unwrap();
        // No animation_length in the file: the last keyframe is at 1.0, so the
        // animation is 1 second long, not 2.
        assert_eq!(anim.animations["a"].animation_length, 1.0);
    }

    #[test]
    fn easing_changes_interpolation() {
        // The segment's easing comes from the keyframe that ends it (the later keyframe
        // carries from/to in Lunar's keyframe model).
        let ease_in = r#"{"animations": {"a": {"animation_length": 1.0,
            "bones": {"b": {"rotation": {"0.0": {"vector": [0, 0, 0]},
                                         "1.0": {"vector": [0, 90, 0], "easing": "easeInQuad"}}}}}}}"#;
        let anim = parse_anim(ease_in).unwrap();
        let axis = anim.animations["a"].bones["b"].rotation.as_ref().unwrap()[1].clone();
        let mut ctx = MolangContext::new();
        let mid = axis.sample(0.5, &mut ctx).unwrap().unwrap();
        assert!((mid - 22.5).abs() < 1e-4, "easeInQuad(0.5) = 0.25 -> 22.5, got {mid}");
    }

    #[test]
    fn catmullrom_rewrites_neighbour_args() {
        let json = r#"{"animations": {"a": {"animation_length": 2.0, "bones": {"b": {"rotation": {
            "0.0": [0, 0, 0], "1.0": {"vector": [0, 90, 0], "easing": "catmullrom"}, "2.0": [0, 0, 0]}}}}}}"#;
        let anim = parse_anim(json).unwrap();
        let axis = anim.animations["a"].bones["b"].rotation.as_ref().unwrap()[1].clone();
        assert_eq!(axis.frames.len(), 3);
        assert_eq!(axis.frames[1].args.len(), 2);
        let mut ctx = MolangContext::new();
        // Neighbours are 0 and 0, so the segment uses the Hermite curve with those
        // tangents (not a linear 45).
        let mid = axis.sample(0.5, &mut ctx).unwrap().unwrap();
        let expected = molang::hermite(0.5, 0.0, 0.0, 90.0, 0.0);
        assert!((mid - expected).abs() < 1e-4, "{mid} vs {expected}");
        assert!((mid - 45.0).abs() > 1.0, "catmullrom must not fall back to linear");
    }

    #[test]
    fn flatten_quads_respects_the_caller_bound() {
        let model = parse_geo(GEO).unwrap();
        let mut ctx = MolangContext::new();
        let posed = evaluate_pose(&model, None, 0.0, &mut ctx).unwrap();
        assert_eq!(posed.flatten_quads(0).len(), 0);
        assert_eq!(posed.flatten_quads(3).len(), 3);
        assert_eq!(posed.flatten_quads(usize::MAX).len(), 6);
    }

    fn uv_span(rect: [f32; 4]) -> [f32; 4] {
        let u0 = rect[0].min(rect[0] + rect[2]);
        let u1 = rect[0].max(rect[0] + rect[2]);
        let v0 = rect[1].min(rect[1] + rect[3]);
        let v1 = rect[1].max(rect[1] + rect[3]);
        [u0, v0, u1, v1]
    }

    #[test]
    fn box_uv_unwrap_matches_lunar_layout() {
        let cube = GeoCube {
            size: [4.0, 6.0, 2.0],
            box_uv: [1.0, 3.0],
            ..Default::default()
        };
        let min = [0.0; 3];
        let max = [4.0, 6.0, 2.0];
        let rect = |face: &str| uv_span(face_rect(&cube, face, min, max, false).unwrap().0);
        assert_eq!(rect("east"), [1.0, 5.0, 3.0, 11.0]);
        assert_eq!(rect("north"), [3.0, 5.0, 7.0, 11.0]);
        assert_eq!(rect("west"), [7.0, 5.0, 9.0, 11.0]);
        assert_eq!(rect("south"), [9.0, 5.0, 13.0, 11.0]);
        // Up starts at v (no h offset); down starts at v + d and runs backwards.
        assert_eq!(rect("up"), [3.0, 3.0, 7.0, 5.0]);
        assert_eq!(rect("down"), [7.0, 3.0, 11.0, 5.0]);
        // Signed rects encode Lunar's corner order: U runs backwards when not mirrored.
        assert!(face_rect(&cube, "east", min, max, false).unwrap().0[2] < 0.0);
        assert!(face_rect(&cube, "east", min, max, true).unwrap().0[2] > 0.0);
    }

    #[test]
    fn explicit_face_uv_overrides_box_unwrap() {
        let mut map = BTreeMap::new();
        map.insert("north".to_string(), [2.0, 3.0, 4.0, 5.0]);
        let cube = GeoCube {
            size: [4.0, 6.0, 2.0],
            face_uv: Some(map),
            ..Default::default()
        };
        let rect = face_rect(&cube, "north", [0.0; 3], [4.0, 6.0, 2.0], false).unwrap().0;
        assert_eq!(uv_span(rect), [2.0, 3.0, 6.0, 8.0]);
        // Faces missing from the map are skipped.
        assert!(face_rect(&cube, "south", [0.0; 3], [4.0, 6.0, 2.0], false).is_none());
    }

    #[test]
    fn zero_size_faces_are_culled() {
        let flat = GeoCube {
            size: [0.0, 4.0, 4.0],
            ..Default::default()
        };
        let kept: Vec<&str> = FACES
            .iter()
            .copied()
            .filter(|face| face_rect(&flat, face, [0.0; 3], [0.0, 4.0, 4.0], false).is_some())
            .collect();
        assert_eq!(kept, ["west", "east"]);
    }

    #[test]
    fn mirror_reverses_winding_and_inflate_grows() {
        let cube = GeoCube {
            size: [2.0, 2.0, 2.0],
            mirror: Some(true),
            ..Default::default()
        };
        let (_, plain) = face_rect(&cube, "up", [0.0; 3], [2.0, 2.0, 2.0], false).unwrap();
        let (_, mirrored) = face_rect(&cube, "up", [0.0; 3], [2.0, 2.0, 2.0], true).unwrap();
        assert_eq!(mirrored, [plain[0], plain[3], plain[2], plain[1]]);

        let model = parse_geo(
            r#"{"minecraft:geometry": [{"description": {}, "bones": [
                {"name": "b", "inflate": 1.0, "cubes": [{"origin": [0, 0, 0], "size": [2, 2, 2], "uv": [0, 0]}]}]}]}"#,
        )
        .unwrap();
        let mut ctx = MolangContext::new();
        let posed = evaluate_pose(&model, None, 0.0, &mut ctx).unwrap();
        let xs: Vec<f32> = posed
            .cubes
            .iter()
            .flat_map(|cube| cube.quads.iter())
            .flat_map(|quad| quad.corners.iter())
            .map(|corner| corner[0])
            .collect();
        let min = xs.iter().copied().fold(f32::INFINITY, f32::min);
        let max = xs.iter().copied().fold(f32::NEG_INFINITY, f32::max);
        // 2 model units + 1 unit of inflate on each side = 4 units = 0.25 blocks.
        assert!((max - min - 0.25).abs() < 1e-5, "{min} {max}");
    }

    #[test]
    fn gek_state_machine_selection() {
        let gek = parse_gek(
            r#"{"type": "pet", "attached_bone": "SHOULDER",
                "state_machine": {"name": "molang", "controllers": [{"states": [
                    {"anim": "idle", "plays_when": "q.life_time < 1"},
                    {"anim": "run", "plays_when": "1"}
                ]}]}}"#,
        )
        .unwrap();
        let mut ctx = MolangContext::new();
        ctx.set_query("life_time", 0.5);
        assert_eq!(gek.animation_at(&mut ctx), "idle");
        ctx.set_query("life_time", 5.0);
        assert_eq!(gek.animation_at(&mut ctx), "run");

        let single = parse_gek(r#"{"state_machine": {"name": "single", "anim": "main"}}"#).unwrap();
        assert_eq!(single.animation_at(&mut ctx), "main");
        let none = parse_gek(r#"{"default_anim": "main"}"#).unwrap();
        assert_eq!(none.animation_at(&mut ctx), "main");

        // simple_movement: move when |speed| > 0.01.
        let movement = parse_gek(
            r#"{"state_machine": {"name": "simple_movement", "idle_anim": "idle", "move_anim": "walk"}}"#,
        )
        .unwrap();
        let idle = movement.selection(SelectionInputs { speed: 0.0, attack_age: None }, &mut ctx);
        assert_eq!(idle.primary().unwrap().anim, "idle");
        let moving = movement.selection(SelectionInputs { speed: 1.0, attack_age: None }, &mut ctx);
        assert_eq!(moving.primary().unwrap().anim, "walk");

        // attacking: entering inside the window, leaving after it, idle without one.
        let attacking = parse_gek(
            r#"{"state_machine": {"name": "attacking", "idle_anim": "idle",
                "entering_attack_anim": "swing", "leaving_attack_anim": "recover",
                "attack_anim_length": 0.5}}"#,
        )
        .unwrap();
        let entering = attacking.selection(SelectionInputs { speed: 0.0, attack_age: Some(0.2) }, &mut ctx);
        assert_eq!(entering.primary().unwrap().anim, "swing");
        let leaving = attacking.selection(SelectionInputs { speed: 0.0, attack_age: Some(0.8) }, &mut ctx);
        assert_eq!(leaving.primary().unwrap().anim, "recover");
        let idle = attacking.selection(SelectionInputs::default(), &mut ctx);
        assert_eq!(idle.primary().unwrap().anim, "idle");

        // Molang states: exact 1.0 gate, per-state transition ticks, default 10.
        let ticks = parse_gek(
            r#"{"state_machine": {"name": "molang", "controllers": [{"default_transition_ticks": 8,
                "states": [{"anim": "a", "plays_when": "1", "transition_ticks": "v.t ? 4 : 6",
                            "transition_easing": "easeOutSine", "animation_speed": "2"}]}]}}"#,
        )
        .unwrap();
        let selected = ticks.selection(SelectionInputs::default(), &mut ctx);
        assert_eq!(selected.primary().unwrap().transition_ticks, 6);
        assert_eq!(selected.primary().unwrap().transition_easing, "easeOutSine");
        assert_eq!(selected.primary().unwrap().speed, 2.0);
    }

    #[test]
    fn gek_model_variant_map_resolves_classic_path() {
        let gek = parse_gek(
            r#"{"model": {
                "lunar:cosmetics/models/gek/suits/flame_hands/flame_hands.geo.json": "!q.is_slim_model",
                "lunar:cosmetics/models/gek/suits/flame_hands/flame_hands_slim.geo.json": "q.is_slim_model"
            }}"#,
        )
        .unwrap();
        assert_eq!(
            gek.model,
            "lunar:cosmetics/models/gek/suits/flame_hands/flame_hands.geo.json"
        );
        let plain = parse_gek(r#"{"model": "lunar:x.geo.json"}"#).unwrap();
        assert_eq!(plain.model, "lunar:x.geo.json");
    }

    #[test]
    fn animation_chain_resolves_wait_and_loop() {
        let gek = parse_gek(
            r#"{"animation": [{"name": "a", "loop": true}, {"name": "b", "loop": false}]}"#,
        )
        .unwrap();
        assert_eq!(gek.animation, "a");
        assert_eq!(gek.animation_chain.len(), 2);
        let anims = parse_anim(
            r#"{"animations": {"a": {"loop": true, "animation_length": 1.0},
                               "b": {"loop": false, "animation_length": 2.0}}}"#,
        )
        .unwrap();
        // 10 transition ticks = 0.5 s waits: wait, a(1), wait, b(2), wait.
        let segments = gek.chain_segments(&anims, 10);
        assert_eq!(segments.len(), 5);
        assert_eq!((segments[0].start, segments[0].end), (0.0, 0.5));
        assert_eq!((segments[1].start, segments[1].end), (0.5, 1.5));
        assert_eq!(segments[4].end, 4.5);
        let wait = gek.sample_chain(&anims, 0.25, 10).unwrap();
        assert!(wait.in_wait && wait.anim == "a");
        let playing = gek.sample_chain(&anims, 0.75, 10).unwrap();
        assert!(!playing.in_wait && playing.anim == "a");
        assert!((playing.time - 0.25).abs() < 1e-5);
        // Looped entry wraps inside its segment.
        let wrapped = gek.sample_chain(&anims, 1.25, 10).unwrap();
        assert!((wrapped.time - 0.75).abs() < 1e-5);
    }

    #[test]
    fn instruction_keyframes_are_parsed_and_queryable() {
        let anims = parse_anim(
            r#"{"animations": {"a": {"animation_length": 2.0,
                "sound_effects": {"0.5": {"effect": "step"}, "1.5": [{"effect": "ding"}]},
                "particle_effects": {"1.0": {"effect": "spark"}},
                "timeline": {"0.25": "v.wave = 1"}}}}"#,
        )
        .unwrap();
        let anim = &anims.animations["a"];
        assert_eq!(anim.instructions.len(), 4);
        assert_eq!(anim.instructions[0].kind, InstructionKind::Timeline);
        assert_eq!(anim.instructions_between(0.4, 1.1).len(), 2);
    }

    #[test]
    fn layers_blend_by_weight() {
        let model = parse_geo(GEO).unwrap();
        let anims = parse_anim(
            r#"{"animations": {
                "zero": {"animation_length": 1.0, "bones": {"child": {"rotation": {"vector": [0, 0, 0]}}}},
                "ninety": {"animation_length": 1.0, "bones": {"child": {"rotation": {"vector": [0, 90, 0]}}}}}}"#,
        )
        .unwrap();
        let mut ctx = MolangContext::new();
        let half = evaluate_pose_layers(
            &model,
            &[
                AnimationLayer { anim: &anims.animations["zero"], weight: 0.5, speed: 1.0 },
                AnimationLayer { anim: &anims.animations["ninety"], weight: 0.5, speed: 1.0 },
            ],
            0.0,
            &mut ctx,
        )
        .unwrap();
        let full = evaluate_pose(&model, Some(&anims.animations["ninety"]), 0.0, &mut ctx).unwrap();
        assert_ne!(half, full);
        let zero = evaluate_pose(&model, Some(&anims.animations["zero"]), 0.0, &mut ctx).unwrap();
        assert_ne!(half, zero);
    }

    #[test]
    fn transition_weight_eases_over_ticks() {
        let transition = Transition::new(
            ChainEntry::new("a", AnimLoop::Loop),
            ChainEntry::new("b", AnimLoop::Once),
        );
        assert_eq!(transition.duration(), 0.5);
        assert_eq!(transition.weight_at(0.0), 0.0);
        assert!((transition.weight_at(0.25) - 0.5).abs() < 1e-6);
        assert_eq!(transition.weight_at(9.0), 1.0);
        let instant = Transition {
            ticks: 0,
            ..transition
        };
        assert_eq!(instant.weight_at(0.0), 1.0);
    }

    #[test]
    fn local_lunar_assets_parse_when_present() {
        let root = std::env::var_os("USERPROFILE")
            .map(|home| Path::new(&home).join(".lunarclient"));
        let Some(root) = root else { return };
        if !root.exists() {
            return;
        }
        let dirs = [
            root.join("jit").join("assets").join("lunar-jit"),
            root.join("textures").join("assets").join("lunar"),
        ];
        let (mut geos, mut anims, mut geks, mut failures) = (0, 0, 0, 0);
        for dir in &dirs {
            let mut stack = vec![dir.clone()];
            while let Some(current) = stack.pop() {
                let Ok(entries) = std::fs::read_dir(&current) else { continue };
                for entry in entries.flatten() {
                    let path = entry.path();
                    if path.is_dir() {
                        stack.push(path);
                        continue;
                    }
                    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
                    let result = if name.ends_with(".geo.json") {
                        geos += 1;
                        load_geo(&path).map(|_| ())
                    } else if name.ends_with(".anim.json") {
                        anims += 1;
                        load_anim(&path).map(|_| ())
                    } else if name.ends_with(".gek.json") {
                        geks += 1;
                        load_gek(&path).map(|_| ())
                    } else {
                        continue;
                    };
                    if let Err(err) = result {
                        failures += 1;
                        if failures <= 5 {
                            eprintln!("gecko scan: {} failed: {err}", path.display());
                        }
                    }
                }
            }
        }
        eprintln!("gecko scan: geo={geos} anim={anims} gek={geks} failures={failures}");
        assert!(geos + anims + geks > 0, "expected Lunar GeckoLib assets locally");
        assert_eq!(failures, 0, "all cached GeckoLib assets must parse");
    }
}
