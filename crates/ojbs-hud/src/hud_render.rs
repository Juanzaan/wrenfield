//! Bridge between the overlay's config-driven module model and the Lunar-exact
//! software HUD rasterizer in [`ojbs_render::hud_raster`].
//!
//! The rasterizer owns the drawing of the HUD elements it models ([`HudElementKind`]):
//! it lays them out through [`ojbs_core::hud_layout`] and paints Lunar's rounded
//! panels, bitmap font and element content. This module only translates:
//!
//! - [`frame_state`] - the overlay's [`GameState`] plus the input tracker and clock
//!   into a [`HudFrameState`] (the data one frame renders from);
//! - [`hud_config`] - our [`Config`] rows over the Lunar constructor defaults in
//!   `research/data/lunar-hud-defaults.json` ([`HudConfig::from_lunar_defaults_json`]);
//! - [`layout_config`] - the canvas size and global HUD scale into a
//!   [`HudLayoutConfig`];
//! - [`render_native`] - the three above plus a font into a [`HudRaster`] with
//!   [`render_hud`] already run.
//!
//! Modules the rasterizer does not model (our OneClient extras and the remaining
//! Lunar panels) keep their own draw path and are painted onto the same frame after
//! the raster is blitted, in [`crate::hud`].

use std::sync::OnceLock;
use std::time::Instant;

use ojbs_core::game_state::{
    clean_display_text, MAX_SIDEBAR_LINE_CHARS, MAX_SIDEBAR_LINES, MAX_SIDEBAR_TITLE_CHARS,
    MAX_TAB_PLAYER_CHARS, MAX_TAB_PLAYERS,
};
use ojbs_core::hud_layout::{ElementLayout, HudLayoutConfig, Rect};
use ojbs_core::{Config, GameState, InputState, ModuleConfig};
use ojbs_render::font::{ChromaMode, FontRenderer};
use ojbs_render::hud_raster::{
    render_hud, ArmourSlot, HudConfig, HudElementKind, HudFrameState, HudRaster, PotionEffect,
    TeamRow,
};

/// Upper bound on potion rows carried in one frame, mirroring the old panel cap: a
/// hostile snapshot may carry hundreds of effects but the HUD only ever shows what fits.
pub const MAX_FRAME_POTIONS: usize = 128;

/// Our module id -> the raster element it renders through.
///
/// Only elements the rasterizer models are listed. The remaining Lunar rows
/// (clock, keystrokes, saturation, ...) and our OneClient extras keep their own
/// draw path in [`crate::hud`], because [`HudElementKind`] has no variant for them.
pub const NATIVE_ELEMENTS: [(HudElementKind, &str); 9] = [
    (HudElementKind::Watermark, "watermark"),
    (HudElementKind::Fps, "fps"),
    (HudElementKind::Cps, "cps"),
    (HudElementKind::Coordinates, "coordinates"),
    (HudElementKind::Direction, "direction"),
    (HudElementKind::Ping, "ping"),
    (HudElementKind::PotionEffects, "potion-effects"),
    (HudElementKind::ArmourStatus, "armor-status"),
    (HudElementKind::Scoreboard, "scoreboard"),
];

/// The raster element for a module id, when the rasterizer owns that row.
pub fn native_kind(id: &str) -> Option<HudElementKind> {
    NATIVE_ELEMENTS
        .iter()
        .find(|(_, module)| *module == id)
        .map(|(kind, _)| *kind)
}

/// The module id that owns a raster element, when one of our rows maps to it.
pub fn module_id(kind: HudElementKind) -> Option<&'static str> {
    NATIVE_ELEMENTS
        .iter()
        .find(|(native, _)| *native == kind)
        .map(|(_, module)| *module)
}

/// The config row id an element reads and writes in the editor: the overlay
/// module for a mapped element, the rasterizer's own id otherwise
/// (`CLOCK`, `TAB_LIST`, ...). Rows for the latter are created on demand by
/// [`crate::editor_catalog::ensure_row`].
pub fn element_row_id(kind: HudElementKind) -> &'static str {
    module_id(kind).unwrap_or_else(|| kind.id())
}

