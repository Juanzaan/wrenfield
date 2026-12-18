//! Pure Win32 launcher GUI (`ojbs-launch-gui.exe`).
//!
//! Day 1–2 shell: dark chrome, navigation rail (Home / Profiles / Servers / Logs / Settings),
//! Home hero + status strip, Settings card bound to `%APPDATA%\ojbs\launcher.json`, and
//! placeholders for the tabs that arrive with the Day 3–4 slices (launch worker, log stream,
//! account drawer, profiles, servers).
//!
//! Module map:
//! - [`theme`]   palette + DIP metrics / DPI scale
//! - [`render`]  double-buffered DIB canvas, GDI primitives, cached fonts
//! - [`win32`]   window class, message loop, DPI, dark title bar, folder opening
//! - [`config`]  `GuiConfig` persistence and read-only Lunar defaults
//! - [`app`]     `App` state, hit regions, painting for every screen

pub mod app;
pub mod config;
pub mod render;
pub mod theme;
pub mod win32;

/// Launch the GUI on the current thread and block until the window closes.
pub fn run() -> Result<(), String> {
    win32::run()
}
