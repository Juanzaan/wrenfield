//! HUD module drawing. Every module reads its state from the config and the input tracker;
//! positions are resolved against the game client area with anchor + inward offsets.

use std::time::Instant;

use ojbs_core::{
    format_clock, Anchor, Config, GameState, InputState, LocalTime, ModuleConfig, MouseButton,
    Theme, REGISTRY,
};

use crate::canvas::{Canvas, ElementRect};

/// Virtual keys rendered by the keystrokes module.
const VK_W: u16 = 0x57;
const VK_A: u16 = 0x41;
const VK_S: u16 = 0x53;
const VK_D: u16 = 0x44;
const VK_SPACE: u16 = 0x20;

/// Longest list-panel title kept from config before it is truncated with `...`.
const MAX_LIST_TITLE_CHARS: usize = 64;

/// Effective render scale of one module: the global HUD scale times the element's
/// `scale` option, bounded so a corrupt config cannot ask for a zero or absurd size.
fn module_scale(cfg: &Config, id: &str) -> f32 {
    cfg.module(id)
        .and_then(|m| m.option_f32("scale"))
        .unwrap_or(1.0)
        .clamp(0.25, 5.0)
}

fn scaled(cfg: &Config, id: &str, s: f32) -> f32 {
    (s * module_scale(cfg, id)).clamp(0.05, 20.0)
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
    let s = cfg.hud.scale.clamp(0.5, 4.0);
    draw_watermark(canvas, cfg, scaled(cfg, "watermark", s));
    draw_clock(canvas, cfg, scaled(cfg, "clock", s), local);
    draw_cps(canvas, cfg, input, now, scaled(cfg, "cps", s));
    draw_keystrokes(canvas, cfg, input, now, scaled(cfg, "keystrokes", s));
    draw_coordinates(canvas, cfg, state, scaled(cfg, "coordinates", s));
    draw_direction(canvas, cfg, state, scaled(cfg, "direction", s));
    draw_fps(canvas, cfg, state, scaled(cfg, "fps", s));
    draw_ping(canvas, cfg, state, scaled(cfg, "ping", s));
    draw_armor_status(canvas, cfg, state, scaled(cfg, "armor-status", s));
    draw_potion_effects(canvas, cfg, state, scaled(cfg, "potion-effects", s));
    draw_saturation(canvas, cfg, state, scaled(cfg, "saturation", s));
    draw_potion_counter(canvas, cfg, state, scaled(cfg, "potion-counter", s));
    draw_day_counter(canvas, cfg, state, scaled(cfg, "day-counter", s));
    draw_server_address(canvas, cfg, state, scaled(cfg, "server-address", s));
    draw_memory(canvas, cfg, state, scaled(cfg, "memory", s));
    draw_playtime(canvas, cfg, state, scaled(cfg, "playtime", s), playtime_secs);
    draw_velocity(canvas, cfg, state, scaled(cfg, "velocity", s));
    draw_reach(canvas, cfg, state, scaled(cfg, "reach", s));
    draw_item_counter(canvas, cfg, state, scaled(cfg, "item_counter", s));
    draw_scoreboard(canvas, cfg, state, scaled(cfg, "scoreboard", s));
    draw_staff_list(canvas, cfg, state, scaled(cfg, "staff_list", s));
    draw_xp_bar(canvas, cfg, state, scaled(cfg, "xp_bar", s));
    draw_food_bar(canvas, cfg, state, scaled(cfg, "food_bar", s));

    if editor {
        // Modules with no live data drew nothing; give them a box so they stay draggable.
        let drawn: Vec<&'static str> = canvas.bounds().iter().map(|b| b.id).collect();
        let cw = canvas.width() as f32;
        let ch = canvas.height() as f32;
        for def in REGISTRY {
            if drawn.contains(&def.id) {
                continue;
            }
            let Some(m) = cfg.module(def.id).filter(|m| m.enabled) else {
                continue;
            };
            let (w, h) = (140.0, 24.0);
            let (x, y) = resolve_position(m, w, h, cw, ch);
            canvas.note_bounds(def.id, x, y, w, h);
        }
    }

    canvas.bounds().to_vec()
}

