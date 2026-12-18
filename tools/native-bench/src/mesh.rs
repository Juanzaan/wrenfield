//! Chunk-section face culling and quad packing.
//!
//! Input is one or more 16x16x16 sections of `u16` block ids in Minecraft's
//! `y << 8 | z << 4 | x` order (0 = air). A face is emitted when the block is
//! solid and the neighbour is air or outside the section. Each quad writes four
//! packed `u32` vertices:
//!
//! `x(5) | y(5) << 5 | z(5) << 10 | face(3) << 15 | corner(2) << 18`
//!
//! Face order follows 1.8.9: 0 DOWN, 1 UP, 2 NORTH, 3 SOUTH, 4 WEST, 5 EAST.

pub const SECTION_VOLUME: usize = 16 * 16 * 16;
pub const VERTS_PER_QUAD: usize = 4;

/// Per-face corner offsets `[x, y, z]` for the four quad vertices.
const CORNERS: [[[u32; 3]; 4]; 6] = [
    // DOWN (y-)
    [[0, 0, 0], [1, 0, 0], [1, 0, 1], [0, 0, 1]],
    // UP (y+)
    [[0, 1, 0], [0, 1, 1], [1, 1, 1], [1, 1, 0]],
    // NORTH (z-)
    [[0, 0, 0], [0, 1, 0], [1, 1, 0], [1, 0, 0]],
    // SOUTH (z+)
    [[0, 0, 1], [1, 0, 1], [1, 1, 1], [0, 1, 1]],
    // WEST (x-)
    [[0, 0, 0], [0, 0, 1], [0, 1, 1], [0, 1, 0]],
    // EAST (x+)
    [[1, 0, 0], [1, 1, 0], [1, 1, 1], [1, 0, 1]],
];


const NEIGHBOUR_OFFSET: [i32; 6] = [-256, 256, -16, 16, -1, 1];

/// Mesh `sections` sections from `ids`, appending packed vertices to `out`.
/// Returns the number of quads written; stops early when `out` is full.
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
                        // Boundary faces are kept: the neighbouring section is not
                        // part of this call, so it cannot prove the face hidden.
                        let inside = match face {
                            0 => y > 0,
                            1 => y < 15,
                            2 => z > 0,
                            3 => z < 15,
                            4 => x > 0,
                            _ => x < 15,
                        };
                        if inside {
                            let neighbour = (idx as i32 + NEIGHBOUR_OFFSET[face]) as usize;
                            if section[neighbour] != 0 {
                                continue;
                            }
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

/// Fill one section: roughly `fill_percent` of blocks solid, deterministic
/// pattern (checkerboard-ish so faces are actually exposed).
pub fn fill_section(ids: &mut [u16], seed: u32, fill_percent: u32) {
    let mut state = seed | 1;
    for (i, id) in ids.iter_mut().enumerate() {
        state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let solid = (state >> 16) % 100 < fill_percent;
        *id = if solid { 1 + ((i as u16) & 0xff) } else { 0 };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn single_block_emits_six_faces() {
        let mut ids = vec![0u16; SECTION_VOLUME];
        ids[0] = 1;
        let mut out = vec![0u32; 6 * VERTS_PER_QUAD];
        assert_eq!(mesh_sections(&ids, 1, &mut out), 6);
        // First face is DOWN: corner 0 at (0,0,0), face 0, corner 0.
        assert_eq!(out[0], 0);
        // Corner 1 is (1,0,0) => x = 1 in the low five bits, corner 1 above.
        assert_eq!(out[1] & 31, 1);
        assert_eq!(out[1] >> 18, 1);
    }

    #[test]
    fn two_adjacent_blocks_hide_shared_face() {
        let mut ids = vec![0u16; SECTION_VOLUME];
        ids[0] = 1;
        ids[1] = 1; // x = 1
        let mut out = vec![0u32; 10 * VERTS_PER_QUAD];
        assert_eq!(mesh_sections(&ids, 1, &mut out), 10);
    }

    #[test]
    fn respects_output_capacity() {
        let ids = vec![1u16; SECTION_VOLUME];
        // Full section only exposes boundary faces, but 4 quads of room is 4 quads.
        let mut out = vec![0u32; 4 * VERTS_PER_QUAD];
        assert_eq!(mesh_sections(&ids, 1, &mut out), 4);
    }
}
