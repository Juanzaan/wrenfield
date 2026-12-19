//! Software HUD rasterizer tests: blending, the rounded panel path, text,
//! anchor resolution at both reference resolutions, the Lunar defaults table
//! (read from disk at test time) and one golden full-frame hash.

use std::path::Path;

use ojbs_core::hud_layout::{CornerClip, HudAnchor, HudLayoutConfig, Rect};
use ojbs_render::font::{FontRenderer, TextStyle};
use ojbs_render::hud_raster::{
    blend, cardinal_direction, clock, fnv1a64, render_element, render_hud, roman, ArmourSlot,
    HudConfig, HudElementConfig, HudElementKind, HudFrameState, HudRaster, PotionEffect, TeamRow,
    FNV_OFFSET_BASIS,
};
use ojbs_render::RgbaImage;

const TTF: &[u8] = include_bytes!("data/MinecraftRegular.ttf");

fn raster(width: u32, height: u32) -> HudRaster {
    HudRaster::new(
        width,
        height,
        FontRenderer::from_ttf(TTF).expect("rasterise fixture font"),
    )
}

fn layout(width: f32, height: f32) -> HudLayoutConfig {
    HudLayoutConfig::new(1.0, 1.0, width, height)
}

fn lunar_defaults_json() -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../research/data/lunar-hud-defaults.json");
    std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("read {}: {error}", path.display()))
}

fn element(kind: HudElementKind) -> HudElementConfig {
    HudElementConfig::framework_default(kind)
}

fn alpha_at(r: &HudRaster, x: u32, y: u32) -> u8 {
    r.image().pixel(x, y).expect("in bounds")[3]
}

// ---- blending --------------------------------------------------------------------------

#[test]
fn blend_is_src_alpha_one_minus_src_alpha() {
    let opaque_blue = [0, 0, 255, 255];
    // Opaque source replaces.
    assert_eq!(blend(opaque_blue, [255, 0, 0, 255]), [255, 0, 0, 255]);
    // Transparent source leaves the destination.
    assert_eq!(blend(opaque_blue, [255, 0, 0, 0]), opaque_blue);
    // Half red over opaque blue: 255*128/255 = 128 red, 255*127/255 = 127 blue.
    assert_eq!(blend(opaque_blue, [255, 0, 0, 128]), [128, 0, 127, 255]);
    // Half white over transparent black accumulates coverage.
    assert_eq!(blend([0, 0, 0, 0], [255, 255, 255, 128]), [128, 128, 128, 128]);
    // Two half-alpha layers are three quarters opaque.
    assert_eq!(blend([0, 0, 0, 128], [0, 0, 0, 128]), [0, 0, 0, 192]);
}

#[test]
fn fnv1a64_known_vectors() {
    assert_eq!(fnv1a64(b""), FNV_OFFSET_BASIS);
    assert_eq!(fnv1a64(b"a"), 0xaf63_dc4c_8601_ec8c);
    assert_eq!(fnv1a64(b"foobar"), 0x8594_4171_f739_67e8);
}

// ---- rectangles and the rounded path ----------------------------------------------------

#[test]
fn fill_rect_clips_to_the_canvas_and_blends() {
    let mut r = raster(4, 4);
    r.fill_rect(Rect::new(1.0, 1.0, 2.0, 2.0), 0xFFFF_0000);
    assert_eq!(r.image().pixel(0, 0).unwrap(), [0, 0, 0, 0]);
    assert_eq!(r.image().pixel(1, 1).unwrap(), [255, 0, 0, 255]);
    assert_eq!(r.image().pixel(2, 2).unwrap(), [255, 0, 0, 255]);
    assert_eq!(r.image().pixel(3, 3).unwrap(), [0, 0, 0, 0]);

    // Off-canvas draws clip instead of panicking.
    r.fill_rect(Rect::new(-10.0, -10.0, 5.0, 5.0), 0xFFFF_FFFF);
    r.fill_rect(Rect::new(100.0, 100.0, 5.0, 5.0), 0xFFFF_FFFF);
    assert_eq!(r.filled_pixels(), 4);

    // Half white over opaque red lightens every channel.
    r.fill_rect(Rect::new(1.0, 1.0, 1.0, 1.0), 0x80FF_FFFF);
    assert_eq!(r.image().pixel(1, 1).unwrap(), [255, 128, 128, 255]);
}

