//! Generic server-data framework: mode detection plus bounded tab-list, sidebar and
//! per-mode extractors shared by every gamemode in `docs/reference/SERVER-FEATURES.md`.
//!
//! Servers expose the same four surfaces in every gamemode - the tab list, the sidebar,
//! chat and the join address - and only the labels change. This module parses the
//! surfaces once ([`tablist`], [`sidebar`], [`mode`]) and then hands the structured text
//! to a per-mode extractor ([`extract`]) that knows that mode's vocabulary:
//!
//! | Mode | Extractor output |
//! |---|---|
//! | HCF / factions | own-faction sidebar plus the tab roster, reusing [`crate::hcf`] |
//! | Bed Wars | level, wins, finals, beds, winstreak and next-event timers |
//! | SkyBlock | profile, purse, area and dungeon state |
//! | UHC | kit, team, teammates, border and deathmatch timer |
//! | Duels | wins, losses, streak, best streak, division and mode |
//! | Practice | arena, kit, combo, reach, ping and elo |
//! | Prison | mine, reset timer, rank, sell multiplier, tokens and kit cooldown |
//! | everything else | generic playtime, session, server, player count and day |
//!
//! # Bounds and fail-closed behaviour
//!
//! Every input is capped before it is scanned ([`MAX_TAB_ENTRIES`],
//! [`MAX_SIDEBAR_LINES`], [`MAX_CHAT_LINES`], [`MAX_TEXT_CHARS`]); every collection an
//! extractor returns is capped too. A line that does not match a shape is skipped, a
//! number that does not parse stays `None`, and an unknown mode stays [`Mode::Unknown`]
//! - nothing is invented from text the server did not send. Parsers never panic on
//! malformed input: no indexing without a length check, all slicing on character
//! boundaries.
//!
//! # Config
//!
//! [`ServerDataConfig`] is serde-serialisable, clamps hostile values through
//! [`ServerDataConfig::sanitized`], and gates the aggregate entry point:
//! `enabled = false` returns [`ServerData::default()`], `force_mode` overrides detection.

pub mod colour;
pub mod extract;
pub mod mode;
pub mod sidebar;
pub mod tablist;

use serde::{Deserialize, Serialize};

use crate::serverdata::mode::detect_mode;

pub use colour::{
    cap_chars, clean_line, first_colour, normalize_key, strip_colour_codes, styled_runs, visible_width,
    Colour, Formatting, StyledRun, TextStyle, MAX_RENDER_CHARS, MAX_STYLED_RUNS,
};
pub use extract::{
    BedwarsData, DuelsData, GenericData, HcfData, PracticeData, PrisonData, SkyblockData, UhcData,
};
pub use extract::Extracted;
pub use mode::{detect_mode as detect, Mode, ModeDetection, ModeEvidence, ModeSignalKind, ModeSignals};
pub use sidebar::{parse_sidebar, Sidebar, SidebarLine};
pub use tablist::{
    parse_tab_line, parse_tab_line_with_ping, parse_tab_lines, parse_tab_lines_capped, TabEntry,
};

/// Maximum tab-list entries kept from one scan.
pub const MAX_TAB_ENTRIES: usize = 80;
/// Maximum characters kept from one tab-list line.
pub const MAX_TAB_TEXT_CHARS: usize = 256;
/// Maximum sidebar lines kept from one scan.
pub const MAX_SIDEBAR_LINES: usize = 32;
/// Maximum characters kept from one sidebar line.
pub const MAX_SIDEBAR_TEXT_CHARS: usize = 128;
/// Maximum chat lines considered by mode detection.
pub const MAX_CHAT_LINES: usize = 64;
/// Maximum characters kept from one text field.
pub const MAX_TEXT_CHARS: usize = 256;
/// Maximum evidence rows kept by one [`ModeDetection`].
pub const MAX_MODE_EVIDENCE: usize = 16;
/// Maximum timers kept by one extractor.
pub use extract::MAX_TIMERS;
/// Maximum teammates kept by one extractor.
pub use extract::MAX_TEAMMATES;

