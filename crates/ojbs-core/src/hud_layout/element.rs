//! Element layout resolution: `fffhzjqphggrtu#getScale`, `#ojndarfwxeirsw` and the
//! typed text renderer's baseline and panel padding.
//!
//! Two coordinate spaces appear here and the names are used consistently:
//!
//! - **HUD space** - the unscaled coordinate system the anchor origin is evaluated
//!   in. Lunar's draw hook pushes `matrix.scale(scale, scale, 1)` and then draws at
//!   `resolveX/Y` inside it.
//! - **GUI space** - what actually lands on the GUI-scaled overlay:
//!   `element_position * scale`. Offsets (`dx`/`dy`) are stored in GUI units, so
//!   `screen_x = anchor_origin_x * scale + dx`.

use super::anchor::{
    anchor_origin_x, anchor_origin_y, scale_pivot, HudAnchor, PAD,
};
use super::geometry::{rounded_rect_path, CornerClip, Rect, RoundedRectPath, CORNER_RADIUS};

/// Lunar background padding: `+8` to width and height, i.e. 4 px on each side
/// (`zrdnggrxntpeoa#lleziywcicyqgt`).
pub const BACKGROUND_PADDING: f32 = 8.0;

/// Text inset from a panel edge when a background is drawn (`#gduiknfezfdzci`).
pub const TEXT_INSET: f32 = 4.0;

/// Minecraft bitmap font row height, the `lineH` of the baseline formula.
pub const FONT_HEIGHT: f32 = 9.0;

/// Lunar's default panel border thickness (`TypedHudRenderer.java:258-263`).
pub const BORDER_THICKNESS: f32 = 0.5;

/// Lowest element scale the resolver accepts after the GUI division. Lunar's
/// option range is 0.25..5.0; this floor only stops a corrupt config producing
/// infinities in the anchor division.
pub const SCALE_FLOOR: f32 = 0.001;

/// One HUD element's layout inputs: `fffhzjqphggrtu` fields plus the panel style
/// the typed text renderer owns.
#[derive(Debug, Clone, PartialEq)]
pub struct HudElementSpec {
    /// Module id, e.g. `FPS` or `potion-effects`.
    pub id: String,
    /// Persisted anchor (`topLeft` ... `bottomRight`).
    pub anchor: HudAnchor,
    /// Stored offset in GUI units, applied at `1/scale` after the origin.
    pub dx: f32,
    /// Stored offset in GUI units, applied at `1/scale` after the origin.
    pub dy: f32,
    /// Per-element scale option (Lunar range 0.25..5.0, default 1.0).
    pub scale: f32,
    /// Element width in HUD units (the content box the panel wraps).
    pub width: f32,
    /// Element height in HUD units.
    pub height: f32,
    /// Whether the panel fill is drawn.
    pub background: bool,
    /// Whether the panel border is drawn.
    pub border: bool,
    /// Border thickness when `border` is on.
    pub border_thickness: f32,
    /// Background padding added around the element (`8` = 4 per side). Set to 0
    /// when `width`/`height` already include the panel padding.
    pub padding: f32,
    /// Text inset from the panel edge when `background` is on.
    pub text_inset: f32,
}

impl Default for HudElementSpec {
    fn default() -> Self {
        Self {
            id: String::new(),
            anchor: HudAnchor::TopLeft,
            dx: 0.0,
            dy: 0.0,
            scale: 1.0,
            width: 0.0,
            height: 0.0,
            background: true,
            border: false,
            border_thickness: BORDER_THICKNESS,
            padding: BACKGROUND_PADDING,
            text_inset: TEXT_INSET,
        }
    }
}

impl HudElementSpec {
    pub fn new(id: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            ..Self::default()
        }
    }

    pub fn with_anchor(mut self, anchor: HudAnchor) -> Self {
        self.anchor = anchor;
        self
    }

    pub fn with_offset(mut self, dx: f32, dy: f32) -> Self {
        self.dx = dx;
        self.dy = dy;
        self
    }

    pub fn with_scale(mut self, scale: f32) -> Self {
        self.scale = scale;
        self
    }

    pub fn with_size(mut self, width: f32, height: f32) -> Self {
        self.width = width;
        self.height = height;
        self
    }

    pub fn with_background(mut self, background: bool) -> Self {
        self.background = background;
        self
    }

    pub fn with_border(mut self, border: bool) -> Self {
        self.border = border;
        self
    }

    /// The element's panel rectangle in GUI space: the resolved rect grown by
    /// `padding / 2` per side. Lunar's default `8` gives the +8 chip.
    pub fn panel_rect(&self, layout: &ElementLayout) -> Rect {
        layout.rect.inflate(self.padding / 2.0)
    }

    /// The element's panel path with Lunar's fixed 4 px radius.
    pub fn panel_path(&self, layout: &ElementLayout, clip: CornerClip) -> RoundedRectPath {
        rounded_rect_path(self.panel_rect(layout), CORNER_RADIUS, clip)
    }
}

