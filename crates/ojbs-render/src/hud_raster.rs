//! Software HUD rasterizer: an RGBA8 canvas that draws Lunar-style HUD
//! elements without a JVM.
//!
//! Colours cross this API as Minecraft ARGB ints (`0xAARRGGBB`), the same
//! convention as [`crate::font`] and Lunar's own `ColorOption` values; the
//! canvas stores straight-alpha RGBA8. Blending is the fixed-function GUI
//! blend Lunar uses, `SRC_ALPHA / ONE_MINUS_SRC_ALPHA`, on the colour channels;
//! the alpha channel accumulates coverage with `ONE / ONE_MINUS_SRC_ALPHA`,
//! because a software canvas has to keep track of opacity where a screen does
//! not. See [`blend`].
//!
//! Coordinates are GUI-space pixels - the space
//! [`ojbs_core::hud_layout`] resolves elements into - and the framebuffer is
//! the screen at that scale. Coverage is binary at pixel centres (no
//! antialiasing), matching 1.8.9's nearest-neighbour GUI rendering.
//!
//! The module is split by concern:
//!
//! - [`HudRaster`] - framebuffer, blending, rects, the rounded panel path,
//!   text quads, texture blits and the raw/BMP dump helpers.
//! - [`HudFrameState`] - the game data one frame renders from.
//! - [`HudConfig`] / [`HudElementConfig`] - per-element Lunar defaults, read
//!   from `research/data/lunar-hud-defaults.json` ([`HudConfig::from_lunar_defaults_json`]).
//! - [`render_hud`] / [`render_element`] - layout through
//!   [`ojbs_core::hud_layout`] and drawing for the supported element set.

use std::collections::BTreeMap;
use std::io;
use std::path::Path;

use ojbs_core::hud_layout::{
    resolve_element, rounded_rect_path, text_x, CornerClip, ElementLayout, HudAnchor,
    HudElementSpec, HudLayoutConfig, QuarterDisc, Rect, RoundedRectPath, TextAlign,
    BACKGROUND_PADDING, CORNER_RADIUS, TEXT_INSET,
};
use serde_json::Value;

use crate::font::{
    italic_offset, multiply_alpha, ChromaMode, ChromaStyle, FontRenderer, Glyph, QuadKind,
    TextStyle, FONT_HEIGHT,
};
use crate::image::RgbaImage;

/// Lunar's default panel fill (`TypedHudRenderer`, `0x6F000000`).
pub const DEFAULT_BACKGROUND_COLOUR: u32 = 0x6F00_0000;
/// Lunar's default panel border (`TypedHudRenderer`, `0x9F000000`).
pub const DEFAULT_BORDER_COLOUR: u32 = 0x9F00_0000;
/// Lunar's default text colour (`-1`, white).
pub const DEFAULT_TEXT_COLOUR: u32 = 0xFFFF_FFFF;
/// Framework text-shadow default (`TypedHudRenderer.method17` family).
pub const DEFAULT_TEXT_SHADOW: bool = true;

/// FNV-1a 64-bit offset basis.
pub const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
/// FNV-1a 64-bit prime.
pub const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;

/// FNV-1a 64-bit over `bytes`: `h = (h ^ byte) * prime`, starting at
/// [`FNV_OFFSET_BASIS`]. Used for the golden full-frame hash.
pub fn fnv1a64(bytes: &[u8]) -> u64 {
    let mut hash = FNV_OFFSET_BASIS;
    for &byte in bytes {
        hash ^= byte as u64;
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

/// ARGB int to RGBA bytes.
pub fn argb_to_rgba(argb: u32) -> [u8; 4] {
    [
        ((argb >> 16) & 0xFF) as u8,
        ((argb >> 8) & 0xFF) as u8,
        (argb & 0xFF) as u8,
        ((argb >> 24) & 0xFF) as u8,
    ]
}

/// RGBA bytes to an ARGB int.
pub fn rgba_to_argb(rgba: [u8; 4]) -> u32 {
    (rgba[3] as u32) << 24 | (rgba[0] as u32) << 16 | (rgba[1] as u32) << 8 | rgba[2] as u32
}

/// One `SRC_ALPHA / ONE_MINUS_SRC_ALPHA` composite of `src` over `dst`.
///
/// Colour channels are `src * a + dst * (1 - a)` with `a = src.alpha / 255`,
/// rounded to nearest. The alpha channel is `a + dst.alpha * (1 - a)` - the
/// `ONE / ONE_MINUS_SRC_ALPHA` factor a 2D canvas needs to accumulate
/// coverage; a screen has no alpha channel to blend, so this is the canvas
/// half of the rule, not a claim about Lunar's framebuffer.
pub fn blend(dst: [u8; 4], src: [u8; 4]) -> [u8; 4] {
    let sa = src[3] as u32;
    if sa == 0 {
        return dst;
    }
    if sa == 255 {
        return src;
    }
    let inv = 255 - sa;
    let mix = |s: u8, d: u8| ((s as u32 * sa + d as u32 * inv + 127) / 255) as u8;
    let alpha = sa + (dst[3] as u32 * inv + 127) / 255;
    [
        mix(src[0], dst[0]),
        mix(src[1], dst[1]),
        mix(src[2], dst[2]),
        alpha.min(255) as u8,
    ]
}

/// One recorded draw op, emitted by a [`HudRaster`] for the parity harness: the same
/// shape the Java recording stubs dump. Positions are GUI/display pixels.
#[derive(Debug, Clone, PartialEq)]
pub enum HudOp {
    /// A flat filled rectangle.
    Rect {
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        argb: u32,
    },
    /// A rounded panel fill (Java emits its three flat rects + four discs as triangles).
    RoundedRect {
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        radius: f32,
        argb: u32,
    },
    /// A rounded panel outline ring.
    Stroke {
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        radius: f32,
        thickness: f32,
        argb: u32,
    },
    /// A text run.
    Text {
        x: f32,
        y: f32,
        argb: u32,
        text: String,
        shadow: bool,
        scale: f32,
    },
    /// A filled triangle (used when replaying Java's batched panel/disc stream).
    Triangle {
        ax: f32,
        ay: f32,
        bx: f32,
        by: f32,
        cx: f32,
        cy: f32,
        argb: u32,
    },
}

/// An RGBA8 canvas with a 1.8.9 text renderer attached.
#[derive(Debug, Clone)]
pub struct HudRaster {
    image: RgbaImage,
    font: FontRenderer,
    time: f64,
    ops: Vec<HudOp>,
}

impl HudRaster {
    /// A transparent canvas `width x height` drawing with `font`.
    pub fn new(width: u32, height: u32, font: FontRenderer) -> Self {
        let len = width as usize * height as usize * 4;
        HudRaster {
            image: RgbaImage {
                width,
                height,
                pixels: vec![0; len],
            },
            font,
            time: 0.0,
            ops: Vec::new(),
        }
    }

    /// A canvas whose text renderer is built from a TTF.
    pub fn from_ttf(
        width: u32,
        height: u32,
        ttf: &[u8],
    ) -> Result<Self, crate::font::FontError> {
        Ok(Self::new(width, height, FontRenderer::from_ttf(ttf)?))
    }

    /// The draw ops recorded so far, in submission order.
    pub fn ops(&self) -> &[HudOp] {
        &self.ops
    }

    /// Drop every recorded op without touching the framebuffer.
    pub fn clear_ops(&mut self) {
        self.ops.clear();
    }

    /// Record an op (the recording layer; no drawing side effect).
    pub fn record_op(&mut self, op: HudOp) {
        self.ops.push(op);
    }

    pub fn width(&self) -> u32 {
        self.image.width
    }

    pub fn height(&self) -> u32 {
        self.image.height
    }

    pub fn image(&self) -> &RgbaImage {
        &self.image
    }

    pub fn into_image(self) -> RgbaImage {
        self.image
    }

    pub fn font(&self) -> &FontRenderer {
        &self.font
    }

    pub fn font_mut(&mut self) -> &mut FontRenderer {
        &mut self.font
    }

    /// The chroma clock in seconds.
    pub fn time(&self) -> f64 {
        self.time
    }

    pub fn set_time(&mut self, seconds: f64) {
        self.time = seconds;
        self.font.set_time(seconds);
    }

    /// Every pixel to `argb` (replacing, not blending).
    pub fn clear(&mut self, argb: u32) {
        let rgba = argb_to_rgba(argb);
        for pixel in self.image.pixels.chunks_exact_mut(4) {
            pixel.copy_from_slice(&rgba);
        }
    }

    /// Count of pixels with non-zero alpha.
    pub fn filled_pixels(&self) -> usize {
        self.image
            .pixels
            .chunks_exact(4)
            .filter(|px| px[3] != 0)
            .count()
    }

    /// FNV-1a 64 over the RGBA bytes of the whole canvas.
    pub fn pixel_hash(&self) -> u64 {
        fnv1a64(&self.image.pixels)
    }

    fn put_rgba(&mut self, x: i32, y: i32, rgba: [u8; 4]) {
        if x < 0 || y < 0 {
            return;
        }
        let (x, y) = (x as u32, y as u32);
        if x >= self.image.width || y >= self.image.height {
            return;
        }
        let index = (y as usize * self.image.width as usize + x as usize) * 4;
        if let Some(pixel) = self.image.pixels.get_mut(index..index + 4) {
            let blended = blend([pixel[0], pixel[1], pixel[2], pixel[3]], rgba);
            pixel.copy_from_slice(&blended);
        }
    }

    fn put_argb(&mut self, x: i32, y: i32, argb: u32) {
        self.put_rgba(x, y, argb_to_rgba(argb));
    }

    /// Integer pixel bounds a rect can touch, clamped to the canvas.
    fn clamped_bounds(&self, rect: Rect) -> (i32, i32, i32, i32) {
        let x0 = rect.x.floor().max(0.0) as i32;
        let y0 = rect.y.floor().max(0.0) as i32;
        let x1 = ((rect.x + rect.w).ceil() as i32).min(self.image.width as i32);
        let y1 = ((rect.y + rect.h).ceil() as i32).min(self.image.height as i32);
        (x0.min(x1).max(0), y0.min(y1).max(0), x1.max(0), y1.max(0))
    }

    /// Fill `rect` with `argb`, blending over what is there. Pixels whose
    /// centre is inside the half-open rect `[x, x + w) x [y, y + h)` are
    /// covered; anything outside the canvas is clipped.
    pub fn fill_rect(&mut self, rect: Rect, argb: u32) {
        if rect.is_empty() {
            return;
        }
        self.ops.push(HudOp::Rect {
            x: rect.x,
            y: rect.y,
            w: rect.w,
            h: rect.h,
            argb,
        });
        let (x0, y0, x1, y1) = self.clamped_bounds(rect);
        for py in y0..y1 {
            let cy = py as f32 + 0.5;
            if cy < rect.y || cy >= rect.bottom() {
                continue;
            }
            for px in x0..x1 {
                let cx = px as f32 + 0.5;
                if cx >= rect.x && cx < rect.right() {
                    self.put_argb(px, py, argb);
                }
            }
        }
    }

    fn fill_path(
        &mut self,
        path: &RoundedRectPath,
        bounds: Rect,
        argb: u32,
        cut: Option<&RoundedRectPath>,
    ) {
        if bounds.is_empty() {
            return;
        }
        let (x0, y0, x1, y1) = self.clamped_bounds(bounds);
        for py in y0..y1 {
            let cy = py as f32 + 0.5;
            for px in x0..x1 {
                let cx = px as f32 + 0.5;
                if path_contains(path, cx, cy)
                    && !cut.is_some_and(|inner| path_contains(inner, cx, cy))
                {
                    self.put_argb(px, py, argb);
                }
            }
        }
    }

    /// Fill a rounded panel built from
    /// [`ojbs_core::hud_layout::geometry::rounded_rect_path`].
    ///
    /// The path's three flat rectangles cover the panel body; its quarter
    /// discs define the corners. A pixel covered by a quad is still rejected
    /// when it lies in a corner's square but outside that corner's arc, which
    /// is what rounds the corner. A clipped side emits no disc, so it stays
    /// square - exactly the occlusion semantics [`CornerClip`] documents.
    pub fn fill_rounded_rect(&mut self, rect: Rect, radius: f32, argb: u32, clip: CornerClip) {
        self.ops.push(HudOp::RoundedRect {
            x: rect.x,
            y: rect.y,
            w: rect.w,
            h: rect.h,
            radius,
            argb,
        });
        let path = rounded_rect_path(rect, radius, clip);
        self.fill_path(&path, rect, argb, None);
    }

    /// Draw a rounded-rect outline `thickness` px wide: the ring between the
    /// outer path and the same path inset by `thickness`.
    pub fn stroke_rounded_rect(
        &mut self,
        rect: Rect,
        radius: f32,
        thickness: f32,
        argb: u32,
        clip: CornerClip,
    ) {
        if rect.is_empty() {
            return;
        }
        self.ops.push(HudOp::Stroke {
            x: rect.x,
            y: rect.y,
            w: rect.w,
            h: rect.h,
            radius,
            thickness,
            argb,
        });
        let thickness = thickness.max(0.0);
        if thickness <= 0.0 {
            self.fill_rounded_rect(rect, radius, argb, clip);
            return;
        }
        let outer = rounded_rect_path(rect, radius, clip);
        let inner_rect = Rect::new(
            rect.x + thickness,
            rect.y + thickness,
            (rect.w - thickness * 2.0).max(0.0),
            (rect.h - thickness * 2.0).max(0.0),
        );
        let inner = rounded_rect_path(inner_rect, (radius - thickness).max(0.0), clip);
        self.fill_path(&outer, rect, argb, Some(&inner));
    }

    /// Width of `text` at the font's 1x metrics, formatting codes included.
    pub fn text_width(&self, text: &str) -> i32 {
        self.font.string_width(text)
    }

    /// Draw `text` at `(x, y)` (the top-left of the line), with `scale`
    /// applied to every glyph, shadow and underline. Returns the advance in
    /// screen pixels.
    ///
    /// The text is laid out at 1x by [`FontRenderer::draw_string_styled`]
    /// (so `§` codes, shadow, style and chroma all follow the font module's
    /// rules) and each emitted quad is then mapped through
    /// `origin + (quad - pen) * scale`.
    pub fn draw_text(
        &mut self,
        x: f32,
        y: f32,
        text: &str,
        style: TextStyle,
        scale: f32,
    ) -> i32 {
        if text.is_empty() {
            return 0;
        }
        self.ops.push(HudOp::Text {
            x,
            y,
            argb: style.colour,
            text: text.to_string(),
            shadow: style.shadow,
            scale,
        });
        let scale = if scale.is_finite() && scale > 0.0 {
            scale
        } else {
            1.0
        };
        let pen_x = x.round() as i32;
        let pen_y = y.round() as i32;
        let draw = self.font.draw_string_styled(text, pen_x, pen_y, style);
        for quad in &draw.quads {
            let rel_x = (quad.x - pen_x) as f32;
            let rel_y = (quad.y - pen_y) as f32;
            match quad.kind {
                QuadKind::Glyph => {
                    let Some(glyph) = quad.glyph else { continue };
                    let gx = x + (rel_x + glyph.offset_x as f32) * scale;
                    let gy = y + (rel_y + glyph.offset_y as f32) * scale;
                    self.blit_glyph(&glyph, quad.colour, gx, gy, scale, quad.italic);
                    if quad.bold {
                        // 1.8.9 draws bold twice, the second copy one font
                        // pixel right; the advance already includes it.
                        self.blit_glyph(&glyph, quad.colour, gx + scale, gy, scale, quad.italic);
                    }
                }
                QuadKind::Underline | QuadKind::Strike => {
                    self.fill_rect(
                        Rect::new(
                            x + rel_x * scale,
                            y + rel_y * scale,
                            quad.width as f32 * scale,
                            (quad.height as f32 * scale).max(1.0),
                        ),
                        quad.colour,
                    );
                }
            }
        }
        (draw.width as f32 * scale).round() as i32
    }

    fn blit_glyph(
        &mut self,
        glyph: &Glyph,
        colour: u32,
        x: f32,
        y: f32,
        scale: f32,
        italic: bool,
    ) {
        if glyph.width == 0 || glyph.height == 0 {
            return;
        }
        let w = glyph.width as f32;
        let h = glyph.height as f32;
        let px0 = x.floor().max(0.0) as i32;
        let py0 = y.floor().max(0.0) as i32;
        let px1 = ((x + w * scale).ceil() as i32).min(self.image.width as i32);
        let py1 = ((y + h * scale).ceil() as i32).min(self.image.height as i32);
        if px1 <= px0 || py1 <= py0 {
            return;
        }
        for py in py0..py1 {
            // Nearest-neighbour source row; the atlas is the same bitmap the
            // GL path samples with GL_NEAREST.
            let sy = (((py as f32 + 0.5) - y) / scale).floor() as i32;
            if sy < 0 || sy >= glyph.height as i32 {
                continue;
            }
            let shear = if italic {
                italic_offset(sy as u32, glyph.height as u32)
            } else {
                0
            };
            for px in px0..px1 {
                let sx = (((px as f32 + 0.5) - x) / scale).floor() as i32 - shear;
                if sx < 0 || sx >= glyph.width as i32 {
                    continue;
                }
                let alpha = self
                    .font
                    .atlas()
                    .pixel(glyph.atlas_x as u32 + sx as u32, glyph.atlas_y as u32 + sy as u32)
                    .unwrap_or(0);
                if alpha != 0 {
                    self.put_argb(px, py, multiply_alpha(colour, alpha));
                }
            }
        }
    }

    /// Alpha-blit `src` with its top-left at `(x, y)`, clipping to the canvas.
    pub fn blit(&mut self, x: i32, y: i32, src: &RgbaImage) {
        for row in 0..src.height {
            for col in 0..src.width {
                let Some(px) = src.pixel(col, row) else { continue };
                if px[3] == 0 {
                    continue;
                }
                self.put_rgba(x + col as i32, y + row as i32, px);
            }
        }
    }

    /// Fill a triangle `(a, b, c)` at pixel centres, used by the parity replayer to
    /// reconstruct Java's batched panel/disc triangle stream.
    pub fn fill_triangle(&mut self, a: (f32, f32), b: (f32, f32), c: (f32, f32), argb: u32) {
        let min_x = a.0.min(b.0).min(c.0).floor() as i32;
        let max_x = a.0.max(b.0).max(c.0).ceil() as i32;
        let min_y = a.1.min(b.1).min(c.1).floor() as i32;
        let max_y = a.1.max(b.1).max(c.1).ceil() as i32;
        for py in min_y..=max_y {
            for px in min_x..=max_x {
                if point_in_triangle((px as f32 + 0.5, py as f32 + 0.5), a, b, c) {
                    self.put_argb(px, py, argb);
                }
            }
        }
    }

    /// Raw RGBA bytes, row-major top-down.
    pub fn to_rgba_bytes(&self) -> &[u8] {
        &self.image.pixels
    }

    /// A 32-bit BI_RGB BMP of the canvas, rows bottom-up, pixels BGRA.
    pub fn to_bmp_bytes(&self) -> Vec<u8> {
        let width = self.image.width;
        let height = self.image.height;
        let row_bytes = width as u32 * 4;
        let pixel_bytes = row_bytes * height;
        let file_size = 14 + 40 + pixel_bytes;
        let mut out = Vec::with_capacity(file_size as usize);
        out.extend_from_slice(b"BM");
        out.extend_from_slice(&file_size.to_le_bytes());
        out.extend_from_slice(&[0u8; 4]);
        out.extend_from_slice(&(14u32 + 40).to_le_bytes());
        out.extend_from_slice(&40u32.to_le_bytes()); // BITMAPINFOHEADER
        out.extend_from_slice(&(width as i32).to_le_bytes());
        out.extend_from_slice(&(height as i32).to_le_bytes());
        out.extend_from_slice(&1u16.to_le_bytes()); // planes
        out.extend_from_slice(&32u16.to_le_bytes()); // bits per pixel
        out.extend_from_slice(&0u32.to_le_bytes()); // BI_RGB
        out.extend_from_slice(&pixel_bytes.to_le_bytes());
        out.extend_from_slice(&2835i32.to_le_bytes()); // ~72 DPI
        out.extend_from_slice(&2835i32.to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes());
        for row in (0..height).rev() {
            for col in 0..width {
                let px = self.image.pixel(col, row).unwrap_or([0; 4]);
                out.extend_from_slice(&[px[2], px[1], px[0], px[3]]);
            }
        }
        out
    }

    /// Write a BMP of the canvas.
    pub fn write_bmp(&self, path: impl AsRef<Path>) -> io::Result<()> {
        std::fs::write(path, self.to_bmp_bytes())
    }

    /// Write raw RGBA bytes (no header).
    pub fn dump_raw(&self, path: impl AsRef<Path>) -> io::Result<()> {
        std::fs::write(path, &self.image.pixels)
    }
}

/// `true` when the pixel centre lies in the rounded panel.
fn path_contains(path: &RoundedRectPath, px: f32, py: f32) -> bool {
    if !path
        .quads
        .iter()
        .any(|quad| !quad.is_empty() && quad.contains(px, py))
    {
        return false;
    }
    // The flat quads cover the whole panel; the discs carve the corners. A
    // pixel in a corner's square must also be inside that corner's fan.
    for corner in &path.corners {
        if corner_square_contains(corner, px, py) && !corner_disc_contains(corner, px, py) {
            return false;
        }
    }
    true
}

fn corner_square_contains(corner: &QuarterDisc, px: f32, py: f32) -> bool {
    let dx = px - corner.center.0;
    let dy = py - corner.center.1;
    dx * corner.sign.0 as f32 >= 0.0
        && dy * corner.sign.1 as f32 >= 0.0
        && dx.abs() <= corner.radius
        && dy.abs() <= corner.radius
}

fn corner_disc_contains(corner: &QuarterDisc, px: f32, py: f32) -> bool {
    corner
        .points
        .windows(2)
        .any(|pair| point_in_triangle((px, py), corner.center, pair[0], pair[1]))
}

fn point_in_triangle(p: (f32, f32), a: (f32, f32), b: (f32, f32), c: (f32, f32)) -> bool {
    let cross = |p1: (f32, f32), p2: (f32, f32), p3: (f32, f32)| {
        (p2.0 - p1.0) * (p3.1 - p1.1) - (p2.1 - p1.1) * (p3.0 - p1.0)
    };
    let d1 = cross(a, b, p);
    let d2 = cross(b, c, p);
    let d3 = cross(c, a, p);
    let has_neg = d1 < 0.0 || d2 < 0.0 || d3 < 0.0;
    let has_pos = d1 > 0.0 || d2 > 0.0 || d3 > 0.0;
    !(has_neg && has_pos)
}

// ---- frame state -----------------------------------------------------------------------

/// One armour slot line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArmourSlot {
    pub name: String,
    /// Remaining durability, when the game knows it.
    pub durability: Option<u32>,
}

impl ArmourSlot {
    pub fn new(name: impl Into<String>, durability: Option<u32>) -> Self {
        ArmourSlot {
            name: name.into(),
            durability,
        }
    }

    pub fn label(&self) -> String {
        match self.durability {
            Some(durability) => format!("{} {}", self.name, durability),
            None => self.name.clone(),
        }
    }
}

/// One active potion effect.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PotionEffect {
    pub name: String,
    /// Zero-based like the game's amplifier (0 = level I).
    pub amplifier: u32,
    pub duration_secs: u32,
    /// Full duration when the effect was applied, for the timer bar. `None`
    /// draws a full bar (the remaining time is all the state knows).
    pub total_secs: Option<u32>,
    pub colour: u32,
}

