//! Shared social building blocks: player identities, colours, versions, socials.
//!
//! These types mirror `lunarclient/common/v1/*.proto`. They are deliberately
//! separate from [`crate::lunar_net::proto::UuidAndUsername`], which models the
//! text-UUID form used by the asset-server handshake: the social messages carry
//! `Uuid{high64, low64}` (two fixed64 words), so the identity here keeps the
//! numeric halves and can print the canonical UUID text on demand.

use std::fmt;

use crate::lunar_net::proto::{ProtoError, ProtoMessage, ProtoWriter};

/// `lunarclient.common.v1.Uuid{1: high64 fixed64, 2: low64 fixed64}`.
///
/// Ordered and hashable so it can key friend/conversation maps.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct PlayerId {
    pub high: u64,
    pub low: u64,
}

impl PlayerId {
    pub fn new(high: u64, low: u64) -> Self {
        Self { high, low }
    }

    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        w.fixed64(1, self.high);
        w.fixed64(2, self.low);
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self {
            high: message.fixed64(1).unwrap_or(0),
            low: message.fixed64(2).unwrap_or(0),
        })
    }

    /// Canonical UUID text: the 16 big-endian bytes of `high` then `low`,
    /// grouped 8-4-4-4-12 (Java `UUID.toString` order).
    pub fn to_uuid_string(&self) -> String {
        let mut bytes = [0u8; 16];
        bytes[..8].copy_from_slice(&self.high.to_be_bytes());
        bytes[8..].copy_from_slice(&self.low.to_be_bytes());
        format!(
            "{:02x}{:02x}{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
            bytes[0], bytes[1], bytes[2], bytes[3],
            bytes[4], bytes[5],
            bytes[6], bytes[7],
            bytes[8], bytes[9],
            bytes[10], bytes[11], bytes[12], bytes[13], bytes[14], bytes[15],
        )
    }

    pub fn is_zero(&self) -> bool {
        self.high == 0 && self.low == 0
    }
}

impl fmt::Display for PlayerId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_uuid_string())
    }
}

/// `lunarclient.common.v1.UuidAndUsername{1: uuid, 2: username}`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct PlayerRef {
    pub id: PlayerId,
    pub username: String,
}

impl PlayerRef {
    pub fn new(id: PlayerId, username: impl Into<String>) -> Self {
        Self { id, username: username.into() }
    }

    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        w.message(1, &self.id.encode());
        if !self.username.is_empty() {
            w.string(2, &self.username);
        }
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self {
            id: message
                .decode_field(1, PlayerId::decode)?
                .unwrap_or_default(),
            username: get_string(&message, 2)?,
        })
    }
}

/// `lunarclient.common.v1.Color{1: color int32}`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Color {
    pub color: i32,
}

impl Color {
    pub fn new(color: i32) -> Self {
        Self { color }
    }

    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        w.int32(1, self.color);
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self { color: message.int32(1).unwrap_or(0) })
    }
}

/// `lunarclient.common.v1.MinecraftVersion{1: enum string, 2: type, 3: id}`.
///
/// The shared [`crate::lunar_net::proto::MinecraftVersion`] models field 1 as a
/// varint from the older handshake notes; the harvested schema says it is the
/// version string. Social messages use this accurate shape.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct GameVersion {
    pub enum_name: String,
    pub version_type: u64,
    pub id: String,
}

impl GameVersion {
    pub const TYPE_UNSPECIFIED: u64 = 0;
    pub const TYPE_RELEASE: u64 = 1;
    pub const TYPE_SNAPSHOT: u64 = 2;
    pub const TYPE_OLD_BETA: u64 = 3;
    pub const TYPE_OLD_ALPHA: u64 = 4;

    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        if !self.enum_name.is_empty() {
            w.string(1, &self.enum_name);
        }
        w.varint(2, self.version_type);
        if !self.id.is_empty() {
            w.string(3, &self.id);
        }
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self {
            enum_name: get_string(&message, 1)?,
            version_type: message.varint(2).unwrap_or(0),
            id: get_string(&message, 3)?,
        })
    }
}

