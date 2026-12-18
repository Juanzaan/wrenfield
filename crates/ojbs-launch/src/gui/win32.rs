//! Win32 window host for the launcher GUI: DPI awareness, window class, dark title bar,
//! message loop and input forwarding to [`App`].
//!
//! Single UI thread. The `GuiState` box lives in a static `AtomicPtr` (same pattern as
//! `ojbs-hud/src/platform.rs`) and is reclaimed after the message loop exits.

use std::ffi::c_void;
use std::mem::size_of;
use std::os::windows::ffi::OsStrExt;
use std::path::Path;
use std::sync::atomic::{AtomicPtr, AtomicU32, Ordering};
use std::time::Duration;

use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{
    GetLastError, GlobalFree, COLORREF, HANDLE, HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT,
    WPARAM,
};
use windows::Win32::Graphics::Dwm::{
    DwmSetWindowAttribute, DWMWA_BORDER_COLOR, DWMWA_CAPTION_COLOR, DWMWA_USE_IMMERSIVE_DARK_MODE,
};
use windows::Win32::Graphics::Gdi::{BeginPaint, EndPaint, InvalidateRect, UpdateWindow, PAINTSTRUCT};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};
use windows::Win32::System::Ole::CF_UNICODETEXT;
use windows::Win32::UI::HiDpi::{
    AdjustWindowRectExForDpi, GetDpiForSystem, GetDpiForWindow, SetProcessDpiAwarenessContext,
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    ReleaseCapture, SetCapture, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT,
};
use windows::Win32::UI::Shell::{
    Shell_NotifyIconW, ShellExecuteW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE,
    NOTIFYICONDATAW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyMenu, DestroyWindow,
    DispatchMessageW, GetClientRect, GetCursorPos, GetMessageW, GetSystemMetrics, IsIconic,
    IsWindowVisible, IsZoomed, KillTimer, LoadCursorW, LoadIconW, MessageBoxW, PostMessageW,
    PostQuitMessage, RegisterClassW, RegisterWindowMessageW, SetCursor, SetForegroundWindow,
    SetTimer, SetWindowPos, ShowWindow, TrackPopupMenu, TranslateMessage, CS_HREDRAW, CS_VREDRAW,
    HTCLIENT, HWND_TOP, IDC_ARROW, IDC_HAND, IDC_IBEAM, IDI_APPLICATION, IDYES, MB_ICONERROR,
    MB_ICONWARNING, MB_OK, MB_YESNO, MF_SEPARATOR, MF_STRING, MINMAXINFO, MSG, SM_CXSCREEN,
    SM_CYSCREEN, SWP_NOACTIVATE, SWP_NOZORDER, SW_HIDE, SW_MINIMIZE, SW_RESTORE, SW_SHOW,
    SW_SHOWNORMAL, TPM_NONOTIFY, TPM_RETURNCMD, TPM_RIGHTBUTTON, WM_APP, WM_CHAR, WM_CLOSE,
    WM_DESTROY, WM_DPICHANGED, WM_ENDSESSION, WM_ERASEBKGND, WM_GETMINMAXINFO, WM_KEYDOWN,
    WM_LBUTTONDBLCLK, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_NULL, WM_PAINT,
    WM_RBUTTONUP, WM_SETCURSOR, WM_SIZE, WM_TIMER, WNDCLASSW, WS_OVERLAPPEDWINDOW,
};

/// `WM_MOUSELEAVE` (not exposed by `windows 0.58`'s WindowsAndMessaging constants).
const WM_MOUSELEAVE: u32 = 0x02A3;

use super::accounts;
use super::app::{AfterLaunch, App, CursorStyle, External};
use super::config::{ConfigPaths, GuiConfig, WINDOW_MAX_H, WINDOW_MAX_W, WINDOW_MIN_H, WINDOW_MIN_W};
use super::integration;
use super::render::Renderer;
use super::single_instance;
use super::theme::{self, Metrics};
use super::worker;

/// `WM_APP + 1`: posted by worker threads after pushing events onto the UI channel.
pub const WM_APP_WAKE: u32 = WM_APP + 1;

/// `WM_APP + 2`: `Shell_NotifyIconW` callback; the mouse event sits in the low word of
/// `lparam` (notification version 0, no `NIM_SETVERSION`).
const WM_APP_TRAY: u32 = WM_APP + 2;

