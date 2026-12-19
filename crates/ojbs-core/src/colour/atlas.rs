//! The 256x256 chroma texture from `render.texture.ChromaTexture`.
//!
//! X is hue (`0..=255` mapped over `0.0..=1.0`), Y is brightness, saturation is
//! full. Lunar allocates an RGBA8 dynamic texture (`lunar:lunar_chroma_tex`) and
//! fills it with its own HSV sector walk, which this module reproduces exactly.
//!
//! Pixels are packed the way the Java code packs them: `0xAABBGGRR`, i.e. the
//! bytes in memory order are R, G, B, A. [`chroma_atlas_rgba`] returns those
//! bytes row by row, row `y` being brightness `y / 255`.

/// Width and height of the atlas.
pub const CHROMA_ATLAS_SIZE: usize = 256;
/// Number of pixels in the atlas.
pub const CHROMA_ATLAS_PIXELS: usize = CHROMA_ATLAS_SIZE * CHROMA_ATLAS_SIZE;
/// Length of the RGBA8 atlas in bytes.
pub const CHROMA_ATLAS_RGBA_LEN: usize = CHROMA_ATLAS_PIXELS * 4;

/// One atlas pixel, packed exactly like `ChromaTexture.method6`: `0xAABBGGRR`.
pub fn chroma_atlas_pixel(hue_index: u8, brightness_index: u8) -> u32 {
    let hue = hue_index as f32 / 255.0;
    let brightness = brightness_index as f32 / 255.0;
    let sector = (hue * 6.0) as i32;
    let f = hue * 6.0 - sector as f32;
    let p = 1.0 - brightness;
    let q = 1.0 - f * brightness;
    let t = 1.0 - (1.0 - f) * brightness;
    let (r, g, b) = match sector.abs() % 6 {
        0 => (1.0, t, p),
        1 => (q, 1.0, p),
        2 => (p, 1.0, t),
        3 => (p, q, 1.0),
        4 => (t, p, 1.0),
        _ => (1.0, p, q),
    };
    pack_rgba(r, g, b, 1.0)
}

/// The complete atlas as RGBA8 bytes, row-major with `y` = brightness.
pub fn chroma_atlas_rgba() -> Vec<u8> {
    let mut out = Vec::with_capacity(CHROMA_ATLAS_RGBA_LEN);
    for y in 0..CHROMA_ATLAS_SIZE {
        for x in 0..CHROMA_ATLAS_SIZE {
            let packed = chroma_atlas_pixel(x as u8, y as u8);
            out.extend_from_slice(&[
                packed as u8,
                (packed >> 8) as u8,
                (packed >> 16) as u8,
                (packed >> 24) as u8,
            ]);
        }
    }
    out
}

/// Packs channels in the Java order: red in the low byte, alpha in the high byte.
fn pack_rgba(red: f32, green: f32, blue: f32, alpha: f32) -> u32 {
    (java_round(alpha) << 24)
        | (java_round(blue) << 16)
        | (java_round(green) << 8)
        | java_round(red)
}

/// `Math.round(value * 255.0f)` for the non-negative channels this module produces.
fn java_round(value: f32) -> u32 {
    (value * 255.0 + 0.5) as u32
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fnv1a(bytes: &[u8]) -> u64 {
        let mut hash = 0xCBF2_9CE4_8422_2325u64;
        for &byte in bytes {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(0x0000_0100_0000_01B3);
        }
        hash
    }

    fn rgba_at(atlas: &[u8], x: usize, y: usize) -> [u8; 4] {
        let offset = (y * CHROMA_ATLAS_SIZE + x) * 4;
        [
            atlas[offset],
            atlas[offset + 1],
            atlas[offset + 2],
            atlas[offset + 3],
        ]
    }

    #[test]
    fn atlas_has_the_lunar_dimensions() {
        let atlas = chroma_atlas_rgba();
        assert_eq!(atlas.len(), CHROMA_ATLAS_RGBA_LEN);
        assert_eq!(CHROMA_ATLAS_RGBA_LEN, 65_536 * 4);
        assert_eq!(atlas.len(), CHROMA_ATLAS_PIXELS * 4);
        assert!(atlas.chunks_exact(4).all(|pixel| pixel[3] == 0xFF));
    }

    #[test]
    fn atlas_pixels_match_java() {
        // ChromaTexture.method6 computed on JDK 8 (identical on JDK 21).
        let cases: &[(u8, u8, u32)] = &[
            (0, 255, 0xFF00_00FF),
            (0, 0, 0xFFFF_FFFF),
            (85, 255, 0xFF00_FF00),
            (170, 255, 0xFFFF_0000),
            (255, 255, 0xFF00_00FF),
            (128, 128, 0xFFFF_FD7F),
            (255, 0, 0xFFFF_FFFF),
            (42, 200, 0xFF37_FDFF),
        ];
        for &(hue, brightness, expected) in cases {
            assert_eq!(
                chroma_atlas_pixel(hue, brightness),
                expected,
                "at({hue},{brightness})"
            );
        }
    }

    #[test]
    fn atlas_bytes_are_rgba_in_java_order() {
        let atlas = chroma_atlas_rgba();
        assert_eq!(rgba_at(&atlas, 0, 255), [0xFF, 0x00, 0x00, 0xFF]);
        assert_eq!(rgba_at(&atlas, 0, 0), [0xFF, 0xFF, 0xFF, 0xFF]);
        assert_eq!(rgba_at(&atlas, 85, 255), [0x00, 0xFF, 0x00, 0xFF]);
        assert_eq!(rgba_at(&atlas, 128, 128), [0x7F, 0xFD, 0xFF, 0xFF]);
    }

    #[test]
    fn atlas_matches_java_over_every_pixel() {
        // FNV-1a over the RGBA bytes, computed from ChromaTexture.method6 on JDK 8.
        assert_eq!(fnv1a(&chroma_atlas_rgba()), 0x415A_9A9D_B8C2_0E65);
    }

    #[test]
    fn atlas_is_deterministic() {
        assert_eq!(chroma_atlas_rgba(), chroma_atlas_rgba());
    }
}
