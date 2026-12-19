//! Chroma: Lunar's animated hue for colour options (`Gui2Extension`).
//!
//! Two modes share one period:
//!
//! ```text
//! scale    = (100.1f - speed) / 100.0f        // f32, then widened to f64
//! WAVE     hue = ((now + p * 2.0e7 * scale) / (1.0e10 * scale)) % 1
//! SHIFT    hue = (now / (1.0e10 * scale)) % 1
//! ```
//!
//! `p` is the phase position: Lunar's callers pass `scaledWidth + scaledHeight - x`
//! (see [`phase_position`]), so WAVE runs diagonally across the screen while SHIFT
//! depends only on time. The resolved colour keeps the base colour's alpha,
//! saturation and brightness and replaces only the hue.

use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use super::hsb::{hsb_to_rgb, lunar_brightness, lunar_saturation};

/// Lowest chroma speed (`chromaSpeed`, an `IntegerOption` range 1..100).
pub const CHROMA_SPEED_MIN: u8 = 1;
/// Highest chroma speed.
pub const CHROMA_SPEED_MAX: u8 = 100;
/// Default chroma speed.
pub const CHROMA_SPEED_DEFAULT: u8 = 40;

/// Animated hue mode, mirroring `Gui2Extension`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum ChromaType {
    /// Position-dependent rainbow (`wave`), the default.
    #[default]
    Wave,
    /// Time-only rainbow (`shift`).
    Shift,
}

impl ChromaType {
    /// Every mode, in enum order.
    pub const ALL: [ChromaType; 2] = [ChromaType::Wave, ChromaType::Shift];

    /// The id Lunar persists (`wave` / `shift`).
    pub const fn as_str(self) -> &'static str {
        match self {
            ChromaType::Wave => "wave",
            ChromaType::Shift => "shift",
        }
    }

    /// The upper-case label Lunar shows in the picker (`WAVE` / `SHIFT`).
    pub const fn label(self) -> &'static str {
        match self {
            ChromaType::Wave => "WAVE",
            ChromaType::Shift => "SHIFT",
        }
    }

    /// Parses `wave` / `shift`, case-insensitively.
    pub fn parse(text: &str) -> Option<Self> {
        match text.trim().to_ascii_lowercase().as_str() {
            "wave" => Some(ChromaType::Wave),
            "shift" => Some(ChromaType::Shift),
            _ => None,
        }
    }
}

impl std::fmt::Display for ChromaType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

impl Serialize for ChromaType {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.serialize_str(self.as_str())
    }
}

impl<'de> Deserialize<'de> for ChromaType {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let text = String::deserialize(deserializer)?;
        ChromaType::parse(&text)
            .ok_or_else(|| D::Error::custom(format!("unknown chroma type: {text}")))
    }
}

impl From<crate::options::color::ChromaType> for ChromaType {
    fn from(value: crate::options::color::ChromaType) -> Self {
        match value {
            crate::options::color::ChromaType::Wave => ChromaType::Wave,
            crate::options::color::ChromaType::Shift => ChromaType::Shift,
        }
    }
}

/// A chroma mode plus its speed. Speed is always clamped to `1..=100`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Chroma {
    kind: ChromaType,
    speed: u8,
}

impl Chroma {
    /// Default chroma: WAVE at speed 40.
    pub const DEFAULT: Chroma = Chroma {
        kind: ChromaType::Wave,
        speed: CHROMA_SPEED_DEFAULT,
    };

    /// Builds a chroma, clamping the speed to Lunar's 1..100 range.
    pub const fn new(kind: ChromaType, speed: u8) -> Self {
        let speed = if speed < CHROMA_SPEED_MIN {
            CHROMA_SPEED_MIN
        } else if speed > CHROMA_SPEED_MAX {
            CHROMA_SPEED_MAX
        } else {
            speed
        };
        Chroma { kind, speed }
    }

