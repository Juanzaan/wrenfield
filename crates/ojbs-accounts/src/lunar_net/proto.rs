//! Bounded protobuf wire codec and the Lunar handshake/auth/RPC messages.
//!
//! The workspace has no `prost`/`protoc` pipeline, so the handful of messages the
//! asset socket and the authenticator exchange need are encoded by hand on top of
//! a small generic codec:
//!
//! - [`ProtoMessage`] is a decoded frame: an ordered list of `(field number, value)`.
//!   Unknown fields are preserved, so a re-encode of a decoded message is lossless.
//! - [`ProtoWriter`] appends typed fields.
//! - Every length-delimited field is checked against the bytes that remain before
//!   it is allocated, varints are capped at 10 bytes, and a frame is capped at
//!   [`ProtoLimits::max_bytes`] (1 MiB by default). Hostile input fails closed with
//!   [`ProtoError`]; nothing panics and nothing allocates from an unchecked length.
//!
//! Field numbers for the messages documented in `research/66` come from that
//! desk; the game-websocket messages were corrected against the harvested Lunar
//! protos in `research/93` (`research/data/lunar-protocol-protos/`). Numbers
//! marked "inferred" were not recoverable from the notes and are the shape a
//! local mock and the tests use.

use std::fmt;

/// Largest legal protobuf field number (29 bits).
pub const MAX_FIELD_NUMBER: u32 = (1 << 29) - 1;

/// Decode limits applied to one frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProtoLimits {
    pub max_bytes: usize,
    pub max_fields: usize,
    pub max_depth: usize,
}

impl Default for ProtoLimits {
    fn default() -> Self {
        Self { max_bytes: 1024 * 1024, max_fields: 512, max_depth: 16 }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProtoError {
    Truncated,
    InvalidVarint,
    InvalidWireType(u8),
    FieldNumberZero,
    FieldNumberTooLarge(u64),
    TooManyFields { max: usize },
    TooLarge { max: usize },
    LengthOutOfRange { field: u32, len: u64, remaining: usize },
    InvalidUtf8 { field: u32 },
    WrongWireType { field: u32, expected: &'static str },
    NestedTooDeep { max: usize },
}

impl fmt::Display for ProtoError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ProtoError::Truncated => write!(f, "protobuf frame is truncated"),
            ProtoError::InvalidVarint => write!(f, "protobuf varint is longer than 10 bytes"),
            ProtoError::InvalidWireType(wire) => write!(f, "protobuf wire type {wire} is invalid"),
            ProtoError::FieldNumberZero => write!(f, "protobuf field number 0 is invalid"),
            ProtoError::FieldNumberTooLarge(number) => {
                write!(f, "protobuf field number {number} exceeds 2^29-1")
            }
            ProtoError::TooManyFields { max } => {
                write!(f, "protobuf frame has more than {max} fields")
            }
            ProtoError::TooLarge { max } => write!(f, "protobuf frame is larger than {max} bytes"),
            ProtoError::LengthOutOfRange { field, len, remaining } => write!(
                f,
                "protobuf field {field} claims {len} bytes but only {remaining} remain"
            ),
            ProtoError::InvalidUtf8 { field } => {
                write!(f, "protobuf field {field} is not valid UTF-8")
            }
            ProtoError::WrongWireType { field, expected } => {
                write!(f, "protobuf field {field} is not {expected}")
            }
            ProtoError::NestedTooDeep { max } => {
                write!(f, "protobuf message nests deeper than {max} levels")
            }
        }
    }
}

impl std::error::Error for ProtoError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WireType {
    Varint = 0,
    Fixed64 = 1,
    LengthDelimited = 2,
    Fixed32 = 5,
}

impl WireType {
    fn from_tag(wire: u8) -> Result<Self, ProtoError> {
        match wire {
            0 => Ok(WireType::Varint),
            1 => Ok(WireType::Fixed64),
            2 => Ok(WireType::LengthDelimited),
            5 => Ok(WireType::Fixed32),
            other => Err(ProtoError::InvalidWireType(other)),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProtoValue {
    Varint(u64),
    Fixed64([u8; 8]),
    Fixed32([u8; 4]),
    Bytes(Vec<u8>),
}

impl ProtoValue {
    pub fn as_varint(&self) -> Option<u64> {
        match self {
            ProtoValue::Varint(value) => Some(*value),
            _ => None,
        }
    }

    pub fn as_bytes(&self) -> Option<&[u8]> {
        match self {
            ProtoValue::Bytes(bytes) => Some(bytes),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProtoField {
    pub number: u32,
    pub value: ProtoValue,
}

/// A decoded protobuf message: ordered fields, unknown fields kept.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ProtoMessage {
    fields: Vec<ProtoField>,
}

impl ProtoMessage {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn encode(&self) -> Vec<u8> {
        let mut out = Vec::new();
        for field in &self.fields {
            write_tag(&mut out, field.number, wire_of(&field.value));
            match &field.value {
                ProtoValue::Varint(value) => write_varint(&mut out, *value),
                ProtoValue::Fixed64(value) => out.extend_from_slice(value),
                ProtoValue::Fixed32(value) => out.extend_from_slice(value),
                ProtoValue::Bytes(bytes) => {
                    write_varint(&mut out, bytes.len() as u64);
                    out.extend_from_slice(bytes);
                }
            }
        }
        out
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        Self::decode_with(bytes, ProtoLimits::default())
    }

    pub fn decode_with(bytes: &[u8], limits: ProtoLimits) -> Result<Self, ProtoError> {
        if bytes.len() > limits.max_bytes {
            return Err(ProtoError::TooLarge { max: limits.max_bytes });
        }
        let mut reader = Reader { bytes, pos: 0 };
        let mut fields = Vec::new();
        while reader.remaining() > 0 {
            if fields.len() >= limits.max_fields {
                return Err(ProtoError::TooManyFields { max: limits.max_fields });
            }
            let tag = reader.varint()?;
            let number64 = tag >> 3;
            if number64 == 0 {
                return Err(ProtoError::FieldNumberZero);
            }
            if number64 > MAX_FIELD_NUMBER as u64 {
                return Err(ProtoError::FieldNumberTooLarge(number64));
            }
            let number = number64 as u32;
            let wire = WireType::from_tag((tag & 7) as u8)?;
            let value = match wire {
                WireType::Varint => ProtoValue::Varint(reader.varint()?),
                WireType::Fixed64 => ProtoValue::Fixed64(reader.fixed64()?),
                WireType::Fixed32 => ProtoValue::Fixed32(reader.fixed32()?),
                WireType::LengthDelimited => {
                    let len = reader.varint()?;
                    let remaining = reader.remaining();
                    if len > limits.max_bytes as u64 || len > remaining as u64 {
                        return Err(ProtoError::LengthOutOfRange {
                            field: number,
                            len,
                            remaining,
                        });
                    }
                    ProtoValue::Bytes(reader.take(len as usize)?.to_vec())
                }
            };
            fields.push(ProtoField { number, value });
        }
        Ok(Self { fields })
    }

    pub fn fields(&self) -> &[ProtoField] {
        &self.fields
    }

    pub fn is_empty(&self) -> bool {
        self.fields.is_empty()
    }

    pub fn get(&self, number: u32) -> Option<&ProtoValue> {
        self.fields
            .iter()
            .find(|field| field.number == number)
            .map(|field| &field.value)
    }

    pub fn get_all(&self, number: u32) -> impl Iterator<Item = &ProtoValue> {
        self.fields
            .iter()
            .filter(move |field| field.number == number)
            .map(|field| &field.value)
    }

    pub fn varint(&self, number: u32) -> Option<u64> {
        self.get(number).and_then(ProtoValue::as_varint)
    }

    pub fn bool(&self, number: u32) -> bool {
        self.varint(number).unwrap_or(0) != 0
    }

    pub fn int64(&self, number: u32) -> Option<i64> {
        self.varint(number).map(|value| value as i64)
    }

    pub fn int32(&self, number: u32) -> Option<i32> {
        self.varint(number).map(|value| value as i32)
    }

    pub fn fixed64(&self, number: u32) -> Option<u64> {
        match self.get(number) {
            Some(ProtoValue::Fixed64(bytes)) => Some(u64::from_le_bytes(*bytes)),
            _ => None,
        }
    }

    /// `None` when the field is absent, so proto3 presence survives.
    pub fn optional_bool(&self, number: u32) -> Option<bool> {
        self.varint(number).map(|value| value != 0)
    }

    pub fn bytes(&self, number: u32) -> Result<Option<&[u8]>, ProtoError> {
        match self.get(number) {
            None => Ok(None),
            Some(ProtoValue::Bytes(bytes)) => Ok(Some(bytes)),
            Some(_) => Err(ProtoError::WrongWireType {
                field: number,
                expected: "length-delimited",
            }),
        }
    }

    pub fn string(&self, number: u32) -> Result<Option<&str>, ProtoError> {
        match self.bytes(number)? {
            None => Ok(None),
            Some(bytes) => std::str::from_utf8(bytes)
                .map(Some)
                .map_err(|_| ProtoError::InvalidUtf8 { field: number }),
        }
    }

    pub fn message(&self, number: u32) -> Result<Option<ProtoMessage>, ProtoError> {
        match self.bytes(number)? {
            None => Ok(None),
            Some(bytes) => ProtoMessage::decode(bytes).map(Some),
        }
    }

    /// Decodes one length-delimited field with a message-specific decoder.
    pub fn decode_field<M>(
        &self,
        number: u32,
        decode: impl FnOnce(&[u8]) -> Result<M, ProtoError>,
    ) -> Result<Option<M>, ProtoError> {
        match self.bytes(number)? {
            None => Ok(None),
            Some(bytes) => decode(bytes).map(Some),
        }
    }

    pub fn repeated_strings(&self, number: u32) -> Result<Vec<String>, ProtoError> {
        let mut out = Vec::new();
        for value in self.get_all(number) {
            let bytes = value.as_bytes().ok_or(ProtoError::WrongWireType {
                field: number,
                expected: "length-delimited",
            })?;
            let text = std::str::from_utf8(bytes)
                .map_err(|_| ProtoError::InvalidUtf8 { field: number })?;
            out.push(text.to_string());
        }
        Ok(out)
    }

    /// Decodes every occurrence of one repeated length-delimited field with a
    /// message-specific decoder.
    pub fn repeated_decoded<M>(
        &self,
        number: u32,
        decode: impl Fn(&[u8]) -> Result<M, ProtoError>,
    ) -> Result<Vec<M>, ProtoError> {
        let mut out = Vec::new();
        for value in self.get_all(number) {
            let bytes = value.as_bytes().ok_or(ProtoError::WrongWireType {
                field: number,
                expected: "length-delimited",
            })?;
            out.push(decode(bytes)?);
        }
        Ok(out)
    }

    pub fn repeated_messages(&self, number: u32) -> Result<Vec<ProtoMessage>, ProtoError> {
        let mut out = Vec::new();
        for value in self.get_all(number) {
            let bytes = value.as_bytes().ok_or(ProtoError::WrongWireType {
                field: number,
                expected: "length-delimited",
            })?;
            out.push(ProtoMessage::decode(bytes)?);
        }
        Ok(out)
    }

    pub fn push(&mut self, number: u32, value: ProtoValue) {
        self.fields.push(ProtoField { number, value });
    }
}

fn wire_of(value: &ProtoValue) -> WireType {
    match value {
        ProtoValue::Varint(_) => WireType::Varint,
        ProtoValue::Fixed64(_) => WireType::Fixed64,
        ProtoValue::Fixed32(_) => WireType::Fixed32,
        ProtoValue::Bytes(_) => WireType::LengthDelimited,
    }
}

struct Reader<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    fn remaining(&self) -> usize {
        self.bytes.len() - self.pos
    }

    fn take(&mut self, len: usize) -> Result<&'a [u8], ProtoError> {
        if len > self.remaining() {
            return Err(ProtoError::Truncated);
        }
        let slice = &self.bytes[self.pos..self.pos + len];
        self.pos += len;
        Ok(slice)
    }

    fn varint(&mut self) -> Result<u64, ProtoError> {
        let mut value = 0u64;
        for shift in 0..10 {
            let byte = *self.take(1)?.first().expect("one byte");
            value |= u64::from(byte & 0x7f) << (shift * 7);
            if byte & 0x80 == 0 {
                return Ok(value);
            }
        }
        Err(ProtoError::InvalidVarint)
    }

    fn fixed64(&mut self) -> Result<[u8; 8], ProtoError> {
        let slice = self.take(8)?;
        let mut out = [0u8; 8];
        out.copy_from_slice(slice);
        Ok(out)
    }

    fn fixed32(&mut self) -> Result<[u8; 4], ProtoError> {
        let slice = self.take(4)?;
        let mut out = [0u8; 4];
        out.copy_from_slice(slice);
        Ok(out)
    }
}

pub fn write_varint(out: &mut Vec<u8>, mut value: u64) {
    while value >= 0x80 {
        out.push((value as u8) | 0x80);
        value >>= 7;
    }
    out.push(value as u8);
}

fn write_tag(out: &mut Vec<u8>, number: u32, wire: WireType) {
    write_varint(out, (u64::from(number) << 3) | wire as u64);
}

/// Appends typed fields to one protobuf frame.
#[derive(Debug, Default)]
pub struct ProtoWriter {
    out: Vec<u8>,
}

impl ProtoWriter {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn varint(&mut self, number: u32, value: u64) -> &mut Self {
        write_tag(&mut self.out, number, WireType::Varint);
        write_varint(&mut self.out, value);
        self
    }

    pub fn bool(&mut self, number: u32, value: bool) -> &mut Self {
        self.varint(number, u64::from(value))
    }

    pub fn int64(&mut self, number: u32, value: i64) -> &mut Self {
        self.varint(number, value as u64)
    }

    /// `int32` is sign-extended to 64 bits on the wire, so negative values are
    /// always ten-byte varints.
    pub fn int32(&mut self, number: u32, value: i32) -> &mut Self {
        self.varint(number, value as i64 as u64)
    }

    pub fn fixed64(&mut self, number: u32, value: u64) -> &mut Self {
        write_tag(&mut self.out, number, WireType::Fixed64);
        self.out.extend_from_slice(&value.to_le_bytes());
        self
    }

    /// `float` fields are fixed32 little-endian on the wire.
    pub fn fixed32_f32(&mut self, number: u32, value: f32) -> &mut Self {
        write_tag(&mut self.out, number, WireType::Fixed32);
        self.out.extend_from_slice(&value.to_le_bytes());
        self
    }

    pub fn bytes(&mut self, number: u32, value: &[u8]) -> &mut Self {
        write_tag(&mut self.out, number, WireType::LengthDelimited);
        write_varint(&mut self.out, value.len() as u64);
        self.out.extend_from_slice(value);
        self
    }

    pub fn string(&mut self, number: u32, value: &str) -> &mut Self {
        self.bytes(number, value.as_bytes())
    }

    pub fn message(&mut self, number: u32, value: &[u8]) -> &mut Self {
        self.bytes(number, value)
    }

    pub fn finish(self) -> Vec<u8> {
        self.out
    }

    pub fn as_bytes(&self) -> &[u8] {
        &self.out
    }
}

// ---------------------------------------------------------------------------
// Shared building blocks
// ---------------------------------------------------------------------------

/// A player identity: profile UUID text plus the in-game name.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct UuidAndUsername {
    pub uuid: String,
    pub username: String,
}

impl UuidAndUsername {
    pub fn new(uuid: impl Into<String>, username: impl Into<String>) -> Self {
        Self { uuid: uuid.into(), username: username.into() }
    }

    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        w.string(1, &self.uuid);
        w.string(2, &self.username);
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self {
            uuid: message.string(1)?.unwrap_or_default().to_string(),
            username: message.string(2)?.unwrap_or_default().to_string(),
        })
    }
}

