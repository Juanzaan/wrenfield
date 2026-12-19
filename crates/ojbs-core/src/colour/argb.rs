//! ARGB integer helpers.
//!
//! A colour is `0xAARRGGBB` in a [`u32`] — the same bits Java stores in a signed `int`
//! (`java.awt.Color`, Lunar's `ThreadModuleDump23`). Alpha is the high byte, never
//! packed separately.

/// Packs four channels into `0xAARRGGBB`.
pub const fn pack_argb(alpha: u8, red: u8, green: u8, blue: u8) -> u32 {
    ((alpha as u32) << 24) | ((red as u32) << 16) | ((green as u32) << 8) | blue as u32
}

/// The alpha byte.
pub const fn alpha(argb: u32) -> u8 {
    (argb >> 24) as u8
}

/// The red byte.
pub const fn red(argb: u32) -> u8 {
    (argb >> 16) as u8
}

/// The green byte.
pub const fn green(argb: u32) -> u8 {
    (argb >> 8) as u8
}

/// The blue byte.
pub const fn blue(argb: u32) -> u8 {
    argb as u8
}

/// The RGB triplet with alpha cleared (`0x00RRGGBB`).
pub const fn rgb(argb: u32) -> u32 {
    argb & 0x00FF_FFFF
}

/// Replaces the alpha byte, keeping RGB.
pub const fn with_alpha(argb: u32, alpha: u8) -> u32 {
    (argb & 0x00FF_FFFF) | ((alpha as u32) << 24)
}

/// Forces alpha to `0xFF`.
pub const fn opaque(argb: u32) -> u32 {
    with_alpha(argb, 0xFF)
}

/// Raises alpha to at least `floor` (`ThreadModuleDump23.method14`).
pub const fn min_alpha(argb: u32, floor: u8) -> u32 {
    if alpha(argb) < floor {
        with_alpha(argb, floor)
    } else {
        argb
    }
}

/// Multiplies alpha by `factor`, truncating and clamping to `0..=255`
/// (`ThreadModuleDump23.method18`). RGB is untouched.
pub fn scale_alpha(argb: u32, factor: f32) -> u32 {
    let scaled = (alpha(argb) as f32 * factor) as i32;
    with_alpha(argb, scaled.clamp(0, 255) as u8)
}

/// True when alpha is `0xFF`.
pub const fn is_opaque(argb: u32) -> bool {
    alpha(argb) == 0xFF
}

/// True when alpha is `0`.
pub const fn is_transparent(argb: u32) -> bool {
    alpha(argb) == 0
}

/// Per-channel linear interpolation, alpha included.
///
/// `t` is clamped to `0..=1`: `0` returns `from`, `1` returns `to`. Channels are
/// rounded half-up, so the result is deterministic for a given `t`.
pub fn lerp(from: u32, to: u32, t: f32) -> u32 {
    let t = t.clamp(0.0, 1.0);
    let mix = |a: u8, b: u8| -> u8 {
        (a as f32 + (b as f32 - a as f32) * t)
            .round()
            .clamp(0.0, 255.0) as u8
    };
    pack_argb(
        mix(alpha(from), alpha(to)),
        mix(red(from), red(to)),
        mix(green(from), green(to)),
        mix(blue(from), blue(to)),
    )
}

/// `java.awt.Color#brighter` with the JDK's factor `0.7`, alpha preserved.
///
/// The JDK quirks are kept: pure black becomes `(3, 3, 3)`, a non-zero channel
/// below `3` is raised to `3`, and each channel is divided by `0.7` in `f32`
/// and truncated.
pub fn brighter(argb: u32) -> u32 {
    const FACTOR: f32 = 0.7;
    // (int) (1.0 / (1.0 - 0.7f)) in the JDK.
    const MINIMUM: i32 = 3;

    let mut r = red(argb) as i32;
    let mut g = green(argb) as i32;
    let mut b = blue(argb) as i32;
    if r == 0 && g == 0 && b == 0 {
        return pack_argb(alpha(argb), MINIMUM as u8, MINIMUM as u8, MINIMUM as u8);
    }
    if r > 0 && r < MINIMUM {
        r = MINIMUM;
    }
    if g > 0 && g < MINIMUM {
        g = MINIMUM;
    }
    if b > 0 && b < MINIMUM {
        b = MINIMUM;
    }
    let channel = |value: i32| ((value as f32 / FACTOR) as i32).min(255) as u8;
    pack_argb(alpha(argb), channel(r), channel(g), channel(b))
}

/// `java.awt.Color#darker` with the JDK's factor `0.7`, alpha preserved.
pub fn darker(argb: u32) -> u32 {
    const FACTOR: f32 = 0.7;
    let channel = |value: u8| ((value as f32 * FACTOR) as i32).max(0) as u8;
    pack_argb(
        alpha(argb),
        channel(red(argb)),
        channel(green(argb)),
        channel(blue(argb)),
    )
}

/// Parses `#AARRGGBB`, `#RRGGBB`, `0x...`, or a decimal Java `int`.
///
/// Six-digit forms are opaque (`#RRGGBB` is `0xFFRRGGBB`), matching
/// `ThreadModuleDump23.method47`; decimal text is read as a signed 32-bit int, so
/// `-1` is `0xFFFFFFFF`. A trailing `L` on decimal text is tolerated.
pub fn parse_argb(text: &str) -> Option<u32> {
    let text = text.trim();
    if let Some(rest) = text.strip_prefix('#') {
        return parse_hex(rest);
    }
    if let Some(rest) = text.strip_prefix("0x").or_else(|| text.strip_prefix("0X")) {
        return parse_hex(rest);
    }
    let text = text.strip_suffix(['l', 'L']).unwrap_or(text);
    text.parse::<i64>().ok().map(|value| value as i32 as u32)
}

