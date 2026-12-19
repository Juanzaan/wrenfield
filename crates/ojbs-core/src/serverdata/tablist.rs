//! Generic tab-list parser: one structured entry per player row.
//!
//! A row is `prefix + name + suffix` with an optional ping and the team colour that
//! colours it. Real servers send the row in one of two shapes:
//!
//! - **display string** - the whole row as styled text, e.g.
//!   `§7[§bMVP§7] §fNotch §7(§e42§7)`. The player name is the first unbracketed,
//!   non-label token; a pipe row (`Frost | Alex | 1.5`) takes the name from the second
//!   cell, since the first cell is the faction/team.
//! - **explicit parts** - prefix, name and suffix already separated by the game
//!   (scoreboard team prefix/suffix). Use [`TabEntry::from_parts`]; no guessing.
//!
//! Colour codes are understood everywhere: the plain name is recovered from styled
//! text, `prefix`/`suffix` keep their original codes (capped), and `team_colour` is the
//! first explicit colour in the prefix, then the whole row. [`render`](super::colour::render)
//! is what makes the split exact - each plain character knows which raw character it came
//! from, so prefix and suffix are sliced on real boundaries.
//!
//! Malformed rows (empty, no name-like token, oversized) return `None` and are skipped by
//! [`parse_tab_lines`]. At most [`MAX_TAB_ENTRIES`] entries are kept and every stored
//! string is capped at [`MAX_TAB_TEXT_CHARS`]. Pings below zero (Minecraft's "unknown")
//! become `None`; positive pings are clamped to [`MAX_PING`].

use serde::{Deserialize, Serialize};

use crate::serverdata::colour::{cap_chars, clean_line, first_colour, is_legacy_code, Colour};
use crate::serverdata::{MAX_TAB_ENTRIES, MAX_TAB_TEXT_CHARS};

/// Highest ping kept; larger values are clamped.
pub const MAX_PING: u16 = 9_999;
/// Longest player name accepted by the name heuristic.
pub const MAX_NAME_CHARS: usize = 16;
/// Shortest player name accepted by the name heuristic.
pub const MIN_NAME_CHARS: usize = 3;

/// One parsed tab-list row.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct TabEntry {
    /// Styled text before the name (rank, faction, team tag).
    pub prefix: String,
    /// Plain player name.
    pub name: String,
    /// Styled text after the name (DTR, stats, team suffix).
    pub suffix: String,
    /// Latency in milliseconds; `None` when the server reports it as unknown.
    pub ping: Option<u16>,
    /// First explicit colour of the row, used as the team colour.
    pub team_colour: Option<Colour>,
}

impl TabEntry {
    /// Build from already-separated parts (the scoreboard-team shape). Returns `None`
    /// when the name is empty after cleaning.
    pub fn from_parts(prefix: &str, name: &str, suffix: &str, ping: Option<i32>) -> Option<Self> {
        let name_colour = first_colour(name);
        let name = cap_chars(&clean_line(name), MAX_TAB_TEXT_CHARS);
        if name.is_empty() {
            return None;
        }
        let prefix = cap_chars(prefix, MAX_TAB_TEXT_CHARS);
        let suffix = cap_chars(suffix, MAX_TAB_TEXT_CHARS);
        let team_colour = first_colour(&prefix)
            .or(name_colour)
            .or_else(|| first_colour(&suffix));
        Some(Self {
            prefix,
            name,
            suffix,
            ping: sanitize_ping(ping),
            team_colour,
        })
    }

    /// Parse one display line with no ping.
    pub fn parse(line: &str) -> Option<Self> {
        Self::parse_with_ping(line, None)
    }

    /// Parse one display line and attach a ping.
    pub fn parse_with_ping(line: &str, ping: Option<i32>) -> Option<Self> {
        let raw = cap_chars(line, MAX_TAB_TEXT_CHARS);
        let (plain, offsets) = plain_with_offsets(&raw);
        let (start, end) = locate_name(&plain)?;
        let raw_start = offsets.get(start)?.0;
        let raw_end = offsets.get(end.checked_sub(1)?)?.1;
        let prefix = raw.get(..raw_start).unwrap_or("").trim().to_string();
        let name = slice_chars(&plain, start, end)?.trim().to_string();
        let suffix = raw.get(raw_end..).unwrap_or("").trim().to_string();
        if name.is_empty() {
            return None;
        }
        let team_colour = first_colour(&prefix)
            .or_else(|| first_colour(&name))
            .or_else(|| first_colour(&raw));
        Some(Self {
            prefix: cap_chars(&prefix, MAX_TAB_TEXT_CHARS),
            name: cap_chars(&name, MAX_TAB_TEXT_CHARS),
            suffix: cap_chars(&suffix, MAX_TAB_TEXT_CHARS),
            ping: sanitize_ping(ping),
            team_colour,
        })
    }

