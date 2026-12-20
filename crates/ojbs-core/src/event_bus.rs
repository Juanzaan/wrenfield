//! Typed event bus modelled on Lunar's `EventBus` (`hwmodfqoconedd`).
//!
//! The Lunar bus keys listeners by the **exact** event class, orders them by
//! descending priority (default 100), isolates a throwing listener so the rest
//! still run, and queues registration changes made during dispatch. This port
//! keeps those four rules and swaps the throwing consumer for a
//! `Result`-returning one, so failure isolation is ordinary control flow rather
//! than `catch_unwind` (see `research/135-lunar-code-architecture-patterns.md`
//! section 2.3).
//!
//! # Re-entrancy
//!
//! [`EventBus`] uses interior mutability so a listener that captured a handle to
//! the bus can post while it runs. A nested [`post`](EventBus::post) is queued,
//! never dispatched recursively: the outer event finishes its listener list
//! first, then the queue drains in FIFO order. Subscriptions and
//! unsubscriptions made during dispatch are queued too; an unsubscribed listener
//! is skipped for the rest of the current event and removed afterwards.
//!
//! The bus is single-threaded (`!Send`/`!Sync`) on purpose: Lunar's bus is a
//! plain object with a re-entrant lock, and handler closures here are `FnMut`
//! with no `Send` bound.
//!
//! ```rust
//! use ojbs_core::event_bus::{Event, EventBus};
//!
//! #[derive(Debug)]
//! struct Tick(u64);
//! impl Event for Tick {}
//!
//! let bus = EventBus::new();
//! let id = bus.subscribe::<Tick>(|tick| {
//!     println!("tick {}", tick.0);
//!     Ok(())
//! });
//! let report = bus.post(Tick(1));
//! assert_eq!(report.delivered, 1);
//! assert!(bus.unsubscribe(id));
//! ```

use std::any::{Any, TypeId};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet, VecDeque};
use std::fmt;

/// Priority used by [`EventBus::subscribe`], matching Lunar's default.
pub const DEFAULT_PRIORITY: i32 = 100;

/// Marker for an event payload.
///
/// Lunar's `Event` is an empty marker interface and dispatch is keyed by the
/// concrete class; implement this on each payload type. There is no blanket
/// implementation, so the set of events stays explicit. Events that need
/// cancellation carry interior mutability (`Cell`/`RefCell`) in the payload,
/// the Rust shape of Lunar's `CancellableEvent`.
pub trait Event: 'static {}

/// Opaque handle returned by a subscription, used to unsubscribe.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SubscriptionId(u64);

impl SubscriptionId {
    /// The raw counter value. Stable for the lifetime of one bus.
    pub const fn value(self) -> u64 {
        self.0
    }
}

impl fmt::Debug for SubscriptionId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "SubscriptionId({})", self.0)
    }
}

impl fmt::Display for SubscriptionId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

/// Error a listener may report. The bus records it and keeps dispatching.
pub type ListenerError = Box<dyn std::error::Error + Send + Sync + 'static>;

/// Return type of a listener.
pub type ListenerResult = Result<(), ListenerError>;

/// One failed listener, kept in the [`DispatchReport`].
#[derive(Debug)]
pub struct ListenerFailure {
    /// Subscription that returned the error.
    pub id: SubscriptionId,
    /// What it returned.
    pub error: ListenerError,
}

/// Summary of one [`EventBus::post`] call.
///
/// When post is called from inside a listener the event is only queued and the
/// immediate report has [`queued`](Self::queued) set. The outermost post drains
/// the queue and folds the nested deliveries and failures into its own report.
#[derive(Debug, Default)]
pub struct DispatchReport {
    /// Listeners invoked, including those of queued nested events.
    pub delivered: usize,
    /// Listeners that returned an error, in invocation order.
    pub failures: Vec<ListenerFailure>,
    /// True when this call only queued the event.
    pub queued: bool,
}

impl DispatchReport {
    /// Whether any listener failed.
    pub fn has_failures(&self) -> bool {
        !self.failures.is_empty()
    }
}

