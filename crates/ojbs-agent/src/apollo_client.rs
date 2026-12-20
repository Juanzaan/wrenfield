//! Apollo client wire helpers: plugin-channel registration, the `PlayerHandshakeMessage`
//! `google.protobuf.Any` encoder, server `REGISTER` channel-list parsing and `apollo:json`
//! `@type` sniffing. Dependency-free: only the proto3 length-delimited subset these messages
//! use is implemented here.
//!
//! Schema (official protos vendored under `research/apollo/protos/`):
//! - `lunarclient/apollo/player/v1/handshake.proto`:
//!   `PlayerHandshakeMessage { 1 minecraft_version; 2 lunar_client_version; ... }`
//! - `lunarclient/apollo/common/v1/version.proto`:
//!   `MinecraftVersion { 1 string enum; }`
//!   `LunarClientVersion { 1 string git_branch; 2 string git_commit; 3 string semver; }`
//! - `google.protobuf.Any`: field 1 `type_url`, field 2 `value` (bytes of the message body).

use std::collections::BTreeMap;
use std::fmt;

use ojbs_core::apollo::{
    self, ApolloAnyMessage, ApolloMessage, BeamMessage, BlockLocation, BorderMessage, CooldownMessage,
    ConfigurableMessage, ConfigurableSettings, ConfigurableTarget, DisplayBeaconBeam, DisplayCooldown,
    DisplayNotification, DisplayTitle, DisplayWaypoint, Duration, Location, NotificationMessage,
    OverrideConfigurableSettings, TeamMember, TeamMessage, TitleMessage, UpdateTeamMembers, Uuid,
};
use serde_json::Value;

/// Binary Apollo plugin channel (also the presence/detection channel).
pub const CHANNEL: &str = apollo::CHANNEL;
/// Lightweight JSON Apollo channel.
pub const JSON_CHANNEL: &str = "apollo:json";
/// Legacy pre-Apollo Lunar channel; still part of the client's REGISTER list and a
/// handshake trigger when a server names it in its own REGISTER.
pub const LEGACY_CHANNEL: &str = "lunarclient:pm";
/// Badlion timers channel; part of Lunar's known client channel set but not
/// an Apollo channel (no handshake trigger).
pub const BADLION_TIMERS_CHANNEL: &str = "badlion:timers";
/// Apollo's server-transfer channel; registered by the client but not a handshake trigger.
pub const TRANSFER_CHANNEL: &str = "transfer:channel";
/// Vanilla plugin channel used for the channel-list exchange itself.
pub const REGISTER_CHANNEL: &str = "REGISTER";

/// Channels announced in our injected `REGISTER` packet, in order.
///
/// The five-channel list is what a working 1.8.9 Apollo client registers
/// (Moonlight `apollo/ApolloHandler.java:62-63`).
pub const REGISTER_CHANNELS: [&str; 5] = [
    CHANNEL,
    JSON_CHANNEL,
    LEGACY_CHANNEL,
    BADLION_TIMERS_CHANNEL,
    TRANSFER_CHANNEL,
];

/// Full channel set Lunar's client knows about (used for the `REGISTER` intersection reply).
pub const KNOWN_CHANNELS: [&str; 5] = [
    CHANNEL,
    JSON_CHANNEL,
    LEGACY_CHANNEL,
    BADLION_TIMERS_CHANNEL,
    TRANSFER_CHANNEL,
];

/// Channels whose presence in a server `REGISTER` triggers the handshake. `badlion:timers`
/// and `transfer:channel` are registered but are not Apollo channels.
pub const HANDSHAKE_TRIGGER_CHANNELS: [&str; 3] = [CHANNEL, JSON_CHANNEL, LEGACY_CHANNEL];

/// `REGISTER` payload: NUL-separated channel list, no trailing NUL (vanilla 1.8.9 protocol;
/// Lunar's `PluginMessageHandler` splits the incoming list on `\u0000`).
pub const REGISTER_PAYLOAD: &str =
    "lunar:apollo\0apollo:json\0lunarclient:pm\0badlion:timers\0transfer:channel";

/// Fully-qualified protobuf message name packed into the handshake `Any`.
pub const PLAYER_HANDSHAKE_TYPE: &str =
    "lunarclient.apollo.player.v1.PlayerHandshakeMessage";
/// `MinecraftVersion.enum` for 1.8.9, as the client sends it: `v1_8`.
///
/// Independent evidence: Lunar parses `1.8.9` to the id `v1_8` (research/41 §2 log
/// line "Launching Minecraft 1.8.9 v1_8 (parsed from 1.8.9)"), a working 1.8.9 Apollo
/// client sends `v1_8` (Moonlight `apollo/ApolloHandler.java:79`), and a scan of the
/// installed `lunar.jar` classes finds no `v1_8_9` literal. The `v1_8_9` in the proto
/// comment (`version.proto:8`) is an example, not the runtime id.
pub const MINECRAFT_VERSION: &str = "v1_8";
/// `LunarClientVersion` identity fields.
/// Left as the project's own identity: the production Lunar values come from
/// `LunarBuildData` + `Client.method19()` and are build/environment specific,
/// so they are not verifiable from the Reversal tree (D5).
pub const GIT_BRANCH: &str = "ojbs";
pub const GIT_COMMIT: &str = "dev";
pub const SEMVER: &str = "v0.1.0";

/// Upper bound for reading an inbound `apollo:json` payload (same 1 MiB cap as binary Apollo).
pub const MAX_JSON_BYTES: usize = apollo::MAX_MESSAGE_BYTES;
/// Upper bound for reading an inbound server `REGISTER` channel list.
pub const MAX_REGISTER_BYTES: usize = 4 * 1024;

/// The `REGISTER` payload bytes: five NUL-separated channels (see [`REGISTER_PAYLOAD`]).
pub fn register_payload() -> Vec<u8> {
    REGISTER_PAYLOAD.as_bytes().to_vec()
}

fn write_varint(out: &mut Vec<u8>, mut value: u64) {
    loop {
        let byte = (value & 0x7f) as u8;
        value >>= 7;
        if value == 0 {
            out.push(byte);
            return;
        }
        out.push(byte | 0x80);
    }
}

/// Length-delimited (wire type 2) field: tag, byte length, raw bytes.
fn write_len_delimited(out: &mut Vec<u8>, field_number: u32, bytes: &[u8]) {
    debug_assert!(field_number > 0);
    write_varint(out, ((field_number as u64) << 3) | 2);
    write_varint(out, bytes.len() as u64);
    out.extend_from_slice(bytes);
}

fn write_string(out: &mut Vec<u8>, field_number: u32, value: &str) {
    write_len_delimited(out, field_number, value.as_bytes());
}

/// `lunarclient.apollo.common.v1.MinecraftVersion { string enum = 1; }`
pub fn minecraft_version_message(version: &str) -> Vec<u8> {
    let mut out = Vec::new();
    write_string(&mut out, 1, version);
    out
}

/// `lunarclient.apollo.common.v1.LunarClientVersion { git_branch = 1; git_commit = 2; semver = 3; }`
pub fn lunar_client_version_message(branch: &str, commit: &str, semver: &str) -> Vec<u8> {
    let mut out = Vec::new();
    write_string(&mut out, 1, branch);
    write_string(&mut out, 2, commit);
    write_string(&mut out, 3, semver);
    out
}

/// Embedded checkout support sent in `PlayerHandshakeMessage` field 4.
///
/// `2` is `EMBEDDED_CHECKOUT_SUPPORT_WINDOW` (`handshake.proto:40-48`); a working 1.8.9
/// client sets it explicitly (Moonlight `apollo/ApolloHandler.java:85-86`). `0`
/// (`UNSPECIFIED`) omits the field, matching proto3 default omission.
pub const EMBEDDED_CHECKOUT_SUPPORT: i32 = 2;

/// `PlayerHandshakeMessage` body bytes (without the `Any` envelope).
pub fn player_handshake_value() -> Vec<u8> {
    player_handshake_value_with_checkout(EMBEDDED_CHECKOUT_SUPPORT)
}

/// `PlayerHandshakeMessage` body bytes, with an explicit field-4 value.
pub fn player_handshake_value_with_checkout(embedded_checkout_support: i32) -> Vec<u8> {
    let mut out = Vec::new();
    let minecraft = minecraft_version_message(MINECRAFT_VERSION);
    write_len_delimited(&mut out, 1, &minecraft);
    let lunar = lunar_client_version_message(GIT_BRANCH, GIT_COMMIT, SEMVER);
    write_len_delimited(&mut out, 2, &lunar);
    if embedded_checkout_support != 0 {
        // field 4, varint (EmbeddedCheckoutSupport)
        write_varint(&mut out, (4u64 << 3) | 0);
        write_varint(&mut out, embedded_checkout_support as u64);
    }
    out
}

/// One `map<string, google.protobuf.Value>` entry: `key = 1`, `value = 2`.
fn mod_status_entry(key: &str, value: &apollo::Value) -> Vec<u8> {
    let mut entry = Vec::new();
    write_string(&mut entry, 1, key);
    write_len_delimited(&mut entry, 2, &apollo::encode_value(value));
    entry
}

/// Append `mod_status` (field 5) entries to a handshake body. The map values are
/// `google.protobuf.Value`, the same type the configurable-settings properties use;
/// keys are Lunar's dotted mod option keys (see research/142).
fn write_mod_status(out: &mut Vec<u8>, mod_status: &BTreeMap<String, apollo::Value>) {
    for (key, value) in mod_status {
        write_len_delimited(out, 5, &mod_status_entry(key, value));
    }
}

/// `PlayerHandshakeMessage` body with checkout support and a `mod_status` map (field 5).
pub fn player_handshake_value_with_mod_status(
    mod_status: &BTreeMap<String, apollo::Value>,
) -> Vec<u8> {
    let mut out = player_handshake_value();
    write_mod_status(&mut out, mod_status);
    out
}

