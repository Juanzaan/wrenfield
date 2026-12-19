//! Minecraft 1.8.9-style bitmap font layout with a TTF-backed alpha atlas.
//!
//! 1.8.9 draws text from an 8x8 glyph sheet (`ascii.png`) using a fixed
//! per-glyph advance table, an 8 px ascent, a 9 px line height, `§`
//! formatting codes and a 1 px drop shadow. This module reproduces that
//! layout exactly ([`FontMetrics`]) and pairs it with glyph bitmaps
//! rasterised from a TTF through `fontdue`, packed into one alpha atlas
//! ([`FontAtlas`]).
//!
//! The ASCII advance table is the 1.8.9 table: advance = rightmost ink column
//! + 2 (ink width plus one spacing column) measured from
//! `assets/minecraft/textures/font/ascii.png`, with space fixed at 4 and `§`
//! at -1 (consumed, never drawn). Characters outside the ASCII table fall back
//! to a 9 px cell, matching the unicode glyph cell of the vanilla renderer.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use fontdue::{Font, FontSettings};

/// Height of one text line in 1.8.9 (`FontRenderer.FONT_HEIGHT`).
pub const FONT_HEIGHT: i32 = 9;
/// Glyph cell ascent: the baseline sits 8 px below the top of a text line.
pub const ASCENT: i32 = 8;
/// Width of one glyph cell in `ascii.png`.
pub const GLYPH_SIZE: u32 = 8;
/// Vanilla's hard-coded advance for `' '` (`FontRenderer#getCharWidth`).
pub const SPACE_WIDTH: i32 = 4;
/// Advance for characters outside the ASCII table (the unicode 9 px cell).
pub const UNICODE_WIDTH: i32 = 9;
/// Bold text advances one extra pixel per glyph.
pub const BOLD_EXTRA: i32 = 1;
/// The drop shadow is the same text at +1,+1.
pub const SHADOW_OFFSET: i32 = 1;
/// Row of the underline, relative to the top of the text line.
pub const UNDERLINE_Y: i32 = 8;
/// Row of the strikethrough, relative to the top of the text line.
pub const STRIKE_Y: i32 = 4;
/// Italic lean: one pixel of shear per this many rows of glyph height.
pub const ITALIC_SHEAR_DIVISOR: u32 = 4;
/// The formatting escape character.
pub const SECTION_SIGN: char = '\u{a7}';

/// 1.8.9's 16 colour codes, `§0`..`§f`, as RGB.
pub const COLOUR_CODES: [u32; 16] = [
    0x000000, 0x0000AA, 0x00AA00, 0x00AAAA, 0xAA0000, 0xAA00AA, 0xFFAA00, 0xAAAAAA, 0x555555,
    0x5555FF, 0x55FF55, 0x55FFFF, 0xFF5555, 0xFF55FF, 0xFFFF55, 0xFFFFFF,
];

/// Advance widths for ASCII `32..=126`, indexed by `c as usize - 32`.
///
/// Measured from 1.8.9's `ascii.png` (8 px cells, advance = rightmost ink
/// column + 2). Space is the one special case in `FontRenderer#getCharWidth`
/// and is fixed at 4 regardless of its empty glyph.
pub const ASCII_WIDTHS: [u8; 95] = [
    // 32..=47  " !\"#$%&'()*+,-./"
    4, 2, 5, 6, 6, 6, 6, 3, 5, 5, 5, 6, 2, 6, 2, 6,
    // 48..=63  "0123456789:;<=>?"
    6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 2, 2, 5, 6, 5, 6,
    // 64..=79  "@ABCDEFGHIJKLMNO"
    7, 6, 6, 6, 6, 6, 6, 6, 6, 4, 6, 6, 6, 6, 6, 6,
    // 80..=95  "PQRSTUVWXYZ[\\]^"
    6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 4, 6, 4, 6,
    // 96..=111 "`abcdefghijklmno"
    3, 6, 6, 6, 6, 6, 5, 6, 6, 2, 6, 5, 3, 6, 6, 6,
    // 112..=126 "pqrstuvwxyz{|}~"
    6, 6, 6, 6, 4, 6, 6, 6, 6, 6, 6, 5, 2, 5, 7,
];

/// 1.8.9 advance metrics: the ASCII table plus the unicode fallback cell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FontMetrics {
    widths: [u8; 95],
    /// Advance used for every character outside ASCII `32..=126`.
    pub unicode_width: i32,
}

impl FontMetrics {
    /// The exact 1.8.9 `FontRenderer` metrics.
    pub const VANILLA_189: FontMetrics = FontMetrics {
        widths: ASCII_WIDTHS,
        unicode_width: UNICODE_WIDTH,
    };

    /// Advance of one character, before bold expansion.
    ///
    /// `§` is -1 (vanilla: consumed by the formatter, never drawn), control
    /// characters are 0, space is 4, ASCII comes from the table and anything
    /// else uses [`Self::unicode_width`].
    pub fn char_width(&self, c: char) -> i32 {
        match c {
            SECTION_SIGN => -1,
            ' ' => SPACE_WIDTH,
            c if c.is_control() => 0,
            c if (' '..='~').contains(&c) => self.widths[c as usize - 32] as i32,
            _ => self.unicode_width,
        }
    }

    /// Advance of one visible character under a formatting state.
    fn visible_width(&self, c: char, state: &FormatState) -> i32 {
        let width = self.char_width(c);
        if width > 0 && state.bold {
            width + BOLD_EXTRA
        } else {
            width
        }
    }

