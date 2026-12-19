//! Legacy Minecraft colour/formatting codes: strip, classify, and render to plain text.
//!
//! Servers send `§` (section sign, U+00A7) plus a code character, and many plugins also
//! accept `&` plus the same code in config text. This module turns either form into
//! [`Colour`] / [`Formatting`] values, and [`render`] produces the plain string plus the
//! colour that is active at every character — which is what the tab-list parser needs to
//! recover a team colour without guessing where the prefix ends.
//!
//! Bounds: [`render`] keeps at most [`MAX_RENDER_CHARS`] characters. Anything longer is
//! truncated before scanning, so a hostile tab-list line cannot allocate without limit.
//! Control characters become spaces; lookups normalise through [`normalize_key`].

use serde::{Deserialize, Serialize};

/// Maximum characters [`render`] keeps from one line.
pub const MAX_RENDER_CHARS: usize = 256;
/// Maximum styled runs [`styled_runs`] returns.
pub const MAX_STYLED_RUNS: usize = 64;

/// One legacy colour. `Reset` is `§r`, which clears colour and formatting.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Colour {
    Black,
    DarkBlue,
    DarkGreen,
    DarkAqua,
    DarkRed,
    DarkPurple,
    Gold,
    Gray,
    DarkGray,
    Blue,
    Green,
    Aqua,
    Red,
    LightPurple,
    Yellow,
    White,
    Reset,
}

impl Colour {
    /// All sixteen colours, in code order.
    pub const ALL: [Colour; 16] = [
        Colour::Black,
        Colour::DarkBlue,
        Colour::DarkGreen,
        Colour::DarkAqua,
        Colour::DarkRed,
        Colour::DarkPurple,
        Colour::Gold,
        Colour::Gray,
        Colour::DarkGray,
        Colour::Blue,
        Colour::Green,
        Colour::Aqua,
        Colour::Red,
        Colour::LightPurple,
        Colour::Yellow,
        Colour::White,
    ];

    /// Parse a colour code character (`0-9a-f`, `r`); formatting codes return `None`.
    pub fn from_code(c: char) -> Option<Self> {
        Some(match c.to_ascii_lowercase() {
            '0' => Colour::Black,
            '1' => Colour::DarkBlue,
            '2' => Colour::DarkGreen,
            '3' => Colour::DarkAqua,
            '4' => Colour::DarkRed,
            '5' => Colour::DarkPurple,
            '6' => Colour::Gold,
            '7' => Colour::Gray,
            '8' => Colour::DarkGray,
            '9' => Colour::Blue,
            'a' => Colour::Green,
            'b' => Colour::Aqua,
            'c' => Colour::Red,
            'd' => Colour::LightPurple,
            'e' => Colour::Yellow,
            'f' => Colour::White,
            'r' => Colour::Reset,
            _ => return None,
        })
    }

    /// The lowercase code character for this colour.
    pub const fn code(self) -> char {
        match self {
            Colour::Black => '0',
            Colour::DarkBlue => '1',
            Colour::DarkGreen => '2',
            Colour::DarkAqua => '3',
            Colour::DarkRed => '4',
            Colour::DarkPurple => '5',
            Colour::Gold => '6',
            Colour::Gray => '7',
            Colour::DarkGray => '8',
            Colour::Blue => '9',
            Colour::Green => 'a',
            Colour::Aqua => 'b',
            Colour::Red => 'c',
            Colour::LightPurple => 'd',
            Colour::Yellow => 'e',
            Colour::White => 'f',
            Colour::Reset => 'r',
        }
    }