/// Wrap `value` in a `google.protobuf.Any`: field 1 `type_url = type.googleapis.com/<name>`,
/// field 2 `value`. A bare message name is prefixed; an already-prefixed URL is kept as-is.
/// An empty `value` is omitted, matching proto3 / `Any.pack` of a default message.
pub fn any_envelope(type_name: &str, value: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    let type_url = if type_name.starts_with(apollo::TYPE_URL_PREFIX) {
        type_name.to_string()
    } else {
        format!("{}{}", apollo::TYPE_URL_PREFIX, type_name)
    };
    write_string(&mut out, 1, &type_url);
    if !value.is_empty() {
        write_len_delimited(&mut out, 2, value);
    }
    out
}

/// Complete `lunar:apollo` handshake payload: `Any.pack(PlayerHandshakeMessage)`.
pub fn player_handshake_any() -> Vec<u8> {
    player_handshake_any_with_checkout(EMBEDDED_CHECKOUT_SUPPORT)
}

/// Complete handshake payload with an explicit field-4 value.
pub fn player_handshake_any_with_checkout(embedded_checkout_support: i32) -> Vec<u8> {
    any_envelope(
        PLAYER_HANDSHAKE_TYPE,
        &player_handshake_value_with_checkout(embedded_checkout_support),
    )
}

/// Complete handshake payload carrying a `mod_status` map (field 5).
pub fn player_handshake_any_with_mod_status(
    mod_status: &BTreeMap<String, apollo::Value>,
) -> Vec<u8> {
    any_envelope(
        PLAYER_HANDSHAKE_TYPE,
        &player_handshake_value_with_mod_status(mod_status),
    )
}

fn skip_json_ws(bytes: &[u8], mut i: usize) -> usize {
    while matches!(bytes.get(i), Some(b' ' | b'\t' | b'\r' | b'\n')) {
        i += 1;
    }
    i
}

fn parse_hex4(bytes: &[u8], start: usize) -> Option<u16> {
    let slice = bytes.get(start..start + 4)?;
    let mut value = 0u16;
    for &b in slice {
        let digit = match b {
            b'0'..=b'9' => b - b'0',
            b'a'..=b'f' => b - b'a' + 10,
            b'A'..=b'F' => b - b'A' + 10,
            _ => return None,
        };
        value = (value << 4) | digit as u16;
    }
    Some(value)
}

/// Parse a JSON string token starting at `start` (which must point at `"`). Returns the decoded
/// string and the byte index just past the closing quote.
fn parse_json_string(text: &str, start: usize) -> Option<(String, usize)> {
    let bytes = text.as_bytes();
    if bytes.get(start) != Some(&b'"') {
        return None;
    }
    let mut out = String::new();
    let mut i = start + 1;
    let mut chunk_start = i;
    loop {
        let b = *bytes.get(i)?;
        match b {
            b'"' => {
                out.push_str(&text[chunk_start..i]);
                return Some((out, i + 1));
            }
            b'\\' => {
                out.push_str(&text[chunk_start..i]);
                i += 1;
                let esc = *bytes.get(i)?;
                i += 1;
                match esc {
                    b'"' => out.push('"'),
                    b'\\' => out.push('\\'),
                    b'/' => out.push('/'),
                    b'b' => out.push('\u{0008}'),
                    b'f' => out.push('\u{000c}'),
                    b'n' => out.push('\n'),
                    b'r' => out.push('\r'),
                    b't' => out.push('\t'),
                    b'u' => {
                        let code = parse_hex4(bytes, i)?;
                        i += 4;
                        let ch = if (0xD800..=0xDBFF).contains(&code) {
                            if bytes.get(i) != Some(&b'\\') || bytes.get(i + 1) != Some(&b'u') {
                                return None;
                            }
                            let low = parse_hex4(bytes, i + 2)?;
                            if !(0xDC00..=0xDFFF).contains(&low) {
                                return None;
                            }
                            i += 6;
                            let scalar = 0x10000
                                + (((code - 0xD800) as u32) << 10)
                                + (low - 0xDC00) as u32;
                            char::from_u32(scalar)?
                        } else {
                            char::from_u32(code as u32)?
                        };
                        out.push(ch);
                    }
                    _ => return None,
                }
                chunk_start = i;
            }
            0x00..=0x1f => return None,
            // Multi-byte UTF-8 bytes are >= 0x80 and can never collide with `"`, `\` or a
            // control byte, so byte-wise advancement stays on char boundaries at the delimiters.
            _ => i += 1,
        }
    }
}

/// Extract the first `"@type"` string value from an `apollo:json` payload. The official
/// envelope puts `"@type"` at the top level; malformed JSON yields `None` rather than an error.
pub fn json_type(bytes: &[u8]) -> Option<String> {
    let text = std::str::from_utf8(bytes).ok()?;
    let raw = text.as_bytes();
    let mut i = skip_json_ws(raw, 0);
    while i < raw.len() {
        if raw[i] != b'"' {
            i += 1;
            continue;
        }
        let (key, next) = parse_json_string(text, i)?;
        if key == "@type" {
            let after_key = skip_json_ws(raw, next);
            if raw.get(after_key) != Some(&b':') {
                i = next;
                continue;
            }
            let value_start = skip_json_ws(raw, after_key + 1);
            if raw.get(value_start) != Some(&b'"') {
                return None;
            }
            let (value, _) = parse_json_string(text, value_start)?;
            return Some(value);
        }
        i = next;
    }
    None
}

/// Cap on items read from one repeated JSON field (team members etc.).
pub const MAX_JSON_ARRAY_ITEMS: usize = 64;

/// Error from [`json_message`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JsonApolloError {
    /// Payload larger than [`MAX_JSON_BYTES`].
    TooLarge(usize),
    InvalidUtf8,
    InvalidJson(String),
}

impl fmt::Display for JsonApolloError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooLarge(n) => write!(f, "apollo:json payload too large ({n} bytes)"),
            Self::InvalidUtf8 => write!(f, "apollo:json payload is not valid UTF-8"),
            Self::InvalidJson(reason) => write!(f, "invalid apollo:json payload: {reason}"),
        }
    }
}

impl std::error::Error for JsonApolloError {}

/// One decoded `apollo:json` payload: the `request_id` envelope field plus the same message
/// enum the binary codec produces, so both channels feed the same state machines.
#[derive(Debug, Clone, PartialEq)]
pub struct JsonApolloMessage {
    pub request_id: Option<String>,
    pub message: ApolloAnyMessage,
}

impl JsonApolloMessage {
    pub fn type_name(&self) -> &str {
        self.message.type_name()
    }

    pub fn is_unsupported(&self) -> bool {
        self.message.is_unsupported()
    }
}

