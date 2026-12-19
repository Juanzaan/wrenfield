//! Convert a raw Minecraft packet log into a capture.
//!
//! A raw log is what a proxy or a socket dump writes: length-prefixed frames
//! back to back, uncompressed, with no direction or state metadata:
//!
//! ```text
//! [VarInt length] [VarInt id] [payload] [VarInt length] [VarInt id] [payload] ...
//! ```
//!
//! The converter walks the frames and rebuilds the state machine from the
//! traffic itself:
//!
//! - the first frame must be a serverbound handshake, whose `next state` field
//!   selects status or login;
//! - status follows request/response/ping/pong by payload shape and step;
//! - login follows login start, encryption request/response, set compression and
//!   login success; login success switches to play;
//! - play resolves direction from the registry: ids defined in one direction
//!   are unambiguous, and the only id defined in both (Keep Alive) alternates
//!   off the previous packet;
//! - a later serverbound handshake starts a new connection, so one log can hold
//!   several sessions.
//!
//! The log is assumed uncompressed (the documented contract). A `Set
//! Compression` packet is recorded and its threshold reported, but frames after
//! it are still read as plain frames - a log captured after compression was
//! enabled has to be inflated before it gets here.
//!
//! Raw logs carry no timestamps, so every converted record is stamped `0`; the
//! record order is the timing.

use std::fmt;

use crate::capture::{CaptureError, CaptureRecord, MAX_CAPTURE_BYTES, MAX_CAPTURE_RECORDS};
use crate::frame::{FrameError, MAX_PACKET_SIZE};
use crate::packet::{Direction, NextState, State, MAX_SERVER_ADDRESS_CHARS, MAX_STRING_CHARS};
use crate::registry;
use crate::varint::{read_varint, Cursor, CursorError};

/// What the converter found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportReport {
    pub records: Vec<CaptureRecord>,
    /// Handshake packets seen: one per connection in the log.
    pub connections: usize,
    pub handshake_packets: usize,
    pub status_packets: usize,
    pub login_packets: usize,
    pub play_packets: usize,
    /// The last `Set Compression` threshold seen, if any.
    pub compression_threshold: Option<i32>,
}

/// Failure while converting a raw log.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImportError {
    Frame(FrameError),
    Capture(CaptureError),
    /// The first frame was not a serverbound handshake.
    ExpectedHandshake { id: i32 },
    /// A packet could not be placed in the current state.
    Unclassified {
        index: usize,
        state: State,
        id: i32,
    },
    /// The log held more than [`MAX_CAPTURE_RECORDS`] frames.
    TooManyRecords { count: usize, max: usize },
    /// The log was larger than [`MAX_CAPTURE_BYTES`].
    TooLarge { len: usize, max: usize },
}

impl fmt::Display for ImportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Frame(err) => write!(f, "frame: {err}"),
            Self::Capture(err) => write!(f, "{err}"),
            Self::ExpectedHandshake { id } => write!(
                f,
                "raw log does not start with a serverbound handshake (first id 0x{id:02X})"
            ),
            Self::Unclassified { index, state, id } => write!(
                f,
                "packet {index} (0x{id:02X}) has no place in the {state:?} state"
            ),
            Self::TooManyRecords { count, max } => {
                write!(f, "raw log of {count} frames exceeds the {max} record cap")
            }
            Self::TooLarge { len, max } => {
                write!(f, "raw log of {len} bytes exceeds the {max} byte cap")
            }
        }
    }
}

impl std::error::Error for ImportError {}

impl From<FrameError> for ImportError {
    fn from(err: FrameError) -> Self {
        Self::Frame(err)
    }
}

impl From<CaptureError> for ImportError {
    fn from(err: CaptureError) -> Self {
        Self::Capture(err)
    }
}

