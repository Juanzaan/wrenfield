//! Bounded Minecraft VarInt/VarLong primitives and a cursor over packet payloads.
//!
//! Minecraft's VarInt is a 32-bit signed integer written as LEB128 over its
//! two's-complement bit pattern: at most five bytes, and negative values always take
//! five. VarLong is the same for 64 bits, at most ten bytes. The decoders here stop at
//! the byte limit instead of following a continuation bit forever, which is what keeps a
//! hostile length prefix from turning into an unbounded read.

use std::fmt;

/// Maximum encoded length of a 32-bit VarInt.
pub const MAX_VARINT_BYTES: usize = 5;
/// Maximum encoded length of a 64-bit VarLong.
pub const MAX_VARLONG_BYTES: usize = 10;
/// Hard cap on NBT compound nesting while skipping a tag. Vanilla data is far
/// shallower; the cap keeps a crafted payload from burning the stack.
pub const MAX_NBT_DEPTH: u32 = 512;

/// Failure while decoding a VarInt or VarLong.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VarIntError {
    /// The buffer ended before a byte without the continuation bit.
    Truncated,
    /// The byte limit was reached while every byte still had the continuation bit.
    TooLong { max: usize },
}

impl fmt::Display for VarIntError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Truncated => write!(f, "truncated varint"),
            Self::TooLong { max } => write!(f, "varint longer than {max} bytes"),
        }
    }
}

impl std::error::Error for VarIntError {}

/// Decode one VarInt from the front of `buf`, returning the value and bytes consumed.
pub fn read_varint(buf: &[u8]) -> Result<(i32, usize), VarIntError> {
    let mut value = 0u32;
    let mut shift = 0u32;
    for (index, &byte) in buf.iter().take(MAX_VARINT_BYTES).enumerate() {
        value |= u32::from(byte & 0x7f) << shift;
        if byte & 0x80 == 0 {
            return Ok((value as i32, index + 1));
        }
        shift += 7;
    }
    if buf.len() < MAX_VARINT_BYTES {
        Err(VarIntError::Truncated)
    } else {
        Err(VarIntError::TooLong { max: MAX_VARINT_BYTES })
    }
}

/// Append one VarInt to `out`, returning the number of bytes written.
pub fn write_varint(out: &mut Vec<u8>, value: i32) -> usize {
    write_unsigned(out, u64::from(value as u32))
}

/// Decode one VarLong from the front of `buf`, returning the value and bytes consumed.
pub fn read_varlong(buf: &[u8]) -> Result<(i64, usize), VarIntError> {
    let mut value = 0u64;
    let mut shift = 0u32;
    for (index, &byte) in buf.iter().take(MAX_VARLONG_BYTES).enumerate() {
        value |= u64::from(byte & 0x7f) << shift;
        if byte & 0x80 == 0 {
            return Ok((value as i64, index + 1));
        }
        shift += 7;
    }
    if buf.len() < MAX_VARLONG_BYTES {
        Err(VarIntError::Truncated)
    } else {
        Err(VarIntError::TooLong { max: MAX_VARLONG_BYTES })
    }
}

/// Append one VarLong to `out`, returning the number of bytes written.
pub fn write_varlong(out: &mut Vec<u8>, value: i64) -> usize {
    write_unsigned(out, value as u64)
}

fn write_unsigned(out: &mut Vec<u8>, mut value: u64) -> usize {
    let start = out.len();
    loop {
        if value & !0x7f == 0 {
            out.push(value as u8);
            return out.len() - start;
        }
        out.push(((value & 0x7f) as u8) | 0x80);
        value >>= 7;
    }
}

/// Number of bytes [`write_varint`] would produce for `value`.
pub fn varint_len(value: i32) -> usize {
    unsigned_len(u64::from(value as u32))
}

/// Number of bytes [`write_varlong`] would produce for `value`.
pub fn varlong_len(value: i64) -> usize {
    unsigned_len(value as u64)
}

fn unsigned_len(mut value: u64) -> usize {
    let mut len = 1;
    while value >= 0x80 {
        value >>= 7;
        len += 1;
    }
    len
}

/// A block coordinate from the packed `Position` long (1.8.9 layout: x 26 bits,
/// y 12 bits, z 26 bits, each sign-extended).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct BlockPos {
    pub x: i32,
    pub y: i32,
    pub z: i32,
}

impl BlockPos {
    pub const fn new(x: i32, y: i32, z: i32) -> Self {
        Self { x, y, z }
    }
}

impl fmt::Display for BlockPos {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}, {}, {}", self.x, self.y, self.z)
    }
}

