//! Windows platform layer: layered click-through overlay window, low-level input hooks,
//! game-window tracking, the layout editor's input plumbing and the `--check` window scan.

use std::ffi::c_void;
use std::mem::{size_of, zeroed};
use std::path::PathBuf;
use std::sync::atomic::{AtomicPtr, Ordering};
use std::time::Instant;

use ojbs_core::keys::vk_from_name;
use ojbs_core::{Config, GameState, HotkeyAction, InputState, LocalTime, MouseButton};
use windows::core::{w, PCWSTR, PWSTR};
use windows::Win32::Foundation::{
    CloseHandle, COLORREF, GetLastError, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM,
};
use windows::Win32::Graphics::Gdi::{
    ClientToScreen, CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, ScreenToClient,
    SelectObject, AC_SRC_ALPHA, AC_SRC_OVER, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, BLENDFUNCTION,
    DIB_RGB_COLORS, HBITMAP, HDC, HGDIOBJ,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_FORMAT, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::HiDpi::{SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, VK_CONTROL, VK_SHIFT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, CreateWindowExW, DefWindowProcW, DispatchMessageW, EnumWindows, GetClassNameW,
    GetClientRect, GetCursorPos, GetForegroundWindow, GetMessageW, GetWindowLongPtrW,
    GetWindowTextLengthW, GetWindowTextW, GetWindowThreadProcessId, IsIconic, IsWindowVisible,
    LoadCursorW, PostQuitMessage, RegisterClassW, SetCursor, SetTimer, SetWindowLongPtrW,
    SetWindowPos, SetWindowsHookExW, ShowWindow, TranslateMessage, UnhookWindowsHookEx,
    UpdateLayeredWindow, DestroyWindow, KillTimer, GWL_EXSTYLE, HHOOK, HWND_TOPMOST,
    IDC_ARROW, KBDLLHOOKSTRUCT, MSG, SWP_NOACTIVATE, SWP_SHOWWINDOW, SW_HIDE, SW_SHOWNOACTIVATE,
    ULW_ALPHA, WH_KEYBOARD_LL, WH_MOUSE_LL, WNDCLASSW, WM_KEYDOWN, WM_KEYUP, WM_LBUTTONDOWN,
    WM_LBUTTONUP, WM_RBUTTONDOWN, WM_RBUTTONUP, WM_SETCURSOR, WM_SYSKEYDOWN, WM_SYSKEYUP,
    WM_TIMER, WM_DESTROY, CS_HREDRAW, CS_VREDRAW, WS_EX_LAYERED, WS_EX_NOACTIVATE,
    WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
};

use crate::canvas::{Canvas, ElementRect};
use crate::editor::{Debounce, Editor, EditorKey, Modifiers};
use crate::hud;
use crate::hud_cache::HudCache;
use crate::hud_settings::HudSettings;
use crate::hud_style::{argb_to_rgba, DEFAULT_TEXT_ARGB, TOOLTIP_ARGB};

/// Single-threaded app pointer: hooks and the window proc both run on the UI thread that
/// owns the message loop, so they can hand the same `&mut App` back and forth without locks.
static APP: AtomicPtr<App> = AtomicPtr::new(std::ptr::null_mut());

/// A mouse event captured by the hook and replayed at the next frame, when the editor's
/// hit map for the current layout is available.
enum MouseEvent {
    Down(f32, f32, Modifiers),
    Up,
}

// ---------------------------------------------------------------------------
// Config helpers shared with main
// ---------------------------------------------------------------------------

/// Candidate HUD fonts, in order of preference. All ship with Windows 10/11.
pub const FONT_CANDIDATES: [&str; 3] = [
    r"C:\Windows\Fonts\consolab.ttf",
    r"C:\Windows\Fonts\segoeuib.ttf",
    r"C:\Windows\Fonts\segoeui.ttf",
];

pub fn resolve_font_path(cfg: &Config) -> Option<PathBuf> {
    let custom = cfg.hud.font_path.trim();
    if !custom.is_empty() && std::path::Path::new(custom).is_file() {
        return Some(PathBuf::from(custom));
    }
    FONT_CANDIDATES
        .iter()
        .map(PathBuf::from)
        .find(|p| p.is_file())
}

/// `true` while a key is physically held. Used for Ctrl/Shift modifiers around clicks and
/// for editor keys that arrive through the low-level hook.
fn key_held(vk: u16) -> bool {
    unsafe { (GetAsyncKeyState(vk as i32) as u16 & 0x8000) != 0 }
}

fn current_modifiers() -> Modifiers {
    Modifiers {
        ctrl: key_held(VK_CONTROL.0),
        shift: key_held(VK_SHIFT.0),
    }
}

// ---------------------------------------------------------------------------
// Window scan (used by --check and by the overlay to find the game window)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct WindowInfo {
    pub hwnd: isize,
    pub title: String,
    pub class: String,
    pub process: String,
    pub matched: bool,
}

