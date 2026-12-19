//! Minimal row-major 4x4 matrix and 3-vector math for the warp stage.
//!
//! Layout matches `ojbs-render`'s `Mat4` (`[[f32; 4]; 4]`, row-major, column
//! vectors: `m * p`), so matrices cross the crate boundary without a transpose.
//!
//! Operations fail closed: singular or non-finite input returns `None` instead
//! of producing a garbage matrix.

/// 2-component vector, used for screen UV.
pub type Vec2 = [f32; 2];
/// 3-component vector, used for world/view positions.
pub type Vec3 = [f32; 3];
/// 4-component homogeneous vector.
pub type Vec4 = [f32; 4];
/// Row-major 4x4 matrix with column vectors (`m * p`), translation in column 3.
pub type Mat4 = [[f32; 4]; 4];

/// Identity 4x4.
pub const IDENTITY: Mat4 = [
    [1.0, 0.0, 0.0, 0.0],
    [0.0, 1.0, 0.0, 0.0],
    [0.0, 0.0, 1.0, 0.0],
    [0.0, 0.0, 0.0, 1.0],
];

/// `a + b`.
pub fn vec3_add(a: Vec3, b: Vec3) -> Vec3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

/// `a - b`.
pub fn vec3_sub(a: Vec3, b: Vec3) -> Vec3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

/// `v * s`.
pub fn vec3_scale(v: Vec3, s: f32) -> Vec3 {
    [v[0] * s, v[1] * s, v[2] * s]
}

