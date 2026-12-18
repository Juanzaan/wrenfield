//! Minecraft packet framing: the VarInt length prefix and the optional zlib layer
//! enabled by the login-phase `Set Compression` packet.
//!
//! Uncompressed frame:
//!
//! ```text
//! [VarInt total length] [VarInt packet id] [payload]
//! ```
//!
//! With a compression threshold `t`, the body after the length prefix is:
//!
//! ```text
//! [VarInt uncompressed length] [data]
//! ```
//!
//! where `uncompressed length == 0` means `data` is the plain id+payload (only legal
//! under `t` bytes) and a non-zero value means `data` is a zlib stream that inflates to
//! exactly that many bytes. A declared length below the threshold or a plain body at or
//! above it is a protocol violation, not something to guess around.
//!
//! A threshold of zero compresses every packet. 1.8 treats a negative threshold in
//! `Set Compression` as "compression off": pass it through
//! [`FrameCodec::apply_compression`] rather than casting it to `usize`.
//!
//! Every length is capped at [`MAX_PACKET_SIZE`] before anything is allocated.

use std::borrow::Cow;
use std::fmt;
use std::io::{self, ErrorKind, Read, Write};

use flate2::read::ZlibDecoder;
use flate2::write::ZlibEncoder;
use flate2::Compression;

use crate::varint::{read_varint, varint_len, write_varint, Cursor, CursorError, VarIntError, MAX_VARINT_BYTES};

/// Hard cap on one packet, compressed or not (vanilla's `2097152`).
pub const MAX_PACKET_SIZE: usize = 2 * 1024 * 1024;

/// One decoded packet: the id and the payload that followed it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame {
    pub id: i32,
    pub payload: Vec<u8>,
}

/// Failures from framing, both directions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FrameError {
    /// The outer length promised more bytes than were present.
    Truncated,
    /// The outer length prefix itself was not a valid VarInt.
    VarInt(VarIntError),
    /// An I/O error while reading from a stream.
    Io { kind: ErrorKind, message: String },
    /// A frame exceeded [`MAX_PACKET_SIZE`].
    PacketTooLarge { len: usize, max: usize },
    /// A length prefix was negative.
    NegativeLength(i32),
    /// A zero-length frame has no packet id.
    Empty,
    /// Bytes were left over after one complete frame.
    TrailingBytes { extra: usize },
    /// The body was sent plain even though it reached the threshold.
    BadlyCompressed { size: usize, threshold: usize },
    /// The body was compressed even though the declared size was below the threshold.
    BelowThreshold { size: usize, threshold: usize },
    /// Inflation produced more than [`MAX_PACKET_SIZE`].
    DecompressedTooLarge { len: usize, max: usize },
    /// Inflation produced a different size than the body declared.
    DecompressedSizeMismatch { declared: usize, actual: usize },
    /// The zlib stream was malformed.
    Zlib(String),
}

impl FrameError {
    fn io(err: io::Error) -> Self {
        Self::Io {
            kind: err.kind(),
            message: err.to_string(),
        }
    }
}

impl fmt::Display for FrameError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Truncated => write!(f, "truncated frame"),
            Self::VarInt(err) => write!(f, "{err}"),
            Self::Io { kind, message } => write!(f, "i/o error ({kind:?}): {message}"),
            Self::PacketTooLarge { len, max } => write!(f, "packet of {len} bytes exceeds the {max} byte cap"),
            Self::NegativeLength(len) => write!(f, "negative frame length {len}"),
            Self::Empty => write!(f, "empty frame"),
            Self::TrailingBytes { extra } => write!(f, "{extra} bytes after the frame"),
            Self::BadlyCompressed { size, threshold } => write!(
                f,
                "badly compressed packet: {size} plain bytes at a {threshold} byte threshold"
            ),
            Self::BelowThreshold { size, threshold } => write!(
                f,
                "badly compressed packet: {size} declared bytes below the {threshold} byte threshold"
            ),
            Self::DecompressedTooLarge { len, max } => {
                write!(f, "inflated packet of {len} bytes exceeds the {max} byte cap")
            }
            Self::DecompressedSizeMismatch { declared, actual } => write!(
                f,
                "inflated packet is {actual} bytes but the body declared {declared}"
            ),
            Self::Zlib(message) => write!(f, "zlib error: {message}"),
        }
    }
}

