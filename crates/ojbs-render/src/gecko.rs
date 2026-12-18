//! GeckoLib/Bedrock model loading and posing: `.geo.json` geometry, `.anim.json`
//! animations and `.gek.json` descriptors, evaluated with the Molang subset in
//! [`crate::molang`].
//!
//! Produces render-ready quads: every cube is expanded to six faces with corner positions in
//! block units (Bedrock's 16 model units = 1 block) and normalized UV rectangles. Bone
//! hierarchy transforms use Bedrock semantics: each bone rotates/scales around its pivot,
//! then the animation's position offset is applied, then the parent transform.
//!
//! All parsing is bounded (`MAX_BONES`, `MAX_CUBES`, `MAX_ANIMATIONS`) and fail-closed: bad
//! JSON returns a typed error, never a panic. Unknown keys are ignored so newer schema
//! revisions stay loadable.

use std::collections::BTreeMap;
use std::path::Path;

use serde_json::Value;

use crate::molang::{self, MolangContext, MolangError};

/// Maximum bones in one geometry.
pub const MAX_BONES: usize = 4096;
/// Maximum cubes across all bones of one geometry.
pub const MAX_CUBES: usize = 65536;
/// Maximum animations in one `.anim.json`.
pub const MAX_ANIMATIONS: usize = 512;
/// Bedrock model units per block.
pub const UNITS_PER_BLOCK: f32 = 16.0;

/// Why a GeckoLib asset could not be loaded or posed.
#[derive(Debug, Clone, PartialEq)]
pub enum GeckoError {
    /// File could not be read.
    Io(String),
    /// JSON was malformed or had the wrong shape.
    Json(String),
    /// A bound (`MAX_BONES`, `MAX_CUBES`, `MAX_ANIMATIONS`) was exceeded.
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
    /// Pivot in model units (Bedrock space, Y up, Z forward).
    pub pivot: [f32; 3],
    /// Initial rotation in degrees.
    pub rotation: [f32; 3],
    pub cubes: Vec<GeoCube>,
}

/// One cube (box) from a `.geo.json`, all in model units.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct GeoCube {
    pub origin: [f32; 3],
    pub size: [f32; 3],
    pub pivot: [f32; 3],
    pub rotation: [f32; 3],
    pub inflate: f32,
    pub mirror: bool,
    /// Explicit per-face UV rects `[u, v, w, h]` in texture pixels, keyed by face name.
    /// When `None` the cube uses `box_uv`.
    pub face_uv: Option<BTreeMap<String, [f32; 4]>>,
    /// Box UV origin `[u, v]` for the standard unwrap.
    pub box_uv: [f32; 2],
}

/// A parsed `.geo.json` (first geometry entry).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct GeoModel {
    pub identifier: String,
    pub texture_width: f32,
    pub texture_height: f32,
    pub bones: Vec<GeoBone>,
}

/// Animation channel for one bone: three Molang values (numbers or expression strings).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct BoneChannels {
    pub position: Option<[Value; 3]>,
    pub rotation: Option<[Value; 3]>,
    pub scale: Option<[Value; 3]>,
}

/// One named animation.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct GeoAnimation {
    pub name: String,
    pub looped: AnimLoop,
    pub animation_length: f32,
    pub bones: BTreeMap<String, BoneChannels>,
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

/// One state of a Molang state machine.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct StateEntry {
    pub anim: String,
    pub plays_when: String,
}

/// How a `.gek.json` chooses animations.
#[derive(Debug, Clone, Default, PartialEq)]
pub enum StateMachine {
    #[default]
    None,
    Single {
        anim: String,
    },
    Molang {
        states: Vec<StateEntry>,
    },
}

/// A parsed `.gek.json` descriptor.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct GekDescriptor {
    pub kind: String,
    pub attached_bone: String,
    pub model: String,
    pub texture: String,
    pub animation: String,
    pub default_anim: String,
    pub state_machine: StateMachine,
}

/// A render-ready face: four corners (block units, model space) and a UV rect in pixels.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct GeoQuad {
    pub corners: [[f32; 3]; 4],
    /// `[u, v, w, h]` in texture pixels.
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

/// Maximum quads one pose may carry into the in-world upload path.
pub const MAX_POSE_QUADS: usize = 1024;

