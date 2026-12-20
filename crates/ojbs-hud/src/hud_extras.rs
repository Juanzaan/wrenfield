//! HUD-only modules: the OneClient/Evergreen element set on top of the Lunar base.
//!
//! These modules live in `crates/ojbs-hud` only: the core registry lives in
//! `ojbs-core`, which this crate does not own. Each extra therefore carries its own
//! Lunar-compatible default row ([`EXTRAS`]) and the shared [`HudStyle`] options still
//! apply to it. A real row in the config (written by hand, by the editor, or by
//! [`ensure_config_rows`]) always wins over the built-in defaults.
//!
//! Every element is bounded: lines are capped ([`cap_lines`]), rows are capped
//! ([`MAX_EXTRA_LINES`]), text is cleaned through the core display sanitiser, and
//! custom draws clamp their panels to the canvas.

use std::collections::{BTreeMap, VecDeque};
use std::fs;
use std::io;
use std::path::Path;
use std::sync::{Mutex, MutexGuard, OnceLock};

use ojbs_core::{find, Config, ConfigError, GameState, ModuleConfig, MouseButton};
use serde_json::Value;

use crate::canvas::Canvas;
use crate::hud::{resolve_lunar_position, LunarAnchor};
use crate::hud_cache::HudCache;
use crate::hud_modules::{CustomHud, HudContext, HudLines, HudModule, LinesHud, TextHud};
use crate::hud_style::{
    argb_to_rgba, HudStyle, ACCENT_ARGB, DEFAULT_RADIUS, DEFAULT_TEXT_ARGB, HAIRLINE_ARGB,
    KEY_ARGB, SUBTLE_TEXT_ARGB,
};

/// Hard cap on rows any extra module emits.
pub const MAX_EXTRA_LINES: usize = 16;
/// Hard cap on characters per emitted row.
pub const MAX_EXTRA_LINE_CHARS: usize = 96;
/// Hard cap on tracked item events.
pub const MAX_ITEM_EVENTS: usize = 10;

/// One HUD-only module row: identity plus the Lunar-compatible default layout.
#[derive(Debug, Clone, Copy)]
#[allow(dead_code)] // name/description are menu metadata, read by the registry reports
pub struct ExtraModuleDef {
    pub id: &'static str,
    pub name: &'static str,
    pub description: &'static str,
    /// Lunar HUD element id in `research/data/lunar-hud-defaults.json`, when this
    /// module ports one. Layout, enable state and style then come from the JSON.
    pub twin: Option<&'static str>,
    /// Layout used only when [`Self::twin`] is `None`: an ours-only module keeps
    /// its documented place but never turns itself on.
    pub own_layout: Option<(LunarAnchor, i32, i32)>,
    /// Default options, same shape as `ModuleDef::default_options`.
    pub options: &'static [(&'static str, &'static str)],
}

impl ExtraModuleDef {
    /// A full [`ModuleConfig`] for this row: the Lunar JSON row when we port an
    /// element, otherwise the ours-only layout with `enabled: false`.
    pub fn module_config(&self) -> ModuleConfig {
        let mut m = match self.twin.and_then(|_| crate::lunar_defaults::defaults_for(self.id)) {
            Some(defaults) => defaults.module_config(),
            None => {
                let (anchor, dx, dy) = self
                    .own_layout
                    .unwrap_or((LunarAnchor::TopLeft, 0, 0));
                let mut m = ModuleConfig {
                    enabled: false,
                    keybind: String::new(),
                    anchor: anchor.base_anchor(),
                    dx,
                    dy,
                    options: BTreeMap::new(),
                };
                if LunarAnchor::from_anchor(m.anchor) != anchor {
                    m.options.insert(
                        crate::hud::LUNAR_ANCHOR_OPTION.into(),
                        Value::String(anchor.id().into()),
                    );
                }
                m
            }
        };
        // The Lunar row wins where both declare an option; our own option list
        // only fills the keys the artifact does not carry.
        for (key, value) in self.options {
            m.options
                .entry((*key).to_string())
                .or_insert_with(|| Value::String((*value).to_string()));
        }
        m
    }
}

/// The eleven OneClient elements added to the external overlay, in draw order.
///
/// A row with a Lunar twin takes its layout, enable state and style from
/// `research/data/lunar-hud-defaults.json`; the rest keep `research/71` §6's
/// documented layout and stay off. Ours-only rows never turn themselves on.
pub const EXTRAS: &[ExtraModuleDef] = &[
    ExtraModuleDef {
        id: "tps",
        name: "TPS",
        description: "Server tick rate estimate with average and low samples.",
        twin: None,
        own_layout: Some((LunarAnchor::TopRight, 14, 230)),
        options: &[("format", "TPS: #tps"), ("decimals", "1")],
    },
    ExtraModuleDef {
        id: "mouse-strokes",
        name: "Mouse Strokes",
        description: "Mouse click trail with a centre dot and a head marker.",
        twin: None,
        own_layout: Some((LunarAnchor::BottomRight, 24, 220)),
        options: &[
            ("dotType", "DOT"),
            ("boxSize", "60"),
            ("snakeMs", "750"),
            ("dotRadius", "9"),
            ("snakeThickness", "5"),
            ("drawHead", "true"),
            ("dotColor", "0x805788D2"),
            ("headColor", "0xFFFFFFFF"),
        ],
    },
    ExtraModuleDef {
        id: "block-place-count",
        name: "Block Place Count",
        description: "Blocks placed in a sliding time window.",
        twin: None,
        own_layout: Some((LunarAnchor::BottomLeft, 20, 216)),
        options: &[("intervalMs", "1000"), ("showLabel", "true")],
    },
    ExtraModuleDef {
        id: "item-tracker",
        name: "Item Tracker",
        description: "Recent item gains and losses for the held stack.",
        twin: Some("ITEM_TRACKER"),
        own_layout: None,
        options: &[
            ("displayTime", "5"),
            ("maxEntries", "5"),
            ("showIcon", "true"),
            ("showName", "true"),
            ("newestFirst", "true"),
            ("combine", "true"),
        ],
    },
    ExtraModuleDef {
        id: "item-lore",
        name: "Item Lore",
        description: "Held item name and stack details as a lore card.",
        twin: None,
        own_layout: Some((LunarAnchor::TopLeft, 14, 358)),
        options: &[
            ("showName", "true"),
            ("removeEmptyLines", "true"),
            ("maxLines", "0"),
        ],
    },
    ExtraModuleDef {
        id: "in-game-time",
        name: "In-Game Time",
        description: "Minecraft time of day as a clock, with the world day.",
        twin: None,
        own_layout: Some((LunarAnchor::TopLeft, 14, 394)),
        options: &[
            ("twelveHour", "false"),
            ("showLabel", "false"),
            ("ticks", "-1"),
        ],
    },
    ExtraModuleDef {
        id: "custom-text",
        name: "Custom Text",
        description: "Arbitrary multi-line label.",
        twin: None,
        own_layout: Some((LunarAnchor::TopLeft, 14, 430)),
        options: &[("text", "ojbs"), ("case", "NONE")],
    },
    ExtraModuleDef {
        id: "c-counter",
        name: "C Counter",
        description: "Rendered chunk count parsed from the scoreboard sidebar.",
        twin: None,
        own_layout: Some((LunarAnchor::TopLeft, 14, 466)),
        options: &[("prefix", "C: ")],
    },
    ExtraModuleDef {
        id: "entity-counter",
        name: "Entity Counter",
        description: "Entities visible in the snapshot, optionally by type.",
        twin: None,
        own_layout: Some((LunarAnchor::TopLeft, 14, 502)),
        options: &[
            ("showTotal", "true"),
            ("showTypes", "false"),
            ("maxTypes", "5"),
        ],
    },
    ExtraModuleDef {
        id: "inventory-grid",
        name: "Inventory Grid",
        description: "Player, ender chest or held shulker items as a slot grid.",
        twin: None,
        own_layout: Some((LunarAnchor::BottomRight, 24, 300)),
        options: &[
            ("type", "PLAYER"),
            ("showTitle", "true"),
            ("slotBounds", "false"),
            ("slotBoundsColor", "0x6F000000"),
            ("slotBoundsRadius", "0"),
        ],
    },
    ExtraModuleDef {
        id: "player-preview",
        name: "Player Preview",
        description: "Bounded head and name card of the local player.",
        twin: None,
        own_layout: Some((LunarAnchor::BottomRight, 24, 380)),
        options: &[
            ("paperDoll", "false"),
            ("nametag", "false"),
            ("rotation", "180"),
            ("pitch", "0"),
            ("modelScale", "30"),
        ],
    },
];

