//! Locator, decoder and one-time cache for the local Lunar-derived UI assets
//! under `crates/ojbs-launch/assets/lunar-ui/` (see `assets/README.md`).
//!
//! Fonts are registered process-wide with `AddFontResourceExW(FR_PRIVATE)`.
//! Raster assets are decoded in pure Rust into [`RgbaImage`] (PNG through a
//! bounded zlib inflater, BMP through the plain uncompressed header formats) so
//! the renderer can blend them into its DIB without GDI loading a file per
//! frame. Every path is fail-soft: a missing or malformed asset is `None`, the
//! caller draws its vector fallback, and nothing panics.
//!
//! Nothing here reads from or writes to a live Lunar install at runtime.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use windows::core::PCWSTR;
use windows::Win32::Graphics::Gdi::{AddFontResourceExW, FR_PRIVATE};

use super::render::RgbaImage;

/// Root of the copied assets, relative to the executable or the crate.
pub const REL_ROOT: &str = "assets/lunar-ui";
/// Environment override (points at the `lunar-ui` directory itself).
pub const ROOT_ENV: &str = "OJBS_LUNAR_UI_DIR";
/// Family name of the bundled DM Sans faces.
pub const UI_FONT_FACE: &str = "DM Sans";

/// Largest raster asset accepted from disk (bytes).
pub const MAX_ASSET_BYTES: u64 = 8 * 1024 * 1024;
/// Largest decoded width or height accepted.
pub const MAX_ASSET_DIM: u32 = 4096;
/// Largest decoded pixel count accepted (width * height).
pub const MAX_ASSET_PIXELS: u64 = 16 * 1024 * 1024;
/// Largest inflated PNG scanline payload accepted.
const MAX_INFLATED_BYTES: usize = 64 * 1024 * 1024;

const FONT_FILES: [&str; 4] = [
    "DMSans-Regular.ttf",
    "DMSans-Medium.ttf",
    "DMSans-SemiBold.ttf",
    "DMSans-Bold.ttf",
];

fn wide_z(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// First existing candidate: the env override, the executable's folder, then
/// the crate source tree (dev builds and tests).
pub fn root() -> Option<PathBuf> {
    if let Ok(raw) = std::env::var(ROOT_ENV) {
        let path = PathBuf::from(raw);
        if path.is_dir() {
            return Some(path);
        }
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let path = dir.join(REL_ROOT);
            if path.is_dir() {
                return Some(path);
            }
        }
    }
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(REL_ROOT);
    path.is_dir().then_some(path)
}

/// True once at least one DM Sans face is available to this process.
///
/// Registration runs once per process; a missing asset folder simply leaves
/// the GUI on the Segoe UI fallback.
pub fn ui_font_loaded() -> bool {
    static LOADED: OnceLock<bool> = OnceLock::new();
    *LOADED.get_or_init(|| {
        let Some(root) = root() else {
            return false;
        };
        let mut any = false;
        for file in FONT_FILES {
            let path = root.join("ui").join("assets").join(file);
            if !path.is_file() {
                continue;
            }
            let wide = wide_z(&path.to_string_lossy());
            let added = unsafe { AddFontResourceExW(PCWSTR(wide.as_ptr()), FR_PRIVATE, None) };
            any |= added > 0;
        }
        any
    })
}

/// The decorative Home hero art, if it was copied next to the launcher.
pub fn hero_image() -> Option<PathBuf> {
    let path = root()?
        .join("resources")
        .join("app.asar")
        .join("dist")
        .join("assets")
        .join("home-container.bmp");
    path.is_file().then_some(path)
}

// ---------------------------------------------------------------------------
// Image loading
// ---------------------------------------------------------------------------

/// Read one raster asset from disk, bounded by [`MAX_ASSET_BYTES`], and decode
/// it by magic (`PNG` or `BMP`). Errors are descriptive strings, never panics.
pub fn load_image(path: &Path) -> Result<RgbaImage, String> {
    let meta = std::fs::metadata(path).map_err(|e| format!("{}: {e}", path.display()))?;
    if !meta.is_file() {
        return Err(format!("{}: not a file", path.display()));
    }
    if meta.len() > MAX_ASSET_BYTES {
        return Err(format!(
            "{}: {} bytes exceeds the {MAX_ASSET_BYTES} byte asset cap",
            path.display(),
            meta.len()
        ));
    }
    let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    if bytes.len() as u64 > MAX_ASSET_BYTES {
        return Err(format!("{}: grew past the asset cap while reading", path.display()));
    }
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        decode_png(&bytes)
    } else if bytes.starts_with(b"BM") {
        decode_bmp(&bytes)
    } else {
        Err(format!("{}: unsupported image format", path.display()))
    }
}

