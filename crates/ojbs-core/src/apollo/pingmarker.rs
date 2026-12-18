//! `lunarclient.apollo.pingmarker.v1` — ping marker types and player pings.
//!
//! `SetPingMarkerTypeMessage`: 1 `id`, 2 `icon` (`common.v1.Icon`).
//! `SetPingMarkerTypesMessage`: 1 `repeated types` (`SetPingMarkerTypeMessage`).
//! `RemovePingMarkerTypeMessage`: 1 `id`. `ResetPingMarkerTypesMessage`: empty.
//! `RequestPlayerPingMessage`: 1 `id` (`common.v1.Uuid`), 2 `type`,
//! 3 `source_location` (`common.v1.Location`), 4 `target_location`.
//! `DisplayPlayerPingMessage`: 1 `id`, 2 `type`, 3 `location`, 4 `color`,
//! 5 `icon`, 6 `sound` (`common.v1.Sound`), 7 `duration` (`google.protobuf.Duration`),
//! 8 `focus`. `RemovePlayerPingMessage`: 1 `id`. `ResetPlayerPingMessage`: empty.

use serde::{Deserialize, Serialize};

use super::common::{
    decode_duration, decode_icon, decode_location, decode_sound, decode_uuid, encode_duration,
    encode_icon, encode_location, encode_sound, encode_uuid, put_color_field, read_color,
    Duration, Icon, Location, Sound, Uuid,
};
use super::wire::{check_capacity, guard_len, read_message};
use super::{
    expect_wire, put_bool, put_message, put_string, validate_empty_message, ApolloError, Reader,
};

pub const SET_PING_MARKER_TYPE_TYPE: &str =
    "lunarclient.apollo.pingmarker.v1.SetPingMarkerTypeMessage";
pub const SET_PING_MARKER_TYPES_TYPE: &str =
    "lunarclient.apollo.pingmarker.v1.SetPingMarkerTypesMessage";
pub const REMOVE_PING_MARKER_TYPE_TYPE: &str =
    "lunarclient.apollo.pingmarker.v1.RemovePingMarkerTypeMessage";
pub const RESET_PING_MARKER_TYPES_TYPE: &str =
    "lunarclient.apollo.pingmarker.v1.ResetPingMarkerTypesMessage";
pub const REQUEST_PLAYER_PING_TYPE: &str =
    "lunarclient.apollo.pingmarker.v1.RequestPlayerPingMessage";
pub const DISPLAY_PLAYER_PING_TYPE: &str =
    "lunarclient.apollo.pingmarker.v1.DisplayPlayerPingMessage";
pub const REMOVE_PLAYER_PING_TYPE: &str =
    "lunarclient.apollo.pingmarker.v1.RemovePlayerPingMessage";
pub const RESET_PLAYER_PING_TYPE: &str =
    "lunarclient.apollo.pingmarker.v1.ResetPlayerPingMessage";

/// `lunarclient.apollo.pingmarker.v1.SetPingMarkerTypeMessage`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct SetPingMarkerType {
    pub id: String,
    pub icon: Option<Icon>,
}

pub fn decode_set_ping_marker_type(bytes: &[u8]) -> Result<SetPingMarkerType, ApolloError> {
    guard_len(bytes)?;
    let mut out = SetPingMarkerType::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                expect_wire(field, wire, 2)?;
                out.id = r.string()?;
            }
            2 => {
                let body = read_message(&mut r, field, wire)?;
                out.icon = Some(decode_icon(body)?);
            }
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_set_ping_marker_type(msg: &SetPingMarkerType) -> Vec<u8> {
    let mut out = Vec::new();
    put_string(&mut out, 1, &msg.id);
    if let Some(icon) = &msg.icon {
        put_message(&mut out, 2, &encode_icon(icon));
    }
    out
}

/// `lunarclient.apollo.pingmarker.v1.SetPingMarkerTypesMessage`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct SetPingMarkerTypes {
    pub types: Vec<SetPingMarkerType>,
}

pub fn decode_set_ping_marker_types(bytes: &[u8]) -> Result<SetPingMarkerTypes, ApolloError> {
    guard_len(bytes)?;
    let mut out = SetPingMarkerTypes::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                expect_wire(field, wire, 2)?;
                let body = r.bytes()?;
                check_capacity(out.types.len(), 1)?;
                out.types.push(decode_set_ping_marker_type(body)?);
            }
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_set_ping_marker_types(msg: &SetPingMarkerTypes) -> Vec<u8> {
    let mut out = Vec::new();
    for marker in &msg.types {
        put_message(&mut out, 1, &encode_set_ping_marker_type(marker));
    }
    out
}

