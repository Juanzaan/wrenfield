//! HUD module drawing. Every module reads its state from the config and the input tracker;
//! positions are resolved against the game client area with anchor + inward offsets.

use std::time::Instant;

use ojbs_core::{
    find, format_clock, Anchor, Config, GameState, InputState, LocalTime, ModuleConfig, ModuleDef,
    MouseButton, Theme, REGISTRY,
};
use serde_json::Value;

use crate::canvas::{Canvas, ElementRect};

/// Virtual keys rendered by the keystrokes module.
const VK_W: u16 = 0x57;
const VK_A: u16 = 0x41;
const VK_S: u16 = 0x53;
const VK_D: u16 = 0x44;
const VK_SPACE: u16 = 0x20;

/// Longest list-panel title kept from config before it is truncated with `...`.
const MAX_LIST_TITLE_CHARS: usize = 64;

/// Most placeholder panels drawn in one frame. The registry declares every Lunar
/// catalog mod, and a user can enable many of them at once; past this cap the overlay
/// would be unreadable (and the placeholders all but fully overlap), so the excess is
/// silently skipped. Real modules are never capped.
pub const MAX_PLACEHOLDER_PANELS: usize = 32;

/// Effective render scale of one module: the global HUD scale times the element's
/// `scale` option, bounded so a corrupt config cannot ask for a zero or absurd size.
///
/// This is the `s` of Lunar's draw path (`fffhzjqphggrtu#getScale`): every element
/// dimension and the anchor origin are evaluated in `s`-scaled canvas space.
pub fn element_scale(hud_scale: f32, m: &ModuleConfig) -> f32 {
    let element = m.option_f32("scale").unwrap_or(1.0).clamp(0.25, 5.0);
    (hud_scale.clamp(0.5, 4.0) * element).clamp(0.05, 20.0)
}

/// Effective scale of `id` under the current config, or 1.0 when the module is missing.
pub fn effective_scale(cfg: &Config, id: &str) -> f32 {
    cfg.module(id)
        .map(|m| element_scale(cfg.hud.scale, m))
        .unwrap_or(1.0)
}

/// Fixed draw order (back to front).
#[allow(clippy::too_many_arguments)]
pub fn render(
    canvas: &mut Canvas,
    cfg: &Config,
    input: &mut InputState,
    now: Instant,
    local: LocalTime,
    state: Option<&GameState>,
    playtime_secs: u64,
) -> Vec<ElementRect> {
    render_with(
        canvas, cfg, input, now, local, state, playtime_secs, false,
    )
}

/// Same as [`render`], but `editor` keeps a placeholder box for every enabled module that
/// has no live content, so empty panels stay selectable while the layout is being edited.
#[allow(clippy::too_many_arguments)]
pub fn render_with(
    canvas: &mut Canvas,
    cfg: &Config,
    input: &mut InputState,
    now: Instant,
    local: LocalTime,
    state: Option<&GameState>,
    playtime_secs: u64,
    editor: bool,
) -> Vec<ElementRect> {
    canvas.clear();
    let base = cfg.hud.scale;
    let mut placeholders = 0usize;
    // panelIndex orders the stack (Lunar `fxusgpcgbaixqy`); ties and unset modules keep
    // registry order, so a config without the option draws exactly as before. The loop is
    // the registry: every declared row is visited, real rows dispatch to their draw path
    // and the rest get a bounded placeholder.
    for id in ordered_ids(cfg) {
        let Some(def) = find(id) else {
            continue;
        };
        let Some(m) = cfg.module(id) else {
            continue;
        };
        if !m.enabled {
            continue;
        }
        let s = element_scale(base, m);
        if draw_module(
            canvas,
            cfg,
            input,
            now,
            local,
            state,
            playtime_secs,
            id,
            s,
        ) {
            continue;
        }
        if placeholders < MAX_PLACEHOLDER_PANELS && draw_placeholder(canvas, cfg, def, s) {
            placeholders += 1;
        }
    }

    if editor {
        // Modules with no live data drew nothing; give them a placeholder panel so they
        // stay visible and draggable. Placeholders from the main loop already have a box.
        let drawn: Vec<&'static str> = canvas.bounds().iter().map(|b| b.id).collect();
        for id in ordered_ids(cfg) {
            if placeholders >= MAX_PLACEHOLDER_PANELS {
                break;
            }
            if drawn.contains(&id) {
                continue;
            }
            let Some(def) = find(id) else {
                continue;
            };
            let Some(m) = cfg.module(id) else {
                continue;
            };
            if draw_placeholder(canvas, cfg, def, element_scale(base, m)) {
                placeholders += 1;
            }
        }
    }

    canvas.bounds().to_vec()
}

/// Dispatches one registry id to its real draw function.
///
/// Returns `false` when the id has no draw path (an inert catalog row, or a row the HUD
/// does not know yet); the caller then draws the placeholder. A `true` return means the
/// id was handled, even if its draw function chose to paint nothing for lack of data.
#[allow(clippy::too_many_arguments)]
fn draw_module(
    canvas: &mut Canvas,
    cfg: &Config,
    input: &mut InputState,
    now: Instant,
    local: LocalTime,
    state: Option<&GameState>,
    playtime_secs: u64,
    id: &'static str,
    s: f32,
) -> bool {
    match id {
        "watermark" => draw_watermark(canvas, cfg, s),
        "clock" => draw_clock(canvas, cfg, s, local),
        "cps" => draw_cps(canvas, cfg, input, now, s),
        "keystrokes" => draw_keystrokes(canvas, cfg, input, now, s),
        "coordinates" => draw_coordinates(canvas, cfg, state, s),
        "direction" => draw_direction(canvas, cfg, state, s),
        "fps" => draw_fps(canvas, cfg, state, s),
        "ping" => draw_ping(canvas, cfg, state, s),
        "armor-status" => draw_armor_status(canvas, cfg, state, s),
        "potion-effects" => draw_potion_effects(canvas, cfg, state, s),
        "saturation" => draw_saturation(canvas, cfg, state, s),
        "potion-counter" => draw_potion_counter(canvas, cfg, state, s),
        "day-counter" => draw_day_counter(canvas, cfg, state, s),
        "server-address" => draw_server_address(canvas, cfg, state, s),
        "memory" => draw_memory(canvas, cfg, state, s),
        "playtime" => draw_playtime(canvas, cfg, state, s, playtime_secs),
        "velocity" => draw_velocity(canvas, cfg, state, s),
        "reach" => draw_reach(canvas, cfg, state, s),
        "item_counter" => draw_item_counter(canvas, cfg, state, s),
        "scoreboard" => draw_scoreboard(canvas, cfg, state, s),
        "staff_list" => draw_staff_list(canvas, cfg, state, s),
        "xp_bar" => draw_xp_bar(canvas, cfg, state, s),
        "food_bar" => draw_food_bar(canvas, cfg, state, s),
        _ => return false,
    }
    true
}

/// Compact stand-in panel for a registry row without live content: the module name and
/// a dim `soon` tag. Uses the module's own anchor, offsets, scale and `background` /
/// `textShadow` options, so it lays out exactly like a real panel would.
///
/// Draws nothing (returns `false`) when the module is disabled or missing from the config.
fn draw_placeholder(canvas: &mut Canvas, cfg: &Config, def: &ModuleDef, s: f32) -> bool {
    let Some(m) = enabled_module(cfg, def.id) else {
        return false;
    };
    let theme = &cfg.hud.theme;
    let name_px = 12.0 * s;
    let tag_px = 9.0 * s;
    let pad_x = 8.0 * s;
    let pad_y = 4.0 * s;
    let gap = 6.0 * s;
    let tag = "soon";
    let tag_w = canvas.text_width(tag, tag_px);
    let cw = canvas.width() as f32;
    let ch = canvas.height() as f32;
    let max_name_w = (cw - pad_x * 2.0 - gap - tag_w).max(0.0);
    let name = fit_text(canvas, def.name, name_px, max_name_w);
    let name_w = canvas.text_width(&name, name_px);
    let line_h = canvas
        .line_height(name_px)
        .max(canvas.line_height(tag_px));
    let w = (pad_x * 2.0 + name_w + gap + tag_w).min(cw);
    let h = (line_h + pad_y * 2.0).min(ch);
    let (x, y) = resolve_position(m, w, h, cw, ch, s);
    // Pin inside the canvas like the list panel: a huge scale never pushes it off-screen.
    let x = x.clamp(0.0, (cw - w).max(0.0));
    let y = y.clamp(0.0, (ch - h).max(0.0));
    canvas.note_bounds(def.id, x, y, w, h);
    draw_panel(canvas, theme, m, x, y, w, h, s);
    let shadow = m.option_bool("textShadow").unwrap_or(true);
    let top = crate::canvas::lunar_text_top(y, h, line_h);
    draw_optional_shadow(canvas, x + pad_x, top, &name, name_px, theme.text, shadow, s);
    draw_optional_shadow(
        canvas,
        x + pad_x + name_w + gap,
        top,
        tag,
        tag_px,
        theme.text_dim,
        shadow,
        s,
    );
    true
}

fn enabled_module<'a>(cfg: &'a Config, id: &str) -> Option<&'a ModuleConfig> {
    let m = cfg.module(id)?;
    m.enabled.then_some(m)
}

// ---------------------------------------------------------------------------
// Lunar anchor model
// ---------------------------------------------------------------------------

/// Lunar's screen-edge padding, in GUI pixels (`pvwphlfjzuztll`: `PAD = 2.0`).
pub const PAD: f32 = 2.0;
/// Module option holding the Lunar anchor id when it is not one of the five anchors
/// the core [`Anchor`] enum can name.
pub const LUNAR_ANCHOR_OPTION: &str = "lunarAnchor";
/// Module option holding the panel stacking order (Lunar's `panelIndex`).
pub const PANEL_INDEX_OPTION: &str = "panelIndex";

/// The ten HUD anchors Lunar persists (`pvwphlfjzuztll#id`), in its own order.
///
/// The core [`Anchor`] enum only names five of them; this local enum is the full
/// Lunar surface and is what the renderer, the editor and the panel cycle speak.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum LunarAnchor {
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

impl LunarAnchor {
    /// All ten anchors in Lunar's persisted order (the panel cycle order).
    pub const ALL: [LunarAnchor; 10] = [
        LunarAnchor::TopLeft,
        LunarAnchor::TopCenter,
        LunarAnchor::TopRight,
        LunarAnchor::MiddleLeft,
        LunarAnchor::MiddleCenter,
        LunarAnchor::MiddleRight,
        LunarAnchor::BottomLeft,
        LunarAnchor::BottomCenterLeft,
        LunarAnchor::BottomCenterRight,
        LunarAnchor::BottomRight,
    ];

    /// Lunar's persisted id (lower camel case, `pvwphlfjzuztll#id`).
    pub fn id(self) -> &'static str {
        match self {
            LunarAnchor::TopLeft => "topLeft",
            LunarAnchor::TopCenter => "topCenter",
            LunarAnchor::TopRight => "topRight",
            LunarAnchor::MiddleLeft => "middleLeft",
            LunarAnchor::MiddleCenter => "middleCenter",
            LunarAnchor::MiddleRight => "middleRight",
            LunarAnchor::BottomLeft => "bottomLeft",
            LunarAnchor::BottomCenterLeft => "bottomCenterLeft",
            LunarAnchor::BottomCenterRight => "bottomCenterRight",
            LunarAnchor::BottomRight => "bottomRight",
        }
    }

    /// Parses a Lunar id; unknown ids are `None` so callers can fall back.
    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|a| a.id() == id)
    }

    /// The ten-anchor position a five-anchor config means.
    pub fn from_anchor(anchor: Anchor) -> Self {
        match anchor {
            Anchor::TopLeft => LunarAnchor::TopLeft,
            Anchor::TopRight => LunarAnchor::TopRight,
            Anchor::BottomLeft => LunarAnchor::BottomLeft,
            Anchor::BottomRight => LunarAnchor::BottomRight,
            Anchor::Center => LunarAnchor::MiddleCenter,
        }
    }

    /// The core anchor stored in `ModuleConfig::anchor` for this position. The exact
    /// position always rides in [`LUNAR_ANCHOR_OPTION`] when it differs from this.
    pub fn base_anchor(self) -> Anchor {
        match self {
            LunarAnchor::TopLeft | LunarAnchor::TopCenter | LunarAnchor::MiddleLeft => {
                Anchor::TopLeft
            }
            LunarAnchor::TopRight | LunarAnchor::MiddleRight => Anchor::TopRight,
            LunarAnchor::MiddleCenter => Anchor::Center,
            LunarAnchor::BottomLeft | LunarAnchor::BottomCenterLeft => Anchor::BottomLeft,
            LunarAnchor::BottomCenterRight | LunarAnchor::BottomRight => Anchor::BottomRight,
        }
    }

    /// True when the anchor edge is on the right, so a positive `dx` points inward
    /// (left). Matches `OjbsHelper#hudIsRightFamily` exactly: the bottom-centre pair is
    /// not in the right family, so a positive `dx` moves right on both of them.
    pub fn faces_right(self) -> bool {
        matches!(
            self,
            LunarAnchor::TopRight | LunarAnchor::MiddleRight | LunarAnchor::BottomRight
        )
    }

    /// True when the anchor edge is at the bottom, so a positive `dy` points inward
    /// (up). Matches `OjbsHelper#hudIsBottomFamily` (`anchor >= BOTTOM_LEFT`).
    pub fn is_bottom(self) -> bool {
        matches!(
            self,
            LunarAnchor::BottomLeft
                | LunarAnchor::BottomCenterLeft
                | LunarAnchor::BottomCenterRight
                | LunarAnchor::BottomRight
        )
    }

    /// The core [`HudAnchor`] with the same position and id.
    pub fn hud_anchor(self) -> ojbs_core::hud_model::HudAnchor {
        use ojbs_core::hud_model::HudAnchor;
        match self {
            LunarAnchor::TopLeft => HudAnchor::TopLeft,
            LunarAnchor::TopCenter => HudAnchor::TopCenter,
            LunarAnchor::TopRight => HudAnchor::TopRight,
            LunarAnchor::MiddleLeft => HudAnchor::MiddleLeft,
            LunarAnchor::MiddleCenter => HudAnchor::MiddleCenter,
            LunarAnchor::MiddleRight => HudAnchor::MiddleRight,
            LunarAnchor::BottomLeft => HudAnchor::BottomLeft,
            LunarAnchor::BottomCenterLeft => HudAnchor::BottomCenterLeft,
            LunarAnchor::BottomCenterRight => HudAnchor::BottomCenterRight,
            LunarAnchor::BottomRight => HudAnchor::BottomRight,
        }
    }
}

