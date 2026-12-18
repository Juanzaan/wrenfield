//! Lunar-compatible HUD layout model.
//!
//! Mirrors the positioning model reverse engineered from Lunar Client 1.8.9 in
//! `research/21-lunar-mod-framework-re.md` §3: ten anchors persisted by lower-camel id,
//! a 2 px screen-edge pad, the 30 px bottom-centre reach, origin + offset resolution,
//! a scale pivot that keeps an element pinned to the anchor edge it belongs to,
//! `panelIndex` stacking order and the editor's 2 px drag-back clamp.
//!
//! This module is pure geometry. It knows nothing about rendering, input or config
//! files: a caller resolves a [`HudElement`] with [`resolve`] and hands the result to
//! its canvas. Anchor maths, constants and scale pivots match Lunar's
//! `pvwphlfjzuztll` bytecode; the element fields match `fffhzjqphggrtu` and
//! `fxusgpcgbaixqy`.

use std::fmt;
use std::ops::RangeInclusive;

use serde::{Deserialize, Serialize};

/// Screen-edge padding used by every anchor origin (`pvwphlfjzuztll.PAD = 2f`).
pub const PAD_DEFAULT: f32 = 2.0;

/// Gap either side of the hotbar centre for the two bottom-centre anchors
/// (`pvwphlfjzuztll.BOTTOM_CENTER_REACH = 30f`).
pub const BOTTOM_CENTER_REACH: f32 = 30.0;

/// Lowest HUD element scale the model accepts (matches the editor's `scaleMin`).
pub const SCALE_MIN: f32 = 0.25;

/// Highest HUD element scale the model accepts (matches the editor's `scaleMax`).
pub const SCALE_MAX: f32 = 5.0;

/// Largest absolute offset stored per axis. Anything beyond this is a corrupt
/// config value, not a layout.
pub const OFFSET_LIMIT: f32 = 1_000_000.0;

/// Padding kept between an element and the screen edge when the editor drags it back
/// (`ifirnvugklvfem#tzotrcnkzlbgzo`).
pub const EDITOR_CLAMP_PAD: f32 = 2.0;

/// Distance below which two anchor origins count as equally near during migration.
/// Distances are squared pixels computed in `f64`, so an exact tie is a true zero.
const ANCHOR_TIE_EPSILON: f64 = 1e-6;

/// Lunar's ten HUD anchors (`pvwphlfjzuztll`), persisted by their lower-camel ids.
///
/// Serde uses the ids Lunar writes into `mods/<ID>.json` (`"position": "topLeft"`).
/// [`HudAnchor::from_lunar_name`] is the loose parser: it also accepts the JVM constant
/// spellings (`TOP_LEFT`), separator variants (`middle_left`, `middle-left`) and the
/// short bottom-centre names (`BOTTOM_CENTER_L`).
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, Default,
)]
#[serde(rename_all = "camelCase")]
pub enum HudAnchor {
    #[default]
    TopLeft,
    TopCenter,
    TopRight,
    MiddleLeft,
    MiddleCenter,
    MiddleRight,
    BottomLeft,
    BottomCenterLeft,
    BottomCenterRight,
    BottomRight,
}

impl HudAnchor {
    /// Every anchor in Lunar's declaration order.
    pub const ALL: [HudAnchor; 10] = [
        HudAnchor::TopLeft,
        HudAnchor::TopCenter,
        HudAnchor::TopRight,
        HudAnchor::MiddleLeft,
        HudAnchor::MiddleCenter,
        HudAnchor::MiddleRight,
        HudAnchor::BottomLeft,
        HudAnchor::BottomCenterLeft,
        HudAnchor::BottomCenterRight,
        HudAnchor::BottomRight,
    ];

    /// Parses a Lunar anchor id or JVM enum spelling. Case-insensitive, and `_`, `-`
    /// and spaces are ignored: `"topLeft"`, `"top_left"`, `"TOP-LEFT"` and `"topleft"`
    /// are the same anchor. Returns `None` for anything that is not one of the ten.
    pub fn from_lunar_name(name: &str) -> Option<Self> {
        let key: String = name
            .chars()
            .filter(|c| c.is_ascii_alphanumeric())
            .map(|c| c.to_ascii_lowercase())
            .collect();
        Some(match key.as_str() {
            "topleft" => Self::TopLeft,
            "topcenter" => Self::TopCenter,
            "topright" => Self::TopRight,
            "middleleft" => Self::MiddleLeft,
            "middlecenter" => Self::MiddleCenter,
            "middleright" => Self::MiddleRight,
            "bottomleft" => Self::BottomLeft,
            "bottomcenterleft" | "bottomcenterl" => Self::BottomCenterLeft,
            "bottomcenterright" | "bottomcenterr" => Self::BottomCenterRight,
            "bottomright" => Self::BottomRight,
            _ => return None,
        })
    }

