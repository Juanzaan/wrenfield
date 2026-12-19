//! Palette tokens from `research/112-lunar-design-language.md`.
//!
//! Every value is `0xAARRGGBB`. Translucency is deliberate: Lunar separates
//! surfaces with alpha over the world, not with lighter greys. Groups follow the
//! document's tables so a token can be traced back to its section.

/// In-game menu chrome (doc 112 §1.2).
pub mod menu {
    pub const PANEL_OUTER: u32 = 0x601E_1E1E;
    pub const PANEL: u32 = 0x401E_1E1E;
    pub const OUTLINE: u32 = 0xB21A_1818;
    pub const HEADER: u32 = 0x3600_0000;
    pub const HAIRLINE: u32 = 0x20FF_FFFF;
    pub const RAIL: u32 = 0x2000_0000;
    pub const RAIL_FOOTER: u32 = 0x4000_0000;
    pub const ROW_ACTIVE: u32 = 0x20FF_FFFF;
    pub const ICON: u32 = 0xA6FF_FFFF;
    pub const LABEL: u32 = 0xAFFF_FFFF;
    pub const PENCIL: u32 = 0x33FF_FFFF;
    pub const CARD: u32 = 0x20E2_E2E2;
    pub const CARD_HOVER_A: u32 = 0x2057_5757;
    pub const CARD_HOVER_B: u32 = 0x5067_6767;
    pub const LABEL_OPTION: u32 = 0xFFC1_C0BE;
    pub const LABEL_SECONDARY: u32 = 0xAFC1_C0BE;
    pub const LABEL_COMPACT: u32 = 0xFFB5_B5B5;
    pub const TEXT_TAB_ACTIVE: u32 = 0xFFBE_C3BD;
    pub const TEXT_TAB_IDLE: u32 = 0x96BE_C3BD;
    pub const CHIP_ON: u32 = 0x60A2_A2A2;
    pub const CHIP_OFF: u32 = 0x20A2_A2A2;
    pub const CHIP_BLUE: u32 = 0x8057_88D2;
    pub const TOGGLE_ON: u32 = 0xAF29_D67A;
    pub const TOGGLE_ON_HOVER: u32 = 0xFF29_D67A;
    pub const TOGGLE_OFF: u32 = 0xAFDE_2152;
    pub const TOGGLE_OFF_HOVER: u32 = 0xFFDE_2152;
    pub const TOGGLE_INNER: u32 = 0x3600_0000;
    pub const TOGGLE_HOVER_TRACK: u32 = 0x40E2_E2E2;
    pub const SLIDER_TRACK: u32 = 0xFF1A_2323;
    pub const SLIDER_HANDLE: u32 = 0xFF4F_94FC;
    pub const SCROLL_TRACK: u32 = 0x203D_3D3D;
    pub const SCROLL_THUMB: u32 = 0x20E2_E2E2;
    pub const SCROLL_THUMB_HOVER: u32 = 0x60E2_E2E2;
    pub const TOOLTIP: u32 = 0xB400_0000;
    pub const FIELD_TEXT: u32 = 0x90FF_FFFF;
    pub const FIELD_PLACEHOLDER: u32 = 0x30FF_FFFF;
    pub const SELECTION: u32 = 0x2AFF_FFFF;
    pub const DANGER: u32 = 0xFFD9_4242;
    pub const GUIDE: u32 = 0xFFD9_3CFF;
    pub const SCALE_HANDLE: u32 = 0xFF7F_FFD4;
}

/// In-game HUD chrome (doc 112 §1.3).
pub mod hud {
    pub const PANEL: u32 = 0x6F00_0000;
    pub const BORDER: u32 = 0x9F00_0000;
    pub const TEXT: u32 = 0xFFFF_FFFF;
    pub const SCOREBOARD: u32 = 0x5000_0000;
    pub const TAB: u32 = 0x8000_0000;
    pub const KEY_CAP: u32 = 0x6F00_0000;
    pub const KEY_PRESSED: u32 = 0x6FFF_FFFF;
    pub const KEY_TEXT_PRESSED: u32 = 0xFF00_0000;
    pub const COOLDOWN_START: u32 = 0x9959_5959;
    pub const COOLDOWN_END: u32 = 0xFFE5_E5E5;
    pub const COOLDOWN_EDGE: u32 = 0xFF40_4040;
    pub const SATURATION: u32 = 0xFFFF_C600;
    pub const PING_ICON: u32 = 0xFF00_FF1B;
}

