//! `lunarclient.apollo.waypoint.v1` -- server-controlled waypoints.

use serde::{Deserialize, Serialize};

use super::wire::{guard_len, read_message};
use super::{
    decode_name_message, encode_name_message, expect_wire, put_bool, put_float, put_int32,
    put_message, put_string, validate_empty_message, ApolloError, Reader,
};

pub const DISPLAY_WAYPOINT_TYPE: &str =
    "lunarclient.apollo.waypoint.v1.DisplayWaypointMessage";
pub const SHOW_WAYPOINT_TYPE: &str = "lunarclient.apollo.waypoint.v1.ShowWaypointMessage";
pub const HIDE_WAYPOINT_TYPE: &str = "lunarclient.apollo.waypoint.v1.HideWaypointMessage";
pub const REMOVE_WAYPOINT_TYPE: &str = "lunarclient.apollo.waypoint.v1.RemoveWaypointMessage";
pub const RESET_WAYPOINTS_TYPE: &str = "lunarclient.apollo.waypoint.v1.ResetWaypointsMessage";

pub const DISPLAY_TYPE: &str = DISPLAY_WAYPOINT_TYPE;
pub const SHOW_TYPE: &str = SHOW_WAYPOINT_TYPE;
pub const HIDE_TYPE: &str = HIDE_WAYPOINT_TYPE;
pub const REMOVE_TYPE: &str = REMOVE_WAYPOINT_TYPE;
pub const RESET_TYPE: &str = RESET_WAYPOINTS_TYPE;

