//! The HUD's Lunar design tokens.
//!
//! Every colour, radius, spacing and motion value the overlay draws with lives here,
//! transcribed from Lunar's own UI: research/112 §1.3 (HUD palette), §1.2 (menu palette),
//! §2.4 (text shadow), §3.1 (4/8 px spacing), §4.1 (radii) and §7 (motion). Modules do not
//! invent colours; they resolve a [`HudStyle`] from these tokens and draw through the
//! shared helpers.
//!
//! One [`HudStyle`] describes the look of a HUD panel (background, border, shadow,
//! rounded corners, colours, radius and padding). Every module resolves its own style
//! from its config row through [`HudStyle::from_module_for`], so changing the shared
//! defaults moves every module together.

use ojbs_core::ModuleConfig;

// ---------------------------------------------------------------------------
// Colour tokens (ARGB, Lunar's own encoding)
// ---------------------------------------------------------------------------

/// Lunar's dark panel fill, ARGB (`0x6F000000`: black at 43.5% alpha, `hud.panel`).
pub const DEFAULT_PANEL_ARGB: u32 = 0x6F00_0000;
/// Lunar's panel outline, ARGB (`0x9F000000`: black at 62.4% alpha, `hud.border`).
pub const DEFAULT_BORDER_ARGB: u32 = 0x9F00_0000;
/// Opaque white text as a signed ARGB integer (`-1 == 0xFFFFFFFF`, `hud.text`).
pub const DEFAULT_TEXT_ARGB: i32 = -1;
/// Secondary text: `menu.label` white at 69%.
pub const SUBTLE_TEXT_ARGB: u32 = 0xAF_FF_FF_FF;
/// Text shadow: `0x33000000`, the one-pixel Minecraft shadow (research/112 §2.4).
pub const TEXT_SHADOW_ARGB: u32 = 0x33_00_00_00;
/// The single in-game accent, `menu.chip-blue` (`0x805788D2`).
pub const ACCENT_ARGB: u32 = 0x80_57_88_D2;
/// Hairline dividers and faint outlines, `menu.hairline` (`0x20FFFFFF`).
pub const HAIRLINE_ARGB: u32 = 0x20_FF_FF_FF;
/// Hover outline, `menu.pencil` (`0x33FFFFFF`).
pub const HOVER_ARGB: u32 = 0x33_FF_FF_FF;
/// Drag/selection fill, `menu.selection` (`0x2AFFFFFF`).
pub const SELECTION_ARGB: u32 = 0x2A_FF_FF_FF;
/// Snap guide, `menu.guide` (`0xFFD93CFF`).
pub const GUIDE_ARGB: u32 = 0xFF_D9_3C_FF;
/// Scale grip, `menu.scale-handle` (`0xFF7FFFD4`).
pub const SCALE_HANDLE_ARGB: u32 = 0xFF_7F_FF_D4;
/// Key-cap fill, `hud.key-cap` (`0x6F000000`).
pub const KEY_ARGB: u32 = 0x6F00_0000;
/// Pressed key-cap fill, `hud.key-pressed` (`0x6FFFFFFF`).
pub const KEY_PRESSED_ARGB: u32 = 0x6F_FF_FF_FF;
/// Pressed key glyph, `hud.key-text-pressed` (`0xFF000000`).
pub const KEY_TEXT_PRESSED_ARGB: u32 = 0xFF00_0000;
/// Enabled toggle track, `menu.toggle-on` (`0xAF29D67A`).
pub const TOGGLE_ON_ARGB: u32 = 0xAF29_D67A;
/// Disabled toggle track, `menu.toggle-off` (`0xAFDE2152`).
pub const TOGGLE_OFF_ARGB: u32 = 0xAFDE_2152;
/// Tooltip and editor plate fill, `menu.tooltip` (`0xB4000000`).
pub const TOOLTIP_ARGB: u32 = 0xB400_0000;

// ---------------------------------------------------------------------------
// Geometry and motion tokens
// ---------------------------------------------------------------------------

