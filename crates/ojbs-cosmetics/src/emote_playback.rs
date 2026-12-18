//! Emote playback animator: state table, locomotion state machine, fade
//! clock, loop wrap, priority arbitration, blend weight and pose cache.
//!
//! This is the CPU-side playback model from `research/51` §5.1-5.5 and
//! `research/62` §5: an emote definition (duration, looping, mesh show times),
//! a table of named mesh states (`mikkexsbplxslg`, defaults `smooth = looping =
//! true`, `speed = 1`, `fadeTicks = 5`, `tick = 0`), one [`Playback`] per
//! playing action, and an [`Animator`] that keeps a current/previous pair.
//!
//! Times are ticks (20 per second), like the source. The module is pure data:
//! no rendering, no file IO, so every rule is unit-testable.

use std::collections::{BTreeMap, HashMap};

/// Default cross-fade length in ticks (`fadeTicks = 5.0`).
pub const FADE_TICKS: f32 = 5.0;
/// Priority of the `jump` action (`avthsueirbedjn(..., 2)`).
pub const JUMP_PRIORITY: i32 = 2;
/// Priority of the `hurt` action.
pub const HURT_PRIORITY: i32 = 3;
/// Ticks per second in the emote data.
pub const TICKS_PER_SECOND: f32 = 20.0;

/// One named mesh state (`mikkexsbplxslg`).
#[derive(Debug, Clone, PartialEq)]
pub struct EmoteState {
    pub name: String,
    pub smooth: bool,
    pub looping: bool,
    pub speed: f32,
    pub fade_ticks: f32,
    /// Extra ticks skipped when a loop wraps (`state.tick`).
    pub tick: f32,
}

impl Default for EmoteState {
    fn default() -> Self {
        Self {
            name: String::new(),
            smooth: true,
            looping: true,
            speed: 1.0,
            fade_ticks: FADE_TICKS,
            tick: 0.0,
        }
    }
}

impl EmoteState {
    /// A state named `name` with the source defaults.
    pub fn named(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            ..Self::default()
        }
    }

    /// True when every field is the default (`isDefault()`).
    pub fn is_default(&self) -> bool {
        self.smooth
            && self.looping
            && self.speed == 1.0
            && self.fade_ticks == FADE_TICKS
            && self.tick == 0.0
    }

    /// Fade length guarded for the weight division (`fadeTicks` is a float and
    /// a zero would divide by zero).
    pub fn safe_fade_ticks(&self) -> f32 {
        if self.fade_ticks.is_finite() && self.fade_ticks > 0.0 {
            self.fade_ticks
        } else {
            FADE_TICKS
        }
    }
}

/// The mesh-state table of an emote (`icmqzsrhponccq`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct EmoteStateTable {
    states: BTreeMap<String, EmoteState>,
}

impl EmoteStateTable {
    pub fn insert(&mut self, state: EmoteState) {
        self.states.insert(state.name.clone(), state);
    }

    /// Look up `name`, falling back to the defaults for an unknown state.
    pub fn get(&self, name: &str) -> EmoteState {
        self.states
            .get(name)
            .cloned()
            .unwrap_or_else(|| EmoteState::named(name))
    }

    pub fn contains(&self, name: &str) -> bool {
        self.states.contains_key(name)
    }

    pub fn len(&self) -> usize {
        self.states.len()
    }

    pub fn is_empty(&self) -> bool {
        self.states.is_empty()
    }

    pub fn iter(&self) -> impl Iterator<Item = &EmoteState> {
        self.states.values()
    }
}

/// One prop mesh shown after `show_at` ticks.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct EmoteMesh {
    pub name: String,
    pub show_at: f32,
}

/// One emote's definition (`lrahzarjvvrayo`), the fields playback needs.
#[derive(Debug, Clone, PartialEq)]
pub struct EmoteDefinition {
    pub name: String,
    /// Duration in ticks.
    pub duration_ticks: f32,
    pub looping: bool,
    pub meshes: Vec<EmoteMesh>,
    pub stop_on_move: bool,
    pub render_cloak: bool,
    pub render_wings: bool,
    pub render_bodywear: bool,
    pub head_bone: String,
    pub scale: f32,
}