impl PotionEffect {
    pub fn new(name: impl Into<String>, amplifier: u32, duration_secs: u32) -> Self {
        PotionEffect {
            name: name.into(),
            amplifier,
            duration_secs,
            total_secs: None,
            colour: DEFAULT_TEXT_COLOUR,
        }
    }

    pub fn with_colour(mut self, colour: u32) -> Self {
        self.colour = colour;
        self
    }

    pub fn with_total(mut self, total_secs: u32) -> Self {
        self.total_secs = Some(total_secs);
        self
    }

    /// Remaining fraction in `0..=1` for the timer bar.
    pub fn progress(&self) -> f32 {
        match self.total_secs {
            Some(total) if total > 0 => (self.duration_secs.min(total) as f32) / total as f32,
            _ => 1.0,
        }
    }

    /// `"Speed II 1:30"`.
    pub fn label(&self) -> String {
        format!(
            "{} {} {}",
            self.name,
            roman(self.amplifier + 1),
            clock(self.duration_secs)
        )
    }
}

/// One row of the team view (tab-list style).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TeamRow {
    pub name: String,
    pub colour: u32,
    pub ping: Option<i32>,
    /// Distance to the teammate in blocks, when the server sends it.
    pub distance: Option<u32>,
    /// Health in half-hearts, when the server sends it.
    pub health: Option<u32>,
}

impl TeamRow {
    pub fn new(name: impl Into<String>, colour: u32) -> Self {
        TeamRow {
            name: name.into(),
            colour,
            ping: None,
            distance: None,
            health: None,
        }
    }

    pub fn with_ping(mut self, ping: i32) -> Self {
        self.ping = Some(ping);
        self
    }

    pub fn with_distance(mut self, blocks: u32) -> Self {
        self.distance = Some(blocks);
        self
    }

    pub fn with_health(mut self, health: u32) -> Self {
        self.health = Some(health);
        self
    }

    pub fn label(&self) -> String {
        let mut label = match self.ping {
            Some(ping) => format!("{} {}ms", self.name, ping),
            None => self.name.clone(),
        };
        if let Some(distance) = self.distance {
            label.push_str(&format!(" {distance}m"));
        }
        if let Some(health) = self.health {
            label.push_str(&format!(" {health}hp"));
        }
        label
    }
}

/// One boss bar: name, progress and fill colour.
#[derive(Debug, Clone, PartialEq)]
pub struct BossBar {
    pub name: String,
    /// Remaining fraction, clamped to `0..=1` at draw time.
    pub progress: f32,
    pub colour: u32,
}

impl BossBar {
    pub fn new(name: impl Into<String>, progress: f32, colour: u32) -> Self {
        BossBar {
            name: name.into(),
            progress,
            colour,
        }
    }
}

/// One waypoint row: name, distance in blocks and its team colour.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Waypoint {
    pub name: String,
    pub distance: u32,
    pub colour: u32,
}

impl Waypoint {
    pub fn new(name: impl Into<String>, distance: u32, colour: u32) -> Self {
        Waypoint {
            name: name.into(),
            distance,
            colour,
        }
    }

    pub fn label(&self) -> String {
        format!("{} {}m", self.name, self.distance)
    }
}

/// One keystroke box: a label and whether the key is held.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Keystroke {
    pub label: String,
    pub pressed: bool,
}

impl Keystroke {
    pub fn new(label: impl Into<String>, pressed: bool) -> Self {
        Keystroke {
            label: label.into(),
            pressed,
        }
    }
}

/// One nametag roster entry: a player's name, distance and optional health.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Nametag {
    pub name: String,
    /// Distance to the player in blocks.
    pub distance: u32,
    /// Health in half-hearts, when the server sends it.
    pub health: Option<u32>,
    pub colour: u32,
}

impl Nametag {
    pub fn new(name: impl Into<String>, distance: u32, colour: u32) -> Self {
        Nametag {
            name: name.into(),
            distance,
            health: None,
            colour,
        }
    }

    pub fn with_health(mut self, health: u32) -> Self {
        self.health = Some(health);
        self
    }

    /// `"Steve 12m"` or `"Steve 12m 18hp"`.
    pub fn label(&self) -> String {
        match self.health {
            Some(health) => format!("{} {}m {}hp", self.name, self.distance, health),
            None => format!("{} {}m", self.name, self.distance),
        }
    }
}

/// One world marker: a name, its compass bearing and distance.
#[derive(Debug, Clone, PartialEq)]
pub struct Marker {
    pub name: String,
    /// Compass bearing in degrees, `0 = north`, clockwise.
    pub bearing: f32,
    pub distance: u32,
    pub colour: u32,
}

impl Marker {
    pub fn new(name: impl Into<String>, bearing: f32, distance: u32, colour: u32) -> Self {
        Marker {
            name: name.into(),
            bearing,
            distance,
            colour,
        }
    }

    /// `"NE Spawn 42m"`.
    pub fn label(&self) -> String {
        format!(
            "{} {} {}m",
            bearing_label(self.bearing),
            self.name,
            self.distance
        )
    }
}

/// One dot on the locator bar: a name, its bearing relative to the player's
/// view (`0 = ahead`, `+90 = right`) and its dot colour.
#[derive(Debug, Clone, PartialEq)]
pub struct Locator {
    pub name: String,
    pub bearing: f32,
    pub colour: u32,
}

impl Locator {
    pub fn new(name: impl Into<String>, bearing: f32, colour: u32) -> Self {
        Locator {
            name: name.into(),
            bearing,
            colour,
        }
    }
}

/// Jump timing readout: the measured jump delay and the ideal window centre.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct JumpTiming {
    pub actual_ms: u32,
    pub ideal_ms: u32,
}

impl JumpTiming {
    pub fn new(actual_ms: u32, ideal_ms: u32) -> Self {
        JumpTiming { actual_ms, ideal_ms }
    }
}

/// One audio-subtitle row: the sound's caption and its compass bearing.
#[derive(Debug, Clone, PartialEq)]
pub struct Subtitle {
    pub text: String,
    /// Compass bearing in degrees, `0 = north`, clockwise.
    pub bearing: f32,
}

impl Subtitle {
    pub fn new(text: impl Into<String>, bearing: f32) -> Self {
        Subtitle {
            text: text.into(),
            bearing,
        }
    }

    /// `"N Creeper hisses"`.
    pub fn label(&self) -> String {
        format!("{} {}", bearing_label(self.bearing), self.text)
    }
}

/// One inventory cell: what is in it, how many, and whether it is highlighted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemSlot {
    pub name: String,
    pub count: u32,
    pub highlighted: bool,
}

impl ItemSlot {
    pub fn new(name: impl Into<String>, count: u32) -> Self {
        ItemSlot {
            name: name.into(),
            count,
            highlighted: false,
        }
    }

    pub fn highlighted(mut self) -> Self {
        self.highlighted = true;
        self
    }
}

/// One entity dot on the minimap, in blocks relative to the player.
#[derive(Debug, Clone, PartialEq)]
pub struct MapMarker {
    pub x: f32,
    pub z: f32,
    pub colour: u32,
}

impl MapMarker {
    pub fn new(x: f32, z: f32, colour: u32) -> Self {
        MapMarker { x, z, colour }
    }
}

/// What the crosshair is on, for the WAILA panel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WailaInfo {
    pub block: String,
    pub coords: (i32, i32, i32),
    pub tool: String,
    /// Ticks to break with the held tool, `0` when unknown.
    pub break_ticks: u32,
    /// Block light level, `0..=15`.
    pub light: u8,
}

