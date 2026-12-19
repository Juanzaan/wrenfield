//! The two packet-stream framings.
//!
//! **Upstream `.mcpr`** - `recording.tmcpr`, one record after another:
//!
//! ```text
//! int32 time_ms        big endian
//! int32 length         big endian, bytes of the payload that follows
//! varint packet_id     ReplayStudio registry id
//! body                 packet fields
//! ```
//!
//! **Lunar Rewind** - `packets.dat`, one record after another:
//!
//! ```text
//! varint compressed_length
//! varint uncompressed_length    only for zstd / lz4 / dynamic
//! bytes  compressed_length      zlib stream, or raw when not a zlib stream
//! int16  seek record            big endian, total bytes of this record
//! ```
//!
//! The payload after inflation is `varint event_id` + body, where `event_id` is
//! an ordinal into [`crate::registry::LUNAR_EVENTS`].
//!
//! The trailing 2 bytes are the reverse-playback record: standing at the start
//! of record *N*, the two bytes immediately before it are the total length of
//! record *N-1*, so `start(N-1) = start(N) - seek`. A record longer than 65535
//! bytes cannot fit in the field; the writer stores `0xFFFF` and the reader
//! falls back to [`record_offsets`], which walks the headers forward.

use crate::codec::{self, Compression};
use crate::error::{ReplayError, Result};
use crate::limits::Limits;
use crate::registry::{RAW_NETWORK, TICK_MARKER};

/// Length stored in the seek record when the real length does not fit.
pub const SEEK_OVERFLOW: u16 = 0xffff;

/// A record to write, format-neutral.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StreamRecord {
    pub time_ms: i64,
    pub packet_id: i32,
    pub body: Vec<u8>,
}

impl StreamRecord {
    pub fn new(time_ms: i64, packet_id: i32, body: Vec<u8>) -> Self {
        Self {
            time_ms,
            packet_id,
            body,
        }
    }

    /// The `varint packet_id + body` payload both formats store.
    pub fn encode_payload(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.body.len() + 5);
        ojbs_proto::varint::write_varint(&mut out, self.packet_id);
        out.extend_from_slice(&self.body);
        out
    }
}

/// Split `varint packet_id + body`.
fn split_payload(payload: &[u8]) -> Result<(i32, Vec<u8>)> {
    let (packet_id, used) = ojbs_proto::varint::read_varint(payload).map_err(|e| {
        ReplayError::Format(format!("packet id: {e}"))
    })?;
    Ok((packet_id, payload[used..].to_vec()))
}

// ---------------------------------------------------------------------------
// Upstream .mcpr
// ---------------------------------------------------------------------------

/// One `recording.tmcpr` record.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct McprRecord {
    pub index: usize,
    pub time_ms: i32,
    pub packet_id: i32,
    pub body: Vec<u8>,
    /// Bytes the record occupies in the stream, header included.
    pub len: usize,
}

/// Iterator over `recording.tmcpr`. Owns its bytes so it can be handed out from
/// a reader without borrowing the archive.
#[derive(Debug, Clone)]
pub struct McprRecords {
    data: Vec<u8>,
    pos: usize,
    index: usize,
    limits: Limits,
    done: bool,
}

impl McprRecords {
    pub fn new(data: Vec<u8>, limits: Limits) -> Self {
        Self {
            data,
            pos: 0,
            index: 0,
            limits,
            done: false,
        }
    }

    pub fn data(&self) -> &[u8] {
        &self.data
    }

    pub fn position(&self) -> usize {
        self.pos
    }

    pub fn remaining(&self) -> usize {
        self.data.len().saturating_sub(self.pos)
    }
}

impl Iterator for McprRecords {
    type Item = Result<McprRecord>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.done || self.pos >= self.data.len() {
            return None;
        }
        match read_mcpr_record(&self.data, self.pos, self.index, &self.limits) {
            Ok(record) => {
                self.pos += record.len;
                self.index += 1;
                Some(Ok(record))
            }
            Err(err) => {
                // Fail closed: one bad record stops the stream instead of
                // resynchronising on garbage.
                self.done = true;
                Some(Err(err))
            }
        }
    }
}