fn wide_string(ptr: *const u16, len: usize) -> String {
    if ptr.is_null() || len == 0 {
        return String::new();
    }
    let slice = unsafe { std::slice::from_raw_parts(ptr, len) };
    String::from_utf16_lossy(slice)
}

unsafe fn window_title(hwnd: HWND) -> String {
    let len = GetWindowTextLengthW(hwnd);
    if len <= 0 {
        return String::new();
    }
    let mut buf = vec![0u16; len as usize + 1];
    let n = GetWindowTextW(hwnd, &mut buf);
    wide_string(buf.as_ptr(), n.max(0) as usize)
}

unsafe fn window_class(hwnd: HWND) -> String {
    let mut buf = [0u16; 256];
    let n = GetClassNameW(hwnd, &mut buf);
    wide_string(buf.as_ptr(), n.max(0) as usize)
}

unsafe fn process_basename(hwnd: HWND) -> String {
    let mut pid: u32 = 0;
    GetWindowThreadProcessId(hwnd, Some(&mut pid));
    if pid == 0 {
        return String::new();
    }
    let Ok(handle) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
        return String::new();
    };
    let mut buf = [0u16; 1024];
    let mut len = buf.len() as u32;
    let ok = QueryFullProcessImageNameW(handle, PROCESS_NAME_FORMAT(0), PWSTR(buf.as_mut_ptr()), &mut len).is_ok();
    let _ = CloseHandle(handle);
    if !ok {
        return String::new();
    }
    let full = String::from_utf16_lossy(&buf[..len as usize]);
    full.rsplit(['\\', '/']).next().unwrap_or(&full).to_string()
}

fn window_matches(info: &WindowInfo, cfg: &Config, title_override: Option<&str>) -> bool {
    if let Some(needle) = title_override {
        let needle = needle.trim().to_lowercase();
        if needle.is_empty() {
            return false;
        }
        return info.title.to_lowercase().contains(&needle);
    }
    let g = &cfg.general;
    let proc_ok = !info.process.is_empty()
        && g.process_names.iter().any(|n| n.eq_ignore_ascii_case(&info.process));
    if !proc_ok {
        return false;
    }
    let class_ok = !info.class.is_empty() && g.class_names.iter().any(|c| c.eq_ignore_ascii_case(&info.class));
    let title_lower = info.title.to_lowercase();
    let title_ok = g.title_hints.iter().any(|h| {
        let h = h.to_lowercase();
        !h.is_empty() && title_lower.contains(&h)
    });
    class_ok || title_ok
}

struct ScanCtx<'a> {
    cfg: &'a Config,
    title_override: Option<&'a str>,
    results: Vec<WindowInfo>,
}

unsafe extern "system" fn enum_proc(hwnd: HWND, lparam: LPARAM) -> windows::Win32::Foundation::BOOL {
    let ctx = &mut *(lparam.0 as *mut ScanCtx);
    if !IsWindowVisible(hwnd).as_bool() || IsIconic(hwnd).as_bool() {
        return windows::Win32::Foundation::BOOL(1);
    }
    let title = window_title(hwnd);
    if title.is_empty() {
        return windows::Win32::Foundation::BOOL(1);
    }
    let class = window_class(hwnd);
    let process = process_basename(hwnd);
    let mut info = WindowInfo {
        hwnd: hwnd.0 as isize,
        title,
        class,
        process,
        matched: false,
    };
    info.matched = window_matches(&info, ctx.cfg, ctx.title_override);
    ctx.results.push(info);
    windows::Win32::Foundation::BOOL(1)
}