/// A 1.8.9 item stack as carried by a slot field: `short id, byte count, short
/// damage, NBT`. An empty slot is `id == -1` on the wire, represented as
/// `Option<Slot>::None`.
///
/// `nbt` is the raw NBT tag kept verbatim (it starts with its type byte): this
/// crate validates and bounds the tag while reading but does not interpret it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Slot {
    pub id: i16,
    pub count: i8,
    pub damage: i16,
    pub nbt: Option<Vec<u8>>,
}

/// Failure while reading a field out of a [`Cursor`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CursorError {
    /// The payload ended before the field did.
    Truncated { needed: usize, remaining: usize },
    /// A length prefix or VarInt field was malformed.
    VarInt(VarIntError),
    /// A length prefix was negative.
    NegativeLength(i32),
    /// A string exceeded the caller's character cap.
    StringTooLong { len: usize, max: usize },
    /// A byte array exceeded the caller's byte cap.
    ByteArrayTooLong { len: usize, max: usize },
    /// A string field was not valid UTF-8.
    InvalidUtf8,
    /// NBT compound nesting went past the depth cap.
    NbtTooDeep { max: u32 },
    /// An NBT tag type byte that does not exist.
    InvalidNbtTag(u8),
}

impl fmt::Display for CursorError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Truncated { needed, remaining } => {
                write!(f, "truncated field: needed {needed} bytes, {remaining} remaining")
            }
            Self::VarInt(err) => write!(f, "{err}"),
            Self::NegativeLength(len) => write!(f, "negative length prefix {len}"),
            Self::StringTooLong { len, max } => {
                write!(f, "string of {len} chars exceeds the {max} char cap")
            }
            Self::ByteArrayTooLong { len, max } => {
                write!(f, "byte array of {len} bytes exceeds the {max} byte cap")
            }
            Self::InvalidUtf8 => write!(f, "string field is not valid UTF-8"),
            Self::NbtTooDeep { max } => write!(f, "nbt compound nested deeper than {max}"),
            Self::InvalidNbtTag(tag) => write!(f, "invalid nbt tag type {tag}"),
        }
    }
}

impl std::error::Error for CursorError {}

impl From<VarIntError> for CursorError {
    fn from(err: VarIntError) -> Self {
        Self::VarInt(err)
    }
}

/// A positional reader over one packet payload. Every length is checked against the
/// remaining bytes before it is used.
#[derive(Debug, Clone)]
pub struct Cursor<'a> {
    buf: &'a [u8],
    pos: usize,
}

impl<'a> Cursor<'a> {
    pub fn new(buf: &'a [u8]) -> Self {
        Self { buf, pos: 0 }
    }

    /// Bytes consumed so far.
    pub fn position(&self) -> usize {
        self.pos
    }

    /// Bytes left to read.
    pub fn remaining(&self) -> usize {
        self.buf.len() - self.pos
    }

    pub fn is_empty(&self) -> bool {
        self.remaining() == 0
    }

