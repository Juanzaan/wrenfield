//! Scenario tests for the Lunar HUD layout port.
//!
//! Numbers are the HunHarness set from `research/115`: anchor origins at 854x480
//! and 1920x1080, element scales 0.5/1.05/1.09/2.0, the FPS/CPS/potion profile
//! values, baseline and padding math, merge shifts, snap thresholds, clamping and
//! hit-test ordering. Expected values are hand-computed from the formulas in
//! `research/56` §1.3-§1.6 and written as literals - never by calling the code
//! under test twice.

use super::*;

const EPS: f32 = 1e-3;

fn close(got: f32, want: f32, what: &str) {
    assert!(
        (got - want).abs() <= EPS,
        "{what}: got {got}, want {want}"
    );
}

fn close_point(got: (f32, f32), want: (f32, f32), what: &str) {
    close(got.0, want.0, &format!("{what}.x"));
    close(got.1, want.1, &format!("{what}.y"));
}

fn close_rect(got: Rect, want: Rect, what: &str) {
    close(got.x, want.x, &format!("{what}.x"));
    close(got.y, want.y, &format!("{what}.y"));
    close(got.w, want.w, &format!("{what}.w"));
    close(got.h, want.h, &format!("{what}.h"));
}

// ---- anchors -------------------------------------------------------------------------

#[test]
fn anchor_origins_at_854x480() {
    let (w, h) = (100.0, 20.0);
    let cases = [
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
    ];
    for (anchor, want) in cases {
        let got = (
            anchor_origin_x(anchor, 854.0, w),
            anchor_origin_y(anchor, 480.0, h),
        );
        close_point(got, want, anchor.as_str());
    }
}

#[test]
fn anchor_origins_at_1920x1080() {
    let (w, h) = (100.0, 20.0);
    let cases = [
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
    ];
    for (anchor, want) in cases {
        let got = (
            anchor_origin_x(anchor, 1920.0, w),
            anchor_origin_y(anchor, 1080.0, h),
        );
        close_point(got, want, anchor.as_str());
    }
}

#[test]
fn anchor_origins_for_a_zero_size_element() {
    // The origin collapses onto the anchor point itself.
    let cases = [
        (HudAnchor::TopLeft, (2.0, 2.0)),
        (HudAnchor::TopCenter, (427.0, 2.0)),
        (HudAnchor::TopRight, (852.0, 2.0)),
        (HudAnchor::MiddleLeft, (2.0, 240.0)),
        (HudAnchor::MiddleCenter, (427.0, 240.0)),
        (HudAnchor::MiddleRight, (852.0, 240.0)),
        (HudAnchor::BottomLeft, (2.0, 478.0)),
        (HudAnchor::BottomCenterLeft, (457.0, 478.0)),
        (HudAnchor::BottomCenterRight, (397.0, 478.0)),
        (HudAnchor::BottomRight, (852.0, 478.0)),
    ];
    for (anchor, want) in cases {
        close_point(
            anchor_point(anchor, 854.0, 480.0),
            want,
            anchor.as_str(),
        );
    }
}

#[test]
fn edge_rates_match_the_documented_table() {
    let (w, h) = (100.0, 20.0);
    let x_rates = [
        (HudAnchor::TopLeft, 2.0),
        (HudAnchor::TopCenter, -50.0),
        (HudAnchor::TopRight, -102.0),
        (HudAnchor::MiddleLeft, 2.0),
        (HudAnchor::MiddleCenter, -50.0),
        (HudAnchor::MiddleRight, -102.0),
        (HudAnchor::BottomLeft, 2.0),
        (HudAnchor::BottomCenterLeft, -70.0),
        (HudAnchor::BottomCenterRight, -30.0),
        (HudAnchor::BottomRight, -102.0),
    ];
    let y_rates = [
        (HudAnchor::TopLeft, 2.0),
        (HudAnchor::TopCenter, 2.0),
        (HudAnchor::TopRight, 2.0),
        (HudAnchor::MiddleLeft, -10.0),
        (HudAnchor::MiddleCenter, -10.0),
        (HudAnchor::MiddleRight, -10.0),
        (HudAnchor::BottomLeft, -22.0),
        (HudAnchor::BottomCenterLeft, -22.0),
        (HudAnchor::BottomCenterRight, -22.0),
        (HudAnchor::BottomRight, -22.0),
    ];
    for (anchor, want) in x_rates {
        close(edge_rate_x(anchor, w), want, &format!("{} x", anchor.as_str()));
    }
    for (anchor, want) in y_rates {
        close(edge_rate_y(anchor, h), want, &format!("{} y", anchor.as_str()));
    }
}

#[test]
fn scale_pivot_lands_on_the_anchor_at_scale_one() {
    let (w, h) = (100.0, 20.0);
    let (sw, sh) = (854.0, 480.0);
    let cases = [
        (HudAnchor::TopLeft, (0.0, 0.0)),
        (HudAnchor::TopCenter, (427.0, 0.0)),
        (HudAnchor::TopRight, (854.0, 0.0)),
        (HudAnchor::MiddleLeft, (0.0, 240.0)),
        (HudAnchor::MiddleCenter, (427.0, 240.0)),
        (HudAnchor::MiddleRight, (854.0, 240.0)),
        (HudAnchor::BottomLeft, (0.0, 480.0)),
        (HudAnchor::BottomCenterLeft, (427.0, 480.0)),
        (HudAnchor::BottomCenterRight, (427.0, 480.0)),
        (HudAnchor::BottomRight, (854.0, 480.0)),
    ];
    for (anchor, want) in cases {
        let origin = (
            anchor_origin_x(anchor, sw, w),
            anchor_origin_y(anchor, sh, h),
        );
        close_point(scale_pivot(anchor, origin, w, h, 1.0), want, anchor.as_str());
    }
}

