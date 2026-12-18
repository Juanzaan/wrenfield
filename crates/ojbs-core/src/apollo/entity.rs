//! `lunarclient.apollo.entity.v1` — entity appearance overrides.
//!
//! `OverrideRainbowSheepMessage`, `ResetRainbowSheepMessage`, `FlipEntityMessage` and
//! `ResetFlipedEntityMessage` all carry 1 `repeated entity_ids` (`common.v1.EntityId`).

use serde::{Deserialize, Serialize};

use super::common::{decode_entity_id, encode_entity_id, EntityId};
use super::wire::{check_capacity, guard_len};
use super::{expect_wire, put_message, ApolloError, Reader};

pub const OVERRIDE_RAINBOW_SHEEP_TYPE: &str =
    "lunarclient.apollo.entity.v1.OverrideRainbowSheepMessage";
pub const RESET_RAINBOW_SHEEP_TYPE: &str =
    "lunarclient.apollo.entity.v1.ResetRainbowSheepMessage";
pub const FLIP_ENTITY_TYPE: &str = "lunarclient.apollo.entity.v1.FlipEntityMessage";
pub const RESET_FLIPED_ENTITY_TYPE: &str =
    "lunarclient.apollo.entity.v1.ResetFlipedEntityMessage";

macro_rules! entity_id_list {
    ($struct_name:ident, $decode:ident, $encode:ident) => {
        /// One `lunarclient.apollo.entity.v1` message whose only field is
        /// `repeated common.v1.EntityId entity_ids = 1`.
        #[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
        #[serde(default, rename_all = "camelCase")]
        pub struct $struct_name {
            pub entity_ids: Vec<EntityId>,
        }

        pub fn $decode(bytes: &[u8]) -> Result<$struct_name, ApolloError> {
            guard_len(bytes)?;
            let mut out = $struct_name::default();
            let mut r = Reader::new(bytes);
            while let Some((field, wire)) = r.tag()? {
                match field {
                    1 => {
                        expect_wire(field, wire, 2)?;
                        let body = r.bytes()?;
                        check_capacity(out.entity_ids.len(), 1)?;
                        out.entity_ids.push(decode_entity_id(body)?);
                    }
                    _ => r.skip(wire)?,
                }
            }
            Ok(out)
        }

        pub fn $encode(msg: &$struct_name) -> Vec<u8> {
            let mut out = Vec::new();
            for entity in &msg.entity_ids {
                put_message(&mut out, 1, &encode_entity_id(entity));
            }
            out
        }
    };
}

entity_id_list!(
    OverrideRainbowSheep,
    decode_override_rainbow_sheep,
    encode_override_rainbow_sheep
);
entity_id_list!(
    ResetRainbowSheep,
    decode_reset_rainbow_sheep,
    encode_reset_rainbow_sheep
);
entity_id_list!(FlipEntity, decode_flip_entity, encode_flip_entity);
entity_id_list!(
    ResetFlipedEntity,
    decode_reset_fliped_entity,
    encode_reset_fliped_entity
);

/// Decoded `lunarclient.apollo.entity.v1` message.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum EntityMessage {
    OverrideRainbowSheep(OverrideRainbowSheep),
    ResetRainbowSheep(ResetRainbowSheep),
    Flip(FlipEntity),
    ResetFliped(ResetFlipedEntity),
}

pub fn type_name(msg: &EntityMessage) -> &'static str {
    match msg {
        EntityMessage::OverrideRainbowSheep(_) => OVERRIDE_RAINBOW_SHEEP_TYPE,
        EntityMessage::ResetRainbowSheep(_) => RESET_RAINBOW_SHEEP_TYPE,
        EntityMessage::Flip(_) => FLIP_ENTITY_TYPE,
        EntityMessage::ResetFliped(_) => RESET_FLIPED_ENTITY_TYPE,
    }
}

pub fn summary(msg: &EntityMessage) -> String {
    match msg {
        EntityMessage::OverrideRainbowSheep(m) => {
            format!("entity rainbow sheep entities={}", m.entity_ids.len())
        }
        EntityMessage::ResetRainbowSheep(m) => {
            format!("entity reset rainbow sheep entities={}", m.entity_ids.len())
        }
        EntityMessage::Flip(m) => format!("entity flip entities={}", m.entity_ids.len()),
        EntityMessage::ResetFliped(m) => format!("entity reset flip entities={}", m.entity_ids.len()),
    }
}

