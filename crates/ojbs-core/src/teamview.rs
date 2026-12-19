//! HCF teammate waypoints: Apollo `team.v1` snapshots + the local player pose -> HUD-ready
//! indicators.
//!
//! OneClient-style teammate markers are a legit HUD feature: where the team is, how far, which
//! way to turn, who is low. This is the pure half -- no rendering, no window, no game access.
//! The HUD feeds in a [`TeamMemberSnapshot`] list and a [`LocalPlayerState`], gets back a sorted
//! [`TeammateIndicator`] list, and draws it.
//!
//! # Conventions
//!
//! - Degrees everywhere. Minecraft yaw: `0` faces `+Z` (south) and increases turning right
//!   (`90` faces `-X` / west), matching [`crate::warp`].
//! - Absolute bearing is the compass direction from the player to a teammate,
//!   `atan2(-dx, dz)` normalised to `[0, 360)`: `+Z` -> `0`, `-X` -> `90`, `-Z` -> `180`,
//!   `+X` -> `270`.
//! - Relative bearing subtracts the player yaw and wraps to `(-180, 180]`: `0` ahead,
//!   `+90` right, `180` behind, `-90` left.
//! - Edge angle is the relative bearing normalised to `[0, 360)` clockwise from the top of the
//!   screen: `0` top, `90` right, `180` bottom, `270` left. Sides split the circle into four
//!   90-degree sectors: `[45, 135)` right, `[135, 225)` bottom, `[225, 315)` left, rest top.
//! - An indicator is off-screen when it is outside the render radius or at/behind the view
//!   half-plane (`|relative bearing| >= 90`): only strictly-forward directions are treated as
//!   on-screen. Without an FOV in the inputs this is the honest approximation; the renderer
//!   knows its own projection for a tighter test.
//!
//! # Dimension rule
//!
//! Distances only mean something inside one dimension, so:
//!
//! - Same dimension: plain 3D and horizontal separation.
//! - Different dimension, [`CoordinateScale::X8`] configured, and the pair is exactly nether
//!   (`-1`) / overworld (`0`): the nether side's `x` and `z` are multiplied by 8 to express
//!   them in overworld blocks. `y` is never scaled -- height is not linked between the two.
//!   The distance is flagged [`TeammateIndicator::coordinate_scaled`] and the label gets an
//!   `x8` suffix.
//! - Anything else (end vs overworld, nether vs end, scaling off): no distance, no bearing,
//!   no edge arrow; [`TeammateIndicator::dimension_mismatch`] is set and the label carries the
//!   teammate's dimension instead.
//!
//! A nether teammate is never "in render distance" from the overworld, even when x8 scaling
//! supplies a comparable distance -- rendering is per-dimension.
//!
//! # Snapshot handling
//!
//! - Duplicate UUIDs: the last entry wins (Apollo sends a full replacement snapshot and
//!   protobuf fields are last-wins).
//! - Missing location: no distance or bearing, listed after everyone with a position.
//! - Dead members (health `<= 0`) stay listed with a red fallback marker and a `0` health bar;
//!   the HUD can draw a skull instead.
//! - [`MAX_TEAMMATES`] caps the output after sorting, so the nearest survive.
//! - [`TeamViewConfig::max_distance`] drops members by horizontal distance; members in
//!   another dimension with no comparable position are kept (unknown is not far).

use std::cmp::Ordering;
use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::apollo::common::Uuid;
use crate::apollo::team::TeamMember;

/// Overworld dimension id (matches `apollo::dimension_for_world`).
pub const OVERWORLD_DIMENSION: i32 = 0;
/// Nether dimension id.
pub const NETHER_DIMENSION: i32 = -1;
/// End dimension id.
pub const END_DIMENSION: i32 = 1;

/// One nether block equals eight overworld blocks on the horizontal axes.
pub const NETHER_COORDINATE_SCALE: f64 = 8.0;

/// Default HUD range in blocks.
pub const DEFAULT_MAX_DISTANCE: f64 = 64.0;

/// Hard cap on indicators returned per update, keeping the nearest after sorting.
pub const MAX_TEAMMATES: usize = 32;

/// Fallback marker colour for healthy teammates (`health > 15`).
pub const HEALTH_COLOR_GREEN: u32 = 0xFF55_FF55;
/// Fallback marker colour for hurt teammates (`7 <= health <= 15`).
pub const HEALTH_COLOR_YELLOW: u32 = 0xFFFF_FF55;
/// Fallback marker colour for low or dead teammates (`health < 7`).
pub const HEALTH_COLOR_RED: u32 = 0xFFFF_5555;

/// Health above this is green.
pub const HEALTH_GREEN_ABOVE: f32 = 15.0;
/// Health at or above this (and not green) is yellow.
pub const HEALTH_YELLOW_AT_LEAST: f32 = 7.0;

// ---------------------------------------------------------------------------------------------
// Inputs
// ---------------------------------------------------------------------------------------------

/// A world position in blocks; doubles to match Apollo's `Location` fields.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Position {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl Position {
    pub const fn new(x: f64, y: f64, z: f64) -> Self {
        Self { x, y, z }
    }

    /// Horizontal (xz-plane) separation, the measure render distance uses.
    pub fn horizontal_distance_to(self, other: Self) -> f64 {
        (self.x - other.x).hypot(self.z - other.z)
    }

    /// Full 3D separation.
    pub fn distance_to(self, other: Self) -> f64 {
        self.horizontal_distance_to(other).hypot(self.y - other.y)
    }
}

