//! Per-mode extractors over the parsed sidebar and tab list.
//!
//! One shared vocabulary ([`parse_number`], [`parse_int`], [`parse_duration`],
//! [`split_names`]) and one payload per mode. [`Extracted::extract`] fills only the
//! matching mode's slot (plus the always-on [`GenericData`]), so a caller can render
//! `match mode { ... }` without re-parsing anything.
//!
//! Every extractor is fail-closed: an unparseable value stays `None`, an absent label
//! stays `None`, lists are capped at [`MAX_TEAMMATES`] and timers at [`MAX_TIMERS`].
//! Nothing is inferred from a line the server did not send.

pub mod bedwars;
pub mod duels;
pub mod generic;
pub mod hcf;
pub mod practice;
pub mod prison;
pub mod skyblock;
pub mod uhc;

pub use bedwars::BedwarsData;
pub use duels::DuelsData;
pub use generic::GenericData;
pub use hcf::HcfData;
pub use practice::PracticeData;
pub use prison::PrisonData;
pub use skyblock::SkyblockData;
pub use uhc::UhcData;

use serde::{Deserialize, Serialize};

use crate::serverdata::colour::{cap_chars, clean_line};
use crate::serverdata::mode::Mode;
use crate::serverdata::sidebar::Sidebar;
use crate::serverdata::tablist::TabEntry;

/// Maximum timers one extractor keeps.
pub const MAX_TIMERS: usize = 16;
/// Maximum teammate names one extractor keeps.
pub const MAX_TEAMMATES: usize = 8;
/// Maximum characters kept from one stat value.
pub const MAX_STAT_VALUE_CHARS: usize = 64;
/// Largest timer accepted (seven days, in seconds).
pub const MAX_TIMER_SECONDS: u32 = 7 * 24 * 60 * 60;

/// A parsed countdown or elapsed duration.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Timer {
    /// Clamped to `0..=MAX_TIMER_SECONDS`.
    pub seconds: u32,
    /// Cleaned source text, capped at [`MAX_STAT_VALUE_CHARS`].
    pub text: String,
}

impl Timer {
    /// `h:mm:ss` for an hour or more, `m:ss` otherwise.
    pub fn format(&self) -> String {
        let seconds = self.seconds.min(MAX_TIMER_SECONDS);
        let (hours, minutes, secs) = (seconds / 3600, (seconds % 3600) / 60, seconds % 60);
        if hours > 0 {
            format!("{hours}:{minutes:02}:{secs:02}")
        } else {
            format!("{minutes}:{secs:02}")
        }
    }
}

/// Every per-mode payload; only the slot matching [`Mode`] is filled.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Extracted {
    pub hcf: Option<hcf::HcfData>,
    pub bedwars: Option<bedwars::BedwarsData>,
    pub skyblock: Option<skyblock::SkyblockData>,
    pub uhc: Option<uhc::UhcData>,
    pub duels: Option<duels::DuelsData>,
    pub practice: Option<practice::PracticeData>,
    pub prison: Option<prison::PrisonData>,
    /// Filled for every mode, including unknown ones.
    pub generic: generic::GenericData,
}

impl Extracted {
    /// Run the extractor selected by `mode`, plus the generic one.
    pub fn extract(mode: Mode, sidebar: &Sidebar, tab: &[TabEntry]) -> Self {
        let mut out = Self {
            generic: generic::extract(sidebar, tab),
            ..Self::default()
        };
        match mode {
            Mode::Hcf => out.hcf = Some(hcf::extract(sidebar, tab)),
            Mode::Bedwars => out.bedwars = Some(bedwars::extract(sidebar, tab)),
            Mode::Skyblock => out.skyblock = Some(skyblock::extract(sidebar, tab)),
            Mode::Uhc => out.uhc = Some(uhc::extract(sidebar, tab)),
            Mode::Duels => out.duels = Some(duels::extract(sidebar, tab)),
            Mode::Practice => out.practice = Some(practice::extract(sidebar, tab)),
            Mode::Prison => out.prison = Some(prison::extract(sidebar, tab)),
            Mode::KitPvp
            | Mode::Anarchy
            | Mode::Smp
            | Mode::Minigames
            | Mode::Skywars
            | Mode::Unknown => {}
        }
        out
    }
}

