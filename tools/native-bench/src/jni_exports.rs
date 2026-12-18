//! JNI entry points for the benchmark harness.
//!
//! This is deliberately the same shape the production agent will use:
//!
//! - one `RegisterNatives` table binds every kernel (the harness's `bind()`),
//! - bulk data crosses as direct `ByteBuffer`s (`GetDirectBufferAddress`),
//! - arrays cross with `GetPrimitiveArrayCritical`, held only for the
//!   arithmetic: no JNI call, allocation, I/O or blocking lock inside.
//!
//! All functions are `extern "system"` and null-check every handle.

use std::ffi::c_void;
use std::slice;

use jvmti_bindings::prelude::*;

use crate::{collision, compress, frustum, light, matrix, mesh};

#[inline]
unsafe fn direct<'a, T>(env: &JniEnv, buffer: jni::jobject) -> Option<&'a mut [T]> {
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
    Some(unsafe { slice::from_raw_parts_mut(address, count) })
}

#[inline]
unsafe fn critical<'g, T>(guard: &'g PrimitiveArrayCritical<'_>) -> &'g mut [T] {
    unsafe { slice::from_raw_parts_mut(guard.as_ptr() as *mut T, guard.element_count()) }
}

#[inline]
fn env_of(raw: *mut jni::JNIEnv) -> Option<JniEnv> {
    if raw.is_null() {
        None
    } else {
        Some(unsafe { JniEnv::from_raw(raw) })
    }
}

// =========================================================================
// Kernel entry points (registered, not name-mangled)
// =========================================================================

unsafe extern "system" fn collision_entry(
    raw_env: *mut jni::JNIEnv,
    _class: jni::jclass,
    boxes: jni::jobject,
    count: jni::jint,
    ex0: jni::jfloat,
    ey0: jni::jfloat,
    ez0: jni::jfloat,
    ex1: jni::jfloat,
    ey1: jni::jfloat,
    ez1: jni::jfloat,
    dx: jni::jfloat,
    dy: jni::jfloat,
    dz: jni::jfloat,
    out: jni::jobject,
) -> jni::jint {
    let Some(env) = env_of(raw_env) else {
        return -1;
    };
    let Some(boxes) = (unsafe { direct::<f32>(&env, boxes) }) else {
        return -1;
    };
    let Some(out) = (unsafe { direct::<f32>(&env, out) }) else {
        return -1;
    };
    if out.len() < 3 || count < 0 {
        return -1;
    }
    let count = count as usize;
    if boxes.len() < count * collision::BOX_STRIDE {
        return -1;
    }
    let entity = [ex0, ey0, ez0, ex1, ey1, ez1];
    let motion = [dx, dy, dz];
    let mut clipped = [0.0f32; 3];
    let overlaps = collision::sweep(&boxes[..count * collision::BOX_STRIDE], &entity, &motion, &mut clipped);
    out[0] = clipped[0];
    out[1] = clipped[1];
    out[2] = clipped[2];
    overlaps as jni::jint
}

unsafe extern "system" fn frustum_entry(
    raw_env: *mut jni::JNIEnv,
    _class: jni::jclass,
    planes: jni::jobject,
    boxes: jni::jobject,
    count: jni::jint,
    mask: jni::jintArray,
) -> jni::jint {
    let Some(env) = env_of(raw_env) else {
        return -1;
    };
    let Some(planes) = (unsafe { direct::<f32>(&env, planes) }) else {
        return -1;
    };
    let Some(boxes) = (unsafe { direct::<f32>(&env, boxes) }) else {
        return -1;
    };
    if count < 0 || planes.len() < 24 {
        return -1;
    }
    let count = count as usize;
    if boxes.len() < count * 6 {
        return -1;
    }
    let Some(guard) = (unsafe { env.get_primitive_array_critical(mask) }) else {
        return -1;
    };
    let visible = {
        let words = unsafe { critical::<jni::jint>(&guard) };
        if words.len() < (count + 31) / 32 {
            drop(guard);
            return -1;
        }
        frustum::cull(&planes[..24], &boxes[..count * 6], count, words)
    };
    drop(guard);
    visible as jni::jint
}

