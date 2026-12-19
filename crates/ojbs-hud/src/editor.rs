//! HUD layout editor: selection, drag/snap, marquee, the options panel, grouped undo and the
//! editor overlay. Everything here is pure UI state over a `Config`; the platform layer feeds
//! it mouse/keyboard events and saves the config when it reports itself dirty.

use std::collections::BTreeSet;
use std::time::{Duration, Instant};

use ojbs_core::{Config, ModuleConfig, Theme};

use crate::canvas::{Canvas, ElementRect, FontFace};
use crate::lunar_chrome::{draw_element_row, icon_image, ElementRow, ROW_HEIGHT};
use crate::hud::{
    anchor_origin, anchor_pivot, element_scale, effective_scale, lunar_anchor, LunarAnchor,
    next_lunar_anchor, panel_index, position_for_pivot, resolve_position, set_lunar_anchor,
    set_panel_index, PAD,
};

/// Absolute per-element scale limits, regardless of what the config block asks for.
pub const MIN_SCALE: f32 = 0.25;
pub const MAX_SCALE: f32 = 5.0;
/// How many config snapshots the undo stack keeps (Lunar's 50 grouped steps).
pub const UNDO_DEPTH: usize = 50;
/// Width of the right-side options panel.
pub const PANEL_WIDTH: f32 = 272.0;
/// Delay between the last edit and the atomic save.
pub const SAVE_DEBOUNCE: Duration = Duration::from_millis(250);
/// Lunar's 5x5 aqua scale grip (`HUD_SCALE_HANDLE`, `0xFF7FFFD4`).
pub const SCALE_HANDLE: f32 = 5.0;
pub const SCALE_HANDLE_COLOR: [u8; 4] = [0x7F, 0xFF, 0xD4, 0xFF];
/// Dead zone before a scale drag counts as movement, in canvas pixels.
const SCALE_DEAD_ZONE: f32 = 0.5;

/// Offsets are user data, but a runaway value would overflow the anchor math.
const POSITION_LIMIT: i32 = 1_000_000;

const ROW_H: f32 = 26.0;
const PANEL_TOP: f32 = 74.0;
const GRID_COLOR: [u8; 4] = [255, 255, 255, 16];
const GRID_MAJOR: [u8; 4] = [255, 255, 255, 30];
const BOX_COLOR: [u8; 4] = [255, 255, 255, 70];
const HOVER_COLOR: [u8; 4] = [255, 255, 255, 150];

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Modifiers {
    pub ctrl: bool,
    pub shift: bool,
}

/// Keyboard actions the editor understands once it owns input.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditorKey {
    Escape,
    Tab,
    TabBack,
    Reset,
    Delete,
    Undo,
    Redo,
    SelectAll,
    ToggleGrid,
    ToggleSnap,
    Nudge { dx: i32, dy: i32 },
}

/// One clickable control in the options panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PanelAction {
    ToggleEnabled,
    ScaleDown,
    ScaleUp,
    ToggleShadow,
    ToggleBackground,
    CycleAnchor,
    PanelIndexDown,
    PanelIndexUp,
    Reset,
    NudgeX(i32),
    NudgeY(i32),
}

/// The 32-deep config snapshot stack. A drag of N elements is one snapshot.
#[derive(Debug, Default)]
pub struct UndoStack {
    undo: Vec<Config>,
    redo: Vec<Config>,
    last_burst_at: Option<Instant>,
    last_burst_key: String,
}

impl UndoStack {
    pub fn record(&mut self, before: Config) {
        self.undo.push(before);
        if self.undo.len() > UNDO_DEPTH {
            self.undo.remove(0);
        }
        self.redo.clear();
        self.last_burst_at = None;
        self.last_burst_key.clear();
    }

    /// Burst-coalescing record: folds repeated gestures of the same kind and selection
    /// within 700 ms into a single undo step.
    pub fn record_burst(&mut self, before: Config, now: Instant, key: &str) {
        let burst = self
            .last_burst_at
            .map(|t| now.saturating_duration_since(t) <= Duration::from_millis(700))
            .unwrap_or(false)
            && self.last_burst_key == key
            && !self.undo.is_empty();
        if burst {
            self.last_burst_at = Some(now);
            return;
        }
        self.undo.push(before);
        if self.undo.len() > UNDO_DEPTH {
            self.undo.remove(0);
        }
        self.redo.clear();
        self.last_burst_at = Some(now);
        self.last_burst_key = key.to_string();
    }

    pub fn undo(&mut self, current: &mut Config) -> bool {
        let Some(prev) = self.undo.pop() else {
            return false;
        };
        self.redo.push(std::mem::replace(current, prev));
        true
    }

    pub fn redo(&mut self, current: &mut Config) -> bool {
        let Some(next) = self.redo.pop() else {
            return false;
        };
        self.undo.push(std::mem::replace(current, next));
        true
    }

    pub fn depth(&self) -> usize {
        self.undo.len()
    }
}

/// Trailing-edge debounce for the config save.
#[derive(Debug, Default)]
pub struct Debounce {
    pending_at: Option<Instant>,
}

impl Debounce {
    pub fn mark(&mut self, now: Instant) {
        self.pending_at = Some(now);
    }

    pub fn due(&mut self, now: Instant) -> bool {
        match self.pending_at {
            Some(at) if now.saturating_duration_since(at) >= SAVE_DEBOUNCE => {
                self.pending_at = None;
                true
            }
            _ => false,
        }
    }

    pub fn pending(&self) -> bool {
        self.pending_at.is_some()
    }
}

/// Snap adjustment for one axis while dragging. Returns `(adjustment, guide_line)`.
/// Anchors, screen centre, element edges/centres and 4 px padding are considered
/// with a 5 px tolerance on centres and 2 px on edges; equal-gap candidates use 2 px.
pub fn snap_axis(
    pos: f32,
    size: f32,
    canvas: f32,
    bounds: &[ElementRect],
    self_id: &str,
    horizontal: bool,
) -> (f32, Option<f32>) {
    const CENTER_TOL: f32 = 5.0;
    const EDGE_TOL: f32 = 2.0;
    let mut best_adjust = 0.0f32;
    let mut best_dist = f32::MAX;
    let mut best_guide: Option<f32> = None;

    let mut consider = |target: f32, target_center: bool, mine_offset: f32, mine_center: bool| {
        let mine = pos + mine_offset;
        let d = (mine - target).abs();
        let limit = if target_center || mine_center {
            CENTER_TOL
        } else {
            EDGE_TOL
        };
        if d <= limit && d + 0.01 < best_dist {
            best_dist = d;
            best_adjust = target - mine;
            best_guide = Some(target);
        }
    };

    // Screen padding edges and centre.
    consider(4.0, false, 0.0, false);
    consider(canvas - 4.0, false, size, false);
    consider(canvas * 0.5, true, size * 0.5, true);

    // Anchors (all ten).
    for a in LunarAnchor::ALL {
        let (ax, ay) = anchor_origin(a, if horizontal { size } else { 0.0 }, if horizontal { 0.0 } else { size }, if horizontal { canvas } else { canvas }, if horizontal { canvas } else { canvas });
        let origin = if horizontal { ax } else { ay };
        consider(origin, false, 0.0, false); // edge
        consider(origin + size * 0.5, true, size * 0.5, true); // centre
    }

    // Other elements: edges / centres, plus equal-gap candidates.
    for o in bounds {
        if o.id == self_id {
            continue;
        }
        let (ox, ow) = if horizontal { (o.x, o.w) } else { (o.y, o.h) };
        // edges / centres
        consider(ox, false, 0.0, false);
        consider(ox, false, size, false);
        consider(ox + ow * 0.5, true, size * 0.5, true);
        consider(ox + ow, false, 0.0, false);
        consider(ox + ow, false, size, false);
        // equal gap (2 px touch)
        consider(ox - 2.0, false, size, false); // guide at ox-2, mine right edge
        consider(ox + ow + 2.0, false, 0.0, false); // guide at ox+ow+2, mine left edge
    }

    // Grid fallback handled by caller; here if nothing matched keep 0.
    if best_guide.is_none() {
        return (0.0, None);
    }
    (best_adjust, best_guide)
}

/// Alias for [`snap_axis`] on the horizontal axis.
pub fn snap_adjust_x(
    pos: f32,
    size: f32,
    canvas: f32,
    bounds: &[ElementRect],
    self_id: &str,
) -> (f32, Option<f32>) {
    snap_axis(pos, size, canvas, bounds, self_id, true)
}

/// Alias for [`snap_axis`] on the vertical axis.
pub fn snap_adjust_y(
    pos: f32,
    size: f32,
    canvas: f32,
    bounds: &[ElementRect],
    self_id: &str,
) -> (f32, Option<f32>) {
    snap_axis(pos, size, canvas, bounds, self_id, false)
}

/// Rounds `v` to the nearest multiple of `grid`; a zero grid just rounds to whole pixels.
pub fn snap_value(v: f32, grid: u32) -> f32 {
    if !v.is_finite() {
        return 0.0;
    }
    let step = grid.max(1) as f32;
    (v / step).round() * step
}

/// Topmost box under the cursor, grown by `pad` pixels for easier grabbing. The HUD draws
/// in registry order, so the last recorded box is the one the eye sees on top; hit testing
/// walks the list backwards.
pub fn hit_test(bounds: &[ElementRect], x: f32, y: f32, pad: f32) -> Option<usize> {
    let pad = pad.max(0.0);
    bounds
        .iter()
        .enumerate()
        .rev()
        .find(|(_, b)| {
            if pad == 0.0 {
                return b.contains(x, y);
            }
            b.w > 0.0
                && b.h > 0.0
                && x >= b.x - pad
                && x <= b.x + b.w + pad
                && y >= b.y - pad
                && y <= b.y + b.h + pad
        })
        .map(|(i, _)| i)
}

/// Next module in draw order after `current`, wrapping. `back` walks the list downwards.
pub fn z_cycle(bounds: &[ElementRect], current: Option<&str>, back: bool) -> Option<&'static str> {
    if bounds.is_empty() {
        return None;
    }
    let n = bounds.len();
    let idx = current.and_then(|id| bounds.iter().position(|b| b.id == id));
    let next = match idx {
        Some(i) if back => (i + n - 1) % n,
        Some(i) => (i + 1) % n,
        None if back => n - 1,
        None => 0,
    };
    Some(bounds[next].id)
}

/// Ids of every box touching the marquee rectangle.
pub fn marquee_selection(bounds: &[ElementRect], x0: f32, y0: f32, x1: f32, y1: f32) -> Vec<&'static str> {
    let (x, w) = if x0 <= x1 { (x0, x1 - x0) } else { (x1, x0 - x1) };
    let (y, h) = if y0 <= y1 { (y0, y1 - y0) } else { (y1, y0 - y1) };
    bounds.iter().filter(|b| b.intersects(x, y, w, h)).map(|b| b.id).collect()
}