impl PosedModel {
    /// Flatten the posed cubes into quads, stopping at `max_quads` (bounded by
    /// [`MAX_POSE_QUADS`] at the call sites that upload).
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

/// Rotation in degrees around the X then Y then Z axes (Bedrock order is XYZ applied in
/// that order around the pivot).
fn rotate_degrees(rot: [f32; 3]) -> Mat4 {
    let (x, y, z) = (
        rot[0].to_radians(),
        rot[1].to_radians(),
        rot[2].to_radians(),
    );
    let (sx, cx) = x.sin_cos();
    let (sy, cy) = y.sin_cos();
    let (sz, cz) = z.sin_cos();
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
    mul(&mul(&rx, &ry), &rz)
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

fn channel(value: Option<&Value>) -> Option<[Value; 3]> {
    let Value::Object(map) = value? else {
        return None;
    };
    let Value::Array(items) = map.get("vector")? else {
        return None;
    };
    let mut out = [
        Value::from(0.0),
        Value::from(0.0),
        Value::from(0.0),
    ];
    for (slot, item) in out.iter_mut().zip(items.iter()) {
        *slot = item.clone();
    }
    Some(out)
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
        texture_width: json_f32(&description, "texture_width").max(1.0),
        texture_height: json_f32(&description, "texture_height").max(1.0),
        bones: Vec::new(),
    };
    let bones = geometry
        .get("bones")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    if bones.len() > MAX_BONES {
        return Err(GeckoError::Limit(format!(
            "{} bones over the {MAX_BONES} cap",
            bones.len()
        )));
    }
    let mut total_cubes = 0usize;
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
            cubes: Vec::new(),
        };
        if let Some(cubes) = bone.get("cubes").and_then(Value::as_array) {
            total_cubes += cubes.len();
            if total_cubes > MAX_CUBES {
                return Err(GeckoError::Limit(format!(
                    "{total_cubes} cubes over the {MAX_CUBES} cap"
                )));
            }
            for cube in cubes {
                let mut parsed_cube = GeoCube {
                    origin: vec3(cube.get("origin")),
                    size: vec3(cube.get("size")),
                    pivot: vec3(cube.get("pivot")),
                    rotation: vec3(cube.get("rotation")),
                    inflate: json_f32(cube, "inflate"),
                    mirror: cube.get("mirror").and_then(Value::as_bool).unwrap_or(false),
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
                            let uv_size =
                                spec.get("uv_size").map(|v| vec3(Some(v))).unwrap_or([0.0; 3]);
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

/// Ensures every parent exists and the parent graph is acyclic.
fn validate_hierarchy(model: &GeoModel) -> Result<(), GeckoError> {
    let index: BTreeMap<&str, usize> = model
        .bones
        .iter()
        .enumerate()
        .map(|(i, bone)| (bone.name.as_str(), i))
        .collect();
    for (i, bone) in model.bones.iter().enumerate() {
        let mut seen = vec![false; model.bones.len()];
        let mut current = i;
        seen[current] = true;
        loop {
            let Some(parent) = &model.bones[current].parent else {
                break;
            };
            let Some(&next) = index.get(parent.as_str()) else {
                return Err(GeckoError::Hierarchy(format!(
                    "bone {:?} has missing parent {parent:?}",
                    bone.name
                )));
            };
            if seen[next] {
                return Err(GeckoError::Hierarchy(format!(
                    "cycle through bone {:?}",
                    bone.name
                )));
            }
            seen[next] = true;
            current = next;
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
    if animations.len() > MAX_ANIMATIONS {
        return Err(GeckoError::Limit(format!(
            "{} animations over the {MAX_ANIMATIONS} cap",
            animations.len()
        )));
    }
    let mut out = AnimFile::default();
    for (name, anim) in animations {
        let looped = match anim.get("loop") {
            Some(Value::Bool(true)) => AnimLoop::Loop,
            Some(Value::String(text)) if text == "hold_on_last_frame" => AnimLoop::HoldOnLastFrame,
            _ => AnimLoop::Once,
        };
        let mut parsed = GeoAnimation {
            name: name.clone(),
            looped,
            animation_length: json_f32(&anim, "animation_length").max(0.0),
            bones: BTreeMap::new(),
        };
        if let Some(bones) = anim.get("bones").and_then(Value::as_object) {
            for (bone, channels) in bones {
                parsed.bones.insert(
                    bone.clone(),
                    BoneChannels {
                        position: channel(channels.get("position")),
                        rotation: channel(channels.get("rotation")),
                        scale: channel(channels.get("scale")),
                    },
                );
            }
        }
        out.animations.insert(name, parsed);
    }
    Ok(out)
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
            },
            Some("molang") => {
                let mut states = Vec::new();
                if let Some(controllers) = sm.get("controllers").and_then(Value::as_array) {
                    for controller in controllers {
                        if let Some(entries) = controller.get("states").and_then(Value::as_array) {
                            for entry in entries {
                                states.push(StateEntry {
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
                                });
                            }
                        }
                    }
                }
                StateMachine::Molang { states }
            }
            _ => StateMachine::None,
        },
        _ => StateMachine::None,
    };
    Ok(GekDescriptor {
        kind: text("type"),
        attached_bone: text("attached_bone"),
        model: text("model"),
        texture: text("texture"),
        animation: text("animation"),
        default_anim: text("default_anim"),
        state_machine,
    })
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

impl GekDescriptor {
    /// Chosen animation name for a time, evaluating Molang `plays_when` predicates in order
    /// (first true state wins) and falling back to `default_anim`/`"main"`.
    pub fn animation_at(&self, ctx: &mut MolangContext) -> String {
        match &self.state_machine {
            StateMachine::Single { anim } => anim.clone(),
            StateMachine::Molang { states } => {
                for state in states {
                    if state.anim.is_empty() {
                        continue;
                    }
                    if molang::eval_bool(&state.plays_when, ctx) {
                        return state.anim.clone();
                    }
                }
                if !self.default_anim.is_empty() {
                    self.default_anim.clone()
                } else {
                    "main".to_string()
                }
            }
            StateMachine::None => {
                if !self.default_anim.is_empty() {
                    self.default_anim.clone()
                } else {
                    "main".to_string()
                }
            }
        }
    }
}

impl AnimFile {
    /// Animation time for `anim` at `time_seconds`, honouring loop/once/hold semantics.
    pub fn time_for(&self, anim: &GeoAnimation, time_seconds: f32) -> f32 {
        let length = anim.animation_length.max(0.0);
        if length <= 0.0 {
            return time_seconds.max(0.0);
        }
        match anim.looped {
            AnimLoop::Loop => time_seconds.rem_euclid(length),
            AnimLoop::Once => time_seconds.clamp(0.0, length),
            AnimLoop::HoldOnLastFrame => time_seconds.min(length),
        }
    }
}

/// Poses `model` with `anim` at `time_seconds`, returning transformed quads.
///
/// `ctx` supplies query/context values; `query.anim_time` and `query.life_time` are set to
/// the animation time before evaluation (caller-provided values are overwritten).
pub fn evaluate_pose(
    model: &GeoModel,
    anim: Option<&GeoAnimation>,
    time_seconds: f32,
    ctx: &mut MolangContext,
) -> Result<PosedModel, GeckoError> {
    let time = match anim {
        Some(anim) => time_seconds.rem_euclid(anim.animation_length.max(0.0) + f32::EPSILON),
        None => time_seconds,
    };
    ctx.set_query("anim_time", time);
    ctx.set_query("life_time", time);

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
        anim: Option<&GeoAnimation>,
        time: f32,
        ctx: &mut MolangContext,
    ) -> Result<Mat4, GeckoError> {
        if let Some(m) = globals[i] {
            return Ok(m);
        }
        let bone = &model.bones[i];
        let parent = match &bone.parent {
            Some(name) => {
                let &pi = index
                    .get(name.as_str())
                    .ok_or_else(|| GeckoError::Hierarchy(format!("missing parent {name:?}")))?;
                global_for(pi, model, index, globals, anim, time, ctx)?
            }
            None => IDENTITY,
        };
        let channels = anim
            .and_then(|a| a.bones.get(&bone.name))
            .cloned()
            .unwrap_or_default();
        let position = match &channels.position {
            Some(values) => molang::eval_vector3(values, ctx)?,
            None => [0.0; 3],
        };
        let rotation = match &channels.rotation {
            Some(values) => molang::eval_vector3(values, ctx)?,
            None => bone.rotation,
        };
        let scale = match &channels.scale {
            Some(values) => molang::eval_vector3(values, ctx)?,
            None => [1.0; 3],
        };
        let pivot = translate(bone.pivot[0], bone.pivot[1], bone.pivot[2]);
        let inverse = translate(-bone.pivot[0], -bone.pivot[1], -bone.pivot[2]);
        let local = mul(
            &mul(&mul(&pivot, &rotate_degrees(rotation)), &scale_matrix(scale[0], scale[1], scale[2])),
            &inverse,
        );
        let local = mul(&translate(position[0], position[1], position[2]), &local);
        let global = mul(&parent, &local);
        globals[i] = Some(global);
        Ok(global)
    }

    let mut posed = PosedModel {
        texture_width: model.texture_width,
        texture_height: model.texture_height,
        cubes: Vec::new(),
    };
    for (i, bone) in model.bones.iter().enumerate() {
        let bone_global = global_for(i, model, &index, &mut globals, anim, time, ctx)?;
        for cube in &bone.cubes {
            let cube_pivot = translate(cube.pivot[0], cube.pivot[1], cube.pivot[2]);
            let cube_inverse = translate(-cube.pivot[0], -cube.pivot[1], -cube.pivot[2]);
            let cube_local = mul(
                &mul(&cube_pivot, &rotate_degrees(cube.rotation)),
                &cube_inverse,
            );
            let transform = mul(&bone_global, &cube_local);
            let inflate = cube.inflate;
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
            let mut quads = Vec::with_capacity(6);
            for face in FACES {
                let (rect, corners) = face_rect(cube, face, min, max);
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
            posed.cubes.push(PosedCube {
                bone: i,
                quads,
            });
        }
    }
    Ok(posed)
}

/// Face order used by [`evaluate_pose`]: west, east, down, up, north, south.
pub const FACES: [&str; 6] = ["west", "east", "down", "up", "north", "south"];

/// UV rect and four corners (in model units) for one cube face.
fn face_rect(
    cube: &GeoCube,
    face: &str,
    min: [f32; 3],
    max: [f32; 3],
) -> ([f32; 4], [[f32; 3]; 4]) {
    let (w, h, d) = (cube.size[0], cube.size[1], cube.size[2]);
    let (u, v) = (cube.box_uv[0], cube.box_uv[1]);
    let default_rect = match face {
        "east" => [u, v, d, h],
        "north" => [u + d, v, w, h],
        "west" => [u + d + w, v, d, h],
        "south" => [u + 2.0 * d + w, v, w, h],
        "up" => [u + d, v + h, w, d],
        _ => [u + d + w, v + h, w, d],
    };
    let rect = cube
        .face_uv
        .as_ref()
        .and_then(|map| map.get(face).copied())
        .unwrap_or(default_rect);
    let corners = match face {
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
    (rect, corners)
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
            "once": {"bones": {}}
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
    fn rejects_bad_json_and_bone_cap() {
        assert!(matches!(parse_geo("{"), Err(GeckoError::Json(_))));
        let bones: Vec<String> = (0..=MAX_BONES).map(|i| format!("{{\"name\": \"b{i}\"}}")).collect();
        let huge = format!(
            "{{\"minecraft:geometry\": [{{\"description\": {{}}, \"bones\": [{}]}}]}}",
            bones.join(",")
        );
        assert!(matches!(parse_geo(&huge), Err(GeckoError::Limit(_))));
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
        assert_eq!(file.time_for(once, 5.0), 5.0);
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
        // Every face exists and carries a non-negative UV rect.
        assert_eq!(posed.cubes[0].quads.len(), 6);
        assert!(posed.cubes[0].quads.iter().all(|q| q.uv[2] >= 0.0 && q.uv[3] >= 0.0));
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
    fn flatten_quads_is_bounded() {
        let model = parse_geo(GEO).unwrap();
        let mut ctx = MolangContext::new();
        let posed = evaluate_pose(&model, None, 0.0, &mut ctx).unwrap();
        assert_eq!(posed.flatten_quads(0).len(), 0);
        assert_eq!(posed.flatten_quads(3).len(), 3);
        assert_eq!(posed.flatten_quads(MAX_POSE_QUADS).len(), 6);
    }

    #[test]
    fn box_uv_unwrap_matches_bedrock_layout() {
        let cube = GeoCube {
            size: [4.0, 6.0, 2.0],
            box_uv: [1.0, 3.0],
            ..Default::default()
        };
        let min = [0.0; 3];
        let max = [4.0, 6.0, 2.0];
        let rect = |face: &str| face_rect(&cube, face, min, max).0;
        assert_eq!(rect("east"), [1.0, 3.0, 2.0, 6.0]);
        assert_eq!(rect("north"), [3.0, 3.0, 4.0, 6.0]);
        assert_eq!(rect("west"), [7.0, 3.0, 2.0, 6.0]);
        assert_eq!(rect("south"), [9.0, 3.0, 4.0, 6.0]);
        assert_eq!(rect("up"), [3.0, 9.0, 4.0, 2.0]);
        assert_eq!(rect("down"), [7.0, 9.0, 4.0, 2.0]);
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
        let rect = face_rect(&cube, "north", [0.0; 3], [4.0, 6.0, 2.0]).0;
        assert_eq!(rect, [2.0, 3.0, 4.0, 5.0]);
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
