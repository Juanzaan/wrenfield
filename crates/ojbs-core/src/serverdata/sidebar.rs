//! Generic sidebar parser: ordered label/value lines from a scoreboard sidebar.
//!
//! The sidebar is the most universal server surface - nearly every gamemode puts its
//! state there - so it is parsed once into [`SidebarLine`]s and the per-mode extractors
//! read it by label. A line splits on the first `:`, `»`, `›`, `>`, `|`, `=` or spaced
//! ` - `; a `:` only splits when the label has a letter, so a bare clock (`12:34`) stays
//! one label. Leading bullets (`• * > » | -`) are stripped first. A line with no
//! separator is kept as a label with `value: None` - headers and multi-line sections
//! survive that way, and the parser pairs a bare header (`KOTH`) with the next plain
//! line so [`Sidebar::value_for`] finds the value under the header's label.
//!
//! Colour codes are stripped (the structured form is plain text), control characters
//! become spaces, every string is capped at [`MAX_SIDEBAR_TEXT_CHARS`] and at most
//! [`MAX_SIDEBAR_LINES`] lines are kept. Blank lines are skipped. Nothing here panics on
//! malformed input: bad lines become plain labels, never errors.

use serde::{Deserialize, Serialize};

use crate::serverdata::colour::{cap_chars, clean_line, normalize_key};
use crate::serverdata::{MAX_SIDEBAR_LINES, MAX_SIDEBAR_TEXT_CHARS};

/// One sidebar row: a label and, when the line carried one, its value.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct SidebarLine {
    pub label: String,
    pub value: Option<String>,
}

impl SidebarLine {
    /// A label-only row (header or the first half of a multi-line section).
    pub fn header(label: &str) -> Self {
        Self {
            label: cap_chars(&clean_line(label), MAX_SIDEBAR_TEXT_CHARS),
            value: None,
        }
    }

    /// A label/value row.
    pub fn pair(label: &str, value: &str) -> Self {
        Self {
            label: cap_chars(&clean_line(label), MAX_SIDEBAR_TEXT_CHARS),
            value: Some(cap_chars(&clean_line(value), MAX_SIDEBAR_TEXT_CHARS)),
        }
    }

    /// Cleaned `label: value` text.
    pub fn text(&self) -> String {
        match &self.value {
            Some(value) if !value.is_empty() => format!("{}: {}", self.label, value),
            _ => self.label.clone(),
        }
    }
}

/// One parsed sidebar: optional title plus ordered rows.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Sidebar {
    pub title: Option<String>,
    pub lines: Vec<SidebarLine>,
}

impl Sidebar {
    /// Parse a title and body lines, keeping at most [`MAX_SIDEBAR_LINES`] rows.
    pub fn parse<I, S>(title: Option<&str>, lines: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        Self::parse_capped(title, lines, MAX_SIDEBAR_LINES)
    }

