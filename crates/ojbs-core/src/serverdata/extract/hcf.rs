//! HCF / factions extractor: reuses [`crate::hcf`] for the own-faction sidebar and the
//! tab-list roster, so the DTR grammar and raidable colours stay in one place.

use serde::{Deserialize, Serialize};

use crate::hcf::{HcfRoster, HcfSidebar};
use crate::serverdata::sidebar::Sidebar;
use crate::serverdata::tablist::TabEntry;

/// Parsed HCF state for one server update.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct HcfData {
    /// Own-faction sidebar fields (faction, DTR, lives, balance, focus, rally, KOTH).
    pub sidebar: HcfSidebar,
    /// Bounded tab-list roster with per-player faction and DTR.
    pub roster: HcfRoster,
}

/// Extract HCF data from the generic sidebar and tab entries.
pub fn extract(sidebar: &Sidebar, tab: &[TabEntry]) -> HcfData {
    let sidebar = HcfSidebar::parse_lines(sidebar.lines.iter().map(|line| line.text()));
    let roster = HcfRoster::parse_tab_lines(tab.iter().map(|entry| entry.display()));
    HcfData { sidebar, roster }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hcf::RaidableState;

    #[test]
    fn realistic_hcf_sample() {
        let sidebar = Sidebar::parse(
            Some("§6§lAstralMC"),
            [
                "§7Faction: §bDread",
                "§7DTR: §a1.5§7/§c3.0",
                "§7Lives: §f3",
                "§7Balance: §a$12,345.50",
                "§7Focus: §fSteve",
                "§7Rally: §f100, 64, -200",
                "§7KOTH: §eAstralMC",
            ],
        );
        let tab = crate::serverdata::tablist::parse_tab_lines([
            "§bFrost §7| §fAlex §7| §a1.5 §7| §f3",
            "§d[§bVelt§d] §fSteve §7[§c0.0§7]",
        ]);
        assert_eq!(tab.len(), 2);
        let data = extract(&sidebar, &tab);
        assert_eq!(data.sidebar.faction.as_deref(), Some("Dread"));
        assert_eq!(data.sidebar.dtr, Some(1.5));
        assert_eq!(data.sidebar.dtr_max, Some(3.0));
        assert_eq!(data.sidebar.raidable_state, RaidableState::Safe);
        assert_eq!(data.sidebar.lives, Some(3));
        assert_eq!(data.sidebar.balance, Some(12_345.5));
        assert_eq!(data.sidebar.focus.as_deref(), Some("Steve"));

        assert_eq!(data.roster.entries.len(), 2);
        let alex = data.roster.find_name("Alex").expect("alex");
        assert_eq!(alex.faction, "Frost");
        assert_eq!(alex.dtr, Some(1.5));
        assert_eq!(alex.lives, Some(3));
        let steve = data.roster.find_name("Steve").expect("steve");
        assert_eq!(steve.faction, "Velt");
        assert_eq!(steve.raidable_state, RaidableState::Raidable);
    }

    #[test]
    fn empty_and_malformed_inputs_fail_closed() {
        let data = extract(&Sidebar::default(), &[]);
        assert_eq!(data, HcfData::default());
        assert_eq!(data.sidebar.faction, None);
        assert!(data.roster.entries.is_empty());

        let sidebar = Sidebar::parse(None, ["Faction:", "DTR: soon", "Lives: nope", "| | |"]);
        let tab = crate::serverdata::tablist::parse_tab_lines(["Frost |", "| Player", "plain"]);
        let data = extract(&sidebar, &tab);
        assert_eq!(data.sidebar.faction, None);
        assert_eq!(data.sidebar.dtr, None);
        assert_eq!(data.sidebar.lives, None);
        assert!(data.roster.entries.is_empty());
    }

    #[test]
    fn serde_round_trip() {
        let sidebar = Sidebar::parse(None, ["Faction: Frost", "DTR: MAX"]);
        let data = extract(&sidebar, &[]);
        let json = serde_json::to_string(&data).unwrap();
        let back: HcfData = serde_json::from_str(&json).unwrap();
        assert_eq!(back, data);
    }
}