/// `lunarclient.common.v1.Uuid{high64, low64}`: two fixed64 words, not text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Uuid {
    pub high64: u64,
    pub low64: u64,
}

impl Uuid {
    pub fn new(high64: u64, low64: u64) -> Self {
        Self { high64, low64 }
    }

    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        w.fixed64(1, self.high64);
        w.fixed64(2, self.low64);
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self {
            high64: message.fixed64(1).unwrap_or(0),
            low64: message.fixed64(2).unwrap_or(0),
        })
    }
}

/// `google.protobuf.Timestamp{seconds, nanos}`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Timestamp {
    pub seconds: i64,
    pub nanos: i32,
}

impl Timestamp {
    pub fn new(seconds: i64, nanos: i32) -> Self {
        Self { seconds, nanos }
    }

    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        w.int64(1, self.seconds);
        if self.nanos != 0 {
            w.int32(2, self.nanos);
        }
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self {
            seconds: message.int64(1).unwrap_or(0),
            nanos: message.int32(2).unwrap_or(0),
        })
    }
}

/// `Language{minecraft_code}`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Language {
    pub minecraft_code: String,
}

impl Language {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        w.string(1, &self.minecraft_code);
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self { minecraft_code: message.string(1)?.unwrap_or_default().to_string() })
    }
}

/// `LunarClientVersion{git_branch, git_commit, semver}`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LunarClientVersion {
    pub git_branch: String,
    pub git_commit: String,
    pub semver: String,
}

impl LunarClientVersion {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        w.string(1, &self.git_branch);
        w.string(2, &self.git_commit);
        w.string(3, &self.semver);
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self {
            git_branch: message.string(1)?.unwrap_or_default().to_string(),
            git_commit: message.string(2)?.unwrap_or_default().to_string(),
            semver: message.string(3)?.unwrap_or_default().to_string(),
        })
    }
}

/// `MinecraftVersion{enum}`. Field 1 is the enum ordinal (inferred shape).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct MinecraftVersion {
    pub enum_value: u64,
}

impl MinecraftVersion {
    pub fn new(enum_value: u64) -> Self {
        Self { enum_value }
    }

    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        w.varint(1, self.enum_value);
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self { enum_value: message.varint(1).unwrap_or(0) })
    }
}

/// `LauncherVersion` is launcher-owned; only the semver is modelled (inferred field).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LauncherVersion {
    pub semver: String,
}

impl LauncherVersion {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        w.string(1, &self.semver);
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self { semver: message.string(1)?.unwrap_or_default().to_string() })
    }
}

/// `lunarclient.common.v1.MinecraftSkin{texture_id, model}`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MinecraftSkin {
    pub texture_id: String,
    pub model: u64,
}

impl MinecraftSkin {
    pub const MODEL_UNSPECIFIED: u64 = 0;
    pub const MODEL_CLASSIC: u64 = 1;
    pub const MODEL_SLIM: u64 = 2;

    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        if !self.texture_id.is_empty() {
            w.string(1, &self.texture_id);
        }
        w.varint(2, self.model);
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self {
            texture_id: message.string(1)?.unwrap_or_default().to_string(),
            model: message.varint(2).unwrap_or(0),
        })
    }
}

/// `MinecraftIdentity.type`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum IdentityType {
    #[default]
    Unspecified,
    Mojang,
    Microsoft,
}

impl IdentityType {
    pub fn from_enum(value: u64) -> Self {
        match value {
            1 => IdentityType::Mojang,
            2 => IdentityType::Microsoft,
            _ => IdentityType::Unspecified,
        }
    }

    pub fn as_enum(self) -> u64 {
        match self {
            IdentityType::Unspecified => 0,
            IdentityType::Mojang => 1,
            IdentityType::Microsoft => 2,
        }
    }
}

// ---------------------------------------------------------------------------
// Asset-server handshake
// ---------------------------------------------------------------------------

/// `MinecraftIdentity.TextureState`.
pub const TEXTURE_STATE_UNSPECIFIED: u64 = 0;
pub const TEXTURE_STATE_ACTIVE: u64 = 1;
pub const TEXTURE_STATE_INACTIVE: u64 = 2;

/// `MinecraftIdentity.Skin{id, state, skin}`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct IdentitySkin {
    pub id: String,
    pub state: u64,
    pub skin: Option<MinecraftSkin>,
}

