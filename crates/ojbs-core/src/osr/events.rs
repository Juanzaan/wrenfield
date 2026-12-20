//! Java -> JS push events (`lunarInternalAccept`).
//!
//! The five event families a WebOSR host pushes (research/134 section 1.5, `[LOCAL]`):
//!
//! | event | payload shape |
//! |---|---|
//! | `data:<provider>` | the provider JSON (already unwrapped) |
//! | `route` | `{"route":"/home","state":{...}}` |
//! | `overlay` | `{"overlay":"friends","params":{...},"state":true}` or `state:false` |
//! | `option:update` | `[{"scope":"...","option":{...},"id":"..."}]` |
//! | `pickedColor` | `{"hue":f,"saturation":f,"brightness":f,"alpha":1.0}` |
//!
//! The JS side also subscribes to `model:hover`, `model:select`, `rewind-render`,
//! `rewind-scroll`, `rewind-toggle-fullscreen`, `waypoints:searchResult`,
//! `promotion:claimSuccess`, `gameTexture` and `lunarEvalResult`; those are not modelled
//! here and [`PushEvent::from_accept`] fails closed on them.

use std::fmt;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

/// Hard ceiling on one `option:update` batch.
pub const MAX_OPTION_UPDATES: usize = 64;

/// `route` push state.
///
/// `[LOCAL]` for the three keys shown in research/134 section 3.1
/// (`{isMainMenu:true, streaming:false, creative:false}`); unknown keys are preserved.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct RouteState {
    pub is_main_menu: bool,
    pub streaming: bool,
    pub creative: bool,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// One entry of an `option:update` batch.
///
/// `[LOCAL]` field list (134 section 1.5): scope, option, id. `option` is the option's own
/// JSON and stays a [`Value`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct OptionUpdate {
    pub scope: String,
    pub option: Value,
    pub id: String,
}

/// `pickedColor` payload: the colour picker's HSB value plus alpha.
///
/// `[LOCAL]` shape (134 section 1.5 / claim 12). `alpha` defaults to `1.0`, the pushed
/// value in 134.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct PickedColor {
    pub hue: f64,
    pub saturation: f64,
    pub brightness: f64,
    pub alpha: f64,
}

impl Default for PickedColor {
    fn default() -> Self {
        Self { hue: 0.0, saturation: 0.0, brightness: 0.0, alpha: 1.0 }
    }
}

/// One `lunarInternalAccept` event.
#[derive(Debug, Clone, PartialEq)]
pub enum PushEvent {
    /// `data:<provider>` - a provider's JSON pushed after a change.
    Data { provider: String, payload: Value },
    /// Active route and shell state.
    Route { route: String, state: RouteState },
    /// Overlay opened (`state: true`) or closed (`state: false`).
    Overlay { overlay: String, params: Value, state: bool },
    /// Option values changed.
    OptionUpdate(Vec<OptionUpdate>),
    /// The colour picker read a framebuffer pixel.
    PickedColor(PickedColor),
}

impl PushEvent {
    pub fn data(provider: impl Into<String>, payload: Value) -> Self {
        PushEvent::Data { provider: provider.into(), payload }
    }

    pub fn route(route: impl Into<String>, state: RouteState) -> Self {
        PushEvent::Route { route: route.into(), state }
    }

    pub fn overlay(overlay: impl Into<String>, params: Value, state: bool) -> Self {
        PushEvent::Overlay { overlay: overlay.into(), params, state }
    }

    pub fn option_update(updates: Vec<OptionUpdate>) -> Self {
        PushEvent::OptionUpdate(updates)
    }

    pub fn picked_color(color: PickedColor) -> Self {
        PushEvent::PickedColor(color)
    }

    /// Wire event name: `data:<provider>`, `route`, `overlay`, `option:update`,
    /// `pickedColor`.
    pub fn event_name(&self) -> String {
        match self {
            PushEvent::Data { provider, .. } => format!("data:{provider}"),
            PushEvent::Route { .. } => "route".to_string(),
            PushEvent::Overlay { .. } => "overlay".to_string(),
            PushEvent::OptionUpdate(_) => "option:update".to_string(),
            PushEvent::PickedColor(_) => "pickedColor".to_string(),
        }
    }

