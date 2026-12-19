//! Bounded PNG decoder for the Lunar UI icon set.
//!
//! Supports the subset the extracted Lunar icons use: 8-bit truecolour with alpha
//! (colour type 6) or without (colour type 2), non-interlaced, zlib-compressed with
//! stored, fixed-Huffman or dynamic-Huffman deflate blocks. Everything is bounded:
//! input size, declared dimensions, pixel count, inflated bytes and chunk count all
//! have hard caps, and a malformed stream fails closed with an error instead of
//! panicking or growing without limit.

/// Largest encoded PNG accepted, in bytes.
pub const MAX_PNG_BYTES: usize = 256 * 1024;
/// Largest image side accepted, in pixels.
pub const MAX_PNG_DIM: u32 = 256;
/// Largest pixel count accepted (`width * height`).
pub const MAX_PNG_PIXELS: usize = MAX_PNG_DIM as usize * MAX_PNG_DIM as usize;

/// Decoded RGBA8 image, row-major, non-premultiplied.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PngImage {
    pub width: u32,
    pub height: u32,
    /// `width * height * 4` bytes: R, G, B, A per pixel.
    pub rgba: Vec<u8>,
}

impl PngImage {
    pub fn pixel(&self, x: u32, y: u32) -> Option<[u8; 4]> {
        if x >= self.width || y >= self.height {
            return None;
        }
        let i = (y as usize * self.width as usize + x as usize) * 4;
        Some([self.rgba[i], self.rgba[i + 1], self.rgba[i + 2], self.rgba[i + 3]])
    }
}

/// Why a PNG was rejected.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PngError {
    TooLarge,
    BadSignature,
    Truncated,
    BadChunk,
    Unsupported,
    BadZlib,
    BadDeflate,
    BadFilter,
    TooManyPixels,
}

/// Decodes one PNG image, rejecting anything above `max_dim` pixels on a side and
/// above the module-wide byte and pixel caps.
pub fn decode_png(bytes: &[u8], max_dim: u32) -> Result<PngImage, PngError> {
    let max_dim = max_dim.min(MAX_PNG_DIM);
    if bytes.len() > MAX_PNG_BYTES {
        return Err(PngError::TooLarge);
    }
    if bytes.len() < 8 || &bytes[..8] != b"\x89PNG\r\n\x1a\n" {
        return Err(PngError::BadSignature);
    }
    let mut pos = 8usize;
    let mut header: Option<(u32, u32, u8)> = None;
    let mut idat: Vec<u8> = Vec::new();
    let mut saw_iend = false;
    while pos + 8 <= bytes.len() {
        let len = u32::from_be_bytes([bytes[pos], bytes[pos + 1], bytes[pos + 2], bytes[pos + 3]]) as usize;
        let kind = &bytes[pos + 4..pos + 8];
        let data_start = pos + 8;
        let data_end = data_start.checked_add(len).ok_or(PngError::Truncated)?;
        if data_end.checked_add(4).map_or(true, |end| end > bytes.len()) {
            return Err(PngError::Truncated);
        }
        let data = &bytes[data_start..data_end];
        match kind {
            b"IHDR" => {
                if header.is_some() || len != 13 {
                    return Err(PngError::BadChunk);
                }
                let w = u32::from_be_bytes([data[0], data[1], data[2], data[3]]);
                let h = u32::from_be_bytes([data[4], data[5], data[6], data[7]]);
                let depth = data[8];
                let color = data[9];
                let compression = data[10];
                let filter = data[11];
                let interlace = data[12];
                if w == 0 || h == 0 || w > max_dim || h > max_dim {
                    return Err(PngError::TooLarge);
                }
                if (w as usize).saturating_mul(h as usize) > MAX_PNG_PIXELS {
                    return Err(PngError::TooManyPixels);
                }
                if depth != 8 || (color != 2 && color != 6) || compression != 0 || filter != 0 || interlace != 0 {
                    return Err(PngError::Unsupported);
                }
                header = Some((w, h, color));
            }
            b"IDAT" => {
                if header.is_none() {
                    return Err(PngError::BadChunk);
                }
                if idat.len().saturating_add(len) > MAX_PNG_BYTES {
                    return Err(PngError::TooLarge);
                }
                idat.extend_from_slice(data);
            }
            b"IEND" => {
                saw_iend = true;
                break;
            }
            _ => {}
        }
        pos = data_end + 4;
    }
    if !saw_iend {
        return Err(PngError::Truncated);
    }
    let (width, height, color) = header.ok_or(PngError::BadChunk)?;
    if idat.is_empty() {
        return Err(PngError::Truncated);
    }
    let channels = if color == 6 { 4usize } else { 3usize };
    let stride = width as usize * channels;
    let expected = height as usize * (stride + 1);
    let raw = inflate_zlib(&idat, expected)?;
    if raw.len() != expected {
        return Err(PngError::Truncated);
    }
    let pixels = unfilter(&raw, width as usize, height as usize, channels)?;
    let rgba = if channels == 4 {
        pixels
    } else {
        let mut out = Vec::with_capacity(width as usize * height as usize * 4);
        for chunk in pixels.chunks_exact(3) {
            out.extend_from_slice(&[chunk[0], chunk[1], chunk[2], 255]);
        }
        out
    };
    Ok(PngImage { width, height, rgba })
}