fn enabled_module<'a>(cfg: &'a Config, id: &str) -> Option<&'a ModuleConfig> {
    let m = cfg.module(id)?;
    m.enabled.then_some(m)
}

pub(crate) fn resolve_position(m: &ModuleConfig, w: f32, h: f32, cw: f32, ch: f32) -> (f32, f32) {
    let dx = m.dx as f32;
    let dy = m.dy as f32;
    match m.anchor {
        Anchor::TopLeft => (dx, dy),
        Anchor::TopRight => (cw - dx - w, dy),
        Anchor::BottomLeft => (dx, ch - dy - h),
        Anchor::BottomRight => (cw - dx - w, ch - dy - h),
        Anchor::Center => ((cw - w) * 0.5 + dx, (ch - h) * 0.5 + dy),
    }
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
) -> (f32, f32) {
    let (x, y) = resolve_position(m, w, h, cw, ch);
    canvas.note_bounds(id, x, y, w, h);
    (x, y)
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
    let (x, y) = place(canvas, "watermark", m, w, h, cw, ch);

    canvas.fill_rounded_rect(x, y, w, h, 7.0 * s, theme.panel);
    canvas.stroke_rounded_rect(x, y, w, h, 7.0 * s, 1.0, theme.border);
    canvas.fill_rounded_rect(
        x + 4.0 * s,
        y + 6.0 * s,
        2.5 * s,
        h - 12.0 * s,
        1.25 * s,
        theme.accent,
    );

    let cy = y + h * 0.5;
    let mut cx = x + pad + 3.0 * s;
    cx += canvas.draw_text_vcenter(cx, cy, text, brand_px, theme.text);
    canvas.draw_text_vcenter(cx, cy + 0.5 * s, sub_text, sub_px, theme.text_dim);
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
    let (x, y) = place(canvas, "clock", m, w, h, cw, ch);

    canvas.fill_rounded_rect(x, y, w, h, 6.0 * s, theme.panel);
    canvas.stroke_rounded_rect(x, y, w, h, 6.0 * s, 1.0, theme.border);
    canvas.draw_text_vcenter_centered(x + w * 0.5, y + h * 0.5, &text, px, theme.text);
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

    let label_px = 10.5 * s;
    let value_px = 13.0 * s;
    let pad = 9.0 * s;
    let gap = 7.0 * s;
    let h = 24.0 * s;

    let label = "CPS";
    let left_text = format!("L {left:>2}");
    let right_text = format!("R {right:>2}");
    let content_w = canvas.text_width(label, label_px)
        + gap
        + canvas.text_width(&left_text, value_px)
        + gap
        + canvas.text_width(&right_text, value_px);
    let w = pad * 2.0 + content_w;
    let cw = canvas.width() as f32;
    let ch = canvas.height() as f32;
    let (x, y) = place(canvas, "cps", m, w, h, cw, ch);

    canvas.fill_rounded_rect(x, y, w, h, 6.0 * s, theme.panel);
    canvas.stroke_rounded_rect(x, y, w, h, 6.0 * s, 1.0, theme.border);

    let cy = y + h * 0.5;
    let mut cx = x + pad;
    cx += canvas.draw_text_vcenter(cx, cy, label, label_px, theme.text_dim);
    cx += gap;
    let left_color = if left > 0 { theme.accent } else { theme.text };
    cx += canvas.draw_text_vcenter(cx, cy, &left_text, value_px, left_color);
    cx += gap;
    let right_color = if right > 0 { theme.accent } else { theme.text };
    canvas.draw_text_vcenter(cx, cy, &right_text, value_px, right_color);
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

    let b = 24.0 * s;
    let gap = 4.0 * s;
    let radius = 5.0 * s;
    let grid_w = b * 3.0 + gap * 2.0;
    let space_h = 20.0 * s;
    let total_h = b * 3.0 + space_h + gap * 3.0;
    let cw = canvas.width() as f32;
    let ch = canvas.height() as f32;
    let (x, y) = place(canvas, "keystrokes", m, grid_w, total_h, cw, ch);

    let col = |i: f32| x + i * (b + gap);
    let row = |i: f32| y + i * (b + gap);

    // Row 0: W
    draw_key(
        canvas, theme, col(1.0), row(0.0), b, b, radius, input.key_held(VK_W), "W", None, b,
    );
    // Row 1: A S D
    draw_key(canvas, theme, col(0.0), row(1.0), b, b, radius, input.key_held(VK_A), "A", None, b);
    draw_key(canvas, theme, col(1.0), row(1.0), b, b, radius, input.key_held(VK_S), "S", None, b);
    draw_key(canvas, theme, col(2.0), row(1.0), b, b, radius, input.key_held(VK_D), "D", None, b);
    // Row 2: LMB / RMB with live CPS
    let half_w = (grid_w - gap) * 0.5;
    draw_key(
        canvas,
        theme,
        x,
        row(2.0),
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
        row(2.0),
        half_w,
        b,
        radius,
        input.mouse_held(MouseButton::Right),
        "RMB",
        Some(&format!("{right_cps} cps")),
        b,
    );
    // Row 3: space bar
    draw_key(
        canvas,
        theme,
        x,
        row(3.0),
        grid_w,
        space_h,
        radius,
        input.key_held(VK_SPACE),
        "SPACE",
        None,
        b,
    );
}

