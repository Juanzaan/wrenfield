//! Locator and one-time loader for the local Lunar-derived UI assets under
//! `crates/ojbs-launch/assets/lunar-ui/` (see `assets/README.md`).
//!
//! These are private local placeholders: fonts are registered process-wide with
//! `AddFontResourceExW(FR_PRIVATE)` and the hero art is a 24-bpp BMP that GDI
//! can load directly. Nothing here writes to or reads live Lunar install files.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use windows::core::PCWSTR;
use windows::Win32::Graphics::Gdi::{AddFontResourceExW, FR_PRIVATE};

/// Root of the copied assets, relative to the executable or the crate.
pub const REL_ROOT: &str = "assets/lunar-ui";
/// Environment override (points at the `lunar-ui` directory itself).
pub const ROOT_ENV: &str = "OJBS_LUNAR_UI_DIR";
/// Family name of the bundled DM Sans faces.
pub const UI_FONT_FACE: &str = "DM Sans";

const FONT_FILES: [&str; 4] = [
    "DMSans-Regular.ttf",
    "DMSans-Medium.ttf",
    "DMSans-SemiBold.ttf",
    "DMSans-Bold.ttf",
];

fn wide_z(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// First existing candidate: the env override, the executable's folder, then
/// the crate source tree (dev builds and tests).
pub fn root() -> Option<PathBuf> {
    if let Ok(raw) = std::env::var(ROOT_ENV) {
        let path = PathBuf::from(raw);
        if path.is_dir() {
            return Some(path);
        }
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let path = dir.join(REL_ROOT);
            if path.is_dir() {
                return Some(path);
            }
        }
    }
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(REL_ROOT);
    path.is_dir().then_some(path)
}

/// True once at least one DM Sans face is available to this process.
///
/// Registration runs once per process; a missing asset folder simply leaves
/// the GUI on the Segoe UI fallback.
pub fn ui_font_loaded() -> bool {
    static LOADED: OnceLock<bool> = OnceLock::new();
    *LOADED.get_or_init(|| {
        let Some(root) = root() else {
            return false;
        };
        let mut any = false;
        for file in FONT_FILES {
            let path = root.join("ui").join("assets").join(file);
            if !path.is_file() {
                continue;
            }
            let wide = wide_z(&path.to_string_lossy());
            let added = unsafe {
                AddFontResourceExW(PCWSTR(wide.as_ptr()), FR_PRIVATE, None)
            };
            any |= added > 0;
        }
        any
    })
}

/// The decorative Home hero art, if it was copied next to the launcher.
pub fn hero_image() -> Option<PathBuf> {
    let path = root()?
        .join("resources")
        .join("app.asar")
        .join("dist")
        .join("assets")
        .join("home-container.bmp");
    path.is_file().then_some(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lunar_derived_assets_are_committed_next_to_the_crate() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join(REL_ROOT);
        assert!(root.is_dir());
        for file in FONT_FILES {
            assert!(
                root.join("ui").join("assets").join(file).is_file(),
                "missing {file}"
            );
        }
        assert!(root
            .join("resources")
            .join("app.asar")
            .join("dist")
            .join("assets")
            .join("home-container.bmp")
            .is_file());
    }

    #[test]
    fn root_resolves_to_an_existing_folder() {
        // The env override could point anywhere, so only require a directory.
        assert!(root().map_or(false, |p| p.is_dir()));
    }
}