    /// The lower-camel id Lunar persists (`pvwphlfjzuztll#id`).
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::TopLeft => "topLeft",
            Self::TopCenter => "topCenter",
            Self::TopRight => "topRight",
            Self::MiddleLeft => "middleLeft",
            Self::MiddleCenter => "middleCenter",
            Self::MiddleRight => "middleRight",
            Self::BottomLeft => "bottomLeft",
            Self::BottomCenterLeft => "bottomCenterLeft",
            Self::BottomCenterRight => "bottomCenterRight",
            Self::BottomRight => "bottomRight",
        }
    }
}

impl fmt::Display for HudAnchor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// One HUD element's persisted layout, the shape of a Lunar `mods/<ID>.json` entry
/// (`fffhzjqphggrtu`): anchor id, offset from the anchor origin, per-element scale and
/// `panelIndex` stacking order (0 = unset).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HudElement {
    pub id: String,
    pub anchor: HudAnchor,
    pub x: f32,
    pub y: f32,
    pub scale: f32,
    pub panel_index: i32,
}

impl Default for HudElement {
    fn default() -> Self {
        Self {
            id: String::new(),
            anchor: HudAnchor::TopLeft,
            x: 0.0,
            y: 0.0,
            scale: 1.0,
            panel_index: 0,
        }
    }
}

impl HudElement {
    /// Returns a copy with every value forced into the range the renderer can trust:
    /// non-finite offsets become 0 and clamp to ±[`OFFSET_LIMIT`]; scale is clamped into
    /// `scale_range` intersected with [`SCALE_MIN`]..=[`SCALE_MAX`], and a non-finite
    /// scale becomes 1.0 before clamping. An inverted or non-intersecting range falls
    /// back to the full supported range. `id`, `anchor` and `panel_index` pass through
    /// untouched.
    pub fn normalized(&self, scale_range: RangeInclusive<f32>) -> Self {
        let (scale_min, scale_max) = normalize_scale_range(scale_range);
        let scale = finite_or(self.scale, 1.0).clamp(scale_min, scale_max);
        Self {
            id: self.id.clone(),
            anchor: self.anchor,
            x: clamp_offset(self.x),
            y: clamp_offset(self.y),
            scale,
            panel_index: self.panel_index,
        }
    }
}

/// Resolves the top-left corner of a `w` x `h` element for `anchor`, then adds the
/// element's own `x`/`y` offset, like Lunar's
/// `anchorOriginX(anchor, screenW, elementW) + x` (`pvwphlfjzuztll`,
/// `fffhzjqphggrtu#ojndarfwxeirsw`).
///
/// Origins, with `W`/`H` the screen size and `pad` the screen-edge padding:
///
/// ```text
/// x: left           -> pad                    (topLeft, middleLeft, bottomLeft)
///    centre         -> W/2 - w/2              (topCenter, middleCenter)
///    right          -> W - w - pad            (topRight, middleRight, bottomRight)
///    bottomCentreL  -> W/2 - w + REACH        (bottomCenterLeft)
///    bottomCentreR  -> W/2 - REACH            (bottomCenterRight)
/// y: top            -> pad                    (topLeft, topCenter, topRight)
///    middle         -> H/2 - h/2              (middleLeft, middleCenter, middleRight)
///    bottom         -> H - h - pad            (bottomLeft, bottomCenterLeft,
///                                             bottomCenterRight, bottomRight)
///
/// result = (origin_x + x, origin_y + y)
/// ```
///
/// `bottomCenterLeft` carries Lunar's RIGHT horizontal alignment and
/// `bottomCenterRight` its LEFT alignment; both are bottom-aligned vertically. Offsets
/// are applied after the origin in unscaled GUI units: a caller working in screen pixels
/// divides its offset by the element scale first, matching Lunar's
/// `anchorOriginX(anchor, screenW / scale, width) + x / scale`.
#[allow(clippy::too_many_arguments)]
pub fn resolve(
    anchor: HudAnchor,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    screen_w: f32,
    screen_h: f32,
    pad: f32,
) -> (f32, f32) {
    let origin_x = match anchor {
        HudAnchor::TopLeft | HudAnchor::MiddleLeft | HudAnchor::BottomLeft => pad,
        HudAnchor::TopCenter | HudAnchor::MiddleCenter => screen_w / 2.0 - w / 2.0,
        HudAnchor::TopRight | HudAnchor::MiddleRight | HudAnchor::BottomRight => {
            screen_w - w - pad
        }
        HudAnchor::BottomCenterLeft => screen_w / 2.0 - w + BOTTOM_CENTER_REACH,
        HudAnchor::BottomCenterRight => screen_w / 2.0 - BOTTOM_CENTER_REACH,
    };
    let origin_y = match anchor {
        HudAnchor::TopLeft | HudAnchor::TopCenter | HudAnchor::TopRight => pad,
        HudAnchor::MiddleLeft | HudAnchor::MiddleCenter | HudAnchor::MiddleRight => {
            screen_h / 2.0 - h / 2.0
        }
        HudAnchor::BottomLeft
        | HudAnchor::BottomCenterLeft
        | HudAnchor::BottomCenterRight
        | HudAnchor::BottomRight => screen_h - h - pad,
    };
    (origin_x + x, origin_y + y)
}