/// Tolerant `apollo:json` reader for the simple module messages.
///
/// Parses the top-level object with `serde_json` (bounded by [`MAX_JSON_BYTES`]; the default
/// serde_json recursion limit of 128 levels applies because `unbounded_depth` is not enabled),
/// reads `@type` and `request_id`, then maps the known waypoint/beam/cooldown/notification/
/// title/team fields. Missing or wrongly typed fields keep their proto3 defaults, repeated
/// fields stop at [`MAX_JSON_ARRAY_ITEMS`], and an unknown `@type` comes back as
/// [`ApolloAnyMessage::Unsupported`] (same as the binary codec).
pub fn json_message(raw: &[u8]) -> Result<JsonApolloMessage, JsonApolloError> {
    if raw.len() > MAX_JSON_BYTES {
        return Err(JsonApolloError::TooLarge(raw.len()));
    }
    let text = std::str::from_utf8(raw).map_err(|_| JsonApolloError::InvalidUtf8)?;
    let value: Value =
        serde_json::from_str(text).map_err(|e| JsonApolloError::InvalidJson(e.to_string()))?;
    if !value.is_object() {
        return Err(JsonApolloError::InvalidJson(
            "top-level value is not an object".to_string(),
        ));
    }
    let type_url = value
        .get("@type")
        .and_then(Value::as_str)
        .ok_or_else(|| JsonApolloError::InvalidJson("missing @type".to_string()))?;
    let name = type_url
        .strip_prefix(apollo::TYPE_URL_PREFIX)
        .unwrap_or(type_url);
    let request_id = json_get(&value, "request_id")
        .or_else(|| json_get(&value, "requestId"))
        .and_then(|id| match id {
            Value::String(text) => Some(text.clone()),
            Value::Number(number) => Some(number.to_string()),
            _ => None,
        });
    Ok(JsonApolloMessage {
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
                color: json_u32_color(json_get(value, "color")),
                location: json_block_location(json_get(value, "location")),
            }))
        }
        apollo::REMOVE_BEACON_BEAM_TYPE => {
            ApolloAnyMessage::Beam(BeamMessage::Remove(json_string(value, "id")))
        }
        apollo::RESET_BEACON_BEAMS_TYPE => ApolloAnyMessage::Beam(BeamMessage::Reset),
        apollo::DISPLAY_COOLDOWN_TYPE => {
            ApolloAnyMessage::Cooldown(CooldownMessage::Display(DisplayCooldown {
                name: json_string(value, "name"),
                duration: json_duration(json_get(value, "duration")),
                icon: None,
                style: None,
            }))
        }
        apollo::REMOVE_COOLDOWN_TYPE => {
            ApolloAnyMessage::Cooldown(CooldownMessage::Remove(json_string(value, "name")))
        }
        apollo::RESET_COOLDOWNS_TYPE => ApolloAnyMessage::Cooldown(CooldownMessage::Reset),
        apollo::DISPLAY_NOTIFICATION_TYPE => {
            ApolloAnyMessage::Notification(NotificationMessage::Display(DisplayNotification {
                title: json_string(value, "title"),
                description: json_string(value, "description"),
                resource_location: json_string(value, "resourceLocation"),
                display_time: json_duration(json_get(value, "displayTime")),
                title_adventure_json_lines: json_string(value, "titleAdventureJsonLines"),
                description_adventure_json_lines: json_string(
                    value,
                    "descriptionAdventureJsonLines",
                ),
                icon: None,
            }))
        }
        apollo::RESET_NOTIFICATIONS_TYPE => {
            ApolloAnyMessage::Notification(NotificationMessage::Reset)
        }
        apollo::DISPLAY_TITLE_TYPE => {
            ApolloAnyMessage::Title(TitleMessage::Display(DisplayTitle {
                title_type: json_title_type(json_get(value, "titleType")),
                message: None,
                scale: json_f32(value, "scale"),
                fade_in_time: json_duration(json_get(value, "fadeInTime")),
                display_time: json_duration(json_get(value, "displayTime")),
                fade_out_time: json_duration(json_get(value, "fadeOutTime")),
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
        apollo::DISPLAY_BORDER_TYPE => {
            ApolloAnyMessage::Border(BorderMessage::Display(apollo::DisplayBorder {
                id: json_string(value, "id"),
                world: json_string(value, "world"),
                cancel_entry: json_bool(value, "cancelEntry"),
                cancel_exit: json_bool(value, "cancelExit"),
                can_shrink_or_expand: json_bool(value, "canShrinkOrExpand"),
                color: json_u32_color(json_get(value, "color")),
                bounds: json_cuboid2d(json_get(value, "bounds")),
                duration_ticks: json_i32(value, "durationTicks"),
            }))
        }
        apollo::REMOVE_BORDER_TYPE => {
            ApolloAnyMessage::Border(BorderMessage::Remove(json_string(value, "id")))
        }
        apollo::RESET_BORDERS_TYPE => ApolloAnyMessage::Border(BorderMessage::Reset),
        apollo::DISPLAY_HOLOGRAM_TYPE => {
            ApolloAnyMessage::Hologram(apollo::HologramMessage::Display(apollo::DisplayHologram {
                id: json_string(value, "id"),
                location: json_location(json_get(value, "location")),
                lines: Vec::new(),
                show_through_walls: json_bool(value, "showThroughWalls"),
                show_shadow: json_bool(value, "showShadow"),
                show_background: json_bool(value, "showBackground"),
                adventure_json_lines: json_string_array(value, "adventureJsonLines"),
            }))
        }
        apollo::REMOVE_HOLOGRAM_TYPE => {
            ApolloAnyMessage::Hologram(apollo::HologramMessage::Remove(json_string(value, "id")))
        }
        apollo::RESET_HOLOGRAMS_TYPE => ApolloAnyMessage::Hologram(apollo::HologramMessage::Reset),
        apollo::OVERRIDE_GLOW_EFFECT_TYPE => {
            ApolloAnyMessage::Glow(apollo::GlowMessage::Override(apollo::OverrideGlowEffect {
                player_uuid: json_uuid(json_get(value, "playerUuid")),
                color: json_u32_color(json_get(value, "color")),
            }))
        }
        apollo::RESET_GLOW_EFFECT_TYPE => {
            ApolloAnyMessage::Glow(apollo::GlowMessage::Reset(apollo::ResetGlowEffect {
                player_uuid: json_uuid(json_get(value, "playerUuid")),
            }))
        }
        apollo::RESET_GLOW_EFFECTS_TYPE => ApolloAnyMessage::Glow(apollo::GlowMessage::ResetAll),
        apollo::OVERRIDE_HEIGHT_LIMIT_TYPE => ApolloAnyMessage::HeightLimit(
            apollo::HeightLimitMessage::Override(apollo::OverrideHeightLimit {
                world: json_string(value, "world"),
                limit: json_i32(value, "limit"),
                display_name_adventure_json_lines: json_string(
                    value,
                    "displayNameAdventureJsonLines",
                ),
            }),
        ),
        apollo::REMOVE_HEIGHT_LIMIT_TYPE => ApolloAnyMessage::HeightLimit(
            apollo::HeightLimitMessage::Remove(apollo::RemoveHeightLimit {
                world: json_string(value, "world"),
            }),
        ),
        apollo::RESET_HEIGHT_LIMITS_TYPE => {
            ApolloAnyMessage::HeightLimit(apollo::HeightLimitMessage::Reset)
        }
        apollo::SET_TNT_COUNTDOWN_TYPE => ApolloAnyMessage::TntCountdown(
            apollo::TntCountdownMessage::Set(apollo::SetTntCountdown {
                entity_id: json_entity_id(json_get(value, "entityId")),
                duration_ticks: json_i32(value, "durationTicks"),
            }),
        ),
        apollo::DISPLAY_VIGNETTE_TYPE => {
            ApolloAnyMessage::Vignette(apollo::VignetteMessage::Display(apollo::DisplayVignette {
                resource_location: json_string(value, "resourceLocation"),
                opacity: json_f32(value, "opacity"),
            }))
        }
        apollo::RESET_VIGNETTE_TYPE => {
            ApolloAnyMessage::Vignette(apollo::VignetteMessage::Reset)
        }
        apollo::OVERRIDE_COLORED_FIRE_TYPE => ApolloAnyMessage::ColoredFire(
            apollo::ColoredFireMessage::Override(apollo::OverrideColoredFire {
                player_uuid: json_uuid(json_get(value, "playerUuid")),
                color: json_u32_color(json_get(value, "color")),
            }),
        ),
        apollo::RESET_COLORED_FIRE_TYPE => ApolloAnyMessage::ColoredFire(
            apollo::ColoredFireMessage::Reset(apollo::ResetColoredFire {
                player_uuid: json_uuid(json_get(value, "playerUuid")),
            }),
        ),
        apollo::RESET_COLORED_FIRES_TYPE => {
            ApolloAnyMessage::ColoredFire(apollo::ColoredFireMessage::ResetAll)
        }
        apollo::ENABLE_STAFF_MODS_TYPE => {
            ApolloAnyMessage::StaffMod(apollo::StaffModMessage::Enable(apollo::EnableStaffMods {
                staff_mods: json_i32_array(value, "staffMods"),
                enabled_by_default: json_bool(value, "enabledByDefault"),
            }))
        }
        apollo::DISABLE_STAFF_MODS_TYPE => ApolloAnyMessage::StaffMod(
            apollo::StaffModMessage::Disable(apollo::DisableStaffMods {
                staff_mods: json_i32_array(value, "staffMods"),
            }),
        ),
        apollo::OVERRIDE_RAINBOW_SHEEP_TYPE => {
            ApolloAnyMessage::Entity(apollo::EntityMessage::OverrideRainbowSheep(apollo::OverrideRainbowSheep {
                entity_ids: json_entity_ids(json_get(value, "entityIds")),
            }))
        }
        apollo::RESET_RAINBOW_SHEEP_TYPE => {
            ApolloAnyMessage::Entity(apollo::EntityMessage::ResetRainbowSheep(apollo::ResetRainbowSheep {
                entity_ids: json_entity_ids(json_get(value, "entityIds")),
            }))
        }
        apollo::FLIP_ENTITY_TYPE => {
            ApolloAnyMessage::Entity(apollo::EntityMessage::Flip(apollo::FlipEntity {
                entity_ids: json_entity_ids(json_get(value, "entityIds")),
            }))
        }
        apollo::RESET_FLIPED_ENTITY_TYPE => {
            ApolloAnyMessage::Entity(apollo::EntityMessage::ResetFliped(apollo::ResetFlipedEntity {
                entity_ids: json_entity_ids(json_get(value, "entityIds")),
            }))
        }
        apollo::HIDE_ARMOR_PIECES_TYPE => {
            ApolloAnyMessage::Limb(apollo::LimbMessage::HideArmor(apollo::HideArmorPieces {
                player_uuid: json_uuid(json_get(value, "playerUuid")),
                armor_pieces: json_i32_array(value, "armorPieces"),
            }))
        }
        apollo::RESET_ARMOR_PIECES_TYPE => {
            ApolloAnyMessage::Limb(apollo::LimbMessage::ResetArmor(apollo::ResetArmorPieces {
                player_uuid: json_uuid(json_get(value, "playerUuid")),
                armor_pieces: json_i32_array(value, "armorPieces"),
            }))
        }
        apollo::HIDE_BODY_PART_TYPE => {
            ApolloAnyMessage::Limb(apollo::LimbMessage::HideBody(apollo::HideBodyPart {
                player_uuid: json_uuid(json_get(value, "playerUuid")),
                body_parts: json_i32_array(value, "bodyParts"),
            }))
        }
        apollo::RESET_BODY_PART_TYPE => {
            ApolloAnyMessage::Limb(apollo::LimbMessage::ResetBody(apollo::ResetBodyPart {
                player_uuid: json_uuid(json_get(value, "playerUuid")),
                body_parts: json_i32_array(value, "bodyParts"),
            }))
        }
        apollo::OVERRIDE_NAMETAG_TYPE => {
            ApolloAnyMessage::Nametag(apollo::NametagMessage::Override(apollo::OverrideNametag {
                player_uuid: json_uuid(json_get(value, "playerUuid")),
                lines: Vec::new(),
                adventure_json_lines: json_string_array(value, "adventureJsonLines"),
                visibility_override: json_i32(value, "visibilityOverride"),
            }))
        }
        apollo::RESET_NAMETAG_TYPE => {
            ApolloAnyMessage::Nametag(apollo::NametagMessage::Reset(apollo::ResetNametag {
                player_uuid: json_uuid(json_get(value, "playerUuid")),
            }))
        }
        apollo::RESET_NAMETAGS_TYPE => {
            ApolloAnyMessage::Nametag(apollo::NametagMessage::ResetAll)
        }
        apollo::DISPLAY_MARKER_TYPE => {
            ApolloAnyMessage::Marker(apollo::MarkerMessage::Display(apollo::DisplayMarker {
                id: json_string(value, "id"),
                location: json_location(json_get(value, "location")),
                owner_id: json_uuid(json_get(value, "ownerId")),
                owner_name: json_string(value, "ownerName"),
                duration: json_duration(json_get(value, "duration")),
                in_game_notification: json_bool(value, "inGameNotification"),
                chat_notify: json_bool(value, "chatNotify"),
                middle_click_remove: json_bool(value, "middleClickRemove"),
                style: json_marker_style(json_get(value, "style")),
                ..Default::default()
            }))
        }
        apollo::REMOVE_MARKER_TYPE => {
            ApolloAnyMessage::Marker(apollo::MarkerMessage::Remove(json_string(value, "id")))
        }
        apollo::RESET_MARKERS_TYPE => ApolloAnyMessage::Marker(apollo::MarkerMessage::Reset),
        apollo::UPDATE_PLAYER_WORLD_TYPE => {
            ApolloAnyMessage::PlayerWorld(apollo::UpdatePlayerWorld {
                world: json_string(value, "world"),
            })
        }
        apollo::TOTEM_COUNTER_TYPE => ApolloAnyMessage::TotemCounter(
            apollo::TotemCounterMessage::Counter(json_totem_counter(value)),
        ),
        apollo::OVERRIDE_TOTEM_COUNTERS_TYPE => ApolloAnyMessage::TotemCounter(
            apollo::TotemCounterMessage::Override(apollo::OverrideTotemCounters {
                totem_counters: json_array(value, "totemCounters")
                    .iter()
                    .map(|counter| json_totem_counter(counter))
                    .collect(),
            }),
        ),
        apollo::RESET_TOTEM_COUNTER_TYPE => ApolloAnyMessage::TotemCounter(
            apollo::TotemCounterMessage::Reset(apollo::ResetTotemCounter {
                player_uuids: json_uuid_array(value, "playerUuids"),
            }),
        ),
        apollo::RESET_TOTEM_COUNTERS_TYPE => {
            ApolloAnyMessage::TotemCounter(apollo::TotemCounterMessage::ResetAll)
        }
        apollo::OVERRIDE_NICK_HIDER_TYPE => {
            ApolloAnyMessage::NickHider(apollo::NickHiderMessage::Override(apollo::OverrideNickHider {
                nick: json_string(value, "nick"),
            }))
        }
        apollo::RESET_NICK_HIDER_TYPE => ApolloAnyMessage::NickHider(apollo::NickHiderMessage::Reset),
        apollo::OVERRIDE_SERVER_RICH_PRESENCE_TYPE => {
            ApolloAnyMessage::RichPresence(apollo::RichPresenceMessage::Override(
                apollo::OverrideServerRichPresence {
                    game_name: json_string(value, "gameName"),
                    game_variant_name: json_string(value, "gameVariantName"),
                    game_state: json_string(value, "gameState"),
                    player_state: json_string(value, "playerState"),
                    map_name: json_string(value, "mapName"),
                    sub_server: json_string(value, "subServer"),
                    team_current_size: json_i32(value, "teamCurrentSize"),
                    team_max_size: json_i32(value, "teamMaxSize"),
                },
            ))
        }
        apollo::RESET_SERVER_RICH_PRESENCE_TYPE => {
            ApolloAnyMessage::RichPresence(apollo::RichPresenceMessage::Reset)
        }
        apollo::SERVER_LINK_TYPE => ApolloAnyMessage::ServerLink(
            apollo::ServerLinkMessage::Link(json_server_link(value)),
        ),
        apollo::ADD_SERVER_LINK_TYPE => ApolloAnyMessage::ServerLink(
            apollo::ServerLinkMessage::Add(apollo::AddServerLink {
                server_links: json_array(value, "serverLinks")
                    .iter()
                    .map(|link| json_server_link(link))
                    .collect(),
            }),
        ),
        apollo::REMOVE_SERVER_LINK_TYPE => ApolloAnyMessage::ServerLink(
            apollo::ServerLinkMessage::Remove(apollo::RemoveServerLink {
                server_link_ids: json_string_array(value, "serverLinkIds"),
            }),
        ),
        apollo::RESET_SERVER_LINKS_TYPE => {
            ApolloAnyMessage::ServerLink(apollo::ServerLinkMessage::Reset)
        }
        apollo::OVERRIDE_CONFIGURABLE_SETTINGS_TYPE => {
            ApolloAnyMessage::Configurable(ConfigurableMessage::Override(
                json_override_configurable_settings(value),
            ))
        }
        apollo::CONFIGURABLE_SETTINGS_TYPE => {
            ApolloAnyMessage::Configurable(ConfigurableMessage::Settings(json_configurable_settings(value)))
        }
        other => ApolloAnyMessage::Unsupported(other.to_string()),
    }
}

fn json_array<'a>(value: &'a Value, key: &str) -> Vec<&'a Value> {
    json_get(value, key)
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

fn json_string_array(value: &Value, key: &str) -> Vec<String> {
    json_array(value, key)
        .iter()
        .filter_map(|item| item.as_str())
        .map(str::to_string)
        .collect()
}

fn json_i32(value: &Value, key: &str) -> i32 {
    json_get(value, key).map(json_i32_value).unwrap_or(0)
}

fn json_i32_value(value: &Value) -> i32 {
    match value {
        Value::Number(number) => number.as_i64().unwrap_or(0) as i32,
        Value::String(text) => text.parse().unwrap_or(0),
        _ => 0,
    }
}

fn json_i32_array(value: &Value, key: &str) -> Vec<i32> {
    json_array(value, key)
        .iter()
        .map(|item| json_i32_value(item))
        .collect()
}

fn json_bool(value: &Value, key: &str) -> bool {
    json_get(value, key).and_then(Value::as_bool).unwrap_or(false)
}

fn json_f32(value: &Value, key: &str) -> f32 {
    match json_get(value, key) {
        Some(Value::Number(number)) => number.as_f64().unwrap_or(0.0) as f32,
        Some(Value::String(text)) => text.parse().unwrap_or(0.0),
        _ => 0.0,
    }
}

/// Protobuf JSON encodes 64-bit integers as strings; accept numbers too.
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

/// Colour as a bare number, a numeric string, or a `Color { color }` message object.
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

fn json_entity_id(value: Option<&Value>) -> Option<apollo::EntityId> {
    let map = value?.as_object()?;
    Some(apollo::EntityId {
        entity_id: map.get("entityId").map(json_i32_value).unwrap_or(0),
        entity_uuid: json_uuid(map.get("entityUuid")),
    })
}

fn json_entity_ids(value: Option<&Value>) -> Vec<apollo::EntityId> {
    value
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .take(MAX_JSON_ARRAY_ITEMS)
                .filter_map(|item| json_entity_id(Some(item)))
                .collect()
        })
        .unwrap_or_default()
}

