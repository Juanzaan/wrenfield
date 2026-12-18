//! `lunarclient.apollo.button.v1` — HUD buttons shared by the chat and inventory modules.
//!
//! `Button`: 1 `id`, 2 `position` (`hud.v1.HudPosition`), 3 `size` (`ButtonSize`),
//! 4 `shape` (`ButtonShape`), 5 `background_color`, 6 `border_color`,
//! 7 `content` (`ButtonContent`), 8 `tooltip` (`ButtonTooltip`),
//! oneof `on_click` { 9 `run_command`, 10 `open_url`, 11 `client_action`,
//! 14 `select_chat_tab` }, 12 `hovered_background_color`, 13 `hovered_border_color`.
//! `ButtonUpdate`: 1 `content`, 2 `tooltip`.

use serde::{Deserialize, Serialize};

use super::common::{decode_icon, encode_icon, put_color_field, read_color, Icon};
use super::hud::{decode_hud_position, encode_hud_position, HudPosition};
use super::wire::{check_capacity, guard_len, put_string_always, read_message};
use super::{
    expect_wire, put_float, put_int32, put_message, put_string, put_tag, put_varint, ApolloError,
    Reader,
};

pub const SELECT_CHAT_TAB_ACTION_TYPE: &str =
    "lunarclient.apollo.button.v1.SelectChatTabAction";
pub const BUTTON_SIZE_TYPE: &str = "lunarclient.apollo.button.v1.ButtonSize";
pub const BUTTON_CONTENT_PART_TYPE: &str = "lunarclient.apollo.button.v1.ButtonContentPart";
pub const BUTTON_TOOLTIP_TYPE: &str = "lunarclient.apollo.button.v1.ButtonTooltip";
pub const BUTTON_CONTENT_TYPE: &str = "lunarclient.apollo.button.v1.ButtonContent";
pub const BUTTON_TYPE: &str = "lunarclient.apollo.button.v1.Button";
pub const BUTTON_UPDATE_TYPE: &str = "lunarclient.apollo.button.v1.ButtonUpdate";

/// `lunarclient.apollo.button.v1.ButtonShape` numeric values.
#[repr(i32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ButtonShape {
    Unspecified = 0,
    RoundedSquare = 1,
    Circle = 2,
}

/// `lunarclient.apollo.button.v1.ButtonClientAction` numeric values.
#[repr(i32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ButtonClientAction {
    Unspecified = 0,
    OpenMinimapView = 1,
    OpenWaypointsMenu = 2,
}

/// `lunarclient.apollo.button.v1.SelectChatTabAction`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct SelectChatTabAction {
    pub tab_id: String,
    pub open_chat: bool,
}

pub fn decode_select_chat_tab_action(bytes: &[u8]) -> Result<SelectChatTabAction, ApolloError> {
    guard_len(bytes)?;
    let mut out = SelectChatTabAction::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                expect_wire(field, wire, 2)?;
                out.tab_id = r.string()?;
            }
            2 => {
                expect_wire(field, wire, 0)?;
                out.open_chat = r.varint()? != 0;
            }
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_select_chat_tab_action(msg: &SelectChatTabAction) -> Vec<u8> {
    let mut out = Vec::new();
    put_string(&mut out, 1, &msg.tab_id);
    super::put_bool(&mut out, 2, msg.open_chat);
    out
}

/// `lunarclient.apollo.button.v1.ButtonSize`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ButtonSize {
    pub width: f32,
    pub height: f32,
}

pub fn decode_button_size(bytes: &[u8]) -> Result<ButtonSize, ApolloError> {
    guard_len(bytes)?;
    let mut out = ButtonSize::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                expect_wire(field, wire, 5)?;
                out.width = r.float()?;
            }
            2 => {
                expect_wire(field, wire, 5)?;
                out.height = r.float()?;
            }
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_button_size(msg: &ButtonSize) -> Vec<u8> {
    let mut out = Vec::new();
    put_float(&mut out, 1, msg.width);
    put_float(&mut out, 2, msg.height);
    out
}

