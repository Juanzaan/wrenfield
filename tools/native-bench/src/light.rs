//! Block-light propagation BFS over a 16x16x16 volume, the shape of
//! `Chunk.checkLight` / `Chunk.recheckGaps` in 1.8.9.
//!
//! Opacity is `0..=15` per block (15 = opaque). A seed is packed
//! `(index << 4) | level`; neighbours receive `level - 1 - opacity` when that
//! beats their current value.

pub const VOLUME: usize = 16 * 16 * 16;
/// Each block can be raised to at most 15 levels, so 4096 * 16 entries bound
/// the queue for one volume.
pub const QUEUE_LEN: usize = VOLUME * 16;

/// Propagate one volume. `light` is the output and must be zeroed by the
/// caller (that reset is part of the measured kernel in both languages).
/// Returns the number of light updates.
pub fn propagate(opacity: &[u8], seeds: &[u32], seed_count: usize, light: &mut [u8], queue: &mut [u32]) -> u32 {
    let mut head = 0usize;
    let mut tail = 0usize;
    let mut updates = 0u32;

    for &seed in seeds.iter().take(seed_count) {
        let idx = (seed >> 4) as usize;
        let level = (seed & 15) as u8;
        if idx >= VOLUME || level == 0 {
            continue;
        }
        if level > light[idx] {
            light[idx] = level;
            if tail < queue.len() {
                queue[tail] = seed;
                tail += 1;
            }
        }
    }

    while head < tail {
        let entry = queue[head];
        head += 1;
        let idx = (entry >> 4) as usize;
        let level = (entry & 15) as u8;
        if level <= 1 {
            continue;
        }
        let x = idx & 15;
        let z = (idx >> 4) & 15;
        let y = idx >> 8;
        let visit = |n: usize, light: &mut [u8], queue: &mut [u32], tail: &mut usize| {
            let drop = 1 + opacity[n] as u32;
            if level as u32 <= drop {
                return;
            }
            let next = level - drop as u8;
            if next > light[n] {
                light[n] = next;
                if *tail < queue.len() {
                    queue[*tail] = ((n as u32) << 4) | next as u32;
                    *tail += 1;
                }
            }
        };
        if x > 0 {
            visit(idx - 1, light, queue, &mut tail);
        }
        if x < 15 {
            visit(idx + 1, light, queue, &mut tail);
        }
        if z > 0 {
            visit(idx - 16, light, queue, &mut tail);
        }
        if z < 15 {
            visit(idx + 16, light, queue, &mut tail);
        }
        if y > 0 {
            visit(idx - 256, light, queue, &mut tail);
        }
        if y < 15 {
            visit(idx + 256, light, queue, &mut tail);
        }
        updates += 1;
    }
    updates
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spreads_through_air_and_stops_at_opaque() {
        let mut opacity = vec![0u8; VOLUME];
        // Wall at x = 8, fully opaque.
        for y in 0..16 {
            for z in 0..16 {
                opacity[(y << 8) | (z << 4) | 8] = 15;
            }
        }
        let seeds = [(1u32 << 4) | 15];
        let mut light = vec![0u8; VOLUME];
        let mut queue = vec![0u32; QUEUE_LEN];
        let updates = propagate(&opacity, &seeds, 1, &mut light, &mut queue);
        assert!(updates > 0);
        assert_eq!(light[1], 15);
        assert_eq!(light[7], 9, "6 steps from the seed");
        assert_eq!(light[8], 0, "the wall itself stays dark");
        assert_eq!(light[9], 0, "nothing leaks past the wall");
    }

    #[test]
    fn zero_seeds_is_a_noop() {
        let opacity = vec![0u8; VOLUME];
        let mut light = vec![0u8; VOLUME];
        let mut queue = vec![0u32; QUEUE_LEN];
        assert_eq!(propagate(&opacity, &[], 0, &mut light, &mut queue), 0);
        assert!(light.iter().all(|&v| v == 0));
    }
}
