//! `lunarclient.apollo.chat.v1` — live chat messages, chat buttons, tabs and popups.
//!
//! `DisplayLiveChatMessageMessage`: 1 `message_id` (int32), 2 `adventure_json_lines`,
//! 3 `tab_id`. `RemoveLiveChatMessageMessage`: 1 `message_id`.
//! `ChatButton`: 1 `button` (`button.v1.Button`). `DisplayChatButtonsMessage`:
//! 1 `repeated chat_buttons`. `RemoveChatButtonMessage`: 1 `id`.
//! `ResetChatButtonsMessage`: empty. `UpdateChatButtonMessage`: 1 `id`,
//! 2 `update` (`button.v1.ButtonUpdate`).
//! `ChatTab`: 1 `id`, 2 `display_name` (`button.v1.ButtonContent`),
//! 3 `repeated patterns` (`common.v1.TextPattern`), 4 `input_prefix`, 5 `hide_from_all`,
//! 6 `tooltip` (`button.v1.ButtonTooltip`), 7 `background_color`.
//! `UpdateChatTabMessage`: 1 `id`, 2 `update`. `DisplayChatTabsMessage`:
//! 1 `repeated chat_tabs`. `RemoveChatTabMessage`: 1 `id`. `ResetChatTabsMessage`: empty.
//! `ChatPopupOption`: 1 `id`, 2 `label_adventure_json_lines`, oneof `on_click`
//! { 3 `run_command`, 4 `open_url`, 5 `client_action`, 6 `select_chat_tab` }.
//! `ChatPopup`: 1 `id`, 2 `title_adventure_json_lines`, 3 `description_adventure_json_lines`,
//! 4 `display_time` (`google.protobuf.Duration`), 5 `repeated options`.
//! `DisplayChatPopupMessage`: 1 `chat_popup`. `RemoveChatPopupMessage`: 1 `id`.
//! `ResetChatPopupsMessage`: empty. `ChatPopupResponseMessage`: 1 `popup_id`,
//! 2 `option_id`, 3 `status` (`Status`).

use serde::{Deserialize, Serialize};

use super::button::{
    decode_button, decode_button_content, decode_button_tooltip, decode_button_update,
    encode_button, encode_button_content, encode_button_tooltip, encode_button_update,
    Button, ButtonContent, ButtonTooltip, ButtonUpdate, SelectChatTabAction,
};
use super::common::{
    decode_duration, decode_text_pattern, encode_duration, encode_text_pattern,
    put_color_field, read_color, Duration, TextPattern,
};
use super::wire::{check_capacity, guard_len, put_string_always, read_message};
use super::{
    expect_wire, put_int32, put_message, put_string, put_tag, put_varint,
    validate_empty_message, ApolloError, Reader,
};

pub const DISPLAY_LIVE_CHAT_MESSAGE_TYPE: &str =
    "lunarclient.apollo.chat.v1.DisplayLiveChatMessageMessage";
pub const REMOVE_LIVE_CHAT_MESSAGE_TYPE: &str =
    "lunarclient.apollo.chat.v1.RemoveLiveChatMessageMessage";
pub const CHAT_BUTTON_TYPE: &str = "lunarclient.apollo.chat.v1.ChatButton";
pub const DISPLAY_CHAT_BUTTONS_TYPE: &str = "lunarclient.apollo.chat.v1.DisplayChatButtonsMessage";
pub const REMOVE_CHAT_BUTTON_TYPE: &str = "lunarclient.apollo.chat.v1.RemoveChatButtonMessage";
pub const RESET_CHAT_BUTTONS_TYPE: &str = "lunarclient.apollo.chat.v1.ResetChatButtonsMessage";
pub const UPDATE_CHAT_BUTTON_TYPE: &str = "lunarclient.apollo.chat.v1.UpdateChatButtonMessage";
pub const CHAT_TAB_TYPE: &str = "lunarclient.apollo.chat.v1.ChatTab";
pub const UPDATE_CHAT_TAB_TYPE: &str = "lunarclient.apollo.chat.v1.UpdateChatTabMessage";
pub const DISPLAY_CHAT_TABS_TYPE: &str = "lunarclient.apollo.chat.v1.DisplayChatTabsMessage";
pub const REMOVE_CHAT_TAB_TYPE: &str = "lunarclient.apollo.chat.v1.RemoveChatTabMessage";
pub const RESET_CHAT_TABS_TYPE: &str = "lunarclient.apollo.chat.v1.ResetChatTabsMessage";
pub const CHAT_POPUP_OPTION_TYPE: &str = "lunarclient.apollo.chat.v1.ChatPopupOption";
pub const CHAT_POPUP_TYPE: &str = "lunarclient.apollo.chat.v1.ChatPopup";
pub const DISPLAY_CHAT_POPUP_TYPE: &str = "lunarclient.apollo.chat.v1.DisplayChatPopupMessage";
pub const REMOVE_CHAT_POPUP_TYPE: &str = "lunarclient.apollo.chat.v1.RemoveChatPopupMessage";
pub const RESET_CHAT_POPUPS_TYPE: &str = "lunarclient.apollo.chat.v1.ResetChatPopupsMessage";
pub const CHAT_POPUP_RESPONSE_TYPE: &str =
    "lunarclient.apollo.chat.v1.ChatPopupResponseMessage";

