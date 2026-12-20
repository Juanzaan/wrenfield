//! Tiny software renderer for the overlay. Pixels are stored premultiplied as 0xAARRGGBB,
//! which is byte order B,G,R,A in memory — exactly what UpdateLayeredWindow(ULW_ALPHA)
//! expects, so the canvas can be memcpy'd straight into the DIB.

use fontdue::{Font, FontSettings};

const MAX_TEXT_PX: f32 = 256.0;

/// Which typeface a text draw uses. `Primary` is the configured system font; `Label`
/// and `Value` are Lunar's Raleway and Roboto faces, falling back to `Primary` when
/// the embedded face is unavailable or failed to parse.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FontFace {
    Primary,
    Label,
    Value,
}

/// A module's drawn rectangle in canvas pixels. The HUD records one per module while it
/// draws, so the layout editor hit-tests exactly what is on screen instead of re-deriving
/// sizes from a second copy of the layout math.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ElementRect {
    pub id: &'static str,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl ElementRect {
    pub fn contains(&self, x: f32, y: f32) -> bool {
        self.w > 0.0
            && self.h > 0.0
            && x >= self.x
            && x <= self.x + self.w
            && y >= self.y
            && y <= self.y + self.h
    }

    pub fn intersects(&self, x: f32, y: f32, w: f32, h: f32) -> bool {
        self.x < x + w && x < self.x + self.w && self.y < y + h && y < self.y + self.h
    }

    pub fn center(&self) -> (f32, f32) {
        (self.x + self.w * 0.5, self.y + self.h * 0.5)
    }
}

/// Rasterised alpha coverage of one string at one pixel size. Stored by the HUD cache
/// so a redraw re-blends the same coverage instead of rasterising every glyph again.
#[derive(Debug, Clone, PartialEq)]
pub struct TextBitmap {
    /// Pixel offset from the pen origin to the bitmap's left edge.
    pub offset_x: i32,
    /// Pixel offset from the line-box top to the bitmap's top edge.
    pub offset_y: i32,
    pub width: u32,
    pub height: u32,
    /// Advance width in pixels.
    pub advance: f32,
    /// One coverage byte (`0..=255`) per pixel, row-major.
    pub coverage: Vec<u8>,
}

impl TextBitmap {
    pub fn byte_len(&self) -> usize {
        self.coverage.len()
    }
}

pub struct Canvas {
    width: u32,
    height: u32,
    pixels: Vec<u32>,
    font: Font,
    label_font: Option<Font>,
    value_font: Option<Font>,
    bounds: Vec<ElementRect>,
}

impl Canvas {
    pub fn new(width: u32, height: u32, font_bytes: &[u8]) -> Result<Self, String> {
        Self::with_optional_fonts(width, height, font_bytes, None, None)
    }

    /// Canvas with the embedded Lunar faces (Raleway labels, Roboto values). Each face
    /// falls back to the primary system font when it fails to parse.
    pub fn with_lunar_fonts(width: u32, height: u32, primary_bytes: &[u8]) -> Result<Self, String> {
        Self::with_optional_fonts(
            width,
            height,
            primary_bytes,
            Some(crate::lunar_fonts::LABEL_TTF),
            Some(crate::lunar_fonts::VALUE_TTF),
        )
    }

    /// Canvas with explicit optional face bytes. Invalid face bytes are dropped, not
    /// fatal: that face falls back to the primary font.
    pub fn with_optional_fonts(
        width: u32,
        height: u32,
        primary_bytes: &[u8],
        label_bytes: Option<&[u8]>,
        value_bytes: Option<&[u8]>,
    ) -> Result<Self, String> {
        let font = Font::from_bytes(primary_bytes, FontSettings::default())
            .map_err(|e| format!("font parse failed: {e}"))?;
        let parse = |bytes: Option<&[u8]>| {
            bytes.and_then(|b| Font::from_bytes(b, FontSettings::default()).ok())
        };
        Ok(Self {
            width,
            height,
            pixels: vec![0; width as usize * height as usize],
            font,
            label_font: parse(label_bytes),
            value_font: parse(value_bytes),
            bounds: Vec::new(),
        })
    }