/// Convert a raw packet log into capture records.
pub fn import_raw_log(bytes: &[u8]) -> Result<ImportReport, ImportError> {
    if bytes.len() > MAX_CAPTURE_BYTES {
        return Err(ImportError::TooLarge {
            len: bytes.len(),
            max: MAX_CAPTURE_BYTES,
        });
    }

    let mut detector = Detector::new();
    let mut records = Vec::new();
    let mut offset = 0usize;
    let mut index = 0usize;

    while offset < bytes.len() {
        if records.len() >= MAX_CAPTURE_RECORDS {
            return Err(ImportError::TooManyRecords {
                count: records.len() + 1,
                max: MAX_CAPTURE_RECORDS,
            });
        }
        let (len, header) = read_varint(&bytes[offset..]).map_err(FrameError::VarInt)?;
        if len < 0 {
            return Err(FrameError::NegativeLength(len).into());
        }
        let len = len as usize;
        if len == 0 {
            return Err(FrameError::Empty.into());
        }
        if len > MAX_PACKET_SIZE {
            return Err(FrameError::PacketTooLarge {
                len,
                max: MAX_PACKET_SIZE,
            }
            .into());
        }
        let start = offset.saturating_add(header);
        let end = start.checked_add(len).ok_or(FrameError::Truncated)?;
        if end > bytes.len() {
            return Err(FrameError::Truncated.into());
        }
        let raw = &bytes[start..end];
        let (id, id_len) = read_varint(raw).map_err(FrameError::VarInt)?;
        let payload = &raw[id_len..];

        let (direction, state) = detector.classify(index, id, payload)?;
        records.push(CaptureRecord::new(direction, state, 0, raw.to_vec()));
        detector.after(direction, state, id, payload);
        offset = end;
        index += 1;
    }

    Ok(ImportReport {
        connections: detector.connections,
        handshake_packets: records.iter().filter(|r| r.state == State::Handshake).count(),
        status_packets: records.iter().filter(|r| r.state == State::Status).count(),
        login_packets: records.iter().filter(|r| r.state == State::Login).count(),
        play_packets: records.iter().filter(|r| r.state == State::Play).count(),
        compression_threshold: detector.compression_threshold,
        records,
    })
}

/// Convert and re-emit as capture bytes.
pub fn raw_log_to_capture(bytes: &[u8]) -> Result<Vec<u8>, ImportError> {
    let report = import_raw_log(bytes)?;
    Ok(crate::capture::encode_capture(&report.records)?)
}

struct Detector {
    state: State,
    started: bool,
    last_direction: Option<Direction>,
    last_id: Option<i32>,
    /// 0 = request, 1 = response, 2 = ping, 3 = pong.
    status_step: u8,
    connections: usize,
    compression_threshold: Option<i32>,
}

impl Detector {
    fn new() -> Self {
        Self {
            state: State::Handshake,
            started: false,
            last_direction: None,
            last_id: None,
            status_step: 0,
            connections: 0,
            compression_threshold: None,
        }
    }

    fn classify(
        &mut self,
        index: usize,
        id: i32,
        payload: &[u8],
    ) -> Result<(Direction, State), ImportError> {
        if !self.started {
            let next = parse_handshake(payload).ok_or(ImportError::ExpectedHandshake { id })?;
            if id != 0x00 {
                return Err(ImportError::ExpectedHandshake { id });
            }
            self.started = true;
            self.connections = 1;
            self.state = match next {
                NextState::Status => State::Status,
                NextState::Login => State::Login,
            };
            return Ok((Direction::Serverbound, State::Handshake));
        }

        // A fresh serverbound handshake in any state means the log moved on to
        // the next connection. Keep Alive (0x00) is 4 bytes and cannot parse as
        // a handshake, so the shape check keeps play traffic out.
        if id == 0x00 {
            if let Some(next) = parse_handshake(payload) {
                self.connections += 1;
                self.state = match next {
                    NextState::Status => State::Status,
                    NextState::Login => State::Login,
                };
                self.status_step = 0;
                return Ok((Direction::Serverbound, State::Handshake));
            }
        }

        let state = self.state;
        let direction = match state {
            State::Handshake => {
                return Err(ImportError::Unclassified { index, state, id });
            }
            State::Status => self.classify_status(index, id, payload)?,
            State::Login => self.classify_login(index, id, payload)?,
            State::Play => self.classify_play(index, id, payload)?,
        };
        Ok((direction, state))
    }