/// Next anchor in the panel cycle (Lunar's persisted order, wrapping).
pub fn next_lunar_anchor(a: LunarAnchor) -> LunarAnchor {
    let index = LunarAnchor::ALL.iter().position(|x| *x == a).unwrap_or(0);
    LunarAnchor::ALL[(index + 1) % LunarAnchor::ALL.len()]
}

/// The anchor a module actually uses: the explicit Lunar id in its options when
/// present and valid, otherwise the five-anchor `anchor` field.
pub fn lunar_anchor(m: &ModuleConfig) -> LunarAnchor {
    m.option_str(LUNAR_ANCHOR_OPTION)
        .and_then(LunarAnchor::from_id)
        .unwrap_or_else(|| LunarAnchor::from_anchor(m.anchor))
}

/// Stores a Lunar anchor: the core field carries the base position and the exact id
/// goes into the options map only when the base cannot name it.
pub fn set_lunar_anchor(m: &mut ModuleConfig, a: LunarAnchor) {
    m.anchor = a.base_anchor();
    if LunarAnchor::from_anchor(m.anchor) == a {
        m.options.remove(LUNAR_ANCHOR_OPTION);
    } else {
        m.options
            .insert(LUNAR_ANCHOR_OPTION.into(), Value::String(a.id().into()));
    }
}

/// Lunar's anchor origin (`pvwphlfjzuztll#anchorOriginX/Y`), in GUI pixels.
///
/// `x: LEFT -> PAD | CENTER -> W/2 - w/2 | RIGHT -> W - w - PAD
///    BOTTOM_CENTER_L -> W/2 - w + REACH | BOTTOM_CENTER_R -> W/2 - REACH`
/// `y: TOP -> PAD | MIDDLE -> H/2 - h/2 | BOTTOM -> H - h - PAD`
///
/// This is the unscaled-space origin: pass the screen and element size divided by the
/// render scale, exactly like Lunar's `anchorOriginX(anchor, screenW / scale, width)`.
pub fn anchor_origin(a: LunarAnchor, w: f32, h: f32, cw: f32, ch: f32) -> (f32, f32) {
    // One formula for renderer, editor and core model: the shared Lunar geometry.
    ojbs_core::hud_model::resolve(a.hud_anchor(), 0.0, 0.0, w, h, cw, ch, PAD)
}

/// `edgeRateX` (`pvwphlfjzuztll#edgeRateX`): how far the box grows from its x anchor.
fn edge_rate_x(a: LunarAnchor, extent: f32) -> f32 {
    match a {
        LunarAnchor::TopLeft | LunarAnchor::MiddleLeft | LunarAnchor::BottomLeft => PAD,
        LunarAnchor::TopCenter | LunarAnchor::MiddleCenter => -extent * 0.5,
        LunarAnchor::TopRight | LunarAnchor::MiddleRight | LunarAnchor::BottomRight => {
            -extent - PAD
        }
        LunarAnchor::BottomCenterLeft => {
            ojbs_core::hud_model::BOTTOM_CENTER_REACH - extent
        }
        LunarAnchor::BottomCenterRight => -ojbs_core::hud_model::BOTTOM_CENTER_REACH,
    }
}

/// `edgeRateY` (`pvwphlfjzuztll#edgeRateY`): how far the box grows from its y anchor.
fn edge_rate_y(a: LunarAnchor, extent: f32) -> f32 {
    match a {
        LunarAnchor::TopLeft | LunarAnchor::TopCenter | LunarAnchor::TopRight => PAD,
        LunarAnchor::MiddleLeft | LunarAnchor::MiddleCenter | LunarAnchor::MiddleRight => {
            -extent * 0.5
        }
        LunarAnchor::BottomLeft
        | LunarAnchor::BottomCenterLeft
        | LunarAnchor::BottomCenterRight
        | LunarAnchor::BottomRight => -extent - PAD,
    }
}

fn positive_scale(scale: f32) -> f32 {
    if scale.is_finite() && scale > 0.0 {
        scale
    } else {
        1.0
    }
}

/// Lunar's scale pivot (`pvwphlfjzuztll#scalePivotX/Y`): `origin - edgeRate * scale`.
///
/// `x`/`y` are the drawn top-left, `w`/`h` the drawn (already scaled) extent. The pivot
/// is the screen point the anchor refers to; it must not move when the element scale
/// changes, which is what keeps an element pinned to its anchor edge while it grows.
pub fn anchor_pivot(a: LunarAnchor, x: f32, y: f32, w: f32, h: f32, scale: f32) -> (f32, f32) {
    let s = positive_scale(scale);
    let (wu, hu) = (w / s, h / s);
    (x - edge_rate_x(a, wu) * s, y - edge_rate_y(a, hu) * s)
}

/// Inverse of [`anchor_pivot`]: the top-left that keeps the anchor pivot at `pivot`
/// for a `w` x `h` element drawn at `scale`. Used when the editor changes an
/// element's scale, so it grows away from the anchor instead of sliding off it.
pub fn position_for_pivot(
    a: LunarAnchor,
    pivot: (f32, f32),
    w: f32,
    h: f32,
    scale: f32,
) -> (f32, f32) {
    let s = positive_scale(scale);
    let (wu, hu) = (w / s, h / s);
    (
        pivot.0 + edge_rate_x(a, wu) * s,
        pivot.1 + edge_rate_y(a, hu) * s,
    )
}

/// Resolves a module's top-left corner from its Lunar anchor plus the stored inward
/// offsets (`dx`/`dy` are positive toward the screen on every anchor).
///
/// `w`/`h` are the drawn (already scaled) element size. The anchor origin is evaluated
/// in `canvas / scale` space and the offsets are applied at `1/scale`, exactly like
/// Lunar's `anchorOriginX(anchor, screenW / scale, width) + x / scale` inside the
/// `scale(s, s, 1)` matrix: the offset therefore lands unchanged in canvas pixels while
/// the anchor edge stays pinned as the scale changes.
pub fn resolve_lunar_position(
    m: &ModuleConfig,
    w: f32,
    h: f32,
    cw: f32,
    ch: f32,
    scale: f32,
) -> (f32, f32) {
    let s = positive_scale(scale);
    let a = lunar_anchor(m);
    let (ox, oy) = anchor_origin(a, w / s, h / s, cw / s, ch / s);
    let sx = if a.faces_right() { -1.0 } else { 1.0 };
    let sy = if a.is_bottom() { -1.0 } else { 1.0 };
    (ox * s + sx * m.dx as f32, oy * s + sy * m.dy as f32)
}

pub(crate) fn resolve_position(
    m: &ModuleConfig,
    w: f32,
    h: f32,
    cw: f32,
    ch: f32,
    scale: f32,
) -> (f32, f32) {
    resolve_lunar_position(m, w, h, cw, ch, scale)
}

/// Panel stacking order from the options map (`panelIndex`, 0 = unset).
pub fn panel_index(m: &ModuleConfig) -> u32 {
    match m.options.get(PANEL_INDEX_OPTION) {
        Some(Value::Number(n)) => n.as_u64().map_or(0, |v| v.min(u32::MAX as u64) as u32),
        Some(Value::String(s)) => s.trim().parse::<u32>().unwrap_or(0),
        _ => 0,
    }
}

/// Writes `panelIndex`; zero removes the option, matching Lunar's omit-when-unset.
pub fn set_panel_index(m: &mut ModuleConfig, index: u32) {
    if index == 0 {
        m.options.remove(PANEL_INDEX_OPTION);
    } else {
        m.options
            .insert(PANEL_INDEX_OPTION.into(), Value::String(index.to_string()));
    }
}

/// Registry ids in draw order: ascending `panelIndex`, unset (0) modules last,
/// ties and unset entries kept in registry order (the sort is stable).
pub fn ordered_ids(cfg: &Config) -> Vec<&'static str> {
    let mut ids: Vec<(&'static str, u32, usize)> = REGISTRY
        .iter()
        .enumerate()
        .map(|(i, def)| (def.id, cfg.module(def.id).map(panel_index).unwrap_or(0), i))
        .collect();
    ids.sort_by_key(|&(_, index, order)| (index == 0, index, order));
    ids.into_iter().map(|(id, _, _)| id).collect()
}

/// Resolves a module's position and records its box for the editor's hit testing.
#[allow(clippy::too_many_arguments)]
fn place(
    canvas: &mut Canvas,
    id: &'static str,
    m: &ModuleConfig,
    w: f32,
    h: f32,
    cw: f32,
    ch: f32,
    scale: f32,
) -> (f32, f32) {
    let (x, y) = resolve_position(m, w, h, cw, ch, scale);
    canvas.note_bounds(id, x, y, w, h);
    (x, y)
}

/// Lunar's HUD corner radius (`HUD_CORNER_RADIUS = 4`), in canvas pixels. The
/// `roundedCorners` option (default on, matching the helper) squares the corners when off.
fn corner_radius(m: &ModuleConfig, s: f32) -> f32 {
    if m.option_bool("roundedCorners").unwrap_or(true) {
        4.0 * s
    } else {
        0.0
    }
}

/// Shared panel chrome: the `background` fill plus the optional `border`, both at
/// Lunar's radius. Every HUD panel goes through here so radius, fill and border cannot
/// drift apart between elements.
fn draw_panel(
    canvas: &mut Canvas,
    theme: &Theme,
    m: &ModuleConfig,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    s: f32,
) {
    if !m.option_bool("background").unwrap_or(true) {
        return;
    }
    let r = corner_radius(m, s);
    canvas.fill_rounded_rect(x, y, w, h, r, theme.panel);
    if m.option_bool("border").unwrap_or(false) {
        canvas.stroke_rounded_rect(x, y, w, h, r, 1.0, theme.border);
    }
}

fn draw_watermark(canvas: &mut Canvas, cfg: &Config, s: f32) {
    let Some(m) = enabled_module(cfg, "watermark") else {
        return;
    };
    let theme = &cfg.hud.theme;
    let text = m.option_str("text").unwrap_or("ojbs");
    let brand_px = 15.0 * s;
    let sub_px = 11.0 * s;
    let pad = 9.0 * s;
    let h = 28.0 * s;
    let brand_w = canvas.text_width(text, brand_px);
    let sub_text = " rust";
    let sub_w = canvas.text_width(sub_text, sub_px);
    let w = pad * 2.0 + 3.0 * s + brand_w + sub_w;
    let cw = canvas.width() as f32;
    let ch = canvas.height() as f32;
    let (x, y) = place(canvas, "watermark", m, w, h, cw, ch, s);
    let shadow = m.option_bool("textShadow").unwrap_or(true);

    draw_panel(canvas, theme, m, x, y, w, h, s);
    canvas.fill_rounded_rect(
        x + 4.0 * s,
        y + 6.0 * s,
        2.5 * s,
        h - 12.0 * s,
        1.25 * s,
        theme.accent,
    );

    let line_h = canvas.line_height(brand_px).max(canvas.line_height(sub_px));
    let top = crate::canvas::lunar_text_top(y, h, line_h);
    let mut cx = x + pad + 3.0 * s;
    cx += draw_optional_shadow(canvas, cx, top, text, brand_px, theme.text, shadow, s);
    draw_optional_shadow(canvas, cx, top, sub_text, sub_px, theme.text_dim, shadow, s);
}

fn draw_clock(canvas: &mut Canvas, cfg: &Config, s: f32, local: LocalTime) {
    let Some(m) = enabled_module(cfg, "clock") else {
        return;
    };
    let theme = &cfg.hud.theme;
    let use_24h = m.option_bool("use24h").unwrap_or(false);
    let text = format_clock(local, use_24h);
    let px = 13.0 * s;
    let pad_x = 9.0 * s;
    let h = 24.0 * s;
    let w = canvas.text_width(&text, px) + pad_x * 2.0;
    let cw = canvas.width() as f32;
    let ch = canvas.height() as f32;
    let (x, y) = place(canvas, "clock", m, w, h, cw, ch, s);
    let shadow = m.option_bool("textShadow").unwrap_or(true);

    draw_panel(canvas, theme, m, x, y, w, h, s);
    let top = crate::canvas::lunar_text_top(y, h, canvas.line_height(px));
    let tx = x + w * 0.5 - canvas.text_width(&text, px) * 0.5;
    draw_optional_shadow(canvas, tx, top, &text, px, theme.text, shadow, s);
}

/// Lunar's CPS line: `0 | 0 CPS`.
pub fn format_cps(left: usize, right: usize) -> String {
    format!("{left} | {right} CPS")
}