/// The embedded font used by the HUD rasterizer (the Lunar value face).
///
/// The atlas is built once and cloned per frame; [`FontRenderer`] is cheap to
/// clone relative to parsing the TTF and packing the atlas again.
pub fn hud_font() -> FontRenderer {
    static FONT: OnceLock<FontRenderer> = OnceLock::new();
    FONT.get_or_init(|| {
        FontRenderer::from_ttf(crate::lunar_fonts::VALUE_TTF)
            .expect("the embedded Lunar value face parses")
    })
    .clone()
}

/// Sanitises one snapshot coordinate: corrupt numbers read as zero.
fn finite(value: f64) -> f64 {
    if value.is_finite() {
        value
    } else {
        0.0
    }
}

/// The game data one HUD frame renders from: our live snapshot, the input tracker's
/// CPS and the clock, in the rasterizer's shape.
///
/// `HudFrameState::cps` is one number; the overlay's CPS panel shows both buttons, so
/// the left-click count fills it and the right-click count stays in the extra panel.
pub fn frame_state(
    state: Option<&GameState>,
    input: &mut InputState,
    now: Instant,
) -> HudFrameState {
    let (left_cps, _right_cps) = input.cps_values(now);
    let mut frame = HudFrameState {
        cps: left_cps.min(i32::MAX as usize) as i32,
        ..HudFrameState::default()
    };
    let Some(state) = state else {
        return frame;
    };
    frame.fps = state.fps;
    frame.coords = (finite(state.x), finite(state.y), finite(state.z));
    frame.yaw = if state.yaw.is_finite() { state.yaw } else { 0.0 };
    frame.pitch = if state.pitch.is_finite() {
        state.pitch
    } else {
        0.0
    };
    frame.ping = state.ping;

    let pct = if state.armor.is_finite() {
        (state.armor.clamp(0.0, 1.0) * 100.0).round() as i32
    } else {
        0
    };
    if pct > 0 {
        frame.armour.push(ArmourSlot::new(format!("Armor {pct}%"), None));
    }

    frame.potions = state
        .effects
        .iter()
        .take(MAX_FRAME_POTIONS)
        .map(|effect| {
            PotionEffect::new(
                effect.name(),
                effect.amplifier.max(0) as u32,
                (effect.duration.max(0) / 20) as u32,
            )
        })
        .collect();

    frame.scoreboard_title =
        clean_display_text(&state.sidebar_title, MAX_SIDEBAR_TITLE_CHARS);
    frame.scoreboard_lines = state
        .sidebar_lines
        .iter()
        .take(MAX_SIDEBAR_LINES)
        .map(|line| clean_display_text(line, MAX_SIDEBAR_LINE_CHARS))
        .filter(|line| !line.is_empty())
        .collect();

    frame.team_rows = state
        .tab_players
        .iter()
        .take(MAX_TAB_PLAYERS)
        .map(|name| clean_display_text(name, MAX_TAB_PLAYER_CHARS))
        .filter(|name| !name.is_empty())
        .map(|name| TeamRow::new(name, ojbs_render::hud_raster::DEFAULT_TEXT_COLOUR))
        .collect();

    frame
}

/// True when the element has live data this frame. Mirrors the old per-module
/// content providers: state-driven elements hide without a snapshot, in-world
/// elements hide outside a world, and always-on elements always draw.
pub fn element_visible(kind: HudElementKind, state: Option<&GameState>) -> bool {
    let in_game = state.is_some_and(|state| state.in_game);
    match kind {
        HudElementKind::Watermark | HudElementKind::Cps | HudElementKind::Chat => true,
        HudElementKind::Fps | HudElementKind::Ping => state.is_some(),
        HudElementKind::Coordinates
        | HudElementKind::Direction
        | HudElementKind::PotionEffects
        | HudElementKind::ArmourStatus
        | HudElementKind::Scoreboard
        | HudElementKind::TeamView => in_game,
        // Elements added with the rasterizer's Lunar element-set extension:
        // none has a module row yet, so they default to world-driven.
        _ => in_game,
    }
}

/// The module row a mapped element reads, if any.
fn module_for<'a>(cfg: &'a Config, kind: HudElementKind) -> Option<&'a ModuleConfig> {
    cfg.module(element_row_id(kind))
}