#[test]
fn scale_pivots_at_harness_scales() {
    // 1920x1080, element 100x20, hand-computed from pivot = origin - edgeRate*scale.
    // (anchor, scale, pivot)
    let cases = [
        (HudAnchor::TopLeft, 0.5, (1.0, 1.0)),
        (HudAnchor::TopLeft, 1.05, (-0.1, -0.1)),
        (HudAnchor::TopLeft, 1.09, (-0.18, -0.18)),
        (HudAnchor::TopLeft, 2.0, (-2.0, -2.0)),
        (HudAnchor::TopRight, 0.5, (1869.0, 1.0)),
        (HudAnchor::TopRight, 1.05, (1925.1, -0.1)),
        (HudAnchor::TopRight, 1.09, (1929.18, -0.18)),
        (HudAnchor::TopRight, 2.0, (2022.0, -2.0)),
        (HudAnchor::BottomCenterLeft, 0.5, (925.0, 1069.0)),
        (HudAnchor::BottomCenterLeft, 1.05, (963.5, 1081.1)),
        (HudAnchor::BottomCenterLeft, 1.09, (966.3, 1081.98)),
        (HudAnchor::BottomCenterLeft, 2.0, (1030.0, 1102.0)),
        (HudAnchor::BottomCenterRight, 0.5, (945.0, 1069.0)),
        (HudAnchor::BottomCenterRight, 1.05, (961.5, 1081.1)),
        (HudAnchor::BottomCenterRight, 1.09, (962.7, 1081.98)),
        (HudAnchor::BottomCenterRight, 2.0, (990.0, 1102.0)),
    ];
    for (anchor, scale, want) in cases {
        let origin = (
            anchor_origin_x(anchor, 1920.0, 100.0),
            anchor_origin_y(anchor, 1080.0, 20.0),
        );
        close_point(
            scale_pivot(anchor, origin, 100.0, 20.0, scale),
            want,
            &format!("{} @ {scale}", anchor.as_str()),
        );
    }
}

#[test]
fn anchor_from_mouse_uses_screen_thirds() {
    let (w, h) = (854.0, 480.0);
    let cases = [
        ((0.0, 0.0), HudAnchor::TopLeft),
        ((427.0, 0.0), HudAnchor::TopCenter),
        ((853.0, 0.0), HudAnchor::TopRight),
        ((0.0, 240.0), HudAnchor::MiddleLeft),
        ((427.0, 240.0), HudAnchor::MiddleCenter),
        ((853.0, 240.0), HudAnchor::MiddleRight),
        ((0.0, 479.0), HudAnchor::BottomLeft),
        ((426.0, 479.0), HudAnchor::BottomCenterLeft),
        // The split is at W/3 + W/6 = 427: exactly on it goes right.
        ((427.0, 479.0), HudAnchor::BottomCenterRight),
        ((853.0, 479.0), HudAnchor::BottomRight),
    ];
    for ((mx, my), want) in cases {
        assert_eq!(
            anchor_from_mouse(mx, my, w, h),
            want,
            "mouse at {mx},{my}"
        );
    }
    // Third boundaries are exclusive: exactly H/3 already belongs to the middle row.
    assert_eq!(anchor_from_mouse(0.0, 160.0, w, h), HudAnchor::MiddleLeft);
    assert_eq!(anchor_from_mouse(0.0, 320.0, w, h), HudAnchor::BottomLeft);
}

// ---- element resolution --------------------------------------------------------------

#[test]
fn spec_defaults_are_lunar_typed_defaults() {
    let spec = HudElementSpec::new("FPS");
    assert_eq!(spec.id, "FPS");
    assert_eq!(spec.anchor, HudAnchor::TopLeft);
    assert_eq!((spec.dx, spec.dy, spec.scale), (0.0, 0.0, 1.0));
    assert!(spec.background, "background on by default");
    assert!(!spec.border, "border off by default");
    assert_eq!(spec.border_thickness, 0.5);
    assert_eq!(spec.padding, BACKGROUND_PADDING);
    assert_eq!(spec.text_inset, TEXT_INSET);
    assert_eq!(BACKGROUND_PADDING, 8.0);
    assert_eq!(TEXT_INSET, 4.0);
    assert_eq!(FONT_HEIGHT, 9.0);
}