/// `lunarclient.apollo.chat.v1.ChatPopupResponseMessage.Status` numeric values.
#[repr(i32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ChatPopupStatus {
    Unspecified = 0,
    Picked = 1,
    Dismissed = 2,
    Expired = 3,
    Dropped = 4,
}

/// `lunarclient.apollo.chat.v1.DisplayLiveChatMessageMessage`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct DisplayLiveChatMessage {
    pub message_id: i32,
    pub adventure_json_lines: String,
    pub tab_id: String,
}

pub fn decode_display_live_chat_message(
    bytes: &[u8],
) -> Result<DisplayLiveChatMessage, ApolloError> {
    guard_len(bytes)?;
    let mut out = DisplayLiveChatMessage::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                expect_wire(field, wire, 0)?;
                out.message_id = r.int32()?;
            }
            2 => {
                expect_wire(field, wire, 2)?;
                out.adventure_json_lines = r.string()?;
            }
            3 => {
                expect_wire(field, wire, 2)?;
                out.tab_id = r.string()?;
            }
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_display_live_chat_message(msg: &DisplayLiveChatMessage) -> Vec<u8> {
    let mut out = Vec::new();
    if msg.message_id != 0 {
        put_int32(&mut out, 1, msg.message_id);
    }
    put_string(&mut out, 2, &msg.adventure_json_lines);
    put_string(&mut out, 3, &msg.tab_id);
    out
}

/// `lunarclient.apollo.chat.v1.RemoveLiveChatMessageMessage`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct RemoveLiveChatMessage {
    pub message_id: i32,
}

pub fn decode_remove_live_chat_message(
    bytes: &[u8],
) -> Result<RemoveLiveChatMessage, ApolloError> {
    guard_len(bytes)?;
    let mut out = RemoveLiveChatMessage::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                expect_wire(field, wire, 0)?;
                out.message_id = r.int32()?;
            }
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_remove_live_chat_message(msg: &RemoveLiveChatMessage) -> Vec<u8> {
    let mut out = Vec::new();
    if msg.message_id != 0 {
        put_int32(&mut out, 1, msg.message_id);
    }
    out
}

/// `lunarclient.apollo.chat.v1.ChatButton`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ChatButton {
    pub button: Option<Button>,
}

pub fn decode_chat_button(bytes: &[u8]) -> Result<ChatButton, ApolloError> {
    guard_len(bytes)?;
    let mut out = ChatButton::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                let body = read_message(&mut r, field, wire)?;
                out.button = Some(decode_button(body)?);
            }
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_chat_button(msg: &ChatButton) -> Vec<u8> {
    let mut out = Vec::new();
    if let Some(button) = &msg.button {
        put_message(&mut out, 1, &encode_button(button));
    }
    out
}

/// `lunarclient.apollo.chat.v1.DisplayChatButtonsMessage`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct DisplayChatButtons {
    pub chat_buttons: Vec<ChatButton>,
}

pub fn decode_display_chat_buttons(bytes: &[u8]) -> Result<DisplayChatButtons, ApolloError> {
    guard_len(bytes)?;
    let mut out = DisplayChatButtons::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                expect_wire(field, wire, 2)?;
                let body = r.bytes()?;
                check_capacity(out.chat_buttons.len(), 1)?;
                out.chat_buttons.push(decode_chat_button(body)?);
            }
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_display_chat_buttons(msg: &DisplayChatButtons) -> Vec<u8> {
    let mut out = Vec::new();
    for button in &msg.chat_buttons {
        put_message(&mut out, 1, &encode_chat_button(button));
    }
    out
}

/// `lunarclient.apollo.chat.v1.RemoveChatButtonMessage`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct RemoveChatButton {
    pub id: String,
}

pub fn decode_remove_chat_button(bytes: &[u8]) -> Result<RemoveChatButton, ApolloError> {
    guard_len(bytes)?;
    let mut out = RemoveChatButton::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                expect_wire(field, wire, 2)?;
                out.id = r.string()?;
            }
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_remove_chat_button(msg: &RemoveChatButton) -> Vec<u8> {
    let mut out = Vec::new();
    put_string(&mut out, 1, &msg.id);
    out
}

