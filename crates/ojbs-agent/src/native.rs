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
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, AtomicUsize, Ordering};
use std::sync::Mutex;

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

// =========================================================================
// Local-reference frames
// =========================================================================

/// An opened JNI local-reference frame, closed exactly once.
///
/// `LocalFrame` is the production implementation; the guard below is generic
/// so its pop-once contract is testable without a VM.
pub trait OpenFrame {
    /// Pop the frame, freeing every local reference created inside it.
    fn close(self);
}

impl OpenFrame for LocalFrame<'_> {
    fn close(self) {
        LocalFrame::close(self);
    }
}

/// RAII guard over an open local-reference frame.
///
/// Dropping pops the frame, including on an early return or a panic; [`close`]
/// pops it early. Every local created while the guard lives is released at
/// once, so a callback cannot leak one by forgetting a `delete_local_ref`.
///
/// [`close`]: LocalFrameGuard::close
pub struct LocalFrameGuard<F: OpenFrame> {
    frame: Option<F>,
}

impl<F: OpenFrame> LocalFrameGuard<F> {
    pub fn new(frame: F) -> Self {
        Self { frame: Some(frame) }
    }

    /// Pop the frame now; the later drop does nothing.
    pub fn close(mut self) {
        self.pop();
    }

    fn pop(&mut self) {
        if let Some(frame) = self.frame.take() {
            frame.close();
        }
    }
}

impl<F: OpenFrame> Drop for LocalFrameGuard<F> {
    fn drop(&mut self) {
        self.pop();
    }
}

/// Run `f` inside a JNI local-reference frame with room for `capacity` refs.
///
/// Use at the top of any long-lived entry point that creates locals per item
/// (per packet, per entity): the frame frees all of them on exit, so the
/// manual `delete_local_ref` calls inside become belt-and-braces instead of
/// the only thing standing between the VM and a `JNI local refs ... exceeds
/// capacity` warning. When the VM refuses the frame (OOM), `f` still runs -
/// the work matters more than the frame, and the manual deletes still apply.
pub fn with_local_frame<R>(env: &JniEnv, capacity: jni::jint, f: impl FnOnce() -> R) -> R {
    match env.push_local_frame(capacity) {
        Ok(frame) => {
            let guard = LocalFrameGuard::new(frame);
            let result = f();
            drop(guard);
            result
        }
        Err(_) => f(),
    }
}

// =========================================================================
// Pending exceptions
// =========================================================================

/// The exception operations [`clear_pending_exception`] needs; a fake scripts
/// them in tests.
pub trait ExceptionHost {
    fn exception_check(&self) -> bool;
    fn exception_clear(&self);
}

impl ExceptionHost for JniEnv {
    fn exception_check(&self) -> bool {
        JniEnv::exception_check(self)
    }

    fn exception_clear(&self) {
        JniEnv::exception_clear(self)
    }
}

/// Clear a pending Java exception after a JNI call that reported failure.
///
/// Returns true when an exception was pending and has been cleared. The first
/// occurrence for a `logged` flag prints `context`; later ones stay silent so a
/// hot path cannot flood stderr. Leaving the exception pending would poison the
/// next JNI call on the thread: only a small set of functions is legal then.
pub fn clear_pending_exception(
    host: &impl ExceptionHost,
    logged: &AtomicBool,
    context: &str,
) -> bool {
    if !host.exception_check() {
        return false;
    }
    host.exception_clear();
    if !logged.swap(true, Ordering::Relaxed) {
        eprintln!("[ojbs-agent] {context}; exception cleared");
    }
    true
}

/// Attach the current Rust-owned thread to the VM for the guard's lifetime.
///
/// Only for threads the VM did not attach (workers spawned with
/// `std::thread`). The game's own threads must never be wrapped in this:
/// detaching them would break the VM. A thread that is already attached is
/// borrowed, never detached, so wrapping one by mistake cannot corrupt it.
pub struct AttachedThread {
    vm: *mut jni::JavaVM,
    env: JniEnv,
    attached_here: bool,
}

