//! Lunar's animation chain timeline, controller clock and loop handlers.
//!
//! `research/51` §3.3-3.7 and `research/62` §3.1-3.2 describe the pieces that
//! sit between `gecko.rs`'s descriptor parsing and a rendered pose:
//!
//! - [`TransitionSpec`] - one state-machine state's `anim`, `transition_ticks`
//!   (default [`DEFAULT_TRANSITION_TICKS`] = 10), `transition_args` and
//!   `transition_easing`.
//! - [`Timeline`] - the packed `WAIT`/`PLAY` segments of one animation chain,
//!   with `segment_for`/`node_for`/`blend` and the keep-the-old-timeline rule
//!   (`local * 2 < old.time` means the old timeline still owns the pose while it
//!   fades out).
//! - [`Controller`] - the per-controller clock: `time`, `speed`, `state`,
//!   `last_update`, `pending_start` and the old/new [`TimelineInstance`] pair,
//!   ticking with `wrap(now, last_update)` and the `-1`/`-2` time sentinels.
//! - [`LoopHandler`] - `play_once` / `hold_on_last_frame` / `loop` / default.
//!
//! All times are seconds unless a field says ticks (20 ticks per second). The
//! module is pure: the caller supplies the frame clock and the selected
//! timeline, so the equations can be tested without a game.

use crate::easing::EasingType;
use crate::gecko::{AnimLoop, StateEntry};
use serde_json::Value;

/// Transition length used when a state does not override it.
pub const DEFAULT_TRANSITION_TICKS: u32 = 10;
/// Ticks per second (the `/ 20.0` in the controller equations).
pub const TICKS_PER_SECOND: f64 = 20.0;
/// `-1`: no timeline yet. `-2`: pinned to the end, reverse playback pending.
pub const TIME_NONE: f32 = -1.0;
pub const TIME_PINNED_END: f32 = -2.0;

/// Map a tick value onto the latest multiple of `period` at or above it
/// (`wrap(a, b) = a > b ? a : a < b - 1 ? b : floor(b) + (a - floor(a))`).
///
/// With whole-tick inputs this is "the next tick boundary", used so a lagging
/// frame does not replay ticks it already consumed.
pub fn wrap(a: f64, period: f64) -> f64 {
    if !a.is_finite() || !period.is_finite() {
        return 0.0;
    }
    if a > period {
        a
    } else if a < period - 1.0 {
        period
    } else {
        period.floor() + (a - a.floor())
    }
}

/// How the end of a chain segment is handled (`tochenlvzbwrpg`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LoopHandler {
    /// `play_once` / `false`: stop at the end.
    PlayOnce,
    /// `hold_on_last_frame`: pin the controller to the segment end.
    HoldOnLastFrame,
    /// `loop` / `true`: rewrap into the segment.
    Loop,
    /// No explicit handler: use the segment's own loop mode.
    #[default]
    Default,
}

impl LoopHandler {
    /// Registry lookup (`fromString`): unknown names are `play_once`.
    pub fn parse(name: &str) -> Self {
        match name.trim().to_ascii_lowercase().as_str() {
            "loop" | "true" => Self::Loop,
            "hold_on_last_frame" => Self::HoldOnLastFrame,
            "play_once" | "false" => Self::PlayOnce,
            _ => Self::PlayOnce,
        }
    }

    /// `fromJson`: a boolean is loop/play-once, a string goes through the
    /// registry, anything else is `play_once`.
    pub fn from_json(value: &Value) -> Self {
        match value {
            Value::Bool(true) => Self::Loop,
            Value::Bool(false) => Self::PlayOnce,
            Value::String(name) => Self::parse(name),
            _ => Self::PlayOnce,
        }
    }

    /// Apply the handler to `time` inside `segment`. Returns whether the
    /// controller keeps playing (`shouldKeepPlaying`).
    pub fn handle(self, segment: &TimelineSegment, time: &mut f32) -> bool {
        match self {
            Self::PlayOnce => false,
            Self::HoldOnLastFrame => {
                *time = segment.end;
                true
            }
            Self::Loop => {
                *time = segment.start + (*time - segment.end);
                true
            }
            Self::Default => match segment.loop_mode {
                AnimLoop::Loop => {
                    *time = segment.start + (*time - segment.end);
                    true
                }
                AnimLoop::Once | AnimLoop::HoldOnLastFrame => {
                    if segment.loop_mode == AnimLoop::HoldOnLastFrame {
                        *time = segment.end;
                    }
                    false
                }
            },
        }
    }
}

