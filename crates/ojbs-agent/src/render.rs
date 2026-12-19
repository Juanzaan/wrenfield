//! In-game Java 8 helper bridge (Option B frame hook).
//!
//! `java/ojbs-helper` compiles to Java 8 (major 52) class files checked into the repo; this
//! module embeds them, defines `ojbs.ingame.Boot` (and its nested `ByteLoader`) in the
//! application class loader, then lazily calls `Boot.init(helperBytes, screenBytes,
//! worldBytes)` and `Boot.onFrame(ave)` once per frame from the `ave.h()V` breakpoint (after
//! world + vanilla HUD + current screen render, immediately before `Display.update()` /
//! buffer swap).
//!
//! The helper classes live in the default package (Minecraft's obfuscated classes do) and are
//! defined in a dedicated child `ClassLoader` to avoid the signed 1.8.9 jar signer mismatch.
//! The callback host the patch rules call into (`ojbs/Hooks`) is the exception: transformed
//! vanilla classes are loaded by the game loader, which cannot see a child loader, so
//! [`ensure_callback_classes`] defines it in the loader of each class being patched.
//! Everything is exception-safe: failures log once and disable the frame hook, never throwing
//! into the game thread.
//!
//! In-world cosmetics ride the same breakpoint: the background appearance worker publishes a
//! [`RenderScene`](crate::render_scene::RenderScene) under a revision, and
//! [`push_world_scene`] mirrors it into `OjbsWorld` through the `Boot.setWorldTexture /
//! clearWorldAttachments / setWorldModel / addWorldAttachment` wrappers before
//! `Boot.onFrame` draws the frame. [`push_waypoints`] forwards the Apollo beams, borders,
//! block highlights and labels through `Boot.clearWaypoints / setBeam / setBorder /
//! setHighlight / setLabel` when that set changes. [`push_apollo_extras`] forwards the
//! remaining Apollo module families (holograms, markers, nametags, glow colours, limb masks,
//! entity overrides, height limit, TNT countdown, vignette, cooldowns, notifications,
//! titles, team roster) through their own `Boot` wrappers, one family per changed signature.
//! The Apollo team snapshot is also projected into [`team_marker_rows`] and pushed to
//! `Boot.setTeamMarkers` (-> `OjbsWorld.setTeamMarkers`) when its signature changes.

use jvmti_bindings::prelude::*;
use ojbs_core::apollo::TeamMember;
use ojbs_core::TeamMemberSnapshot;

use crate::apollo_modules::{ApolloRenderPush, NotificationPush};
use crate::render_scene::{RenderKind, RenderScene};

const BOOT_CLASS: &[u8] = include_bytes!("../../../java/ojbs-helper/out/ojbs/ingame/Boot.class");
const BOOT_BYTE_LOADER_CLASS: &[u8] =
    include_bytes!("../../../java/ojbs-helper/out/ojbs/ingame/Boot$ByteLoader.class");
const HELPER_CLASS: &[u8] = include_bytes!("../../../java/ojbs-helper/out/OjbsHelper.class");
const SCREEN_CLASS: &[u8] = include_bytes!("../../../java/ojbs-helper/out/OjbsScreen.class");
const WORLD_CLASS: &[u8] = include_bytes!("../../../java/ojbs-helper/out/OjbsWorld.class");
/// Callback host for the patch rules. A transformed vanilla class calls into it, so it must
/// live in the loader that loads the vanilla classes - never in `Boot.ByteLoader`.
const HOOKS_CLASS: &[u8] = include_bytes!("../../../java/ojbs-helper/out/ojbs/Hooks.class");

/// Internal names of every embedded helper class a transformed game class may reference
/// directly. Adding a callback host or bridge interface means adding it here and to
/// [`callback_classes`] in the same change.
pub const CALLBACK_CLASS_NAMES: &[&str] = &["ojbs/Hooks"];

/// Callback class files keyed by internal name, defined in the game's own loader by
/// [`ensure_callback_classes`]. `Hooks.class` deliberately has no dependency on the
/// `OjbsHelper` / `OjbsScreen` / `OjbsWorld` trio (asserted by the tests below), so the app
/// loader can define it without seeing the child `ByteLoader`.
fn callback_classes() -> [(&'static std::ffi::CStr, &'static [u8]); 1] {
    [(c"ojbs/Hooks", HOOKS_CLASS)]
}

/// Loaders that already carry the callback classes, held as global references so the
/// identity comparison in [`ensure_callback_classes`] stays valid. One entry per distinct
/// game loader, bounded by the number of loaders that load patched classes; the VM releases
/// them at exit.
static CALLBACK_LOADERS: std::sync::Mutex<Vec<usize>> = std::sync::Mutex::new(Vec::new());

/// Boot wrapper descriptors, shared by `init_helper` and the regression test that checks
/// them against the compiled `Boot.class`. A mismatch here silently disables the wrapper.
pub const CLEAR_WAYPOINTS_DESC: &str = "()Z";
pub const SET_BEAM_DESC: &str = "(IIIIZ)Z";
pub const SET_BORDER_DESC: &str = "(IIIII)Z";
pub const SET_HIGHLIGHT_DESC: &str = "(IIIIF)Z";
pub const SET_LABEL_DESC: &str = "(Ljava/lang/String;DDDI)Z";
/// `Boot.setTeamMarkers(String[])V` -> `OjbsWorld.setTeamMarkers(String[])V`.
pub const SET_TEAM_MARKERS_DESC: &str = "([Ljava/lang/String;)V";

/// Locker preview wrappers: the agent pushes projected quad rows and drains the preview
/// requests out of the shared edit ring (`preview|request` then the request payload; see
/// [`PreviewRequest`] for the two accepted payload forms).
pub const SET_PREVIEW_QUADS_DESC: &str = "([Ljava/lang/String;)Z";
pub const DRAIN_PREVIEW_EDITS_DESC: &str = "()[Ljava/lang/String;";
pub const GET_PREVIEW_QUADS_DESC: &str = "()[Ljava/lang/String;";
pub const GET_PREVIEW_REVISION_DESC: &str = "()I";

// Apollo module wrappers. Every one is optional: a helper build without it leaves the cached
// ID at 0 and that family is skipped once (see [`ApolloPushIds`]).
pub const SET_HOLOGRAMS_DESC: &str = "([Ljava/lang/String;)Z";
pub const SET_MARKERS_DESC: &str = "([Ljava/lang/String;)Z";
pub const SET_NAMETAGS_DESC: &str = "([Ljava/lang/String;)Z";
pub const SET_GLOW_COLORS_DESC: &str = "([Ljava/lang/String;)Z";
pub const SET_LIMB_MASKS_DESC: &str = "([Ljava/lang/String;)Z";
pub const SET_ENTITY_OVERRIDES_DESC: &str = "([Ljava/lang/String;)Z";
pub const SET_HEIGHT_LIMIT_DESC: &str = "(ILjava/lang/String;)Z";
pub const SET_TNT_COUNTDOWN_DESC: &str = "([Ljava/lang/String;)Z";
pub const SET_VIGNETTE_DESC: &str = "(FI)Z";
pub const SET_COOLDOWN_DESC: &str = "(Ljava/lang/String;JI)V";
pub const SET_NOTIFICATION_DESC: &str = "(Ljava/lang/String;Ljava/lang/String;J)V";
pub const SET_TITLE_DESC: &str = "(Ljava/lang/String;JF)V";
pub const SET_TEAM_MEMBERS_DESC: &str = "([Ljava/lang/String;)V";

/// Cached JNI handles for `ojbs.ingame.Boot`. Raw JNI pointers are stored as `usize` so the
/// agent struct stays `Send + Sync`. Cosmetics setter IDs and world-renderer wrapper IDs are
/// `0` when the embedded helper predates them (tolerated: the agent simply skips that push).
pub struct RenderHelper {
    boot: usize,
    on_frame: usize,
    on_entity_render: usize,
    set_hud_cosmetics: usize,
    set_cosmetics_panel: usize,
    world: WorldPushIds,
    apollo: ApolloPushIds,
    preview: PreviewPushIds,
}

impl RenderHelper {
    pub fn boot(&self) -> jni::jclass {
        self.boot as jni::jclass
    }

    pub fn on_frame(&self) -> jni::jmethodID {
        self.on_frame as jni::jmethodID
    }

    /// `Boot.onEntityRender(Object, double, double, double, float)`; null when the embedded
    /// helper build predates the entity hook.
    pub fn on_entity_render(&self) -> jni::jmethodID {
        self.on_entity_render as jni::jmethodID
    }

    pub fn set_hud_cosmetics(&self) -> jni::jmethodID {
        self.set_hud_cosmetics as jni::jmethodID
    }

    pub fn set_cosmetics_panel(&self) -> jni::jmethodID {
        self.set_cosmetics_panel as jni::jmethodID
    }

    /// Cached `OjbsWorld` wrapper IDs (every field `0` when the embedded helper predates it).
    pub fn world_ids(&self) -> WorldPushIds {
        self.world
    }

    /// Cached Apollo module wrapper IDs (every entry `0` when the embedded helper predates
    /// that setter).
    pub fn apollo_ids(&self) -> ApolloPushIds {
        self.apollo
    }

    /// Cached Locker preview wrapper IDs (both `0` when the embedded helper predates them).
    pub fn preview_ids(&self) -> PreviewPushIds {
        self.preview
    }
}

/// Cached `Boot` wrapper IDs for the Locker's 3D preview bridge. Raw JNI pointers stored as
/// `usize`; `0` means "wrapper not present in the embedded helper" and that half is skipped.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PreviewPushIds {
    /// `Boot.setPreviewQuads(String[])Z` (agent -> helper rows).
    pub set_quads: usize,
    /// `Boot.drainPreviewEdits()[Ljava/lang/String;` (helper ring -> agent requests).
    pub drain_edits: usize,
}

impl PreviewPushIds {
    pub fn supports_push(&self) -> bool {
        self.set_quads != 0
    }

    pub fn supports_drain(&self) -> bool {
        self.drain_edits != 0
    }
}

/// Cached `ojbs.ingame.Boot` wrapper method IDs for the in-world push. Raw JNI pointers are
/// stored as `usize`; `0` means "method not present in the embedded helper".
#[derive(Debug, Clone, Copy, Default)]
pub struct WorldPushIds {
    pub set_texture: usize,
    pub clear_attachments: usize,
    pub add_attachment: usize,
    pub set_model: usize,
    pub clear_waypoints: usize,
    pub set_beam: usize,
    pub set_border: usize,
    pub set_highlight: usize,
    pub set_label: usize,
    /// `Boot.setTeamMarkers([Ljava/lang/String;)V` (0 when the embedded Boot predates it).
    pub set_team_markers: usize,
}

impl WorldPushIds {
    /// Phase-1 scene path: textures, attachments and (optionally) posed models.
    pub fn supports_scene(&self) -> bool {
        self.set_texture != 0 && self.clear_attachments != 0 && self.add_attachment != 0
    }

    pub fn supports_models(&self) -> bool {
        self.set_model != 0
    }

    /// Waypoint pass: clear + every primitive setter.
    pub fn supports_waypoints(&self) -> bool {
        self.clear_waypoints != 0
            && self.set_beam != 0
            && self.set_border != 0
            && self.set_highlight != 0
            && self.set_label != 0
    }

    /// Team marker pass: the `setTeamMarkers` wrapper exists in the embedded Boot.
    pub fn supports_team_markers(&self) -> bool {
        self.set_team_markers != 0
    }
}

/// One Apollo module family bridged to the helper (one cached `Boot` wrapper each).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(usize)]
pub enum ApolloFamily {
    Holograms = 0,
    Markers,
    Nametags,
    Glow,
    Limb,
    EntityOverrides,
    HeightLimit,
    Tnt,
    Vignette,
    Cooldowns,
    Notifications,
    Title,
    TeamMembers,
}

impl ApolloFamily {
    /// Number of bridged families (one per cached setter).
    pub const COUNT: usize = 13;

    /// Every family, in contract-table order.
    pub const ALL: [ApolloFamily; Self::COUNT] = [
        ApolloFamily::Holograms,
        ApolloFamily::Markers,
        ApolloFamily::Nametags,
        ApolloFamily::Glow,
        ApolloFamily::Limb,
        ApolloFamily::EntityOverrides,
        ApolloFamily::HeightLimit,
        ApolloFamily::Tnt,
        ApolloFamily::Vignette,
        ApolloFamily::Cooldowns,
        ApolloFamily::Notifications,
        ApolloFamily::Title,
        ApolloFamily::TeamMembers,
    ];

