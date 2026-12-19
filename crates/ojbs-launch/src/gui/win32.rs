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
    GetLastError, GlobalFree, BOOL, COLORREF, HANDLE, HINSTANCE, HWND, LPARAM, LRESULT, POINT,
    RECT, WPARAM,
};
use windows::Win32::Graphics::Dwm::{
    DwmSetWindowAttribute, DWMWA_BORDER_COLOR, DWMWA_CAPTION_COLOR, DWMWA_USE_IMMERSIVE_DARK_MODE,
    DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND, DWM_WINDOW_CORNER_PREFERENCE,
};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, CreateBitmap, DeleteObject, EndPaint, GetMonitorInfoW, InvalidateRect,
    MonitorFromWindow, ScreenToClient, UpdateWindow, HGDIOBJ, MONITORINFO,
    MONITOR_DEFAULTTONEAREST, PAINTSTRUCT,
};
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
    AppendMenuW, CreateIconIndirect, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyIcon,
    DestroyMenu, DestroyWindow, DispatchMessageW, GetClientRect, GetCursorPos, GetMessageW,
    GetSystemMetrics, IsIconic, IsWindowVisible, IsZoomed, KillTimer, LoadCursorW, LoadIconW,
    MessageBoxW, PostMessageW, PostQuitMessage, RegisterClassW, RegisterWindowMessageW, SetCursor,
    SetForegroundWindow, SetTimer, SetWindowPos, ShowWindow, TrackPopupMenu, TranslateMessage,
    CS_HREDRAW, CS_VREDRAW, HICON, HTBOTTOM, HTBOTTOMLEFT, HTBOTTOMRIGHT, HTCAPTION, HTCLIENT,
    HTLEFT, HTRIGHT, HTTOP, HTTOPLEFT, HTTOPRIGHT, HWND_TOP, ICONINFO, IDC_ARROW, IDC_HAND,
    IDC_IBEAM, IDI_APPLICATION, IDYES, MB_ICONERROR, MB_ICONWARNING, MB_OK, MB_YESNO, MF_SEPARATOR,
    MF_STRING, MINMAXINFO, MSG, NCCALCSIZE_PARAMS, SM_CXSCREEN, SM_CYSCREEN, SWP_NOACTIVATE,
    SWP_NOZORDER, SW_HIDE, SW_MAXIMIZE, SW_MINIMIZE, SW_RESTORE, SW_SHOW, SW_SHOWNORMAL,
    TPM_NONOTIFY, TPM_RETURNCMD, TPM_RIGHTBUTTON, WM_APP, WM_CHAR, WM_CLOSE, WM_DESTROY, WM_DPICHANGED,
    WM_ENDSESSION, WM_ERASEBKGND, WM_GETMINMAXINFO, WM_KEYDOWN, WM_LBUTTONDBLCLK, WM_LBUTTONDOWN,
    WM_LBUTTONUP, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_NCCALCSIZE, WM_NCHITTEST, WM_NULL, WM_PAINT,
    WM_RBUTTONUP, WM_SETCURSOR, WM_SIZE, WM_TIMER, WNDCLASSW, WS_MAXIMIZEBOX, WS_MINIMIZEBOX,
    WS_POPUP, WS_SYSMENU, WS_THICKFRAME,
};

/// `WM_MOUSELEAVE` (not exposed by `windows 0.58`'s WindowsAndMessaging constants).
const WM_MOUSELEAVE: u32 = 0x02A3;
/// `WM_NCMOUSEMOVE`: the cursor is over the caption/resize area, so a client hover is stale.
const WM_NCMOUSEMOVE: u32 = 0x00A0;

use super::accounts;
use super::app::{Action, AfterLaunchCommand, App, CursorStyle, External, WindowControl};
use super::config::{ConfigPaths, GuiConfig, WINDOW_MAX_H, WINDOW_MAX_W, WINDOW_MIN_H, WINDOW_MIN_W};
use super::integration;
use super::lunar_assets;
use super::render::{Renderer, RgbaImage};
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
const TRAY_TIP: &str = "ojbs launcher";
/// Tray icon edge in pixels (the shell's small-icon size on a 100% display).
const TRAY_ICON_SIZE: i32 = 32;

