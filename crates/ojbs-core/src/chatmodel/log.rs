//! Bounded ring store and the stacking chat log.
//!
//! Lunar's chat renderer keeps a drawn-line cap of 500 (`jloveddphwmcgc`), and the
//! stacking feature (`...iuribgnvrjlohh.xzxmacmreuzkdq`) folds a repeated line into the
//! previous one with a `[xN]` suffix and a time-based window
//! (`timeBasedStackMessagesTimeframe`, `Data(stackSize, timestamp)`).
//!
//! [`RingStore`] is the generic bounded deque: fixed capacity, oldest evicted first,
//! an eviction counter so callers can tell "dropped" from "never arrived".
//! [`ChatLog`] wraps one with stacking: an identical raw line within the window
//! increments the previous message's `stackCount` instead of adding a row.

use std::collections::VecDeque;

use serde::{Deserialize, Serialize};

use crate::chatmodel::{
    MAX_MESSAGES, MAX_STACK_WINDOW_MS, STACK_WINDOW_MS,
};
use crate::chatmodel::message::ChatMessage;

/// What happened to a pushed chat line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PushOutcome {
    /// A new row was appended.
    Added,
    /// The line was folded into the previous row; `count` is its new stack size.
    Stacked { count: u32 },
    /// The log has capacity zero, so the line was discarded.
    Dropped,
}

/// A fixed-capacity deque with oldest-first eviction.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RingStore<T> {
    cap: usize,
    items: VecDeque<T>,
    dropped: u64,
}

impl<T> RingStore<T> {
    /// A store holding at most `cap` items. The cap is fixed for the store's lifetime
    /// unless [`set_cap`](Self::set_cap) is called; memory is bounded by it.
    pub fn new(cap: usize) -> Self {
        Self { cap, items: VecDeque::with_capacity(cap.min(64)), dropped: 0 }
    }

    /// Current capacity.
    pub fn cap(&self) -> usize {
        self.cap
    }

    /// Items held.
    pub fn len(&self) -> usize {
        self.items.len()
    }

    /// True when nothing is held.
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// How many items have been evicted (or refused) by the cap.
    pub fn dropped(&self) -> u64 {
        self.dropped
    }

    /// Push an item, evicting the oldest when full. Returns the evicted item, or the
    /// pushed item itself when capacity is zero.
    pub fn push(&mut self, item: T) -> Option<T> {
        if self.cap == 0 {
            self.dropped = self.dropped.saturating_add(1);
            return Some(item);
        }
        let evicted = if self.items.len() >= self.cap {
            let old = self.items.pop_front();
            if old.is_some() {
                self.dropped = self.dropped.saturating_add(1);
            }
            old
        } else {
            None
        };
        self.items.push_back(item);
        evicted
    }

    /// Shrink or grow the cap. Shrinking evicts from the front.
    pub fn set_cap(&mut self, cap: usize) {
        self.cap = cap;
        while self.items.len() > cap {
            self.items.pop_front();
            self.dropped = self.dropped.saturating_add(1);
        }
    }

    /// Item at `index` (0 is oldest).
    pub fn get(&self, index: usize) -> Option<&T> {
        self.items.get(index)
    }

    /// Item at `index`, mutably.
    pub fn get_mut(&mut self, index: usize) -> Option<&mut T> {
        self.items.get_mut(index)
    }

    /// Newest item.
    pub fn back(&self) -> Option<&T> {
        self.items.back()
    }

    /// Newest item, mutably.
    pub fn back_mut(&mut self) -> Option<&mut T> {
        self.items.back_mut()
    }

    /// Oldest to newest.
    pub fn iter(&self) -> impl DoubleEndedIterator<Item = &T> + ExactSizeIterator {
        self.items.iter()
    }

    /// Drop everything (the eviction counter is kept).
    pub fn clear(&mut self) {
        self.items.clear();
    }
}

/// The chat history: a bounded ring of messages plus time-based stacking.
#[derive(Debug, Clone)]
pub struct ChatLog {
    store: RingStore<ChatMessage>,
    stack_enabled: bool,
    stack_window_ms: u64,
    stack_ignore_blank: bool,
    /// Arrival time of the last line, for the sliding stack window.
    last_stack_at: Option<u64>,
}

impl Default for ChatLog {
    fn default() -> Self {
        Self {
            store: RingStore::new(MAX_MESSAGES),
            stack_enabled: true,
            stack_window_ms: STACK_WINDOW_MS,
            stack_ignore_blank: true,
            last_stack_at: None,
        }
    }
}

impl ChatLog {
    /// A log with `cap` rows (clamped to [`MAX_MESSAGES`]).
    pub fn new(cap: usize) -> Self {
        Self { store: RingStore::new(cap.min(MAX_MESSAGES)), ..Default::default() }
    }

