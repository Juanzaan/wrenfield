use std::fs;
use std::io::Cursor;
use std::path::Path;

use image_webp::WebPDecoder;

use crate::{DecodeError, RgbaImage};

/// Hard ceiling on decoded pixels (32M pixels = 128 MiB RGBA8). Checked from the
/// header before any pixel buffer is allocated. Largest Lunar asset observed is
/// 704×8704 = 6,127,616 pixels.
pub const MAX_DECODE_PIXELS: u64 = 32_000_000;

/// Hard ceiling on the encoded file size (32 MiB), checked from metadata before
/// reading. Largest Lunar WebP observed is ~3.96 MiB.
pub const MAX_ENCODED_BYTES: u64 = 32 * 1024 * 1024;

/// Cap on ICC/EXIF/XMP metadata chunks passed to `image-webp`'s
/// `set_memory_limit`; pixel buffers are bounded separately by
/// [`MAX_DECODE_PIXELS`].
pub const METADATA_MEMORY_LIMIT: usize = 16 * 1024 * 1024;

/// Decode a WebP file to RGBA8, enforcing [`MAX_ENCODED_BYTES`] before reading
/// and [`MAX_DECODE_PIXELS`] before allocating the pixel buffer.
///
/// Always returns RGBA8: opaque images (`has_alpha() == false`, decoded as RGB8
/// by `image-webp`) are expanded with `alpha = 255`.
pub fn decode_webp(path: &Path) -> Result<RgbaImage, DecodeError> {
    let io_err = |source| DecodeError::Io { path: path.to_path_buf(), source };
    let meta = fs::metadata(path).map_err(io_err)?;
    let len = meta.len();
    if len > MAX_ENCODED_BYTES {
        return Err(DecodeError::FileTooLarge {
            path: path.to_path_buf(),
            bytes: len,
            limit: MAX_ENCODED_BYTES,
        });
    }
    let bytes = fs::read(path).map_err(io_err)?;
    // The file can grow between metadata() and read(); re-check on what we hold.
    if bytes.len() as u64 > MAX_ENCODED_BYTES {
        return Err(DecodeError::FileTooLarge {
            path: path.to_path_buf(),
            bytes: bytes.len() as u64,
            limit: MAX_ENCODED_BYTES,
        });
    }
    decode_webp_bytes(&bytes)
}

/// Decode WebP bytes to RGBA8. Same guards as [`decode_webp`] minus the
/// encoded-file size check (callers passing bytes own that bound).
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
    if pixels > MAX_DECODE_PIXELS {
        return Err(DecodeError::TooLarge {
            width,
            height,
            pixels,
            limit: MAX_DECODE_PIXELS,
        });
    }
    decoder.set_memory_limit(METADATA_MEMORY_LIMIT);

    let expected = usize::try_from(pixels)
        .ok()
        .and_then(|p| p.checked_mul(4))
        .ok_or(DecodeError::TooLarge {
            width,
            height,
            pixels,
            limit: MAX_DECODE_PIXELS,
        })?;
    let buffer_size = decoder.output_buffer_size().ok_or(DecodeError::TooLarge {
        width,
        height,
        pixels,
        limit: MAX_DECODE_PIXELS,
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

    let mut buf = vec![0u8; buffer_size];
    decoder
        .read_image(&mut buf)
        .map_err(|e| DecodeError::Decode(e.to_string()))?;

    let rgba = if has_alpha {
        buf
    } else {
        let mut rgba = Vec::with_capacity(expected);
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
