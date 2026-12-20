//! Catalog of the rasterizer's HUD elements for the overlay editor.
//!
//! The editor no longer lists only the modules that happen to have drawn a box
//! this frame: it lists every element the software rasterizer models
//! ([`HudElementKind::ALL`], 55 rows), grouped by Lunar's own category from
//! `research/data/lunar-hud-defaults.json` (looked up through
//! [`HudElementKind::lunar_id`]), searchable by name / id / Lunar id / category,
//! and with per-element configuration resolved over Lunar's constructor
//! defaults. Preview thumbnails are rendered by the same rasterizer at a low
//! resolution so the list shows what an element actually draws.
//!
//! Every catalog row has a stable config id ([`crate::hud_render::element_row_id`]):
//! the existing overlay module for the nine elements the HUD already maps, and
//! the rasterizer's own id (`CLOCK`, `TAB_LIST`, ...) for the rest. Rows are only
//! materialised in the config when the editor edits them.

use std::collections::BTreeMap;
use std::sync::OnceLock;

use ojbs_core::hud_layout::HudLayoutConfig;
use ojbs_core::hud_model::HudAnchor;
use ojbs_core::{Config, ModuleConfig};
use ojbs_render::hud_raster::{
    render_element, ArmourSlot, BossBar, Cooldown, HudConfig, HudElementConfig, HudElementKind,
    HudFrameState, HudRaster, ItemSlot, JumpTiming, Keystroke, Locator, MapMarker, Marker, Nametag,
    PotionEffect, PvpStats, Subtitle, TeamRow, TooltipPreview, WailaInfo, Waypoint,
};
use serde_json::Value;

use crate::hud::{lunar_anchor, set_lunar_anchor, LunarAnchor};

/// Group for elements with no Lunar table row.
pub const UNMAPPED: &str = "unmapped";
/// Group for overlay modules that are not raster elements.
pub const OVERLAY: &str = "overlay";

/// One element of the rasterizer's element set, with the metadata the editor
/// lists it under.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CatalogEntry {
    pub kind: HudElementKind,
    /// Stable config id ([`crate::hud_render::element_row_id`]).
    pub id: &'static str,
    pub name: String,
    /// Lunar's category from the defaults table, or [`UNMAPPED`].
    pub category: &'static str,
    pub lunar_id: Option<&'static str>,
}

impl CatalogEntry {
    /// Case-insensitive match over the display name, config id, Lunar id and
    /// category. An empty query matches everything.
    pub fn matches(&self, query: &str) -> bool {
        let q = query.trim().to_ascii_lowercase();
        if q.is_empty() {
            return true;
        }
        self.name.to_ascii_lowercase().contains(&q)
            || self.id.to_ascii_lowercase().contains(&q)
            || self.category.to_ascii_lowercase().contains(&q)
            || self
                .lunar_id
                .is_some_and(|id| id.to_ascii_lowercase().contains(&q))
    }
}

/// Every raster element, in [`HudElementKind::ALL`] order.
pub fn catalog() -> &'static [CatalogEntry] {
    static CATALOG: OnceLock<Vec<CatalogEntry>> = OnceLock::new();
    CATALOG.get_or_init(|| {
        HudElementKind::ALL
            .iter()
            .map(|&kind| CatalogEntry {
                kind,
                id: crate::hud_render::element_row_id(kind),
                name: display_name(kind),
                category: category(kind),
                lunar_id: kind.lunar_id(),
            })
            .collect()
    })
}

/// The element a config row id belongs to, when the id is a catalog row.
pub fn kind_for_row(id: &str) -> Option<HudElementKind> {
    catalog().iter().find(|e| e.id == id).map(|e| e.kind)
}

/// True when `id` names a raster element's config row.
pub fn is_row_id(id: &str) -> bool {
    kind_for_row(id).is_some()
}

/// Lunar's category for an element: the defaults table's own category,
/// reached through the element's Lunar id, or [`UNMAPPED`].
pub fn category(kind: HudElementKind) -> &'static str {
    kind.lunar_id()
        .and_then(crate::lunar_defaults::category)
        .unwrap_or(UNMAPPED)
}

