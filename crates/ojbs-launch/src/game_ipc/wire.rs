//! Bounded protobuf wire codec shared by the GameIPC message modules.
//!
//! The workspace has no `prost`/`protoc` pipeline, so the GameIPC schemas are
//! encoded by hand on top of this small codec:
//!
//! - [`Reader`] walks one frame; [`Writer`] appends typed fields.
//! - Every length-delimited field is checked against the bytes that remain
//!   before it is sliced, varints are capped at 10 bytes, field numbers at
//!   2^29-1, and a frame at [`Limits::max_bytes`] (1 MiB by default). Hostile
//!   input fails closed with [`WireError`]: nothing panics and nothing
//!   allocates from an unchecked length.
//! - Unknown fields are skipped, not rejected, so a newer peer can add fields.
//! - [`GameIpcMessage`] is the encode/decode contract; the [`message!`] macro
//!   generates a struct and its implementation from a compact field table.

use std::fmt;

/// Largest legal protobuf field number (29 bits).
pub const MAX_FIELD_NUMBER: u32 = (1 << 29) - 1;

/// Decode limits applied to one frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    /// Largest accepted frame, checked before any allocation.
    pub max_bytes: usize,
    /// Largest number of fields accepted in one message.
    pub max_fields: usize,
    /// Largest nesting depth accepted through [`Reader::child`].
    pub max_depth: u32,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            max_bytes: 1024 * 1024,
            max_fields: 1024,
            max_depth: 32,
        }
    }
}

/// Why a protobuf payload was rejected.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WireError {
    /// The frame is larger than the codec limit.
    TooLarge { len: usize, max: usize },
    /// The payload ended in the middle of a field.
    Truncated,
    /// A varint ran past 10 bytes or overflowed 64 bits.
    InvalidVarint,
    /// Wire type 3/4 (groups) or a value above 5.
    InvalidWireType(u8),
    /// Field number 0 is not legal.
    FieldNumberZero,
    /// Field number above 2^29-1.
    FieldNumberTooLarge(u64),
    /// More fields than the codec limit allows.
    TooManyFields { max: usize },
    /// A length-delimited field claimed more bytes than remain.
    LengthOutOfRange { len: u64, remaining: usize },
    /// A `string` field was not valid UTF-8.
    InvalidUtf8,
    /// A field arrived with the wrong protobuf wire type.
    WrongWireType { field: u32, expected: u8, got: u8 },
    /// Nesting deeper than the codec limit.
    NestedTooDeep { max: u32 },
}

impl fmt::Display for WireError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            WireError::TooLarge { len, max } => {
                write!(f, "frame of {len} bytes exceeds the {max}-byte limit")
            }
            WireError::Truncated => write!(f, "frame is truncated"),
            WireError::InvalidVarint => write!(f, "varint is longer than 10 bytes"),
            WireError::InvalidWireType(wire) => write!(f, "wire type {wire} is invalid"),
            WireError::FieldNumberZero => write!(f, "field number 0 is invalid"),
            WireError::FieldNumberTooLarge(number) => {
                write!(f, "field number {number} exceeds 2^29-1")
            }
            WireError::TooManyFields { max } => {
                write!(f, "message has more than {max} fields")
            }
            WireError::LengthOutOfRange { len, remaining } => write!(
                f,
                "field claims {len} bytes but only {remaining} remain"
            ),
            WireError::InvalidUtf8 => write!(f, "string field is not valid UTF-8"),
            WireError::WrongWireType {
                field,
                expected,
                got,
            } => write!(
                f,
                "field {field} has wire type {got}, expected {expected}"
            ),
            WireError::NestedTooDeep { max } => {
                write!(f, "message nests deeper than {max} levels")
            }
        }
    }
}

impl std::error::Error for WireError {}

/// Reject a field whose wire type is not the one the schema expects.
pub fn expect_wire(field: u32, wire: u8, expected: u8) -> Result<(), WireError> {
    if wire == expected {
        Ok(())
    } else {
        Err(WireError::WrongWireType {
            field,
            expected,
            got: wire,
        })
    }
}

