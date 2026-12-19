//! Apollo mock wire logic (research/46 G-09): the `REGISTER` intersection, the
//! `apollo:json` encode/decode mirror, the family support matrix and scripted
//! scenario loading.
//!
//! Wire contract mirrored from `crates/ojbs-agent/src/apollo_client.rs` and
//! `crates/ojbs-core/src/apollo.rs`:
//!
//! - Channels: `lunar:apollo` (binary `google.protobuf.Any`), `apollo:json`
//!   (JSON `@type` envelope), `lunarclient:pm` (legacy, presence only here) and
//!   `REGISTER` (the vanilla channel-list exchange itself).
//! - The agent announces its three channels in a clientbound `REGISTER` payload
//!   (`lunar:apollo\0apollo:json\0lunarclient:pm`, NUL-separated, no trailing
//!   NUL); a server `REGISTER` naming any of them triggers the agent's
//!   `PlayerHandshakeMessage` reply on `lunar:apollo`.
//! - REGISTER is an intersection exchange (46 G-11): each side names the
//!   channels it supports and only the overlap is used. [`intersection`] is
//!   that overlap, in our announcement order.
//!
//! The JSON decoder here mirrors the agent-side decoder's match arms exactly
//! (waypoint / beam / cooldown / notification / title / team). It lives in
//! this crate because the agent's copy sits in a `cdylib`-only crate and is
//! not importable without editing the agent, which is out of scope for G-09.

use std::collections::BTreeMap;
use std::fmt;

use ojbs_core::apollo::{
    self, ApolloAnyMessage, ApolloMessage, ApolloModuleMessage, BeamMessage, BlockLocation,
    BorderMessage, CooldownMessage, CosmeticMessage, Cuboid2D, DisplayBeaconBeam, DisplayBorder,
    DisplayCooldown, DisplayNotification, DisplayTitle, DisplayWaypoint, Duration, Location,
    NotificationMessage, StaffModMessage, TeamMember, TeamMessage, TitleMessage, TitleType,
    UpdateTeamMembers, Uuid,
};
use serde_json::{json, Map, Value};

mod runner;
mod scenario;
mod sha256;
pub use runner::{run_script, AgentMode, AgentModel, RunOptions, RunReport, StepReport};
pub use scenario::{
    load_script, parse_script, FixtureEncoding, ScenarioScript, ScriptStep, KNOWN_MODULES,
    MAX_SCENARIO_BYTES, MAX_SCENARIO_FILE_BYTES, MAX_SCENARIO_SLEEP_MS,
};
pub use sha256::{sha256, sha256_hex};

/// Binary Apollo plugin channel (also the presence/detection channel).
pub const CHANNEL: &str = apollo::CHANNEL; // "lunar:apollo"
/// Lightweight JSON Apollo channel.
pub const JSON_CHANNEL: &str = "apollo:json";
/// Legacy pre-Apollo Lunar channel; part of the REGISTER list, not decoded here.
pub const LEGACY_CHANNEL: &str = "lunarclient:pm";
/// Vanilla plugin channel used for the channel-list exchange itself.
pub const REGISTER_CHANNEL: &str = "REGISTER";

/// Channels this mock announces in its server `REGISTER`, in order — the same
/// three the agent announces clientbound.
pub const SUPPORTED_CHANNELS: [&str; 3] = [CHANNEL, JSON_CHANNEL, LEGACY_CHANNEL];

/// Vanilla 1.8.9 plugin-message payload cap (research/46 G-11 row: 32,767).
/// Checked before any allocation of the payload body in the serve loop.
pub const MAX_PLUGIN_PAYLOAD: usize = 32_767;
/// Same 1 MiB dressing cap as the binary codec / agent JSON reader.
pub const MAX_JSON_BYTES: usize = apollo::MAX_MESSAGE_BYTES;
/// Upper bound for a `REGISTER` channel list (mirrors the agent's cap).
pub const MAX_REGISTER_BYTES: usize = 4 * 1024;
/// Cap on items read from one repeated JSON field (mirrors the agent).
pub const MAX_JSON_ARRAY_ITEMS: usize = 64;
/// Hard bound on scripted scenario length.
pub const MAX_SCENARIO_STEPS: usize = 256;
/// Default cap on simultaneous client sessions.
pub const DEFAULT_MAX_CLIENTS: usize = 8;

/// Split a `REGISTER` payload on NUL bytes; empty entries are dropped.
/// Mirrors `apollo_client::parse_register_channels`.
pub fn parse_register_channels(bytes: &[u8]) -> Vec<String> {
    bytes
        .split(|&b| b == 0)
        .filter(|part| !part.is_empty())
        .map(|part| String::from_utf8_lossy(part).into_owned())
        .collect()
}

/// `REGISTER` payload bytes for a channel list: NUL-joined, no trailing NUL.
pub fn register_payload(channels: &[String]) -> Vec<u8> {
    channels.join("\0").into_bytes()
}

/// Channels present in both lists, in `ours` order, deduplicated.
///
/// This is the G-11 intersection: the mock registers the channels it
/// supports and routes Apollo traffic only over the overlap with whatever
/// the peer announced.
pub fn intersection(ours: &[&str], theirs: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for channel in ours {
        if theirs.iter().any(|t| t == channel) && !out.iter().any(|o| o == channel) {
            out.push((*channel).to_string());
        }
    }
    out
}

/// True when `channels` contains `channel`.
pub fn offers(channels: &[String], channel: &str) -> bool {
    channels.iter().any(|c| c == channel)
}

// ---------------------------------------------------------------------------------------------
// Family support matrix (--list-families / G-01+G-10 test matrix)
// ---------------------------------------------------------------------------------------------

/// Wire support for one protobuf message type, read from the agent's decoders:
/// binary = `apollo::decode_any_ext` match arms (lib.rs inbound `lunar:apollo`
/// path), json = `json_message`/`decode_json_message` match arms in
/// `apollo_client.rs` (the `apollo:json` path). Anything not matched there
/// comes back as `Unsupported` on the agent side.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FamilyType {
    /// Protobuf message name (without the `type.googleapis.com/` prefix).
    pub type_name: &'static str,
    /// Agent binary decoder (`decode_any_ext`) handles this type.
    pub binary_supported: bool,
    /// Agent JSON decoder (`json_message`) handles this type.
    pub json_supported: bool,
}

/// Every family/type the mock can emit, with agent-side support per path.
pub const FAMILY_TYPES: &[FamilyType] = &[
    // waypoint (apollo::DISPLAY_TYPE etc.)
    ft(apollo::DISPLAY_TYPE, true, true),
    ft(apollo::SHOW_TYPE, true, true),
    ft(apollo::HIDE_TYPE, true, true),
    ft(apollo::REMOVE_TYPE, true, true),
    ft(apollo::RESET_TYPE, true, true),
    // beam
    ft(apollo::DISPLAY_BEACON_BEAM_TYPE, true, true),
    ft(apollo::REMOVE_BEACON_BEAM_TYPE, true, true),
    ft(apollo::RESET_BEACON_BEAMS_TYPE, true, true),
    // border — binary only; the JSON match has no border arms.
    ft(apollo::DISPLAY_BORDER_TYPE, true, false),
    ft(apollo::REMOVE_BORDER_TYPE, true, false),
    ft(apollo::RESET_BORDERS_TYPE, true, false),
    // cooldown
    ft(apollo::DISPLAY_COOLDOWN_TYPE, true, true),
    ft(apollo::REMOVE_COOLDOWN_TYPE, true, true),
    ft(apollo::RESET_COOLDOWNS_TYPE, true, true),
    // notification
    ft(apollo::DISPLAY_NOTIFICATION_TYPE, true, true),
    ft(apollo::RESET_NOTIFICATIONS_TYPE, true, true),
    // title
    ft(apollo::DISPLAY_TITLE_TYPE, true, true),
    ft(apollo::RESET_TITLES_TYPE, true, true),
    // configurable — binary only.
    ft(apollo::OVERRIDE_CONFIGURABLE_SETTINGS_TYPE, true, false),
    ft(apollo::CONFIGURABLE_SETTINGS_TYPE, true, false),
    // team
    ft(apollo::UPDATE_TEAM_MEMBERS_TYPE, true, true),
    ft(apollo::RESET_TEAM_MEMBERS_TYPE, true, true),
    // staffmod — binary only.
    ft(apollo::ENABLE_STAFF_MODS_TYPE, true, false),
    ft(apollo::DISABLE_STAFF_MODS_TYPE, true, false),
    // cosmetic — binary only.
    ft(apollo::EQUIP_NPC_COSMETICS_TYPE, true, false),
    ft(apollo::UNEQUIP_NPC_COSMETICS_TYPE, true, false),
    ft(apollo::RESET_NPC_COSMETICS_TYPE, true, false),
    ft(apollo::START_NPC_EMOTE_TYPE, true, false),
    ft(apollo::STOP_NPC_EMOTE_TYPE, true, false),
    ft(apollo::RESET_NPC_EMOTES_TYPE, true, false),
    ft(apollo::DISPLAY_SPRAY_TYPE, true, false),
    ft(apollo::REMOVE_SPRAY_TYPE, true, false),
    ft(apollo::RESET_SPRAYS_TYPE, true, false),
    // player — binary only (handshake is client->server; the agent decodes it
    // via decode_any_ext but has no JSON arm for it).
    ft(apollo::UPDATE_PLAYER_WORLD_TYPE, true, false),
    ft(apollo::PLAYER_HANDSHAKE_TYPE, true, false),
];

const fn ft(type_name: &'static str, binary_supported: bool, json_supported: bool) -> FamilyType {
    FamilyType {
        type_name,
        binary_supported,
        json_supported,
    }
}

