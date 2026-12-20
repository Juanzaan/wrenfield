//! `lunarInternalInvoke` parsing and `lunarInternalAccept` response building.
//!
//! JS -> Java (research/131 section 1.6, research/134 sections 1.2-1.4):
//!
//! - in-game shim: `window.lunar.requestPayload(name, arg)` becomes
//!   `lunarInternalInvoke("requestPayload", name, arg)`;
//! - standalone main-menu shim: it becomes `lunarInternalInvoke(name, "provide", arg)`;
//! - provider callbacks: `lunarInternalInvoke(<provider>, <method>, ...args)`;
//! - top-level routines: `lunarInternalInvoke(<routine>, ...args)`.
//!
//! All arguments arrive as strings; the `FunctionBus` converts them to the declared
//! parameter types (134 section 9). This model keeps them as strings and validates the
//! shape - count and size caps, required provider/method/route names - so a malformed
//! call fails closed before it reaches a provider.
//!
//! Java -> JS is [`lunar_internal_accept`]: the event name plus the JSON string for
//! `window.lunarInternalAccept(name, json)`.

use std::fmt;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::events::{AcceptError, PushEvent, RouteState};
use super::registry::{PayloadRegistry, RegistryError};

/// Hard ceiling on arguments in one invoke.
pub const MAX_INVOKE_ARGS: usize = 32;
/// Hard ceiling on one argument string, counted in chars.
pub const MAX_ARG_CHARS: usize = 64 * 1024;

/// Top-level routines on the function bus (134 section 6 / research/131 section 1.2).
///
/// `requestPayload` and `unregisterPayload` are also bus entries but are parsed into
/// their own [`ProviderRequest`] variants.
pub const ROUTINES: &[&str] = &[
    "setActiveRoute",
    "setActiveOverlay",
    "hideOverlay",
    "onClick",
    "openUri",
    "copyToClipboard",
    "getClipboardString",
    "playClickSound",
    "setAllowKeybinds",
    "setPickingColor",
    "setScreen",
    "setToastsVisible",
    "invoke",
    "escape",
];

/// Every provider bridge name in the WebOSR catalog (134 section 2/6).
///
/// Sub-providers are separate wire names (`waypointMap`, `rewindTimeline`, ...), exactly
/// as the JS singleton exposes them.
pub const PROVIDERS: &[&str] = &[
    "accounts",
    "alerts",
    "analytics",
    "assetsClient",
    "badges",
    "blogPosts",
    "chatEmoji",
    "colors",
    "conversations",
    "cosmetics",
    "cosmeticPreview",
    "emotes",
    "friends",
    "homeButtons",
    "homeNavigation",
    "homeRadio",
    "homeTheme",
    "hostedWorlds",
    "language",
    "lunarPlus",
    "markers",
    "metadata",
    "mods",
    "notification",
    "outfits",
    "player",
    "profileImport",
    "profileShare",
    "profiles",
    "profitTracker",
    "promotion",
    "rewind",
    "rewindCreateProject",
    "rewindDev",
    "rewindEffects",
    "rewindExport",
    "rewindInteraction",
    "rewindMedia",
    "rewindPacks",
    "rewindProperties",
    "rewindsList",
    "rewindTimeline",
    "rewindTimelinesList",
    "savedSkins",
    "screenshotUpload",
    "serverDiscovery",
    "serverPing",
    "settings",
    "shaderEditor",
    "skyblock",
    "socialMedia",
    "spiritLeap",
    "sprays",
    "store",
    "styngr",
    "uiState",
    "waypointGroup",
    "waypointGroupImportExport",
    "waypointImportExport",
    "waypointMap",
    "waypointModImport",
    "waypoints",
    "waypointSort",
    "waypointUtility",
];

/// True when `name` is a catalogued provider.
pub fn is_provider(name: &str) -> bool {
    PROVIDERS.contains(&name)
}

/// True when `name` is a top-level routine.
pub fn is_routine(name: &str) -> bool {
    ROUTINES.contains(&name)
}

/// The raw `lunarInternalInvoke(name, args)` message as JSON.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InvokeMessage {
    pub name: String,
    #[serde(default)]
    pub args: Vec<String>,
}

impl InvokeMessage {
    pub fn new(name: impl Into<String>, args: Vec<String>) -> Self {
        Self { name: name.into(), args }
    }