/// `ButtonContentPart.part` oneof member.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ButtonContentPartKind {
    AdventureJsonText(String),
    Icon(Icon),
}

/// `lunarclient.apollo.button.v1.ButtonContentPart`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ButtonContentPart {
    pub part: Option<ButtonContentPartKind>,
}

pub fn decode_button_content_part(bytes: &[u8]) -> Result<ButtonContentPart, ApolloError> {
    guard_len(bytes)?;
    let mut out = ButtonContentPart::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                expect_wire(field, wire, 2)?;
                out.part = Some(ButtonContentPartKind::AdventureJsonText(r.string()?));
            }
            2 => {
                let body = read_message(&mut r, field, wire)?;
                out.part = Some(ButtonContentPartKind::Icon(decode_icon(body)?));
            }
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_button_content_part(msg: &ButtonContentPart) -> Vec<u8> {
    let mut out = Vec::new();
    match &msg.part {
        Some(ButtonContentPartKind::AdventureJsonText(text)) => {
            put_string_always(&mut out, 1, text);
        }
        Some(ButtonContentPartKind::Icon(icon)) => put_message(&mut out, 2, &encode_icon(icon)),
        None => {}
    }
    out
}

/// `lunarclient.apollo.button.v1.ButtonTooltip`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ButtonTooltip {
    pub adventure_json_lines: Vec<String>,
}

pub fn decode_button_tooltip(bytes: &[u8]) -> Result<ButtonTooltip, ApolloError> {
    guard_len(bytes)?;
    let mut out = ButtonTooltip::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => super::wire::read_repeated_string(
                &mut r,
                field,
                wire,
                &mut out.adventure_json_lines,
            )?,
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_button_tooltip(msg: &ButtonTooltip) -> Vec<u8> {
    let mut out = Vec::new();
    for line in &msg.adventure_json_lines {
        super::put_bytes_field(&mut out, 1, line.as_bytes());
    }
    out
}

/// `lunarclient.apollo.button.v1.ButtonContent`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ButtonContent {
    pub parts: Vec<ButtonContentPart>,
    pub scale: f32,
}

pub fn decode_button_content(bytes: &[u8]) -> Result<ButtonContent, ApolloError> {
    guard_len(bytes)?;
    let mut out = ButtonContent::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                expect_wire(field, wire, 2)?;
                let body = r.bytes()?;
                check_capacity(out.parts.len(), 1)?;
                out.parts.push(decode_button_content_part(body)?);
            }
            2 => {
                expect_wire(field, wire, 5)?;
                out.scale = r.float()?;
            }
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_button_content(msg: &ButtonContent) -> Vec<u8> {
    let mut out = Vec::new();
    for part in &msg.parts {
        put_message(&mut out, 1, &encode_button_content_part(part));
    }
    put_float(&mut out, 2, msg.scale);
    out
}

/// `Button.on_click` oneof member.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ButtonOnClick {
    RunCommand(String),
    OpenUrl(String),
    ClientAction(i32),
    SelectChatTab(SelectChatTabAction),
}

/// `lunarclient.apollo.button.v1.Button`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Button {
    pub id: String,
    pub position: Option<HudPosition>,
    pub size: Option<ButtonSize>,
    pub shape: i32,
    pub background_color: Option<u32>,
    pub border_color: Option<u32>,
    pub content: Option<ButtonContent>,
    pub tooltip: Option<ButtonTooltip>,
    pub on_click: Option<ButtonOnClick>,
    pub hovered_background_color: Option<u32>,
    pub hovered_border_color: Option<u32>,
}

