//! Public-API tests for the module framework: duplicate detection, the single
//! enable path, lifecycle transitions, context services/options and JSON config.

use std::sync::{Arc, Mutex};

use ojbs_core::event_bus::{Event, EventBus};
use ojbs_modules::{
    ConfigLoadReport, LoadState, Module, ModuleCategory, ModuleContext, ModuleError,
    ModuleRegistry, ModuleState, OptionStore, Services,
};
use serde_json::{json, Value};

#[derive(Default)]
struct HookLog {
    enables: usize,
    disables: usize,
    lifecycle: Vec<LoadState>,
}

struct TestModule {
    id: &'static str,
    category: ModuleCategory,
    default_enabled: bool,
    state: ModuleState,
    config: Value,
    hooks: Arc<Mutex<HookLog>>,
    fail_enable: bool,
    fail_lifecycle_at: Option<LoadState>,
}

impl TestModule {
    fn new(id: &'static str, hooks: &Arc<Mutex<HookLog>>) -> Self {
        Self {
            id,
            category: ModuleCategory::General,
            default_enabled: false,
            state: ModuleState::default(),
            config: Value::Null,
            hooks: Arc::clone(hooks),
            fail_enable: false,
            fail_lifecycle_at: None,
        }
    }

    fn with_category(mut self, category: ModuleCategory) -> Self {
        self.category = category;
        self
    }

    fn with_default_enabled(mut self, enabled: bool) -> Self {
        self.default_enabled = enabled;
        self
    }

    fn with_config(mut self, config: Value) -> Self {
        self.config = config;
        self
    }

    fn failing_enable(mut self) -> Self {
        self.fail_enable = true;
        self
    }

    fn failing_lifecycle_at(mut self, state: LoadState) -> Self {
        self.fail_lifecycle_at = Some(state);
        self
    }
}

impl Module for TestModule {
    fn id(&self) -> &'static str {
        self.id
    }

    fn category(&self) -> ModuleCategory {
        self.category
    }

    fn default_enabled(&self) -> bool {
        self.default_enabled
    }

    fn state(&self) -> &ModuleState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ModuleState {
        &mut self.state
    }

    fn on_enable(&mut self, ctx: &mut ModuleContext<'_>) -> Result<(), ModuleError> {
        if self.fail_enable {
            return Err(ModuleError::ConfigShape {
                expected: "a module that can enable",
            });
        }
        self.hooks.lock().unwrap().enables += 1;
        if let Some(counter) = ctx.service::<Counter>() {
            ctx.options.set(format!("{}.counter", self.id), counter.0);
        }
        Ok(())
    }

    fn on_disable(&mut self, _ctx: &mut ModuleContext<'_>) -> Result<(), ModuleError> {
        self.hooks.lock().unwrap().disables += 1;
        Ok(())
    }

    fn on_lifecycle(
        &mut self,
        next: LoadState,
        _ctx: &mut ModuleContext<'_>,
    ) -> Result<(), ModuleError> {
        self.hooks.lock().unwrap().lifecycle.push(next.clone());
        if self.fail_lifecycle_at.as_ref() == Some(&next) {
            return Err(ModuleError::ConfigShape {
                expected: "a lifecycle stage that succeeds",
            });
        }
        Ok(())
    }

    fn save_config(&self) -> Value {
        self.config.clone()
    }

    fn load_config(
        &mut self,
        config: &Value,
        _ctx: &mut ModuleContext<'_>,
    ) -> Result<(), ModuleError> {
        self.config = config.clone();
        Ok(())
    }
}

struct Counter(u64);

fn hooks() -> Arc<Mutex<HookLog>> {
    Arc::new(Mutex::new(HookLog::default()))
}

#[test]
fn register_rejects_duplicate_ids() {
    let hooks = hooks();
    let mut registry = ModuleRegistry::default();
    registry
        .register(Box::new(TestModule::new("ALPHA", &hooks)))
        .unwrap();
    let error = registry
        .register(Box::new(TestModule::new("ALPHA", &hooks)))
        .unwrap_err();
    assert!(matches!(error, ModuleError::DuplicateId("ALPHA")));
    assert_eq!(registry.len(), 1);
    assert!(!registry.is_empty());
}

#[test]
fn registration_applies_default_enabled_and_lookup_filters_category() {
    let hooks = hooks();
    let mut registry = ModuleRegistry::default();
    registry
        .register(Box::new(
            TestModule::new("HUD_ON", &hooks)
                .with_category(ModuleCategory::Hud)
                .with_default_enabled(true),
        ))
        .unwrap();
    registry
        .register(Box::new(
            TestModule::new("MISC_OFF", &hooks).with_category(ModuleCategory::Misc),
        ))
        .unwrap();

    assert!(registry.get("HUD_ON").unwrap().enabled());
    assert!(!registry.get("MISC_OFF").unwrap().enabled());
    assert!(registry.get("nope").is_none());
    assert!(registry.contains("HUD_ON"));

    let hud: Vec<&str> = registry
        .iter_category(ModuleCategory::Hud)
        .map(|module| module.id())
        .collect();
    assert_eq!(hud, ["HUD_ON"]);
    assert_eq!(registry.iter().count(), 2);
}