/// `WM_APP + 3`: a forwarded `ojbs://` link was queued by the single-instance pipe
/// listener; the UI drains it with [`single_instance::take_pending_links`].
pub const WM_APP_FORWARD: u32 = WM_APP + 3;
const TRAY_UID: u32 = 1;
const TRAY_MENU_TOGGLE: u32 = 1;
const TRAY_MENU_EXIT: u32 = 2;
const TRAY_TIP: &str = "ojbs launcher";

/// Timers (report §4.10): id 1 = 33 ms pulse while Preparing/Launching; id 2 = 1 s clock.
const TIMER_PULSE: usize = 1;
const TIMER_CLOCK: usize = 2;

/// Optional non-interactive smoke test: `OJBS_LAUNCHER_GUI_SELFTEST_MS=1500` closes the
/// window after that many milliseconds (capped at 60 s). Unset = normal interactive run.
const SELFTEST_ENV: &str = "OJBS_LAUNCHER_GUI_SELFTEST_MS";
const TIMER_SELFTEST: usize = 0x51F7;

static STATE: AtomicPtr<GuiState> = AtomicPtr::new(std::ptr::null_mut());

/// `RegisterWindowMessageW("TaskbarCreated")`: Explorer restarted, re-add the tray icon.
static TASKBAR_CREATED: AtomicU32 = AtomicU32::new(0);

struct GuiState {
    app: App,
    renderer: Option<Renderer>,
    width: i32,
    height: i32,
    dpi: u32,
    tracking_leave: bool,
    pulse_timer: bool,
    clock_timer: bool,
    /// Mutex + pipe listener when this process is the primary launcher instance.
    instance: Option<single_instance::InstanceGuard>,
}

unsafe fn state() -> Option<&'static mut GuiState> {
    let ptr = STATE.load(Ordering::Relaxed);
    if ptr.is_null() {
        None
    } else {
        Some(&mut *ptr)
    }
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