/// The local player's pose for one HUD update.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct LocalPlayerState {
    pub position: Position,
    /// Minecraft yaw in degrees (`0` faces `+Z`, increases turning right).
    pub yaw: f32,
    /// Dimension id (`0` overworld, `-1` nether, `1` end).
    pub dimension: i32,
    /// Horizontal view radius in blocks (chunks * 16). Non-positive hides everyone but
    /// teammates standing in the same block; NaN is treated as `0`.
    pub render_distance: f32,
}

/// One teammate as the HUD sees it: Apollo `team.v1` fields plus the live health and dimension
/// (team.v1 carries neither; `location.world` yields the dimension when a location is present).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct TeamMemberSnapshot {
    pub uuid: Uuid,
    /// Display name; an empty name falls back to `teammate` in the label.
    pub name: String,
    /// World position; `None` when Apollo sent no location.
    pub position: Option<Position>,
    pub health: f32,
    pub max_health: f32,
    /// Dimension id (`0` overworld, `-1` nether, `1` end).
    pub dimension: i32,
    /// Apollo marker colour (ARGB); `None` falls back to a health-derived colour.
    pub marker_color: Option<u32>,
}

impl TeamMemberSnapshot {
    /// Project an Apollo [`TeamMember`] into a snapshot.
    ///
    /// `team.v1` has no health fields, so the caller supplies the live values it already
    /// tracks. The name prefers `player_display_name`, then the adventure JSON component
    /// text, and the dimension comes from `location.world`.
    pub fn from_apollo(member: &TeamMember, health: f32, max_health: f32) -> Self {
        let name = member
            .player_display_name
            .as_ref()
            .map(|component| component.content.trim().to_string())
            .filter(|text| !text.is_empty())
            .or_else(|| adventure_text(&member.adventure_json_player_name))
            .unwrap_or_default();
        Self {
            uuid: member.player_uuid.unwrap_or_default(),
            name,
            position: member
                .location
                .as_ref()
                .map(|location| Position::new(location.x, location.y, location.z)),
            health,
            max_health,
            dimension: member
                .location
                .as_ref()
                .map(|location| location.dimension())
                .unwrap_or(OVERWORLD_DIMENSION),
            marker_color: member.marker_color,
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Config
// ---------------------------------------------------------------------------------------------

/// How to reconcile coordinates across dimensions.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CoordinateScale {
    /// No reconciliation: different dimensions have no comparable distance.
    #[default]
    None,
    /// Scale nether x/z by 8 when comparing nether and overworld.
    X8,
}

/// HUD knobs for teammate waypoints.
///
/// Every field is consumed by [`compute_indicators`]:
/// `enabled` short-circuits to an empty list, `max_distance` filters, `coordinate_scale`
/// decides cross-dimension distances, `show_distance` controls the label text,
/// `show_health` controls [`TeammateIndicator::health_fraction`] and `show_edges` controls
/// [`TeammateIndicator::edge`].
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct TeamViewConfig {
    pub enabled: bool,
    /// HUD range in blocks, applied to horizontal distance.
    pub max_distance: f64,
    pub show_distance: bool,
    pub show_health: bool,
    pub show_edges: bool,
    pub coordinate_scale: CoordinateScale,
}

impl Default for TeamViewConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            max_distance: DEFAULT_MAX_DISTANCE,
            show_distance: true,
            show_health: true,
            show_edges: true,
            coordinate_scale: CoordinateScale::None,
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Outputs
// ---------------------------------------------------------------------------------------------

/// Which screen edge an off-screen indicator belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum EdgeSide {
    Left,
    Right,
    Top,
    Bottom,
}

/// Where to put an off-screen arrow.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EdgeIndicator {
    /// Clockwise from the top of the screen, `[0, 360)`.
    pub angle: f32,
    pub side: EdgeSide,
}

/// One drawable teammate marker.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TeammateIndicator {
    pub uuid: Uuid,
    pub name: String,
    /// The teammate is in a different dimension than the player.
    pub dimension_mismatch: bool,
    /// The distance was computed after scaling nether coordinates to overworld blocks.
    pub coordinate_scaled: bool,
    pub distance_3d: Option<f64>,
    pub distance_horizontal: Option<f64>,
    /// Degrees relative to the player yaw, `(-180, 180]`; `None` without a usable direction.
    pub bearing: Option<f32>,
    /// Same dimension and within the render radius.
    pub in_render_distance: bool,
    /// Edge arrow when off-screen; `None` when on-screen, disabled, or no bearing exists.
    pub edge: Option<EdgeIndicator>,
    /// ARGB marker colour: Apollo's colour when present, else health-derived.
    pub color: u32,
    /// HUD text, e.g. `Name 42m`, `Name 42m x8` or `Name [nether]`.
    pub label: String,
    /// Health bar fraction `0..=1`; `None` when hidden or `max_health <= 0`.
    pub health_fraction: Option<f32>,
    /// Health is zero or negative.
    pub is_dead: bool,
}

// ---------------------------------------------------------------------------------------------
// Math helpers
// ---------------------------------------------------------------------------------------------

/// Wrap an angle to `(-180, 180]`. Non-finite input wraps to `0`.
pub fn wrap_degrees(deg: f32) -> f32 {
    if !deg.is_finite() {
        return 0.0;
    }
    let mut wrapped = deg % 360.0;
    if wrapped > 180.0 {
        wrapped -= 360.0;
    } else if wrapped <= -180.0 {
        wrapped += 360.0;
    }
    wrapped
}

/// Wrap an angle to `[0, 360)`. Non-finite input wraps to `0`.
pub fn normalize_360(deg: f32) -> f32 {
    if !deg.is_finite() {
        return 0.0;
    }
    let wrapped = deg % 360.0;
    if wrapped < 0.0 {
        wrapped + 360.0
    } else {
        wrapped
    }
}

