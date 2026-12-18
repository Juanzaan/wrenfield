//! `lunarclient.apollo.border.v1` — world borders.
//!
//! `DisplayBorderMessage`: 1 `id`, 2 `world`, 3 `cancel_entry`, 4 `cancel_exit`,
//! 5 `can_shrink_or_expand`, 6 `color` (`Color`), 7 `bounds` (`Cuboid2D`),
//! 8 `duration_ticks` (int32).
//! `RemoveBorderMessage`: 1 `id`. `ResetBordersMessage`: empty.

use serde::{Deserialize, Serialize};

use super::common::{
    color_text, decode_cuboid2d, encode_cuboid2d, put_color_field, read_color, Cuboid2D,
};
use super::wire::{guard_len, read_message};
use super::{
    decode_name_message, encode_name_message, expect_wire, put_bool, put_int32, put_message,
    put_string, validate_empty_message, ApolloError, Reader,
};

pub const DISPLAY_BORDER_TYPE: &str = "lunarclient.apollo.border.v1.DisplayBorderMessage";
pub const REMOVE_BORDER_TYPE: &str = "lunarclient.apollo.border.v1.RemoveBorderMessage";
pub const RESET_BORDERS_TYPE: &str = "lunarclient.apollo.border.v1.ResetBordersMessage";

/// `lunarclient.apollo.border.v1.DisplayBorderMessage`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct DisplayBorder {
    pub id: String,
    pub world: String,
    pub cancel_entry: bool,
    pub cancel_exit: bool,
    pub can_shrink_or_expand: bool,
    pub color: Option<u32>,
    pub bounds: Option<Cuboid2D>,
    pub duration_ticks: i32,
}

pub fn decode_display_border(bytes: &[u8]) -> Result<DisplayBorder, ApolloError> {
    guard_len(bytes)?;
    let mut out = DisplayBorder::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                expect_wire(field, wire, 2)?;
                out.id = r.string()?;
            }
            2 => {
                expect_wire(field, wire, 2)?;
                out.world = r.string()?;
            }
            3 => {
                expect_wire(field, wire, 0)?;
                out.cancel_entry = r.varint()? != 0;
            }
            4 => {
                expect_wire(field, wire, 0)?;
                out.cancel_exit = r.varint()? != 0;
            }
            5 => {
                expect_wire(field, wire, 0)?;
                out.can_shrink_or_expand = r.varint()? != 0;
            }
            6 => out.color = Some(read_color(&mut r, field, wire)?),
            7 => {
                let body = read_message(&mut r, field, wire)?;
                out.bounds = Some(decode_cuboid2d(body)?);
            }
            8 => {
                expect_wire(field, wire, 0)?;
                out.duration_ticks = r.int32()?;
            }
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_display_border(msg: &DisplayBorder) -> Vec<u8> {
    let mut out = Vec::new();
    put_string(&mut out, 1, &msg.id);
    put_string(&mut out, 2, &msg.world);
    put_bool(&mut out, 3, msg.cancel_entry);
    put_bool(&mut out, 4, msg.cancel_exit);
    put_bool(&mut out, 5, msg.can_shrink_or_expand);
    if let Some(color) = msg.color {
        put_color_field(&mut out, 6, color);
    }
    if let Some(bounds) = &msg.bounds {
        put_message(&mut out, 7, &encode_cuboid2d(bounds));
    }
    if msg.duration_ticks != 0 {
        put_int32(&mut out, 8, msg.duration_ticks);
    }
    out
}

/// Decoded `lunarclient.apollo.border.v1` message.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum BorderMessage {
    Display(DisplayBorder),
    Remove(String),
    Reset,
}

pub fn type_name(msg: &BorderMessage) -> &'static str {
    match msg {
        BorderMessage::Display(_) => DISPLAY_BORDER_TYPE,
        BorderMessage::Remove(_) => REMOVE_BORDER_TYPE,
        BorderMessage::Reset => RESET_BORDERS_TYPE,
    }
}

pub fn summary(msg: &BorderMessage) -> String {
    match msg {
        BorderMessage::Display(m) => {
            let bounds = match &m.bounds {
                Some(b) => format!(
                    "({}, {})..({}, {})",
                    b.min_x, b.min_z, b.max_x, b.max_z
                ),
                None => "none".to_string(),
            };
            format!(
                "border display id=\"{}\" world={} bounds={} color={} cancel_entry={} cancel_exit={} duration_ticks={}",
                m.id,
                m.world,
                bounds,
                color_text(m.color),
                m.cancel_entry,
                m.cancel_exit,
                m.duration_ticks
            )
        }
        BorderMessage::Remove(id) => format!("border remove id=\"{id}\""),
        BorderMessage::Reset => "border reset".to_string(),
    }
}

pub fn decode_body(name: &str, body: &[u8]) -> Result<Option<BorderMessage>, ApolloError> {
    let msg = match name {
        DISPLAY_BORDER_TYPE => BorderMessage::Display(decode_display_border(body)?),
        REMOVE_BORDER_TYPE => {
            guard_len(body)?;
            BorderMessage::Remove(decode_name_message(body)?)
        }
        RESET_BORDERS_TYPE => {
            guard_len(body)?;
            validate_empty_message(body)?;
            BorderMessage::Reset
        }
        _ => return Ok(None),
    };
    Ok(Some(msg))
}

pub fn encode_body(msg: &BorderMessage) -> (&'static str, Vec<u8>) {
    match msg {
        BorderMessage::Display(m) => (DISPLAY_BORDER_TYPE, encode_display_border(m)),
        BorderMessage::Remove(id) => (REMOVE_BORDER_TYPE, encode_name_message(id)),
        BorderMessage::Reset => (RESET_BORDERS_TYPE, Vec::new()),
    }
}