fn wide_z(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn mouse_xy(lparam: LPARAM) -> (i32, i32) {
    let x = (lparam.0 & 0xFFFF) as u16 as i16 as i32;
    let y = ((lparam.0 >> 16) & 0xFFFF) as u16 as i16 as i32;
    (x, y)
}

fn dpi_scale(value: i32, dpi: u32) -> i32 {
    ((value as f32 * dpi.max(96) as f32) / 96.0).round() as i32
}

/// Show a modal error box; used by the bin when startup fails before a window exists.
pub fn show_error(message: &str) {
    let text = wide_z(message);
    let caption = wide_z(theme::WINDOW_TITLE);
    unsafe {
        MessageBoxW(
            HWND::default(),
            PCWSTR(text.as_ptr()),
            PCWSTR(caption.as_ptr()),
            MB_OK | MB_ICONERROR,
        );
    }
}

/// Open a file or folder in the shell's default handler.
pub fn open_path(hwnd: HWND, path: &Path) -> Result<(), String> {
    let wide: Vec<u16> = path
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    unsafe {
        let result = ShellExecuteW(
            hwnd,
            w!("open"),
            PCWSTR(wide.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        );
        let code = result.0 as isize;
        if code > 32 {
            Ok(())
        } else {
            Err(format!(
                "ShellExecuteW failed for {} (code {code})",
                path.display()
            ))
        }
    }
}

/// Copy `text` to the clipboard as UTF-16 (`CF_UNICODETEXT`).
pub fn set_clipboard(hwnd: HWND, text: &str) -> Result<(), String> {
    unsafe {
        OpenClipboard(hwnd).map_err(|e| format!("OpenClipboard: {e}"))?;
        let result = (|| -> Result<(), String> {
            EmptyClipboard().map_err(|e| format!("EmptyClipboard: {e}"))?;
            let wide: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
            let bytes = wide.len() * size_of::<u16>();
            let hmem = GlobalAlloc(GMEM_MOVEABLE, bytes).map_err(|e| format!("GlobalAlloc: {e}"))?;
            let ptr = GlobalLock(hmem);
            if ptr.is_null() {
                let _ = GlobalFree(hmem);
                return Err("GlobalLock returned null".to_string());
            }
            std::ptr::copy_nonoverlapping(wide.as_ptr() as *const u8, ptr as *mut u8, bytes);
            let _ = GlobalUnlock(hmem);
            match SetClipboardData(CF_UNICODETEXT.0 as u32, HANDLE(hmem.0)) {
                // The clipboard owns the HGLOBAL after a successful set.
                Ok(_) => Ok(()),
                Err(e) => {
                    let _ = GlobalFree(hmem);
                    Err(format!("SetClipboardData: {e}"))
                }
            }
        })();
        let _ = CloseClipboard();
        result
    }
}

/// Start/kill the pulse and clock timers so they only run while the launch state needs them.
unsafe fn sync_timers(hwnd: HWND, st: &mut GuiState) {
    let want_pulse = st.app.needs_pulse_timer();
    if want_pulse != st.pulse_timer {
        if want_pulse {
            SetTimer(hwnd, TIMER_PULSE, 33, None);
        } else {
            let _ = KillTimer(hwnd, TIMER_PULSE);
        }
        st.pulse_timer = want_pulse;
    }
    let want_clock = st.app.needs_clock_timer();
    if want_clock != st.clock_timer {
        if want_clock {
            SetTimer(hwnd, TIMER_CLOCK, 1000, None);
        } else {
            let _ = KillTimer(hwnd, TIMER_CLOCK);
        }
        st.clock_timer = want_clock;
    }
}

fn drain_external(hwnd: HWND, st: &mut GuiState) -> bool {
    let ops = st.app.take_external();
    if ops.is_empty() {
        return false;
    }
    for op in ops {
        match op {
            External::OpenPath(path) => {
                if let Err(e) = open_path(hwnd, &path) {
                    st.app.set_error(e);
                }
            }
            External::StartLaunch(job) => {
                let handle = worker::start_launch(hwnd, *job);
                st.app.attach_worker(handle);
                // Drain anything the worker already produced (e.g. immediate thread failure).
                st.app.drain_worker();
                unsafe { sync_timers(hwnd, st) };
            }
            External::StartRefresh {
                accounts_path,
                local_id,
            } => {
                let handle = accounts::start_refresh(hwnd, accounts_path, local_id);
                st.app.attach_refresh(handle);
                // Drain anything the refresh worker already produced (instant failures).
                st.app.drain_refresh();
            }
            External::StartSignIn {
                accounts_path,
                lunar_dir,
            } => {
                let handle = accounts::start_sign_in(hwnd, accounts_path, lunar_dir);
                st.app.attach_sign_in(handle);
                // Drain anything the sign-in worker already produced (instant failures).
                st.app.drain_sign_in();
            }
            External::AfterLaunch(action) => match action {
                // The tray icon exists from startup, so Hide can really hide.
                AfterLaunch::Hide => unsafe {
                    let _ = ShowWindow(hwnd, SW_HIDE);
                },
                AfterLaunch::Minimize => unsafe {
                    let _ = ShowWindow(hwnd, SW_MINIMIZE);
                },
                AfterLaunch::Keep => {}
            },
            External::CopyText(text) => {
                if let Err(e) = set_clipboard(hwnd, &text) {
                    st.app.set_error(format!("Clipboard: {e}"));
                }
            }
            External::RegisterProtocol(exe) => {
                let result = integration::register_url_protocol(&exe);
                st.app.note_registration(result);
            }
        }
    }
    true
}

// ---------------------------------------------------------------------------
// Tray icon
// ---------------------------------------------------------------------------

/// `NOTIFYICONDATAW` for this window's single tray icon (shared `IDI_APPLICATION` icon).
unsafe fn tray_icon_data(hwnd: HWND) -> NOTIFYICONDATAW {
    let mut nid = NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: TRAY_UID,
        uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
        uCallbackMessage: WM_APP_TRAY,
        hIcon: LoadIconW(None, IDI_APPLICATION).unwrap_or_default(),
        ..Default::default()
    };
    for (dst, src) in nid.szTip.iter_mut().zip(TRAY_TIP.encode_utf16()) {
        *dst = src;
    }
    nid
}

unsafe fn add_tray_icon(hwnd: HWND) {
    let nid = tray_icon_data(hwnd);
    let _ = Shell_NotifyIconW(NIM_ADD, &nid);
}

unsafe fn remove_tray_icon(hwnd: HWND) {
    let nid = NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: TRAY_UID,
        ..Default::default()
    };
    let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
}