/// Cursor over one protobuf message body.
#[derive(Debug)]
pub struct Reader<'a> {
    buf: &'a [u8],
    pos: usize,
    fields: usize,
    limits: Limits,
    depth: u32,
}

impl<'a> Reader<'a> {
    /// Open a reader over a frame with the default limits.
    pub fn new(buf: &'a [u8]) -> Result<Self, WireError> {
        Self::with_limits(buf, Limits::default())
    }

    /// Open a reader over a frame, rejecting it up front if it is too large.
    pub fn with_limits(buf: &'a [u8], limits: Limits) -> Result<Self, WireError> {
        if buf.len() > limits.max_bytes {
            return Err(WireError::TooLarge {
                len: buf.len(),
                max: limits.max_bytes,
            });
        }
        Ok(Self {
            buf,
            pos: 0,
            fields: 0,
            limits,
            depth: 0,
        })
    }

    /// True when every byte of the message has been consumed.
    pub fn at_end(&self) -> bool {
        self.pos >= self.buf.len()
    }

    /// Bytes consumed so far.
    pub fn position(&self) -> usize {
        self.pos
    }

    /// Next field as `(field number, wire type)`, or `None` at the end.
    pub fn tag(&mut self) -> Result<Option<(u32, u8)>, WireError> {
        if self.at_end() {
            return Ok(None);
        }
        let key = self.varint()?;
        let field = (key >> 3) as u32;
        if field == 0 {
            return Err(WireError::FieldNumberZero);
        }
        if u64::from(field) > u64::from(MAX_FIELD_NUMBER) {
            return Err(WireError::FieldNumberTooLarge(u64::from(field)));
        }
        self.fields += 1;
        if self.fields > self.limits.max_fields {
            return Err(WireError::TooManyFields {
                max: self.limits.max_fields,
            });
        }
        Ok(Some((field, (key & 7) as u8)))
    }

    /// Read a base-128 varint, at most 10 bytes.
    pub fn varint(&mut self) -> Result<u64, WireError> {
        let mut value = 0u64;
        for shift in 0..10 {
            let byte = *self.buf.get(self.pos).ok_or(WireError::Truncated)?;
            self.pos += 1;
            if shift == 9 && byte > 1 {
                return Err(WireError::InvalidVarint);
            }
            value |= u64::from(byte & 0x7f) << (shift * 7);
            if byte & 0x80 == 0 {
                return Ok(value);
            }
        }
        Err(WireError::InvalidVarint)
    }

