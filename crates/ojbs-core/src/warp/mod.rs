//! Late-latched camera reprojection ("frame warp" / ATW-lite) for the 1.8.9
//! client: the pure math that turns a newer camera into a source-UV map over the
//! frame that was just rendered.
//!
//! The renderer keeps the frame it drew (`previous`) and the camera latched at
//! present time (`current`). For every destination pixel the warp computes where
//! that content came from in the previous frame, then samples the colour buffer
//! there. Pixels that cannot be trusted are flagged so the shader can fall back
//! to the unwarped sample or to in-painting.
//!
//! # Layout
//!
//! - [`math`]: row-major `Mat4` (`[[f32; 4]; 4]`, column vectors) and `Vec3`
//!   helpers, matching `ojbs-render`'s layout.
//! - [`camera`]: [`Camera`] (position, yaw, pitch, fov, aspect, near, far,
//!   viewport), its view/projection matrices, and the [`CameraPair`] with delta.
//! - [`reproject`]: depth-aware reverse reprojection with a disocclusion flag.
//! - [`approx`]: the depth-free small-angle 2D approximation.
//! - [`sample`]: bilinear tap coordinates, edge clamping and the validity mask.
//!
//! # Conventions
//!
//! - Screen UV: `(0, 0)` top-left, v down. GL textures with a bottom-left origin
//!   sample at `(u, 1 - v)`.
//! - Angles in degrees, `fov` is vertical, yaw `0` faces `+Z` and turns right,
//!   pitch is positive looking down (Minecraft 1.8.9).
//! - Depth is either the window-space depth-buffer value or a positive linear
//!   eye distance ([`Depth`]).
//!
//! # Warp formulas
//!
//! Depth-aware gather, for destination pixel `uv` and depth `d`:
//!
//! ```text
//! world  = unproject(cur_vp^-1, uv, d)
//! source = project(prev_vp, world)
//! flag   = source outside [0, 1] or |w_prev - w_cur| / max(w_prev, w_cur) > tolerance
//! ```
//!
//! Depth-free approximation (see [`approx`] for the derivation):
//!
//! ```text
//! t_u   = theta * cos(pitch) / (2 * aspect * tan(fov_y / 2))
//! t_v   = phi / (2 * tan(fov_y / 2))
//! scale = tan(fov_y_cur / 2) / tan(fov_y_prev / 2)
//! roll  = -sin(pitch) * theta
//! source = centre + R(roll) * S(scale) * (dest - centre) + (t_u, t_v)
//! ```

pub mod approx;
pub mod camera;
pub mod math;
pub mod reproject;
pub mod sample;

pub use approx::{approximate, Approx2d, Approx2dParams};
pub use camera::{wrap_degrees, Camera, CameraDelta, CameraPair, Projected};
pub use math::{mat4_inverse, mat4_mul, mat4_mul_vec4, Mat4, Vec2, Vec3, Vec4};
pub use reproject::{
    relative_depth_delta, reproject, reproject_forward, unproject_uv, Depth, Reprojection,
    WarpParams,
};
pub use sample::{
    bilinear_taps, clamp_unit, clamp_uv, validity_mask, BilinearTap, MaskStats, MASK_BEHIND,
    MASK_DEPTH_JUMP, MASK_OUTSIDE, MASK_VALID,
};