/// Groups the entries by category. Categories are alphabetical with
/// [`UNMAPPED`] last, and elements keep their catalog order inside a group.
pub fn group_entries(
    entries: &[&'static CatalogEntry],
) -> Vec<(&'static str, Vec<&'static CatalogEntry>)> {
    let mut groups: Vec<(&'static str, Vec<&'static CatalogEntry>)> = Vec::new();
    for entry in entries {
        match groups.iter_mut().find(|(name, _)| *name == entry.category) {
            Some((_, rows)) => rows.push(entry),
            None => groups.push((entry.category, vec![entry])),
        }
    }
    groups.sort_by(|a, b| {
        let rank = |name: &str| u8::from(name == UNMAPPED);
        rank(a.0).cmp(&rank(b.0)).then_with(|| a.0.cmp(b.0))
    });
    groups
}

/// The whole catalog, grouped.
#[cfg(test)]
pub fn groups() -> Vec<(&'static str, Vec<&'static CatalogEntry>)> {
    let entries: Vec<&'static CatalogEntry> = catalog().iter().collect();
    group_entries(&entries)
}

/// The catalog filtered by a search query, in catalog order.
pub fn filter(query: &str) -> Vec<&'static CatalogEntry> {
    catalog().iter().filter(|e| e.matches(query)).collect()
}

fn display_name(kind: HudElementKind) -> String {
    if let Some(lunar_id) = kind.lunar_id() {
        if let Some(def) = ojbs_core::REGISTRY
            .iter()
            .find(|d| !d.lunar_id.is_empty() && d.lunar_id == lunar_id)
        {
            return def.name.to_string();
        }
        if let Some(def) = crate::hud_extras::EXTRAS
            .iter()
            .find(|d| d.twin == Some(lunar_id))
        {
            return def.name.to_string();
        }
    }
    prettify(kind.id())
}

/// `HYPIXEL_BEDWARS_TEAM_DISPLAY_CHILD` -> `Hypixel Bedwars Team Display`.
fn prettify(id: &str) -> String {
    let mut words: Vec<String> = id
        .split('_')
        .filter(|word| !word.is_empty())
        .map(|word| {
            let mut chars = word.chars();
            match chars.next() {
                Some(first) => first.to_string() + &chars.as_str().to_ascii_lowercase(),
                None => String::new(),
            }
        })
        .collect();
    // The trailing `HUD` / `CHILD` markers are structural, not names.
    while words
        .last()
        .is_some_and(|word| word == "Hud" || word == "Child")
    {
        words.pop();
    }
    if words.is_empty() {
        id.to_string()
    } else {
        words.join(" ")
    }
}

// ---------------------------------------------------------------------------
// Element configuration
// ---------------------------------------------------------------------------

/// One element's editable configuration, resolved over Lunar's defaults.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ElementState {
    pub enabled: bool,
    pub anchor: LunarAnchor,
    pub dx: i32,
    pub dy: i32,
    pub scale: f32,
    pub background: bool,
    pub border: bool,
    pub shadow: bool,
    pub chroma: bool,
}

impl ElementState {
    /// Lunar's constructor defaults from the checked-in table.
    pub fn lunar_default(kind: HudElementKind) -> Self {
        let element = lunar_element_default(kind);
        let anchor = LunarAnchor::from_id(element.anchor.as_str()).unwrap_or_default();
        // The raster config stores screen-space offsets; the overlay stores inward
        // offsets, so the right/bottom families flip back.
        let dx = if anchor.faces_right() {
            -element.dx
        } else {
            element.dx
        };
        let dy = if anchor.is_bottom() {
            -element.dy
        } else {
            element.dy
        };
        ElementState {
            enabled: element.enabled,
            anchor,
            dx: dx.round() as i32,
            dy: dy.round() as i32,
            scale: element.scale,
            background: element.background,
            border: element.border,
            shadow: element.text_shadow,
            chroma: element.chroma,
        }
    }

    /// A config row's values, with every absent option keeping the Lunar default.
    pub fn from_module(kind: HudElementKind, m: &ModuleConfig) -> Self {
        let mut state = Self::lunar_default(kind);
        state.enabled = m.enabled;
        state.anchor = lunar_anchor(m);
        state.dx = m.dx;
        state.dy = m.dy;
        if let Some(value) = m.option_f32("scale") {
            state.scale = value;
        }
        if let Some(value) = m.option_bool("background") {
            state.background = value;
        }
        if let Some(value) = m.option_bool("border") {
            state.border = value;
        }
        if let Some(value) = m.option_bool("textShadow") {
            state.shadow = value;
        }
        if let Some(value) = m.option_bool("chroma") {
            state.chroma = value;
        }
        state
    }