pub fn decode_button(bytes: &[u8]) -> Result<Button, ApolloError> {
    guard_len(bytes)?;
    let mut out = Button::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                expect_wire(field, wire, 2)?;
                out.id = r.string()?;
            }
            2 => {
                let body = read_message(&mut r, field, wire)?;
                out.position = Some(decode_hud_position(body)?);
            }
            3 => {
                let body = read_message(&mut r, field, wire)?;
                out.size = Some(decode_button_size(body)?);
            }
            4 => {
                expect_wire(field, wire, 0)?;
                out.shape = r.int32()?;
            }
            5 => out.background_color = Some(read_color(&mut r, field, wire)?),
            6 => out.border_color = Some(read_color(&mut r, field, wire)?),
            7 => {
                let body = read_message(&mut r, field, wire)?;
                out.content = Some(decode_button_content(body)?);
            }
            8 => {
                let body = read_message(&mut r, field, wire)?;
                out.tooltip = Some(decode_button_tooltip(body)?);
            }
            9 => {
                expect_wire(field, wire, 2)?;
                out.on_click = Some(ButtonOnClick::RunCommand(r.string()?));
            }
            10 => {
                expect_wire(field, wire, 2)?;
                out.on_click = Some(ButtonOnClick::OpenUrl(r.string()?));
            }
            11 => {
                expect_wire(field, wire, 0)?;
                out.on_click = Some(ButtonOnClick::ClientAction(r.int32()?));
            }
            12 => out.hovered_background_color = Some(read_color(&mut r, field, wire)?),
            13 => out.hovered_border_color = Some(read_color(&mut r, field, wire)?),
            14 => {
                let body = read_message(&mut r, field, wire)?;
                out.on_click = Some(ButtonOnClick::SelectChatTab(decode_select_chat_tab_action(
                    body,
                )?));
            }
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_button(msg: &Button) -> Vec<u8> {
    let mut out = Vec::new();
    put_string(&mut out, 1, &msg.id);
    if let Some(position) = &msg.position {
        put_message(&mut out, 2, &encode_hud_position(position));
    }
    if let Some(size) = &msg.size {
        put_message(&mut out, 3, &encode_button_size(size));
    }
    if msg.shape != 0 {
        put_int32(&mut out, 4, msg.shape);
    }
    if let Some(color) = msg.background_color {
        put_color_field(&mut out, 5, color);
    }
    if let Some(color) = msg.border_color {
        put_color_field(&mut out, 6, color);
    }
    if let Some(content) = &msg.content {
        put_message(&mut out, 7, &encode_button_content(content));
    }
    if let Some(tooltip) = &msg.tooltip {
        put_message(&mut out, 8, &encode_button_tooltip(tooltip));
    }
    match &msg.on_click {
        Some(ButtonOnClick::RunCommand(command)) => put_string_always(&mut out, 9, command),
        Some(ButtonOnClick::OpenUrl(url)) => put_string_always(&mut out, 10, url),
        Some(ButtonOnClick::ClientAction(action)) => {
            // Oneof member: presence is explicit, so even 0 is written.
            put_tag(&mut out, 11, 0);
            put_varint(&mut out, *action as i64 as u64);
        }
        Some(ButtonOnClick::SelectChatTab(action)) => {
            put_message(&mut out, 14, &encode_select_chat_tab_action(action));
        }
        None => {}
    }
    if let Some(color) = msg.hovered_background_color {
        put_color_field(&mut out, 12, color);
    }
    if let Some(color) = msg.hovered_border_color {
        put_color_field(&mut out, 13, color);
    }
    out
}

/// `lunarclient.apollo.button.v1.ButtonUpdate`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ButtonUpdate {
    pub content: Option<ButtonContent>,
    pub tooltip: Option<ButtonTooltip>,
}

pub fn decode_button_update(bytes: &[u8]) -> Result<ButtonUpdate, ApolloError> {
    guard_len(bytes)?;
    let mut out = ButtonUpdate::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                let body = read_message(&mut r, field, wire)?;
                out.content = Some(decode_button_content(body)?);
            }
            2 => {
                let body = read_message(&mut r, field, wire)?;
                out.tooltip = Some(decode_button_tooltip(body)?);
            }
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_button_update(msg: &ButtonUpdate) -> Vec<u8> {
    let mut out = Vec::new();
    if let Some(content) = &msg.content {
        put_message(&mut out, 1, &encode_button_content(content));
    }
    if let Some(tooltip) = &msg.tooltip {
        put_message(&mut out, 2, &encode_button_tooltip(tooltip));
    }
    out
}