/// First numeric token in `text` (`12`, `$1,234.50`, `2.5x`, `12.5k`, `1.5/3.0` -> `1.5`).
///
/// A token keeps an optional sign, digits, one dot and comma separators; a trailing
/// `k`/`m`/`b` multiplies. Anything with leftover letters (`MAX`, `MVP`) is skipped.
pub fn parse_number(text: &str) -> Option<f64> {
    let cleaned = clean_line(text);
    for raw in cleaned.split_whitespace() {
        let token = raw.trim_matches(|c: char| {
            !(c.is_ascii_digit()
                || matches!(c, '.' | '-' | '+' | ',' | '$' | 'k' | 'K' | 'm' | 'M' | 'b' | 'B'))
        });
        if token.is_empty() {
            continue;
        }
        let mut body: String = token.chars().filter(|c| *c != ',' && *c != '$').collect();
        if let Some(index) = body.find('/') {
            body.truncate(index);
        }
        let multiplier = match body.chars().last() {
            Some('k' | 'K') => {
                body.pop();
                1_000.0
            }
            Some('m' | 'M') => {
                body.pop();
                1_000_000.0
            }
            Some('b' | 'B') => {
                body.pop();
                1_000_000_000.0
            }
            _ => 1.0,
        };
        if body.chars().any(|c| c.is_alphabetic()) {
            continue;
        }
        if let Ok(value) = body.parse::<f64>() {
            let value = value * multiplier;
            if value.is_finite() {
                return Some(value);
            }
        }
    }
    None
}

/// First number rounded to `i64`.
pub fn parse_int(text: &str) -> Option<i64> {
    let value = parse_number(text)?;
    Some(value.round().clamp(i64::MIN as f64, i64::MAX as f64) as i64)
}

/// First number rounded and clamped into `0..=max`.
pub fn parse_u32(text: &str, max: u32) -> Option<u32> {
    let value = parse_number(text)?;
    Some(value.round().clamp(0.0, max as f64) as u32)
}

/// First number clamped into `min..=max`; non-finite is rejected.
pub fn parse_f32(text: &str, min: f32, max: f32) -> Option<f32> {
    let value = parse_number(text)?;
    if !value.is_finite() {
        return None;
    }
    Some((value as f32).clamp(min, max))
}

/// Parse `h:mm:ss`, `m:ss`, unit groups (`1h 2m 3s`) or a bare number of seconds.
///
/// A line containing a colon that is not a valid 2-3 part clock is rejected rather than
/// summed as stray numbers. Result is rounded and clamped to `0..=MAX_TIMER_SECONDS`.
pub fn parse_duration(text: &str) -> Option<Timer> {
    let cleaned = clean_line(text);
    if cleaned.is_empty() {
        return None;
    }
    let lower = cleaned.to_ascii_lowercase();
    let has_colon = lower.contains(':');
    let mut seconds = 0.0f64;
    let mut found = false;

    // Clock form first: h:mm:ss / m:ss.
    for token in lower.split_whitespace() {
        let clock = token.trim_matches(|c: char| !c.is_ascii_digit() && c != ':');
        if !clock.contains(':') {
            continue;
        }
        let parts: Vec<&str> = clock.split(':').collect();
        if !(2..=3).contains(&parts.len())
            || parts.iter().any(|part| part.is_empty() || part.len() > 3 || !part.chars().all(|c| c.is_ascii_digit()))
        {
            continue;
        }
        let mut value = 0.0f64;
        let mut valid = true;
        for part in &parts {
            match part.parse::<f64>() {
                Ok(number) => value = value * 60.0 + number,
                Err(_) => {
                    valid = false;
                    break;
                }
            }
        }
        if valid {
            seconds += value;
            found = true;
            break;
        }
    }
    if found {
        return finish_timer(seconds, &cleaned);
    }
    if has_colon {
        return None;
    }

    // Unit groups: number followed by d/h/m/s words.
    let chars: Vec<char> = lower.chars().collect();
    let mut index = 0;
    while index < chars.len() {
        if !chars[index].is_ascii_digit() && chars[index] != '.' {
            index += 1;
            continue;
        }
        let start = index;
        while index < chars.len() && (chars[index].is_ascii_digit() || chars[index] == '.') {
            index += 1;
        }
        let number: String = chars[start..index].iter().collect();
        let Ok(value) = number.parse::<f64>() else {
            continue;
        };
        while index < chars.len() && chars[index] == ' ' {
            index += 1;
        }
        let unit_start = index;
        while index < chars.len() && chars[index].is_ascii_alphabetic() {
            index += 1;
        }
        let unit: String = chars[unit_start..index].iter().collect();
        let multiplier = match unit.as_str() {
            "d" | "day" | "days" => 86_400.0,
            "h" | "hr" | "hrs" | "hour" | "hours" => 3_600.0,
            "m" | "min" | "mins" | "minute" | "minutes" => 60.0,
            "s" | "sec" | "secs" | "second" | "seconds" => 1.0,
            "" => 1.0,
            _ => continue,
        };
        seconds += value * multiplier;
        found = true;
    }
    if found {
        finish_timer(seconds, &cleaned)
    } else {
        None
    }
}

fn finish_timer(seconds: f64, text: &str) -> Option<Timer> {
    if !seconds.is_finite() {
        return None;
    }
    let seconds = seconds.round().clamp(0.0, MAX_TIMER_SECONDS as f64) as u32;
    Some(Timer {
        seconds,
        text: cap_chars(text, MAX_STAT_VALUE_CHARS),
    })
}