/// Applies one module row over an element's Lunar defaults.
fn apply_module(element: &mut ojbs_render::hud_raster::HudElementConfig, id: &str, m: &ModuleConfig) {
    use crate::hud::lunar_anchor;

    let style = crate::hud_style::HudStyle::from_module_for(id, m);
    let anchor = lunar_anchor(m);
    element.enabled = m.enabled;
    element.anchor = anchor.hud_anchor();
    // Our stored offsets point inward; the layout pass adds them in screen
    // coordinates, so the right family flips dx and the bottom family flips dy.
    element.dx = if anchor.faces_right() {
        -(m.dx as f32)
    } else {
        m.dx as f32
    };
    element.dy = if anchor.is_bottom() {
        -(m.dy as f32)
    } else {
        m.dy as f32
    };
    element.scale = m.option_f32("scale").unwrap_or(1.0).clamp(0.25, 5.0);
    element.background = style.background;
    element.border = style.border;
    element.text_shadow = style.shadow;
    element.text_colour = style.text as u32;
    element.background_colour = style.panel;
    element.border_colour = style.border_color;
    if let Some(chroma) = m.option_bool("chroma") {
        element.chroma = chroma;
    }
    if let Some(speed) = m.option_f32("chromaSpeed") {
        element.chroma_speed = speed.clamp(1.0, 100.0) as u8;
    }
    if let Some(mode) = m.option_str("chromaType") {
        element.chroma_mode = match mode {
            "shift" => ChromaMode::Shift,
            _ => ChromaMode::Wave,
        };
    }
}

/// Lunar constructor defaults from the checked-in table, parsed once.
fn lunar_defaults() -> HudConfig {
    static DEFAULTS: OnceLock<HudConfig> = OnceLock::new();
    DEFAULTS
        .get_or_init(|| {
            HudConfig::from_lunar_defaults_json(crate::lunar_defaults::LUNAR_HUD_DEFAULTS_JSON)
                .unwrap_or_else(|_| HudConfig::framework_defaults())
        })
        .clone()
}

/// Lunar constructor defaults from the checked-in table, overlaid with our config
/// rows and pruned to the elements that have live data this frame.
///
/// Every mapped element takes its enabled state, anchor, offsets, scale and panel
/// style from the module row, so the overlay's config file keeps driving layout.
/// Elements with no module row (team view, chat) keep the documented framework
/// defaults: disabled unless the table says otherwise.
pub fn hud_config(cfg: &Config, state: Option<&GameState>) -> HudConfig {
    let mut config = lunar_defaults();
    for kind in HudElementKind::ALL {
        if let (Some(m), Some(element)) = (module_for(cfg, kind), config.element_mut(kind)) {
            apply_module(element, element_row_id(kind), m);
        }
        // Visibility is frame data, not configuration: an element without live
        // content is disabled for this frame only.
        config.set_enabled(kind, config.enabled(kind) && element_visible(kind, state));
    }
    config
}

/// The layout pass for a `width x height` canvas.
///
/// Our canvas coordinates are already GUI pixels, so the Minecraft GUI scale is
/// `1`; the global HUD multiplier is the config's `hud.scale` and per-element
/// scale comes from the module's `scale` option, exactly like [`crate::hud::element_scale`].
pub fn layout_config(cfg: &Config, width: f32, height: f32) -> HudLayoutConfig {
    HudLayoutConfig::new(1.0, cfg.hud.scale, width, height)
}

/// Renders every raster-owned element into a fresh [`HudRaster`].
///
/// Returns the raster and the resolved layouts of the elements that drew, or
/// `None` when the embedded font cannot be loaded (the caller then falls back to
/// the extra modules only).
pub fn render_native(
    cfg: &Config,
    input: &mut InputState,
    now: Instant,
    local: ojbs_core::LocalTime,
    state: Option<&GameState>,
    width: u32,
    height: u32,
) -> Option<(HudRaster, Vec<(HudElementKind, ElementLayout)>)> {
    let font = hud_font();
    let mut raster = HudRaster::new(width, height, font);
    raster.set_time(local.hour as f64 * 3600.0 + local.minute as f64 * 60.0 + local.second as f64);
    let frame = frame_state(state, input, now);
    let config = hud_config(cfg, state);
    let layout = layout_config(cfg, width as f32, height as f32);
    let drawn = render_hud(&mut raster, &frame, &config, &layout);
    Some((raster, drawn))
}

