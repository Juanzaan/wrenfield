//! Packet ids and payload codecs for the handshake, status and login phases of
//! Minecraft 1.8.9 (protocol 47).
//!
//! Ids are per state and per direction, which is why [`Packet::decode`] takes both:
//! `0x00` is a status request when serverbound and a status response when clientbound.
//! Unknown ids are preserved as [`Packet::Unknown`] with the raw payload, so a caller
//! can log or forward them instead of failing the connection.
//!
//! Disconnect is `0x00` clientbound in login and `0x40` clientbound in play; the two
//! are separate variants because the id depends on the phase. The rest of the play
//! phase is modelled in [`crate::play`]; this module keeps the handshake, status and
//! login codecs (and the play Disconnect for compatibility).

use std::fmt;

use crate::frame::{FrameCodec, FrameError};
use crate::varint::{Cursor, CursorError, Writer};

/// The 1.8.9 protocol version sent in the handshake.
pub const PROTOCOL_VERSION: i32 = 47;
/// Vanilla's cap on a protocol string.
pub const MAX_STRING_CHARS: usize = 32767;
/// Vanilla's cap on the handshake server address.
pub const MAX_SERVER_ADDRESS_CHARS: usize = 255;

/// The state the connection is entering, from the handshake.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NextState {
    Status,
    Login,
}

impl NextState {
    pub const fn id(self) -> i32 {
        match self {
            Self::Status => 1,
            Self::Login => 2,
        }
    }
}

impl TryFrom<i32> for NextState {
    type Error = PacketError;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        match value {
            1 => Ok(Self::Status),
            2 => Ok(Self::Login),
            other => Err(PacketError::InvalidNextState(other)),
        }
    }
}

/// The protocol state a packet belongs to.
///
/// The discriminant order is part of the registry contract: `registry::PACKET_KINDS`
/// is sorted by it.
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum State {
    Handshake,
    Status,
    Login,
    Play,
}

/// Which side sent the packet.
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Direction {
    Serverbound,
    Clientbound,
}

/// A packet id plus the payload bytes that follow it on the wire.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RawPacket {
    pub id: i32,
    pub payload: Vec<u8>,
}

/// A decoded packet from the handshake, status or login phase.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Packet {
    /// `0x00` serverbound Handshake.
    Handshake {
        protocol_version: i32,
        server_address: String,
        server_port: u16,
        next_state: NextState,
    },
    /// `0x00` serverbound status.
    StatusRequest,
    /// `0x00` clientbound status: the server list JSON.
    StatusResponse { json: String },
    /// `0x01` serverbound status.
    Ping { payload: i64 },
    /// `0x01` clientbound status.
    Pong { payload: i64 },
    /// `0x00` serverbound login.
    LoginStart { name: String },
    /// `0x01` clientbound login: RSA public key and verify token.
    EncryptionRequest {
        server_id: String,
        public_key: Vec<u8>,
        verify_token: Vec<u8>,
    },
    /// `0x01` serverbound login.
    EncryptionResponse {
        shared_secret: Vec<u8>,
        verify_token: Vec<u8>,
    },
    /// `0x02` clientbound login. 1.8.9 sends the dashed UUID as a string.
    LoginSuccess { uuid: String, username: String },
    /// `0x03` clientbound login: switch the frame codec to zlib at `threshold`.
    SetCompression { threshold: i32 },
    /// `0x00` clientbound login, a JSON chat component.
    LoginDisconnect { reason: String },
    /// `0x40` clientbound play, a JSON chat component.
    PlayDisconnect { reason: String },
    /// An id this crate does not model, with its payload intact.
    Unknown { id: i32, payload: Vec<u8> },
}

impl Packet {
    /// A 1.8.9 handshake for the given address and next state.
    pub fn handshake(server_address: impl Into<String>, server_port: u16, next_state: NextState) -> Self {
        Self::Handshake {
            protocol_version: PROTOCOL_VERSION,
            server_address: server_address.into(),
            server_port,
            next_state,
        }
    }

