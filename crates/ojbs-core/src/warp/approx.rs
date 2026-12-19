//! Fast 2D approximation of the reprojection when depth is unavailable.
//!
//! A pure camera rotation maps the image without knowing depth: every pixel
//! moves by the same direction-to-direction transform. This module keeps the
//! first-order terms of that transform, around the screen centre, as a
//! translation plus a scale plus a screen-space rotation.
//!
//! # Formula
//!
//! With `d_yaw = clamp(wrap_180(cur.yaw - prev.yaw), +-max_yaw)` and
//! `d_pitch = clamp(cur.pitch - prev.pitch, +-max_pitch)` in degrees,
//! `theta = d_yaw * pi / 180`, `phi = d_pitch * pi / 180`,
//! `tan_y = tan(prev.fov * pi / 360)` and `tan_x = prev.aspect * tan_y`:
//!
//! ```text
//! t_u   = clamp( theta * cos(prev.pitch) / (2 * tan_x), +-max_offset)
//! t_v   = clamp( phi / (2 * tan_y), +-max_offset)          // v grows downward
//! scale = clamp( tan(cur.fov * pi / 360) / tan_y, 1 -+ max_scale )
//! roll  = clamp( -sin(prev.pitch) * theta, +-max_roll )    // screen radians, CCW positive
//! source = centre + R(roll) * S(scale) * (dest - centre) + (t_u, t_v)
//! ```
//!
//! `R` is applied in aspect-corrected screen coordinates so the rotation is
//! isotropic in pixels. `t_u` is the exact first-order centre displacement
//! (the horizontal angle change of a yaw rotation is `d_yaw * cos(pitch)`);
//! `t_v` is the exact centre displacement for pitch, independent of pitch.
//! `roll` is the twist of the relative rotation about the view axis: turning
//! while pitched rolls the image by `sin(pitch) * d_yaw` (a floor spins under a
//! downward-looking camera at pitch 90). Second-order terms (scale from
//! rotation, vertical shift from yaw while pitched) are not modelled, and a
//! viewport aspect change between the two frames is ignored; the clamps bound
//! the error.

use super::camera::Camera;
use super::sample::clamp_uv;

/// Limits for the approximation. Every field is a magnitude.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Approx2dParams {
    /// Maximum yaw delta in degrees.
    pub max_yaw: f32,
    /// Maximum pitch delta in degrees.
    pub max_pitch: f32,
    /// Maximum translation per axis in UV units.
    pub max_offset: f32,
    /// Maximum `|scale - 1|`.
    pub max_scale: f32,
    /// Maximum roll in radians.
    pub max_roll: f32,
}

impl Default for Approx2dParams {
    fn default() -> Self {
        Self {
            max_yaw: 10.0,
            max_pitch: 10.0,
            max_offset: 0.1,
            max_scale: 0.15,
            max_roll: 0.05,
        }
    }
}

/// A 2D warp: `source = centre + R(roll) * S(scale) * (dest - centre) + translation`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Approx2d {
    /// Translation in UV units, v down.
    pub translation: (f32, f32),
    /// Uniform scale about the centre.
    pub scale: f32,
    /// Screen-space rotation in radians, counter-clockwise positive.
    pub roll: f32,
    /// Aspect ratio used to make the rotation isotropic, `width / height`.
    pub aspect: f32,
}

impl Approx2d {
    /// Identity warp for an aspect ratio.
    pub fn identity(aspect: f32) -> Self {
        Self {
            translation: (0.0, 0.0),
            scale: 1.0,
            roll: 0.0,
            aspect,
        }
    }

    /// Maps a destination UV to its source UV.
    pub fn apply(&self, uv: (f32, f32)) -> (f32, f32) {
        let aspect = if self.aspect.is_finite() && self.aspect > 0.0 {
            self.aspect
        } else {
            1.0
        };
        let scale = if self.scale.is_finite() { self.scale } else { 1.0 };
        let roll = if self.roll.is_finite() { self.roll } else { 0.0 };
        let x = (uv.0 - 0.5) * scale * aspect;
        let y = (uv.1 - 0.5) * scale;
        let (s, c) = roll.sin_cos();
        // v points down, so a visually counter-clockwise rotation is [[c, s], [-s, c]].
        let rx = c * x + s * y;
        let ry = -s * x + c * y;
        let tx = if self.translation.0.is_finite() {
            self.translation.0
        } else {
            0.0
        };
        let ty = if self.translation.1.is_finite() {
            self.translation.1
        } else {
            0.0
        };
        (0.5 + rx / aspect + tx, 0.5 + ry + ty)
    }

