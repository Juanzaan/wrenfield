//! Lunar chrome fonts for the external overlay.
//!
//! **Font choice.** In-game Lunar draws HUD text with Minecraft's bitmap font. The
//! external overlay cannot ship that font, so it matches Lunar's launcher/HUD chrome
//! instead (research/56 §1, research/90 §0): **Raleway** (ExtraBold) for labels and
//! element names, **Roboto** (Regular) for values, numbers and chips. The two TTFs are
//! the extracted Lunar assets under `crates/ojbs-launch/assets/lunar-ui/fonts` and are
//! embedded here, so the overlay does not depend on the working directory.
//!
//! Both faces go through the crate's existing fontdue path in [`Canvas`](crate::canvas::Canvas).
//! If an embedded face fails to parse (or is not installed in a stripped build) the
//! canvas falls back to the configured system font, so text never disappears.

/// Lunar label face (Raleway ExtraBold), embedded from the extracted UI assets.
pub const LABEL_TTF: &[u8] =
    include_bytes!("../../ojbs-launch/assets/lunar-ui/fonts/raleway-extrabold.ttf");
/// Lunar value face (Roboto Regular), embedded from the extracted UI assets.
pub const VALUE_TTF: &[u8] =
    include_bytes!("../../ojbs-launch/assets/lunar-ui/fonts/roboto-regular.ttf");

/// Human-readable face names, for reports and tests.
pub const LABEL_FACE_NAME: &str = "Raleway ExtraBold";
pub const VALUE_FACE_NAME: &str = "Roboto Regular";

/// Lunar HUD label size in unscaled pixels.
pub const LABEL_PX: f32 = 13.0;
/// Lunar HUD value size in unscaled pixels.
pub const VALUE_PX: f32 = 13.0;
/// Smaller size used for anchor chips and secondary chrome text.
pub const CHIP_PX: f32 = 10.0;

/// Loads both embedded Lunar faces. Each face is independent: a parse failure yields
/// `None` for that face only, and the canvas substitutes its primary font.
pub fn load_lunar_faces() -> (Option<fontdue::Font>, Option<fontdue::Font>) {
    let parse = |bytes: &[u8]| fontdue::Font::from_bytes(bytes, fontdue::FontSettings::default()).ok();
    (parse(LABEL_TTF), parse(VALUE_TTF))
}

/// Resolves the font bytes for a face from an asset directory, falling back to the
/// embedded copies when the directory is absent. Used by `--check` style tooling and
/// tests that want to exercise the fallback path explicitly.
pub fn resolve_face_bytes(assets_fonts_dir: Option<&std::path::Path>, label: bool) -> Vec<u8> {
    let file = if label { "raleway-extrabold.ttf" } else { "roboto-regular.ttf" };
    if let Some(dir) = assets_fonts_dir {
        if let Ok(bytes) = std::fs::read(dir.join(file)) {
            return bytes;
        }
    }
    if label { LABEL_TTF.to_vec() } else { VALUE_TTF.to_vec() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_lunar_faces_parse_through_fontdue() {
        let (label, value) = load_lunar_faces();
        assert!(label.is_some(), "{LABEL_FACE_NAME} parses");
        assert!(value.is_some(), "{VALUE_FACE_NAME} parses");
    }

    #[test]
    fn missing_asset_dir_falls_back_to_embedded_bytes() {
        let missing = std::path::Path::new(r"C:\__ojbs_no_such_lunar_fonts_dir__");
        assert_eq!(resolve_face_bytes(Some(missing), true), LABEL_TTF);
        assert_eq!(resolve_face_bytes(Some(missing), false), VALUE_TTF);
        assert_eq!(resolve_face_bytes(None, true), LABEL_TTF);
    }
}