/// Inverse of [`resolve_position`]: writes the anchor offsets that put a `w`x`h` module at
/// (`x`, `y`) under the module's effective Lunar anchor and render `scale`. Used by
/// clamping and drag commits.
#[allow(clippy::too_many_arguments)]
pub fn set_position(
    m: &mut ModuleConfig,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    cw: f32,
    ch: f32,
    scale: f32,
) {
    let s = if scale.is_finite() && scale > 0.0 {
        scale
    } else {
        1.0
    };
    let a = lunar_anchor(m);
    let (ox, oy) = anchor_origin(a, w / s, h / s, cw / s, ch / s);
    let (ox, oy) = (ox * s, oy * s);
    // Offsets are stored inward from the anchor edge, so the inverse flips sign for
    // right-facing and bottom anchors.
    let dx = if a.faces_right() { ox - x } else { x - ox };
    let dy = if a.is_bottom() { oy - y } else { y - oy };
    m.dx = (dx.round() as i32).clamp(-POSITION_LIMIT, POSITION_LIMIT);
    m.dy = (dy.round() as i32).clamp(-POSITION_LIMIT, POSITION_LIMIT);
}

/// Pulls a module's box fully inside the canvas with Lunar's 2 px edge padding, under
/// the module's render `scale`. Returns whether anything moved.
pub fn clamp_module(
    m: &mut ModuleConfig,
    w: f32,
    h: f32,
    cw: f32,
    ch: f32,
    scale: f32,
) -> bool {
    let (x, y) = resolve_position(m, w, h, cw, ch, scale);
    // `.max(PAD)` keeps the range valid when the box is wider than the canvas.
    let nx = x.clamp(PAD, (cw - w - PAD).max(PAD));
    let ny = y.clamp(PAD, (ch - h - PAD).max(PAD));
    if (nx - x).abs() < 0.5 && (ny - y).abs() < 0.5 {
        return false;
    }
    set_position(m, nx, ny, w, h, cw, ch, scale);
    true
}

/// Effective per-element scale limits from the config block, normalised so a hand-edited
/// file with `min > max` or out-of-range values still yields a usable range.
pub fn scale_range(min: f32, max: f32) -> (f32, f32) {
    let a = if min.is_finite() { min } else { MIN_SCALE }.clamp(MIN_SCALE, MAX_SCALE);
    let b = if max.is_finite() { max } else { MAX_SCALE }.clamp(MIN_SCALE, MAX_SCALE);
    if a <= b {
        (a, b)
    } else {
        (b, a)
    }
}

pub fn module_scale(m: &ModuleConfig) -> f32 {
    m.option_f32("scale").unwrap_or(1.0)
}

fn set_scale(m: &mut ModuleConfig, value: f32, range: (f32, f32)) {
    let v = (value.clamp(range.0, range.1) * 100.0).round() / 100.0;
    m.options.insert("scale".into(), serde_json::Value::from(v as f64));
}

/// Lunar's 5x5 scale grip at the bottom-right of a box.
fn scale_handle_rect(b: &ElementRect) -> (f32, f32, f32, f32) {
    (
        b.x + b.w - SCALE_HANDLE,
        b.y + b.h - SCALE_HANDLE,
        SCALE_HANDLE,
        SCALE_HANDLE,
    )
}

/// Distance from a point to the anchor pivot, floored so a ratio never divides by zero.
fn grip_distance(x: f32, y: f32, pivot: (f32, f32)) -> f32 {
    ((x - pivot.0).powi(2) + (y - pivot.1).powi(2))
        .sqrt()
        .max(0.001)
}

fn set_bool_option(m: &mut ModuleConfig, key: &str, value: bool) {
    m.options
        .insert(key.into(), serde_json::Value::String(value.to_string()));
}

fn toggle_bool_option(m: &mut ModuleConfig, key: &str, default: bool) {
    let now = m.option_bool(key).unwrap_or(default);
    set_bool_option(m, key, !now);
}

#[derive(Debug)]
struct MoveDrag {
    start_x: f32,
    start_y: f32,
    /// `(module id, x, y, w, h)` of every selected box at press time, in screen space.
    origins: Vec<(&'static str, f32, f32, f32, f32)>,
    primary: &'static str,
    moved: bool,
    before: Config,
}

#[derive(Debug)]
struct MarqueeDrag {
    start_x: f32,
    start_y: f32,
    cur_x: f32,
    cur_y: f32,
    /// Selection when the marquee started, kept for Ctrl-drag additive selection.
    base: BTreeSet<String>,
    additive: bool,
}

/// One 5x5 scale grip drag. The anchor pivot stays fixed while the element grows.
#[derive(Debug)]
struct ScaleDrag {
    id: &'static str,
    pivot: (f32, f32),
    /// Element scale option and drawn extent when the drag started.
    start_option: f32,
    start_scale: f32,
    w: f32,
    h: f32,
    /// Distance from the grip to the pivot at press time.
    start_dist: f32,
    moved: bool,
    before: Config,
}

#[derive(Debug)]
struct PanelRow {
    action: Option<PanelAction>,
    minus: Option<PanelAction>,
    plus: Option<PanelAction>,
    label: String,
    value: String,
}

/// Measurement overlay gaps for one element while dragging.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Measurement {
    pub left: f32,
    pub right: f32,
    pub top: f32,
    pub bottom: f32,
}

#[derive(Debug, Default)]
pub struct Editor {
    pub active: bool,
    selected: BTreeSet<String>,
    hover: Option<String>,
    /// Last frame's module boxes, in draw order.
    bounds: Vec<ElementRect>,
    drag: Option<MoveDrag>,
    marquee: Option<MarqueeDrag>,
    scale_drag: Option<ScaleDrag>,
    snap_preview: Option<ElementRect>,
    /// Live snap guide lines (x, y) shown while dragging.
    pub snap_guide_x: Option<f32>,
    pub snap_guide_y: Option<f32>,
    panel_hits: Vec<(PanelAction, (f32, f32, f32, f32))>,
    /// Clickable element-list rows shown when nothing is selected: `(module id, rect)`.
    element_hits: Vec<(String, (f32, f32, f32, f32))>,
    undo: UndoStack,
    dirty: bool,
    /// Canvas size of the last painted frame, in pixels.
    canvas_w: f32,
    canvas_h: f32,
    /// Canvas size the layout was last clamped for; `None` forces a clamp on open.
    clamped_at: Option<(u32, u32)>,
    /// Burst coalescing state for keyboard nudges (700 ms window).
    last_nudge_at: Option<Instant>,
    last_nudge_selection: String,
    /// Current search query for the element list.
    pub search_query: String,
}

impl Editor {
    pub fn is_selected(&self, id: &str) -> bool {
        self.selected.contains(id)
    }

    /// First selected module, in id order; the options panel edits this one and shows it.
    pub fn primary(&self) -> Option<&String> {
        self.selected.iter().next()
    }

    /// Number of selected modules.
    pub fn selected_count(&self) -> usize {
        self.selected.len()
    }

    /// Live snap guide lines while dragging.
    pub fn snap_guides(&self) -> (Option<f32>, Option<f32>) {
        (self.snap_guide_x, self.snap_guide_y)
    }

    /// Clears the live snap guides.
    pub fn clear_snap_guides(&mut self) {
        self.snap_guide_x = None;
        self.snap_guide_y = None;
    }

    /// All element ids in draw order.
    pub fn elements(&self) -> Vec<String> {
        self.bounds.iter().map(|b| b.id.to_string()).collect()
    }

    /// Searchable element list: case-insensitive substring filter over element ids.
    /// Alias for [`search_elements`].
    pub fn search(&self, query: &str) -> Vec<String> {
        self.search_elements(query)
    }

    pub fn search_elements(&self, query: &str) -> Vec<String> {
        let q = query.to_ascii_lowercase();
        self.bounds
            .iter()
            .filter(|b| q.is_empty() || b.id.to_ascii_lowercase().contains(&q))
            .map(|b| b.id.to_string())
            .collect()
    }

    /// Sets the current search query for the element list.
    pub fn set_search_query(&mut self, query: String) {
        self.search_query = query;
    }

    pub fn search_query(&self) -> &str {
        &self.search_query
    }

    /// Measurement overlay: gaps from the element to the nearest neighbour or the
    /// 4 px screen padding on each side. Returns `None` when the element is unknown.
    pub fn measurement(&self, id: &str) -> Option<Measurement> {
        let b = self.bounds.iter().find(|b| b.id == id)?;
        let pad = 4.0;
        let mut left_edge = pad;
        let mut right_edge = self.canvas_w - pad;
        let mut top_edge = pad;
        let mut bottom_edge = self.canvas_h - pad;
        for o in &self.bounds {
            if o.id == b.id {
                continue;
            }
            if o.y < b.y + b.h && o.y + o.h > b.y {
                if o.x + o.w <= b.x && o.x + o.w > left_edge {
                    left_edge = o.x + o.w;
                }
                if o.x >= b.x + b.w && o.x < right_edge {
                    right_edge = o.x;
                }
            }
            if o.x < b.x + b.w && o.x + o.w > b.x {
                if o.y + o.h <= b.y && o.y + o.h > top_edge {
                    top_edge = o.y + o.h;
                }
                if o.y >= b.y + b.h && o.y < bottom_edge {
                    bottom_edge = o.y;
                }
            }
        }
        Some(Measurement {
            left: (b.x - left_edge).max(0.0),
            right: (right_edge - (b.x + b.w)).max(0.0),
            top: (b.y - top_edge).max(0.0),
            bottom: (bottom_edge - (b.y + b.h)).max(0.0),
        })
    }

    /// Per-element reset: nearest anchor to the element's current drawn rect, then
    /// zero offsets (Lunar's RMB reset). One undo step for the whole selection.
    /// Alias for [`reset_selected_to_closest`].
    pub fn reset_selected(&mut self, cfg: &mut Config) -> bool {
        self.reset_selected_to_closest(cfg)
    }

    pub fn reset_selected_to_closest(&mut self, cfg: &mut Config) -> bool {
        let ids: Vec<String> = self.selected.iter().cloned().collect();
        if ids.is_empty() {
            return false;
        }
        let before = cfg.clone();
        for id in &ids {
            let Some(b) = self.bounds.iter().find(|b| b.id == id).copied() else {
                continue;
            };
            let Some(m) = cfg.modules.get_mut(id) else {
                continue;
            };
            let mut best = lunar_anchor(m);
            let mut best_dist = f32::MAX;
            for a in LunarAnchor::ALL {
                let (ax, ay) = anchor_origin(a, b.w, b.h, self.canvas_w, self.canvas_h);
                let d = (ax - b.x).abs() + (ay - b.y).abs();
                if d < best_dist {
                    best_dist = d;
                    best = a;
                }
            }
            set_lunar_anchor(m, best);
            m.dx = 0;
            m.dy = 0;
        }
        self.undo.record(before);
        self.mark_dirty();
        true
    }

    /// Marks a config change for the debounced save.
    pub fn mark_dirty(&mut self) {
        self.dirty = true;
    }

    pub fn take_dirty(&mut self) -> bool {
        std::mem::take(&mut self.dirty)
    }

