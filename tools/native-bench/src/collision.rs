//! AABB collision sweep, mirroring Minecraft 1.8.9 `Entity.moveEntity`:
//!
//! 1. Expand the entity box by the motion vector and collect the boxes that
//!    intersect it (`World.getCollidingBoundingBoxes`).
//! 2. For each axis, in X/Y/Z order, clip the motion against every collected
//!    box using the *unmoved* entity box (`AxisAlignedBB.calculateXOffset` and
//!    friends).
//!
//! The flat box layout is `[min_x, min_y, min_z, max_x, max_y, max_z]`.

pub const BOX_STRIDE: usize = 6;

#[inline]
fn intersects(
    min_x: f32,
    min_y: f32,
    min_z: f32,
    max_x: f32,
    max_y: f32,
    max_z: f32,
    b: &[f32],
) -> bool {
    max_x > b[0] && min_x < b[3] && max_y > b[1] && min_y < b[4] && max_z > b[2] && min_z < b[5]
}

/// Sweep `boxes` against `entity` (flat 6 floats) with motion `motion`.
/// Writes the clipped motion into `out` (3 floats) and returns the number of
/// boxes in the broadphase set.
pub fn sweep(boxes: &[f32], entity: &[f32; 6], motion: &[f32; 3], out: &mut [f32; 3]) -> u32 {
    let (min_x, min_y, min_z) = (entity[0], entity[1], entity[2]);
    let (max_x, max_y, max_z) = (entity[3], entity[4], entity[5]);
    let (dx, dy, dz) = (motion[0], motion[1], motion[2]);

    // Broadphase: expanded by the whole motion, exactly like getCollidingBoundingBoxes.
    let ex0 = min_x + dx.min(0.0);
    let ey0 = min_y + dy.min(0.0);
    let ez0 = min_z + dz.min(0.0);
    let ex1 = max_x + dx.max(0.0);
    let ey1 = max_y + dy.max(0.0);
    let ez1 = max_z + dz.max(0.0);

    let mut overlaps = 0u32;
    let mut clip_x = dx;
    let mut clip_y = dy;
    let mut clip_z = dz;

    // Pass 1: count the broadphase set (what the Java code materialises as a List).
    for b in boxes.chunks_exact(BOX_STRIDE) {
        if intersects(ex0, ey0, ez0, ex1, ey1, ez1, b) {
            overlaps += 1;
        }
    }

    // Pass 2: per-axis clipping against the unmoved box.
    for b in boxes.chunks_exact(BOX_STRIDE) {
        if max_y > b[1] && min_y < b[4] && max_z > b[2] && min_z < b[5] {
            if clip_x > 0.0 && max_x <= b[0] {
                let d = b[0] - max_x;
                if d < clip_x {
                    clip_x = d;
                }
            } else if clip_x < 0.0 && min_x >= b[3] {
                let d = b[3] - min_x;
                if d > clip_x {
                    clip_x = d;
                }
            }
        }
    }
    for b in boxes.chunks_exact(BOX_STRIDE) {
        if max_x > b[0] && min_x < b[3] && max_z > b[2] && min_z < b[5] {
            if clip_y > 0.0 && max_y <= b[1] {
                let d = b[1] - max_y;
                if d < clip_y {
                    clip_y = d;
                }
            } else if clip_y < 0.0 && min_y >= b[4] {
                let d = b[4] - min_y;
                if d > clip_y {
                    clip_y = d;
                }
            }
        }
    }
    for b in boxes.chunks_exact(BOX_STRIDE) {
        if max_x > b[0] && min_x < b[3] && max_y > b[1] && min_y < b[4] {
            if clip_z > 0.0 && max_z <= b[2] {
                let d = b[2] - max_z;
                if d < clip_z {
                    clip_z = d;
                }
            } else if clip_z < 0.0 && min_z >= b[5] {
                let d = b[5] - min_z;
                if d > clip_z {
                    clip_z = d;
                }
            }
        }
    }

    out[0] = clip_x;
    out[1] = clip_y;
    out[2] = clip_z;
    overlaps
}

#[cfg(test)]
mod tests {
    use super::*;

    fn box_at(x: f32, y: f32, z: f32) -> [f32; 6] {
        [x, y, z, x + 1.0, y + 1.0, z + 1.0]
    }

    #[test]
    fn clips_against_wall() {
        // Entity at origin moving +X into a wall whose min_x is 2.0.
        let boxes = [2.0, -1.0, -1.0, 3.0, 1.0, 1.0];
        let entity = [-0.3, 0.0, -0.3, 0.3, 1.8, 0.3];
        let mut out = [0.0; 3];
        let hits = sweep(&boxes, &entity, &[5.0, 0.0, 0.0], &mut out);
        assert_eq!(hits, 1);
        assert!((out[0] - 1.7).abs() < 1e-5, "clipped to the wall face");
        assert_eq!(out[1], 0.0);
        assert_eq!(out[2], 0.0);
    }

    #[test]
    fn misses_disjoint_boxes() {
        let boxes = box_at(10.0, 10.0, 10.0);
        let entity = [0.0; 6];
        let mut out = [0.0; 3];
        assert_eq!(sweep(&boxes, &entity, &[1.0, 1.0, 1.0], &mut out), 0);
        assert_eq!(out, [1.0, 1.0, 1.0]);
    }
}