    /// Parse `{"name": "...", "args": ["...", ...]}`.
    pub fn from_json(json: &str) -> Result<Self, BridgeError> {
        let message: InvokeMessage = serde_json::from_str(json)
            .map_err(|e| BridgeError::MalformedJson(e.to_string()))?;
        validate_args(&message.args)?;
        Ok(message)
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string(self).unwrap_or_else(|_| "{}".to_string())
    }

    /// Resolve this message into a typed request.
    pub fn parse(&self) -> Result<ProviderRequest, BridgeError> {
        parse_invoke(&self.name, &self.args)
    }
}

/// A typed `lunarInternalInvoke` request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProviderRequest {
    /// In-game shim: `("requestPayload", provider, argument?)`.
    RequestPayload { provider: String, argument: String },
    /// `("unregisterPayload", provider)`.
    UnregisterPayload { provider: String },
    /// Main-menu shim: `(provider, "provide", argument?)`.
    Provide { provider: String, argument: String },
    /// Provider callback: `(provider, method, ...args)`.
    Call { provider: String, method: String, args: Vec<String> },
    /// Top-level bus routine: `(routine, ...args)`.
    Routine { name: String, args: Vec<String> },
}

impl ProviderRequest {
    pub fn parse(name: &str, args: &[String]) -> Result<Self, BridgeError> {
        parse_invoke(name, args)
    }

    /// The provider or routine this request targets.
    pub fn target(&self) -> &str {
        match self {
            ProviderRequest::RequestPayload { provider, .. }
            | ProviderRequest::UnregisterPayload { provider }
            | ProviderRequest::Provide { provider, .. }
            | ProviderRequest::Call { provider, .. } => provider,
            ProviderRequest::Routine { name, .. } => name,
        }
    }
}

/// Parse `(name, args)` into a [`ProviderRequest`].
pub fn parse_invoke(name: &str, args: &[String]) -> Result<ProviderRequest, BridgeError> {
    validate_args(args)?;
    match name {
        "requestPayload" => {
            let provider = required_arg(args, 0, name, "provider")?;
            Ok(ProviderRequest::RequestPayload {
                provider: provider.to_string(),
                argument: args.get(1).cloned().unwrap_or_default(),
            })
        }
        "unregisterPayload" => {
            let provider = required_arg(args, 0, name, "provider")?;
            Ok(ProviderRequest::UnregisterPayload { provider: provider.to_string() })
        }
        _ if is_provider(name) => {
            if args.first().map(String::as_str) == Some("provide") {
                return Ok(ProviderRequest::Provide {
                    provider: name.to_string(),
                    argument: args.get(1).cloned().unwrap_or_default(),
                });
            }
            let method = required_arg(args, 0, name, "method")?;
            Ok(ProviderRequest::Call {
                provider: name.to_string(),
                method: method.to_string(),
                args: args[1..].to_vec(),
            })
        }
        _ if is_routine(name) => {
            Ok(ProviderRequest::Routine { name: name.to_string(), args: args.to_vec() })
        }
        _ => Err(BridgeError::UnknownTarget(name.to_string())),
    }
}

fn validate_args(args: &[String]) -> Result<(), BridgeError> {
    if args.len() > MAX_INVOKE_ARGS {
        return Err(BridgeError::TooManyArgs { count: args.len(), max: MAX_INVOKE_ARGS });
    }
    for (index, argument) in args.iter().enumerate() {
        let chars = argument.chars().count();
        if chars > MAX_ARG_CHARS {
            return Err(BridgeError::ArgumentTooLong { index, chars, max: MAX_ARG_CHARS });
        }
    }
    Ok(())
}

fn required_arg<'a>(
    args: &'a [String],
    index: usize,
    target: &str,
    argument: &'static str,
) -> Result<&'a str, BridgeError> {
    match args.get(index) {
        Some(value) if !value.is_empty() => Ok(value),
        _ => Err(BridgeError::MissingArgument { target: target.to_string(), argument }),
    }
}

/// Why an invoke or accept could not be modelled.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BridgeError {
    MalformedJson(String),
    TooManyArgs { count: usize, max: usize },
    ArgumentTooLong { index: usize, chars: usize, max: usize },
    MissingArgument { target: String, argument: &'static str },
    UnknownTarget(String),
    UnknownProvider(String),
    TooManyProviders,
    UnknownAcceptEvent(String),
    AcceptShape(String),
}

