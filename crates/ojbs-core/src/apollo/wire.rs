//! Additional protobuf wire primitives shared by the Apollo module codecs.
//!
//! Builds on the [`Reader`] and `put_*` helpers in `apollo.rs`: adds wire type 1 (fixed64 /
//! double), packed repeated scalars (proto3 default for numeric, bool and enum fields), and
//! bounded collection helpers. Read paths accept both packed and unpacked encodings for
//! repeated scalars, as protobuf parsers must.

use super::{
    put_bytes_field, put_message, put_tag, put_varint, zigzag_decode, ApolloError, Reader,
};

/// Hard cap on nesting depth for recursive messages (`Component`, `google.protobuf.Value`,
/// `Struct`, `ListValue`).
pub const MAX_DEPTH: u32 = 32;
/// Hard cap on items decoded into a single repeated field, map, or repeated string field.
pub const MAX_REPEATED_ITEMS: usize = 16_384;

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], ApolloError> {
        let end = self.pos.checked_add(n).ok_or(ApolloError::Truncated)?;
        if end > self.buf.len() {
            return Err(ApolloError::Truncated);
        }
        let buf: &'a [u8] = self.buf;
        let slice = &buf[self.pos..end];
        self.pos = end;
        Ok(slice)
    }

    pub(crate) fn fixed64(&mut self) -> Result<u64, ApolloError> {
        let raw = self.take(8)?;
        let mut bytes = [0u8; 8];
        bytes.copy_from_slice(raw);
        Ok(u64::from_le_bytes(bytes))
    }

    pub(crate) fn double(&mut self) -> Result<f64, ApolloError> {
        Ok(f64::from_bits(self.fixed64()?))
    }

    pub(crate) fn int32(&mut self) -> Result<i32, ApolloError> {
        // int32 on the wire is a sign-extended varint; the low 32 bits carry the value.
        Ok(self.varint()? as i32)
    }

    pub(crate) fn int64(&mut self) -> Result<i64, ApolloError> {
        Ok(self.varint()? as i64)
    }

    pub(crate) fn at_end(&self) -> bool {
        self.pos >= self.buf.len()
    }
}

/// Read a length-delimited submessage field, checking the wire type and slicing the body.
pub(crate) fn read_message<'a>(
    r: &mut Reader<'a>,
    field: u32,
    wire: u8,
) -> Result<&'a [u8], ApolloError> {
    super::expect_wire(field, wire, 2)?;
    r.bytes()
}

/// Reject a raw message body larger than the channel ceiling before decoding it.
pub(crate) fn guard_len(bytes: &[u8]) -> Result<(), ApolloError> {
    if bytes.len() > super::MAX_MESSAGE_BYTES {
        Err(ApolloError::TooLarge(bytes.len()))
    } else {
        Ok(())
    }
}

/// Fail closed before a repeated field or map grows past [`MAX_REPEATED_ITEMS`].
pub(crate) fn check_capacity(len: usize, add: usize) -> Result<(), ApolloError> {
    match len.checked_add(add) {
        Some(total) if total <= MAX_REPEATED_ITEMS => Ok(()),
        _ => Err(ApolloError::TooManyItems(len.saturating_add(add))),
    }
}

fn push_i32(out: &mut Vec<i32>, raw: u64, zigzag: bool) -> Result<(), ApolloError> {
    check_capacity(out.len(), 1)?;
    out.push(if zigzag { zigzag_decode(raw) } else { raw as i32 });
    Ok(())
}

/// Decode a repeated `int32`, `sint32`, or enum field (packed wire 2, or unpacked wire 0).
pub(crate) fn read_repeated_i32(
    r: &mut Reader,
    field: u32,
    wire: u8,
    out: &mut Vec<i32>,
    zigzag: bool,
) -> Result<(), ApolloError> {
    match wire {
        0 => push_i32(out, r.varint()?, zigzag),
        2 => {
            let body = r.bytes()?;
            let mut sub = Reader::new(body);
            while !sub.at_end() {
                push_i32(out, sub.varint()?, zigzag)?;
            }
            Ok(())
        }
        other => Err(ApolloError::WrongWireType { field, expected: 2, got: other }),
    }
}