fn read_mcpr_record(
    data: &[u8],
    pos: usize,
    index: usize,
    limits: &Limits,
) -> Result<McprRecord> {
    const HEADER: usize = 8;
    if pos + HEADER > data.len() {
        return Err(ReplayError::Truncated {
            what: "mcpr record header",
            needed: pos + HEADER,
            remaining: data.len(),
        });
    }
    let time_ms = i32::from_be_bytes([data[pos], data[pos + 1], data[pos + 2], data[pos + 3]]);
    let length = i32::from_be_bytes([data[pos + 4], data[pos + 5], data[pos + 6], data[pos + 7]]);
    if length < 0 {
        return Err(ReplayError::Format(format!(
            "mcpr record {index}: negative length {length}"
        )));
    }
    let length = length as usize;
    limits.check("mcpr record", length, limits.max_inflated_record)?;
    let start = pos + HEADER;
    let end = start + length;
    if end > data.len() {
        return Err(ReplayError::Truncated {
            what: "mcpr record payload",
            needed: end,
            remaining: data.len(),
        });
    }
    let (packet_id, body) = split_payload(&data[start..end])?;
    Ok(McprRecord {
        index,
        time_ms,
        packet_id,
        body,
        len: HEADER + length,
    })
}

/// Encode a `recording.tmcpr` body.
pub fn encode_mcpr(records: &[StreamRecord]) -> Result<Vec<u8>> {    let mut out = Vec::new();
    for (index, record) in records.iter().enumerate() {
        let time = i32::try_from(record.time_ms).map_err(|_| {
            ReplayError::Format(format!(
                "record {index}: time {} ms does not fit the 32-bit mcpr timestamp",
                record.time_ms
            ))
        })?;
        let payload = record.encode_payload();
        let length = i32::try_from(payload.len())
            .map_err(|_| ReplayError::Format(format!("record {index}: payload too long")))?;
        out.extend_from_slice(&time.to_be_bytes());
        out.extend_from_slice(&length.to_be_bytes());
        out.extend_from_slice(&payload);
    }
    Ok(out)
}

/// Records in a `recording.tmcpr`, walking 8-byte headers only. Nothing is
/// decoded beyond the length field, so this fails closed on a truncated tail
/// without paying for payload parsing.
pub fn count_mcpr_records(data: &[u8], limits: &Limits) -> Result<usize> {
    let mut pos = 0usize;
    let mut count = 0usize;
    while pos < data.len() {
        if count > limits.max_records {
            return Err(ReplayError::Bounds {
                what: "mcpr records",
                len: count,
                max: limits.max_records,
            });
        }
        if pos + 8 > data.len() {
            return Err(ReplayError::Truncated {
                what: "mcpr record header",
                needed: pos + 8,
                remaining: data.len(),
            });
        }
        let length = i32::from_be_bytes([data[pos + 4], data[pos + 5], data[pos + 6], data[pos + 7]]);
        if length < 0 {
            return Err(ReplayError::Format(format!(
                "mcpr record {count}: negative length {length}"
            )));
        }
        limits.check("mcpr record", length as usize, limits.max_inflated_record)?;
        let next = pos + 8 + length as usize;
        if next > data.len() {
            return Err(ReplayError::Truncated {
                what: "mcpr record payload",
                needed: next,
                remaining: data.len(),
            });
        }
        pos = next;
        count += 1;
    }
    Ok(count)
}

// ---------------------------------------------------------------------------
// Lunar Rewind
// ---------------------------------------------------------------------------

/// One `packets.dat` record.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RewindRecord {
    pub index: usize,
    /// Byte offset of the record inside the stream.
    pub offset: usize,
    /// Total bytes: header + compressed payload + seek record.
    pub len: usize,
    /// Algorithm actually used for this record (`dynamic` already resolved).
    pub compression: Compression,
    /// Declared uncompressed length, when the framing carries it.
    pub raw_len: Option<usize>,
    pub packet_id: i32,
    pub body: Vec<u8>,
    /// The trailing 2-byte seek record, verbatim.
    pub seek: u16,
}

impl RewindRecord {
    /// Whether the trailing seek record equals this record's real length.
    pub fn seek_matches(&self) -> bool {
        usize::from(self.seek) == self.len
    }
}