/// The visible part of `rect` on a `width x height` canvas, if any.
///
/// Editor hit boxes are the on-screen part of an element: a hostile snapshot can
/// build a panel taller than the screen, and the box must stay usable.
pub fn visible_rect(rect: Rect, width: f32, height: f32) -> Option<Rect> {
    if !rect.x.is_finite() || !rect.y.is_finite() || !rect.w.is_finite() || !rect.h.is_finite() {
        return None;
    }
    let x0 = rect.x.max(0.0);
    let y0 = rect.y.max(0.0);
    let x1 = (rect.x + rect.w).min(width);
    let y1 = (rect.y + rect.h).min(height);
    if x1 <= x0 || y1 <= y0 {
        return None;
    }
    Some(Rect::new(x0, y0, x1 - x0, y1 - y0))
}

#[cfg(test)]
mod tests {
    use super::*;
    use ojbs_core::{Config, LocalTime};
    use std::time::Instant;

    fn all_disabled(cfg: &mut Config) {
        for def in ojbs_core::REGISTRY {
            if let Some(m) = cfg.modules.get_mut(def.id) {
                m.enabled = false;
            }
        }
        crate::hud_extras::ensure_config_rows(cfg);
        for def in crate::hud_extras::EXTRAS {
            if let Some(m) = cfg.modules.get_mut(def.id) {
                m.enabled = false;
            }
        }
    }

    #[test]
    fn config_conversion_reads_our_module_rows() {
        let mut cfg = Config::new();
        all_disabled(&mut cfg);
        let m = cfg.modules.get_mut("fps").unwrap();
        m.enabled = true;
        m.dx = 10;
        m.dy = 20;
        crate::hud::set_lunar_anchor(m, crate::hud::LunarAnchor::BottomRight);
        m.options.insert("scale".into(), serde_json::Value::from(2.0));
        m.options.insert("background".into(), serde_json::Value::from(false));
        m.options.insert("border".into(), serde_json::Value::from(true));

        let state = GameState::default();
        let config = hud_config(&cfg, Some(&state));
        let fps = config.element(HudElementKind::Fps).unwrap();
        assert!(fps.enabled, "the module row turns the element on");
        assert_eq!(
            fps.anchor,
            ojbs_core::hud_model::HudAnchor::BottomRight,
            "our ten-anchor Lunar model maps onto the core anchor"
        );
        // Inward offsets are converted to screen-space offsets: on the right and
        // bottom families a positive inward offset points left/up.
        assert_eq!((fps.dx, fps.dy), (-10.0, -20.0));
        assert_eq!(fps.scale, 2.0);
        assert!(!fps.background);
        assert!(fps.border);

        // The converted row lands where our own anchor model puts it.
        let m = cfg.module("fps").unwrap();
        let layout = layout_config(&cfg, 1280.0, 720.0);
        let resolved = fps.layout(100.0, 30.0, &layout);
        let (x, y) = crate::hud::resolve_lunar_position(m, 200.0, 60.0, 1280.0, 720.0, 2.0);
        assert_eq!((resolved.rect.x, resolved.rect.y), (x, y));

        // Rows we did not touch keep their own enabled state (off after all_disabled).
        assert!(!config.enabled(HudElementKind::Coordinates));
    }

    #[test]
    fn config_conversion_hides_elements_without_live_data() {
        let mut cfg = Config::new();
        all_disabled(&mut cfg);
        cfg.modules.get_mut("coordinates").unwrap().enabled = true;
        cfg.modules.get_mut("fps").unwrap().enabled = true;
        let outside = GameState::default();
        let config = hud_config(&cfg, Some(&outside));
        assert!(
            !config.enabled(HudElementKind::Coordinates),
            "coordinates need an in-world snapshot"
        );
        assert!(
            config.enabled(HudElementKind::Fps),
            "fps draws whenever a snapshot exists"
        );
        let in_game = GameState {
            in_game: true,
            ..Default::default()
        };
        assert!(hud_config(&cfg, Some(&in_game)).enabled(HudElementKind::Coordinates));
    }

