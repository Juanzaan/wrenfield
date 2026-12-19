//! Gamemode detection from the four surfaces a server update carries: join address,
//! sidebar title, tab-list header and chat.
//!
//! Detection is weighted keyword scoring, not a first-match table, so one ambiguous line
//! cannot outvote the address and title together:
//!
//! | Source | Weight |
//! |---|---:|
//! | address | 5 |
//! | sidebar title | 4 |
//! | tab header | 3 |
//! | chat (per matching line, capped) | 2 |
//!
//! The mode with the highest total wins; ties keep the earlier [`Mode::ALL`] order, so a
//! tie can never fall through to [`Mode::Unknown`]. No signal at all is `Unknown` with
//! confidence 0 - the detector never guesses. Confidence is `best / total * 100`, so a
//! clean single-mode hit is 100 and two competing modes split the percentage.
//!
//! Short keywords (three chars or fewer, like `smp`, `uhc`, `ffa`) only match whole
//! alphanumeric tokens; longer phrases match as substrings of the normalised text. Text
//! is colour-code stripped and lowercased first, so `§bDTR§r` matches `dtr`.

use serde::{Deserialize, Serialize};

use crate::serverdata::colour::normalize_key;
use crate::serverdata::{MAX_CHAT_LINES, MAX_MODE_EVIDENCE};

/// Weight of a keyword found in the join address.
pub const ADDRESS_WEIGHT: u32 = 5;
/// Weight of a keyword found in the sidebar title.
pub const SIDEBAR_TITLE_WEIGHT: u32 = 4;
/// Weight of a keyword found in the tab-list header.
pub const TAB_HEADER_WEIGHT: u32 = 3;
/// Weight of a keyword found in one chat line.
pub const CHAT_WEIGHT: u32 = 2;
/// Maximum chat hits counted per mode, so one spammed word cannot dominate.
pub const CHAT_MAX_HITS_PER_MODE: u32 = 4;

/// Server gamemode family.
#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    Hcf,
    Uhc,
    Skyblock,
    #[serde(alias = "bed_wars", alias = "bw")]
    Bedwars,
    #[serde(alias = "sky_wars", alias = "sw")]
    Skywars,
    Duels,
    Practice,
    Prison,
    #[serde(alias = "kitpvp")]
    KitPvp,
    Anarchy,
    #[serde(alias = "survival")]
    Smp,
    #[serde(alias = "mini_games", alias = "arcade")]
    Minigames,
    /// No signal, or a mode outside the known families.
    #[default]
    #[serde(other)]
    Unknown,
}

impl Mode {
    /// Every mode in tie-break order; `Unknown` is last so it never wins a tie.
    pub const ALL: [Mode; 13] = [
        Mode::Hcf,
        Mode::Uhc,
        Mode::Skyblock,
        Mode::Bedwars,
        Mode::Skywars,
        Mode::Duels,
        Mode::Practice,
        Mode::Prison,
        Mode::KitPvp,
        Mode::Anarchy,
        Mode::Smp,
        Mode::Minigames,
        Mode::Unknown,
    ];

    /// Known modes only (no `Unknown`).
    pub const KNOWN: [Mode; 12] = [
        Mode::Hcf,
        Mode::Uhc,
        Mode::Skyblock,
        Mode::Bedwars,
        Mode::Skywars,
        Mode::Duels,
        Mode::Practice,
        Mode::Prison,
        Mode::KitPvp,
        Mode::Anarchy,
        Mode::Smp,
        Mode::Minigames,
    ];

