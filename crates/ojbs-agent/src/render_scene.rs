//! Worker-side scene building for in-world cosmetics and the decoded-texture cache.
//!
//! The background appearance worker runs this after every appearance publish: it selects
//! renderable equipped cosmetics (phase 1: flat `cloak` and `dragon_wings` textures that
//! resolved to local `.webp` assets), decodes each unique asset once through
//! [`ojbs_render::load_texture`] (mcmeta strips become animation frames), and publishes an
//! immutable [`RenderScene`] under a monotonically increasing revision. The render thread
//! notices the revision change, pushes the full scene to `OjbsWorld` through `Boot`, and
//! never touches the filesystem or the decoder.
//!
//! All scene selection, caching, eviction and signature logic is pure and unit-tested
//! (no JNI, no network); only [`TextureCache::load`] touches disk.

use std::collections::{BTreeMap, HashMap, VecDeque};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use ojbs_core::cosmetics::{normalize_uuid, AppearanceSnapshot, ResolvedCosmetic};

/// Maximum number of distinct decoded textures in one published scene.
pub const MAX_SCENE_TEXTURES: usize = 24;
/// Maximum number of player attachments in one published scene.
pub const MAX_SCENE_ATTACHMENTS: usize = 64;
/// Maximum animation frames uploaded per texture (first N frames of an mcmeta strip).
pub const MAX_UPLOAD_FRAMES: usize = 64;
/// Per-texture RGBA budget (16 MiB = 4 Mpx). Larger assets are skipped, never truncated.
pub const MAX_TEXTURE_PIXEL_BYTES: usize = 16 * 1024 * 1024;
/// Total decoded RGBA budget kept by the worker's cache.
pub const MAX_CACHE_BYTES: usize = 64 * 1024 * 1024;
/// Maximum number of cache entries (decoded + negative entries).
pub const MAX_CACHE_ENTRIES: usize = 64;
/// Ceiling applied to a texture's `.mcmeta` frametime (ticks).
pub const MAX_FRAMETIME_TICKS: u32 = 1000;

/// How a rendered attachment is placed on the player model.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RenderKind {
    Cloak,
    Wings,
}

