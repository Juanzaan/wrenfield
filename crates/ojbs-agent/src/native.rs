//! JNI bridge for Rust-accelerated kernels inside the game VM.
//!
//! # Architecture
//!
//! The agent already runs in-process as `ojbs_agent.dll` (JVMTI). This module is
//! the second door into the same library: ordinary JNI native methods, bound
//! with `RegisterNatives` instead of exported `Java_*` symbol names, so the
//! Java side needs nothing but a `native` declaration on a class that already
//! exists (the helper build embeds a fixed class list, so new classes are not
//! an option).
//!
//! - **Binding.** [`register_natives`] installs [`method_table`] on a class the
//!   transform pipeline has prepared. The table is the single source of truth;
//!   the Java declarations and the descriptors here must match exactly.
//! - **Bulk data.** Big numeric arrays cross as direct `ByteBuffer`s
//!   ([`with_direct_buffer`]); anything the Java side already owns as a
//!   primitive array crosses with `GetPrimitiveArrayCritical`
//!   ([`with_critical_array`]).
//! - **Threads.** Kernel calls arrive on VM threads that are already attached:
//!   the render thread, the chunk-rebuild workers, the integrated server.
//!   Rust-owned threads that need to call back use [`AttachedThread`], which
//!   attaches as a daemon and detaches on drop. A thread the VM attached is
//!   never detached by us.
//! - **Inert by default.** [`ENABLED`] is false until a config option or a
//!   transform rule arms a kernel. Every entry point checks it and returns a
//!   neutral value, so merely registering the table changes nothing.
//!
//! # Critical-section rules (JNI spec, enforced by review here)
//!
//! While a `PrimitiveArrayCritical` lease is held the thread must not:
//! call any other JNI function, block on a lock another thread could hold
//! while calling JNI, allocate Java objects, or do file/network I/O. The
//! kernels below only touch the pinned memory. Leases are never nested, and
//! the guard always releases (writeback) before the entry point returns.
//!
//! # When not to cross JNI
//!
//! `tools/native-bench` measured the crossover: a JNI call costs ~25-150 ns
//! on this machine, so a kernel must do at least that much work to win. The
//! measured minimum sizes are recorded next to each kernel. Anything smaller
//! stays in Java - the crossing is more expensive than the loop.

// Inert skeleton: nothing calls into this module until a hook or config option
// arms it, so the whole chain reads as dead code to rustc. Removing this allow
// is the reminder to wire it.
#![allow(dead_code)]

use std::ffi::c_void;
use std::slice;
use std::sync::atomic::{AtomicBool, Ordering};

use jvmti_bindings::prelude::*;

/// Master switch. Set by [`set_enabled`] once a kernel is wired to a hook.
static ENABLED: AtomicBool = AtomicBool::new(false);

pub fn set_enabled(on: bool) {
    ENABLED.store(on, Ordering::Release);
}

pub fn enabled() -> bool {
    ENABLED.load(Ordering::Acquire)
}

// =========================================================================
// Crossings
// =========================================================================

/// Borrow a direct `ByteBuffer`'s memory as `&mut [T]`.
///
/// Capacity is the buffer's byte capacity, so the element count is
/// `capacity / size_of::<T>()`. The borrow is valid only for the duration of
/// the call: the address must never be stored, and the Java buffer must stay
/// reachable until the native method returns.
pub unsafe fn with_direct_buffer<T, R>(
    env: &JniEnv,
    buffer: jni::jobject,
    f: impl FnOnce(&mut [T]) -> R,
) -> Option<R> {
    if buffer.is_null() {
        return None;
    }
    let address = unsafe { env.get_direct_buffer_address(buffer) } as *mut T;
    if address.is_null() {
        return None;
    }
    let capacity = unsafe { env.get_direct_buffer_capacity(buffer) };
    if capacity < 0 {
        return None;
    }
    let count = capacity as usize / std::mem::size_of::<T>();
    let slice = unsafe { slice::from_raw_parts_mut(address, count) };
    Some(f(slice))
}