/// Chat surface (doc 112 §1.4).
pub mod chat {
    pub const INPUT_BACKING: u32 = 0x8000_0000;
    pub const INPUT_TEXT: u32 = 0xFFE0_E0E0;
    pub const INPUT_PLACEHOLDER: u32 = 0x8080_8080;
    pub const CURSOR: u32 = 0xFFD0_D0D0;
    pub const SELECTION: u32 = 0xFF00_00FF;
    pub const UNREAD: u32 = 0xFFED_4245;
    pub const HOVER: u32 = 0x33FF_FFFF;
    pub const TAB_IDLE: u32 = 0xFFA0_A0A0;
    pub const TAB_HOVER: u32 = 0xFFFF_FFA0;
    pub const CLOSE_IDLE: u32 = 0xFF80_8080;
    pub const CLOSE_HOVER: u32 = 0xFFFF_5555;
}

/// Popups, tooltips and notifications (doc 112 §1.4).
pub mod popup {
    pub const CARD_BORDER: u32 = 0x4025_2525;
    pub const CARD_FILL: u32 = 0x20FF_FFFF;
    pub const CARD_SHADOW: u32 = 0xAF00_0000;
    pub const TITLE: u32 = 0xFFFF_FFFF;
    pub const COUNTDOWN: u32 = 0xFF9A_9A9A;
    pub const CLOSE: u32 = 0xFF8C_8C8C;
    pub const BODY: u32 = 0xFFE0_E0E0;
    pub const PROGRESS: u32 = 0x80FF_FFFF;
    pub const BUTTON_BORDER: u32 = 0x4025_2525;
    pub const BUTTON_FILL: u32 = 0x20FF_FFFF;
    pub const BUTTON_OUTER_HOVER: u32 = 0x50FF_FFFF;
    pub const BUTTON_OUTER_IDLE: u32 = 0x25FF_FFFF;
    pub const MORE_TEXT: u32 = 0xFFB0_B0B0;
    pub const APOLLO_BUTTON_FILL: u32 = 0x28FF_FFFF;
    pub const APOLLO_BUTTON_BORDER: u32 = 0x8025_2525;
    pub const TOAST_FILL: u32 = 0xAF00_0000;
    pub const TOAST_BORDER: u32 = 0x4025_2525;
}

/// Launcher and web surfaces (doc 112 §1.5, §1.7).
pub mod launcher {
    pub const SPACE_1: u32 = 0xFF13_141A;
    pub const SPACE_2: u32 = 0xFF1A_1B21;
    pub const SPACE_3: u32 = 0xFF22_232C;
    pub const SPACE_4: u32 = 0xFF28_2A34;
    pub const SPACE_5: u32 = 0xFF2F_313B;
    pub const SPACE_6: u32 = 0xFF38_3A44;
    pub const SPACE_7: u32 = 0xFF46_4752;
    pub const SPACE_8: u32 = 0xFF5E_606C;
    pub const SPACE_9: u32 = 0xFF6C_6E7A;
    pub const SPACE_10: u32 = 0xFF79_7B87;
    pub const SPACE_11: u32 = 0xFFB1_B3C0;
    pub const SPACE_12: u32 = 0xFFED_EEF3;
    pub const SKY_BLUE_9: u32 = 0xFF1F_C7FF;
    pub const SKY_BLUE_11: u32 = 0xFF27_CBFF;
    pub const ENCHANTED_PURPLE_9: u32 = 0xFFC3_45FF;
    pub const EMERALD_GREEN_9: u32 = 0xFF00_FF65;
    pub const LAUNCHER_GREEN: u32 = 0xFF3B_BE54;
    pub const LAUNCHER_GREEN_HOVER: u32 = 0xFF47_D060;
    pub const SHINNY_GOLD_9: u32 = 0xFFFF_BD2E;
    pub const LAUNCHER_ORANGE: u32 = 0xFFE6_913D;
    pub const GOLD_10: u32 = 0xFFF4_B31A;
    pub const REDSTONE_RED_9: u32 = 0xFFFF_4D4F;
    pub const LAUNCHER_RED: u32 = 0xFFDB_4040;
    pub const LAUNCHER_RED_HOVER: u32 = 0xFFE6_5151;
    pub const SYSTEM: u32 = 0xFF47_E9FF;
    pub const LUNAR_PINK: u32 = 0xFFFF_45D6;
    pub const NAVBAR_SOLID: u32 = 0xFF09_0400;
    pub const FOOTER: u32 = 0xFF08_0808;
    pub const BACKGROUND_GRADIENT_START: u32 = 0xFF20_2128;
    pub const BACKGROUND_GRADIENT_END: u32 = 0xFF07_090D;