#[test]
fn rounded_rect_carves_the_corners() {
    let mut r = raster(10, 10);
    r.fill_rounded_rect(Rect::new(0.0, 0.0, 10.0, 10.0), 4.0, 0xFFFF_FFFF, CornerClip::NONE);
    assert_eq!(alpha_at(&r, 0, 0), 0, "corner lies outside the quarter disc");
    assert_eq!(alpha_at(&r, 9, 0), 0);
    assert_eq!(alpha_at(&r, 0, 9), 0);
    assert_eq!(alpha_at(&r, 9, 9), 0);
    assert_eq!(alpha_at(&r, 0, 5), 255, "left edge mid-height is flat");
    assert_eq!(alpha_at(&r, 5, 0), 255, "top edge mid-width is flat");
    assert_eq!(alpha_at(&r, 5, 5), 255);
    assert_eq!(alpha_at(&r, 4, 4), 255, "inside the corner arc");
}

#[test]
fn rounded_rect_clipped_side_is_square() {
    let mut r = raster(10, 10);
    let clip = CornerClip {
        left: true,
        ..CornerClip::NONE
    };
    r.fill_rounded_rect(Rect::new(0.0, 0.0, 10.0, 10.0), 4.0, 0xFFFF_FFFF, clip);
    assert_eq!(alpha_at(&r, 0, 0), 255, "a clipped left corner fills square");
    assert_eq!(alpha_at(&r, 9, 0), 0, "the right corners still round");
}

#[test]
fn border_ring_leaves_the_interior() {
    let mut r = raster(12, 12);
    r.fill_rounded_rect(
        Rect::new(0.0, 0.0, 12.0, 12.0),
        4.0,
        0xFF00_0000,
        CornerClip::NONE,
    );
    r.stroke_rounded_rect(
        Rect::new(0.0, 0.0, 12.0, 12.0),
        4.0,
        1.0,
        0xFFFF_0000,
        CornerClip::NONE,
    );
    assert_eq!(r.image().pixel(0, 6).unwrap(), [255, 0, 0, 255], "left border");
    assert_eq!(r.image().pixel(6, 6).unwrap(), [0, 0, 0, 255], "interior");
}

// ---- text ------------------------------------------------------------------------------

#[test]
fn text_renders_pixels_inside_its_advance() {
    let mut r = raster(64, 32);
    let width = r.draw_text(2.0, 2.0, "Hello", TextStyle::new(0xFFFF_FFFF), 1.0);
    assert_eq!(width, r.text_width("Hello"));
    assert!(r.filled_pixels() > 0, "text left no ink");
    for y in 0..32u32 {
        for x in 0..64u32 {
            if alpha_at(&r, x, y) != 0 {
                assert!(x >= 2 && x < 2 + width as u32, "ink at {x} outside the box");
                assert!(y >= 2 && y < 2 + 9, "ink at {y} outside the line");
            }
        }
    }
}

#[test]
fn text_shadow_adds_ink_and_colour_codes_tint() {
    let mut plain = raster(64, 32);
    plain.draw_text(2.0, 2.0, "A", TextStyle::new(0xFFFF_FFFF), 1.0);
    let mut shadow = raster(64, 32);
    shadow.draw_text(2.0, 2.0, "A", TextStyle::new(0xFFFF_FFFF).shadow(true), 1.0);
    assert!(shadow.filled_pixels() > plain.filled_pixels());

    // §c is 0xFF5555: red dominant, green == blue on every lit pixel.
    let mut coloured = raster(64, 32);
    coloured.draw_text(2.0, 2.0, "§cA", TextStyle::new(0xFFFF_FFFF), 1.0);
    let mut lit = 0;
    for pixel in coloured.image().pixels.chunks_exact(4) {
        if pixel[3] == 0 {
            continue;
        }
        lit += 1;
        assert!(pixel[0] > pixel[1], "{pixel:?} is not red-dominant");
        assert_eq!(pixel[1], pixel[2], "{pixel:?} keeps the code's hue");
    }
    assert!(lit > 0);
}