    /// The `Boot` wrapper (name + descriptor) and the helper setter it forwards to. The
    /// wrapper is optional at runtime; the helper declaration is the real Java signature and
    /// is asserted against the embedded class files.
    pub fn contract(self) -> ApolloContract {
        match self {
            ApolloFamily::Holograms => contract(
                "setHolograms",
                SET_HOLOGRAMS_DESC,
                "OjbsWorld",
                "([Ljava/lang/String;)V",
            ),
            ApolloFamily::Markers => contract(
                "setMarkers",
                SET_MARKERS_DESC,
                "OjbsWorld",
                "([Ljava/lang/String;)V",
            ),
            ApolloFamily::Nametags => contract(
                "setNametags",
                SET_NAMETAGS_DESC,
                "OjbsWorld",
                "([Ljava/lang/String;)V",
            ),
            ApolloFamily::Glow => contract(
                "setGlowColors",
                SET_GLOW_COLORS_DESC,
                "OjbsWorld",
                "([Ljava/lang/String;)V",
            ),
            ApolloFamily::Limb => contract(
                "setLimbMasks",
                SET_LIMB_MASKS_DESC,
                "OjbsWorld",
                "([Ljava/lang/String;)V",
            ),
            ApolloFamily::EntityOverrides => contract(
                "setEntityOverrides",
                SET_ENTITY_OVERRIDES_DESC,
                "OjbsWorld",
                "([Ljava/lang/String;)V",
            ),
            ApolloFamily::HeightLimit => contract(
                "setHeightLimit",
                SET_HEIGHT_LIMIT_DESC,
                "OjbsWorld",
                "(ILjava/lang/String;)V",
            ),
            ApolloFamily::Tnt => contract(
                "setTntCountdown",
                SET_TNT_COUNTDOWN_DESC,
                "OjbsWorld",
                "([Ljava/lang/String;)V",
            ),
            ApolloFamily::Vignette => {
                contract("setVignette", SET_VIGNETTE_DESC, "OjbsWorld", "(FI)V")
            }
            ApolloFamily::Cooldowns => contract(
                "setCooldown",
                SET_COOLDOWN_DESC,
                "OjbsHelper",
                "(Ljava/lang/String;JI)V",
            ),
            ApolloFamily::Notifications => contract(
                "setNotification",
                SET_NOTIFICATION_DESC,
                "OjbsHelper",
                "(Ljava/lang/String;Ljava/lang/String;J)V",
            ),
            ApolloFamily::Title => contract(
                "setTitle",
                SET_TITLE_DESC,
                "OjbsHelper",
                "(Ljava/lang/String;JF)V",
            ),
            ApolloFamily::TeamMembers => contract(
                "setTeamMembers",
                SET_TEAM_MEMBERS_DESC,
                "OjbsHelper",
                "([Ljava/lang/String;)V",
            ),
        }
    }
}

/// One family's Java contract: the optional `Boot` wrapper the agent looks up and the
/// `OjbsWorld` / `OjbsHelper` setter it forwards to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ApolloContract {
    pub wrapper: &'static str,
    pub wrapper_desc: &'static str,
    pub owner: &'static str,
    pub owner_desc: &'static str,
}

const fn contract(
    wrapper: &'static str,
    wrapper_desc: &'static str,
    owner: &'static str,
    owner_desc: &'static str,
) -> ApolloContract {
    ApolloContract {
        wrapper,
        wrapper_desc,
        owner,
        owner_desc,
    }
}

/// Cached `Boot` wrapper IDs for the Apollo module families, indexed by [`ApolloFamily`].
/// Raw JNI pointers are stored as `usize`; `0` means "setter not present in the embedded
/// helper" and that family is skipped once and never retried.
#[derive(Debug, Clone, Copy, Default)]
pub struct ApolloPushIds([usize; ApolloFamily::COUNT]);

impl ApolloPushIds {
    pub fn get(&self, family: ApolloFamily) -> usize {
        self.0[family as usize]
    }

    fn set(&mut self, family: ApolloFamily, id: usize) {
        self.0[family as usize] = id;
    }

    /// True when the embedded helper exposes at least one Apollo setter.
    pub fn any_present(&self) -> bool {
        self.0.iter().any(|&id| id != 0)
    }
}

/// One beacon beam queued for `Boot.setBeam`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BeamPush {
    pub x: i32,
    pub y: i32,
    pub z: i32,
    pub color: u32,
    pub through_blocks: bool,
}

/// One world border queued for `Boot.setBorder`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BorderPush {
    pub min_x: i32,
    pub min_z: i32,
    pub max_x: i32,
    pub max_z: i32,
    pub color: u32,
}

/// One block highlight box queued for `Boot.setHighlight`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HighlightPush {
    pub x: i32,
    pub y: i32,
    pub z: i32,
    pub color: u32,
    pub line_width: f32,
}

/// One waypoint label queued for `Boot.setLabel` (anchor in world space, double precision).
#[derive(Debug, Clone, PartialEq)]
pub struct LabelPush {
    pub text: String,
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub color: u32,
}

impl LabelPush {
    pub fn new(text: impl Into<String>, x: f64, y: f64, z: f64, color: u32) -> Self {
        Self {
            text: text.into(),
            x,
            y,
            z,
            color,
        }
    }
}

/// One Locker preview request drained from the edit ring. The canonical form is
/// `preview|request|<cosmeticId>|<preset>|<yaw>|<pitch>|<zoom>`; the ring folds `|` inside a
/// value, so the in-game producer sends `preview|request|<id>;<preset>;<yaw>;<pitch>;<zoom>`
/// and both are accepted.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PreviewRequest {
    pub cosmetic_id: i64,
    pub preset: ojbs_render::preview::CameraPreset,
    /// Drag rotation in degrees (wrapped by the camera).
    pub yaw: f32,
    /// Drag pitch in degrees (clamped by the camera build).
    pub pitch: f32,
    /// Widget zoom multiplier (the Locker zoom is the base, this multiplies it).
    pub zoom: f32,
}

/// Longest ring entry accepted by [`parse_preview_request`] (the ring caps values at 64).
pub const MAX_PREVIEW_REQUEST_CHARS: usize = 96;
/// Bounds on the numeric fields: generous around the UI's own clamps, so a hostile or
/// corrupted entry can only produce a bounded camera.
const PREVIEW_YAW_LIMIT: f32 = 1080.0;
const PREVIEW_PITCH_LIMIT: f32 = 90.0;
const PREVIEW_ZOOM_MIN: f32 = 0.05;
const PREVIEW_ZOOM_MAX: f32 = 8.0;

/// Parse one edit-ring entry. Returns `None` for any other edit or a malformed request;
/// never panics and never accepts an out-of-bounds camera.
pub fn parse_preview_request(entry: &str) -> Option<PreviewRequest> {
    // Length is checked on the raw entry: a padded string must not slip under the cap.
    if entry.len() > MAX_PREVIEW_REQUEST_CHARS {
        return None;
    }
    let entry = entry.trim();
    if entry.is_empty() {
        return None;
    }
    let mut head = entry.splitn(3, '|');
    if head.next()? != "preview" || head.next()? != "request" {
        return None;
    }
    let rest = head.next()?;
    // Pipe form when the value survived intact, ';' form when it went through the ring
    // (OjbsHelper folds '|' inside values to spaces).
    let fields: Vec<&str> = if rest.contains('|') {
        rest.split('|').collect()
    } else {
        rest.split(';').collect()
    };
    if fields.len() != 5 {
        return None;
    }
    let cosmetic_id: i64 = fields[0].trim().parse().ok()?;
    if cosmetic_id <= 0 {
        return None;
    }
    let preset = parse_camera_preset(fields[1])?;
    let yaw = parse_preview_number(fields[2], -PREVIEW_YAW_LIMIT, PREVIEW_YAW_LIMIT)?;
    let pitch = parse_preview_number(fields[3], -PREVIEW_PITCH_LIMIT, PREVIEW_PITCH_LIMIT)?;
    let zoom = parse_preview_number(fields[4], PREVIEW_ZOOM_MIN, PREVIEW_ZOOM_MAX)?;
    Some(PreviewRequest {
        cosmetic_id,
        preset,
        yaw,
        pitch,
        zoom,
    })
}

fn parse_preview_number(text: &str, min: f32, max: f32) -> Option<f32> {
    let value: f32 = text.trim().parse().ok()?;
    (value.is_finite() && (min..=max).contains(&value)).then_some(value)
}

/// Resolve a preset from its Lunar name ("DUMMY") or its enum index ("11").
pub fn parse_camera_preset(text: &str) -> Option<ojbs_render::preview::CameraPreset> {
    use ojbs_render::preview::{CameraPreset, ALL_CAMERA_PRESETS};
    let text = text.trim();
    if let Ok(index) = text.parse::<usize>() {
        return ALL_CAMERA_PRESETS.get(index).copied();
    }
    let names = [
        "FRONT", "BACK", "DEFAULT", "SUITS", "HAT", "CLOAK", "WING", "SHOES", "BELT", "NECK",
        "BUST", "DUMMY", "WRIST", "ITEM",
    ];
    names
        .iter()
        .position(|name| name.eq_ignore_ascii_case(text))
        .and_then(|index| ALL_CAMERA_PRESETS.get(index).copied())
        .or(match text.to_ascii_uppercase().as_str() {
            "WINGS" => Some(CameraPreset::Wing),
            "SHOE" => Some(CameraPreset::Shoes),
            "HAND" => Some(CameraPreset::Wrist),
            _ => None,
        })
}

/// Newest well-formed preview request in a ring snapshot, unless it is `last` (already
/// handled). The ring keeps one entry per id+key, so the newest entry is the whole state.
pub fn newest_preview_request<'a>(
    entries: &'a [String],
    last: Option<&str>,
) -> Option<&'a String> {
    let newest = entries
        .iter()
        .rev()
        .find(|entry| parse_preview_request(entry).is_some())?;
    if Some(newest.as_str()) == last {
        return None;
    }
    Some(newest)
}

/// Hard ceiling on one preview push (mirrors `OjbsWorld.MAX_PREVIEW_QUADS`).
pub const MAX_PREVIEW_QUADS: usize = 4096;

/// One preview quad as a wire row (25 pipe-separated fields):
/// `p|order|part|kind|depth|x1|y1|z1|...|x4|y4|z4|u1|v1|...|u4|v4`.
pub fn preview_row(quad: &ojbs_render::preview::PreviewQuad) -> String {
    use std::fmt::Write as _;
    let kind = match quad.kind {
        ojbs_render::preview::QuadKind::Model => "model",
        ojbs_render::preview::QuadKind::Flat => "flat",
    };
    // The wire cap is 512 chars per row: clamp so even a pathological (but finite) model
    // cannot format a number long enough to push a row past it.
    let wire = |value: f32| {
        if value.is_finite() {
            value.clamp(-999_999.0, 999_999.0)
        } else {
            0.0
        }
    };
    let mut row = String::with_capacity(256);
    let _ = write!(
        row,
        "p|{}|{}|{}|{:.4}",
        quad.order,
        quad.part.name(),
        kind,
        wire(quad.depth)
    );
    for position in &quad.positions {
        let _ = write!(
            row,
            "|{:.3}|{:.3}|{:.3}",
            wire(position[0]),
            wire(position[1]),
            wire(position[2])
        );
    }
    for uv in &quad.uvs {
        let _ = write!(row, "|{:.4}|{:.4}", wire(uv[0]), wire(uv[1]));
    }
    row
}

/// Bound and format a whole preview (painter order preserved, at most
/// [`MAX_PREVIEW_QUADS`] rows).
pub fn preview_rows(quads: &[ojbs_render::preview::PreviewQuad]) -> Vec<String> {
    quads.iter().take(MAX_PREVIEW_QUADS).map(preview_row).collect()
}

/// Lazy render-helper state: initialize on the first frame callback, then reuse.
#[derive(Default)]
pub struct RenderState {
    pub attempted: bool,
    pub helper: Option<RenderHelper>,
    /// `AppearanceDisplay.revision` last accepted by the helper (`0` = none pushed yet).
    pub last_pushed_revision: u64,
    /// `RenderSceneState.revision` last accepted by `OjbsWorld` (`0` = none pushed yet).
    pub last_scene_revision: u64,
    /// `apollo_render_revision` last seen by the waypoint push.
    pub last_waypoint_revision: u64,
    /// Signature of the Apollo waypoint set last pushed (`0` = none pushed yet).
    pub last_waypoint_signature: u64,
    /// Frames left before the waypoint set is re-read even without a revision bump (expiry).
    pub waypoint_frames: u32,
    /// Consecutive failed `Boot.onEntityRender` calls (reset on a clean one); the entity hook
    /// disables itself at `MAX_CONSECUTIVE_ERRORS`.
    pub entity_errors: u32,
    /// Set once the entity hook disabled itself (repeated failures or a helper build that
    /// predates `Boot.onEntityRender`).
    pub entity_disabled: bool,
    /// Apollo module family gating (revision, per-family signatures, pushed entries).
    pub apollo: ApolloPushState,
}