    /// Wire name (`dark_blue`, `gold`, ... `reset`).
    pub const fn as_str(self) -> &'static str {
        match self {
            Colour::Black => "black",
            Colour::DarkBlue => "dark_blue",
            Colour::DarkGreen => "dark_green",
            Colour::DarkAqua => "dark_aqua",
            Colour::DarkRed => "dark_red",
            Colour::DarkPurple => "dark_purple",
            Colour::Gold => "gold",
            Colour::Gray => "gray",
            Colour::DarkGray => "dark_gray",
            Colour::Blue => "blue",
            Colour::Green => "green",
            Colour::Aqua => "aqua",
            Colour::Red => "red",
            Colour::LightPurple => "light_purple",
            Colour::Yellow => "yellow",
            Colour::White => "white",
            Colour::Reset => "reset",
        }
    }

    /// Parse a wire name or a bare code character (`"red"`, `"c"`).
    pub fn from_wire(value: &str) -> Option<Self> {
        let lower = value.trim().to_ascii_lowercase();
        let mut chars = lower.chars();
        if let (Some(c), None) = (chars.next(), chars.next()) {
            if let Some(colour) = Colour::from_code(c) {
                return Some(colour);
            }
        }
        Colour::ALL
            .iter()
            .copied()
            .chain(std::iter::once(Colour::Reset))
            .find(|colour| colour.as_str() == lower)
    }

    /// `0xAARRGGBB` used by the HUD bridge; `Reset` maps to white.
    pub const fn argb(self) -> u32 {
        match self {
            Colour::Black => 0xFF00_0000,
            Colour::DarkBlue => 0xFF00_00AA,
            Colour::DarkGreen => 0xFF00_AA00,
            Colour::DarkAqua => 0xFF00_AA_AA,
            Colour::DarkRed => 0xFFAA_00_00,
            Colour::DarkPurple => 0xFFAA_00_AA,
            Colour::Gold => 0xFFFF_AA00,
            Colour::Gray => 0xFFAA_AA_AA,
            Colour::DarkGray => 0xFF55_5555,
            Colour::Blue => 0xFF55_55FF,
            Colour::Green => 0xFF55_FF55,
            Colour::Aqua => 0xFF55_FFFF,
            Colour::Red => 0xFFFF_5555,
            Colour::LightPurple => 0xFFFF_55FF,
            Colour::Yellow => 0xFFFF_FF55,
            Colour::White | Colour::Reset => 0xFFFF_FFFF,
        }
    }
}

impl Default for Colour {
    fn default() -> Self {
        Colour::Reset
    }
}

/// Bold/italic/underline/strikethrough/obfuscated flags.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Formatting {
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub strikethrough: bool,
    pub obfuscated: bool,
}

impl Formatting {
    /// True when no flag is set.
    pub const fn is_plain(self) -> bool {
        !(self.bold || self.italic || self.underline || self.strikethrough || self.obfuscated)
    }

    fn apply(&mut self, c: char) {
        match c.to_ascii_lowercase() {
            'k' => self.obfuscated = true,
            'l' => self.bold = true,
            'm' => self.strikethrough = true,
            'n' => self.underline = true,
            'o' => self.italic = true,
            _ => {}
        }
    }
}

/// Colour plus formatting active at some point in a string.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct TextStyle {
    pub colour: Option<Colour>,
    pub formatting: Formatting,
}

/// One contiguous run of text sharing a [`TextStyle`].
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct StyledRun {
    pub text: String,
    pub style: TextStyle,
}

/// True when the character can follow `&` as a legacy formatting/colour code.
pub fn is_legacy_code(c: char) -> bool {
    matches!(c, '0'..='9' | 'a'..='f' | 'A'..='F' | 'k'..='o' | 'K'..='O' | 'r' | 'R')
}

/// Strip `§x` and valid `&x`, replace control characters with spaces, and trim.
///
/// Case and interior whitespace are preserved; use [`clean_line`] to collapse runs.
pub fn strip_colour_codes(text: &str) -> String {
    let mut out = String::with_capacity(text.len().min(MAX_RENDER_CHARS * 4));
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '§' {
            chars.next();
            continue;
        }
        if c == '&' {
            if let Some(&next) = chars.peek() {
                if is_legacy_code(next) {
                    chars.next();
                    continue;
                }
            }
        }
        out.push(if c.is_control() { ' ' } else { c });
    }
    out.trim().to_string()
}