    /// The mode.
    pub const fn kind(self) -> ChromaType {
        self.kind
    }

    /// The clamped speed.
    pub const fn speed(self) -> u8 {
        self.speed
    }

    /// `(100.1f - speed) / 100.0f`, evaluated in `f32` then widened, exactly as
    /// `Gui2Extension` does. Higher speed means a shorter period.
    pub fn scale(self) -> f64 {
        ((100.1f32 - self.speed as f32) / 100.0f32) as f64
    }

    /// The hue at a phase position and nanosecond timestamp, in `0.0..=1.0` for
    /// non-negative time. `position` is `p` from the module docs, not a raw
    /// screen coordinate.
    pub fn hue(self, position: f32, now_nanos: i64) -> f32 {
        let scale = self.scale();
        let period = 1.0e10 * scale;
        match self.kind {
            ChromaType::Wave => {
                let advance = 2.0e7 * scale;
                ((now_nanos as f64 + position as f64 * advance) / period % 1.0) as f32
            }
            ChromaType::Shift => (now_nanos as f64 / period % 1.0) as f32,
        }
    }

    /// Applies the chroma to `base_argb`, keeping alpha, saturation and
    /// brightness and replacing hue.
    pub fn apply(self, base_argb: u32, position: f32, now_nanos: i64) -> u32 {
        let hue = self.hue(position, now_nanos);
        (base_argb & 0xFF00_0000)
            | (hsb_to_rgb(hue, lunar_saturation(base_argb), lunar_brightness(base_argb))
                & 0x00FF_FFFF)
    }
}

impl Default for Chroma {
    fn default() -> Self {
        Chroma::DEFAULT
    }
}