fn check_dimensions(width: u32, height: u32) -> Result<(i32, i32), String> {
    if width == 0 || height == 0 {
        return Err("image has a zero dimension".to_string());
    }
    if width > MAX_ASSET_DIM || height > MAX_ASSET_DIM {
        return Err(format!(
            "image {width}x{height} exceeds the {MAX_ASSET_DIM} px dimension cap"
        ));
    }
    let pixels = width as u64 * height as u64;
    if pixels > MAX_ASSET_PIXELS {
        return Err(format!(
            "image {width}x{height} exceeds the {MAX_ASSET_PIXELS} pixel cap"
        ));
    }
    Ok((width as i32, height as i32))
}

fn be_u32(bytes: &[u8], at: usize) -> Option<u32> {
    let b = bytes.get(at..at + 4)?;
    Some(u32::from_be_bytes([b[0], b[1], b[2], b[3]]))
}

fn le_u32(bytes: &[u8], at: usize) -> Option<u32> {
    let b = bytes.get(at..at + 4)?;
    Some(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

fn le_u16(bytes: &[u8], at: usize) -> Option<u16> {
    let b = bytes.get(at..at + 2)?;
    Some(u16::from_le_bytes([b[0], b[1]]))
}

fn le_i32(bytes: &[u8], at: usize) -> Option<i32> {
    le_u32(bytes, at).map(|v| v as i32)
}

// -- PNG --------------------------------------------------------------------

/// Decode a non-interlaced PNG into RGBA8. Supports every standard colour type
/// at bit depth 8, grey/palette at 1/2/4, and 16-bit inputs (high byte kept).
pub fn decode_png(bytes: &[u8]) -> Result<RgbaImage, String> {
    const SIG: [u8; 8] = [0x89, b'P', b'N', b'G', b'\r', b'\n', 0x1A, b'\n'];
    if bytes.len() < 8 || bytes[..8] != SIG {
        return Err("not a PNG".to_string());
    }
    let (mut width, mut height) = (0u32, 0u32);
    let (mut depth, mut color, mut interlace) = (0u8, 0u8, 0u8);
    let mut seen_ihdr = false;
    let mut palette: Vec<[u8; 3]> = Vec::new();
    let mut trns: Vec<u8> = Vec::new();
    let mut idat: Vec<u8> = Vec::new();
    let mut pos = 8usize;
    loop {
        let len = be_u32(bytes, pos).ok_or("truncated PNG chunk header")? as usize;
        let kind = bytes
            .get(pos + 4..pos + 8)
            .ok_or("truncated PNG chunk type")?;
        let data_start = pos + 8;
        let data_end = data_start
            .checked_add(len)
            .ok_or("PNG chunk length overflow")?;
        let data = bytes.get(data_start..data_end).ok_or("truncated PNG chunk")?;
        match kind {
            b"IHDR" => {
                if len != 13 {
                    return Err("PNG IHDR has the wrong length".to_string());
                }
                width = be_u32(data, 0).ok_or("short IHDR")?;
                height = be_u32(data, 4).ok_or("short IHDR")?;
                depth = data[8];
                color = data[9];
                if data[10] != 0 || data[11] != 0 {
                    return Err("unsupported PNG compression/filter method".to_string());
                }
                interlace = data[12];
                check_dimensions(width, height)?;
                seen_ihdr = true;
            }
            b"PLTE" => {
                if len == 0 || len % 3 != 0 || len > 768 {
                    return Err("malformed PNG palette".to_string());
                }
                palette = data.chunks_exact(3).map(|c| [c[0], c[1], c[2]]).collect();
            }
            b"tRNS" => {
                if data.len() > 256 {
                    return Err("oversized PNG transparency chunk".to_string());
                }
                trns = data.to_vec();
            }
            b"IDAT" => {
                if idat.len() + len > MAX_ASSET_BYTES as usize {
                    return Err("PNG image data exceeds the asset cap".to_string());
                }
                idat.extend_from_slice(data);
            }
            b"IEND" => break,
            _ => {}
        }
        pos = data_end + 4; // skip CRC
        if !seen_ihdr {
            return Err("PNG does not start with IHDR".to_string());
        }
    }
    if !seen_ihdr {
        return Err("PNG has no IHDR".to_string());
    }
    if interlace != 0 {
        return Err("interlaced PNG is not supported".to_string());
    }
    let channels: usize = match color {
        0 => 1,
        2 => 3,
        3 => 1,
        4 => 2,
        6 => 4,
        _ => return Err(format!("unsupported PNG colour type {color}")),
    };
    let depth_ok = match color {
        0 => matches!(depth, 1 | 2 | 4 | 8 | 16),
        2 | 4 | 6 => matches!(depth, 8 | 16),
        3 => matches!(depth, 1 | 2 | 4 | 8),
        _ => false,
    };
    if !depth_ok {
        return Err(format!("unsupported PNG bit depth {depth} for colour type {color}"));
    }
    let row_bytes_u64 = (width as u64 * channels as u64 * depth as u64 + 7) / 8;
    let expected_u64 = (height as u64)
        .checked_mul(row_bytes_u64 + 1)
        .ok_or("PNG scanline size overflow")?;
    if expected_u64 > MAX_INFLATED_BYTES as u64 {
        return Err("PNG scanlines exceed the decode cap".to_string());
    }
    let raw = inflate_zlib(&idat, expected_u64 as usize)?;
    if raw.len() != expected_u64 as usize {
        return Err(format!(
            "PNG inflated to {} bytes, expected {}",
            raw.len(),
            expected_u64
        ));
    }

    let row_bytes = row_bytes_u64 as usize;
    let bpp = ((channels * depth as usize + 7) / 8).max(1);
    let mut prev = vec![0u8; row_bytes];
    let mut out: Vec<u8> = Vec::with_capacity(width as usize * height as usize * 4);
    for y in 0..height as usize {
        let base = y * (row_bytes + 1);
        let filter = raw[base];
        let src = &raw[base + 1..base + 1 + row_bytes];
        let mut cur = src.to_vec();
        unfilter_row(filter, bpp, &mut cur, &prev)?;
        for x in 0..width as usize {
            let px = expand_pixel(&cur, x, channels, depth, color, &palette, &trns)?;
            out.extend_from_slice(&px);
        }
        prev = cur;
    }
    RgbaImage::new(width as i32, height as i32, out).ok_or_else(|| "PNG dimensions/buffer mismatch".to_string())
}

fn unfilter_row(filter: u8, bpp: usize, cur: &mut [u8], prev: &[u8]) -> Result<(), String> {
    match filter {
        0 => {}
        1 => {
            for i in bpp..cur.len() {
                cur[i] = cur[i].wrapping_add(cur[i - bpp]);
            }
        }
        2 => {
            for i in 0..cur.len() {
                cur[i] = cur[i].wrapping_add(prev[i]);
            }
        }
        3 => {
            for i in 0..cur.len() {
                let left = if i >= bpp { cur[i - bpp] as u16 } else { 0 };
                cur[i] = cur[i].wrapping_add(((left + prev[i] as u16) / 2) as u8);
            }
        }
        4 => {
            for i in 0..cur.len() {
                let a = if i >= bpp { cur[i - bpp] as i16 } else { 0 };
                let b = prev[i] as i16;
                let c = if i >= bpp { prev[i - bpp] as i16 } else { 0 };
                let p = a + b - c;
                let (pa, pb, pc) = ((p - a).abs(), (p - b).abs(), (p - c).abs());
                let predictor = if pa <= pb && pa <= pc {
                    a
                } else if pb <= pc {
                    b
                } else {
                    c
                };
                cur[i] = cur[i].wrapping_add(predictor as u8);
            }
        }
        other => return Err(format!("unknown PNG filter {other}")),
    }
    Ok(())
}

/// One raw sample for pixel `x`, channel `channel` (some colour types pack
/// several channels per pixel).
fn sample(row: &[u8], x: usize, channel: usize, channels: usize, depth: u8) -> Option<u16> {
    match depth {
        8 => row.get(x * channels + channel).map(|&b| b as u16),
        16 => {
            let at = (x * channels + channel) * 2;
            Some(u16::from_be_bytes([*row.get(at)?, *row.get(at + 1)?]))
        }
        1 | 2 | 4 => {
            let bit = x * depth as usize;
            let byte = *row.get(bit / 8)?;
            let shift = 8 - depth as usize - (bit % 8);
            let mask = (1u16 << depth) - 1;
            Some(((byte >> shift) as u16) & mask)
        }
        _ => None,
    }
}

fn scale_sample(value: u16, depth: u8) -> u8 {
    match depth {
        16 => (value >> 8) as u8,
        8 => value as u8,
        1 => (value as u8) * 255,
        2 => (value as u8) * 85,
        4 => (value as u8) * 17,
        _ => value as u8,
    }
}

fn expand_pixel(
    row: &[u8],
    x: usize,
    channels: usize,
    depth: u8,
    color: u8,
    palette: &[[u8; 3]],
    trns: &[u8],
) -> Result<[u8; 4], String> {
    let s = |channel: usize| -> Result<u16, String> {
        sample(row, x, channel, channels, depth).ok_or_else(|| "PNG row is short".to_string())
    };
    Ok(match color {
        0 => {
            let g = scale_sample(s(0)?, depth);
            [g, g, g, 255]
        }
        2 => [
            scale_sample(s(0)?, depth),
            scale_sample(s(1)?, depth),
            scale_sample(s(2)?, depth),
            255,
        ],
        3 => {
            let index = s(0)? as usize;
            let rgb = palette
                .get(index)
                .ok_or_else(|| format!("PNG palette index {index} out of range"))?;
            [rgb[0], rgb[1], rgb[2], trns.get(index).copied().unwrap_or(255)]
        }
        4 => {
            let g = scale_sample(s(0)?, depth);
            [g, g, g, scale_sample(s(1)?, depth)]
        }
        6 => [
            scale_sample(s(0)?, depth),
            scale_sample(s(1)?, depth),
            scale_sample(s(2)?, depth),
            scale_sample(s(3)?, depth),
        ],
        other => return Err(format!("unsupported PNG colour type {other}")),
    })
}

// -- zlib / DEFLATE ---------------------------------------------------------

const LENGTH_BASE: [u16; 29] = [
    3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115,
    131, 163, 195, 227, 258,
];
const LENGTH_EXTRA: [u8; 29] = [
    0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0,
];
const DIST_BASE: [u16; 30] = [
    1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537,
    2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577,
];
const DIST_EXTRA: [u8; 30] = [
    0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12,
    13, 13,
];
const CODE_LENGTH_ORDER: [usize; 19] = [
    16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15,
];

struct BitReader<'a> {
    data: &'a [u8],
    pos: usize,
    bit_buf: u32,
    bits: u32,
}

impl<'a> BitReader<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self {
            data,
            pos: 0,
            bit_buf: 0,
            bits: 0,
        }
    }

    fn take(&mut self, n: u32) -> Result<u32, String> {
        debug_assert!(n <= 16);
        while self.bits < n {
            let byte = *self.data.get(self.pos).ok_or("unexpected end of deflate stream")?;
            self.pos += 1;
            self.bit_buf |= (byte as u32) << self.bits;
            self.bits += 8;
        }
        let value = self.bit_buf & ((1u32 << n) - 1);
        self.bit_buf >>= n;
        self.bits -= n;
        Ok(value)
    }

    fn align(&mut self) {
        self.bit_buf = 0;
        self.bits = 0;
    }
}

