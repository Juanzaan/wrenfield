//! Reverse reprojection of screen pixels between two view-projection matrices.
//!
//! # Depth
//!
//! [`Depth`] is either the raw depth-buffer value ([`Depth::Window`]) or a
//! positive eye-space distance ([`Depth::Linear`]). Unprojection never needs the
//! near/far range: window depth goes straight into NDC Z, and linear depth is
//! solved against the W row of the inverse matrix (see
//! [`ndc_z_for_linear_depth`]). The range is only needed to convert between the
//! two representations ([`window_to_linear`], [`linear_to_window`]).
//!
//! # Direction
//!
//! [`reproject`] is the gather direction used to build a warp map: given a pixel
//! of the *current* frame it returns where that content lives in the *previous*
//! frame (unproject with the current matrix, project with the previous one).
//! [`reproject_forward`] is its inverse: where a previous-frame pixel lands in
//! the current frame (unproject with the previous matrix, project with the
//! current one).

use super::math::{mat4_inverse, mat4_mul_vec4, Mat4, Vec3};

/// A depth value: window-space (non-linear) or linear eye-space.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Depth {
    /// Depth-buffer value, `0` at the near plane and `1` at the far plane.
    Window(f32),
    /// Positive distance along the view axis, in world units.
    Linear(f32),
}

impl Depth {
    /// Whether the value can describe a point in front of the camera.
    pub fn is_valid(self) -> bool {
        match self {
            Self::Window(z) => z.is_finite() && (0.0..=1.0).contains(&z),
            Self::Linear(d) => d.is_finite() && d > 0.0,
        }
    }

    /// Linear eye-space distance for a perspective projection with this near/far range.
    pub fn linear(self, near: f32, far: f32) -> f32 {
        match self {
            Self::Window(z) => window_to_linear(z, near, far),
            Self::Linear(d) => d,
        }
    }

    /// Window depth for a perspective projection with this near/far range.
    pub fn window(self, near: f32, far: f32) -> f32 {
        match self {
            Self::Window(z) => z,
            Self::Linear(d) => linear_to_window(d, near, far),
        }
    }
}

/// Converts a depth-buffer value to eye-space distance.
///
/// `z_ndc = (far + near) / (far - near) - 2 * far * near / ((far - near) * d)`
/// inverted for `d`, in the algebraically equal but numerically stable form
/// `d = 2 * near * far / (far * (1 - z_ndc) + near * (1 + z_ndc))`.
/// Values outside `[0, 1]` extrapolate outside `[near, far]`.
pub fn window_to_linear(z: f32, near: f32, far: f32) -> f32 {
    let ndc = 2.0 * z - 1.0;
    (2.0 * near * far) / (far * (1.0 - ndc) + near * (1.0 + ndc))
}

/// Converts an eye-space distance to a depth-buffer value.
pub fn linear_to_window(distance: f32, near: f32, far: f32) -> f32 {
    let ndc =
        (far * (1.0 - near / distance) + near * (1.0 - far / distance)) / (far - near);
    (ndc + 1.0) * 0.5
}

/// Tunables for the reprojection.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WarpParams {
    /// Relative eye-depth change above which a sample is flagged as a
    /// disocclusion, e.g. `0.02` for 2 %. Compare with [`relative_depth_delta`].
    pub depth_tolerance: f32,
}

impl Default for WarpParams {
    fn default() -> Self {
        Self {
            depth_tolerance: 0.02,
        }
    }
}

/// Outcome of reprojecting one pixel.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Reprojection {
    /// Reprojected source UV, `Some` whenever the point is in front of both
    /// cameras and finite. It may fall outside `[0, 1]`; the flag says so and a
    /// sampler clamps it. `None` when the pixel cannot be mapped at all.
    pub uv: Option<(f32, f32)>,
    /// The sample must not be trusted: outside `[0, 1]`, outside the depth
    /// range, behind the camera, non-finite, or a depth discontinuity.
    pub disoccluded: bool,
    /// Relative eye-depth difference between the two frames, `0` for a
    /// rotation-only delta, infinite for a rejected pixel.
    pub depth_delta: f32,
}

impl Reprojection {
    /// A pixel that could not be mapped.
    pub const REJECTED: Self = Self {
        uv: None,
        disoccluded: true,
        depth_delta: f32::INFINITY,
    };

    /// Usable sample: a UV exists and nothing flagged it.
    pub fn is_valid(&self) -> bool {
        self.uv.is_some() && !self.disoccluded
    }
}

