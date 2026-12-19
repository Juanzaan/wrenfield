//! Vanilla HUD footprint merging, the Rust port of `OjbsHelper`'s merge pass.
//!
//! Sixteen vanilla footprints are measured by the caller. Each HUD element picks a
//! mode:
//!
//! - [`MergeMode::Hide`] - the element claims every footprint it overlaps, so move
//!   elements see it gone.
//! - [`MergeMode::Move`] - the element takes the smallest on-screen shift that
//!   clears each remaining footprint, at most [`MERGE_MAX_PASSES`] obstacles.
//! - [`MergeMode::Overlay`] - the element draws over the footprint: no movement,
//!   no claim.
//!
//! Positions are recomputed from the anchor every frame, never accumulated, so the
//! pass is deterministic: the same inputs always produce the same snapshot.

use super::element::{resolve_element, HudElementSpec, HudLayoutConfig};
use super::geometry::Rect;

/// How many obstacles one moving element resolves per frame
/// (`OjbsHelper.HUD_MERGE_MAX_PASSES`).
pub const MERGE_MAX_PASSES: usize = 4;

/// Shifts below this are floating-point noise, not a move.
const MIN_SHIFT: f32 = 0.001;

/// The sixteen vanilla HUD footprints the merge pass knows about, in measurement
/// order. The string ids are the persisted names.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum VanillaHudId {
    Hotbar,
    Health,
    Armor,
    Food,
    Air,
    MountHealth,
    XpBar,
    JumpBar,
    BossBar,
    Scoreboard,
    Chat,
    Crosshair,
    Title,
    ActionBar,
    SelectedItem,
    PotionIcons,
}

impl VanillaHudId {
    /// Every footprint in the order the helper measures them.
    pub const ALL: [VanillaHudId; 16] = [
        VanillaHudId::Hotbar,
        VanillaHudId::Health,
        VanillaHudId::Armor,
        VanillaHudId::Food,
        VanillaHudId::Air,
        VanillaHudId::MountHealth,
        VanillaHudId::XpBar,
        VanillaHudId::JumpBar,
        VanillaHudId::BossBar,
        VanillaHudId::Scoreboard,
        VanillaHudId::Chat,
        VanillaHudId::Crosshair,
        VanillaHudId::Title,
        VanillaHudId::ActionBar,
        VanillaHudId::SelectedItem,
        VanillaHudId::PotionIcons,
    ];

    pub const fn as_str(self) -> &'static str {
        match self {
            VanillaHudId::Hotbar => "hotbar",
            VanillaHudId::Health => "health",
            VanillaHudId::Armor => "armor",
            VanillaHudId::Food => "food",
            VanillaHudId::Air => "air",
            VanillaHudId::MountHealth => "mount-health",
            VanillaHudId::XpBar => "xp-bar",
            VanillaHudId::JumpBar => "jump-bar",
            VanillaHudId::BossBar => "boss-bar",
            VanillaHudId::Scoreboard => "scoreboard",
            VanillaHudId::Chat => "chat",
            VanillaHudId::Crosshair => "crosshair",
            VanillaHudId::Title => "title",
            VanillaHudId::ActionBar => "action-bar",
            VanillaHudId::SelectedItem => "selected-item",
            VanillaHudId::PotionIcons => "potion-icons",
        }
    }

    /// Parses a persisted footprint id. Unknown ids return `None`.
    pub fn from_str(value: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|id| id.as_str() == value)
    }
}

impl std::fmt::Display for VanillaHudId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

/// One HUD element's merge behaviour.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MergeMode {
    /// Shift clear of overlapped footprints.
    #[default]
    Move,
    /// Claim overlapped footprints hidden.
    Hide,
    /// Draw over footprints without moving or claiming.
    Overlay,
}

impl MergeMode {
    pub const fn as_str(self) -> &'static str {
        match self {
            MergeMode::Move => "move",
            MergeMode::Hide => "hide",
            MergeMode::Overlay => "overlay",
        }
    }

    /// Case-insensitive parser; unknown text returns `None`.
    pub fn from_str(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "move" => Some(MergeMode::Move),
            "hide" => Some(MergeMode::Hide),
            "overlay" => Some(MergeMode::Overlay),
            _ => None,
        }
    }
}

impl std::fmt::Display for MergeMode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

/// One measured vanilla footprint for the frame.
#[derive(Debug, Clone, PartialEq)]
pub struct VanillaFootprint {
    pub id: VanillaHudId,
    /// GUI-space rectangle, `None` when the footprint did not draw this frame.
    pub rect: Option<Rect>,
    /// Takes part in merging (chat is off by default, like the helper).
    pub enabled: bool,
    /// Hidden by configuration or claimed by an earlier HIDE pass.
    pub hidden: bool,
    /// Replaced by our own element (e.g. our scoreboard replaces the sidebar);
    /// treated as hidden without claiming anything.
    pub replaced: bool,
    /// This 1.8.9 build has a measurable renderer for it.
    pub supported: bool,
}