fn unfilter(raw: &[u8], width: usize, height: usize, bpp: usize) -> Result<Vec<u8>, PngError> {
    let stride = width.checked_mul(bpp).ok_or(PngError::TooLarge)?;
    let mut out = vec![0u8; stride.checked_mul(height).ok_or(PngError::TooLarge)?];
    for row in 0..height {
        let src = row * (stride + 1);
        let filter = raw[src];
        let line = &raw[src + 1..src + 1 + stride];
        let dst = row * stride;
        for i in 0..stride {
            let left = if i >= bpp { out[dst + i - bpp] } else { 0 };
            let up = if row > 0 { out[dst - stride + i] } else { 0 };
            let up_left = if row > 0 && i >= bpp { out[dst - stride + i - bpp] } else { 0 };
            let predictor = match filter {
                0 => 0,
                1 => left,
                2 => up,
                3 => ((left as u16 + up as u16) / 2) as u8,
                4 => paeth(left, up, up_left),
                _ => return Err(PngError::BadFilter),
            };
            out[dst + i] = line[i].wrapping_add(predictor);
        }
    }
    Ok(out)
}

fn paeth(a: u8, b: u8, c: u8) -> u8 {
    let p = a as i32 + b as i32 - c as i32;
    let pa = (p - a as i32).abs();
    let pb = (p - b as i32).abs();
    let pc = (p - c as i32).abs();
    if pa <= pb && pa <= pc {
        a
    } else if pb <= pc {
        b
    } else {
        c
    }
}

// ---------------------------------------------------------------------------
// zlib + inflate
// ---------------------------------------------------------------------------

struct BitReader<'a> {
    data: &'a [u8],
    pos: usize,
    bit_buf: u32,
    bit_count: u32,
}

impl<'a> BitReader<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self { data, pos: 0, bit_buf: 0, bit_count: 0 }
    }

    fn need(&mut self, n: u32) -> Result<(), PngError> {
        while self.bit_count < n {
            if self.pos >= self.data.len() {
                return Err(PngError::BadDeflate);
            }
            self.bit_buf |= (self.data[self.pos] as u32) << self.bit_count;
            self.pos += 1;
            self.bit_count += 8;
        }
        Ok(())
    }

    fn bits(&mut self, n: u32) -> Result<u32, PngError> {
        if n == 0 {
            return Ok(0);
        }
        self.need(n)?;
        let v = self.bit_buf & ((1u32 << n) - 1);
        self.bit_buf >>= n;
        self.bit_count -= n;
        Ok(v)
    }

    fn align_byte(&mut self) {
        let drop = self.bit_count % 8;
        self.bit_buf >>= drop;
        self.bit_count -= drop;
    }

    fn take_byte(&mut self) -> Result<u8, PngError> {
        if self.bit_count >= 8 {
            let v = (self.bit_buf & 0xff) as u8;
            self.bit_buf >>= 8;
            self.bit_count -= 8;
            return Ok(v);
        }
        if self.pos >= self.data.len() {
            return Err(PngError::BadDeflate);
        }
        let v = self.data[self.pos];
        self.pos += 1;
        Ok(v)
    }
}

struct Huffman {
    counts: [u16; 16],
    symbols: Vec<u16>,
}