    /// True when the requested face resolved to its own font rather than the fallback.
    pub fn has_face(&self, face: FontFace) -> bool {
        match face {
            FontFace::Primary => true,
            FontFace::Label => self.label_font.is_some(),
            FontFace::Value => self.value_font.is_some(),
        }
    }

    fn font_for(&self, face: FontFace) -> &Font {
        match face {
            FontFace::Primary => &self.font,
            FontFace::Label => self.label_font.as_ref().unwrap_or(&self.font),
            FontFace::Value => self.value_font.as_ref().unwrap_or(&self.font),
        }
    }

    pub fn width(&self) -> u32 {
        self.width
    }

    pub fn height(&self) -> u32 {
        self.height
    }

    pub fn pixels(&self) -> &[u32] {
        &self.pixels
    }

    /// Module rectangles recorded during the current frame, in draw order.
    pub fn bounds(&self) -> &[ElementRect] {
        &self.bounds
    }

    /// Records a drawn module box. Non-positive sizes are ignored so a hidden or
    /// degenerate element never becomes a phantom hit target.
    pub fn note_bounds(&mut self, id: &'static str, x: f32, y: f32, w: f32, h: f32) {
        if w > 0.0 && h > 0.0 && x.is_finite() && y.is_finite() {
            self.bounds.push(ElementRect { id, x, y, w, h });
        }
    }

    pub fn clear(&mut self) {
        self.pixels.fill(0);
        self.bounds.clear();
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        self.width = width;
        self.height = height;
        self.pixels.resize(width as usize * height as usize, 0);
        self.pixels.fill(0);
        self.bounds.clear();
    }

    // ----- text -----

    fn line_with(&self, px: f32, face: FontFace) -> (f32, f32) {
        let px = px.clamp(1.0, MAX_TEXT_PX);
        match self.font_for(face).horizontal_line_metrics(px) {
            // fontdue reports descent as a negative value below the baseline.
            Some(lm) => (lm.ascent, -lm.descent),
            None => (px * 0.8, px * 0.2),
        }
    }

    /// Height of one line box at `px`. HUD panels use it to space rows before drawing.
    pub fn line_height(&self, px: f32) -> f32 {
        self.line_height_face(px, FontFace::Primary)
    }

    pub fn line_height_face(&self, px: f32, face: FontFace) -> f32 {
        let (a, d) = self.line_with(px, face);
        a + d
    }

    pub fn text_width(&self, text: &str, px: f32) -> f32 {
        self.text_width_face(text, px, FontFace::Primary)
    }

    pub fn text_width_face(&self, text: &str, px: f32, face: FontFace) -> f32 {
        let px = px.clamp(1.0, MAX_TEXT_PX);
        let font = self.font_for(face);
        text.chars()
            .map(|c| font.metrics(c, px).advance_width)
            .sum()
    }

    /// Draws text with the top of the line box at `top_y`. Returns the advance width.
    pub fn draw_text(&mut self, x: f32, top_y: f32, text: &str, px: f32, color: [u8; 4]) -> f32 {
        self.draw_text_face(x, top_y, text, px, color, FontFace::Primary)
    }

    /// Face-aware [`Canvas::draw_text`]: Raleway for labels, Roboto for values.
    pub fn draw_text_face(
        &mut self,
        x: f32,
        top_y: f32,
        text: &str,
        px: f32,
        color: [u8; 4],
        face: FontFace,
    ) -> f32 {
        let px = px.clamp(1.0, MAX_TEXT_PX);
        let (ascent, _descent) = self.line_with(px, face);
        let baseline = top_y + ascent;
        let mut pen = x;
        for ch in text.chars() {
            let (metrics, bitmap) = self.font_for(face).rasterize(ch, px);
            if metrics.width > 0 && metrics.height > 0 {
                let gx = (pen + metrics.xmin as f32).round() as i32;
                let gy = (baseline - metrics.ymin as f32 - metrics.height as f32).round() as i32;
                for row in 0..metrics.height {
                    let cy = gy.saturating_add(row as i32);
                    if cy < 0 || cy >= self.height as i32 {
                        continue;
                    }
                    for col in 0..metrics.width {
                        let cov = bitmap[row * metrics.width + col];
                        if cov != 0 {
                            self.blend(
                                gx.saturating_add(col as i32),
                                cy,
                                color,
                                cov as f32 / 255.0,
                            );
                        }
                    }
                }
            }
            pen += metrics.advance_width;
        }
        pen - x
    }

