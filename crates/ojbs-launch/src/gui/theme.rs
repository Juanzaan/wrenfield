//! Dark palette and DIP metrics for the launcher GUI.
//!
//! The palette follows Lunar Client's launcher design tokens (its "space"
//! neutral ramp plus the sky-blue accent); values are restated here as
//! `COLORREF` constants and never read from the Lunar install at runtime.
//! Colours are built only through [`rgb`] so channel order never leaks into
//! call sites. Metrics are authored in DIPs (96 dpi = 1.0) and converted with
//! [`Metrics::px`].

use windows::Win32::Foundation::COLORREF;

/// `COLORREF` from 8-bit RGB channels.
pub const fn rgb(r: u8, g: u8, b: u8) -> COLORREF {
    COLORREF(r as u32 | (g as u32) << 8 | (b as u32) << 16)
}

// ---------------------------------------------------------------------------
// Lunar launcher design tokens (research/124 §5.1, from `consts.css`)
// ---------------------------------------------------------------------------
// The neutral "space" ramp. Only the steps the extracted CSS gave verbatim are
// named here; the rest of the ramp was not recovered and is not invented.
pub const SPACE_1: COLORREF = rgb(0x13, 0x14, 0x1A); // #13141A
pub const SPACE_2: COLORREF = rgb(0x1A, 0x1B, 0x21); // #1A1B21
pub const SPACE_3: COLORREF = rgb(0x22, 0x23, 0x2C); // #22232C
pub const SPACE_10: COLORREF = rgb(0x79, 0x7B, 0x87); // #797B87
pub const SPACE_11: COLORREF = rgb(0xB1, 0xB3, 0xC0); // #B1B3C0
pub const SPACE_12: COLORREF = rgb(0xED, 0xEE, 0xF3); // #EDEEF3

/// The launcher shell background (`midnight.1`); the topbar paints on it.
pub const MIDNIGHT_1: COLORREF = rgb(0x0C, 0x0D, 0x12); // #0C0D12
pub const TOPBAR_BG: COLORREF = MIDNIGHT_1;

// Brand colours (`launcherColors.*`).
pub const LAUNCHER_BG_FROM: COLORREF = rgb(0x20, 0x21, 0x28); // #202128
pub const LAUNCHER_BG_TO: COLORREF = rgb(0x07, 0x09, 0x0D); // #07090D
pub const LAUNCHER_BLUE: COLORREF = rgb(0x3B, 0x96, 0xBE); // #3B96BE
pub const LAUNCHER_BLUE_HOVER: COLORREF = rgb(0x42, 0xA8, 0xD3); // #42A8D3
pub const LAUNCHER_GREEN: COLORREF = rgb(0x3B, 0xBE, 0x54); // #3BBE54
pub const LAUNCHER_GREEN_HOVER: COLORREF = rgb(0x47, 0xD0, 0x60); // #47D060
pub const LAUNCHER_RED: COLORREF = rgb(0xDB, 0x40, 0x40); // #DB4040
pub const LAUNCHER_PURPLE: COLORREF = rgb(0xB8, 0x3D, 0xE6); // #B83DE6
pub const LAUNCHER_ORANGE: COLORREF = rgb(0xE6, 0x91, 0x3D); // #E6913D

// Presence and named surfaces.
pub const STATUS_ONLINE: COLORREF = rgb(0x07, 0xD3, 0x5C); // #07D35C
pub const STATUS_AWAY: COLORREF = rgb(0xF9, 0xB6, 0x23); // #F9B623
pub const STATUS_DND: COLORREF = rgb(0xFF, 0x4D, 0x4F); // #FF4D4F
pub const STATUS_INVISIBLE: COLORREF = STATUS_ONLINE; // #07D35C
pub const SURFACE_CHAT: COLORREF = rgb(0x15, 0x16, 0x1C); // #15161C
pub const SURFACE_CHAT_ALT: COLORREF = rgb(0x0D, 0x0C, 0x12); // #0D0C12
pub const SURFACE_CONTEXT_MENU: COLORREF = rgb(0x25, 0x26, 0x29); // #252629
pub const SURFACE_CONTEXT_MENU_HOVER: COLORREF = rgb(0x30, 0x31, 0x37); // #303137
pub const SURFACE_NOTIFICATION: COLORREF = rgb(0x20, 0x21, 0x28); // #202128