impl IdentitySkin {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        if !self.id.is_empty() {
            w.string(1, &self.id);
        }
        w.varint(2, self.state);
        if let Some(skin) = &self.skin {
            w.message(3, &skin.encode());
        }
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self {
            id: message.string(1)?.unwrap_or_default().to_string(),
            state: message.varint(2).unwrap_or(0),
            skin: message.decode_field(3, MinecraftSkin::decode)?,
        })
    }
}

/// `MinecraftIdentity.Cape{id, state, texture_id, alias}`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct IdentityCape {
    pub id: String,
    pub state: u64,
    pub texture_id: String,
    pub alias: String,
}

impl IdentityCape {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        if !self.id.is_empty() {
            w.string(1, &self.id);
        }
        w.varint(2, self.state);
        if !self.texture_id.is_empty() {
            w.string(3, &self.texture_id);
        }
        if !self.alias.is_empty() {
            w.string(4, &self.alias);
        }
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self {
            id: message.string(1)?.unwrap_or_default().to_string(),
            state: message.varint(2).unwrap_or(0),
            texture_id: message.string(3)?.unwrap_or_default().to_string(),
            alias: message.string(4)?.unwrap_or_default().to_string(),
        })
    }
}

/// `Attributes.BannedScope.Type`.
pub const BANNED_SCOPE_TYPE_UNSPECIFIED: u64 = 0;
pub const BANNED_SCOPE_TYPE_MULTIPLAYER: u64 = 1;

/// `MinecraftIdentity.Attributes.BannedScope{type, ban_id, expires, reason, reason_message}`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct BannedScope {
    /// Field 1 `type`.
    pub scope_type: u64,
    pub ban_id: String,
    pub expires: Option<Timestamp>,
    pub reason: String,
    pub reason_message: String,
}

impl BannedScope {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        w.varint(1, self.scope_type);
        if !self.ban_id.is_empty() {
            w.string(2, &self.ban_id);
        }
        if let Some(expires) = &self.expires {
            w.message(3, &expires.encode());
        }
        if !self.reason.is_empty() {
            w.string(4, &self.reason);
        }
        if !self.reason_message.is_empty() {
            w.string(5, &self.reason_message);
        }
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self {
            scope_type: message.varint(1).unwrap_or(0),
            ban_id: message.string(2)?.unwrap_or_default().to_string(),
            expires: message.decode_field(3, Timestamp::decode)?,
            reason: message.string(4)?.unwrap_or_default().to_string(),
            reason_message: message.string(5)?.unwrap_or_default().to_string(),
        })
    }
}

/// `MinecraftIdentity.Attributes`: chat/multiplayer/telemetry privileges.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct IdentityAttributes {
    /// Field names keep the schema's spelling (`priviledge_*`).
    pub privilege_online_chat: bool,
    pub privilege_multiplayer_server: bool,
    pub privilege_multiplayer_realms: bool,
    pub privilege_telemetry: bool,
    pub privilege_optional_telemetry: bool,
    pub profanity_filter_realms: bool,
    pub banned_scopes: Vec<BannedScope>,
}

impl IdentityAttributes {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        w.bool(1, self.privilege_online_chat);
        w.bool(2, self.privilege_multiplayer_server);
        w.bool(3, self.privilege_multiplayer_realms);
        w.bool(4, self.privilege_telemetry);
        w.bool(5, self.privilege_optional_telemetry);
        w.bool(6, self.profanity_filter_realms);
        for scope in &self.banned_scopes {
            w.message(7, &scope.encode());
        }
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self {
            privilege_online_chat: message.bool(1),
            privilege_multiplayer_server: message.bool(2),
            privilege_multiplayer_realms: message.bool(3),
            privilege_telemetry: message.bool(4),
            privilege_optional_telemetry: message.bool(5),
            profanity_filter_realms: message.bool(6),
            banned_scopes: message.repeated_decoded(7, BannedScope::decode)?,
        })
    }
}

/// `MinecraftIdentity.NameChange{last_changed_at, allowed}`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct NameChange {
    pub last_changed_at: Option<Timestamp>,
    pub allowed: bool,
}

impl NameChange {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        if let Some(last_changed_at) = &self.last_changed_at {
            w.message(1, &last_changed_at.encode());
        }
        w.bool(2, self.allowed);
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self {
            last_changed_at: message.decode_field(1, Timestamp::decode)?,
            allowed: message.bool(2),
        })
    }
}

/// `MinecraftIdentity`: fields 1-6 and 8-10 of the harvested schema.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MinecraftIdentity {
    pub player: UuidAndUsername,
    pub identity_type: IdentityType,
    pub authenticator_jwt: String,
    pub skins: Vec<IdentitySkin>,
    pub capes: Vec<IdentityCape>,
    pub attributes: Option<IdentityAttributes>,
    pub created_at: Option<Timestamp>,
    pub name_change: Option<NameChange>,
    pub owns_bedrock_edition: Option<bool>,
}

impl MinecraftIdentity {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        w.message(1, &self.player.encode());
        w.varint(2, self.identity_type.as_enum());
        if !self.authenticator_jwt.is_empty() {
            w.string(3, &self.authenticator_jwt);
        }
        for skin in &self.skins {
            w.message(4, &skin.encode());
        }
        for cape in &self.capes {
            w.message(5, &cape.encode());
        }
        if let Some(attributes) = &self.attributes {
            w.message(6, &attributes.encode());
        }
        if let Some(created_at) = &self.created_at {
            w.message(8, &created_at.encode());
        }
        if let Some(name_change) = &self.name_change {
            w.message(9, &name_change.encode());
        }
        if let Some(owns) = self.owns_bedrock_edition {
            w.bool(10, owns);
        }
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self {
            player: message
                .decode_field(1, UuidAndUsername::decode)?
                .unwrap_or_default(),
            identity_type: IdentityType::from_enum(message.varint(2).unwrap_or(0)),
            authenticator_jwt: message.string(3)?.unwrap_or_default().to_string(),
            skins: message.repeated_decoded(4, IdentitySkin::decode)?,
            capes: message.repeated_decoded(5, IdentityCape::decode)?,
            attributes: message.decode_field(6, IdentityAttributes::decode)?,
            created_at: message.decode_field(8, Timestamp::decode)?,
            name_change: message.decode_field(9, NameChange::decode)?,
            owns_bedrock_edition: message.optional_bool(10),
        })
    }
}

/// `InstalledMod.Type`.
pub const INSTALLED_MOD_TYPE_UNSPECIFIED: u64 = 0;
pub const INSTALLED_MOD_TYPE_FABRIC_INTERNAL: u64 = 1;
pub const INSTALLED_MOD_TYPE_FABRIC_EXTERNAL: u64 = 2;
pub const INSTALLED_MOD_TYPE_FORGE_INTERNAL: u64 = 3;
pub const INSTALLED_MOD_TYPE_FORGE_EXTERNAL: u64 = 4;

/// `InstalledMod{id, name, version, type}`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct InstalledMod {
    pub id: String,
    pub name: String,
    pub version: String,
    /// Field 4 `type`; see the `INSTALLED_MOD_TYPE_*` constants.
    pub mod_type: u64,
}

impl InstalledMod {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        if !self.id.is_empty() {
            w.string(1, &self.id);
        }
        if !self.name.is_empty() {
            w.string(2, &self.name);
        }
        if !self.version.is_empty() {
            w.string(3, &self.version);
        }
        w.varint(4, self.mod_type);
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self {
            id: message.string(1)?.unwrap_or_default().to_string(),
            name: message.string(2)?.unwrap_or_default().to_string(),
            version: message.string(3)?.unwrap_or_default().to_string(),
            mod_type: message.varint(4).unwrap_or(0),
        })
    }
}

/// `lunarclient.common.v1.PlayerModpack`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PlayerModpack {
    pub modrinth_id: String,
    pub name: String,
    pub icon_url: String,
    pub modrinth_version_id: String,
    pub curseforge_id: String,
    pub curseforge_file_id: String,
}

impl PlayerModpack {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        for (number, value) in [
            (1, &self.modrinth_id),
            (2, &self.name),
            (3, &self.icon_url),
            (4, &self.modrinth_version_id),
            (5, &self.curseforge_id),
            (6, &self.curseforge_file_id),
        ] {
            if !value.is_empty() {
                w.string(number, value);
            }
        }
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self {
            modrinth_id: message.string(1)?.unwrap_or_default().to_string(),
            name: message.string(2)?.unwrap_or_default().to_string(),
            icon_url: message.string(3)?.unwrap_or_default().to_string(),
            modrinth_version_id: message.string(4)?.unwrap_or_default().to_string(),
            curseforge_id: message.string(5)?.unwrap_or_default().to_string(),
            curseforge_file_id: message.string(6)?.unwrap_or_default().to_string(),
        })
    }
}

/// `NvidiaGpuMemory{dedicated_vram_kb, total_available_memory_kb}`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct NvidiaGpuMemory {
    pub dedicated_vram_kb: i32,
    pub total_available_memory_kb: i32,
}

impl NvidiaGpuMemory {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        w.int32(1, self.dedicated_vram_kb);
        w.int32(2, self.total_available_memory_kb);
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self {
            dedicated_vram_kb: message.int32(1).unwrap_or(0),
            total_available_memory_kb: message.int32(2).unwrap_or(0),
        })
    }
}

/// `MesaGpuMemory{total_vram_mb, unified_memory}`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct MesaGpuMemory {
    pub total_vram_mb: i32,
    pub unified_memory: bool,
}

impl MesaGpuMemory {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        w.int32(1, self.total_vram_mb);
        w.bool(2, self.unified_memory);
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self {
            total_vram_mb: message.int32(1).unwrap_or(0),
            unified_memory: message.bool(2),
        })
    }
}

/// `GameHandshake.gpu_memory` oneof: 9 `nvidia_memory` / 10 `mesa_memory`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GpuMemory {
    Nvidia(NvidiaGpuMemory),
    Mesa(MesaGpuMemory),
}

/// `setting.v1.ClientSetting` and `setting.v1.LauncherSetting` share one shape.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Setting {
    pub id: String,
    pub value: Option<AnyMessage>,
    pub changed_value: bool,
    pub default_value: bool,
}