/// Address and element count of a direct `ByteBuffer`, without a borrow.
///
/// Used by kernels that take several buffers at once (a closure per buffer
/// nests badly). The caller builds the slices and must keep every Java buffer
/// reachable until the entry point returns; passing two buffers that alias the
/// same memory is a caller bug JNI cannot detect.
pub unsafe fn direct_span<T>(env: &JniEnv, buffer: jni::jobject) -> Option<(*mut T, usize)> {
    if buffer.is_null() {
        return None;
    }
    let address = unsafe { env.get_direct_buffer_address(buffer) } as *mut T;
    if address.is_null() {
        return None;
    }
    let capacity = unsafe { env.get_direct_buffer_capacity(buffer) };
    if capacity < 0 {
        return None;
    }
    Some((address, capacity as usize / std::mem::size_of::<T>()))
}

/// Borrow a primitive array inside a JNI critical region.
///
/// The closure runs while the array is pinned (or copied): no JNI calls, no
/// blocking, no allocation inside it. Changes are written back when the guard
/// releases, after the closure returns.
pub unsafe fn with_critical_array<T, R>(
    env: &JniEnv,
    array: jni::jarray,
    f: impl FnOnce(&mut [T]) -> R,
) -> Option<R> {
    if array.is_null() {
        return None;
    }
    let guard = unsafe { env.get_primitive_array_critical(array) }?;
    let pointer = guard.as_ptr() as *mut T;
    if pointer.is_null() {
        return None;
    }
    let result = {
        let slice = unsafe { slice::from_raw_parts_mut(pointer, guard.element_count()) };
        f(slice)
    };
    drop(guard);
    Some(result)
}

/// Attach the current Rust-owned thread to the VM for the guard's lifetime.
///
/// Only for threads the VM did not attach (workers spawned with
/// `std::thread`). The game's own threads must never be wrapped in this:
/// detaching them would break the VM.
pub struct AttachedThread {
    vm: *mut jni::JavaVM,
    env: JniEnv,
    attached_here: bool,
}

impl AttachedThread {
    /// Attach as a daemon thread; `None` when the VM refuses.
    pub unsafe fn attach(env: &JniEnv) -> Option<Self> {
        let vm = env.get_java_vm().ok()?;
        if vm.is_null() {
            return None;
        }
        let mut raw_env: *mut c_void = std::ptr::null_mut();
        let attach = unsafe { (**vm).AttachCurrentThread };
        if unsafe { attach(vm, &mut raw_env, std::ptr::null_mut()) } != jni::JNI_OK {
            return None;
        }
        let env = unsafe { JniEnv::from_raw(raw_env as *mut jni::JNIEnv) };
        Some(AttachedThread {
            vm,
            env,
            attached_here: true,
        })
    }

    pub fn env(&self) -> &JniEnv {
        &self.env
    }
}

impl Drop for AttachedThread {
    fn drop(&mut self) {
        if self.attached_here {
            // Best effort: a failed detach leaks the attachment, which the VM
            // reaps at thread exit; detaching twice would be worse.
            let detach = unsafe { (**self.vm).DetachCurrentThread };
            let _ = unsafe { detach(self.vm) };
        }
    }
}

// =========================================================================
// Kernels
// =========================================================================

