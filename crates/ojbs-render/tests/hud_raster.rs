//! Software HUD rasterizer tests: blending, the rounded panel path, text,
//! anchor resolution at both reference resolutions, the Lunar defaults table
//! (read from disk at test time) and one golden full-frame hash.

use std::path::Path;

use ojbs_core::hud_layout::{CornerClip, HudAnchor, HudLayoutConfig, Rect};
use ojbs_render::font::{FontRenderer, TextStyle};
use ojbs_render::hud_raster::{
    bearing_label, blend, cardinal_direction, clock, clock_label, combo_label, day_label, fov_label,
    fnv1a64, hurt_cam_label, item_physics_label, memory_label, momentum_label, playtime_label,
    potion_counter_label, pvp_lines, reach_label, render_element, render_hud, roman, stopwatch_label,
    totem_label, waila_lines, ArmourSlot, BossBar, Cooldown, HudConfig, HudElementConfig,
    HudElementKind, HudFrameState, HudRaster, ItemSlot, JumpTiming, Keystroke, Locator, MapMarker,
    Marker, Nametag, PotionEffect, PvpStats, Subtitle, TeamRow, TooltipPreview, WailaInfo, Waypoint,
    BOSS_BAR_HEIGHT, BOSS_BAR_WIDTH, FNV_OFFSET_BASIS, SLOT_SIZE,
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
    assert!(ping.brackets, "PING_HUD ships with brackets");
    assert_eq!(ping.ping_icon_colour, 0xFF00_FF1B);

    let clock = config.element(HudElementKind::Clock).expect("CLOCK row");
    assert_eq!(clock.anchor, HudAnchor::TopRight);
    assert!(!clock.military_time);
    assert!(clock.show_ampm);

    let cooldowns = config.element(HudElementKind::Cooldowns).expect("COOLDOWNS row");
    assert_eq!(cooldowns.anchor, HudAnchor::BottomCenterLeft);
    assert!(cooldowns.enabled);

    let minimap = config.element(HudElementKind::Minimap).expect("MINIMAP row");
    assert_eq!(minimap.anchor, HudAnchor::TopRight);
    assert_eq!((minimap.map_width, minimap.map_height), (8.0, 8.0));
    assert!(minimap.border);

    let graph = config
        .element(HudElementKind::KnockbackGroundGraph)
        .expect("KNOCKBACK_GROUND_GRAPH row");
    assert_eq!((graph.dx, graph.dy), (70.0, 70.0));
    assert_eq!((graph.graph_width, graph.graph_height), (80.0, 40.0));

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

// ---- the extended Lunar element set ----------------------------------------------------

/// The elements added with the Lunar element-set extension: the first
/// fourteen filled out the framework set, the rest complete Lunar's inventory.
const NEW_ELEMENTS: [HudElementKind; 44] = [
    HudElementKind::BossBar,
    HudElementKind::ActionBar,
    HudElementKind::Title,
    HudElementKind::Crosshair,
    HudElementKind::TabList,
    HudElementKind::WaypointList,
    HudElementKind::PotionTimers,
    HudElementKind::Keystrokes,
    HudElementKind::Combo,
    HudElementKind::Reach,
    HudElementKind::Playtime,
    HudElementKind::Memory,
    HudElementKind::DayCounter,
    HudElementKind::ServerAddress,
    HudElementKind::Clock,
    HudElementKind::HurtCam,
    HudElementKind::ItemPhysics,
    HudElementKind::Cooldowns,
    HudElementKind::WeatherChanger,
    HudElementKind::ItemCounter,
    HudElementKind::Saturation,
    HudElementKind::PotionCounter,
    HudElementKind::Momentum,
    HudElementKind::Fov,
    HudElementKind::InventoryMod,
    HudElementKind::Nametag,
    HudElementKind::TooltipPreview,
    HudElementKind::PvpInfo,
    HudElementKind::Stopwatch,
    HudElementKind::Markers,
    HudElementKind::LocatorBar,
    HudElementKind::Minimap,
    HudElementKind::Waila,
    HudElementKind::AudioSubtitles,
    HudElementKind::KnockbackGroundGraph,
    HudElementKind::KnockbackJumpTiming,
    HudElementKind::CosmeticsDebug,
    HudElementKind::Bedwars,
    HudElementKind::Skyblock,
    HudElementKind::ReplayIndicator,
    HudElementKind::Totem,
    HudElementKind::StickyNotes,
    HudElementKind::HotbarCustomizer,
    HudElementKind::InventoryHud,
];

/// One frame of every kind of data the extended elements read.
fn populated_state() -> HudFrameState {
    HudFrameState {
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
            PotionEffect::new("Speed", 1, 90).with_total(180),
            PotionEffect::new("Fire Resistance", 0, 12)
                .with_colour(0xFFFF_AA00)
                .with_total(60),
        ],
        scoreboard_title: "SKYBLOCK".to_string(),
        scoreboard_lines: vec!["Purse: 12,345".to_string(), "Bits: 678".to_string()],
        team_rows: vec![
            TeamRow::new("Blue", 0xFF55_55FF)
                .with_ping(20)
                .with_distance(12)
                .with_health(18),
            TeamRow::new("Red", 0xFFFF_5555),
        ],
        chat_lines: vec!["<Steve> hello".to_string(), "[VIP] Alex joined.".to_string()],
        boss_bar: Some(BossBar::new("Ender Dragon", 0.72, 0xFFAA_00AA)),
        action_bar: "You cannot build here.".to_string(),
        title: "Victory".to_string(),
        subtitle: "Round 3".to_string(),
        tab_header: "SKYBLOCK".to_string(),
        tab_footer: "24 players".to_string(),
        tab_rows: vec![
            TeamRow::new("Steve", 0xFFFF_FFFF).with_ping(23),
            TeamRow::new("Alex", 0xFF55_FF55).with_ping(120),
        ],
        waypoints: vec![
            Waypoint::new("Spawn", 42, 0xFF55_FFFF),
            Waypoint::new("Dungeon", 130, 0xFFFF_55FF),
        ],
        keystrokes: vec![
            Keystroke::new("W", true),
            Keystroke::new("A", false),
            Keystroke::new("S", true),
            Keystroke::new("D", false),
            Keystroke::new("SPACE", false),
        ],
        combo: 4,
        reach: 3.21,
        playtime_secs: 3725,
        memory_used_mb: 512,
        day: 42,
        server_address: "play.example.net".to_string(),
        clock_secs: 14 * 3600 + 5 * 60 + 9,
        hurt_ticks: 6,
        hurt_intensity: 0.8,
        dropped_items: 3,
        weather_rain: 0.75,
        weather_thunder: 0.25,
        nametags: vec![
            Nametag::new("Steve", 12, 0xFFFF_FFFF).with_health(18),
            Nametag::new("Alex", 34, 0xFF55_FF55),
        ],
        markers: vec![
            Marker::new("Spawn", 45.0, 42, 0xFF55_FFFF),
            Marker::new("Dungeon", 210.0, 130, 0xFFFF_55FF),
        ],
        locators: vec![
            Locator::new("Steve", -60.0, 0xFF55_55FF),
            Locator::new("Alex", 30.0, 0xFF55_FF55),
        ],
        bedwars_rows: vec!["Red 120 HP".to_string(), "Blue 80 HP".to_string()],
        skyblock_rows: vec!["Speed 240".to_string(), "Angle 12.5".to_string()],
        knockback_samples: vec![0.4, 0.9, 0.6, 1.2, 0.8],
        jump_timing: Some(JumpTiming::new(120, 90)),
        totems: 2,
        sticky_notes: vec!["buy arrows".to_string(), "queue 5".to_string()],
        subtitles: vec![
            Subtitle::new("Creeper hisses", 180.0),
            Subtitle::new("Door creaks", 90.0),
        ],
        replay_recording: true,
        replay_secs: 83,
        inventory_items: (0..36)
            .map(|index| {
                let slot = ItemSlot::new(format!("Item{}", index + 1), (index % 8 + 1) as u32);
                if index % 9 == 0 {
                    slot.highlighted()
                } else {
                    slot
                }
            })
            .collect(),
        minimap_entities: vec![
            MapMarker::new(12.0, -8.0, 0xFFFF_0000),
            MapMarker::new(-20.0, 16.0, 0xFF00_FF00),
        ],
        biome: "plains".to_string(),
        waila: Some(
            WailaInfo::new("Diamond Ore", (10, 64, -3))
                .with_tool("Iron Pickaxe")
                .with_break_ticks(15)
                .with_light(12),
        ),
        pvp: PvpStats::new(16.5, 20.0, 7.0, 1.5),
        stopwatch_ms: 83_456,
        stopwatch_running: true,
        fov: 70.0,
        cooldowns: vec![
            Cooldown::new("Ender Pearl", 800, 1000).with_colour(0xFF00_FFFF),
            Cooldown::new("Golden Apple", 2500, 3000),
        ],
        item_counts: vec![("Diamond".to_string(), 64), ("Arrow".to_string(), 128)],
        saturation: 12.5,
        velocity: (2.4, 0.0, 1.8),
        tooltip: Some(
            TooltipPreview::new("Diamond Sword")
                .with_lines(["Sharpness V", "Durability 1561 / 1561"]),
        ),
        cosmetics_debug: vec!["Cape: none".to_string(), "Wings: none".to_string()],
    }
}

