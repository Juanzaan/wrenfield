//! One error type for the whole crate. Every variant names the structure that
//! failed so a truncated replay reports *which* record died, not just "invalid".

use std::fmt;
use std::io;

use ojbs_proto::varint::CursorError;

/// Everything that can go wrong while reading or writing a replay.
#[derive(Debug)]
pub enum ReplayError {
    Io(io::Error),
    /// Container-level failure: bad signature, missing directory, zip64, CRC.
    Zip(String),
    /// JSON sidecar failed to parse or serialise.
    Json(String),
    /// Structurally valid container carrying values that cannot be a replay.
    Format(String),
    /// A record ended before its declared fields did.
    Truncated {
        what: &'static str,
        needed: usize,
        remaining: usize,
    },
    /// A length prefix or count exceeded a cap. Checked before allocation.
    Bounds {
        what: &'static str,
        len: usize,
        max: usize,
    },
    /// A compressed record could not be inflated.
    Compression { algorithm: &'static str, message: String },
    /// The record uses an algorithm this build cannot decode.
    CompressionUnavailable { algorithm: &'static str, hint: String },
    /// Neither `metadata.json` nor `metaData.json` was present.
    UnsupportedFormat { entries: Vec<String> },
    /// A format was detected but its declared version is outside what we read.
    UnsupportedVersion { format: &'static str, version: i64 },
}

impl fmt::Display for ReplayError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(e) => write!(f, "io: {e}"),
            Self::Zip(m) => write!(f, "zip: {m}"),
            Self::Json(m) => write!(f, "json: {m}"),
            Self::Format(m) => write!(f, "format: {m}"),
            Self::Truncated {
                what,
                needed,
                remaining,
            } => write!(
                f,
                "truncated {what}: needed {needed} bytes, {remaining} remaining"
            ),
            Self::Bounds { what, len, max } => {
                write!(f, "{what} of {len} exceeds the {max} cap")
            }
            Self::Compression { algorithm, message } => {
                write!(f, "{algorithm}: {message}")
            }
            Self::CompressionUnavailable { algorithm, hint } => {
                write!(f, "{algorithm} not available in this build: {hint}")
            }
            Self::UnsupportedFormat { entries } => write!(
                f,
                "not a replay container: no metadata.json / metaData.json among {} entries ({})",
                entries.len(),
                entries.join(", ")
            ),
            Self::UnsupportedVersion { format, version } => {
                write!(f, "{format} version {version} is not supported")
            }
        }
    }
}

impl std::error::Error for ReplayError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(e) => Some(e),
            _ => None,
        }
    }
}

impl From<io::Error> for ReplayError {
    fn from(e: io::Error) -> Self {
        Self::Io(e)
    }
}

impl From<CursorError> for ReplayError {
    fn from(e: CursorError) -> Self {
        match e {
            CursorError::Truncated { needed, remaining } => Self::Truncated {
                what: "field",
                needed,
                remaining,
            },
            CursorError::VarInt(err) => Self::Format(format!("varint: {err}")),
            CursorError::NegativeLength(len) => Self::Format(format!("negative length {len}")),
            CursorError::StringTooLong { len, max } => Self::Bounds {
                what: "string",
                len,
                max,
            },
            CursorError::ByteArrayTooLong { len, max } => Self::Bounds {
                what: "byte array",
                len,
                max,
            },
            other => Self::Format(format!("{other}")),
        }
    }
}

impl From<serde_json::Error> for ReplayError {
    fn from(e: serde_json::Error) -> Self {
        Self::Json(e.to_string())
    }
}

/// Shorthand for the crate's result.
pub type Result<T> = std::result::Result<T, ReplayError>;
