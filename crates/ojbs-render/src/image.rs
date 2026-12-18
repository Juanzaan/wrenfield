/// Decoded image in RGBA8, row-major, top-down, 4 bytes per pixel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RgbaImage {
    pub width: u32,
    pub height: u32,
    /// `width * height * 4` bytes: `[r, g, b, a]` per pixel, rows top to bottom.
    pub pixels: Vec<u8>,
}

impl RgbaImage {
    /// Dimensions as `(width, height)`.
    pub fn dimensions(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    /// Byte offset of row `y`, or `None` if `y` is out of range or the buffer
    /// is shorter than the header dimensions imply.
    fn row_offset(&self, y: u32) -> Option<usize> {
        if y >= self.height {
            return None;
        }
        let stride = usize::try_from(self.width).ok()?.checked_mul(4)?;
        let offset = usize::try_from(y).ok()?.checked_mul(stride)?;
        let end = offset.checked_add(stride)?;
        (end <= self.pixels.len()).then_some(offset)
    }

    /// One row of RGBA bytes (`width * 4`), or `None` if out of range.
    pub fn row(&self, y: u32) -> Option<&[u8]> {
        let offset = self.row_offset(y)?;
        let stride = self.width as usize * 4;
        self.pixels.get(offset..offset + stride)
    }

    /// Contiguous RGBA bytes for `height` rows starting at `y` (`height * width * 4`).
    /// Used to copy frame bands out of a strip; returns `None` if the range
    /// leaves the image or the buffer is inconsistent.
    pub fn frame_rows(&self, y: u32, height: u32) -> Option<&[u8]> {
        let offset = self.row_offset(y)?;
        let stride = usize::try_from(self.width).ok()?.checked_mul(4)?;
        let row_count = usize::try_from(height).ok()?;
        if row_count == 0 || y.checked_add(height)? > self.height {
            return None;
        }
        let len = stride.checked_mul(row_count)?;
        let end = offset.checked_add(len)?;
        self.pixels.get(offset..end)
    }

    /// Pixel at `(x, y)` as `[r, g, b, a]`, or `None` if out of range.
    pub fn pixel(&self, x: u32, y: u32) -> Option<[u8; 4]> {
        if x >= self.width || y >= self.height {
            return None;
        }
        let stride = usize::try_from(self.width).ok()?.checked_mul(4)?;
        let offset = usize::try_from(y)
            .ok()?
            .checked_mul(stride)?
            .checked_add(usize::try_from(x).ok()?.checked_mul(4)?)?;
        let px = self.pixels.get(offset..offset.checked_add(4)?)?;
        Some([px[0], px[1], px[2], px[3]])
    }
}