    /// A complete config row: every edited value is written explicitly so the
    /// panel's toggles never disagree with the effective default.
    pub fn to_module(self) -> ModuleConfig {
        let mut m = ModuleConfig {
            enabled: self.enabled,
            keybind: String::new(),
            anchor: self.anchor.base_anchor(),
            dx: self.dx,
            dy: self.dy,
            options: BTreeMap::new(),
        };
        set_lunar_anchor(&mut m, self.anchor);
        m.options
            .insert("scale".into(), Value::from(self.scale as f64));
        m.options
            .insert("background".into(), Value::Bool(self.background));
        m.options.insert("border".into(), Value::Bool(self.border));
        m.options
            .insert("textShadow".into(), Value::Bool(self.shadow));
        m.options.insert("chroma".into(), Value::Bool(self.chroma));
        m
    }
}

/// The default raster config, parsed once from the embedded Lunar table.
fn default_config() -> &'static HudConfig {
    static DEFAULTS: OnceLock<HudConfig> = OnceLock::new();
    DEFAULTS.get_or_init(|| {
        HudConfig::from_lunar_defaults_json(crate::lunar_defaults::LUNAR_HUD_DEFAULTS_JSON)
            .unwrap_or_else(|_| HudConfig::framework_defaults())
    })
}

/// One element's Lunar constructor defaults, framework-filled where the table
/// does not describe it.
pub fn lunar_element_default(kind: HudElementKind) -> &'static HudElementConfig {
    default_config()
        .element(kind)
        .expect("every HudElementKind has a default row")
}

/// The element's live configuration: its config row when one exists, Lunar's
/// defaults otherwise.
pub fn element_state(kind: HudElementKind, cfg: &Config) -> ElementState {
    match cfg.module(crate::hud_render::element_row_id(kind)) {
        Some(m) => ElementState::from_module(kind, m),
        None => ElementState::lunar_default(kind),
    }
}

/// True when the element has a materialised config row.
#[cfg(test)]
fn has_row(kind: HudElementKind, cfg: &Config) -> bool {
    cfg.module(crate::hud_render::element_row_id(kind)).is_some()
}

/// Materialises the element's config row from its Lunar defaults, keeping an
/// existing row untouched.
pub fn ensure_row(cfg: &mut Config, kind: HudElementKind) -> &mut ModuleConfig {
    let row = element_state(kind, cfg).to_module();
    cfg.modules
        .entry(crate::hud_render::element_row_id(kind).to_string())
        .or_insert(row)
}

/// One editable field of an element's config row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ElementField {
    Enabled,
    Anchor,
    X,
    Y,
    Scale,
    Background,
    Border,
    Shadow,
    Chroma,
}

/// One labelled config row: the field it edits and the value to display.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfigRow {
    pub field: ElementField,
    pub label: &'static str,
    pub value: String,
}

impl ConfigRow {
    fn new(field: ElementField, label: &'static str, value: impl ToString) -> Self {
        ConfigRow {
            field,
            label,
            value: value.to_string(),
        }
    }
}

/// The editor's rows for one element, in panel order.
pub fn config_rows(state: &ElementState) -> Vec<ConfigRow> {
    vec![
        ConfigRow::new(ElementField::Enabled, "enabled", on_off(state.enabled)),
        ConfigRow::new(ElementField::Anchor, "anchor", state.anchor.id()),
        ConfigRow::new(ElementField::X, "x", state.dx),
        ConfigRow::new(ElementField::Y, "y", state.dy),
        ConfigRow::new(ElementField::Scale, "scale", format!("{:.2}", state.scale)),
        ConfigRow::new(
            ElementField::Background,
            "background",
            on_off(state.background),
        ),
        ConfigRow::new(ElementField::Border, "border", on_off(state.border)),
        ConfigRow::new(ElementField::Shadow, "textShadow", on_off(state.shadow)),
        ConfigRow::new(ElementField::Chroma, "chroma", on_off(state.chroma)),
    ]
}

fn on_off(value: bool) -> &'static str {
    if value {
        "on"
    } else {
        "off"
    }
}

// ---------------------------------------------------------------------------
// Thumbnails
// ---------------------------------------------------------------------------