/// Tray context-menu items. Ids are the only contract between the menu and the handler,
/// so the mapping lives here and is unit-tested.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayCommand {
    Toggle,
    Launch,
    Quit,
}

impl TrayCommand {
    pub const TOGGLE_ID: u32 = 1;
    pub const LAUNCH_ID: u32 = 2;
    pub const QUIT_ID: u32 = 3;

    pub fn id(self) -> u32 {
        match self {
            TrayCommand::Toggle => Self::TOGGLE_ID,
            TrayCommand::Launch => Self::LAUNCH_ID,
            TrayCommand::Quit => Self::QUIT_ID,
        }
    }

    pub fn from_id(id: u32) -> Option<Self> {
        match id {
            Self::TOGGLE_ID => Some(TrayCommand::Toggle),
            Self::LAUNCH_ID => Some(TrayCommand::Launch),
            Self::QUIT_ID => Some(TrayCommand::Quit),
            _ => None,
        }
    }

    /// Menu label; the toggle follows the window's current visibility.
    pub fn label(self, window_visible: bool) -> &'static str {
        match self {
            TrayCommand::Toggle => {
                if window_visible {
                    "Hide"
                } else {
                    "Show"
                }
            }
            TrayCommand::Launch => "Launch",
            TrayCommand::Quit => "Quit",
        }
    }
}

/// What a mouse event delivered through the tray callback should do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayMouse {
    /// Bring the window back (left click / double click).
    Restore,
    /// Open the context menu (right click).
    Menu,
    /// Anything else the shell sends.
    Ignore,
}

/// Map the tray callback's low-word mouse message. Notification version 0 is used
/// (no `NIM_SETVERSION`), so the low word is a plain `WM_*` mouse message.
pub fn tray_mouse_command(event: u32) -> TrayMouse {
    match event {
        WM_LBUTTONUP | WM_LBUTTONDBLCLK => TrayMouse::Restore,
        WM_RBUTTONUP => TrayMouse::Menu,
        _ => TrayMouse::Ignore,
    }
}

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
    /// Last `IsZoomed` seen on `WM_SIZE`; shutdown persists the restored size, not the
    /// maximized client rect, even after the window handle is gone.
    zoomed: bool,
    tracking_leave: bool,
    pulse_timer: bool,
    clock_timer: bool,
    /// Tray icon handle (owned when generated from the Lunar mark) and whether the shell
    /// currently shows it.
    tray_icon: HICON,
    tray_added: bool,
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

// ---------------------------------------------------------------------------
// Frameless hit testing
// ---------------------------------------------------------------------------

/// Non-client zone for one client-space point.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NcZone {
    Client,
    Caption,
    Left,
    Right,
    Top,
    Bottom,
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

/// Pure hit-test math for the frameless window.
///
/// Resize borders win over everything (corners over edges); inside the border
/// the top `caption_h` band is the drag region unless the point is over an
/// interactive topbar control (`caption_blocked`). A maximized window has no
/// resize border, but the caption band still drags.
pub fn hit_test_zone(
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    border: i32,
    caption_h: i32,
    caption_blocked: bool,
    maximized: bool,
) -> NcZone {
    if w <= 0 || h <= 0 || x < 0 || y < 0 || x >= w || y >= h {
        return NcZone::Client;
    }
    if !maximized && border > 0 {
        let left = x < border;
        let right = x >= w - border;
        let top = y < border;
        let bottom = y >= h - border;
        match (left, right, top, bottom) {
            (true, _, true, _) => return NcZone::TopLeft,
            (_, true, true, _) => return NcZone::TopRight,
            (true, _, _, true) => return NcZone::BottomLeft,
            (_, true, _, true) => return NcZone::BottomRight,
            (_, _, true, _) => return NcZone::Top,
            (_, _, _, true) => return NcZone::Bottom,
            (true, _, _, _) => return NcZone::Left,
            (_, true, _, _) => return NcZone::Right,
            _ => {}
        }
    }
    if y < caption_h && !caption_blocked {
        NcZone::Caption
    } else {
        NcZone::Client
    }
}

