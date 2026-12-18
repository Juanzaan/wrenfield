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
//! Everything is exception-safe: failures log once and disable the frame hook, never throwing
//! into the game thread.
//!
//! In-world cosmetics ride the same breakpoint: the background appearance worker publishes a
//! [`RenderScene`](crate::render_scene::RenderScene) under a revision, and
//! [`push_world_scene`] mirrors it into `OjbsWorld` through the `Boot.setWorldTexture /
//! clearWorldAttachments / setWorldModel / addWorldAttachment` wrappers before
//! `Boot.onFrame` draws the frame. [`push_waypoints`] forwards the Apollo beams, borders,
//! block highlights and labels through `Boot.clearWaypoints / setBeam / setBorder /
//! setHighlight / setLabel` when that set changes.

use jvmti_bindings::prelude::*;

use crate::render_scene::{RenderKind, RenderScene};

const BOOT_CLASS: &[u8] = include_bytes!("../../../java/ojbs-helper/out/ojbs/ingame/Boot.class");
const BOOT_BYTE_LOADER_CLASS: &[u8] =
    include_bytes!("../../../java/ojbs-helper/out/ojbs/ingame/Boot$ByteLoader.class");
const HELPER_CLASS: &[u8] = include_bytes!("../../../java/ojbs-helper/out/OjbsHelper.class");
const SCREEN_CLASS: &[u8] = include_bytes!("../../../java/ojbs-helper/out/OjbsScreen.class");
const WORLD_CLASS: &[u8] = include_bytes!("../../../java/ojbs-helper/out/OjbsWorld.class");

/// Boot wrapper descriptors, shared by `init_helper` and the regression test that checks
/// them against the compiled `Boot.class`. A mismatch here silently disables the wrapper.
pub const CLEAR_WAYPOINTS_DESC: &str = "()Z";
pub const SET_BEAM_DESC: &str = "(IIIIZ)Z";
pub const SET_BORDER_DESC: &str = "(IIIII)Z";
pub const SET_HIGHLIGHT_DESC: &str = "(IIIIF)Z";
pub const SET_LABEL_DESC: &str = "(Ljava/lang/String;DDDI)Z";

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
        ] {
            assert!(bytes.len() > 100, "{name} embedded bytes look too small");
            assert_eq!(&bytes[..4], &[0xCA, 0xFE, 0xBA, 0xBE], "{name} magic");
            let major = u16::from_be_bytes([bytes[6], bytes[7]]);
            assert_eq!(major, 52, "{name} must be Java 8 (major 52)");
        }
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
            ("onEntityRender", "(Ljava/lang/Object;DDDF)V"),
        ];
        for (name, descriptor) in expected {
            let found = class.methods.iter().any(|method| {
                class.constant_pool().utf8(method.name_index) == Some(name)
                    && class.constant_pool().utf8(method.descriptor_index) == Some(descriptor)
            });
            assert!(found, "Boot.{name}{descriptor} is missing (agent descriptor mismatch)");
        }
    }
}