/// Registry row for a HUD-only id.
pub fn extra_def(id: &str) -> Option<&'static ExtraModuleDef> {
    EXTRAS.iter().find(|d| d.id == id)
}

/// True when `id` is a HUD-only module row.
pub fn is_extra(id: &str) -> bool {
    extra_def(id).is_some()
}

/// All HUD-only ids in declaration order.
#[allow(dead_code)] // used by tests and the layout tooling
pub fn extra_ids() -> Vec<&'static str> {
    EXTRAS.iter().map(|d| d.id).collect()
}

/// Config for a module, falling back to the HUD-only defaults when the id has no row
/// in the shared config, then to the Lunar JSON row when it has a twin. Core rows
/// are returned untouched.
pub fn module_config(cfg: &Config, id: &str) -> Option<ModuleConfig> {
    cfg.module(id)
        .cloned()
        .or_else(|| extra_def(id).map(|d| d.module_config()))
        .or_else(|| crate::lunar_defaults::module_config(id))
}

/// Inserts a default row for every HUD-only module that has none. Existing rows keep
/// their values, so a user layout is never reset.
pub fn ensure_config_rows(cfg: &mut Config) {
    for def in EXTRAS {
        cfg.modules
            .entry(def.id.to_string())
            .or_insert_with(|| def.module_config());
    }
}

/// Loads a config while keeping the HUD-only module rows.
///
/// `Config::from_json_str` drops module ids that are not in the core registry, which
/// would silently reset an enabled extra on every restart. This loader mirrors the
/// core merge (defaults <- user JSON) but keeps the [`EXTRAS`] rows, then clamps the
/// HUD scale exactly like `Config::normalized`.
pub fn load_config(path: &Path) -> Result<Config, ConfigError> {
    let text = fs::read_to_string(path)?;
    parse_config(&text)
}

/// Parses config JSON with the HUD-only rows preserved. See [`load_config`].
pub fn parse_config(text: &str) -> Result<Config, ConfigError> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut user: Value = serde_json::from_str(text)?;
    if !user.is_object() {
        return Err(ConfigError::Parse(serde_json::Error::io(io::Error::new(
            io::ErrorKind::InvalidData,
            "config root must be a JSON object",
        ))));
    }
    // Unknown ids have no defaults to merge over; HUD-only ids do, and the
    // editor materialises raster-element rows under their own ids.
    if let Some(Value::Object(mods)) = user.get_mut("modules") {
        mods.retain(|k, _| {
            find(k).is_some() || is_extra(k) || crate::editor_catalog::is_row_id(k)
        });
    }
    let mut base = serde_json::to_value(Config::new())?;
    if let Some(Value::Object(mods)) = base.get_mut("modules") {
        for def in EXTRAS {
            mods.insert(
                def.id.to_string(),
                serde_json::to_value(def.module_config())?,
            );
        }
    }
    merge_json(&mut base, user);
    let mut cfg: Config = serde_json::from_value(base)?;
    cfg.hud.scale = cfg.hud.scale.clamp(0.5, 4.0);
    Ok(cfg)
}

/// Objects merge recursively; scalars/arrays replace (`null` keeps the default).
fn merge_json(base: &mut Value, overlay: Value) {
    if overlay.is_null() {
        return;
    }
    match (base, overlay) {
        (Value::Object(b), Value::Object(o)) => {
            for (k, v) in o {
                match b.get_mut(&k) {
                    Some(slot) => merge_json(slot, v),
                    None => {
                        b.insert(k, v);
                    }
                }
            }
        }
        (b, o) => *b = o,
    }
}

// ---------------------------------------------------------------------------
// Bounded helpers
// ---------------------------------------------------------------------------

/// Cleans and caps rows: control characters become spaces, each row is trimmed and
/// truncated to `MAX_EXTRA_LINE_CHARS`, and at most `MAX_EXTRA_LINES` rows survive.
pub fn cap_lines(lines: impl IntoIterator<Item = String>, max_lines: usize) -> Vec<String> {
    let cap = max_lines.min(MAX_EXTRA_LINES);
    lines
        .into_iter()
        .map(|l| ojbs_core::game_state::clean_display_text(&l, MAX_EXTRA_LINE_CHARS))
        .filter(|l| !l.is_empty())
        .take(cap)
        .collect()
}

fn option_color(m: &ModuleConfig, key: &str, fallback: [u8; 4]) -> [u8; 4] {
    m.option_str(key)
        .and_then(parse_color)
        .unwrap_or(fallback)
}

/// Parses `#RRGGBB`, `0xAARRGGBB` or `AARRGGBB` into canvas RGBA byte order.
pub fn parse_color(text: &str) -> Option<[u8; 4]> {
    let t = text.trim();
    let hex = t
        .strip_prefix('#')
        .or_else(|| t.strip_prefix("0x"))
        .or_else(|| t.strip_prefix("0X"))
        .unwrap_or(t);
    let argb = match hex.len() {
        6 => u32::from_str_radix(hex, 16).ok()? | 0xFF00_0000,
        8 => u32::from_str_radix(hex, 16).ok()?,
        _ => return None,
    };
    Some(crate::hud_style::argb_to_rgba(argb))
}