/// `lunarclient.apollo.pingmarker.v1.RemovePingMarkerTypeMessage`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct RemovePingMarkerType {
    pub id: String,
}

pub fn decode_remove_ping_marker_type(bytes: &[u8]) -> Result<RemovePingMarkerType, ApolloError> {
    guard_len(bytes)?;
    let mut out = RemovePingMarkerType::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                expect_wire(field, wire, 2)?;
                out.id = r.string()?;
            }
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_remove_ping_marker_type(msg: &RemovePingMarkerType) -> Vec<u8> {
    let mut out = Vec::new();
    put_string(&mut out, 1, &msg.id);
    out
}

/// `lunarclient.apollo.pingmarker.v1.RequestPlayerPingMessage`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct RequestPlayerPing {
    pub id: Option<Uuid>,
    pub r#type: String,
    pub source_location: Option<Location>,
    pub target_location: Option<Location>,
}

pub fn decode_request_player_ping(bytes: &[u8]) -> Result<RequestPlayerPing, ApolloError> {
    guard_len(bytes)?;
    let mut out = RequestPlayerPing::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                let body = read_message(&mut r, field, wire)?;
                out.id = Some(decode_uuid(body)?);
            }
            2 => {
                expect_wire(field, wire, 2)?;
                out.r#type = r.string()?;
            }
            3 => {
                let body = read_message(&mut r, field, wire)?;
                out.source_location = Some(decode_location(body)?);
            }
            4 => {
                let body = read_message(&mut r, field, wire)?;
                out.target_location = Some(decode_location(body)?);
            }
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_request_player_ping(msg: &RequestPlayerPing) -> Vec<u8> {
    let mut out = Vec::new();
    if let Some(uuid) = &msg.id {
        put_message(&mut out, 1, &encode_uuid(uuid));
    }
    put_string(&mut out, 2, &msg.r#type);
    if let Some(location) = &msg.source_location {
        put_message(&mut out, 3, &encode_location(location));
    }
    if let Some(location) = &msg.target_location {
        put_message(&mut out, 4, &encode_location(location));
    }
    out
}

/// `lunarclient.apollo.pingmarker.v1.DisplayPlayerPingMessage`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct DisplayPlayerPing {
    pub id: Option<Uuid>,
    pub r#type: String,
    pub location: Option<Location>,
    pub color: Option<u32>,
    pub icon: Option<Icon>,
    pub sound: Option<Sound>,
    pub duration: Option<Duration>,
    pub focus: bool,
}

pub fn decode_display_player_ping(bytes: &[u8]) -> Result<DisplayPlayerPing, ApolloError> {
    guard_len(bytes)?;
    let mut out = DisplayPlayerPing::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                let body = read_message(&mut r, field, wire)?;
                out.id = Some(decode_uuid(body)?);
            }
            2 => {
                expect_wire(field, wire, 2)?;
                out.r#type = r.string()?;
            }
            3 => {
                let body = read_message(&mut r, field, wire)?;
                out.location = Some(decode_location(body)?);
            }
            4 => out.color = Some(read_color(&mut r, field, wire)?),
            5 => {
                let body = read_message(&mut r, field, wire)?;
                out.icon = Some(decode_icon(body)?);
            }
            6 => {
                let body = read_message(&mut r, field, wire)?;
                out.sound = Some(decode_sound(body)?);
            }
            7 => {
                let body = read_message(&mut r, field, wire)?;
                out.duration = Some(decode_duration(body)?);
            }
            8 => {
                expect_wire(field, wire, 0)?;
                out.focus = r.varint()? != 0;
            }
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_display_player_ping(msg: &DisplayPlayerPing) -> Vec<u8> {
    let mut out = Vec::new();
    if let Some(uuid) = &msg.id {
        put_message(&mut out, 1, &encode_uuid(uuid));
    }
    put_string(&mut out, 2, &msg.r#type);
    if let Some(location) = &msg.location {
        put_message(&mut out, 3, &encode_location(location));
    }
    if let Some(color) = msg.color {
        put_color_field(&mut out, 4, color);
    }
    if let Some(icon) = &msg.icon {
        put_message(&mut out, 5, &encode_icon(icon));
    }
    if let Some(sound) = &msg.sound {
        put_message(&mut out, 6, &encode_sound(sound));
    }
    if let Some(duration) = &msg.duration {
        put_message(&mut out, 7, &encode_duration(duration));
    }
    put_bool(&mut out, 8, msg.focus);
    out
}

/// `lunarclient.apollo.pingmarker.v1.RemovePlayerPingMessage`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct RemovePlayerPing {
    pub id: Option<Uuid>,
}

