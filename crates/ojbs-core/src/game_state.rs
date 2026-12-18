//! Live game-state snapshot shared between the agent (in-process) and the HUD (external).
//!
//! The agent writes the file atomically from its tick hook; the HUD reads it each frame and
//! ignores snapshots that are not fresh. Every field is optional on read: an older agent or a
//! partial write that somehow survived a crash degrades to defaults instead of failing.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

/// Wall-clock milliseconds since the Unix epoch.
pub fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// One active potion effect on the local player, straight from `pr.bl()` (`pf` entries).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PotionEffect {
    /// 1.8.9 potion id (1 speed, 2 slowness, 3 haste, ... 23 saturation).
    pub id: i32,
    /// Remaining duration in ticks (20 ticks = 1 second; 0 for instant effects).
    pub duration: i32,
    /// 0 = level I, 1 = level II, ...
    pub amplifier: i32,
}

impl Default for PotionEffect {
    fn default() -> Self {
        Self {
            id: 0,
            duration: 0,
            amplifier: 0,
        }
    }
}

impl PotionEffect {
    /// Vanilla 1.8.9 display name for a potion id.
    pub fn name(&self) -> &'static str {
        potion_name(self.id)
    }

    /// Remaining duration as `M:SS` (or `0:00` once expired).
    pub fn remaining_text(&self) -> String {
        format_mmss(self.duration)
    }

    /// Roman level numeral (amplifier 0 → "I").
    pub fn level_text(&self) -> String {
        roman(self.amplifier.saturating_add(1).max(1) as u32)
    }

    /// `Speed II 1:23`, the line Lunar prints in its Potion Effects panel.
    pub fn label(&self) -> String {
        format!("{} {} {}", self.name(), self.level_text(), self.remaining_text())
    }
}

/// Vanilla 1.8.9 potion names by numeric id.
pub fn potion_name(id: i32) -> &'static str {
    match id {
        1 => "Speed",
        2 => "Slowness",
        3 => "Haste",
        4 => "Mining Fatigue",
        5 => "Strength",
        6 => "Instant Health",
        7 => "Instant Damage",
        8 => "Jump Boost",
        9 => "Nausea",
        10 => "Regeneration",
        11 => "Resistance",
        12 => "Fire Resistance",
        13 => "Water Breathing",
        14 => "Invisibility",
        15 => "Blindness",
        16 => "Night Vision",
        17 => "Hunger",
        18 => "Weakness",
        19 => "Poison",
        20 => "Wither",
        21 => "Health Boost",
        22 => "Absorption",
        23 => "Saturation",
        _ => "Unknown",
    }
}

/// Format a tick count as `M:SS` (ticks / 20, rounded down).
pub fn format_mmss(ticks: i32) -> String {
    let secs = (ticks.max(0) / 20) as u32;
    format!("{}:{:02}", secs / 60, secs % 60)
}

/// Upper-case Roman numeral for 1..=20; larger values fall back to decimal.
pub fn roman(mut n: u32) -> String {
    if n == 0 || n > 20 {
        return n.to_string();
    }
    const TABLE: &[(u32, &str)] = &[
        (10, "X"),
        (9, "IX"),
        (5, "V"),
        (4, "IV"),
        (1, "I"),
    ];
    let mut out = String::new();
    for &(value, glyph) in TABLE {
        while n >= value {
            out.push_str(glyph);
            n -= value;
        }
    }
    out
}

/// Maximum characters kept from a display string before it is truncated with `...`.
pub const MAX_SIDEBAR_TITLE_CHARS: usize = 64;
/// Maximum scoreboard sidebar lines carried in a snapshot (vanilla sidebar limit is 15).
pub const MAX_SIDEBAR_LINES: usize = 15;
/// Maximum characters kept per scoreboard sidebar line.
pub const MAX_SIDEBAR_LINE_CHARS: usize = 128;
/// Maximum visible tab-list entries shown by the HUD (the agent may send more).
pub const MAX_TAB_PLAYERS: usize = 20;
/// Maximum characters kept per tab-list entry.
pub const MAX_TAB_PLAYER_CHARS: usize = 48;
/// Maximum characters kept from a held item's display name.
pub const MAX_HELD_ITEM_CHARS: usize = 64;
/// Upper bound on a displayed item stack count; larger values clamp here.
pub const MAX_HELD_COUNT: i32 = 9999;

