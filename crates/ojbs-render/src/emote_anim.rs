//! Emote playback: Lunar-compatible keyframe sampling and per-bone poses.
//!
//! [`crate::bobj`] parses `.bobj` animation tracks and samples Bezier
//! keyframes as straight lines. Lunar's sampler (`enmoiqtgipotuw.gkysgpmtmbljxb`
//! dispatching to `enmoiqtgipotuw$qliqozkbntnbjc$3.interpolate`) evaluates the
//! cubic with `1.0E-5` as its convergence epsilon and `5.0E-4` as its
//! tolerance; this module reproduces that solve.
//!
//! A BOBJ keyframe stores four Bezier handles as `h1 h2 h3 h4`. Checked against
//! the 3,267 Bezier keyframes of `actions-1.bobj`, the layout is
//! `left_x left_y right_x right_y` (`h1 <= time <= h3` holds for every one of
//! them). A segment between two keyframes is therefore the cubic
//!
//! - `x(t) = bezier(time0, from.right_x, to.left_x, time1)`
//! - `y(t) = bezier(value0, from.right_y, to.left_y, value1)`
//!
//! Sampling solves `x(t) = time` for `t` (Newton steps inside a bisection
//! bracket, at most [`BEZIER_MAX_ITERATIONS`]) and evaluates `y(t)`. `LINEAR`
//! lerps and `CONSTANT` holds the earlier value, exactly like
//! [`crate::bobj::sample_actor`].
//!
//! Everything tolerates hostile input: keyframes are ordered defensively,
//! non-finite records are skipped, duplicate times resolve to the last record
//! and no path panics. Poses are bounded by [`MAX_ACTORS`] and [`MAX_POSES`].

use std::collections::BTreeMap;

use crate::bobj::{BobjActor, BobjAnimation, BobjKeyframe, BobjModel, Interpolation};

/// Maximum actors sampled into one pose (the parser's per-animation cap).
pub const MAX_ACTORS: usize = 1024;
/// Maximum entries in one pose map.
pub const MAX_POSES: usize = 4096;
/// Convergence threshold on the curve's x coordinate (Lunar's `1.0E-5`).
pub const BEZIER_EPSILON: f32 = 1.0e-5;
/// Bracket width at which a solve stops early (Lunar's `5.0E-4`).
pub const BEZIER_TOLERANCE: f32 = 5.0e-4;
/// Iteration cap for one Bezier solve.
pub const BEZIER_MAX_ITERATIONS: u32 = 20;

/// Why an emote animation could not be posed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EmoteAnimError {
    /// No animation with this name exists in the model.
    AnimationNotFound(String),
    /// A bound was exceeded; `what` names the capped thing.
    Limit {
        what: &'static str,
        count: usize,
        max: usize,
    },
}

impl std::fmt::Display for EmoteAnimError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::AnimationNotFound(name) => write!(f, "animation {name:?} not found"),
            Self::Limit { what, count, max } => {
                write!(f, "too many {what}: {count} (limit {max})")
            }
        }
    }
}

impl std::error::Error for EmoteAnimError {}

/// One playing emote: which animation, which actors, how long, looping or not.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct EmoteClip {
    /// Animation (`an`) name inside the action model.
    pub animation: String,
    /// Actor (bone) names the clip drives, in file order.
    pub actors: Vec<String>,
    /// Clip length, in the same units as the times passed to [`clip_time`].
    pub duration: f32,
    /// Whether playback wraps at `duration` instead of stopping at the end.
    pub looping: bool,
}

/// Map a raw playback time onto a clip's `[0, duration]` window.
///
/// Looping wraps at `duration` (negative times included), non-looping clamps.
/// A NaN time, a NaN duration or a duration that is not positive returns
/// `0.0` instead of panicking.
pub fn clip_time(time: f32, duration: f32, looping: bool) -> f32 {
    if time.is_nan() || duration.is_nan() || duration <= 0.0 {
        return 0.0;
    }
    if looping && duration.is_finite() {
        let wrapped = time % duration;
        if wrapped.is_nan() {
            0.0
        } else if wrapped < 0.0 {
            wrapped + duration
        } else {
            wrapped
        }
    } else {
        time.clamp(0.0, duration)
    }
}

