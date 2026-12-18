//! Pure Win32 launcher GUI (`ojbs-launch-gui.exe`).
//!
//! Day 4 slice: dark chrome, navigation rail (Home / Profiles / Servers / Logs / Settings),
//! Home hero + status strip with live launch progress/elapsed clock and installed-version
//! dropdown, right-side Accounts drawer (Lunar accounts, active switch, explicit token refresh,
//! offline mode), Profiles tab (read-only Lunar profile summaries, sets our `profileName`),
//! Servers tab (`%APPDATA%\ojbs\servers.json`, quickplay join via `--server/--port`), Logs tab
//! with live launcher/game lines and filters, failure card with clipboard report, Settings card
//! bound to `%APPDATA%\ojbs\launcher.json`.
//!
//! Module map:
//! - [`theme`]    palette + DIP metrics / DPI scale
//! - [`render`]   double-buffered DIB canvas, GDI primitives, cached fonts
//! - [`win32`]    window class, message loop, DPI, dark title bar, clipboard, keyboard, timers
//! - [`config`]   `GuiConfig` persistence and read-only Lunar defaults
//! - [`worker`]   launch worker: account resolution, `build_plan`, JVM spawn, log streaming/tee
//! - [`accounts`] Accounts drawer view models, Lunar switch, background token refresh worker
//! - [`profiles`] read-only Lunar profile manager parsing and per-profile summaries
//! - [`servers`]  `servers.json` model, validation and quickplay args
//! - [`versions`] installed Minecraft version scanning under `.minecraft\versions`
//! - [`app`]      `App` state, launch state machine, hit regions, painting for every screen
//! - [`single_instance`] named mutex + pipe forwarder: a second `ojbs://` launch reuses the
//!   running window instead of opening a second launcher

pub mod accounts;
pub mod app;
pub mod config;
pub mod integration;
pub mod launch_options;
pub mod lunar_assets;
pub mod profiles;
pub mod render;
pub mod servers;
pub mod single_instance;
pub mod theme;
pub mod versions;
pub mod win32;
pub mod worker;

/// Launch the GUI on the current thread and block until the window closes.
pub fn run() -> Result<(), String> {
    win32::run()
}