impl Default for EmoteDefinition {
    fn default() -> Self {
        Self {
            name: String::new(),
            duration_ticks: 0.0,
            looping: false,
            meshes: Vec::new(),
            stop_on_move: false,
            render_cloak: true,
            render_wings: true,
            render_bodywear: true,
            head_bone: "head".to_string(),
            scale: 1.0,
        }
    }
}

impl EmoteDefinition {
    pub fn new(name: impl Into<String>, duration_ticks: f32, looping: bool) -> Self {
        Self {
            name: name.into(),
            duration_ticks: if duration_ticks.is_finite() {
                duration_ticks.max(0.0)
            } else {
                0.0
            },
            looping,
            ..Self::default()
        }
    }

    pub fn duration_seconds(&self) -> f32 {
        self.duration_ticks / TICKS_PER_SECOND
    }

    /// Prop meshes visible at `time` ticks, in definition order.
    pub fn visible_meshes(&self, time: f32) -> impl Iterator<Item = &EmoteMesh> {
        let time = if time.is_finite() { time } else { 0.0 };
        self.meshes.iter().filter(move |mesh| time >= mesh.show_at)
    }
}

/// One action instance: time, speed, fade clock and priority.
#[derive(Debug, Clone, PartialEq)]
pub struct Playback {
    pub clip: String,
    /// Ticks into the clip.
    pub time: f32,
    pub speed: f32,
    /// Whether this action loops at all.
    pub looping: bool,
    /// Whether the owning state loops (the wrap test uses this one).
    pub state_looping: bool,
    /// Ticks inserted on wrap (`state.tick`).
    pub tick: f32,
    pub priority: i32,
    pub fading: bool,
    pub fade_remaining: f32,
    pub fade_ticks: f32,
    /// Clip duration in ticks.
    pub duration: f32,
    /// The source's `enabled` gate.
    pub enabled: bool,
}

impl Default for Playback {
    fn default() -> Self {
        Self {
            clip: String::new(),
            time: 0.0,
            speed: 1.0,
            looping: false,
            state_looping: true,
            tick: 0.0,
            priority: 1,
            fading: false,
            fade_remaining: 0.0,
            fade_ticks: FADE_TICKS,
            duration: 0.0,
            enabled: true,
        }
    }
}

impl Playback {
    /// A fresh action for `clip`, configured by its mesh state.
    pub fn new(
        clip: impl Into<String>,
        duration: f32,
        looping: bool,
        priority: i32,
        state: &EmoteState,
    ) -> Self {
        Self {
            clip: clip.into(),
            time: 0.0,
            speed: if state.speed.is_finite() { state.speed } else { 1.0 },
            looping,
            state_looping: state.looping,
            tick: if state.tick.is_finite() { state.tick } else { 0.0 },
            priority,
            fading: false,
            fade_remaining: 0.0,
            fade_ticks: state.safe_fade_ticks(),
            duration: if duration.is_finite() {
                duration.max(0.0)
            } else {
                0.0
            },
            enabled: true,
        }
    }

    /// Back to the start with no fade (`reset()`).
    pub fn reset(&mut self) {
        self.time = 0.0;
        self.fading = false;
        self.fade_remaining = 0.0;
        self.enabled = true;
    }

    /// Begin the fade-out; the remaining clock is the full fade length.
    pub fn start_fade(&mut self) {
        self.fading = true;
        self.fade_remaining = self.fade_ticks;
    }

    /// One tick of the source's `update()`.
    pub fn update(&mut self) {
        let speed = if self.speed.is_finite() { self.speed } else { 0.0 };
        if self.fading && self.fade_remaining > 0.0 {
            self.fade_remaining -= 1.0;
            return;
        }
        if !self.enabled {
            return;
        }
        self.time += speed;
        if !self.looping && !self.fading && self.time >= self.duration {
            self.start_fade();
        }
        if self.looping {
            if self.time >= self.duration && speed > 0.0 && self.state_looping {
                self.time = self.time - self.duration + self.tick;
            } else if self.time < 0.0 && speed < 0.0 && self.state_looping {
                self.time = self.duration + self.time - self.tick;
            }
        }
    }

    /// Interpolated sample time (`ppphrnvxhsdna`): `time + partial * speed`.
    pub fn sample_time(&self, partial: f32) -> f32 {
        let partial = if partial.is_finite() { partial } else { 0.0 };
        let speed = if self.speed.is_finite() { self.speed } else { 0.0 };
        let sampled = self.time + partial * speed;
        if !sampled.is_finite() || self.duration <= 0.0 {
            return 0.0;
        }
        if self.looping {
            let wrapped = sampled % self.duration;
            if wrapped < 0.0 {
                wrapped + self.duration
            } else {
                wrapped
            }
        } else {
            sampled.clamp(0.0, self.duration)
        }
    }

