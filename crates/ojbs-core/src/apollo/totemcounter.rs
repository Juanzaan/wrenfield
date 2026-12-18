//! `lunarclient.apollo.totemcounter.v1` — totem pop counters per player.
//!
//! `TotemCounter`: 1 `player_uuid` (`common.v1.Uuid`), 2 `pops` (int32).
//! `OverrideTotemCountersMessage`: 1 `repeated totem_counters`.
//! `ResetTotemCounterMessage`: 1 `repeated player_uuids`.
//! `ResetTotemCountersMessage`: empty.

use serde::{Deserialize, Serialize};

use super::common::{decode_uuid, encode_uuid, Uuid};
use super::wire::{check_capacity, guard_len, read_message};
use super::{expect_wire, put_int32, put_message, validate_empty_message, ApolloError, Reader};

pub const TOTEM_COUNTER_TYPE: &str = "lunarclient.apollo.totemcounter.v1.TotemCounter";
pub const OVERRIDE_TOTEM_COUNTERS_TYPE: &str =
    "lunarclient.apollo.totemcounter.v1.OverrideTotemCountersMessage";
pub const RESET_TOTEM_COUNTER_TYPE: &str =
    "lunarclient.apollo.totemcounter.v1.ResetTotemCounterMessage";
pub const RESET_TOTEM_COUNTERS_TYPE: &str =
    "lunarclient.apollo.totemcounter.v1.ResetTotemCountersMessage";

/// `lunarclient.apollo.totemcounter.v1.TotemCounter`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct TotemCounter {
    pub player_uuid: Option<Uuid>,
    pub pops: i32,
}

pub fn decode_totem_counter(bytes: &[u8]) -> Result<TotemCounter, ApolloError> {
    guard_len(bytes)?;
    let mut out = TotemCounter::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                let body = read_message(&mut r, field, wire)?;
                out.player_uuid = Some(decode_uuid(body)?);
            }
            2 => {
                expect_wire(field, wire, 0)?;
                out.pops = r.int32()?;
            }
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_totem_counter(msg: &TotemCounter) -> Vec<u8> {
    let mut out = Vec::new();
    if let Some(uuid) = &msg.player_uuid {
        put_message(&mut out, 1, &encode_uuid(uuid));
    }
    if msg.pops != 0 {
        put_int32(&mut out, 2, msg.pops);
    }
    out
}

/// `lunarclient.apollo.totemcounter.v1.OverrideTotemCountersMessage`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct OverrideTotemCounters {
    pub totem_counters: Vec<TotemCounter>,
}

pub fn decode_override_totem_counters(
    bytes: &[u8],
) -> Result<OverrideTotemCounters, ApolloError> {
    guard_len(bytes)?;
    let mut out = OverrideTotemCounters::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                expect_wire(field, wire, 2)?;
                let body = r.bytes()?;
                check_capacity(out.totem_counters.len(), 1)?;
                out.totem_counters.push(decode_totem_counter(body)?);
            }
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_override_totem_counters(msg: &OverrideTotemCounters) -> Vec<u8> {
    let mut out = Vec::new();
    for counter in &msg.totem_counters {
        put_message(&mut out, 1, &encode_totem_counter(counter));
    }
    out
}

/// `lunarclient.apollo.totemcounter.v1.ResetTotemCounterMessage`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ResetTotemCounter {
    pub player_uuids: Vec<Uuid>,
}

pub fn decode_reset_totem_counter(bytes: &[u8]) -> Result<ResetTotemCounter, ApolloError> {
    guard_len(bytes)?;
    let mut out = ResetTotemCounter::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                expect_wire(field, wire, 2)?;
                let body = r.bytes()?;
                check_capacity(out.player_uuids.len(), 1)?;
                out.player_uuids.push(decode_uuid(body)?);
            }
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_reset_totem_counter(msg: &ResetTotemCounter) -> Vec<u8> {
    let mut out = Vec::new();
    for uuid in &msg.player_uuids {
        put_message(&mut out, 1, &encode_uuid(uuid));
    }
    out
}

/// Decoded `lunarclient.apollo.totemcounter.v1` message.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TotemCounterMessage {
    Counter(TotemCounter),
    Override(OverrideTotemCounters),
    Reset(ResetTotemCounter),
    ResetAll,
}

pub fn type_name(msg: &TotemCounterMessage) -> &'static str {
    match msg {
        TotemCounterMessage::Counter(_) => TOTEM_COUNTER_TYPE,
        TotemCounterMessage::Override(_) => OVERRIDE_TOTEM_COUNTERS_TYPE,
        TotemCounterMessage::Reset(_) => RESET_TOTEM_COUNTER_TYPE,
        TotemCounterMessage::ResetAll => RESET_TOTEM_COUNTERS_TYPE,
    }
}