type Handler = Box<dyn FnMut(&dyn Any) -> ListenerResult>;

struct Listener {
    id: SubscriptionId,
    priority: i32,
    handler: Handler,
}

/// Highest priority first; equal priorities keep subscription order.
fn sort_listeners(listeners: &mut [Listener]) {
    listeners.sort_by(|a, b| {
        b.priority
            .cmp(&a.priority)
            .then_with(|| a.id.cmp(&b.id))
    });
}

/// A deferred change made while an event was dispatching.
enum PendingOp {
    Subscribe {
        type_id: TypeId,
        listener: Listener,
    },
    Unsubscribe(SubscriptionId),
}

type PendingEmit = Box<dyn FnOnce(&EventBus) -> DispatchReport>;

#[derive(Default)]
struct BusInner {
    listeners: HashMap<TypeId, Vec<Listener>>,
    next_id: u64,
    /// 1 while a listener list is being walked; nested posts are queued.
    depth: usize,
    /// Every subscription id handed out and not yet unsubscribed.
    live: HashSet<SubscriptionId>,
    /// The listener list taken out for the event being dispatched, if any.
    in_flight: Option<(TypeId, usize)>,
    /// Listeners unsubscribed during the current dispatch: skip them.
    suppressed: HashSet<SubscriptionId>,
    pending_ops: Vec<PendingOp>,
    pending_emits: VecDeque<PendingEmit>,
}

impl BusInner {
    fn apply(&mut self, op: PendingOp) {
        match op {
            PendingOp::Subscribe { type_id, listener } => {
                let listeners = self.listeners.entry(type_id).or_default();
                listeners.push(listener);
                sort_listeners(listeners);
            }
            PendingOp::Unsubscribe(id) => {
                for listeners in self.listeners.values_mut() {
                    listeners.retain(|listener| listener.id != id);
                }
            }
        }
    }

    /// Re-inserts a dispatched list and, at the outermost level, applies every
    /// queued operation. Runs from `Drop` so a panicking listener cannot lose
    /// the bus's listener table.
    fn finish_dispatch(&mut self, type_id: TypeId, mut listeners: Vec<Listener>) {
        self.depth -= 1;
        self.in_flight = None;
        let entry = self.listeners.entry(type_id).or_default();
        entry.append(&mut listeners);
        sort_listeners(entry);
        if self.depth == 0 {
            let ops = std::mem::take(&mut self.pending_ops);
            self.suppressed.clear();
            for op in ops {
                self.apply(op);
            }
        }
    }
}

/// Restores the bus if a listener unwinds.
struct DispatchGuard<'a> {
    bus: &'a EventBus,
    type_id: TypeId,
    listeners: Vec<Listener>,
}

impl Drop for DispatchGuard<'_> {
    fn drop(&mut self) {
        let mut inner = self.bus.inner.borrow_mut();
        let listeners = std::mem::take(&mut self.listeners);
        inner.finish_dispatch(self.type_id, listeners);
    }
}

/// Priority-ordered, exact-type event bus. See the module docs.
#[derive(Default)]
pub struct EventBus {
    inner: RefCell<BusInner>,
}

impl EventBus {
    /// An empty bus.
    pub fn new() -> Self {
        Self::default()
    }

    /// Subscribes at [`DEFAULT_PRIORITY`].
    pub fn subscribe<E: Event>(
        &self,
        listener: impl FnMut(&E) -> ListenerResult + 'static,
    ) -> SubscriptionId {
        self.subscribe_with_priority(DEFAULT_PRIORITY, listener)
    }