/// `lunarclient.apollo.chat.v1.UpdateChatButtonMessage`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct UpdateChatButton {
    pub id: String,
    pub update: Option<ButtonUpdate>,
}

pub fn decode_update_chat_button(bytes: &[u8]) -> Result<UpdateChatButton, ApolloError> {
    guard_len(bytes)?;
    let mut out = UpdateChatButton::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                expect_wire(field, wire, 2)?;
                out.id = r.string()?;
            }
            2 => {
                let body = read_message(&mut r, field, wire)?;
                out.update = Some(decode_button_update(body)?);
            }
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_update_chat_button(msg: &UpdateChatButton) -> Vec<u8> {
    let mut out = Vec::new();
    put_string(&mut out, 1, &msg.id);
    if let Some(update) = &msg.update {
        put_message(&mut out, 2, &encode_button_update(update));
    }
    out
}

/// `lunarclient.apollo.chat.v1.ChatTab`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ChatTab {
    pub id: String,
    pub display_name: Option<ButtonContent>,
    pub patterns: Vec<TextPattern>,
    pub input_prefix: String,
    pub hide_from_all: bool,
    pub tooltip: Option<ButtonTooltip>,
    pub background_color: Option<u32>,
}

pub fn decode_chat_tab(bytes: &[u8]) -> Result<ChatTab, ApolloError> {
    guard_len(bytes)?;
    let mut out = ChatTab::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                expect_wire(field, wire, 2)?;
                out.id = r.string()?;
            }
            2 => {
                let body = read_message(&mut r, field, wire)?;
                out.display_name = Some(decode_button_content(body)?);
            }
            3 => {
                expect_wire(field, wire, 2)?;
                let body = r.bytes()?;
                check_capacity(out.patterns.len(), 1)?;
                out.patterns.push(decode_text_pattern(body)?);
            }
            4 => {
                expect_wire(field, wire, 2)?;
                out.input_prefix = r.string()?;
            }
            5 => {
                expect_wire(field, wire, 0)?;
                out.hide_from_all = r.varint()? != 0;
            }
            6 => {
                let body = read_message(&mut r, field, wire)?;
                out.tooltip = Some(decode_button_tooltip(body)?);
            }
            7 => out.background_color = Some(read_color(&mut r, field, wire)?),
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_chat_tab(msg: &ChatTab) -> Vec<u8> {
    let mut out = Vec::new();
    put_string(&mut out, 1, &msg.id);
    if let Some(name) = &msg.display_name {
        put_message(&mut out, 2, &encode_button_content(name));
    }
    for pattern in &msg.patterns {
        put_message(&mut out, 3, &encode_text_pattern(pattern));
    }
    put_string(&mut out, 4, &msg.input_prefix);
    super::put_bool(&mut out, 5, msg.hide_from_all);
    if let Some(tooltip) = &msg.tooltip {
        put_message(&mut out, 6, &encode_button_tooltip(tooltip));
    }
    if let Some(color) = msg.background_color {
        put_color_field(&mut out, 7, color);
    }
    out
}

/// `lunarclient.apollo.chat.v1.UpdateChatTabMessage`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct UpdateChatTab {
    pub id: String,
    pub update: Option<ButtonUpdate>,
}

pub fn decode_update_chat_tab(bytes: &[u8]) -> Result<UpdateChatTab, ApolloError> {
    guard_len(bytes)?;
    let mut out = UpdateChatTab::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                expect_wire(field, wire, 2)?;
                out.id = r.string()?;
            }
            2 => {
                let body = read_message(&mut r, field, wire)?;
                out.update = Some(decode_button_update(body)?);
            }
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_update_chat_tab(msg: &UpdateChatTab) -> Vec<u8> {
    let mut out = Vec::new();
    put_string(&mut out, 1, &msg.id);
    if let Some(update) = &msg.update {
        put_message(&mut out, 2, &encode_button_update(update));
    }
    out
}

/// `lunarclient.apollo.chat.v1.DisplayChatTabsMessage`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct DisplayChatTabs {
    pub chat_tabs: Vec<ChatTab>,
}

pub fn decode_display_chat_tabs(bytes: &[u8]) -> Result<DisplayChatTabs, ApolloError> {
    guard_len(bytes)?;
    let mut out = DisplayChatTabs::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                expect_wire(field, wire, 2)?;
                let body = r.bytes()?;
                check_capacity(out.chat_tabs.len(), 1)?;
                out.chat_tabs.push(decode_chat_tab(body)?);
            }
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_display_chat_tabs(msg: &DisplayChatTabs) -> Vec<u8> {
    let mut out = Vec::new();
    for tab in &msg.chat_tabs {
        put_message(&mut out, 1, &encode_chat_tab(tab));
    }
    out
}

