//! Lunar's 33 easing identifiers as exact formulas, plus name parsing.
//!
//! [`crate::molang::ease`] already evaluates the same family from a string;
//! this module is the typed version a state machine or transition stores, so a
//! descriptor parsed once does not re-normalise a string every frame. The
//! formulas are `meixzlmxnidcvr` (`research/51` §3.6) and the identifiers are
//! its registry names, case-insensitive, with `none`/`custom` aliasing
//! `linear` and unknown names falling back to `linear` (`fromString`).
//!
//! Two quirks are kept faithfully:
//!
//! - `easeincirc` uses the shipped `lunar.easeincirc` Molang body
//!   `sqrt(1 - (p - 1)^2)`, which is exactly `easeoutcirc` - a copy bug in
//!   Lunar's own asset (`research/62` §3.4).
//! - `easeinoutback` passes `arg * 1.525` into the same overshoot helper as
//!   `easeinback`, so the default in-out overshoot is `1.525 * 1.70158`.
//!
//! `t` is clamped to `[0, 1]` at the boundary (the source assumes a normalised
//! progress; several formulas produce NaN outside it).

use std::f32::consts::PI;

/// One of Lunar's 33 easing types (`dubrhzfwkqugjd`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum EasingType {
    #[default]
    Linear,
    Step,
    EaseInSine,
    EaseOutSine,
    EaseInOutSine,
    EaseInQuad,
    EaseOutQuad,
    EaseInOutQuad,
    EaseInCubic,
    EaseOutCubic,
    EaseInOutCubic,
    EaseInQuart,
    EaseOutQuart,
    EaseInOutQuart,
    EaseInQuint,
    EaseOutQuint,
    EaseInOutQuint,
    EaseInExpo,
    EaseOutExpo,
    EaseInOutExpo,
    EaseInCirc,
    EaseOutCirc,
    EaseInOutCirc,
    EaseInBack,
    EaseOutBack,
    EaseInOutBack,
    EaseInElastic,
    EaseOutElastic,
    EaseInOutElastic,
    EaseInBounce,
    EaseOutBounce,
    EaseInOutBounce,
    CatmullRom,
}

/// Every easing type, in registry order.
pub const ALL_EASINGS: [EasingType; 33] = [
    EasingType::Linear,
    EasingType::Step,
    EasingType::EaseInSine,
    EasingType::EaseOutSine,
    EasingType::EaseInOutSine,
    EasingType::EaseInQuad,
    EasingType::EaseOutQuad,
    EasingType::EaseInOutQuad,
    EasingType::EaseInCubic,
    EasingType::EaseOutCubic,
    EasingType::EaseInOutCubic,
    EasingType::EaseInQuart,
    EasingType::EaseOutQuart,
    EasingType::EaseInOutQuart,
    EasingType::EaseInQuint,
    EasingType::EaseOutQuint,
    EasingType::EaseInOutQuint,
    EasingType::EaseInExpo,
    EasingType::EaseOutExpo,
    EasingType::EaseInOutExpo,
    EasingType::EaseInCirc,
    EasingType::EaseOutCirc,
    EasingType::EaseInOutCirc,
    EasingType::EaseInBack,
    EasingType::EaseOutBack,
    EasingType::EaseInOutBack,
    EasingType::EaseInElastic,
    EasingType::EaseOutElastic,
    EasingType::EaseInOutElastic,
    EasingType::EaseInBounce,
    EasingType::EaseOutBounce,
    EasingType::EaseInOutBounce,
    EasingType::CatmullRom,
];

