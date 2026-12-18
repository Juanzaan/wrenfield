//! `lunarclient.apollo.limb.v1` — hide armor pieces and body parts on a player.
//!
//! `HideArmorPiecesMessage` / `ResetArmorPiecesMessage`: 1 `player_uuid`
//! (`common.v1.Uuid`), 2 `repeated armor_pieces` (`ArmorPiece`, packed enum).
//! `HideBodyPartMessage` / `ResetBodyPartMessage`: 1 `player_uuid`,
//! 2 `repeated body_parts` (`BodyPart`, packed enum).

use serde::{Deserialize, Serialize};

use super::common::{decode_uuid, encode_uuid, Uuid};
use super::wire::{guard_len, put_packed_i32, read_message, read_repeated_i32};
use super::{put_message, ApolloError, Reader};

pub const HIDE_ARMOR_PIECES_TYPE: &str = "lunarclient.apollo.limb.v1.HideArmorPiecesMessage";
pub const RESET_ARMOR_PIECES_TYPE: &str = "lunarclient.apollo.limb.v1.ResetArmorPiecesMessage";
pub const HIDE_BODY_PART_TYPE: &str = "lunarclient.apollo.limb.v1.HideBodyPartMessage";
pub const RESET_BODY_PART_TYPE: &str = "lunarclient.apollo.limb.v1.ResetBodyPartMessage";

/// `lunarclient.apollo.limb.v1.ArmorPiece` numeric values (`armor_pieces` stores raw `i32`).
#[repr(i32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ArmorPiece {
    Unspecified = 0,
    Helmet = 1,
    Chestplate = 2,
    Leggings = 3,
    Boots = 4,
}

/// `lunarclient.apollo.limb.v1.BodyPart` numeric values (`body_parts` stores raw `i32`).
#[repr(i32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BodyPart {
    Unspecified = 0,
    Head = 1,
    Torso = 2,
    LeftArm = 3,
    RightArm = 4,
    LeftLeg = 5,
    RightLeg = 6,
}

/// `lunarclient.apollo.limb.v1.HideArmorPiecesMessage`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct HideArmorPieces {
    pub player_uuid: Option<Uuid>,
    pub armor_pieces: Vec<i32>,
}

pub fn decode_hide_armor_pieces(bytes: &[u8]) -> Result<HideArmorPieces, ApolloError> {
    guard_len(bytes)?;
    let mut out = HideArmorPieces::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                let body = read_message(&mut r, field, wire)?;
                out.player_uuid = Some(decode_uuid(body)?);
            }
            2 => read_repeated_i32(&mut r, field, wire, &mut out.armor_pieces, false)?,
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_hide_armor_pieces(msg: &HideArmorPieces) -> Vec<u8> {
    let mut out = Vec::new();
    if let Some(uuid) = &msg.player_uuid {
        put_message(&mut out, 1, &encode_uuid(uuid));
    }
    put_packed_i32(&mut out, 2, &msg.armor_pieces);
    out
}

/// `lunarclient.apollo.limb.v1.ResetArmorPiecesMessage`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ResetArmorPieces {
    pub player_uuid: Option<Uuid>,
    pub armor_pieces: Vec<i32>,
}

pub fn decode_reset_armor_pieces(bytes: &[u8]) -> Result<ResetArmorPieces, ApolloError> {
    guard_len(bytes)?;
    let mut out = ResetArmorPieces::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                let body = read_message(&mut r, field, wire)?;
                out.player_uuid = Some(decode_uuid(body)?);
            }
            2 => read_repeated_i32(&mut r, field, wire, &mut out.armor_pieces, false)?,
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_reset_armor_pieces(msg: &ResetArmorPieces) -> Vec<u8> {
    let mut out = Vec::new();
    if let Some(uuid) = &msg.player_uuid {
        put_message(&mut out, 1, &encode_uuid(uuid));
    }
    put_packed_i32(&mut out, 2, &msg.armor_pieces);
    out
}

/// `lunarclient.apollo.limb.v1.HideBodyPartMessage`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct HideBodyPart {
    pub player_uuid: Option<Uuid>,
    pub body_parts: Vec<i32>,
}

pub fn decode_hide_body_part(bytes: &[u8]) -> Result<HideBodyPart, ApolloError> {
    guard_len(bytes)?;
    let mut out = HideBodyPart::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                let body = read_message(&mut r, field, wire)?;
                out.player_uuid = Some(decode_uuid(body)?);
            }
            2 => read_repeated_i32(&mut r, field, wire, &mut out.body_parts, false)?,
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_hide_body_part(msg: &HideBodyPart) -> Vec<u8> {
    let mut out = Vec::new();
    if let Some(uuid) = &msg.player_uuid {
        put_message(&mut out, 1, &encode_uuid(uuid));
    }
    put_packed_i32(&mut out, 2, &msg.body_parts);
    out
}

/// `lunarclient.apollo.limb.v1.ResetBodyPartMessage`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ResetBodyPart {
    pub player_uuid: Option<Uuid>,
    pub body_parts: Vec<i32>,
}