    /// Parse with an explicit line cap (clamped to `1..=MAX_SIDEBAR_LINES`).
    pub fn parse_capped<I, S>(title: Option<&str>, lines: I, max: usize) -> Self
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        let cap = max.clamp(1, MAX_SIDEBAR_LINES);
        let title = title
            .map(clean_line)
            .filter(|text| !text.is_empty())
            .map(|text| cap_chars(&text, MAX_SIDEBAR_TEXT_CHARS));
        let mut out = Vec::new();
        let mut pending: Option<usize> = None;
        for line in lines {
            if out.len() >= cap {
                break;
            }
            let Some((parsed, had_separator)) = parse_line_parts(line.as_ref()) else {
                continue;
            };
            let index = out.len();
            let has_value = parsed.value.is_some();
            out.push(parsed);
            if has_value || had_separator {
                // An explicit value, or an explicit empty value (`Label:`), ends a
                // multi-line section. Only a bare header (`KOTH`) can claim the next row.
                pending = None;
            } else if is_section_header(&out[index].label) {
                if let Some(previous) = pending.take() {
                    let value = out[index].label.clone();
                    if let Some(previous) = out.get_mut(previous) {
                        previous.value = Some(value);
                    }
                } else {
                    pending = Some(index);
                }
            } else {
                pending = None;
            }
        }
        Self { title, lines: out }
    }

    pub fn is_empty(&self) -> bool {
        self.lines.is_empty() && self.title.is_none()
    }

    pub fn len(&self) -> usize {
        self.lines.len()
    }

    /// First row whose normalised label equals `label` (colour/case insensitive).
    pub fn find_line(&self, label: &str) -> Option<&SidebarLine> {
        let key = normalize_key(label);
        if key.is_empty() {
            return None;
        }
        self.lines.iter().find(|line| normalize_key(&line.label) == key)
    }

    /// First row whose normalised label equals `label` or starts with it followed by a
    /// separator (`Next Event` matches `Next Event: Diamond II in 2:30`).
    pub fn find_prefixed(&self, label: &str) -> Option<&SidebarLine> {
        let key = normalize_key(label);
        if key.is_empty() {
            return None;
        }
        self.lines.iter().find(|line| {
            let line_key = normalize_key(&line.label);
            line_key == key
                || line_key.strip_prefix(&key).map_or(false, |rest| {
                    rest.chars()
                        .next()
                        .map_or(false, |c| matches!(c, ':' | ' ' | '»' | '›' | '>' | '|' | '='))
                })
        })
    }

    /// Value for a label (exact, colour/case insensitive). Multi-line sections are
    /// paired at parse time, so a bare `KOTH` header already carries the next line.
    pub fn value_for(&self, label: &str) -> Option<&str> {
        let key = normalize_key(label);
        if key.is_empty() {
            return None;
        }
        self.lines
            .iter()
            .find(|line| normalize_key(&line.label) == key)
            .and_then(|line| line.value.as_deref())
            .filter(|value| !value.is_empty())
    }

    /// Value for the first matching label from `labels`, in order.
    pub fn value_for_any(&self, labels: &[&str]) -> Option<&str> {
        labels.iter().find_map(|label| self.value_for(label))
    }

    /// Value for a label, its prefix form, or the first of several labels.
    pub fn find_value(&self, labels: &[&str]) -> Option<String> {
        for label in labels {
            if let Some(value) = self.value_for(label) {
                return Some(value.to_string());
            }
            if let Some(value) = self.find_prefixed(label).and_then(|line| line.value.as_deref()) {
                return Some(value.to_string());
            }
        }
        None
    }
}

/// Split one cleaned line into a label, optional value, and whether a separator was
/// present (an empty value after a separator is explicit, not a pending header).
fn split_label_value(line: &str) -> (String, Option<String>, bool) {
    let chars: Vec<char> = line.chars().collect();
    for (index, c) in chars.iter().copied().enumerate() {
        let label: String = chars[..index].iter().collect();
        let label = label.trim();
        let is_separator = match c {
            ':' => label.chars().any(|ch| ch.is_alphabetic()),
            '»' | '›' | '>' | '|' | '=' => true,
            '-' => {
                label.chars().any(|ch| ch.is_alphabetic())
                    && index > 0
                    && chars.get(index + 1) == Some(&' ')
                    && index
                        .checked_sub(1)
                        .and_then(|before| chars.get(before))
                        .map_or(false, |c| *c == ' ')
            }
            _ => false,
        };
        if !is_separator || label.is_empty() {
            continue;
        }
        let value: String = chars[index + 1..].iter().collect();
        let value = value.trim();
        return (
            label.to_string(),
            if value.is_empty() {
                None
            } else {
                Some(value.to_string())
            },
            true,
        );
    }
    (line.to_string(), None, false)
}