    /// Read a length-delimited field, bounded by the bytes that remain.
    pub fn bytes(&mut self) -> Result<&'a [u8], WireError> {
        let len = self.varint()?;
        let remaining = self.buf.len() - self.pos;
        if len > remaining as u64 {
            return Err(WireError::LengthOutOfRange { len, remaining });
        }
        self.take(len as usize)
    }

    /// Read a UTF-8 string field.
    pub fn string(&mut self) -> Result<String, WireError> {
        let bytes = self.bytes()?;
        std::str::from_utf8(bytes)
            .map(str::to_owned)
            .map_err(|_| WireError::InvalidUtf8)
    }

    /// Read a `bool` (any non-zero varint is true).
    pub fn bool(&mut self) -> Result<bool, WireError> {
        Ok(self.varint()? != 0)
    }

    /// Read an `int32`/`enum` (sign-extended varint, low 32 bits).
    pub fn int32(&mut self) -> Result<i32, WireError> {
        Ok(self.varint()? as i32)
    }

    /// Read a `uint32`.
    pub fn uint32(&mut self) -> Result<u32, WireError> {
        Ok(self.varint()? as u32)
    }

    /// Read an `int64`.
    pub fn int64(&mut self) -> Result<i64, WireError> {
        Ok(self.varint()? as i64)
    }

    /// Read a `uint64`.
    pub fn uint64(&mut self) -> Result<u64, WireError> {
        self.varint()
    }

    /// Read a `sint32` (zigzag).
    pub fn sint32(&mut self) -> Result<i32, WireError> {
        let raw = self.varint()?;
        Ok(((raw >> 1) as i32) ^ -((raw & 1) as i32))
    }

    /// Read a `fixed32`.
    pub fn fixed32(&mut self) -> Result<u32, WireError> {
        let raw = self.take(4)?;
        let mut bytes = [0u8; 4];
        bytes.copy_from_slice(raw);
        Ok(u32::from_le_bytes(bytes))
    }

    /// Read a `fixed64`.
    pub fn fixed64(&mut self) -> Result<u64, WireError> {
        let raw = self.take(8)?;
        let mut bytes = [0u8; 8];
        bytes.copy_from_slice(raw);
        Ok(u64::from_le_bytes(bytes))
    }

    /// Read a `float`.
    pub fn float(&mut self) -> Result<f32, WireError> {
        Ok(f32::from_bits(self.fixed32()?))
    }

    /// Read a `double`.
    pub fn double(&mut self) -> Result<f64, WireError> {
        Ok(f64::from_bits(self.fixed64()?))
    }

    /// Skip a field of the given wire type.
    pub fn skip(&mut self, wire: u8) -> Result<(), WireError> {
        match wire {
            0 => {
                self.varint()?;
            }
            1 => {
                self.take(8)?;
            }
            2 => {
                self.bytes()?;
            }
            5 => {
                self.take(4)?;
            }
            other => return Err(WireError::InvalidWireType(other)),
        }
        Ok(())
    }

    /// Open a nested reader for an embedded message body, one depth deeper.
    pub fn child(&self, body: &'a [u8]) -> Result<Reader<'a>, WireError> {
        let depth = self.depth + 1;
        if depth > self.limits.max_depth {
            return Err(WireError::NestedTooDeep {
                max: self.limits.max_depth,
            });
        }
        Reader::with_limits(body, self.limits).map(|mut r| {
            r.depth = depth;
            r
        })
    }

    fn take(&mut self, n: usize) -> Result<&'a [u8], WireError> {
        let end = self.pos.checked_add(n).ok_or(WireError::Truncated)?;
        if end > self.buf.len() {
            return Err(WireError::Truncated);
        }
        let buf: &'a [u8] = self.buf;
        let slice = &buf[self.pos..end];
        self.pos = end;
        Ok(slice)
    }
}

/// Appends protobuf fields to a byte buffer.
///
/// Field numbers come from the schemas as literals, so the writer does not
/// report errors; it debug-asserts the legal range instead.
#[derive(Debug, Default)]
pub struct Writer {
    buf: Vec<u8>,
}

impl Writer {
    /// Empty writer.
    pub fn new() -> Self {
        Self::default()
    }

    /// The encoded bytes.
    pub fn finish(self) -> Vec<u8> {
        self.buf
    }

    /// Bytes written so far.
    pub fn len(&self) -> usize {
        self.buf.len()
    }

    /// True when nothing has been written.
    pub fn is_empty(&self) -> bool {
        self.buf.is_empty()
    }

    /// Append a raw varint.
    pub fn varint(&mut self, mut value: u64) {
        while value >= 0x80 {
            self.buf.push((value as u8) | 0x80);
            value >>= 7;
        }
        self.buf.push(value as u8);
    }

    /// Append a field tag.
    pub fn tag(&mut self, field: u32, wire: u8) {
        debug_assert!(field != 0 && field <= MAX_FIELD_NUMBER);
        self.varint((u64::from(field) << 3) | u64::from(wire));
    }

    /// Append a varint field.
    pub fn varint_field(&mut self, field: u32, value: u64) {
        self.tag(field, 0);
        self.varint(value);
    }

    /// Append an `int32`/`enum` field (sign-extended when negative).
    pub fn int32(&mut self, field: u32, value: i32) {
        self.varint_field(field, value as i64 as u64);
    }

    /// Append a `uint32` field.
    pub fn uint32(&mut self, field: u32, value: u32) {
        self.varint_field(field, u64::from(value));
    }

    /// Append an `int64` field.
    pub fn int64(&mut self, field: u32, value: i64) {
        self.varint_field(field, value as u64);
    }

