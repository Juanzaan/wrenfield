//! `lunarclient.apollo.marker.v1` — world markers with flags, targets and display style.
//!
//! `DisplayMarkerMessage`: 1 `id`, 2 `location` (`common.v1.Location`),
//! 3 `owner_id` (`common.v1.Uuid`), 4 `owner_name`, 5 `flag` (`MarkerFlag`),
//! 6 `target` (`MarkerTarget`), 7 `duration` (`google.protobuf.Duration`),
//! 8 `in_game_notification`, 9 `chat_notify`, 10 `middle_click_remove`, 11 `style`.
//! `RemoveMarkerMessage`: 1 `id`. `ResetMarkersMessage`: empty.
//!
//! `MarkerFlag` is a oneof over four schema messages that all carry only `Color color = 1`,
//! so they share [`MarkerColor`]. `MarkerTarget` is a oneof over item / block / entity /
//! player targets.

use serde::{Deserialize, Serialize};

use super::common::{
    decode_duration, decode_item_stack_icon, decode_location, decode_uuid, encode_duration,
    encode_item_stack_icon, encode_location, encode_uuid, put_color_field, read_color, Duration,
    ItemStackIcon, Location, Uuid,
};
use super::wire::{guard_len, read_message};
use super::{
    decode_name_message, encode_name_message, expect_wire, put_bool, put_float, put_int32,
    put_message, put_string, validate_empty_message, ApolloError, Reader,
};

pub const DISPLAY_MARKER_TYPE: &str = "lunarclient.apollo.marker.v1.DisplayMarkerMessage";
pub const REMOVE_MARKER_TYPE: &str = "lunarclient.apollo.marker.v1.RemoveMarkerMessage";
pub const RESET_MARKERS_TYPE: &str = "lunarclient.apollo.marker.v1.ResetMarkersMessage";

/// `lunarclient.apollo.marker.v1.MarkerDisplayCondition` numeric values.
#[repr(i32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MarkerDisplayCondition {
    Unspecified = 0,
    Never = 1,
    Hover = 2,
    Always = 3,
}

/// `lunarclient.apollo.marker.v1.MarkerOwnerDisplay` numeric values.
#[repr(i32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MarkerOwnerDisplay {
    Unspecified = 0,
    Head = 1,
    Name = 2,
}

/// `lunarclient.apollo.marker.v1.MarkerDescriptionDisplay` numeric values.
#[repr(i32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MarkerDescriptionDisplay {
    Unspecified = 0,
    Icon = 1,
    Text = 2,
}

/// Shared body of `NormalMarker` / `DangerMarker` / `InfoMarker` / `InterestMarker`
/// (each is `Color color = 1`).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct MarkerColor {
    pub color: Option<u32>,
}

/// NormalMarker (alias of [MarkerColor]).
pub type NormalMarker = MarkerColor;
/// DangerMarker (alias of [MarkerColor]).
pub type DangerMarker = MarkerColor;
/// InfoMarker (alias of [MarkerColor]).
pub type InfoMarker = MarkerColor;
/// InterestMarker (alias of [MarkerColor]).
pub type InterestMarker = MarkerColor;

