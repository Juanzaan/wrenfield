//! Camera state for late-latched reprojection: view, projection, and the
//! previous/current pair the warp interpolates between.
//!
//! The rotation convention is Minecraft 1.8.9's: yaw `0` faces `+Z` (south),
//! yaw increases turning right (toward `-X` at `+90`), pitch is positive looking
//! down. The view rotation is `Rx(pitch) * Ry(yaw + 180 deg)` and the view matrix
//! is that rotation times `T(-position)`.

use super::math::{
    mat4_mul, mat4_mul_vec4, mat4_perspective, mat4_rotation_x, mat4_rotation_y, mat4_translation,
    vec3_sub, Mat4, Vec3,
};

/// A point projected through a camera.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Projected {
    /// Screen UV with `(0, 0)` at the top-left and v increasing downward.
    /// Outside `[0, 1]` when the point is off screen.
    pub uv: (f32, f32),
    /// NDC depth, `-1` at the near plane and `1` at the far plane.
    pub ndc_z: f32,
    /// Positive eye-space distance along the view axis.
    pub eye_depth: f32,
}

/// One frame's camera.
///
/// Angles are degrees, `fov` is the full vertical field of view, and
/// `viewport` is `(width, height)` in pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Camera {
    pub position: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    pub fov: f32,
    pub aspect: f32,
    pub near: f32,
    pub far: f32,
    pub viewport: (u32, u32),
}

impl Default for Camera {
    fn default() -> Self {
        Self {
            position: [0.0, 0.0, 0.0],
            yaw: 0.0,
            pitch: 0.0,
            fov: 70.0,
            aspect: 16.0 / 9.0,
            near: 0.05,
            far: 256.0,
            viewport: (1920, 1080),
        }
    }
}

impl Camera {
    /// Why a camera cannot be used.
    ///
    /// The matrix builders are plain arithmetic for speed; this is the one
    /// place that decides whether the fields are sane.
    pub fn is_valid(&self) -> bool {
        let finite = self.position.iter().all(|v| v.is_finite())
            && self.yaw.is_finite()
            && self.pitch.is_finite()
            && self.fov.is_finite()
            && self.aspect.is_finite()
            && self.near.is_finite()
            && self.far.is_finite();
        finite
            && self.fov > 0.0
            && self.fov < 180.0
            && self.aspect > 0.0
            && self.near > 0.0
            && self.far > self.near
            && self.viewport.0 > 0
            && self.viewport.1 > 0
    }

    /// View rotation `Rx(pitch) * Ry(yaw + 180 deg)`, world to camera.
    pub fn rotation(&self) -> Mat4 {
        mat4_mul(
            &mat4_rotation_x(self.pitch.to_radians()),
            &mat4_rotation_y((self.yaw + 180.0).to_radians()),
        )
    }

    /// World-to-view matrix.
    pub fn view(&self) -> Mat4 {
        let t = [-self.position[0], -self.position[1], -self.position[2]];
        mat4_mul(&self.rotation(), &mat4_translation(t))
    }

    /// OpenGL perspective projection with the camera's vertical FOV.
    pub fn projection(&self) -> Mat4 {
        mat4_perspective(self.fov.to_radians(), self.aspect, self.near, self.far)
    }

    /// `projection * view`.
    pub fn view_projection(&self) -> Mat4 {
        mat4_mul(&self.projection(), &self.view())
    }

    /// Horizontal field of view in degrees, derived from the vertical FOV and aspect.
    pub fn fov_x(&self) -> f32 {
        2.0 * (self.aspect * (self.fov.to_radians() * 0.5).tan()).atan().to_degrees()
    }

    /// Unit forward vector in world space.
    pub fn forward(&self) -> Vec3 {
        let r = self.rotation();
        [-r[2][0], -r[2][1], -r[2][2]]
    }

    /// Unit right vector in world space.
    pub fn right(&self) -> Vec3 {
        let r = self.rotation();
        [r[0][0], r[0][1], r[0][2]]
    }

    /// Unit up vector in world space.
    pub fn up(&self) -> Vec3 {
        let r = self.rotation();
        [r[1][0], r[1][1], r[1][2]]
    }

    /// Projects a world point to screen UV, NDC depth and eye depth.
    ///
    /// Returns `None` for points on or behind the eye plane and for non-finite results.
    pub fn project_point(&self, point: Vec3) -> Option<Projected> {
        let clip = mat4_mul_vec4(
            &self.view_projection(),
            [point[0], point[1], point[2], 1.0],
        );
        if !clip.iter().all(|v| v.is_finite()) || clip[3] <= 0.0 {
            return None;
        }
        let w = clip[3];
        let ndc = [clip[0] / w, clip[1] / w, clip[2] / w];
        if !ndc.iter().all(|v| v.is_finite()) {
            return None;
        }
        Some(Projected {
            uv: ((ndc[0] + 1.0) * 0.5, (1.0 - ndc[1]) * 0.5),
            ndc_z: ndc[2],
            eye_depth: w,
        })
    }
}