/// Converts a screen position into the phase position chroma expects:
/// `scaledWidth + scaledHeight - position`, as `ColorOption.method14` does.
pub fn phase_position(scaled_width: f32, scaled_height: f32, position: f32) -> f32 {
    (scaled_width + scaled_height) - position
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `Gui2Extension`'s exact arithmetic run in Java on JDK 8 (identical on JDK 21).
    const CHROMA_CASES: &[(u32, u8, ChromaType, f32, i64, u32)] = &[
        (0x8057_88D2, 40, ChromaType::Wave, 0.0, 0, 0x80D2_5757),
        (
            0x8057_88D2,
            40,
            ChromaType::Shift,
            0.0,
            123_456_789_012_345,
            0x80D2_57A5,
        ),
        (0xFFFF_0000, 1, ChromaType::Wave, 100.0, 0, 0xFFCC_FF00),
        (
            0xFFFF_0000,
            100,
            ChromaType::Shift,
            37.5,
            123_456_789_012_345,
            0xFF00_6FFF,
        ),
        (0x7F12_3456, 40, ChromaType::Wave, 100.0, 0, 0x7F48_5612),
        (
            0x7F12_3456,
            40,
            ChromaType::Shift,
            -7.25,
            -987_654_321,
            0x7F56_1255,
        ),
        (0x0000_0000, 40, ChromaType::Wave, 0.0, 0, 0x0000_0000),
        (
            0xFFC6_C6C6,
            40,
            ChromaType::Wave,
            37.5,
            123_456_789_012_345,
            0xFFC6_C6C6,
        ),
        (0xFF00_0000, 40, ChromaType::Wave, 0.0, 0, 0xFF00_0000),
        (
            0x8057_88D2,
            1,
            ChromaType::Wave,
            37.5,
            123_456_789_012_345,
            0x80D2_57B4,
        ),
        (
            0x8057_88D2,
            100,
            ChromaType::Shift,
            100.0,
            -987_654_321,
            0x80A1_D257,
        ),
        (0xFFC6_C6C6, 1, ChromaType::Shift, 0.0, 0, 0xFFC6_C6C6),
        (
            0xFF00_0000,
            100,
            ChromaType::Wave,
            37.5,
            123_456_789_012_345,
            0xFF00_0000,
        ),
        (
            0x0000_0000,
            100,
            ChromaType::Shift,
            100.0,
            -987_654_321,
            0x0000_0000,
        ),
        (0x7F12_3456, 1, ChromaType::Wave, 0.0, 0, 0x7F56_1212),
        (
            0x7F12_3456,
            100,
            ChromaType::Wave,
            -7.25,
            123_456_789_012_345,
            0x7F12_3556,
        ),
        (0xFFFF_0000, 40, ChromaType::Wave, 0.0, 0, 0xFFFF_0000),
    ];

    #[test]
    fn chroma_matches_lunar_java() {
        for &(base, speed, kind, position, now, expected) in CHROMA_CASES {
            let chroma = Chroma::new(kind, speed);
            assert_eq!(
                chroma.apply(base, position, now),
                expected,
                "{base:08X} speed {speed} {kind:?} pos {position} now {now}"
            );
        }
    }

    #[test]
    fn speed_is_clamped_to_lunar_range() {
        assert_eq!(Chroma::new(ChromaType::Wave, 0).speed(), 1);
        assert_eq!(Chroma::new(ChromaType::Wave, 255).speed(), 100);
        assert_eq!(Chroma::default().speed(), 40);
        assert_eq!(Chroma::default().kind(), ChromaType::Wave);
    }

    #[test]
    fn wave_depends_on_position_and_shift_does_not() {
        let now = 123_456_789;
        let wave = Chroma::new(ChromaType::Wave, 40);
        let shift = Chroma::new(ChromaType::Shift, 40);
        assert_eq!(shift.hue(0.0, now), shift.hue(500.0, now));
        assert_ne!(wave.hue(0.0, now), wave.hue(80.0, now));
        assert_eq!(wave.hue(10.0, now), wave.hue(10.0, now));
    }

    #[test]
    fn phase_position_inverts_the_screen_position() {
        assert_eq!(phase_position(320.0, 240.0, 0.0), 560.0);
        assert_eq!(phase_position(320.0, 240.0, 560.0), 0.0);
        assert_eq!(phase_position(320.0, 240.0, 60.0), 500.0);
    }

    #[test]
    fn default_speed_gives_the_documented_period() {
        // One hue cycle at speed 40 is 6.01 s, and one position unit is 0.002 of a cycle.
        let chroma = Chroma::default();
        let period = 1.0e10 * chroma.scale();
        assert!((period / 1.0e9 - 6.01).abs() < 1.0e-6, "{period}");
        let step = (2.0e7 * chroma.scale()) / period;
        assert!((step - 0.002).abs() < 1.0e-12, "{step}");
    }

    #[test]
    fn chroma_type_serde_uses_lunar_ids() {
        assert_eq!(serde_json::to_string(&ChromaType::Wave).unwrap(), "\"wave\"");
        assert_eq!(serde_json::to_string(&ChromaType::Shift).unwrap(), "\"shift\"");
        assert_eq!(
            serde_json::from_str::<ChromaType>("\"SHIFT\"").unwrap(),
            ChromaType::Shift
        );
        assert!(serde_json::from_str::<ChromaType>("\"spin\"").is_err());
        assert_eq!(ChromaType::parse(" wave "), Some(ChromaType::Wave));
        assert_eq!(ChromaType::Shift.label(), "SHIFT");
        assert_eq!(ChromaType::Shift.to_string(), "shift");
        assert_eq!(ChromaType::ALL, [ChromaType::Wave, ChromaType::Shift]);
    }

    #[test]
    fn converts_from_the_options_chroma_type() {
        use crate::options::color::ChromaType as OptionChromaType;
        assert_eq!(ChromaType::from(OptionChromaType::Wave), ChromaType::Wave);
        assert_eq!(ChromaType::from(OptionChromaType::Shift), ChromaType::Shift);
    }
}