    /// Rasterises `text` at `px` into a reusable coverage bitmap positioned relative to
    /// the pen origin and the top of the line box. Matches [`Canvas::draw_text`] glyph
    /// placement and advance width.
    pub fn rasterize_text(&self, text: &str, px: f32) -> TextBitmap {
        self.rasterize_text_face(text, px, FontFace::Primary)
    }

    /// Face-aware [`Canvas::rasterize_text`].
    pub fn rasterize_text_face(&self, text: &str, px: f32, face: FontFace) -> TextBitmap {
        let px = px.clamp(1.0, MAX_TEXT_PX);
        let (ascent, _descent) = self.line_with(px, face);
        let baseline = ascent;
        let font = self.font_for(face);
        let mut glyphs: Vec<(i32, i32, u32, u32, Vec<u8>)> = Vec::new();
        let mut pen = 0.0f32;
        let mut min_x = i32::MAX;
        let mut min_y = i32::MAX;
        let mut max_x = i32::MIN;
        let mut max_y = i32::MIN;
        for ch in text.chars() {
            let (metrics, bitmap) = font.rasterize(ch, px);
            if metrics.width > 0 && metrics.height > 0 {
                let gx = (pen + metrics.xmin as f32).round() as i32;
                let gy = (baseline - metrics.ymin as f32 - metrics.height as f32).round() as i32;
                min_x = min_x.min(gx);
                min_y = min_y.min(gy);
                max_x = max_x.max(gx + metrics.width as i32);
                max_y = max_y.max(gy + metrics.height as i32);
                glyphs.push((
                    gx,
                    gy,
                    metrics.width as u32,
                    metrics.height as u32,
                    bitmap,
                ));
            }
            pen += metrics.advance_width;
        }
        if glyphs.is_empty() {
            return TextBitmap {
                offset_x: 0,
                offset_y: 0,
                width: 0,
                height: 0,
                advance: pen,
                coverage: Vec::new(),
            };
        }
        let width = (max_x - min_x) as u32;
        let height = (max_y - min_y) as u32;
        let mut coverage = vec![0u8; width as usize * height as usize];
        for (gx, gy, gw, gh, bitmap) in glyphs {
            let bx = (gx - min_x) as usize;
            let by = (gy - min_y) as usize;
            for row in 0..gh as usize {
                for col in 0..gw as usize {
                    let cov = bitmap[row * gw as usize + col];
                    if cov != 0 {
                        let idx = (by + row) * width as usize + (bx + col);
                        if cov > coverage[idx] {
                            coverage[idx] = cov;
                        }
                    }
                }
            }
        }
        TextBitmap {
            offset_x: min_x,
            offset_y: min_y,
            width,
            height,
            advance: pen,
            coverage,
        }
    }

    /// Blits a cached [`TextBitmap`] with its pen origin at `x` and the line-box top at
    /// `top_y`. Returns the advance width.
    pub fn draw_text_bitmap(
        &mut self,
        x: f32,
        top_y: f32,
        bitmap: &TextBitmap,
        color: [u8; 4],
    ) -> f32 {
        if bitmap.width == 0 || bitmap.height == 0 {
            return bitmap.advance;
        }
        let bx = (x.round() as i32).saturating_add(bitmap.offset_x);
        let by = (top_y.round() as i32).saturating_add(bitmap.offset_y);
        for row in 0..bitmap.height as i32 {
            let cy = by.saturating_add(row);
            if cy < 0 || cy >= self.height as i32 {
                continue;
            }
            let row_base = (row as u32 * bitmap.width) as usize;
            for col in 0..bitmap.width as i32 {
                let cov = bitmap.coverage[row_base + col as usize];
                if cov != 0 {
                    self.blend(
                        bx.saturating_add(col),
                        cy,
                        color,
                        cov as f32 / 255.0,
                    );
                }
            }
        }
        bitmap.advance
    }