/// Unscaled thumbnail raster size (rendered by the HUD rasterizer).
pub const THUMB_RASTER_W: u32 = 80;
pub const THUMB_RASTER_H: u32 = 28;
/// Thumbnail size on the editor row (the raster is downsampled into it).
pub const THUMB_W: u32 = 40;
pub const THUMB_H: u32 = 14;

/// Renders one element into a small raster, so the element list previews the
/// real draw path instead of a glyph. `None` only when the embedded font fails.
pub fn thumbnail(kind: HudElementKind) -> Option<crate::png::PngImage> {
    let mut raster = HudRaster::new(
        THUMB_RASTER_W,
        THUMB_RASTER_H,
        crate::hud_render::hud_font(),
    );
    let mut config = default_config().clone();
    for other in HudElementKind::ALL {
        config.set_enabled(other, false);
    }
    let element = config.element_mut(kind)?;
    element.enabled = true;
    // A fixed corner and a reduced scale keep every element inside the tile.
    element.anchor = HudAnchor::TopLeft;
    element.dx = 2.0;
    element.dy = 2.0;
    element.scale = 0.75;
    let layout = HudLayoutConfig::new(1.0, 1.0, THUMB_RASTER_W as f32, THUMB_RASTER_H as f32);
    render_element(&mut raster, kind, &thumbnail_state(), element, &layout)?;
    Some(crate::png::PngImage {
        width: raster.width(),
        height: raster.height(),
        rgba: raster.to_rgba_bytes().to_vec(),
    })
}

