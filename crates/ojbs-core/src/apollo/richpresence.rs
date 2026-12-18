//! `lunarclient.apollo.richpresence.v1` — Discord rich presence override.
//!
//! `OverrideServerRichPresenceMessage`: 1 `game_name`, 2 `game_variant_name`,
//! 3 `game_state`, 4 `player_state`, 5 `map_name`, 6 `sub_server`,
//! 7 `team_current_size` (int32), 8 `team_max_size` (int32).
//! `ResetServerRichPresenceMessage`: empty.

use serde::{Deserialize, Serialize};

use super::wire::guard_len;
use super::{expect_wire, put_int32, put_string, validate_empty_message, ApolloError, Reader};

pub const OVERRIDE_SERVER_RICH_PRESENCE_TYPE: &str =
    "lunarclient.apollo.richpresence.v1.OverrideServerRichPresenceMessage";
pub const RESET_SERVER_RICH_PRESENCE_TYPE: &str =
    "lunarclient.apollo.richpresence.v1.ResetServerRichPresenceMessage";

/// `lunarclient.apollo.richpresence.v1.OverrideServerRichPresenceMessage`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct OverrideServerRichPresence {
    pub game_name: String,
    pub game_variant_name: String,
    pub game_state: String,
    pub player_state: String,
    pub map_name: String,
    pub sub_server: String,
    pub team_current_size: i32,
    pub team_max_size: i32,
}

pub fn decode_override_server_rich_presence(
    bytes: &[u8],
) -> Result<OverrideServerRichPresence, ApolloError> {
    guard_len(bytes)?;
    let mut out = OverrideServerRichPresence::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                expect_wire(field, wire, 2)?;
                out.game_name = r.string()?;
            }
            2 => {
                expect_wire(field, wire, 2)?;
                out.game_variant_name = r.string()?;
            }
            3 => {
                expect_wire(field, wire, 2)?;
                out.game_state = r.string()?;
            }
            4 => {
                expect_wire(field, wire, 2)?;
                out.player_state = r.string()?;
            }
            5 => {
                expect_wire(field, wire, 2)?;
                out.map_name = r.string()?;
            }
            6 => {
                expect_wire(field, wire, 2)?;
                out.sub_server = r.string()?;
            }
            7 => {
                expect_wire(field, wire, 0)?;
                out.team_current_size = r.int32()?;
            }
            8 => {
                expect_wire(field, wire, 0)?;
                out.team_max_size = r.int32()?;
            }
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_override_server_rich_presence(msg: &OverrideServerRichPresence) -> Vec<u8> {
    let mut out = Vec::new();
    put_string(&mut out, 1, &msg.game_name);
    put_string(&mut out, 2, &msg.game_variant_name);
    put_string(&mut out, 3, &msg.game_state);
    put_string(&mut out, 4, &msg.player_state);
    put_string(&mut out, 5, &msg.map_name);
    put_string(&mut out, 6, &msg.sub_server);
    if msg.team_current_size != 0 {
        put_int32(&mut out, 7, msg.team_current_size);
    }
    if msg.team_max_size != 0 {
        put_int32(&mut out, 8, msg.team_max_size);
    }
    out
}

/// Decoded `lunarclient.apollo.richpresence.v1` message.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RichPresenceMessage {
    Override(OverrideServerRichPresence),
    Reset,
}

pub fn type_name(msg: &RichPresenceMessage) -> &'static str {
    match msg {
        RichPresenceMessage::Override(_) => OVERRIDE_SERVER_RICH_PRESENCE_TYPE,
        RichPresenceMessage::Reset => RESET_SERVER_RICH_PRESENCE_TYPE,
    }
}

pub fn summary(msg: &RichPresenceMessage) -> String {
    match msg {
        RichPresenceMessage::Override(m) => format!(
            "richpresence override game=\"{}\" variant=\"{}\" state=\"{}\" map=\"{}\" team={}/{}",
            m.game_name,
            m.game_variant_name,
            m.game_state,
            m.map_name,
            m.team_current_size,
            m.team_max_size
        ),
        RichPresenceMessage::Reset => "richpresence reset".to_string(),
    }
}

pub fn decode_body(name: &str, body: &[u8]) -> Result<Option<RichPresenceMessage>, ApolloError> {
    let msg = match name {
        OVERRIDE_SERVER_RICH_PRESENCE_TYPE => RichPresenceMessage::Override(
            decode_override_server_rich_presence(body)?,
        ),
        RESET_SERVER_RICH_PRESENCE_TYPE => {
            guard_len(body)?;
            validate_empty_message(body)?;
            RichPresenceMessage::Reset
        }
        _ => return Ok(None),
    };
    Ok(Some(msg))
}

pub fn encode_body(msg: &RichPresenceMessage) -> (&'static str, Vec<u8>) {
    match msg {
        RichPresenceMessage::Override(m) => (
            OVERRIDE_SERVER_RICH_PRESENCE_TYPE,
            encode_override_server_rich_presence(m),
        ),
        RichPresenceMessage::Reset => (RESET_SERVER_RICH_PRESENCE_TYPE, Vec::new()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> OverrideServerRichPresence {
        OverrideServerRichPresence {
            game_name: "BedWars".to_string(),
            game_variant_name: "Solo".to_string(),
            game_state: "In Game".to_string(),
            player_state: "Playing".to_string(),
            map_name: "Winter".to_string(),
            sub_server: "BW02".to_string(),
            team_current_size: 3,
            team_max_size: 4,
        }
    }

    #[test]
    fn richpresence_round_trips() {
        let msg = sample();
        let bytes = encode_override_server_rich_presence(&msg);
        assert_eq!(decode_override_server_rich_presence(&bytes).unwrap(), msg);
        assert_eq!(
            encode_override_server_rich_presence(
                &decode_override_server_rich_presence(&bytes).unwrap()
            ),
            bytes
        );
        assert_eq!(
            decode_body(OVERRIDE_SERVER_RICH_PRESENCE_TYPE, &bytes).unwrap(),
            Some(RichPresenceMessage::Override(msg))
        );
    }

    #[test]
    fn richpresence_matches_golden_bytes() {
        let msg = OverrideServerRichPresence {
            game_name: "UHC".to_string(),
            team_current_size: 2,
            ..Default::default()
        };
        assert_eq!(
            encode_override_server_rich_presence(&msg),
            vec![0x0a, 0x03, b'U', b'H', b'C', 0x38, 0x02],
            "field 1 game_name, field 7 team_current_size"
        );
    }

    #[test]
    fn richpresence_empty_message_uses_defaults() {
        assert_eq!(
            decode_override_server_rich_presence(&[]).unwrap(),
            OverrideServerRichPresence::default()
        );
        assert!(encode_override_server_rich_presence(&OverrideServerRichPresence::default()).is_empty());
        assert_eq!(
            decode_body(RESET_SERVER_RICH_PRESENCE_TYPE, &[]).unwrap(),
            Some(RichPresenceMessage::Reset)
        );
    }

    #[test]
    fn richpresence_rejects_malformed_input() {
        assert_eq!(
            decode_override_server_rich_presence(&[0x08, 0x01]),
            Err(ApolloError::WrongWireType { field: 1, expected: 2, got: 0 })
        );
        assert_eq!(
            decode_override_server_rich_presence(&[0x38]),
            Err(ApolloError::Truncated)
        );
    }
}
