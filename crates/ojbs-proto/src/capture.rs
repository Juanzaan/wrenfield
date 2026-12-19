//! A packet capture format for 1.8.9 traffic analysis, plus bounded replay.
//!
//! The container is deliberately dumb: a fixed header and then one record per
//! packet, so a capture can be re-emitted byte for byte and diffed against the
//! original.
//!
//! ```text
//! header:
//!   magic   8 bytes  b"OJBSPCAP"
//!   version u16 LE   1
//! record:
//!   direction u8     0 = serverbound (C2S), 1 = clientbound (S2C)
//!   state     u8     0 = handshake, 1 = status, 2 = login, 3 = play
//!   timestamp u64 LE milliseconds since an arbitrary epoch
//!   length    u32 LE bytes of `raw`
//!   raw      [u8]    varint packet id followed by the payload
//! ```
//!
//! `raw` holds the same bytes the frame codec would put after its length prefix
//! (uncompressed), so the packet id is the varint at the front of the slice.
//!
//! Every length is checked before it is used: one packet is capped at
//! [`MAX_CAPTURE_PACKET`] (the frame cap), one capture at [`MAX_CAPTURE_BYTES`],
//! and a capture at [`MAX_CAPTURE_RECORDS`] records. A truncated record fails
//! closed instead of yielding a short read.

use std::fmt;
use std::io::{self, Read, Write};

use crate::frame::MAX_PACKET_SIZE;
use crate::packet::{Direction, State};
use crate::varint::{read_varint, VarIntError};

/// Identifies a capture file.
pub const CAPTURE_MAGIC: &[u8; 8] = b"OJBSPCAP";
/// The container version this crate writes and reads.
pub const CAPTURE_VERSION: u16 = 1;
/// Bytes in the fixed header: magic plus version.
pub const CAPTURE_HEADER_LEN: usize = CAPTURE_MAGIC.len() + 2;
/// Bytes of record framing around the raw packet.
pub const CAPTURE_RECORD_HEADER_LEN: usize = 1 + 1 + 8 + 4;
/// Cap on one raw packet (varint id + payload): the frame body cap.
pub const MAX_CAPTURE_PACKET: usize = MAX_PACKET_SIZE;
/// Cap on one whole capture file.
pub const MAX_CAPTURE_BYTES: usize = 64 * 1024 * 1024;
/// Cap on the number of records in one capture.
pub const MAX_CAPTURE_RECORDS: usize = 1 << 20;
/// Bytes shown in a hex preview of an undecoded packet.
pub const HEX_PREVIEW_CAP: usize = 32;

/// One captured packet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CaptureRecord {
    pub direction: Direction,
    pub state: State,
    pub timestamp_ms: u64,
    /// Varint packet id followed by the packet payload.
    pub raw: Vec<u8>,
}

impl CaptureRecord {
    /// A record at time zero.
    pub fn new(direction: Direction, state: State, timestamp_ms: u64, raw: Vec<u8>) -> Self {
        Self {
            direction,
            state,
            timestamp_ms,
            raw,
        }
    }

    /// The packet id at the front of [`raw`](Self::raw).
    pub fn id(&self) -> Result<i32, CaptureError> {
        packet_id(&self.raw)
    }

    /// The payload after the id varint.
    pub fn payload(&self) -> Result<&[u8], CaptureError> {
        let (_, used) = read_varint(&self.raw).map_err(CaptureError::VarInt)?;
        Ok(&self.raw[used..])
    }
}

/// Decode the packet id at the front of a raw packet.
pub fn packet_id(raw: &[u8]) -> Result<i32, CaptureError> {
    let (id, used) = read_varint(raw).map_err(CaptureError::VarInt)?;
    if used > raw.len() {
        return Err(CaptureError::Truncated);
    }
    Ok(id)
}

/// Failures while reading or writing a capture.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CaptureError {
    Io { kind: io::ErrorKind, message: String },
    /// The file does not start with [`CAPTURE_MAGIC`].
    BadMagic,
    /// A version this crate does not understand.
    UnsupportedVersion(u16),
    /// A record ended before its declared length.
    Truncated,
    /// A length prefix was not a valid varint.
    VarInt(VarIntError),
    /// A record's raw packet exceeded [`MAX_CAPTURE_PACKET`].
    PacketTooLarge { len: usize, max: usize },
    /// The whole capture exceeded [`MAX_CAPTURE_BYTES`].
    CaptureTooLarge { len: usize, max: usize },
    /// More than [`MAX_CAPTURE_RECORDS`] records.
    TooManyRecords { count: usize, max: usize },
    /// A direction byte outside 0..=1.
    InvalidDirection(u8),
    /// A state byte outside 0..=3.
    InvalidState(u8),
    /// A record had no packet id at all.
    EmptyPacket,
    /// A capture was re-encoded and did not match the bytes it came from.
    RoundTripMismatch { record: usize },
}

