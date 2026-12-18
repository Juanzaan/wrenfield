//! `lunarclient.apollo.heightlimit.v1` — per-world build height limits.
//!
//! `OverrideHeightLimitMessage`: 1 `world`, 2 `limit` (int32),
//! 3 `display_name_adventure_json_lines`. `RemoveHeightLimitMessage`: 1 `world`.
//! `ResetHeightLimitsMessage`: empty.

use serde::{Deserialize, Serialize};

use super::wire::guard_len;
use super::{
    expect_wire, put_int32, put_string, validate_empty_message, ApolloError, Reader,
};

pub const OVERRIDE_HEIGHT_LIMIT_TYPE: &str =
    "lunarclient.apollo.heightlimit.v1.OverrideHeightLimitMessage";
pub const REMOVE_HEIGHT_LIMIT_TYPE: &str =
    "lunarclient.apollo.heightlimit.v1.RemoveHeightLimitMessage";
pub const RESET_HEIGHT_LIMITS_TYPE: &str =
    "lunarclient.apollo.heightlimit.v1.ResetHeightLimitsMessage";

/// `lunarclient.apollo.heightlimit.v1.OverrideHeightLimitMessage`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct OverrideHeightLimit {
    pub world: String,
    pub limit: i32,
    pub display_name_adventure_json_lines: String,
}

pub fn decode_override_height_limit(bytes: &[u8]) -> Result<OverrideHeightLimit, ApolloError> {
    guard_len(bytes)?;
    let mut out = OverrideHeightLimit::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                expect_wire(field, wire, 2)?;
                out.world = r.string()?;
            }
            2 => {
                expect_wire(field, wire, 0)?;
                out.limit = r.int32()?;
            }
            3 => {
                expect_wire(field, wire, 2)?;
                out.display_name_adventure_json_lines = r.string()?;
            }
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_override_height_limit(msg: &OverrideHeightLimit) -> Vec<u8> {
    let mut out = Vec::new();
    put_string(&mut out, 1, &msg.world);
    if msg.limit != 0 {
        put_int32(&mut out, 2, msg.limit);
    }
    put_string(&mut out, 3, &msg.display_name_adventure_json_lines);
    out
}

/// `lunarclient.apollo.heightlimit.v1.RemoveHeightLimitMessage`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct RemoveHeightLimit {
    pub world: String,
}

pub fn decode_remove_height_limit(bytes: &[u8]) -> Result<RemoveHeightLimit, ApolloError> {
    guard_len(bytes)?;
    let mut out = RemoveHeightLimit::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                expect_wire(field, wire, 2)?;
                out.world = r.string()?;
            }
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_remove_height_limit(msg: &RemoveHeightLimit) -> Vec<u8> {
    let mut out = Vec::new();
    put_string(&mut out, 1, &msg.world);
    out
}

/// Decoded `lunarclient.apollo.heightlimit.v1` message.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum HeightLimitMessage {
    Override(OverrideHeightLimit),
    Remove(RemoveHeightLimit),
    Reset,
}

pub fn type_name(msg: &HeightLimitMessage) -> &'static str {
    match msg {
        HeightLimitMessage::Override(_) => OVERRIDE_HEIGHT_LIMIT_TYPE,
        HeightLimitMessage::Remove(_) => REMOVE_HEIGHT_LIMIT_TYPE,
        HeightLimitMessage::Reset => RESET_HEIGHT_LIMITS_TYPE,
    }
}

pub fn summary(msg: &HeightLimitMessage) -> String {
    match msg {
        HeightLimitMessage::Override(m) => {
            format!("heightlimit override world=\"{}\" limit={}", m.world, m.limit)
        }
        HeightLimitMessage::Remove(m) => format!("heightlimit remove world=\"{}\"", m.world),
        HeightLimitMessage::Reset => "heightlimit reset".to_string(),
    }
}

pub fn decode_body(name: &str, body: &[u8]) -> Result<Option<HeightLimitMessage>, ApolloError> {
    let msg = match name {
        OVERRIDE_HEIGHT_LIMIT_TYPE => HeightLimitMessage::Override(decode_override_height_limit(body)?),
        REMOVE_HEIGHT_LIMIT_TYPE => HeightLimitMessage::Remove(decode_remove_height_limit(body)?),
        RESET_HEIGHT_LIMITS_TYPE => {
            guard_len(body)?;
            validate_empty_message(body)?;
            HeightLimitMessage::Reset
        }
        _ => return Ok(None),
    };
    Ok(Some(msg))
}

pub fn encode_body(msg: &HeightLimitMessage) -> (&'static str, Vec<u8>) {
    match msg {
        HeightLimitMessage::Override(m) => (OVERRIDE_HEIGHT_LIMIT_TYPE, encode_override_height_limit(m)),
        HeightLimitMessage::Remove(m) => (REMOVE_HEIGHT_LIMIT_TYPE, encode_remove_height_limit(m)),
        HeightLimitMessage::Reset => (RESET_HEIGHT_LIMITS_TYPE, Vec::new()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn heightlimit_round_trips() {
        let msg = OverrideHeightLimit {
            world: "world".to_string(),
            limit: 320,
            display_name_adventure_json_lines: "{\"text\":\"Build limit\"}".to_string(),
        };
        let bytes = encode_override_height_limit(&msg);
        assert_eq!(decode_override_height_limit(&bytes).unwrap(), msg);
        assert_eq!(
            encode_override_height_limit(&decode_override_height_limit(&bytes).unwrap()),
            bytes
        );
        assert_eq!(
            decode_body(OVERRIDE_HEIGHT_LIMIT_TYPE, &bytes).unwrap(),
            Some(HeightLimitMessage::Override(msg))
        );
    }

    #[test]
    fn heightlimit_matches_golden_bytes() {
        let msg = OverrideHeightLimit {
            world: "w".to_string(),
            limit: 2,
            ..Default::default()
        };
        assert_eq!(encode_override_height_limit(&msg), vec![0x0a, 0x01, b'w', 0x10, 0x02]);
    }

    #[test]
    fn heightlimit_empty_message_uses_defaults() {
        assert_eq!(decode_override_height_limit(&[]).unwrap(), OverrideHeightLimit::default());
        assert!(encode_remove_height_limit(&RemoveHeightLimit::default()).is_empty());
        assert_eq!(
            decode_body(RESET_HEIGHT_LIMITS_TYPE, &[]).unwrap(),
            Some(HeightLimitMessage::Reset)
        );
    }

    #[test]
    fn heightlimit_rejects_malformed_input() {
        assert_eq!(
            decode_override_height_limit(&[0x08, 0x01]),
            Err(ApolloError::WrongWireType { field: 1, expected: 2, got: 0 })
        );
        assert_eq!(decode_remove_height_limit(&[0x0a, 0x02, b'w']), Err(ApolloError::Truncated));
    }
}