pub fn decode_remove_player_ping(bytes: &[u8]) -> Result<RemovePlayerPing, ApolloError> {
    guard_len(bytes)?;
    let mut out = RemovePlayerPing::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                let body = read_message(&mut r, field, wire)?;
                out.id = Some(decode_uuid(body)?);
            }
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_remove_player_ping(msg: &RemovePlayerPing) -> Vec<u8> {
    let mut out = Vec::new();
    if let Some(uuid) = &msg.id {
        put_message(&mut out, 1, &encode_uuid(uuid));
    }
    out
}

/// Decoded `lunarclient.apollo.pingmarker.v1` message.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PingMarkerMessage {
    SetType(SetPingMarkerType),
    SetTypes(SetPingMarkerTypes),
    RemoveType(RemovePingMarkerType),
    ResetTypes,
    Request(RequestPlayerPing),
    Display(DisplayPlayerPing),
    Remove(RemovePlayerPing),
    Reset,
}

pub fn type_name(msg: &PingMarkerMessage) -> &'static str {
    match msg {
        PingMarkerMessage::SetType(_) => SET_PING_MARKER_TYPE_TYPE,
        PingMarkerMessage::SetTypes(_) => SET_PING_MARKER_TYPES_TYPE,
        PingMarkerMessage::RemoveType(_) => REMOVE_PING_MARKER_TYPE_TYPE,
        PingMarkerMessage::ResetTypes => RESET_PING_MARKER_TYPES_TYPE,
        PingMarkerMessage::Request(_) => REQUEST_PLAYER_PING_TYPE,
        PingMarkerMessage::Display(_) => DISPLAY_PLAYER_PING_TYPE,
        PingMarkerMessage::Remove(_) => REMOVE_PLAYER_PING_TYPE,
        PingMarkerMessage::Reset => RESET_PLAYER_PING_TYPE,
    }
}

pub fn summary(msg: &PingMarkerMessage) -> String {
    match msg {
        PingMarkerMessage::SetType(m) => format!("ping marker type id=\"{}\"", m.id),
        PingMarkerMessage::SetTypes(m) => format!("ping marker types count={}", m.types.len()),
        PingMarkerMessage::RemoveType(m) => format!("ping marker remove type id=\"{}\"", m.id),
        PingMarkerMessage::ResetTypes => "ping marker reset types".to_string(),
        PingMarkerMessage::Request(m) => format!(
            "ping request type=\"{}\" source={} target={}",
            m.r#type,
            m.source_location.as_ref().map(|l| l.world.as_str()).unwrap_or("none"),
            m.target_location.as_ref().map(|l| l.world.as_str()).unwrap_or("none")
        ),
        PingMarkerMessage::Display(m) => format!(
            "ping display type=\"{}\" world=\"{}\" focus={}",
            m.r#type,
            m.location.as_ref().map(|l| l.world.as_str()).unwrap_or("none"),
            m.focus
        ),
        PingMarkerMessage::Remove(m) => format!(
            "ping remove uuid={}",
            m.id.map(|u| u.to_u128()).unwrap_or(0)
        ),
        PingMarkerMessage::Reset => "ping reset".to_string(),
    }
}

pub fn decode_body(name: &str, body: &[u8]) -> Result<Option<PingMarkerMessage>, ApolloError> {
    let msg = match name {
        SET_PING_MARKER_TYPE_TYPE => PingMarkerMessage::SetType(decode_set_ping_marker_type(body)?),
        SET_PING_MARKER_TYPES_TYPE => {
            PingMarkerMessage::SetTypes(decode_set_ping_marker_types(body)?)
        }
        REMOVE_PING_MARKER_TYPE_TYPE => {
            PingMarkerMessage::RemoveType(decode_remove_ping_marker_type(body)?)
        }
        RESET_PING_MARKER_TYPES_TYPE => {
            guard_len(body)?;
            validate_empty_message(body)?;
            PingMarkerMessage::ResetTypes
        }
        REQUEST_PLAYER_PING_TYPE => PingMarkerMessage::Request(decode_request_player_ping(body)?),
        DISPLAY_PLAYER_PING_TYPE => PingMarkerMessage::Display(decode_display_player_ping(body)?),
        REMOVE_PLAYER_PING_TYPE => PingMarkerMessage::Remove(decode_remove_player_ping(body)?),
        RESET_PLAYER_PING_TYPE => {
            guard_len(body)?;
            validate_empty_message(body)?;
            PingMarkerMessage::Reset
        }
        _ => return Ok(None),
    };
    Ok(Some(msg))
}