/// Iterator over `packets.dat`. Owns its bytes; see [`McprRecords`].
#[derive(Debug, Clone)]
pub struct RewindRecords {
    data: Vec<u8>,
    pos: usize,
    index: usize,
    compression: Compression,
    limits: Limits,
    done: bool,
}

impl RewindRecords {
    pub fn new(data: Vec<u8>, compression: Compression, limits: Limits) -> Self {
        Self {
            data,
            pos: 0,
            index: 0,
            compression,
            limits,
            done: false,
        }
    }

    pub fn data(&self) -> &[u8] {
        &self.data
    }

    pub fn position(&self) -> usize {
        self.pos
    }

    pub fn remaining(&self) -> usize {
        self.data.len().saturating_sub(self.pos)
    }

    pub fn compression(&self) -> &Compression {
        &self.compression
    }
}

impl Iterator for RewindRecords {
    type Item = Result<RewindRecord>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.done || self.pos >= self.data.len() {
            return None;
        }
        match read_rewind_record(&self.data, self.pos, self.index, &self.compression, &self.limits) {
            Ok(record) => {
                self.pos += record.len;
                self.index += 1;
                Some(Ok(record))
            }
            Err(err) => {
                self.done = true;
                Some(Err(err))
            }
        }
    }
}

fn read_rewind_record(
    data: &[u8],
    pos: usize,
    index: usize,
    compression: &Compression,
    limits: &Limits,
) -> Result<RewindRecord> {
    let (compressed_len, used) = ojbs_proto::varint::read_varint(&data[pos..])
        .map_err(|e| ReplayError::Format(format!("record {index}: length: {e}")))?;
    if compressed_len < 0 {
        return Err(ReplayError::Format(format!(
            "record {index}: negative compressed length {compressed_len}"
        )));
    }
    let compressed_len = compressed_len as usize;
    let mut header = used;

    let raw_len = if compression.stores_raw_len() {
        let (raw, used) = ojbs_proto::varint::read_varint(&data[pos + header..])
            .map_err(|e| ReplayError::Format(format!("record {index}: raw length: {e}")))?;
        if raw < 0 {
            return Err(ReplayError::Format(format!(
                "record {index}: negative raw length {raw}"
            )));
        }
        header += used;
        Some(raw as usize)
    } else {
        None
    };

    limits.check("rewind record", compressed_len, limits.max_inflated_record)?;

    let start = pos + header;
    let end = start + compressed_len;
    let total = end + 2;
    if total > data.len() {
        return Err(ReplayError::Truncated {
            what: "rewind record",
            needed: total,
            remaining: data.len(),
        });
    }
    let seek = u16::from_be_bytes([data[end], data[end + 1]]);
    let resolved = compression.resolve(raw_len.unwrap_or(0));
    let inflated = codec::decompress(&resolved, &data[start..end], raw_len, limits)?;
    let (packet_id, body) = split_payload(&inflated)?;

    Ok(RewindRecord {
        index,
        offset: pos,
        len: total - pos,
        compression: resolved,
        raw_len,
        packet_id,
        body,
        seek,
    })
}

/// Offsets of every record in a `packets.dat`, found by walking headers only -
/// no inflation. This is the fallback for reverse stepping when a record is too
/// long for the 2-byte seek record.
pub fn record_offsets(data: &[u8], compression: &Compression, limits: &Limits) -> Result<Vec<usize>> {
    let mut offsets = Vec::new();
    let mut pos = 0usize;
    while pos < data.len() {
        if offsets.len() > limits.max_records {
            return Err(ReplayError::Bounds {
                what: "rewind records",
                len: offsets.len(),
                max: limits.max_records,
            });
        }
        offsets.push(pos);

        let (compressed_len, used) = ojbs_proto::varint::read_varint(&data[pos..])
            .map_err(|e| ReplayError::Format(format!("record at {pos}: length: {e}")))?;
        if compressed_len < 0 {
            return Err(ReplayError::Format(format!(
                "record at {pos}: negative length {compressed_len}"
            )));
        }
        let mut header = used;
        if compression.stores_raw_len() {
            let (raw, used) = ojbs_proto::varint::read_varint(&data[pos + header..])
                .map_err(|e| ReplayError::Format(format!("record at {pos}: raw length: {e}")))?;
            if raw < 0 {
                return Err(ReplayError::Format(format!(
                    "record at {pos}: negative raw length {raw}"
                )));
            }
            header += used;
        }
        let next = pos + header + compressed_len as usize + 2;
        if next > data.len() || next <= pos {
            return Err(ReplayError::Truncated {
                what: "rewind record",
                needed: next,
                remaining: data.len(),
            });
        }
        pos = next;
    }
    Ok(offsets)
}