pub fn decode_marker_color(bytes: &[u8]) -> Result<MarkerColor, ApolloError> {
    guard_len(bytes)?;
    let mut out = MarkerColor::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => out.color = Some(read_color(&mut r, field, wire)?),
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_marker_color(msg: &MarkerColor) -> Vec<u8> {
    let mut out = Vec::new();
    if let Some(color) = msg.color {
        put_color_field(&mut out, 1, color);
    }
    out
}

pub fn decode_normal_marker(bytes: &[u8]) -> Result<NormalMarker, ApolloError> {
    decode_marker_color(bytes)
}
pub fn encode_normal_marker(msg: &NormalMarker) -> Vec<u8> {
    encode_marker_color(msg)
}
pub fn decode_danger_marker(bytes: &[u8]) -> Result<DangerMarker, ApolloError> {
    decode_marker_color(bytes)
}
pub fn encode_danger_marker(msg: &DangerMarker) -> Vec<u8> {
    encode_marker_color(msg)
}
pub fn decode_info_marker(bytes: &[u8]) -> Result<InfoMarker, ApolloError> {
    decode_marker_color(bytes)
}
pub fn encode_info_marker(msg: &InfoMarker) -> Vec<u8> {
    encode_marker_color(msg)
}
pub fn decode_interest_marker(bytes: &[u8]) -> Result<InterestMarker, ApolloError> {
    decode_marker_color(bytes)
}
pub fn encode_interest_marker(msg: &InterestMarker) -> Vec<u8> {
    encode_marker_color(msg)
}

/// `MarkerFlag.flag` oneof member.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MarkerFlagKind {
    Normal(MarkerColor),
    Danger(MarkerColor),
    Info(MarkerColor),
    Interest(MarkerColor),
}

/// `lunarclient.apollo.marker.v1.MarkerFlag`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct MarkerFlag {
    pub flag: Option<MarkerFlagKind>,
}

pub fn decode_marker_flag(bytes: &[u8]) -> Result<MarkerFlag, ApolloError> {
    guard_len(bytes)?;
    let mut out = MarkerFlag::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                let body = read_message(&mut r, field, wire)?;
                out.flag = Some(MarkerFlagKind::Normal(decode_marker_color(body)?));
            }
            2 => {
                let body = read_message(&mut r, field, wire)?;
                out.flag = Some(MarkerFlagKind::Danger(decode_marker_color(body)?));
            }
            3 => {
                let body = read_message(&mut r, field, wire)?;
                out.flag = Some(MarkerFlagKind::Info(decode_marker_color(body)?));
            }
            4 => {
                let body = read_message(&mut r, field, wire)?;
                out.flag = Some(MarkerFlagKind::Interest(decode_marker_color(body)?));
            }
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_marker_flag(msg: &MarkerFlag) -> Vec<u8> {
    let mut out = Vec::new();
    match &msg.flag {
        Some(MarkerFlagKind::Normal(color)) => put_message(&mut out, 1, &encode_marker_color(color)),
        Some(MarkerFlagKind::Danger(color)) => put_message(&mut out, 2, &encode_marker_color(color)),
        Some(MarkerFlagKind::Info(color)) => put_message(&mut out, 3, &encode_marker_color(color)),
        Some(MarkerFlagKind::Interest(color)) => {
            put_message(&mut out, 4, &encode_marker_color(color))
        }
        None => {}
    }
    out
}

/// `lunarclient.apollo.marker.v1.ItemTarget`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ItemTarget {
    pub item_stack: Option<ItemStackIcon>,
}

pub fn decode_item_target(bytes: &[u8]) -> Result<ItemTarget, ApolloError> {
    guard_len(bytes)?;
    let mut out = ItemTarget::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                let body = read_message(&mut r, field, wire)?;
                out.item_stack = Some(decode_item_stack_icon(body)?);
            }
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_item_target(msg: &ItemTarget) -> Vec<u8> {
    let mut out = Vec::new();
    if let Some(item) = &msg.item_stack {
        put_message(&mut out, 1, &encode_item_stack_icon(item));
    }
    out
}

/// `lunarclient.apollo.marker.v1.BlockTarget`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct BlockTarget {
    pub item_stack: Option<ItemStackIcon>,
}

pub fn decode_block_target(bytes: &[u8]) -> Result<BlockTarget, ApolloError> {
    guard_len(bytes)?;
    let mut out = BlockTarget::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                let body = read_message(&mut r, field, wire)?;
                out.item_stack = Some(decode_item_stack_icon(body)?);
            }
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_block_target(msg: &BlockTarget) -> Vec<u8> {
    let mut out = Vec::new();
    if let Some(item) = &msg.item_stack {
        put_message(&mut out, 1, &encode_item_stack_icon(item));
    }
    out
}