/// One state-machine state's transition settings (`GuiHandler` fields).
#[derive(Debug, Clone, PartialEq)]
pub struct TransitionSpec {
    pub anim: String,
    /// Fixed tick count, or a Molang expression resolved at run time.
    pub transition_ticks: TransitionTicks,
    pub transition_args: Vec<f32>,
    pub transition_easing: EasingType,
}

/// Where a transition length comes from: the JSON number or a Molang source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TransitionTicks {
    Fixed(u32),
    Molang(String),
}

impl TransitionSpec {
    /// A transition for `anim` with every default: 10 ticks, linear, no args.
    pub fn new(anim: impl Into<String>) -> Self {
        Self {
            anim: anim.into(),
            transition_ticks: TransitionTicks::Fixed(DEFAULT_TRANSITION_TICKS),
            transition_args: Vec::new(),
            transition_easing: EasingType::Linear,
        }
    }

    /// Read one `StateEntry` (`GuiImpl`) with the controller's default length.
    pub fn from_state_entry(entry: &StateEntry, default_ticks: u32) -> Self {
        let ticks = match &entry.transition_ticks {
            Some(source) => TransitionTicks::Molang(source.clone()),
            None => TransitionTicks::Fixed(if default_ticks == 0 {
                DEFAULT_TRANSITION_TICKS
            } else {
                default_ticks
            }),
        };
        Self {
            anim: entry.anim.clone(),
            transition_ticks: ticks,
            transition_args: entry
                .transition_args
                .iter()
                .map(|value| value.as_f64().unwrap_or(0.0) as f32)
                .collect(),
            transition_easing: EasingType::parse(&entry.transition_easing),
        }
    }

    /// Resolve the tick count, evaluating a Molang source through `eval`.
    /// Negative or non-finite results clamp to zero.
    pub fn ticks(&self, eval: impl Fn(&str) -> f32) -> u32 {
        match &self.transition_ticks {
            TransitionTicks::Fixed(ticks) => *ticks,
            TransitionTicks::Molang(source) => {
                let value = eval(source);
                if value.is_finite() {
                    value.round().max(0.0) as u32
                } else {
                    0
                }
            }
        }
    }

    /// Transition length in seconds.
    pub fn duration(&self, eval: impl Fn(&str) -> f32) -> f32 {
        self.ticks(eval) as f32 / TICKS_PER_SECOND as f32
    }
}

/// Map a GeckoLib keyframe easing name to the shared easing enum.
///
/// `AnimationKeyframeParser` does `EasingType.valueOf(capitalize(text))`; the
/// registry is case-insensitive and `linear` is the fallback, which is exactly
/// [`EasingType::parse`].
pub fn keyframe_easing(name: &str) -> EasingType {
    EasingType::parse(name)
}

/// One packed timeline segment: a wait or a play.
#[derive(Debug, Clone, PartialEq)]
pub struct TimelineSegment {
    pub start: f32,
    pub end: f32,
    /// `true` for a transition wait, `false` for a playing animation.
    pub is_wait: bool,
    /// The animation this segment shows (a wait shows the one it precedes,
    /// or the last one after the chain).
    pub anim: Option<String>,
    pub loop_mode: AnimLoop,
    /// Length of the animation in this segment (`0` for waits).
    pub length: f32,
}

impl TimelineSegment {
    pub fn duration(&self) -> f32 {
        (self.end - self.start).max(0.0)
    }
}

/// A sampled point of a timeline.
#[derive(Debug, Clone, PartialEq)]
pub struct TimelineInstance {
    pub anim: String,
    pub easing: EasingType,
    pub loop_mode: AnimLoop,
    /// Local time inside `anim`, in seconds, clamped to its length.
    pub time: f32,
}

impl TimelineInstance {
    /// Clamp the time into `[0, length]` (`qwcrjzefkhhpet`).
    pub fn shifted(&self, time: f32, length: f32, easing: EasingType) -> Self {
        Self {
            anim: self.anim.clone(),
            easing,
            loop_mode: self.loop_mode,
            time: time.clamp(0.0, length.max(0.0)),
        }
    }
}

/// The packed chain timeline (`meqhypzzfiehej`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Timeline {
    pub segments: Vec<TimelineSegment>,
}

