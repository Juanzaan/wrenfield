//! SkyBlock extractor: profile, purse, area and dungeon state from sidebar text.
//!
//! Recognised labels: `Profile`, `Purse`/`Coins`, `Area`/`Location`/`Island`,
//! `Dungeon`/`Catacombs`/`Floor`, `Secrets`, `Cleared`. A dungeon payload only exists
//! when the sidebar mentions one; `Secrets: 3/10` fills both found and max, and the
//! floor token (`F5`, `M3`) is normalised out of free text.

use serde::{Deserialize, Serialize};

use crate::serverdata::extract::{find_number, find_text};
use crate::serverdata::sidebar::Sidebar;
use crate::serverdata::tablist::TabEntry;

/// Largest purse kept (Hypixel coins are signed 64-bit; this stays inside f64 exactly).
pub const MAX_PURSE: f64 = 1e15;
/// Largest secrets count kept.
pub const MAX_SECRETS: u32 = 100_000;

/// Dungeon state parsed from the sidebar.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct DungeonState {
    /// Normalised floor token (`F5`, `M3`) or capped free text.
    pub floor: Option<String>,
    pub secrets: Option<u32>,
    pub max_secrets: Option<u32>,
    /// True when the sidebar says the run is cleared.
    pub cleared: bool,
    /// True whenever a dungeon row was present.
    pub in_dungeon: bool,
}

/// Parsed SkyBlock state.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct SkyblockData {
    pub profile: Option<String>,
    pub purse: Option<f64>,
    pub area: Option<String>,
    pub dungeon: Option<DungeonState>,
}

/// Extract SkyBlock fields.
pub fn extract(sidebar: &Sidebar, _tab: &[TabEntry]) -> SkyblockData {
    let purse = find_number(sidebar, &["Purse", "Coins"])
        .filter(|value| value.is_finite() && *value >= 0.0)
        .map(|value| value.min(MAX_PURSE));
    let dungeon = extract_dungeon(sidebar);
    SkyblockData {
        profile: find_text(sidebar, &["Profile"]),
        purse,
        area: find_text(sidebar, &["Area", "Location", "Island"]),
        dungeon,
    }
}

fn extract_dungeon(sidebar: &Sidebar) -> Option<DungeonState> {
    let floor_text = find_text(sidebar, &["Dungeon", "Catacombs", "Floor"]);
    let secrets_text = find_text(sidebar, &["Secrets"]);
    let cleared_text = find_text(sidebar, &["Cleared", "Dungeon Cleared"]);
    if floor_text.is_none() && secrets_text.is_none() && cleared_text.is_none() {
        return None;
    }
    let (secrets, max_secrets) = parse_secrets(secrets_text.as_deref());
    Some(DungeonState {
        floor: floor_text.as_deref().and_then(parse_floor).or_else(|| {
            floor_text
                .as_deref()
                .map(|text| crate::serverdata::colour::cap_chars(text, 32))
        }),
        secrets,
        max_secrets,
        cleared: cleared_text
            .as_deref()
            .map(|text| {
                let lower = text.to_ascii_lowercase();
                lower.contains("cleared")
                    || lower.contains("true")
                    || lower.contains("yes")
                    || lower.contains('✓')
            })
            .unwrap_or(false),
        in_dungeon: true,
    })
}

fn parse_floor(text: &str) -> Option<String> {
    for token in text.split_whitespace() {
        let token = token.trim_matches(|c: char| !c.is_ascii_alphanumeric());
        let mut chars = token.chars();
        let Some(first) = chars.next() else {
            continue;
        };
        if !matches!(first.to_ascii_uppercase(), 'F' | 'M') {
            continue;
        }
        let rest: String = chars.collect();
        if !rest.is_empty() && rest.chars().all(|c| c.is_ascii_digit()) {
            return Some(format!("{}{}", first.to_ascii_uppercase(), rest));
        }
    }
    None
}