#[allow(clippy::too_many_arguments)]
unsafe extern "system" fn transform_entry(
    raw_env: *mut jni::JNIEnv,
    _class: jni::jclass,
    mat_a: jni::jobject,
    mat_b: jni::jobject,
    xs: jni::jobject,
    ys: jni::jobject,
    zs: jni::jobject,
    ws: jni::jobject,
    ox: jni::jobject,
    oy: jni::jobject,
    oz: jni::jobject,
    ow: jni::jobject,
    n: jni::jint,
) -> () {
    let Some(env) = env_of(raw_env) else {
        return;
    };
    if n <= 0 {
        return;
    }
    let n = n as usize;
    let (Some(mat_a), Some(mat_b)) = (unsafe { direct::<f32>(&env, mat_a) }, unsafe { direct::<f32>(&env, mat_b) }) else {
        return;
    };
    if mat_a.len() < 16 || mat_b.len() < 16 {
        return;
    }
    let (Some(xs), Some(ys), Some(zs), Some(ws)) = (
        unsafe { direct::<f32>(&env, xs) },
        unsafe { direct::<f32>(&env, ys) },
        unsafe { direct::<f32>(&env, zs) },
        unsafe { direct::<f32>(&env, ws) },
    ) else {
        return;
    };
    let (Some(ox), Some(oy), Some(oz), Some(ow)) = (
        unsafe { direct::<f32>(&env, ox) },
        unsafe { direct::<f32>(&env, oy) },
        unsafe { direct::<f32>(&env, oz) },
        unsafe { direct::<f32>(&env, ow) },
    ) else {
        return;
    };
    if xs.len() < n || ys.len() < n || zs.len() < n || ws.len() < n {
        return;
    }
    if ox.len() < n || oy.len() < n || oz.len() < n || ow.len() < n {
        return;
    }
    let mut a = [0.0f32; 16];
    let mut b = [0.0f32; 16];
    a.copy_from_slice(&mat_a[..16]);
    b.copy_from_slice(&mat_b[..16]);
    let mut m = [0.0f32; 16];
    matrix::mul4(&a, &b, &mut m);
    matrix::transform_soa(
        &m,
        &xs[..n],
        &ys[..n],
        &zs[..n],
        &ws[..n],
        &mut ox[..n],
        &mut oy[..n],
        &mut oz[..n],
        &mut ow[..n],
    );
}

unsafe extern "system" fn mesh_entry(
    raw_env: *mut jni::JNIEnv,
    _class: jni::jclass,
    ids: jni::jobject,
    sections: jni::jint,
    out: jni::jobject,
) -> jni::jint {
    let Some(env) = env_of(raw_env) else {
        return -1;
    };
    let Some(ids) = (unsafe { direct::<u16>(&env, ids) }) else {
        return -1;
    };
    let Some(out) = (unsafe { direct::<u32>(&env, out) }) else {
        return -1;
    };
    if sections < 0 {
        return -1;
    }
    let sections = sections as usize;
    if ids.len() < sections * mesh::SECTION_VOLUME {
        return -1;
    }
    mesh::mesh_sections(ids, sections, out) as jni::jint
}

unsafe extern "system" fn light_entry(
    raw_env: *mut jni::JNIEnv,
    _class: jni::jclass,
    opacity: jni::jobject,
    seeds: jni::jobject,
    seed_count: jni::jint,
    reps: jni::jint,
    out_light: jni::jobject,
) -> jni::jint {
    let Some(env) = env_of(raw_env) else {
        return -1;
    };
    let Some(opacity) = (unsafe { direct::<u8>(&env, opacity) }) else {
        return -1;
    };
    let Some(seeds) = (unsafe { direct::<u32>(&env, seeds) }) else {
        return -1;
    };
    let Some(out_light) = (unsafe { direct::<u8>(&env, out_light) }) else {
        return -1;
    };
    if reps < 0 || seed_count < 0 || opacity.len() < light::VOLUME || out_light.len() < light::VOLUME {
        return -1;
    }
    let seeds = &seeds[..(seed_count as usize).min(seeds.len())];
    let mut queue = vec![0u32; light::QUEUE_LEN];
    let mut updates = 0u32;
    for _ in 0..reps as usize {
        out_light[..light::VOLUME].fill(0);
        updates = updates.wrapping_add(light::propagate(opacity, seeds, seeds.len(), out_light, &mut queue));
    }
    updates as jni::jint
}

unsafe extern "system" fn hash_entry(
    raw_env: *mut jni::JNIEnv,
    _class: jni::jclass,
    data: jni::jbyteArray,
) -> jni::jlong {
    let Some(env) = env_of(raw_env) else {
        return 0;
    };
    let Some(guard) = (unsafe { env.get_primitive_array_critical(data) }) else {
        return 0;
    };
    let hash = {
        let bytes = unsafe { critical::<u8>(&guard) };
        compress::fnv1a64(bytes)
    };
    drop(guard);
    hash as jni::jlong
}

