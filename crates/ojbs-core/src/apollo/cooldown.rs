//! `lunarclient.apollo.cooldown.v1` — cooldown HUD entries.
//!
//! `DisplayCooldownMessage`: 1 `name`, 2 `duration` (`google.protobuf.Duration`),
//! 3 `icon` (`common.v1.Icon`), 4 `style` (`CooldownStyle`).
//! `CooldownStyle`: 1..4 `Color` fields. `RemoveCooldownMessage`: 1 `name`.
//! `ResetCooldownsMessage`: empty.

use serde::{Deserialize, Serialize};

use super::common::{
    color_text, decode_duration, decode_icon, encode_duration, encode_icon, put_color_field,
    read_color, Duration, Icon,
};
use super::wire::{guard_len, read_message};
use super::{
    decode_name_message, encode_name_message, expect_wire, put_message, put_string,
    validate_empty_message, ApolloError, Reader,
};

pub const DISPLAY_COOLDOWN_TYPE: &str = "lunarclient.apollo.cooldown.v1.DisplayCooldownMessage";
pub const REMOVE_COOLDOWN_TYPE: &str = "lunarclient.apollo.cooldown.v1.RemoveCooldownMessage";
pub const RESET_COOLDOWNS_TYPE: &str = "lunarclient.apollo.cooldown.v1.ResetCooldownsMessage";

/// `lunarclient.apollo.cooldown.v1.CooldownStyle`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct CooldownStyle {
    pub circle_start_color: Option<u32>,
    pub circle_end_color: Option<u32>,
    pub circle_edge_color: Option<u32>,
    pub text_color: Option<u32>,
}

pub fn decode_cooldown_style(bytes: &[u8]) -> Result<CooldownStyle, ApolloError> {
    guard_len(bytes)?;
    let mut out = CooldownStyle::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => out.circle_start_color = Some(read_color(&mut r, field, wire)?),
            2 => out.circle_end_color = Some(read_color(&mut r, field, wire)?),
            3 => out.circle_edge_color = Some(read_color(&mut r, field, wire)?),
            4 => out.text_color = Some(read_color(&mut r, field, wire)?),
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_cooldown_style(style: &CooldownStyle) -> Vec<u8> {
    let mut out = Vec::new();
    if let Some(color) = style.circle_start_color {
        put_color_field(&mut out, 1, color);
    }
    if let Some(color) = style.circle_end_color {
        put_color_field(&mut out, 2, color);
    }
    if let Some(color) = style.circle_edge_color {
        put_color_field(&mut out, 3, color);
    }
    if let Some(color) = style.text_color {
        put_color_field(&mut out, 4, color);
    }
    out
}

/// `lunarclient.apollo.cooldown.v1.DisplayCooldownMessage`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct DisplayCooldown {
    pub name: String,
    pub duration: Option<Duration>,
    pub icon: Option<Icon>,
    pub style: Option<CooldownStyle>,
}

pub fn decode_display_cooldown(bytes: &[u8]) -> Result<DisplayCooldown, ApolloError> {
    guard_len(bytes)?;
    let mut out = DisplayCooldown::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                expect_wire(field, wire, 2)?;
                out.name = r.string()?;
            }
            2 => {
                let body = read_message(&mut r, field, wire)?;
                out.duration = Some(decode_duration(body)?);
            }
            3 => {
                let body = read_message(&mut r, field, wire)?;
                out.icon = Some(decode_icon(body)?);
            }
            4 => {
                let body = read_message(&mut r, field, wire)?;
                out.style = Some(decode_cooldown_style(body)?);
            }
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_display_cooldown(msg: &DisplayCooldown) -> Vec<u8> {
    let mut out = Vec::new();
    put_string(&mut out, 1, &msg.name);
    if let Some(duration) = &msg.duration {
        put_message(&mut out, 2, &encode_duration(duration));
    }
    if let Some(icon) = &msg.icon {
        put_message(&mut out, 3, &encode_icon(icon));
    }
    if let Some(style) = &msg.style {
        put_message(&mut out, 4, &encode_cooldown_style(style));
    }
    out
}

/// Decoded `lunarclient.apollo.cooldown.v1` message.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CooldownMessage {
    Display(DisplayCooldown),
    Remove(String),
    Reset,
}

pub fn type_name(msg: &CooldownMessage) -> &'static str {
    match msg {
        CooldownMessage::Display(_) => DISPLAY_COOLDOWN_TYPE,
        CooldownMessage::Remove(_) => REMOVE_COOLDOWN_TYPE,
        CooldownMessage::Reset => RESET_COOLDOWNS_TYPE,
    }
}

pub fn summary(msg: &CooldownMessage) -> String {
    match msg {
        CooldownMessage::Display(m) => {
            let duration = m
                .duration
                .map(|d| format!("{}s+{}ns", d.seconds, d.nanos))
                .unwrap_or_else(|| "none".to_string());
            let style = m
                .style
                .as_ref()
                .map(|s| {
                    format!(
                        "start={} end={} edge={} text={}",
                        color_text(s.circle_start_color),
                        color_text(s.circle_end_color),
                        color_text(s.circle_edge_color),
                        color_text(s.text_color)
                    )
                })
                .unwrap_or_else(|| "none".to_string());
            format!(
                "cooldown display name=\"{}\" duration={} icon={} style={}",
                m.name,
                duration,
                m.icon.is_some(),
                style
            )
        }
        CooldownMessage::Remove(name) => format!("cooldown remove name=\"{name}\""),
        CooldownMessage::Reset => "cooldown reset".to_string(),
    }
}

pub fn decode_body(name: &str, body: &[u8]) -> Result<Option<CooldownMessage>, ApolloError> {
    let msg = match name {
        DISPLAY_COOLDOWN_TYPE => CooldownMessage::Display(decode_display_cooldown(body)?),
        REMOVE_COOLDOWN_TYPE => {
            guard_len(body)?;
            CooldownMessage::Remove(decode_name_message(body)?)
        }
        RESET_COOLDOWNS_TYPE => {
            guard_len(body)?;
            validate_empty_message(body)?;
            CooldownMessage::Reset
        }
        _ => return Ok(None),
    };
    Ok(Some(msg))
}

pub fn encode_body(msg: &CooldownMessage) -> (&'static str, Vec<u8>) {
    match msg {
        CooldownMessage::Display(m) => (DISPLAY_COOLDOWN_TYPE, encode_display_cooldown(m)),
        CooldownMessage::Remove(name) => (REMOVE_COOLDOWN_TYPE, encode_name_message(name)),
        CooldownMessage::Reset => (RESET_COOLDOWNS_TYPE, Vec::new()),
    }
}