pub type ClientSetting = Setting;
pub type LauncherSetting = Setting;

impl Setting {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        if !self.id.is_empty() {
            w.string(1, &self.id);
        }
        if let Some(value) = &self.value {
            w.message(2, &value.encode());
        }
        w.bool(3, self.changed_value);
        w.bool(4, self.default_value);
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self {
            id: message.string(1)?.unwrap_or_default().to_string(),
            value: message.decode_field(2, AnyMessage::decode)?,
            changed_value: message.bool(3),
            default_value: message.bool(4),
        })
    }
}

/// `lunarclient.common.v1.LunarClientUiVersion{git_branch, git_commit}`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LunarClientUiVersion {
    pub git_branch: String,
    pub git_commit: String,
}

impl LunarClientUiVersion {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        if !self.git_branch.is_empty() {
            w.string(1, &self.git_branch);
        }
        if !self.git_commit.is_empty() {
            w.string(2, &self.git_commit);
        }
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self {
            git_branch: message.string(1)?.unwrap_or_default().to_string(),
            git_commit: message.string(2)?.unwrap_or_default().to_string(),
        })
    }
}

/// `lunarclient.common.v1.ServerRichStatus`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ServerRichStatus {
    pub game_name: String,
    pub game_state: String,
    pub player_state: String,
    pub map_name: String,
    pub sub_server: String,
    pub team_current_size: i32,
    pub team_max_size: i32,
    pub source: u64,
    pub game_variant_name: String,
}

impl ServerRichStatus {
    pub const SOURCE_UNSPECIFIED: u64 = 0;
    pub const SOURCE_APOLLO: u64 = 1;
    pub const SOURCE_LUNAR_CLIENT_PARSED: u64 = 2;

    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        for (number, value) in [
            (1, &self.game_name),
            (2, &self.game_state),
            (3, &self.player_state),
            (4, &self.map_name),
            (5, &self.sub_server),
        ] {
            if !value.is_empty() {
                w.string(number, value);
            }
        }
        w.int32(6, self.team_current_size);
        w.int32(7, self.team_max_size);
        w.varint(8, self.source);
        if !self.game_variant_name.is_empty() {
            w.string(9, &self.game_variant_name);
        }
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self {
            game_name: message.string(1)?.unwrap_or_default().to_string(),
            game_state: message.string(2)?.unwrap_or_default().to_string(),
            player_state: message.string(3)?.unwrap_or_default().to_string(),
            map_name: message.string(4)?.unwrap_or_default().to_string(),
            sub_server: message.string(5)?.unwrap_or_default().to_string(),
            team_current_size: message.int32(6).unwrap_or(0),
            team_max_size: message.int32(7).unwrap_or(0),
            source: message.varint(8).unwrap_or(0),
            game_variant_name: message.string(9)?.unwrap_or_default().to_string(),
        })
    }
}

/// `InboundServer{server_ip, rich_status}`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct InboundServer {
    pub server_ip: String,
    pub rich_status: Option<ServerRichStatus>,
}

impl InboundServer {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        if !self.server_ip.is_empty() {
            w.string(1, &self.server_ip);
        }
        if let Some(status) = &self.rich_status {
            w.message(2, &status.encode());
        }
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self {
            server_ip: message.string(1)?.unwrap_or_default().to_string(),
            rich_status: message.decode_field(2, ServerRichStatus::decode)?,
        })
    }
}

/// `InboundHostedWorld{world_host}`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct InboundHostedWorld {
    pub world_host: Uuid,
}

impl InboundHostedWorld {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        w.message(1, &self.world_host.encode());
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self {
            world_host: message
                .decode_field(1, Uuid::decode)?
                .unwrap_or_default(),
        })
    }
}

/// `InboundInGame{minecraft_version, is_launch, modpack, is_badlion}`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct InboundInGame {
    pub minecraft_version: MinecraftVersion,
    pub is_launch: bool,
    pub modpack: Option<PlayerModpack>,
    pub is_badlion: bool,
}

impl InboundInGame {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        w.message(1, &self.minecraft_version.encode());
        w.bool(2, self.is_launch);
        if let Some(modpack) = &self.modpack {
            w.message(3, &modpack.encode());
        }
        w.bool(4, self.is_badlion);
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self {
            minecraft_version: message
                .decode_field(1, MinecraftVersion::decode)?
                .unwrap_or_default(),
            is_launch: message.bool(2),
            modpack: message.decode_field(3, PlayerModpack::decode)?,
            is_badlion: message.bool(4),
        })
    }
}

/// `InboundRewindWorld{type}`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct InboundRewindWorld {
    pub rewind_type: u64,
}

impl InboundRewindWorld {
    pub const TYPE_UNSPECIFIED: u64 = 0;
    pub const TYPE_PROJECT: u64 = 1;
    pub const TYPE_PREVIEW: u64 = 2;

    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        w.varint(1, self.rewind_type);
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self { rewind_type: message.varint(1).unwrap_or(0) })
    }
}

/// `lunarclient.common.v1.InboundLocation`: who the game says it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InboundLocation {
    Server(InboundServer),
    SinglePlayer,
    MinecraftRealms,
    InMenus,
    InLauncher,
    HostedWorld(InboundHostedWorld),
    ReplayWorld,
    InGame(InboundInGame),
    RewindWorld(InboundRewindWorld),
}

impl InboundLocation {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        match self {
            InboundLocation::Server(server) => w.message(1, &server.encode()),
            InboundLocation::SinglePlayer => w.message(2, &[]),
            InboundLocation::MinecraftRealms => w.message(3, &[]),
            InboundLocation::InMenus => w.message(4, &[]),
            InboundLocation::InLauncher => w.message(5, &[]),
            InboundLocation::HostedWorld(world) => w.message(6, &world.encode()),
            InboundLocation::ReplayWorld => w.message(7, &[]),
            InboundLocation::InGame(game) => w.message(8, &game.encode()),
            InboundLocation::RewindWorld(rewind) => w.message(9, &rewind.encode()),
        };
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        if let Some(server) = message.decode_field(1, InboundServer::decode)? {
            return Ok(InboundLocation::Server(server));
        }
        for (number, variant) in [
            (2, InboundLocation::SinglePlayer),
            (3, InboundLocation::MinecraftRealms),
            (4, InboundLocation::InMenus),
            (5, InboundLocation::InLauncher),
        ] {
            if message.bytes(number)?.is_some() {
                return Ok(variant);
            }
        }
        if let Some(world) = message.decode_field(6, InboundHostedWorld::decode)? {
            return Ok(InboundLocation::HostedWorld(world));
        }
        if message.bytes(7)?.is_some() {
            return Ok(InboundLocation::ReplayWorld);
        }
        if let Some(game) = message.decode_field(8, InboundInGame::decode)? {
            return Ok(InboundLocation::InGame(game));
        }
        if let Some(rewind) = message.decode_field(9, InboundRewindWorld::decode)? {
            return Ok(InboundLocation::RewindWorld(rewind));
        }
        Err(ProtoError::WrongWireType { field: 1, expected: "an InboundLocation variant" })
    }
}

/// `GameHandshake` (the game-specific half of the handshake).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct GameHandshake {
    pub minecraft_version: MinecraftVersion,
    pub lunar_client_version: LunarClientVersion,
    pub location: Option<InboundLocation>,
    pub ichor_modules: Vec<String>,
    pub installed_mods: Vec<InstalledMod>,
    pub modpack: Option<PlayerModpack>,
    pub gl_extensions: Vec<String>,
    pub launch_id: String,
    /// Oneof `gpu_memory`: field 9 `nvidia_memory` or field 10 `mesa_memory`.
    pub gpu_memory: Option<GpuMemory>,
    pub settings: Vec<ClientSetting>,
    pub lunar_client_ui_version: Option<LunarClientUiVersion>,
    /// Field 13: from our older notes; absent from the harvested dump.
    pub gpu_name: String,
    /// Field 14: from our older notes; absent from the harvested dump.
    pub processor_name: String,
}

impl GameHandshake {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        w.message(1, &self.minecraft_version.encode());
        w.message(2, &self.lunar_client_version.encode());
        if let Some(location) = &self.location {
            w.message(3, &location.encode());
        }
        for module in &self.ichor_modules {
            w.string(4, module);
        }
        for installed in &self.installed_mods {
            w.message(5, &installed.encode());
        }
        if let Some(modpack) = &self.modpack {
            w.message(6, &modpack.encode());
        }
        for extension in &self.gl_extensions {
            w.string(7, extension);
        }
        if !self.launch_id.is_empty() {
            w.string(8, &self.launch_id);
        }
        if let Some(memory) = &self.gpu_memory {
            match memory {
                GpuMemory::Nvidia(memory) => {
                    w.message(9, &memory.encode());
                }
                GpuMemory::Mesa(memory) => {
                    w.message(10, &memory.encode());
                }
            }
        }
        for setting in &self.settings {
            w.message(11, &setting.encode());
        }
        if let Some(version) = &self.lunar_client_ui_version {
            w.message(12, &version.encode());
        }
        if !self.gpu_name.is_empty() {
            w.string(13, &self.gpu_name);
        }
        if !self.processor_name.is_empty() {
            w.string(14, &self.processor_name);
        }
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        let gpu_memory = if let Some(memory) = message.decode_field(9, NvidiaGpuMemory::decode)? {
            Some(GpuMemory::Nvidia(memory))
        } else {
            message.decode_field(10, MesaGpuMemory::decode)?.map(GpuMemory::Mesa)
        };
        Ok(Self {
            minecraft_version: message
                .decode_field(1, MinecraftVersion::decode)?
                .unwrap_or_default(),
            lunar_client_version: message
                .decode_field(2, LunarClientVersion::decode)?
                .unwrap_or_default(),
            location: message.decode_field(3, InboundLocation::decode)?,
            ichor_modules: message.repeated_strings(4)?,
            installed_mods: message.repeated_decoded(5, InstalledMod::decode)?,
            modpack: message.decode_field(6, PlayerModpack::decode)?,
            gl_extensions: message.repeated_strings(7)?,
            launch_id: message.string(8)?.unwrap_or_default().to_string(),
            gpu_memory,
            settings: message.repeated_decoded(11, Setting::decode)?,
            lunar_client_ui_version: message.decode_field(12, LunarClientUiVersion::decode)?,
            gpu_name: message.string(13)?.unwrap_or_default().to_string(),
            processor_name: message.string(14)?.unwrap_or_default().to_string(),
        })
    }
}

