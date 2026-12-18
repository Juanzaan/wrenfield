//! Frustum culling for chunk sections and entity boxes, mirroring
//! `net.minecraft.client.renderer.culling.Frustum` (1.8.9).
//!
//! `planes` is 6 planes of `[a, b, c, d]` (24 floats); a box is 6 floats
//! `[min_x, min_y, min_z, max_x, max_y, max_z]`. A box survives when, for every
//! plane, the plane's positive vertex is on the inside.

/// Cull `count` boxes, writing a bitmask (`ceil(count / 32)` ints) and
/// returning the number of visible boxes.
pub fn cull(planes: &[f32], boxes: &[f32], count: usize, mask: &mut [i32]) -> u32 {
    let mut visible = 0u32;
    for word in mask.iter_mut() {
        *word = 0;
    }
    for i in 0..count {
        let b = &boxes[i * 6..i * 6 + 6];
        let mut inside = true;
        for p in planes.chunks_exact(4) {
            let px = if p[0] > 0.0 { b[3] } else { b[0] };
            let py = if p[1] > 0.0 { b[4] } else { b[1] };
            let pz = if p[2] > 0.0 { b[5] } else { b[2] };
            if p[0] * px + p[1] * py + p[2] * pz + p[3] < 0.0 {
                inside = false;
                break;
            }
        }
        if inside {
            visible += 1;
            mask[i >> 5] |= 1 << (i & 31);
        }
    }
    visible
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unit_planes() -> [f32; 24] {
        [
            1.0, 0.0, 0.0, 1.0, // x >= -1
            -1.0, 0.0, 0.0, 1.0, // x <= 1
            0.0, 1.0, 0.0, 1.0, // y >= -1
            0.0, -1.0, 0.0, 1.0, // y <= 1
            0.0, 0.0, 1.0, 1.0, // z >= -1
            0.0, 0.0, -1.0, 1.0, // z <= 1
        ]
    }

    #[test]
    fn keeps_inside_drops_outside() {
        let planes = unit_planes();
        let boxes = [
            -0.5, -0.5, -0.5, 0.5, 0.5, 0.5, // inside
            3.0, 0.0, 0.0, 4.0, 1.0, 1.0, // to the right
        ];
        let mut mask = [0i32; 1];
        assert_eq!(cull(&planes, &boxes, 2, &mut mask), 1);
        assert_eq!(mask[0], 1);
    }

    #[test]
    fn straddling_box_survives() {
        let planes = unit_planes();
        let boxes = [-2.0, -0.5, -0.5, 0.5, 0.5, 0.5];
        let mut mask = [0i32; 1];
        assert_eq!(cull(&planes, &boxes, 1, &mut mask), 1);
    }
}