fn json_uuid_array(value: &Value, key: &str) -> Vec<Uuid> {
    json_array(value, key)
        .iter()
        .filter_map(|item| json_uuid(Some(*item)))
        .collect()
}

fn json_totem_counter(value: &Value) -> apollo::TotemCounter {
    apollo::TotemCounter {
        player_uuid: json_uuid(json_get(value, "playerUuid")),
        pops: json_i32(value, "pops"),
    }
}

fn json_server_link(value: &Value) -> apollo::ServerLink {
    apollo::ServerLink {
        id: json_string(value, "id"),
        display_name_adventure_json_lines: json_string(
            value,
            "displayNameAdventureJsonLines",
        ),
        url: json_string(value, "url"),
    }
}

fn json_cuboid2d(value: Option<&Value>) -> Option<apollo::Cuboid2D> {
    let map = value?.as_object()?;
    Some(apollo::Cuboid2D {
        min_x: map.get("minX").and_then(Value::as_f64).unwrap_or(0.0),
        min_z: map.get("minZ").and_then(Value::as_f64).unwrap_or(0.0),
        max_x: map.get("maxX").and_then(Value::as_f64).unwrap_or(0.0),
        max_z: map.get("maxZ").and_then(Value::as_f64).unwrap_or(0.0),
    })
}

fn json_marker_style(value: Option<&Value>) -> Option<apollo::MarkerStyle> {
    let map = value?.as_object()?;
    Some(apollo::MarkerStyle {
        scale: map.get("scale").map(json_f32_value).unwrap_or(0.0),
        animate_marker_on_hover: map
            .get("animateMarkerOnHover")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        compact_mode: map
            .get("compactMode")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        text_shadow: map
            .get("textShadow")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        owner_suffix: map
            .get("ownerSuffix")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string(),
        owner_display: map.get("ownerDisplay").map(json_i32_value).unwrap_or(0),
        show_owner: map.get("showOwner").map(json_i32_value).unwrap_or(0),
        show_coordinates: map.get("showCoordinates").map(json_i32_value).unwrap_or(0),
        show_distance: map.get("showDistance").map(json_i32_value).unwrap_or(0),
        show_description: map.get("showDescription").map(json_i32_value).unwrap_or(0),
        description_display: map.get("descriptionDisplay").map(json_i32_value).unwrap_or(0),
    })
}

fn json_f32_value(value: &Value) -> f32 {
    match value {
        Value::Number(number) => number.as_f64().unwrap_or(0.0) as f32,
        Value::String(text) => text.parse().unwrap_or(0.0),
        _ => 0.0,
    }
}

/// `google.protobuf.Duration` as the protobuf JSON string (`"1.500s"`), the `{seconds, nanos}`
/// object, or a plain number of seconds.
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
            "title" => apollo::TitleType::Title as i32,
            "subtitle" => apollo::TitleType::Subtitle as i32,
            _ => apollo::TitleType::Unspecified as i32,
        },
        _ => 0,
    }
}

fn json_display_waypoint(value: &Value) -> DisplayWaypoint {
    DisplayWaypoint {
        name: json_string(value, "name"),
        location: json_block_location(json_get(value, "location")).unwrap_or_default(),
        color: json_u32_color(json_get(value, "color")),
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
        player_uuid: json_uuid(json_get(value, "playerUuid")),
        player_display_name: None,
        location: json_location(json_get(value, "location")),
        marker_color: json_u32_color(json_get(value, "markerColor")),
        adventure_json_player_name: json_string(value, "adventureJsonPlayerName"),
    }
}

/// Split a server `REGISTER` payload on NUL bytes; empty entries are dropped.
fn json_configurable_settings(value: &Value) -> ConfigurableSettings {
    let lunar = json_string_opt(value, "lunarClientMod");
    let apollo = json_string_opt(value, "apolloModule");
    let target = if let Some(name) = lunar {
        Some(ConfigurableTarget::LunarClientMod(name))
    } else if let Some(name) = apollo {
        Some(ConfigurableTarget::ApolloModule(name))
    } else {
        None
    };
    let properties = match json_get(value, "properties") {
        Some(Value::Object(map)) => map
            .iter()
            .map(|(key, val)| (key.clone(), json_proto_value(val)))
            .collect(),
        _ => BTreeMap::new(),
    };
    ConfigurableSettings {
        target,
        enable: json_bool(value, "enable"),
        properties,
    }
}