/// One `map<string, string>` entry: `InboundRadioTrack.CustomMetadataEntry`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CustomMetadataEntry {
    pub key: String,
    pub value: String,
}

impl CustomMetadataEntry {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        if !self.key.is_empty() {
            w.string(1, &self.key);
        }
        if !self.value.is_empty() {
            w.string(2, &self.value);
        }
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self {
            key: message.string(1)?.unwrap_or_default().to_string(),
            value: message.string(2)?.unwrap_or_default().to_string(),
        })
    }
}

/// `lunarclient.websocket.radio.v1.InboundRadioTrack`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct InboundRadioTrack {
    pub title: String,
    pub track_id: i32,
    pub asset_id: i32,
    pub liked: bool,
    pub artist_names: Vec<String>,
    pub duration: i32,
    pub progress: i32,
    pub position: i32,
    pub paused: bool,
    pub image_url: String,
    pub custom_metadata: Vec<CustomMetadataEntry>,
    pub album_name: String,
    pub royalty_free_usage_report_id: String,
}

impl InboundRadioTrack {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        if !self.title.is_empty() {
            w.string(1, &self.title);
        }
        w.int32(2, self.track_id);
        w.int32(3, self.asset_id);
        w.bool(4, self.liked);
        for artist in &self.artist_names {
            w.string(5, artist);
        }
        w.int32(7, self.duration);
        w.int32(8, self.progress);
        w.int32(9, self.position);
        w.bool(10, self.paused);
        if !self.image_url.is_empty() {
            w.string(11, &self.image_url);
        }
        for entry in &self.custom_metadata {
            w.message(12, &entry.encode());
        }
        if !self.album_name.is_empty() {
            w.string(13, &self.album_name);
        }
        if !self.royalty_free_usage_report_id.is_empty() {
            w.string(14, &self.royalty_free_usage_report_id);
        }
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self {
            title: message.string(1)?.unwrap_or_default().to_string(),
            track_id: message.int32(2).unwrap_or(0),
            asset_id: message.int32(3).unwrap_or(0),
            liked: message.bool(4),
            artist_names: message.repeated_strings(5)?,
            duration: message.int32(7).unwrap_or(0),
            progress: message.int32(8).unwrap_or(0),
            position: message.int32(9).unwrap_or(0),
            paused: message.bool(10),
            image_url: message.string(11)?.unwrap_or_default().to_string(),
            custom_metadata: message.repeated_decoded(12, CustomMetadataEntry::decode)?,
            album_name: message.string(13)?.unwrap_or_default().to_string(),
            royalty_free_usage_report_id: message.string(14)?.unwrap_or_default().to_string(),
        })
    }
}

/// `InboundRadioStation.StationType` / `MonetizationType`.
pub const RADIO_STATION_TYPE_UNSPECIFIED: u64 = 0;
pub const RADIO_STATION_TYPE_LICENSED: u64 = 1;
pub const RADIO_STATION_TYPE_ROYALTY_FREE: u64 = 2;
pub const RADIO_MONETIZATION_TYPE_UNSPECIFIED: u64 = 0;
pub const RADIO_MONETIZATION_TYPE_INTERNAL_AD_FUNDED: u64 = 1;
pub const RADIO_MONETIZATION_TYPE_EXTERNAL_AD_FUNDED: u64 = 2;
pub const RADIO_MONETIZATION_TYPE_PREMIUM: u64 = 3;

/// `lunarclient.websocket.radio.v1.InboundRadioStation`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct InboundRadioStation {
    pub name: String,
    pub description: String,
    pub station_id: String,
    pub track_count: i32,
    pub station_type: u64,
    pub monetization_type: u64,
    pub duration: i32,
    pub licensed_session_id: String,
    pub image_url: String,
}

impl InboundRadioStation {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        if !self.name.is_empty() {
            w.string(1, &self.name);
        }
        if !self.description.is_empty() {
            w.string(2, &self.description);
        }
        if !self.station_id.is_empty() {
            w.string(3, &self.station_id);
        }
        w.int32(4, self.track_count);
        w.varint(5, self.station_type);
        w.varint(6, self.monetization_type);
        w.int32(7, self.duration);
        if !self.licensed_session_id.is_empty() {
            w.string(8, &self.licensed_session_id);
        }
        if !self.image_url.is_empty() {
            w.string(9, &self.image_url);
        }
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self {
            name: message.string(1)?.unwrap_or_default().to_string(),
            description: message.string(2)?.unwrap_or_default().to_string(),
            station_id: message.string(3)?.unwrap_or_default().to_string(),
            track_count: message.int32(4).unwrap_or(0),
            station_type: message.varint(5).unwrap_or(0),
            monetization_type: message.varint(6).unwrap_or(0),
            duration: message.int32(7).unwrap_or(0),
            licensed_session_id: message.string(8)?.unwrap_or_default().to_string(),
            image_url: message.string(9)?.unwrap_or_default().to_string(),
        })
    }
}

/// `InboundRadioInfo{track, station}`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct InboundRadioInfo {
    pub track: Option<InboundRadioTrack>,
    pub station: Option<InboundRadioStation>,
}

impl InboundRadioInfo {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        if let Some(track) = &self.track {
            w.message(1, &track.encode());
        }
        if let Some(station) = &self.station {
            w.message(2, &station.encode());
        }
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self {
            track: message.decode_field(1, InboundRadioTrack::decode)?,
            station: message.decode_field(2, InboundRadioStation::decode)?,
        })
    }
}

/// `LauncherHandshake.ElectronBinariesType`.
pub const ELECTRON_BINARIES_TYPE_UNSPECIFIED: u64 = 0;
pub const ELECTRON_BINARIES_TYPE_OVERWOLF_OW_ELECTRON: u64 = 1;
pub const ELECTRON_BINARIES_TYPE_ELECTRON: u64 = 2;

/// `LauncherHandshake` (launcher-only state).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LauncherHandshake {
    pub environment: String,
    pub session_id: String,
    pub updater_stream: String,
    /// Field 4; see the `ELECTRON_BINARIES_TYPE_*` constants.
    pub electron_binaries_type: u64,
    pub elevated: bool,
    pub silent_start: bool,
    pub uptime_since_start: i32,
    pub started_at: Option<Timestamp>,
    /// Field 9 is `int32` in the schema.
    pub build_number: i32,
    pub git_commit_hash: String,
    pub git_short_commit_hash: String,
    pub radio_info: Option<InboundRadioInfo>,
    pub optimized_ads: bool,
    pub analytics: bool,
    pub owahe: bool,
    pub settings: Vec<LauncherSetting>,
    pub safe_storage: bool,
}

impl LauncherHandshake {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        if !self.environment.is_empty() {
            w.string(1, &self.environment);
        }
        if !self.session_id.is_empty() {
            w.string(2, &self.session_id);
        }
        if !self.updater_stream.is_empty() {
            w.string(3, &self.updater_stream);
        }
        w.varint(4, self.electron_binaries_type);
        w.bool(5, self.elevated);
        w.bool(6, self.silent_start);
        w.int32(7, self.uptime_since_start);
        if let Some(started_at) = &self.started_at {
            w.message(8, &started_at.encode());
        }
        w.int32(9, self.build_number);
        if !self.git_commit_hash.is_empty() {
            w.string(10, &self.git_commit_hash);
        }
        if !self.git_short_commit_hash.is_empty() {
            w.string(11, &self.git_short_commit_hash);
        }
        if let Some(radio) = &self.radio_info {
            w.message(12, &radio.encode());
        }
        w.bool(13, self.optimized_ads);
        w.bool(14, self.analytics);
        w.bool(15, self.owahe);
        for setting in &self.settings {
            w.message(16, &setting.encode());
        }
        w.bool(17, self.safe_storage);
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self {
            environment: message.string(1)?.unwrap_or_default().to_string(),
            session_id: message.string(2)?.unwrap_or_default().to_string(),
            updater_stream: message.string(3)?.unwrap_or_default().to_string(),
            electron_binaries_type: message.varint(4).unwrap_or(0),
            elevated: message.bool(5),
            silent_start: message.bool(6),
            uptime_since_start: message.int32(7).unwrap_or(0),
            started_at: message.decode_field(8, Timestamp::decode)?,
            build_number: message.int32(9).unwrap_or(0),
            git_commit_hash: message.string(10)?.unwrap_or_default().to_string(),
            git_short_commit_hash: message.string(11)?.unwrap_or_default().to_string(),
            radio_info: message.decode_field(12, InboundRadioInfo::decode)?,
            optimized_ads: message.bool(13),
            analytics: message.bool(14),
            owahe: message.bool(15),
            settings: message.repeated_decoded(16, Setting::decode)?,
            safe_storage: message.bool(17),
        })
    }
}

/// The bare `Handshake` protobuf: the first frame on the asset socket.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Handshake {
    pub identity: Option<MinecraftIdentity>,
    pub launcher_version: Option<LauncherVersion>,
    pub installation_id: String,
    pub hwid: String,
    pub operating_system: String,
    pub cpu_architecture: String,
    pub language: Option<Language>,
    pub game_handshake: Option<GameHandshake>,
    pub launcher_handshake: Option<LauncherHandshake>,
    pub canary_token: String,
    pub operating_system_release: String,
    pub overwolf_muid: String,
}

