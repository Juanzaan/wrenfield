//! Windows platform layer: layered click-through overlay window, low-level input hooks,
//! game-window tracking and the `--check` window scan.

use std::ffi::c_void;
use std::mem::{size_of, zeroed};
use std::path::PathBuf;
use std::sync::atomic::{AtomicPtr, Ordering};
use std::time::Instant;

use ojbs_core::{Config, GameState, HotkeyAction, InputState, LocalTime, MouseButton};
use windows::core::{w, PCWSTR, PWSTR};
use windows::Win32::Foundation::{
    CloseHandle, COLORREF, GetLastError, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM,
};
use windows::Win32::Graphics::Gdi::{
    ClientToScreen, CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, SelectObject,
    AC_SRC_ALPHA, AC_SRC_OVER, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, BLENDFUNCTION,
    DIB_RGB_COLORS, HBITMAP, HDC, HGDIOBJ,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_FORMAT, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::HiDpi::{SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2};
use windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, CreateWindowExW, DefWindowProcW, DispatchMessageW, EnumWindows, GetClassNameW,
    GetClientRect, GetForegroundWindow, GetMessageW, GetWindowTextLengthW, GetWindowTextW,
    GetWindowThreadProcessId, IsIconic, IsWindowVisible, PostQuitMessage, RegisterClassW,
    SetTimer, SetWindowPos, SetWindowsHookExW, ShowWindow, TranslateMessage, UnhookWindowsHookEx,
    UpdateLayeredWindow, DestroyWindow, KillTimer, HHOOK, HWND_TOPMOST, KBDLLHOOKSTRUCT, MSG,
    SWP_NOACTIVATE, SWP_SHOWWINDOW, SW_HIDE, SW_SHOWNOACTIVATE, ULW_ALPHA, WH_KEYBOARD_LL,
    WH_MOUSE_LL, WNDCLASSW, WM_KEYDOWN, WM_KEYUP, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_RBUTTONDOWN,
    WM_RBUTTONUP, WM_SYSKEYDOWN, WM_SYSKEYUP, WM_TIMER, WM_DESTROY, CS_HREDRAW, CS_VREDRAW,
    WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
};

use crate::canvas::Canvas;
use crate::hud;

/// Single-threaded app pointer: hooks and the window proc both run on the UI thread that
/// owns the message loop, so they can hand the same `&mut App` back and forth without locks.
static APP: AtomicPtr<App> = AtomicPtr::new(std::ptr::null_mut());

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
    title_override: Option<String>,
    input: InputState,
    canvas: Canvas,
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
        if self.cfg.general.only_when_focused && !focused {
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

        let st = GetLocalTime();
        let local = LocalTime::new(st.wHour as u8, st.wMinute as u8, st.wSecond as u8);
        self.refresh_state(now);
        let fresh = ojbs_core::game_state::now_ms();
        let state = self.state.as_ref().filter(|s| s.is_fresh(fresh, 5_000));
        // Accumulate in-world playtime between frames; cap a single delta so a suspended
        // or locked session cannot dump minutes into the counter on resume.
        if let Some(prev) = self.playtime_at {
            if state.is_some() {
                let delta = now.saturating_duration_since(prev);
                self.playtime += delta.min(std::time::Duration::from_secs(5));
            }
        }
        self.playtime_at = Some(now);
        let playtime_secs = self.playtime.as_secs();
        hud::render(
            &mut self.canvas,
            &self.cfg,
            &mut self.input,
            now,
            local,
            state,
            playtime_secs,
        );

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

    unsafe fn on_key_down(&mut self, vk: u16) {
        let now = Instant::now();
        if !self.input.key_down(vk, now) {
            return; // auto-repeat
        }
        match self.cfg.hotkey_action(vk) {
            Some(HotkeyAction::Exit) => {
                PostQuitMessage(0);
            }
            Some(HotkeyAction::Toggle(id)) => {
                self.cfg.toggle_module(&id);
                if let Err(e) = self.cfg.save(&self.cfg_path) {
                    eprintln!("ojbs-hud: could not save config: {e}");
                }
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
            } else if msg == WM_LBUTTONUP {
                app.input.mouse_up(MouseButton::Left);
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

pub fn run(
    cfg: Config,
    config_path: PathBuf,
    title_override: Option<String>,
    state_path: Option<PathBuf>,
) -> Result<(), String> {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }

    let font_path = resolve_font_path(&cfg).ok_or_else(|| "no usable system font found".to_string())?;
    let font_bytes = std::fs::read(&font_path).map_err(|e| format!("read font {}: {e}", font_path.display()))?;
    let canvas = Canvas::new(16, 16, &font_bytes)?;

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

    let ex_style = WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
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
        title_override,
        input: InputState::new(),
        canvas,
        hwnd,
        target: HWND::default(),
        dib: None,
        shown: false,
        state_path,
        state: None,
        state_read_at: None,
        playtime: std::time::Duration::ZERO,
        playtime_at: None,
    });

    let app_ptr: *mut App = &mut *app;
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
    drop(unsafe { Box::from_raw(app_ptr) });

    result
}