/// Strip colour codes, collapse whitespace runs to one space, and trim.
pub fn clean_line(text: &str) -> String {
    strip_colour_codes(text).split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Case-insensitive lookup key: cleaned and lowercased. Empty when nothing is left.
pub fn normalize_key(text: &str) -> String {
    clean_line(text).to_lowercase()
}

/// Cap a string to `max` characters without splitting UTF-8.
pub fn cap_chars(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        text.to_string()
    } else {
        text.chars().take(max).collect()
    }
}

/// Character count of the visible text (colour codes removed).
pub fn visible_width(text: &str) -> usize {
    strip_colour_codes(text).chars().count()
}

/// Plain text plus the colour active at each character position.
///
/// The vector is indexed by character position, so `plain.chars().count() == colours.len()`
/// always holds. Colour codes themselves never appear in `plain`. Truncation happens before
/// scanning and is capped at [`MAX_RENDER_CHARS`].
pub fn render(text: &str) -> (String, Vec<Option<Colour>>) {
    let mut plain = String::with_capacity(text.len().min(MAX_RENDER_CHARS * 4));
    let mut colours = Vec::with_capacity(plain.capacity());
    let mut current: Option<Colour> = None;
    let mut formatting = Formatting::default();
    let mut chars = text.chars().peekable();
    let mut emitted = 0usize;
    while let Some(c) = chars.next() {
        if emitted >= MAX_RENDER_CHARS {
            break;
        }
        let code = if c == '§' {
            chars.next()
        } else if c == '&' {
            match chars.peek() {
                Some(&next) if is_legacy_code(next) => chars.next(),
                _ => None,
            }
        } else {
            None
        };
        if let Some(code) = code {
            match Colour::from_code(code) {
                Some(Colour::Reset) => {
                    current = None;
                    formatting = Formatting::default();
                }
                Some(colour) => current = Some(colour),
                None => formatting.apply(code),
            }
            continue;
        }
        plain.push(if c.is_control() { ' ' } else { c });
        colours.push(current);
        emitted += 1;
    }
    (plain, colours)
}

/// Render into styled runs (bounded at [`MAX_STYLED_RUNS`] runs, empty runs skipped).
pub fn styled_runs(text: &str) -> Vec<StyledRun> {
    let mut runs: Vec<StyledRun> = Vec::new();
    let mut current: Option<Colour> = None;
    let mut formatting = Formatting::default();
    let mut chars = text.chars().peekable();
    let mut scanned = 0usize;
    while let Some(c) = chars.next() {
        if scanned >= MAX_RENDER_CHARS {
            break;
        }
        scanned += 1;
        let code = if c == '§' {
            chars.next()
        } else if c == '&' {
            match chars.peek() {
                Some(&next) if is_legacy_code(next) => chars.next(),
                _ => None,
            }
        } else {
            None
        };
        if let Some(code) = code {
            match Colour::from_code(code) {
                Some(Colour::Reset) => {
                    current = None;
                    formatting = Formatting::default();
                }
                Some(colour) => current = Some(colour),
                None => formatting.apply(code),
            }
            continue;
        }
        let style = TextStyle { colour: current, formatting };
        if let Some(run) = runs.last_mut() {
            if run.style == style {
                run.text.push(c);
                continue;
            }
        }
        if runs.len() >= MAX_STYLED_RUNS {
            if let Some(run) = runs.last_mut() {
                run.text.push(c);
            }
        } else {
            runs.push(StyledRun {
                text: c.to_string(),
                style,
            });
        }
    }
    runs.retain(|run| !run.text.is_empty());
    runs
}