pub fn encode_body(msg: &PingMarkerMessage) -> (&'static str, Vec<u8>) {
    match msg {
        PingMarkerMessage::SetType(m) => (SET_PING_MARKER_TYPE_TYPE, encode_set_ping_marker_type(m)),
        PingMarkerMessage::SetTypes(m) => {
            (SET_PING_MARKER_TYPES_TYPE, encode_set_ping_marker_types(m))
        }
        PingMarkerMessage::RemoveType(m) => {
            (REMOVE_PING_MARKER_TYPE_TYPE, encode_remove_ping_marker_type(m))
        }
        PingMarkerMessage::ResetTypes => (RESET_PING_MARKER_TYPES_TYPE, Vec::new()),
        PingMarkerMessage::Request(m) => (REQUEST_PLAYER_PING_TYPE, encode_request_player_ping(m)),
        PingMarkerMessage::Display(m) => (DISPLAY_PLAYER_PING_TYPE, encode_display_player_ping(m)),
        PingMarkerMessage::Remove(m) => (REMOVE_PLAYER_PING_TYPE, encode_remove_player_ping(m)),
        PingMarkerMessage::Reset => (RESET_PLAYER_PING_TYPE, Vec::new()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_display() -> DisplayPlayerPing {
        DisplayPlayerPing {
            id: Some(Uuid { high64: 5, low64: 6 }),
            r#type: "enemy".to_string(),
            location: Some(Location {
                world: "world".to_string(),
                x: 1.0,
                y: 2.0,
                z: 3.0,
            }),
            color: Some(0xffff_0000),
            icon: None,
            sound: Some(Sound {
                simple_resource_location: Some(
                    super::super::common::SimpleResourceLocationSound {
                        resource_location: "minecraft:ping".to_string(),
                    },
                ),
            }),
            duration: Some(Duration::from_seconds(3)),
            focus: true,
        }
    }

    #[test]
    fn pingmarker_messages_round_trip() {
        let msg = sample_display();
        let bytes = encode_display_player_ping(&msg);
        assert_eq!(decode_display_player_ping(&bytes).unwrap(), msg);
        assert_eq!(
            encode_display_player_ping(&decode_display_player_ping(&bytes).unwrap()),
            bytes
        );
        let request = RequestPlayerPing {
            id: Some(Uuid { high64: 1, low64: 0 }),
            r#type: "here".to_string(),
            source_location: Some(Location::default()),
            target_location: Some(Location {
                world: "world_nether".to_string(),
                x: -1.0,
                y: 0.0,
                z: 1.0,
            }),
        };
        let bytes = encode_request_player_ping(&request);
        assert_eq!(decode_request_player_ping(&bytes).unwrap(), request);
    }

    #[test]
    fn pingmarker_matches_golden_bytes() {
        let msg = RemovePingMarkerType {
            id: "x".to_string(),
        };
        assert_eq!(encode_remove_ping_marker_type(&msg), vec![0x0a, 0x01, b'x']);
        let focus = DisplayPlayerPing {
            focus: true,
            ..Default::default()
        };
        assert_eq!(encode_display_player_ping(&focus), vec![0x40, 0x01], "field 8 focus");
    }

    #[test]
    fn pingmarker_empty_message_uses_defaults() {
        assert_eq!(decode_display_player_ping(&[]).unwrap(), DisplayPlayerPing::default());
        assert!(encode_display_player_ping(&DisplayPlayerPing::default()).is_empty());
        assert_eq!(decode_body(RESET_PLAYER_PING_TYPE, &[]).unwrap(), Some(PingMarkerMessage::Reset));
        assert_eq!(decode_set_ping_marker_types(&[]).unwrap(), SetPingMarkerTypes::default());
    }

    #[test]
    fn pingmarker_rejects_malformed_input() {
        assert_eq!(
            decode_set_ping_marker_type(&[0x08, 0x01]),
            Err(ApolloError::WrongWireType { field: 1, expected: 2, got: 0 })
        );
        assert_eq!(decode_remove_ping_marker_type(&[0x0a, 0x02]), Err(ApolloError::Truncated));
        assert_eq!(
            decode_set_ping_marker_types(&[0x0a, 0x02, 0x08]),
            Err(ApolloError::Truncated)
        );
        assert_eq!(decode_body(RESET_PING_MARKER_TYPES_TYPE, &[0x08]), Err(ApolloError::Truncated));
    }
}