    /// Stable wire token (`bedwars`, `kit_pvp`, ...).
    pub const fn as_str(self) -> &'static str {
        match self {
            Mode::Hcf => "hcf",
            Mode::Uhc => "uhc",
            Mode::Skyblock => "skyblock",
            Mode::Bedwars => "bedwars",
            Mode::Skywars => "skywars",
            Mode::Duels => "duels",
            Mode::Practice => "practice",
            Mode::Prison => "prison",
            Mode::KitPvp => "kit_pvp",
            Mode::Anarchy => "anarchy",
            Mode::Smp => "smp",
            Mode::Minigames => "minigames",
            Mode::Unknown => "unknown",
        }
    }

    /// Human label used by HUD text.
    pub const fn display_name(self) -> &'static str {
        match self {
            Mode::Hcf => "HCF",
            Mode::Uhc => "UHC",
            Mode::Skyblock => "SkyBlock",
            Mode::Bedwars => "Bed Wars",
            Mode::Skywars => "SkyWars",
            Mode::Duels => "Duels",
            Mode::Practice => "Practice",
            Mode::Prison => "Prison",
            Mode::KitPvp => "KitPvP",
            Mode::Anarchy => "Anarchy",
            Mode::Smp => "SMP",
            Mode::Minigames => "Minigames",
            Mode::Unknown => "Unknown",
        }
    }

    /// Tolerant parse of a wire token, display name or common alias.
    pub fn from_wire(value: &str) -> Self {
        let normalized = normalize_key(value).replace([' ', '-'], "_");
        match normalized.as_str() {
            "hcf" | "factions" | "faction" | "hardcore_factions" => Mode::Hcf,
            "uhc" | "ultra_hardcore" | "hardcore_games" => Mode::Uhc,
            "skyblock" | "sky_block" => Mode::Skyblock,
            "bedwars" | "bed_wars" | "bw" => Mode::Bedwars,
            "skywars" | "sky_wars" | "sw" => Mode::Skywars,
            "duels" | "duel" => Mode::Duels,
            "practice" | "prac" | "ffa" => Mode::Practice,
            "prison" | "prison_server" => Mode::Prison,
            "kitpvp" | "kit_pvp" | "kit_pvp_server" => Mode::KitPvp,
            "anarchy" | "anarchic" => Mode::Anarchy,
            "smp" | "survival" | "survival_multiplayer" | "lifesteal" => Mode::Smp,
            "minigames" | "mini_games" | "arcade" | "party_games" => Mode::Minigames,
            _ => Mode::Unknown,
        }
    }

    /// Keywords that vote for this mode in any of the four sources.
    pub const fn keywords(self) -> &'static [&'static str] {
        match self {
            Mode::Hcf => &["hcf", "factions", "faction", "dtr", "raidable"],
            Mode::Uhc => &["uhc", "ultra hardcore", "deathmatch"],
            Mode::Skyblock => &["skyblock", "sky block", "catacombs", "dungeon"],
            Mode::Bedwars => &["bed wars", "bedwars"],
            Mode::Skywars => &["skywars", "sky wars"],
            Mode::Duels => &["duels", "duel", "nodebuff", "sumo", "bridge"],
            Mode::Practice => &["practice", "prac", "ffa"],
            Mode::Prison => &["prison", "rankup", "mine reset"],
            Mode::KitPvp => &["kitpvp", "kit pvp", "kit-pvp"],
            Mode::Anarchy => &["anarchy", "2b2t", "9b9t", "constantiam"],
            Mode::Smp => &["smp", "survival", "lifesteal", "towny"],
            Mode::Minigames => &[
                "minigames",
                "mini games",
                "arcade",
                "murder mystery",
                "build battle",
                "tnt games",
                "wool games",
                "party games",
            ],
            Mode::Unknown => &[],
        }
    }

    /// Convenience detector returning only the winning mode.
    pub fn detect(signals: &ModeSignals<'_>) -> Mode {
        detect_mode(signals).mode
    }
}

impl core::fmt::Display for Mode {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Which surface produced one evidence row.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ModeSignalKind {
    Address,
    SidebarTitle,
    TabHeader,
    Chat,
}

impl ModeSignalKind {
    pub const fn as_str(self) -> &'static str {
        match self {
            ModeSignalKind::Address => "address",
            ModeSignalKind::SidebarTitle => "sidebar_title",
            ModeSignalKind::TabHeader => "tab_header",
            ModeSignalKind::Chat => "chat",
        }
    }

}

/// One keyword hit, for diagnostics and HUD debug output.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ModeEvidence {
    pub source: ModeSignalKind,
    pub mode: Mode,
    pub keyword: String,
}

