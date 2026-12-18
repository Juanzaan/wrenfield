use std::fs;
use std::io::Cursor;
use std::path::Path;

use image_webp::WebPDecoder;

use crate::{DecodeError, RgbaImage};

/// Cap on ICC/EXIF/XMP metadata chunks passed to `image-webp`'s `set_memory_limit`.
/// Pixel buffers are not capped: local cosmetic assets can be arbitrarily large; only
/// address-space overflow is rejected.
pub const METADATA_MEMORY_LIMIT: usize = 16 * 1024 * 1024;

/// Decode a WebP file to RGBA8. No encoded-size or pixel cap: local cosmetic textures
/// grow without a fixed ceiling; only overflow-safe allocation guards apply.
///
/// Always returns RGBA8: opaque images (`has_alpha() == false`, decoded as RGB8
/// by `image-webp`) are expanded with `alpha = 255`.
pub fn decode_webp(path: &Path) -> Result<RgbaImage, DecodeError> {
    let io_err = |source| DecodeError::Io { path: path.to_path_buf(), source };
    let bytes = fs::read(path).map_err(io_err)?;
    decode_webp_bytes(&bytes)
}

/// Decode WebP bytes to RGBA8. No pixel cap; sizes are checked for arithmetic overflow only.
pub fn decode_webp_bytes(bytes: &[u8]) -> Result<RgbaImage, DecodeError> {
    let mut decoder = WebPDecoder::new(Cursor::new(bytes))
        .map_err(|e| DecodeError::Decode(e.to_string()))?;
    if decoder.is_animated() {
        return Err(DecodeError::AnimatedUnsupported);
    }
    let (width, height) = decoder.dimensions();
    if width == 0 || height == 0 {
        return Err(DecodeError::Decode(format!(
            "degenerate dimensions {width}x{height}"
        )));
    }
    let pixels = u64::from(width) * u64::from(height);
    decoder.set_memory_limit(METADATA_MEMORY_LIMIT);

    let expected = usize::try_from(pixels)
        .ok()
        .and_then(|p| p.checked_mul(4))
        .ok_or_else(|| DecodeError::Decode(format!(
            "image {width}x{height} ({pixels} pixels) overflows address space"
        )))?;
    let buffer_size = decoder.output_buffer_size().ok_or_else(|| {
        DecodeError::Decode(format!("decoder reported no buffer size for {width}x{height}"))
    })?;

    let has_alpha = decoder.has_alpha();
    // output_buffer_size() is width*height*(4 if alpha else 3). For !has_alpha
    // image-webp itself allocates a 4-bpp scratch buffer and squeezes to RGB8.
    let rgb_len = expected / 4 * 3;
    let want = if has_alpha { expected } else { rgb_len };
    if buffer_size != want {
        return Err(DecodeError::Decode(format!(
            "unexpected decoder buffer size {buffer_size} for {width}x{height} alpha={has_alpha}"
        )));
    }

    let mut buf = Vec::new();
    buf.try_reserve_exact(buffer_size).map_err(|_| {
        DecodeError::Decode(format!(
            "cannot allocate {buffer_size} bytes for {width}x{height}"
        ))
    })?;
    buf.resize(buffer_size, 0);
    decoder
        .read_image(&mut buf)
        .map_err(|e| DecodeError::Decode(e.to_string()))?;

    let rgba = if has_alpha {
        buf
    } else {
        let mut rgba = Vec::new();
        rgba.try_reserve_exact(expected).map_err(|_| {
            DecodeError::Decode(format!(
                "cannot allocate {expected} bytes to expand {width}x{height} to RGBA"
            ))
        })?;
        for px in buf.chunks_exact(3) {
            rgba.extend_from_slice(px);
            rgba.push(255);
        }
        rgba
    };
    Ok(RgbaImage {
        width,
        height,
        pixels: rgba,
    })
}