/// Relative difference of two positive depths, `|a - b| / max(|a|, |b|)`.
///
/// Infinite when both are zero or the denominator is not finite.
pub fn relative_depth_delta(a: f32, b: f32) -> f32 {
    let denom = a.abs().max(b.abs());
    if !denom.is_finite() || denom <= f32::EPSILON {
        return f32::INFINITY;
    }
    (a - b).abs() / denom
}

/// Unprojects a screen pixel with a depth value through an inverse view-projection.
///
/// `uv` is top-left origin with v down. Returns `None` when the depth is invalid,
/// the pixel is behind the eye plane, or the result is not finite.
pub fn unproject_uv(uv: (f32, f32), depth: Depth, inverse_vp: &Mat4) -> Option<Vec3> {
    if !depth.is_valid() || !uv.0.is_finite() || !uv.1.is_finite() {
        return None;
    }
    let ndc_x = uv.0 * 2.0 - 1.0;
    let ndc_y = 1.0 - uv.1 * 2.0;
    let ndc_z = match depth {
        Depth::Window(z) => z * 2.0 - 1.0,
        Depth::Linear(distance) => ndc_z_for_linear_depth(inverse_vp, ndc_x, ndc_y, distance)?,
    };
    let q = mat4_mul_vec4(inverse_vp, [ndc_x, ndc_y, ndc_z, 1.0]);
    // q.w is the reciprocal eye distance: positive in front of the camera.
    if !q.iter().all(|v| v.is_finite()) || q[3] <= 0.0 {
        return None;
    }
    Some([q[0] / q[3], q[1] / q[3], q[2] / q[3]])
}

/// NDC Z whose unprojected point sits `distance` in front of the camera.
///
/// For a perspective matrix the homogeneous W of `invVP * (x, y, z, 1)` is
/// affine in `z`, and the eye distance of the normalised point is `1 / W`. So
/// `1 / distance = a * z + b` and the solution is one division. `None` when
/// `a` is ~zero (an orthographic or degenerate projection).
fn ndc_z_for_linear_depth(
    inverse_vp: &Mat4,
    ndc_x: f32,
    ndc_y: f32,
    distance: f32,
) -> Option<f32> {
    let a = inverse_vp[3][2];
    let b = inverse_vp[3][0] * ndc_x + inverse_vp[3][1] * ndc_y + inverse_vp[3][3];
    let row_scale = inverse_vp[3]
        .iter()
        .fold(1.0f32, |acc, v| acc.max(v.abs()));
    if a.abs() <= 1e-7 * row_scale || !a.is_finite() {
        return None;
    }
    let z = (1.0 / distance - b) / a;
    z.is_finite().then_some(z)
}

/// Gather: source UV in the previous frame for a pixel of the current frame.
///
/// `depth` is the depth of the destination pixel in the current frame.
/// Unprojects with `cur_vp`, projects with `prev_vp`.
pub fn reproject(
    dest_uv: (f32, f32),
    depth: Depth,
    prev_vp: &Mat4,
    cur_vp: &Mat4,
    params: &WarpParams,
) -> Reprojection {
    let Some(inverse) = mat4_inverse(cur_vp) else {
        return Reprojection::REJECTED;
    };
    warp_pixel(dest_uv, depth, &inverse, cur_vp, prev_vp, params)
}

/// Scatter: UV in the current frame for a pixel of the previous frame.
///
/// `depth` is the depth of the source pixel in the previous frame.
/// Unprojects with `prev_vp`, projects with `cur_vp`.
pub fn reproject_forward(
    src_uv: (f32, f32),
    depth: Depth,
    prev_vp: &Mat4,
    cur_vp: &Mat4,
    params: &WarpParams,
) -> Reprojection {
    let Some(inverse) = mat4_inverse(prev_vp) else {
        return Reprojection::REJECTED;
    };
    warp_pixel(src_uv, depth, &inverse, prev_vp, cur_vp, params)
}

fn warp_pixel(
    uv: (f32, f32),
    depth: Depth,
    inverse_from: &Mat4,
    from_vp: &Mat4,
    to_vp: &Mat4,
    params: &WarpParams,
) -> Reprojection {
    let Some(world) = unproject_uv(uv, depth, inverse_from) else {
        return Reprojection::REJECTED;
    };
    let world4 = [world[0], world[1], world[2], 1.0];
    let from_clip = mat4_mul_vec4(from_vp, world4);
    let to_clip = mat4_mul_vec4(to_vp, world4);
    classify(&to_clip, from_clip[3], params)
}

