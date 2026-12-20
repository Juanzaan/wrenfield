//! The module contract, its lifecycle state and its error type.

use std::fmt;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::context::ModuleContext;

/// Where a module sits in the startup lifecycle.
///
/// Lunar's enum is `CONSTRUCTOR, INITIALIZED, OPTIONS_INITIALIZED,
/// CHILDREN_INITIALIZED, LOADING_CONFIG, LOADED_CONFIG, COMPLETE`. The port
/// collapses the three registration states into the stages the registry
/// actually drives: config, managers, complete.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum LoadState {
    /// Built but not driven yet.
    #[default]
    Constructor,
    /// Reading persisted config.
    Config,
    /// Wiring services and event subscriptions.
    Managers,
    /// Fully loaded.
    Complete,
    /// A stage failed; the reason is kept for the log and the UI.
    Failed { reason: String },
}

impl LoadState {
    /// The next stage, or `None` at a terminal state.
    pub fn next(&self) -> Option<LoadState> {
        match self {
            LoadState::Constructor => Some(LoadState::Config),
            LoadState::Config => Some(LoadState::Managers),
            LoadState::Managers => Some(LoadState::Complete),
            LoadState::Complete | LoadState::Failed { .. } => None,
        }
    }

    /// Whether no further transition is possible.
    pub fn is_terminal(&self) -> bool {
        matches!(self, LoadState::Complete | LoadState::Failed { .. })
    }

    /// The failure reason, when this state is [`LoadState::Failed`].
    pub fn failure_reason(&self) -> Option<&str> {
        match self {
            LoadState::Failed { reason } => Some(reason),
            _ => None,
        }
    }
}

impl fmt::Display for LoadState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LoadState::Constructor => f.write_str("constructor"),
            LoadState::Config => f.write_str("config"),
            LoadState::Managers => f.write_str("managers"),
            LoadState::Complete => f.write_str("complete"),
            LoadState::Failed { reason } => write!(f, "failed: {reason}"),
        }
    }
}

/// Feature category, mirroring Lunar's mod families.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ModuleCategory {
    Hud,
    Render,
    Combat,
    Movement,
    Player,
    Misc,
    Skyblock,
    #[default]
    General,
}

impl fmt::Display for ModuleCategory {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let name = match self {
            ModuleCategory::Hud => "hud",
            ModuleCategory::Render => "render",
            ModuleCategory::Combat => "combat",
            ModuleCategory::Movement => "movement",
            ModuleCategory::Player => "player",
            ModuleCategory::Misc => "misc",
            ModuleCategory::Skyblock => "skyblock",
            ModuleCategory::General => "general",
        };
        f.write_str(name)
    }
}

/// The mutable state every module owns: the enabled flag and the load state.
///
/// The registry is the only writer of the enabled flag
/// ([`crate::ModuleRegistry::set_enabled`]) and of the load state
/// ([`crate::ModuleRegistry::advance`]); modules read it through
/// [`Module::enabled`] and [`Module::load_state`].
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModuleState {
    enabled: bool,
    load_state: LoadState,
}

impl ModuleState {
    /// A state at [`LoadState::Constructor`] with the given enabled flag.
    pub fn new(enabled: bool) -> Self {
        Self {
            enabled,
            load_state: LoadState::Constructor,
        }
    }

    /// Whether the module is enabled.
    pub fn enabled(&self) -> bool {
        self.enabled
    }

    /// Current lifecycle state.
    pub fn load_state(&self) -> &LoadState {
        &self.load_state
    }

    pub(crate) fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    pub(crate) fn set_load_state(&mut self, load_state: LoadState) {
        self.load_state = load_state;
    }
}

/// Everything that can go wrong in a module or the registry.
#[derive(Debug)]
pub enum ModuleError {
    /// Two modules were registered with the same id.
    DuplicateId(&'static str),
    /// No module is registered under this id.
    UnknownId(String),
    /// The module is already complete or failed.
    InvalidTransition { id: &'static str, from: LoadState },
    /// A lifecycle hook failed; the module is now [`LoadState::Failed`].
    Lifecycle { id: &'static str, reason: String },
    /// The config document had the wrong JSON shape.
    ConfigShape { expected: &'static str },
    /// A module's JSON hook failed.
    Config(serde_json::Error),
}

impl fmt::Display for ModuleError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ModuleError::DuplicateId(id) => write!(f, "duplicate module id {id}"),
            ModuleError::UnknownId(id) => write!(f, "unknown module id {id}"),
            ModuleError::InvalidTransition { id, from } => {
                write!(f, "module {id} cannot advance from {from}")
            }
            ModuleError::Lifecycle { id, reason } => {
                write!(f, "module {id} lifecycle failed: {reason}")
            }
            ModuleError::ConfigShape { expected } => {
                write!(f, "config must be {expected}")
            }
            ModuleError::Config(error) => write!(f, "config error: {error}"),
        }
    }
}

impl std::error::Error for ModuleError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            ModuleError::Config(error) => Some(error),
            _ => None,
        }
    }
}

impl From<serde_json::Error> for ModuleError {
    fn from(error: serde_json::Error) -> Self {
        ModuleError::Config(error)
    }
}

/// One client feature.
///
/// A module owns its [`ModuleState`]; the registry drives the state and calls
/// the hooks. Default method bodies make a bare module just two methods
/// (`id` and `state`/`state_mut`).
pub trait Module: Send {
    /// Stable id, e.g. `"FPS"`. It is also the JSON config key.
    fn id(&self) -> &'static str;

    /// Display name. Defaults to the id.
    fn name(&self) -> &str {
        self.id()
    }

    /// Feature family, for menu grouping.
    fn category(&self) -> ModuleCategory {
        ModuleCategory::General
    }

    /// Enabled when the registry first registers the module.
    fn default_enabled(&self) -> bool {
        false
    }

    /// The module's state.
    fn state(&self) -> &ModuleState;

    /// Mutable state, used by the registry.
    fn state_mut(&mut self) -> &mut ModuleState;

    /// Current lifecycle state.
    fn load_state(&self) -> LoadState {
        self.state().load_state().clone()
    }

    /// Whether the module is enabled.
    fn enabled(&self) -> bool {
        self.state().enabled()
    }

    /// Called by [`crate::ModuleRegistry::set_enabled`] before the flag flips.
    /// An error leaves the module disabled and propagates.
    fn on_enable(&mut self, _ctx: &mut ModuleContext<'_>) -> Result<(), ModuleError> {
        Ok(())
    }

    /// Called by [`crate::ModuleRegistry::set_enabled`] before the flag flips.
    /// An error leaves the module enabled and propagates.
    fn on_disable(&mut self, _ctx: &mut ModuleContext<'_>) -> Result<(), ModuleError> {
        Ok(())
    }

    /// Called by [`crate::ModuleRegistry::advance`] with the stage being entered.
    /// An error moves the module to [`LoadState::Failed`].
    fn on_lifecycle(
        &mut self,
        _next: LoadState,
        _ctx: &mut ModuleContext<'_>,
    ) -> Result<(), ModuleError> {
        Ok(())
    }

    /// This module's slice of the config document.
    fn save_config(&self) -> Value {
        Value::Null
    }

    /// Restores this module's slice of the config document.
    fn load_config(
        &mut self,
        _config: &Value,
        _ctx: &mut ModuleContext<'_>,
    ) -> Result<(), ModuleError> {
        Ok(())
    }
}