fn clamp_px(value: f32, lo: f32, hi: f32) -> f32 {
    if value.is_finite() {
        value.clamp(lo, hi)
    } else {
        lo
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

// ---------------------------------------------------------------------------
// TPS
// ---------------------------------------------------------------------------

/// Sliding estimate of the server tick rate from the agent snapshot timestamps.
///
/// The agent writes a snapshot every tick, so the wall-clock gap between two
/// snapshots is one tick: `tps = 1000 / dt`. Values are clamped to 0..=20 and a gap
/// longer than a second (pause, menu, reconnect) resets the ring instead of poisoning
/// the average with a fake 1 TPS.
#[derive(Debug, Clone)]
pub struct TpsMeter {
    last_ms: u64,
    ring: [f32; 8],
    head: usize,
    len: usize,
}

impl Default for TpsMeter {
    fn default() -> Self {
        Self {
            last_ms: 0,
            ring: [0.0; 8],
            head: 0,
            len: 0,
        }
    }
}

impl TpsMeter {
    pub const CAP: usize = 8;

    pub fn observe(&mut self, updated_ms: u64) -> Option<f32> {
        if updated_ms == 0 {
            return None;
        }
        let prev = std::mem::replace(&mut self.last_ms, updated_ms);
        if prev == 0 || updated_ms <= prev {
            return None;
        }
        let dt = updated_ms - prev;
        if dt > 1000 {
            self.reset();
            self.last_ms = updated_ms;
            return None;
        }
        let tps = (1000.0 / dt as f32).clamp(0.0, 20.0);
        self.ring[self.head] = tps;
        self.head = (self.head + 1) % Self::CAP;
        self.len = (self.len + 1).min(Self::CAP);
        Some(tps)
    }

    pub fn reset(&mut self) {
        self.ring = [0.0; 8];
        self.head = 0;
        self.len = 0;
    }

    pub fn latest(&self) -> Option<f32> {
        if self.len == 0 {
            None
        } else {
            Some(self.ring[(self.head + Self::CAP - 1) % Self::CAP])
        }
    }

    pub fn average(&self) -> Option<f32> {
        (self.len > 0).then(|| self.ring[..self.len].iter().sum::<f32>() / self.len as f32)
    }

    pub fn low(&self) -> Option<f32> {
        (self.len > 0).then(|| {
            self.ring[..self.len]
                .iter()
                .copied()
                .fold(20.0f32, f32::min)
        })
    }
}

fn tps_meter() -> &'static Mutex<TpsMeter> {
    static METER: OnceLock<Mutex<TpsMeter>> = OnceLock::new();
    METER.get_or_init(|| Mutex::new(TpsMeter::default()))
}

fn format_tps(
    latest: Option<f32>,
    average: Option<f32>,
    low: Option<f32>,
    format: &str,
    decimals: usize,
) -> String {
    let decimals = decimals.min(2);
    let num = |v: Option<f32>| match v {
        Some(v) if v.is_finite() => format!("{:.*}", decimals, v.clamp(0.0, 20.0)),
        _ => "--".to_string(),
    };
    let template = if format.trim().is_empty() {
        "TPS: #tps"
    } else {
        format
    };
    let out = template
        .replace("#tps", &num(latest))
        .replace("#avg", &num(average))
        .replace("#low", &num(low));
    ojbs_core::game_state::clean_display_text(&out, 48)
}

fn tps_text(ctx: &mut HudContext<'_>) -> Option<String> {
    let state = ctx.state.filter(|st| st.in_game)?;
    let m = module_config(ctx.cfg, "tps")?;
    let (latest, average, low) = {
        let mut meter = lock(tps_meter());
        meter.observe(state.updated_ms);
        (meter.latest(), meter.average(), meter.low())
    };
    Some(format_tps(
        latest,
        average,
        low,
        m.option_str("format").unwrap_or("TPS: #tps"),
        m.option_f32("decimals").unwrap_or(1.0).clamp(0.0, 2.0) as usize,
    ))
}

// ---------------------------------------------------------------------------
// Mouse strokes
// ---------------------------------------------------------------------------

/// Dot offsets inside a `w` x `h` mouse-strokes box: the most recent left clicks
/// fan out from the top, right clicks from the bottom. Capped per side, so a hostile
/// click rate can never grow the draw list.
pub fn stroke_dots(
    w: f32,
    h: f32,
    left: usize,
    right: usize,
    max_per_side: usize,
) -> Vec<(f32, f32, bool)> {
    let w = w.max(1.0);
    let h = h.max(1.0);
    let max = max_per_side.max(1);
    let n_left = left.min(max);
    let n_right = right.min(max);
    let cx = w * 0.5;
    let cy = h * 0.5;
    let radius = (w.min(h) * 0.32).max(1.0);
    let mut out = Vec::with_capacity(n_left + n_right);
    for i in 0..n_left {
        let angle = -std::f32::consts::FRAC_PI_2 + i as f32 * 0.42;
        out.push((cx + angle.cos() * radius, cy + angle.sin() * radius, true));
    }
    for i in 0..n_right {
        let angle = std::f32::consts::FRAC_PI_2 + i as f32 * 0.42;
        out.push((cx + angle.cos() * radius, cy + angle.sin() * radius, false));
    }
    out
}

fn draw_mouse_strokes(
    canvas: &mut Canvas,
    ctx: &mut HudContext<'_>,
    cache: &mut HudCache,
    s: f32,
) {
    let Some(m) = module_config(ctx.cfg, "mouse-strokes") else {
        return;
    };
    if !m.enabled {
        return;
    }
    let style = HudStyle::from_module_for("mouse-strokes", &m);
    // `boxSize`, not `scale`: the shared scale option drives the whole element.
    let box_size = (clamp_px(m.option_f32("boxSize").unwrap_or(60.0), 20.0, 120.0) * s)
        .min(canvas.width() as f32)
        .min(canvas.height() as f32);
    let (x, y) = place_extra(canvas, "mouse-strokes", &m, box_size, box_size, s);
    crate::hud::draw_panel_styled(canvas, &style, x, y, box_size, box_size, s);

    let (left, right) = ctx.input.cps_values(ctx.now);
    let dot_color = option_color(&m, "dotColor", argb_to_rgba(ACCENT_ARGB));
    let head_color = option_color(&m, "headColor", argb_to_rgba(DEFAULT_TEXT_ARGB as u32));
    let dot = (clamp_px(m.option_f32("dotRadius").unwrap_or(9.0), 1.0, 30.0) * s)
        .min(box_size * 0.12);
    let thickness = (clamp_px(m.option_f32("snakeThickness").unwrap_or(5.0), 1.0, 15.0) * s)
        .min(box_size * 0.08)
        .max(1.0);
    // The trail length scales the number of samples; both sides stay capped.
    let snake_ms = clamp_px(m.option_f32("snakeMs").unwrap_or(750.0), 100.0, 3000.0);
    let max_per_side = ((snake_ms / 750.0) * 8.0).round().clamp(1.0, 16.0) as usize;
    let snake = m
        .option_str("dotType")
        .unwrap_or("DOT")
        .eq_ignore_ascii_case("SNAKE");

    // Centre dot, then the click trail.
    canvas.fill_rounded_rect(
        x + box_size * 0.5 - dot * 0.5,
        y + box_size * 0.5 - dot * 0.5,
        dot,
        dot,
        dot * 0.5,
        dot_color,
    );
    let dots = stroke_dots(box_size, box_size, left, right, max_per_side);
    if snake {
        for pair in dots.windows(2) {
            let ((ax, ay), (bx, by)) = ((pair[0].0, pair[0].1), (pair[1].0, pair[1].1));
            let (mx, my) = ((ax + bx) * 0.5, (ay + by) * 0.5);
            canvas.fill_rounded_rect(
                x + mx - thickness * 0.5,
                y + my - thickness * 0.5,
                thickness,
                thickness,
                thickness * 0.5,
                dot_color,
            );
        }
    }
    for (i, (dx, dy, is_left)) in dots.iter().enumerate() {
        let fade = 1.0 - (i as f32 / (dots.len().max(1) as f32 + 1.0)) * 0.6;
        let mut color = if *is_left { dot_color } else { head_color };
        color[3] = ((color[3] as f32) * fade) as u8;
        let size = dot * (1.0 - i as f32 * 0.04).max(0.4);
        canvas.fill_rounded_rect(x + dx - size * 0.5, y + dy - size * 0.5, size, size, size * 0.5, color);
    }
    if m.option_bool("drawHead").unwrap_or(true) {
        if let Some((dx, dy, _)) = dots.last() {
            canvas.fill_rounded_rect(
                x + dx - dot * 0.35,
                y + dy - dot * 0.35,
                dot * 0.7,
                dot * 0.7,
                dot * 0.35,
                head_color,
            );
        }
    }
    // Shape-only panel: the shared text cache has nothing to hold for it.
    let _ = cache;
}

// ---------------------------------------------------------------------------
// Block place count
// ---------------------------------------------------------------------------

/// `Blocks: N` or just `N`.
pub fn format_block_place(count: usize, show_label: bool) -> String {
    let count = count.min(999);
    if show_label {
        format!("Blocks: {count}")
    } else {
        count.to_string()
    }
}

fn block_place_text(ctx: &mut HudContext<'_>) -> Option<String> {
    ctx.state.filter(|st| st.in_game)?;
    let m = module_config(ctx.cfg, "block-place-count")?;
    let cps = ctx.input.cps(MouseButton::Right, ctx.now).min(100);
    let interval = clamp_px(m.option_f32("intervalMs").unwrap_or(1000.0), 500.0, 3000.0);
    let count = ((cps as f32) * interval / 1000.0).round() as usize;
    Some(format_block_place(
        count,
        m.option_bool("showLabel").unwrap_or(true),
    ))
}

// ---------------------------------------------------------------------------
// Item tracker
// ---------------------------------------------------------------------------

/// One gain/loss of an item stack.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemEvent {
    pub name: String,
    pub delta: i32,
    pub at_ms: u64,
}

/// Bounded diff of the held stack over time. It keeps the last observed `(name, count)`
/// and appends an event only when either changes.
#[derive(Debug, Default)]
pub struct ItemTracker {
    events: VecDeque<ItemEvent>,
    last: Option<(String, i32)>,
}