impl Timeline {
    /// Build from `(anim, loop_mode, length_seconds)` entries: a wait of
    /// `transition_ticks / 20` before every entry, a play for the entry, and a
    /// trailing wait after the last.
    pub fn build(entries: &[(String, AnimLoop, f32)], transition_ticks: u32) -> Self {
        let wait = transition_ticks as f32 / TICKS_PER_SECOND as f32;
        let mut segments: Vec<TimelineSegment> = Vec::new();
        let mut cursor = 0.0f32;
        for (name, loop_mode, length) in entries {
            if wait > 0.0 {
                segments.push(TimelineSegment {
                    start: cursor,
                    end: cursor + wait,
                    is_wait: true,
                    anim: Some(name.clone()),
                    loop_mode: *loop_mode,
                    length: 0.0,
                });
                cursor += wait;
            }
            let length = length.max(0.0);
            segments.push(TimelineSegment {
                start: cursor,
                end: cursor + length,
                is_wait: false,
                anim: Some(name.clone()),
                loop_mode: *loop_mode,
                length,
            });
            cursor += length;
        }
        if wait > 0.0 {
            if let Some(last) = segments
                .iter()
                .rev()
                .find(|segment| !segment.is_wait)
                .cloned()
            {
                segments.push(TimelineSegment {
                    start: cursor,
                    end: cursor + wait,
                    is_wait: true,
                    anim: last.anim,
                    loop_mode: last.loop_mode,
                    length: last.length,
                });
            }
        }
        Self { segments }
    }

    /// Last segment end, except that a trailing wait reports its start
    /// (`totalLength()`).
    pub fn total_length(&self) -> f32 {
        match self.segments.last() {
            Some(last) if last.is_wait => last.start,
            Some(last) => last.end,
            None => 0.0,
        }
    }

    /// Last segment end (`maxLength()`).
    pub fn max_length(&self) -> f32 {
        self.segments.last().map_or(0.0, |last| last.end)
    }

    /// First segment whose end is past `time`, else the last (`segmentFor`).
    pub fn segment_for(&self, time: f32) -> Option<&TimelineSegment> {
        self.segments
            .iter()
            .find(|segment| time < segment.end)
            .or_else(|| self.segments.last())
    }

    /// Index of [`Self::segment_for`].
    pub fn segment_index_for(&self, time: f32) -> Option<usize> {
        self.segments
            .iter()
            .position(|segment| time < segment.end)
            .or_else(|| self.segments.len().checked_sub(1))
    }

    /// The playing segment at `time`, skipping waits to the neighbouring play
    /// segment (`nodeFor`).
    pub fn node_for(&self, time: f32) -> Option<&TimelineSegment> {
        let index = self.segment_index_for(time)?;
        let segment = &self.segments[index];
        if !segment.is_wait {
            return Some(segment);
        }
        let last = index + 1 >= self.segments.len();
        if last {
            self.segments[..index].iter().rev().find(|s| !s.is_wait)
        } else {
            self.segments[index + 1..].iter().find(|s| !s.is_wait)
        }
    }

    /// Local time inside the playing segment at `time`.
    pub fn time_within_segment(&self, time: f32) -> f32 {
        match self.node_for(time) {
            Some(node) => (time - node.start).clamp(0.0, node.length.max(0.0)),
            None => 0.0,
        }
    }

    /// True when `time` is at or past the end (`isAtEnd`).
    pub fn is_at_end(&self, time: f32) -> bool {
        time >= self.total_length()
    }

    /// The animation of the first playing segment (empty when there is none).
    pub fn primary_anim(&self) -> &str {
        self.segments
            .iter()
            .find(|segment| !segment.is_wait)
            .and_then(|segment| segment.anim.as_deref())
            .unwrap_or("")
    }

    /// Resolve `time` to an instance without an old timeline to reuse.
    pub fn instance_at(&self, time: f32, easing: EasingType) -> TimelineInstance {
        let index = self.segment_index_for(time).unwrap_or(0);
        let Some(segment) = self.segments.get(index) else {
            return TimelineInstance {
                anim: String::new(),
                easing,
                loop_mode: AnimLoop::Once,
                time: 0.0,
            };
        };
        let mut node = segment;
        let mut local = time - segment.start;
        if segment.is_wait {
            let last = index + 1 >= self.segments.len();
            if last {
                node = &self.segments[index - 1];
                local = node.length;
            } else {
                node = &self.segments[index + 1];
                local = 0.0;
            }
        }
        TimelineInstance {
            anim: node.anim.clone().unwrap_or_default(),
            easing,
            loop_mode: node.loop_mode,
            time: local.clamp(0.0, node.length.max(0.0)),
        }
    }

