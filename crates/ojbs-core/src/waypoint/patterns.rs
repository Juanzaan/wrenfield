//! Runtime loading of `waypoint-patterns.json` and chat-coordinate matching.
//!
//! The file is a flat map `pattern name -> Java regex`, two entries in the shipped file:
//!
//! ```json
//! {
//!   "coordinates": "(?:X: ?)?(?<x>(?:-|)[0-9.]+),? (?:Y: ?)?(?<y>(?:-|)[0-9.]+),? (?:Z: ?)?(?<z>(?:-|)[0-9.]+)",
//!   "hcf": "\\[(?<x>(?:-|)[0-9.]*), (?<y>(?:-|)[0-9.]*), (?<z>(?:-|)[0-9.]*)]"
//! }
//! ```
//!
//! Both name their groups `x`/`y`/`z`, which [`PatternSet`] resolves to capture indices at
//! load time. Lunar compiles them with `CASE_INSENSITIVE`; this engine has no inline flags,
//! so matching tries the line as written, upper-cased and lower-cased and keeps the first
//! hit per pattern/location (an ASCII approximation of case folding).
//!
//! A matched line becomes a [`WaypointCandidate`] carrying a clickable
//! `/lc_waypoint_chat [x, y, z]` command, the same command Lunar attaches to the chat text.

use std::fs;
use std::path::Path;

use crate::chat_patterns::{PatternError, PatternSet};
use crate::waypoints::Location;

/// The two patterns Lunar ships, as the fallback when `waypoint-patterns.json` is absent.
pub const DEFAULT_PATTERNS_JSON: &str = r#"{
  "coordinates": "(?:X: ?)?(?<x>(?:-|)[0-9.]+),? (?:Y: ?)?(?<y>(?:-|)[0-9.]+),? (?:Z: ?)?(?<z>(?:-|)[0-9.]+)",
  "hcf": "\\[(?<x>(?:-|)[0-9.]*), (?<y>(?:-|)[0-9.]*), (?<z>(?:-|)[0-9.]*)]"
}"#;

/// The chat click command Lunar runs.
pub const CHAT_COMMAND: &str = "/lc_waypoint_chat";
/// Most patterns accepted from one file.
pub const MAX_CHAT_PATTERNS: usize = 64;
/// Most candidates returned for one chat line.
pub const MAX_CANDIDATES: usize = 64;

/// A coordinate triple found in chat.
#[derive(Debug, Clone, PartialEq)]
pub struct WaypointCandidate {
    /// Which pattern matched (`coordinates`, `hcf`, …).
    pub pattern: String,
    pub location: Location,
    /// The matched text, exactly as it appears in the line.
    pub matched: String,
    /// `/lc_waypoint_chat [x, y, z]`, ready to attach as the click action.
    pub click_command: String,
}

/// Loaded waypoint patterns, one [`PatternSet`] per named entry so a hit names its pattern.
#[derive(Debug, Clone, Default)]
pub struct WaypointChatPatterns {
    entries: Vec<(String, PatternSet)>,
}

impl WaypointChatPatterns {
    /// The two shipped patterns.
    pub fn defaults() -> Self {
        Self::from_json(DEFAULT_PATTERNS_JSON)
            .expect("the shipped waypoint patterns are valid")
    }

    pub fn from_json(text: &str) -> Result<Self, PatternError> {
        let text = text.strip_prefix('\u{feff}').unwrap_or(text);
        let root: serde_json::Value = serde_json::from_str(text)?;
        let serde_json::Value::Object(map) = root else {
            return Err(PatternError::Json(serde_json::Error::io(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "waypoint-patterns.json must be an object of name -> regex",
            ))));
        };
        if map.len() > MAX_CHAT_PATTERNS {
            return Err(PatternError::TooManyPatterns {
                count: map.len(),
                max: MAX_CHAT_PATTERNS,
            });
        }
        let mut entries = Vec::with_capacity(map.len());
        for (name, value) in map {
            let Some(regex) = value.as_str() else {
                // A non-string value is not a pattern; skip it like an unknown field.
                continue;
            };
            // Build a one-entry flat map so `PatternSet` resolves the x/y/z groups for us.
            let wrapped = format!(r#"{{"wp":{}}}"#, serde_json::to_string(regex)?);
            let set = PatternSet::from_json(&wrapped)?;
            entries.push((name, set));
        }
        Ok(Self { entries })
    }

    /// Load `waypoint-patterns.json`.
    pub fn load(path: impl AsRef<Path>) -> Result<Self, PatternError> {
        let text = fs::read_to_string(path)?;
        Self::from_json(&text)
    }

    /// Load the file, falling back to the shipped patterns when it is missing or malformed.
    pub fn load_or_default(path: impl AsRef<Path>) -> Self {
        Self::load(path).unwrap_or_else(|_| Self::defaults())
    }