    /// Blend weight of this action: `1 - (fadeRemaining - partial) / fadeTicks`.
    ///
    /// A zero/negative/non-finite fade length reports `1.0` instead of
    /// dividing by zero.
    pub fn weight(&self, partial: f32) -> f32 {
        if !(self.fade_ticks > 0.0) || !self.fade_ticks.is_finite() {
            return 1.0;
        }
        let partial = if partial.is_finite() { partial } else { 0.0 };
        1.0 - (self.fade_remaining - partial) / self.fade_ticks
    }

    /// `dnznmzbxsjbugd`: the raw fade fraction `(remaining - partial)/fade`.
    pub fn fade_fraction(&self, partial: f32) -> f32 {
        if !(self.fade_ticks > 0.0) || !self.fade_ticks.is_finite() {
            return 0.0;
        }
        let partial = if partial.is_finite() { partial } else { 0.0 };
        (self.fade_remaining - partial) / self.fade_ticks
    }

    /// Fade finished (`qrkhhimjvwsmww`).
    pub fn done(&self) -> bool {
        self.fading && self.fade_remaining <= 0.0
    }

    /// Fade still running (`zatqtvuysmpzcf`).
    pub fn fading_active(&self) -> bool {
        self.fading && self.fade_remaining > 0.0
    }
}

/// Blend one value toward a target: `target + (value - target) * weight`
/// (`bone = target + (bone - target) * weight`).
pub fn apply_blended(value: f32, target: f32, weight: f32) -> f32 {
    target + (value - target) * weight
}

/// Current + previous + queued actions (`zfgcaywckikvnv`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Animator {
    pub current: Option<Playback>,
    pub previous: Option<Playback>,
    pub queued: Vec<Playback>,
    /// An action forced by a bow/consume interaction (`xhujumsjfznyqr`).
    pub overridden: Option<Playback>,
    pub state_table: EmoteStateTable,
}

impl Animator {
    /// Arbitrate a candidate against the current action: it replaces only when
    /// nothing is playing or `candidate.priority >= current.priority`
    /// (the `>=` is what lets an equal-priority action retrigger).
    ///
    /// The replaced action starts fading and is kept as `previous`; the
    /// candidate is reset to time zero. Returns whether it was accepted.
    pub fn play(&mut self, mut candidate: Playback) -> bool {
        let accepted = match &self.current {
            None => true,
            Some(current) => candidate.priority >= current.priority,
        };
        if !accepted {
            return false;
        }
        if let Some(mut old) = self.current.take() {
            old.start_fade();
            self.previous = Some(old);
        }
        candidate.reset();
        self.current = Some(candidate);
        true
    }

    /// Queue an action behind the current one.
    pub fn queue(&mut self, playback: Playback) {
        self.queued.push(playback);
    }

    /// One tick: current, then previous (only while fading), then the queue;
    /// finished actions are removed.
    pub fn update(&mut self) {
        if let Some(current) = self.current.as_mut() {
            current.update();
        }
        if let Some(previous) = self.previous.as_mut() {
            if previous.fading {
                previous.update();
            }
        }
        for playback in &mut self.queued {
            playback.update();
        }
        self.queued.retain(|playback| !playback.done());
        if self.previous.as_ref().map(Playback::done).unwrap_or(false) {
            self.previous = None;
        }
    }

    /// Weight of the current action at `partial` ticks into the frame.
    pub fn current_weight(&self, partial: f32) -> f32 {
        self.current
            .as_ref()
            .map(|playback| playback.weight(partial))
            .unwrap_or(0.0)
    }

    /// `(clip, sample time)` for the current action.
    pub fn sample(&self, partial: f32) -> Option<(&str, f32)> {
        self.current
            .as_ref()
            .map(|playback| (playback.clip.as_str(), playback.sample_time(partial)))
    }
}

/// One loco-animation slot name (`cdncspzecirlkb`, `drbkgzilljktgo`, ...).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum LocomotionKind {
    #[default]
    Idle,
    Walking,
    Running,
    Sprinting,
    Crouching,
    CrouchingIdle,
    Swimming,
    SwimmingIdle,
    Flying,
    FlyingIdle,
    Riding,
    RidingIdle,
    Dying,
    Falling,
    Sleeping,
}