/// Dot product.
pub fn vec3_dot(a: Vec3, b: Vec3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// Cross product, right-handed.
pub fn vec3_cross(a: Vec3, b: Vec3) -> Vec3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

/// Euclidean length.
pub fn vec3_length(v: Vec3) -> f32 {
    vec3_dot(v, v).sqrt()
}

/// Unit vector, or `None` for a zero / non-finite vector.
pub fn vec3_normalize(v: Vec3) -> Option<Vec3> {
    let len = vec3_length(v);
    if !len.is_finite() || len <= f32::EPSILON {
        None
    } else {
        Some(vec3_scale(v, 1.0 / len))
    }
}

/// Translation matrix.
pub fn mat4_translation(t: Vec3) -> Mat4 {
    let mut m = IDENTITY;
    m[0][3] = t[0];
    m[1][3] = t[1];
    m[2][3] = t[2];
    m
}

/// Rotation about +X by `radians` (right-handed).
pub fn mat4_rotation_x(radians: f32) -> Mat4 {
    let (s, c) = radians.sin_cos();
    let mut m = IDENTITY;
    m[1][1] = c;
    m[1][2] = -s;
    m[2][1] = s;
    m[2][2] = c;
    m
}

/// Rotation about +Y by `radians` (right-handed).
pub fn mat4_rotation_y(radians: f32) -> Mat4 {
    let (s, c) = radians.sin_cos();
    let mut m = IDENTITY;
    m[0][0] = c;
    m[0][2] = s;
    m[2][0] = -s;
    m[2][2] = c;
    m
}

/// OpenGL-style perspective projection (`gluPerspective`).
///
/// `fov_y_rad` is the full vertical field of view. View-space points between
/// `-near` and `-far` on Z map to NDC depth `[-1, 1]`.
pub fn mat4_perspective(fov_y_rad: f32, aspect: f32, near: f32, far: f32) -> Mat4 {
    let f = 1.0 / (fov_y_rad * 0.5).tan();
    let mut m = [[0.0; 4]; 4];
    m[0][0] = f / aspect;
    m[1][1] = f;
    m[2][2] = (far + near) / (near - far);
    m[2][3] = (2.0 * far * near) / (near - far);
    m[3][2] = -1.0;
    m
}

/// Matrix product `a * b`.
pub fn mat4_mul(a: &Mat4, b: &Mat4) -> Mat4 {
    let mut out = [[0.0f32; 4]; 4];
    for (i, row) in out.iter_mut().enumerate() {
        for (j, cell) in row.iter_mut().enumerate() {
            *cell = (0..4).map(|k| a[i][k] * b[k][j]).sum();
        }
    }
    out
}

/// Matrix-vector product `m * v` with a column vector.
pub fn mat4_mul_vec4(m: &Mat4, v: Vec4) -> Vec4 {
    let mut out = [0.0f32; 4];
    for (i, cell) in out.iter_mut().enumerate() {
        *cell = (0..4).map(|k| m[i][k] * v[k]).sum();
    }
    out
}

/// Transforms a point and divides by W.
///
/// Returns `None` when W is (near) zero or the result is not finite, so a point
/// on the eye plane never turns into an infinity downstream.
pub fn mat4_transform_point(m: &Mat4, p: Vec3) -> Option<Vec3> {
    let v = mat4_mul_vec4(m, [p[0], p[1], p[2], 1.0]);
    if !v.iter().all(|x| x.is_finite()) || v[3].abs() <= f32::EPSILON {
        return None;
    }
    Some([v[0] / v[3], v[1] / v[3], v[2] / v[3]])
}

/// General 4x4 inverse by Gauss-Jordan elimination with partial pivoting.
///
/// The elimination runs in `f64` because view-projection matrices mix a
/// `0.05` near plane with a `256` far plane and lose precision in `f32`.
/// Returns `None` for a singular, non-finite, or numerically singular matrix.
pub fn mat4_inverse(m: &Mat4) -> Option<Mat4> {
    if m.iter().flatten().any(|v| !v.is_finite()) {
        return None;
    }
    let max_abs = m
        .iter()
        .flatten()
        .fold(0.0f64, |acc, v| acc.max((*v as f64).abs()));
    let eps = 1e-12 * max_abs.max(1.0);

    let mut a = [[0.0f64; 8]; 4];
    for i in 0..4 {
        for j in 0..4 {
            a[i][j] = m[i][j] as f64;
        }
        a[i][i + 4] = 1.0;
    }

    for col in 0..4 {
        let mut pivot = col;
        for row in (col + 1)..4 {
            if a[row][col].abs() > a[pivot][col].abs() {
                pivot = row;
            }
        }
        if a[pivot][col].abs() <= eps {
            return None;
        }
        a.swap(pivot, col);

        let inv = 1.0 / a[col][col];
        for v in a[col].iter_mut() {
            *v *= inv;
        }
        let pivot_row = a[col];
        for row in 0..4 {
            if row == col {
                continue;
            }
            let factor = a[row][col];
            if factor == 0.0 {
                continue;
            }
            for j in 0..8 {
                a[row][j] -= factor * pivot_row[j];
            }
        }
    }

    let mut out = [[0.0f32; 4]; 4];
    for i in 0..4 {
        for j in 0..4 {
            out[i][j] = a[i][j + 4] as f32;
        }
    }
    if out.iter().flatten().any(|v| !v.is_finite()) {
        return None;
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_mat_close(a: &Mat4, b: &Mat4, eps: f32) {
        for i in 0..4 {
            for j in 0..4 {
                assert!(
                    (a[i][j] - b[i][j]).abs() <= eps,
                    "mismatch at [{i}][{j}]: {} vs {}",
                    a[i][j],
                    b[i][j]
                );
            }
        }
    }

    #[test]
    fn identity_is_the_multiplicative_unit() {
        let m = mat4_mul(&IDENTITY, &mat4_translation([1.0, 2.0, 3.0]));
        assert_eq!(m, mat4_translation([1.0, 2.0, 3.0]));
    }

    #[test]
    fn transform_point_applies_translation() {
        let p = mat4_transform_point(&mat4_translation([1.0, 2.0, 3.0]), [0.0, 0.0, 0.0]);
        assert_eq!(p, Some([1.0, 2.0, 3.0]));
    }

    #[test]
    fn transform_point_rejects_the_eye_plane() {
        // A projection maps the eye plane to W = 0; no finite point exists there.
        let p = mat4_perspective(70f32.to_radians(), 1.0, 0.05, 256.0);
        assert_eq!(mat4_transform_point(&p, [0.0, 0.0, 0.0]), None);
    }

    #[test]
    fn inverse_round_trips() {
        let m = mat4_mul(
            &mat4_perspective(70f32.to_radians(), 16.0 / 9.0, 0.05, 256.0),
            &mat4_mul(
                &mat4_rotation_x(0.4),
                &mat4_mul(&mat4_rotation_y(-1.2), &mat4_translation([5.0, -2.0, 9.0])),
            ),
        );
        let inv = mat4_inverse(&m).expect("invertible");
        assert_mat_close(&mat4_mul(&m, &inv), &IDENTITY, 1e-5);
        assert_mat_close(&mat4_mul(&inv, &m), &IDENTITY, 1e-5);
    }

    #[test]
    fn inverse_rejects_singular_and_non_finite() {
        let mut m = IDENTITY;
        m[2] = [0.0, 0.0, 0.0, 0.0];
        assert_eq!(mat4_inverse(&m), None);

        let mut m = IDENTITY;
        m[1][1] = f32::NAN;
        assert_eq!(mat4_inverse(&m), None);
    }

    #[test]
    fn perspective_maps_near_and_far_to_ndc_limits() {
        let p = mat4_perspective(90f32.to_radians(), 1.0, 0.05, 100.0);
        let near = mat4_mul_vec4(&p, [0.0, 0.0, -0.05, 1.0]);
        let far = mat4_mul_vec4(&p, [0.0, 0.0, -100.0, 1.0]);
        assert!((near[2] / near[3] + 1.0).abs() < 1e-5);
        assert!((far[2] / far[3] - 1.0).abs() < 1e-5);
        // fov 90, aspect 1: a point one unit off-axis at one unit depth is the screen edge.
        let edge = mat4_mul_vec4(&p, [1.0, 0.0, -1.0, 1.0]);
        assert!((edge[0] / edge[3] - 1.0).abs() < 1e-5);
    }

    #[test]
    fn vector_helpers() {
        assert_eq!(vec3_add([1.0, 2.0, 3.0], [4.0, 5.0, 6.0]), [5.0, 7.0, 9.0]);
        assert_eq!(vec3_sub([1.0, 2.0, 3.0], [4.0, 5.0, 6.0]), [-3.0, -3.0, -3.0]);
        assert_eq!(vec3_dot([1.0, 0.0, 0.0], [0.0, 1.0, 0.0]), 0.0);
        assert_eq!(vec3_cross([1.0, 0.0, 0.0], [0.0, 1.0, 0.0]), [0.0, 0.0, 1.0]);
        assert_eq!(vec3_normalize([0.0, 0.0, 0.0]), None);
        let n = vec3_normalize([0.0, 3.0, 4.0]).unwrap();
        assert!((vec3_length(n) - 1.0).abs() < 1e-6);
    }
}