/// Compass bearing of a direction in degrees, `[0, 360)`, Minecraft convention.
///
/// Returns `None` for a zero-length direction or a non-finite component.
pub fn absolute_bearing(dx: f64, dz: f64) -> Option<f32> {
    if !dx.is_finite() || !dz.is_finite() || (dx == 0.0 && dz == 0.0) {
        return None;
    }
    Some(normalize_360((-dx).atan2(dz).to_degrees() as f32))
}

/// Bearing relative to the player yaw, wrapped to `(-180, 180]`.
pub fn relative_bearing(absolute: f32, yaw: f32) -> f32 {
    wrap_degrees(absolute - yaw)
}

/// Edge arrow placement for a relative bearing.
pub fn edge_indicator(relative_bearing: f32) -> EdgeIndicator {
    let angle = normalize_360(relative_bearing);
    let side = if (45.0..135.0).contains(&angle) {
        EdgeSide::Right
    } else if (135.0..225.0).contains(&angle) {
        EdgeSide::Bottom
    } else if (225.0..315.0).contains(&angle) {
        EdgeSide::Left
    } else {
        EdgeSide::Top
    };
    EdgeIndicator { angle, side }
}

/// Health-derived fallback marker colour: green `> 15`, yellow `7..=15`, red below.
///
/// NaN falls through to red.
pub fn health_color(health: f32) -> u32 {
    if health > HEALTH_GREEN_ABOVE {
        HEALTH_COLOR_GREEN
    } else if health >= HEALTH_YELLOW_AT_LEAST {
        HEALTH_COLOR_YELLOW
    } else {
        HEALTH_COLOR_RED
    }
}

/// Apollo's marker colour when present, else the health fallback.
pub fn marker_color(apollo: Option<u32>, health: f32) -> u32 {
    apollo.unwrap_or_else(|| health_color(health))
}

/// Health bar fraction clamped to `0..=1`; `None` when `max_health` is non-positive or NaN.
pub fn health_fraction(health: f32, max_health: f32) -> Option<f32> {
    if !(max_health > 0.0) {
        return None;
    }
    Some((health / max_health).clamp(0.0, 1.0))
}

/// Human-readable dimension name for labels.
pub fn dimension_name(dimension: i32) -> String {
    match dimension {
        OVERWORLD_DIMENSION => "overworld".to_string(),
        NETHER_DIMENSION => "nether".to_string(),
        END_DIMENSION => "end".to_string(),
        other => format!("dim {other}"),
    }
}

// ---------------------------------------------------------------------------------------------
// Core
// ---------------------------------------------------------------------------------------------

/// Build the sorted, bounded indicator list for one HUD update.
///
/// Order is nearest first by horizontal distance, then name, then UUID (so equal names stay
/// deterministic); members without a comparable position sort last. The result is truncated
/// to [`MAX_TEAMMATES`]. Returns an empty list when `config.enabled` is off.
pub fn compute_indicators(
    members: &[TeamMemberSnapshot],
    player: &LocalPlayerState,
    config: &TeamViewConfig,
) -> Vec<TeammateIndicator> {
    if !config.enabled {
        return Vec::new();
    }

    // Full replacement snapshot: the last entry for a UUID wins, like a protobuf field.
    let mut unique: BTreeMap<u128, &TeamMemberSnapshot> = BTreeMap::new();
    for member in members {
        unique.insert(member.uuid.to_u128(), member);
    }

    let mut indicators: Vec<TeammateIndicator> = unique
        .values()
        .map(|member| indicator_for(member, player, config))
        .filter(|indicator| {
            indicator
                .distance_horizontal
                .map_or(true, |distance| distance <= config.max_distance)
        })
        .collect();

    indicators.sort_by(compare_indicators);
    indicators.truncate(MAX_TEAMMATES);
    indicators
}

fn indicator_for(
    member: &TeamMemberSnapshot,
    player: &LocalPlayerState,
    config: &TeamViewConfig,
) -> TeammateIndicator {
    let dimension_mismatch = member.dimension != player.dimension;
    let delta = comparable_delta(member, player, config);

    let (distance_3d, distance_horizontal, bearing, coordinate_scaled) = match delta {
        Some(delta) => {
            let horizontal = delta.dx.hypot(delta.dz);
            let bearing = absolute_bearing(delta.dx, delta.dz)
                .map(|absolute| relative_bearing(absolute, player.yaw));
            (Some(horizontal.hypot(delta.dy)), Some(horizontal), bearing, delta.scaled)
        }
        None => (None, None, None, false),
    };

    // NaN render distance is "nothing renders", hence max(0.0).
    let render_radius = f64::from(player.render_distance.max(0.0));
    let in_render_distance = !dimension_mismatch
        && distance_horizontal.is_some_and(|distance| distance <= render_radius);

    // Exactly 90 degrees is the edge of the forward half-plane: real FOVs are far narrower,
    // so it gets an arrow rather than being called visible.
    let off_screen =
        !in_render_distance || matches!(bearing, Some(angle) if angle.abs() >= 90.0);
    let edge = if config.show_edges && off_screen {
        bearing.map(edge_indicator)
    } else {
        None
    };

    TeammateIndicator {
        uuid: member.uuid,
        name: member.name.trim().to_string(),
        dimension_mismatch,
        coordinate_scaled,
        distance_3d,
        distance_horizontal,
        bearing,
        in_render_distance,
        edge,
        color: marker_color(member.marker_color, member.health),
        label: label_for(member, distance_horizontal, coordinate_scaled, dimension_mismatch, config),
        health_fraction: if config.show_health {
            health_fraction(member.health, member.max_health)
        } else {
            None
        },
        is_dead: member.health <= 0.0,
    }
}

