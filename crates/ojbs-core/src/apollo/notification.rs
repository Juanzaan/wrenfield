//! `lunarclient.apollo.notification.v1` — HUD notifications.
//!
//! `DisplayNotificationMessage`: 1 `title` (deprecated), 2 `description` (deprecated),
//! 3 `resource_location` (deprecated), 4 `display_time` (`Duration`),
//! 5 `title_adventure_json_lines`, 6 `description_adventure_json_lines`, 7 `icon` (`Icon`).
//! `ResetNotificationsMessage`: empty.

use serde::{Deserialize, Serialize};

use super::common::{decode_duration, decode_icon, encode_duration, encode_icon, Duration, Icon};
use super::wire::{guard_len, read_message};
use super::{expect_wire, put_message, put_string, validate_empty_message, ApolloError, Reader};

pub const DISPLAY_NOTIFICATION_TYPE: &str =
    "lunarclient.apollo.notification.v1.DisplayNotificationMessage";
pub const RESET_NOTIFICATIONS_TYPE: &str =
    "lunarclient.apollo.notification.v1.ResetNotificationsMessage";

/// `lunarclient.apollo.notification.v1.DisplayNotificationMessage`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct DisplayNotification {
    pub title: String,
    pub description: String,
    pub resource_location: String,
    pub display_time: Option<Duration>,
    pub title_adventure_json_lines: String,
    pub description_adventure_json_lines: String,
    pub icon: Option<Icon>,
}

pub fn decode_display_notification(bytes: &[u8]) -> Result<DisplayNotification, ApolloError> {
    guard_len(bytes)?;
    let mut out = DisplayNotification::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                expect_wire(field, wire, 2)?;
                out.title = r.string()?;
            }
            2 => {
                expect_wire(field, wire, 2)?;
                out.description = r.string()?;
            }
            3 => {
                expect_wire(field, wire, 2)?;
                out.resource_location = r.string()?;
            }
            4 => {
                let body = read_message(&mut r, field, wire)?;
                out.display_time = Some(decode_duration(body)?);
            }
            5 => {
                expect_wire(field, wire, 2)?;
                out.title_adventure_json_lines = r.string()?;
            }
            6 => {
                expect_wire(field, wire, 2)?;
                out.description_adventure_json_lines = r.string()?;
            }
            7 => {
                let body = read_message(&mut r, field, wire)?;
                out.icon = Some(decode_icon(body)?);
            }
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_display_notification(msg: &DisplayNotification) -> Vec<u8> {
    let mut out = Vec::new();
    put_string(&mut out, 1, &msg.title);
    put_string(&mut out, 2, &msg.description);
    put_string(&mut out, 3, &msg.resource_location);
    if let Some(duration) = &msg.display_time {
        put_message(&mut out, 4, &encode_duration(duration));
    }
    put_string(&mut out, 5, &msg.title_adventure_json_lines);
    put_string(&mut out, 6, &msg.description_adventure_json_lines);
    if let Some(icon) = &msg.icon {
        put_message(&mut out, 7, &encode_icon(icon));
    }
    out
}

/// Decoded `lunarclient.apollo.notification.v1` message.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum NotificationMessage {
    Display(DisplayNotification),
    Reset,
}

pub fn type_name(msg: &NotificationMessage) -> &'static str {
    match msg {
        NotificationMessage::Display(_) => DISPLAY_NOTIFICATION_TYPE,
        NotificationMessage::Reset => RESET_NOTIFICATIONS_TYPE,
    }
}

pub fn summary(msg: &NotificationMessage) -> String {
    match msg {
        NotificationMessage::Display(m) => {
            let ms = m.display_time.map(|d| d.as_millis()).unwrap_or(0);
            format!(
                "notification display title=\"{}\" resource=\"{}\" display_ms={} icon={}",
                m.title,
                m.resource_location,
                ms,
                m.icon.is_some()
            )
        }
        NotificationMessage::Reset => "notification reset".to_string(),
    }
}

pub fn decode_body(name: &str, body: &[u8]) -> Result<Option<NotificationMessage>, ApolloError> {
    let msg = match name {
        DISPLAY_NOTIFICATION_TYPE => {
            NotificationMessage::Display(decode_display_notification(body)?)
        }
        RESET_NOTIFICATIONS_TYPE => {
            guard_len(body)?;
            validate_empty_message(body)?;
            NotificationMessage::Reset
        }
        _ => return Ok(None),
    };
    Ok(Some(msg))
}

pub fn encode_body(msg: &NotificationMessage) -> (&'static str, Vec<u8>) {
    match msg {
        NotificationMessage::Display(m) => {
            (DISPLAY_NOTIFICATION_TYPE, encode_display_notification(m))
        }
        NotificationMessage::Reset => (RESET_NOTIFICATIONS_TYPE, Vec::new()),
    }
}
