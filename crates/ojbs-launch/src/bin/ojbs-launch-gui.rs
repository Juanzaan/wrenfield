//! `ojbs-launch-gui` — pure Win32 launcher GUI for ojbs (Day 1–2 shell).
//!
//! Windows subsystem binary: no console window. Startup errors are shown in a message box.
//! Set `OJBS_LAUNCHER_GUI_SELFTEST_MS=<ms>` to auto-close after a short delay for smoke tests.

#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(windows)]
fn main() {
    if let Err(message) = ojbs_launch::gui::run() {
        ojbs_launch::gui::win32::show_error(&message);
    }
}

#[cfg(not(windows))]
fn main() {
    eprintln!("ojbs-launch-gui is a Windows-only binary");
    std::process::exit(1);
}