    /// Rows held.
    pub fn len(&self) -> usize {
        self.store.len()
    }

    /// True when no rows are held.
    pub fn is_empty(&self) -> bool {
        self.store.is_empty()
    }

    /// Capacity.
    pub fn cap(&self) -> usize {
        self.store.cap()
    }

    /// Rows evicted since creation.
    pub fn dropped(&self) -> u64 {
        self.store.dropped()
    }

    /// Turn stacking on or off.
    pub fn set_stack_enabled(&mut self, enabled: bool) {
        self.stack_enabled = enabled;
    }

    /// Set the stacking window; clamped to [`MAX_STACK_WINDOW_MS`].
    pub fn set_stack_window_ms(&mut self, window: u64) {
        self.stack_window_ms = window.min(MAX_STACK_WINDOW_MS);
    }

    /// Resize the ring (clamped to [`MAX_MESSAGES`]).
    pub fn set_capacity(&mut self, cap: usize) {
        self.store.set_cap(cap.min(MAX_MESSAGES));
    }

    /// Push a message, normalising it first.
    ///
    /// When stacking is on, the previous row has the same raw text, the line is not
    /// blank (unless `stack_ignore_blank` is off) and the arrival gap is within the
    /// window, the previous row's count is bumped instead of appending. The window
    /// slides: each stacked line restarts the 10 seconds.
    pub fn push(&mut self, message: ChatMessage) -> PushOutcome {
        let mut message = message;
        message.normalize();
        if self.stack_enabled {
            let stackable = !(self.stack_ignore_blank && message.plain.is_empty());
            if stackable {
                if let (Some(previous), Some(last_at)) = (self.store.back(), self.last_stack_at) {
                    if previous.raw == message.raw
                        && last_at.abs_diff(message.timestamp) <= self.stack_window_ms
                    {
                        if let Some(previous) = self.store.back_mut() {
                            previous.stack();
                            let count = previous.stack_count;
                            self.last_stack_at = Some(message.timestamp);
                            return PushOutcome::Stacked { count };
                        }
                    }
                }
            }
        }
        self.last_stack_at = Some(message.timestamp);
        match self.store.push(message) {
            Some(_) if self.store.cap() == 0 => PushOutcome::Dropped,
            _ => PushOutcome::Added,
        }
    }

    /// Oldest to newest.
    pub fn iter(&self) -> impl DoubleEndedIterator<Item = &ChatMessage> + ExactSizeIterator {
        self.store.iter()
    }

    /// Message at `index` (0 is oldest).
    pub fn get(&self, index: usize) -> Option<&ChatMessage> {
        self.store.get(index)
    }

    /// Newest message.
    pub fn last(&self) -> Option<&ChatMessage> {
        self.store.back()
    }

    /// Drop every row and reset the stack window.
    pub fn clear(&mut self) {
        self.store.clear();
        self.last_stack_at = None;
    }
}

/// Serde snapshot of a log, for persisting chat history.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ChatLogSnapshot {
    /// Messages, oldest first.
    pub messages: Vec<ChatMessage>,
}

impl ChatLogSnapshot {
    /// Restore into a log, keeping only the newest [`MAX_MESSAGES`] rows.
    pub fn into_log(self, cap: usize) -> ChatLog {
        let mut log = ChatLog::new(cap);
        let skip = self.messages.len().saturating_sub(cap.min(MAX_MESSAGES));
        for message in self.messages.into_iter().skip(skip) {
            log.store.push(message);
        }
        log
    }
}

