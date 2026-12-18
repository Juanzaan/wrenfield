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
//! All scene selection, caching, eviction and signature logic is pure and unit-tested
//! (no JNI, no network); only [`TextureCache::load`] and [`ModelCache::load`] touch disk.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use ojbs_core::cosmetics::{normalize_uuid, AppearanceSnapshot, ResolvedCosmetic};
use ojbs_render::gecko::{self, AnimFile, GekDescriptor, GeoModel};
use ojbs_render::molang::MolangContext;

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
}

impl Default for RenderSceneState {
    fn default() -> Self {
        Self {
            revision: 0,
            scene: Arc::new(RenderScene::default()),
            signature: String::new(),
        }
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
}

fn load_gecko(gek_path: &Path, lunar_root: Option<&Path>) -> Option<LoadedModel> {
    let descriptor = gecko::load_gek(gek_path).ok()?;
    let model_path = resolve_model_asset(lunar_root, gek_path, &descriptor.model)?;
    let texture_path = resolve_model_asset(lunar_root, gek_path, &descriptor.texture)?;
    let anim_path = resolve_model_asset(lunar_root, gek_path, &descriptor.animation)?;
    let model = gecko::load_geo(&model_path).ok()?;
    let anims = gecko::load_anim(&anim_path).ok()?;
    Some(LoadedModel {
        descriptor,
        model,
        anims,
        texture_path,
    })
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

/// A posed corner is usable only when every component is finite and inside the extent cap.
fn corner_is_sane(corner: &[f32; 3]) -> bool {
    corner
        .iter()
        .all(|v| v.is_finite() && v.abs() <= MAX_MODEL_EXTENT_BLOCKS)
}

/// Pose one model at `time_seconds` and flatten it into bounded, textured quads.
fn pose_model(loaded: &LoadedModel, time_seconds: f32) -> Vec<SceneQuad> {
    let time = if time_seconds.is_finite() {
        time_seconds.max(0.0)
    } else {
        0.0
    };
    let mut ctx = MolangContext::new();
    ctx.set_query("life_time", time);
    ctx.set_query("is_in_gui", 0.0);
    let anim_name = loaded.descriptor.animation_at(&mut ctx);
    let anim = loaded
        .anims
        .animations
        .get(&anim_name)
        .or_else(|| loaded.anims.animations.get("main"));
    let Ok(posed) = gecko::evaluate_pose(&loaded.model, anim, time, &mut ctx) else {
        return Vec::new();
    };
    let tex_w = posed.texture_width.max(1.0);
    let tex_h = posed.texture_height.max(1.0);
    // Per-body-part scale from research/20 §2.4: y is fixed 1.035, x is 0.998 for the
    // arms only (the slim variant 0.499 needs ModelPlayer.smallArms, unreachable here).
    let attached = loaded.descriptor.attached_bone.trim().to_ascii_uppercase();
    let scale_x = match attached.as_str() {
        "LEFT_ARM" | "RIGHT_ARM" | "ARMS" => 0.998f32,
        _ => 1.0f32,
    };
    let scale_y = 1.035f32;
    let mut quads = Vec::new();
    for quad in posed.flatten_quads(usize::MAX) {
        let [u, v, w, h] = quad.uv;
        if !(u.is_finite() && v.is_finite() && w.is_finite() && h.is_finite()) {
            continue;
        }
        let u0 = u / tex_w;
        let v0 = v / tex_h;
        let u1 = (u + w) / tex_w;
        let v1 = (v + h) / tex_h;
        let mut corners = quad.corners;
        for corner in &mut corners {
            corner[0] *= scale_x;
            corner[1] *= scale_y;
        }
        if !corners.iter().all(corner_is_sane) {
            continue;
        }
        quads.push(SceneQuad {
            corners,
            uv: [[u0, v1], [u1, v1], [u1, v0], [u0, v0]],
        });
    }
    quads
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

fn build_scene(
    snapshot: &AppearanceSnapshot,
    cache: &mut TextureCache,
    models: &mut ModelCache,
    time_seconds: f32,
) -> RenderScene {
    let candidates = collect_candidates(snapshot);
    let model_candidates = collect_model_candidates(snapshot);
    let lunar_root = snapshot.lunar_root.as_deref().map(Path::new);
    let mut slots = TextureSlots::default();
    let mut attachments: Vec<SceneAttachment> = Vec::new();

    // Phase 1: flat cloak / wings quads.
    for candidate in candidates {
        let Some(slot) = slots.slot_for(&candidate.path, cache) else {
            continue;
        };
        attachments.push(SceneAttachment {
            player_uuid: candidate.uuid,
            kind: candidate.kind,
            texture_slot: slot,
            model_slot: 0,
            cosmetic_id: candidate.cosmetic_id,
        });
    }

    // Phase 2: posed GeckoLib models, one model slot per distinct descriptor.
    let mut model_list: Vec<SceneModel> = Vec::new();
    let mut model_slots: BTreeMap<PathBuf, u32> = BTreeMap::new();
    for candidate in model_candidates {
        let model_slot = match model_slots.get(&candidate.gek_path) {
            Some(&slot) => slot,
            None => {
                let Some(loaded) = models.load(&candidate.gek_path, lunar_root) else {
                    continue;
                };
                let Some(texture_slot) = slots.slot_for(&loaded.texture_path, cache) else {
                    continue;
                };
                let quads = pose_model(&loaded, time_seconds);
                if quads.is_empty() {
                    continue;
                }
                let slot = model_list.len() as u32;
                model_list.push(SceneModel {
                    slot,
                    texture_slot,
                    anchor_y: anchor_y(&loaded.descriptor),
                    quads,
                });
                model_slots.insert(candidate.gek_path.clone(), slot);
                slot
            }
        };
        let Some(model) = model_list.get(model_slot as usize) else {
            continue;
        };
        attachments.push(SceneAttachment {
            player_uuid: candidate.uuid,
            kind: RenderKind::Model,
            texture_slot: model.texture_slot,
            model_slot,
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
    let scene = match snapshot {
        Some(snapshot) => build_scene(snapshot, cache, models, time_seconds),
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
}
