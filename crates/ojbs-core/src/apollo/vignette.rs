//! `lunarclient.apollo.vignette.v1` — screen vignette overlay.
//!
//! `DisplayVignetteMessage`: 1 `resource_location`, 2 `opacity` (float).
//! `ResetVignetteMessage`: empty.

use serde::{Deserialize, Serialize};

use super::wire::guard_len;
use super::{expect_wire, put_float, put_string, validate_empty_message, ApolloError, Reader};

pub const DISPLAY_VIGNETTE_TYPE: &str = "lunarclient.apollo.vignette.v1.DisplayVignetteMessage";
pub const RESET_VIGNETTE_TYPE: &str = "lunarclient.apollo.vignette.v1.ResetVignetteMessage";

/// `lunarclient.apollo.vignette.v1.DisplayVignetteMessage`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct DisplayVignette {
    pub resource_location: String,
    pub opacity: f32,
}

pub fn decode_display_vignette(bytes: &[u8]) -> Result<DisplayVignette, ApolloError> {
    guard_len(bytes)?;
    let mut out = DisplayVignette::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                expect_wire(field, wire, 2)?;
                out.resource_location = r.string()?;
            }
            2 => {
                expect_wire(field, wire, 5)?;
                out.opacity = r.float()?;
            }
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_display_vignette(msg: &DisplayVignette) -> Vec<u8> {
    let mut out = Vec::new();
    put_string(&mut out, 1, &msg.resource_location);
    put_float(&mut out, 2, msg.opacity);
    out
}

/// Decoded `lunarclient.apollo.vignette.v1` message.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum VignetteMessage {
    Display(DisplayVignette),
    Reset,
}

pub fn type_name(msg: &VignetteMessage) -> &'static str {
    match msg {
        VignetteMessage::Display(_) => DISPLAY_VIGNETTE_TYPE,
        VignetteMessage::Reset => RESET_VIGNETTE_TYPE,
    }
}

pub fn summary(msg: &VignetteMessage) -> String {
    match msg {
        VignetteMessage::Display(m) => format!(
            "vignette display texture=\"{}\" opacity={}",
            m.resource_location, m.opacity
        ),
        VignetteMessage::Reset => "vignette reset".to_string(),
    }
}

pub fn decode_body(name: &str, body: &[u8]) -> Result<Option<VignetteMessage>, ApolloError> {
    let msg = match name {
        DISPLAY_VIGNETTE_TYPE => VignetteMessage::Display(decode_display_vignette(body)?),
        RESET_VIGNETTE_TYPE => {
            guard_len(body)?;
            validate_empty_message(body)?;
            VignetteMessage::Reset
        }
        _ => return Ok(None),
    };
    Ok(Some(msg))
}

pub fn encode_body(msg: &VignetteMessage) -> (&'static str, Vec<u8>) {
    match msg {
        VignetteMessage::Display(m) => (DISPLAY_VIGNETTE_TYPE, encode_display_vignette(m)),
        VignetteMessage::Reset => (RESET_VIGNETTE_TYPE, Vec::new()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vignette_round_trips() {
        let msg = DisplayVignette {
            resource_location: "lunar:textures/vignette.png".to_string(),
            opacity: 0.75,
        };
        let bytes = encode_display_vignette(&msg);
        assert_eq!(decode_display_vignette(&bytes).unwrap(), msg);
        assert_eq!(encode_display_vignette(&decode_display_vignette(&bytes).unwrap()), bytes);
        assert_eq!(
            decode_body(DISPLAY_VIGNETTE_TYPE, &bytes).unwrap(),
            Some(VignetteMessage::Display(msg))
        );
    }

    #[test]
    fn vignette_matches_golden_bytes() {
        let msg = DisplayVignette {
            resource_location: String::new(),
            opacity: 1.0,
        };
        assert_eq!(
            encode_display_vignette(&msg),
            vec![0x15, 0, 0, 0x80, 0x3f],
            "field 2 float 1.0; empty resource_location omitted"
        );
    }

    #[test]
    fn vignette_empty_message_uses_defaults() {
        assert_eq!(decode_display_vignette(&[]).unwrap(), DisplayVignette::default());
        assert!(encode_display_vignette(&DisplayVignette::default()).is_empty());
        assert_eq!(decode_body(RESET_VIGNETTE_TYPE, &[]).unwrap(), Some(VignetteMessage::Reset));
    }

    #[test]
    fn vignette_rejects_malformed_input() {
        assert_eq!(
            decode_display_vignette(&[0x08, 0x01]),
            Err(ApolloError::WrongWireType { field: 1, expected: 2, got: 0 })
        );
        assert_eq!(decode_display_vignette(&[0x15, 0x00]), Err(ApolloError::Truncated));
    }
}