/// Decode a repeated `float` field (packed wire 2, or unpacked wire 5).
pub(crate) fn read_repeated_f32(
    r: &mut Reader,
    field: u32,
    wire: u8,
    out: &mut Vec<f32>,
) -> Result<(), ApolloError> {
    match wire {
        5 => {
            check_capacity(out.len(), 1)?;
            out.push(r.float()?);
            Ok(())
        }
        2 => {
            let body = r.bytes()?;
            if body.len() % 4 != 0 {
                return Err(ApolloError::Truncated);
            }
            let count = body.len() / 4;
            check_capacity(out.len(), count)?;
            for chunk in body.chunks_exact(4) {
                let mut raw = [0u8; 4];
                raw.copy_from_slice(chunk);
                out.push(f32::from_le_bytes(raw));
            }
            Ok(())
        }
        other => Err(ApolloError::WrongWireType { field, expected: 2, got: other }),
    }
}

/// Decode a repeated `bool` field (packed wire 2, or unpacked wire 0).
pub(crate) fn read_repeated_bool(
    r: &mut Reader,
    field: u32,
    wire: u8,
    out: &mut Vec<bool>,
) -> Result<(), ApolloError> {
    match wire {
        0 => {
            check_capacity(out.len(), 1)?;
            out.push(r.varint()? != 0);
            Ok(())
        }
        2 => {
            let body = r.bytes()?;
            let mut sub = Reader::new(body);
            while !sub.at_end() {
                check_capacity(out.len(), 1)?;
                out.push(sub.varint()? != 0);
            }
            Ok(())
        }
        other => Err(ApolloError::WrongWireType { field, expected: 2, got: other }),
    }
}

/// Read one `repeated string` element (wire 2) into `out`, enforcing the item cap.
pub(crate) fn read_repeated_string(
    r: &mut Reader,
    field: u32,
    wire: u8,
    out: &mut Vec<String>,
) -> Result<(), ApolloError> {
    super::expect_wire(field, wire, 2)?;
    check_capacity(out.len(), 1)?;
    out.push(r.string()?);
    Ok(())
}

/// `bytes` (proto3 implicit presence: an empty value is omitted).
pub(crate) fn put_bytes(out: &mut Vec<u8>, field: u32, value: &[u8]) {
    if !value.is_empty() {
        super::put_bytes_field(out, field, value);
    }
}

/// `int64` (varint, sign-extended for negative values). Default 0 is omitted.
pub(crate) fn put_int64(out: &mut Vec<u8>, field: u32, value: i64) {
    if value != 0 {
        put_tag(out, field, 0);
        put_varint(out, value as u64);
    }
}

/// `fixed64` (wire type 1, little-endian). Callers decide whether zero is omitted.
pub(crate) fn put_fixed64(out: &mut Vec<u8>, field: u32, value: u64) {
    put_tag(out, field, 1);
    out.extend_from_slice(&value.to_le_bytes());
}

/// `double` (wire type 1). Proto3 implicit presence: `0.0` is omitted.
pub(crate) fn put_double(out: &mut Vec<u8>, field: u32, value: f64) {
    if value != 0.0 {
        put_double_always(out, field, value);
    }
}

/// `double` with explicit presence (oneof members such as `google.protobuf.Value.number_value`).
pub(crate) fn put_double_always(out: &mut Vec<u8>, field: u32, value: f64) {
    put_fixed64(out, field, value.to_bits());
}

/// `string` with oneof presence: written even when empty.
pub(crate) fn put_string_always(out: &mut Vec<u8>, field: u32, value: &str) {
    put_bytes_field(out, field, value.as_bytes());
}

/// Packed `repeated int32` / enum field. Empty vectors emit nothing (proto3 default).
pub(crate) fn put_packed_i32(out: &mut Vec<u8>, field: u32, values: &[i32]) {
    if values.is_empty() {
        return;
    }
    let mut body = Vec::new();
    for &value in values {
        // Negative int32/enum values are sign-extended to ten-byte varints, matching Java.
        put_varint(&mut body, value as i64 as u64);
    }
    put_message(out, field, &body);
}

/// Packed `repeated float` field. Empty vectors emit nothing.
pub(crate) fn put_packed_f32(out: &mut Vec<u8>, field: u32, values: &[f32]) {
    if values.is_empty() {
        return;
    }
    let mut body = Vec::new();
    for &value in values {
        put_float_element(&mut body, value);
    }
    put_message(out, field, &body);
}

/// Packed `repeated bool` field. Empty vectors emit nothing.
pub(crate) fn put_packed_bool(out: &mut Vec<u8>, field: u32, values: &[bool]) {
    if values.is_empty() {
        return;
    }
    let mut body = Vec::new();
    for &value in values {
        put_varint(&mut body, value as u64);
    }
    put_message(out, field, &body);
}

fn put_float_element(out: &mut Vec<u8>, value: f32) {
    out.extend_from_slice(&value.to_le_bytes());
}
