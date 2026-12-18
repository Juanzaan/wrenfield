//! Reconnect, heartbeat and close sequencing for the Lunar sockets.
//!
//! Values from `research/66` §1.7, reproduced exactly:
//!
//! - first reconnect delay 15 s (normal) or 1 s (server hint `immediate`),
//! - doubling per attempt with a 120 s cap and **no jitter**,
//! - 30 s fixed-rate `gameHeartbeat`, skipped on the `genesis` platform,
//! - graceful close `1000`, forced `1006` after 2 s,
//! - a reconnect JWT from `WebSocketRichClosePush` is reused only while its
//!   `exp` claim is in the future.

use std::time::{Duration, Instant};

use crate::jwt::expiry_unix;
use crate::lunar_net::rpc::{ReconnectDelay, RichClose};

pub const RECONNECT_BASE_NORMAL: Duration = Duration::from_secs(15);
pub const RECONNECT_BASE_IMMEDIATE: Duration = Duration::from_secs(1);
pub const RECONNECT_CAP: Duration = Duration::from_secs(120);
pub const HEARTBEAT_PERIOD: Duration = Duration::from_secs(30);
pub const CLOSE_FORCE_AFTER: Duration = Duration::from_secs(2);
pub const CLOSE_CODE_NORMAL: u16 = 1000;
pub const CLOSE_CODE_ABNORMAL: u16 = 1006;
/// Platform name that is exempt from heartbeats.
pub const GENESIS_PLATFORM: &str = "genesis";
/// System property the client reads the platform from.
pub const PLATFORM_PROPERTY: &str = "lunar.platform";

/// Longest close reason kept (the WebSocket close frame holds 123 payload bytes).
pub const MAX_CLOSE_REASON_CHARS: usize = 120;

pub fn platform_is_genesis(platform: &str) -> bool {
    platform.trim().eq_ignore_ascii_case(GENESIS_PLATFORM)
}

/// Exponential reconnect delay: 15 s (or 1 s) doubling to 120 s, no jitter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReconnectPolicy {
    base: Duration,
    next: Duration,
    cap: Duration,
}

impl Default for ReconnectPolicy {
    fn default() -> Self {
        Self::new()
    }
}

impl ReconnectPolicy {
    pub fn new() -> Self {
        Self {
            base: RECONNECT_BASE_NORMAL,
            next: RECONNECT_BASE_NORMAL,
            cap: RECONNECT_CAP,
        }
    }

    /// The policy implied by a server rich-close hint.
    pub fn from_delay(delay: ReconnectDelay) -> Self {
        let base = match delay {
            ReconnectDelay::Immediate => RECONNECT_BASE_IMMEDIATE,
            ReconnectDelay::Normal | ReconnectDelay::Unspecified => RECONNECT_BASE_NORMAL,
        };
        Self { base, next: base, cap: RECONNECT_CAP }
    }

    pub fn base(&self) -> Duration {
        self.base
    }

    pub fn cap(&self) -> Duration {
        self.cap
    }

    /// The delay the next attempt will use, without consuming it.
    pub fn peek(&self) -> Duration {
        self.next
    }

    /// Returns the delay for this attempt and schedules the next one.
    pub fn next_delay(&mut self) -> Duration {
        let delay = self.next;
        self.next = delay.saturating_mul(2).min(self.cap);
        delay
    }

    /// Back to the first delay after a successful connection.
    pub fn reset(&mut self) {
        self.base = RECONNECT_BASE_NORMAL;
        self.next = RECONNECT_BASE_NORMAL;
    }
}

/// True when a JWT's `exp` claim proves it is still valid at `now_unix`.
///
/// A token with no readable `exp` is not reused: the client checks the claim
/// before trusting a server-supplied reconnect token, so unprovable means no.
pub fn jwt_usable(jwt: &str, now_unix: u64) -> bool {
    match expiry_unix(jwt) {
        Some(expiry) => expiry > now_unix,
        None => false,
    }
}

