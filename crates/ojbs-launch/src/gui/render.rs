//! Double-buffered 32-bpp DIB canvas and GDI drawing helpers.
//!
//! Everything the launcher paints goes through [`Renderer`]: one memory DC backed by a
//! top-down DIB section (lifted from `ojbs-hud/src/platform.rs`), cached brushes/pens,
//! cached fonts and cached bitmaps. `WM_PAINT` renders a full frame into the DIB and
//! `BitBlt`s it to the window DC, so there is no flicker and no `WM_ERASEBKGND`.
//!
//! The primitive set (rounded fill + border, interactive surfaces, ellipsis, slim
//! scrollbar, bitmap cover) is shared by every screen so the whole app keeps one shape.

use std::collections::HashMap;
use std::ffi::c_void;
use std::mem::{size_of, zeroed};
use std::os::windows::ffi::OsStrExt;
use std::path::Path;

use windows::core::PCWSTR;
use windows::Win32::Foundation::{COLORREF, RECT};
use windows::Win32::Graphics::Gdi::{
    BitBlt, CreateCompatibleDC, CreateDIBSection, CreateFontW, CreatePen, CreateSolidBrush,
    DeleteDC, DeleteObject, DrawTextW, FillRect, GetObjectW, GetStockObject, GetTextExtentPoint32W,
    IntersectClipRect, LineTo, MoveToEx, RestoreDC, RoundRect, SaveDC, SelectObject, SetBkMode,
    SetStretchBltMode, SetTextColor, StretchBlt, BITMAP, BITMAPINFO, BITMAPINFOHEADER, BI_RGB,
    CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS, DEFAULT_CHARSET, DEFAULT_PITCH, DIB_RGB_COLORS,
    DT_END_ELLIPSIS, DT_LEFT, DT_NOPREFIX, DT_SINGLELINE, DT_VCENTER, DT_WORDBREAK, FF_DONTCARE,
    FW_BOLD, FW_NORMAL, FW_SEMIBOLD, HALFTONE, HBITMAP, HBRUSH, HDC, HFONT, HGDIOBJ, HPEN,
    NULL_BRUSH, NULL_PEN, OUT_DEFAULT_PRECIS, PS_SOLID, SRCCOPY, TRANSPARENT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    LoadImageW, IMAGE_BITMAP, LR_CREATEDIBSECTION, LR_LOADFROMFILE,
};

use super::lunar_assets;
use super::theme::{self, Metrics};

/// Integer pixel rectangle, top-left origin.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Rect {
    pub const fn new(x: i32, y: i32, w: i32, h: i32) -> Self {
        Self { x, y, w, h }
    }

    pub const fn right(&self) -> i32 {
        self.x + self.w
    }

    pub const fn bottom(&self) -> i32 {
        self.y + self.h
    }

    pub const fn contains(&self, px: i32, py: i32) -> bool {
        px >= self.x && py >= self.y && px < self.right() && py < self.bottom()
    }

    /// Shrink on every side by `dx` horizontally and `dy` vertically.
    pub fn inset(&self, dx: i32, dy: i32) -> Self {
        Self {
            x: self.x + dx,
            y: self.y + dy,
            w: (self.w - dx * 2).max(0),
            h: (self.h - dy * 2).max(0),
        }
    }

    pub const fn offset(&self, dx: i32, dy: i32) -> Self {
        Self {
            x: self.x + dx,
            y: self.y + dy,
            w: self.w,
            h: self.h,
        }
    }

    fn to_win(&self) -> RECT {
        RECT {
            left: self.x,
            top: self.y,
            right: self.right(),
            bottom: self.bottom(),
        }
    }
}

/// Decoded RGBA8 image, row-major top-down (`[r, g, b, a]` per pixel).
///
/// Produced by the asset loader in [`super::lunar_assets`] and drawn with
/// [`Renderer::draw_rgba`]; kept independent from GDI so decoding and blending
/// stay testable without a window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RgbaImage {
    pub width: i32,
    pub height: i32,
    pub pixels: Vec<u8>,
}

impl RgbaImage {
    /// Validate dimensions against the buffer length; `None` if they disagree.
    pub fn new(width: i32, height: i32, pixels: Vec<u8>) -> Option<Self> {
        if width <= 0 || height <= 0 {
            return None;
        }
        let expected = (width as usize).checked_mul(height as usize)?.checked_mul(4)?;
        (pixels.len() == expected).then_some(Self {
            width,
            height,
            pixels,
        })
    }

    pub fn dimensions(&self) -> (i32, i32) {
        (self.width, self.height)
    }

    pub fn pixel(&self, x: i32, y: i32) -> Option<[u8; 4]> {
        if x < 0 || y < 0 || x >= self.width || y >= self.height {
            return None;
        }
        let offset = ((y as usize * self.width as usize) + x as usize) * 4;
        let px = self.pixels.get(offset..offset + 4)?;
        Some([px[0], px[1], px[2], px[3]])
    }
}

