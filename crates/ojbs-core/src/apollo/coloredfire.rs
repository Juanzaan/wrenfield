//! `lunarclient.apollo.coloredfire.v1` — per-player colored fire.
//!
//! `OverrideColoredFireMessage`: 1 `player_uuid` (`common.v1.Uuid`),
//! 2 `color` (`common.v1.Color`). `ResetColoredFireMessage`: 1 `player_uuid`.
//! `ResetColoredFiresMessage`: empty.

use serde::{Deserialize, Serialize};

use super::common::{decode_uuid, encode_uuid, put_color_field, read_color, Uuid};
use super::wire::{guard_len, read_message};
use super::{put_message, validate_empty_message, ApolloError, Reader};

pub const OVERRIDE_COLORED_FIRE_TYPE: &str =
    "lunarclient.apollo.coloredfire.v1.OverrideColoredFireMessage";
pub const RESET_COLORED_FIRE_TYPE: &str =
    "lunarclient.apollo.coloredfire.v1.ResetColoredFireMessage";
pub const RESET_COLORED_FIRES_TYPE: &str =
    "lunarclient.apollo.coloredfire.v1.ResetColoredFiresMessage";

/// `lunarclient.apollo.coloredfire.v1.OverrideColoredFireMessage`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct OverrideColoredFire {
    pub player_uuid: Option<Uuid>,
    pub color: Option<u32>,
}

pub fn decode_override_colored_fire(bytes: &[u8]) -> Result<OverrideColoredFire, ApolloError> {
    guard_len(bytes)?;
    let mut out = OverrideColoredFire::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                let body = read_message(&mut r, field, wire)?;
                out.player_uuid = Some(decode_uuid(body)?);
            }
            2 => out.color = Some(read_color(&mut r, field, wire)?),
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_override_colored_fire(msg: &OverrideColoredFire) -> Vec<u8> {
    let mut out = Vec::new();
    if let Some(uuid) = &msg.player_uuid {
        put_message(&mut out, 1, &encode_uuid(uuid));
    }
    if let Some(color) = msg.color {
        put_color_field(&mut out, 2, color);
    }
    out
}

/// `lunarclient.apollo.coloredfire.v1.ResetColoredFireMessage`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ResetColoredFire {
    pub player_uuid: Option<Uuid>,
}

pub fn decode_reset_colored_fire(bytes: &[u8]) -> Result<ResetColoredFire, ApolloError> {
    guard_len(bytes)?;
    let mut out = ResetColoredFire::default();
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

pub fn encode_reset_colored_fire(msg: &ResetColoredFire) -> Vec<u8> {
    let mut out = Vec::new();
    if let Some(uuid) = &msg.player_uuid {
        put_message(&mut out, 1, &encode_uuid(uuid));
    }
    out
}

/// Decoded `lunarclient.apollo.coloredfire.v1` message.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ColoredFireMessage {
    Override(OverrideColoredFire),
    Reset(ResetColoredFire),
    ResetAll,
}

pub fn type_name(msg: &ColoredFireMessage) -> &'static str {
    match msg {
        ColoredFireMessage::Override(_) => OVERRIDE_COLORED_FIRE_TYPE,
        ColoredFireMessage::Reset(_) => RESET_COLORED_FIRE_TYPE,
        ColoredFireMessage::ResetAll => RESET_COLORED_FIRES_TYPE,
    }
}

pub fn summary(msg: &ColoredFireMessage) -> String {
    match msg {
        ColoredFireMessage::Override(m) => format!(
            "coloredfire override uuid={} color={}",
            m.player_uuid.map(|u| u.to_u128()).unwrap_or(0),
            m.color.map(|c| format!("{c:#010x}")).unwrap_or_else(|| "none".to_string())
        ),
        ColoredFireMessage::Reset(m) => format!(
            "coloredfire reset uuid={}",
            m.player_uuid.map(|u| u.to_u128()).unwrap_or(0)
        ),
        ColoredFireMessage::ResetAll => "coloredfire reset all".to_string(),
    }
}

pub fn decode_body(name: &str, body: &[u8]) -> Result<Option<ColoredFireMessage>, ApolloError> {
    let msg = match name {
        OVERRIDE_COLORED_FIRE_TYPE => ColoredFireMessage::Override(decode_override_colored_fire(body)?),
        RESET_COLORED_FIRE_TYPE => ColoredFireMessage::Reset(decode_reset_colored_fire(body)?),
        RESET_COLORED_FIRES_TYPE => {
            guard_len(body)?;
            validate_empty_message(body)?;
            ColoredFireMessage::ResetAll
        }
        _ => return Ok(None),
    };
    Ok(Some(msg))
}

pub fn encode_body(msg: &ColoredFireMessage) -> (&'static str, Vec<u8>) {
    match msg {
        ColoredFireMessage::Override(m) => (OVERRIDE_COLORED_FIRE_TYPE, encode_override_colored_fire(m)),
        ColoredFireMessage::Reset(m) => (RESET_COLORED_FIRE_TYPE, encode_reset_colored_fire(m)),
        ColoredFireMessage::ResetAll => (RESET_COLORED_FIRES_TYPE, Vec::new()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn coloredfire_round_trips() {
        let msg = OverrideColoredFire {
            player_uuid: Some(Uuid { high64: 1, low64: 2 }),
            color: Some(0xff00_00ff),
        };
        let bytes = encode_override_colored_fire(&msg);
        assert_eq!(decode_override_colored_fire(&bytes).unwrap(), msg);
        assert_eq!(
            encode_override_colored_fire(&decode_override_colored_fire(&bytes).unwrap()),
            bytes
        );
        assert_eq!(
            decode_body(OVERRIDE_COLORED_FIRE_TYPE, &bytes).unwrap(),
            Some(ColoredFireMessage::Override(msg))
        );
    }

    #[test]
    fn coloredfire_matches_golden_bytes() {
        let msg = OverrideColoredFire {
            color: Some(1),
            ..Default::default()
        };
        assert_eq!(encode_override_colored_fire(&msg), vec![0x12, 0x02, 0x08, 0x01]);
    }

    #[test]
    fn coloredfire_empty_message_uses_defaults() {
        assert_eq!(decode_override_colored_fire(&[]).unwrap(), OverrideColoredFire::default());
        assert!(encode_override_colored_fire(&OverrideColoredFire::default()).is_empty());
        assert_eq!(
            decode_body(RESET_COLORED_FIRES_TYPE, &[]).unwrap(),
            Some(ColoredFireMessage::ResetAll)
        );
    }

    #[test]
    fn coloredfire_rejects_malformed_input() {
        assert_eq!(
            decode_override_colored_fire(&[0x08, 0x01]),
            Err(ApolloError::WrongWireType { field: 1, expected: 2, got: 0 })
        );
        assert_eq!(decode_override_colored_fire(&[0x12, 0x01, 0x08]), Err(ApolloError::Truncated));
    }
}