/// Show / focus the window from the tray (restores a minimized window first).
unsafe fn restore_window(hwnd: HWND) {
    if IsIconic(hwnd).as_bool() {
        let _ = ShowWindow(hwnd, SW_RESTORE);
    } else {
        let _ = ShowWindow(hwnd, SW_SHOW);
    }
    let _ = SetForegroundWindow(hwnd);
}

/// Exit path shared by `WM_CLOSE` (tray disabled) and the tray Exit item: confirm while a
/// launch is active, then destroy the window. `WM_DESTROY` stops workers and posts quit.
unsafe fn request_exit(hwnd: HWND) {
    let mut proceed = true;
    if let Some(st) = state() {
        if st.app.launch_is_busy() {
            let text = wide_z("A launch is in progress. Stop it and close the launcher?");
            let caption = wide_z(theme::WINDOW_TITLE);
            let answer = MessageBoxW(
                hwnd,
                PCWSTR(text.as_ptr()),
                PCWSTR(caption.as_ptr()),
                MB_YESNO | MB_ICONWARNING,
            );
            if answer != IDYES {
                proceed = false;
            } else {
                st.app.cancel_for_shutdown();
                st.app.wait_worker(Duration::from_millis(2500));
            }
        }
    }
    if proceed {
        persist_window_size(hwnd);
        let _ = DestroyWindow(hwnd);
    }
}

/// Right-click tray menu: Show/Hide and Exit. `TPM_RETURNCMD` hands the choice back here so
/// no `WM_COMMAND` arm is needed.
unsafe fn show_tray_menu(hwnd: HWND) {
    let Ok(menu) = CreatePopupMenu() else {
        return;
    };
    let toggle = wide_z(if IsWindowVisible(hwnd).as_bool() {
        "Hide"
    } else {
        "Show"
    });
    let exit = wide_z("Exit");
    let _ = AppendMenuW(menu, MF_STRING, TRAY_MENU_TOGGLE as usize, PCWSTR(toggle.as_ptr()));
    let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
    let _ = AppendMenuW(menu, MF_STRING, TRAY_MENU_EXIT as usize, PCWSTR(exit.as_ptr()));
    let mut pt = POINT::default();
    let _ = GetCursorPos(&mut pt);
    // Documented tray-menu dance: foreground first, then a posted WM_NULL after, or the
    // menu does not dismiss when the user clicks elsewhere.
    let _ = SetForegroundWindow(hwnd);
    let cmd = TrackPopupMenu(
        menu,
        TPM_RIGHTBUTTON | TPM_RETURNCMD | TPM_NONOTIFY,
        pt.x,
        pt.y,
        0,
        hwnd,
        None,
    )
    .0 as u32;
    let _ = PostMessageW(hwnd, WM_NULL, WPARAM(0), LPARAM(0));
    let _ = DestroyMenu(menu);
    match cmd {
        TRAY_MENU_TOGGLE => {
            if IsWindowVisible(hwnd).as_bool() {
                let _ = ShowWindow(hwnd, SW_HIDE);
            } else {
                restore_window(hwnd);
            }
        }
        TRAY_MENU_EXIT => request_exit(hwnd),
        _ => {}
    }
}

unsafe fn apply_dark_title_bar(hwnd: HWND) {
    // Win10 2004+ / Win11: immersive dark mode. 35/34 are Win11-only; failures are ignored.
    let dark: i32 = 1;
    let _ = DwmSetWindowAttribute(
        hwnd,
        DWMWA_USE_IMMERSIVE_DARK_MODE,
        &dark as *const i32 as *const c_void,
        size_of::<i32>() as u32,
    );
    let caption: COLORREF = theme::PANEL;
    let _ = DwmSetWindowAttribute(
        hwnd,
        DWMWA_CAPTION_COLOR,
        &caption as *const COLORREF as *const c_void,
        size_of::<COLORREF>() as u32,
    );
    let border: COLORREF = theme::BORDER;
    let _ = DwmSetWindowAttribute(
        hwnd,
        DWMWA_BORDER_COLOR,
        &border as *const COLORREF as *const c_void,
        size_of::<COLORREF>() as u32,
    );
}

