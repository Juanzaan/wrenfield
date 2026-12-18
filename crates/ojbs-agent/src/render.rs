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
//! In-world cosmetics (phase 1) ride the same breakpoint: the background appearance worker
//! publishes a [`RenderScene`](crate::render_scene::RenderScene) under a revision, and
//! [`push_world_scene`] mirrors it into `OjbsWorld` through the `Boot.setWorldTexture /
//! clearWorldAttachments / addWorldAttachment` wrappers before `Boot.onFrame` draws the frame.

use jvmti_bindings::prelude::*;

use crate::render_scene::RenderScene;

const BOOT_CLASS: &[u8] = include_bytes!("../../../java/ojbs-helper/out/ojbs/ingame/Boot.class");
const BOOT_BYTE_LOADER_CLASS: &[u8] =
    include_bytes!("../../../java/ojbs-helper/out/ojbs/ingame/Boot$ByteLoader.class");
const HELPER_CLASS: &[u8] = include_bytes!("../../../java/ojbs-helper/out/OjbsHelper.class");
const SCREEN_CLASS: &[u8] = include_bytes!("../../../java/ojbs-helper/out/OjbsScreen.class");
const WORLD_CLASS: &[u8] = include_bytes!("../../../java/ojbs-helper/out/OjbsWorld.class");

/// Cached JNI handles for `ojbs.ingame.Boot`. Raw JNI pointers are stored as `usize` so the
/// agent struct stays `Send + Sync`. Cosmetics setter IDs and world-renderer wrapper IDs are
/// `0` when the embedded helper predates them (tolerated: the agent simply skips that push).
pub struct RenderHelper {
    boot: usize,
    on_frame: usize,
    set_hud_cosmetics: usize,
    set_cosmetics_panel: usize,
    set_world_texture: usize,
    clear_world_attachments: usize,
    add_world_attachment: usize,
}

impl RenderHelper {
    pub fn boot(&self) -> jni::jclass {
        self.boot as jni::jclass
    }

    pub fn on_frame(&self) -> jni::jmethodID {
        self.on_frame as jni::jmethodID
    }

    pub fn set_hud_cosmetics(&self) -> jni::jmethodID {
        self.set_hud_cosmetics as jni::jmethodID
    }

    pub fn set_cosmetics_panel(&self) -> jni::jmethodID {
        self.set_cosmetics_panel as jni::jmethodID
    }

    pub fn set_world_texture(&self) -> jni::jmethodID {
        self.set_world_texture as jni::jmethodID
    }

    pub fn clear_world_attachments(&self) -> jni::jmethodID {
        self.clear_world_attachments as jni::jmethodID
    }

    pub fn add_world_attachment(&self) -> jni::jmethodID {
        self.add_world_attachment as jni::jmethodID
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
}

/// True when both cached `Boot` cosmetics setter IDs were resolved during [`init_helper`].
pub fn supports_cosmetics(set_hud: jni::jmethodID, set_panel: jni::jmethodID) -> bool {
    !set_hud.is_null() && !set_panel.is_null()
}

/// True when all three cached `OjbsWorld` wrapper IDs were resolved during [`init_helper`].
pub fn supports_world(
    set_texture: jni::jmethodID,
    clear_attachments: jni::jmethodID,
    add_attachment: jni::jmethodID,
) -> bool {
    !set_texture.is_null() && !clear_attachments.is_null() && !add_attachment.is_null()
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
    set_texture: jni::jmethodID,
    clear_attachments: jni::jmethodID,
    add_attachment: jni::jmethodID,
    scene: &RenderScene,
) -> bool {
    unsafe {
        if !supports_world(set_texture, clear_attachments, add_attachment) {
            return false;
        }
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
            let args = [
                jni::jvalue { l: uuid as jni::jobject },
                jni::jvalue { l: kind as jni::jobject },
                jni::jvalue { i: att.texture_slot as jni::jint },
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
            let set_world_texture = optional_static_method(
                jni,
                boot_cls,
                c"setWorldTexture",
                c"(IIIII[B)Z",
            );
            let clear_world = optional_static_method(
                jni,
                boot_cls,
                c"clearWorldAttachments",
                c"()Z",
            );
            let add_world = optional_static_method(
                jni,
                boot_cls,
                c"addWorldAttachment",
                c"(Ljava/lang/String;Ljava/lang/String;IJ)Z",
            );
            let global = jni.new_global_ref(boot_cls);
            if global.is_null() {
                return None;
            }
            Some(RenderHelper {
                boot: global as usize,
                on_frame: on_frame as usize,
                set_hud_cosmetics: set_hud,
                set_cosmetics_panel: set_panel,
                set_world_texture,
                clear_world_attachments: clear_world,
                add_world_attachment: add_world,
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
}