impl fmt::Display for BridgeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            BridgeError::MalformedJson(message) => write!(f, "malformed JSON: {message}"),
            BridgeError::TooManyArgs { count, max } => {
                write!(f, "{count} arguments exceeds the cap of {max}")
            }
            BridgeError::ArgumentTooLong { index, chars, max } => {
                write!(f, "argument {index} is {chars} chars, cap is {max}")
            }
            BridgeError::MissingArgument { target, argument } => {
                write!(f, "`{target}` is missing required argument `{argument}`")
            }
            BridgeError::UnknownTarget(name) => write!(f, "unknown invoke target: {name}"),
            BridgeError::UnknownProvider(name) => write!(f, "unknown provider: {name}"),
            BridgeError::TooManyProviders => write!(f, "provider cap reached"),
            BridgeError::UnknownAcceptEvent(name) => write!(f, "unknown accept event: {name}"),
            BridgeError::AcceptShape(message) => write!(f, "bad accept payload: {message}"),
        }
    }
}

impl std::error::Error for BridgeError {}

impl From<RegistryError> for BridgeError {
    fn from(error: RegistryError) -> Self {
        match error {
            RegistryError::UnknownProvider(name) => BridgeError::UnknownProvider(name),
            RegistryError::TooManyProviders => BridgeError::TooManyProviders,
        }
    }
}

impl From<AcceptError> for BridgeError {
    fn from(error: AcceptError) -> Self {
        match error {
            AcceptError::UnknownEvent(name) => BridgeError::UnknownAcceptEvent(name),
            AcceptError::Shape(message) => BridgeError::AcceptShape(message),
        }
    }
}

/// One `lunarInternalAccept(name, json)` call, built from a [`PushEvent`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AcceptResponse {
    pub event: String,
    pub json: String,
}

impl AcceptResponse {
    pub fn from_event(event: &PushEvent) -> Self {
        Self { event: event.event_name(), json: event.payload_json() }
    }

    /// The JS expression the host evaluates, e.g.
    /// `lunarInternalAccept("route", {"route":"/home",...})`.
    pub fn js_call(&self) -> String {
        let name = serde_json::to_string(&self.event)
            .unwrap_or_else(|_| "\"\"".to_string());
        format!("lunarInternalAccept({name}, {})", self.json)
    }
}

/// Build the accept response for one push event.
pub fn lunar_internal_accept(event: &PushEvent) -> AcceptResponse {
    AcceptResponse::from_event(event)
}

/// What an invoke produced for the JS promise.
#[derive(Debug, Clone, PartialEq)]
pub enum InvokeReply {
    /// The provider JSON; resolved into the promise.
    Payload(Value),
    /// Nothing to return (void callback or routine).
    Empty,
    /// `unregisterPayload` removed the provider.
    Unregistered,
}

impl InvokeReply {
    pub fn payload(&self) -> Option<&Value> {
        match self {
            InvokeReply::Payload(value) => Some(value),
            _ => None,
        }
    }

    pub fn into_payload(self) -> Option<Value> {
        match self {
            InvokeReply::Payload(value) => Some(value),
            _ => None,
        }
    }

    /// The JSON string the host resolves the promise with, if any.
    pub fn json(&self) -> Option<String> {
        self.payload().map(Value::to_string)
    }
}

/// Registry plus invoke dispatch and accept queueing.
#[derive(Debug, Default)]
pub struct Bridge {
    registry: PayloadRegistry,
}

impl Bridge {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_registry(registry: PayloadRegistry) -> Self {
        Self { registry }
    }

    pub fn registry(&self) -> &PayloadRegistry {
        &self.registry
    }

    pub fn registry_mut(&mut self) -> &mut PayloadRegistry {
        &mut self.registry
    }

    pub fn register<F>(
        &mut self,
        name: impl Into<String>,
        provider: F,
    ) -> Result<(), BridgeError>
    where
        F: Fn(&str) -> Value + Send + Sync + 'static,
    {
        self.registry.register(name, provider).map_err(BridgeError::from)
    }

    pub fn register_value(
        &mut self,
        name: impl Into<String>,
        value: Value,
    ) -> Result<(), BridgeError> {
        self.registry.register_value(name, value).map_err(BridgeError::from)
    }

    /// Parse and dispatch one `(name, args)` pair.
    pub fn invoke(&mut self, name: &str, args: &[String]) -> Result<InvokeReply, BridgeError> {
        self.dispatch(parse_invoke(name, args)?)
    }

    pub fn invoke_message(
        &mut self,
        message: &InvokeMessage,
    ) -> Result<InvokeReply, BridgeError> {
        self.dispatch(message.parse()?)
    }