    /// [`apply`](Self::apply) with the result clamped to `[0, 1]` per axis.
    pub fn apply_clamped(&self, uv: (f32, f32)) -> (f32, f32) {
        clamp_uv(self.apply(uv))
    }
}

/// Builds the 2D approximation from the camera delta.
pub fn approximate(previous: &Camera, current: &Camera, params: &Approx2dParams) -> Approx2d {
    let d_yaw = clamp_symmetric(
        super::camera::wrap_degrees(current.yaw - previous.yaw),
        params.max_yaw,
    )
    .to_radians();
    let d_pitch = clamp_symmetric(current.pitch - previous.pitch, params.max_pitch).to_radians();
    let pitch = previous.pitch.to_radians();
    let tan_y = (previous.fov.to_radians() * 0.5).tan();
    let aspect = previous.aspect;
    let tan_x = aspect * tan_y;

    let t_u = if tan_x.abs() > f32::EPSILON {
        d_yaw * pitch.cos() / (2.0 * tan_x)
    } else {
        0.0
    };
    let t_v = if tan_y.abs() > f32::EPSILON {
        d_pitch / (2.0 * tan_y)
    } else {
        0.0
    };

    let scale = if tan_y.abs() > f32::EPSILON {
        clamp_scale(
            (current.fov.to_radians() * 0.5).tan() / tan_y,
            params.max_scale,
        )
    } else {
        1.0
    };
    let roll = clamp_symmetric(-pitch.sin() * d_yaw, params.max_roll);

    Approx2d {
        translation: (
            clamp_symmetric(t_u, params.max_offset),
            clamp_symmetric(t_v, params.max_offset),
        ),
        scale,
        roll,
        aspect,
    }
}

fn clamp_symmetric(value: f32, limit: f32) -> f32 {
    let limit = if limit.is_finite() { limit.abs() } else { 0.0 };
    if value.is_nan() {
        0.0
    } else {
        value.clamp(-limit, limit)
    }
}