impl RenderKind {
    /// Wire token shared with `OjbsWorld.addAttachment` and the render-thread push.
    pub fn as_str(self) -> &'static str {
        match self {
            RenderKind::Cloak => "cloak",
            RenderKind::Wings => "wings",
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

/// One player -> texture binding.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SceneAttachment {
    pub player_uuid: String,
    pub kind: RenderKind,
    pub texture_slot: u32,
    pub cosmetic_id: i64,
}

/// Immutable render scene published by the worker.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RenderScene {
    pub textures: Vec<SceneTexture>,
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
    let count = texture.frames.len().min(MAX_UPLOAD_FRAMES);
    let frame_width = width as usize;
    let frame_height = height as usize;
    let frame_bytes = frame_width
        .checked_mul(frame_height)
        .and_then(|n| n.checked_mul(4))
        .ok_or_else(|| "frame byte size overflow".to_string())?;
    let total_bytes = frame_bytes
        .checked_mul(count)
        .ok_or_else(|| "texture byte size overflow".to_string())?;
    if total_bytes > MAX_TEXTURE_PIXEL_BYTES {
        return Err(format!(
            "texture too large to upload ({total_bytes} bytes over {MAX_TEXTURE_PIXEL_BYTES})"
        ));
    }
    let mut pixels = Vec::with_capacity(total_bytes);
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

enum CacheEntry {
    Ready(DecodedTexture),
    Failed,
}

/// Bounded worker-thread texture cache with negative caching for unreadable assets.
pub struct TextureCache {
    entries: HashMap<PathBuf, CacheEntry>,
    order: VecDeque<PathBuf>,
    total_bytes: usize,
}

impl Default for TextureCache {
    fn default() -> Self {
        Self {
            entries: HashMap::new(),
            order: VecDeque::new(),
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
        self.order.push_back(path.clone());
        self.entries.insert(path, CacheEntry::Ready(tex));
        self.evict();
    }

    fn insert_failed(&mut self, path: PathBuf) {
        self.order.push_back(path.clone());
        self.entries.insert(path, CacheEntry::Failed);
        self.evict();
    }

    fn evict(&mut self) {
        while self.total_bytes > MAX_CACHE_BYTES || self.entries.len() > MAX_CACHE_ENTRIES {
            let Some(oldest) = self.order.pop_front() else {
                break;
            };
            if let Some(CacheEntry::Ready(tex)) = self.entries.remove(&oldest) {
                self.total_bytes = self.total_bytes.saturating_sub(tex.pixels.len());
            }
        }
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

fn is_webp(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("webp"))
}

/// Phase-1 renderable categories and a guard against geckolib/OBJ entries that happen to
/// carry a `.webp` texture path.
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
        .unwrap_or_else(|| cosmetic.category.trim());
    match category {
        "cloak" => Some(RenderKind::Cloak),
        "dragon_wings" => Some(RenderKind::Wings),
        _ => None,
    }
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
        let uuid = normalize_uuid(&user.uuid).unwrap_or_else(|| key.to_ascii_lowercase());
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
    candidates.truncate(MAX_SCENE_ATTACHMENTS);
    candidates
}

fn build_scene(snapshot: &AppearanceSnapshot, cache: &mut TextureCache) -> RenderScene {
    let candidates = collect_candidates(snapshot);
    let mut path_slots: BTreeMap<PathBuf, u32> = BTreeMap::new();
    let mut decoded: HashMap<PathBuf, DecodedTexture> = HashMap::new();
    let mut attachments: Vec<SceneAttachment> = Vec::new();
    for candidate in candidates {
        let slot = if let Some(&slot) = path_slots.get(&candidate.path) {
            slot
        } else {
            if path_slots.len() >= MAX_SCENE_TEXTURES {
                continue;
            }
            let Some(tex) = cache.load(&candidate.path) else {
                continue;
            };
            let slot = path_slots.len() as u32;
            path_slots.insert(candidate.path.clone(), slot);
            decoded.insert(candidate.path.clone(), tex);
            slot
        };
        attachments.push(SceneAttachment {
            player_uuid: candidate.uuid,
            kind: candidate.kind,
            texture_slot: slot,
            cosmetic_id: candidate.cosmetic_id,
        });
    }
    let mut textures: Vec<Option<SceneTexture>> = vec![None; path_slots.len()];
    for (path, slot) in &path_slots {
        let Some(tex) = decoded.get(path) else {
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
    let textures = textures.into_iter().flatten().collect();
    RenderScene {
        textures,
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
    for att in &scene.attachments {
        let _ = write!(
            sig,
            "A{}:{}:{}:{};",
            att.player_uuid,
            att.kind.as_str(),
            att.texture_slot,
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
) {
    let scene = match snapshot {
        Some(snapshot) => build_scene(snapshot, cache),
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
        update_render_scene(&state, Some(&snap), &mut cache);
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
        update_render_scene(&state, Some(&snap), &mut cache);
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
        update_render_scene(&state, Some(&snap2), &mut cache);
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
        let scene = build_scene(&snap, &mut cache);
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
        update_render_scene(&state, Some(&snap), &mut cache);
        assert_eq!(state.lock().unwrap().revision, 0, "empty scene keeps initial revision");
        assert_eq!(cache.len(), 1);
        assert!(!cache.is_empty());
        let len_before = cache.len();
        update_render_scene(&state, Some(&snap), &mut cache);
        assert_eq!(cache.len(), len_before, "second attempt hits the negative cache");
        assert_eq!(state.lock().unwrap().revision, 0);
    }

    #[test]
    fn attachment_and_texture_caps_hold() {
        let mut users = Vec::new();
        let mut cache = TextureCache::default();
        for i in 0..(MAX_SCENE_TEXTURES as i64 + 6) {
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
        let snap = snapshot(users.clone());
        let scene = build_scene(&snap, &mut cache);
        // Distinct paths: the texture cap bounds the scene before the attachment cap.
        assert_eq!(scene.textures.len(), MAX_SCENE_TEXTURES);
        assert_eq!(scene.attachments.len(), MAX_SCENE_TEXTURES);
        for att in &scene.attachments {
            assert!((att.texture_slot as usize) < scene.textures.len());
        }
        for (i, tex) in scene.textures.iter().enumerate() {
            assert_eq!(tex.slot as usize, i, "slots are dense and ordered");
        }

        // Shared texture: every user attaches to the same slot and the attachment cap binds.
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
        let scene = build_scene(&snapshot(shared_users), &mut cache);
        assert_eq!(scene.textures.len(), 1);
        assert_eq!(scene.attachments.len(), MAX_SCENE_ATTACHMENTS);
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
        update_render_scene(&state, Some(&snap), &mut cache);
        assert_eq!(state.lock().unwrap().revision, 1);
        update_render_scene(&state, None, &mut cache);
        let cleared = state.lock().unwrap().clone();
        assert_eq!(cleared.revision, 2);
        assert!(cleared.scene.attachments.is_empty());
        assert!(cleared.scene.textures.is_empty());
        update_render_scene(&state, None, &mut cache);
        assert_eq!(state.lock().unwrap().revision, 2, "still empty: no extra revision");
    }

    #[test]
    fn cache_evicts_oldest_when_entry_cap_reached() {
        let mut cache = TextureCache::default();
        for i in 0..(MAX_CACHE_ENTRIES + 5) {
            cache.insert_test_texture(fake_path(&format!("evict-{i}.webp")), tex(1, 1, 1));
        }
        assert_eq!(cache.len(), MAX_CACHE_ENTRIES);
        assert_eq!(cache.cached_bytes(), MAX_CACHE_ENTRIES * 4);
    }
}
