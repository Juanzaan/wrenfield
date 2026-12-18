use std::fs;
use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::{decode_webp, DecodeError, RgbaImage};

/// Frametime used when a static texture has no `.mcmeta`, or when an mcmeta
/// omits `frametime` / sets it to `0` (Minecraft's default is 1 tick).
pub const DEFAULT_FRAMETIME: u32 = 1;

/// Ceiling on frames produced from one mcmeta strip; guards against a tiny
/// frame size slicing a large sheet into thousands of allocations.
pub const MAX_FRAMES: u32 = 1024;

/// Ceiling on `.mcmeta` file size (1 MiB); real files are well under 1 KiB.
pub const MAX_MCMETA_BYTES: u64 = 1024 * 1024;

/// Parsed `animation` block from a Minecraft `.mcmeta` file.
///
/// Lunar's 120 local mcmekas only ever use `frametime`, `width`, `height`.
/// Unknown keys (`interpolate`, `frames`, ...) are ignored; `frames` remapping
/// is not implemented.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AnimationMeta {
    pub frametime: u32,
    pub width: Option<u32>,
    pub height: Option<u32>,
}

/// Decoded texture: one frame for a static image, N frames for an mcmeta strip.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Texture {
    /// Row-major frames, each `frame_width × frame_height` RGBA8.
    pub frames: Vec<RgbaImage>,
    /// Ticks per frame (1 tick = 50 ms); [`DEFAULT_FRAMETIME`] for static images.
    pub frametime: u32,
}

impl Texture {
    /// Frame at `index`, or `None` if out of range.
    pub fn frame(&self, index: usize) -> Option<&RgbaImage> {
        self.frames.get(index)
    }

    /// True when the texture has more than one frame.
    pub fn is_animated(&self) -> bool {
        self.frames.len() > 1
    }

    /// Dimensions shared by every frame, or `None` for an empty texture.
    pub fn frame_dimensions(&self) -> Option<(u32, u32)> {
        self.frames.first().map(RgbaImage::dimensions)
    }
}

#[derive(Debug, Deserialize)]
struct McmetaAnimation {
    #[serde(default)]
    frametime: Option<u32>,
    #[serde(default)]
    width: Option<u32>,
    #[serde(default)]
    height: Option<u32>,
}

/// Parse the text of a `.mcmeta` file into an [`AnimationMeta`].
///
/// Tolerant of a UTF-8 BOM, leading/trailing whitespace, unknown keys, and a
/// missing or zero `frametime` (normalized to [`DEFAULT_FRAMETIME`]). Rejects
/// non-JSON, a missing/non-object `animation`, and zero `width`/`height`.
pub fn parse_mcmeta(json: &str) -> Result<AnimationMeta, DecodeError> {
    parse_mcmeta_at(Path::new("<mcmeta>"), json)
}

fn parse_mcmeta_at(path: &Path, json: &str) -> Result<AnimationMeta, DecodeError> {
    let invalid = |reason: String| DecodeError::InvalidMeta {
        path: path.to_path_buf(),
        reason,
    };
    let trimmed = json.trim_start_matches('\u{feff}');
    // Parse as Value first: serde's derived struct visitor would otherwise
    // accept a sequence (`"animation": []`) as an all-default struct.
    let root: serde_json::Value =
        serde_json::from_str(trimmed).map_err(|e| invalid(e.to_string()))?;
    let Some(anim_value) = root.get("animation") else {
        return Err(invalid("missing top-level \"animation\" object".to_owned()));
    };
    if !anim_value.is_object() {
        return Err(invalid("\"animation\" must be a JSON object".to_owned()));
    }
    let anim: McmetaAnimation =
        serde_json::from_value(anim_value.clone()).map_err(|e| invalid(e.to_string()))?;
    if anim.width == Some(0) {
        return Err(invalid("animation.width must be > 0".to_owned()));
    }
    if anim.height == Some(0) {
        return Err(invalid("animation.height must be > 0".to_owned()));
    }
    let frametime = match anim.frametime {
        None | Some(0) => DEFAULT_FRAMETIME,
        Some(ft) => ft,
    };
    Ok(AnimationMeta {
        frametime,
        width: anim.width,
        height: anim.height,
    })
}

/// Locate the `.mcmeta` sibling for a texture path, if one exists on disk.
///
/// Primary naming (all 120 local Lunar files): `<file>.mcmeta`, e.g.
/// `cloaks/67.webp` → `cloaks/67.webp.mcmeta`. Fallback for vanilla-style
/// packs: `<stem>.mcmeta`, e.g. `foo.webp` → `foo.mcmeta`.
pub fn mcmeta_path_for(path: &Path) -> Option<PathBuf> {
    let mut appended = path.as_os_str().to_os_string();
    appended.push(".mcmeta");
    let appended = PathBuf::from(appended);
    if appended.is_file() {
        return Some(appended);
    }
    let replaced = path.with_extension("mcmeta");
    (replaced != appended && replaced.is_file()).then_some(replaced)
}