fn json_override_configurable_settings(value: &Value) -> OverrideConfigurableSettings {
    OverrideConfigurableSettings {
        configurable_settings: json_array(value, "configurableSettings")
            .iter()
            .map(|item| json_configurable_settings(item))
            .collect(),
    }
}

fn json_string_opt(value: &Value, key: &str) -> Option<String> {
    json_get(value, key).and_then(Value::as_str).map(str::to_string)
}

fn json_proto_value(value: &Value) -> apollo::Value {
    match value {
        Value::Null => apollo::Value::Null,
        Value::Bool(b) => apollo::Value::Bool(*b),
        Value::Number(n) => apollo::Value::Number(n.as_f64().unwrap_or(0.0)),
        Value::String(s) => apollo::Value::String(s.clone()),
        Value::Array(items) => apollo::Value::List(apollo::ListValue {
            values: items.iter().map(json_proto_value).collect(),
        }),
        Value::Object(map) => apollo::Value::Struct(apollo::Struct {
            fields: map
                .iter()
                .map(|(key, val)| (key.clone(), json_proto_value(val)))
                .collect(),
        }),
    }
}
fn json_get<'a>(value: &'a Value, key: &str) -> Option<&'a Value> {
    if let Some(found) = value.get(key) {
        return Some(found);
    }
    let snake = to_snake_case(key);
    if snake != key {
        if let Some(found) = value.get(&snake) {
            return Some(found);
        }
    }
    let camel = to_camel_case(key);
    if camel != key {
        if let Some(found) = value.get(&camel) {
            return Some(found);
        }
    }
    None
}

fn to_snake_case(key: &str) -> String {
    let mut out = String::new();
    for (i, c) in key.chars().enumerate() {
        if c.is_uppercase() {
            if i > 0 && !out.ends_with('_') {
                out.push('_');
            }
            out.push(c.to_ascii_lowercase());
        } else {
            out.push(c);
        }
    }
    out
}

fn to_camel_case(key: &str) -> String {
    let mut out = String::new();
    let mut upper = false;
    for c in key.chars() {
        if c == '_' {
            upper = true;
        } else if upper {
            out.push(c.to_ascii_uppercase());
            upper = false;
        } else {
            out.push(c);
        }
    }
    out
}
pub fn parse_register_channels(bytes: &[u8]) -> Vec<String> {
    bytes
        .split(|&b| b == 0)
        .filter(|part| !part.is_empty())
        .map(|part| String::from_utf8_lossy(part).into_owned())
        .collect()
}

/// True when a server `REGISTER` channel list names any Apollo/Lunar channel
/// (`lunar:apollo`, `apollo:json`, `lunarclient:pm`) — the same trigger Lunar's
/// `PluginMessageHandler` uses to send its `PlayerHandshakeMessage`. Registered
/// non-Apollo channels (`badlion:timers`, `transfer:channel`) do not trigger it.
pub fn register_mentions_apollo(bytes: &[u8]) -> bool {
    bytes.split(|&b| b == 0).any(|part| {
        HANDSHAKE_TRIGGER_CHANNELS
            .iter()
            .any(|channel| part == channel.as_bytes())
    })
}

/// Channels present in both lists, in `ours` order, deduplicated.
pub fn intersection(ours: &[&str], theirs: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for channel in ours {
        if theirs.iter().any(|t| t == channel) && !out.iter().any(|o| o == channel) {
            out.push((*channel).to_string());
        }
    }
    out
}

/// Intersection of Lunar's known channel set with a server's channel list.
pub fn register_intersection(server_channels: &[String]) -> Vec<String> {
    intersection(&KNOWN_CHANNELS, server_channels)
}

/// Alias for [`register_intersection`].
pub fn register_reply_channels(server_channels: &[String]) -> Vec<String> {
    register_intersection(server_channels)
}

/// Alias accepting a server `REGISTER` payload.
pub fn register_intersection_reply_bytes(server_payload: &[u8]) -> Option<Vec<u8>> {
    let channels = parse_register_channels(server_payload);
    let overlap = register_intersection(&channels);
    if overlap.is_empty() {
        None
    } else {
        Some(overlap.join("\0").into_bytes())
    }
}

/// Alias accepting a server `REGISTER` payload.
pub fn register_reply(server_payload: &[u8]) -> Option<Vec<u8>> {
    register_intersection_reply_bytes(server_payload)
}

/// Reply channel chosen from the last inbound Apollo format: JSON when the last
/// inbound was JSON, otherwise binary `lunar:apollo`.
pub fn reply_channel(last_inbound_was_json: bool) -> &'static str {
    if last_inbound_was_json {
        JSON_CHANNEL
    } else {
        CHANNEL
    }
}

/// The fixed binary reply channel Lunar uses by default.
pub const BINARY_REPLY_CHANNEL: &str = CHANNEL;

#[cfg(test)]
mod tests {
    use super::*;