pub fn decode_body(name: &str, body: &[u8]) -> Result<Option<EntityMessage>, ApolloError> {
    let msg = match name {
        OVERRIDE_RAINBOW_SHEEP_TYPE => {
            EntityMessage::OverrideRainbowSheep(decode_override_rainbow_sheep(body)?)
        }
        RESET_RAINBOW_SHEEP_TYPE => {
            EntityMessage::ResetRainbowSheep(decode_reset_rainbow_sheep(body)?)
        }
        FLIP_ENTITY_TYPE => EntityMessage::Flip(decode_flip_entity(body)?),
        RESET_FLIPED_ENTITY_TYPE => EntityMessage::ResetFliped(decode_reset_fliped_entity(body)?),
        _ => return Ok(None),
    };
    Ok(Some(msg))
}

pub fn encode_body(msg: &EntityMessage) -> (&'static str, Vec<u8>) {
    match msg {
        EntityMessage::OverrideRainbowSheep(m) => {
            (OVERRIDE_RAINBOW_SHEEP_TYPE, encode_override_rainbow_sheep(m))
        }
        EntityMessage::ResetRainbowSheep(m) => {
            (RESET_RAINBOW_SHEEP_TYPE, encode_reset_rainbow_sheep(m))
        }
        EntityMessage::Flip(m) => (FLIP_ENTITY_TYPE, encode_flip_entity(m)),
        EntityMessage::ResetFliped(m) => (RESET_FLIPED_ENTITY_TYPE, encode_reset_fliped_entity(m)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::apollo::common::Uuid;

    fn sample() -> OverrideRainbowSheep {
        OverrideRainbowSheep {
            entity_ids: vec![
                EntityId {
                    entity_id: 42,
                    entity_uuid: Some(Uuid { high64: 1, low64: 2 }),
                },
                EntityId {
                    entity_id: -1,
                    entity_uuid: None,
                },
            ],
        }
    }

    #[test]
    fn entity_messages_round_trip() {
        let msg = sample();
        let bytes = encode_override_rainbow_sheep(&msg);
        assert_eq!(decode_override_rainbow_sheep(&bytes).unwrap(), msg);
        assert_eq!(
            encode_override_rainbow_sheep(&decode_override_rainbow_sheep(&bytes).unwrap()),
            bytes
        );
        let flip = FlipEntity {
            entity_ids: vec![EntityId { entity_id: 7, entity_uuid: None }],
        };
        let bytes = encode_flip_entity(&flip);
        assert_eq!(decode_flip_entity(&bytes).unwrap(), flip);
    }

    #[test]
    fn entity_matches_golden_bytes() {
        let msg = OverrideRainbowSheep {
            entity_ids: vec![EntityId { entity_id: 5, entity_uuid: None }],
        };
        assert_eq!(
            encode_override_rainbow_sheep(&msg),
            vec![0x0a, 0x02, 0x08, 0x05],
            "field 1 EntityId {{ entity_id = 5 }}"
        );
    }

    #[test]
    fn entity_empty_message_uses_defaults() {
        assert_eq!(decode_override_rainbow_sheep(&[]).unwrap(), OverrideRainbowSheep::default());
        assert!(encode_override_rainbow_sheep(&OverrideRainbowSheep::default()).is_empty());
        assert_eq!(
            decode_body(RESET_FLIPED_ENTITY_TYPE, &[]).unwrap(),
            Some(EntityMessage::ResetFliped(ResetFlipedEntity::default()))
        );
    }

    #[test]
    fn entity_rejects_malformed_input() {
        assert_eq!(
            decode_override_rainbow_sheep(&[0x08, 0x01]),
            Err(ApolloError::WrongWireType { field: 1, expected: 2, got: 0 })
        );
        assert_eq!(
            decode_override_rainbow_sheep(&[0x0a, 0x02, 0x08]),
            Err(ApolloError::Truncated)
        );
    }
}
