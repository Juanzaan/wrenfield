//! Lunar-style chrome for the overlay: icon-backed element rows.
//!
//! Every row is the same shape: Lunar feature icon on the left, element name in
//! Raleway, a toggle pill, and an anchor chip in Roboto on the right. Rows sit on the
//! shared [`HudStyle`](crate::hud_style::HudStyle) panel (radius 4, `0x6F000000` fill,
//! `0x9F000000` 0.5 px border, 4 px pad, white text, shadow on) drawn through
//! [`crate::hud::draw_panel_styled`].
//!
//! Icons are the extracted Lunar 20x20 feature PNGs (plus the mainmenu/settings icons)
//! embedded from `crates/ojbs-launch/assets/lunar-ui/icons`, decoded once by the bounded
//! [`crate::png`] decoder and cached. A missing or undecodable icon leaves the icon slot
//! as a neutral placeholder instead of failing the row.

use std::collections::HashMap;
use std::sync::OnceLock;

use crate::canvas::{Canvas, FontFace};
use crate::hud::draw_panel_styled;
use crate::hud_style::HudStyle;
use crate::lunar_fonts::{CHIP_PX, LABEL_PX};
use crate::png::{self, PngImage};

/// Unscaled height of one element row.
pub const ROW_HEIGHT: f32 = 22.0;
/// Unscaled icon box side.
pub const ROW_ICON: f32 = 20.0;
/// Unscaled gap between icon and name.
pub const ROW_ICON_GAP: f32 = 6.0;
/// Unscaled horizontal padding inside the row.
pub const ROW_PAD: f32 = 4.0;
/// Toggle pill size in unscaled pixels.
pub const PILL_W: f32 = 24.0;
pub const PILL_H: f32 = 12.0;
/// Anchor chip height and horizontal text padding in unscaled pixels.
pub const CHIP_H: f32 = 16.0;
pub const CHIP_PAD: f32 = 4.0;
/// Gap between chip and pill.
pub const CHIP_GAP: f32 = 4.0;

/// Max icon side accepted by the icon decoder.
pub const ICON_MAX_DIM: u32 = 64;

/// Rectangles `(x, y, w, h)` for one row's four slots.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RowLayout {
    pub icon: (f32, f32, f32, f32),
    pub name: (f32, f32, f32, f32),
    pub pill: (f32, f32, f32, f32),
    pub chip: (f32, f32, f32, f32),
}

/// Lays out one Lunar element row. `chip_w` is the measured anchor text width plus
/// padding; slots clamp to zero width when the row is too narrow, and never overlap.
pub fn layout_row(x: f32, y: f32, w: f32, h: f32, s: f32, chip_w: f32) -> RowLayout {
    let s = s.max(0.01);
    let pad = ROW_PAD * s;
    let icon = ROW_ICON * s;
    let pill_w = PILL_W * s;
    let pill_h = PILL_H * s.min(1.0);
    let chip_h = CHIP_H * s;
    let chip_w = chip_w.max(0.0);
    let gap = ROW_ICON_GAP * s;
    let chip_gap = CHIP_GAP * s;

    let icon_x = x + pad;
    let icon_y = y + (h - icon) * 0.5;
    let pill_x = (x + w - pad - pill_w).max(x + pad);
    let pill_y = y + (h - pill_h) * 0.5;
    let chip_x = (pill_x - chip_gap - chip_w).max(x + pad);
    let chip_y = y + (h - chip_h) * 0.5;
    let name_x = icon_x + icon + gap;
    let name_w = (chip_x - gap - name_x).max(0.0);

    RowLayout {
        icon: (icon_x, icon_y, icon, icon),
        name: (name_x, y, name_w, h),
        pill: (pill_x, pill_y, pill_w, pill_h),
        chip: (chip_x, chip_y, chip_w, chip_h),
    }
}

/// One element row's data.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ElementRow<'a> {
    pub id: &'a str,
    pub name: &'a str,
    pub enabled: bool,
    pub anchor: &'a str,
}