    /// Opens or closes the editor. Closing drops transient drag state but keeps the
    /// selection so reopening lands where the user left off. The layout is clamped by the
    /// platform once a real frame has been measured (`needs_clamp`).
    pub fn set_active(&mut self, want: bool) -> bool {
        if want == self.active {
            return false;
        }
        self.active = want;
        self.drag = None;
        self.marquee = None;
        self.scale_drag = None;
        self.snap_preview = None;
        self.snap_guide_x = None;
        self.snap_guide_y = None;
        self.clamped_at = None;
        if !want {
            self.hover = None;
        }
        true
    }

    /// True when the editor is open and the canvas changed size (resolution or DPI change),
    /// so the layout needs clamping again.
    pub fn needs_clamp(&self, size: (u32, u32)) -> bool {
        self.active && self.clamped_at != Some(size)
    }

    /// Clamps every enabled module's recorded box into the canvas and records one undo step.
    /// Returns whether anything moved.
    pub fn clamp_all(&mut self, cfg: &mut Config, cw: f32, ch: f32) -> bool {
        if cw <= 0.0 || ch <= 0.0 {
            return false;
        }
        let boxes: Vec<ElementRect> = self.bounds.to_vec();
        let before = cfg.clone();
        let mut moved = false;
        let hud_scale = cfg.hud.scale;
        // Every config row, not just the core registry: HUD-only extras have rows
        // too and must be pulled back in when the canvas shrinks.
        for (id, m) in cfg.modules.iter_mut() {
            if !m.enabled {
                continue;
            }
            // A module with no live content has no box yet; use the editor placeholder size
            // so it still gets pulled back into view.
            let (bw, bh) = boxes
                .iter()
                .find(|b| b.id == id.as_str())
                .map(|b| (b.w, b.h))
                .unwrap_or((140.0, 24.0));
            let scale = element_scale(hud_scale, m);
            moved |= clamp_module(m, bw, bh, cw, ch, scale);
        }
        if moved {
            self.undo.record(before);
            self.mark_dirty();
        }
        self.clamped_at = Some((cw as u32, ch as u32));
        moved
    }

    // ------------------------------------------------------------------
    // Mouse
    // ------------------------------------------------------------------

    pub fn mouse_down(&mut self, cfg: &mut Config, x: f32, y: f32, mods: Modifiers) {
        if !self.active {
            return;
        }
        // The panel owns its strip; clicks there never start a drag.
        if let Some((id, _)) = self
            .element_hits
            .iter()
            .find(|(_, (rx, ry, rw, rh))| x >= *rx && x <= rx + rw && y >= *ry && y <= ry + rh)
            .cloned()
        {
            self.selected.clear();
            self.selected.insert(id);
            return;
        }
        if let Some(action) = self.panel_hit(x, y) {
            self.apply_action(cfg, action);
            return;
        }
        if x >= self.panel_x() {
            return;
        }
        // The scale grip owns its 5x5 square (plus the editor's handle padding).
        if let Some(b) = self
            .primary()
            .and_then(|id| self.bounds.iter().find(|b| b.id == id))
            .copied()
        {
            let (hx, hy, hw, hh) = scale_handle_rect(&b);
            let pad = cfg.hud.editor.handle_padding.max(0.0);
            if x >= hx - pad && x <= hx + hw + pad && y >= hy - pad && y <= hy + hh + pad {
                if let Some(m) = cfg.module(b.id) {
                    let s0 = element_scale(cfg.hud.scale, m);
                    let pivot = anchor_pivot(lunar_anchor(m), b.x, b.y, b.w, b.h, s0);
                    self.scale_drag = Some(ScaleDrag {
                        id: b.id,
                        pivot,
                        start_option: module_scale(m),
                        start_scale: s0,
                        w: b.w,
                        h: b.h,
                        start_dist: grip_distance(x, y, pivot),
                        moved: false,
                        before: cfg.clone(),
                    });
                }
                return;
            }
        }
        match hit_test(&self.bounds, x, y, cfg.hud.editor.handle_padding) {
            Some(idx) => {
                let id = self.bounds[idx].id;
                if mods.ctrl {
                    if self.selected.contains(id) {
                        self.selected.remove(id);
                        return;
                    }
                    self.selected.insert(id.to_string());
                } else if !self.selected.contains(id) {
                    self.selected.clear();
                    self.selected.insert(id.to_string());
                }
                let origins = self
                    .selected
                    .iter()
                    .filter_map(|sid| {
                        // HUD-only extras have a config row but no core registry def;
                        // resolve their static id through the extra table.
                        let static_id = ojbs_core::find(sid)
                            .map(|d| d.id)
                            .or_else(|| crate::hud_extras::extra_def(sid).map(|d| d.id))?;
                        let m = cfg.module(sid).filter(|m| m.enabled)?;
                        let (w, h) = self
                            .bounds
                            .iter()
                            .find(|b| b.id == static_id)
                            .map(|b| (b.w, b.h))
                            .unwrap_or((140.0, 24.0));
                        let (x, y) = resolve_position(
                            m,
                            w,
                            h,
                            self.canvas_w,
                            self.canvas_h,
                            effective_scale(cfg, sid),
                        );
                        Some((static_id, x, y, w, h))
                    })
                    .collect();
                self.drag = Some(MoveDrag {
                    start_x: x,
                    start_y: y,
                    origins,
                    primary: id,
                    moved: false,
                    before: cfg.clone(),
                });
            }
            None => {
                if !mods.ctrl {
                    self.selected.clear();
                }
                self.marquee = Some(MarqueeDrag {
                    start_x: x,
                    start_y: y,
                    cur_x: x,
                    cur_y: y,
                    base: self.selected.clone(),
                    additive: mods.ctrl,
                });
            }
        }
    }

    pub fn mouse_move(&mut self, cfg: &mut Config, x: f32, y: f32) {
        if !self.active {
            return;
        }
        self.hover = hit_test(&self.bounds, x, y, cfg.hud.editor.handle_padding)
            .map(|i| self.bounds[i].id.to_string());
        if let Some(mut sd) = self.scale_drag.take() {
            let dist = grip_distance(x, y, sd.pivot);
            if (dist - sd.start_dist).abs() > SCALE_DEAD_ZONE {
                sd.moved = true;
            }
            if sd.moved {
                let range = scale_range(cfg.hud.editor.scale_min, cfg.hud.editor.scale_max);
                let hud_scale = cfg.hud.scale;
                if let Some(m) = cfg.modules.get_mut(sd.id) {
                    let ratio = dist / sd.start_dist;
                    set_scale(m, sd.start_option * ratio, range);
                    let s1 = element_scale(hud_scale, m);
                    let (w1, h1) = (sd.w / sd.start_scale * s1, sd.h / sd.start_scale * s1);
                    let (x1, y1) = position_for_pivot(lunar_anchor(m), sd.pivot, w1, h1, s1);
                    set_position(m, x1, y1, w1, h1, self.canvas_w, self.canvas_h, s1);
                }
            }
            self.scale_drag = Some(sd);
            return;
        }
        if let Some(marquee) = self.marquee.as_mut() {
            marquee.cur_x = x;
            marquee.cur_y = y;
            return;
        }
        let Some(mut drag) = self.drag.take() else {
            return;
        };
        let (dx, dy) = (x - drag.start_x, y - drag.start_y);
        if !drag.moved
            && dx.abs() < cfg.hud.editor.drag_threshold
            && dy.abs() < cfg.hud.editor.drag_threshold
        {
            self.drag = Some(drag);
            return;
        }
        drag.moved = true;
        let (rdx, rdy) = (dx, dy);
        // Snap the primary box to the grid, then move the whole group by the same
        // screen-space offset so anchors and relative layout stay intact.
        let grid = cfg.hud.editor.grid;
        let mut corr_x = 0.0;
        let mut corr_y = 0.0;
        let mut guide_x = None;
        let mut guide_y = None;
        if let Some(&(_, px, py, pw, ph)) =
            drag.origins.iter().find(|(id, ..)| *id == drag.primary)
        {
            if cfg.hud.editor.snap {
                // Anchors + screen centre + other element edges/centres, 5 px centre / 2 px edges.
                let (ax, gx) = snap_axis(
                    px + rdx,
                    pw,
                    self.canvas_w,
                    &self.bounds,
                    drag.primary,
                    true,
                );
                let (ay, gy) = snap_axis(
                    py + rdy,
                    ph,
                    self.canvas_h,
                    &self.bounds,
                    drag.primary,
                    false,
                );
                corr_x = ax;
                corr_y = ay;
                guide_x = gx;
                guide_y = gy;
                // Grid fallback when nothing magnetic is in range.
                if guide_x.is_none() {
                    let tx = snap_value(px + rdx, grid) - (px + rdx);
                    let limit = cfg.hud.editor.snap_threshold.max(0.0);
                    if tx.abs() <= limit {
                        corr_x = tx;
                    }
                }
                if guide_y.is_none() {
                    let ty = snap_value(py + rdy, grid) - (py + rdy);
                    let limit = cfg.hud.editor.snap_threshold.max(0.0);
                    if ty.abs() <= limit {
                        corr_y = ty;
                    }
                }
            }
            self.snap_preview = Some(ElementRect {
                id: drag.primary,
                x: px + rdx + corr_x,
                y: py + rdy + corr_y,
                w: pw,
                h: ph,
            });
        }
        self.snap_guide_x = guide_x;
        self.snap_guide_y = guide_y;
        let hud_scale = cfg.hud.scale;
        for (id, ox, oy, w, h) in &drag.origins {
            if let Some(m) = cfg.modules.get_mut(*id) {
                let scale = element_scale(hud_scale, m);
                set_position(
                    m,
                    ox + rdx + corr_x,
                    oy + rdy + corr_y,
                    *w,
                    *h,
                    self.canvas_w,
                    self.canvas_h,
                    scale,
                );
            }
        }
        self.drag = Some(drag);
    }

    pub fn mouse_up(&mut self) {
        if !self.active {
            return;
        }
        if let Some(sd) = self.scale_drag.take() {
            if sd.moved {
                self.undo.record(sd.before);
                self.mark_dirty();
            }
            return;
        }
        if let Some(marquee) = self.marquee.take() {
            let ids = marquee_selection(
                &self.bounds,
                marquee.start_x,
                marquee.start_y,
                marquee.cur_x,
                marquee.cur_y,
            );
            self.selected = marquee.base;
            if marquee.additive {
                for id in ids {
                    self.selected.insert(id.to_string());
                }
            } else {
                self.selected = ids.iter().map(|id| id.to_string()).collect();
            }
            return;
        }
        if let Some(drag) = self.drag.take() {
            if drag.moved {
                self.undo.record(drag.before);
                self.mark_dirty();
            }
        }
        self.snap_preview = None;
        self.snap_guide_x = None;
        self.snap_guide_y = None;
    }

    // ------------------------------------------------------------------
    // Keyboard
    // ------------------------------------------------------------------

    /// Alias for [`key`].
    pub fn apply_key(&mut self, cfg: &mut Config, key: EditorKey) -> bool {
        self.key(cfg, key)
    }