/// Visible, non-minimized, titled top-level windows. `matched` says whether the game-window
/// rule accepts it.
pub fn scan_windows(cfg: &Config, title_override: Option<&str>) -> Vec<WindowInfo> {
    let mut ctx = ScanCtx {
        cfg,
        title_override,
        results: Vec::new(),
    };
    unsafe {
        let _ = EnumWindows(Some(enum_proc), LPARAM(&mut ctx as *mut ScanCtx as isize));
    }
    // Topmost/last-activated windows are not guaranteed first; put matches in front so
    // --check output and target lookup are stable.
    ctx.results.sort_by_key(|w| !w.matched);
    ctx.results
}

pub fn check_report(cfg: &Config, title_override: Option<&str>) -> String {
    use std::fmt::Write as _;
    let mut out = String::new();
    let g = &cfg.general;
    match title_override {
        Some(t) => {
            let _ = writeln!(out, "rule: any visible window whose title contains \"{t}\" (case-insensitive)");
        }
        None => {
            let _ = writeln!(
                out,
                "rule: process in [{}] AND (class in [{}] OR title contains one of [{}])",
                g.process_names.join(", "),
                g.class_names.join(", "),
                g.title_hints.join(", ")
            );
        }
    }
    let windows = scan_windows(cfg, title_override);
    let matched: Vec<&WindowInfo> = windows.iter().filter(|w| w.matched).collect();
    let _ = writeln!(out, "matched windows: {}", matched.len());
    for w in &matched {
        let _ = writeln!(
            out,
            "  - hwnd=0x{:X} title=\"{}\" class=\"{}\" process=\"{}\"",
            w.hwnd, w.title, w.class, w.process
        );
    }
    if matched.is_empty() {
        let _ = writeln!(out, "no match; visible windows seen (up to 12):");
        for w in windows.iter().take(12) {
            let _ = writeln!(
                out,
                "  - title=\"{}\" class=\"{}\" process=\"{}\"",
                w.title, w.class, w.process
            );
        }
    }
    out
}

// ---------------------------------------------------------------------------
// DIB surface for UpdateLayeredWindow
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
            biHeight: -height, // top-down rows match the canvas layout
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
// App
// ---------------------------------------------------------------------------

struct App {
    cfg: Config,
    cfg_path: PathBuf,
    /// Per-element HUD settings persisted by the editor.
    settings: HudSettings,
    settings_path: PathBuf,
    title_override: Option<String>,
    input: InputState,
    canvas: Canvas,
    /// Per-module rasterised text and measurement cache, kept across frames.
    hud_cache: HudCache,
    hwnd: HWND,
    target: HWND,
    dib: Option<DibSurface>,
    shown: bool,
    /// Live state file written by the agent; `None` disables state-driven modules.
    state_path: Option<PathBuf>,
    state: Option<GameState>,
    state_read_at: Option<Instant>,
    /// Seconds spent in a world since the HUD started, accumulated only while a fresh
    /// snapshot says `in_game`.
    playtime: std::time::Duration,
    playtime_at: Option<Instant>,
    /// Layout editor state; inactive means the overlay stays click-through.
    editor: Editor,
    /// Module boxes from the last frame, in draw order.
    bounds: Vec<ElementRect>,
    /// Mouse events captured by the hook since the last frame.
    pending_mouse: Vec<MouseEvent>,
    /// Save debounce shared by every editor change.
    save_debounce: Debounce,
    /// Set when the config on disk could not be parsed and defaults are in use.
    config_warning: Option<String>,
}

impl App {
    /// Re-read the agent's state file at most every 100 ms. Missing or unreadable files keep
    /// the previous snapshot so a transient rename during the agent's atomic write never
    /// flickers the HUD.
    fn refresh_state(&mut self, now: Instant) {
        let Some(path) = self.state_path.as_deref() else {
            return;
        };
        if let Some(at) = self.state_read_at {
            if now.duration_since(at).as_millis() < 100 {
                return;
            }
        }
        self.state_read_at = Some(now);
        if let Some(state) = GameState::load(path) {
            self.state = Some(state);
        }
    }

    /// Cursor position in canvas pixels. The overlay sits exactly over the game's client
    /// area, so screen coordinates map 1:1 onto the canvas (the process is per-monitor
    /// DPI aware, which keeps physical pixels consistent across monitors).
    unsafe fn cursor_in_canvas(&self) -> (f32, f32) {
        let mut pt = POINT::default();
        if GetCursorPos(&mut pt).is_err() {
            return (0.0, 0.0);
        }
        let _ = ScreenToClient(self.hwnd, &mut pt);
        (pt.x as f32, pt.y as f32)
    }

