//! HUD module trait and registry.
//!
//! Every implemented HUD module is registered here with its id, layout (anchor, offsets,
//! scale), shared style and a content provider. `TextHud` and `LinesHud` cover the common
//! panel shapes; bespoke modules (watermark, CPS, keystrokes, progress bars) register a
//! custom draw function while still living in the same registry.
//!
//! The registry is deliberately independent from `ojbs_core::REGISTRY`: the core table
//! owns config defaults, hotkeys and the full catalog, while this one only decides how an
//! implemented row is drawn. Layout, enable state and style still come from the config
//! row, so anchors, hotkeys and config files keep working unchanged.

use std::sync::OnceLock;

use ojbs_core::{format_clock, Config, GameState, InputState, LocalTime, ModuleConfig};

use crate::canvas::Canvas;
use crate::hud::{
    compass_direction, element_scale, format_day, format_fps, format_held_item,
    format_playtime, format_reach, format_velocity, format_xyz, lunar_anchor, LunarAnchor,
};
use crate::hud_cache::HudCache;
use crate::hud_extras::module_config;
use crate::hud_style::HudStyle;

/// Content returned by a module's provider for the current frame.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum HudContent {
    #[default]
    None,
    Text(String),
    Lines {
        title: Option<String>,
        lines: Vec<String>,
    },
}

/// A multi-line module's payload: an optional title row plus body rows.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct HudLines {
    pub title: Option<String>,
    pub lines: Vec<String>,
}

/// Per-frame inputs handed to content providers and custom draw functions.
pub struct HudContext<'a> {
    pub cfg: &'a Config,
    pub input: &'a mut InputState,
    pub now: std::time::Instant,
    pub local: LocalTime,
    pub state: Option<&'a GameState>,
    pub playtime_secs: u64,
}

/// Default config row for a module without a live config entry: the HUD-only row
/// first, then the embedded Lunar JSON for ids that port an element.
fn default_row(id: &str) -> Option<ModuleConfig> {
    crate::hud_extras::extra_def(id)
        .map(|d| d.module_config())
        .or_else(|| crate::lunar_defaults::module_config(id))
}

/// One HUD module: identity, config-backed layout/style and a content provider.
///
/// `draw` has a default implementation that renders `Text` and `Lines` content through
/// the shared text/line helpers; bespoke modules override it with a custom draw function.
pub trait HudModule: Send + Sync {
    fn id(&self) -> &'static str;

    /// True when the module's config row exists and is enabled. HUD-only modules
    /// without a row fall back to their declared default (off, like Lunar).
    fn enabled(&self, cfg: &Config) -> bool {
        match cfg.module(self.id()) {
            Some(m) => m.enabled,
            None => default_row(self.id())
                .map(|d| d.enabled)
                .unwrap_or(false),
        }
    }

    /// Effective Lunar anchor from the config row (explicit `lunarAnchor` option wins),
    /// or the HUD-only/Lunar JSON default when the id has no core row.
    fn anchor(&self, cfg: &Config) -> LunarAnchor {
        cfg.module(self.id())
            .map(lunar_anchor)
            .or_else(|| default_row(self.id()).map(|d| lunar_anchor(&d)))
            .unwrap_or_default()
    }

    /// Inward offsets `(dx, dy)` from the config row or the HUD-only/Lunar default.
    fn offsets(&self, cfg: &Config) -> (i32, i32) {
        cfg.module(self.id())
            .map(|m| (m.dx, m.dy))
            .or_else(|| default_row(self.id()).map(|d| (d.dx, d.dy)))
            .unwrap_or((0, 0))
    }

    /// Effective render scale: global HUD scale times the module's `scale` option.
    fn scale(&self, cfg: &Config) -> f32 {
        match cfg.module(self.id()) {
            Some(m) => element_scale(cfg.hud.scale, m),
            None => default_row(self.id())
                .map(|d| element_scale(cfg.hud.scale, &d))
                .unwrap_or(1.0),
        }
    }

    /// Shared panel style resolved from the config row (or the HUD-only/Lunar row).
    fn style(&self, cfg: &Config) -> HudStyle {
        match cfg.module(self.id()) {
            Some(m) => HudStyle::from_module_for(self.id(), m),
            None => default_row(self.id())
                .map(|d| HudStyle::from_module_for(self.id(), &d))
                .unwrap_or_default(),
        }
    }