impl std::error::Error for FrameError {}

impl From<VarIntError> for FrameError {
    fn from(err: VarIntError) -> Self {
        Self::VarInt(err)
    }
}

/// Encodes and decodes length-prefixed frames. `compression_threshold` is `None` until
/// the server sends `Set Compression`, then `Some(threshold)` for the rest of the
/// connection (login and play).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FrameCodec {
    pub compression_threshold: Option<usize>,
}

impl FrameCodec {
    /// A codec for the handshake/status phase, before compression is negotiated.
    pub fn new() -> Self {
        Self::default()
    }

    /// A codec with zlib compression enabled at `threshold` bytes.
    pub fn with_compression(threshold: usize) -> Self {
        Self {
            compression_threshold: Some(threshold),
        }
    }

    /// Enable compression after a `Set Compression` packet. A negative threshold in
    /// vanilla disables compression; pass `None` for that case.
    pub fn set_compression(&mut self, threshold: usize) {
        self.compression_threshold = Some(threshold);
    }

    /// Apply a `Set Compression` threshold exactly as it arrives on the wire:
    /// negative disables compression (1.8 semantics), zero compresses every
    /// packet, and a threshold at or above the packet size leaves it plain.
    pub fn apply_compression(&mut self, threshold: i32) {
        self.compression_threshold = if threshold < 0 {
            None
        } else {
            Some(threshold as usize)
        };
    }

    /// Encode one packet. Returns the complete frame, ready for the socket.
    pub fn encode(&self, packet_id: i32, payload: &[u8]) -> Result<Vec<u8>, FrameError> {
        let mut body = Vec::with_capacity(payload.len() + MAX_VARINT_BYTES);
        write_varint(&mut body, packet_id);
        body.extend_from_slice(payload);
        if body.len() > MAX_PACKET_SIZE {
            return Err(FrameError::PacketTooLarge {
                len: body.len(),
                max: MAX_PACKET_SIZE,
            });
        }

        // The length prefix counts towards the wire cap: decode (and vanilla) refuse
        // an outer length above MAX_PACKET_SIZE, so never emit one.
        let wire_len = |len: usize| -> Result<i32, FrameError> {
            if len > MAX_PACKET_SIZE {
                return Err(FrameError::PacketTooLarge {
                    len,
                    max: MAX_PACKET_SIZE,
                });
            }
            Ok(len as i32)
        };
        match self.compression_threshold {
            None => {
                let mut out = Vec::with_capacity(body.len() + MAX_VARINT_BYTES);
                write_varint(&mut out, wire_len(body.len())?);
                out.extend_from_slice(&body);
                Ok(out)
            }
            Some(threshold) if body.len() >= threshold => {
                let compressed = zlib_compress(&body)?;
                let mut out =
                    Vec::with_capacity(compressed.len() + 2 * MAX_VARINT_BYTES);
                write_varint(
                    &mut out,
                    wire_len(varint_len(body.len() as i32) + compressed.len())?,
                );
                write_varint(&mut out, body.len() as i32);
                out.extend_from_slice(&compressed);
                Ok(out)
            }
            Some(_) => {
                let mut out = Vec::with_capacity(body.len() + 1 + MAX_VARINT_BYTES);
                write_varint(&mut out, wire_len(1 + body.len())?);
                write_varint(&mut out, 0);
                out.extend_from_slice(&body);
                Ok(out)
            }
        }
    }

    /// Decode exactly one frame; trailing bytes are an error. Use [`decode_prefix`] on a
    /// stream buffer that may hold more than one frame.
    ///
    /// [`decode_prefix`]: FrameCodec::decode_prefix
    pub fn decode(&self, bytes: &[u8]) -> Result<Frame, FrameError> {
        let (frame, consumed) = self.decode_prefix(bytes)?;
        if consumed != bytes.len() {
            return Err(FrameError::TrailingBytes {
                extra: bytes.len() - consumed,
            });
        }
        Ok(frame)
    }