impl EasingType {
    /// Registry identifier (`easeinsine`, `catmullrom`, ...).
    pub fn identifier(self) -> &'static str {
        match self {
            Self::Linear => "linear",
            Self::Step => "step",
            Self::EaseInSine => "easeinsine",
            Self::EaseOutSine => "easeoutsine",
            Self::EaseInOutSine => "easeinoutsine",
            Self::EaseInQuad => "easeinquad",
            Self::EaseOutQuad => "easeoutquad",
            Self::EaseInOutQuad => "easeinoutquad",
            Self::EaseInCubic => "easeincubic",
            Self::EaseOutCubic => "easeoutcubic",
            Self::EaseInOutCubic => "easeinoutcubic",
            Self::EaseInQuart => "easeinquart",
            Self::EaseOutQuart => "easeoutquart",
            Self::EaseInOutQuart => "easeinoutquart",
            Self::EaseInQuint => "easeinquint",
            Self::EaseOutQuint => "easeoutquint",
            Self::EaseInOutQuint => "easeinoutquint",
            Self::EaseInExpo => "easeinexpo",
            Self::EaseOutExpo => "easeoutexpo",
            Self::EaseInOutExpo => "easeinoutexpo",
            Self::EaseInCirc => "easeincirc",
            Self::EaseOutCirc => "easeoutcirc",
            Self::EaseInOutCirc => "easeinoutcirc",
            Self::EaseInBack => "easeinback",
            Self::EaseOutBack => "easeoutback",
            Self::EaseInOutBack => "easeinoutback",
            Self::EaseInElastic => "easeinelastic",
            Self::EaseOutElastic => "easeoutelastic",
            Self::EaseInOutElastic => "easeinoutelastic",
            Self::EaseInBounce => "easeinbounce",
            Self::EaseOutBounce => "easeoutbounce",
            Self::EaseInOutBounce => "easeinoutbounce",
            Self::CatmullRom => "catmullrom",
        }
    }

    /// Parse a registry name (`fromString`): case-insensitive, `none` and
    /// `custom` alias `linear`, unknown names fall back to `linear`.
    pub fn parse(name: &str) -> Self {
        let key = name
            .chars()
            .filter(|c| c.is_ascii_alphanumeric())
            .collect::<String>()
            .to_ascii_lowercase();
        match key.as_str() {
            "step" => Self::Step,
            "easeinsine" => Self::EaseInSine,
            "easeoutsine" => Self::EaseOutSine,
            "easeinoutsine" => Self::EaseInOutSine,
            "easeinquad" => Self::EaseInQuad,
            "easeoutquad" => Self::EaseOutQuad,
            "easeinoutquad" => Self::EaseInOutQuad,
            "easeincubic" => Self::EaseInCubic,
            "easeoutcubic" => Self::EaseOutCubic,
            "easeinoutcubic" => Self::EaseInOutCubic,
            "easeinquart" => Self::EaseInQuart,
            "easeoutquart" => Self::EaseOutQuart,
            "easeinoutquart" => Self::EaseInOutQuart,
            "easeinquint" => Self::EaseInQuint,
            "easeoutquint" => Self::EaseOutQuint,
            "easeinoutquint" => Self::EaseInOutQuint,
            "easeinexpo" => Self::EaseInExpo,
            "easeoutexpo" => Self::EaseOutExpo,
            "easeinoutexpo" => Self::EaseInOutExpo,
            "easeincirc" => Self::EaseInCirc,
            "easeoutcirc" => Self::EaseOutCirc,
            "easeinoutcirc" => Self::EaseInOutCirc,
            "easeinback" => Self::EaseInBack,
            "easeoutback" => Self::EaseOutBack,
            "easeinoutback" => Self::EaseInOutBack,
            "easeinelastic" => Self::EaseInElastic,
            "easeoutelastic" => Self::EaseOutElastic,
            "easeinoutelastic" => Self::EaseInOutElastic,
            "easeinbounce" => Self::EaseInBounce,
            "easeoutbounce" => Self::EaseOutBounce,
            "easeinoutbounce" => Self::EaseInOutBounce,
            "catmullrom" => Self::CatmullRom,
            // "linear", "none", "custom" and anything unknown.
            _ => Self::Linear,
        }
    }

    /// Evaluate this easing at normalised progress `t` with Bedrock easing
    /// arguments. The first argument is used by `step`, `back`, `elastic` and
    /// `bounce`; `catmullrom` reads up to four neighbour values.
    pub fn ease(self, t: f32, args: &[f32]) -> f32 {
        let t = if t.is_nan() { 0.0 } else { t.clamp(0.0, 1.0) };
        let arg = args.first().copied().unwrap_or(f32::NAN);
        match self {
            Self::Linear => t,
            Self::Step => step(t, arg),
            Self::EaseInSine => sine(t),
            Self::EaseOutSine => 1.0 - sine(1.0 - t),
            Self::EaseInOutSine => symmetric(t, sine),
            Self::EaseInQuad => quad(t),
            Self::EaseOutQuad => 1.0 - quad(1.0 - t),
            Self::EaseInOutQuad => symmetric(t, quad),
            Self::EaseInCubic => cubic(t),
            Self::EaseOutCubic => 1.0 - cubic(1.0 - t),
            Self::EaseInOutCubic => symmetric(t, cubic),
            Self::EaseInQuart => quart(t),
            Self::EaseOutQuart => 1.0 - quart(1.0 - t),
            Self::EaseInOutQuart => symmetric(t, quart),
            Self::EaseInQuint => quint(t),
            Self::EaseOutQuint => 1.0 - quint(1.0 - t),
            Self::EaseInOutQuint => symmetric(t, quint),
            Self::EaseInExpo => {
                if t == 0.0 {
                    0.0
                } else {
                    expo(t)
                }
            }
            Self::EaseOutExpo => {
                if t == 1.0 {
                    1.0
                } else {
                    1.0 - expo(1.0 - t)
                }
            }
            Self::EaseInOutExpo => {
                if t == 0.0 {
                    0.0
                } else if t == 1.0 {
                    1.0
                } else {
                    symmetric(t, expo)
                }
            }
            // Lunar's shipped `lunar.easeincirc` is `sqrt(1 - (p - 1)^2)`,
            // identical to `easeoutcirc` (research/62 §3.4 keeps the bug).
            Self::EaseInCirc => 1.0 - circle(1.0 - t),
            Self::EaseOutCirc => 1.0 - circle(1.0 - t),
            Self::EaseInOutCirc => symmetric(t, circle),
            Self::EaseInBack => back(t, arg),
            Self::EaseOutBack => 1.0 - back(1.0 - t, arg),
            Self::EaseInOutBack => {
                let overshoot = if arg.is_nan() { 1.525 } else { arg * 1.525 };
                if t < 0.5 {
                    back(t * 2.0, overshoot) / 2.0
                } else {
                    1.0 - back((1.0 - t) * 2.0, overshoot) / 2.0
                }
            }
            Self::EaseInElastic => elastic(t, arg),
            Self::EaseOutElastic => 1.0 - elastic(1.0 - t, arg),
            Self::EaseInOutElastic => {
                let period = if arg.is_nan() { 1.0 } else { arg } / 1.5;
                if t < 0.5 {
                    elastic(t * 2.0, period) / 2.0
                } else {
                    1.0 - elastic((1.0 - t) * 2.0, period) / 2.0
                }
            }
            Self::EaseInBounce => 1.0 - bounce(1.0 - t, arg),
            Self::EaseOutBounce => bounce(t, arg),
            Self::EaseInOutBounce => {
                if t < 0.5 {
                    (1.0 - bounce(1.0 - 2.0 * t, f32::NAN)) / 2.0
                } else {
                    (1.0 + bounce(2.0 * t - 1.0, f32::NAN)) / 2.0
                }
            }
            Self::CatmullRom => {
                if args.len() >= 4 {
                    // Neighbour-aware keyframe path: p0, p1, p2, p3 in order.
                    hermite(t, args[0], args[1], args[2], args[3])
                } else {
                    // No neighbours: the identity curve, like `molang::ease`.
                    t
                }
            }
        }
    }
}