    /// Blend rule (`idziizwmyhpbet`): reuse the old timeline while it still owns
    /// the pose (`old.anim == node.anim && !(local * 2 < old.time)`), else start a
    /// fresh instance at `local`.
    pub fn blend(
        &self,
        time: f32,
        old: Option<&TimelineInstance>,
        easing: EasingType,
    ) -> TimelineInstance {
        let fresh = self.instance_at(time, easing);
        match old {
            Some(old) if old.anim == fresh.anim && !(fresh.time * 2.0 < old.time) => {
                old.shifted(fresh.time, self.segment_length(&fresh.anim), easing)
            }
            _ => fresh,
        }
    }

    fn segment_length(&self, anim: &str) -> f32 {
        self.segments
            .iter()
            .find(|segment| !segment.is_wait && segment.anim.as_deref() == Some(anim))
            .map_or(0.0, |segment| segment.length)
    }
}

/// Controller play state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ControllerState {
    #[default]
    Play,
    Pause,
    /// The state machine chose nothing (`STOP`).
    Stop,
}

/// Per-frame clock inputs (`ctx.tickDelta()`, `partialTick()`, `tickTime()`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TickContext {
    pub ticks: f64,
    pub partial: f64,
    pub tick_delta: f64,
    pub tick_time: f64,
    pub frozen: bool,
    pub force_state_machine: bool,
}

impl Default for TickContext {
    fn default() -> Self {
        Self {
            ticks: 0.0,
            partial: 0.0,
            tick_delta: 1.0,
            tick_time: 0.0,
            frozen: false,
            force_state_machine: false,
        }
    }
}

/// What one [`Controller::tick`] did.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TickResult {
    /// Time delta in seconds applied this tick (may be negative).
    pub delta: f32,
    pub advanced: bool,
    /// The `now` the controller used.
    pub now: f64,
    /// A new timeline replaced the old one.
    pub restarted: bool,
}

/// One animation controller's clock (`xgrtzahdmqxsjl.mbamsdobgalruh`).
#[derive(Debug, Clone, PartialEq)]
pub struct Controller {
    pub speed: f32,
    pub time: f32,
    pub state: ControllerState,
    pub last_update: f64,
    /// `-1` when no start is pending.
    pub pending_start: i64,
    pub easing: EasingType,
    pub current: Option<TimelineInstance>,
    pub previous: Option<TimelineInstance>,
    pub timeline: Option<Timeline>,
    /// The animation the current timeline was rebuilt for.
    pub animation_before: String,
}

impl Default for Controller {
    fn default() -> Self {
        Self {
            speed: 1.0,
            time: TIME_NONE,
            state: ControllerState::Play,
            last_update: 0.0,
            pending_start: -1,
            easing: EasingType::Linear,
            current: None,
            previous: None,
            timeline: None,
            animation_before: String::new(),
        }
    }
}

impl Controller {
    pub fn new() -> Self {
        Self::default()
    }

    /// The animation currently posed.
    pub fn current_anim(&self) -> Option<&str> {
        self.current.as_ref().map(|instance| instance.anim.as_str())
    }

