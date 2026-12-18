//! `lunarclient.apollo.tntcountdown.v1` — TNT fuse countdown display.
//!
//! `SetTntCountdownMessage`: 1 `entity_id` (`common.v1.EntityId`),
//! 2 `duration_ticks` (int32).

use serde::{Deserialize, Serialize};

use super::common::{decode_entity_id, encode_entity_id, EntityId};
use super::wire::{guard_len, read_message};
use super::{expect_wire, put_int32, put_message, ApolloError, Reader};

pub const SET_TNT_COUNTDOWN_TYPE: &str =
    "lunarclient.apollo.tntcountdown.v1.SetTntCountdownMessage";

/// `lunarclient.apollo.tntcountdown.v1.SetTntCountdownMessage`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct SetTntCountdown {
    pub entity_id: Option<EntityId>,
    pub duration_ticks: i32,
}

pub fn decode_set_tnt_countdown(bytes: &[u8]) -> Result<SetTntCountdown, ApolloError> {
    guard_len(bytes)?;
    let mut out = SetTntCountdown::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                let body = read_message(&mut r, field, wire)?;
                out.entity_id = Some(decode_entity_id(body)?);
            }
            2 => {
                expect_wire(field, wire, 0)?;
                out.duration_ticks = r.int32()?;
            }
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_set_tnt_countdown(msg: &SetTntCountdown) -> Vec<u8> {
    let mut out = Vec::new();
    if let Some(entity) = &msg.entity_id {
        put_message(&mut out, 1, &encode_entity_id(entity));
    }
    if msg.duration_ticks != 0 {
        put_int32(&mut out, 2, msg.duration_ticks);
    }
    out
}

/// Decoded `lunarclient.apollo.tntcountdown.v1` message.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TntCountdownMessage {
    Set(SetTntCountdown),
}

pub fn type_name(msg: &TntCountdownMessage) -> &'static str {
    match msg {
        TntCountdownMessage::Set(_) => SET_TNT_COUNTDOWN_TYPE,
    }
}

pub fn summary(msg: &TntCountdownMessage) -> String {
    match msg {
        TntCountdownMessage::Set(m) => format!(
            "tnt countdown entity={} ticks={}",
            m.entity_id.as_ref().map(|e| e.entity_id).unwrap_or(0),
            m.duration_ticks
        ),
    }
}

pub fn decode_body(name: &str, body: &[u8]) -> Result<Option<TntCountdownMessage>, ApolloError> {
    let msg = match name {
        SET_TNT_COUNTDOWN_TYPE => TntCountdownMessage::Set(decode_set_tnt_countdown(body)?),
        _ => return Ok(None),
    };
    Ok(Some(msg))
}

pub fn encode_body(msg: &TntCountdownMessage) -> (&'static str, Vec<u8>) {
    match msg {
        TntCountdownMessage::Set(m) => (SET_TNT_COUNTDOWN_TYPE, encode_set_tnt_countdown(m)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> SetTntCountdown {
        SetTntCountdown {
            entity_id: Some(EntityId {
                entity_id: 77,
                entity_uuid: None,
            }),
            duration_ticks: 60,
        }
    }

    #[test]
    fn tntcountdown_round_trips() {
        let msg = sample();
        let bytes = encode_set_tnt_countdown(&msg);
        assert_eq!(decode_set_tnt_countdown(&bytes).unwrap(), msg);
        assert_eq!(
            encode_set_tnt_countdown(&decode_set_tnt_countdown(&bytes).unwrap()),
            bytes
        );
        assert_eq!(
            decode_body(SET_TNT_COUNTDOWN_TYPE, &bytes).unwrap(),
            Some(TntCountdownMessage::Set(msg))
        );
    }

    #[test]
    fn tntcountdown_matches_golden_bytes() {
        let msg = SetTntCountdown {
            entity_id: Some(EntityId { entity_id: 1, entity_uuid: None }),
            duration_ticks: 20,
        };
        assert_eq!(
            encode_set_tnt_countdown(&msg),
            vec![0x0a, 0x02, 0x08, 0x01, 0x10, 0x14],
            "field 1 EntityId {{ entity_id = 1 }}, field 2 duration_ticks"
        );
    }

    #[test]
    fn tntcountdown_empty_message_uses_defaults() {
        assert_eq!(decode_set_tnt_countdown(&[]).unwrap(), SetTntCountdown::default());
        assert!(encode_set_tnt_countdown(&SetTntCountdown::default()).is_empty());
    }

    #[test]
    fn tntcountdown_rejects_malformed_input() {
        assert_eq!(
            decode_set_tnt_countdown(&[0x08, 0x01]),
            Err(ApolloError::WrongWireType { field: 1, expected: 2, got: 0 })
        );
        assert_eq!(decode_set_tnt_countdown(&[0x0a, 0x02, 0x08]), Err(ApolloError::Truncated));
    }
}
