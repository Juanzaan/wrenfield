//! Pure Win32 launcher GUI (`ojbs-launch-gui.exe`).
//!
//! Day 3 slice: dark chrome, navigation rail (Home / Profiles / Servers / Logs / Settings),
//! Home hero + status strip with live launch progress and elapsed clock, Logs tab with live
//! launcher/game lines and filters, failure card with clipboard report, Settings card bound to
//! `%APPDATA%\ojbs\launcher.json`, and placeholders for the tabs that arrive with the Day 4
//! slice (account drawer, profiles, servers, version picker).
//!
//! Module map:
//! - [`theme`]   palette + DIP metrics / DPI scale
//! - [`render`]  double-buffered DIB canvas, GDI primitives, cached fonts
//! - [`win32`]   window class, message loop, DPI, dark title bar, clipboard, timers, worker wake
//! - [`config`]  `GuiConfig` persistence and read-only Lunar defaults
//! - [`worker`]  launch worker: account resolution, `build_plan`, JVM spawn, log streaming/tee
//! - [`app`]     `App` state, launch state machine, hit regions, painting for every screen

pub mod app;
pub mod config;
pub mod render;
pub mod theme;
pub mod win32;
pub mod worker;

/// Launch the GUI on the current thread and block until the window closes.
pub fn run() -> Result<(), String> {
    win32::run()
}