/// Whether the agent-side decoder supports `type_name` on a given path.
pub fn agent_supports(type_name: &str, json: bool) -> bool {
    FAMILY_TYPES
        .iter()
        .find(|f| f.type_name == type_name)
        .map(|f| if json { f.json_supported } else { f.binary_supported })
        .unwrap_or(false)
}

/// Family prefixes for `--list-families`, derived from the type names.
pub fn family_of(type_name: &str) -> &str {
    // lunarclient.apollo.<family>.v1.<Message>
    let rest = type_name
        .strip_prefix("lunarclient.apollo.")
        .unwrap_or(type_name);
    match rest.split('.').next() {
        Some(family) => family,
        None => type_name,
    }
}

// ---------------------------------------------------------------------------------------------
// apollo:json mirror codec (agent match arms)
// ---------------------------------------------------------------------------------------------

/// Error from the mock's `apollo:json` decoder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JsonMockError {
    TooLarge(usize),
    InvalidUtf8,
    InvalidJson(String),
}

impl fmt::Display for JsonMockError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooLarge(n) => write!(f, "apollo:json payload too large ({n} bytes)"),
            Self::InvalidUtf8 => write!(f, "apollo:json payload is not valid UTF-8"),
            Self::InvalidJson(reason) => write!(f, "invalid apollo:json payload: {reason}"),
        }
    }
}

impl std::error::Error for JsonMockError {}

/// One decoded `apollo:json` payload (mirrors the agent's `JsonApolloMessage`).
#[derive(Debug, Clone, PartialEq)]
pub struct JsonMessage {
    pub request_id: Option<String>,
    pub message: ApolloAnyMessage,
}

impl JsonMessage {
    pub fn type_name(&self) -> &str {
        self.message.type_name()
    }
    pub fn is_unsupported(&self) -> bool {
        self.message.is_unsupported()
    }
}

/// One decoded `apollo:json` payload carrying an [`ApolloModuleMessage`].
#[derive(Debug, Clone, PartialEq)]
pub struct JsonModuleMessage {
    pub request_id: Option<String>,
    pub message: ApolloModuleMessage,
}

impl JsonModuleMessage {
    pub fn type_name(&self) -> &str {
        self.message.type_name()
    }
    pub fn is_unsupported(&self) -> bool {
        matches!(self.message, ApolloModuleMessage::Unsupported(_))
    }
}

/// Tolerant `apollo:json` reader mirroring the agent's `json_message` match
/// arms: waypoint / beam / cooldown / notification / title / team decode,
/// everything else comes back `Unsupported`. Bounded by [`MAX_JSON_BYTES`]
/// checked before parsing; repeated fields stop at [`MAX_JSON_ARRAY_ITEMS`].
pub fn json_decode(raw: &[u8]) -> Result<JsonMessage, JsonMockError> {
    if raw.len() > MAX_JSON_BYTES {
        return Err(JsonMockError::TooLarge(raw.len()));
    }
    let text = std::str::from_utf8(raw).map_err(|_| JsonMockError::InvalidUtf8)?;
    let value: Value =
        serde_json::from_str(text).map_err(|e| JsonMockError::InvalidJson(e.to_string()))?;
    if !value.is_object() {
        return Err(JsonMockError::InvalidJson(
            "top-level value is not an object".to_string(),
        ));
    }
    let type_url = value
        .get("@type")
        .and_then(Value::as_str)
        .ok_or_else(|| JsonMockError::InvalidJson("missing @type".to_string()))?;
    let name = type_url
        .strip_prefix(apollo::TYPE_URL_PREFIX)
        .unwrap_or(type_url);
    let request_id = value
        .get("request_id")
        .or_else(|| value.get("requestId"))
        .and_then(|id| match id {
            Value::String(text) => Some(text.clone()),
            Value::Number(number) => Some(number.to_string()),
            _ => None,
        });
    Ok(JsonMessage {
        request_id,
        message: decode_json_message(name, &value),
    })
}

fn decode_json_message(name: &str, value: &Value) -> ApolloAnyMessage {
    match name {
        apollo::DISPLAY_TYPE => ApolloAnyMessage::Waypoint(ApolloMessage::Display(
            json_display_waypoint(value),
        )),
        apollo::SHOW_TYPE => {
            ApolloAnyMessage::Waypoint(ApolloMessage::Show(json_string(value, "name")))
        }
        apollo::HIDE_TYPE => {
            ApolloAnyMessage::Waypoint(ApolloMessage::Hide(json_string(value, "name")))
        }
        apollo::REMOVE_TYPE => {
            ApolloAnyMessage::Waypoint(ApolloMessage::Remove(json_string(value, "name")))
        }
        apollo::RESET_TYPE => ApolloAnyMessage::Waypoint(ApolloMessage::Reset),
        apollo::DISPLAY_BEACON_BEAM_TYPE => {
            ApolloAnyMessage::Beam(BeamMessage::Display(DisplayBeaconBeam {
                id: json_string(value, "id"),
                color: json_u32_color(value.get("color")),
                location: json_block_location(value.get("location")),
            }))
        }
        apollo::REMOVE_BEACON_BEAM_TYPE => {
            ApolloAnyMessage::Beam(BeamMessage::Remove(json_string(value, "id")))
        }
        apollo::RESET_BEACON_BEAMS_TYPE => ApolloAnyMessage::Beam(BeamMessage::Reset),
        apollo::DISPLAY_COOLDOWN_TYPE => {
            ApolloAnyMessage::Cooldown(CooldownMessage::Display(DisplayCooldown {
                name: json_string(value, "name"),
                duration: json_duration(value.get("duration")),
                icon: None,
                style: None,
            }))
        }
        apollo::REMOVE_COOLDOWN_TYPE => {
            ApolloAnyMessage::Cooldown(CooldownMessage::Remove(json_string(value, "name")))
        }
        apollo::RESET_COOLDOWNS_TYPE => ApolloAnyMessage::Cooldown(CooldownMessage::Reset),
        apollo::DISPLAY_NOTIFICATION_TYPE => ApolloAnyMessage::Notification(
            NotificationMessage::Display(DisplayNotification {
                title: json_string(value, "title"),
                description: json_string(value, "description"),
                resource_location: json_string(value, "resourceLocation"),
                display_time: json_duration(value.get("displayTime")),
                title_adventure_json_lines: json_string(value, "titleAdventureJsonLines"),
                description_adventure_json_lines: json_string(
                    value,
                    "descriptionAdventureJsonLines",
                ),
                icon: None,
            }),
        ),
        apollo::RESET_NOTIFICATIONS_TYPE => {
            ApolloAnyMessage::Notification(NotificationMessage::Reset)
        }
        apollo::DISPLAY_TITLE_TYPE => {
            ApolloAnyMessage::Title(TitleMessage::Display(DisplayTitle {
                title_type: json_title_type(value.get("titleType")),
                message: None,
                scale: json_f32(value, "scale"),
                fade_in_time: json_duration(value.get("fadeInTime")),
                display_time: json_duration(value.get("displayTime")),
                fade_out_time: json_duration(value.get("fadeOutTime")),
                adventure_json_message: json_string(value, "adventureJsonMessage"),
                interpolation_scale: json_f32(value, "interpolationScale"),
                interpolation_rate: json_f32(value, "interpolationRate"),
            }))
        }
        apollo::RESET_TITLES_TYPE => ApolloAnyMessage::Title(TitleMessage::Reset),
        apollo::UPDATE_TEAM_MEMBERS_TYPE => {
            ApolloAnyMessage::Team(TeamMessage::Update(UpdateTeamMembers {
                members: json_array(value, "members")
                    .iter()
                    .map(|member| json_team_member(member))
                    .collect(),
            }))
        }
        apollo::RESET_TEAM_MEMBERS_TYPE => ApolloAnyMessage::Team(TeamMessage::Reset),
        other => ApolloAnyMessage::Unsupported(other.to_string()),
    }
}

fn json_array<'a>(value: &'a Value, key: &str) -> Vec<&'a Value> {
    value
        .get(key)
        .and_then(Value::as_array)
        .map(|items| items.iter().take(MAX_JSON_ARRAY_ITEMS).collect())
        .unwrap_or_default()
}

fn json_string(value: &Value, key: &str) -> String {
    value
        .get(key)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string()
}

fn json_bool(value: &Value, key: &str) -> bool {
    value.get(key).and_then(Value::as_bool).unwrap_or(false)
}

fn json_f32(value: &Value, key: &str) -> f32 {
    match value.get(key) {
        Some(Value::Number(number)) => number.as_f64().unwrap_or(0.0) as f32,
        Some(Value::String(text)) => text.parse().unwrap_or(0.0),
        _ => 0.0,
    }
}

fn json_i64(value: &Value) -> i64 {
    match value {
        Value::Number(number) => number.as_i64().unwrap_or(0),
        Value::String(text) => text.parse().unwrap_or(0),
        _ => 0,
    }
}

fn json_u64(value: &Value) -> u64 {
    match value {
        Value::Number(number) => number
            .as_u64()
            .or_else(|| number.as_i64().map(|n| n as u64))
            .unwrap_or(0),
        Value::String(text) => text.parse().unwrap_or(0),
        _ => 0,
    }
}

fn json_u32_color(value: Option<&Value>) -> Option<u32> {
    match value? {
        Value::Number(number) => Some(
            number
                .as_u64()
                .map(|n| n as u32)
                .or_else(|| number.as_i64().map(|n| n as u32))?,
        ),
        Value::String(text) => {
            let text = text.trim();
            if let Some(hex) = text.strip_prefix("0x").or_else(|| text.strip_prefix("0X")) {
                u32::from_str_radix(hex, 16).ok()
            } else if let Some(hex) = text.strip_prefix('#') {
                u32::from_str_radix(hex, 16).ok()
            } else {
                text.parse().ok()
            }
        }
        Value::Object(map) => json_u32_color(map.get("color")),
        _ => None,
    }
}

