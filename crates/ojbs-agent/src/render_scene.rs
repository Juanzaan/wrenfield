//! Worker-side scene building for in-world cosmetics and the decoded-texture cache.
//!
//! The background appearance worker runs this after every appearance publish: it selects
//! renderable equipped cosmetics, decodes each unique texture asset once through
//! [`ojbs_render::load_texture`] (mcmeta strips become animation frames), poses GeckoLib
//! cosmetics with the bounded evaluator in [`ojbs_render::gecko`], and publishes an
//! immutable [`RenderScene`] under a monotonically increasing revision. The render thread
//! notices the revision change, pushes the full scene to `OjbsWorld` through `Boot`, and
//! never touches the filesystem or the decoder.
//!
//! The flat path covers every locally cached image cosmetic through [`RenderKind`]: back
//! items (`cloak`, `backpack`, suits, bodywear, ...) on the cloak quad, wings on the wide
//! wing quad and headwear (`hat`, `bandanna`, `mask`, ...) on the head quad. GeckoLib models
//! (`.gek.json` + `.geo.json` + `.anim.json` + texture, resolved from the catalogue's local
//! `lunar:` assets) take the model path: each unique model is posed once per scene rebuild
//! and uploaded as bounded quad arrays.
//!
//! Entity pose inputs (head yaw/pitch, slim skin) arrive from the per-entity render hook and
//! are kept in a bounded per-frame [`EntityPoseFrame`] inside [`RenderSceneState`]; the one
//! JNI reader in this module ([`read_entity_pose`]) fills them from the 1.8.9 field map, and
//! every miss falls back to [`ModelPoseInputs::default`].
//!
//! All scene selection, caching, eviction and signature logic is pure and unit-tested
//! (no JNI, no network); only [`TextureCache::load`] and [`ModelCache::load`] touch disk.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::ffi::CStr;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use jvmti_bindings::prelude::{jni, JniEnvRef};

use ojbs_core::cosmetics::{normalize_uuid, AppearanceSnapshot, ResolvedCosmetic};
use ojbs_render::anim_state::{Timeline, TimelineSegment};
use ojbs_render::cloth::{self, Cloth};
use ojbs_render::easing::EasingType;
use ojbs_render::gecko::{
    self, AnimFile, AnimLoop, BoneChannels, GekDescriptor, GeoModel, KeyframeAxis,
    SelectionInputs, StateMachine,
};
use ojbs_render::model_parts::{transform_point, BodyPart, PartRig, ALL_PARTS};
use ojbs_render::molang::MolangContext;
use ojbs_render::skin::{self, SkinInfluences};
use serde_json::Value;

/// Ceiling applied to a texture's `.mcmeta` frametime (ticks).
pub const MAX_FRAMETIME_TICKS: u32 = 1000;
// No scene texture, attachment, frame, byte, model or cache caps: local cosmetic assets
// grow to whatever the install ships. Only numeric overflow is guarded.

/// How a rendered attachment is placed on the player model.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RenderKind {
    /// Back items: cloak, backpack, suits, bodywear, ... on the cloak quad.
    Cloak,
    /// Wings on the wide wing quad.
    Wings,
    /// Headwear: hat, bandanna, mask, glasses, ... on the head quad.
    Head,
    /// A posed GeckoLib model; the attachment's `model_slot` selects it.
    Model,
}

impl RenderKind {
    /// Wire token shared with `OjbsWorld.addAttachment` and the render-thread push.
    pub fn as_str(self) -> &'static str {
        match self {
            RenderKind::Cloak => "cloak",
            RenderKind::Wings => "wings",
            RenderKind::Head => "head",
            RenderKind::Model => "model",
        }
    }
}

/// One decoded texture ready for JNI upload.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SceneTexture {
    pub slot: u32,
    pub width: u32,
    pub height: u32,
    pub frames: u32,
    pub frametime: u32,
    /// Concatenated top-down RGBA8 frames (`frames * width * height * 4` bytes).
    pub pixels: Arc<Vec<u8>>,
}

/// One player -> texture (or model) binding.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SceneAttachment {
    pub player_uuid: String,
    pub kind: RenderKind,
    /// Texture slot for `cloak`/`wings`; the model's texture slot for `model`.
    pub texture_slot: u32,
    /// Model slot for `model` attachments (`0` otherwise).
    pub model_slot: u32,
    pub cosmetic_id: i64,
}

/// One posed, textured quad in model space (block units) with normalized per-corner UVs.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SceneQuad {
    pub corners: [[f32; 3]; 4],
    /// Per-corner `[u, v]` in `0..1` texture space (top-down rows, v0 = top).
    pub uv: [[f32; 2]; 4],
}

/// One posed GeckoLib model ready for JNI upload (parallel arrays, no objects).
#[derive(Debug, Clone, PartialEq)]
pub struct SceneModel {
    pub slot: u32,
    pub texture_slot: u32,
    /// Anchor height above the player's feet.
    pub anchor_y: f32,
    pub quads: Vec<SceneQuad>,
}

/// Immutable render scene published by the worker.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RenderScene {
    pub textures: Vec<SceneTexture>,
    pub models: Vec<SceneModel>,
    pub attachments: Vec<SceneAttachment>,
}

/// Shared between the appearance worker (publishes) and the render thread (reads + pushes).
#[derive(Debug, Clone)]
pub struct RenderSceneState {
    pub revision: u64,
    pub scene: Arc<RenderScene>,
    signature: String,
    /// Live entity poses recorded by the entity hook, consumed by the next scene build.
    pose_frame: EntityPoseFrame,
}

impl Default for RenderSceneState {
    fn default() -> Self {
        Self {
            revision: 0,
            scene: Arc::new(RenderScene::default()),
            signature: String::new(),
            pose_frame: EntityPoseFrame::default(),
        }
    }
}

impl RenderSceneState {
    /// Start a new render frame for pose sampling (called once per frame by the entity hook).
    pub fn begin_pose_frame(&mut self, frame: u64) {
        self.pose_frame.begin_frame(frame);
    }

    /// Record one rendered entity's pose for the current frame (bounded; `false` past the cap).
    pub fn record_entity_pose(&mut self, uuid: &str, inputs: ModelPoseInputs) -> bool {
        self.pose_frame.record(uuid, inputs)
    }

    /// One entity's pose for the current frame, or the rest pose.
    pub fn entity_pose_inputs(&self, uuid: &str) -> ModelPoseInputs {
        self.pose_frame.inputs_for(uuid)
    }

    /// Number of recorded entity poses (test/diagnostic helper).
    pub fn pose_entries(&self) -> usize {
        self.pose_frame.len()
    }
}

/// Decoded, frame-capped texture (cloneable; pixels are shared via `Arc`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecodedTexture {
    pub width: u32,
    pub height: u32,
    pub frames: u32,
    pub frametime: u32,
    pub pixels: Arc<Vec<u8>>,
}

/// Decode one local WebP texture through `ojbs_render` and concatenate its uploaded frames.
fn decode_texture(path: &Path) -> Result<DecodedTexture, String> {
    let texture = ojbs_render::load_texture(path).map_err(|e| e.to_string())?;
    if texture.frames.is_empty() {
        return Err("texture has no frames".to_string());
    }
    let first = &texture.frames[0];
    let width = first.width;
    let height = first.height;
    if width == 0 || height == 0 {
        return Err("texture has a zero-sized frame".to_string());
    }
    let count = texture.frames.len();
    let frame_width = width as usize;
    let frame_height = height as usize;
    let frame_bytes = frame_width
        .checked_mul(frame_height)
        .and_then(|n| n.checked_mul(4))
        .ok_or_else(|| "frame byte size overflow".to_string())?;
    let _total_bytes = frame_bytes
        .checked_mul(count)
        .ok_or_else(|| "texture byte size overflow".to_string())?;
    let mut pixels = Vec::new();
    for (index, frame) in texture.frames.iter().take(count).enumerate() {
        if frame.width != width || frame.height != height {
            return Err(format!(
                "frame {index} is {}x{}, expected {width}x{height}",
                frame.width, frame.height
            ));
        }
        if frame.pixels.len() != frame_bytes {
            return Err(format!(
                "frame {index} has {} pixel bytes, expected {frame_bytes}",
                frame.pixels.len()
            ));
        }
        pixels.extend_from_slice(&frame.pixels);
    }
    let frametime = texture.frametime.clamp(1, MAX_FRAMETIME_TICKS);
    Ok(DecodedTexture {
        width,
        height,
        frames: count as u32,
        frametime,
        pixels: Arc::new(pixels),
    })
}

/// One parsed GeckoLib cosmetic: descriptor plus geometry and animations.
#[derive(Debug, Clone)]
pub struct LoadedModel {
    pub descriptor: GekDescriptor,
    pub model: GeoModel,
    pub anims: AnimFile,
    /// Resolved local texture asset path (fed through [`TextureCache`]).
    pub texture_path: PathBuf,
    /// Per-cube `vw` skin weights when the model ships a weight stream.
    pub skin: Option<SkinWeights>,
}

/// Resolve a `lunar:` reference from a `.gek.json`: the Lunar install first (when known),
/// then the descriptor's own directory by file name (works for self-contained packs and
/// tests without a full install tree).
fn resolve_model_asset(lunar_root: Option<&Path>, gek_path: &Path, resource: &str) -> Option<PathBuf> {
    if resource.trim().is_empty() {
        return None;
    }
    if let Some(root) = lunar_root {
        if let Some(path) = ojbs_core::cosmetics::resolve_local_asset(root, resource) {
            return Some(path);
        }
    }
    let name = resource.rsplit('/').next().filter(|n| !n.is_empty())?;
    let sibling = gek_path.parent()?.join(name);
    sibling.is_file().then_some(sibling)
}

/// Worker-thread cache of parsed GeckoLib assets with negative caching (no entry cap).
#[derive(Default)]
pub struct ModelCache {
    entries: HashMap<PathBuf, Option<Arc<LoadedModel>>>,
    /// Cloth solver state per cloak attachment, kept across scene builds.
    cloth: HashMap<ClothKey, ClothTrack>,
    /// Solver ticks simulated so far (test/diagnostic helper).
    cloth_ticks: u64,
}

impl ModelCache {
    /// Parse the `.gek.json` at `gek_path` (and its referenced geo/anim/texture) or return the
    /// cached result. Failures are cached and logged once.
    pub fn load(&mut self, gek_path: &Path, lunar_root: Option<&Path>) -> Option<Arc<LoadedModel>> {
        if let Some(entry) = self.entries.get(gek_path) {
            return entry.clone();
        }
        let loaded = load_gecko(gek_path, lunar_root);
        if loaded.is_none() {
            eprintln!(
                "[ojbs-agent] cosmetics: gecko model {} skipped (unreadable or invalid)",
                gek_path.display()
            );
        }
        let entry = loaded.map(Arc::new);
        self.entries.insert(gek_path.to_path_buf(), entry.clone());
        entry
    }

    /// Number of cached entries (models + failures). Test/diagnostic helper.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Solver ticks simulated across every scene build (test/diagnostic helper).
    pub fn cloth_ticks(&self) -> u64 {
        self.cloth_ticks
    }
}

/// One model's per-cube skin influences: four flattened weight/bone lanes each.
///
/// The weight stream is the `.bobj`-style `v` / `vw <bone> <weight>` record text, one `v`
/// block per cube in `.geo.json` order (the only stable vertex order a Bedrock cube list
/// has). Missing blocks leave that cube unskinned, and a bone name that does not resolve
/// loses its lane instead of indexing out of the palette.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SkinWeights {
    per_cube: Vec<Option<SkinInfluences>>,
}

impl SkinWeights {
    /// Parse `text` and resolve bone names against `bones` (model order is the index).
    pub fn from_text(text: &str, bones: &[gecko::GeoBone]) -> Option<Self> {
        let weights = skin::parse_weights(text).ok()?;
        let resolve = |name: &str| -> Option<i32> {
            bones
                .iter()
                .position(|bone| bone.name == name)
                .and_then(|index| i32::try_from(index).ok())
        };
        let per_cube = weights
            .into_iter()
            .map(|influences| {
                let flat = skin::flatten_influences(&skin::finalize_weights(influences), resolve);
                guard_influences(flat, bones.len())
            })
            .collect();
        Some(Self { per_cube })
    }

    /// Flattened influences for cube `index`, or `None` when it is unskinned.
    pub fn influences(&self, index: usize) -> Option<SkinInfluences> {
        self.per_cube.get(index).copied().flatten()
    }

    /// True when no cube carries a usable influence (an all-unresolved stream).
    pub fn is_empty(&self) -> bool {
        self.per_cube.iter().all(Option::is_none)
    }
}

/// Drop every lane that is not a real bone in `0..bone_count`.
///
/// [`skin::flatten_influences`] already writes `-1` for unresolved names; this is the second
/// guard for a weight stream that names an index past the palette, so nothing indexes out of
/// bounds at skin time. `None` when no lane survives.
fn guard_influences(mut influences: SkinInfluences, bone_count: usize) -> Option<SkinInfluences> {
    for lane in 0..skin::MAX_INFLUENCES {
        let bone = influences.bones[lane];
        if bone < 0 || usize::try_from(bone).map_or(true, |index| index >= bone_count) {
            influences.weights[lane] = 0.0;
            influences.bones[lane] = -1;
        }
    }
    (!influences.is_empty()).then_some(influences)
}

/// Read the optional `vw` weight stream for one GeckoLib model.
///
/// Sources, first hit wins:
/// 1. a `skin` / `skinWeights` / `skin_weights` / `weights` string in the `.gek.json`
///    (resolved like any other `lunar:` resource),
/// 2. `<model stem>.vw` or `<model stem>.skin` next to the `.geo.json`.
fn load_skin_weights(
    gek_path: &Path,
    lunar_root: Option<&Path>,
    model_path: &Path,
    model: &GeoModel,
) -> Option<SkinWeights> {
    let mut text = None;
    if let Ok(raw) = std::fs::read_to_string(gek_path) {
        if let Ok(value) = serde_json::from_str::<Value>(&raw) {
            for key in ["skin", "skinWeights", "skin_weights", "weights"] {
                if let Some(resource) = value.get(key).and_then(Value::as_str) {
                    if let Some(path) = resolve_model_asset(lunar_root, gek_path, resource) {
                        text = std::fs::read_to_string(path).ok();
                        break;
                    }
                }
            }
        }
    }
    if text.is_none() {
        let stem = model_path
            .file_name()
            .and_then(|name| name.to_str())
            .map(|name| name.split(".geo.").next().unwrap_or(name))
            .unwrap_or_default();
        for extension in ["vw", "skin"] {
            let sibling = model_path.with_file_name(format!("{stem}.{extension}"));
            if sibling.is_file() {
                text = std::fs::read_to_string(&sibling).ok();
                break;
            }
        }
    }
    SkinWeights::from_text(&text?, &model.bones)
}

fn load_gecko(gek_path: &Path, lunar_root: Option<&Path>) -> Option<LoadedModel> {
    let descriptor = gecko::load_gek(gek_path).ok()?;
    let model_path = resolve_model_asset(lunar_root, gek_path, &descriptor.model)?;
    let texture_path = resolve_model_asset(lunar_root, gek_path, &descriptor.texture)?;
    let anim_path = resolve_model_asset(lunar_root, gek_path, &descriptor.animation)?;
    let model = gecko::load_geo(&model_path).ok()?;
    let anims = gecko::load_anim(&anim_path).ok()?;
    let skin = load_skin_weights(gek_path, lunar_root, &model_path, &model);
    Some(LoadedModel {
        descriptor,
        model,
        anims,
        texture_path,
        skin,
    })
}

// ---------------------------------------------------------------------------
// Cloth cloaks
// ---------------------------------------------------------------------------

/// Anchor height (blocks above the feet) of the simulated cloak grid.
pub const CLOTH_ANCHOR_Y: f32 = 1.12;
/// Solver ticks one scene build may spend across every cloth attachment. Each tick is the
/// solver's fixed 10 ms step, so a build costs at most this many grid solves.
pub const CLOTH_TICK_BUDGET_PER_SCENE: u32 = 256;
/// Solver ticks one attachment may spend per scene build (160 ms of simulation).
pub const CLOTH_TICKS_PER_ATTACHMENT: u32 = 16;
/// The solver's fixed step, re-exported for tests.
pub const CLOTH_STEP_MS: f64 = cloth::CLOTH_STEP_MS;

/// Identity of one simulated cloak: the wearer and the equipped cosmetic.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct ClothKey {
    uuid: String,
    cosmetic_id: i64,
}

/// Persistent solver state for one cloak attachment.
#[derive(Debug, Clone, PartialEq)]
struct ClothTrack {
    cloth: Cloth,
    last_ms: i64,
}

impl Default for ClothTrack {
    fn default() -> Self {
        Self {
            cloth: Cloth::new(),
            last_ms: 0,
        }
    }
}

/// Player motion fed to the cloth solver.
///
/// The appearance snapshot carries no entity kinematics, so scene builds use the rest value
/// ([`ClothMotion::default`]): gravity and the wind cycle still move the cloak, velocity
/// impulses stay zero. A caller with live motion (tests, a future per-frame hook) fills it.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct ClothMotion {
    /// Position delta since the previous frame, in blocks.
    pub delta: [f32; 3],
    /// Body yaw in degrees.
    pub yaw: f32,
    pub crouch: bool,
}

/// Which cloth atlas `width`x`height` is, if any: `Some(true)` for the 22x17 HD grid,
/// `Some(false)` for the 64x64 legacy one, `None` for an ordinary image.
///
/// Every Lunar cloak ships as the HD atlas (88x68, 176x136, 704x544, ...), so this is what
/// separates "a cloak" from "any other back item".
pub fn cloth_atlas(width: u32, height: u32) -> Option<bool> {
    if width == 0 || height == 0 {
        return None;
    }
    if width == 64 && height == 64 {
        return Some(false);
    }
    if width % 22 == 0 && height % 17 == 0 && width / 22 == height / 17 {
        Some(true)
    } else {
        None
    }
}