/// A position delta both sides can share: same dimension, or nether/overworld after scaling.
#[derive(Debug, Clone, Copy)]
struct ComparableDelta {
    dx: f64,
    dy: f64,
    dz: f64,
    /// True when nether coordinates were multiplied into overworld blocks.
    scaled: bool,
}

fn comparable_delta(
    member: &TeamMemberSnapshot,
    player: &LocalPlayerState,
    config: &TeamViewConfig,
) -> Option<ComparableDelta> {
    let member_position = member.position?;
    let mut player_x = player.position.x;
    let mut player_z = player.position.z;
    let mut member_x = member_position.x;
    let mut member_z = member_position.z;

    let scaled = if member.dimension == player.dimension {
        false
    } else if config.coordinate_scale == CoordinateScale::X8
        && is_nether_overworld_pair(player.dimension, member.dimension)
    {
        if player.dimension == NETHER_DIMENSION {
            player_x *= NETHER_COORDINATE_SCALE;
            player_z *= NETHER_COORDINATE_SCALE;
        }
        if member.dimension == NETHER_DIMENSION {
            member_x *= NETHER_COORDINATE_SCALE;
            member_z *= NETHER_COORDINATE_SCALE;
        }
        true
    } else {
        return None;
    };

    Some(ComparableDelta {
        dx: member_x - player_x,
        dy: member_position.y - player.position.y,
        dz: member_z - player_z,
        scaled,
    })
}

fn is_nether_overworld_pair(a: i32, b: i32) -> bool {
    (a == OVERWORLD_DIMENSION && b == NETHER_DIMENSION)
        || (a == NETHER_DIMENSION && b == OVERWORLD_DIMENSION)
}

fn compare_indicators(a: &TeammateIndicator, b: &TeammateIndicator) -> Ordering {
    match (a.distance_horizontal, b.distance_horizontal) {
        (Some(left), Some(right)) => left.total_cmp(&right),
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        (None, None) => Ordering::Equal,
    }
    .then_with(|| a.name.cmp(&b.name))
    .then_with(|| a.uuid.to_u128().cmp(&b.uuid.to_u128()))
}

fn label_for(
    member: &TeamMemberSnapshot,
    distance_horizontal: Option<f64>,
    coordinate_scaled: bool,
    dimension_mismatch: bool,
    config: &TeamViewConfig,
) -> String {
    let name = member.name.trim();
    let mut label = if name.is_empty() {
        "teammate".to_string()
    } else {
        name.to_string()
    };
    let dimension_tag = || format!(" [{}]", dimension_name(member.dimension));
    if config.show_distance {
        match distance_horizontal {
            Some(distance) => {
                label.push_str(&format!(" {distance:.0}m"));
                if coordinate_scaled {
                    label.push_str(" x8");
                }
            }
            None if dimension_mismatch => label.push_str(&dimension_tag()),
            None => {}
        }
    } else if dimension_mismatch {
        label.push_str(&dimension_tag());
    }
    label
}

/// Depth cap for untrusted adventure JSON components.
const MAX_COMPONENT_DEPTH: u32 = 8;

/// Plain text out of an adventure JSON component, falling back to the raw string when the
/// JSON does not parse.
fn adventure_text(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let text = match serde_json::from_str::<serde_json::Value>(trimmed) {
        Ok(value) => {
            let mut out = String::new();
            collect_component_text(&value, &mut out, 0);
            out
        }
        Err(_) => trimmed.to_string(),
    };
    let text = text.trim().to_string();
    (!text.is_empty()).then_some(text)
}