fn json_block_location(value: Option<&Value>) -> Option<BlockLocation> {
    let map = value?.as_object()?;
    Some(BlockLocation {
        world: map
            .get("world")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string(),
        x: map.get("x").map(json_i64).unwrap_or(0) as i32,
        y: map.get("y").map(json_i64).unwrap_or(0) as i32,
        z: map.get("z").map(json_i64).unwrap_or(0) as i32,
    })
}

fn json_location(value: Option<&Value>) -> Option<Location> {
    let map = value?.as_object()?;
    Some(Location {
        world: map
            .get("world")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string(),
        x: map.get("x").and_then(Value::as_f64).unwrap_or(0.0),
        y: map.get("y").and_then(Value::as_f64).unwrap_or(0.0),
        z: map.get("z").and_then(Value::as_f64).unwrap_or(0.0),
    })
}

fn json_uuid(value: Option<&Value>) -> Option<Uuid> {
    let map = value?.as_object()?;
    Some(Uuid {
        high64: map.get("high64").map(json_u64).unwrap_or(0),
        low64: map.get("low64").map(json_u64).unwrap_or(0),
    })
}

fn json_duration(value: Option<&Value>) -> Option<Duration> {
    match value? {
        Value::Object(map) => Some(Duration {
            seconds: map.get("seconds").map(json_i64).unwrap_or(0),
            nanos: map.get("nanos").map(json_i64).unwrap_or(0) as i32,
        }),
        Value::String(text) => {
            let seconds = text.strip_suffix('s').unwrap_or(text).parse::<f64>().ok()?;
            Some(Duration::from_millis((seconds * 1000.0).round() as i64))
        }
        Value::Number(number) => number
            .as_f64()
            .map(|seconds| Duration::from_millis((seconds * 1000.0).round() as i64)),
        _ => None,
    }
}

fn json_title_type(value: Option<&Value>) -> i32 {
    match value {
        Some(Value::Number(number)) => number.as_i64().unwrap_or(0) as i32,
        Some(Value::String(text)) => match text.to_ascii_lowercase().as_str() {
            "title" => TitleType::Title as i32,
            "subtitle" => TitleType::Subtitle as i32,
            _ => TitleType::Unspecified as i32,
        },
        _ => 0,
    }
}

fn json_display_waypoint(value: &Value) -> DisplayWaypoint {
    DisplayWaypoint {
        name: json_string(value, "name"),
        location: json_block_location(value.get("location")).unwrap_or_default(),
        color: json_u32_color(value.get("color")),
        prevent_removal: json_bool(value, "preventRemoval"),
        hidden: json_bool(value, "hidden"),
        show_beam: json_bool(value, "showBeam"),
        highlight_block: json_bool(value, "highlightBlock"),
        highlight_block_line_width: json_f32(value, "highlightBlockLineWidth"),
        style: None,
    }
}

fn json_team_member(value: &Value) -> TeamMember {
    TeamMember {
        player_uuid: json_uuid(value.get("playerUuid")),
        player_display_name: None,
        location: json_location(value.get("location")),
        marker_color: json_u32_color(value.get("markerColor")),
        adventure_json_player_name: json_string(value, "adventureJsonPlayerName"),
    }
}

/// Encode one message as an `apollo:json` payload. Returns `None` for types
/// the agent's JSON decoder does not support (border, configurable, staffmod,
/// cosmetic, player) and for `Unsupported`.
pub fn json_encode(message: &ApolloAnyMessage) -> Option<Vec<u8>> {
    let mut obj = Map::new();
    let type_name = message.type_name();
    obj.insert(
        "@type".to_string(),
        Value::String(format!("{}{}", apollo::TYPE_URL_PREFIX, type_name)),
    );
    match message {
        ApolloAnyMessage::Waypoint(ApolloMessage::Display(wp)) => {
            obj.insert("name".into(), json!(wp.name));
            obj.insert("location".into(), block_location_json(&wp.location));
            if let Some(color) = wp.color {
                obj.insert("color".into(), json!(color as i32));
            }
            obj.insert("preventRemoval".into(), json!(wp.prevent_removal));
            obj.insert("hidden".into(), json!(wp.hidden));
            obj.insert("showBeam".into(), json!(wp.show_beam));
            obj.insert("highlightBlock".into(), json!(wp.highlight_block));
            obj.insert(
                "highlightBlockLineWidth".into(),
                json!(wp.highlight_block_line_width),
            );
        }
        ApolloAnyMessage::Waypoint(ApolloMessage::Show(name))
        | ApolloAnyMessage::Waypoint(ApolloMessage::Hide(name))
        | ApolloAnyMessage::Waypoint(ApolloMessage::Remove(name)) => {
            obj.insert("name".into(), json!(name));
        }
        ApolloAnyMessage::Waypoint(ApolloMessage::Reset)
        | ApolloAnyMessage::Waypoint(ApolloMessage::Unsupported(_)) => {}
        ApolloAnyMessage::Beam(BeamMessage::Display(beam)) => {
            obj.insert("id".into(), json!(beam.id));
            if let Some(color) = beam.color {
                obj.insert("color".into(), json!({ "color": color as i32 }));
            }
            if let Some(loc) = &beam.location {
                obj.insert("location".into(), block_location_json(loc));
            }
        }
        ApolloAnyMessage::Beam(BeamMessage::Remove(id)) => {
            obj.insert("id".into(), json!(id));
        }
        ApolloAnyMessage::Beam(BeamMessage::Reset) => {}
        ApolloAnyMessage::Cooldown(CooldownMessage::Display(cd)) => {
            obj.insert("name".into(), json!(cd.name));
            if let Some(d) = cd.duration {
                obj.insert(
                    "duration".into(),
                    json!({ "seconds": d.seconds.to_string(), "nanos": d.nanos }),
                );
            }
        }
        ApolloAnyMessage::Cooldown(CooldownMessage::Remove(name)) => {
            obj.insert("name".into(), json!(name));
        }
        ApolloAnyMessage::Cooldown(CooldownMessage::Reset) => {}
        ApolloAnyMessage::Notification(NotificationMessage::Display(n)) => {
            obj.insert("title".into(), json!(n.title));
            obj.insert("description".into(), json!(n.description));
            obj.insert("resourceLocation".into(), json!(n.resource_location));
            if let Some(d) = n.display_time {
                obj.insert("displayTime".into(), duration_json(d));
            }
            obj.insert(
                "titleAdventureJsonLines".into(),
                json!(n.title_adventure_json_lines),
            );
            obj.insert(
                "descriptionAdventureJsonLines".into(),
                json!(n.description_adventure_json_lines),
            );
        }
        ApolloAnyMessage::Notification(NotificationMessage::Reset) => {}
        ApolloAnyMessage::Title(TitleMessage::Display(t)) => {
            let kind = match t.title_type {
                x if x == TitleType::Title as i32 => "title",
                x if x == TitleType::Subtitle as i32 => "subtitle",
                _ => "unspecified",
            };
            obj.insert("titleType".into(), json!(kind));
            obj.insert("scale".into(), json!(t.scale));
            if let Some(d) = t.fade_in_time {
                obj.insert("fadeInTime".into(), duration_json(d));
            }
            if let Some(d) = t.display_time {
                obj.insert("displayTime".into(), duration_json(d));
            }
            if let Some(d) = t.fade_out_time {
                obj.insert("fadeOutTime".into(), duration_json(d));
            }
            obj.insert("adventureJsonMessage".into(), json!(t.adventure_json_message));
            obj.insert("interpolationScale".into(), json!(t.interpolation_scale));
            obj.insert("interpolationRate".into(), json!(t.interpolation_rate));
        }
        ApolloAnyMessage::Title(TitleMessage::Reset) => {}
        ApolloAnyMessage::Team(TeamMessage::Update(update)) => {
            let members: Vec<Value> = update
                .members
                .iter()
                .map(|m| {
                    let mut member = Map::new();
                    if let Some(uuid) = m.player_uuid {
                        member.insert(
                            "playerUuid".into(),
                            json!({
                                "high64": uuid.high64.to_string(),
                                "low64": uuid.low64.to_string(),
                            }),
                        );
                    }
                    if let Some(loc) = &m.location {
                        member.insert(
                            "location".into(),
                            json!({
                                "world": loc.world, "x": loc.x, "y": loc.y, "z": loc.z,
                            }),
                        );
                    }
                    if let Some(color) = m.marker_color {
                        member.insert("markerColor".into(), json!(color));
                    }
                    member.insert(
                        "adventureJsonPlayerName".into(),
                        json!(m.adventure_json_player_name),
                    );
                    Value::Object(member)
                })
                .collect();
            obj.insert("members".into(), Value::Array(members));
        }
        ApolloAnyMessage::Team(TeamMessage::Reset) => {}
        // No agent JSON arm for these families (and any future variant).
        _ => return None,
    }
    Some(Value::Object(obj).to_string().into_bytes())
}

/// Encode one [`ApolloModuleMessage`] as an `apollo:json` payload. Returns
/// `None` for `Unsupported` and for serialization failures.
pub fn json_encode_module(message: &ApolloModuleMessage) -> Option<Vec<u8>> {
    if matches!(message, ApolloModuleMessage::Unsupported(_)) {
        return None;
    }
    let mut value = serde_json::to_value(message).ok()?;
    let obj = value.as_object_mut()?;
    obj.insert(
        "@type".to_string(),
        Value::String(format!("{}{}", apollo::TYPE_URL_PREFIX, message.type_name())),
    );
    Some(value.to_string().into_bytes())
}