fn clamp_scale(scale: f32, max_delta: f32) -> f32 {
    let max_delta = if max_delta.is_finite() {
        max_delta.abs()
    } else {
        0.0
    };
    if scale.is_nan() {
        1.0
    } else {
        scale.clamp(1.0 - max_delta, 1.0 + max_delta)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::warp::reproject::{reproject, Depth, WarpParams};

    fn camera() -> Camera {
        Camera::default()
    }

    #[test]
    fn identity_delta_is_identity() {
        let c = camera();
        let warp = approximate(&c, &c, &Approx2dParams::default());
        assert_eq!(warp, Approx2d::identity(c.aspect));
        for uv in [(0.0, 0.0), (0.5, 0.5), (0.25, 0.75), (1.0, 1.0)] {
            let mapped = warp.apply(uv);
            assert!((mapped.0 - uv.0).abs() < 1e-6 && (mapped.1 - uv.1).abs() < 1e-6);
        }
    }

    #[test]
    fn yaw_translation_matches_exact_gather() {
        let prev = camera();
        let mut cur = prev;
        cur.yaw += 1.0;
        let warp = approximate(&prev, &cur, &Approx2dParams::default());
        let exact = reproject(
            (0.5, 0.5),
            Depth::Linear(10.0),
            &prev.view_projection(),
            &cur.view_projection(),
            &WarpParams::default(),
        );
        let (u, v) = exact.uv.unwrap();
        assert!(warp.translation.0 > 0.0);
        assert!((warp.translation.0 - (u - 0.5)).abs() < 1e-3, "{} vs {}", warp.translation.0, u - 0.5);
        assert!((warp.translation.1).abs() < 1e-6);
        assert!((v - 0.5).abs() < 1e-5);
    }

    #[test]
    fn pitch_translation_matches_exact_gather() {
        let prev = camera();
        let mut cur = prev;
        cur.pitch += 1.0;
        let warp = approximate(&prev, &cur, &Approx2dParams::default());
        let exact = reproject(
            (0.5, 0.5),
            Depth::Linear(10.0),
            &prev.view_projection(),
            &cur.view_projection(),
            &WarpParams::default(),
        );
        let (u, v) = exact.uv.unwrap();
        assert!(warp.translation.1 > 0.0);
        assert!((warp.translation.1 - (v - 0.5)).abs() < 1e-3, "{} vs {}", warp.translation.1, v - 0.5);
        assert!((u - 0.5).abs() < 1e-5);
    }

    #[test]
    fn fov_change_scales_about_centre() {
        let prev = camera();
        let mut cur = prev;
        cur.fov = 90.0;
        let params = Approx2dParams {
            max_scale: 1.0,
            ..Approx2dParams::default()
        };
        let warp = approximate(&prev, &cur, &params);
        let expected = 45f32.to_radians().tan() / (70f32 * 0.5).to_radians().tan();
        assert!((warp.scale - expected).abs() < 1e-5);
        let mapped = warp.apply((0.75, 0.5));
        assert!((mapped.0 - (0.5 + 0.25 * expected)).abs() < 1e-5);
        assert!((mapped.1 - 0.5).abs() < 1e-6);
    }

    #[test]
    fn yaw_and_pitch_deltas_are_clamped() {
        let prev = camera();
        let mut cur = prev;
        cur.yaw += 170.0;
        cur.pitch += 170.0;
        let params = Approx2dParams {
            max_offset: 1.0,
            ..Approx2dParams::default()
        };
        let warp = approximate(&prev, &cur, &params);

        let max_yaw = params.max_yaw.to_radians();
        let tan_x = prev.aspect * (prev.fov * 0.5).to_radians().tan();
        let expected_u = max_yaw / (2.0 * tan_x);
        assert!((warp.translation.0 - expected_u).abs() < 1e-5);

        let max_pitch = params.max_pitch.to_radians();
        let expected_v = max_pitch / (2.0 * (prev.fov * 0.5).to_radians().tan());
        assert!((warp.translation.1 - expected_v).abs() < 1e-5);
    }

    #[test]
    fn translation_is_clamped_to_max_offset() {
        let prev = camera();
        let mut cur = prev;
        cur.yaw += 1.0;
        let params = Approx2dParams {
            max_offset: 0.001,
            ..Approx2dParams::default()
        };
        let warp = approximate(&prev, &cur, &params);
        assert!((warp.translation.0 - 0.001).abs() < 1e-7);
    }

    #[test]
    fn scale_is_clamped() {
        let prev = camera();
        let mut cur = prev;
        cur.fov = 170.0;
        let params = Approx2dParams::default();
        let warp = approximate(&prev, &cur, &params);
        assert!((warp.scale - (1.0 + params.max_scale)).abs() < 1e-6);
    }

    #[test]
    fn roll_follows_the_twist_and_is_clamped() {
        let mut prev = camera();
        prev.pitch = 45.0;
        let mut cur = prev;
        cur.yaw += 1.0;
        let warp = approximate(&prev, &cur, &Approx2dParams::default());
        let expected = -45f32.to_radians().sin() * 1f32.to_radians();
        assert!((warp.roll - expected).abs() < 1e-6, "{} vs {}", warp.roll, expected);

        cur.yaw += 90.0;
        let warp = approximate(&prev, &cur, &Approx2dParams::default());
        assert!((warp.roll.abs() - 0.05).abs() < 1e-6);
    }

    #[test]
    fn rotation_is_isotropic_in_pixels() {
        let warp = Approx2d {
            translation: (0.0, 0.0),
            scale: 1.0,
            roll: std::f32::consts::FRAC_PI_2,
            aspect: 1.0,
        };
        let mapped = warp.apply((0.6, 0.5));
        assert!((mapped.0 - 0.5).abs() < 1e-6);
        assert!((mapped.1 - 0.4).abs() < 1e-6);
    }

    #[test]
    fn apply_clamped_stays_on_screen() {
        let warp = Approx2d {
            translation: (2.0, -2.0),
            scale: 1.0,
            roll: 0.0,
            aspect: 1.0,
        };
        assert_eq!(warp.apply_clamped((0.5, 0.5)), (1.0, 0.0));
    }
}