    /// Applies an editor key. Returns true when it changed something that must be saved.
    pub fn key(&mut self, cfg: &mut Config, key: EditorKey) -> bool {
        if !self.active {
            return false;
        }
        match key {
            EditorKey::Escape => {
                self.active = false;
                self.drag = None;
                self.marquee = None;
                self.scale_drag = None;
                self.snap_preview = None;
                self.clamped_at = None;
                return false;
            }
            EditorKey::Tab | EditorKey::TabBack => {
                let current = self.primary().cloned();
                if let Some(id) = z_cycle(&self.bounds, current.as_deref(), key == EditorKey::TabBack)
                {
                    self.selected.clear();
                    self.selected.insert(id.to_string());
                }
                return false;
            }
            EditorKey::SelectAll => {
                self.selected = self.bounds.iter().map(|b| b.id.to_string()).collect();
                return false;
            }
            EditorKey::ToggleGrid => {
                cfg.hud.editor.show_grid = !cfg.hud.editor.show_grid;
                self.mark_dirty();
                return true;
            }
            EditorKey::ToggleSnap => {
                cfg.hud.editor.snap = !cfg.hud.editor.snap;
                self.mark_dirty();
                return true;
            }
            _ => {}
        }

        if self.selected.is_empty() {
            // Undo/redo still work with nothing selected: they restore the whole config.
            if matches!(key, EditorKey::Undo | EditorKey::Redo) {
                return self.apply_history(cfg, key == EditorKey::Undo);
            }
            return false;
        }

        let before = cfg.clone();
        let ids: Vec<String> = self.selected.iter().cloned().collect();
        match key {
            EditorKey::Reset => {
                for id in &ids {
                    if let Some(def) = ojbs_core::find(id) {
                        if let Some(m) = cfg.modules.get_mut(id) {
                            m.anchor = def.default_anchor;
                            m.dx = def.default_dx;
                            m.dy = def.default_dy;
                        }
                    }
                }
                self.undo.record(before);
                self.mark_dirty();
                true
            }
            EditorKey::Delete => {
                for id in &ids {
                    if let Some(m) = cfg.modules.get_mut(id) {
                        m.enabled = false;
                    }
                }
                self.undo.record(before);
                self.mark_dirty();
                true
            }
            EditorKey::Nudge { dx, dy } => {
                for id in &ids {
                    if let Some(m) = cfg.modules.get_mut(id) {
                        m.dx = m.dx.saturating_add(dx).clamp(-POSITION_LIMIT, POSITION_LIMIT);
                        m.dy = m.dy.saturating_add(dy).clamp(-POSITION_LIMIT, POSITION_LIMIT);
                    }
                }
                let sel_key: String = ids.join(",");
                let burst = self
                    .last_nudge_at
                    .map(|t| t.elapsed() <= Duration::from_millis(700))
                    .unwrap_or(false)
                    && self.last_nudge_selection == sel_key;
                if !burst {
                    self.undo.record(before);
                }
                self.last_nudge_at = Some(Instant::now());
                self.last_nudge_selection = sel_key;
                self.mark_dirty();
                true
            }
            EditorKey::Undo | EditorKey::Redo => {
                self.last_nudge_at = None;
                self.apply_history(cfg, key == EditorKey::Undo)
            }
            _ => false,
        }
    }

    fn apply_history(&mut self, cfg: &mut Config, undo: bool) -> bool {
        let changed = if undo {
            self.undo.undo(cfg)
        } else {
            self.undo.redo(cfg)
        };
        if changed {
            self.mark_dirty();
        }
        changed
    }

    // ------------------------------------------------------------------
    // Options panel
    // ------------------------------------------------------------------

    fn panel_x(&self) -> f32 {
        (self.canvas_w - PANEL_WIDTH.min(self.canvas_w)).max(0.0)
    }

    fn panel_hit(&self, x: f32, y: f32) -> Option<PanelAction> {
        self.panel_hits
            .iter()
            .find(|(_, (rx, ry, rw, rh))| x >= *rx && x <= rx + rw && y >= *ry && y <= ry + rh)
            .map(|(a, _)| *a)
    }

    fn rows(&self, cfg: &Config) -> Vec<PanelRow> {
        let Some(id) = self.primary() else {
            return Vec::new();
        };
        let Some(m) = cfg.module(id) else {
            return Vec::new();
        };
        let mut rows = vec![
            PanelRow {
                action: Some(PanelAction::ToggleEnabled),
                minus: None,
                plus: None,
                label: "enabled".into(),
                value: if m.enabled { "on".into() } else { "off".into() },
            },
            PanelRow {
                action: None,
                minus: Some(PanelAction::ScaleDown),
                plus: Some(PanelAction::ScaleUp),
                label: "scale".into(),
                value: format!("{:.2}", module_scale(m)),
            },
            PanelRow {
                action: Some(PanelAction::ToggleShadow),
                minus: None,
                plus: None,
                label: "textShadow".into(),
                value: on_off(m.option_bool("textShadow").unwrap_or(true)),
            },
            PanelRow {
                action: Some(PanelAction::ToggleBackground),
                minus: None,
                plus: None,
                label: "background".into(),
                value: on_off(m.option_bool("background").unwrap_or(true)),
            },
            PanelRow {
                action: Some(PanelAction::CycleAnchor),
                minus: None,
                plus: None,
                label: "anchor".into(),
                value: lunar_anchor(m).id().into(),
            },
            PanelRow {
                action: None,
                minus: Some(PanelAction::PanelIndexDown),
                plus: Some(PanelAction::PanelIndexUp),
                label: "panelIndex".into(),
                value: panel_index(m).to_string(),
            },
            PanelRow {
                action: None,
                minus: Some(PanelAction::NudgeX(-1)),
                plus: Some(PanelAction::NudgeX(1)),
                label: "x".into(),
                value: m.dx.to_string(),
            },
            PanelRow {
                action: None,
                minus: Some(PanelAction::NudgeY(-1)),
                plus: Some(PanelAction::NudgeY(1)),
                label: "y".into(),
                value: m.dy.to_string(),
            },
        ];
        // Keep the multi-select count visible without adding a row per module.
        if self.selected.len() > 1 {
            rows.push(PanelRow {
                action: None,
                minus: None,
                plus: None,
                label: "selected".into(),
                value: format!("{} modules", self.selected.len()),
            });
        }
        rows
    }

    fn apply_action(&mut self, cfg: &mut Config, action: PanelAction) {
        let ids: Vec<String> = self.selected.iter().cloned().collect();
        if ids.is_empty() {
            return;
        }
        if action == PanelAction::Reset {
            self.reset_selected_to_closest(cfg);
            return;
        }
        let range = scale_range(cfg.hud.editor.scale_min, cfg.hud.editor.scale_max);
        let step = cfg.hud.editor.scale_step.max(0.001);
        let hud_scale = cfg.hud.scale;
        // One click flips every selected module: enable all unless they all are enabled.
        let enable_target = ids
            .iter()
            .filter_map(|id| cfg.module(id))
            .any(|m| !m.enabled);
        let before = cfg.clone();
        for id in &ids {
            let Some(m) = cfg.modules.get_mut(id) else {
                continue;
            };
            match action {
                PanelAction::ToggleEnabled => m.enabled = enable_target,
                PanelAction::ScaleDown => {
                    self.rescale_about_pivot(id, m, -step * 5.0, range, hud_scale);
                }
                PanelAction::ScaleUp => {
                    self.rescale_about_pivot(id, m, step * 5.0, range, hud_scale);
                }
                PanelAction::ToggleShadow => toggle_bool_option(m, "textShadow", true),
                PanelAction::ToggleBackground => toggle_bool_option(m, "background", true),
                PanelAction::CycleAnchor => set_lunar_anchor(m, next_lunar_anchor(lunar_anchor(m))),
                PanelAction::Reset => {}
                PanelAction::PanelIndexDown => {
                    set_panel_index(m, panel_index(m).saturating_sub(1));
                }
                PanelAction::PanelIndexUp => {
                    set_panel_index(m, panel_index(m).saturating_add(1));
                }
                PanelAction::NudgeX(d) => {
                    m.dx = m.dx.saturating_add(d).clamp(-POSITION_LIMIT, POSITION_LIMIT);
                }
                PanelAction::NudgeY(d) => {
                    m.dy = m.dy.saturating_add(d).clamp(-POSITION_LIMIT, POSITION_LIMIT);
                }
            }
        }
        self.undo.record(before);
        self.dirty = true;
    }

    /// Changes one element's scale while keeping its anchor pivot where it is on
    /// screen, so the element grows away from the anchor edge instead of sliding off it
    /// (Lunar `scalePivot = origin - edgeRate * scale`).
    fn rescale_about_pivot(
        &self,
        id: &str,
        m: &mut ModuleConfig,
        delta: f32,
        range: (f32, f32),
        hud_scale: f32,
    ) {
        let (w, h) = self
            .bounds
            .iter()
            .find(|b| b.id == id)
            .map(|b| (b.w, b.h))
            .unwrap_or((140.0, 24.0));
        let a = lunar_anchor(m);
        let s0 = element_scale(hud_scale, m);
        let (x0, y0) = resolve_position(m, w, h, self.canvas_w, self.canvas_h, s0);
        let pivot = anchor_pivot(a, x0, y0, w, h, s0);
        set_scale(m, module_scale(m) + delta, range);
        let s1 = element_scale(hud_scale, m);
        let (w1, h1) = (w / s0 * s1, h / s0 * s1);
        let (x1, y1) = position_for_pivot(a, pivot, w1, h1, s1);
        set_position(m, x1, y1, w1, h1, self.canvas_w, self.canvas_h, s1);
    }

    // ------------------------------------------------------------------
    // Paint
    // ------------------------------------------------------------------

    /// Canvas size the last frame was drawn at; used by snap math between paints.
    pub fn set_canvas_size(&mut self, w: f32, h: f32) {
        self.canvas_w = w.max(1.0);
        self.canvas_h = h.max(1.0);
    }

    /// Draws the editor overlay above the HUD and rebuilds the panel hit map.
    pub fn paint(&mut self, canvas: &mut Canvas, cfg: &Config, bounds: &[ElementRect], s: f32) {
        self.set_canvas_size(canvas.width() as f32, canvas.height() as f32);
        self.bounds = bounds.to_vec();
        self.panel_hits.clear();
        self.element_hits.clear();
        if !self.active {
            return;
        }
        let theme = &cfg.hud.theme;
        let cw = self.canvas_w;
        let ch = self.canvas_h;

        self.paint_grid(canvas, cfg);
        self.paint_boxes(canvas, cfg, theme, s);
        self.paint_marquee(canvas, theme);
        self.paint_panel(canvas, cfg, theme, s, cw, ch);
        self.paint_cheatsheet(canvas, theme, s, ch);
    }

    fn paint_grid(&self, canvas: &mut Canvas, cfg: &Config) {
        if !cfg.hud.editor.show_grid {
            return;
        }
        let step = cfg.hud.editor.grid.max(1) as f32;
        let (cw, ch) = (self.canvas_w, self.canvas_h);
        let mut x = 0.0;
        let mut i = 0u32;
        while x < cw {
            let color = if i % 5 == 0 { GRID_MAJOR } else { GRID_COLOR };
            canvas.fill_rounded_rect(x, 0.0, 1.0, ch, 0.0, color);
            x += step;
            i += 1;
        }
        let mut y = 0.0;
        let mut j = 0u32;
        while y < ch {
            let color = if j % 5 == 0 { GRID_MAJOR } else { GRID_COLOR };
            canvas.fill_rounded_rect(0.0, y, cw, 1.0, 0.0, color);
            y += step;
            j += 1;
        }
    }