/// Step backwards one record using the trailing seek record.
///
/// Fails when the trailer is the overflow marker or does not land on a smaller
/// offset; callers then use [`record_offsets`].
pub fn record_start_before(data: &[u8], pos: usize) -> Result<usize> {
    if pos < 2 || pos > data.len() {
        return Err(ReplayError::Format(format!(
            "cannot seek back from offset {pos} of {} bytes",
            data.len()
        )));
    }
    let seek = u16::from_be_bytes([data[pos - 2], data[pos - 1]]);
    if seek == 0 || seek == SEEK_OVERFLOW || usize::from(seek) > pos {
        return Err(ReplayError::Format(format!(
            "seek record {seek} at {pos} is not a usable back-step"
        )));
    }
    Ok(pos - usize::from(seek))
}

/// Encode a `packets.dat` body.
///
/// `tick_markers` interleaves a `TickMarker` event whenever the timestamp
/// changes, because the Rewind framing carries no per-record time. The marker
/// body is one VarLong of milliseconds since the recording start.
pub fn encode_rewind(
    records: &[StreamRecord],
    compression: &Compression,
    level: u32,
    tick_markers: bool,
) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    let mut last_time: Option<i64> = None;
    for record in records {
        if tick_markers && last_time != Some(record.time_ms) {
            let payload = StreamRecord::new(record.time_ms, TICK_MARKER, encode_tick_marker(record.time_ms))
                .encode_payload();
            push_rewind_record(&mut out, &payload, compression, level)?;
            last_time = Some(record.time_ms);
        }
        let payload = record.encode_payload();
        push_rewind_record(&mut out, &payload, compression, level)?;
    }
    Ok(out)
}

fn push_rewind_record(
    out: &mut Vec<u8>,
    payload: &[u8],
    compression: &Compression,
    level: u32,
) -> Result<()> {
    let start = out.len();
    let packed = codec::compress(compression, payload, level)?;
    ojbs_proto::varint::write_varint(out, packed.len() as i32);
    if compression.stores_raw_len() {
        ojbs_proto::varint::write_varint(out, payload.len() as i32);
    }
    out.extend_from_slice(&packed);
    let total = out.len() - start + 2;
    let seek = u16::try_from(total).unwrap_or(SEEK_OVERFLOW);
    out.extend_from_slice(&seek.to_be_bytes());
    Ok(())
}

/// Number of records [`encode_rewind`] emits for `records`.
pub fn rewind_record_count(records: &[StreamRecord], tick_markers: bool) -> usize {
    if !tick_markers {
        return records.len();
    }
    let mut markers = 0usize;
    let mut last: Option<i64> = None;
    for record in records {
        if last != Some(record.time_ms) {
            markers += 1;
            last = Some(record.time_ms);
        }
    }
    records.len() + markers
}

/// `TickMarker` body: one VarLong of milliseconds.
pub fn encode_tick_marker(time_ms: i64) -> Vec<u8> {
    let mut out = Vec::with_capacity(10);
    ojbs_proto::varint::write_varlong(&mut out, time_ms);
    out
}

/// Read a `TickMarker` body. An empty body means "time unknown".
pub fn decode_tick_marker(body: &[u8]) -> Result<Option<i64>> {
    if body.is_empty() {
        return Ok(None);
    }
    let (value, _) = ojbs_proto::varint::read_varlong(body)
        .map_err(|e| ReplayError::Format(format!("tick marker: {e}")))?;
    Ok(Some(value))
}

/// Whether a record is the generic Minecraft carrier.
pub fn is_raw_network(packet_id: i32) -> bool {
    packet_id == RAW_NETWORK
}