/// `lunarclient.apollo.marker.v1.EntityTarget`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct EntityTarget {
    pub entity_type: String,
}

pub fn decode_entity_target(bytes: &[u8]) -> Result<EntityTarget, ApolloError> {
    guard_len(bytes)?;
    let mut out = EntityTarget::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                expect_wire(field, wire, 2)?;
                out.entity_type = r.string()?;
            }
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_entity_target(msg: &EntityTarget) -> Vec<u8> {
    let mut out = Vec::new();
    put_string(&mut out, 1, &msg.entity_type);
    out
}

/// `lunarclient.apollo.marker.v1.PlayerTarget`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct PlayerTarget {
    pub uuid: Option<Uuid>,
    pub name: String,
}

pub fn decode_player_target(bytes: &[u8]) -> Result<PlayerTarget, ApolloError> {
    guard_len(bytes)?;
    let mut out = PlayerTarget::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                let body = read_message(&mut r, field, wire)?;
                out.uuid = Some(decode_uuid(body)?);
            }
            2 => {
                expect_wire(field, wire, 2)?;
                out.name = r.string()?;
            }
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_player_target(msg: &PlayerTarget) -> Vec<u8> {
    let mut out = Vec::new();
    if let Some(uuid) = &msg.uuid {
        put_message(&mut out, 1, &encode_uuid(uuid));
    }
    put_string(&mut out, 2, &msg.name);
    out
}

/// `MarkerTarget.target` oneof member.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MarkerTargetKind {
    Item(ItemTarget),
    Block(BlockTarget),
    Entity(EntityTarget),
    Player(PlayerTarget),
}

/// `lunarclient.apollo.marker.v1.MarkerTarget`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct MarkerTarget {
    pub target: Option<MarkerTargetKind>,
}

pub fn decode_marker_target(bytes: &[u8]) -> Result<MarkerTarget, ApolloError> {
    guard_len(bytes)?;
    let mut out = MarkerTarget::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                let body = read_message(&mut r, field, wire)?;
                out.target = Some(MarkerTargetKind::Item(decode_item_target(body)?));
            }
            2 => {
                let body = read_message(&mut r, field, wire)?;
                out.target = Some(MarkerTargetKind::Block(decode_block_target(body)?));
            }
            3 => {
                let body = read_message(&mut r, field, wire)?;
                out.target = Some(MarkerTargetKind::Entity(decode_entity_target(body)?));
            }
            4 => {
                let body = read_message(&mut r, field, wire)?;
                out.target = Some(MarkerTargetKind::Player(decode_player_target(body)?));
            }
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_marker_target(msg: &MarkerTarget) -> Vec<u8> {
    let mut out = Vec::new();
    match &msg.target {
        Some(MarkerTargetKind::Item(target)) => put_message(&mut out, 1, &encode_item_target(target)),
        Some(MarkerTargetKind::Block(target)) => {
            put_message(&mut out, 2, &encode_block_target(target))
        }
        Some(MarkerTargetKind::Entity(target)) => {
            put_message(&mut out, 3, &encode_entity_target(target))
        }
        Some(MarkerTargetKind::Player(target)) => {
            put_message(&mut out, 4, &encode_player_target(target))
        }
        None => {}
    }
    out
}

/// `lunarclient.apollo.marker.v1.MarkerStyle`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct MarkerStyle {
    pub scale: f32,
    pub animate_marker_on_hover: bool,
    pub compact_mode: bool,
    pub text_shadow: bool,
    pub owner_suffix: String,
    pub owner_display: i32,
    pub show_owner: i32,
    pub show_coordinates: i32,
    pub show_distance: i32,
    pub show_description: i32,
    pub description_display: i32,
}