impl Default for ModeEvidence {
    fn default() -> Self {
        Self {
            source: ModeSignalKind::Address,
            mode: Mode::Unknown,
            keyword: String::new(),
        }
    }
}

/// Raw surfaces fed to detection. All optional; empty means "no signal".
#[derive(Debug, Clone, Copy, Default)]
pub struct ModeSignals<'a> {
    pub address: Option<&'a str>,
    pub sidebar_title: Option<&'a str>,
    pub tab_header: Option<&'a str>,
    pub chat: &'a [&'a str],
}

impl<'a> ModeSignals<'a> {
    /// Build from the four surfaces.
    pub fn new(
        address: Option<&'a str>,
        sidebar_title: Option<&'a str>,
        tab_header: Option<&'a str>,
        chat: &'a [&'a str],
    ) -> Self {
        Self {
            address,
            sidebar_title,
            tab_header,
            chat,
        }
    }
}

/// Detection result with the score breakdown.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ModeDetection {
    pub mode: Mode,
    /// `best / total * 100`; 0 when nothing matched.
    pub confidence: u8,
    /// Winning score.
    pub score: u32,
    /// Next-highest mode, when one scored.
    pub runner_up: Option<Mode>,
    /// Keyword hits in source order, capped at [`MAX_MODE_EVIDENCE`].
    pub evidence: Vec<ModeEvidence>,
}

/// True when `needle` occurs in `haystack`; short needles must be whole tokens.
fn contains_keyword(haystack: &str, needle: &str) -> bool {
    if needle.is_empty() {
        return false;
    }
    if needle.chars().count() > 3 {
        return haystack.contains(needle);
    }
    haystack
        .split(|c: char| !c.is_alphanumeric())
        .any(|token| token == needle)
}

fn push_evidence(
    evidence: &mut Vec<ModeEvidence>,
    source: ModeSignalKind,
    mode: Mode,
    keyword: &str,
) {
    if evidence.len() >= MAX_MODE_EVIDENCE {
        return;
    }
    evidence.push(ModeEvidence {
        source,
        mode,
        keyword: keyword.to_string(),
    });
}

