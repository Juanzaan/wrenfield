//! Shared HUD panel style.
//!
//! One [`HudStyle`] describes the look of a HUD panel (background, border, shadow,
//! rounded corners, colours, radius and padding). Every module resolves its own style
//! from the config through [`HudStyle::from_config`], so changing the shared defaults
//! moves every module together.
//!
//! The defaults are Lunar-compatible: a `0x6F000000` panel, a `0x9F000000` border at
//! `0.5` px, radius 4, 4 px padding, white (`-1`) text and a text shadow.

use ojbs_core::{Config, ModuleConfig};

/// Lunar's dark panel fill, ARGB (`0x6F000000`: black at 43.5% alpha).
pub const DEFAULT_PANEL_ARGB: u32 = 0x6F00_0000;
/// Lunar's panel outline, ARGB (`0x9F000000`: black at 62.4% alpha).
pub const DEFAULT_BORDER_ARGB: u32 = 0x9F00_0000;
/// Corner radius in unscaled HUD pixels.
pub const DEFAULT_RADIUS: f32 = 4.0;
/// Panel padding in unscaled HUD pixels.
pub const DEFAULT_PAD: f32 = 4.0;
/// Lunar's panel border thickness in unscaled pixels (`borderThickness = 0.5`).
pub const DEFAULT_BORDER_THICKNESS: f32 = 0.5;
/// Opaque white text as a signed ARGB integer (`-1 == 0xFFFFFFFF`).
pub const DEFAULT_TEXT_ARGB: i32 = -1;
/// Text shadow on by default.
pub const DEFAULT_SHADOW: bool = true;

/// Look of one HUD panel. Colours are ARGB words (matching Lunar's config format);
/// [`argb_to_rgba`] converts to the canvas's RGBA byte order.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HudStyle {
    pub background: bool,
    pub border: bool,
    pub shadow: bool,
    pub rounded: bool,
    /// Panel fill, ARGB.
    pub panel: u32,
    /// Border colour, ARGB.
    pub border_color: u32,
    /// Corner radius in unscaled pixels, applied when `rounded` is set.
    pub radius: f32,
    /// Panel padding in unscaled pixels.
    pub pad: f32,
    /// Text colour, signed ARGB (`-1` is opaque white).
    pub text: i32,
}

impl HudStyle {
    /// The Lunar-compatible default look, shared by every module that does not
    /// override it through its config options.
    pub const LUNAR_DEFAULT: HudStyle = HudStyle {
        background: true,
        border: false,
        shadow: DEFAULT_SHADOW,
        rounded: true,
        panel: DEFAULT_PANEL_ARGB,
        border_color: DEFAULT_BORDER_ARGB,
        radius: DEFAULT_RADIUS,
        pad: DEFAULT_PAD,
        text: DEFAULT_TEXT_ARGB,
    };

    /// Resolves the style a module draws with: the shared defaults overridden by the
    /// module's `background`, `border`, `textShadow` and `roundedCorners` options and
    /// the configured theme colours.
    pub fn from_config(cfg: &Config, m: &ModuleConfig) -> Self {
        let theme = &cfg.hud.theme;
        Self {
            background: m.option_bool("background").unwrap_or(true),
            border: m.option_bool("border").unwrap_or(false),
            shadow: m.option_bool("textShadow").unwrap_or(DEFAULT_SHADOW),
            rounded: m.option_bool("roundedCorners").unwrap_or(true),
            panel: rgba_to_argb(theme.panel),
            border_color: rgba_to_argb(theme.border),
            radius: DEFAULT_RADIUS,
            pad: DEFAULT_PAD,
            text: rgba_to_argb(theme.text) as i32,
        }
    }

    pub fn panel_rgba(&self) -> [u8; 4] {
        argb_to_rgba(self.panel)
    }

    pub fn border_rgba(&self) -> [u8; 4] {
        argb_to_rgba(self.border_color)
    }

    pub fn text_rgba(&self) -> [u8; 4] {
        argb_to_rgba(self.text as u32)
    }

    /// Stable hash of every style field. The HUD cache compares this revision so a
    /// style change invalidates rasterised text and measurements.
    pub fn revision(&self) -> u64 {
        use std::collections::hash_map::DefaultHasher;
        use std::hash::{Hash, Hasher};
        let mut h = DefaultHasher::new();
        self.background.hash(&mut h);
        self.border.hash(&mut h);
        self.shadow.hash(&mut h);
        self.rounded.hash(&mut h);
        self.panel.hash(&mut h);
        self.border_color.hash(&mut h);
        self.radius.to_bits().hash(&mut h);
        self.pad.to_bits().hash(&mut h);
        self.text.hash(&mut h);
        h.finish()
    }
}

impl Default for HudStyle {
    fn default() -> Self {
        Self::LUNAR_DEFAULT
    }
}

/// Converts `0xAARRGGBB` to the canvas's `[R, G, B, A]` byte order.
pub fn argb_to_rgba(argb: u32) -> [u8; 4] {
    [
        ((argb >> 16) & 0xff) as u8,
        ((argb >> 8) & 0xff) as u8,
        (argb & 0xff) as u8,
        ((argb >> 24) & 0xff) as u8,
    ]
}