impl WailaInfo {
    pub fn new(block: impl Into<String>, coords: (i32, i32, i32)) -> Self {
        WailaInfo {
            block: block.into(),
            coords,
            tool: String::new(),
            break_ticks: 0,
            light: 0,
        }
    }

    pub fn with_tool(mut self, tool: impl Into<String>) -> Self {
        self.tool = tool.into();
        self
    }

    pub fn with_break_ticks(mut self, ticks: u32) -> Self {
        self.break_ticks = ticks;
        self
    }

    pub fn with_light(mut self, light: u8) -> Self {
        self.light = light.min(15);
        self
    }
}

/// The PvP info panel's numbers: health, melee and projectile damage.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct PvpStats {
    pub health: f32,
    pub max_health: f32,
    pub melee: f32,
    pub projectile: f32,
}

impl PvpStats {
    pub fn new(health: f32, max_health: f32, melee: f32, projectile: f32) -> Self {
        PvpStats {
            health,
            max_health,
            melee,
            projectile,
        }
    }
}

/// One combat cooldown: name, remaining time and full duration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cooldown {
    pub name: String,
    pub remaining_ms: u32,
    pub total_ms: u32,
    pub colour: u32,
}

impl Cooldown {
    pub fn new(name: impl Into<String>, remaining_ms: u32, total_ms: u32) -> Self {
        Cooldown {
            name: name.into(),
            remaining_ms,
            total_ms,
            colour: DEFAULT_TEXT_COLOUR,
        }
    }

    pub fn with_colour(mut self, colour: u32) -> Self {
        self.colour = colour;
        self
    }

    /// Remaining fraction in `0..=1`.
    pub fn progress(&self) -> f32 {
        if self.total_ms == 0 {
            return 1.0;
        }
        (self.remaining_ms.min(self.total_ms) as f32) / self.total_ms as f32
    }

    /// `"1.5s"`.
    pub fn remaining_label(&self) -> String {
        format!("{:.1}s", self.remaining_ms as f32 / 1000.0)
    }
}

/// A tooltip preview: title line plus lore lines.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TooltipPreview {
    pub title: String,
    pub lines: Vec<String>,
}

impl TooltipPreview {
    pub fn new(title: impl Into<String>) -> Self {
        TooltipPreview {
            title: title.into(),
            lines: Vec::new(),
        }
    }

    pub fn with_lines(mut self, lines: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.lines = lines.into_iter().map(Into::into).collect();
        self
    }
}

/// The game data one HUD frame renders from. Defaults are an empty world.
#[derive(Debug, Clone, PartialEq)]
pub struct HudFrameState {
    pub fps: i32,
    pub cps: i32,
    /// Feet position in world blocks.
    pub coords: (f64, f64, f64),
    /// Minecraft yaw in degrees (0 = south, 90 = west, 180 = north, 270 = east).
    pub yaw: f32,
    pub pitch: f32,
    pub ping: i32,
    pub armour: Vec<ArmourSlot>,
    pub potions: Vec<PotionEffect>,
    pub scoreboard_title: String,
    pub scoreboard_lines: Vec<String>,
    pub team_rows: Vec<TeamRow>,
    pub chat_lines: Vec<String>,
    pub boss_bar: Option<BossBar>,
    pub action_bar: String,
    pub title: String,
    pub subtitle: String,
    pub tab_header: String,
    pub tab_footer: String,
    pub tab_rows: Vec<TeamRow>,
    pub waypoints: Vec<Waypoint>,
    pub keystrokes: Vec<Keystroke>,
    pub combo: u32,
    pub reach: f32,
    pub playtime_secs: u64,
    pub memory_used_mb: u32,
    pub day: u32,
    pub server_address: String,
    /// Seconds since midnight for the clock element.
    pub clock_secs: u32,
    /// Remaining hurt-camera ticks.
    pub hurt_ticks: u32,
    /// Hurt-camera shake intensity, `0..=1`.
    pub hurt_intensity: f32,
    /// Dropped items the item-physics mod is animating.
    pub dropped_items: u32,
    /// Rain strength, `0..=1`.
    pub weather_rain: f32,
    /// Thunder strength, `0..=1`.
    pub weather_thunder: f32,
    pub nametags: Vec<Nametag>,
    pub markers: Vec<Marker>,
    pub locators: Vec<Locator>,
    /// Rows of the Hypixel Bedwars family (team display, timers, upgrades).
    pub bedwars_rows: Vec<String>,
    /// Rows of the SkyBlock family (angle, speed, skill trackers, ...).
    pub skyblock_rows: Vec<String>,
    /// Knockback distance per hit, oldest first.
    pub knockback_samples: Vec<f32>,
    pub jump_timing: Option<JumpTiming>,
    pub totems: u32,
    pub sticky_notes: Vec<String>,
    pub subtitles: Vec<Subtitle>,
    pub replay_recording: bool,
    pub replay_secs: u64,
    /// Items shown by the inventory elements.
    pub inventory_items: Vec<ItemSlot>,
    pub minimap_entities: Vec<MapMarker>,
    pub biome: String,
    pub waila: Option<WailaInfo>,
    pub pvp: PvpStats,
    pub stopwatch_ms: u64,
    pub stopwatch_running: bool,
    pub fov: f32,
    pub cooldowns: Vec<Cooldown>,
    /// Tracked item counts, `(name, count)`.
    pub item_counts: Vec<(String, u32)>,
    pub saturation: f32,
    /// Player velocity in blocks per second.
    pub velocity: (f64, f64, f64),
    pub tooltip: Option<TooltipPreview>,
    pub cosmetics_debug: Vec<String>,
}

impl Default for HudFrameState {
    fn default() -> Self {
        HudFrameState {
            fps: 0,
            cps: 0,
            coords: (0.0, 0.0, 0.0),
            yaw: 0.0,
            pitch: 0.0,
            ping: 0,
            armour: Vec::new(),
            potions: Vec::new(),
            scoreboard_title: String::new(),
            scoreboard_lines: Vec::new(),
            team_rows: Vec::new(),
            chat_lines: Vec::new(),
            boss_bar: None,
            action_bar: String::new(),
            title: String::new(),
            subtitle: String::new(),
            tab_header: String::new(),
            tab_footer: String::new(),
            tab_rows: Vec::new(),
            waypoints: Vec::new(),
            keystrokes: Vec::new(),
            combo: 0,
            reach: 0.0,
            playtime_secs: 0,
            memory_used_mb: 0,
            day: 0,
            server_address: String::new(),
            clock_secs: 0,
            hurt_ticks: 0,
            hurt_intensity: 0.0,
            dropped_items: 0,
            weather_rain: 0.0,
            weather_thunder: 0.0,
            nametags: Vec::new(),
            markers: Vec::new(),
            locators: Vec::new(),
            bedwars_rows: Vec::new(),
            skyblock_rows: Vec::new(),
            knockback_samples: Vec::new(),
            jump_timing: None,
            totems: 0,
            sticky_notes: Vec::new(),
            subtitles: Vec::new(),
            replay_recording: false,
            replay_secs: 0,
            inventory_items: Vec::new(),
            minimap_entities: Vec::new(),
            biome: String::new(),
            waila: None,
            pvp: PvpStats::default(),
            stopwatch_ms: 0,
            stopwatch_running: false,
            fov: 0.0,
            cooldowns: Vec::new(),
            item_counts: Vec::new(),
            saturation: 0.0,
            velocity: (0.0, 0.0, 0.0),
            tooltip: None,
            cosmetics_debug: Vec::new(),
        }
    }
}

/// Minecraft's eight-way compass name for a yaw.
pub fn cardinal_direction(yaw: f32) -> &'static str {
    let yaw = if yaw.is_finite() { yaw.rem_euclid(360.0) } else { 0.0 };
    match (((yaw + 22.5) / 45.0).floor() as i32) % 8 {
        0 => "S",
        1 => "SW",
        2 => "W",
        3 => "NW",
        4 => "N",
        5 => "NE",
        6 => "E",
        7 => "SE",
        _ => "S",
    }
}

/// Compass name for a bearing in degrees, `0 = north`, clockwise. Unlike
/// [`cardinal_direction`], which reads Minecraft's yaw (`0 = south`), this is
/// the natural marker/subtitle reading of a compass.
pub fn bearing_label(bearing: f32) -> &'static str {
    let bearing = if bearing.is_finite() {
        bearing.rem_euclid(360.0)
    } else {
        0.0
    };
    match (((bearing + 22.5) / 45.0).floor() as i32) % 8 {
        0 => "N",
        1 => "NE",
        2 => "E",
        3 => "SE",
        4 => "S",
        5 => "SW",
        6 => "W",
        7 => "NW",
        _ => "N",
    }
}

/// Roman numeral for a potion level (`1` -> `I`); `xN` past `V`.
pub fn roman(mut value: u32) -> String {
    if value == 0 {
        return "0".to_string();
    }
    if value > 10 {
        return format!("x{value}");
    }
    const TABLE: &[(u32, &str)] = &[
        (10, "X"),
        (9, "IX"),
        (5, "V"),
        (4, "IV"),
        (1, "I"),
    ];
    let mut out = String::new();
    for &(number, numeral) in TABLE {
        while value >= number {
            out.push_str(numeral);
            value -= number;
        }
    }
    out
}

/// `m:ss` for a duration in seconds.
pub fn clock(seconds: u32) -> String {
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

/// One rendered text line with its colour and alignment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HudLine {
    pub text: String,
    pub colour: u32,
    pub align: TextAlign,
}

impl HudLine {
    pub fn new(text: impl Into<String>, colour: u32, align: TextAlign) -> Self {
        HudLine {
            text: text.into(),
            colour,
            align,
        }
    }

    pub fn left(text: impl Into<String>) -> Self {
        Self::new(text, DEFAULT_TEXT_COLOUR, TextAlign::Left)
    }
}

// ---- elements and config ---------------------------------------------------------------

/// The HUD elements this rasterizer knows how to draw.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum HudElementKind {
    Watermark,
    Fps,
    Cps,
    Coordinates,
    Direction,
    Ping,
    PotionEffects,
    ArmourStatus,
    Scoreboard,
    TeamView,
    Chat,
    BossBar,
    ActionBar,
    Title,
    Crosshair,
    TabList,
    WaypointList,
    PotionTimers,
    Keystrokes,
    Combo,
    Reach,
    Playtime,
    Memory,
    DayCounter,
    ServerAddress,
    Clock,
    HurtCam,
    ItemPhysics,
    Cooldowns,
    WeatherChanger,
    ItemCounter,
    Saturation,
    PotionCounter,
    Momentum,
    Fov,
    InventoryMod,
    Nametag,
    TooltipPreview,
    PvpInfo,
    Stopwatch,
    Markers,
    LocatorBar,
    Minimap,
    Waila,
    AudioSubtitles,
    KnockbackGroundGraph,
    KnockbackJumpTiming,
    CosmeticsDebug,
    Bedwars,
    Skyblock,
    ReplayIndicator,
    Totem,
    StickyNotes,
    HotbarCustomizer,
    InventoryHud,
}

impl HudElementKind {
    pub const ALL: [HudElementKind; 55] = [
        HudElementKind::Watermark,
        HudElementKind::Fps,
        HudElementKind::Cps,
        HudElementKind::Coordinates,
        HudElementKind::Direction,
        HudElementKind::Ping,
        HudElementKind::PotionEffects,
        HudElementKind::ArmourStatus,
        HudElementKind::Scoreboard,
        HudElementKind::TeamView,
        HudElementKind::Chat,
        HudElementKind::BossBar,
        HudElementKind::ActionBar,
        HudElementKind::Title,
        HudElementKind::Crosshair,
        HudElementKind::TabList,
        HudElementKind::WaypointList,
        HudElementKind::PotionTimers,
        HudElementKind::Keystrokes,
        HudElementKind::Combo,
        HudElementKind::Reach,
        HudElementKind::Playtime,
        HudElementKind::Memory,
        HudElementKind::DayCounter,
        HudElementKind::ServerAddress,
        HudElementKind::Clock,
        HudElementKind::HurtCam,
        HudElementKind::ItemPhysics,
        HudElementKind::Cooldowns,
        HudElementKind::WeatherChanger,
        HudElementKind::ItemCounter,
        HudElementKind::Saturation,
        HudElementKind::PotionCounter,
        HudElementKind::Momentum,
        HudElementKind::Fov,
        HudElementKind::InventoryMod,
        HudElementKind::Nametag,
        HudElementKind::TooltipPreview,
        HudElementKind::PvpInfo,
        HudElementKind::Stopwatch,
        HudElementKind::Markers,
        HudElementKind::LocatorBar,
        HudElementKind::Minimap,
        HudElementKind::Waila,
        HudElementKind::AudioSubtitles,
        HudElementKind::KnockbackGroundGraph,
        HudElementKind::KnockbackJumpTiming,
        HudElementKind::CosmeticsDebug,
        HudElementKind::Bedwars,
        HudElementKind::Skyblock,
        HudElementKind::ReplayIndicator,
        HudElementKind::Totem,
        HudElementKind::StickyNotes,
        HudElementKind::HotbarCustomizer,
        HudElementKind::InventoryHud,
    ];