/// Outer window rect for a client of `client_w` x `client_h` pixels at `dpi`.
unsafe fn outer_rect(client_w: i32, client_h: i32, dpi: u32) -> RECT {
    let mut rc = RECT {
        left: 0,
        top: 0,
        right: client_w,
        bottom: client_h,
    };
    let _ = AdjustWindowRectExForDpi(
        &mut rc,
        WS_OVERLAPPEDWINDOW,
        false,
        windows::Win32::UI::WindowsAndMessaging::WINDOW_EX_STYLE(0),
        dpi,
    );
    rc
}

// ---------------------------------------------------------------------------
// Painting and persistence
// ---------------------------------------------------------------------------

unsafe fn paint(hwnd: HWND) {
    let mut ps = PAINTSTRUCT::default();
    let hdc = BeginPaint(hwnd, &mut ps);
    if let Some(st) = state() {
        let dpi = GetDpiForWindow(hwnd).max(96);
        let stale = match &st.renderer {
            Some(r) => {
                r.width() != st.width || r.height() != st.height || r.metrics().dpi() != dpi
            }
            None => true,
        };
        if stale && st.width > 0 && st.height > 0 {
            st.renderer = Renderer::new(st.width, st.height, dpi).ok();
            st.dpi = dpi;
        }
        if let Some(r) = st.renderer.as_mut() {
            st.app.paint(r, st.width, st.height);
            r.present(hdc);
        }
        if drain_external(hwnd, st) {
            sync_timers(hwnd, st);
            let _ = InvalidateRect(hwnd, None, false);
        }
    }
    let _ = EndPaint(hwnd, &ps);
}

unsafe fn persist_window_size(hwnd: HWND) {
    let Some(st) = state() else { return };
    if IsZoomed(hwnd).as_bool() {
        return; // keep the restored size, not the maximized client rect
    }
    let dpi = GetDpiForWindow(hwnd).max(96);
    let m = Metrics::new(dpi);
    let w_dip = m
        .dip(st.width)
        .clamp(WINDOW_MIN_W as i32, WINDOW_MAX_W as i32) as u32;
    let h_dip = m
        .dip(st.height)
        .clamp(WINDOW_MIN_H as i32, WINDOW_MAX_H as i32) as u32;
    if st.app.config.window.width != w_dip || st.app.config.window.height != h_dip {
        st.app.config.window.width = w_dip;
        st.app.config.window.height = h_dip;
        st.app.config.sanitize();
        let _ = st.app.config.save(&st.app.paths.own);
    }
}

// ---------------------------------------------------------------------------
// Window procedure
// ---------------------------------------------------------------------------

const ERROR_CLASS_ALREADY_EXISTS: u32 = 1410;