/// Draws one Lunar-style element row: icon, Raleway name, toggle pill, Roboto anchor
/// chip. `accent` is the enabled pill colour; disabled pills use the panel fill/border.
#[allow(clippy::too_many_arguments)]
pub fn draw_element_row(
    canvas: &mut Canvas,
    style: &HudStyle,
    accent: [u8; 4],
    row: &ElementRow<'_>,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    s: f32,
) {
    let chip_px = CHIP_PX * s;
    let chip_text_w = canvas.text_width_face(row.anchor, chip_px, FontFace::Value);
    let chip_w = chip_text_w + CHIP_PAD * 2.0 * s;
    let l = layout_row(x, y, w, h, s, chip_w);

    // Icon: decoded Lunar PNG, or a neutral placeholder so rows keep their alignment.
    let (ix, iy, iw, ih) = l.icon;
    if let Some(img) = icon_image(row.id) {
        canvas.draw_rgba(ix, iy, iw, ih, img);
    } else {
        let placeholder = HudStyle {
            background: true,
            border: true,
            rounded: true,
            radius: 3.0,
            panel: 0x6F00_0000,
            border_color: 0x9F00_0000,
            ..style.clone()
        };
        draw_panel_styled(canvas, &placeholder, ix, iy, iw, ih, s);
    }

    // Name: Raleway label face, style text colour, optional shadow.
    let (nx, ny, nw, nh) = l.name;
    let label_px = LABEL_PX * s;
    if nw > 0.0 {
        let top = ny + (nh - canvas.line_height_face(label_px, FontFace::Label)) * 0.5;
        if style.shadow {
            canvas.draw_text_face(nx + s, top + s, row.name, label_px, [0, 0, 0, 160], FontFace::Label);
        }
        canvas.draw_text_face(nx, top, row.name, label_px, style.text_rgba(), FontFace::Label);
    }

    // Toggle pill: accent fill + right knob when on, panel fill + 0.5 border + left knob when off.
    let (px, py, pw, ph) = l.pill;
    let pill_style = if row.enabled {
        HudStyle {
            background: true,
            border: false,
            rounded: true,
            radius: ph * 0.5 / s.max(0.01),
            panel: crate::hud_style::rgba_to_argb(accent),
            ..style.clone()
        }
    } else {
        HudStyle {
            background: true,
            border: true,
            rounded: true,
            radius: ph * 0.5 / s.max(0.01),
            panel: crate::hud_style::DEFAULT_PANEL_ARGB,
            border_color: crate::hud_style::DEFAULT_BORDER_ARGB,
            ..style.clone()
        }
    };
    draw_panel_styled(canvas, &pill_style, px, py, pw, ph, s);
    let knob = (ph - 4.0 * s).max(1.0);
    let knob_x = if row.enabled {
        px + pw - knob - 2.0 * s
    } else {
        px + 2.0 * s
    };
    let knob_color = if row.enabled { [255, 255, 255, 255] } else { [255, 255, 255, 180] };
    canvas.fill_rounded_rect(knob_x, py + (ph - knob) * 0.5, knob, knob, knob * 0.5, knob_color);

    // Anchor chip: shared panel chrome + Roboto value text.
    let (cx, cy, cw, ch) = l.chip;
    if cw > 0.0 {
        let chip_style = HudStyle {
            background: true,
            border: true,
            rounded: true,
            radius: 3.0,
            panel: crate::hud_style::DEFAULT_PANEL_ARGB,
            border_color: crate::hud_style::DEFAULT_BORDER_ARGB,
            ..style.clone()
        };
        draw_panel_styled(canvas, &chip_style, cx, cy, cw, ch, s);
        canvas.draw_text_vcenter_centered_face(
            cx + cw * 0.5,
            cy + ch * 0.5,
            row.anchor,
            chip_px,
            style.text_rgba(),
            FontFace::Value,
        );
    }
}