/// Decoded `lunarclient.apollo.button.v1` message.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ButtonMessage {
    SelectChatTabAction(SelectChatTabAction),
    Size(ButtonSize),
    ContentPart(ButtonContentPart),
    Tooltip(ButtonTooltip),
    Content(ButtonContent),
    Button(Button),
    Update(ButtonUpdate),
}

pub fn type_name(msg: &ButtonMessage) -> &'static str {
    match msg {
        ButtonMessage::SelectChatTabAction(_) => SELECT_CHAT_TAB_ACTION_TYPE,
        ButtonMessage::Size(_) => BUTTON_SIZE_TYPE,
        ButtonMessage::ContentPart(_) => BUTTON_CONTENT_PART_TYPE,
        ButtonMessage::Tooltip(_) => BUTTON_TOOLTIP_TYPE,
        ButtonMessage::Content(_) => BUTTON_CONTENT_TYPE,
        ButtonMessage::Button(_) => BUTTON_TYPE,
        ButtonMessage::Update(_) => BUTTON_UPDATE_TYPE,
    }
}

pub fn summary(msg: &ButtonMessage) -> String {
    match msg {
        ButtonMessage::SelectChatTabAction(m) => {
            format!("button select chat tab id=\"{}\" open_chat={}", m.tab_id, m.open_chat)
        }
        ButtonMessage::Size(m) => format!("button size {}x{}", m.width, m.height),
        ButtonMessage::ContentPart(m) => format!("button content part={}", m.part.is_some()),
        ButtonMessage::Tooltip(m) => {
            format!("button tooltip lines={}", m.adventure_json_lines.len())
        }
        ButtonMessage::Content(m) => {
            format!("button content parts={} scale={}", m.parts.len(), m.scale)
        }
        ButtonMessage::Button(m) => format!(
            "button id=\"{}\" shape={} content={} tooltip={} click={}",
            m.id,
            m.shape,
            m.content.is_some(),
            m.tooltip.is_some(),
            m.on_click.is_some()
        ),
        ButtonMessage::Update(m) => {
            format!("button update content={} tooltip={}", m.content.is_some(), m.tooltip.is_some())
        }
    }
}

pub fn decode_body(name: &str, body: &[u8]) -> Result<Option<ButtonMessage>, ApolloError> {
    let msg = match name {
        SELECT_CHAT_TAB_ACTION_TYPE => {
            ButtonMessage::SelectChatTabAction(decode_select_chat_tab_action(body)?)
        }
        BUTTON_SIZE_TYPE => ButtonMessage::Size(decode_button_size(body)?),
        BUTTON_CONTENT_PART_TYPE => ButtonMessage::ContentPart(decode_button_content_part(body)?),
        BUTTON_TOOLTIP_TYPE => ButtonMessage::Tooltip(decode_button_tooltip(body)?),
        BUTTON_CONTENT_TYPE => ButtonMessage::Content(decode_button_content(body)?),
        BUTTON_TYPE => ButtonMessage::Button(decode_button(body)?),
        BUTTON_UPDATE_TYPE => ButtonMessage::Update(decode_button_update(body)?),
        _ => return Ok(None),
    };
    Ok(Some(msg))
}

