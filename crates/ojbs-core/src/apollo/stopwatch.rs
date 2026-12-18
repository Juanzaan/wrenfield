//! `lunarclient.apollo.stopwatch.v1` — stopwatch and timer HUD widgets.
//!
//! `AddStopwatchMessage`: 1 `id`, 2 `name`, 3 `reset_on_start`, 4 `prevent_modification`,
//! 5 `hide_when_stopped`, 6 `display_format`, 7 `text_color` (`common.v1.Color`),
//! 8 `hud_position` (`hud.v1.HudPosition`).
//! `RemoveStopwatchMessage` / `StartStopwatchMessage` / `StopStopwatchMessage` /
//! `ResetStopwatchMessage`: 1 `id`. `ResetStopwatchesMessage`: empty.
//! `AddTimerMessage`: 1 `id`, 2 `name`, 3 `duration` (`google.protobuf.Duration`),
//! 4 `loop`, 5 `prevent_modification`, 6 `in_game_notification`, 7 `hide_when_stopped`,
//! 8 `display_format`, 9 `title_text_adventure_json_lines`, 10 `text_color`,
//! 11 `hud_position`. `RemoveTimerMessage` / `StartTimerMessage` / `StopTimerMessage` /
//! `ResetTimerMessage`: 1 `id`. `ResetTimersMessage`: empty.

use serde::{Deserialize, Serialize};

use super::common::{decode_duration, encode_duration, put_color_field, read_color, Duration};
use super::hud::{decode_hud_position, encode_hud_position, HudPosition};
use super::wire::{guard_len, read_message};
use super::{
    expect_wire, put_bool, put_message, put_string, validate_empty_message, ApolloError, Reader,
};

pub const ADD_STOPWATCH_TYPE: &str = "lunarclient.apollo.stopwatch.v1.AddStopwatchMessage";
pub const REMOVE_STOPWATCH_TYPE: &str =
    "lunarclient.apollo.stopwatch.v1.RemoveStopwatchMessage";
pub const START_STOPWATCH_TYPE: &str = "lunarclient.apollo.stopwatch.v1.StartStopwatchMessage";
pub const STOP_STOPWATCH_TYPE: &str = "lunarclient.apollo.stopwatch.v1.StopStopwatchMessage";
pub const RESET_STOPWATCH_TYPE: &str = "lunarclient.apollo.stopwatch.v1.ResetStopwatchMessage";
pub const RESET_STOPWATCHES_TYPE: &str =
    "lunarclient.apollo.stopwatch.v1.ResetStopwatchesMessage";
pub const ADD_TIMER_TYPE: &str = "lunarclient.apollo.stopwatch.v1.AddTimerMessage";
pub const REMOVE_TIMER_TYPE: &str = "lunarclient.apollo.stopwatch.v1.RemoveTimerMessage";
pub const START_TIMER_TYPE: &str = "lunarclient.apollo.stopwatch.v1.StartTimerMessage";
pub const STOP_TIMER_TYPE: &str = "lunarclient.apollo.stopwatch.v1.StopTimerMessage";
pub const RESET_TIMER_TYPE: &str = "lunarclient.apollo.stopwatch.v1.ResetTimerMessage";
pub const RESET_TIMERS_TYPE: &str = "lunarclient.apollo.stopwatch.v1.ResetTimersMessage";

/// `lunarclient.apollo.stopwatch.v1.AddStopwatchMessage`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct AddStopwatch {
    pub id: String,
    pub name: String,
    pub reset_on_start: bool,
    pub prevent_modification: bool,
    pub hide_when_stopped: bool,
    pub display_format: String,
    pub text_color: Option<u32>,
    pub hud_position: Option<HudPosition>,
}

pub fn decode_add_stopwatch(bytes: &[u8]) -> Result<AddStopwatch, ApolloError> {
    guard_len(bytes)?;
    let mut out = AddStopwatch::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                expect_wire(field, wire, 2)?;
                out.id = r.string()?;
            }
            2 => {
                expect_wire(field, wire, 2)?;
                out.name = r.string()?;
            }
            3 => {
                expect_wire(field, wire, 0)?;
                out.reset_on_start = r.varint()? != 0;
            }
            4 => {
                expect_wire(field, wire, 0)?;
                out.prevent_modification = r.varint()? != 0;
            }
            5 => {
                expect_wire(field, wire, 0)?;
                out.hide_when_stopped = r.varint()? != 0;
            }
            6 => {
                expect_wire(field, wire, 2)?;
                out.display_format = r.string()?;
            }
            7 => out.text_color = Some(read_color(&mut r, field, wire)?),
            8 => {
                let body = read_message(&mut r, field, wire)?;
                out.hud_position = Some(decode_hud_position(body)?);
            }
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_add_stopwatch(msg: &AddStopwatch) -> Vec<u8> {
    let mut out = Vec::new();
    put_string(&mut out, 1, &msg.id);
    put_string(&mut out, 2, &msg.name);
    put_bool(&mut out, 3, msg.reset_on_start);
    put_bool(&mut out, 4, msg.prevent_modification);
    put_bool(&mut out, 5, msg.hide_when_stopped);
    put_string(&mut out, 6, &msg.display_format);
    if let Some(color) = msg.text_color {
        put_color_field(&mut out, 7, color);
    }
    if let Some(position) = &msg.hud_position {
        put_message(&mut out, 8, &encode_hud_position(position));
    }
    out
}