/// Encoded PNG bytes for a Lunar icon name (module id, or `mainmenu` / `modmenu` /
/// `settings`). `None` when the id has no bundled icon.
pub fn icon_bytes(id: &str) -> Option<&'static [u8]> {
    macro_rules! icon {
        ($path:literal) => {
            include_bytes!(concat!("../../ojbs-launch/assets/lunar-ui/icons/", $path))
        };
    }
    Some(match id {
        "watermark" | "modmenu" => icon!("mainmenu/modmenu-64x64.png"),
        "mainmenu" => icon!("mainmenu/globe-20x20.png"),
        "settings" => icon!("mainmenu/cog-20x20.png"),
        "fps" => icon!("features/fps-20x20.png"),
        "clock" => icon!("features/clock-20x20.png"),
        "cps" => icon!("features/cps-20x20.png"),
        "keystrokes" => icon!("features/keystrokes-20x20.png"),
        "coordinates" => icon!("features/coordinates-20x20.png"),
        "direction" => icon!("features/direction_hud-20x20.png"),
        "ping" => icon!("features/ping-20x20.png"),
        "armor-status" => icon!("features/armorstatus-20x20.png"),
        "potion-effects" => icon!("features/potion_effects-20x20.png"),
        "saturation" => icon!("features/saturation-20x20.png"),
        "potion-counter" => icon!("features/potion_counter-20x20.png"),
        "day-counter" => icon!("features/day_counter-20x20.png"),
        "server-address" => icon!("features/server_address-20x20.png"),
        "memory" => icon!("features/memory-20x20.png"),
        "playtime" => icon!("features/playtime-20x20.png"),
        "reach" => icon!("features/reach_display-20x20.png"),
        "scoreboard" => icon!("features/scoreboard-20x20.png"),
        "item_counter" => icon!("features/item_counter-20x20.png"),
        "tps" => icon!("features/stopwatch-20x20.png"),
        "custom-text" => icon!("features/text-20x20.png"),
        "item-tracker" => icon!("features/item_tracker-20x20.png"),
        "inventory-grid" => icon!("features/inventory_mod-20x20.png"),
        _ => return None,
    })
}

/// Decodes one icon PNG; decode failures yield `None` so a broken asset never panics
/// the overlay.
pub fn decode_icon(bytes: &[u8]) -> Option<PngImage> {
    png::decode_png(bytes, ICON_MAX_DIM).ok()
}

fn icon_cache() -> &'static HashMap<&'static str, PngImage> {
    static CACHE: OnceLock<HashMap<&'static str, PngImage>> = OnceLock::new();
    CACHE.get_or_init(|| {
        const IDS: [&str; 26] = [
            "watermark",
            "modmenu",
            "mainmenu",
            "settings",
            "fps",
            "clock",
            "cps",
            "keystrokes",
            "coordinates",
            "direction",
            "ping",
            "armor-status",
            "potion-effects",
            "saturation",
            "potion-counter",
            "day-counter",
            "server-address",
            "memory",
            "playtime",
            "reach",
            "scoreboard",
            "item_counter",
            "tps",
            "custom-text",
            "item-tracker",
            "inventory-grid",
        ];
        let mut map = HashMap::new();
        for id in IDS {
            if let Some(bytes) = icon_bytes(id) {
                if let Some(img) = decode_icon(bytes) {
                    map.insert(id, img);
                }
            }
        }
        map
    })
}