pub fn decode_reset_body_part(bytes: &[u8]) -> Result<ResetBodyPart, ApolloError> {
    guard_len(bytes)?;
    let mut out = ResetBodyPart::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                let body = read_message(&mut r, field, wire)?;
                out.player_uuid = Some(decode_uuid(body)?);
            }
            2 => read_repeated_i32(&mut r, field, wire, &mut out.body_parts, false)?,
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_reset_body_part(msg: &ResetBodyPart) -> Vec<u8> {
    let mut out = Vec::new();
    if let Some(uuid) = &msg.player_uuid {
        put_message(&mut out, 1, &encode_uuid(uuid));
    }
    put_packed_i32(&mut out, 2, &msg.body_parts);
    out
}

/// Decoded `lunarclient.apollo.limb.v1` message.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum LimbMessage {
    HideArmor(HideArmorPieces),
    ResetArmor(ResetArmorPieces),
    HideBody(HideBodyPart),
    ResetBody(ResetBodyPart),
}

pub fn type_name(msg: &LimbMessage) -> &'static str {
    match msg {
        LimbMessage::HideArmor(_) => HIDE_ARMOR_PIECES_TYPE,
        LimbMessage::ResetArmor(_) => RESET_ARMOR_PIECES_TYPE,
        LimbMessage::HideBody(_) => HIDE_BODY_PART_TYPE,
        LimbMessage::ResetBody(_) => RESET_BODY_PART_TYPE,
    }
}

pub fn summary(msg: &LimbMessage) -> String {
    match msg {
        LimbMessage::HideArmor(m) => format!("limb hide armor pieces={:?}", m.armor_pieces),
        LimbMessage::ResetArmor(m) => format!("limb reset armor pieces={:?}", m.armor_pieces),
        LimbMessage::HideBody(m) => format!("limb hide body parts={:?}", m.body_parts),
        LimbMessage::ResetBody(m) => format!("limb reset body parts={:?}", m.body_parts),
    }
}

pub fn decode_body(name: &str, body: &[u8]) -> Result<Option<LimbMessage>, ApolloError> {
    let msg = match name {
        HIDE_ARMOR_PIECES_TYPE => LimbMessage::HideArmor(decode_hide_armor_pieces(body)?),
        RESET_ARMOR_PIECES_TYPE => LimbMessage::ResetArmor(decode_reset_armor_pieces(body)?),
        HIDE_BODY_PART_TYPE => LimbMessage::HideBody(decode_hide_body_part(body)?),
        RESET_BODY_PART_TYPE => LimbMessage::ResetBody(decode_reset_body_part(body)?),
        _ => return Ok(None),
    };
    Ok(Some(msg))
}

pub fn encode_body(msg: &LimbMessage) -> (&'static str, Vec<u8>) {
    match msg {
        LimbMessage::HideArmor(m) => (HIDE_ARMOR_PIECES_TYPE, encode_hide_armor_pieces(m)),
        LimbMessage::ResetArmor(m) => (RESET_ARMOR_PIECES_TYPE, encode_reset_armor_pieces(m)),
        LimbMessage::HideBody(m) => (HIDE_BODY_PART_TYPE, encode_hide_body_part(m)),
        LimbMessage::ResetBody(m) => (RESET_BODY_PART_TYPE, encode_reset_body_part(m)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn limb_messages_round_trip() {
        let armor = HideArmorPieces {
            player_uuid: Some(Uuid { high64: 7, low64: 8 }),
            armor_pieces: vec![ArmorPiece::Helmet as i32, ArmorPiece::Boots as i32],
        };
        let bytes = encode_hide_armor_pieces(&armor);
        assert_eq!(decode_hide_armor_pieces(&bytes).unwrap(), armor);
        assert_eq!(encode_hide_armor_pieces(&decode_hide_armor_pieces(&bytes).unwrap()), bytes);

        let body = ResetBodyPart {
            player_uuid: Some(Uuid { high64: 1, low64: 2 }),
            body_parts: vec![BodyPart::Head as i32, BodyPart::RightLeg as i32],
        };
        let bytes = encode_reset_body_part(&body);
        assert_eq!(decode_reset_body_part(&bytes).unwrap(), body);
    }

    #[test]
    fn limb_matches_golden_bytes() {
        let msg = HideArmorPieces {
            player_uuid: None,
            armor_pieces: vec![ArmorPiece::Helmet as i32, ArmorPiece::Boots as i32],
        };
        assert_eq!(
            encode_hide_armor_pieces(&msg),
            vec![0x12, 0x02, 0x01, 0x04],
            "field 2 packed armor pieces"
        );
        // Unpacked enum elements are accepted too.
        assert_eq!(
            decode_hide_armor_pieces(&[0x10, 0x01, 0x10, 0x04]).unwrap().armor_pieces,
            vec![1, 4]
        );
    }

    #[test]
    fn limb_empty_message_uses_defaults() {
        assert_eq!(decode_hide_armor_pieces(&[]).unwrap(), HideArmorPieces::default());
        assert!(encode_hide_armor_pieces(&HideArmorPieces::default()).is_empty());
        assert_eq!(decode_reset_body_part(&[]).unwrap(), ResetBodyPart::default());
    }

    #[test]
    fn limb_rejects_malformed_input() {
        assert_eq!(
            decode_hide_armor_pieces(&[0x08, 0x01]),
            Err(ApolloError::WrongWireType { field: 1, expected: 2, got: 0 })
        );
        // Declared packed length outlives the buffer.
        assert_eq!(decode_hide_armor_pieces(&[0x12, 0x05, 0x01]), Err(ApolloError::Truncated));
    }
}