fn lunar_config() -> HudConfig {
    HudConfig::from_lunar_defaults_json(&lunar_defaults_json()).expect("Lunar defaults parse")
}

fn element_defaults(kind: HudElementKind) -> HudElementConfig {
    lunar_config().element(kind).expect("element row").clone()
}

/// Independent oracle for the anchor model: the origin by anchor family plus
/// the stored offset, at scale 1.
fn expected_origin(
    anchor: HudAnchor,
    screen: (f32, f32),
    w: f32,
    h: f32,
    dx: f32,
    dy: f32,
) -> (f32, f32) {
    let x = match anchor {
        HudAnchor::BottomCenterLeft => screen.0 / 2.0 - w + 30.0,
        HudAnchor::BottomCenterRight => screen.0 / 2.0 - 30.0,
        HudAnchor::TopLeft | HudAnchor::MiddleLeft | HudAnchor::BottomLeft => 2.0,
        HudAnchor::TopCenter | HudAnchor::MiddleCenter => screen.0 / 2.0 - w / 2.0,
        _ => screen.0 - w - 2.0,
    };
    let y = match anchor {
        HudAnchor::TopLeft | HudAnchor::TopCenter | HudAnchor::TopRight => 2.0,
        HudAnchor::MiddleLeft | HudAnchor::MiddleCenter | HudAnchor::MiddleRight => {
            screen.1 / 2.0 - h / 2.0
        }
        _ => screen.1 - h - 2.0,
    };
    (x + dx, y + dy)
}