/// Slice a decoded image into `frame_width × frame_height` frames, row-major
/// (left to right, then top to bottom). A vertical strip is the `cols == 1` case.
///
/// Requires exact divisibility on both axes and at most [`MAX_FRAMES`] frames.
pub fn slice_frames(
    image: &RgbaImage,
    frame_width: u32,
    frame_height: u32,
) -> Result<Vec<RgbaImage>, DecodeError> {
    let invalid = |reason: String| DecodeError::InvalidStrip {
        width: image.width,
        height: image.height,
        frame_width,
        frame_height,
        reason,
    };
    if frame_width == 0 || frame_height == 0 {
        return Err(invalid("frame dimensions must be > 0".to_owned()));
    }
    if frame_width > image.width || frame_height > image.height {
        return Err(invalid(format!(
            "frame is larger than image {}x{}",
            image.width, image.height
        )));
    }
    if image.width % frame_width != 0 {
        return Err(invalid(format!(
            "image width {} is not divisible by frame width {frame_width}",
            image.width
        )));
    }
    if image.height % frame_height != 0 {
        return Err(invalid(format!(
            "image height {} is not divisible by frame height {frame_height}",
            image.height
        )));
    }
    let cols = u64::from(image.width / frame_width);
    let rows = u64::from(image.height / frame_height);
    let total = cols.checked_mul(rows).ok_or_else(|| invalid("frame count overflow".to_owned()))?;
    if total > u64::from(MAX_FRAMES) {
        return Err(DecodeError::TooManyFrames {
            frames: total,
            limit: MAX_FRAMES,
        });
    }
    let expected = (u64::from(image.width) * u64::from(image.height))
        .checked_mul(4)
        .unwrap_or(u64::MAX);
    if image.pixels.len() as u64 != expected {
        return Err(invalid(format!(
            "pixel buffer is {} bytes, expected {expected}",
            image.pixels.len()
        )));
    }

    let fw = frame_width as usize;
    let fh = frame_height as usize;
    let frame_stride = fw.checked_mul(4).ok_or_else(|| invalid("row stride overflow".to_owned()))?;
    let frame_bytes = frame_stride
        .checked_mul(fh)
        .ok_or_else(|| invalid("frame size overflow".to_owned()))?;
    let src_stride = image.width as usize * 4;

    let mut frames = Vec::with_capacity(total as usize);
    for gy in 0..(rows as u32) {
        for gx in 0..(cols as u32) {
            let mut pixels = Vec::with_capacity(frame_bytes);
            for row in 0..frame_height {
                let src_y = gy * frame_height + row;
                let src_off = src_y as usize * src_stride + gx as usize * frame_stride;
                let src_end = src_off + frame_stride;
                pixels.extend_from_slice(&image.pixels[src_off..src_end]);
            }
            frames.push(RgbaImage {
                width: frame_width,
                height: frame_height,
                pixels,
            });
        }
    }
    Ok(frames)
}

fn read_mcmeta(path: &Path) -> Result<AnimationMeta, DecodeError> {
    let invalid = |reason: String| DecodeError::InvalidMeta {
        path: path.to_path_buf(),
        reason,
    };
    let meta = fs::metadata(path).map_err(|source| DecodeError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    let len = meta.len();
    if len > MAX_MCMETA_BYTES {
        return Err(invalid(format!(
            "mcmeta is {len} bytes, over the {MAX_MCMETA_BYTES}-byte cap"
        )));
    }
    let bytes = fs::read(path).map_err(|source| DecodeError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    if bytes.len() as u64 > MAX_MCMETA_BYTES {
        return Err(invalid(format!(
            "mcmeta is {} bytes, over the {MAX_MCMETA_BYTES}-byte cap",
            bytes.len()
        )));
    }
    let text = String::from_utf8(bytes).map_err(|e| invalid(format!("not UTF-8: {e}")))?;
    parse_mcmeta_at(path, &text)
}

/// Decode a texture and slice it according to its sibling `.mcmeta`, if present.
///
/// - No `.mcmeta` → `Texture { frames: [image], frametime: DEFAULT_FRAMETIME }`.
/// - With `.mcmeta` → frame width = `width` (default image width), frame height
///   = `height` (default frame width), image must divide evenly into frames,
///   row-major; frame count capped at [`MAX_FRAMES`].
pub fn load_texture(path: &Path) -> Result<Texture, DecodeError> {
    let image = decode_webp(path)?;
    let Some(meta_path) = mcmeta_path_for(path) else {
        return Ok(Texture {
            frames: vec![image],
            frametime: DEFAULT_FRAMETIME,
        });
    };
    let meta = read_mcmeta(&meta_path)?;
    let frame_width = meta.width.unwrap_or(image.width);
    let frame_height = meta.height.unwrap_or(frame_width);
    let frames = slice_frames(&image, frame_width, frame_height)?;
    Ok(Texture {
        frames,
        frametime: meta.frametime,
    })
}
