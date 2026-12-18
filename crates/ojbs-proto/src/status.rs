//! Server list ping: the 1.8.9 status handshake, the JSON response, and the
//! ping/pong round trip that measures latency.
//!
//! The MOTD is parsed tolerantly: `description` may be a plain string, a chat
//! component object, or an array, and missing or mistyped fields fall back to
//! defaults instead of failing the ping. Legacy `§` formatting codes are stripped
//! from the plain-text rendering.

use std::fmt;
use std::io::{self, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::time::{Duration, Instant};

use serde::Serialize;
use serde_json::Value;

use crate::frame::{read_frame, FrameCodec, FrameError};
use crate::packet::{Direction, NextState, Packet, PacketError, State};

/// The default Minecraft port.
pub const DEFAULT_PORT: u16 = 25565;

/// What a server list ping returned.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StatusInfo {
    pub version_name: String,
    pub protocol: i32,
    pub players_online: i32,
    pub players_max: i32,
    pub description_plain: String,
    pub favicon: Option<String>,
    pub latency_ms: u64,
}

/// Failures from a server list ping.
#[derive(Debug)]
pub enum StatusError {
    Io(io::Error),
    NoAddresses { host: String },
    Frame(FrameError),
    Packet(PacketError),
    Json(serde_json::Error),
    UnexpectedPacket { expected: &'static str, got: String },
    PongMismatch { sent: i64, received: i64 },
}

impl fmt::Display for StatusError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(err) => write!(f, "network error: {err}"),
            Self::NoAddresses { host } => write!(f, "no addresses resolved for {host}"),
            Self::Frame(err) => write!(f, "framing error: {err}"),
            Self::Packet(err) => write!(f, "packet error: {err}"),
            Self::Json(err) => write!(f, "invalid status JSON: {err}"),
            Self::UnexpectedPacket { expected, got } => {
                write!(f, "expected {expected}, got {got}")
            }
            Self::PongMismatch { sent, received } => {
                write!(f, "pong payload mismatch: sent {sent}, received {received}")
            }
        }
    }
}

impl std::error::Error for StatusError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(err) => Some(err),
            Self::Frame(err) => Some(err),
            Self::Packet(err) => Some(err),
            Self::Json(err) => Some(err),
            _ => None,
        }
    }
}

impl From<io::Error> for StatusError {
    fn from(err: io::Error) -> Self {
        Self::Io(err)
    }
}

impl From<FrameError> for StatusError {
    fn from(err: FrameError) -> Self {
        Self::Frame(err)
    }
}

impl From<PacketError> for StatusError {
    fn from(err: PacketError) -> Self {
        Self::Packet(err)
    }
}

impl From<serde_json::Error> for StatusError {
    fn from(err: serde_json::Error) -> Self {
        Self::Json(err)
    }
}

/// Ping `host:port`, returning the server list entry and the measured round trip.
///
/// Connects to the first resolved address that accepts within `timeout`; the same
/// timeout applies to reads and writes.
pub fn ping(host: &str, port: u16, timeout: Duration) -> Result<StatusInfo, StatusError> {
    let addresses = (host, port).to_socket_addrs()?;
    let mut stream = None;
    let mut last_error = None;
    for address in addresses {
        match TcpStream::connect_timeout(&address, timeout) {
            Ok(connected) => {
                stream = Some(connected);
                break;
            }
            Err(err) => last_error = Some(err),
        }
    }
    let mut stream = match (stream, last_error) {
        (Some(stream), _) => stream,
        (None, Some(err)) => return Err(StatusError::Io(err)),
        (None, None) => return Err(StatusError::NoAddresses { host: host.to_string() }),
    };
    stream.set_read_timeout(Some(timeout))?;
    stream.set_write_timeout(Some(timeout))?;

    let codec = FrameCodec::new();
    send(&mut stream, &codec, &Packet::handshake(host, port, NextState::Status))?;
    send(&mut stream, &codec, &Packet::StatusRequest)?;

    let frame = read_frame(&mut stream, &codec)?;
    let response = Packet::decode(State::Status, Direction::Clientbound, frame.id, &frame.payload)?;
    let json = match response {
        Packet::StatusResponse { json } => json,
        other => {
            return Err(StatusError::UnexpectedPacket {
                expected: "status response",
                got: format!("{other:?}"),
            })
        }
    };
    let mut info = parse_status(&json)?;

    let payload = nonce();
    let started = Instant::now();
    send(&mut stream, &codec, &Packet::Ping { payload })?;
    let frame = read_frame(&mut stream, &codec)?;
    let pong = Packet::decode(State::Status, Direction::Clientbound, frame.id, &frame.payload)?;
    match pong {
        Packet::Pong { payload: received } if received == payload => {}
        Packet::Pong { payload: received } => {
            return Err(StatusError::PongMismatch { sent: payload, received })
        }
        other => {
            return Err(StatusError::UnexpectedPacket {
                expected: "pong",
                got: format!("{other:?}"),
            })
        }
    }
    info.latency_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
    Ok(info)
}

fn send(stream: &mut TcpStream, codec: &FrameCodec, packet: &Packet) -> Result<(), StatusError> {
    let raw = packet.encode()?;
    let wire = codec.encode(raw.id, &raw.payload)?;
    stream.write_all(&wire)?;
    Ok(())
}

fn nonce() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|elapsed| elapsed.as_millis() as i64)
        .unwrap_or(0)
}