    /// Width of a string in 1.8.9 pixels: formatting codes are consumed,
    /// bold adds 1 px per visible character, obfuscation keeps the width of
    /// the character it replaces.
    pub fn string_width(&self, text: &str) -> i32 {
        let mut state = FormatState::default();
        let mut width = 0;
        let mut chars = text.chars();
        while let Some(c) = chars.next() {
            if c == SECTION_SIGN {
                if let Some(code) = chars.next() {
                    if !state.apply(code) {
                        width += self.visible_width(code, &state);
                    }
                }
                continue;
            }
            width += self.visible_width(c, &state);
        }
        width
    }

    /// Longest prefix of `text` that fits in `max_width` pixels.
    ///
    /// Formatting codes are kept (they are zero width) and the prefix stops
    /// before the first visible character that would overflow, matching
    /// `FontRenderer#trimStringToWidth`.
    pub fn trim_string(&self, text: &str, max_width: i32) -> String {
        let mut state = FormatState::default();
        let mut width = 0;
        let mut out = String::new();
        let mut chars = text.chars();
        while let Some(c) = chars.next() {
            if c == SECTION_SIGN {
                if let Some(code) = chars.next() {
                    let known = state.apply(code);
                    out.push(c);
                    out.push(code);
                    if !known {
                        width += self.visible_width(code, &state);
                    }
                }
                continue;
            }
            let w = self.visible_width(c, &state);
            if width + w > max_width {
                break;
            }
            out.push(c);
            width += w;
        }
        out
    }

    /// Word-wrap `text` to `max_width`, at most `max_lines` lines.
    ///
    /// Wrapping happens at spaces where possible (the trailing space is
    /// dropped), splits an over-long word at the width limit like vanilla,
    /// honours explicit `\n`, and carries the active `§` formatting prefix
    /// onto every new line. When the text does not fit in `max_lines` the last
    /// kept line is trimmed and ends in `...`.
    pub fn wrap_text(&self, text: &str, max_width: i32, max_lines: usize) -> Vec<String> {
        if max_lines == 0 {
            return Vec::new();
        }
        if text.is_empty() {
            return vec![String::new()];
        }
        let max_width = max_width.max(1);
        let chars: Vec<char> = text.chars().collect();
        let mut lines: Vec<String> = Vec::new();
        let mut line = String::new();
        let mut line_width = 0;
        let mut last_space: Option<(usize, i32, String, i32)> = None;
        let mut state = FormatState::default();

        let mut i = 0;
        while i < chars.len() {
            let c = chars[i];
            if c == '\n' {
                lines.push(std::mem::take(&mut line));
                line_width = 0;
                last_space = None;
                line.push_str(&state.active_prefix());
                i += 1;
                continue;
            }
            if c == SECTION_SIGN && i + 1 < chars.len() {
                let code = chars[i + 1];
                let known = state.apply(code);
                line.push(SECTION_SIGN);
                line.push(code);
                if !known {
                    // Unknown code: the code character renders as text.
                    line_width += self.visible_width(code, &state);
                }
                i += 2;
                continue;
            }
            let w = self.visible_width(c, &state);
            let mut broke = false;
            if line_width > 0 && line_width + w > max_width {
                broke = true;
                if let Some((idx, width_at_space, space_prefix, space_width)) = last_space.take() {
                    let tail = line.split_off(idx);
                    line.pop(); // the space itself
                    let tail_width = line_width - width_at_space;
                    if width_at_space > space_width {
                        lines.push(std::mem::take(&mut line));
                    } else {
                        // Nothing visible before the space: drop the codes and
                        // start the next line at the word itself.
                        line.clear();
                    }
                    line.push_str(&space_prefix);
                    line.push_str(&tail);
                    line_width = tail_width;
                } else {
                    lines.push(std::mem::take(&mut line));
                    line.push_str(&state.active_prefix());
                    line_width = 0;
                }
            }
            if broke && c == ' ' {
                // The space that caused the wrap is consumed by the break.
                i += 1;
                continue;
            }
            line.push(c);
            line_width += w;
            if c == ' ' {
                last_space = Some((line.len(), line_width, state.active_prefix(), w));
            }
            i += 1;
        }
        if line_width > 0 {
            lines.push(line);
        }

        if lines.len() > max_lines {
            lines.truncate(max_lines);
            if let Some(last) = lines.last_mut() {
                const ELLIPSIS: &str = "...";
                let avail = max_width - self.string_width(ELLIPSIS);
                *last = self.trim_string(last, avail.max(1));
                last.push_str(ELLIPSIS);
            }
        }
        lines
    }
}

impl Default for FontMetrics {
    fn default() -> Self {
        Self::VANILLA_189
    }
}

/// Advance of one character in the 1.8.9 font, before bold expansion.
pub fn char_width(c: char) -> i32 {
    FontMetrics::VANILLA_189.char_width(c)
}

/// Width of a string in 1.8.9 pixels, formatting codes included.
pub fn string_width(text: &str) -> i32 {
    FontMetrics::VANILLA_189.string_width(text)
}

/// The formatting state of a `§`-coded string.
///
/// 1.8.9 colour codes change only the colour; styles persist until `§r` (in
/// later versions a colour code resets styles, in 1.8.9 it does not).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FormatState {
    /// RGB set by the last `§0`..`§f`, if any.
    pub colour: Option<u32>,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub strike: bool,
    pub obfuscated: bool,
}

impl FormatState {
    /// Apply one formatting code. Returns false when the code is unknown and
    /// the state was left untouched.
    pub fn apply(&mut self, code: char) -> bool {
        match code.to_ascii_lowercase() {
            c @ ('0'..='9' | 'a'..='f') => {
                self.colour = colour_code_rgb(c);
                true
            }
            'k' => {
                self.obfuscated = true;
                true
            }
            'l' => {
                self.bold = true;
                true
            }
            'm' => {
                self.strike = true;
                true
            }
            'n' => {
                self.underline = true;
                true
            }
            'o' => {
                self.italic = true;
                true
            }
            'r' => {
                *self = Self::default();
                true
            }
            _ => false,
        }
    }

