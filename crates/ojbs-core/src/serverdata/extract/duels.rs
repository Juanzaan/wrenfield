//! Duels extractor: wins, losses, current/best streak, division, mode and elo.
//!
//! Hypixel and most duel networks expose these as plain sidebar rows. Every number is
//! clamped into a non-negative `u32`; an unparseable value stays `None`.

use serde::{Deserialize, Serialize};

use crate::serverdata::extract::{find_text, find_u32};
use crate::serverdata::sidebar::Sidebar;
use crate::serverdata::tablist::TabEntry;

/// Largest win/loss/streak value kept.
pub const MAX_STAT: u32 = 1_000_000_000;
/// Largest elo/rating kept.
pub const MAX_ELO: u32 = 100_000;

/// Parsed Duels state.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct DuelsData {
    pub wins: Option<u32>,
    pub losses: Option<u32>,
    pub streak: Option<u32>,
    pub best_streak: Option<u32>,
    pub division: Option<String>,
    pub mode: Option<String>,
    pub elo: Option<u32>,
}

/// Extract Duels fields.
pub fn extract(sidebar: &Sidebar, _tab: &[TabEntry]) -> DuelsData {
    DuelsData {
        wins: find_u32(sidebar, &["Wins"], MAX_STAT),
        losses: find_u32(sidebar, &["Losses"], MAX_STAT),
        streak: find_u32(sidebar, &["Streak", "Current Streak", "Winstreak", "WS"], MAX_STAT),
        best_streak: find_u32(
            sidebar,
            &["Best Streak", "Best Winstreak", "Best WS"],
            MAX_STAT,
        ),
        division: find_text(sidebar, &["Division", "Rank", "Title"]),
        mode: find_text(sidebar, &["Mode", "Kit", "Arena", "Duel"]),
        elo: find_u32(sidebar, &["Elo", "Rating", "MMR"], MAX_ELO),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn realistic_duels_sidebar() {
        let sidebar = Sidebar::parse(
            Some("§6§lDUELS"),
            [
                "§7Mode: §bBridge",
                "§7Division: §6Gold",
                "§7Wins: §a520",
                "§7Losses: §c480",
                "§7Streak: §e3",
                "§7Best Streak: §612",
                "§7Elo: §b1,250",
            ],
        );
        let data = extract(&sidebar, &[]);
        assert_eq!(data.mode.as_deref(), Some("Bridge"));
        assert_eq!(data.division.as_deref(), Some("Gold"));
        assert_eq!(data.wins, Some(520));
        assert_eq!(data.losses, Some(480));
        assert_eq!(data.streak, Some(3));
        assert_eq!(data.best_streak, Some(12));
        assert_eq!(data.elo, Some(1250));
    }

    #[test]
    fn malformed_values_fail_closed() {
        let data = extract(&Sidebar::default(), &[]);
        assert_eq!(data, DuelsData::default());

        let sidebar = Sidebar::parse(
            None,
            ["Wins: MAX", "Losses: -3", "Streak:", "Best Streak: soon", "Elo: 999999"],
        );
        let data = extract(&sidebar, &[]);
        assert_eq!(data.wins, None);
        assert_eq!(data.losses, Some(0));
        assert_eq!(data.streak, None);
        assert_eq!(data.best_streak, None);
        assert_eq!(data.elo, Some(MAX_ELO));
    }

    #[test]
    fn serde_round_trip() {
        let sidebar = Sidebar::parse(None, ["Wins: 5", "Division: Iron"]);
        let data = extract(&sidebar, &[]);
        let json = serde_json::to_string(&data).unwrap();
        assert_eq!(serde_json::from_str::<DuelsData>(&json).unwrap(), data);
    }
}