fn zigzag_encode(value: i32) -> u32 {
    ((value << 1) ^ (value >> 31)) as u32
}
fn zigzag_decode(value: u64) -> i32 {
    let n = value as u32;
    ((n >> 1) as i32) ^ -((n & 1) as i32)
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct BlockLocation {
    pub world: String,
    pub x: i32,
    pub y: i32,
    pub z: i32,
}

impl BlockLocation {
    pub fn dimension(&self) -> i32 {
        dimension_for_world(&self.world)
    }
}

pub fn dimension_for_world(world: &str) -> i32 {
    let lower = world.trim().to_ascii_lowercase();
    if lower.is_empty() {
        return 0;
    }
    let bare = lower.rsplit(':').next().unwrap_or(lower.as_str());
    if matches!(
        bare,
        "-1" | "dim-1" | "nether" | "the_nether" | "world_nether" | "world_the_nether"
    ) || bare.ends_with("_nether")
    {
        -1
    } else if matches!(
        bare,
        "1" | "dim1" | "end" | "the_end" | "world_end" | "world_the_end"
    ) || bare.ends_with("_the_end")
        || bare.ends_with("_end")
    {
        1
    } else {
        0
    }
}

pub fn decode_block_location(bytes: &[u8]) -> Result<BlockLocation, ApolloError> {
    guard_len(bytes)?;
    let mut out = BlockLocation::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                expect_wire(field, wire, 2)?;
                out.world = r.string()?;
            }
            2 => {
                expect_wire(field, wire, 0)?;
                out.x = zigzag_decode(r.varint()?);
            }
            3 => {
                expect_wire(field, wire, 0)?;
                out.y = zigzag_decode(r.varint()?);
            }
            4 => {
                expect_wire(field, wire, 0)?;
                out.z = zigzag_decode(r.varint()?);
            }
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_block_location(msg: &BlockLocation) -> Vec<u8> {
    let mut out = Vec::new();
    if !msg.world.is_empty() {
        put_string(&mut out, 1, &msg.world);
    }
    if msg.x != 0 {
        super::put_sint32(&mut out, 2, msg.x);
    }
    if msg.y != 0 {
        super::put_sint32(&mut out, 3, msg.y);
    }
    if msg.z != 0 {
        super::put_sint32(&mut out, 4, msg.z);
    }
    out
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct WaypointTextStyle {
    pub show_text: bool,
    pub only_show_text_when_looking_near: bool,
    pub show_icons: bool,
    pub text_icon_scale: f32,
    pub label_scale: f32,
    pub box_padding: f32,
    pub box_borders: bool,
    pub text_shadow: bool,
    pub show_distance: bool,
}

pub fn decode_waypoint_text_style(bytes: &[u8]) -> Result<WaypointTextStyle, ApolloError> {
    guard_len(bytes)?;
    let mut out = WaypointTextStyle::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                expect_wire(field, wire, 0)?;
                out.show_text = r.varint()? != 0;
            }
            2 => {
                expect_wire(field, wire, 0)?;
                out.only_show_text_when_looking_near = r.varint()? != 0;
            }
            3 => {
                expect_wire(field, wire, 0)?;
                out.show_icons = r.varint()? != 0;
            }
            4 => {
                expect_wire(field, wire, 5)?;
                out.text_icon_scale = r.float()?;
            }
            5 => {
                expect_wire(field, wire, 5)?;
                out.label_scale = r.float()?;
            }
            6 => {
                expect_wire(field, wire, 5)?;
                out.box_padding = r.float()?;
            }
            7 => {
                expect_wire(field, wire, 0)?;
                out.box_borders = r.varint()? != 0;
            }
            8 => {
                expect_wire(field, wire, 0)?;
                out.text_shadow = r.varint()? != 0;
            }
            9 => {
                expect_wire(field, wire, 0)?;
                out.show_distance = r.varint()? != 0;
            }
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn decode_waypoint_style(bytes: &[u8]) -> Result<WaypointTextStyle, ApolloError> {
    decode_waypoint_text_style(bytes)
}
pub fn decode_style(bytes: &[u8]) -> Result<WaypointTextStyle, ApolloError> {
    decode_waypoint_text_style(bytes)
}

pub fn encode_waypoint_text_style(msg: &WaypointTextStyle) -> Vec<u8> {
    let mut out = Vec::new();
    put_bool(&mut out, 1, msg.show_text);
    put_bool(&mut out, 2, msg.only_show_text_when_looking_near);
    put_bool(&mut out, 3, msg.show_icons);
    put_float(&mut out, 4, msg.text_icon_scale);
    put_float(&mut out, 5, msg.label_scale);
    put_float(&mut out, 6, msg.box_padding);
    put_bool(&mut out, 7, msg.box_borders);
    put_bool(&mut out, 8, msg.text_shadow);
    put_bool(&mut out, 9, msg.show_distance);
    out
}

pub fn encode_waypoint_style(msg: &WaypointTextStyle) -> Vec<u8> {
    encode_waypoint_text_style(msg)
}
pub fn encode_style(msg: &WaypointTextStyle) -> Vec<u8> {
    encode_waypoint_text_style(msg)
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct DisplayWaypoint {
    pub name: String,
    pub location: BlockLocation,
    pub color: Option<u32>,
    pub prevent_removal: bool,
    pub hidden: bool,
    pub show_beam: bool,
    pub highlight_block: bool,
    pub highlight_block_line_width: f32,
    pub style: Option<WaypointTextStyle>,
}

impl DisplayWaypoint {
    pub fn dimension(&self) -> i32 {
        self.location.dimension()
    }
}

pub fn decode_display_waypoint(bytes: &[u8]) -> Result<DisplayWaypoint, ApolloError> {
    guard_len(bytes)?;
    let mut out = DisplayWaypoint::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                expect_wire(field, wire, 2)?;
                out.name = r.string()?;
            }
            2 => {
                let body = read_message(&mut r, field, wire)?;
                out.location = decode_block_location(body)?;
            }
            3 => {
                let body = read_message(&mut r, field, wire)?;
                out.color = Some(decode_color(body)?);
            }
            4 => {
                expect_wire(field, wire, 0)?;
                out.prevent_removal = r.varint()? != 0;
            }
            5 => {
                expect_wire(field, wire, 0)?;
                out.hidden = r.varint()? != 0;
            }
            6 => {
                expect_wire(field, wire, 0)?;
                out.show_beam = r.varint()? != 0;
            }
            7 => {
                expect_wire(field, wire, 0)?;
                out.highlight_block = r.varint()? != 0;
            }
            8 => {
                expect_wire(field, wire, 5)?;
                out.highlight_block_line_width = r.float()?;
            }
            9 => {
                let body = read_message(&mut r, field, wire)?;
                out.style = Some(decode_waypoint_text_style(body)?);
            }
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

fn decode_color(bytes: &[u8]) -> Result<u32, ApolloError> {
    guard_len(bytes)?;
    let mut argb = 0u32;
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                expect_wire(field, wire, 0)?;
                argb = r.varint()? as i32 as u32;
            }
            _ => r.skip(wire)?,
        }
    }
    Ok(argb)
}

