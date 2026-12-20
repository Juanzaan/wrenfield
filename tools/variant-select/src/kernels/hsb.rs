//! Kernel: HSB (hue, saturation, brightness) to 8-bit RGB.
//!
//! Three strategies: the direct float formula, a sector/ramp lookup table and
//! 16.16 fixed-point. Fixtures stay on exactly representable inputs (hue
//! multiples of 15 degrees, dyadic saturation and brightness) so every
//! variant can be held to exact parity rather than a tolerance.

use crate::clock::Clock;
use crate::harness::Harness;
use crate::kernels::{Kernel, KernelReport};
use crate::variant::{boxed, FixtureSet, Variant};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hsb {
    pub h: f32,
    pub s: f32,
    pub b: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

/// Which channels carry `c` for each hue sector.
const SECTOR_C: [[f32; 3]; 6] = [
    [1.0, 0.0, 0.0],
    [0.0, 1.0, 0.0],
    [0.0, 1.0, 0.0],
    [0.0, 0.0, 1.0],
    [0.0, 0.0, 1.0],
    [1.0, 0.0, 0.0],
];

/// Which channel carries `x` for each hue sector.
const SECTOR_X: [[f32; 3]; 6] = [
    [0.0, 1.0, 0.0],
    [1.0, 0.0, 0.0],
    [0.0, 0.0, 1.0],
    [0.0, 1.0, 0.0],
    [1.0, 0.0, 0.0],
    [0.0, 0.0, 1.0],
];

const SECTOR_C_INT: [[u64; 3]; 6] = [
    [1, 0, 0],
    [0, 1, 0],
    [0, 1, 0],
    [0, 0, 1],
    [0, 0, 1],
    [1, 0, 0],
];

const SECTOR_X_INT: [[u64; 3]; 6] = [
    [0, 1, 0],
    [1, 0, 0],
    [0, 0, 1],
    [0, 1, 0],
    [1, 0, 0],
    [0, 0, 1],
];

fn round8(channel: f32) -> u8 {
    (channel.clamp(0.0, 1.0) * 255.0 + 0.5) as u8
}

/// The reference implementation: textbook float conversion.
///
/// This is both the `float-naive` variant and the parity oracle for fixtures.
pub fn reference(input: Hsb) -> Rgb {
    let Hsb { h, s, b } = input;
    let c = b * s;
    let hp = (h / 60.0).rem_euclid(6.0);
    let x = c * (1.0 - ((hp % 2.0) - 1.0).abs());
    let (r, g, blue) = match hp as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let m = b - c;
    Rgb {
        r: round8(r + m),
        g: round8(g + m),
        b: round8(blue + m),
    }
}

fn fixed_point(input: Hsb) -> Rgb {
    let Hsb { h, s, b } = input;
    let sector_f = (h / 60.0).rem_euclid(6.0);
    let sector = sector_f as usize;
    let frac = sector_f - sector as f32;

    let fraction = (frac * 65536.0) as u64;
    let value = (b.clamp(0.0, 1.0) * 65536.0) as u64;
    let saturation = (s.clamp(0.0, 1.0) * 65536.0) as u64;

    let c = (value * saturation) >> 16;
    let ramp = if sector % 2 == 0 {
        fraction
    } else {
        65536 - fraction
    };
    let x = (c * ramp) >> 16;
    let m = value - c;

    let channel = |role: u64, xr: u64| -> u8 {
        let scaled = c * role + x * xr + m;
        ((scaled * 255 + 32768) >> 16) as u8
    };

    let base = SECTOR_C_INT[sector];
    let xr = SECTOR_X_INT[sector];
    Rgb {
        r: channel(base[0], xr[0]),
        g: channel(base[1], xr[1]),
        b: channel(base[2], xr[2]),
    }
}

/// Sector/ramp table: the hue fraction indexes a precomputed ramp instead of
/// being fed through the absolute-value formula.
struct LutVariant {
    ramp: [f32; 1024],
}

impl LutVariant {
    fn new() -> Self {
        let mut ramp = [0.0f32; 1024];
        for (index, slot) in ramp.iter_mut().enumerate() {
            *slot = index as f32 / 1024.0;
        }
        Self { ramp }
    }
}

impl Variant<Hsb, Rgb> for LutVariant {
    fn name(&self) -> &'static str {
        "lookup-table"
    }

    fn run(&self, input: &Hsb) -> Rgb {
        let Hsb { h, s, b } = *input;
        let sector_f = (h / 60.0).rem_euclid(6.0);
        let sector = sector_f as usize;
        let frac = sector_f - sector as f32;
        let index = ((frac * 1024.0) as usize).min(1023);
        let factor = if sector % 2 == 0 {
            self.ramp[index]
        } else {
            1.0 - self.ramp[index]
        };

        let c = b * s;
        let x = c * factor;
        let m = b - c;
        let base = SECTOR_C[sector];
        let xr = SECTOR_X[sector];

        Rgb {
            r: round8(c * base[0] + x * xr[0] + m),
            g: round8(c * base[1] + x * xr[1] + m),
            b: round8(c * base[2] + x * xr[2] + m),
        }
    }
}

/// Fixtures on exactly representable inputs, with the float reference as oracle.
pub fn fixtures() -> FixtureSet<Hsb, Rgb> {
    let mut set = FixtureSet::new("hsb");
    let levels = [0.0f32, 0.25, 0.5, 0.75, 1.0];
    let mut hue = 0.0f32;
    while hue < 360.0 {
        for &s in &levels {
            for &b in &levels {
                let input = Hsb { h: hue, s, b };
                set.push(input, reference(input));
            }
        }
        hue += 15.0;
    }
    set
}

pub fn variants() -> Vec<Box<dyn Variant<Hsb, Rgb>>> {
    vec![
        boxed("float-naive", |input: &Hsb| reference(*input)),
        Box::new(LutVariant::new()),
        boxed("fixed-point", |input: &Hsb| fixed_point(*input)),
    ]
}

pub struct HsbKernel;

impl Kernel for HsbKernel {
    fn name(&self) -> &'static str {
        "colour HSB -> RGB8"
    }

    fn run(&self, harness: &mut Harness<Box<dyn Clock>>) -> KernelReport {
        let fixtures = fixtures();
        let variants = variants();
        let evaluations = harness.evaluate(&variants, &fixtures);
        let notes = vec![format!(
            "{} fixtures, exact parity domain: hue multiples of 15 deg, dyadic s/b",
            fixtures.len()
        )];
        KernelReport {
            kernel: self.name(),
            evaluations,
            notes,
        }
    }
}