/// True when both cached `Boot` cosmetics setter IDs were resolved during [`init_helper`].
pub fn supports_cosmetics(set_hud: jni::jmethodID, set_panel: jni::jmethodID) -> bool {
    !set_hud.is_null() && !set_panel.is_null()
}

unsafe fn clear_exception(jni: &JniEnvRef<'_>) {
    if jni.exception_check() {
        jni.exception_clear();
    }
}

/// The defining loader of `class`, or `None` for a bootstrap class.
unsafe fn class_loader_of(jni: &JniEnvRef<'_>, class: jni::jclass) -> Option<jni::jobject> {
    unsafe {
        let class_class = jni.get_object_class(class);
        if class_class.is_null() {
            return None;
        }
        let loader = jni
            .get_method_id_cstr(
                class_class,
                c"getClassLoader",
                c"()Ljava/lang/ClassLoader;",
            )
            .map(|mid| jni.call_object_method(class, mid, &[]));
        jni.delete_local_ref(class_class);
        loader.filter(|loader| !loader.is_null())
    }
}

/// `loader.loadClass(binaryName)`; clears a `ClassNotFoundException` and answers `None`.
unsafe fn load_class(
    jni: &JniEnvRef<'_>,
    loader: jni::jobject,
    binary_name: &str,
) -> Option<jni::jclass> {
    unsafe {
        let name = jni.new_string(binary_name)?;
        let loader_class = jni.get_object_class(loader);
        let mid = if loader_class.is_null() {
            None
        } else {
            jni.get_method_id_cstr(
                loader_class,
                c"loadClass",
                c"(Ljava/lang/String;)Ljava/lang/Class;",
            )
        };
        let found = mid.map(|mid| {
            jni.call_object_method(
                loader,
                mid,
                &[jni::jvalue {
                    l: name as jni::jobject,
                }],
            )
        });
        jni.delete_local_ref(name as jni::jobject);
        if !loader_class.is_null() {
            jni.delete_local_ref(loader_class);
        }
        if jni.exception_check() {
            jni.exception_clear();
            return None;
        }
        found.filter(|found| !found.is_null()).map(|found| found as jni::jclass)
    }
}

/// Define the callback classes (`ojbs/Hooks` at least) in the loader of `class`, exactly
/// once per loader.
///
/// Patched vanilla classes are loaded by the game loader; a class defined in
/// `Boot.ByteLoader` (a child of it) is invisible to them and the first callback invocation
/// dies with `NoClassDefFoundError`. This is called from `ClassPrepare` - after the class
/// file is loaded, before it is initialized - so the callback host exists before any patched
/// method can run.
///
/// A loader that already defines a callback class (`LinkageError` on `DefineClass`) is
/// accepted when `loadClass` resolves it instead. Returns `true` when every callback class is
/// available from that loader.
///
/// In-game check (not runnable headlessly): launch 1.8.9 with the agent and the embedded
/// rules armed. `axu` initializes without `NoClassDefFoundError: ojbs/Hooks`, and
/// `-Xlog:class+load` shows `ojbs.Hooks` loaded by `sun.misc.Launcher$AppClassLoader` (the
/// loader of `ave`/`axu`), never by `ojbs.ingame.Boot$ByteLoader`.
pub unsafe fn ensure_callback_classes(jni: &JniEnvRef<'_>, class: jni::jclass) -> bool {
    unsafe {
        if class.is_null() {
            return false;
        }
        let Some(loader) = class_loader_of(jni, class) else {
            return false;
        };
        let complete = ensure_callback_classes_in_loader(jni, loader);
        jni.delete_local_ref(loader);
        complete
    }
}

/// Define the callback classes in the application (system) class loader. Called once at
/// `VMInit`, before any game class loads, so the verifier can resolve `ojbs/Hooks` while it
/// links the first patched class. Returns `true` when the classes are available there.
pub unsafe fn ensure_callback_classes_in_system_loader(jni: &JniEnvRef<'_>) -> bool {
    unsafe {
        let Some(loader) = jni.system_class_loader() else {
            clear_exception(jni);
            return false;
        };
        let complete = ensure_callback_classes_in_loader(jni, loader);
        jni.delete_local_ref(loader);
        complete
    }
}

/// [`ensure_callback_classes`] for a loader already in hand (not deleted here).
pub unsafe fn ensure_callback_classes_in_loader(
    jni: &JniEnvRef<'_>,
    loader: jni::jobject,
) -> bool {
    unsafe {
        if loader.is_null() {
            return false;
        }
        let known = CALLBACK_LOADERS
            .lock()
            .map(|loaders| {
                loaders
                    .iter()
                    .any(|&stored| jni.is_same_object(loader, stored as jni::jobject))
            })
            .unwrap_or(false);
        if known {
            return true;
        }
        let mut complete = true;
        for (name, bytes) in callback_classes() {
            if let Some(defined) = jni.define_class_cstr(name, loader, bytes) {
                jni.delete_local_ref(defined);
                continue;
            }
            // Already defined in this loader (another path beat us to it): accept it when
            // the loader can resolve it, and keep the class being loaded untouched.
            clear_exception(jni);
            let binary = name.to_string_lossy().replace('/', ".");
            match load_class(jni, loader, &binary) {
                Some(existing) => jni.delete_local_ref(existing),
                None => {
                    complete = false;
                    eprintln!(
                        "[ojbs-agent] callback class {} could not be defined in the game loader",
                        name.to_string_lossy()
                    );
                }
            }
        }
        if complete {
            let global = jni.new_global_ref(loader);
            if !global.is_null() {
                if let Ok(mut loaders) = CALLBACK_LOADERS.lock() {
                    loaders.push(global as usize);
                }
            }
        }
        complete
    }
}

/// Push a complete render scene to `OjbsWorld`: clear old attachments, upload/replace every
/// texture, then add every attachment. Runs on the render thread with the GL context current
/// (the Java side uploads textures lazily at draw time). Returns `true` only when every call
/// completed without throwing; on failure any pending exception is cleared and the caller
/// retries on the next frame.
pub unsafe fn push_world_scene(
    jni: &JniEnvRef<'_>,
    boot: jni::jclass,
    ids: WorldPushIds,
    scene: &RenderScene,
) -> bool {
    unsafe {
        if !ids.supports_scene() {
            return false;
        }
        let set_texture = ids.set_texture as jni::jmethodID;
        let clear_attachments = ids.clear_attachments as jni::jmethodID;
        let add_attachment = ids.add_attachment as jni::jmethodID;
        let cleared = jni.call_static_boolean_method(boot, clear_attachments, &[]);
        let failed = jni.exception_check();
        if failed {
            jni.exception_clear();
        }
        if failed || !cleared {
            return false;
        }
        for tex in &scene.textures {
            if tex.pixels.is_empty() { return false; }
            let Some(arr) = jni.new_byte_array(tex.pixels.len() as jni::jsize) else {
                clear_exception(jni);
                return false;
            };
            let bytes: &[jni::jbyte] = std::slice::from_raw_parts(
                tex.pixels.as_ptr() as *const jni::jbyte,
                tex.pixels.len(),
            );
            jni.set_byte_array_region(arr, 0, bytes.len() as jni::jsize, bytes);
            if jni.exception_check() {
                jni.exception_clear();
                jni.delete_local_ref(arr as jni::jobject);
                return false;
            }
            let args = [
                jni::jvalue { i: tex.slot as jni::jint },
                jni::jvalue { i: tex.width as jni::jint },
                jni::jvalue { i: tex.height as jni::jint },
                jni::jvalue { i: tex.frames as jni::jint },
                jni::jvalue { i: tex.frametime as jni::jint },
                jni::jvalue { l: arr as jni::jobject },
            ];
            let ok = jni.call_static_boolean_method(boot, set_texture, &args);
            let failed = jni.exception_check();
            if failed {
                jni.exception_clear();
            }
            jni.delete_local_ref(arr as jni::jobject);
            if failed || !ok {
                return false;
            }
        }
        // Posed GeckoLib models: parallel float arrays (positions xyz per corner, uv per
        // corner), one JNI call per model.
        if ids.supports_models() {
            let set_model = ids.set_model as jni::jmethodID;
            for model in &scene.models {
                if model.quads.is_empty() {
                    continue;
                }
                // A model whose texture never uploaded would draw as opaque black; skip it.
                if !scene
                    .textures
                    .iter()
                    .any(|tex| tex.slot == model.texture_slot)
                {
                    continue;
                }
                let mut positions: Vec<jni::jfloat> = Vec::with_capacity(model.quads.len() * 12);
                let mut uvs: Vec<jni::jfloat> = Vec::with_capacity(model.quads.len() * 8);
                for quad in &model.quads {
                    for corner in &quad.corners {
                        positions.extend_from_slice(corner);
                    }
                    for uv in &quad.uv {
                        uvs.extend_from_slice(uv);
                    }
                }
                let Some(pos_arr) = jni.new_float_array(positions.len() as jni::jsize) else {
                    clear_exception(jni);
                    return false;
                };
                jni.set_float_array_region(pos_arr, 0, positions.len() as jni::jsize, &positions);
                if jni.exception_check() {
                    jni.exception_clear();
                    jni.delete_local_ref(pos_arr as jni::jobject);
                    return false;
                }
                let Some(uv_arr) = jni.new_float_array(uvs.len() as jni::jsize) else {
                    clear_exception(jni);
                    jni.delete_local_ref(pos_arr as jni::jobject);
                    return false;
                };
                jni.set_float_array_region(uv_arr, 0, uvs.len() as jni::jsize, &uvs);
                if jni.exception_check() {
                    jni.exception_clear();
                    jni.delete_local_ref(pos_arr as jni::jobject);
                    jni.delete_local_ref(uv_arr as jni::jobject);
                    return false;
                }
                let args = [
                    jni::jvalue { i: model.slot as jni::jint },
                    jni::jvalue { i: model.texture_slot as jni::jint },
                    jni::jvalue { i: model.quads.len() as jni::jint },
                    jni::jvalue { f: model.anchor_y },
                    jni::jvalue { l: pos_arr as jni::jobject },
                    jni::jvalue { l: uv_arr as jni::jobject },
                ];
                let ok = jni.call_static_boolean_method(boot, set_model, &args);
                let failed = jni.exception_check();
                if failed {
                    jni.exception_clear();
                }
                jni.delete_local_ref(pos_arr as jni::jobject);
                jni.delete_local_ref(uv_arr as jni::jobject);
                if failed || !ok {
                    return false;
                }
            }
        }
        for att in &scene.attachments {
            let Some(uuid) = jni.new_string(&att.player_uuid) else {
                clear_exception(jni);
                return false;
            };
            let Some(kind) = jni.new_string(att.kind.as_str()) else {
                clear_exception(jni);
                jni.delete_local_ref(uuid as jni::jobject);
                return false;
            };
            // `model` attachments carry their model slot in the int argument; the model entry
            // holds the texture slot.
            let slot = if att.kind == RenderKind::Model {
                att.model_slot
            } else {
                att.texture_slot
            };
            let args = [
                jni::jvalue { l: uuid as jni::jobject },
                jni::jvalue { l: kind as jni::jobject },
                jni::jvalue { i: slot as jni::jint },
                jni::jvalue { j: att.cosmetic_id as jni::jlong },
            ];
            let ok = jni.call_static_boolean_method(boot, add_attachment, &args);
            let failed = jni.exception_check();
            if failed {
                jni.exception_clear();
            }
            jni.delete_local_ref(uuid as jni::jobject);
            jni.delete_local_ref(kind as jni::jobject);
            if failed || !ok {
                return false;
            }
        }
        true
    }
}

/// Push the formatted appearance strings to `ojbs.ingame.Boot.setHudCosmetics(String)` and
/// `Boot.setCosmeticsPanel(String)` on the calling (render) thread. Creates a Java string for
/// each, deletes both local refs, and clears any pending exception. Returns `true` only when
/// both calls completed without throwing; the caller then records the pushed revision.
pub unsafe fn push_cosmetics_strings(
    jni: &JniEnvRef<'_>,
    boot: jni::jclass,
    set_hud: jni::jmethodID,
    set_panel: jni::jmethodID,
    hud_line: &str,
    panel_text: &str,
) -> bool {
    unsafe {
        if !supports_cosmetics(set_hud, set_panel) {
            return false;
        }
        let hud = match jni.new_string(hud_line) {
            Some(s) => s,
            None => {
                if jni.exception_check() {
                    jni.exception_clear();
                }
                return false;
            }
        };
        jni.call_static_void_method(boot, set_hud, &[jni::jvalue { l: hud as jni::jobject }]);
        let hud_ok = !jni.exception_check();
        if !hud_ok {
            jni.exception_clear();
        }
        jni.delete_local_ref(hud as jni::jobject);

        let panel = match jni.new_string(panel_text) {
            Some(s) => s,
            None => {
                if jni.exception_check() {
                    jni.exception_clear();
                }
                return false;
            }
        };
        jni.call_static_void_method(boot, set_panel, &[jni::jvalue { l: panel as jni::jobject }]);
        let panel_ok = !jni.exception_check();
        if !panel_ok {
            jni.exception_clear();
        }
        jni.delete_local_ref(panel as jni::jobject);
        hud_ok && panel_ok
    }
}