struct Huffman {
    count: [u16; 16],
    symbol: Vec<u16>,
}

impl Huffman {
    fn from_lengths(lengths: &[u8]) -> Result<Self, String> {
        let mut count = [0u16; 16];
        for &len in lengths {
            if len > 15 {
                return Err("Huffman code longer than 15 bits".to_string());
            }
            count[len as usize] += 1;
        }
        count[0] = 0;
        let mut left: i32 = 1;
        for len in 1..=15 {
            left <<= 1;
            left -= count[len] as i32;
            if left < 0 {
                return Err("over-subscribed Huffman tree".to_string());
            }
        }
        let mut offs = [0u16; 16];
        for len in 1..15 {
            offs[len + 1] = offs[len] + count[len];
        }
        let total: usize = lengths.iter().filter(|&&l| l != 0).count();
        let mut symbol = vec![0u16; total];
        for (sym, &len) in lengths.iter().enumerate() {
            if len != 0 {
                symbol[offs[len as usize] as usize] = sym as u16;
                offs[len as usize] += 1;
            }
        }
        Ok(Self { count, symbol })
    }

    fn decode(&self, br: &mut BitReader<'_>) -> Result<u16, String> {
        let mut code = 0u32;
        let mut first = 0u32;
        let mut index = 0usize;
        for len in 1..=15 {
            code |= br.take(1)?;
            let count = self.count[len] as u32;
            if code < first + count {
                return self
                    .symbol
                    .get(index + (code - first) as usize)
                    .copied()
                    .ok_or_else(|| "Huffman symbol index out of range".to_string());
            }
            index += count as usize;
            first = (first + count) << 1;
            code <<= 1;
        }
        Err("invalid Huffman code".to_string())
    }
}