    /// The unread tail, without consuming it.
    pub fn rest(&self) -> &'a [u8] {
        &self.buf[self.pos..]
    }

    pub fn read_u8(&mut self) -> Result<u8, CursorError> {
        let byte = *self.buf.get(self.pos).ok_or(CursorError::Truncated {
            needed: 1,
            remaining: 0,
        })?;
        self.pos += 1;
        Ok(byte)
    }

    pub fn read_bool(&mut self) -> Result<bool, CursorError> {
        Ok(self.read_u8()? != 0)
    }

    pub fn read_bytes(&mut self, len: usize) -> Result<&'a [u8], CursorError> {
        let truncated = CursorError::Truncated {
            needed: len,
            remaining: self.remaining(),
        };
        let end = self.pos.checked_add(len).ok_or(truncated.clone())?;
        if end > self.buf.len() {
            return Err(truncated);
        }
        let slice = &self.buf[self.pos..end];
        self.pos = end;
        Ok(slice)
    }

    fn read_array<const N: usize>(&mut self) -> Result<[u8; N], CursorError> {
        let bytes = self.read_bytes(N)?;
        let mut out = [0u8; N];
        out.copy_from_slice(bytes);
        Ok(out)
    }

    /// A VarInt-prefixed byte array, bounded by the payload.
    pub fn read_byte_array(&mut self) -> Result<&'a [u8], CursorError> {
        let len = self.read_varint()?;
        if len < 0 {
            return Err(CursorError::NegativeLength(len));
        }
        self.read_bytes(len as usize)
    }

    /// A VarInt-prefixed byte array with a caller cap. The cap is checked before
    /// the bytes are touched, so a hostile length is refused, never scanned.
    pub fn read_byte_array_capped(&mut self, max: usize) -> Result<&'a [u8], CursorError> {
        let len = self.read_varint()?;
        if len < 0 {
            return Err(CursorError::NegativeLength(len));
        }
        let len = len as usize;
        if len > max {
            return Err(CursorError::ByteArrayTooLong { len, max });
        }
        self.read_bytes(len)
    }

    /// Every remaining byte, capped. For fields whose length is the rest of the
    /// packet (a clientbound plugin message payload, for one).
    pub fn read_remaining_capped(&mut self, max: usize) -> Result<&'a [u8], CursorError> {
        let len = self.remaining();
        if len > max {
            return Err(CursorError::ByteArrayTooLong { len, max });
        }
        self.read_bytes(len)
    }

    pub fn read_varint(&mut self) -> Result<i32, CursorError> {
        let (value, used) = read_varint(&self.buf[self.pos..])?;
        self.pos += used;
        Ok(value)
    }

    pub fn read_varlong(&mut self) -> Result<i64, CursorError> {
        let (value, used) = read_varlong(&self.buf[self.pos..])?;
        self.pos += used;
        Ok(value)
    }

    /// A VarInt-prefixed UTF-8 string with a character cap (`32767` on the vanilla wire).
    pub fn read_string(&mut self, max_chars: usize) -> Result<String, CursorError> {
        let len = self.read_varint()?;
        if len < 0 {
            return Err(CursorError::NegativeLength(len));
        }
        let len = len as usize;
        let max_bytes = max_chars.saturating_mul(4);
        if len > max_bytes {
            return Err(CursorError::StringTooLong { len, max: max_chars });
        }
        let bytes = self.read_bytes(len)?;
        let text = std::str::from_utf8(bytes).map_err(|_| CursorError::InvalidUtf8)?;
        let chars = text.chars().count();
        if chars > max_chars {
            return Err(CursorError::StringTooLong { len: chars, max: max_chars });
        }
        Ok(text.to_owned())
    }

    /// A 16-byte UUID in Minecraft's big-endian order.
    pub fn read_uuid(&mut self) -> Result<[u8; 16], CursorError> {
        self.read_array()
    }

    /// One NBT tag, returned verbatim from its type byte through its last
    /// payload byte. The tag is validated and bounded while skipped; a
    /// `TAG_End` (type 0) comes back as `[0]`.
    pub fn read_nbt_raw(&mut self) -> Result<Vec<u8>, CursorError> {
        let start = self.pos;
        skip_nbt(self, 0)?;
        Ok(self.buf[start..self.pos].to_vec())
    }

    /// A 1.8.9 slot: `short id, byte count, short damage, NBT`. `id == -1` is an
    /// empty slot. The NBT tag is kept raw; a `TAG_End` means "no tag".
    pub fn read_slot(&mut self) -> Result<Option<Slot>, CursorError> {
        let id = self.read_short()?;
        if id < 0 {
            return Ok(None);
        }
        let count = self.read_u8()? as i8;
        let damage = self.read_short()?;
        let start = self.pos;
        skip_nbt(self, 0)?;
        let raw = &self.buf[start..self.pos];
        let nbt = if raw.len() == 1 && raw[0] == 0 {
            None
        } else {
            Some(raw.to_vec())
        };
        Ok(Some(Slot { id, count, damage, nbt }))
    }

    /// The packed `Position` long: x 26 bits, y 12 bits, z 26 bits, sign-extended.
    pub fn read_position(&mut self) -> Result<BlockPos, CursorError> {
        let packed = self.read_long()? as u64;
        Ok(BlockPos {
            x: sign_extend((packed >> 38) as i64, 26),
            y: sign_extend(((packed >> 26) & 0xFFF) as i64, 12),
            z: sign_extend((packed & 0x3FF_FFFF) as i64, 26),
        })
    }

    pub fn read_long(&mut self) -> Result<i64, CursorError> {
        Ok(i64::from_be_bytes(self.read_array()?))
    }

    pub fn read_int(&mut self) -> Result<i32, CursorError> {
        Ok(i32::from_be_bytes(self.read_array()?))
    }

    pub fn read_ushort(&mut self) -> Result<u16, CursorError> {
        Ok(u16::from_be_bytes(self.read_array()?))
    }

    pub fn read_short(&mut self) -> Result<i16, CursorError> {
        Ok(i16::from_be_bytes(self.read_array()?))
    }

    pub fn read_float(&mut self) -> Result<f32, CursorError> {
        Ok(f32::from_be_bytes(self.read_array()?))
    }

    pub fn read_double(&mut self) -> Result<f64, CursorError> {
        Ok(f64::from_be_bytes(self.read_array()?))
    }
}