/// Converts the canvas's `[R, G, B, A]` byte order to `0xAARRGGBB`.
pub fn rgba_to_argb(rgba: [u8; 4]) -> u32 {
    ((rgba[3] as u32) << 24)
        | ((rgba[0] as u32) << 16)
        | ((rgba[1] as u32) << 8)
        | (rgba[2] as u32)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ojbs_core::Config;

    #[test]
    fn lunar_defaults_match_the_documented_style() {
        let style = HudStyle::default();
        assert_eq!(style, HudStyle::LUNAR_DEFAULT);
        assert_eq!(style.panel, 0x6F00_0000);
        assert_eq!(style.border_color, 0x9F00_0000);
        assert_eq!(style.radius, 4.0);
        assert_eq!(style.pad, 4.0);
        assert_eq!(style.text, -1);
        assert!(style.shadow);
        assert!(style.background);
        assert!(style.rounded);
        assert!(!style.border, "Lunar modules draw no border unless enabled");

        // ARGB -> RGBA byte order matches the canvas.
        assert_eq!(style.panel_rgba(), [0, 0, 0, 0x6F]);
        assert_eq!(style.border_rgba(), [0, 0, 0, 0x9F]);
        assert_eq!(style.text_rgba(), [255, 255, 255, 255]);
        assert_eq!(argb_to_rgba(0xFF_12_34_56), [0x12, 0x34, 0x56, 0xFF]);
        assert_eq!(rgba_to_argb([0x12, 0x34, 0x56, 0xFF]), 0xFF_12_34_56);
    }

    #[test]
    fn config_options_override_the_shared_style() {
        let mut cfg = Config::new();
        {
            let m = cfg.modules.get_mut("coordinates").unwrap();
            m.options
                .insert("background".into(), serde_json::Value::from(false));
            m.options
                .insert("border".into(), serde_json::Value::from(true));
            m.options
                .insert("textShadow".into(), serde_json::Value::from(false));
            m.options
                .insert("roundedCorners".into(), serde_json::Value::from(false));
        }
        let m = cfg.module("coordinates").unwrap();
        let style = HudStyle::from_config(&cfg, m);
        assert!(!style.background);
        assert!(style.border);
        assert!(!style.shadow);
        assert!(!style.rounded);
        // Theme colours flow through the style.
        assert_eq!(style.panel_rgba(), cfg.hud.theme.panel);
        assert_eq!(style.border_rgba(), cfg.hud.theme.border);
        assert_eq!(style.text_rgba(), cfg.hud.theme.text);
    }

    #[test]
    fn revision_changes_with_any_style_field() {
        let base = HudStyle::default();
        let rev = base.revision();
        assert_eq!(rev, HudStyle::default().revision());
        let variants = [
            HudStyle { background: false, ..base },
            HudStyle { border: true, ..base },
            HudStyle { shadow: false, ..base },
            HudStyle { rounded: false, ..base },
            HudStyle { panel: 0x11000000, ..base },
            HudStyle { border_color: 0x22000000, ..base },
            HudStyle { radius: 6.0, ..base },
            HudStyle { pad: 6.0, ..base },
            HudStyle { text: 0xFF00FF00u32 as i32, ..base },
        ];
        for variant in variants {
            assert_ne!(variant.revision(), rev, "{variant:?}");
        }
    }

    #[test]
    fn style_helper_uses_lunar_panel_geometry_and_half_pixel_border() {
        let style = HudStyle::LUNAR_DEFAULT;
        assert_eq!(DEFAULT_BORDER_THICKNESS, 0.5);
        assert_eq!(style.radius, DEFAULT_RADIUS);
        assert_eq!(style.pad, DEFAULT_PAD);
        assert_eq!(style.text, DEFAULT_TEXT_ARGB);
        assert!(style.shadow);

        // Shared draw helper: fill + 0.5 px border at radius 4 on a canvas.
        let bytes = std::fs::read(r"C:\Windows\Fonts\consolab.ttf")
            .or_else(|_| std::fs::read(r"C:\Windows\Fonts\segoeui.ttf"))
            .expect("system font");
        let mut canvas = crate::canvas::Canvas::new(64, 40, &bytes).unwrap();
        let bordered = HudStyle { border: true, ..style };
        crate::hud::draw_panel_styled(&mut canvas, &bordered, 4.0, 4.0, 48.0, 28.0, 1.0);
        // Panel fill alpha 0x6F at the centre.
        let center = canvas.pixels()[18 * 64 + 28];
        assert_eq!((center >> 24) & 0xff, 0x6F, "0x6F000000 fill");
        // Border is thinner than 1 px: the outer edge alpha is between fill and full border.
        let edge = canvas.pixels()[4 * 64 + 28];
        let edge_a = (edge >> 24) & 0xff;
        assert!(edge_a > 0x6F, "border adds alpha on the edge, got {edge_a:#x}");
        // Radius 4 rounds the corner: the exact corner pixel is transparent.
        assert_eq!(canvas.pixels()[4 * 64 + 4], 0, "rounded corner stays clear");
    }
}
