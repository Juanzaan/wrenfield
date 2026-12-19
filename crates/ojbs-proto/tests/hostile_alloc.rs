//! A hostile count prefix must not turn into a huge allocation.
//!
//! Every collection decoder in `play` reads a count and then allocates for it.
//! A count is untrusted: a five-byte payload can claim two billion entries. The
//! contract (see the `play` module docs) is that hostile input fails with a
//! `PlayError`, never a panic or a hang - and an allocation failure aborts the
//! process, which is worse than either. This test tracks the largest single
//! allocation in the test binary and asserts each hostile packet stays small.
//!
//! It is one test in its own binary on purpose: the allocator counters are
//! process-global, so parallel tests would pollute the measurement.

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering};

use ojbs_proto::play::ClientboundPacket;
use ojbs_proto::varint::write_varint;

struct TrackingAllocator;

/// Largest single allocation requested since the process started.
static MAX_ALLOCATION: AtomicUsize = AtomicUsize::new(0);

unsafe impl GlobalAlloc for TrackingAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        MAX_ALLOCATION.fetch_max(layout.size(), Ordering::Relaxed);
        System.alloc(layout)
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        System.dealloc(ptr, layout)
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        MAX_ALLOCATION.fetch_max(new_size, Ordering::Relaxed);
        System.realloc(ptr, layout, new_size)
    }
}

#[global_allocator]
static ALLOCATOR: TrackingAllocator = TrackingAllocator;

/// One entry really takes at least a byte, so a sane decoder never reserves
/// more than a small multiple of the payload. 64 KiB leaves room for the
/// decoder's own bookkeeping while catching any count-driven reservation.
const MAX_SANE_ALLOCATION: usize = 64 * 1024;

fn varint_payload(prefix: &[u8], count: i32) -> Vec<u8> {
    let mut payload = prefix.to_vec();
    write_varint(&mut payload, count);
    payload
}

/// A count of 200_000 is small enough that the old code allocated (tens of)
/// megabytes successfully, and large enough to be unmistakable here.
const HOSTILE_COUNT: i32 = 200_000;

fn hostile_packets() -> Vec<(&'static str, i32, Vec<u8>)> {
    let mut cases = Vec::new();

    // Multi Block Change: two ints then a record count.
    cases.push((
        "Multi Block Change records",
        0x22,
        varint_payload(&[0u8; 8], HOSTILE_COUNT),
    ));
    // Statistics: a count then (string, varint) pairs.
    cases.push(("Statistics entries", 0x37, varint_payload(&[], HOSTILE_COUNT)));
    // Tab Complete: a count then strings.
    cases.push(("Tab Complete matches", 0x3A, varint_payload(&[], HOSTILE_COUNT)));
    // Map: map id, scale, then an icon count.
    cases.push(("Map icons", 0x34, varint_payload(&[0x00, 0x00], HOSTILE_COUNT)));
    // Explosion: four floats then a record count.
    cases.push(("Explosion records", 0x27, varint_payload(&[0u8; 16], HOSTILE_COUNT)));
    // Entity Properties: entity id then a property count.
    cases.push(("Entity Properties", 0x20, varint_payload(&[0x00], HOSTILE_COUNT)));
    // Teams: name, mode 3, then a player count.
    let mut teams = vec![0x01, b't', 0x03];
    write_varint(&mut teams, HOSTILE_COUNT);
    cases.push(("Teams players", 0x3E, teams));
    // Player List Item: action 4, then an entry count.
    let mut player_list = vec![0x04];
    write_varint(&mut player_list, HOSTILE_COUNT);
    cases.push(("Player List Item entries", 0x38, player_list));

    // Player List Item properties: action 0, one entry, then a property count.
    let mut properties = vec![0x00, 0x01];
    properties.extend_from_slice(&[0u8; 16]); // uuid
    properties.push(0x01); // name "n"
    properties.push(b'n');
    write_varint(&mut properties, HOSTILE_COUNT);
    cases.push(("Player List Item properties", 0x38, properties));

    // Entity Properties modifiers: one property, then a modifier count.
    let mut modifiers = vec![0x00, 0x01, 0x01, b'k'];
    modifiers.extend_from_slice(&0f64.to_be_bytes());
    write_varint(&mut modifiers, HOSTILE_COUNT);
    cases.push(("Entity Properties modifiers", 0x20, modifiers));

    cases
}

#[test]
fn hostile_count_prefixes_do_not_reserve_memory() {
    for (label, id, payload) in hostile_packets() {
        let before = MAX_ALLOCATION.load(Ordering::Relaxed);
        let result = ClientboundPacket::decode(id, &payload);
        let after = MAX_ALLOCATION.load(Ordering::Relaxed);

        assert!(
            result.is_err(),
            "{label}: a truncated payload must fail, got {result:?}"
        );
        let grew = after.saturating_sub(before);
        assert!(
            grew <= MAX_SANE_ALLOCATION,
            "{label}: reserved {grew} bytes for a {} byte payload",
            payload.len()
        );
    }
}