/// How an [`RgbaImage`] is mapped into a destination rectangle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RgbaFit {
    /// Fill the rectangle exactly, aspect ratio ignored.
    Stretch,
    /// Fill the rectangle, preserving aspect ratio and centre-cropping.
    Cover,
    /// Fit inside the rectangle, preserving aspect ratio and centring.
    Contain,
}

fn sample_bilinear(img: &RgbaImage, fx: f32, fy: f32) -> [u8; 4] {
    let max_x = (img.width - 1) as f32;
    let max_y = (img.height - 1) as f32;
    let fx = fx.clamp(0.0, max_x);
    let fy = fy.clamp(0.0, max_y);
    let x0 = fx.floor() as i32;
    let y0 = fy.floor() as i32;
    let x1 = (x0 + 1).min(img.width - 1);
    let y1 = (y0 + 1).min(img.height - 1);
    let tx = fx - x0 as f32;
    let ty = fy - y0 as f32;
    let p00 = img.pixel(x0, y0).unwrap_or([0; 4]);
    let p10 = img.pixel(x1, y0).unwrap_or(p00);
    let p01 = img.pixel(x0, y1).unwrap_or(p00);
    let p11 = img.pixel(x1, y1).unwrap_or(p01);
    let mut out = [0u8; 4];
    for c in 0..4 {
        let top = p00[c] as f32 * (1.0 - tx) + p10[c] as f32 * tx;
        let bottom = p01[c] as f32 * (1.0 - tx) + p11[c] as f32 * tx;
        out[c] = (top * (1.0 - ty) + bottom * ty).round().clamp(0.0, 255.0) as u8;
    }
    out
}

/// Text roles; the pixel size is `dip_size * dpi / 96`, rebuilt on `WM_DPICHANGED`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FontRole {
    /// 13 px DM Sans regular (body copy, rows).
    Body,
    /// 13 px DM Sans medium/semibold.
    BodySemibold,
    /// 11 px caption.
    Caption,
    /// 11 px semibold (uppercase eyebrow labels).
    CaptionSemibold,
    /// 18 px semibold (brand).
    Brand,
    /// 22 px bold (screen headings).
    Heading,
    /// 32 px bold (hero title).
    Title,
    /// 12 px Consolas (paths, values, logs).
    Mono,
    /// 10 px regular (footer / version micro copy).
    Micro,
}

impl FontRole {
    const COUNT: usize = 9;

    fn slot(self) -> usize {
        match self {
            FontRole::Body => 0,
            FontRole::BodySemibold => 1,
            FontRole::Caption => 2,
            FontRole::CaptionSemibold => 3,
            FontRole::Brand => 4,
            FontRole::Heading => 5,
            FontRole::Title => 6,
            FontRole::Mono => 7,
            FontRole::Micro => 8,
        }
    }

    /// (face, size in DIPs, weight, italic); `face` is the runtime UI family.
    fn spec(self, face: &'static str) -> (&'static str, i32, i32, bool) {
        match self {
            FontRole::Body => (face, 13, FW_NORMAL.0 as i32, false),
            FontRole::BodySemibold => (face, 13, FW_SEMIBOLD.0 as i32, false),
            FontRole::Caption => (face, 11, FW_NORMAL.0 as i32, false),
            FontRole::CaptionSemibold => (face, 11, FW_SEMIBOLD.0 as i32, false),
            FontRole::Brand => (face, 18, FW_SEMIBOLD.0 as i32, false),
            FontRole::Heading => (face, 22, FW_BOLD.0 as i32, false),
            FontRole::Title => (face, 32, FW_BOLD.0 as i32, false),
            FontRole::Mono => ("Consolas", 12, FW_NORMAL.0 as i32, false),
            FontRole::Micro => (face, 10, FW_NORMAL.0 as i32, false),
        }
    }
}

/// Single-line alignment for [`Renderer::text`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Align {
    Left,
    Center,
    Right,
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

fn wide_z(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

// ---------------------------------------------------------------------------
// DIB surface
// ---------------------------------------------------------------------------

struct DibSurface {
    mem_dc: HDC,
    bitmap: HBITMAP,
    old: HGDIOBJ,
    bits: *mut u32,
    width: i32,
    height: i32,
}

impl DibSurface {
    unsafe fn new(width: i32, height: i32) -> Result<Self, String> {
        let mem_dc = CreateCompatibleDC(None);
        if mem_dc.0.is_null() {
            return Err("CreateCompatibleDC failed".to_string());
        }
        let mut bmi: BITMAPINFO = zeroed();
        bmi.bmiHeader = BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: width,
            biHeight: -height, // top-down rows match our layout coordinates
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            biSizeImage: (width as u32) * (height as u32) * 4,
            biXPelsPerMeter: 0,
            biYPelsPerMeter: 0,
            biClrUsed: 0,
            biClrImportant: 0,
        };
        let mut bits: *mut c_void = std::ptr::null_mut();
        let bitmap = match CreateDIBSection(mem_dc, &bmi, DIB_RGB_COLORS, &mut bits, None, 0) {
            Ok(b) => b,
            Err(e) => {
                let _ = DeleteDC(mem_dc);
                return Err(format!("CreateDIBSection failed: {e}"));
            }
        };
        if bits.is_null() {
            let _ = DeleteObject(bitmap);
            let _ = DeleteDC(mem_dc);
            return Err("CreateDIBSection returned null bits".to_string());
        }
        let old = SelectObject(mem_dc, bitmap);
        Ok(Self {
            mem_dc,
            bitmap,
            old,
            bits: bits as *mut u32,
            width,
            height,
        })
    }
}