#[test]
fn resolved_scale_matches_lunar_get_scale() {
    let cfg = HudLayoutConfig::new(2.0, 1.0, 854.0, 480.0);
    let scales = [
        (0.5, 0.25),
        (1.05, 0.525),
        (1.09, 0.545),
        (2.0, 1.0),
    ];
    for (option, want) in scales {
        let spec = HudElementSpec::new("x").with_scale(option);
        close(resolved_scale(&spec, &cfg), want, &format!("option {option}"));
    }

    // A HUD multiplier scales every element.
    let doubled = HudLayoutConfig::new(2.0, 2.0, 854.0, 480.0);
    for (option, want) in [(0.5, 0.5), (1.05, 1.05), (1.09, 1.09), (2.0, 2.0)] {
        let spec = HudElementSpec::new("x").with_scale(option);
        close(
            resolved_scale(&spec, &doubled),
            want,
            &format!("option {option} at hud scale 2"),
        );
    }

    // useMinecraftGUIScale branch: 1/guiScale, ignoring the element option.
    close(
        minecraft_gui_resolved_scale(&cfg),
        0.5,
        "minecraft GUI scale",
    );
    close(
        minecraft_gui_resolved_scale(&doubled),
        1.0,
        "minecraft GUI scale with HUD multiplier",
    );

    // Corrupt input falls back instead of producing NaN.
    let corrupt = HudLayoutConfig::new(0.0, f32::NAN, 854.0, 480.0);
    close(
        resolved_scale(&HudElementSpec::new("x").with_scale(f32::NAN), &corrupt),
        1.0,
        "corrupt scales fall back to 1",
    );
}

#[test]
fn element_rect_is_origin_plus_offset_over_scale() {
    let cfg = HudLayoutConfig::new(2.0, 1.0, 854.0, 480.0);
    let spec = HudElementSpec::new("FPS")
        .with_anchor(HudAnchor::TopLeft)
        .with_offset(-0.1, 27.9)
        .with_scale(1.05)
        .with_size(56.0, 18.0);
    let layout = resolve_element(&spec, &cfg);
    close(layout.scale, 0.525, "scale");
    close_point(layout.origin, (2.0, 2.0), "origin");
    // element = origin + offset/scale; rect = element * scale = origin*scale + offset.
    close(layout.element_x, 2.0 - 0.1 / 0.525, "element x");
    close(layout.element_y, 2.0 + 27.9 / 0.525, "element y");
    close_rect(layout.rect, Rect::new(0.95, 28.95, 29.4, 9.45), "rect");
}

#[test]
fn research_115_profile_scenarios() {
    // The owner's real Lunar profile numbers from research/115 §1.1.
    let cfg = HudLayoutConfig::new(2.0, 1.0, 854.0, 480.0);

    let fps = HudElementSpec::new("FPS")
        .with_anchor(HudAnchor::TopLeft)
        .with_offset(-0.1, 27.9)
        .with_scale(1.05)
        .with_size(56.0, 18.0);
    let fps_layout = resolve_element(&fps, &cfg);
    // The overlay importer prints "TopLeft (0, 28)" - the rounded same values.
    close_rect(fps_layout.rect, Rect::new(0.95, 28.95, 29.4, 9.45), "FPS");

    let cps = HudElementSpec::new("CPS")
        .with_anchor(HudAnchor::TopLeft)
        .with_offset(51.68, 27.82)
        .with_scale(1.09)
        .with_size(56.0, 18.0);
    let cps_layout = resolve_element(&cps, &cfg);
    close(cps_layout.scale, 0.545, "CPS scale");
    close_rect(
        cps_layout.rect,
        Rect::new(52.77, 28.91, 30.52, 9.81),
        "CPS",
    );

    let potion = HudElementSpec::new("POTION_EFFECTS")
        .with_anchor(HudAnchor::MiddleLeft)
        .with_scale(0.78)
        .with_size(100.0, 20.0);
    let potion_layout = resolve_element(&potion, &cfg);
    close(potion_layout.scale, 0.39, "potion scale");
    // Middle-left: flush left, vertically centred.
    close_rect(
        potion_layout.rect,
        Rect::new(0.78, 236.1, 39.0, 7.8),
        "potion",
    );

    // Same profile at 1080p keeps every horizontal edge and recentres vertically.
    let hd = HudLayoutConfig::new(2.0, 1.0, 1920.0, 1080.0);
    close_rect(
        resolve_element(&fps, &hd).rect,
        Rect::new(0.95, 28.95, 29.4, 9.45),
        "FPS 1080p",
    );
    close_rect(
        resolve_element(&potion, &hd).rect,
        Rect::new(0.78, 536.1, 39.0, 7.8),
        "potion 1080p",
    );
}

#[test]
fn moving_the_scale_pins_the_anchor_edge() {
    // TopLeft keeps its left edge at PAD*scale while the box grows.
    let cfg = HudLayoutConfig::new(2.0, 1.0, 854.0, 480.0);
    let base = HudElementSpec::new("x")
        .with_anchor(HudAnchor::TopLeft)
        .with_size(100.0, 20.0);
    let mut previous = f32::NEG_INFINITY;
    for option in [0.5, 1.05, 1.09, 2.0] {
        let rect = resolve_element(&base.clone().with_scale(option), &cfg).rect;
        close(rect.x, 2.0 * option / 2.0, "left edge follows scale");
        assert!(rect.w > previous, "width grows with scale");
        previous = rect.w;
    }
    // TopRight keeps its right edge at the screen edge instead.
    let right = base.with_anchor(HudAnchor::TopRight);
    for option in [0.5, 1.05, 1.09, 2.0] {
        let rect = resolve_element(&right.clone().with_scale(option), &cfg).rect;
        close(rect.right(), 854.0 - 2.0 * option / 2.0, "right edge follows scale");
    }
}