#[cfg(test)]
mod tests {
    use super::*;

    fn limits() -> Limits {
        Limits::default()
    }

    fn sample() -> Vec<StreamRecord> {
        vec![
            StreamRecord::new(0, RAW_NETWORK, vec![0x00, 0x01, 0x02]),
            StreamRecord::new(50, RAW_NETWORK, vec![0x03, 0x04]),
            StreamRecord::new(50, RAW_NETWORK, vec![]),
            StreamRecord::new(120, RAW_NETWORK, vec![0xff; 300]),
        ]
    }

    #[test]
    fn mcpr_round_trips() {
        let records = sample();
        let bytes = encode_mcpr(&records).unwrap();
        let decoded: Vec<McprRecord> = McprRecords::new(bytes, limits())
            .collect::<Result<Vec<_>>>()
            .unwrap();
        assert_eq!(decoded.len(), records.len());
        for (record, source) in decoded.iter().zip(records.iter()) {
            assert_eq!(record.time_ms, source.time_ms as i32);
            assert_eq!(record.packet_id, source.packet_id);
            assert_eq!(record.body, source.body);
        }
        assert_eq!(decoded[0].len, 8 + 1 + 3);
    }

    #[test]
    fn mcpr_fails_closed() {
        let mut bytes = encode_mcpr(&sample()).unwrap();
        bytes.truncate(bytes.len() - 3);
        let mut iter = McprRecords::new(bytes, limits());
        assert!(iter.next().unwrap().is_ok());
        assert!(iter.next().unwrap().is_ok());
        assert!(iter.next().unwrap().is_ok());
        assert!(matches!(iter.next(), Some(Err(ReplayError::Truncated { .. }))));
        assert!(iter.next().is_none());

        // Negative length.
        let mut bytes = vec![0, 0, 0, 0];
        bytes.extend_from_slice(&(-4i32).to_be_bytes());
        assert!(matches!(
            McprRecords::new(bytes, limits()).next(),
            Some(Err(ReplayError::Format(_)))
        ));

        // Length past the cap.
        let mut bytes = vec![0, 0, 0, 0];
        bytes.extend_from_slice(&((1i32 << 30).to_be_bytes()));
        assert!(matches!(
            McprRecords::new(bytes, limits()).next(),
            Some(Err(ReplayError::Bounds { .. }))
        ));

        // A payload with no packet id varint.
        let mut bytes = vec![0, 0, 0, 0, 0, 0, 0, 1, 0xff];
        bytes.push(0xff);
        assert!(matches!(
            McprRecords::new(bytes, limits()).next(),
            Some(Err(_))
        ));
    }

    #[test]
    fn rewind_round_trips_with_zlib() {
        let records = sample();
        let bytes = encode_rewind(&records, &Compression::Zlib, 1, true).unwrap();
        let decoded: Vec<RewindRecord> = RewindRecords::new(bytes, Compression::Zlib, limits())
            .collect::<Result<Vec<_>>>()
            .unwrap();
        // One TickMarker before each time change: 0, 50, 120 - three markers
        // for four records.
        assert_eq!(decoded.len(), records.len() + 3);
        assert_eq!(decoded[0].packet_id, TICK_MARKER);
        assert_eq!(decode_tick_marker(&decoded[0].body).unwrap(), Some(0));
        assert_eq!(decoded[1].packet_id, RAW_NETWORK);
        assert_eq!(decoded[1].body, vec![0x00, 0x01, 0x02]);
        let markers: Vec<Option<i64>> = decoded
            .iter()
            .filter(|r| r.packet_id == TICK_MARKER)
            .map(|r| decode_tick_marker(&r.body).unwrap())
            .collect();
        assert_eq!(markers, vec![Some(0), Some(50), Some(120)]);
    }