fn render_one(
    kind: HudElementKind,
    state: &HudFrameState,
    config: &HudElementConfig,
    screen: (u32, u32),
) -> (HudRaster, ojbs_core::hud_layout::ElementLayout) {
    let mut r = raster(screen.0, screen.1);
    let resolved = render_element(
        &mut r,
        kind,
        state,
        config,
        &layout(screen.0 as f32, screen.1 as f32),
    )
    .unwrap_or_else(|| panic!("{} hid with populated state", kind.id()));
    (r, resolved)
}

#[test]
fn new_elements_draw_ink() {
    let state = populated_state();
    for kind in NEW_ELEMENTS {
        let mut config = element_defaults(kind);
        config.enabled = true;
        config.background = false;
        config.border = false;
        let (r, _) = render_one(kind, &state, &config, (854, 480));
        assert!(r.filled_pixels() > 0, "{} drew nothing", kind.id());
    }
}

#[test]
fn new_elements_anchor_at_854x480_and_1920x1080() {
    let state = populated_state();
    for kind in NEW_ELEMENTS {
        let mut config = element_defaults(kind);
        config.enabled = true;
        for screen in [(854u32, 480u32), (1920, 1080)] {
            let (_, resolved) = render_one(kind, &state, &config, screen);
            let expected = expected_origin(
                config.anchor,
                (screen.0 as f32, screen.1 as f32),
                resolved.width,
                resolved.height,
                config.dx,
                config.dy,
            );
            assert_eq!(
                (resolved.rect.x, resolved.rect.y),
                expected,
                "{} at {}x{}",
                kind.id(),
                screen.0,
                screen.1
            );
        }
    }
}

#[test]
fn new_elements_background_and_border_toggles() {
    let state = populated_state();
    for kind in NEW_ELEMENTS {
        let mut config = element_defaults(kind);
        config.enabled = true;
        config.text_shadow = false;

        config.background = false;
        config.border = false;
        let (text_only, _) = render_one(kind, &state, &config, (854, 480));

        config.background = true;
        let (with_background, _) = render_one(kind, &state, &config, (854, 480));
        assert!(
            with_background.filled_pixels() > text_only.filled_pixels(),
            "{} background added nothing",
            kind.id()
        );

        config.border = true;
        config.border_thickness = 1.0;
        config.border_colour = 0xFFFF_0000;
        let (with_border, _) = render_one(kind, &state, &config, (854, 480));
        let has_red = with_border
            .image()
            .pixels
            .chunks_exact(4)
            .any(|pixel| pixel == [255, 0, 0, 255]);
        assert!(has_red, "{} border did not draw", kind.id());
    }
}