#[inline]
fn sine(t: f32) -> f32 {
    1.0 - (t * PI / 2.0).cos()
}

#[inline]
fn quad(t: f32) -> f32 {
    t * t
}

#[inline]
fn cubic(t: f32) -> f32 {
    t * t * t
}

#[inline]
fn quart(t: f32) -> f32 {
    t * t * t * t
}

#[inline]
fn quint(t: f32) -> f32 {
    t * t * t * t * t
}

#[inline]
fn circle(t: f32) -> f32 {
    1.0 - (1.0 - t * t).max(0.0).sqrt()
}

#[inline]
fn expo(t: f32) -> f32 {
    2f32.powf(10.0 * (t - 1.0))
}

/// `t < 0.5 ? f(2t)/2 : 1 - f(2(1-t))/2` - the in-out shape every family shares.
#[inline]
fn symmetric(t: f32, f: impl Fn(f32) -> f32) -> f32 {
    if t < 0.5 {
        f(t * 2.0) / 2.0
    } else {
        1.0 - f((1.0 - t) * 2.0) / 2.0
    }
}

fn back(t: f32, overshoot: f32) -> f32 {
    let s = if overshoot.is_nan() {
        1.70158
    } else {
        overshoot * 1.70158
    };
    t * t * ((s + 1.0) * t - s)
}