/// Column-major 4x4 multiply, then transform SoA points.
///
/// Replaces per-vertex `Matrix4f.transform` work in entity/particle rendering.
/// Crossover: ~128 points per call (below that the JNI crossing dominates).
pub fn transform_points(m: &[f32; 16], xs: &[f32], ys: &[f32], zs: &[f32], ws: &[f32], ox: &mut [f32], oy: &mut [f32], oz: &mut [f32], ow: &mut [f32]) {
    let n = xs.len().min(ys.len()).min(zs.len()).min(ws.len()).min(ox.len()).min(oy.len()).min(oz.len()).min(ow.len());
    for i in 0..n {
        let (x, y, z, w) = (xs[i], ys[i], zs[i], ws[i]);
        ox[i] = m[0] * x + m[4] * y + m[8] * z + m[12] * w;
        oy[i] = m[1] * x + m[5] * y + m[9] * z + m[13] * w;
        oz[i] = m[2] * x + m[6] * y + m[10] * z + m[14] * w;
        ow[i] = m[3] * x + m[7] * y + m[11] * z + m[15] * w;
    }
}

/// Neighbour offsets in `y << 8 | z << 4 | x` space, per face (1.8.9 order:
/// DOWN, UP, NORTH, SOUTH, WEST, EAST).
const NEIGHBOUR_OFFSET: [i32; 6] = [-256, 256, -16, 16, -1, 1];
/// Per-face quad corners `[x, y, z]`.
const CORNERS: [[[u32; 3]; 4]; 6] = [
    [[0, 0, 0], [1, 0, 0], [1, 0, 1], [0, 0, 1]],
    [[0, 1, 0], [0, 1, 1], [1, 1, 1], [1, 1, 0]],
    [[0, 0, 0], [0, 1, 0], [1, 1, 0], [1, 0, 0]],
    [[0, 0, 1], [1, 0, 1], [1, 1, 1], [0, 1, 1]],
    [[0, 0, 0], [0, 0, 1], [0, 1, 1], [0, 1, 0]],
    [[1, 0, 0], [1, 1, 0], [1, 1, 1], [1, 0, 1]],
];
/// Packed vertex: `x(5) | y(5) << 5 | z(5) << 10 | face(3) << 15 | corner(2) << 18`.
pub const VERTS_PER_QUAD: usize = 4;
pub const SECTION_VOLUME: usize = 16 * 16 * 16;

/// Cull hidden faces of `sections` 16x16x16 sections and pack visible quads.
///
/// Replaces the inner loop of `RenderChunk`/`Chunk` block-render passes.
/// Boundary faces are kept because the neighbouring section is not passed in.
/// Crossover: ~1 section per call - already worth one crossing.
pub fn mesh_sections(ids: &[u16], sections: usize, out: &mut [u32]) -> u32 {
    let mut quads = 0u32;
    let mut cursor = 0usize;
    for s in 0..sections {
        let base = s * SECTION_VOLUME;
        if base + SECTION_VOLUME > ids.len() {
            break;
        }
        let section = &ids[base..base + SECTION_VOLUME];
        for y in 0..16u32 {
            for z in 0..16u32 {
                for x in 0..16u32 {
                    let idx = ((y << 8) | (z << 4) | x) as usize;
                    if section[idx] == 0 {
                        continue;
                    }
                    for face in 0..6usize {
                        let inside = match face {
                            0 => y > 0,
                            1 => y < 15,
                            2 => z > 0,
                            3 => z < 15,
                            4 => x > 0,
                            _ => x < 15,
                        };
                        if inside && section[(idx as i32 + NEIGHBOUR_OFFSET[face]) as usize] != 0 {
                            continue;
                        }
                        if cursor + VERTS_PER_QUAD > out.len() {
                            return quads;
                        }
                        let dst = &mut out[cursor..cursor + VERTS_PER_QUAD];
                        for (corner, c) in CORNERS[face].iter().enumerate() {
                            dst[corner] = (x + c[0])
                                | (y + c[1]) << 5
                                | (z + c[2]) << 10
                                | (face as u32) << 15
                                | (corner as u32) << 18;
                        }
                        cursor += VERTS_PER_QUAD;
                        quads += 1;
                    }
                }
            }
        }
    }
    quads
}