    /// Our stable id, used when the Lunar table has no row.
    pub const fn id(self) -> &'static str {
        match self {
            HudElementKind::Watermark => "WATERMARK",
            HudElementKind::Fps => "FPS",
            HudElementKind::Cps => "CPS",
            HudElementKind::Coordinates => "COORDINATES",
            HudElementKind::Direction => "DIRECTION_HUD",
            HudElementKind::Ping => "PING_HUD",
            HudElementKind::PotionEffects => "POTION_EFFECTS",
            HudElementKind::ArmourStatus => "ARMOR_STATUS",
            HudElementKind::Scoreboard => "SCOREBOARD",
            HudElementKind::TeamView => "TEAM_VIEW",
            HudElementKind::Chat => "CHAT",
            HudElementKind::BossBar => "BOSSBAR",
            HudElementKind::ActionBar => "ACTION_BAR",
            HudElementKind::Title => "TITLES",
            HudElementKind::Crosshair => "CROSSHAIR",
            HudElementKind::TabList => "TAB_LIST",
            HudElementKind::WaypointList => "WAYPOINT_LIST",
            HudElementKind::PotionTimers => "POTION_TIMERS",
            HudElementKind::Keystrokes => "KEYSTROKES",
            HudElementKind::Combo => "COMBO",
            HudElementKind::Reach => "REACH_DISPLAY",
            HudElementKind::Playtime => "PLAYTIME",
            HudElementKind::Memory => "MEMORY",
            HudElementKind::DayCounter => "DAY_COUNTER",
            HudElementKind::ServerAddress => "SERVER_ADDRESS",
            HudElementKind::Clock => "CLOCK",
            HudElementKind::HurtCam => "HURT_CAM",
            HudElementKind::ItemPhysics => "ITEM_PHYSICS",
            HudElementKind::Cooldowns => "COOLDOWNS",
            HudElementKind::WeatherChanger => "WEATHER_CHANGER",
            HudElementKind::ItemCounter => "ITEM_COUNTER",
            HudElementKind::Saturation => "SATURATION",
            HudElementKind::PotionCounter => "POTION_COUNTER",
            HudElementKind::Momentum => "MOMENTUM",
            HudElementKind::Fov => "FOV",
            HudElementKind::InventoryMod => "INVENTORY_MOD",
            HudElementKind::Nametag => "NAMETAG",
            HudElementKind::TooltipPreview => "TOOLTIP_PREVIEW",
            HudElementKind::PvpInfo => "PVP_INFO",
            HudElementKind::Stopwatch => "STOPWATCH",
            HudElementKind::Markers => "MARKERS",
            HudElementKind::LocatorBar => "LOCATOR_BAR",
            HudElementKind::Minimap => "MINIMAP",
            HudElementKind::Waila => "WAILA",
            HudElementKind::AudioSubtitles => "AUDIO_SUBTITLES",
            HudElementKind::KnockbackGroundGraph => "KNOCKBACK_GROUND_GRAPH",
            HudElementKind::KnockbackJumpTiming => "KNOCKBACK_JUMP_TIMING",
            HudElementKind::CosmeticsDebug => "COSMETICS_DEBUG_WAILA",
            HudElementKind::Bedwars => "HYPIXEL_BEDWARS",
            HudElementKind::Skyblock => "SKYBLOCK",
            HudElementKind::ReplayIndicator => "REPLAYMOD_RECORDING_INDICATOR_CHILD",
            HudElementKind::Totem => "TOTEM_ANIMATION_OVERLAY_CHILD",
            HudElementKind::StickyNotes => "STICKY_NOTES",
            HudElementKind::HotbarCustomizer => "HOTBAR_CUSTOMIZER",
            HudElementKind::InventoryHud => "INVENTORY_HUD",
        }
    }

    /// The row in `research/data/lunar-hud-defaults.json`, when the element
    /// has one. Watermark, team view and chat are not HUD-framework elements
    /// in that table, and Lunar models several others outside the HUD option
    /// table (crosshair, tab list, waypoints, potion timers, hurt cam, item
    /// physics, weather changer, nametags, markers, locator bar, FOV,
    /// inventory mod, stopwatch, tooltip preview, knockback jump timing,
    /// cosmetics debug, the SkyBlock family, sticky notes and the hotbar
    /// customizer), so those keep documented fallbacks.
    pub const fn lunar_id(self) -> Option<&'static str> {
        match self {
            HudElementKind::Watermark
            | HudElementKind::TeamView
            | HudElementKind::Chat
            | HudElementKind::Crosshair
            | HudElementKind::TabList
            | HudElementKind::WaypointList
            | HudElementKind::PotionTimers
            | HudElementKind::HurtCam
            | HudElementKind::ItemPhysics
            | HudElementKind::WeatherChanger
            | HudElementKind::Fov
            | HudElementKind::InventoryMod
            | HudElementKind::Nametag
            | HudElementKind::TooltipPreview
            | HudElementKind::Stopwatch
            | HudElementKind::Markers
            | HudElementKind::LocatorBar
            | HudElementKind::KnockbackJumpTiming
            | HudElementKind::CosmeticsDebug
            | HudElementKind::Skyblock
            | HudElementKind::StickyNotes
            | HudElementKind::HotbarCustomizer => None,
            HudElementKind::Fps => Some("FPS"),
            HudElementKind::Cps => Some("CPS"),
            HudElementKind::Coordinates => Some("COORDINATES"),
            HudElementKind::Direction => Some("DIRECTION_HUD"),
            HudElementKind::Ping => Some("PING_HUD"),
            HudElementKind::PotionEffects => Some("class:Potioneffects4"),
            HudElementKind::ArmourStatus => Some("class:ArmorStatusHud"),
            HudElementKind::Scoreboard => Some("SCOREBOARD"),
            HudElementKind::BossBar => Some("BOSSBAR"),
            HudElementKind::ActionBar => Some("ACTION_BAR"),
            HudElementKind::Title => Some("TITLES"),
            HudElementKind::Keystrokes => Some("KEYSTROKES"),
            HudElementKind::Combo => Some("COMBO"),
            HudElementKind::Reach => Some("REACH_DISPLAY"),
            HudElementKind::Playtime => Some("PLAYTIME"),
            HudElementKind::Memory => Some("MEMORY"),
            HudElementKind::DayCounter => Some("DAY_COUNTER"),
            HudElementKind::ServerAddress => Some("SERVER_ADDRESS"),
            HudElementKind::Clock => Some("CLOCK"),
            HudElementKind::Cooldowns => Some("COOLDOWNS"),
            HudElementKind::ItemCounter => Some("ITEM_COUNTER"),
            HudElementKind::Saturation => Some("SATURATION_HUD_CHILD"),
            HudElementKind::PotionCounter => Some("POTION_COUNTER"),
            HudElementKind::Momentum => Some("MOMENTUM"),
            HudElementKind::PvpInfo => Some("class:PvpInfoStatHud"),
            HudElementKind::Minimap => Some("MINIMAP"),
            HudElementKind::Waila => Some("WAILA"),
            HudElementKind::AudioSubtitles => Some("AUDIO_SUBTITLES"),
            HudElementKind::KnockbackGroundGraph => Some("KNOCKBACK_GROUND_GRAPH"),
            // The Bedwars and SkyBlock families have one row each here: the
            // team display is the Bedwars family's default-anchored member,
            // and the SkyBlock family spans dozens of rows with no single
            // anchor, so it keeps the framework fallback.
            HudElementKind::Bedwars => Some("HYPIXEL_BEDWARS_TEAM_DISPLAY_CHILD"),
            HudElementKind::ReplayIndicator => {
                Some("REPLAYMOD_RECORDING_INDICATOR_CHILD")
            }
            HudElementKind::Totem => Some("TOTEM_ANIMATION_OVERLAY_CHILD"),
            HudElementKind::InventoryHud => Some("INVENTORY_HUD"),
        }
    }

    /// Anchor used when the Lunar table has no row: the classic placement of
    /// the element (watermark top-left, team view and the nametag roster
    /// top-right, chat bottom-left, the crosshair, tooltip preview and jump
    /// timing at the screen centre they occupy in vanilla, the tab list across
    /// the top, the two list-style elements and markers on the left, the
    /// locator bar and hotbar customizer on the bottom-centre hotbar arms, and
    /// the inventory mod bottom-right).
    pub const fn fallback_anchor(self) -> HudAnchor {
        match self {
            HudElementKind::TeamView | HudElementKind::Nametag => HudAnchor::TopRight,
            HudElementKind::Chat => HudAnchor::BottomLeft,
            HudElementKind::Crosshair
            | HudElementKind::TooltipPreview
            | HudElementKind::KnockbackJumpTiming => HudAnchor::MiddleCenter,
            HudElementKind::TabList => HudAnchor::TopCenter,
            HudElementKind::WaypointList
            | HudElementKind::PotionTimers
            | HudElementKind::Markers => HudAnchor::MiddleLeft,
            HudElementKind::LocatorBar | HudElementKind::HotbarCustomizer => {
                HudAnchor::BottomCenterRight
            }
            HudElementKind::InventoryMod => HudAnchor::BottomRight,
            _ => HudAnchor::TopLeft,
        }
    }
}

/// One element's resolved style and placement.
#[derive(Debug, Clone, PartialEq)]
pub struct HudElementConfig {
    pub id: String,
    pub enabled: bool,
    pub anchor: HudAnchor,
    /// Stored offset in GUI units, applied at `1 / scale` after the origin.
    pub dx: f32,
    pub dy: f32,
    pub scale: f32,
    pub background: bool,
    pub border: bool,
    pub border_thickness: f32,
    pub text_shadow: bool,
    pub chroma: bool,
    pub chroma_speed: u8,
    pub chroma_mode: ChromaMode,
    pub text_colour: u32,
    pub background_colour: u32,
    pub border_colour: u32,
    /// Fill colour of a pressed keystroke (`backgroundPressedColor`).
    pub pressed_colour: u32,
    /// Keystroke box size in HUD units (`boxSize`).
    pub box_size: f32,
    /// Whether numeric elements wrap their value in brackets (`brackets`).
    pub brackets: bool,
    /// Crosshair arm length (`crosshair-size`).
    pub crosshair_size: f32,
    /// Gap between the crosshair centre and each arm (`crosshair-gap`).
    pub crosshair_gap: f32,
    /// Crosshair arm thickness (`crosshair-thickness`).
    pub crosshair_thickness: f32,
    /// Whether the crosshair draws its centre dot (`crosshair-dot`).
    pub crosshair_dot: bool,
    /// 24-hour clock (`militaryTime`).
    pub military_time: bool,
    /// AM/PM suffix on a 12-hour clock (`showAmPm`).
    pub show_ampm: bool,
    /// Hurt-camera shake multiplier (`hurtShakingIntensity`).
    pub hurt_shaking: f32,
    /// Dropped-item spin speed (`rotationSpeed`).
    pub rotation_speed: f32,
    /// Rain strength the weather changer applies (`rainStrength`).
    pub rain_strength: f32,
    /// Rain tint (`rainColor`).
    pub rain_colour: u32,
    /// Whether ping draws its five-bar icon (`iconMode`).
    pub ping_icon_mode: bool,
    /// Filled ping-bar colour (`pingIconColor`).
    pub ping_icon_colour: u32,
    /// Empty ping-bar colour (`pingIconBackgroundColor`).
    pub ping_icon_background_colour: u32,
    /// Bracket colour around the ping number (`bracketColor`).
    pub ping_bracket_colour: u32,
    /// Knockback graph plot width in HUD units (`graphWidth`).
    pub graph_width: f32,
    /// Knockback graph plot height (`graphHeight`).
    pub graph_height: f32,
    /// Knockback graph line colour (`graphColor`).
    pub graph_colour: u32,
    /// Knockback graph hit-marker colour (`graphHitColor`).
    pub graph_hit_colour: u32,
    /// Knockback graph background (`graphBackgroundColor`).
    pub graph_background_colour: u32,
    /// Knockback graph border (`graphBorderColor`).
    pub graph_border_colour: u32,
    /// Saturation bar colour (`saturationColor`).
    pub saturation_colour: u32,
    /// Invert the saturation fill (`useInverseColor`).
    pub saturation_inverse: bool,
    /// Minimap width in chunks (`mapWidth`).
    pub map_width: f32,
    /// Minimap height in chunks (`mapHeight`).
    pub map_height: f32,
    /// Minimap zoom, `1.0..=2.0` (`mapZoom`).
    pub map_zoom: f32,
}

impl HudElementConfig {
    /// Framework defaults from `research/117` §4 for an element the Lunar
    /// table does not describe.
    pub fn framework_default(kind: HudElementKind) -> Self {
        HudElementConfig {
            id: kind.id().to_string(),
            enabled: false,
            anchor: kind.fallback_anchor(),
            dx: 0.0,
            // KNOCKBACK_JUMP_TIMING sits 22 px above the crosshair (research/56 §2).
            dy: if kind == HudElementKind::KnockbackJumpTiming {
                -22.0
            } else {
                0.0
            },
            scale: 1.0,
            background: true,
            border: false,
            border_thickness: 0.5,
            text_shadow: DEFAULT_TEXT_SHADOW,
            chroma: false,
            chroma_speed: 40,
            chroma_mode: ChromaMode::Wave,
            text_colour: DEFAULT_TEXT_COLOUR,
            background_colour: DEFAULT_BACKGROUND_COLOUR,
            border_colour: DEFAULT_BORDER_COLOUR,
            // `backgroundPressedColor` / `boxSize` / `brackets` defaults are the
            // values in the Lunar HUD table's option rows (KEYSTROKES, DAY_COUNTER).
            pressed_colour: 0x6FFF_FFFF,
            box_size: 18.0,
            brackets: false,
            // The crosshair row lives in Lunar's module options, not the HUD
            // table: these are `module_options`' declared defaults.
            crosshair_size: 4.0,
            crosshair_gap: 0.0,
            crosshair_thickness: 1.0,
            crosshair_dot: true,
            // CLOCK's declared defaults (research/data/lunar-hud-defaults.json).
            military_time: false,
            show_ampm: true,
            // Module options that live outside the HUD table.
            hurt_shaking: 1.0,
            rotation_speed: 0.5,
            rain_strength: 1.0,
            rain_colour: DEFAULT_TEXT_COLOUR,
            // PING_HUD option defaults.
            ping_icon_mode: false,
            ping_icon_colour: 0xFF00_FF1B,
            ping_icon_background_colour: 0xFF60_6060,
            ping_bracket_colour: DEFAULT_TEXT_COLOUR,
            // KNOCKBACK_GROUND_GRAPH option defaults.
            graph_width: 80.0,
            graph_height: 40.0,
            graph_colour: 0xFF55_FF55,
            graph_hit_colour: 0xFFFF_5555,
            graph_background_colour: 0x4500_0000,
            graph_border_colour: 0x50FF_FFFF,
            // SATURATION_HUD_CHILD option defaults.
            saturation_colour: 0xFFFF_C600,
            saturation_inverse: false,
            // MINIMAP option defaults.
            map_width: 8.0,
            map_height: 8.0,
            map_zoom: 1.0,
        }
    }