#[inline]
fn cubic(p0: f32, p1: f32, p2: f32, p3: f32, t: f32) -> f32 {
    let u = 1.0 - t;
    u * u * u * p0 + 3.0 * u * u * t * p1 + 3.0 * u * t * t * p2 + t * t * t * p3
}

#[inline]
fn cubic_derivative(p0: f32, p1: f32, p2: f32, p3: f32, t: f32) -> f32 {
    let u = 1.0 - t;
    3.0 * u * u * (p1 - p0) + 6.0 * u * t * (p2 - p1) + 3.0 * t * t * (p3 - p2)
}

/// Solve `x(t) = target` on the cubic with x coordinates `x0..=x3`.
///
/// Newton steps with a bisection bracket, at most [`BEZIER_MAX_ITERATIONS`]
/// iterations, stopping at [`BEZIER_EPSILON`] on x or when the bracket is
/// narrower than [`BEZIER_TOLERANCE`]. The segment is normalised first so the
/// thresholds do not depend on the tick scale of the file. Returns a `t` in
/// `[0, 1]`; non-finite input returns `0.0`.
pub fn solve_bezier_t(target: f32, x0: f32, x1: f32, x2: f32, x3: f32) -> f32 {
    if !target.is_finite() || !x0.is_finite() || !x1.is_finite() || !x2.is_finite() || !x3.is_finite()
    {
        return 0.0;
    }
    let span = x3 - x0;
    if !(span.abs() > f32::MIN_POSITIVE) || !span.is_finite() {
        return if target >= x0 { 1.0 } else { 0.0 };
    }
    // Normalise to X(0) = 0, X(1) = 1 so the thresholds are scale-free.
    let left = (x1 - x0) / span;
    let right = (x2 - x0) / span;
    let goal = ((target - x0) / span).clamp(0.0, 1.0);
    let mut low = 0.0f32;
    let mut high = 1.0f32;
    let mut t = goal;
    for _ in 0..BEZIER_MAX_ITERATIONS {
        let error = cubic(0.0, left, right, 1.0, t) - goal;
        if error.abs() <= BEZIER_EPSILON || high - low <= BEZIER_TOLERANCE {
            return t;
        }
        // Keep the root bracketed before moving.
        if error > 0.0 {
            high = t;
        } else {
            low = t;
        }
        let derivative = cubic_derivative(0.0, left, right, 1.0, t);
        let newton = t - error / derivative;
        t = if newton.is_finite() && newton > low && newton < high {
            newton
        } else {
            0.5 * (low + high)
        };
    }
    t
}

/// Sample one Bezier keyframe segment at `time`.
///
/// `outgoing` is the `(x, y)` of the earlier keyframe's right handle and
/// `incoming` the `(x, y)` of the later keyframe's left handle, so the control
/// polygon is `x = (time0, outgoing.0, incoming.0, time1)` and
/// `y = (value0, outgoing.1, incoming.1, value1)`.
///
/// Collapsed segments (`time1 <= time0`) return `value1` (the last keyframe
/// wins). Non-finite numbers fall back to a straight line instead of
/// producing NaN.
pub fn bezier_segment(
    time: f32,
    time0: f32,
    time1: f32,
    value0: f32,
    value1: f32,
    outgoing: [f32; 2],
    incoming: [f32; 2],
) -> f32 {
    let usable = time.is_finite()
        && time0.is_finite()
        && time1.is_finite()
        && value0.is_finite()
        && value1.is_finite()
        && outgoing.iter().all(|handle| handle.is_finite())
        && incoming.iter().all(|handle| handle.is_finite());
    if !usable {
        return lerp_segment(time, time0, time1, value0, value1);
    }
    if time1 <= time0 {
        return value1;
    }
    let t = solve_bezier_t(time, time0, outgoing[0], incoming[0], time1);
    cubic(value0, outgoing[1], incoming[1], value1, t)
}