fn parse_hex(digits: &str) -> Option<u32> {
    let value = u32::from_str_radix(digits, 16).ok()?;
    Some(match digits.len() {
        6 => value | 0xFF00_0000,
        8 => value,
        _ => return None,
    })
}

/// Formats as `#AARRGGBB`, upper-case (the picker's hex field form).
pub fn format_argb(argb: u32) -> String {
    format!("#{argb:08X}")
}

/// Formats as `#RRGGBB`, upper-case.
pub fn format_rgb(argb: u32) -> String {
    format!("#{:06X}", rgb(argb))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn channels_pack_and_unpack() {
        let argb = pack_argb(0x80, 0x12, 0x34, 0x56);
        assert_eq!(argb, 0x8012_3456);
        assert_eq!(alpha(argb), 0x80);
        assert_eq!(red(argb), 0x12);
        assert_eq!(green(argb), 0x34);
        assert_eq!(blue(argb), 0x56);
        assert_eq!(rgb(argb), 0x0012_3456);
        assert_eq!(with_alpha(argb, 0xFF), 0xFF12_3456);
        assert_eq!(opaque(0x0012_3456), 0xFF12_3456);
        assert_eq!(min_alpha(0x1012_3456, 0x80), 0x8012_3456);
        assert!(!is_opaque(argb));
        assert!(!is_transparent(argb));
        assert!(is_opaque(opaque(argb)));
        assert!(is_transparent(0x0012_3456));
    }

    #[test]
    fn scale_alpha_truncates_and_clamps() {
        assert_eq!(scale_alpha(0xFF00_0000, 0.5), 0x7F00_0000);
        assert_eq!(scale_alpha(0x8000_0000, 2.0), 0xFF00_0000);
        assert_eq!(scale_alpha(0x2000_0000, -1.0), 0x0000_0000);
        assert_eq!(rgb(scale_alpha(0x0012_3456, 1.0)), 0x0012_3456);
    }

    #[test]
    fn parse_and_format_round_trip() {
        for argb in [
            0x0000_0000,
            0xFFFF_FFFF,
            0x8057_88D2,
            0x5C05_0404,
            0x7F12_3456,
        ] {
            assert_eq!(parse_argb(&format_argb(argb)), Some(argb), "{argb:08X}");
        }
        assert_eq!(parse_argb("#FF00FF00"), Some(0xFF00_FF00));
        assert_eq!(parse_argb("#00FF00"), Some(0xFF00_FF00));
        assert_eq!(parse_argb("0x7F00FF00"), Some(0x7F00_FF00));
        assert_eq!(parse_argb("0x00FF00"), Some(0xFF00_FF00));
        // Java ints are signed: -1 is opaque white.
        assert_eq!(parse_argb("-1"), Some(0xFFFF_FFFF));
        assert_eq!(parse_argb("-1627389952"), Some(0x9F00_0000));
        assert_eq!(parse_argb("1543767044"), Some(1543767044));
        assert_eq!(parse_argb("255L"), Some(0xFF));
        assert_eq!(format_argb(0x8057_88D2), "#805788D2");
        assert_eq!(format_rgb(0x8057_88D2), "#5788D2");
    }

    #[test]
    fn malformed_text_fails_closed() {
        for bad in ["", "#", "#12345", "#1234567", "#GGGGGG", "0x123", "12.5", "red", "#123456789"] {
            assert_eq!(parse_argb(bad), None, "{bad}");
        }
    }

    #[test]
    fn brighter_and_darker_match_java_awt() {
        // Values generated with java.awt.Color on JDK 8 (identical on JDK 21).
        let cases: &[(u32, u32, u32, u32)] = &[
            // base, brighter, darker, darker().darker().darker()
            (0xFFC6_C6C6, 0xFFFF_FFFF, 0xFF8A_8A8A, 0xFF43_4343),
            (0xFF40_4040, 0xFF5B_5B5B, 0xFF2C_2C2C, 0xFF15_1515),
            (0xFF30_3550, 0xFF44_4B72, 0xFF21_2538, 0xFF10_111B),
            (0xFF00_0000, 0xFF03_0303, 0xFF00_0000, 0xFF00_0000),
            (0x8001_0203, 0x8004_0404, 0x8000_0102, 0x8000_0000),
            (0x00FF_FFFF, 0x00FF_FFFF, 0x00B2_B2B2, 0x0056_5656),
        ];
        for &(base, brighter_expected, darker_expected, darker3) in cases {
            assert_eq!(brighter(base), brighter_expected, "brighter {base:08X}");
            assert_eq!(darker(base), darker_expected, "darker {base:08X}");
            assert_eq!(
                darker(darker(darker(base))),
                darker3,
                "darker^3 {base:08X}"
            );
        }
    }

    #[test]
    fn lerp_hits_its_endpoints_and_midpoint() {
        assert_eq!(lerp(0xFF00_0000, 0xFFFF_FFFF, 0.0), 0xFF00_0000);
        assert_eq!(lerp(0xFF00_0000, 0xFFFF_FFFF, 1.0), 0xFFFF_FFFF);
        assert_eq!(lerp(0xFF00_0000, 0xFFFF_FFFF, 0.5), 0xFF80_8080);
        assert_eq!(lerp(0x0000_0000, 0xFFFF_FFFF, 2.0), 0xFFFF_FFFF);
        assert_eq!(lerp(0xFF12_3456, 0xFF12_3456, 0.3), 0xFF12_3456);
    }
}