impl AttachedThread {
    /// Attach as a daemon thread; `None` when the VM refuses.
    ///
    /// Daemon, not plain `AttachCurrentThread`: this thread is ours and may
    /// outlive the game's shutdown, and a non-daemon attachment would keep
    /// the VM from exiting. A daemon attachment still detaches on drop.
    pub unsafe fn attach(env: &JniEnv) -> Option<Self> {
        let vm = env.get_java_vm().ok()?;
        if vm.is_null() {
            return None;
        }
        let mut raw_env: *mut c_void = std::ptr::null_mut();
        let get_env = unsafe { (**vm).GetEnv };
        // Already attached (by the VM or an earlier guard): borrow the env and
        // never detach - the thread outlives this guard.
        if unsafe { get_env(vm, &mut raw_env, jni::JNI_VERSION_1_8) } == jni::JNI_OK {
            let env = unsafe { JniEnv::from_raw(raw_env as *mut jni::JNIEnv) };
            return Some(AttachedThread {
                vm,
                env,
                attached_here: false,
            });
        }
        let attach = unsafe { (**vm).AttachCurrentThreadAsDaemon };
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
// Low-latency Win32 bridge (timer period + raw mouse input)
// =========================================================================
//
// The helper's low-latency block (java/ojbs-helper OjbsHelper, "Low-latency
// mode") resolves these on `ojbs.ingame.Boot` reflectively and treats a
// missing method as "feature unavailable". None of them is gated by
// [`ENABLED`]: the helper only asks when a `-Dojbs.*` property wants the
// feature, and every entry point answers a neutral value when the call cannot
// be made.

/// winmm `TIMERR_NOERROR`.
const TIMERR_NOERROR: u32 = 0;
/// winmm `TIMERR_NOCANDO`: the requested period is invalid or unsupported.
const TIMERR_NOCANDO: u32 = 97;
/// Period held by `timerResolution(true)`, milliseconds.
const TIMER_PERIOD_MILLIS: u32 = 1;

/// Mouse X movement accumulated by the WM_INPUT handler (`rawDX` consumes it).
static RAW_DX: AtomicI32 = AtomicI32::new(0);
/// Mouse Y movement accumulated by the WM_INPUT handler (`rawDY` consumes it).
static RAW_DY: AtomicI32 = AtomicI32::new(0);
/// True while the raw input registration is held; read by the delta getters.
static RAW_ACTIVE: AtomicBool = AtomicBool::new(false);
/// Registration state machine; serialises enable/disable against each other.
static RAW_SESSION: Mutex<RawSession> = Mutex::new(RawSession::new());
/// Previous window procedure, published before the new one can run.
///
/// Never cleared on disable: a `WM_INPUT` already dispatched still chains to
/// the game's procedure through this value.
static OLD_WNDPROC: AtomicUsize = AtomicUsize::new(0);
/// Period currently held through `timeBeginPeriod`, 0 when none.
static TIMER_PERIOD: AtomicU32 = AtomicU32::new(0);

/// Add one delta to an accumulator, saturating instead of wrapping.
///
/// A stalled reader must not flip the sign of the next delta; the counter
/// clamps at the `i32` edges, which takes ~2^31 unread pixels to reach.
fn push_delta(cell: &AtomicI32, delta: i32) {
    let _ = cell.try_update(Ordering::AcqRel, Ordering::Relaxed, |current| {
        Some(current.saturating_add(delta))
    });
}

/// Consume the accumulated delta: returned once, then reset to 0.
fn take_delta(cell: &AtomicI32) -> i32 {
    cell.swap(0, Ordering::Acquire)
}

/// Accumulate one mouse movement (the WM_INPUT path, and the unit-test seam).
fn push_raw_delta(dx: &AtomicI32, dy: &AtomicI32, x: i32, y: i32) {
    push_delta(dx, x);
    push_delta(dy, y);
}

/// One accumulated delta, or `i32::MIN` when raw input is off.
///
/// `i32::MIN` is the helper's "bridge not answering, use the legacy LWJGL
/// delta" sentinel (`OjbsHelper.llRawDelta`), so a disabled registration
/// leaves mouse behaviour identical to having no bridge at all.
fn raw_delta(cell: &AtomicI32) -> i32 {
    if !RAW_ACTIVE.load(Ordering::Acquire) {
        return i32::MIN;
    }
    take_delta(cell)
}

/// Win32 calls the registration state machine needs; a fake implements it in tests.
trait RawWindowOps {
    /// `RegisterRawInputDevices` with `RIDEV_INPUTSINK` for `hwnd`.
    fn register(&mut self, hwnd: isize) -> bool;
    /// `RegisterRawInputDevices` with `RIDEV_REMOVE`.
    fn unregister(&mut self) -> bool;
    /// `SetWindowLongPtrW(GWLP_WNDPROC)`; returns the previous procedure, 0 on failure.
    fn subclass(&mut self, hwnd: isize) -> usize;
    /// Put the previous procedure back.
    fn restore(&mut self, hwnd: isize, old: usize);
}

/// Raw input registration state: at most one window is bound at a time.
struct RawSession {
    hwnd: isize,
    old_proc: usize,
    active: bool,
}

impl RawSession {
    const fn new() -> Self {
        Self {
            hwnd: 0,
            old_proc: 0,
            active: false,
        }
    }

    fn active(&self) -> bool {
        self.active
    }

    /// Bind `hwnd`, tearing down a previous binding first. Idempotent per window.
    fn enable(&mut self, hwnd: isize, ops: &mut impl RawWindowOps) -> bool {
        if hwnd == 0 {
            return false;
        }
        if self.active {
            if self.hwnd == hwnd {
                return true;
            }
            self.disable(ops);
        }
        let old = ops.subclass(hwnd);
        if old == 0 {
            return false;
        }
        self.hwnd = hwnd;
        self.old_proc = old;
        self.active = true;
        if !ops.register(hwnd) {
            // Roll the subclass back: a half-bound window would keep chaining
            // every message through the raw procedure for nothing.
            ops.restore(hwnd, old);
            self.hwnd = 0;
            self.old_proc = 0;
            self.active = false;
            return false;
        }
        true
    }

    /// Release the binding and restore the procedure. Idempotent.
    fn disable(&mut self, ops: &mut impl RawWindowOps) -> bool {
        if !self.active {
            return true;
        }
        let unregistered = ops.unregister();
        ops.restore(self.hwnd, self.old_proc);
        self.active = false;
        // hwnd/old_proc are kept: a message in flight still chains through
        // the published OLD_WNDPROC, and the next enable overwrites both.
        unregistered
    }
}

#[cfg(windows)]
mod win32 {
    //! The Win32 entry points the latency bridge needs, declared by hand:
    //! ojbs-agent does not depend on the `windows` crate (ojbs-hud does), and
    //! this module is the only place in the crate that calls the OS directly.
    #![allow(non_snake_case)]

    use std::ffi::c_void;

    /// Pointer-sized Win32 handles and integers. The JVM on Windows is LLP64
    /// 64-bit, so a `jlong` hwnd round-trips as `isize`.
    pub type Hwnd = isize;
    pub type HrawInput = isize;
    pub type Wparam = usize;
    pub type Lparam = isize;
    pub type Lresult = isize;

    /// `WNDPROC`. Held as `usize` in [`super::OLD_WNDPROC`] so 0 is representable.
    pub type WndProc = unsafe extern "system" fn(Hwnd, u32, Wparam, Lparam) -> Lresult;

    pub const WM_INPUT: u32 = 0x00FF;
    pub const GWLP_WNDPROC: i32 = -4;
    /// Keep receiving WM_INPUT while the window is in the background.
    pub const RIDEV_INPUTSINK: u32 = 0x0000_0100;
    /// Remove the registration: `dwFlags = RIDEV_REMOVE`, `hwndTarget = NULL`.
    pub const RIDEV_REMOVE: u32 = 0x0000_0001;
    pub const RID_INPUT: u32 = 0x1000_0003;
    pub const RIM_TYPEMOUSE: u32 = 0;
    /// `lLastX`/`lLastY` are absolute positions (tablet, RDP), not deltas.
    pub const MOUSE_MOVE_ABSOLUTE: u16 = 0x01;

    /// `RAWINPUTDEVICE` for the mouse usage (generic desktop / mouse).
    #[repr(C)]
    #[derive(Clone, Copy)]
    pub struct RawInputDevice {
        pub usUsagePage: u16,
        pub usUsage: u16,
        pub dwFlags: u32,
        pub hwndTarget: Hwnd,
    }

    /// `RAWINPUTHEADER`.
    #[repr(C)]
    pub struct RawInputHeader {
        pub dwType: u32,
        pub dwSize: u32,
        pub hDevice: isize,
        pub wParam: usize,
    }

    /// `RAWMOUSE` with its button union folded to the 32-bit view.
    #[repr(C)]
    pub struct RawMouse {
        pub usFlags: u16,
        pub _pad: u16,
        pub ulButtons: u32,
        pub ulRawButtons: u32,
        pub lLastX: i32,
        pub lLastY: i32,
        pub ulExtraInformation: u32,
    }

    #[link(name = "winmm")]
    extern "system" {
        pub fn timeBeginPeriod(period: u32) -> u32;
        pub fn timeEndPeriod(period: u32) -> u32;
    }

    #[link(name = "user32")]
    extern "system" {
        pub fn RegisterRawInputDevices(
            devices: *const RawInputDevice,
            count: u32,
            size: u32,
        ) -> i32;
        pub fn GetRawInputData(
            raw: HrawInput,
            command: u32,
            data: *mut c_void,
            size: *mut u32,
            header: u32,
        ) -> u32;
        /// `LONG_PTR SetWindowLongPtrW(HWND, int, LONG_PTR)`: the procedure travels as
        /// `usize` so the "0 on failure" return is representable.
        pub fn SetWindowLongPtrW(hwnd: Hwnd, index: i32, value: usize) -> usize;
        pub fn CallWindowProcW(
            proc: WndProc,
            hwnd: Hwnd,
            msg: u32,
            wparam: Wparam,
            lparam: Lparam,
        ) -> Lresult;
        pub fn DefWindowProcW(
            hwnd: Hwnd,
            msg: u32,
            wparam: Wparam,
            lparam: Lparam,
        ) -> Lresult;
    }
}

/// Largest RAWINPUT message copied out of the queue.
///
/// A mouse report is `RAWINPUTHEADER` (24 bytes on x64) + `RAWMOUSE` (24); HID
/// reports are the only larger ones and they carry no mouse delta.
const RAW_INPUT_MAX: usize = 256;

/// Aligned scratch for one RAWINPUT message: the union needs 8-byte alignment
/// and `GetRawInputData` writes the header followed by the device data.
#[cfg(windows)]
#[repr(C, align(8))]
struct RawInputStorage([u8; RAW_INPUT_MAX]);

/// Address of [`raw_wndproc`], for the self-chain guard and the subclass call.
///
/// The cast goes through a pointer: casting the function item straight to an
/// integer is a lint (the item is zero-sized, the pointer is the real address).
#[cfg(windows)]
fn raw_wndproc_address() -> usize {
    raw_wndproc as *const () as usize
}

/// Window procedure installed over the game window: accumulate WM_INPUT, chain.
#[cfg(windows)]
unsafe extern "system" fn raw_wndproc(
    hwnd: win32::Hwnd,
    msg: u32,
    wparam: win32::Wparam,
    lparam: win32::Lparam,
) -> win32::Lresult {
    if msg == win32::WM_INPUT {
        accumulate_raw_mouse(lparam as win32::HrawInput);
    }
    let old = OLD_WNDPROC.load(Ordering::Acquire);
    if old != 0 && old != raw_wndproc_address() {
        let proc: win32::WndProc = unsafe { std::mem::transmute(old) };
        unsafe { win32::CallWindowProcW(proc, hwnd, msg, wparam, lparam) }
    } else {
        // No previous procedure, or it is ourselves (which would recurse):
        // let the system default handle the message.
        unsafe { win32::DefWindowProcW(hwnd, msg, wparam, lparam) }
    }
}

/// Read one WM_INPUT message and accumulate its relative mouse movement.
///
/// Never panics: a failed size query, a non-mouse device, a message larger
/// than [`RAW_INPUT_MAX`] and an absolute pointing device are all dropped.
#[cfg(windows)]
fn accumulate_raw_mouse(raw: win32::HrawInput) {
    if raw == 0 {
        return;
    }
    let header = std::mem::size_of::<win32::RawInputHeader>() as u32;
    let mut size = 0u32;
    // Size query: pData null returns the byte count, (u32)-1 on error.
    let needed = unsafe {
        win32::GetRawInputData(raw, win32::RID_INPUT, std::ptr::null_mut(), &mut size, header)
    };
    if needed == u32::MAX || needed < header || needed as usize > RAW_INPUT_MAX {
        return;
    }
    let mut storage = RawInputStorage([0u8; RAW_INPUT_MAX]);
    let mut copied = needed;
    let written = unsafe {
        win32::GetRawInputData(
            raw,
            win32::RID_INPUT,
            storage.0.as_mut_ptr() as *mut c_void,
            &mut copied,
            header,
        )
    };
    if written == u32::MAX || written < header + std::mem::size_of::<win32::RawMouse>() as u32 {
        return;
    }
    let header_ref = unsafe { &*(storage.0.as_ptr() as *const win32::RawInputHeader) };
    if header_ref.dwType != win32::RIM_TYPEMOUSE {
        return;
    }
    let mouse =
        unsafe { &*(storage.0.as_ptr().add(header as usize) as *const win32::RawMouse) };
    if mouse.usFlags & win32::MOUSE_MOVE_ABSOLUTE != 0 {
        return;
    }
    push_raw_delta(&RAW_DX, &RAW_DY, mouse.lLastX, mouse.lLastY);
}

/// Production [`RawWindowOps`]: the real Win32 calls.
#[cfg(windows)]
struct Win32RawOps;

#[cfg(windows)]
impl RawWindowOps for Win32RawOps {
    fn register(&mut self, hwnd: isize) -> bool {
        let device = win32::RawInputDevice {
            usUsagePage: 0x01, // generic desktop
            usUsage: 0x02,     // mouse
            dwFlags: win32::RIDEV_INPUTSINK,
            hwndTarget: hwnd,
        };
        unsafe {
            win32::RegisterRawInputDevices(
                &device,
                1,
                std::mem::size_of::<win32::RawInputDevice>() as u32,
            ) != 0
        }
    }

    fn unregister(&mut self) -> bool {
        // Removal is keyed by usage, not window: hwndTarget must be NULL.
        let device = win32::RawInputDevice {
            usUsagePage: 0x01,
            usUsage: 0x02,
            dwFlags: win32::RIDEV_REMOVE,
            hwndTarget: 0,
        };
        unsafe {
            win32::RegisterRawInputDevices(
                &device,
                1,
                std::mem::size_of::<win32::RawInputDevice>() as u32,
            ) != 0
        }
    }

    fn subclass(&mut self, hwnd: isize) -> usize {
        let old =
            unsafe { win32::SetWindowLongPtrW(hwnd, win32::GWLP_WNDPROC, raw_wndproc_address()) };
        // Publish before returning: the next dispatched message may enter the
        // new procedure and must chain to the game's, not to DefWindowProc.
        if old != 0 {
            OLD_WNDPROC.store(old, Ordering::Release);
        }
        old
    }

    fn restore(&mut self, hwnd: isize, old: usize) {
        if old == 0 {
            return;
        }
        // OLD_WNDPROC stays published: a message already in flight still chains.
        unsafe {
            win32::SetWindowLongPtrW(hwnd, win32::GWLP_WNDPROC, old);
        }
    }
}

/// Non-Windows stand-in so the crate keeps building and testing off Windows.
#[cfg(not(windows))]
struct NoRawOps;

#[cfg(not(windows))]
impl RawWindowOps for NoRawOps {
    fn register(&mut self, _hwnd: isize) -> bool {
        false
    }

    fn unregister(&mut self) -> bool {
        true
    }

    fn subclass(&mut self, _hwnd: isize) -> usize {
        0
    }

    fn restore(&mut self, _hwnd: isize, _old: usize) {}
}

/// Hold `period` ms through winmm; `TIMERR_NOERROR` on success.
#[cfg(windows)]
fn begin_timer_period(period: u32) -> u32 {
    let result = unsafe { win32::timeBeginPeriod(period) };
    if result == TIMERR_NOERROR {
        TIMER_PERIOD.store(period, Ordering::Release);
    }
    result
}

#[cfg(not(windows))]
fn begin_timer_period(_period: u32) -> u32 {
    TIMERR_NOCANDO
}

/// Release a period taken by [`begin_timer_period`].
#[cfg(windows)]
fn end_timer_period(period: u32) -> u32 {
    let result = unsafe { win32::timeEndPeriod(period) };
    if result == TIMERR_NOERROR && TIMER_PERIOD.load(Ordering::Acquire) == period {
        TIMER_PERIOD.store(0, Ordering::Release);
    }
    result
}

#[cfg(not(windows))]
fn end_timer_period(_period: u32) -> u32 {
    TIMERR_NOCANDO
}

/// `timerResolution(boolean)` bridge: idempotent hold/release of the 1 ms period.
fn timer_resolution(on: bool) -> bool {
    if on {
        if TIMER_PERIOD.load(Ordering::Acquire) != 0 {
            return true;
        }
        begin_timer_period(TIMER_PERIOD_MILLIS) == TIMERR_NOERROR
    } else {
        let period = TIMER_PERIOD.swap(0, Ordering::AcqRel);
        if period == 0 {
            return true;
        }
        end_timer_period(period) == TIMERR_NOERROR
    }
}

/// Enable/disable the raw mouse registration for `hwnd`.
///
/// Call on the thread that owns the window's message loop (the render thread):
/// the subclass takes effect immediately for dispatched messages.
fn register_raw_input(hwnd: isize, enable: bool) -> bool {
    let Ok(mut session) = RAW_SESSION.lock() else {
        return false;
    };
    #[cfg(windows)]
    let mut ops = Win32RawOps;
    #[cfg(not(windows))]
    let mut ops = NoRawOps;
    if enable {
        let held = session.enable(hwnd, &mut ops);
        RAW_ACTIVE.store(held, Ordering::Release);
        held
    } else {
        let released = session.disable(&mut ops);
        RAW_ACTIVE.store(false, Ordering::Release);
        // Drop deltas queued before the release: a later registration starts clean.
        take_delta(&RAW_DX);
        take_delta(&RAW_DY);
        released
    }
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

/// Run `f`, answering `default` if it panics: nothing may unwind across JNI.
fn guarded<R>(default: R, f: impl FnOnce() -> R) -> R {
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)) {
        Ok(value) => value,
        Err(_) => default,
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

// ---- Low-latency natives -------------------------------------------------
// Not gated by ENABLED: the helper asks only when a -Dojbs.* property wants
// the feature, and a neutral answer means "feature unavailable".

/// `native int timeBeginPeriod(int period)`
unsafe extern "system" fn jni_time_begin_period(
    _env: *mut jni::JNIEnv,
    _class: jni::jclass,
    period: jni::jint,
) -> jni::jint {
    guarded(TIMERR_NOCANDO as jni::jint, || {
        if period <= 0 {
            return TIMERR_NOCANDO as jni::jint;
        }
        begin_timer_period(period as u32) as jni::jint
    })
}

/// `native int timeEndPeriod(int period)`
unsafe extern "system" fn jni_time_end_period(
    _env: *mut jni::JNIEnv,
    _class: jni::jclass,
    period: jni::jint,
) -> jni::jint {
    guarded(TIMERR_NOCANDO as jni::jint, || {
        if period <= 0 {
            return TIMERR_NOCANDO as jni::jint;
        }
        end_timer_period(period as u32) as jni::jint
    })
}

/// `native boolean timerResolution(boolean on)`
unsafe extern "system" fn jni_timer_resolution(
    _env: *mut jni::JNIEnv,
    _class: jni::jclass,
    on: jni::jboolean,
) -> jni::jboolean {
    guarded(0, || u8::from(timer_resolution(on != 0)))
}

/// `native boolean registerRawInput(long hwnd, boolean enable)`
unsafe extern "system" fn jni_register_raw_input(
    _env: *mut jni::JNIEnv,
    _class: jni::jclass,
    hwnd: jni::jlong,
    enable: jni::jboolean,
) -> jni::jboolean {
    guarded(0, || u8::from(register_raw_input(hwnd as isize, enable != 0)))
}

/// `native int rawDX()`
unsafe extern "system" fn jni_raw_dx(
    _env: *mut jni::JNIEnv,
    _class: jni::jclass,
) -> jni::jint {
    guarded(i32::MIN, || raw_delta(&RAW_DX))
}

/// `native int rawDY()`
unsafe extern "system" fn jni_raw_dy(
    _env: *mut jni::JNIEnv,
    _class: jni::jclass,
) -> jni::jint {
    guarded(i32::MIN, || raw_delta(&RAW_DY))
}

// =========================================================================
// RegisterNatives
// =========================================================================

/// Install the kernel table on `class`.
///
/// The class must already declare native methods with exactly these names and
/// descriptors; `RegisterNatives` fails with `NoSuchMethodError` otherwise, and
/// that pending exception is cleared before the error code is returned.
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
        // Low-latency bridge: descriptors mirror the native declarations on
        // ojbs.ingame.Boot (java/ojbs-helper/src/ojbs/ingame/Boot.java).
        jni::JNINativeMethod {
            name: c"timeBeginPeriod".as_ptr(),
            signature: c"(I)I".as_ptr(),
            fnPtr: jni_time_begin_period as *const () as *mut c_void,
        },
        jni::JNINativeMethod {
            name: c"timeEndPeriod".as_ptr(),
            signature: c"(I)I".as_ptr(),
            fnPtr: jni_time_end_period as *const () as *mut c_void,
        },
        jni::JNINativeMethod {
            name: c"timerResolution".as_ptr(),
            signature: c"(Z)Z".as_ptr(),
            fnPtr: jni_timer_resolution as *const () as *mut c_void,
        },
        jni::JNINativeMethod {
            name: c"registerRawInput".as_ptr(),
            signature: c"(JZ)Z".as_ptr(),
            fnPtr: jni_register_raw_input as *const () as *mut c_void,
        },
        jni::JNINativeMethod {
            name: c"rawDX".as_ptr(),
            signature: c"()I".as_ptr(),
            fnPtr: jni_raw_dx as *const () as *mut c_void,
        },
        jni::JNINativeMethod {
            name: c"rawDY".as_ptr(),
            signature: c"()I".as_ptr(),
            fnPtr: jni_raw_dy as *const () as *mut c_void,
        },
    ];
    let result = unsafe { env.register_natives(class, &methods) };
    if let Err(code) = result {
        // RegisterNatives throws NoSuchMethodError when a name/signature does
        // not match a native declaration. Clear it before returning: a pending
        // exception poisons the next JNI call on this thread, and the caller
        // only wants the error code.
        static REGISTER_ERROR_LOGGED: AtomicBool = AtomicBool::new(false);
        clear_pending_exception(
            env,
            &REGISTER_ERROR_LOGGED,
            "RegisterNatives failed (native table does not match the Java declarations)",
        );
        return Err(code);
    }
    Ok(())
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

    // ---- Low-latency bridge -------------------------------------------------

    #[test]
    fn raw_delta_accumulates_and_is_consumed_once() {
        let dx = AtomicI32::new(0);
        let dy = AtomicI32::new(0);
        push_raw_delta(&dx, &dy, 5, -3);
        push_raw_delta(&dx, &dy, 2, 4);
        assert_eq!(take_delta(&dx), 7);
        assert_eq!(take_delta(&dy), 1);
        // A second read sees no motion, not the previous delta again.
        assert_eq!(take_delta(&dx), 0);
        assert_eq!(take_delta(&dy), 0);
    }

    #[test]
    fn raw_delta_saturates_instead_of_wrapping() {
        let dx = AtomicI32::new(i32::MAX - 1);
        let dy = AtomicI32::new(i32::MIN + 1);
        push_raw_delta(&dx, &dy, 10, -10);
        assert_eq!(take_delta(&dx), i32::MAX);
        assert_eq!(take_delta(&dy), i32::MIN);
    }

    #[test]
    fn raw_delta_answers_min_and_keeps_the_value_when_inactive() {
        let was = RAW_ACTIVE.swap(false, Ordering::AcqRel);
        let dx = AtomicI32::new(9);
        assert_eq!(raw_delta(&dx), i32::MIN);
        // Inactive reads do not consume: the delta survives for the next read.
        assert_eq!(dx.load(Ordering::Acquire), 9);
        RAW_ACTIVE.store(was, Ordering::Release);
    }

    /// [`RawWindowOps`] that logs every call instead of touching a window.
    #[derive(Default)]
    struct FakeOps {
        log: Vec<String>,
        registered: bool,
        subclassed: bool,
        old_proc: usize,
        register_result: bool,
    }

    impl FakeOps {
        fn working() -> Self {
            Self {
                old_proc: 0x1000,
                register_result: true,
                ..Self::default()
            }
        }

        fn calls(&self) -> Vec<&str> {
            self.log.iter().map(String::as_str).collect()
        }
    }

    impl RawWindowOps for FakeOps {
        fn register(&mut self, hwnd: isize) -> bool {
            self.log.push(format!("register({hwnd})"));
            if self.register_result {
                self.registered = true;
            }
            self.register_result
        }

        fn unregister(&mut self) -> bool {
            self.log.push("unregister".to_string());
            self.registered = false;
            true
        }

        fn subclass(&mut self, hwnd: isize) -> usize {
            self.log.push(format!("subclass({hwnd})"));
            if self.old_proc == 0 {
                return 0;
            }
            self.subclassed = true;
            self.old_proc
        }

        fn restore(&mut self, hwnd: isize, old: usize) {
            self.log.push(format!("restore({hwnd},{old:#x})"));
            self.subclassed = false;
        }
    }

    #[test]
    fn raw_session_enable_is_idempotent_and_rebinds() {
        let mut session = RawSession::new();
        let mut ops = FakeOps::working();
        assert!(session.enable(42, &mut ops));
        assert!(session.enable(42, &mut ops));
        assert_eq!(ops.calls(), ["subclass(42)", "register(42)"]);

        ops.log.clear();
        // A different window tears the old binding down before binding the new one.
        assert!(session.enable(43, &mut ops));
        assert_eq!(
            ops.calls(),
            ["unregister", "restore(42,0x1000)", "subclass(43)", "register(43)"]
        );
        assert!(ops.registered);
        assert!(ops.subclassed);
    }

    #[test]
    fn raw_session_disable_restores_once() {
        let mut session = RawSession::new();
        let mut ops = FakeOps::working();
        assert!(session.enable(7, &mut ops));
        ops.log.clear();
        assert!(session.disable(&mut ops));
        assert_eq!(ops.calls(), ["unregister", "restore(7,0x1000)"]);
        // Idempotent: a second disable has nothing left to release.
        assert!(session.disable(&mut ops));
        assert_eq!(ops.log.len(), 2);
    }

    #[test]
    fn raw_session_rolls_back_the_subclass_when_registration_fails() {
        let mut session = RawSession::new();
        let mut ops = FakeOps {
            register_result: false,
            ..FakeOps::working()
        };
        assert!(!session.enable(9, &mut ops));
        assert!(!session.active());
        assert_eq!(
            ops.calls(),
            ["subclass(9)", "register(9)", "restore(9,0x1000)"]
        );
    }

    #[test]
    fn raw_session_rejects_a_null_window() {
        let mut session = RawSession::new();
        let mut ops = FakeOps::working();
        assert!(!session.enable(0, &mut ops));
        assert!(ops.log.is_empty());
    }

    // ---- Local-reference frame guard -----------------------------------------

    /// Stand-in for an opened JNI frame: no VM, just the close count.
    struct FakeFrame {
        closes: std::rc::Rc<std::cell::Cell<u32>>,
    }

    impl OpenFrame for FakeFrame {
        fn close(self) {
            self.closes.set(self.closes.get() + 1);
        }
    }

    fn fake_frame() -> (FakeFrame, std::rc::Rc<std::cell::Cell<u32>>) {
        let closes = std::rc::Rc::new(std::cell::Cell::new(0));
        (
            FakeFrame {
                closes: closes.clone(),
            },
            closes,
        )
    }

    #[test]
    fn local_frame_guard_pops_once_on_drop() {
        let (frame, closes) = fake_frame();
        let guard = LocalFrameGuard::new(frame);
        assert_eq!(closes.get(), 0);
        drop(guard);
        assert_eq!(closes.get(), 1);
    }

    #[test]
    fn local_frame_guard_close_is_idempotent_with_drop() {
        let (frame, closes) = fake_frame();
        let guard = LocalFrameGuard::new(frame);
        guard.close();
        assert_eq!(closes.get(), 1);
    }

    #[test]
    fn local_frame_guard_pops_on_panic() {
        let (frame, closes) = fake_frame();
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _guard = LocalFrameGuard::new(frame);
            panic!("callback panicked with the frame open");
        }));
        assert!(result.is_err());
        assert_eq!(closes.get(), 1);
    }

    // ---- Pending-exception clearing ------------------------------------------

    /// Scriptable exception state: `pending` is what ExceptionCheck answers.
    struct FakeExceptionHost {
        pending: std::cell::Cell<bool>,
        clears: std::cell::Cell<u32>,
    }

    impl FakeExceptionHost {
        fn pending() -> Self {
            Self {
                pending: std::cell::Cell::new(true),
                clears: std::cell::Cell::new(0),
            }
        }
    }

    impl ExceptionHost for FakeExceptionHost {
        fn exception_check(&self) -> bool {
            self.pending.get()
        }

        fn exception_clear(&self) {
            self.pending.set(false);
            self.clears.set(self.clears.get() + 1);
        }
    }

    #[test]
    fn clear_pending_exception_clears_and_reports_once() {
        let host = FakeExceptionHost::pending();
        let logged = AtomicBool::new(false);
        assert!(clear_pending_exception(&host, &logged, "test failure"));
        assert!(!host.pending.get());
        assert_eq!(host.clears.get(), 1);
        assert!(logged.load(Ordering::Relaxed));
        // Nothing pending any more: no clear, no second log.
        assert!(!clear_pending_exception(&host, &logged, "test failure"));
        assert_eq!(host.clears.get(), 1);
    }

    #[test]
    fn clear_pending_exception_logs_the_first_occurrence_only() {
        let host = FakeExceptionHost::pending();
        let logged = AtomicBool::new(false);
        assert!(clear_pending_exception(&host, &logged, "first"));
        // A second exception still gets cleared; the log line does not repeat.
        host.pending.set(true);
        assert!(clear_pending_exception(&host, &logged, "second"));
        assert_eq!(host.clears.get(), 2);
        assert!(!host.pending.get());
    }
}