    /// Parse one `default` object of the Lunar table. Missing values keep the
    /// framework default, never a guessed one.
    pub fn from_lunar_default(kind: HudElementKind, default: &Value) -> Self {
        let boolean = |key: &str| default.get(key).and_then(Value::as_bool);
        let number = |key: &str| {
            default
                .get(key)
                .and_then(Value::as_f64)
                .filter(|value| value.is_finite())
        };
        let colour = |key: &str, fallback: u32| {
            default
                .get(key)
                .and_then(Value::as_i64)
                .map(|value| value as u32)
                .unwrap_or(fallback)
        };
        let option = |name: &str| option_default(default, name);
        let mut config = Self::framework_default(kind);
        if let Some(enabled) = boolean("enabled") {
            config.enabled = enabled;
        }
        if let Some(anchor) = default
            .get("anchor")
            .and_then(Value::as_str)
            .and_then(HudAnchor::from_lunar_name)
        {
            config.anchor = anchor;
        }
        if let Some(value) = number("dx") {
            config.dx = value as f32;
        }
        if let Some(value) = number("dy") {
            config.dy = value as f32;
        }
        config.scale = number("scale").map(|value| value as f32).unwrap_or(1.0);
        if let Some(background) = boolean("background") {
            config.background = background;
        }
        if let Some(border) = boolean("border") {
            config.border = border;
        }
        config.border_thickness = number("borderThickness")
            .map(|value| value as f32)
            .unwrap_or(0.5);
        if let Some(shadow) = boolean("textShadow") {
            config.text_shadow = shadow;
        }
        if let Some(chroma) = boolean("chroma") {
            config.chroma = chroma;
        }
        if let Some(speed) = number("chromaSpeed") {
            config.chroma_speed = speed.clamp(1.0, 100.0) as u8;
        }
        if let Some(mode) = default.get("chromaType").and_then(Value::as_str) {
            config.chroma_mode = match mode {
                "shift" => ChromaMode::Shift,
                _ => ChromaMode::Wave,
            };
        }
        config.text_colour = colour("textColor", DEFAULT_TEXT_COLOUR);
        if let Some(value) = option("backgroundColor").and_then(Value::as_i64) {
            config.background_colour = value as u32;
        }
        if let Some(value) = option("borderColor").and_then(Value::as_i64) {
            config.border_colour = value as u32;
        }
        if let Some(value) = option("backgroundPressedColor").and_then(Value::as_i64) {
            config.pressed_colour = value as u32;
        }
        if let Some(value) = option("boxSize").and_then(Value::as_f64) {
            if value.is_finite() && value > 0.0 {
                config.box_size = value as f32;
            }
        }
        if let Some(value) = option("brackets").and_then(Value::as_bool) {
            config.brackets = value;
        }
        let crosshair = |name: &str| {
            option(name)
                .or_else(|| default.get(name))
                .and_then(Value::as_f64)
                .filter(|value| value.is_finite())
        };
        if let Some(value) = crosshair("crosshair-size") {
            config.crosshair_size = value.max(0.0) as f32;
        }
        if let Some(value) = crosshair("crosshair-gap") {
            config.crosshair_gap = value.max(0.0) as f32;
        }
        if let Some(value) = crosshair("crosshair-thickness") {
            config.crosshair_thickness = value.max(0.0) as f32;
        }
        if let Some(value) = option("crosshair-dot").or_else(|| default.get("crosshair-dot")) {
            if let Some(dot) = value.as_bool() {
                config.crosshair_dot = dot;
            }
        }
        let option_number = |name: &str| {
            option(name)
                .and_then(Value::as_f64)
                .filter(|value| value.is_finite())
        };
        let option_colour = |name: &str, fallback: u32| {
            option(name)
                .and_then(Value::as_i64)
                .map(|value| value as u32)
                .unwrap_or(fallback)
        };
        if let Some(value) = option("militaryTime").and_then(Value::as_bool) {
            config.military_time = value;
        }
        if let Some(value) = option("showAmPm").and_then(Value::as_bool) {
            config.show_ampm = value;
        }
        if let Some(value) = option("hurtShakingIntensity").and_then(Value::as_f64) {
            if value.is_finite() {
                config.hurt_shaking = value.max(0.0) as f32;
            }
        }
        if let Some(value) = option("rotationSpeed").and_then(Value::as_f64) {
            if value.is_finite() {
                config.rotation_speed = value.max(0.0) as f32;
            }
        }
        if let Some(value) = option("rainStrength").and_then(Value::as_f64) {
            if value.is_finite() {
                config.rain_strength = value.clamp(0.0, 1.0) as f32;
            }
        }
        config.rain_colour = option_colour("rainColor", config.rain_colour);
        if let Some(value) = option("iconMode").and_then(Value::as_bool) {
            config.ping_icon_mode = value;
        }
        config.ping_icon_colour = option_colour("pingIconColor", config.ping_icon_colour);
        config.ping_icon_background_colour =
            option_colour("pingIconBackgroundColor", config.ping_icon_background_colour);
        config.ping_bracket_colour = option_colour("bracketColor", config.ping_bracket_colour);
        if let Some(value) = option_number("graphWidth") {
            config.graph_width = (value as f32).clamp(40.0, 200.0);
        }
        if let Some(value) = option_number("graphHeight") {
            config.graph_height = (value as f32).clamp(20.0, 120.0);
        }
        config.graph_colour = option_colour("graphColor", config.graph_colour);
        config.graph_hit_colour = option_colour("graphHitColor", config.graph_hit_colour);
        config.graph_background_colour =
            option_colour("graphBackgroundColor", config.graph_background_colour);
        config.graph_border_colour =
            option_colour("graphBorderColor", config.graph_border_colour);
        config.saturation_colour = option_colour("saturationColor", config.saturation_colour);
        if let Some(value) = option("useInverseColor").and_then(Value::as_bool) {
            config.saturation_inverse = value;
        }
        if let Some(value) = option_number("mapWidth") {
            config.map_width = (value as f32).clamp(1.0, 32.0);
        }
        if let Some(value) = option_number("mapHeight") {
            config.map_height = (value as f32).clamp(1.0, 32.0);
        }
        if let Some(value) = option_number("mapZoom") {
            config.map_zoom = (value as f32).clamp(1.0, 2.0);
        }
        config
    }

    /// The layout spec for a content box of `width x height` HUD units.
    pub fn spec(&self, width: f32, height: f32) -> HudElementSpec {
        HudElementSpec {
            id: self.id.clone(),
            anchor: self.anchor,
            dx: self.dx,
            dy: self.dy,
            scale: self.scale,
            width,
            height,
            background: self.background,
            border: self.border,
            border_thickness: self.border_thickness,
            padding: BACKGROUND_PADDING,
            text_inset: TEXT_INSET,
        }
    }

    /// Resolve this element for a content box.
    pub fn layout(&self, width: f32, height: f32, config: &HudLayoutConfig) -> ElementLayout {
        resolve_element(&self.spec(width, height), config)
    }
}

fn option_default<'a>(default: &'a Value, name: &str) -> Option<&'a Value> {
    default
        .get("options")?
        .as_array()?
        .iter()
        .find(|option| option.get("name").and_then(Value::as_str) == Some(name))?
        .get("default")
        .filter(|value| !value.is_null())
}

/// Per-element configuration for the whole HUD.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct HudConfig {
    elements: BTreeMap<HudElementKind, HudElementConfig>,
}

impl HudConfig {
    /// Framework defaults for every element (no JSON table needed).
    pub fn framework_defaults() -> Self {
        let elements = HudElementKind::ALL
            .iter()
            .map(|&kind| (kind, HudElementConfig::framework_default(kind)))
            .collect();
        HudConfig { elements }
    }

    /// Resolve every element's defaults from the Lunar HUD table
    /// (`research/data/lunar-hud-defaults.json`). Elements without a row keep
    /// the framework defaults.
    pub fn from_lunar_defaults_json(json: &str) -> Result<Self, serde_json::Error> {
        let root: Value = serde_json::from_str(json)?;
        let rows = root.get("elements").and_then(Value::as_array);
        let mut elements = BTreeMap::new();
        for kind in HudElementKind::ALL {
            let config = kind
                .lunar_id()
                .and_then(|id| {
                    rows?.iter().find(|row| {
                        row.get("id").and_then(Value::as_str) == Some(id)
                    })
                })
                .and_then(|row| row.get("default"))
                .map(|default| HudElementConfig::from_lunar_default(kind, default))
                .unwrap_or_else(|| HudElementConfig::framework_default(kind));
            elements.insert(kind, config);
        }
        Ok(HudConfig { elements })
    }

    pub fn element(&self, kind: HudElementKind) -> Option<&HudElementConfig> {
        self.elements.get(&kind)
    }

    pub fn element_mut(&mut self, kind: HudElementKind) -> Option<&mut HudElementConfig> {
        self.elements.get_mut(&kind)
    }

    pub fn insert(&mut self, kind: HudElementKind, config: HudElementConfig) -> &mut Self {
        self.elements.insert(kind, config);
        self
    }

    pub fn enabled(&self, kind: HudElementKind) -> bool {
        self.elements.get(&kind).is_some_and(|config| config.enabled)
    }

    pub fn set_enabled(&mut self, kind: HudElementKind, enabled: bool) -> &mut Self {
        if let Some(config) = self.elements.get_mut(&kind) {
            config.enabled = enabled;
        }
        self
    }

    /// Turn every element on (a full preview frame).
    pub fn enable_all(&mut self) -> &mut Self {
        for config in self.elements.values_mut() {
            config.enabled = true;
        }
        self
    }
}

/// Rows any list-style element draws at most: a hostile snapshot cannot make
/// one element draw unbounded text.
const MAX_LIST_ROWS: usize = 64;

/// Vanilla boss health bar width in GUI pixels (`GuiIngameForge`).
pub const BOSS_BAR_WIDTH: f32 = 182.0;
/// Vanilla boss health bar height in GUI pixels.
pub const BOSS_BAR_HEIGHT: f32 = 5.0;
/// Gap between keystroke boxes in HUD units.
pub const KEYSTROKE_GAP: f32 = 1.0;

/// The text lines one element draws for a frame, empty when the element hides
/// or when it is a widget with its own painter ([`ElementContent::Widget`]).
pub fn element_lines(
    kind: HudElementKind,
    state: &HudFrameState,
    config: &HudElementConfig,
) -> Vec<HudLine> {
    match kind {
        HudElementKind::Watermark => vec![HudLine::left("Lunar Client")],
        HudElementKind::Fps => vec![HudLine::left(format!("{} FPS", state.fps))],
        HudElementKind::Cps => vec![HudLine::left(format!("[{} CPS]", state.cps))],
        HudElementKind::Coordinates => [state.coords.0, state.coords.1, state.coords.2]
            .iter()
            .zip(["X", "Y", "Z"])
            .map(|(value, axis)| HudLine::left(format!("{axis}: {}", value.floor() as i64)))
            .collect(),
        HudElementKind::Direction => vec![HudLine::left(format!(
            "{} ({})",
            cardinal_direction(state.yaw),
            state.yaw.rem_euclid(360.0).round() as i32
        ))],
        HudElementKind::Ping => vec![HudLine::left(format!("[{} ms]", state.ping))],
        HudElementKind::PotionEffects => state
            .potions
            .iter()
            .map(|effect| HudLine::new(effect.label(), effect.colour, TextAlign::Left))
            .collect(),
        HudElementKind::ArmourStatus => state
            .armour
            .iter()
            .map(|slot| HudLine::left(slot.label()))
            .collect(),
        HudElementKind::Scoreboard => {
            let mut lines = Vec::new();
            if !state.scoreboard_title.is_empty() {
                lines.push(HudLine::new(
                    state.scoreboard_title.clone(),
                    DEFAULT_TEXT_COLOUR,
                    TextAlign::Center,
                ));
            }
            lines.extend(
                state
                    .scoreboard_lines
                    .iter()
                    .map(|line| HudLine::new(line.clone(), DEFAULT_TEXT_COLOUR, TextAlign::Right)),
            );
            lines
        }
        HudElementKind::TeamView => state
            .team_rows
            .iter()
            .map(|row| HudLine::new(row.label(), row.colour, TextAlign::Left))
            .collect(),
        HudElementKind::Chat => state
            .chat_lines
            .iter()
            .map(|line| HudLine::new(line.clone(), DEFAULT_TEXT_COLOUR, TextAlign::Left))
            .collect(),
        HudElementKind::ActionBar => {
            if state.action_bar.is_empty() {
                Vec::new()
            } else {
                vec![HudLine::new(
                    state.action_bar.clone(),
                    DEFAULT_TEXT_COLOUR,
                    TextAlign::Center,
                )]
            }
        }
        HudElementKind::Title => [&state.title, &state.subtitle]
            .iter()
            .filter(|text| !text.is_empty())
            .map(|text| HudLine::new((*text).clone(), DEFAULT_TEXT_COLOUR, TextAlign::Center))
            .collect(),
        HudElementKind::WaypointList => state
            .waypoints
            .iter()
            .take(MAX_LIST_ROWS)
            .map(|waypoint| HudLine::new(waypoint.label(), waypoint.colour, TextAlign::Left))
            .collect(),
        HudElementKind::Combo => {
            if state.combo == 0 {
                Vec::new()
            } else {
                vec![HudLine::left(combo_label(state.combo))]
            }
        }
        HudElementKind::Reach => vec![HudLine::left(reach_label(state.reach))],
        HudElementKind::Playtime => vec![HudLine::left(playtime_label(state.playtime_secs))],
        HudElementKind::Memory => vec![HudLine::left(memory_label(state.memory_used_mb))],
        HudElementKind::DayCounter => vec![HudLine::left(day_label(state.day))],
        HudElementKind::ServerAddress => {
            if state.server_address.is_empty() {
                Vec::new()
            } else {
                vec![HudLine::left(state.server_address.clone())]
            }
        }
        HudElementKind::Clock => vec![HudLine::left(clock_label(
            state.clock_secs,
            config.military_time,
            config.show_ampm,
        ))],
        HudElementKind::HurtCam => vec![HudLine::left(hurt_cam_label(
            state.hurt_ticks,
            state.hurt_intensity * config.hurt_shaking,
        ))],
        HudElementKind::ItemPhysics => vec![HudLine::left(item_physics_label(
            state.dropped_items,
            config.rotation_speed,
        ))],
        HudElementKind::PotionCounter => {
            vec![HudLine::left(potion_counter_label(state.potions.len()))]
        }
        HudElementKind::Momentum => vec![HudLine::left(momentum_label(state.velocity))],
        HudElementKind::Fov => vec![HudLine::left(fov_label(state.fov))],
        HudElementKind::Stopwatch => vec![HudLine::left(stopwatch_label(
            state.stopwatch_ms,
            state.stopwatch_running,
        ))],
        HudElementKind::ItemCounter => state
            .item_counts
            .iter()
            .take(MAX_LIST_ROWS)
            .map(|(name, count)| HudLine::left(format!("{name} {count}")))
            .collect(),
        HudElementKind::Nametag => state
            .nametags
            .iter()
            .take(MAX_LIST_ROWS)
            .map(|tag| HudLine::new(tag.label(), tag.colour, TextAlign::Left))
            .collect(),
        HudElementKind::Markers => state
            .markers
            .iter()
            .take(MAX_LIST_ROWS)
            .map(|marker| HudLine::new(marker.label(), marker.colour, TextAlign::Left))
            .collect(),
        HudElementKind::Bedwars => state
            .bedwars_rows
            .iter()
            .take(MAX_LIST_ROWS)
            .map(|line| HudLine::left(line.clone()))
            .collect(),
        HudElementKind::Skyblock => state
            .skyblock_rows
            .iter()
            .take(MAX_LIST_ROWS)
            .map(|line| HudLine::left(line.clone()))
            .collect(),
        HudElementKind::StickyNotes => state
            .sticky_notes
            .iter()
            .take(MAX_LIST_ROWS)
            .map(|line| HudLine::left(line.clone()))
            .collect(),
        HudElementKind::AudioSubtitles => state
            .subtitles
            .iter()
            .take(MAX_LIST_ROWS)
            .map(|subtitle| HudLine::left(subtitle.label()))
            .collect(),
        HudElementKind::CosmeticsDebug => state
            .cosmetics_debug
            .iter()
            .take(MAX_LIST_ROWS)
            .map(|line| HudLine::left(line.clone()))
            .collect(),
        HudElementKind::Totem => vec![HudLine::left(totem_label(state.totems))],
        HudElementKind::Waila => waila_lines(state.waila.as_ref()),
        HudElementKind::PvpInfo => pvp_lines(&state.pvp),
        // Widgets with their own painter.
        HudElementKind::BossBar
        | HudElementKind::Crosshair
        | HudElementKind::TabList
        | HudElementKind::PotionTimers
        | HudElementKind::Keystrokes
        | HudElementKind::Cooldowns
        | HudElementKind::WeatherChanger
        | HudElementKind::Saturation
        | HudElementKind::InventoryMod
        | HudElementKind::TooltipPreview
        | HudElementKind::LocatorBar
        | HudElementKind::Minimap
        | HudElementKind::KnockbackGroundGraph
        | HudElementKind::KnockbackJumpTiming
        | HudElementKind::ReplayIndicator
        | HudElementKind::HotbarCustomizer
        | HudElementKind::InventoryHud => Vec::new(),
    }
}

/// `"1h 02m"`, `"5m 09s"` or `"42s"`.
pub fn playtime_label(seconds: u64) -> String {
    let hours = seconds / 3600;
    let minutes = seconds % 3600 / 60;
    let secs = seconds % 60;
    if hours > 0 {
        format!("{hours}h {minutes:02}m")
    } else if minutes > 0 {
        format!("{minutes}m {secs:02}s")
    } else {
        format!("{secs}s")
    }
}

/// `"512 MB"`.
pub fn memory_label(used_mb: u32) -> String {
    format!("{used_mb} MB")
}

/// `"Day 42"`.
pub fn day_label(day: u32) -> String {
    format!("Day {day}")
}

/// `"Combo: 3"`.
pub fn combo_label(combo: u32) -> String {
    format!("Combo: {combo}")
}

/// `"3.20 blocks"`.
pub fn reach_label(reach: f32) -> String {
    format!("{:.2} blocks", if reach.is_finite() { reach.max(0.0) } else { 0.0 })
}