pub fn encode_display_waypoint(msg: &DisplayWaypoint) -> Vec<u8> {
    let mut out = Vec::new();
    put_string(&mut out, 1, &msg.name);
    if msg.location != BlockLocation::default() {
        put_message(&mut out, 2, &encode_block_location(&msg.location));
    }
    if let Some(argb) = msg.color {
        let mut color = Vec::new();
        put_int32(&mut color, 1, argb as i32);
        put_message(&mut out, 3, &color);
    }
    put_bool(&mut out, 4, msg.prevent_removal);
    put_bool(&mut out, 5, msg.hidden);
    put_bool(&mut out, 6, msg.show_beam);
    put_bool(&mut out, 7, msg.highlight_block);
    put_float(&mut out, 8, msg.highlight_block_line_width);
    if let Some(style) = &msg.style {
        put_message(&mut out, 9, &encode_waypoint_text_style(style));
    }
    out
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum WaypointMessage {
    Display(DisplayWaypoint),
    Show(String),
    Hide(String),
    Remove(String),
    Reset,
}

pub fn type_name(msg: &WaypointMessage) -> &'static str {
    match msg {
        WaypointMessage::Display(_) => DISPLAY_WAYPOINT_TYPE,
        WaypointMessage::Show(_) => SHOW_WAYPOINT_TYPE,
        WaypointMessage::Hide(_) => HIDE_WAYPOINT_TYPE,
        WaypointMessage::Remove(_) => REMOVE_WAYPOINT_TYPE,
        WaypointMessage::Reset => RESET_WAYPOINTS_TYPE,
    }
}

pub fn summary(msg: &WaypointMessage) -> String {
    match msg {
        WaypointMessage::Display(wp) => format!(
            "waypoint display name=\"{}\" world={} xyz=({}, {}, {}) color={:?} hidden={} show_beam={} highlight={} prevent_removal={}",
            wp.name,
            wp.location.world,
            wp.location.x,
            wp.location.y,
            wp.location.z,
            wp.color,
            wp.hidden,
            wp.show_beam,
            wp.highlight_block,
            wp.prevent_removal
        ),
        WaypointMessage::Show(name) => format!("waypoint show name=\"{name}\""),
        WaypointMessage::Hide(name) => format!("waypoint hide name=\"{name}\""),
        WaypointMessage::Remove(name) => format!("waypoint remove name=\"{name}\""),
        WaypointMessage::Reset => "waypoint reset".to_string(),
    }
}

pub fn decode_body(name: &str, body: &[u8]) -> Result<Option<WaypointMessage>, ApolloError> {
    let msg = match name {
        DISPLAY_WAYPOINT_TYPE => {
            WaypointMessage::Display(decode_display_waypoint(body)?)
        }
        SHOW_WAYPOINT_TYPE => {
            guard_len(body)?;
            WaypointMessage::Show(decode_name_message(body)?)
        }
        HIDE_WAYPOINT_TYPE => {
            guard_len(body)?;
            WaypointMessage::Hide(decode_name_message(body)?)
        }
        REMOVE_WAYPOINT_TYPE => {
            guard_len(body)?;
            WaypointMessage::Remove(decode_name_message(body)?)
        }
        RESET_WAYPOINTS_TYPE => {
            guard_len(body)?;
            validate_empty_message(body)?;
            WaypointMessage::Reset
        }
        _ => return Ok(None),
    };
    Ok(Some(msg))
}

pub fn encode_body(msg: &WaypointMessage) -> (&'static str, Vec<u8>) {
    match msg {
        WaypointMessage::Display(m) => (DISPLAY_WAYPOINT_TYPE, encode_display_waypoint(m)),
        WaypointMessage::Show(id) => (SHOW_WAYPOINT_TYPE, encode_name_message(id)),
        WaypointMessage::Hide(id) => (HIDE_WAYPOINT_TYPE, encode_name_message(id)),
        WaypointMessage::Remove(id) => (REMOVE_WAYPOINT_TYPE, encode_name_message(id)),
        WaypointMessage::Reset => (RESET_WAYPOINTS_TYPE, Vec::new()),
    }
}