impl ItemTracker {
    /// Records a snapshot. Events older than `display_ms` are dropped and the queue is
    /// capped at `max_entries` (clamped to `1..=MAX_ITEM_EVENTS`).
    pub fn observe(
        &mut self,
        name: &str,
        count: i32,
        now_ms: u64,
        display_ms: u64,
        max_entries: usize,
        combine: bool,
    ) {
        let name =
            ojbs_core::game_state::clean_display_text(name, ojbs_core::game_state::MAX_HELD_ITEM_CHARS);
        if name.is_empty() {
            return;
        }
        let count = count.clamp(0, ojbs_core::game_state::MAX_HELD_COUNT);
        if let Some((last_name, last_count)) = &self.last {
            let delta = if *last_name == name {
                count - *last_count
            } else {
                count
            };
            if delta != 0 {
                if combine {
                    if let Some(back) = self.events.back_mut() {
                        if back.name == name && now_ms.saturating_sub(back.at_ms) <= display_ms {
                            back.delta = back.delta.saturating_add(delta);
                            back.at_ms = now_ms;
                            self.prune(now_ms, display_ms, max_entries);
                            self.last = Some((name, count));
                            return;
                        }
                    }
                }
                self.events.push_back(ItemEvent {
                    name: name.clone(),
                    delta,
                    at_ms: now_ms,
                });
            }
        } else if count > 0 {
            self.events.push_back(ItemEvent {
                name: name.clone(),
                delta: count,
                at_ms: now_ms,
            });
        }
        self.last = Some((name, count));
        self.prune(now_ms, display_ms, max_entries);
    }

    fn prune(&mut self, now_ms: u64, display_ms: u64, max_entries: usize) {
        while let Some(front) = self.events.front() {
            if now_ms.saturating_sub(front.at_ms) > display_ms {
                self.events.pop_front();
            } else {
                break;
            }
        }
        let max = max_entries.clamp(1, MAX_ITEM_EVENTS);
        while self.events.len() > max {
            self.events.pop_front();
        }
    }

    #[allow(dead_code)] // test/diagnostics accessor
    pub fn events(&self) -> &VecDeque<ItemEvent> {
        &self.events
    }

    /// `+2 Name` / `-1 Name`, oldest first unless `newest_first`. `show_icon` prefixes
    /// the bounded marker the text canvas uses in place of an item sprite.
    pub fn lines(&self, newest_first: bool, show_name: bool, show_icon: bool) -> Vec<String> {
        let icon = if show_icon { "\u{2022} " } else { "" };
        let mut rows: Vec<String> = self
            .events
            .iter()
            .map(|e| {
                let sign = if e.delta >= 0 { "+" } else { "-" };
                let n = e.delta.unsigned_abs();
                if show_name {
                    format!("{icon}{sign}{n} {}", e.name)
                } else {
                    format!("{icon}{sign}{n}")
                }
            })
            .collect();
        if newest_first {
            rows.reverse();
        }
        cap_lines(rows, MAX_EXTRA_LINES)
    }
}

fn item_tracker_slot() -> &'static Mutex<ItemTracker> {
    static TRACKER: OnceLock<Mutex<ItemTracker>> = OnceLock::new();
    TRACKER.get_or_init(|| Mutex::new(ItemTracker::default()))
}

fn item_tracker_lines(ctx: &mut HudContext<'_>) -> Option<HudLines> {
    let state = ctx.state.filter(|st| st.in_game)?;
    let m = module_config(ctx.cfg, "item-tracker")?;
    let name = ojbs_core::game_state::clean_display_text(
        &state.held_item,
        ojbs_core::game_state::MAX_HELD_ITEM_CHARS,
    );
    if name.is_empty() {
        return None;
    }
    let display_ms =
        (clamp_px(m.option_f32("displayTime").unwrap_or(5.0), 1.0, 30.0) * 1000.0) as u64;
    let max_entries = m.option_f32("maxEntries").unwrap_or(5.0).clamp(1.0, 10.0) as usize;
    let lines = {
        let mut tracker = lock(item_tracker_slot());
        tracker.observe(
            &name,
            state.held_count,
            state.updated_ms,
            display_ms,
            max_entries,
            m.option_bool("combine").unwrap_or(true),
        );
        tracker.lines(
            m.option_bool("newestFirst").unwrap_or(true),
            m.option_bool("showName").unwrap_or(true),
            m.option_bool("showIcon").unwrap_or(true),
        )
    };
    if lines.is_empty() {
        return None;
    }
    Some(HudLines {
        title: None,
        lines,
    })
}

// ---------------------------------------------------------------------------
// Item lore
// ---------------------------------------------------------------------------

/// Rows for the held item's lore card. The agent snapshot carries the display name
/// and the stack size, not the NBT lore list, so the name is the title and the stack
/// is the only body row; `max_lines` (0 = all) caps the body.
pub fn item_lore_lines(
    name: &str,
    count: i32,
    show_name: bool,
    remove_empty: bool,
    max_lines: usize,
) -> (Option<String>, Vec<String>) {
    let name = ojbs_core::game_state::clean_display_text(
        name,
        ojbs_core::game_state::MAX_HELD_ITEM_CHARS,
    );
    if name.is_empty() {
        return (None, Vec::new());
    }
    let mut rows = Vec::new();
    if count > 1 {
        rows.push(format!("x{}", count.clamp(0, ojbs_core::game_state::MAX_HELD_COUNT)));
    }
    if remove_empty {
        rows.retain(|r| !r.trim().is_empty());
    }
    let cap = if max_lines == 0 {
        MAX_EXTRA_LINES
    } else {
        max_lines.min(MAX_EXTRA_LINES)
    };
    rows.truncate(cap);
    let title = if show_name { Some(name) } else { None };
    (title, rows)
}

fn item_lore_content(ctx: &mut HudContext<'_>) -> Option<HudLines> {
    let state = ctx.state.filter(|st| st.in_game)?;
    let m = module_config(ctx.cfg, "item-lore")?;
    let (title, lines) = item_lore_lines(
        &state.held_item,
        state.held_count,
        m.option_bool("showName").unwrap_or(true),
        m.option_bool("removeEmptyLines").unwrap_or(true),
        m.option_f32("maxLines").unwrap_or(0.0).max(0.0) as usize,
    );
    if title.is_none() && lines.is_empty() {
        return None;
    }
    Some(HudLines { title, lines })
}

// ---------------------------------------------------------------------------
// In-game time
// ---------------------------------------------------------------------------

/// Minecraft day clock: tick 0 is 06:00, 6000 is 12:00, 12000 is 18:00 and 18000 is
/// 00:00. Without a tick count the world day is still shown with an unknown clock.
pub fn format_in_game_time(day: i32, ticks: Option<i64>, twelve_hour: bool, show_label: bool) -> String {
    let day = day.max(0);
    let clock = match ticks {
        Some(t) => {
            let t = t.rem_euclid(24000);
            let secs = (((t as f64 + 6000.0) * 3.6) as i64).rem_euclid(86_400);
            let h = (secs / 3600) as u32;
            let m = ((secs % 3600) / 60) as u32;
            if twelve_hour {
                let suffix = if h < 12 { "AM" } else { "PM" };
                let h12 = match h % 12 {
                    0 => 12,
                    v => v,
                };
                format!("{h12}:{m:02} {suffix}")
            } else {
                format!("{h:02}:{m:02}")
            }
        }
        None => "--:--".to_string(),
    };
    let body = format!("Day {day}  {clock}");
    if show_label {
        format!("Time {body}")
    } else {
        body
    }
}

fn in_game_time_text(ctx: &mut HudContext<'_>) -> Option<String> {
    let state = ctx.state.filter(|st| st.in_game)?;
    let m = module_config(ctx.cfg, "in-game-time")?;
    let ticks = m.option_f32("ticks").map(|t| t as i64).filter(|t| *t >= 0);
    Some(format_in_game_time(
        state.day,
        ticks,
        m.option_bool("twelveHour").unwrap_or(false),
        m.option_bool("showLabel").unwrap_or(false),
    ))
}

// ---------------------------------------------------------------------------
// Custom text
// ---------------------------------------------------------------------------

/// Splits `raw` on newlines, applies the case transform and caps rows/columns.
pub fn custom_text_lines(raw: &str, case: &str, max_lines: usize) -> Vec<String> {
    let case = case.to_ascii_uppercase();
    let rows = raw.lines().map(|line| {
        let line = line.trim_end_matches('\r');
        match case.as_str() {
            "UPPER" => line.to_uppercase(),
            "LOWER" => line.to_lowercase(),
            _ => line.to_string(),
        }
    });
    cap_lines(rows, max_lines.min(4))
}