    /// Encode to a packet id and payload.
    pub fn encode(&self) -> Result<RawPacket, PacketError> {
        let mut w = Writer::new();
        let id = match self {
            Self::Handshake {
                protocol_version,
                server_address,
                server_port,
                next_state,
            } => {
                check_string("server_address", server_address, MAX_SERVER_ADDRESS_CHARS)?;
                w.write_varint(*protocol_version);
                w.write_string(server_address);
                w.write_ushort(*server_port);
                w.write_varint(next_state.id());
                0x00
            }
            Self::StatusRequest => 0x00,
            Self::StatusResponse { json } => {
                check_string("json", json, MAX_STRING_CHARS)?;
                w.write_string(json);
                0x00
            }
            Self::Ping { payload } | Self::Pong { payload } => {
                w.write_long(*payload);
                0x01
            }
            Self::LoginStart { name } => {
                check_string("name", name, MAX_STRING_CHARS)?;
                w.write_string(name);
                0x00
            }
            Self::EncryptionRequest {
                server_id,
                public_key,
                verify_token,
            } => {
                check_string("server_id", server_id, MAX_STRING_CHARS)?;
                w.write_string(server_id);
                w.write_byte_array(public_key);
                w.write_byte_array(verify_token);
                0x01
            }
            Self::EncryptionResponse {
                shared_secret,
                verify_token,
            } => {
                w.write_byte_array(shared_secret);
                w.write_byte_array(verify_token);
                0x01
            }
            Self::LoginSuccess { uuid, username } => {
                check_string("uuid", uuid, MAX_STRING_CHARS)?;
                check_string("username", username, MAX_STRING_CHARS)?;
                w.write_string(uuid);
                w.write_string(username);
                0x02
            }
            Self::SetCompression { threshold } => {
                w.write_varint(*threshold);
                0x03
            }
            Self::LoginDisconnect { reason } => {
                check_string("reason", reason, MAX_STRING_CHARS)?;
                w.write_string(reason);
                0x00
            }
            Self::PlayDisconnect { reason } => {
                check_string("reason", reason, MAX_STRING_CHARS)?;
                w.write_string(reason);
                0x40
            }
            Self::Unknown { id, payload } => {
                w.write_bytes(payload);
                *id
            }
        };
        Ok(RawPacket {
            id,
            payload: w.into_inner(),
        })
    }

    /// Decode one packet. `state` and `direction` select the id table; an id that is not
    /// modelled comes back as [`Packet::Unknown`]. Trailing payload bytes are ignored so
    /// a server that appends fields stays readable.
    pub fn decode(
        state: State,
        direction: Direction,
        id: i32,
        payload: &[u8],
    ) -> Result<Self, PacketError> {
        use Direction::{Clientbound, Serverbound};
        use State::{Handshake, Login, Play, Status};

        let mut c = Cursor::new(payload);
        let packet = match (state, direction, id) {
            (Handshake, Serverbound, 0x00) => Self::Handshake {
                protocol_version: c.read_varint()?,
                server_address: c.read_string(MAX_SERVER_ADDRESS_CHARS)?,
                server_port: c.read_ushort()?,
                next_state: NextState::try_from(c.read_varint()?)?,
            },
            (Status, Serverbound, 0x00) => Self::StatusRequest,
            (Status, Serverbound, 0x01) => Self::Ping {
                payload: c.read_long()?,
            },
            (Status, Clientbound, 0x00) => Self::StatusResponse {
                json: c.read_string(MAX_STRING_CHARS)?,
            },
            (Status, Clientbound, 0x01) => Self::Pong {
                payload: c.read_long()?,
            },
            (Login, Serverbound, 0x00) => Self::LoginStart {
                name: c.read_string(MAX_STRING_CHARS)?,
            },
            (Login, Serverbound, 0x01) => Self::EncryptionResponse {
                shared_secret: c.read_byte_array()?.to_vec(),
                verify_token: c.read_byte_array()?.to_vec(),
            },
            (Login, Clientbound, 0x00) => Self::LoginDisconnect {
                reason: c.read_string(MAX_STRING_CHARS)?,
            },
            (Login, Clientbound, 0x01) => Self::EncryptionRequest {
                server_id: c.read_string(MAX_STRING_CHARS)?,
                public_key: c.read_byte_array()?.to_vec(),
                verify_token: c.read_byte_array()?.to_vec(),
            },
            (Login, Clientbound, 0x02) => Self::LoginSuccess {
                uuid: c.read_string(MAX_STRING_CHARS)?,
                username: c.read_string(MAX_STRING_CHARS)?,
            },
            (Login, Clientbound, 0x03) => Self::SetCompression {
                threshold: c.read_varint()?,
            },
            (Play, Clientbound, 0x40) => Self::PlayDisconnect {
                reason: c.read_string(MAX_STRING_CHARS)?,
            },
            _ => Self::Unknown {
                id,
                payload: payload.to_vec(),
            },
        };
        Ok(packet)
    }