    /// Decode the first frame in `bytes`, returning it and how many bytes it used.
    pub fn decode_prefix(&self, bytes: &[u8]) -> Result<(Frame, usize), FrameError> {
        let (len, header) = read_varint(bytes)?;
        if len < 0 {
            return Err(FrameError::NegativeLength(len));
        }
        let len = len as usize;
        if len == 0 {
            return Err(FrameError::Empty);
        }
        if len > MAX_PACKET_SIZE {
            return Err(FrameError::PacketTooLarge {
                len,
                max: MAX_PACKET_SIZE,
            });
        }
        let end = header.checked_add(len).ok_or(FrameError::Truncated)?;
        if end > bytes.len() {
            return Err(FrameError::Truncated);
        }
        let frame = self.decode_body(&bytes[header..end])?;
        Ok((frame, end))
    }

    fn decode_body(&self, body: &[u8]) -> Result<Frame, FrameError> {
        let data: Cow<'_, [u8]> = match self.compression_threshold {
            None => Cow::Borrowed(body),
            Some(threshold) => {
                let (declared, used) = read_varint(body)?;
                if declared < 0 {
                    return Err(FrameError::NegativeLength(declared));
                }
                let declared = declared as usize;
                let compressed = &body[used..];
                if declared == 0 {
                    if compressed.len() >= threshold {
                        return Err(FrameError::BadlyCompressed {
                            size: compressed.len(),
                            threshold,
                        });
                    }
                    Cow::Borrowed(compressed)
                } else {
                    if declared < threshold {
                        return Err(FrameError::BelowThreshold {
                            size: declared,
                            threshold,
                        });
                    }
                    if declared > MAX_PACKET_SIZE {
                        return Err(FrameError::PacketTooLarge {
                            len: declared,
                            max: MAX_PACKET_SIZE,
                        });
                    }
                    Cow::Owned(zlib_decompress(compressed, declared)?)
                }
            }
        };

        let mut cursor = Cursor::new(&data);
        let id = match cursor.read_varint() {
            Ok(id) => id,
            Err(CursorError::VarInt(err)) => return Err(FrameError::VarInt(err)),
            Err(_) => return Err(FrameError::Truncated),
        };
        Ok(Frame {
            id,
            payload: cursor.rest().to_vec(),
        })
    }
}

/// Read one frame from a stream. The length prefix is read byte by byte and the body is
/// allocated only after it passes the cap.
pub fn read_frame<R: Read>(reader: &mut R, codec: &FrameCodec) -> Result<Frame, FrameError> {
    let len = read_varint_from(reader)?;
    if len < 0 {
        return Err(FrameError::NegativeLength(len));
    }
    let len = len as usize;
    if len == 0 {
        return Err(FrameError::Empty);
    }
    if len > MAX_PACKET_SIZE {
        return Err(FrameError::PacketTooLarge {
            len,
            max: MAX_PACKET_SIZE,
        });
    }
    let mut body = vec![0u8; len];
    reader.read_exact(&mut body).map_err(FrameError::io)?;
    codec.decode_body(&body)
}

fn read_varint_from<R: Read>(reader: &mut R) -> Result<i32, FrameError> {
    let mut value = 0u32;
    let mut shift = 0u32;
    for _ in 0..MAX_VARINT_BYTES {
        let mut byte = [0u8; 1];
        reader.read_exact(&mut byte).map_err(FrameError::io)?;
        value |= u32::from(byte[0] & 0x7f) << shift;
        if byte[0] & 0x80 == 0 {
            return Ok(value as i32);
        }
        shift += 7;
    }
    Err(FrameError::VarInt(VarIntError::TooLong {
        max: MAX_VARINT_BYTES,
    }))
}

fn zlib_compress(data: &[u8]) -> Result<Vec<u8>, FrameError> {
    let mut encoder = ZlibEncoder::new(Vec::new(), Compression::default());
    encoder
        .write_all(data)
        .map_err(|err| FrameError::Zlib(err.to_string()))?;
    encoder
        .finish()
        .map_err(|err| FrameError::Zlib(err.to_string()))
}