impl CaptureError {
    fn io(err: io::Error) -> Self {
        Self::Io {
            kind: err.kind(),
            message: err.to_string(),
        }
    }
}

impl fmt::Display for CaptureError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io { kind, message } => write!(f, "i/o error ({kind:?}): {message}"),
            Self::BadMagic => write!(f, "not an ojbs packet capture (bad magic)"),
            Self::UnsupportedVersion(version) => {
                write!(f, "unsupported capture version {version} (this build reads {CAPTURE_VERSION})")
            }
            Self::Truncated => write!(f, "truncated capture record"),
            Self::VarInt(err) => write!(f, "{err}"),
            Self::PacketTooLarge { len, max } => {
                write!(f, "captured packet of {len} bytes exceeds the {max} byte cap")
            }
            Self::CaptureTooLarge { len, max } => {
                write!(f, "capture of {len} bytes exceeds the {max} byte cap")
            }
            Self::TooManyRecords { count, max } => {
                write!(f, "capture of {count} records exceeds the {max} record cap")
            }
            Self::InvalidDirection(value) => write!(f, "invalid capture direction {value}"),
            Self::InvalidState(value) => write!(f, "invalid capture state {value}"),
            Self::EmptyPacket => write!(f, "capture record has no packet id"),
            Self::RoundTripMismatch { record } => {
                write!(f, "replay diverged from the original at record {record}")
            }
        }
    }
}

impl std::error::Error for CaptureError {}

impl From<VarIntError> for CaptureError {
    fn from(err: VarIntError) -> Self {
        Self::VarInt(err)
    }
}

/// The wire byte for a direction.
pub const fn direction_byte(direction: Direction) -> u8 {
    match direction {
        Direction::Serverbound => 0,
        Direction::Clientbound => 1,
    }
}

/// The direction for a wire byte.
pub const fn direction_from_byte(byte: u8) -> Result<Direction, CaptureError> {
    match byte {
        0 => Ok(Direction::Serverbound),
        1 => Ok(Direction::Clientbound),
        other => Err(CaptureError::InvalidDirection(other)),
    }
}

/// The wire byte for a state.
pub const fn state_byte(state: State) -> u8 {
    match state {
        State::Handshake => 0,
        State::Status => 1,
        State::Login => 2,
        State::Play => 3,
    }
}

/// The state for a wire byte.
pub const fn state_from_byte(byte: u8) -> Result<State, CaptureError> {
    match byte {
        0 => Ok(State::Handshake),
        1 => Ok(State::Status),
        2 => Ok(State::Login),
        3 => Ok(State::Play),
        other => Err(CaptureError::InvalidState(other)),
    }
}

/// A bounded writer for a capture stream.
pub struct CaptureWriter<W: Write> {
    inner: W,
    records: usize,
    bytes: usize,
}

impl<W: Write> CaptureWriter<W> {
    /// Start a capture, writing the header immediately.
    pub fn new(mut inner: W) -> Result<Self, CaptureError> {
        inner.write_all(CAPTURE_MAGIC).map_err(CaptureError::io)?;
        inner
            .write_all(&CAPTURE_VERSION.to_le_bytes())
            .map_err(CaptureError::io)?;
        Ok(Self {
            inner,
            records: 0,
            bytes: CAPTURE_HEADER_LEN,
        })
    }

    /// Append one record. Every length is checked before a byte is written.
    pub fn push(&mut self, record: &CaptureRecord) -> Result<(), CaptureError> {
        let raw_len = record.raw.len();
        if raw_len > MAX_CAPTURE_PACKET {
            return Err(CaptureError::PacketTooLarge {
                len: raw_len,
                max: MAX_CAPTURE_PACKET,
            });
        }
        if raw_len == 0 {
            return Err(CaptureError::EmptyPacket);
        }
        // The id varint has to be there: a record that cannot name its packet
        // would decode as garbage downstream.
        packet_id(&record.raw)?;
        if self.records >= MAX_CAPTURE_RECORDS {
            return Err(CaptureError::TooManyRecords {
                count: self.records + 1,
                max: MAX_CAPTURE_RECORDS,
            });
        }
        let added = CAPTURE_RECORD_HEADER_LEN + raw_len;
        let total = self.bytes.saturating_add(added);
        if total > MAX_CAPTURE_BYTES {
            return Err(CaptureError::CaptureTooLarge {
                len: total,
                max: MAX_CAPTURE_BYTES,
            });
        }

        let mut header = [0u8; CAPTURE_RECORD_HEADER_LEN];
        header[0] = direction_byte(record.direction);
        header[1] = state_byte(record.state);
        header[2..10].copy_from_slice(&record.timestamp_ms.to_le_bytes());
        header[10..14].copy_from_slice(&(raw_len as u32).to_le_bytes());
        self.inner.write_all(&header).map_err(CaptureError::io)?;
        self.inner.write_all(&record.raw).map_err(CaptureError::io)?;
        self.records += 1;
        self.bytes = total;
        Ok(())
    }

