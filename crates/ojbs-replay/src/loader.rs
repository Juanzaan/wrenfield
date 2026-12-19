//! ByteBufLoader-equivalent field reads and the `RawNetwork` payload.
//!
//! The recorder reads its payloads through Lunar's `ByteBufLoader`, whose caps
//! are part of the format contract:
//!
//! | field        | cap                                              |
//! |--------------|--------------------------------------------------|
//! | string       | 32767 bytes, else `DecoderException`              |
//! | byte[]       | `min(readableBytes, 327670000)`                   |
//! | varint list  | `min(readableBytes, 32767)`                       |
//! | long array   | `min(readableBytes / 8, 32767)`                   |
//! | enum         | by ordinal                                        |
//!
//! Every read here checks the cap before touching the bytes, so a hostile
//! length is refused rather than scanned.

use ojbs_proto::varint::Cursor;

use crate::error::{ReplayError, Result};

/// Longest string the loader accepts, in bytes.
pub const MAX_STRING_BYTES: usize = 32_767;
/// Largest byte array the loader accepts.
pub const MAX_BYTE_ARRAY: usize = 327_670_000;
/// Largest varint-backed collection the loader accepts.
pub const MAX_VARINT_COLLECTION: usize = 32_767;
/// Largest long-backed collection the loader accepts.
pub const MAX_LONG_COLLECTION: usize = 32_767;

/// Direction ordinal carried by `RawNetwork`: MCProtocolLib's `PacketDirection`
/// order, `CLIENTBOUND` then `SERVERBOUND`.
pub const DIRECTION_CLIENTBOUND: i32 = 0;
pub const DIRECTION_SERVERBOUND: i32 = 1;
/// State ordinal carried by `RawNetwork`: MCProtocolLib's `NetworkState` order,
/// `HANDSHAKING, STATUS, LOGIN, PLAY`. A 1.8.9 recording is all `PLAY`.
pub const STATE_PLAY: i32 = 3;

/// A VarInt-prefixed UTF-8 string, capped at [`MAX_STRING_BYTES`].
pub fn read_string(cursor: &mut Cursor<'_>) -> Result<String> {
    let len = read_len(cursor, "string")?;
    if len > MAX_STRING_BYTES {
        return Err(ReplayError::Bounds {
            what: "string",
            len,
            max: MAX_STRING_BYTES,
        });
    }
    let bytes = cursor.read_bytes(len)?;
    String::from_utf8(bytes.to_vec())
        .map_err(|_| ReplayError::Format("string field is not valid UTF-8".into()))
}

/// A VarInt-prefixed byte array, capped at the remaining bytes and
/// [`MAX_BYTE_ARRAY`].
pub fn read_byte_array<'a>(cursor: &mut Cursor<'a>) -> Result<&'a [u8]> {
    let len = read_len(cursor, "byte array")?;
    let max = cursor.remaining().min(MAX_BYTE_ARRAY);
    if len > max {
        return Err(ReplayError::Bounds {
            what: "byte array",
            len,
            max,
        });
    }
    Ok(cursor.read_bytes(len)?)
}

/// A VarInt count for a list or array, capped at the remaining bytes and
/// [`MAX_VARINT_COLLECTION`].
pub fn read_varint_count(cursor: &mut Cursor<'_>) -> Result<usize> {
    let count = read_len(cursor, "varint collection")?;
    let max = cursor.remaining().min(MAX_VARINT_COLLECTION);
    if count > max {
        return Err(ReplayError::Bounds {
            what: "varint collection",
            len: count,
            max,
        });
    }
    Ok(count)
}

/// A long-array count, capped at `remaining / 8` and [`MAX_LONG_COLLECTION`].
pub fn read_long_count(cursor: &mut Cursor<'_>) -> Result<usize> {
    let count = read_len(cursor, "long array")?;
    let max = (cursor.remaining() / 8).min(MAX_LONG_COLLECTION);
    if count > max {
        return Err(ReplayError::Bounds {
            what: "long array",
            len: count,
            max,
        });
    }
    Ok(count)
}

fn read_len(cursor: &mut Cursor<'_>, what: &'static str) -> Result<usize> {
    let len = cursor.read_varint()?;
    if len < 0 {
        return Err(ReplayError::Format(format!("{what}: negative length {len}")));
    }
    Ok(len as usize)
}

/// One `RawNetwork` payload: a Minecraft packet plus the direction and state
/// needed to feed it back into a connection.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RawNetworkPacket {
    pub packet_id: i32,
    pub data: Vec<u8>,
    pub direction: i32,
    pub state: i32,
}

