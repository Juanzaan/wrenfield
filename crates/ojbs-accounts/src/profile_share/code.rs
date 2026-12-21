//! LCPS share-code parsing (`research/147` §1.2).
//!
//! Lunar's only code consumer is `vvvciorukvbcdh`, which compiles
//!
//! ```text
//! (?<![A-Za-z0-9])LCPS-[A-Za-z]{12}(?![A-Za-z0-9])
//! ```
//!
//! with `CASE_INSENSITIVE` and then uppercases the match. The code is an
//! opaque server-generated secret: nothing in the client mints one. This module
//! is therefore a parser only - exact-form [`ShareCode::parse`] for an input
//! field, and [`ShareCode::find`] for pulling a code out of arbitrary text such
//! as a chat line or URL, honouring the alphanumeric boundary rule.

use std::fmt;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// Fixed prefix of every share code.
pub const SHARE_CODE_PREFIX: &str = "LCPS-";
/// Number of ASCII letters after the prefix.
pub const SHARE_CODE_LETTERS: usize = 12;
/// Length of a complete code (`LCPS-` plus twelve letters).
pub const SHARE_CODE_LEN: usize = SHARE_CODE_PREFIX.len() + SHARE_CODE_LETTERS;
/// What the UI shows while the field is empty (`en_US.json:8124`).
pub const SHARE_CODE_PLACEHOLDER: &str = "LCPS-ABCDEFGHIJKL";

/// A validated share code, always stored in canonical uppercase form.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ShareCode(String);

impl ShareCode {
    /// Parses one complete code. Surrounding whitespace is trimmed; the prefix
    /// and letters are accepted in either case and normalised to uppercase.
    /// Anything else - digits, a missing letter, a longer run - is `None`.
    pub fn parse(text: &str) -> Option<Self> {
        let trimmed = text.trim();
        if trimmed.len() != SHARE_CODE_LEN {
            return None;
        }
        let bytes = trimmed.as_bytes();
        if !bytes[..SHARE_CODE_PREFIX.len()].eq_ignore_ascii_case(SHARE_CODE_PREFIX.as_bytes()) {
            return None;
        }
        if !bytes[SHARE_CODE_PREFIX.len()..].iter().all(u8::is_ascii_alphabetic) {
            return None;
        }
        Some(Self(trimmed.to_ascii_uppercase()))
    }

    /// Finds the first code in arbitrary text, with the client's boundary rule:
    /// the code may not be preceded or followed by an ASCII alphanumeric.
    /// Non-ASCII neighbours are fine (the regex classes are ASCII-only).
    pub fn find(text: &str) -> Option<Self> {
        let bytes = text.as_bytes();
        let prefix = SHARE_CODE_PREFIX.as_bytes();
        if bytes.len() < SHARE_CODE_LEN {
            return None;
        }
        let last_start = bytes.len() - SHARE_CODE_LEN;
        for start in 0..=last_start {
            if !bytes[start..start + prefix.len()].eq_ignore_ascii_case(prefix) {
                continue;
            }
            let before = start.checked_sub(1).map(|i| bytes[i]);
            if before.is_some_and(|b| b.is_ascii_alphanumeric()) {
                continue;
            }
            let letters = &bytes[start + prefix.len()..start + SHARE_CODE_LEN];
            if !letters.iter().all(u8::is_ascii_alphabetic) {
                continue;
            }
            let after = bytes.get(start + SHARE_CODE_LEN);
            if after.is_some_and(|b| b.is_ascii_alphanumeric()) {
                continue;
            }
            // Every byte of the match is ASCII, so this slice is a char boundary.
            return Self::parse(&text[start..start + SHARE_CODE_LEN]);
        }
        None
    }

    /// The canonical uppercase text.
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Consumes the code and returns the canonical string.
    pub fn into_string(self) -> String {
        self.0
    }
}

impl fmt::Display for ShareCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl Serialize for ShareCode {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.0)
    }
}

