//! Sampling coordinates for the warp: edge-clamped bilinear taps and a
//! per-pixel validity mask.
//!
//! UV convention is `(0, 0)` top-left with v down. OpenGL textures whose origin
//! is bottom-left need `(u, 1 - v)` at the sample site.

use super::reproject::Reprojection;

/// Validity bits written by [`validity_mask`].
/// A valid pixel is exactly `MASK_VALID` (no bits set).
pub const MASK_VALID: u8 = 0;
/// The reprojected UV leaves `[0, 1]` (or leaves the depth range).
pub const MASK_OUTSIDE: u8 = 1;
/// The pixel could not be reprojected (behind the eye plane or invalid depth).
pub const MASK_BEHIND: u8 = 2;
/// The sample passed the screen test but the depth changed too much.
pub const MASK_DEPTH_JUMP: u8 = 4;

/// Counts produced by [`validity_mask`].
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct MaskStats {
    /// Pixels classified (bounded by both the grid and the output slice).
    pub total: usize,
    pub valid: usize,
    pub outside: usize,
    pub behind: usize,
    pub depth_jump: usize,
}

/// Clamps one coordinate to `[0, 1]`, mapping NaN to `0` (fail closed).
pub fn clamp_unit(value: f32) -> f32 {
    if value.is_nan() {
        0.0
    } else {
        value.clamp(0.0, 1.0)
    }
}

/// Clamps both UV components to `[0, 1]`.
pub fn clamp_uv(uv: (f32, f32)) -> (f32, f32) {
    (clamp_unit(uv.0), clamp_unit(uv.1))
}

/// Four edge-clamped texel indices and their bilinear weights.
///
/// Weights are ordered `(x0, y0), (x1, y0), (x0, y1), (x1, y1)` and sum to one.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BilinearTap {
    pub x0: usize,
    pub y0: usize,
    pub x1: usize,
    pub y1: usize,
    pub wx: f32,
    pub wy: f32,
}

impl BilinearTap {
    /// The four weights in tap order.
    pub fn weights(&self) -> [f32; 4] {
        [
            (1.0 - self.wx) * (1.0 - self.wy),
            self.wx * (1.0 - self.wy),
            (1.0 - self.wx) * self.wy,
            self.wx * self.wy,
        ]
    }

    /// Samples a texture through a texel lookup.
    pub fn sample(&self, texel: impl Fn(usize, usize) -> f32) -> f32 {
        let w = self.weights();
        w[0] * texel(self.x0, self.y0)
            + w[1] * texel(self.x1, self.y0)
            + w[2] * texel(self.x0, self.y1)
            + w[3] * texel(self.x1, self.y1)
    }
}

/// Bilinear tap coordinates for a UV in a `width x height` texture.
///
/// Texel centres sit at `(i + 0.5) / n`, so the continuous texel coordinate is
/// `u * width - 0.5`, clamped to `[0, n - 1]` (edge extension). Returns `None`
/// for an empty texture or a non-finite UV.
pub fn bilinear_taps(uv: (f32, f32), width: usize, height: usize) -> Option<BilinearTap> {
    if width == 0 || height == 0 || !uv.0.is_finite() || !uv.1.is_finite() {
        return None;
    }
    let x = (clamp_unit(uv.0) * width as f32 - 0.5).clamp(0.0, width as f32 - 1.0);
    let y = (clamp_unit(uv.1) * height as f32 - 0.5).clamp(0.0, height as f32 - 1.0);
    let (x0, y0) = (x.floor(), y.floor());
    let (wx, wy) = (x - x0, y - y0);
    let x0 = x0 as usize;
    let y0 = y0 as usize;
    Some(BilinearTap {
        x0,
        y0,
        x1: (x0 + 1).min(width - 1),
        y1: (y0 + 1).min(height - 1),
        wx,
        wy,
    })
}

/// Classifies every pixel of a `width x height` grid into a validity mask.
///
/// `warp` maps pixel-centre UV to a [`Reprojection`]. `out` receives one byte per
/// pixel in row-major order; nothing is allocated. If `out` is shorter than the
/// grid, only the pixels that fit are classified and counted. Returns the counts.
pub fn validity_mask(
    width: usize,
    height: usize,
    mut warp: impl FnMut(f32, f32) -> Reprojection,
    out: &mut [u8],
) -> MaskStats {
    let mut stats = MaskStats::default();
    if width == 0 || height == 0 {
        return stats;
    }
    let count = width.saturating_mul(height).min(out.len());
    let (fw, fh) = (width as f32, height as f32);
    for (index, slot) in out.iter_mut().enumerate().take(count) {
        let x = index % width;
        let y = index / width;
        let u = (x as f32 + 0.5) / fw;
        let v = (y as f32 + 0.5) / fh;
        let result = warp(u, v);
        let mask = match result.uv {
            None => MASK_BEHIND,
            Some((u, v)) if !(0.0..=1.0).contains(&u) || !(0.0..=1.0).contains(&v) => MASK_OUTSIDE,
            Some(_) if result.disoccluded => MASK_DEPTH_JUMP,
            Some(_) => MASK_VALID,
        };
        *slot = mask;
        stats.total += 1;
        match mask {
            MASK_OUTSIDE => stats.outside += 1,
            MASK_BEHIND => stats.behind += 1,
            MASK_DEPTH_JUMP => stats.depth_jump += 1,
            _ => stats.valid += 1,
        }
    }
    stats
}