    fn from_hex(text: &str) -> Vec<u8> {
        assert!(text.len() % 2 == 0, "hex fixture has odd length");
        (0..text.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&text[i..i + 2], 16).unwrap())
            .collect()
    }

    #[test]
    fn varint_matches_protobuf_encoding() {
        let cases: &[(u64, &[u8])] = &[
            (0, &[0x00]),
            (1, &[0x01]),
            (127, &[0x7f]),
            (128, &[0x80, 0x01]),
            (300, &[0xac, 0x02]),
            (16384, &[0x80, 0x80, 0x01]),
        ];
        for (value, expected) in cases {
            let mut out = Vec::new();
            write_varint(&mut out, *value);
            assert_eq!(out, *expected, "varint({value})");
        }
    }

    #[test]
    fn register_payload_is_nul_separated_five_channels() {
        let payload = register_payload();
        assert_eq!(
            payload,
            b"lunar:apollo\0apollo:json\0lunarclient:pm\0badlion:timers\0transfer:channel".to_vec()
        );
        assert_eq!(payload.len(), 71);
        assert_eq!(
            from_hex("6c756e61723a61706f6c6c6f0061706f6c6c6f3a6a736f6e006c756e6172636c69656e743a706d006261646c696f6e3a74696d657273007472616e736665723a6368616e6e656c"),
            payload
        );
        assert_ne!(payload.last(), Some(&0), "no trailing NUL");
        assert_eq!(REGISTER_CHANNELS.join("\0"), REGISTER_PAYLOAD);
        let channels = parse_register_channels(&payload);
        assert_eq!(
            channels,
            vec![
                "lunar:apollo",
                "apollo:json",
                "lunarclient:pm",
                "badlion:timers",
                "transfer:channel"
            ]
        );
        assert!(register_mentions_apollo(&payload));
    }

    #[test]
    fn register_payload_parsing_and_apollo_detection() {
        assert_eq!(
            parse_register_channels(b"lunar:apollo\0apollo:json\0"),
            vec!["lunar:apollo", "apollo:json"]
        );
        assert_eq!(parse_register_channels(b""), Vec::<String>::new());
        assert_eq!(parse_register_channels(b"\0\0"), Vec::<String>::new());
        assert_eq!(
            parse_register_channels(b"fml:handshake\0minecraft:brand"),
            vec!["fml:handshake", "minecraft:brand"]
        );
        assert!(register_mentions_apollo(b"fml:handshake\0lunar:apollo"));
        assert!(register_mentions_apollo(b"apollo:json\0other"));
        assert!(register_mentions_apollo(b"other\0lunarclient:pm"));
        assert!(!register_mentions_apollo(b"fml:handshake\0minecraft:brand"));
        assert!(!register_mentions_apollo(b"lunar:apoll"));
        assert!(!register_mentions_apollo(b"xlunar:apollo"));
        assert!(!register_mentions_apollo(b"lunar:apollo,apollo:json"));
        assert!(!register_mentions_apollo(b""));
        // Registered but non-Apollo channels do not trigger the handshake.
        assert!(!register_mentions_apollo(b"badlion:timers\0transfer:channel"));
    }

    #[test]
    fn player_handshake_submessages_exact_bytes() {
        assert_eq!(
            minecraft_version_message("v1_8_9"),
            from_hex("0a0676315f385f39")
        );
        assert_eq!(
            lunar_client_version_message("ojbs", "dev", "v0.1.0"),
            from_hex("0a046f6a627312036465761a0676302e312e30")
        );
        // UTF-8 length is a byte count, not a char count.
        assert_eq!(
            minecraft_version_message("é"),
            vec![0x0a, 0x02, 0xc3, 0xa9]
        );
    }

    #[test]
    fn player_handshake_value_matches_proto_schema() {
        // field 1 (message, 6 bytes): MinecraftVersion { enum: "v1_8" }
        // field 2 (message, 19 bytes): LunarClientVersion { git_branch: "ojbs",
        //                                                 git_commit: "dev", semver: "v0.1.0" }
        // field 4 (varint, 2 bytes): embedded_checkout_support = WINDOW (2)
        let expected = from_hex(
            "0a060a0476315f3812130a046f6a627312036465761a0676302e312e302002",
        );
        assert_eq!(player_handshake_value(), expected);
        assert_eq!(player_handshake_value().len(), 31);
        // tag = (field << 3) | 2
        assert_eq!(expected[0], 0x0a);
        assert_eq!(expected[1], 6);
        assert_eq!(expected[8], 0x12);
        assert_eq!(expected[9], 19);
    }

    #[test]
    fn player_handshake_any_exact_bytes() {
        // Any { 1 type_url = "type.googleapis.com/lunarclient.apollo.player.v1.
        //                          PlayerHandshakeMessage" (71 bytes),
        //       2 value    = PlayerHandshakeMessage (31 bytes) }
        let expected = from_hex(
            "0a47747970652e676f6f676c65617069732e636f6d2f6c756e6172636c69656e742e61706f6c6c6f2e706c617965722e76312e506c6179657248616e647368616b654d657373616765121f0a060a0476315f3812130a046f6a627312036465761a0676302e312e302002",
        );
        let payload = player_handshake_any();
        assert_eq!(payload, expected);
        assert_eq!(payload.len(), 106);
        assert_eq!(&payload[..2], &[0x0a, 0x47]);
        assert_eq!(
            &payload[2..73],
            b"type.googleapis.com/lunarclient.apollo.player.v1.PlayerHandshakeMessage"
        );
        assert_eq!(&payload[73..75], &[0x12, 0x1f]);
        assert_eq!(&payload[75..], &player_handshake_value()[..]);
        assert_eq!(
            format!("{}{}", apollo::TYPE_URL_PREFIX, PLAYER_HANDSHAKE_TYPE).len(),
            71
        );
        // Cross-check the Any framing with the independent core decoder: an unknown message
        // type is reported as such (not an error), with the exact type name recovered.
        let decoded = apollo::decode_any(&payload).expect("handshake Any decodes");
        assert_eq!(decoded.type_name(), PLAYER_HANDSHAKE_TYPE);
    }

    #[test]
    fn any_envelope_prefix_and_empty_value_rules() {
        // Checks the type URL without calling header helpers: a bare name is prefixed once.
        let bare = any_envelope("a.B", &[0x08, 0x01]);
        let mut expected_url = b"type.googleapis.com/a.B".to_vec();
        let mut expected = vec![0x0a, expected_url.len() as u8];
        expected.append(&mut expected_url);
        expected.extend_from_slice(&[0x12, 0x02, 0x08, 0x01]);
        assert_eq!(bare, expected);

        // Already-prefixed names are not double-prefixed.
        let prefixed = any_envelope("type.googleapis.com/a.B", &[0x08, 0x01]);
        assert_eq!(prefixed, expected);

        // Empty value: type_url only (proto3 default omission, like Any.pack of an empty message).
        let empty = any_envelope("a.B", &[]);
        assert_eq!(empty, &expected[..2 + b"type.googleapis.com/a.B".len()]);
    }

    #[test]
    fn json_type_extracts_at_type() {
        let beam = br#"{"@type":"type.googleapis.com/lunarclient.apollo.beam.v1.DisplayBeaconBeamMessage","id":"spawn-beacon"}"#;
        assert_eq!(
            json_type(beam).as_deref(),
            Some("type.googleapis.com/lunarclient.apollo.beam.v1.DisplayBeaconBeamMessage")
        );
        assert_eq!(
            json_type(br#"{ "@type" : "type.googleapis.com/a.B" }"#).as_deref(),
            Some("type.googleapis.com/a.B")
        );
        assert_eq!(
            json_type(br#"{"name":"x","@type":"type.googleapis.com/x.Y"}"#).as_deref(),
            Some("type.googleapis.com/x.Y")
        );
        // Escapes in the value: \uXXXX and a surrogate pair (U+1F600).
        assert_eq!(
            json_type(br#"{"@type":"type.googleapis.com/a.\u0042\ud83d\ude00"}"#).as_deref(),
            Some("type.googleapis.com/a.B\u{1f600}")
        );
        // An escaped "@type" inside another string value is not a key.
        assert_eq!(
            json_type(br#"{"description":"has \"@type\":\"evil\"","@type":"good"}"#).as_deref(),
            Some("good")
        );
        assert_eq!(
            json_type("{\"@type\":\"caf\u{e9}\"}".as_bytes()).as_deref(),
            Some("caf\u{e9}")
        );
    }

    #[test]
    fn json_type_rejects_missing_or_malformed() {
        assert_eq!(json_type(b""), None);
        assert_eq!(json_type(br#"{"name":"x"}"#), None);
        assert_eq!(json_type(br#"{"@type":123}"#), None);
        assert_eq!(json_type(br#"{"@type":null}"#), None);
        assert_eq!(json_type(br#"{"@type":"unterminated}"#), None);
        assert_eq!(json_type(br#"{"@type":"bad\q"}"#), None);
        assert_eq!(json_type(br#"{"@type":"\ud83d"}"#), None);
        assert_eq!(json_type(&[0xff, 0xfe]), None);
        // Raw control character inside a JSON string is invalid.
        assert_eq!(json_type(b"{\"@type\":\"a\nb\"}"), None);
    }
}

#[cfg(test)]
mod json_tests {
    use super::*;
    use serde_json::json;

    fn decode(raw: &str) -> JsonApolloMessage {
        json_message(raw.as_bytes()).expect("json payload decodes")
    }

    fn any(type_name: &str, fields: Value) -> String {
        let mut object = fields.as_object().cloned().unwrap_or_default();
        object.insert(
            "@type".to_string(),
            Value::String(format!("{}{}", apollo::TYPE_URL_PREFIX, type_name)),
        );
        Value::Object(object).to_string()
    }

    #[test]
    fn json_message_reads_waypoint_display_and_request_id() {
        let raw = any(
            apollo::DISPLAY_TYPE,
            json!({
                "request_id": "req-7",
                "name": "Rally",
                "location": { "world": "world", "x": 120, "y": 64, "z": -340 },
                "color": -43176,
                "preventRemoval": true,
                "hidden": false,
                "showBeam": true,
                "highlightBlock": true,
                "highlightBlockLineWidth": 2.5
            }),
        );
        let decoded = decode(&raw);
        assert_eq!(decoded.request_id.as_deref(), Some("req-7"));
        assert_eq!(decoded.type_name(), apollo::DISPLAY_TYPE);
        let ApolloAnyMessage::Waypoint(ApolloMessage::Display(wp)) = decoded.message else {
            panic!("expected waypoint display");
        };
        assert_eq!(wp.name, "Rally");
        assert_eq!(wp.location.world, "world");
        assert_eq!((wp.location.x, wp.location.y, wp.location.z), (120, 64, -340));
        assert_eq!(wp.color, Some(-43176i32 as u32));
        assert!(wp.prevent_removal && wp.show_beam && wp.highlight_block && !wp.hidden);
        assert_eq!(wp.highlight_block_line_width, 2.5);

        // Show / hide / remove / reset carry the name (or nothing).
        let show = decode(&any(apollo::SHOW_TYPE, json!({ "name": "A" })));
        assert_eq!(show.message, ApolloAnyMessage::Waypoint(ApolloMessage::Show("A".into())));
        let hide = decode(&any(apollo::HIDE_TYPE, json!({ "name": "A" })));
        assert_eq!(hide.message, ApolloAnyMessage::Waypoint(ApolloMessage::Hide("A".into())));
        let remove = decode(&any(apollo::REMOVE_TYPE, json!({ "name": "A" })));
        assert_eq!(remove.message, ApolloAnyMessage::Waypoint(ApolloMessage::Remove("A".into())));
        let reset = decode(&any(apollo::RESET_TYPE, json!({})));
        assert_eq!(reset.message, ApolloAnyMessage::Waypoint(ApolloMessage::Reset));

        // Numeric request ids are tolerated.
        let numeric_id = decode(&any(apollo::SHOW_TYPE, json!({ "request_id": 42, "name": "A" })));
        assert_eq!(numeric_id.request_id.as_deref(), Some("42"));

        // Missing fields keep proto3 defaults instead of failing.
        let sparse = decode(&any(apollo::DISPLAY_TYPE, json!({ "name": "Only" })));
        let ApolloAnyMessage::Waypoint(ApolloMessage::Display(wp)) = sparse.message else {
            panic!("expected waypoint display");
        };
        assert_eq!(wp.name, "Only");
        assert_eq!(wp.location, BlockLocation::default());
        assert_eq!(wp.color, None);
    }

    #[test]
    fn json_message_reads_beam() {
        let raw = any(
            apollo::DISPLAY_BEACON_BEAM_TYPE,
            json!({
                "id": "spawn",
                "color": { "color": 16711680 },
                "location": { "world": "world", "x": 1, "y": 2, "z": 3 }
            }),
        );
        let decoded = decode(&raw);
        let ApolloAnyMessage::Beam(BeamMessage::Display(beam)) = decoded.message else {
            panic!("expected beam display");
        };
        assert_eq!(beam.id, "spawn");
        assert_eq!(beam.color, Some(0x00ff_0000));
        assert_eq!(beam.location.unwrap().y, 2);

        // Hex colour strings are accepted too.
        let hex = decode(&any(
            apollo::DISPLAY_BEACON_BEAM_TYPE,
            json!({ "id": "hex", "color": "0x00ff00" }),
        ));
        let ApolloAnyMessage::Beam(BeamMessage::Display(beam)) = hex.message else {
            panic!("expected beam display");
        };
        assert_eq!(beam.color, Some(0x00ff00));

        let removed = decode(&any(apollo::REMOVE_BEACON_BEAM_TYPE, json!({ "id": "spawn" })));
        assert_eq!(removed.message, ApolloAnyMessage::Beam(BeamMessage::Remove("spawn".into())));
        let reset = decode(&any(apollo::RESET_BEACON_BEAMS_TYPE, json!({})));
        assert_eq!(reset.message, ApolloAnyMessage::Beam(BeamMessage::Reset));
    }

    #[test]
    fn json_message_reads_cooldown() {
        // seconds/nanos as strings (protobuf JSON) and duration as an object.
        let raw = any(
            apollo::DISPLAY_COOLDOWN_TYPE,
            json!({ "name": "dash", "duration": { "seconds": "5", "nanos": 500000000 } }),
        );
        let decoded = decode(&raw);
        let ApolloAnyMessage::Cooldown(CooldownMessage::Display(cooldown)) = decoded.message else {
            panic!("expected cooldown display");
        };
        assert_eq!(cooldown.name, "dash");
        assert_eq!(cooldown.duration, Some(Duration::from_nanos(5, 500_000_000)));

        let removed = decode(&any(apollo::REMOVE_COOLDOWN_TYPE, json!({ "name": "dash" })));
        assert_eq!(
            removed.message,
            ApolloAnyMessage::Cooldown(CooldownMessage::Remove("dash".into()))
        );
        let reset = decode(&any(apollo::RESET_COOLDOWNS_TYPE, json!({})));
        assert_eq!(reset.message, ApolloAnyMessage::Cooldown(CooldownMessage::Reset));
    }

    #[test]
    fn json_message_reads_notification() {
        let raw = any(
            apollo::DISPLAY_NOTIFICATION_TYPE,
            json!({
                "title": "Hello",
                "description": "world",
                "resourceLocation": "textures/gui/icon.png",
                "displayTime": "2.500s",
                "titleAdventureJsonLines": "[{\"text\":\"Hello\"}]",
                "descriptionAdventureJsonLines": "[]"
            }),
        );
        let decoded = decode(&raw);
        let ApolloAnyMessage::Notification(NotificationMessage::Display(notification)) =
            decoded.message
        else {
            panic!("expected notification display");
        };
        assert_eq!(notification.title, "Hello");
        assert_eq!(notification.description, "world");
        assert_eq!(notification.resource_location, "textures/gui/icon.png");
        assert_eq!(notification.display_time, Some(Duration::from_millis(2_500)));
        assert_eq!(notification.title_adventure_json_lines, "[{\"text\":\"Hello\"}]");

        let reset = decode(&any(apollo::RESET_NOTIFICATIONS_TYPE, json!({})));
        assert_eq!(
            reset.message,
            ApolloAnyMessage::Notification(NotificationMessage::Reset)
        );
    }

    #[test]
    fn json_message_reads_title() {
        let raw = any(
            apollo::DISPLAY_TITLE_TYPE,
            json!({
                "titleType": "SUBTITLE",
                "scale": 1.25,
                "displayTime": { "seconds": 3, "nanos": 0 },
                "fadeInTime": { "seconds": 1 },
                "fadeOutTime": { "seconds": 1 },
                "adventureJsonMessage": "{\"text\":\"sub\"}",
                "interpolationScale": 0.5,
                "interpolationRate": 2.0
            }),
        );
        let decoded = decode(&raw);
        let ApolloAnyMessage::Title(TitleMessage::Display(title)) = decoded.message else {
            panic!("expected title display");
        };
        assert_eq!(title.title_type, apollo::TitleType::Subtitle as i32);
        assert_eq!(title.scale, 1.25);
        assert_eq!(title.display_time, Some(Duration::from_seconds(3)));
        assert_eq!(title.fade_in_time, Some(Duration::from_seconds(1)));
        assert_eq!(title.adventure_json_message, "{\"text\":\"sub\"}");
        assert_eq!(title.interpolation_scale, 0.5);
        assert_eq!(title.interpolation_rate, 2.0);

        let numeric = decode(&any(apollo::DISPLAY_TITLE_TYPE, json!({ "titleType": 1 })));
        let ApolloAnyMessage::Title(TitleMessage::Display(title)) = numeric.message else {
            panic!("expected title display");
        };
        assert_eq!(title.title_type, apollo::TitleType::Title as i32);

        let reset = decode(&any(apollo::RESET_TITLES_TYPE, json!({})));
        assert_eq!(reset.message, ApolloAnyMessage::Title(TitleMessage::Reset));
    }

    #[test]
    fn json_message_reads_team() {
        let raw = any(
            apollo::UPDATE_TEAM_MEMBERS_TYPE,
            json!({
                "members": [{
                    "playerUuid": { "high64": "1", "low64": "2" },
                    "location": { "world": "world", "x": 1.5, "y": 2.5, "z": 3.5 },
                    "markerColor": 255,
                    "adventureJsonPlayerName": "[\"a\"]"
                }]
            }),
        );
        let decoded = decode(&raw);
        let ApolloAnyMessage::Team(TeamMessage::Update(update)) = decoded.message else {
            panic!("expected team update");
        };
        assert_eq!(update.members.len(), 1);
        let member = &update.members[0];
        assert_eq!(member.player_uuid, Some(Uuid { high64: 1, low64: 2 }));
        let location = member.location.as_ref().unwrap();
        assert_eq!((location.x, location.y, location.z), (1.5, 2.5, 3.5));
        assert_eq!(member.marker_color, Some(255));
        assert_eq!(member.adventure_json_player_name, "[\"a\"]");

        let reset = decode(&any(apollo::RESET_TEAM_MEMBERS_TYPE, json!({})));
        assert_eq!(reset.message, ApolloAnyMessage::Team(TeamMessage::Reset));
    }

    #[test]
    fn json_message_reads_border_hologram_and_marker() {
        let border = decode(&any(
            apollo::DISPLAY_BORDER_TYPE,
            json!({
                "id": "arena",
                "world": "world",
                "cancelEntry": true,
                "cancelExit": false,
                "canShrinkOrExpand": true,
                "color": 255,
                "bounds": { "minX": -1.0, "minZ": -2.0, "maxX": 3.0, "maxZ": 4.0 },
                "durationTicks": 200
            }),
        ));
        let ApolloAnyMessage::Border(BorderMessage::Display(border)) = border.message else {
            panic!("expected border display");
        };
        assert_eq!(border.id, "arena");
        assert_eq!(border.world, "world");
        assert!(border.cancel_entry && border.can_shrink_or_expand);
        assert_eq!(border.color, Some(255));
        assert_eq!(border.bounds.unwrap().max_z, 4.0);
        assert_eq!(border.duration_ticks, 200);

        let hologram = decode(&any(
            apollo::DISPLAY_HOLOGRAM_TYPE,
            json!({
                "id": "h1",
                "location": { "world": "world", "x": 1.5, "y": 64.0, "z": -2.0 },
                "showThroughWalls": true,
                "showShadow": true,
                "adventureJsonLines": ["one", "two"]
            }),
        ));
        let ApolloAnyMessage::Hologram(apollo::HologramMessage::Display(hologram)) =
            hologram.message
        else {
            panic!("expected hologram display");
        };
        assert_eq!(hologram.id, "h1");
        assert_eq!(hologram.location.unwrap().y, 64.0);
        assert!(hologram.show_through_walls && hologram.show_shadow);
        assert_eq!(hologram.adventure_json_lines, vec!["one", "two"]);

        let marker = decode(&any(
            apollo::DISPLAY_MARKER_TYPE,
            json!({
                "id": "m1",
                "location": { "world": "world", "x": 2.0, "y": 3.0, "z": 4.0 },
                "ownerName": "Steve",
                "duration": "1.5s",
                "style": { "scale": 2.0, "showDistance": 3 },
                "inGameNotification": true
            }),
        ));
        let ApolloAnyMessage::Marker(apollo::MarkerMessage::Display(marker)) = marker.message
        else {
            panic!("expected marker display");
        };
        assert_eq!(marker.id, "m1");
        assert_eq!(marker.owner_name, "Steve");
        assert_eq!(marker.duration, Some(Duration::from_millis(1_500)));
        assert_eq!(marker.style.unwrap().scale, 2.0);
        assert!(marker.in_game_notification);
    }

    #[test]
    fn json_message_reads_glow_limb_entity_and_height_limit() {
        let glow = decode(&any(
            apollo::OVERRIDE_GLOW_EFFECT_TYPE,
            json!({ "playerUuid": { "high64": "1", "low64": "2" }, "color": 255 }),
        ));
        let ApolloAnyMessage::Glow(apollo::GlowMessage::Override(glow)) = glow.message else {
            panic!("expected glow override");
        };
        assert_eq!(glow.player_uuid, Some(Uuid { high64: 1, low64: 2 }));
        assert_eq!(glow.color, Some(255));

        let limb = decode(&any(
            apollo::HIDE_BODY_PART_TYPE,
            json!({ "playerUuid": { "low64": "9" }, "bodyParts": [1, 2, 3] }),
        ));
        let ApolloAnyMessage::Limb(apollo::LimbMessage::HideBody(limb)) = limb.message else {
            panic!("expected limb hide body");
        };
        assert_eq!(limb.player_uuid.unwrap().low64, 9);
        assert_eq!(limb.body_parts, vec![1, 2, 3]);

        let entity = decode(&any(
            apollo::FLIP_ENTITY_TYPE,
            json!({ "entityIds": [{ "entityId": 7 }, { "entityId": 8, "entityUuid": { "low64": "10" } }] }),
        ));
        let ApolloAnyMessage::Entity(apollo::EntityMessage::Flip(entity)) = entity.message else {
            panic!("expected entity flip");
        };
        assert_eq!(entity.entity_ids.len(), 2);
        assert_eq!(entity.entity_ids[0].entity_id, 7);
        assert_eq!(entity.entity_ids[1].entity_uuid.unwrap().low64, 10);

        let height = decode(&any(
            apollo::OVERRIDE_HEIGHT_LIMIT_TYPE,
            json!({ "world": "world", "limit": 180, "displayNameAdventureJsonLines": "roof" }),
        ));
        let ApolloAnyMessage::HeightLimit(apollo::HeightLimitMessage::Override(height)) =
            height.message
        else {
            panic!("expected height limit override");
        };
        assert_eq!(height.world, "world");
        assert_eq!(height.limit, 180);
    }

    #[test]
    fn json_message_reads_vignette_tnt_and_colored_fire() {
        let vignette = decode(&any(
            apollo::DISPLAY_VIGNETTE_TYPE,
            json!({ "resourceLocation": "textures/misc/vignette.png", "opacity": 0.25 }),
        ));
        let ApolloAnyMessage::Vignette(apollo::VignetteMessage::Display(vignette)) =
            vignette.message
        else {
            panic!("expected vignette display");
        };
        assert_eq!(vignette.opacity, 0.25);
        assert_eq!(vignette.resource_location, "textures/misc/vignette.png");

        let tnt = decode(&any(
            apollo::SET_TNT_COUNTDOWN_TYPE,
            json!({ "entityId": { "entityId": 4, "entityUuid": { "low64": "5" } }, "durationTicks": 60 }),
        ));
        let ApolloAnyMessage::TntCountdown(apollo::TntCountdownMessage::Set(tnt)) = tnt.message
        else {
            panic!("expected tnt countdown");
        };
        assert_eq!(tnt.entity_id.unwrap().entity_id, 4);
        assert_eq!(tnt.duration_ticks, 60);

        let fire = decode(&any(
            apollo::OVERRIDE_COLORED_FIRE_TYPE,
            json!({ "playerUuid": { "low64": "11" }, "color": "0x00ff00" }),
        ));
        let ApolloAnyMessage::ColoredFire(apollo::ColoredFireMessage::Override(fire)) =
            fire.message
        else {
            panic!("expected colored fire override");
        };
        assert_eq!(fire.player_uuid.unwrap().low64, 11);
        assert_eq!(fire.color, Some(0x00ff00));
    }

    #[test]
    fn json_message_reads_staff_mods_and_nametag() {
        let staff = decode(&any(
            apollo::ENABLE_STAFF_MODS_TYPE,
            json!({ "staffMods": [1, 2, 2], "enabledByDefault": true }),
        ));
        let ApolloAnyMessage::StaffMod(apollo::StaffModMessage::Enable(staff)) = staff.message
        else {
            panic!("expected staff mods enable");
        };
        assert_eq!(staff.staff_mods, vec![1, 2, 2]);
        assert!(staff.enabled_by_default);

        let nametag = decode(&any(
            apollo::OVERRIDE_NAMETAG_TYPE,
            json!({
                "playerUuid": { "low64": "12" },
                "adventureJsonLines": ["one", "two"],
                "visibilityOverride": 2
            }),
        ));
        let ApolloAnyMessage::Nametag(apollo::NametagMessage::Override(nametag)) =
            nametag.message
        else {
            panic!("expected nametag override");
        };
        assert_eq!(nametag.player_uuid.unwrap().low64, 12);
        assert_eq!(nametag.adventure_json_lines, vec!["one", "two"]);
        assert_eq!(nametag.visibility_override, 2);
    }

    #[test]
    fn json_message_unknown_type_is_unsupported() {
        let decoded = decode(&any(
            "lunarclient.apollo.unknown.v1.NotARealMessage",
            json!({ "id": "arena" }),
        ));
        assert!(decoded.is_unsupported());
        assert_eq!(
            decoded.type_name(),
            "lunarclient.apollo.unknown.v1.NotARealMessage"
        );
        assert!(decoded.message.summary().contains("unsupported"));
        // The type URL prefix is optional, like the binary codec.
        let bare = decode(&format!("{{\"@type\":\"{}\"}}", apollo::DISPLAY_TYPE));
        assert_eq!(bare.type_name(), apollo::DISPLAY_TYPE);
    }

    #[test]
    fn json_message_rejects_malformed_and_oversized() {
        assert!(matches!(json_message(b""), Err(JsonApolloError::InvalidJson(_))));
        assert!(matches!(json_message(b"[]"), Err(JsonApolloError::InvalidJson(_))));
        assert!(matches!(
            json_message(br#"{"name":"x"}"#),
            Err(JsonApolloError::InvalidJson(_))
        ));
        assert!(matches!(
            json_message(br#"{"@type":123}"#),
            Err(JsonApolloError::InvalidJson(_))
        ));
        assert!(matches!(
            json_message(br#"{"@type":"lunarclient.apollo.waypoint.v1.DisplayWaypointMessage""#),
            Err(JsonApolloError::InvalidJson(_))
        ));
        assert_eq!(json_message(&[0xff, 0xfe]), Err(JsonApolloError::InvalidUtf8));
        let big = vec![b' '; MAX_JSON_BYTES + 1];
        assert_eq!(
            json_message(&big),
            Err(JsonApolloError::TooLarge(MAX_JSON_BYTES + 1))
        );
        // Deep nesting is bounded by serde_json's default recursion limit.
        let deep = format!("{}{}", "[".repeat(200), "]".repeat(200));
        assert!(matches!(json_message(deep.as_bytes()), Err(JsonApolloError::InvalidJson(_))));
    }

    #[test]
    fn json_message_caps_repeated_array_items() {
        let members: Vec<Value> = (0..(MAX_JSON_ARRAY_ITEMS + 10))
            .map(|i| json!({ "adventureJsonPlayerName": format!("p{i}") }))
            .collect();
        let raw = any(
            apollo::UPDATE_TEAM_MEMBERS_TYPE,
            json!({ "members": members }),
        );
        let decoded = decode(&raw);
        let ApolloAnyMessage::Team(TeamMessage::Update(update)) = decoded.message else {
            panic!("expected team update");
        };
        assert_eq!(update.members.len(), MAX_JSON_ARRAY_ITEMS);
        assert_eq!(update.members[0].adventure_json_player_name, "p0");
        assert_eq!(
            update.members[MAX_JSON_ARRAY_ITEMS - 1].adventure_json_player_name,
            format!("p{}", MAX_JSON_ARRAY_ITEMS - 1)
        );
    }
}

#[cfg(test)]
mod changed_behaviour_tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn register_and_known_channels_are_the_five_channel_set() {
        assert!(KNOWN_CHANNELS.contains(&BADLION_TIMERS_CHANNEL));
        assert!(KNOWN_CHANNELS.contains(&TRANSFER_CHANNEL));
        assert_eq!(KNOWN_CHANNELS, REGISTER_CHANNELS);
        assert_eq!(REGISTER_CHANNELS.len(), 5);
        // Registered but not Apollo: no handshake trigger.
        assert!(!HANDSHAKE_TRIGGER_CHANNELS.contains(&BADLION_TIMERS_CHANNEL));
        assert!(!HANDSHAKE_TRIGGER_CHANNELS.contains(&TRANSFER_CHANNEL));
    }

    #[test]
    fn register_intersection_reply_intersects_and_omits_fixed() {
        let server = b"lunar:apollo\0badlion:timers\0fml:handshake";
        let reply = register_intersection_reply_bytes(server).expect("non-empty overlap");
        assert_eq!(reply, b"lunar:apollo\0badlion:timers".to_vec());
        assert_eq!(
            register_reply(server),
            Some(b"lunar:apollo\0badlion:timers".to_vec())
        );
        // Disjoint lists yield no reply.
        assert!(register_intersection_reply_bytes(b"fml:handshake\0minecraft:brand").is_none());
    }

    #[test]
    fn player_handshake_field4_checkout_support() {
        // The default handshake advertises WINDOW (2), like a real 1.8.9 client.
        let default = player_handshake_value();
        assert_eq!(EMBEDDED_CHECKOUT_SUPPORT, 2);
        assert!(default.ends_with(&[0x20, 0x02]));
        // UNSPECIFIED (0) omits field 4 entirely.
        let without = player_handshake_value_with_checkout(0);
        assert!(!without.windows(2).any(|w| w == [0x20, 0x02]));
        assert_eq!(without.len(), default.len() - 2);
        // OVERLAY (1) is the other defined value.
        assert!(player_handshake_value_with_checkout(1).ends_with(&[0x20, 0x01]));
        // Golden: full Any with field 4 = WINDOW (2).
        let any = player_handshake_any_with_checkout(2);
        assert!(any.ends_with(&[0x20, 0x02]));
    }

    #[test]
    fn mod_status_is_field5_map_and_round_trips() {
        let mod_status = BTreeMap::from([
            ("cooldowns.enabled".to_string(), apollo::Value::Bool(true)),
            ("chat.chat-height".to_string(), apollo::Value::Number(0.5)),
            (
                "hitbox.player-line-color".to_string(),
                apollo::Value::String("ff000000".to_string()),
            ),
        ]);
        let base = player_handshake_value();
        let value = player_handshake_value_with_mod_status(&mod_status);
        assert_eq!(&value[..base.len()], &base[..]);
        // field 5, wire type 2 => tag 0x2a.
        assert_eq!(value[base.len()], 0x2a);
        let decoded = apollo::decode_player_handshake(&value).expect("handshake decodes");
        assert_eq!(decoded.mod_status, mod_status);
        assert_eq!(decoded.embedded_checkout_support, EMBEDDED_CHECKOUT_SUPPORT);
        assert_eq!(decoded.minecraft_version.unwrap().r#enum, MINECRAFT_VERSION);
        // The Any wrapper carries the same body.
        let any = player_handshake_any_with_mod_status(&mod_status);
        assert_eq!(any, any_envelope(PLAYER_HANDSHAKE_TYPE, &value));
    }

    #[test]
    fn reply_channel_follows_last_inbound_format() {
        assert_eq!(reply_channel(false), CHANNEL);
        assert_eq!(reply_channel(true), JSON_CHANNEL);
        assert_eq!(BINARY_REPLY_CHANNEL, CHANNEL);
    }

    #[test]
    fn json_snake_case_keys_are_accepted() {
        let raw = any_type(
            apollo::DISPLAY_TYPE,
            json!({
                "name": "Rally",
                "location": { "world": "world", "x": 1, "y": 2, "z": 3 },
                "prevent_removal": true,
                "show_beam": true,
                "highlight_block_line_width": 2.5
            }),
        );
        let decoded = json_message(raw.as_bytes()).expect("decodes");
        let ApolloAnyMessage::Waypoint(ApolloMessage::Display(wp)) = decoded.message else {
            panic!("expected waypoint");
        };
        assert!(wp.prevent_removal);
        assert!(wp.show_beam);
        assert_eq!(wp.highlight_block_line_width, 2.5);
    }

    #[test]
    fn json_configurable_settings_decode() {
        let raw = any_type(
            apollo::CONFIGURABLE_SETTINGS_TYPE,
            json!({
                "apollo_module": "beam",
                "enable": true,
                "properties": { "x": 1.0, "flag": true, "name": "v" }
            }),
        );
        let decoded = json_message(raw.as_bytes()).expect("decodes");
        let ApolloAnyMessage::Configurable(ConfigurableMessage::Settings(settings)) = decoded.message else {
            panic!("expected configurable settings");
        };
        assert_eq!(settings.target, Some(ConfigurableTarget::ApolloModule("beam".into())));
        assert!(settings.enable);
        assert_eq!(settings.properties.len(), 3);
    }

    fn any_type(type_name: &str, fields: Value) -> String {
        let mut object = fields.as_object().cloned().unwrap_or_default();
        object.insert(
            "@type".to_string(),
            Value::String(format!("{}{}", apollo::TYPE_URL_PREFIX, type_name)),
        );
        Value::Object(object).to_string()
    }
}