/// Step one track to `now_ms` in fixed 10 ms solver ticks, spending from `budget`.
///
/// At most one 50 ms frame is fed per call, so a long pause cannot become an unbounded
/// catch-up; the clock always moves to `now_ms` afterwards and unsimulated backlog is
/// dropped, exactly like the solver's own accumulator guard.
fn advance_cloth(track: &mut ClothTrack, now_ms: i64, budget: &mut u32) -> u32 {
    if now_ms <= track.last_ms {
        return 0;
    }
    let mut clock = track.last_ms;
    let mut ticks = 0u32;
    // One 50 ms chunk costs at most five 10 ms ticks; stop before a chunk the remaining
    // budget cannot cover so the total stays inside the budget.
    let max_chunk_cost = (cloth::CLOTH_MAX_FRAME_MS / cloth::CLOTH_STEP_MS) as u32;
    while clock < now_ms && *budget >= max_chunk_cost {
        clock = (clock + cloth::CLOTH_MAX_FRAME_MS as i64).min(now_ms);
        let spent = track.cloth.advance(clock, clock as f64);
        ticks = ticks.saturating_add(spent);
        *budget = budget.saturating_sub(spent);
    }
    track.last_ms = now_ms;
    track.cloth.interpolate(now_ms as f64);
    ticks
}

/// Simulate one cloak and return its quads as a drawable model, or `None` when the solver
/// has nothing to push (the caller then keeps the static flat quad).
fn cloth_model(
    models: &mut ModelCache,
    key: ClothKey,
    slot: u32,
    texture_slot: u32,
    hd: bool,
    now_ms: i64,
    budget: &mut u32,
    motion: ClothMotion,
) -> Option<SceneModel> {
    let mut allowance = (*budget).min(CLOTH_TICKS_PER_ATTACHMENT);
    let (quads, ticks, simulated) = {
        let track = models.cloth.entry(key).or_default();
        track
            .cloth
            .push_state(motion.delta, motion.yaw, motion.crouch, now_ms);
        let ticks = advance_cloth(track, now_ms, &mut allowance);
        let quads: Vec<SceneQuad> = track
            .cloth
            .quads(hd)
            .into_iter()
            .map(|quad| SceneQuad {
                corners: quad.corners,
                uv: quad.uvs,
            })
            .collect();
        // A track that never stepped (no time passed yet, or no budget left) is the
        // rest grid, not a simulation: keep the static flat quad for it.
        let simulated = track.cloth.tick_count() > 0;
        (quads, ticks, simulated)
    };
    *budget = budget.saturating_sub(ticks);
    models.cloth_ticks = models.cloth_ticks.saturating_add(u64::from(ticks));
    if quads.is_empty() || !simulated {
        return None;
    }
    Some(SceneModel {
        slot,
        texture_slot,
        anchor_y: CLOTH_ANCHOR_Y,
        quads,
    })
}

/// True when a GeckoLib descriptor describes a cloak (the cloth path is worth trying).
///
/// Checks the descriptor's own type/bone/model hints and the model's bone names; the
/// caller still requires a cloth-atlas texture, so a false positive only costs the
/// simulation attempt and falls back to the posed model.
fn descriptor_is_cloth(descriptor: &GekDescriptor, model: &GeoModel) -> bool {
    let kind = descriptor.kind.trim().to_ascii_lowercase();
    if matches!(kind.as_str(), "cloak" | "cape" | "cloth") {
        return true;
    }
    let bone = descriptor.attached_bone.trim().to_ascii_uppercase();
    if bone.contains("CLOAK") || bone.contains("CAPE") {
        return true;
    }
    let path = descriptor.model.to_ascii_lowercase();
    if path.contains("cloth") || path.contains("cape") {
        return true;
    }
    model.bones.iter().any(|bone| {
        let name = bone.name.to_ascii_lowercase();
        name.contains("cloth") || name.contains("cape") || name.contains("cloak")
    })
}

/// Wall clock for the cloth solver, derived from the scene's monotonic time.
fn scene_clock_ms(time_seconds: f32) -> i64 {
    if !time_seconds.is_finite() {
        return 0;
    }
    (f64::from(time_seconds.max(0.0)) * 1000.0) as i64
}

/// Per-body-part Y nudge for a descriptor's `attached_bone`, in blocks.
///
/// The posed model is already in player model space: Bedrock cube origins are absolute
/// (head cubes sit around y=24 units, wings around the shoulder, arm wear around y=14), and
/// [`gecko::evaluate_pose`] transforms them through the model's own bone pivots. Lunar's
/// per-part offsets from `research/20` §2.4 (`HEAD 0.0`, `BODY 0.6`, `LEGS -0.2`,
/// `ARMS 0.4`, in model units) are small alignment nudges on top of that, so they are the
/// only anchor added here. Adding the vanilla bone pivot again would lift every model a
/// body part off the player (a hat would float a head above the head).
fn anchor_y(descriptor: &GekDescriptor) -> f32 {
    let attached = descriptor.attached_bone.trim().to_ascii_uppercase();
    let part_offset = match attached.as_str() {
        "HEAD" => 0.0f32,
        "SHOULDER" | "CHEST" | "BODY" => 0.6,
        "LEFT_ARM" | "RIGHT_ARM" | "ARMS" => 0.4,
        "LEFT_LEG" | "RIGHT_LEG" | "LEGS" => -0.2,
        _ => 0.0,
    };
    part_offset / gecko::UNITS_PER_BLOCK
}

/// Largest accepted distance of a posed model corner from its anchor, in blocks. A player
/// cosmetic is at most a few blocks; anything bigger is a broken pose (bad bone pivot, runaway
/// animation value) and would rasterize as a screen-filling polygon.
pub const MAX_MODEL_EXTENT_BLOCKS: f32 = 8.0;

/// Entity pose inputs for GeckoLib model attachments: the head pose and skin variant that the
/// live player render context carries but the appearance snapshot does not.
///
/// [`EntityPoseFrame`] carries one of these per rendered player into
/// [`build_scene_with_poses`], which poses each GeckoLib variant with it; an entity with no
/// recorded pose uses [`ModelPoseInputs::default`] (head facing forward, classic skin).
/// The agent-side entity hook fills these from the player being rendered (see
/// [`read_entity_pose`] for the JNI field map):
///
/// - [`head_yaw`](Self::head_yaw): vanilla `netHeadYaw` in degrees
///   (`rotationYawHead - renderYawOffset`, wrapped to `-180..180`), the `headYaw`
///   argument of `RenderPlayer.renderEquippedItems` / Lunar's `lunar$renderHat` breakpoint.
/// - [`head_pitch`](Self::head_pitch): vanilla `headPitch` in degrees (positive looks down),
///   the matching `headPitch` argument.
/// - [`slim`](Self::slim): `ModelPlayer.smallArms` (Lunar's `bridge$isSlim()`), surfaced to
///   Molang as `query.is_slim_model`.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct ModelPoseInputs {
    /// Head yaw relative to the body, in degrees. Positive turns the face toward -X.
    pub head_yaw: f32,
    /// Head pitch in degrees. Positive looks down.
    pub head_pitch: f32,
    /// Slim (Alex) skin variant: 3-wide arms instead of 4-wide.
    pub slim: bool,
}

/// Largest accepted head pitch magnitude, in degrees: the neck stops at the shoulders.
pub const MAX_HEAD_PITCH: f32 = 90.0;

/// Wrap an angle in degrees into `-180..180` (vanilla `MathHelper.wrapAngleTo180_float`).
///
/// Non-finite input is `0`: a NaN read from a half-initialised entity must never reach a
/// matrix.
pub fn wrap_degrees(degrees: f32) -> f32 {
    if !degrees.is_finite() {
        return 0.0;
    }
    (degrees + 180.0).rem_euclid(360.0) - 180.0
}

/// Vanilla `netHeadYaw`: the head's yaw relative to the body, wrapped.
pub fn net_head_yaw(rotation_yaw_head: f32, render_yaw_offset: f32) -> f32 {
    wrap_degrees(rotation_yaw_head - render_yaw_offset)
}

impl ModelPoseInputs {
    /// Clamp/wrap every field into the range [`part_rig`] can consume: finite yaw in
    /// `-180..180`, finite pitch in `-90..90`, slim untouched.
    pub fn sanitized(self) -> Self {
        let head_pitch = if self.head_pitch.is_finite() {
            self.head_pitch.clamp(-MAX_HEAD_PITCH, MAX_HEAD_PITCH)
        } else {
            0.0
        };
        Self {
            head_yaw: wrap_degrees(self.head_yaw),
            head_pitch,
            slim: self.slim,
        }
    }

    /// Build inputs from the values the live render context carries: the entity's head yaw
    /// relative to the body and head pitch already interpolated for this frame, plus the
    /// slim-skin flag. Anything non-finite falls back to the rest pose.
    pub fn from_entity(head_yaw: f32, head_pitch: f32, slim: bool) -> Self {
        Self {
            head_yaw,
            head_pitch,
            slim,
        }
        .sanitized()
    }
}

/// Hard ceiling on distinct entity poses kept for one frame.
///
/// One entry per rendered entity, keyed by UUID. Past the ceiling a new entity keeps the
/// rest pose ([`ModelPoseInputs::default`]) instead of growing the map: a pose is a nicety,
/// never a reason to allocate without bound.
pub const MAX_ENTITY_POSES: usize = 256;

/// Bounded per-frame map of entity UUID -> live [`ModelPoseInputs`].
///
/// The entity hook records each rendered player once per frame; `build_scene_with_poses`
/// reads it per attachment candidate. A frame roll clears the map, so entries never outlive
/// the frame they were sampled in, and every lookup is fail-soft: an unknown UUID, a poisoned
/// value or an entry past the ceiling is the rest pose.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct EntityPoseFrame {
    frame: u64,
    entries: HashMap<String, ModelPoseInputs>,
}

impl EntityPoseFrame {
    /// Start frame `frame`, clearing the previous one's entries when it moved.
    pub fn begin_frame(&mut self, frame: u64) {
        if frame != self.frame {
            self.frame = frame;
            self.entries.clear();
        }
    }

    /// Current frame number (`0` before the first [`begin_frame`](Self::begin_frame)).
    pub fn frame(&self) -> u64 {
        self.frame
    }

    /// Record one entity's pose for the current frame. Sanitizes the inputs, replaces an
    /// existing entry, and returns `false` when a new entry would pass [`MAX_ENTITY_POSES`].
    pub fn record(&mut self, uuid: &str, inputs: ModelPoseInputs) -> bool {
        let key = pose_key(uuid);
        if key.is_empty() {
            return false;
        }
        if !self.entries.contains_key(&key) && self.entries.len() >= MAX_ENTITY_POSES {
            return false;
        }
        self.entries.insert(key, inputs.sanitized());
        true
    }

    /// One entity's pose, or the rest pose when nothing was recorded for it.
    pub fn inputs_for(&self, uuid: &str) -> ModelPoseInputs {
        self.entries
            .get(&pose_key(uuid))
            .copied()
            .unwrap_or_default()
            .sanitized()
    }