fn draw_cps(
    canvas: &mut Canvas,
    cfg: &Config,
    input: &mut InputState,
    now: Instant,
    s: f32,
) {
    let Some(m) = enabled_module(cfg, "cps") else {
        return;
    };
    let theme = &cfg.hud.theme;
    let (left, right) = input.cps_values(now);

    let px = 13.0 * s;
    let pad = 9.0 * s;
    let h = 24.0 * s;

    // Lunar's line: `0 | 0 CPS` (the old panel said `L 0 R 0`).
    let left_text = left.to_string();
    let sep = " | ";
    let right_text = right.to_string();
    let suffix = " CPS";
    let content_w = canvas.text_width(&format_cps(left, right), px);
    let w = pad * 2.0 + content_w;
    let cw = canvas.width() as f32;
    let ch = canvas.height() as f32;
    let (x, y) = place(canvas, "cps", m, w, h, cw, ch, s);
    let shadow = m.option_bool("textShadow").unwrap_or(true);

    draw_panel(canvas, theme, m, x, y, w, h, s);

    let top = crate::canvas::lunar_text_top(y, h, canvas.line_height(px));
    let mut cx = x + pad;
    let left_color = if left > 0 { theme.accent } else { theme.text };
    cx += draw_optional_shadow(canvas, cx, top, &left_text, px, left_color, shadow, s);
    cx += draw_optional_shadow(canvas, cx, top, sep, px, theme.text_dim, shadow, s);
    let right_color = if right > 0 { theme.accent } else { theme.text };
    cx += draw_optional_shadow(canvas, cx, top, &right_text, px, right_color, shadow, s);
    draw_optional_shadow(canvas, cx, top, suffix, px, theme.text, shadow, s);
}

fn draw_keystrokes(
    canvas: &mut Canvas,
    cfg: &Config,
    input: &mut InputState,
    now: Instant,
    s: f32,
) {
    let Some(m) = enabled_module(cfg, "keystrokes") else {
        return;
    };
    let theme = &cfg.hud.theme;
    let (left_cps, right_cps) = input.cps_values(now);

    // Lunar's key solver (research/56 §2): 18 px boxes, 1 px gaps, W over the A/S/D
    // column, SPACE under it, mouse pair below SPACE.
    let b = 18.0 * s;
    let gap = 1.0 * s;
    let radius = corner_radius(m, s);
    let grid_w = b * 3.0 + gap * 2.0;
    let total_h = b * 4.0 + gap * 3.0;
    let cw = canvas.width() as f32;
    let ch = canvas.height() as f32;
    let (x, y) = place(canvas, "keystrokes", m, grid_w, total_h, cw, ch, s);

    let col = |i: f32| x + i * (b + gap);
    let row = |i: f32| y + i * (b + gap);

    // Row 0: W above the middle column.
    draw_key(
        canvas, theme, col(1.0), row(0.0), b, b, radius, input.key_held(VK_W), "W", None, b,
    );
    // Row 1: A S D.
    draw_key(canvas, theme, col(0.0), row(1.0), b, b, radius, input.key_held(VK_A), "A", None, b);
    draw_key(canvas, theme, col(1.0), row(1.0), b, b, radius, input.key_held(VK_S), "S", None, b);
    draw_key(canvas, theme, col(2.0), row(1.0), b, b, radius, input.key_held(VK_D), "D", None, b);
    // Row 2: SPACE spans the whole width under A/S/D.
    draw_key(
        canvas, theme, x, row(2.0), grid_w, b, radius, input.key_held(VK_SPACE), "SPACE", None, b,
    );
    // Row 3: LMB / RMB with live CPS.
    let half_w = (grid_w - gap) * 0.5;
    draw_key(
        canvas,
        theme,
        x,
        row(3.0),
        half_w,
        b,
        radius,
        input.mouse_held(MouseButton::Left),
        "LMB",
        Some(&format!("{left_cps} cps")),
        b,
    );
    draw_key(
        canvas,
        theme,
        x + half_w + gap,
        row(3.0),
        half_w,
        b,
        radius,
        input.mouse_held(MouseButton::Right),
        "RMB",
        Some(&format!("{right_cps} cps")),
        b,
    );
}

/// Compass facing for a Minecraft yaw (0 = south/+Z, 90 = west/-X, +/-180 = north, -90 = east).
///
/// Sectors are 90 degrees wide with the boundary halfway between two cardinals. An exact
/// boundary stays on the lower sector, so 45 degrees reads S, never W.
pub fn compass_direction(yaw: f32) -> &'static str {
    let turns = yaw / 90.0;
    let sector = if turns.fract().abs() == 0.5 {
        turns.floor()
    } else {
        turns.round()
    };
    ["S", "W", "N", "E"][sector.rem_euclid(4.0) as usize]
}

/// Lunar's coordinate line: two decimals per axis, the chunk the player stands in and
/// the compass facing. With `labels` the segments are prefixed (`X:`, `Y:`, `Z:`,
/// `C:`); without, just the values. The biome segment needs a biome in the snapshot,
/// which [`GameState`] does not carry yet.
pub fn format_xyz(state: &GameState, labels: bool) -> String {
    let (x, y, z) = (state.x, state.y, state.z);
    let chunk_x = (x.floor() as i64).div_euclid(16);
    let chunk_z = (z.floor() as i64).div_euclid(16);
    let facing = compass_direction(state.yaw);
    if labels {
        format!("X: {x:.2}, Y: {y:.2}, Z: {z:.2}, C: {chunk_x}, {chunk_z}  {facing}")
    } else {
        format!("{x:.2}, {y:.2}, {z:.2}  {facing}")
    }
}

/// Draw a single-line status panel for `m` with the given text.
fn draw_status_panel(
    canvas: &mut Canvas,
    theme: &Theme,
    id: &'static str,
    m: &ModuleConfig,
    text: &str,
    s: f32,
) {
    let px = 13.0 * s;
    let pad_x = 9.0 * s;
    let h = 24.0 * s;
    let w = canvas.text_width(text, px) + pad_x * 2.0;
    let cw = canvas.width() as f32;
    let ch = canvas.height() as f32;
    let (x, y) = place(canvas, id, m, w, h, cw, ch, s);
    draw_panel(canvas, theme, m, x, y, w, h, s);
    let shadow = m.option_bool("textShadow").unwrap_or(true);
    let top = crate::canvas::lunar_text_top(y, h, canvas.line_height(px));
    let tx = x + w * 0.5 - canvas.text_width(text, px) * 0.5;
    draw_optional_shadow(canvas, tx, top, text, px, theme.text, shadow, s);
}

fn draw_coordinates(canvas: &mut Canvas, cfg: &Config, state: Option<&GameState>, s: f32) {
    let Some(m) = enabled_module(cfg, "coordinates") else {
        return;
    };
    let Some(state) = state.filter(|st| st.in_game) else {
        return;
    };
    let labels = m.option_bool("labels").unwrap_or(true);
    let text = format_xyz(state, labels);
    draw_status_panel(canvas, &cfg.hud.theme, "coordinates", m, &text, s);
}

fn draw_direction(canvas: &mut Canvas, cfg: &Config, state: Option<&GameState>, s: f32) {
    let Some(m) = enabled_module(cfg, "direction") else {
        return;
    };
    let Some(state) = state.filter(|st| st.in_game) else {
        return;
    };
    let facing = compass_direction(state.yaw);
    let text = format!("Facing {facing}  yaw {:.1} pitch {:.1}", state.yaw, state.pitch);
    draw_status_panel(canvas, &cfg.hud.theme, "direction", m, &text, s);
}

/// Lunar's FPS line: `60 FPS` (the number first).
pub fn format_fps(fps: i32) -> String {
    format!("{fps} FPS")
}

fn draw_fps(canvas: &mut Canvas, cfg: &Config, state: Option<&GameState>, s: f32) {
    let Some(m) = enabled_module(cfg, "fps") else {
        return;
    };
    let Some(state) = state else {
        return;
    };
    let text = format_fps(state.fps);
    draw_status_panel(canvas, &cfg.hud.theme, "fps", m, &text, s);
}

fn draw_ping(canvas: &mut Canvas, cfg: &Config, state: Option<&GameState>, s: f32) {
    let Some(m) = enabled_module(cfg, "ping") else {
        return;
    };
    let Some(state) = state else {
        return;
    };
    let text = if state.ping >= 0 {
        format!("Ping {} ms", state.ping)
    } else {
        "Ping --".to_string()
    };
    draw_status_panel(canvas, &cfg.hud.theme, "ping", m, &text, s);
}

fn draw_armor_status(canvas: &mut Canvas, cfg: &Config, state: Option<&GameState>, s: f32) {
    let Some(m) = enabled_module(cfg, "armor-status") else {
        return;
    };
    let Some(state) = state.filter(|st| st.in_game) else {
        return;
    };
    let pct = (state.armor.clamp(0.0, 1.0) * 100.0).round() as i32;
    let text = format!("Armor {pct}%");
    draw_status_panel(canvas, &cfg.hud.theme, "armor-status", m, &text, s);
}

/// `H:MM:SS` for a playtime in seconds (hours are not truncated at 24).
pub fn format_playtime(secs: u64) -> String {
    format!(
        "{}:{:02}:{:02}",
        secs / 3600,
        (secs % 3600) / 60,
        secs % 60
    )
}

fn draw_saturation(canvas: &mut Canvas, cfg: &Config, state: Option<&GameState>, s: f32) {
    let Some(m) = enabled_module(cfg, "saturation") else {
        return;
    };
    let Some(state) = state.filter(|st| st.in_game) else {
        return;
    };
    let text = format!("Saturation {:.1}  Food {:.0}", state.saturation, state.food);
    draw_status_panel(canvas, &cfg.hud.theme, "saturation", m, &text, s);
}

fn draw_potion_counter(canvas: &mut Canvas, cfg: &Config, state: Option<&GameState>, s: f32) {
    let Some(m) = enabled_module(cfg, "potion-counter") else {
        return;
    };
    let Some(state) = state.filter(|st| st.in_game) else {
        return;
    };
    let text = format!("Potions {}", state.effects.len());
    draw_status_panel(canvas, &cfg.hud.theme, "potion-counter", m, &text, s);
}

/// `Day N` for the real world day, including day 0 at world start.
pub fn format_day(day: i32) -> String {
    format!("Day {day}")
}

fn draw_day_counter(canvas: &mut Canvas, cfg: &Config, state: Option<&GameState>, s: f32) {
    let Some(m) = enabled_module(cfg, "day-counter") else {
        return;
    };
    let Some(state) = state.filter(|st| st.in_game) else {
        return;
    };
    let text = format_day(state.day);
    draw_status_panel(canvas, &cfg.hud.theme, "day-counter", m, &text, s);
}

fn draw_server_address(canvas: &mut Canvas, cfg: &Config, state: Option<&GameState>, s: f32) {
    let Some(m) = enabled_module(cfg, "server-address") else {
        return;
    };
    let Some(state) = state.filter(|st| st.in_game && !st.server.is_empty()) else {
        return;
    };
    let text = format!("Server {}", state.server);
    draw_status_panel(canvas, &cfg.hud.theme, "server-address", m, &text, s);
}

fn draw_memory(canvas: &mut Canvas, cfg: &Config, state: Option<&GameState>, s: f32) {
    let Some(m) = enabled_module(cfg, "memory") else {
        return;
    };
    let Some(state) = state.filter(|st| st.memory_total_mb > 0) else {
        return;
    };
    let used = state.memory_used_mb.min(state.memory_total_mb);
    let text = format!("Mem {} / {} MB", used, state.memory_total_mb);
    draw_status_panel(canvas, &cfg.hud.theme, "memory", m, &text, s);
}

fn draw_playtime(
    canvas: &mut Canvas,
    cfg: &Config,
    state: Option<&GameState>,
    s: f32,
    playtime_secs: u64,
) {
    let Some(m) = enabled_module(cfg, "playtime") else {
        return;
    };
    let Some(_state) = state.filter(|st| st.in_game) else {
        return;
    };
    let text = format!("Playtime {}", format_playtime(playtime_secs));
    draw_status_panel(canvas, &cfg.hud.theme, "playtime", m, &text, s);
}

fn draw_potion_effects(canvas: &mut Canvas, cfg: &Config, state: Option<&GameState>, s: f32) {
    let Some(m) = enabled_module(cfg, "potion-effects") else {
        return;
    };
    let Some(state) = state.filter(|st| st.in_game) else {
        return;
    };
    if state.effects.is_empty() {
        return;
    }
    let theme = &cfg.hud.theme;
    let px = 13.0 * s;
    let pad_x = 9.0 * s;
    let pad_y = 5.0 * s;
    let row_h = 20.0 * s;
    let cw = canvas.width() as f32;
    let ch = canvas.height() as f32;
    // The snapshot is untrusted: only build rows the canvas can actually show.
    let max_rows = (((ch - pad_y * 2.0) / row_h).floor().max(1.0)) as usize;
    let labels: Vec<String> = state
        .effects
        .iter()
        .take(max_rows)
        .map(|e| e.label())
        .collect();
    let content_w = labels
        .iter()
        .map(|l| canvas.text_width(l, px))
        .fold(0.0f32, f32::max);
    let w = content_w + pad_x * 2.0;
    let h = labels.len() as f32 * row_h + pad_y * 2.0;
    let (x, y) = place(canvas, "potion-effects", m, w, h, cw, ch, s);
    draw_panel(canvas, theme, m, x, y, w, h, s);
    let shadow = m.option_bool("textShadow").unwrap_or(true);
    let line_h = canvas.line_height(px);
    for (i, label) in labels.iter().enumerate() {
        let top = crate::canvas::lunar_multiline_top(y, h, line_h, labels.len(), i);
        draw_optional_shadow(canvas, x + pad_x, top, label, px, theme.text, shadow, s);
    }
}