#[test]
fn text_baseline_is_the_188_divisor() {
    // y + h/1.88 - lineH/2 + 0.5, hand-computed for lineH = 9.
    let cases = [
        ((0.0, 18.0), 5.574_468),
        ((100.0, 18.0), 105.574_468),
        ((0.0, 10.0), 1.319_149),
        ((0.0, 28.0), 10.893_617),
    ];
    for ((y, h), want) in cases {
        close(text_baseline_y(y, h, FONT_HEIGHT), want, &format!("y={y} h={h}"));
    }
    // Never the naive centre: 18/2 = 9 differs from 5.574.
    let (y, h) = (0.0f32, 18.0f32);
    assert!((text_baseline_y(y, h, FONT_HEIGHT) - h / 2.0).abs() > 1.0);
}

#[test]
fn element_layout_baseline_scales_to_screen_space() {
    let cfg = HudLayoutConfig::new(2.0, 1.0, 854.0, 480.0);
    let spec = HudElementSpec::new("FPS")
        .with_offset(-0.1, 27.9)
        .with_scale(1.05)
        .with_size(56.0, 18.0);
    let layout = resolve_element(&spec, &cfg);
    let element_y = 2.0 + 27.9 / 0.525;
    close(
        layout.text_baseline(FONT_HEIGHT),
        element_y + 5.574_468,
        "HUD-space baseline",
    );
    close(
        layout.text_baseline_screen(FONT_HEIGHT),
        (element_y + 5.574_468) * 0.525,
        "GUI-space baseline",
    );
}

#[test]
fn panel_rect_adds_eight_units() {
    let rect = Rect::new(10.0, 20.0, 56.0, 18.0);
    close_rect(panel_rect(rect, BACKGROUND_PADDING), Rect::new(6.0, 16.0, 64.0, 26.0), "default +8");
    close_rect(panel_rect(rect, 4.0), Rect::new(8.0, 18.0, 60.0, 22.0), "+4");
    close_rect(panel_rect(rect, 0.0), rect, "no padding");
    // A spec-level helper agrees with the free function.
    let spec = HudElementSpec::new("x");
    let layout = resolve_element(
        &spec.clone().with_size(56.0, 18.0),
        &HudLayoutConfig::new(1.0, 1.0, 854.0, 480.0),
    );
    close_rect(spec.panel_rect(&layout), panel_rect(layout.rect, 8.0), "spec panel");
}

#[test]
fn text_inset_applies_only_with_a_background() {
    let (x, w, tw, inset) = (10.0, 56.0, 20.0, 4.0);
    close(text_x(TextAlign::Left, x, w, tw, true, inset), 14.0, "left + bg");
    close(text_x(TextAlign::Left, x, w, tw, false, inset), 10.0, "left bare");
    close(text_x(TextAlign::Center, x, w, tw, true, inset), 28.0, "centre");
    close(text_x(TextAlign::Right, x, w, tw, true, inset), 42.0, "right + bg");
    close(text_x(TextAlign::Right, x, w, tw, false, inset), 46.0, "right bare");
}

#[test]
fn anchor_families() {
    assert!(faces_left(HudAnchor::TopLeft));
    assert!(faces_left(HudAnchor::MiddleLeft));
    assert!(faces_left(HudAnchor::BottomLeft));
    assert!(!faces_left(HudAnchor::BottomCenterLeft));
    assert!(faces_right(HudAnchor::TopRight));
    assert!(faces_right(HudAnchor::BottomRight));
    assert!(!faces_right(HudAnchor::BottomCenterRight));
    for anchor in HudAnchor::ALL {
        let bottom = matches!(
            anchor,
            HudAnchor::BottomLeft
                | HudAnchor::BottomCenterLeft
                | HudAnchor::BottomCenterRight
                | HudAnchor::BottomRight
        );
        assert_eq!(is_bottom_family(anchor), bottom, "{}", anchor.as_str());
    }
    assert!(is_bottom_center(HudAnchor::BottomCenterLeft));
    assert!(is_bottom_center(HudAnchor::BottomCenterRight));
    assert!(!is_bottom_center(HudAnchor::BottomLeft));
}

// ---- rounded path --------------------------------------------------------------------

#[test]
fn rounded_path_is_three_quads_and_four_discs() {
    let path = rounded_rect_path(Rect::new(0.0, 0.0, 20.0, 20.0), CORNER_RADIUS, CornerClip::NONE);
    close(path.radius, 4.0, "radius");
    // With no clipped sides the flat strips are zero-height and the middle band
    // covers the whole rect; the four discs supply the corners.
    assert_eq!(
        path.quads,
        [
            Rect::new(0.0, 0.0, 20.0, 0.0),
            Rect::new(0.0, 0.0, 20.0, 20.0),
            Rect::new(0.0, 20.0, 20.0, 0.0),
        ]
    );
    assert_eq!(path.corners.len(), 4);
    let c = &path.corners[0];
    assert_eq!(c.center, (4.0, 4.0));
    assert_eq!(c.sign, (-1, -1));
    close_point(c.points[0], (0.0, 4.0), "arc start");
    close_point(c.points[ARC_SEGMENTS], (4.0, 0.0), "arc end");
    close_point(c.points[2], (1.171_573, 1.171_573), "mid arc");
    assert_eq!(path.corners[1].center, (16.0, 4.0));
    assert_eq!(path.corners[1].sign, (1, -1));
    assert_eq!(path.corners[2].center, (16.0, 16.0));
    assert_eq!(path.corners[2].sign, (1, 1));
    assert_eq!(path.corners[3].center, (4.0, 16.0));
    assert_eq!(path.corners[3].sign, (-1, 1));
    close_point(path.corners[3].points[ARC_SEGMENTS], (4.0, 20.0), "bottom-left end");
}