#[test]
fn text_scale_doubles_the_advance_and_the_ink() {
    let mut one = raster(128, 64);
    let width_one = one.draw_text(0.0, 0.0, "AB", TextStyle::new(0xFFFF_FFFF), 1.0);
    let mut two = raster(128, 64);
    let width_two = two.draw_text(0.0, 0.0, "AB", TextStyle::new(0xFFFF_FFFF), 2.0);
    assert_eq!(width_two, width_one * 2);
    assert!(two.filled_pixels() > one.filled_pixels());
}

// ---- anchors and scale -----------------------------------------------------------------

fn anchored_rect(anchor: HudAnchor, width: f32, height: f32, screen: (f32, f32)) -> Rect {
    let mut config = element(HudElementKind::Watermark);
    config.anchor = anchor;
    config.layout(width, height, &layout(screen.0, screen.1)).rect
}

#[test]
fn anchor_positions_at_854x480() {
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
    for (anchor, (x, y)) in cases {
        let rect = anchored_rect(anchor, w, h, (854.0, 480.0));
        assert_eq!((rect.x, rect.y), (x, y), "{anchor:?}");
        assert_eq!((rect.w, rect.h), (w, h), "{anchor:?} size");
    }
}

#[test]
fn anchor_positions_at_1920x1080() {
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
    for (anchor, (x, y)) in cases {
        let rect = anchored_rect(anchor, w, h, (1920.0, 1080.0));
        assert_eq!((rect.x, rect.y), (x, y), "{anchor:?}");
    }
}

#[test]
fn scale_scales_the_rect_and_pins_the_anchor_edge() {
    let mut config = element(HudElementKind::Watermark);
    config.scale = 2.0;
    let resolved = config.layout(100.0, 20.0, &layout(854.0, 480.0));
    assert_eq!(resolved.scale, 2.0);
    assert_eq!(resolved.rect, Rect::new(4.0, 4.0, 200.0, 40.0));

    config.anchor = HudAnchor::BottomRight;
    let resolved = config.layout(100.0, 20.0, &layout(854.0, 480.0));
    assert_eq!(resolved.rect.x + resolved.rect.w, 854.0 - 2.0 * 2.0);
    assert_eq!(resolved.rect.y + resolved.rect.h, 480.0 - 2.0 * 2.0);
}

// ---- config ----------------------------------------------------------------------------

#[test]
fn config_reads_lunar_defaults_json() {
    let json = lunar_defaults_json();
    let config = HudConfig::from_lunar_defaults_json(&json).expect("Lunar defaults parse");

    let fps = config.element(HudElementKind::Fps).expect("FPS row");
    assert_eq!(fps.anchor, HudAnchor::TopLeft);
    assert_eq!((fps.dx, fps.dy, fps.scale), (0.0, 0.0, 1.0));
    assert!(!fps.enabled, "FPS ships disabled");
    assert!(fps.background, "null background keeps the framework default");
    assert!(!fps.border);
    assert!(fps.text_shadow);

    let coords = config.element(HudElementKind::Coordinates).expect("COORDINATES row");
    assert!(coords.enabled);
    assert_eq!(coords.anchor, HudAnchor::TopLeft);
    assert!(coords.background);
    assert_eq!(coords.background_colour, 0x6F00_0000);
    assert_eq!(coords.border_colour, 0x9F00_0000);
    assert_eq!(coords.border_thickness, 0.5);

    let direction = config.element(HudElementKind::Direction).expect("DIRECTION_HUD row");
    assert_eq!(direction.anchor, HudAnchor::TopCenter);
    assert!(!direction.background);
    assert!(!direction.text_shadow);

    let scoreboard = config.element(HudElementKind::Scoreboard).expect("SCOREBOARD row");
    assert_eq!(scoreboard.anchor, HudAnchor::MiddleRight);
    assert!(!scoreboard.text_shadow);

    let potions = config.element(HudElementKind::PotionEffects).expect("potion row");
    assert_eq!(potions.anchor, HudAnchor::MiddleLeft);

    let ping = config.element(HudElementKind::Ping).expect("PING_HUD row");
    assert!(ping.background);
    assert_eq!(ping.background_colour, 0x6F00_0000);

    assert!(HudConfig::from_lunar_defaults_json("not json").is_err());
}