    /// Resolve a draw colour: the base alpha with the code's RGB, if any.
    pub fn resolve_colour(&self, base: u32) -> u32 {
        match self.colour {
            Some(rgb) => (base & 0xFF00_0000) | rgb,
            None => base,
        }
    }

    /// The `§` codes that reproduce this state on a fresh line, in the order
    /// colour, `k`, `l`, `m`, `n`, `o`.
    pub fn active_prefix(&self) -> String {
        let mut out = String::new();
        if let Some(rgb) = self.colour {
            if let Some(index) = COLOUR_CODES.iter().position(|&c| c == rgb) {
                out.push(SECTION_SIGN);
                out.push(char::from_digit(index as u32, 16).unwrap_or('f'));
            }
        }
        for (flag, code) in [
            (self.obfuscated, 'k'),
            (self.bold, 'l'),
            (self.strike, 'm'),
            (self.underline, 'n'),
            (self.italic, 'o'),
        ] {
            if flag {
                out.push(SECTION_SIGN);
                out.push(code);
            }
        }
        out
    }
}

/// RGB of a `§0`..`§f` colour code (case-insensitive).
pub fn colour_code_rgb(code: char) -> Option<u32> {
    let c = code.to_ascii_lowercase();
    if c.is_ascii_hexdigit() {
        COLOUR_CODES[c.to_digit(16)? as usize].into()
    } else {
        None
    }
}

/// The drop-shadow colour: each RGB channel quartered, alpha kept
/// (1.8.9's `(colour & 0xFCFCFC) >> 2`).
pub fn shadow_colour(colour: u32) -> u32 {
    (colour & 0xFF00_0000) | ((colour & 0x00FC_FCFC) >> 2)
}

/// Multiply a colour's alpha by `alpha / 255`.
pub fn multiply_alpha(colour: u32, alpha: u8) -> u32 {
    let a = ((colour >> 24) & 0xFF) * alpha as u32 / 255;
    (a << 24) | (colour & 0x00FF_FFFF)
}

/// 1.8.9 forces text opaque when no alpha bits were supplied.
pub fn normalize_colour(colour: u32) -> u32 {
    if colour & 0xFC00_0000 == 0 {
        colour | 0xFF00_0000
    } else {
        colour
    }
}

/// Horizontal shear of an italic glyph at one bitmap row.
pub fn italic_offset(row: u32, height: u32) -> i32 {
    if height == 0 {
        return 0;
    }
    (height.saturating_sub(row) / ITALIC_SHEAR_DIVISOR) as i32
}

/// A rasterised glyph placed in the atlas.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Glyph {
    pub ch: char,
    /// Atlas origin of the glyph bitmap.
    pub atlas_x: u16,
    pub atlas_y: u16,
    pub width: u8,
    pub height: u8,
    /// Bitmap offset from the pen position (line top-left) to the glyph's
    /// top-left pixel.
    pub offset_x: i8,
    pub offset_y: i8,
}

/// One alpha atlas holding every rasterised glyph.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FontAtlas {
    width: u32,
    height: u32,
    alpha: Vec<u8>,
    glyphs: BTreeMap<char, Glyph>,
}

/// The atlas is 256 px wide; glyph rows stack downward.
pub const ATLAS_WIDTH: u32 = 256;
/// Hard ceiling on atlas height so a pathological font cannot grow forever.
pub const MAX_ATLAS_HEIGHT: u32 = 4096;
const ATLAS_PADDING: u32 = 1;

impl FontAtlas {
    /// Rasterise `chars` from a TTF at `px` pixels and pack them.
    ///
    /// Glyph bitmaps keep their natural size and bearings; advances come from
    /// [`FontMetrics`] at draw time. Characters with an empty bitmap (space)
    /// are not stored.
    pub fn from_ttf(
        ttf: &[u8],
        px: f32,
        chars: impl IntoIterator<Item = char>,
    ) -> Result<Self, FontError> {
        if !px.is_finite() || px <= 0.0 {
            return Err(FontError::InvalidFont(format!("invalid pixel size {px}")));
        }
        let font = Font::from_bytes(ttf, FontSettings::default())
            .map_err(|reason| FontError::InvalidFont(reason.to_string()))?;
        let unique: BTreeSet<char> = chars.into_iter().filter(|c| !c.is_control()).collect();

        let mut packer = ShelfPacker::new(ATLAS_WIDTH);
        let mut placements = Vec::new();
        for ch in unique {
            let (metrics, bitmap) = font.rasterize(ch, px);
            if metrics.width == 0 || metrics.height == 0 {
                continue;
            }
            let (w, h) = (metrics.width as u32, metrics.height as u32);
            let offset_y = ASCENT - (metrics.ymin + metrics.height as i32);
            // Glyph fields are 8-bit to keep the atlas compact; a huge
            // rasterisation request fails closed instead of truncating.
            if w > u8::MAX as u32
                || h > u8::MAX as u32
                || metrics.xmin < i8::MIN as i32
                || metrics.xmin > i8::MAX as i32
                || offset_y < i8::MIN as i32
                || offset_y > i8::MAX as i32
            {
                return Err(FontError::GlyphTooLarge { ch });
            }
            let Some((x, y)) = packer.place(w, h) else {
                return Err(FontError::AtlasFull { ch });
            };
            placements.push((ch, x, y, metrics, bitmap));
        }

        let height = packer.height().max(1);
        let mut alpha = vec![0u8; (ATLAS_WIDTH * height) as usize];
        let mut glyphs = BTreeMap::new();
        for (ch, x, y, metrics, bitmap) in placements {
            for row in 0..metrics.height {
                let src = &bitmap[row * metrics.width..(row + 1) * metrics.width];
                let dst = (y as usize + row) * ATLAS_WIDTH as usize + x as usize;
                alpha[dst..dst + metrics.width].copy_from_slice(src);
            }
            glyphs.insert(
                ch,
                Glyph {
                    ch,
                    atlas_x: x as u16,
                    atlas_y: y as u16,
                    width: metrics.width as u8,
                    height: metrics.height as u8,
                    offset_x: metrics.xmin as i8,
                    offset_y: (ASCENT - (metrics.ymin + metrics.height as i32)) as i8,
                },
            );
        }
        Ok(FontAtlas { width: ATLAS_WIDTH, height, alpha, glyphs })
    }

