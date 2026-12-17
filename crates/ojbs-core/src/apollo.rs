//! Apollo plugin-channel codec (`lunar:apollo`) for the waypoint messages, plus the live
//! server-waypoint state machine.
//!
//! Wire format (verified against `com.lunarclient.apollo.network.ApolloNetworkManager` and
//! the protobuf descriptors embedded in `lunar.jar`):
//!
//! - A plugin payload is a serialized `google.protobuf.Any`: field 1 `type_url` (string),
//!   field 2 `value` (bytes holding the encoded Apollo message). `Any.pack()` produces
//!   `type.googleapis.com/lunarclient.apollo.waypoint.v1.<MessageName>`.
//! - `lunarclient.apollo.waypoint.v1` messages:
//!   - `DisplayWaypointMessage`: 1 name, 2 location (`BlockLocation`), 3 color (`Color`),
//!     4 prevent_removal, 5 hidden, 6 show_beam, 7 highlight_block,
//!     8 highlight_block_line_width (float), 9 style (`WaypointTextStyle`)
//!   - `ShowWaypointMessage` / `HideWaypointMessage` / `RemoveWaypointMessage`: 1 name
//!   - `ResetWaypointsMessage`: empty
//!   - `BlockLocation`: 1 world, 2 x, 3 y, 4 z (`sint32`, zigzag)
//!   - `Color`: 1 color (`int32`, ARGB bits)
//!   - `WaypointTextStyle`: 1 show_text, 2 only_show_text_when_looking_near, 3 show_icons,
//!     4 text_icon_scale, 5 label_scale, 6 box_padding, 7 box_borders, 8 text_shadow,
//!     9 show_distance
//!
//! Only the protobuf wire subset these messages use is implemented: varint, 32-bit float,
//! length-delimited bytes/string/message, zigzag `sint32`. Unknown fields are skipped so a
//! newer schema revision stays decodable; unknown message types come back as
//! [`ApolloMessage::Unsupported`] instead of an error.

use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

/// The plugin channel carrying Apollo traffic (`ApolloManager` registers this literal).
pub const CHANNEL: &str = "lunar:apollo";
pub const TYPE_URL_PREFIX: &str = "type.googleapis.com/";
pub const DISPLAY_TYPE: &str = "lunarclient.apollo.waypoint.v1.DisplayWaypointMessage";
pub const SHOW_TYPE: &str = "lunarclient.apollo.waypoint.v1.ShowWaypointMessage";
pub const HIDE_TYPE: &str = "lunarclient.apollo.waypoint.v1.HideWaypointMessage";
pub const REMOVE_TYPE: &str = "lunarclient.apollo.waypoint.v1.RemoveWaypointMessage";
pub const RESET_TYPE: &str = "lunarclient.apollo.waypoint.v1.ResetWaypointsMessage";
/// Upper bound on a single plugin payload we are willing to decode.
pub const MAX_MESSAGE_BYTES: usize = 1 << 20;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ApolloError {
    Truncated,
    VarintOverflow,
    InvalidWireType(u8),
    InvalidUtf8,
    InvalidFieldNumber,
    WrongWireType { field: u32, expected: u8, got: u8 },
    MissingTypeUrl,
    TooLarge(usize),
}

impl fmt::Display for ApolloError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Truncated => write!(f, "truncated protobuf payload"),
            Self::VarintOverflow => write!(f, "varint overflow"),
            Self::InvalidWireType(w) => write!(f, "invalid wire type {w}"),
            Self::InvalidUtf8 => write!(f, "string field is not valid UTF-8"),
            Self::InvalidFieldNumber => write!(f, "field number 0"),
            Self::WrongWireType { field, expected, got } => {
                write!(f, "field {field} has wire type {got}, expected {expected}")
            }
            Self::MissingTypeUrl => write!(f, "google.protobuf.Any has no type_url"),
            Self::TooLarge(n) => write!(f, "payload too large ({n} bytes)"),
        }
    }
}

impl std::error::Error for ApolloError {}