/// Detect the mode with weighted keyword scoring.
pub fn detect_mode(signals: &ModeSignals<'_>) -> ModeDetection {
    let address = signals.address.map(normalize_key).unwrap_or_default();
    let sidebar = signals.sidebar_title.map(normalize_key).unwrap_or_default();
    let tab = signals.tab_header.map(normalize_key).unwrap_or_default();
    let chat: Vec<String> = signals
        .chat
        .iter()
        .take(MAX_CHAT_LINES)
        .map(|line| normalize_key(line))
        .collect();

    let mut scores = [0u32; Mode::ALL.len()];
    let mut evidence = Vec::new();
    let mut total: u32 = 0;

    for (index, mode) in Mode::ALL.iter().copied().enumerate() {
        let mut score = 0u32;
        let mut mode_chat_hits = 0u32;
        for keyword in mode.keywords() {
            if contains_keyword(&address, keyword) {
                score = score.saturating_add(ADDRESS_WEIGHT);
                push_evidence(&mut evidence, ModeSignalKind::Address, mode, keyword);
            }
            if contains_keyword(&sidebar, keyword) {
                score = score.saturating_add(SIDEBAR_TITLE_WEIGHT);
                push_evidence(&mut evidence, ModeSignalKind::SidebarTitle, mode, keyword);
            }
            if contains_keyword(&tab, keyword) {
                score = score.saturating_add(TAB_HEADER_WEIGHT);
                push_evidence(&mut evidence, ModeSignalKind::TabHeader, mode, keyword);
            }
            for line in &chat {
                if mode_chat_hits >= CHAT_MAX_HITS_PER_MODE {
                    break;
                }
                if contains_keyword(line, keyword) {
                    mode_chat_hits += 1;
                    score = score.saturating_add(CHAT_WEIGHT);
                    push_evidence(&mut evidence, ModeSignalKind::Chat, mode, keyword);
                }
            }
        }
        scores[index] = score;
        total = total.saturating_add(score);
    }

    let mut best: Option<(usize, u32)> = None;
    for (index, score) in scores.iter().copied().enumerate() {
        if score == 0 {
            continue;
        }
        if best.map_or(true, |(_, current)| score > current) {
            best = Some((index, score));
        }
    }

    let Some((best_index, best_score)) = best else {
        return ModeDetection::default();
    };
    let runner_up = scores
        .iter()
        .copied()
        .enumerate()
        .filter(|(index, score)| *index != best_index && *score > 0)
        .max_by_key(|(_, score)| *score)
        .map(|(index, _)| Mode::ALL[index]);
    let confidence = if total == 0 {
        0
    } else {
        ((best_score.saturating_mul(100) / total).min(100)) as u8
    };
    ModeDetection {
        mode: Mode::ALL[best_index],
        confidence,
        score: best_score,
        runner_up,
        evidence,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn signals<'a>(
        address: Option<&'a str>,
        sidebar: Option<&'a str>,
        tab: Option<&'a str>,
        chat: &'a [&'a str],
    ) -> ModeSignals<'a> {
        ModeSignals::new(address, sidebar, tab, chat)
    }

    #[test]
    fn every_mode_detects_from_its_own_vocabulary() {
        let cases = [
            (Mode::Hcf, "play.factions.net", "Factions", "Frost | Alex", &["Your DTR is 1.5"][..]),
            (Mode::Uhc, "uhc.example.net", "UHC", "Teams", &["Deathmatch in 5m"][..]),
            (Mode::Skyblock, "mc.hypixel.net", "SKYBLOCK", "Profile", &["Catacombs F5"][..]),
            (Mode::Bedwars, "mc.hypixel.net", "BED WARS", "BED WARS", &["Bed Wars lobby"][..]),
            (Mode::Skywars, "mc.hypixel.net", "SKYWARS", "SkyWars", &["Sky Wars lobby"][..]),
            (Mode::Duels, "mc.hypixel.net", "DUELS", "Duels", &["Nodebuff queue"][..]),
            (Mode::Practice, "practice.example.net", "Practice", "FFA", &["practice arena"][..]),
            (Mode::Prison, "prison.example.net", "PRISON", "Rankup", &["Mine reset in 2:00"][..]),
            (Mode::KitPvp, "kitpvp.example.net", "KitPvP", "Kits", &["Kit PvP lobby"][..]),
            (Mode::Anarchy, "2b2t.org", "Anarchy", "Queue", &["No rules"][..]),
            (Mode::Smp, "smp.example.net", "SMP", "Survival", &["Lifesteal hearts"][..]),
            (Mode::Minigames, "arcade.example.net", "Arcade", "Minigames", &["Build Battle"][..]),
        ];
        for (expected, address, sidebar, tab, chat) in cases {
            let detection = detect_mode(&signals(Some(address), Some(sidebar), Some(tab), chat));
            assert_eq!(detection.mode, expected, "case {expected:?} from {address}");
            assert!(detection.confidence > 0);
            assert!(!detection.evidence.is_empty());
        }
    }

    #[test]
    fn weighted_sources_outrank_one_ambiguous_line() {
        // Address says bedwars (5); sidebar says skyblock (4); tab says bedwars (3).
        let detection = detect_mode(&signals(
            Some("bedwars.example.net"),
            Some("SKYBLOCK"),
            Some("BED WARS"),
            &[],
        ));
        assert_eq!(detection.mode, Mode::Bedwars);
        assert_eq!(detection.score, 8);
        assert_eq!(detection.runner_up, Some(Mode::Skyblock));
        assert!(detection.confidence < 100);
        assert!(detection.confidence > 50);
    }

    #[test]
    fn ties_keep_enum_order_and_never_fall_to_unknown() {
        // HCF and UHC each get the same sidebar weight; HCF is earlier in ALL.
        let detection = detect_mode(&signals(None, Some("HCF UHC"), None, &[]));
        assert_eq!(detection.mode, Mode::Hcf);
        assert_eq!(detection.runner_up, Some(Mode::Uhc));
        assert_eq!(detection.confidence, 50);
    }

    #[test]
    fn no_signal_is_unknown_with_zero_confidence() {
        for signals in [
            signals(None, None, None, &[]),
            signals(Some(""), Some("§r"), Some("   "), &["", "§7"]),
        ] {
            let detection = detect_mode(&signals);
            assert_eq!(detection.mode, Mode::Unknown);
            assert_eq!(detection.confidence, 0);
            assert_eq!(detection.score, 0);
            assert!(detection.evidence.is_empty());
            assert_eq!(Mode::detect(&signals), Mode::Unknown);
        }
    }

    #[test]
    fn colour_codes_case_and_short_token_boundaries() {
        assert_eq!(detect_mode(&signals(None, Some("§b§lBED WARS§r"), None, &[])).mode, Mode::Bedwars);
        assert_eq!(detect_mode(&signals(Some("PLAY.EXAMPLE.NET"), Some("SMP"), None, &[])).mode, Mode::Smp);
        // "smp" inside a longer word does not match.
        assert_eq!(detect_mode(&signals(Some("example.something.net"), None, None, &[])).mode, Mode::Unknown);
        assert_eq!(detect_mode(&signals(Some("smp.example.net"), None, None, &[])).mode, Mode::Smp);
        // Chat is capped per mode: spam cannot outvote address + title.
        let chat: Vec<&str> = (0..40).map(|_| "prison").collect();
        let detection = detect_mode(&signals(Some("skyblock.example.net"), Some("SKYBLOCK"), None, &chat));
        assert_eq!(detection.mode, Mode::Skyblock);
    }

    #[test]
    fn evidence_and_chat_are_bounded() {
        let chat: Vec<&str> = (0..MAX_CHAT_LINES * 2)
            .map(|_| "bed wars skyblock skywars duels prison kitpvp hcf uhc smp")
            .collect();
        let detection = detect_mode(&signals(
            Some("bedwars.skyblock.hcf.uhc.prison.kitpvp.example.net"),
            Some("BED WARS SKYBLOCK HCF UHC PRISON KITPVP DUELS PRACTICE"),
            Some("BED WARS SKYBLOCK HCF UHC PRISON KITPVP DUELS"),
            &chat,
        ));
        assert!(detection.evidence.len() <= MAX_MODE_EVIDENCE);
        assert!(detection.score > 0);
    }

    #[test]
    fn mode_tokens_and_aliases_round_trip() {
        for mode in Mode::ALL {
            assert_eq!(Mode::from_wire(mode.as_str()), mode, "wire token {mode}");
        }
        for mode in Mode::KNOWN {
            assert_eq!(Mode::from_wire(mode.display_name()), mode, "display {mode}");
        }
        assert_eq!(Mode::from_wire("factions"), Mode::Hcf);
        assert_eq!(Mode::from_wire("Bed Wars"), Mode::Bedwars);
        assert_eq!(Mode::from_wire("survival"), Mode::Smp);
        assert_eq!(Mode::from_wire("nonsense"), Mode::Unknown);
        assert_eq!(Mode::from_wire(""), Mode::Unknown);
        let json = serde_json::to_string(&Mode::KitPvp).unwrap();
        assert_eq!(json, "\"kit_pvp\"");
        assert_eq!(serde_json::from_str::<Mode>("\"bed_wars\"").unwrap(), Mode::Bedwars);
        assert_eq!(serde_json::from_str::<Mode>("\"junk\"").unwrap(), Mode::Unknown);
    }

    #[test]
    fn detection_serde_round_trip() {
        let detection = detect_mode(&signals(Some("prison.example.net"), Some("PRISON"), None, &["Rankup"]));
        let json = serde_json::to_string(&detection).unwrap();
        let back: ModeDetection = serde_json::from_str(&json).unwrap();
        assert_eq!(back, detection);
        assert_eq!(back.mode, Mode::Prison);
        assert_eq!(back.evidence[0].source, ModeSignalKind::Address);
    }
}