#[test]
fn set_enabled_is_the_single_path_and_noops_on_same_value() {
    let hooks = hooks();
    let mut registry = ModuleRegistry::default();
    registry
        .register(Box::new(TestModule::new("ALPHA", &hooks)))
        .unwrap();

    let services = Services::default();
    let mut options = OptionStore::default();
    {
        let mut ctx = ModuleContext::new(&services, &mut options);
        assert!(registry.set_enabled("ALPHA", true, &mut ctx).unwrap());
        assert!(registry.get("ALPHA").unwrap().enabled());
        assert!(!registry.set_enabled("ALPHA", true, &mut ctx).unwrap());
        assert!(registry.set_enabled("ALPHA", false, &mut ctx).unwrap());
        assert!(!registry.get("ALPHA").unwrap().enabled());
        assert!(matches!(
            registry.set_enabled("NOPE", true, &mut ctx).unwrap_err(),
            ModuleError::UnknownId(_)
        ));
    }

    let log = hooks.lock().unwrap();
    assert_eq!(log.enables, 1);
    assert_eq!(log.disables, 1);
}

#[test]
fn failed_enable_hook_leaves_the_module_disabled() {
    let hooks = hooks();
    let mut registry = ModuleRegistry::default();
    registry
        .register(Box::new(
            TestModule::new("BAD", &hooks).failing_enable(),
        ))
        .unwrap();

    let services = Services::default();
    let mut options = OptionStore::default();
    let mut ctx = ModuleContext::new(&services, &mut options);
    assert!(registry.set_enabled("BAD", true, &mut ctx).is_err());
    assert!(!registry.get("BAD").unwrap().enabled());
    assert_eq!(hooks.lock().unwrap().enables, 0);
    // Still retryable: the state never flipped.
    assert!(registry.set_enabled("BAD", true, &mut ctx).is_err());
}

#[test]
fn lifecycle_advances_in_order_then_stops() {
    let hooks = hooks();
    let mut registry = ModuleRegistry::default();
    registry
        .register(Box::new(TestModule::new("ALPHA", &hooks)))
        .unwrap();

    assert_eq!(
        registry.get("ALPHA").unwrap().load_state(),
        LoadState::Constructor
    );

    let services = Services::default();
    let mut options = OptionStore::default();
    let mut ctx = ModuleContext::new(&services, &mut options);
    assert_eq!(
        registry.advance("ALPHA", &mut ctx).unwrap(),
        LoadState::Config
    );
    assert_eq!(
        registry.advance("ALPHA", &mut ctx).unwrap(),
        LoadState::Managers
    );
    assert_eq!(
        registry.advance("ALPHA", &mut ctx).unwrap(),
        LoadState::Complete
    );
    let error = registry.advance("ALPHA", &mut ctx).unwrap_err();
    assert!(matches!(
        error,
        ModuleError::InvalidTransition {
            from: LoadState::Complete,
            ..
        }
    ));

    assert_eq!(
        hooks.lock().unwrap().lifecycle,
        [LoadState::Config, LoadState::Managers, LoadState::Complete]
    );
}

#[test]
fn lifecycle_failure_marks_the_module_failed() {
    let hooks = hooks();
    let mut registry = ModuleRegistry::default();
    registry
        .register(Box::new(
            TestModule::new("BAD", &hooks).failing_lifecycle_at(LoadState::Managers),
        ))
        .unwrap();

    let services = Services::default();
    let mut options = OptionStore::default();
    let mut ctx = ModuleContext::new(&services, &mut options);
    registry.advance("BAD", &mut ctx).unwrap();
    let error = registry.advance("BAD", &mut ctx).unwrap_err();
    assert!(matches!(error, ModuleError::Lifecycle { .. }));

    let state = registry.get("BAD").unwrap().load_state();
    assert!(matches!(&state, LoadState::Failed { reason } if reason.contains("lifecycle stage")));
    assert!(state.is_terminal());
    assert!(registry.advance("BAD", &mut ctx).is_err());
}