    /// Number of recorded poses (test/diagnostic helper).
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

/// Canonical key for one entity: the normalized UUID when it parses, else the trimmed
/// lowercase text. Empty text is never recorded.
fn pose_key(uuid: &str) -> String {
    match ojbs_core::cosmetics::normalize_uuid(uuid) {
        Some(normalized) => normalized,
        None => uuid.trim().to_ascii_lowercase(),
    }
}

/// Clear a pending JNI exception (a missing field is a miss, not an error).
fn clear_exception(jni: &JniEnvRef<'_>) {
    if jni.exception_check() {
        jni.exception_clear();
    }
}

/// Read one `float` instance field, clearing the exception a missing field throws.
unsafe fn float_field(
    jni: &JniEnvRef<'_>,
    cls: jni::jclass,
    obj: jni::jobject,
    name: &CStr,
) -> Option<f32> {
    let fid = unsafe { jni.get_field_id_cstr(cls, name, c"F") }?;
    let value = unsafe { jni.get_float_field(obj, fid) };
    if jni.exception_check() {
        clear_exception(jni);
        return None;
    }
    value.is_finite().then_some(value)
}

/// One `boolean` instance field.
unsafe fn boolean_field(
    jni: &JniEnvRef<'_>,
    cls: jni::jclass,
    obj: jni::jobject,
    name: &CStr,
) -> Option<bool> {
    let fid = unsafe { jni.get_field_id_cstr(cls, name, c"Z") }?;
    let value = unsafe { jni.get_boolean_field(obj, fid) };
    if jni.exception_check() {
        clear_exception(jni);
        return None;
    }
    Some(value)
}

/// Resolve `name` through the defining loader of `context`, falling back to the JNI
/// `FindClass` context. Game classes are not in the system loader, so the loader path is
/// the one that works from a hook callback; `None` on any miss.
unsafe fn load_class(jni: &JniEnvRef<'_>, context: jni::jobject, name: &str) -> Option<jni::jclass> {
    let c_name = std::ffi::CString::new(name).ok()?;
    if let Some(found) = jni.find_class_cstr(&c_name) {
        return Some(found);
    }
    clear_exception(jni);
    let context_cls = unsafe { jni.get_object_class(context) };
    if context_cls.is_null() {
        clear_exception(jni);
        return None;
    }
    let class_class = unsafe { jni.get_object_class(context_cls) };
    let mut found = None;
    if !class_class.is_null() {
        if let Some(get_loader) =
            unsafe { jni.get_method_id_cstr(class_class, c"getClassLoader", c"()Ljava/lang/ClassLoader;") }
        {
            let loader = unsafe { jni.call_object_method(context_cls, get_loader, &[]) };
            if jni.exception_check() {
                clear_exception(jni);
            } else if !loader.is_null() {
                let loader_cls = unsafe { jni.get_object_class(loader) };
                if !loader_cls.is_null() {
                    if let Some(load) = unsafe {
                        jni.get_method_id_cstr(
                            loader_cls,
                            c"loadClass",
                            c"(Ljava/lang/String;)Ljava/lang/Class;",
                        )
                    } {
                        let j_name = jni.new_string(name);
                        if let Some(j_name) = j_name {
                            let loaded = unsafe {
                                jni.call_object_method(
                                    loader,
                                    load,
                                    &[jni::jvalue { l: j_name as jni::jobject }],
                                )
                            };
                            unsafe { jni.delete_local_ref(j_name as jni::jobject) };
                            if jni.exception_check() {
                                clear_exception(jni);
                            } else if !loaded.is_null() {
                                found = Some(loaded as jni::jclass);
                            }
                        }
                    }
                    unsafe { jni.delete_local_ref(loader_cls) };
                }
                unsafe { jni.delete_local_ref(loader) };
            }
        }
        unsafe { jni.delete_local_ref(class_class) };
    }
    unsafe { jni.delete_local_ref(context_cls) };
    found
}

/// Interpolate two optional samples; a single side is that side, neither is `0`.
fn interpolate(previous: Option<f32>, current: Option<f32>, partial_ticks: f32) -> Option<f32> {
    match (previous, current) {
        (Some(previous), Some(current)) => {
            let t = if partial_ticks.is_finite() {
                partial_ticks.clamp(0.0, 1.0)
            } else {
                1.0
            };
            Some(previous + (current - previous) * t)
        }
        (Some(value), None) | (None, Some(value)) => Some(value),
        (None, None) => None,
    }
}

/// `ModelPlayer.smallArms` for the player entity `entity`, via the RenderManager's renderer.
///
/// 1.8.9 chain: `ave.A()` (Minecraft singleton) -> `ave.aa` (`Lbiu;` RenderManager) ->
/// `biu.a(Lpk;)Lbiv;` (getEntityRenderObject) -> `bln.a` (`Z`, RenderPlayer's slim field) or
/// `bln.g()Lbbr;` (getMainModel) -> `bbr.y` (`Z`, ModelPlayer.smallArms).
unsafe fn slim_flag(jni: &JniEnvRef<'_>, entity: jni::jobject) -> Option<bool> {
    let mc_cls = unsafe { load_class(jni, entity, "ave") }?;
    let get_mc = unsafe { jni.get_static_method_id_cstr(mc_cls, c"A", c"()Lave;") };
    let Some(get_mc) = get_mc else {
        clear_exception(jni);
        unsafe { jni.delete_local_ref(mc_cls) };
        return None;
    };
    let minecraft = unsafe { jni.call_static_object_method(mc_cls, get_mc, &[]) };
    if jni.exception_check() || minecraft.is_null() {
        clear_exception(jni);
        unsafe { jni.delete_local_ref(mc_cls) };
        return None;
    }
    let mut result = None;
    let rm_fid = unsafe { jni.get_field_id_cstr(mc_cls, c"aa", c"Lbiu;") };
    if let Some(rm_fid) = rm_fid {
        let manager = unsafe { jni.get_object_field(minecraft, rm_fid) };
        if !jni.exception_check() && !manager.is_null() {
            let manager_cls = unsafe { jni.get_object_class(manager) };
            if !manager_cls.is_null() {
                let get_render =
                    unsafe { jni.get_method_id_cstr(manager_cls, c"a", c"(Lpk;)Lbiv;") };
                if let Some(get_render) = get_render {
                    let renderer = unsafe {
                        jni.call_object_method(
                            manager,
                            get_render,
                            &[jni::jvalue { l: entity }],
                        )
                    };
                    if !jni.exception_check() && !renderer.is_null() {
                        let renderer_cls = unsafe { jni.get_object_class(renderer) };
                        if !renderer_cls.is_null() {
                            result = unsafe { boolean_field(jni, renderer_cls, renderer, c"a") };
                            if result.is_none() {
                                if let Some(get_model) =
                                    unsafe { jni.get_method_id_cstr(renderer_cls, c"g", c"()Lbbr;") }
                                {
                                    let model =
                                        unsafe { jni.call_object_method(renderer, get_model, &[]) };
                                    if !jni.exception_check() && !model.is_null() {
                                        let model_cls = unsafe { jni.get_object_class(model) };
                                        if !model_cls.is_null() {
                                            result = unsafe {
                                                boolean_field(jni, model_cls, model, c"y")
                                            };
                                            unsafe { jni.delete_local_ref(model_cls) };
                                        }
                                        unsafe { jni.delete_local_ref(model) };
                                    } else {
                                        clear_exception(jni);
                                    }
                                } else {
                                    clear_exception(jni);
                                }
                            }
                            unsafe { jni.delete_local_ref(renderer_cls) };
                        }
                        unsafe { jni.delete_local_ref(renderer) };
                    } else {
                        clear_exception(jni);
                    }
                } else {
                    clear_exception(jni);
                }
                unsafe { jni.delete_local_ref(manager_cls) };
            }
            unsafe { jni.delete_local_ref(manager) };
        } else {
            clear_exception(jni);
        }
    } else {
        clear_exception(jni);
    }
    unsafe {
        jni.delete_local_ref(minecraft);
        jni.delete_local_ref(mc_cls);
    }
    result
}

/// Read one rendered entity's pose from live 1.8.9 state, fail-soft to the rest pose.
///
/// 1.8.9 field map (`research/mcp/1.8.9/joined.srg`, checked against
/// `mcp_stable-22-1.8.9/fields.csv`):
///
/// | read | field | MCP name |
/// |---|---|---|
/// | `z` / `B` | `F` | `rotationPitch` / `prevRotationPitch` |
/// | `aI` / `aJ` | `F` | `renderYawOffset` / `prevRenderYawOffset` |
/// | `aK` / `aL` | `F` | `rotationYawHead` / `prevRotationYawHead` |
/// | `bbr.y` | `Z` | `ModelPlayer.smallArms` (slim) |
///
/// The yaw/pitch pair is interpolated by `partial_ticks` exactly like vanilla
/// `RenderPlayer`, and the final `netHeadYaw` is wrapped to `-180..180`. Any missing field
/// (Lunar build without it, non-player entity, no JNI context) yields the default for that
/// component; this never throws.
pub unsafe fn read_entity_pose(
    jni: &JniEnvRef<'_>,
    entity: jni::jobject,
    partial_ticks: f32,
) -> ModelPoseInputs {
    if entity.is_null() {
        return ModelPoseInputs::default();
    }
    let cls = unsafe { jni.get_object_class(entity) };
    if cls.is_null() {
        clear_exception(jni);
        return ModelPoseInputs::default();
    }
    let pitch = interpolate(
        unsafe { float_field(jni, cls, entity, c"B") },
        unsafe { float_field(jni, cls, entity, c"z") },
        partial_ticks,
    );
    let head_yaw = interpolate(
        unsafe { float_field(jni, cls, entity, c"aL") },
        unsafe { float_field(jni, cls, entity, c"aK") },
        partial_ticks,
    );
    let body_yaw = interpolate(
        unsafe { float_field(jni, cls, entity, c"aJ") },
        unsafe { float_field(jni, cls, entity, c"aI") },
        partial_ticks,
    );
    let slim = unsafe { slim_flag(jni, entity) }.unwrap_or(false);
    unsafe { jni.delete_local_ref(cls) };
    ModelPoseInputs::from_entity(
        net_head_yaw(head_yaw.unwrap_or(0.0), body_yaw.unwrap_or(0.0)),
        pitch.unwrap_or(0.0),
        slim,
    )
}

/// Lunar's verified per-part X scale for arm wear (`research/20` §2.4).
pub const ARM_X_SCALE: f32 = 0.998;
/// Fixed per-part Y scale (`research/20` §2.4).
pub const PART_Y_SCALE: f32 = 1.035;
/// Bedrock slim arm width over classic: a slim arm is 3 model units wide, not 4.
pub const SLIM_ARM_X_SCALE: f32 = 0.75;

/// Bedrock player-model joint of one part, in model units.
///
/// Vanilla `ModelBiped` rotation points are expressed in a space whose origin is the neck and
/// whose +Y points down (`RendererLivingEntity` draws the model under `scale(-1,-1,1)`);
/// Bedrock geometry is +Y up with the feet at 0. The joint is the vanilla pivot reflected
/// about the neck line, `y = 24 - y_vanilla` (`research/38` §6, `research/62` §7.3), with
/// x/z unchanged: head/body `(0,24,0)`, arms `(±5,22,0)`, legs `(±1.9,12,0)`.
fn bedrock_joint(part: BodyPart) -> [f32; 3] {
    let pivot = part.default_pivot();
    [pivot[0], 24.0 - pivot[1], pivot[2]]
}

/// The entity-driven part rig: every part pivoted on its Bedrock joint, the head carrying the
/// entity's yaw/pitch and headwear riding the head.
///
/// The hierarchy is flat except headwear, because in Bedrock model space every limb rotates
/// about its own joint; the vanilla model shares one origin and has no parent chain. Head
/// rotations use vanilla `ModelBiped` values directly (`rotateAngleY = netHeadYaw`,
/// `rotateAngleX = headPitch`): Bedrock space is the vanilla space reflected in Y, so yaw keeps
/// its sign and pitch flips (`Rx(φ)` reflected is `Rx(-φ)`).
fn part_rig(inputs: &ModelPoseInputs) -> PartRig {
    let mut rig = PartRig::new();
    for part in ALL_PARTS {
        rig.part_mut(part).set_pivot(bedrock_joint(part));
    }
    rig.head.parent = None;
    rig.right_arm.parent = None;
    rig.left_arm.parent = None;
    rig.headwear.parent = Some(BodyPart::Head);
    // Headwear has no joint of its own: its world matrix is the head's.
    rig.headwear.set_pivot([0.0, 0.0, 0.0]);
    rig.head
        .set_rotate_angle_y(inputs.head_yaw.to_radians())
        .set_rotate_angle_x(-inputs.head_pitch.to_radians());
    rig
}

/// Which body part a posed cube belongs to: its bone name first, then the descriptor's
/// `attached_bone` (Lunar's `AttachedBone.byName` fallback for unnamed cosmetic bones).
fn part_for_bone(bone_name: &str, attached_bone: &str) -> Option<BodyPart> {
    BodyPart::from_bone_name(bone_name).or_else(|| BodyPart::from_attached_bone(attached_bone))
}

/// A posed corner is usable only when every component is finite and inside the extent cap.
fn corner_is_sane(corner: &[f32; 3]) -> bool {
    corner
        .iter()
        .all(|v| v.is_finite() && v.abs() <= MAX_MODEL_EXTENT_BLOCKS)
}

// ---------------------------------------------------------------------------
// Animation state machine, easing and skinning
// ---------------------------------------------------------------------------

/// One animation sampled for a pose, with its own local time and blend weight.
#[derive(Debug, Clone, PartialEq)]
struct PoseLayer {
    anim: String,
    time: f32,
    weight: f32,
}

/// The state machine's pose for one frame: one layer normally, two during a transition.
#[derive(Debug, Clone, PartialEq)]
struct AnimationPlan {
    layers: Vec<PoseLayer>,
    /// Easing of the animation being blended in.
    easing: EasingType,
    /// Eased transition progress (`1` outside a transition).
    transition: f32,
}

/// Sample a descriptor's state machine into a pose plan.
///
/// Returns `None` when the asset defines no state machine (the caller keeps the plain
/// [`GekDescriptor::animation_at`] path) or when the selection names no loaded animation.
/// The state machine's packed [`Timeline`] supplies the transition waits: inside one, the
/// outgoing animation keeps playing while the incoming one starts, blended by the
/// incoming state's [`EasingType`].
fn animation_plan(
    descriptor: &GekDescriptor,
    anims: &AnimFile,
    inputs: SelectionInputs,
    time: f32,
    ctx: &mut MolangContext,
) -> Option<AnimationPlan> {
    if descriptor.state_machine == StateMachine::None {
        return None;
    }
    let selection = descriptor.selection(inputs, ctx);
    let specs: Vec<(String, EasingType, Vec<f32>)> = selection
        .animations
        .iter()
        .map(|selected| {
            let args = selected
                .transition_args
                .iter()
                .map(|value| value.as_f64().unwrap_or(0.0) as f32)
                .collect();
            (
                selected.anim.clone(),
                EasingType::parse(&selected.transition_easing),
                args,
            )
        })
        .collect();
    let primary = specs.first()?.clone();
    let transition_ticks = selection
        .primary()
        .map(|selected| selected.transition_ticks)
        .unwrap_or(0);
    let entries: Vec<(String, AnimLoop, f32)> = specs
        .iter()
        .filter_map(|(name, _, _)| {
            anims
                .animations
                .get(name)
                .map(|anim| (name.clone(), anim.looped, anim.animation_length.max(0.0)))
        })
        .collect();
    if entries.is_empty() {
        return None;
    }
    let timeline = Timeline::build(&entries, transition_ticks);
    let index = timeline.segment_index_for(time)?;
    let segment = timeline.segments.get(index)?;
    if !segment.is_wait {
        let anim = segment.anim.clone()?;
        return Some(AnimationPlan {
            layers: vec![PoseLayer {
                anim,
                time: local_time(segment, anims, time),
                weight: 1.0,
            }],
            easing: primary.1,
            transition: 1.0,
        });
    }
    // Transition wait: crossfade the outgoing play into the incoming one.
    let progress = if segment.duration() > 0.0 {
        ((time - segment.start) / segment.duration()).clamp(0.0, 1.0)
    } else {
        1.0
    };
    let incoming = timeline.segments[index + 1..]
        .iter()
        .find(|segment| !segment.is_wait);
    let (easing, args) = incoming
        .and_then(|segment| segment.anim.as_deref())
        .and_then(|name| specs.iter().find(|(spec, _, _)| spec == name))
        .map(|(_, easing, args)| (*easing, args.as_slice()))
        .unwrap_or((primary.1, primary.2.as_slice()));
    let eased = easing.ease(progress, args);
    let mut layers = Vec::new();
    if let Some(outgoing) = timeline.segments[..index]
        .iter()
        .rev()
        .find(|segment| !segment.is_wait)
    {
        if let Some(name) = &outgoing.anim {
            layers.push(PoseLayer {
                anim: name.clone(),
                time: local_time(outgoing, anims, time),
                weight: 1.0 - eased,
            });
        }
    }
    if let Some(incoming) = incoming {
        if let Some(name) = &incoming.anim {
            layers.push(PoseLayer {
                anim: name.clone(),
                time: local_time(incoming, anims, time),
                weight: if layers.is_empty() { 1.0 } else { eased },
            });
        }
    }
    if layers.is_empty() {
        return None;
    }
    Some(AnimationPlan {
        layers,
        easing,
        transition: eased,
    })
}

/// Local time of a timeline segment at `time`, honouring the animation's loop mode.
fn local_time(segment: &TimelineSegment, anims: &AnimFile, time: f32) -> f32 {
    let raw = (time - segment.start).max(0.0);
    let Some(name) = &segment.anim else {
        return 0.0;
    };
    match anims.animations.get(name) {
        Some(anim) if anim.looped == AnimLoop::Loop && anim.animation_length > 0.0 => {
            raw.rem_euclid(anim.animation_length)
        }
        Some(anim) => raw.min(anim.animation_length.max(0.0)),
        None => raw,
    }
}

/// Pose every layer and blend the resulting quads by weight.
///
/// The layers share the model's cube/quad topology, so the blend is index-aligned: the
/// first layer is the base and every following one is mixed in by its share of the total
/// weight (`acc = acc * (1 - t) + next * t`).
fn pose_layers(
    loaded: &LoadedModel,
    layers: &[PoseLayer],
    ctx: &mut MolangContext,
) -> Option<gecko::PosedModel> {
    let mut out: Option<gecko::PosedModel> = None;
    let mut total = 0.0f32;
    for layer in layers {
        let weight = if layer.weight.is_finite() {
            layer.weight.max(0.0)
        } else {
            0.0
        };
        if weight <= 0.0 {
            continue;
        }
        let time = if layer.time.is_finite() {
            layer.time.max(0.0)
        } else {
            0.0
        };
        let posed = match loaded.anims.animations.get(&layer.anim) {
            Some(anim) => gecko::evaluate_pose(&loaded.model, Some(anim), time, ctx).ok()?,
            // A descriptor naming an animation the file does not have still draws the
            // rest pose, like the old single-animation path did.
            None if layers.len() == 1 => {
                gecko::evaluate_pose(&loaded.model, None, time, ctx).ok()?
            }
            None => continue,
        };
        total += weight;
        match &mut out {
            None => out = Some(posed),
            Some(acc) => blend_posed(acc, &posed, weight / total),
        }
    }
    out
}

/// `acc = acc * (1 - t) + next * t` over every quad corner.
fn blend_posed(acc: &mut gecko::PosedModel, next: &gecko::PosedModel, t: f32) {
    let t = if t.is_finite() { t.clamp(0.0, 1.0) } else { 0.0 };
    for (dst_cube, src_cube) in acc.cubes.iter_mut().zip(&next.cubes) {
        for (dst_quad, src_quad) in dst_cube.quads.iter_mut().zip(&src_cube.quads) {
            for corner in 0..4 {
                for axis in 0..3 {
                    dst_quad.corners[corner][axis] = dst_quad.corners[corner][axis] * (1.0 - t)
                        + src_quad.corners[corner][axis] * t;
                }
            }
        }
    }
}

type Mat4 = [[f32; 4]; 4];

const IDENTITY_MAT: Mat4 = [
    [1.0, 0.0, 0.0, 0.0],
    [0.0, 1.0, 0.0, 0.0],
    [0.0, 0.0, 1.0, 0.0],
    [0.0, 0.0, 0.0, 1.0],
];

fn mat_mul(a: &Mat4, b: &Mat4) -> Mat4 {
    let mut out = [[0.0f32; 4]; 4];
    for (row, out_row) in out.iter_mut().enumerate() {
        for (col, cell) in out_row.iter_mut().enumerate() {
            *cell = (0..4).map(|k| a[row][k] * b[k][col]).sum();
        }
    }
    out
}

fn mat_translate(p: [f32; 3]) -> Mat4 {
    let mut m = IDENTITY_MAT;
    m[0][3] = p[0];
    m[1][3] = p[1];
    m[2][3] = p[2];
    m
}

fn mat_scale(s: [f32; 3]) -> Mat4 {
    let mut m = IDENTITY_MAT;
    m[0][0] = s[0];
    m[1][1] = s[1];
    m[2][2] = s[2];
    m
}

/// `Rz * Ry * Rx` in radians, the same order as gecko's private helper.
fn mat_rotate_z_y_x(radians: [f32; 3]) -> Mat4 {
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
    mat_mul(&mat_mul(&rz, &ry), &rx)
}

/// Inverse of an affine 4x4 (rotation/scale block plus translation); `None` when singular.
fn mat_inverse(m: &Mat4) -> Option<Mat4> {
    let a = m[0][0];
    let b = m[0][1];
    let c = m[0][2];
    let d = m[1][0];
    let e = m[1][1];
    let f = m[1][2];
    let g = m[2][0];
    let h = m[2][1];
    let i = m[2][2];
    let det = a * (e * i - f * h) - b * (d * i - f * g) + c * (d * h - e * g);
    if !det.is_finite() || det.abs() <= f32::MIN_POSITIVE {
        return None;
    }
    let inv = 1.0 / det;
    let r = [
        [(e * i - f * h) * inv, (c * h - b * i) * inv, (b * f - c * e) * inv],
        [(f * g - d * i) * inv, (a * i - c * g) * inv, (c * d - a * f) * inv],
        [(d * h - e * g) * inv, (b * g - a * h) * inv, (a * e - b * d) * inv],
    ];
    let t = [m[0][3], m[1][3], m[2][3]];
    let ti = [
        -(r[0][0] * t[0] + r[0][1] * t[1] + r[0][2] * t[2]),
        -(r[1][0] * t[0] + r[1][1] * t[1] + r[1][2] * t[2]),
        -(r[2][0] * t[0] + r[2][1] * t[1] + r[2][2] * t[2]),
    ];
    Some([
        [r[0][0], r[0][1], r[0][2], ti[0]],
        [r[1][0], r[1][1], r[1][2], ti[1]],
        [r[2][0], r[2][1], r[2][2], ti[2]],
        [0.0, 0.0, 0.0, 1.0],
    ])
}

/// Which animation channel of a bone to sample.
#[derive(Clone, Copy)]
enum Channel {
    Scale,
    Rotation,
    Position,
}

impl Channel {
    fn stack(self, channels: &BoneChannels) -> Option<&[KeyframeAxis; 3]> {
        match self {
            Self::Scale => channels.scale.as_ref(),
            Self::Rotation => channels.rotation.as_ref(),
            Self::Position => channels.position.as_ref(),
        }
    }
}

/// Weighted average of one bone channel across pose layers, sampled at each layer's own
/// local time (mirrors gecko's private blend).
fn blended_channel(
    bone: &gecko::GeoBone,
    kind: Channel,
    layers: &[PoseLayer],
    anims: &AnimFile,
    ctx: &mut MolangContext,
) -> Result<Option<[f32; 3]>, gecko::GeckoError> {
    let mut out = [0.0f32; 3];
    let mut any = false;
    for axis in 0..3 {
        let mut total = 0.0f32;
        let mut weighted = 0.0f32;
        for layer in layers {
            let weight = if layer.weight.is_finite() {
                layer.weight.max(0.0)
            } else {
                0.0
            };
            if weight <= 0.0 {
                continue;
            }
            let Some(anim) = anims.animations.get(&layer.anim) else {
                continue;
            };
            let Some(channels) = anim.bones.get(&bone.name) else {
                continue;
            };
            let Some(stack) = kind.stack(channels) else {
                continue;
            };
            ctx.set_query("anim_time", layer.time);
            if let Some(value) = stack[axis].sample(layer.time, ctx)? {
                weighted += value * weight;
                total += weight;
            }
        }
        if total != 0.0 {
            out[axis] = weighted / total;
            any = true;
        }
    }
    Ok(any.then_some(out))
}

/// Global bone transforms for one pose, composed exactly like [`gecko::evaluate_pose`]
/// (Lunar pivot/rotation conventions, parent chain top-down, channel order scale, rotation,
/// translation).
fn bone_matrices(
    model: &GeoModel,
    layers: &[PoseLayer],
    anims: &AnimFile,
    ctx: &mut MolangContext,
) -> Result<Vec<Mat4>, gecko::GeckoError> {
    let index: HashMap<&str, usize> = model
        .bones
        .iter()
        .enumerate()
        .map(|(i, bone)| (bone.name.as_str(), i))
        .collect();
    let mut globals: Vec<Option<Mat4>> = vec![None; model.bones.len()];
    for start in 0..model.bones.len() {
        if globals[start].is_some() {
            continue;
        }
        let mut chain = Vec::new();
        let mut current = start;
        let mut global = IDENTITY_MAT;
        loop {
            if let Some(matrix) = globals[current] {
                global = matrix;
                break;
            }
            chain.push(current);
            let Some(parent) = &model.bones[current].parent else {
                break;
            };
            let Some(&next) = index.get(parent.as_str()) else {
                break;
            };
            if chain.len() > model.bones.len() {
                // A cycle in a hand-built model: fail closed instead of looping.
                return Err(gecko::GeckoError::Hierarchy(format!(
                    "cycle through bone {:?}",
                    model.bones[start].name
                )));
            }
            current = next;
        }
        for &bone_index in chain.iter().rev() {
            let bone = &model.bones[bone_index];
            let scale = blended_channel(bone, Channel::Scale, layers, anims, ctx)?
                .unwrap_or([1.0; 3]);
            let rotation = blended_channel(bone, Channel::Rotation, layers, anims, ctx)?
                .unwrap_or(bone.rotation);
            let position = blended_channel(bone, Channel::Position, layers, anims, ctx)?
                .unwrap_or([0.0; 3]);
            let pivot = gecko::lunar_pivot(bone.pivot);
            let local = mat_mul(
                &mat_mul(
                    &mat_mul(
                        &mat_mul(&mat_translate(pivot), &mat_translate(position)),
                        &mat_scale(scale),
                    ),
                    &mat_rotate_z_y_x(gecko::lunar_rotation(rotation)),
                ),
                &mat_translate([-pivot[0], -pivot[1], -pivot[2]]),
            );
            global = mat_mul(&global, &local);
            globals[bone_index] = Some(global);
        }
    }
    Ok(globals
        .into_iter()
        .map(|matrix| matrix.unwrap_or(IDENTITY_MAT))
        .collect())
}

/// Per-bone skin matrices for one posed cube: `pose_i * bind_i^-1 * bind_base * pose_base^-1`,
/// plus their inverse-transpose normal matrices.
///
/// The cube's quads are already `pose_base * corner`, so subtracting the base bone's pose is
/// what makes skinning compose with [`gecko::evaluate_pose`]: a vertex weighted to its own
/// bone gets the identity, and only weights to other bones move it (exactly the linear
/// blend skinning result on the underlying bind-space vertex).
fn skin_palette(bind: &[Mat4], pose: &[Mat4], base_bone: usize) -> Option<(Vec<Mat4>, Vec<Mat4>)> {
    let base_pose = mat_inverse(pose.get(base_bone)?)?;
    let base_bind = *bind.get(base_bone)?;
    let palette: Vec<Mat4> = pose
        .iter()
        .zip(bind)
        .map(|(posed, rest)| {
            let inverse_bind = mat_inverse(rest).unwrap_or(IDENTITY_MAT);
            mat_mul(
                &mat_mul(&mat_mul(posed, &inverse_bind), &base_bind),
                &base_pose,
            )
        })
        .collect();
    let normals: Vec<Mat4> = palette
        .iter()
        .map(|matrix| match skin::normal_matrix(matrix) {
            Some(normal) => [
                [normal[0][0], normal[0][1], normal[0][2], 0.0],
                [normal[1][0], normal[1][1], normal[1][2], 0.0],
                [normal[2][0], normal[2][1], normal[2][2], 0.0],
                [0.0, 0.0, 0.0, 1.0],
            ],
            None => IDENTITY_MAT,
        })
        .collect();
    Some((palette, normals))
}

/// Apply four-lane skinning to one posed quad; `None` when the result is not finite.
fn skin_quad(
    quad: &gecko::GeoQuad,
    influences: SkinInfluences,
    palette: &[Mat4],
    normals: &[Mat4],
) -> Option<[[f32; 3]; 4]> {
    let guarded = guard_influences(influences, palette.len()).unwrap_or_default();
    // The normal path uses the inverse-transpose palette, so non-uniform bone scale cannot
    // fold a normal flat; a non-finite result drops the quad instead of uploading garbage.
    let normal = skin::skin_normal(quad_normal(&quad.corners), guarded, normals);
    if !normal.iter().all(|value| value.is_finite()) {
        return None;
    }
    let mut corners = [[0.0f32; 3]; 4];
    for (slot, corner) in quad.corners.iter().enumerate() {
        let skinned = skin::skin_position(*corner, guarded, palette);
        if !skinned.iter().all(|value| value.is_finite()) {
            return None;
        }
        corners[slot] = skinned;
    }
    Some(corners)
}

/// Unnormalised quad normal: `(c1 - c0) x (c3 - c0)`.
fn quad_normal(corners: &[[f32; 3]; 4]) -> [f32; 3] {
    let a = [
        corners[1][0] - corners[0][0],
        corners[1][1] - corners[0][1],
        corners[1][2] - corners[0][2],
    ];
    let b = [
        corners[3][0] - corners[0][0],
        corners[3][1] - corners[0][1],
        corners[3][2] - corners[0][2],
    ];
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

/// Pose one model at `time_seconds` and flatten it into bounded, textured quads.
///
/// Assets with a state machine go through [`animation_plan`] (transition waits crossfade
/// with the incoming state's [`EasingType`]); everything else keeps the plain
/// [`GekDescriptor::animation_at`] selection. Models with `vw` weights are CPU-skinned
/// before upload; the rest keep the unskinned quads.
///
/// Every cube is then attached to a [`BodyPart`] (its bone name first, the descriptor's
/// `attached_bone` second) and transformed by that part's live [`PartRig`] matrix, so
/// headwear follows the entity's head yaw/pitch and arm wear rotates about the shoulder
/// instead of riding one fixed height constant. Cubes whose bone maps to no part keep the
/// old per-part nudge; the returned anchor is `0` once the rig is used (the nudge is baked
/// into those quads) and the descriptor nudge otherwise, so the flat path is unchanged.
fn pose_model(
    loaded: &LoadedModel,
    time_seconds: f32,
    inputs: &ModelPoseInputs,
) -> (Vec<SceneQuad>, f32) {
    let time = if time_seconds.is_finite() {
        time_seconds.max(0.0)
    } else {
        0.0
    };
    let nudge = anchor_y(&loaded.descriptor);
    let mut ctx = MolangContext::new();
    ctx.set_query("life_time", time);
    ctx.set_query("is_in_gui", 0.0);
    ctx.set_query("is_slim_model", if inputs.slim { 1.0 } else { 0.0 });

    let layers: Vec<PoseLayer> = match animation_plan(
        &loaded.descriptor,
        &loaded.anims,
        SelectionInputs::default(),
        time,
        &mut ctx,
    ) {
        Some(plan) => plan.layers,
        None => {
            let anim_name = loaded.descriptor.animation_at(&mut ctx);
            vec![PoseLayer {
                anim: anim_name,
                time,
                weight: 1.0,
            }]
        }
    };
    if layers.is_empty() {
        return (Vec::new(), nudge);
    }
    let Some(posed) = pose_layers(loaded, &layers, &mut ctx) else {
        return (Vec::new(), nudge);
    };
    let tex_w = posed.texture_width.max(1.0);
    let tex_h = posed.texture_height.max(1.0);
    let attached = loaded.descriptor.attached_bone.trim().to_ascii_uppercase();
    // Bone -> body part for every posed cube; the rig exists only when at least one cube
    // maps (otherwise the model keeps the flat nudge path unchanged).
    let cube_parts: Vec<Option<BodyPart>> = posed
        .cubes
        .iter()
        .map(|cube| {
            loaded
                .model
                .bones
                .get(cube.bone)
                .and_then(|bone| part_for_bone(&bone.name, &loaded.descriptor.attached_bone))
        })
        .collect();
    let rig = cube_parts.iter().any(Option::is_some).then(|| part_rig(inputs));
    let matrices = rig.as_ref().and_then(|rig| rig.matrices().ok());
    // Bind and pose bone matrices are only built when the model carries weights; each
    // base bone's palette is then shared by every cube that bone owns.
    let skin = loaded.skin.as_ref().and_then(|weights| {
        if weights.is_empty() {
            return None;
        }
        let mut bind_ctx = MolangContext::new();
        let bind = bone_matrices(&loaded.model, &[], &loaded.anims, &mut bind_ctx).ok()?;
        let mut skin_ctx = MolangContext::new();
        skin_ctx.set_query("life_time", time);
        skin_ctx.set_query("is_in_gui", 0.0);
        skin_ctx.set_query("is_slim_model", if inputs.slim { 1.0 } else { 0.0 });
        let pose = bone_matrices(&loaded.model, &layers, &loaded.anims, &mut skin_ctx).ok()?;
        Some((bind, pose))
    });
    let mut palettes: HashMap<usize, (Vec<Mat4>, Vec<Mat4>)> = HashMap::new();
    if let Some((bind, pose)) = &skin {
        for (cube_index, cube) in posed.cubes.iter().enumerate() {
            if loaded
                .skin
                .as_ref()
                .and_then(|weights| weights.influences(cube_index))
                .is_none()
            {
                continue;
            }
            palettes.entry(cube.bone).or_insert_with(|| {
                skin_palette(bind, pose, cube.bone).unwrap_or_else(|| {
                    (
                        vec![IDENTITY_MAT; pose.len()],
                        vec![IDENTITY_MAT; pose.len()],
                    )
                })
            });
        }
    }
    let mut quads = Vec::new();
    for (cube_index, cube) in posed.cubes.iter().enumerate() {
        let influences = loaded
            .skin
            .as_ref()
            .and_then(|weights| weights.influences(cube_index));
        // Only mapped cubes use the rig; an unmapped cube keeps the descriptor nudge.
        let part = matrices
            .as_ref()
            .and(cube_parts.get(cube_index).copied().flatten());
        let joint = part.map(|part| {
            let joint = bedrock_joint(part);
            [
                joint[0] / gecko::UNITS_PER_BLOCK,
                joint[1] / gecko::UNITS_PER_BLOCK,
                joint[2] / gecko::UNITS_PER_BLOCK,
            ]
        });
        let arm_pivot_x = part
            .map(|part| bedrock_joint(part)[0] / gecko::UNITS_PER_BLOCK)
            .unwrap_or(0.0);
        for quad in &cube.quads {
            let [u, v, w, h] = quad.uv;
            if !(u.is_finite() && v.is_finite() && w.is_finite() && h.is_finite()) {
                continue;
            }
            let u0 = u / tex_w;
            let v0 = v / tex_h;
            let u1 = (u + w) / tex_w;
            let v1 = (v + h) / tex_h;
            let mut corners = match (influences, palettes.get(&cube.bone)) {
                (Some(influences), Some((palette, normals))) => {
                    match skin_quad(quad, influences, palette, normals) {
                        Some(corners) => corners,
                        None => continue,
                    }
                }
                _ => quad.corners,
            };
            // Attach the quad to its body part: the posed geometry is absolute Bedrock
            // space and the part matrix already carries the joint translation, so the
            // joint is subtracted first and the rotation lands around the joint.
            if let (Some(part), Some(matrices), Some(joint)) = (part, matrices.as_ref(), joint) {
                let matrix = &matrices[part.index()];
                for corner in &mut corners {
                    *corner = transform_point(
                        matrix,
                        [
                            corner[0] - joint[0],
                            corner[1] - joint[1],
                            corner[2] - joint[2],
                        ],
                    );
                }
            }
            // Lunar's per-part post transform (research/20 §2.4): x scale for arm wear
            // (narrowed to the Bedrock 3-wide slim arm on a slim skin), fixed y scale.
            let is_arm = part.map_or_else(
                || matches!(attached.as_str(), "LEFT_ARM" | "RIGHT_ARM" | "ARMS"),
                |part| matches!(part, BodyPart::RightArm | BodyPart::LeftArm),
            );
            for corner in &mut corners {
                if is_arm {
                    corner[0] *= ARM_X_SCALE;
                    if inputs.slim {
                        corner[0] = arm_pivot_x + (corner[0] - arm_pivot_x) * SLIM_ARM_X_SCALE;
                    }
                }
                corner[1] *= PART_Y_SCALE;
                // The rig replaced the fixed anchor; an unmapped cube keeps the nudge,
                // baked into its quads because the model anchor is now zero.
                if part.is_none() && matrices.is_some() {
                    corner[1] += nudge;
                }
            }
            if !corners.iter().all(corner_is_sane) {
                continue;
            }
            quads.push(SceneQuad {
                corners,
                uv: [[u0, v1], [u1, v1], [u1, v0], [u0, v0]],
            });
        }
    }
    // Once the rig is in play the geometry is joint-anchored: the old per-part nudge is
    // either baked into unmapped quads above or replaced by the part matrix.
    let anchor = if matrices.is_some() { 0.0 } else { nudge };
    (quads, anchor)
}

enum CacheEntry {
    Ready(DecodedTexture),
    Failed,
}

/// Worker-thread texture cache with negative caching for unreadable assets (no eviction cap).
pub struct TextureCache {
    entries: HashMap<PathBuf, CacheEntry>,
    total_bytes: usize,
}

impl Default for TextureCache {
    fn default() -> Self {
        Self {
            entries: HashMap::new(),
            total_bytes: 0,
        }
    }
}

impl TextureCache {
    /// Decode `path` or return the cached result. `None` when the asset cannot be decoded
    /// or fails a size/frame guard; failures are cached so repeated publishes do not retry
    /// disk decoding, and logged once.
    pub fn load(&mut self, path: &Path) -> Option<DecodedTexture> {
        if let Some(entry) = self.entries.get(path) {
            return match entry {
                CacheEntry::Ready(tex) => Some(tex.clone()),
                CacheEntry::Failed => None,
            };
        }
        match decode_texture(path) {
            Ok(tex) => {
                let bytes = tex.pixels.len();
                self.insert_ready(path.to_path_buf(), tex.clone(), bytes);
                Some(tex)
            }
            Err(err) => {
                eprintln!(
                    "[ojbs-agent] cosmetics: texture {} skipped: {err}",
                    path.display()
                );
                self.insert_failed(path.to_path_buf());
                None
            }
        }
    }

    fn insert_ready(&mut self, path: PathBuf, tex: DecodedTexture, bytes: usize) {
        self.total_bytes = self.total_bytes.saturating_add(bytes);
        self.entries.insert(path, CacheEntry::Ready(tex));
    }

    fn insert_failed(&mut self, path: PathBuf) {
        self.entries.insert(path, CacheEntry::Failed);
    }

    /// Number of cached entries (decoded + failed). Test/diagnostic helper.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn cached_bytes(&self) -> usize {
        self.total_bytes
    }

    #[cfg(test)]
    fn insert_test_texture(&mut self, path: PathBuf, tex: DecodedTexture) {
        let bytes = tex.pixels.len();
        self.insert_ready(path, tex, bytes);
    }
}

/// Dense texture-slot assignment shared by the flat and model paths: one slot per distinct
/// asset path, decoded through the worker cache. No slot cap.
#[derive(Default)]
struct TextureSlots {
    paths: BTreeMap<PathBuf, u32>,
    decoded: HashMap<PathBuf, DecodedTexture>,
}

impl TextureSlots {
    fn slot_for(&mut self, path: &Path, cache: &mut TextureCache) -> Option<u32> {
        if let Some(&slot) = self.paths.get(path) {
            return Some(slot);
        }
        let slot = u32::try_from(self.paths.len()).ok()?;
        let tex = cache.load(path)?;
        self.paths.insert(path.to_path_buf(), slot);
        self.decoded.insert(path.to_path_buf(), tex);
        Some(slot)
    }