#[cfg(test)]
mod tests {
    use super::*;

    fn valid() -> Reprojection {
        Reprojection {
            uv: Some((0.5, 0.5)),
            disoccluded: false,
            depth_delta: 0.0,
        }
    }

    #[test]
    fn clamp_handles_nan_and_infinities() {
        assert_eq!(clamp_unit(f32::NAN), 0.0);
        assert_eq!(clamp_unit(f32::INFINITY), 1.0);
        assert_eq!(clamp_unit(f32::NEG_INFINITY), 0.0);
        assert_eq!(clamp_unit(0.25), 0.25);
        assert_eq!(clamp_uv((-1.0, 2.0)), (0.0, 1.0));
    }

    #[test]
    fn centre_of_two_by_two_splits_evenly() {
        let tap = bilinear_taps((0.5, 0.5), 2, 2).unwrap();
        assert_eq!((tap.x0, tap.y0, tap.x1, tap.y1), (0, 0, 1, 1));
        assert!((tap.wx - 0.5).abs() < 1e-6 && (tap.wy - 0.5).abs() < 1e-6);
        let texels = [[1.0, 2.0], [3.0, 4.0]];
        assert!((tap.sample(|x, y| texels[y][x]) - 2.5).abs() < 1e-6);
    }

    #[test]
    fn single_texel_texture_is_constant() {
        for uv in [(0.0, 0.0), (0.5, 0.5), (1.0, 1.0), (-3.0, 7.0)] {
            let tap = bilinear_taps(uv, 1, 1).unwrap();
            assert_eq!((tap.x0, tap.y0, tap.x1, tap.y1), (0, 0, 0, 0));
            assert!((tap.sample(|_, _| 7.0) - 7.0).abs() < 1e-6);
        }
    }

    #[test]
    fn edges_are_clamped() {
        let tap = bilinear_taps((-1.0, 2.0), 4, 4).unwrap();
        assert_eq!((tap.x0, tap.y0), (0, 3));
        assert_eq!((tap.x1, tap.y1), (1, 3));
        assert_eq!(tap.wy, 0.0);
    }

    #[test]
    fn empty_texture_has_no_taps() {
        assert_eq!(bilinear_taps((0.5, 0.5), 0, 4), None);
        assert_eq!(bilinear_taps((f32::NAN, 0.5), 4, 4), None);
    }

    #[test]
    fn mask_counts_each_category() {
        let warp = |u: f32, _v: f32| {
            if u < 0.5 {
                valid()
            } else if u < 0.75 {
                Reprojection {
                    uv: Some((1.5, 0.5)),
                    disoccluded: true,
                    depth_delta: 1.0,
                }
            } else {
                Reprojection::REJECTED
            }
        };
        let mut out = [0u8; 16];
        let stats = validity_mask(4, 4, warp, &mut out);
        assert_eq!(stats.total, 16);
        assert_eq!(stats.valid, 8);
        assert_eq!(stats.outside, 4);
        assert_eq!(stats.behind, 4);
        assert_eq!(stats.depth_jump, 0);
        assert_eq!(out[0], MASK_VALID);
        assert_eq!(out[2], MASK_OUTSIDE);
        assert_eq!(out[3], MASK_BEHIND);
    }

    #[test]
    fn mask_flags_depth_jump_inside_screen() {
        let warp = |_u: f32, _v: f32| Reprojection {
            uv: Some((0.5, 0.5)),
            disoccluded: true,
            depth_delta: 0.5,
        };
        let mut out = [0u8; 4];
        let stats = validity_mask(2, 2, warp, &mut out);
        assert_eq!(stats.depth_jump, 4);
        assert_eq!(stats.valid, 0);
        assert!(out.iter().all(|&m| m == MASK_DEPTH_JUMP));
    }

    #[test]
    fn mask_is_bounded_by_the_output() {
        let mut out = [0u8; 5];
        let stats = validity_mask(4, 4, |_, _| valid(), &mut out);
        assert_eq!(stats.total, 5);
        assert_eq!(stats.valid, 5);
    }

    #[test]
    fn empty_grid_classifies_nothing() {
        let mut out = [0u8; 4];
        let stats = validity_mask(0, 4, |_, _| valid(), &mut out);
        assert_eq!(stats, MaskStats::default());
    }
}