#[test]
fn advance_all_reaches_complete() {
    let hooks = hooks();
    let mut registry = ModuleRegistry::default();
    registry
        .register(Box::new(TestModule::new("A", &hooks)))
        .unwrap();
    registry
        .register(Box::new(TestModule::new("B", &hooks)))
        .unwrap();
    let services = Services::default();
    let mut options = OptionStore::default();
    let mut ctx = ModuleContext::new(&services, &mut options);
    registry.advance_all(&mut ctx).unwrap();
    for module in registry.iter() {
        assert_eq!(module.load_state(), LoadState::Complete);
    }
}

#[test]
fn config_round_trips_per_module() {
    let hooks = hooks();
    let saved = {
        let mut registry = ModuleRegistry::default();
        registry
            .register(Box::new(
                TestModule::new("ALPHA", &hooks).with_config(json!({"speed": 3, "label": "a"})),
            ))
            .unwrap();
        registry
            .register(Box::new(
                TestModule::new("BETA", &hooks).with_config(json!({"on": true})),
            ))
            .unwrap();
        registry.save_config()
    };
    assert_eq!(
        saved,
        json!({"ALPHA": {"speed": 3, "label": "a"}, "BETA": {"on": true}})
    );
    // The document is plain serde JSON: text round-trip before loading it.
    let text = serde_json::to_string(&saved).unwrap();
    let saved: Value = serde_json::from_str(&text).unwrap();

    let mut loaded = ModuleRegistry::default();
    loaded
        .register(Box::new(TestModule::new("ALPHA", &hooks)))
        .unwrap();
    loaded
        .register(Box::new(TestModule::new("BETA", &hooks)))
        .unwrap();

    let services = Services::default();
    let mut options = OptionStore::default();
    let mut ctx = ModuleContext::new(&services, &mut options);
    let report = loaded.load_config(&saved, &mut ctx).unwrap();
    assert_eq!(
        report,
        ConfigLoadReport {
            loaded: 2,
            absent: 0,
            skipped: 0
        }
    );
    assert_eq!(loaded.save_config(), saved);

    let mut with_extra = saved.clone();
    with_extra["GAMMA"] = json!({"ignored": true});
    let report = loaded.load_config(&with_extra, &mut ctx).unwrap();
    assert_eq!(report.loaded, 2);
    assert_eq!(report.skipped, 1);

    let error = loaded.load_config(&json!([]), &mut ctx).unwrap_err();
    assert!(matches!(error, ModuleError::ConfigShape { .. }));
}

#[test]
fn context_carries_services_and_options() {
    let hooks = hooks();
    let mut registry = ModuleRegistry::default();
    registry
        .register(Box::new(TestModule::new("ALPHA", &hooks)))
        .unwrap();

    let mut services = Services::default();
    services.insert(Counter(7));
    let mut options = OptionStore::default();
    {
        let mut ctx = ModuleContext::new(&services, &mut options);
        registry.set_enabled("ALPHA", true, &mut ctx).unwrap();
    }

    assert_eq!(services.get::<Counter>().unwrap().0, 7);
    assert_eq!(
        options.get_as::<u64>("ALPHA.counter").unwrap(),
        Some(7)
    );
    let json = options.to_json();
    assert_eq!(json, json!({"ALPHA.counter": 7}));
    assert_eq!(OptionStore::from_json(&json).unwrap(), options);
}

#[derive(Debug)]
struct Ping;
impl Event for Ping {}

struct Subscriber {
    state: ModuleState,
    seen: Arc<Mutex<Vec<&'static str>>>,
}

impl Module for Subscriber {
    fn id(&self) -> &'static str {
        "SUBSCRIBER"
    }

    fn state(&self) -> &ModuleState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ModuleState {
        &mut self.state
    }

    fn on_enable(&mut self, ctx: &mut ModuleContext<'_>) -> Result<(), ModuleError> {
        let bus = ctx.service::<EventBus>().ok_or(ModuleError::ConfigShape {
            expected: "an EventBus service",
        })?;
        let seen = Arc::clone(&self.seen);
        bus.subscribe::<Ping>(move |_| {
            seen.lock().unwrap().push("ping");
            Ok(())
        });
        Ok(())
    }
}

#[test]
fn enable_hook_can_subscribe_through_services() {
    let seen = Arc::new(Mutex::new(Vec::new()));
    let mut services = Services::default();
    services.insert(EventBus::new());
    let mut options = OptionStore::default();
    let mut registry = ModuleRegistry::default();
    registry
        .register(Box::new(Subscriber {
            state: ModuleState::default(),
            seen: Arc::clone(&seen),
        }))
        .unwrap();
    {
        let mut ctx = ModuleContext::new(&services, &mut options);
        registry.set_enabled("SUBSCRIBER", true, &mut ctx).unwrap();
    }
    services.get::<EventBus>().unwrap().post(Ping);
    assert_eq!(*seen.lock().unwrap(), ["ping"]);
}
