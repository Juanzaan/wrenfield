//! Practice extractor: arena, kit, combo, reach, ping and elo.
//!
//! Practice servers are stat-heavy and inconsistent about labels, so the same field is
//! read through several aliases. Reach is clamped to `0..=10` blocks, ping to
//! `0..=9999`, combo and elo to non-negative `u32`. When the sidebar has no ping the
//! first tab row's ping is used instead.

use serde::{Deserialize, Serialize};

use crate::serverdata::extract::{find_text, find_u32, parse_f32, parse_number};
use crate::serverdata::sidebar::Sidebar;
use crate::serverdata::tablist::TabEntry;

/// Largest combo kept.
pub const MAX_COMBO: u32 = 10_000;
/// Largest elo kept.
pub const MAX_ELO: u32 = 100_000;
/// Reach ceiling in blocks (anything larger is corrupt text, not a legit hit).
pub const MAX_REACH: f32 = 10.0;
/// Ping ceiling in milliseconds.
pub const MAX_PING: u16 = 9_999;

/// Parsed Practice state.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct PracticeData {
    pub arena: Option<String>,
    pub kit: Option<String>,
    pub combo: Option<u32>,
    pub reach: Option<f32>,
    pub ping: Option<u16>,
    pub elo: Option<u32>,
}

/// Extract Practice fields.
pub fn extract(sidebar: &Sidebar, tab: &[TabEntry]) -> PracticeData {
    let ping = find_text(sidebar, &["Ping", "Latency"])
        .and_then(|text| parse_number(&text))
        .filter(|value| (0.0..=MAX_PING as f64).contains(value))
        .map(|value| value.round() as u16)
        .or_else(|| tab.iter().find_map(|entry| entry.ping));
    PracticeData {
        arena: find_text(sidebar, &["Arena", "Map"]),
        kit: find_text(sidebar, &["Kit"]),
        combo: find_u32(sidebar, &["Combo"], MAX_COMBO),
        reach: find_text(sidebar, &["Reach", "Distance"])
            .and_then(|text| parse_f32(&text, 0.0, MAX_REACH)),
        ping,
        elo: find_u32(sidebar, &["Elo", "Rating"], MAX_ELO),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn realistic_practice_sidebar() {
        let sidebar = Sidebar::parse(
            Some("§b§lPRACTICE"),
            [
                "§7Arena: §fSumo",
                "§7Kit: §fNoDebuff",
                "§7Combo: §e12",
                "§7Reach: §e3.2",
                "§7Ping: §a45",
                "§7Elo: §b1,450",
            ],
        );
        let tab = crate::serverdata::tablist::parse_tab_lines(["[MVP] Notch"]);
        let data = extract(&sidebar, &tab);
        assert_eq!(data.arena.as_deref(), Some("Sumo"));
        assert_eq!(data.kit.as_deref(), Some("NoDebuff"));
        assert_eq!(data.combo, Some(12));
        assert_eq!(data.reach, Some(3.2));
        assert_eq!(data.ping, Some(45));
        assert_eq!(data.elo, Some(1450));
    }

    #[test]
    fn ping_falls_back_to_tab_then_none() {
        let sidebar = Sidebar::parse(None, ["Kit: Sumo"]);
        let entry = crate::serverdata::tablist::parse_tab_line_with_ping("[MVP] Notch", Some(60))
            .expect("tab row");
        assert_eq!(extract(&sidebar, &[entry]).ping, Some(60));
        assert_eq!(extract(&sidebar, &[]).ping, None);
    }

    #[test]
    fn values_clamp_and_malformed_fails_closed() {
        let data = extract(&Sidebar::default(), &[]);
        assert_eq!(data, PracticeData::default());

        let sidebar = Sidebar::parse(
            None,
            ["Arena:", "Combo: MAX", "Reach: 999", "Ping: -5", "Elo: nope"],
        );
        let data = extract(&sidebar, &[]);
        assert_eq!(data.arena, None);
        assert_eq!(data.combo, None);
        assert_eq!(data.reach, Some(MAX_REACH));
        assert_eq!(data.ping, None);
        assert_eq!(data.elo, None);

        let sidebar = Sidebar::parse(None, ["Ping: 999999", "Combo: -1"]);
        let data = extract(&sidebar, &[]);
        assert_eq!(data.ping, None);
        assert_eq!(data.combo, Some(0));
    }

    #[test]
    fn serde_round_trip() {
        let sidebar = Sidebar::parse(None, ["Kit: Sumo", "Reach: 3.1"]);
        let data = extract(&sidebar, &[]);
        let json = serde_json::to_string(&data).unwrap();
        assert_eq!(serde_json::from_str::<PracticeData>(&json).unwrap(), data);
    }
}