    /// Draws text with its line box vertically centered on `cy`; left edge at `x`.
    pub fn draw_text_vcenter(&mut self, x: f32, cy: f32, text: &str, px: f32, color: [u8; 4]) -> f32 {
        self.draw_text_vcenter_face(x, cy, text, px, color, FontFace::Primary)
    }

    /// Face-aware [`Canvas::draw_text_vcenter`].
    pub fn draw_text_vcenter_face(
        &mut self,
        x: f32,
        cy: f32,
        text: &str,
        px: f32,
        color: [u8; 4],
        face: FontFace,
    ) -> f32 {
        let (a, d) = self.line_with(px, face);
        let top = cy - (a + d) * 0.5;
        self.draw_text_face(x, top, text, px, color, face)
    }

    /// Draws text vertically centered on `cy` and horizontally centered on `cx`.
    pub fn draw_text_vcenter_centered(&mut self, cx: f32, cy: f32, text: &str, px: f32, color: [u8; 4]) -> f32 {
        let w = self.text_width(text, px);
        self.draw_text_vcenter(cx - w * 0.5, cy, text, px, color);
        w
    }

    /// Face-aware [`Canvas::draw_text_vcenter_centered`].
    pub fn draw_text_vcenter_centered_face(
        &mut self,
        cx: f32,
        cy: f32,
        text: &str,
        px: f32,
        color: [u8; 4],
        face: FontFace,
    ) -> f32 {
        let w = self.text_width_face(text, px, face);
        self.draw_text_vcenter_face(cx - w * 0.5, cy, text, px, color, face);
        w
    }

    // ----- rectangles -----

    pub fn fill_rounded_rect(&mut self, x: f32, y: f32, w: f32, h: f32, radius: f32, color: [u8; 4]) {
        if w <= 0.0 || h <= 0.0 || color[3] == 0 {
            return;
        }
        let x0 = (x.floor() as i32).saturating_sub(1).max(0);
        let y0 = (y.floor() as i32).saturating_sub(1).max(0);
        let x1 = ((x + w).ceil() as i32)
            .saturating_add(1)
            .min(self.width as i32);
        let y1 = ((y + h).ceil() as i32)
            .saturating_add(1)
            .min(self.height as i32);
        for py in y0..y1 {
            for px in x0..x1 {
                let cov = rrect_coverage(px as f32 + 0.5, py as f32 + 0.5, x, y, w, h, radius);
                if cov > 0.0 {
                    self.blend(px, py, color, cov);
                }
            }
        }
    }

    /// Border drawn inside the rounded rect edge.
    pub fn stroke_rounded_rect(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        radius: f32,
        thickness: f32,
        color: [u8; 4],
    ) {
        if w <= 0.0 || h <= 0.0 || thickness <= 0.0 || color[3] == 0 {
            return;
        }
        let t = thickness.min(w * 0.5).min(h * 0.5);
        let x0 = (x.floor() as i32).saturating_sub(1).max(0);
        let y0 = (y.floor() as i32).saturating_sub(1).max(0);
        let x1 = ((x + w).ceil() as i32)
            .saturating_add(1)
            .min(self.width as i32);
        let y1 = ((y + h).ceil() as i32)
            .saturating_add(1)
            .min(self.height as i32);
        for py in y0..y1 {
            for px in x0..x1 {
                let fx = px as f32 + 0.5;
                let fy = py as f32 + 0.5;
                let outer = rrect_coverage(fx, fy, x, y, w, h, radius);
                if outer <= 0.0 {
                    continue;
                }
                let inner = rrect_coverage(
                    fx,
                    fy,
                    x + t,
                    y + t,
                    w - 2.0 * t,
                    h - 2.0 * t,
                    (radius - t).max(0.0),
                );
                let cov = (outer - inner).max(0.0);
                if cov > 0.0 {
                    self.blend(px, py, color, cov);
                }
            }
        }
    }

