//! `lunarclient.apollo.beam.v1` — beacon beams.
//!
//! `DisplayBeaconBeamMessage`: 1 `id` (string), 2 `color` (`common.v1.Color`),
//! 3 `location` (`common.v1.BlockLocation`).
//! `RemoveBeaconBeamMessage`: 1 `id`. `ResetBeaconBeamsMessage`: empty.

use serde::{Deserialize, Serialize};

use super::common::{
    block_location_text, color_text, put_block_location_field, put_color_field, read_block_location,
    read_color,
};
use super::wire::guard_len;
use super::{
    decode_name_message, encode_name_message, expect_wire, put_string, validate_empty_message,
    ApolloError, BlockLocation, Reader,
};

pub const DISPLAY_BEACON_BEAM_TYPE: &str =
    "lunarclient.apollo.beam.v1.DisplayBeaconBeamMessage";
pub const REMOVE_BEACON_BEAM_TYPE: &str = "lunarclient.apollo.beam.v1.RemoveBeaconBeamMessage";
pub const RESET_BEACON_BEAMS_TYPE: &str = "lunarclient.apollo.beam.v1.ResetBeaconBeamsMessage";

/// `lunarclient.apollo.beam.v1.DisplayBeaconBeamMessage`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct DisplayBeaconBeam {
    pub id: String,
    pub color: Option<u32>,
    pub location: Option<BlockLocation>,
}

pub fn decode_display_beacon_beam(bytes: &[u8]) -> Result<DisplayBeaconBeam, ApolloError> {
    guard_len(bytes)?;
    let mut out = DisplayBeaconBeam::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                expect_wire(field, wire, 2)?;
                out.id = r.string()?;
            }
            2 => out.color = Some(read_color(&mut r, field, wire)?),
            3 => out.location = Some(read_block_location(&mut r, field, wire)?),
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_display_beacon_beam(msg: &DisplayBeaconBeam) -> Vec<u8> {
    let mut out = Vec::new();
    put_string(&mut out, 1, &msg.id);
    if let Some(color) = msg.color {
        put_color_field(&mut out, 2, color);
    }
    if let Some(location) = &msg.location {
        put_block_location_field(&mut out, 3, location);
    }
    out
}

/// Decoded `lunarclient.apollo.beam.v1` message.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum BeamMessage {
    Display(DisplayBeaconBeam),
    Remove(String),
    Reset,
}

pub fn type_name(msg: &BeamMessage) -> &'static str {
    match msg {
        BeamMessage::Display(_) => DISPLAY_BEACON_BEAM_TYPE,
        BeamMessage::Remove(_) => REMOVE_BEACON_BEAM_TYPE,
        BeamMessage::Reset => RESET_BEACON_BEAMS_TYPE,
    }
}

pub fn summary(msg: &BeamMessage) -> String {
    match msg {
        BeamMessage::Display(m) => format!(
            "beam display id=\"{}\" location={} color={}",
            m.id,
            block_location_text(m.location.as_ref()),
            color_text(m.color)
        ),
        BeamMessage::Remove(id) => format!("beam remove id=\"{id}\""),
        BeamMessage::Reset => "beam reset".to_string(),
    }
}

pub fn decode_body(name: &str, body: &[u8]) -> Result<Option<BeamMessage>, ApolloError> {
    let msg = match name {
        DISPLAY_BEACON_BEAM_TYPE => BeamMessage::Display(decode_display_beacon_beam(body)?),
        REMOVE_BEACON_BEAM_TYPE => {
            guard_len(body)?;
            BeamMessage::Remove(decode_name_message(body)?)
        }
        RESET_BEACON_BEAMS_TYPE => {
            guard_len(body)?;
            validate_empty_message(body)?;
            BeamMessage::Reset
        }
        _ => return Ok(None),
    };
    Ok(Some(msg))
}

pub fn encode_body(msg: &BeamMessage) -> (&'static str, Vec<u8>) {
    match msg {
        BeamMessage::Display(m) => (DISPLAY_BEACON_BEAM_TYPE, encode_display_beacon_beam(m)),
        BeamMessage::Remove(id) => (REMOVE_BEACON_BEAM_TYPE, encode_name_message(id)),
        BeamMessage::Reset => (RESET_BEACON_BEAMS_TYPE, Vec::new()),
    }
}
