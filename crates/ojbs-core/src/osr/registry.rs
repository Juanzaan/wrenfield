//! Named payload providers, route resolution and the bounded push queue.
//!
//! A host registers one provider per bridge wire name (`metadata`, `marker_wheel`'s
//! `markers`, ...); each provider is a function from the request argument to the JSON
//! value that becomes the JS promise reply. Unknown names fail closed
//! ([`RegistryError::UnknownProvider`]) instead of returning an empty payload.
//!
//! Pushes (`data:<provider>`, `route`, `overlay`, `option:update`, `pickedColor`) queue
//! here for the host to drain on the engine thread. The queue is bounded at
//! [`MAX_PUSH_QUEUE`]; the oldest event is dropped and counted when it overflows.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fmt;

use serde_json::Value;

use super::events::{AcceptError, PushEvent};
use super::routes::route_requirements;

/// Hard ceiling on registered providers.
pub const MAX_PROVIDERS: usize = 256;
/// Hard ceiling on queued push events; overflow drops the oldest.
pub const MAX_PUSH_QUEUE: usize = 1024;

/// A provider callable: argument string in, JSON value out.
pub type ProviderFn = Box<dyn Fn(&str) -> Value + Send + Sync>;

/// Why a registry call failed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RegistryError {
    /// No provider is registered under this wire name.
    UnknownProvider(String),
    /// The provider cap ([`MAX_PROVIDERS`]) would be exceeded.
    TooManyProviders,
}

impl fmt::Display for RegistryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RegistryError::UnknownProvider(name) => {
                write!(f, "no WebOSR provider registered as `{name}`")
            }
            RegistryError::TooManyProviders => {
                write!(f, "WebOSR provider cap of {MAX_PROVIDERS} reached")
            }
        }
    }
}

impl std::error::Error for RegistryError {}

/// Provider table plus the outbound push queue.
pub struct PayloadRegistry {
    providers: BTreeMap<String, ProviderFn>,
    pushes: VecDeque<PushEvent>,
    dropped_pushes: u64,
}

impl Default for PayloadRegistry {
    fn default() -> Self {
        Self { providers: BTreeMap::new(), pushes: VecDeque::new(), dropped_pushes: 0 }
    }
}

impl fmt::Debug for PayloadRegistry {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PayloadRegistry")
            .field("providers", &self.providers.keys().collect::<Vec<_>>())
            .field("queued_pushes", &self.pushes.len())
            .field("dropped_pushes", &self.dropped_pushes)
            .finish()
    }
}