/// `lunarclient.apollo.chat.v1.RemoveChatTabMessage`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct RemoveChatTab {
    pub id: String,
}

pub fn decode_remove_chat_tab(bytes: &[u8]) -> Result<RemoveChatTab, ApolloError> {
    guard_len(bytes)?;
    let mut out = RemoveChatTab::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                expect_wire(field, wire, 2)?;
                out.id = r.string()?;
            }
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_remove_chat_tab(msg: &RemoveChatTab) -> Vec<u8> {
    let mut out = Vec::new();
    put_string(&mut out, 1, &msg.id);
    out
}

/// `ChatPopupOption.on_click` oneof member.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ChatPopupOptionOnClick {
    RunCommand(String),
    OpenUrl(String),
    ClientAction(i32),
    SelectChatTab(SelectChatTabAction),
}

/// `lunarclient.apollo.chat.v1.ChatPopupOption`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ChatPopupOption {
    pub id: String,
    pub label_adventure_json_lines: String,
    pub on_click: Option<ChatPopupOptionOnClick>,
}

pub fn decode_chat_popup_option(bytes: &[u8]) -> Result<ChatPopupOption, ApolloError> {
    guard_len(bytes)?;
    let mut out = ChatPopupOption::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                expect_wire(field, wire, 2)?;
                out.id = r.string()?;
            }
            2 => {
                expect_wire(field, wire, 2)?;
                out.label_adventure_json_lines = r.string()?;
            }
            3 => {
                expect_wire(field, wire, 2)?;
                out.on_click = Some(ChatPopupOptionOnClick::RunCommand(r.string()?));
            }
            4 => {
                expect_wire(field, wire, 2)?;
                out.on_click = Some(ChatPopupOptionOnClick::OpenUrl(r.string()?));
            }
            5 => {
                expect_wire(field, wire, 0)?;
                out.on_click = Some(ChatPopupOptionOnClick::ClientAction(r.int32()?));
            }
            6 => {
                let body = read_message(&mut r, field, wire)?;
                out.on_click = Some(ChatPopupOptionOnClick::SelectChatTab(
                    super::button::decode_select_chat_tab_action(body)?,
                ));
            }
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_chat_popup_option(msg: &ChatPopupOption) -> Vec<u8> {
    let mut out = Vec::new();
    put_string(&mut out, 1, &msg.id);
    put_string(&mut out, 2, &msg.label_adventure_json_lines);
    match &msg.on_click {
        Some(ChatPopupOptionOnClick::RunCommand(command)) => put_string_always(&mut out, 3, command),
        Some(ChatPopupOptionOnClick::OpenUrl(url)) => put_string_always(&mut out, 4, url),
        Some(ChatPopupOptionOnClick::ClientAction(action)) => {
            put_tag(&mut out, 5, 0);
            put_varint(&mut out, *action as i64 as u64);
        }
        Some(ChatPopupOptionOnClick::SelectChatTab(action)) => put_message(
            &mut out,
            6,
            &super::button::encode_select_chat_tab_action(action),
        ),
        None => {}
    }
    out
}

/// `lunarclient.apollo.chat.v1.ChatPopup`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ChatPopup {
    pub id: String,
    pub title_adventure_json_lines: String,
    pub description_adventure_json_lines: String,
    pub display_time: Option<Duration>,
    pub options: Vec<ChatPopupOption>,
}

pub fn decode_chat_popup(bytes: &[u8]) -> Result<ChatPopup, ApolloError> {
    guard_len(bytes)?;
    let mut out = ChatPopup::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                expect_wire(field, wire, 2)?;
                out.id = r.string()?;
            }
            2 => {
                expect_wire(field, wire, 2)?;
                out.title_adventure_json_lines = r.string()?;
            }
            3 => {
                expect_wire(field, wire, 2)?;
                out.description_adventure_json_lines = r.string()?;
            }
            4 => {
                let body = read_message(&mut r, field, wire)?;
                out.display_time = Some(decode_duration(body)?);
            }
            5 => {
                expect_wire(field, wire, 2)?;
                let body = r.bytes()?;
                check_capacity(out.options.len(), 1)?;
                out.options.push(decode_chat_popup_option(body)?);
            }
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_chat_popup(msg: &ChatPopup) -> Vec<u8> {
    let mut out = Vec::new();
    put_string(&mut out, 1, &msg.id);
    put_string(&mut out, 2, &msg.title_adventure_json_lines);
    put_string(&mut out, 3, &msg.description_adventure_json_lines);
    if let Some(duration) = &msg.display_time {
        put_message(&mut out, 4, &encode_duration(duration));
    }
    for option in &msg.options {
        put_message(&mut out, 5, &encode_chat_popup_option(option));
    }
    out
}

/// `lunarclient.apollo.chat.v1.DisplayChatPopupMessage`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct DisplayChatPopup {
    pub chat_popup: Option<ChatPopup>,
}

