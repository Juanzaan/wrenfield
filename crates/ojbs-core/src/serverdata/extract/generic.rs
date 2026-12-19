//! Generic extractor: the fields every mode can carry - playtime, session time,
//! server name, player count and day counter.
//!
//! Runs for every mode, including unknown ones, so a HUD can always show *something*
//! real. Timers use the shared duration grammar (`12h 34m`, `1:02:03`), counts clamp to
//! non-negative values.

use serde::{Deserialize, Serialize};

use crate::serverdata::extract::{find_text, find_timer, find_u32, Timer};
use crate::serverdata::sidebar::Sidebar;
use crate::serverdata::tablist::TabEntry;

/// Largest player count kept.
pub const MAX_PLAYERS: u32 = 1_000_000;
/// Largest day counter kept.
pub const MAX_DAY: u32 = 1_000_000;

/// Parsed generic state.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct GenericData {
    pub playtime: Option<Timer>,
    pub session: Option<Timer>,
    pub server: Option<String>,
    pub players: Option<u32>,
    pub day: Option<u32>,
}

/// Extract generic fields for any mode.
pub fn extract(sidebar: &Sidebar, _tab: &[TabEntry]) -> GenericData {
    GenericData {
        playtime: find_timer(
            sidebar,
            &["Playtime", "Time Played", "Total Playtime", "Play Time"],
        ),
        session: find_timer(sidebar, &["Session", "Session Time"]),
        server: find_text(sidebar, &["Server", "Server Name"]),
        players: find_u32(sidebar, &["Players", "Online", "Player Count"], MAX_PLAYERS),
        day: find_u32(sidebar, &["Day", "Day Counter", "Days"], MAX_DAY),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn realistic_generic_sidebar() {
        let sidebar = Sidebar::parse(
            Some("§6§lSURVIVAL"),
            [
                "§7Playtime: §f12h 34m",
                "§7Session: §f1h 2m",
                "§7Server: §fSurvival-1",
                "§7Players: §f1,234",
                "§7Day: §f42",
            ],
        );
        let data = extract(&sidebar, &[]);
        assert_eq!(data.playtime.map(|timer| timer.seconds), Some(45_240));
        assert_eq!(data.session.map(|timer| timer.seconds), Some(3_720));
        assert_eq!(data.server.as_deref(), Some("Survival-1"));
        assert_eq!(data.players, Some(1234));
        assert_eq!(data.day, Some(42));
    }

    #[test]
    fn clock_playtime_and_empty_values() {
        let sidebar = Sidebar::parse(None, ["Playtime: 1:02:03", "Session:", "Players:", "Day:"]);
        let data = extract(&sidebar, &[]);
        assert_eq!(data.playtime.map(|timer| timer.seconds), Some(3723));
        assert_eq!(data.session, None);
        assert_eq!(data.players, None);
        assert_eq!(data.day, None);
    }

    #[test]
    fn malformed_values_fail_closed_and_clamp() {
        let data = extract(&Sidebar::default(), &[]);
        assert_eq!(data, GenericData::default());

        let sidebar = Sidebar::parse(
            None,
            ["Playtime: soon", "Players: -5", "Day: MAX", "Session: 999d"],
        );
        let data = extract(&sidebar, &[]);
        assert_eq!(data.playtime, None);
        assert_eq!(data.players, Some(0));
        assert_eq!(data.day, None);
        assert_eq!(data.session.map(|timer| timer.seconds), Some(604_800));

        let many: Vec<String> = (0..50)
            .map(|index| format!("Players{}: {}", index, index))
            .collect();
        let sidebar = Sidebar::parse(None, many);
        assert_eq!(extract(&sidebar, &[]).players, None);
    }

    #[test]
    fn serde_round_trip() {
        let sidebar = Sidebar::parse(None, ["Playtime: 1h", "Players: 10"]);
        let data = extract(&sidebar, &[]);
        let json = serde_json::to_string(&data).unwrap();
        assert_eq!(serde_json::from_str::<GenericData>(&json).unwrap(), data);
    }
}
