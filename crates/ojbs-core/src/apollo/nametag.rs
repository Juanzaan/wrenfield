//! `lunarclient.apollo.nametag.v1` — per-player nametag overrides.
//!
//! `OverrideNametagMessage`: 1 `player_uuid` (`common.v1.Uuid`),
//! 2 `repeated lines` (`common.v1.Component`, deprecated),
//! 3 `repeated adventure_json_lines` (string), 4 `visibility_override`
//! (`NametagVisibilityOverride`). `ResetNametagMessage`: 1 `player_uuid`.
//! `ResetNametagsMessage`: empty.

use serde::{Deserialize, Serialize};

use super::common::{decode_component, decode_uuid, encode_component, encode_uuid, Component, Uuid};
use super::wire::{check_capacity, guard_len, read_message, read_repeated_string};
use super::{
    expect_wire, put_int32, put_message, validate_empty_message, ApolloError, Reader,
};

pub const OVERRIDE_NAMETAG_TYPE: &str =
    "lunarclient.apollo.nametag.v1.OverrideNametagMessage";
pub const RESET_NAMETAG_TYPE: &str = "lunarclient.apollo.nametag.v1.ResetNametagMessage";
pub const RESET_NAMETAGS_TYPE: &str = "lunarclient.apollo.nametag.v1.ResetNametagsMessage";

/// `lunarclient.apollo.nametag.v1.NametagVisibilityOverride` numeric values.
#[repr(i32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NametagVisibilityOverride {
    Unspecified = 0,
    None = 1,
    Shown = 2,
    Hidden = 3,
}

/// `lunarclient.apollo.nametag.v1.OverrideNametagMessage`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct OverrideNametag {
    pub player_uuid: Option<Uuid>,
    pub lines: Vec<Component>,
    pub adventure_json_lines: Vec<String>,
    pub visibility_override: i32,
}

pub fn decode_override_nametag(bytes: &[u8]) -> Result<OverrideNametag, ApolloError> {
    guard_len(bytes)?;
    let mut out = OverrideNametag::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                let body = read_message(&mut r, field, wire)?;
                out.player_uuid = Some(decode_uuid(body)?);
            }
            2 => {
                expect_wire(field, wire, 2)?;
                let body = r.bytes()?;
                check_capacity(out.lines.len(), 1)?;
                out.lines.push(decode_component(body)?);
            }
            3 => read_repeated_string(&mut r, field, wire, &mut out.adventure_json_lines)?,
            4 => {
                expect_wire(field, wire, 0)?;
                out.visibility_override = r.int32()?;
            }
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_override_nametag(msg: &OverrideNametag) -> Vec<u8> {
    let mut out = Vec::new();
    if let Some(uuid) = &msg.player_uuid {
        put_message(&mut out, 1, &encode_uuid(uuid));
    }
    for line in &msg.lines {
        put_message(&mut out, 2, &encode_component(line));
    }
    for line in &msg.adventure_json_lines {
        super::put_bytes_field(&mut out, 3, line.as_bytes());
    }
    if msg.visibility_override != 0 {
        put_int32(&mut out, 4, msg.visibility_override);
    }
    out
}

/// `lunarclient.apollo.nametag.v1.ResetNametagMessage`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ResetNametag {
    pub player_uuid: Option<Uuid>,
}

pub fn decode_reset_nametag(bytes: &[u8]) -> Result<ResetNametag, ApolloError> {
    guard_len(bytes)?;
    let mut out = ResetNametag::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                let body = read_message(&mut r, field, wire)?;
                out.player_uuid = Some(decode_uuid(body)?);
            }
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_reset_nametag(msg: &ResetNametag) -> Vec<u8> {
    let mut out = Vec::new();
    if let Some(uuid) = &msg.player_uuid {
        put_message(&mut out, 1, &encode_uuid(uuid));
    }
    out
}

/// Decoded `lunarclient.apollo.nametag.v1` message.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum NametagMessage {
    Override(OverrideNametag),
    Reset(ResetNametag),
    ResetAll,
}