/// One sample frame with data for every element family, so a thumbnail shows
/// the element's shape rather than an empty box.
pub fn thumbnail_state() -> HudFrameState {
    HudFrameState {
        fps: 240,
        cps: 12,
        coords: (123.0, 64.0, -45.0),
        yaw: 90.0,
        pitch: 12.0,
        ping: 42,
        armour: vec![ArmourSlot::new("Diamond Helmet", Some(320))],
        potions: vec![
            PotionEffect::new("Speed", 1, 90).with_total(120),
            PotionEffect::new("Strength", 0, 30),
        ],
        scoreboard_title: "OJBS".into(),
        scoreboard_lines: vec!["Online: 12".into(), "Kills: 3".into()],
        team_rows: vec![
            TeamRow::new("killywilly", 0xFFFF_FFFF).with_ping(18),
            TeamRow::new("olliE", 0xFF55_FF55).with_ping(42),
        ],
        chat_lines: vec!["<Steve> gg".into(), "olliE joined".into()],
        boss_bar: Some(BossBar::new("Ender Dragon", 0.6, 0xFFFF_00FF)),
        action_bar: "Action bar".into(),
        title: "TITLE".into(),
        subtitle: "subtitle".into(),
        tab_header: "Players".into(),
        tab_footer: "42 online".into(),
        tab_rows: vec![
            TeamRow::new("killywilly", 0xFFFF_FFFF).with_ping(18),
            TeamRow::new("olliE", 0xFF55_FF55).with_ping(42),
        ],
        waypoints: vec![Waypoint::new("Spawn", 42, 0xFF55_FF55)],
        keystrokes: vec![
            Keystroke::new("W", true),
            Keystroke::new("A", false),
            Keystroke::new("S", true),
            Keystroke::new("D", false),
            Keystroke::new("Space", false),
        ],
        combo: 5,
        reach: 3.1,
        playtime_secs: 3_600,
        memory_used_mb: 512,
        day: 3,
        server_address: "mc.hypixel.net".into(),
        clock_secs: 14 * 3600 + 30 * 60,
        hurt_ticks: 4,
        hurt_intensity: 0.5,
        dropped_items: 3,
        weather_rain: 1.0,
        weather_thunder: 0.5,
        nametags: vec![Nametag::new("Steve", 12, 0xFFFF_FFFF).with_health(18)],
        markers: vec![Marker::new("Spawn", 45.0, 42, 0xFF55_FF55)],
        locators: vec![Locator::new("Spawn", 35.0, 0xFF55_FF55)],
        bedwars_rows: vec!["Red: 3".into(), "Blue: 1".into()],
        skyblock_rows: vec!["Farming 42".into(), "Mining 60".into()],
        knockback_samples: vec![1.2, 2.0, 0.8],
        jump_timing: Some(JumpTiming::new(60, 50)),
        totems: 2,
        sticky_notes: vec!["note".into()],
        subtitles: vec![Subtitle::new("Creeper hisses", 0.0)],
        replay_recording: true,
        replay_secs: 75,
        inventory_items: vec![
            ItemSlot::new("Sword", 1).highlighted(),
            ItemSlot::new("Apple", 12),
        ],
        minimap_entities: vec![MapMarker::new(4.0, -2.0, 0xFFFF_0000)],
        biome: "plains".into(),
        waila: Some(
            WailaInfo::new("Stone", (10, 64, -4))
                .with_tool("Pickaxe")
                .with_break_ticks(12)
                .with_light(15),
        ),
        pvp: PvpStats::new(18.0, 20.0, 7.0, 2.0),
        stopwatch_ms: 12_340,
        stopwatch_running: true,
        fov: 70.0,
        cooldowns: vec![Cooldown::new("Pearl", 1200, 2000)],
        item_counts: vec![("Sword".into(), 1), ("Apple".into(), 12)],
        saturation: 0.75,
        velocity: (1.0, 0.0, 2.0),
        tooltip: Some(
            TooltipPreview::new("Diamond Sword").with_lines(["Sharpness V", "Durability 1200"]),
        ),
        cosmetics_debug: vec!["hat: crown".into()],
        ..HudFrameState::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_covers_every_raster_element_once() {
        let catalog = catalog();
        assert_eq!(catalog.len(), HudElementKind::ALL.len());
        assert_eq!(catalog.len(), 55);
        let mut seen = std::collections::HashSet::new();
        for entry in catalog {
            assert!(seen.insert(entry.kind), "{:?} appears once", entry.kind);
            assert_eq!(entry.id, crate::hud_render::element_row_id(entry.kind));
            assert!(!entry.name.is_empty());
            assert_eq!(kind_for_row(entry.id), Some(entry.kind));
            assert!(is_row_id(entry.id));
        }
        assert_eq!(seen.len(), 55);
    }

    #[test]
    fn every_lunar_id_resolves_to_the_defaults_table() {
        let mut mapped = 0usize;
        for entry in catalog() {
            let Some(lunar_id) = entry.lunar_id else {
                continue;
            };
            mapped += 1;
            assert!(
                crate::lunar_defaults::element(lunar_id).is_some(),
                "{lunar_id} is not in research/data/lunar-hud-defaults.json"
            );
            assert_ne!(entry.category, UNMAPPED, "{lunar_id} has a category");
        }
        assert!(mapped > 0 && mapped < catalog().len(), "some rows are unmapped");
    }

    #[test]
    fn groups_cover_the_catalog_with_unmapped_last() {
        let groups = groups();
        let total: usize = groups.iter().map(|(_, rows)| rows.len()).sum();
        assert_eq!(total, catalog().len());
        for (category, rows) in &groups {
            assert!(!rows.is_empty(), "{category} is not an empty group");
            for entry in rows {
                assert_eq!(entry.category, *category);
            }
        }
        let names: Vec<&str> = groups.iter().map(|(name, _)| *name).collect();
        assert_eq!(names.last().copied(), Some(UNMAPPED), "unmapped sorts last");
        let mut sorted = names.clone();
        sorted.dedup();
        assert_eq!(sorted.len(), names.len(), "one group per category");
        // Grouping the filtered catalog covers exactly the filtered rows.
        let filtered = filter("fps");
        let regrouped = group_entries(&filtered);
        let regrouped_rows: usize = regrouped.iter().map(|(_, rows)| rows.len()).sum();
        assert_eq!(regrouped_rows, filtered.len());
        assert!(!regrouped.is_empty());
    }

    #[test]
    fn search_matches_name_id_lunar_id_and_category_case_insensitively() {
        let all = filter("");
        assert_eq!(all.len(), catalog().len(), "empty query matches everything");

        let fps = filter("fps");
        assert!(fps.iter().any(|e| e.kind == HudElementKind::Fps));

        let by_id = filter("tab_list");
        assert_eq!(by_id.len(), 1);
        assert_eq!(by_id[0].kind, HudElementKind::TabList);

        // A category query returns the whole group.
        let combat = filter("combat");
        let (_, combat_group) = groups()
            .into_iter()
            .find(|(name, _)| *name == "combat")
            .expect("combat group");
        assert!(!combat_group.is_empty());
        assert_eq!(combat.len(), combat_group.len());

        // Lunar ids are searchable, including the class-style ids.
        assert!(filter("class:armor")
            .iter()
            .any(|e| e.kind == HudElementKind::ArmourStatus));

        assert!(filter("no-such-element-anywhere").is_empty());
    }

    #[test]
    fn config_rows_carry_lunar_defaults_for_every_element() {
        let cfg = Config::new();
        let mut checked = 0usize;
        let mut from_table = 0usize;
        let mut from_rows = 0usize;
        for kind in HudElementKind::ALL {
            let state = element_state(kind, &cfg);
            let rows = config_rows(&state);
            let fields: Vec<ElementField> = rows.iter().map(|r| r.field).collect();
            assert_eq!(
                fields,
                vec![
                    ElementField::Enabled,
                    ElementField::Anchor,
                    ElementField::X,
                    ElementField::Y,
                    ElementField::Scale,
                    ElementField::Background,
                    ElementField::Border,
                    ElementField::Shadow,
                    ElementField::Chroma,
                ],
                "{kind:?} rows"
            );
            // Every row is labelled and shows a value.
            for row in &rows {
                assert!(!row.label.is_empty() && !row.value.is_empty());
            }

            let default = ElementState::lunar_default(kind);
            match cfg.module(crate::hud_render::element_row_id(kind)) {
                // A module row drives the element, exactly like the render bridge.
                Some(m) => {
                    from_rows += 1;
                    assert_eq!(state, ElementState::from_module(kind, m));
                }
                // No row yet: the panel shows Lunar's constructor defaults.
                None => {
                    from_table += 1;
                    assert_eq!(state, default, "{kind:?} shows Lunar's defaults");
                }
            }
            checked += 1;
        }
        assert_eq!(checked, HudElementKind::ALL.len());
        assert!(from_table > 0, "some elements have no module row yet");
        assert!(from_rows > 0, "some elements are already mapped");
    }

    #[test]
    fn element_state_round_trips_through_a_module_row() {
        let cfg = Config::new();
        for kind in HudElementKind::ALL {
            let state = element_state(kind, &cfg);
            let m = state.to_module();
            assert_eq!(m.enabled, state.enabled);
            assert_eq!(lunar_anchor(&m), state.anchor);
            assert_eq!((m.dx, m.dy), (state.dx, state.dy));
            assert_eq!(ElementState::from_module(kind, &m), state, "{kind:?} round trip");
        }
    }

    #[test]
    fn ensure_row_materialises_defaults_without_resetting_edits() {
        let mut cfg = Config::new();
        let kind = HudElementKind::Clock;
        assert!(!has_row(kind, &cfg));
        let default = ElementState::lunar_default(kind);
        {
            let row = ensure_row(&mut cfg, kind);
            assert_eq!(row.enabled, default.enabled);
            row.enabled = true;
            row.dx = 7;
        }
        assert!(has_row(kind, &cfg));
        let row = ensure_row(&mut cfg, kind);
        assert!(row.enabled, "an existing row keeps its edits");
        assert_eq!(row.dx, 7);
    }

    #[test]
    fn thumbnails_render_through_the_rasterizer() {
        let thumb = thumbnail(HudElementKind::Watermark).expect("embedded font");
        assert_eq!((thumb.width, thumb.height), (THUMB_RASTER_W, THUMB_RASTER_H));
        assert_eq!(thumb.rgba.len(), (THUMB_RASTER_W * THUMB_RASTER_H * 4) as usize);
        assert!(
            thumb.rgba.chunks_exact(4).any(|px| px[3] != 0),
            "the watermark thumbnail paints"
        );

        // Every element renders a thumbnail without panicking, with the sample
        // frame carrying data for each family.
        let mut painted = 0usize;
        for kind in HudElementKind::ALL {
            let thumb = thumbnail(kind).unwrap_or_else(|| panic!("{kind:?} thumbnail"));
            assert_eq!((thumb.width, thumb.height), (THUMB_RASTER_W, THUMB_RASTER_H));
            if thumb.rgba.chunks_exact(4).any(|px| px[3] != 0) {
                painted += 1;
            }
        }
        assert!(painted > 40, "only {painted} thumbnails painted");

        // Sample state carries data for the list-style families.
        let state = thumbnail_state();
        assert!(!state.scoreboard_lines.is_empty());
        assert!(!state.team_rows.is_empty());
        assert!(!state.keystrokes.is_empty());
        assert!(state.boss_bar.is_some());
    }
}
