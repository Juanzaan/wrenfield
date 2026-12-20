//! Module framework for ojbs, shaped after Lunar's `AbstractFeature`
//! lifecycle (`rryjgwqvmdohei`) and `FeatureLifecycleManager`.
//!
//! The pieces:
//!
//! - [`Module`]: one feature. It owns a [`ModuleState`] ([`LoadState`] plus the
//!   enabled flag) and implements the enable/disable and JSON-config hooks.
//! - [`ModuleRegistry`]: the single owner and driver. Registration rejects
//!   duplicate ids, [`ModuleRegistry::set_enabled`] is the only enable path,
//!   [`ModuleRegistry::advance`] moves a module through the lifecycle, and
//!   [`ModuleRegistry::save_config`] / [`ModuleRegistry::load_config`] persist
//!   one JSON value per module.
//! - [`ModuleContext`]: the services and option store a hook is given. No
//!   globals, matching the "replace every static locator with an injected
//!   context" rule in `research/135-lunar-code-architecture-patterns.md`.
//!
//! ```rust
//! use ojbs_modules::{
//!     LoadState, Module, ModuleContext, ModuleError, ModuleRegistry, ModuleState, OptionStore,
//!     Services,
//! };
//!
//! struct Counter { state: ModuleState }
//!
//! impl Module for Counter {
//!     fn id(&self) -> &'static str { "COUNTER" }
//!     fn state(&self) -> &ModuleState { &self.state }
//!     fn state_mut(&mut self) -> &mut ModuleState { &mut self.state }
//! }
//!
//! let mut registry = ModuleRegistry::default();
//! registry.register(Box::new(Counter { state: ModuleState::default() })).unwrap();
//!
//! let services = Services::default();
//! let mut options = OptionStore::default();
//! let mut ctx = ModuleContext::new(&services, &mut options);
//! registry.set_enabled("COUNTER", true, &mut ctx).unwrap();
//! registry.advance("COUNTER", &mut ctx).unwrap();
//! assert_eq!(registry.get("COUNTER").unwrap().load_state(), LoadState::Config);
//! ```

mod context;
mod module;
mod registry;

pub use context::{ModuleContext, OptionStore, Services};
pub use module::{LoadState, Module, ModuleCategory, ModuleError, ModuleState};
pub use registry::{ConfigLoadReport, ModuleRegistry};