/// `HT*` code the window procedure returns for a zone.
fn ht_code(zone: NcZone) -> u32 {
    match zone {
        NcZone::Client => HTCLIENT,
        NcZone::Caption => HTCAPTION,
        NcZone::Left => HTLEFT,
        NcZone::Right => HTRIGHT,
        NcZone::Top => HTTOP,
        NcZone::Bottom => HTBOTTOM,
        NcZone::TopLeft => HTTOPLEFT,
        NcZone::TopRight => HTTOPRIGHT,
        NcZone::BottomLeft => HTBOTTOMLEFT,
        NcZone::BottomRight => HTBOTTOMRIGHT,
    }
}

/// Work area of the monitor a window is on (maximize target, NCCALCSIZE pin).
unsafe fn monitor_info(hwnd: HWND) -> Option<MONITORINFO> {
    let monitor = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    GetMonitorInfoW(monitor, &mut info).as_bool().then_some(info)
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
            External::AfterLaunch(action) => match action.window_command() {
                // Hide keeps the process (and the tray icon) alive; the window is gone from
                // both the desktop and the taskbar until the tray restores it.
                AfterLaunchCommand::Hide => unsafe {
                    let _ = ShowWindow(hwnd, SW_HIDE);
                },
                AfterLaunchCommand::Minimize => unsafe {
                    let _ = ShowWindow(hwnd, SW_MINIMIZE);
                },
                AfterLaunchCommand::Keep => {}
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
            External::Window(command) => match command {
                WindowControl::Minimize => {
                    let _ = unsafe { ShowWindow(hwnd, SW_MINIMIZE) };
                }
                WindowControl::Maximize => {
                    if unsafe { IsZoomed(hwnd) }.as_bool() {
                        let _ = unsafe { ShowWindow(hwnd, SW_RESTORE) };
                    } else {
                        let _ = unsafe { ShowWindow(hwnd, SW_MAXIMIZE) };
                    }
                }
                WindowControl::Close => {
                    // Same path as the native close button: hide-to-tray still applies.
                    let _ = unsafe { PostMessageW(hwnd, WM_CLOSE, WPARAM(0), LPARAM(0)) };
                }
            },
        }
    }
    true
}

// ---------------------------------------------------------------------------
// Tray icon
// ---------------------------------------------------------------------------

/// Byte layout for a 32-bpp icon bitmap: BGRA, premultiplied alpha, bottom-up rows (a DDB
/// stores rows bottom-up, unlike the top-down [`RgbaImage`]).
///
/// Nearest-neighbour scaling to `size` x `size`; pure so the pixel math is testable without
/// a window. Transparent pixels come out zeroed, which is what the shell expects.
fn icon_bitmap_bgra(source: &RgbaImage, size: i32) -> Vec<u8> {
    let size = size.clamp(1, 256);
    let mut out = vec![0u8; (size as usize) * (size as usize) * 4];
    for y in 0..size {
        let src_y = (y as i64 * source.height.max(1) as i64 / size as i64) as i32;
        for x in 0..size {
            let src_x = (x as i64 * source.width.max(1) as i64 / size as i64) as i32;
            let Some([r, g, b, a]) = source.pixel(src_x, src_y) else {
                continue;
            };
            let alpha = a as u32;
            let premultiply = |channel: u8| ((channel as u32 * alpha + 127) / 255) as u8;
            let dst_y = size - 1 - y;
            let offset = ((dst_y as usize * size as usize) + x as usize) * 4;
            out[offset] = premultiply(b);
            out[offset + 1] = premultiply(g);
            out[offset + 2] = premultiply(r);
            out[offset + 3] = a;
        }
    }
    out
}