impl From<&ChatLog> for ChatLogSnapshot {
    fn from(log: &ChatLog) -> Self {
        Self { messages: log.iter().cloned().collect() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chatmodel::MAX_STACK_COUNT;

    #[test]
    fn ring_evicts_oldest() {
        let mut ring = RingStore::new(3);
        assert_eq!(ring.push(1), None);
        assert_eq!(ring.push(2), None);
        assert_eq!(ring.push(3), None);
        assert_eq!(ring.push(4), Some(1));
        assert_eq!(ring.len(), 3);
        assert_eq!(ring.dropped(), 1);
        assert_eq!(ring.iter().copied().collect::<Vec<_>>(), vec![2, 3, 4]);
        assert_eq!(ring.get(0), Some(&2));
        assert_eq!(ring.back(), Some(&4));
        *ring.back_mut().unwrap() = 40;
        assert_eq!(ring.back(), Some(&40));
    }

    #[test]
    fn ring_zero_capacity_and_resize() {
        let mut ring: RingStore<i32> = RingStore::new(0);
        assert_eq!(ring.push(1), Some(1));
        assert!(ring.is_empty());
        assert_eq!(ring.dropped(), 1);

        let mut ring = RingStore::new(5);
        for i in 0..5 {
            ring.push(i);
        }
        ring.set_cap(2);
        assert_eq!(ring.iter().copied().collect::<Vec<_>>(), vec![3, 4]);
        assert_eq!(ring.dropped(), 3);
        ring.set_cap(10);
        assert_eq!(ring.cap(), 10);
        ring.clear();
        assert!(ring.is_empty());
        assert_eq!(ring.dropped(), 3);
    }

    #[test]
    fn stacks_same_line_within_window() {
        let mut log = ChatLog::default();
        assert_eq!(log.push(ChatMessage::new(1_000, "hello")), PushOutcome::Added);
        assert_eq!(
            log.push(ChatMessage::new(3_000, "hello")),
            PushOutcome::Stacked { count: 2 }
        );
        // Window slides from the latest arrival.
        assert_eq!(
            log.push(ChatMessage::new(12_000, "hello")),
            PushOutcome::Stacked { count: 3 }
        );
        assert_eq!(log.len(), 1);
        assert_eq!(log.last().unwrap().stack_count, 3);
    }

    #[test]
    fn different_line_or_expired_window_adds() {
        let mut log = ChatLog::default();
        log.push(ChatMessage::new(0, "one"));
        assert_eq!(log.push(ChatMessage::new(1_000, "two")), PushOutcome::Added);
        assert_eq!(log.push(ChatMessage::new(20_000, "two")), PushOutcome::Added);
        assert_eq!(log.len(), 3);

        // Timestamps out of order still compare by absolute distance.
        let mut log = ChatLog::default();
        log.push(ChatMessage::new(10_000, "x"));
        assert_eq!(
            log.push(ChatMessage::new(5_000, "x")),
            PushOutcome::Stacked { count: 2 }
        );
    }

    #[test]
    fn stacking_can_be_disabled_and_ignores_blank() {
        let mut log = ChatLog::default();
        log.push(ChatMessage::new(0, ""));
        assert_eq!(log.push(ChatMessage::new(1, "")), PushOutcome::Added);
        log.set_stack_enabled(false);
        log.push(ChatMessage::new(2, "same"));
        assert_eq!(log.push(ChatMessage::new(3, "same")), PushOutcome::Added);
        assert_eq!(log.len(), 4);
    }

    #[test]
    fn stack_count_saturates() {
        let mut log = ChatLog::default();
        log.push(ChatMessage::new(0, "x"));
        for i in 0..(MAX_STACK_COUNT + 10) {
            log.push(ChatMessage::new(u64::from(i), "x"));
        }
        assert_eq!(log.last().unwrap().stack_count, MAX_STACK_COUNT);
        assert_eq!(log.len(), 1);
    }

    #[test]
    fn log_capacity_is_bounded() {
        let mut log = ChatLog::new(MAX_MESSAGES + 100);
        assert_eq!(log.cap(), MAX_MESSAGES);
        for i in 0..(MAX_MESSAGES + 20) {
            log.push(ChatMessage::new(i as u64, &format!("line {i}")));
        }
        assert_eq!(log.len(), MAX_MESSAGES);
        assert_eq!(log.dropped(), 20);
        assert_eq!(log.get(0).unwrap().plain, "line 20");
        log.set_capacity(2);
        assert_eq!(log.len(), 2);
        let mut zero = ChatLog::new(0);
        assert_eq!(zero.push(ChatMessage::new(0, "x")), PushOutcome::Dropped);
    }

    #[test]
    fn push_normalises_hostile_message() {
        let mut log = ChatLog::default();
        let hostile = ChatMessage {
            raw: "§c".repeat(MAX_MESSAGES * 100),
            stack_count: 0,
            ..Default::default()
        };
        log.push(hostile);
        let stored = log.last().unwrap();
        assert!(stored.raw.chars().count() <= crate::chatmodel::MAX_MESSAGE_CHARS);
        assert_eq!(stored.stack_count, 1);
    }

    #[test]
    fn snapshot_round_trip_keeps_newest() {
        let mut log = ChatLog::new(10);
        for i in 0..15 {
            log.push(ChatMessage::new(i as u64, &format!("line {i}")));
        }
        let snapshot = ChatLogSnapshot::from(&log);
        assert_eq!(snapshot.messages.len(), 10);
        let json = serde_json::to_string(&snapshot).unwrap();
        let back: ChatLogSnapshot = serde_json::from_str(&json).unwrap();
        let restored = back.into_log(10);
        assert_eq!(restored.len(), 10);
        assert_eq!(restored.last().unwrap().plain, "line 14");
        let empty: ChatLogSnapshot = serde_json::from_str("{}").unwrap();
        assert!(empty.messages.is_empty());
    }
}