/// Look up an optional static method on `Boot`, clearing any pending exception.
fn optional_static_method(
    jni: &JniEnvRef<'_>,
    boot_cls: jni::jclass,
    name: &std::ffi::CStr,
    sig: &std::ffi::CStr,
) -> usize {
    let found = unsafe { jni.get_static_method_id_cstr(boot_cls, name, sig) };
    if jni.exception_check() {
        jni.exception_clear();
    }
    found.map_or(0, |m| m as usize)
}

/// Define the boot classes and initialize the helper. Returns `None` (after clearing any
/// pending Java exception) when a class or method is missing or `Boot.init` fails.
pub unsafe fn init_helper(jni: &JniEnvRef<'_>) -> Option<RenderHelper> {
    unsafe {
        let mut refs: Vec<jni::jobject> = Vec::new();
        let result = (|| -> Option<RenderHelper> {
            let loader = jni.system_class_loader()?;
            refs.push(loader);
            // Define the nested ByteLoader class first: Boot.init instantiates it.
            let byte_loader =
                jni.define_class_cstr(c"ojbs/ingame/Boot$ByteLoader", loader, BOOT_BYTE_LOADER_CLASS)?;
            refs.push(byte_loader);
            let boot_cls = jni.define_class_cstr(c"ojbs/ingame/Boot", loader, BOOT_CLASS)?;
            refs.push(boot_cls);
            if jni.exception_check() {
                return None;
            }
            let init_mid = jni.get_static_method_id_cstr(boot_cls, c"init", c"([B[B[B)Z")?;

            let helper_arr = jni.new_byte_array(HELPER_CLASS.len() as jni::jsize)?;
            refs.push(helper_arr);
            let helper_bytes: Vec<jni::jbyte> = HELPER_CLASS.iter().map(|&b| b as jni::jbyte).collect();
            jni.set_byte_array_region(
                helper_arr,
                0,
                helper_bytes.len() as jni::jsize,
                &helper_bytes,
            );

            let screen_arr = jni.new_byte_array(SCREEN_CLASS.len() as jni::jsize)?;
            refs.push(screen_arr);
            let screen_bytes: Vec<jni::jbyte> = SCREEN_CLASS.iter().map(|&b| b as jni::jbyte).collect();
            jni.set_byte_array_region(
                screen_arr,
                0,
                screen_bytes.len() as jni::jsize,
                &screen_bytes,
            );

            let world_arr = jni.new_byte_array(WORLD_CLASS.len() as jni::jsize)?;
            refs.push(world_arr);
            let world_bytes: Vec<jni::jbyte> = WORLD_CLASS.iter().map(|&b| b as jni::jbyte).collect();
            jni.set_byte_array_region(
                world_arr,
                0,
                world_bytes.len() as jni::jsize,
                &world_bytes,
            );
            if jni.exception_check() {
                return None;
            }

            let ok = jni.call_static_boolean_method(
                boot_cls,
                init_mid,
                &[
                    jni::jvalue { l: helper_arr as jni::jobject },
                    jni::jvalue { l: screen_arr as jni::jobject },
                    jni::jvalue { l: world_arr as jni::jobject },
                ],
            );
            if jni.exception_check() || !ok {
                return None;
            }

            let on_frame =
                jni.get_static_method_id_cstr(boot_cls, c"onFrame", c"(Ljava/lang/Object;)V")?;
            // The entity hook entry point is optional: a helper build without it leaves the
            // pending NoSuchMethodError cleared and the ID at 0 (the callback then disables
            // itself once).
            let on_entity_render = optional_static_method(
                jni,
                boot_cls,
                c"onEntityRender",
                c"(Ljava/lang/Object;DDDF)V",
            );
            // Cosmetics setters and world wrappers are optional: an older Boot without them
            // leaves the pending NoSuchMethodError cleared and the IDs at 0 so the frame hook
            // still works without that subsystem.
            let set_hud = optional_static_method(
                jni,
                boot_cls,
                c"setHudCosmetics",
                c"(Ljava/lang/String;)V",
            );
            let set_panel = optional_static_method(
                jni,
                boot_cls,
                c"setCosmeticsPanel",
                c"(Ljava/lang/String;)V",
            );
            let world = WorldPushIds {
                set_texture: optional_static_method(
                    jni,
                    boot_cls,
                    c"setWorldTexture",
                    c"(IIIII[B)Z",
                ),
                clear_attachments: optional_static_method(
                    jni,
                    boot_cls,
                    c"clearWorldAttachments",
                    c"()Z",
                ),
                add_attachment: optional_static_method(
                    jni,
                    boot_cls,
                    c"addWorldAttachment",
                    c"(Ljava/lang/String;Ljava/lang/String;IJ)Z",
                ),
                set_model: optional_static_method(
                    jni,
                    boot_cls,
                    c"setWorldModel",
                    c"(IIIF[F[F)Z",
                ),
                clear_waypoints: optional_static_method(
                    jni,
                    boot_cls,
                    c"clearWaypoints",
                    &std::ffi::CString::new(CLEAR_WAYPOINTS_DESC).expect("no NUL"),
                ),
                set_beam: optional_static_method(
                    jni,
                    boot_cls,
                    c"setBeam",
                    &std::ffi::CString::new(SET_BEAM_DESC).expect("no NUL"),
                ),
                set_border: optional_static_method(
                    jni,
                    boot_cls,
                    c"setBorder",
                    &std::ffi::CString::new(SET_BORDER_DESC).expect("no NUL"),
                ),
                set_highlight: optional_static_method(
                    jni,
                    boot_cls,
                    c"setHighlight",
                    &std::ffi::CString::new(SET_HIGHLIGHT_DESC).expect("no NUL"),
                ),
                set_label: optional_static_method(
                    jni,
                    boot_cls,
                    c"setLabel",
                    &std::ffi::CString::new(SET_LABEL_DESC).expect("no NUL"),
                ),
                set_team_markers: optional_static_method(
                    jni,
                    boot_cls,
                    c"setTeamMarkers",
                    &std::ffi::CString::new(SET_TEAM_MARKERS_DESC).expect("no NUL"),
                ),
            };
            // Apollo module wrappers: each one optional, a missing method leaves the ID at 0
            // (pending NoSuchMethodError cleared) and that family is skipped once.
            let mut apollo = ApolloPushIds::default();
            for family in ApolloFamily::ALL {
                let ApolloContract {
                    wrapper,
                    wrapper_desc,
                    ..
                } = family.contract();
                let name = std::ffi::CString::new(wrapper).expect("no NUL");
                let sig = std::ffi::CString::new(wrapper_desc).expect("no NUL");
                apollo.set(family, optional_static_method(jni, boot_cls, &name, &sig));
            }
            // Locker preview wrappers: optional like the rest (an older Boot leaves both at 0
            // and the preview bridge is skipped).
            let preview = PreviewPushIds {
                set_quads: optional_static_method(
                    jni,
                    boot_cls,
                    c"setPreviewQuads",
                    c"([Ljava/lang/String;)Z",
                ),
                drain_edits: optional_static_method(
                    jni,
                    boot_cls,
                    c"drainPreviewEdits",
                    c"()[Ljava/lang/String;",
                ),
            };
            let global = jni.new_global_ref(boot_cls);
            if global.is_null() {
                return None;
            }
            Some(RenderHelper {
                boot: global as usize,
                on_frame: on_frame as usize,
                on_entity_render,
                set_hud_cosmetics: set_hud,
                set_cosmetics_panel: set_panel,
                world,
                apollo,
                preview,
            })
        })();
        for r in refs.into_iter().rev() {
            jni.delete_local_ref(r);
        }
        if result.is_none() && jni.exception_check() {
            jni.exception_clear();
        }
        result
    }
}

/// Push the Apollo 3D waypoint set to `OjbsWorld`: clear, then beams, borders, highlight
/// boxes and labels. Called only when the set changed (the caller tracks a signature), so
/// the Java strings are created once per change, never per frame. Returns `true` only when
/// every call completed without throwing.
pub unsafe fn push_waypoints(
    jni: &JniEnvRef<'_>,
    boot: jni::jclass,
    ids: WorldPushIds,
    beams: &[BeamPush],
    borders: &[BorderPush],
    highlights: &[HighlightPush],
    labels: &[LabelPush],
) -> bool {
    unsafe {
        if !ids.supports_waypoints() {
            return false;
        }
        jni.call_static_boolean_method(boot, ids.clear_waypoints as jni::jmethodID, &[]);
        if jni.exception_check() {
            jni.exception_clear();
            return false;
        }
        for beam in beams {
            let args = [
                jni::jvalue { i: beam.x as jni::jint },
                jni::jvalue { i: beam.y as jni::jint },
                jni::jvalue { i: beam.z as jni::jint },
                jni::jvalue { i: beam.color as jni::jint },
                jni::jvalue { z: beam.through_blocks as jni::jboolean },
            ];
            jni.call_static_boolean_method(boot, ids.set_beam as jni::jmethodID, &args);
            if jni.exception_check() {
                jni.exception_clear();
                return false;
            }
        }
        for border in borders {
            let args = [
                jni::jvalue { i: border.min_x as jni::jint },
                jni::jvalue { i: border.min_z as jni::jint },
                jni::jvalue { i: border.max_x as jni::jint },
                jni::jvalue { i: border.max_z as jni::jint },
                jni::jvalue { i: border.color as jni::jint },
            ];
            jni.call_static_boolean_method(boot, ids.set_border as jni::jmethodID, &args);
            if jni.exception_check() {
                jni.exception_clear();
                return false;
            }
        }
        for highlight in highlights {
            let args = [
                jni::jvalue { i: highlight.x as jni::jint },
                jni::jvalue { i: highlight.y as jni::jint },
                jni::jvalue { i: highlight.z as jni::jint },
                jni::jvalue { i: highlight.color as jni::jint },
                jni::jvalue { f: highlight.line_width },
            ];
            jni.call_static_boolean_method(boot, ids.set_highlight as jni::jmethodID, &args);
            if jni.exception_check() {
                jni.exception_clear();
                return false;
            }
        }
        for label in labels {
            let Some(text) = jni.new_string(&label.text) else {
                clear_exception(jni);
                return false;
            };
            let args = [
                jni::jvalue { l: text as jni::jobject },
                jni::jvalue { d: label.x },
                jni::jvalue { d: label.y },
                jni::jvalue { d: label.z },
                jni::jvalue { i: label.color as jni::jint },
            ];
            jni.call_static_boolean_method(boot, ids.set_label as jni::jmethodID, &args);
            let failed = jni.exception_check();
            if failed {
                jni.exception_clear();
            }
            jni.delete_local_ref(text as jni::jobject);
            if failed {
                return false;
            }
        }
        true
    }
}

/// Hard ceiling on entries handed to one Apollo array setter (the Java side caps lower).
const MAX_PUSH_ARRAY_ENTRIES: usize = 128;
/// Hard ceiling on one Apollo entry's length in chars (the Java side caps each field).
const MAX_PUSH_ENTRY_CHARS: usize = 2048;

/// Truncate one server-controlled entry on a char boundary.
fn bounded_entry(entry: &str) -> String {
    match entry.char_indices().nth(MAX_PUSH_ENTRY_CHARS) {
        Some((end, _)) => entry[..end].to_string(),
        None => entry.to_string(),
    }
}

/// Return kind of a `Boot` array wrapper: `boolean` for world calls, `void` for HUD calls.
#[derive(Clone, Copy)]
enum ArrayCall {
    Bool,
    Void,
}

/// FNV-1a signature builder shared by the waypoint and Apollo-family change gates.
pub struct Sig(pub u64);

impl Sig {
    pub fn new() -> Self {
        Sig(0xcbf2_9ce4_8422_2325)
    }

    pub fn bytes(&mut self, bytes: &[u8]) {
        for &byte in bytes {
            self.0 ^= byte as u64;
            self.0 = self.0.wrapping_mul(0x0000_0100_0000_01b3);
        }
    }

    pub fn int(&mut self, value: i64) {
        self.bytes(&value.to_le_bytes());
    }

    pub fn float(&mut self, value: f32) {
        self.int(value.to_bits() as i64);
    }

    pub fn double(&mut self, value: f64) {
        self.int(value.to_bits() as i64);
    }

    pub fn text(&mut self, value: &str) {
        self.int(value.len() as i64);
        self.bytes(value.as_bytes());
    }
}

/// Per-family signatures of one helper-ready Apollo projection (`0` = family empty).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ApolloPushSignatures([u64; ApolloFamily::COUNT]);