fn custom_text_content(ctx: &mut HudContext<'_>) -> Option<HudLines> {
    let m = module_config(ctx.cfg, "custom-text")?;
    let lines = custom_text_lines(
        m.option_str("text").unwrap_or("ojbs"),
        m.option_str("case").unwrap_or("NONE"),
        4,
    );
    if lines.is_empty() {
        return None;
    }
    Some(HudLines {
        title: None,
        lines,
    })
}

// ---------------------------------------------------------------------------
// C counter
// ---------------------------------------------------------------------------

/// Finds a rendered-chunk count in sidebar-style text (`C: 441/1024`, `Chunks: 81`).
/// Parsed values are clamped to a sane maximum so a hostile scoreboard cannot overflow.
pub fn parse_chunk_count(lines: &[String]) -> Option<u32> {
    const MAX: u32 = 1_000_000;
    for line in lines {
        for marker in ["C: ", "Chunks: ", "chunks: "] {
            if let Some(pos) = line.find(marker) {
                let digits = line[pos + marker.len()..]
                    .chars()
                    .take_while(|c| c.is_ascii_digit())
                    .fold(None::<u32>, |acc, c| {
                        let d = c.to_digit(10).unwrap_or(0);
                        Some(
                            acc.unwrap_or(0)
                                .saturating_mul(10)
                                .saturating_add(d)
                                .min(MAX),
                        )
                    });
                if let Some(v) = digits {
                    return Some(v);
                }
            }
        }
    }
    None
}

fn c_counter_text(ctx: &mut HudContext<'_>) -> Option<String> {
    let state = ctx.state.filter(|st| st.in_game)?;
    let m = module_config(ctx.cfg, "c-counter")?;
    let prefix = ojbs_core::game_state::clean_display_text(
        m.option_str("prefix").unwrap_or("C: "),
        16,
    );
    let count = parse_chunk_count(&state.sidebar_lines);
    Some(match count {
        Some(n) => format!("{prefix}{n}"),
        None => format!("{prefix}--"),
    })
}

// ---------------------------------------------------------------------------
// Entity counter
// ---------------------------------------------------------------------------

/// Rows for the entity counter. The snapshot carries player entities (the tab list)
/// and potion effects; there is no world entity list, so the total is the visible
/// player count and the type rows are the tab names, both bounded by the core caps.
pub fn entity_counter_lines(
    state: &GameState,
    show_total: bool,
    show_types: bool,
    max_types: usize,
) -> Vec<String> {
    let players: Vec<String> = state
        .tab_players
        .iter()
        .take(ojbs_core::game_state::MAX_TAB_PLAYERS)
        .map(|n| {
            ojbs_core::game_state::clean_display_text(
                n,
                ojbs_core::game_state::MAX_TAB_PLAYER_CHARS,
            )
        })
        .filter(|n| !n.is_empty())
        .collect();
    let mut rows = Vec::new();
    if show_total {
        rows.push(format!("Players: {}", players.len()));
    }
    if show_types {
        rows.extend(players.into_iter().take(max_types.clamp(1, 10)));
    }
    cap_lines(rows, MAX_EXTRA_LINES)
}

fn entity_counter_content(ctx: &mut HudContext<'_>) -> Option<HudLines> {
    let state = ctx.state.filter(|st| st.in_game)?;
    let m = module_config(ctx.cfg, "entity-counter")?;
    let lines = entity_counter_lines(
        state,
        m.option_bool("showTotal").unwrap_or(true),
        m.option_bool("showTypes").unwrap_or(false),
        m.option_f32("maxTypes").unwrap_or(5.0) as usize,
    );
    if lines.is_empty() {
        return None;
    }
    Some(HudLines {
        title: None,
        lines,
    })
}

// ---------------------------------------------------------------------------
// Inventory grid
// ---------------------------------------------------------------------------

/// Grid shape and panel title for an inventory mode.
pub fn inventory_grid(mode: &str) -> (usize, usize, &'static str) {
    match mode.to_ascii_uppercase().as_str() {
        "ENDER_CHEST" => (9, 3, "Ender Chest"),
        "SHULKER" => (9, 3, "Shulker"),
        _ => (9, 3, "Inventory"),
    }
}

/// One label per slot (row-major). The snapshot only carries the held stack, so it
/// lands in the first slot and every other slot is empty.
pub fn inventory_cells(
    held: &str,
    count: i32,
    cols: usize,
    rows: usize,
) -> Vec<Option<String>> {
    let slots = cols.min(9) * rows.min(6);
    let mut cells = vec![None; slots];
    let name = ojbs_core::game_state::clean_display_text(
        held,
        ojbs_core::game_state::MAX_HELD_ITEM_CHARS,
    );
    if !name.is_empty() && !cells.is_empty() {
        let count = count.clamp(0, ojbs_core::game_state::MAX_HELD_COUNT);
        let label = if count > 1 {
            format!("{} x{count}", name)
        } else {
            name
        };
        cells[0] = Some(label);
    }
    cells
}