    fn into_textures(self) -> Vec<SceneTexture> {
        let mut textures: Vec<Option<SceneTexture>> = vec![None; self.paths.len()];
        for (path, slot) in &self.paths {
            let Some(tex) = self.decoded.get(path) else {
                continue;
            };
            textures[*slot as usize] = Some(SceneTexture {
                slot: *slot,
                width: tex.width,
                height: tex.height,
                frames: tex.frames,
                frametime: tex.frametime,
                pixels: Arc::clone(&tex.pixels),
            });
        }
        textures.into_iter().flatten().collect()
    }
}

fn is_webp(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("webp"))
}

/// Category → draw-path routing for a locally cached cosmetic.
///
/// GeckoLib entries are claimed by the model path in [`collect_model_candidates`] and return
/// `None` here. Every other image cosmetic is routed explicitly so nothing disappears by
/// accident: headwear anchors on the head, back/body wear falls back to the cloak quad, wings
/// use the wing quad. Only kinds that a player-anchored quad cannot represent (pets and
/// companions are separate entities, auras are world effects, held items/gadgets are item
/// models) are dropped, and they are named here rather than silently skipped.
fn render_kind_for(cosmetic: &ResolvedCosmetic) -> Option<RenderKind> {
    if let Some(catalog) = &cosmetic.catalog {
        if catalog.geckolib_cosmetic {
            return None;
        }
        let kind = catalog.resource_kind();
        if kind != "image" && kind != "unknown" {
            return None;
        }
    }
    let category = cosmetic
        .catalog
        .as_ref()
        .map(|c| c.category.trim())
        .filter(|c| !c.is_empty())
        .unwrap_or_else(|| cosmetic.category.trim())
        .to_ascii_lowercase();
    Some(match category.as_str() {
        "dragon_wings" | "wings" => RenderKind::Wings,
        "hat" | "bandanna" | "mask" | "glasses" | "halo" | "neckwear" => RenderKind::Head,
        // Not representable as a player quad; GeckoLib versions still take the model path.
        "pet" | "companion" | "auras" | "aura" | "gadget" | "sword" | "pickaxe" | "axe"
        | "shovel" | "hoe" | "hand" => return None,
        // cloak, backpack, suits, bodywear, belts, shoes, wristwear, shields and any
        // unknown/empty category with a decodable texture: explicit back-quad fallback.
        _ => RenderKind::Cloak,
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Candidate {
    uuid: String,
    kind: RenderKind,
    cosmetic_id: i64,
    path: PathBuf,
}

fn collect_candidates(snapshot: &AppearanceSnapshot) -> Vec<Candidate> {
    let mut candidates: Vec<Candidate> = Vec::new();
    for (key, user) in &snapshot.users {
        if !user.has_profile {
            continue;
        }
        // Attachments are matched against the entity's canonical UUID on the Java side;
        // anything else can never match, so it is skipped instead of pushed as dead weight.
        let Some(uuid) = normalize_uuid(&user.uuid).or_else(|| normalize_uuid(key)) else {
            continue;
        };
        for cosmetic in &user.cosmetics {
            let Some(kind) = render_kind_for(cosmetic) else {
                continue;
            };
            let Some(path) = cosmetic.local_asset.as_deref() else {
                continue;
            };
            if !is_webp(path) {
                continue;
            }
            candidates.push(Candidate {
                uuid: uuid.clone(),
                kind,
                cosmetic_id: cosmetic.id,
                path: path.to_path_buf(),
            });
        }
    }
    candidates.sort_by(|a, b| {
        a.uuid
            .cmp(&b.uuid)
            .then(a.cosmetic_id.cmp(&b.cosmetic_id))
            .then(a.kind.as_str().cmp(b.kind.as_str()))
            .then(a.path.cmp(&b.path))
    });
    candidates.dedup_by(|a, b| {
        a.uuid == b.uuid
            && a.kind == b.kind
            && a.cosmetic_id == b.cosmetic_id
            && a.path == b.path
    });
    candidates
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ModelCandidate {
    uuid: String,
    cosmetic_id: i64,
    gek_path: PathBuf,
}

/// Hashable identity of one posed-model variant: the pose quantized to 1/16 degree.
///
/// Two players wearing the same GeckoLib model share one posed upload only when their live
/// poses agree at this resolution, so the per-frame variant cache stays exact while
/// sub-degree interpolation noise still folds together.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
struct PoseKey {
    yaw: i32,
    pitch: i32,
    slim: bool,
}

impl From<ModelPoseInputs> for PoseKey {
    fn from(inputs: ModelPoseInputs) -> Self {
        let inputs = inputs.sanitized();
        Self {
            yaw: (inputs.head_yaw * 16.0).round() as i32,
            pitch: (inputs.head_pitch * 16.0).round() as i32,
            slim: inputs.slim,
        }
    }
}

/// GeckoLib cosmetics whose local asset is a `.gek.json` descriptor.
fn collect_model_candidates(snapshot: &AppearanceSnapshot) -> Vec<ModelCandidate> {
    let mut candidates: Vec<ModelCandidate> = Vec::new();
    for (key, user) in &snapshot.users {
        if !user.has_profile {
            continue;
        }
        let Some(uuid) = normalize_uuid(&user.uuid).or_else(|| normalize_uuid(key)) else {
            continue;
        };
        for cosmetic in &user.cosmetics {
            let geckolib = cosmetic
                .catalog
                .as_ref()
                .is_some_and(|c| c.geckolib_cosmetic || c.resource_kind() == "geckolib");
            if !geckolib {
                continue;
            }
            let Some(path) = cosmetic.local_asset.as_deref() else {
                continue;
            };
            let is_gek = path
                .file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.to_ascii_lowercase().ends_with(".gek.json"));
            if !is_gek {
                continue;
            }
            candidates.push(ModelCandidate {
                uuid: uuid.clone(),
                cosmetic_id: cosmetic.id,
                gek_path: path.to_path_buf(),
            });
        }
    }
    candidates.sort_by(|a, b| {
        a.uuid
            .cmp(&b.uuid)
            .then(a.cosmetic_id.cmp(&b.cosmetic_id))
            .then(a.gek_path.cmp(&b.gek_path))
    });
    candidates.dedup_by(|a, b| {
        a.uuid == b.uuid && a.cosmetic_id == b.cosmetic_id && a.gek_path == b.gek_path
    });
    candidates
}

/// Build the scene, keying every posed GeckoLib variant by `(descriptor, live pose)`.
///
/// `poses` carries the entity hook's per-frame head yaw/pitch/slim readings; a UUID with no
/// entry (or an entry past the frame cap) poses with [`ModelPoseInputs::default`], so the
/// scene is identical to the pre-pose path when the hook has nothing.
fn build_scene_with_poses(
    snapshot: &AppearanceSnapshot,
    cache: &mut TextureCache,
    models: &mut ModelCache,
    time_seconds: f32,
    poses: &EntityPoseFrame,
) -> RenderScene {
    let candidates = collect_candidates(snapshot);
    let model_candidates = collect_model_candidates(snapshot);
    let lunar_root = snapshot.lunar_root.as_deref().map(Path::new);
    let mut slots = TextureSlots::default();
    let mut attachments: Vec<SceneAttachment> = Vec::new();
    let mut model_list: Vec<SceneModel> = Vec::new();
    let now_ms = scene_clock_ms(time_seconds);
    // Cloth ticks are shared by every attachment in this build, so the total solver cost
    // stays bounded no matter how many cloaks the scene carries.
    let mut cloth_budget = CLOTH_TICK_BUDGET_PER_SCENE;

    // Phase 1: flat cloak / wings quads. A cloak whose texture is the cloth atlas is
    // simulated and pushed as quads; everything else keeps the flat quad.
    for candidate in candidates {
        let Some(slot) = slots.slot_for(&candidate.path, cache) else {
            continue;
        };
        if candidate.kind == RenderKind::Cloak && cloth_budget > 0 {
            let atlas = slots
                .decoded
                .get(&candidate.path)
                .and_then(|tex| cloth_atlas(tex.width, tex.height));
            if let Some(hd) = atlas {
                let key = ClothKey {
                    uuid: candidate.uuid.clone(),
                    cosmetic_id: candidate.cosmetic_id,
                };
                let model_slot = model_list.len() as u32;
                if let Some(model) = cloth_model(
                    models,
                    key,
                    model_slot,
                    slot,
                    hd,
                    now_ms,
                    &mut cloth_budget,
                    ClothMotion::default(),
                ) {
                    model_list.push(model);
                    attachments.push(SceneAttachment {
                        player_uuid: candidate.uuid,
                        kind: RenderKind::Model,
                        texture_slot: slot,
                        model_slot,
                        cosmetic_id: candidate.cosmetic_id,
                    });
                    continue;
                }
            }
        }
        attachments.push(SceneAttachment {
            player_uuid: candidate.uuid,
            kind: candidate.kind,
            texture_slot: slot,
            model_slot: 0,
            cosmetic_id: candidate.cosmetic_id,
        });
    }

    // Phase 2: posed GeckoLib models, one model slot per distinct (descriptor, live pose).
    let mut model_slots: BTreeMap<(PathBuf, PoseKey), u32> = BTreeMap::new();
    for candidate in model_candidates {
        let pose = poses.inputs_for(&candidate.uuid);
        let slot_key = (candidate.gek_path.clone(), PoseKey::from(pose));
        if let Some(&model_slot) = model_slots.get(&slot_key) {
            if let Some(model) = model_list.get(model_slot as usize) {
                attachments.push(SceneAttachment {
                    player_uuid: candidate.uuid,
                    kind: RenderKind::Model,
                    texture_slot: model.texture_slot,
                    model_slot,
                    cosmetic_id: candidate.cosmetic_id,
                });
            }
            continue;
        }
        let Some(loaded) = models.load(&candidate.gek_path, lunar_root) else {
            continue;
        };
        let Some(texture_slot) = slots.slot_for(&loaded.texture_path, cache) else {
            continue;
        };
        // GeckoLib cloth: simulate the grid per attachment instead of drawing the static
        // posed model. Falls back to the model when the atlas is not cloth or the tick
        // budget is spent.
        if cloth_budget > 0 && descriptor_is_cloth(&loaded.descriptor, &loaded.model) {
            let atlas = slots
                .decoded
                .get(&loaded.texture_path)
                .and_then(|tex| cloth_atlas(tex.width, tex.height));
            if let Some(hd) = atlas {
                let key = ClothKey {
                    uuid: candidate.uuid.clone(),
                    cosmetic_id: candidate.cosmetic_id,
                };
                let model_slot = model_list.len() as u32;
                if let Some(model) = cloth_model(
                    models,
                    key,
                    model_slot,
                    texture_slot,
                    hd,
                    now_ms,
                    &mut cloth_budget,
                    ClothMotion::default(),
                ) {
                    model_list.push(model);
                    attachments.push(SceneAttachment {
                        player_uuid: candidate.uuid,
                        kind: RenderKind::Model,
                        texture_slot,
                        model_slot,
                        cosmetic_id: candidate.cosmetic_id,
                    });
                    continue;
                }
            }
        }
        let (quads, model_anchor_y) = pose_model(&loaded, time_seconds, &pose);
        if quads.is_empty() {
            continue;
        }
        let slot = model_list.len() as u32;
        model_list.push(SceneModel {
            slot,
            texture_slot,
            anchor_y: model_anchor_y,
            quads,
        });
        model_slots.insert(slot_key, slot);
        attachments.push(SceneAttachment {
            player_uuid: candidate.uuid,
            kind: RenderKind::Model,
            texture_slot,
            model_slot: slot,
            cosmetic_id: candidate.cosmetic_id,
        });
    }

    // Final consistency pass: a model or attachment whose texture never made it into the
    // uploaded set is dropped here instead of being drawn with a stale or unbound texture
    // (an unbound texture samples as opaque black).
    let textures = slots.into_textures();
    let texture_slots: Vec<u32> = textures.iter().map(|tex| tex.slot).collect();
    let models: Vec<SceneModel> = model_list
        .into_iter()
        .filter(|model| texture_slots.contains(&model.texture_slot))
        .collect();
    let model_ids: Vec<u32> = models.iter().map(|model| model.slot).collect();
    let mut seen: HashSet<(String, RenderKind, u32, u32)> = HashSet::new();
    let attachments: Vec<SceneAttachment> = attachments
        .into_iter()
        .filter(|att| match att.kind {
            RenderKind::Model => model_ids.contains(&att.model_slot),
            _ => texture_slots.contains(&att.texture_slot),
        })
        .filter(|att| {
            // Two equipped cosmetics can resolve to the same quad (same player, kind,
            // texture and model). Keeping both draws the identical geometry twice at the
            // same depth, which reads as a flickering cape; keep the first (lowest
            // cosmetic id, candidates are sorted).
            seen.insert((
                att.player_uuid.clone(),
                att.kind,
                att.texture_slot,
                att.model_slot,
            ))
        })
        .collect();
    RenderScene {
        textures,
        models,
        attachments,
    }
}

fn scene_signature(scene: &RenderScene) -> String {
    let mut sig = String::new();
    for tex in &scene.textures {
        let _ = write!(
            sig,
            "T{}:{}x{}:{}:{}:{};",
            tex.slot,
            tex.width,
            tex.height,
            tex.frames,
            tex.frametime,
            tex.pixels.len()
        );
    }
    for model in &scene.models {
        let _ = write!(
            sig,
            "M{}:{}:{}:{};",
            model.slot,
            model.texture_slot,
            model.anchor_y,
            model.quads.len()
        );
        if let Some(first) = model.quads.first() {
            let _ = write!(
                sig,
                "q{}:{}:{};",
                first.corners[0][0], first.corners[0][1], first.corners[0][2]
            );
        }
    }
    for att in &scene.attachments {
        let _ = write!(
            sig,
            "A{}:{}:{}:{}:{};",
            att.player_uuid,
            att.kind.as_str(),
            att.texture_slot,
            att.model_slot,
            att.cosmetic_id
        );
    }
    sig
}

/// Build the scene from `snapshot` and publish it when its signature changed. Called only on
/// the appearance worker thread; decoding happens before taking the shared-state lock so the
/// render thread is never blocked on file I/O.
pub fn update_render_scene(
    state: &Mutex<RenderSceneState>,
    snapshot: Option<&AppearanceSnapshot>,
    cache: &mut TextureCache,
    models: &mut ModelCache,
    time_seconds: f32,
) {
    // Sample the entity hook's poses under the lock, then build without it: decoding and
    // posing stay off the render thread's critical section.
    let poses = state
        .lock()
        .map(|guard| guard.pose_frame.clone())
        .unwrap_or_default();
    let scene = match snapshot {
        Some(snapshot) => build_scene_with_poses(snapshot, cache, models, time_seconds, &poses),
        None => RenderScene::default(),
    };
    let signature = scene_signature(&scene);
    let Ok(mut guard) = state.lock() else {
        return;
    };
    if signature == guard.signature {
        return;
    }
    let mut next_revision = guard.revision.wrapping_add(1);
    if next_revision == 0 {
        next_revision = 1;
    }
    guard.revision = next_revision;
    guard.scene = Arc::new(scene);
    guard.signature = signature;
}

/// Scene build without entity poses: the rest-pose path used by the unit tests.
#[cfg(test)]
fn build_scene(
    snapshot: &AppearanceSnapshot,
    cache: &mut TextureCache,
    models: &mut ModelCache,
    time_seconds: f32,
) -> RenderScene {
    build_scene_with_poses(
        snapshot,
        cache,
        models,
        time_seconds,
        &EntityPoseFrame::default(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use ojbs_core::cosmetics::{
        CosmeticCatalogEntry, ResolvedCosmetic, ResolvedUser, RankInfo,
    };
    use std::collections::BTreeMap;

    const SELF: &str = "11111111-1111-1111-1111-111111111111";
    const NEAR: &str = "22222222-2222-2222-2222-222222222222";

    fn tex(width: u32, height: u32, frames: u32) -> DecodedTexture {
        let bytes = (width as usize) * (height as usize) * 4 * (frames as usize);
        DecodedTexture {
            width,
            height,
            frames,
            frametime: 1,
            pixels: Arc::new(vec![255u8; bytes]),
        }
    }

    fn cosmetic(
        id: i64,
        category: &str,
        resource: &str,
        asset: Option<&str>,
        geckolib: bool,
    ) -> ResolvedCosmetic {
        ResolvedCosmetic {
            id,
            name: format!("Cosmetic {id}"),
            category: category.into(),
            image_url: String::new(),
            catalog: Some(CosmeticCatalogEntry {
                id,
                name: format!("Cosmetic {id}"),
                resource: resource.into(),
                category: category.into(),
                geckolib_cosmetic: geckolib,
                ..Default::default()
            }),
            local_asset: asset.map(PathBuf::from),
        }
    }

    fn profile(uuid: &str, cosmetics: Vec<ResolvedCosmetic>) -> ResolvedUser {
        ResolvedUser {
            uuid: uuid.into(),
            username: "Player".into(),
            rank: RankInfo::default(),
            has_profile: true,
            cosmetics,
            fetched_ms: 1,
            ..Default::default()
        }
    }

    fn snapshot(users: Vec<ResolvedUser>) -> AppearanceSnapshot {
        let mut map = BTreeMap::new();
        for user in users {
            map.insert(user.uuid.clone(), user);
        }
        AppearanceSnapshot {
            version: 1,
            updated_ms: 1,
            lunar_root: None,
            users: map,
        }
    }

    fn fake_path(name: &str) -> PathBuf {
        std::env::temp_dir()
            .join(format!("ojbs-scene-test-{}", std::process::id()))
            .join(name)
    }

    fn build_test_scene(snapshot: &AppearanceSnapshot, cache: &mut TextureCache) -> RenderScene {
        build_scene(snapshot, cache, &mut ModelCache::default(), 0.0)
    }

    fn publish_test_scene(
        state: &Mutex<RenderSceneState>,
        snapshot: Option<&AppearanceSnapshot>,
        cache: &mut TextureCache,
    ) {
        update_render_scene(state, snapshot, cache, &mut ModelCache::default(), 0.0);
    }

    const MODEL_ANIM: &str = r#"{
        "format_version": "1.8.0",
        "animations": {
            "main": {"loop": true, "animation_length": 2.0, "bones": {
                "root": {"rotation": {"vector": [0, "q.anim_time * 90", 0]}}
            }}
        }
    }"#;

    /// Writes a self-contained gek/geo/anim set into `dir` (sibling references) and returns
    /// the `.gek.json` path plus the texture path.
    fn write_model_set(dir: &Path, cubes: usize) -> (PathBuf, PathBuf) {
        std::fs::create_dir_all(dir).unwrap();
        let mut cube_json = String::new();
        for i in 0..cubes {
            if i > 0 {
                cube_json.push(',');
            }
            cube_json.push_str(&format!(
                "{{\"origin\": [0, 0, 0], \"size\": [2, 2, 2], \"uv\": [0, 0]}}"
            ));
        }
        let geo = format!(
            "{{\"format_version\": \"1.12.0\", \"minecraft:geometry\": [{{ \
                \"description\": {{\"identifier\": \"geometry.t\", \"texture_width\": 16, \"texture_height\": 16}}, \
                \"bones\": [{{\"name\": \"root\", \"cubes\": [{cube_json}]}}] }}]}}"
        );
        let texture = dir.join("model.webp");
        let gek = format!(
            "{{\"type\": \"hat\", \"attached_bone\": \"HEAD\", \
              \"model\": \"lunar:cosmetics/models/gek/t/model.geo.json\", \
              \"texture\": \"lunar:cosmetics/models/gek/t/model.webp\", \
              \"animation\": \"lunar:cosmetics/models/gek/t/model.anim.json\", \
              \"state_machine\": {{\"name\": \"single\", \"anim\": \"main\"}}}}"
        );
        std::fs::write(dir.join("model.geo.json"), geo).unwrap();
        std::fs::write(dir.join("model.anim.json"), MODEL_ANIM).unwrap();
        // The decoder is bypassed in tests (the cache is seeded), but the resolver requires
        // the referenced asset to exist on disk.
        std::fs::write(&texture, b"webp").unwrap();
        let gek_path = dir.join("model.gek.json");
        std::fs::write(&gek_path, gek).unwrap();
        (gek_path, texture)
    }

    #[test]
    fn every_cosmetic_kind_routes_to_a_draw_path_or_is_named_as_dropped() {
        let route = |category: &str| {
            render_kind_for(&cosmetic(
                1,
                category,
                "lunar:cosmetics/asset.webp",
                Some("asset.webp"),
                false,
            ))
        };
        assert_eq!(route("cloak"), Some(RenderKind::Cloak));
        assert_eq!(route("dragon_wings"), Some(RenderKind::Wings));
        assert_eq!(route("wings"), Some(RenderKind::Wings));
        assert_eq!(route("hat"), Some(RenderKind::Head));
        assert_eq!(route("bandanna"), Some(RenderKind::Head));
        assert_eq!(route("mask"), Some(RenderKind::Head));
        assert_eq!(route("backpack"), Some(RenderKind::Cloak));
        assert_eq!(route("suits"), Some(RenderKind::Cloak));
        assert_eq!(
            route("something-new"),
            Some(RenderKind::Cloak),
            "unknown kinds fall back to the flat quad instead of vanishing"
        );
        assert_eq!(route(""), Some(RenderKind::Cloak));
        // A player-anchored quad cannot represent these; the list is explicit.
        assert_eq!(route("pet"), None);
        assert_eq!(route("companion"), None);
        assert_eq!(route("auras"), None);
        assert_eq!(route("gadget"), None);
        assert_eq!(route("sword"), None);
        // GeckoLib always belongs to the model path, whatever the category says.
        assert_eq!(
            render_kind_for(&cosmetic(
                2,
                "hat",
                "lunar:cosmetics/models/gek/x.gek.json",
                Some("x.gek.json"),
                true
            )),
            None
        );
        // Non-image resources (OBJ) are not flat textures.
        assert_eq!(
            render_kind_for(&cosmetic(
                3,
                "cloak",
                "lunar:cosmetics/cloaks/x.obj",
                Some("x.obj"),
                false
            )),
            None
        );
    }

    #[test]
    fn headwear_becomes_a_head_attachment() {
        let mut cache = TextureCache::default();
        let hat = fake_path("head-hat.webp");
        cache.insert_test_texture(hat.clone(), tex(8, 8, 1));
        let snap = snapshot(vec![profile(
            SELF,
            vec![cosmetic(31, "hat", "lunar:cosmetics/hats/h.webp", hat.to_str(), false)],
        )]);
        let scene = build_test_scene(&snap, &mut cache);
        assert_eq!(scene.attachments.len(), 1);
        assert_eq!(scene.attachments[0].kind, RenderKind::Head);
        assert_eq!(scene.attachments[0].kind.as_str(), "head");
    }

    #[test]
    fn attachments_are_keyed_by_the_canonical_uuid_only() {
        let mut cache = TextureCache::default();
        let path = fake_path("uuid-normalize.webp");
        cache.insert_test_texture(path.clone(), tex(2, 2, 1));
        let mut snap = snapshot(vec![profile(
            "ABCDEFAB-CDAB-CDAB-CDAB-ABCDEFABCDAB",
            vec![cosmetic(1, "cloak", "lunar:cosmetics/cloaks/a.webp", path.to_str(), false)],
        )]);
        // A user whose uuid cannot be parsed is skipped: the Java side matches entities by
        // canonical UUID, so this attachment could never land on a player.
        snap.users.insert(
            "not-a-uuid".into(),
            profile(
                "not-a-uuid",
                vec![cosmetic(2, "cloak", "lunar:cosmetics/cloaks/a.webp", path.to_str(), false)],
            ),
        );
        let scene = build_test_scene(&snap, &mut cache);
        assert_eq!(scene.attachments.len(), 1);
        assert_eq!(
            scene.attachments[0].player_uuid,
            "abcdefab-cdab-cdab-cdab-abcdefabcdab"
        );
    }

    #[test]
    fn identical_draws_collapse_but_distinct_kinds_stack() {
        let mut cache = TextureCache::default();
        let shared = fake_path("double-draw.webp");
        cache.insert_test_texture(shared.clone(), tex(2, 2, 1));
        let snap = snapshot(vec![profile(
            SELF,
            vec![
                cosmetic(21, "cloak", "lunar:cosmetics/cloaks/a.webp", shared.to_str(), false),
                cosmetic(22, "cloak", "lunar:cosmetics/cloaks/b.webp", shared.to_str(), false),
                cosmetic(23, "dragon_wings", "lunar:cosmetics/wings/a.webp", shared.to_str(), false),
            ],
        )]);
        let scene = build_test_scene(&snap, &mut cache);
        // The two cloaks resolve to the same quad and texture: one draw, lowest id kept.
        assert_eq!(scene.attachments.len(), 2);
        let cloak = scene
            .attachments
            .iter()
            .find(|a| a.kind == RenderKind::Cloak)
            .unwrap();
        assert_eq!(cloak.cosmetic_id, 21);
        assert!(scene.attachments.iter().any(|a| a.kind == RenderKind::Wings));
    }

    #[test]
    fn flat_and_model_attachments_coexist_for_one_player() {
        let dir = fake_path("gecko-mixed");
        let _ = std::fs::remove_dir_all(&dir);
        let (gek, model_texture) = write_model_set(&dir, 1);
        let cloak = fake_path("mixed-cloak.webp");
        let mut cache = TextureCache::default();
        cache.insert_test_texture(model_texture, tex(16, 16, 1));
        cache.insert_test_texture(cloak.clone(), tex(8, 8, 1));
        let snap = snapshot(vec![profile(
            SELF,
            vec![
                cosmetic(1, "hat", "r", gek.to_str(), true),
                cosmetic(2, "cloak", "lunar:cosmetics/cloaks/mixed.webp", cloak.to_str(), false),
            ],
        )]);
        let mut models = ModelCache::default();
        let scene = build_scene(&snap, &mut cache, &mut models, 0.0);
        assert_eq!(scene.models.len(), 1);
        assert_eq!(scene.attachments.len(), 2);
        assert!(scene
            .attachments
            .iter()
            .any(|a| a.kind == RenderKind::Model && a.model_slot == scene.models[0].slot));
        assert!(scene.attachments.iter().any(|a| a.kind == RenderKind::Cloak));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn builds_cloak_and_wing_attachments_with_stable_slots_and_revision() {
        let cloak = fake_path("cloak.webp");
        let wings = fake_path("wings.webp");
        let snap = snapshot(vec![
            profile(
                SELF,
                vec![
                    cosmetic(
                        10022,
                        "cloak",
                        "lunar:cosmetics/cloaks/viper.webp",
                        cloak.to_str(),
                        false,
                    ),
                    cosmetic(
                        9999,
                        "dragon_wings",
                        "lunar:cosmetics/wings/ice.webp",
                        wings.to_str(),
                        false,
                    ),
                ],
            ),
            profile(
                NEAR,
                vec![cosmetic(
                    10022,
                    "cloak",
                    "lunar:cosmetics/cloaks/viper.webp",
                    cloak.to_str(),
                    false,
                )],
            ),
        ]);
        let mut cache = TextureCache::default();
        cache.insert_test_texture(cloak.clone(), tex(88, 136, 1));
        cache.insert_test_texture(wings.clone(), tex(752, 512, 6));
        let state = Mutex::new(RenderSceneState::default());
        publish_test_scene(&state, Some(&snap), &mut cache);
        let first = state.lock().unwrap().clone();
        assert_eq!(first.revision, 1);
        assert_eq!(first.scene.textures.len(), 2);
        assert_eq!(first.scene.attachments.len(), 3);
        // Sorted candidates: SELF wings (9999) before SELF cloak (10022)? Sorted by uuid then
        // cosmetic_id, so SELF (10022 cloak, 9999 wings) -> 9999 first, then 10022, then NEAR.
        let self_atts: Vec<_> = first
            .scene
            .attachments
            .iter()
            .filter(|a| a.player_uuid == SELF)
            .collect();
        assert_eq!(self_atts.len(), 2);
        let wings_att = self_atts
            .iter()
            .find(|a| a.kind == RenderKind::Wings)
            .unwrap();
        let cloak_att = self_atts
            .iter()
            .find(|a| a.kind == RenderKind::Cloak)
            .unwrap();
        assert_eq!(wings_att.texture_slot, 0);
        assert_eq!(cloak_att.texture_slot, 1);
        let tex0 = first
            .scene
            .textures
            .iter()
            .find(|t| t.slot == 0)
            .unwrap();
        assert_eq!((tex0.width, tex0.height, tex0.frames), (752, 512, 6));
        assert_eq!(tex0.pixels.len(), 752 * 512 * 4 * 6);
        let near_att = first
            .scene
            .attachments
            .iter()
            .find(|a| a.player_uuid == NEAR)
            .unwrap();
        assert_eq!(near_att.texture_slot, cloak_att.texture_slot);

        // Republishing identical state keeps the revision.
        publish_test_scene(&state, Some(&snap), &mut cache);
        assert_eq!(state.lock().unwrap().revision, 1);

        // Removing the nearby player bumps the revision and drops that attachment.
        let snap2 = snapshot(vec![profile(
            SELF,
            vec![cosmetic(
                10022,
                "cloak",
                "lunar:cosmetics/cloaks/viper.webp",
                cloak.to_str(),
                false,
            )],
        )]);
        publish_test_scene(&state, Some(&snap2), &mut cache);
        let second = state.lock().unwrap().clone();
        assert_eq!(second.revision, 2);
        assert_eq!(second.scene.attachments.len(), 1);
        assert_eq!(second.scene.textures.len(), 1);
        assert_eq!(second.scene.attachments[0].cosmetic_id, 10022);
    }

    #[test]
    fn skips_non_renderable_categories_geckolib_and_non_webp_assets() {
        let snap = snapshot(vec![profile(
            SELF,
            vec![
                cosmetic(1, "hat", "lunar:cosmetics/models/hats/a.webp", Some("x.webp"), false),
                cosmetic(
                    2,
                    "cloak",
                    "lunar:cosmetics/models/gek/cloaks/a.gek.json",
                    Some("x.gek.json"),
                    true,
                ),
                cosmetic(
                    3,
                    "dragon_wings",
                    "lunar:cosmetics/wings/model.obj",
                    Some("x.obj"),
                    false,
                ),
                cosmetic(4, "cloak", "lunar:cosmetics/cloaks/missing.webp", None, false),
            ],
        )]);
        let mut cache = TextureCache::default();
        let scene = build_test_scene(&snap, &mut cache);
        assert!(scene.attachments.is_empty());
        assert!(scene.textures.is_empty());
    }

    #[test]
    fn missing_texture_is_negatively_cached_and_skipped() {
        let missing = fake_path("does-not-exist.webp");
        let snap = snapshot(vec![profile(
            SELF,
            vec![cosmetic(
                7,
                "cloak",
                "lunar:cosmetics/cloaks/missing.webp",
                missing.to_str(),
                false,
            )],
        )]);
        let mut cache = TextureCache::default();
        let state = Mutex::new(RenderSceneState::default());
        publish_test_scene(&state, Some(&snap), &mut cache);
        assert_eq!(state.lock().unwrap().revision, 0, "empty scene keeps initial revision");
        assert_eq!(cache.len(), 1);
        assert!(!cache.is_empty());
        let len_before = cache.len();
        publish_test_scene(&state, Some(&snap), &mut cache);
        assert_eq!(cache.len(), len_before, "second attempt hits the negative cache");
        assert_eq!(state.lock().unwrap().revision, 0);
    }

    #[test]
    fn every_attachment_and_texture_is_kept_without_caps() {
        const DISTINCT: i64 = 30;
        let mut users = Vec::new();
        let mut cache = TextureCache::default();
        for i in 0..DISTINCT {
            let path = fake_path(&format!("cap-{i:03}.webp"));
            cache.insert_test_texture(path.clone(), tex(2, 2, 1));
            users.push(profile(
                &format!("{:08x}-0000-0000-0000-000000000000", i + 1),
                vec![cosmetic(
                    i + 1,
                    "cloak",
                    "lunar:cosmetics/cloaks/cap.webp",
                    path.to_str(),
                    false,
                )],
            ));
        }
        let snap = snapshot(users);
        let scene = build_test_scene(&snap, &mut cache);
        assert_eq!(scene.textures.len(), DISTINCT as usize);
        assert_eq!(scene.attachments.len(), DISTINCT as usize);
        for att in &scene.attachments {
            assert!((att.texture_slot as usize) < scene.textures.len());
        }
        for (i, tex) in scene.textures.iter().enumerate() {
            assert_eq!(tex.slot as usize, i, "slots are dense and ordered");
        }

        // Shared texture: every one of 100 users keeps its attachment.
        let shared = fake_path("shared-cap.webp");
        cache.insert_test_texture(shared.clone(), tex(2, 2, 1));
        let shared_users: Vec<_> = (0..100)
            .map(|i| {
                profile(
                    &format!("{:08x}-0000-0000-0000-000000000000", i + 1),
                    vec![cosmetic(
                        1,
                        "cloak",
                        "lunar:cosmetics/cloaks/shared.webp",
                        shared.to_str(),
                        false,
                    )],
                )
            })
            .collect();
        let scene = build_test_scene(&snapshot(shared_users), &mut cache);
        assert_eq!(scene.textures.len(), 1);
        assert_eq!(scene.attachments.len(), 100);
        assert!(scene.attachments.iter().all(|a| a.texture_slot == 0));
    }

    #[test]
    fn clearing_to_empty_scene_bumps_revision_then_stays() {
        let cloak = fake_path("clear.webp");
        let snap = snapshot(vec![profile(
            SELF,
            vec![cosmetic(
                8,
                "cloak",
                "lunar:cosmetics/cloaks/c.webp",
                cloak.to_str(),
                false,
            )],
        )]);
        let mut cache = TextureCache::default();
        cache.insert_test_texture(cloak, tex(4, 4, 1));
        let state = Mutex::new(RenderSceneState::default());
        publish_test_scene(&state, Some(&snap), &mut cache);
        assert_eq!(state.lock().unwrap().revision, 1);
        publish_test_scene(&state, None, &mut cache);
        let cleared = state.lock().unwrap().clone();
        assert_eq!(cleared.revision, 2);
        assert!(cleared.scene.attachments.is_empty());
        assert!(cleared.scene.textures.is_empty());
        publish_test_scene(&state, None, &mut cache);
        assert_eq!(state.lock().unwrap().revision, 2, "still empty: no extra revision");
    }

    #[test]
    fn cache_keeps_every_entry_without_eviction() {
        let mut cache = TextureCache::default();
        for i in 0..100 {
            cache.insert_test_texture(fake_path(&format!("evict-{i}.webp")), tex(1, 1, 1));
        }
        assert_eq!(cache.len(), 100);
        assert_eq!(cache.cached_bytes(), 100 * 4);
    }

    #[test]
    fn model_anchor_is_only_the_part_nudge() {
        let anchor = |bone: &str| {
            anchor_y(&GekDescriptor {
                attached_bone: bone.into(),
                ..Default::default()
            })
        };
        assert!(anchor("HEAD").abs() < 1e-6);
        assert!((anchor("SHOULDER") - 0.6 / gecko::UNITS_PER_BLOCK).abs() < 1e-6);
        assert!((anchor("BODY") - 0.6 / gecko::UNITS_PER_BLOCK).abs() < 1e-6);
        assert!((anchor("ARMS") - 0.4 / gecko::UNITS_PER_BLOCK).abs() < 1e-6);
        assert!((anchor("LEGS") + 0.2 / gecko::UNITS_PER_BLOCK).abs() < 1e-6);
        assert!(anchor("NONE").abs() < 1e-6);
    }

    fn assert_close3(a: [f32; 3], b: [f32; 3]) {
        for axis in 0..3 {
            assert!(
                (a[axis] - b[axis]).abs() < 1e-5,
                "expected {b:?}, got {a:?} (axis {axis})"
            );
        }
    }

    #[test]
    fn head_part_matrix_follows_yaw_and_pitch() {
        let joint = [0.0, 1.5, 0.0];
        let apply = |inputs: ModelPoseInputs, point: [f32; 3]| -> [f32; 3] {
            let rig = part_rig(&inputs);
            let matrix = rig.matrix(BodyPart::Head).unwrap();
            transform_point(
                &matrix,
                [point[0] - joint[0], point[1] - joint[1], point[2] - joint[2]],
            )
        };

        // Rest: joint-anchored identity on the head's geometry.
        assert_close3(
            apply(ModelPoseInputs::default(), [0.3, 1.9, -0.2]),
            [0.3, 1.9, -0.2],
        );
        // Yaw 90: a point +X of the joint swings to -Z, height stays.
        assert_close3(
            apply(
                ModelPoseInputs {
                    head_yaw: 90.0,
                    ..Default::default()
                },
                [0.25, 1.5, 0.0],
            ),
            [0.0, 1.5, -0.25],
        );
        // Yaw -90 mirrors it.
        assert_close3(
            apply(
                ModelPoseInputs {
                    head_yaw: -90.0,
                    ..Default::default()
                },
                [0.25, 1.5, 0.0],
            ),
            [0.0, 1.5, 0.25],
        );
        // Pitch 90 (looking down) tips the top of the head toward the face (-Z).
        assert_close3(
            apply(
                ModelPoseInputs {
                    head_pitch: 90.0,
                    ..Default::default()
                },
                [0.0, 1.75, 0.0],
            ),
            [0.0, 1.5, -0.25],
        );
        // Pitch -90 (looking up) tips it back.
        assert_close3(
            apply(
                ModelPoseInputs {
                    head_pitch: -90.0,
                    ..Default::default()
                },
                [0.0, 1.75, 0.0],
            ),
            [0.0, 1.5, 0.25],
        );
        // X applies first, then Y: pitch (0.25,0.25,0) -> (0.25,0,-0.25), yaw 90 -> (-0.25,0,-0.25).
        assert_close3(
            apply(
                ModelPoseInputs {
                    head_yaw: 90.0,
                    head_pitch: 90.0,
                    slim: false,
                },
                [0.25, 1.75, 0.0],
            ),
            [-0.25, 1.5, -0.25],
        );

        // Headwear has no joint of its own: its matrix is exactly the head's.
        let rig = part_rig(&ModelPoseInputs {
            head_yaw: 45.0,
            head_pitch: 20.0,
            slim: false,
        });
        let matrices = rig.matrices().unwrap();
        for row in 0..4 {
            for col in 0..4 {
                assert!(
                    (matrices[BodyPart::Head.index()][row][col]
                        - matrices[BodyPart::Headwear.index()][row][col])
                        .abs()
                        < 1e-6
                );
            }
        }
    }

    #[test]
    fn part_mapping_falls_back_from_bone_name_to_attached_bone() {
        assert_eq!(part_for_bone("head", "NONE"), Some(BodyPart::Head));
        assert_eq!(part_for_bone("left_arm", "NONE"), Some(BodyPart::LeftArm));
        assert_eq!(part_for_bone("mystery", "LEFT_ARM"), Some(BodyPart::LeftArm));
        assert_eq!(part_for_bone("mystery", "SHOULDER"), Some(BodyPart::Body));
        assert_eq!(part_for_bone("mystery", "NONE"), None);
        assert_eq!(part_for_bone("", ""), None);
        // A recognised bone wins over the descriptor's attachment.
        assert_eq!(part_for_bone("right_leg", "HEAD"), Some(BodyPart::RightLeg));
    }

    #[test]
    fn posed_head_quads_follow_the_entity_head_pose() {
        let dir = fake_path("head-pose");
        let _ = std::fs::remove_dir_all(&dir);
        let (gek, _texture) = write_model_set(&dir, 1);
        // A head-sized cube owned by a bone named "head".
        let geo = "{\"format_version\": \"1.12.0\", \"minecraft:geometry\": [{ \
            \"description\": {\"identifier\": \"geometry.t\", \"texture_width\": 16, \"texture_height\": 16}, \
            \"bones\": [{\"name\": \"head\", \"pivot\": [0, 24, 0], \"cubes\": [\
                {\"origin\": [-2, 24, -2], \"size\": [4, 4, 4], \"uv\": [0, 0]}]}] }]}";
        std::fs::write(dir.join("model.geo.json"), geo).unwrap();
        let mut models = ModelCache::default();
        let loaded = models.load(&gek, None).unwrap();

        let (rest, anchor) = pose_model(&loaded, 0.0, &ModelPoseInputs::default());
        assert_eq!(anchor, 0.0, "the rig replaces the fixed anchor");
        assert!(!rest.is_empty());
        // Every rest corner is the raw head cube with the fixed y scale: y 1.5..1.75.
        let y_range = rest
            .iter()
            .flat_map(|quad| quad.corners.iter())
            .fold((f32::MAX, f32::MIN), |(lo, hi), c| (lo.min(c[1]), hi.max(c[1])));
        assert!(
            (y_range.0 - 1.5 * PART_Y_SCALE).abs() < 1e-6
                && (y_range.1 - 1.75 * PART_Y_SCALE).abs() < 1e-6,
            "{y_range:?}"
        );

        // Pitch 90 about the neck: the head tips forward (-Z), top of the cube reaching -0.25.
        let (pitched, _) = pose_model(
            &loaded,
            0.0,
            &ModelPoseInputs {
                head_pitch: 90.0,
                ..Default::default()
            },
        );
        let z_min = pitched
            .iter()
            .flat_map(|quad| quad.corners.iter())
            .map(|c| c[2])
            .fold(f32::MAX, f32::min);
        assert!((z_min + 0.25).abs() < 1e-5, "{z_min}");
        // Yaw 90: the cube is symmetric in X/Z, so its X extent becomes the old Z extent.
        let (yawed, _) = pose_model(
            &loaded,
            0.0,
            &ModelPoseInputs {
                head_yaw: 90.0,
                ..Default::default()
            },
        );
        let x_extent = |quads: &[SceneQuad]| {
            let xs: Vec<f32> = quads.iter().flat_map(|q| q.corners.iter()).map(|c| c[0]).collect();
            xs.iter().fold(f32::MIN, |a, &b| a.max(b)) - xs.iter().fold(f32::MAX, |a, &b| a.min(b))
        };
        assert!((x_extent(&yawed) - 0.25).abs() < 1e-5);
        assert!((x_extent(&rest) - 0.25).abs() < 1e-5, "cube is square in X/Z");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn slim_arms_are_three_quarters_wide_and_the_query_reaches_molang() {
        let dir = fake_path("slim-arms");
        let _ = std::fs::remove_dir_all(&dir);
        let (gek, _texture) = write_model_set(&dir, 1);
        // Attach to the left arm and drive the pose from q.is_slim_model.
        let text = std::fs::read_to_string(&gek)
            .unwrap()
            .replace("\"HEAD\"", "\"LEFT_ARM\"");
        std::fs::write(&gek, text).unwrap();
        std::fs::write(
            dir.join("model.anim.json"),
            r#"{"format_version":"1.8.0","animations":{"main":{"loop":true,"animation_length":2.0,"bones":{"root":{"rotation":{"vector":[0,"q.is_slim_model * 90",0]}}}}}}"#,
        )
        .unwrap();
        let mut models = ModelCache::default();
        let loaded = models.load(&gek, None).unwrap();

        let pose = |slim: bool| {
            pose_model(
                &loaded,
                0.0,
                &ModelPoseInputs {
                    slim,
                    ..Default::default()
                },
            )
            .0
        };
        let width = |quads: &[SceneQuad]| {
            let xs: Vec<f32> = quads.iter().flat_map(|q| q.corners.iter()).map(|c| c[0]).collect();
            xs.iter().fold(f32::MIN, |a, &b| a.max(b)) - xs.iter().fold(f32::MAX, |a, &b| a.min(b))
        };
        let classic = pose(false);
        let slim = pose(true);
        assert!(!classic.is_empty() && !slim.is_empty());
        assert!(
            (width(&slim) / width(&classic) - SLIM_ARM_X_SCALE).abs() < 1e-4,
            "{} vs {}",
            width(&slim),
            width(&classic)
        );
        // The slim query is live in Molang: the slim pose yaws the bone 90 degrees.
        assert_ne!(classic[0].corners, slim[0].corners);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn flat_and_unmapped_paths_keep_their_old_placement() {
        // Flat headwear is still a head attachment with no posed model.
        let mut cache = TextureCache::default();
        let hat = fake_path("flat-hat.webp");
        cache.insert_test_texture(hat.clone(), tex(8, 8, 1));
        let snap = snapshot(vec![profile(
            SELF,
            vec![cosmetic(31, "hat", "lunar:cosmetics/hats/h.webp", hat.to_str(), false)],
        )]);
        let scene = build_test_scene(&snap, &mut cache);
        assert_eq!(scene.attachments.len(), 1);
        assert_eq!(scene.attachments[0].kind, RenderKind::Head);
        assert!(scene.models.is_empty(), "no rig, no model quads");

        // A GeckoLib model whose bone maps to no part keeps the raw (y-scaled) quads; the
        // anchor stays the only placement, as before the rig.
        let dir = fake_path("no-rig-model");
        let _ = std::fs::remove_dir_all(&dir);
        let (gek, _texture) = write_model_set(&dir, 1);
        let text = std::fs::read_to_string(&gek)
            .unwrap()
            .replace("\"HEAD\"", "\"NONE\"");
        std::fs::write(&gek, text).unwrap();
        let geo = std::fs::read_to_string(dir.join("model.geo.json"))
            .unwrap()
            .replace("\"name\": \"root\"", "\"name\": \"mystery\"");
        std::fs::write(dir.join("model.geo.json"), geo).unwrap();
        let mut models = ModelCache::default();
        let loaded = models.load(&gek, None).unwrap();
        let (quads, anchor) = pose_model(&loaded, 0.0, &ModelPoseInputs::default());
        assert!(!quads.is_empty());
        assert!(anchor.abs() < 1e-6, "NONE has no part nudge: {anchor}");
        let mut ctx = MolangContext::new();
        let anim = loaded.anims.animations.get("main").unwrap();
        let posed = gecko::evaluate_pose(&loaded.model, Some(anim), 0.0, &mut ctx).unwrap();
        let raw: Vec<[[f32; 3]; 4]> = posed
            .cubes
            .iter()
            .flat_map(|cube| cube.quads.iter().map(|quad| quad.corners))
            .collect();
        assert_eq!(quads.len(), raw.len());
        for (quad, raw) in quads.iter().zip(&raw) {
            for corner in 0..4 {
                for axis in 0..3 {
                    let expected = if axis == 1 {
                        raw[corner][axis] * PART_Y_SCALE
                    } else {
                        raw[corner][axis]
                    };
                    assert!((quad.corners[corner][axis] - expected).abs() < 1e-6);
                }
            }
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn gecko_cosmetic_becomes_a_posed_model_attachment() {
        let dir = fake_path("gecko-model");
        let _ = std::fs::remove_dir_all(&dir);
        let (gek, texture) = write_model_set(&dir, 1);
        let snap = snapshot(vec![profile(
            SELF,
            vec![cosmetic(
                500,
                "hat",
                "lunar:cosmetics/models/gek/t/model.gek.json",
                gek.to_str(),
                true,
            )],
        )]);
        let mut cache = TextureCache::default();
        cache.insert_test_texture(texture.clone(), tex(16, 16, 1));
        let mut models = ModelCache::default();
        let scene = build_scene(&snap, &mut cache, &mut models, 1.0);

        assert_eq!(scene.models.len(), 1, "one posed model");
        let model = &scene.models[0];
        assert_eq!(model.slot, 0);
        assert_eq!(model.quads.len(), 6, "one cube -> six quads");
        // HEAD adds Lunar's 0.0 part offset; the posed model already carries the
        // player-space head pivot (Bedrock cube origins are absolute).
        assert!(model.anchor_y.abs() < 1e-6, "{}", model.anchor_y);
        assert_eq!(scene.textures.len(), 1);
        assert_eq!(model.texture_slot, scene.textures[0].slot);
        assert_eq!(scene.attachments.len(), 1);
        let att = &scene.attachments[0];
        assert_eq!(att.kind, RenderKind::Model);
        assert_eq!(att.model_slot, 0);
        assert_eq!(att.texture_slot, model.texture_slot);
        assert_eq!(att.player_uuid, SELF);
        // Every quad carries normalized UVs and finite corners.
        for quad in &model.quads {
            for uv in quad.uv {
                assert!((0.0..=1.0).contains(&uv[0]) && (0.0..=1.0).contains(&uv[1]));
            }
            assert!(quad.corners.iter().flatten().all(|v| v.is_finite()));
        }
        // Republishing at the same time keeps the revision stable.
        let state = Mutex::new(RenderSceneState::default());
        update_render_scene(&state, Some(&snap), &mut cache, &mut models, 1.0);
        assert_eq!(state.lock().unwrap().revision, 1);
        update_render_scene(&state, Some(&snap), &mut cache, &mut models, 1.0);
        assert_eq!(state.lock().unwrap().revision, 1);
        // A different pose time changes the signature and bumps the revision.
        update_render_scene(&state, Some(&snap), &mut cache, &mut models, 1.5);
        assert_eq!(state.lock().unwrap().revision, 2);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn oversized_pose_is_dropped_before_it_reaches_the_renderer() {
        let dir = fake_path("gecko-oversized");
        let _ = std::fs::remove_dir_all(&dir);
        let (gek, texture) = write_model_set(&dir, 1);
        // A broken bone pivot or a runaway animation value: the cube sits 4000 units out
        // (250 blocks). Emitted as-is, one such corner rasterizes as a screen-filling polygon.
        let geo = "{\"format_version\": \"1.12.0\", \"minecraft:geometry\": [{ \
            \"description\": {\"identifier\": \"geometry.t\", \"texture_width\": 16, \"texture_height\": 16}, \
            \"bones\": [{\"name\": \"root\", \"cubes\": [{\"origin\": [4000, 0, 0], \"size\": [2, 2, 2], \"uv\": [0, 0]}]}] }]}";
        std::fs::write(dir.join("model.geo.json"), geo).unwrap();
        let snap = snapshot(vec![profile(
            SELF,
            vec![cosmetic(
                600,
                "hat",
                "lunar:cosmetics/models/gek/t/model.gek.json",
                gek.to_str(),
                true,
            )],
        )]);
        let mut cache = TextureCache::default();
        cache.insert_test_texture(texture, tex(16, 16, 1));
        let mut models = ModelCache::default();
        let scene = build_scene(&snap, &mut cache, &mut models, 0.0);
        assert!(scene.models.is_empty(), "oversized pose is not registered");
        assert!(
            scene.attachments.is_empty(),
            "no attachment for an unresolved model"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn arm_attached_models_get_the_verified_x_scale() {
        let dir = fake_path("gecko-arm");
        let _ = std::fs::remove_dir_all(&dir);
        let (gek, texture) = write_model_set(&dir, 1);
        let arm_gek = dir.join("arm.gek.json");
        let text = std::fs::read_to_string(&gek)
            .unwrap()
            .replace("\"HEAD\"", "\"LEFT_ARM\"");
        std::fs::write(&arm_gek, text).unwrap();
        let snap = snapshot(vec![
            profile(
                SELF,
                vec![cosmetic(1, "hat", "r", gek.to_str(), true)],
            ),
            profile(
                NEAR,
                vec![cosmetic(2, "hat", "r", arm_gek.to_str(), true)],
            ),
        ]);
        let mut cache = TextureCache::default();
        cache.insert_test_texture(texture, tex(16, 16, 1));
        let mut models = ModelCache::default();
        let scene = build_scene(&snap, &mut cache, &mut models, 0.0);
        assert_eq!(scene.models.len(), 2);
        let extent = |model: &SceneModel, axis: usize| -> f32 {
            model
                .quads
                .iter()
                .flat_map(|quad| quad.corners.iter())
                .map(|corner| corner[axis].abs())
                .fold(0.0f32, f32::max)
        };
        let head_x = extent(&scene.models[0], 0);
        let arm_x = extent(&scene.models[1], 0);
        assert!(head_x > 1.0e-4);
        assert!((arm_x / head_x - 0.998).abs() < 1e-5, "{arm_x} vs {head_x}");
        let head_y = extent(&scene.models[0], 1);
        let arm_y = extent(&scene.models[1], 1);
        assert!((arm_y / head_y - 1.0).abs() < 1e-5, "y scale applies to both");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn local_lunar_flame_hands_and_nightskies_load_when_present() {
        let Some(home) = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME"))
        else {
            return;
        };
        let lunar_root = PathBuf::from(home).join(".lunarclient");
        let cos = lunar_root.join("jit/assets/lunar-jit/cosmetics");
        let gek = cos.join("models/gek/suits/flame_hands/textures/flame_hands_purple.gek.json");
        let cloak = cos.join("cloaks/nightskies-green.webp");
        if !gek.is_file() || !cloak.is_file() {
            return;
        }
        let mut models = ModelCache::default();
        let model = models
            .load(&gek, Some(&lunar_root))
            .expect("flame_hands_purple loads");
        assert!(
            model
                .descriptor
                .model
                .ends_with("flame_hands/flame_hands.geo.json"),
            "{}",
            model.descriptor.model
        );
        let mut cache = TextureCache::default();
        let tex = cache.load(&cloak).expect("nightskies-green decodes");
        assert_eq!((tex.width, tex.height, tex.frames), (704, 544, 12));
    }

    #[test]
    fn large_models_and_many_models_are_not_capped() {
        let dir = fake_path("gecko-caps");
        let _ = std::fs::remove_dir_all(&dir);
        // 171 cubes = 1026 quads; all quads survive (the old 1024 cap is gone).
        let (gek, texture) = write_model_set(&dir.join("big"), 171);
        let mut cache = TextureCache::default();
        cache.insert_test_texture(texture, tex(16, 16, 1));
        let mut models = ModelCache::default();
        let scene = build_scene(
            &snapshot(vec![profile(
                SELF,
                vec![cosmetic(1, "hat", "r", gek.to_str(), true)],
            )]),
            &mut cache,
            &mut models,
            0.0,
        );
        assert_eq!(scene.models.len(), 1);
        assert_eq!(scene.models[0].quads.len(), 1026);

        // 20 distinct descriptors: all survive (the old 16-model cap is gone).
        let mut cosmetics = Vec::new();
        let mut cache = TextureCache::default();
        for i in 0..20 {
            let (gek, texture) = write_model_set(&dir.join(format!("m{i}")), 1);
            cache.insert_test_texture(texture, tex(16, 16, 1));
            cosmetics.push(cosmetic(
                i as i64 + 1,
                "hat",
                "r",
                gek.to_str(),
                true,
            ));
        }
        let mut models = ModelCache::default();
        let scene = build_scene(
            &snapshot(vec![profile(SELF, cosmetics)]),
            &mut cache,
            &mut models,
            0.0,
        );
        assert_eq!(scene.models.len(), 20);
        assert_eq!(scene.attachments.len(), 20);
        for att in &scene.attachments {
            assert!((att.model_slot as usize) < scene.models.len());
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn unreadable_gecko_model_is_negatively_cached() {
        let dir = fake_path("gecko-missing");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let gek = dir.join("broken.gek.json");
        std::fs::write(&gek, "{not json").unwrap();
        let snap = snapshot(vec![profile(
            SELF,
            vec![cosmetic(9, "hat", "r", gek.to_str(), true)],
        )]);
        let mut cache = TextureCache::default();
        let mut models = ModelCache::default();
        let scene = build_scene(&snap, &mut cache, &mut models, 0.0);
        assert!(scene.models.is_empty());
        assert_eq!(models.len(), 1);
        assert!(!models.is_empty());
        let _ = build_scene(&snap, &mut cache, &mut models, 0.0);
        assert_eq!(models.len(), 1, "second attempt hits the negative cache");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Writes a two-bone rig (root cube + arm cube) with an optional `model.vw` weight
    /// stream and returns the `.gek.json` path plus the texture path.
    fn write_rigged_model_set(dir: &Path, weights: Option<&str>) -> (PathBuf, PathBuf) {
        std::fs::create_dir_all(dir).unwrap();
        let geo = r#"{"format_version": "1.12.0", "minecraft:geometry": [{
            "description": {"identifier": "geometry.rig", "texture_width": 16, "texture_height": 16},
            "bones": [
                {"name": "root", "pivot": [0, 0, 0], "cubes": [
                    {"origin": [0, 0, 0], "size": [2, 2, 2], "uv": [0, 0]}]},
                {"name": "arm", "parent": "root", "pivot": [0, 0, 0], "cubes": [
                    {"origin": [4, 0, 0], "size": [2, 2, 2], "uv": [0, 0]}]}
            ]}]}"#;
        let anim = r#"{"format_version": "1.8.0", "animations": {
            "main": {"loop": true, "animation_length": 2.0, "bones": {
                "arm": {"rotation": {"vector": [0, "q.anim_time * 45", 0]}}}}}}"#;
        let texture = dir.join("model.webp");
        let gek = "{\"type\": \"backpack\", \"attached_bone\": \"BODY\", \
            \"model\": \"lunar:cosmetics/models/gek/rig/model.geo.json\", \
            \"texture\": \"lunar:cosmetics/models/gek/rig/model.webp\", \
            \"animation\": \"lunar:cosmetics/models/gek/rig/model.anim.json\", \
            \"state_machine\": {\"name\": \"single\", \"anim\": \"main\", \"transition_tick_length\": 0}}";
        std::fs::write(dir.join("model.geo.json"), geo).unwrap();
        std::fs::write(dir.join("model.anim.json"), anim).unwrap();
        std::fs::write(&texture, b"webp").unwrap();
        if let Some(weights) = weights {
            std::fs::write(dir.join("model.vw"), weights).unwrap();
        }
        let gek_path = dir.join("model.gek.json");
        std::fs::write(&gek_path, gek).unwrap();
        (gek_path, texture)
    }

    #[test]
    fn skinning_composes_with_the_pose_and_guards_bone_indices() {
        let rig = |name: &str, weights: Option<&str>| {
            let dir = fake_path(name);
            let _ = std::fs::remove_dir_all(&dir);
            let (gek, texture) = write_rigged_model_set(&dir, weights);
            let mut cache = TextureCache::default();
            cache.insert_test_texture(texture, tex(16, 16, 1));
            let snap = snapshot(vec![profile(
                SELF,
                vec![cosmetic(1, "backpack", "r", gek.to_str(), true)],
            )]);
            let mut models = ModelCache::default();
            let scene = build_scene(&snap, &mut cache, &mut models, 0.5);
            let _ = std::fs::remove_dir_all(&dir);
            scene
        };
        let plain = rig("skin-plain", None);
        assert_eq!(plain.models.len(), 1);
        assert_eq!(plain.models[0].quads.len(), 12, "two cubes -> 12 quads");

        // Weighted to its own bone: the skin matrix is the identity on top of the pose.
        let own = rig("skin-own", Some("v\nvw root 1\nv\nvw arm 1\n"));
        assert_eq!(own.models[0].quads.len(), plain.models[0].quads.len());
        for (a, b) in own.models[0].quads.iter().zip(&plain.models[0].quads) {
            for corner in 0..4 {
                for axis in 0..3 {
                    assert!(
                        (a.corners[corner][axis] - b.corners[corner][axis]).abs() < 1e-4,
                        "self influence moved the pose: {:?} vs {:?}",
                        a.corners,
                        b.corners
                    );
                }
            }
        }

        // Cross-weighted: the rotated arm now drives both cubes.
        let cross = rig("skin-cross", Some("v\nvw arm 1\nv\nvw root 1\n"));
        assert_eq!(cross.models[0].quads.len(), plain.models[0].quads.len());
        let mut moved = 0;
        for (a, b) in cross.models[0].quads.iter().zip(&plain.models[0].quads) {
            for corner in 0..4 {
                let distance = ((0..3)
                    .map(|axis| (a.corners[corner][axis] - b.corners[corner][axis]).powi(2))
                    .sum::<f32>())
                .sqrt();
                if distance > 1e-3 {
                    moved += 1;
                }
            }
        }
        assert!(moved > 0, "cross influences move the posed quads");

        // Unknown bone: the lane is dropped and the quad passes through unchanged.
        let ghost = rig("skin-ghost", Some("v\nvw ghost 1\n"));
        assert_eq!(ghost.models[0].quads.len(), plain.models[0].quads.len());
        for (a, b) in ghost.models[0].quads.iter().zip(&plain.models[0].quads) {
            assert_eq!(a.corners, b.corners);
        }
    }

    #[test]
    fn unweighted_models_keep_the_unskinned_path() {
        let dir = fake_path("skin-none");
        let _ = std::fs::remove_dir_all(&dir);
        let (gek, texture) = write_model_set(&dir, 2);
        let mut cache = TextureCache::default();
        cache.insert_test_texture(texture, tex(16, 16, 1));
        let snap = snapshot(vec![profile(
            SELF,
            vec![cosmetic(1, "hat", "r", gek.to_str(), true)],
        )]);
        let mut models = ModelCache::default();
        let scene = build_scene(&snap, &mut cache, &mut models, 0.0);
        assert_eq!(scene.models.len(), 1);
        assert_eq!(scene.models[0].quads.len(), 12, "two cubes -> 12 unskinned quads");
        let loaded = models.load(&gek, None).unwrap();
        assert!(loaded.skin.is_none(), "no weight stream -> unskinned path");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn cloth_atlas_detection() {
        assert_eq!(cloth_atlas(88, 68), Some(true));
        assert_eq!(cloth_atlas(176, 136), Some(true));
        assert_eq!(cloth_atlas(704, 544), Some(true));
        assert_eq!(cloth_atlas(64, 64), Some(false), "legacy cape atlas");
        assert_eq!(cloth_atlas(8, 8), None);
        assert_eq!(cloth_atlas(0, 0), None);
    }

    #[test]
    fn cloth_cloak_pushes_the_simulated_grid_and_steps_at_10ms() {
        let cloak = fake_path("cloth-atlas.webp");
        let mut cache = TextureCache::default();
        cache.insert_test_texture(cloak.clone(), tex(88, 68, 1));
        let snap = snapshot(vec![profile(
            SELF,
            vec![cosmetic(
                77,
                "cloak",
                "lunar:cosmetics/cloaks/cloth.webp",
                cloak.to_str(),
                false,
            )],
        )]);
        let mut models = ModelCache::default();
        // First build with time on the clock: the solver takes its first 10 ms steps.
        let first = build_scene(&snap, &mut cache, &mut models, 0.1);
        assert_eq!(first.attachments.len(), 1);
        assert_eq!(first.attachments[0].kind, RenderKind::Model, "cloth replaces the flat quad");
        assert_eq!(first.models.len(), 1);
        let model = &first.models[0];
        assert_eq!(model.quads.len(), 78, "six faces of the 5x8 grid");
        assert_eq!(model.quads.len() * 4, 312, "78 quads -> 312 grid corners");
        assert_eq!(
            cloth::CLOTH_COLS * cloth::CLOTH_ROWS,
            40,
            "the solver is the 5x8 grid"
        );
        assert!((model.anchor_y - CLOTH_ANCHOR_Y).abs() < 1e-6);
        assert!(model
            .quads
            .iter()
            .all(|quad| quad.corners.iter().flatten().all(|value| value.is_finite())));

        // One second later the fixed-step solver has run; the grid is still the same size.
        let second = build_scene(&snap, &mut cache, &mut models, 1.0);
        assert!(models.cloth_ticks() > 0);
        assert_eq!(second.models.len(), 1);
        assert_eq!(second.models[0].quads.len(), 78);
        // Same clock: no extra ticks.
        let ticks = models.cloth_ticks();
        let _ = build_scene(&snap, &mut cache, &mut models, 1.0);
        assert_eq!(models.cloth_ticks(), ticks);
        assert_eq!(CLOTH_STEP_MS, 10.0);
    }

    #[test]
    fn cloth_falls_back_to_the_flat_quad_without_an_atlas() {
        let plain = fake_path("plain-cloak.webp");
        let mut cache = TextureCache::default();
        cache.insert_test_texture(plain.clone(), tex(8, 8, 1));
        let snap = snapshot(vec![profile(
            SELF,
            vec![cosmetic(
                1,
                "cloak",
                "lunar:cosmetics/cloaks/plain.webp",
                plain.to_str(),
                false,
            )],
        )]);
        let mut models = ModelCache::default();
        let scene = build_scene(&snap, &mut cache, &mut models, 0.0);
        assert_eq!(scene.attachments.len(), 1);
        assert_eq!(scene.attachments[0].kind, RenderKind::Cloak);
        assert!(scene.models.is_empty());
        assert_eq!(models.cloth_ticks(), 0);
    }

    #[test]
    fn cloth_cost_is_bounded_per_build() {
        let mut cache = TextureCache::default();
        let mut users = Vec::new();
        for i in 0..40i64 {
            let path = fake_path(&format!("cloth-budget-{i}.webp"));
            cache.insert_test_texture(path.clone(), tex(88, 68, 1));
            users.push(profile(
                &format!("{:08x}-0000-0000-0000-000000000000", i + 1),
                vec![cosmetic(
                    i + 1,
                    "cloak",
                    "lunar:cosmetics/cloaks/budget.webp",
                    path.to_str(),
                    false,
                )],
            ));
        }
        let snap = snapshot(users);
        let mut models = ModelCache::default();
        let scene = build_scene(&snap, &mut cache, &mut models, 4.0);
        assert!(models.cloth_ticks() > 0);
        assert!(
            models.cloth_ticks() <= u64::from(CLOTH_TICK_BUDGET_PER_SCENE),
            "{} ticks over the {} budget",
            models.cloth_ticks(),
            CLOTH_TICK_BUDGET_PER_SCENE
        );
        assert_eq!(scene.attachments.len(), 40);
        assert!(!scene.models.is_empty());
        assert!(
            scene
                .attachments
                .iter()
                .any(|att| att.kind == RenderKind::Cloak),
            "attachments past the budget keep the static quad"
        );
    }

    #[test]
    fn degrees_wrap_into_the_half_open_turn() {
        assert_eq!(wrap_degrees(0.0), 0.0);
        assert_eq!(wrap_degrees(190.0), -170.0);
        assert_eq!(wrap_degrees(-190.0), 170.0);
        assert_eq!(wrap_degrees(180.0), -180.0);
        assert_eq!(wrap_degrees(-180.0), -180.0);
        assert_eq!(wrap_degrees(370.0), 10.0);
        assert_eq!(wrap_degrees(360.0), 0.0);
        // Broken reads are the rest pose, never a NaN matrix.
        assert_eq!(wrap_degrees(f32::NAN), 0.0);
        assert_eq!(wrap_degrees(f32::INFINITY), 0.0);
        assert_eq!(wrap_degrees(f32::NEG_INFINITY), 0.0);
    }

    #[test]
    fn net_head_yaw_is_head_minus_body_wrapped() {
        assert_eq!(net_head_yaw(0.0, 0.0), 0.0);
        assert_eq!(net_head_yaw(190.0, 0.0), -170.0);
        assert_eq!(net_head_yaw(0.0, 190.0), 170.0);
        assert_eq!(net_head_yaw(350.0, 10.0), -20.0);
        assert_eq!(net_head_yaw(f32::NAN, 0.0), 0.0);
    }

    #[test]
    fn entity_inputs_sanitize_and_default_to_the_rest_pose() {
        assert_eq!(
            ModelPoseInputs::default(),
            ModelPoseInputs {
                head_yaw: 0.0,
                head_pitch: 0.0,
                slim: false
            }
        );
        assert_eq!(
            ModelPoseInputs::from_entity(f32::NAN, f32::INFINITY, true),
            ModelPoseInputs {
                head_yaw: 0.0,
                head_pitch: 0.0,
                slim: true
            },
            "non-finite reads fall back to the rest pose, slim survives"
        );
        assert_eq!(
            ModelPoseInputs::from_entity(270.0, 120.0, false),
            ModelPoseInputs {
                head_yaw: -90.0,
                head_pitch: MAX_HEAD_PITCH,
                slim: false
            }
        );
        assert_eq!(
            ModelPoseInputs::from_entity(90.0, -120.0, false).head_pitch,
            -MAX_HEAD_PITCH
        );
    }

    #[test]
    fn pose_frame_records_normalizes_and_fails_soft() {
        let mut frame = EntityPoseFrame::default();
        assert_eq!(frame.frame(), 0);
        assert!(frame.is_empty());
        assert_eq!(
            frame.inputs_for(SELF),
            ModelPoseInputs::default(),
            "unknown uuid is the rest pose"
        );

        let pose = ModelPoseInputs {
            head_yaw: 45.0,
            head_pitch: 20.0,
            slim: true,
        };
        // Keys are canonical: an uppercase UUID reads back under its lowercase form.
        assert!(frame.record(&SELF.to_uppercase(), pose));
        assert_eq!(frame.inputs_for(SELF), pose);
        assert_eq!(frame.len(), 1);

        // A broken value is stored sanitized, never as NaN.
        assert!(frame.record(SELF, ModelPoseInputs {
            head_yaw: f32::NAN,
            head_pitch: f32::NAN,
            slim: false,
        }));
        assert_eq!(frame.inputs_for(SELF), ModelPoseInputs::default());
        // Empty identity is rejected outright.
        assert!(!frame.record("   ", pose));
        assert_eq!(frame.len(), 1);
    }

    #[test]
    fn pose_frame_is_bounded_and_resets_each_frame() {
        let mut frame = EntityPoseFrame::default();
        frame.begin_frame(1);
        for i in 0..(MAX_ENTITY_POSES + 10) {
            frame.record(
                &format!("player-{i}"),
                ModelPoseInputs {
                    head_yaw: i as f32,
                    ..Default::default()
                },
            );
        }
        assert_eq!(frame.len(), MAX_ENTITY_POSES, "past the ceiling is dropped");
        assert_eq!(
            frame.inputs_for(&format!("player-{}", MAX_ENTITY_POSES + 9)),
            ModelPoseInputs::default(),
            "an entry past the ceiling falls back to the rest pose"
        );
        // An existing entry still updates at the ceiling.
        assert!(frame.record("player-0", ModelPoseInputs {
            head_pitch: 30.0,
            ..Default::default()
        }));
        assert_eq!(frame.inputs_for("player-0").head_pitch, 30.0);

        frame.begin_frame(2);
        assert!(frame.is_empty(), "a new frame clears the map");
        assert_eq!(
            frame.inputs_for("player-0"),
            ModelPoseInputs::default()
        );
        // Re-entering the same frame keeps the entries.
        frame.record("player-0", ModelPoseInputs {
            head_yaw: 10.0,
            ..Default::default()
        });
        frame.begin_frame(2);
        assert_eq!(frame.len(), 1);
    }

    #[test]
    fn pose_key_quantizes_to_sixteenths_of_a_degree() {
        let a = PoseKey::from(ModelPoseInputs {
            head_yaw: 30.0,
            head_pitch: 10.0,
            slim: false,
        });
        let same = PoseKey::from(ModelPoseInputs {
            head_yaw: 30.01,
            head_pitch: 10.01,
            slim: false,
        });
        let different = PoseKey::from(ModelPoseInputs {
            head_yaw: 30.5,
            head_pitch: 10.0,
            slim: false,
        });
        let slim = PoseKey::from(ModelPoseInputs {
            head_yaw: 30.0,
            head_pitch: 10.0,
            slim: true,
        });
        assert_eq!(a, same);
        assert_ne!(a, different);
        assert_ne!(a, slim);
    }

    #[test]
    fn live_pose_changes_the_posed_model_and_the_published_revision() {
        let dir = fake_path("live-pose");
        let _ = std::fs::remove_dir_all(&dir);
        let (gek, texture) = write_model_set(&dir, 1);
        let snap = snapshot(vec![profile(
            SELF,
            vec![cosmetic(
                1,
                "hat",
                "lunar:cosmetics/models/gek/t/model.gek.json",
                gek.to_str(),
                true,
            )],
        )]);
        let mut cache = TextureCache::default();
        cache.insert_test_texture(texture, tex(16, 16, 1));
        let mut models = ModelCache::default();
        let rest = build_scene(&snap, &mut cache, &mut models, 0.0);
        assert_eq!(rest.models.len(), 1);

        // Record a live head pose for the player, then publish: the posed quads move and
        // the revision advances because the scene signature carries the geometry.
        let state = Mutex::new(RenderSceneState::default());
        state.lock().unwrap().begin_pose_frame(1);
        assert!(state.lock().unwrap().record_entity_pose(
            SELF,
            ModelPoseInputs {
                head_yaw: 90.0,
                head_pitch: 45.0,
                slim: true,
            },
        ));
        update_render_scene(&state, Some(&snap), &mut cache, &mut models, 0.0);
        let published = state.lock().unwrap().clone();
        assert_eq!(published.revision, 1);
        assert_eq!(published.pose_entries(), 1);
        assert_ne!(
            published.scene.models[0].quads, rest.models[0].quads,
            "the live pose reaches pose_model"
        );

        // Same pose, same time: no revision bump.
        update_render_scene(&state, Some(&snap), &mut cache, &mut models, 0.0);
        assert_eq!(state.lock().unwrap().revision, 1);

        // A new pose for the same model makes a second variant rather than reusing the first.
        state.lock().unwrap().record_entity_pose(
            SELF,
            ModelPoseInputs {
                head_yaw: -90.0,
                ..Default::default()
            },
        );
        update_render_scene(&state, Some(&snap), &mut cache, &mut models, 0.0);
        let republished = state.lock().unwrap().clone();
        assert_eq!(republished.revision, 2);
        assert_ne!(
            republished.scene.models[0].quads, published.scene.models[0].quads
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn players_sharing_a_model_share_a_variant_only_when_their_poses_match() {
        let dir = fake_path("pose-variants");
        let _ = std::fs::remove_dir_all(&dir);
        let (gek, texture) = write_model_set(&dir, 1);
        let snap = snapshot(vec![
            profile(
                SELF,
                vec![cosmetic(1, "hat", "r", gek.to_str(), true)],
            ),
            profile(
                NEAR,
                vec![cosmetic(2, "hat", "r", gek.to_str(), true)],
            ),
        ]);
        let mut cache = TextureCache::default();
        cache.insert_test_texture(texture, tex(16, 16, 1));
        let mut models = ModelCache::default();

        let mut same = EntityPoseFrame::default();
        same.begin_frame(1);
        same.record(
            SELF,
            ModelPoseInputs {
                head_yaw: 30.0,
                ..Default::default()
            },
        );
        same.record(
            NEAR,
            ModelPoseInputs {
                head_yaw: 30.01,
                ..Default::default()
            },
        );
        let shared =
            build_scene_with_poses(&snap, &mut cache, &mut models, 0.0, &same);
        assert_eq!(shared.models.len(), 1, "quantized-equal poses share one upload");
        assert_eq!(shared.attachments.len(), 2);
        assert_eq!(shared.attachments[0].model_slot, shared.attachments[1].model_slot);

        let mut different = EntityPoseFrame::default();
        different.begin_frame(1);
        different.record(
            SELF,
            ModelPoseInputs {
                head_yaw: 30.0,
                ..Default::default()
            },
        );
        different.record(
            NEAR,
            ModelPoseInputs {
                head_yaw: -60.0,
                ..Default::default()
            },
        );
        let split =
            build_scene_with_poses(&snap, &mut cache, &mut models, 0.0, &different);
        assert_eq!(split.models.len(), 2, "distinct poses get distinct uploads");
        assert_eq!(split.attachments.len(), 2);
        assert_ne!(split.attachments[0].model_slot, split.attachments[1].model_slot);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn state_machine_plan_selects_and_eases_transitions() {
        let mut ctx = MolangContext::new();
        let movement_anims = gecko::parse_anim(
            r#"{"animations":{
                "idle":{"loop":true,"animation_length":1.0},
                "walk":{"loop":true,"animation_length":1.0}}}"#,
        )
        .unwrap();
        let movement = gecko::parse_gek(
            r#"{"state_machine":{"name":"simple_movement",
                "idle_anim":"idle","move_anim":"walk","transition_tick_length":10}}"#,
        )
        .unwrap();
        let idle = animation_plan(
            &movement,
            &movement_anims,
            SelectionInputs {
                speed: 0.0,
                attack_age: None,
            },
            1.0,
            &mut ctx,
        )
        .unwrap();
        assert_eq!(idle.layers.len(), 1);
        assert_eq!(idle.layers[0].anim, "idle");
        let walk = animation_plan(
            &movement,
            &movement_anims,
            SelectionInputs {
                speed: 1.0,
                attack_age: None,
            },
            1.0,
            &mut ctx,
        )
        .unwrap();
        assert_eq!(walk.layers[0].anim, "walk");

        let chain_anims = gecko::parse_anim(
            r#"{"animations":{
                "a":{"loop":true,"animation_length":1.0},
                "b":{"loop":true,"animation_length":1.0}}}"#,
        )
        .unwrap();
        let chain = gecko::parse_gek(
            r#"{"state_machine":{"name":"molang","controllers":[
                {"states":[{"anim":"a","plays_when":"1"}]},
                {"states":[{"anim":"b","plays_when":"1","transition_easing":"easeInQuad"}]}]}}"#,
        )
        .unwrap();
        // wait 0..0.5, a 0.5..1.5, wait 1.5..2.0, b 2.0..3.0: at 1.75 progress is 0.5.
        let plan = animation_plan(
            &chain,
            &chain_anims,
            SelectionInputs::default(),
            1.75,
            &mut ctx,
        )
        .unwrap();
        assert_eq!(plan.layers.len(), 2);
        let total: f32 = plan.layers.iter().map(|layer| layer.weight).sum();
        assert!((total - 1.0).abs() < 1e-5);
        let b = plan.layers.iter().find(|layer| layer.anim == "b").unwrap();
        assert!(
            (b.weight - 0.25).abs() < 1e-5,
            "easeInQuad(0.5) = 0.25, got {}",
            b.weight
        );
        let a = plan.layers.iter().find(|layer| layer.anim == "a").unwrap();
        assert!((a.weight - 0.75).abs() < 1e-5);
        assert_eq!(plan.easing, EasingType::EaseInQuad);
        assert!((plan.transition - 0.25).abs() < 1e-5);

        // No state machine: the old animation_at path stays.
        let plain = gecko::parse_gek(r#"{"default_anim":"main"}"#).unwrap();
        assert!(
            animation_plan(&plain, &chain_anims, SelectionInputs::default(), 0.0, &mut ctx)
                .is_none()
        );
    }
}