unsafe extern "system" fn wnd_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_SIZE => {
            if let Some(st) = state() {
                let w = (lparam.0 & 0xFFFF) as i32;
                let h = ((lparam.0 >> 16) & 0xFFFF) as i32;
                st.width = w.max(0);
                st.height = h.max(0);
                st.renderer = None;
                let _ = InvalidateRect(hwnd, None, false);
            }
            LRESULT(0)
        }
        WM_PAINT => {
            paint(hwnd);
            LRESULT(0)
        }
        WM_ERASEBKGND => LRESULT(1),
        WM_GETMINMAXINFO => {
            let info = &mut *(lparam.0 as *mut MINMAXINFO);
            let dpi = GetDpiForWindow(hwnd).max(96);
            let rc = outer_rect(dpi_scale(theme::MIN_W, dpi), dpi_scale(theme::MIN_H, dpi), dpi);
            info.ptMinTrackSize.x = rc.right - rc.left;
            info.ptMinTrackSize.y = rc.bottom - rc.top;
            LRESULT(0)
        }
        WM_DPICHANGED => {
            let suggested = &*(lparam.0 as *const RECT);
            let _ = SetWindowPos(
                hwnd,
                HWND_TOP,
                suggested.left,
                suggested.top,
                suggested.right - suggested.left,
                suggested.bottom - suggested.top,
                SWP_NOZORDER | SWP_NOACTIVATE,
            );
            if let Some(st) = state() {
                st.dpi = (wparam.0 & 0xFFFF) as u32;
                st.renderer = None;
                let _ = InvalidateRect(hwnd, None, false);
            }
            LRESULT(0)
        }
        WM_CLOSE => {
            // Close hides to the tray; Exit lives in the tray menu (or here when the
            // hide_to_tray toggle is off).
            if state().map_or(false, |st| st.app.config.hide_to_tray) {
                let _ = ShowWindow(hwnd, SW_HIDE);
            } else {
                request_exit(hwnd);
            }
            LRESULT(0)
        }
        WM_ENDSESSION => {
            // Session is ending (logoff/shutdown): the process is going away, so clean up
            // now instead of waiting for a WM_CLOSE that will never come.
            if wparam.0 != 0 {
                remove_tray_icon(hwnd);
                if let Some(st) = state() {
                    // Stop accepting links first: a forwarder during teardown must fall
                    // back to its own window instead of vanishing into a dying process.
                    if let Some(instance) = st.instance.as_mut() {
                        instance.stop_listening();
                    }
                    st.app.cancel_for_shutdown();
                    st.app.wait_worker(Duration::from_millis(2500));
                }
                PostQuitMessage(0);
            }
            LRESULT(0)
        }
        WM_DESTROY => {
            remove_tray_icon(hwnd);
            if let Some(st) = state() {
                // Window is going away (close, selftest, or WM_CLOSE path): never leave a
                // worker, game child, or accepting pipe behind.
                if let Some(instance) = st.instance.as_mut() {
                    instance.stop_listening();
                }
                st.app.cancel_for_shutdown();
                st.app.wait_worker(Duration::from_millis(2500));
            }
            PostQuitMessage(0);
            LRESULT(0)
        }
        WM_MOUSEMOVE => {
            if let Some(st) = state() {
                if !st.tracking_leave {
                    let mut tme = TRACKMOUSEEVENT {
                        cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                        dwFlags: TME_LEAVE,
                        hwndTrack: hwnd,
                        dwHoverTime: 0,
                    };
                    if TrackMouseEvent(&mut tme).is_ok() {
                        st.tracking_leave = true;
                    }
                }
                let (x, y) = mouse_xy(lparam);
                if st.app.on_mouse_move(x, y) {
                    let _ = InvalidateRect(hwnd, None, false);
                }
            }
            LRESULT(0)
        }
        WM_MOUSEWHEEL => {
            if let Some(st) = state() {
                let delta = ((wparam.0 >> 16) & 0xFFFF) as u16 as i16 as i32;
                if st.app.on_mouse_wheel(delta) {
                    let _ = InvalidateRect(hwnd, None, false);
                }
            }
            LRESULT(0)
        }
        WM_MOUSELEAVE => {
            if let Some(st) = state() {
                st.tracking_leave = false;
                if st.app.on_mouse_leave() {
                    let _ = InvalidateRect(hwnd, None, false);
                }
            }
            LRESULT(0)
        }
        WM_LBUTTONDOWN => {
            if let Some(st) = state() {
                let _ = SetCapture(hwnd);
                let (x, y) = mouse_xy(lparam);
                if st.app.on_mouse_down(x, y) {
                    let _ = InvalidateRect(hwnd, None, false);
                }
            }
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            if let Some(st) = state() {
                let _ = ReleaseCapture();
                let (x, y) = mouse_xy(lparam);
                st.app.on_mouse_up(x, y);
                drain_external(hwnd, st);
                sync_timers(hwnd, st);
                let _ = InvalidateRect(hwnd, None, false);
            }
            LRESULT(0)
        }
        WM_SETCURSOR => {
            if (lparam.0 & 0xFFFF) as u32 == HTCLIENT {
                let style = state().map_or(CursorStyle::Arrow, |st| st.app.cursor_style());
                let cursor = match style {
                    CursorStyle::Hand => LoadCursorW(None, IDC_HAND),
                    CursorStyle::IBeam => LoadCursorW(None, IDC_IBEAM),
                    CursorStyle::Arrow => LoadCursorW(None, IDC_ARROW),
                };
                if let Ok(c) = cursor {
                    SetCursor(c);
                }
                return LRESULT(1);
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_CHAR => {
            if let Some(st) = state() {
                if st.app.on_char(wparam.0 as u32) {
                    let _ = InvalidateRect(hwnd, None, false);
                }
            }
            LRESULT(0)
        }
        WM_KEYDOWN => {
            if let Some(st) = state() {
                if st.app.on_key_down(wparam.0 as u32) {
                    drain_external(hwnd, st);
                    let _ = InvalidateRect(hwnd, None, false);
                }
            }
            LRESULT(0)
        }
        WM_TIMER => {
            match wparam.0 {
                TIMER_SELFTEST => {
                    let _ = KillTimer(hwnd, TIMER_SELFTEST);
                    persist_window_size(hwnd);
                    let _ = DestroyWindow(hwnd);
                }
                TIMER_PULSE => {
                    if let Some(st) = state() {
                        if st.app.needs_pulse_timer() {
                            st.app.on_pulse_tick();
                            let _ = InvalidateRect(hwnd, None, false);
                        }
                        sync_timers(hwnd, st);
                    }
                }
                TIMER_CLOCK => {
                    if let Some(st) = state() {
                        if st.app.needs_clock_timer() {
                            let _ = InvalidateRect(hwnd, None, false);
                        }
                        sync_timers(hwnd, st);
                    }
                }
                _ => {}
            }
            LRESULT(0)
        }
        WM_APP_WAKE => {
            if let Some(st) = state() {
                // Clear the coalescing flags before draining so a send during the drain posts
                // another wake and nothing is left unread.
                if let Some(w) = &st.app.worker {
                    w.pending_wake.store(false, Ordering::Release);
                }
                if let Some(h) = &st.app.refresh {
                    h.pending_wake.store(false, Ordering::Release);
                }
                if let Some(h) = &st.app.sign_in {
                    h.pending_wake.store(false, Ordering::Release);
                }
                st.app.drain_worker();
                st.app.drain_refresh();
                st.app.drain_sign_in();
                drain_external(hwnd, st);
                sync_timers(hwnd, st);
                let _ = InvalidateRect(hwnd, None, false);
            }
            LRESULT(0)
        }
        WM_APP_FORWARD => {
            if let Some(st) = state() {
                let links = single_instance::take_pending_links();
                if !links.is_empty() {
                    // Same code path as our own argv: prefill quickplay/profile, banner.
                    for link in links {
                        st.app.apply_deeplink_arg(&link);
                    }
                    restore_window(hwnd);
                    let _ = InvalidateRect(hwnd, None, false);
                }
            }
            LRESULT(0)
        }
        WM_APP_TRAY => {
            match (lparam.0 & 0xFFFF) as u32 {
                WM_LBUTTONUP | WM_LBUTTONDBLCLK => restore_window(hwnd),
                WM_RBUTTONUP => show_tray_menu(hwnd),
                _ => {}
            }
            LRESULT(0)
        }
        _ => {
            // Explorer restarted (TaskbarCreated): the shell forgot every tray icon.
            let taskbar = TASKBAR_CREATED.load(Ordering::Relaxed);
            if taskbar != 0 && msg == taskbar {
                add_tray_icon(hwnd);
                return LRESULT(0);
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
    }
}

// ---------------------------------------------------------------------------
// Entry
// ---------------------------------------------------------------------------

/// Create the launcher window and run the message loop until it closes.
pub fn run() -> Result<(), String> {
    unsafe {
        // Per-monitor v2 DPI awareness; ignore failure and run DPI-unaware on old builds.
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }

    // One launcher per user: a second `ojbs://` process forwards its argv to this one and
    // exits 0. Never blocks startup: a stale/failed mutex or pipe degrades to a new window.
    let argv: Vec<String> = std::env::args().collect();
    let own_link = integration::find_deeplink_arg(argv.iter().cloned());
    let (instance_mode, mut instance) =
        single_instance::start(&argv, own_link.is_some());
    if instance_mode == single_instance::InstanceMode::Forwarded {
        return Ok(());
    }

    let paths = ConfigPaths::discover();
    let config = GuiConfig::load(&paths.own, &paths.lunar_settings);
    let mut app = App::new(config, paths);
    // `ojbs-launch-gui.exe ojbs://...` (the registered protocol handler): pre-fill the
    // screens and show the resolved intent. Invalid links land in the banner, never panic.
    if let Some(link) = own_link {
        app.apply_deeplink_arg(&link);
    }
    let window_w = app.config.window.width;
    let window_h = app.config.window.height;

    let module = unsafe { GetModuleHandleW(None) }.map_err(|e| format!("GetModuleHandleW: {e}"))?;
    let hinstance = HINSTANCE(module.0);
    let class_name = w!("OjbsLauncherGui");

    unsafe {
        let wc = WNDCLASSW {
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(wnd_proc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinstance,
            hIcon: LoadIconW(None, IDI_APPLICATION).unwrap_or_default(),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            hbrBackground: Default::default(),
            lpszMenuName: PCWSTR::null(),
            lpszClassName: class_name,
        };
        if RegisterClassW(&wc) == 0 {
            let err = GetLastError();
            if err.0 != ERROR_CLASS_ALREADY_EXISTS {
                return Err(format!("RegisterClassW failed: {err:?}"));
            }
        }
        // Explorer broadcasts this when it restarts; cached so the wnd_proc can match it.
        TASKBAR_CREATED.store(RegisterWindowMessageW(w!("TaskbarCreated")), Ordering::Relaxed);
    }

    let dpi = unsafe { GetDpiForSystem().max(96) };
    let client_w = dpi_scale(window_w as i32, dpi).max(1);
    let client_h = dpi_scale(window_h as i32, dpi).max(1);
    let outer = unsafe { outer_rect(client_w, client_h, dpi) };
    let outer_w = (outer.right - outer.left).max(1);
    let outer_h = (outer.bottom - outer.top).max(1);
    let (screen_w, screen_h) = unsafe {
        (
            GetSystemMetrics(SM_CXSCREEN).max(outer_w),
            GetSystemMetrics(SM_CYSCREEN).max(outer_h),
        )
    };
    let x = (screen_w - outer_w) / 2;
    let y = (screen_h - outer_h) / 2;
    let title = wide_z(theme::WINDOW_TITLE);

    let hwnd = unsafe {
        CreateWindowExW(
            Default::default(),
            class_name,
            PCWSTR(title.as_ptr()),
            WS_OVERLAPPEDWINDOW,
            x,
            y,
            outer_w,
            outer_h,
            HWND::default(),
            None,
            hinstance,
            None,
        )
    }
    .map_err(|e| format!("CreateWindowExW failed: {e}"))?;

    let (width, height) = unsafe {
        let mut rc = RECT::default();
        let _ = GetClientRect(hwnd, &mut rc);
        ((rc.right - rc.left).max(1), (rc.bottom - rc.top).max(1))
    };

    // Primary instance only: accept forwarded links. A listener failure just disables
    // forwarding; the launcher itself keeps working.
    if let Some(guard) = instance.as_mut() {
        let _ = guard.listen(hwnd);
    }

    let mut state = Box::new(GuiState {
        app,
        renderer: None,
        width,
        height,
        dpi: unsafe { GetDpiForWindow(hwnd).max(96) },
        tracking_leave: false,
        pulse_timer: false,
        clock_timer: false,
        instance,
    });
    let state_ptr: *mut GuiState = &mut *state;
    STATE.store(state_ptr, Ordering::Relaxed);

    unsafe {
        apply_dark_title_bar(hwnd);
        add_tray_icon(hwnd);
        let _ = ShowWindow(hwnd, SW_SHOW);
        let _ = UpdateWindow(hwnd);
        let _ = SetForegroundWindow(hwnd);

        if let Ok(raw) = std::env::var(SELFTEST_ENV) {
            if let Ok(ms) = raw.trim().parse::<u32>() {
                if ms > 0 {
                    SetTimer(hwnd, TIMER_SELFTEST, ms.min(60_000), None);
                }
            }
        }

        let mut msg = MSG::default();
        loop {
            let r = GetMessageW(&mut msg, None, 0, 0);
            if r.0 <= 0 {
                break;
            }
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        STATE.store(std::ptr::null_mut(), Ordering::Relaxed);
        drop(state);
    }

    Ok(())
}

/// Post `WM_APP_WAKE` to `hwnd`. The worker uses the same post (coalesced per worker through
/// `pending_wake`); kept public for manual wakes from UI code.
#[allow(dead_code)]
pub fn wake(hwnd: HWND) {
    unsafe {
        let _ = PostMessageW(hwnd, WM_APP_WAKE, WPARAM(0), LPARAM(0));
    }
}