/// The screen and scales one layout pass runs against.
///
/// `gui_scale` is Minecraft's GUI scale (`ScaledResolution#getScaleFactor`),
/// `hud_scale` is the global HUD scale multiplier (1.0 keeps Lunar's literal
/// `option / guiScale`), and `screen_w`/`screen_h` are in GUI units.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HudLayoutConfig {
    pub gui_scale: f32,
    pub hud_scale: f32,
    pub screen_w: f32,
    pub screen_h: f32,
}

impl Default for HudLayoutConfig {
    fn default() -> Self {
        Self {
            gui_scale: 2.0,
            hud_scale: 1.0,
            screen_w: 854.0,
            screen_h: 480.0,
        }
    }
}

impl HudLayoutConfig {
    pub const fn new(gui_scale: f32, hud_scale: f32, screen_w: f32, screen_h: f32) -> Self {
        Self {
            gui_scale,
            hud_scale,
            screen_w,
            screen_h,
        }
    }

    /// A non-finite or non-positive scale falls back to 1 so the division below
    /// can never produce NaN or infinity.
    pub fn gui_scale(self) -> f32 {
        sanitize_positive(self.gui_scale, 1.0)
    }

    /// A non-finite or non-positive scale falls back to 1.
    pub fn hud_scale(self) -> f32 {
        sanitize_positive(self.hud_scale, 1.0)
    }

    pub fn screen(self) -> (f32, f32) {
        (
            sanitize_extent(self.screen_w),
            sanitize_extent(self.screen_h),
        )
    }
}

/// One element resolved for a frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ElementLayout {
    /// Element scale in HUD space (`option / guiScale`, times the HUD multiplier).
    pub scale: f32,
    /// Anchor origin in HUD space (`anchorOriginX/Y`, evaluated at screen/scale).
    pub origin: (f32, f32),
    /// `origin - edgeRate * scale`, the editor's scale-handle pivot.
    pub pivot: (f32, f32),
    /// `origin + offset / scale` - Lunar's `resolveX/Y`.
    pub element_x: f32,
    pub element_y: f32,
    /// Element width/height in HUD units.
    pub width: f32,
    pub height: f32,
    /// `element * scale`: the rectangle in GUI space.
    pub rect: Rect,
}

impl ElementLayout {
    /// Lunar single-line baseline in HUD space:
    /// `y + h / 1.88 - lineHeight / 2 + 0.5`. The 1.88 divisor is deliberate.
    pub fn text_baseline(&self, line_height: f32) -> f32 {
        text_baseline_y(self.element_y, self.height, line_height)
    }

    /// The same baseline converted to GUI space.
    pub fn text_baseline_screen(&self, line_height: f32) -> f32 {
        self.text_baseline(line_height) * self.scale
    }

    /// Panel rectangle in GUI space with this element's padding.
    pub fn panel(&self, padding: f32) -> Rect {
        panel_rect(self.rect, padding)
    }
}

/// Lunar `fffhzjqphggrtu#getScale`: `option / guiScale`, multiplied by the global
/// HUD scale. With `hud_scale == 1` this is exactly the documented formula.
pub fn resolved_scale(spec: &HudElementSpec, cfg: &HudLayoutConfig) -> f32 {
    let option = sanitize_positive(spec.scale, 1.0);
    let scale = option * cfg.hud_scale() / cfg.gui_scale();
    scale.max(SCALE_FLOOR)
}

/// The `useMinecraftGUIScale` branch of `getScale`: ignore the element option and
/// use `1 / guiScale` (still multiplied by the global HUD scale).
pub fn minecraft_gui_resolved_scale(cfg: &HudLayoutConfig) -> f32 {
    (cfg.hud_scale() / cfg.gui_scale()).max(SCALE_FLOOR)
}