impl PayloadRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    /// Register (or replace) a provider under its bridge wire name.
    pub fn register<F>(
        &mut self,
        name: impl Into<String>,
        provider: F,
    ) -> Result<(), RegistryError>
    where
        F: Fn(&str) -> Value + Send + Sync + 'static,
    {
        let name = name.into();
        if !self.providers.contains_key(&name) && self.providers.len() >= MAX_PROVIDERS {
            return Err(RegistryError::TooManyProviders);
        }
        self.providers.insert(name, Box::new(provider));
        Ok(())
    }

    /// Register a provider that always answers with the same value.
    pub fn register_value(
        &mut self,
        name: impl Into<String>,
        value: Value,
    ) -> Result<(), RegistryError> {
        self.register(name, move |_| value.clone())
    }

    /// Remove a provider (`unregisterPayload`). True when one was present.
    pub fn unregister(&mut self, name: &str) -> bool {
        self.providers.remove(name).is_some()
    }

    pub fn contains(&self, name: &str) -> bool {
        self.providers.contains_key(name)
    }

    pub fn len(&self) -> usize {
        self.providers.len()
    }

    pub fn is_empty(&self) -> bool {
        self.providers.is_empty()
    }

    /// Registered wire names, sorted.
    pub fn names(&self) -> impl Iterator<Item = &str> + '_ {
        self.providers.keys().map(String::as_str)
    }

    /// `requestPayload` with no argument.
    pub fn request(&self, name: &str) -> Result<Value, RegistryError> {
        self.request_with(name, "")
    }

    /// `requestPayload(name, argument)` - the provider decides what the argument means.
    pub fn request_with(&self, name: &str, argument: &str) -> Result<Value, RegistryError> {
        self.providers
            .get(name)
            .map(|provider| provider(argument))
            .ok_or_else(|| RegistryError::UnknownProvider(name.to_string()))
    }

    /// Resolve every requirement for a route that has a registered provider.
    ///
    /// Order is baseline first, then the route extras from the table; each provider
    /// appears once. Missing providers are omitted (fail closed) - use
    /// [`PayloadRegistry::route_missing`] to see what a route still lacks.
    pub fn route_payloads(&self, route: &str) -> Vec<(String, Value)> {
        let mut seen = BTreeSet::new();
        let mut out = Vec::new();
        for requirement in route_requirements(route) {
            if !seen.insert(requirement.provider) {
                continue;
            }
            if let Ok(value) = self.request(requirement.provider) {
                out.push((requirement.provider.to_string(), value));
            }
        }
        out
    }

    /// Providers a route requires that are not registered.
    pub fn route_missing(&self, route: &str) -> Vec<&'static str> {
        let mut seen = BTreeSet::new();
        let mut missing = Vec::new();
        for requirement in route_requirements(route) {
            if seen.insert(requirement.provider)
                && !self.providers.contains_key(requirement.provider)
            {
                missing.push(requirement.provider);
            }
        }
        missing
    }

    /// Queue one push event, dropping the oldest when the queue is full.
    pub fn push(&mut self, event: PushEvent) {
        while self.pushes.len() >= MAX_PUSH_QUEUE {
            self.pushes.pop_front();
            self.dropped_pushes = self.dropped_pushes.saturating_add(1);
        }
        self.pushes.push_back(event);
    }

    /// Parse an accept event and queue it. Returns the queued event.
    pub fn push_accept(
        &mut self,
        name: &str,
        payload: Value,
    ) -> Result<PushEvent, AcceptError> {
        let event = PushEvent::from_accept(name, payload)?;
        self.push(event.clone());
        Ok(event)
    }

    pub fn push_len(&self) -> usize {
        self.pushes.len()
    }

    pub fn is_push_queue_full(&self) -> bool {
        self.pushes.len() >= MAX_PUSH_QUEUE
    }

    /// Events dropped because the queue was full.
    pub fn dropped_pushes(&self) -> u64 {
        self.dropped_pushes
    }

    pub fn pushes(&self) -> impl Iterator<Item = &PushEvent> + '_ {
        self.pushes.iter()
    }

    /// Take everything queued, oldest first.
    pub fn drain_pushes(&mut self) -> Vec<PushEvent> {
        self.pushes.drain(..).collect()
    }

    /// Drop queued pushes without returning them.
    pub fn clear_pushes(&mut self) {
        self.pushes.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn metadata() -> Value {
        json!({"lunarInfo": {"scale": 2.0}, "version": "3.8.9"})
    }

    #[test]
    fn request_dispatches_and_unknown_fails_closed() {
        let mut registry = PayloadRegistry::new();
        registry.register_value("metadata", metadata()).unwrap();
        registry
            .register("echo", |argument| json!({"argument": argument}))
            .unwrap();

        assert_eq!(registry.request("metadata").unwrap(), metadata());
        assert_eq!(
            registry.request_with("echo", "hello").unwrap(),
            json!({"argument": "hello"})
        );

        assert_eq!(
            registry.request("not_a_provider"),
            Err(RegistryError::UnknownProvider("not_a_provider".into()))
        );
        assert!(!registry.contains("not_a_provider"));
        assert!(registry.unregister("metadata"));
        assert!(!registry.unregister("metadata"));
        assert_eq!(
            registry.request("metadata"),
            Err(RegistryError::UnknownProvider("metadata".into()))
        );
    }

    #[test]
    fn route_payloads_are_baseline_then_extras_and_skip_missing() {
        let mut registry = PayloadRegistry::new();
        registry.register_value("metadata", metadata()).unwrap();
        registry.register_value("markers", json!({"markers": []})).unwrap();
        registry.register_value("uiState", json!({"windows": {}})).unwrap();

        let payloads = registry.route_payloads("/marker_wheel");
        let names: Vec<&str> = payloads.iter().map(|(name, _)| name.as_str()).collect();
        assert_eq!(names, vec!["metadata", "uiState", "markers"]);
        assert_eq!(payloads[2].1, json!({"markers": []}));

        let missing = registry.route_missing("/marker_wheel");
        assert!(!missing.contains(&"metadata"));
        assert!(missing.contains(&"language"));
        assert!(missing.contains(&"notification"));
        assert_eq!(missing.len(), 13);

        // Unknown route: baseline only, no extras invented.
        let names: Vec<_> =
            registry.route_payloads("/unknown").into_iter().map(|(n, _)| n).collect();
        assert_eq!(names, vec!["metadata", "uiState"]);
    }

    #[test]
    fn provider_cap_is_enforced() {
        let mut registry = PayloadRegistry::new();
        for i in 0..MAX_PROVIDERS {
            registry.register_value(format!("p{i}"), json!(i)).unwrap();
        }
        assert_eq!(registry.len(), MAX_PROVIDERS);
        assert_eq!(
            registry.register_value("one-too-many", Value::Null),
            Err(RegistryError::TooManyProviders)
        );
        // Replacing an existing provider is still allowed at the cap.
        registry.register_value("p0", json!("replaced")).unwrap();
        assert_eq!(registry.request("p0").unwrap(), json!("replaced"));
    }

    #[test]
    fn push_queue_is_bounded_and_counts_drops() {
        let mut registry = PayloadRegistry::new();
        for i in 0..(MAX_PUSH_QUEUE + 5) {
            registry.push(PushEvent::data("mods", json!(i)));
        }
        assert_eq!(registry.push_len(), MAX_PUSH_QUEUE);
        assert_eq!(registry.dropped_pushes(), 5);
        assert!(registry.is_push_queue_full());
        // The five oldest were dropped.
        let first = registry.pushes().next().unwrap();
        assert_eq!(first.payload(), json!(5));

        let drained = registry.drain_pushes();
        assert_eq!(drained.len(), MAX_PUSH_QUEUE);
        assert_eq!(registry.push_len(), 0);
        assert!(!registry.is_push_queue_full());

        // Dropping without draining keeps the counter.
        registry.push(PushEvent::data("mods", json!(0)));
        registry.clear_pushes();
        assert_eq!(registry.push_len(), 0);
        assert_eq!(registry.dropped_pushes(), 5);
    }

    #[test]
    fn push_accept_parses_before_queueing() {
        let mut registry = PayloadRegistry::new();
        let event = registry
            .push_accept("pickedColor", json!({"hue": 0.1, "saturation": 0.2,
                                               "brightness": 0.3, "alpha": 1.0}))
            .unwrap();
        assert_eq!(event.event_name(), "pickedColor");
        assert_eq!(registry.push_len(), 1);

        assert!(registry.push_accept("not-an-event", Value::Null).is_err());
        assert_eq!(registry.push_len(), 1, "failed event must not queue");
    }
}