    /// Content for this frame. `None` hides a module with no live data.
    fn content(&self, ctx: &mut HudContext<'_>) -> HudContent;

    /// Draws the module at its anchor. Returns `true` when the module was handled
    /// (registered modules never fall through to the placeholder panel).
    fn draw(
        &self,
        canvas: &mut Canvas,
        ctx: &mut HudContext<'_>,
        cache: &mut HudCache,
        s: f32,
    ) -> bool {
        let synthetic = ctx
            .cfg
            .module(self.id())
            .is_none()
            .then(|| module_config(ctx.cfg, self.id()))
            .flatten();
        let Some(m) = ctx.cfg.module(self.id()).or(synthetic.as_ref()) else {
            return true;
        };
        let style = HudStyle::from_module_for(self.id(), m);
        let style_rev = style.revision();
        match self.content(ctx) {
            HudContent::None => {}
            HudContent::Text(text) => {
                crate::hud::draw_text_hud(
                    canvas, cache, self.id(), m, &style, style_rev, &text, s,
                );
            }
            HudContent::Lines { title, lines } => {
                let accent = crate::hud_style::argb_to_rgba(crate::hud_style::ACCENT_ARGB);
                crate::hud::draw_lines_hud(
                    canvas,
                    cache,
                    self.id(),
                    m,
                    &style,
                    style_rev,
                    title.as_deref(),
                    &lines,
                    accent,
                    s,
                );
            }
        }
        true
    }
}

/// Content provider for a single-line text module.
pub type TextProvider = fn(&mut HudContext<'_>) -> Option<String>;

/// Content provider for a multi-line module.
pub type LinesProvider = fn(&mut HudContext<'_>) -> Option<HudLines>;

/// Custom draw function for a bespoke module.
pub type CustomDraw = fn(&mut Canvas, &mut HudContext<'_>, &mut HudCache, f32);

/// Single-line text module: shared panel chrome, one centred text line.
pub struct TextHud {
    id: &'static str,
    provider: TextProvider,
}

impl TextHud {
    pub const fn new(id: &'static str, provider: TextProvider) -> Self {
        Self { id, provider }
    }
}

impl HudModule for TextHud {
    fn id(&self) -> &'static str {
        self.id
    }

    fn content(&self, ctx: &mut HudContext<'_>) -> HudContent {
        match (self.provider)(ctx) {
            Some(text) => HudContent::Text(text),
            None => HudContent::None,
        }
    }
}

/// Multi-line module: optional accent title row plus body rows in the shared style.
pub struct LinesHud {
    id: &'static str,
    provider: LinesProvider,
}

impl LinesHud {
    pub const fn new(id: &'static str, provider: LinesProvider) -> Self {
        Self { id, provider }
    }
}

impl HudModule for LinesHud {
    fn id(&self) -> &'static str {
        self.id
    }

    fn content(&self, ctx: &mut HudContext<'_>) -> HudContent {
        match (self.provider)(ctx) {
            Some(lines) if lines.title.is_some() || !lines.lines.is_empty() => {
                HudContent::Lines {
                    title: lines.title,
                    lines: lines.lines,
                }
            }
            _ => HudContent::None,
        }
    }
}

/// Bespoke module whose drawing does not fit the text/line helpers.
pub struct CustomHud {
    id: &'static str,
    draw_fn: CustomDraw,
}

impl CustomHud {
    pub const fn new(id: &'static str, draw_fn: CustomDraw) -> Self {
        Self { id, draw_fn }
    }
}

impl HudModule for CustomHud {
    fn id(&self) -> &'static str {
        self.id
    }

    fn content(&self, _ctx: &mut HudContext<'_>) -> HudContent {
        HudContent::None
    }

    fn draw(
        &self,
        canvas: &mut Canvas,
        ctx: &mut HudContext<'_>,
        cache: &mut HudCache,
        s: f32,
    ) -> bool {
        (self.draw_fn)(canvas, ctx, cache, s);
        true
    }
}

/// An ordered set of HUD modules.
pub struct HudRegistry {
    modules: Vec<Box<dyn HudModule>>,
}

impl HudRegistry {
    pub fn new(modules: Vec<Box<dyn HudModule>>) -> Self {
        Self { modules }
    }