/// Tolerant `apollo:json` reader for module messages. Unknown or malformed
/// payloads come back as `Unsupported`.
pub fn json_decode_module(raw: &[u8]) -> Result<JsonModuleMessage, JsonMockError> {
    if raw.len() > MAX_JSON_BYTES {
        return Err(JsonMockError::TooLarge(raw.len()));
    }
    let text = std::str::from_utf8(raw).map_err(|_| JsonMockError::InvalidUtf8)?;
    let value: Value =
        serde_json::from_str(text).map_err(|e| JsonMockError::InvalidJson(e.to_string()))?;
    if !value.is_object() {
        return Err(JsonMockError::InvalidJson(
            "top-level value is not an object".to_string(),
        ));
    }
    let type_url = value
        .get("@type")
        .and_then(Value::as_str)
        .ok_or_else(|| JsonMockError::InvalidJson("missing @type".to_string()))?;
    let name = type_url
        .strip_prefix(apollo::TYPE_URL_PREFIX)
        .unwrap_or(type_url);
    let request_id = value
        .get("request_id")
        .or_else(|| value.get("requestId"))
        .and_then(|id| match id {
            Value::String(text) => Some(text.clone()),
            Value::Number(number) => Some(number.to_string()),
            _ => None,
        });
    let mut body = value.clone();
    if let Some(obj) = body.as_object_mut() {
        obj.remove("@type");
        obj.remove("request_id");
        obj.remove("requestId");
    }
    let message = serde_json::from_value::<ApolloModuleMessage>(body)
        .unwrap_or_else(|_| ApolloModuleMessage::Unsupported(name.to_string()));
    Ok(JsonModuleMessage {
        request_id,
        message,
    })
}

fn block_location_json(loc: &BlockLocation) -> Value {
    json!({
        "world": loc.world, "x": loc.x, "y": loc.y, "z": loc.z,
    })
}

fn duration_json(d: Duration) -> Value {
    json!({ "seconds": d.seconds, "nanos": d.nanos })
}

// ---------------------------------------------------------------------------------------------
// Inbound plugin-message handling (pure; the serve loop does I/O)
// ---------------------------------------------------------------------------------------------

/// What the mock does with one inbound plugin message.
#[derive(Debug, Clone, PartialEq)]
pub enum InboundAction {
    /// Normalised one-line summary to print.
    Summary(String),
    /// Client `REGISTER` received: channels offered + intersection to use.
    Registered {
        offered: Vec<String>,
        intersection: Vec<String>,
    },
    /// Refused before parsing (oversized / malformed): print and drop/close.
    Refused(String),
    /// Channel carries nothing the mock decodes; summary only.
    Ignored(String),
}

/// Per-session state carried across inbound messages.
#[derive(Debug, Clone, Default)]
pub struct Session {
    /// Channels the client announced in its `REGISTER` (empty until then).
    pub client_channels: Vec<String>,
    /// Intersection of [`SUPPORTED_CHANNELS`] with the client's list.
    pub intersection: Vec<String>,
    pub registered: bool,
}

impl Session {
    pub fn new() -> Self {
        Self::default()
    }
}

/// Handle one inbound plugin message (`channel`, raw payload after the
/// channel string). Bounded: a payload over [`MAX_PLUGIN_PAYLOAD`] is
/// refused by length before any decode is attempted.
pub fn handle_inbound(session: &mut Session, channel: &str, payload: &[u8]) -> InboundAction {
    if payload.len() > MAX_PLUGIN_PAYLOAD {
        return InboundAction::Refused(format!(
            "payload too large ({n} bytes, cap {MAX_PLUGIN_PAYLOAD}) on {channel}",
            n = payload.len()
        ));
    }
    match channel {
        REGISTER_CHANNEL => {
            if payload.len() > MAX_REGISTER_BYTES {
                return InboundAction::Refused(format!(
                    "REGISTER payload too large ({n} bytes, cap {MAX_REGISTER_BYTES})",
                    n = payload.len()
                ));
            }
            let offered = parse_register_channels(payload);
            let intersection = intersection(&SUPPORTED_CHANNELS, &offered);
            session.client_channels = offered.clone();
            session.intersection = intersection.clone();
            session.registered = true;
            InboundAction::Registered {
                offered,
                intersection,
            }
        }
        CHANNEL => match apollo::decode_any_ext(payload) {
            Ok(message) => InboundAction::Summary(format!(
                "in {CHANNEL} {} type={}",
                message.summary(),
                message.type_name()
            )),
            Err(err) => InboundAction::Refused(format!("in {CHANNEL} decode failed: {err}")),
        },
        JSON_CHANNEL => match json_decode(payload) {
            Ok(message) if !message.is_unsupported() => InboundAction::Summary(format!(
                "in {JSON_CHANNEL} {} type={}",
                message.message.summary(),
                message.type_name()
            )),
            // Families without an `ApolloAnyMessage` JSON arm still have a
            // typed module aggregate arm; try that before reporting unsupported.
            other => {
                if let Ok(module) = json_decode_module(payload) {
                    if !module.is_unsupported() {
                        return InboundAction::Summary(format!(
                            "in {JSON_CHANNEL} {} type={}",
                            module.message.summary(),
                            module.type_name()
                        ));
                    }
                }
                match other {
                    Ok(message) => InboundAction::Summary(format!(
                        "in {JSON_CHANNEL} {} type={}",
                        message.message.summary(),
                        message.type_name()
                    )),
                    Err(err) => {
                        InboundAction::Refused(format!("in {JSON_CHANNEL} decode failed: {err}"))
                    }
                }
            }
        },
        LEGACY_CHANNEL => InboundAction::Ignored(format!(
            "in {LEGACY_CHANNEL} {} bytes (legacy channel not decoded by the mock)",
            payload.len()
        )),
        other => InboundAction::Ignored(format!(
            "in {other} {} bytes (unknown channel)",
            payload.len()
        )),
    }
}

/// Normalised one-line summary for a decoded message (server push direction).
pub fn summary_line(channel: &str, message: &ApolloAnyMessage) -> String {
    format!("out {channel} {} type={}", message.summary(), message.type_name())
}

// ---------------------------------------------------------------------------------------------
// Scripted scenarios
// ---------------------------------------------------------------------------------------------

/// One scripted step: an Apollo message to push at the client.
#[derive(Debug, Clone, PartialEq)]
pub struct ScenarioMessage {
    pub message: ApolloAnyMessage,
    /// `"binary"` (default), `"json"`, or `"auto"` (json when the family has
    /// a JSON arm and the intersection offers `apollo:json`).
    pub encoding: String,
}

/// Errors loading a scenario file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ScenarioError {
    Io(String),
    InvalidJson(String),
    TooManySteps(usize),
    UnknownFamily(String),
    UnknownAction { family: String, action: String },
    BadField { step: usize, field: &'static str, reason: String },
    /// A runner step name outside the supported set.
    UnknownStep { step: usize, name: String },
    /// A step or the top-level object carried a field the format does not define.
    UnknownField { step: usize, step_name: String, field: String },
    /// A required field was absent.
    MissingField { step: usize, step_name: String, field: &'static str },
    /// A field was present with an unusable value.
    BadValue { step: usize, step_name: String, field: &'static str, reason: String },
    /// Scenario JSON or its embedded fixture/raw bytes exceed the load caps.
    ScriptTooLarge(usize),
}

impl fmt::Display for ScenarioError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(msg) => write!(f, "scenario: {msg}"),
            Self::InvalidJson(msg) => write!(f, "scenario: invalid JSON: {msg}"),
            Self::TooManySteps(n) => {
                write!(f, "scenario: {n} steps exceeds cap {MAX_SCENARIO_STEPS}")
            }
            Self::UnknownFamily(fam) => write!(f, "scenario: unknown family '{fam}'"),
            Self::UnknownAction { family, action } => {
                write!(f, "scenario: unknown action '{action}' for family '{family}'")
            }
            Self::BadField { step, field, reason } => {
                write!(f, "scenario: step {step} field '{field}': {reason}")
            }
            Self::UnknownStep { step, name } => {
                write!(f, "scenario: step {step}: unknown step '{name}'")
            }
            Self::UnknownField { step, step_name, field } => write!(
                f,
                "scenario: step {step} ({step_name}): unknown field '{field}'"
            ),
            Self::MissingField { step, step_name, field } => write!(
                f,
                "scenario: step {step} ({step_name}): missing field '{field}'"
            ),
            Self::BadValue { step, step_name, field, reason } => write!(
                f,
                "scenario: step {step} ({step_name}): field '{field}' {reason}"
            ),
            Self::ScriptTooLarge(n) => {
                write!(f, "scenario: {n} bytes exceeds the load cap")
            }
        }
    }
}

impl std::error::Error for ScenarioError {}

/// Load a scenario file: a JSON array of step objects
/// (`{"family":"waypoint","action":"display", ...params}`).
/// Bounded by [`MAX_SCENARIO_STEPS`], checked before per-step decoding.
pub fn load_scenario(path: &str) -> Result<Vec<ScenarioMessage>, ScenarioError> {
    let text = std::fs::read_to_string(path).map_err(|e| ScenarioError::Io(e.to_string()))?;
    let value: Value =
        serde_json::from_str(&text).map_err(|e| ScenarioError::InvalidJson(e.to_string()))?;
    let steps = value
        .as_array()
        .ok_or_else(|| ScenarioError::InvalidJson("top level is not an array".into()))?;
    if steps.len() > MAX_SCENARIO_STEPS {
        return Err(ScenarioError::TooManySteps(steps.len()));
    }
    let mut out = Vec::with_capacity(steps.len());
    for (index, step) in steps.iter().enumerate() {
        out.push(parse_step(index, step)?);
    }
    Ok(out)
}