#[test]
fn new_elements_ink_stays_inside_the_content_box() {
    let state = populated_state();
    for kind in NEW_ELEMENTS {
        let mut config = element_defaults(kind);
        config.enabled = true;
        config.background = false;
        config.border = false;
        let (r, resolved) = render_one(kind, &state, &config, (854, 480));
        let bounds = resolved.rect.inflate(2.0);
        for y in 0..r.height() {
            for x in 0..r.width() {
                if alpha_at(&r, x, y) == 0 {
                    continue;
                }
                assert!(
                    bounds.contains(x as f32 + 0.5, y as f32 + 0.5),
                    "{} ink at ({x}, {y}) outside {:?}",
                    kind.id(),
                    bounds
                );
            }
        }
    }
}

#[test]
fn empty_state_hides_new_dynamic_elements() {
    let state = HudFrameState::default();
    let layout = layout(854.0, 480.0);
    for kind in [
        HudElementKind::BossBar,
        HudElementKind::ActionBar,
        HudElementKind::Title,
        HudElementKind::TabList,
        HudElementKind::WaypointList,
        HudElementKind::PotionTimers,
        HudElementKind::Keystrokes,
        HudElementKind::Combo,
        HudElementKind::ServerAddress,
        HudElementKind::Nametag,
        HudElementKind::Markers,
        HudElementKind::LocatorBar,
        HudElementKind::Bedwars,
        HudElementKind::Skyblock,
        HudElementKind::KnockbackGroundGraph,
        HudElementKind::KnockbackJumpTiming,
        HudElementKind::StickyNotes,
        HudElementKind::AudioSubtitles,
        HudElementKind::Waila,
        HudElementKind::TooltipPreview,
        HudElementKind::Cooldowns,
        HudElementKind::ItemCounter,
        HudElementKind::InventoryMod,
        HudElementKind::HotbarCustomizer,
        HudElementKind::InventoryHud,
        HudElementKind::ReplayIndicator,
        HudElementKind::CosmeticsDebug,
    ] {
        let mut r = raster(854, 480);
        let mut config = element_defaults(kind);
        config.enabled = true;
        assert!(
            render_element(&mut r, kind, &state, &config, &layout).is_none(),
            "{kind:?} has no content and must hide"
        );
        assert_eq!(r.filled_pixels(), 0, "{kind:?} drew something");
    }
    // Always-present widgets and counters still draw.
    for kind in [
        HudElementKind::Crosshair,
        HudElementKind::Reach,
        HudElementKind::Playtime,
        HudElementKind::Memory,
        HudElementKind::DayCounter,
        HudElementKind::Clock,
        HudElementKind::HurtCam,
        HudElementKind::ItemPhysics,
        HudElementKind::WeatherChanger,
        HudElementKind::Saturation,
        HudElementKind::PotionCounter,
        HudElementKind::Momentum,
        HudElementKind::Fov,
        HudElementKind::Stopwatch,
        HudElementKind::Totem,
        HudElementKind::PvpInfo,
        HudElementKind::Minimap,
    ] {
        let mut r = raster(854, 480);
        let mut config = element_defaults(kind);
        config.enabled = true;
        assert!(
            render_element(&mut r, kind, &state, &config, &layout).is_some(),
            "{kind:?} should draw without world data"
        );
    }
}

#[test]
fn boss_bar_is_182x5_and_fills_by_progress() {
    let mut config = element_defaults(HudElementKind::BossBar);
    config.enabled = true;
    config.background = false;
    config.border = false;
    let state = HudFrameState {
        boss_bar: Some(BossBar::new("Boss", 0.5, 0xFFFF_0000)),
        ..HudFrameState::default()
    };
    let (r, resolved) = render_one(HudElementKind::BossBar, &state, &config, (854, 480));
    assert_eq!(resolved.width, BOSS_BAR_WIDTH);
    assert_eq!(resolved.height, 9.0 + BOSS_BAR_HEIGHT + 2.0);
    let red = r
        .image()
        .pixels
        .chunks_exact(4)
        .filter(|pixel| *pixel == [255, 0, 0, 255])
        .count();
    assert_eq!(
        red,
        (BOSS_BAR_WIDTH as usize / 2) * BOSS_BAR_HEIGHT as usize,
        "half progress fills half the 182x5 track"
    );
}

