//! `lunarclient.apollo.hud.v1` — HUD anchor position shared by buttons, stopwatches and timers.
//!
//! `HudPosition`: 1 `x` (float), 2 `y` (float).

use serde::{Deserialize, Serialize};

use super::wire::guard_len;
use super::{expect_wire, put_float, ApolloError, Reader};

/// `lunarclient.apollo.hud.v1.HudPosition`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct HudPosition {
    pub x: f32,
    pub y: f32,
}

pub fn decode_hud_position(bytes: &[u8]) -> Result<HudPosition, ApolloError> {
    guard_len(bytes)?;
    let mut out = HudPosition::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                expect_wire(field, wire, 5)?;
                out.x = r.float()?;
            }
            2 => {
                expect_wire(field, wire, 5)?;
                out.y = r.float()?;
            }
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_hud_position(position: &HudPosition) -> Vec<u8> {
    let mut out = Vec::new();
    put_float(&mut out, 1, position.x);
    put_float(&mut out, 2, position.y);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hud_position_round_trips_and_matches_golden_bytes() {
        let position = HudPosition { x: 0.5, y: -1.0 };
        let bytes = encode_hud_position(&position);
        assert_eq!(
            bytes,
            vec![0x0d, 0, 0, 0, 0x3f, 0x15, 0, 0, 0x80, 0xbf],
            "field 1 float 0.5, field 2 float -1.0"
        );
        assert_eq!(decode_hud_position(&bytes).unwrap(), position);
        assert_eq!(encode_hud_position(&decode_hud_position(&bytes).unwrap()), bytes);
    }

    #[test]
    fn hud_position_empty_message_is_the_default() {
        assert_eq!(decode_hud_position(&[]).unwrap(), HudPosition::default());
        assert!(encode_hud_position(&HudPosition::default()).is_empty());
    }

    #[test]
    fn hud_position_rejects_malformed_input() {
        assert_eq!(decode_hud_position(&[0x08, 0x01]), Err(ApolloError::WrongWireType { field: 1, expected: 5, got: 0 }));
        assert_eq!(decode_hud_position(&[0x0d, 0x00]), Err(ApolloError::Truncated));
    }
}