// Window client / chrome. The canvas is Lunar's launcher background, the rail
// and drawer sit one step darker, then the card and hover surfaces.
pub const BG: COLORREF = rgb(0x14, 0x15, 0x1C); // #14151C launcher canvas
pub const PANEL: COLORREF = rgb(0x0E, 0x0F, 0x15); // #0E0F15 rail / drawer
pub const RAISED: COLORREF = rgb(0x1C, 0x1D, 0x25); // #1C1D25 card / input
pub const HOVER: COLORREF = rgb(0x26, 0x28, 0x33); // #262833 hover surface
pub const BORDER: COLORREF = rgb(0x2C, 0x2E, 0x3A); // #2C2E3A 1 px border
pub const BORDER_SOFT: COLORREF = rgb(0x1F, 0x20, 0x29); // #1F2029 separators

// Accent and states (Lunar sky-blue 9/11/10, emerald 9, gold 9, redstone 9).
pub const ACCENT: COLORREF = rgb(0x1F, 0xC7, 0xFF); // #1FC7FF
pub const ACCENT_HOVER: COLORREF = rgb(0x27, 0xCB, 0xFF); // #27CBFF
pub const ACCENT_PRESSED: COLORREF = rgb(0x15, 0xBB, 0xF1); // #15BBF1
/// Accent at ~12 % over [`PANEL`], for the active navigation row.
pub const ACCENT_SOFT: COLORREF = rgb(0x12, 0x30, 0x3D); // #12303D
pub const SUCCESS: COLORREF = rgb(0x00, 0xFF, 0x65); // #00FF65
pub const WARNING: COLORREF = rgb(0xFF, 0xBD, 0x2E); // #FFBD2E
pub const DANGER: COLORREF = rgb(0xFF, 0x4D, 0x4F); // #FF4D4F

// Colours sampled from the extracted Lunar UI art (see lunar_assets.rs):
// the dark teal of the panorama sets, the warm splash gold and its highlight.
pub const LUNAR_TEAL: COLORREF = rgb(0x13, 0x23, 0x2D); // #13232D panorama_0.png
pub const LUNAR_GOLD: COLORREF = rgb(0xB1, 0x83, 0x52); // #B18352 splash.png
pub const LUNAR_CREAM: COLORREF = rgb(0xEF, 0xEB, 0xD5); // #EFEBD5 splash highlight

// Text: the old names stay as aliases of the Lunar ramp so existing call sites
// keep working (space.12 primary, space.11 secondary, muted between 10 and 11).
pub const TEXT: COLORREF = SPACE_12; // #EDEEF3
pub const TEXT_DIM: COLORREF = SPACE_11; // #B1B3C0
pub const TEXT_MUTED: COLORREF = rgb(0x6C, 0x6E, 0x7A); // #6C6E7A

// Log view (the splash's dark ink reads better than pure black next to art).
pub const LOG_BG: COLORREF = rgb(0x0B, 0x14, 0x19); // #0B1419 sampled from splash.png
pub const LOG_FG: COLORREF = rgb(0xB1, 0xB3, 0xC0); // #B1B3C0

/// Brand shown in the title bar / top bar. Single rename point.
pub const BRAND: &str = "Wrenfield";
pub const WINDOW_TITLE: &str = "Wrenfield";
pub const VERSION_LABEL: &str = concat!("Lunar One ", env!("CARGO_PKG_VERSION"));

// Layout metrics in DIPs.
//
// Shell metrics come from the Lunar launcher: 40 px topbar, 20/6 padding,
// 28x28 icon buttons with radius 8, and Windows-standard 46 px caption cells.
pub const TOPBAR_H: i32 = 40;
/// Lunar's topbar height; the pre-token name stays as an alias.
pub const TOP_BAR_H: i32 = TOPBAR_H;
pub const TOPBAR_PAD_L: i32 = 20;
pub const TOPBAR_PAD_R: i32 = 6;
/// Topbar icon button (Lunar sidebar/topbar controls are all 28x28).
pub const ICON_BTN: i32 = 28;
pub const ICON_BTN_RADIUS: i32 = 8;
/// One caption button of the custom window controls.
pub const WINDOW_CONTROL_W: i32 = 46;
/// Grip width of the frameless resize border.
pub const RESIZE_BORDER: i32 = 6;