    /// Records written so far.
    pub fn records(&self) -> usize {
        self.records
    }

    /// Bytes written so far, header included.
    pub fn bytes(&self) -> usize {
        self.bytes
    }

    /// Flush the sink and hand it back.
    pub fn finish(mut self) -> Result<W, CaptureError> {
        self.inner.flush().map_err(CaptureError::io)?;
        Ok(self.inner)
    }
}

/// A bounded reader for a capture stream.
pub struct CaptureReader<R: Read> {
    inner: R,
    records: usize,
    bytes: usize,
}

impl<R: Read> CaptureReader<R> {
    /// Read and validate the header.
    pub fn new(mut inner: R) -> Result<Self, CaptureError> {
        let mut header = [0u8; CAPTURE_HEADER_LEN];
        inner.read_exact(&mut header).map_err(|err| {
            if err.kind() == io::ErrorKind::UnexpectedEof {
                CaptureError::Truncated
            } else {
                CaptureError::io(err)
            }
        })?;
        if &header[..8] != CAPTURE_MAGIC {
            return Err(CaptureError::BadMagic);
        }
        let version = u16::from_le_bytes([header[8], header[9]]);
        if version != CAPTURE_VERSION {
            return Err(CaptureError::UnsupportedVersion(version));
        }
        Ok(Self {
            inner,
            records: 0,
            bytes: CAPTURE_HEADER_LEN,
        })
    }

    /// Read the next record, or `None` at a clean end of stream.
    ///
    /// A partial record header or a short body is [`CaptureError::Truncated`],
    /// never a silently short record.
    pub fn next_record(&mut self) -> Result<Option<CaptureRecord>, CaptureError> {
        let mut header = [0u8; CAPTURE_RECORD_HEADER_LEN];
        if !read_exact_or_eof(&mut self.inner, &mut header)? {
            return Ok(None);
        }
        if self.records >= MAX_CAPTURE_RECORDS {
            return Err(CaptureError::TooManyRecords {
                count: self.records + 1,
                max: MAX_CAPTURE_RECORDS,
            });
        }
        let direction = direction_from_byte(header[0])?;
        let state = state_from_byte(header[1])?;
        let timestamp_ms = u64::from_le_bytes(header[2..10].try_into().expect("8 bytes"));
        let len = u32::from_le_bytes(header[10..14].try_into().expect("4 bytes")) as usize;
        if len > MAX_CAPTURE_PACKET {
            return Err(CaptureError::PacketTooLarge {
                len,
                max: MAX_CAPTURE_PACKET,
            });
        }
        if len == 0 {
            return Err(CaptureError::EmptyPacket);
        }
        let total = self
            .bytes
            .saturating_add(CAPTURE_RECORD_HEADER_LEN)
            .saturating_add(len);
        if total > MAX_CAPTURE_BYTES {
            return Err(CaptureError::CaptureTooLarge {
                len: total,
                max: MAX_CAPTURE_BYTES,
            });
        }
        let mut raw = vec![0u8; len];
        self.inner
            .read_exact(&mut raw)
            .map_err(|err| {
                if err.kind() == io::ErrorKind::UnexpectedEof {
                    CaptureError::Truncated
                } else {
                    CaptureError::io(err)
                }
            })?;
        packet_id(&raw)?;
        self.records += 1;
        self.bytes = total;
        Ok(Some(CaptureRecord {
            direction,
            state,
            timestamp_ms,
            raw,
        }))
    }

    /// Every remaining record, bounded by the record cap.
    pub fn read_all(&mut self) -> Result<Vec<CaptureRecord>, CaptureError> {
        let mut records = Vec::new();
        while let Some(record) = self.next_record()? {
            records.push(record);
        }
        Ok(records)
    }
}

/// Read exactly `buf`, or report a clean end of stream when nothing was read.
fn read_exact_or_eof<R: Read>(reader: &mut R, buf: &mut [u8]) -> Result<bool, CaptureError> {
    let mut filled = 0;
    while filled < buf.len() {
        match reader.read(&mut buf[filled..]) {
            Ok(0) => {
                if filled == 0 {
                    return Ok(false);
                }
                return Err(CaptureError::Truncated);
            }
            Ok(read) => filled += read,
            Err(err) if err.kind() == io::ErrorKind::Interrupted => continue,
            Err(err) => return Err(CaptureError::io(err)),
        }
    }
    Ok(true)
}