    pub fn len(&self) -> usize {
        self.modules.len()
    }

    pub fn is_empty(&self) -> bool {
        self.modules.is_empty()
    }

    pub fn iter(&self) -> impl Iterator<Item = &dyn HudModule> {
        self.modules.iter().map(|m| m.as_ref())
    }

    pub fn get(&self, id: &str) -> Option<&dyn HudModule> {
        self.modules
            .iter()
            .find(|m| m.id() == id)
            .map(|m| m.as_ref())
    }

    /// Module ids in registry declaration order.
    pub fn ids(&self) -> Vec<&'static str> {
        self.modules.iter().map(|m| m.id()).collect()
    }

    /// Enabled modules in registry order.
    pub fn enabled(&self, cfg: &Config) -> Vec<&dyn HudModule> {
        self.iter().filter(|m| m.enabled(cfg)).collect()
    }

    /// Enabled module ids in registry order.
    pub fn enabled_ids(&self, cfg: &Config) -> Vec<&'static str> {
        self.iter()
            .filter(|m| m.enabled(cfg))
            .map(|m| m.id())
            .collect()
    }

    /// Enabled modules sorted by `panelIndex` (unset last, stable ties), matching the
    /// draw stack order.
    pub fn ordered_enabled<'a>(&'a self, cfg: &Config) -> Vec<&'a dyn HudModule> {
        let mut list: Vec<(&dyn HudModule, u32, usize)> = self
            .iter()
            .enumerate()
            .filter(|(_, m)| m.enabled(cfg))
            .map(|(i, m)| {
                let index = cfg
                    .module(m.id())
                    .map(crate::hud::panel_index)
                    .unwrap_or(0);
                (m, index, i)
            })
            .collect();
        list.sort_by_key(|&(_, index, order)| (index == 0, index, order));
        list.into_iter().map(|(m, _, _)| m).collect()
    }
}

// ---------------------------------------------------------------------------
// Content providers (existing modules converted to the registry)
// ---------------------------------------------------------------------------

fn clock_text(ctx: &mut HudContext<'_>) -> Option<String> {
    let use_24h = ctx
        .cfg
        .module("clock")
        .and_then(|m| m.option_bool("use24h"))
        .unwrap_or(false);
    Some(format_clock(ctx.local, use_24h))
}

fn coordinates_text(ctx: &mut HudContext<'_>) -> Option<String> {
    let state = ctx.state.filter(|st| st.in_game)?;
    let labels = ctx
        .cfg
        .module("coordinates")
        .and_then(|m| m.option_bool("labels"))
        .unwrap_or(true);
    Some(format_xyz(state, labels))
}

fn direction_text(ctx: &mut HudContext<'_>) -> Option<String> {
    let state = ctx.state.filter(|st| st.in_game)?;
    let facing = compass_direction(state.yaw);
    Some(format!(
        "Facing {facing}  yaw {:.1} pitch {:.1}",
        state.yaw, state.pitch
    ))
}

fn fps_text(ctx: &mut HudContext<'_>) -> Option<String> {
    let state = ctx.state?;
    Some(format_fps(state.fps))
}

fn ping_text(ctx: &mut HudContext<'_>) -> Option<String> {
    let state = ctx.state?;
    let text = if state.ping >= 0 {
        format!("Ping {} ms", state.ping)
    } else {
        "Ping --".to_string()
    };
    Some(text)
}

fn armor_status_text(ctx: &mut HudContext<'_>) -> Option<String> {
    let state = ctx.state.filter(|st| st.in_game)?;
    let pct = (state.armor.clamp(0.0, 1.0) * 100.0).round() as i32;
    Some(format!("Armor {pct}%"))
}

fn saturation_text(ctx: &mut HudContext<'_>) -> Option<String> {
    let state = ctx.state.filter(|st| st.in_game)?;
    Some(format!(
        "Saturation {:.1}  Food {:.0}",
        state.saturation, state.food
    ))
}

fn potion_counter_text(ctx: &mut HudContext<'_>) -> Option<String> {
    let state = ctx.state.filter(|st| st.in_game)?;
    Some(format!("Potions {}", state.effects.len()))
}