/// `lunarclient.apollo.stopwatch.v1.AddTimerMessage`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct AddTimer {
    pub id: String,
    pub name: String,
    pub duration: Option<Duration>,
    pub r#loop: bool,
    pub prevent_modification: bool,
    pub in_game_notification: bool,
    pub hide_when_stopped: bool,
    pub display_format: String,
    pub title_text_adventure_json_lines: String,
    pub text_color: Option<u32>,
    pub hud_position: Option<HudPosition>,
}

pub fn decode_add_timer(bytes: &[u8]) -> Result<AddTimer, ApolloError> {
    guard_len(bytes)?;
    let mut out = AddTimer::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                expect_wire(field, wire, 2)?;
                out.id = r.string()?;
            }
            2 => {
                expect_wire(field, wire, 2)?;
                out.name = r.string()?;
            }
            3 => {
                let body = read_message(&mut r, field, wire)?;
                out.duration = Some(decode_duration(body)?);
            }
            4 => {
                expect_wire(field, wire, 0)?;
                out.r#loop = r.varint()? != 0;
            }
            5 => {
                expect_wire(field, wire, 0)?;
                out.prevent_modification = r.varint()? != 0;
            }
            6 => {
                expect_wire(field, wire, 0)?;
                out.in_game_notification = r.varint()? != 0;
            }
            7 => {
                expect_wire(field, wire, 0)?;
                out.hide_when_stopped = r.varint()? != 0;
            }
            8 => {
                expect_wire(field, wire, 2)?;
                out.display_format = r.string()?;
            }
            9 => {
                expect_wire(field, wire, 2)?;
                out.title_text_adventure_json_lines = r.string()?;
            }
            10 => out.text_color = Some(read_color(&mut r, field, wire)?),
            11 => {
                let body = read_message(&mut r, field, wire)?;
                out.hud_position = Some(decode_hud_position(body)?);
            }
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_add_timer(msg: &AddTimer) -> Vec<u8> {
    let mut out = Vec::new();
    put_string(&mut out, 1, &msg.id);
    put_string(&mut out, 2, &msg.name);
    if let Some(duration) = &msg.duration {
        put_message(&mut out, 3, &encode_duration(duration));
    }
    put_bool(&mut out, 4, msg.r#loop);
    put_bool(&mut out, 5, msg.prevent_modification);
    put_bool(&mut out, 6, msg.in_game_notification);
    put_bool(&mut out, 7, msg.hide_when_stopped);
    put_string(&mut out, 8, &msg.display_format);
    put_string(&mut out, 9, &msg.title_text_adventure_json_lines);
    if let Some(color) = msg.text_color {
        put_color_field(&mut out, 10, color);
    }
    if let Some(position) = &msg.hud_position {
        put_message(&mut out, 11, &encode_hud_position(position));
    }
    out
}

/// One `id`-only stopwatch/timer control message (`Remove`, `Start`, `Stop`, `Reset`).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct StopwatchId {
    pub id: String,
}

pub fn decode_stopwatch_id(bytes: &[u8]) -> Result<StopwatchId, ApolloError> {
    guard_len(bytes)?;
    let mut out = StopwatchId::default();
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

pub fn encode_stopwatch_id(msg: &StopwatchId) -> Vec<u8> {
    let mut out = Vec::new();
    put_string(&mut out, 1, &msg.id);
    out
}

/// Decoded `lunarclient.apollo.stopwatch.v1` message.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum StopwatchMessage {
    AddStopwatch(AddStopwatch),
    RemoveStopwatch(StopwatchId),
    StartStopwatch(StopwatchId),
    StopStopwatch(StopwatchId),
    ResetStopwatch(StopwatchId),
    ResetStopwatches,
    AddTimer(AddTimer),
    RemoveTimer(StopwatchId),
    StartTimer(StopwatchId),
    StopTimer(StopwatchId),
    ResetTimer(StopwatchId),
    ResetTimers,
}