    pub fn pattern_names(&self) -> Vec<&str> {
        self.entries.iter().map(|(name, _)| name.as_str()).collect()
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Every coordinate triple the line contains, in pattern order.
    pub fn match_line(&self, line: &str) -> Vec<WaypointCandidate> {
        let mut out: Vec<WaypointCandidate> = Vec::new();
        let upper = line.to_ascii_uppercase();
        let lower = line.to_ascii_lowercase();
        let mut variants: Vec<&str> = vec![line];
        if upper != line {
            variants.push(&upper);
        }
        if lower != line && lower != upper {
            variants.push(&lower);
        }
        'patterns: for (name, set) in &self.entries {
            for variant in &variants {
                for hit in set.matches(variant) {
                    let location = match parse_triple(&hit.whole) {
                        Some(location) => location,
                        None => match hit.coords {
                            Some([x, y, z]) => Location::new(x as f64, y as f64, z as f64),
                            None => continue,
                        },
                    };
                    let duplicate = out.iter().any(|existing| {
                        existing.pattern == *name && existing.location == location
                    });
                    if duplicate {
                        continue;
                    }
                    out.push(WaypointCandidate {
                        pattern: name.clone(),
                        click_command: click_command(&location),
                        matched: hit.whole,
                        location,
                    });
                    if out.len() >= MAX_CANDIDATES {
                        break 'patterns;
                    }
                }
            }
        }
        out
    }

    /// The first coordinate triple in the line.
    pub fn first_match(&self, line: &str) -> Option<WaypointCandidate> {
        self.match_line(line).into_iter().next()
    }
}

/// `/lc_waypoint_chat [x, y, z]`.
pub fn click_command(location: &Location) -> String {
    format!(
        "{CHAT_COMMAND} [{}, {}, {}]",
        format_coord(location.x),
        format_coord(location.y),
        format_coord(location.z)
    )
}

/// `100`, `-50.7`, `0.25`: whole numbers without a trailing `.0`.
pub fn format_coord(value: f64) -> String {
    if value.fract() == 0.0 && value.abs() < 1e15 {
        format!("{}", value as i64)
    } else {
        format!("{value}")
    }
}

/// Parse the first three numbers out of a matched string (`X: 1, Y: 2, Z: 3`, `[1, 2, 3]`).
///
/// Numbers are `-?[0-9.]+` runs, the same character set the Lunar patterns accept; a run that
/// is not a valid float is skipped.
pub fn parse_triple(text: &str) -> Option<Location> {
    let mut numbers = Vec::new();
    let mut token = String::new();
    for ch in text.chars() {
        let part = ch.is_ascii_digit() || ch == '.' || (ch == '-' && token.is_empty());
        if part {
            token.push(ch);
        } else if !token.is_empty() {
            if let Some(value) = parse_number(&token) {
                numbers.push(value);
            }
            token.clear();
        }
        if numbers.len() == 3 {
            break;
        }
    }
    if !token.is_empty() && numbers.len() < 3 {
        if let Some(value) = parse_number(&token) {
            numbers.push(value);
        }
    }
    if numbers.len() == 3 {
        Some(Location::new(numbers[0], numbers[1], numbers[2]))
    } else {
        None
    }
}

fn parse_number(token: &str) -> Option<f64> {
    let trimmed = token.trim_end_matches('.');
    if trimmed.is_empty() || trimmed == "-" {
        return None;
    }
    trimmed.parse::<f64>().ok().filter(|v| v.is_finite())
}