fn inflate_block(
    br: &mut BitReader<'_>,
    out: &mut Vec<u8>,
    cap: usize,
    lit: &Huffman,
    dist: &Huffman,
) -> Result<(), String> {
    loop {
        let sym = lit.decode(br)?;
        match sym {
            0..=255 => {
                if out.len() >= cap {
                    return Err("deflate output exceeds the expected size".to_string());
                }
                out.push(sym as u8);
            }
            256 => return Ok(()),
            257..=285 => {
                let idx = (sym - 257) as usize;
                let len = LENGTH_BASE[idx] as usize + br.take(LENGTH_EXTRA[idx] as u32)? as usize;
                let dsym = dist.decode(br)? as usize;
                if dsym >= 30 {
                    return Err("invalid deflate distance code".to_string());
                }
                let distance =
                    DIST_BASE[dsym] as usize + br.take(DIST_EXTRA[dsym] as u32)? as usize;
                if distance > out.len() {
                    return Err("deflate distance reaches before the output".to_string());
                }
                if out.len() + len > cap {
                    return Err("deflate output exceeds the expected size".to_string());
                }
                for _ in 0..len {
                    let byte = out[out.len() - distance];
                    out.push(byte);
                }
            }
            _ => return Err("invalid deflate literal/length code".to_string()),
        }
    }
}