impl Handshake {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        if let Some(identity) = &self.identity {
            w.message(1, &identity.encode());
        }
        if let Some(version) = &self.launcher_version {
            w.message(2, &version.encode());
        }
        if !self.installation_id.is_empty() {
            w.string(3, &self.installation_id);
        }
        if !self.hwid.is_empty() {
            w.string(4, &self.hwid);
        }
        if !self.operating_system.is_empty() {
            w.string(5, &self.operating_system);
        }
        if !self.cpu_architecture.is_empty() {
            w.string(6, &self.cpu_architecture);
        }
        if let Some(language) = &self.language {
            w.message(7, &language.encode());
        }
        if let Some(game) = &self.game_handshake {
            w.message(8, &game.encode());
        }
        if let Some(launcher) = &self.launcher_handshake {
            w.message(9, &launcher.encode());
        }
        if !self.canary_token.is_empty() {
            w.string(10, &self.canary_token);
        }
        if !self.operating_system_release.is_empty() {
            w.string(11, &self.operating_system_release);
        }
        if !self.overwolf_muid.is_empty() {
            w.string(12, &self.overwolf_muid);
        }
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self {
            identity: message.decode_field(1, MinecraftIdentity::decode)?,
            launcher_version: message.decode_field(2, LauncherVersion::decode)?,
            installation_id: message.string(3)?.unwrap_or_default().to_string(),
            hwid: message.string(4)?.unwrap_or_default().to_string(),
            operating_system: message.string(5)?.unwrap_or_default().to_string(),
            cpu_architecture: message.string(6)?.unwrap_or_default().to_string(),
            language: message.decode_field(7, Language::decode)?,
            game_handshake: message.decode_field(8, GameHandshake::decode)?,
            launcher_handshake: message.decode_field(9, LauncherHandshake::decode)?,
            canary_token: message.string(10)?.unwrap_or_default().to_string(),
            operating_system_release: message.string(11)?.unwrap_or_default().to_string(),
            overwolf_muid: message.string(12)?.unwrap_or_default().to_string(),
        })
    }
}

/// `SessionIdentifyPush{session_id}` (field 1, a UUID string).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SessionIdentifyPush {
    pub session_id: String,
}

impl SessionIdentifyPush {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        w.string(1, &self.session_id);
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self { session_id: message.string(1)?.unwrap_or_default().to_string() })
    }
}

/// One entry of `GameHeartbeatRequest.mods` (`map<string, bool>`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ModsEntry {
    pub key: String,
    pub value: bool,
}

impl ModsEntry {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        if !self.key.is_empty() {
            w.string(1, &self.key);
        }
        w.bool(2, self.value);
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self {
            key: message.string(1)?.unwrap_or_default().to_string(),
            value: message.bool(2),
        })
    }
}

/// `GameHeartbeatRequest{map<string, bool> mods}`.
///
/// The harvested `heartbeat/v1/service.proto` kept only the generated
/// `ModsEntry{1:key, 2:value}` nested type: the field that carries the map was
/// lost in extraction, so its field number is **not confirmed**. Do not guess
/// it: capture one GameHeartbeat frame and read the tag before adding `mods`
/// here ([`GameHeartbeatRequest::MODS_FIELD_CANDIDATE`] is a guess, not a fact).
/// A map is encoded as repeated `ModsEntry` messages, one per key.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct GameHeartbeatRequest;

impl GameHeartbeatRequest {
    /// Unconfirmed: the field number a capture still has to prove.
    pub const MODS_FIELD_CANDIDATE: u32 = 1;

    pub fn encode(&self) -> Vec<u8> {
        Vec::new()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        // Unknown fields (including the unconfirmed mods map) are forward-compatible.
        let _message = ProtoMessage::decode(bytes)?;
        Ok(Self)
    }
}

// ---------------------------------------------------------------------------
// RPC envelope
// ---------------------------------------------------------------------------

/// `ServerboundWebSocketMessage{request_id, service, method, input}`.
///
/// `request_id` is `bytes` in the schema. It stays text here because every id
/// this client emits is an ASCII counter or UUID: encode/decode go through the
/// bytes accessors (identical wire form for text) and reject non-UTF-8 ids.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RpcRequest {
    pub request_id: String,
    pub service: String,
    pub method: String,
    pub input: Vec<u8>,
}

impl RpcRequest {
    pub fn request_id_bytes(&self) -> &[u8] {
        self.request_id.as_bytes()
    }

    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        w.bytes(1, self.request_id.as_bytes());
        w.string(2, &self.service);
        w.string(3, &self.method);
        w.bytes(4, &self.input);
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self {
            request_id: request_id_from_bytes(message.bytes(1)?)?,
            service: message.string(2)?.unwrap_or_default().to_string(),
            method: message.string(3)?.unwrap_or_default().to_string(),
            input: message.bytes(4)?.unwrap_or_default().to_vec(),
        })
    }
}

/// `WebSocketRpcResponse{request_id, output}` with `request_id` as `bytes`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RpcResponse {
    pub request_id: String,
    pub output: Vec<u8>,
}

impl RpcResponse {
    pub fn request_id_bytes(&self) -> &[u8] {
        self.request_id.as_bytes()
    }

    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        w.bytes(1, self.request_id.as_bytes());
        w.bytes(2, &self.output);
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self {
            request_id: request_id_from_bytes(message.bytes(1)?)?,
            output: message.bytes(2)?.unwrap_or_default().to_vec(),
        })
    }
}

/// `request_id` is a protobuf `bytes` field; our ids are text.
fn request_id_from_bytes(bytes: Option<&[u8]>) -> Result<String, ProtoError> {
    match bytes {
        None => Ok(String::new()),
        Some(bytes) => std::str::from_utf8(bytes)
            .map(str::to_string)
            .map_err(|_| ProtoError::InvalidUtf8 { field: 1 }),
    }
}

/// `google.protobuf.Any{type_url, value}`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AnyMessage {
    pub type_url: String,
    pub value: Vec<u8>,
}

impl AnyMessage {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        w.string(1, &self.type_url);
        w.bytes(2, &self.value);
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self {
            type_url: message.string(1)?.unwrap_or_default().to_string(),
            value: message.bytes(2)?.unwrap_or_default().to_vec(),
        })
    }

    /// The last path segment of `type_url` (`type.googleapis.com/pkg.Name` -> `pkg.Name`).
    pub fn type_name(&self) -> &str {
        self.type_url.rsplit('/').next().unwrap_or(&self.type_url)
    }
}

/// `ClientboundWebSocketMessage` oneof: 1 `rpc_response`, 2 `push_notification`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClientboundMessage {
    RpcResponse(RpcResponse),
    PushNotification(AnyMessage),
}

impl ClientboundMessage {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        match self {
            ClientboundMessage::RpcResponse(response) => w.message(1, &response.encode()),
            ClientboundMessage::PushNotification(any) => w.message(2, &any.encode()),
        };
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        if let Some(response) = message.decode_field(1, RpcResponse::decode)? {
            return Ok(ClientboundMessage::RpcResponse(response));
        }
        if let Some(any) = message.decode_field(2, AnyMessage::decode)? {
            return Ok(ClientboundMessage::PushNotification(any));
        }
        Err(ProtoError::WrongWireType {
            field: 1,
            expected: "rpc_response or push_notification",
        })
    }
}

/// `WebSocketRichClosePush`: server-pinned reconnect delay, reason and JWT.
///
/// Schema: `1:reconnect_delay` (enum), `2:reason`, `3:reconnect_authenticator_jwt`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RichClosePush {
    /// 0 unspecified, 1 immediate, 2 normal.
    pub reconnect_delay: u64,
    pub reason: String,
    pub reconnect_authenticator_jwt: String,
}

impl RichClosePush {
    pub const DELAY_UNSPECIFIED: u64 = 0;
    pub const DELAY_IMMEDIATE: u64 = 1;
    pub const DELAY_NORMAL: u64 = 2;

    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        w.varint(1, self.reconnect_delay);
        if !self.reason.is_empty() {
            w.string(2, &self.reason);
        }
        if !self.reconnect_authenticator_jwt.is_empty() {
            w.string(3, &self.reconnect_authenticator_jwt);
        }
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self {
            reconnect_delay: message.varint(1).unwrap_or(0),
            reason: message.string(2)?.unwrap_or_default().to_string(),
            reconnect_authenticator_jwt: message.string(3)?.unwrap_or_default().to_string(),
        })
    }
}

// ---------------------------------------------------------------------------
// Authenticator exchange
// ---------------------------------------------------------------------------

/// `HelloMessage{identity, initiator}`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct HelloMessage {
    pub identity: UuidAndUsername,
    pub initiator: String,
}

impl HelloMessage {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        w.message(1, &self.identity.encode());
        w.string(2, &self.initiator);
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self {
            identity: message
                .decode_field(1, UuidAndUsername::decode)?
                .unwrap_or_default(),
            initiator: message.string(2)?.unwrap_or_default().to_string(),
        })
    }
}

/// `EncryptionRequestMessage{public_key, random_bytes}`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct EncryptionRequestMessage {
    pub public_key: Vec<u8>,
    pub random_bytes: Vec<u8>,
}

impl EncryptionRequestMessage {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        w.bytes(1, &self.public_key);
        w.bytes(2, &self.random_bytes);
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self {
            public_key: message.bytes(1)?.unwrap_or_default().to_vec(),
            random_bytes: message.bytes(2)?.unwrap_or_default().to_vec(),
        })
    }
}

/// `EncryptionResponseMessage{secret_key, public_key}` (both RSA-encrypted).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct EncryptionResponseMessage {
    pub secret_key: Vec<u8>,
    pub public_key: Vec<u8>,
}

impl EncryptionResponseMessage {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        w.bytes(1, &self.secret_key);
        w.bytes(2, &self.public_key);
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self {
            secret_key: message.bytes(1)?.unwrap_or_default().to_vec(),
            public_key: message.bytes(2)?.unwrap_or_default().to_vec(),
        })
    }
}

/// `EncryptionFailMessage{reason}`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct EncryptionFailMessage {
    pub reason: String,
}

impl EncryptionFailMessage {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        w.string(1, &self.reason);
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self { reason: message.string(1)?.unwrap_or_default().to_string() })
    }
}

/// `AuthSuccessMessage{jwt, encrypted_jwt}`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AuthSuccessMessage {
    pub jwt: String,
    pub encrypted_jwt: Vec<u8>,
}