impl Huffman {
    fn from_lengths(lengths: &[u8]) -> Result<Self, PngError> {
        let mut counts = [0u16; 16];
        for &l in lengths {
            if l as usize > 15 {
                return Err(PngError::BadDeflate);
            }
            if l > 0 {
                counts[l as usize] += 1;
            }
        }
        let mut left: i32 = 1;
        for len in 1..=15 {
            left <<= 1;
            left -= counts[len] as i32;
            if left < 0 {
                return Err(PngError::BadDeflate);
            }
        }
        let mut offsets = [0u16; 16];
        for len in 1..15 {
            offsets[len + 1] = offsets[len] + counts[len];
        }
        let mut symbols = vec![0u16; lengths.len()];
        for (sym, &l) in lengths.iter().enumerate() {
            if l > 0 {
                let idx = offsets[l as usize] as usize;
                if idx >= symbols.len() {
                    return Err(PngError::BadDeflate);
                }
                symbols[idx] = sym as u16;
                offsets[l as usize] += 1;
            }
        }
        Ok(Self { counts, symbols })
    }

    fn decode(&self, br: &mut BitReader<'_>) -> Result<u16, PngError> {
        let mut code: i32 = 0;
        let mut first: i32 = 0;
        let mut index: usize = 0;
        for len in 1..=15 {
            code |= br.bits(1)? as i32;
            let count = self.counts[len] as i32;
            if code - count < first {
                return self
                    .symbols
                    .get(index + (code - first) as usize)
                    .copied()
                    .ok_or(PngError::BadDeflate);
            }
            index += count as usize;
            first = (first + count) << 1;
            code <<= 1;
        }
        Err(PngError::BadDeflate)
    }
}

fn fixed_tables() -> Result<(Huffman, Huffman), PngError> {
    let mut lit = [0u8; 288];
    for (i, l) in lit.iter_mut().enumerate() {
        *l = if i < 144 {
            8
        } else if i < 256 {
            9
        } else if i < 280 {
            7
        } else {
            8
        };
    }
    let dist = [5u8; 30];
    Ok((Huffman::from_lengths(&lit)?, Huffman::from_lengths(&dist)?))
}

const LENGTH_BASE: [u16; 29] = [
    3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131,
    163, 195, 227, 258,
];
const LENGTH_EXTRA: [u8; 29] = [
    0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0,
];
const DIST_BASE: [u16; 30] = [
    1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537,
    2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577,
];
const DIST_EXTRA: [u8; 30] = [
    0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13,
    13,
];

/// Inflates a zlib stream, stopping with an error if output would exceed `limit`.
fn inflate_zlib(data: &[u8], limit: usize) -> Result<Vec<u8>, PngError> {
    if data.len() < 2 {
        return Err(PngError::BadZlib);
    }
    let cmf = data[0];
    let flg = data[1];
    if cmf & 0x0f != 8 || (cmf >> 4) > 7 || flg & 0x20 != 0 {
        return Err(PngError::BadZlib);
    }
    if (((cmf as u16) << 8) | flg as u16) % 31 != 0 {
        return Err(PngError::BadZlib);
    }
    let mut br = BitReader::new(&data[2..]);
    let mut out: Vec<u8> = Vec::with_capacity(limit.min(64 * 1024));
    loop {
        let final_block = br.bits(1)?;
        let btype = br.bits(2)?;
        match btype {
            0 => {
                br.align_byte();
                let len = br.take_byte()? as u16 | ((br.take_byte()? as u16) << 8);
                let nlen = br.take_byte()? as u16 | ((br.take_byte()? as u16) << 8);
                if len != !nlen {
                    return Err(PngError::BadDeflate);
                }
                if out.len() + len as usize > limit {
                    return Err(PngError::TooLarge);
                }
                for _ in 0..len {
                    out.push(br.take_byte()?);
                }
            }
            1 | 2 => {
                let (lit, dist) = if btype == 1 {
                    fixed_tables()?
                } else {
                    dynamic_tables(&mut br)?
                };
                loop {
                    let sym = lit.decode(&mut br)?;
                    match sym {
                        0..=255 => {
                            if out.len() >= limit {
                                return Err(PngError::TooLarge);
                            }
                            out.push(sym as u8);
                        }
                        256 => break,
                        257..=285 => {
                            let idx = sym as usize - 257;
                            let len = LENGTH_BASE[idx] as usize + br.bits(LENGTH_EXTRA[idx] as u32)? as usize;
                            let dsym = dist.decode(&mut br)? as usize;
                            if dsym >= DIST_BASE.len() {
                                return Err(PngError::BadDeflate);
                            }
                            let d = DIST_BASE[dsym] as usize + br.bits(DIST_EXTRA[dsym] as u32)? as usize;
                            if d == 0 || d > out.len() {
                                return Err(PngError::BadDeflate);
                            }
                            if out.len() + len > limit {
                                return Err(PngError::TooLarge);
                            }
                            for _ in 0..len {
                                let b = out[out.len() - d];
                                out.push(b);
                            }
                        }
                        _ => return Err(PngError::BadDeflate),
                    }
                }
            }
            _ => return Err(PngError::BadDeflate),
        }
        if final_block == 1 {
            break;
        }
    }
    Ok(out)
}