fn fixed_trees() -> (Huffman, Huffman) {
    let mut lit_lengths = [0u8; 288];
    for (sym, len) in lit_lengths.iter_mut().enumerate() {
        *len = match sym {
            0..=143 => 8,
            144..=255 => 9,
            256..=279 => 7,
            _ => 8,
        };
    }
    let dist_lengths = [5u8; 32];
    (
        Huffman::from_lengths(&lit_lengths).expect("fixed literal tree is valid"),
        Huffman::from_lengths(&dist_lengths).expect("fixed distance tree is valid"),
    )
}

fn dynamic_trees(br: &mut BitReader<'_>) -> Result<(Huffman, Huffman), String> {
    let hlit = br.take(5)? as usize + 257;
    let hdist = br.take(5)? as usize + 1;
    let hclen = br.take(4)? as usize + 4;
    if hlit > 286 || hdist > 30 {
        return Err("invalid dynamic Huffman header".to_string());
    }
    let mut code_lengths = [0u8; 19];
    for &slot in CODE_LENGTH_ORDER.iter().take(hclen) {
        code_lengths[slot] = br.take(3)? as u8;
    }
    let code_tree = Huffman::from_lengths(&code_lengths)?;
    let mut lengths = vec![0u8; hlit + hdist];
    let mut i = 0usize;
    while i < lengths.len() {
        let sym = code_tree.decode(br)?;
        match sym {
            0..=15 => {
                lengths[i] = sym as u8;
                i += 1;
            }
            16 => {
                let prev = *lengths.get(i.wrapping_sub(1)).ok_or("repeat with no previous code")?;
                if i == 0 {
                    return Err("repeat with no previous code".to_string());
                }
                let repeat = 3 + br.take(2)? as usize;
                for _ in 0..repeat {
                    if i >= lengths.len() {
                        return Err("code-length repeat overflows".to_string());
                    }
                    lengths[i] = prev;
                    i += 1;
                }
            }
            17 | 18 => {
                let repeat = if sym == 17 {
                    3 + br.take(3)? as usize
                } else {
                    11 + br.take(7)? as usize
                };
                if i + repeat > lengths.len() {
                    return Err("zero repeat overflows the code lengths".to_string());
                }
                i += repeat;
            }
            _ => return Err("invalid code-length symbol".to_string()),
        }
    }
    let lit = Huffman::from_lengths(&lengths[..hlit])?;
    let dist = Huffman::from_lengths(&lengths[hlit..])?;
    Ok((lit, dist))
}

fn adler32(bytes: &[u8]) -> u32 {
    let (mut a, mut b) = (1u32, 0u32);
    for chunk in bytes.chunks(5552) {
        for &byte in chunk {
            a += byte as u32;
            b += a;
        }
        a %= 65521;
        b %= 65521;
    }
    (b << 16) | a
}

/// Inflate one zlib stream, refusing anything larger than `cap` bytes.
pub fn inflate_zlib(data: &[u8], cap: usize) -> Result<Vec<u8>, String> {
    if data.len() < 6 {
        return Err("zlib stream is too short".to_string());
    }
    let (cmf, flg) = (data[0], data[1]);
    if cmf & 0x0F != 8 {
        return Err("zlib stream is not DEFLATE".to_string());
    }
    if (cmf >> 4) as u16 + 8 > 15 {
        return Err("zlib window size is invalid".to_string());
    }
    if ((cmf as u16) << 8 | flg as u16) % 31 != 0 {
        return Err("zlib header check failed".to_string());
    }
    if flg & 0x20 != 0 {
        return Err("zlib preset dictionary is not supported".to_string());
    }
    let mut br = BitReader::new(&data[2..]);
    let mut out: Vec<u8> = Vec::new();
    loop {
        let last = br.take(1)?;
        match br.take(2)? {
            0 => {
                br.align();
                let len = br.take(16)? as usize;
                let nlen = br.take(16)? as usize;
                if len != (!nlen & 0xFFFF) {
                    return Err("stored block length check failed".to_string());
                }
                if out.len() + len > cap {
                    return Err("deflate output exceeds the expected size".to_string());
                }
                for _ in 0..len {
                    out.push(br.take(8)? as u8);
                }
            }
            1 => {
                let (lit, dist) = fixed_trees();
                inflate_block(&mut br, &mut out, cap, &lit, &dist)?;
            }
            2 => {
                let (lit, dist) = dynamic_trees(&mut br)?;
                inflate_block(&mut br, &mut out, cap, &lit, &dist)?;
            }
            _ => return Err("invalid deflate block type".to_string()),
        }
        if last == 1 {
            break;
        }
    }
    if data.len() >= 4 {
        let expected = be_u32(data, data.len() - 4).unwrap_or(0);
        if adler32(&out) != expected {
            return Err("zlib checksum mismatch".to_string());
        }
    }
    Ok(out)
}

