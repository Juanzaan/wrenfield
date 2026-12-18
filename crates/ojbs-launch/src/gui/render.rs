//! Double-buffered 32-bpp DIB canvas and GDI drawing helpers.
//!
//! Everything the launcher paints goes through [`Renderer`]: one memory DC backed by a
//! top-down DIB section (lifted from `ojbs-hud/src/platform.rs`), cached brushes/pens and
//! cached fonts. `WM_PAINT` renders a full frame into the DIB and `BitBlt`s it to the window
//! DC, so there is no flicker and no `WM_ERASEBKGND`.

use std::collections::HashMap;
use std::ffi::c_void;
use std::mem::{size_of, zeroed};

use windows::core::PCWSTR;
use windows::Win32::Foundation::{COLORREF, RECT};
use windows::Win32::Graphics::Gdi::{
    BitBlt, CreateCompatibleDC, CreateDIBSection, CreateFontW, CreatePen, CreateSolidBrush,
    DeleteDC, DeleteObject, DrawTextW, FillRect, GetStockObject, GetTextExtentPoint32W,
    IntersectClipRect, LineTo, MoveToEx, RestoreDC, RoundRect, SaveDC, SelectObject, SetBkMode,
    SetTextColor, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS,
    DEFAULT_CHARSET, DEFAULT_PITCH, DIB_RGB_COLORS, DT_END_ELLIPSIS, DT_LEFT, DT_NOPREFIX,
    DT_SINGLELINE, DT_VCENTER, DT_WORDBREAK, FF_DONTCARE, FW_BOLD, FW_NORMAL, FW_SEMIBOLD,
    HBITMAP, HBRUSH, HDC, HFONT, HGDIOBJ, HPEN, NULL_BRUSH, NULL_PEN, OUT_DEFAULT_PRECIS,
    PS_SOLID, SRCCOPY, TRANSPARENT,
};

use super::theme::Metrics;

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

/// Text roles; the pixel size is `dip_size * dpi / 96`, rebuilt on `WM_DPICHANGED`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FontRole {
    /// 14 px Segoe UI regular.
    Body,
    /// 14 px Segoe UI semibold.
    BodySemibold,
    /// 12 px Segoe UI regular.
    Caption,
    /// 12 px Segoe UI semibold (uppercase eyebrow labels).
    CaptionSemibold,
    /// 16 px Segoe UI semibold (brand).
    Brand,
    /// 22 px Segoe UI bold (screen headings).
    Heading,
    /// 30 px Segoe UI bold (hero title).
    Title,
    /// 13 px Consolas (paths, values, reserved for logs).
    Mono,
}

impl FontRole {
    const COUNT: usize = 8;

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
        }
    }

    /// (face, size in DIPs, weight, italic)
    fn spec(self) -> (&'static str, i32, i32, bool) {
        match self {
            FontRole::Body => ("Segoe UI", 14, FW_NORMAL.0 as i32, false),
            FontRole::BodySemibold => ("Segoe UI", 14, FW_SEMIBOLD.0 as i32, false),
            FontRole::Caption => ("Segoe UI", 12, FW_NORMAL.0 as i32, false),
            FontRole::CaptionSemibold => ("Segoe UI", 12, FW_SEMIBOLD.0 as i32, false),
            FontRole::Brand => ("Segoe UI", 16, FW_SEMIBOLD.0 as i32, false),
            FontRole::Heading => ("Segoe UI", 22, FW_BOLD.0 as i32, false),
            FontRole::Title => ("Segoe UI", 30, FW_BOLD.0 as i32, false),
            FontRole::Mono => ("Consolas", 13, FW_NORMAL.0 as i32, false),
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
        ] {
            let (face, dip, weight, italic) = role.spec();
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
// Renderer
// ---------------------------------------------------------------------------

/// Owns the DIB canvas, fonts and GDI object caches for one (size, dpi) pair.
pub struct Renderer {
    surface: DibSurface,
    fonts: Fonts,
    brushes: HashMap<u32, HBRUSH>,
    pens: HashMap<(u32, i32), HPEN>,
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
}