/// Compass facing for a Minecraft yaw (0 = south/+Z, 90 = west/-X, +/-180 = north, -90 = east).
pub fn compass_direction(yaw: f32) -> &'static str {
    let sector = ((yaw / 90.0).round() as i32).rem_euclid(4);
    ["S", "W", "N", "E"][sector as usize]
}

/// `XYZ 123, 64, -987` using floor for the block the player stands in.
pub fn format_xyz(state: &GameState, labels: bool) -> String {
    let x = state.x.floor() as i64;
    let y = state.y.floor() as i64;
    let z = state.z.floor() as i64;
    if labels {
        format!("XYZ {x}, {y}, {z}")
    } else {
        format!("{x}, {y}, {z}")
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
    let (x, y) = place(canvas, id, m, w, h, cw, ch);
    if m.option_bool("background").unwrap_or(true) {
        canvas.fill_rounded_rect(x, y, w, h, 6.0 * s, theme.panel);
        canvas.stroke_rounded_rect(x, y, w, h, 6.0 * s, 1.0, theme.border);
    }
    canvas.draw_text_vcenter_centered(x + w * 0.5, y + h * 0.5, text, px, theme.text);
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

fn draw_fps(canvas: &mut Canvas, cfg: &Config, state: Option<&GameState>, s: f32) {
    let Some(m) = enabled_module(cfg, "fps") else {
        return;
    };
    let Some(state) = state else {
        return;
    };
    let text = format!("FPS {}", state.fps);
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

fn draw_day_counter(canvas: &mut Canvas, cfg: &Config, state: Option<&GameState>, s: f32) {
    let Some(m) = enabled_module(cfg, "day-counter") else {
        return;
    };
    let Some(state) = state.filter(|st| st.in_game) else {
        return;
    };
    let text = format!("Day {}", state.day.max(1));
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
    let labels: Vec<String> = state.effects.iter().map(|e| e.label()).collect();
    let content_w = labels
        .iter()
        .map(|l| canvas.text_width(l, px))
        .fold(0.0f32, f32::max);
    let w = content_w + pad_x * 2.0;
    let h = labels.len() as f32 * row_h + pad_y * 2.0;
    let cw = canvas.width() as f32;
    let ch = canvas.height() as f32;
    let (x, y) = place(canvas, "potion-effects", m, w, h, cw, ch);
    if m.option_bool("background").unwrap_or(true) {
        canvas.fill_rounded_rect(x, y, w, h, 6.0 * s, theme.panel);
        canvas.stroke_rounded_rect(x, y, w, h, 6.0 * s, 1.0, theme.border);
    }
    for (i, label) in labels.iter().enumerate() {
        let cy = y + pad_y + row_h * (i as f32 + 0.5);
        canvas.draw_text_vcenter(x + pad_x, cy, label, px, theme.text);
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

/// Draws `text` centered on `cy`; when `shadow` is set, a dark offset copy goes underneath.
#[allow(clippy::too_many_arguments)]
fn draw_optional_shadow(
    canvas: &mut Canvas,
    x: f32,
    cy: f32,
    text: &str,
    px: f32,
    color: [u8; 4],
    shadow: bool,
    s: f32,
) {
    if shadow {
        canvas.draw_text_vcenter(x + s, cy + s, text, px, [0, 0, 0, 160]);
    }
    canvas.draw_text_vcenter(x, cy, text, px, color);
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
    let (x, y) = resolve_position(m, w, h, cw, ch);
    // Pin inside the canvas: oversized panels hug the top-left instead of running off it.
    let x = x.clamp(0.0, (cw - w).max(0.0));
    let y = y.clamp(0.0, (ch - h).max(0.0));
    canvas.note_bounds(id, x, y, w, h);
    if m.option_bool("background").unwrap_or(true) {
        canvas.fill_rounded_rect(x, y, w, h, 6.0 * s, theme.panel);
        canvas.stroke_rounded_rect(x, y, w, h, 6.0 * s, 1.0, theme.border);
    }
    let shadow = m.option_bool("textShadow").unwrap_or(false);
    let mut cy = y + pad_y + row_h * 0.5;
    if !title.is_empty() {
        draw_optional_shadow(canvas, x + pad_x, cy, &title, px, theme.accent, shadow, s);
        cy += row_h;
    }
    for row in &rows {
        draw_optional_shadow(canvas, x + pad_x, cy, row, px, theme.text, shadow, s);
        cy += row_h;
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
    let (x, y) = place(canvas, id, m, w, h, cw, ch);
    if m.option_bool("background").unwrap_or(true) {
        canvas.fill_rounded_rect(x, y, w, h, 6.0 * s, theme.panel);
        canvas.stroke_rounded_rect(x, y, w, h, 6.0 * s, 1.0, theme.border);
    }
    let label = fit_text(canvas, label, px, (w - pad_x * 2.0).max(0.0));
    canvas.draw_text(x + pad_x, y + pad_y, &label, px, theme.text);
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

    #[test]
    fn anchors_resolve_to_expected_corners() {
        let mut m = ModuleConfig::from_def(ojbs_core::find("cps").unwrap());
        m.dx = 10;
        m.dy = 20;
        m.anchor = Anchor::TopLeft;
        assert_eq!(resolve_position(&m, 100.0, 30.0, 800.0, 600.0), (10.0, 20.0));
        m.anchor = Anchor::TopRight;
        assert_eq!(resolve_position(&m, 100.0, 30.0, 800.0, 600.0), (690.0, 20.0));
        m.anchor = Anchor::BottomLeft;
        assert_eq!(resolve_position(&m, 100.0, 30.0, 800.0, 600.0), (10.0, 550.0));
        m.anchor = Anchor::BottomRight;
        assert_eq!(resolve_position(&m, 100.0, 30.0, 800.0, 600.0), (690.0, 550.0));
        m.anchor = Anchor::Center;
        m.dx = 0;
        m.dy = 0;
        assert_eq!(resolve_position(&m, 100.0, 30.0, 800.0, 600.0), (350.0, 285.0));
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
        let state = GameState {
            in_game: true,
            x: 123.9,
            y: 64.0,
            z: -987.2,
            ..Default::default()
        };
        assert_eq!(format_xyz(&state, true), "XYZ 123, 64, -988");
        assert_eq!(format_xyz(&state, false), "123, 64, -988");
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
        // Coordinates anchor at (14, 86) with a 24 px tall panel; (16, 98) is inside the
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
}