impl AuthSuccessMessage {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        w.string(1, &self.jwt);
        w.bytes(2, &self.encrypted_jwt);
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self {
            jwt: message.string(1)?.unwrap_or_default().to_string(),
            encrypted_jwt: message.bytes(2)?.unwrap_or_default().to_vec(),
        })
    }
}

/// Authenticator `ServerboundWebSocketMessage` oneof: 1 `hello`, 2 `encryption_response`
/// (inferred field numbers).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AuthServerbound {
    Hello(HelloMessage),
    EncryptionResponse(EncryptionResponseMessage),
}

impl AuthServerbound {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        match self {
            AuthServerbound::Hello(hello) => w.message(1, &hello.encode()),
            AuthServerbound::EncryptionResponse(response) => {
                w.message(2, &response.encode())
            }
        };
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        if let Some(hello) = message.decode_field(1, HelloMessage::decode)? {
            return Ok(AuthServerbound::Hello(hello));
        }
        if let Some(response) = message.decode_field(2, EncryptionResponseMessage::decode)? {
            return Ok(AuthServerbound::EncryptionResponse(response));
        }
        Err(ProtoError::WrongWireType {
            field: 1,
            expected: "hello or encryption_response",
        })
    }
}

/// Authenticator `ClientboundWebSocketMessage` oneof: 1 `encryption_request`,
/// 2 `encryption_fail`, 3 `auth_success` (inferred field numbers).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AuthClientbound {
    EncryptionRequest(EncryptionRequestMessage),
    EncryptionFail(EncryptionFailMessage),
    AuthSuccess(AuthSuccessMessage),
}