impl LocomotionKind {
    /// The state-table name for this slot.
    pub fn name(self) -> &'static str {
        match self {
            Self::Idle => "idle",
            Self::Walking => "walking",
            Self::Running => "running",
            Self::Sprinting => "sprinting",
            Self::Crouching => "crouching",
            Self::CrouchingIdle => "crouching_idle",
            Self::Swimming => "swimming",
            Self::SwimmingIdle => "swimming_idle",
            Self::Flying => "flying",
            Self::FlyingIdle => "flying_idle",
            Self::Riding => "riding",
            Self::RidingIdle => "riding_idle",
            Self::Dying => "dying",
            Self::Falling => "falling",
            Self::Sleeping => "sleeping",
        }
    }

    pub fn parse(name: &str) -> Option<Self> {
        [
            Self::Idle,
            Self::Walking,
            Self::Running,
            Self::Sprinting,
            Self::Crouching,
            Self::CrouchingIdle,
            Self::Swimming,
            Self::SwimmingIdle,
            Self::Flying,
            Self::FlyingIdle,
            Self::Riding,
            Self::RidingIdle,
            Self::Dying,
            Self::Falling,
            Self::Sleeping,
        ]
        .into_iter()
        .find(|kind| kind.name() == name)
    }
}

/// Per-tick player facts the locomotion machine reads.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct LocomotionInputs {
    /// `posX - lastX`.
    pub dx: f32,
    /// `posZ - lastZ`.
    pub dz: f32,
    pub in_water: bool,
    pub flying: bool,
    /// `capabilities.flying` versus the flying cap (0.1 threshold when set).
    pub flying_cap: bool,
    pub riding: bool,
    pub vehicle_moved: bool,
    pub sneaking: bool,
    pub on_ground: bool,
    pub motion_y: f32,
    pub fall_distance: f32,
    pub sprinting: bool,
    pub move_forward: f32,
    pub health: f32,
    pub sleeping: bool,
    /// An emote/action that overrides the locomotion state.
    pub override_state: Option<LocomotionKind>,
}

/// The chosen locomotion slot and its playback speed.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LocomotionState {
    pub kind: LocomotionKind,
    pub speed: f32,
}

/// Java's `Math.round`: `floor(x + 0.5)` (Rust's `round` goes away from zero).
fn java_round(value: f32) -> f32 {
    (value + 0.5).floor()
}

fn finite(value: f32) -> f32 {
    if value.is_finite() {
        value
    } else {
        0.0
    }
}

/// The locomotion state machine (`vhxyiejhlzqgcy`), thresholds and all.
///
/// Threshold is `0.1` while the flying cap is active, `0.025` in water and
/// `0.01` on land; a state with no explicit speed reports `1.0`.
pub fn locomotion(inputs: &LocomotionInputs) -> LocomotionState {
    let dx = finite(inputs.dx);
    let dz = finite(inputs.dz);
    let threshold = if inputs.flying_cap {
        0.1
    } else if inputs.in_water {
        0.025
    } else {
        0.01
    };
    let moving = dx.abs() > threshold || dz.abs() > threshold;
    let plain = |kind| LocomotionState { kind, speed: 1.0 };

    if let Some(kind) = inputs.override_state {
        return plain(kind);
    }
    if inputs.health <= 0.0 {
        return plain(LocomotionKind::Dying);
    }
    if inputs.sleeping {
        return plain(LocomotionKind::Sleeping);
    }
    if inputs.in_water {
        return plain(if moving {
            LocomotionKind::Swimming
        } else {
            LocomotionKind::SwimmingIdle
        });
    }
    if inputs.riding {
        return plain(if inputs.vehicle_moved {
            LocomotionKind::Riding
        } else {
            LocomotionKind::RidingIdle
        });
    }
    if inputs.flying {
        return plain(if moving {
            LocomotionKind::Flying
        } else {
            LocomotionKind::FlyingIdle
        });
    }

    let mut dist = java_round((dx * dx + dz * dz).sqrt() * 1000.0) / 1000.0;
    if inputs.sneaking {
        dist /= 0.065;
        let kind = if moving {
            LocomotionKind::Crouching
        } else {
            LocomotionKind::CrouchingIdle
        };
        let speed = if inputs.move_forward > 0.0 { dist } else { -dist };
        return LocomotionState { kind, speed };
    }
    if !inputs.on_ground && inputs.motion_y < 0.0 && inputs.fall_distance > 1.25 {
        return plain(LocomotionKind::Falling);
    }
    if inputs.sprinting {
        return LocomotionState {
            kind: LocomotionKind::Sprinting,
            speed: dist / 0.281,
        };
    }
    let kind = if moving {
        LocomotionKind::Running
    } else {
        LocomotionKind::Idle
    };
    dist /= 0.216;
    // The source writes both: running uses >= 0, walking uses > 0.
    let running_speed = if inputs.move_forward >= 0.0 {
        dist
    } else {
        -dist
    };
    let _walking_speed = if inputs.move_forward > 0.0 {
        dist
    } else {
        -dist
    };
    LocomotionState {
        kind,
        speed: running_speed,
    }
}