impl Drop for DibSurface {
    fn drop(&mut self) {
        unsafe {
            let _ = SelectObject(self.mem_dc, self.old);
            let _ = DeleteObject(self.bitmap);
            let _ = DeleteDC(self.mem_dc);
        }
    }
}

// ---------------------------------------------------------------------------
// Font cache
// ---------------------------------------------------------------------------

struct Fonts {
    handles: [HFONT; FontRole::COUNT],
}

impl Fonts {
    unsafe fn new(metrics: Metrics) -> Self {
        // DM Sans when the local Lunar-derived assets were copied next to the
        // launcher; Segoe UI keeps the GUI readable when they are absent.
        let face = if lunar_assets::ui_font_loaded() {
            lunar_assets::UI_FONT_FACE
        } else {
            "Segoe UI"
        };
        let mut handles = [HFONT::default(); FontRole::COUNT];
        for role in [
            FontRole::Body,
            FontRole::BodySemibold,
            FontRole::Caption,
            FontRole::CaptionSemibold,
            FontRole::Brand,
            FontRole::Heading,
            FontRole::Title,
            FontRole::Mono,
            FontRole::Micro,
        ] {
            let (face, dip, weight, italic) = role.spec(face);
            let px = metrics.px(dip).max(8);
            let face_w = wide_z(face);
            handles[role.slot()] = CreateFontW(
                -px,
                0,
                0,
                0,
                weight,
                italic as u32,
                0,
                0,
                DEFAULT_CHARSET.0 as u32,
                OUT_DEFAULT_PRECIS.0 as u32,
                CLIP_DEFAULT_PRECIS.0 as u32,
                CLEARTYPE_QUALITY.0 as u32,
                (DEFAULT_PITCH.0 | FF_DONTCARE.0) as u32,
                PCWSTR(face_w.as_ptr()),
            );
        }
        Self { handles }
    }

    fn get(&self, role: FontRole) -> HFONT {
        self.handles[role.slot()]
    }
}