fn dynamic_tables(br: &mut BitReader<'_>) -> Result<(Huffman, Huffman), PngError> {
    const ORDER: [usize; 19] = [16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15];
    let hlit = br.bits(5)? as usize + 257;
    let hdist = br.bits(5)? as usize + 1;
    let hclen = br.bits(4)? as usize + 4;
    if hlit > 286 || hdist > 30 {
        return Err(PngError::BadDeflate);
    }
    let mut cl = [0u8; 19];
    for i in 0..hclen {
        cl[ORDER[i]] = br.bits(3)? as u8;
    }
    let cl_huff = Huffman::from_lengths(&cl)?;
    let total = hlit + hdist;
    let mut lengths = Vec::with_capacity(total);
    while lengths.len() < total {
        let sym = cl_huff.decode(br)?;
        match sym {
            0..=15 => lengths.push(sym as u8),
            16 => {
                let prev = *lengths.last().ok_or(PngError::BadDeflate)?;
                let repeat = br.bits(2)? as usize + 3;
                if lengths.len() + repeat > total {
                    return Err(PngError::BadDeflate);
                }
                for _ in 0..repeat {
                    lengths.push(prev);
                }
            }
            17 => {
                let repeat = br.bits(3)? as usize + 3;
                if lengths.len() + repeat > total {
                    return Err(PngError::BadDeflate);
                }
                lengths.resize(lengths.len() + repeat, 0);
            }
            18 => {
                let repeat = br.bits(7)? as usize + 11;
                if lengths.len() + repeat > total {
                    return Err(PngError::BadDeflate);
                }
                lengths.resize(lengths.len() + repeat, 0);
            }
            _ => return Err(PngError::BadDeflate),
        }
    }
    let lit = Huffman::from_lengths(&lengths[..hlit])?;
    let dist = Huffman::from_lengths(&lengths[hlit..])?;
    Ok((lit, dist))
}

#[cfg(test)]
mod tests {
    use super::*;

    const FPS_ICON: &[u8] = include_bytes!(
        "../../ojbs-launch/assets/lunar-ui/icons/features/fps-20x20.png"
    );

    #[test]
    fn decodes_a_real_lunar_icon_to_rgba() {
        let img = decode_png(FPS_ICON, 64).expect("fps icon decodes");
        assert_eq!((img.width, img.height), (20, 20));
        assert_eq!(img.rgba.len(), 20 * 20 * 4);
        assert!(img.rgba.chunks_exact(4).any(|p| p[3] > 0), "icon has visible pixels");
        assert!(img.pixel(0, 0).is_some());
        assert!(img.pixel(20, 0).is_none());
    }

    #[test]
    fn rejects_garbage_truncated_and_oversized_pngs() {
        assert_eq!(decode_png(b"not a png at all", 64), Err(PngError::BadSignature));
        assert_eq!(decode_png(&FPS_ICON[..FPS_ICON.len() / 2], 64), Err(PngError::Truncated));
        assert_eq!(decode_png(FPS_ICON, 16), Err(PngError::TooLarge));
        assert_eq!(decode_png(&vec![0u8; MAX_PNG_BYTES + 1], 64), Err(PngError::TooLarge));

        // Patch IHDR width to 512: rejected before any allocation.
        let mut wide = FPS_ICON.to_vec();
        wide[16..20].copy_from_slice(&512u32.to_be_bytes());
        assert_eq!(decode_png(&wide, 256), Err(PngError::TooLarge));

        // Corrupt zlib header inside IDAT.
        let mut bad_zlib = FPS_ICON.to_vec();
        let idat = bad_zlib
            .windows(4)
            .position(|w| w == b"IDAT")
            .expect("IDAT present");
        bad_zlib[idat + 4] ^= 0xff;
        assert!(decode_png(&bad_zlib, 64).is_err());
    }
}
