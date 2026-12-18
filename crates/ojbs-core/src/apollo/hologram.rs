//! `lunarclient.apollo.hologram.v1` — server-controlled holograms.
//!
//! `DisplayHologramMessage`: 1 `id` (string), 2 `location` (`common.v1.Location`),
//! 3 `repeated lines` (`common.v1.Component`, deprecated), 4 `show_through_walls`,
//! 5 `show_shadow`, 6 `show_background`, 7 `repeated adventure_json_lines` (string).
//! `RemoveHologramMessage`: 1 `id`. `ResetHologramsMessage`: empty.

use serde::{Deserialize, Serialize};

use super::common::{decode_component, decode_location, encode_component, encode_location, Component, Location};
use super::wire::{check_capacity, guard_len, read_message, read_repeated_string};
use super::{
    decode_name_message, encode_name_message, expect_wire, put_bool, put_message, put_string,
    validate_empty_message, ApolloError, Reader,
};

pub const DISPLAY_HOLOGRAM_TYPE: &str = "lunarclient.apollo.hologram.v1.DisplayHologramMessage";
pub const REMOVE_HOLOGRAM_TYPE: &str = "lunarclient.apollo.hologram.v1.RemoveHologramMessage";
pub const RESET_HOLOGRAMS_TYPE: &str = "lunarclient.apollo.hologram.v1.ResetHologramsMessage";

/// `lunarclient.apollo.hologram.v1.DisplayHologramMessage`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct DisplayHologram {
    pub id: String,
    pub location: Option<Location>,
    pub lines: Vec<Component>,
    pub show_through_walls: bool,
    pub show_shadow: bool,
    pub show_background: bool,
    pub adventure_json_lines: Vec<String>,
}

pub fn decode_display_hologram(bytes: &[u8]) -> Result<DisplayHologram, ApolloError> {
    guard_len(bytes)?;
    let mut out = DisplayHologram::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                expect_wire(field, wire, 2)?;
                out.id = r.string()?;
            }
            2 => {
                let body = read_message(&mut r, field, wire)?;
                out.location = Some(decode_location(body)?);
            }
            3 => {
                expect_wire(field, wire, 2)?;
                let body = r.bytes()?;
                check_capacity(out.lines.len(), 1)?;
                out.lines.push(decode_component(body)?);
            }
            4 => {
                expect_wire(field, wire, 0)?;
                out.show_through_walls = r.varint()? != 0;
            }
            5 => {
                expect_wire(field, wire, 0)?;
                out.show_shadow = r.varint()? != 0;
            }
            6 => {
                expect_wire(field, wire, 0)?;
                out.show_background = r.varint()? != 0;
            }
            7 => read_repeated_string(&mut r, field, wire, &mut out.adventure_json_lines)?,
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_display_hologram(msg: &DisplayHologram) -> Vec<u8> {
    let mut out = Vec::new();
    put_string(&mut out, 1, &msg.id);
    if let Some(location) = &msg.location {
        put_message(&mut out, 2, &encode_location(location));
    }
    for line in &msg.lines {
        put_message(&mut out, 3, &encode_component(line));
    }
    put_bool(&mut out, 4, msg.show_through_walls);
    put_bool(&mut out, 5, msg.show_shadow);
    put_bool(&mut out, 6, msg.show_background);
    for line in &msg.adventure_json_lines {
        super::put_bytes_field(&mut out, 7, line.as_bytes());
    }
    out
}

/// Decoded `lunarclient.apollo.hologram.v1` message.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum HologramMessage {
    Display(DisplayHologram),
    Remove(String),
    Reset,
}

pub fn type_name(msg: &HologramMessage) -> &'static str {
    match msg {
        HologramMessage::Display(_) => DISPLAY_HOLOGRAM_TYPE,
        HologramMessage::Remove(_) => REMOVE_HOLOGRAM_TYPE,
        HologramMessage::Reset => RESET_HOLOGRAMS_TYPE,
    }
}