    /// Append a `bool` field.
    pub fn bool(&mut self, field: u32, value: bool) {
        self.varint_field(field, u64::from(value));
    }

    /// Append a string field.
    pub fn string(&mut self, field: u32, value: &str) {
        self.bytes(field, value.as_bytes());
    }

    /// Append a bytes field.
    pub fn bytes(&mut self, field: u32, value: &[u8]) {
        self.tag(field, 2);
        self.varint(value.len() as u64);
        self.buf.extend_from_slice(value);
    }

    /// Append an embedded message field.
    pub fn message(&mut self, field: u32, body: &[u8]) {
        self.bytes(field, body);
    }

    /// Append a `fixed32` field.
    pub fn fixed32(&mut self, field: u32, value: u32) {
        self.tag(field, 5);
        self.buf.extend_from_slice(&value.to_le_bytes());
    }

    /// Append a `fixed64` field.
    pub fn fixed64(&mut self, field: u32, value: u64) {
        self.tag(field, 1);
        self.buf.extend_from_slice(&value.to_le_bytes());
    }

    /// Append a `float` field.
    pub fn float(&mut self, field: u32, value: f32) {
        self.fixed32(field, value.to_bits());
    }

    /// Append a `double` field.
    pub fn double(&mut self, field: u32, value: f64) {
        self.fixed64(field, value.to_bits());
    }
}

/// A protobuf message from the GameIPC schemas.
///
/// Implementations are generated by [`message!`]; the trait exists so generic
/// code (the RPC envelope, the client, the test harness) can encode and decode
/// any message without naming it.
pub trait GameIpcMessage: Sized {
    /// Short proto name, e.g. `LaunchGameRequest`.
    const NAME: &'static str;

    /// Decode one complete message body.
    fn decode(bytes: &[u8]) -> Result<Self, WireError> {
        let mut reader = Reader::new(bytes)?;
        Self::decode_from(&mut reader)
    }