    /// Click-through is the normal mode; the editor needs real mouse input, so the
    /// `WS_EX_TRANSPARENT` bit comes off while it is open.
    unsafe fn set_click_through(&self, on: bool) {
        let ex = GetWindowLongPtrW(self.hwnd, GWL_EXSTYLE);
        let flag = WS_EX_TRANSPARENT.0 as isize;
        let next = if on { ex | flag } else { ex & !flag };
        if next != ex {
            SetWindowLongPtrW(self.hwnd, GWL_EXSTYLE, next);
        }
    }

    fn toggle_editor(&mut self, want: Option<bool>) {
        let want = want.unwrap_or(!self.editor.active);
        if self.editor.set_active(want) {
            unsafe { self.set_click_through(!self.editor.active) };
        }
    }

    /// Handles editor keys. Returns true when the key belongs to the editor and must not
    /// reach module hotkeys.
    unsafe fn handle_editor_key(&mut self, vk: u16) -> bool {
        let mods = current_modifiers();
        let step = if mods.shift { 10 } else { 1 };
        // While the search box is focused it owns typing: letters, digits, space
        // and backspace edit the query, Escape only leaves the box.
        if self.editor.search_focused() {
            let key = match vk {
                0x1B => EditorKey::Escape,
                0x08 => EditorKey::Backspace,
                0x20 => EditorKey::Char(' '),
                0x21 => EditorKey::PageUp,
                0x22 => EditorKey::PageDown,
                0x2D => EditorKey::Char('-'),
                0xBD => EditorKey::Char('-'),
                0xBE => EditorKey::Char('.'),
                0x30..=0x39 => EditorKey::Char(vk as u8 as char),
                0x41..=0x5A => EditorKey::Char((vk as u8 as char).to_ascii_lowercase()),
                _ => return true,
            };
            self.editor.key(&mut self.cfg, key);
            return true;
        }
        let key = match vk {
            0x1B => EditorKey::Escape,                                            // Esc
            0x09 if mods.shift => EditorKey::TabBack,                             // Shift+Tab
            0x09 => EditorKey::Tab,                                              // Tab
            0x52 if !mods.ctrl => EditorKey::Reset,                               // R
            0x2E => EditorKey::Delete,                                           // Del
            0x5A if mods.ctrl => EditorKey::Undo,                                 // Ctrl+Z
            0x59 if mods.ctrl => EditorKey::Redo,                                 // Ctrl+Y
            0x41 if mods.ctrl => EditorKey::SelectAll,                            // Ctrl+A
            0x47 if !mods.ctrl => EditorKey::ToggleGrid,                          // G
            0x53 if !mods.ctrl => EditorKey::ToggleSnap,                          // S
            0xBF => EditorKey::Search,                                           // /
            0x21 => EditorKey::PageUp,                                           // PgUp
            0x22 => EditorKey::PageDown,                                         // PgDn
            0x25 => EditorKey::Nudge { dx: -step, dy: 0 },                        // Left
            0x26 => EditorKey::Nudge { dx: 0, dy: -step },                        // Up
            0x27 => EditorKey::Nudge { dx: step, dy: 0 },                         // Right
            0x28 => EditorKey::Nudge { dx: 0, dy: step },                         // Down
            _ => return false,
        };
        self.editor.key(&mut self.cfg, key);
        true
    }

