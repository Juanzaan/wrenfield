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
//!   [`ojbs_core::hud_layout`] and drawing for the supported element subset.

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

/// An RGBA8 canvas with a 1.8.9 text renderer attached.
#[derive(Debug, Clone)]
pub struct HudRaster {
    image: RgbaImage,
    font: FontRenderer,
    time: f64,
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
    pub colour: u32,
}

impl PotionEffect {
    pub fn new(name: impl Into<String>, amplifier: u32, duration_secs: u32) -> Self {
        PotionEffect {
            name: name.into(),
            amplifier,
            duration_secs,
            colour: DEFAULT_TEXT_COLOUR,
        }
    }

    pub fn with_colour(mut self, colour: u32) -> Self {
        self.colour = colour;
        self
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
}

impl TeamRow {
    pub fn new(name: impl Into<String>, colour: u32) -> Self {
        TeamRow {
            name: name.into(),
            colour,
            ping: None,
        }
    }

    pub fn with_ping(mut self, ping: i32) -> Self {
        self.ping = Some(ping);
        self
    }

    pub fn label(&self) -> String {
        match self.ping {
            Some(ping) => format!("{} {}ms", self.name, ping),
            None => self.name.clone(),
        }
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
}

impl HudElementKind {
    pub const ALL: [HudElementKind; 11] = [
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
        }
    }

    /// The row in `research/data/lunar-hud-defaults.json`, when the element
    /// has one. Watermark, team view and chat are not HUD-framework elements
    /// in that table, so they keep documented fallbacks.
    pub const fn lunar_id(self) -> Option<&'static str> {
        match self {
            HudElementKind::Watermark | HudElementKind::TeamView | HudElementKind::Chat => None,
            HudElementKind::Fps => Some("FPS"),
            HudElementKind::Cps => Some("CPS"),
            HudElementKind::Coordinates => Some("COORDINATES"),
            HudElementKind::Direction => Some("DIRECTION_HUD"),
            HudElementKind::Ping => Some("PING_HUD"),
            HudElementKind::PotionEffects => Some("class:Potioneffects4"),
            HudElementKind::ArmourStatus => Some("class:ArmorStatusHud"),
            HudElementKind::Scoreboard => Some("SCOREBOARD"),
        }
    }

    /// Anchor used when the Lunar table has no row: the classic placement of
    /// the element (watermark top-left, team view top-right like the bedwars
    /// team display, chat bottom-left like vanilla chat).
    pub const fn fallback_anchor(self) -> HudAnchor {
        match self {
            HudElementKind::TeamView => HudAnchor::TopRight,
            HudElementKind::Chat => HudAnchor::BottomLeft,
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
            dy: 0.0,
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
        config.dx = number("dx").map(|value| value as f32).unwrap_or(0.0);
        config.dy = number("dy").map(|value| value as f32).unwrap_or(0.0);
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

/// The text lines one element draws for a frame, empty when the element hides.
pub fn element_lines(kind: HudElementKind, state: &HudFrameState) -> Vec<HudLine> {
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
    let lines = element_lines(kind, state);
    if lines.is_empty() {
        return None;
    }
    let width = lines
        .iter()
        .map(|line| raster.text_width(&line.text))
        .max()
        .unwrap_or(0) as f32;
    let height = lines.len() as f32 * FONT_HEIGHT as f32;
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
        let text_width = raster.text_width(&line.text) as f32 * resolved.scale;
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
        raster.draw_text(x, y, &line.text, style, resolved.scale);
    }
    Some(resolved)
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