struct Reader<'a> {
    buf: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    fn new(buf: &'a [u8]) -> Self {
        Self { buf, pos: 0 }
    }

    fn varint(&mut self) -> Result<u64, ApolloError> {
        let mut result = 0u64;
        let mut shift = 0u32;
        loop {
            let Some(&byte) = self.buf.get(self.pos) else {
                return Err(ApolloError::Truncated);
            };
            self.pos += 1;
            if shift == 63 && byte > 1 {
                return Err(ApolloError::VarintOverflow);
            }
            result |= ((byte & 0x7f) as u64) << shift;
            if byte & 0x80 == 0 {
                return Ok(result);
            }
            shift += 7;
            if shift >= 70 {
                return Err(ApolloError::VarintOverflow);
            }
        }
    }

    fn tag(&mut self) -> Result<Option<(u32, u8)>, ApolloError> {
        if self.pos >= self.buf.len() {
            return Ok(None);
        }
        let key = self.varint()?;
        let field = (key >> 3) as u32;
        let wire = (key & 0x07) as u8;
        if field == 0 {
            return Err(ApolloError::InvalidFieldNumber);
        }
        Ok(Some((field, wire)))
    }

    fn bytes(&mut self) -> Result<&'a [u8], ApolloError> {
        let len = self.varint()? as usize;
        let end = self.pos.checked_add(len).ok_or(ApolloError::Truncated)?;
        if end > self.buf.len() {
            return Err(ApolloError::Truncated);
        }
        let slice = &self.buf[self.pos..end];
        self.pos = end;
        Ok(slice)
    }

    fn string(&mut self) -> Result<String, ApolloError> {
        let bytes = self.bytes()?;
        std::str::from_utf8(bytes)
            .map(str::to_owned)
            .map_err(|_| ApolloError::InvalidUtf8)
    }

    fn float(&mut self) -> Result<f32, ApolloError> {
        if self.pos + 4 > self.buf.len() {
            return Err(ApolloError::Truncated);
        }
        let mut raw = [0u8; 4];
        raw.copy_from_slice(&self.buf[self.pos..self.pos + 4]);
        self.pos += 4;
        Ok(f32::from_le_bytes(raw))
    }

    fn skip(&mut self, wire: u8) -> Result<(), ApolloError> {
        match wire {
            0 => {
                self.varint()?;
                Ok(())
            }
            1 => self.skip_bytes(8),
            2 => {
                self.bytes()?;
                Ok(())
            }
            5 => self.skip_bytes(4),
            other => Err(ApolloError::InvalidWireType(other)),
        }
    }

    fn skip_bytes(&mut self, n: usize) -> Result<(), ApolloError> {
        let end = self.pos.checked_add(n).ok_or(ApolloError::Truncated)?;
        if end > self.buf.len() {
            return Err(ApolloError::Truncated);
        }
        self.pos = end;
        Ok(())
    }
}

fn expect_wire(field: u32, wire: u8, expected: u8) -> Result<(), ApolloError> {
    if wire == expected {
        Ok(())
    } else {
        Err(ApolloError::WrongWireType { field, expected, got: wire })
    }
}

fn zigzag_decode(value: u64) -> i32 {
    let n = value as u32;
    ((n >> 1) as i32) ^ -((n & 1) as i32)
}

fn zigzag_encode(value: i32) -> u32 {
    ((value << 1) ^ (value >> 31)) as u32
}

/// `lunarclient.apollo.common.v1.BlockLocation`. `world` is Apollo's world name; integers
/// are protobuf `sint32` (zigzag on the wire).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct BlockLocation {
    pub world: String,
    pub x: i32,
    pub y: i32,
    pub z: i32,
}

impl BlockLocation {
    /// 1.8.9 dimension id inferred from Apollo's world string.
    pub fn dimension(&self) -> i32 {
        dimension_for_world(&self.world)
    }
}

/// Map an Apollo `BlockLocation.world` value onto a 1.8.9 dimension id.
///
/// Apollo servers send world names (overworld `"world"`, `"world_nether"`, `"world_the_end"`,
/// or namespaced variants like `"minecraft:the_nether"`). Anything unrecognised is treated
/// as the overworld.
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

/// `lunarclient.apollo.waypoint.v1.WaypointTextStyle`.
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

/// `lunarclient.apollo.waypoint.v1.DisplayWaypointMessage`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct DisplayWaypoint {
    pub name: String,
    pub location: BlockLocation,
    /// ARGB colour from `Color.color` (`None` when the message carried no colour).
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

/// A decoded Apollo message from the `lunar:apollo` channel.
#[derive(Debug, Clone, PartialEq)]
pub enum ApolloMessage {
    Display(DisplayWaypoint),
    Show(String),
    Hide(String),
    Remove(String),
    Reset,
    /// A valid `Any` carrying a message type this build does not handle.
    Unsupported(String),
}