    /// Subscribes at an explicit priority. Higher priorities run first; equal
    /// priorities run in subscription order.
    pub fn subscribe_with_priority<E: Event>(
        &self,
        priority: i32,
        mut listener: impl FnMut(&E) -> ListenerResult + 'static,
    ) -> SubscriptionId {
        let mut inner = self.inner.borrow_mut();
        let id = SubscriptionId(inner.next_id);
        inner.next_id += 1;
        inner.live.insert(id);

        let handler: Handler = Box::new(move |event: &dyn Any| match event.downcast_ref::<E>() {
            Some(event) => listener(event),
            // Post is keyed by TypeId, so this arm is unreachable through the
            // public API; return Ok rather than abort if it ever is reached.
            None => Ok(()),
        });
        let listener = Listener {
            id,
            priority,
            handler,
        };
        if inner.depth == 0 {
            let listeners = inner.listeners.entry(TypeId::of::<E>()).or_default();
            listeners.push(listener);
            sort_listeners(listeners);
        } else {
            inner.pending_ops.push(PendingOp::Subscribe {
                type_id: TypeId::of::<E>(),
                listener,
            });
        }
        id
    }

    /// Removes a subscription. Returns false for an unknown or already removed
    /// id. During dispatch the removal is queued and the listener is skipped
    /// for the rest of the current event.
    pub fn unsubscribe(&self, id: SubscriptionId) -> bool {
        let mut inner = self.inner.borrow_mut();
        if !inner.live.remove(&id) {
            return false;
        }
        if inner.depth == 0 {
            for listeners in inner.listeners.values_mut() {
                listeners.retain(|listener| listener.id != id);
            }
        } else {
            inner.suppressed.insert(id);
            inner.pending_ops.push(PendingOp::Unsubscribe(id));
        }
        true
    }

    /// Delivers `event` to every listener of its exact type.
    ///
    /// A listener that returns an error is recorded in the report and the next
    /// listener still runs. A listener that panics is not isolated: the panic
    /// propagates, but the bus's listener table is restored on unwind.
    pub fn post<E: Event>(&self, event: E) -> DispatchReport {
        {
            let mut inner = self.inner.borrow_mut();
            if inner.depth > 0 {
                inner
                    .pending_emits
                    .push_back(Box::new(move |bus: &EventBus| bus.dispatch(event)));
                return DispatchReport {
                    queued: true,
                    ..DispatchReport::default()
                };
            }
        }

        let mut report = self.dispatch(event);
        loop {
            let next = {
                let mut inner = self.inner.borrow_mut();
                inner.pending_emits.pop_front()
            };
            let Some(next) = next else { break };
            let nested = next(self);
            report.delivered += nested.delivered;
            report.failures.extend(nested.failures);
        }
        report
    }

    /// Number of listeners currently registered for `E`, including the list
    /// being dispatched when called from a listener.
    pub fn listener_count<E: Event>(&self) -> usize {
        let inner = self.inner.borrow();
        let type_id = TypeId::of::<E>();
        let registered = inner.listeners.get(&type_id).map_or(0, Vec::len);
        let in_flight = match inner.in_flight {
            Some((current, count)) if current == type_id => count,
            _ => 0,
        };
        registered + in_flight
    }

    /// Whether no listener is registered for any event type.
    pub fn is_empty(&self) -> bool {
        let inner = self.inner.borrow();
        let in_flight = inner.in_flight.map_or(false, |(_, count)| count > 0);
        !in_flight && inner.listeners.values().all(Vec::is_empty)
    }

    fn dispatch<E: Event>(&self, event: E) -> DispatchReport {
        let type_id = TypeId::of::<E>();
        let listeners = {
            let mut inner = self.inner.borrow_mut();
            inner.depth += 1;
            let listeners = inner.listeners.remove(&type_id).unwrap_or_default();
            inner.in_flight = Some((type_id, listeners.len()));
            listeners
        };

        let mut guard = DispatchGuard {
            bus: self,
            type_id,
            listeners,
        };
        let mut report = DispatchReport::default();
        for listener in &mut guard.listeners {
            if self.inner.borrow().suppressed.contains(&listener.id) {
                continue;
            }
            report.delivered += 1;
            if let Err(error) = (listener.handler)(&event) {
                report.failures.push(ListenerFailure {
                    id: listener.id,
                    error,
                });
            }
        }
        drop(guard);
        report
    }
}

#[cfg(test)]
mod tests {
    use std::cell::{Cell, RefCell};
    use std::rc::Rc;