pub fn decode_marker_style(bytes: &[u8]) -> Result<MarkerStyle, ApolloError> {
    guard_len(bytes)?;
    let mut out = MarkerStyle::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                expect_wire(field, wire, 5)?;
                out.scale = r.float()?;
            }
            2 => {
                expect_wire(field, wire, 0)?;
                out.animate_marker_on_hover = r.varint()? != 0;
            }
            3 => {
                expect_wire(field, wire, 0)?;
                out.compact_mode = r.varint()? != 0;
            }
            4 => {
                expect_wire(field, wire, 0)?;
                out.text_shadow = r.varint()? != 0;
            }
            5 => {
                expect_wire(field, wire, 2)?;
                out.owner_suffix = r.string()?;
            }
            6 => {
                expect_wire(field, wire, 0)?;
                out.owner_display = r.int32()?;
            }
            7 => {
                expect_wire(field, wire, 0)?;
                out.show_owner = r.int32()?;
            }
            8 => {
                expect_wire(field, wire, 0)?;
                out.show_coordinates = r.int32()?;
            }
            9 => {
                expect_wire(field, wire, 0)?;
                out.show_distance = r.int32()?;
            }
            10 => {
                expect_wire(field, wire, 0)?;
                out.show_description = r.int32()?;
            }
            11 => {
                expect_wire(field, wire, 0)?;
                out.description_display = r.int32()?;
            }
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_marker_style(msg: &MarkerStyle) -> Vec<u8> {
    let mut out = Vec::new();
    put_float(&mut out, 1, msg.scale);
    put_bool(&mut out, 2, msg.animate_marker_on_hover);
    put_bool(&mut out, 3, msg.compact_mode);
    put_bool(&mut out, 4, msg.text_shadow);
    put_string(&mut out, 5, &msg.owner_suffix);
    if msg.owner_display != 0 {
        put_int32(&mut out, 6, msg.owner_display);
    }
    if msg.show_owner != 0 {
        put_int32(&mut out, 7, msg.show_owner);
    }
    if msg.show_coordinates != 0 {
        put_int32(&mut out, 8, msg.show_coordinates);
    }
    if msg.show_distance != 0 {
        put_int32(&mut out, 9, msg.show_distance);
    }
    if msg.show_description != 0 {
        put_int32(&mut out, 10, msg.show_description);
    }
    if msg.description_display != 0 {
        put_int32(&mut out, 11, msg.description_display);
    }
    out
}

/// `lunarclient.apollo.marker.v1.DisplayMarkerMessage`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct DisplayMarker {
    pub id: String,
    pub location: Option<Location>,
    pub owner_id: Option<Uuid>,
    pub owner_name: String,
    pub flag: Option<MarkerFlag>,
    pub target: Option<MarkerTarget>,
    pub duration: Option<Duration>,
    pub in_game_notification: bool,
    pub chat_notify: bool,
    pub middle_click_remove: bool,
    pub style: Option<MarkerStyle>,
}

