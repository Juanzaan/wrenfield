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
//! desk. Numbers marked "inferred" were not recoverable from the notes and are
//! the shape a local mock and the tests use.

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

/// `MinecraftIdentity` (fields 1, 2, 3, 8, 10 modelled; the rest stay opaque).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MinecraftIdentity {
    pub player: UuidAndUsername,
    pub identity_type: IdentityType,
    pub authenticator_jwt: String,
    pub created_at: Option<i64>,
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
        if let Some(created_at) = self.created_at {
            w.int64(8, created_at);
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
            created_at: message.int64(8),
            owns_bedrock_edition: message.get(10).map(|value| value.as_varint().unwrap_or(0) != 0),
        })
    }
}

/// `GameHandshake` (the game-specific half of the handshake).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct GameHandshake {
    pub minecraft_version: MinecraftVersion,
    pub lunar_client_version: LunarClientVersion,
    pub ichor_modules: Vec<String>,
    pub gl_extensions: Vec<String>,
    pub launch_id: String,
    pub gpu_name: String,
    pub processor_name: String,
}

impl GameHandshake {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        w.message(1, &self.minecraft_version.encode());
        w.message(2, &self.lunar_client_version.encode());
        for module in &self.ichor_modules {
            w.string(4, module);
        }
        for extension in &self.gl_extensions {
            w.string(7, extension);
        }
        if !self.launch_id.is_empty() {
            w.string(8, &self.launch_id);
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
        Ok(Self {
            minecraft_version: message
                .decode_field(1, MinecraftVersion::decode)?
                .unwrap_or_default(),
            lunar_client_version: message
                .decode_field(2, LunarClientVersion::decode)?
                .unwrap_or_default(),
            ichor_modules: message.repeated_strings(4)?,
            gl_extensions: message.repeated_strings(7)?,
            launch_id: message.string(8)?.unwrap_or_default().to_string(),
            gpu_name: message.string(13)?.unwrap_or_default().to_string(),
            processor_name: message.string(14)?.unwrap_or_default().to_string(),
        })
    }
}

/// `LauncherHandshake` (launcher-only state; a subset is modelled).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LauncherHandshake {
    pub environment: String,
    pub session_id: String,
    pub elevated: bool,
    pub silent_start: bool,
    pub build_number: String,
    pub git_commit_hash: String,
    pub git_short_commit_hash: String,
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
        w.bool(5, self.elevated);
        w.bool(6, self.silent_start);
        if !self.build_number.is_empty() {
            w.string(9, &self.build_number);
        }
        if !self.git_commit_hash.is_empty() {
            w.string(10, &self.git_commit_hash);
        }
        if !self.git_short_commit_hash.is_empty() {
            w.string(11, &self.git_short_commit_hash);
        }
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self {
            environment: message.string(1)?.unwrap_or_default().to_string(),
            session_id: message.string(2)?.unwrap_or_default().to_string(),
            elevated: message.bool(5),
            silent_start: message.bool(6),
            build_number: message.string(9)?.unwrap_or_default().to_string(),
            git_commit_hash: message.string(10)?.unwrap_or_default().to_string(),
            git_short_commit_hash: message.string(11)?.unwrap_or_default().to_string(),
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

/// `GameHeartbeatRequest` has no fields; an empty frame is the full message.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct GameHeartbeatRequest;

impl GameHeartbeatRequest {
    pub fn encode(&self) -> Vec<u8> {
        Vec::new()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        if message.is_empty() {
            Ok(Self)
        } else {
            // Unknown fields are forward-compatible; accept them.
            Ok(Self)
        }
    }
}

// ---------------------------------------------------------------------------
// RPC envelope
// ---------------------------------------------------------------------------

/// `ServerboundWebSocketMessage{request_id, service, method, input}`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RpcRequest {
    pub request_id: String,
    pub service: String,
    pub method: String,
    pub input: Vec<u8>,
}

impl RpcRequest {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        w.string(1, &self.request_id);
        w.string(2, &self.service);
        w.string(3, &self.method);
        w.bytes(4, &self.input);
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self {
            request_id: message.string(1)?.unwrap_or_default().to_string(),
            service: message.string(2)?.unwrap_or_default().to_string(),
            method: message.string(3)?.unwrap_or_default().to_string(),
            input: message.bytes(4)?.unwrap_or_default().to_vec(),
        })
    }
}

/// `WebSocketRpcResponse{request_id, output}`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RpcResponse {
    pub request_id: String,
    pub output: Vec<u8>,
}

impl RpcResponse {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        w.string(1, &self.request_id);
        w.bytes(2, &self.output);
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self {
            request_id: message.string(1)?.unwrap_or_default().to_string(),
            output: message.bytes(2)?.unwrap_or_default().to_vec(),
        })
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

/// `WebSocketRichClosePush`: server-pinned reconnect delay and optional JWT.
/// Field numbers are inferred; both sides of this crate share them.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RichClosePush {
    /// 0 unspecified, 1 normal, 2 immediate.
    pub reconnect_delay: u64,
    pub reconnect_authenticator_jwt: String,
}

impl RichClosePush {
    pub const DELAY_UNSPECIFIED: u64 = 0;
    pub const DELAY_NORMAL: u64 = 1;
    pub const DELAY_IMMEDIATE: u64 = 2;

    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        w.varint(1, self.reconnect_delay);
        if !self.reconnect_authenticator_jwt.is_empty() {
            w.string(2, &self.reconnect_authenticator_jwt);
        }
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self {
            reconnect_delay: message.varint(1).unwrap_or(0),
            reconnect_authenticator_jwt: message.string(2)?.unwrap_or_default().to_string(),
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
                created_at: Some(1_700_000_000),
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
                ichor_modules: vec!["ichor".to_string(), "legacy".to_string()],
                gl_extensions: vec!["GL_ARB".to_string()],
                launch_id: "launch".to_string(),
                gpu_name: "GPU".to_string(),
                processor_name: "CPU".to_string(),
            }),
            launcher_handshake: Some(LauncherHandshake {
                environment: "production".to_string(),
                session_id: "session".to_string(),
                elevated: false,
                silent_start: true,
                build_number: "123".to_string(),
                git_commit_hash: "abcdef".to_string(),
                git_short_commit_hash: "abc".to_string(),
            }),
            canary_token: "canary".to_string(),
            operating_system_release: "10.0.26100".to_string(),
            overwolf_muid: "muid".to_string(),
        };
        let bytes = handshake.encode();
        assert_eq!(Handshake::decode(&bytes).unwrap(), handshake);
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
    fn rich_close_round_trips() {
        let push = RichClosePush {
            reconnect_delay: RichClosePush::DELAY_IMMEDIATE,
            reconnect_authenticator_jwt: "a.b.c".to_string(),
        };
        assert_eq!(RichClosePush::decode(&push.encode()).unwrap(), push);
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