/// Legacy wide-rail metrics. The shell now uses the icon rail in the topbar,
/// but the names stay for callers that still read them.
pub const RAIL_W: i32 = 208;
pub const RAIL_SIDE_PAD: i32 = 12;
pub const RAIL_ITEM_H: i32 = 44;
pub const CONTENT_PAD: i32 = 24;
pub const CARD_PAD: i32 = 20;
pub const CARD_GAP: i32 = 16;
pub const CONTROL_H: i32 = 36;

// Lunar radii: launcherRadiusXs/Sm/Md/Lg/Xl. The older names below predate the
// token dump and are kept as-is because screens are laid out against them.
pub const RADIUS_XS: i32 = 3;
pub const RADIUS_SM: i32 = 5;
pub const RADIUS_MD: i32 = 10;
pub const RADIUS_LG: i32 = 16;
pub const RADIUS_XL: i32 = 20;
pub const RADIUS_CARD: i32 = 8;
pub const RADIUS_BUTTON: i32 = 8;
pub const RADIUS_SMALL: i32 = 6;
pub const RADIUS_LARGE: i32 = 12;
pub const RADIUS_PILL: i32 = 999;

// Lunar launcher type scale in px (xs 4 .. 5xl 40). The GDI `FontRole`
// table in render.rs keeps its own face sizes; these are the design tokens.
pub const LAUNCHER_FONT_XS: i32 = 4;
pub const LAUNCHER_FONT_SM: i32 = 8;
pub const LAUNCHER_FONT_SD: i32 = 10;
pub const LAUNCHER_FONT_MD: i32 = 12;
pub const LAUNCHER_FONT_LD: i32 = 14;
pub const LAUNCHER_FONT_LG: i32 = 16;
pub const LAUNCHER_FONT_XL: i32 = 20;
pub const LAUNCHER_FONT_XXL: i32 = 24;
pub const LAUNCHER_FONT_5XL: i32 = 40;
/// The whole scale, smallest to largest, for iteration in tests.
pub const LAUNCHER_FONT_SCALE: [i32; 9] = [
    LAUNCHER_FONT_XS,
    LAUNCHER_FONT_SM,
    LAUNCHER_FONT_SD,
    LAUNCHER_FONT_MD,
    LAUNCHER_FONT_LD,
    LAUNCHER_FONT_LG,
    LAUNCHER_FONT_XL,
    LAUNCHER_FONT_XXL,
    LAUNCHER_FONT_5XL,
];

// Default window size and floor, in DIPs.
pub const DEFAULT_W: i32 = 1120;
pub const DEFAULT_H: i32 = 720;
pub const MIN_W: i32 = 940;
pub const MIN_H: i32 = 620;

/// DPI scale helper: every layout value goes through [`Metrics::px`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Metrics {
    dpi: u32,
}

impl Metrics {
    pub fn new(dpi: u32) -> Self {
        Self { dpi: dpi.max(96) }
    }

    pub fn dpi(&self) -> u32 {
        self.dpi
    }

    pub fn scale(&self) -> f32 {
        self.dpi as f32 / 96.0
    }

    /// DIP -> whole pixels (rounded, never below 1 for positive input).
    pub fn px(&self, dip: i32) -> i32 {
        if dip == 0 {
            return 0;
        }
        let v = (dip as f32 * self.scale()).round() as i32;
        if dip > 0 {
            v.max(1)
        } else {
            v.min(-1)
        }
    }