pub fn summary(msg: &TotemCounterMessage) -> String {
    match msg {
        TotemCounterMessage::Counter(m) => format!(
            "totem counter uuid={} pops={}",
            m.player_uuid.map(|u| u.to_u128()).unwrap_or(0),
            m.pops
        ),
        TotemCounterMessage::Override(m) => {
            format!("totem override count={}", m.totem_counters.len())
        }
        TotemCounterMessage::Reset(m) => format!("totem reset players={}", m.player_uuids.len()),
        TotemCounterMessage::ResetAll => "totem reset all".to_string(),
    }
}

pub fn decode_body(name: &str, body: &[u8]) -> Result<Option<TotemCounterMessage>, ApolloError> {
    let msg = match name {
        TOTEM_COUNTER_TYPE => TotemCounterMessage::Counter(decode_totem_counter(body)?),
        OVERRIDE_TOTEM_COUNTERS_TYPE => {
            TotemCounterMessage::Override(decode_override_totem_counters(body)?)
        }
        RESET_TOTEM_COUNTER_TYPE => TotemCounterMessage::Reset(decode_reset_totem_counter(body)?),
        RESET_TOTEM_COUNTERS_TYPE => {
            guard_len(body)?;
            validate_empty_message(body)?;
            TotemCounterMessage::ResetAll
        }
        _ => return Ok(None),
    };
    Ok(Some(msg))
}

pub fn encode_body(msg: &TotemCounterMessage) -> (&'static str, Vec<u8>) {
    match msg {
        TotemCounterMessage::Counter(m) => (TOTEM_COUNTER_TYPE, encode_totem_counter(m)),
        TotemCounterMessage::Override(m) => {
            (OVERRIDE_TOTEM_COUNTERS_TYPE, encode_override_totem_counters(m))
        }
        TotemCounterMessage::Reset(m) => (RESET_TOTEM_COUNTER_TYPE, encode_reset_totem_counter(m)),
        TotemCounterMessage::ResetAll => (RESET_TOTEM_COUNTERS_TYPE, Vec::new()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn totemcounter_round_trips() {
        let override_msg = OverrideTotemCounters {
            totem_counters: vec![
                TotemCounter {
                    player_uuid: Some(Uuid { high64: 9, low64: 8 }),
                    pops: 3,
                },
                TotemCounter::default(),
            ],
        };
        let bytes = encode_override_totem_counters(&override_msg);
        assert_eq!(decode_override_totem_counters(&bytes).unwrap(), override_msg);
        assert_eq!(
            encode_override_totem_counters(&decode_override_totem_counters(&bytes).unwrap()),
            bytes
        );

        let reset = ResetTotemCounter {
            player_uuids: vec![Uuid { high64: 1, low64: 2 }],
        };
        let bytes = encode_reset_totem_counter(&reset);
        assert_eq!(decode_reset_totem_counter(&bytes).unwrap(), reset);
        assert_eq!(
            decode_body(RESET_TOTEM_COUNTER_TYPE, &bytes).unwrap(),
            Some(TotemCounterMessage::Reset(reset))
        );
    }

    #[test]
    fn totemcounter_matches_golden_bytes() {
        let msg = TotemCounter {
            player_uuid: None,
            pops: 2,
        };
        assert_eq!(encode_totem_counter(&msg), vec![0x10, 0x02]);
        let override_msg = OverrideTotemCounters {
            totem_counters: vec![TotemCounter::default()],
        };
        assert_eq!(encode_override_totem_counters(&override_msg), vec![0x0a, 0x00]);
    }

    #[test]
    fn totemcounter_empty_message_uses_defaults() {
        assert_eq!(decode_totem_counter(&[]).unwrap(), TotemCounter::default());
        assert!(encode_totem_counter(&TotemCounter::default()).is_empty());
        assert_eq!(
            decode_body(RESET_TOTEM_COUNTERS_TYPE, &[]).unwrap(),
            Some(TotemCounterMessage::ResetAll)
        );
    }

    #[test]
    fn totemcounter_rejects_malformed_input() {
        assert_eq!(
            decode_totem_counter(&[0x08, 0x01]),
            Err(ApolloError::WrongWireType { field: 1, expected: 2, got: 0 })
        );
        assert_eq!(
            decode_override_totem_counters(&[0x0a, 0x02, 0x08]),
            Err(ApolloError::Truncated)
        );
    }
}