#[test]
fn background_and_border_toggles_change_the_panel() {
    let state = HudFrameState {
        fps: 60,
        ..HudFrameState::default()
    };
    let layout = layout(854.0, 480.0);
    let mut config = element(HudElementKind::Fps);
    config.enabled = true;
    config.text_shadow = false;

    let mut text_only = raster(64, 32);
    config.background = false;
    config.border = false;
    render_element(&mut text_only, HudElementKind::Fps, &state, &config, &layout).unwrap();

    let mut with_background = raster(64, 32);
    config.background = true;
    render_element(&mut with_background, HudElementKind::Fps, &state, &config, &layout).unwrap();

    let mut with_border = raster(64, 32);
    config.border = true;
    config.border_colour = 0xFFFF_0000;
    render_element(&mut with_border, HudElementKind::Fps, &state, &config, &layout).unwrap();

    assert!(with_background.filled_pixels() > text_only.filled_pixels());
    let has_red = |r: &HudRaster| {
        r.image()
            .pixels
            .chunks_exact(4)
            .any(|pixel| pixel == [255, 0, 0, 255])
    };
    assert!(!has_red(&with_background));
    assert!(has_red(&with_border));
}

#[test]
fn empty_state_hides_dynamic_elements() {
    let state = HudFrameState::default();
    let layout = layout(854.0, 480.0);
    for kind in [
        HudElementKind::PotionEffects,
        HudElementKind::ArmourStatus,
        HudElementKind::Scoreboard,
        HudElementKind::TeamView,
        HudElementKind::Chat,
    ] {
        let mut r = raster(854, 480);
        let mut config = element(kind);
        config.enabled = true;
        assert!(
            render_element(&mut r, kind, &state, &config, &layout).is_none(),
            "{kind:?} has no content and must hide"
        );
        assert_eq!(r.filled_pixels(), 0, "{kind:?} drew something");
    }

    // Elements with always-present text still draw.
    let mut r = raster(854, 480);
    let mut config = element(HudElementKind::Fps);
    config.enabled = true;
    assert!(render_element(&mut r, HudElementKind::Fps, &state, &config, &layout).is_some());
}

// ---- blits and dumps -------------------------------------------------------------------

#[test]
fn blit_composites_and_clips() {
    let sprite = RgbaImage {
        width: 2,
        height: 2,
        pixels: vec![
            255, 0, 0, 255, // red, opaque
            0, 255, 0, 128, // green, half
            0, 0, 255, 255, // blue, opaque
            255, 255, 255, 0, // fully transparent
        ],
    };
    let mut r = raster(4, 4);
    r.blit(1, 1, &sprite);
    assert_eq!(r.image().pixel(1, 1).unwrap(), [255, 0, 0, 255]);
    assert_eq!(r.image().pixel(2, 1).unwrap(), [0, 128, 0, 128]);
    assert_eq!(r.image().pixel(1, 2).unwrap(), [0, 0, 255, 255]);
    assert_eq!(r.image().pixel(2, 2).unwrap(), [0, 0, 0, 0]);
    assert_eq!(r.filled_pixels(), 3);

    // Negative origin clips, no panic.
    r.blit(-1, -1, &sprite);
    assert_eq!(r.filled_pixels(), 3);
}

