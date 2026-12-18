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

// Text (Lunar neutral ramp 12, 11, 9).
pub const TEXT: COLORREF = rgb(0xED, 0xEE, 0xF3); // #EDEEF3
pub const TEXT_DIM: COLORREF = rgb(0xB1, 0xB3, 0xC0); // #B1B3C0
pub const TEXT_MUTED: COLORREF = rgb(0x6C, 0x6E, 0x7A); // #6C6E7A

// Log view (the splash's dark ink reads better than pure black next to art).
pub const LOG_BG: COLORREF = rgb(0x0B, 0x14, 0x19); // #0B1419 sampled from splash.png
pub const LOG_FG: COLORREF = rgb(0xB1, 0xB3, 0xC0); // #B1B3C0

/// Brand shown in the title bar / top bar. Single rename point.
pub const BRAND: &str = "Lunar One";
pub const WINDOW_TITLE: &str = "Lunar One";
pub const VERSION_LABEL: &str = concat!("Lunar One ", env!("CARGO_PKG_VERSION"));

// Layout metrics in DIPs.
pub const TOP_BAR_H: i32 = 44;
pub const RAIL_W: i32 = 208;
pub const RAIL_SIDE_PAD: i32 = 12;
pub const CONTENT_PAD: i32 = 24;
pub const CARD_PAD: i32 = 20;
pub const CARD_GAP: i32 = 16;
pub const RAIL_ITEM_H: i32 = 44;
pub const CONTROL_H: i32 = 36;
pub const RADIUS_CARD: i32 = 8;
pub const RADIUS_BUTTON: i32 = 8;
pub const RADIUS_SMALL: i32 = 6;
pub const RADIUS_LARGE: i32 = 12;
pub const RADIUS_PILL: i32 = 999;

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
}