/// Stable sort by `panelIndex`, the order elements stack inside one panel. Lunar saves
/// `panelIndex` only when non-zero (`fxusgpcgbaixqy`), so 0 means unset and sorts last;
/// negative values are invalid and sort with the unset group. Equal indices keep their
/// input order, so a stable list stays stable across a save/load round trip.
pub fn sort_by_panel_index(elements: &mut [HudElement]) {
    elements.sort_by_key(|element| {
        if element.panel_index > 0 {
            (0, element.panel_index)
        } else {
            (1, 0)
        }
    });
}

/// A screen-space rectangle: top-left corner plus extent.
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
}

/// Clamps `rect` into a `screen` of `(width, height)` keeping [`EDITOR_CLAMP_PAD`] pixels
/// of margin, the editor's drag-back rule (`ifirnvugklvfem#tzotrcnkzlbgzo`).
///
/// An element wider or taller than the screen cannot honour the right/bottom margin, so
/// it pins to the top-left margin instead of inverting the range. Non-finite coordinates
/// are treated as 0 and a non-finite or negative extent as 0, so corrupt input produces
/// a valid rectangle rather than a NaN one.
pub fn clamp_into_screen(rect: Rect, screen: (f32, f32)) -> Rect {
    let w = sanitize_extent(rect.w);
    let h = sanitize_extent(rect.h);
    let screen_w = sanitize_extent(screen.0);
    let screen_h = sanitize_extent(screen.1);
    let max_x = (screen_w - w - EDITOR_CLAMP_PAD).max(EDITOR_CLAMP_PAD);
    let max_y = (screen_h - h - EDITOR_CLAMP_PAD).max(EDITOR_CLAMP_PAD);
    Rect {
        x: finite_or(rect.x, 0.0).clamp(EDITOR_CLAMP_PAD, max_x),
        y: finite_or(rect.y, 0.0).clamp(EDITOR_CLAMP_PAD, max_y),
        w,
        h,
    }
}

/// Scaling pivot for an element at `(x, y)` with extent `w` x `h`, mirroring
/// `pvwphlfjzuztll#scalePivotX/Y`:
///
/// ```text
/// pivot = origin - edgeRate(anchor, extent) * scale
///
/// x edgeRate: left edges         -> 2
///             centre             -> -w/2
///             right edges        -> -w - 2
///             bottomCenterLeft   -> REACH - w
///             bottomCenterRight  -> -REACH
/// y edgeRate: top edges          -> 2
///             middle             -> -h/2
///             bottom edges       -> -h - 2
/// ```
///
/// At `scale == 1` the pivot is the point on the screen the anchor refers to: the
/// matching corner for the corner anchors, the edge midpoint for the edge anchors and
/// the hotbar centre for both bottom-centre anchors.
pub fn scale_pivot(anchor: HudAnchor, x: f32, y: f32, w: f32, h: f32, scale: f32) -> (f32, f32) {
    (
        x - edge_rate_x(anchor, w) * scale,
        y - edge_rate_y(anchor, h) * scale,
    )
}