    fn paint_boxes(&self, canvas: &mut Canvas, cfg: &Config, theme: &Theme, s: f32) {
        let px = (10.0 * s).clamp(8.0, 13.0);
        for b in &self.bounds {
            let selected = self.is_selected(b.id);
            let hovered = self.hover.as_deref() == Some(b.id);
            let color = if selected {
                theme.accent
            } else if hovered {
                HOVER_COLOR
            } else {
                BOX_COLOR
            };
            let thickness = if selected { 2.0 } else { 1.0 };
            canvas.stroke_rounded_rect(b.x, b.y, b.w, b.h, 3.0, thickness, color);
            if cfg.hud.editor.show_labels {
                let label = format!("{} {}", b.id, module_offset(cfg, b.id));
                let tw = canvas.text_width(&label, px);
                let lh = canvas.line_height(px);
                let lx = b.x.clamp(0.0, (self.canvas_w - tw - 6.0).max(0.0));
                let ly = (b.y - lh - 3.0).max(0.0);
                canvas.fill_rounded_rect(lx - 2.0, ly - 1.0, tw + 4.0, lh + 2.0, 2.0, [8, 10, 14, 190]);
                canvas.draw_text(lx, ly, &label, px, if selected { theme.accent } else { theme.text_dim });
            }
        }
        if let Some(p) = self.snap_preview {
            canvas.stroke_rounded_rect(p.x, p.y, p.w, p.h, 3.0, 1.0, [theme.accent[0], theme.accent[1], theme.accent[2], 170]);
            let (cx, cy) = p.center();
            canvas.fill_rounded_rect(cx - 0.5, p.y, 1.0, p.h, 0.0, [theme.accent[0], theme.accent[1], theme.accent[2], 110]);
            canvas.fill_rounded_rect(p.x, cy - 0.5, p.w, 1.0, 0.0, [theme.accent[0], theme.accent[1], theme.accent[2], 110]);
        }
        // Lunar's 5x5 aqua scale grip on the primary selection.
        if let Some(b) = self
            .primary()
            .and_then(|id| self.bounds.iter().find(|b| b.id == id))
        {
            let (hx, hy, hw, hh) = scale_handle_rect(b);
            canvas.fill_rounded_rect(hx, hy, hw, hh, 0.0, SCALE_HANDLE_COLOR);
        }
    }

    fn paint_marquee(&self, canvas: &mut Canvas, theme: &Theme) {
        let Some(m) = self.marquee.as_ref() else {
            return;
        };
        let (x, w) = if m.start_x <= m.cur_x {
            (m.start_x, m.cur_x - m.start_x)
        } else {
            (m.cur_x, m.start_x - m.cur_x)
        };
        let (y, h) = if m.start_y <= m.cur_y {
            (m.start_y, m.cur_y - m.start_y)
        } else {
            (m.cur_y, m.start_y - m.cur_y)
        };
        let fill = [theme.accent[0], theme.accent[1], theme.accent[2], 36];
        canvas.fill_rounded_rect(x, y, w, h, 0.0, fill);
        canvas.stroke_rounded_rect(x, y, w, h, 0.0, 1.0, theme.accent);
    }

    fn paint_panel(&mut self, canvas: &mut Canvas, cfg: &Config, theme: &Theme, s: f32, cw: f32, ch: f32) {
        let w = PANEL_WIDTH.min(cw);
        let x = cw - w;
        let mut bg = theme.panel;
        bg[3] = bg[3].max(210);
        canvas.fill_rounded_rect(x, 0.0, w, ch, 0.0, bg);
        canvas.fill_rounded_rect(x, 0.0, 1.0, ch, 0.0, theme.border);

        let px = (12.0 * s).clamp(9.0, 14.0);
        let dim = (10.0 * s).clamp(8.0, 12.0);
        let value_px = (crate::lunar_fonts::VALUE_PX * s).clamp(9.0, 14.0);
        let pad = 12.0;
        // Lunar chrome: settings icon + Raleway label for the panel title.
        if let Some(icon) = icon_image("settings") {
            canvas.draw_rgba(x + pad, 12.0, 16.0, 16.0, icon);
            canvas.draw_text_face(x + pad + 20.0, 14.0, "HUD EDITOR", px, theme.accent, FontFace::Label);
        } else {
            canvas.draw_text_face(x + pad, 14.0, "HUD EDITOR", px, theme.accent, FontFace::Label);
        }
        let hint = "F8 toggle  Esc close";
        canvas.draw_text_face(x + pad, 32.0, hint, dim, theme.text_dim, FontFace::Label);

        let mut ry = PANEL_TOP;
        let row_x = x + pad;
        let row_w = w - pad * 2.0;
        let rows = self.rows(cfg);
        if rows.is_empty() {
            self.paint_element_list(canvas, cfg, theme, x, pad, row_w);
            return;
        }
        for row in rows {
            let rect = (row_x, ry, row_w, ROW_H - 4.0);
            let mut row_bg = theme.key;
            row_bg[3] = 90;
            canvas.fill_rounded_rect(row_x, ry, row_w, ROW_H - 4.0, 3.0, row_bg);
            canvas.draw_text_face(row_x + 6.0, ry + 5.0, &row.label, px, theme.text, FontFace::Label);
            let steppers =
                22.0 * f32::from(row.minus.is_some()) + 22.0 * f32::from(row.plus.is_some());
            let vw = canvas.text_width_face(&row.value, value_px, FontFace::Value);
            canvas.draw_text_face(
                row_x + row_w - 6.0 - steppers - vw,
                ry + 5.0,
                &row.value,
                value_px,
                theme.text_dim,
                FontFace::Value,
            );

            let mut bx = row_x + row_w - 6.0;
            if let Some(action) = row.plus {
                let r = (bx - 20.0, ry + 2.0, 20.0, ROW_H - 8.0);
                canvas.fill_rounded_rect(r.0, r.1, r.2, r.3, 2.0, theme.accent);
                canvas.draw_text_vcenter_centered(r.0 + r.2 * 0.5, r.1 + r.3 * 0.5, "+", px, [255, 255, 255, 255]);
                self.panel_hits.push((action, r));
                bx -= 22.0;
            }
            if let Some(action) = row.minus {
                let r = (bx - 20.0, ry + 2.0, 20.0, ROW_H - 8.0);
                canvas.fill_rounded_rect(r.0, r.1, r.2, r.3, 2.0, theme.key);
                canvas.stroke_rounded_rect(r.0, r.1, r.2, r.3, 2.0, 1.0, theme.border);
                canvas.draw_text_vcenter_centered(r.0 + r.2 * 0.5, r.1 + r.3 * 0.5, "-", px, theme.text);
                self.panel_hits.push((action, r));
            }
            if let Some(action) = row.action {
                self.panel_hits.push((action, rect));
            }
            ry += ROW_H;
        }
        canvas.draw_text(x + pad, ry + 8.0, "Ctrl+Z undo  Ctrl+Y redo", dim, theme.text_dim);
        canvas.draw_text(x + pad, ry + 22.0, "R reset  Del disable", dim, theme.text_dim);
        canvas.draw_text(
            x + pad,
            ry + 36.0,
            &format!("undo {}", self.undo.depth()),
            dim,
            theme.text_dim,
        );
    }

    /// Lunar-style element list shown when nothing is selected: one row per drawn
    /// element with its feature icon, Raleway name, toggle pill and anchor chip. Rows
    /// are clickable to select that element.
    fn paint_element_list(
        &mut self,
        canvas: &mut Canvas,
        cfg: &Config,
        theme: &Theme,
        x: f32,
        pad: f32,
        row_w: f32,
    ) {
        let row_x = x + pad;
        let mut ry = PANEL_TOP;
        let ch = self.canvas_h;
        for b in &self.bounds {
            if ry + ROW_HEIGHT > ch - 8.0 {
                break;
            }
            let Some(m) = cfg.module(b.id) else {
                continue;
            };
            let name = ojbs_core::find(b.id)
                .map(|d| d.name)
                .or_else(|| crate::hud_extras::extra_def(b.id).map(|d| d.name))
                .unwrap_or(b.id);
            let anchor = lunar_anchor(m).id();
            let row = ElementRow {
                id: b.id,
                name,
                enabled: m.enabled,
                anchor,
            };
            let style = crate::hud_style::HudStyle::from_config(cfg, m);
            draw_element_row(
                canvas,
                &style,
                theme.accent,
                &row,
                row_x,
                ry,
                row_w,
                ROW_HEIGHT,
                1.0,
            );
            self.element_hits
                .push((b.id.to_string(), (row_x, ry, row_w, ROW_HEIGHT)));
            ry += ROW_HEIGHT + 2.0;
        }
        if self.bounds.is_empty() {
            canvas.draw_text_face(row_x, ry, "no elements on screen", 11.0, theme.text_dim, FontFace::Label);
        } else {
            canvas.draw_text_face(
                row_x,
                ry + 4.0,
                "click a row to edit it",
                10.0,
                theme.text_dim,
                FontFace::Label,
            );
        }
    }

    fn paint_cheatsheet(&self, canvas: &mut Canvas, theme: &Theme, s: f32, ch: f32) {
        let px = (10.0 * s).clamp(8.0, 12.0);
        let lines = [
            "drag move   Ctrl+click multi   marquee empty space",
            "Tab z-cycle   arrows nudge   Shift x10",
            "G grid   S snap   R reset   Del disable   F8/Esc close",
        ];
        let mut y = (ch - 18.0 * lines.len() as f32 - 10.0).max(0.0);
        for line in lines {
            let tw = canvas.text_width(line, px);
            canvas.fill_rounded_rect(6.0, y - 1.0, tw + 8.0, 16.0, 3.0, [8, 10, 14, 170]);
            canvas.draw_text(10.0, y, line, px, theme.text_dim);
            y += 18.0;
        }
    }
}

fn on_off(v: bool) -> String {
    if v {
        "on".into()
    } else {
        "off".into()
    }
}

