//! Lunar-exact HUD layout resolution.
//!
//! A pure-geometry port of Lunar Client's HUD framework (`pvwphlfjzuztll`,
//! `fffhzjqphggrtu`, `zrdnggrxntpeoa`, `guqxwzteavxnzn`) and of our helper's
//! vanilla-footprint merge pass. Every number is from `research/56`, `research/82`,
//! `research/115` and `research/117`; the Java twin is
//! `java/ojbs-helper/src/OjbsHelper.java`.
//!
//! The module is split by concern:
//!
//! - [`anchor`] - ten anchors, origins, edge rates, scale pivots, mouse-to-anchor.
//! - [`element`] - element spec, screen config, scale resolution, baseline, panel.
//! - [`geometry`] - rectangles and the rounded-panel path.
//! - [`merge`] - the sixteen vanilla footprints and the MOVE/HIDE/OVERLAY pass.
//! - [`editor`] - hit testing, snapping and on-screen clamping.
//!
//! Nothing here renders, reads files or touches a game: a caller resolves the
//! layout and hands the result to its canvas.

pub mod anchor;
pub mod editor;
pub mod element;
pub mod geometry;
pub mod merge;

#[cfg(test)]
mod tests;

pub use anchor::{
    anchor_from_mouse, anchor_origin_x, anchor_origin_y, edge_rate_x, edge_rate_y, scale_pivot,
    scale_pivot_x, scale_pivot_y, HudAnchor, BOTTOM_CENTER_REACH, PAD,
};
pub use editor::{
    apply_snap, clamp_to_screen, clamp_to_screen_with_pad, closest_anchor, hit_test,
    passes_drag_threshold, snap_axis, snap_rect, Axis, ElementRect, Snap, CLAMP_PAD, DRAG_THRESHOLD,
    EQUAL_GAP, SNAP_CENTER, SNAP_EDGE,
};
pub use element::{
    anchor_point, faces_left, faces_right, is_bottom_center, is_bottom_family,
    minecraft_gui_resolved_scale, panel_rect, resolve_element, resolved_scale, text_baseline_y,
    text_x, ElementLayout, HudElementSpec, HudLayoutConfig, TextAlign, BACKGROUND_PADDING,
    BORDER_THICKNESS, FONT_HEIGHT, SCALE_FLOOR, TEXT_INSET,
};
pub use geometry::{
    clamped_corner_radius, quarter_disc, rounded_rect_path, CornerClip, QuarterDisc, Rect,
    RoundedRectPath, ARC_SEGMENTS, CORNER_RADIUS,
};
pub use merge::{
    apply_shift, merge_hud, merge_hud_with, resolve_and_merge, ElementMerge, MergeElement,
    MergeMode, MergeSnapshot, MergedFootprint, VanillaFootprint, VanillaHudId, MERGE_MAX_PASSES,
};