impl ApolloPushSignatures {
    /// Hash every family of `push`. An empty family hashes to `0`, the same value as "never
    /// handed over", so an empty family is only pushed when the helper holds old content.
    pub fn of(push: &ApolloRenderPush) -> Self {
        let mut sig = Self::default();
        sig.set(ApolloFamily::Holograms, text_signature(&push.holograms));
        sig.set(ApolloFamily::Markers, text_signature(&push.markers));
        sig.set(ApolloFamily::Nametags, text_signature(&push.nametags));
        sig.set(ApolloFamily::Glow, text_signature(&push.glow));
        sig.set(ApolloFamily::Limb, text_signature(&push.limb));
        sig.set(
            ApolloFamily::EntityOverrides,
            text_signature(&push.entity_overrides),
        );
        sig.set(
            ApolloFamily::HeightLimit,
            push.height_limit.as_ref().map_or(0, |height| {
                let mut hash = Sig::new();
                hash.int(height.limit as i64);
                hash.text(&height.display_name);
                hash.0
            }),
        );
        sig.set(ApolloFamily::Tnt, text_signature(&push.tnt));
        sig.set(
            ApolloFamily::Vignette,
            push.vignette.as_ref().map_or(0, |vignette| {
                let mut hash = Sig::new();
                hash.float(vignette.opacity);
                hash.int(vignette.color as i64);
                hash.0
            }),
        );
        sig.set(ApolloFamily::Cooldowns, {
            if push.cooldowns.is_empty() {
                0
            } else {
                let mut hash = Sig::new();
                for entry in &push.cooldowns {
                    hash.text(&entry.name);
                    hash.int(entry.end_ms.min(i64::MAX as u64) as i64);
                    hash.int(entry.color as i64);
                }
                hash.0
            }
        });
        sig.set(ApolloFamily::Notifications, {
            if push.notifications.is_empty() {
                0
            } else {
                let mut hash = Sig::new();
                for entry in &push.notifications {
                    hash.int(notification_key(entry) as i64);
                }
                hash.0
            }
        });
        sig.set(
            ApolloFamily::Title,
            push.title.as_ref().map_or(0, |title| {
                let mut hash = Sig::new();
                hash.text(&title.text);
                hash.int(title.end_ms.min(i64::MAX as u64) as i64);
                hash.float(title.scale);
                hash.0
            }),
        );
        sig.set(ApolloFamily::TeamMembers, text_signature(&push.team_members));
        sig
    }

    pub fn get(self, family: ApolloFamily) -> u64 {
        self.0[family as usize]
    }

    fn set(&mut self, family: ApolloFamily, value: u64) {
        self.0[family as usize] = value;
    }
}

/// FNV digest of a family's bounded text entries; `0` for an empty family.
fn text_signature(entries: &[String]) -> u64 {
    if entries.is_empty() {
        return 0;
    }
    let mut sig = Sig::new();
    for entry in entries {
        sig.text(entry);
    }
    sig.0
}

/// Stable identity of one notification card: the setter is add-only, so a card is deduped by
/// title + description + deadline.
pub fn notification_key(entry: &NotificationPush) -> u64 {
    let mut sig = Sig::new();
    sig.text(&entry.title);
    sig.text(&entry.description);
    sig.int(entry.end_ms.min(i64::MAX as u64) as i64);
    sig.0
}

/// Families selected for a push: payload changed, or a clear for data the helper still holds.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ApolloPushMask([bool; ApolloFamily::COUNT]);

impl ApolloPushMask {
    pub fn get(self, family: ApolloFamily) -> bool {
        self.0[family as usize]
    }

    pub fn set(&mut self, family: ApolloFamily, selected: bool) {
        self.0[family as usize] = selected;
    }

    pub fn is_empty(self) -> bool {
        !self.0.iter().any(|&selected| selected)
    }

    /// Families whose payload differs from `last`. An empty family is selected only when the
    /// helper still holds the previous content, so it can be cleared.
    pub fn pending(now: &ApolloPushSignatures, last: &ApolloPushSignatures) -> Self {
        let mut mask = Self::default();
        for family in ApolloFamily::ALL {
            let (now, last) = (now.get(family), last.get(family));
            mask.set(family, now != last && (now != 0 || last != 0));
        }
        mask
    }
}

/// Fold the families a push handled into the last accepted signatures.
pub fn merge_signatures(
    last: &ApolloPushSignatures,
    now: &ApolloPushSignatures,
    done: &ApolloPushMask,
) -> ApolloPushSignatures {
    let mut merged = *last;
    for family in ApolloFamily::ALL {
        if done.get(family) {
            merged.set(family, now.get(family));
        }
    }
    merged
}

/// Revision-gated Apollo module push state kept across frames (inside [`RenderState`]).
#[derive(Debug, Clone, Default)]
pub struct ApolloPushState {
    /// `apollo_render_revision` last fully handled by the extras pass.
    pub last_revision: u64,
    /// Per-family signatures last accepted by the helper.
    pub signatures: ApolloPushSignatures,
    /// Notification card keys already handed over (that setter is add-only).
    pub pushed_notifications: Vec<u64>,
    /// Cooldown names already handed over (removal needs the name).
    pub pushed_cooldowns: Vec<String>,
    /// Consecutive frames with an unhandled Apollo push.
    pub errors: u32,
    /// Set once the extras pass disabled itself after repeated failures.
    pub disabled: bool,
    /// `apollo_render_revision` last handled by the team marker pass.
    pub last_team_revision: u64,
    /// Team marker row signature last accepted by `Boot.setTeamMarkers`.
    pub last_team_signature: u64,
    /// Consecutive failed team marker pushes.
    pub team_errors: u32,
    /// Set once the team marker pass disabled itself after repeated failures.
    pub team_disabled: bool,
}

/// Build a Java `String[]` from bounded Rust strings and hand it to `call`, then release
/// every local reference. Returns `None` when the array or one of the strings could not be
/// created (the caller retries on the next frame).
unsafe fn push_string_array(
    jni: &JniEnvRef<'_>,
    boot: jni::jclass,
    mid: jni::jmethodID,
    entries: &[String],
    cap: usize,
    call: ArrayCall,
) -> bool {
    unsafe {
        let len = entries.len().min(cap);
        // `java.lang.String` comes from a real string instance: FindClass has no native
        // method frame to resolve against inside a breakpoint callback.
        let Some(probe) = jni.new_string("") else {
            clear_exception(jni);
            return false;
        };
        let string_cls = jni.get_object_class(probe);
        jni.delete_local_ref(probe);
        if string_cls.is_null() {
            clear_exception(jni);
            return false;
        }
        let array = jni.new_object_array(len as jni::jsize, string_cls, std::ptr::null_mut());
        jni.delete_local_ref(string_cls);
        let Some(array) = array else {
            clear_exception(jni);
            return false;
        };
        let mut strings: Vec<jni::jstring> = Vec::with_capacity(len);
        let mut complete = true;
        for (index, entry) in entries.iter().take(len).enumerate() {
            let Some(text) = jni.new_string(&bounded_entry(entry)) else {
                complete = false;
                break;
            };
            jni.set_object_array_element(array, index as jni::jsize, text);
            strings.push(text);
            if jni.exception_check() {
                complete = false;
                break;
            }
        }
        if complete {
            match call {
                ArrayCall::Bool => {
                    jni.call_static_boolean_method(boot, mid, &[jni::jvalue { l: array }]);
                }
                ArrayCall::Void => {
                    jni.call_static_void_method(boot, mid, &[jni::jvalue { l: array }]);
                }
            }
        }
        let failed = jni.exception_check();
        if failed {
            jni.exception_clear();
        }
        for text in strings.into_iter().rev() {
            jni.delete_local_ref(text);
        }
        jni.delete_local_ref(array);
        complete && !failed
    }
}

/// One `String[]` world wrapper (`0` ID counts as handled: the helper predates it).
fn push_array(jni: &JniEnvRef<'_>, boot: jni::jclass, id: usize, entries: &[String]) -> bool {
    if id == 0 {
        return true;
    }
    unsafe {
        push_string_array(
            jni,
            boot,
            id as jni::jmethodID,
            entries,
            MAX_PUSH_ARRAY_ENTRIES,
            ArrayCall::Bool,
        )
    }
}

/// One `String[]` HUD wrapper (`setTeamMembers` returns `void`).
fn push_array_void(jni: &JniEnvRef<'_>, boot: jni::jclass, id: usize, entries: &[String]) -> bool {
    if id == 0 {
        return true;
    }
    unsafe {
        push_string_array(
            jni,
            boot,
            id as jni::jmethodID,
            entries,
            MAX_PUSH_ARRAY_ENTRIES,
            ArrayCall::Void,
        )
    }
}

/// `OjbsWorld.setHeightLimit(int, String)`; `Integer.MIN_VALUE` clears.
unsafe fn push_height_limit(
    jni: &JniEnvRef<'_>,
    boot: jni::jclass,
    mid: jni::jmethodID,
    limit: i32,
    display_name: &str,
) -> bool {
    unsafe {
        let Some(name) = jni.new_string(display_name) else {
            clear_exception(jni);
            return false;
        };
        jni.call_static_boolean_method(
            boot,
            mid,
            &[jni::jvalue { i: limit }, jni::jvalue { l: name }],
        );
        let failed = jni.exception_check();
        if failed {
            jni.exception_clear();
        }
        jni.delete_local_ref(name);
        !failed
    }
}

/// `OjbsWorld.setVignette(float, int)`; an opacity of 0 clears.
unsafe fn push_vignette(
    jni: &JniEnvRef<'_>,
    boot: jni::jclass,
    mid: jni::jmethodID,
    opacity: f32,
    color: i32,
) -> bool {
    unsafe {
        jni.call_static_boolean_method(
            boot,
            mid,
            &[jni::jvalue { f: opacity }, jni::jvalue { i: color }],
        );
        if jni.exception_check() {
            jni.exception_clear();
            return false;
        }
        true
    }
}

/// `OjbsHelper.setCooldown(String, long, int)`: adds/refreshes by name, and removes when the
/// deadline is not in the future (`end_ms == 0` for a removed entry).
unsafe fn push_cooldown(
    jni: &JniEnvRef<'_>,
    boot: jni::jclass,
    mid: jni::jmethodID,
    name: &str,
    end_ms: u64,
    color: i32,
) -> bool {
    unsafe {
        let Some(text) = jni.new_string(&bounded_entry(name)) else {
            clear_exception(jni);
            return false;
        };
        let args = [
            jni::jvalue { l: text },
            jni::jvalue { j: end_ms.min(i64::MAX as u64) as jni::jlong },
            jni::jvalue { i: color },
        ];
        jni.call_static_void_method(boot, mid, &args);
        let failed = jni.exception_check();
        if failed {
            jni.exception_clear();
        }
        jni.delete_local_ref(text);
        !failed
    }
}

/// `OjbsHelper.setNotification(String, String, long)`: one card per call.
unsafe fn push_notification(
    jni: &JniEnvRef<'_>,
    boot: jni::jclass,
    mid: jni::jmethodID,
    title: &str,
    description: &str,
    end_ms: u64,
) -> bool {
    unsafe {
        let Some(title) = jni.new_string(&bounded_entry(title)) else {
            clear_exception(jni);
            return false;
        };
        let Some(description) = jni.new_string(&bounded_entry(description)) else {
            clear_exception(jni);
            jni.delete_local_ref(title);
            return false;
        };
        let args = [
            jni::jvalue { l: title },
            jni::jvalue { l: description },
            jni::jvalue { j: end_ms.min(i64::MAX as u64) as jni::jlong },
        ];
        jni.call_static_void_method(boot, mid, &args);
        let failed = jni.exception_check();
        if failed {
            jni.exception_clear();
        }
        jni.delete_local_ref(title);
        jni.delete_local_ref(description);
        !failed
    }
}

/// `OjbsHelper.setTitle(String, long, float)`; empty text clears.
unsafe fn push_title(
    jni: &JniEnvRef<'_>,
    boot: jni::jclass,
    mid: jni::jmethodID,
    text: &str,
    end_ms: u64,
    scale: f32,
) -> bool {
    unsafe {
        let Some(text) = jni.new_string(&bounded_entry(text)) else {
            clear_exception(jni);
            return false;
        };
        let args = [
            jni::jvalue { l: text },
            jni::jvalue { j: end_ms.min(i64::MAX as u64) as jni::jlong },
            jni::jvalue { f: scale },
        ];
        jni.call_static_void_method(boot, mid, &args);
        let failed = jni.exception_check();
        if failed {
            jni.exception_clear();
        }
        jni.delete_local_ref(text);
        !failed
    }
}

/// `Boot.setPreviewQuads(String[])`: hand the formatted preview rows to the helper. The
/// rows are already bounded by [`preview_rows`]; the push cap is the Java-side ceiling.
pub unsafe fn push_preview_quads(
    jni: &JniEnvRef<'_>,
    boot: jni::jclass,
    mid: jni::jmethodID,
    rows: &[String],
) -> bool {
    unsafe {
        push_string_array(
            jni,
            boot,
            mid,
            rows,
            MAX_PREVIEW_QUADS,
            ArrayCall::Bool,
        )
    }
}