fn module_offset(cfg: &Config, id: &str) -> String {
    match cfg.module(id) {
        Some(m) => format!("[{},{}]", m.dx, m.dy),
        None => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hud::LunarAnchor;

    fn rect(id: &'static str, x: f32, y: f32, w: f32, h: f32) -> ElementRect {
        ElementRect { id, x, y, w, h }
    }

    fn canvas() -> Canvas {
        let bytes = [
            r"C:\Windows\Fonts\consolab.ttf",
            r"C:\Windows\Fonts\segoeuib.ttf",
            r"C:\Windows\Fonts\segoeui.ttf",
        ]
        .iter()
        .find_map(|p| std::fs::read(p).ok())
        .expect("system font");
        Canvas::new(1280, 720, &bytes).unwrap()
    }

    /// Opens the editor with two boxes on the canvas.
    fn open() -> Editor {
        let mut ed = Editor::default();
        ed.bounds = vec![
            rect("fps", 100.0, 100.0, 80.0, 24.0),
            rect("cps", 300.0, 100.0, 80.0, 24.0),
        ];
        ed.set_canvas_size(1280.0, 720.0);
        ed.set_active(true);
        ed
    }

    fn count_painted(c: &Canvas) -> usize {
        c.pixels().iter().filter(|&&p| p != 0).count()
    }

    fn painted_in(c: &Canvas, x0: usize, y0: usize, x1: usize, y1: usize) -> usize {
        let mut n = 0;
        for y in y0..y1.min(c.height() as usize) {
            for x in x0..x1.min(c.width() as usize) {
                if c.pixels()[y * c.width() as usize + x] != 0 {
                    n += 1;
                }
            }
        }
        n
    }

    #[test]
    fn hit_test_prefers_the_topmost_box() {
        let boxes = [
            rect("fps", 10.0, 10.0, 100.0, 40.0),
            rect("cps", 50.0, 20.0, 100.0, 40.0),
        ];
        // Overlap belongs to the last-drawn box.
        assert_eq!(hit_test(&boxes, 60.0, 30.0, 0.0), Some(1));
        assert_eq!(hit_test(&boxes, 15.0, 15.0, 0.0), Some(0));
        assert_eq!(hit_test(&boxes, 500.0, 500.0, 0.0), None);
        // Edges count as inside; zero-size boxes never hit.
        assert_eq!(hit_test(&boxes, 10.0, 10.0, 0.0), Some(0));
        assert_eq!(hit_test(&[rect("x", 10.0, 10.0, 0.0, 10.0)], 10.0, 15.0, 0.0), None);
        // Padding widens the grab area without moving the box.
        assert_eq!(hit_test(&boxes, 6.0, 12.0, 8.0), Some(0));
        assert_eq!(hit_test(&boxes, 6.0, 12.0, 0.0), None);
    }

    #[test]
    fn snap_rounds_to_the_grid_and_survives_a_zero_grid() {
        assert_eq!(snap_value(0.0, 8), 0.0);
        assert_eq!(snap_value(3.0, 8), 0.0);
        assert_eq!(snap_value(4.0, 8), 8.0);
        assert_eq!(snap_value(13.0, 8), 16.0);
        assert_eq!(snap_value(-5.0, 8), -8.0);
        assert_eq!(snap_value(13.6, 0), 14.0, "zero grid rounds to whole pixels");
        assert_eq!(snap_value(f32::NAN, 8), 0.0);
    }

    #[test]
    fn z_cycle_walks_the_stack_and_wraps() {
        let boxes = [rect("a", 0.0, 0.0, 10.0, 10.0), rect("b", 0.0, 0.0, 10.0, 10.0), rect("c", 0.0, 0.0, 10.0, 10.0)];
        assert_eq!(z_cycle(&boxes, None, false), Some("a"));
        assert_eq!(z_cycle(&boxes, Some("a"), false), Some("b"));
        assert_eq!(z_cycle(&boxes, Some("c"), false), Some("a"));
        assert_eq!(z_cycle(&boxes, Some("a"), true), Some("c"));
        assert_eq!(z_cycle(&boxes, None, true), Some("c"));
        assert_eq!(z_cycle(&[], None, false), None);
        // A stale selection starts from the top of the stack.
        assert_eq!(z_cycle(&boxes, Some("ghost"), false), Some("a"));
    }

    #[test]
    fn marquee_selects_intersecting_boxes_in_any_drag_direction() {
        let boxes = [
            rect("a", 10.0, 10.0, 20.0, 20.0),
            rect("b", 100.0, 100.0, 20.0, 20.0),
        ];
        assert_eq!(marquee_selection(&boxes, 0.0, 0.0, 40.0, 40.0), vec!["a"]);
        assert_eq!(marquee_selection(&boxes, 40.0, 40.0, 0.0, 0.0), vec!["a"]);
        assert_eq!(marquee_selection(&boxes, 0.0, 0.0, 200.0, 200.0), vec!["a", "b"]);
        assert!(marquee_selection(&boxes, 200.0, 200.0, 300.0, 300.0).is_empty());
    }

    #[test]
    fn set_position_inverts_resolve_for_every_anchor() {
        for anchor in LunarAnchor::ALL {
            for scale in [0.5f32, 1.0, 1.75, 2.0, 4.0] {
                let mut m = ModuleConfig::from_def(ojbs_core::find("fps").unwrap());
                set_lunar_anchor(&mut m, anchor);
                let (w, h) = (80.0 * scale, 24.0 * scale);
                set_position(&mut m, 123.0, 45.0, w, h, 1280.0, 720.0, scale);
                let (x, y) = resolve_position(&m, w, h, 1280.0, 720.0, scale);
                assert!(
                    (x - 123.0).abs() <= 0.5 && (y - 45.0).abs() <= 0.5,
                    "{anchor:?} at scale {scale}: ({x}, {y}) != (123, 45)"
                );
            }
        }
    }

    #[test]
    fn undo_depth_is_lunar_fifty() {
        assert_eq!(UNDO_DEPTH, 50);
        let mut stack = UndoStack::default();
        for _ in 0..UNDO_DEPTH {
            stack.record(Config::new());
        }
        assert_eq!(stack.depth(), 50);
        stack.record(Config::new());
        assert_eq!(stack.depth(), 50, "the oldest snapshot is dropped at 50");
    }

    #[test]
    fn scale_grip_drag_scales_about_the_pivot_and_records_one_undo() {
        let mut cfg = Config::new();
        set_lunar_anchor(cfg.modules.get_mut("fps").unwrap(), LunarAnchor::TopLeft);
        let mut ed = open();
        // Put the real resolved fps box on the canvas so the grip sits where it is drawn.
        let (bx, by) = resolve_position(cfg.module("fps").unwrap(), 80.0, 24.0, 1280.0, 720.0, 1.0);
        ed.bounds = vec![rect("fps", bx, by, 80.0, 24.0), rect("cps", 300.0, 100.0, 80.0, 24.0)];
        ed.mouse_down(&mut cfg, bx + 20.0, by + 10.0, Modifiers::default());
        ed.mouse_up();
        let b = ed.bounds[0];
        let (hx, hy, hw, hh) = scale_handle_rect(&b);
        let (gx, gy) = (hx + hw * 0.5, hy + hh * 0.5);
        let s0 = effective_scale(&cfg, "fps");
        let pivot = anchor_pivot(LunarAnchor::TopLeft, b.x, b.y, b.w, b.h, s0);

        // Below the dead zone: no scale change, no undo step.
        ed.mouse_down(&mut cfg, gx, gy, Modifiers::default());
        ed.mouse_move(&mut cfg, gx + 0.2, gy + 0.2);
        ed.mouse_up();
        assert_eq!(module_scale(cfg.module("fps").unwrap()), 1.0);
        assert_eq!(ed.undo.depth(), 0);

        // Dragging away from the pivot grows the scale and keeps the pivot fixed.
        ed.mouse_down(&mut cfg, gx, gy, Modifiers::default());
        ed.mouse_move(&mut cfg, gx + 10.0, gy + 10.0);
        ed.mouse_up();
        let s1 = effective_scale(&cfg, "fps");
        assert!(s1 > s0, "scale grew from {s0} to {s1}");
        assert_eq!(ed.undo.depth(), 1, "one grip drag is one undo step");
        let (w1, h1) = (b.w / s0 * s1, b.h / s0 * s1);
        let (x1, y1) = resolve_position(cfg.module("fps").unwrap(), w1, h1, 1280.0, 720.0, s1);
        let p1 = anchor_pivot(LunarAnchor::TopLeft, x1, y1, w1, h1, s1);
        assert!(
            (p1.0 - pivot.0).abs() <= 0.5 && (p1.1 - pivot.1).abs() <= 0.5,
            "pivot {pivot:?} moved to {p1:?}"
        );
    }


    #[test]
    fn panel_scale_keeps_the_anchor_pivot_fixed() {
        let mut cfg = Config::new();
        let mut ed = open();
        ed.mouse_down(&mut cfg, 120.0, 110.0, Modifiers::default());
        ed.mouse_up();
        let (w, h) = (80.0, 24.0);
        let s0 = effective_scale(&cfg, "fps");
        let (x0, y0) = resolve_position(cfg.module("fps").unwrap(), w, h, 1280.0, 720.0, s0);
        let p0 = anchor_pivot(LunarAnchor::TopRight, x0, y0, w, h, s0);
        ed.apply_action(&mut cfg, PanelAction::ScaleUp);
        let s1 = effective_scale(&cfg, "fps");
        assert!(s1 > s0, "scale grew");
        let (w1, h1) = (w / s0 * s1, h / s0 * s1);
        let (x1, y1) = resolve_position(cfg.module("fps").unwrap(), w1, h1, 1280.0, 720.0, s1);
        let p1 = anchor_pivot(LunarAnchor::TopRight, x1, y1, w1, h1, s1);
        assert!(
            (p1.0 - p0.0).abs() <= 0.5 && (p1.1 - p0.1).abs() <= 0.5,
            "pivot {p0:?} moved to {p1:?}"
        );
    }

    #[test]
    fn hud_only_extra_modules_drag_with_their_config_row() {
        let mut cfg = Config::new();
        crate::hud_extras::ensure_config_rows(&mut cfg);
        cfg.modules.get_mut("custom-text").unwrap().enabled = true;
        let before = cfg.module("custom-text").unwrap().clone();
        let mut ed = open();
        ed.bounds = vec![rect("custom-text", 100.0, 100.0, 80.0, 24.0)];

        ed.mouse_down(&mut cfg, 120.0, 110.0, Modifiers::default());
        ed.mouse_move(&mut cfg, 140.0, 130.0);
        ed.mouse_up();

        let after = cfg.module("custom-text").unwrap();
        assert_ne!(
            (after.dx, after.dy),
            (before.dx, before.dy),
            "an extra module has a config row and must move like a core one"
        );
        assert_eq!(ed.undo.depth(), 1, "one drag is one undo step");
    }

    #[test]
    fn clamp_all_pulls_hud_only_extra_rows_back_into_view() {
        let mut cfg = Config::new();
        crate::hud_extras::ensure_config_rows(&mut cfg);
        let row = cfg.modules.get_mut("custom-text").unwrap();
        row.enabled = true;
        row.dx = 5000;
        let mut ed = Editor::default();
        ed.set_canvas_size(1280.0, 720.0);
        ed.set_active(true);

        assert!(ed.clamp_all(&mut cfg, 1280.0, 720.0), "the extra was off-screen");
        let s = effective_scale(&cfg, "custom-text");
        let (x, _) = resolve_position(
            cfg.module("custom-text").unwrap(),
            140.0,
            24.0,
            1280.0,
            720.0,
            s,
        );
        assert!(x <= 1280.0 - 140.0, "extra clamped on screen, got {x}");
        assert_eq!(ed.undo.depth(), 1, "one clamp gesture is one snapshot");
    }

    #[test]
    fn snap_axis_centers_and_edges() {
        let bounds = [rect("other", 100.0, 100.0, 40.0, 20.0)];
        let (adj, guide) = snap_axis(98.0, 40.0, 1280.0, &bounds, "self", true);
        assert!(guide.is_some());
        // edge within 2 px
        assert!(adj.abs() <= 2.0);
    }

    #[test]
    fn search_elements_filters_case_insensitively() {
        let mut ed = open();
        assert_eq!(ed.search_elements("FP"), vec!["fps"]);
        assert_eq!(ed.search_elements(""), vec!["fps", "cps"]);
    }

    #[test]
    fn measurement_returns_gaps() {
        let mut ed = open();
        let m = ed.measurement("fps").unwrap();
        assert!(m.left >= 0.0 && m.right >= 0.0);
    }

    #[test]
    fn reset_selected_to_closest_records_undo() {
        let mut cfg = Config::new();
        let mut ed = open();
        ed.mouse_down(&mut cfg, 120.0, 110.0, Modifiers::default());
        ed.mouse_up();
        cfg.modules.get_mut("fps").unwrap().dx = 50;
        let before = cfg.module("fps").unwrap().dx;
        assert!(ed.reset_selected_to_closest(&mut cfg));
        assert_eq!(cfg.module("fps").unwrap().dx, 0);
        assert!(ed.undo.depth() >= 1);
        let _ = before;
    }

    #[test]
    fn nudge_burst_coalesces_within_window() {
        let mut cfg = Config::new();
        let mut ed = open();
        ed.mouse_down(&mut cfg, 120.0, 110.0, Modifiers::default());
        ed.mouse_up();
        ed.key(&mut cfg, EditorKey::Nudge { dx: 1, dy: 0 });
        ed.key(&mut cfg, EditorKey::Nudge { dx: 1, dy: 0 });
        assert_eq!(ed.undo.depth(), 1, "two nudges coalesce into one undo step");
    }

    #[test]
    fn clamp_all_is_one_undo_step_for_the_whole_gesture() {
        let mut cfg = Config::new();
        cfg.hud.scale = 2.0;
        cfg.modules.get_mut("fps").unwrap().dx = 5000;
        cfg.modules.get_mut("cps").unwrap().dx = 5000;
        let fps_before = cfg.module("fps").unwrap().clone();
        let cps_before = cfg.module("cps").unwrap().clone();
        let mut ed = Editor::default();
        ed.bounds = vec![rect("fps", 0.0, 0.0, 80.0, 24.0), rect("cps", 0.0, 0.0, 80.0, 24.0)];
        ed.set_canvas_size(1280.0, 720.0);
        ed.set_active(true);
        assert!(ed.clamp_all(&mut cfg, 1280.0, 720.0));
        assert_eq!(ed.undo.depth(), 1, "one clamp gesture is one snapshot");
        // Both modules were pulled back inside the canvas at their render scale.
        for id in ["fps", "cps"] {
            let s = effective_scale(&cfg, id);
            let (x, _) = resolve_position(cfg.module(id).unwrap(), 80.0, 24.0, 1280.0, 720.0, s);
            assert!((PAD..=1280.0 - 80.0 - PAD).contains(&x), "{id} at {x}");
        }
        ed.key(&mut cfg, EditorKey::Undo);
        assert_eq!(cfg.module("fps").unwrap().dx, fps_before.dx);
        assert_eq!(cfg.module("cps").unwrap().dx, cps_before.dx);
    }

    #[test]
    fn clamp_pulls_off_screen_modules_into_view_and_is_idempotent() {
        let mut m = ModuleConfig::from_def(ojbs_core::find("fps").unwrap());
        set_lunar_anchor(&mut m, LunarAnchor::TopLeft);
        m.dx = 5000;
        m.dy = -400;
        assert!(clamp_module(&mut m, 80.0, 24.0, 1280.0, 720.0, 1.0));
        let (x, y) = resolve_position(&m, 80.0, 24.0, 1280.0, 720.0, 1.0);
        assert_eq!((x, y), (1280.0 - 80.0 - PAD, PAD));
        assert!(!clamp_module(&mut m, 80.0, 24.0, 1280.0, 720.0, 1.0), "second clamp is a no-op");

        // A box bigger than the canvas pins at the padding edge.
        let mut huge = ModuleConfig::from_def(ojbs_core::find("fps").unwrap());
        set_lunar_anchor(&mut huge, LunarAnchor::BottomRight);
        huge.dx = 50;
        huge.dy = 50;
        assert!(clamp_module(&mut huge, 2000.0, 1000.0, 1280.0, 720.0, 1.0));
        let (x, y) = resolve_position(&huge, 2000.0, 1000.0, 1280.0, 720.0, 1.0);
        assert_eq!((x, y), (PAD, PAD));
    }

    #[test]
    fn opening_the_editor_requests_one_clamp_per_canvas_size() {
        let mut cfg = Config::new();
        cfg.modules.get_mut("fps").unwrap().dx = 5000;
        let mut ed = Editor::default();
        ed.bounds = vec![rect("fps", 100.0, 100.0, 80.0, 24.0)];
        ed.set_canvas_size(1280.0, 720.0);
        assert!(!ed.needs_clamp((1280, 720)), "closed editor never clamps");
        ed.set_active(true);
        assert!(ed.needs_clamp((1280, 720)), "opening requests a clamp");
        assert!(ed.clamp_all(&mut cfg, 1280.0, 720.0), "the off-screen module moved");
        assert!(!ed.needs_clamp((1280, 720)));
        assert!(ed.needs_clamp((800, 600)), "a resolution change re-clamps");
        ed.key(&mut cfg, EditorKey::Escape);
        assert!(!ed.needs_clamp((800, 600)));
    }

    #[test]
    fn scale_range_normalizes_hand_edited_limits() {
        assert_eq!(scale_range(0.25, 5.0), (0.25, 5.0));
        assert_eq!(scale_range(2.0, 1.0), (1.0, 2.0), "inverted range is swapped");
        assert_eq!(scale_range(0.0, 99.0), (MIN_SCALE, MAX_SCALE), "out of range is clamped");
        assert_eq!(scale_range(f32::NAN, 1.0), (MIN_SCALE, 1.0));
    }

    #[test]
    fn undo_stack_is_grouped_capped_and_clears_redo_on_record() {
        let mut cfg = Config::new();
        let base = cfg.clone();
        let mut stack = UndoStack::default();
        for i in 0..(UNDO_DEPTH + 10) {
            stack.record(cfg.clone());
            cfg.hud.scale = 1.0 + i as f32 * 0.01;
        }
        assert_eq!(stack.depth(), UNDO_DEPTH, "oldest snapshots are dropped");
        assert!(stack.undo(&mut cfg));
        let undone = cfg.clone();
        assert!(stack.redo(&mut cfg));
        assert_eq!(cfg.hud.scale, 1.0 + (UNDO_DEPTH + 9) as f32 * 0.01);
        // A new edit clears the redo branch.
        stack.record(cfg.clone());
        assert!(!stack.redo(&mut cfg));
        assert_eq!(undone.hud.scale, 1.0 + (UNDO_DEPTH + 8) as f32 * 0.01);
        // Undo all the way empties the stack and then reports no change.
        let mut fresh = base;
        while stack.undo(&mut fresh) {}
        assert!(!stack.undo(&mut fresh));
    }

    #[test]
    fn debounce_fires_250ms_after_the_last_mark() {
        let t0 = Instant::now();
        let mut d = Debounce::default();
        assert!(!d.due(t0));
        d.mark(t0);
        assert!(!d.due(t0 + Duration::from_millis(200)));
        assert!(d.due(t0 + Duration::from_millis(260)));
        assert!(!d.due(t0 + Duration::from_millis(600)), "fires once");
        d.mark(t0);
        d.mark(t0 + Duration::from_millis(200));
        assert!(!d.due(t0 + Duration::from_millis(300)), "later edit restarts the wait");
        assert!(d.due(t0 + Duration::from_millis(460)));
    }

    #[test]
    fn click_selects_ctrl_click_toggles_and_drag_moves_the_group() {
        let mut cfg = Config::new();
        let fps = cfg.module("fps").unwrap().clone();
        let cps = cfg.module("cps").unwrap().clone();
        let mut ed = open();

        ed.mouse_down(&mut cfg, 120.0, 110.0, Modifiers::default());
        assert!(ed.is_selected("fps"));
        ed.mouse_up();
        assert_eq!(ed.undo.depth(), 0, "a click without movement records no undo step");
        assert!(!ed.take_dirty());

        // Ctrl+click adds the second box.
        ed.mouse_down(&mut cfg, 320.0, 110.0, Modifiers { ctrl: true, shift: false });
        ed.mouse_up();
        assert!(ed.is_selected("fps") && ed.is_selected("cps"));
        // Ctrl+click on a selected box removes it.
        ed.mouse_down(&mut cfg, 320.0, 110.0, Modifiers { ctrl: true, shift: false });
        ed.mouse_up();
        assert!(!ed.is_selected("cps"));

        // Group drag: select both, drag one, both move by the same delta.
        ed.mouse_down(&mut cfg, 320.0, 110.0, Modifiers { ctrl: true, shift: false });
        ed.mouse_up();
        ed.mouse_down(&mut cfg, 120.0, 110.0, Modifiers::default());
        ed.mouse_move(&mut cfg, 140.0, 130.0);
        ed.mouse_up();
        let fps_after = cfg.module("fps").unwrap();
        let cps_after = cfg.module("cps").unwrap();
        // Anchors point inward, so raw dx deltas have opposite signs on left/right anchors;
        // the invariant is that both boxes moved by the same screen-space delta.
        let (fb_x, fb_y) = resolve_position(&fps, 80.0, 24.0, 1280.0, 720.0, 1.0);
        let (fa_x, fa_y) = resolve_position(fps_after, 80.0, 24.0, 1280.0, 720.0, 1.0);
        let (cb_x, cb_y) = resolve_position(&cps, 80.0, 24.0, 1280.0, 720.0, 1.0);
        let (ca_x, ca_y) = resolve_position(cps_after, 80.0, 24.0, 1280.0, 720.0, 1.0);
        assert_eq!(fa_x - fb_x, ca_x - cb_x, "group drag shares the x delta");
        assert_eq!(fa_y - fb_y, ca_y - cb_y, "group drag shares the y delta");
        assert_ne!(fps_after.dx, fps.dx);
        assert_eq!(ed.undo.depth(), 1, "one drag is one undo step");
        assert!(ed.take_dirty());

        // Undo restores both modules in one step.
        ed.key(&mut cfg, EditorKey::Undo);
        assert_eq!(cfg.module("fps").unwrap().dx, fps.dx);
        assert_eq!(cfg.module("cps").unwrap().dx, cps.dx);
    }

    #[test]
    fn drag_below_the_threshold_does_nothing_and_snap_quantizes() {
        let mut cfg = Config::new();
        cfg.hud.editor.snap = true;
        cfg.hud.editor.grid = 8;
        let before = cfg.module("fps").unwrap().clone();
        let mut ed = open();

        ed.mouse_down(&mut cfg, 120.0, 110.0, Modifiers::default());
        ed.mouse_move(&mut cfg, 121.0, 111.0); // below the 3 px threshold
        assert_eq!(cfg.module("fps").unwrap().dx, before.dx);
        // 5 px of travel snaps the box to the 8 px grid.
        ed.mouse_move(&mut cfg, 125.0, 110.0);
        let moved = cfg.module("fps").unwrap();
        assert_ne!(moved.dx, before.dx);
        let (x, _) = resolve_position(moved, 80.0, 24.0, 1280.0, 720.0, 1.0);
        assert_eq!(x % 8.0, 0.0, "the dragged box lands on the grid");
        assert!(ed.snap_preview.is_some(), "snap preview is drawn while dragging");
        ed.mouse_up();
        assert!(ed.snap_preview.is_none());
    }

    #[test]
    fn snap_threshold_limits_the_grid_pull() {
        let mut cfg = Config::new();
        cfg.hud.editor.grid = 8;
        cfg.hud.editor.snap = true;
        cfg.hud.editor.snap_threshold = 1.0;
        let mut ed = open();
        let m = cfg.module("fps").unwrap().clone();
        let (x0, _) = resolve_position(&m, 80.0, 24.0, 1280.0, 720.0, 1.0);
        ed.mouse_down(&mut cfg, 120.0, 110.0, Modifiers::default());
        // 3 px of travel puts the box 3 px from the nearest grid line, over the 1 px limit.
        ed.mouse_move(&mut cfg, 123.0, 110.0);
        let (x1, _) = resolve_position(cfg.module("fps").unwrap(), 80.0, 24.0, 1280.0, 720.0, 1.0);
        assert_eq!(x1, x0 + 3.0, "no snap when the pull exceeds the threshold");
        ed.mouse_up();
    }

    #[test]
    fn marquee_on_empty_space_selects_and_ctrl_marquee_unions() {
        let mut cfg = Config::new();
        let mut ed = open();
        // A box under the marquee that was not selected before.
        ed.mouse_down(&mut cfg, 0.0, 400.0, Modifiers::default());
        ed.mouse_move(&mut cfg, 200.0, 90.0);
        ed.mouse_up();
        assert!(ed.is_selected("fps"), "marquee intersects fps");

        // Ctrl+marquee keeps the previous selection.
        ed.mouse_down(&mut cfg, 280.0, 0.0, Modifiers { ctrl: true, shift: false });
        ed.mouse_move(&mut cfg, 420.0, 200.0);
        ed.mouse_up();
        assert!(ed.is_selected("fps") && ed.is_selected("cps"));
    }

    #[test]
    fn nudge_saturates_instead_of_overflowing() {
        let mut cfg = Config::new();
        let mut ed = open();
        ed.mouse_down(&mut cfg, 120.0, 110.0, Modifiers::default());
        ed.mouse_up();

        // A hand-edited config can carry any i32; nudging past the edge must clamp.
        cfg.modules.get_mut("fps").unwrap().dx = i32::MAX;
        ed.key(&mut cfg, EditorKey::Nudge { dx: 1, dy: 0 });
        assert_eq!(cfg.module("fps").unwrap().dx, POSITION_LIMIT);

        cfg.modules.get_mut("fps").unwrap().dy = i32::MIN;
        ed.apply_action(&mut cfg, PanelAction::NudgeY(-1));
        assert_eq!(cfg.module("fps").unwrap().dy, -POSITION_LIMIT);
    }

    #[test]
    fn keyboard_actions_edit_selection_and_record_undo() {
        let mut cfg = Config::new();
        let default = cfg.module("fps").unwrap().clone();
        let mut ed = open();
        ed.mouse_down(&mut cfg, 120.0, 110.0, Modifiers::default());
        ed.mouse_up();

        // Nudge: 1 px, Shift handled by the caller as 10.
        ed.key(&mut cfg, EditorKey::Nudge { dx: 3, dy: -2 });
        assert_eq!(cfg.module("fps").unwrap().dx, default.dx + 3);
        // Reset.
        ed.key(&mut cfg, EditorKey::Reset);
        assert_eq!(cfg.module("fps").unwrap().dx, default.dx);
        assert_eq!(cfg.module("fps").unwrap().anchor, default.anchor);
        // Delete disables instead of removing.
        ed.key(&mut cfg, EditorKey::Delete);
        assert!(!cfg.module("fps").unwrap().enabled);
        assert!(cfg.module("fps").is_some());
        // Undo brings it back.
        ed.key(&mut cfg, EditorKey::Undo);
        assert!(cfg.module("fps").unwrap().enabled);

        // Tab cycles the z-stack.
        ed.selected.clear();
        ed.key(&mut cfg, EditorKey::Tab);
        assert!(ed.is_selected("fps"));
        ed.key(&mut cfg, EditorKey::Tab);
        assert!(ed.is_selected("cps"));
        ed.key(&mut cfg, EditorKey::TabBack);
        assert!(ed.is_selected("fps"));

        // Ctrl+A selects everything, Escape closes.
        ed.key(&mut cfg, EditorKey::SelectAll);
        assert_eq!(ed.selected.len(), 2);
        ed.key(&mut cfg, EditorKey::Escape);
        assert!(!ed.active);
    }

    #[test]
    fn panel_actions_toggle_scale_anchor_and_shadow() {
        let mut cfg = Config::new();
        let mut ed = open();
        ed.mouse_down(&mut cfg, 120.0, 110.0, Modifiers::default());
        ed.mouse_up();
        let start = lunar_anchor(cfg.module("fps").unwrap());
        assert_eq!(start, LunarAnchor::TopRight, "fps defaults to a top-right anchor");

        // One click walks the whole ten-anchor Lunar order and wraps back to the start.
        let mut walked = vec![start];
        for _ in 0..9 {
            ed.apply_action(&mut cfg, PanelAction::CycleAnchor);
            walked.push(lunar_anchor(cfg.module("fps").unwrap()));
        }
        let mut seen: Vec<&str> = walked.iter().map(|a| a.id()).collect();
        seen.sort_unstable();
        let mut all: Vec<&str> = LunarAnchor::ALL.iter().map(|a| a.id()).collect();
        all.sort_unstable();
        assert_eq!(seen, all, "ten clicks visit every anchor exactly once");
        ed.apply_action(&mut cfg, PanelAction::CycleAnchor);
        assert_eq!(lunar_anchor(cfg.module("fps").unwrap()), start);
        assert!(
            !cfg.module("fps").unwrap().options.contains_key("lunarAnchor"),
            "the canonical anchor stores no extra option"
        );
        // A non-canonical anchor round-trips through the options map.
        ed.apply_action(&mut cfg, PanelAction::CycleAnchor);
        let off_corner = next_lunar_anchor(start);
        assert_eq!(lunar_anchor(cfg.module("fps").unwrap()), off_corner);
        assert_eq!(
            cfg.module("fps").unwrap().option_str("lunarAnchor"),
            Some(off_corner.id())
        );

        // panelIndex steppers write the option and zero removes it.
        ed.apply_action(&mut cfg, PanelAction::PanelIndexUp);
        ed.apply_action(&mut cfg, PanelAction::PanelIndexUp);
        assert_eq!(panel_index(cfg.module("fps").unwrap()), 2);
        ed.apply_action(&mut cfg, PanelAction::PanelIndexDown);
        ed.apply_action(&mut cfg, PanelAction::PanelIndexDown);
        assert_eq!(panel_index(cfg.module("fps").unwrap()), 0);
        assert!(!cfg.module("fps").unwrap().options.contains_key("panelIndex"));

        ed.apply_action(&mut cfg, PanelAction::ScaleUp);
        assert!(module_scale(cfg.module("fps").unwrap()) > 1.0);
        for _ in 0..100 {
            ed.apply_action(&mut cfg, PanelAction::ScaleUp);
        }
        let (_, max) = scale_range(cfg.hud.editor.scale_min, cfg.hud.editor.scale_max);
        assert!(module_scale(cfg.module("fps").unwrap()) <= max);
        ed.apply_action(&mut cfg, PanelAction::ToggleShadow);
        assert_eq!(cfg.module("fps").unwrap().option_bool("textShadow"), Some(false));
        ed.apply_action(&mut cfg, PanelAction::ToggleShadow);
        assert_eq!(cfg.module("fps").unwrap().option_bool("textShadow"), Some(true));
    }

    #[test]
    fn editor_paints_grid_boxes_and_panel_only_when_active() {
        let mut c = canvas();
        let mut cfg = Config::new();
        let mut ed = Editor::default();
        let boxes = [rect("fps", 100.0, 100.0, 80.0, 24.0)];
        ed.set_canvas_size(1280.0, 720.0);
        ed.paint(&mut c, &cfg, &boxes, 1.0);
        assert_eq!(count_painted(&c), 0, "a closed editor paints nothing");

        ed.set_active(true);
        // Select a box so the panel has a module to edit.
        ed.mouse_down(&mut cfg, 120.0, 110.0, Modifiers::default());
        ed.mouse_up();
        ed.paint(&mut c, &cfg, &boxes, 1.0);
        assert!(count_painted(&c) > 5_000, "grid + box + panel paint");
        assert!(painted_in(&c, 96, 96, 190, 130) > 0, "the module box is outlined");
        assert!(
            painted_in(&c, 1010, 0, 1280, 400) > 2_000,
            "the options panel owns the right strip"
        );

        // The panel's hit map is live: clicking the enabled row flips the module.
        let rect = ed
            .panel_hits
            .iter()
            .find(|(a, _)| *a == PanelAction::ToggleEnabled)
            .map(|(_, r)| *r)
            .expect("enabled row is hit-testable");
        ed.mouse_down(&mut cfg, rect.0 + 2.0, rect.1 + 2.0, Modifiers::default());
        assert!(!cfg.module("fps").unwrap().enabled);
    }

    #[test]
    fn empty_selection_paints_lunar_element_rows_and_click_selects() {
        let mut c = canvas();
        let mut cfg = Config::new();
        let mut ed = Editor::default();
        ed.set_active(true);
        let boxes = [
            rect("fps", 100.0, 100.0, 80.0, 24.0),
            rect("clock", 100.0, 140.0, 90.0, 24.0),
        ];
        ed.paint(&mut c, &cfg, &boxes, 1.0);
        assert_eq!(ed.element_hits.len(), 2, "one Lunar row per element");
        let (id, (rx, ry, rw, rh)) = ed.element_hits[0].clone();
        assert_eq!(id, "fps");
        assert_eq!((rw, rh), (PANEL_WIDTH - 24.0, ROW_HEIGHT));
        assert!(painted_in(&c, rx as usize, ry as usize, (rx + rw) as usize, (ry + rh) as usize) > 50);

        // Clicking the first row selects that element; the panel switches to options.
        ed.mouse_down(&mut cfg, rx + 4.0, ry + 4.0, Modifiers::default());
        assert!(ed.is_selected("fps"));
        ed.paint(&mut c, &cfg, &boxes, 1.0);
        assert!(ed.element_hits.is_empty(), "selected element shows option rows");
    }
}