impl ApolloMessage {
    /// Full protobuf message name (without the `type.googleapis.com/` prefix).
    pub fn type_name(&self) -> &str {
        match self {
            Self::Display(_) => DISPLAY_TYPE,
            Self::Show(_) => SHOW_TYPE,
            Self::Hide(_) => HIDE_TYPE,
            Self::Remove(_) => REMOVE_TYPE,
            Self::Reset => RESET_TYPE,
            Self::Unsupported(name) => name,
        }
    }

    /// Compact single-line description for logs.
    pub fn summary(&self) -> String {
        match self {
            Self::Display(wp) => format!(
                "display name=\"{}\" world={} xyz=({}, {}, {}) color={} hidden={} show_beam={} highlight={} prevent_removal={}",
                wp.name,
                wp.location.world,
                wp.location.x,
                wp.location.y,
                wp.location.z,
                wp.color
                    .map(|c| format!("{c:#010x}"))
                    .unwrap_or_else(|| "none".to_string()),
                wp.hidden,
                wp.show_beam,
                wp.highlight_block,
                wp.prevent_removal
            ),
            Self::Show(name) => format!("show name=\"{name}\""),
            Self::Hide(name) => format!("hide name=\"{name}\""),
            Self::Remove(name) => format!("remove name=\"{name}\""),
            Self::Reset => "reset".to_string(),
            Self::Unsupported(name) => format!("unsupported type={name}"),
        }
    }
}

fn decode_block_location(bytes: &[u8]) -> Result<BlockLocation, ApolloError> {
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

/// `Color.color` is an `int32` holding the ARGB bits; negative values arrive as 10-byte
/// sign-extended varints and the low 32 bits are the colour.
fn decode_color(bytes: &[u8]) -> Result<u32, ApolloError> {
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

fn decode_style(bytes: &[u8]) -> Result<WaypointTextStyle, ApolloError> {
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

fn decode_display(bytes: &[u8]) -> Result<DisplayWaypoint, ApolloError> {
    let mut out = DisplayWaypoint::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                expect_wire(field, wire, 2)?;
                out.name = r.string()?;
            }
            2 => {
                expect_wire(field, wire, 2)?;
                let body = r.bytes()?;
                out.location = decode_block_location(body)?;
            }
            3 => {
                expect_wire(field, wire, 2)?;
                let body = r.bytes()?;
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
                expect_wire(field, wire, 2)?;
                let body = r.bytes()?;
                out.style = Some(decode_style(body)?);
            }
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

/// Decode `ShowWaypointMessage` / `HideWaypointMessage` / `RemoveWaypointMessage` (field 1
/// `name`).
fn decode_name_message(bytes: &[u8]) -> Result<String, ApolloError> {
    let mut name = String::new();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                expect_wire(field, wire, 2)?;
                name = r.string()?;
            }
            _ => r.skip(wire)?,
        }
    }
    Ok(name)
}

fn validate_empty_message(bytes: &[u8]) -> Result<(), ApolloError> {
    let mut r = Reader::new(bytes);
    while let Some((_, wire)) = r.tag()? {
        r.skip(wire)?;
    }
    Ok(())
}

/// Decode the full plugin payload: a `google.protobuf.Any` wrapping one Apollo message.
pub fn decode_any(payload: &[u8]) -> Result<ApolloMessage, ApolloError> {
    if payload.len() > MAX_MESSAGE_BYTES {
        return Err(ApolloError::TooLarge(payload.len()));
    }
    let mut type_url = String::new();
    let mut value: &[u8] = &[];
    let mut r = Reader::new(payload);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                expect_wire(field, wire, 2)?;
                type_url = r.string()?;
            }
            2 => {
                expect_wire(field, wire, 2)?;
                value = r.bytes()?;
            }
            _ => r.skip(wire)?,
        }
    }
    if type_url.is_empty() {
        return Err(ApolloError::MissingTypeUrl);
    }
    let name = type_url
        .strip_prefix(TYPE_URL_PREFIX)
        .unwrap_or(type_url.as_str());
    let message = match name {
        DISPLAY_TYPE => ApolloMessage::Display(decode_display(value)?),
        SHOW_TYPE => ApolloMessage::Show(decode_name_message(value)?),
        HIDE_TYPE => ApolloMessage::Hide(decode_name_message(value)?),
        REMOVE_TYPE => ApolloMessage::Remove(decode_name_message(value)?),
        RESET_TYPE => {
            validate_empty_message(value)?;
            ApolloMessage::Reset
        }
        other => ApolloMessage::Unsupported(other.to_string()),
    };
    Ok(message)
}