impl RawNetworkPacket {
    pub fn new(packet_id: i32, data: Vec<u8>) -> Self {
        Self {
            packet_id,
            data,
            direction: DIRECTION_CLIENTBOUND,
            state: STATE_PLAY,
        }
    }

    pub fn is_clientbound(&self) -> bool {
        self.direction == DIRECTION_CLIENTBOUND
    }
}

/// Decode the body of a `RawNetwork` event: `varint id, byte[] data, direction
/// ordinal, state ordinal`.
pub fn decode_raw_network(body: &[u8]) -> Result<RawNetworkPacket> {
    let mut cursor = Cursor::new(body);
    let packet_id = cursor.read_varint()?;
    let data = read_byte_array(&mut cursor)?.to_vec();
    let direction = cursor.read_varint()?;
    let state = cursor.read_varint()?;
    Ok(RawNetworkPacket {
        packet_id,
        data,
        direction,
        state,
    })
}

/// Encode a `RawNetwork` body.
pub fn encode_raw_network(packet: &RawNetworkPacket) -> Vec<u8> {
    let mut out = Vec::with_capacity(packet.data.len() + 12);
    ojbs_proto::varint::write_varint(&mut out, packet.packet_id);
    ojbs_proto::varint::write_varint(&mut out, packet.data.len() as i32);
    out.extend_from_slice(&packet.data);
    ojbs_proto::varint::write_varint(&mut out, packet.direction);
    ojbs_proto::varint::write_varint(&mut out, packet.state);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn raw_network_round_trips() {
        let packet = RawNetworkPacket {
            packet_id: 0x26,
            data: vec![1, 2, 3, 4, 5],
            direction: DIRECTION_CLIENTBOUND,
            state: STATE_PLAY,
        };
        let body = encode_raw_network(&packet);
        assert_eq!(decode_raw_network(&body).unwrap(), packet);
        assert!(packet.is_clientbound());
    }

    #[test]
    fn raw_network_fails_closed() {
        // Id only, no length.
        assert!(decode_raw_network(&[0x26]).is_err());
        // Length past the end.
        assert!(matches!(
            decode_raw_network(&[0x26, 0x05, 0x01]),
            Err(ReplayError::Bounds { .. }) | Err(ReplayError::Truncated { .. })
        ));
        // Negative length.
        assert!(matches!(
            decode_raw_network(&[0x26, 0xff, 0xff, 0xff, 0xff, 0x0f]),
            Err(ReplayError::Format(_))
        ));
        // Data present, direction/state missing.
        let mut body = Vec::new();
        ojbs_proto::varint::write_varint(&mut body, 1);
        ojbs_proto::varint::write_varint(&mut body, 0);
        assert!(decode_raw_network(&body).is_err());
    }

    #[test]
    fn string_cap_is_enforced_before_reading() {
        let mut bytes = Vec::new();
        ojbs_proto::varint::write_varint(&mut bytes, (MAX_STRING_BYTES + 1) as i32);
        bytes.extend(std::iter::repeat(b'a').take(MAX_STRING_BYTES + 1));
        let mut cursor = Cursor::new(&bytes);
        assert!(matches!(
            read_string(&mut cursor),
            Err(ReplayError::Bounds { .. })
        ));

        let mut ok = Vec::new();
        ojbs_proto::varint::write_varint(&mut ok, 3);
        ok.extend_from_slice(b"abc");
        let mut cursor = Cursor::new(&ok);
        assert_eq!(read_string(&mut cursor).unwrap(), "abc");
    }

    #[test]
    fn collection_caps_are_enforced() {
        let mut bytes = Vec::new();
        ojbs_proto::varint::write_varint(&mut bytes, MAX_VARINT_COLLECTION as i32 + 1);
        bytes.extend(std::iter::repeat(0u8).take(MAX_VARINT_COLLECTION + 1));
        let mut cursor = Cursor::new(&bytes);
        assert!(matches!(
            read_varint_count(&mut cursor),
            Err(ReplayError::Bounds { .. })
        ));

        // A long array may not claim more than the payload can hold.
        let mut bytes = vec![0x08];
        bytes.extend_from_slice(&[0u8; 8]);
        let mut cursor = Cursor::new(&bytes);
        assert!(matches!(
            read_long_count(&mut cursor),
            Err(ReplayError::Bounds { .. })
        ));

        let mut bytes = vec![0x01];
        bytes.extend_from_slice(&[0u8; 8]);
        let mut cursor = Cursor::new(&bytes);
        assert_eq!(read_long_count(&mut cursor).unwrap(), 1);
    }
}