// -- BMP --------------------------------------------------------------------

/// Decode an uncompressed 24/32-bpp BMP into RGBA8 (top-down result).
pub fn decode_bmp(bytes: &[u8]) -> Result<RgbaImage, String> {
    if bytes.len() < 26 || &bytes[..2] != b"BM" {
        return Err("not a BMP".to_string());
    }
    let offset = le_u32(bytes, 10).ok_or("short BMP header")? as usize;
    let header = le_u32(bytes, 14).ok_or("short BMP header")?;
    let (width, height, planes, bpp, compression) = if header == 12 {
        (
            le_u16(bytes, 18).ok_or("short BMP header")? as i32,
            le_u16(bytes, 20).ok_or("short BMP header")? as i32,
            le_u16(bytes, 22).ok_or("short BMP header")?,
            le_u16(bytes, 24).ok_or("short BMP header")?,
            0u32,
        )
    } else if header >= 40 {
        (
            le_i32(bytes, 18).ok_or("short BMP header")?,
            le_i32(bytes, 22).ok_or("short BMP header")?,
            le_u16(bytes, 26).ok_or("short BMP header")?,
            le_u16(bytes, 28).ok_or("short BMP header")?,
            le_u32(bytes, 30).ok_or("short BMP header")?,
        )
    } else {
        return Err(format!("unsupported BMP header size {header}"));
    };
    if planes != 1 {
        return Err("BMP planes must be 1".to_string());
    }
    if !matches!(bpp, 24 | 32) {
        return Err(format!("unsupported BMP bit depth {bpp}"));
    }
    if compression != 0 {
        return Err(format!("unsupported BMP compression {compression}"));
    }
    if width <= 0 || height == 0 {
        return Err("BMP has a zero dimension".to_string());
    }
    let top_down = height < 0;
    let height = height.unsigned_abs();
    let (width, height) = check_dimensions(width as u32, height)?;
    let stride = ((width as usize * bpp as usize + 31) / 32) * 4;
    let needed = offset
        .checked_add(stride.checked_mul(height as usize).ok_or("BMP size overflow")?)
        .ok_or("BMP size overflow")?;
    if needed > bytes.len() {
        return Err("BMP pixel data is truncated".to_string());
    }
    let bytes_pp = bpp as usize / 8;
    let mut pixels = Vec::with_capacity(width as usize * height as usize * 4);
    for y in 0..height {
        let src_y = if top_down { y } else { height - 1 - y };
        let row = offset + src_y as usize * stride;
        for x in 0..width as usize {
            let at = row + x * bytes_pp;
            let b = bytes[at] as u8;
            let g = bytes[at + 1] as u8;
            let red = bytes[at + 2] as u8;
            let a = if bytes_pp == 4 { bytes[at + 3] } else { 255 };
            pixels.extend_from_slice(&[red, g, b, a]);
        }
    }
    // BI_RGB 32-bpp files frequently leave the alpha byte at zero; treat an
    // all-zero alpha channel as opaque rather than invisible.
    if bytes_pp == 4 && pixels.chunks_exact(4).all(|p| p[3] == 0) {
        for p in pixels.chunks_exact_mut(4) {
            p[3] = 255;
        }
    }
    RgbaImage::new(width, height, pixels).ok_or_else(|| "BMP dimensions/buffer mismatch".to_string())
}

// ---------------------------------------------------------------------------
// Lunar UI asset set
// ---------------------------------------------------------------------------