/// Horizontal speed in blocks per second from the tick motion vector, clamped to 0..=100
/// (motion fields are blocks per tick; one tick is 50 ms, so 20 ticks per second).
pub fn format_velocity(mx: f64, my: f64, mz: f64) -> String {
    // A corrupt snapshot can carry NaN/inf; treat those as standing still.
    let mx = if mx.is_finite() { mx } else { 0.0 };
    let my = if my.is_finite() { my } else { 0.0 };
    let mz = if mz.is_finite() { mz } else { 0.0 };
    let bps = ((mx * mx + mz * mz).sqrt() * 20.0).clamp(0.0, 100.0);
    let vertical = (my * 20.0).clamp(-100.0, 100.0);
    format!("Speed {bps:.1} b/s  vert {vertical:+.1}")
}

/// Reach in blocks with two decimals; `--` when nothing valid was recorded (0 or > 16).
pub fn format_reach(reach: f32) -> String {
    if reach.is_finite() && reach > 0.0 && reach <= 16.0 {
        format!("Reach {reach:.2}")
    } else {
        "Reach --".to_string()
    }
}

/// Held item line: empty when nothing is held, `Name xN` when the stack has more than one.
pub fn format_held_item(name: &str, count: i32) -> String {
    let name = ojbs_core::game_state::clean_display_text(name, ojbs_core::game_state::MAX_HELD_ITEM_CHARS);
    if name.is_empty() {
        return String::new();
    }
    let count = count.clamp(0, ojbs_core::game_state::MAX_HELD_COUNT);
    if count > 1 {
        format!("{name} x{count}")
    } else {
        name
    }
}

fn draw_velocity(canvas: &mut Canvas, cfg: &Config, state: Option<&GameState>, s: f32) {
    let Some(m) = enabled_module(cfg, "velocity") else {
        return;
    };
    let Some(state) = state.filter(|st| st.in_game) else {
        return;
    };
    let text = format_velocity(state.motion_x, state.motion_y, state.motion_z);
    draw_status_panel(canvas, &cfg.hud.theme, "velocity", m, &text, s);
}

fn draw_reach(canvas: &mut Canvas, cfg: &Config, state: Option<&GameState>, s: f32) {
    let Some(m) = enabled_module(cfg, "reach") else {
        return;
    };
    let Some(state) = state.filter(|st| st.in_game) else {
        return;
    };
    let text = format_reach(state.reach);
    draw_status_panel(canvas, &cfg.hud.theme, "reach", m, &text, s);
}

fn draw_item_counter(canvas: &mut Canvas, cfg: &Config, state: Option<&GameState>, s: f32) {
    let Some(m) = enabled_module(cfg, "item_counter") else {
        return;
    };
    let Some(state) = state.filter(|st| st.in_game) else {
        return;
    };
    let text = format_held_item(&state.held_item, state.held_count);
    if text.is_empty() {
        return;
    }
    draw_status_panel(canvas, &cfg.hud.theme, "item_counter", m, &text, s);
}