impl VanillaFootprint {
    /// A measured footprint. Enabled by default except chat, matching
    /// `vanillaHudEnabled[i] = i != VANILLA_CHAT`.
    pub fn new(id: VanillaHudId) -> Self {
        Self {
            id,
            rect: None,
            enabled: id != VanillaHudId::Chat,
            hidden: false,
            replaced: false,
            supported: true,
        }
    }

    pub fn measured(id: VanillaHudId, rect: Rect) -> Self {
        Self {
            rect: Some(rect),
            ..Self::new(id)
        }
    }

    /// Whether this footprint takes part in the merge: measured, enabled and not
    /// hidden/claimed/replaced.
    pub fn is_merge_target(&self, claimed: bool) -> bool {
        self.rect.is_some() && self.enabled && !self.hidden && !claimed && !self.replaced
    }
}

/// One HUD element as the merge pass sees it: a resolved GUI-space rectangle.
#[derive(Debug, Clone, PartialEq)]
pub struct MergeElement {
    pub id: String,
    pub rect: Rect,
    pub mode: MergeMode,
    pub enabled: bool,
}

impl MergeElement {
    pub fn new(id: impl Into<String>, rect: Rect) -> Self {
        Self {
            id: id.into(),
            rect,
            mode: MergeMode::Move,
            enabled: true,
        }
    }

    pub fn with_mode(mut self, mode: MergeMode) -> Self {
        self.mode = mode;
        self
    }

    pub fn with_enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// Only enabled, non-empty elements take part.
    fn active(&self) -> bool {
        self.enabled && !self.rect.is_empty()
    }
}

/// Final state of one vanilla footprint after the pass.
#[derive(Debug, Clone, PartialEq)]
pub struct MergedFootprint {
    pub id: VanillaHudId,
    pub rect: Option<Rect>,
    /// A rectangle was measured this frame (`isVanillaHudElementVisible`).
    pub visible: bool,
    pub supported: bool,
    /// Configured hidden, claimed by a HIDE element, or replaced.
    pub hidden: bool,
    /// Hidden specifically by a HIDE element this frame.
    pub claimed: bool,
}

/// One element's merge result: mode plus the GUI-space shift the pass applied.
#[derive(Debug, Clone, PartialEq)]
pub struct ElementMerge {
    pub id: String,
    pub mode: MergeMode,
    pub shift_x: f32,
    pub shift_y: f32,
}

impl ElementMerge {
    pub fn shift(&self) -> (f32, f32) {
        (self.shift_x, self.shift_y)
    }
}

/// The per-frame merged snapshot: one row per vanilla footprint and one per HUD
/// element, the same shape as `OjbsHelper#getHudFrameSnapshot`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct MergeSnapshot {
    pub footprints: Vec<MergedFootprint>,
    pub elements: Vec<ElementMerge>,
}

impl MergeSnapshot {
    pub fn footprint(&self, id: VanillaHudId) -> Option<&MergedFootprint> {
        self.footprints.iter().find(|f| f.id == id)
    }

    pub fn is_hidden(&self, id: VanillaHudId) -> bool {
        self.footprint(id).is_some_and(|f| f.hidden)
    }

    pub fn element(&self, id: &str) -> Option<&ElementMerge> {
        self.elements.iter().find(|e| e.id == id)
    }

    pub fn shift_for(&self, id: &str) -> (f32, f32) {
        self.element(id).map(ElementMerge::shift).unwrap_or((0.0, 0.0))
    }
}

/// Runs the merge pass with the master switch on.
pub fn merge_hud(
    footprints: &[VanillaFootprint],
    elements: &[MergeElement],
    screen_w: f32,
    screen_h: f32,
) -> MergeSnapshot {
    merge_hud_with(footprints, elements, screen_w, screen_h, true)
}