fn sign_extend(value: i64, bits: u32) -> i32 {
    let shift = 64 - bits;
    ((value << shift) >> shift) as i32
}

/// Skip one NBT tag (type byte included), validating its structure. Every
/// length is bounds-checked by the cursor, nesting is depth-capped, and a list
/// of `TAG_End` elements with a non-zero count is rejected instead of looping.
fn skip_nbt(cursor: &mut Cursor<'_>, depth: u32) -> Result<(), CursorError> {
    if depth > MAX_NBT_DEPTH {
        return Err(CursorError::NbtTooDeep { max: MAX_NBT_DEPTH });
    }
    let tag = cursor.read_u8()?;
    if tag == 0 {
        return Ok(());
    }
    let name_len = usize::from(cursor.read_ushort()?);
    cursor.read_bytes(name_len)?;
    skip_nbt_payload(cursor, tag, depth)
}

fn skip_nbt_payload(cursor: &mut Cursor<'_>, tag: u8, depth: u32) -> Result<(), CursorError> {
    if depth > MAX_NBT_DEPTH {
        return Err(CursorError::NbtTooDeep { max: MAX_NBT_DEPTH });
    }
    match tag {
        1 => {
            cursor.read_bytes(1)?; // TAG_Byte
        }
        2 => {
            cursor.read_bytes(2)?; // TAG_Short
        }
        3 => {
            cursor.read_bytes(4)?; // TAG_Int
        }
        4 => {
            cursor.read_bytes(8)?; // TAG_Long
        }
        5 => {
            cursor.read_bytes(4)?; // TAG_Float
        }
        6 => {
            cursor.read_bytes(8)?; // TAG_Double
        }
        7 => {                                            // TAG_Byte_Array
            let len = nbt_len(cursor.read_int()?)?;
            cursor.read_bytes(len)?;
        }
        8 => {                                            // TAG_String
            let len = usize::from(cursor.read_ushort()?);
            cursor.read_bytes(len)?;
        }
        9 => {                                            // TAG_List
            let element = cursor.read_u8()?;
            let count = nbt_len(cursor.read_int()?)?;
            // Every non-end element consumes at least one byte, so `count` is
            // bounded by the payload; a list of TAG_End would not consume any.
            if element == 0 && count > 0 {
                return Err(CursorError::InvalidNbtTag(0));
            }
            for _ in 0..count {
                skip_nbt_payload(cursor, element, depth + 1)?;
            }
        }
        10 => loop {                                      // TAG_Compound
            let child = cursor.read_u8()?;
            if child == 0 {
                break;
            }
            let name_len = usize::from(cursor.read_ushort()?);
            cursor.read_bytes(name_len)?;
            skip_nbt_payload(cursor, child, depth + 1)?;
        },
        11 => {                                           // TAG_Int_Array
            let len = nbt_len(cursor.read_int()?)?;
            cursor.read_bytes(len.checked_mul(4).ok_or(CursorError::ByteArrayTooLong {
                len,
                max: usize::MAX / 4,
            })?)?;
        }
        12 => {                                           // TAG_Long_Array
            let len = nbt_len(cursor.read_int()?)?;
            cursor.read_bytes(len.checked_mul(8).ok_or(CursorError::ByteArrayTooLong {
                len,
                max: usize::MAX / 8,
            })?)?;
        }
        other => return Err(CursorError::InvalidNbtTag(other)),
    }
    Ok(())
}

fn nbt_len(len: i32) -> Result<usize, CursorError> {
    if len < 0 {
        return Err(CursorError::NegativeLength(len));
    }
    Ok(len as usize)
}

/// A growable writer for packet payloads, the mirror of [`Cursor`].
#[derive(Debug, Default, Clone)]
pub struct Writer {
    buf: Vec<u8>,
}

impl Writer {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_capacity(capacity: usize) -> Self {
        Self {
            buf: Vec::with_capacity(capacity),
        }
    }

    pub fn as_slice(&self) -> &[u8] {
        &self.buf
    }

    pub fn len(&self) -> usize {
        self.buf.len()
    }

    pub fn is_empty(&self) -> bool {
        self.buf.is_empty()
    }

    pub fn into_inner(self) -> Vec<u8> {
        self.buf
    }

    pub fn write_u8(&mut self, value: u8) {
        self.buf.push(value);
    }

    pub fn write_bool(&mut self, value: bool) {
        self.buf.push(u8::from(value));
    }