fn day_counter_text(ctx: &mut HudContext<'_>) -> Option<String> {
    let state = ctx.state.filter(|st| st.in_game)?;
    Some(format_day(state.day))
}

fn server_address_text(ctx: &mut HudContext<'_>) -> Option<String> {
    let state = ctx.state.filter(|st| st.in_game && !st.server.is_empty())?;
    Some(format!("Server {}", state.server))
}

fn memory_text(ctx: &mut HudContext<'_>) -> Option<String> {
    let state = ctx.state.filter(|st| st.memory_total_mb > 0)?;
    let used = state.memory_used_mb.min(state.memory_total_mb);
    Some(format!("Mem {} / {} MB", used, state.memory_total_mb))
}

fn playtime_text(ctx: &mut HudContext<'_>) -> Option<String> {
    let _state = ctx.state.filter(|st| st.in_game)?;
    Some(format!("Playtime {}", format_playtime(ctx.playtime_secs)))
}

fn velocity_text(ctx: &mut HudContext<'_>) -> Option<String> {
    let state = ctx.state.filter(|st| st.in_game)?;
    Some(format_velocity(
        state.motion_x,
        state.motion_y,
        state.motion_z,
    ))
}

fn reach_text(ctx: &mut HudContext<'_>) -> Option<String> {
    let state = ctx.state.filter(|st| st.in_game)?;
    Some(format_reach(state.reach))
}

fn item_counter_text(ctx: &mut HudContext<'_>) -> Option<String> {
    let state = ctx.state.filter(|st| st.in_game)?;
    let text = format_held_item(&state.held_item, state.held_count);
    if text.is_empty() {
        None
    } else {
        Some(text)
    }
}

/// Hostile snapshots may carry hundreds of effects; the panel only ever shows what fits,
/// so the provider stops at this many before the draw pass applies the canvas cap.
const MAX_EFFECT_ROWS: usize = 128;

fn potion_effects_lines(ctx: &mut HudContext<'_>) -> Option<HudLines> {
    let state = ctx.state.filter(|st| st.in_game)?;
    if state.effects.is_empty() {
        return None;
    }
    let lines: Vec<String> = state
        .effects
        .iter()
        .take(MAX_EFFECT_ROWS)
        .map(|e| e.label())
        .collect();
    Some(HudLines { title: None, lines })
}

fn scoreboard_lines(ctx: &mut HudContext<'_>) -> Option<HudLines> {
    let state = ctx.state.filter(|st| st.in_game)?;
    let title = ojbs_core::game_state::clean_display_text(
        &state.sidebar_title,
        ojbs_core::game_state::MAX_SIDEBAR_TITLE_CHARS,
    );
    let lines: Vec<String> = state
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
    if lines.is_empty() {
        return None;
    }
    Some(HudLines {
        title: if title.is_empty() { None } else { Some(title) },
        lines,
    })
}

const MAX_LIST_TITLE_CHARS: usize = 64;

fn staff_list_lines(ctx: &mut HudContext<'_>) -> Option<HudLines> {
    let state = ctx.state.filter(|st| st.in_game)?;
    let title = ojbs_core::game_state::clean_display_text(
        ctx.cfg
            .module("staff_list")
            .and_then(|m| m.option_str("title"))
            .unwrap_or("Staff List"),
        MAX_LIST_TITLE_CHARS,
    );
    let lines: Vec<String> = state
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
    if lines.is_empty() {
        return None;
    }
    Some(HudLines {
        title: if title.is_empty() { None } else { Some(title) },
        lines,
    })
}

// ---------------------------------------------------------------------------
// Registry
// ---------------------------------------------------------------------------