#[test]
fn zero_radius_is_a_plain_quad() {
    let rect = Rect::new(5.0, 6.0, 30.0, 12.0);
    let path = rounded_rect_path(rect, 0.0, CornerClip::NONE);
    assert_eq!(path.radius, 0.0);
    assert_eq!(path.quads[0], rect);
    assert!(path.corners.is_empty());
    // An empty rect draws nothing at all.
    let empty = rounded_rect_path(Rect::new(0.0, 0.0, 0.0, 10.0), 4.0, CornerClip::NONE);
    assert!(empty.corners.is_empty());
    assert!(empty.quads.iter().all(|q| q.is_empty()));
}

#[test]
fn clipped_sides_lose_their_corners() {
    let clip = CornerClip {
        left: true,
        ..CornerClip::NONE
    };
    let path = rounded_rect_path(Rect::new(0.0, 0.0, 20.0, 20.0), 4.0, clip);
    assert_eq!(path.quads[0], Rect::new(4.0, 0.0, 16.0, 0.0));
    assert_eq!(path.quads[1], Rect::new(0.0, 0.0, 20.0, 20.0));
    assert_eq!(path.quads[2], Rect::new(4.0, 20.0, 16.0, 0.0));
    assert_eq!(path.corners.len(), 2, "only the right corners survive");
    assert_eq!(path.corners[0].sign, (1, -1));
    assert_eq!(path.corners[1].sign, (1, 1));
}

#[test]
fn corner_radius_is_clamped_to_the_panel() {
    let none = CornerClip::NONE;
    close(clamped_corner_radius(100.0, 20.0, 20.0, none), 10.0, "half the short side");
    close(clamped_corner_radius(4.0, 20.0, 20.0, none), 4.0, "fits");
    let top_clipped = CornerClip {
        top: true,
        ..CornerClip::NONE
    };
    // One row of corners: 2r <= w, r <= h.
    close(clamped_corner_radius(100.0, 100.0, 20.0, top_clipped), 20.0, "clipped row");
    close(clamped_corner_radius(4.0, 0.0, 20.0, none), 0.0, "empty");
    close(clamped_corner_radius(-1.0, 20.0, 20.0, none), 0.0, "negative");
}

#[test]
fn panel_path_uses_the_spec_padding_and_radius() {
    let spec = HudElementSpec::new("x").with_size(56.0, 18.0);
    let layout = resolve_element(
        &spec,
        &HudLayoutConfig::new(1.0, 1.0, 854.0, 480.0),
    );
    let panel = spec.panel_rect(&layout);
    // TopLeft at scale 1 resolves to (2, 2); +4 per side gives the Lunar chip.
    assert_eq!(panel, Rect::new(-2.0, -2.0, 64.0, 26.0));
    let path = spec.panel_path(&layout, CornerClip::NONE);
    close(path.radius, 4.0, "Lunar radius");
    assert_eq!(path.corners.len(), 4);
}

// ---- merge ---------------------------------------------------------------------------

fn footprint(id: VanillaHudId, rect: Rect) -> VanillaFootprint {
    VanillaFootprint::measured(id, rect)
}

#[test]
fn vanilla_footprint_ids_are_the_sixteen_in_order() {
    let names = [
        "hotbar",
        "health",
        "armor",
        "food",
        "air",
        "mount-health",
        "xp-bar",
        "jump-bar",
        "boss-bar",
        "scoreboard",
        "chat",
        "crosshair",
        "title",
        "action-bar",
        "selected-item",
        "potion-icons",
    ];
    assert_eq!(VanillaHudId::ALL.len(), 16);
    for (id, name) in VanillaHudId::ALL.into_iter().zip(names) {
        assert_eq!(id.as_str(), name);
        assert_eq!(id.to_string(), name);
        assert_eq!(VanillaHudId::from_str(name), Some(id));
    }
    assert_eq!(VanillaHudId::from_str("nope"), None);
    // Chat is measured but excluded from merging by default.
    assert!(!VanillaFootprint::new(VanillaHudId::Chat).enabled);
    assert!(VanillaFootprint::new(VanillaHudId::Hotbar).enabled);
}

#[test]
fn merge_modes_parse_case_insensitively() {
    for (text, want) in [
        ("move", MergeMode::Move),
        ("MOVE", MergeMode::Move),
        (" hide ", MergeMode::Hide),
        ("Overlay", MergeMode::Overlay),
    ] {
        assert_eq!(MergeMode::from_str(text), Some(want), "{text}");
    }
    assert_eq!(MergeMode::from_str("nope"), None);
    for mode in [MergeMode::Move, MergeMode::Hide, MergeMode::Overlay] {
        assert_eq!(MergeMode::from_str(mode.as_str()), Some(mode));
    }
}