    pub fn write_bytes(&mut self, bytes: &[u8]) {
        self.buf.extend_from_slice(bytes);
    }

    pub fn write_byte_array(&mut self, bytes: &[u8]) {
        self.write_varint(bytes.len() as i32);
        self.buf.extend_from_slice(bytes);
    }

    pub fn write_varint(&mut self, value: i32) {
        write_varint(&mut self.buf, value);
    }

    pub fn write_varlong(&mut self, value: i64) {
        write_varlong(&mut self.buf, value);
    }

    pub fn write_string(&mut self, value: &str) {
        self.write_varint(value.len() as i32);
        self.buf.extend_from_slice(value.as_bytes());
    }

    pub fn write_uuid(&mut self, uuid: &[u8; 16]) {
        self.buf.extend_from_slice(uuid);
    }

    /// Write a 1.8.9 slot; `None` writes the `id = -1` empty marker.
    pub fn write_slot(&mut self, slot: Option<&Slot>) {
        match slot {
            None => self.write_short(-1),
            Some(slot) => {
                self.write_short(slot.id);
                self.write_u8(slot.count as u8);
                self.write_short(slot.damage);
                match &slot.nbt {
                    Some(nbt) => self.buf.extend_from_slice(nbt),
                    None => self.write_u8(0),
                }
            }
        }
    }

    pub fn write_position(&mut self, pos: BlockPos) {
        let x = i64::from(pos.x) & 0x3FF_FFFF;
        let y = i64::from(pos.y) & 0xFFF;
        let z = i64::from(pos.z) & 0x3FF_FFFF;
        self.write_long((x << 38) | (y << 26) | z);
    }

    pub fn write_long(&mut self, value: i64) {
        self.buf.extend_from_slice(&value.to_be_bytes());
    }

    pub fn write_int(&mut self, value: i32) {
        self.buf.extend_from_slice(&value.to_be_bytes());
    }

    pub fn write_ushort(&mut self, value: u16) {
        self.buf.extend_from_slice(&value.to_be_bytes());
    }

    pub fn write_short(&mut self, value: i16) {
        self.buf.extend_from_slice(&value.to_be_bytes());
    }

    pub fn write_float(&mut self, value: f32) {
        self.buf.extend_from_slice(&value.to_be_bytes());
    }

    pub fn write_double(&mut self, value: f64) {
        self.buf.extend_from_slice(&value.to_be_bytes());
    }
}

