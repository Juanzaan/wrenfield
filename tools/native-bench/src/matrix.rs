//! 4x4 matrix multiply and SoA point transformation.
//!
//! Matrices are column-major, matching LWJGL's `Matrix4f` and OpenGL:
//! `m[col * 4 + row]`. Transforming a point is therefore
//! `x' = m[0]x + m[4]y + m[8]z + m[12]w`, and so on.

pub fn mul4(a: &[f32; 16], b: &[f32; 16], out: &mut [f32; 16]) {
    for col in 0..4 {
        for row in 0..4 {
            let mut sum = 0.0f32;
            for k in 0..4 {
                sum += a[k * 4 + row] * b[col * 4 + k];
            }
            out[col * 4 + row] = sum;
        }
    }
}

/// Transform `n` points: `out_x[i] = m[0]x + m[4]y + m[8]z + m[12]w`, etc.
/// `out_w` may be omitted; the w component is still computed.
#[allow(clippy::too_many_arguments)]
pub fn transform_soa(
    m: &[f32; 16],
    xs: &[f32],
    ys: &[f32],
    zs: &[f32],
    ws: &[f32],
    out_x: &mut [f32],
    out_y: &mut [f32],
    out_z: &mut [f32],
    out_w: &mut [f32],
) {
    let n = xs.len();
    for i in 0..n {
        let (x, y, z, w) = (xs[i], ys[i], zs[i], ws[i]);
        out_x[i] = m[0] * x + m[4] * y + m[8] * z + m[12] * w;
        out_y[i] = m[1] * x + m[5] * y + m[9] * z + m[13] * w;
        out_z[i] = m[2] * x + m[6] * y + m[10] * z + m[14] * w;
        out_w[i] = m[3] * x + m[7] * y + m[11] * z + m[15] * w;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn identity() -> [f32; 16] {
        let mut m = [0.0; 16];
        for i in 0..4 {
            m[i * 4 + i] = 1.0;
        }
        m
    }

    #[test]
    fn identity_is_neutral() {
        let i = identity();
        let mut out = [0.0; 16];
        mul4(&i, &i, &mut out);
        assert_eq!(out, i);
    }

    #[test]
    fn translation_applies() {
        let mut t = identity();
        t[12] = 10.0;
        t[13] = 20.0;
        t[14] = 30.0;
        let xs = [1.0, 2.0];
        let ys = [0.0, 0.0];
        let zs = [0.0, 0.0];
        let ws = [1.0, 1.0];
        let (mut ox, mut oy, mut oz, mut ow) = ([0.0; 2], [0.0; 2], [0.0; 2], [0.0; 2]);
        transform_soa(&t, &xs, &ys, &zs, &ws, &mut ox, &mut oy, &mut oz, &mut ow);
        assert_eq!(ox, [11.0, 12.0]);
        assert_eq!(oy, [20.0, 20.0]);
        assert_eq!(oz, [30.0, 30.0]);
        assert_eq!(ow, [1.0, 1.0]);
    }
}