/// One ring snapshot read from `Boot.drainPreviewEdits()` (a `String[]`). Returns `None`
/// when the call threw or the array could not be read; every local reference is released.
pub unsafe fn drain_preview_edits(
    jni: &JniEnvRef<'_>,
    boot: jni::jclass,
    mid: jni::jmethodID,
    max_entries: usize,
) -> Option<Vec<String>> {
    unsafe {
        let array = jni.call_static_object_method(boot, mid, &[]);
        if array.is_null() {
            clear_exception(jni);
            return None;
        }
        let length = jni.get_array_length(array as jni::jarray);
        if jni.exception_check() {
            jni.exception_clear();
            jni.delete_local_ref(array);
            return None;
        }
        let length = (length.max(0) as usize).min(max_entries);
        let mut entries = Vec::with_capacity(length);
        for index in 0..length {
            let element = jni.get_object_array_element(
                array as jni::jobjectArray,
                index as jni::jsize,
            );
            if element.is_null() {
                continue;
            }
            if let Some(text) = jni.get_string_utf(element as jni::jstring) {
                entries.push(text);
            }
            jni.delete_local_ref(element);
            if jni.exception_check() {
                jni.exception_clear();
                jni.delete_local_ref(array);
                return None;
            }
        }
        jni.delete_local_ref(array);
        Some(entries)
    }
}

/// Hand one changed Apollo family set to the helper.
///
/// `mask` names the families whose payload changed since the last accepted push;
/// `new_notifications` carries only the notification cards not handed over yet (that setter
/// is add-only) and `removed_cooldowns` the names to drop (that setter is keyed). Returns the
/// families that were handled: pushed cleanly, or skipped because the embedded helper
/// predates the setter (ID 0) - those are never retried.
pub unsafe fn push_apollo_extras(
    jni: &JniEnvRef<'_>,
    boot: jni::jclass,
    ids: ApolloPushIds,
    push: &ApolloRenderPush,
    mask: ApolloPushMask,
    new_notifications: &[NotificationPush],
    removed_cooldowns: &[String],
) -> ApolloPushMask {
    unsafe {
        let mut done = ApolloPushMask::default();
        for family in ApolloFamily::ALL {
            if !mask.get(family) {
                continue;
            }
            let id = ids.get(family);
            if id == 0 {
                done.set(family, true);
                continue;
            }
            let mid = id as jni::jmethodID;
            let handled = match family {
                ApolloFamily::Holograms => push_array(jni, boot, id, &push.holograms),
                ApolloFamily::Markers => push_array(jni, boot, id, &push.markers),
                ApolloFamily::Nametags => push_array(jni, boot, id, &push.nametags),
                ApolloFamily::Glow => push_array(jni, boot, id, &push.glow),
                ApolloFamily::Limb => push_array(jni, boot, id, &push.limb),
                ApolloFamily::EntityOverrides => {
                    push_array(jni, boot, id, &push.entity_overrides)
                }
                ApolloFamily::HeightLimit => {
                    let (limit, name) = match &push.height_limit {
                        Some(height) => (height.limit, height.display_name.as_str()),
                        None => (i32::MIN, ""),
                    };
                    push_height_limit(jni, boot, mid, limit, name)
                }
                ApolloFamily::Tnt => push_array(jni, boot, id, &push.tnt),
                ApolloFamily::Vignette => {
                    let (opacity, color) = match &push.vignette {
                        Some(vignette) => (vignette.opacity, vignette.color),
                        None => (0.0, 0),
                    };
                    push_vignette(jni, boot, mid, opacity, color)
                }
                ApolloFamily::Cooldowns => {
                    let mut ok = true;
                    for name in removed_cooldowns {
                        if !push_cooldown(jni, boot, mid, name, 0, 0) {
                            ok = false;
                            break;
                        }
                    }
                    if ok {
                        for entry in &push.cooldowns {
                            if !push_cooldown(jni, boot, mid, &entry.name, entry.end_ms, entry.color)
                            {
                                ok = false;
                                break;
                            }
                        }
                    }
                    ok
                }
                ApolloFamily::Notifications => {
                    let mut ok = true;
                    for entry in new_notifications {
                        if !push_notification(
                            jni,
                            boot,
                            mid,
                            &entry.title,
                            &entry.description,
                            entry.end_ms,
                        ) {
                            ok = false;
                            break;
                        }
                    }
                    ok
                }
                ApolloFamily::Title => {
                    let (text, end_ms, scale) = match &push.title {
                        Some(title) => (title.text.as_str(), title.end_ms, title.scale),
                        None => ("", 0, 1.0),
                    };
                    push_title(jni, boot, mid, text, end_ms, scale)
                }
                ApolloFamily::TeamMembers => push_array_void(jni, boot, id, &push.team_members),
            };
            done.set(family, handled);
        }
        done
    }
}

// ---- Team markers -------------------------------------------------------------------------
// Apollo `team.v1` snapshot -> `OjbsWorld.setTeamMarkers`, one row per teammate:
//   uuid|name|x|y|z|health|maxHealth|colorArgb|dimension
// `team.v1` carries no health fields, so rows use the full 20/20 defaults; the Java side
// clamps whatever arrives. Dimensions are 1.8.9 ids (overworld 0, nether -1, end 1), mapped
// from Apollo's world name by `Location::dimension` (`dimension_for_world`); an unrecognised
// or empty world name is the overworld.

/// Hard cap on team marker rows (mirrors `OjbsWorld.MAX_TEAM_MARKERS`).
pub const MAX_TEAM_MARKER_ROWS: usize = 64;
/// Longest teammate name kept in a row (mirrors `OjbsWorld.MAX_TEAM_NAME_CHARS`).
pub const MAX_TEAM_MARKER_NAME_CHARS: usize = 32;
/// Health / max health used when Apollo carries none (`team.v1` has no health fields).
pub const TEAM_MARKER_DEFAULT_HEALTH: f32 = 20.0;
/// Marker colour when Apollo sent none or a fully transparent one
/// (mirrors `OjbsWorld.TEAM_DEFAULT_COLOR`).
pub const TEAM_MARKER_DEFAULT_COLOR: u32 = 0xFFFF_FFFF;
/// Vanilla world coordinate limit; the Java parser drops rows outside it.
pub const MAX_TEAM_MARKER_COORD: f64 = 3.0e7;

/// Canonical dashed lowercase UUID (`xxxxxxxx-xxxx-xxxx-xxxx-xxxxxxxxxxxx`).
pub fn dashed_uuid(uuid: ojbs_core::apollo::Uuid) -> String {
    let hex = format!("{:032x}", uuid.to_u128());
    format!(
        "{}-{}-{}-{}-{}",
        &hex[0..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..32]
    )
}

/// One row field: controls and the `|` separator removed, trimmed and capped. An empty name
/// falls back to the UUID (the Java side does the same).
fn team_marker_name(name: &str, uuid: &str) -> String {
    let mut clean = String::with_capacity(MAX_TEAM_MARKER_NAME_CHARS);
    let mut chars = 0;
    for ch in name.chars() {
        if chars >= MAX_TEAM_MARKER_NAME_CHARS {
            break;
        }
        if ch == '|' || ch.is_control() {
            continue;
        }
        clean.push(ch);
        chars += 1;
    }
    let clean = clean.trim();
    if clean.is_empty() {
        uuid.chars().take(MAX_TEAM_MARKER_NAME_CHARS).collect()
    } else {
        clean.to_string()
    }
}

/// A world coordinate the Java parser accepts (finite, inside the vanilla border).
fn team_marker_coord(value: f64) -> Option<f64> {
    (value.is_finite() && value.abs() <= MAX_TEAM_MARKER_COORD).then_some(value)
}

/// ARGB marker colour: absent/zero is the default, and a zero alpha is forced opaque.
fn team_marker_color(color: Option<u32>) -> u32 {
    match color {
        None | Some(0) => TEAM_MARKER_DEFAULT_COLOR,
        Some(argb) if argb & 0xFF00_0000 == 0 => argb | 0xFF00_0000,
        Some(argb) => argb,
    }
}

/// One `setTeamMarkers` wire row, or `None` when the member cannot be placed (no UUID, no
/// location, non-finite or out-of-world coordinates).
pub fn team_marker_row(member: &TeamMember) -> Option<String> {
    member.player_uuid?;
    let snapshot = TeamMemberSnapshot::from_apollo(
        member,
        TEAM_MARKER_DEFAULT_HEALTH,
        TEAM_MARKER_DEFAULT_HEALTH,
    );
    let position = snapshot.position?;
    let x = team_marker_coord(position.x)?;
    let y = team_marker_coord(position.y)?;
    let z = team_marker_coord(position.z)?;
    let uuid = dashed_uuid(snapshot.uuid);
    let name = team_marker_name(&snapshot.name, &uuid);
    let color = team_marker_color(snapshot.marker_color);
    Some(format!(
        "{uuid}|{name}|{x}|{y}|{z}|{}|{}|{color}|{}",
        snapshot.health, snapshot.max_health, snapshot.dimension
    ))
}

/// Bound a whole Apollo team snapshot: at most [`MAX_TEAM_MARKER_ROWS`] rows, malformed
/// members skipped.
pub fn team_marker_rows(members: &[TeamMember]) -> Vec<String> {
    let mut rows = Vec::new();
    for member in members {
        if rows.len() >= MAX_TEAM_MARKER_ROWS {
            break;
        }
        if let Some(row) = team_marker_row(member) {
            rows.push(row);
        }
    }
    rows
}

/// FNV signature of the team marker rows (`0` = empty set), for change gating.
pub fn team_marker_signature(rows: &[String]) -> u64 {
    text_signature(rows)
}

/// Push gate: a changed set is pushed, including an empty set that must clear what the
/// helper holds. The first empty set (both `0`) has nothing to clear.
pub fn team_marker_due(now: u64, last: u64) -> bool {
    now != last && (now != 0 || last != 0)
}

