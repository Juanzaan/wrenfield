//! HSB conversion, bit-for-bit with `java.awt.Color`.
//!
//! [`rgb_to_hsb`] mirrors `Color.RGBtoHSB` and [`hsb_to_rgb`] mirrors
//! `Color.HSBtoRGB`, including their `f32` arithmetic and truncating
//! `(int) (channel * 255.0f + 0.5f)` channel conversion.
//!
//! [`lunar_saturation`] and [`lunar_brightness`] mirror the helpers Lunar's chroma
//! path actually reads (`ThreadModuleDump23.method44`/`method46`). They agree with
//! `RGBtoHSB` on saturation but not on brightness: Lunar multiplies by the `f32`
//! constant `0.003921569` instead of dividing by `255.0`, and the two differ in the
//! last bit for some channels (the first is `3`). Chroma must use Lunar's version.

/// `java.awt.Color.RGBtoHSB`: hue, saturation and brightness, each `0.0..=1.0`.
///
/// Grey (`r == g == b`) reports hue and saturation `0`; black reports all zeros.
pub fn rgb_to_hsb(red: u8, green: u8, blue: u8) -> [f32; 3] {
    let r = red as i32;
    let g = green as i32;
    let b = blue as i32;

    let mut cmax = if r > g { r } else { g };
    if b > cmax {
        cmax = b;
    }
    let mut cmin = if r < g { r } else { g };
    if b < cmin {
        cmin = b;
    }

    let brightness = cmax as f32 / 255.0;
    let saturation = if cmax != 0 {
        (cmax - cmin) as f32 / cmax as f32
    } else {
        0.0
    };
    let hue = if saturation == 0.0 {
        0.0
    } else {
        let redc = (cmax - r) as f32 / (cmax - cmin) as f32;
        let greenc = (cmax - g) as f32 / (cmax - cmin) as f32;
        let bluec = (cmax - b) as f32 / (cmax - cmin) as f32;
        let mut hue = if r == cmax {
            bluec - greenc
        } else if g == cmax {
            2.0 + redc - bluec
        } else {
            4.0 + greenc - redc
        };
        hue /= 6.0;
        if hue < 0.0 {
            hue += 1.0;
        }
        hue
    };
    [hue, saturation, brightness]
}

/// [`rgb_to_hsb`] for a packed `0xAARRGGBB` colour; alpha is ignored.
pub fn argb_to_hsb(argb: u32) -> [f32; 3] {
    rgb_to_hsb((argb >> 16) as u8, (argb >> 8) as u8, argb as u8)
}

/// `java.awt.Color.HSBtoRGB`: opaque `0xFFRRGGBB`.
///
/// Inputs are expected in `0.0..=1.0`; hue wraps, and out-of-range channels
/// saturate instead of overflowing into neighbouring channels.
pub fn hsb_to_rgb(hue: f32, saturation: f32, brightness: f32) -> u32 {
    let (r, g, b);
    if saturation == 0.0 {
        let value = channel(brightness);
        r = value;
        g = value;
        b = value;
    } else {
        let h = (hue - hue.floor()) * 6.0;
        let f = h - h.floor();
        let p = brightness * (1.0 - saturation);
        let q = brightness * (1.0 - saturation * f);
        let t = brightness * (1.0 - saturation * (1.0 - f));
        match h as i32 {
            0 => {
                r = channel(brightness);
                g = channel(t);
                b = channel(p);
            }
            1 => {
                r = channel(q);
                g = channel(brightness);
                b = channel(p);
            }
            2 => {
                r = channel(p);
                g = channel(brightness);
                b = channel(t);
            }
            3 => {
                r = channel(p);
                g = channel(q);
                b = channel(brightness);
            }
            4 => {
                r = channel(t);
                g = channel(p);
                b = channel(brightness);
            }
            5 => {
                r = channel(brightness);
                g = channel(p);
                b = channel(q);
            }
            _ => {
                r = 0;
                g = 0;
                b = 0;
            }
        }
    }
    0xFF00_0000 | (r << 16) | (g << 8) | b
}

/// [`hsb_to_rgb`] with an explicit alpha byte.
pub fn hsb_to_argb(hue: f32, saturation: f32, brightness: f32, alpha: u8) -> u32 {
    (hsb_to_rgb(hue, saturation, brightness) & 0x00FF_FFFF) | ((alpha as u32) << 24)
}

/// Java's `(int) (value * 255.0f + 0.5f)`, bounded to a byte.
fn channel(value: f32) -> u32 {
    ((value * 255.0 + 0.5) as i32).clamp(0, 255) as u32
}

/// Lunar's saturation helper (`ThreadModuleDump23.method44`).
pub fn lunar_saturation(argb: u32) -> f32 {
    let r = (argb >> 16) as u8;
    let g = (argb >> 8) as u8;
    let b = argb as u8;
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    if max != 0 {
        (max - min) as f32 / max as f32
    } else {
        0.0
    }
}