/// Difference between two frames' cameras, `current - previous`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CameraDelta {
    /// Degrees, wrapped to `[-180, 180]`.
    pub yaw: f32,
    /// Degrees.
    pub pitch: f32,
    /// Degrees.
    pub fov: f32,
    /// World-space movement.
    pub position: Vec3,
}

/// The two cameras a warp blends: the frame that was rendered and the camera
/// latched at present time.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CameraPair {
    pub previous: Camera,
    pub current: Camera,
}

impl CameraPair {
    pub fn new(previous: Camera, current: Camera) -> Self {
        Self { previous, current }
    }

    /// View-projection of the frame that was rendered.
    pub fn previous_view_projection(&self) -> Mat4 {
        self.previous.view_projection()
    }

    /// View-projection of the camera latched at present time.
    pub fn current_view_projection(&self) -> Mat4 {
        self.current.view_projection()
    }

    /// Signed difference between the two cameras.
    pub fn delta(&self) -> CameraDelta {
        CameraDelta {
            yaw: wrap_degrees(self.current.yaw - self.previous.yaw),
            pitch: self.current.pitch - self.previous.pitch,
            fov: self.current.fov - self.previous.fov,
            position: vec3_sub(self.current.position, self.previous.position),
        }
    }
}

/// Wraps an angle in degrees to `[-180, 180)`.
pub fn wrap_degrees(degrees: f32) -> f32 {
    if !degrees.is_finite() {
        return 0.0;
    }
    let mut d = (degrees + 180.0) % 360.0;
    if d < 0.0 {
        d += 360.0;
    }
    d - 180.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::warp::math::vec3_add;

    fn camera(yaw: f32, pitch: f32) -> Camera {
        Camera {
            yaw,
            pitch,
            ..Camera::default()
        }
    }

    #[test]
    fn default_camera_faces_south() {
        let c = Camera::default();
        assert!(c.is_valid());
        let (f, r, u) = (c.forward(), c.right(), c.up());
        for (got, want) in [(f, [0.0, 0.0, 1.0]), (r, [-1.0, 0.0, 0.0]), (u, [0.0, 1.0, 0.0])] {
            for k in 0..3 {
                assert!((got[k] - want[k]).abs() < 1e-6, "{got:?} vs {want:?}");
            }
        }
    }

    #[test]
    fn yaw_turns_right_and_pitch_looks_down() {
        // Facing south, +90 yaw faces west.
        let c = camera(90.0, 0.0);
        let f = c.forward();
        assert!((f[0] + 1.0).abs() < 1e-6 && f[2].abs() < 1e-6);

        // Pitch +90 looks straight down.
        let c = camera(0.0, 90.0);
        let f = c.forward();
        assert!((f[1] + 1.0).abs() < 1e-6);
    }

    #[test]
    fn fov_x_grows_with_aspect() {
        let mut c = Camera::default();
        c.aspect = 1.0;
        assert!((c.fov_x() - c.fov).abs() < 1e-4);
        c.aspect = 16.0 / 9.0;
        assert!(c.fov_x() > c.fov);
    }

    #[test]
    fn centre_point_projects_to_screen_centre() {
        let c = Camera::default();
        let p = vec3_add(c.position, [0.0, 0.0, 10.0]);
        let projected = c.project_point(p).unwrap();
        assert!((projected.uv.0 - 0.5).abs() < 1e-5);
        assert!((projected.uv.1 - 0.5).abs() < 1e-5);
        assert!((projected.eye_depth - 10.0).abs() < 1e-4);
    }

    #[test]
    fn right_of_camera_projects_right_of_screen() {
        let c = Camera::default();
        let r = c.right();
        let p = vec3_add(vec3_add(c.position, [r[0] * 2.0, r[1] * 2.0, r[2] * 2.0]), [0.0, 0.0, 10.0]);
        let projected = c.project_point(p).unwrap();
        assert!(projected.uv.0 > 0.5);
        assert!((projected.uv.1 - 0.5).abs() < 1e-5);
    }

    #[test]
    fn behind_camera_is_rejected() {
        let c = Camera::default();
        assert_eq!(c.project_point([0.0, 0.0, -10.0]), None);
        assert_eq!(c.project_point([0.0, 0.0, 0.0]), None);
    }

    #[test]
    fn delta_wraps_yaw() {
        let pair = CameraPair::new(camera(350.0, 10.0), camera(10.0, 5.0));
        let d = pair.delta();
        assert!((d.yaw - 20.0).abs() < 1e-5);
        assert!((d.pitch + 5.0).abs() < 1e-6);
    }

    #[test]
    fn wrap_degrees_normalises() {
        assert!((wrap_degrees(190.0) + 170.0).abs() < 1e-5);
        assert!((wrap_degrees(-190.0) - 170.0).abs() < 1e-5);
        assert_eq!(wrap_degrees(f32::NAN), 0.0);
    }
}