pub fn decode_display_chat_popup(bytes: &[u8]) -> Result<DisplayChatPopup, ApolloError> {
    guard_len(bytes)?;
    let mut out = DisplayChatPopup::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                let body = read_message(&mut r, field, wire)?;
                out.chat_popup = Some(decode_chat_popup(body)?);
            }
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_display_chat_popup(msg: &DisplayChatPopup) -> Vec<u8> {
    let mut out = Vec::new();
    if let Some(popup) = &msg.chat_popup {
        put_message(&mut out, 1, &encode_chat_popup(popup));
    }
    out
}

/// `lunarclient.apollo.chat.v1.RemoveChatPopupMessage`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct RemoveChatPopup {
    pub id: String,
}

pub fn decode_remove_chat_popup(bytes: &[u8]) -> Result<RemoveChatPopup, ApolloError> {
    guard_len(bytes)?;
    let mut out = RemoveChatPopup::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                expect_wire(field, wire, 2)?;
                out.id = r.string()?;
            }
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_remove_chat_popup(msg: &RemoveChatPopup) -> Vec<u8> {
    let mut out = Vec::new();
    put_string(&mut out, 1, &msg.id);
    out
}

/// `lunarclient.apollo.chat.v1.ChatPopupResponseMessage`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ChatPopupResponse {
    pub popup_id: String,
    pub option_id: String,
    pub status: i32,
}

pub fn decode_chat_popup_response(bytes: &[u8]) -> Result<ChatPopupResponse, ApolloError> {
    guard_len(bytes)?;
    let mut out = ChatPopupResponse::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                expect_wire(field, wire, 2)?;
                out.popup_id = r.string()?;
            }
            2 => {
                expect_wire(field, wire, 2)?;
                out.option_id = r.string()?;
            }
            3 => {
                expect_wire(field, wire, 0)?;
                out.status = r.int32()?;
            }
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_chat_popup_response(msg: &ChatPopupResponse) -> Vec<u8> {
    let mut out = Vec::new();
    put_string(&mut out, 1, &msg.popup_id);
    put_string(&mut out, 2, &msg.option_id);
    if msg.status != 0 {
        put_int32(&mut out, 3, msg.status);
    }
    out
}

/// Decoded `lunarclient.apollo.chat.v1` message.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ChatMessage {
    DisplayLive(DisplayLiveChatMessage),
    RemoveLive(RemoveLiveChatMessage),
    Button(ChatButton),
    DisplayButtons(DisplayChatButtons),
    RemoveButton(RemoveChatButton),
    ResetButtons,
    UpdateButton(UpdateChatButton),
    Tab(ChatTab),
    UpdateTab(UpdateChatTab),
    DisplayTabs(DisplayChatTabs),
    RemoveTab(RemoveChatTab),
    ResetTabs,
    PopupOption(ChatPopupOption),
    Popup(ChatPopup),
    DisplayPopup(DisplayChatPopup),
    RemovePopup(RemoveChatPopup),
    ResetPopups,
    PopupResponse(ChatPopupResponse),
}

pub fn type_name(msg: &ChatMessage) -> &'static str {
    match msg {
        ChatMessage::DisplayLive(_) => DISPLAY_LIVE_CHAT_MESSAGE_TYPE,
        ChatMessage::RemoveLive(_) => REMOVE_LIVE_CHAT_MESSAGE_TYPE,
        ChatMessage::Button(_) => CHAT_BUTTON_TYPE,
        ChatMessage::DisplayButtons(_) => DISPLAY_CHAT_BUTTONS_TYPE,
        ChatMessage::RemoveButton(_) => REMOVE_CHAT_BUTTON_TYPE,
        ChatMessage::ResetButtons => RESET_CHAT_BUTTONS_TYPE,
        ChatMessage::UpdateButton(_) => UPDATE_CHAT_BUTTON_TYPE,
        ChatMessage::Tab(_) => CHAT_TAB_TYPE,
        ChatMessage::UpdateTab(_) => UPDATE_CHAT_TAB_TYPE,
        ChatMessage::DisplayTabs(_) => DISPLAY_CHAT_TABS_TYPE,
        ChatMessage::RemoveTab(_) => REMOVE_CHAT_TAB_TYPE,
        ChatMessage::ResetTabs => RESET_CHAT_TABS_TYPE,
        ChatMessage::PopupOption(_) => CHAT_POPUP_OPTION_TYPE,
        ChatMessage::Popup(_) => CHAT_POPUP_TYPE,
        ChatMessage::DisplayPopup(_) => DISPLAY_CHAT_POPUP_TYPE,
        ChatMessage::RemovePopup(_) => REMOVE_CHAT_POPUP_TYPE,
        ChatMessage::ResetPopups => RESET_CHAT_POPUPS_TYPE,
        ChatMessage::PopupResponse(_) => CHAT_POPUP_RESPONSE_TYPE,
    }
}