fn put_varint(out: &mut Vec<u8>, mut value: u64) {
    loop {
        if value < 0x80 {
            out.push(value as u8);
            return;
        }
        out.push((value as u8 & 0x7f) | 0x80);
        value >>= 7;
    }
}

fn put_tag(out: &mut Vec<u8>, field: u32, wire: u8) {
    put_varint(out, ((field as u64) << 3) | wire as u64);
}

fn put_bool(out: &mut Vec<u8>, field: u32, value: bool) {
    if value {
        put_tag(out, field, 0);
        put_varint(out, 1);
    }
}

fn put_int32(out: &mut Vec<u8>, field: u32, value: i32) {
    put_tag(out, field, 0);
    put_varint(out, value as i64 as u64);
}

fn put_sint32(out: &mut Vec<u8>, field: u32, value: i32) {
    put_tag(out, field, 0);
    put_varint(out, zigzag_encode(value) as u64);
}

fn put_float(out: &mut Vec<u8>, field: u32, value: f32) {
    if value != 0.0 {
        put_tag(out, field, 5);
        out.extend_from_slice(&value.to_le_bytes());
    }
}

fn put_bytes_field(out: &mut Vec<u8>, field: u32, value: &[u8]) {
    put_tag(out, field, 2);
    put_varint(out, value.len() as u64);
    out.extend_from_slice(value);
}

fn put_string(out: &mut Vec<u8>, field: u32, value: &str) {
    if !value.is_empty() {
        put_bytes_field(out, field, value.as_bytes());
    }
}

fn put_message(out: &mut Vec<u8>, field: u32, body: &[u8]) {
    put_bytes_field(out, field, body);
}

fn encode_block_location(location: &BlockLocation) -> Vec<u8> {
    let mut out = Vec::new();
    put_string(&mut out, 1, &location.world);
    if location.x != 0 {
        put_sint32(&mut out, 2, location.x);
    }
    if location.y != 0 {
        put_sint32(&mut out, 3, location.y);
    }
    if location.z != 0 {
        put_sint32(&mut out, 4, location.z);
    }
    out
}

fn encode_style(style: &WaypointTextStyle) -> Vec<u8> {
    let mut out = Vec::new();
    put_bool(&mut out, 1, style.show_text);
    put_bool(&mut out, 2, style.only_show_text_when_looking_near);
    put_bool(&mut out, 3, style.show_icons);
    put_float(&mut out, 4, style.text_icon_scale);
    put_float(&mut out, 5, style.label_scale);
    put_float(&mut out, 6, style.box_padding);
    put_bool(&mut out, 7, style.box_borders);
    put_bool(&mut out, 8, style.text_shadow);
    put_bool(&mut out, 9, style.show_distance);
    out
}

fn encode_display(wp: &DisplayWaypoint) -> Vec<u8> {
    let mut out = Vec::new();
    put_string(&mut out, 1, &wp.name);
    put_message(&mut out, 2, &encode_block_location(&wp.location));
    if let Some(argb) = wp.color {
        let mut color = Vec::new();
        put_int32(&mut color, 1, argb as i32);
        put_message(&mut out, 3, &color);
    }
    put_bool(&mut out, 4, wp.prevent_removal);
    put_bool(&mut out, 5, wp.hidden);
    put_bool(&mut out, 6, wp.show_beam);
    put_bool(&mut out, 7, wp.highlight_block);
    put_float(&mut out, 8, wp.highlight_block_line_width);
    if let Some(style) = &wp.style {
        put_message(&mut out, 9, &encode_style(style));
    }
    out
}

fn encode_name_message(name: &str) -> Vec<u8> {
    let mut out = Vec::new();
    put_string(&mut out, 1, name);
    out
}