/// Corner radius in unscaled HUD pixels (Lunar's `radius = 4`, research/112 §4.1).
pub const DEFAULT_RADIUS: f32 = 4.0;
/// Panel padding in unscaled HUD pixels (Lunar's text inset, 4; research/112 §3.1).
pub const DEFAULT_PAD: f32 = 4.0;
/// Lunar's panel border thickness in unscaled pixels (`borderThickness = 0.5`,
/// research/112 §4.2).
pub const DEFAULT_BORDER_THICKNESS: f32 = 0.5;
/// Text shadow on by default (the 1 px bitmap-font shadow, research/112 §2.4).
pub const DEFAULT_SHADOW: bool = true;
/// Panel background on by default (`TypedHudRenderer.method17`, research/117 §4).
pub const DEFAULT_BACKGROUND: bool = true;
/// Panel border off by default (`TypedHudRenderer.java:240`, research/117 §4).
pub const DEFAULT_BORDER: bool = false;
/// Rounded corners: the HUD framework has no per-element flag and the helper
/// draws 4 px rounded panels as a constant (research/117 §2).
pub const DEFAULT_ROUNDED: bool = true;
/// The 8 px layout grid (research/112 §3.1: 4 is the base unit, 8 the panel gap).
pub const GRID: f32 = 8.0;
/// Fast UI transition, `motion.fast` (research/112 §7).
pub const MOTION_FAST_MS: u64 = 120;
/// Standard UI transition, `motion.base`.
pub const MOTION_BASE_MS: u64 = 150;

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
        background: DEFAULT_BACKGROUND,
        border: DEFAULT_BORDER,
        shadow: DEFAULT_SHADOW,
        rounded: DEFAULT_ROUNDED,
        panel: DEFAULT_PANEL_ARGB,
        border_color: DEFAULT_BORDER_ARGB,
        radius: DEFAULT_RADIUS,
        pad: DEFAULT_PAD,
        text: DEFAULT_TEXT_ARGB,
    };

    /// Resolves the style a module draws with: the Lunar defaults overridden by the
    /// module's `background`, `border`, `textShadow` and `roundedCorners` options.
    /// Colours are always the Lunar tokens - there is no second palette to read.
    pub fn from_module(m: &ModuleConfig) -> Self {
        Self::from_module_with_base(m, Self::LUNAR_DEFAULT)
    }

    /// Like [`Self::from_module`], but the element's own Lunar row fills any option
    /// the module does not set (`research/data/lunar-hud-defaults.json`).
    pub fn from_module_for(id: &str, m: &ModuleConfig) -> Self {
        let base = crate::lunar_defaults::defaults_for(id)
            .map(|d| d.style())
            .unwrap_or(Self::LUNAR_DEFAULT);
        Self::from_module_with_base(m, base)
    }

    /// Resolves a module's options over an explicit base style.
    pub fn from_module_with_base(m: &ModuleConfig, base: Self) -> Self {
        Self {
            background: m.option_bool("background").unwrap_or(base.background),
            border: m.option_bool("border").unwrap_or(base.border),
            shadow: m.option_bool("textShadow").unwrap_or(base.shadow),
            rounded: m.option_bool("roundedCorners").unwrap_or(base.rounded),
            ..base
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
    fn palette_tokens_are_lunar_values() {
        // research/112 §1.2-1.3: one palette, every value Lunar's.
        assert_eq!(DEFAULT_PANEL_ARGB, 0x6F00_0000, "hud.panel");
        assert_eq!(DEFAULT_BORDER_ARGB, 0x9F00_0000, "hud.border");
        assert_eq!(DEFAULT_TEXT_ARGB, -1, "hud.text");
        assert_eq!(SUBTLE_TEXT_ARGB, 0xAF_FF_FF_FF, "menu.label");
        assert_eq!(TEXT_SHADOW_ARGB, 0x33_00_00_00, "text shadow");
        assert_eq!(ACCENT_ARGB, 0x80_57_88_D2, "menu.chip-blue");
        assert_eq!(HAIRLINE_ARGB, 0x20_FF_FF_FF, "menu.hairline");
        assert_eq!(HOVER_ARGB, 0x33_FF_FF_FF, "menu.pencil");
        assert_eq!(SELECTION_ARGB, 0x2A_FF_FF_FF, "menu.selection");
        assert_eq!(GUIDE_ARGB, 0xFF_D9_3C_FF, "menu.guide");
        assert_eq!(SCALE_HANDLE_ARGB, 0xFF_7F_FF_D4, "menu.scale-handle");
        assert_eq!(KEY_ARGB, 0x6F00_0000, "hud.key-cap");
        assert_eq!(KEY_PRESSED_ARGB, 0x6F_FF_FF_FF, "hud.key-pressed");
        assert_eq!(KEY_TEXT_PRESSED_ARGB, 0xFF00_0000, "hud.key-text-pressed");
        assert_eq!(TOGGLE_ON_ARGB, 0xAF29_D67A, "menu.toggle-on");
        assert_eq!(TOGGLE_OFF_ARGB, 0xAFDE_2152, "menu.toggle-off");
        assert_eq!(TOOLTIP_ARGB, 0xB400_0000, "menu.tooltip");

        // Geometry and motion tokens.
        assert_eq!(GRID, 8.0);
        assert_eq!(MOTION_FAST_MS, 120);
        assert_eq!(MOTION_BASE_MS, 150);
        assert_eq!(DEFAULT_RADIUS, 4.0);
        assert_eq!(DEFAULT_PAD, 4.0);
        assert_eq!(DEFAULT_BORDER_THICKNESS, 0.5);
        // Framework toggles: background on, border off, shadow on, rounded corners
        // (research/117 §4; no per-element rounded flag exists).
        assert!(DEFAULT_BACKGROUND);
        assert!(!DEFAULT_BORDER);
        assert!(DEFAULT_SHADOW);
        assert!(DEFAULT_ROUNDED);
    }

    #[test]
    fn module_options_override_the_shared_style() {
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
        let style = HudStyle::from_module(m);
        assert!(!style.background);
        assert!(style.border);
        assert!(!style.shadow);
        assert!(!style.rounded);
        // The old HUD theme is not a second palette: colours stay Lunar's.
        assert_eq!(style.panel, DEFAULT_PANEL_ARGB);
        assert_eq!(style.border_color, DEFAULT_BORDER_ARGB);
        assert_eq!(style.text, DEFAULT_TEXT_ARGB);
        assert_ne!(style.panel_rgba(), cfg.hud.theme.panel, "theme ignored");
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

    /// Every bracketed integer list in the production half of the drawing files must be
    /// a palette token reference, never an inline colour.
    fn inline_integer_lists(src: &str) -> Vec<String> {
        let production = src.split("#[cfg(test)]").next().unwrap_or(src);
        let mut found = Vec::new();
        let mut rest = production;
        while let Some(start) = rest.find('[') {
            rest = &rest[start + 1..];
            let Some(end) = rest.find(']') else { break };
            let inner = &rest[..end];
            rest = &rest[end + 1..];
            let parts: Vec<&str> = inner.split(',').map(str::trim).collect();
            if (3..=4).contains(&parts.len())
                && parts.iter().all(|p| p.parse::<u8>().is_ok())
            {
                found.push(format!("[{inner}]"));
            }
        }
        found
    }

    #[test]
    fn palette_constants_are_the_only_colours_used_by_the_draw_helpers() {
        for (name, src) in [
            ("hud.rs", include_str!("hud.rs")),
            ("editor.rs", include_str!("editor.rs")),
            ("lunar_chrome.rs", include_str!("lunar_chrome.rs")),
            ("hud_extras.rs", include_str!("hud_extras.rs")),
            ("hud_modules.rs", include_str!("hud_modules.rs")),
            ("platform.rs", include_str!("platform.rs")),
        ] {
            let inline = inline_integer_lists(src);
            assert!(inline.is_empty(), "{name} inlines colours: {inline:?}");
            let production = src.split("#[cfg(test)]").next().unwrap_or(src);
            assert!(
                !production.contains("hud.theme"),
                "{name} still reads the old HUD theme"
            );
        }
    }
}