fn edge_rate_x(anchor: HudAnchor, extent: f32) -> f32 {
    match anchor {
        HudAnchor::TopLeft | HudAnchor::MiddleLeft | HudAnchor::BottomLeft => PAD_DEFAULT,
        HudAnchor::TopCenter | HudAnchor::MiddleCenter => -extent / 2.0,
        HudAnchor::TopRight | HudAnchor::MiddleRight | HudAnchor::BottomRight => {
            -extent - PAD_DEFAULT
        }
        HudAnchor::BottomCenterLeft => BOTTOM_CENTER_REACH - extent,
        HudAnchor::BottomCenterRight => -BOTTOM_CENTER_REACH,
    }
}

fn edge_rate_y(anchor: HudAnchor, extent: f32) -> f32 {
    match anchor {
        HudAnchor::TopLeft | HudAnchor::TopCenter | HudAnchor::TopRight => PAD_DEFAULT,
        HudAnchor::MiddleLeft | HudAnchor::MiddleCenter | HudAnchor::MiddleRight => -extent / 2.0,
        HudAnchor::BottomLeft
        | HudAnchor::BottomCenterLeft
        | HudAnchor::BottomCenterRight
        | HudAnchor::BottomRight => -extent - PAD_DEFAULT,
    }
}

/// Migrates one element from the absolute-pixel layout (`Anchor` plus inward `dx`/`dy`,
/// resolved in `crates/ojbs-hud/src/hud.rs::resolve_position`) to Lunar's origin +
/// offset model.
///
/// The legacy model has no element extent at migration time, so every anchor is
/// measured as a zero-sized origin at [`PAD_DEFAULT`] and the nearest one wins. The
/// legacy anchor name (`"top-left"`, `"center"`, …, or a Lunar id) only breaks exact
/// ties. The returned offset is `absolute - origin`, so
/// `resolve(anchor, x, y, 0.0, 0.0, screen, PAD_DEFAULT)` reproduces the input exactly;
/// for a real element extent the anchor origin shifts by the usual `w`/`h` terms.
/// Non-finite coordinates and screen sizes are treated as 0.
pub fn from_legacy(
    anchor_name: &str,
    absolute_x: f32,
    absolute_y: f32,
    screen: (f32, f32),
) -> (HudAnchor, f32, f32) {
    let absolute_x = finite_or(absolute_x, 0.0);
    let absolute_y = finite_or(absolute_y, 0.0);
    let screen_w = finite_or(screen.0, 0.0);
    let screen_h = finite_or(screen.1, 0.0);
    let hint = legacy_hint(anchor_name);
    let distance = |anchor: HudAnchor| -> f64 {
        let (origin_x, origin_y) =
            resolve(anchor, 0.0, 0.0, 0.0, 0.0, screen_w, screen_h, PAD_DEFAULT);
        let dx = f64::from(absolute_x) - f64::from(origin_x);
        let dy = f64::from(absolute_y) - f64::from(origin_y);
        dx * dx + dy * dy
    };

    let mut best = HudAnchor::TopLeft;
    let mut best_distance = f64::INFINITY;
    for anchor in HudAnchor::ALL {
        let d = distance(anchor);
        if d < best_distance - ANCHOR_TIE_EPSILON {
            best = anchor;
            best_distance = d;
        }
    }
    if let Some(hint) = hint {
        if distance(hint) <= best_distance + ANCHOR_TIE_EPSILON {
            best = hint;
        }
    }

    let (origin_x, origin_y) =
        resolve(best, 0.0, 0.0, 0.0, 0.0, screen_w, screen_h, PAD_DEFAULT);
    (best, absolute_x - origin_x, absolute_y - origin_y)
}

/// Parses the legacy anchor name as a hint for [`from_legacy`]. `Anchor` serialized as
/// kebab-case, so `"top-left"` etc. come through [`HudAnchor::from_lunar_name`];
/// `"center"` has no Lunar twin and maps to [`HudAnchor::MiddleCenter`].
fn legacy_hint(anchor_name: &str) -> Option<HudAnchor> {
    let key: String = anchor_name
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| c.to_ascii_lowercase())
        .collect();
    match key.as_str() {
        "center" | "middle" => Some(HudAnchor::MiddleCenter),
        _ => HudAnchor::from_lunar_name(anchor_name),
    }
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

fn clamp_offset(value: f32) -> f32 {
    finite_or(value, 0.0).clamp(-OFFSET_LIMIT, OFFSET_LIMIT)
}