fn base_modules() -> Vec<Box<dyn HudModule>> {
    vec![
        Box::new(CustomHud::new("watermark", crate::hud::draw_watermark_custom)),
        Box::new(TextHud::new("clock", clock_text)),
        Box::new(CustomHud::new("cps", crate::hud::draw_cps_custom)),
        Box::new(CustomHud::new("keystrokes", crate::hud::draw_keystrokes_custom)),
        Box::new(TextHud::new("coordinates", coordinates_text)),
        Box::new(TextHud::new("direction", direction_text)),
        Box::new(TextHud::new("fps", fps_text)),
        Box::new(TextHud::new("ping", ping_text)),
        Box::new(TextHud::new("armor-status", armor_status_text)),
        Box::new(LinesHud::new("potion-effects", potion_effects_lines)),
        Box::new(TextHud::new("saturation", saturation_text)),
        Box::new(TextHud::new("potion-counter", potion_counter_text)),
        Box::new(TextHud::new("day-counter", day_counter_text)),
        Box::new(TextHud::new("server-address", server_address_text)),
        Box::new(TextHud::new("memory", memory_text)),
        Box::new(TextHud::new("playtime", playtime_text)),
        Box::new(TextHud::new("velocity", velocity_text)),
        Box::new(TextHud::new("reach", reach_text)),
        Box::new(LinesHud::new("scoreboard", scoreboard_lines)),
        Box::new(LinesHud::new("staff_list", staff_list_lines)),
        Box::new(TextHud::new("item_counter", item_counter_text)),
        Box::new(CustomHud::new("xp_bar", crate::hud::draw_xp_bar_custom)),
        Box::new(CustomHud::new("food_bar", crate::hud::draw_food_bar_custom)),
    ]
}

#[cfg(test)]
fn build_registry() -> HudRegistry {
    HudRegistry::new(base_modules())
}

fn build_extended_registry() -> HudRegistry {
    let mut modules = base_modules();
    modules.extend(crate::hud_extras::modules());
    HudRegistry::new(modules)
}

/// The process-wide HUD module registry (the core-declared rows), used by tests to
/// prove the extended registry keeps the core order.
#[cfg(test)]
pub fn registry() -> &'static HudRegistry {
    static REGISTRY: OnceLock<HudRegistry> = OnceLock::new();
    REGISTRY.get_or_init(build_registry)
}

