//! Opt-in allocation accounting for the `peak_alloc` score.
//!
//! A library cannot install a global allocator for its consumers, so this is
//! a [`GlobalAlloc`] the *binary* (or a test binary) opts into:
//!
//! ```ignore
//! #[global_allocator]
//! static ALLOC: variant_select::alloc_count::CountingAllocator =
//!     variant_select::alloc_count::CountingAllocator::new();
//! ```
//!
//! Counters are thread-local, so parallel tests do not see each other's
//! allocations and no lock is taken on the allocation path. Without the
//! allocator installed, [`stats`] reports zeros and `peak_alloc` is simply
//! not evidence.

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

thread_local! {
    static ALLOCATED: Cell<usize> = const { Cell::new(0) };
    static LIVE: Cell<usize> = const { Cell::new(0) };
    static PEAK: Cell<usize> = const { Cell::new(0) };
}

/// Snapshot of the calling thread's counters.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AllocStats {
    /// Bytes handed out since the last [`reset`].
    pub allocated: usize,
    /// Maximum live bytes since the last [`reset`].
    pub peak: usize,
}

/// Pass-through allocator that records per-thread byte counts.
pub struct CountingAllocator;

impl CountingAllocator {
    pub const fn new() -> Self {
        Self
    }
}

unsafe impl GlobalAlloc for CountingAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let ptr = System.alloc(layout);
        if !ptr.is_null() {
            record_alloc(layout.size());
        }
        ptr
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        let ptr = System.alloc_zeroed(layout);
        if !ptr.is_null() {
            record_alloc(layout.size());
        }
        ptr
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        System.dealloc(ptr, layout);
        record_dealloc(layout.size());
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        let new_ptr = System.realloc(ptr, layout, new_size);
        if !new_ptr.is_null() {
            record_realloc(layout.size(), new_size);
        }
        new_ptr
    }
}

fn record_alloc(size: usize) {
    let _ = ALLOCATED.try_with(|slot| slot.set(slot.get() + size));
    let _ = LIVE.try_with(|live| {
        let next = live.get() + size;
        live.set(next);
        let _ = PEAK.try_with(|peak| {
            if next > peak.get() {
                peak.set(next);
            }
        });
    });
}

fn record_dealloc(size: usize) {
    let _ = LIVE.try_with(|live| live.set(live.get().saturating_sub(size)));
}

fn record_realloc(old_size: usize, new_size: usize) {
    let _ = ALLOCATED.try_with(|slot| slot.set(slot.get() + new_size));
    let _ = LIVE.try_with(|live| {
        let next = live.get().saturating_add(new_size).saturating_sub(old_size);
        live.set(next);
        let _ = PEAK.try_with(|peak| {
            if next > peak.get() {
                peak.set(next);
            }
        });
    });
}

/// Zero the calling thread's counters.
///
/// Allocations made before the reset are not tracked; a later deallocation of
/// one of them can only lower the live counter to zero, never below.
pub fn reset() {
    let _ = ALLOCATED.try_with(|slot| slot.set(0));
    let _ = LIVE.try_with(|slot| slot.set(0));
    let _ = PEAK.try_with(|slot| slot.set(0));
}

/// Read the calling thread's counters.
pub fn stats() -> AllocStats {
    AllocStats {
        allocated: ALLOCATED.try_with(|slot| slot.get()).unwrap_or(0),
        peak: PEAK.try_with(|slot| slot.get()).unwrap_or(0),
    }
}
