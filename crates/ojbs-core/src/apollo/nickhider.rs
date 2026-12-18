//! `lunarclient.apollo.nickhider.v1` — override the local player's displayed nick.
//!
//! `OverrideNickHiderMessage`: 1 `nick`. `ResetNickHiderMessage`: empty.

use serde::{Deserialize, Serialize};

use super::wire::guard_len;
use super::{expect_wire, put_string, validate_empty_message, ApolloError, Reader};

pub const OVERRIDE_NICK_HIDER_TYPE: &str =
    "lunarclient.apollo.nickhider.v1.OverrideNickHiderMessage";
pub const RESET_NICK_HIDER_TYPE: &str = "lunarclient.apollo.nickhider.v1.ResetNickHiderMessage";

/// `lunarclient.apollo.nickhider.v1.OverrideNickHiderMessage`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct OverrideNickHider {
    pub nick: String,
}

pub fn decode_override_nick_hider(bytes: &[u8]) -> Result<OverrideNickHider, ApolloError> {
    guard_len(bytes)?;
    let mut out = OverrideNickHider::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                expect_wire(field, wire, 2)?;
                out.nick = r.string()?;
            }
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_override_nick_hider(msg: &OverrideNickHider) -> Vec<u8> {
    let mut out = Vec::new();
    put_string(&mut out, 1, &msg.nick);
    out
}

/// Decoded `lunarclient.apollo.nickhider.v1` message.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum NickHiderMessage {
    Override(OverrideNickHider),
    Reset,
}

pub fn type_name(msg: &NickHiderMessage) -> &'static str {
    match msg {
        NickHiderMessage::Override(_) => OVERRIDE_NICK_HIDER_TYPE,
        NickHiderMessage::Reset => RESET_NICK_HIDER_TYPE,
    }
}

pub fn summary(msg: &NickHiderMessage) -> String {
    match msg {
        NickHiderMessage::Override(m) => format!("nickhider override nick=\"{}\"", m.nick),
        NickHiderMessage::Reset => "nickhider reset".to_string(),
    }
}

pub fn decode_body(name: &str, body: &[u8]) -> Result<Option<NickHiderMessage>, ApolloError> {
    let msg = match name {
        OVERRIDE_NICK_HIDER_TYPE => NickHiderMessage::Override(decode_override_nick_hider(body)?),
        RESET_NICK_HIDER_TYPE => {
            guard_len(body)?;
            validate_empty_message(body)?;
            NickHiderMessage::Reset
        }
        _ => return Ok(None),
    };
    Ok(Some(msg))
}

pub fn encode_body(msg: &NickHiderMessage) -> (&'static str, Vec<u8>) {
    match msg {
        NickHiderMessage::Override(m) => (OVERRIDE_NICK_HIDER_TYPE, encode_override_nick_hider(m)),
        NickHiderMessage::Reset => (RESET_NICK_HIDER_TYPE, Vec::new()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nickhider_round_trips() {
        let msg = OverrideNickHider {
            nick: "Hidden".to_string(),
        };
        let bytes = encode_override_nick_hider(&msg);
        assert_eq!(decode_override_nick_hider(&bytes).unwrap(), msg);
        assert_eq!(
            decode_body(OVERRIDE_NICK_HIDER_TYPE, &bytes).unwrap(),
            Some(NickHiderMessage::Override(msg))
        );
    }

    #[test]
    fn nickhider_matches_golden_bytes() {
        let msg = OverrideNickHider {
            nick: "ab".to_string(),
        };
        assert_eq!(encode_override_nick_hider(&msg), vec![0x0a, 0x02, b'a', b'b']);
    }

    #[test]
    fn nickhider_empty_message_uses_defaults() {
        assert_eq!(decode_override_nick_hider(&[]).unwrap(), OverrideNickHider::default());
        assert!(encode_override_nick_hider(&OverrideNickHider::default()).is_empty());
        assert_eq!(
            decode_body(RESET_NICK_HIDER_TYPE, &[]).unwrap(),
            Some(NickHiderMessage::Reset)
        );
    }

    #[test]
    fn nickhider_rejects_malformed_input() {
        assert_eq!(
            decode_override_nick_hider(&[0x08, 0x01]),
            Err(ApolloError::WrongWireType { field: 1, expected: 2, got: 0 })
        );
        assert_eq!(
            decode_override_nick_hider(&[0x0a, 0x01, 0xff]),
            Err(ApolloError::InvalidUtf8)
        );
    }
}