pub fn summary(msg: &ChatMessage) -> String {
    match msg {
        ChatMessage::DisplayLive(m) => format!(
            "chat display live id={} tab=\"{}\" json_len={}",
            m.message_id,
            m.tab_id,
            m.adventure_json_lines.len()
        ),
        ChatMessage::RemoveLive(m) => format!("chat remove live id={}", m.message_id),
        ChatMessage::Button(m) => format!("chat button id=\"{}\"", m.button.as_ref().map(|b| b.id.as_str()).unwrap_or("")),
        ChatMessage::DisplayButtons(m) => format!("chat display buttons count={}", m.chat_buttons.len()),
        ChatMessage::RemoveButton(m) => format!("chat remove button id=\"{}\"", m.id),
        ChatMessage::ResetButtons => "chat reset buttons".to_string(),
        ChatMessage::UpdateButton(m) => format!("chat update button id=\"{}\"", m.id),
        ChatMessage::Tab(m) => format!(
            "chat tab id=\"{}\" patterns={} prefix=\"{}\" hide_from_all={}",
            m.id,
            m.patterns.len(),
            m.input_prefix,
            m.hide_from_all
        ),
        ChatMessage::UpdateTab(m) => format!("chat update tab id=\"{}\"", m.id),
        ChatMessage::DisplayTabs(m) => format!("chat display tabs count={}", m.chat_tabs.len()),
        ChatMessage::RemoveTab(m) => format!("chat remove tab id=\"{}\"", m.id),
        ChatMessage::ResetTabs => "chat reset tabs".to_string(),
        ChatMessage::PopupOption(m) => format!("chat popup option id=\"{}\"", m.id),
        ChatMessage::Popup(m) => format!("chat popup id=\"{}\" options={}", m.id, m.options.len()),
        ChatMessage::DisplayPopup(m) => format!(
            "chat display popup id=\"{}\"",
            m.chat_popup.as_ref().map(|p| p.id.as_str()).unwrap_or("")
        ),
        ChatMessage::RemovePopup(m) => format!("chat remove popup id=\"{}\"", m.id),
        ChatMessage::ResetPopups => "chat reset popups".to_string(),
        ChatMessage::PopupResponse(m) => format!(
            "chat popup response popup=\"{}\" option=\"{}\" status={}",
            m.popup_id, m.option_id, m.status
        ),
    }
}

pub fn decode_body(name: &str, body: &[u8]) -> Result<Option<ChatMessage>, ApolloError> {
    let msg = match name {
        DISPLAY_LIVE_CHAT_MESSAGE_TYPE => {
            ChatMessage::DisplayLive(decode_display_live_chat_message(body)?)
        }
        REMOVE_LIVE_CHAT_MESSAGE_TYPE => {
            ChatMessage::RemoveLive(decode_remove_live_chat_message(body)?)
        }
        CHAT_BUTTON_TYPE => ChatMessage::Button(decode_chat_button(body)?),
        DISPLAY_CHAT_BUTTONS_TYPE => ChatMessage::DisplayButtons(decode_display_chat_buttons(body)?),
        REMOVE_CHAT_BUTTON_TYPE => ChatMessage::RemoveButton(decode_remove_chat_button(body)?),
        RESET_CHAT_BUTTONS_TYPE => {
            guard_len(body)?;
            validate_empty_message(body)?;
            ChatMessage::ResetButtons
        }
        UPDATE_CHAT_BUTTON_TYPE => ChatMessage::UpdateButton(decode_update_chat_button(body)?),
        CHAT_TAB_TYPE => ChatMessage::Tab(decode_chat_tab(body)?),
        UPDATE_CHAT_TAB_TYPE => ChatMessage::UpdateTab(decode_update_chat_tab(body)?),
        DISPLAY_CHAT_TABS_TYPE => ChatMessage::DisplayTabs(decode_display_chat_tabs(body)?),
        REMOVE_CHAT_TAB_TYPE => ChatMessage::RemoveTab(decode_remove_chat_tab(body)?),
        RESET_CHAT_TABS_TYPE => {
            guard_len(body)?;
            validate_empty_message(body)?;
            ChatMessage::ResetTabs
        }
        CHAT_POPUP_OPTION_TYPE => ChatMessage::PopupOption(decode_chat_popup_option(body)?),
        CHAT_POPUP_TYPE => ChatMessage::Popup(decode_chat_popup(body)?),
        DISPLAY_CHAT_POPUP_TYPE => ChatMessage::DisplayPopup(decode_display_chat_popup(body)?),
        REMOVE_CHAT_POPUP_TYPE => ChatMessage::RemovePopup(decode_remove_chat_popup(body)?),
        RESET_CHAT_POPUPS_TYPE => {
            guard_len(body)?;
            validate_empty_message(body)?;
            ChatMessage::ResetPopups
        }
        CHAT_POPUP_RESPONSE_TYPE => ChatMessage::PopupResponse(decode_chat_popup_response(body)?),
        _ => return Ok(None),
    };
    Ok(Some(msg))
}

