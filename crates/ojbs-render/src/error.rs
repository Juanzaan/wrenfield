use std::fmt;
use std::path::PathBuf;

/// Errors from WebP decoding and `.mcmeta` strip loading.
#[derive(Debug)]
pub enum DecodeError {
    /// Filesystem failure opening or reading the image or its `.mcmeta`.
    Io { path: PathBuf, source: std::io::Error },
    /// The WebP container or bitstream was rejected by `image-webp`.
    Decode(String),
    /// Encoded file exceeds [`crate::MAX_ENCODED_BYTES`]; rejected before reading.
    FileTooLarge { path: PathBuf, bytes: u64, limit: u64 },
    /// Decoded dimensions exceed [`crate::MAX_DECODE_PIXELS`]; rejected before allocation.
    TooLarge { width: u32, height: u32, pixels: u64, limit: u64 },
    /// WebP `ANIM`/`ANMF` container animation. Lunar textures animate as static
    /// strips driven by `.mcmeta`; real animated WebPs are not supported.
    AnimatedUnsupported,
    /// `.mcmeta` exists but is oversized, not UTF-8/JSON, or not an `animation` object.
    InvalidMeta { path: PathBuf, reason: String },
    /// Image dimensions do not tile into frames of the requested size, or the
    /// pixel buffer is inconsistent with the header dimensions.
    InvalidStrip {
        width: u32,
        height: u32,
        frame_width: u32,
        frame_height: u32,
        reason: String,
    },
    /// The strip would yield more frames than [`crate::MAX_FRAMES`].
    TooManyFrames { frames: u64, limit: u32 },
}

impl fmt::Display for DecodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DecodeError::Io { path, source } => {
                write!(f, "io error on {}: {source}", path.display())
            }
            DecodeError::Decode(reason) => write!(f, "webp decode failed: {reason}"),
            DecodeError::FileTooLarge { path, bytes, limit } => write!(
                f,
                "{} is {bytes} bytes, over the {limit}-byte encoded-file cap",
                path.display()
            ),
            DecodeError::TooLarge { width, height, pixels, limit } => write!(
                f,
                "image {width}x{height} ({pixels} pixels) exceeds the {limit}-pixel cap"
            ),
            DecodeError::AnimatedUnsupported => {
                f.write_str("animated WebP (ANIM/ANMF) is unsupported; use mcmeta strips")
            }
            DecodeError::InvalidMeta { path, reason } => {
                write!(f, "invalid mcmeta {}: {reason}", path.display())
            }
            DecodeError::InvalidStrip { width, height, frame_width, frame_height, reason } => write!(
                f,
                "invalid strip {width}x{height} for frame {frame_width}x{frame_height}: {reason}"
            ),
            DecodeError::TooManyFrames { frames, limit } => {
                write!(f, "strip yields {frames} frames, over the {limit}-frame cap")
            }
        }
    }
}

impl std::error::Error for DecodeError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            DecodeError::Io { source, .. } => Some(source),
            _ => None,
        }
    }
}