pub fn encode_body(msg: &ButtonMessage) -> (&'static str, Vec<u8>) {
    match msg {
        ButtonMessage::SelectChatTabAction(m) => {
            (SELECT_CHAT_TAB_ACTION_TYPE, encode_select_chat_tab_action(m))
        }
        ButtonMessage::Size(m) => (BUTTON_SIZE_TYPE, encode_button_size(m)),
        ButtonMessage::ContentPart(m) => (BUTTON_CONTENT_PART_TYPE, encode_button_content_part(m)),
        ButtonMessage::Tooltip(m) => (BUTTON_TOOLTIP_TYPE, encode_button_tooltip(m)),
        ButtonMessage::Content(m) => (BUTTON_CONTENT_TYPE, encode_button_content(m)),
        ButtonMessage::Button(m) => (BUTTON_TYPE, encode_button(m)),
        ButtonMessage::Update(m) => (BUTTON_UPDATE_TYPE, encode_button_update(m)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::apollo::common::{IconContents, SimpleResourceLocationIcon};

    fn sample() -> Button {
        Button {
            id: "btn".to_string(),
            position: Some(HudPosition { x: 10.0, y: 20.0 }),
            size: Some(ButtonSize {
                width: 100.0,
                height: 20.0,
            }),
            shape: ButtonShape::RoundedSquare as i32,
            background_color: Some(0xff00_0000),
            border_color: Some(0xffff_ffff),
            content: Some(ButtonContent {
                parts: vec![
                    ButtonContentPart {
                        part: Some(ButtonContentPartKind::AdventureJsonText(
                            "{\"text\":\"hi\"}".to_string(),
                        )),
                    },
                    ButtonContentPart {
                        part: Some(ButtonContentPartKind::Icon(Icon {
                            contents: Some(IconContents::SimpleResourceLocation(
                                SimpleResourceLocationIcon {
                                    resource_location: "lunar:x.png".to_string(),
                                    size: 8,
                                },
                            )),
                        })),
                    },
                ],
                scale: 1.25,
            }),
            tooltip: Some(ButtonTooltip {
                adventure_json_lines: vec!["tip".to_string(), String::new()],
            }),
            on_click: Some(ButtonOnClick::SelectChatTab(SelectChatTabAction {
                tab_id: "all".to_string(),
                open_chat: true,
            })),
            hovered_background_color: Some(0xff11_1111),
            hovered_border_color: Some(0xff22_2222),
        }
    }

    #[test]
    fn button_round_trips() {
        let msg = sample();
        let bytes = encode_button(&msg);
        assert_eq!(decode_button(&bytes).unwrap(), msg);
        assert_eq!(encode_button(&decode_button(&bytes).unwrap()), bytes);
        let update = ButtonUpdate {
            content: msg.content.clone(),
            tooltip: msg.tooltip.clone(),
        };
        let bytes = encode_button_update(&update);
        assert_eq!(decode_button_update(&bytes).unwrap(), update);
    }

    #[test]
    fn button_matches_golden_bytes() {
        let msg = SelectChatTabAction {
            tab_id: "all".to_string(),
            open_chat: true,
        };
        assert_eq!(
            encode_select_chat_tab_action(&msg),
            vec![0x0a, 0x03, b'a', b'l', b'l', 0x10, 0x01]
        );
        // Oneof enum member 0 keeps explicit presence.
        let button = Button {
            on_click: Some(ButtonOnClick::ClientAction(0)),
            ..Default::default()
        };
        assert_eq!(encode_button(&button), vec![0x58, 0x00]);
        assert_eq!(decode_button(&[0x58, 0x00]).unwrap(), button);
        // Last on_click member wins.
        let mut body = Vec::new();
        put_string_always(&mut body, 9, "/x");
        put_string_always(&mut body, 10, "https://example.invalid");
        assert_eq!(
            decode_button(&body).unwrap().on_click,
            Some(ButtonOnClick::OpenUrl("https://example.invalid".to_string()))
        );
    }

    #[test]
    fn button_empty_message_uses_defaults() {
        assert_eq!(decode_button(&[]).unwrap(), Button::default());
        assert!(encode_button(&Button::default()).is_empty());
        assert_eq!(decode_button_tooltip(&[]).unwrap(), ButtonTooltip::default());
        assert_eq!(
            decode_body(BUTTON_TOOLTIP_TYPE, &[]).unwrap(),
            Some(ButtonMessage::Tooltip(ButtonTooltip::default()))
        );
    }

    #[test]
    fn button_rejects_malformed_input() {
        assert_eq!(
            decode_button(&[0x08, 0x01]),
            Err(ApolloError::WrongWireType { field: 1, expected: 2, got: 0 })
        );
        assert_eq!(decode_button_size(&[0x0d, 0x00]), Err(ApolloError::Truncated));
        assert_eq!(
            decode_button_tooltip(&[0x0a, 0x01, 0xff]),
            Err(ApolloError::InvalidUtf8)
        );
    }
}