    // ----- images -----

    /// Blits a decoded RGBA8 image (non-premultiplied, as [`PngImage`] stores it) into the
    /// destination rect with nearest-neighbour sampling. Fully clipped and bounded: no
    /// pixel outside the canvas is touched and non-positive rects are ignored.
    pub fn draw_rgba(&mut self, x: f32, y: f32, w: f32, h: f32, image: &crate::png::PngImage) {
        if image.width == 0 || image.height == 0 || w <= 0.0 || h <= 0.0 {
            return;
        }
        if !x.is_finite() || !y.is_finite() || !w.is_finite() || !h.is_finite() {
            return;
        }
        let x0 = (x.floor() as i32).max(0);
        let y0 = (y.floor() as i32).max(0);
        let x1 = ((x + w).ceil() as i32).min(self.width as i32);
        let y1 = ((y + h).ceil() as i32).min(self.height as i32);
        if x1 <= x0 || y1 <= y0 {
            return;
        }
        for py in y0..y1 {
            let v = ((py as f32 + 0.5 - y) / h).clamp(0.0, 0.999_999);
            let sy = (v * image.height as f32) as u32;
            for px in x0..x1 {
                let u = ((px as f32 + 0.5 - x) / w).clamp(0.0, 0.999_999);
                let sx = (u * image.width as f32) as u32;
                let idx = (sy as usize * image.width as usize + sx as usize) * 4;
                let color = [
                    image.rgba[idx],
                    image.rgba[idx + 1],
                    image.rgba[idx + 2],
                    image.rgba[idx + 3],
                ];
                if color[3] != 0 {
                    self.blend(px, py, color, 1.0);
                }
            }
        }
    }

    // ----- compositing -----

    /// Alpha-composites straight RGBA8 pixels onto the canvas.
    ///
    /// `rgba` is row-major, `width * height * 4` bytes with `[r, g, b, a]` per
    /// pixel - the [`ojbs_render::hud_raster::HudRaster`] layout. The canvas
    /// stores premultiplied ARGB, which is exactly the 32-bit BI_RGB DIB the
    /// layered window is updated from, so a renderer's output can be blitted
    /// straight into the frame.
    pub fn blit_rgba(&mut self, rgba: &[u8]) {
        let width = self.width as usize;
        if width == 0 {
            return;
        }
        for (index, px) in rgba.chunks_exact(4).take(self.pixels.len()).enumerate() {
            if px[3] == 0 {
                continue;
            }
            let x = (index % width) as i32;
            let y = (index / width) as i32;
            self.blend(x, y, [px[0], px[1], px[2], px[3]], 1.0);
        }
    }

    fn blend(&mut self, x: i32, y: i32, color: [u8; 4], cov: f32) {
        if x < 0 || y < 0 || x >= self.width as i32 || y >= self.height as i32 {
            return;
        }
        let cov = cov.clamp(0.0, 1.0);
        if cov <= 0.0 {
            return;
        }
        let a_f = (color[3] as f32 / 255.0) * cov;
        let s_a = a_f * 255.0;
        let s_r = color[0] as f32 * a_f;
        let s_g = color[1] as f32 * a_f;
        let s_b = color[2] as f32 * a_f;
        let inv = 1.0 - a_f;

        let idx = (y as u32 * self.width + x as u32) as usize;
        let d = self.pixels[idx];
        let d_a = ((d >> 24) & 0xff) as f32;
        let d_r = ((d >> 16) & 0xff) as f32;
        let d_g = ((d >> 8) & 0xff) as f32;
        let d_b = (d & 0xff) as f32;

        let o_a = (s_a + d_a * inv).min(255.0).round() as u32;
        // Clamp channels to alpha to keep the premultiplied invariant (c <= a).
        let o_r = (s_r + d_r * inv).min(255.0).round().min(o_a as f32) as u32;
        let o_g = (s_g + d_g * inv).min(255.0).round().min(o_a as f32) as u32;
        let o_b = (s_b + d_b * inv).min(255.0).round().min(o_a as f32) as u32;
        self.pixels[idx] = (o_a << 24) | (o_r << 16) | (o_g << 8) | o_b;
    }
}