/// Split a teammate/list value into bounded, de-duplicated names.
pub fn split_names(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for part in text.split(|c: char| matches!(c, ',' | '|' | '/' | ' ' | '&')) {
        if out.len() >= MAX_TEAMMATES {
            break;
        }
        let name = cap_chars(&clean_line(part), 32);
        if name.is_empty() {
            continue;
        }
        let lower = name.to_ascii_lowercase();
        if matches!(lower.as_str(), "none" | "n/a" | "na" | "-" | "no" | "solo") {
            continue;
        }
        if !out.iter().any(|existing| existing.eq_ignore_ascii_case(&name)) {
            out.push(name);
        }
    }
    out
}

/// First value for any of `labels` in the sidebar.
pub fn find_text(sidebar: &Sidebar, labels: &[&str]) -> Option<String> {
    sidebar.find_value(labels)
}

/// First numeric value for any of `labels`.
pub fn find_number(sidebar: &Sidebar, labels: &[&str]) -> Option<f64> {
    find_text(sidebar, labels).and_then(|text| parse_number(&text))
}

/// First integer value for any of `labels`, clamped into `0..=max`.
pub fn find_u32(sidebar: &Sidebar, labels: &[&str], max: u32) -> Option<u32> {
    find_text(sidebar, labels).and_then(|text| parse_u32(&text, max))
}

/// First float value for any of `labels`, clamped into `min..=max`.
pub fn find_f32(sidebar: &Sidebar, labels: &[&str], min: f32, max: f32) -> Option<f32> {
    find_text(sidebar, labels).and_then(|text| parse_f32(&text, min, max))
}

/// First timer for any of `labels`.
pub fn find_timer(sidebar: &Sidebar, labels: &[&str]) -> Option<Timer> {
    find_text(sidebar, labels).and_then(|text| parse_duration(&text))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_parse_the_real_shapes() {
        assert_eq!(parse_number("12"), Some(12.0));
        assert_eq!(parse_number("$1,234.50"), Some(1234.5));
        assert_eq!(parse_number("2.5x"), Some(2.5));
        assert_eq!(parse_number("12.5k"), Some(12_500.0));
        assert_eq!(parse_number("1.2m"), Some(1_200_000.0));
        assert_eq!(parse_number("3b"), Some(3_000_000_000.0));
        assert_eq!(parse_number("DTR: 1.5/3.0"), Some(1.5));
        assert_eq!(parse_number("MAX"), None);
        assert_eq!(parse_number("MVP+ Notch"), None);
        assert_eq!(parse_number(""), None);
        assert_eq!(parse_number("NaN"), None);
        assert_eq!(parse_number("inf"), None);

        assert_eq!(parse_int("Kills: 1,234"), Some(1234));
        assert_eq!(parse_u32("-5", 100), Some(0));
        assert_eq!(parse_u32("500", 100), Some(100));
        assert_eq!(parse_f32("12.5", 0.0, 10.0), Some(10.0));
        assert!(parse_f32("NaN", 0.0, 10.0).is_none());
    }

    #[test]
    fn durations_parse_clocks_and_units() {
        assert_eq!(parse_duration("2:30").unwrap().seconds, 150);
        assert_eq!(parse_duration("1:02:03").unwrap().seconds, 3723);
        assert_eq!(parse_duration("Diamond II in 2:30").unwrap().seconds, 150);
        assert_eq!(parse_duration("1h 2m 3s").unwrap().seconds, 3723);
        assert_eq!(parse_duration("30 seconds").unwrap().seconds, 30);
        assert_eq!(parse_duration("in 5m").unwrap().seconds, 300);
        assert_eq!(parse_duration("1d").unwrap().seconds, 86_400);
        assert_eq!(parse_duration("90").unwrap().seconds, 90);
        assert_eq!(parse_duration("999d").unwrap().seconds, MAX_TIMER_SECONDS);
        assert_eq!(parse_duration("MAX"), None);
        assert_eq!(parse_duration("12:34:56:78"), None);
        assert_eq!(parse_duration(""), None);
        assert_eq!(parse_duration("1.5x"), None, "a multiplier is not a duration");

        let timer = Timer { seconds: 3723, text: String::new() };
        assert_eq!(timer.format(), "1:02:03");
        assert_eq!(Timer { seconds: 150, text: String::new() }.format(), "2:30");
        assert_eq!(Timer::default().format(), "0:00");
    }

    #[test]
    fn names_split_dedupe_and_cap() {
        assert_eq!(split_names("Alex, Steve, Alex"), vec!["Alex", "Steve"]);
        assert_eq!(split_names("Alex | Steve"), vec!["Alex", "Steve"]);
        assert_eq!(split_names("None"), Vec::<String>::new());
        assert_eq!(split_names("Solo"), Vec::<String>::new());
        let many: String = (0..20).map(|index| format!("P{index} ")).collect();
        assert_eq!(split_names(&many).len(), MAX_TEAMMATES);
        let long = "x".repeat(80);
        assert_eq!(split_names(&long)[0].chars().count(), 32);
    }
}
