//! Prison extractor: current mine, reset timer, rank, sell multiplier, tokens, balance
//! and kit cooldown.
//!
//! Prison networks differ wildly between setups, so each field reads several aliases.
//! Tokens and balance are clamped to non-negative values; a sell multiplier of `2.5x`
//! parses as `2.5`; timers go through the shared duration grammar.

use serde::{Deserialize, Serialize};

use crate::serverdata::extract::{find_text, find_timer, parse_f32, parse_number, Timer};
use crate::serverdata::sidebar::Sidebar;
use crate::serverdata::tablist::TabEntry;

/// Largest sell multiplier kept.
pub const MAX_MULTIPLIER: f32 = 1_000.0;
/// Largest token count kept.
pub const MAX_TOKENS: u64 = 1_000_000_000_000_000_000;
/// Largest balance kept.
pub const MAX_BALANCE: f64 = 1e18;

/// Parsed Prison state.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct PrisonData {
    pub mine: Option<String>,
    pub reset: Option<Timer>,
    pub rank: Option<String>,
    pub multiplier: Option<f32>,
    pub tokens: Option<u64>,
    pub balance: Option<f64>,
    pub kit_cooldown: Option<Timer>,
}

/// Extract Prison fields.
pub fn extract(sidebar: &Sidebar, _tab: &[TabEntry]) -> PrisonData {
    PrisonData {
        mine: find_text(sidebar, &["Mine", "Current Mine", "Mine A", "Mine Name"]),
        reset: find_timer(sidebar, &["Reset", "Mine Reset", "Next Reset", "Reset In"]),
        rank: find_text(sidebar, &["Rank", "Prestige", "Rank Name"]),
        multiplier: find_text(
            sidebar,
            &["Multiplier", "Sell Multiplier", "Money Multiplier", "Sell Multi"],
        )
        .and_then(|text| parse_f32(&text, 0.0, MAX_MULTIPLIER)),
        tokens: find_text(sidebar, &["Tokens", "Token"])
            .and_then(|text| parse_number(&text))
            .filter(|value| value.is_finite() && *value >= 0.0)
            .map(|value| value.min(MAX_TOKENS as f64) as u64),
        balance: find_text(sidebar, &["Balance", "Money", "Cash"])
            .and_then(|text| parse_number(&text))
            .filter(|value| value.is_finite() && *value >= 0.0)
            .map(|value| value.min(MAX_BALANCE)),
        kit_cooldown: find_timer(sidebar, &["Kit Cooldown", "Kit"]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn realistic_prison_sidebar() {
        let sidebar = Sidebar::parse(
            Some("§7§lPRISON"),
            [
                "§7Rank: §bA",
                "§7Mine: §eMine A",
                "§7Reset: §c4:30",
                "§7Multiplier: §62.5x",
                "§7Tokens: §a12,500",
                "§7Balance: §a$1,234,567",
                "§7Kit Cooldown: §c1:00",
            ],
        );
        let data = extract(&sidebar, &[]);
        assert_eq!(data.rank.as_deref(), Some("A"));
        assert_eq!(data.mine.as_deref(), Some("Mine A"));
        assert_eq!(data.reset.map(|timer| timer.seconds), Some(270));
        assert_eq!(data.multiplier, Some(2.5));
        assert_eq!(data.tokens, Some(12_500));
        assert_eq!(data.balance, Some(1_234_567.0));
        assert_eq!(data.kit_cooldown.map(|timer| timer.seconds), Some(60));
    }

    #[test]
    fn values_clamp() {
        let sidebar = Sidebar::parse(
            None,
            ["Multiplier: 9999x", "Tokens: 999999999999999999999", "Balance: 1,000"],
        );
        let data = extract(&sidebar, &[]);
        assert_eq!(data.multiplier, Some(MAX_MULTIPLIER));
        assert_eq!(data.tokens, Some(MAX_TOKENS));
        assert_eq!(data.balance, Some(1000.0));
    }

    #[test]
    fn malformed_values_fail_closed() {
        let data = extract(&Sidebar::default(), &[]);
        assert_eq!(data, PrisonData::default());

        let sidebar = Sidebar::parse(
            None,
            [
                "Mine:",
                "Reset: soon",
                "Multiplier: nope",
                "Tokens: MAX",
                "Balance: -5",
                "Kit Cooldown:",
            ],
        );
        let data = extract(&sidebar, &[]);
        assert_eq!(data.mine, None);
        assert_eq!(data.reset, None);
        assert_eq!(data.multiplier, None);
        assert_eq!(data.tokens, None);
        assert_eq!(data.balance, None);
        assert_eq!(data.kit_cooldown, None);
    }

    #[test]
    fn serde_round_trip() {
        let sidebar = Sidebar::parse(None, ["Mine: A", "Tokens: 10"]);
        let data = extract(&sidebar, &[]);
        let json = serde_json::to_string(&data).unwrap();
        assert_eq!(serde_json::from_str::<PrisonData>(&json).unwrap(), data);
    }
}