/// Decoded icon for an id, or `None` when the id has no icon or its PNG failed to decode.
pub fn icon_image(id: &str) -> Option<&'static PngImage> {
    icon_cache().get(id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hud_style::HudStyle;

    fn test_canvas() -> Canvas {
        let bytes = std::fs::read(r"C:\Windows\Fonts\consolab.ttf")
            .or_else(|_| std::fs::read(r"C:\Windows\Fonts\segoeui.ttf"))
            .expect("system font");
        Canvas::with_lunar_fonts(640, 360, &bytes).unwrap()
    }

    #[test]
    fn row_layout_orders_slots_without_overlap_and_clamps_narrow_rows() {
        let l = layout_row(0.0, 0.0, 272.0, ROW_HEIGHT, 1.0, 40.0);
        let (ix, iy, iw, ih) = l.icon;
        let (nx, _ny, nw, _nh) = l.name;
        let (px, py, pw, ph) = l.pill;
        let (cx, cy, cw, ch) = l.chip;

        assert_eq!((iw, ih), (ROW_ICON, ROW_ICON));
        assert!(iy >= 0.0 && iy + ih <= ROW_HEIGHT);
        assert_eq!(nx, ix + iw + ROW_ICON_GAP);
        assert!(nw > 0.0);
        assert!(nx + nw <= cx, "name never runs under the anchor chip");
        assert!(cx + cw <= px, "chip sits left of the pill");
        assert!(px + pw <= 272.0, "pill stays inside the row");
        assert!((px + pw - (272.0 - ROW_PAD)).abs() < 0.001, "pill right-aligned");
        assert!(py >= 0.0 && py + ph <= ROW_HEIGHT);
        assert!(cy >= 0.0 && cy + ch <= ROW_HEIGHT);
        assert_eq!((pw, ph), (PILL_W, PILL_H));
        assert_eq!((cw, ch), (40.0, CHIP_H));

        // Too narrow for every slot: widths collapse instead of inverting.
        let tight = layout_row(0.0, 0.0, 30.0, ROW_HEIGHT, 1.0, 40.0);
        assert_eq!(tight.name.2, 0.0);
        assert!(tight.chip.2 <= 40.0 && tight.chip.2 >= 0.0);
        assert!(tight.pill.2 > 0.0);

        // Scaled rows keep the same proportional ordering.
        let big = layout_row(10.0, 20.0, 544.0, ROW_HEIGHT * 2.0, 2.0, 80.0);
        assert_eq!(big.icon.2, ROW_ICON * 2.0);
        assert!(big.name.0 > big.icon.0 + big.icon.2);
        assert!(big.chip.0 > big.name.0 + big.name.2);
        assert!(big.pill.0 > big.chip.0 + big.chip.2);
    }

    #[test]
    fn icon_decode_failure_is_none_and_missing_ids_fall_back() {
        assert!(decode_icon(b"not a png").is_none());
        assert!(decode_icon(&[]).is_none());
        assert!(icon_image("not-a-real-module").is_none());
        let fps = icon_image("fps").expect("bundled fps icon decodes");
        assert_eq!((fps.width, fps.height), (20, 20));
        assert!(icon_image("settings").is_some());
        assert!(icon_image("modmenu").is_some());
        assert!(icon_image("mainmenu").is_some());
        assert!(icon_image("watermark").is_some());
    }

    #[test]
    fn drawing_a_row_paints_icon_name_pill_and_chip() {
        let mut canvas = test_canvas();
        let style = HudStyle::LUNAR_DEFAULT;
        let accent = [0x7F, 0x7F, 0xFF, 0xFF];
        let row = ElementRow {
            id: "fps",
            name: "FPS",
            enabled: true,
            anchor: "topRight",
        };
        draw_element_row(&mut canvas, &style, accent, &row, 4.0, 4.0, 260.0, ROW_HEIGHT, 1.0);
        let painted = canvas.pixels().iter().filter(|&&p| p != 0).count();
        assert!(painted > 100, "row painted {painted} pixels");

        // Unknown id still draws the placeholder + chrome.
        let mut c2 = test_canvas();
        let unknown = ElementRow { id: "nope", name: "Nope", enabled: false, anchor: "topLeft" };
        draw_element_row(&mut c2, &style, accent, &unknown, 4.0, 4.0, 260.0, ROW_HEIGHT, 1.0);
        assert!(c2.pixels().iter().any(|&p| p != 0));
    }
}