/// Encode an Apollo message as the serialized `google.protobuf.Any` plugin payload.
/// `None` for [`ApolloMessage::Unsupported`] (the raw message body is not retained).
pub fn encode_any(message: &ApolloMessage) -> Option<Vec<u8>> {
    let (body, type_name) = match message {
        ApolloMessage::Display(wp) => (encode_display(wp), DISPLAY_TYPE),
        ApolloMessage::Show(name) => (encode_name_message(name), SHOW_TYPE),
        ApolloMessage::Hide(name) => (encode_name_message(name), HIDE_TYPE),
        ApolloMessage::Remove(name) => (encode_name_message(name), REMOVE_TYPE),
        ApolloMessage::Reset => (Vec::new(), RESET_TYPE),
        ApolloMessage::Unsupported(_) => return None,
    };
    let mut out = Vec::new();
    put_string(&mut out, 1, &format!("{TYPE_URL_PREFIX}{type_name}"));
    // Proto3 omits the default empty `value` (matches Java `Any.pack` for ResetWaypoints).
    if !body.is_empty() {
        put_message(&mut out, 2, &body);
    }
    Some(out)
}

/// Live server-provided waypoints from Apollo, keyed by display name, in arrival order.
///
/// `DisplayWaypoint` inserts or replaces by name; `Show`/`Hide` toggle `hidden`; `Remove`
/// deletes by name; `Reset` clears everything.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ApolloWaypoints {
    waypoints: Vec<DisplayWaypoint>,
}

impl ApolloWaypoints {
    pub fn new() -> Self {
        Self::default()
    }

    /// Apply one decoded message. Returns `true` when the visible state changed.
    pub fn apply(&mut self, message: &ApolloMessage) -> bool {
        match message {
            ApolloMessage::Display(wp) => {
                if let Some(existing) = self.waypoints.iter_mut().find(|w| w.name == wp.name) {
                    *existing = wp.clone();
                } else {
                    self.waypoints.push(wp.clone());
                }
                true
            }
            ApolloMessage::Show(name) => self.set_hidden(name, false),
            ApolloMessage::Hide(name) => self.set_hidden(name, true),
            ApolloMessage::Remove(name) => {
                let before = self.waypoints.len();
                self.waypoints.retain(|w| w.name != *name);
                self.waypoints.len() != before
            }
            ApolloMessage::Reset => {
                let changed = !self.waypoints.is_empty();
                self.waypoints.clear();
                changed
            }
            ApolloMessage::Unsupported(_) => false,
        }
    }

    fn set_hidden(&mut self, name: &str, hidden: bool) -> bool {
        match self.waypoints.iter_mut().find(|w| w.name == name) {
            Some(w) if w.hidden != hidden => {
                w.hidden = hidden;
                true
            }
            _ => false,
        }
    }

    pub fn list(&self) -> &[DisplayWaypoint] {
        &self.waypoints
    }

    pub fn visible(&self) -> impl Iterator<Item = &DisplayWaypoint> {
        self.waypoints.iter().filter(|w| !w.hidden)
    }

    pub fn get(&self, name: &str) -> Option<&DisplayWaypoint> {
        self.waypoints.iter().find(|w| w.name == name)
    }

    pub fn len(&self) -> usize {
        self.waypoints.len()
    }

    pub fn is_empty(&self) -> bool {
        self.waypoints.is_empty()
    }

    pub fn snapshot(&self) -> ApolloWaypointSnapshot {
        ApolloWaypointSnapshot {
            updated_ms: now_ms(),
            waypoints: self.waypoints.clone(),
        }
    }

    pub fn restore(snapshot: &ApolloWaypointSnapshot) -> Self {
        Self {
            waypoints: snapshot.waypoints.clone(),
        }
    }
}

/// JSON snapshot of the live Apollo waypoints, written for the HUD / overlays.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ApolloWaypointSnapshot {
    pub updated_ms: u64,
    pub waypoints: Vec<DisplayWaypoint>,
}

impl ApolloWaypointSnapshot {
    /// Serialize and replace `path` atomically (temp sibling + rename).
    pub fn save(&self, path: &Path) -> io::Result<()> {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent)?;
            }
        }
        let bytes = serde_json::to_vec_pretty(self).map_err(io::Error::other)?;
        let tmp = temp_sibling(path);
        fs::write(&tmp, &bytes)?;
        if let Err(first) = fs::rename(&tmp, path) {
            // Another process (the HUD) may hold the destination open on Windows.
            let removed = path.exists() && fs::remove_file(path).is_ok();
            if !removed || fs::rename(&tmp, path).is_err() {
                let _ = fs::remove_file(&tmp);
                return Err(first);
            }
        }
        Ok(())
    }

    /// Load a snapshot; `None` when the file is missing or unreadable/unparseable.
    pub fn load(path: &Path) -> Option<Self> {
        let bytes = fs::read(path).ok()?;
        serde_json::from_slice(&bytes).ok()
    }
}

