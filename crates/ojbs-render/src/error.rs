use std::fmt;
use std::path::PathBuf;

/// Errors from WebP decoding and `.mcmeta` strip loading.
#[derive(Debug)]
pub enum DecodeError {
    /// Filesystem failure opening or reading the image or its `.mcmeta`.
    Io { path: PathBuf, source: std::io::Error },
    /// The WebP container or bitstream was rejected by `image-webp`.
    Decode(String),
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
}

impl fmt::Display for DecodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DecodeError::Io { path, source } => {
                write!(f, "io error on {}: {source}", path.display())
            }
            DecodeError::Decode(reason) => write!(f, "webp decode failed: {reason}"),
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