    /// Encode and frame in one step.
    pub fn encode_frame(&self, codec: &FrameCodec) -> Result<Vec<u8>, PacketError> {
        let raw = self.encode()?;
        codec.encode(raw.id, &raw.payload).map_err(PacketError::Frame)
    }

    /// Decode exactly one framed packet.
    pub fn decode_frame(
        codec: &FrameCodec,
        bytes: &[u8],
        state: State,
        direction: Direction,
    ) -> Result<Self, PacketError> {
        let frame = codec.decode(bytes).map_err(PacketError::Frame)?;
        Self::decode(state, direction, frame.id, &frame.payload)
    }
}

fn check_string(field: &'static str, value: &str, max: usize) -> Result<(), PacketError> {
    let len = value.chars().count();
    if len > max {
        return Err(PacketError::StringTooLong { field, len, max });
    }
    Ok(())
}

/// Failures while encoding or decoding a packet payload.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PacketError {
    Cursor(CursorError),
    Frame(FrameError),
    /// The handshake asked for a next state other than 1 (status) or 2 (login).
    InvalidNextState(i32),
    /// A string field exceeded its wire cap.
    StringTooLong {
        field: &'static str,
        len: usize,
        max: usize,
    },
}

impl fmt::Display for PacketError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Cursor(err) => write!(f, "{err}"),
            Self::Frame(err) => write!(f, "{err}"),
            Self::InvalidNextState(state) => {
                write!(f, "invalid handshake next state {state} (expected 1 or 2)")
            }
            Self::StringTooLong { field, len, max } => {
                write!(f, "field {field} is {len} chars, cap is {max}")
            }
        }
    }
}

impl std::error::Error for PacketError {}

impl From<CursorError> for PacketError {
    fn from(err: CursorError) -> Self {
        Self::Cursor(err)
    }
}