    /// Plain `prefix name suffix` text.
    pub fn display(&self) -> String {
        clean_line(&format!("{} {} {}", self.prefix, self.name, self.suffix))
    }
}

/// Sanitise a raw ping: negative is unknown, anything else is clamped to [`MAX_PING`].
pub fn sanitize_ping(ping: Option<i32>) -> Option<u16> {
    ping.filter(|value| *value >= 0)
        .map(|value| value.min(MAX_PING as i32) as u16)
}

/// Slice by character indices (not byte offsets), returning `None` for an invalid range.
fn slice_chars(text: &str, start: usize, end: usize) -> Option<&str> {
    if start > end {
        return None;
    }
    let start_byte = text.char_indices().nth(start).map(|(index, _)| index)?;
    let end_byte = match text.char_indices().nth(end) {
        Some((index, _)) => index,
        None if end == text.chars().count() => text.len(),
        None => return None,
    };
    text.get(start_byte..end_byte)
}

/// Plain text plus the raw byte span of each plain character.
fn plain_with_offsets(raw: &str) -> (String, Vec<(usize, usize)>) {
    let mut plain = String::with_capacity(raw.len());
    let mut offsets = Vec::with_capacity(raw.len());
    let mut chars = raw.char_indices().peekable();
    while let Some((start, c)) = chars.next() {
        if c == '§' {
            chars.next();
            continue;
        }
        if c == '&' {
            if let Some(&(_, next)) = chars.peek() {
                if is_legacy_code(next) {
                    chars.next();
                    continue;
                }
            }
        }
        plain.push(if c.is_control() { ' ' } else { c });
        offsets.push((start, start + c.len_utf8()));
    }
    (plain, offsets)
}

/// Words that are labels, not player names, when they appear unbracketed in a tab row.
const LABEL_WORDS: &[&str] = &[
    "level", "team", "ping", "next", "event", "stats", "players", "online", "info", "profile",
    "purse", "tokens", "kills", "deaths", "wins", "losses", "streak", "bed", "beds", "final",
    "finals", "winstreak", "coins", "souls", "heads", "mystery", "dust", "shards", "opals",
    "mines", "mine", "rank", "reset", "multiplier", "kit", "teammates", "border", "arena",
    "combo", "reach", "elo", "division", "playtime", "session", "day", "time", "diamond",
    "diamonds", "emerald", "emeralds", "skyblock", "bedwars", "skywars", "duels", "practice",
    "prison", "faction", "factions", "dtr", "lives", "balance", "koth", "sidebar", "tab", "hud",
    "server", "mode", "map", "lobby", "party", "guild", "status", "health", "mana", "defense",
    "speed", "floor", "secrets", "dungeon", "catacombs", "class", "boss", "wave", "score",
];

fn is_label_word(token: &str) -> bool {
    let lower = token.to_ascii_lowercase();
    LABEL_WORDS.contains(&lower.as_str())
}

fn is_bracket(c: char) -> bool {
    matches!(c, '[' | '(' | '{' | '<' | '【')
}

fn is_name_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// A plausible Minecraft player name: 3-16 chars, alphanumeric/underscore, starts with a
/// letter or underscore, has a letter, is not a label word.
fn is_name_like(token: &str) -> bool {
    let count = token.chars().count();
    if !(MIN_NAME_CHARS..=MAX_NAME_CHARS).contains(&count) {
        return false;
    }
    if !token.chars().all(is_name_char) {
        return false;
    }
    let first = token.chars().next().unwrap_or(' ');
    if !(first.is_alphabetic() || first == '_') {
        return false;
    }
    if !token.chars().any(|c| c.is_alphabetic()) {
        return false;
    }
    !is_label_word(token)
}

/// Trim surrounding punctuation from a whitespace token; returns the core range.
fn token_core(token: &str, start: usize) -> Option<(usize, usize)> {
    let chars: Vec<char> = token.chars().collect();
    let mut left = 0;
    let mut right = chars.len();
    while left < right && matches!(chars[left], '[' | '(' | '{' | '<' | ']' | ')' | '}' | '>' | ',' | ';' | ':' | '|') {
        left += 1;
    }
    while right > left
        && matches!(chars[right - 1], '[' | '(' | '{' | '<' | ']' | ')' | '}' | '>' | ',' | ';' | ':' | '|' | '.')
    {
        right -= 1;
    }
    if left >= right {
        return None;
    }
    Some((start + left, start + right))
}