    pub fn invoke_json(&mut self, json: &str) -> Result<InvokeReply, BridgeError> {
        let message = InvokeMessage::from_json(json)?;
        self.invoke_message(&message)
    }

    /// Dispatch an already parsed request.
    pub fn dispatch(
        &mut self,
        request: ProviderRequest,
    ) -> Result<InvokeReply, BridgeError> {
        match request {
            ProviderRequest::RequestPayload { provider, argument }
            | ProviderRequest::Provide { provider, argument } => Ok(InvokeReply::Payload(
                self.registry.request_with(&provider, &argument)?,
            )),
            ProviderRequest::UnregisterPayload { provider } => {
                self.registry.unregister(&provider);
                Ok(InvokeReply::Unregistered)
            }
            // Provider callbacks are handled by the host's callback side; the bridge
            // model only carries the parsed call.
            ProviderRequest::Call { .. } => Ok(InvokeReply::Empty),
            ProviderRequest::Routine { name, args } => self.dispatch_routine(&name, &args),
        }
    }

    /// Routines that change host state enqueue the matching accept event:
    /// `setActiveRoute` -> `route`, `setActiveOverlay` -> `overlay(state:true)`,
    /// `hideOverlay` -> `overlay(state:false)`. `[INFERRED]` from the route/overlay push
    /// model in research/134 section 1.5.
    fn dispatch_routine(
        &mut self,
        name: &str,
        args: &[String],
    ) -> Result<InvokeReply, BridgeError> {
        match name {
            "setActiveRoute" => {
                let route = required_arg(args, 0, name, "route")?.to_string();
                let state = match args.get(1) {
                    Some(raw) if !raw.is_empty() => serde_json::from_str::<RouteState>(raw)
                        .map_err(|e| {
                            BridgeError::MalformedJson(format!("setActiveRoute state: {e}"))
                        })?,
                    _ => RouteState::default(),
                };
                self.registry.push(PushEvent::route(route, state));
                Ok(InvokeReply::Empty)
            }
            "setActiveOverlay" => {
                let overlay = required_arg(args, 0, name, "overlay")?.to_string();
                let params = match args.get(1) {
                    Some(raw) if !raw.is_empty() => parse_json_argument(raw)?,
                    _ => Value::Null,
                };
                self.registry.push(PushEvent::overlay(overlay, params, true));
                Ok(InvokeReply::Empty)
            }
            "hideOverlay" => {
                let overlay = required_arg(args, 0, name, "overlay")?.to_string();
                self.registry.push(PushEvent::overlay(overlay, Value::Null, false));
                Ok(InvokeReply::Empty)
            }
            _ => Ok(InvokeReply::Empty),
        }
    }

    /// Parse a `lunarInternalAccept(name, payload)` pair and queue it.
    pub fn accept(
        &mut self,
        name: &str,
        payload: Value,
    ) -> Result<PushEvent, BridgeError> {
        Ok(self.registry.push_accept(name, payload)?)
    }

    pub fn accept_event(&mut self, event: PushEvent) {
        self.registry.push(event);
    }

    pub fn pushes(&self) -> impl Iterator<Item = &PushEvent> + '_ {
        self.registry.pushes()
    }

    pub fn drain_pushes(&mut self) -> Vec<PushEvent> {
        self.registry.drain_pushes()
    }
}