/// Encode a whole capture to memory, bounded by [`MAX_CAPTURE_BYTES`].
pub fn encode_capture(records: &[CaptureRecord]) -> Result<Vec<u8>, CaptureError> {
    let mut writer = CaptureWriter::new(Vec::new())?;
    for record in records {
        writer.push(record)?;
    }
    writer.finish()
}

/// Decode a whole capture from memory, bounded by [`MAX_CAPTURE_BYTES`].
pub fn decode_capture(bytes: &[u8]) -> Result<Vec<CaptureRecord>, CaptureError> {
    if bytes.len() > MAX_CAPTURE_BYTES {
        return Err(CaptureError::CaptureTooLarge {
            len: bytes.len(),
            max: MAX_CAPTURE_BYTES,
        });
    }
    CaptureReader::new(bytes).and_then(|mut reader| reader.read_all())
}

/// Read a capture file from disk, refusing anything over [`MAX_CAPTURE_BYTES`]
/// before it is read into memory.
pub fn read_capture_file(path: &std::path::Path) -> Result<Vec<CaptureRecord>, CaptureError> {
    let mut file = std::fs::File::open(path).map_err(CaptureError::io)?;
    let len = file.metadata().map_err(CaptureError::io)?.len();
    if len > MAX_CAPTURE_BYTES as u64 {
        return Err(CaptureError::CaptureTooLarge {
            len: len as usize,
            max: MAX_CAPTURE_BYTES,
        });
    }
    let mut bytes = Vec::with_capacity(len as usize);
    file.read_to_end(&mut bytes).map_err(CaptureError::io)?;
    if bytes.len() > MAX_CAPTURE_BYTES {
        return Err(CaptureError::CaptureTooLarge {
            len: bytes.len(),
            max: MAX_CAPTURE_BYTES,
        });
    }
    decode_capture(&bytes)
}

/// Write a capture to disk.
pub fn write_capture_file(
    path: &std::path::Path,
    records: &[CaptureRecord],
) -> Result<usize, CaptureError> {
    let bytes = encode_capture(records)?;
    std::fs::write(path, &bytes).map_err(CaptureError::io)?;
    Ok(bytes.len())
}

/// Re-encode a capture and verify it matches the original bytes exactly.
///
/// Returns the re-emitted stream, which is what `replay` writes out.
pub fn replay_capture(
    original: &[u8],
    records: &[CaptureRecord],
) -> Result<Vec<u8>, CaptureError> {
    let replayed = encode_capture(records)?;
    if replayed == original {
        return Ok(replayed);
    }
    // Walk the original alongside one-record encodes so the failure names the
    // first record that diverged instead of a byte offset.
    let mut offset = CAPTURE_HEADER_LEN;
    for (index, record) in records.iter().enumerate() {
        let single = encode_capture(std::slice::from_ref(record))?;
        let record_bytes = &single[CAPTURE_HEADER_LEN..];
        let end = offset.saturating_add(record_bytes.len());
        if end > original.len() || original[offset..end] != *record_bytes {
            return Err(CaptureError::RoundTripMismatch { record: index });
        }
        offset = end;
    }
    Err(CaptureError::RoundTripMismatch {
        record: records.len(),
    })
}

/// A bounded lowercase hex preview of packet bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HexPreview {
    pub hex: String,
    /// Bytes covered by `hex`.
    pub shown: usize,
    /// Total bytes available.
    pub total: usize,
}

impl HexPreview {
    pub fn truncated(&self) -> bool {
        self.shown < self.total
    }
}

impl fmt::Display for HexPreview {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.hex)?;
        if self.truncated() {
            write!(f, "… ({} of {} bytes)", self.shown, self.total)?;
        }
        Ok(())
    }
}

/// Render at most [`HEX_PREVIEW_CAP`] bytes of `bytes` as lowercase hex.
pub fn hex_preview(bytes: &[u8]) -> HexPreview {
    hex_preview_capped(bytes, HEX_PREVIEW_CAP)
}

/// Render at most `cap` bytes of `bytes` as lowercase hex.
pub fn hex_preview_capped(bytes: &[u8], cap: usize) -> HexPreview {
    let shown = bytes.len().min(cap);
    let mut hex = String::with_capacity(shown * 2);
    for byte in &bytes[..shown] {
        use fmt::Write as _;
        let _ = write!(hex, "{byte:02x}");
    }
    HexPreview {
        hex,
        shown,
        total: bytes.len(),
    }
}
