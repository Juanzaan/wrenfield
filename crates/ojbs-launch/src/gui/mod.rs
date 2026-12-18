//! Pure Win32 launcher GUI (`ojbs-launch-gui.exe`).
//!
//! Day 4 slice: dark chrome, navigation rail (Home / Profiles / Servers / Logs / Settings),
//! Home hero + status strip with live launch progress/elapsed clock and installed-version
//! dropdown, right-side Accounts drawer (Lunar accounts, active switch, explicit token refresh,
//! offline mode), Profiles tab (Lunar profile summaries plus writable create / duplicate /
//! rename / delete / icon / setting edits through `ProfileStore`, and our own `profileName`),
//! Servers tab (`%APPDATA%\ojbs\servers.json`, quickplay join via `--server/--port`, background
//! 1.8.9 status pings cached per entry), Logs tab with live launcher/game lines and filters,
//! failure card with clipboard report, Settings card bound to `%APPDATA%\ojbs\launcher.json`.
//!
//! Module map:
//! - [`theme`]    palette + DIP metrics / DPI scale
//! - [`render`]   double-buffered DIB canvas, GDI primitives, cached fonts
//! - [`win32`]    window class, message loop, DPI, dark title bar, clipboard, keyboard, timers
//! - [`config`]   `GuiConfig` persistence and read-only Lunar defaults
//! - [`worker`]   launch worker: account resolution, `build_plan`, JVM spawn, log streaming/tee
//! - [`accounts`] Accounts drawer view models, Lunar switch, background token refresh worker
//! - [`profiles`] Lunar profile parsing/summaries and the atomic `ProfileStore` write layer
//! - [`servers`]  `servers.json` model, validation, quickplay args and the 1.8.9 status ping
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