fn step_str<'a>(step: &'a Value, index: usize, field: &'static str) -> Result<&'a str, ScenarioError> {
    step.get(field)
        .and_then(Value::as_str)
        .ok_or_else(|| ScenarioError::BadField {
            step: index,
            field,
            reason: "missing or not a string".into(),
        })
}

fn opt_string(step: &Value, field: &str, default: &str) -> String {
    step.get(field)
        .and_then(Value::as_str)
        .unwrap_or(default)
        .to_string()
}

fn opt_i64(step: &Value, field: &str, default: i64) -> i64 {
    step.get(field)
        .and_then(|v| v.as_i64().or_else(|| v.as_str().and_then(|s| s.parse().ok())))
        .unwrap_or(default)
}

fn opt_bool(step: &Value, field: &str, default: bool) -> bool {
    step.get(field).and_then(Value::as_bool).unwrap_or(default)
}

fn opt_f64(step: &Value, field: &str, default: f64) -> f64 {
    step.get(field)
        .and_then(|v| v.as_f64().or_else(|| v.as_str().and_then(|s| s.parse().ok())))
        .unwrap_or(default)
}

fn block_location(step: &Value) -> BlockLocation {
    BlockLocation {
        world: opt_string(step, "world", "world"),
        x: opt_i64(step, "x", 0) as i32,
        y: opt_i64(step, "y", 64) as i32,
        z: opt_i64(step, "z", 0) as i32,
    }
}

fn opt_color(step: &Value, field: &str) -> Option<u32> {
    step.get(field).and_then(|v| {
        v.as_i64()
            .or_else(|| v.as_str().and_then(|s| s.parse::<i64>().ok()))
            .map(|n| n as i32 as u32)
    })
}

fn duration_seconds(step: &Value, field: &str) -> Option<Duration> {
    let secs = step.get(field)?.as_f64()?;
    Some(Duration::from_millis((secs * 1000.0).round() as i64))
}

fn uuid_from(step: &Value, hi_field: &str, lo_field: &str) -> Option<Uuid> {
    let hi = step.get(hi_field).and_then(Value::as_u64);
    let lo = step.get(lo_field).and_then(Value::as_u64);
    match (hi, lo) {
        (Some(hi), Some(lo)) => Some(Uuid {
            high64: hi,
            low64: lo,
        }),
        _ => None,
    }
}

fn parse_step(index: usize, step: &Value) -> Result<ScenarioMessage, ScenarioError> {
    let family = step_str(step, index, "family")?;
    let action = step_str(step, index, "action")?;
    let encoding = opt_string(step, "encoding", "auto");
    let bad_action = || ScenarioError::UnknownAction {
        family: family.to_string(),
        action: action.to_string(),
    };
    let name = |step: &Value| step_str(step, index, "name").unwrap_or_default().to_string();
    let id = |step: &Value| step_str(step, index, "id").unwrap_or_default().to_string();

    let message = match family {
        "waypoint" => match action {
            "display" => ApolloAnyMessage::Waypoint(ApolloMessage::Display(DisplayWaypoint {
                name: name(step),
                location: block_location(step),
                color: opt_color(step, "color"),
                prevent_removal: opt_bool(step, "preventRemoval", false),
                hidden: opt_bool(step, "hidden", false),
                show_beam: opt_bool(step, "showBeam", false),
                highlight_block: opt_bool(step, "highlightBlock", false),
                highlight_block_line_width: opt_f64(step, "highlightBlockLineWidth", 0.0) as f32,
                style: None,
            })),
            "show" => ApolloAnyMessage::Waypoint(ApolloMessage::Show(name(step))),
            "hide" => ApolloAnyMessage::Waypoint(ApolloMessage::Hide(name(step))),
            "remove" => ApolloAnyMessage::Waypoint(ApolloMessage::Remove(name(step))),
            "reset" => ApolloAnyMessage::Waypoint(ApolloMessage::Reset),
            _ => return Err(bad_action()),
        },
        "beam" => match action {
            "display" => ApolloAnyMessage::Beam(BeamMessage::Display(DisplayBeaconBeam {
                id: id(step),
                color: opt_color(step, "color"),
                location: Some(block_location(step)),
            })),
            "remove" => ApolloAnyMessage::Beam(BeamMessage::Remove(id(step))),
            "reset" => ApolloAnyMessage::Beam(BeamMessage::Reset),
            _ => return Err(bad_action()),
        },
        "border" => match action {
            "display" => ApolloAnyMessage::Border(BorderMessage::Display(DisplayBorder {
                id: id(step),
                world: opt_string(step, "world", "world"),
                cancel_entry: opt_bool(step, "cancelEntry", false),
                cancel_exit: opt_bool(step, "cancelExit", false),
                can_shrink_or_expand: opt_bool(step, "canShrinkOrExpand", false),
                color: opt_color(step, "color"),
                bounds: Some(Cuboid2D {
                    min_x: opt_f64(step, "minX", -100.0),
                    min_z: opt_f64(step, "minZ", -100.0),
                    max_x: opt_f64(step, "maxX", 100.0),
                    max_z: opt_f64(step, "maxZ", 100.0),
                }),
                duration_ticks: opt_i64(step, "durationTicks", 0) as i32,
            })),
            "remove" => ApolloAnyMessage::Border(BorderMessage::Remove(id(step))),
            "reset" => ApolloAnyMessage::Border(BorderMessage::Reset),
            _ => return Err(bad_action()),
        },
        "cooldown" => match action {
            "display" => ApolloAnyMessage::Cooldown(CooldownMessage::Display(DisplayCooldown {
                name: name(step),
                duration: duration_seconds(step, "durationSeconds")
                    .or_else(|| duration_seconds(step, "duration")),
                icon: None,
                style: None,
            })),
            "remove" => ApolloAnyMessage::Cooldown(CooldownMessage::Remove(name(step))),
            "reset" => ApolloAnyMessage::Cooldown(CooldownMessage::Reset),
            _ => return Err(bad_action()),
        },
        "notification" => match action {
            "display" => ApolloAnyMessage::Notification(NotificationMessage::Display(
                DisplayNotification {
                    title: opt_string(step, "title", ""),
                    description: opt_string(step, "description", ""),
                    resource_location: opt_string(step, "resourceLocation", ""),
                    display_time: duration_seconds(step, "displaySeconds"),
                    title_adventure_json_lines: opt_string(step, "titleAdventureJsonLines", ""),
                    description_adventure_json_lines: opt_string(
                        step,
                        "descriptionAdventureJsonLines",
                        "",
                    ),
                    icon: None,
                },
            )),
            "reset" => ApolloAnyMessage::Notification(NotificationMessage::Reset),
            _ => return Err(bad_action()),
        },
        "title" => match action {
            "display" => {
                let kind = opt_string(step, "titleType", "title");
                let title_type = match kind.to_ascii_lowercase().as_str() {
                    "title" | "1" => TitleType::Title as i32,
                    "subtitle" | "2" => TitleType::Subtitle as i32,
                    _ => opt_i64(step, "titleType", 0) as i32,
                };
                ApolloAnyMessage::Title(TitleMessage::Display(DisplayTitle {
                    title_type,
                    message: None,
                    scale: opt_f64(step, "scale", 1.0) as f32,
                    fade_in_time: duration_seconds(step, "fadeInSeconds"),
                    display_time: duration_seconds(step, "displaySeconds"),
                    fade_out_time: duration_seconds(step, "fadeOutSeconds"),
                    adventure_json_message: opt_string(step, "adventureJsonMessage", ""),
                    interpolation_scale: opt_f64(step, "interpolationScale", 0.0) as f32,
                    interpolation_rate: opt_f64(step, "interpolationRate", 0.0) as f32,
                }))
            }
            "reset" => ApolloAnyMessage::Title(TitleMessage::Reset),
            _ => return Err(bad_action()),
        },
        "team" => match action {
            "update" => {
                let mut members = Vec::new();
                if let Some(items) = step.get("members").and_then(Value::as_array) {
                    for item in items {
                        members.push(TeamMember {
                            player_uuid: uuid_from(item, "uuidHigh", "uuidLow"),
                            player_display_name: None,
                            location: Some(Location {
                                world: opt_string(item, "world", "world"),
                                x: opt_f64(item, "x", 0.0),
                                y: opt_f64(item, "y", 64.0),
                                z: opt_f64(item, "z", 0.0),
                            }),
                            marker_color: opt_color(item, "markerColor"),
                            adventure_json_player_name: opt_string(
                                item,
                                "adventureJsonPlayerName",
                                "",
                            ),
                        });
                    }
                }
                ApolloAnyMessage::Team(TeamMessage::Update(UpdateTeamMembers { members }))
            }
            "reset" => ApolloAnyMessage::Team(TeamMessage::Reset),
            _ => return Err(bad_action()),
        },
        "staffmod" => {
            let mods = parse_staff_mods(step);
            match action {
                "enable" => ApolloAnyMessage::StaffMod(StaffModMessage::Enable(
                    apollo::EnableStaffMods {
                        staff_mods: mods,
                        enabled_by_default: opt_bool(step, "enabledByDefault", false),
                    },
                )),
                "disable" => ApolloAnyMessage::StaffMod(StaffModMessage::Disable(
                    apollo::DisableStaffMods { staff_mods: mods },
                )),
                _ => return Err(bad_action()),
            }
        }
        "cosmetic" => {
            let npc_uuid = uuid_from(step, "npcUuidHigh", "npcUuidLow");
            match action {
                "equip" => {
                    let mut cosmetics = Vec::new();
                    if let Some(items) = step.get("cosmetics").and_then(Value::as_array) {
                        for item in items {
                            cosmetics.push(apollo::Cosmetic {
                                id: opt_i64(item, "id", 0) as i32,
                                options: None,
                            });
                        }
                    }
                    ApolloAnyMessage::Cosmetic(CosmeticMessage::EquipNpcCosmetics(
                        apollo::EquipNpcCosmetics {
                            npc_uuid,
                            cosmetics,
                            copy_local_cosmetics: opt_bool(step, "copyLocalCosmetics", false),
                        },
                    ))
                }
                "unequip" => {
                    let ids = step
                        .get("cosmeticIds")
                        .and_then(Value::as_array)
                        .map(|items| {
                            items
                                .iter()
                                .filter_map(Value::as_i64)
                                .map(|n| n as i32)
                                .collect()
                        })
                        .unwrap_or_default();
                    ApolloAnyMessage::Cosmetic(CosmeticMessage::UnequipNpcCosmetics(
                        apollo::UnequipNpcCosmetics {
                            npc_uuid,
                            cosmetic_ids: ids,
                        },
                    ))
                }
                "resetNpc" | "reset_npc" => ApolloAnyMessage::Cosmetic(
                    CosmeticMessage::ResetNpcCosmetics(apollo::ResetNpcCosmetics { npc_uuid }),
                ),
                "startEmote" | "start_emote" => ApolloAnyMessage::Cosmetic(
                    CosmeticMessage::StartNpcEmote(apollo::StartNpcEmote {
                        npc_uuid,
                        emote: Some(apollo::Emote {
                            id: opt_i64(step, "emoteId", 0) as i32,
                            metadata: opt_i64(step, "metadata", 0) as i32,
                        }),
                    }),
                ),
                "stopEmote" | "stop_emote" => ApolloAnyMessage::Cosmetic(
                    CosmeticMessage::StopNpcEmote(apollo::StopNpcEmote { npc_uuid }),
                ),
                "resetEmotes" | "reset_emotes" => {
                    ApolloAnyMessage::Cosmetic(CosmeticMessage::ResetNpcEmotes)
                }
                "displaySpray" | "display_spray" => ApolloAnyMessage::Cosmetic(
                    CosmeticMessage::DisplaySpray(apollo::DisplaySpray {
                        spray_id: opt_i64(step, "sprayId", 0) as i32,
                        location: Some(block_location(step)),
                        facing: opt_i64(step, "facing", 0) as i32,
                        rotation: opt_f64(step, "rotation", 0.0) as f32,
                        duration: duration_seconds(step, "durationSeconds"),
                    }),
                ),
                "removeSpray" | "remove_spray" => ApolloAnyMessage::Cosmetic(
                    CosmeticMessage::RemoveSpray(apollo::RemoveSpray {
                        spray_id: opt_i64(step, "sprayId", 0) as i32,
                        location: Some(block_location(step)),
                    }),
                ),
                "resetSprays" | "reset_sprays" => {
                    ApolloAnyMessage::Cosmetic(CosmeticMessage::ResetSprays)
                }
                _ => return Err(bad_action()),
            }
        }
        other => return Err(ScenarioError::UnknownFamily(other.to_string())),
    };
    Ok(ScenarioMessage {
        message,
        encoding,
    })
}