/// Truncates `text` with a trailing `...` until it fits `max_w` at `px`. Used so a hostile
/// or oversized snapshot can never push a panel line past the canvas edge.
fn fit_text(canvas: &Canvas, text: &str, px: f32, max_w: f32) -> String {
    if canvas.text_width(text, px) <= max_w {
        return text.to_string();
    }
    let ell_w = canvas.text_width("...", px);
    if max_w <= ell_w {
        return String::new();
    }
    let chars: Vec<char> = text.chars().collect();
    // Longest prefix whose width plus the ellipsis still fits (prefix width is monotonic).
    let (mut lo, mut hi) = (0usize, chars.len());
    while lo < hi {
        let mid = (lo + hi + 1) / 2;
        let prefix: String = chars[..mid].iter().collect();
        if canvas.text_width(&prefix, px) + ell_w <= max_w {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    let mut out: String = chars[..lo].iter().collect();
    out.truncate(out.trim_end().len());
    out.push_str("...");
    out
}

/// Draws `text` with the top of its line box at `top_y`; when `shadow` is set, a dark
/// one-scaled-pixel offset copy goes underneath. Returns the advance width.
#[allow(clippy::too_many_arguments)]
fn draw_optional_shadow(
    canvas: &mut Canvas,
    x: f32,
    top_y: f32,
    text: &str,
    px: f32,
    color: [u8; 4],
    shadow: bool,
    s: f32,
) -> f32 {
    if shadow {
        canvas.draw_text(x + s, top_y + s, text, px, [0, 0, 0, 160]);
    }
    canvas.draw_text(x, top_y, text, px, color)
}

/// Draws a multi-line panel (title + rows) at the module's anchor. The panel is pinned inside
/// the canvas and its rows are capped to the canvas height, so oversized sidebar/tab data can
/// make it huge but never throw it off-screen. Shared by the scoreboard and staff-list modules.
#[allow(clippy::too_many_arguments)]
fn draw_list_panel(
    canvas: &mut Canvas,
    theme: &Theme,
    id: &'static str,
    m: &ModuleConfig,
    title: &str,
    rows: &[String],
    s: f32,
) {
    if rows.is_empty() && title.is_empty() {
        return;
    }
    let px = 12.0 * s;
    let pad_x = 8.0 * s;
    let pad_y = 5.0 * s;
    let row_h = (canvas.line_height(px) + 4.0 * s).max(1.0);
    let cw = canvas.width() as f32;
    let ch = canvas.height() as f32;

    // Keep only the rows that fit vertically; the title always keeps its row.
    let title_row = usize::from(!title.is_empty());
    let max_lines = (((ch - pad_y * 2.0) / row_h).floor().max(1.0)) as usize;
    let rows = &rows[..rows.len().min(max_lines.saturating_sub(title_row))];
    if rows.is_empty() && title.is_empty() {
        return;
    }

    // Longest line decides the panel width; nothing is allowed to exceed the canvas.
    let max_text_w = (cw - pad_x * 2.0).max(0.0);
    let title = fit_text(canvas, title, px, max_text_w);
    let rows: Vec<String> = rows
        .iter()
        .map(|row| fit_text(canvas, row, px, max_text_w))
        .collect();
    let mut widest = if title.is_empty() {
        0.0f32
    } else {
        canvas.text_width(&title, px)
    };
    for row in &rows {
        widest = widest.max(canvas.text_width(row, px));
    }
    let w = (widest + pad_x * 2.0).min(cw);
    let lines = rows.len() + usize::from(!title.is_empty());
    let h = lines as f32 * row_h + pad_y * 2.0;
    let (x, y) = resolve_position(m, w, h, cw, ch, s);
    // Pin inside the canvas: oversized panels hug the top-left instead of running off it.
    let x = x.clamp(0.0, (cw - w).max(0.0));
    let y = y.clamp(0.0, (ch - h).max(0.0));
    canvas.note_bounds(id, x, y, w, h);
    draw_panel(canvas, theme, m, x, y, w, h, s);
    let shadow = m.option_bool("textShadow").unwrap_or(true);
    let line_h = canvas.line_height(px);
    let lines = rows.len() + usize::from(!title.is_empty());
    let mut index = 0usize;
    if !title.is_empty() {
        let top = crate::canvas::lunar_multiline_top(y, h, line_h, lines, index);
        draw_optional_shadow(canvas, x + pad_x, top, &title, px, theme.accent, shadow, s);
        index += 1;
    }
    for row in &rows {
        let top = crate::canvas::lunar_multiline_top(y, h, line_h, lines, index);
        draw_optional_shadow(canvas, x + pad_x, top, row, px, theme.text, shadow, s);
        index += 1;
    }
}

fn draw_scoreboard(canvas: &mut Canvas, cfg: &Config, state: Option<&GameState>, s: f32) {
    let Some(m) = enabled_module(cfg, "scoreboard") else {
        return;
    };
    let Some(state) = state.filter(|st| st.in_game) else {
        return;
    };
    let title = ojbs_core::game_state::clean_display_text(
        &state.sidebar_title,
        ojbs_core::game_state::MAX_SIDEBAR_TITLE_CHARS,
    );
    let rows: Vec<String> = state
        .sidebar_lines
        .iter()
        .take(ojbs_core::game_state::MAX_SIDEBAR_LINES)
        .map(|line| {
            ojbs_core::game_state::clean_display_text(
                line,
                ojbs_core::game_state::MAX_SIDEBAR_LINE_CHARS,
            )
        })
        .filter(|line| !line.is_empty())
        .collect();
    if rows.is_empty() {
        return;
    }
    draw_list_panel(canvas, &cfg.hud.theme, "scoreboard", m, &title, &rows, s);
}

fn draw_staff_list(canvas: &mut Canvas, cfg: &Config, state: Option<&GameState>, s: f32) {
    let Some(m) = enabled_module(cfg, "staff_list") else {
        return;
    };
    let Some(state) = state.filter(|st| st.in_game) else {
        return;
    };
    let title = ojbs_core::game_state::clean_display_text(
        m.option_str("title").unwrap_or("Staff List"),
        MAX_LIST_TITLE_CHARS,
    );
    let rows: Vec<String> = state
        .tab_players
        .iter()
        .take(ojbs_core::game_state::MAX_TAB_PLAYERS)
        .map(|name| {
            ojbs_core::game_state::clean_display_text(
                name,
                ojbs_core::game_state::MAX_TAB_PLAYER_CHARS,
            )
        })
        .filter(|name| !name.is_empty())
        .collect();
    if rows.is_empty() {
        return;
    }
    draw_list_panel(canvas, &cfg.hud.theme, "staff_list", m, &title, &rows, s);
}

/// Filled fraction bar (background track + accent fill) used by the XP and food modules.
#[allow(clippy::too_many_arguments)]
fn draw_progress_bar(
    canvas: &mut Canvas,
    theme: &Theme,
    id: &'static str,
    m: &ModuleConfig,
    label: &str,
    fraction: f32,
    s: f32,
) {
    let fraction = if fraction.is_finite() {
        fraction.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let px = 12.0 * s;
    let pad_x = 8.0 * s;
    let pad_y = 5.0 * s;
    let bar_h = 7.0 * s;
    let label_h = canvas.line_height(px);
    let w = 140.0 * s;
    let h = label_h + bar_h + pad_y * 2.0 + 3.0 * s;
    let cw = canvas.width() as f32;
    let ch = canvas.height() as f32;
    let (x, y) = place(canvas, id, m, w, h, cw, ch, s);
    draw_panel(canvas, theme, m, x, y, w, h, s);
    let label = fit_text(canvas, label, px, (w - pad_x * 2.0).max(0.0));
    let shadow = m.option_bool("textShadow").unwrap_or(true);
    draw_optional_shadow(canvas, x + pad_x, y + pad_y, &label, px, theme.text, shadow, s);
    let track_y = y + pad_y + label_h + 3.0 * s;
    let track_w = w - pad_x * 2.0;
    canvas.fill_rounded_rect(x + pad_x, track_y, track_w, bar_h, bar_h * 0.5, theme.border);
    if fraction > 0.0 {
        canvas.fill_rounded_rect(
            x + pad_x,
            track_y,
            track_w * fraction,
            bar_h,
            bar_h * 0.5,
            theme.accent,
        );
    }
}

fn draw_xp_bar(canvas: &mut Canvas, cfg: &Config, state: Option<&GameState>, s: f32) {
    let Some(m) = enabled_module(cfg, "xp_bar") else {
        return;
    };
    let Some(state) = state.filter(|st| st.in_game) else {
        return;
    };
    let next_level = state.xp_level.saturating_mul(10).saturating_add(10);
    let label = format!("XP {} ({}/{})", state.xp_level, state.xp_total, next_level);
    draw_progress_bar(canvas, &cfg.hud.theme, "xp_bar", m, &label, state.xp_progress, s);
}

fn draw_food_bar(canvas: &mut Canvas, cfg: &Config, state: Option<&GameState>, s: f32) {
    let Some(m) = enabled_module(cfg, "food_bar") else {
        return;
    };
    let Some(state) = state.filter(|st| st.in_game) else {
        return;
    };
    let food = if state.food.is_finite() {
        state.food.clamp(0.0, 20.0)
    } else {
        0.0
    };
    let saturation = if state.saturation.is_finite() {
        state.saturation.max(0.0)
    } else {
        0.0
    };
    let label = format!("Food {food:.0}/20  Sat {saturation:.1}");
    draw_progress_bar(canvas, &cfg.hud.theme, "food_bar", m, &label, food / 20.0, s);
}

#[allow(clippy::too_many_arguments)]
fn draw_key(
    canvas: &mut Canvas,
    theme: &Theme,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    radius: f32,
    pressed: bool,
    label: &str,
    sub: Option<&str>,
    base: f32,
) {
    let bg = if pressed { theme.key_pressed } else { theme.key };
    canvas.fill_rounded_rect(x, y, w, h, radius, bg);
    canvas.stroke_rounded_rect(x, y, w, h, radius, 1.0, theme.border);

    let cx = x + w * 0.5;
    let label_px = base * 0.42;
    match sub {
        Some(sub) => {
            canvas.draw_text_vcenter_centered(cx, y + h * 0.36, label, label_px, theme.text);
            let sub_px = base * 0.28;
            let sub_color = if pressed { [255, 255, 255, 235] } else { theme.text_dim };
            canvas.draw_text_vcenter_centered(cx, y + h * 0.72, sub, sub_px, sub_color);
        }
        None => {
            canvas.draw_text_vcenter_centered(cx, y + h * 0.5, label, label_px, theme.text);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ojbs_core::Config;

    fn test_canvas() -> Canvas {
        let bytes = std::fs::read(r"C:\Windows\Fonts\consolab.ttf")
            .or_else(|_| std::fs::read(r"C:\Windows\Fonts\segoeui.ttf"))
            .expect("system font");
        Canvas::new(1280, 720, &bytes).unwrap()
    }

    fn count_painted(canvas: &Canvas) -> usize {
        canvas.pixels().iter().filter(|&&p| p != 0).count()
    }

    #[test]
    fn default_render_paints_all_four_modules() {
        let mut canvas = test_canvas();
        let cfg = Config::new();
        let mut input = InputState::new();
        let now = Instant::now();
        render(&mut canvas, &cfg, &mut input, now, LocalTime::new(13, 5, 9), None, 0);

        // Each module lives in its own corner region.
        let painted = |x0: usize, y0: usize, x1: usize, y1: usize| -> usize {
            let mut n = 0;
            for y in y0..y1 {
                for x in x0..x1 {
                    if canvas.pixels()[y * 1280 + x] != 0 {
                        n += 1;
                    }
                }
            }
            n
        };
        assert!(painted(0, 0, 400, 110) > 500, "watermark + clock should paint top-left");
        assert!(painted(0, 560, 400, 720) > 300, "cps should paint bottom-left");
        assert!(painted(1000, 500, 1280, 720) > 800, "keystrokes should paint bottom-right");
    }

    #[test]
    fn disabled_modules_draw_nothing_and_all_off_is_empty() {
        let mut canvas = test_canvas();
        let mut cfg = Config::new();
        for def in ojbs_core::REGISTRY {
            cfg.modules.get_mut(def.id).unwrap().enabled = false;
        }
        let mut input = InputState::new();
        render(&mut canvas, &cfg, &mut input, Instant::now(), LocalTime::new(0, 0, 0), None, 0);
        assert_eq!(count_painted(&canvas), 0);

        // Enable only the clock: the keystrokes corner stays empty.
        cfg.modules.get_mut("clock").unwrap().enabled = true;
        render(&mut canvas, &cfg, &mut input, Instant::now(), LocalTime::new(0, 0, 0), None, 0);
        let br: usize = (500..720)
            .flat_map(|y| (1000..1280).map(move |x| (x, y)))
            .filter(|&(x, y)| canvas.pixels()[y * 1280 + x] != 0)
            .count();
        assert_eq!(br, 0);
        assert!(count_painted(&canvas) > 100);
    }

    #[test]
    fn pressing_keys_and_clicking_adds_accent_pixels() {
        let mut canvas = test_canvas();
        // Only the keystrokes module, so the diff is purely key highlights.
        let mut cfg = Config::new();
        for def in ojbs_core::REGISTRY {
            cfg.modules.get_mut(def.id).unwrap().enabled = def.id == "keystrokes";
        }
        let mut input = InputState::new();
        let now = Instant::now();

        render(&mut canvas, &cfg, &mut input, now, LocalTime::new(12, 0, 0), None, 0);
        let idle = canvas.pixels().to_vec();
        let accent = cfg.hud.theme.accent;
        let count_accent = |px: &[u32]| -> usize {
            px.iter()
                .filter(|&&p| {
                    let (r, g, b) = (((p >> 16) & 0xff) as i32, ((p >> 8) & 0xff) as i32, (p & 0xff) as i32);
                    (r - accent[0] as i32).abs() < 40
                        && (g - accent[1] as i32).abs() < 40
                        && (b - accent[2] as i32).abs() < 40
                })
                .count()
        };
        assert_eq!(count_accent(&idle), 0, "idle keys should use the neutral key color");

        input.key_down(VK_W, now);
        input.mouse_down(MouseButton::Left, now);
        input.mouse_down(MouseButton::Left, now);
        render(&mut canvas, &cfg, &mut input, now + std::time::Duration::from_millis(10), LocalTime::new(12, 0, 0), None, 0);
        let pressed = canvas.pixels().to_vec();
        let lit = count_accent(&pressed);
        assert!(lit > 600, "W + LMB pressed should light accent, got {lit}");
        assert!(pressed != idle);

        input.key_up(VK_W);
        input.mouse_up(MouseButton::Left);
        render(&mut canvas, &cfg, &mut input, now + std::time::Duration::from_millis(20), LocalTime::new(12, 0, 0), None, 0);
        assert_eq!(count_accent(canvas.pixels()), 0, "released keys return to neutral");
    }

    /// A module carrying an exact Lunar anchor and raw inward offsets.
    fn lunar_module(a: LunarAnchor, dx: i32, dy: i32) -> ModuleConfig {
        let mut m = ModuleConfig::from_def(ojbs_core::find("fps").unwrap());
        set_lunar_anchor(&mut m, a);
        m.dx = dx;
        m.dy = dy;
        m
    }

    #[test]
    fn ten_anchors_follow_lunar_origins_at_both_resolutions() {
        let (w, h) = (100.0f32, 30.0f32);
        // (anchor, 1920x1080, 854x480) with zero offsets, from the documented formulas.
        let cases = [
            (LunarAnchor::TopLeft, (2.0, 2.0), (2.0, 2.0)),
            (LunarAnchor::TopCenter, (910.0, 2.0), (377.0, 2.0)),
            (LunarAnchor::TopRight, (1818.0, 2.0), (752.0, 2.0)),
            (LunarAnchor::MiddleLeft, (2.0, 525.0), (2.0, 225.0)),
            (LunarAnchor::MiddleCenter, (910.0, 525.0), (377.0, 225.0)),
            (LunarAnchor::MiddleRight, (1818.0, 525.0), (752.0, 225.0)),
            (LunarAnchor::BottomLeft, (2.0, 1048.0), (2.0, 448.0)),
            (LunarAnchor::BottomCenterLeft, (890.0, 1048.0), (357.0, 448.0)),
            (LunarAnchor::BottomCenterRight, (930.0, 1048.0), (397.0, 448.0)),
            (LunarAnchor::BottomRight, (1818.0, 1048.0), (752.0, 448.0)),
        ];
        for (anchor, big, small) in cases {
            let m = lunar_module(anchor, 0, 0);
            assert_eq!(
                resolve_lunar_position(&m, w, h, 1920.0, 1080.0, 1.0),
                big,
                "{anchor:?} at 1920x1080"
            );
            assert_eq!(
                resolve_lunar_position(&m, w, h, 854.0, 480.0, 1.0),
                small,
                "{anchor:?} at 854x480"
            );
        }
        // PAD is the documented 2 px and the bottom-centre pair reaches 30 px.
        assert_eq!(PAD, 2.0);
        assert_eq!(ojbs_core::hud_model::BOTTOM_CENTER_REACH, 30.0);
        let m = lunar_module(LunarAnchor::TopLeft, 0, 0);
        assert_eq!(resolve_lunar_position(&m, w, h, 1920.0, 1080.0, 1.0), (PAD, PAD));
    }

    #[test]
    fn offsets_stay_inward_on_every_anchor() {
        // The sign convention is OjbsHelper#hudInwardX/Y exactly: positive dx points
        // left only for the right family, positive dy points up for the bottom family.
        let (w, h) = (100.0f32, 30.0f32);
        for anchor in LunarAnchor::ALL {
            let base = lunar_module(anchor, 0, 0);
            let moved = lunar_module(anchor, 10, 20);
            let (bx, by) = resolve_lunar_position(&base, w, h, 1920.0, 1080.0, 1.0);
            let (mx, my) = resolve_lunar_position(&moved, w, h, 1920.0, 1080.0, 1.0);
            let want_x = if anchor.faces_right() { bx - 10.0 } else { bx + 10.0 };
            let want_y = if anchor.is_bottom() { by - 20.0 } else { by + 20.0 };
            assert_eq!((mx, my), (want_x, want_y), "{anchor:?}");
        }
    }

    #[test]
    fn anchors_match_the_helper_enum_order_and_families() {
        // OjbsHelper.HUD_ANCHOR_* declaration order (the Java editor's ANCHOR_IDS).
        let ids: Vec<&str> = LunarAnchor::ALL.iter().map(|a| a.id()).collect();
        assert_eq!(
            ids,
            [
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
            ]
        );
        // OjbsHelper#hudIsRightFamily and #hudIsBottomFamily.
        for a in LunarAnchor::ALL {
            let right = matches!(
                a,
                LunarAnchor::TopRight | LunarAnchor::MiddleRight | LunarAnchor::BottomRight
            );
            let bottom = matches!(
                a,
                LunarAnchor::BottomLeft
                    | LunarAnchor::BottomCenterLeft
                    | LunarAnchor::BottomCenterRight
                    | LunarAnchor::BottomRight
            );
            assert_eq!(a.faces_right(), right, "{a:?} right family");
            assert_eq!(a.is_bottom(), bottom, "{a:?} bottom family");
        }
        // Both bottom-centre anchors move right with a positive dx, like hudInwardX.
        for a in [
            LunarAnchor::BottomCenterLeft,
            LunarAnchor::BottomCenterRight,
        ] {
            let base = lunar_module(a, 0, 0);
            let moved = lunar_module(a, 10, 0);
            let x0 = resolve_lunar_position(&base, 100.0, 30.0, 1920.0, 1080.0, 1.0).0;
            let x1 = resolve_lunar_position(&moved, 100.0, 30.0, 1920.0, 1080.0, 1.0).0;
            assert_eq!(x1, x0 + 10.0, "{a:?}");
        }
    }

    #[test]
    fn anchor_origins_agree_with_the_core_hud_model() {
        use ojbs_core::hud_model;
        let (w, h) = (100.0f32, 30.0f32);
        for a in LunarAnchor::ALL {
            for (cw, ch) in [(1920.0, 1080.0), (854.0, 480.0)] {
                let local = anchor_origin(a, w, h, cw, ch);
                let core = hud_model::resolve(
                    a.hud_anchor(),
                    0.0,
                    0.0,
                    w,
                    h,
                    cw,
                    ch,
                    hud_model::PAD_DEFAULT,
                );
                assert_eq!(local, core, "{a:?} at {cw}x{ch}");
            }
        }
    }

    #[test]
    fn scaled_resolution_pins_the_anchor_and_keeps_offsets() {
        // Drift regression (D5): pivot = position - edgeRate * scale must not move when
        // the element scale changes, and dx/dy must land unchanged on the canvas.
        let (w, h) = (100.0f32, 30.0f32);
        for a in LunarAnchor::ALL {
            for (cw, ch) in [(1920.0, 1080.0), (854.0, 480.0)] {
                let pivot_at = |s: f32| {
                    let m = lunar_module(a, 13, 7);
                    let (x, y) = resolve_lunar_position(&m, w * s, h * s, cw, ch, s);
                    let local = anchor_pivot(a, x, y, w * s, h * s, s);
                    // The local pivot is the core model's, given the unscaled extent.
                    let core =
                        ojbs_core::hud_model::scale_pivot(a.hud_anchor(), x, y, w, h, s);
                    assert_eq!(core, local, "{a:?} core pivot at {cw}x{ch} scale {s}");
                    local
                };
                let want = pivot_at(1.0);
                for s in [0.5, 0.75, 1.5, 2.0, 3.75] {
                    let got = pivot_at(s);
                    assert!(
                        (got.0 - want.0).abs() < 1e-3 && (got.1 - want.1).abs() < 1e-3,
                        "{a:?} at {cw}x{ch} scale {s}: {got:?} != {want:?}"
                    );
                }

                let zero = lunar_module(a, 0, 0);
                let moved = lunar_module(a, 13, 7);
                for s in [1.0f32, 2.0] {
                    let p0 = resolve_lunar_position(&zero, w * s, h * s, cw, ch, s);
                    let p1 = resolve_lunar_position(&moved, w * s, h * s, cw, ch, s);
                    let wx = if a.faces_right() { -13.0 } else { 13.0 };
                    let wy = if a.is_bottom() { -7.0 } else { 7.0 };
                    assert_eq!((p1.0 - p0.0, p1.1 - p0.1), (wx, wy), "{a:?} s {s}");
                }
            }
        }

        // The documented scale-2 positions: the 30 px bottom-centre reach and the 2 px
        // screen pad both scale with the element, exactly like the helper's matrix.
        let m = lunar_module(LunarAnchor::BottomCenterLeft, 0, 0);
        assert_eq!(
            resolve_lunar_position(&m, 200.0, 60.0, 1920.0, 1080.0, 2.0),
            (1920.0 * 0.5 - 200.0 + 60.0, 1080.0 - 60.0 - 4.0)
        );
        let m = lunar_module(LunarAnchor::TopRight, 0, 0);
        assert_eq!(
            resolve_lunar_position(&m, 200.0, 60.0, 1920.0, 1080.0, 2.0),
            (1920.0 - 200.0 - 4.0, 4.0)
        );
    }

    #[test]
    fn lunar_anchor_cycle_covers_all_ten_and_wraps() {
        let mut a = LunarAnchor::TopLeft;
        let mut seen = vec![a];
        for _ in 0..9 {
            a = next_lunar_anchor(a);
            seen.push(a);
        }
        assert_eq!(seen, LunarAnchor::ALL);
        assert_eq!(next_lunar_anchor(a), LunarAnchor::TopLeft);
        for anchor in LunarAnchor::ALL {
            assert_eq!(LunarAnchor::from_id(anchor.id()), Some(anchor));
        }
        assert_eq!(LunarAnchor::from_id("middleCenter"), Some(LunarAnchor::MiddleCenter));
        assert_eq!(LunarAnchor::from_id("nonsense"), None);
    }

    #[test]
    fn legacy_configs_without_lunar_fields_still_load() {
        // A pre-Lunar file: kebab-case core anchors, no lunarAnchor, no panelIndex.
        let cfg = Config::from_json_str(
            r#"{
                "modules": {
                    "fps":    { "anchor": "top-right", "dx": 14, "dy": 14 },
                    "cps":    { "anchor": "bottom-left" },
                    "clock":  { "enabled": false }
                },
                "hud": { "scale": 1.25 }
            }"#,
        )
        .unwrap();
        assert_eq!(lunar_anchor(cfg.module("fps").unwrap()), LunarAnchor::TopRight);
        assert_eq!(lunar_anchor(cfg.module("cps").unwrap()), LunarAnchor::BottomLeft);
        assert_eq!(lunar_anchor(cfg.module("clock").unwrap()), LunarAnchor::TopLeft);
        assert_eq!(panel_index(cfg.module("fps").unwrap()), 0);
        assert_eq!(
            resolve_position(cfg.module("fps").unwrap(), 100.0, 30.0, 1920.0, 1080.0, 1.0),
            (1818.0 - 14.0, 2.0 + 14.0)
        );
        assert_eq!(cfg.hud.scale, 1.25);

        // The extended anchor rides in options and wins over the core field; an unknown
        // id falls back to the core anchor instead of failing the load.
        let cfg = Config::from_json_str(
            r#"{"modules": {
                "fps": { "anchor": "top-left", "options": { "lunarAnchor": "bottomCenterRight" } },
                "ping": { "anchor": "top-right", "options": { "lunarAnchor": "notAnAnchor" } }
            }}"#,
        )
        .unwrap();
        assert_eq!(lunar_anchor(cfg.module("fps").unwrap()), LunarAnchor::BottomCenterRight);
        assert_eq!(lunar_anchor(cfg.module("ping").unwrap()), LunarAnchor::TopRight);
    }

    #[test]
    fn panel_index_orders_the_stack_with_unset_last_and_stable_ties() {
        let mut cfg = Config::new();
        let registry: Vec<&str> = REGISTRY.iter().map(|d| d.id).collect();
        assert_eq!(ordered_ids(&cfg), registry, "unset panelIndex keeps registry order");

        // fps=1 first, scoreboard and staff_list share 5 and keep registry order,
        // everything else (unset) follows in registry order.
        set_panel_index(cfg.modules.get_mut("staff_list").unwrap(), 5);
        set_panel_index(cfg.modules.get_mut("scoreboard").unwrap(), 5);
        set_panel_index(cfg.modules.get_mut("fps").unwrap(), 1);
        let ordered = ordered_ids(&cfg);
        assert_eq!(ordered[0], "fps");
        assert_eq!(&ordered[1..3], &["scoreboard", "staff_list"]);
        let rest: Vec<&str> = registry
            .iter()
            .copied()
            .filter(|id| !["fps", "scoreboard", "staff_list"].contains(id))
            .collect();
        assert_eq!(&ordered[3..], &rest[..]);
        assert_eq!(ordered.len(), registry.len());

        // Numeric and string forms both parse; zero means unset.
        let m = cfg.modules.get_mut("ping").unwrap();
        m.options.insert("panelIndex".into(), Value::from(7));
        assert_eq!(panel_index(m), 7);
        m.options.insert("panelIndex".into(), Value::String("9".into()));
        assert_eq!(panel_index(m), 9);
        m.options.insert("panelIndex".into(), Value::String("junk".into()));
        assert_eq!(panel_index(m), 0);
        set_panel_index(m, 3);
        assert_eq!(panel_index(m), 3);
        set_panel_index(m, 0);
        assert!(!m.options.contains_key("panelIndex"), "zero removes the option");
    }

    #[test]
    fn render_records_boxes_and_editor_mode_keeps_placeholders() {
        let mut canvas = test_canvas();
        let cfg = Config::new();
        let mut input = InputState::new();
        let plain = render(
            &mut canvas,
            &cfg,
            &mut input,
            Instant::now(),
            LocalTime::new(0, 0, 0),
            None,
            0,
        );
        let plain_pixels = canvas.pixels().to_vec();
        assert!(plain.iter().any(|b| b.id == "watermark"), "always-visible module has a box");
        assert!(
            !plain.iter().any(|b| b.id == "coordinates"),
            "a state module without live data draws no box in normal mode"
        );

        // Normal-mode rendering is byte-identical through the editor-capable entry point.
        let again = render_with(
            &mut canvas,
            &cfg,
            &mut input,
            Instant::now(),
            LocalTime::new(0, 0, 0),
            None,
            0,
            false,
        );
        assert_eq!(plain, again);
        assert_eq!(plain_pixels, canvas.pixels());

        // Editor mode gives every enabled module a draggable box, even with no live data.
        let edited = render_with(
            &mut canvas,
            &cfg,
            &mut input,
            Instant::now(),
            LocalTime::new(0, 0, 0),
            None,
            0,
            true,
        );
        for def in ojbs_core::REGISTRY {
            if cfg.module(def.id).map(|m| m.enabled).unwrap_or(false) {
                assert!(edited.iter().any(|b| b.id == def.id), "{} needs a box", def.id);
            }
        }
    }

    #[test]
    fn per_module_scale_option_grows_that_module() {
        let mut canvas = test_canvas();
        let mut cfg = Config::new();
        for def in ojbs_core::REGISTRY {
            cfg.modules.get_mut(def.id).unwrap().enabled = def.id == "keystrokes";
        }
        let mut input = InputState::new();
        let first = render(
            &mut canvas,
            &cfg,
            &mut input,
            Instant::now(),
            LocalTime::new(0, 0, 0),
            None,
            0,
        );
        let small = first.iter().find(|b| b.id == "keystrokes").copied().unwrap();
        cfg.modules.get_mut("keystrokes").unwrap().options.insert(
            "scale".into(),
            serde_json::Value::from(2.0),
        );
        let second = render(
            &mut canvas,
            &cfg,
            &mut input,
            Instant::now(),
            LocalTime::new(0, 0, 0),
            None,
            0,
        );
        let big = second.iter().find(|b| b.id == "keystrokes").copied().unwrap();
        assert!(big.w > small.w * 1.5, "{} -> {}", small.w, big.w);
        assert!(big.h > small.h * 1.5, "{} -> {}", small.h, big.h);
        // The option is clamped, not trusted: a silly value behaves like the ceiling.
        cfg.modules.get_mut("keystrokes").unwrap().options.insert(
            "scale".into(),
            serde_json::Value::from(999.0),
        );
        render(&mut canvas, &cfg, &mut input, Instant::now(), LocalTime::new(0, 0, 0), None, 0);
        assert!(count_painted(&canvas) > 0);
    }

    #[test]
    fn compass_and_xyz_formatting() {
        assert_eq!(compass_direction(0.0), "S");
        assert_eq!(compass_direction(90.0), "W");
        assert_eq!(compass_direction(180.0), "N");
        assert_eq!(compass_direction(-180.0), "N");
        assert_eq!(compass_direction(-90.0), "E");
        assert_eq!(compass_direction(44.0), "S");
        assert_eq!(compass_direction(46.0), "W");
        // Exact sector boundaries stay on the lower sector (D38: 45 used to read W).
        assert_eq!(compass_direction(45.0), "S");
        assert_eq!(compass_direction(135.0), "W");
        assert_eq!(compass_direction(-135.0), "N");
        assert_eq!(compass_direction(225.0), "N");
        assert_eq!(compass_direction(315.0), "E");
        assert_eq!(compass_direction(-45.0), "E");
        assert_eq!(compass_direction(f32::NAN), "S");
        let state = GameState {
            in_game: true,
            x: 123.9,
            y: 64.0,
            z: -987.2,
            yaw: 90.0,
            ..Default::default()
        };
        assert_eq!(
            format_xyz(&state, true),
            "X: 123.90, Y: 64.00, Z: -987.20, C: 7, -62  W"
        );
        assert_eq!(format_xyz(&state, false), "123.90, 64.00, -987.20  W");
        // Chunks use floor, not truncation, for negative coordinates.
        let edge = GameState {
            in_game: true,
            x: -0.5,
            z: -16.5,
            ..Default::default()
        };
        assert_eq!(
            format_xyz(&edge, true),
            "X: -0.50, Y: 0.00, Z: -16.50, C: -1, -2  S"
        );
    }

    #[test]
    fn lunar_text_formats_for_fps_cps_and_day() {
        assert_eq!(format_fps(60), "60 FPS");
        assert_eq!(format_fps(0), "0 FPS");
        assert_eq!(format_cps(0, 0), "0 | 0 CPS");
        assert_eq!(format_cps(7, 3), "7 | 3 CPS");
        assert_eq!(format_day(0), "Day 0", "day 0 is a real day at world start");
        assert_eq!(format_day(42), "Day 42");
        assert_eq!(format_day(-1), "Day -1");
    }

    #[test]
    fn panel_chrome_reads_rounded_and_border_options() {
        let mut cfg = Config::new();
        for def in ojbs_core::REGISTRY {
            cfg.modules.get_mut(def.id).unwrap().enabled = def.id == "coordinates";
        }
        let state = GameState {
            in_game: true,
            ..Default::default()
        };
        fn paint(canvas: &mut Canvas, cfg: &Config, state: &GameState) -> Vec<u32> {
            let mut input = InputState::new();
            render(
                canvas,
                cfg,
                &mut input,
                Instant::now(),
                LocalTime::new(0, 0, 0),
                Some(state),
                0,
            );
            canvas.pixels().to_vec()
        }
        let mut canvas = test_canvas();
        // Defaults: radius 4 and no border, the helper's boolean defaults.
        let defaults = paint(&mut canvas, &cfg, &state);
        assert_eq!(
            corner_radius(cfg.module("coordinates").unwrap(), 1.0),
            4.0
        );
        cfg.modules
            .get_mut("coordinates")
            .unwrap()
            .options
            .insert("roundedCorners".into(), Value::from(false));
        assert_eq!(
            corner_radius(cfg.module("coordinates").unwrap(), 1.0),
            0.0
        );
        let square = paint(&mut canvas, &cfg, &state);
        let lit = |px: &[u32]| px.iter().filter(|&&p| p != 0).count();
        assert!(
            lit(&square) > lit(&defaults),
            "square corners cover more pixels ({} -> {})",
            lit(&defaults),
            lit(&square)
        );

        cfg.modules
            .get_mut("coordinates")
            .unwrap()
            .options
            .insert("roundedCorners".into(), Value::from(true));
        cfg.modules
            .get_mut("coordinates")
            .unwrap()
            .options
            .insert("border".into(), Value::from(true));
        let bordered = paint(&mut canvas, &cfg, &state);
        let changed = bordered
            .iter()
            .zip(&defaults)
            .filter(|(a, b)| a != b)
            .count();
        assert!(changed > 0, "border=true repaints the outline ({changed} pixels)");
    }

    #[test]
    fn text_shadow_defaults_on_and_reaches_status_panels() {
        let mut cfg = Config::new();
        for def in ojbs_core::REGISTRY {
            cfg.modules.get_mut(def.id).unwrap().enabled = def.id == "coordinates";
        }
        let state = GameState {
            in_game: true,
            ..Default::default()
        };
        fn paint(canvas: &mut Canvas, cfg: &Config, state: &GameState) -> Vec<u32> {
            let mut input = InputState::new();
            render(
                canvas,
                cfg,
                &mut input,
                Instant::now(),
                LocalTime::new(0, 0, 0),
                Some(state),
                0,
            );
            canvas.pixels().to_vec()
        }
        let mut canvas = test_canvas();
        let default = paint(&mut canvas, &cfg, &state);
        cfg.modules
            .get_mut("coordinates")
            .unwrap()
            .options
            .insert("textShadow".into(), Value::from(false));
        let off = paint(&mut canvas, &cfg, &state);
        let lum = |p: u32| ((p >> 16) & 0xff) + ((p >> 8) & 0xff) + (p & 0xff);
        let darker = default
            .iter()
            .zip(&off)
            .filter(|(a, b)| lum(**a) < lum(**b))
            .count();
        assert!(darker > 0, "textShadow defaults to on ({darker} darker pixels)");
        cfg.modules
            .get_mut("coordinates")
            .unwrap()
            .options
            .insert("textShadow".into(), Value::from(true));
        assert_eq!(paint(&mut canvas, &cfg, &state), default, "explicit true is the default");
    }

    #[test]
    fn state_modules_need_a_live_state() {
        let mut canvas = test_canvas();
        let mut cfg = Config::new();
        for def in ojbs_core::REGISTRY {
            let enabled = matches!(def.id, "coordinates" | "direction" | "fps" | "ping");
            cfg.modules.get_mut(def.id).unwrap().enabled = enabled;
        }
        let mut input = InputState::new();
        render(&mut canvas, &cfg, &mut input, Instant::now(), LocalTime::new(0, 0, 0), None, 0);
        assert_eq!(count_painted(&canvas), 0, "no state means no state modules");

        let state = GameState {
            in_game: true,
            x: 123.5,
            y: 64.0,
            z: -987.25,
            yaw: 90.0,
            pitch: 12.5,
            health: 20.0,
            fps: 240,
            ping: 42,
            updated_ms: 1,
            ..Default::default()
        };
        render(
            &mut canvas,
            &cfg,
            &mut input,
            Instant::now(),
            LocalTime::new(0, 0, 0),
            Some(&state),
            0,
        );
        fn painted(canvas: &Canvas, x0: usize, y0: usize, x1: usize, y1: usize) -> usize {
            let mut n = 0;
            for y in y0..y1 {
                for x in x0..x1 {
                    if canvas.pixels()[y * 1280 + x] != 0 {
                        n += 1;
                    }
                }
            }
            n
        }
        assert!(
            painted(&canvas, 0, 70, 700, 220) > 200,
            "coordinates + direction paint top-left below clock"
        );
        assert!(painted(&canvas, 800, 0, 1280, 160) > 200, "fps + ping paint top-right");

        // Not in game: coordinates and direction disappear, fps/ping stay.
        let mut idle = state.clone();
        idle.in_game = false;
        render(&mut canvas, &cfg, &mut input, Instant::now(), LocalTime::new(0, 0, 0), Some(&idle), 0);
        assert_eq!(
            painted(&canvas, 0, 70, 700, 220),
            0,
            "coordinates/direction hidden outside a world"
        );
        assert!(painted(&canvas, 800, 0, 1280, 160) > 100, "fps/ping still drawn");
    }

    #[test]
    fn potion_panel_is_capped_for_a_hostile_effect_list() {
        let mut canvas = test_canvas();
        let mut cfg = Config::new();
        for def in ojbs_core::REGISTRY {
            cfg.modules.get_mut(def.id).unwrap().enabled = def.id == "potion-effects";
        }
        let state = GameState {
            in_game: true,
            effects: (0..1_000)
                .map(|i| ojbs_core::PotionEffect {
                    id: 1,
                    duration: i,
                    amplifier: 0,
                })
                .collect(),
            ..Default::default()
        };
        let mut input = InputState::new();
        let bounds = render(
            &mut canvas,
            &cfg,
            &mut input,
            Instant::now(),
            LocalTime::new(0, 0, 0),
            Some(&state),
            0,
        );
        let panel = bounds
            .iter()
            .find(|b| b.id == "potion-effects")
            .expect("the panel draws");
        assert!(
            panel.h <= canvas.height() as f32,
            "1000 effects must not build a {}-px panel",
            panel.h
        );
    }

    #[test]
    fn armor_and_potions_render_and_hide() {
        let mut canvas = test_canvas();
        let mut cfg = Config::new();
        for def in ojbs_core::REGISTRY {
            cfg.modules.get_mut(def.id).unwrap().enabled =
                matches!(def.id, "armor-status" | "potion-effects");
        }
        let mut input = InputState::new();
        fn painted(canvas: &Canvas, x0: usize, y0: usize, x1: usize, y1: usize) -> usize {
            let mut n = 0;
            for y in y0..y1 {
                for x in x0..x1 {
                    if canvas.pixels()[y * 1280 + x] != 0 {
                        n += 1;
                    }
                }
            }
            n
        }
        let mut state = GameState {
            in_game: true,
            armor: 0.75,
            effects: vec![
                ojbs_core::PotionEffect { id: 1, duration: 1234, amplifier: 1 },
                ojbs_core::PotionEffect { id: 16, duration: 200, amplifier: 0 },
            ],
            ..Default::default()
        };
        render(
            &mut canvas,
            &cfg,
            &mut input,
            Instant::now(),
            LocalTime::new(0, 0, 0),
            Some(&state),
            0,
        );
        assert!(painted(&canvas, 0, 150, 700, 190) > 100, "armor panel paints at dy 158");
        assert!(painted(&canvas, 0, 190, 700, 300) > 200, "potion panel paints below armor");
        assert_eq!(painted(&canvas, 0, 300, 700, 720), 0, "nothing spills below the panels");

        // No active effects: the potion panel vanishes, armor stays.
        state.effects.clear();
        render(
            &mut canvas,
            &cfg,
            &mut input,
            Instant::now(),
            LocalTime::new(0, 0, 0),
            Some(&state),
            0,
        );
        assert!(painted(&canvas, 0, 150, 700, 190) > 100, "armor still there");
        assert_eq!(painted(&canvas, 0, 190, 700, 300), 0, "empty potion panel draws nothing");

        // Outside a world both hide.
        state.in_game = false;
        render(
            &mut canvas,
            &cfg,
            &mut input,
            Instant::now(),
            LocalTime::new(0, 0, 0),
            Some(&state),
            0,
        );
        assert_eq!(count_painted(&canvas), 0, "no armor or potions outside a world");
    }

    #[test]
    fn saturation_counter_day_server_memory_and_playtime_render() {
        let mut canvas = test_canvas();
        let mut cfg = Config::new();
        for def in ojbs_core::REGISTRY {
            cfg.modules.get_mut(def.id).unwrap().enabled = matches!(
                def.id,
                "saturation"
                    | "potion-counter"
                    | "day-counter"
                    | "server-address"
                    | "memory"
                    | "playtime"
            );
        }
        let mut input = InputState::new();
        fn painted(canvas: &Canvas, x0: usize, y0: usize, x1: usize, y1: usize) -> usize {
            let mut n = 0;
            for y in y0..y1 {
                for x in x0..x1 {
                    if canvas.pixels()[y * 1280 + x] != 0 {
                        n += 1;
                    }
                }
            }
            n
        }
        let state = GameState {
            in_game: true,
            food: 14.0,
            saturation: 3.5,
            effects: vec![
                ojbs_core::PotionEffect { id: 1, duration: 1234, amplifier: 1 },
                ojbs_core::PotionEffect { id: 16, duration: 200, amplifier: 0 },
            ],
            day: 42,
            server: "mc.example.net:25565".into(),
            memory_used_mb: 512,
            memory_total_mb: 2048,
            ..Default::default()
        };
        render(
            &mut canvas,
            &cfg,
            &mut input,
            Instant::now(),
            LocalTime::new(0, 0, 0),
            Some(&state),
            3725,
        );
        assert!(
            painted(&canvas, 0, 245, 700, 360) > 300,
            "saturation, potion counter and day counter paint down the left column"
        );
        assert!(
            painted(&canvas, 700, 80, 1280, 200) > 300,
            "server, memory and playtime paint down the right column"
        );

        // Singleplayer (no server) and no heap figures: those panels vanish, playtime stays.
        let mut bare = state.clone();
        bare.server.clear();
        bare.memory_used_mb = 0;
        bare.memory_total_mb = 0;
        render(
            &mut canvas,
            &cfg,
            &mut input,
            Instant::now(),
            LocalTime::new(0, 0, 0),
            Some(&bare),
            0,
        );
        assert!(painted(&canvas, 0, 245, 700, 360) > 300, "left panels stay");
        assert_eq!(painted(&canvas, 700, 80, 1280, 150), 0, "server and memory hide without data");
        assert!(painted(&canvas, 700, 150, 1280, 200) > 50, "playtime still paints");

        // Outside a world everything hides.
        bare.in_game = false;
        render(
            &mut canvas,
            &cfg,
            &mut input,
            Instant::now(),
            LocalTime::new(0, 0, 0),
            Some(&bare),
            0,
        );
        assert_eq!(count_painted(&canvas), 0);
    }

    #[test]
    fn playtime_formatting() {
        assert_eq!(format_playtime(0), "0:00:00");
        assert_eq!(format_playtime(59), "0:00:59");
        assert_eq!(format_playtime(60), "0:01:00");
        assert_eq!(format_playtime(3725), "1:02:05");
        assert_eq!(format_playtime(360_000), "100:00:00");
    }

    #[test]
    fn parity_helpers_format_and_clamp() {
        assert_eq!(format_velocity(0.0, 0.0, 0.0), "Speed 0.0 b/s  vert +0.0");
        assert_eq!(format_velocity(0.3, -0.08, 0.4), "Speed 10.0 b/s  vert -1.6");
        // Absurd values clamp instead of printing metres of digits.
        assert_eq!(format_velocity(10.0, 10.0, 10.0), "Speed 100.0 b/s  vert +100.0");
        // Non-finite motion from a corrupt snapshot reads as standing still.
        assert_eq!(
            format_velocity(f64::NAN, f64::INFINITY, f64::NEG_INFINITY),
            "Speed 0.0 b/s  vert +0.0"
        );

        assert_eq!(format_reach(0.0), "Reach --");
        assert_eq!(format_reach(-1.0), "Reach --");
        assert_eq!(format_reach(40.0), "Reach --");
        assert_eq!(format_reach(f32::NAN), "Reach --");
        assert_eq!(format_reach(f32::INFINITY), "Reach --");
        assert_eq!(format_reach(3.0), "Reach 3.00");
        assert_eq!(format_reach(2.954), "Reach 2.95");

        assert_eq!(format_held_item("", 1), "");
        assert_eq!(format_held_item("  ", 3), "");
        assert_eq!(format_held_item("Diamond Sword", 1), "Diamond Sword");
        assert_eq!(format_held_item("Diamond Sword", 0), "Diamond Sword");
        assert_eq!(format_held_item("Golden Apple", 12), "Golden Apple x12");
        assert_eq!(format_held_item("Stone\tTab", 2), "Stone Tab x2");
        let long = "x".repeat(200);
        let clipped = format_held_item(&long, 1);
        assert!(clipped.ends_with("..."));
        assert!(clipped.chars().count() <= ojbs_core::game_state::MAX_HELD_ITEM_CHARS + 3);
        assert_eq!(
            format_held_item("Arrow", i32::MAX),
            format!("Arrow x{}", ojbs_core::game_state::MAX_HELD_COUNT)
        );
    }

    #[test]
    fn parity_modules_render_and_hide() {
        let mut canvas = test_canvas();
        let mut cfg = Config::new();
        for def in ojbs_core::REGISTRY {
            cfg.modules.get_mut(def.id).unwrap().enabled = matches!(
                def.id,
                "velocity" | "reach" | "item_counter" | "scoreboard" | "staff_list" | "xp_bar" | "food_bar"
            );
        }
        let mut input = InputState::new();
        fn painted(canvas: &Canvas, x0: usize, y0: usize, x1: usize, y1: usize) -> usize {
            let mut n = 0;
            for y in y0..y1 {
                for x in x0..x1 {
                    if canvas.pixels()[y * 1280 + x] != 0 {
                        n += 1;
                    }
                }
            }
            n
        }
        let state = GameState {
            in_game: true,
            motion_x: 0.3,
            motion_y: -0.08,
            motion_z: 0.4,
            reach: 3.0,
            sidebar_title: "OJBS".into(),
            sidebar_lines: vec!["Online: 12".into(), "Queue: 3".into()],
            tab_players: vec!["killywilly".into(), "olliE".into()],
            held_item: "Diamond Sword".into(),
            held_count: 1,
            xp_level: 12,
            xp_total: 340,
            xp_progress: 0.4,
            food: 14.0,
            saturation: 3.5,
            ..Default::default()
        };
        render(
            &mut canvas,
            &cfg,
            &mut input,
            Instant::now(),
            LocalTime::new(0, 0, 0),
            Some(&state),
            0,
        );
        // velocity/reach/item sit in the bottom-left column, the scoreboard top-right, the
        // staff list bottom-right, and both bars above the left column.
        assert!(painted(&canvas, 0, 560, 400, 690) > 300, "velocity/reach/item paint bottom-left");
        assert!(painted(&canvas, 900, 150, 1280, 300) > 300, "scoreboard paints top-right");
        assert!(painted(&canvas, 900, 500, 1280, 720) > 300, "staff list paints bottom-right");
        assert!(painted(&canvas, 0, 480, 400, 560) > 100, "xp and food bars paint above the column");

        // Empty data hides the panels; in_game=false hides everything.
        let bare = GameState { in_game: true, ..Default::default() };
        render(&mut canvas, &cfg, &mut input, Instant::now(), LocalTime::new(0, 0, 0), Some(&bare), 0);
        assert_eq!(painted(&canvas, 900, 150, 1280, 300), 0, "empty scoreboard draws nothing");
        assert_eq!(painted(&canvas, 900, 500, 1280, 720), 0, "empty staff list draws nothing");

        let mut outside = state.clone();
        outside.in_game = false;
        render(&mut canvas, &cfg, &mut input, Instant::now(), LocalTime::new(0, 0, 0), Some(&outside), 0);
        assert_eq!(count_painted(&canvas), 0);
    }

    #[test]
    fn scale_change_grows_the_painted_area() {
        let mut canvas = test_canvas();
        let mut cfg = Config::new();
        for def in ojbs_core::REGISTRY {
            cfg.modules.get_mut(def.id).unwrap().enabled = def.id == "keystrokes";
        }
        let mut input = InputState::new();
        render(&mut canvas, &cfg, &mut input, Instant::now(), LocalTime::new(1, 2, 3), None, 0);
        let small = count_painted(&canvas);
        cfg.hud.scale = 2.0;
        render(&mut canvas, &cfg, &mut input, Instant::now(), LocalTime::new(1, 2, 3), None, 0);
        let big = count_painted(&canvas);
        assert!(big > small * 2, "2x scale should roughly quadruple area ({small} -> {big})");
    }

    fn painted_in(canvas: &Canvas, x0: usize, y0: usize, x1: usize, y1: usize) -> usize {
        let mut n = 0;
        for y in y0..y1.min(canvas.height() as usize) {
            for x in x0..x1.min(canvas.width() as usize) {
                if canvas.pixels()[y * canvas.width() as usize + x] != 0 {
                    n += 1;
                }
            }
        }
        n
    }

    #[test]
    fn legacy_config_without_new_module_keys_loads_defaults() {
        // A hud.json written before the parity modules existed: only old ids and a partial
        // options block. The registry merge must fill the seven new modules with defaults.
        let cfg = Config::from_json_str(
            r#"{
                "modules": {
                    "watermark": { "options": { "text": "old" } },
                    "clock": { "enabled": false }
                },
                "hud": { "scale": 1.25 }
            }"#,
        )
        .unwrap();
        for id in [
            "velocity",
            "reach",
            "scoreboard",
            "staff_list",
            "item_counter",
            "xp_bar",
            "food_bar",
        ] {
            let def = ojbs_core::find(id).unwrap();
            let m = cfg.module(id).unwrap_or_else(|| panic!("{id} missing after legacy merge"));
            assert_eq!(m.anchor, def.default_anchor, "{id} anchor");
            assert_eq!((m.dx, m.dy), (def.default_dx, def.default_dy), "{id} offsets");
            assert!(m.enabled, "{id} defaults to enabled");
        }
        assert_eq!(cfg.module("staff_list").unwrap().option_str("title"), Some("Staff List"));
        assert_eq!(cfg.module("scoreboard").unwrap().option_bool("background"), Some(true));
        assert_eq!(cfg.module("scoreboard").unwrap().option_bool("textShadow"), Some(true));
        // Legacy entries keep what the file said.
        assert_eq!(cfg.module("watermark").unwrap().option_str("text"), Some("old"));
        assert!(!cfg.module("clock").unwrap().enabled);
        assert_eq!(cfg.hud.scale, 1.25);
    }

    #[test]
    fn background_option_controls_the_panel_fill() {
        let mut canvas = test_canvas();
        let mut cfg = Config::new();
        for def in ojbs_core::REGISTRY {
            cfg.modules.get_mut(def.id).unwrap().enabled = def.id == "coordinates";
        }
        let state = GameState {
            in_game: true,
            x: 1.0,
            y: 64.0,
            z: 3.0,
            ..Default::default()
        };
        let mut input = InputState::new();
        render(
            &mut canvas,
            &cfg,
            &mut input,
            Instant::now(),
            LocalTime::new(0, 0, 0),
            Some(&state),
            0,
        );
        // Coordinates anchor at (16, 88) with a 24 px tall panel; (16, 98) is inside the
        // fill but left of the first glyph.
        assert_ne!(canvas.pixels()[98 * 1280 + 16], 0, "background=true paints the panel");

        cfg.modules.get_mut("coordinates").unwrap().options.insert(
            "background".into(),
            serde_json::Value::String("false".into()),
        );
        render(
            &mut canvas,
            &cfg,
            &mut input,
            Instant::now(),
            LocalTime::new(0, 0, 0),
            Some(&state),
            0,
        );
        assert_eq!(
            canvas.pixels()[98 * 1280 + 16],
            0,
            "background=false leaves the fill off"
        );
        assert!(count_painted(&canvas) > 0, "text still draws without a background");
    }

    #[test]
    fn staff_list_title_option_drives_the_panel() {
        let mut canvas = test_canvas();
        let mut cfg = Config::new();
        for def in ojbs_core::REGISTRY {
            cfg.modules.get_mut(def.id).unwrap().enabled = def.id == "staff_list";
        }
        let state = GameState {
            in_game: true,
            tab_players: vec!["x".into()],
            ..Default::default()
        };
        let mut input = InputState::new();
        fn render_staff(
            canvas: &mut Canvas,
            cfg: &mut Config,
            input: &mut InputState,
            state: &GameState,
            title: &str,
        ) -> usize {
            cfg.modules.get_mut("staff_list").unwrap().options.insert(
                "title".into(),
                serde_json::Value::String(title.into()),
            );
            render(
                canvas,
                cfg,
                input,
                Instant::now(),
                LocalTime::new(0, 0, 0),
                Some(state),
                0,
            );
            canvas.pixels().iter().filter(|&&p| p != 0).count()
        }
        let empty = render_staff(&mut canvas, &mut cfg, &mut input, &state, "");
        let short = render_staff(&mut canvas, &mut cfg, &mut input, &state, "A");
        let full = render_staff(&mut canvas, &mut cfg, &mut input, &state, "Staff List");
        assert!(short > empty, "a title adds a row ({empty} -> {short})");
        assert!(full > short, "a longer title widens the panel ({short} -> {full})");
    }

    #[test]
    fn text_shadow_option_adds_a_dark_offset_copy() {
        let mut canvas = test_canvas();
        let mut cfg = Config::new();
        for def in ojbs_core::REGISTRY {
            cfg.modules.get_mut(def.id).unwrap().enabled = def.id == "scoreboard";
        }
        let state = GameState {
            in_game: true,
            sidebar_title: "OJBS".into(),
            sidebar_lines: vec!["Online: 12".into()],
            ..Default::default()
        };
        let mut input = InputState::new();
        let set_shadow = |cfg: &mut Config, on: bool| {
            cfg.modules.get_mut("scoreboard").unwrap().options.insert(
                "textShadow".into(),
                serde_json::Value::String(if on { "true" } else { "false" }.into()),
            );
        };
        set_shadow(&mut cfg, false);
        render(
            &mut canvas,
            &cfg,
            &mut input,
            Instant::now(),
            LocalTime::new(0, 0, 0),
            Some(&state),
            0,
        );
        let flat = canvas.pixels().to_vec();
        set_shadow(&mut cfg, true);
        render(
            &mut canvas,
            &cfg,
            &mut input,
            Instant::now(),
            LocalTime::new(0, 0, 0),
            Some(&state),
            0,
        );
        let shadowed = canvas.pixels().to_vec();
        let lum = |p: u32| ((p >> 16) & 0xff) + ((p >> 8) & 0xff) + (p & 0xff);
        let differing = flat.iter().zip(&shadowed).filter(|(a, b)| a != b).count();
        let darker = flat
            .iter()
            .zip(&shadowed)
            .filter(|(a, b)| lum(**b) + 3 < lum(**a))
            .count();
        assert!(flat.iter().any(|&p| p != 0), "scoreboard draws without a shadow");
        assert!(differing > 0, "textShadow=true changes the render");
        assert!(darker > 0, "the offset copy is darker than the plain text");
    }

    #[test]
    fn oversized_sidebar_tab_and_item_data_stays_on_canvas() {
        let mut canvas = test_canvas();
        let mut cfg = Config::new();
        cfg.hud.scale = 4.0;
        for def in ojbs_core::REGISTRY {
            cfg.modules.get_mut(def.id).unwrap().enabled = matches!(
                def.id,
                "scoreboard"
                    | "staff_list"
                    | "item_counter"
                    | "velocity"
                    | "reach"
                    | "xp_bar"
                    | "food_bar"
            );
        }
        let mut state = GameState {
            in_game: true,
            // Corrupt numbers come from a truncated or hand-edited snapshot.
            motion_x: f64::NAN,
            motion_y: f64::INFINITY,
            motion_z: f64::NEG_INFINITY,
            reach: f32::NAN,
            sidebar_title: "T".repeat(10_000),
            sidebar_lines: (0..40).map(|i| format!("{i} {}", "x".repeat(5_000))).collect(),
            tab_players: (0..100).map(|i| format!("p{i}\n{}", "y".repeat(5_000))).collect(),
            held_item: "z".repeat(100_000),
            held_count: i32::MAX,
            xp_level: i32::MAX,
            xp_total: i32::MIN,
            xp_progress: f32::NAN,
            food: f32::NAN,
            saturation: f32::NEG_INFINITY,
            ..Default::default()
        };
        let mut input = InputState::new();
        render(
            &mut canvas,
            &cfg,
            &mut input,
            Instant::now(),
            LocalTime::new(0, 0, 0),
            Some(&state),
            0,
        );
        assert!(count_painted(&canvas) > 0);
        // Panels too large for the canvas are pinned to the origin instead of running off
        // the top-left, so their titles stay visible.
        assert!(
            painted_in(&canvas, 0, 0, 400, 80) > 0,
            "oversized panels hug the canvas origin"
        );

        state.in_game = false;
        render(
            &mut canvas,
            &cfg,
            &mut input,
            Instant::now(),
            LocalTime::new(0, 0, 0),
            Some(&state),
            0,
        );
        assert_eq!(count_painted(&canvas), 0, "everything hides outside a world");
    }

    #[test]
    fn registry_dispatch_draws_placeholders_for_inert_rows() {
        let mut canvas = test_canvas();
        let mut cfg = Config::new();
        for def in REGISTRY {
            cfg.modules.get_mut(def.id).unwrap().enabled = def.id == "zoom";
        }
        let mut input = InputState::new();
        let bounds = render(
            &mut canvas,
            &cfg,
            &mut input,
            Instant::now(),
            LocalTime::new(0, 0, 0),
            None,
            0,
        );
        assert_eq!(bounds.iter().filter(|b| b.id == "zoom").count(), 1);
        assert!(count_painted(&canvas) > 0, "an enabled inert row draws its placeholder");

        cfg.modules.get_mut("zoom").unwrap().enabled = false;
        let bounds = render(
            &mut canvas,
            &cfg,
            &mut input,
            Instant::now(),
            LocalTime::new(0, 0, 0),
            None,
            0,
        );
        assert!(bounds.is_empty(), "a disabled inert row records no box");
        assert_eq!(count_painted(&canvas), 0, "a disabled inert row draws nothing");
    }

    #[test]
    fn placeholder_uses_the_module_layout_options() {
        let mut canvas = test_canvas();
        let mut cfg = Config::new();
        for def in REGISTRY {
            cfg.modules.get_mut(def.id).unwrap().enabled = def.id == "zoom";
        }
        let mut input = InputState::new();
        let bounds = render(
            &mut canvas,
            &cfg,
            &mut input,
            Instant::now(),
            LocalTime::new(0, 0, 0),
            None,
            0,
        );
        assert!(bounds[0].x < 10.0 && bounds[0].y < 10.0, "default top-left anchor");

        // The anchor + inward offsets are the same model real modules use.
        set_lunar_anchor(cfg.modules.get_mut("zoom").unwrap(), LunarAnchor::BottomRight);
        let bounds = render(
            &mut canvas,
            &cfg,
            &mut input,
            Instant::now(),
            LocalTime::new(0, 0, 0),
            None,
            0,
        );
        assert!(
            bounds[0].x > 1000.0 && bounds[0].y > 600.0,
            "bottom-right anchor: {:?}",
            bounds[0]
        );

        // background=false keeps the text and drops the panel fill.
        cfg.modules.get_mut("zoom").unwrap().options.insert(
            "background".into(),
            Value::from(true),
        );
        render(
            &mut canvas,
            &cfg,
            &mut input,
            Instant::now(),
            LocalTime::new(0, 0, 0),
            None,
            0,
        );
        let with_bg = count_painted(&canvas);
        cfg.modules.get_mut("zoom").unwrap().options.insert(
            "background".into(),
            Value::from(false),
        );
        render(
            &mut canvas,
            &cfg,
            &mut input,
            Instant::now(),
            LocalTime::new(0, 0, 0),
            None,
            0,
        );
        let without_bg = count_painted(&canvas);
        assert!(without_bg > 0, "the name and soon tag still draw");
        assert!(without_bg < with_bg, "background=false drops the fill ({with_bg} -> {without_bg})");
    }

    #[test]
    fn placeholder_panels_are_capped_per_frame() {
        let mut canvas = test_canvas();
        let mut cfg = Config::new();
        let inert: Vec<&str> = REGISTRY
            .iter()
            .filter(|d| !d.implemented)
            .map(|d| d.id)
            .collect();
        assert!(inert.len() >= 40, "the catalog declares more rows than the cap");
        // Exactly 40 enabled placeholders: only the first 32 in draw order may paint.
        let enabled: Vec<&str> = inert.iter().copied().take(40).collect();
        for def in REGISTRY {
            cfg.modules.get_mut(def.id).unwrap().enabled = enabled.contains(&def.id);
        }
        let mut input = InputState::new();
        let bounds = render(
            &mut canvas,
            &cfg,
            &mut input,
            Instant::now(),
            LocalTime::new(0, 0, 0),
            None,
            0,
        );
        let panels = bounds.iter().filter(|b| enabled.contains(&b.id)).count();
        assert_eq!(panels, MAX_PLACEHOLDER_PANELS);
        assert_eq!(MAX_PLACEHOLDER_PANELS, 32, "the documented cap");
        assert_eq!(bounds.len(), MAX_PLACEHOLDER_PANELS, "nothing else is enabled");
    }

    #[test]
    fn placeholder_order_follows_panel_index() {
        let mut canvas = test_canvas();
        let mut cfg = Config::new();
        for def in REGISTRY {
            cfg.modules.get_mut(def.id).unwrap().enabled = matches!(def.id, "2ditems" | "zoom");
        }
        set_panel_index(cfg.modules.get_mut("2ditems").unwrap(), 2);
        set_panel_index(cfg.modules.get_mut("zoom").unwrap(), 1);
        let mut input = InputState::new();
        let bounds = render(
            &mut canvas,
            &cfg,
            &mut input,
            Instant::now(),
            LocalTime::new(0, 0, 0),
            None,
            0,
        );
        let ids: Vec<&str> = bounds.iter().map(|b| b.id).collect();
        assert_eq!(ids, ["zoom", "2ditems"], "panelIndex 1 draws before 2");

        // Unset (0) sorts after explicitly indexed rows, as for real modules.
        set_panel_index(cfg.modules.get_mut("zoom").unwrap(), 0);
        let bounds = render(
            &mut canvas,
            &cfg,
            &mut input,
            Instant::now(),
            LocalTime::new(0, 0, 0),
            None,
            0,
        );
        let ids: Vec<&str> = bounds.iter().map(|b| b.id).collect();
        assert_eq!(ids, ["2ditems", "zoom"]);
    }

    #[test]
    fn real_modules_dispatch_to_their_own_draw_path() {
        let mut canvas = test_canvas();
        let mut cfg = Config::new();
        for def in REGISTRY {
            cfg.modules.get_mut(def.id).unwrap().enabled = def.id == "watermark";
        }
        let mut input = InputState::new();
        let bounds = render(
            &mut canvas,
            &cfg,
            &mut input,
            Instant::now(),
            LocalTime::new(0, 0, 0),
            None,
            0,
        );
        assert_eq!(bounds.len(), 1);
        assert_eq!(bounds[0].id, "watermark");
        assert!(count_painted(&canvas) > 0, "the real watermark draws its own content");

        // An implemented row without live data stays blank in normal mode: placeholders
        // stand in for rows with no draw path, never for a working module.
        for def in REGISTRY {
            cfg.modules.get_mut(def.id).unwrap().enabled = def.id == "coordinates";
        }
        let bounds = render(
            &mut canvas,
            &cfg,
            &mut input,
            Instant::now(),
            LocalTime::new(0, 0, 0),
            None,
            0,
        );
        assert!(bounds.is_empty(), "no placeholder for a working module without data");
        assert_eq!(count_painted(&canvas), 0);
    }
}