pub fn summary(msg: &HologramMessage) -> String {
    match msg {
        HologramMessage::Display(m) => format!(
            "hologram display id=\"{}\" world=\"{}\" lines={} adventure_lines={} through_walls={} shadow={} background={}",
            m.id,
            m.location.as_ref().map(|l| l.world.as_str()).unwrap_or("none"),
            m.lines.len(),
            m.adventure_json_lines.len(),
            m.show_through_walls,
            m.show_shadow,
            m.show_background
        ),
        HologramMessage::Remove(id) => format!("hologram remove id=\"{id}\""),
        HologramMessage::Reset => "hologram reset".to_string(),
    }
}

pub fn decode_body(name: &str, body: &[u8]) -> Result<Option<HologramMessage>, ApolloError> {
    let msg = match name {
        DISPLAY_HOLOGRAM_TYPE => HologramMessage::Display(decode_display_hologram(body)?),
        REMOVE_HOLOGRAM_TYPE => {
            guard_len(body)?;
            HologramMessage::Remove(decode_name_message(body)?)
        }
        RESET_HOLOGRAMS_TYPE => {
            guard_len(body)?;
            validate_empty_message(body)?;
            HologramMessage::Reset
        }
        _ => return Ok(None),
    };
    Ok(Some(msg))
}

pub fn encode_body(msg: &HologramMessage) -> (&'static str, Vec<u8>) {
    match msg {
        HologramMessage::Display(m) => (DISPLAY_HOLOGRAM_TYPE, encode_display_hologram(m)),
        HologramMessage::Remove(id) => (REMOVE_HOLOGRAM_TYPE, encode_name_message(id)),
        HologramMessage::Reset => (RESET_HOLOGRAMS_TYPE, Vec::new()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> DisplayHologram {
        DisplayHologram {
            id: "spawn-holo".to_string(),
            location: Some(Location {
                world: "world".to_string(),
                x: 1.5,
                y: 64.0,
                z: -2.0,
            }),
            lines: vec![Component {
                content: "legacy".to_string(),
                ..Default::default()
            }],
            show_through_walls: true,
            show_shadow: true,
            show_background: false,
            adventure_json_lines: vec![
                "{\"text\":\"one\"}".to_string(),
                "{\"text\":\"two\"}".to_string(),
            ],
        }
    }

    #[test]
    fn display_hologram_round_trips() {
        let msg = sample();
        let bytes = encode_display_hologram(&msg);
        assert_eq!(decode_display_hologram(&bytes).unwrap(), msg);
        assert_eq!(encode_display_hologram(&decode_display_hologram(&bytes).unwrap()), bytes);
        assert_eq!(
            decode_body(DISPLAY_HOLOGRAM_TYPE, &bytes).unwrap(),
            Some(HologramMessage::Display(msg))
        );
    }

    #[test]
    fn display_hologram_matches_golden_bytes() {
        let msg = DisplayHologram {
            id: "h1".to_string(),
            show_through_walls: true,
            ..Default::default()
        };
        assert_eq!(
            encode_display_hologram(&msg),
            vec![0x0a, 0x02, b'h', b'1', 0x20, 0x01],
            "field 1 id, field 4 show_through_walls"
        );
    }

    #[test]
    fn hologram_empty_message_uses_defaults() {
        assert_eq!(decode_display_hologram(&[]).unwrap(), DisplayHologram::default());
        assert!(encode_display_hologram(&DisplayHologram::default()).is_empty());
        assert_eq!(decode_body(RESET_HOLOGRAMS_TYPE, &[]).unwrap(), Some(HologramMessage::Reset));
    }

    #[test]
    fn hologram_rejects_malformed_input() {
        assert_eq!(
            decode_display_hologram(&[0x08, 0x01]),
            Err(ApolloError::WrongWireType { field: 1, expected: 2, got: 0 })
        );
        assert_eq!(decode_display_hologram(&[0x0a, 0x05, b'x']), Err(ApolloError::Truncated));
        // A repeated string whose length prefix runs past the end fails closed.
        assert_eq!(
            decode_display_hologram(&[0x3a, 0x02, b'x']),
            Err(ApolloError::Truncated)
        );
        assert_eq!(
            decode_body(REMOVE_HOLOGRAM_TYPE, &[0x0a, 0x02, 0xff, 0xff]),
            Err(ApolloError::InvalidUtf8)
        );
        assert_eq!(decode_body(RESET_HOLOGRAMS_TYPE, &[0x08]), Err(ApolloError::Truncated));
    }
}