#[test]
fn crosshair_draws_four_arms_and_a_dot() {
    let mut config = HudElementConfig::framework_default(HudElementKind::Crosshair);
    config.enabled = true;
    config.background = false;
    config.border = false;
    assert_eq!(config.crosshair_size, 4.0);
    assert_eq!(config.crosshair_gap, 0.0);
    assert_eq!(config.crosshair_thickness, 1.0);
    assert!(config.crosshair_dot);
    let (r, resolved) = render_one(
        HudElementKind::Crosshair,
        &HudFrameState::default(),
        &config,
        (854, 480),
    );
    assert_eq!((resolved.width, resolved.height), (9.0, 9.0));
    // Four 4 px arms; with no gap the centre dot overlaps the arm pixels.
    assert_eq!(r.filled_pixels(), 4 * 4 - 1);

    // A one-pixel gap separates the dot from the arms.
    config.crosshair_gap = 1.0;
    let (r, resolved) = render_one(
        HudElementKind::Crosshair,
        &HudFrameState::default(),
        &config,
        (854, 480),
    );
    assert_eq!((resolved.width, resolved.height), (11.0, 11.0));
    assert_eq!(r.filled_pixels(), 4 * 4 + 1);
}

#[test]
fn keystrokes_use_the_pressed_colour() {
    let mut config = element_defaults(HudElementKind::Keystrokes);
    config.enabled = true;
    config.background = false;
    config.border = false;
    config.pressed_colour = 0xFFFF_0000;
    assert_eq!(config.box_size, 18.0, "boxSize comes from the Lunar table");
    let state = HudFrameState {
        keystrokes: vec![Keystroke::new("W", true), Keystroke::new("A", false)],
        ..HudFrameState::default()
    };
    let (r, resolved) = render_one(HudElementKind::Keystrokes, &state, &config, (854, 480));
    assert_eq!(resolved.width, 18.0 * 3.0 + 2.0);
    let red = r
        .image()
        .pixels
        .chunks_exact(4)
        .filter(|pixel| *pixel == [255, 0, 0, 255])
        .count();
    assert!(red > 0, "the pressed key has no pressed-colour pixels");
    // The unpressed key keeps the panel fill.
    let panel = r
        .image()
        .pixels
        .chunks_exact(4)
        .filter(|pixel| *pixel == [0, 0, 0, 111])
        .count();
    assert!(panel > 0, "the unpressed key has no panel fill");
}

#[test]
fn potion_timer_bar_tracks_the_remaining_fraction() {
    let effect = PotionEffect::new("Speed", 0, 30).with_total(60);
    assert_eq!(effect.progress(), 0.5);
    assert_eq!(PotionEffect::new("Speed", 0, 30).progress(), 1.0);

    let mut config = HudElementConfig::framework_default(HudElementKind::PotionTimers);
    config.enabled = true;
    config.background = false;
    config.border = false;
    let state = HudFrameState {
        potions: vec![effect],
        ..HudFrameState::default()
    };
    let (r, resolved) = render_one(HudElementKind::PotionTimers, &state, &config, (854, 480));
    assert_eq!(resolved.height, 9.0 + 3.0);
    let bar_y = resolved.rect.y as u32 + 9;
    let fill: usize = (bar_y..bar_y + 2)
        .map(|y| {
            (0..r.width())
                .filter(|&x| r.image().pixel(x, y).unwrap() == [255, 255, 255, 255])
                .count()
        })
        .sum();
    assert_eq!(
        fill,
        (resolved.width as usize / 2) * 2,
        "half the timer remains, half the bar is filled"
    );
}

#[test]
fn tab_list_stacks_header_rows_and_footer() {
    let mut config = HudElementConfig::framework_default(HudElementKind::TabList);
    config.enabled = true;
    config.background = false;
    config.border = false;
    let state = HudFrameState {
        tab_header: "HEADER".to_string(),
        tab_footer: "FOOTER".to_string(),
        tab_rows: vec![
            TeamRow::new("Steve", 0xFFFF_FFFF).with_ping(23),
            TeamRow::new("Alex", 0xFFFF_FFFF).with_ping(120),
        ],
        ..HudFrameState::default()
    };
    let (_, resolved) = render_one(HudElementKind::TabList, &state, &config, (854, 480));
    assert_eq!(resolved.height, 4.0 * 9.0, "header + 2 rows + footer");
}