    /// The event's JSON payload as a value.
    pub fn payload(&self) -> Value {
        match self {
            PushEvent::Data { payload, .. } => payload.clone(),
            PushEvent::Route { route, state } => {
                to_value(&serde_json::json!({ "route": route, "state": state }))
            }
            PushEvent::Overlay { overlay, params, state } => {
                to_value(&serde_json::json!({
                    "overlay": overlay,
                    "params": params,
                    "state": state,
                }))
            }
            PushEvent::OptionUpdate(updates) => to_value(updates),
            PushEvent::PickedColor(color) => to_value(color),
        }
    }

    /// The event's JSON payload as the string the host hands to
    /// `window.lunarInternalAccept(name, json)`.
    pub fn payload_json(&self) -> String {
        serde_json::to_string(&self.payload()).unwrap_or_else(|_| "null".to_string())
    }

    /// Parse an incoming `lunarInternalAccept(name, payload)` pair.
    ///
    /// Unknown event names and payloads that do not match their event's shape fail
    /// closed with [`AcceptError`].
    pub fn from_accept(name: &str, payload: Value) -> Result<Self, AcceptError> {
        if let Some(provider) = name.strip_prefix("data:") {
            if provider.is_empty() {
                return Err(AcceptError::UnknownEvent(name.to_string()));
            }
            return Ok(PushEvent::Data { provider: provider.to_string(), payload });
        }
        match name {
            "route" => {
                let map = object(&payload, "route")?;
                let route = map
                    .get("route")
                    .and_then(Value::as_str)
                    .ok_or_else(|| AcceptError::Shape("route: missing string `route`".into()))?;
                let state = match map.get("state") {
                    Some(value) => serde_json::from_value(value.clone())
                        .map_err(|e| AcceptError::Shape(format!("route state: {e}")))?,
                    None => RouteState::default(),
                };
                Ok(PushEvent::Route { route: route.to_string(), state })
            }
            "overlay" => {
                let map = object(&payload, "overlay")?;
                let overlay = map
                    .get("overlay")
                    .and_then(Value::as_str)
                    .ok_or_else(|| {
                        AcceptError::Shape("overlay: missing string `overlay`".into())
                    })?;
                let state = match map.get("state") {
                    Some(value) => value.as_bool().ok_or_else(|| {
                        AcceptError::Shape("overlay: `state` is not a bool".into())
                    })?,
                    None => true,
                };
                let params = map.get("params").cloned().unwrap_or(Value::Null);
                Ok(PushEvent::Overlay { overlay: overlay.to_string(), params, state })
            }
            "option:update" => {
                let updates: Vec<OptionUpdate> = serde_json::from_value(payload)
                    .map_err(|e| AcceptError::Shape(format!("option:update: {e}")))?;
                if updates.len() > MAX_OPTION_UPDATES {
                    return Err(AcceptError::Shape(format!(
                        "option:update: {} entries exceeds {MAX_OPTION_UPDATES}",
                        updates.len()
                    )));
                }
                Ok(PushEvent::OptionUpdate(updates))
            }
            "pickedColor" => {
                let color: PickedColor = serde_json::from_value(payload)
                    .map_err(|e| AcceptError::Shape(format!("pickedColor: {e}")))?;
                Ok(PushEvent::PickedColor(color))
            }
            other => Err(AcceptError::UnknownEvent(other.to_string())),
        }
    }
}

fn object<'a>(payload: &'a Value, event: &str) -> Result<&'a Map<String, Value>, AcceptError> {
    payload
        .as_object()
        .ok_or_else(|| AcceptError::Shape(format!("{event}: payload is not an object")))
}

fn to_value<T: Serialize>(value: &T) -> Value {
    serde_json::to_value(value).unwrap_or(Value::Null)
}

/// Why an accept event could not be parsed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AcceptError {
    /// The event name is not one of the five modelled families.
    UnknownEvent(String),
    /// The event is known but the payload does not fit its shape.
    Shape(String),
}

impl fmt::Display for AcceptError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AcceptError::UnknownEvent(name) => write!(f, "unknown accept event: {name}"),
            AcceptError::Shape(message) => write!(f, "bad accept payload: {message}"),
        }
    }
}

