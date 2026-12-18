//! `lunarclient.apollo.inventory.v1` — buttons drawn in the inventory screen.
//!
//! `InventoryButton`: 1 `button` (`button.v1.Button`), 2 `inventory_type`
//! (`InventoryType`), 3 `box` (`InventoryButtonBox`).
//! `DisplayInventoryButtonsMessage`: 1 `repeated inventory_buttons`.
//! `RemoveInventoryButtonMessage`: 1 `id`. `ResetInventoryButtonsMessage`: empty.
//! `UpdateInventoryButtonMessage`: 1 `id`, 2 `update` (`button.v1.ButtonUpdate`).

use serde::{Deserialize, Serialize};

use super::button::{
    decode_button, decode_button_update, encode_button, encode_button_update, Button, ButtonUpdate,
};
use super::wire::{check_capacity, guard_len, read_message};
use super::{expect_wire, put_int32, put_message, put_string, validate_empty_message, ApolloError, Reader};

pub const INVENTORY_BUTTON_TYPE: &str =
    "lunarclient.apollo.inventory.v1.InventoryButton";
pub const DISPLAY_INVENTORY_BUTTONS_TYPE: &str =
    "lunarclient.apollo.inventory.v1.DisplayInventoryButtonsMessage";
pub const REMOVE_INVENTORY_BUTTON_TYPE: &str =
    "lunarclient.apollo.inventory.v1.RemoveInventoryButtonMessage";
pub const RESET_INVENTORY_BUTTONS_TYPE: &str =
    "lunarclient.apollo.inventory.v1.ResetInventoryButtonsMessage";
pub const UPDATE_INVENTORY_BUTTON_TYPE: &str =
    "lunarclient.apollo.inventory.v1.UpdateInventoryButtonMessage";

/// `lunarclient.apollo.inventory.v1.InventoryButtonBox` numeric values.
#[repr(i32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum InventoryButtonBox {
    Unspecified = 0,
    Left = 1,
    Right = 2,
}

/// `lunarclient.apollo.inventory.v1.InventoryType` numeric values.
#[repr(i32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum InventoryType {
    Unspecified = 0,
    Player = 1,
}

/// `lunarclient.apollo.inventory.v1.InventoryButton`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct InventoryButton {
    pub button: Option<Button>,
    pub inventory_type: i32,
    pub r#box: i32,
}

pub fn decode_inventory_button(bytes: &[u8]) -> Result<InventoryButton, ApolloError> {
    guard_len(bytes)?;
    let mut out = InventoryButton::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                let body = read_message(&mut r, field, wire)?;
                out.button = Some(decode_button(body)?);
            }
            2 => {
                expect_wire(field, wire, 0)?;
                out.inventory_type = r.int32()?;
            }
            3 => {
                expect_wire(field, wire, 0)?;
                out.r#box = r.int32()?;
            }
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_inventory_button(msg: &InventoryButton) -> Vec<u8> {
    let mut out = Vec::new();
    if let Some(button) = &msg.button {
        put_message(&mut out, 1, &encode_button(button));
    }
    if msg.inventory_type != 0 {
        put_int32(&mut out, 2, msg.inventory_type);
    }
    if msg.r#box != 0 {
        put_int32(&mut out, 3, msg.r#box);
    }
    out
}

/// `lunarclient.apollo.inventory.v1.DisplayInventoryButtonsMessage`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct DisplayInventoryButtons {
    pub inventory_buttons: Vec<InventoryButton>,
}

pub fn decode_display_inventory_buttons(
    bytes: &[u8],
) -> Result<DisplayInventoryButtons, ApolloError> {
    guard_len(bytes)?;
    let mut out = DisplayInventoryButtons::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                expect_wire(field, wire, 2)?;
                let body = r.bytes()?;
                check_capacity(out.inventory_buttons.len(), 1)?;
                out.inventory_buttons.push(decode_inventory_button(body)?);
            }
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_display_inventory_buttons(msg: &DisplayInventoryButtons) -> Vec<u8> {
    let mut out = Vec::new();
    for button in &msg.inventory_buttons {
        put_message(&mut out, 1, &encode_inventory_button(button));
    }
    out
}

/// `lunarclient.apollo.inventory.v1.RemoveInventoryButtonMessage`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct RemoveInventoryButton {
    pub id: String,
}

pub fn decode_remove_inventory_button(
    bytes: &[u8],
) -> Result<RemoveInventoryButton, ApolloError> {
    guard_len(bytes)?;
    let mut out = RemoveInventoryButton::default();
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

pub fn encode_remove_inventory_button(msg: &RemoveInventoryButton) -> Vec<u8> {
    let mut out = Vec::new();
    put_string(&mut out, 1, &msg.id);
    out
}

/// `lunarclient.apollo.inventory.v1.UpdateInventoryButtonMessage`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct UpdateInventoryButton {
    pub id: String,
    pub update: Option<ButtonUpdate>,
}

pub fn decode_update_inventory_button(
    bytes: &[u8],
) -> Result<UpdateInventoryButton, ApolloError> {
    guard_len(bytes)?;
    let mut out = UpdateInventoryButton::default();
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

pub fn encode_update_inventory_button(msg: &UpdateInventoryButton) -> Vec<u8> {
    let mut out = Vec::new();
    put_string(&mut out, 1, &msg.id);
    if let Some(update) = &msg.update {
        put_message(&mut out, 2, &encode_button_update(update));
    }
    out
}

/// Decoded `lunarclient.apollo.inventory.v1` message.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum InventoryMessage {
    Button(InventoryButton),
    Display(DisplayInventoryButtons),
    Remove(RemoveInventoryButton),
    Reset,
    Update(UpdateInventoryButton),
}