#[test]
fn element_labels_format_like_the_game() {
    assert_eq!(playtime_label(0), "0s");
    assert_eq!(playtime_label(42), "42s");
    assert_eq!(playtime_label(309), "5m 09s");
    assert_eq!(playtime_label(3725), "1h 02m");
    assert_eq!(memory_label(512), "512 MB");
    assert_eq!(day_label(42), "Day 42");
    assert_eq!(combo_label(4), "Combo: 4");
    assert_eq!(reach_label(3.21), "3.21 blocks");
    assert_eq!(reach_label(f32::NAN), "0.00 blocks");
    assert_eq!(Waypoint::new("Spawn", 42, 0xFF).label(), "Spawn 42m");
    assert_eq!(
        TeamRow::new("Blue", 0xFF)
            .with_ping(20)
            .with_distance(12)
            .with_health(18)
            .label(),
        "Blue 20ms 12m 18hp"
    );
}

#[test]
fn extended_element_labels_format_like_the_game() {
    assert_eq!(clock_label(14 * 3600 + 5 * 60 + 9, false, true), "2:05 PM");
    assert_eq!(clock_label(14 * 3600 + 5 * 60, true, false), "14:05");
    assert_eq!(clock_label(0, false, true), "12:00 AM");
    assert_eq!(clock_label(12 * 3600, false, true), "12:00 PM");
    assert_eq!(clock_label(86_400 + 60, true, false), "00:01");
    assert_eq!(hurt_cam_label(6, 0.8), "Hurt 6t 0.80x");
    assert_eq!(item_physics_label(3, 0.5), "Items 3 Spin 0.50");
    assert_eq!(potion_counter_label(3), "3 Potions");
    assert_eq!(momentum_label((3.0, 0.0, 4.0)), "Speed 5.00 b/s");
    assert_eq!(momentum_label((f64::NAN, 0.0, 4.0)), "Speed 4.00 b/s");
    assert_eq!(fov_label(70.0), "FOV: 70");
    assert_eq!(stopwatch_label(83_456, true), "01:23.456");
    assert_eq!(stopwatch_label(83_456, false), "01:23.456 (paused)");
    assert_eq!(totem_label(2), "Totem x2");
    assert_eq!(bearing_label(0.0), "N");
    assert_eq!(bearing_label(90.0), "E");
    assert_eq!(bearing_label(225.0), "SW");
    assert_eq!(Marker::new("Spawn", 45.0, 42, 0xFF).label(), "NE Spawn 42m");
    assert_eq!(
        Subtitle::new("Creeper hisses", 180.0).label(),
        "S Creeper hisses"
    );
    assert_eq!(Cooldown::new("Pearl", 500, 1000).progress(), 0.5);
    assert_eq!(Cooldown::new("Pearl", 500, 1000).remaining_label(), "0.5s");
    assert_eq!(Cooldown::new("Pearl", 500, 0).progress(), 1.0);
}

#[test]
fn waila_and_pvp_rows_are_bounded_to_their_fields() {
    let info = WailaInfo::new("Stone", (0, 1, 2))
        .with_tool("Pickaxe")
        .with_break_ticks(10)
        .with_light(7);
    let lines = waila_lines(Some(&info));
    assert_eq!(lines.len(), 4);
    assert_eq!(lines[0].text, "Stone");
    assert_eq!(lines[1].text, "0, 1, 2");
    assert_eq!(lines[2].text, "Pickaxe (0.5s)");
    assert_eq!(lines[3].text, "Light 7");
    assert!(waila_lines(None).is_empty());

    let pvp = pvp_lines(&PvpStats::new(16.5, 20.0, 7.0, 1.5));
    assert_eq!(pvp[0].text, "Health 16.5/20.0");
    assert_eq!(pvp[1].text, "Melee 7.0");
    assert_eq!(pvp[2].text, "Projectile 1.5");
}

#[test]
fn ping_icon_mode_draws_bars_and_bracket_colour() {
    let state = HudFrameState {
        ping: 320,
        ..HudFrameState::default()
    };
    let mut text_config = element(HudElementKind::Ping);
    text_config.enabled = true;
    text_config.background = false;
    text_config.border = false;
    text_config.brackets = true;
    text_config.ping_bracket_colour = 0xFFFF_0000;
    let (text_only, text_layout) =
        render_one(HudElementKind::Ping, &state, &text_config, (854, 480));

    let mut icon_config = text_config.clone();
    icon_config.ping_icon_mode = true;
    let (with_icon, icon_layout) =
        render_one(HudElementKind::Ping, &state, &icon_config, (854, 480));

    assert!(icon_layout.width > text_layout.width, "the icon adds width");
    assert!(
        with_icon.filled_pixels() > text_only.filled_pixels(),
        "the icon adds ink"
    );
    // 320 ms is in the <600 tier: three of the five bars fill.
    assert_eq!(ojbs_render::hud_raster::ping_tier(320), 3);
    let red = text_only
        .image()
        .pixels
        .chunks_exact(4)
        .filter(|pixel| pixel[3] > 0 && pixel[0] > 0 && pixel[1] == 0 && pixel[2] == 0)
        .count();
    assert!(red > 0, "bracket colour drew no pixels");
}