fn lerp_segment(time: f32, time0: f32, time1: f32, value0: f32, value1: f32) -> f32 {
    // A hostile value never reaches the output: keep whichever end is finite.
    let (value0, value1) = match (value0.is_finite(), value1.is_finite()) {
        (true, true) => (value0, value1),
        (true, false) => return value0,
        (false, true) => return value1,
        (false, false) => return 0.0,
    };
    let span = time1 - time0;
    if !(span > 0.0) {
        return value1;
    }
    let t = ((time - time0) / span).clamp(0.0, 1.0);
    if t.is_nan() {
        return value0;
    }
    value0 + (value1 - value0) * t
}

/// Nearest usable keyframes around `time`: the last one at or before it and
/// the earliest one after it.
///
/// Non-finite records are ignored, unsorted lists work, and on duplicate times
/// the last record in file order wins.
fn surrounding_keyframes(
    actor: &BobjActor,
    time: f32,
) -> (Option<&BobjKeyframe>, Option<&BobjKeyframe>) {
    let mut previous: Option<&BobjKeyframe> = None;
    let mut next: Option<&BobjKeyframe> = None;
    for keyframe in &actor.keyframes {
        if !keyframe.time.is_finite() || !keyframe.value.is_finite() {
            continue;
        }
        if keyframe.time <= time {
            previous = Some(keyframe);
        } else if next.map_or(true, |candidate| keyframe.time <= candidate.time) {
            next = Some(keyframe);
        }
    }
    (previous, next)
}

/// Sample one actor at `time` with exact Bezier evaluation.
///
/// Same semantics as [`crate::bobj::sample_actor`] on a sorted, finite track
/// (clamp to the ends, `CONSTANT` holds, `LINEAR` lerps), but Bezier segments
/// are solved properly and unsorted or duplicated keyframes are ordered
/// defensively (duplicate times: last wins). Non-finite keyframes are skipped,
/// a non-finite query time samples as `0.0`, and an empty actor is `0.0`.
pub fn sample_track(actor: &BobjActor, time: f32) -> f32 {
    match surrounding_keyframes(actor, time) {
        (Some(previous), Some(next)) => match previous.interpolation {
            Interpolation::Constant => previous.value,
            Interpolation::Linear => {
                lerp_segment(time, previous.time, next.time, previous.value, next.value)
            }
            Interpolation::Bezier => bezier_segment(
                time,
                previous.time,
                next.time,
                previous.value,
                next.value,
                [previous.handles[2], previous.handles[3]],
                [next.handles[0], next.handles[1]],
            ),
        },
        (Some(previous), None) => previous.value,
        (None, Some(next)) => next.value,
        (None, None) => 0.0,
    }
}

/// Longest keyframe time across every actor of `animation` (Lunar's
/// `getDuration()`), in the file's own units.
///
/// `0.0` when there are no keyframes; non-finite times are ignored.
pub fn animation_duration(animation: &BobjAnimation) -> f32 {
    let mut duration = 0.0f32;
    for actor in &animation.actors {
        for keyframe in &actor.keyframes {
            if keyframe.time.is_finite() {
                duration = duration.max(keyframe.time);
            }
        }
    }
    duration
}