    /// Decode from an already-open reader (used for embedded messages so the
    /// depth limit carries through).
    fn decode_from(reader: &mut Reader<'_>) -> Result<Self, WireError>;

    /// Encode to a fresh buffer.
    fn encode(&self) -> Vec<u8>;
}

macro_rules! decode_field {
    ($r:ident, $num:literal, $wire:ident, $out:ident, $field:ident, string) => {{
        $crate::game_ipc::wire::expect_wire($num, $wire, 2)?;
        $out.$field = $r.string()?;
    }};
    ($r:ident, $num:literal, $wire:ident, $out:ident, $field:ident, bytes) => {{
        $crate::game_ipc::wire::expect_wire($num, $wire, 2)?;
        $out.$field = $r.bytes()?.to_vec();
    }};
    ($r:ident, $num:literal, $wire:ident, $out:ident, $field:ident, bool) => {{
        $crate::game_ipc::wire::expect_wire($num, $wire, 0)?;
        $out.$field = $r.bool()?;
    }};
    ($r:ident, $num:literal, $wire:ident, $out:ident, $field:ident, int32) => {{
        $crate::game_ipc::wire::expect_wire($num, $wire, 0)?;
        $out.$field = $r.int32()?;
    }};
    ($r:ident, $num:literal, $wire:ident, $out:ident, $field:ident, int64) => {{
        $crate::game_ipc::wire::expect_wire($num, $wire, 0)?;
        $out.$field = $r.int64()?;
    }};
    ($r:ident, $num:literal, $wire:ident, $out:ident, $field:ident, uint32) => {{
        $crate::game_ipc::wire::expect_wire($num, $wire, 0)?;
        $out.$field = $r.uint32()?;
    }};
    ($r:ident, $num:literal, $wire:ident, $out:ident, $field:ident, enum_i32) => {{
        $crate::game_ipc::wire::expect_wire($num, $wire, 0)?;
        $out.$field = $r.int32()?;
    }};
    ($r:ident, $num:literal, $wire:ident, $out:ident, $field:ident, float) => {{
        $crate::game_ipc::wire::expect_wire($num, $wire, 5)?;
        $out.$field = $r.float()?;
    }};
    ($r:ident, $num:literal, $wire:ident, $out:ident, $field:ident, double) => {{
        $crate::game_ipc::wire::expect_wire($num, $wire, 1)?;
        $out.$field = $r.double()?;
    }};
    ($r:ident, $num:literal, $wire:ident, $out:ident, $field:ident, fixed64) => {{
        $crate::game_ipc::wire::expect_wire($num, $wire, 1)?;
        $out.$field = $r.fixed64()?;
    }};
    ($r:ident, $num:literal, $wire:ident, $out:ident, $field:ident, message) => {{
        $crate::game_ipc::wire::expect_wire($num, $wire, 2)?;
        let body = $r.bytes()?;
        let mut sub = $r.child(body)?;
        let decoded = $crate::game_ipc::wire::GameIpcMessage::decode_from(&mut sub)?;
        $out.$field = ::core::option::Option::Some(decoded);
    }};
    ($r:ident, $num:literal, $wire:ident, $out:ident, $field:ident, optional_message) => {{
        $crate::game_ipc::wire::expect_wire($num, $wire, 2)?;
        let body = $r.bytes()?;
        let mut sub = $r.child(body)?;
        let decoded = $crate::game_ipc::wire::GameIpcMessage::decode_from(&mut sub)?;
        $out.$field = ::core::option::Option::Some(decoded);
    }};
    ($r:ident, $num:literal, $wire:ident, $out:ident, $field:ident, repeated_message) => {{
        $crate::game_ipc::wire::expect_wire($num, $wire, 2)?;
        let body = $r.bytes()?;
        let mut sub = $r.child(body)?;
        let decoded = $crate::game_ipc::wire::GameIpcMessage::decode_from(&mut sub)?;
        $out.$field.push(decoded);
    }};
    ($r:ident, $num:literal, $wire:ident, $out:ident, $field:ident, repeated_string) => {{
        $crate::game_ipc::wire::expect_wire($num, $wire, 2)?;
        let value = $r.string()?;
        $out.$field.push(value);
    }};
    ($r:ident, $num:literal, $wire:ident, $out:ident, $field:ident, repeated_enum_i32) => {{
        match $wire {
            0 => $out.$field.push($r.int32()?),
            2 => {
                let body = $r.bytes()?;
                let mut sub = $r.child(body)?;
                while !sub.at_end() {
                    $out.$field.push(sub.int32()?);
                }
            }
            other => {
                return ::core::result::Result::Err(
                    $crate::game_ipc::wire::WireError::WrongWireType {
                        field: $num,
                        expected: 2,
                        got: other,
                    },
                )
            }
        }
    }};
    ($r:ident, $num:literal, $wire:ident, $out:ident, $field:ident, optional_string) => {{
        $crate::game_ipc::wire::expect_wire($num, $wire, 2)?;
        let value = $r.string()?;
        $out.$field = ::core::option::Option::Some(value);
    }};
    ($r:ident, $num:literal, $wire:ident, $out:ident, $field:ident, optional_int32) => {{
        $crate::game_ipc::wire::expect_wire($num, $wire, 0)?;
        let value = $r.int32()?;
        $out.$field = ::core::option::Option::Some(value);
    }};
}

macro_rules! encode_field {
    ($w:ident, $num:literal, $val:expr, string) => {{
        if !$val.is_empty() {
            $w.string($num, &$val);
        }
    }};
    ($w:ident, $num:literal, $val:expr, bytes) => {{
        if !$val.is_empty() {
            $w.bytes($num, &$val);
        }
    }};
    ($w:ident, $num:literal, $val:expr, bool) => {{
        if $val {
            $w.bool($num, true);
        }
    }};
    ($w:ident, $num:literal, $val:expr, int32) => {{
        if $val != 0 {
            $w.int32($num, $val);
        }
    }};
    ($w:ident, $num:literal, $val:expr, int64) => {{
        if $val != 0 {
            $w.int64($num, $val);
        }
    }};
    ($w:ident, $num:literal, $val:expr, uint32) => {{
        if $val != 0 {
            $w.uint32($num, $val);
        }
    }};
    ($w:ident, $num:literal, $val:expr, enum_i32) => {{
        if $val != 0 {
            $w.int32($num, $val);
        }
    }};
    ($w:ident, $num:literal, $val:expr, float) => {{
        if $val != 0.0 {
            $w.float($num, $val);
        }
    }};
    ($w:ident, $num:literal, $val:expr, double) => {{
        if $val != 0.0 {
            $w.double($num, $val);
        }
    }};
    ($w:ident, $num:literal, $val:expr, fixed64) => {{
        if $val != 0 {
            $w.fixed64($num, $val);
        }
    }};
    ($w:ident, $num:literal, $val:expr, message) => {{
        if let ::core::option::Option::Some(value) = &$val {
            $w.message($num, &$crate::game_ipc::wire::GameIpcMessage::encode(value));
        }
    }};
    ($w:ident, $num:literal, $val:expr, optional_message) => {{
        if let ::core::option::Option::Some(value) = &$val {
            $w.message($num, &$crate::game_ipc::wire::GameIpcMessage::encode(value));
        }
    }};
    ($w:ident, $num:literal, $val:expr, repeated_message) => {{
        for value in &$val {
            $w.message($num, &$crate::game_ipc::wire::GameIpcMessage::encode(value));
        }
    }};
    ($w:ident, $num:literal, $val:expr, repeated_string) => {{
        for value in &$val {
            $w.string($num, value);
        }
    }};
    ($w:ident, $num:literal, $val:expr, repeated_enum_i32) => {{
        if !$val.is_empty() {
            let mut packed = $crate::game_ipc::wire::Writer::new();
            for value in &$val {
                packed.varint(*value as i64 as u64);
            }
            $w.bytes($num, &packed.finish());
        }
    }};
    ($w:ident, $num:literal, $val:expr, optional_string) => {{
        if let ::core::option::Option::Some(value) = &$val {
            $w.string($num, value);
        }
    }};
    ($w:ident, $num:literal, $val:expr, optional_int32) => {{
        if let ::core::option::Option::Some(value) = $val {
            $w.int32($num, value);
        }
    }};
}

/// Define a protobuf message struct and its [`GameIpcMessage`] implementation.
///
/// ```ignore
/// message! {
///     /// `lunarclient.gameipc.handshake.v1.Handshake`.
///     pub struct Handshake {
///         1 => launch_id: String : string,
///         2 => process_id: String : string,
///     }
/// }
/// ```
///
/// Each entry is `field number => rust field: rust type : kind`. Singular
/// message fields use `Option<T>`; oneofs are written by hand.
macro_rules! message {
    (
        $(#[$meta:meta])*
        pub struct $name:ident {
            $( $num:literal => $field:ident : $ty:ty : $kind:ident ),* $(,)?
        }
    ) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Default, PartialEq)]
        pub struct $name {
            $( pub $field: $ty, )*
        }

        impl $crate::game_ipc::wire::GameIpcMessage for $name {
            const NAME: &'static str = stringify!($name);

            fn decode_from(
                reader: &mut $crate::game_ipc::wire::Reader<'_>,
            ) -> ::core::result::Result<Self, $crate::game_ipc::wire::WireError> {
                #[allow(unused_mut)]
                let mut out = Self::default();
                while let ::core::option::Option::Some((field, wire)) = reader.tag()? {
                    match field {
                        $( $num => {
                            $crate::game_ipc::wire::decode_field!(
                                reader, $num, wire, out, $field, $kind
                            );
                        } )*
                        _ => reader.skip(wire)?,
                    }
                }
                ::core::result::Result::Ok(out)
            }

            fn encode(&self) -> ::std::vec::Vec<u8> {
                #[allow(unused_mut)]
                let mut writer = $crate::game_ipc::wire::Writer::new();
                $( $crate::game_ipc::wire::encode_field!(
                    writer, $num, self.$field, $kind
                ); )*
                writer.finish()
            }
        }
    };
}

pub(crate) use decode_field;
pub(crate) use encode_field;
pub(crate) use message;