/// Parse the arguments of `/lc_waypoint_chat`, mirroring Lunar's handler.
///
/// Bracket form `[1, 2, 3]` arrives as `["[1,", "2,", "3]"]`; the labelled form
/// `X: 1 Y: 2 Z: 3` is read at indices 1, 3 and 5. Malformed input is `None` (Lunar swallows
/// the exception).
pub fn parse_chat_command(args: &[&str]) -> Option<Location> {
    let first = *args.first()?;
    if first.contains('[') {
        let x = args.first()?.trim_matches(|c| c == '[' || c == ',');
        let y = args.get(1)?.trim_end_matches(',');
        let z = args.get(2)?.trim_end_matches(']');
        Some(Location::new(x.trim().parse().ok()?, y.trim().parse().ok()?, z.trim().parse().ok()?))
    } else {
        let x = args.get(1)?;
        let y = args.get(3)?;
        let z = args.get(5)?;
        Some(Location::new(x.parse().ok()?, y.parse().ok()?, z.parse().ok()?))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::waypoints::new_id;

    #[test]
    fn ships_the_two_lunar_patterns() {
        let patterns = WaypointChatPatterns::defaults();
        assert_eq!(patterns.pattern_names(), vec!["coordinates", "hcf"]);
    }

    #[test]
    fn coordinates_pattern_matches_labeled_bare_and_decimal_triples() {
        let patterns = WaypointChatPatterns::defaults();
        for line in [
            "X: 100, Y: 64, Z: -200",
            "100, 64, -200",
            "X: 1 Y: 2 Z: 3",
            "base at -50.7, 69.0, 200.7",
            "x: 1, y: 2, z: 3", // case-insensitive
        ] {
            let hit = patterns
                .first_match(line)
                .unwrap_or_else(|| panic!("no match in {line:?}"));
            assert_eq!(hit.pattern, "coordinates", "line {line:?}");
        }
        let hit = patterns.first_match("X: 100, Y: 64, Z: -200").unwrap();
        assert_eq!(hit.location, Location::new(100.0, 64.0, -200.0));
        let decimal = patterns.first_match("base at -50.7, 69.0, 200.7").unwrap();
        assert_eq!(decimal.location, Location::new(-50.7, 69.0, 200.7));
        assert_eq!(decimal.click_command, "/lc_waypoint_chat [-50.7, 69, 200.7]");
    }

    #[test]
    fn hcf_pattern_matches_bracket_triples() {
        let patterns = WaypointChatPatterns::defaults();
        // The bare `coordinates` pattern also matches inside brackets, so look the hcf hit
        // up by name instead of taking the first candidate.
        let candidates = patterns.match_line("go [100, 64, -200] now");
        let hcf = candidates
            .iter()
            .find(|c| c.pattern == "hcf")
            .expect("hcf pattern matched");
        assert_eq!(hcf.location, Location::new(100.0, 64.0, -200.0));
        let negative = patterns
            .match_line("[-1, -2, -3]")
            .into_iter()
            .find(|c| c.pattern == "hcf")
            .unwrap();
        assert_eq!(negative.location, Location::new(-1.0, -2.0, -3.0));
        // The regex accepts empty numbers; a candidate needs three real ones.
        assert!(patterns.first_match("[]").is_none());
        assert!(patterns.first_match("nothing to see").is_none());
        assert!(patterns.first_match("only 1, 2").is_none());
    }

    #[test]
    fn click_commands_and_chat_command_parsing() {
        assert_eq!(
            click_command(&Location::new(10.0, 64.5, -3.0)),
            "/lc_waypoint_chat [10, 64.5, -3]"
        );
        // Bracket form: args are ["[1,", "2,", "3]"].
        assert_eq!(
            parse_chat_command(&["[1,", "2,", "3]"]),
            Some(Location::new(1.0, 2.0, 3.0))
        );
        assert_eq!(
            parse_chat_command(&["[1.5,", "-2,", "3.25]"]),
            Some(Location::new(1.5, -2.0, 3.25))
        );
        // Labelled form reads indices 1, 3, 5.
        assert_eq!(
            parse_chat_command(&["X:", "1", "Y:", "2", "Z:", "3"]),
            Some(Location::new(1.0, 2.0, 3.0))
        );
        assert_eq!(parse_chat_command(&[]), None);
        assert_eq!(parse_chat_command(&["[1,", "2,"]), None);
        assert_eq!(parse_chat_command(&["[a,", "2,", "3]"]), None);
        assert_eq!(parse_chat_command(&["X:", "no"]), None);
    }

    #[test]
    fn runtime_load_from_file_and_fallback() {
        let dir = std::env::temp_dir().join(format!("ojbs-waypoint-patterns-{}", new_id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("waypoint-patterns.json");
        std::fs::write(
            &path,
            r#"{"custom":"pos (?<x>-?[0-9]+) (?<y>-?[0-9]+) (?<z>-?[0-9]+)",
                "ignored": 7}"#,
        )
        .unwrap();
        let patterns = WaypointChatPatterns::load(&path).unwrap();
        assert_eq!(patterns.pattern_names(), vec!["custom"]);
        let hit = patterns.first_match("pos 4 5 6").unwrap();
        assert_eq!(hit.pattern, "custom");
        assert_eq!(hit.location, Location::new(4.0, 5.0, 6.0));

        // Missing or malformed file -> shipped patterns.
        assert_eq!(
            WaypointChatPatterns::load_or_default(dir.join("missing.json")).pattern_names(),
            vec!["coordinates", "hcf"]
        );
        std::fs::write(&path, "{ not json").unwrap();
        assert_eq!(
            WaypointChatPatterns::load_or_default(&path).pattern_names(),
            vec!["coordinates", "hcf"]
        );
        // Not an object -> error.
        assert!(WaypointChatPatterns::from_json("[1,2,3]").is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn parse_triple_is_bounded() {
        assert_eq!(parse_triple("1, 2, 3, 4"), Some(Location::new(1.0, 2.0, 3.0)));
        assert_eq!(parse_triple("no numbers"), None);
        assert_eq!(parse_triple("-"), None);
        assert_eq!(parse_triple("."), None);
        // A junk run is skipped, so only two numbers remain -> no triple.
        assert_eq!(parse_triple("1.2.3 4 5"), None);
        assert_eq!(parse_triple("1.2.3 4 5 6"), Some(Location::new(4.0, 5.0, 6.0)));
    }
}