fn parse_staff_mods(step: &Value) -> Vec<i32> {
    let Some(items) = step.get("mods").and_then(Value::as_array) else {
        return Vec::new();
    };
    items
        .iter()
        .filter_map(|item| match item {
            Value::Number(n) => n.as_i64().map(|v| v as i32),
            Value::String(s) => match s.to_ascii_lowercase().as_str() {
                "xray" => Some(apollo::StaffMod::Xray as i32),
                "bhop" => Some(apollo::StaffMod::Bhop as i32),
                "nametags" => Some(apollo::StaffMod::Nametags as i32),
                _ => s.parse::<i32>().ok(),
            },
            _ => None,
        })
        .collect()
}

/// Pick the channel + payload for one scenario step given the session
/// intersection. `binary` needs `lunar:apollo`, `json` needs `apollo:json`
/// (and a JSON-supported family); `auto` prefers binary. Returns `None`
/// with the reason printed by the caller when no route is offered.
pub fn route(step: &ScenarioMessage, intersection: &[String]) -> Option<(&'static str, Vec<u8>)> {
    let want_json = match step.encoding.as_str() {
        "json" => true,
        "auto" => {
            agent_supports(step.message.type_name(), true)
                && offers(intersection, JSON_CHANNEL)
                && !offers(intersection, CHANNEL)
        }
        _ => false,
    };
    if want_json {
        offers(intersection, JSON_CHANNEL)
            .then(|| json_encode(&step.message))
            .flatten()
            .map(|payload| (JSON_CHANNEL, payload))
    } else {
        offers(intersection, CHANNEL)
            .then(|| apollo::encode_any_ext(&step.message))
            .flatten()
            .map(|payload| (CHANNEL, payload))
    }
}