#[test]
fn inventory_elements_use_the_slot_grid() {
    let state = populated_state();
    let mut config = element(HudElementKind::HotbarCustomizer);
    config.enabled = true;
    config.background = false;
    config.border = false;
    let (_, resolved) = render_one(HudElementKind::HotbarCustomizer, &state, &config, (854, 480));
    assert_eq!(resolved.height, SLOT_SIZE);
    assert_eq!(resolved.width, 9.0 * SLOT_SIZE + 8.0);

    let mut config = element(HudElementKind::InventoryHud);
    config.enabled = true;
    config.background = false;
    config.border = false;
    let (_, resolved) = render_one(HudElementKind::InventoryHud, &state, &config, (854, 480));
    assert_eq!(resolved.height, 3.0 * SLOT_SIZE + 2.0);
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

    let state = populated_state();

    let drawn = render_hud(&mut r, &state, &config, &layout(854.0, 480.0));
    assert_eq!(drawn.len(), HudElementKind::ALL.len(), "every element drew");

    // FNV-1a 64 over the full RGBA frame. Regenerate only for a deliberate
    // drawing change; the failure message carries the new value.
    //
    // 2026-12-19: updated from 0xa0f170e4760c1935 because the element set grew
    // from 11 to 25 kinds (boss bar, action bar, title, crosshair, tab list,
    // waypoints, potion timers, keystrokes, combo, reach, playtime, memory, day
    // counter, server address) and the golden state now feeds all of them.
    //
    // 2026-12-20: updated from 0x25c65bb192dcc1a0 because the element set grew
    // from 25 to 55 kinds (the rest of Lunar's inventory: clock, hurt cam, item
    // physics, cooldowns, weather, item counter, saturation, potion counter,
    // momentum, FOV, inventory mod/HUD, nametags, tooltip, PvP info, stopwatch,
    // markers, locator bar, minimap, WAILA, subtitles, knockback graph/timing,
    // cosmetics debug, Bedwars/SkyBlock rows, replay indicator, totem, sticky
    // notes, hotbar customizer) and Ping now draws Lunar's split bracket and
    // optional five-bar icon.
    // 2026-12-20: updated from 0x9b17_fbda_75d2_3f32 because the boss bar row
    // grew from 15 to 16 px to match Java's Bossbar.Data 16 px row (parity).
    let hash = r.pixel_hash();
    assert_eq!(hash, 0x9ebe_7e7d_a769_60da, "golden changed: new hash {hash:#018x}");
}

// ---- per-element golden hashes ---------------------------------------------------------

