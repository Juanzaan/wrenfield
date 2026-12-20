//! Injectable time source.
//!
//! The harness never calls `Instant` directly. Production runs use
//! [`StdClock`]; tests inject [`ManualClock`] or [`ScriptedClock`] so the
//! measured durations are deterministic and can encode operation counts
//! instead of wall time.

use std::collections::VecDeque;
use std::time::Instant;

/// Monotonic nanosecond source. `now_ns` may advance internal state.
pub trait Clock {
    fn now_ns(&mut self) -> u128;
}

impl Clock for Box<dyn Clock> {
    fn now_ns(&mut self) -> u128 {
        (**self).now_ns()
    }
}

/// Wall clock behind an [`Instant`] origin.
pub struct StdClock {
    origin: Instant,
}

impl StdClock {
    pub fn new() -> Self {
        Self {
            origin: Instant::now(),
        }
    }
}

impl Default for StdClock {
    fn default() -> Self {
        Self::new()
    }
}

impl Clock for StdClock {
    fn now_ns(&mut self) -> u128 {
        self.origin.elapsed().as_nanos()
    }
}

/// A clock that advances a fixed step on every read.
///
/// Every measured sample spans two reads, so every sample costs exactly
/// `step` - the timing is synthetic but perfectly ordered. With
/// [`ManualClock::operation_counts`] the unit is one operation, which is how
/// CI ranks variants without trusting the machine's clock.
pub struct ManualClock {
    now: u128,
    step: u128,
}

impl ManualClock {
    pub fn new(step: u128) -> Self {
        Self { now: 0, step }
    }

    /// One tick per operation: scores are operation counts, not nanoseconds.
    pub fn operation_counts() -> Self {
        Self::new(1)
    }

    pub fn set_step(&mut self, step: u128) {
        self.step = step;
    }

    pub fn advance(&mut self, delta: u128) {
        self.now += delta;
    }
}

impl Clock for ManualClock {
    fn now_ns(&mut self) -> u128 {
        let at = self.now;
        self.now += self.step;
        at
    }
}

/// A clock that consumes one scripted tick per measured sample.
///
/// The harness reads the clock twice per sample (start, end). The first read
/// returns the current position; the second consumes the next tick and moves
/// the position forward by it. Feed it operation counts and the whole timing
/// table becomes deterministic.
pub struct ScriptedClock {
    ticks: VecDeque<u128>,
    now: u128,
    at_start: bool,
}

impl ScriptedClock {
    pub fn from_ticks<I: IntoIterator<Item = u128>>(ticks: I) -> Self {
        Self {
            ticks: ticks.into_iter().collect(),
            now: 0,
            at_start: true,
        }
    }

    pub fn remaining(&self) -> usize {
        self.ticks.len()
    }
}

impl Clock for ScriptedClock {
    fn now_ns(&mut self) -> u128 {
        if self.at_start {
            self.at_start = false;
            self.now
        } else {
            let tick = self.ticks.pop_front().unwrap_or(0);
            self.now += tick;
            self.at_start = true;
            self.now
        }
    }
}