    unsafe fn tick(&mut self) {
        let now = Instant::now();

        // Reconcile held state with the OS each frame: a missed key-up can never leave a
        // box stuck lit, and clicks without a matching hook event still count as held.
        for vk in [0x57u16, 0x41, 0x53, 0x44, 0x20] {
            let down = (GetAsyncKeyState(vk as i32) as u16 & 0x8000) != 0;
            self.input.sync_key(vk, down);
        }
        let left_down = (GetAsyncKeyState(0x01) as u16 & 0x8000) != 0;
        let right_down = (GetAsyncKeyState(0x02) as u16 & 0x8000) != 0;
        self.input.sync_mouse(MouseButton::Left, left_down);
        self.input.sync_mouse(MouseButton::Right, right_down);

        let target = match self.current_target() {
            Some(t) => t,
            None => {
                self.hide();
                return;
            }
        };
        let focused = GetForegroundWindow() == target;
        // The editor stays usable while the game is in the background; the HUD itself does not.
        if self.cfg.general.only_when_focused && !focused && !self.editor.active {
            self.hide();
            return;
        }

        let mut rc = RECT::default();
        if GetClientRect(target, &mut rc).is_err() {
            self.hide();
            return;
        }
        let w = rc.right - rc.left;
        let h = rc.bottom - rc.top;
        if w <= 0 || h <= 0 {
            self.hide();
            return;
        }
        let mut origin = POINT { x: 0, y: 0 };
        if !ClientToScreen(target, &mut origin).as_bool() {
            self.hide();
            return;
        }

        if !self.ensure_surface(w, h) {
            self.hide();
            return;
        }

        // Editor input: queued press/release events first, then the live cursor so a drag
        // tracks every frame without a flood of hook events.
        if self.editor.active {
            let (cx, cy) = self.cursor_in_canvas();
            for ev in std::mem::take(&mut self.pending_mouse) {
                match ev {
                    MouseEvent::Down(x, y, mods) => self.editor.mouse_down(&mut self.cfg, x, y, mods),
                    MouseEvent::Up => {
                        self.editor.mouse_move(&mut self.cfg, cx, cy);
                        self.editor.mouse_up();
                    }
                }
            }
            self.editor.mouse_move(&mut self.cfg, cx, cy);
        } else {
            self.pending_mouse.clear();
        }

        // A resolution/DPI change invalidates the layout; pull boxes back in before drawing.
        if self.editor.needs_clamp((w as u32, h as u32)) && !self.bounds.is_empty() {
            self.editor.clamp_all(&mut self.cfg, w as f32, h as f32);
        }

        let st = GetLocalTime();
        let local = LocalTime::new(st.wHour as u8, st.wMinute as u8, st.wSecond as u8);
        self.refresh_state(now);
        let fresh = ojbs_core::game_state::now_ms();
        let state = self.state.as_ref().filter(|s| s.is_fresh(fresh, 5_000));
        // Accumulate in-world playtime between frames; cap a single delta so a suspended
        // or locked session cannot dump minutes into the counter on resume.
        if let Some(prev) = self.playtime_at {
            if let Some(st) = state {
                self.playtime +=
                    playtime_delta(st.in_game, now.saturating_duration_since(prev));
            }
        }
        self.playtime_at = Some(now);
        let playtime_secs = self.playtime.as_secs();
        let editor_active = self.editor.active;
        let bounds = hud::render_with_cache(
            &mut self.canvas,
            &self.cfg,
            &mut self.input,
            now,
            local,
            state,
            playtime_secs,
            editor_active,
            &mut self.hud_cache,
        );
        self.bounds = bounds;
        if editor_active {
            let s = self.cfg.hud.scale.clamp(0.5, 4.0);
            self.editor.paint(&mut self.canvas, &self.cfg, &self.bounds, s);
            if let Some(warning) = self.config_warning.as_deref() {
                let text = format!("config: {warning} - defaults in use, file untouched");
                self.canvas.fill_rounded_rect(
                    6.0,
                    6.0,
                    420.0,
                    20.0,
                    crate::hud_style::DEFAULT_RADIUS,
                    argb_to_rgba(TOOLTIP_ARGB),
                );
                self.canvas.draw_text(
                    12.0,
                    11.0,
                    &text,
                    10.0,
                    argb_to_rgba(DEFAULT_TEXT_ARGB as u32),
                );
            }
        }

        // Debounced save: one write 250 ms after the last editor change.
        if self.editor.take_dirty() {
            self.save_debounce.mark(now);
        }
        if self.save_debounce.due(now) {
            self.persist();
        }

        let dib = self.dib.as_ref().expect("surface ensured before render");
        std::ptr::copy_nonoverlapping(
            self.canvas.pixels().as_ptr(),
            dib.bits,
            (w as usize) * (h as usize),
        );

        let size = SIZE { cx: w, cy: h };
        let src = POINT { x: 0, y: 0 };
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: 255,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        let updated = UpdateLayeredWindow(
            self.hwnd,
            None,
            Some(&origin),
            Some(&size),
            dib.mem_dc,
            Some(&src),
            COLORREF(0),
            Some(&blend),
            ULW_ALPHA,
        );
        if updated.is_err() {
            self.hide();
            return;
        }

        if !self.shown {
            let _ = ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
            self.shown = true;
        }
        // Keep above the game (and any other topmost windows) and glued to the client area.
        let _ = SetWindowPos(
            self.hwnd,
            HWND_TOPMOST,
            origin.x,
            origin.y,
            w,
            h,
            SWP_NOACTIVATE | SWP_SHOWWINDOW,
        );
    }