    fn classify_status(
        &self,
        index: usize,
        id: i32,
        payload: &[u8],
    ) -> Result<Direction, ImportError> {
        match id {
            0x00 => {
                if payload.is_empty() {
                    Ok(Direction::Serverbound) // Request
                } else if exact_string(payload).is_some() {
                    Ok(Direction::Clientbound) // Response
                } else {
                    Err(ImportError::Unclassified {
                        index,
                        state: State::Status,
                        id,
                    })
                }
            }
            0x01 => {
                if payload.len() != 8 {
                    return Err(ImportError::Unclassified {
                        index,
                        state: State::Status,
                        id,
                    });
                }
                Ok(match self.status_step {
                    0 | 1 | 2 => Direction::Serverbound, // Ping
                    _ => Direction::Clientbound,         // Pong
                })
            }
            _ => Err(ImportError::Unclassified {
                index,
                state: State::Status,
                id,
            }),
        }
    }

    fn classify_login(
        &self,
        index: usize,
        id: i32,
        payload: &[u8],
    ) -> Result<Direction, ImportError> {
        match id {
            0x00 => {
                let text = exact_string(payload).ok_or(ImportError::Unclassified {
                    index,
                    state: State::Login,
                    id,
                })?;
                if text.starts_with('{') {
                    Ok(Direction::Clientbound) // Disconnect
                } else {
                    Ok(Direction::Serverbound) // Login Start
                }
            }
            0x01 => {
                // Encryption Request (clientbound) and Encryption Response
                // (serverbound) alternate. Both are varint-prefixed arrays, so
                // the shape is a tie-break, not a proof.
                let preferred = match self.last_direction {
                    Some(Direction::Serverbound) => Direction::Clientbound,
                    Some(Direction::Clientbound) => Direction::Serverbound,
                    None => Direction::Clientbound,
                };
                let request = is_encryption_request(payload);
                let response = is_encryption_response(payload);
                Ok(match (request, response) {
                    (true, false) => Direction::Clientbound,
                    (false, true) => Direction::Serverbound,
                    _ => preferred,
                })
            }
            0x02 => {
                if is_login_success(payload) {
                    Ok(Direction::Clientbound)
                } else {
                    Err(ImportError::Unclassified {
                        index,
                        state: State::Login,
                        id,
                    })
                }
            }
            0x03 => {
                if exact_varint(payload).is_some() {
                    Ok(Direction::Clientbound)
                } else {
                    Err(ImportError::Unclassified {
                        index,
                        state: State::Login,
                        id,
                    })
                }
            }
            _ => Err(ImportError::Unclassified {
                index,
                state: State::Login,
                id,
            }),
        }
    }

    fn classify_play(
        &self,
        index: usize,
        id: i32,
        payload: &[u8],
    ) -> Result<Direction, ImportError> {
        let serverbound = registry::lookup(State::Play, Direction::Serverbound, id).is_some();
        let clientbound = registry::lookup(State::Play, Direction::Clientbound, id).is_some();
        match (serverbound, clientbound) {
            (true, false) => Ok(Direction::Serverbound),
            (false, true) => Ok(Direction::Clientbound),
            (true, true) => {
                // Ids overlap heavily between the two play directions, so try
                // the typed decoders first: a payload that only parses (and
                // consumes every byte) as one side settles it.
                let sb_ok = strict_play_serverbound(id, payload);
                let cb_ok = strict_play_clientbound(id, payload);
                match (sb_ok, cb_ok) {
                    (true, false) => Ok(Direction::Serverbound),
                    (false, true) => Ok(Direction::Clientbound),
                    _ => {
                        // Both parse or neither does. Keep Alive (0x00) is the
                        // same 4 bytes both ways: a repeat of the same id flips
                        // (the client's reply); otherwise stay on the previous
                        // direction - the server sends most of the traffic.
                        if self.last_id == Some(id) {
                            Ok(match self.last_direction {
                                Some(Direction::Serverbound) => Direction::Clientbound,
                                _ => Direction::Serverbound,
                            })
                        } else {
                            Ok(self.last_direction.unwrap_or(Direction::Clientbound))
                        }
                    }
                }
            }
            (false, false) => Err(ImportError::Unclassified {
                index,
                state: State::Play,
                id,
            }),
        }
    }