    pub fn width(&self) -> u32 {
        self.width
    }

    pub fn height(&self) -> u32 {
        self.height
    }

    /// The full alpha atlas, row-major, `width * height` bytes.
    pub fn alpha(&self) -> &[u8] {
        &self.alpha
    }

    /// Alpha of one atlas pixel, if in bounds.
    pub fn pixel(&self, x: u32, y: u32) -> Option<u8> {
        if x < self.width && y < self.height {
            Some(self.alpha[(y * self.width + x) as usize])
        } else {
            None
        }
    }

    pub fn glyph(&self, ch: char) -> Option<&Glyph> {
        self.glyphs.get(&ch)
    }

    /// Every stored glyph, ordered by character.
    pub fn glyphs(&self) -> impl Iterator<Item = &Glyph> {
        self.glyphs.values()
    }

    pub fn glyph_count(&self) -> usize {
        self.glyphs.len()
    }
}

/// Shelf packer: glyphs go left to right, then a new row below.
struct ShelfPacker {
    width: u32,
    x: u32,
    y: u32,
    row_height: u32,
}

impl ShelfPacker {
    fn new(width: u32) -> Self {
        ShelfPacker { width, x: 0, y: 0, row_height: 0 }
    }

    fn place(&mut self, w: u32, h: u32) -> Option<(u32, u32)> {
        if w > self.width {
            return None;
        }
        if self.x + w > self.width {
            self.y += self.row_height + ATLAS_PADDING;
            self.x = 0;
            self.row_height = 0;
        }
        if self.y + h > MAX_ATLAS_HEIGHT {
            return None;
        }
        let pos = (self.x, self.y);
        self.x += w + ATLAS_PADDING;
        self.row_height = self.row_height.max(h);
        Some(pos)
    }

    fn height(&self) -> u32 {
        self.y + self.row_height
    }
}

/// A font loading or atlas packing failure.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FontError {
    /// `fontdue` could not parse the TTF/OTF bytes, or the request is invalid.
    InvalidFont(String),
    /// The atlas hit [`MAX_ATLAS_HEIGHT`] before this glyph was placed.
    AtlasFull { ch: char },
    /// The rasterised glyph does not fit the atlas's 8-bit glyph fields.
    GlyphTooLarge { ch: char },
}

impl fmt::Display for FontError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            FontError::InvalidFont(reason) => write!(f, "invalid font: {reason}"),
            FontError::AtlasFull { ch } => {
                write!(f, "font atlas full before placing {ch:?}")
            }
            FontError::GlyphTooLarge { ch } => {
                write!(f, "glyph {ch:?} is too large for the atlas cell")
            }
        }
    }
}

impl std::error::Error for FontError {}

/// Kind of primitive emitted by [`FontRenderer::draw_string`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QuadKind {
    /// A glyph bitmap; look up [`TextQuad::glyph`] in the atlas.
    Glyph,
    /// A 1 px underline, `width` pixels long.
    Underline,
    /// A 1 px strikethrough, `width` pixels long.
    Strike,
}

/// One draw primitive emitted by a text layout.
///
/// For glyphs `x`/`y` are the pen origin (top-left of the text line); the
/// bitmap lands at `(x + glyph.offset_x, y + glyph.offset_y)` and an italic
/// quad is sheared per row with [`italic_offset`]. Bold glyphs are drawn twice,
/// at `x` and `x + 1` (the advance already includes that extra pixel). For
/// underline/strike `x`/`y` are the rectangle origin and `width`/`height` its
/// size.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TextQuad {
    pub kind: QuadKind,
    /// The glyph actually drawn (obfuscated text is resolved here).
    pub ch: char,
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    /// ARGB with any alpha multiplier already applied.
    pub colour: u32,
    pub shadow: bool,
    pub bold: bool,
    pub italic: bool,
    pub glyph: Option<Glyph>,
}

/// The quads produced by drawing a string, plus its total advance.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TextDraw {
    /// Total advance in pixels (what the pen moved).
    pub width: i32,
    pub quads: Vec<TextQuad>,
}

/// Optional per-character hue animation (Lunar chroma).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChromaMode {
    /// Hue offset follows the character's screen position.
    Wave,
    /// Hue ignores position and only follows time.
    Shift,
}

/// Chroma parameters: mode, speed and the scaled screen size the position is
/// measured against.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChromaStyle {
    pub mode: ChromaMode,
    /// 1..=100; values outside are clamped.
    pub speed: u8,
    pub screen_width: i32,
    pub screen_height: i32,
}

impl ChromaStyle {
    pub fn wave(speed: u8, screen_width: i32, screen_height: i32) -> Self {
        ChromaStyle { mode: ChromaMode::Wave, speed, screen_width, screen_height }
    }

    pub fn shift(speed: u8, screen_width: i32, screen_height: i32) -> Self {
        ChromaStyle { mode: ChromaMode::Shift, speed, screen_width, screen_height }
    }