impl From<Writer> for Vec<u8> {
    fn from(writer: Writer) -> Self {
        writer.into_inner()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn encode_varint(value: i32) -> Vec<u8> {
        let mut out = Vec::new();
        write_varint(&mut out, value);
        out
    }

    fn encode_varlong(value: i64) -> Vec<u8> {
        let mut out = Vec::new();
        write_varlong(&mut out, value);
        out
    }

    #[test]
    fn varint_golden_bytes() {
        assert_eq!(encode_varint(0), [0x00]);
        assert_eq!(encode_varint(1), [0x01]);
        assert_eq!(encode_varint(127), [0x7f]);
        assert_eq!(encode_varint(128), [0x80, 0x01]);
        assert_eq!(encode_varint(255), [0xff, 0x01]);
        assert_eq!(encode_varint(25565), [0xdd, 0xc7, 0x01]);
        assert_eq!(encode_varint(i32::MAX), [0xff, 0xff, 0xff, 0xff, 0x07]);
        assert_eq!(encode_varint(-1), [0xff, 0xff, 0xff, 0xff, 0x0f]);
        assert_eq!(encode_varint(i32::MIN), [0x80, 0x80, 0x80, 0x80, 0x08]);
    }

    #[test]
    fn varint_round_trips_at_the_edges() {
        for value in [0, 1, 127, 128, 255, 300, 25565, 2_097_151, i32::MAX, -1, -128, -255, i32::MIN] {
            let bytes = encode_varint(value);
            assert_eq!(bytes.len(), varint_len(value), "value={value}");
            assert_eq!(read_varint(&bytes), Ok((value, bytes.len())), "value={value}");
        }
    }

    #[test]
    fn varint_rejects_overflow_and_truncation() {
        assert_eq!(read_varint(&[]), Err(VarIntError::Truncated));
        assert_eq!(read_varint(&[0x80]), Err(VarIntError::Truncated));
        assert_eq!(
            read_varint(&[0xff, 0xff, 0xff, 0xff]),
            Err(VarIntError::Truncated)
        );
        assert_eq!(
            read_varint(&[0xff; 5]),
            Err(VarIntError::TooLong { max: MAX_VARINT_BYTES })
        );
        // A sixth byte is never consulted: five is the hard cap.
        assert_eq!(
            read_varint(&[0xff; 6]),
            Err(VarIntError::TooLong { max: MAX_VARINT_BYTES })
        );
        // Trailing bytes are left for the next field.
        assert_eq!(read_varint(&[0x2f, 0x63]), Ok((47, 1)));
    }

    #[test]
    fn varlong_golden_bytes_and_round_trips() {
        assert_eq!(encode_varlong(0), [0x00]);
        assert_eq!(encode_varlong(127), [0x7f]);
        assert_eq!(encode_varlong(128), [0x80, 0x01]);
        assert_eq!(
            encode_varlong(i64::MAX),
            [0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0x7f]
        );
        assert_eq!(encode_varlong(-1), [0xff; 9].iter().copied().chain([0x01]).collect::<Vec<_>>());
        for value in [0, 1, 127, 128, i64::MAX, -1, i64::MIN] {
            let bytes = encode_varlong(value);
            assert_eq!(bytes.len(), varlong_len(value), "value={value}");
            assert_eq!(read_varlong(&bytes), Ok((value, bytes.len())), "value={value}");
        }
        assert_eq!(
            read_varlong(&[0xff; 10]),
            Err(VarIntError::TooLong { max: MAX_VARLONG_BYTES })
        );
        assert_eq!(read_varlong(&[0x80]), Err(VarIntError::Truncated));
    }

    #[test]
    fn cursor_reads_scalars() {
        let mut writer = Writer::new();
        writer.write_u8(0x42);
        writer.write_bool(true);
        writer.write_bool(false);
        writer.write_ushort(25565);
        writer.write_int(-123456);
        writer.write_long(0x0102_0304_0506_0708);
        writer.write_float(1.5);
        writer.write_double(-2.25);
        let bytes = writer.into_inner();

        let mut cursor = Cursor::new(&bytes);
        assert_eq!(cursor.read_u8(), Ok(0x42));
        assert_eq!(cursor.read_bool(), Ok(true));
        assert_eq!(cursor.read_bool(), Ok(false));
        assert_eq!(cursor.read_ushort(), Ok(25565));
        assert_eq!(cursor.read_int(), Ok(-123456));
        assert_eq!(cursor.read_long(), Ok(0x0102_0304_0506_0708));
        assert_eq!(cursor.read_float(), Ok(1.5));
        assert_eq!(cursor.read_double(), Ok(-2.25));
        assert!(cursor.is_empty());
    }

    #[test]
    fn cursor_reads_strings_and_byte_arrays() {
        let mut writer = Writer::new();
        writer.write_string("hello");
        writer.write_string("");
        writer.write_byte_array(&[1, 2, 3]);
        let bytes = writer.into_inner();

        let mut cursor = Cursor::new(&bytes);
        assert_eq!(cursor.read_string(32767), Ok("hello".to_string()));
        assert_eq!(cursor.read_string(32767), Ok(String::new()));
        assert_eq!(cursor.read_byte_array(), Ok(&[1u8, 2, 3][..]));
        assert!(cursor.is_empty());
    }

    #[test]
    fn cursor_enforces_string_caps() {
        let mut writer = Writer::new();
        writer.write_string("abcdef");
        let bytes = writer.into_inner();
        let mut cursor = Cursor::new(&bytes);
        assert_eq!(
            cursor.read_string(5),
            Err(CursorError::StringTooLong { len: 6, max: 5 })
        );

        // Byte-length cap fires before the bytes are read: 7 chars cap ~ 28 bytes.
        let mut writer = Writer::new();
        writer.write_varint(29);
        writer.write_bytes(&[b'a'; 29]);
        let bytes = writer.into_inner();
        let mut cursor = Cursor::new(&bytes);
        assert_eq!(
            cursor.read_string(7),
            Err(CursorError::StringTooLong { len: 29, max: 7 })
        );

        // Multi-byte UTF-8 counts characters, not bytes.
        let mut writer = Writer::new();
        writer.write_string("ééé");
        let bytes = writer.into_inner();
        assert_eq!(Cursor::new(&bytes).read_string(3), Ok("ééé".to_string()));
        assert_eq!(
            Cursor::new(&bytes).read_string(2),
            Err(CursorError::StringTooLong { len: 3, max: 2 })
        );
    }

    #[test]
    fn cursor_rejects_invalid_utf8_and_truncation() {
        // Length 2, bytes that are not a UTF-8 sequence.
        let mut cursor = Cursor::new(&[0x02, 0xff, 0xfe]);
        assert_eq!(cursor.read_string(32767), Err(CursorError::InvalidUtf8));

        let mut cursor = Cursor::new(&[0x05, b'a']);
        assert_eq!(
            cursor.read_string(32767),
            Err(CursorError::Truncated {
                needed: 5,
                remaining: 1
            })
        );

        let mut cursor = Cursor::new(&[0xff, 0xff, 0xff, 0xff, 0x0f]);
        assert_eq!(
            cursor.read_byte_array(),
            Err(CursorError::NegativeLength(-1))
        );
    }

    #[test]
    fn position_packs_the_1_8_9_layout() {
        // x 26 bits at bit 38, y 12 bits at bit 26, z 26 bits at bit 0.
        let mut writer = Writer::new();
        writer.write_position(BlockPos::new(0, 64, 0));
        assert_eq!(writer.as_slice(), &[0, 0, 0, 1, 0, 0, 0, 0]);

        for pos in [
            BlockPos::new(0, 0, 0),
            BlockPos::new(1, 2, 3),
            BlockPos::new(-1, -1, -1),
            BlockPos::new(33_554_431, 2047, 33_554_431),
            BlockPos::new(-33_554_432, -2048, -33_554_432),
            BlockPos::new(1234, 64, -5678),
        ] {
            let mut writer = Writer::new();
            writer.write_position(pos);
            let bytes = writer.into_inner();
            assert_eq!(Cursor::new(&bytes).read_position(), Ok(pos), "pos={pos}");
        }
    }

    #[test]
    fn uuid_round_trips() {
        let uuid = [
            0x06, 0x9a, 0x79, 0xf4, 0x44, 0xe9, 0x47, 0x26, 0xa5, 0xbe, 0xfc, 0xa9, 0x0e, 0x38, 0xaa,
            0xf5,
        ];
        let mut writer = Writer::new();
        writer.write_uuid(&uuid);
        assert_eq!(writer.as_slice().len(), 16);
        assert_eq!(Cursor::new(writer.as_slice()).read_uuid(), Ok(uuid));
    }

    #[test]
    fn cursor_varint_advances_by_consumed_bytes() {
        let mut writer = Writer::new();
        writer.write_varint(300);
        writer.write_varint(1);
        let bytes = writer.into_inner();
        let mut cursor = Cursor::new(&bytes);
        assert_eq!(cursor.read_varint(), Ok(300));
        assert_eq!(cursor.position(), 2);
        assert_eq!(cursor.read_varint(), Ok(1));
        assert!(cursor.is_empty());
    }

    #[test]
    fn capped_byte_arrays_and_remaining_reads() {
        let mut writer = Writer::new();
        writer.write_byte_array(&[1, 2, 3]);
        writer.write_byte_array(&[]);
        let bytes = writer.into_inner();

        let mut cursor = Cursor::new(&bytes);
        assert_eq!(cursor.read_byte_array_capped(3), Ok(&[1u8, 2, 3][..]));
        assert_eq!(cursor.read_byte_array_capped(0), Ok(&[][..]));
        assert!(cursor.is_empty());

        // The cap fires before the bytes are read, and the payload stays bounded.
        let mut cursor = Cursor::new(&bytes);
        assert_eq!(
            cursor.read_byte_array_capped(2),
            Err(CursorError::ByteArrayTooLong { len: 3, max: 2 })
        );

        let mut cursor = Cursor::new(&[1, 2, 3]);
        assert_eq!(cursor.read_remaining_capped(2), Err(CursorError::ByteArrayTooLong { len: 3, max: 2 }));
        assert_eq!(cursor.read_remaining_capped(3), Ok(&[1u8, 2, 3][..]));
        assert!(cursor.is_empty());

        // A negative prefix is refused, not cast to a huge usize.
        let mut cursor = Cursor::new(&[0xff, 0xff, 0xff, 0xff, 0x0f]);
        assert_eq!(
            cursor.read_byte_array_capped(1024),
            Err(CursorError::NegativeLength(-1))
        );
    }

    fn sample_nbt() -> Vec<u8> {
        let mut nbt = Vec::new();
        nbt.push(0x0a); // TAG_Compound
        nbt.extend_from_slice(&[0x00, 0x00]); // name ""
        nbt.push(0x08); // TAG_String
        nbt.extend_from_slice(&[0x00, 0x01, b'k']);
        nbt.extend_from_slice(&[0x00, 0x03, b'a', b'b', b'c']);
        nbt.push(0x07); // TAG_Byte_Array
        nbt.extend_from_slice(&[0x00, 0x01, b'b']);
        nbt.extend_from_slice(&[0x00, 0x00, 0x00, 0x02, 0x01, 0x02]);
        nbt.push(0x09); // TAG_List
        nbt.extend_from_slice(&[0x00, 0x01, b'l']);
        nbt.push(0x0a); // of TAG_Compound
        nbt.extend_from_slice(&[0x00, 0x00, 0x00, 0x02]); // count 2
        nbt.push(0x03); // TAG_Int
        nbt.extend_from_slice(&[0x00, 0x01, b'x']);
        nbt.extend_from_slice(&[0x00, 0x00, 0x00, 0x01]);
        nbt.push(0x00); // end of first compound
        nbt.push(0x00); // end of second compound
        nbt.push(0x0b); // TAG_Int_Array
        nbt.extend_from_slice(&[0x00, 0x01, b'i']);
        nbt.extend_from_slice(&[0x00, 0x00, 0x00, 0x02]);
        nbt.extend_from_slice(&[0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x02]);
        nbt.push(0x00); // end of root compound
        nbt
    }

    #[test]
    fn nbt_skipping_walks_nesting_and_arrays() {
        let nbt = sample_nbt();
        let mut cursor = Cursor::new(&nbt);
        assert_eq!(cursor.read_nbt_raw(), Ok(nbt.clone()));
        assert!(cursor.is_empty());

        // TAG_End is a complete (empty) tag.
        let mut cursor = Cursor::new(&[0x00]);
        assert_eq!(cursor.read_nbt_raw(), Ok(vec![0x00]));
        assert!(cursor.is_empty());
    }

    #[test]
    fn hostile_nbt_fails_closed() {
        // Unknown tag type.
        let mut cursor = Cursor::new(&[0x0d, 0x00, 0x00]);
        assert_eq!(cursor.read_nbt_raw(), Err(CursorError::InvalidNbtTag(0x0d)));

        // Negative array length.
        let mut bytes = vec![0x07, 0x00, 0x00];
        bytes.extend_from_slice(&[0xff, 0xff, 0xff, 0xff]);
        assert_eq!(
            Cursor::new(&bytes).read_nbt_raw(),
            Err(CursorError::NegativeLength(-1))
        );

        // List of TAG_End with a non-zero count would loop without consuming.
        let bytes = [0x09, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x01];
        assert_eq!(Cursor::new(&bytes).read_nbt_raw(), Err(CursorError::InvalidNbtTag(0)));

        // Truncated string payload.
        let bytes = [0x08, 0x00, 0x00, 0x00, 0x05, b'a'];
        assert_eq!(
            Cursor::new(&bytes).read_nbt_raw(),
            Err(CursorError::Truncated { needed: 5, remaining: 1 })
        );

        // Nesting past the depth cap.
        let mut bytes = Vec::new();
        for _ in 0..=(MAX_NBT_DEPTH + 1) {
            bytes.extend_from_slice(&[0x0a, 0x00, 0x00]);
        }
        bytes.push(0x00);
        assert_eq!(
            Cursor::new(&bytes).read_nbt_raw(),
            Err(CursorError::NbtTooDeep { max: MAX_NBT_DEPTH })
        );
    }

    #[test]
    fn slots_round_trip() {
        let with_nbt = Slot {
            id: 276,
            count: 1,
            damage: 0,
            nbt: Some(sample_nbt()),
        };
        let plain = Slot {
            id: 5,
            count: 64,
            damage: 0,
            nbt: None,
        };
        for slot in [None, Some(with_nbt), Some(plain)] {
            let mut writer = Writer::new();
            writer.write_slot(slot.as_ref());
            let bytes = writer.into_inner();
            let mut cursor = Cursor::new(&bytes);
            assert_eq!(cursor.read_slot(), Ok(slot));
            assert!(cursor.is_empty());
        }

        // The empty marker is a single short -1.
        let mut writer = Writer::new();
        writer.write_slot(None);
        assert_eq!(writer.as_slice(), &[0xff, 0xff]);
    }

    #[test]
    fn hostile_slots_fail_closed() {
        // id present but count/damage missing.
        let mut cursor = Cursor::new(&[0x00, 0x05, 0x01]);
        assert_eq!(
            cursor.read_slot(),
            Err(CursorError::Truncated { needed: 2, remaining: 0 })
        );

        // id and damage present, NBT truncated.
        let mut cursor = Cursor::new(&[0x00, 0x05, 0x01, 0x00, 0x00, 0x0a]);
        assert!(matches!(cursor.read_slot(), Err(CursorError::Truncated { .. })));
    }
}