/// Lunar's brightness helper (`ThreadModuleDump23.method46`).
pub fn lunar_brightness(argb: u32) -> f32 {
    let r = (argb >> 16) as u8;
    let g = (argb >> 8) as u8;
    let b = argb as u8;
    r.max(g).max(b) as f32 * 0.003_921_569
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `Color.RGBtoHSB` on JDK 8 (identical on JDK 21), as raw `Float.floatToRawIntBits`.
    const RGB_CASES: &[(u8, u8, u8, [u32; 3])] = &[
        (0, 0, 0, [0, 0, 0]),
        (255, 255, 255, [0, 0, 1_065_353_216]),
        (255, 0, 0, [0, 1_065_353_216, 1_065_353_216]),
        (0, 255, 0, [1_051_372_203, 1_065_353_216, 1_065_353_216]),
        (0, 0, 255, [1_059_760_811, 1_065_353_216, 1_065_353_216]),
        (128, 64, 32, [1_029_934_648, 1_061_158_912, 1_056_997_505]),
        (198, 198, 198, [0, 0, 1_061_603_015]),
        (48, 53, 80, [1_059_323_904, 1_053_609_165, 1_050_714_273]),
        (12, 200, 130, [1_054_882_329, 1_064_346_583, 1_061_734_601]),
        (1, 2, 3, [1_058_362_709, 1_059_760_811, 1_010_876_609]),
        (254, 1, 128, [1_063_949_589, 1_065_287_164, 1_065_287_423]),
        (127, 127, 127, [0, 0, 1_056_898_815]),
        (90, 200, 17, [1_049_141_352, 1_063_927_153, 1_061_734_601]),
        (7, 0, 200, [1_059_858_677, 1_065_353_216, 1_061_734_601]),
    ];

    /// `Color.HSBtoRGB` on JDK 8 (identical on JDK 21).
    const HSB_CASES: &[([f32; 3], u32)] = &[
        ([0.0, 1.0, 1.0], 0xFFFF_0000),
        ([0.5, 1.0, 1.0], 0xFF00_FFFF),
        ([0.25, 0.5, 0.75], 0xFF8F_BF60),
        ([0.999, 1.0, 1.0], 0xFFFF_0002),
        ([0.0, 0.0, 0.5], 0xFF80_8080),
        ([1.0 / 3.0, 0.8, 0.9], 0xFF2E_E62E),
        ([0.123_456, 1.0, 1.0], 0xFFFF_BD00),
        ([-0.25, 1.0, 1.0], 0xFF80_00FF),
        ([0.6, 0.3, 0.2], 0xFF24_2A33),
        ([0.75, 0.4, 1.0], 0xFFCC_99FF),
        ([1.0, 1.0, 1.0], 0xFFFF_0000),
    ];

    #[test]
    fn rgb_to_hsb_matches_java_awt_bit_for_bit() {
        for &(r, g, b, expected) in RGB_CASES {
            let hsb = rgb_to_hsb(r, g, b);
            let bits = [hsb[0].to_bits(), hsb[1].to_bits(), hsb[2].to_bits()];
            assert_eq!(bits, expected, "RGBtoHSB({r},{g},{b})");
        }
    }

    #[test]
    fn hsb_to_rgb_matches_java_awt_bit_for_bit() {
        for &(hsb, expected) in HSB_CASES {
            assert_eq!(
                hsb_to_rgb(hsb[0], hsb[1], hsb[2]),
                expected,
                "HSBtoRGB({}, {}, {})",
                hsb[0],
                hsb[1],
                hsb[2]
            );
        }
    }

    #[test]
    fn hsb_to_argb_keeps_alpha() {
        assert_eq!(hsb_to_argb(0.0, 1.0, 1.0, 0x80), 0x80FF_0000);
        assert_eq!(hsb_to_argb(0.0, 0.0, 0.5, 0x00), 0x0080_8080);
    }

    #[test]
    fn argb_to_hsb_reads_rgb_only() {
        assert_eq!(argb_to_hsb(0x80FF_0000), rgb_to_hsb(255, 0, 0));
        assert_eq!(argb_to_hsb(0x0012_3456), rgb_to_hsb(0x12, 0x34, 0x56));
    }

    #[test]
    fn lunar_helpers_match_the_chroma_path() {
        // Lunar's brightness is a multiply by 0.003921569f, not a divide by 255.
        assert_eq!(lunar_brightness(0xFF03_0000), 3.0 * 0.003_921_569);
        assert_ne!(lunar_brightness(0xFF03_0000), 3.0 / 255.0);
        assert_eq!(lunar_brightness(0xFF80_0000), 128.0 * 0.003_921_569);
        assert_eq!(lunar_saturation(0xFF80_4020), 0.75);
        assert_eq!(lunar_saturation(0xFF00_0000), 0.0);
        assert_eq!(lunar_saturation(0xFF12_3456), (0x56 - 0x12) as f32 / 0x56 as f32);
    }
}