    /// Lunar's speed factor `f = (100.1 - speed) / 100`.
    pub fn speed_factor(&self) -> f64 {
        let speed = self.speed.clamp(1, 100) as f64;
        let mut f = (100.1 - speed) / 100.0;
        if f <= 0.0 {
            f = 0.001;
        }
        f
    }
}

/// Style for one [`FontRenderer::draw_string_styled`] call.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TextStyle {
    /// ARGB base colour; `§` codes override its RGB.
    pub colour: u32,
    /// Extra alpha multiplier, 255 = unchanged.
    pub alpha: u8,
    pub shadow: bool,
    pub chroma: Option<ChromaStyle>,
}

impl TextStyle {
    pub fn new(colour: u32) -> Self {
        TextStyle { colour, alpha: 255, shadow: false, chroma: None }
    }

    pub fn shadow(mut self, shadow: bool) -> Self {
        self.shadow = shadow;
        self
    }

    pub fn alpha(mut self, alpha: u8) -> Self {
        self.alpha = alpha;
        self
    }

    pub fn chroma(mut self, chroma: ChromaStyle) -> Self {
        self.chroma = Some(chroma);
        self
    }
}

/// Hue of one chroma character.
///
/// `position` is the character's `x + y` on screen; `time` is in seconds.
/// Lunar's formula runs on nanoseconds with a `1e10 * f` ns period, which is
/// the same as a 10 second period scaled by `f` here.
pub fn chroma_hue(position: f32, time: f64, style: ChromaStyle) -> f32 {
    let f = style.speed_factor();
    let p = (style.screen_width + style.screen_height) as f64 - position as f64;
    let mut hue = match style.mode {
        ChromaMode::Wave => ((time + p * 0.02 * f) / (10.0 * f)) % 1.0,
        ChromaMode::Shift => (time / (10.0 * f)) % 1.0,
    };
    if hue < 0.0 {
        hue += 1.0;
    }
    hue as f32
}

/// Colour of one chroma character: the hue animates, saturation and
/// brightness come from the base colour, alpha is preserved.
pub fn chroma_colour(base: u32, position: f32, time: f64, style: ChromaStyle) -> u32 {
    let hue = chroma_hue(position, time, style);
    let (_, saturation, brightness) = rgb_to_hsb(base & 0x00FF_FFFF);
    (base & 0xFF00_0000) | (hsb_to_rgb(hue, saturation, brightness) & 0x00FF_FFFF)
}

/// Exact port of `java.awt.Color.RGBtoHSB` (returns hue, saturation, brightness).
fn rgb_to_hsb(rgb: u32) -> (f32, f32, f32) {
    let r = ((rgb >> 16) & 0xFF) as i32;
    let g = ((rgb >> 8) & 0xFF) as i32;
    let b = (rgb & 0xFF) as i32;
    let cmax = r.max(g).max(b);
    let cmin = r.min(g).min(b);
    let brightness = cmax as f32 / 255.0;
    let saturation = if cmax != 0 { (cmax - cmin) as f32 / cmax as f32 } else { 0.0 };
    let hue = if saturation == 0.0 {
        0.0
    } else {
        let span = (cmax - cmin) as f32;
        let redc = (cmax - r) as f32 / span;
        let greenc = (cmax - g) as f32 / span;
        let bluec = (cmax - b) as f32 / span;
        let mut hue = if r == cmax {
            bluec - greenc
        } else if g == cmax {
            2.0 + redc - bluec
        } else {
            4.0 + greenc - redc
        };
        hue /= 6.0;
        if hue < 0.0 {
            hue += 1.0;
        }
        hue
    };
    (hue, saturation, brightness)
}

/// Exact port of `java.awt.Color.HSBtoRGB`, returning RGB without alpha.
fn hsb_to_rgb(hue: f32, saturation: f32, brightness: f32) -> u32 {
    let mut r = 0i32;
    let mut g = 0i32;
    let mut b = 0i32;
    if saturation == 0.0 {
        r = (brightness * 255.0 + 0.5) as i32;
        g = r;
        b = r;
    } else {
        let h = (hue - hue.floor()) * 6.0;
        let f = h - h.floor();
        let p = brightness * (1.0 - saturation);
        let q = brightness * (1.0 - saturation * f);
        let t = brightness * (1.0 - saturation * (1.0 - f));
        match h as i32 {
            0 => {
                r = (brightness * 255.0 + 0.5) as i32;
                g = (t * 255.0 + 0.5) as i32;
                b = (p * 255.0 + 0.5) as i32;
            }
            1 => {
                r = (q * 255.0 + 0.5) as i32;
                g = (brightness * 255.0 + 0.5) as i32;
                b = (p * 255.0 + 0.5) as i32;
            }
            2 => {
                r = (p * 255.0 + 0.5) as i32;
                g = (brightness * 255.0 + 0.5) as i32;
                b = (t * 255.0 + 0.5) as i32;
            }
            3 => {
                r = (p * 255.0 + 0.5) as i32;
                g = (q * 255.0 + 0.5) as i32;
                b = (brightness * 255.0 + 0.5) as i32;
            }
            4 => {
                r = (t * 255.0 + 0.5) as i32;
                g = (p * 255.0 + 0.5) as i32;
                b = (brightness * 255.0 + 0.5) as i32;
            }
            5 => {
                r = (brightness * 255.0 + 0.5) as i32;
                g = (p * 255.0 + 0.5) as i32;
                b = (q * 255.0 + 0.5) as i32;
            }
            _ => {}
        }
    }
    ((r as u32) << 16) | ((g as u32) << 8) | b as u32
}

const DEFAULT_RNG_SEED: u64 = 0x9E37_79B9_7F4A_7C15;

/// xorshift64*: the seeded source for `§k` obfuscation.
#[derive(Clone, Debug)]
struct SeededRng {
    state: u64,
}