#[test]
fn move_takes_the_smallest_on_screen_shift() {
    let elements = [MergeElement::new("fps", Rect::new(100.0, 100.0, 50.0, 20.0))];
    let footprints = [footprint(VanillaHudId::Hotbar, Rect::new(120.0, 100.0, 40.0, 20.0))];
    let snap = merge_hud(&footprints, &elements, 854.0, 480.0);
    // up -20 and down +20 tie; the candidate order (up, down, left, right) picks up.
    assert_eq!(snap.shift_for("fps"), (0.0, -20.0));
}

#[test]
fn move_prefers_down_when_up_leaves_the_screen() {
    let elements = [MergeElement::new("fps", Rect::new(100.0, 10.0, 50.0, 20.0))];
    let footprints = [footprint(VanillaHudId::Hotbar, Rect::new(120.0, 10.0, 40.0, 20.0))];
    let snap = merge_hud(&footprints, &elements, 854.0, 480.0);
    assert_eq!(snap.shift_for("fps"), (0.0, 20.0));
}

#[test]
fn move_can_shift_sideways() {
    let elements = [MergeElement::new("fps", Rect::new(100.0, 100.0, 50.0, 20.0))];
    let footprints = [footprint(VanillaHudId::Hotbar, Rect::new(100.0, 110.0, 50.0, 20.0))];
    let snap = merge_hud(&footprints, &elements, 854.0, 480.0);
    // up 10 is the smallest; the box lands exactly on the obstacle's top edge.
    assert_eq!(snap.shift_for("fps"), (0.0, -10.0));
}

#[test]
fn hide_claims_the_footprint_and_move_then_ignores_it() {
    let rect = Rect::new(100.0, 100.0, 50.0, 20.0);
    let elements = [
        MergeElement::new("hider", rect).with_mode(MergeMode::Hide),
        MergeElement::new("mover", rect).with_mode(MergeMode::Move),
    ];
    let footprints = [footprint(VanillaHudId::Hotbar, Rect::new(120.0, 100.0, 40.0, 20.0))];
    let snap = merge_hud(&footprints, &elements, 854.0, 480.0);
    assert_eq!(snap.shift_for("hider"), (0.0, 0.0));
    assert_eq!(snap.shift_for("mover"), (0.0, 0.0), "claimed footprint is gone");
    let hotbar = snap.footprint(VanillaHudId::Hotbar).unwrap();
    assert!(hotbar.hidden);
    assert!(hotbar.claimed);
    assert!(hotbar.visible, "still measured, just hidden");
    assert!(snap.is_hidden(VanillaHudId::Hotbar));
}

#[test]
fn overlay_neither_moves_nor_claims() {
    let elements = [MergeElement::new("fps", Rect::new(100.0, 100.0, 50.0, 20.0))
        .with_mode(MergeMode::Overlay)];
    let footprints = [footprint(VanillaHudId::Hotbar, Rect::new(120.0, 100.0, 40.0, 20.0))];
    let snap = merge_hud(&footprints, &elements, 854.0, 480.0);
    assert_eq!(snap.shift_for("fps"), (0.0, 0.0));
    assert!(!snap.is_hidden(VanillaHudId::Hotbar));
}

#[test]
fn move_resolves_at_most_four_obstacles() {
    let elements = [MergeElement::new("fps", Rect::new(100.0, 100.0, 50.0, 20.0))];
    let footprints: Vec<_> = (0..5)
        .map(|i| {
            let id = VanillaHudId::ALL[i];
            footprint(id, Rect::new(120.0, 100.0 + i as f32 * 10.0, 40.0, 10.0))
        })
        .collect();
    let snap = merge_hud(&footprints, &elements, 854.0, 480.0);
    // Four passes x 10 px down; the fifth obstacle is still overlapping.
    assert_eq!(snap.shift_for("fps"), (0.0, 40.0));
}

#[test]
fn move_gives_up_when_no_on_screen_position_clears() {
    let elements = [MergeElement::new("fps", Rect::new(100.0, 100.0, 50.0, 20.0))];
    let footprints = [footprint(VanillaHudId::Hotbar, Rect::new(0.0, 0.0, 854.0, 480.0))];
    let snap = merge_hud(&footprints, &elements, 854.0, 480.0);
    assert_eq!(snap.shift_for("fps"), (0.0, 0.0));
}

#[test]
fn move_clears_a_partial_edge_obstacle() {
    let elements = [MergeElement::new("fps", Rect::new(100.0, 100.0, 50.0, 20.0))];
    let footprints = [footprint(VanillaHudId::Hotbar, Rect::new(0.0, 0.0, 854.0, 200.0))];
    let snap = merge_hud(&footprints, &elements, 854.0, 480.0);
    assert_eq!(snap.shift_for("fps"), (0.0, 100.0));
}

