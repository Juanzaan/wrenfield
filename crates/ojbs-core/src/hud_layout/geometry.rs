//! Rectangles and the rounded-panel path.
//!
//! The rounded rectangle is Lunar's `guqxwzteavxnzn#ltyvxytqqtzvaz`: three flat
//! rectangles plus four quarter discs, each disc a four-segment `cos/sin(k * PI/8)`
//! triangle fan. Nothing here is a texture or a shader - a renderer walks the returned
//! path and emits triangles.

/// Lunar's fixed panel corner radius (`fffhzjqphggrtu#nhqgtclquvcaud` -> `4.0`).
pub const CORNER_RADIUS: f32 = 4.0;

/// Arc segments per quarter disc; `ARC_SEGMENTS + 1` points on the arc.
pub const ARC_SEGMENTS: usize = 4;

/// A screen-space rectangle in GUI units: top-left corner plus extent.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }

    pub fn right(self) -> f32 {
        self.x + self.w
    }

    pub fn bottom(self) -> f32 {
        self.y + self.h
    }

    pub fn center(self) -> (f32, f32) {
        (self.x + self.w / 2.0, self.y + self.h / 2.0)
    }

    /// An empty or inverted rectangle never draws and never merges.
    pub fn is_empty(self) -> bool {
        !(self.w > 0.0) || !(self.h > 0.0)
    }

    /// Point-in-rect with inclusive edges, matching the editor's hit boxes: a click on
    /// the right or bottom edge still selects the element.
    pub fn contains(self, x: f32, y: f32) -> bool {
        !self.is_empty()
            && x >= self.x
            && x <= self.x + self.w
            && y >= self.y
            && y <= self.y + self.h
    }

    /// Strict overlap: touching edges do not intersect. This is the merge test, so a
    /// shifted element that exactly clears an obstacle stops being an obstacle.
    pub fn intersects(self, other: Rect) -> bool {
        !self.is_empty()
            && !other.is_empty()
            && self.x < other.right()
            && self.right() > other.x
            && self.y < other.bottom()
            && self.bottom() > other.y
    }

    /// Grows the rectangle by `per_side` on every side (negative shrinks).
    pub fn inflate(self, per_side: f32) -> Rect {
        Rect {
            x: self.x - per_side,
            y: self.y - per_side,
            w: self.w + per_side * 2.0,
            h: self.h + per_side * 2.0,
        }
    }

    pub fn translated(self, dx: f32, dy: f32) -> Rect {
        Rect {
            x: self.x + dx,
            y: self.y + dy,
            ..self
        }
    }
}

/// Which sides of a rounded panel are clipped by another element.
///
/// `true` means clipped (hidden), the same sense as Lunar's `clipTop/clipBottom/
/// clipLeft/clipRight` arguments: a clipped side loses its flat strip segment and its
/// two corners emit no quarter disc.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CornerClip {
    pub top: bool,
    pub bottom: bool,
    pub left: bool,
    pub right: bool,
}

impl CornerClip {
    /// Nothing clipped - the common full-panel case.
    pub const NONE: CornerClip = CornerClip {
        top: false,
        bottom: false,
        left: false,
        right: false,
    };
}

/// One corner of the rounded path: centre, radius, quadrant sign and the five arc
/// points (`k * PI/8`, `k = 0..=4`) a triangle fan consumes.
#[derive(Debug, Clone, PartialEq)]
pub struct QuarterDisc {
    pub center: (f32, f32),
    pub radius: f32,
    /// `(sx, sy)` quadrant: `-1` sweeps toward the panel, `+1` away from it.
    pub sign: (i8, i8),
    pub points: [(f32, f32); ARC_SEGMENTS + 1],
}

/// The drawable rounded rectangle: the radius actually used, three flat rectangles
/// (top strip, middle band, bottom strip) and up to four quarter discs.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct RoundedRectPath {
    pub radius: f32,
    pub quads: [Rect; 3],
    pub corners: Vec<QuarterDisc>,
}

/// Lunar `sbhnshmszcvkzy`: the corner radius cannot exceed the panel, and a clipped
/// side suppresses corners so a lone surviving corner may use the full extent of the
/// axis it grows along (`w` or `h`) instead of half of it.
pub fn clamped_corner_radius(radius: f32, w: f32, h: f32, clip: CornerClip) -> f32 {
    if !(radius > 0.0) || !(w > 0.0) || !(h > 0.0) {
        return 0.0;
    }
    // A corner exists only when both of its sides are unclipped.
    let has_top = !clip.top && (!clip.left || !clip.right);
    let has_bottom = !clip.bottom && (!clip.left || !clip.right);
    let has_left = !clip.left && (!clip.top || !clip.bottom);
    let has_right = !clip.right && (!clip.top || !clip.bottom);
    let w_limit = if has_left && has_right { w / 2.0 } else { w };
    let h_limit = if has_top && has_bottom { h / 2.0 } else { h };
    radius.min(w_limit).min(h_limit)
}

/// Builds the exact Lunar rounded-rect path for `rect` at `radius`, honouring the
/// occlusion clip flags. Radius `0` (or an empty rect) yields one plain quad and no
/// corner discs.
pub fn rounded_rect_path(rect: Rect, radius: f32, clip: CornerClip) -> RoundedRectPath {
    if rect.is_empty() {
        return RoundedRectPath::default();
    }
    let r = clamped_corner_radius(radius, rect.w, rect.h, clip);
    if r <= 0.0 {
        return RoundedRectPath {
            radius: 0.0,
            quads: [rect, Rect::default(), Rect::default()],
            corners: Vec::new(),
        };
    }
    let top = if clip.top { r } else { 0.0 };
    let bottom = if clip.bottom { r } else { 0.0 };
    let left = if clip.left { r } else { 0.0 };
    let right = if clip.right { r } else { 0.0 };

    let quads = [
        Rect::new(rect.x + left, rect.y, rect.w - left - right, top),
        Rect::new(rect.x, rect.y + top, rect.w, rect.h - top - bottom),
        Rect::new(
            rect.x + left,
            rect.y + rect.h - bottom,
            rect.w - left - right,
            bottom,
        ),
    ];

    let mut corners = Vec::with_capacity(4);
    if !clip.top && !clip.left {
        corners.push(quarter_disc(rect.x + r, rect.y + r, r, -1, -1));
    }
    if !clip.top && !clip.right {
        corners.push(quarter_disc(rect.x + rect.w - r, rect.y + r, r, 1, -1));
    }
    if !clip.bottom && !clip.right {
        corners.push(quarter_disc(
            rect.x + rect.w - r,
            rect.y + rect.h - r,
            r,
            1,
            1,
        ));
    }
    if !clip.bottom && !clip.left {
        corners.push(quarter_disc(rect.x + r, rect.y + rect.h - r, r, -1, 1));
    }

    RoundedRectPath {
        radius: r,
        quads,
        corners,
    }
}

/// One quarter disc: the fan centre plus `ARC_SEGMENTS + 1` arc points.
pub fn quarter_disc(cx: f32, cy: f32, r: f32, sx: i8, sy: i8) -> QuarterDisc {
    let mut points = [(0.0, 0.0); ARC_SEGMENTS + 1];
    for (k, point) in points.iter_mut().enumerate() {
        let angle = k as f32 * std::f32::consts::PI / (ARC_SEGMENTS as f32 * 2.0);
        *point = (cx + sx as f32 * r * angle.cos(), cy + sy as f32 * r * angle.sin());
    }
    QuarterDisc {
        center: (cx, cy),
        radius: r,
        sign: (sx, sy),
        points,
    }
}