/// The registry used for drawing: every core row plus the HUD-only OneClient extras.
pub fn extended_registry() -> &'static HudRegistry {
    static REGISTRY: OnceLock<HudRegistry> = OnceLock::new();
    REGISTRY.get_or_init(build_extended_registry)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hud::{resolve_lunar_position, set_lunar_anchor};
    use ojbs_core::{find, GameState, REGISTRY};
    use serde_json::Value;

    fn ctx<'a>(cfg: &'a Config, state: Option<&'a GameState>) -> HudContext<'a> {
        HudContext {
            cfg,
            input: Box::leak(Box::new(InputState::new())),
            now: std::time::Instant::now(),
            local: LocalTime::new(13, 5, 9),
            state,
            playtime_secs: 0,
        }
    }

    #[test]
    fn registry_order_matches_the_implemented_catalog_rows() {
        let reg = registry();
        let ids = reg.ids();
        assert_eq!(ids.len(), 23, "all implemented HUD rows are registered");
        assert_eq!(reg.len(), ids.len());
        assert!(!reg.is_empty());
        let implemented: Vec<&str> = REGISTRY
            .iter()
            .filter(|d| d.implemented)
            .map(|d| d.id)
            .collect();
        assert_eq!(ids, implemented, "registry follows the core registry order");
        let unique: std::collections::HashSet<&str> = ids.iter().copied().collect();
        assert_eq!(unique.len(), ids.len(), "no duplicate module ids");
        for id in &ids {
            let def = find(id).unwrap_or_else(|| panic!("{id} missing from core registry"));
            assert!(def.implemented);
            assert!(reg.get(id).is_some());
        }
        assert!(reg.get("zoom").is_none(), "inert catalog rows stay placeholders");
        assert!(reg.get("not-a-module").is_none());
    }

    #[test]
    fn registry_respects_enable_flags_and_panel_order() {
        let reg = registry();
        let mut cfg = Config::new();
        for def in REGISTRY {
            cfg.modules.get_mut(def.id).unwrap().enabled = false;
        }
        assert!(reg.enabled(&cfg).is_empty());
        assert!(reg.enabled_ids(&cfg).is_empty());

        cfg.modules.get_mut("fps").unwrap().enabled = true;
        cfg.modules.get_mut("clock").unwrap().enabled = true;
        assert_eq!(reg.enabled_ids(&cfg), vec!["clock", "fps"], "registry order");

        // panelIndex drives the draw stack order, unset last, ties stable.
        crate::hud::set_panel_index(cfg.modules.get_mut("fps").unwrap(), 1);
        crate::hud::set_panel_index(cfg.modules.get_mut("clock").unwrap(), 5);
        let ordered: Vec<&str> = reg.ordered_enabled(&cfg).iter().map(|m| m.id()).collect();
        assert_eq!(ordered, vec!["fps", "clock"]);
        let module = reg.get("fps").unwrap();
        assert!(module.enabled(&cfg));
        assert!(!reg.get("ping").unwrap().enabled(&cfg));
    }

    #[test]
    fn module_accessors_read_anchor_offsets_scale_and_style_from_config() {
        let reg = registry();
        let mut cfg = Config::new();
        let fps = reg.get("fps").unwrap();
        let def = ojbs_core::find("fps").unwrap();
        assert_eq!(fps.anchor(&cfg), LunarAnchor::from_anchor(def.default_anchor));
        let (dx, dy) = fps.offsets(&cfg);
        assert_eq!((dx, dy), (def.default_dx, def.default_dy));
        assert_eq!(fps.scale(&cfg), 1.0);

        let (x, y) = {
            let m = cfg.modules.get_mut("fps").unwrap();
            set_lunar_anchor(m, LunarAnchor::BottomCenterRight);
            m.dx = 10;
            m.dy = 20;
            m.options.insert("scale".into(), Value::from(2.0));
            m.options.insert("background".into(), Value::from(false));
            m.options.insert("border".into(), Value::from(true));
            // Anchor math still resolves through the shared Lunar model with the config row.
            resolve_lunar_position(m, 100.0, 30.0, 1920.0, 1080.0, 1.0)
        };
        assert_eq!(fps.anchor(&cfg), LunarAnchor::BottomCenterRight);
        assert_eq!(fps.offsets(&cfg), (10, 20));
        assert_eq!(fps.scale(&cfg), 2.0);
        let style = fps.style(&cfg);
        assert!(!style.background);
        assert!(style.border);
        assert_eq!(style.radius, 4.0);
        assert_eq!(style.pad, 4.0);
        // bottomCenterRight origin: W/2 - REACH = 960 - 30 = 930; positive dx moves right.
        assert_eq!((x, y), (930.0 + 10.0, 1080.0 - 30.0 - 2.0 - 20.0));
    }

    #[test]
    fn text_provider_returns_formatted_content_and_hides_without_state() {
        let cfg = Config::new();
        let state = GameState {
            in_game: true,
            fps: 144,
            ..Default::default()
        };
        let mut c = ctx(&cfg, Some(&state));
        let fps = registry().get("fps").unwrap();
        assert_eq!(fps.content(&mut c), crate::hud_modules::HudContent::Text("144 FPS".into()));
        let clock = registry().get("clock").unwrap();
        assert_eq!(
            clock.content(&mut c),
            HudContent::Text(format_clock(LocalTime::new(13, 5, 9), false))
        );
        // No state: state-driven modules return None, clock still returns text.
        let mut none_ctx = ctx(&cfg, None);
        assert_eq!(fps.content(&mut none_ctx), HudContent::None);
        assert!(matches!(clock.content(&mut none_ctx), HudContent::Text(_)));
    }

    #[test]
    fn config_round_trip_preserves_registry_anchor_offsets_and_options() {
        let mut cfg = Config::new();
        cfg.modules.get_mut("fps").unwrap().enabled = false;
        let fps = cfg.modules.get_mut("fps").unwrap();
        set_lunar_anchor(fps, LunarAnchor::BottomRight);
        fps.dx = 33;
        fps.dy = 44;
        fps.options.insert("scale".into(), Value::from(1.5));
        fps.options.insert("border".into(), Value::from(true));
        let json = cfg.to_json_string();
        let back = Config::from_json_str(&json).unwrap();
        assert_eq!(back, cfg);
        let reg = registry();
        let fps = reg.get("fps").unwrap();
        assert!(!fps.enabled(&back));
        assert_eq!(fps.anchor(&back), LunarAnchor::BottomRight);
        assert_eq!(fps.offsets(&back), (33, 44));
        assert_eq!(fps.scale(&back), 1.5);
        assert!(fps.style(&back).border);
        // Hotkeys survive the round trip too (F6 = keystrokes, F7 = cps).
        assert_eq!(back.module("keystrokes").unwrap().keybind, "F6");
        assert_eq!(back.module("cps").unwrap().keybind, "F7");
    }
}