/// Top of a single text line at Lunar's HUD baseline inside a panel of height `h`
/// starting at `y`: `y + h/1.88 - lineH/2 + 0.5` (`fffhzjqphggrtu#medjksdegoufvr`).
/// The `1.88` divisor is deliberate; it is not `2`.
pub fn lunar_text_top(y: f32, h: f32, line_h: f32) -> f32 {
    y + h / 1.88 - line_h * 0.5 + 0.5
}

/// Top of row `index` of `count` at Lunar's multi-line baseline:
/// `y + (h/2 - (n*lineH + n)/2 + 1) + index * (lineH + 1)`.
pub fn lunar_multiline_top(y: f32, h: f32, line_h: f32, count: usize, index: usize) -> f32 {
    let n = count as f32;
    y + (h * 0.5 - (n * line_h + n) * 0.5 + 1.0) + index as f32 * (line_h + 1.0)
}

/// Coverage (0..1) of a rounded rectangle at pixel center (px, py), using a signed
/// distance with a one-pixel antialias band.
fn rrect_coverage(px: f32, py: f32, x: f32, y: f32, w: f32, h: f32, radius: f32) -> f32 {
    if w <= 0.0 || h <= 0.0 {
        return 0.0;
    }
    let r = radius.clamp(0.0, w * 0.5).min(h * 0.5);
    let cx = x + w * 0.5;
    let cy = y + h * 0.5;
    let qx = (px - cx).abs() - (w * 0.5 - r);
    let qy = (py - cy).abs() - (h * 0.5 - r);
    let dx = qx.max(0.0);
    let dy = qy.max(0.0);
    let dist = (dx * dx + dy * dy).sqrt() + qx.max(qy).min(0.0) - r;
    (0.5 - dist).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn font_bytes() -> Vec<u8> {
        let candidates = [
            r"C:\Windows\Fonts\consolab.ttf",
            r"C:\Windows\Fonts\segoeuib.ttf",
            r"C:\Windows\Fonts\segoeui.ttf",
        ];
        for path in candidates {
            if let Ok(bytes) = std::fs::read(path) {
                return bytes;
            }
        }
        panic!("no system font found for canvas tests");
    }

    #[test]
    fn fill_sets_premultiplied_pixels_and_antialiases_corners() {
        let mut c = Canvas::new(40, 40, &font_bytes()).unwrap();
        c.fill_rounded_rect(4.0, 4.0, 32.0, 32.0, 8.0, [200, 100, 50, 255]);
        // Center: fully opaque source color.
        let center = c.pixels()[20 * 40 + 20];
        assert_eq!(center, 0xFFC86432);
        // Outside the rounded corner stays transparent.
        assert_eq!(c.pixels()[4 * 40 + 4], 0);
        // A pixel straddling the corner arc is partially covered.
        let arc = c.pixels()[6 * 40 + 6];
        let arc_a = (arc >> 24) & 0xff;
        assert!(arc_a > 0 && arc_a < 255, "corner arc alpha {arc_a} should be partial");
        // Premultiplied invariant on every pixel.
        for &p in c.pixels() {
            let (a, r, g, b) = ((p >> 24) & 0xff, (p >> 16) & 0xff, (p >> 8) & 0xff, p & 0xff);
            assert!(r <= a && g <= a && b <= a);
        }
    }

    #[test]
    fn translucent_fill_blends_source_over() {
        let mut c = Canvas::new(8, 8, &font_bytes()).unwrap();
        c.fill_rounded_rect(0.0, 0.0, 8.0, 8.0, 0.0, [255, 0, 0, 255]);
        c.fill_rounded_rect(0.0, 0.0, 8.0, 8.0, 0.0, [0, 0, 255, 128]);
        let p = c.pixels()[0];
        let (a, r, _g, b) = ((p >> 24) & 0xff, (p >> 16) & 0xff, (p >> 8) & 0xff, p & 0xff);
        assert_eq!(a, 255);
        assert!(r > 100 && r < 140, "red should be halved, got {r}");
        assert!(b > 110 && b < 150, "blue should be ~half, got {b}");
    }

    #[test]
    fn clipped_draws_do_not_panic() {
        let mut c = Canvas::new(16, 16, &font_bytes()).unwrap();
        c.fill_rounded_rect(-30.0, -30.0, 20.0, 20.0, 4.0, [255; 4]);
        c.fill_rounded_rect(10.0, 10.0, 100.0, 100.0, 4.0, [255; 4]);
        c.stroke_rounded_rect(-5.0, -5.0, 40.0, 40.0, 6.0, 2.0, [255; 4]);
        c.draw_text(-10.0, -10.0, "clipped", 14.0, [255; 4]);
        c.draw_text(12.0, 12.0, "clipped too", 20.0, [255; 4]);
        c.draw_text_vcenter_centered(8.0, 8.0, "x", 12.0, [255; 4]);
    }

    #[test]
    fn text_advances_and_marks_pixels() {
        let mut c = Canvas::new(200, 60, &font_bytes()).unwrap();
        let w = c.draw_text(4.0, 4.0, "ojbs 123", 20.0, [255, 255, 255, 255]);
        assert!(w > 20.0 && w < 160.0, "unexpected text width {w}");
        assert!(c.pixels().iter().any(|&p| p != 0), "text drew nothing");
        assert!(c.text_width("ojbs 123", 20.0) > 0.0);
        assert!(c.line_height(20.0) > 15.0);
    }

    #[test]
    fn resize_clears_and_keeps_size() {
        let mut c = Canvas::new(10, 10, &font_bytes()).unwrap();
        c.fill_rounded_rect(0.0, 0.0, 10.0, 10.0, 0.0, [255; 4]);
        c.resize(30, 20);
        assert_eq!((c.width(), c.height()), (30, 20));
        assert_eq!(c.pixels().len(), 600);
        assert!(c.pixels().iter().all(|&p| p == 0));
    }

    #[test]
    fn extreme_coordinates_do_not_overflow() {
        let mut c = Canvas::new(16, 16, &font_bytes()).unwrap();
        // Saturating f32 -> i32 casts must not be followed by an overflowing +1/-1.
        c.fill_rounded_rect(f32::MAX, f32::MAX, f32::MAX, f32::MAX, 4.0, [255; 4]);
        c.fill_rounded_rect(f32::MIN, f32::MIN, 10.0, 10.0, 4.0, [255; 4]);
        c.stroke_rounded_rect(f32::MAX, 0.0, f32::MAX, 10.0, 4.0, 2.0, [255; 4]);
        c.stroke_rounded_rect(f32::MIN, 0.0, 10.0, 10.0, 4.0, 2.0, [255; 4]);
        c.draw_text(f32::MAX, f32::MAX, "Ag", 20.0, [255; 4]);
    }

    #[test]
    fn bitmap_blit_saturates_at_extreme_pen_origins() {
        let mut c = Canvas::new(16, 16, &font_bytes()).unwrap();
        let bitmap = TextBitmap {
            offset_x: 1,
            offset_y: 1,
            width: 1,
            height: 1,
            advance: 1.0,
            coverage: vec![255],
        };
        // A hand-edited offset can push the panel to the f32 edge; the blit must clamp
        // instead of overflowing the i32 cast plus the bitmap offset.
        c.draw_text_bitmap(f32::MAX, f32::MAX, &bitmap, [255, 255, 255, 255]);
        c.draw_text_bitmap(f32::MIN, f32::MIN, &bitmap, [255, 255, 255, 255]);
    }

    #[test]
    fn lunar_baseline_uses_the_188_divisor() {
        // Single line: 1.88, never 2.
        assert_eq!(lunar_text_top(10.0, 18.8, 10.0), 10.0 + 10.0 - 5.0 + 0.5);
        assert_eq!(lunar_text_top(0.0, 0.0, 8.0), -4.0 + 0.5);
        // Multi-line rows step by lineH + 1 and the block is centred on the panel.
        let top = lunar_multiline_top(20.0, 100.0, 10.0, 3, 0);
        assert_eq!(top, 20.0 + (50.0 - 16.5 + 1.0));
        assert_eq!(lunar_multiline_top(20.0, 100.0, 10.0, 3, 2), top + 2.0 * 11.0);
    }

    #[test]
    fn lunar_fonts_load_and_fall_back_to_primary_on_bad_face_bytes() {
        let primary = font_bytes();
        let c = Canvas::with_lunar_fonts(64, 32, &primary).unwrap();
        assert!(c.has_face(FontFace::Primary));
        assert!(c.has_face(FontFace::Label), "embedded Raleway parses");
        assert!(c.has_face(FontFace::Value), "embedded Roboto parses");
        // Raleway/Roboto measure differently from the system primary face.
        let label_w = c.text_width_face("FPS", 13.0, FontFace::Label);
        let value_w = c.text_width_face("FPS", 13.0, FontFace::Value);
        let primary_w = c.text_width("FPS", 13.0);
        assert!(label_w > 0.0 && value_w > 0.0 && primary_w > 0.0);
        assert!(
            (label_w - primary_w).abs() > 0.01 || (value_w - primary_w).abs() > 0.01,
            "Lunar faces are actually in use"
        );

        // Garbage face bytes are dropped; both faces fall back to the primary font.
        let fallback = Canvas::with_optional_fonts(64, 32, &primary, Some(b"junk"), Some(b"junk")).unwrap();
        assert!(!fallback.has_face(FontFace::Label));
        assert!(!fallback.has_face(FontFace::Value));
        assert_eq!(fallback.text_width_face("FPS", 13.0, FontFace::Label), fallback.text_width("FPS", 13.0));
        assert_eq!(fallback.text_width_face("FPS", 13.0, FontFace::Value), fallback.text_width("FPS", 13.0));
        assert_eq!(
            fallback.line_height_face(13.0, FontFace::Label),
            fallback.line_height(13.0)
        );
        // Missing faces still draw text.
        let mut fallback = fallback;
        let w = fallback.draw_text_face(2.0, 2.0, "FPS", 13.0, [255; 4], FontFace::Label);
        assert!(w > 0.0);
        assert!(fallback.pixels().iter().any(|&p| p != 0));
    }

    #[test]
    fn draw_rgba_scales_blends_and_clips() {
        use crate::png::PngImage;
        let mut c = Canvas::new(8, 8, &font_bytes()).unwrap();
        let img = PngImage {
            width: 1,
            height: 1,
            rgba: vec![255, 0, 0, 255],
        };
        c.draw_rgba(2.0, 2.0, 4.0, 4.0, &img);
        assert_eq!(c.pixels()[4 * 8 + 4], 0xFFFF0000);
        assert_eq!(c.pixels()[0], 0, "outside the dest rect stays clear");
        // Out-of-bounds and degenerate rects are clipped, never panic.
        c.draw_rgba(-4.0, -4.0, 100.0, 100.0, &img);
        c.draw_rgba(0.0, 0.0, 0.0, 0.0, &img);
        c.draw_rgba(f32::NAN, 0.0, 4.0, 4.0, &img);
    }

    #[test]
    fn bounds_collect_per_frame_and_reject_degenerate_boxes() {
        let mut c = Canvas::new(10, 10, &font_bytes()).unwrap();
        c.note_bounds("fps", 1.0, 2.0, 30.0, 12.0);
        c.note_bounds("cps", 4.0, 4.0, 0.0, 12.0); // zero width: ignored
        c.note_bounds("clock", f32::NAN, 0.0, 10.0, 10.0); // non-finite: ignored
        assert_eq!(c.bounds().len(), 1);
        assert_eq!(c.bounds()[0].id, "fps");
        assert!(c.bounds()[0].contains(20.0, 8.0));
        assert!(!c.bounds()[0].contains(40.0, 8.0));
        c.clear();
        assert!(c.bounds().is_empty(), "bounds belong to one frame");
    }
}
