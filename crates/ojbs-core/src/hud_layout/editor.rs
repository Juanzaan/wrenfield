//! Editor geometry helpers: hit testing, snapping and on-screen clamping.
//!
//! Constants are Lunar's verified editor numbers (`research/56` §4.1):
//! 5 px snap to centres, 2 px snap to edges, 2 px equal-gap touch, 2 px on-screen
//! clamp, 3 px drag threshold.

use super::anchor::{anchor_from_mouse, anchor_origin_x, anchor_origin_y, HudAnchor};
use super::geometry::Rect;

/// Snap threshold for centre lines (`ctpdwazjnnpmmb = 5.0F`).
pub const SNAP_CENTER: f32 = 5.0;

/// Snap threshold for edges (`cqzyzkrkrfqhtb = 2.0F`).
pub const SNAP_EDGE: f32 = 2.0;

/// Gap used by equal-gap snapping: edges align with a 2 px gap.
pub const EQUAL_GAP: f32 = 2.0;

/// On-screen padding kept by the editor clamp (`tzotrcnkzlbgzo`).
pub const CLAMP_PAD: f32 = 2.0;

/// Pointer travel before a press becomes a drag (`gveybclacwdymy = 3.0`).
pub const DRAG_THRESHOLD: f32 = 3.0;

/// One element's GUI-space box, keyed by id.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ElementRect {
    pub id: String,
    pub rect: Rect,
}

impl ElementRect {
    pub fn new(id: impl Into<String>, rect: Rect) -> Self {
        Self {
            id: id.into(),
            rect,
        }
    }
}

/// Topmost box under the cursor, grown by `pad` for easier grabbing.
///
/// The HUD draws in registry order, so the last recorded box is on top; hit
/// testing walks the list backwards (reverse z order) and returns the first hit.
/// Edges count as inside and zero-size boxes never hit.
pub fn hit_test(bounds: &[ElementRect], x: f32, y: f32, pad: f32) -> Option<usize> {
    let pad = if pad.is_finite() { pad.max(0.0) } else { 0.0 };
    bounds.iter().enumerate().rev().find_map(|(i, b)| {
        let hit = if pad == 0.0 {
            b.rect.contains(x, y)
        } else {
            !b.rect.is_empty()
                && x >= b.rect.x - pad
                && x <= b.rect.x + b.rect.w + pad
                && y >= b.rect.y - pad
                && y <= b.rect.y + b.rect.h + pad
        };
        hit.then_some(i)
    })
}

/// Axis selector for [`snap_axis`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Axis {
    Horizontal,
    Vertical,
}

/// Result of a two-axis snap: the adjustment to add to the dragged position and
/// the guide lines to draw (`None` when that axis did not snap).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Snap {
    pub adjust_x: f32,
    pub adjust_y: f32,
    pub guide_x: Option<f32>,
    pub guide_y: Option<f32>,
}

/// Snaps one axis of a dragged box.
///
/// Candidates, with the tolerance each uses:
///
/// - screen centre lines - 5 px (centre);
/// - every anchor origin and its centre - 5 px when the matched features are
///   centres, 2 px otherwise;
/// - every other element's edges and centre - same rule;
/// - equal gaps: an edge aligning `EQUAL_GAP` away from another element's edge -
///   2 px.
///
/// `others` are `(start, extent)` pairs on the same axis. The adjustment is
/// applied only on commit; callers draw the guide while dragging.
pub fn snap_axis(
    axis: Axis,
    pos: f32,
    size: f32,
    canvas_w: f32,
    canvas_h: f32,
    others: &[(f32, f32)],
) -> (f32, Option<f32>) {
    let mut best_adjust = 0.0f32;
    let mut best_dist = f32::MAX;
    let mut best_guide: Option<f32> = None;

    let mut consider = |target: f32, target_center: bool, mine_offset: f32, mine_center: bool| {
        let mine = pos + mine_offset;
        let d = (mine - target).abs();
        let limit = if target_center || mine_center {
            SNAP_CENTER
        } else {
            SNAP_EDGE
        };
        if d <= limit && d + 0.01 < best_dist {
            best_dist = d;
            best_adjust = target - mine;
            best_guide = Some(target);
        }
    };

    let canvas = if axis == Axis::Horizontal {
        canvas_w
    } else {
        canvas_h
    };
    let (canvas_w, canvas_h) = (
        if canvas_w.is_finite() { canvas_w } else { 0.0 },
        if canvas_h.is_finite() { canvas_h } else { 0.0 },
    );

    // Screen centre: both edges and the centre line itself.
    consider(canvas * 0.5, true, 0.0, false);
    consider(canvas * 0.5, true, size, false);
    consider(canvas * 0.5, true, size * 0.5, true);

    // All ten anchors: origin as an edge target, origin + half as a centre target.
    for anchor in HudAnchor::ALL {
        let origin = match axis {
            Axis::Horizontal => anchor_origin_x(anchor, canvas_w, size),
            Axis::Vertical => anchor_origin_y(anchor, canvas_h, size),
        };
        consider(origin, false, 0.0, false);
        consider(origin, false, size, false);
        consider(origin + size * 0.5, true, size * 0.5, true);
    }

    // Other elements: edges, centres, and equal-gap candidates.
    for &(start, extent) in others {
        let end = start + extent;
        consider(start, false, 0.0, false);
        consider(start, false, size, false);
        consider(end, false, 0.0, false);
        consider(end, false, size, false);
        consider(start + extent * 0.5, true, size * 0.5, true);
        // Equal gap: my right edge sits EQUAL_GAP left of their left edge, or my
        // left edge sits EQUAL_GAP right of their right edge.
        consider(start - EQUAL_GAP, false, size, false);
        consider(end + EQUAL_GAP, false, 0.0, false);
    }

    (best_adjust, best_guide)
}