fn parse_secrets(text: Option<&str>) -> (Option<u32>, Option<u32>) {
    let Some(text) = text else {
        return (None, None);
    };
    match text.split_once('/') {
        Some((left, right)) => (
            crate::serverdata::extract::parse_u32(left, MAX_SECRETS),
            crate::serverdata::extract::parse_u32(right, MAX_SECRETS),
        ),
        None => (crate::serverdata::extract::parse_u32(text, MAX_SECRETS), None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn realistic_skyblock_sidebar() {
        let sidebar = Sidebar::parse(
            Some("SKYBLOCK"),
            [
                "§7Profile: §aApple",
                "§7Purse: §6$12,345,678",
                "§7Area: §bThe Catacombs",
                "§7Dungeon: §cCatacombs F5",
                "§7Secrets: §e3/10",
                "§7Cleared: §aYes",
            ],
        );
        let data = extract(&sidebar, &[]);
        assert_eq!(data.profile.as_deref(), Some("Apple"));
        assert_eq!(data.purse, Some(12_345_678.0));
        assert_eq!(data.area.as_deref(), Some("The Catacombs"));
        let dungeon = data.dungeon.expect("dungeon");
        assert_eq!(dungeon.floor.as_deref(), Some("F5"));
        assert_eq!(dungeon.secrets, Some(3));
        assert_eq!(dungeon.max_secrets, Some(10));
        assert!(dungeon.cleared);
        assert!(dungeon.in_dungeon);
    }

    #[test]
    fn master_mode_floor_and_secret_only_row() {
        let sidebar = Sidebar::parse(None, ["Catacombs: M3", "Secrets: 7"]);
        let dungeon = extract(&sidebar, &[]).dungeon.expect("dungeon");
        assert_eq!(dungeon.floor.as_deref(), Some("M3"));
        assert_eq!(dungeon.secrets, Some(7));
        assert_eq!(dungeon.max_secrets, None);
        assert!(!dungeon.cleared);
    }

    #[test]
    fn no_dungeon_row_means_no_dungeon_payload() {
        let sidebar = Sidebar::parse(Some("SKYBLOCK"), ["Profile: Apple", "Purse: 100"]);
        let data = extract(&sidebar, &[]);
        assert_eq!(data.dungeon, None);
    }

    #[test]
    fn malformed_values_fail_closed() {
        let data = extract(&Sidebar::default(), &[]);
        assert_eq!(data, SkyblockData::default());

        let sidebar = Sidebar::parse(
            None,
            ["Profile:", "Purse: NaN", "Dungeon:", "Secrets: x/y", "Cleared: maybe"],
        );
        let data = extract(&sidebar, &[]);
        assert_eq!(data.profile, None);
        assert_eq!(data.purse, None);
        let dungeon = data.dungeon.expect("dungeon row present");
        assert_eq!(dungeon.floor, None);
        assert_eq!(dungeon.secrets, None);
        assert_eq!(dungeon.max_secrets, None);
        assert!(!dungeon.cleared);

        let sidebar = Sidebar::parse(None, ["Purse: -5", "Purse2: 1e400"]);
        assert_eq!(extract(&sidebar, &[]).purse, None);

        let sidebar = Sidebar::parse(None, ["Secrets: 999999/999999"]);
        let dungeon = extract(&sidebar, &[]).dungeon.expect("dungeon");
        assert_eq!(dungeon.secrets, Some(MAX_SECRETS));
        assert_eq!(dungeon.max_secrets, Some(MAX_SECRETS));
    }

    #[test]
    fn serde_round_trip() {
        let sidebar = Sidebar::parse(None, ["Profile: Apple", "Dungeon: F7", "Secrets: 1/5"]);
        let data = extract(&sidebar, &[]);
        let json = serde_json::to_string(&data).unwrap();
        assert_eq!(serde_json::from_str::<SkyblockData>(&json).unwrap(), data);
    }
}