/// A line that can head a multi-line section: short, few words, has a letter and no
/// digits (`KOTH`, `Events`). Clocks and score rows never qualify.
fn is_section_header(label: &str) -> bool {
    let label = label.trim();
    !label.is_empty()
        && label.chars().count() <= 32
        && label.split_whitespace().count() <= 4
        && label.chars().any(|c| c.is_alphabetic())
        && !label.chars().any(|c| c.is_ascii_digit())
}

fn parse_line_parts(line: &str) -> Option<(SidebarLine, bool)> {
    let cleaned = clean_line(line);
    if cleaned.is_empty() {
        return None;
    }
    let trimmed = cleaned
        .trim_start_matches(|c: char| c.is_whitespace() || matches!(c, '•' | '*' | '>' | '»' | '|' | '-'))
        .trim_start();
    if trimmed.is_empty() {
        return None;
    }
    let (label, value, had_separator) = split_label_value(trimmed);
    let label = cap_chars(label.trim(), MAX_SIDEBAR_TEXT_CHARS);
    if label.is_empty() {
        return None;
    }
    let value = value
        .map(|value| cap_chars(value.trim(), MAX_SIDEBAR_TEXT_CHARS))
        .filter(|value| !value.is_empty());
    Some((SidebarLine { label, value }, had_separator))
}

/// Parse one sidebar line; `None` for blank input.
pub fn parse_sidebar_line(line: &str) -> Option<SidebarLine> {
    parse_line_parts(line).map(|(line, _)| line)
}