/// Build a 32-bpp alpha `HICON` from a decoded RGBA image.
///
/// The AND mask is all zeros (the alpha channel does the shaping); the color bitmap carries
/// premultiplied BGRA. Both bitmaps are copied by `CreateIconIndirect` and deleted here.
unsafe fn icon_from_rgba(source: &RgbaImage, size: i32) -> Option<HICON> {
    let size = size.clamp(1, 256);
    let pixels = icon_bitmap_bgra(source, size);
    let mask_stride = ((size as usize + 15) / 16) * 2;
    let mask_bits = vec![0u8; mask_stride * size as usize];

    let color = CreateBitmap(
        size,
        size,
        1,
        32,
        Some(pixels.as_ptr() as *const c_void),
    );
    let mask = CreateBitmap(
        size,
        size,
        1,
        1,
        Some(mask_bits.as_ptr() as *const c_void),
    );
    if color.0.is_null() || mask.0.is_null() {
        if !color.0.is_null() {
            let _ = DeleteObject(HGDIOBJ(color.0));
        }
        if !mask.0.is_null() {
            let _ = DeleteObject(HGDIOBJ(mask.0));
        }
        return None;
    }

    let info = ICONINFO {
        fIcon: BOOL(1),
        xHotspot: 0,
        yHotspot: 0,
        hbmMask: mask,
        hbmColor: color,
    };
    let icon = CreateIconIndirect(&info).ok();
    let _ = DeleteObject(HGDIOBJ(color.0));
    let _ = DeleteObject(HGDIOBJ(mask.0));
    icon
}

/// Tray/window icon: the Lunar mark when the asset loader decoded it, else the stock
/// application icon. Returns `(icon, owned)`; only an owned icon may be destroyed.
fn load_tray_icon() -> (HICON, bool) {
    if let Some(mark) = lunar_assets::ui().logo_mark.as_ref() {
        if let Some(icon) = unsafe { icon_from_rgba(mark, TRAY_ICON_SIZE) } {
            return (icon, true);
        }
    }
    (
        unsafe { LoadIconW(None, IDI_APPLICATION).unwrap_or_default() },
        false,
    )
}

/// `NOTIFYICONDATAW` for this window's single tray icon. No `NIF_INFO`: the icon is
/// balloon-free, it only carries the callback, the icon and the tooltip.
unsafe fn tray_icon_data(hwnd: HWND, icon: HICON) -> NOTIFYICONDATAW {
    let mut nid = NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: TRAY_UID,
        uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
        uCallbackMessage: WM_APP_TRAY,
        hIcon: icon,
        ..Default::default()
    };
    for (dst, src) in nid.szTip.iter_mut().zip(TRAY_TIP.encode_utf16()) {
        *dst = src;
    }
    nid
}

/// Add (or re-add, after an Explorer restart) the tray icon; records whether the shell
/// accepted it so teardown never deletes an icon that was never added.
unsafe fn add_tray_icon(hwnd: HWND, st: &mut GuiState) {
    let nid = tray_icon_data(hwnd, st.tray_icon);
    st.tray_added = Shell_NotifyIconW(NIM_ADD, &nid).as_bool();
}

unsafe fn remove_tray_icon(hwnd: HWND, st: &mut GuiState) {
    if !st.tray_added {
        return;
    }
    let nid = NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: TRAY_UID,
        ..Default::default()
    };
    let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
    st.tray_added = false;
}

/// Show / focus the window from the tray. `SW_SHOW` also brings back a window hidden with
/// `SW_HIDE`; a minimized one needs `SW_RESTORE` first.
unsafe fn restore_window(hwnd: HWND) {
    if IsIconic(hwnd).as_bool() {
        let _ = ShowWindow(hwnd, SW_RESTORE);
    } else {
        let _ = ShowWindow(hwnd, SW_SHOW);
    }
    let _ = SetForegroundWindow(hwnd);
}

/// Exit path shared by `WM_CLOSE` (tray disabled) and the tray Quit item: confirm while a
/// launch is active, then destroy the window. `WM_DESTROY` does the rest of teardown.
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
        let _ = DestroyWindow(hwnd);
    }
}

/// Run a tray menu item. Split out from the menu so the command mapping stays testable.
unsafe fn run_tray_command(hwnd: HWND, command: TrayCommand) {
    match command {
        TrayCommand::Toggle => {
            if IsWindowVisible(hwnd).as_bool() {
                let _ = ShowWindow(hwnd, SW_HIDE);
            } else {
                restore_window(hwnd);
            }
        }
        TrayCommand::Launch => {
            // Bring the window back first: the launch progress, logs and any failure card
            // are the feedback, and a hidden launcher would swallow them.
            restore_window(hwnd);
            if let Some(st) = state() {
                st.app.perform(Action::Play);
                drain_external(hwnd, st);
                sync_timers(hwnd, st);
                let _ = InvalidateRect(hwnd, None, false);
            }
        }
        TrayCommand::Quit => request_exit(hwnd),
    }
}