/// Two-axis snap for a dragged box against every other element.
///
/// `self_id` is skipped in `others`; ids are compared exactly.
pub fn snap_rect(
    rect: Rect,
    canvas_w: f32,
    canvas_h: f32,
    others: &[ElementRect],
    self_id: &str,
) -> Snap {
    let x_others: Vec<(f32, f32)> = others
        .iter()
        .filter(|o| o.id != self_id)
        .map(|o| (o.rect.x, o.rect.w))
        .collect();
    let y_others: Vec<(f32, f32)> = others
        .iter()
        .filter(|o| o.id != self_id)
        .map(|o| (o.rect.y, o.rect.h))
        .collect();
    let (adjust_x, guide_x) = snap_axis(Axis::Horizontal, rect.x, rect.w, canvas_w, canvas_h, &x_others);
    let (adjust_y, guide_y) = snap_axis(Axis::Vertical, rect.y, rect.h, canvas_w, canvas_h, &y_others);
    Snap {
        adjust_x,
        adjust_y,
        guide_x,
        guide_y,
    }
}

/// Applies a snap adjustment to a rectangle.
pub fn apply_snap(rect: Rect, snap: Snap) -> Rect {
    rect.translated(snap.adjust_x, snap.adjust_y)
}

/// Pins a rectangle inside the screen with Lunar's 2 px margin
/// (`ifirnvugklvfem#tzotrcnkzlbgzo`).
///
/// An element wider or taller than the screen cannot honour the far margin, so
/// it pins to the near margin instead of inverting the range. Non-finite values
/// are sanitized rather than propagated.
pub fn clamp_to_screen(rect: Rect, screen_w: f32, screen_h: f32) -> Rect {
    clamp_to_screen_with_pad(rect, screen_w, screen_h, CLAMP_PAD)
}

/// [`clamp_to_screen`] with an explicit margin.
pub fn clamp_to_screen_with_pad(rect: Rect, screen_w: f32, screen_h: f32, pad: f32) -> Rect {
    let pad = if pad.is_finite() { pad.max(0.0) } else { 0.0 };
    let w = sanitize_extent(rect.w);
    let h = sanitize_extent(rect.h);
    let screen_w = sanitize_extent(screen_w);
    let screen_h = sanitize_extent(screen_h);
    let max_x = (screen_w - w - pad).max(pad);
    let max_y = (screen_h - h - pad).max(pad);
    Rect {
        x: finite_or(rect.x, 0.0).clamp(pad, max_x),
        y: finite_or(rect.y, 0.0).clamp(pad, max_y),
        w,
        h,
    }
}

/// Nearest anchor for a point, Lunar `pvwphlfjzuztll#fromMouse`.
pub fn closest_anchor(mouse_x: f32, mouse_y: f32, width: f32, height: f32) -> HudAnchor {
    anchor_from_mouse(mouse_x, mouse_y, width, height)
}

/// Whether pointer travel has passed the 3 px drag threshold. Either axis
/// crossing is enough, matching the editor's `abs(dx) < t && abs(dy) < t` gate.
pub fn passes_drag_threshold(dx: f32, dy: f32) -> bool {
    dx.abs().max(dy.abs()) >= DRAG_THRESHOLD
}

fn finite_or(value: f32, fallback: f32) -> f32 {
    if value.is_finite() {
        value
    } else {
        fallback
    }
}

fn sanitize_extent(value: f32) -> f32 {
    finite_or(value, 0.0).max(0.0)
}