/// `"14:05"` (military) or `"2:05 PM"` from seconds since midnight.
pub fn clock_label(seconds: u32, military: bool, ampm: bool) -> String {
    let seconds = seconds % 86_400;
    let hours = seconds / 3600;
    let minutes = seconds % 3600 / 60;
    if military {
        return format!("{hours:02}:{minutes:02}");
    }
    let twelve = if hours % 12 == 0 { 12 } else { hours % 12 };
    let suffix = if !ampm {
        ""
    } else if hours < 12 {
        " AM"
    } else {
        " PM"
    };
    format!("{twelve}:{minutes:02}{suffix}")
}

/// `"Hurt 6t 1.00x"`.
pub fn hurt_cam_label(ticks: u32, intensity: f32) -> String {
    let intensity = if intensity.is_finite() {
        intensity.max(0.0)
    } else {
        0.0
    };
    format!("Hurt {ticks}t {intensity:.2}x")
}

/// `"Items 3 Spin 0.50"`.
pub fn item_physics_label(items: u32, rotation_speed: f32) -> String {
    let speed = if rotation_speed.is_finite() {
        rotation_speed.max(0.0)
    } else {
        0.0
    };
    format!("Items {items} Spin {speed:.2}")
}

/// `"3 Potions"`; the element's `brackets` option adds the brackets.
pub fn potion_counter_label(count: usize) -> String {
    format!("{count} Potions")
}

/// `"Speed 0.24 b/s"` from a blocks-per-second velocity.
pub fn momentum_label(velocity: (f64, f64, f64)) -> String {
    let x = if velocity.0.is_finite() { velocity.0 } else { 0.0 };
    let z = if velocity.2.is_finite() { velocity.2 } else { 0.0 };
    format!("Speed {:.2} b/s", (x * x + z * z).sqrt())
}

/// `"FOV: 70"`.
pub fn fov_label(fov: f32) -> String {
    let fov = if fov.is_finite() { fov.max(0.0) } else { 0.0 };
    format!("FOV: {fov:.0}")
}

/// `"01:23.456"`, with `" (paused)"` when the stopwatch is not running.
pub fn stopwatch_label(ms: u64, running: bool) -> String {
    let minutes = ms / 60_000;
    let seconds = ms % 60_000 / 1000;
    let millis = ms % 1000;
    let mut label = format!("{minutes:02}:{seconds:02}.{millis:03}");
    if !running {
        label.push_str(" (paused)");
    }
    label
}

/// `"Totem x2"`.
pub fn totem_label(count: u32) -> String {
    format!("Totem x{count}")
}

/// The WAILA rows for an inspected block, empty when nothing is targeted.
pub fn waila_lines(info: Option<&WailaInfo>) -> Vec<HudLine> {
    let Some(info) = info else {
        return Vec::new();
    };
    let mut lines = vec![HudLine::left(info.block.clone())];
    lines.push(HudLine::left(format!(
        "{}, {}, {}",
        info.coords.0, info.coords.1, info.coords.2
    )));
    if !info.tool.is_empty() {
        let mut text = info.tool.clone();
        if info.break_ticks > 0 {
            text.push_str(&format!(" ({:.1}s)", info.break_ticks as f32 / 20.0));
        }
        lines.push(HudLine::left(text));
    }
    if info.light > 0 {
        lines.push(HudLine::left(format!("Light {}", info.light)));
    }
    lines
}

/// The PvP info rows: health, melee and projectile.
pub fn pvp_lines(stats: &PvpStats) -> Vec<HudLine> {
    let value = |value: f32| if value.is_finite() { value.max(0.0) } else { 0.0 };
    vec![
        HudLine::left(format!(
            "Health {:.1}/{:.1}",
            value(stats.health),
            value(stats.max_health)
        )),
        HudLine::left(format!("Melee {:.1}", value(stats.melee))),
        HudLine::left(format!("Projectile {:.1}", value(stats.projectile))),
    ]
}

/// What one element draws this frame.
enum ElementContent {
    /// Text lines, drawn by the shared line painter.
    Lines(Vec<HudLine>),
    /// A widget with its own painter and a fixed content size in HUD units.
    Widget { width: f32, height: f32 },
}

impl ElementContent {
    /// Content size in HUD units.
    fn size(&self, raster: &HudRaster) -> (f32, f32) {
        match self {
            ElementContent::Lines(lines) => (
                lines
                    .iter()
                    .map(|line| raster.text_width(&line.text))
                    .max()
                    .unwrap_or(0) as f32,
                lines.len() as f32 * FONT_HEIGHT as f32,
            ),
            ElementContent::Widget { width, height } => (*width, *height),
        }
    }
}

/// The content one element has this frame, `None` when it hides.
fn element_content(
    raster: &HudRaster,
    kind: HudElementKind,
    state: &HudFrameState,
    config: &HudElementConfig,
) -> Option<ElementContent> {
    if kind == HudElementKind::Ping {
        return Some(ping_content(raster, state, config));
    }
    let mut lines = element_lines(kind, state, config);
    if !lines.is_empty() {
        if config.brackets {
            for line in &mut lines {
                line.text = format!("[{}]", line.text);
            }
        }
        return Some(ElementContent::Lines(lines));
    }
    match kind {
        HudElementKind::BossBar => state.boss_bar.as_ref().map(|_| ElementContent::Widget {
            width: BOSS_BAR_WIDTH,
            // Lunar Bossbar.Data: 182 wide, one 16 px row per entry (9 px name above the
            // 5 px bar, 2 px tail). The Java twin hardcodes 16; the +2 tail is exact.
            height: FONT_HEIGHT as f32 + BOSS_BAR_HEIGHT + 2.0,
        }),
        HudElementKind::Crosshair => {
            let extent = config.crosshair_size * 2.0
                + config.crosshair_gap * 2.0
                + config.crosshair_thickness;
            Some(ElementContent::Widget {
                width: extent,
                height: extent,
            })
        }
        HudElementKind::TabList => {
            let rows: Vec<&TeamRow> = state.tab_rows.iter().take(MAX_LIST_ROWS).collect();
            if state.tab_header.is_empty() && state.tab_footer.is_empty() && rows.is_empty() {
                return None;
            }
            let mut width =
                raster.text_width(&state.tab_header).max(raster.text_width(&state.tab_footer));
            for row in &rows {
                let ping = raster.text_width(&ping_label(row.ping));
                width = width.max(raster.text_width(&row.name) + 4 + ping);
            }
            let lines = rows.len() as f32
                + usize::from(!state.tab_header.is_empty()) as f32
                + usize::from(!state.tab_footer.is_empty()) as f32;
            Some(ElementContent::Widget {
                width: width as f32,
                height: lines * FONT_HEIGHT as f32,
            })
        }
        HudElementKind::PotionTimers => {
            let rows = state.potions.len().min(MAX_LIST_ROWS);
            if rows == 0 {
                return None;
            }
            let width = state
                .potions
                .iter()
                .take(MAX_LIST_ROWS)
                .map(|effect| raster.text_width(&effect.label()))
                .max()
                .unwrap_or(0);
            Some(ElementContent::Widget {
                width: width as f32,
                height: rows as f32 * (FONT_HEIGHT as f32 + 3.0),
            })
        }
        HudElementKind::Keystrokes => {
            let rows = state.keystrokes.len().min(MAX_LIST_ROWS);
            if rows == 0 {
                return None;
            }
            let box_size = config.box_size.max(1.0);
            Some(ElementContent::Widget {
                width: box_size * 3.0 + KEYSTROKE_GAP * 2.0,
                height: box_size * 3.0 + KEYSTROKE_GAP * 2.0,
            })
        }
        HudElementKind::Cooldowns => {
            let rows = state.cooldowns.len().min(MAX_LIST_ROWS);
            if rows == 0 {
                return None;
            }
            let width = state
                .cooldowns
                .iter()
                .take(MAX_LIST_ROWS)
                .map(|cooldown| {
                    COOLDOWN_ICON + 4.0 + raster.text_width(&cooldown_text(cooldown)) as f32
                })
                .fold(0.0, f32::max);
            Some(ElementContent::Widget {
                width,
                height: rows as f32 * COOLDOWN_ROW_HEIGHT,
            })
        }
        HudElementKind::WeatherChanger => Some(ElementContent::Widget {
            width: WEATHER_WIDTH,
            height: WEATHER_HEIGHT,
        }),
        HudElementKind::Saturation => Some(ElementContent::Widget {
            width: 80.0,
            height: FONT_HEIGHT as f32 + 5.0,
        }),
        HudElementKind::InventoryMod => {
            if state.inventory_items.is_empty() {
                return None;
            }
            Some(ElementContent::Widget {
                width: slot_row_width(5),
                height: SLOT_SIZE,
            })
        }
        HudElementKind::TooltipPreview => {
            let tooltip = state.tooltip.as_ref()?;
            let mut width = raster.text_width(&tooltip.title);
            for line in tooltip.lines.iter().take(MAX_LIST_ROWS) {
                width = width.max(raster.text_width(line));
            }
            Some(ElementContent::Widget {
                width: width as f32 + 8.0,
                height: (tooltip.lines.len().min(MAX_LIST_ROWS) as f32 + 1.0) * FONT_HEIGHT as f32
                    + 8.0,
            })
        }
        HudElementKind::LocatorBar => {
            if state.locators.is_empty() {
                return None;
            }
            Some(ElementContent::Widget {
                width: 140.0,
                height: 10.0,
            })
        }
        HudElementKind::Minimap => {
            let (width, height) = minimap_size(config);
            Some(ElementContent::Widget { width, height })
        }
        HudElementKind::KnockbackGroundGraph => {
            if state.knockback_samples.is_empty() {
                return None;
            }
            Some(ElementContent::Widget {
                width: config.graph_width.clamp(40.0, 200.0) + 2.0,
                height: config.graph_height.clamp(20.0, 120.0) + 2.0,
            })
        }
        HudElementKind::KnockbackJumpTiming => state.jump_timing.map(|timing| {
            ElementContent::Widget {
                width: raster
                    .text_width(&jump_timing_title(timing))
                    .max(100) as f32,
                height: FONT_HEIGHT as f32 + 10.0,
            }
        }),
        HudElementKind::ReplayIndicator => {
            if !state.replay_recording {
                return None;
            }
            Some(ElementContent::Widget {
                width: 13.0 + raster.text_width(&replay_label(state)) as f32,
                height: FONT_HEIGHT as f32,
            })
        }
        HudElementKind::HotbarCustomizer => {
            if state.inventory_items.is_empty() {
                return None;
            }
            Some(ElementContent::Widget {
                width: slot_row_width(9),
                height: SLOT_SIZE,
            })
        }
        HudElementKind::InventoryHud => {
            if state.inventory_items.is_empty() {
                return None;
            }
            Some(ElementContent::Widget {
                width: slot_row_width(9),
                height: 3.0 * SLOT_SIZE + 2.0 * SLOT_GAP,
            })
        }
        _ => None,
    }
}

/// Ping icon: five bars, 2 px wide on a 4 px pitch, 14 px tall at scale 1
/// (`research/56` §3.9).
const PING_BARS: usize = 5;
const PING_BAR_WIDTH: f32 = 2.0;
const PING_BAR_PITCH: f32 = 4.0;
const PING_BARS_HEIGHT: f32 = 14.0;
const PING_BARS_WIDTH: f32 = PING_BAR_PITCH * (PING_BARS as f32 - 1.0) + PING_BAR_WIDTH;
const PING_BARS_GAP: f32 = 2.0;

/// Filled ping bars for a latency: `0` with no connection, otherwise Lunar's
/// 150/300/600/1000 ms tiers (`<150 -> 5, <300 -> 4, <600 -> 3, <1000 -> 2,
/// else 1`).
pub fn ping_tier(ping: i32) -> u8 {
    if ping < 0 {
        0
    } else if ping < 150 {
        5
    } else if ping < 300 {
        4
    } else if ping < 600 {
        3
    } else if ping < 1000 {
        2
    } else {
        1
    }
}

/// `"[23ms]"`, or `"23ms"` without brackets.
pub fn ping_text(ping: i32, brackets: bool) -> String {
    if brackets {
        format!("[{ping}ms]")
    } else {
        format!("{ping}ms")
    }
}

/// Ping content: the text, plus the five-bar icon in `iconMode`.
fn ping_content(raster: &HudRaster, state: &HudFrameState, config: &HudElementConfig) -> ElementContent {
    let text = ping_text(state.ping, config.brackets);
    let icon = if config.ping_icon_mode {
        PING_BARS_WIDTH + PING_BARS_GAP
    } else {
        0.0
    };
    ElementContent::Widget {
        width: icon + raster.text_width(&text) as f32,
        height: if config.ping_icon_mode { 20.0 } else { 10.0 },
    }
}

/// `"23ms"`, or empty when the row has no ping.
fn ping_label(ping: Option<i32>) -> String {
    match ping {
        Some(ping) => format!("{ping}ms"),
        None => String::new(),
    }
}

/// Draw one element at its resolved anchor. Returns the layout when the
/// element had content, `None` when it hid (empty list, like Lunar's
/// non-empty visibility check).
pub fn render_element(
    raster: &mut HudRaster,
    kind: HudElementKind,
    state: &HudFrameState,
    config: &HudElementConfig,
    layout: &HudLayoutConfig,
) -> Option<ElementLayout> {
    let content = element_content(raster, kind, state, config)?;
    let (width, height) = content.size(raster);
    let resolved = config.layout(width, height, layout);
    let spec = config.spec(width, height);

    if config.background || config.border {
        let panel = spec.panel_rect(&resolved);
        if config.background {
            raster.fill_rounded_rect(panel, CORNER_RADIUS, config.background_colour, CornerClip::NONE);
        }
        if config.border {
            raster.stroke_rounded_rect(
                panel,
                CORNER_RADIUS,
                config.border_thickness,
                config.border_colour,
                CornerClip::NONE,
            );
        }
    }

    match content {
        ElementContent::Lines(lines) => draw_lines(raster, config, &resolved, &lines),
        ElementContent::Widget { .. } => draw_widget(raster, kind, state, config, &resolved),
    }
    Some(resolved)
}

fn draw_lines(
    raster: &mut HudRaster,
    config: &HudElementConfig,
    resolved: &ElementLayout,
    lines: &[HudLine],
) {
    let chroma = config.chroma.then(|| match config.chroma_mode {
        ChromaMode::Wave => ChromaStyle::wave(
            config.chroma_speed,
            raster.width() as i32,
            raster.height() as i32,
        ),
        ChromaMode::Shift => ChromaStyle::shift(
            config.chroma_speed,
            raster.width() as i32,
            raster.height() as i32,
        ),
    });

    for (index, line) in lines.iter().enumerate() {
        let text = &line.text;
        let text_width = raster.text_width(text) as f32 * resolved.scale;
        let x = text_x(
            line.align,
            resolved.rect.x,
            resolved.rect.w,
            text_width,
            config.background,
            TEXT_INSET,
        );
        let y = resolved.rect.y + index as f32 * FONT_HEIGHT as f32 * resolved.scale;
        let mut style = TextStyle::new(line.colour).shadow(config.text_shadow);
        if let Some(chroma) = chroma {
            style = style.chroma(chroma);
        }
        raster.draw_text(x, y, text, style, resolved.scale);
    }
}