impl Drop for Fonts {
    fn drop(&mut self) {
        for h in self.handles {
            if !h.0.is_null() {
                unsafe {
                    let _ = DeleteObject(h);
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Bitmap cache
// ---------------------------------------------------------------------------

struct CachedBitmap {
    handle: HBITMAP,
    w: i32,
    h: i32,
}

unsafe fn load_bitmap(path: &Path) -> Option<CachedBitmap> {
    let wide: Vec<u16> = path
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let handle = LoadImageW(
        None,
        PCWSTR(wide.as_ptr()),
        IMAGE_BITMAP,
        0,
        0,
        LR_LOADFROMFILE | LR_CREATEDIBSECTION,
    )
    .ok()?;
    let bitmap = HBITMAP(handle.0);
    let mut info = BITMAP::default();
    let got = GetObjectW(
        HGDIOBJ(bitmap.0),
        size_of::<BITMAP>() as i32,
        Some(&mut info as *mut BITMAP as *mut c_void),
    );
    if got == 0 || info.bmWidth <= 0 || info.bmHeight <= 0 {
        let _ = DeleteObject(bitmap);
        return None;
    }
    Some(CachedBitmap {
        handle: bitmap,
        w: info.bmWidth,
        h: info.bmHeight,
    })
}

// ---------------------------------------------------------------------------
// Renderer
// ---------------------------------------------------------------------------

/// Owns the DIB canvas, fonts and GDI object caches for one (size, dpi) pair.
pub struct Renderer {
    surface: DibSurface,
    fonts: Fonts,
    brushes: HashMap<u32, HBRUSH>,
    pens: HashMap<(u32, i32), HPEN>,
    bitmaps: HashMap<String, Option<CachedBitmap>>,
    metrics: Metrics,
}

impl Renderer {
    pub fn new(width: i32, height: i32, dpi: u32) -> Result<Self, String> {
        if width <= 0 || height <= 0 {
            return Err(format!("invalid canvas size {width}x{height}"));
        }
        let metrics = Metrics::new(dpi);
        let surface = unsafe { DibSurface::new(width, height)? };
        let fonts = unsafe { Fonts::new(metrics) };
        Ok(Self {
            surface,
            fonts,
            brushes: HashMap::new(),
            pens: HashMap::new(),
            bitmaps: HashMap::new(),
            metrics,
        })
    }

    pub fn width(&self) -> i32 {
        self.surface.width
    }

    pub fn height(&self) -> i32 {
        self.surface.height
    }

    pub fn metrics(&self) -> Metrics {
        self.metrics
    }

    fn hdc(&self) -> HDC {
        self.surface.mem_dc
    }

    fn brush(&mut self, color: COLORREF) -> HBRUSH {
        if let Some(b) = self.brushes.get(&color.0) {
            return *b;
        }
        let b = unsafe { CreateSolidBrush(color) };
        self.brushes.insert(color.0, b);
        b
    }

    fn pen(&mut self, color: COLORREF, width: i32) -> HPEN {
        let key = (color.0, width);
        if let Some(p) = self.pens.get(&key) {
            return *p;
        }
        let p = unsafe { CreatePen(PS_SOLID, width.max(1), color) };
        self.pens.insert(key, p);
        p
    }

    // -- primitives ---------------------------------------------------------

    /// Fill the whole canvas.
    pub fn clear(&mut self, color: COLORREF) {
        let (w, h) = (self.width(), self.height());
        self.fill_rect(Rect::new(0, 0, w, h), color);
    }

    pub fn fill_rect(&mut self, rect: Rect, color: COLORREF) {
        if rect.w <= 0 || rect.h <= 0 {
            return;
        }
        let brush = self.brush(color);
        let rc = rect.to_win();
        unsafe {
            let _ = FillRect(self.hdc(), &rc, brush);
        }
    }

    /// Filled rounded rectangle; `radius` in pixels, clamped to half the short side.
    pub fn fill_round_rect(&mut self, rect: Rect, radius: i32, color: COLORREF) {
        if rect.w <= 0 || rect.h <= 0 {
            return;
        }
        let r = radius.clamp(0, rect.w.min(rect.h) / 2);
        if r <= 0 {
            self.fill_rect(rect, color);
            return;
        }
        let brush = self.brush(color);
        let hdc = self.hdc();
        unsafe {
            let null_pen = HGDIOBJ(GetStockObject(NULL_PEN).0);
            let old_brush = SelectObject(hdc, brush);
            let old_pen = SelectObject(hdc, null_pen);
            let _ = RoundRect(hdc, rect.x, rect.y, rect.right(), rect.bottom(), r * 2, r * 2);
            SelectObject(hdc, old_pen);
            SelectObject(hdc, old_brush);
        }
    }

    /// Rounded outline drawn inside `rect` with the given stroke thickness (pixels).
    pub fn stroke_round_rect(&mut self, rect: Rect, radius: i32, color: COLORREF, thickness: i32) {
        if rect.w <= 1 || rect.h <= 1 {
            return;
        }
        let t = thickness.max(1);
        let half = t / 2;
        let r = radius.clamp(0, rect.w.min(rect.h) / 2);
        let pen = self.pen(color, t);
        let hdc = self.hdc();
        unsafe {
            let null_brush = HGDIOBJ(GetStockObject(NULL_BRUSH).0);
            let old_brush = SelectObject(hdc, null_brush);
            let old_pen = SelectObject(hdc, pen);
            let _ = RoundRect(
                hdc,
                rect.x + half,
                rect.y + half,
                rect.right() - half,
                rect.bottom() - half,
                r * 2,
                r * 2,
            );
            SelectObject(hdc, old_pen);
            SelectObject(hdc, old_brush);
        }
    }

    /// The shared card/button primitive: rounded fill plus an optional 1 px border.
    pub fn round_rect(&mut self, rect: Rect, radius: i32, fill: COLORREF, border: Option<COLORREF>) {
        self.fill_round_rect(rect, radius, fill);
        if let Some(color) = border {
            self.stroke_round_rect(rect, radius, color, 1);
        }
    }

    /// Pick the fill for an interactive surface: resting, hovered or pressed.
    pub fn interactive_fill(
        &self,
        base: COLORREF,
        hover: COLORREF,
        pressed: COLORREF,
        hovered: bool,
        is_pressed: bool,
    ) -> COLORREF {
        if is_pressed {
            pressed
        } else if hovered {
            hover
        } else {
            base
        }
    }

    /// Filled circle (used for status dots and avatars).
    pub fn fill_circle(&mut self, cx: i32, cy: i32, radius: i32, color: COLORREF) {
        let r = radius.max(1);
        self.fill_round_rect(Rect::new(cx - r, cy - r, r * 2, r * 2), r, color);
    }

    pub fn stroke_circle(&mut self, cx: i32, cy: i32, radius: i32, color: COLORREF, thickness: i32) {
        let r = radius.max(1);
        self.stroke_round_rect(Rect::new(cx - r, cy - r, r * 2, r * 2), r, color, thickness);
    }

    pub fn line(&mut self, x1: i32, y1: i32, x2: i32, y2: i32, color: COLORREF) {
        let pen = self.pen(color, 1);
        let hdc = self.hdc();
        unsafe {
            let old = SelectObject(hdc, pen);
            let _ = MoveToEx(hdc, x1, y1, None);
            let _ = LineTo(hdc, x2, y2);
            SelectObject(hdc, old);
        }
    }

    /// Slim rounded scrollbar; returns false when everything fits.
    pub fn scrollbar(&mut self, track: Rect, offset: usize, visible: usize, total: usize) -> bool {
        if total <= visible || visible == 0 || track.h <= 0 || track.w <= 0 {
            return false;
        }
        let radius = track.w / 2;
        self.fill_round_rect(track, radius, theme::BORDER);
        let min_thumb = (track.w * 8).min(track.h).max(1);
        let thumb_h = ((track.h as f32 * visible as f32 / total as f32).round() as i32)
            .clamp(min_thumb, track.h);
        let max_scroll = total - visible;
        let travel = (track.h - thumb_h).max(0);
        let thumb_y = track.y
            + (travel as f32 * offset.min(max_scroll) as f32 / max_scroll as f32).round() as i32;
        self.fill_round_rect(
            Rect::new(track.x, thumb_y, track.w, thumb_h),
            radius,
            theme::TEXT_MUTED,
        );
        true
    }

    // -- text ---------------------------------------------------------------

    /// Single-line text vertically centred in `rect`, ellipsized on overflow.
    pub fn text(
        &mut self,
        s: &str,
        rect: Rect,
        role: FontRole,
        color: COLORREF,
        align: Align,
    ) {
        if s.is_empty() || rect.w <= 0 || rect.h <= 0 {
            return;
        }
        let mut buf = wide(s);
        let mut rc = rect.to_win();
        let align_flag = match align {
            Align::Left => DT_LEFT,
            Align::Center => windows::Win32::Graphics::Gdi::DT_CENTER,
            Align::Right => windows::Win32::Graphics::Gdi::DT_RIGHT,
        };
        let flags = align_flag | DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS | DT_NOPREFIX;
        self.draw_text_raw(&mut buf, &mut rc, role, color, flags);
    }

    /// Top-aligned wrapping text; returns the height in pixels the text would occupy.
    pub fn text_block(&mut self, s: &str, rect: Rect, role: FontRole, color: COLORREF) -> i32 {
        if s.is_empty() || rect.w <= 0 {
            return 0;
        }
        let mut buf = wide(s);
        let mut rc = rect.to_win();
        let flags = DT_LEFT | DT_WORDBREAK | DT_NOPREFIX;
        self.draw_text_raw(&mut buf, &mut rc, role, color, flags);
        rc.bottom - rc.top
    }

    /// `s` shortened with an ellipsis until it fits `max_w`, measured with `role`.
    ///
    /// `text` already ellipsizes through GDI; this is for composing inline runs
    /// where the caller needs the final string (or its width) up front.
    pub fn ellipsize(&mut self, s: &str, max_w: i32, role: FontRole) -> String {
        if max_w <= 0 {
            return String::new();
        }
        if self.text_width(s, role) <= max_w {
            return s.to_string();
        }
        const ELL: &str = "…";
        if self.text_width(ELL, role) > max_w {
            return String::new();
        }
        let mut chars: Vec<char> = s.chars().collect();
        while !chars.is_empty() {
            chars.pop();
            let candidate: String = chars.iter().collect::<String>() + ELL;
            if self.text_width(&candidate, role) <= max_w {
                return candidate;
            }
        }
        ELL.to_string()
    }

    fn draw_text_raw(
        &mut self,
        buf: &mut [u16],
        rc: &mut RECT,
        role: FontRole,
        color: COLORREF,
        flags: windows::Win32::Graphics::Gdi::DRAW_TEXT_FORMAT,
    ) {
        let hdc = self.hdc();
        let font = self.fonts.get(role);
        unsafe {
            let old_font = SelectObject(hdc, font);
            let _ = SetBkMode(hdc, TRANSPARENT);
            SetTextColor(hdc, color);
            DrawTextW(hdc, buf, rc, flags);
            SelectObject(hdc, old_font);
        }
    }

    /// Pixel width of `s` in the given role (for inline layout).
    pub fn text_width(&mut self, s: &str, role: FontRole) -> i32 {
        if s.is_empty() {
            return 0;
        }
        let buf = wide(s);
        let hdc = self.hdc();
        let font = self.fonts.get(role);
        let mut size = windows::Win32::Foundation::SIZE::default();
        unsafe {
            let old_font = SelectObject(hdc, font);
            let _ = GetTextExtentPoint32W(hdc, &buf, &mut size);
            SelectObject(hdc, old_font);
        }
        size.cx
    }

    // -- bitmaps ------------------------------------------------------------

    /// Draw a BMP file into `rect`, preserving aspect ratio (centre-cropped).
    ///
    /// Returns false when the file cannot be loaded; nothing is drawn then.
    /// The bitmap is cached for the lifetime of this renderer.
    pub fn bitmap_cover(&mut self, path: &Path, rect: Rect) -> bool {
        if rect.w <= 0 || rect.h <= 0 {
            return false;
        }
        let key = path.to_string_lossy().into_owned();
        if !self.bitmaps.contains_key(&key) {
            let loaded = unsafe { load_bitmap(path) };
            self.bitmaps.insert(key.clone(), loaded);
        }
        let Some(Some(bmp)) = self.bitmaps.get(&key) else {
            return false;
        };
        let (bw, bh, handle) = (bmp.w, bmp.h, bmp.handle);
        // Source crop with the destination's aspect ratio, centred.
        let dest_aspect = rect.w as f32 / rect.h as f32;
        let src_aspect = bw as f32 / bh as f32;
        let (sx, sy, sw, sh) = if src_aspect > dest_aspect {
            let cw = ((bh as f32) * dest_aspect).round() as i32;
            ((bw - cw) / 2, 0, cw.max(1), bh)
        } else {
            let ch = ((bw as f32) / dest_aspect).round() as i32;
            (0, (bh - ch) / 2, bw, ch.max(1))
        };
        let hdc = self.hdc();
        unsafe {
            let src_dc = CreateCompatibleDC(None);
            if src_dc.0.is_null() {
                return false;
            }
            let old = SelectObject(src_dc, handle);
            let _ = SetStretchBltMode(hdc, HALFTONE);
            let _ = StretchBlt(
                hdc,
                rect.x,
                rect.y,
                rect.w,
                rect.h,
                src_dc,
                sx,
                sy,
                sw,
                sh,
                SRCCOPY,
            );
            SelectObject(src_dc, old);
            let _ = DeleteDC(src_dc);
        }
        true
    }

    // -- RGBA blitting -------------------------------------------------------

    /// Blend one source pixel (tinted, with global opacity) over the DIB.
    fn blend_pixel(&mut self, x: i32, y: i32, src: [u8; 4], tint: [u8; 3], opacity: u8) {
        if x < 0 || y < 0 || x >= self.surface.width || y >= self.surface.height {
            return;
        }
        let alpha = ((src[3] as u32 * opacity as u32) / 255) as u32;
        if alpha == 0 {
            return;
        }
        let index = y as usize * self.surface.width as usize + x as usize;
        let dst = unsafe { *self.surface.bits.add(index) };
        let dr = (dst & 0xFF) as u32;
        let dg = ((dst >> 8) & 0xFF) as u32;
        let db = ((dst >> 16) & 0xFF) as u32;
        let sr = (src[0] as u32 * tint[0] as u32) / 255;
        let sg = (src[1] as u32 * tint[1] as u32) / 255;
        let sb = (src[2] as u32 * tint[2] as u32) / 255;
        let inv = 255 - alpha;
        let r = (sr * alpha + dr * inv) / 255;
        let g = (sg * alpha + dg * inv) / 255;
        let b = (sb * alpha + db * inv) / 255;
        unsafe {
            *self.surface.bits.add(index) = r | (g << 8) | (b << 16);
        }
    }

    /// Draw a decoded RGBA image into `rect`, tinting it and scaling its alpha.
    ///
    /// `tint` multiplies the source channels (white keeps the asset colour) and
    /// `opacity` scales the source alpha, so one white PNG mask can serve as an
    /// accent icon or a dim watermark. Returns false for an empty rectangle.
    pub fn draw_rgba_tinted(
        &mut self,
        img: &RgbaImage,
        rect: Rect,
        fit: RgbaFit,
        tint: COLORREF,
        opacity: u8,
    ) -> bool {
        if rect.w <= 0 || rect.h <= 0 || img.width <= 0 || img.height <= 0 {
            return false;
        }
        let tint = [
            (tint.0 & 0xFF) as u8,
            ((tint.0 >> 8) & 0xFF) as u8,
            ((tint.0 >> 16) & 0xFF) as u8,
        ];
        let iw = img.width as f32;
        let ih = img.height as f32;
        let rw = rect.w as f32;
        let rh = rect.h as f32;
        for dy in 0..rect.h {
            for dx in 0..rect.w {
                let (sx, sy, visible) = match fit {
                    RgbaFit::Stretch => (
                        (dx as f32 + 0.5) * iw / rw - 0.5,
                        (dy as f32 + 0.5) * ih / rh - 0.5,
                        true,
                    ),
                    RgbaFit::Cover => {
                        let scale = (rw / iw).max(rh / ih);
                        let ox = (iw * scale - rw) / 2.0;
                        let oy = (ih * scale - rh) / 2.0;
                        (
                            (dx as f32 + ox + 0.5) / scale - 0.5,
                            (dy as f32 + oy + 0.5) / scale - 0.5,
                            true,
                        )
                    }
                    RgbaFit::Contain => {
                        let scale = (rw / iw).min(rh / ih);
                        let disp_w = iw * scale;
                        let disp_h = ih * scale;
                        let ox = (rw - disp_w) / 2.0;
                        let oy = (rh - disp_h) / 2.0;
                        let px = dx as f32 - ox;
                        let py = dy as f32 - oy;
                        (
                            px / scale - 0.5,
                            py / scale - 0.5,
                            px >= 0.0 && py >= 0.0 && px < disp_w && py < disp_h,
                        )
                    }
                };
                if !visible {
                    continue;
                }
                let src = sample_bilinear(img, sx, sy);
                self.blend_pixel(rect.x + dx, rect.y + dy, src, tint, opacity);
            }
        }
        true
    }

    /// Draw an RGBA image at its own colours and full opacity.
    pub fn draw_rgba(&mut self, img: &RgbaImage, rect: Rect, fit: RgbaFit) -> bool {
        self.draw_rgba_tinted(img, rect, fit, COLORREF(0x00FF_FFFF), 255)
    }

    /// Translucent solid fill, for scrims over artwork.
    pub fn fill_rect_alpha(&mut self, rect: Rect, color: COLORREF, alpha: u8) {
        if rect.w <= 0 || rect.h <= 0 || alpha == 0 {
            return;
        }
        let px = [
            (color.0 & 0xFF) as u8,
            ((color.0 >> 8) & 0xFF) as u8,
            ((color.0 >> 16) & 0xFF) as u8,
            alpha,
        ];
        for y in rect.y..rect.bottom() {
            for x in rect.x..rect.right() {
                self.blend_pixel(x, y, px, [255, 255, 255], 255);
            }
        }
    }

    // -- clipping -----------------------------------------------------------

    /// Intersect the clip region with `rect`; returns a token for [`Renderer::pop_clip`].
    pub fn push_clip(&mut self, rect: Rect) -> i32 {
        let hdc = self.hdc();
        unsafe {
            let saved = SaveDC(hdc);
            let _ = IntersectClipRect(hdc, rect.x, rect.y, rect.right(), rect.bottom());
            saved
        }
    }

    pub fn pop_clip(&mut self, saved: i32) {
        if saved != 0 {
            unsafe {
                let _ = RestoreDC(self.hdc(), saved);
            }
        }
    }

    // -- present ------------------------------------------------------------

    /// Copy the finished frame to the window DC.
    pub fn present(&self, target: HDC) {
        unsafe {
            let _ = BitBlt(
                target,
                0,
                0,
                self.width(),
                self.height(),
                self.surface.mem_dc,
                0,
                0,
                SRCCOPY,
            );
        }
    }
}

impl Drop for Renderer {
    fn drop(&mut self) {
        unsafe {
            for (_, brush) in self.brushes.drain() {
                let _ = DeleteObject(brush);
            }
            for (_, pen) in self.pens.drain() {
                let _ = DeleteObject(pen);
            }
            for (_, bitmap) in self.bitmaps.drain() {
                if let Some(bitmap) = bitmap {
                    let _ = DeleteObject(bitmap.handle);
                }
            }
        }
    }
}

// Keep the raw bits pointer reachable for a future pixel-level smoke check.
impl Renderer {
    #[allow(dead_code)]
    pub fn bits_ptr(&self) -> *const u32 {
        self.surface.bits as *const u32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rect_math_and_hit_testing() {
        let r = Rect::new(10, 20, 100, 50);
        assert_eq!(r.right(), 110);
        assert_eq!(r.bottom(), 70);
        assert!(r.contains(10, 20));
        assert!(r.contains(109, 69));
        assert!(!r.contains(110, 69));
        assert!(!r.contains(109, 70));
        assert_eq!(r.inset(4, 4), Rect::new(14, 24, 92, 42));
        assert_eq!(r.offset(5, -5), Rect::new(15, 15, 100, 50));
        assert_eq!(Rect::new(0, 0, 4, 4).inset(8, 8), Rect::new(8, 8, 0, 0));
    }

    #[test]
    fn font_roles_have_distinct_slots_and_stable_count() {
        let roles = [
            FontRole::Body,
            FontRole::BodySemibold,
            FontRole::Caption,
            FontRole::CaptionSemibold,
            FontRole::Brand,
            FontRole::Heading,
            FontRole::Title,
            FontRole::Mono,
            FontRole::Micro,
        ];
        let mut slots: Vec<usize> = roles.iter().map(|r| r.slot()).collect();
        slots.sort_unstable();
        slots.dedup();
        assert_eq!(slots.len(), FontRole::COUNT);
        assert_eq!(roles[8].spec("DM Sans").1, 10, "caption is the smallest role");
        assert_eq!(FontRole::Heading.spec("DM Sans").1, 22);
    }

    #[test]
    fn ellipsize_and_scrollbar_need_a_real_canvas() {
        let Ok(mut r) = Renderer::new(400, 200, 96) else {
            return;
        };
        assert_eq!(r.ellipsize("short", 200, FontRole::Body), "short");
        assert_eq!(r.ellipsize("anything", 0, FontRole::Body), "");
        let long = "a very long label that will not fit in the narrow column at all";
        let cut = r.ellipsize(long, 80, FontRole::Body);
        assert!(cut.ends_with('…'));
        assert!(r.text_width(&cut, FontRole::Body) <= 80);
        assert!(!r.scrollbar(Rect::new(0, 0, 4, 80), 0, 10, 10), "fits");
        assert!(r.scrollbar(Rect::new(0, 0, 4, 80), 3, 4, 20), "overflow");
    }

    fn pixel_at(r: &Renderer, x: i32, y: i32) -> u32 {
        assert!((0..r.width()).contains(&x) && (0..r.height()).contains(&y));
        let index = y as usize * r.width() as usize + x as usize;
        unsafe { *r.bits_ptr().add(index) }
    }

    #[test]
    fn rgba_image_validates_dimensions_and_reads_pixels() {
        let img = RgbaImage::new(2, 1, vec![1, 2, 3, 4, 5, 6, 7, 8]).unwrap();
        assert_eq!(img.dimensions(), (2, 1));
        assert_eq!(img.pixel(0, 0), Some([1, 2, 3, 4]));
        assert_eq!(img.pixel(1, 0), Some([5, 6, 7, 8]));
        assert_eq!(img.pixel(2, 0), None);
        assert_eq!(img.pixel(0, 1), None);
        assert!(RgbaImage::new(2, 2, vec![0; 4]).is_none(), "short buffer");
        assert!(RgbaImage::new(0, 1, Vec::new()).is_none(), "empty image");
    }

    #[test]
    fn draw_rgba_blends_alpha_and_tint_into_the_dib() {
        let Ok(mut r) = Renderer::new(20, 20, 96) else {
            return;
        };
        r.clear(theme::rgb(0, 0, 0));
        let opaque = RgbaImage::new(1, 1, vec![255, 0, 0, 255]).unwrap();
        assert!(r.draw_rgba(&opaque, Rect::new(0, 0, 10, 10), RgbaFit::Stretch));
        assert_eq!(pixel_at(&r, 5, 5), 0x0000_00FF, "opaque red wins");

        let half = RgbaImage::new(1, 1, vec![0, 255, 0, 128]).unwrap();
        assert!(r.draw_rgba(&half, Rect::new(10, 0, 10, 10), RgbaFit::Stretch));
        let blended = pixel_at(&r, 15, 5);
        let green = (blended >> 8) & 0xFF;
        assert!((126..=130).contains(&green), "half green, got {green}");

        let tinted = RgbaImage::new(1, 1, vec![255, 255, 255, 255]).unwrap();
        assert!(r.draw_rgba_tinted(
            &tinted,
            Rect::new(0, 10, 10, 10),
            RgbaFit::Stretch,
            theme::rgb(0x10, 0x20, 0x30),
            255
        ));
        assert_eq!(pixel_at(&r, 5, 15), 0x0030_2010, "tint multiplies channels");
    }

    #[test]
    fn rgba_fit_modes_place_the_source_where_they_say() {
        // Left column red, right column blue.
        let mut px = Vec::new();
        for _y in 0..2 {
            for x in 0..4 {
                if x < 2 {
                    px.extend_from_slice(&[255, 0, 0, 255]);
                } else {
                    px.extend_from_slice(&[0, 0, 255, 255]);
                }
            }
        }
        let img = RgbaImage::new(4, 2, px).unwrap();
        let Ok(mut r) = Renderer::new(40, 40, 96) else {
            return;
        };
        // Cover a square: the 4x2 image scales 2x wider than tall and centre-crops,
        // so the left edge already sits in the red half.
        r.clear(theme::rgb(0, 0, 0));
        r.draw_rgba(&img, Rect::new(0, 0, 10, 10), RgbaFit::Cover);
        assert_eq!(pixel_at(&r, 0, 5) & 0xFFFF, 0x0000_00FF, "red at the left edge");
        assert_eq!(pixel_at(&r, 9, 5) & 0x00FF_0000, 0x00FF_0000, "blue at the right edge");

        // Contain keeps the full 2:1 image and letterboxes vertically.
        r.clear(theme::rgb(0, 0, 0));
        r.draw_rgba(&img, Rect::new(0, 0, 20, 20), RgbaFit::Contain);
        assert_eq!(pixel_at(&r, 4, 10), 0x0000_00FF, "red left half");
        assert_eq!(pixel_at(&r, 15, 10) & 0x00FF_0000, 0x00FF_0000, "blue right half");
        assert_eq!(pixel_at(&r, 10, 0), 0, "letterbox stays background");
    }

    #[test]
    fn fill_rect_alpha_blends_a_scrim() {
        let Ok(mut r) = Renderer::new(10, 10, 96) else {
            return;
        };
        r.clear(theme::rgb(255, 255, 255));
        r.fill_rect_alpha(Rect::new(0, 0, 10, 10), theme::rgb(0, 0, 0), 128);
        let v = pixel_at(&r, 5, 5);
        assert_eq!(v & 0xFF, 127);
        assert_eq!((v >> 8) & 0xFF, 127);
        assert_eq!((v >> 16) & 0xFF, 127);
    }

    #[test]
    fn decoded_lunar_asset_draws_into_the_canvas() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join(crate::gui::lunar_assets::REL_ROOT);
        let Ok(img) = crate::gui::lunar_assets::load_image(&root.join("logo").join("logo-64x64.png"))
        else {
            return; // asset folder absent: the vector fallback path is covered elsewhere
        };
        let Ok(mut r) = Renderer::new(80, 80, 96) else {
            return;
        };
        r.clear(theme::BG);
        assert!(r.draw_rgba(&img, Rect::new(0, 0, 64, 64), RgbaFit::Contain));
        let background = theme::BG.0;
        let changed = (0..64)
            .flat_map(|y| (0..64).map(move |x| (x, y)))
            .filter(|&(x, y)| pixel_at(&r, x, y) != background)
            .count();
        assert!(changed > 0, "the decoded logo painted pixels");
    }
}