impl std::error::Error for AcceptError {}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn data_events_carry_the_provider_suffix() {
        let event = PushEvent::from_accept("data:metadata", json!({"lunarInfo": {"scale": 2.0}}))
            .unwrap();
        assert_eq!(event.event_name(), "data:metadata");
        assert_eq!(event.payload(), json!({"lunarInfo": {"scale": 2.0}}));
        // The empty provider fails closed.
        assert_eq!(
            PushEvent::from_accept("data:", Value::Null),
            Err(AcceptError::UnknownEvent("data:".into()))
        );
    }

    #[test]
    fn route_round_trips_with_state() {
        let sample = json!({
            "route": "/home",
            "state": {"isMainMenu": true, "streaming": false, "creative": false}
        });
        let event = PushEvent::from_accept("route", sample.clone()).unwrap();
        let PushEvent::Route { route, state } = &event else { panic!("route variant") };
        assert_eq!(route, "/home");
        assert!(state.is_main_menu);
        assert!(!state.streaming);
        assert_eq!(event.payload(), sample);

        // A route push without state still mounts (spike pushes {route:'/home'}).
        let bare = PushEvent::from_accept("route", json!({"route": "/hud"})).unwrap();
        assert_eq!(
            bare.payload(),
            json!({"route": "/hud", "state": {"isMainMenu": false, "streaming": false, "creative": false}})
        );

        // Unknown state keys survive the typed round-trip.
        let extra = PushEvent::from_accept(
            "route",
            json!({"route": "/home", "state": {"isMainMenu": true, "paused": true}}),
        )
        .unwrap();
        assert_eq!(extra.payload()["state"]["paused"], json!(true));

        assert!(matches!(
            PushEvent::from_accept("route", json!({"state": {}})),
            Err(AcceptError::Shape(_))
        ));
        assert!(matches!(
            PushEvent::from_accept("route", json!(["/home"])),
            Err(AcceptError::Shape(_))
        ));
    }

    #[test]
    fn overlay_round_trips_open_and_closed() {
        let open = PushEvent::from_accept(
            "overlay",
            json!({"overlay": "friends", "params": {"tab": "all"}, "state": true}),
        )
        .unwrap();
        assert_eq!(open.event_name(), "overlay");
        assert_eq!(
            open.payload(),
            json!({"overlay": "friends", "params": {"tab": "all"}, "state": true})
        );

        let closed =
            PushEvent::from_accept("overlay", json!({"overlay": "friends", "state": false}))
                .unwrap();
        assert_eq!(
            closed.payload(),
            json!({"overlay": "friends", "params": null, "state": false})
        );

        // Missing state defaults to open; non-bool state fails closed.
        let defaulted =
            PushEvent::from_accept("overlay", json!({"overlay": "lockerSettings"})).unwrap();
        assert_eq!(defaulted.payload()["state"], json!(true));
        assert!(matches!(
            PushEvent::from_accept("overlay", json!({"overlay": "x", "state": "yes"})),
            Err(AcceptError::Shape(_))
        ));
    }

    #[test]
    fn option_update_round_trips_and_is_bounded() {
        let sample = json!([
            {"scope": "mods", "option": {"id": "fps", "value": true}, "id": "opt-1"},
            {"scope": "general", "option": {"value": 3}, "id": "opt-2"}
        ]);
        let event = PushEvent::from_accept("option:update", sample.clone()).unwrap();
        assert_eq!(event.event_name(), "option:update");
        assert_eq!(event.payload(), sample);

        let too_many: Vec<Value> = (0..=MAX_OPTION_UPDATES)
            .map(|i| json!({"scope": "s", "option": null, "id": i.to_string()}))
            .collect();
        assert!(matches!(
            PushEvent::from_accept("option:update", Value::Array(too_many)),
            Err(AcceptError::Shape(_))
        ));
        assert!(matches!(
            PushEvent::from_accept("option:update", json!({"scope": "s"})),
            Err(AcceptError::Shape(_))
        ));
    }

    #[test]
    fn picked_color_round_trips() {
        let sample =
            json!({"hue": 0.25, "saturation": 0.5, "brightness": 0.75, "alpha": 1.0});
        let event = PushEvent::from_accept("pickedColor", sample.clone()).unwrap();
        assert_eq!(event.event_name(), "pickedColor");
        assert_eq!(event.payload(), sample);

        let defaults = PickedColor::default();
        assert_eq!(defaults.alpha, 1.0);
        assert!(matches!(
            PushEvent::from_accept("pickedColor", json!({"hue": "red"})),
            Err(AcceptError::Shape(_))
        ));
    }

    #[test]
    fn unmodelled_events_fail_closed() {
        for name in ["lunarEvalResult", "model:hover", "rewind-render", "gameTexture"] {
            assert_eq!(
                PushEvent::from_accept(name, Value::Null),
                Err(AcceptError::UnknownEvent(name.to_string()))
            );
        }
    }

    #[test]
    fn payload_json_is_the_accept_string() {
        let event = PushEvent::route("/home", RouteState::default());
        let json = event.payload_json();
        let parsed: Value = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed, event.payload());
    }
}