/// Replace control characters with spaces, trim, and cap at `max_chars` characters
/// (truncated strings get a trailing `...`). Pure, so the HUD and tests share one rule.
pub fn clean_display_text(raw: &str, max_chars: usize) -> String {
    let cleaned: String = raw
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    let trimmed = cleaned.trim();
    if trimmed.chars().count() <= max_chars {
        return trimmed.to_string();
    }
    let mut out: String = trimmed.chars().take(max_chars).collect();
    out.truncate(out.trim_end().len());
    out.push_str("...");
    out
}

/// Snapshot of the local player's world. `in_game` is false while the player is on a menu or
/// the world is unloading; the remaining fields keep their last values.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct GameState {
    pub in_game: bool,
    pub x: f64,
    pub y: f64,
    pub z: f64,
    /// Degrees, Minecraft convention: 0 = south (+Z), 90 = west (-X).
    pub yaw: f32,
    /// Degrees: -90 = straight up, 90 = straight down.
    pub pitch: f32,
    /// -1 nether, 0 overworld, 1 end.
    pub dimension: i32,
    pub health: f32,
    /// Food bar level, 0..20 (`xg.a`).
    pub food: f32,
    /// Saturation, 0..=food (`xg.b`).
    pub saturation: f32,
    pub xp_level: i32,
    pub xp_total: i32,
    /// Progress toward the next level, 0.0..1.0 (`wn.bD`).
    pub xp_progress: f32,
    /// Fraction of armor slots filled, 0.0..1.0 (`wn.bY()`).
    pub armor: f32,
    /// Active potion effects (`pr.bl()`), capped at 32 entries.
    pub effects: Vec<PotionEffect>,
    pub fps: i32,
    /// Server-list latency in ms; -1 when unknown (singleplayer or not queried).
    pub ping: i32,
    /// `host:port` of the connected server, empty in singleplayer.
    pub server: String,
    /// World/save name (the level name on multiplayer).
    pub world: String,
    /// In-game day number (`totalWorldTime / 24000 + 1`, `ato.g()`); 0 before the first read.
    pub day: i32,
    /// JVM heap in use, MB (`Runtime.totalMemory() - freeMemory()`).
    pub memory_used_mb: u32,
    /// JVM heap ceiling, MB (`Runtime.maxMemory()`, falling back to `totalMemory()`).
    pub memory_total_mb: u32,
    /// Player velocity X in blocks per tick (`thePlayer.motionX` from the agent tick hook;
    /// 0.0 when unknown or standing still). Multiply by 20 for blocks per second — displayed
    /// speed is bounded to 0..=100 blocks/s.
    pub motion_x: f64,
    /// Player velocity Y in blocks per tick (`thePlayer.motionY`; negative when falling).
    pub motion_y: f64,
    /// Player velocity Z in blocks per tick (`thePlayer.motionZ`).
    pub motion_z: f64,
    /// Last outgoing attack reach in blocks (`playerController.getBlockReachDistance()` plus
    /// the entity hit distance recorded on the last `attackEntity` call). 0.0 = unknown;
    /// values outside 0..=16 are treated as unknown/out of range for display.
    pub reach: f32,
    /// Scoreboard sidebar title (`scoreboard.getObjectiveInDisplaySlot(1).getDisplayName()`),
    /// stripped of formatting by the agent; empty when no sidebar. Display-capped at
    /// `MAX_SIDEBAR_TITLE_CHARS`, control characters replaced.
    pub sidebar_title: String,
    /// Scoreboard sidebar display lines top to bottom (team prefix + player + suffix), plain
    /// text; empty when no sidebar. Display-capped at `MAX_SIDEBAR_LINES` lines of
    /// `MAX_SIDEBAR_LINE_CHARS` characters each.
    pub sidebar_lines: Vec<String>,
    /// Visible tab-list player entries (the `NetHandlerPlayClient` player-info map, names or
    /// display names in list order); empty when the tab list is closed. Display-capped at
    /// `MAX_TAB_PLAYERS` entries of `MAX_TAB_PLAYER_CHARS` characters each.
    pub tab_players: Vec<String>,
    /// Held item display name (`heldItem.getDisplayName()`); empty when the hand is empty.
    /// Display-capped at `MAX_HELD_ITEM_CHARS`, control characters replaced.
    pub held_item: String,
    /// Held item stack size (`heldItem.stackSize`); 0 or 1 renders the name alone, values
    /// above 1 render ` xN`, clamped to `MAX_HELD_COUNT`.
    pub held_count: i32,
    pub updated_ms: u64,
}