/// Sample every actor of the first animation named `anim_name` at `time`.
///
/// Returns a bone name → sampled value map sorted by name; duplicate actor
/// names resolve to the last actor, like duplicate keyframe times. Bounded: an
/// animation with more than [`MAX_ACTORS`] actors, or a pose that would exceed
/// [`MAX_POSES`] entries, is a typed error.
pub fn pose_at(
    model: &BobjModel,
    anim_name: &str,
    time: f32,
) -> Result<BTreeMap<String, f32>, EmoteAnimError> {
    let animation = model
        .animations
        .iter()
        .find(|animation| animation.name == anim_name)
        .ok_or_else(|| EmoteAnimError::AnimationNotFound(anim_name.to_string()))?;
    if animation.actors.len() > MAX_ACTORS {
        return Err(EmoteAnimError::Limit {
            what: "actors",
            count: animation.actors.len(),
            max: MAX_ACTORS,
        });
    }
    let mut pose = BTreeMap::new();
    for actor in &animation.actors {
        if pose.len() >= MAX_POSES {
            return Err(EmoteAnimError::Limit {
                what: "poses",
                count: pose.len() + 1,
                max: MAX_POSES,
            });
        }
        pose.insert(actor.name.clone(), sample_track(actor, time));
    }
    Ok(pose)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bobj::{
        load_bobj, sample_actor, BobjAnimation, BobjGroup, BobjKeyframe, BobjModel, Interpolation,
    };
    use std::path::Path;

    fn keyframe(
        time: f32,
        value: f32,
        interpolation: Interpolation,
        handles: [f32; 4],
    ) -> BobjKeyframe {
        BobjKeyframe {
            time,
            value,
            interpolation,
            handles,
            group: BobjGroup::default(),
        }
    }

    fn linear(time: f32, value: f32) -> BobjKeyframe {
        keyframe(time, value, Interpolation::Linear, [0.0; 4])
    }

    fn actor(name: &str, keyframes: Vec<BobjKeyframe>) -> BobjActor {
        BobjActor {
            name: name.to_string(),
            keyframes,
        }
    }

    #[test]
    fn solves_known_bezier_values() {
        // x control points 0, 1/3, 2/3, 1 make x(t) = t, so y can be checked
        // against t directly.
        let third = 1.0 / 3.0;
        let two_thirds = 2.0 / 3.0;
        let t = solve_bezier_t(0.5, 0.0, third, two_thirds, 1.0);
        assert!((t - 0.5).abs() < 1e-4, "t = {t}");

        // y control points 0, 0, 0, 1: y(t) = t^3 = 0.125 at t = 0.5.
        let value = bezier_segment(0.5, 0.0, 1.0, 0.0, 1.0, [third, 0.0], [two_thirds, 0.0]);
        assert!((value - 0.125).abs() < 1e-4, "value = {value}");

        // y control points 0, 1, 1, 1: y(t) = 1 - (1 - t)^3 = 0.875 at t = 0.5.
        let value = bezier_segment(0.5, 0.0, 1.0, 0.0, 1.0, [third, 1.0], [two_thirds, 1.0]);
        assert!((value - 0.875).abs() < 1e-4, "value = {value}");

        // A symmetric ease is exactly 0.5 at its midpoint.
        let value = bezier_segment(0.5, 0.0, 1.0, 0.0, 1.0, [0.42, 0.0], [0.58, 1.0]);
        assert!((value - 0.5).abs() < 1e-4, "value = {value}");
    }

    #[test]
    fn degenerate_bezier_is_bounded() {
        // Collapsed segment: the last keyframe wins.
        assert_eq!(bezier_segment(5.0, 5.0, 5.0, 1.0, 2.0, [0.0; 2], [0.0; 2]), 2.0);
        // Handles outside the segment never panic or hang.
        let value = bezier_segment(5.0, 0.0, 10.0, 1.0, 2.0, [20.0, -5.0], [-20.0, 15.0]);
        assert!(value.is_finite(), "value = {value}");
        // A NaN time or NaN handle falls back to the straight line.
        assert_eq!(
            bezier_segment(f32::NAN, 0.0, 10.0, 1.0, 2.0, [1.0, 2.0], [3.0, 4.0]),
            1.0
        );
        let value = bezier_segment(5.0, 0.0, 10.0, 0.0, 10.0, [f32::NAN, 0.0], [0.0, 0.0]);
        assert!((value - 5.0).abs() < 1e-6, "value = {value}");
        // Targets outside the x range clamp to the segment ends.
        assert_eq!(solve_bezier_t(-1.0, 0.0, 0.2, 0.8, 1.0), 0.0);
        assert_eq!(solve_bezier_t(2.0, 0.0, 0.2, 0.8, 1.0), 1.0);
    }

    #[test]
    fn samples_tracks_like_the_parser() {
        let track = actor(
            "body",
            vec![linear(0.0, 0.0), linear(10.0, 1.0), linear(20.0, 0.0)],
        );
        assert_eq!(sample_track(&track, -5.0), 0.0);
        assert!((sample_track(&track, 5.0) - 0.5).abs() < 1e-6);
        assert_eq!(sample_track(&track, 25.0), 0.0);
        for time in [-1.0, 0.0, 2.5, 5.0, 10.0, 17.0, 20.0, 21.0] {
            assert_eq!(
                sample_track(&track, time),
                sample_actor(&track, time),
                "at {time}"
            );
        }

        // CONSTANT holds the earlier value until the next keyframe.
        let hold = actor(
            "head",
            vec![
                keyframe(0.0, 3.0, Interpolation::Constant, [0.0; 4]),
                linear(10.0, 9.0),
            ],
        );
        assert_eq!(sample_track(&hold, 5.0), 3.0);
        assert_eq!(sample_track(&hold, 10.0), 9.0);
    }

    #[test]
    fn samples_bezier_tracks() {
        let third = 1.0 / 3.0;
        let two_thirds = 2.0 / 3.0;
        // Right handle of the first key, left handle of the second: x is the
        // straight line t, y is t^3.
        let track = actor(
            "arm",
            vec![
                keyframe(
                    0.0,
                    0.0,
                    Interpolation::Bezier,
                    [0.0, 0.0, third, 0.0],
                ),
                keyframe(
                    1.0,
                    1.0,
                    Interpolation::Bezier,
                    [two_thirds, 0.0, 1.0, 0.0],
                ),
            ],
        );
        let value = sample_track(&track, 0.5);
        assert!((value - 0.125).abs() < 1e-4, "value = {value}");
        assert_eq!(sample_track(&track, 1.0), 1.0);
    }

    #[test]
    fn orders_hostile_keyframes() {
        // Unsorted: at 7.5 the scan picks 5 as previous and 10 as next.
        let unsorted = actor(
            "a",
            vec![linear(10.0, 2.0), linear(0.0, 0.0), linear(5.0, 1.0)],
        );
        assert!((sample_track(&unsorted, 7.5) - 1.5).abs() < 1e-6);

        // Duplicate times: the last record wins.
        let duplicated = actor(
            "a",
            vec![
                linear(0.0, 0.0),
                linear(5.0, 1.0),
                linear(5.0, 3.0),
                linear(10.0, 4.0),
            ],
        );
        assert_eq!(sample_track(&duplicated, 5.0), 3.0);
        assert!((sample_track(&duplicated, 7.5) - 3.5).abs() < 1e-6);

        // NaN times are skipped, not compared.
        let nan = actor(
            "a",
            vec![linear(0.0, 0.0), linear(f32::NAN, 9.0), linear(10.0, 1.0)],
        );
        assert!((sample_track(&nan, 5.0) - 0.5).abs() < 1e-6);

        // A NaN query time samples as zero; an empty actor too.
        assert_eq!(sample_track(&nan, f32::NAN), 0.0);
        assert_eq!(sample_track(&BobjActor::default(), 3.0), 0.0);
    }

    #[test]
    fn wraps_and_clamps_clip_time() {
        assert!((clip_time(12.0, 10.0, true) - 2.0).abs() < 1e-6);
        assert!((clip_time(-1.0, 10.0, true) - 9.0).abs() < 1e-6);
        assert_eq!(clip_time(10.0, 10.0, true), 0.0);
        assert_eq!(clip_time(12.0, 10.0, false), 10.0);
        assert_eq!(clip_time(-3.0, 10.0, false), 0.0);
        // Hostile durations collapse to zero instead of panicking.
        assert_eq!(clip_time(5.0, 0.0, true), 0.0);
        assert_eq!(clip_time(5.0, -10.0, false), 0.0);
        assert_eq!(clip_time(5.0, f32::NAN, true), 0.0);
        assert_eq!(clip_time(f32::NAN, 10.0, false), 0.0);
        assert_eq!(clip_time(f32::INFINITY, 10.0, true), 0.0);
    }

    #[test]
    fn poses_animations() {
        let model = BobjModel {
            meshes: Vec::new(),
            animations: vec![BobjAnimation {
                name: "wave".into(),
                actors: vec![
                    actor("body", vec![linear(0.0, 0.0), linear(10.0, 2.0)]),
                    actor("arm", vec![linear(0.0, 1.0)]),
                ],
            }],
        };
        let pose = pose_at(&model, "wave", 5.0).unwrap();
        assert_eq!(
            pose.keys().map(String::as_str).collect::<Vec<_>>(),
            ["arm", "body"]
        );
        assert!((pose["body"] - 1.0).abs() < 1e-6);
        assert_eq!(pose["arm"], 1.0);

        assert_eq!(
            pose_at(&model, "missing", 0.0),
            Err(EmoteAnimError::AnimationNotFound("missing".into()))
        );

        // Duplicate actor names resolve to the last actor.
        let duplicates = BobjModel {
            meshes: Vec::new(),
            animations: vec![BobjAnimation {
                name: "dup".into(),
                actors: vec![
                    actor("arm", vec![linear(0.0, 1.0)]),
                    actor("arm", vec![linear(0.0, 2.0)]),
                ],
            }],
        };
        assert_eq!(pose_at(&duplicates, "dup", 0.0).unwrap()["arm"], 2.0);

        // An animation without actors poses empty.
        let empty = BobjModel {
            meshes: Vec::new(),
            animations: vec![BobjAnimation {
                name: "idle".into(),
                actors: Vec::new(),
            }],
        };
        assert!(pose_at(&empty, "idle", 1.0).unwrap().is_empty());

        // Bounded: one actor over the cap is a typed error, not a hang.
        let oversized = BobjModel {
            meshes: Vec::new(),
            animations: vec![BobjAnimation {
                name: "big".into(),
                actors: (0..=MAX_ACTORS)
                    .map(|index| actor(&format!("bone{index}"), vec![linear(0.0, 0.0)]))
                    .collect(),
            }],
        };
        assert!(matches!(
            pose_at(&oversized, "big", 0.0),
            Err(EmoteAnimError::Limit {
                what: "actors",
                ..
            })
        ));
    }

    #[test]
    fn measures_animation_duration() {
        let animation = BobjAnimation {
            name: "a".into(),
            actors: vec![
                actor("x", vec![linear(0.0, 0.0), linear(20.0, 1.0)]),
                actor("y", vec![linear(35.0, 0.0)]),
            ],
        };
        assert_eq!(animation_duration(&animation), 35.0);
        assert_eq!(animation_duration(&BobjAnimation::default()), 0.0);
    }

    fn next_unit(state: &mut u32) -> f32 {
        // xorshift32: deterministic pseudo-random, no dependency.
        let mut x = *state;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        *state = x;
        (x >> 8) as f32 / (1u32 << 24) as f32
    }

    #[test]
    fn local_lunar_actions_sample_when_present() {
        let Some(home) = std::env::var_os("USERPROFILE") else {
            return;
        };
        let path = Path::new(&home)
            .join(".lunarclient")
            .join("textures")
            .join("assets")
            .join("lunar")
            .join("emotes")
            .join("models")
            .join("actions-1.bobj");
        if !path.exists() {
            return;
        }
        let model = load_bobj(&path).unwrap();
        assert!(!model.animations.is_empty(), "actions-1.bobj has no animations");

        let mut state = 0x2545_f491u32;
        let mut animations = 0usize;
        let mut samples = 0usize;
        let mut beziers = 0usize;
        for animation in &model.animations {
            let duration = animation_duration(animation);
            beziers += animation
                .actors
                .iter()
                .flat_map(|actor| &actor.keyframes)
                .filter(|keyframe| keyframe.interpolation == Interpolation::Bezier)
                .count();
            for _ in 0..10 {
                // Somewhere in [-25%, 125%] of the duration, on purpose.
                let time = (next_unit(&mut state) * 1.5 - 0.25) * duration;
                for actor in &animation.actors {
                    let value = sample_track(actor, time);
                    assert!(
                        value.is_finite(),
                        "{} {} at {time}: {value}",
                        animation.name,
                        actor.name
                    );
                    samples += 1;
                }
            }
            let pose = pose_at(&model, &animation.name, next_unit(&mut state) * duration);
            assert!(pose.is_ok(), "{} failed to pose", animation.name);
            animations += 1;
        }
        assert_eq!(animations, model.animations.len());
        eprintln!(
            "emote scan: animations={animations} samples={samples} beziers_seen={beziers}"
        );
    }
}