pub fn decode_color_msg(bytes: &[u8]) -> Result<u32, ApolloError> {
    decode_color(bytes)
}
pub fn encode_color_msg(value: u32) -> Vec<u8> {
    let mut out = Vec::new();
    put_int32(&mut out, 1, value as i32);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> DisplayWaypoint {
        DisplayWaypoint {
            name: "Rally".to_string(),
            location: BlockLocation {
                world: "world".to_string(),
                x: 120,
                y: 64,
                z: -340,
            },
            color: Some(0xffff_5500),
            prevent_removal: true,
            hidden: false,
            show_beam: true,
            highlight_block: true,
            highlight_block_line_width: 2.5,
            style: Some(WaypointTextStyle {
                show_text: true,
                only_show_text_when_looking_near: false,
                show_icons: true,
                text_icon_scale: 1.5,
                label_scale: 0.75,
                box_padding: 4.0,
                box_borders: true,
                text_shadow: true,
                show_distance: true,
            }),
        }
    }

    #[test]
    fn display_waypoint_round_trips() {
        let msg = sample();
        let bytes = encode_display_waypoint(&msg);
        assert_eq!(decode_display_waypoint(&bytes).unwrap(), msg);
        assert_eq!(encode_display_waypoint(&decode_display_waypoint(&bytes).unwrap()), bytes);
        assert_eq!(
            decode_body(DISPLAY_WAYPOINT_TYPE, &bytes).unwrap(),
            Some(WaypointMessage::Display(msg))
        );
    }

    #[test]
    fn waypoint_text_style_round_trips() {
        let style = WaypointTextStyle {
            show_text: true,
            text_icon_scale: 2.0,
            ..Default::default()
        };
        let bytes = encode_waypoint_text_style(&style);
        assert_eq!(decode_waypoint_text_style(&bytes).unwrap(), style);
        assert_eq!(decode_waypoint_style(&bytes).unwrap(), style);
        assert_eq!(decode_style(&bytes).unwrap(), style);
    }

    #[test]
    fn block_location_round_trips() {
        let loc = BlockLocation {
            world: "world_nether".to_string(),
            x: -5,
            y: 0,
            z: -1234567,
        };
        let bytes = encode_block_location(&loc);
        assert_eq!(decode_block_location(&bytes).unwrap(), loc);
    }

    #[test]
    fn display_waypoint_matches_golden_bytes() {
        let msg = DisplayWaypoint {
            name: "m".to_string(),
            show_beam: true,
            ..Default::default()
        };
        assert_eq!(
            encode_display_waypoint(&msg),
            vec![0x0a, 0x01, b'm', 0x30, 0x01],
            "field 1 name, field 6 show_beam"
        );
    }

    #[test]
    fn waypoint_empty_message_uses_defaults() {
        assert_eq!(decode_display_waypoint(&[]).unwrap(), DisplayWaypoint::default());
        assert!(encode_display_waypoint(&DisplayWaypoint::default()).is_empty());
        assert_eq!(decode_waypoint_text_style(&[]).unwrap(), WaypointTextStyle::default());
        assert_eq!(decode_block_location(&[]).unwrap(), BlockLocation::default());
        assert_eq!(decode_body(RESET_WAYPOINTS_TYPE, &[]).unwrap(), Some(WaypointMessage::Reset));
    }

    #[test]
    fn waypoint_rejects_malformed_input() {
        assert_eq!(
            decode_display_waypoint(&[0x08, 0x01]),
            Err(ApolloError::WrongWireType { field: 1, expected: 2, got: 0 })
        );
        assert_eq!(decode_display_waypoint(&[0x0a, 0x02]), Err(ApolloError::Truncated));
        assert_eq!(
            decode_waypoint_text_style(&[0x0a, 0x01, 0x01]),
            Err(ApolloError::WrongWireType { field: 1, expected: 0, got: 2 })
        );
        assert_eq!(
            decode_waypoint_text_style(&[0x20, 0x01]),
            Err(ApolloError::WrongWireType { field: 4, expected: 5, got: 0 })
        );
        assert_eq!(decode_body(REMOVE_WAYPOINT_TYPE, &[0x0a, 0x02, 0xff, 0xff]), Err(ApolloError::InvalidUtf8));
        assert_eq!(decode_body(RESET_WAYPOINTS_TYPE, &[0x08]), Err(ApolloError::Truncated));
    }

    #[test]
    fn waypoint_unknown_fields_are_skipped() {
        let mut bytes = encode_display_waypoint(&DisplayWaypoint {
            name: "w".to_string(),
            ..Default::default()
        });
        bytes.push((12 << 3) | 0);
        bytes.push(7);
        bytes.push((13 << 3) | 2);
        bytes.push(6);
        bytes.extend_from_slice(b"future");
        bytes.push((14 << 3) | 5);
        bytes.extend_from_slice(&[1, 2, 3, 4]);
        let decoded = decode_display_waypoint(&bytes).unwrap();
        assert_eq!(decoded.name, "w");
    }

    #[test]
    fn show_hide_remove_reset_round_trip() {
        for (msg, ty) in [
            (WaypointMessage::Show("A".into()), SHOW_WAYPOINT_TYPE),
            (WaypointMessage::Hide("A".into()), HIDE_WAYPOINT_TYPE),
            (WaypointMessage::Remove("A".into()), REMOVE_WAYPOINT_TYPE),
            (WaypointMessage::Reset, RESET_WAYPOINTS_TYPE),
        ] {
            assert_eq!(type_name(&msg), ty);
            let (_, body) = encode_body(&msg);
            let decoded = decode_body(ty, &body).unwrap();
            assert_eq!(decoded, Some(msg.clone()));
        }
    }
}
