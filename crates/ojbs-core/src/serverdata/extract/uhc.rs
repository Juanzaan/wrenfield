//! UHC extractor: kit, team (name, colour, members), kills, world border and the
//! deathmatch/game timer.
//!
//! Team colour comes from the tab-list row that names the team, never from a guess: no
//! matching row means `None`. Teammate names are split, de-duplicated and capped at
//! [`MAX_TEAMMATES`].

use serde::{Deserialize, Serialize};

use crate::serverdata::colour::Colour;
use crate::serverdata::extract::{
    find_text, find_timer, find_u32, split_names, Timer, MAX_TEAMMATES,
};
use crate::serverdata::sidebar::Sidebar;
use crate::serverdata::tablist::TabEntry;

/// Largest kill count kept.
pub const MAX_KILLS: u32 = 1_000_000_000;
/// Largest world-border size kept.
pub const MAX_BORDER: u32 = 10_000_000;

/// UHC team row.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct UhcTeam {
    pub name: String,
    /// Team colour recovered from the matching tab row.
    pub colour: Option<Colour>,
    pub members: Vec<String>,
}

/// Parsed UHC state.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct UhcData {
    pub kit: Option<String>,
    pub team: Option<UhcTeam>,
    pub teammates: Vec<String>,
    pub kills: Option<u32>,
    pub border: Option<u32>,
    pub timer: Option<Timer>,
}

/// Extract UHC fields.
pub fn extract(sidebar: &Sidebar, tab: &[TabEntry]) -> UhcData {
    let team_name = find_text(sidebar, &["Team", "Your Team"]);
    let teammates = find_text(sidebar, &["Teammates", "Team Members"])
        .as_deref()
        .map(split_names)
        .unwrap_or_default();
    let team = team_name.map(|name| {
        let lower = name.to_ascii_lowercase();
        let colour = tab
            .iter()
            .find(|entry| entry.display().to_ascii_lowercase().contains(&lower))
            .and_then(|entry| entry.team_colour);
        UhcTeam {
            name,
            colour,
            members: teammates.iter().take(MAX_TEAMMATES).cloned().collect(),
        }
    });
    UhcData {
        kit: find_text(sidebar, &["Kit", "Class"]),
        team,
        teammates,
        kills: find_u32(sidebar, &["Kills"], MAX_KILLS),
        border: find_u32(sidebar, &["Border", "Border Size", "World Border"], MAX_BORDER),
        timer: find_timer(
            sidebar,
            &["Deathmatch", "Deathmatch In", "Time", "Game Time", "Next Event"],
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn realistic_uhc_sidebar_and_tab() {
        let sidebar = Sidebar::parse(
            Some("UHC"),
            [
                "§7Kit: §aArcher",
                "§7Team: §cRed",
                "§7Teammates: §fAlex, Steve",
                "§7Kills: §f2",
                "§7Border: §f500",
                "§7Deathmatch in: §e5:00",
            ],
        );
        let tab = crate::serverdata::tablist::parse_tab_lines([
            "§c[Red] §fAlex",
            "§c[Red] §fSteve",
            "§7[Blue] §fNotch",
        ]);
        let data = extract(&sidebar, &tab);
        assert_eq!(data.kit.as_deref(), Some("Archer"));
        assert_eq!(data.kills, Some(2));
        assert_eq!(data.border, Some(500));
        assert_eq!(data.timer.map(|timer| timer.seconds), Some(300));
        assert_eq!(data.teammates, vec!["Alex", "Steve"]);
        let team = data.team.expect("team");
        assert_eq!(team.name, "Red");
        assert_eq!(team.colour, Some(Colour::Red));
        assert_eq!(team.members, vec!["Alex", "Steve"]);
    }

    #[test]
    fn team_colour_needs_a_matching_tab_row() {
        let sidebar = Sidebar::parse(None, ["Team: Green"]);
        let tab = crate::serverdata::tablist::parse_tab_lines(["§c[Red] §fAlex"]);
        let team = extract(&sidebar, &tab).team.expect("team");
        assert_eq!(team.colour, None);

        let team = extract(&sidebar, &[]).team.expect("team");
        assert_eq!(team.colour, None);
        assert!(team.members.is_empty());
    }

    #[test]
    fn malformed_values_fail_closed() {
        let data = extract(&Sidebar::default(), &[]);
        assert_eq!(data, UhcData::default());

        let sidebar = Sidebar::parse(
            None,
            ["Kit:", "Team:", "Teammates: None", "Kills: MAX", "Border: nope", "Deathmatch: soon"],
        );
        let data = extract(&sidebar, &[]);
        assert_eq!(data.kit, None);
        assert_eq!(data.team, None);
        assert!(data.teammates.is_empty());
        assert_eq!(data.kills, None);
        assert_eq!(data.border, None);
        assert_eq!(data.timer, None);

        let sidebar = Sidebar::parse(None, ["Border: -5", "Kills: 1.5k"]);
        let data = extract(&sidebar, &[]);
        assert_eq!(data.border, Some(0));
        assert_eq!(data.kills, Some(1500));
    }

    #[test]
    fn teammates_are_capped() {
        let many: String = (0..20).map(|index| format!("P{index},")).collect();
        let sidebar = Sidebar::parse(None, [format!("Teammates: {many}")]);
        let data = extract(&sidebar, &[]);
        assert_eq!(data.teammates.len(), MAX_TEAMMATES);
    }

    #[test]
    fn serde_round_trip() {
        let sidebar = Sidebar::parse(None, ["Kit: Archer", "Team: Red", "Border: 500"]);
        let data = extract(&sidebar, &[]);
        let json = serde_json::to_string(&data).unwrap();
        assert_eq!(serde_json::from_str::<UhcData>(&json).unwrap(), data);
    }
}