impl SeededRng {
    fn new(seed: u64) -> Self {
        SeededRng { state: if seed == 0 { DEFAULT_RNG_SEED } else { seed } }
    }

    fn next_u64(&mut self) -> u64 {
        let mut x = self.state;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.state = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    /// A random printable ASCII glyph, `!`..=`~` (the `§k` replacement pool).
    fn next_ascii(&mut self) -> char {
        const FIRST: u8 = b'!';
        const COUNT: u64 = (b'~' - b'!' + 1) as u64;
        char::from(FIRST + (self.next_u64() % COUNT) as u8)
    }
}

#[derive(Clone, Copy, Debug)]
struct ResolvedChar {
    ch: char,
    x: i32,
    advance: i32,
    colour: u32,
    bold: bool,
    italic: bool,
    underline: bool,
    strike: bool,
    glyph: Option<Glyph>,
}

/// A TTF-backed 1.8.9 text renderer: metrics table, alpha atlas, formatting
/// state machine, seeded obfuscation and chroma.
#[derive(Clone, Debug)]
pub struct FontRenderer {
    metrics: FontMetrics,
    atlas: FontAtlas,
    rng: SeededRng,
    seed: u64,
    time: f64,
}

impl FontRenderer {
    /// Load a TTF and build the atlas for printable ASCII.
    pub fn from_ttf(ttf: &[u8]) -> Result<Self, FontError> {
        Self::from_ttf_with_chars(ttf, std::iter::empty())
    }

    /// Load a TTF and build the atlas for printable ASCII plus `extra`.
    pub fn from_ttf_with_chars(
        ttf: &[u8],
        extra: impl IntoIterator<Item = char>,
    ) -> Result<Self, FontError> {
        let chars = (32u8..=126).map(char::from).chain(extra);
        let atlas = FontAtlas::from_ttf(ttf, GLYPH_SIZE as f32, chars)?;
        Ok(Self::from_atlas(atlas))
    }

    /// Use an already-built atlas with the vanilla metrics.
    pub fn from_atlas(atlas: FontAtlas) -> Self {
        FontRenderer {
            metrics: FontMetrics::default(),
            atlas,
            rng: SeededRng::new(DEFAULT_RNG_SEED),
            seed: DEFAULT_RNG_SEED,
            time: 0.0,
        }
    }

    pub fn metrics(&self) -> &FontMetrics {
        &self.metrics
    }

    pub fn metrics_mut(&mut self) -> &mut FontMetrics {
        &mut self.metrics
    }

    pub fn atlas(&self) -> &FontAtlas {
        &self.atlas
    }

    /// Reseed `§k` obfuscation; the sequence is deterministic per seed and
    /// draw call order.
    pub fn set_seed(&mut self, seed: u64) {
        self.seed = seed;
        self.rng = SeededRng::new(seed);
    }

    pub fn seed(&self) -> u64 {
        self.seed
    }

    /// Set the clock used by chroma, in seconds.
    pub fn set_time(&mut self, seconds: f64) {
        self.time = seconds;
    }

    /// Advance the chroma clock.
    pub fn advance_time(&mut self, seconds: f64) {
        self.time += seconds;
    }

    pub fn time(&self) -> f64 {
        self.time
    }

    pub fn string_width(&self, text: &str) -> i32 {
        self.metrics.string_width(text)
    }

    pub fn trim_string(&self, text: &str, max_width: i32) -> String {
        self.metrics.trim_string(text, max_width)
    }

    pub fn wrap_text(&self, text: &str, max_width: i32, max_lines: usize) -> Vec<String> {
        self.metrics.wrap_text(text, max_width, max_lines)
    }

    /// Lay out `text` at `(x, y)`, returning the primitives to draw.
    ///
    /// `colour` is ARGB; `shadow` adds the darkened +1,+1 copy under the text.
    pub fn draw_string(
        &mut self,
        text: &str,
        x: i32,
        y: i32,
        colour: u32,
        shadow: bool,
    ) -> TextDraw {
        self.draw_string_with_alpha(text, x, y, colour, shadow, 255)
    }

    /// [`Self::draw_string`] with an extra alpha multiplier (255 = unchanged).
    pub fn draw_string_with_alpha(
        &mut self,
        text: &str,
        x: i32,
        y: i32,
        colour: u32,
        shadow: bool,
        alpha: u8,
    ) -> TextDraw {
        self.draw_string_styled(
            text,
            x,
            y,
            TextStyle { colour, alpha, shadow, chroma: None },
        )
    }

    /// Full-control draw: shadow, alpha and chroma in one pass.
    pub fn draw_string_styled(
        &mut self,
        text: &str,
        x: i32,
        y: i32,
        style: TextStyle,
    ) -> TextDraw {
        let base = normalize_colour(style.colour);
        let (resolved, width) = self.resolve_text(text, x, y, &style, base);

        let mut quads = Vec::new();
        if style.shadow {
            for rc in &resolved {
                push_quads(&mut quads, rc, y + SHADOW_OFFSET, true);
            }
        }
        for rc in &resolved {
            push_quads(&mut quads, rc, y, false);
        }
        TextDraw { width, quads }
    }

    fn resolve_text(
        &mut self,
        text: &str,
        x: i32,
        y: i32,
        style: &TextStyle,
        base: u32,
    ) -> (Vec<ResolvedChar>, i32) {
        let mut state = FormatState::default();
        let mut pen = x;
        let mut out = Vec::new();
        let mut chars = text.chars();
        while let Some(c) = chars.next() {
            if c == SECTION_SIGN {
                if let Some(code) = chars.next() {
                    if !state.apply(code) {
                        // Unknown code: § is skipped, the code char renders.
                        self.resolve_char(code, &mut pen, y, &state, style, base, &mut out);
                    }
                }
                continue;
            }
            self.resolve_char(c, &mut pen, y, &state, style, base, &mut out);
        }
        (out, pen - x)
    }