fn is_bracketed(token: &str) -> bool {
    token.trim_start().chars().next().map(is_bracket).unwrap_or(false)
}

/// Locate the player name in plain text as a character range `[start, end)`.
fn locate_name(plain: &str) -> Option<(usize, usize)> {
    let chars: Vec<char> = plain.chars().collect();
    let len = chars.len();
    if len == 0 {
        return None;
    }

    // Pipe rows: cell 0 is prefix, cell 1 holds the player name.
    let mut cells: Vec<(usize, usize)> = Vec::new();
    let mut cell_start = 0;
    for (index, c) in chars.iter().enumerate() {
        if *c == '|' {
            cells.push((cell_start, index));
            cell_start = index + 1;
        }
    }
    cells.push((cell_start, len));
    if cells.len() >= 2 {
        // A pipe row with an empty second cell is malformed (`Frost |`), not a name row.
        if chars[cells[1].0..cells[1].1].iter().all(|c| c.is_whitespace()) {
            return None;
        }
        if let Some(range) = find_in_range(&chars, cells[1].0, cells[1].1) {
            return Some(range);
        }
    }
    find_in_range(&chars, 0, len)
}

/// First name-like token inside `[start, end)`, skipping bracketed tokens and tokens
/// immediately followed by `:` (those are labels).
fn find_in_range(chars: &[char], start: usize, end: usize) -> Option<(usize, usize)> {
    let mut index = start;
    while index < end {
        while index < end && chars[index].is_whitespace() {
            index += 1;
        }
        let token_start = index;
        while index < end && !chars[index].is_whitespace() {
            index += 1;
        }
        if token_start == index {
            continue;
        }
        let token: String = chars[token_start..index].iter().collect();
        if is_bracketed(&token) {
            continue;
        }
        let Some((core_start, core_end)) = token_core(&token, token_start) else {
            continue;
        };
        let core: String = chars[core_start..core_end].iter().collect();
        if !is_name_like(&core) {
            continue;
        }
        if chars.get(core_end) == Some(&':') {
            continue;
        }
        return Some((core_start, core_end));
    }
    None
}

/// Parse one tab-list display line.
pub fn parse_tab_line(line: &str) -> Option<TabEntry> {
    TabEntry::parse(line)
}

/// Parse one tab-list display line with a ping (`i32`, Minecraft style: negative is unknown).
pub fn parse_tab_line_with_ping(line: &str, ping: Option<i32>) -> Option<TabEntry> {
    TabEntry::parse_with_ping(line, ping)
}

/// Parse tab-list lines, keeping at most [`MAX_TAB_ENTRIES`] entries.
pub fn parse_tab_lines<I, S>(lines: I) -> Vec<TabEntry>
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    parse_tab_lines_capped(lines, MAX_TAB_ENTRIES)
}