/// First explicit colour code in a string (skips formatting codes).
pub fn first_colour(text: &str) -> Option<Colour> {
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '§' {
            if let Some(code) = chars.next() {
                if let Some(colour) = Colour::from_code(code) {
                    if colour != Colour::Reset {
                        return Some(colour);
                    }
                }
            }
        } else if c == '&' {
            match chars.peek() {
                Some(&next) if is_legacy_code(next) => {
                    chars.next();
                    if let Some(colour) = Colour::from_code(next) {
                        if colour != Colour::Reset {
                            return Some(colour);
                        }
                    }
                }
                _ => {}
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strip_handles_section_and_ampersand_forms() {
        assert_eq!(strip_colour_codes("§bFrost§r §7| §fNotch"), "Frost | Notch");
        assert_eq!(strip_colour_codes("&aGreen &lBold&r"), "Green Bold");
        assert_eq!(strip_colour_codes("A\u{0007}B"), "A B");
        assert_eq!(strip_colour_codes("AT&T keeps &x"), "AT&T keeps &x");
        assert_eq!(clean_line("  §6§l  AstralMC   §r "), "AstralMC");
        assert_eq!(visible_width("§6§lAstralMC§r"), 8);
    }

    #[test]
    fn colour_codes_round_trip() {
        assert_eq!(Colour::from_code('c'), Some(Colour::Red));
        assert_eq!(Colour::from_code('R'), Some(Colour::Reset));
        assert_eq!(Colour::from_code('l'), None);
        assert_eq!(Colour::Red.code(), 'c');
        assert_eq!(Colour::from_wire("dark_blue"), Some(Colour::DarkBlue));
        assert_eq!(Colour::from_wire("e"), Some(Colour::Yellow));
        assert_eq!(Colour::from_wire("nonsense"), None);
        assert_eq!(Colour::Aqua.argb(), 0xFF55_FFFF);
        assert_eq!(first_colour("§7[§cMVP§7] §fNotch"), Some(Colour::Gray));
        assert_eq!(first_colour("&6Gold"), Some(Colour::Gold));
        assert_eq!(first_colour("no codes"), None);
    }

    #[test]
    fn render_keeps_colour_per_character() {
        let (plain, colours) = render("§bFrost§r §fNotch");
        assert_eq!(plain, "Frost Notch");
        assert_eq!(plain.chars().count(), colours.len());
        assert_eq!(colours[0], Some(Colour::Aqua));
        assert_eq!(colours[4], Some(Colour::Aqua));
        assert_eq!(colours[5], None);
        assert_eq!(colours[6], Some(Colour::White));
        assert_eq!(colours[10], Some(Colour::White));
    }

    #[test]
    fn render_truncates_long_input_and_handles_control() {
        let long = "a".repeat(MAX_RENDER_CHARS + 64);
        let (plain, colours) = render(&long);
        assert_eq!(plain.chars().count(), MAX_RENDER_CHARS);
        assert_eq!(colours.len(), MAX_RENDER_CHARS);
        let (plain, _) = render("A\tB");
        assert_eq!(plain, "A B");
    }

    #[test]
    fn styled_runs_group_and_bound() {
        let runs = styled_runs("§cRed§r plain §aGreen");
        assert_eq!(runs.len(), 3);
        assert_eq!(runs[0].text, "Red");
        assert_eq!(runs[0].style.colour, Some(Colour::Red));
        assert_eq!(runs[1].text, " plain ");
        assert_eq!(runs[1].style.colour, None);
        assert_eq!(runs[2].style.colour, Some(Colour::Green));

        let bold = styled_runs("§lBold");
        assert!(bold[0].style.formatting.bold);

        let mut noisy = String::new();
        for i in 0..(MAX_STYLED_RUNS * 2) {
            noisy.push_str(&format!("§{}x", char::from(b'a' + (i % 6) as u8)));
        }
        assert!(styled_runs(&noisy).len() <= MAX_STYLED_RUNS);
    }
}