/// One serde config for the whole server-data framework.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ServerDataConfig {
    /// Master switch. When false, [`parse`] returns [`ServerData::default()`].
    pub enabled: bool,
    /// Run mode detection from address/sidebar title/tab header/chat.
    pub detect_modes: bool,
    /// Force one mode and skip detection (an unknown value is ignored).
    pub force_mode: Option<Mode>,
    /// Tab entries kept; clamped to `1..=MAX_TAB_ENTRIES`.
    pub max_tab_entries: usize,
    /// Sidebar lines kept; clamped to `1..=MAX_SIDEBAR_LINES`.
    pub max_sidebar_lines: usize,
    /// Chat lines scanned for detection; clamped to `1..=MAX_CHAT_LINES`.
    pub max_chat_lines: usize,
    /// Characters kept per text field; clamped to `16..=MAX_TEXT_CHARS`.
    pub max_text_chars: usize,
}

impl Default for ServerDataConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            detect_modes: true,
            force_mode: None,
            max_tab_entries: MAX_TAB_ENTRIES,
            max_sidebar_lines: MAX_SIDEBAR_LINES,
            max_chat_lines: MAX_CHAT_LINES,
            max_text_chars: MAX_TEXT_CHARS,
        }
    }
}

impl ServerDataConfig {
    /// Clamp every cap into its documented range so a hostile config cannot lift a bound.
    pub fn sanitized(mut self) -> Self {
        self.max_tab_entries = self.max_tab_entries.clamp(1, MAX_TAB_ENTRIES);
        self.max_sidebar_lines = self.max_sidebar_lines.clamp(1, MAX_SIDEBAR_LINES);
        self.max_chat_lines = self.max_chat_lines.clamp(1, MAX_CHAT_LINES);
        self.max_text_chars = self.max_text_chars.clamp(16, MAX_TEXT_CHARS);
        self
    }

    /// Load from JSON (missing fields take defaults) and sanitise.
    pub fn from_json(text: &str) -> Result<Self, serde_json::Error> {
        let config: Self = serde_json::from_str(text)?;
        Ok(config.sanitized())
    }

    /// Save as JSON.
    pub fn to_json(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string(self)
    }
}

/// Raw text surfaces one server update carries.
#[derive(Debug, Clone, Copy, Default)]
pub struct ServerText<'a> {
    /// Join address (`play.example.net` or `host:port`).
    pub address: Option<&'a str>,
    /// Sidebar title line.
    pub sidebar_title: Option<&'a str>,
    /// Tab-list header block (newlines allowed).
    pub tab_header: Option<&'a str>,
    /// Recent chat lines.
    pub chat: &'a [&'a str],
    /// Tab-list body lines.
    pub tab_lines: &'a [&'a str],
    /// Sidebar body lines, top to bottom.
    pub sidebar_lines: &'a [&'a str],
}

impl<'a> ServerText<'a> {
    /// Signals for mode detection, referencing this text.
    pub fn signals(&self) -> ModeSignals<'a> {
        ModeSignals {
            address: self.address,
            sidebar_title: self.sidebar_title,
            tab_header: self.tab_header,
            chat: self.chat,
        }
    }
}

/// Everything one server-data pass produces.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ServerData {
    /// Effective mode (forced, detected, or unknown).
    pub mode: Mode,
    /// Detection detail; default when detection is disabled.
    pub detection: ModeDetection,
    /// Bounded, structured tab entries.
    pub tab: Vec<TabEntry>,
    /// Ordered sidebar label/value lines.
    pub sidebar: Sidebar,
    /// Per-mode payloads; only the matching mode's slot is filled.
    pub extracted: Extracted,
}