/// Parse tab-list lines with an explicit entry cap (clamped to `1..=MAX_TAB_ENTRIES`).
pub fn parse_tab_lines_capped<I, S>(lines: I, max: usize) -> Vec<TabEntry>
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let cap = max.clamp(1, MAX_TAB_ENTRIES);
    let mut out = Vec::new();
    for line in lines {
        if out.len() >= cap {
            break;
        }
        if let Some(entry) = parse_tab_line(line.as_ref()) {
            out.push(entry);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hypixel_style_row_with_rank_and_ping() {
        let entry = parse_tab_line_with_ping("§7[§bMVP§7] §fNotch §7(§e42§7)", Some(42)).unwrap();
        assert_eq!(entry.name, "Notch");
        assert_eq!(entry.prefix, "§7[§bMVP§7] §f");
        assert_eq!(entry.suffix, "§7(§e42§7)");
        assert_eq!(entry.ping, Some(42));
        assert_eq!(entry.team_colour, Some(Colour::Gray));

        let entry = parse_tab_line("§7[§aVIP§7] §fAlex").unwrap();
        assert_eq!(entry.name, "Alex");
        assert_eq!(entry.prefix, "§7[§aVIP§7] §f");
        assert_eq!(entry.suffix, "");
    }

    #[test]
    fn pipe_row_takes_name_from_second_cell() {
        let entry = parse_tab_line("§bFrost §7| §fAlex §7| §a1.5").unwrap();
        assert_eq!(entry.name, "Alex");
        assert_eq!(entry.prefix, "§bFrost §7| §f");
        assert_eq!(entry.suffix, "§7| §a1.5");
        assert_eq!(entry.team_colour, Some(Colour::Aqua));

        let bracket = parse_tab_line("§d[§bVelt§d] §fSteve §7[§a3.0§7]").unwrap();
        assert_eq!(bracket.name, "Steve");
        assert_eq!(bracket.prefix, "§d[§bVelt§d] §f");
    }

    #[test]
    fn explicit_parts_skip_the_heuristic() {
        let entry = TabEntry::from_parts("§c[Red]", "Steve", "§7 3", Some(120)).unwrap();
        assert_eq!(entry.name, "Steve");
        assert_eq!(entry.prefix, "§c[Red]");
        assert_eq!(entry.suffix, "§7 3");
        assert_eq!(entry.ping, Some(120));
        assert_eq!(entry.team_colour, Some(Colour::Red));
        assert!(TabEntry::from_parts("", "§r", "", None).is_none());
    }

    #[test]
    fn team_colour_falls_back_to_whole_row() {
        let entry = parse_tab_line("[Frost] Alex").unwrap();
        assert_eq!(entry.name, "Alex");
        assert_eq!(entry.team_colour, None);

        let entry = parse_tab_line("§6[Frost] §fAlex").unwrap();
        assert_eq!(entry.name, "Alex");
        assert_eq!(entry.team_colour, Some(Colour::Gold));

        let entry = TabEntry::from_parts("", "§aAlex", "", None).unwrap();
        assert_eq!(entry.team_colour, Some(Colour::Green));
    }

    #[test]
    fn malformed_rows_are_skipped() {
        for bad in [
            "",
            "   ",
            "§r",
            "1",
            "12 34",
            "player:",       // label shape, not a name
            "[MVP] §r",      // no name left
            "§7---------",
        ] {
            assert!(parse_tab_line(bad).is_none(), "expected none for {bad:?}");
        }
        let entries = parse_tab_lines(["", "[MVP] Notch", "§7---", "Frost |", "Level: 5"]);
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].name, "Notch");
    }

    #[test]
    fn pings_are_sanitised() {
        assert_eq!(sanitize_ping(None), None);
        assert_eq!(sanitize_ping(Some(-1)), None);
        assert_eq!(sanitize_ping(Some(-50)), None);
        assert_eq!(sanitize_ping(Some(0)), Some(0));
        assert_eq!(sanitize_ping(Some(20_000)), Some(MAX_PING));
        let entry = parse_tab_line_with_ping("[MVP] Notch", Some(-1)).unwrap();
        assert_eq!(entry.ping, None);
    }

    #[test]
    fn entries_and_text_are_capped() {
        let lines: Vec<String> = (0..(MAX_TAB_ENTRIES * 2))
            .map(|index| format!("Frost | Player{index}"))
            .collect();
        let entries = parse_tab_lines(&lines);
        assert_eq!(entries.len(), MAX_TAB_ENTRIES);
        assert_eq!(entries[0].name, "Player0");

        let capped = parse_tab_lines_capped(&lines, 5);
        assert_eq!(capped.len(), 5);
        assert_eq!(parse_tab_lines_capped(&lines, 0).len(), 1);

        let long = format!("§bFrost§r | §fAlex§r {}", "§7x".repeat(MAX_TAB_TEXT_CHARS));
        let entry = parse_tab_line(&long).unwrap();
        assert_eq!(entry.name, "Alex");
        assert!(entry.suffix.chars().count() <= MAX_TAB_TEXT_CHARS);
        assert!(entry.display().chars().count() <= MAX_TAB_TEXT_CHARS * 3);
    }

    #[test]
    fn serde_round_trip() {
        let entry = parse_tab_line_with_ping("§7[§bMVP§7] §fNotch §7(42)", Some(42)).unwrap();
        let json = serde_json::to_string(&entry).unwrap();
        let back: TabEntry = serde_json::from_str(&json).unwrap();
        assert_eq!(back, entry);
        let partial: TabEntry = serde_json::from_str(r#"{"name":"Alex"}"#).unwrap();
        assert_eq!(partial.name, "Alex");
        assert_eq!(partial.ping, None);
    }

    #[test]
    fn control_characters_and_ampersand_codes() {
        let entry = parse_tab_line("&a[VIP] &fNotch\u{0007}").unwrap();
        assert_eq!(entry.name, "Notch");
        assert_eq!(entry.team_colour, Some(Colour::Green));
        let entry = parse_tab_line("AT&T Notch").unwrap();
        assert_eq!(entry.name, "Notch");
    }
}