pub fn decode_display_marker(bytes: &[u8]) -> Result<DisplayMarker, ApolloError> {
    guard_len(bytes)?;
    let mut out = DisplayMarker::default();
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
                let body = read_message(&mut r, field, wire)?;
                out.owner_id = Some(decode_uuid(body)?);
            }
            4 => {
                expect_wire(field, wire, 2)?;
                out.owner_name = r.string()?;
            }
            5 => {
                let body = read_message(&mut r, field, wire)?;
                out.flag = Some(decode_marker_flag(body)?);
            }
            6 => {
                let body = read_message(&mut r, field, wire)?;
                out.target = Some(decode_marker_target(body)?);
            }
            7 => {
                let body = read_message(&mut r, field, wire)?;
                out.duration = Some(decode_duration(body)?);
            }
            8 => {
                expect_wire(field, wire, 0)?;
                out.in_game_notification = r.varint()? != 0;
            }
            9 => {
                expect_wire(field, wire, 0)?;
                out.chat_notify = r.varint()? != 0;
            }
            10 => {
                expect_wire(field, wire, 0)?;
                out.middle_click_remove = r.varint()? != 0;
            }
            11 => {
                let body = read_message(&mut r, field, wire)?;
                out.style = Some(decode_marker_style(body)?);
            }
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_display_marker(msg: &DisplayMarker) -> Vec<u8> {
    let mut out = Vec::new();
    put_string(&mut out, 1, &msg.id);
    if let Some(location) = &msg.location {
        put_message(&mut out, 2, &encode_location(location));
    }
    if let Some(uuid) = &msg.owner_id {
        put_message(&mut out, 3, &encode_uuid(uuid));
    }
    put_string(&mut out, 4, &msg.owner_name);
    if let Some(flag) = &msg.flag {
        put_message(&mut out, 5, &encode_marker_flag(flag));
    }
    if let Some(target) = &msg.target {
        put_message(&mut out, 6, &encode_marker_target(target));
    }
    if let Some(duration) = &msg.duration {
        put_message(&mut out, 7, &encode_duration(duration));
    }
    put_bool(&mut out, 8, msg.in_game_notification);
    put_bool(&mut out, 9, msg.chat_notify);
    put_bool(&mut out, 10, msg.middle_click_remove);
    if let Some(style) = &msg.style {
        put_message(&mut out, 11, &encode_marker_style(style));
    }
    out
}

/// Decoded `lunarclient.apollo.marker.v1` message.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MarkerMessage {
    Display(DisplayMarker),
    Remove(String),
    Reset,
}

pub fn type_name(msg: &MarkerMessage) -> &'static str {
    match msg {
        MarkerMessage::Display(_) => DISPLAY_MARKER_TYPE,
        MarkerMessage::Remove(_) => REMOVE_MARKER_TYPE,
        MarkerMessage::Reset => RESET_MARKERS_TYPE,
    }
}

pub fn summary(msg: &MarkerMessage) -> String {
    match msg {
        MarkerMessage::Display(m) => format!(
            "marker display id=\"{}\" owner=\"{}\" world=\"{}\" target={} style={} notify={}/{}",
            m.id,
            m.owner_name,
            m.location.as_ref().map(|l| l.world.as_str()).unwrap_or("none"),
            m.target.is_some(),
            m.style.is_some(),
            m.in_game_notification,
            m.chat_notify
        ),
        MarkerMessage::Remove(id) => format!("marker remove id=\"{id}\""),
        MarkerMessage::Reset => "marker reset".to_string(),
    }
}

pub fn decode_body(name: &str, body: &[u8]) -> Result<Option<MarkerMessage>, ApolloError> {
    let msg = match name {
        DISPLAY_MARKER_TYPE => MarkerMessage::Display(decode_display_marker(body)?),
        REMOVE_MARKER_TYPE => {
            guard_len(body)?;
            MarkerMessage::Remove(decode_name_message(body)?)
        }
        RESET_MARKERS_TYPE => {
            guard_len(body)?;
            validate_empty_message(body)?;
            MarkerMessage::Reset
        }
        _ => return Ok(None),
    };
    Ok(Some(msg))
}