/// FNV-1a 64 over bytes - the cheap dirty/signature hash for chunk payloads.
///
/// Crossover: ~512 bytes per call (below that, Java's loop wins).
pub fn hash_bytes(data: &[u8]) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    for &byte in data {
        hash ^= byte as u64;
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

// =========================================================================
// JNI entry points
// =========================================================================

#[inline]
fn env_of(raw: *mut jni::JNIEnv) -> Option<JniEnv> {
    if raw.is_null() {
        None
    } else {
        Some(unsafe { JniEnv::from_raw(raw) })
    }
}

/// `native void ojbsTransformPoints(ByteBuffer m, ByteBuffer xs, ..., int n)`
unsafe extern "system" fn jni_transform(
    raw_env: *mut jni::JNIEnv,
    _class: jni::jclass,
    m: jni::jobject,
    xs: jni::jobject,
    ys: jni::jobject,
    zs: jni::jobject,
    ws: jni::jobject,
    ox: jni::jobject,
    oy: jni::jobject,
    oz: jni::jobject,
    ow: jni::jobject,
    n: jni::jint,
) {
    if !enabled() || n <= 0 {
        return;
    }
    let Some(env) = env_of(raw_env) else {
        return;
    };
    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| unsafe {
        let n = n as usize;
        let Some((m_ptr, m_len)) = direct_span::<f32>(&env, m) else {
            return;
        };
        let Some((xs_ptr, xs_len)) = direct_span::<f32>(&env, xs) else {
            return;
        };
        let Some((ys_ptr, ys_len)) = direct_span::<f32>(&env, ys) else {
            return;
        };
        let Some((zs_ptr, zs_len)) = direct_span::<f32>(&env, zs) else {
            return;
        };
        let Some((ws_ptr, ws_len)) = direct_span::<f32>(&env, ws) else {
            return;
        };
        let Some((ox_ptr, ox_len)) = direct_span::<f32>(&env, ox) else {
            return;
        };
        let Some((oy_ptr, oy_len)) = direct_span::<f32>(&env, oy) else {
            return;
        };
        let Some((oz_ptr, oz_len)) = direct_span::<f32>(&env, oz) else {
            return;
        };
        let Some((ow_ptr, ow_len)) = direct_span::<f32>(&env, ow) else {
            return;
        };
        if m_len < 16
            || xs_len < n
            || ys_len < n
            || zs_len < n
            || ws_len < n
            || ox_len < n
            || oy_len < n
            || oz_len < n
            || ow_len < n
        {
            return;
        }
        let m = slice::from_raw_parts(m_ptr, 16);
        let mut m4 = [0.0f32; 16];
        m4.copy_from_slice(m);
        transform_points(
            &m4,
            slice::from_raw_parts(xs_ptr, n),
            slice::from_raw_parts(ys_ptr, n),
            slice::from_raw_parts(zs_ptr, n),
            slice::from_raw_parts(ws_ptr, n),
            slice::from_raw_parts_mut(ox_ptr, n),
            slice::from_raw_parts_mut(oy_ptr, n),
            slice::from_raw_parts_mut(oz_ptr, n),
            slice::from_raw_parts_mut(ow_ptr, n),
        );
    }));
}

/// `native int ojbsMeshSection(ByteBuffer ids, int sections, ByteBuffer out)`
unsafe extern "system" fn jni_mesh(
    raw_env: *mut jni::JNIEnv,
    _class: jni::jclass,
    ids: jni::jobject,
    sections: jni::jint,
    out: jni::jobject,
) -> jni::jint {
    if !enabled() || sections < 0 {
        return 0;
    }
    let Some(env) = env_of(raw_env) else {
        return 0;
    };
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| unsafe {
        let result = with_direct_buffer::<u16, _>(&env, ids, |ids| {
            with_direct_buffer::<u32, _>(&env, out, |out| {
                mesh_sections(ids, sections as usize, out) as jni::jint
            })
        });
        result.flatten().unwrap_or(0)
    }))
    .unwrap_or(0)
}