/// Resolves one element exactly like Lunar's `#weuzcolpbkacmn` pre-draw hook:
/// scale, anchor origin in unscaled space, pivot, and the `origin + offset/scale`
/// position, then the GUI-space rectangle.
pub fn resolve_element(spec: &HudElementSpec, cfg: &HudLayoutConfig) -> ElementLayout {
    let scale = resolved_scale(spec, cfg);
    let width = sanitize_extent(spec.width);
    let height = sanitize_extent(spec.height);
    let (screen_w, screen_h) = cfg.screen();
    let origin = (
        anchor_origin_x(spec.anchor, screen_w / scale, width),
        anchor_origin_y(spec.anchor, screen_h / scale, height),
    );
    let pivot = scale_pivot(spec.anchor, origin, width, height, scale);
    let element_x = origin.0 + finite_or(spec.dx, 0.0) / scale;
    let element_y = origin.1 + finite_or(spec.dy, 0.0) / scale;
    ElementLayout {
        scale,
        origin,
        pivot,
        element_x,
        element_y,
        width,
        height,
        rect: Rect::new(element_x * scale, element_y * scale, width * scale, height * scale),
    }
}

/// Lunar single-line vertical baseline: `y + h / 1.88 - lineH / 2 + 0.5`.
pub fn text_baseline_y(y: f32, height: f32, line_height: f32) -> f32 {
    y + height / 1.88 - line_height / 2.0 + 0.5
}

/// Panel rectangle: the element rect grown by `padding / 2` on every side, so the
/// default padding of 8 is Lunar's +8 width and height (4 per side).
pub fn panel_rect(rect: Rect, padding: f32) -> Rect {
    let padding = if padding.is_finite() { padding } else { 0.0 };
    rect.inflate(padding / 2.0)
}

/// Text alignment inside an element (`TypedHudRenderer` LEFT/CENTER/RIGHT).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TextAlign {
    #[default]
    Left,
    Center,
    Right,
}

/// Lunar `#gduiknfezfdzci`: left/right align inset by `text_inset` when a
/// background is drawn; centre is always centred on the element.
pub fn text_x(
    align: TextAlign,
    x: f32,
    width: f32,
    text_width: f32,
    background: bool,
    text_inset: f32,
) -> f32 {
    let inset = if background { text_inset } else { 0.0 };
    match align {
        TextAlign::Left => x + inset,
        TextAlign::Center => x + width / 2.0 - text_width / 2.0,
        TextAlign::Right => x + width - inset - text_width,
    }
}

/// Anchor origin of a zero-offset element with no extent, the point a fresh
/// element starts from.
pub fn anchor_point(anchor: HudAnchor, screen_w: f32, screen_h: f32) -> (f32, f32) {
    (
        anchor_origin_x(anchor, screen_w, 0.0),
        anchor_origin_y(anchor, screen_h, 0.0),
    )
}

/// `true` when the anchor sits on the left edge family.
pub fn faces_left(anchor: HudAnchor) -> bool {
    matches!(
        anchor,
        HudAnchor::TopLeft | HudAnchor::MiddleLeft | HudAnchor::BottomLeft
    )
}

/// `true` when the anchor sits on the right edge family.
pub fn faces_right(anchor: HudAnchor) -> bool {
    matches!(
        anchor,
        HudAnchor::TopRight | HudAnchor::MiddleRight | HudAnchor::BottomRight
    )
}

/// `true` for every anchor in the bottom row, including the two hotbar arms.
pub fn is_bottom_family(anchor: HudAnchor) -> bool {
    matches!(
        anchor,
        HudAnchor::BottomLeft
            | HudAnchor::BottomCenterLeft
            | HudAnchor::BottomCenterRight
            | HudAnchor::BottomRight
    )
}

/// `true` for the two hotbar-adjacent anchors.
pub fn is_bottom_center(anchor: HudAnchor) -> bool {
    matches!(
        anchor,
        HudAnchor::BottomCenterLeft | HudAnchor::BottomCenterRight
    )
}

fn finite_or(value: f32, fallback: f32) -> f32 {
    if value.is_finite() {
        value
    } else {
        fallback
    }
}

fn sanitize_positive(value: f32, fallback: f32) -> f32 {
    let value = finite_or(value, fallback);
    if value > 0.0 {
        value
    } else {
        fallback
    }
}

fn sanitize_extent(value: f32) -> f32 {
    finite_or(value, 0.0).max(0.0)
}

/// Lunar's default screen pad, re-exported for callers that resolve by hand.
pub const SCREEN_PAD: f32 = PAD;