pub fn encode_body(msg: &MarkerMessage) -> (&'static str, Vec<u8>) {
    match msg {
        MarkerMessage::Display(m) => (DISPLAY_MARKER_TYPE, encode_display_marker(m)),
        MarkerMessage::Remove(id) => (REMOVE_MARKER_TYPE, encode_name_message(id)),
        MarkerMessage::Reset => (RESET_MARKERS_TYPE, Vec::new()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> DisplayMarker {
        DisplayMarker {
            id: "raid-marker".to_string(),
            location: Some(Location {
                world: "world".to_string(),
                x: 10.0,
                y: 70.0,
                z: -4.5,
            }),
            owner_id: Some(Uuid {
                high64: 1,
                low64: 2,
            }),
            owner_name: "Steve".to_string(),
            flag: Some(MarkerFlag {
                flag: Some(MarkerFlagKind::Danger(MarkerColor {
                    color: Some(0xffff_0000),
                })),
            }),
            target: Some(MarkerTarget {
                target: Some(MarkerTargetKind::Player(PlayerTarget {
                    uuid: Some(Uuid { high64: 3, low64: 4 }),
                    name: "Alex".to_string(),
                })),
            }),
            duration: Some(Duration::from_seconds(30)),
            in_game_notification: true,
            chat_notify: true,
            middle_click_remove: true,
            style: Some(MarkerStyle {
                scale: 1.5,
                animate_marker_on_hover: true,
                compact_mode: true,
                text_shadow: true,
                owner_suffix: "'s marker".to_string(),
                owner_display: MarkerOwnerDisplay::Head as i32,
                show_owner: MarkerDisplayCondition::Always as i32,
                show_coordinates: MarkerDisplayCondition::Hover as i32,
                show_distance: MarkerDisplayCondition::Never as i32,
                show_description: MarkerDisplayCondition::Always as i32,
                description_display: MarkerDescriptionDisplay::Text as i32,
            }),
        }
    }

    #[test]
    fn display_marker_round_trips() {
        let msg = sample();
        let bytes = encode_display_marker(&msg);
        assert_eq!(decode_display_marker(&bytes).unwrap(), msg);
        assert_eq!(encode_display_marker(&decode_display_marker(&bytes).unwrap()), bytes);
        assert_eq!(
            decode_body(DISPLAY_MARKER_TYPE, &bytes).unwrap(),
            Some(MarkerMessage::Display(msg))
        );
    }

    #[test]
    fn marker_matches_golden_bytes() {
        let msg = DisplayMarker {
            id: "m".to_string(),
            in_game_notification: true,
            ..Default::default()
        };
        assert_eq!(
            encode_display_marker(&msg),
            vec![0x0a, 0x01, b'm', 0x40, 0x01],
            "field 1 id, field 8 in_game_notification"
        );
        // Last oneof member wins on the wire.
        let mut flag = Vec::new();
        put_message(&mut flag, 1, &encode_marker_color(&MarkerColor { color: Some(1) }));
        put_message(&mut flag, 4, &encode_marker_color(&MarkerColor { color: Some(2) }));
        assert_eq!(
            decode_marker_flag(&flag).unwrap().flag,
            Some(MarkerFlagKind::Interest(MarkerColor { color: Some(2) }))
        );
    }

    #[test]
    fn marker_empty_message_uses_defaults() {
        assert_eq!(decode_display_marker(&[]).unwrap(), DisplayMarker::default());
        assert!(encode_display_marker(&DisplayMarker::default()).is_empty());
        assert_eq!(decode_marker_style(&[]).unwrap(), MarkerStyle::default());
        assert_eq!(decode_marker_target(&[]).unwrap(), MarkerTarget::default());
        assert_eq!(decode_body(RESET_MARKERS_TYPE, &[]).unwrap(), Some(MarkerMessage::Reset));
    }

    #[test]
    fn marker_rejects_malformed_input() {
        assert_eq!(
            decode_display_marker(&[0x08, 0x01]),
            Err(ApolloError::WrongWireType { field: 1, expected: 2, got: 0 })
        );
        assert_eq!(decode_display_marker(&[0x0a, 0x02]), Err(ApolloError::Truncated));
        assert_eq!(
            decode_marker_style(&[0x08, 0x01]),
            Err(ApolloError::WrongWireType { field: 1, expected: 5, got: 0 })
        );
        assert_eq!(decode_body(REMOVE_MARKER_TYPE, &[0x0a, 0x01, 0xff]), Err(ApolloError::InvalidUtf8));
        assert_eq!(decode_body(RESET_MARKERS_TYPE, &[0x08]), Err(ApolloError::Truncated));
    }
}
