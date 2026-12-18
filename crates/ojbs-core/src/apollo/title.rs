//! `lunarclient.apollo.title.v1` — title / subtitle overlays.
//!
//! `DisplayTitleMessage`: 1 `title_type` (enum `TitleType`), 2 `message` (`Component`,
//! deprecated), 3 `scale` (float), 4 `fade_in_time`, 5 `display_time`, 6 `fade_out_time`
//! (`Duration`), 7 `adventure_json_message`, 8 `interpolation_scale`, 9 `interpolation_rate`.
//! `ResetTitlesMessage`: empty.

use serde::{Deserialize, Serialize};

use super::common::{
    decode_component, decode_duration, encode_component, encode_duration, Component, Duration,
};
use super::wire::{guard_len, read_message};
use super::{
    expect_wire, put_float, put_int32, put_message, put_string, validate_empty_message,
    ApolloError, Reader,
};

pub const DISPLAY_TITLE_TYPE: &str = "lunarclient.apollo.title.v1.DisplayTitleMessage";
pub const RESET_TITLES_TYPE: &str = "lunarclient.apollo.title.v1.ResetTitlesMessage";

/// `lunarclient.apollo.title.v1.TitleType` numeric values. `DisplayTitle.title_type` stores
/// the raw `i32` so unknown enum values survive a round trip.
#[repr(i32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TitleType {
    Unspecified = 0,
    Title = 1,
    Subtitle = 2,
}

/// `lunarclient.apollo.title.v1.DisplayTitleMessage`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct DisplayTitle {
    pub title_type: i32,
    pub message: Option<Component>,
    pub scale: f32,
    pub fade_in_time: Option<Duration>,
    pub display_time: Option<Duration>,
    pub fade_out_time: Option<Duration>,
    pub adventure_json_message: String,
    pub interpolation_scale: f32,
    pub interpolation_rate: f32,
}

pub fn decode_display_title(bytes: &[u8]) -> Result<DisplayTitle, ApolloError> {
    guard_len(bytes)?;
    let mut out = DisplayTitle::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                expect_wire(field, wire, 0)?;
                out.title_type = r.int32()?;
            }
            2 => {
                let body = read_message(&mut r, field, wire)?;
                out.message = Some(decode_component(body)?);
            }
            3 => {
                expect_wire(field, wire, 5)?;
                out.scale = r.float()?;
            }
            4 => {
                let body = read_message(&mut r, field, wire)?;
                out.fade_in_time = Some(decode_duration(body)?);
            }
            5 => {
                let body = read_message(&mut r, field, wire)?;
                out.display_time = Some(decode_duration(body)?);
            }
            6 => {
                let body = read_message(&mut r, field, wire)?;
                out.fade_out_time = Some(decode_duration(body)?);
            }
            7 => {
                expect_wire(field, wire, 2)?;
                out.adventure_json_message = r.string()?;
            }
            8 => {
                expect_wire(field, wire, 5)?;
                out.interpolation_scale = r.float()?;
            }
            9 => {
                expect_wire(field, wire, 5)?;
                out.interpolation_rate = r.float()?;
            }
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_display_title(msg: &DisplayTitle) -> Vec<u8> {
    let mut out = Vec::new();
    if msg.title_type != 0 {
        put_int32(&mut out, 1, msg.title_type);
    }
    if let Some(message) = &msg.message {
        put_message(&mut out, 2, &encode_component(message));
    }
    put_float(&mut out, 3, msg.scale);
    if let Some(duration) = &msg.fade_in_time {
        put_message(&mut out, 4, &encode_duration(duration));
    }
    if let Some(duration) = &msg.display_time {
        put_message(&mut out, 5, &encode_duration(duration));
    }
    if let Some(duration) = &msg.fade_out_time {
        put_message(&mut out, 6, &encode_duration(duration));
    }
    put_string(&mut out, 7, &msg.adventure_json_message);
    put_float(&mut out, 8, msg.interpolation_scale);
    put_float(&mut out, 9, msg.interpolation_rate);
    out
}

/// Decoded `lunarclient.apollo.title.v1` message.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TitleMessage {
    Display(DisplayTitle),
    Reset,
}

pub fn type_name(msg: &TitleMessage) -> &'static str {
    match msg {
        TitleMessage::Display(_) => DISPLAY_TITLE_TYPE,
        TitleMessage::Reset => RESET_TITLES_TYPE,
    }
}

pub fn summary(msg: &TitleMessage) -> String {
    match msg {
        TitleMessage::Display(m) => {
            let kind = match m.title_type {
                x if x == TitleType::Title as i32 => "title",
                x if x == TitleType::Subtitle as i32 => "subtitle",
                x if x == TitleType::Unspecified as i32 => "unspecified",
                _ => "unknown",
            };
            format!(
                "title display type={}({}) scale={} adventure_json=\"{}\"",
                kind, m.title_type, m.scale, m.adventure_json_message
            )
        }
        TitleMessage::Reset => "title reset".to_string(),
    }
}

pub fn decode_body(name: &str, body: &[u8]) -> Result<Option<TitleMessage>, ApolloError> {
    let msg = match name {
        DISPLAY_TITLE_TYPE => TitleMessage::Display(decode_display_title(body)?),
        RESET_TITLES_TYPE => {
            guard_len(body)?;
            validate_empty_message(body)?;
            TitleMessage::Reset
        }
        _ => return Ok(None),
    };
    Ok(Some(msg))
}

pub fn encode_body(msg: &TitleMessage) -> (&'static str, Vec<u8>) {
    match msg {
        TitleMessage::Display(m) => (DISPLAY_TITLE_TYPE, encode_display_title(m)),
        TitleMessage::Reset => (RESET_TITLES_TYPE, Vec::new()),
    }
}