/// Parse one server update: detect the mode, parse tab and sidebar, run the matching
/// extractor. All caps come from `config`; all parsers fail closed.
pub fn parse(text: &ServerText<'_>, config: &ServerDataConfig) -> ServerData {
    if !config.enabled {
        return ServerData::default();
    }
    let config = config.clone().sanitized();
    let mut detection = if config.detect_modes {
        detect_mode(&text.signals())
    } else {
        ModeDetection::default()
    };
    if let Some(forced) = config.force_mode {
        if forced != Mode::Unknown {
            detection.mode = forced;
            detection.confidence = 100;
        }
    }
    let mode = detection.mode;
    let tab = parse_tab_lines_capped(text.tab_lines, config.max_tab_entries);
    let sidebar = parse_sidebar(text.sidebar_title, text.sidebar_lines, config.max_sidebar_lines);
    let extracted = Extracted::extract(mode, &sidebar, &tab);
    ServerData {
        mode,
        detection,
        tab,
        sidebar,
        extracted,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample<'a>(tab: &'a [&'a str], side: &'a [&'a str]) -> ServerText<'a> {
        ServerText {
            address: Some("play.example.net"),
            sidebar_title: Some("BED WARS"),
            tab_header: None,
            chat: &[],
            tab_lines: tab,
            sidebar_lines: side,
        }
    }

    #[test]
    fn config_round_trips_and_clamps() {
        let config = ServerDataConfig::from_json(
            r#"{"maxTabEntries": 9999, "maxSidebarLines": 0, "maxChatLines": 7, "maxTextChars": 2}"#,
        )
        .expect("parse config");
        assert_eq!(config.max_tab_entries, MAX_TAB_ENTRIES);
        assert_eq!(config.max_sidebar_lines, 1);
        assert_eq!(config.max_chat_lines, 7);
        assert_eq!(config.max_text_chars, 16);
        assert!(config.enabled, "missing fields take defaults");
        let json = config.to_json().expect("serialise");
        assert_eq!(ServerDataConfig::from_json(&json).expect("reparse"), config);
    }

    #[test]
    fn parse_gates_on_enabled_and_force_mode() {
        let tab = ["§7[§bMVP§7] §fNotch"];
        let side = ["§6§lBED WARS", "§7Kills: §f12"];
        let text = sample(&tab, &side);

        let disabled = ServerDataConfig {
            enabled: false,
            ..ServerDataConfig::default()
        };
        assert_eq!(parse(&text, &disabled), ServerData::default());

        let forced = ServerDataConfig {
            force_mode: Some(Mode::Prison),
            ..ServerDataConfig::default()
        };
        let data = parse(&text, &forced);
        assert_eq!(data.mode, Mode::Prison);
        assert_eq!(data.detection.confidence, 100);
        assert!(data.extracted.prison.is_some());
        assert!(data.extracted.bedwars.is_none());

        let no_detect = ServerDataConfig {
            detect_modes: false,
            ..ServerDataConfig::default()
        };
        let data = parse(&text, &no_detect);
        assert_eq!(data.mode, Mode::Unknown);
        assert_eq!(data.detection, ModeDetection::default());
    }

    #[test]
    fn parse_populates_tab_sidebar_and_matching_extractor() {
        let tab = ["§7[§bMVP§7] §fNotch", "§7[§aVIP§7] §fAlex §7(§e42§7)"];
        let side = [
            "§6§lBED WARS",
            "§7Kills: §f12",
            "§7Final Kills: §f3",
            "§7Beds Broken: §f2",
            "§7Next Event: §bDiamond II in 2:30",
        ];
        let data = parse(&sample(&tab, &side), &ServerDataConfig::default());
        assert_eq!(data.mode, Mode::Bedwars);
        assert_eq!(data.tab.len(), 2);
        assert_eq!(data.tab[0].name, "Notch");
        assert_eq!(data.sidebar.title.as_deref(), Some("BED WARS"));
        let bedwars = data.extracted.bedwars.expect("bedwars payload");
        assert_eq!(bedwars.kills, Some(12));
        assert_eq!(bedwars.final_kills, Some(3));
        assert_eq!(bedwars.beds_broken, Some(2));
        assert_eq!(bedwars.timers[0].seconds, 150);
    }

    #[test]
    fn parse_is_bounded_and_tolerates_garbage() {
        let long = "§c".to_string() + &"x".repeat(MAX_TEXT_CHARS * 8);
        let tab: Vec<String> = (0..MAX_TAB_ENTRIES * 2)
            .map(|index| format!("Faction | Player{index}"))
            .collect();
        let side: Vec<String> = (0..MAX_SIDEBAR_LINES * 3)
            .map(|index| format!("Label{index}: value{index}"))
            .collect();
        let tab_refs: Vec<&str> = tab.iter().map(String::as_str).chain([long.as_str()]).collect();
        let side_refs: Vec<&str> = side.iter().map(String::as_str).chain([long.as_str()]).collect();
        let text = ServerText {
            tab_lines: &tab_refs,
            sidebar_lines: &side_refs,
            ..ServerText::default()
        };
        let data = parse(&text, &ServerDataConfig::default());
        assert_eq!(data.mode, Mode::Unknown);
        assert_eq!(data.tab.len(), MAX_TAB_ENTRIES);
        assert_eq!(data.sidebar.lines.len(), MAX_SIDEBAR_LINES);
        for entry in &data.tab {
            assert!(entry.prefix.chars().count() <= MAX_TAB_TEXT_CHARS);
            assert!(entry.suffix.chars().count() <= MAX_TAB_TEXT_CHARS);
        }
    }
}