impl AuthClientbound {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        match self {
            AuthClientbound::EncryptionRequest(request) => w.message(1, &request.encode()),
            AuthClientbound::EncryptionFail(fail) => w.message(2, &fail.encode()),
            AuthClientbound::AuthSuccess(success) => w.message(3, &success.encode()),
        };
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        if let Some(request) = message.decode_field(1, EncryptionRequestMessage::decode)? {
            return Ok(AuthClientbound::EncryptionRequest(request));
        }
        if let Some(fail) = message.decode_field(2, EncryptionFailMessage::decode)? {
            return Ok(AuthClientbound::EncryptionFail(fail));
        }
        if let Some(success) = message.decode_field(3, AuthSuccessMessage::decode)? {
            return Ok(AuthClientbound::AuthSuccess(success));
        }
        Err(ProtoError::WrongWireType {
            field: 1,
            expected: "encryption_request, encryption_fail or auth_success",
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generic_message_round_trips_and_keeps_unknown_fields() {
        let mut w = ProtoWriter::new();
        w.string(1, "hello").varint(2, 42).bool(3, true);
        let bytes = w.finish();
        let message = ProtoMessage::decode(&bytes).unwrap();
        assert_eq!(message.string(1).unwrap(), Some("hello"));
        assert_eq!(message.varint(2), Some(42));
        assert!(message.bool(3));
        assert_eq!(message.encode(), bytes);
    }

    #[test]
    fn decode_rejects_truncation_and_bad_lengths() {
        // Field 1, length-delimited, claims 5 bytes with 2 present.
        let bytes = [0x0a, 0x05, b'a', b'b'];
        assert!(matches!(
            ProtoMessage::decode(&bytes),
            Err(ProtoError::LengthOutOfRange { .. })
        ));
        // Field 1 varint with a continuation byte and nothing after it.
        assert_eq!(ProtoMessage::decode(&[0x08, 0x80]), Err(ProtoError::Truncated));
        // Field number 0.
        assert_eq!(ProtoMessage::decode(&[0x00]), Err(ProtoError::FieldNumberZero));
        // Wire type 3 (start group) is not supported.
        assert!(matches!(
            ProtoMessage::decode(&[0x0b]),
            Err(ProtoError::InvalidWireType(3))
        ));
    }

    #[test]
    fn varints_are_capped_at_ten_bytes() {
        let mut bytes = vec![0x08];
        bytes.extend(std::iter::repeat(0x80).take(10));
        bytes.push(0x01);
        assert_eq!(ProtoMessage::decode(&bytes), Err(ProtoError::InvalidVarint));
    }

    #[test]
    fn oversized_and_too_deep_frames_fail_closed() {
        let limits = ProtoLimits { max_bytes: 4, max_fields: 1, max_depth: 2 };
        assert!(matches!(
            ProtoMessage::decode_with(&[0; 5], limits),
            Err(ProtoError::TooLarge { .. })
        ));
        let mut w = ProtoWriter::new();
        w.varint(1, 1).varint(2, 2);
        assert!(matches!(
            ProtoMessage::decode_with(&w.finish(), limits),
            Err(ProtoError::TooManyFields { .. })
        ));
    }

    #[test]
    fn handshake_round_trips() {
        let handshake = Handshake {
            identity: Some(MinecraftIdentity {
                player: UuidAndUsername::new("0123456789abcdef0123456789abcdef", "Steve"),
                identity_type: IdentityType::Microsoft,
                authenticator_jwt: "jwt.value.sig".to_string(),
                skins: vec![IdentitySkin {
                    id: "skin-id".to_string(),
                    state: TEXTURE_STATE_ACTIVE,
                    skin: Some(MinecraftSkin {
                        texture_id: "skin-texture".to_string(),
                        model: MinecraftSkin::MODEL_SLIM,
                    }),
                }],
                capes: vec![IdentityCape {
                    id: "cape-id".to_string(),
                    state: TEXTURE_STATE_INACTIVE,
                    texture_id: "cape-texture".to_string(),
                    alias: "cape-alias".to_string(),
                }],
                attributes: Some(IdentityAttributes {
                    privilege_online_chat: true,
                    privilege_multiplayer_server: true,
                    privilege_multiplayer_realms: false,
                    privilege_telemetry: true,
                    privilege_optional_telemetry: false,
                    profanity_filter_realms: true,
                    banned_scopes: vec![BannedScope {
                        scope_type: BANNED_SCOPE_TYPE_MULTIPLAYER,
                        ban_id: "ban-id".to_string(),
                        expires: Some(Timestamp::new(1_800_000_000, 0)),
                        reason: "reason".to_string(),
                        reason_message: "reason message".to_string(),
                    }],
                }),
                created_at: Some(Timestamp::new(1_700_000_000, 123)),
                name_change: Some(NameChange {
                    last_changed_at: Some(Timestamp::new(1_690_000_000, 0)),
                    allowed: true,
                }),
                owns_bedrock_edition: Some(true),
            }),
            launcher_version: Some(LauncherVersion { semver: "3.6.3".to_string() }),
            installation_id: "install".to_string(),
            hwid: "hwid".to_string(),
            operating_system: "Windows 11".to_string(),
            cpu_architecture: "x86_64".to_string(),
            language: Some(Language { minecraft_code: "en_us".to_string() }),
            game_handshake: Some(GameHandshake {
                minecraft_version: MinecraftVersion::new(47),
                lunar_client_version: LunarClientVersion {
                    git_branch: "main".to_string(),
                    git_commit: "deadbeef".to_string(),
                    semver: "3.6.3".to_string(),
                },
                location: Some(InboundLocation::InGame(InboundInGame {
                    minecraft_version: MinecraftVersion::new(47),
                    is_launch: true,
                    modpack: Some(PlayerModpack {
                        name: "pack".to_string(),
                        ..Default::default()
                    }),
                    is_badlion: false,
                })),
                ichor_modules: vec!["ichor".to_string(), "legacy".to_string()],
                installed_mods: vec![InstalledMod {
                    id: "sodium".to_string(),
                    name: "Sodium".to_string(),
                    version: "0.5.8".to_string(),
                    mod_type: INSTALLED_MOD_TYPE_FABRIC_EXTERNAL,
                }],
                modpack: Some(PlayerModpack {
                    modrinth_id: "modrinth-id".to_string(),
                    name: "pack".to_string(),
                    icon_url: "https://icon".to_string(),
                    modrinth_version_id: "version-id".to_string(),
                    curseforge_id: "curseforge-id".to_string(),
                    curseforge_file_id: "file-id".to_string(),
                }),
                gl_extensions: vec!["GL_ARB".to_string()],
                launch_id: "launch".to_string(),
                gpu_memory: Some(GpuMemory::Nvidia(NvidiaGpuMemory {
                    dedicated_vram_kb: 8192,
                    total_available_memory_kb: 16384,
                })),
                settings: vec![Setting {
                    id: "client-setting".to_string(),
                    value: Some(AnyMessage {
                        type_url: "type.googleapis.com/google.protobuf.BoolValue".to_string(),
                        value: vec![1],
                    }),
                    changed_value: true,
                    default_value: false,
                }],
                lunar_client_ui_version: Some(LunarClientUiVersion {
                    git_branch: "main".to_string(),
                    git_commit: "abcdef".to_string(),
                }),
                gpu_name: "GPU".to_string(),
                processor_name: "CPU".to_string(),
            }),
            launcher_handshake: Some(LauncherHandshake {
                environment: "production".to_string(),
                session_id: "session".to_string(),
                updater_stream: "stable".to_string(),
                electron_binaries_type: ELECTRON_BINARIES_TYPE_ELECTRON,
                elevated: false,
                silent_start: true,
                uptime_since_start: 1234,
                started_at: Some(Timestamp::new(1_700_000_000, 0)),
                build_number: 123,
                git_commit_hash: "abcdef".to_string(),
                git_short_commit_hash: "abc".to_string(),
                radio_info: Some(InboundRadioInfo {
                    track: Some(InboundRadioTrack {
                        title: "song".to_string(),
                        track_id: 7,
                        asset_id: 8,
                        liked: true,
                        artist_names: vec!["artist".to_string()],
                        duration: 200,
                        progress: 30,
                        position: 1,
                        paused: false,
                        image_url: "https://image".to_string(),
                        custom_metadata: vec![CustomMetadataEntry {
                            key: "key".to_string(),
                            value: "value".to_string(),
                        }],
                        album_name: "album".to_string(),
                        royalty_free_usage_report_id: "report".to_string(),
                    }),
                    station: Some(InboundRadioStation {
                        name: "station".to_string(),
                        ..Default::default()
                    }),
                }),
                optimized_ads: true,
                analytics: true,
                owahe: false,
                settings: vec![Setting {
                    id: "launcher-setting".to_string(),
                    ..Default::default()
                }],
                safe_storage: true,
            }),
            canary_token: "canary".to_string(),
            operating_system_release: "10.0.26100".to_string(),
            overwolf_muid: "muid".to_string(),
        };
        let bytes = handshake.encode();
        assert_eq!(Handshake::decode(&bytes).unwrap(), handshake);
    }

    #[test]
    fn inbound_location_variants_round_trip() {
        let locations = [
            InboundLocation::Server(InboundServer {
                server_ip: "mc.example.net".to_string(),
                rich_status: Some(ServerRichStatus {
                    game_name: "Game".to_string(),
                    source: ServerRichStatus::SOURCE_APOLLO,
                    ..Default::default()
                }),
            }),
            InboundLocation::SinglePlayer,
            InboundLocation::MinecraftRealms,
            InboundLocation::InMenus,
            InboundLocation::InLauncher,
            InboundLocation::HostedWorld(InboundHostedWorld {
                world_host: Uuid::new(1, 2),
            }),
            InboundLocation::ReplayWorld,
            InboundLocation::InGame(InboundInGame {
                minecraft_version: MinecraftVersion::new(47),
                is_launch: true,
                modpack: None,
                is_badlion: false,
            }),
            InboundLocation::RewindWorld(InboundRewindWorld {
                rewind_type: InboundRewindWorld::TYPE_PREVIEW,
            }),
        ];
        for location in locations {
            assert_eq!(InboundLocation::decode(&location.encode()).unwrap(), location);
        }
    }

    #[test]
    fn gpu_memory_oneof_uses_field_nine_or_ten() {
        let nvidia = GameHandshake {
            gpu_memory: Some(GpuMemory::Nvidia(NvidiaGpuMemory {
                dedicated_vram_kb: 1,
                total_available_memory_kb: 2,
            })),
            ..Default::default()
        };
        let message = ProtoMessage::decode(&nvidia.encode()).unwrap();
        assert!(message.get(9).is_some());
        assert!(message.get(10).is_none());

        let mesa = GameHandshake {
            gpu_memory: Some(GpuMemory::Mesa(MesaGpuMemory {
                total_vram_mb: 3,
                unified_memory: true,
            })),
            ..Default::default()
        };
        let message = ProtoMessage::decode(&mesa.encode()).unwrap();
        assert!(message.get(9).is_none());
        assert!(message.get(10).is_some());
        assert_eq!(GameHandshake::decode(&mesa.encode()).unwrap(), mesa);
    }

    #[test]
    fn rpc_envelope_round_trips() {
        let request = RpcRequest {
            request_id: "7".to_string(),
            service: "heartbeat.v1.HeartbeatService".to_string(),
            method: "gameHeartbeat".to_string(),
            input: GameHeartbeatRequest.encode(),
        };
        assert_eq!(RpcRequest::decode(&request.encode()).unwrap(), request);

        let response = RpcResponse { request_id: "7".to_string(), output: vec![1, 2, 3] };
        let frame = ClientboundMessage::RpcResponse(response.clone()).encode();
        assert_eq!(
            ClientboundMessage::decode(&frame).unwrap(),
            ClientboundMessage::RpcResponse(response)
        );

        let push = AnyMessage {
            type_url: "type.googleapis.com/com.lunarclient.websocket.session.v1.SessionIdentifyPush"
                .to_string(),
            value: SessionIdentifyPush { session_id: "abc".to_string() }.encode(),
        };
        let frame = ClientboundMessage::PushNotification(push.clone()).encode();
        assert_eq!(
            ClientboundMessage::decode(&frame).unwrap(),
            ClientboundMessage::PushNotification(push)
        );
    }

    #[test]
    fn authenticator_messages_round_trip() {
        let hello = AuthServerbound::Hello(HelloMessage {
            identity: UuidAndUsername::new("uuid", "name"),
            initiator: "GAME_WEBSOCKET".to_string(),
        });
        assert_eq!(AuthServerbound::decode(&hello.encode()).unwrap(), hello);

        let fail = AuthClientbound::EncryptionFail(EncryptionFailMessage {
            reason: "user banned".to_string(),
        });
        assert_eq!(AuthClientbound::decode(&fail.encode()).unwrap(), fail);

        let success = AuthClientbound::AuthSuccess(AuthSuccessMessage {
            jwt: "a.b.c".to_string(),
            encrypted_jwt: vec![9; 40],
        });
        assert_eq!(AuthClientbound::decode(&success.encode()).unwrap(), success);
    }

    #[test]
    fn rich_close_matches_the_schema() {
        assert_eq!(RichClosePush::DELAY_IMMEDIATE, 1);
        assert_eq!(RichClosePush::DELAY_NORMAL, 2);

        let push = RichClosePush {
            reconnect_delay: RichClosePush::DELAY_IMMEDIATE,
            reason: "bye".to_string(),
            reconnect_authenticator_jwt: "a.b.c".to_string(),
        };
        let golden = [
            0x08, 0x01, // 1: reconnect_delay = IMMEDIATE
            0x12, 0x03, b'b', b'y', b'e', // 2: reason
            0x1a, 0x05, b'a', b'.', b'b', b'.', b'c', // 3: reconnect_authenticator_jwt
        ];
        assert_eq!(push.encode(), golden.to_vec());
        assert_eq!(RichClosePush::decode(&golden).unwrap(), push);
    }

    #[test]
    fn rich_close_does_not_read_a_field_two_payload_as_the_jwt() {
        // The old shape put the JWT at field 2; field 2 is now `reason`.
        let old = [0x08, 0x02, 0x12, 0x01, b'x'];
        let decoded = RichClosePush::decode(&old).unwrap();
        assert_eq!(decoded.reconnect_delay, RichClosePush::DELAY_NORMAL);
        assert_eq!(decoded.reason, "x");
        assert_eq!(decoded.reconnect_authenticator_jwt, "");
    }

    #[test]
    fn request_ids_are_encoded_as_bytes() {
        let request = RpcRequest {
            request_id: "7".to_string(),
            service: "s".to_string(),
            method: "m".to_string(),
            input: vec![1, 2],
        };
        let golden = [
            0x0a, 0x01, b'7', // 1: request_id bytes
            0x12, 0x01, b's', // 2: service
            0x1a, 0x01, b'm', // 3: method
            0x22, 0x02, 0x01, 0x02, // 4: input
        ];
        assert_eq!(request.encode(), golden.to_vec());
        assert_eq!(RpcRequest::decode(&golden).unwrap(), request);
        assert_eq!(request.request_id_bytes(), b"7");

        let response = RpcResponse { request_id: "2".to_string(), output: vec![9, 8] };
        let golden = [0x0a, 0x01, b'2', 0x12, 0x02, 9, 8];
        assert_eq!(response.encode(), golden.to_vec());
        assert_eq!(RpcResponse::decode(&golden).unwrap(), response);

        // Non-UTF-8 bytes are legal protobuf but not a usable text id.
        assert_eq!(
            RpcRequest::decode(&[0x0a, 0x01, 0xff]),
            Err(ProtoError::InvalidUtf8 { field: 1 })
        );
    }

    #[test]
    fn timestamp_and_uuid_golden_bytes() {
        let timestamp = Timestamp::new(1, 2);
        assert_eq!(timestamp.encode(), vec![0x08, 0x01, 0x10, 0x02]);
        assert_eq!(Timestamp::decode(&[0x08, 0x01, 0x10, 0x02]).unwrap(), timestamp);

        let uuid = Uuid::new(0x0102_0304_0506_0708, 0x1112_1314_1516_1718);
        let bytes = uuid.encode();
        assert_eq!(&bytes[..1], &[0x09]); // 1: fixed64
        assert_eq!(&bytes[1..9], &0x0102_0304_0506_0708u64.to_le_bytes());
        assert_eq!(&bytes[9..10], &[0x11]); // 2: fixed64
        assert_eq!(Uuid::decode(&bytes).unwrap(), uuid);
    }

    #[test]
    fn negative_int32_is_sign_extended() {
        let mut w = ProtoWriter::new();
        w.int32(1, -1);
        let bytes = w.finish();
        assert_eq!(bytes.len(), 11); // one tag byte + a ten-byte varint
        assert_eq!(ProtoMessage::decode(&bytes).unwrap().int32(1), Some(-1));
    }

    #[test]
    fn unknown_fields_are_skipped_and_preserved() {
        let mut w = ProtoWriter::new();
        w.string(1, "known").varint(99, 7).bytes(100, b"opaque");
        let bytes = w.finish();
        let message = ProtoMessage::decode(&bytes).unwrap();
        assert_eq!(message.string(1).unwrap(), Some("known"));
        assert_eq!(message.varint(99), Some(7));
        assert_eq!(message.encode(), bytes);

        // A typed decoder ignores fields it does not know.
        let mut w = ProtoWriter::new();
        w.bytes(1, b"7").varint(99, 7);
        assert_eq!(RpcRequest::decode(&w.finish()).unwrap().request_id, "7");
    }

    #[test]
    fn game_heartbeat_does_not_guess_the_mods_field() {
        // The harvested proto kept ModsEntry but lost the map field itself, so
        // the field number is unconfirmed and the request stays opaque.
        let entry = ModsEntry { key: "fps".to_string(), value: true };
        let encoded = entry.encode();
        assert_eq!(ModsEntry::decode(&encoded).unwrap(), entry);

        let mut w = ProtoWriter::new();
        w.message(GameHeartbeatRequest::MODS_FIELD_CANDIDATE, &encoded);
        assert_eq!(
            GameHeartbeatRequest::decode(&w.finish()),
            Ok(GameHeartbeatRequest)
        );
    }

    #[test]
    fn any_type_name_is_the_last_segment() {
        let any = AnyMessage {
            type_url: "type.googleapis.com/pkg.Message".to_string(),
            value: vec![],
        };
        assert_eq!(any.type_name(), "pkg.Message");
        let bare = AnyMessage { type_url: "Message".to_string(), value: vec![] };
        assert_eq!(bare.type_name(), "Message");
    }
}