/// Scenario property bag helper kept for the serve loop's summary output.
pub fn empty_properties() -> BTreeMap<String, String> {
    BTreeMap::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    // -- REGISTER intersection -------------------------------------------------

    #[test]
    fn intersection_ours_subset_of_theirs() {
        let theirs: Vec<String> = ["lunar:apollo", "apollo:json", "lunarclient:pm", "extra"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        assert_eq!(
            intersection(&SUPPORTED_CHANNELS, &theirs),
            vec!["lunar:apollo", "apollo:json", "lunarclient:pm"]
        );
    }

    #[test]
    fn intersection_theirs_subset_of_ours() {
        let theirs = vec!["apollo:json".to_string()];
        assert_eq!(
            intersection(&SUPPORTED_CHANNELS, &theirs),
            vec!["apollo:json"]
        );
    }

    #[test]
    fn intersection_disjoint_is_empty() {
        let theirs: Vec<String> = ["fml:handshake", "minecraft:brand"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        assert!(intersection(&SUPPORTED_CHANNELS, &theirs).is_empty());
        assert!(intersection(&SUPPORTED_CHANNELS, &[]).is_empty());
    }

    #[test]
    fn intersection_superset_both_ways_keeps_our_order() {
        // Theirs is a strict superset, listed in reverse order: output must
        // follow OUR announcement order, not theirs.
        let theirs: Vec<String> = [
            "lunarclient:pm",
            "apollo:json",
            "unrelated",
            "lunar:apollo",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect();
        assert_eq!(
            intersection(&SUPPORTED_CHANNELS, &theirs),
            vec!["lunar:apollo", "apollo:json", "lunarclient:pm"]
        );
        // And ours as a superset of a reordered theirs.
        let theirs2 = vec!["lunarclient:pm".to_string(), "lunar:apollo".to_string()];
        assert_eq!(
            intersection(&SUPPORTED_CHANNELS, &theirs2),
            vec!["lunar:apollo", "lunarclient:pm"]
        );
        // Duplicates in theirs do not duplicate the overlap.
        let dup = vec!["lunar:apollo".to_string(), "lunar:apollo".to_string()];
        assert_eq!(intersection(&SUPPORTED_CHANNELS, &dup), vec!["lunar:apollo"]);
    }

    #[test]
    fn register_payload_round_trips() {
        let payload = register_payload(&SUPPORTED_CHANNELS.iter().map(|s| s.to_string()).collect::<Vec<_>>());
        assert_eq!(payload, b"lunar:apollo\0apollo:json\0lunarclient:pm".to_vec());
        assert_eq!(parse_register_channels(&payload), SUPPORTED_CHANNELS.to_vec());
    }

    // -- binary round-trips, one per supported scenario family ----------------

    fn round_trip(message: ApolloAnyMessage) {
        let bytes = apollo::encode_any_ext(&message).expect("encodes");
        assert!(bytes.len() <= MAX_PLUGIN_PAYLOAD);
        let decoded = apollo::decode_any_ext(&bytes).expect("decodes");
        assert_eq!(decoded, message);
    }

    #[test]
    fn binary_round_trips_each_scenario_family() {
        round_trip(ApolloAnyMessage::Waypoint(ApolloMessage::Display(DisplayWaypoint {
            name: "Rally".into(),
            location: BlockLocation {
                world: "world".into(),
                x: 120,
                y: 64,
                z: -340,
            },
            color: Some(0xffff_5500),
            prevent_removal: true,
            hidden: false,
            show_beam: true,
            highlight_block: true,
            highlight_block_line_width: 2.5,
            style: None,
        })));
        round_trip(ApolloAnyMessage::Waypoint(ApolloMessage::Show("A".into())));
        round_trip(ApolloAnyMessage::Waypoint(ApolloMessage::Reset));
        round_trip(ApolloAnyMessage::Beam(BeamMessage::Display(DisplayBeaconBeam {
            id: "spawn".into(),
            color: Some(0x00ff_0000),
            location: Some(BlockLocation {
                world: "world".into(),
                x: 1,
                y: 2,
                z: 3,
            }),
        })));
        round_trip(ApolloAnyMessage::Beam(BeamMessage::Reset));
        round_trip(ApolloAnyMessage::Border(BorderMessage::Display(DisplayBorder {
            id: "arena".into(),
            world: "world".into(),
            cancel_entry: true,
            cancel_exit: false,
            can_shrink_or_expand: true,
            color: Some(0x0000_ff00),
            bounds: Some(Cuboid2D {
                min_x: -100.0,
                min_z: -100.0,
                max_x: 100.0,
                max_z: 100.0,
            }),
            duration_ticks: 200,
        })));
        round_trip(ApolloAnyMessage::Border(BorderMessage::Reset));
        round_trip(ApolloAnyMessage::Cooldown(CooldownMessage::Display(
            DisplayCooldown {
                name: "dash".into(),
                duration: Some(Duration::from_millis(5_500)),
                icon: None,
                style: None,
            },
        )));
        round_trip(ApolloAnyMessage::Notification(NotificationMessage::Display(
            DisplayNotification {
                title: "Hello".into(),
                description: "world".into(),
                resource_location: "textures/gui/icon.png".into(),
                display_time: Some(Duration::from_millis(2_500)),
                title_adventure_json_lines: "[{\"text\":\"Hello\"}]".into(),
                description_adventure_json_lines: "[]".into(),
                icon: None,
            },
        )));
        round_trip(ApolloAnyMessage::Title(TitleMessage::Display(DisplayTitle {
            title_type: TitleType::Subtitle as i32,
            message: None,
            scale: 1.25,
            fade_in_time: Some(Duration::from_seconds(1)),
            display_time: Some(Duration::from_seconds(3)),
            fade_out_time: Some(Duration::from_seconds(1)),
            adventure_json_message: "{\"text\":\"sub\"}".into(),
            interpolation_scale: 0.5,
            interpolation_rate: 2.0,
        })));
        round_trip(ApolloAnyMessage::Team(TeamMessage::Update(UpdateTeamMembers {
            members: vec![TeamMember {
                player_uuid: Some(Uuid {
                    high64: 1,
                    low64: 2,
                }),
                player_display_name: None,
                location: Some(Location {
                    world: "world".into(),
                    x: 1.5,
                    y: 2.5,
                    z: 3.5,
                }),
                marker_color: Some(255),
                adventure_json_player_name: "[\"a\"]".into(),
            }],
        })));
        round_trip(ApolloAnyMessage::StaffMod(StaffModMessage::Enable(
            apollo::EnableStaffMods {
                staff_mods: vec![
                    apollo::StaffMod::Xray as i32,
                    apollo::StaffMod::Nametags as i32,
                ],
                enabled_by_default: true,
            },
        )));
        round_trip(ApolloAnyMessage::StaffMod(StaffModMessage::Disable(
            apollo::DisableStaffMods {
                staff_mods: vec![apollo::StaffMod::Bhop as i32],
            },
        )));
        round_trip(ApolloAnyMessage::Cosmetic(CosmeticMessage::EquipNpcCosmetics(
            apollo::EquipNpcCosmetics {
                npc_uuid: Some(Uuid {
                    high64: 7,
                    low64: 8,
                }),
                cosmetics: vec![apollo::Cosmetic {
                    id: 42,
                    options: Some(apollo::CosmeticOptions::Hat(apollo::HatOptions {
                        show_over_helmet: true,
                        show_over_skin_layer: false,
                        height_offset: 0.5,
                    })),
                }],
                copy_local_cosmetics: false,
            },
        )));
        round_trip(ApolloAnyMessage::Cosmetic(CosmeticMessage::ResetSprays));
    }

    // -- JSON round-trips for the JSON-supported families ----------------------

    fn json_round_trip(message: ApolloAnyMessage) {
        let bytes = json_encode(&message).expect("json-encodes");
        let decoded = json_decode(&bytes).expect("json-decodes");
        assert_eq!(decoded.message, message);
    }

    #[test]
    fn json_round_trips_supported_families() {
        json_round_trip(ApolloAnyMessage::Waypoint(ApolloMessage::Display(
            DisplayWaypoint {
                name: "Rally".into(),
                location: BlockLocation {
                    world: "world".into(),
                    x: 120,
                    y: 64,
                    z: -340,
                },
                color: Some(0xffff_5500),
                prevent_removal: true,
                hidden: false,
                show_beam: true,
                highlight_block: true,
                highlight_block_line_width: 2.5,
                style: None,
            },
        )));
        json_round_trip(ApolloAnyMessage::Waypoint(ApolloMessage::Reset));
        json_round_trip(ApolloAnyMessage::Beam(BeamMessage::Display(DisplayBeaconBeam {
            id: "spawn".into(),
            color: Some(0x00ff_0000),
            location: Some(BlockLocation {
                world: "world".into(),
                x: 1,
                y: 2,
                z: 3,
            }),
        })));
        json_round_trip(ApolloAnyMessage::Cooldown(CooldownMessage::Display(
            DisplayCooldown {
                name: "dash".into(),
                duration: Some(Duration::from_millis(5_500)),
                icon: None,
                style: None,
            },
        )));
        json_round_trip(ApolloAnyMessage::Notification(NotificationMessage::Display(
            DisplayNotification {
                title: "Hello".into(),
                description: "world".into(),
                resource_location: "textures/gui/icon.png".into(),
                display_time: Some(Duration::from_millis(2_500)),
                title_adventure_json_lines: "[{\"text\":\"Hello\"}]".into(),
                description_adventure_json_lines: "[]".into(),
                icon: None,
            },
        )));
        json_round_trip(ApolloAnyMessage::Title(TitleMessage::Display(DisplayTitle {
            title_type: TitleType::Subtitle as i32,
            message: None,
            scale: 1.25,
            fade_in_time: Some(Duration::from_seconds(1)),
            display_time: Some(Duration::from_seconds(3)),
            fade_out_time: Some(Duration::from_seconds(1)),
            adventure_json_message: "{\"text\":\"sub\"}".into(),
            interpolation_scale: 0.5,
            interpolation_rate: 2.0,
        })));
        json_round_trip(ApolloAnyMessage::Team(TeamMessage::Update(UpdateTeamMembers {
            members: vec![TeamMember {
                player_uuid: Some(Uuid {
                    high64: 1,
                    low64: 2,
                }),
                player_display_name: None,
                location: Some(Location {
                    world: "world".into(),
                    x: 1.5,
                    y: 2.5,
                    z: 3.5,
                }),
                marker_color: Some(255),
                adventure_json_player_name: "[\"a\"]".into(),
            }],
        })));
        // Types with no agent JSON arm must not silently encode as JSON.
        assert!(json_encode(&ApolloAnyMessage::Border(BorderMessage::Reset)).is_none());
        assert!(
            json_encode(&ApolloAnyMessage::StaffMod(StaffModMessage::Enable(
                apollo::EnableStaffMods {
                    staff_mods: vec![],
                    enabled_by_default: false,
                }
            )))
            .is_none()
        );
    }

    // -- refused frames ---------------------------------------------------------

    #[test]
    fn malformed_frames_are_refused_not_parsed() {
        let mut session = Session::new();
        // Oversized payload: refused by length before any decode.
        let big = vec![0u8; MAX_PLUGIN_PAYLOAD + 1];
        assert!(matches!(
            handle_inbound(&mut session, CHANNEL, &big),
            InboundAction::Refused(_)
        ));
        // Truncated Any envelope.
        assert!(matches!(
            handle_inbound(&mut session, CHANNEL, &[0x0a, 0x7f, b'a']),
            InboundAction::Refused(_)
        ));
        // Garbage varints.
        assert!(matches!(
            handle_inbound(&mut session, CHANNEL, &[0xff; 11]),
            InboundAction::Refused(_)
        ));
        // Missing type_url.
        assert!(matches!(
            handle_inbound(&mut session, CHANNEL, &[]),
            InboundAction::Refused(_)
        ));
        // Malformed JSON.
        assert!(matches!(
            handle_inbound(&mut session, JSON_CHANNEL, br#"{"@type":123}"#),
            InboundAction::Refused(_)
        ));
        assert_eq!(
            json_decode(&[0xff, 0xfe]),
            Err(JsonMockError::InvalidUtf8)
        );
        // Oversized REGISTER.
        let huge_register = vec![b'a'; MAX_REGISTER_BYTES + 1];
        assert!(matches!(
            handle_inbound(&mut session, REGISTER_CHANNEL, &huge_register),
            InboundAction::Refused(_)
        ));
    }

    #[test]
    fn inbound_register_records_offered_and_intersection() {
        let mut session = Session::new();
        let action = handle_inbound(
            &mut session,
            REGISTER_CHANNEL,
            b"apollo:json\0lunar:apollo\0other",
        );
        assert_eq!(
            action,
            InboundAction::Registered {
                offered: vec![
                    "apollo:json".to_string(),
                    "lunar:apollo".to_string(),
                    "other".to_string()
                ],
                intersection: vec!["lunar:apollo".to_string(), "apollo:json".to_string()],
            }
        );
        assert!(session.registered);
    }

    #[test]
    fn inbound_handshake_decodes_as_summary() {
        let mut session = Session::new();
        let handshake = apollo::encode_any_ext(&ApolloAnyMessage::PlayerHandshake(
            apollo::PlayerHandshake {
                minecraft_version: Some(apollo::MinecraftVersion {
                    r#enum: "v1_8_9".into(),
                }),
                lunar_client_version: Some(apollo::LunarClientVersion {
                    git_branch: "ojbs".into(),
                    git_commit: "dev".into(),
                    semver: "v0.1.0".into(),
                }),
                ..Default::default()
            },
        ))
        .expect("handshake encodes");
        match handle_inbound(&mut session, CHANNEL, &handshake) {
            InboundAction::Summary(line) => {
                assert!(line.contains("player handshake"), "line={line}");
                assert!(line.contains("v1_8_9"), "line={line}");
            }
            other => panic!("expected summary, got {other:?}"),
        }
    }

    #[test]
    fn family_matrix_matches_agent_match_arms() {
        // JSON-supported set is exactly the agent decode_json_message arms.
        let json_types: Vec<&str> = FAMILY_TYPES
            .iter()
            .filter(|f| f.json_supported)
            .map(|f| f.type_name)
            .collect();
        for expected in [
            apollo::DISPLAY_TYPE,
            apollo::SHOW_TYPE,
            apollo::HIDE_TYPE,
            apollo::REMOVE_TYPE,
            apollo::RESET_TYPE,
            apollo::DISPLAY_BEACON_BEAM_TYPE,
            apollo::REMOVE_BEACON_BEAM_TYPE,
            apollo::RESET_BEACON_BEAMS_TYPE,
            apollo::DISPLAY_COOLDOWN_TYPE,
            apollo::REMOVE_COOLDOWN_TYPE,
            apollo::RESET_COOLDOWNS_TYPE,
            apollo::DISPLAY_NOTIFICATION_TYPE,
            apollo::RESET_NOTIFICATIONS_TYPE,
            apollo::DISPLAY_TITLE_TYPE,
            apollo::RESET_TITLES_TYPE,
            apollo::UPDATE_TEAM_MEMBERS_TYPE,
            apollo::RESET_TEAM_MEMBERS_TYPE,
        ] {
            assert!(json_types.contains(&expected), "missing json type {expected}");
        }
        assert_eq!(json_types.len(), 17);
        // Border et al. have no JSON arm on the agent.
        assert!(!agent_supports(apollo::DISPLAY_BORDER_TYPE, true));
        assert!(agent_supports(apollo::DISPLAY_BORDER_TYPE, false));
        assert!(!agent_supports(apollo::ENABLE_STAFF_MODS_TYPE, true));
        assert!(!agent_supports(apollo::EQUIP_NPC_COSMETICS_TYPE, true));
        assert!(!agent_supports("lunarclient.apollo.bogus.v1.Nope", false));
        assert_eq!(family_of(apollo::DISPLAY_TYPE), "waypoint");
        assert_eq!(family_of(apollo::DISPLAY_BORDER_TYPE), "border");
    }

    #[test]
    fn scenario_parsing_and_routing() {
        let dir = std::env::temp_dir().join(format!("ojbs-mock-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("scenario.json");
        std::fs::write(
            &path,
            br#"[
              {"family":"waypoint","action":"display","name":"Rally","world":"world","x":120,"y":64,"z":-340,"color":-43176},
              {"family":"beam","action":"display","id":"spawn","color":16711680},
              {"family":"cooldown","action":"display","name":"dash","durationSeconds":5.5},
              {"family":"notification","action":"display","title":"Hi","displaySeconds":2.5},
              {"family":"title","action":"display","titleType":"subtitle","adventureJsonMessage":"sub"},
              {"family":"team","action":"update","members":[{"uuidHigh":1,"uuidLow":2,"adventureJsonPlayerName":"[\"a\"]"}]},
              {"family":"staffmod","action":"enable","mods":["xray","nametags"],"enabledByDefault":true},
              {"family":"border","action":"display","id":"arena","encoding":"json"},
              {"family":"cosmetic","action":"equip","npcUuidHigh":7,"npcUuidLow":8,"cosmetics":[{"id":42}]}
            ]"#,
        )
        .unwrap();
        let steps = load_scenario(path.to_str().unwrap()).unwrap();
        assert_eq!(steps.len(), 9);
        let _ = std::fs::remove_dir_all(&dir);

        // Binary route when the intersection offers it.
        let binary = intersection(&SUPPORTED_CHANNELS, &SUPPORTED_CHANNELS.iter().map(|s| s.to_string()).collect::<Vec<_>>());
        let (channel, payload) = route(&steps[0], &binary).expect("routes binary");
        assert_eq!(channel, CHANNEL);
        let decoded = apollo::decode_any_ext(&payload).unwrap();
        assert_eq!(decoded, steps[0].message);

        // Border step forced to json: no JSON route, agent would Unsupported it.
        assert!(route(&steps[7], &binary).is_none());

        // JSON-only intersection: json-supported families route as JSON,
        // binary-only families do not route at all.
        let json_only = vec!["apollo:json".to_string()];
        let (channel, payload) = route(&steps[2], &json_only).expect("routes json");
        assert_eq!(channel, JSON_CHANNEL);
        assert_eq!(json_decode(&payload).unwrap().message, steps[2].message);
        assert!(route(&steps[6], &json_only).is_none());
    }

    #[test]
    fn scenario_rejects_unknown_family_and_overlong() {
        let dir = std::env::temp_dir().join(format!("ojbs-mock-test2-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("bad.json");
        std::fs::write(&path, br#"[{"family":"nope","action":"display"}]"#).unwrap();
        assert!(matches!(
            load_scenario(path.to_str().unwrap()),
            Err(ScenarioError::UnknownFamily(_))
        ));
        let mut many = String::from("[");
        for i in 0..(MAX_SCENARIO_STEPS + 1) {
            if i > 0 {
                many.push(',');
            }
            many.push_str(r#"{"family":"waypoint","action":"reset"}"#);
        }
        many.push(']');
        std::fs::write(&path, many).unwrap();
        assert!(matches!(
            load_scenario(path.to_str().unwrap()),
            Err(ScenarioError::TooManySteps(_))
        ));
        let _ = std::fs::remove_dir_all(&dir);
    }

    // -- module binary round-trips ---------------------------------------------

    fn module_round_trip(message: ApolloModuleMessage) {
        let bytes = apollo::encode_any_module(&message).expect("encodes");
        assert!(bytes.len() <= MAX_PLUGIN_PAYLOAD);
        let decoded = apollo::decode_any_module(&bytes).expect("decodes");
        assert_eq!(decoded, message);
    }

    #[test]
    fn module_binary_round_trips_new_families() {
        module_round_trip(ApolloModuleMessage::Hologram(apollo::HologramMessage::Remove(
            "h".into(),
        )));
        module_round_trip(ApolloModuleMessage::Marker(apollo::MarkerMessage::Remove(
            "m".into(),
        )));
        module_round_trip(ApolloModuleMessage::Nametag(apollo::NametagMessage::ResetAll));
        module_round_trip(ApolloModuleMessage::Glow(apollo::GlowMessage::ResetAll));
        module_round_trip(ApolloModuleMessage::Limb(apollo::LimbMessage::ResetBody(
            apollo::ResetBodyPart::default(),
        )));
        module_round_trip(ApolloModuleMessage::Entity(apollo::EntityMessage::ResetFliped(
            apollo::ResetFlipedEntity::default(),
        )));
        module_round_trip(ApolloModuleMessage::Chat(apollo::ChatMessage::ResetButtons));
        module_round_trip(ApolloModuleMessage::ModSetting(
            apollo::ModSettingMessage::ModStatusRequest(apollo::ModStatusRequest {
                request_id: vec![1],
            }),
        ));
        module_round_trip(ApolloModuleMessage::ColoredFire(
            apollo::ColoredFireMessage::ResetAll,
        ));
        module_round_trip(ApolloModuleMessage::HeightLimit(
            apollo::HeightLimitMessage::Reset,
        ));
        module_round_trip(ApolloModuleMessage::PayNow(apollo::PayNowMessage::Open(
            apollo::OpenPayNowEmbeddedCheckout::default(),
        )));
        module_round_trip(ApolloModuleMessage::Tebex(apollo::TebexMessage::Open(
            apollo::OpenTebexEmbeddedCheckout::default(),
        )));
        module_round_trip(ApolloModuleMessage::TntCountdown(
            apollo::TntCountdownMessage::Set(apollo::SetTntCountdown::default()),
        ));
        module_round_trip(ApolloModuleMessage::TotemCounter(
            apollo::TotemCounterMessage::ResetAll,
        ));
        module_round_trip(ApolloModuleMessage::Vignette(apollo::VignetteMessage::Reset));
        module_round_trip(ApolloModuleMessage::Stopwatch(apollo::StopwatchMessage::ResetTimers));
        module_round_trip(ApolloModuleMessage::PingMarker(
            apollo::PingMarkerMessage::Reset,
        ));
        module_round_trip(ApolloModuleMessage::ServerLink(
            apollo::ServerLinkMessage::Reset,
        ));
        module_round_trip(ApolloModuleMessage::Inventory(
            apollo::InventoryMessage::Reset,
        ));
        module_round_trip(ApolloModuleMessage::Button(apollo::ButtonMessage::Content(
            apollo::ButtonContent::default(),
        )));
        module_round_trip(ApolloModuleMessage::NickHider(
            apollo::NickHiderMessage::Reset,
        ));
        module_round_trip(ApolloModuleMessage::RichPresence(
            apollo::RichPresenceMessage::Reset,
        ));
        module_round_trip(ApolloModuleMessage::Transfer(apollo::TransferMessage::PingRequest(
            apollo::PingRequest::default(),
        )));
    }

    // -- module JSON round-trips ----------------------------------------------

    fn module_json_round_trip(message: ApolloModuleMessage) {
        let bytes = json_encode_module(&message).expect("json-encodes");
        let decoded = json_decode_module(&bytes).expect("json-decodes");
        assert_eq!(decoded.message, message);
    }

    #[test]
    fn module_json_round_trips_new_families() {
        module_json_round_trip(ApolloModuleMessage::Hologram(apollo::HologramMessage::Remove(
            "h".into(),
        )));
        module_json_round_trip(ApolloModuleMessage::Marker(apollo::MarkerMessage::Remove(
            "m".into(),
        )));
        module_json_round_trip(ApolloModuleMessage::Nametag(apollo::NametagMessage::ResetAll));
        module_json_round_trip(ApolloModuleMessage::Glow(apollo::GlowMessage::ResetAll));
        module_json_round_trip(ApolloModuleMessage::Limb(apollo::LimbMessage::ResetBody(
            apollo::ResetBodyPart::default(),
        )));
        module_json_round_trip(ApolloModuleMessage::Entity(apollo::EntityMessage::ResetFliped(
            apollo::ResetFlipedEntity::default(),
        )));
        module_json_round_trip(ApolloModuleMessage::Chat(apollo::ChatMessage::ResetButtons));
        module_json_round_trip(ApolloModuleMessage::ModSetting(
            apollo::ModSettingMessage::ModStatusRequest(apollo::ModStatusRequest {
                request_id: vec![1],
            }),
        ));
        // Unsupported / unknown must not encode.
        assert!(json_encode_module(&ApolloModuleMessage::Unsupported(
            "nope".into()
        ))
        .is_none());
    }
}