    fn after(&mut self, direction: Direction, state: State, id: i32, payload: &[u8]) {
        self.last_direction = Some(direction);
        self.last_id = Some(id);
        match state {
            State::Status => match (direction, id) {
                (Direction::Serverbound, 0x00) => self.status_step = self.status_step.max(1),
                (Direction::Clientbound, 0x00) => self.status_step = self.status_step.max(2),
                (Direction::Serverbound, 0x01) => self.status_step = self.status_step.max(3),
                (Direction::Clientbound, 0x01) => self.status_step = 4,
                _ => {}
            },
            State::Login => match (direction, id) {
                (Direction::Clientbound, 0x03) => {
                    if let Some(threshold) = exact_varint(payload) {
                        self.compression_threshold = Some(threshold);
                    }
                }
                (Direction::Clientbound, 0x02) => self.state = State::Play,
                _ => {}
            },
            _ => {}
        }
    }
}

/// Parse a handshake payload, requiring every byte to be consumed.
fn parse_handshake(payload: &[u8]) -> Option<NextState> {
    let mut cursor = Cursor::new(payload);
    cursor.read_varint().ok()?;
    cursor.read_string(MAX_SERVER_ADDRESS_CHARS).ok()?;
    cursor.read_ushort().ok()?;
    let next = NextState::try_from(cursor.read_varint().ok()?).ok()?;
    if !cursor.is_empty() {
        return None;
    }
    Some(next)
}

fn exact_string(payload: &[u8]) -> Option<String> {
    let mut cursor = Cursor::new(payload);
    let text = cursor.read_string(crate::packet::MAX_STRING_CHARS).ok()?;
    cursor.is_empty().then_some(text)
}

fn exact_varint(payload: &[u8]) -> Option<i32> {
    let mut cursor = Cursor::new(payload);
    let value = cursor.read_varint().ok()?;
    cursor.is_empty().then_some(value)
}

fn exact_byte_array<'a>(cursor: &mut Cursor<'a>) -> Option<&'a [u8]> {
    let len = cursor.read_varint().ok()?;
    if len < 0 {
        return None;
    }
    cursor.read_bytes(len as usize).ok()
}

/// `server id string, public key array, verify token array` and nothing else.
fn is_encryption_request(payload: &[u8]) -> bool {
    let mut cursor = Cursor::new(payload);
    if cursor.read_string(crate::packet::MAX_STRING_CHARS).is_err() {
        return false;
    }
    if exact_byte_array(&mut cursor).is_none() || exact_byte_array(&mut cursor).is_none() {
        return false;
    }
    cursor.is_empty()
}

/// `shared secret array, verify token array` and nothing else.
fn is_encryption_response(payload: &[u8]) -> bool {
    let mut cursor = Cursor::new(payload);
    if exact_byte_array(&mut cursor).is_none() || exact_byte_array(&mut cursor).is_none() {
        return false;
    }
    cursor.is_empty()
}

/// `uuid string, username string` and nothing else.
fn is_login_success(payload: &[u8]) -> bool {
    let mut cursor = Cursor::new(payload);
    if cursor.read_string(crate::packet::MAX_STRING_CHARS).is_err() {
        return false;
    }
    if cursor.read_string(crate::packet::MAX_STRING_CHARS).is_err() {
        return false;
    }
    cursor.is_empty()
}

