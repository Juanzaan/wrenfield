//! `lunarclient.apollo.glow.v1` — per-player glow colour overrides.
//!
//! `OverrideGlowEffectMessage`: 1 `player_uuid` (`common.v1.Uuid`),
//! 2 `color` (`common.v1.Color`). `ResetGlowEffectMessage`: 1 `player_uuid`.
//! `ResetGlowEffectsMessage`: empty.

use serde::{Deserialize, Serialize};

use super::common::{decode_uuid, encode_uuid, put_color_field, read_color, Uuid};
use super::wire::guard_len;
use super::{put_message, validate_empty_message, ApolloError, Reader};

pub const OVERRIDE_GLOW_EFFECT_TYPE: &str =
    "lunarclient.apollo.glow.v1.OverrideGlowEffectMessage";
pub const RESET_GLOW_EFFECT_TYPE: &str = "lunarclient.apollo.glow.v1.ResetGlowEffectMessage";
pub const RESET_GLOW_EFFECTS_TYPE: &str = "lunarclient.apollo.glow.v1.ResetGlowEffectsMessage";

/// `lunarclient.apollo.glow.v1.OverrideGlowEffectMessage`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct OverrideGlowEffect {
    pub player_uuid: Option<Uuid>,
    pub color: Option<u32>,
}

pub fn decode_override_glow_effect(bytes: &[u8]) -> Result<OverrideGlowEffect, ApolloError> {
    guard_len(bytes)?;
    let mut out = OverrideGlowEffect::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                let body = super::wire::read_message(&mut r, field, wire)?;
                out.player_uuid = Some(decode_uuid(body)?);
            }
            2 => out.color = Some(read_color(&mut r, field, wire)?),
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_override_glow_effect(msg: &OverrideGlowEffect) -> Vec<u8> {
    let mut out = Vec::new();
    if let Some(uuid) = &msg.player_uuid {
        put_message(&mut out, 1, &encode_uuid(uuid));
    }
    if let Some(color) = msg.color {
        put_color_field(&mut out, 2, color);
    }
    out
}

/// `lunarclient.apollo.glow.v1.ResetGlowEffectMessage`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ResetGlowEffect {
    pub player_uuid: Option<Uuid>,
}

pub fn decode_reset_glow_effect(bytes: &[u8]) -> Result<ResetGlowEffect, ApolloError> {
    guard_len(bytes)?;
    let mut out = ResetGlowEffect::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                let body = super::wire::read_message(&mut r, field, wire)?;
                out.player_uuid = Some(decode_uuid(body)?);
            }
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_reset_glow_effect(msg: &ResetGlowEffect) -> Vec<u8> {
    let mut out = Vec::new();
    if let Some(uuid) = &msg.player_uuid {
        put_message(&mut out, 1, &encode_uuid(uuid));
    }
    out
}

/// Decoded `lunarclient.apollo.glow.v1` message.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum GlowMessage {
    Override(OverrideGlowEffect),
    Reset(ResetGlowEffect),
    ResetAll,
}

pub fn type_name(msg: &GlowMessage) -> &'static str {
    match msg {
        GlowMessage::Override(_) => OVERRIDE_GLOW_EFFECT_TYPE,
        GlowMessage::Reset(_) => RESET_GLOW_EFFECT_TYPE,
        GlowMessage::ResetAll => RESET_GLOW_EFFECTS_TYPE,
    }
}

pub fn summary(msg: &GlowMessage) -> String {
    match msg {
        GlowMessage::Override(m) => format!(
            "glow override uuid={} color={}",
            m.player_uuid.map(|u| u.to_u128()).unwrap_or(0),
            m.color.map(|c| format!("{c:#010x}")).unwrap_or_else(|| "none".to_string())
        ),
        GlowMessage::Reset(m) => format!(
            "glow reset uuid={}",
            m.player_uuid.map(|u| u.to_u128()).unwrap_or(0)
        ),
        GlowMessage::ResetAll => "glow reset all".to_string(),
    }
}

pub fn decode_body(name: &str, body: &[u8]) -> Result<Option<GlowMessage>, ApolloError> {
    let msg = match name {
        OVERRIDE_GLOW_EFFECT_TYPE => GlowMessage::Override(decode_override_glow_effect(body)?),
        RESET_GLOW_EFFECT_TYPE => GlowMessage::Reset(decode_reset_glow_effect(body)?),
        RESET_GLOW_EFFECTS_TYPE => {
            guard_len(body)?;
            validate_empty_message(body)?;
            GlowMessage::ResetAll
        }
        _ => return Ok(None),
    };
    Ok(Some(msg))
}

pub fn encode_body(msg: &GlowMessage) -> (&'static str, Vec<u8>) {
    match msg {
        GlowMessage::Override(m) => (OVERRIDE_GLOW_EFFECT_TYPE, encode_override_glow_effect(m)),
        GlowMessage::Reset(m) => (RESET_GLOW_EFFECT_TYPE, encode_reset_glow_effect(m)),
        GlowMessage::ResetAll => (RESET_GLOW_EFFECTS_TYPE, Vec::new()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> OverrideGlowEffect {
        OverrideGlowEffect {
            player_uuid: Some(Uuid {
                high64: 0x0102_0304_0506_0708,
                low64: 0x090a_0b0c_0d0e_0f10,
            }),
            color: Some(0xffff_00ff),
        }
    }

    #[test]
    fn override_glow_effect_round_trips() {
        let msg = sample();
        let bytes = encode_override_glow_effect(&msg);
        assert_eq!(decode_override_glow_effect(&bytes).unwrap(), msg);
        assert_eq!(
            encode_override_glow_effect(&decode_override_glow_effect(&bytes).unwrap()),
            bytes
        );
        assert_eq!(
            decode_body(OVERRIDE_GLOW_EFFECT_TYPE, &bytes).unwrap(),
            Some(GlowMessage::Override(msg))
        );
    }

    #[test]
    fn glow_matches_golden_bytes() {
        let msg = OverrideGlowEffect {
            player_uuid: Some(Uuid { high64: 1, low64: 0 }),
            color: None,
        };
        assert_eq!(
            encode_override_glow_effect(&msg),
            vec![0x0a, 0x09, 0x09, 0x01, 0, 0, 0, 0, 0, 0, 0],
            "field 1 Uuid with fixed64 high64=1; zero low64 omitted"
        );
    }

    #[test]
    fn glow_empty_message_uses_defaults() {
        assert_eq!(decode_override_glow_effect(&[]).unwrap(), OverrideGlowEffect::default());
        assert!(encode_override_glow_effect(&OverrideGlowEffect::default()).is_empty());
        assert_eq!(decode_body(RESET_GLOW_EFFECTS_TYPE, &[]).unwrap(), Some(GlowMessage::ResetAll));
    }

    #[test]
    fn glow_rejects_malformed_input() {
        assert_eq!(
            decode_override_glow_effect(&[0x08, 0x01]),
            Err(ApolloError::WrongWireType { field: 1, expected: 2, got: 0 })
        );
        assert_eq!(decode_override_glow_effect(&[0x0a, 0x01, 0x09]), Err(ApolloError::Truncated));
        assert_eq!(decode_body(RESET_GLOW_EFFECTS_TYPE, &[0x08]), Err(ApolloError::Truncated));
    }
}