    fn resolve_char(
        &mut self,
        c: char,
        pen: &mut i32,
        y: i32,
        state: &FormatState,
        style: &TextStyle,
        base: u32,
        out: &mut Vec<ResolvedChar>,
    ) {
        let mut advance = self.metrics.char_width(c);
        if advance < 0 {
            return;
        }
        if state.bold {
            advance += BOLD_EXTRA;
        }
        // Obfuscation swaps the glyph but keeps the original advance, and the
        // shadow pass reuses the same pick so the copy stays legible.
        let drawn = if state.obfuscated { self.rng.next_ascii() } else { c };
        let mut colour = state.resolve_colour(base);
        if let Some(chroma) = style.chroma {
            colour = chroma_colour(colour, (*pen + y) as f32, self.time, chroma);
        }
        colour = multiply_alpha(colour, style.alpha);
        out.push(ResolvedChar {
            ch: drawn,
            x: *pen,
            advance,
            colour,
            bold: state.bold,
            italic: state.italic,
            underline: state.underline,
            strike: state.strike,
            glyph: self.atlas.glyph(drawn).copied(),
        });
        *pen += advance;
    }
}

fn push_quads(quads: &mut Vec<TextQuad>, rc: &ResolvedChar, y: i32, shadow: bool) {
    let colour = if shadow { shadow_colour(rc.colour) } else { rc.colour };
    let x = if shadow { rc.x + SHADOW_OFFSET } else { rc.x };
    if let Some(glyph) = rc.glyph {
        quads.push(TextQuad {
            kind: QuadKind::Glyph,
            ch: rc.ch,
            x,
            y,
            width: glyph.width as i32,
            height: glyph.height as i32,
            colour,
            shadow,
            bold: rc.bold,
            italic: rc.italic,
            glyph: Some(glyph),
        });
    }
    if rc.underline {
        quads.push(TextQuad {
            kind: QuadKind::Underline,
            ch: rc.ch,
            x,
            y: y + UNDERLINE_Y,
            width: rc.advance,
            height: 1,
            colour,
            shadow,
            bold: rc.bold,
            italic: false,
            glyph: None,
        });
    }
    if rc.strike {
        quads.push(TextQuad {
            kind: QuadKind::Strike,
            ch: rc.ch,
            x,
            y: y + STRIKE_Y,
            width: rc.advance,
            height: 1,
            colour,
            shadow,
            bold: rc.bold,
            italic: false,
            glyph: None,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn metrics() -> FontMetrics {
        FontMetrics::VANILLA_189
    }

    #[test]
    fn ascii_advances_match_189_anchors() {
        let m = metrics();
        assert_eq!(m.char_width(' '), 4);
        assert_eq!(m.char_width('A'), 6);
        assert_eq!(m.char_width('i'), 2);
        assert_eq!(m.char_width('I'), 4);
        assert_eq!(m.char_width('@'), 7);
        assert_eq!(m.char_width('~'), 7);
        assert_eq!(m.char_width('l'), 3);
        assert_eq!(m.char_width('t'), 4);
        assert_eq!(m.char_width('§'), -1);
        assert_eq!(m.char_width('\n'), 0);
        assert_eq!(m.char_width('\u{7f}'), 0);
        assert_eq!(m.char_width('é'), UNICODE_WIDTH);
        assert_eq!(m.char_width('\u{4e2d}'), UNICODE_WIDTH);
        // Every printable ASCII advance is a sane positive cell width.
        for c in ' '..='~' {
            let w = m.char_width(c);
            assert!((2..=7).contains(&w), "{c:?} has width {w}");
        }
    }

    #[test]
    fn known_string_widths() {
        let m = metrics();
        assert_eq!(m.string_width(""), 0);
        assert_eq!(m.string_width("ABC"), 18);
        assert_eq!(m.string_width("Hello"), 24);
        assert_eq!(m.string_width(" "), 4);
        assert_eq!(m.string_width("é"), 9);
        assert_eq!(m.string_width("Aé"), 15);
        assert_eq!(m.string_width("§"), 0);
    }

    #[test]
    fn bold_adds_one_per_character() {
        let m = metrics();
        assert_eq!(m.string_width("§lA"), 7);
        assert_eq!(m.string_width("§lAB§rC"), 7 + 7 + 6);
        // 1.8.9: colour codes do not clear bold; only §r does.
        assert_eq!(m.string_width("§lA§cB"), 14);
        assert_eq!(m.string_width("§lA§rB"), 13);
        // Space gets the bold pixel too.
        assert_eq!(m.string_width("§l "), 5);
    }

    #[test]
    fn unknown_codes_render_the_code_char() {
        let m = metrics();
        assert_eq!(m.string_width("A§!B"), 6 + 2 + 6);
        assert_eq!(m.string_width("§z"), 6);
    }

    #[test]
    fn format_state_machine() {
        let mut s = FormatState::default();
        assert!(s.apply('l'));
        assert!(s.bold);
        assert!(s.apply('c'));
        assert_eq!(s.colour, Some(0xFF5555));
        assert!(s.bold, "colour keeps styles in 1.8.9");
        assert!(s.apply('O'));
        assert!(s.italic);
        assert_eq!(s.active_prefix(), "§c§l§o");
        assert!(s.apply('R'));
        assert_eq!(s, FormatState::default());
        assert_eq!(s.active_prefix(), "");
        assert!(!s.apply('z'));
        assert_eq!(s, FormatState::default());
        assert_eq!(colour_code_rgb('f'), Some(0xFFFFFF));
        assert_eq!(colour_code_rgb('F'), Some(0xFFFFFF));
        assert_eq!(colour_code_rgb('g'), None);
    }

    #[test]
    fn trim_to_width_keeps_codes() {
        let m = metrics();
        assert_eq!(m.trim_string("Hello", 20), "Hell");
        assert_eq!(m.trim_string("Hello", 24), "Hello");
        assert_eq!(m.trim_string("Hello", 100), "Hello");
        assert_eq!(m.trim_string("§cHello", 10), "§cH");
        assert_eq!(m.trim_string("§lHello", 13), "§lH");
        assert_eq!(m.trim_string("", 10), "");
    }

    #[test]
    fn wrap_splits_on_words() {
        let m = metrics();
        assert_eq!(
            m.wrap_text("the quick brown fox", 30, 10),
            vec!["the", "quick", "brown", "fox"]
        );
        assert_eq!(m.wrap_text("ab\ncd", 100, 5), vec!["ab", "cd"]);
        assert_eq!(m.wrap_text("", 100, 5), vec![String::new()]);
        // A word wider than the line is split at the width, like vanilla.
        assert_eq!(
            m.wrap_text("abcdef", 6, 10),
            vec!["a", "b", "c", "d", "e", "f"]
        );
    }

    #[test]
    fn wrap_carries_formatting_and_caps_lines() {
        let m = metrics();
        assert_eq!(
            m.wrap_text("§cHello world", 27, 5),
            vec!["§cHello", "§cworld"]
        );
        let capped = m.wrap_text("the quick brown fox", 30, 2);
        assert_eq!(capped.len(), 2);
        assert_eq!(capped[0], "the");
        assert!(capped[1].ends_with("..."), "{:?}", capped[1]);
        assert!(m.string_width(&capped[1]) <= 30);
        assert!(m.wrap_text("x", 10, 0).is_empty());
    }

    #[test]
    fn italic_leans_right_at_the_top() {
        assert_eq!(italic_offset(0, 8), 2);
        assert_eq!(italic_offset(7, 8), 0);
        assert!(italic_offset(0, 8) >= italic_offset(7, 8));
        assert_eq!(italic_offset(3, 0), 0);
    }

    #[test]
    fn shadow_and_alpha_math() {
        assert_eq!(shadow_colour(0xFFFFFFFF), 0xFF3F3F3F);
        assert_eq!(shadow_colour(0x80FF0000), 0x803F0000);
        assert_eq!(multiply_alpha(0xFFFFFFFF, 128), 0x80FFFFFF);
        assert_eq!(multiply_alpha(0xFFFFFFFF, 255), 0xFFFFFFFF);
        assert_eq!(multiply_alpha(0x80FF0000, 0), 0x00FF0000);
        assert_eq!(normalize_colour(0x00FF0000), 0xFFFF0000);
        assert_eq!(normalize_colour(0x8000FF00), 0x8000FF00);
    }

    #[test]
    fn chroma_is_deterministic_and_mode_specific() {
        let base = 0xFFFF0000;
        let wave = ChromaStyle::wave(40, 854, 480);
        let shift = ChromaStyle::shift(40, 854, 480);

        assert_eq!(
            chroma_colour(base, 100.0, 1.25, wave),
            chroma_colour(base, 100.0, 1.25, wave)
        );
        // SHIFT ignores position, WAVE does not.
        assert_eq!(
            chroma_colour(base, 10.0, 1.0, shift),
            chroma_colour(base, 500.0, 1.0, shift)
        );
        assert_ne!(
            chroma_colour(base, 0.0, 1.0, wave),
            chroma_colour(base, 200.0, 1.0, wave)
        );
        // Speed is clamped to 1..=100.
        let slow = ChromaStyle { speed: 0, ..wave };
        let fast = ChromaStyle { speed: 255, ..wave };
        assert_eq!(chroma_hue(0.0, 1.0, slow), chroma_hue(0.0, 1.0, ChromaStyle { speed: 1, ..wave }));
        assert_eq!(chroma_hue(0.0, 1.0, fast), chroma_hue(0.0, 1.0, ChromaStyle { speed: 100, ..wave }));

        // One period (10 * f seconds) returns the same hue.
        let period = 10.0 * shift.speed_factor();
        let a = chroma_hue(0.0, 0.5, shift);
        let b = chroma_hue(0.0, 0.5 + period, shift);
        assert!((a - b).abs() < 1e-4, "{a} vs {b}");
        // Alpha is preserved.
        assert_eq!(chroma_colour(0x80FF0000, 0.0, 0.0, wave) >> 24, 0x80);
        // HSB conversion is the java.awt one.
        assert_eq!(hsb_to_rgb(0.0, 1.0, 1.0), 0xFF0000);
        assert_eq!(hsb_to_rgb(0.5, 1.0, 1.0), 0x00FFFF);
        assert_eq!(hsb_to_rgb(0.25, 0.0, 1.0), 0xFFFFFF);
        assert_eq!(rgb_to_hsb(0xFF0000), (0.0, 1.0, 1.0));
        // Saturation and brightness come from the base colour: a white base
        // stays white, exactly like Lunar's HSBtoRGB(hue, saturation, brightness).
        assert_eq!(chroma_colour(0xFFFFFFFF, 0.0, 1.0, wave), 0xFFFFFFFF);
    }

    #[test]
    fn seeded_obfuscation_rng_is_repeatable() {
        let mut a = SeededRng::new(42);
        let mut b = SeededRng::new(42);
        for _ in 0..32 {
            assert_eq!(a.next_u64(), b.next_u64());
        }
        assert_eq!(SeededRng::new(0).next_u64(), SeededRng::new(DEFAULT_RNG_SEED).next_u64());
        let mut rng = SeededRng::new(7);
        for _ in 0..64 {
            let c = rng.next_ascii();
            assert!(('!'..='~').contains(&c), "{c:?}");
        }
    }
}