#[test]
fn disabled_empty_and_replaced_inputs_do_not_merge() {
    let elements = [MergeElement::new("fps", Rect::new(100.0, 100.0, 50.0, 20.0))];
    let rect = Rect::new(120.0, 100.0, 40.0, 20.0);

    let disabled = [VanillaFootprint {
        enabled: false,
        ..footprint(VanillaHudId::Hotbar, rect)
    }];
    assert_eq!(merge_hud(&disabled, &elements, 854.0, 480.0).shift_for("fps"), (0.0, 0.0));

    let replaced = [VanillaFootprint {
        replaced: true,
        ..footprint(VanillaHudId::Scoreboard, rect)
    }];
    let snap = merge_hud(&replaced, &elements, 854.0, 480.0);
    assert_eq!(snap.shift_for("fps"), (0.0, 0.0));
    assert!(snap.is_hidden(VanillaHudId::Scoreboard), "replaced counts as hidden");

    let empty = [MergeElement::new("fps", Rect::new(100.0, 100.0, 0.0, 20.0))];
    let measured = [footprint(VanillaHudId::Hotbar, rect)];
    assert_eq!(merge_hud(&measured, &empty, 854.0, 480.0).shift_for("fps"), (0.0, 0.0));

    let off = [MergeElement::new("fps", Rect::new(100.0, 100.0, 50.0, 20.0))
        .with_enabled(false)];
    assert_eq!(merge_hud(&measured, &off, 854.0, 480.0).shift_for("fps"), (0.0, 0.0));
}

#[test]
fn merge_master_switch_off_keeps_the_measurement() {
    let elements = [MergeElement::new("fps", Rect::new(100.0, 100.0, 50.0, 20.0))];
    let footprints = [footprint(VanillaHudId::Hotbar, Rect::new(120.0, 100.0, 40.0, 20.0))];
    let snap = merge_hud_with(&footprints, &elements, 854.0, 480.0, false);
    assert_eq!(snap.shift_for("fps"), (0.0, 0.0));
    assert!(snap.footprint(VanillaHudId::Hotbar).unwrap().visible);
}

#[test]
fn resolve_and_merge_writes_the_shift_back_into_the_offsets() {
    let cfg = HudLayoutConfig::new(2.0, 1.0, 854.0, 480.0);
    let specs = [HudElementSpec::new("FPS").with_size(56.0, 18.0)];
    // Resolved at scale 0.5 the element is (1, 1, 28, 9).
    let footprints = [footprint(VanillaHudId::Hotbar, Rect::new(10.0, 0.0, 20.0, 20.0))];
    let (shifted, snap) = resolve_and_merge(&specs, &[MergeMode::Move], &cfg, &footprints);
    assert_eq!(snap.shift_for("FPS"), (0.0, 19.0));
    close(shifted[0].dy, 19.0, "offset moved by the shift");
    close(shifted[0].dx, 0.0, "x untouched");
    let after = resolve_element(&shifted[0], &cfg).rect;
    close(after.y, 20.0, "clears the footprint bottom");
    assert!(!after.intersects(footprints[0].rect.unwrap()));
}

#[test]
fn apply_shift_adds_gui_units_directly() {
    let spec = HudElementSpec::new("x").with_offset(3.0, -2.0);
    let shifted = apply_shift(&spec, (5.0, 7.0));
    assert_eq!((shifted.dx, shifted.dy), (8.0, 5.0));
    assert_eq!((spec.dx, spec.dy), (3.0, -2.0), "input untouched");
}

// ---- editor --------------------------------------------------------------------------

fn bounds() -> Vec<ElementRect> {
    vec![
        ElementRect::new("a", Rect::new(10.0, 10.0, 100.0, 50.0)),
        ElementRect::new("b", Rect::new(50.0, 20.0, 100.0, 50.0)),
    ]
}

#[test]
fn hit_test_prefers_the_topmost_box() {
    let boxes = bounds();
    // Both contain the point; the later box draws on top and wins.
    assert_eq!(hit_test(&boxes, 60.0, 30.0, 0.0), Some(1));
    assert_eq!(hit_test(&boxes, 15.0, 15.0, 0.0), Some(0));
    assert_eq!(hit_test(&boxes, 500.0, 500.0, 0.0), None);
    // Edges count as inside.
    assert_eq!(hit_test(&boxes, 10.0, 10.0, 0.0), Some(0));
    assert_eq!(hit_test(&boxes, 150.0, 70.0, 0.0), Some(1));
    // Padding grows the grab box.
    assert_eq!(hit_test(&boxes, 5.0, 12.0, 8.0), Some(0));
    assert_eq!(hit_test(&boxes, 5.0, 12.0, 0.0), None);
    // Zero-size boxes never hit.
    let empty = vec![ElementRect::new("z", Rect::new(10.0, 10.0, 0.0, 10.0))];
    assert_eq!(hit_test(&empty, 10.0, 15.0, 8.0), None);
}

#[test]
fn snap_edge_threshold_is_two_pixels() {
    // Left edge of the dragged box against another box's left edge.
    let (adjust, guide) = snap_axis(Axis::Horizontal, 100.0, 50.0, 500.0, 500.0, &[(102.0, 4.0)]);
    close(adjust, 2.0, "2 px snaps");
    assert_eq!(guide, Some(102.0));

    let (adjust, guide) = snap_axis(Axis::Horizontal, 100.0, 50.0, 500.0, 500.0, &[(103.0, 4.0)]);
    close(adjust, 0.0, "3 px does not");
    assert_eq!(guide, None);
}