/// Intersects a caller's allowed scale range with the model's hard bounds.
/// A range that is inverted or does not overlap the hard bounds falls back to them.
fn normalize_scale_range(scale_range: RangeInclusive<f32>) -> (f32, f32) {
    let (start, end) = scale_range.into_inner();
    let min = finite_or(start, SCALE_MIN).max(SCALE_MIN);
    let max = finite_or(end, SCALE_MAX).min(SCALE_MAX);
    if min <= max {
        (min, max)
    } else {
        (SCALE_MIN, SCALE_MAX)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(got: (f32, f32), want: (f32, f32)) {
        assert!(
            (got.0 - want.0).abs() < 1e-3 && (got.1 - want.1).abs() < 1e-3,
            "got {got:?}, want {want:?}"
        );
    }

    fn element(id: &str, panel_index: i32) -> HudElement {
        HudElement {
            id: id.to_string(),
            panel_index,
            ..HudElement::default()
        }
    }

    fn assert_origins(screen: (f32, f32), expected: [(HudAnchor, (f32, f32)); 10]) {
        for (anchor, want) in expected {
            let origin = resolve(anchor, 0.0, 0.0, 100.0, 20.0, screen.0, screen.1, PAD_DEFAULT);
            close(origin, want);
            // Offsets are added after the origin, on both axes, for every anchor.
            let moved = resolve(anchor, 5.0, -4.0, 100.0, 20.0, screen.0, screen.1, PAD_DEFAULT);
            close(moved, (want.0 + 5.0, want.1 - 4.0));
        }
    }

    #[test]
    fn lunar_constants_match_the_client() {
        assert_eq!(PAD_DEFAULT, 2.0);
        assert_eq!(BOTTOM_CENTER_REACH, 30.0);
        assert_eq!(EDITOR_CLAMP_PAD, 2.0);
        assert_eq!((SCALE_MIN, SCALE_MAX), (0.25, 5.0));
    }

    #[test]
    fn anchor_serde_uses_lunar_ids() {
        let names = [
            "topLeft",
            "topCenter",
            "topRight",
            "middleLeft",
            "middleCenter",
            "middleRight",
            "bottomLeft",
            "bottomCenterLeft",
            "bottomCenterRight",
            "bottomRight",
        ];
        assert_eq!(HudAnchor::ALL.len(), names.len());
        for (anchor, name) in HudAnchor::ALL.into_iter().zip(names) {
            assert_eq!(anchor.as_str(), name);
            assert_eq!(anchor.to_string(), name);
            assert_eq!(serde_json::to_string(&anchor).unwrap(), format!("\"{name}\""));
            let back: HudAnchor = serde_json::from_str(&format!("\"{name}\"")).unwrap();
            assert_eq!(back, anchor);
            assert_eq!(HudAnchor::from_lunar_name(name), Some(anchor));
        }
        // Serde is strict about the persisted id; the loose spellings live in from_lunar_name.
        assert!(serde_json::from_str::<HudAnchor>("\"middle_left\"").is_err());
    }

    #[test]
    fn anchor_name_parser_is_case_and_separator_insensitive() {
        for (input, want) in [
            ("topLeft", HudAnchor::TopLeft),
            ("TOP_LEFT", HudAnchor::TopLeft),
            ("top-left", HudAnchor::TopLeft),
            (" top left ", HudAnchor::TopLeft),
            ("topleft", HudAnchor::TopLeft),
            ("middle_left", HudAnchor::MiddleLeft),
            ("MIDDLE-CENTER", HudAnchor::MiddleCenter),
            ("bottom_center_left", HudAnchor::BottomCenterLeft),
            ("BOTTOM_CENTER_L", HudAnchor::BottomCenterLeft),
            ("bottomCenterRight", HudAnchor::BottomCenterRight),
            ("bottom_center_r", HudAnchor::BottomCenterRight),
            ("bottomRight", HudAnchor::BottomRight),
        ] {
            assert_eq!(HudAnchor::from_lunar_name(input), Some(want), "{input}");
        }
        for bad in ["", "center", "topMiddle", "left", "top_left_x", "mıddle_left"] {
            assert_eq!(HudAnchor::from_lunar_name(bad), None, "{bad}");
        }
    }

    #[test]
    fn origin_formulas_at_1920x1080() {
        assert_origins(
            (1920.0, 1080.0),
            [
                (HudAnchor::TopLeft, (2.0, 2.0)),
                (HudAnchor::TopCenter, (910.0, 2.0)),
                (HudAnchor::TopRight, (1818.0, 2.0)),
                (HudAnchor::MiddleLeft, (2.0, 530.0)),
                (HudAnchor::MiddleCenter, (910.0, 530.0)),
                (HudAnchor::MiddleRight, (1818.0, 530.0)),
                (HudAnchor::BottomLeft, (2.0, 1058.0)),
                (HudAnchor::BottomCenterLeft, (890.0, 1058.0)),
                (HudAnchor::BottomCenterRight, (930.0, 1058.0)),
                (HudAnchor::BottomRight, (1818.0, 1058.0)),
            ],
        );
    }

    #[test]
    fn origin_formulas_at_854x480() {
        assert_origins(
            (854.0, 480.0),
            [
                (HudAnchor::TopLeft, (2.0, 2.0)),
                (HudAnchor::TopCenter, (377.0, 2.0)),
                (HudAnchor::TopRight, (752.0, 2.0)),
                (HudAnchor::MiddleLeft, (2.0, 230.0)),
                (HudAnchor::MiddleCenter, (377.0, 230.0)),
                (HudAnchor::MiddleRight, (752.0, 230.0)),
                (HudAnchor::BottomLeft, (2.0, 458.0)),
                (HudAnchor::BottomCenterLeft, (357.0, 458.0)),
                (HudAnchor::BottomCenterRight, (397.0, 458.0)),
                (HudAnchor::BottomRight, (752.0, 458.0)),
            ],
        );
    }

    #[test]
    fn pad_is_a_parameter_but_the_reach_is_fixed() {
        // Corners follow pad; the bottom-centre pair keeps its own 30 px reach.
        close(
            resolve(HudAnchor::BottomRight, 0.0, 0.0, 100.0, 20.0, 1920.0, 1080.0, 10.0),
            (1810.0, 1050.0),
        );
        close(
            resolve(HudAnchor::BottomCenterLeft, 0.0, 0.0, 100.0, 20.0, 1920.0, 1080.0, 10.0),
            (890.0, 1050.0),
        );
        close(
            resolve(HudAnchor::BottomCenterRight, 0.0, 0.0, 100.0, 20.0, 1920.0, 1080.0, 10.0),
            (930.0, 1050.0),
        );
        // pad 0 collapses the corner margins to zero.
        close(
            resolve(HudAnchor::TopLeft, 0.0, 0.0, 100.0, 20.0, 1920.0, 1080.0, 0.0),
            (0.0, 0.0),
        );
        close(
            resolve(HudAnchor::BottomRight, 0.0, 0.0, 100.0, 20.0, 1920.0, 1080.0, 0.0),
            (1820.0, 1060.0),
        );
    }

    #[test]
    fn element_normalization_clamps_scale_and_offsets() {
        let el = HudElement {
            id: "fps".into(),
            anchor: HudAnchor::TopRight,
            x: 2.0e6,
            y: -2.0e6,
            scale: 99.0,
            panel_index: 12,
        };
        let n = el.normalized(0.25..=5.0);
        assert_eq!(n.x, OFFSET_LIMIT);
        assert_eq!(n.y, -OFFSET_LIMIT);
        assert_eq!(n.scale, SCALE_MAX);
        assert_eq!(n.panel_index, 12);
        assert_eq!(n.id, "fps");
        assert_eq!(n.anchor, HudAnchor::TopRight);

        let low = HudElement { scale: 0.01, ..el.clone() }.normalized(0.25..=5.0);
        assert_eq!(low.scale, SCALE_MIN);

        // The caller's range narrows the hard bounds but cannot widen them.
        let narrow = HudElement { scale: 4.0, ..el.clone() }.normalized(0.5..=2.0);
        assert_eq!(narrow.scale, 2.0);
        let wide = HudElement { scale: 4.0, ..el.clone() }.normalized(0.0..=100.0);
        assert_eq!(wide.scale, 4.0);
        let capped = HudElement { scale: 4.0, ..el.clone() }.normalized(0.0..=1.0);
        assert_eq!(capped.scale, 1.0);

        // Non-finite values are sanitized, never propagated.
        let nan = HudElement {
            x: f32::NAN,
            y: f32::INFINITY,
            scale: f32::NAN,
            ..el.clone()
        }
        .normalized(0.25..=5.0);
        assert_eq!((nan.x, nan.y, nan.scale), (0.0, 0.0, 1.0));

        // An inverted range falls back to the full supported range.
        let inverted = HudElement { scale: 9.0, ..el }.normalized(5.0..=1.0);
        assert_eq!(inverted.scale, SCALE_MAX);
    }

    #[test]
    fn panel_sort_is_stable_and_puts_unset_last() {
        let mut elements = vec![
            element("a", 3),
            element("b", 0),
            element("c", 1),
            element("d", 3),
            element("e", -1),
            element("f", 0),
            element("g", 1),
        ];
        sort_by_panel_index(&mut elements);
        let ids: Vec<String> = elements.iter().map(|e| e.id.clone()).collect();
        assert_eq!(ids, ["c", "g", "a", "d", "b", "e", "f"]);

        // Sorting is idempotent: a second pass cannot reorder equal keys.
        sort_by_panel_index(&mut elements);
        let again: Vec<String> = elements.iter().map(|e| e.id.clone()).collect();
        assert_eq!(again, ids);
    }

    #[test]
    fn editor_clamp_keeps_a_2px_margin() {
        let screen = (1920.0, 1080.0);
        assert_eq!(
            clamp_into_screen(Rect::new(-50.0, -50.0, 100.0, 20.0), screen),
            Rect::new(2.0, 2.0, 100.0, 20.0)
        );
        assert_eq!(
            clamp_into_screen(Rect::new(1900.0, 1070.0, 100.0, 20.0), screen),
            Rect::new(1818.0, 1058.0, 100.0, 20.0)
        );
        assert_eq!(
            clamp_into_screen(Rect::new(500.0, 500.0, 100.0, 20.0), screen),
            Rect::new(500.0, 500.0, 100.0, 20.0)
        );
        // An element bigger than the screen pins to the margin instead of inverting.
        assert_eq!(
            clamp_into_screen(Rect::new(500.0, 500.0, 3000.0, 3000.0), screen),
            Rect::new(2.0, 2.0, 3000.0, 3000.0)
        );
        // Corrupt values are sanitized into a valid rectangle.
        assert_eq!(
            clamp_into_screen(Rect::new(f32::NAN, f32::INFINITY, -4.0, f32::NAN), screen),
            Rect::new(2.0, 2.0, 0.0, 0.0)
        );
    }

    #[test]
    fn scale_pivot_at_one_lands_on_the_screen_anchor() {
        let (w, h) = (100.0, 20.0);
        let screen = (1920.0, 1080.0);
        let expected = [
            (HudAnchor::TopLeft, (0.0, 0.0)),
            (HudAnchor::TopCenter, (960.0, 0.0)),
            (HudAnchor::TopRight, (1920.0, 0.0)),
            (HudAnchor::MiddleLeft, (0.0, 540.0)),
            (HudAnchor::MiddleCenter, (960.0, 540.0)),
            (HudAnchor::MiddleRight, (1920.0, 540.0)),
            (HudAnchor::BottomLeft, (0.0, 1080.0)),
            (HudAnchor::BottomCenterLeft, (960.0, 1080.0)),
            (HudAnchor::BottomCenterRight, (960.0, 1080.0)),
            (HudAnchor::BottomRight, (1920.0, 1080.0)),
        ];
        for (anchor, want) in expected {
            let (x, y) = resolve(anchor, 0.0, 0.0, w, h, screen.0, screen.1, PAD_DEFAULT);
            close(scale_pivot(anchor, x, y, w, h, 1.0), want);
        }
    }

    #[test]
    fn scale_pivot_moves_away_from_the_anchor_edge() {
        let (w, h) = (100.0, 20.0);
        let screen = (1920.0, 1080.0);
        // Hand-computed from pivot = origin - edgeRate * 2 at 1920x1080.
        let expected = [
            (HudAnchor::TopLeft, (-2.0, -2.0)),
            (HudAnchor::TopCenter, (1010.0, -2.0)),
            (HudAnchor::TopRight, (2022.0, -2.0)),
            (HudAnchor::MiddleLeft, (-2.0, 550.0)),
            (HudAnchor::MiddleCenter, (1010.0, 550.0)),
            (HudAnchor::MiddleRight, (2022.0, 550.0)),
            (HudAnchor::BottomLeft, (-2.0, 1102.0)),
            (HudAnchor::BottomCenterLeft, (1030.0, 1102.0)),
            (HudAnchor::BottomCenterRight, (990.0, 1102.0)),
            (HudAnchor::BottomRight, (2022.0, 1102.0)),
        ];
        for (anchor, want) in expected {
            let (x, y) = resolve(anchor, 0.0, 0.0, w, h, screen.0, screen.1, PAD_DEFAULT);
            close(scale_pivot(anchor, x, y, w, h, 2.0), want);
        }
    }

    #[test]
    fn legacy_migration_round_trips_every_anchor() {
        let screen = (1920.0, 1080.0);
        for anchor in HudAnchor::ALL {
            for (offset_x, offset_y) in [(0.0, 0.0), (7.5, -3.25), (-11.0, 8.0)] {
                let (absolute_x, absolute_y) = resolve(
                    anchor,
                    offset_x,
                    offset_y,
                    0.0,
                    0.0,
                    screen.0,
                    screen.1,
                    PAD_DEFAULT,
                );
                let (back, x, y) = from_legacy("", absolute_x, absolute_y, screen);
                assert_eq!(back, anchor, "{anchor} at {offset_x},{offset_y}");
                assert!((x - offset_x).abs() < 1e-3, "{anchor}: x {x} != {offset_x}");
                assert!((y - offset_y).abs() < 1e-3, "{anchor}: y {y} != {offset_y}");
                // And the migrated element resolves back to the same pixel.
                close(
                    resolve(back, x, y, 0.0, 0.0, screen.0, screen.1, PAD_DEFAULT),
                    (absolute_x, absolute_y),
                );
            }
        }
    }

    #[test]
    fn legacy_migration_maps_old_corners_and_center() {
        let screen = (1920.0, 1080.0);
        for (name, px, py, want) in [
            ("top-left", 2.0, 2.0, HudAnchor::TopLeft),
            ("top-right", 1918.0, 2.0, HudAnchor::TopRight),
            ("bottom-left", 2.0, 1078.0, HudAnchor::BottomLeft),
            ("bottom-right", 1918.0, 1078.0, HudAnchor::BottomRight),
            ("center", 960.0, 540.0, HudAnchor::MiddleCenter),
        ] {
            let (anchor, x, y) = from_legacy(name, px, py, screen);
            assert_eq!(anchor, want, "{name}");
            assert!(x.abs() < 1e-3 && y.abs() < 1e-3, "{name}: {x},{y}");
        }

        // Nearest anchor wins even when the old name points at another corner.
        let (anchor, x, y) = from_legacy("top-left", 2.0, 500.0, screen);
        assert_eq!(anchor, HudAnchor::MiddleLeft);
        assert!(x.abs() < 1e-3 && (y + 40.0).abs() < 1e-3);

        // Non-finite input still migrates deterministically.
        let (anchor, x, y) = from_legacy("", f32::NAN, f32::INFINITY, screen);
        assert_eq!(anchor, HudAnchor::TopLeft);
        assert_eq!((x, y), (-2.0, -2.0));
    }

    #[test]
    fn legacy_migration_uses_the_anchor_name_as_a_tie_break() {
        let screen = (1920.0, 1080.0);
        // Exactly between topLeft (2, 2) and middleLeft (2, 540).
        let point = (2.0, 271.0);
        assert_eq!(from_legacy("top-left", point.0, point.1, screen).0, HudAnchor::TopLeft);
        assert_eq!(
            from_legacy("middle-left", point.0, point.1, screen).0,
            HudAnchor::MiddleLeft
        );
        // An unrelated hint does not override a unique nearest anchor.
        assert_eq!(
            from_legacy("bottom-right", point.0, point.1, screen).0,
            HudAnchor::TopLeft
        );
    }

    #[test]
    fn hud_element_serde_round_trips() {
        let element = HudElement {
            id: "cps".into(),
            anchor: HudAnchor::BottomCenterLeft,
            x: -0.5,
            y: 12.5,
            scale: 1.05,
            panel_index: 7,
        };
        let json = serde_json::to_value(&element).unwrap();
        assert_eq!(json["anchor"], "bottomCenterLeft");
        assert_eq!(json["panelIndex"], 7);
        // f32 -> f64 is exact but not decimal-short: 1.05f32 is 1.0499999523162842.
        assert!((json["scale"].as_f64().unwrap() - 1.05).abs() < 1e-6);
        let back: HudElement = serde_json::from_value(json).unwrap();
        assert_eq!(back, element);
    }
}