    /// Advance the clock and resolve the pose source (`mbamsdobgalruh`).
    ///
    /// `selection` is the state machine's output for this frame: `Some` plays a
    /// timeline, `None` is `STOP`. The equations are the source's, including
    /// the `-1`/`-2` sentinels and the `wrap(now, last_update)` tick catch-up.
    pub fn tick(&mut self, ctx: &TickContext, selection: Option<Timeline>) -> TickResult {
        let was_stopped = self.state == ControllerState::Stop;
        let tick_delta = if ctx.tick_delta.is_finite() {
            ctx.tick_delta
        } else {
            1.0
        };
        let partial = if ctx.partial.is_finite() { ctx.partial } else { 0.0 };
        let now = if tick_delta == 1.0 {
            ctx.ticks - 1.0 + partial
        } else {
            ctx.tick_time
        };
        let now = if now.is_finite() { now } else { 0.0 };
        let advanced = tick_delta != 1.0 || now > self.last_update;
        let delta = if self.state != ControllerState::Pause && advanced {
            (wrap(now, self.last_update) - self.last_update) / TICKS_PER_SECOND * self.speed as f64
        } else {
            0.0
        };
        let delta = if delta.is_finite() { delta as f32 } else { 0.0 };

        self.time = match &self.timeline {
            None => TIME_NONE,
            Some(_) if !self.time.is_finite() || self.time < 0.0 => self.time,
            Some(timeline) => (self.time + delta).clamp(0.0, timeline.total_length()),
        };
        if advanced {
            self.last_update = now;
        } else if ctx.frozen {
            self.last_update = ctx.tick_time;
        }

        let mut restarted = false;
        if self.pending_start == -1 || ctx.force_state_machine {
            self.state = if selection.is_some() {
                ControllerState::Play
            } else {
                ControllerState::Stop
            };
            if let Some(timeline) = selection {
                if self.timeline.as_ref() != Some(&timeline) {
                    self.previous = self.current.take();
                    self.timeline = Some(timeline);
                    restarted = true;
                }
            }
        }

        if self.state != ControllerState::Stop {
            let matches = self
                .timeline
                .as_ref()
                .map(|timeline| timeline.primary_anim() == self.animation_before)
                .unwrap_or(false);
            if self.timeline.is_some() && matches {
                if self.time >= 0.0 || (delta < 0.0) == (self.time == TIME_PINNED_END) {
                    self.advance();
                }
            } else {
                self.rebuild();
            }
        } else if !was_stopped {
            if self.time >= 0.0 {
                self.time = self
                    .timeline
                    .as_ref()
                    .map(Timeline::total_length)
                    .unwrap_or(TIME_NONE);
            }
        } else if self.timeline.is_some()
            && (self.time >= 0.0 || (delta < 0.0) == (self.time == TIME_PINNED_END))
        {
            // Reverse playback from the pinned end: -2 resolves to the end
            // minus the (negative) step before the instance is sampled.
            if self.time == TIME_PINNED_END {
                self.time = self
                    .timeline
                    .as_ref()
                    .map(Timeline::total_length)
                    .unwrap_or(0.0)
                    + delta;
            }
            self.advance();
        }

        TickResult {
            delta,
            advanced,
            now,
            restarted,
        }
    }

    fn rebuild(&mut self) {
        let Some(timeline) = &self.timeline else {
            return;
        };
        let time = if self.time < 0.0 { 0.0 } else { self.time };
        let instance = timeline.instance_at(time, self.easing);
        if let Some(current) = self.current.take() {
            if current.anim != instance.anim {
                self.previous = Some(current);
            } else {
                self.current = Some(current);
            }
        }
        self.animation_before = instance.anim.clone();
        self.current = Some(instance);
    }