    unsafe fn ensure_surface(&mut self, w: i32, h: i32) -> bool {
        let same = self.canvas.width() == w as u32
            && self.canvas.height() == h as u32
            && self
                .dib
                .as_ref()
                .map_or(false, |d| d.width == w && d.height == h);
        if same {
            return true;
        }
        self.canvas.resize(w as u32, h as u32);
        self.dib = DibSurface::new(w, h).ok();
        self.dib.is_some()
    }

    unsafe fn current_target(&mut self) -> Option<HWND> {
        if self.target != HWND::default()
            && IsWindowVisible(self.target).as_bool()
            && !IsIconic(self.target).as_bool()
        {
            return Some(self.target);
        }
        let override_sub = self.title_override.as_deref().or_else(|| {
            let s = self.cfg.general.window_title_override.trim();
            if s.is_empty() {
                None
            } else {
                Some(s)
            }
        });
        let found = scan_windows(&self.cfg, override_sub)
            .into_iter()
            .find(|w| w.matched)
            .map(|w| HWND(w.hwnd as *mut c_void));
        self.target = found.unwrap_or_default();
        found
    }

    unsafe fn hide(&mut self) {
        if self.shown {
            let _ = ShowWindow(self.hwnd, SW_HIDE);
            self.shown = false;
        }
    }

    /// Saves any pending editor change before the process stops.
    fn flush_save(&mut self) {
        let dirty = self.editor.take_dirty();
        if !(self.save_debounce.pending() || dirty) {
            return;
        }
        self.persist();
    }

    /// Writes the live config and the per-element HUD settings.
    ///
    /// The settings document is captured from the config at save time, so a
    /// hotkey toggle (which bypasses the editor) is persisted too. A failure
    /// keeps the change marked so a later flush can retry.
    fn persist(&mut self) {
        self.settings.capture(&self.cfg);
        let mut ok = true;
        if let Err(e) = self.cfg.save(&self.cfg_path) {
            eprintln!("ojbs-hud: could not save config: {e}");
            ok = false;
        }
        if let Err(e) = self.settings.save(&self.settings_path) {
            eprintln!(
                "ojbs-hud: could not save HUD settings {}: {e}",
                self.settings_path.display()
            );
            ok = false;
        }
        if ok {
            self.save_debounce = Debounce::default();
        } else {
            self.editor.mark_dirty();
        }
    }

    unsafe fn on_key_down(&mut self, vk: u16) {
        let now = Instant::now();
        if !self.input.key_down(vk, now) {
            return; // auto-repeat
        }
        let editor_vk = vk_from_name(&self.cfg.hud.editor.toggle_key).unwrap_or(0x77); // F8
        if vk == editor_vk {
            self.toggle_editor(None);
            return;
        }
        if self.editor.active {
            if self.handle_editor_key(vk) {
                if !self.editor.active {
                    self.set_click_through(true);
                    self.flush_save();
                }
                return;
            }
            // The exit key still works while editing; module hotkeys stay swallowed.
            if let Some(HotkeyAction::Exit) = self.cfg.hotkey_action(vk) {
                self.flush_save();
                PostQuitMessage(0);
            }
            return;
        }
        match self.cfg.hotkey_action(vk) {
            Some(HotkeyAction::Exit) => {
                self.flush_save();
                PostQuitMessage(0);
            }
            Some(HotkeyAction::Toggle(id)) => {
                self.cfg.toggle_module(&id);
                // Keep the settings document in step: it is the file that wins
                // on the next start.
                self.persist();
            }
            None => {}
        }
    }

    unsafe fn on_key_up(&mut self, vk: u16) {
        self.input.key_up(vk);
    }
}

// ---------------------------------------------------------------------------
// Hooks and window proc
// ---------------------------------------------------------------------------