fn parse_json_argument(raw: &str) -> Result<Value, BridgeError> {
    serde_json::from_str(raw).map_err(|e| BridgeError::MalformedJson(e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn args(values: &[&str]) -> Vec<String> {
        values.iter().map(|value| value.to_string()).collect()
    }

    #[test]
    fn parses_request_payload_in_both_shims() {
        // In-game shim: lunarInternalInvoke("requestPayload", name, argument).
        assert_eq!(
            parse_invoke("requestPayload", &args(&["metadata", ""])).unwrap(),
            ProviderRequest::RequestPayload {
                provider: "metadata".into(),
                argument: String::new()
            }
        );
        assert_eq!(
            parse_invoke("requestPayload", &args(&["waypoints", "world"])).unwrap(),
            ProviderRequest::RequestPayload {
                provider: "waypoints".into(),
                argument: "world".into()
            }
        );
        // Argument is optional.
        assert_eq!(
            parse_invoke("requestPayload", &args(&["mods"])).unwrap(),
            ProviderRequest::RequestPayload {
                provider: "mods".into(),
                argument: String::new()
            }
        );
        // Standalone main-menu shim: lunarInternalInvoke(name, "provide", argument).
        assert_eq!(
            parse_invoke("metadata", &args(&["provide", ""])).unwrap(),
            ProviderRequest::Provide {
                provider: "metadata".into(),
                argument: String::new()
            }
        );
        assert_eq!(
            parse_invoke("homeTheme", &args(&["provide", "wrapped"])).unwrap(),
            ProviderRequest::Provide {
                provider: "homeTheme".into(),
                argument: "wrapped".into()
            }
        );
        assert_eq!(
            parse_invoke("unregisterPayload", &args(&["metadata"])).unwrap(),
            ProviderRequest::UnregisterPayload { provider: "metadata".into() }
        );
    }

    #[test]
    fn parses_provider_callbacks_and_routines() {
        assert_eq!(
            parse_invoke("settings", &args(&["update", "mods.fps", "enabled", "true"]))
                .unwrap(),
            ProviderRequest::Call {
                provider: "settings".into(),
                method: "update".into(),
                args: args(&["mods.fps", "enabled", "true"])
            }
        );
        assert_eq!(
            parse_invoke("colors", &args(&["add", "#ff0000"])).unwrap(),
            ProviderRequest::Call {
                provider: "colors".into(),
                method: "add".into(),
                args: args(&["#ff0000"])
            }
        );
        assert_eq!(
            parse_invoke("setActiveRoute", &args(&["/home", "{\"isMainMenu\":true}"]))
                .unwrap(),
            ProviderRequest::Routine {
                name: "setActiveRoute".into(),
                args: args(&["/home", "{\"isMainMenu\":true}"])
            }
        );
        assert_eq!(
            parse_invoke("openUri", &args(&["https://lunarclient.com", "EXTERNAL"]))
                .unwrap(),
            ProviderRequest::Routine {
                name: "openUri".into(),
                args: args(&["https://lunarclient.com", "EXTERNAL"])
            }
        );
        assert_eq!(
            parse_invoke("escape", &[]).unwrap(),
            ProviderRequest::Routine { name: "escape".into(), args: Vec::new() }
        );
        assert!(is_provider("rewindTimeline"));
        assert!(is_routine("setAllowKeybinds"));
        assert!(!is_provider("setActiveRoute"));
        assert!(!is_routine("metadata"));
    }

    #[test]
    fn malformed_invokes_fail_closed() {
        assert_eq!(
            parse_invoke("no_such_provider", &[]),
            Err(BridgeError::UnknownTarget("no_such_provider".into()))
        );
        assert_eq!(
            parse_invoke("requestPayload", &[]),
            Err(BridgeError::MissingArgument {
                target: "requestPayload".into(),
                argument: "provider"
            })
        );
        assert_eq!(
            parse_invoke("requestPayload", &args(&[""])),
            Err(BridgeError::MissingArgument {
                target: "requestPayload".into(),
                argument: "provider"
            })
        );
        assert_eq!(
            parse_invoke("settings", &[]),
            Err(BridgeError::MissingArgument {
                target: "settings".into(),
                argument: "method"
            })
        );
        assert_eq!(
            parse_invoke("setActiveRoute", &[]).unwrap(),
            ProviderRequest::Routine { name: "setActiveRoute".into(), args: Vec::new() }
        );
        // The routine's own required argument is enforced when it is dispatched.
        let mut bridge = Bridge::new();
        assert_eq!(
            bridge.invoke("setActiveRoute", &[]),
            Err(BridgeError::MissingArgument {
                target: "setActiveRoute".into(),
                argument: "route"
            })
        );
        assert!(matches!(
            parse_invoke("metadata", &vec!["x".to_string(); MAX_INVOKE_ARGS + 1]),
            Err(BridgeError::TooManyArgs { .. })
        ));
        assert!(matches!(
            parse_invoke("requestPayload", &args(&["metadata", &"x".repeat(MAX_ARG_CHARS + 1)])),
            Err(BridgeError::ArgumentTooLong { index: 1, .. })
        ));
    }

    #[test]
    fn invoke_message_json_round_trips() {
        let message = InvokeMessage::new(
            "requestPayload",
            args(&["metadata", ""]),
        );
        let json = message.to_json();
        assert_eq!(InvokeMessage::from_json(&json).unwrap(), message);
        assert_eq!(
            message.parse().unwrap(),
            ProviderRequest::RequestPayload {
                provider: "metadata".into(),
                argument: String::new()
            }
        );
        // Args default to empty.
        assert_eq!(
            InvokeMessage::from_json("{\"name\":\"escape\"}").unwrap(),
            InvokeMessage::new("escape", Vec::new())
        );
        assert!(matches!(
            InvokeMessage::from_json("not json"),
            Err(BridgeError::MalformedJson(_))
        ));
        assert!(matches!(
            InvokeMessage::from_json("{\"args\":[]}"),
            Err(BridgeError::MalformedJson(_))
        ));
    }

    #[test]
    fn bridge_dispatches_payloads_and_unregister() {
        let mut bridge = Bridge::new();
        bridge.register_value("metadata", json!({"lunarInfo": {"scale": 2.0}})).unwrap();
        let reply = bridge.invoke("requestPayload", &args(&["metadata", ""])).unwrap();
        assert_eq!(reply, InvokeReply::Payload(json!({"lunarInfo": {"scale": 2.0}})));
        assert_eq!(reply.json().unwrap(), "{\"lunarInfo\":{\"scale\":2.0}}");

        // Main-menu shape resolves the same provider.
        let reply = bridge.invoke("metadata", &args(&["provide", ""])).unwrap();
        assert!(reply.payload().is_some());

        let reply = bridge.invoke("unregisterPayload", &args(&["metadata"])).unwrap();
        assert_eq!(reply, InvokeReply::Unregistered);
        assert_eq!(
            bridge.invoke("requestPayload", &args(&["metadata", ""])),
            Err(BridgeError::UnknownProvider("metadata".into()))
        );

        // Callback calls parse but produce no payload.
        bridge.register_value("settings", json!({})).unwrap();
        assert_eq!(
            bridge.invoke("settings", &args(&["update", "x"])).unwrap(),
            InvokeReply::Empty
        );
    }

    #[test]
    fn bridge_invoke_json_and_routines_queue_pushes() {
        let mut bridge = Bridge::new();
        let reply = bridge
            .invoke_json("{\"name\":\"setActiveRoute\",\"args\":[\"/home\",\"{\\\"isMainMenu\\\":true}\"]}")
            .unwrap();
        assert_eq!(reply, InvokeReply::Empty);
        let queued = bridge.drain_pushes();
        assert_eq!(queued.len(), 1);
        let PushEvent::Route { route, state } = &queued[0] else { panic!("route push") };
        assert_eq!(route, "/home");
        assert!(state.is_main_menu);

        bridge.invoke("setActiveOverlay", &args(&["friends", "{\"tab\":\"all\"}"])).unwrap();
        bridge.invoke("hideOverlay", &args(&["friends"])).unwrap();
        let queued = bridge.drain_pushes();
        assert_eq!(queued.len(), 2);
        assert_eq!(
            queued[0].payload(),
            json!({"overlay": "friends", "params": {"tab": "all"}, "state": true})
        );
        assert_eq!(
            queued[1].payload(),
            json!({"overlay": "friends", "params": null, "state": false})
        );

        // Malformed route state fails closed and queues nothing.
        assert!(matches!(
            bridge.invoke("setActiveRoute", &args(&["/home", "not json"])),
            Err(BridgeError::MalformedJson(_))
        ));
        assert_eq!(bridge.drain_pushes().len(), 0);
    }

    #[test]
    fn accept_responses_are_built_from_push_events() {
        let event = PushEvent::data("metadata", json!({"lunarInfo": {"scale": 2.0}}));
        let response = lunar_internal_accept(&event);
        assert_eq!(response.event, "data:metadata");
        assert_eq!(response.json, "{\"lunarInfo\":{\"scale\":2.0}}");
        assert_eq!(
            response.js_call(),
            "lunarInternalAccept(\"data:metadata\", {\"lunarInfo\":{\"scale\":2.0}})"
        );

        let route = PushEvent::route("/hud", RouteState::default());
        let response = lunar_internal_accept(&route);
        assert_eq!(response.event, "route");
        let parsed: Value = serde_json::from_str(&response.json).unwrap();
        assert_eq!(parsed["route"], json!("/hud"));
    }

    #[test]
    fn bridge_accept_parses_and_queues() {
        let mut bridge = Bridge::new();
        let event = bridge
            .accept("option:update", json!([{"scope": "mods", "option": {}, "id": "o"}]))
            .unwrap();
        assert_eq!(event.event_name(), "option:update");
        assert_eq!(bridge.pushes().count(), 1);
        assert!(matches!(
            bridge.accept("nope", Value::Null),
            Err(BridgeError::UnknownAcceptEvent(_))
        ));
        assert_eq!(bridge.pushes().count(), 1);
    }
}