    fn advance(&mut self) {
        let Some(timeline) = &self.timeline else {
            return;
        };
        let time = if self.time < 0.0 { 0.0 } else { self.time };
        let instance = timeline.blend(time, self.current.as_ref(), self.easing);
        if self
            .current
            .as_ref()
            .map(|current| current.anim != instance.anim)
            .unwrap_or(false)
        {
            self.previous = self.current.take();
        }
        self.animation_before = instance.anim.clone();
        self.current = Some(instance);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(name: &str, loop_mode: AnimLoop, length: f32) -> (String, AnimLoop, f32) {
        (name.to_string(), loop_mode, length)
    }

    #[test]
    fn wrap_is_the_source_catch_up() {
        assert_eq!(wrap(5.0, 3.0), 5.0);
        assert_eq!(wrap(1.0, 3.0), 3.0);
        assert_eq!(wrap(2.0, 3.0), 3.0);
        assert_eq!(wrap(2.5, 3.0), 3.5);
        assert_eq!(wrap(3.5, 3.0), 3.5);
        assert_eq!(wrap(f64::NAN, 3.0), 0.0);
        assert_eq!(wrap(1.0, f64::INFINITY), 0.0);
    }

    #[test]
    fn transition_spec_defaults_and_state_entry() {
        let spec = TransitionSpec::new("idle");
        assert_eq!(spec.ticks(|_| 0.0), 10);
        assert_eq!(spec.transition_easing, EasingType::Linear);
        assert!(spec.transition_args.is_empty());

        let mut state = StateEntry {
            anim: "run".into(),
            transition_ticks: Some("query.speed * 10".into()),
            transition_args: vec![Value::from(0.5), Value::from("nope"), Value::from(2)],
            transition_easing: "EaseInOutSine".into(),
            ..Default::default()
        };
        let spec = TransitionSpec::from_state_entry(&state, 10);
        assert_eq!(spec.transition_easing, EasingType::EaseInOutSine);
        assert_eq!(spec.transition_args, vec![0.5, 0.0, 2.0]);
        // Molang ticks are resolved by the caller's evaluator.
        assert_eq!(spec.ticks(|src| if src == "query.speed * 10" { 7.6 } else { 0.0 }), 8);
        assert!((spec.duration(|_| 10.0) - 0.5).abs() < 1e-6);
        // Non-finite evaluation clamps to zero.
        assert_eq!(spec.ticks(|_| f32::NAN), 0);

        state.transition_ticks = None;
        assert_eq!(TransitionSpec::from_state_entry(&state, 0).ticks(|_| 0.0), 10);
        assert_eq!(TransitionSpec::from_state_entry(&state, 4).ticks(|_| 0.0), 4);
    }

    #[test]
    fn keyframe_easing_names_map_to_the_enum() {
        assert_eq!(keyframe_easing("EaseInOutSine"), EasingType::EaseInOutSine);
        assert_eq!(keyframe_easing("linear"), EasingType::Linear);
        assert_eq!(keyframe_easing("STEP"), EasingType::Step);
        assert_eq!(keyframe_easing("CatmullRom"), EasingType::CatmullRom);
        assert_eq!(keyframe_easing("EaseOutBounce"), EasingType::EaseOutBounce);
        assert_eq!(keyframe_easing("who knows"), EasingType::Linear);
    }

    #[test]
    fn loop_handlers_rewrap_hold_and_stop() {
        let segment = TimelineSegment {
            start: 2.0,
            end: 6.0,
            is_wait: false,
            anim: Some("a".into()),
            loop_mode: AnimLoop::Loop,
            length: 4.0,
        };
        let mut time = 7.5f32;
        assert!(LoopHandler::Loop.handle(&segment, &mut time));
        assert_eq!(time, 3.5, "start + (time - end)");
        let mut time = 7.5f32;
        assert!(LoopHandler::HoldOnLastFrame.handle(&segment, &mut time));
        assert_eq!(time, 6.0);
        let mut time = 7.5f32;
        assert!(!LoopHandler::PlayOnce.handle(&segment, &mut time));
        assert_eq!(time, 7.5);

        // Default delegates to the segment's own loop mode.
        let mut time = 7.5f32;
        assert!(LoopHandler::Default.handle(&segment, &mut time));
        assert_eq!(time, 3.5);
        let once = TimelineSegment {
            loop_mode: AnimLoop::Once,
            ..segment.clone()
        };
        let mut time = 7.5f32;
        assert!(!LoopHandler::Default.handle(&once, &mut time));
        let hold = TimelineSegment {
            loop_mode: AnimLoop::HoldOnLastFrame,
            ..segment
        };
        let mut time = 7.5f32;
        assert!(!LoopHandler::Default.handle(&hold, &mut time));
        assert_eq!(time, 6.0);

        assert_eq!(LoopHandler::parse("loop"), LoopHandler::Loop);
        assert_eq!(LoopHandler::parse("TRUE"), LoopHandler::Loop);
        assert_eq!(LoopHandler::parse("hold_on_last_frame"), LoopHandler::HoldOnLastFrame);
        assert_eq!(LoopHandler::parse("play_once"), LoopHandler::PlayOnce);
        assert_eq!(LoopHandler::parse("false"), LoopHandler::PlayOnce);
        assert_eq!(LoopHandler::parse("mystery"), LoopHandler::PlayOnce);
        assert_eq!(LoopHandler::from_json(&Value::Bool(true)), LoopHandler::Loop);
        assert_eq!(LoopHandler::from_json(&Value::Bool(false)), LoopHandler::PlayOnce);
        assert_eq!(LoopHandler::from_json(&Value::from("hold_on_last_frame")), LoopHandler::HoldOnLastFrame);
        assert_eq!(LoopHandler::from_json(&Value::from(3)), LoopHandler::PlayOnce);
    }

    fn sample_timeline() -> Timeline {
        Timeline::build(
            &[
                entry("idle", AnimLoop::Loop, 2.0),
                entry("wave", AnimLoop::Once, 4.0),
            ],
            10, // 0.5 s waits
        )
    }

    #[test]
    fn timeline_packs_waits_around_plays() {
        let timeline = sample_timeline();
        // wait 0.5 + idle 2 + wait 0.5 + wave 4 + wait 0.5
        assert_eq!(timeline.segments.len(), 5);
        let ranges: Vec<(f32, f32, bool)> = timeline
            .segments
            .iter()
            .map(|segment| (segment.start, segment.end, segment.is_wait))
            .collect();
        assert_eq!(
            ranges,
            vec![
                (0.0, 0.5, true),
                (0.5, 2.5, false),
                (2.5, 3.0, true),
                (3.0, 7.0, false),
                (7.0, 7.5, true),
            ]
        );
        // A trailing wait reports its start as the total but keeps maxLength.
        assert_eq!(timeline.total_length(), 7.0);
        assert_eq!(timeline.max_length(), 7.5);
        assert_eq!(timeline.primary_anim(), "idle");

        // Zero-length transition: only plays.
        let plain = Timeline::build(&[entry("a", AnimLoop::Loop, 1.0)], 0);
        assert_eq!(plain.segments.len(), 1);
        assert_eq!(plain.total_length(), 1.0);
        assert!(Timeline::build(&[], 10).segments.is_empty());
    }

    #[test]
    fn timeline_lookup_skips_waits() {
        let timeline = sample_timeline();
        assert_eq!(timeline.segment_for(0.2).unwrap().start, 0.0);
        assert_eq!(timeline.segment_for(2.6).unwrap().start, 2.5);
        assert_eq!(timeline.segment_for(100.0).unwrap().start, 7.0, "past the end: last");

        assert_eq!(timeline.node_for(0.2).unwrap().anim.as_deref(), Some("idle"));
        assert_eq!(timeline.node_for(2.6).unwrap().anim.as_deref(), Some("wave"));
        assert_eq!(timeline.node_for(7.2).unwrap().anim.as_deref(), Some("wave"), "trailing wait points back");
        assert!((timeline.time_within_segment(0.8) - 0.3).abs() < 1e-6);
        assert_eq!(timeline.time_within_segment(7.2), 4.0);
        assert!(timeline.is_at_end(7.0));
        assert!(!timeline.is_at_end(6.9));
    }

    #[test]
    fn timeline_blend_reuses_the_old_instance_only_while_it_owns_the_pose() {
        let timeline = sample_timeline();
        let old = TimelineInstance {
            anim: "idle".into(),
            easing: EasingType::Linear,
            loop_mode: AnimLoop::Loop,
            time: 1.0,
        };
        // local 0.6: 1.2 < 1.0 is false -> the old timeline is reused.
        let blended = timeline.blend(1.1, Some(&old), EasingType::Linear);
        assert_eq!(blended.anim, "idle");
        assert!((blended.time - 0.6).abs() < 1e-6);
        // local 0.4: 0.8 < 1.0 -> the new timeline takes over.
        let fresh = timeline.blend(0.9, Some(&old), EasingType::Linear);
        assert_eq!(fresh.anim, "idle");
        assert!((fresh.time - 0.4).abs() < 1e-6);
        // Different animation: always fresh.
        let other = TimelineInstance {
            anim: "wave".into(),
            ..old.clone()
        };
        let switched = timeline.blend(0.9, Some(&other), EasingType::Linear);
        assert_eq!(switched.anim, "idle");
        // No old timeline: plain instance.
        let plain = timeline.blend(0.9, None, EasingType::Linear);
        assert_eq!(plain, timeline.instance_at(0.9, EasingType::Linear));
        // shifted clamps into the animation length.
        assert_eq!(old.shifted(99.0, 2.0, EasingType::Linear).time, 2.0);
        assert_eq!(old.shifted(-3.0, 2.0, EasingType::Linear).time, 0.0);
    }

    fn context(ticks: f64, partial: f64) -> TickContext {
        TickContext {
            ticks,
            partial,
            tick_delta: 1.0,
            tick_time: ticks,
            ..Default::default()
        }
    }

    #[test]
    fn controller_advances_by_tick_delta() {
        let timeline = sample_timeline();
        let mut controller = Controller::new();
        controller.timeline = Some(timeline.clone());
        controller.animation_before = "idle".into();
        controller.time = 0.0;
        controller.last_update = 9.0;
        // now = 10 - 1 + 0.5 = 9.5; delta = (wrap(9.5, 9) - 9)/20 = 0.025 s.
        let result = controller.tick(&context(10.0, 0.5), Some(timeline.clone()));
        assert!(result.advanced);
        assert!((result.delta - 0.025).abs() < 1e-6);
        assert!((controller.time - 0.025).abs() < 1e-6);
        assert_eq!(result.now, 9.5);

        // Same tick again: now is not greater, so no advance.
        let result = controller.tick(&context(10.0, 0.5), Some(timeline.clone()));
        assert!(!result.advanced);
        assert_eq!(result.delta, 0.0);

        // A lagging frame catches up to the next whole tick.
        controller.last_update = 9.0;
        let result = controller.tick(&context(12.0, 0.0), Some(timeline));
        // now = 11; wrap(11, 9) = 11 -> delta = 2/20 = 0.1.
        assert!((result.delta - 0.1).abs() < 1e-6);
    }

    #[test]
    fn controller_pause_stop_and_sentinels() {
        let timeline = sample_timeline();
        let mut controller = Controller::new();
        controller.timeline = Some(timeline.clone());
        controller.animation_before = "idle".into();
        controller.last_update = 0.0;

        // Pause: time stays, but the clock still records `now`.
        controller.state = ControllerState::Pause;
        let result = controller.tick(&context(1.0, 0.0), Some(timeline.clone()));
        assert_eq!(result.delta, 0.0);
        assert_eq!(controller.time, TIME_NONE, "time -1 (no start yet) is not clamped");
        assert_eq!(controller.last_update, 0.0);

        // Start at zero, then STOP pins to the timeline end on the transition.
        let mut controller = Controller::new();
        controller.timeline = Some(timeline.clone());
        controller.animation_before = "idle".into();
        controller.time = 0.0;
        controller.last_update = 0.0;
        controller.state = ControllerState::Play;
        controller.tick(&context(1.0, 0.0), None);
        assert_eq!(controller.time, timeline.total_length());

        // Reverse sentinel -2 only advances when delta is negative.
        let mut controller = Controller::new();
        controller.timeline = Some(timeline.clone());
        controller.animation_before = "idle".into();
        controller.time = TIME_PINNED_END;
        controller.state = ControllerState::Stop;
        controller.last_update = 0.0;
        controller.tick(&context(2.0, 0.0), None);
        assert_eq!(controller.time, TIME_PINNED_END, "positive delta waits");
        // Negative delta needs negative playback speed and a forward clock.
        controller.speed = -1.0;
        controller.last_update = 0.0;
        let mut reverse = context(1.5, 0.0);
        reverse.tick_delta = 2.0;
        reverse.tick_time = 1.5;
        controller.tick(&reverse, None);
        assert!(controller.time != TIME_PINNED_END, "negative delta unpins");
    }

    #[test]
    fn controller_rebuilds_when_the_selected_animation_changes() {
        let idle = Timeline::build(&[entry("idle", AnimLoop::Loop, 2.0)], 0);
        let wave = Timeline::build(&[entry("wave", AnimLoop::Once, 4.0)], 0);
        let mut controller = Controller::new();
        controller.animation_before = "idle".into();
        controller.timeline = Some(idle.clone());
        controller.current = Some(idle.instance_at(1.0, EasingType::Linear));
        controller.time = 1.0;
        controller.last_update = 0.0;

        // Same selection: advance, no restart.
        let result = controller.tick(&context(1.0, 0.0), Some(idle));
        assert!(!result.restarted);
        assert_eq!(controller.current_anim(), Some("idle"));

        // New selection: rebuild and keep the old instance as `previous`.
        let result = controller.tick(&context(1.5, 0.0), Some(wave));
        assert!(result.restarted);
        assert_eq!(controller.current_anim(), Some("wave"));
        assert_eq!(controller.previous.as_ref().map(|p| p.anim.as_str()), Some("idle"));
        assert_eq!(controller.animation_before, "wave");

        // STOP: nothing selected, state stops, time pinned to the end.
        controller.state = ControllerState::Play;
        controller.tick(&context(2.0, 0.0), None);
        assert_eq!(controller.state, ControllerState::Stop);
    }
}