    // The native launcher theme in crates/ojbs-launch/src/gui/theme.rs.
    pub const NATIVE_BG: u32 = 0xFF14_151C;
    pub const NATIVE_PANEL: u32 = 0xFF0E_0F15;
    pub const NATIVE_RAISED: u32 = 0xFF1C_1D25;
    pub const NATIVE_HOVER: u32 = 0xFF26_2833;
    pub const NATIVE_BORDER: u32 = 0xFF2C_2E3A;
    pub const NATIVE_BORDER_SOFT: u32 = 0xFF1F_2029;
    pub const NATIVE_ACCENT: u32 = 0xFF1F_C7FF;
    pub const NATIVE_ACCENT_SOFT: u32 = 0xFF12_303D;
    pub const NATIVE_TEXT: u32 = 0xFFED_EEF3;
    pub const NATIVE_TEXT_DIM: u32 = 0xFFB1_B3C0;
    pub const NATIVE_TEXT_MUTED: u32 = 0xFF6C_6E7A;
}

/// Staff rank colours (doc 112 §1.5).
pub mod rank {
    pub const OWNER: u32 = 0xFFAA_0000;
    pub const DEVELOPER: u32 = 0xFF55_FFFF;
    pub const ADMIN: u32 = 0xFFFF_5555;
    pub const AGENT: u32 = 0xFFAA_00AA;
    pub const STAFF: u32 = 0xFF00_AAAA;
    pub const ARTIST: u32 = 0xFF00_A814;
}

/// Brand and sampled art colours (doc 112 §1.6).
pub mod brand {
    pub const TEAL: u32 = 0xFF13_232D;
    pub const GOLD: u32 = 0xFFB1_8352;
    pub const CREAM: u32 = 0xFFEF_EBD5;
    pub const INK: u32 = 0xFF1C_292E;
    pub const MARK_TEAL: u32 = 0xFF5B_BBAE;
    pub const MARK_BLUE: u32 = 0xFF5C_9EB9;
    pub const MARK_GREEN: u32 = 0xFF5A_BB5C;
    pub const MARK_PINK: u32 = 0xFFCD_50BB;
    pub const ACCENT_BLUE: u32 = 0xFF57_88D2;
    pub const MOJANG_RED: u32 = 0xFFEF_323D;
    pub const SPACE: u32 = 0xFF0B_0C10;
}

/// ojbs product direction (doc 112 §1.7).
pub mod ojbs {
    pub const VOID: u32 = 0xFF0B_0C10;
    pub const BASE: u32 = 0xFF13_141A;
    pub const SURFACE: u32 = 0xFF1A_1C24;
    pub const RAISED: u32 = 0xFF22_242E;
    pub const STROKE: u32 = 0xFF2E_313C;
    pub const STROKE_SOFT: u32 = 0xFF23_252F;
    pub const DIM: u32 = 0xFF8A_90A2;
    pub const DIM_2: u32 = 0xFF6B_7080;
    pub const TEXT: u32 = 0xFFED_EEF3;
    pub const ACCENT: u32 = 0xFF1F_C7FF;
    pub const ACCENT_GAME: u32 = 0xFF57_88D2;
    pub const OK: u32 = 0xFF00_FF65;
    pub const DANGER: u32 = 0xFFFF_4D4F;
    pub const WARN: u32 = 0xFFFF_BD2E;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spot_checks_match_the_design_document() {
        assert_eq!(menu::PANEL, 0x401E_1E1E);
        assert_eq!(menu::OUTLINE, 0xB21A_1818);
        assert_eq!(menu::CHIP_BLUE, 0x8057_88D2);
        assert_eq!(hud::PANEL, 0x6F00_0000);
        assert_eq!(hud::BORDER, 0x9F00_0000);
        assert_eq!(chat::UNREAD, 0xFFED_4245);
        assert_eq!(popup::TOAST_FILL, 0xAF00_0000);
        assert_eq!(launcher::SPACE_1, 0xFF13_141A);
        assert_eq!(launcher::SPACE_12, 0xFFED_EEF3);
        assert_eq!(rank::OWNER, 0xFFAA_0000);
        assert_eq!(brand::MOJANG_RED, 0xFFEF_323D);
        assert_eq!(ojbs::ACCENT, 0xFF1F_C7FF);
    }

    #[test]
    fn palettes_agree_across_surfaces() {
        // The in-game accent is the same hue as the brand accent, at 50% alpha.
        assert_eq!(menu::CHIP_BLUE & 0x00FF_FFFF, brand::ACCENT_BLUE & 0x00FF_FFFF);
        // Launcher, native launcher and ojbs accent are one value.
        assert_eq!(launcher::SKY_BLUE_9, launcher::NATIVE_ACCENT);
        assert_eq!(launcher::SKY_BLUE_9, ojbs::ACCENT);
        assert_eq!(ojbs::ACCENT_GAME, brand::ACCENT_BLUE);
        // HUD chrome is translucent by design; an opaque panel is a bug.
        assert_ne!(hud::PANEL >> 24, 0xFF);
        assert_ne!(hud::BORDER >> 24, 0xFF);
    }
}