pub fn type_name(msg: &StopwatchMessage) -> &'static str {
    match msg {
        StopwatchMessage::AddStopwatch(_) => ADD_STOPWATCH_TYPE,
        StopwatchMessage::RemoveStopwatch(_) => REMOVE_STOPWATCH_TYPE,
        StopwatchMessage::StartStopwatch(_) => START_STOPWATCH_TYPE,
        StopwatchMessage::StopStopwatch(_) => STOP_STOPWATCH_TYPE,
        StopwatchMessage::ResetStopwatch(_) => RESET_STOPWATCH_TYPE,
        StopwatchMessage::ResetStopwatches => RESET_STOPWATCHES_TYPE,
        StopwatchMessage::AddTimer(_) => ADD_TIMER_TYPE,
        StopwatchMessage::RemoveTimer(_) => REMOVE_TIMER_TYPE,
        StopwatchMessage::StartTimer(_) => START_TIMER_TYPE,
        StopwatchMessage::StopTimer(_) => STOP_TIMER_TYPE,
        StopwatchMessage::ResetTimer(_) => RESET_TIMER_TYPE,
        StopwatchMessage::ResetTimers => RESET_TIMERS_TYPE,
    }
}

pub fn summary(msg: &StopwatchMessage) -> String {
    match msg {
        StopwatchMessage::AddStopwatch(m) => {
            format!("stopwatch add id=\"{}\" name=\"{}\"", m.id, m.name)
        }
        StopwatchMessage::RemoveStopwatch(m) => format!("stopwatch remove id=\"{}\"", m.id),
        StopwatchMessage::StartStopwatch(m) => format!("stopwatch start id=\"{}\"", m.id),
        StopwatchMessage::StopStopwatch(m) => format!("stopwatch stop id=\"{}\"", m.id),
        StopwatchMessage::ResetStopwatch(m) => format!("stopwatch reset id=\"{}\"", m.id),
        StopwatchMessage::ResetStopwatches => "stopwatch reset all".to_string(),
        StopwatchMessage::AddTimer(m) => {
            format!("timer add id=\"{}\" name=\"{}\" loop={}", m.id, m.name, m.r#loop)
        }
        StopwatchMessage::RemoveTimer(m) => format!("timer remove id=\"{}\"", m.id),
        StopwatchMessage::StartTimer(m) => format!("timer start id=\"{}\"", m.id),
        StopwatchMessage::StopTimer(m) => format!("timer stop id=\"{}\"", m.id),
        StopwatchMessage::ResetTimer(m) => format!("timer reset id=\"{}\"", m.id),
        StopwatchMessage::ResetTimers => "timer reset all".to_string(),
    }
}

pub fn decode_body(name: &str, body: &[u8]) -> Result<Option<StopwatchMessage>, ApolloError> {
    let msg = match name {
        ADD_STOPWATCH_TYPE => StopwatchMessage::AddStopwatch(decode_add_stopwatch(body)?),
        REMOVE_STOPWATCH_TYPE => StopwatchMessage::RemoveStopwatch(decode_stopwatch_id(body)?),
        START_STOPWATCH_TYPE => StopwatchMessage::StartStopwatch(decode_stopwatch_id(body)?),
        STOP_STOPWATCH_TYPE => StopwatchMessage::StopStopwatch(decode_stopwatch_id(body)?),
        RESET_STOPWATCH_TYPE => StopwatchMessage::ResetStopwatch(decode_stopwatch_id(body)?),
        RESET_STOPWATCHES_TYPE => {
            guard_len(body)?;
            validate_empty_message(body)?;
            StopwatchMessage::ResetStopwatches
        }
        ADD_TIMER_TYPE => StopwatchMessage::AddTimer(decode_add_timer(body)?),
        REMOVE_TIMER_TYPE => StopwatchMessage::RemoveTimer(decode_stopwatch_id(body)?),
        START_TIMER_TYPE => StopwatchMessage::StartTimer(decode_stopwatch_id(body)?),
        STOP_TIMER_TYPE => StopwatchMessage::StopTimer(decode_stopwatch_id(body)?),
        RESET_TIMER_TYPE => StopwatchMessage::ResetTimer(decode_stopwatch_id(body)?),
        RESET_TIMERS_TYPE => {
            guard_len(body)?;
            validate_empty_message(body)?;
            StopwatchMessage::ResetTimers
        }
        _ => return Ok(None),
    };
    Ok(Some(msg))
}

pub fn encode_body(msg: &StopwatchMessage) -> (&'static str, Vec<u8>) {
    match msg {
        StopwatchMessage::AddStopwatch(m) => (ADD_STOPWATCH_TYPE, encode_add_stopwatch(m)),
        StopwatchMessage::RemoveStopwatch(m) => (REMOVE_STOPWATCH_TYPE, encode_stopwatch_id(m)),
        StopwatchMessage::StartStopwatch(m) => (START_STOPWATCH_TYPE, encode_stopwatch_id(m)),
        StopwatchMessage::StopStopwatch(m) => (STOP_STOPWATCH_TYPE, encode_stopwatch_id(m)),
        StopwatchMessage::ResetStopwatch(m) => (RESET_STOPWATCH_TYPE, encode_stopwatch_id(m)),
        StopwatchMessage::ResetStopwatches => (RESET_STOPWATCHES_TYPE, Vec::new()),
        StopwatchMessage::AddTimer(m) => (ADD_TIMER_TYPE, encode_add_timer(m)),
        StopwatchMessage::RemoveTimer(m) => (REMOVE_TIMER_TYPE, encode_stopwatch_id(m)),
        StopwatchMessage::StartTimer(m) => (START_TIMER_TYPE, encode_stopwatch_id(m)),
        StopwatchMessage::StopTimer(m) => (STOP_TIMER_TYPE, encode_stopwatch_id(m)),
        StopwatchMessage::ResetTimer(m) => (RESET_TIMER_TYPE, encode_stopwatch_id(m)),
        StopwatchMessage::ResetTimers => (RESET_TIMERS_TYPE, Vec::new()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_stopwatch() -> AddStopwatch {
        AddStopwatch {
            id: "sw".to_string(),
            name: "Sprint".to_string(),
            reset_on_start: true,
            prevent_modification: true,
            hide_when_stopped: true,
            display_format: "%s".to_string(),
            text_color: Some(0xff00_ff00),
            hud_position: Some(HudPosition { x: 4.0, y: 8.0 }),
        }
    }

    fn sample_timer() -> AddTimer {
        AddTimer {
            id: "t".to_string(),
            name: "Grace".to_string(),
            duration: Some(Duration::from_seconds(600)),
            r#loop: true,
            prevent_modification: false,
            in_game_notification: true,
            hide_when_stopped: true,
            display_format: "mm:ss".to_string(),
            title_text_adventure_json_lines: "{\"text\":\"Grace\"}".to_string(),
            text_color: Some(0xffff_0000),
            hud_position: Some(HudPosition { x: 1.0, y: 2.0 }),
        }
    }

    #[test]
    fn stopwatch_messages_round_trip() {
        let stopwatch = sample_stopwatch();
        let bytes = encode_add_stopwatch(&stopwatch);
        assert_eq!(decode_add_stopwatch(&bytes).unwrap(), stopwatch);
        assert_eq!(encode_add_stopwatch(&decode_add_stopwatch(&bytes).unwrap()), bytes);

        let timer = sample_timer();
        let bytes = encode_add_timer(&timer);
        assert_eq!(decode_add_timer(&bytes).unwrap(), timer);

        for message in [
            StopwatchMessage::AddStopwatch(stopwatch),
            StopwatchMessage::StartStopwatch(StopwatchId { id: "sw".to_string() }),
            StopwatchMessage::ResetTimers,
        ] {
            let (name, bytes) = encode_body(&message);
            assert_eq!(decode_body(name, &bytes).unwrap(), Some(message));
        }
    }

    #[test]
    fn stopwatch_matches_golden_bytes() {
        let msg = StopwatchId { id: "x".to_string() };
        assert_eq!(encode_stopwatch_id(&msg), vec![0x0a, 0x01, b'x']);
        let timer = AddTimer {
            r#loop: true,
            ..Default::default()
        };
        assert_eq!(encode_add_timer(&timer), vec![0x20, 0x01], "field 4 loop");
    }

    #[test]
    fn stopwatch_empty_message_uses_defaults() {
        assert_eq!(decode_add_stopwatch(&[]).unwrap(), AddStopwatch::default());
        assert!(encode_add_timer(&AddTimer::default()).is_empty());
        assert_eq!(
            decode_body(RESET_STOPWATCHES_TYPE, &[]).unwrap(),
            Some(StopwatchMessage::ResetStopwatches)
        );
    }

    #[test]
    fn stopwatch_rejects_malformed_input() {
        assert_eq!(
            decode_add_stopwatch(&[0x08, 0x01]),
            Err(ApolloError::WrongWireType { field: 1, expected: 2, got: 0 })
        );
        assert_eq!(decode_stopwatch_id(&[0x0a, 0x02, b'x']), Err(ApolloError::Truncated));
        assert_eq!(decode_body(RESET_TIMERS_TYPE, &[0x08]), Err(ApolloError::Truncated));
    }
}