/// Raster Lunar-derived assets used by the launcher chrome, decoded once.
///
/// Every field is optional: a missing file leaves it `None` and the caller
/// keeps its vector fallback. Paths are relative to the `lunar-ui` root.
#[derive(Default)]
pub struct LunarUi {
    /// Lunar wordmark (`logo/logo-branding-215x33.png`).
    pub logo_wordmark: Option<RgbaImage>,
    /// Square Lunar mark (`logo/logo-64x64.png`).
    pub logo_mark: Option<RgbaImage>,
    /// Nav glyphs (`icons/mainmenu/*`, `ui/profiles-20x20.png`, `icons/rewind/record.png`).
    pub nav_home: Option<RgbaImage>,
    pub nav_profiles: Option<RgbaImage>,
    pub nav_servers: Option<RgbaImage>,
    pub nav_logs: Option<RgbaImage>,
    pub nav_settings: Option<RgbaImage>,
    /// Account avatar (`icons/auth/icon.png`).
    pub account_icon: Option<RgbaImage>,
    /// Home backdrop (`backgrounds/splash.png`).
    pub splash: Option<RgbaImage>,
    /// Launch button glyph (`icons/rewind/play.png`).
    pub play_icon: Option<RgbaImage>,
    /// Eyebrow star (`icons/stars/star-12x12.png`).
    pub star_icon: Option<RgbaImage>,
    /// Settings section glyphs (`ui/setting/*-52x52.png`).
    pub setting_general: Option<RgbaImage>,
    pub setting_performance: Option<RgbaImage>,
    pub setting_controls: Option<RgbaImage>,
    /// Profile icon slugs from `icons/profiles/` (`iconName` in profile_manager.json).
    profile_crossed_swords: Option<RgbaImage>,
    profile_hypixel: Option<RgbaImage>,
    profile_apple: Option<RgbaImage>,
    profile_clock: Option<RgbaImage>,
    profile_mouse: Option<RgbaImage>,
}

impl LunarUi {
    /// Decode every mapped asset under `root`, skipping anything missing.
    pub fn load(root: &Path) -> Self {
        let get = |rel: &str| load_image(&root.join(rel)).ok();
        Self {
            logo_wordmark: get("logo/logo-branding-215x33.png"),
            logo_mark: get("logo/logo-64x64.png"),
            nav_home: get("logo/logo-24x24.png"),
            nav_profiles: get("ui/profiles-20x20.png"),
            nav_servers: get("icons/mainmenu/globe-20x20.png"),
            nav_logs: get("icons/rewind/record.png"),
            nav_settings: get("icons/mainmenu/cog-20x20.png"),
            account_icon: get("icons/auth/icon.png"),
            splash: get("backgrounds/splash.png"),
            play_icon: get("icons/rewind/play.png"),
            star_icon: get("icons/stars/star-12x12.png"),
            setting_general: get("ui/setting/general-52x52.png"),
            setting_performance: get("ui/setting/performance-52x52.png"),
            setting_controls: get("ui/setting/controls-52x52.png"),
            profile_crossed_swords: get("icons/profiles/crossed-swords.png"),
            profile_hypixel: get("icons/profiles/hypixel.png"),
            profile_apple: get("icons/profiles/apple.png"),
            profile_clock: get("icons/profiles/clock.png"),
            profile_mouse: get("icons/profiles/mouse.png"),
        }
    }

    /// Icon for a Lunar profile `iconName` slug; `None` falls back to a dot.
    pub fn profile_icon(&self, slug: &str) -> Option<&RgbaImage> {
        match slug.trim().to_ascii_lowercase().as_str() {
            "crossed-swords" => self.profile_crossed_swords.as_ref(),
            "hypixel" => self.profile_hypixel.as_ref(),
            "apple" => self.profile_apple.as_ref(),
            "clock" => self.profile_clock.as_ref(),
            "mouse" => self.profile_mouse.as_ref(),
            _ => None,
        }
    }
}