pub fn type_name(msg: &InventoryMessage) -> &'static str {
    match msg {
        InventoryMessage::Button(_) => INVENTORY_BUTTON_TYPE,
        InventoryMessage::Display(_) => DISPLAY_INVENTORY_BUTTONS_TYPE,
        InventoryMessage::Remove(_) => REMOVE_INVENTORY_BUTTON_TYPE,
        InventoryMessage::Reset => RESET_INVENTORY_BUTTONS_TYPE,
        InventoryMessage::Update(_) => UPDATE_INVENTORY_BUTTON_TYPE,
    }
}

pub fn summary(msg: &InventoryMessage) -> String {
    match msg {
        InventoryMessage::Button(m) => format!(
            "inventory button id=\"{}\" type={} box={}",
            m.button.as_ref().map(|b| b.id.as_str()).unwrap_or(""),
            m.inventory_type,
            m.r#box
        ),
        InventoryMessage::Display(m) => format!("inventory display count={}", m.inventory_buttons.len()),
        InventoryMessage::Remove(m) => format!("inventory remove id=\"{}\"", m.id),
        InventoryMessage::Reset => "inventory reset".to_string(),
        InventoryMessage::Update(m) => format!("inventory update id=\"{}\"", m.id),
    }
}

pub fn decode_body(name: &str, body: &[u8]) -> Result<Option<InventoryMessage>, ApolloError> {
    let msg = match name {
        INVENTORY_BUTTON_TYPE => InventoryMessage::Button(decode_inventory_button(body)?),
        DISPLAY_INVENTORY_BUTTONS_TYPE => {
            InventoryMessage::Display(decode_display_inventory_buttons(body)?)
        }
        REMOVE_INVENTORY_BUTTON_TYPE => {
            InventoryMessage::Remove(decode_remove_inventory_button(body)?)
        }
        RESET_INVENTORY_BUTTONS_TYPE => {
            guard_len(body)?;
            validate_empty_message(body)?;
            InventoryMessage::Reset
        }
        UPDATE_INVENTORY_BUTTON_TYPE => {
            InventoryMessage::Update(decode_update_inventory_button(body)?)
        }
        _ => return Ok(None),
    };
    Ok(Some(msg))
}

pub fn encode_body(msg: &InventoryMessage) -> (&'static str, Vec<u8>) {
    match msg {
        InventoryMessage::Button(m) => (INVENTORY_BUTTON_TYPE, encode_inventory_button(m)),
        InventoryMessage::Display(m) => (DISPLAY_INVENTORY_BUTTONS_TYPE, encode_display_inventory_buttons(m)),
        InventoryMessage::Remove(m) => (REMOVE_INVENTORY_BUTTON_TYPE, encode_remove_inventory_button(m)),
        InventoryMessage::Reset => (RESET_INVENTORY_BUTTONS_TYPE, Vec::new()),
        InventoryMessage::Update(m) => (UPDATE_INVENTORY_BUTTON_TYPE, encode_update_inventory_button(m)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inventory_messages_round_trip() {
        let button = InventoryButton {
            button: Some(Button {
                id: "inv".to_string(),
                shape: 1,
                ..Default::default()
            }),
            inventory_type: InventoryType::Player as i32,
            r#box: InventoryButtonBox::Right as i32,
        };
        let bytes = encode_inventory_button(&button);
        assert_eq!(decode_inventory_button(&bytes).unwrap(), button);
        assert_eq!(encode_inventory_button(&decode_inventory_button(&bytes).unwrap()), bytes);

        let display = DisplayInventoryButtons {
            inventory_buttons: vec![button],
        };
        let bytes = encode_display_inventory_buttons(&display);
        assert_eq!(decode_display_inventory_buttons(&bytes).unwrap(), display);
        assert_eq!(
            decode_body(DISPLAY_INVENTORY_BUTTONS_TYPE, &bytes).unwrap(),
            Some(InventoryMessage::Display(display))
        );
    }

    #[test]
    fn inventory_matches_golden_bytes() {
        let button = InventoryButton {
            inventory_type: InventoryType::Player as i32,
            r#box: InventoryButtonBox::Left as i32,
            ..Default::default()
        };
        assert_eq!(encode_inventory_button(&button), vec![0x10, 0x01, 0x18, 0x01]);
    }

    #[test]
    fn inventory_empty_message_uses_defaults() {
        assert_eq!(decode_inventory_button(&[]).unwrap(), InventoryButton::default());
        assert!(encode_display_inventory_buttons(&DisplayInventoryButtons::default()).is_empty());
        assert_eq!(
            decode_body(RESET_INVENTORY_BUTTONS_TYPE, &[]).unwrap(),
            Some(InventoryMessage::Reset)
        );
    }

    #[test]
    fn inventory_rejects_malformed_input() {
        assert_eq!(
            decode_inventory_button(&[0x08, 0x01]),
            Err(ApolloError::WrongWireType { field: 1, expected: 2, got: 0 })
        );
        assert_eq!(
            decode_display_inventory_buttons(&[0x0a, 0x02, 0x08]),
            Err(ApolloError::Truncated)
        );
        assert_eq!(decode_body(RESET_INVENTORY_BUTTONS_TYPE, &[0x08]), Err(ApolloError::Truncated));
    }
}