pub fn encode_body(msg: &ChatMessage) -> (&'static str, Vec<u8>) {
    match msg {
        ChatMessage::DisplayLive(m) => (DISPLAY_LIVE_CHAT_MESSAGE_TYPE, encode_display_live_chat_message(m)),
        ChatMessage::RemoveLive(m) => (REMOVE_LIVE_CHAT_MESSAGE_TYPE, encode_remove_live_chat_message(m)),
        ChatMessage::Button(m) => (CHAT_BUTTON_TYPE, encode_chat_button(m)),
        ChatMessage::DisplayButtons(m) => (DISPLAY_CHAT_BUTTONS_TYPE, encode_display_chat_buttons(m)),
        ChatMessage::RemoveButton(m) => (REMOVE_CHAT_BUTTON_TYPE, encode_remove_chat_button(m)),
        ChatMessage::ResetButtons => (RESET_CHAT_BUTTONS_TYPE, Vec::new()),
        ChatMessage::UpdateButton(m) => (UPDATE_CHAT_BUTTON_TYPE, encode_update_chat_button(m)),
        ChatMessage::Tab(m) => (CHAT_TAB_TYPE, encode_chat_tab(m)),
        ChatMessage::UpdateTab(m) => (UPDATE_CHAT_TAB_TYPE, encode_update_chat_tab(m)),
        ChatMessage::DisplayTabs(m) => (DISPLAY_CHAT_TABS_TYPE, encode_display_chat_tabs(m)),
        ChatMessage::RemoveTab(m) => (REMOVE_CHAT_TAB_TYPE, encode_remove_chat_tab(m)),
        ChatMessage::ResetTabs => (RESET_CHAT_TABS_TYPE, Vec::new()),
        ChatMessage::PopupOption(m) => (CHAT_POPUP_OPTION_TYPE, encode_chat_popup_option(m)),
        ChatMessage::Popup(m) => (CHAT_POPUP_TYPE, encode_chat_popup(m)),
        ChatMessage::DisplayPopup(m) => (DISPLAY_CHAT_POPUP_TYPE, encode_display_chat_popup(m)),
        ChatMessage::RemovePopup(m) => (REMOVE_CHAT_POPUP_TYPE, encode_remove_chat_popup(m)),
        ChatMessage::ResetPopups => (RESET_CHAT_POPUPS_TYPE, Vec::new()),
        ChatMessage::PopupResponse(m) => (CHAT_POPUP_RESPONSE_TYPE, encode_chat_popup_response(m)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::apollo::common::{TextPatternKind, Uuid};
    use crate::apollo::button::{ButtonContentPart, ButtonContentPartKind};

    fn sample_tab() -> ChatTab {
        ChatTab {
            id: "team".to_string(),
            display_name: Some(ButtonContent {
                parts: vec![ButtonContentPart {
                    part: Some(ButtonContentPartKind::AdventureJsonText(
                        "{\"text\":\"Team\"}".to_string(),
                    )),
                }],
                scale: 1.0,
            }),
            patterns: vec![
                TextPattern {
                    pattern: Some(TextPatternKind::Contains("hello".to_string())),
                    case_sensitive: false,
                },
                TextPattern {
                    pattern: Some(TextPatternKind::Regex("^!".to_string())),
                    case_sensitive: true,
                },
            ],
            input_prefix: "/tc ".to_string(),
            hide_from_all: true,
            tooltip: Some(ButtonTooltip {
                adventure_json_lines: vec!["Team chat".to_string()],
            }),
            background_color: Some(0xff00_00ff),
        }
    }

    fn sample_popup() -> ChatPopup {
        ChatPopup {
            id: "popup".to_string(),
            title_adventure_json_lines: "{\"text\":\"Title\"}".to_string(),
            description_adventure_json_lines: "{\"text\":\"Desc\"}".to_string(),
            display_time: Some(Duration::from_seconds(10)),
            options: vec![
                ChatPopupOption {
                    id: "yes".to_string(),
                    label_adventure_json_lines: "{\"text\":\"Yes\"}".to_string(),
                    on_click: Some(ChatPopupOptionOnClick::RunCommand("/yes".to_string())),
                },
                ChatPopupOption {
                    id: "no".to_string(),
                    label_adventure_json_lines: String::new(),
                    on_click: Some(ChatPopupOptionOnClick::SelectChatTab(SelectChatTabAction {
                        tab_id: "all".to_string(),
                        open_chat: true,
                    })),
                },
            ],
        }
    }

    #[test]
    fn chat_messages_round_trip() {
        let messages = vec![
            ChatMessage::DisplayLive(DisplayLiveChatMessage {
                message_id: 7,
                adventure_json_lines: "{\"text\":\"hi\"}".to_string(),
                tab_id: "team".to_string(),
            }),
            ChatMessage::RemoveLive(RemoveLiveChatMessage { message_id: 7 }),
            ChatMessage::DisplayButtons(DisplayChatButtons {
                chat_buttons: vec![ChatButton {
                    button: Some(Button {
                        id: "b".to_string(),
                        ..Default::default()
                    }),
                }],
            }),
            ChatMessage::DisplayTabs(DisplayChatTabs {
                chat_tabs: vec![sample_tab()],
            }),
            ChatMessage::DisplayPopup(DisplayChatPopup {
                chat_popup: Some(sample_popup()),
            }),
            ChatMessage::PopupResponse(ChatPopupResponse {
                popup_id: "popup".to_string(),
                option_id: "yes".to_string(),
                status: ChatPopupStatus::Picked as i32,
            }),
            ChatMessage::ResetTabs,
        ];
        for message in messages {
            let (name, bytes) = encode_body(&message);
            assert_eq!(decode_body(name, &bytes).unwrap(), Some(message.clone()));
            let (again, reencoded) = encode_body(&decode_body(name, &bytes).unwrap().unwrap());
            assert_eq!(again, name);
            assert_eq!(reencoded, bytes);
        }
    }

    #[test]
    fn chat_matches_golden_bytes() {
        let msg = DisplayLiveChatMessage {
            message_id: 7,
            adventure_json_lines: "x".to_string(),
            tab_id: String::new(),
        };
        assert_eq!(
            encode_display_live_chat_message(&msg),
            vec![0x08, 0x07, 0x12, 0x01, b'x'],
            "field 1 message_id, field 2 adventure_json_lines"
        );
        // Oneof string member is written even when empty.
        let option = ChatPopupOption {
            on_click: Some(ChatPopupOptionOnClick::OpenUrl(String::new())),
            ..Default::default()
        };
        assert_eq!(encode_chat_popup_option(&option), vec![0x22, 0x00]);
        // Last on_click member wins.
        let mut body = Vec::new();
        put_string_always(&mut body, 3, "/first");
        put_tag(&mut body, 5, 0);
        put_varint(&mut body, 2);
        assert_eq!(
            decode_chat_popup_option(&body).unwrap().on_click,
            Some(ChatPopupOptionOnClick::ClientAction(2))
        );
        assert_eq!(ChatPopupStatus::Dropped as i32, 4);
    }

    #[test]
    fn chat_empty_message_uses_defaults() {
        assert_eq!(decode_chat_tab(&[]).unwrap(), ChatTab::default());
        assert!(encode_display_live_chat_message(&DisplayLiveChatMessage::default()).is_empty());
        assert_eq!(
            decode_body(RESET_CHAT_POPUPS_TYPE, &[]).unwrap(),
            Some(ChatMessage::ResetPopups)
        );
        assert_eq!(decode_chat_popup_response(&[]).unwrap(), ChatPopupResponse::default());
        assert_eq!(decode_text_pattern(&[]).unwrap(), TextPattern::default());
        assert_eq!(decode_chat_button(&[]).unwrap(), ChatButton::default());
    }

    #[test]
    fn chat_rejects_malformed_input() {
        assert_eq!(
            decode_display_live_chat_message(&[0x0a, 0x00]),
            Err(ApolloError::WrongWireType { field: 1, expected: 0, got: 2 })
        );
        assert_eq!(
            decode_display_live_chat_message(&[0x12, 0x02, b'x']),
            Err(ApolloError::Truncated)
        );
        assert_eq!(
            decode_chat_tab(&[0x0a, 0x01, 0xff]),
            Err(ApolloError::InvalidUtf8)
        );
        assert_eq!(decode_body(RESET_CHAT_TABS_TYPE, &[0x08]), Err(ApolloError::Truncated));
        assert_eq!(
            decode_chat_popup(&[0x2a, 0x02, 0x0a]),
            Err(ApolloError::Truncated)
        );
        // Uuid round trip through the button content path stays intact.
        assert_eq!(
            decode_chat_popup_option(&[0x32, 0x02, 0x0a, 0x00]).unwrap().on_click,
            Some(ChatPopupOptionOnClick::SelectChatTab(SelectChatTabAction::default()))
        );
        assert_eq!(
            Uuid { high64: 1, low64: 1 }.to_u128(),
            (1u128 << 64) | 1
        );
    }
}