/// `native long ojbsHashBytes(byte[] data)`
unsafe extern "system" fn jni_hash(
    raw_env: *mut jni::JNIEnv,
    _class: jni::jclass,
    data: jni::jbyteArray,
) -> jni::jlong {
    if !enabled() {
        return 0;
    }
    let Some(env) = env_of(raw_env) else {
        return 0;
    };
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| unsafe {
        with_critical_array::<u8, _>(&env, data, |data| hash_bytes(data))
            .map(|hash| hash as jni::jlong)
            .unwrap_or(0)
    }))
    .unwrap_or(0)
}

// =========================================================================
// RegisterNatives
// =========================================================================

/// Install the kernel table on `class`.
///
/// The class must already declare native methods with exactly these names and
/// descriptors; `RegisterNatives` fails with `NoSuchMethodError` otherwise.
/// Called once per class from the agent after the class is prepared.
pub unsafe fn register_natives(env: &JniEnv, class: jni::jclass) -> Result<(), jni::jint> {
    if class.is_null() {
        return Err(jni::JNI_EINVAL);
    }
    let methods = [
        jni::JNINativeMethod {
            name: c"ojbsTransformPoints".as_ptr(),
            signature: c"(Ljava/nio/ByteBuffer;Ljava/nio/ByteBuffer;Ljava/nio/ByteBuffer;Ljava/nio/ByteBuffer;Ljava/nio/ByteBuffer;Ljava/nio/ByteBuffer;Ljava/nio/ByteBuffer;Ljava/nio/ByteBuffer;Ljava/nio/ByteBuffer;Ljava/nio/ByteBuffer;I)V".as_ptr(),
            fnPtr: jni_transform as *const () as *mut c_void,
        },
        jni::JNINativeMethod {
            name: c"ojbsMeshSection".as_ptr(),
            signature: c"(Ljava/nio/ByteBuffer;ILjava/nio/ByteBuffer;)I".as_ptr(),
            fnPtr: jni_mesh as *const () as *mut c_void,
        },
        jni::JNINativeMethod {
            name: c"ojbsHashBytes".as_ptr(),
            signature: c"([B)J".as_ptr(),
            fnPtr: jni_hash as *const () as *mut c_void,
        },
    ];
    unsafe { env.register_natives(class, &methods) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn transform_matches_reference() {
        let mut m = [0.0f32; 16];
        for i in 0..4 {
            m[i * 4 + i] = 1.0;
        }
        m[12] = 10.0;
        let xs = [1.0, 2.0];
        let ys = [0.0, 0.0];
        let zs = [0.0, 0.0];
        let ws = [1.0, 1.0];
        let (mut ox, mut oy, mut oz, mut ow) = ([0.0; 2], [0.0; 2], [0.0; 2], [0.0; 2]);
        transform_points(&m, &xs, &ys, &zs, &ws, &mut ox, &mut oy, &mut oz, &mut ow);
        assert_eq!(ox, [11.0, 12.0]);
        assert_eq!(ow, [1.0, 1.0]);
    }

    #[test]
    fn mesh_single_block_emits_six_faces() {
        let mut ids = vec![0u16; SECTION_VOLUME];
        ids[0] = 1;
        let mut out = vec![0u32; 6 * VERTS_PER_QUAD];
        assert_eq!(mesh_sections(&ids, 1, &mut out), 6);
        assert_eq!(out[0], 0);
        assert_eq!(out[1] & 31, 1);
    }

    #[test]
    fn hash_is_stable() {
        assert_eq!(hash_bytes(b""), 0xcbf29ce484222325);
        assert_eq!(hash_bytes(b"a"), 0xaf63dc4c8601ec8c);
    }

    #[test]
    fn inert_until_armed() {
        // The global switch is process-wide; restore it so test order does not
        // leak state into other tests.
        let was = enabled();
        set_enabled(false);
        assert!(!enabled());
        set_enabled(true);
        assert!(enabled());
        set_enabled(was);
    }
}