    use super::*;

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    struct Ping(u32);
    impl Event for Ping {}

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    struct Pong(&'static str);
    impl Event for Pong {}

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    struct Unrelated;
    impl Event for Unrelated {}

    #[test]
    fn dispatches_highest_priority_first() {
        let bus = EventBus::new();
        let order = Rc::new(RefCell::new(Vec::new()));
        for (name, priority) in [("low", 50), ("default", DEFAULT_PRIORITY), ("high", 200)] {
            let order = Rc::clone(&order);
            bus.subscribe_with_priority::<Ping>(priority, move |_| {
                order.borrow_mut().push(name);
                Ok(())
            });
        }
        let report = bus.post(Ping(1));
        assert_eq!(*order.borrow(), ["high", "default", "low"]);
        assert_eq!(report.delivered, 3);
        assert!(!report.queued);
        assert!(report.failures.is_empty());
    }

    #[test]
    fn equal_priorities_keep_subscription_order() {
        let bus = EventBus::new();
        let order = Rc::new(RefCell::new(Vec::new()));
        for name in ["first", "second", "third"] {
            let order = Rc::clone(&order);
            bus.subscribe::<Ping>(move |_| {
                order.borrow_mut().push(name);
                Ok(())
            });
        }
        bus.post(Ping(0));
        assert_eq!(*order.borrow(), ["first", "second", "third"]);
    }

    #[test]
    fn listener_count_includes_the_in_flight_list() {
        let bus = Rc::new(EventBus::new());
        let seen = Rc::new(Cell::new(0));
        let weak = Rc::downgrade(&bus);
        let seen_in_listener = Rc::clone(&seen);
        bus.subscribe::<Ping>(move |_| {
            if let Some(bus) = weak.upgrade() {
                seen_in_listener.set(bus.listener_count::<Ping>());
            }
            Ok(())
        });
        assert_eq!(bus.listener_count::<Ping>(), 1);
        bus.post(Ping(0));
        assert_eq!(seen.get(), 1);
    }

    #[test]
    fn dispatch_is_exact_class_only() {
        let bus = EventBus::new();
        let order = Rc::new(RefCell::new(Vec::new()));
        {
            let order = Rc::clone(&order);
            bus.subscribe::<Ping>(move |_| {
                order.borrow_mut().push("ping");
                Ok(())
            });
        }
        {
            let order = Rc::clone(&order);
            bus.subscribe::<Unrelated>(move |_| {
                order.borrow_mut().push("unrelated");
                Ok(())
            });
        }
        bus.post(Ping(0));
        assert_eq!(*order.borrow(), ["ping"]);
    }

    #[test]
    fn listener_failure_is_isolated() {
        let bus = EventBus::new();
        let order = Rc::new(RefCell::new(Vec::new()));
        bus.subscribe_with_priority::<Ping>(200, |_| Err("high failed".into()));
        {
            let order = Rc::clone(&order);
            bus.subscribe_with_priority::<Ping>(100, move |_| {
                order.borrow_mut().push("middle");
                Ok(())
            });
        }
        bus.subscribe_with_priority::<Ping>(50, |_| Err("low failed".into()));

        let report = bus.post(Ping(0));
        assert_eq!(*order.borrow(), ["middle"]);
        assert_eq!(report.delivered, 3);
        assert_eq!(report.failures.len(), 2);
        assert!(report
            .failures
            .iter()
            .any(|failure| failure.error.to_string() == "high failed"));
        assert!(report
            .failures
            .iter()
            .any(|failure| failure.error.to_string() == "low failed"));
    }

    #[test]
    fn unsubscribe_outside_dispatch() {
        let bus = EventBus::new();
        let calls = Rc::new(Cell::new(0));
        let id = {
            let calls = Rc::clone(&calls);
            bus.subscribe::<Ping>(move |_| {
                calls.set(calls.get() + 1);
                Ok(())
            })
        };
        assert!(bus.unsubscribe(id));
        assert!(!bus.unsubscribe(id));
        assert!(!bus.unsubscribe(SubscriptionId(999)));
        bus.post(Ping(0));
        assert_eq!(calls.get(), 0);
        assert_eq!(bus.listener_count::<Ping>(), 0);
    }

    #[test]
    fn unsubscribe_during_dispatch_skips_the_rest_of_the_event() {
        let bus = Rc::new(EventBus::new());
        let order = Rc::new(RefCell::new(Vec::new()));
        let victim = Rc::new(Cell::new(None));

        let weak = Rc::downgrade(&bus);
        let victim_id = Rc::clone(&victim);
        let order_high = Rc::clone(&order);
        bus.subscribe_with_priority::<Ping>(200, move |_| {
            order_high.borrow_mut().push("high");
            if let (Some(bus), Some(id)) = (weak.upgrade(), victim_id.get()) {
                assert!(bus.unsubscribe(id));
            }
            Ok(())
        });

        let order_low = Rc::clone(&order);
        let id = bus.subscribe_with_priority::<Ping>(100, move |_| {
            order_low.borrow_mut().push("victim");
            Ok(())
        });
        victim.set(Some(id));

        bus.post(Ping(0));
        assert_eq!(*order.borrow(), ["high"]);
        assert_eq!(bus.listener_count::<Ping>(), 1);
    }

    #[test]
    fn nested_emit_is_queued_and_drained_fifo() {
        let bus = Rc::new(EventBus::new());
        let order = Rc::new(RefCell::new(Vec::new()));

        let weak = Rc::downgrade(&bus);
        let order_ping = Rc::clone(&order);
        bus.subscribe::<Ping>(move |_| {
            order_ping.borrow_mut().push("ping-a");
            if let Some(bus) = weak.upgrade() {
                let report = bus.post(Pong("nested"));
                assert!(report.queued);
            }
            order_ping.borrow_mut().push("ping-b");
            Ok(())
        });

        let weak = Rc::downgrade(&bus);
        let order_pong = Rc::clone(&order);
        bus.subscribe::<Pong>(move |_| {
            order_pong.borrow_mut().push("pong");
            if let Some(bus) = weak.upgrade() {
                assert!(bus.post(Unrelated).queued);
            }
            Ok(())
        });

        let order_other = Rc::clone(&order);
        bus.subscribe::<Unrelated>(move |_| {
            order_other.borrow_mut().push("unrelated");
            Ok(())
        });

        let report = bus.post(Ping(0));
        assert_eq!(*order.borrow(), ["ping-a", "ping-b", "pong", "unrelated"]);
        assert_eq!(report.delivered, 3);
    }

    #[test]
    fn subscribe_during_dispatch_applies_after_the_event() {
        let bus = Rc::new(EventBus::new());
        let order = Rc::new(RefCell::new(Vec::new()));

        let weak = Rc::downgrade(&bus);
        let order_first = Rc::clone(&order);
        bus.subscribe::<Ping>(move |_| {
            order_first.borrow_mut().push("first");
            if let Some(bus) = weak.upgrade() {
                let order = Rc::clone(&order_first);
                bus.subscribe::<Ping>(move |_| {
                    order.borrow_mut().push("late");
                    Ok(())
                });
            }
            Ok(())
        });

        bus.post(Ping(0));
        assert_eq!(*order.borrow(), ["first"]);
        bus.post(Ping(0));
        assert_eq!(*order.borrow(), ["first", "first", "late"]);
    }

    #[test]
    fn panicking_listener_leaves_the_bus_usable() {
        let bus = EventBus::new();
        let id = bus.subscribe::<Ping>(|_| panic!("listener exploded"));
        let unwound = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| bus.post(Ping(0))));
        assert!(unwound.is_err());
        assert_eq!(bus.listener_count::<Ping>(), 1);

        assert!(bus.unsubscribe(id));
        let calls = Rc::new(Cell::new(0));
        {
            let calls = Rc::clone(&calls);
            bus.subscribe::<Ping>(move |_| {
                calls.set(calls.get() + 1);
                Ok(())
            });
        }
        let report = bus.post(Ping(1));
        assert_eq!(calls.get(), 1);
        assert_eq!(report.delivered, 1);
    }
}
