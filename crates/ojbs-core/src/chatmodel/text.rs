//! Formatted chat text: legacy section-sign codes into styled runs.
//!
//! This is the thin chat-facing wrapper over the core colour parser in
//! [`crate::serverdata::colour`]:
//!
//! - [`plain_text`] strips `§x` and valid `&x` codes and caps the line at
//!   [`MAX_MESSAGE_CHARS`].
//! - [`parse_segments`] returns the bounded [`StyledRun`] list - colour plus
//!   bold/italic/underline/strikethrough/obfuscated per run - capped at [`MAX_SEGMENTS`].
//!
//! The core parser bounds itself at its own `MAX_RENDER_CHARS` (256) and
//! `MAX_STYLED_RUNS` (64), so `segments` covers at most that prefix of a long line while
//! `plain_text` keeps the whole capped line. A hostile line of ten thousand codes costs
//! the same as a short one: the parser stops at its cap.

use crate::chatmodel::{MAX_MESSAGE_CHARS, MAX_SEGMENTS};
use crate::serverdata::colour::{cap_chars, strip_colour_codes, styled_runs, StyledRun};

/// Plain visible text: colour codes removed, control characters turned into spaces,
/// capped at [`MAX_MESSAGE_CHARS`].
pub fn plain_text(text: &str) -> String {
    strip_colour_codes(&cap_chars(text, MAX_MESSAGE_CHARS))
}

/// Styled runs for a chat line: colour and formatting per contiguous run, capped at
/// [`MAX_SEGMENTS`].
pub fn parse_segments(text: &str) -> Vec<StyledRun> {
    let mut runs = styled_runs(&cap_chars(text, MAX_MESSAGE_CHARS));
    runs.truncate(MAX_SEGMENTS);
    runs
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::serverdata::colour::Colour;

    #[test]
    fn parses_colour_and_formatting_runs() {
        let runs = parse_segments("§cRed §lBold§r plain");
        assert_eq!(runs.len(), 3);
        assert_eq!(runs[0].text, "Red ");
        assert_eq!(runs[0].style.colour, Some(Colour::Red));
        assert!(!runs[0].style.formatting.bold);
        assert_eq!(runs[1].text, "Bold");
        assert_eq!(runs[1].style.colour, Some(Colour::Red));
        assert!(runs[1].style.formatting.bold);
        assert_eq!(runs[2].text, " plain");
        assert_eq!(runs[2].style.colour, None);
        assert!(!runs[2].style.formatting.bold);
    }

    #[test]
    fn plain_text_strips_both_forms() {
        assert_eq!(plain_text("§bFrost§r §7| §fNotch"), "Frost | Notch");
        assert_eq!(plain_text("&aGreen &lBold&r"), "Green Bold");
        assert_eq!(plain_text("AT&T keeps &x"), "AT&T keeps &x");
    }

    #[test]
    fn malformed_codes_do_not_panic_or_leak() {
        // A trailing section sign consumes nothing and emits nothing.
        assert_eq!(plain_text("tail§"), "tail");
        // Unknown code characters are consumed by the parser, not shown.
        assert_eq!(plain_text("a§zb"), "ab");
        // Control characters become spaces.
        assert_eq!(plain_text("A\u{0007}B\tC"), "A B C");
        // A code with no printable text after it produces no run.
        assert!(parse_segments("§c§l").is_empty());
    }

    #[test]
    fn unicode_survives_code_stripping() {
        let runs = parse_segments("§6héllo §l世界");
        assert_eq!(runs[0].text, "héllo ");
        assert_eq!(runs[1].text, "世界");
        assert_eq!(plain_text("§6héllo 世界"), "héllo 世界");
    }

    #[test]
    fn long_input_is_bounded() {
        let mut noisy = String::new();
        for i in 0..5000 {
            noisy.push_str(&format!("§{}x", char::from(b'a' + (i % 6) as u8)));
        }
        let runs = parse_segments(&noisy);
        assert!(runs.len() <= MAX_SEGMENTS);
        let plain = plain_text(&"§c".repeat(4000));
        assert!(plain.is_empty());
        let long = "y".repeat(MAX_MESSAGE_CHARS * 2);
        assert_eq!(plain_text(&long).chars().count(), MAX_MESSAGE_CHARS);
    }
}