fn zlib_decompress(data: &[u8], declared: usize) -> Result<Vec<u8>, FrameError> {
    let decoder = ZlibDecoder::new(data);
    let mut out = Vec::with_capacity(declared.min(MAX_PACKET_SIZE));
    // Take one byte past the cap so an over-long stream is detected, not silently cut.
    decoder
        .take((MAX_PACKET_SIZE + 1) as u64)
        .read_to_end(&mut out)
        .map_err(|err| FrameError::Zlib(err.to_string()))?;
    if out.len() > MAX_PACKET_SIZE {
        return Err(FrameError::DecompressedTooLarge {
            len: out.len(),
            max: MAX_PACKET_SIZE,
        });
    }
    if out.len() != declared {
        return Err(FrameError::DecompressedSizeMismatch {
            declared,
            actual: out.len(),
        });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor as IoCursor;

    fn frame_bytes(packet_id: i32, payload: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        let mut body = Vec::new();
        write_varint(&mut body, packet_id);
        body.extend_from_slice(payload);
        write_varint(&mut out, body.len() as i32);
        out.extend_from_slice(&body);
        out
    }

    #[test]
    fn uncompressed_golden_bytes() {
        let codec = FrameCodec::new();
        assert_eq!(codec.encode(0x00, &[]).unwrap(), [0x01, 0x00]);
        assert_eq!(codec.encode(0x00, &[0x2f]).unwrap(), [0x02, 0x00, 0x2f]);
        assert_eq!(
            codec.encode(0x01, &[0, 0, 0, 0, 0, 0, 0, 1]).unwrap(),
            [0x09, 0x01, 0, 0, 0, 0, 0, 0, 0, 1]
        );
        // Multi-byte packet id and payload.
        let long_id = frame_bytes(300, &[0xaa]);
        assert_eq!(codec.encode(300, &[0xaa]).unwrap(), long_id);
    }

    #[test]
    fn uncompressed_decode_round_trips() {
        let codec = FrameCodec::new();
        for (id, payload) in [(0, vec![]), (1, vec![1, 2, 3]), (300, vec![0xff; 64])] {
            let wire = codec.encode(id, &payload).unwrap();
            let frame = codec.decode(&wire).unwrap();
            assert_eq!(frame, Frame { id, payload });
        }
    }

    #[test]
    fn compressed_golden_bytes_above_threshold() {
        let codec = FrameCodec::with_compression(16);
        let payload = vec![0xab; 64];
        let wire = codec.encode(0x21, &payload).unwrap();
        let mut expected_body = Vec::new();
        write_varint(&mut expected_body, 0x21);
        expected_body.extend_from_slice(&payload);
        let compressed = zlib_compress(&expected_body).unwrap();
        let mut expected = Vec::new();
        write_varint(
            &mut expected,
            (varint_len(expected_body.len() as i32) + compressed.len()) as i32,
        );
        write_varint(&mut expected, expected_body.len() as i32);
        expected.extend_from_slice(&compressed);
        assert_eq!(wire, expected);
        assert_eq!(codec.decode(&wire).unwrap().payload, payload);
    }

    #[test]
    fn compressed_below_threshold_is_plain_with_zero_marker() {
        let codec = FrameCodec::with_compression(256);
        let wire = codec.encode(0x00, &[1, 2, 3]).unwrap();
        // outer length 5: marker 0, id 0, three payload bytes.
        assert_eq!(wire, [0x05, 0x00, 0x00, 1, 2, 3]);
        assert_eq!(
            codec.decode(&wire).unwrap(),
            Frame {
                id: 0,
                payload: vec![1, 2, 3]
            }
        );
    }

    #[test]
    fn hand_built_compressed_frame_decodes() {
        let body = [0x0a, 0x01, 0x02];
        let compressed = zlib_compress(&body).unwrap();
        let mut wire = Vec::new();
        write_varint(&mut wire, (varint_len(body.len() as i32) + compressed.len()) as i32);
        write_varint(&mut wire, body.len() as i32);
        wire.extend_from_slice(&compressed);
        let codec = FrameCodec::with_compression(3);
        assert_eq!(
            codec.decode(&wire).unwrap(),
            Frame {
                id: 0x0a,
                payload: vec![1, 2]
            }
        );
    }

    #[test]
    fn threshold_zero_compresses_everything() {
        let codec = FrameCodec::with_compression(0);
        let wire = codec.encode(0x00, &[]).unwrap();
        assert_eq!(codec.decode(&wire).unwrap(), Frame { id: 0, payload: vec![] });
    }

    #[test]
    fn threshold_zero_round_trips_every_size_and_rejects_plain_bodies() {
        let codec = FrameCodec::with_compression(0);
        for (id, payload) in [
            (0, vec![]),
            (1, vec![0x7f]),
            (0x21, vec![0xab; 300]),
            (300, vec![0xcd; MAX_PACKET_SIZE / 2]),
        ] {
            let wire = codec.encode(id, &payload).unwrap();
            // At threshold 0 nothing is allowed on the wire as a plain body:
            // the uncompressed-length marker is always present and non-zero.
            let (outer_len, header_len) = read_varint(&wire).unwrap();
            assert_eq!(outer_len as usize, wire.len() - header_len);
            let (declared, _) = read_varint(&wire[header_len..]).unwrap();
            assert!(declared > 0, "threshold 0 must compress id {id}");
            assert_eq!(codec.decode(&wire).unwrap(), Frame { id, payload });
        }

        // A plain body (marker 0) is a protocol violation at threshold 0.
        assert_eq!(
            codec.decode(&[0x02, 0x00, 0x0a]),
            Err(FrameError::BadlyCompressed { size: 1, threshold: 0 })
        );
    }

    #[test]
    fn negative_threshold_disables_compression() {
        let mut codec = FrameCodec::with_compression(64);
        codec.apply_compression(-1);
        assert_eq!(codec, FrameCodec::new());
        // Plain framing: no marker byte, exactly the old shape.
        assert_eq!(codec.encode(0x00, &[]).unwrap(), [0x01, 0x00]);
        let wire = codec.encode(0x05, &[1, 2, 3]).unwrap();
        assert_eq!(wire, [0x04, 0x05, 1, 2, 3]);
        assert_eq!(codec.decode(&wire).unwrap(), Frame { id: 5, payload: vec![1, 2, 3] });

        // The minimum i32 is just as negative.
        codec.apply_compression(i32::MIN);
        assert_eq!(codec.compression_threshold, None);

        // Back on.
        codec.apply_compression(0);
        assert_eq!(codec.compression_threshold, Some(0));
    }

    #[test]
    fn large_threshold_leaves_everything_plain() {
        for threshold in [MAX_PACKET_SIZE, MAX_PACKET_SIZE * 2, i32::MAX as usize] {
            let codec = FrameCodec::with_compression(threshold);
            for (id, payload) in [(0, vec![]), (1, vec![9]), (0x40, vec![0xee; 1000])] {
                let wire = codec.encode(id, &payload).unwrap();
                // Marker 0 (plain) then id then payload.
                let mut expected = Vec::new();
                let mut body = Vec::new();
                write_varint(&mut body, id);
                body.extend_from_slice(&payload);
                write_varint(&mut expected, (1 + body.len()) as i32);
                write_varint(&mut expected, 0);
                expected.extend_from_slice(&body);
                assert_eq!(wire, expected, "threshold={threshold}");
                assert_eq!(codec.decode(&wire).unwrap(), Frame { id, payload });
            }
        }
    }

    #[test]
    fn threshold_boundary_is_exact() {
        for (id, payload) in [(0, vec![]), (0x21, vec![0xaa; 100])] {
            let body_len = varint_len(id) + payload.len();

            // body.len() == threshold: compressed.
            let codec = FrameCodec::with_compression(body_len);
            let wire = codec.encode(id, &payload).unwrap();
            let (_, header_len) = read_varint(&wire).unwrap();
            let (declared, _) = read_varint(&wire[header_len..]).unwrap();
            assert_eq!(declared as usize, body_len, "at the threshold it compresses");
            assert_eq!(codec.decode(&wire).unwrap(), Frame { id, payload: payload.clone() });

            // body.len() == threshold - 1: plain, with the zero marker.
            let codec = FrameCodec::with_compression(body_len + 1);
            let wire = codec.encode(id, &payload).unwrap();
            let (_, header_len) = read_varint(&wire).unwrap();
            let (declared, used) = read_varint(&wire[header_len..]).unwrap();
            assert_eq!(declared, 0, "below the threshold it stays plain");
            assert_eq!(used, 1);

            // And the receiver agrees in both directions: a plain body at the
            // threshold, or a compressed body below it, are refused.
            let plain_at_threshold = FrameCodec::with_compression(body_len);
            assert_eq!(
                plain_at_threshold.decode(&wire),
                Err(FrameError::BadlyCompressed {
                    size: body_len,
                    threshold: body_len
                })
            );
        }
    }

    #[test]
    fn rejects_truncated_and_malformed_frames() {
        let codec = FrameCodec::new();
        assert_eq!(codec.decode(&[]), Err(FrameError::VarInt(VarIntError::Truncated)));
        assert_eq!(codec.decode(&[0x80]), Err(FrameError::VarInt(VarIntError::Truncated)));
        assert_eq!(codec.decode(&[0x00]), Err(FrameError::Empty));
        assert_eq!(codec.decode(&[0x05, 0x00]), Err(FrameError::Truncated));
        assert_eq!(
            codec.decode(&[0xff; 5]),
            Err(FrameError::VarInt(VarIntError::TooLong { max: 5 }))
        );
        // Outer length only, no body: decodes the id out of an empty body.
        assert_eq!(codec.decode(&[0x01]), Err(FrameError::Truncated));
    }

    #[test]
    fn rejects_oversized_frames() {
        let codec = FrameCodec::new();
        let mut wire = Vec::new();
        write_varint(&mut wire, (MAX_PACKET_SIZE + 1) as i32);
        assert_eq!(
            codec.decode(&wire),
            Err(FrameError::PacketTooLarge {
                len: MAX_PACKET_SIZE + 1,
                max: MAX_PACKET_SIZE
            })
        );

        let big = vec![0u8; MAX_PACKET_SIZE];
        assert_eq!(
            codec.encode(0x00, &big),
            Err(FrameError::PacketTooLarge {
                len: MAX_PACKET_SIZE + 1,
                max: MAX_PACKET_SIZE
            })
        );
    }

    #[test]
    fn encode_never_emits_a_frame_over_the_wire_cap() {
        let codec = FrameCodec::with_compression(1);
        // A body at the cap that does not compress: the outer length (declared-size
        // varint + compressed bytes) exceeds MAX_PACKET_SIZE, which decode refuses.
        let mut payload = Vec::with_capacity(MAX_PACKET_SIZE);
        let mut x = 0x9e37_79b9_7f4a_7c15u64;
        while payload.len() < MAX_PACKET_SIZE - 1 {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            payload.extend_from_slice(&x.to_le_bytes());
        }
        payload.truncate(MAX_PACKET_SIZE - 1);
        assert!(matches!(
            codec.encode(0x00, &payload),
            Err(FrameError::PacketTooLarge { .. })
        ));

        // A compressible body at the cap still fits on the wire and round-trips.
        let payload = vec![0u8; MAX_PACKET_SIZE - 1];
        let wire = codec.encode(0x00, &payload).unwrap();
        assert!(wire.len() <= MAX_PACKET_SIZE);
        assert_eq!(codec.decode(&wire).unwrap().payload.len(), payload.len());
    }

    #[test]
    fn rejects_negative_length_and_trailing_bytes() {
        let codec = FrameCodec::new();
        let mut wire = Vec::new();
        write_varint(&mut wire, -1);
        assert_eq!(codec.decode(&wire), Err(FrameError::NegativeLength(-1)));
        assert_eq!(
            codec.decode(&[0x01, 0x0a, 0x00]),
            Err(FrameError::TrailingBytes { extra: 1 })
        );
        assert_eq!(codec.decode_prefix(&[0x01, 0x0a, 0x00]).unwrap().1, 2);
    }

    #[test]
    fn rejects_badly_compressed_bodies() {
        // Plain body at or above the threshold.
        let codec = FrameCodec::with_compression(1);
        assert_eq!(
            codec.decode(&[0x02, 0x00, 0x0a]),
            Err(FrameError::BadlyCompressed { size: 1, threshold: 1 })
        );

        // Declared size below the threshold.
        let compressed = zlib_compress(&[0x0a]).unwrap();
        let mut wire = Vec::new();
        write_varint(&mut wire, (1 + compressed.len()) as i32);
        write_varint(&mut wire, 5);
        wire.extend_from_slice(&compressed);
        let codec = FrameCodec::with_compression(10);
        assert_eq!(
            codec.decode(&wire),
            Err(FrameError::BelowThreshold { size: 5, threshold: 10 })
        );
    }

    #[test]
    fn rejects_decompressed_size_mismatch_and_overflow() {
        let body = [0x0a, 0x01];
        let compressed = zlib_compress(&body).unwrap();
        let mut wire = Vec::new();
        write_varint(&mut wire, (1 + compressed.len()) as i32);
        write_varint(&mut wire, 10);
        wire.extend_from_slice(&compressed);
        let codec = FrameCodec::with_compression(1);
        assert_eq!(
            codec.decode(&wire),
            Err(FrameError::DecompressedSizeMismatch {
                declared: 10,
                actual: 2
            })
        );

        let bomb = zlib_compress(&vec![0u8; MAX_PACKET_SIZE + 1]).unwrap();
        let mut wire = Vec::new();
        write_varint(&mut wire, (varint_len(MAX_PACKET_SIZE as i32) + bomb.len()) as i32);
        write_varint(&mut wire, MAX_PACKET_SIZE as i32);
        wire.extend_from_slice(&bomb);
        assert_eq!(
            codec.decode(&wire),
            Err(FrameError::DecompressedTooLarge {
                len: MAX_PACKET_SIZE + 1,
                max: MAX_PACKET_SIZE
            })
        );
    }

    #[test]
    fn read_frame_streams_sequential_frames() {
        let codec = FrameCodec::new();
        let mut wire = Vec::new();
        wire.extend_from_slice(&codec.encode(0x00, b"one").unwrap());
        wire.extend_from_slice(&codec.encode(0x01, b"two").unwrap());
        let mut reader = IoCursor::new(wire);
        let first = read_frame(&mut reader, &codec).unwrap();
        let second = read_frame(&mut reader, &codec).unwrap();
        assert_eq!(first, Frame { id: 0, payload: b"one".to_vec() });
        assert_eq!(second, Frame { id: 1, payload: b"two".to_vec() });
        assert!(
            matches!(
                read_frame(&mut reader, &codec),
                Err(FrameError::Io { kind: ErrorKind::UnexpectedEof, .. })
            ),
            "end of stream must surface as an i/o error"
        );
    }

    #[test]
    fn read_frame_rejects_oversized_length_prefix() {
        let mut wire = Vec::new();
        write_varint(&mut wire, (MAX_PACKET_SIZE + 1) as i32);
        let mut reader = IoCursor::new(wire);
        assert_eq!(
            read_frame(&mut reader, &FrameCodec::new()),
            Err(FrameError::PacketTooLarge {
                len: MAX_PACKET_SIZE + 1,
                max: MAX_PACKET_SIZE
            })
        );
    }

    #[test]
    fn codec_is_default_uncompressed() {
        assert_eq!(FrameCodec::default(), FrameCodec::new());
        assert_eq!(FrameCodec::new().compression_threshold, None);
        let mut codec = FrameCodec::new();
        codec.set_compression(256);
        assert_eq!(codec.compression_threshold, Some(256));
    }
}