/// Paint the widget kinds. Every shape is scaled by the resolved element
/// scale and measured from the resolved content rect.
fn draw_widget(
    raster: &mut HudRaster,
    kind: HudElementKind,
    state: &HudFrameState,
    config: &HudElementConfig,
    resolved: &ElementLayout,
) {
    let rect = resolved.rect;
    let scale = resolved.scale;
    match kind {
        HudElementKind::BossBar => draw_boss_bar(raster, state, config, rect, scale),
        HudElementKind::Ping => draw_ping(raster, state, config, rect, scale),
        HudElementKind::Crosshair => draw_crosshair(raster, config, rect, scale),
        HudElementKind::TabList => draw_tab_list(raster, state, config, rect, scale),
        HudElementKind::PotionTimers => draw_potion_timers(raster, state, config, rect, scale),
        HudElementKind::Keystrokes => draw_keystrokes(raster, state, config, rect, scale),
        HudElementKind::Cooldowns => draw_cooldowns(raster, state, config, rect, scale),
        HudElementKind::WeatherChanger => draw_weather(raster, state, config, rect, scale),
        HudElementKind::Saturation => draw_saturation(raster, state, config, rect, scale),
        HudElementKind::InventoryMod => draw_item_row(raster, state, config, rect, scale, 5),
        HudElementKind::TooltipPreview => draw_tooltip(raster, state, config, rect, scale),
        HudElementKind::LocatorBar => draw_locator_bar(raster, state, config, rect, scale),
        HudElementKind::Minimap => draw_minimap(raster, state, config, rect, scale),
        HudElementKind::KnockbackGroundGraph => {
            draw_knockback_graph(raster, state, config, rect, scale)
        }
        HudElementKind::KnockbackJumpTiming => draw_jump_timing(raster, state, config, rect, scale),
        HudElementKind::ReplayIndicator => draw_replay_indicator(raster, state, config, rect, scale),
        HudElementKind::HotbarCustomizer => draw_hotbar(raster, state, config, rect, scale),
        HudElementKind::InventoryHud => draw_inventory_hud(raster, state, config, rect, scale),
        _ => {}
    }
}

fn draw_boss_bar(
    raster: &mut HudRaster,
    state: &HudFrameState,
    config: &HudElementConfig,
    rect: Rect,
    scale: f32,
) {
    let Some(boss) = &state.boss_bar else { return };
    let text_width = raster.text_width(&boss.name) as f32 * scale;
    let style = TextStyle::new(config.text_colour).shadow(config.text_shadow);
    raster.draw_text(
        rect.x + rect.w / 2.0 - text_width / 2.0,
        rect.y,
        &boss.name,
        style,
        scale,
    );
    let bar = Rect::new(
        rect.x,
        rect.y + FONT_HEIGHT as f32 * scale,
        rect.w,
        BOSS_BAR_HEIGHT * scale,
    );
    raster.fill_rect(bar, config.background_colour);
    let progress = if boss.progress.is_finite() {
        boss.progress.clamp(0.0, 1.0)
    } else {
        0.0
    };
    raster.fill_rect(Rect::new(bar.x, bar.y, bar.w * progress, bar.h), boss.colour);
    if config.border {
        raster.stroke_rounded_rect(
            bar,
            0.0,
            config.border_thickness * scale,
            config.border_colour,
            CornerClip::NONE,
        );
    }
}

fn draw_crosshair(raster: &mut HudRaster, config: &HudElementConfig, rect: Rect, scale: f32) {
    let colour = config.text_colour;
    let thickness = (config.crosshair_thickness * scale).max(1.0);
    let half = thickness / 2.0;
    let arm = config.crosshair_size * scale;
    let gap = config.crosshair_gap * scale;
    let (cx, cy) = rect.center();
    raster.fill_rect(Rect::new(cx - gap - arm, cy - half, arm, thickness), colour);
    raster.fill_rect(Rect::new(cx + gap, cy - half, arm, thickness), colour);
    raster.fill_rect(Rect::new(cx - half, cy - gap - arm, thickness, arm), colour);
    raster.fill_rect(Rect::new(cx - half, cy + gap, thickness, arm), colour);
    if config.crosshair_dot {
        raster.fill_rect(Rect::new(cx - half, cy - half, thickness, thickness), colour);
    }
}

fn draw_tab_list(
    raster: &mut HudRaster,
    state: &HudFrameState,
    config: &HudElementConfig,
    rect: Rect,
    scale: f32,
) {
    let row_height = FONT_HEIGHT as f32 * scale;
    let mut y = rect.y;
    let style = |colour: u32| TextStyle::new(colour).shadow(config.text_shadow);
    if !state.tab_header.is_empty() {
        let width = raster.text_width(&state.tab_header) as f32 * scale;
        raster.draw_text(
            rect.x + rect.w / 2.0 - width / 2.0,
            y,
            &state.tab_header,
            style(config.text_colour),
            scale,
        );
        y += row_height;
    }
    for row in state.tab_rows.iter().take(MAX_LIST_ROWS) {
        raster.draw_text(rect.x, y, &row.name, style(row.colour), scale);
        let ping = ping_label(row.ping);
        if !ping.is_empty() {
            let width = raster.text_width(&ping) as f32 * scale;
            raster.draw_text(
                rect.right() - width,
                y,
                &ping,
                style(config.text_colour),
                scale,
            );
        }
        y += row_height;
    }
    if !state.tab_footer.is_empty() {
        let width = raster.text_width(&state.tab_footer) as f32 * scale;
        raster.draw_text(
            rect.x + rect.w / 2.0 - width / 2.0,
            y,
            &state.tab_footer,
            style(config.text_colour),
            scale,
        );
    }
}

fn draw_potion_timers(
    raster: &mut HudRaster,
    state: &HudFrameState,
    config: &HudElementConfig,
    rect: Rect,
    scale: f32,
) {
    let row_height = (FONT_HEIGHT as f32 + 3.0) * scale;
    let bar_height = 2.0 * scale;
    for (index, effect) in state.potions.iter().take(MAX_LIST_ROWS).enumerate() {
        let y = rect.y + index as f32 * row_height;
        let style = TextStyle::new(effect.colour).shadow(config.text_shadow);
        raster.draw_text(rect.x, y, &effect.label(), style, scale);
        let bar = Rect::new(
            rect.x,
            y + FONT_HEIGHT as f32 * scale,
            rect.w,
            bar_height,
        );
        raster.fill_rect(bar, config.background_colour);
        raster.fill_rect(
            Rect::new(bar.x, bar.y, bar.w * effect.progress().clamp(0.0, 1.0), bar.h),
            effect.colour,
        );
    }
}

fn draw_keystrokes(
    raster: &mut HudRaster,
    state: &HudFrameState,
    config: &HudElementConfig,
    rect: Rect,
    scale: f32,
) {
    let box_size = config.box_size.max(1.0) * scale;
    let gap = KEYSTROKE_GAP * scale;
    let slots: [(usize, usize, f32); 5] = [
        (1, 0, box_size), // W
        (0, 1, box_size), // A
        (1, 1, box_size), // S
        (2, 1, box_size), // D
        (0, 2, box_size * 3.0 + gap * 2.0), // SPACE
    ];
    for (index, key) in state
        .keystrokes
        .iter()
        .take(MAX_LIST_ROWS)
        .enumerate()
    {
        // The fifth and later keys stack under the spacebar row.
        let (col, row, width) = match slots.get(index).copied() {
            Some(slot) => slot,
            None => (0, 3 + index - slots.len(), box_size),
        };
        let x = rect.x + col as f32 * (box_size + gap);
        let y = rect.y + row as f32 * (box_size + gap);
        let fill = if key.pressed {
            config.pressed_colour
        } else {
            config.background_colour
        };
        let box_rect = Rect::new(x, y, width, box_size);
        raster.fill_rect(box_rect, fill);
        if config.border {
            raster.stroke_rounded_rect(
                box_rect,
                0.0,
                config.border_thickness * scale,
                config.border_colour,
                CornerClip::NONE,
            );
        }
        let label_width = raster.text_width(&key.label) as f32 * scale;
        let style = TextStyle::new(config.text_colour).shadow(config.text_shadow);
        raster.draw_text(
            x + width / 2.0 - label_width / 2.0,
            y + (box_size - FONT_HEIGHT as f32 * scale) / 2.0,
            &key.label,
            style,
            scale,
        );
    }
}

/// Inventory cell side in HUD units.
pub const SLOT_SIZE: f32 = 18.0;
/// Gap between inventory cells in HUD units.
pub const SLOT_GAP: f32 = 1.0;

/// Width of `count` inventory cells in a row.
pub fn slot_row_width(count: usize) -> f32 {
    count as f32 * SLOT_SIZE + count.saturating_sub(1) as f32 * SLOT_GAP
}

const COOLDOWN_ICON: f32 = 16.0;
const COOLDOWN_ROW_HEIGHT: f32 = 20.0;
const WEATHER_WIDTH: f32 = 90.0;
const WEATHER_HEIGHT: f32 = 28.0;

/// Fill a disc by scanline: each row is one horizontal span.
fn fill_circle(raster: &mut HudRaster, cx: f32, cy: f32, radius: f32, argb: u32) {
    if radius <= 0.0 || !cx.is_finite() || !cy.is_finite() {
        return;
    }
    let top = (cy - radius).ceil() as i32;
    let bottom = (cy + radius).floor() as i32;
    for y in top..=bottom {
        let dy = y as f32 + 0.5 - cy;
        let half = (radius * radius - dy * dy).max(0.0).sqrt();
        if half > 0.0 {
            raster.fill_rect(Rect::new(cx - half, y as f32, half * 2.0, 1.0), argb);
        }
    }
}

/// Fill a ring sector starting at 12 o'clock and sweeping clockwise by
/// `sweep` of a full turn.
fn fill_ring_sweep(
    raster: &mut HudRaster,
    cx: f32,
    cy: f32,
    radius: f32,
    thickness: f32,
    sweep: f32,
    argb: u32,
) {
    let sweep = sweep.clamp(0.0, 1.0) * 360.0;
    if sweep <= 0.0 || radius <= 0.0 {
        return;
    }
    let inner = (radius - thickness).max(0.0);
    let left = (cx - radius).ceil() as i32;
    let right = (cx + radius).floor() as i32;
    let top = (cy - radius).ceil() as i32;
    let bottom = (cy + radius).floor() as i32;
    for y in top..=bottom {
        for x in left..=right {
            let dx = x as f32 + 0.5 - cx;
            let dy = y as f32 + 0.5 - cy;
            let distance = (dx * dx + dy * dy).sqrt();
            if distance > radius || distance < inner {
                continue;
            }
            let mut angle = dx.atan2(-dy).to_degrees();
            if angle < 0.0 {
                angle += 360.0;
            }
            if angle <= sweep {
                raster.fill_rect(Rect::new(x as f32, y as f32, 1.0, 1.0), argb);
            }
        }
    }
}

/// A 1 px line by DDA; used by the knockback graph.
fn draw_line(raster: &mut HudRaster, x0: f32, y0: f32, x1: f32, y1: f32, argb: u32) {
    let dx = x1 - x0;
    let dy = y1 - y0;
    let steps = dx.abs().max(dy.abs()).ceil().max(1.0) as usize;
    for step in 0..=steps {
        let t = step as f32 / steps as f32;
        raster.fill_rect(
            Rect::new((x0 + dx * t).floor(), (y0 + dy * t).floor(), 1.0, 1.0),
            argb,
        );
    }
}

/// Invert the RGB channels, keep alpha.
fn invert_rgb(argb: u32) -> u32 {
    (argb & 0xFF00_0000) | (!argb & 0x00FF_FFFF)
}