fn elastic(t: f32, period: f32) -> f32 {
    if t == 0.0 {
        0.0
    } else if t == 1.0 {
        1.0
    } else {
        let p = if period.is_nan() { 1.0 } else { period };
        2f32.powf(10.0 * t - 10.0) * ((t - 1.0) * p * 20.0 * PI / 3.0).cos()
    }
}

fn bounce(t: f32, bounce_arg: f32) -> f32 {
    let b = if bounce_arg.is_nan() { 0.25 } else { bounce_arg };
    let q0 = 7.5625 * t * t;
    let q1 = 30.25 * b * (t - 0.545_454_56).powi(2) + 1.0 - b;
    let q2 = 121.0 * b * b * (t - 0.818_181_8).powi(2) + 1.0 - b * b;
    let q3 = 484.0 * b * b * b * (t - 0.954_545_44).powi(2) + 1.0 - b * b * b;
    q0.min(q1).min(q2).min(q3)
}

fn step(t: f32, step_arg: f32) -> f32 {
    // Java casts the float to int (truncation); Rust `as` saturates, so a huge
    // argument lands on i32::MAX instead of wrapping negative.
    let n = (if step_arg.is_nan() {
        2.0
    } else {
        step_arg.max(2.0)
    }) as i32;
    let n = n.max(1) as usize;
    let s = 1.0 / n as f32;
    if t < 0.0 {
        return 0.0;
    }
    let last = (n - 1) as f32 * s;
    if t > last {
        return last;
    }
    let (mut low, mut high) = (0usize, n - 1);
    while high - low != 1 {
        let mid = low + (high - low) / 2;
        if t >= mid as f32 * s {
            low = mid;
        } else {
            high = mid;
        }
    }
    low as f32 * s
}