/// Runs the merge pass. With `merge_enabled` off the snapshot is still produced
/// (footprints measured, shifts zero), matching the helper's master switch.
pub fn merge_hud_with(
    footprints: &[VanillaFootprint],
    elements: &[MergeElement],
    screen_w: f32,
    screen_h: f32,
    merge_enabled: bool,
) -> MergeSnapshot {
    let screen_w = sanitize_extent(screen_w);
    let screen_h = sanitize_extent(screen_h);
    let mut claimed = vec![false; footprints.len()];
    let mut elements_out: Vec<ElementMerge> = elements
        .iter()
        .map(|e| ElementMerge {
            id: e.id.clone(),
            mode: e.mode,
            shift_x: 0.0,
            shift_y: 0.0,
        })
        .collect();

    if merge_enabled {
        // 1. HIDE elements claim every footprint they overlap.
        for element in elements.iter().filter(|e| e.active()) {
            if element.mode != MergeMode::Hide {
                continue;
            }
            for (j, footprint) in footprints.iter().enumerate() {
                if footprint.is_merge_target(claimed[j]) && intersects_footprint(element.rect, footprint) {
                    claimed[j] = true;
                }
            }
        }

        // 2. MOVE elements take the smallest on-screen shift per obstacle.
        for (index, element) in elements.iter().enumerate() {
            if !element.active() || element.mode != MergeMode::Move {
                continue;
            }
            let mut x = element.rect.x;
            let mut y = element.rect.y;
            let w = element.rect.w;
            let h = element.rect.h;
            let (ox, oy) = (x, y);
            for _ in 0..MERGE_MAX_PASSES {
                let Some(hit) = first_hit(footprints, &claimed, x, y, w, h) else {
                    break;
                };
                let footprint = footprints[hit].rect.unwrap_or_default();
                let (vx, vy, vw, vh) = (footprint.x, footprint.y, footprint.w, footprint.h);
                let up = vy - (y + h);
                let down = (vy + vh) - y;
                let left = vx - (x + w);
                let right = (vx + vw) - x;
                let mut best: Option<(f32, bool, f32)> = None;
                for (candidate, delta) in [up, down, left, right].into_iter().enumerate() {
                    let nx = x + if candidate >= 2 { delta } else { 0.0 };
                    let ny = y + if candidate < 2 { delta } else { 0.0 };
                    if nx < 0.0 || ny < 0.0 || nx + w > screen_w || ny + h > screen_h {
                        continue;
                    }
                    let size = delta.abs();
                    if size < MIN_SHIFT {
                        continue;
                    }
                    if best.is_none_or(|(best_size, _, _)| size < best_size) {
                        best = Some((size, candidate >= 2, delta));
                    }
                }
                let Some((_, horizontal, delta)) = best else {
                    break; // no on-screen position clears this obstacle
                };
                if horizontal {
                    x += delta;
                } else {
                    y += delta;
                }
            }
            if x != ox || y != oy {
                elements_out[index].shift_x = x - ox;
                elements_out[index].shift_y = y - oy;
            }
        }
    }

    let footprints_out = footprints
        .iter()
        .enumerate()
        .map(|(j, footprint)| MergedFootprint {
            id: footprint.id,
            rect: footprint.rect,
            visible: footprint.rect.is_some(),
            supported: footprint.supported,
            hidden: footprint.hidden || claimed[j] || footprint.replaced,
            claimed: claimed[j],
        })
        .collect();

    MergeSnapshot {
        footprints: footprints_out,
        elements: elements_out,
    }
}

/// Resolves every element, merges it against the footprints and returns the
/// shifted specs plus the snapshot. `modes` is indexed like `specs`; missing
/// entries default to [`MergeMode::Move`].
pub fn resolve_and_merge(
    specs: &[HudElementSpec],
    modes: &[MergeMode],
    cfg: &HudLayoutConfig,
    footprints: &[VanillaFootprint],
) -> (Vec<HudElementSpec>, MergeSnapshot) {
    let layouts: Vec<_> = specs.iter().map(|spec| resolve_element(spec, cfg)).collect();
    let elements: Vec<MergeElement> = specs
        .iter()
        .zip(&layouts)
        .enumerate()
        .map(|(i, (spec, layout))| MergeElement {
            id: spec.id.clone(),
            rect: layout.rect,
            mode: modes.get(i).copied().unwrap_or_default(),
            enabled: true,
        })
        .collect();
    let (screen_w, screen_h) = cfg.screen();
    let snapshot = merge_hud(footprints, &elements, screen_w, screen_h);
    let shifted = specs
        .iter()
        .zip(&snapshot.elements)
        .map(|(spec, merged)| apply_shift(spec, merged.shift()))
        .collect();
    (shifted, snapshot)
}

/// Applies a GUI-space merge shift to an element's stored offsets.
///
/// The resolved GUI position is `anchorOrigin * scale + dx`, so a shift adds
/// directly to `dx`/`dy` - no scale division, unlike the anchor origin itself.
pub fn apply_shift(spec: &HudElementSpec, shift: (f32, f32)) -> HudElementSpec {
    let mut out = spec.clone();
    out.dx += shift.0;
    out.dy += shift.1;
    out
}

fn first_hit(
    footprints: &[VanillaFootprint],
    claimed: &[bool],
    x: f32,
    y: f32,
    w: f32,
    h: f32,
) -> Option<usize> {
    footprints.iter().enumerate().position(|(j, footprint)| {
        footprint.is_merge_target(claimed[j])
            && intersects_footprint(Rect::new(x, y, w, h), footprint)
    })
}

fn intersects_footprint(rect: Rect, footprint: &VanillaFootprint) -> bool {
    footprint.rect.is_some_and(|other| rect.intersects(other))
}

fn sanitize_extent(value: f32) -> f32 {
    if value.is_finite() {
        value.max(0.0)
    } else {
        0.0
    }
}
