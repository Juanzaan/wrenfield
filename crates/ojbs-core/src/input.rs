//! Input state for HUD modules: held keys, held mouse buttons, and a 1-second click
//! window per mouse button for CPS.

use std::collections::{HashSet, VecDeque};
use std::time::{Duration, Instant};

pub const CPS_WINDOW: Duration = Duration::from_secs(1);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MouseButton {
    Left,
    Right,
}

impl MouseButton {
    pub fn index(self) -> usize {
        match self {
            MouseButton::Left => 0,
            MouseButton::Right => 1,
        }
    }
}

/// Sliding-window click counter. Timestamps are pruned lazily on read, so memory is bounded
/// by clicks in the last window regardless of how long the process runs.
#[derive(Debug, Clone)]
pub struct CpsTracker {
    clicks: [VecDeque<Instant>; 2],
    window: Duration,
}

impl Default for CpsTracker {
    fn default() -> Self {
        Self::new()
    }
}

impl CpsTracker {
    pub fn new() -> Self {
        Self::with_window(CPS_WINDOW)
    }

    pub fn with_window(window: Duration) -> Self {
        Self {
            clicks: [VecDeque::new(), VecDeque::new()],
            window,
        }
    }

    pub fn record(&mut self, button: MouseButton, now: Instant) {
        self.clicks[button.index()].push_back(now);
    }

    pub fn cps(&mut self, button: MouseButton, now: Instant) -> usize {
        self.prune(now);
        self.clicks[button.index()].len()
    }

    pub fn prune(&mut self, now: Instant) {
        let window = self.window;
        for q in &mut self.clicks {
            while let Some(&t) = q.front() {
                if now.saturating_duration_since(t) > window {
                    q.pop_front();
                } else {
                    break;
                }
            }
        }
    }
}

/// Combined keyboard + mouse state. Fed by the HUD's low-level hooks and reconciled
/// against `GetAsyncKeyState` every tick so a missed key-up can never leave a box lit.
#[derive(Debug, Default)]
pub struct InputState {
    held_keys: HashSet<u16>,
    held_mouse: [bool; 2],
    cps: CpsTracker,
}

impl InputState {
    pub fn new() -> Self {
        Self::default()
    }

    /// Records a key down. Returns `true` only on the fresh press (not auto-repeat).
    pub fn key_down(&mut self, vk: u16, _now: Instant) -> bool {
        self.held_keys.insert(vk)
    }

    pub fn key_up(&mut self, vk: u16) {
        self.held_keys.remove(&vk);
    }

    pub fn key_held(&self, vk: u16) -> bool {
        self.held_keys.contains(&vk)
    }

    pub fn mouse_down(&mut self, button: MouseButton, now: Instant) {
        self.held_mouse[button.index()] = true;
        self.cps.record(button, now);
    }

    pub fn mouse_up(&mut self, button: MouseButton) {
        self.held_mouse[button.index()] = false;
    }

    pub fn mouse_held(&self, button: MouseButton) -> bool {
        self.held_mouse[button.index()]
    }

    /// Reconciles a key's held state with the OS. Does not affect CPS.
    pub fn sync_key(&mut self, vk: u16, down: bool) {
        if down {
            self.held_keys.insert(vk);
        } else {
            self.held_keys.remove(&vk);
        }
    }

    pub fn sync_mouse(&mut self, button: MouseButton, down: bool) {
        self.held_mouse[button.index()] = down;
    }

    pub fn cps(&mut self, button: MouseButton, now: Instant) -> usize {
        self.cps.cps(button, now)
    }

    pub fn cps_values(&mut self, now: Instant) -> (usize, usize) {
        (
            self.cps.cps(MouseButton::Left, now),
            self.cps.cps(MouseButton::Right, now),
        )
    }

    /// Clears held state (used when the game window loses focus). Click history is kept.
    pub fn release_all(&mut self) {
        self.held_keys.clear();
        self.held_mouse = [false; 2];
    }

    pub fn held_keys(&self) -> &HashSet<u16> {
        &self.held_keys
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cps_counts_only_last_second() {
        let t0 = Instant::now();
        let mut tracker = CpsTracker::new();
        let mut t = t0;
        for _ in 0..3 {
            tracker.record(MouseButton::Left, t);
            t += Duration::from_millis(200); // t = t0 + 600ms
        }
        assert_eq!(tracker.cps(MouseButton::Left, t0 + Duration::from_millis(950)), 3);
        // At +1.1s the first click (age 1.1s) is out, the next two (0.9s, 0.7s) stay in.
        assert_eq!(tracker.cps(MouseButton::Left, t0 + Duration::from_millis(1100)), 2);
        // At +1.65s every click is older than 1s.
        assert_eq!(tracker.cps(MouseButton::Left, t0 + Duration::from_millis(1650)), 0);
    }

    #[test]
    fn cps_buttons_are_independent() {
        let t0 = Instant::now();
        let mut tracker = CpsTracker::new();
        tracker.record(MouseButton::Left, t0);
        tracker.record(MouseButton::Left, t0);
        tracker.record(MouseButton::Right, t0);
        assert_eq!(tracker.cps(MouseButton::Left, t0), 2);
        assert_eq!(tracker.cps(MouseButton::Right, t0), 1);
    }

    #[test]
    fn same_instant_clicks_all_count() {
        let t0 = Instant::now();
        let mut tracker = CpsTracker::new();
        for _ in 0..8 {
            tracker.record(MouseButton::Right, t0);
        }
        assert_eq!(tracker.cps(MouseButton::Right, t0), 8);
        assert_eq!(tracker.cps(MouseButton::Left, t0), 0);
    }

    #[test]
    fn key_down_reports_fresh_press_only_once() {
        let now = Instant::now();
        let mut input = InputState::new();
        assert!(input.key_down(0x57, now));
        assert!(!input.key_down(0x57, now)); // auto-repeat
        assert!(input.key_held(0x57));
        input.key_up(0x57);
        assert!(!input.key_held(0x57));
        assert!(input.key_down(0x57, now)); // pressed again
    }

    #[test]
    fn mouse_clicks_feed_cps_and_held_state() {
        let now = Instant::now();
        let mut input = InputState::new();
        input.mouse_down(MouseButton::Left, now);
        input.mouse_down(MouseButton::Left, now);
        input.mouse_down(MouseButton::Right, now);
        assert!(input.mouse_held(MouseButton::Left));
        assert!(input.mouse_held(MouseButton::Right));
        assert_eq!(input.cps_values(now), (2, 1));
        input.mouse_up(MouseButton::Left);
        assert!(!input.mouse_held(MouseButton::Left));
        assert!(input.mouse_held(MouseButton::Right));
    }

    #[test]
    fn release_all_clears_held_but_keeps_clicks() {
        let now = Instant::now();
        let mut input = InputState::new();
        input.key_down(0x57, now);
        input.mouse_down(MouseButton::Left, now);
        input.release_all();
        assert!(!input.key_held(0x57));
        assert!(!input.mouse_held(MouseButton::Left));
        assert_eq!(input.cps_values(now), (1, 0));
    }

    #[test]
    fn sync_follows_os_state() {
        let mut input = InputState::new();
        input.sync_key(0x20, true);
        assert!(input.key_held(0x20));
        input.sync_key(0x20, false);
        assert!(!input.key_held(0x20));
        input.sync_mouse(MouseButton::Right, true);
        assert!(input.mouse_held(MouseButton::Right));
        input.sync_mouse(MouseButton::Right, false);
        assert!(!input.mouse_held(MouseButton::Right));
    }
}