/// Right-click tray menu: Show/Hide, Launch, Quit. `TPM_RETURNCMD` hands the choice back
/// here so no `WM_COMMAND` arm is needed.
unsafe fn show_tray_menu(hwnd: HWND) {
    let Ok(menu) = CreatePopupMenu() else {
        return;
    };
    let visible = IsWindowVisible(hwnd).as_bool();
    let toggle = wide_z(TrayCommand::Toggle.label(visible));
    let launch = wide_z(TrayCommand::Launch.label(visible));
    let quit = wide_z(TrayCommand::Quit.label(visible));
    let _ = AppendMenuW(
        menu,
        MF_STRING,
        TrayCommand::Toggle.id() as usize,
        PCWSTR(toggle.as_ptr()),
    );
    let _ = AppendMenuW(
        menu,
        MF_STRING,
        TrayCommand::Launch.id() as usize,
        PCWSTR(launch.as_ptr()),
    );
    let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
    let _ = AppendMenuW(
        menu,
        MF_STRING,
        TrayCommand::Quit.id() as usize,
        PCWSTR(quit.as_ptr()),
    );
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
    if let Some(command) = TrayCommand::from_id(cmd) {
        run_tray_command(hwnd, command);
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
    // Win11 rounds frameless windows only when asked; the attribute is ignored on Win10.
    let corner = DWMWCP_ROUND;
    let _ = DwmSetWindowAttribute(
        hwnd,
        DWMWA_WINDOW_CORNER_PREFERENCE,
        &corner as *const DWM_WINDOW_CORNER_PREFERENCE as *const c_void,
        size_of::<DWM_WINDOW_CORNER_PREFERENCE>() as u32,
    );
}

/// Outer window rect for a client of `client_w` x `client_h` pixels at `dpi`.
/// The shell is a frameless `WS_POPUP`, so the window rect is the client rect;
/// `WM_NCCALCSIZE` claims the whole window for the client.
unsafe fn outer_rect(client_w: i32, client_h: i32, dpi: u32) -> RECT {
    let mut rc = RECT {
        left: 0,
        top: 0,
        right: client_w,
        bottom: client_h,
    };
    let _ = AdjustWindowRectExForDpi(
        &mut rc,
        WS_POPUP,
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

/// Save the window size (unless maximized) and flush the whole config document. Called on
/// every real exit path, so settings touched but not committed elsewhere still land on disk.
unsafe fn persist_state(st: &mut GuiState) {
    if !st.zoomed {
        let m = Metrics::new(st.dpi.max(96));
        let w_dip = m
            .dip(st.width)
            .clamp(WINDOW_MIN_W as i32, WINDOW_MAX_W as i32) as u32;
        let h_dip = m
            .dip(st.height)
            .clamp(WINDOW_MIN_H as i32, WINDOW_MAX_H as i32) as u32;
        st.app.config.window.width = w_dip;
        st.app.config.window.height = h_dip;
    }
    st.app.config.sanitize();
    let _ = st.app.config.save(&st.app.paths.own);
}

/// Ordered teardown shared by `WM_DESTROY` and `WM_ENDSESSION`: tray icon out first, config
/// on disk, then stop the pipe listener and join the launch worker before the process quits.
unsafe fn shutdown(hwnd: HWND) {
    let Some(st) = state() else { return };
    remove_tray_icon(hwnd, st);
    persist_state(st);
    // Stop accepting links first: a forwarder during teardown must fall back to its own
    // window instead of vanishing into a dying process.
    if let Some(instance) = st.instance.as_mut() {
        instance.stop_listening();
    }
    st.app.cancel_for_shutdown();
    st.app.wait_worker(Duration::from_millis(2500));
}

// ---------------------------------------------------------------------------
// Window procedure
// ---------------------------------------------------------------------------

const ERROR_CLASS_ALREADY_EXISTS: u32 = 1410;

unsafe extern "system" fn wnd_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_NCCALCSIZE => {
            if wparam.0 == 0 {
                return DefWindowProcW(hwnd, msg, wparam, lparam);
            }
            // Frameless: the whole window is client area. A maximized window is
            // pinned to the monitor work area so it never covers the taskbar.
            if IsZoomed(hwnd).as_bool() {
                if let Some(mi) = monitor_info(hwnd) {
                    let params = &mut *(lparam.0 as *mut NCCALCSIZE_PARAMS);
                    params.rgrc[0] = mi.rcWork;
                }
            }
            LRESULT(0)
        }
        WM_NCHITTEST => {
            let mut pt = POINT {
                x: (lparam.0 & 0xFFFF) as u16 as i16 as i32,
                y: ((lparam.0 >> 16) & 0xFFFF) as u16 as i16 as i32,
            };
            let _ = ScreenToClient(hwnd, &mut pt);
            let mut rc = RECT::default();
            let _ = GetClientRect(hwnd, &mut rc);
            let dpi = GetDpiForWindow(hwnd).max(96);
            // Topbar buttons are client area; the rest of the bar drags the window.
            let blocked = state().map_or(false, |st| st.app.has_action_at(pt.x, pt.y));
            let zone = hit_test_zone(
                pt.x,
                pt.y,
                rc.right,
                rc.bottom,
                dpi_scale(theme::RESIZE_BORDER, dpi),
                dpi_scale(theme::TOPBAR_H, dpi),
                blocked,
                IsZoomed(hwnd).as_bool(),
            );
            LRESULT(ht_code(zone) as isize)
        }
        WM_NCMOUSEMOVE => {
            // Moving into the caption leaves a hovered chip behind (no WM_MOUSEMOVE
            // arrives there); clear it so tooltips do not stick.
            if let Some(st) = state() {
                if st.app.on_mouse_leave() {
                    let _ = InvalidateRect(hwnd, None, false);
                }
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_SIZE => {
            if let Some(st) = state() {
                let w = (lparam.0 & 0xFFFF) as i32;
                let h = ((lparam.0 >> 16) & 0xFFFF) as i32;
                st.width = w.max(0);
                st.height = h.max(0);
                st.zoomed = IsZoomed(hwnd).as_bool();
                st.app.maximized = st.zoomed;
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
            if let Some(mi) = monitor_info(hwnd) {
                // Maximize to the work area (taskbar stays visible).
                info.ptMaxPosition.x = (mi.rcWork.left - mi.rcMonitor.left).abs();
                info.ptMaxPosition.y = (mi.rcWork.top - mi.rcMonitor.top).abs();
                info.ptMaxSize.x = mi.rcWork.right - mi.rcWork.left;
                info.ptMaxSize.y = mi.rcWork.bottom - mi.rcWork.top;
            }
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
                shutdown(hwnd);
                PostQuitMessage(0);
            }
            LRESULT(0)
        }
        WM_DESTROY => {
            // Window is going away (close, selftest, or WM_CLOSE path): never leave a tray
            // icon, an unsaved config, a worker, a game child, or an accepting pipe behind.
            shutdown(hwnd);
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
                    // WM_DESTROY persists the size/config before the process exits.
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
                // Same code path as our own argv: prefill quickplay/profile, banner. A
                // hidden or tray-resident window comes back so the result is visible.
                if st.app.apply_forwarded_links(&links) {
                    restore_window(hwnd);
                    let _ = InvalidateRect(hwnd, None, false);
                }
            }
            LRESULT(0)
        }
        WM_APP_TRAY => {
            match tray_mouse_command((lparam.0 & 0xFFFF) as u32) {
                TrayMouse::Restore => restore_window(hwnd),
                TrayMouse::Menu => show_tray_menu(hwnd),
                TrayMouse::Ignore => {}
            }
            LRESULT(0)
        }
        _ => {
            // Explorer restarted (TaskbarCreated): the shell forgot every tray icon.
            let taskbar = TASKBAR_CREATED.load(Ordering::Relaxed);
            if taskbar != 0 && msg == taskbar {
                if let Some(st) = state() {
                    add_tray_icon(hwnd, st);
                }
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
    // The Lunar mark when the asset loader has it, else the stock icon. Owned icons are
    // destroyed after the message loop; shared system icons must never be.
    let (tray_icon, tray_icon_owned) = load_tray_icon();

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
            hIcon: tray_icon,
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
            // Frameless shell: no native caption or border is drawn; the
            // topbar in app.rs paints the chrome. WS_THICKFRAME is kept only
            // so DefWindowProc runs the resize loop for our HT* hit zones.
            WS_POPUP | WS_THICKFRAME | WS_MINIMIZEBOX | WS_MAXIMIZEBOX | WS_SYSMENU,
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
        zoomed: false,
        tracking_leave: false,
        pulse_timer: false,
        clock_timer: false,
        tray_icon,
        tray_added: false,
        instance,
    });
    let state_ptr: *mut GuiState = &mut *state;
    STATE.store(state_ptr, Ordering::Relaxed);

    unsafe {
        apply_dark_title_bar(hwnd);
        add_tray_icon(hwnd, &mut state);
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
        if tray_icon_owned {
            let _ = DestroyIcon(tray_icon);
        }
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

#[cfg(test)]
mod tests {
    //! The Win32 half of the tray (icon creation, `Shell_NotifyIconW`, the popup menu,
    //! `ShowWindow`) needs a real window and shell and is only exercised by hand. These
    //! tests cover the pure pieces it drives: command ids, mouse mapping, icon pixels and
    //! the `NOTIFYICONDATAW` shape.
    use super::*;
    use windows::Win32::Foundation::HWND;

    #[test]
    fn tray_command_ids_round_trip_and_are_unique() {
        for command in [TrayCommand::Toggle, TrayCommand::Launch, TrayCommand::Quit] {
            assert_eq!(TrayCommand::from_id(command.id()), Some(command));
        }
        let ids = [
            TrayCommand::Toggle.id(),
            TrayCommand::Launch.id(),
            TrayCommand::Quit.id(),
        ];
        let unique: std::collections::BTreeSet<u32> = ids.iter().copied().collect();
        assert_eq!(unique.len(), ids.len(), "menu ids must not collide");
        assert_eq!(TrayCommand::from_id(0), None);
        assert_eq!(TrayCommand::from_id(99), None);
    }

    #[test]
    fn tray_labels_follow_window_visibility() {
        assert_eq!(TrayCommand::Toggle.label(true), "Hide");
        assert_eq!(TrayCommand::Toggle.label(false), "Show");
        assert_eq!(TrayCommand::Launch.label(true), "Launch");
        assert_eq!(TrayCommand::Launch.label(false), "Launch");
        assert_eq!(TrayCommand::Quit.label(true), "Quit");
    }

    #[test]
    fn tray_mouse_events_map_to_restore_and_menu() {
        assert_eq!(tray_mouse_command(WM_LBUTTONUP), TrayMouse::Restore);
        assert_eq!(tray_mouse_command(WM_LBUTTONDBLCLK), TrayMouse::Restore);
        assert_eq!(tray_mouse_command(WM_RBUTTONUP), TrayMouse::Menu);
        assert_eq!(tray_mouse_command(WM_MOUSEMOVE), TrayMouse::Ignore);
        assert_eq!(tray_mouse_command(0), TrayMouse::Ignore);
    }

    #[test]
    fn tray_data_is_balloon_free_and_tipped() {
        let nid = unsafe { tray_icon_data(HWND::default(), HICON::default()) };
        assert_eq!(nid.uFlags, NIF_MESSAGE | NIF_ICON | NIF_TIP);
        assert_eq!(nid.uCallbackMessage, WM_APP_TRAY);
        assert_eq!(nid.uID, TRAY_UID);
        let tip: String = nid
            .szTip
            .iter()
            .take_while(|c| **c != 0)
            .map(|c| char::from_u32(*c as u32).unwrap())
            .collect();
        assert_eq!(tip, TRAY_TIP);
        assert_eq!(nid.szInfo[0], 0, "no balloon text");
    }

    #[test]
    fn icon_bitmap_is_premultiplied_bgra_bottom_up() {
        // 2x2: top row red, green; bottom row half-alpha blue, white.
        let source = RgbaImage::new(
            2,
            2,
            vec![
                255, 0, 0, 255, 0, 255, 0, 255, // top row
                0, 0, 255, 128, 255, 255, 255, 255, // bottom row
            ],
        )
        .unwrap();
        let out = icon_bitmap_bgra(&source, 2);
        assert_eq!(out.len(), 2 * 2 * 4);
        // Bottom-up: the source's bottom row comes first, as BGRA and premultiplied.
        assert_eq!(&out[0..4], &[128, 0, 0, 128], "blue at half alpha");
        assert_eq!(&out[4..8], &[255, 255, 255, 255], "white");
        assert_eq!(&out[8..12], &[0, 0, 255, 255], "red");
        assert_eq!(&out[12..16], &[0, 255, 0, 255], "green");

        // Nearest-neighbour downscale picks the top-left source pixel.
        let small = icon_bitmap_bgra(&source, 1);
        assert_eq!(small, vec![0, 0, 255, 255]);

        // A zero/negative size clamps instead of panicking on the buffer math.
        assert_eq!(icon_bitmap_bgra(&source, 0).len(), 4);
    }

    #[test]
    fn nc_hit_test_math_maps_borders_caption_and_client() {
        let (w, h, border, caption) = (1000, 700, 6, 40);
        let zone = |x, y, blocked, maximized| {
            hit_test_zone(x, y, w, h, border, caption, blocked, maximized)
        };
        // Corners win over edges.
        assert_eq!(zone(0, 0, false, false), NcZone::TopLeft);
        assert_eq!(zone(w - 1, 0, false, false), NcZone::TopRight);
        assert_eq!(zone(0, h - 1, false, false), NcZone::BottomLeft);
        assert_eq!(zone(w - 1, h - 1, false, false), NcZone::BottomRight);
        // Then edges.
        assert_eq!(zone(w / 2, 0, false, false), NcZone::Top);
        assert_eq!(zone(w / 2, h - 1, false, false), NcZone::Bottom);
        assert_eq!(zone(0, h / 2, false, false), NcZone::Left);
        assert_eq!(zone(w - 1, h / 2, false, false), NcZone::Right);
        // Caption band drags; a topbar control blocks it back to client.
        assert_eq!(zone(w / 2, 20, false, false), NcZone::Caption);
        assert_eq!(zone(w / 2, 20, true, false), NcZone::Client);
        assert_eq!(zone(w / 2, caption, false, false), NcZone::Client);
        assert_eq!(zone(w / 2, 300, false, false), NcZone::Client);
        // Maximized: no resize border, caption still drags.
        assert_eq!(zone(0, 0, false, true), NcZone::Caption);
        assert_eq!(zone(w / 2, h - 1, false, true), NcZone::Client);
        assert_eq!(zone(w / 2, 20, true, true), NcZone::Client);
        // Out-of-bounds and degenerate rects fail closed to client.
        assert_eq!(zone(-1, 10, false, false), NcZone::Client);
        assert_eq!(zone(w, 10, false, false), NcZone::Client);
        assert_eq!(hit_test_zone(0, 0, 0, 0, border, caption, false, false), NcZone::Client);
    }

    #[test]
    fn nc_zone_codes_match_the_win32_hit_test_constants() {
        assert_eq!(ht_code(NcZone::Client), HTCLIENT);
        assert_eq!(ht_code(NcZone::Caption), HTCAPTION);
        assert_eq!(ht_code(NcZone::Left), HTLEFT);
        assert_eq!(ht_code(NcZone::Right), HTRIGHT);
        assert_eq!(ht_code(NcZone::Top), HTTOP);
        assert_eq!(ht_code(NcZone::Bottom), HTBOTTOM);
        assert_eq!(ht_code(NcZone::TopLeft), HTTOPLEFT);
        assert_eq!(ht_code(NcZone::TopRight), HTTOPRIGHT);
        assert_eq!(ht_code(NcZone::BottomLeft), HTBOTTOMLEFT);
        assert_eq!(ht_code(NcZone::BottomRight), HTBOTTOMRIGHT);
    }
}