impl Default for GameState {
    fn default() -> Self {
        Self {
            in_game: false,
            x: 0.0,
            y: 0.0,
            z: 0.0,
            yaw: 0.0,
            pitch: 0.0,
            dimension: 0,
            health: 20.0,
            food: 20.0,
            saturation: 5.0,
            xp_level: 0,
            xp_total: 0,
            xp_progress: 0.0,
            armor: 0.0,
            effects: Vec::new(),
            fps: 0,
            ping: -1,
            server: String::new(),
            world: String::new(),
            day: 0,
            memory_used_mb: 0,
            memory_total_mb: 0,
            motion_x: 0.0,
            motion_y: 0.0,
            motion_z: 0.0,
            reach: 0.0,
            sidebar_title: String::new(),
            sidebar_lines: Vec::new(),
            tab_players: Vec::new(),
            held_item: String::new(),
            held_count: 0,
            updated_ms: 0,
        }
    }
}

impl GameState {
    /// True when the snapshot says the player is in a world and it was refreshed within
    /// `max_age_ms` of `now`.
    pub fn is_fresh(&self, now: u64, max_age_ms: u64) -> bool {
        self.in_game && self.updated_ms != 0 && now.saturating_sub(self.updated_ms) <= max_age_ms
    }

    /// Serialize and replace `path` atomically (temp sibling + rename).
    pub fn save(&self, path: &Path) -> io::Result<()> {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent)?;
            }
        }
        let bytes = serde_json::to_vec_pretty(self).map_err(io::Error::other)?;
        let tmp = temp_sibling(path);
        fs::write(&tmp, &bytes)?;
        if let Err(first) = fs::rename(&tmp, path) {
            // Another process (the HUD) may hold the destination open on Windows.
            let removed = path.exists() && fs::remove_file(path).is_ok();
            if !removed || fs::rename(&tmp, path).is_err() {
                let _ = fs::remove_file(&tmp);
                return Err(first);
            }
        }
        Ok(())
    }

    /// Load a snapshot; `None` when the file is missing or unreadable/unparseable.
    pub fn load(path: &Path) -> Option<GameState> {
        let bytes = fs::read(path).ok()?;
        serde_json::from_slice(&bytes).ok()
    }
}