fn draw_inventory_grid(
    canvas: &mut Canvas,
    ctx: &mut HudContext<'_>,
    cache: &mut HudCache,
    s: f32,
) {
    let Some(m) = module_config(ctx.cfg, "inventory-grid") else {
        return;
    };
    if !m.enabled {
        return;
    }
    let Some(state) = ctx.state.filter(|st| st.in_game) else {
        return;
    };
    let style = HudStyle::from_module_for("inventory-grid", &m);
    let style_rev = style.revision();
    let (cols, rows, title) = inventory_grid(m.option_str("type").unwrap_or("PLAYER"));
    let show_title = m.option_bool("showTitle").unwrap_or(true);
    let cells = inventory_cells(&state.held_item, state.held_count, cols, rows);

    let pad = style.pad * s;
    let gap = s.max(1.0);
    let cw = canvas.width() as f32;
    let ch = canvas.height() as f32;
    let title_px = 11.0 * s;
    let title_h = if show_title {
        canvas.line_height(title_px) + 2.0 * s
    } else {
        0.0
    };
    // Shrink slots until the whole grid fits the canvas.
    let max_slot_w = ((cw - pad * 2.0 - (cols as f32 - 1.0) * gap) / cols as f32).max(1.0);
    let max_slot_h = ((ch - pad * 2.0 - title_h - (rows as f32 - 1.0) * gap) / rows as f32).max(1.0);
    let slot = (18.0 * s).min(max_slot_w).min(max_slot_h);
    let w = cols as f32 * slot + (cols as f32 - 1.0) * gap + pad * 2.0;
    let h = rows as f32 * slot + (rows as f32 - 1.0) * gap + pad * 2.0 + title_h;
    let (x, y) = place_extra(canvas, "inventory-grid", &m, w, h, s);
    crate::hud::draw_panel_styled(canvas, &style, x, y, w, h, s);

    if show_title {
        crate::hud::cached_draw(
            canvas,
            cache,
            "inventory-grid",
            0,
            x + pad,
            y + pad,
            title,
            title_px,
            style.text_rgba(),
            style.shadow,
            s,
            style_rev,
        );
    }
    let bounds_color = option_color(&m, "slotBoundsColor", argb_to_rgba(KEY_ARGB));
    let slot_radius = clamp_px(m.option_f32("slotBoundsRadius").unwrap_or(0.0), 0.0, 8.0) * s;
    let show_bounds = m.option_bool("slotBounds").unwrap_or(false);
    let grid_top = y + pad + title_h;
    let label_px = (slot * 0.42).clamp(4.0, 20.0);
    for row in 0..rows {
        for col in 0..cols {
            let sx = x + pad + col as f32 * (slot + gap);
            let sy = grid_top + row as f32 * (slot + gap);
            if show_bounds {
                canvas.fill_rounded_rect(sx, sy, slot, slot, slot_radius, bounds_color);
            }
            let idx = row * cols + col;
            if let Some(Some(label)) = cells.get(idx) {
                canvas.fill_rounded_rect(sx, sy, slot, slot, slot_radius, argb_to_rgba(KEY_ARGB));
                let first: String = label.chars().take(1).collect();
                canvas.draw_text_vcenter_centered(
                    sx + slot * 0.5,
                    sy + slot * 0.5,
                    &first,
                    label_px,
                    argb_to_rgba(DEFAULT_TEXT_ARGB as u32),
                );
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Player preview
// ---------------------------------------------------------------------------

/// Bounded head/name card derived from the snapshot: the first tab-list name (or the
/// world name), the server/world subtitle and Lunar's single accent for the head.
pub fn player_card(state: &GameState) -> (String, String, [u8; 4]) {
    let name = state
        .tab_players
        .iter()
        .map(|n| {
            ojbs_core::game_state::clean_display_text(
                n,
                ojbs_core::game_state::MAX_TAB_PLAYER_CHARS,
            )
        })
        .find(|n| !n.is_empty())
        .or_else(|| {
            let world = ojbs_core::game_state::clean_display_text(&state.world, 32);
            (!world.is_empty()).then_some(world)
        })
        .unwrap_or_else(|| "player".to_string());
    let subtitle = if !state.server.is_empty() {
        ojbs_core::game_state::clean_display_text(&state.server, 48)
    } else if !state.world.is_empty() {
        ojbs_core::game_state::clean_display_text(&state.world, 48)
    } else {
        match state.dimension {
            -1 => "Nether".to_string(),
            1 => "The End".to_string(),
            _ => "Overworld".to_string(),
        }
    };
    let color = argb_to_rgba(ACCENT_ARGB);
    (name, subtitle, color)
}

fn draw_player_preview(
    canvas: &mut Canvas,
    ctx: &mut HudContext<'_>,
    cache: &mut HudCache,
    s: f32,
) {
    let Some(m) = module_config(ctx.cfg, "player-preview") else {
        return;
    };
    if !m.enabled {
        return;
    }
    let Some(state) = ctx.state.filter(|st| st.in_game) else {
        return;
    };
    let (name, subtitle, head_color) = player_card(state);
    let style = HudStyle::from_module_for("player-preview", &m);
    let style_rev = style.revision();
    let nametag = m.option_bool("nametag").unwrap_or(false);
    let paper_doll = m.option_bool("paperDoll").unwrap_or(false);
    let rotation = clamp_px(m.option_f32("rotation").unwrap_or(180.0), 0.0, 360.0);
    let pitch = clamp_px(m.option_f32("pitch").unwrap_or(0.0), -90.0, 90.0);
    let model = clamp_px(m.option_f32("modelScale").unwrap_or(30.0), 10.0, 80.0) * s;

    let head = model
        .clamp(16.0 * s, 96.0 * s)
        .min(canvas.width() as f32 * 0.5)
        .min(canvas.height() as f32 * 0.5);
    let body = if paper_doll { head * 0.9 } else { 0.0 };
    let name_px = 12.0 * s;
    let sub_px = 9.0 * s;
    let pad = style.pad * s;
    let name_w = if nametag {
        canvas.text_width(&name, name_px)
    } else {
        0.0
    };
    let sub_w = if nametag {
        canvas.text_width(&subtitle, sub_px)
    } else {
        0.0
    };
    let content_w = head.max(name_w).max(sub_w);
    let text_h = if nametag {
        canvas.line_height(name_px) + canvas.line_height(sub_px) + 2.0 * s
    } else {
        0.0
    };
    let w = content_w + pad * 2.0;
    let h = head + body + text_h + pad * 2.0 + if paper_doll { 3.0 * s } else { 0.0 };
    let (x, y) = place_extra(canvas, "player-preview", &m, w, h, s);
    crate::hud::draw_panel_styled(canvas, &style, x, y, w, h, s);

    let hx = x + (w - head) * 0.5;
    let hy = y + pad;
    canvas.fill_rounded_rect(hx, hy, head, head, DEFAULT_RADIUS * s, head_color);
    // Rotation/pitch move a bounded highlight across the head instead of a 3D render.
    let phase = rotation.to_radians();
    let pitch_fraction = ((pitch + 90.0) / 180.0).clamp(0.0, 1.0);
    let hi = (head * 0.22).max(2.0);
    canvas.fill_rounded_rect(
        hx + (phase.sin().abs()) * (head - hi),
        hy + pitch_fraction * (head - hi),
        hi,
        hi,
        hi * 0.5,
        argb_to_rgba(HAIRLINE_ARGB),
    );
    let initial: String = name.chars().take(1).collect();
    canvas.draw_text_vcenter_centered(
        hx + head * 0.5,
        hy + head * 0.5,
        &initial,
        (head * 0.5).clamp(6.0, 40.0),
        argb_to_rgba(DEFAULT_TEXT_ARGB as u32),
    );
    if paper_doll {
        canvas.fill_rounded_rect(
            hx + head * 0.2,
            hy + head + 3.0 * s,
            head * 0.6,
            body,
            DEFAULT_RADIUS * s,
            argb_to_rgba(KEY_ARGB),
        );
    }
    if nametag {
        let top = hy + head + body + 4.0 * s;
        crate::hud::cached_draw(
            canvas,
            cache,
            "player-preview",
            0,
            x + (w - name_w) * 0.5,
            top,
            &name,
            name_px,
            style.text_rgba(),
            style.shadow,
            s,
            style_rev,
        );
        crate::hud::cached_draw(
            canvas,
            cache,
            "player-preview",
            1,
            x + (w - sub_w) * 0.5,
            top + canvas.line_height(name_px) + 2.0 * s,
            &subtitle,
            sub_px,
            argb_to_rgba(SUBTLE_TEXT_ARGB),
            style.shadow,
            s,
            style_rev,
        );
    }
}

// ---------------------------------------------------------------------------
// Placement
// ---------------------------------------------------------------------------

/// Resolves the panel position, clamps it fully on-canvas and records the editor box.
fn place_extra(
    canvas: &mut Canvas,
    id: &'static str,
    m: &ModuleConfig,
    w: f32,
    h: f32,
    s: f32,
) -> (f32, f32) {
    let cw = canvas.width() as f32;
    let ch = canvas.height() as f32;
    let (x, y) = resolve_lunar_position(m, w, h, cw, ch, s);
    let x = x.clamp(0.0, (cw - w).max(0.0));
    let y = y.clamp(0.0, (ch - h).max(0.0));
    canvas.note_bounds(id, x, y, w, h);
    (x, y)
}

// ---------------------------------------------------------------------------
// Registry
// ---------------------------------------------------------------------------

/// The HUD-only modules as `HudModule` trait objects.
pub fn modules() -> Vec<Box<dyn HudModule>> {
    vec![
        Box::new(TextHud::new("tps", tps_text)),
        Box::new(CustomHud::new("mouse-strokes", draw_mouse_strokes)),
        Box::new(TextHud::new("block-place-count", block_place_text)),
        Box::new(LinesHud::new("item-tracker", item_tracker_lines)),
        Box::new(LinesHud::new("item-lore", item_lore_content)),
        Box::new(TextHud::new("in-game-time", in_game_time_text)),
        Box::new(LinesHud::new("custom-text", custom_text_content)),
        Box::new(TextHud::new("c-counter", c_counter_text)),
        Box::new(LinesHud::new("entity-counter", entity_counter_content)),
        Box::new(CustomHud::new("inventory-grid", draw_inventory_grid)),
        Box::new(CustomHud::new("player-preview", draw_player_preview)),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hud::{lunar_anchor, set_lunar_anchor};
    use crate::hud_modules::extended_registry;
    use ojbs_core::InputState;
    use std::time::Instant;

    fn test_canvas() -> Canvas {
        let bytes = std::fs::read(r"C:\Windows\Fonts\consolab.ttf")
            .or_else(|_| std::fs::read(r"C:\Windows\Fonts\segoeui.ttf"))
            .expect("system font");
        Canvas::new(1280, 720, &bytes).unwrap()
    }

    fn state() -> GameState {
        GameState {
            in_game: true,
            held_item: "Diamond Sword".into(),
            held_count: 2,
            day: 42,
            updated_ms: 10_000,
            tab_players: vec!["olliE".into(), "killywilly".into()],
            server: "mc.example.net:25565".into(),
            sidebar_lines: vec!["Online: 12".into(), "C: 441/1024".into()],
            ..Default::default()
        }
    }

    #[test]
    fn extras_are_registered_once_and_extend_without_duplicating_the_core() {
        let core = crate::hud_modules::registry().ids();
        let all = extended_registry().ids();
        assert_eq!(all.len(), core.len() + EXTRAS.len());
        assert_eq!(&all[..core.len()], &core[..], "core order is preserved");
        let unique: std::collections::HashSet<&str> = all.iter().copied().collect();
        assert_eq!(unique.len(), all.len(), "no duplicate ids");
        for def in EXTRAS {
            assert!(
                find(def.id).is_none(),
                "{} is HUD-only and must not shadow a core row",
                def.id
            );
            assert!(extended_registry().get(def.id).is_some());
        }
    }

    #[test]
    fn extra_defaults_are_lunar_compatible_and_carry_options() {
        for def in EXTRAS {
            let m = def.module_config();
            match def.twin {
                Some(_) => {
                    // A ported element takes its enabled state from the JSON row.
                    let d = crate::lunar_defaults::defaults_for(def.id)
                        .unwrap_or_else(|| panic!("{} JSON row", def.id));
                    assert_eq!(m.enabled, d.enabled_or_default(), "{} enabled", def.id);
                    assert_eq!(
                        crate::hud::lunar_anchor(&m),
                        d.anchor_or_default(),
                        "{} anchor",
                        def.id
                    );
                    assert_eq!(
                        (m.dx, m.dy),
                        d.offsets_or_default(),
                        "{} offsets",
                        def.id
                    );
                }
                None => {
                    // Ours-only rows keep their layout and never turn themselves on.
                    let (anchor, dx, dy) =
                        def.own_layout.unwrap_or((LunarAnchor::TopLeft, 0, 0));
                    assert!(!m.enabled, "{} stays off by default", def.id);
                    assert_eq!(crate::hud::lunar_anchor(&m), anchor, "{} anchor", def.id);
                    assert_eq!((m.dx, m.dy), (dx, dy), "{} offsets", def.id);
                }
            }
            assert_eq!(
                crate::hud::element_scale(1.0, &m),
                1.0,
                "{} default scale",
                def.id
            );
            assert!(!def.options.is_empty(), "{} exposes options", def.id);
            for (key, value) in def.options {
                assert_eq!(
                    m.option_str(key),
                    Some(*value),
                    "{} option {key}",
                    def.id
                );
            }
        }
        // Shared Lunar chrome defaults apply to every extra.
        let style = HudStyle::from_module_for(EXTRAS[0].id, &EXTRAS[0].module_config());
        assert_eq!(style.radius, 4.0);
        assert_eq!(style.pad, 4.0);
        assert!(style.background);
        assert!(style.shadow);
        assert!(!style.border);
    }

    #[test]
    fn extra_rows_survive_a_config_round_trip_and_keep_user_values() {
        let mut cfg = Config::new();
        ensure_config_rows(&mut cfg);
        let row = cfg.modules.get_mut("custom-text").unwrap();
        row.enabled = true;
        row.dx = 7;
        row.dy = 9;
        row.options.insert("text".into(), Value::String("hello".into()));
        set_lunar_anchor(row, LunarAnchor::MiddleRight);
        let json = cfg.to_json_string();
        let back = parse_config(&json).unwrap();
        let row = back.module("custom-text").unwrap();
        assert!(row.enabled, "HUD-only enable flag survives");
        assert_eq!((row.dx, row.dy), (7, 9));
        assert_eq!(row.option_str("text"), Some("hello"));
        assert_eq!(lunar_anchor(row), LunarAnchor::MiddleRight);
        assert_eq!(back.hud.scale, cfg.hud.scale);
        // The rest of the core config still round-trips through the core loader.
        let core = Config::from_json_str(&json).unwrap();
        assert_eq!(
            core.module("fps").unwrap(),
            back.module("fps").unwrap()
        );
    }

    #[test]
    fn tps_meter_tracks_averages_lows_and_resets_after_a_pause() {
        let mut meter = TpsMeter::default();
        assert_eq!(meter.observe(0), None);
        assert_eq!(meter.observe(1000), None, "first sample seeds the clock");
        assert_eq!(meter.observe(1050), Some(20.0));
        assert_eq!(meter.observe(1150), Some(10.0));
        assert_eq!(meter.latest(), Some(10.0));
        assert_eq!(meter.average(), Some(15.0));
        assert_eq!(meter.low(), Some(10.0));
        assert_eq!(meter.observe(2500), None, "a one-second pause resets");
        assert_eq!(meter.latest(), None);
    }

    #[test]
    fn tps_format_replaces_tokens_and_bounds_decimals() {
        assert_eq!(
            format_tps(Some(19.96), Some(19.5), Some(18.0), "TPS: #tps", 1),
            "TPS: 20.0"
        );
        assert_eq!(
            format_tps(Some(19.96), Some(19.5), Some(18.0), "#avg/#low", 0),
            "20/18"
        );
        assert_eq!(format_tps(None, None, None, "", 1), "TPS: --");
        assert_eq!(format_tps(Some(99.0), None, None, "#tps", 9), "20.00");
    }

    #[test]
    fn stroke_dots_are_capped_and_stay_inside_the_box() {
        let (w, h) = (60.0f32, 60.0f32);
        let dots = stroke_dots(w, h, 100, 100, 8);
        assert_eq!(dots.len(), 16, "8 per side");
        assert_eq!(stroke_dots(w, h, 0, 0, 8).len(), 0);
        assert_eq!(stroke_dots(w, h, 3, 2, 8).len(), 5);
        for (x, y, _) in dots {
            assert!(x >= 0.0 && x <= w, "x {x} in box");
            assert!(y >= 0.0 && y <= h, "y {y} in box");
        }
        // Degenerate boxes still produce finite, in-box points.
        for (x, y, _) in stroke_dots(0.0, -5.0, 1, 1, 1) {
            assert!(x.is_finite() && y.is_finite());
        }
    }

    #[test]
    fn colors_parse_hex_forms_and_reject_garbage() {
        assert_eq!(parse_color("#FF5555"), Some([255, 85, 85, 255]));
        assert_eq!(parse_color("0x80FF5555"), Some([255, 85, 85, 128]));
        assert_eq!(parse_color("FF5555"), Some([255, 85, 85, 255]));
        assert_eq!(parse_color("nope"), None);
        assert_eq!(parse_color("#12345"), None);
    }

    #[test]
    fn block_place_format_labels_and_caps() {
        assert_eq!(format_block_place(0, true), "Blocks: 0");
        assert_eq!(format_block_place(7, false), "7");
        assert_eq!(format_block_place(5000, true), "Blocks: 999");
    }

    #[test]
    fn item_tracker_records_deltas_expires_and_caps() {
        let mut t = ItemTracker::default();
        t.observe("Sword", 1, 1000, 5000, 5, false);
        assert_eq!(t.events().len(), 1);
        assert_eq!(t.events()[0].delta, 1);
        t.observe("Sword", 3, 2000, 5000, 5, false);
        assert_eq!(t.events().back().unwrap().delta, 2);
        t.observe("Sword", 1, 3000, 5000, 5, false);
        assert_eq!(t.events().back().unwrap().delta, -2);
        // Nothing changed: no new event.
        let n = t.events().len();
        t.observe("Sword", 1, 3500, 5000, 5, false);
        assert_eq!(t.events().len(), n);
        // Combine folds consecutive deltas of the same stack into one row.
        let mut c = ItemTracker::default();
        c.observe("Arrow", 1, 0, 5000, 5, true);
        c.observe("Arrow", 4, 10, 5000, 5, true);
        assert_eq!(c.events().len(), 1);
        assert_eq!(c.events()[0].delta, 4);
        // Old events fall out of the display window.
        t.observe("Sword", 2, 9000, 5000, 5, true);
        assert!(t.events().iter().all(|e| 9000 - e.at_ms <= 5000));
        // Entry cap.
        for i in 0..50 {
            t.observe("Sword", (i % 20) + 1, 9000 + i as u64, 5000, 5, false);
        }
        assert!(t.events().len() <= 5);
        let lines = t.lines(true, true, true);
        assert!(lines.len() <= MAX_EXTRA_LINES);
        assert!(lines.iter().all(|l| l.starts_with("\u{2022} +") || l.starts_with("\u{2022} -")));
        assert!(t.lines(true, true, false).iter().all(|l| l.starts_with('+') || l.starts_with('-')));
    }

    #[test]
    fn item_lore_caps_rows_and_keeps_the_title() {
        let (title, rows) = item_lore_lines("Diamond Sword", 3, true, true, 0);
        assert_eq!(title.as_deref(), Some("Diamond Sword"));
        assert_eq!(rows, vec!["x3"]);
        let (title, rows) = item_lore_lines("Diamond Sword", 3, false, true, 1);
        assert!(title.is_none());
        assert_eq!(rows.len(), 1);
        let (title, rows) = item_lore_lines("   ", 1, true, true, 0);
        assert!(title.is_none() && rows.is_empty());
        let (_, rows) = item_lore_lines("Stone", 1, true, true, 0);
        assert!(rows.is_empty());
        let (_, rows) = item_lore_lines("Stone", 9999, true, true, 1);
        assert_eq!(rows, vec!["x9999"]);
    }

    #[test]
    fn in_game_time_wraps_the_day_and_converts_to_twelve_hour() {
        assert_eq!(format_in_game_time(1, Some(0), false, false), "Day 1  06:00");
        assert_eq!(format_in_game_time(2, Some(6000), false, false), "Day 2  12:00");
        assert_eq!(format_in_game_time(3, Some(12000), false, false), "Day 3  18:00");
        assert_eq!(format_in_game_time(4, Some(18000), false, false), "Day 4  00:00");
        assert_eq!(format_in_game_time(4, Some(-1), false, false), "Day 4  05:59");
        assert_eq!(format_in_game_time(1, Some(6000), true, false), "Day 1  12:00 PM");
        assert_eq!(format_in_game_time(1, Some(18000), true, false), "Day 1  12:00 AM");
        assert_eq!(format_in_game_time(1, Some(0), true, true), "Time Day 1  6:00 AM");
        assert_eq!(format_in_game_time(1, None, false, false), "Day 1  --:--");
        assert_eq!(format_in_game_time(-5, None, false, false), "Day 0  --:--");
    }

    #[test]
    fn custom_text_applies_case_and_caps_lines_and_chars() {
        assert_eq!(custom_text_lines("one\ntwo", "NONE", 4), vec!["one", "two"]);
        assert_eq!(custom_text_lines("one\ntwo", "UPPER", 4), vec!["ONE", "TWO"]);
        assert_eq!(custom_text_lines("One\nTwo", "lower", 4), vec!["one", "two"]);
        assert_eq!(custom_text_lines("a\nb\nc\nd\ne", "NONE", 4).len(), 4);
        let long = "x".repeat(500);
        let rows = custom_text_lines(&long, "NONE", 4);
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].chars().count(), MAX_EXTRA_LINE_CHARS + 3);
        assert!(custom_text_lines("", "NONE", 4).is_empty());
    }

    #[test]
    fn chunk_count_parses_sidebar_tokens() {
        let lines = vec!["Online: 12".to_string(), "C: 441/1024".to_string()];
        assert_eq!(parse_chunk_count(&lines), Some(441));
        assert_eq!(
            parse_chunk_count(&["Chunks: 81".to_string()]),
            Some(81)
        );
        assert_eq!(parse_chunk_count(&["C: max".to_string()]), None);
        assert_eq!(parse_chunk_count(&["nothing here".to_string()]), None);
        assert_eq!(
            parse_chunk_count(&["C: 99999999999".to_string()]),
            Some(1_000_000),
            "hostile values clamp"
        );
    }

    #[test]
    fn entity_counter_caps_types_and_players() {
        let mut st = state();
        st.tab_players = (0..50).map(|i| format!("p{i}")).collect();
        let rows = entity_counter_lines(&st, true, true, 5);
        assert_eq!(rows[0], "Players: 20", "core tab cap applies");
        assert_eq!(rows.len(), 6);
        let total_only = entity_counter_lines(&st, true, false, 5);
        assert_eq!(total_only, vec!["Players: 20"]);
        assert!(entity_counter_lines(&st, false, false, 5).is_empty());
        let empty = GameState::default();
        assert_eq!(entity_counter_lines(&empty, true, false, 5), vec!["Players: 0"]);
    }

    #[test]
    fn inventory_grid_is_bounded_and_holds_the_held_stack() {
        for mode in ["PLAYER", "ENDER_CHEST", "SHULKER", "bogus"] {
            let (cols, rows, title) = inventory_grid(mode);
            assert_eq!((cols, rows), (9, 3));
            assert!(!title.is_empty());
        }
        let cells = inventory_cells("Diamond Sword", 2, 9, 3);
        assert_eq!(cells.len(), 27);
        assert_eq!(cells[0].as_deref(), Some("Diamond Sword x2"));
        assert!(cells[1..].iter().all(|c| c.is_none()));
        let empty = inventory_cells("", 0, 9, 3);
        assert!(empty.iter().all(|c| c.is_none()));
        // Oversized grids are capped to 9x6.
        assert_eq!(inventory_cells("x", 1, 99, 99).len(), 54);
    }

    #[test]
    fn player_card_is_stable_and_bounded() {
        let st = state();
        let (name, subtitle, color) = player_card(&st);
        assert_eq!(name, "olliE");
        assert_eq!(subtitle, "mc.example.net:25565");
        assert_eq!(color, argb_to_rgba(ACCENT_ARGB), "Lunar's single accent");
        let again = player_card(&st);
        assert_eq!(again, (name, subtitle, color), "no per-frame randomness");
        let empty = GameState::default();
        let (name, subtitle, _) = player_card(&empty);
        assert_eq!(name, "player");
        assert_eq!(subtitle, "Overworld");
        let long = GameState {
            tab_players: vec!["x".repeat(500)],
            server: "y".repeat(500),
            ..Default::default()
        };
        let (name, subtitle, _) = player_card(&long);
        assert!(name.chars().count() <= ojbs_core::game_state::MAX_TAB_PLAYER_CHARS + 3);
        assert!(subtitle.chars().count() <= 51);
    }

    #[test]
    fn extra_modules_draw_and_stay_inside_the_canvas() {
        let mut canvas = test_canvas();
        let mut cfg = Config::new();
        ensure_config_rows(&mut cfg);
        for id in extra_ids() {
            cfg.modules.get_mut(id).unwrap().enabled = true;
        }
        let mut input = InputState::new();
        let now = Instant::now();
        input.mouse_down(MouseButton::Left, now);
        input.mouse_down(MouseButton::Right, now);
        let st = state();
        let bounds = crate::hud::render(
            &mut canvas,
            &cfg,
            &mut input,
            now,
            ojbs_core::LocalTime::new(13, 5, 9),
            Some(&st),
            123,
        );
        let cw = canvas.width() as f32;
        let ch = canvas.height() as f32;
        for b in &bounds {
            assert!(b.x >= 0.0 && b.y >= 0.0, "{:?} starts on canvas", b);
            assert!(b.x + b.w <= cw + 0.5, "{:?} fits horizontally", b);
            assert!(b.y + b.h <= ch + 0.5, "{:?} fits vertically", b);
        }
        let drawn: std::collections::HashSet<&str> = bounds.iter().map(|b| b.id).collect();
        for id in extra_ids() {
            assert!(drawn.contains(id), "{id} drew a bounded panel");
        }
        assert!(canvas.pixels().iter().any(|&p| p != 0));
    }

    #[test]
    fn module_config_prefers_the_real_row_over_the_default() {
        let mut cfg = Config::new();
        assert_eq!(
            module_config(&cfg, "tps").unwrap(),
            extra_def("tps").unwrap().module_config()
        );
        ensure_config_rows(&mut cfg);
        cfg.modules.get_mut("tps").unwrap().dx = 99;
        assert_eq!(module_config(&cfg, "tps").unwrap().dx, 99);
        assert!(module_config(&cfg, "fps").is_some());
        assert!(module_config(&cfg, "ghost").is_none());
    }
}