    /// Pixels -> DIPs (rounded), for persisting window sizes.
    pub fn dip(&self, px: i32) -> i32 {
        (px as f32 / self.scale()).round() as i32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colorref_channel_order_is_bgr() {
        assert_eq!(rgb(0x12, 0x34, 0x56).0, 0x0056_3412);
        assert_eq!(BG.0, 0x001C_1514);
    }

    #[test]
    fn palette_stays_dark_and_uses_sampled_lunar_tones() {
        for c in [BG, PANEL, RAISED, HOVER, LOG_BG, LUNAR_TEAL] {
            let (r, g, b) = (c.0 & 0xFF, (c.0 >> 8) & 0xFF, (c.0 >> 16) & 0xFF);
            assert!(r + g + b < 3 * 0x60, "surface {c:?} stays dark");
        }
        assert_eq!(LUNAR_TEAL.0, rgb(0x13, 0x23, 0x2D).0);
        assert_eq!(LUNAR_GOLD.0, rgb(0xB1, 0x83, 0x52).0);
        assert_eq!(LOG_BG.0, rgb(0x0B, 0x14, 0x19).0);
    }

    #[test]
    fn metrics_scale_round_trips_dips() {
        let m = Metrics::new(144);
        assert_eq!(m.px(100), 150);
        assert_eq!(m.dip(150), 100);
        let low = Metrics::new(48);
        assert_eq!(low.dpi(), 96, "dpi below 96 clamps to 100%");
        assert_eq!(Metrics::new(120).px(1), 1);
    }

    #[test]
    fn radii_follow_the_lunar_scale() {
        assert_eq!(RADIUS_CARD, 8);
        assert_eq!(RADIUS_BUTTON, 8);
        assert!(RADIUS_SMALL < RADIUS_CARD);
        assert!(RADIUS_LARGE > RADIUS_CARD);
        assert!(RADIUS_PILL >= 100);
    }

    #[test]
    fn lunar_space_ramp_and_shell_tokens_match_the_dump() {
        // Verbatim values from consts.css (research/124 §5.1).
        assert_eq!(SPACE_1.0, rgb(0x13, 0x14, 0x1A).0);
        assert_eq!(SPACE_2.0, rgb(0x1A, 0x1B, 0x21).0);
        assert_eq!(SPACE_3.0, rgb(0x22, 0x23, 0x2C).0);
        assert_eq!(SPACE_10.0, rgb(0x79, 0x7B, 0x87).0);
        assert_eq!(SPACE_11.0, rgb(0xB1, 0xB3, 0xC0).0);
        assert_eq!(SPACE_12.0, rgb(0xED, 0xEE, 0xF3).0);
        assert_eq!(MIDNIGHT_1.0, rgb(0x0C, 0x0D, 0x12).0);
        assert_eq!(TOPBAR_BG.0, MIDNIGHT_1.0);
        // Existing names stay aliases of the ramp.
        assert_eq!(TEXT.0, SPACE_12.0);
        assert_eq!(TEXT_DIM.0, SPACE_11.0);
        assert_eq!(TOP_BAR_H, TOPBAR_H);
        assert_eq!(TOPBAR_H, 40);
        assert_eq!(
            (TOPBAR_PAD_L, TOPBAR_PAD_R, ICON_BTN, WINDOW_CONTROL_W),
            (20, 6, 28, 46)
        );
    }

    #[test]
    fn lunar_brand_and_presence_colors_match_the_dump() {
        assert_eq!(LAUNCHER_BLUE.0, rgb(0x3B, 0x96, 0xBE).0);
        assert_eq!(LAUNCHER_BLUE_HOVER.0, rgb(0x42, 0xA8, 0xD3).0);
        assert_eq!(LAUNCHER_RED.0, rgb(0xDB, 0x40, 0x40).0);
        assert_eq!(STATUS_ONLINE.0, rgb(0x07, 0xD3, 0x5C).0);
        assert_eq!(STATUS_AWAY.0, rgb(0xF9, 0xB6, 0x23).0);
        assert_eq!(STATUS_DND.0, rgb(0xFF, 0x4D, 0x4F).0);
        assert_eq!(STATUS_INVISIBLE.0, STATUS_ONLINE.0);
        assert_eq!(SURFACE_NOTIFICATION.0, rgb(0x20, 0x21, 0x28).0);
    }

    #[test]
    fn lunar_radii_and_type_scale_are_ordered() {
        assert_eq!(
            [RADIUS_XS, RADIUS_SM, RADIUS_MD, RADIUS_LG, RADIUS_XL],
            [3, 5, 10, 16, 20]
        );
        assert_eq!(LAUNCHER_FONT_SCALE, [4, 8, 10, 12, 14, 16, 20, 24, 40]);
        for pair in LAUNCHER_FONT_SCALE.windows(2) {
            assert!(pair[0] < pair[1], "type scale ascends");
        }
    }
}