#[test]
fn bmp_dump_is_32_bit_bottom_up() {
    let mut r = raster(2, 2);
    r.fill_rect(Rect::new(0.0, 0.0, 2.0, 1.0), 0xFFFF_0000); // top row red
    r.fill_rect(Rect::new(0.0, 1.0, 2.0, 1.0), 0xFF00_00FF); // bottom row blue
    let bmp = r.to_bmp_bytes();
    assert_eq!(&bmp[0..2], b"BM");
    assert_eq!(
        u32::from_le_bytes(bmp[2..6].try_into().unwrap()) as usize,
        bmp.len()
    );
    assert_eq!(u32::from_le_bytes(bmp[10..14].try_into().unwrap()), 54);
    assert_eq!(i32::from_le_bytes(bmp[18..22].try_into().unwrap()), 2);
    assert_eq!(i32::from_le_bytes(bmp[22..26].try_into().unwrap()), 2);
    assert_eq!(u16::from_le_bytes(bmp[28..30].try_into().unwrap()), 32);
    // Bottom row first, BGRA: blue -> [255, 0, 0, 255].
    assert_eq!(&bmp[54..58], &[255, 0, 0, 255]);
    // Then the top row: red -> [0, 0, 255, 255].
    assert_eq!(&bmp[62..66], &[0, 0, 255, 255]);
    // Raw dump is the plain RGBA buffer.
    assert_eq!(r.to_rgba_bytes().len(), 2 * 2 * 4);
}

// ---- formatting helpers ----------------------------------------------------------------

#[test]
fn direction_and_effect_labels() {
    assert_eq!(cardinal_direction(0.0), "S");
    assert_eq!(cardinal_direction(90.0), "W");
    assert_eq!(cardinal_direction(180.0), "N");
    assert_eq!(cardinal_direction(270.0), "E");
    assert_eq!(cardinal_direction(-90.0), "E");
    assert_eq!(roman(1), "I");
    assert_eq!(roman(3), "III");
    assert_eq!(roman(4), "IV");
    assert_eq!(roman(12), "x12");
    assert_eq!(clock(90), "1:30");
    assert_eq!(clock(5), "0:05");
    assert_eq!(PotionEffect::new("Speed", 1, 90).label(), "Speed II 1:30");
    assert_eq!(ArmourSlot::new("Helmet", Some(12)).label(), "Helmet 12");
    assert_eq!(TeamRow::new("Blue", 0xFF).with_ping(20).label(), "Blue 20ms");
}

// ---- golden frame ----------------------------------------------------------------------

#[test]
fn golden_full_hud_frame() {
    let mut r = raster(854, 480);
    let mut config =
        HudConfig::from_lunar_defaults_json(&lunar_defaults_json()).expect("Lunar defaults");
    config.enable_all();
    // Spread the top-left stack so every element is visible in the frame.
    config.element_mut(HudElementKind::Cps).unwrap().dy = 12.0;
    config.element_mut(HudElementKind::Coordinates).unwrap().dy = 24.0;
    config.element_mut(HudElementKind::Ping).unwrap().dy = 60.0;

    let state = HudFrameState {
        fps: 143,
        cps: 7,
        coords: (123.4, 64.0, -87.6),
        yaw: 135.0,
        pitch: 12.5,
        ping: 23,
        armour: vec![
            ArmourSlot::new("Diamond Helmet", Some(364)),
            ArmourSlot::new("Netherite Boots", None),
        ],
        potions: vec![
            PotionEffect::new("Speed", 1, 90),
            PotionEffect::new("Fire Resistance", 0, 12).with_colour(0xFFFF_AA00),
        ],
        scoreboard_title: "SKYBLOCK".to_string(),
        scoreboard_lines: vec!["Purse: 12,345".to_string(), "Bits: 678".to_string()],
        team_rows: vec![
            TeamRow::new("Blue", 0xFF55_55FF).with_ping(20),
            TeamRow::new("Red", 0xFFFF_5555),
        ],
        chat_lines: vec!["<Steve> hello".to_string(), "[VIP] Alex joined.".to_string()],
    };

    let drawn = render_hud(&mut r, &state, &config, &layout(854.0, 480.0));
    assert_eq!(drawn.len(), HudElementKind::ALL.len(), "every element drew");

    // FNV-1a 64 over the full RGBA frame. Regenerate only for a deliberate
    // drawing change; the failure message carries the new value.
    let hash = r.pixel_hash();
    assert_eq!(hash, 0xa0f1_70e4_760c_1935, "golden changed: new hash {hash:#018x}");
}