fn temp_sibling(path: &Path) -> PathBuf {
    let mut name = path
        .file_name()
        .map(|s| s.to_os_string())
        .unwrap_or_default();
    name.push(".ojbs-tmp");
    path.with_file_name(name)
}

/// Current Unix time in milliseconds (0 if the clock predates 1970).
pub fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn sample_display() -> DisplayWaypoint {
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
    fn display_round_trips_through_any() {
        let original = ApolloMessage::Display(sample_display());
        let bytes = encode_any(&original).expect("display encodes");
        let decoded = decode_any(&bytes).expect("display decodes");
        assert_eq!(decoded, original);
        let ApolloMessage::Display(wp) = decoded else {
            panic!("expected display");
        };
        assert_eq!(wp.location.dimension(), 0);
        assert_eq!(wp.color, Some(0xffff_5500), "negative int32 colour survives");
        assert_eq!(wp.highlight_block_line_width, 2.5);
        let style = wp.style.unwrap();
        assert!(style.show_text && style.show_icons && style.box_borders);
        assert_eq!(style.label_scale, 0.75);
        assert!(style.show_distance);
    }

    #[test]
    fn show_hide_remove_reset_round_trip() {
        for (message, expected_type) in [
            (ApolloMessage::Show("A".into()), SHOW_TYPE),
            (ApolloMessage::Hide("A".into()), HIDE_TYPE),
            (ApolloMessage::Remove("A".into()), REMOVE_TYPE),
            (ApolloMessage::Reset, RESET_TYPE),
        ] {
            assert_eq!(message.type_name(), expected_type);
            let bytes = encode_any(&message).unwrap();
            let decoded = decode_any(&bytes).unwrap();
            assert_eq!(decoded, message);
        }
    }

    #[test]
    fn any_type_url_prefix_is_required_for_known_types() {
        let body = encode_name_message("Rally");
        let mut out = Vec::new();
        put_string(&mut out, 1, SHOW_TYPE);
        put_message(&mut out, 2, &body);
        // Full name without type.googleapis.com/ still resolves.
        let decoded = decode_any(&out).unwrap();
        assert_eq!(decoded, ApolloMessage::Show("Rally".into()));

        let mut missing = Vec::new();
        put_message(&mut missing, 2, &body);
        assert_eq!(decode_any(&missing), Err(ApolloError::MissingTypeUrl));
    }

    #[test]
    fn unknown_message_type_is_unsupported_not_an_error() {
        let mut out = Vec::new();
        put_string(
            &mut out,
            1,
            "type.googleapis.com/lunarclient.apollo.beam.v1.DisplayBeaconBeamMessage",
        );
        put_bytes_field(&mut out, 2, &[0x08, 0x96, 0x01]);
        let decoded = decode_any(&out).unwrap();
        assert_eq!(
            decoded,
            ApolloMessage::Unsupported(
                "lunarclient.apollo.beam.v1.DisplayBeaconBeamMessage".to_string()
            )
        );
        assert!(encode_any(&decoded).is_none());
        assert!(decoded.summary().contains("unsupported"));
    }

    #[test]
    fn unknown_fields_are_skipped() {
        let mut display = encode_display(&sample_display());
        // Field 12 varint 7; field 13 length-delimited "future"; field 14 fixed32.
        display.extend_from_slice(&[0x60, 0x07]);
        display.push((13 << 3) | 2);
        display.push(6);
        display.extend_from_slice(b"future");
        display.push((14 << 3) | 5);
        display.extend_from_slice(&[1, 2, 3, 4]);
        let mut any = Vec::new();
        put_string(&mut any, 1, &format!("{TYPE_URL_PREFIX}{DISPLAY_TYPE}"));
        put_message(&mut any, 2, &display);
        let decoded = decode_any(&any).unwrap();
        assert_eq!(decoded, ApolloMessage::Display(sample_display()));
    }

    /// Hex fixtures produced by the real `lunar.jar` protobuf classes
    /// (`Any.pack(DisplayWaypointMessage.newBuilder()...)` with the sample fields above,
    /// SHOW/HIDE/REMOVE with name "A", RESET default instance). Our encoder must match
    /// them byte for byte and decode them to the same values.
    const JAVA_DISPLAY: &str = "0a49747970652e676f6f676c65617069732e636f6d2f6c756e6172636c69656e742e61706f6c6c6f2e776179706f696e742e76312e446973706c6179576179706f696e744d657373616765124c0a0552616c6c7912100a05776f726c6410f00118800120a7051a0b0880aafdffffffffffff0120013001380145000020404a1908011801250000c03f2d0000403f3500008040380140014801";
    const JAVA_SHOW: &str = "0a46747970652e676f6f676c65617069732e636f6d2f6c756e6172636c69656e742e61706f6c6c6f2e776179706f696e742e76312e53686f77576179706f696e744d65737361676512030a0141";
    const JAVA_RESET: &str = "0a48747970652e676f6f676c65617069732e636f6d2f6c756e6172636c69656e742e61706f6c6c6f2e776179706f696e742e76312e5265736574576179706f696e74734d657373616765";

    fn from_hex(text: &str) -> Vec<u8> {
        (0..text.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&text[i..i + 2], 16).unwrap())
            .collect()
    }

    #[test]
    fn matches_java_protobuf_any_bytes() {
        let display = ApolloMessage::Display(sample_display());
        assert_eq!(encode_any(&display).unwrap(), from_hex(JAVA_DISPLAY));
        assert_eq!(decode_any(&from_hex(JAVA_DISPLAY)).unwrap(), display);

        let show = ApolloMessage::Show("A".into());
        assert_eq!(encode_any(&show).unwrap(), from_hex(JAVA_SHOW));
        assert_eq!(decode_any(&from_hex(JAVA_SHOW)).unwrap(), show);

        let reset = ApolloMessage::Reset;
        assert_eq!(encode_any(&reset).unwrap(), from_hex(JAVA_RESET));
        assert_eq!(decode_any(&from_hex(JAVA_RESET)).unwrap(), reset);
    }

    #[test]
    fn rejects_malformed_payloads() {
        assert_eq!(decode_any(&[]), Err(ApolloError::MissingTypeUrl));
        // type_url length runs past the end.
        assert_eq!(decode_any(&[0x0a, 0x7f, b'a']), Err(ApolloError::Truncated));
        // field number 0.
        assert_eq!(decode_any(&[0x00]), Err(ApolloError::InvalidFieldNumber));
        // Invalid varint (11 continuation bytes).
        assert_eq!(
            decode_any(&[0xff; 11]),
            Err(ApolloError::VarintOverflow)
        );
        // Wrong wire type for type_url (varint instead of length-delimited).
        assert_eq!(
            decode_any(&[0x08, 0x01]),
            Err(ApolloError::WrongWireType { field: 1, expected: 2, got: 0 })
        );
        // Invalid UTF-8 in type_url.
        assert_eq!(
            decode_any(&[0x0a, 0x01, 0xff]),
            Err(ApolloError::InvalidUtf8)
        );
        // Oversized payload.
        let big = vec![0u8; MAX_MESSAGE_BYTES + 1];
        assert_eq!(decode_any(&big), Err(ApolloError::TooLarge(big.len())));
    }

    #[test]
    fn zigzag_handles_negative_block_coordinates() {
        let wp = DisplayWaypoint {
            name: "Neg".into(),
            location: BlockLocation { world: "world_nether".into(), x: -5, y: 0, z: -1234567 },
            ..Default::default()
        };
        let bytes = encode_any(&ApolloMessage::Display(wp.clone())).unwrap();
        let ApolloMessage::Display(decoded) = decode_any(&bytes).unwrap() else {
            panic!("expected display");
        };
        assert_eq!(decoded, wp);
        assert_eq!(decoded.location.dimension(), -1);
        // x = -5 -> zigzag 9 on the wire: tag 0x10, value 0x09 inside the BlockLocation.
        // y = 0 is the proto3 default and is omitted.
        let body = encode_block_location(&decoded.location);
        assert_eq!(&body[..14], &[0x0a, 0x0c, b'w', b'o', b'r', b'l', b'd', b'_', b'n', b'e', b't', b'h', b'e', b'r']);
        assert_eq!(&body[14..16], &[0x10, 0x09], "x = -5 zigzags to 9");
        assert!(!body.windows(2).any(|w| w == [0x18, 0x00]), "y = 0 is omitted");
        for value in [-1, 1, -5, 120, -1234567, i32::MIN, i32::MAX] {
            assert_eq!(zigzag_decode(zigzag_encode(value) as u64), value, "value={value}");
        }
    }

    #[test]
    fn state_machine_applies_waypoint_messages() {
        let mut state = ApolloWaypoints::new();
        let mut a = sample_display();
        a.name = "A".into();
        let mut b = sample_display();
        b.name = "B".into();
        b.hidden = true;

        assert!(state.apply(&ApolloMessage::Display(a.clone())));
        assert!(state.apply(&ApolloMessage::Display(b.clone())));
        assert_eq!(state.len(), 2);
        assert_eq!(state.visible().count(), 1);
        assert_eq!(state.get("B").unwrap().hidden, true);

        // Re-displaying replaces in place rather than duplicating the name.
        let mut a2 = a.clone();
        a2.location.x = 999;
        assert!(state.apply(&ApolloMessage::Display(a2.clone())));
        assert_eq!(state.len(), 2);
        assert_eq!(state.get("A").unwrap().location.x, 999);

        assert!(state.apply(&ApolloMessage::Show("B".into())));
        assert!(!state.apply(&ApolloMessage::Show("B".into())), "already visible");
        assert_eq!(state.visible().count(), 2);

        assert!(state.apply(&ApolloMessage::Hide("A".into())));
        assert!(!state.apply(&ApolloMessage::Hide("missing".into())));
        assert_eq!(state.visible().count(), 1);

        assert!(state.apply(&ApolloMessage::Remove("A".into())));
        assert!(!state.apply(&ApolloMessage::Remove("A".into())));
        assert_eq!(state.len(), 1);
        assert!(state.get("A").is_none());

        assert!(state.apply(&ApolloMessage::Reset));
        assert!(!state.apply(&ApolloMessage::Reset));
        assert!(state.is_empty());
        assert!(!state.apply(&ApolloMessage::Unsupported("x".into())));
    }

    #[test]
    fn snapshot_round_trips_through_disk() {
        let mut state = ApolloWaypoints::new();
        state.apply(&ApolloMessage::Display(sample_display()));
        let snapshot = state.snapshot();
        assert!(snapshot.updated_ms > 0);

        let dir = std::env::temp_dir().join(format!("ojbs-apollo-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let path = dir.join("apollo-waypoints.json");
        snapshot.save(&path).unwrap();
        let loaded = ApolloWaypointSnapshot::load(&path).unwrap();
        assert_eq!(loaded.updated_ms, snapshot.updated_ms);
        assert_eq!(loaded.waypoints, snapshot.waypoints);
        let restored = ApolloWaypoints::restore(&loaded);
        assert_eq!(restored.get("Rally").unwrap().location.x, 120);
        // Temp sibling is renamed away, not left behind.
        assert!(!dir.join("apollo-waypoints.json.ojbs-tmp").exists());
        // The JSON uses camelCase keys overlays can read.
        let text = fs::read_to_string(&path).unwrap();
        let value: serde_json::Value = serde_json::from_str(&text).unwrap();
        assert_eq!(value["waypoints"][0]["location"]["world"], "world");
        assert_eq!(value["waypoints"][0]["showBeam"], true);
        assert_eq!(value["waypoints"][0]["style"]["showDistance"], true);
        assert!(ApolloWaypointSnapshot::load(&dir.join("missing.json")).is_none());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn snapshot_tolerates_missing_fields() {
        let value = json!({ "waypoints": [{ "name": "Old", "location": { "world": "world", "x": 1 } }] });
        let snapshot: ApolloWaypointSnapshot = serde_json::from_value(value).unwrap();
        assert_eq!(snapshot.updated_ms, 0);
        let wp = &snapshot.waypoints[0];
        assert_eq!(wp.name, "Old");
        assert_eq!(wp.location.x, 1);
        assert_eq!(wp.location.y, 0);
        assert!(!wp.show_beam);
        assert_eq!(wp.style, None);
    }

    #[test]
    fn dimension_for_world_maps_known_names() {
        for (world, expected) in [
            ("world", 0),
            ("overworld", 0),
            ("", 0),
            ("world_nether", -1),
            ("the_nether", -1),
            ("minecraft:the_nether", -1),
            ("DIM-1", -1),
            ("world_the_end", 1),
            ("the_end", 1),
            ("minecraft:the_end", 1),
            ("DIM1", 1),
            ("custom_end", 1),
        ] {
            assert_eq!(dimension_for_world(world), expected, "world={world}");
        }
    }
}
