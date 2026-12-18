//! Dark palette and DIP metrics for the launcher GUI (report §4.1 / §5.3).
//!
//! Colours are `COLORREF` values (`0x00BBGGRR`), built only through [`rgb`] so channel order
//! never leaks into call sites. Metrics are authored in DIPs (96 dpi = 1.0) and converted with
//! [`Metrics::px`].

use windows::Win32::Foundation::COLORREF;

/// `COLORREF` from 8-bit RGB channels.
pub const fn rgb(r: u8, g: u8, b: u8) -> COLORREF {
    COLORREF(r as u32 | (g as u32) << 8 | (b as u32) << 16)
}

// Window client / chrome
pub const BG: COLORREF = rgb(0x0B, 0x0D, 0x12); // #0B0D12
pub const PANEL: COLORREF = rgb(0x12, 0x15, 0x1D); // #12151D
pub const RAISED: COLORREF = rgb(0x1A, 0x1E, 0x29); // #1A1E29
pub const HOVER: COLORREF = rgb(0x22, 0x28, 0x38); // #222838
pub const BORDER: COLORREF = rgb(0x26, 0x2B, 0x38); // #262B38

// Accent and states
pub const ACCENT: COLORREF = rgb(0x4E, 0x96, 0xFF); // #4E96FF
pub const ACCENT_HOVER: COLORREF = rgb(0x6A, 0xA8, 0xFF); // #6AA8FF
pub const ACCENT_PRESSED: COLORREF = rgb(0x3C, 0x7F, 0xE0); // #3C7FE0
pub const SUCCESS: COLORREF = rgb(0x3D, 0xDC, 0x97); // #3DDC97
pub const WARNING: COLORREF = rgb(0xF5, 0xA5, 0x24); // #F5A524
pub const DANGER: COLORREF = rgb(0xFF, 0x5C, 0x5C); // #FF5C5C

// Text
pub const TEXT: COLORREF = rgb(0xFF, 0xFF, 0xFF); // #FFFFFF
pub const TEXT_DIM: COLORREF = rgb(0xA8, 0xB2, 0xC4); // #A8B2C4
pub const TEXT_MUTED: COLORREF = rgb(0x6C, 0x76, 0x89); // #6C7689

// Log view (reserved for Day 3)
pub const LOG_BG: COLORREF = rgb(0x07, 0x09, 0x0D); // #07090D
pub const LOG_FG: COLORREF = rgb(0xC9, 0xD1, 0xE0); // #C9D1E0

/// Brand shown in the title bar / top bar. Single rename point (report §6 FILL).
pub const BRAND: &str = "ojbs";
pub const WINDOW_TITLE: &str = "ojbs launcher";
pub const VERSION_LABEL: &str = concat!("ojbs-launch ", env!("CARGO_PKG_VERSION"));

// Layout metrics in DIPs.
pub const TOP_BAR_H: i32 = 48;
pub const RAIL_W: i32 = 200;
pub const CONTENT_PAD: i32 = 24;
pub const CARD_PAD: i32 = 20;
pub const CARD_GAP: i32 = 16;
pub const RAIL_ITEM_H: i32 = 40;
pub const CONTROL_H: i32 = 36;
pub const RADIUS_CARD: i32 = 10;
pub const RADIUS_BUTTON: i32 = 8;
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
        assert_eq!(BG.0, 0x0012_0D0B);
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
}