fn temp_sibling(path: &Path) -> PathBuf {
    let mut name = path
        .file_name()
        .map(|s| s.to_os_string())
        .unwrap_or_default();
    name.push(".ojbs-tmp");
    path.with_file_name(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("ojbs-gamestate-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn round_trips_through_disk_without_leaving_the_temp_file() {
        let dir = temp_dir("roundtrip");
        let path = dir.join("state.json");
        let state = GameState {
            in_game: true,
            x: 123.5,
            y: 64.0,
            z: -987.25,
            yaw: 180.0,
            pitch: -12.5,
            dimension: -1,
            health: 17.5,
            food: 14.0,
            saturation: 3.5,
            xp_level: 27,
            xp_total: 1234,
            xp_progress: 0.5,
            armor: 0.75,
            effects: vec![
                PotionEffect { id: 1, duration: 1234, amplifier: 1 },
                PotionEffect { id: 16, duration: 200, amplifier: 0 },
            ],
            fps: 240,
            ping: 42,
            server: "mc.example.net:25565".into(),
            world: "world".into(),
            day: 42,
            memory_used_mb: 512,
            memory_total_mb: 2048,
            motion_x: 0.25,
            motion_y: -0.08,
            motion_z: -0.31,
            reach: 3.0,
            sidebar_title: "OJBS".into(),
            sidebar_lines: vec!["Online: 12".into(), "Queue: 3".into()],
            tab_players: vec!["killywilly".into(), "olliE".into()],
            held_item: "Diamond Sword".into(),
            held_count: 1,
            updated_ms: 1_700_000_000_000,
        };
        state.save(&path).unwrap();
        let back = GameState::load(&path).unwrap();
        assert_eq!(back, state);
        assert!(!temp_sibling(&path).exists(), "temp sibling must be renamed away");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn old_snapshots_without_new_fields_load_with_defaults() {
        let legacy = r#"{"in_game":true,"x":5.0,"health":12.0,"updated_ms":99}"#;
        let state: GameState = serde_json::from_str(legacy).unwrap();
        assert!(state.in_game);
        assert_eq!(state.x, 5.0);
        assert_eq!(state.food, 20.0);
        assert_eq!(state.saturation, 5.0);
        assert_eq!(state.xp_level, 0);
        assert!(state.effects.is_empty());
        assert_eq!(state.day, 0);
        assert_eq!(state.memory_used_mb, 0);
        assert_eq!(state.memory_total_mb, 0);
        assert_eq!(state.motion_x, 0.0);
        assert_eq!(state.motion_y, 0.0);
        assert_eq!(state.motion_z, 0.0);
        assert_eq!(state.reach, 0.0);
        assert!(state.sidebar_title.is_empty());
        assert!(state.sidebar_lines.is_empty());
        assert!(state.tab_players.is_empty());
        assert!(state.held_item.is_empty());
        assert_eq!(state.held_count, 0);
    }

    #[test]
    fn parity_fields_round_trip_and_partial_json_fills_them() {
        let state = GameState {
            in_game: true,
            motion_x: 0.25,
            motion_y: -0.08,
            motion_z: 0.4,
            reach: 3.0,
            sidebar_title: "OJBS".into(),
            sidebar_lines: vec!["Line one".into()],
            tab_players: vec!["killywilly".into()],
            held_item: "Diamond Sword".into(),
            held_count: 1,
            ..Default::default()
        };
        let json = serde_json::to_string(&state).unwrap();
        let back: GameState = serde_json::from_str(&json).unwrap();
        assert_eq!(back, state);

        let partial: GameState = serde_json::from_str(r#"{"motion_x":0.5,"reach":2.5}"#).unwrap();
        assert_eq!(partial.motion_x, 0.5);
        assert_eq!(partial.motion_z, 0.0);
        assert_eq!(partial.reach, 2.5);
        assert!(partial.sidebar_lines.is_empty());
        assert_eq!(partial.held_count, 0);
    }

    #[test]
    fn clean_display_text_sanitizes_and_caps() {
        assert_eq!(clean_display_text("  Speed II\t1:23\n", 64), "Speed II 1:23");
        assert_eq!(clean_display_text("a\u{0007}b", 64), "a b");
        assert_eq!(clean_display_text("abc", 3), "abc");
        assert_eq!(clean_display_text("abcdef", 3), "abc...");
        assert_eq!(clean_display_text("   ", 8), "");
        let long = "x".repeat(200);
        assert_eq!(clean_display_text(&long, 8), "xxxxxxxx...");
    }

    #[test]
    fn potion_labels_and_names() {
        assert_eq!(potion_name(1), "Speed");
        assert_eq!(potion_name(16), "Night Vision");
        assert_eq!(potion_name(23), "Saturation");
        assert_eq!(potion_name(999), "Unknown");
        let speed = PotionEffect { id: 1, duration: 1234, amplifier: 1 };
        assert_eq!(speed.remaining_text(), "1:01");
        assert_eq!(speed.level_text(), "II");
        assert_eq!(speed.label(), "Speed II 1:01");
        let instant = PotionEffect { id: 6, duration: 0, amplifier: 0 };
        assert_eq!(instant.label(), "Instant Health I 0:00");
        let negative = PotionEffect { id: 19, duration: -5, amplifier: 0 };
        assert_eq!(negative.remaining_text(), "0:00");
    }

    #[test]
    fn roman_and_mmss_edges() {
        assert_eq!(roman(1), "I");
        assert_eq!(roman(4), "IV");
        assert_eq!(roman(9), "IX");
        assert_eq!(roman(14), "XIV");
        assert_eq!(roman(20), "XX");
        assert_eq!(roman(21), "21");
        assert_eq!(roman(0), "0");
        assert_eq!(format_mmss(0), "0:00");
        assert_eq!(format_mmss(20), "0:01");
        assert_eq!(format_mmss(2399), "1:59");
        assert_eq!(format_mmss(12000), "10:00");
    }

    #[test]
    fn missing_or_garbage_file_loads_as_none() {
        let dir = temp_dir("missing");
        assert!(GameState::load(&dir.join("nope.json")).is_none());
        let bad = dir.join("bad.json");
        fs::write(&bad, b"{ not json").unwrap();
        assert!(GameState::load(&bad).is_none());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn partial_json_fills_defaults() {
        let state: GameState = serde_json::from_str(r#"{"in_game":true,"x":1.0}"#).unwrap();
        assert!(state.in_game);
        assert_eq!(state.x, 1.0);
        assert_eq!(state.y, 0.0);
        assert_eq!(state.health, 20.0);
        assert_eq!(state.ping, -1);
    }

    #[test]
    fn freshness_window() {
        let mut s = GameState::default();
        s.updated_ms = 10_000;
        s.in_game = true;
        assert!(s.is_fresh(10_500, 2_000));
        assert!(!s.is_fresh(13_000, 2_000));
        s.in_game = false;
        assert!(!s.is_fresh(10_100, 2_000));
        s.in_game = true;
        s.updated_ms = 0;
        assert!(!s.is_fresh(10_100, 2_000));
    }
}
