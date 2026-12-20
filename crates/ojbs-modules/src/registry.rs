//! The ordered module owner: registration, the one enable path, lifecycle and
//! JSON config.

use std::collections::HashMap;

use serde_json::{Map, Value};

use crate::context::ModuleContext;
use crate::module::{LoadState, Module, ModuleCategory, ModuleError};

/// What a config load did.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ConfigLoadReport {
    /// Modules that received their saved value.
    pub loaded: usize,
    /// Modules with no entry in the document; they keep their current state.
    pub absent: usize,
    /// Unknown ids in the document; ignored.
    pub skipped: usize,
}

/// Ordered owner of every module.
///
/// Registration order is iteration order. Lookup by id is O(1). Duplicate ids
/// are rejected at registration, never silently overwritten.
#[derive(Default)]
pub struct ModuleRegistry {
    modules: Vec<Box<dyn Module>>,
    by_id: HashMap<&'static str, usize>,
}

impl ModuleRegistry {
    /// An empty registry.
    pub fn new() -> Self {
        Self::default()
    }

    /// Number of registered modules.
    pub fn len(&self) -> usize {
        self.modules.len()
    }

    /// Whether no module is registered.
    pub fn is_empty(&self) -> bool {
        self.modules.is_empty()
    }

    /// Adds a module, initializing its enabled flag from
    /// [`Module::default_enabled`]. Fails on a duplicate id.
    pub fn register(&mut self, mut module: Box<dyn Module>) -> Result<(), ModuleError> {
        let id = module.id();
        if self.by_id.contains_key(id) {
            return Err(ModuleError::DuplicateId(id));
        }
        let default_enabled = module.default_enabled();
        module.state_mut().set_enabled(default_enabled);
        self.by_id.insert(id, self.modules.len());
        self.modules.push(module);
        Ok(())
    }

    /// Whether a module is registered under this id.
    pub fn contains(&self, id: &str) -> bool {
        self.by_id.contains_key(id)
    }

    /// Borrows a module by id.
    pub fn get(&self, id: &str) -> Option<&dyn Module> {
        self.by_id
            .get(id)
            .map(|&index| self.modules[index].as_ref())
    }

    /// Mutably borrows a module by id.
    pub fn get_mut(&mut self, id: &str) -> Option<&mut (dyn Module + '_)> {
        let index = *self.by_id.get(id)?;
        Some(self.modules[index].as_mut())
    }

    /// Every module in registration order.
    pub fn iter(&self) -> impl Iterator<Item = &dyn Module> + '_ {
        self.modules.iter().map(|module| module.as_ref())
    }

    /// Modules of one category, in registration order.
    pub fn iter_category(
        &self,
        category: ModuleCategory,
    ) -> impl Iterator<Item = &dyn Module> + '_ {
        self.iter().filter(move |module| module.category() == category)
    }

    /// The single enable path.
    ///
    /// No-op when the flag already matches. Otherwise runs the enable or
    /// disable hook first, then flips the flag; a hook error leaves the flag
    /// unchanged and propagates. Returns whether anything changed.
    pub fn set_enabled(
        &mut self,
        id: &str,
        enabled: bool,
        ctx: &mut ModuleContext<'_>,
    ) -> Result<bool, ModuleError> {
        let index = self.index_of(id)?;
        let module = &mut self.modules[index];
        if module.enabled() == enabled {
            return Ok(false);
        }
        if enabled {
            module.on_enable(ctx)?;
        } else {
            module.on_disable(ctx)?;
        }
        module.state_mut().set_enabled(enabled);
        Ok(true)
    }

    /// Advances one module to its next lifecycle stage.
    ///
    /// Calls the module's lifecycle hook for the stage being entered. A hook
    /// error moves the module to [`LoadState::Failed`] with the error text and
    /// returns [`ModuleError::Lifecycle`]. Advancing a terminal module is
    /// [`ModuleError::InvalidTransition`].
    pub fn advance(
        &mut self,
        id: &str,
        ctx: &mut ModuleContext<'_>,
    ) -> Result<LoadState, ModuleError> {
        let index = self.index_of(id)?;
        self.advance_by_index(index, ctx)
    }

    /// Advances every module to [`LoadState::Complete`], stopping at the first
    /// error. Modules already complete are left alone; a module left in
    /// [`LoadState::Failed`] by an earlier run reports its reason.
    pub fn advance_all(&mut self, ctx: &mut ModuleContext<'_>) -> Result<(), ModuleError> {
        for index in 0..self.modules.len() {
            if let LoadState::Failed { reason } = self.modules[index].load_state() {
                return Err(ModuleError::Lifecycle {
                    id: self.modules[index].id(),
                    reason,
                });
            }
            while !self.modules[index].load_state().is_terminal() {
                self.advance_by_index(index, ctx)?;
            }
        }
        Ok(())
    }

    /// One JSON object keyed by module id: `{ "FPS": {...}, ... }`.
    pub fn save_config(&self) -> Value {
        let mut object = Map::new();
        for module in &self.modules {
            object.insert(module.id().to_owned(), module.save_config());
        }
        Value::Object(object)
    }

    /// Loads a document produced by [`save_config`](Self::save_config).
    ///
    /// Each known module gets its value through [`Module::load_config`]; unknown
    /// ids are counted and ignored. A non-object document is
    /// [`ModuleError::ConfigShape`].
    pub fn load_config(
        &mut self,
        config: &Value,
        ctx: &mut ModuleContext<'_>,
    ) -> Result<ConfigLoadReport, ModuleError> {
        let object = config.as_object().ok_or(ModuleError::ConfigShape {
            expected: "an object keyed by module id",
        })?;
        let mut report = ConfigLoadReport::default();
        for module in &mut self.modules {
            match object.get(module.id()) {
                Some(value) => {
                    module.load_config(value, ctx)?;
                    report.loaded += 1;
                }
                None => report.absent += 1,
            }
        }
        report.skipped = object
            .keys()
            .filter(|id| !self.by_id.contains_key(id.as_str()))
            .count();
        Ok(report)
    }

    fn index_of(&self, id: &str) -> Result<usize, ModuleError> {
        self.by_id
            .get(id)
            .copied()
            .ok_or_else(|| ModuleError::UnknownId(id.to_owned()))
    }

    fn advance_by_index(
        &mut self,
        index: usize,
        ctx: &mut ModuleContext<'_>,
    ) -> Result<LoadState, ModuleError> {
        let module = &mut self.modules[index];
        let from = module.load_state();
        let next = from
            .next()
            .ok_or(ModuleError::InvalidTransition { id: module.id(), from })?;
        match module.on_lifecycle(next.clone(), ctx) {
            Ok(()) => {
                module.state_mut().set_load_state(next.clone());
                Ok(next)
            }
            Err(error) => {
                let reason = error.to_string();
                module
                    .state_mut()
                    .set_load_state(LoadState::Failed { reason: reason.clone() });
                Err(ModuleError::Lifecycle {
                    id: module.id(),
                    reason,
                })
            }
        }
    }
}