/// Convenience: parse a title and sidebar lines.
pub fn parse_sidebar<I, S>(title: Option<&str>, lines: I, max: usize) -> Sidebar
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    Sidebar::parse_capped(title, lines, max)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bedwars_sidebar_splits_labels_and_values() {
        let sidebar = Sidebar::parse(
            Some("§e§lBED WARS"),
            [
                "§7§m----------------",
                "§f§lBed Wars §7§lSolo",
                "§7Kills: §f12",
                "§7Final Kills: §f3",
                "§7Beds Broken: §f2",
                "§7Winstreak: §a4",
                "§7Next Event: §bDiamond II in §e2:30",
                "§7Diamonds: §b4",
            ],
        );
        assert_eq!(sidebar.title.as_deref(), Some("BED WARS"));
        assert_eq!(sidebar.value_for("Kills"), Some("12"));
        assert_eq!(sidebar.value_for("Final Kills"), Some("3"));
        assert_eq!(sidebar.value_for("Beds Broken"), Some("2"));
        assert_eq!(sidebar.value_for("Winstreak"), Some("4"));
        assert_eq!(sidebar.value_for("Next Event"), Some("Diamond II in 2:30"));
        assert_eq!(sidebar.value_for("Diamonds"), Some("4"));
        assert_eq!(sidebar.len(), 7, "the rule line is skipped");
        assert_eq!(sidebar.lines[0].label, "Bed Wars Solo");
        assert_eq!(sidebar.find_line("kills").map(|line| line.value.as_deref()), Some(Some("12")));
    }

    #[test]
    fn skyblock_hcf_and_alt_separators() {
        let skyblock = Sidebar::parse(
            Some("SKYBLOCK"),
            [
                "Profile: Apple",
                "Purse: $12,345",
                "Area: The Hub",
                "Dungeon: Catacombs F5",
                "Secrets: 3/10",
            ],
        );
        assert_eq!(skyblock.value_for("Profile"), Some("Apple"));
        assert_eq!(skyblock.value_for("Purse"), Some("$12,345"));
        assert_eq!(skyblock.find_value(&["Dungeon", "Catacombs"]).as_deref(), Some("Catacombs F5"));

        let hcf = Sidebar::parse(
            None,
            [
                "  • Faction » Frost",
                "  DTR » MAX",
                "  Lives » 3",
                "  Balance » 12.5k",
                "  KOTH",
                "  AstralMC",
            ],
        );
        assert_eq!(hcf.value_for("Faction"), Some("Frost"));
        assert_eq!(hcf.value_for("DTR"), Some("MAX"));
        assert_eq!(hcf.value_for("Balance"), Some("12.5k"));
        // Bare label pairs with the next separator-less line.
        assert_eq!(hcf.value_for("KOTH"), Some("AstralMC"));
        assert_eq!(hcf.value_for("missing"), None);
        assert_eq!(hcf.value_for(""), None);

        let equals = Sidebar::parse(None, ["Mine = A", "Reset - 2:30", "Rank: §6Guard"]);
        assert_eq!(equals.value_for("Mine"), Some("A"));
        assert_eq!(equals.value_for("Reset"), Some("2:30"));
        assert_eq!(equals.value_for("Rank"), Some("Guard"));
    }

    #[test]
    fn clocks_stay_one_label_and_malformed_lines_fail_closed() {
        let sidebar = Sidebar::parse(
            Some("§r"),
            ["12:34", ": value", "§7§m-----", "   ", "", "Label:", "Label:   "],
        );
        assert_eq!(sidebar.title, None);
        assert_eq!(sidebar.lines[0].label, "12:34");
        assert_eq!(sidebar.lines[0].value, None);
        assert_eq!(sidebar.lines[1].label, ": value");
        assert_eq!(sidebar.lines[2].label, "Label");
        assert_eq!(sidebar.lines[2].value, None);
        assert_eq!(sidebar.lines[3].label, "Label");
        assert_eq!(sidebar.len(), 4, "blank and rule lines are skipped");
        assert_eq!(parse_sidebar_line("   "), None);
        assert_eq!(parse_sidebar_line("•"), None);
    }

    #[test]
    fn caps_lines_and_text() {
        let lines: Vec<String> = (0..MAX_SIDEBAR_LINES * 3)
            .map(|index| format!("Label{index}: value{index}"))
            .collect();
        let sidebar = Sidebar::parse(None, &lines);
        assert_eq!(sidebar.len(), MAX_SIDEBAR_LINES);
        assert_eq!(sidebar.lines[0].label, "Label0");
        assert_eq!(sidebar.value_for("Label31"), Some("value31"));
        assert_eq!(sidebar.value_for("Label32"), None);

        let long = "x".repeat(MAX_SIDEBAR_TEXT_CHARS * 4);
        let sidebar = Sidebar::parse(None, [format!("Key: {long}")]);
        assert_eq!(sidebar.lines[0].label, "Key");
        assert_eq!(
            sidebar.lines[0].value.as_deref().map(str::len),
            Some(MAX_SIDEBAR_TEXT_CHARS)
        );
        let capped = Sidebar::parse_capped(None, &lines, 2);
        assert_eq!(capped.len(), 2);
        assert_eq!(Sidebar::parse_capped(None, &lines, 0).len(), 1);
    }

    #[test]
    fn prefixed_lookup_and_find_value() {
        let sidebar = Sidebar::parse(None, ["Next Event: Diamond II in 2:30", "DTR: 1.5/3.0"]);
        assert_eq!(sidebar.find_prefixed("Next Event").and_then(|line| line.value.as_deref()), Some("Diamond II in 2:30"));
        assert_eq!(sidebar.find_value(&["Next", "Next Event"]).as_deref(), Some("Diamond II in 2:30"));
        assert_eq!(sidebar.find_value(&["Missing"]), None);
        assert_eq!(sidebar.find_prefixed("").map(|line| line.label.as_str()), None);
    }

    #[test]
    fn serde_round_trip() {
        let sidebar = Sidebar::parse(Some("§6Test"), ["DTR: 1.5", "KOTH", "AstralMC"]);
        let json = serde_json::to_string(&sidebar).unwrap();
        let back: Sidebar = serde_json::from_str(&json).unwrap();
        assert_eq!(back, sidebar);
        let partial: Sidebar = serde_json::from_str("{}").unwrap();
        assert!(partial.is_empty());
    }
}