/// Reconnect bookkeeping across a disconnect: delay policy plus the optional
/// pre-minted JWT the server handed back in the rich-close push.
#[derive(Debug, Clone, Default)]
pub struct ReconnectState {
    policy: ReconnectPolicy,
    reconnect_jwt: Option<String>,
    attempts: u32,
}

impl ReconnectState {
    pub fn new() -> Self {
        Self { policy: ReconnectPolicy::new(), reconnect_jwt: None, attempts: 0 }
    }

    pub fn policy(&self) -> &ReconnectPolicy {
        &self.policy
    }

    pub fn attempts(&self) -> u32 {
        self.attempts
    }

    pub fn reconnect_jwt(&self) -> Option<&str> {
        self.reconnect_jwt.as_deref()
    }

    /// Applies a rich-close push: the delay hint always wins; the JWT is kept
    /// only when the push carries a still-valid one, and an existing valid JWT
    /// survives a push that carries none.
    pub fn on_rich_close(&mut self, rich: &RichClose, now_unix: u64) {
        self.policy = ReconnectPolicy::from_delay(rich.delay);
        let jwt = rich.authenticator_jwt.trim();
        if jwt.is_empty() {
            return;
        }
        if jwt_usable(jwt, now_unix) {
            self.reconnect_jwt = Some(jwt.to_string());
        } else {
            self.reconnect_jwt = None;
        }
    }

    /// Delay for the next reconnect attempt.
    pub fn next_delay(&mut self) -> Duration {
        self.attempts = self.attempts.saturating_add(1);
        self.policy.next_delay()
    }

    /// Takes the reconnect JWT if it is still valid, dropping it otherwise.
    pub fn take_jwt(&mut self, now_unix: u64) -> Option<String> {
        match self.reconnect_jwt.as_deref() {
            Some(jwt) if jwt_usable(jwt, now_unix) => self.reconnect_jwt.take(),
            Some(_) => {
                self.reconnect_jwt = None;
                None
            }
            None => None,
        }
    }

    /// A connection succeeded: back to the 15 s base.
    pub fn on_connected(&mut self) {
        self.policy.reset();
        self.attempts = 0;
    }
}

/// 30 s fixed-rate heartbeat scheduler.
#[derive(Debug, Clone)]
pub struct Heartbeat {
    period: Duration,
    next_at: Option<Instant>,
}

impl Default for Heartbeat {
    fn default() -> Self {
        Self::new(HEARTBEAT_PERIOD)
    }
}

impl Heartbeat {
    pub fn new(period: Duration) -> Self {
        Self { period: period.max(Duration::from_millis(1)), next_at: None }
    }

    pub fn period(&self) -> Duration {
        self.period
    }

    pub fn next_at(&self) -> Option<Instant> {
        self.next_at
    }

    /// Starts the fixed-rate schedule (first tick one period from now).
    pub fn on_connected(&mut self, now: Instant) {
        self.next_at = Some(now + self.period);
    }

    pub fn on_disconnected(&mut self) {
        self.next_at = None;
    }