/// Per-frame pose cache (`xmtrhnlarfqrpr`): key `(model, frame, partial)`,
/// cleared when the frame counter moves.
#[derive(Debug, Clone, PartialEq)]
pub struct PoseCache<V> {
    frame: u64,
    entries: HashMap<(String, u64, u32), V>,
}

impl<V> Default for PoseCache<V> {
    fn default() -> Self {
        Self {
            frame: 0,
            entries: HashMap::new(),
        }
    }
}

impl<V: Clone> PoseCache<V> {
    pub fn frame(&self) -> u64 {
        self.frame
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Advance the frame counter and drop every stored pose (`gqrgomijlgynxu`).
    pub fn bump_frame(&mut self) {
        self.frame = self.frame.wrapping_add(1);
        self.entries.clear();
    }

    /// Fetch the pose for `(model, frame, partial)`, computing and storing it
    /// on a miss. Asking for a different frame first clears the old one, so
    /// the cache can never grow across frames.
    pub fn get_or_insert(
        &mut self,
        model: &str,
        frame: u64,
        partial: f32,
        compute: impl FnOnce() -> V,
    ) -> V {
        if self.frame != frame {
            self.frame = frame;
            self.entries.clear();
        }
        let partial = if partial.is_nan() {
            f32::NAN.to_bits()
        } else {
            partial.to_bits()
        };
        let key = (model.to_string(), frame, partial);
        if let Some(value) = self.entries.get(&key) {
            return value.clone();
        }
        let value = compute();
        self.entries.insert(key, value.clone());
        value
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn playback(clip: &str, priority: i32, duration: f32, looping: bool) -> Playback {
        let state = EmoteState::named("default");
        Playback::new(clip, duration, looping, priority, &state)
    }

    #[test]
    fn state_table_defaults_and_lookup() {
        let mut table = EmoteStateTable::default();
        assert!(table.is_empty());
        let odd = EmoteState {
            name: "wave".into(),
            smooth: false,
            looping: false,
            speed: 2.0,
            fade_ticks: 3.0,
            tick: 7.0,
        };
        table.insert(odd.clone());
        assert_eq!(table.get("wave"), odd);
        assert_eq!(table.get("missing"), EmoteState::named("missing"));
        assert_eq!(table.len(), 1);
        assert_eq!(table.iter().count(), 1);
        assert!(table.contains("wave"));
        assert!(!table.contains("missing"));
        assert!(EmoteState::default().is_default());
        assert!(!odd.is_default());
        // A degenerate fade length is guarded for the weight division.
        let broken = EmoteState {
            fade_ticks: 0.0,
            ..EmoteState::default()
        };
        assert_eq!(broken.safe_fade_ticks(), FADE_TICKS);
        assert_eq!(EmoteState::default().safe_fade_ticks(), FADE_TICKS);
    }

    #[test]
    fn emote_definition_meshes_and_duration() {
        let mut definition = EmoteDefinition::new("fresh", 101.0, true);
        assert_eq!(definition.head_bone, "head");
        assert_eq!(definition.scale, 1.0);
        assert!((definition.duration_seconds() - 5.05).abs() < 1e-6);
        definition.meshes = vec![
            EmoteMesh {
                name: "popcorn".into(),
                show_at: 0.0,
            },
            EmoteMesh {
                name: "soda".into(),
                show_at: 10.0,
            },
        ];
        assert_eq!(
            definition
                .visible_meshes(5.0)
                .map(|mesh| mesh.name.as_str())
                .collect::<Vec<_>>(),
            ["popcorn"]
        );
        assert_eq!(definition.visible_meshes(10.0).count(), 2);
        assert_eq!(definition.visible_meshes(f32::NAN).count(), 1);
        // Hostile durations normalise.
        assert_eq!(EmoteDefinition::new("x", -4.0, false).duration_ticks, 0.0);
        assert_eq!(EmoteDefinition::new("x", f32::NAN, false).duration_ticks, 0.0);
    }

    #[test]
    fn playback_fade_clock_weight_and_done() {
        let mut action = playback("wave", 1, 10.0, false);
        // No fade yet: remaining 0, so weight = 1 - (0 - 0)/5 = 1.
        assert_eq!(action.weight(0.0), 1.0);

        action.start_fade();
        assert_eq!(action.fade_remaining, FADE_TICKS);
        assert!(action.fading_active());
        assert!(!action.done());
        // Halfway through the fade the weight is 0.5.
        action.fade_remaining = 2.5;
        assert!((action.weight(0.0) - 0.5).abs() < 1e-6);
        assert!((action.weight(0.5) - 0.6).abs() < 1e-6, "partial advances the fade");
        assert!((action.fade_fraction(0.5) - 0.4).abs() < 1e-6);

        action.fade_remaining = 0.0;
        assert!(action.done());
        assert!(!action.fading_active());
    }

    #[test]
    fn playback_update_wraps_loops_and_starts_fade() {
        // Looping with a wrap offset: 8.5 - 8 + 2 = 2.5.
        let state = EmoteState {
            tick: 2.0,
            ..EmoteState::named("loop")
        };
        let mut action = Playback::new("dance", 8.0, true, 1, &state);
        action.time = 7.5;
        action.update();
        assert_eq!(action.time, 2.5);

        // Backwards wrap: duration + time - tick.
        let mut action = Playback::new("dance", 8.0, true, 1, &state);
        action.speed = -1.0;
        action.time = -1.0;
        action.update();
        assert_eq!(action.time, 8.0 + (-2.0) - 2.0);

        // A state that does not loop does not wrap even when the action does.
        let mut no_loop_state = state.clone();
        no_loop_state.looping = false;
        let mut action = Playback::new("dance", 8.0, true, 1, &no_loop_state);
        action.time = 7.5;
        action.update();
        assert_eq!(action.time, 8.5, "no wrap without state.looping");

        // Non-looping action fades at the end.
        let mut action = playback("once", 1, 2.0, false);
        action.time = 1.5;
        action.update();
        assert!(action.fading, "time >= duration starts the fade");
        assert_eq!(action.fade_remaining, FADE_TICKS);

        // While fading, update only drains the fade clock.
        let before = action.time;
        action.update();
        assert_eq!(action.time, before);
        assert_eq!(action.fade_remaining, FADE_TICKS - 1.0);

        // Disabled actions do not advance.
        let mut action = playback("off", 1, 2.0, true);
        action.enabled = false;
        action.update();
        assert_eq!(action.time, 0.0);
    }

    #[test]
    fn playback_sample_time_wraps_or_clamps() {
        let mut action = playback("x", 1, 10.0, true);
        action.time = 9.0;
        assert!((action.sample_time(0.5) - 9.5).abs() < 1e-6);
        assert!((action.sample_time(2.0) - 1.0).abs() < 1e-6, "wraps modulo duration");
        action.time = -1.0;
        assert!((action.sample_time(0.0) - 9.0).abs() < 1e-6, "negative wraps forward");

        let mut once = playback("x", 1, 10.0, false);
        once.time = 9.5;
        assert_eq!(once.sample_time(2.0), 10.0);
        once.time = -3.0;
        assert_eq!(once.sample_time(0.0), 0.0);

        // Hostile duration/partial never produce NaN.
        let mut broken = playback("x", 1, 0.0, true);
        broken.time = 3.0;
        assert_eq!(broken.sample_time(f32::NAN), 0.0);
    }

    #[test]
    fn priority_arbitration_accepts_equal_and_rejects_lower() {
        let mut animator = Animator::default();
        assert!(animator.play(playback("idle", 1, 10.0, true)));
        assert!(!animator.play(playback("wave", 0, 10.0, true)), "lower priority loses");
        assert_eq!(animator.current.as_ref().unwrap().clip, "idle");

        assert!(animator.play(playback("jump", JUMP_PRIORITY, 5.0, false)), "higher wins");
        assert_eq!(animator.current.as_ref().unwrap().clip, "jump");
        let previous = animator.previous.as_ref().unwrap();
        assert_eq!(previous.clip, "idle");
        assert!(previous.fading, "the replaced action fades out");

        // Equal priority replaces (the >= rule).
        assert!(animator.play(playback("hurt", JUMP_PRIORITY, 5.0, false)));
        assert_eq!(animator.current.as_ref().unwrap().clip, "hurt");
        assert!(animator.play(playback("hurt2", HURT_PRIORITY, 5.0, false)));
        assert_eq!(animator.current.as_ref().unwrap().clip, "hurt2");

        // A rejected candidate leaves the animator untouched.
        let snapshot = animator.clone();
        assert!(!animator.play(playback("low", 0, 1.0, false)));
        assert_eq!(animator, snapshot);
    }

    #[test]
    fn animator_update_ticks_and_drops_finished_actions() {
        let mut animator = Animator::default();
        let mut first = playback("first", 1, 20.0, true);
        first.priority = 1;
        animator.play(first);
        let mut second = playback("second", 1, 20.0, true);
        second.priority = 1;
        animator.play(second);
        assert!(animator.previous.as_ref().unwrap().fading);
        assert_eq!(animator.current.as_ref().unwrap().time, 0.0);

        animator.update();
        assert_eq!(animator.current.as_ref().unwrap().time, 1.0);
        assert_eq!(animator.previous.as_ref().unwrap().fade_remaining, FADE_TICKS - 1.0);

        // Drain the previous fade; it disappears when done.
        for _ in 0..FADE_TICKS as u32 {
            animator.update();
        }
        assert!(animator.previous.is_none());

        animator.queue(playback("queued", 1, 1.0, false));
        assert_eq!(animator.queued.len(), 1);
        animator.update();
        assert_eq!(animator.queued[0].time, 1.0);

        let (clip, time) = animator.sample(0.0).unwrap();
        assert_eq!(clip, "second");
        assert!(time >= 0.0);
        assert!(animator.current_weight(0.0) <= 1.01);
    }

    #[test]
    fn locomotion_thresholds_and_speeds() {
        // Health defaults to zero in the struct, which means dying; a live
        // player carries positive health.
        let base = LocomotionInputs {
            health: 20.0,
            ..LocomotionInputs::default()
        };
        assert_eq!(locomotion(&base).kind, LocomotionKind::Idle);

        // Walk threshold on land is 0.01.
        let walking = LocomotionInputs {
            dx: 0.010_1,
            ..base
        };
        assert_eq!(locomotion(&walking).kind, LocomotionKind::Running);
        let barely = LocomotionInputs {
            dx: 0.009,
            ..base
        };
        assert_eq!(locomotion(&barely).kind, LocomotionKind::Idle);
        // In water the threshold is 0.025.
        let water = LocomotionInputs {
            dx: 0.02,
            in_water: true,
            ..base
        };
        assert_eq!(locomotion(&water).kind, LocomotionKind::SwimmingIdle);
        let swimming = LocomotionInputs {
            dx: 0.03,
            in_water: true,
            ..base
        };
        assert_eq!(locomotion(&swimming).kind, LocomotionKind::Swimming);
        // Flying cap raises it to 0.1.
        let flying = LocomotionInputs {
            dx: 0.05,
            flying: true,
            flying_cap: true,
            ..base
        };
        assert_eq!(locomotion(&flying).kind, LocomotionKind::FlyingIdle);

        // Sprinting speed = dist / 0.281 (dist rounded to 3 decimals).
        let sprinting = LocomotionInputs {
            dx: 0.5,
            sprinting: true,
            ..base
        };
        let state = locomotion(&sprinting);
        assert_eq!(state.kind, LocomotionKind::Sprinting);
        assert!((state.speed - 0.5 / 0.281).abs() < 1e-5);

        // Running divides by 0.216 and respects direction.
        let running = LocomotionInputs {
            dx: 0.432,
            move_forward: 1.0,
            ..base
        };
        let state = locomotion(&running);
        assert_eq!(state.kind, LocomotionKind::Running);
        assert!((state.speed - 2.0).abs() < 1e-5);
        let backwards = LocomotionInputs {
            move_forward: -1.0,
            ..running
        };
        assert!((locomotion(&backwards).speed + 2.0).abs() < 1e-5);

        // Sneaking divides by 0.065.
        let sneaking = LocomotionInputs {
            dx: 0.065,
            sneaking: true,
            move_forward: 1.0,
            ..base
        };
        let state = locomotion(&sneaking);
        assert_eq!(state.kind, LocomotionKind::Crouching);
        assert!((state.speed - 1.0).abs() < 1e-5);
        let sneaking_idle = LocomotionInputs {
            sneaking: true,
            ..base
        };
        assert_eq!(locomotion(&sneaking_idle).kind, LocomotionKind::CrouchingIdle);

        // Falling needs all three conditions.
        let falling = LocomotionInputs {
            on_ground: false,
            motion_y: -1.0,
            fall_distance: 2.0,
            ..base
        };
        assert_eq!(locomotion(&falling).kind, LocomotionKind::Falling);
        let not_falling = LocomotionInputs {
            fall_distance: 1.0,
            ..falling
        };
        assert_eq!(locomotion(&not_falling).kind, LocomotionKind::Idle);

        // Earlier branches win, in order.
        assert_eq!(
            locomotion(&LocomotionInputs {
                health: 0.0,
                sleeping: true,
                ..base
            })
            .kind,
            LocomotionKind::Dying
        );
        assert_eq!(
            locomotion(&LocomotionInputs {
                sleeping: true,
                in_water: true,
                ..base
            })
            .kind,
            LocomotionKind::Sleeping
        );
        assert_eq!(
            locomotion(&LocomotionInputs {
                in_water: true,
                riding: true,
                ..base
            })
            .kind,
            LocomotionKind::SwimmingIdle
        );
        assert_eq!(
            locomotion(&LocomotionInputs {
                riding: true,
                vehicle_moved: true,
                flying: true,
                ..base
            })
            .kind,
            LocomotionKind::Riding
        );
        assert_eq!(
            locomotion(&LocomotionInputs {
                override_state: Some(LocomotionKind::Sleeping),
                health: 0.0,
                ..base
            })
            .kind,
            LocomotionKind::Sleeping,
            "override is checked first"
        );
        // Hostile deltas never produce NaN speed.
        let hostile = LocomotionInputs {
            dx: f32::NAN,
            dz: f32::INFINITY,
            sprinting: true,
            ..base
        };
        assert!(locomotion(&hostile).speed.is_finite());
        assert_eq!(LocomotionKind::parse("sprinting"), Some(LocomotionKind::Sprinting));
        assert_eq!(LocomotionKind::parse("nope"), None);
        assert_eq!(LocomotionKind::CrouchingIdle.name(), "crouching_idle");
    }

    #[test]
    fn pose_cache_reuses_within_a_frame_and_clears_across_frames() {
        let mut cache: PoseCache<u32> = PoseCache::default();
        let computed = std::cell::Cell::new(0u32);
        let mut compute = || {
            computed.set(computed.get() + 1);
            computed.get()
        };
        assert_eq!(cache.get_or_insert("model", 0, 0.5, &mut compute), 1);
        assert_eq!(cache.get_or_insert("model", 0, 0.5, &mut compute), 1, "cached");
        assert_eq!(computed.get(), 1);
        // Different partial: a new entry.
        assert_eq!(cache.get_or_insert("model", 0, 0.25, &mut compute), 2);
        // Different model: a new entry.
        assert_eq!(cache.get_or_insert("other", 0, 0.5, &mut compute), 3);
        assert_eq!(cache.len(), 3);
        // New frame clears everything.
        assert_eq!(cache.get_or_insert("model", 1, 0.5, &mut compute), 4);
        assert_eq!(cache.len(), 1);
        assert_eq!(cache.frame(), 1);
        cache.bump_frame();
        assert!(cache.is_empty());
        assert_eq!(cache.frame(), 2);
        // NaN partials share one canonical key.
        let mut cache: PoseCache<u32> = PoseCache::default();
        assert_eq!(cache.get_or_insert("m", 0, f32::NAN, || 1), 1);
        assert_eq!(cache.get_or_insert("m", 0, f32::NAN, || 2), 1);
    }
}