/// A finite fraction in `0..=1`; corrupt numbers read as zero.
fn unit(value: f32) -> f32 {
    if value.is_finite() {
        value.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

fn draw_ping(
    raster: &mut HudRaster,
    state: &HudFrameState,
    config: &HudElementConfig,
    rect: Rect,
    scale: f32,
) {
    let text = ping_text(state.ping, config.brackets);
    let text_width = raster.text_width(&text) as f32 * scale;
    let icon_width = if config.ping_icon_mode {
        (PING_BARS_WIDTH + PING_BARS_GAP) * scale
    } else {
        0.0
    };
    let x = rect.x + ((rect.w - icon_width - text_width) / 2.0).max(0.0);
    if config.ping_icon_mode {
        let tier = ping_tier(state.ping) as usize;
        let bottom = rect.y + rect.h / 2.0 + PING_BARS_HEIGHT * scale / 2.0;
        for bar in 0..PING_BARS {
            let height = (2.0 + bar as f32 * 3.0) * scale;
            let colour = if bar < tier {
                config.ping_icon_colour
            } else {
                config.ping_icon_background_colour
            };
            raster.fill_rect(
                Rect::new(
                    x + bar as f32 * PING_BAR_PITCH * scale,
                    bottom - height,
                    PING_BAR_WIDTH * scale,
                    height,
                ),
                colour,
            );
        }
    }
    let y = rect.y + (rect.h - FONT_HEIGHT as f32 * scale) / 2.0;
    let shadow = config.text_shadow;
    let mut pen = x + icon_width;
    if config.brackets {
        let body = format!("{}ms", state.ping);
        for (part, colour) in [
            ("[", config.ping_bracket_colour),
            (body.as_str(), config.text_colour),
            ("]", config.ping_bracket_colour),
        ] {
            raster.draw_text(
                pen,
                y,
                part,
                TextStyle::new(colour).shadow(shadow),
                scale,
            );
            pen += raster.text_width(part) as f32 * scale;
        }
    } else {
        raster.draw_text(
            pen,
            y,
            &text,
            TextStyle::new(config.text_colour).shadow(shadow),
            scale,
        );
    }
}

/// `"Speed 1.5s"`.
fn cooldown_text(cooldown: &Cooldown) -> String {
    format!("{} {}", cooldown.name, cooldown.remaining_label())
}

fn draw_cooldowns(
    raster: &mut HudRaster,
    state: &HudFrameState,
    config: &HudElementConfig,
    rect: Rect,
    scale: f32,
) {
    let style = TextStyle::new(config.text_colour).shadow(config.text_shadow);
    for (index, cooldown) in state.cooldowns.iter().take(MAX_LIST_ROWS).enumerate() {
        let y = rect.y + index as f32 * COOLDOWN_ROW_HEIGHT * scale;
        let centre = (rect.x + COOLDOWN_ICON / 2.0 * scale, y + COOLDOWN_ICON / 2.0 * scale);
        fill_circle(raster, centre.0, centre.1, 7.0 * scale, config.background_colour);
        fill_ring_sweep(
            raster,
            centre.0,
            centre.1,
            7.0 * scale,
            2.0 * scale,
            cooldown.progress(),
            cooldown.colour,
        );
        raster.draw_text(
            rect.x + (COOLDOWN_ICON + 4.0) * scale,
            y + (COOLDOWN_ICON - FONT_HEIGHT as f32) / 2.0 * scale,
            &cooldown_text(cooldown),
            style,
            scale,
        );
    }
}

fn draw_weather(
    raster: &mut HudRaster,
    state: &HudFrameState,
    config: &HudElementConfig,
    rect: Rect,
    scale: f32,
) {
    let rain = unit(state.weather_rain) * unit(config.rain_strength);
    let thunder = unit(state.weather_thunder);
    let style = TextStyle::new(config.text_colour).shadow(config.text_shadow);
    let label_height = FONT_HEIGHT as f32 * scale;
    let bar_height = 4.0 * scale;
    for (index, (label, value, colour)) in [
        ("Rain", rain, config.rain_colour),
        ("Thunder", thunder, config.text_colour),
    ]
    .into_iter()
    .enumerate()
    {
        let y = rect.y + index as f32 * (label_height + bar_height + 2.0 * scale);
        raster.draw_text(rect.x, y, label, style, scale);
        let bar = Rect::new(rect.x, y + label_height, rect.w, bar_height);
        raster.fill_rect(bar, config.background_colour);
        raster.fill_rect(
            Rect::new(bar.x, bar.y, bar.w * value.clamp(0.0, 1.0), bar.h),
            colour,
        );
    }
}

fn draw_saturation(
    raster: &mut HudRaster,
    state: &HudFrameState,
    config: &HudElementConfig,
    rect: Rect,
    scale: f32,
) {
    // Vanilla saturation tops out at 20.
    let saturation = if state.saturation.is_finite() {
        state.saturation.max(0.0)
    } else {
        0.0
    };
    let fraction = (saturation / 20.0).min(1.0);
    let style = TextStyle::new(config.text_colour).shadow(config.text_shadow);
    raster.draw_text(
        rect.x,
        rect.y,
        &format!("Saturation {saturation:.1}"),
        style,
        scale,
    );
    let bar = Rect::new(
        rect.x,
        rect.y + FONT_HEIGHT as f32 * scale,
        rect.w,
        5.0 * scale,
    );
    raster.fill_rect(bar, config.background_colour);
    let colour = if config.saturation_inverse {
        invert_rgb(config.saturation_colour)
    } else {
        config.saturation_colour
    };
    let filled = if config.saturation_inverse {
        bar.w * (1.0 - fraction)
    } else {
        bar.w * fraction
    };
    raster.fill_rect(Rect::new(bar.x, bar.y, filled, bar.h), colour);
}

/// One inventory cell: panel fill, 1 px frame, the item's initial and its count.
fn draw_item_slot(
    raster: &mut HudRaster,
    slot: &ItemSlot,
    panel: u32,
    rect: Rect,
    scale: f32,
) {
    // The highlight tint is the preview's marker for the `highlighted` flag.
    let fill = if slot.highlighted { 0x8000_FF00 } else { panel };
    raster.fill_rounded_rect(rect, 3.0 * scale, fill, CornerClip::NONE);
    raster.stroke_rounded_rect(
        rect,
        3.0 * scale,
        (1.0 * scale).max(1.0),
        0x9F00_0000,
        CornerClip::NONE,
    );
    let style = TextStyle::new(DEFAULT_TEXT_COLOUR).shadow(false);
    let initial = slot
        .name
        .chars()
        .next()
        .map(String::from)
        .unwrap_or_default();
    let initial_width = raster.text_width(&initial) as f32 * scale;
    raster.draw_text(
        rect.x + (rect.w - initial_width) / 2.0,
        rect.y + (rect.h - FONT_HEIGHT as f32 * scale) / 2.0,
        &initial,
        style,
        scale,
    );
    if slot.count > 1 {
        let count = slot.count.to_string();
        let count_width = raster.text_width(&count) as f32 * scale;
        raster.draw_text(
            rect.right() - count_width - scale,
            rect.bottom() - FONT_HEIGHT as f32 * scale,
            &count,
            style,
            scale,
        );
    }
}

fn draw_item_row(
    raster: &mut HudRaster,
    state: &HudFrameState,
    config: &HudElementConfig,
    rect: Rect,
    scale: f32,
    slots: usize,
) {
    for index in 0..slots.min(state.inventory_items.len()) {
        let x = rect.x + index as f32 * (SLOT_SIZE + SLOT_GAP) * scale;
        draw_item_slot(
            raster,
            &state.inventory_items[index],
            config.background_colour,
            Rect::new(x, rect.y, SLOT_SIZE * scale, SLOT_SIZE * scale),
            scale,
        );
    }
}

fn draw_hotbar(
    raster: &mut HudRaster,
    state: &HudFrameState,
    config: &HudElementConfig,
    rect: Rect,
    scale: f32,
) {
    for index in 0..9 {
        let x = rect.x + index as f32 * (SLOT_SIZE + SLOT_GAP) * scale;
        let slot_rect = Rect::new(x, rect.y, SLOT_SIZE * scale, SLOT_SIZE * scale);
        match state.inventory_items.get(index) {
            Some(slot) => draw_item_slot(raster, slot, config.background_colour, slot_rect, scale),
            None => raster.fill_rect(slot_rect, config.background_colour),
        }
    }
}

fn draw_inventory_hud(
    raster: &mut HudRaster,
    state: &HudFrameState,
    config: &HudElementConfig,
    rect: Rect,
    scale: f32,
) {
    for row in 0..3 {
        for column in 0..9 {
            let index = row * 9 + column;
            let x = rect.x + column as f32 * (SLOT_SIZE + SLOT_GAP) * scale;
            let y = rect.y + row as f32 * (SLOT_SIZE + SLOT_GAP) * scale;
            let slot_rect = Rect::new(x, y, SLOT_SIZE * scale, SLOT_SIZE * scale);
            match state.inventory_items.get(index) {
                Some(slot) => {
                    draw_item_slot(raster, slot, config.background_colour, slot_rect, scale)
                }
                None => raster.fill_rect(slot_rect, config.background_colour),
            }
        }
    }
}

fn draw_tooltip(
    raster: &mut HudRaster,
    state: &HudFrameState,
    config: &HudElementConfig,
    rect: Rect,
    scale: f32,
) {
    let Some(tooltip) = &state.tooltip else { return };
    raster.fill_rounded_rect(rect, 2.0 * scale, config.background_colour, CornerClip::NONE);
    raster.stroke_rounded_rect(
        rect,
        2.0 * scale,
        (1.0 * scale).max(1.0),
        config.border_colour,
        CornerClip::NONE,
    );
    let pad = 4.0 * scale;
    let style = TextStyle::new(config.text_colour).shadow(config.text_shadow);
    raster.draw_text(rect.x + pad, rect.y + pad, &tooltip.title, style, scale);
    for (index, line) in tooltip.lines.iter().take(MAX_LIST_ROWS).enumerate() {
        raster.draw_text(
            rect.x + pad,
            rect.y + pad + (index as f32 + 1.0) * FONT_HEIGHT as f32 * scale,
            line,
            style,
            scale,
        );
    }
}

fn draw_locator_bar(
    raster: &mut HudRaster,
    state: &HudFrameState,
    config: &HudElementConfig,
    rect: Rect,
    scale: f32,
) {
    let bar = Rect::new(
        rect.x,
        rect.y + (rect.h - 6.0 * scale) / 2.0,
        rect.w,
        6.0 * scale,
    );
    raster.fill_rounded_rect(bar, 3.0 * scale, config.background_colour, CornerClip::NONE);
    raster.stroke_rounded_rect(
        bar,
        3.0 * scale,
        (1.0 * scale).max(1.0),
        config.border_colour,
        CornerClip::NONE,
    );
    // The centre tick is straight ahead.
    raster.fill_rect(
        Rect::new(rect.x + rect.w / 2.0 - 0.5 * scale, bar.y - scale, scale, bar.h + 2.0 * scale),
        config.text_colour,
    );
    let half = (rect.w / 2.0 - 4.0 * scale).max(0.0);
    for locator in state.locators.iter().take(MAX_LIST_ROWS) {
        let bearing = if locator.bearing.is_finite() {
            locator.bearing
        } else {
            0.0
        };
        let x = rect.x + rect.w / 2.0 + (bearing / 90.0).clamp(-1.0, 1.0) * half;
        fill_circle(raster, x, bar.y + bar.h / 2.0, 2.0 * scale, locator.colour);
    }
}

/// Minimap side in HUD units: 8 px per chunk at zoom 1, clamped to a
/// reasonable panel size.
fn minimap_size(config: &HudElementConfig) -> (f32, f32) {
    let zoom = config.map_zoom.clamp(1.0, 2.0);
    (
        (config.map_width * 8.0 * zoom).clamp(32.0, 256.0),
        (config.map_height * 8.0 * zoom).clamp(32.0, 256.0),
    )
}

fn draw_minimap(
    raster: &mut HudRaster,
    state: &HudFrameState,
    config: &HudElementConfig,
    rect: Rect,
    scale: f32,
) {
    // Lunar's minimap body is not in the available jar slice: this is a
    // software map surface with the documented markers/compass/coords, not a
    // claim about Lunar's exact terrain palette.
    raster.fill_rect(rect, 0xFF10_1810);
    let zoom = config.map_zoom.clamp(1.0, 2.0);
    let step = (8.0 * zoom * scale).max(4.0);
    let grid = 0x30FF_FFFF;
    let mut x = rect.x + step;
    while x < rect.right() - 1.0 {
        raster.fill_rect(Rect::new(x, rect.y, 1.0, rect.h), grid);
        x += step;
    }
    let mut y = rect.y + step;
    while y < rect.bottom() - 1.0 {
        raster.fill_rect(Rect::new(rect.x, y, rect.w, 1.0), grid);
        y += step;
    }
    let span_x = (config.map_width * 8.0).max(1.0);
    let span_z = (config.map_height * 8.0).max(1.0);
    for marker in state.minimap_entities.iter().take(MAX_LIST_ROWS) {
        if !marker.x.is_finite() || !marker.z.is_finite() {
            continue;
        }
        let px = rect.x + rect.w / 2.0 + (marker.x / span_x).clamp(-1.0, 1.0) * rect.w / 2.0;
        let py = rect.y + rect.h / 2.0 + (marker.z / span_z).clamp(-1.0, 1.0) * rect.h / 2.0;
        fill_circle(raster, px, py, 1.5 * scale, marker.colour);
    }
    // Player marker at the centre.
    let (cx, cy) = rect.center();
    raster.fill_rect(Rect::new(cx - scale, cy - 3.0 * scale, 2.0 * scale, 6.0 * scale), 0xFFFF_FFFF);
    raster.fill_rect(Rect::new(cx - 3.0 * scale, cy - scale, 6.0 * scale, 2.0 * scale), 0xFFFF_FFFF);
    let style = TextStyle::new(0xFFFF_FFFF).shadow(true);
    let letter = |raster: &HudRaster, text: &str| raster.text_width(text) as f32 * scale;
    if rect.w >= 24.0 && rect.h >= 24.0 {
        let line = FONT_HEIGHT as f32 * scale;
        raster.draw_text(
            cx - letter(raster, "N") / 2.0,
            rect.y + scale,
            "N",
            style,
            scale,
        );
        raster.draw_text(
            rect.right() - letter(raster, "E") - scale,
            cy - line / 2.0,
            "E",
            style,
            scale,
        );
        raster.draw_text(
            rect.x + scale,
            cy - line / 2.0,
            "W",
            style,
            scale,
        );
        // South is implied: the coordinate readout owns the bottom edge.
        let coords = format!(
            "{} {} {}",
            state.coords.0.floor() as i64,
            state.coords.1.floor() as i64,
            state.coords.2.floor() as i64
        );
        let coords_width = letter(raster, &coords);
        if coords_width + 4.0 * scale <= rect.w {
            raster.draw_text(
                rect.x + (rect.w - coords_width) / 2.0,
                rect.bottom() - line - scale,
                &coords,
                style,
                scale,
            );
        }
    }
}

fn draw_knockback_graph(
    raster: &mut HudRaster,
    state: &HudFrameState,
    config: &HudElementConfig,
    rect: Rect,
    scale: f32,
) {
    let plot = Rect::new(
        rect.x + 1.0,
        rect.y + 1.0,
        (rect.w - 2.0).max(0.0),
        (rect.h - 2.0).max(0.0),
    );
    raster.fill_rect(plot, config.graph_background_colour);
    raster.stroke_rounded_rect(rect, 0.0, 1.0, config.graph_border_colour, CornerClip::NONE);
    if plot.w < 2.0 || plot.h < 2.0 {
        return;
    }
    raster.fill_rect(
        Rect::new(plot.x, plot.y + plot.h / 2.0, plot.w, 1.0),
        config.graph_border_colour,
    );
    let samples: Vec<f32> = state
        .knockback_samples
        .iter()
        .take(MAX_LIST_ROWS)
        .map(|sample| if sample.is_finite() { sample.max(0.0) } else { 0.0 })
        .collect();
    if samples.is_empty() {
        return;
    }
    let maximum = samples.iter().copied().fold(0.0f32, f32::max).max(0.001);
    let point = |index: usize| -> (f32, f32) {
        let x = if samples.len() > 1 {
            plot.x + index as f32 / (samples.len() - 1) as f32 * plot.w
        } else {
            plot.x + plot.w / 2.0
        };
        let y = plot.bottom() - 1.0 - samples[index] / maximum * (plot.h - 2.0);
        (x, y)
    };
    for index in 1..samples.len() {
        let (x0, y0) = point(index - 1);
        let (x1, y1) = point(index);
        draw_line(raster, x0, y0, x1, y1, config.graph_colour);
    }
    let hit = samples
        .iter()
        .enumerate()
        .max_by(|left, right| left.1.total_cmp(right.1))
        .map(|(index, _)| index)
        .unwrap_or(0);
    let (hit_x, hit_y) = point(hit);
    fill_circle(raster, hit_x, hit_y, 2.0 * scale, config.graph_hit_colour);
}

/// `"Jump 120ms (ideal 90ms)"`.
fn jump_timing_title(timing: JumpTiming) -> String {
    format!("Jump {}ms (ideal {}ms)", timing.actual_ms, timing.ideal_ms)
}

fn draw_jump_timing(
    raster: &mut HudRaster,
    state: &HudFrameState,
    config: &HudElementConfig,
    rect: Rect,
    scale: f32,
) {
    let Some(timing) = state.jump_timing else { return };
    let style = TextStyle::new(config.text_colour).shadow(config.text_shadow);
    raster.draw_text(rect.x, rect.y, &jump_timing_title(timing), style, scale);
    let bar = Rect::new(
        rect.x,
        rect.y + FONT_HEIGHT as f32 * scale + 2.0 * scale,
        rect.w,
        6.0 * scale,
    );
    raster.fill_rect(bar, config.background_colour);
    let span = (timing.ideal_ms.max(timing.actual_ms) as f32 * 1.5).max(50.0);
    let zone_x = bar.w * (timing.ideal_ms as f32 * 0.9 / span).clamp(0.0, 1.0);
    let zone_w = bar.w * (timing.ideal_ms as f32 * 0.2 / span).clamp(0.0, 1.0);
    raster.fill_rect(Rect::new(bar.x + zone_x, bar.y, zone_w, bar.h), 0x8000_FF00);
    let marker_x = bar.w * (timing.actual_ms as f32 / span).clamp(0.0, 1.0);
    raster.fill_rect(
        Rect::new(bar.x + marker_x - scale, bar.y - scale, 2.0 * scale, bar.h + 2.0 * scale),
        config.text_colour,
    );
}

/// `"REC 01:23"`.
fn replay_label(state: &HudFrameState) -> String {
    format!(
        "REC {}",
        clock(state.replay_secs.min(u32::MAX as u64) as u32)
    )
}

fn draw_replay_indicator(
    raster: &mut HudRaster,
    state: &HudFrameState,
    config: &HudElementConfig,
    rect: Rect,
    scale: f32,
) {
    if !state.replay_recording {
        return;
    }
    fill_circle(raster, rect.x + 2.5 * scale, rect.y + rect.h / 2.0, 2.5 * scale, 0xFFFF_0000);
    let style = TextStyle::new(config.text_colour).shadow(config.text_shadow);
    raster.draw_text(
        rect.x + 8.0 * scale,
        rect.y + (rect.h - FONT_HEIGHT as f32 * scale) / 2.0,
        &replay_label(state),
        style,
        scale,
    );
}

/// Draw every enabled element in [`HudElementKind::ALL`] order.
pub fn render_hud(
    raster: &mut HudRaster,
    state: &HudFrameState,
    config: &HudConfig,
    layout: &HudLayoutConfig,
) -> Vec<(HudElementKind, ElementLayout)> {
    let mut drawn = Vec::new();
    for kind in HudElementKind::ALL {
        let Some(element) = config.element(kind) else { continue };
        if !element.enabled {
            continue;
        }
        if let Some(resolved) = render_element(raster, kind, state, element, layout) {
            drawn.push((kind, resolved));
        }
    }
    drawn
}