/// `Boot.setTeamMarkers(String[])V`: hand the rows to the helper. `id == 0` means the
/// embedded Boot predates the wrapper and counts as handled (never retried).
pub unsafe fn push_team_markers(
    jni: &JniEnvRef<'_>,
    boot: jni::jclass,
    id: usize,
    rows: &[String],
) -> bool {
    if id == 0 {
        return true;
    }
    unsafe {
        push_string_array(
            jni,
            boot,
            id as jni::jmethodID,
            rows,
            MAX_TEAM_MARKER_ROWS,
            ArrayCall::Void,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_helper_classes_are_java_8_classfiles() {
        for (name, bytes) in [
            ("Boot", BOOT_CLASS),
            ("Boot$ByteLoader", BOOT_BYTE_LOADER_CLASS),
            ("OjbsHelper", HELPER_CLASS),
            ("OjbsScreen", SCREEN_CLASS),
            ("OjbsWorld", WORLD_CLASS),
            ("ojbs/Hooks", HOOKS_CLASS),
        ] {
            assert!(bytes.len() > 100, "{name} embedded bytes look too small");
            assert_eq!(&bytes[..4], &[0xCA, 0xFE, 0xBA, 0xBE], "{name} magic");
            let major = u16::from_be_bytes([bytes[6], bytes[7]]);
            assert_eq!(major, 52, "{name} must be Java 8 (major 52)");
        }
    }

    /// Every descriptor declared for one method name in an embedded class file.
    fn declared<'a>(class: &'a ojbs_decomp::classfile::ClassFile, name: &str) -> Vec<&'a str> {
        class
            .methods
            .iter()
            .filter(|method| class.constant_pool().utf8(method.name_index) == Some(name))
            .filter_map(|method| class.constant_pool().utf8(method.descriptor_index))
            .collect()
    }

    /// Descriptors in `init_helper` must match the real Java declarations. A `void`
    /// descriptor on a `boolean` method made every lookup return 0, which silently
    /// disabled the waypoint pass (review 2026-12-18, High finding).
    #[test]
    fn boot_wrapper_descriptors_match_the_java_declarations() {
        let class = ojbs_decomp::classfile::ClassFile::parse(BOOT_CLASS).expect("Boot.class parses");
        let expected = [
            ("clearWaypoints", CLEAR_WAYPOINTS_DESC),
            ("setBeam", SET_BEAM_DESC),
            ("setBorder", SET_BORDER_DESC),
            ("setHighlight", SET_HIGHLIGHT_DESC),
            ("setLabel", SET_LABEL_DESC),
            ("setPreviewQuads", SET_PREVIEW_QUADS_DESC),
            ("drainPreviewEdits", DRAIN_PREVIEW_EDITS_DESC),
            ("getPreviewQuads", GET_PREVIEW_QUADS_DESC),
            ("getPreviewRevision", GET_PREVIEW_REVISION_DESC),
            ("onEntityRender", "(Ljava/lang/Object;DDDF)V"),
        ];
        for (name, descriptor) in expected {
            assert!(
                declared(&class, name).contains(&descriptor),
                "Boot.{name}{descriptor} is missing (agent descriptor mismatch)"
            );
        }
        // Apollo module wrappers are optional at runtime (a helper build without one leaves
        // the cached ID at 0 and the family is skipped once). When the embedded Boot does
        // declare one, the descriptor must match exactly or the lookup silently misses.
        for family in ApolloFamily::ALL {
            let ApolloContract {
                wrapper,
                wrapper_desc,
                ..
            } = family.contract();
            let found = declared(&class, wrapper);
            if found.is_empty() {
                continue;
            }
            assert!(
                found.contains(&wrapper_desc),
                "Boot.{wrapper} declares {found:?}, agent expects {wrapper_desc} ({family:?})"
            );
        }
    }

    /// The setters forwarded to `OjbsWorld` / `OjbsHelper` must exist with exactly the
    /// descriptors the push passes call: the wrapper is optional, the setter is the contract.
    #[test]
    fn apollo_setter_descriptors_match_the_embedded_helper_declarations() {
        let world = ojbs_decomp::classfile::ClassFile::parse(WORLD_CLASS).expect("OjbsWorld parses");
        let helper =
            ojbs_decomp::classfile::ClassFile::parse(HELPER_CLASS).expect("OjbsHelper parses");
        for family in ApolloFamily::ALL {
            let ApolloContract {
                wrapper,
                owner,
                owner_desc,
                ..
            } = family.contract();
            let class = match owner {
                "OjbsWorld" => &world,
                "OjbsHelper" => &helper,
                other => panic!("unknown helper class {other}"),
            };
            // The Boot wrapper forwards to the same-named static setter.
            let found = declared(class, wrapper);
            assert!(
                found.contains(&owner_desc),
                "{owner}.{wrapper} declares {found:?}, push expects {owner_desc} ({family:?})"
            );
        }
    }

    /// The family table is the single source for the wrapper lookups: every entry once, in
    /// discriminant order.
    #[test]
    fn apollo_family_table_is_complete_and_unique() {
        assert_eq!(ApolloFamily::ALL.len(), ApolloFamily::COUNT);
        let mut wrappers: Vec<&str> = Vec::new();
        for family in ApolloFamily::ALL {
            assert_eq!(
                family as usize,
                wrappers.len(),
                "ALL must be in discriminant order"
            );
            let ApolloContract { wrapper, .. } = family.contract();
            assert!(
                !wrappers.contains(&wrapper),
                "duplicate wrapper {wrapper} in the family table"
            );
            wrappers.push(wrapper);
        }
    }

    #[test]
    fn apollo_push_ids_are_indexed_by_family_and_optional() {
        let mut ids = ApolloPushIds::default();
        assert!(!ids.any_present());
        for family in ApolloFamily::ALL {
            assert_eq!(ids.get(family), 0);
        }
        ids.set(ApolloFamily::Title, 0x1234);
        ids.set(ApolloFamily::Holograms, 0x5678);
        assert!(ids.any_present());
        assert_eq!(ids.get(ApolloFamily::Title), 0x1234);
        assert_eq!(ids.get(ApolloFamily::Holograms), 0x5678);
        assert_eq!(ids.get(ApolloFamily::Markers), 0);
    }

    #[test]
    fn apollo_push_gate_selects_only_changed_families() {
        let empty = ApolloRenderPush::default();
        let empty_sig = ApolloPushSignatures::of(&empty);
        assert!(
            ApolloPushMask::pending(&empty_sig, &ApolloPushSignatures::default()).is_empty(),
            "an empty projection has nothing to push"
        );

        let mut push = ApolloRenderPush::default();
        push.glow.push("uuid|color".into());
        let glow_sig = ApolloPushSignatures::of(&push);
        let mask = ApolloPushMask::pending(&glow_sig, &empty_sig);
        assert!(mask.get(ApolloFamily::Glow));
        assert!(!mask.get(ApolloFamily::Holograms));

        // A family that emptied is pushed once more so the helper can clear it.
        let cleared = ApolloPushMask::pending(&empty_sig, &glow_sig);
        assert!(cleared.get(ApolloFamily::Glow));
        assert!(!cleared.get(ApolloFamily::Markers));
    }

    #[test]
    fn apollo_push_merge_keeps_unhandled_families_pending() {
        let last = ApolloPushSignatures::default();
        let push = ApolloRenderPush {
            holograms: vec!["a|0|0|0|0\nline".into()],
            markers: vec!["m|0|0|0|0|0".into()],
            ..Default::default()
        };
        let now = ApolloPushSignatures::of(&push);
        let mask = ApolloPushMask::pending(&now, &last);
        assert!(mask.get(ApolloFamily::Holograms) && mask.get(ApolloFamily::Markers));

        let mut done = ApolloPushMask::default();
        done.set(ApolloFamily::Holograms, true);
        let merged = merge_signatures(&last, &now, &done);
        assert_eq!(
            merged.get(ApolloFamily::Holograms),
            now.get(ApolloFamily::Holograms)
        );
        assert_eq!(
            merged.get(ApolloFamily::Markers),
            0,
            "a family that was not handled is retried"
        );
        let retry = ApolloPushMask::pending(&now, &merged);
        assert!(!retry.get(ApolloFamily::Holograms));
        assert!(retry.get(ApolloFamily::Markers));
    }

    #[test]
    fn notification_keys_identify_cards() {
        let card = NotificationPush {
            title: "A".into(),
            description: "B".into(),
            end_ms: 5,
        };
        let mut later = card.clone();
        later.end_ms = 6;
        assert_eq!(notification_key(&card), notification_key(&card.clone()));
        assert_ne!(notification_key(&card), notification_key(&later));
    }

    #[test]
    fn bounded_entry_truncates_on_char_boundary() {
        assert_eq!(bounded_entry("plain"), "plain");
        let long = "é".repeat(MAX_PUSH_ENTRY_CHARS + 10);
        let cut = bounded_entry(&long);
        assert_eq!(cut.chars().count(), MAX_PUSH_ENTRY_CHARS);
        assert!(long.starts_with(&cut));
    }

    /// The callback host must carry its real name (the rules reference `ojbs.Hooks`) and stay
    /// Java 8 so the 1.8.9 VM can define it through `DefineClass`.
    #[test]
    fn callback_host_is_ojbs_hooks() {
        let class =
            ojbs_decomp::classfile::ClassFile::parse(HOOKS_CLASS).expect("Hooks.class parses");
        assert_eq!(class.major, 52, "ojbs/Hooks must be Java 8 (major 52)");
        assert_eq!(class.name, "ojbs.Hooks");
        assert!(CALLBACK_CLASS_NAMES.contains(&"ojbs/Hooks"));
    }

    /// `ojbs/Hooks` is defined in the game's loader, not in `Boot.ByteLoader`: it must not
    /// reference any of the classes that only exist in the child loader, or app-loader
    /// definition would fail with `NoClassDefFoundError` for a different reason.
    #[test]
    fn callback_host_does_not_depend_on_child_loader_classes() {
        use ojbs_decomp::classfile::CpEntry;

        let class =
            ojbs_decomp::classfile::ClassFile::parse(HOOKS_CLASS).expect("Hooks.class parses");
        let child_only = ["OjbsHelper", "OjbsScreen", "OjbsWorld", "ojbs/ingame/Boot"];
        for slot in class.pool.slots() {
            let Some(CpEntry::Class(name_index)) = slot else {
                continue;
            };
            let name = class.pool.utf8(*name_index).unwrap_or("");
            assert!(
                !child_only.contains(&name),
                "ojbs/Hooks references child-loader class {name}"
            );
        }
    }

    /// The render-rule callbacks must carry exactly the descriptors the rules derive:
    /// `bbj.a(Lpk;FFFFFF)V` head/return injects (`this=true`) and `bjl.b(Lpr;DDD)V` head
    /// cancellable (no receiver). Arming only checks the callback *name*, so a wrong
    /// descriptor would pass the rules test and die with NoSuchMethodError in game.
    #[test]
    fn render_rule_callbacks_match_the_derived_descriptors() {
        let class =
            ojbs_decomp::classfile::ClassFile::parse(HOOKS_CLASS).expect("Hooks.class parses");
        let expected = [
            ("onRenderName", "(Lpr;DDD)Z"),
            ("applyLimbMasks", "(Lbbj;Lpk;FFFFFF)V"),
            ("restoreLimbMasks", "(Lbbj;Lpk;FFFFFF)V"),
        ];
        for (name, descriptor) in expected {
            assert!(
                declared(&class, name).contains(&descriptor),
                "Hooks.{name}{descriptor} is missing (rule callback descriptor mismatch)"
            );
        }
        // The bridge is what lets the app-loader callback reach the child-loader renderer.
        assert!(declared(&class, "registerRenderer").contains(&"(Ljava/lang/Class;)V"));
    }

    /// The preview wrappers are optional at runtime but the helper declaration is the
    /// contract: a renamed or re-typed method would silently disable the Locker preview.
    #[test]
    fn preview_setters_match_the_embedded_helper_declarations() {
        let boot = ojbs_decomp::classfile::ClassFile::parse(BOOT_CLASS).expect("Boot.class parses");
        let world = ojbs_decomp::classfile::ClassFile::parse(WORLD_CLASS).expect("OjbsWorld parses");
        for (name, descriptor) in [
            ("setPreviewQuads", SET_PREVIEW_QUADS_DESC),
            ("drainPreviewEdits", DRAIN_PREVIEW_EDITS_DESC),
            ("getPreviewQuads", GET_PREVIEW_QUADS_DESC),
            ("getPreviewRevision", GET_PREVIEW_REVISION_DESC),
        ] {
            assert!(
                declared(&boot, name).contains(&descriptor),
                "Boot.{name}{descriptor} is missing (agent descriptor mismatch)"
            );
        }
        for (name, descriptor) in [
            ("setPreviewQuads", SET_PREVIEW_QUADS_DESC),
            ("drainPreviewEdits", DRAIN_PREVIEW_EDITS_DESC),
            ("getPreviewQuads", GET_PREVIEW_QUADS_DESC),
            ("getPreviewRevision", GET_PREVIEW_REVISION_DESC),
        ] {
            assert!(
                declared(&world, name).contains(&descriptor),
                "OjbsWorld.{name}{descriptor} is missing (Boot wrapper target)"
            );
        }
    }

    #[test]
    fn preview_request_parses_ring_entry() {
        let request = parse_preview_request("preview|request|10021|DUMMY|12|-5|0.65")
            .expect("valid request");
        assert_eq!(request.cosmetic_id, 10021);
        assert_eq!(request.preset, ojbs_render::preview::CameraPreset::Dummy);
        assert_eq!((request.yaw, request.pitch, request.zoom), (12.0, -5.0, 0.65));

        // The ring folds '|' inside values, so the in-game producer sends ';' fields.
        assert_eq!(
            parse_preview_request("preview|request|10021;DUMMY;12;-5;0.65"),
            Some(request)
        );

        // Preset by index and case-insensitive name, negative drag values accepted.
        assert_eq!(
            parse_preview_request("preview|request|7|0|-35.5|59|2.5")
                .map(|r| r.preset),
            Some(ojbs_render::preview::CameraPreset::Front)
        );
        assert_eq!(
            parse_preview_request("preview|request|7|cloak|0|0|1").map(|r| r.preset),
            Some(ojbs_render::preview::CameraPreset::Cloak)
        );
        assert_eq!(
            parse_preview_request("preview|request|7|11|0|0|1").map(|r| r.preset),
            Some(ojbs_render::preview::CameraPreset::Dummy)
        );
    }

    #[test]
    fn preview_request_rejects_malformed_and_out_of_bounds() {
        for bad in [
            "",
            "cosmetics|equip|10021",
            "preview",
            "preview|request",
            "preview|request|0|DUMMY|0|0|1",
            "preview|request|-4|DUMMY|0|0|1",
            "preview|request|1|NOPE|0|0|1",
            "preview|request|1|99|0|0|1",
            "preview|request|1|DUMMY|0|0",
            "preview|request|1|DUMMY|0|0|1|extra",
            "preview|request|1|DUMMY|NaN|0|1",
            "preview|request|1|DUMMY|0|0|0",
            "preview|request|1|DUMMY|0|91|1",
            "preview|request|1|DUMMY|0|0|9",
        ] {
            assert!(parse_preview_request(bad).is_none(), "{bad:?} must be rejected");
        }
        let long = format!("preview|request|1|DUMMY|0|0|1{}", " ".repeat(200));
        assert!(parse_preview_request(&long).is_none(), "entry cap");
    }

    #[test]
    fn newest_preview_request_skips_the_handled_one() {
        let ring = vec![
            "cosmetics|equip|10021".to_string(),
            "preview|request|10021|DUMMY|0|0|1".to_string(),
            "hud|export-count|1".to_string(),
        ];
        assert_eq!(
            newest_preview_request(&ring, None).map(String::as_str),
            Some("preview|request|10021|DUMMY|0|0|1")
        );
        assert_eq!(
            newest_preview_request(&ring, Some("preview|request|10021|DUMMY|0|0|1")),
            None,
            "the same request is not rebuilt"
        );
        let moved = vec!["preview|request|10021|DUMMY|12|0|1".to_string()];
        assert_eq!(
            newest_preview_request(&moved, Some("preview|request|10021|DUMMY|0|0|1"))
                .map(String::as_str),
            Some("preview|request|10021|DUMMY|12|0|1")
        );
        assert_eq!(newest_preview_request(&[], None), None);
        assert_eq!(
            newest_preview_request(&["no|preview|here".to_string()], None),
            None
        );
    }

    fn sample_quad() -> ojbs_render::preview::PreviewQuad {
        use ojbs_render::model_parts::BodyPart;
        use ojbs_render::preview::{PreviewQuad, QuadKind};
        PreviewQuad {
            positions: [
                [1.0, 2.0, -3.0],
                [4.0, 5.0, -6.0],
                [7.0, 8.0, -9.0],
                [-1.5, -2.5, -0.5],
            ],
            uvs: [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]],
            normal: [0.0, 0.0, 1.0],
            depth: -4.75,
            order: 3,
            part: BodyPart::Head,
            kind: QuadKind::Model,
        }
    }

    #[test]
    fn preview_row_is_the_documented_25_field_form() {
        let row = preview_row(&sample_quad());
        let fields: Vec<&str> = row.split('|').collect();
        assert_eq!(fields.len(), 25, "{row}");
        assert_eq!(&fields[..5], &["p", "3", "head", "model", "-4.7500"]);
        // Four xyz corners then four uv corners, in corner order.
        assert_eq!(&fields[5..8], &["1.000", "2.000", "-3.000"]);
        assert_eq!(&fields[8..11], &["4.000", "5.000", "-6.000"]);
        assert_eq!(&fields[14..17], &["-1.500", "-2.500", "-0.500"]);
        assert_eq!(&fields[17..19], &["0.0000", "0.0000"]);
        assert_eq!(&fields[19..21], &["1.0000", "0.0000"]);
        assert_eq!(&fields[23..25], &["0.0000", "1.0000"]);
        // Every number parses (the Java side uses Float.parseFloat on each field).
        for field in &fields[4..] {
            assert!(field.parse::<f32>().is_ok(), "{field} is not a float");
        }
    }

    #[test]
    fn preview_rows_cap_and_keep_painter_order() {
        let mut quads = Vec::new();
        for order in 0..(MAX_PREVIEW_QUADS + 10) {
            let mut quad = sample_quad();
            quad.order = order;
            quads.push(quad);
        }
        let rows = preview_rows(&quads);
        assert_eq!(rows.len(), MAX_PREVIEW_QUADS);
        assert!(rows[0].starts_with("p|0|"), "first row keeps its order");
        assert!(
            rows[MAX_PREVIEW_QUADS - 1].starts_with(&format!("p|{}|", MAX_PREVIEW_QUADS - 1)),
            "the cap drops the tail, not the head"
        );
    }

    #[test]
    fn preview_builds_from_a_flat_asset_into_rows() {
        use ojbs_render::preview::{build_preview, flat_preview, CameraPreset, FlatAsset, PreviewCamera};
        let asset = flat_preview("test/cape.webp", [64.0, 32.0], FlatAsset::wings());
        let camera = PreviewCamera::new(CameraPreset::Wing);
        let scene = build_preview(&asset, 0.0, &camera).expect("flat preview builds");
        let rows = preview_rows(&scene.quads);
        assert_eq!(rows.len(), 2, "wings are a mirrored pair");
        assert!(rows.iter().all(|row| row.split('|').count() == 25));
        assert!(rows[0].contains("|flat|"), "flat quads carry their kind");
    }

    /// Every callback the embedded rule set arms must be a class this module defines in the
    /// game loader. A rule naming a callback we never define is the `NoClassDefFoundError`
    /// crash this path exists to prevent.
    #[test]
    fn armed_rules_only_reference_app_loader_callback_classes() {
        let lines =
            crate::transformer::parse_rules_text(crate::transformer::EMBEDDED_LUNAR_RULES);
        let (registry, report) = crate::transformer::arm_rules(&lines);
        assert!(!registry.is_empty(), "the embedded Lunar rules must arm");
        assert!(report.armed_count() > 0);
        for rule in &report.armed {
            let Some(callback) = &rule.callback else {
                continue;
            };
            let class = callback.split('#').next().unwrap_or("");
            assert!(
                CALLBACK_CLASS_NAMES.contains(&class),
                "armed rule {} calls {callback}, but {class} is not defined in the app loader",
                rule.spec
            );
        }
    }

    // ---- Team markers ----------------------------------------------------------------------

    use ojbs_core::apollo::{Component, Location, Uuid};

    fn teammate(
        uuid: Option<u128>,
        name: &str,
        world: &str,
        x: f64,
        y: f64,
        z: f64,
        color: Option<u32>,
    ) -> TeamMember {
        TeamMember {
            player_uuid: uuid.map(Uuid::from_u128),
            player_display_name: Some(Component {
                content: name.to_string(),
                ..Default::default()
            }),
            location: Some(Location {
                world: world.to_string(),
                x,
                y,
                z,
            }),
            marker_color: color,
            adventure_json_player_name: String::new(),
        }
    }

    #[test]
    fn team_marker_row_is_the_documented_wire_shape() {
        let row = team_marker_row(&teammate(
            Some(0x1234_5678_9abc_def0_1122_3344_5566_7788),
            "Alex",
            "world",
            12.5,
            64.0,
            -7.25,
            Some(0x0055_FF55),
        ))
        .expect("valid teammate");
        let fields: Vec<&str> = row.split('|').collect();
        assert_eq!(fields.len(), 9, "{row}");
        assert_eq!(fields[0], "12345678-9abc-def0-1122-334455667788");
        assert_eq!(fields[1], "Alex");
        assert_eq!(&fields[2..5], &["12.5", "64", "-7.25"]);
        assert_eq!(&fields[5..7], &["20", "20"], "team.v1 carries no health");
        assert_eq!(fields[7], (0xFF55_FF55u32).to_string());
        assert_eq!(fields[8], "0");
        // Every numeric field parses the way the Java parser reads it.
        for field in &fields[2..] {
            let _: f64 = field.parse().unwrap_or_else(|_| panic!("{field} is not numeric"));
        }
    }

    #[test]
    fn team_marker_dimension_follows_the_apollo_world() {
        let dim = |world: &str| {
            let row = team_marker_row(&teammate(Some(1), "a", world, 0.0, 0.0, 0.0, None)).unwrap();
            row.rsplit('|').next().unwrap().parse::<i32>().unwrap()
        };
        assert_eq!(dim("world"), 0);
        assert_eq!(dim("world_nether"), -1);
        assert_eq!(dim("minecraft:the_nether"), -1);
        assert_eq!(dim("world_the_end"), 1);
        assert_eq!(dim("minecraft:the_end"), 1);
        assert_eq!(dim("unknown_world"), 0, "unrecognised worlds are the overworld");
        assert_eq!(dim(""), 0, "no world name is the overworld");
    }

    #[test]
    fn team_marker_colour_defaults_and_forces_opaque() {
        let colour = |color: Option<u32>| {
            let row = team_marker_row(&teammate(Some(1), "a", "world", 0.0, 0.0, 0.0, color))
                .unwrap();
            row.split('|').nth(7).unwrap().parse::<u32>().unwrap()
        };
        assert_eq!(colour(None), TEAM_MARKER_DEFAULT_COLOR);
        assert_eq!(colour(Some(0)), TEAM_MARKER_DEFAULT_COLOR, "zero is the Java default");
        assert_eq!(colour(Some(0x0012_3456)), 0xFF12_3456, "alpha 0 becomes opaque");
        assert_eq!(colour(Some(0x8012_3456)), 0x8012_3456, "a real alpha is kept");
    }

    #[test]
    fn team_marker_name_is_sanitized_and_bounded() {
        let row =
            team_marker_row(&teammate(Some(1), "a|b\nc", "world", 0.0, 0.0, 0.0, None)).unwrap();
        assert_eq!(row.split('|').nth(1), Some("abc"), "separator and controls stripped");

        let long = "x".repeat(100);
        let row = team_marker_row(&teammate(Some(1), &long, "world", 0.0, 0.0, 0.0, None)).unwrap();
        assert_eq!(
            row.split('|').nth(1).unwrap().chars().count(),
            MAX_TEAM_MARKER_NAME_CHARS
        );

        let mut nameless = teammate(Some(1), "", "world", 0.0, 0.0, 0.0, None);
        nameless.player_display_name = None;
        let row = team_marker_row(&nameless).unwrap();
        // The Java parser caps the UUID fallback at MAX_TEAM_NAME_CHARS too.
        assert_eq!(
            row.split('|').nth(1),
            Some("00000000-0000-0000-0000-00000000"),
            "an empty name falls back to the capped UUID"
        );
    }

    #[test]
    fn team_marker_rows_skip_malformed_members() {
        let mut no_location = teammate(Some(1), "a", "world", 0.0, 0.0, 0.0, None);
        no_location.location = None;
        let rows = team_marker_rows(&[
            teammate(None, "no-uuid", "world", 0.0, 0.0, 0.0, None),
            no_location,
            teammate(Some(2), "nan", "world", f64::NAN, 0.0, 0.0, None),
            teammate(Some(3), "inf", "world", 0.0, f64::INFINITY, 0.0, None),
            teammate(
                Some(4),
                "outside",
                "world",
                MAX_TEAM_MARKER_COORD + 1.0,
                0.0,
                0.0,
                None,
            ),
            teammate(Some(5), "ok", "world", 1.0, 2.0, 3.0, None),
        ]);
        assert_eq!(rows.len(), 1, "{rows:?}");
        assert!(rows[0].starts_with("00000000-0000-0000-0000-000000000005|"));
    }

    #[test]
    fn team_marker_rows_are_capped_at_the_java_limit() {
        let members: Vec<TeamMember> = (0..(MAX_TEAM_MARKER_ROWS + 10))
            .map(|i| teammate(Some(i as u128 + 1), "p", "world", 0.0, 0.0, 0.0, None))
            .collect();
        let rows = team_marker_rows(&members);
        assert_eq!(rows.len(), MAX_TEAM_MARKER_ROWS);
        assert_eq!(MAX_TEAM_MARKER_ROWS, 64, "mirrors OjbsWorld.MAX_TEAM_MARKERS");
        assert!(rows[MAX_TEAM_MARKER_ROWS - 1].starts_with("00000000-0000-0000-0000-000000000040|"));
    }

    #[test]
    fn team_marker_signature_gates_pushes() {
        let a = vec!["u|a|1|2|3|20|20|4294967295|0".to_string()];
        let b = vec!["u|a|1|2|4|20|20|4294967295|0".to_string()];
        let empty: Vec<String> = Vec::new();
        let (sa, sb, se) = (
            team_marker_signature(&a),
            team_marker_signature(&b),
            team_marker_signature(&empty),
        );
        assert_eq!(sa, team_marker_signature(&a.clone()), "same rows, same signature");
        assert_ne!(sa, sb);
        assert_eq!(se, 0, "an empty set has the empty signature");
        assert!(!team_marker_due(se, se), "nothing to push on the first empty set");
        assert!(team_marker_due(sa, se), "a new set is pushed");
        assert!(!team_marker_due(sa, sa), "unchanged rows are not re-pushed");
        assert!(team_marker_due(sb, sa), "changed rows are pushed");
        assert!(team_marker_due(se, sa), "an empty set clears what was pushed");
    }

    #[test]
    fn team_marker_wrappers_match_the_embedded_helper_declarations() {
        let world = ojbs_decomp::classfile::ClassFile::parse(WORLD_CLASS).expect("OjbsWorld parses");
        assert!(
            declared(&world, "setTeamMarkers").contains(&SET_TEAM_MARKERS_DESC),
            "OjbsWorld.setTeamMarkers{SET_TEAM_MARKERS_DESC} is missing"
        );
        // Boot.setTeamMarkers is the optional wrapper: when the embedded Boot declares it
        // the descriptor must match exactly, or the lookup silently returns 0.
        let boot = ojbs_decomp::classfile::ClassFile::parse(BOOT_CLASS).expect("Boot.class parses");
        let found = declared(&boot, "setTeamMarkers");
        if !found.is_empty() {
            assert!(found.contains(&SET_TEAM_MARKERS_DESC));
        }
    }
}