unsafe extern "system" fn keyboard_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code == 0 {
        // HC_ACTION
        let ptr = APP.load(Ordering::Relaxed);
        if !ptr.is_null() {
            let app = &mut *ptr;
            let kb = &*(lparam.0 as *const KBDLLHOOKSTRUCT);
            let msg = wparam.0 as u32;
            match msg {
                m if m == WM_KEYDOWN || m == WM_SYSKEYDOWN => app.on_key_down(kb.vkCode as u16),
                m if m == WM_KEYUP || m == WM_SYSKEYUP => app.on_key_up(kb.vkCode as u16),
                _ => {}
            }
        }
    }
    CallNextHookEx(None, code, wparam, lparam)
}

unsafe extern "system" fn mouse_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code == 0 {
        let ptr = APP.load(Ordering::Relaxed);
        if !ptr.is_null() {
            let app = &mut *ptr;
            let msg = wparam.0 as u32;
            if msg == WM_LBUTTONDOWN {
                app.input.mouse_down(MouseButton::Left, Instant::now());
                if app.editor.active {
                    let (x, y) = app.cursor_in_canvas();
                    // Clicks outside the overlay belong to other windows even while it is
                    // not click-through; only inside presses drive the editor.
                    if x >= 0.0
                        && y >= 0.0
                        && x < app.canvas.width() as f32
                        && y < app.canvas.height() as f32
                    {
                        app.pending_mouse.push(MouseEvent::Down(x, y, current_modifiers()));
                    }
                }
            } else if msg == WM_LBUTTONUP {
                app.input.mouse_up(MouseButton::Left);
                if app.editor.active {
                    app.pending_mouse.push(MouseEvent::Up);
                }
            } else if msg == WM_RBUTTONDOWN {
                app.input.mouse_down(MouseButton::Right, Instant::now());
            } else if msg == WM_RBUTTONUP {
                app.input.mouse_up(MouseButton::Right);
            }
        }
    }
    CallNextHookEx(None, code, wparam, lparam)
}