/// FNV-1a 64 over the full 320x200 RGBA frame of one element, rendered from
/// [`populated_state`] with that element's Lunar row (or framework fallback),
/// `enabled = true`, and the row's own background/border settings.
///
/// Regenerate only for a deliberate drawing change: run the test, take the new
/// value from the failure message, and record why in the commit.
const ELEMENT_GOLDEN: [(HudElementKind, u64); 55] = [
    (HudElementKind::Watermark, 0x0271_6e88_baba_4dc3),
    (HudElementKind::Fps, 0x651c_8f38_0ebb_ce45),
    (HudElementKind::Cps, 0xade3_7a2b_af9f_97fd),
    (HudElementKind::Coordinates, 0xdf18_c2ae_5d56_f3ca),
    (HudElementKind::Direction, 0xad8f_412a_2eac_f285),
    // 2026-12-20: Ping is a widget now, drawing the bracket/number split and the
    // optional five-bar icon instead of one pre-bracketed text line.
    (HudElementKind::Ping, 0x27ed_0b73_9433_7aed),
    (HudElementKind::PotionEffects, 0x7b65_fa23_da6c_6bbc),
    (HudElementKind::ArmourStatus, 0x899b_2ed0_ac2a_8eb7),
    (HudElementKind::Scoreboard, 0xdb14_0ea8_ea3e_b007),
    (HudElementKind::TeamView, 0xc81a_6536_90b1_4a3d),
    (HudElementKind::Chat, 0x24b7_8b50_e4dc_97e1),
    (HudElementKind::BossBar, 0xe5a0_f6c8_3b64_ff12), // 2026-12-20: height 15->16 px (parity with Java Bossbar.Data 16px row)
    (HudElementKind::ActionBar, 0x57a4_a661_9972_d2b7),
    (HudElementKind::Title, 0x0fa1_4ff9_fe84_8e7a),
    (HudElementKind::Crosshair, 0xd1eb_bade_f7dd_a3dc),
    (HudElementKind::TabList, 0xfa83_4c53_2533_a994),
    (HudElementKind::WaypointList, 0xa6aa_542a_6d08_67a1),
    (HudElementKind::PotionTimers, 0x130b_0895_564d_8540),
    (HudElementKind::Keystrokes, 0x0de6_305d_c873_74e4),
    (HudElementKind::Combo, 0x7079_a30b_c135_ac00),
    (HudElementKind::Reach, 0xd510_4f4c_b830_cfd0),
    (HudElementKind::Playtime, 0xfedd_644c_7c7e_d250),
    (HudElementKind::Memory, 0xd0ed_c4fa_d784_93fe),
    (HudElementKind::DayCounter, 0x8c6a_f525_24cf_f8e0),
    (HudElementKind::ServerAddress, 0x2370_a841_35c7_0af1),
    (HudElementKind::Clock, 0x736b_ebef_4dc7_3e2e),
    (HudElementKind::HurtCam, 0xae0c_b0db_32b4_b9b4),
    (HudElementKind::ItemPhysics, 0x542c_002a_b556_808e),
    (HudElementKind::Cooldowns, 0x0714_9bb1_92e2_7aea),
    (HudElementKind::WeatherChanger, 0x14ec_e4d4_1736_e7c9),
    (HudElementKind::ItemCounter, 0x9167_2b51_bbfd_ed2d),
    (HudElementKind::Saturation, 0x6222_31ee_693d_9462),
    (HudElementKind::PotionCounter, 0x0853_67e8_6806_0060),
    (HudElementKind::Momentum, 0x8bfb_003f_656f_7299),
    (HudElementKind::Fov, 0xa99f_248d_2116_f9e0),
    (HudElementKind::InventoryMod, 0x6dfe_844c_2686_dd16),
    (HudElementKind::Nametag, 0x5dd6_60a2_60a1_0d02),
    (HudElementKind::TooltipPreview, 0x7c17_8bc3_92cf_b9dc),
    (HudElementKind::PvpInfo, 0x38c6_4feb_b151_99c6),
    (HudElementKind::Stopwatch, 0xb29c_f945_98a1_ce19),
    (HudElementKind::Markers, 0xb6c3_19e9_0895_4181),
    (HudElementKind::LocatorBar, 0x7c5d_0f02_db7a_fd4d),
    (HudElementKind::Minimap, 0xfcf2_c3a8_1bb4_177e),
    (HudElementKind::Waila, 0xbf96_cfb1_c5b7_a263),
    (HudElementKind::AudioSubtitles, 0xe782_ef50_079d_3490),
    (HudElementKind::KnockbackGroundGraph, 0xb4fa_f6e3_33a4_732c),
    (HudElementKind::KnockbackJumpTiming, 0x6ed3_20b3_96d6_22e6),
    (HudElementKind::CosmeticsDebug, 0x2621_32e7_9126_a5b8),
    (HudElementKind::Bedwars, 0x9301_afdd_28f9_770c),
    (HudElementKind::Skyblock, 0xcb5e_6159_ebfe_1122),
    (HudElementKind::ReplayIndicator, 0xf442_94fc_36c8_8fc1),
    (HudElementKind::Totem, 0xf9db_0a1c_fd55_733c),
    (HudElementKind::StickyNotes, 0x8461_9867_4ab4_7233),
    (HudElementKind::HotbarCustomizer, 0x7989_3564_c22c_0b4e),
    (HudElementKind::InventoryHud, 0xb11c_1c33_9f07_0936),
];

#[test]
fn golden_element_hashes() {
    let state = populated_state();
    let mut failures = String::new();
    for (kind, expected) in ELEMENT_GOLDEN {
        let mut config = element_defaults(kind);
        config.enabled = true;
        let (r, _) = render_one(kind, &state, &config, (320, 200));
        let hash = r.pixel_hash();
        if hash != expected {
            failures.push_str(&format!("    ({:?}, {:#018x}),\n", kind, hash));
        }
    }
    assert!(
        failures.is_empty(),
        "element golden hashes changed:\n{failures}"
    );
}