    #[test]
    fn rewind_seek_records_point_at_the_previous_record() {
        let bytes = encode_rewind(&sample(), &Compression::Zlib, 1, true).unwrap();
        let offsets = record_offsets(&bytes, &Compression::Zlib, &limits()).unwrap();
        assert!(offsets.len() > 1);
        for offset in offsets.iter().copied() {
            let record = read_rewind_record(&bytes, offset, 0, &Compression::Zlib, &limits()).unwrap();
            assert!(record.seek_matches(), "record at {offset} seek {} vs len {}", record.seek, record.len);
        }
        // Walking backwards from the end lands exactly on every offset.
        let mut pos = *offsets.last().unwrap();
        for expected in offsets.iter().rev().skip(1) {
            pos = record_start_before(&bytes, pos).unwrap();
            assert_eq!(pos, *expected);
        }
        assert_eq!(pos, 0);
    }

    #[test]
    fn seek_record_falls_back_for_oversized_records() {
        // A record bigger than 65535 bytes stores the overflow marker. Stepping
        // back *from* the next record cannot use the trailer, and the header
        // walk is the way round it. The payload is incompressible so zlib
        // cannot shrink it under the field limit.
        let mut state = 0x2545_f491_4f6c_dd1du64;
        let big: Vec<u8> = (0..80_000)
            .map(|_| {
                state ^= state << 13;
                state ^= state >> 7;
                state ^= state << 17;
                (state >> 24) as u8
            })
            .collect();
        let records = vec![
            StreamRecord::new(0, RAW_NETWORK, vec![1, 2, 3]),
            StreamRecord::new(1, RAW_NETWORK, big),
            StreamRecord::new(2, RAW_NETWORK, vec![9]),
        ];
        let bytes = encode_rewind(&records, &Compression::Zlib, 1, false).unwrap();
        let offsets = record_offsets(&bytes, &Compression::Zlib, &limits()).unwrap();
        assert_eq!(offsets.len(), 3);

        let second = read_rewind_record(&bytes, offsets[1], 1, &Compression::Zlib, &limits()).unwrap();
        assert_eq!(second.seek, SEEK_OVERFLOW);
        assert!(!second.seek_matches());
        assert_eq!(second.body.len(), 80_000);

        // The record before the oversized one still seeks normally; the one
        // after it cannot.
        assert_eq!(record_start_before(&bytes, offsets[1]).unwrap(), offsets[0]);
        assert!(record_start_before(&bytes, offsets[2]).is_err());
    }

    #[test]
    fn rewind_fails_closed() {
        let bytes = encode_rewind(&sample(), &Compression::Zlib, 1, true).unwrap();

        // Truncated tail.
        let mut cut = bytes.clone();
        cut.truncate(cut.len() - 1);
        let last = RewindRecords::new(cut, Compression::Zlib, limits())
            .collect::<Result<Vec<_>>>()
            .unwrap_err();
        assert!(matches!(last, ReplayError::Truncated { .. }));

        // Garbage: a huge declared length.
        let mut huge = Vec::new();
        ojbs_proto::varint::write_varint(&mut huge, 1 << 28);
        huge.extend_from_slice(&[0u8; 4]);
        assert!(matches!(
            RewindRecords::new(huge, Compression::Zlib, limits()).next(),
            Some(Err(ReplayError::Bounds { .. }))
        ));

        // Negative length.
        let mut negative = Vec::new();
        ojbs_proto::varint::write_varint(&mut negative, -1);
        negative.extend_from_slice(&[0u8; 4]);
        assert!(matches!(
            RewindRecords::new(negative, Compression::Zlib, limits()).next(),
            Some(Err(ReplayError::Format(_)))
        ));

        // A record whose bytes are not a zlib stream is taken raw, so corrupt
        // framing shows up as a broken packet id instead of a panic.
        let mut corrupt = Vec::new();
        ojbs_proto::varint::write_varint(&mut corrupt, 2);
        corrupt.extend_from_slice(&[0xde, 0xad]);
        corrupt.extend_from_slice(&[0, 1]);
        assert!(matches!(
            RewindRecords::new(corrupt, Compression::Zlib, limits()).next(),
            Some(Err(_))
        ));
    }

    #[test]
    fn tick_markers_round_trip_and_tolerate_empty_bodies() {
        assert_eq!(decode_tick_marker(&encode_tick_marker(0)).unwrap(), Some(0));
        assert_eq!(
            decode_tick_marker(&encode_tick_marker(9_999_999)).unwrap(),
            Some(9_999_999)
        );
        assert_eq!(decode_tick_marker(&[]).unwrap(), None);
    }
}