    #[test]
    fn frame_state_assembles_game_data() {
        let state = GameState {
            in_game: true,
            x: 123.5,
            y: 64.0,
            z: -987.25,
            yaw: 90.0,
            pitch: 12.5,
            fps: 240,
            ping: 42,
            armor: 0.75,
            effects: vec![ojbs_core::PotionEffect {
                id: 1,
                duration: 1_234,
                amplifier: 1,
            }],
            sidebar_title: "OJBS".into(),
            sidebar_lines: vec!["Online: 12".into(), "  ".into()],
            tab_players: vec!["killywilly".into(), "olliE".into()],
            ..Default::default()
        };
        let mut input = InputState::new();
        let frame = frame_state(
            Some(&state),
            &mut input,
            Instant::now(),
        );
        assert_eq!(frame.fps, 240);
        assert_eq!(frame.ping, 42);
        assert_eq!(frame.coords, (123.5, 64.0, -987.25));
        assert_eq!(frame.yaw, 90.0);
        assert_eq!(frame.pitch, 12.5);
        assert_eq!(frame.armour.len(), 1);
        assert!(frame.armour[0].label().starts_with("Armor 75%"));
        assert_eq!(frame.potions.len(), 1);
        assert_eq!(frame.potions[0].name, "Speed");
        assert_eq!(frame.scoreboard_title, "OJBS");
        assert_eq!(frame.scoreboard_lines, vec!["Online: 12"]);
        assert_eq!(frame.team_rows.len(), 2);
        assert_eq!(frame.team_rows[0].name, "killywilly");

        // Without a snapshot the frame is the empty-world default.
        let empty = frame_state(None, &mut input, Instant::now());
        assert_eq!(empty, HudFrameState::default());
    }

    #[test]
    fn empty_state_renders_nothing() {
        let mut cfg = Config::new();
        all_disabled(&mut cfg);
        let mut input = InputState::new();
        let (raster, drawn) = render_native(
            &cfg,
            &mut input,
            Instant::now(),
            LocalTime::new(0, 0, 0),
            None,
            640,
            360,
        )
        .expect("embedded font");
        assert!(drawn.is_empty(), "no enabled element: {drawn:?}");
        assert_eq!(raster.filled_pixels(), 0, "an empty frame is transparent");
    }

    #[test]
    fn native_elements_draw_through_the_raster() {
        let mut cfg = Config::new();
        all_disabled(&mut cfg);
        cfg.modules.get_mut("watermark").unwrap().enabled = true;
        let mut input = InputState::new();
        let (raster, drawn) = render_native(
            &cfg,
            &mut input,
            Instant::now(),
            LocalTime::new(0, 0, 0),
            None,
            640,
            360,
        )
        .expect("embedded font");
        assert!(drawn.iter().any(|(kind, _)| *kind == HudElementKind::Watermark));
        assert!(raster.filled_pixels() > 0, "the watermark paints");
    }

    #[test]
    fn visible_rect_clips_to_the_canvas() {
        assert_eq!(
            visible_rect(Rect::new(-10.0, 5.0, 30.0, 20.0), 100.0, 100.0),
            Some(Rect::new(0.0, 5.0, 20.0, 20.0))
        );
        // A panel taller than the screen keeps the on-screen part.
        let tall = visible_rect(Rect::new(10.0, 600.0, 100.0, 5_000.0), 1280.0, 720.0).unwrap();
        assert_eq!(tall.h, 120.0);
        assert_eq!(visible_rect(Rect::new(200.0, 10.0, 10.0, 10.0), 100.0, 100.0), None);
        assert_eq!(visible_rect(Rect::new(f32::NAN, 0.0, 1.0, 1.0), 100.0, 100.0), None);
    }

    #[test]
    fn blit_path_premultiplies_into_the_dib_layout() {
        // The DIB is 32-bit BI_RGB read as little-endian 0xAARRGGBB, i.e. bytes
        // [B, G, R, A], with premultiplied colour for AC_SRC_ALPHA.
        let mut canvas = crate::canvas::Canvas::new(2, 1, crate::lunar_fonts::VALUE_TTF).unwrap();
        canvas.blit_rgba(&[255, 0, 0, 128, 0, 0, 0, 0]);
        let pixels = canvas.pixels();
        let argb = pixels[0];
        assert_eq!((argb >> 24) & 0xff, 128, "alpha is kept");
        assert_eq!((argb >> 16) & 0xff, 128, "red is premultiplied by alpha");
        assert_eq!((argb >> 8) & 0xff, 0);
        assert_eq!(argb & 0xff, 0);
        assert_eq!(pixels[1], 0, "a transparent source pixel leaves the canvas");
        assert_eq!(argb.to_le_bytes(), [0, 0, 128, 128], "DIB byte order is BGRA");
    }
}