thread_local! {
    static DEFLATER: std::cell::RefCell<Option<compress::Deflater>> = const { std::cell::RefCell::new(None) };
}

unsafe extern "system" fn deflate_entry(
    raw_env: *mut jni::JNIEnv,
    _class: jni::jclass,
    data: jni::jbyteArray,
    out: jni::jobject,
    level: jni::jint,
) -> jni::jint {
    let Some(env) = env_of(raw_env) else {
        return -1;
    };
    let Some(out) = (unsafe { direct::<u8>(&env, out) }) else {
        return -1;
    };
    // Take the compressor before the critical region so nothing can block
    // inside it (the harness is single-threaded, but the rule is the rule).
    let written = DEFLATER.with(|cell| {
        let mut slot = cell.borrow_mut();
        let deflater = slot.get_or_insert_with(|| compress::Deflater::new(level.max(0) as u32));
        let Some(guard) = (unsafe { env.get_primitive_array_critical(data) }) else {
            return -1;
        };
        let written = {
            let bytes = unsafe { critical::<u8>(&guard) };
            deflater.deflate(bytes, out) as jni::jint
        };
        drop(guard);
        written
    });
    written
}

// =========================================================================
// RegisterNatives
// =========================================================================

/// Fixed-cost probe: measures what one JNI crossing costs with no work in it.
unsafe extern "system" fn nop_entry(_raw_env: *mut jni::JNIEnv, _class: jni::jclass) -> jni::jint {
    0
}

/// The function table. The CStr literals are `'static`, so the raw pointers
/// stay valid for the life of the JVM.
fn method_table() -> Vec<jni::JNINativeMethod> {
    vec![
        jni::JNINativeMethod {
            name: c"nop".as_ptr(),
            signature: c"()I".as_ptr(),
            fnPtr: nop_entry as *const () as *mut c_void,
        },
        jni::JNINativeMethod {
            name: c"collision".as_ptr(),
            signature: c"(Ljava/nio/ByteBuffer;IFFFFFFFFFLjava/nio/ByteBuffer;)I".as_ptr(),
            fnPtr: collision_entry as *const () as *mut c_void,
        },
        jni::JNINativeMethod {
            name: c"frustum".as_ptr(),
            signature: c"(Ljava/nio/ByteBuffer;Ljava/nio/ByteBuffer;I[I)I".as_ptr(),
            fnPtr: frustum_entry as *const () as *mut c_void,
        },
        jni::JNINativeMethod {
            name: c"transform".as_ptr(),
            signature: c"(Ljava/nio/ByteBuffer;Ljava/nio/ByteBuffer;Ljava/nio/ByteBuffer;Ljava/nio/ByteBuffer;Ljava/nio/ByteBuffer;Ljava/nio/ByteBuffer;Ljava/nio/ByteBuffer;Ljava/nio/ByteBuffer;Ljava/nio/ByteBuffer;Ljava/nio/ByteBuffer;I)V".as_ptr(),
            fnPtr: transform_entry as *const () as *mut c_void,
        },
        jni::JNINativeMethod {
            name: c"mesh".as_ptr(),
            signature: c"(Ljava/nio/ByteBuffer;ILjava/nio/ByteBuffer;)I".as_ptr(),
            fnPtr: mesh_entry as *const () as *mut c_void,
        },
        jni::JNINativeMethod {
            name: c"light".as_ptr(),
            signature: c"(Ljava/nio/ByteBuffer;Ljava/nio/ByteBuffer;IILjava/nio/ByteBuffer;)I".as_ptr(),
            fnPtr: light_entry as *const () as *mut c_void,
        },
        jni::JNINativeMethod {
            name: c"hash".as_ptr(),
            signature: c"([B)J".as_ptr(),
            fnPtr: hash_entry as *const () as *mut c_void,
        },
        jni::JNINativeMethod {
            name: c"deflate".as_ptr(),
            signature: c"([BLjava/nio/ByteBuffer;I)I".as_ptr(),
            fnPtr: deflate_entry as *const () as *mut c_void,
        },
    ]
}

/// `static native void bind();` - installs the kernel table on `NativeBench`.
#[no_mangle]
pub unsafe extern "system" fn Java_NativeBench_bind(
    raw_env: *mut jni::JNIEnv,
    class: jni::jclass,
) {
    let Some(env) = env_of(raw_env) else {
        return;
    };
    let methods = method_table();
    if let Err(code) = unsafe { env.register_natives(class, &methods) } {
        eprintln!("[native-bench] RegisterNatives failed: {code}");
    }
}