    /// True when a heartbeat is due. On `genesis` the schedule still advances
    /// but nothing is sent.
    pub fn poll(&mut self, now: Instant, platform: &str) -> bool {
        let Some(next) = self.next_at else { return false };
        if now < next {
            return false;
        }
        let elapsed = now.saturating_duration_since(next);
        let steps = (elapsed.as_nanos() / self.period.as_nanos())
            .saturating_add(1)
            .min(u128::from(u32::MAX)) as u32;
        self.next_at = next.checked_add(self.period.saturating_mul(steps));
        !platform_is_genesis(platform)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CloseAction {
    /// Send a normal close frame (1000).
    Graceful { code: u16, reason: String },
    /// Send an abnormal close (1006) because the peer did not finish in 2 s.
    Forced { code: u16, reason: String },
    /// Waiting for the peer to finish the close handshake.
    Waiting,
    /// Both frames have been sent.
    Done,
}

/// Two-stage close: graceful 1000 now, forced 1006 two seconds later.
#[derive(Debug, Clone)]
pub struct CloseSequence {
    reason: String,
    started: Instant,
    graceful_sent: bool,
    forced_sent: bool,
}

impl CloseSequence {
    pub fn begin(now: Instant, reason: impl Into<String>) -> Self {
        let mut reason: String = reason.into();
        reason.truncate(MAX_CLOSE_REASON_CHARS);
        Self { reason, started: now, graceful_sent: false, forced_sent: false }
    }

    pub fn reason(&self) -> &str {
        &self.reason
    }

    pub fn poll(&mut self, now: Instant) -> CloseAction {
        if !self.graceful_sent {
            self.graceful_sent = true;
            return CloseAction::Graceful {
                code: CLOSE_CODE_NORMAL,
                reason: self.reason.clone(),
            };
        }
        if !self.forced_sent && now.saturating_duration_since(self.started) >= CLOSE_FORCE_AFTER {
            self.forced_sent = true;
            return CloseAction::Forced {
                code: CLOSE_CODE_ABNORMAL,
                reason: self.reason.clone(),
            };
        }
        if self.forced_sent {
            CloseAction::Done
        } else {
            CloseAction::Waiting
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lunar_net::rpc::ReconnectDelay;

    fn jwt_with_exp(exp: u64) -> String {
        use base64::Engine as _;
        let payload = base64::engine::general_purpose::URL_SAFE_NO_PAD
            .encode(format!(r#"{{"exp":{exp}}}"#).as_bytes());
        format!("eyJhbGciOiJSUzI1NiJ9.{payload}.c2ln")
    }

    #[test]
    fn backoff_doubles_to_the_cap_without_jitter() {
        let mut policy = ReconnectPolicy::new();
        let delays: Vec<u64> = (0..7).map(|_| policy.next_delay().as_secs()).collect();
        assert_eq!(delays, vec![15, 30, 60, 120, 120, 120, 120]);
        // Deterministic: a fresh policy produces the same sequence.
        let mut other = ReconnectPolicy::new();
        let again: Vec<u64> = (0..7).map(|_| other.next_delay().as_secs()).collect();
        assert_eq!(delays, again);
        // A successful connection resets to the base.
        policy.reset();
        assert_eq!(policy.next_delay(), RECONNECT_BASE_NORMAL);
    }

    #[test]
    fn immediate_hint_starts_at_one_second() {
        let mut policy = ReconnectPolicy::from_delay(ReconnectDelay::Immediate);
        let delays: Vec<u64> = (0..9).map(|_| policy.next_delay().as_secs()).collect();
        assert_eq!(delays, vec![1, 2, 4, 8, 16, 32, 64, 120, 120]);

        for delay in [ReconnectDelay::Normal, ReconnectDelay::Unspecified] {
            assert_eq!(ReconnectPolicy::from_delay(delay).peek(), RECONNECT_BASE_NORMAL);
        }
    }

    #[test]
    fn rich_close_applies_delay_and_keeps_only_valid_jwts() {
        let now = 1_800_000_000;
        let mut state = ReconnectState::new();
        let valid = jwt_with_exp(now + 600);
        state.on_rich_close(
            &RichClose { delay: ReconnectDelay::Immediate, authenticator_jwt: valid.clone() },
            now,
        );
        assert_eq!(state.policy().peek(), RECONNECT_BASE_IMMEDIATE);
        assert_eq!(state.reconnect_jwt(), Some(valid.as_str()));

        // A push without a JWT keeps the valid one.
        state.on_rich_close(
            &RichClose { delay: ReconnectDelay::Normal, authenticator_jwt: String::new() },
            now,
        );
        assert_eq!(state.reconnect_jwt(), Some(valid.as_str()));

        // An expired JWT clears it.
        state.on_rich_close(
            &RichClose {
                delay: ReconnectDelay::Normal,
                authenticator_jwt: jwt_with_exp(now - 1),
            },
            now,
        );
        assert_eq!(state.reconnect_jwt(), None);

        // A token without an exp claim is not trusted.
        let opaque = "not.a.readable-jwt";
        state.on_rich_close(
            &RichClose { delay: ReconnectDelay::Normal, authenticator_jwt: opaque.to_string() },
            now,
        );
        assert_eq!(state.reconnect_jwt(), None);
    }

    #[test]
    fn jwt_is_rechecked_at_use_time() {
        let now = 1_800_000_000;
        let mut state = ReconnectState::new();
        let jwt = jwt_with_exp(now + 60);
        state.on_rich_close(
            &RichClose { delay: ReconnectDelay::Normal, authenticator_jwt: jwt.clone() },
            now,
        );
        // Still valid now.
        assert_eq!(state.take_jwt(now), Some(jwt));
        assert_eq!(state.reconnect_jwt(), None);

        let jwt = jwt_with_exp(now + 60);
        state.on_rich_close(
            &RichClose { delay: ReconnectDelay::Normal, authenticator_jwt: jwt },
            now,
        );
        // Expired by the time the reconnect actually happens.
        assert_eq!(state.take_jwt(now + 61), None);
        assert_eq!(state.reconnect_jwt(), None);
    }

    #[test]
    fn heartbeat_is_fixed_rate_and_skips_genesis() {
        let start = Instant::now();
        let mut heartbeat = Heartbeat::default();
        assert!(!heartbeat.poll(start, "windows"));
        heartbeat.on_connected(start);
        assert!(!heartbeat.poll(start + Duration::from_secs(29), "windows"));
        assert!(heartbeat.poll(start + Duration::from_secs(30), "windows"));
        assert!(!heartbeat.poll(start + Duration::from_secs(31), "windows"));
        assert!(heartbeat.poll(start + Duration::from_secs(60), "windows"));

        // Genesis: the schedule advances, nothing fires.
        let mut genesis = Heartbeat::default();
        genesis.on_connected(start);
        assert!(!genesis.poll(start + Duration::from_secs(30), GENESIS_PLATFORM));
        assert!(!genesis.poll(start + Duration::from_secs(60), "GENESIS"));
        assert_eq!(genesis.next_at(), Some(start + Duration::from_secs(90)));
        // Back on another platform it fires at the next tick.
        assert!(genesis.poll(start + Duration::from_secs(90), "windows"));

        // A long stall catches up without spinning.
        let mut stalled = Heartbeat::default();
        stalled.on_connected(start);
        assert!(stalled.poll(start + Duration::from_secs(125), "windows"));
        assert_eq!(stalled.next_at(), Some(start + Duration::from_secs(150)));
    }

    #[test]
    fn close_is_graceful_then_forced_after_two_seconds() {
        let start = Instant::now();
        let mut close = CloseSequence::begin(start, "reconnecting");
        assert_eq!(
            close.poll(start),
            CloseAction::Graceful { code: 1000, reason: "reconnecting".to_string() }
        );
        assert_eq!(close.poll(start + Duration::from_millis(1_999)), CloseAction::Waiting);
        assert_eq!(
            close.poll(start + Duration::from_secs(2)),
            CloseAction::Forced { code: 1006, reason: "reconnecting".to_string() }
        );
        assert_eq!(close.poll(start + Duration::from_secs(3)), CloseAction::Done);
    }

    #[test]
    fn platform_check_is_case_insensitive() {
        assert!(platform_is_genesis("genesis"));
        assert!(platform_is_genesis(" Genesis "));
        assert!(!platform_is_genesis("windows"));
        assert!(!platform_is_genesis(""));
    }
}