#[test]
fn snap_centre_threshold_is_five_pixels() {
    // Box centre 125 against another centre 129: 4 px, inside the 5 px centre band.
    let (adjust, guide) = snap_axis(Axis::Horizontal, 100.0, 50.0, 500.0, 500.0, &[(104.0, 50.0)]);
    close(adjust, 4.0, "4 px centre snaps");
    assert_eq!(guide, Some(129.0));

    // 6 px out: no snap from any candidate.
    let (adjust, guide) = snap_axis(Axis::Horizontal, 100.0, 50.0, 500.0, 500.0, &[(106.0, 4.0)]);
    close(adjust, 0.0, "6 px does not");
    assert_eq!(guide, None);
}

#[test]
fn snap_to_screen_centre() {
    // Vertical keeps the anchors at 2 / 225 / 448, clear of the 250 centre band.
    let (adjust, guide) = snap_axis(Axis::Vertical, 222.0, 50.0, 500.0, 500.0, &[]);
    close(adjust, 3.0, "centre 247 -> 250");
    assert_eq!(guide, Some(250.0));

    let (adjust, guide) = snap_axis(Axis::Vertical, 219.0, 50.0, 500.0, 500.0, &[]);
    close(adjust, 0.0, "6 px out of the centre band");
    assert_eq!(guide, None);
}

#[test]
fn snap_to_anchor_origin() {
    // TopLeft origin is 2; a dragged box at x 0 snaps onto it.
    let (adjust, guide) = snap_axis(Axis::Horizontal, 0.0, 100.0, 854.0, 480.0, &[]);
    close(adjust, 2.0, "left edge to PAD");
    assert_eq!(guide, Some(2.0));
}

#[test]
fn snap_equal_gap_is_two_pixels() {
    // Dragged right edge at 147, other box starts at 150: a 3 px gap becomes the
    // 2 px equal-gap line at 148.
    let (adjust, guide) = snap_axis(Axis::Horizontal, 127.0, 20.0, 500.0, 500.0, &[(150.0, 20.0)]);
    close(adjust, 1.0, "right edge 147 -> 148");
    assert_eq!(guide, Some(148.0));
}

#[test]
fn snap_rect_handles_both_axes_and_skips_self() {
    let others = vec![
        ElementRect::new("self", Rect::new(100.0, 100.0, 50.0, 20.0)),
        ElementRect::new("other", Rect::new(199.0, 400.0, 40.0, 30.0)),
    ];
    let rect = Rect::new(197.0, 398.0, 10.0, 10.0);
    let snap = snap_rect(rect, 800.0, 600.0, &others, "self");
    close(snap.adjust_x, 2.0, "x edge 197 -> 199");
    close(snap.adjust_y, 2.0, "y edge 398 -> 400");
    assert_eq!(snap.guide_x, Some(199.0));
    assert_eq!(snap.guide_y, Some(400.0));
    let moved = apply_snap(rect, snap);
    close(moved.x, 199.0, "applied x");
    close(moved.y, 400.0, "applied y");

    // Against itself nothing would snap; prove the self box was skipped.
    let alone = vec![ElementRect::new("self", rect)];
    let snap = snap_rect(rect, 800.0, 600.0, &alone, "self");
    assert_eq!((snap.guide_x, snap.guide_y), (None, None));
}

#[test]
fn clamp_keeps_two_pixels_on_screen() {
    let screen = (1920.0, 1080.0);
    assert_eq!(
        clamp_to_screen(Rect::new(-50.0, -50.0, 100.0, 20.0), screen.0, screen.1),
        Rect::new(2.0, 2.0, 100.0, 20.0)
    );
    assert_eq!(
        clamp_to_screen(Rect::new(1900.0, 1070.0, 100.0, 20.0), screen.0, screen.1),
        Rect::new(1818.0, 1058.0, 100.0, 20.0)
    );
    assert_eq!(
        clamp_to_screen(Rect::new(500.0, 500.0, 100.0, 20.0), screen.0, screen.1),
        Rect::new(500.0, 500.0, 100.0, 20.0)
    );
    // Bigger than the screen pins to the near margin instead of inverting.
    assert_eq!(
        clamp_to_screen(Rect::new(500.0, 500.0, 3000.0, 3000.0), screen.0, screen.1),
        Rect::new(2.0, 2.0, 3000.0, 3000.0)
    );
    // Corrupt values are sanitized into a valid rectangle.
    assert_eq!(
        clamp_to_screen(Rect::new(f32::NAN, f32::INFINITY, -4.0, f32::NAN), screen.0, screen.1),
        Rect::new(2.0, 2.0, 0.0, 0.0)
    );
    // The margin is a parameter.
    assert_eq!(
        clamp_to_screen_with_pad(Rect::new(-50.0, -50.0, 10.0, 10.0), 100.0, 100.0, 8.0),
        Rect::new(8.0, 8.0, 10.0, 10.0)
    );
}

#[test]
fn drag_threshold_is_three_pixels() {
    assert!(!passes_drag_threshold(2.9, -2.9));
    assert!(passes_drag_threshold(3.0, 0.0));
    assert!(passes_drag_threshold(0.0, -3.0));
    assert!(!passes_drag_threshold(f32::NAN, 0.0));
}

#[test]
fn closest_anchor_wraps_the_anchor_model() {
    assert_eq!(closest_anchor(10.0, 10.0, 854.0, 480.0), HudAnchor::TopLeft);
    assert_eq!(
        closest_anchor(843.0, 470.0, 854.0, 480.0),
        HudAnchor::BottomRight
    );
}