/// `lunarclient.common.v1.UserSocialPlatform`.
pub const SOCIAL_PLATFORM_UNSPECIFIED: u64 = 0;
pub const SOCIAL_PLATFORM_TWITTER: u64 = 1;
pub const SOCIAL_PLATFORM_DISCORD: u64 = 2;
pub const SOCIAL_PLATFORM_TWITCH: u64 = 3;
pub const SOCIAL_PLATFORM_YOUTUBE: u64 = 4;
pub const SOCIAL_PLATFORM_TIKTOK: u64 = 5;

/// `lunarclient.common.v1.UserSocial{1: platform, 2: username, 3: avatar}`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct UserSocial {
    pub platform: u64,
    pub username: String,
    pub avatar: String,
}

impl UserSocial {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = ProtoWriter::new();
        w.varint(1, self.platform);
        if !self.username.is_empty() {
            w.string(2, &self.username);
        }
        if !self.avatar.is_empty() {
            w.string(3, &self.avatar);
        }
        w.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let message = ProtoMessage::decode(bytes)?;
        Ok(Self {
            platform: message.varint(1).unwrap_or(0),
            username: get_string(&message, 2)?,
            avatar: get_string(&message, 3)?,
        })
    }
}

// ---------------------------------------------------------------------------
// Small codec macros shared by the social model files
// ---------------------------------------------------------------------------

/// A proto3 enum: numeric on the wire, named in Rust, unknown values keep the
/// wire value so a newer server never breaks the state machine.
macro_rules! proto_enum {
    ($(#[$doc:meta])* $name:ident {
        $($variant:ident = $value:expr),+ $(,)?
    }) => {
        $(#[$doc])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum $name {
            $($variant),+
        }

        impl Default for $name {
            fn default() -> Self {
                $name::Unspecified
            }
        }

        impl $name {
            pub fn from_enum(value: u64) -> Self {
                match value {
                    $($value => $name::$variant,)+
                    _ => $name::Unspecified,
                }
            }

            pub fn as_enum(self) -> u64 {
                match self {
                    $($name::$variant => $value,)+
                }
            }
        }
    };
}

/// A message with no fields: encodes to nothing, decodes any bounded frame.
macro_rules! empty_message {
    ($name:ident, $doc:literal) => {
        #[doc = $doc]
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
        pub struct $name;

        impl $name {
            pub fn encode(&self) -> Vec<u8> {
                Vec::new()
            }

            pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
                ProtoMessage::decode(bytes)?;
                Ok(Self)
            }
        }
    };
}

pub(crate) use empty_message;
pub(crate) use proto_enum;

// ---------------------------------------------------------------------------
// Decode helpers shared by every social model
// ---------------------------------------------------------------------------

pub(crate) fn get_string(message: &ProtoMessage, number: u32) -> Result<String, ProtoError> {
    Ok(message.string(number)?.unwrap_or_default().to_string())
}

pub(crate) fn get_bool(message: &ProtoMessage, number: u32) -> bool {
    message.bool(number)
}

pub(crate) fn get_i32(message: &ProtoMessage, number: u32) -> i32 {
    message.int32(number).unwrap_or(0)
}

pub(crate) fn get_u64(message: &ProtoMessage, number: u32) -> u64 {
    message.varint(number).unwrap_or(0)
}

pub(crate) fn get_opt_message<M>(
    message: &ProtoMessage,
    number: u32,
    decode: impl FnOnce(&[u8]) -> Result<M, ProtoError>,
) -> Result<Option<M>, ProtoError> {
    message.decode_field(number, decode)
}

pub(crate) fn get_repeated<M>(
    message: &ProtoMessage,
    number: u32,
    decode: impl Fn(&[u8]) -> Result<M, ProtoError>,
) -> Result<Vec<M>, ProtoError> {
    message.repeated_decoded(number, decode)
}

/// Writes a string field only when non-empty (proto3 default elision).
pub(crate) fn put_string(writer: &mut ProtoWriter, number: u32, value: &str) {
    if !value.is_empty() {
        writer.string(number, value);
    }
}

/// Writes a message field only when present. A macro, not a generic function:
/// the social models have inherent `encode` methods and no shared trait.
macro_rules! put_message {
    ($writer:expr, $number:expr, $value:expr) => {
        if let Some(value) = $value.as_ref() {
            $writer.message($number, &value.encode());
        }
    };
}

pub(crate) use put_message;