impl<'de> Deserialize<'de> for ShareCode {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        Self::parse(&text).ok_or_else(|| {
            serde::de::Error::custom("not an LCPS share code (LCPS- plus 12 letters)")
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_exact_codes_in_either_case() {
        assert_eq!(ShareCode::parse("LCPS-ABCDEFGHIJKL").unwrap().as_str(), "LCPS-ABCDEFGHIJKL");
        assert_eq!(ShareCode::parse("lcps-abcdefghijkl").unwrap().as_str(), "LCPS-ABCDEFGHIJKL");
        assert_eq!(ShareCode::parse("  LcPs-AbCdEfGhIjKl\t").unwrap().as_str(), "LCPS-ABCDEFGHIJKL");
        assert_eq!(SHARE_CODE_PLACEHOLDER.len(), SHARE_CODE_LEN);
        assert_eq!(ShareCode::parse(SHARE_CODE_PLACEHOLDER).unwrap().as_str(), SHARE_CODE_PLACEHOLDER);
    }

    #[test]
    fn rejects_malformed_codes() {
        for bad in [
            "",
            "LCPS-",
            "LCPS-ABCDEFGHIJK",     // 11 letters
            "LCPS-ABCDEFGHIJKLM",   // 13 letters
            "LCPS-ABCDEFGHIJK1",    // digit
            "LCPS-ABCDEFGHIJK_",    // underscore
            "XCPS-ABCDEFGHIJKL",    // wrong prefix
            "LCPSABCDEFGHIJKL",     // missing dash
            "LCPS-ABCDEFGHIJKL extra",
            "LCPS-ÄBCDEFGHIJKL",    // non-ASCII letter
        ] {
            assert!(ShareCode::parse(bad).is_none(), "{bad:?}");
        }
    }

    #[test]
    fn finds_codes_inside_text_with_the_boundary_rule() {
        assert_eq!(
            ShareCode::find("join LCPS-ABCDEFGHIJKL now").unwrap().as_str(),
            "LCPS-ABCDEFGHIJKL"
        );
        assert_eq!(
            ShareCode::find("https://x/profile?code=lcps-abcdefghijkl").unwrap().as_str(),
            "LCPS-ABCDEFGHIJKL"
        );
        // Punctuation and non-ASCII neighbours are boundaries.
        assert!(ShareCode::find("(LCPS-ABCDEFGHIJKL)").is_some());
        assert!(ShareCode::find("éLCPS-ABCDEFGHIJKLé").is_some());
        // An ASCII alphanumeric neighbour is not.
        assert!(ShareCode::find("xLCPS-ABCDEFGHIJKL").is_none());
        assert!(ShareCode::find("LCPS-ABCDEFGHIJKLx").is_none());
        assert!(ShareCode::find("LCPS-ABCDEFGHIJK1").is_none());
        assert!(ShareCode::find("no code here").is_none());
        // The first complete code wins.
        assert_eq!(
            ShareCode::find("LCPS-ABCDEFGHIJKL and LCPS-MNOPQRSTUVWX").unwrap().as_str(),
            "LCPS-ABCDEFGHIJKL"
        );
        // A rejected candidate does not hide a later one.
        assert_eq!(
            ShareCode::find("LCPS-ABCDEFGHIJK1 then LCPS-MNOPQRSTUVWX").unwrap().as_str(),
            "LCPS-MNOPQRSTUVWX"
        );
    }

    #[test]
    fn serde_round_trips_and_validates() {
        let code = ShareCode::parse("lcps-abcdefghijkl").unwrap();
        let text = serde_json::to_string(&code).unwrap();
        assert_eq!(text, "\"LCPS-ABCDEFGHIJKL\"");
        assert_eq!(serde_json::from_str::<ShareCode>(&text).unwrap(), code);
        assert!(serde_json::from_str::<ShareCode>("\"LCPS-NOPE\"").is_err());
    }

    #[test]
    fn multibyte_text_never_panics() {
        for text in ["€", "€LCPS-", "LCPS-ABCDEFGHIJ€", &"€".repeat(80)] {
            let _ = ShareCode::find(text);
        }
    }
}