/// True when `parse` accepts the payload and consumes every byte.
fn complete(
    payload: &[u8],
    parse: impl FnOnce(&mut Cursor<'_>) -> Result<(), CursorError>,
) -> bool {
    let mut cursor = Cursor::new(payload);
    parse(&mut cursor).is_ok() && cursor.is_empty()
}

fn unmodelled() -> Result<(), CursorError> {
    // A modelled id is required for strict matching; anything else is "no".
    Err(CursorError::Truncated {
        needed: 1,
        remaining: 0,
    })
}

/// Strict mirror of the serverbound typed decoder: only ids this crate models,
/// and only when the whole payload is consumed. Used to tell directions apart
/// when an id exists in both (0x01 is Chat Message and Join Game).
fn strict_play_serverbound(id: i32, payload: &[u8]) -> bool {
    complete(payload, |c| match id {
        0x00 => {
            c.read_int()?;
            Ok(())
        }
        0x01 => {
            c.read_string(100)?;
            Ok(())
        }
        0x03 => {
            c.read_u8()?;
            Ok(())
        }
        0x04 => {
            c.read_double()?;
            c.read_double()?;
            c.read_double()?;
            c.read_u8()?;
            Ok(())
        }
        0x05 => {
            c.read_float()?;
            c.read_float()?;
            c.read_u8()?;
            Ok(())
        }
        0x06 => {
            c.read_double()?;
            c.read_double()?;
            c.read_double()?;
            c.read_float()?;
            c.read_float()?;
            c.read_u8()?;
            Ok(())
        }
        0x17 => {
            c.read_string(20)?;
            let len = c.read_short()?;
            if len < 0 {
                return Err(CursorError::NegativeLength(i32::from(len)));
            }
            c.read_bytes(len as usize)?;
            Ok(())
        }
        _ => unmodelled(),
    })
}

/// Strict mirror of the clientbound typed decoder.
fn strict_play_clientbound(id: i32, payload: &[u8]) -> bool {
    match id {
        // Plugin Message: channel name then unconstrained data.
        0x3F => Cursor::new(payload).read_string(20).is_ok(),
        _ => complete(payload, |c| match id {
            0x00 => {
                c.read_int()?;
                Ok(())
            }
            0x01 => {
                c.read_int()?;
                c.read_u8()?;
                c.read_u8()?;
                c.read_u8()?;
                c.read_u8()?;
                c.read_string(MAX_STRING_CHARS)?;
                c.read_u8()?;
                Ok(())
            }
            0x02 => {
                c.read_string(MAX_STRING_CHARS)?;
                c.read_u8()?;
                Ok(())
            }
            0x07 => {
                c.read_int()?;
                c.read_u8()?;
                c.read_u8()?;
                c.read_string(MAX_STRING_CHARS)?;
                Ok(())
            }
            0x08 => {
                c.read_double()?;
                c.read_double()?;
                c.read_double()?;
                c.read_float()?;
                c.read_float()?;
                c.read_u8()?;
                Ok(())
            }
            0x0E => {
                c.read_varint()?;
                c.read_u8()?;
                c.read_int()?;
                c.read_int()?;
                c.read_int()?;
                c.read_u8()?;
                c.read_u8()?;
                let object_data = c.read_int()?;
                if object_data > 0 {
                    c.read_short()?;
                    c.read_short()?;
                    c.read_short()?;
                }
                Ok(())
            }
            0x12 => {
                c.read_varint()?;
                c.read_short()?;
                c.read_short()?;
                c.read_short()?;
                Ok(())
            }
            0x13 => {
                let count = c.read_varint()?;
                if count < 0 {
                    return Err(CursorError::NegativeLength(count));
                }
                if count > 4096 {
                    return Err(CursorError::ByteArrayTooLong {
                        len: count as usize,
                        max: 4096,
                    });
                }
                for _ in 0..count {
                    c.read_varint()?;
                }
                Ok(())
            }
            0x14 => {
                c.read_varint()?;
                Ok(())
            }
            0x15 => {
                c.read_varint()?;
                c.read_u8()?;
                c.read_u8()?;
                c.read_u8()?;
                c.read_u8()?;
                Ok(())
            }
            0x16 => {
                c.read_varint()?;
                c.read_u8()?;
                c.read_u8()?;
                c.read_u8()?;
                Ok(())
            }
            0x17 => {
                c.read_varint()?;
                c.read_u8()?;
                c.read_u8()?;
                c.read_u8()?;
                c.read_u8()?;
                c.read_u8()?;
                c.read_u8()?;
                Ok(())
            }
            0x18 => {
                c.read_varint()?;
                c.read_int()?;
                c.read_int()?;
                c.read_int()?;
                c.read_u8()?;
                c.read_u8()?;
                c.read_u8()?;
                Ok(())
            }
            0x21 => {
                c.read_int()?;
                c.read_int()?;
                c.read_u8()?;
                c.read_ushort()?;
                let len = c.read_varint()?;
                if len < 0 {
                    return Err(CursorError::NegativeLength(len));
                }
                c.read_bytes(len as usize)?;
                Ok(())
            }
            0x26 => {
                let count = c.read_short()?;
                if count < 0 {
                    return Err(CursorError::NegativeLength(i32::from(count)));
                }
                let len = c.read_int()?;
                if len < 0 {
                    return Err(CursorError::NegativeLength(len));
                }
                c.read_u8()?;
                c.read_bytes(len as usize)?;
                Ok(())
            }
            0x40 => {
                c.read_string(MAX_STRING_CHARS)?;
                Ok(())
            }
            _ => unmodelled(),
        }),
    }
}