/// Process-wide asset cache; loads from [`root`] on first use and stays empty
/// when the assets are not next to the launcher.
pub fn ui() -> &'static LunarUi {
    static UI: OnceLock<LunarUi> = OnceLock::new();
    UI.get_or_init(|| root().map_or_else(LunarUi::default, |root| LunarUi::load(&root)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn asset_root() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join(REL_ROOT)
    }

    #[test]
    fn lunar_derived_assets_are_committed_next_to_the_crate() {
        let root = asset_root();
        assert!(root.is_dir());
        for file in FONT_FILES {
            assert!(
                root.join("ui").join("assets").join(file).is_file(),
                "missing {file}"
            );
        }
        assert!(root
            .join("resources")
            .join("app.asar")
            .join("dist")
            .join("assets")
            .join("home-container.bmp")
            .is_file());
    }

    #[test]
    fn root_resolves_to_an_existing_folder() {
        // The env override could point anywhere, so only require a directory.
        assert!(root().map_or(false, |p| p.is_dir()));
    }

    #[test]
    fn png_decoder_reads_a_real_lunar_asset() {
        let path = asset_root().join("logo").join("logo-64x64.png");
        let img = load_image(&path).expect("logo decodes");
        assert_eq!(img.dimensions(), (64, 64));
        let opaque = (0..img.height)
            .flat_map(|y| (0..img.width).map(move |x| (x, y)))
            .filter_map(|(x, y)| img.pixel(x, y))
            .any(|px| px[3] > 0);
        assert!(opaque, "the logo has visible pixels");
    }

    #[test]
    fn png_decoder_reads_palette_and_rgb_assets() {
        // 8-bit RGB, palette and grey-alpha files all exist in the extracted set.
        for rel in [
            "backgrounds/splash.png",
            "icons/mainmenu/globe-20x20.png",
            "ui/profiles-20x20.png",
            "backgrounds/dirt_background.png",
            "icons/assets/speaker.png",
        ] {
            let img = load_image(&asset_root().join(rel)).unwrap_or_else(|e| panic!("{rel}: {e}"));
            assert!(img.width > 0 && img.height > 0, "{rel}");
        }
    }

    #[test]
    fn bmp_decoder_reads_the_home_container() {
        let path = asset_root()
            .join("resources")
            .join("app.asar")
            .join("dist")
            .join("assets")
            .join("home-container.bmp");
        let img = load_image(&path).expect("home-container decodes");
        assert_eq!(img.dimensions(), (1300, 300));
        assert!(img.pixels.iter().skip(3).step_by(4).all(|&a| a == 255));
    }

    #[test]
    fn missing_or_unsupported_assets_are_errors_not_panics() {
        let missing = asset_root().join("does-not-exist.png");
        assert!(load_image(&missing).is_err());
        assert!(decode_png(b"not a png").is_err());
        assert!(decode_bmp(b"BM too short").is_err());
        let empty = LunarUi::load(Path::new("Z:\\no-such-lunar-ui"));
        assert!(empty.logo_wordmark.is_none());
        assert!(empty.profile_icon("hypixel").is_none());
        assert!(empty.profile_icon("").is_none());
    }

    #[test]
    fn oversized_png_dimensions_are_rejected_before_inflating() {
        let mut png = vec![0x89, b'P', b'N', b'G', b'\r', b'\n', 0x1A, b'\n'];
        png.extend_from_slice(&13u32.to_be_bytes());
        png.extend_from_slice(b"IHDR");
        png.extend_from_slice(&100_000u32.to_be_bytes());
        png.extend_from_slice(&100_000u32.to_be_bytes());
        png.extend_from_slice(&[8, 6, 0, 0, 0]);
        png.extend_from_slice(&[0; 4]); // CRC (not checked)
        let err = decode_png(&png).unwrap_err();
        assert!(err.contains("cap"), "{err}");
    }

    #[test]
    fn truncated_png_and_deflate_streams_fail_soft() {
        let mut png = vec![0x89, b'P', b'N', b'G', b'\r', b'\n', 0x1A, b'\n'];
        png.extend_from_slice(&13u32.to_be_bytes());
        png.extend_from_slice(b"IHDR");
        png.extend_from_slice(&4u32.to_be_bytes());
        png.extend_from_slice(&4u32.to_be_bytes());
        png.extend_from_slice(&[8, 6, 0, 0, 0]);
        png.extend_from_slice(&[0; 4]);
        assert!(decode_png(&png).is_err(), "no IDAT/IEND");
        assert!(inflate_zlib(&[0x78, 0x9C], 64).is_err(), "short zlib");
        assert!(inflate_zlib(&[0x78, 0x9C, 0xFF, 0xFF, 0xFF, 0xFF], 64).is_err());
    }

    #[test]
    fn lunar_ui_roles_resolve_from_the_committed_assets() {
        let ui = LunarUi::load(&asset_root());
        assert!(ui.logo_wordmark.is_some(), "wordmark");
        assert!(ui.logo_mark.is_some(), "mark");
        for (name, icon) in [
            ("home", &ui.nav_home),
            ("profiles", &ui.nav_profiles),
            ("servers", &ui.nav_servers),
            ("logs", &ui.nav_logs),
            ("settings", &ui.nav_settings),
        ] {
            assert!(icon.is_some(), "nav icon {name}");
        }
        assert!(ui.account_icon.is_some());
        assert!(ui.splash.is_some());
        assert!(ui.play_icon.is_some());
        assert!(ui.star_icon.is_some());
        assert!(ui.setting_general.is_some());
        assert!(ui.setting_performance.is_some());
        assert!(ui.setting_controls.is_some());
        assert!(ui.profile_icon("crossed-swords").is_some());
        assert!(ui.profile_icon("Hypixel").is_some(), "slug matching is case-insensitive");
        assert!(ui.profile_icon("apple").is_some());
        assert!(ui.profile_icon("unknown").is_none());
    }
}