pub fn type_name(msg: &NametagMessage) -> &'static str {
    match msg {
        NametagMessage::Override(_) => OVERRIDE_NAMETAG_TYPE,
        NametagMessage::Reset(_) => RESET_NAMETAG_TYPE,
        NametagMessage::ResetAll => RESET_NAMETAGS_TYPE,
    }
}

pub fn summary(msg: &NametagMessage) -> String {
    match msg {
        NametagMessage::Override(m) => format!(
            "nametag override lines={} adventure_lines={} visibility={}",
            m.lines.len(),
            m.adventure_json_lines.len(),
            m.visibility_override
        ),
        NametagMessage::Reset(m) => format!(
            "nametag reset uuid={}",
            m.player_uuid.map(|u| u.to_u128()).unwrap_or(0)
        ),
        NametagMessage::ResetAll => "nametag reset all".to_string(),
    }
}

pub fn decode_body(name: &str, body: &[u8]) -> Result<Option<NametagMessage>, ApolloError> {
    let msg = match name {
        OVERRIDE_NAMETAG_TYPE => NametagMessage::Override(decode_override_nametag(body)?),
        RESET_NAMETAG_TYPE => NametagMessage::Reset(decode_reset_nametag(body)?),
        RESET_NAMETAGS_TYPE => {
            guard_len(body)?;
            validate_empty_message(body)?;
            NametagMessage::ResetAll
        }
        _ => return Ok(None),
    };
    Ok(Some(msg))
}

pub fn encode_body(msg: &NametagMessage) -> (&'static str, Vec<u8>) {
    match msg {
        NametagMessage::Override(m) => (OVERRIDE_NAMETAG_TYPE, encode_override_nametag(m)),
        NametagMessage::Reset(m) => (RESET_NAMETAG_TYPE, encode_reset_nametag(m)),
        NametagMessage::ResetAll => (RESET_NAMETAGS_TYPE, Vec::new()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> OverrideNametag {
        OverrideNametag {
            player_uuid: Some(Uuid {
                high64: 0x1122,
                low64: 0x3344,
            }),
            lines: vec![Component {
                content: "legacy".to_string(),
                ..Default::default()
            }],
            adventure_json_lines: vec!["{\"text\":\"a\"}".to_string(), String::new()],
            visibility_override: NametagVisibilityOverride::Hidden as i32,
        }
    }

    #[test]
    fn override_nametag_round_trips() {
        let msg = sample();
        let bytes = encode_override_nametag(&msg);
        assert_eq!(decode_override_nametag(&bytes).unwrap(), msg);
        assert_eq!(
            encode_override_nametag(&decode_override_nametag(&bytes).unwrap()),
            bytes
        );
        assert_eq!(
            decode_body(OVERRIDE_NAMETAG_TYPE, &bytes).unwrap(),
            Some(NametagMessage::Override(msg))
        );
    }

    #[test]
    fn nametag_matches_golden_bytes() {
        let msg = OverrideNametag {
            visibility_override: NametagVisibilityOverride::Shown as i32,
            ..Default::default()
        };
        assert_eq!(encode_override_nametag(&msg), vec![0x20, 0x02]);
    }

    #[test]
    fn nametag_empty_message_uses_defaults() {
        assert_eq!(decode_override_nametag(&[]).unwrap(), OverrideNametag::default());
        assert!(encode_override_nametag(&OverrideNametag::default()).is_empty());
        assert_eq!(decode_body(RESET_NAMETAGS_TYPE, &[]).unwrap(), Some(NametagMessage::ResetAll));
    }

    #[test]
    fn nametag_rejects_malformed_input() {
        assert_eq!(
            decode_override_nametag(&[0x08, 0x01]),
            Err(ApolloError::WrongWireType { field: 1, expected: 2, got: 0 })
        );
        assert_eq!(decode_override_nametag(&[0x12, 0x02, 0x0a]), Err(ApolloError::Truncated));
        assert_eq!(
            decode_body(OVERRIDE_NAMETAG_TYPE, &[0x1a, 0x01, 0xff]),
            Err(ApolloError::InvalidUtf8)
        );
        assert_eq!(decode_body(RESET_NAMETAGS_TYPE, &[0x08]), Err(ApolloError::Truncated));
    }
}