impl From<FrameError> for PacketError {
    fn from(err: FrameError) -> Self {
        Self::Frame(err)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frame::FrameCodec;

    const UUID: &str = "069a79f4-44e9-4726-a5be-fca90e38aaf5";

    fn round_trip(packet: Packet, state: State, direction: Direction) {
        let raw = packet.encode().expect("encodes");
        let decoded = Packet::decode(state, direction, raw.id, &raw.payload).expect("decodes");
        assert_eq!(decoded, packet, "packet={packet:?}");
    }

    #[test]
    fn handshake_golden_bytes() {
        let packet = Packet::handshake("localhost", 25565, NextState::Login);
        let raw = packet.encode().unwrap();
        assert_eq!(raw.id, 0x00);
        assert_eq!(
            raw.payload,
            [
                0x2f, 0x09, b'l', b'o', b'c', b'a', b'l', b'h', b'o', b's', b't', 0x63, 0xdd,
                0x02
            ]
        );
        let codec = FrameCodec::new();
        assert_eq!(
            packet.encode_frame(&codec).unwrap(),
            [
                0x0f, 0x00, 0x2f, 0x09, b'l', b'o', b'c', b'a', b'l', b'h', b'o', b's', b't',
                0x63, 0xdd, 0x02
            ]
        );
    }

    #[test]
    fn status_packets_golden_bytes() {
        let request = Packet::StatusRequest.encode().unwrap();
        assert_eq!(request, RawPacket { id: 0x00, payload: vec![] });

        let response = Packet::StatusResponse {
            json: "{\"a\":1}".to_string(),
        }
        .encode()
        .unwrap();
        assert_eq!(response.id, 0x00);
        assert_eq!(response.payload, [0x07, b'{', b'"', b'a', b'"', b':', b'1', b'}']);

        let ping = Packet::Ping { payload: 1 }.encode().unwrap();
        assert_eq!(ping.id, 0x01);
        assert_eq!(ping.payload, [0, 0, 0, 0, 0, 0, 0, 1]);
        let pong = Packet::Pong { payload: 1 }.encode().unwrap();
        assert_eq!(pong, ping);
    }

    #[test]
    fn login_packets_golden_bytes() {
        let start = Packet::LoginStart { name: "Notch".into() }.encode().unwrap();
        assert_eq!(start.id, 0x00);
        assert_eq!(start.payload, [0x05, b'N', b'o', b't', b'c', b'h']);

        let request = Packet::EncryptionRequest {
            server_id: "abc".into(),
            public_key: vec![1, 2, 3],
            verify_token: vec![4, 5],
        }
        .encode()
        .unwrap();
        assert_eq!(request.id, 0x01);
        assert_eq!(request.payload, [3, b'a', b'b', b'c', 3, 1, 2, 3, 2, 4, 5]);

        let response = Packet::EncryptionResponse {
            shared_secret: vec![9, 8],
            verify_token: vec![7],
        }
        .encode()
        .unwrap();
        assert_eq!(response.id, 0x01);
        assert_eq!(response.payload, [2, 9, 8, 1, 7]);

        let success = Packet::LoginSuccess {
            uuid: UUID.into(),
            username: "Notch".into(),
        }
        .encode()
        .unwrap();
        assert_eq!(success.id, 0x02);
        let mut expected = Vec::new();
        expected.push(36);
        expected.extend_from_slice(UUID.as_bytes());
        expected.push(5);
        expected.extend_from_slice(b"Notch");
        assert_eq!(success.payload, expected);

        let compression = Packet::SetCompression { threshold: 256 }.encode().unwrap();
        assert_eq!(compression.id, 0x03);
        assert_eq!(compression.payload, [0x80, 0x02]);
    }

    #[test]
    fn disconnect_ids_are_phase_specific() {
        let login = Packet::LoginDisconnect { reason: "no".into() }.encode().unwrap();
        assert_eq!(login.id, 0x00);
        let play = Packet::PlayDisconnect { reason: "no".into() }.encode().unwrap();
        assert_eq!(play.id, 0x40);

        assert_eq!(
            Packet::decode(State::Login, Direction::Clientbound, 0x00, &[0x02, b'n', b'o']).unwrap(),
            Packet::LoginDisconnect { reason: "no".into() }
        );
        assert_eq!(
            Packet::decode(State::Play, Direction::Clientbound, 0x40, &[0x02, b'n', b'o']).unwrap(),
            Packet::PlayDisconnect { reason: "no".into() }
        );
        // 0x00 clientbound in play is Keep Alive, not a disconnect.
        assert!(matches!(
            Packet::decode(State::Play, Direction::Clientbound, 0x00, &[]).unwrap(),
            Packet::Unknown { id: 0x00, .. }
        ));
    }

    #[test]
    fn every_modelled_packet_round_trips() {
        let status = (State::Status, Direction::Serverbound);
        round_trip(Packet::StatusRequest, status.0, status.1);
        round_trip(Packet::Ping { payload: -1 }, status.0, status.1);
        round_trip(
            Packet::StatusResponse { json: "{}".into() },
            State::Status,
            Direction::Clientbound,
        );
        round_trip(Packet::Pong { payload: i64::MIN }, State::Status, Direction::Clientbound);

        round_trip(
            Packet::handshake("mc.example.net", 25565, NextState::Status),
            State::Handshake,
            Direction::Serverbound,
        );
        round_trip(
            Packet::handshake("", 0, NextState::Login),
            State::Handshake,
            Direction::Serverbound,
        );

        let login_in = (State::Login, Direction::Serverbound);
        round_trip(Packet::LoginStart { name: "killywilly".into() }, login_in.0, login_in.1);
        round_trip(
            Packet::EncryptionResponse {
                shared_secret: vec![0; 128],
                verify_token: vec![1; 128],
            },
            login_in.0,
            login_in.1,
        );

        let login_out = (State::Login, Direction::Clientbound);
        round_trip(
            Packet::EncryptionRequest {
                server_id: String::new(),
                public_key: vec![0x30, 0x82],
                verify_token: vec![0xff; 4],
            },
            login_out.0,
            login_out.1,
        );
        round_trip(
            Packet::LoginSuccess {
                uuid: UUID.into(),
                username: "Notch".into(),
            },
            login_out.0,
            login_out.1,
        );
        round_trip(Packet::SetCompression { threshold: 256 }, login_out.0, login_out.1);
        round_trip(
            Packet::LoginDisconnect { reason: "{\"text\":\"bye\"}".into() },
            login_out.0,
            login_out.1,
        );
        round_trip(
            Packet::PlayDisconnect { reason: "{\"text\":\"bye\"}".into() },
            State::Play,
            Direction::Clientbound,
        );
    }

    #[test]
    fn status_id_zero_disambiguates_on_direction() {
        assert_eq!(
            Packet::decode(State::Status, Direction::Serverbound, 0x00, &[]).unwrap(),
            Packet::StatusRequest
        );
        assert_eq!(
            Packet::decode(State::Status, Direction::Clientbound, 0x00, &[0x02, b'{', b'}']).unwrap(),
            Packet::StatusResponse { json: "{}".into() }
        );
    }

    #[test]
    fn unknown_ids_keep_their_payload() {
        let decoded =
            Packet::decode(State::Play, Direction::Clientbound, 0x99, &[1, 2, 3]).unwrap();
        assert_eq!(
            decoded,
            Packet::Unknown {
                id: 0x99,
                payload: vec![1, 2, 3]
            }
        );
        assert_eq!(
            decoded.encode().unwrap(),
            RawPacket {
                id: 0x99,
                payload: vec![1, 2, 3]
            }
        );
    }

    #[test]
    fn rejects_invalid_handshake_next_state() {
        let payload = [0x2f, 0x00, 0x63, 0xdd, 0x03];
        assert_eq!(
            Packet::decode(State::Handshake, Direction::Serverbound, 0x00, &payload),
            Err(PacketError::InvalidNextState(3))
        );
    }

    #[test]
    fn rejects_truncated_payloads() {
        let err = Packet::decode(State::Login, Direction::Clientbound, 0x02, &[0x24, b'a']).unwrap_err();
        assert!(matches!(err, PacketError::Cursor(CursorError::Truncated { .. })), "err={err:?}");

        let err = Packet::decode(State::Status, Direction::Serverbound, 0x01, &[0, 0]).unwrap_err();
        assert!(matches!(err, PacketError::Cursor(CursorError::Truncated { .. })), "err={err:?}");
    }

    #[test]
    fn enforces_string_caps_on_encode_and_decode() {
        let long = "a".repeat(MAX_STRING_CHARS + 1);
        assert_eq!(
            Packet::StatusResponse { json: long.clone() }.encode(),
            Err(PacketError::StringTooLong {
                field: "json",
                len: MAX_STRING_CHARS + 1,
                max: MAX_STRING_CHARS
            })
        );
        assert_eq!(
            Packet::handshake("h".repeat(MAX_SERVER_ADDRESS_CHARS + 1), 1, NextState::Status).encode(),
            Err(PacketError::StringTooLong {
                field: "server_address",
                len: MAX_SERVER_ADDRESS_CHARS + 1,
                max: MAX_SERVER_ADDRESS_CHARS
            })
        );

        let mut payload = Vec::new();
        payload.push(0x80);
        payload.push(0x80);
        payload.push(0x02); // 32768
        payload.extend(std::iter::repeat(b'a').take(32768));
        let err = Packet::decode(State::Status, Direction::Clientbound, 0x00, &payload).unwrap_err();
        assert!(
            matches!(err, PacketError::Cursor(CursorError::StringTooLong { max: MAX_STRING_CHARS, .. })),
            "err={err:?}"
        );
    }

    #[test]
    fn trailing_payload_bytes_are_tolerated() {
        let mut payload = Vec::new();
        payload.push(5);
        payload.extend_from_slice(b"hello");
        payload.extend_from_slice(&[0xde, 0xad]);
        assert_eq!(
            Packet::decode(State::Login, Direction::Serverbound, 0x00, &payload).unwrap(),
            Packet::LoginStart { name: "hello".into() }
        );
    }

    #[test]
    fn framed_round_trip() {
        let codec = FrameCodec::with_compression(16);
        let packet = Packet::StatusResponse {
            json: "{\"version\":{\"name\":\"1.8.9\",\"protocol\":47}}".into(),
        };
        let wire = packet.encode_frame(&codec).unwrap();
        assert_eq!(
            Packet::decode_frame(&codec, &wire, State::Status, Direction::Clientbound).unwrap(),
            packet
        );
        // Reading it with the wrong codec must not silently produce the same packet.
        assert_ne!(
            Packet::decode_frame(&FrameCodec::new(), &wire, State::Status, Direction::Clientbound),
            Ok(packet)
        );
    }
}