fn collect_component_text(value: &serde_json::Value, out: &mut String, depth: u32) {
    if depth >= MAX_COMPONENT_DEPTH {
        return;
    }
    match value {
        serde_json::Value::String(text) => out.push_str(text),
        serde_json::Value::Array(items) => {
            for item in items {
                collect_component_text(item, out, depth + 1);
            }
        }
        serde_json::Value::Object(map) => {
            if let Some(text) = map.get("text").and_then(|value| value.as_str()) {
                out.push_str(text);
            }
            if let Some(extra) = map.get("extra") {
                collect_component_text(extra, out, depth + 1);
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::apollo::common::{Component, Location};

    fn approx(actual: f32, expected: f32) {
        assert!(
            (actual - expected).abs() < 1e-4,
            "expected {expected}, got {actual}"
        );
    }

    fn uuid_for(name: &str) -> Uuid {
        let mut hash = 0xcbf2_9ce4_8422_2325_u128;
        for byte in name.bytes() {
            hash ^= byte as u128;
            hash = hash.wrapping_mul(0x0100_0000_0000_01b3);
        }
        Uuid::from_u128(hash)
    }

    fn player_state(x: f64, y: f64, z: f64, yaw: f32, dimension: i32, render_distance: f32) -> LocalPlayerState {
        LocalPlayerState {
            position: Position::new(x, y, z),
            yaw,
            dimension,
            render_distance,
        }
    }

    fn member(name: &str, position: Option<Position>, health: f32, dimension: i32) -> TeamMemberSnapshot {
        TeamMemberSnapshot {
            uuid: uuid_for(name),
            name: name.to_string(),
            position,
            health,
            max_health: 20.0,
            dimension,
            marker_color: None,
        }
    }

    fn at(name: &str, x: f64, y: f64, z: f64, dimension: i32) -> TeamMemberSnapshot {
        member(name, Some(Position::new(x, y, z)), 20.0, dimension)
    }

    // -- bearing ------------------------------------------------------------------------------

    #[test]
    fn bearing_eight_compass_directions() {
        // Yaw 0 faces +Z (south). Every direction as (dx, dz) -> compass bearing.
        let cases: [((f64, f64), f32); 8] = [
            ((0.0, 10.0), 0.0),    // south, +Z
            ((-10.0, 10.0), 45.0), // south-west
            ((-10.0, 0.0), 90.0),  // west, -X
            ((-10.0, -10.0), 135.0), // north-west
            ((0.0, -10.0), 180.0), // north, -Z
            ((10.0, -10.0), 225.0), // north-east
            ((10.0, 0.0), 270.0),  // east, +X
            ((10.0, 10.0), 315.0), // south-east
        ];
        for ((dx, dz), expected) in cases {
            let absolute = absolute_bearing(dx, dz).unwrap();
            approx(absolute, expected);
            approx(relative_bearing(absolute, 0.0), wrap_degrees(expected));
        }
        assert_eq!(absolute_bearing(0.0, 0.0), None);
        assert_eq!(absolute_bearing(f64::NAN, 1.0), None);
        assert_eq!(absolute_bearing(1.0, f64::INFINITY), None);
    }

    #[test]
    fn bearing_rotates_with_player_yaw() {
        // Due west (-X): absolute 90.
        let absolute = absolute_bearing(-10.0, 0.0).unwrap();
        approx(relative_bearing(absolute, 0.0), 90.0);
        approx(relative_bearing(absolute, 90.0), 0.0);
        approx(relative_bearing(absolute, 180.0), -90.0);
        approx(relative_bearing(absolute, 270.0), 180.0);
        approx(relative_bearing(absolute, 360.0), 90.0);
        approx(relative_bearing(absolute, -90.0), 180.0);
        approx(relative_bearing(absolute, 450.0), 0.0);
        // Due south (+Z): absolute 0, so facing west (yaw 90) puts it 90 degrees left.
        let south = absolute_bearing(0.0, 10.0).unwrap();
        approx(relative_bearing(south, 90.0), -90.0);
    }

    #[test]
    fn wrap_and_normalize_angles() {
        assert_eq!(wrap_degrees(0.0), 0.0);
        assert_eq!(wrap_degrees(180.0), 180.0);
        assert_eq!(wrap_degrees(-180.0), 180.0);
        approx(wrap_degrees(181.0), -179.0);
        approx(wrap_degrees(-181.0), 179.0);
        assert_eq!(wrap_degrees(540.0), 180.0);
        assert_eq!(wrap_degrees(720.0), 0.0);
        assert_eq!(wrap_degrees(f32::NAN), 0.0);
        assert_eq!(wrap_degrees(f32::INFINITY), 0.0);

        assert_eq!(normalize_360(0.0), 0.0);
        assert_eq!(normalize_360(360.0), 0.0);
        assert_eq!(normalize_360(-90.0), 270.0);
        assert_eq!(normalize_360(270.0), 270.0);
        assert_eq!(normalize_360(450.0), 90.0);
        assert_eq!(normalize_360(f32::NAN), 0.0);
    }

    // -- edge indicator -----------------------------------------------------------------------

    #[test]
    fn edge_indicator_covers_each_side() {
        let cases = [
            (0.0, 0.0, EdgeSide::Top),
            (44.9, 44.9, EdgeSide::Top),
            (45.0, 45.0, EdgeSide::Right),
            (90.0, 90.0, EdgeSide::Right),
            (134.9, 134.9, EdgeSide::Right),
            (135.0, 135.0, EdgeSide::Bottom),
            (180.0, 180.0, EdgeSide::Bottom),
            (224.9, 224.9, EdgeSide::Bottom),
            (225.0, 225.0, EdgeSide::Left),
            (270.0, 270.0, EdgeSide::Left),
            (314.9, 314.9, EdgeSide::Left),
            (315.0, 315.0, EdgeSide::Top),
            (-90.0, 270.0, EdgeSide::Left),
            (359.0, 359.0, EdgeSide::Top),
            (360.0, 0.0, EdgeSide::Top),
            (450.0, 90.0, EdgeSide::Right),
        ];
        for (relative, angle, side) in cases {
            let edge = edge_indicator(relative);
            approx(edge.angle, angle);
            assert_eq!(edge.side, side, "relative bearing {relative}");
        }
    }

    // -- dimensions ---------------------------------------------------------------------------

    #[test]
    fn dimension_mismatch_without_scaling_has_no_distance() {
        let player = player_state(0.0, 64.0, 0.0, 0.0, OVERWORLD_DIMENSION, 128.0);
        let config = TeamViewConfig::default();
        let nether = at("Astra", 10.0, 64.0, 0.0, NETHER_DIMENSION);
        let list = compute_indicators(&[nether], &player, &config);
        assert_eq!(list.len(), 1);
        let indicator = &list[0];
        assert!(indicator.dimension_mismatch);
        assert!(!indicator.coordinate_scaled);
        assert_eq!(indicator.distance_3d, None);
        assert_eq!(indicator.distance_horizontal, None);
        assert_eq!(indicator.bearing, None);
        assert!(!indicator.in_render_distance);
        assert_eq!(indicator.edge, None);
        assert_eq!(indicator.label, "Astra [nether]");

        let end = at("Astra", 10.0, 64.0, 0.0, END_DIMENSION);
        let list = compute_indicators(&[end], &player, &config);
        assert_eq!(list[0].label, "Astra [end]");
        assert!(!list[0].coordinate_scaled);
    }

    #[test]
    fn x8_scaling_compares_nether_and_overworld() {
        let config = TeamViewConfig {
            coordinate_scale: CoordinateScale::X8,
            max_distance: 128.0,
            ..TeamViewConfig::default()
        };
        // Overworld player, nether teammate 10 blocks east: 80 overworld blocks.
        let player = player_state(0.0, 64.0, 0.0, 0.0, OVERWORLD_DIMENSION, 128.0);
        let list = compute_indicators(&[at("Astra", 10.0, 64.0, 0.0, NETHER_DIMENSION)], &player, &config);
        let indicator = &list[0];
        assert!(indicator.dimension_mismatch);
        assert!(indicator.coordinate_scaled);
        assert_eq!(indicator.distance_horizontal, Some(80.0));
        assert_eq!(indicator.distance_3d, Some(80.0));
        approx(indicator.bearing.unwrap(), -90.0);
        assert_eq!(indicator.edge.unwrap().side, EdgeSide::Left);
        assert!(!indicator.in_render_distance, "another dimension never renders");
        assert_eq!(indicator.label, "Astra 80m x8");

        // Nether player, overworld teammate: the player's side is scaled instead.
        let nether_player = player_state(10.0, 64.0, 0.0, 0.0, NETHER_DIMENSION, 128.0);
        let list = compute_indicators(&[at("Astra", 80.0, 64.0, 0.0, OVERWORLD_DIMENSION)], &nether_player, &config);
        assert_eq!(list[0].distance_horizontal, Some(0.0));
        assert_eq!(list[0].label, "Astra 0m x8");

        // End vs overworld is not a scalable pair.
        let list = compute_indicators(&[at("Astra", 10.0, 64.0, 0.0, END_DIMENSION)], &player, &config);
        assert_eq!(list[0].distance_horizontal, None);
        assert!(!list[0].coordinate_scaled);
    }

    #[test]
    fn y_is_not_scaled_across_dimensions() {
        let config = TeamViewConfig {
            coordinate_scale: CoordinateScale::X8,
            max_distance: 128.0,
            ..TeamViewConfig::default()
        };
        let player = player_state(0.0, 0.0, 0.0, 0.0, OVERWORLD_DIMENSION, 128.0);
        let list = compute_indicators(&[at("Astra", 0.0, 10.0, 0.0, NETHER_DIMENSION)], &player, &config);
        assert_eq!(list[0].distance_horizontal, Some(0.0));
        assert_eq!(list[0].distance_3d, Some(10.0));
    }

    // -- colour / health ----------------------------------------------------------------------

    #[test]
    fn colour_thresholds() {
        assert_eq!(health_color(20.0), HEALTH_COLOR_GREEN);
        assert_eq!(health_color(15.001), HEALTH_COLOR_GREEN);
        assert_eq!(health_color(15.0), HEALTH_COLOR_YELLOW);
        assert_eq!(health_color(10.0), HEALTH_COLOR_YELLOW);
        assert_eq!(health_color(7.0), HEALTH_COLOR_YELLOW);
        assert_eq!(health_color(6.999), HEALTH_COLOR_RED);
        assert_eq!(health_color(0.0), HEALTH_COLOR_RED);
        assert_eq!(health_color(-5.0), HEALTH_COLOR_RED);
        assert_eq!(health_color(f32::NAN), HEALTH_COLOR_RED);

        assert_eq!(marker_color(Some(0xFF00_00FF), 20.0), 0xFF00_00FF);
        assert_eq!(marker_color(None, 20.0), HEALTH_COLOR_GREEN);
        assert_eq!(marker_color(None, 8.0), HEALTH_COLOR_YELLOW);
    }

    #[test]
    fn health_fraction_clamps_and_rejects_bad_max() {
        assert_eq!(health_fraction(20.0, 20.0), Some(1.0));
        assert_eq!(health_fraction(10.0, 20.0), Some(0.5));
        assert_eq!(health_fraction(30.0, 20.0), Some(1.0));
        assert_eq!(health_fraction(0.0, 20.0), Some(0.0));
        assert_eq!(health_fraction(-5.0, 20.0), Some(0.0));
        assert_eq!(health_fraction(10.0, 0.0), None);
        assert_eq!(health_fraction(10.0, -1.0), None);
        assert_eq!(health_fraction(10.0, f32::NAN), None);

        let config = TeamViewConfig {
            show_health: false,
            ..TeamViewConfig::default()
        };
        let player = player_state(0.0, 0.0, 0.0, 0.0, OVERWORLD_DIMENSION, 128.0);
        let list = compute_indicators(&[at("Astra", 0.0, 0.0, 5.0, OVERWORLD_DIMENSION)], &player, &config);
        assert_eq!(list[0].health_fraction, None);
    }

    // -- sorting / duplicates / dead / bounds ---------------------------------------------------

    #[test]
    fn sorts_nearest_first_then_name() {
        let player = player_state(0.0, 0.0, 0.0, 0.0, OVERWORLD_DIMENSION, 128.0);
        let members = vec![
            at("Bravo", 0.0, 0.0, 10.0, OVERWORLD_DIMENSION),
            at("alpha", 0.0, 0.0, 5.0, OVERWORLD_DIMENSION),
            at("Alpha", 0.0, 0.0, 5.0, OVERWORLD_DIMENSION),
            member("Zulu", None, 20.0, OVERWORLD_DIMENSION),
        ];
        let list = compute_indicators(&members, &player, &TeamViewConfig::default());
        let names: Vec<&str> = list.iter().map(|i| i.name.as_str()).collect();
        assert_eq!(names, vec!["Alpha", "alpha", "Bravo", "Zulu"]);
        // Missing position is last and carries no distance.
        assert_eq!(list[3].distance_horizontal, None);
        assert_eq!(list[3].label, "Zulu");
    }

    #[test]
    fn duplicate_uuids_keep_the_last_snapshot() {
        let player = player_state(0.0, 0.0, 0.0, 0.0, OVERWORLD_DIMENSION, 128.0);
        let uuid = uuid_for("Astra");
        let stale = TeamMemberSnapshot {
            uuid,
            name: "Astra".to_string(),
            position: Some(Position::new(0.0, 0.0, 5.0)),
            health: 20.0,
            max_health: 20.0,
            dimension: OVERWORLD_DIMENSION,
            marker_color: None,
        };
        let fresh = TeamMemberSnapshot {
            name: "Astra2".to_string(),
            position: Some(Position::new(0.0, 0.0, 20.0)),
            health: 10.0,
            ..stale.clone()
        };
        let list = compute_indicators(&[stale, fresh], &player, &TeamViewConfig::default());
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].name, "Astra2");
        assert_eq!(list[0].distance_horizontal, Some(20.0));
        assert_eq!(list[0].health_fraction, Some(0.5));
    }

    #[test]
    fn dead_members_stay_listed_with_red_marker() {
        let player = player_state(0.0, 0.0, 0.0, 0.0, OVERWORLD_DIMENSION, 128.0);
        let dead = member("Ghost", Some(Position::new(0.0, 0.0, 3.0)), 0.0, OVERWORLD_DIMENSION);
        let negative = member("Worse", Some(Position::new(0.0, 0.0, 4.0)), -2.0, OVERWORLD_DIMENSION);
        let no_max = TeamMemberSnapshot {
            max_health: 0.0,
            ..member("NoMax", Some(Position::new(0.0, 0.0, 5.0)), 5.0, OVERWORLD_DIMENSION)
        };
        let list = compute_indicators(&[dead, negative, no_max], &player, &TeamViewConfig::default());
        assert_eq!(list.len(), 3);
        assert!(list[0].is_dead);
        assert_eq!(list[0].color, HEALTH_COLOR_RED);
        assert_eq!(list[0].health_fraction, Some(0.0));
        assert!(list[1].is_dead);
        assert!(!list[2].is_dead);
        assert_eq!(list[2].health_fraction, None);
    }

    #[test]
    fn bounds_keep_the_nearest() {
        let player = player_state(0.0, 0.0, 0.0, 0.0, OVERWORLD_DIMENSION, 128.0);
        let config = TeamViewConfig {
            max_distance: 1000.0,
            ..TeamViewConfig::default()
        };
        let members: Vec<TeamMemberSnapshot> = (1..=40)
            .map(|i| {
                at(
                    &format!("T{i:02}"),
                    0.0,
                    0.0,
                    i as f64,
                    OVERWORLD_DIMENSION,
                )
            })
            .collect();
        let list = compute_indicators(&members, &player, &config);
        assert_eq!(list.len(), MAX_TEAMMATES);
        assert_eq!(list[0].distance_horizontal, Some(1.0));
        assert_eq!(list[MAX_TEAMMATES - 1].distance_horizontal, Some(MAX_TEAMMATES as f64));
    }

    #[test]
    fn max_distance_filters_and_enabled_short_circuits() {
        let player = player_state(0.0, 0.0, 0.0, 0.0, OVERWORLD_DIMENSION, 128.0);
        let members = vec![
            at("Near", 0.0, 0.0, 10.0, OVERWORLD_DIMENSION),
            at("Edge", 0.0, 0.0, 64.0, OVERWORLD_DIMENSION),
            at("Far", 0.0, 0.0, 64.5, OVERWORLD_DIMENSION),
            at("Other", 0.0, 0.0, 500.0, NETHER_DIMENSION),
        ];
        let list = compute_indicators(&members, &player, &TeamViewConfig::default());
        let names: Vec<&str> = list.iter().map(|i| i.name.as_str()).collect();
        // Far is dropped at 64.5 > 64; Other has no comparable distance so it is kept.
        assert_eq!(names, vec!["Near", "Edge", "Other"]);

        let tight = TeamViewConfig {
            max_distance: 0.0,
            ..TeamViewConfig::default()
        };
        let list = compute_indicators(&members, &player, &tight);
        let names: Vec<&str> = list.iter().map(|i| i.name.as_str()).collect();
        assert_eq!(names, vec!["Other"]);

        let off = TeamViewConfig {
            enabled: false,
            ..TeamViewConfig::default()
        };
        assert!(compute_indicators(&members, &player, &off).is_empty());
    }

    // -- render distance / edges ---------------------------------------------------------------

    #[test]
    fn render_distance_and_edge_indicators() {
        let player = player_state(0.0, 0.0, 0.0, 0.0, OVERWORLD_DIMENSION, 16.0);
        let config = TeamViewConfig {
            max_distance: 128.0,
            ..TeamViewConfig::default()
        };
        let members = vec![
            at("Ahead", 0.0, 0.0, 10.0, OVERWORLD_DIMENSION),
            at("FarAhead", 0.0, 0.0, 30.0, OVERWORLD_DIMENSION),
            at("Behind", 0.0, 0.0, -10.0, OVERWORLD_DIMENSION),
            at("Right", -10.0, 0.0, 0.0, OVERWORLD_DIMENSION),
            at("Left", 10.0, 0.0, 0.0, OVERWORLD_DIMENSION),
            at("Here", 0.0, 0.0, 0.0, OVERWORLD_DIMENSION),
        ];
        let list = compute_indicators(&members, &player, &config);
        let find = |name: &str| list.iter().find(|i| i.name == name).unwrap();

        assert!(find("Ahead").in_render_distance);
        assert_eq!(find("Ahead").edge, None);

        assert!(!find("FarAhead").in_render_distance);
        assert_eq!(find("FarAhead").edge.unwrap().side, EdgeSide::Top);

        assert!(find("Behind").in_render_distance);
        assert_eq!(find("Behind").edge.unwrap().side, EdgeSide::Bottom);

        assert_eq!(find("Right").edge.unwrap().side, EdgeSide::Right);
        assert_eq!(find("Left").edge.unwrap().side, EdgeSide::Left);

        let here = find("Here");
        assert_eq!(here.distance_horizontal, Some(0.0));
        assert_eq!(here.bearing, None);
        assert_eq!(here.edge, None);
        assert!(here.in_render_distance);

        // Edges off: no arrow anywhere.
        let no_edges = TeamViewConfig {
            show_edges: false,
            ..config
        };
        let list = compute_indicators(&members, &player, &no_edges);
        assert!(list.iter().all(|indicator| indicator.edge.is_none()));
    }

    // -- labels -------------------------------------------------------------------------------

    #[test]
    fn labels_follow_config() {
        let player = player_state(0.0, 0.0, 0.0, 0.0, OVERWORLD_DIMENSION, 128.0);
        let config = TeamViewConfig {
            max_distance: 128.0,
            ..TeamViewConfig::default()
        };
        let list = compute_indicators(&[at("Astra", 0.0, 0.0, 42.4, OVERWORLD_DIMENSION)], &player, &config);
        assert_eq!(list[0].label, "Astra 42m");

        let no_distance = TeamViewConfig {
            show_distance: false,
            ..config
        };
        let list = compute_indicators(&[at("Astra", 0.0, 0.0, 42.4, OVERWORLD_DIMENSION)], &player, &no_distance);
        assert_eq!(list[0].label, "Astra");

        // Empty names fall back to "teammate".
        let list = compute_indicators(&[at("", 0.0, 0.0, 5.0, OVERWORLD_DIMENSION)], &player, &config);
        assert_eq!(list[0].label, "teammate 5m");
    }

    // -- config / serde -----------------------------------------------------------------------

    #[test]
    fn config_defaults_and_serde() {
        let config = TeamViewConfig::default();
        assert!(config.enabled);
        assert_eq!(config.max_distance, 64.0);
        assert!(config.show_distance && config.show_health && config.show_edges);
        assert_eq!(config.coordinate_scale, CoordinateScale::None);

        let json = serde_json::to_value(config).unwrap();
        assert_eq!(json["coordinateScale"], "none");
        assert_eq!(json["maxDistance"], 64.0);

        let parsed: TeamViewConfig =
            serde_json::from_str(r#"{"enabled":false,"maxDistance":32.0,"coordinateScale":"x8"}"#)
                .unwrap();
        assert!(!parsed.enabled);
        assert_eq!(parsed.max_distance, 32.0);
        assert_eq!(parsed.coordinate_scale, CoordinateScale::X8);
        assert!(parsed.show_edges, "missing fields keep their defaults");

        let round = serde_json::from_str::<TeamViewConfig>(&serde_json::to_string(&parsed).unwrap()).unwrap();
        assert_eq!(round, parsed);
        assert_eq!(serde_json::to_string(&CoordinateScale::X8).unwrap(), "\"x8\"");
    }

    #[test]
    fn indicator_serializes_camel_case_for_the_hud() {
        let player = player_state(0.0, 0.0, 0.0, 0.0, OVERWORLD_DIMENSION, 16.0);
        let list = compute_indicators(
            &[at("Astra", 10.0, 0.0, 0.0, OVERWORLD_DIMENSION)],
            &player,
            &TeamViewConfig::default(),
        );
        let json = serde_json::to_value(&list[0]).unwrap();
        assert_eq!(json["distanceHorizontal"], 10.0);
        assert_eq!(json["distance3d"], 10.0);
        assert_eq!(json["healthFraction"], 1.0);
        assert_eq!(json["edge"]["side"], "left");
        assert_eq!(json["edge"]["angle"], 270.0);
        assert_eq!(json["isDead"], false);
    }

    // -- Apollo bridge ------------------------------------------------------------------------

    #[test]
    fn snapshot_from_apollo_member() {
        let team_member = TeamMember {
            player_uuid: Some(Uuid::from_u128(0xDEAD_BEEF)),
            player_display_name: Some(Component {
                content: " Steve ".to_string(),
                ..Component::default()
            }),
            location: Some(Location {
                world: "world_nether".to_string(),
                x: 10.0,
                y: 64.0,
                z: -2.0,
            }),
            marker_color: Some(0xFF00_FF00),
            adventure_json_player_name: String::new(),
        };
        let snapshot = TeamMemberSnapshot::from_apollo(&team_member, 18.0, 20.0);
        assert_eq!(snapshot.uuid, Uuid::from_u128(0xDEAD_BEEF));
        assert_eq!(snapshot.name, "Steve");
        assert_eq!(snapshot.position, Some(Position::new(10.0, 64.0, -2.0)));
        assert_eq!(snapshot.dimension, NETHER_DIMENSION);
        assert_eq!(snapshot.marker_color, Some(0xFF00_FF00));
        assert_eq!(snapshot.health, 18.0);
        assert_eq!(snapshot.max_health, 20.0);

        // Display name empty -> adventure JSON component text.
        let fallback = TeamMember {
            player_display_name: Some(Component::default()),
            adventure_json_player_name: r#"{"text":"Alex","extra":[{"text":"!"}]}"#.to_string(),
            ..team_member.clone()
        };
        assert_eq!(TeamMemberSnapshot::from_apollo(&fallback, 20.0, 20.0).name, "Alex!");

        // Unparseable adventure JSON -> raw string.
        let raw = TeamMember {
            player_display_name: None,
            adventure_json_player_name: "plain".to_string(),
            ..team_member
        };
        assert_eq!(TeamMemberSnapshot::from_apollo(&raw, 20.0, 20.0).name, "plain");
    }
}
