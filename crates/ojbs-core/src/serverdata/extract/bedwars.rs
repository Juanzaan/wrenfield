//! Bed Wars extractor: lifetime/session stats plus the next-event timers Hypixel puts in
//! the sidebar and tab list.
//!
//! Recognised stat labels: `Level`/`BW Level`/`Star`, `Wins`, `Losses`, `Kills`,
//! `Final Kills`/`Finals`, `Beds Broken`/`Beds`, `Winstreak`/`WS`, `Coins`.
//! Timers are lines whose label is a next-event row (`Next Event`, `Diamond`, `Emerald`,
//! `Bed Gone`, `Sudden Death`, `Game End`, `Deathmatch`) **and** whose text carries a
//! clock or an `in` phrase - a resource count (`Diamonds: 4`) is not a timer.
//! All values are clamped; at most [`MAX_TIMERS`] timers are kept.

use serde::{Deserialize, Serialize};

use crate::serverdata::extract::{
    find_text, find_u32, parse_duration, Timer, MAX_TIMERS,
};
use crate::serverdata::sidebar::Sidebar;
use crate::serverdata::tablist::TabEntry;

/// Largest stat value kept (levels, wins, kills, coins...).
pub const MAX_STAT: u32 = 1_000_000_000;
/// Largest Bed Wars level kept.
pub const MAX_LEVEL: u32 = 1_000;

/// Parsed Bed Wars state.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct BedwarsData {
    pub level: Option<u32>,
    pub wins: Option<u32>,
    pub losses: Option<u32>,
    pub kills: Option<u32>,
    pub final_kills: Option<u32>,
    pub beds_broken: Option<u32>,
    pub winstreak: Option<u32>,
    pub coins: Option<u32>,
    /// Next-event countdowns in sidebar order.
    pub timers: Vec<Timer>,
    /// Team name when the sidebar names one.
    pub team: Option<String>,
}

const STAT_LABELS: &[&str] = &[
    "level", "bw level", "star", "wins", "losses", "kills", "final kills", "finals",
    "beds broken", "beds", "winstreak", "ws", "coins",
];

const EVENT_LABELS: &[&str] = &[
    "next event", "diamond", "emerald", "bed gone", "bed destroyed", "sudden death",
    "game end", "deathmatch", "event",
];

fn looks_like_timer(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    lower.contains(':')
        || lower.contains(" in ")
        || lower.contains(" seconds")
        || lower.contains(" sec")
        || lower.contains(" minutes")
        || lower.contains(" min")
}

/// Extract Bed Wars stats and timers.
pub fn extract(sidebar: &Sidebar, _tab: &[TabEntry]) -> BedwarsData {
    let mut timers: Vec<Timer> = Vec::new();
    for line in &sidebar.lines {
        if timers.len() >= MAX_TIMERS {
            break;
        }
        let label = crate::serverdata::colour::normalize_key(&line.label);
        let is_event = EVENT_LABELS
            .iter()
            .any(|event| label == *event || label.starts_with(&format!("{event} ")));
        if !is_event {
            continue;
        }
        let text = line.text();
        // Only rows that actually carry a countdown; `Diamonds: 4` is a resource count.
        if !looks_like_timer(&text) {
            continue;
        }
        if let Some(timer) = parse_duration(&text) {
            timers.push(timer);
        }
    }

    BedwarsData {
        level: find_u32(sidebar, &["Level", "BW Level", "Star"], MAX_LEVEL),
        wins: find_u32(sidebar, &["Wins"], MAX_STAT),
        losses: find_u32(sidebar, &["Losses"], MAX_STAT),
        kills: find_u32(sidebar, &["Kills"], MAX_STAT),
        final_kills: find_u32(sidebar, &["Final Kills", "Finals"], MAX_STAT),
        beds_broken: find_u32(sidebar, &["Beds Broken", "Beds"], MAX_STAT),
        winstreak: find_u32(sidebar, &["Winstreak", "WS"], MAX_STAT),
        coins: find_u32(sidebar, &["Coins"], MAX_STAT),
        timers,
        team: find_text(sidebar, &["Team", "Your Team"]),
    }
}

/// Labels this extractor reads, for docs and debug output.
pub fn recognised_labels() -> &'static [&'static str] {
    STAT_LABELS
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn realistic_bedwars_sidebar() {
        let sidebar = Sidebar::parse(
            Some("§e§lBED WARS"),
            [
                "§7§m----------------",
                "§f§lBed Wars §7§lSolo",
                "§7Level: §b42",
                "§7Wins: §a1,234",
                "§7Losses: §c567",
                "§7Kills: §f89",
                "§7Final Kills: §f45",
                "§7Beds Broken: §f12",
                "§7Winstreak: §a4",
                "§7Coins: §62,000",
                "§7Team: §cRed",
                "§7Next Event: §bDiamond II in §e2:30",
                "§7Diamond: §b4",
                "§7Emerald: §22",
                "§7Game End: §e10:00",
            ],
        );
        let data = extract(&sidebar, &[]);
        assert_eq!(data.level, Some(42));
        assert_eq!(data.wins, Some(1234));
        assert_eq!(data.losses, Some(567));
        assert_eq!(data.kills, Some(89));
        assert_eq!(data.final_kills, Some(45));
        assert_eq!(data.beds_broken, Some(12));
        assert_eq!(data.winstreak, Some(4));
        assert_eq!(data.coins, Some(2000));
        assert_eq!(data.team.as_deref(), Some("Red"));
        assert_eq!(data.timers.len(), 2);
        assert_eq!(data.timers[0].seconds, 150);
        assert_eq!(data.timers[1].seconds, 600);
    }

    #[test]
    fn resource_counts_are_not_timers() {
        let sidebar = Sidebar::parse(None, ["Diamond: 4", "Emerald: 2", "Bed Gone: 3"]);
        let data = extract(&sidebar, &[]);
        assert!(data.timers.is_empty());
        assert_eq!(data.level, None);
    }

    #[test]
    fn timers_and_values_are_capped() {
        let lines: Vec<String> = (0..MAX_TIMERS * 2)
            .map(|index| format!("Next Event: Diamond II in 0:{}", index % 60))
            .collect();
        let sidebar = Sidebar::parse(None, lines);
        let data = extract(&sidebar, &[]);
        assert_eq!(data.timers.len(), MAX_TIMERS);

        let sidebar = Sidebar::parse(
            None,
            ["Level: 999999", "Wins: -5", "Kills: MAX", "Beds Broken: 1.5k"],
        );
        let data = extract(&sidebar, &[]);
        assert_eq!(data.level, Some(MAX_LEVEL));
        assert_eq!(data.wins, Some(0));
        assert_eq!(data.kills, None);
        assert_eq!(data.beds_broken, Some(1500));
    }

    #[test]
    fn malformed_and_empty_inputs_fail_closed() {
        let data = extract(&Sidebar::default(), &[]);
        assert_eq!(data, BedwarsData::default());
        let sidebar = Sidebar::parse(None, ["", "§r", "Next Event:", "Next Event: soon"]);
        let data = extract(&sidebar, &[]);
        assert!(data.timers.is_empty());
        assert_eq!(data.wins, None);
        assert!(!recognised_labels().is_empty());
    }

    #[test]
    fn serde_round_trip() {
        let sidebar = Sidebar::parse(None, ["Wins: 3", "Next Event: Diamond in 2:30"]);
        let data = extract(&sidebar, &[]);
        let json = serde_json::to_string(&data).unwrap();
        assert_eq!(serde_json::from_str::<BedwarsData>(&json).unwrap(), data);
    }
}
