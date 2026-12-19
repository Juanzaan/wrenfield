//! Lunar's anchor model, ported from `pvwphlfjzuztll`.
//!
//! Ten anchors, a 2 px screen-edge pad and a 30 px reach either side of the hotbar
//! centre. Origins are evaluated in unscaled GUI space; the scale pivot is
//! `origin - edgeRate * scale`, so an element grows away from the anchor edge it
//! belongs to instead of drifting.

pub use crate::hud_model::HudAnchor;

/// Screen-edge padding used by every anchor origin (`pvwphlfjzuztll.PAD = 2f`).
pub const PAD: f32 = 2.0;

/// Gap either side of the hotbar centre for the two bottom-centre anchors
/// (`pvwphlfjzuztll.BOTTOM_CENTER_REACH = 30f`).
pub const BOTTOM_CENTER_REACH: f32 = 30.0;

fn is_left_family(anchor: HudAnchor) -> bool {
    matches!(
        anchor,
        HudAnchor::TopLeft | HudAnchor::MiddleLeft | HudAnchor::BottomLeft
    )
}

fn is_center_family(anchor: HudAnchor) -> bool {
    matches!(anchor, HudAnchor::TopCenter | HudAnchor::MiddleCenter)
}

fn is_top_family(anchor: HudAnchor) -> bool {
    matches!(
        anchor,
        HudAnchor::TopLeft | HudAnchor::TopCenter | HudAnchor::TopRight
    )
}

fn is_middle_family(anchor: HudAnchor) -> bool {
    matches!(
        anchor,
        HudAnchor::MiddleLeft | HudAnchor::MiddleCenter | HudAnchor::MiddleRight
    )
}

/// Lunar `pvwphlfjzuztll#anchorOriginX`: the anchor's left edge in unscaled GUI
/// space. `screen_w` is the space the origin is evaluated in (`mouseW / scale` at
/// resolve time) and `element_w` the element's own width.
pub fn anchor_origin_x(anchor: HudAnchor, screen_w: f32, element_w: f32) -> f32 {
    match anchor {
        HudAnchor::BottomCenterLeft => screen_w / 2.0 - element_w + BOTTOM_CENTER_REACH,
        HudAnchor::BottomCenterRight => screen_w / 2.0 - BOTTOM_CENTER_REACH,
        _ if is_left_family(anchor) => PAD,
        _ if is_center_family(anchor) => screen_w / 2.0 - element_w / 2.0,
        _ => screen_w - element_w - PAD,
    }
}

/// Lunar `pvwphlfjzuztll#anchorOriginY`.
pub fn anchor_origin_y(anchor: HudAnchor, screen_h: f32, element_h: f32) -> f32 {
    if is_top_family(anchor) {
        PAD
    } else if is_middle_family(anchor) {
        screen_h / 2.0 - element_h / 2.0
    } else {
        screen_h - element_h - PAD
    }
}

/// Lunar `pvwphlfjzuztll#edgeRateX`: how far the box grows away from its anchor as
/// the scale rises.
pub fn edge_rate_x(anchor: HudAnchor, element_w: f32) -> f32 {
    match anchor {
        HudAnchor::BottomCenterLeft => BOTTOM_CENTER_REACH - element_w,
        HudAnchor::BottomCenterRight => -BOTTOM_CENTER_REACH,
        _ if is_left_family(anchor) => PAD,
        _ if is_center_family(anchor) => -element_w / 2.0,
        _ => -element_w - PAD,
    }
}

/// Lunar `pvwphlfjzuztll#edgeRateY`.
pub fn edge_rate_y(anchor: HudAnchor, element_h: f32) -> f32 {
    if is_top_family(anchor) {
        PAD
    } else if is_middle_family(anchor) {
        -element_h / 2.0
    } else {
        -element_h - PAD
    }
}

/// Lunar `scalePivotX = origin - edgeRateX * scale`.
pub fn scale_pivot_x(anchor: HudAnchor, origin: f32, element_w: f32, scale: f32) -> f32 {
    origin - edge_rate_x(anchor, element_w) * scale
}

/// Lunar `scalePivotY = origin - edgeRateY * scale`.
pub fn scale_pivot_y(anchor: HudAnchor, origin: f32, element_h: f32, scale: f32) -> f32 {
    origin - edge_rate_y(anchor, element_h) * scale
}

/// Lunar `pvwphlfjzuztll#scalePivotX/Y` as one point.
pub fn scale_pivot(
    anchor: HudAnchor,
    origin: (f32, f32),
    element_w: f32,
    element_h: f32,
    scale: f32,
) -> (f32, f32) {
    (
        scale_pivot_x(anchor, origin.0, element_w, scale),
        scale_pivot_y(anchor, origin.1, element_h, scale),
    )
}

/// Lunar `pvwphlfjzuztll#fromMouse`: closest anchor to a point by screen thirds.
/// The bottom row has no plain centre - the middle column splits into the two
/// hotbar arms at `W/3 + W/6`, and the right column is `bottomRight`.
pub fn anchor_from_mouse(mouse_x: f32, mouse_y: f32, width: f32, height: f32) -> HudAnchor {
    let column = if mouse_x < width / 3.0 {
        0
    } else if mouse_x < width * 2.0 / 3.0 {
        1
    } else {
        2
    };
    let row = if mouse_y < height / 3.0 {
        0
    } else if mouse_y < height * 2.0 / 3.0 {
        1
    } else {
        2
    };
    match (row, column) {
        // Bottom middle band: left of the hotbar centre reaches left, else right.
        (2, 1) => {
            if mouse_x < width / 3.0 + width / 6.0 {
                HudAnchor::BottomCenterLeft
            } else {
                HudAnchor::BottomCenterRight
            }
        }
        // The bottom row's right cell is the corner; there is no third centre arm.
        (2, 2) => HudAnchor::BottomRight,
        (r, c) => HudAnchor::ALL[r * 3 + c],
    }
}