unsafe extern "system" fn wnd_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_TIMER => {
            let ptr = APP.load(Ordering::Relaxed);
            if !ptr.is_null() {
                let app = &mut *ptr;
                app.tick();
            }
            LRESULT(0)
        }
        WM_SETCURSOR => {
            // The window class has no cursor of its own; without this the editor would
            // draw no pointer over its own surface.
            if let Ok(cursor) = LoadCursorW(None, IDC_ARROW) {
                SetCursor(cursor);
            }
            LRESULT(1)
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

// ---------------------------------------------------------------------------
// Entry
// ---------------------------------------------------------------------------

#[allow(clippy::too_many_arguments)]
pub fn run(
    mut cfg: Config,
    config_path: PathBuf,
    settings_path: PathBuf,
    title_override: Option<String>,
    state_path: Option<PathBuf>,
    start_editor: bool,
    config_warning: Option<String>,
) -> Result<(), String> {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }

    // The settings document wins over config.json for the rows it carries; a
    // malformed file warns and leaves the live config alone.
    let (settings, settings_warning) = HudSettings::load_or_default(&settings_path);
    if let Some(warning) = settings_warning {
        eprintln!("ojbs-hud: HUD settings: {warning}; defaults left in place, file untouched");
    }
    settings.apply(&mut cfg);

    let font_path = resolve_font_path(&cfg).ok_or_else(|| "no usable system font found".to_string())?;
    let font_bytes = std::fs::read(&font_path).map_err(|e| format!("read font {}: {e}", font_path.display()))?;
    let canvas = Canvas::with_lunar_fonts(16, 16, &font_bytes)?;

    let hmodule = unsafe { GetModuleHandleW(None) }.map_err(|e| format!("GetModuleHandleW: {e}"))?;
    let hinstance = windows::Win32::Foundation::HINSTANCE(hmodule.0);

    let class_name = w!("OjbsHudOverlay");
    unsafe {
        let wc = WNDCLASSW {
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(wnd_proc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinstance,
            hIcon: Default::default(),
            hCursor: Default::default(),
            hbrBackground: Default::default(),
            lpszMenuName: PCWSTR::null(),
            lpszClassName: class_name,
        };
        if RegisterClassW(&wc) == 0 {
            let err = GetLastError();
            return Err(format!("RegisterClassW failed: {err:?}"));
        }
    }

    // The editor needs mouse input; normal mode is click-through.
    let mut ex_style = WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
    if !start_editor {
        ex_style |= WS_EX_TRANSPARENT;
    }
    let hwnd = unsafe {
        CreateWindowExW(
            ex_style,
            class_name,
            w!("ojbs-hud"),
            WS_POPUP,
            0,
            0,
            16,
            16,
            HWND::default(),
            None,
            hinstance,
            None,
        )
    }
    .map_err(|e| format!("CreateWindowExW failed: {e}"))?;

    let mut app = Box::new(App {
        cfg,
        cfg_path: config_path,
        settings,
        settings_path,
        title_override,
        input: InputState::new(),
        canvas,
        hud_cache: HudCache::new(),
        hwnd,
        target: HWND::default(),
        dib: None,
        shown: false,
        state_path,
        state: None,
        state_read_at: None,
        playtime: std::time::Duration::ZERO,
        playtime_at: None,
        editor: Editor::default(),
        bounds: Vec::new(),
        pending_mouse: Vec::new(),
        save_debounce: Debounce::default(),
        config_warning,
    });
    // `--editor` opens the editor on a cold start; the first measured frame clamps the layout.
    app.editor.set_active(start_editor);

    // Ownership moves into the raw pointer: the `Box::from_raw` in the teardown
    // below must be the only owner, or the allocation is freed twice.
    let app_ptr: *mut App = Box::into_raw(app);
    APP.store(app_ptr, Ordering::Relaxed);

    let mut kb_hook: Option<HHOOK> = None;
    let mut mouse_hook: Option<HHOOK> = None;
    let mut result: Result<(), String> = Ok(());

    unsafe {
        match SetWindowsHookExW(WH_KEYBOARD_LL, Some(keyboard_proc), hinstance, 0) {
            Ok(h) => kb_hook = Some(h),
            Err(e) => result = Err(format!("keyboard hook failed: {e}")),
        }
        if result.is_ok() {
            match SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_proc), hinstance, 0) {
                Ok(h) => mouse_hook = Some(h),
                Err(e) => result = Err(format!("mouse hook failed: {e}")),
            }
        }
        if result.is_ok() && SetTimer(hwnd, 1, 16, None) == 0 {
            result = Err("SetTimer failed".to_string());
        }

        if result.is_ok() {
            let mut msg = MSG::default();
            loop {
                let r = GetMessageW(&mut msg, None, 0, 0);
                if r.0 <= 0 {
                    break;
                }
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }

        let _ = KillTimer(hwnd, 1);
        if let Some(h) = mouse_hook {
            let _ = UnhookWindowsHookEx(h);
        }
        if let Some(h) = kb_hook {
            let _ = UnhookWindowsHookEx(h);
        }
        let _ = DestroyWindow(hwnd);
    }

    APP.store(std::ptr::null_mut(), Ordering::Relaxed);
    // Own the box again so App (canvas, DIB surface, config) drops in order.
    let mut app = unsafe { Box::from_raw(app_ptr) };
    app.flush_save();
    drop(app);

    result
}

/// Longest wall-clock span one frame may add to the in-world playtime counter. A
/// suspended or debugger-paused session resumes with a huge delta; the counter
/// should not jump by minutes for time the player was not playing.
pub const MAX_PLAYTIME_DELTA: std::time::Duration = std::time::Duration::from_secs(5);

/// Playtime added for one frame: nothing outside a world, and at most
/// [`MAX_PLAYTIME_DELTA`] after a pause.
fn playtime_delta(in_game: bool, delta: std::time::Duration) -> std::time::Duration {
    if in_game {
        delta.min(MAX_PLAYTIME_DELTA)
    } else {
        std::time::Duration::ZERO
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn playtime_accumulates_only_in_a_world_and_caps_one_delta() {
        assert_eq!(
            playtime_delta(false, Duration::from_secs(2)),
            Duration::ZERO,
            "a fresh snapshot outside a world (menu, title screen) adds nothing"
        );
        assert_eq!(
            playtime_delta(true, Duration::from_millis(500)),
            Duration::from_millis(500)
        );
        assert_eq!(
            playtime_delta(true, Duration::from_secs(60)),
            MAX_PLAYTIME_DELTA,
            "a suspended session cannot dump minutes into the counter"
        );
    }
}
