//! What a module hook is given: services and the option store.

use std::any::{Any, TypeId};
use std::collections::{BTreeMap, HashMap};

use serde::de::DeserializeOwned;
use serde_json::Value;

/// Type-keyed service container, the port of Lunar's manager registry.
///
/// Fixed services live here as concrete values instead of static locators:
/// insert once at startup, then hand `&Services` to every hook. Values need no
/// `Send + Sync` bound because the context is used on one thread and never
/// stored; that is also what lets it hold a single-threaded event bus.
#[derive(Default)]
pub struct Services {
    entries: HashMap<TypeId, Box<dyn Any>>,
}

impl Services {
    /// An empty container.
    pub fn new() -> Self {
        Self::default()
    }

    /// Stores one service per type, returning the previous value.
    pub fn insert<T: 'static>(&mut self, service: T) -> Option<T> {
        self.entries
            .insert(TypeId::of::<T>(), Box::new(service))
            .and_then(|old| old.downcast::<T>().ok())
            .map(|boxed| *boxed)
    }

    /// Borrows a registered service.
    pub fn get<T: 'static>(&self) -> Option<&T> {
        self.entries.get(&TypeId::of::<T>())?.downcast_ref::<T>()
    }

    /// Mutably borrows a registered service.
    pub fn get_mut<T: 'static>(&mut self) -> Option<&mut T> {
        self.entries.get_mut(&TypeId::of::<T>())?.downcast_mut::<T>()
    }

    /// Whether a service of this type is registered.
    pub fn contains<T: 'static>(&self) -> bool {
        self.entries.contains_key(&TypeId::of::<T>())
    }

    /// Removes and returns a service.
    pub fn remove<T: 'static>(&mut self) -> Option<T> {
        self.entries
            .remove(&TypeId::of::<T>())?
            .downcast::<T>()
            .ok()
            .map(|boxed| *boxed)
    }

    /// Number of registered services.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Whether no service is registered.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

/// String-keyed JSON option store shared by the modules of one context.
///
/// Keys are module-scoped by convention (`"FPS.scale"`); the store itself is
/// order-preserving (sorted) so a saved document is deterministic.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct OptionStore {
    values: BTreeMap<String, Value>,
}

impl OptionStore {
    /// An empty store.
    pub fn new() -> Self {
        Self::default()
    }

    /// Reads one option.
    pub fn get(&self, key: &str) -> Option<&Value> {
        self.values.get(key)
    }

    /// Reads and decodes one option.
    pub fn get_as<T: DeserializeOwned>(&self, key: &str) -> Result<Option<T>, serde_json::Error> {
        self.values
            .get(key)
            .cloned()
            .map(serde_json::from_value)
            .transpose()
    }

    /// Writes one option, returning the previous value.
    pub fn set(&mut self, key: impl Into<String>, value: impl Into<Value>) -> Option<Value> {
        self.values.insert(key.into(), value.into())
    }

    /// Removes one option.
    pub fn remove(&mut self, key: &str) -> Option<Value> {
        self.values.remove(key)
    }

    /// Whether the key is present.
    pub fn contains_key(&self, key: &str) -> bool {
        self.values.contains_key(key)
    }

    /// Number of stored options.
    pub fn len(&self) -> usize {
        self.values.len()
    }

    /// Whether the store is empty.
    pub fn is_empty(&self) -> bool {
        self.values.is_empty()
    }

    /// Iterates `(key, value)` in sorted key order.
    pub fn iter(&self) -> impl Iterator<Item = (&str, &Value)> {
        self.values.iter().map(|(key, value)| (key.as_str(), value))
    }

    /// The store as one JSON object.
    pub fn to_json(&self) -> Value {
        Value::Object(self.values.clone().into_iter().collect())
    }

    /// Reads a store from a JSON object.
    pub fn from_json(value: &Value) -> Result<Self, serde_json::Error> {
        let values = serde_json::from_value::<BTreeMap<String, Value>>(value.clone())?;
        Ok(Self { values })
    }
}

/// The injected context: no globals, everything a hook may touch is here.
pub struct ModuleContext<'a> {
    /// Fixed services, read-only during a hook.
    pub services: &'a Services,
    /// Module options, writable during a hook.
    pub options: &'a mut OptionStore,
}

impl<'a> ModuleContext<'a> {
    /// Builds a context from its two borrows.
    pub fn new(services: &'a Services, options: &'a mut OptionStore) -> Self {
        Self { services, options }
    }

    /// Shorthand for `self.services.get::<T>()`.
    pub fn service<T: 'static>(&self) -> Option<&T> {
        self.services.get::<T>()
    }
}