fn classify(clip: &[f32; 4], source_depth: f32, params: &WarpParams) -> Reprojection {
    if !clip.iter().all(|v| v.is_finite()) || clip[3] <= 0.0 {
        return Reprojection::REJECTED;
    }
    let w = clip[3];
    let depth_delta = relative_depth_delta(source_depth, w);
    let ndc = [clip[0] / w, clip[1] / w, clip[2] / w];
    if !ndc.iter().all(|v| v.is_finite()) {
        return Reprojection::REJECTED;
    }
    let uv = ((ndc[0] + 1.0) * 0.5, (1.0 - ndc[1]) * 0.5);
    let outside = !(0.0..=1.0).contains(&uv.0)
        || !(0.0..=1.0).contains(&uv.1)
        || !(-1.0..=1.0).contains(&ndc[2]);
    Reprojection {
        uv: Some(uv),
        disoccluded: outside || depth_delta > params.depth_tolerance,
        depth_delta,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::warp::camera::Camera;
    use crate::warp::math::vec3_add;

    fn camera(yaw: f32, pitch: f32) -> Camera {
        Camera {
            yaw,
            pitch,
            ..Camera::default()
        }
    }

    fn params() -> WarpParams {
        WarpParams::default()
    }

    #[test]
    fn window_and_linear_depth_round_trip() {
        for &(near, far) in &[(0.05f32, 256.0f32), (0.1, 1000.0)] {
            for &d in &[near, 1.0f32, 8.0, 64.0, far] {
                let z = linear_to_window(d, near, far);
                assert!((window_to_linear(z, near, far) - d).abs() <= 1e-3 * d.max(1.0));
            }
        }
        assert!((window_to_linear(0.0, 0.05, 256.0) - 0.05).abs() < 1e-5);
        assert!((window_to_linear(1.0, 0.05, 256.0) - 256.0).abs() < 1e-3);
    }

    #[test]
    fn depth_validity() {
        assert!(Depth::Window(0.5).is_valid());
        assert!(!Depth::Window(-0.1).is_valid());
        assert!(!Depth::Window(1.1).is_valid());
        assert!(Depth::Linear(3.0).is_valid());
        assert!(!Depth::Linear(0.0).is_valid());
        assert!(!Depth::Linear(f32::NAN).is_valid());
    }

    #[test]
    fn identity_delta_is_identity_mapping() {
        let c = camera(0.0, 0.0);
        let vp = c.view_projection();
        for depth in [Depth::Linear(10.0), Depth::Window(0.2)] {
            let r = reproject((0.3, 0.7), depth, &vp, &vp, &params());
            let uv = r.uv.expect("in front");
            assert!((uv.0 - 0.3).abs() < 1e-5, "{uv:?}");
            assert!((uv.1 - 0.7).abs() < 1e-5, "{uv:?}");
            assert!(!r.disoccluded);
            assert!(r.depth_delta < 1e-5);
            assert!(r.is_valid());
        }
    }

    #[test]
    fn yaw_shifts_horizontally() {
        let prev = camera(0.0, 0.0);
        let cur = camera(1.0, 0.0);
        let (pvp, cvp) = (prev.view_projection(), cur.view_projection());
        let r = reproject((0.5, 0.5), Depth::Linear(10.0), &pvp, &cvp, &params());
        let (u, v) = r.uv.unwrap();
        // Turning right makes the centre sample come from the right of centre.
        assert!(u > 0.5, "u = {u}");
        assert!((v - 0.5).abs() < 1e-5, "v = {v}");

        let cur = camera(-1.0, 0.0);
        let r = reproject((0.5, 0.5), Depth::Linear(10.0), &pvp, &cur.view_projection(), &params());
        assert!(r.uv.unwrap().0 < 0.5);
    }

    #[test]
    fn pitch_shifts_vertically() {
        let prev = camera(0.0, 0.0);
        let cur = camera(0.0, 1.0);
        let r = reproject(
            (0.5, 0.5),
            Depth::Linear(10.0),
            &prev.view_projection(),
            &cur.view_projection(),
            &params(),
        );
        let (u, v) = r.uv.unwrap();
        // Looking further down samples from below the centre, v grows downward.
        assert!(v > 0.5, "v = {v}");
        assert!((u - 0.5).abs() < 1e-5, "u = {u}");
    }

    #[test]
    fn fov_change_scales_about_centre() {
        let mut prev = camera(0.0, 0.0);
        prev.fov = 70.0;
        let mut cur = camera(0.0, 0.0);
        cur.fov = 90.0;
        let r = reproject(
            (0.75, 0.5),
            Depth::Linear(10.0),
            &prev.view_projection(),
            &cur.view_projection(),
            &params(),
        );
        let expected = 0.5 + 0.25 * (45f32.to_radians().tan() / 35f32.to_radians().tan());
        assert!((r.uv.unwrap().0 - expected).abs() < 1e-4, "{:?}", r.uv);
        assert!((r.uv.unwrap().1 - 0.5).abs() < 1e-5);
    }

    #[test]
    fn behind_camera_is_rejected() {
        let prev = camera(0.0, 0.0);
        let cur = camera(180.0, 0.0);
        let r = reproject(
            (0.5, 0.5),
            Depth::Linear(10.0),
            &prev.view_projection(),
            &cur.view_projection(),
            &params(),
        );
        assert_eq!(r.uv, None);
        assert!(r.disoccluded);
        assert!(!r.is_valid());
    }

    #[test]
    fn depth_jump_is_disoccluded() {
        let prev = camera(0.0, 0.0);
        let mut cur = camera(0.0, 0.0);
        cur.position = [0.0, 0.0, 10.0];
        let r = reproject(
            (0.5, 0.5),
            Depth::Linear(5.0),
            &prev.view_projection(),
            &cur.view_projection(),
            &params(),
        );
        let (u, v) = r.uv.unwrap();
        assert!((u - 0.5).abs() < 1e-5 && (v - 0.5).abs() < 1e-5);
        assert!(r.disoccluded);
        assert!((r.depth_delta - 10.0 / 15.0).abs() < 1e-4, "{}", r.depth_delta);

        let tolerant = WarpParams {
            depth_tolerance: 0.9,
        };
        let r = reproject(
            (0.5, 0.5),
            Depth::Linear(5.0),
            &prev.view_projection(),
            &cur.view_projection(),
            &tolerant,
        );
        assert!(!r.disoccluded);
    }

    #[test]
    fn off_screen_is_flagged_not_dropped() {
        let prev = camera(0.0, 0.0);
        let mut cur = camera(0.0, 0.0);
        cur.position = [30.0, 0.0, 0.0];
        let r = reproject(
            (0.5, 0.5),
            Depth::Linear(5.0),
            &prev.view_projection(),
            &cur.view_projection(),
            &params(),
        );
        let uv = r.uv.unwrap();
        assert!(!(0.0..=1.0).contains(&uv.0), "{uv:?}");
        assert!(r.disoccluded);
    }

    #[test]
    fn invalid_depth_is_rejected() {
        let vp = camera(0.0, 0.0).view_projection();
        for depth in [Depth::Linear(-1.0), Depth::Window(f32::NAN)] {
            let r = reproject((0.5, 0.5), depth, &vp, &vp, &params());
            assert_eq!(r, Reprojection::REJECTED);
        }
    }

    #[test]
    fn unproject_project_round_trip() {
        let mut c = camera(33.0, -17.0);
        c.position = [5.0, -2.0, 9.0];
        let (f, r, u) = (c.forward(), c.right(), c.up());
        let mut offset = [0.0f32; 3];
        for k in 0..3 {
            offset[k] = f[k] * 10.0 + r[k] * 2.0 + u[k] * 1.0;
        }
        let point = vec3_add(c.position, offset);
        let projected = c.project_point(point).unwrap();
        let inverse = mat4_inverse(&c.view_projection()).unwrap();

        let window = Depth::Window((projected.ndc_z + 1.0) * 0.5);
        let back = unproject_uv(projected.uv, window, &inverse).unwrap();
        for k in 0..3 {
            assert!((back[k] - point[k]).abs() < 1e-3, "{back:?} vs {point:?}");
        }

        let linear = Depth::Linear(projected.eye_depth);
        let back = unproject_uv(projected.uv, linear, &inverse).unwrap();
        for k in 0..3 {
            assert!((back[k] - point[k]).abs() < 1e-3, "{back:?} vs {point:?}");
        }
    }

    #[test]
    fn gather_and_scatter_are_inverse() {
        let prev = camera(0.0, 0.0);
        let cur = camera(2.0, 1.0);
        let (pvp, cvp) = (prev.view_projection(), cur.view_projection());
        let src = (0.4, 0.6);
        let forward = reproject_forward(src, Depth::Linear(10.0), &pvp, &cvp, &params());
        assert!(forward.is_valid());
        let back = reproject(forward.uv.unwrap(), Depth::Linear(10.0), &pvp, &cvp, &params());
        let uv = back.uv.unwrap();
        assert!((uv.0 - src.0).abs() < 1e-3, "{uv:?}");
        assert!((uv.1 - src.1).abs() < 1e-3, "{uv:?}");
    }

    #[test]
    fn relative_depth_delta_is_symmetric() {
        assert!((relative_depth_delta(10.0, 12.0) - 2.0 / 12.0).abs() < 1e-6);
        assert_eq!(relative_depth_delta(10.0, 12.0), relative_depth_delta(12.0, 10.0));
        assert_eq!(relative_depth_delta(0.0, 0.0), f32::INFINITY);
    }
}