/// Cubic Hermite used by `catmullrom` (`research/38` §4.2):
/// `0.5*(2p1 + (p2-p0)t + (2p0-5p1+4p2-p3)t² + (3p1-p0-3p2+p3)t³)`.
pub fn hermite(t: f32, p0: f32, p1: f32, p2: f32, p3: f32) -> f32 {
    0.5 * (2.0 * p1
        + (p2 - p0) * t
        + (2.0 * p0 - 5.0 * p1 + 4.0 * p2 - p3) * t * t
        + (3.0 * p1 - p0 - 3.0 * p2 + p3) * t * t * t)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() <= 1e-5
    }

    #[test]
    fn all_33_identifiers_round_trip() {
        assert_eq!(ALL_EASINGS.len(), 33);
        for easing in ALL_EASINGS {
            assert_eq!(EasingType::parse(easing.identifier()), easing);
            // Case-insensitive, separators ignored.
            let shouty = easing.identifier().to_ascii_uppercase();
            assert_eq!(EasingType::parse(&shouty), easing, "{shouty}");
        }
        assert_eq!(EasingType::parse("none"), EasingType::Linear);
        assert_eq!(EasingType::parse("custom"), EasingType::Linear);
        assert_eq!(EasingType::parse("EaseInOutSine"), EasingType::EaseInOutSine);
        assert_eq!(EasingType::parse("ease-in-out-sine"), EasingType::EaseInOutSine);
        assert_eq!(EasingType::parse("catmull-rom"), EasingType::CatmullRom);
        assert_eq!(EasingType::parse("nonsense"), EasingType::Linear);
        assert_eq!(EasingType::parse(""), EasingType::Linear);
        assert_eq!(EasingType::default(), EasingType::Linear);
    }

    /// One assertion per formula, against the closed form written out in the
    /// test (the source table from research/51 §3.6).
    #[test]
    fn every_formula_matches_its_closed_form() {
        let t = 0.3f32;
        let arg = 0.5f32;
        let sine = |x: f32| 1.0 - (x * PI / 2.0).cos();
        let quad = |x: f32| x * x;
        let cubic = |x: f32| x * x * x;
        let circle = |x: f32| 1.0 - (1.0 - x * x).max(0.0).sqrt();
        let expo = |x: f32| 2f32.powf(10.0 * (x - 1.0));
        let back = |x: f32, b: f32| x * x * ((b * 1.70158 + 1.0) * x - b * 1.70158);
        let elastic = |x: f32, p: f32| {
            if x == 0.0 {
                0.0
            } else if x == 1.0 {
                1.0
            } else {
                2f32.powf(10.0 * x - 10.0) * ((x - 1.0) * p * 20.0 * PI / 3.0).cos()
            }
        };
        let bounce = |x: f32, b: f32| {
            let q0 = 7.5625 * x * x;
            let q1 = 30.25 * b * (x - 0.545_454_56).powi(2) + 1.0 - b;
            let q2 = 121.0 * b * b * (x - 0.818_181_8).powi(2) + 1.0 - b * b;
            let q3 = 484.0 * b * b * b * (x - 0.954_545_44).powi(2) + 1.0 - b * b * b;
            q0.min(q1).min(q2).min(q3)
        };
        let sym = |x: f32, f: &dyn Fn(f32) -> f32| {
            if x < 0.5 {
                f(x * 2.0) / 2.0
            } else {
                1.0 - f((1.0 - x) * 2.0) / 2.0
            }
        };
        let step = |x: f32, n: f32| {
            let n = n.max(2.0) as usize;
            let s = 1.0 / n as f32;
            ((x / s).floor() as usize).min(n - 1) as f32 * s
        };

        let expected = |easing: EasingType| -> f32 {
            match easing {
                EasingType::Linear => t,
                EasingType::Step => step(t, arg),
                EasingType::EaseInSine => sine(t),
                EasingType::EaseOutSine => 1.0 - sine(1.0 - t),
                EasingType::EaseInOutSine => sym(t, &sine),
                EasingType::EaseInQuad => quad(t),
                EasingType::EaseOutQuad => 1.0 - quad(1.0 - t),
                EasingType::EaseInOutQuad => sym(t, &quad),
                EasingType::EaseInCubic => cubic(t),
                EasingType::EaseOutCubic => 1.0 - cubic(1.0 - t),
                EasingType::EaseInOutCubic => sym(t, &cubic),
                EasingType::EaseInQuart => t.powi(4),
                EasingType::EaseOutQuart => 1.0 - (1.0 - t).powi(4),
                EasingType::EaseInOutQuart => sym(t, &|x| x.powi(4)),
                EasingType::EaseInQuint => t.powi(5),
                EasingType::EaseOutQuint => 1.0 - (1.0 - t).powi(5),
                EasingType::EaseInOutQuint => sym(t, &|x| x.powi(5)),
                EasingType::EaseInExpo => expo(t),
                EasingType::EaseOutExpo => 1.0 - expo(1.0 - t),
                EasingType::EaseInOutExpo => sym(t, &expo),
                // The shipped bug: in-circ is out-circ.
                EasingType::EaseInCirc | EasingType::EaseOutCirc => 1.0 - circle(1.0 - t),
                EasingType::EaseInOutCirc => sym(t, &circle),
                EasingType::EaseInBack => back(t, arg),
                EasingType::EaseOutBack => 1.0 - back(1.0 - t, arg),
                EasingType::EaseInOutBack => {
                    let b = arg * 1.525;
                    if t < 0.5 {
                        back(t * 2.0, b) / 2.0
                    } else {
                        1.0 - back((1.0 - t) * 2.0, b) / 2.0
                    }
                }
                EasingType::EaseInElastic => elastic(t, arg),
                EasingType::EaseOutElastic => 1.0 - elastic(1.0 - t, arg),
                EasingType::EaseInOutElastic => {
                    let p = arg / 1.5;
                    if t < 0.5 {
                        elastic(t * 2.0, p) / 2.0
                    } else {
                        1.0 - elastic((1.0 - t) * 2.0, p) / 2.0
                    }
                }
                EasingType::EaseInBounce => 1.0 - bounce(1.0 - t, arg),
                EasingType::EaseOutBounce => bounce(t, arg),
                EasingType::EaseInOutBounce => {
                    if t < 0.5 {
                        (1.0 - bounce(1.0 - 2.0 * t, 0.25)) / 2.0
                    } else {
                        (1.0 + bounce(2.0 * t - 1.0, 0.25)) / 2.0
                    }
                }
                EasingType::CatmullRom => t,
            }
        };

        for easing in ALL_EASINGS {
            let got = easing.ease(t, &[arg]);
            let want = expected(easing);
            assert!(
                close(got, want),
                "{}: got {got}, want {want}",
                easing.identifier()
            );
        }
    }

    #[test]
    fn easeincirc_is_easeoutcirc_faithfully() {
        for t in [0.0f32, 0.1, 0.25, 0.5, 0.75, 0.9, 1.0] {
            assert_eq!(
                EasingType::EaseInCirc.ease(t, &[]),
                EasingType::EaseOutCirc.ease(t, &[]),
                "the shipped bug is preserved at {t}"
            );
        }
        // ... and it is the out-circ formula, not the in-circ one.
        let t = 0.5f32;
        assert!(close(EasingType::EaseInCirc.ease(t, &[]), (1.0f32 - 0.25).sqrt()));
        assert!(!close(EasingType::EaseInCirc.ease(t, &[]), 1.0 - (1.0f32 - 0.25).sqrt()));
    }

    #[test]
    fn endpoints_and_hostile_input() {
        for easing in ALL_EASINGS {
            if easing == EasingType::Step {
                continue; // step never reaches 1: it tops out at (n-1)/n
            }
            assert!(close(easing.ease(0.0, &[]), 0.0), "{} at 0", easing.identifier());
            assert!(close(easing.ease(1.0, &[]), 1.0), "{} at 1", easing.identifier());
        }
        // Step: n = 2 -> the search starts with high-low == 1, so it returns
        // the low bucket; only t past the last bucket reaches (n-1)/n.
        assert_eq!(EasingType::Step.ease(0.0, &[]), 0.0);
        assert_eq!(EasingType::Step.ease(0.49, &[]), 0.0);
        assert_eq!(EasingType::Step.ease(0.5, &[]), 0.0);
        assert_eq!(EasingType::Step.ease(0.75, &[]), 0.5);
        assert_eq!(EasingType::Step.ease(1.0, &[]), 0.5);
        assert_eq!(EasingType::Step.ease(0.25, &[4.0]), 0.25);
        // NaN time, NaN arg and out-of-range progress never produce NaN.
        assert_eq!(EasingType::Linear.ease(f32::NAN, &[]), 0.0);
        assert_eq!(EasingType::EaseInCirc.ease(-1.0, &[]), 0.0);
        assert_eq!(EasingType::EaseInCirc.ease(2.0, &[]), 1.0);
        for easing in ALL_EASINGS {
            assert!(easing.ease(f32::NAN, &[f32::NAN]).is_finite(), "{}", easing.identifier());
            assert!(easing.ease(f32::INFINITY, &[]).is_finite(), "{}", easing.identifier());
        }
    }

    #[test]
    fn back_and_elastic_arguments_match_the_source_constants() {
        // easeinoutback default overshoot: 1.525 * 1.70158.
        let t = 0.25f32;
        let expected = {
            let b = 1.525;
            let x = t * 2.0;
            (x * x * ((b * 1.70158 + 1.0) * x - b * 1.70158)) / 2.0
        };
        assert!(close(EasingType::EaseInOutBack.ease(t, &[]), expected));

        // Bounce with arg 0.25 is the classic 7.5625/2.75 curve.
        assert!(close(EasingType::EaseOutBounce.ease(0.2, &[0.25]), {
            let x = 0.2f32;
            7.5625 * x * x
        }));
        // A different bounce arg genuinely changes the curve.
        assert!(!close(
            EasingType::EaseOutBounce.ease(0.8, &[0.25]),
            EasingType::EaseOutBounce.ease(0.8, &[0.5])
        ));
    }

    #[test]
    fn hermite_is_the_catmullrom_polynomial() {
        // With p0/p1/p2/p3 = 0, 1, 2, 3 the curve is exactly p1 + t.
        for t in [0.0f32, 0.25, 0.5, 0.75, 1.0] {
            assert!(close(hermite(t, 0.0, 1.0, 2.0, 3.0), 1.0 + t), "at {t}");
        }
        // Endpoints interpolate p1 and p2.
        assert!(close(hermite(0.0, 5.0, 1.0, 2.0, 9.0), 1.0));
        assert!(close(hermite(1.0, 5.0, 1.0, 2.0, 9.0), 2.0));
        // CatmullRom with four args evaluates the neighbour-aware Hermite.
        let via_ease = EasingType::CatmullRom.ease(0.3, &[0.0, 1.0, 2.0, 3.0]);
        assert!(close(via_ease, hermite(0.3, 0.0, 1.0, 2.0, 3.0)));
        assert!(close(via_ease, 1.3));
    }
}