/// Parse the status JSON. Field shapes are tolerated; only malformed JSON is an error.
pub fn parse_status(json: &str) -> Result<StatusInfo, StatusError> {
    let value: Value = serde_json::from_str(json)?;
    let version = value.get("version");
    let players = value.get("players");
    Ok(StatusInfo {
        version_name: version
            .and_then(|v| v.get("name"))
            .and_then(Value::as_str)
            .unwrap_or("unknown")
            .to_string(),
        protocol: int_field(version, "protocol")
            .map(|value| value.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32)
            .unwrap_or(-1),
        players_online: int_field(players, "online")
            .map(|value| value.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32)
            .unwrap_or(0),
        players_max: int_field(players, "max")
            .map(|value| value.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32)
            .unwrap_or(0),
        description_plain: value
            .get("description")
            .map(motd_plain)
            .unwrap_or_default(),
        favicon: value
            .get("favicon")
            .and_then(Value::as_str)
            .map(str::to_owned),
        latency_ms: 0,
    })
}

fn int_field(parent: Option<&Value>, key: &str) -> Option<i64> {
    parent?.get(key)?.as_i64()
}

/// Flatten a 1.8 chat component into plain text, then strip `§` formatting codes.
pub fn motd_plain(description: &Value) -> String {
    let mut out = String::new();
    flatten_component(description, &mut out);
    strip_format_codes(&out)
}

fn flatten_component(value: &Value, out: &mut String) {
    match value {
        Value::String(text) => out.push_str(text),
        Value::Array(parts) => {
            for part in parts {
                flatten_component(part, out);
            }
        }
        Value::Object(map) => {
            if let Some(text) = map.get("text").and_then(Value::as_str) {
                out.push_str(text);
            }
            if let Some(extra) = map.get("extra") {
                flatten_component(extra, out);
            }
        }
        _ => {}
    }
}

/// Remove legacy `§`-prefixed formatting codes (`§a`, `§l`, `§r`, ...).
pub fn strip_format_codes(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars();
    while let Some(ch) = chars.next() {
        if ch == '§' {
            chars.next();
        } else {
            out.push(ch);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parses_a_full_status_response() {
        let json = r#"{
            "version": {"name": "1.8.9", "protocol": 47},
            "players": {"max": 500, "online": 12},
            "description": "§aWelcome §rto the server",
            "favicon": "data:image/png;base64,AAAA"
        }"#;
        let info = parse_status(json).unwrap();
        assert_eq!(
            info,
            StatusInfo {
                version_name: "1.8.9".into(),
                protocol: 47,
                players_online: 12,
                players_max: 500,
                description_plain: "Welcome to the server".into(),
                favicon: Some("data:image/png;base64,AAAA".into()),
                latency_ms: 0,
            }
        );
    }

    #[test]
    fn motd_as_a_plain_string() {
        assert_eq!(motd_plain(&json!("Hello world")), "Hello world");
        assert_eq!(motd_plain(&json!("§4Red §lBold§r plain")), "Red Bold plain");
    }

    #[test]
    fn motd_as_a_component_object() {
        assert_eq!(
            motd_plain(&json!({"text": "Hello ", "extra": [{"text": "World"}]})),
            "Hello World"
        );
        assert_eq!(
            motd_plain(&json!({"text": "§6Gold", "color": "gold"})),
            "Gold"
        );
        // No text and no extra: empty, not an error.
        assert_eq!(motd_plain(&json!({"color": "red"})), "");
    }

    #[test]
    fn motd_as_an_extra_array_with_nesting() {
        let motd = json!([
            {"text": "A"},
            {"text": "B", "extra": [{"text": "C"}, {"text": "D", "extra": [{"text": "E"}]}]},
            "F"
        ]);
        assert_eq!(motd_plain(&motd), "ABCDEF");
    }

    #[test]
    fn motd_strips_codes_and_keeps_unknown_shapes_empty() {
        assert_eq!(strip_format_codes("§x§y"), "");
        assert_eq!(strip_format_codes("plain §"), "plain ");
        assert_eq!(strip_format_codes("no codes"), "no codes");
        assert_eq!(motd_plain(&json!(42)), "");
        assert_eq!(motd_plain(&Value::Null), "");
    }

    #[test]
    fn missing_and_mistyped_fields_fall_back_to_defaults() {
        let info = parse_status("{}").unwrap();
        assert_eq!(
            info,
            StatusInfo {
                version_name: "unknown".into(),
                protocol: -1,
                players_online: 0,
                players_max: 0,
                description_plain: String::new(),
                favicon: None,
                latency_ms: 0,
            }
        );

        let info = parse_status(r#"{"version": {"name": 7, "protocol": "x"}, "players": {"online": true}, "description": 3, "favicon": 4}"#).unwrap();
        assert_eq!(info.version_name, "unknown");
        assert_eq!(info.protocol, -1);
        assert_eq!(info.players_online, 0);
        assert_eq!(info.description_plain, String::new());
        assert_eq!(info.favicon, None);
    }

    #[test]
    fn invalid_json_is_an_error() {
        assert!(matches!(parse_status("not json"), Err(StatusError::Json(_))));
    }

    #[test]
    fn json_shape_is_camel_case() {
        let info = StatusInfo {
            version_name: "1.8.9".into(),
            protocol: 47,
            players_online: 1,
            players_max: 2,
            description_plain: "hi".into(),
            favicon: None,
            latency_ms: 3,
        };
        let value = serde_json::to_value(&info).unwrap();
        for key in [
            "versionName",
            "protocol",
            "playersOnline",
            "playersMax",
            "descriptionPlain",
            "favicon",
            "latencyMs",
        ] {
            assert!(value.get(key).is_some(), "missing key {key}");
        }
        assert_eq!(value["latencyMs"], 3);
        assert_eq!(value["favicon"], Value::Null);
    }
}
