//! HCF / factions server parsing: tab-list roster, scoreboard sidebar and DTR helpers.
//!
//! Everything here is pure text-in / model-out so the agent can parse the same strings the
//! server already sends (tab list `getPlayerInfoMap`, scoreboard sidebar `getDisplayName`),
//! and the HUD / nametag bridge can consume one bounded roster. No game access, no I/O.
//!
//! # Colour codes
//!
//! Server text carries legacy formatting. [`strip_colour_codes`] removes `§` plus the next
//! character and `&` plus a valid legacy code (`0-9a-fk-or`), replaces control characters with
//! spaces and trims. Lookups ([`HcfRoster::find_name`], [`HcfRoster::find_uuid`],
//! [`HcfRoster::lookup`], [`HcfRoster::members_of`]) normalise through the same filter, so a
//! coloured query (`"§bNotch§r"`) matches a stored `Notch` and case never matters.
//!
//! # Tab-list shapes
//!
//! One entry per line; every shape is detected after stripping colour codes and collapsing
//! whitespace. Documented regex equivalents (the workspace has no regex crate, so the
//! implementation is a hand-written scanner with the same tolerance):
//!
//! - Pipe shape (`FactionName | Player` style, optional trailing DTR / lives fields):
//!   ```text
//!   ^(?<faction>[^|]+?)\s*\|\s*(?<player>\S+)(?:\s*\|\s*(?<dtr>\S+))?(?:\s*\|\s*(?<lives>\d{1,4}))?$
//!   ```
//!   Covers `AstralMC | Notch`, `AstralMC | Notch | 1.5`, `Frost | Alex | MAX`,
//!   `Frost | Steve | 3.0 | 3`, and a DTR appended to the player cell (`Frost | Alex 1.5`).
//! - Bracket shape (`[Faction] Player`, optional DTR tokens after the name):
//!   ```text
//!   ^\[(?<faction>[^\]]+)\]\s+(?<player>\S+)(?P<tail>.*)$
//!   ```
//!   The tail is scanned token by token: `1.5`, `3.0`, `0.0`, `1.5/3.0`, `MAX`, `FREEZE`,
//!   `(1.5)`, `[1.5]`, `| 1.5`, `Lives: 3`, `3 lives` all work; unknown trailing tokens are
//!   ignored (a `Faction | Player | soon` line keeps the player with an unknown DTR).
//! - Malformed lines (`Faction |`, `| Player`, `[] Player`, `[Faction]`, empty or unprefixed
//!   chat) return `None` and are skipped by [`HcfRoster::parse_tab_lines`].
//!
//! DTR token grammar (`parse_dtr_reading`):
//!
//! - `MAX` / `MAXED` / `MAXDTR` -> `RaidableState::Max`, value `None`.
//! - `FREEZE` / `FROZEN` / `FREEZED` -> `RaidableState::Frozen`, value `None`.
//! - numeric scalar `[+-]?(?:\d+(?:\.\d*)?|\.\d+)` with an optional short unit suffix (`DTR`,
//!   `x`, `%`, `*`, `★`) and optional `/max` (`1.5/3.0`); an optional leading `DTR:` label is
//!   accepted. Parsed value is kept as `f32` and the state derives from the value.
//! - anything else -> `Unknown`.
//!
//! Numeric thresholds: safe/green `dtr > 1.0`, caution/yellow `0.0 < dtr <= 1.0`, raidable/red
//! `dtr <= 0.0`; `MAX` is green, `FREEZE` is aqua, missing/unknown is grey.
//!
//! # Sidebar shapes
//!
//! Sidebar lines are label/value pairs, one per trimmed line (score numbers are already
//! stripped by the agent's scoreboard read). Documented tolerant shape:
//!
//! ```text
//! ^\s*(?:[•*>\-|»]\s*)?(?<label>Faction|DTR|Lives|Balance|Focus|Rally|KOTH)
//!   (?:\s*(?::|›|»|>|\||=)\s*|\s+)?(?<value>.*)$
//! ```
//!
//! (`i` case-insensitive.) A bare label (`KOTH` on its own line) takes the next non-label
//! line as its value, matching multi-line sidebar sections. Values are cleaned and capped at
//! [`MAX_SIDEBAR_VALUE_CHARS`]; `None`, `N/A`, `-`, `not set`, `unknown` clear optional
//! fields. `DTR: 1.5/3.0` fills both value and max; `Lives: 3` clamps to `0..=9999`;
//! `Balance: $12,345.50` parses currency with optional `k`/`m`/`b` suffix.
//!
//! # Bounds
//!
//! Roster entries are capped at [`MAX_ROSTER_ENTRIES`] (64, mirrored by `OjbsWorld`'s
//! `MAX_HCF_ENTRIES`); duplicates (case/colour-insensitive player name) overwrite the earlier
//! entry in place so the last server update wins. Sidebar scanning stops after
//! [`MAX_SIDEBAR_LINES`] lines and every kept string is capped.

use std::fmt;

use serde::{Deserialize, Serialize};

/// Maximum roster entries kept from one tab-list scan (mirrors Java `MAX_HCF_ENTRIES`).
pub const MAX_ROSTER_ENTRIES: usize = 64;
/// Maximum characters kept from a player name.
pub const MAX_PLAYER_CHARS: usize = 32;
/// Maximum characters kept from a faction name.
pub const MAX_FACTION_CHARS: usize = 48;
/// Maximum characters kept from one sidebar value (rally, KOTH, focus...).
pub const MAX_SIDEBAR_VALUE_CHARS: usize = 96;
/// Maximum scoreboard lines considered by [`parse_sidebar_lines`].
pub const MAX_SIDEBAR_LINES: usize = 32;
/// DTR above this is green/safe.
pub const DTR_SAFE_ABOVE: f32 = 1.0;
/// DTR at or below this is raidable/red.
pub const DTR_RAIDABLE_AT: f32 = 0.0;
/// Maximum lives accepted from a sidebar/tab field.
pub const MAX_LIVES: u32 = 9999;
/// Default clamp ceiling for DTR values in config.
pub const DEFAULT_MAX_DTR: f32 = 10.0;

/// Green: DTR > 1.0 or MAX.
pub const DTR_COLOR_SAFE: u32 = 0xFF55_FF55;
/// Yellow: 0.0 < DTR <= 1.0.
pub const DTR_COLOR_CAUTION: u32 = 0xFFFF_FF55;
/// Red: DTR <= 0.0.
pub const DTR_COLOR_RAIDABLE: u32 = 0xFFFF_5555;
/// Aqua: DTR frozen.
pub const DTR_COLOR_FROZEN: u32 = 0xFF55_FFFF;
/// Grey: DTR missing or unreadable.
pub const DTR_COLOR_UNKNOWN: u32 = 0xFFAA_AAAA;

// ---------------------------------------------------------------------------------------------
// DTR model and helpers
// ---------------------------------------------------------------------------------------------

/// DTR display state; drives colour and raidable checks.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RaidableState {
    /// `dtr > 1.0` (green).
    Safe,
    /// `0.0 < dtr <= 1.0` (yellow).
    Caution,
    /// `dtr <= 0.0` (red).
    Raidable,
    /// Explicit `FREEZE` token (aqua).
    Frozen,
    /// Explicit `MAX` token (green).
    Max,
    /// No DTR token / unreadable (grey).
    #[default]
    Unknown,
}

impl RaidableState {
    /// Canonical lowercase wire token (matches the Java `setHcfData` state field).
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Safe => "safe",
            Self::Caution => "caution",
            Self::Raidable => "raidable",
            Self::Frozen => "frozen",
            Self::Max => "max",
            Self::Unknown => "unknown",
        }
    }

    /// Parse a wire/state token; aliases `green`/`yellow`/`red` and `freeze` accepted.
    pub fn from_wire(value: &str) -> Self {
        match value.trim().to_ascii_lowercase().as_str() {
            "safe" | "green" => Self::Safe,
            "caution" | "yellow" => Self::Caution,
            "raidable" | "red" => Self::Raidable,
            "frozen" | "freeze" => Self::Frozen,
            "max" | "maximum" => Self::Max,
            _ => Self::Unknown,
        }
    }

    /// State derived from a numeric DTR value.
    pub fn from_dtr(dtr: f32) -> Self {
        if !dtr.is_finite() {
            Self::Unknown
        } else if dtr <= DTR_RAIDABLE_AT {
            Self::Raidable
        } else if dtr <= DTR_SAFE_ABOVE {
            Self::Caution
        } else {
            Self::Safe
        }
    }

    /// True only for [`RaidableState::Raidable`] (numeric DTR at or below zero).
    pub const fn is_raidable(self) -> bool {
        matches!(self, Self::Raidable)
    }

    /// ARGB text colour for this state.
    pub const fn color(self) -> u32 {
        match self {
            Self::Safe | Self::Max => DTR_COLOR_SAFE,
            Self::Caution => DTR_COLOR_CAUTION,
            Self::Raidable => DTR_COLOR_RAIDABLE,
            Self::Frozen => DTR_COLOR_FROZEN,
            Self::Unknown => DTR_COLOR_UNKNOWN,
        }
    }
}

/// One parsed DTR token.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DtrToken {
    Number(f32),
    Max,
    Frozen,
    Unknown,
}

impl DtrToken {
    /// State implied by this token.
    pub fn state(self) -> RaidableState {
        match self {
            Self::Number(value) => RaidableState::from_dtr(value),
            Self::Max => RaidableState::Max,
            Self::Frozen => RaidableState::Frozen,
            Self::Unknown => RaidableState::Unknown,
        }
    }

    /// Numeric value, if any.
    pub fn value(self) -> Option<f32> {
        match self {
            Self::Number(value) => Some(value),
            _ => None,
        }
    }
}

/// True when the character can follow `&` as a legacy formatting/colour code.
fn is_legacy_code(c: char) -> bool {
    matches!(c, '0'..='9' | 'a'..='f' | 'A'..='F' | 'k'..='o' | 'K'..='O' | 'r' | 'R')
}

/// Remove Minecraft colour/format codes (`§x` and valid `&x`), replace control characters
/// with spaces, and trim. Case and whitespace are preserved.
pub fn strip_colour_codes(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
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
        if c.is_control() {
            out.push(' ');
        } else {
            out.push(c);
        }
    }
    out.trim().to_string()
}

/// Strip colour codes/controls and collapse all whitespace runs to single spaces.
fn clean_line(text: &str) -> String {
    strip_colour_codes(text)
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// Colour-code-aware, case-insensitive lookup key.
fn normalize_key(text: &str) -> String {
    clean_line(text).to_lowercase()
}

/// Cap a string to `max` characters without splitting UTF-8.
fn cap_chars(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        text.to_string()
    } else {
        text.chars().take(max).collect()
    }
}

/// Scalar float parser with optional unit suffix (`1.5`, `3.0`, `1.5DTR`, `1.5x`, `.5`).
fn parse_scalar(text: &str) -> Option<f32> {
    let value = text.trim();
    if value.is_empty() {
        return None;
    }
    let bytes = value.as_bytes();
    let mut i = 0;
    if matches!(bytes[0], b'+' | b'-') {
        i = 1;
    }
    let mut digits = 0;
    let mut dot = false;
    while i < bytes.len() {
        let b = bytes[i];
        if b.is_ascii_digit() {
            digits += 1;
            i += 1;
        } else if b == b'.' && !dot {
            dot = true;
            i += 1;
        } else {
            break;
        }
    }
    if digits == 0 {
        return None;
    }
    let number = value[..i].parse::<f32>().ok()?;
    if !number.is_finite() {
        return None;
    }
    let suffix = value[i..].trim();
    if suffix.is_empty() {
        return Some(number);
    }
    // Only short unit labels are tolerated after the number ("DTR", "x", "%", "★").
    if suffix.chars().count() <= 8
        && suffix
            .chars()
            .all(|c| c.is_alphabetic() || matches!(c, '%' | '*' | '×' | '★' | '❤'))
    {
        Some(number)
    } else {
        None
    }
}

/// Parse a DTR token into value, optional max, and state.
fn parse_dtr_reading(text: &str) -> (Option<f32>, Option<f32>, RaidableState) {
    let cleaned = clean_line(text);
    if cleaned.is_empty() {
        return (None, None, RaidableState::Unknown);
    }
    // Optional leading "DTR" label ("DTR: 1.5" / "DTR 1.5").
    let mut body = cleaned.as_str();
    if let Some(head) = body.get(..3) {
        if head.eq_ignore_ascii_case("dtr") {
            let rest = &body[3..];
            if rest.starts_with(':') {
                body = rest[1..].trim_start();
            } else if rest.chars().next().map(|c| c.is_whitespace()).unwrap_or(false) {
                body = rest.trim_start();
            }
        }
    }
    let Some(raw_token) = body.split_whitespace().next() else {
        return (None, None, RaidableState::Unknown);
    };
    let token = raw_token.trim_matches(|c: char| {
        matches!(c, '[' | ']' | '(' | ')' | '{' | '}' | ',' | ';')
    });
    if token.is_empty() {
        return (None, None, RaidableState::Unknown);
    }
    let token_upper = token.to_ascii_uppercase();
    if matches!(token_upper.as_str(), "MAX" | "MAXED" | "MAXDTR" | "MAXIMUM") {
        return (None, None, RaidableState::Max);
    }
    if matches!(token_upper.as_str(), "FREEZE" | "FROZEN" | "FREEZED") {
        return (None, None, RaidableState::Frozen);
    }
    let (left, right) = match token.split_once('/') {
        Some((left, right)) => (left, Some(right)),
        None => (token, None),
    };
    let Some(value) = parse_scalar(left) else {
        return (None, None, RaidableState::Unknown);
    };
    let max = right.and_then(parse_scalar).filter(|m| m.is_finite());
    (Some(value), max, RaidableState::from_dtr(value))
}

/// Parse one DTR token (`1.5`, `3.0`, `0.0`, `MAX`, `FREEZE`).
pub fn parse_dtr_token(text: &str) -> DtrToken {
    match parse_dtr_reading(text) {
        (Some(value), _, _) => DtrToken::Number(value),
        (None, _, RaidableState::Max) => DtrToken::Max,
        (None, _, RaidableState::Frozen) => DtrToken::Frozen,
        _ => DtrToken::Unknown,
    }
}

/// Parse a numeric DTR value (`1.5`, `1.5/3.0` -> `1.5`, `1.5DTR` -> `1.5`); `None` for
/// `MAX`/`FREEZE`/garbage/non-finite values.
pub fn parse_dtr_float(text: &str) -> Option<f32> {
    parse_dtr_reading(text).0
}

/// Clamp a DTR value into `0.0..=max`; non-finite input becomes `0.0`, non-positive `max`
/// falls back to [`DEFAULT_MAX_DTR`].
pub fn clamp_dtr(value: f32, max: f32) -> f32 {
    let ceiling = if max.is_finite() && max > 0.0 {
        max
    } else {
        DEFAULT_MAX_DTR
    };
    if !value.is_finite() || value <= 0.0 {
        0.0
    } else if value > ceiling {
        ceiling
    } else {
        value
    }
}

/// Raidable threshold: true when DTR is finite and `<= 0.0`.
pub fn is_raidable(dtr: f32) -> bool {
    dtr.is_finite() && dtr <= DTR_RAIDABLE_AT
}

/// State classification for a numeric DTR (`> 1` safe, `0..=1` caution, `<= 0` raidable).
pub fn raidable_state(dtr: f32) -> RaidableState {
    RaidableState::from_dtr(dtr)
}

/// ARGB colour for a numeric DTR (green > 1, yellow in `0.0..=1.0`, red <= 0).
pub fn dtr_color(dtr: f32) -> u32 {
    RaidableState::from_dtr(dtr).color()
}

/// One-decimal DTR text (`1.5`, `3.0`, `0.0`); non-finite becomes `0.0`.
pub fn format_dtr(dtr: f32) -> String {
    if !dtr.is_finite() {
        return "0.0".to_string();
    }
    let value = if dtr == 0.0 { 0.0 } else { dtr };
    format!("{value:.1}")
}

/// Text for a roster DTR cell: `MAX`, `FREEZE`, one-decimal number, or empty when unknown.
pub fn format_dtr_value(dtr: Option<f32>, state: RaidableState) -> String {
    match state {
        RaidableState::Max => "MAX".to_string(),
        RaidableState::Frozen => "FREEZE".to_string(),
        _ => match dtr {
            Some(value) => format_dtr(value),
            None => String::new(),
        },
    }
}

// ---------------------------------------------------------------------------------------------
// Tab-list roster
// ---------------------------------------------------------------------------------------------

/// One player's HCF roster entry.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct HcfRosterEntry {
    pub player: String,
    /// Canonical lowercase UUID when bound via [`HcfRoster::bind_uuid`].
    pub uuid: Option<String>,
    pub faction: String,
    /// Numeric DTR, `None` for MAX/FREEZE/missing.
    pub dtr: Option<f32>,
    /// Optional max DTR parsed from `1.5/3.0`.
    pub dtr_max: Option<f32>,
    pub lives: Option<u32>,
    pub raidable_state: RaidableState,
}

impl HcfRosterEntry {
    /// Wire row for `OjbsWorld.setHcfData`: `player|faction|dtr|lives|state`.
    pub fn wire_row(&self) -> String {
        format!(
            "{}|{}|{}|{}|{}",
            self.player,
            self.faction,
            format_dtr_value(self.dtr, self.raidable_state),
            self.lives.map(|v| v.to_string()).unwrap_or_default(),
            self.raidable_state.as_str()
        )
    }
}

/// Normalise a UUID string to canonical lowercase hyphenated form, or `None`.
pub fn normalize_uuid(value: &str) -> Option<String> {
    let mut hex = String::with_capacity(32);
    for c in value.trim().trim_matches(|c| c == '{' || c == '}').chars() {
        if c == '-' {
            continue;
        }
        if !c.is_ascii_hexdigit() {
            return None;
        }
        hex.push(c.to_ascii_lowercase());
    }
    if hex.len() != 32 {
        return None;
    }
    Some(format!(
        "{}-{}-{}-{}-{}",
        &hex[0..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..32]
    ))
}

fn clean_player_token(token: &str) -> Option<String> {
    let cleaned = token.trim_matches(|c: char| matches!(c, '|' | ',' | ';' | ':' | '(' | ')' | '[' | ']'));
    if cleaned.is_empty() || cleaned.chars().count() > MAX_PLAYER_CHARS {
        return None;
    }
    if !cleaned.chars().any(|c| c.is_alphanumeric() || c == '_') {
        return None;
    }
    if cleaned.contains('|') || cleaned.contains('§') {
        return None;
    }
    Some(cleaned.to_string())
}

fn clean_faction_text(text: &str) -> Option<String> {
    let trimmed = text.trim();
    let inner = if trimmed.starts_with('[') && trimmed.ends_with(']') && trimmed.len() >= 2 {
        &trimmed[1..trimmed.len() - 1]
    } else {
        trimmed
    };
    let cleaned = clean_line(inner);
    if cleaned.is_empty() {
        return None;
    }
    Some(cap_chars(&cleaned, MAX_FACTION_CHARS))
}

/// Scan trailing tokens after the player name for DTR and lives.
fn scan_tail(tokens: &[String]) -> (Option<f32>, Option<f32>, RaidableState, Option<u32>) {
    let mut dtr = None;
    let mut dtr_max = None;
    let mut state = RaidableState::Unknown;
    let mut lives = None;
    let mut i = 0;
    while i < tokens.len() {
        let raw = tokens[i].trim();
        i += 1;
        if raw.is_empty() || raw == "|" {
            continue;
        }
        let lower = raw.to_ascii_lowercase();
        if lower == "lives" || lower == "lives:" {
            if let Some(next) = tokens.get(i) {
                if let Some(value) = parse_leading_u32(next) {
                    lives = Some(value.min(MAX_LIVES));
                    i += 1;
                }
            }
            continue;
        }
        if let Some(rest) = lower.strip_prefix("lives:").or_else(|| lower.strip_prefix("lives=")) {
            if let Some(value) = parse_leading_u32(rest) {
                lives = Some(value.min(MAX_LIVES));
            }
            continue;
        }
        if lower == "dtr" || lower == "dtr:" {
            continue;
        }
        let token = raw.trim_matches(|c: char| matches!(c, '|' | ',' | ';'));
        if state == RaidableState::Unknown {
            let (value, max, parsed_state) = parse_dtr_reading(token);
            if parsed_state != RaidableState::Unknown {
                dtr = value;
                dtr_max = max;
                state = parsed_state;
                continue;
            }
        }
        // A trailing integer after a DTR token/state is lives (e.g. "[F] Player 1.5 3").
        if (dtr.is_some() || state != RaidableState::Unknown) && lives.is_none() {
            if let Ok(value) = token.parse::<u32>() {
                if value <= MAX_LIVES {
                    lives = Some(value);
                }
            }
        }
    }
    (dtr, dtr_max, state, lives)
}

fn parse_leading_u32(text: &str) -> Option<u32> {
    let cleaned = clean_line(text);
    let trimmed = cleaned.trim_matches(|c: char| matches!(c, '(' | ')' | '[' | ']' | ',' | ';'));
    let digits: String = trimmed.chars().take_while(|c| c.is_ascii_digit()).collect();
    if digits.is_empty() {
        None
    } else {
        digits.parse::<u32>().ok()
    }
}

/// Parse one tab-list line into a roster entry. Handles the pipe and bracket shapes
/// documented at module level; malformed lines return `None`.
pub fn parse_tab_entry(line: &str) -> Option<HcfRosterEntry> {
    let text = clean_line(line);
    if text.is_empty() {
        return None;
    }
    let (faction_raw, rest) = if let Some(stripped) = text.strip_prefix('[') {
        let close = stripped.find(']')?;
        let faction = &stripped[..close];
        let after = stripped[close + 1..].trim();
        if after.is_empty() {
            return None;
        }
        (faction.to_string(), after.to_string())
    } else {
        let parts: Vec<&str> = text.split('|').collect();
        if parts.len() < 2 {
            return None;
        }
        let faction = parts[0].trim();
        if faction.is_empty() {
            return None;
        }
        let rest = parts[1..].join("|");
        if rest.trim().is_empty() {
            return None;
        }
        (faction.to_string(), rest)
    };
    let faction = clean_faction_text(&faction_raw)?;
    let segments: Vec<&str> = rest.split('|').collect();
    // First segment carries the player name and optional trailing tokens; later segments
    // are each independent fields ("1.5", "3", "MAX"...).
    let mut tail_parts: Vec<&str> = Vec::new();
    let first_tokens: Vec<&str> = segments[0].split_whitespace().collect();
    if first_tokens.is_empty() {
        return None;
    }
    let player = clean_player_token(first_tokens[0])?;
    for token in &first_tokens[1..] {
        tail_parts.push(token);
    }
    for segment in &segments[1..] {
        let trimmed = segment.trim();
        if !trimmed.is_empty() {
            tail_parts.push(trimmed);
        }
    }
    let owned: Vec<String> = tail_parts.iter().map(|s| s.to_string()).collect();
    let (dtr, dtr_max, raidable_state, lives) = scan_tail(&owned);
    Some(HcfRosterEntry {
        player,
        uuid: None,
        faction,
        dtr,
        dtr_max,
        lives,
        raidable_state,
    })
}

/// Bounded HCF roster keyed by player name (case/colour-insensitive) with optional UUIDs.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct HcfRoster {
    pub entries: Vec<HcfRosterEntry>,
}

impl HcfRoster {
    /// Empty roster.
    pub fn new() -> Self {
        Self::default()
    }

    /// Parse tab-list lines into a bounded roster; duplicates keep the last entry in the
    /// earlier slot, and entries beyond [`MAX_ROSTER_ENTRIES`] are dropped.
    pub fn parse_tab_lines<I, S>(lines: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        let mut roster = Self::new();
        for line in lines {
            if let Some(entry) = parse_tab_entry(line.as_ref()) {
                roster.upsert(entry);
            }
        }
        roster
    }

    /// Insert or replace an entry (same normalised player name). New entries past
    /// [`MAX_ROSTER_ENTRIES`] are rejected; returns true when stored.
    pub fn upsert(&mut self, entry: HcfRosterEntry) -> bool {
        let key = normalize_key(&entry.player);
        if key.is_empty() {
            return false;
        }
        let mut entry = entry;
        entry.player = cap_chars(&clean_line(&entry.player), MAX_PLAYER_CHARS);
        entry.faction = cap_chars(&clean_line(&entry.faction), MAX_FACTION_CHARS);
        if entry.uuid.is_some() {
            entry.uuid = entry.uuid.as_deref().and_then(normalize_uuid);
        }
        if let Some(slot) = self.entries.iter().position(|e| normalize_key(&e.player) == key) {
            let old_uuid = self.entries[slot].uuid.clone();
            if entry.uuid.is_none() {
                entry.uuid = old_uuid;
            }
            self.entries[slot] = entry;
            return true;
        }
        if self.entries.len() >= MAX_ROSTER_ENTRIES {
            return false;
        }
        self.entries.push(entry);
        true
    }

    /// Look up a player by name (colour-code-aware, case-insensitive).
    pub fn find_name(&self, name: &str) -> Option<&HcfRosterEntry> {
        let key = normalize_key(name);
        if key.is_empty() {
            return None;
        }
        self.entries.iter().find(|e| normalize_key(&e.player) == key)
    }

    /// Look up a player by UUID (canonical or unhyphenated, any case).
    pub fn find_uuid(&self, uuid: &str) -> Option<&HcfRosterEntry> {
        let key = normalize_uuid(uuid)?;
        self.entries.iter().find(|e| e.uuid.as_deref() == Some(key.as_str()))
    }

    /// Look up by name first, then by UUID.
    pub fn lookup(&self, key: &str) -> Option<&HcfRosterEntry> {
        self.find_name(key).or_else(|| self.find_uuid(key))
    }

    /// Bind a canonical UUID to the matching player entry; true when found and stored.
    pub fn bind_uuid(&mut self, name: &str, uuid: &str) -> bool {
        let Some(canonical) = normalize_uuid(uuid) else {
            return false;
        };
        let key = normalize_key(name);
        if key.is_empty() {
            return false;
        }
        if let Some(entry) = self.entries.iter_mut().find(|e| normalize_key(&e.player) == key) {
            entry.uuid = Some(canonical);
            true
        } else {
            false
        }
    }

    /// Members of a faction, colour-code-aware and case-insensitive.
    pub fn members_of(&self, faction: &str) -> Vec<&HcfRosterEntry> {
        let key = normalize_key(faction);
        if key.is_empty() {
            return Vec::new();
        }
        self.entries
            .iter()
            .filter(|e| normalize_key(&e.faction) == key)
            .collect()
    }

    /// True when the named player exists and belongs to `faction`.
    pub fn is_member(&self, player: &str, faction: &str) -> bool {
        match self.find_name(player) {
            Some(entry) => normalize_key(&entry.faction) == normalize_key(faction),
            None => false,
        }
    }

    /// Rows for `OjbsWorld.setHcfData`: `player|faction|dtr|lives|state`, bounded.
    pub fn wire_rows(&self) -> Vec<String> {
        self.entries.iter().take(MAX_ROSTER_ENTRIES).map(HcfRosterEntry::wire_row).collect()
    }

    /// Bounded, normalised JSON load.
    pub fn from_json(text: &str) -> Result<Self, serde_json::Error> {
        let raw: Self = serde_json::from_str(text)?;
        let mut roster = Self::new();
        for entry in raw.entries {
            if !roster.upsert(entry) {
                break;
            }
        }
        Ok(roster)
    }

    /// JSON save.
    pub fn to_json(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string(self)
    }
}

// ---------------------------------------------------------------------------------------------
// Sidebar (own faction)
// ---------------------------------------------------------------------------------------------

/// Own-faction sidebar data parsed from scoreboard lines.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct HcfSidebar {
    pub faction: Option<String>,
    pub dtr: Option<f32>,
    pub dtr_max: Option<f32>,
    pub raidable_state: RaidableState,
    pub lives: Option<u32>,
    pub balance: Option<f64>,
    pub focus: Option<String>,
    pub rally: Option<String>,
    pub koth: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SidebarLabel {
    Faction,
    Dtr,
    Lives,
    Balance,
    Focus,
    Rally,
    Koth,
}

fn is_none_value(value: &str) -> bool {
    matches!(
        value.trim().to_ascii_lowercase().as_str(),
        "" | "-" | "none" | "n/a" | "na" | "not set" | "unset" | "unknown" | "not active"
    )
}

fn clean_optional_value(value: &str) -> Option<String> {
    let cleaned = clean_line(value);
    if is_none_value(&cleaned) {
        return None;
    }
    Some(cap_chars(&cleaned, MAX_SIDEBAR_VALUE_CHARS))
}

/// Split a sidebar line into a known label and its raw value (may be empty for headers).
fn split_sidebar_label(line: &str) -> Option<(SidebarLabel, String)> {
    let cleaned = clean_line(line);
    if cleaned.is_empty() {
        return None;
    }
    let trimmed = cleaned
        .trim_start_matches(|c: char| c.is_whitespace() || matches!(c, '•' | '*' | '-' | '>' | '»' | '|'))
        .trim_start();
    for prefix in [
        ("faction", SidebarLabel::Faction),
        ("dtr", SidebarLabel::Dtr),
        ("lives", SidebarLabel::Lives),
        ("balance", SidebarLabel::Balance),
        ("focus", SidebarLabel::Focus),
        ("rally", SidebarLabel::Rally),
        ("koth", SidebarLabel::Koth),
    ] {
        let (word, label) = prefix;
        let Some(head) = trimmed.get(..word.len()) else {
            continue;
        };
        if !head.eq_ignore_ascii_case(word) {
            continue;
        }
        let rest = &trimmed[word.len()..];
        let next_ok = match rest.chars().next() {
            None => true,
            Some(c) => c.is_whitespace() || matches!(c, ':' | '›' | '»' | '>' | '|' | '='),
        };
        if !next_ok {
            continue;
        }
        let value = rest
            .trim_start_matches(|c: char| c.is_whitespace() || matches!(c, ':' | '›' | '»' | '>' | '|' | '='))
            .trim()
            .to_string();
        return Some((label, value));
    }
    None
}

/// Parse a money value (`$12,345.50`, `12.5k`, `1.2m`, `3b`).
pub fn parse_money(text: &str) -> Option<f64> {
    let cleaned = clean_line(text);
    if is_none_value(&cleaned) {
        return None;
    }
    let mut body: String = cleaned
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '$' && *c != ',')
        .collect();
    if body.is_empty() {
        return None;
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
    let value = body.parse::<f64>().ok()? * multiplier;
    if value.is_finite() {
        Some(value)
    } else {
        None
    }
}

impl HcfSidebar {
    /// Parse scoreboard sidebar lines top to bottom.
    pub fn parse_lines<I, S>(lines: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        let mut sidebar = Self::default();
        let mut pending: Option<SidebarLabel> = None;
        for line in lines.into_iter().take(MAX_SIDEBAR_LINES) {
            let raw = line.as_ref();
            if let Some((label, value)) = split_sidebar_label(raw) {
                if value.is_empty() {
                    pending = Some(label);
                } else {
                    sidebar.apply_label(label, &value);
                    pending = None;
                }
            } else if let Some(label) = pending.take() {
                if !clean_line(raw).is_empty() {
                    sidebar.apply_label(label, raw);
                }
            }
        }
        sidebar
    }

    /// Apply one sidebar line directly; ignored when it is not a known label.
    pub fn apply_line(&mut self, line: &str) -> bool {
        if let Some((label, value)) = split_sidebar_label(line) {
            if !value.is_empty() {
                self.apply_label(label, &value);
                return true;
            }
        }
        false
    }

    fn apply_label(&mut self, label: SidebarLabel, value: &str) {
        match label {
            SidebarLabel::Faction => {
                self.faction = clean_optional_value(value);
            }
            SidebarLabel::Dtr => {
                let (dtr, dtr_max, state) = parse_dtr_reading(value);
                if state != RaidableState::Unknown || dtr.is_some() {
                    self.dtr = dtr;
                    self.dtr_max = dtr_max;
                    self.raidable_state = state;
                }
            }
            SidebarLabel::Lives => {
                if is_none_value(value) {
                    self.lives = None;
                } else if let Some(lives) = parse_leading_u32(value) {
                    self.lives = Some(lives.min(MAX_LIVES));
                }
            }
            SidebarLabel::Balance => {
                self.balance = parse_money(value);
            }
            SidebarLabel::Focus => {
                self.focus = clean_optional_value(value);
            }
            SidebarLabel::Rally => {
                self.rally = clean_optional_value(value);
            }
            SidebarLabel::Koth => {
                self.koth = clean_optional_value(value);
            }
        }
    }
}

/// Convenience wrapper: parse sidebar lines into [`HcfSidebar`].
pub fn parse_sidebar_lines<I, S>(lines: I) -> HcfSidebar
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    HcfSidebar::parse_lines(lines)
}

// ---------------------------------------------------------------------------------------------
// Config
// ---------------------------------------------------------------------------------------------

/// Serde config for the HCF/factions feature (parity gates, defaults on).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct HcfConfig {
    pub enabled: bool,
    /// Append the faction/DTR line to player nametags.
    pub show_nametag: bool,
    /// Own-faction sidebar/HUD block.
    pub show_self_hud: bool,
    /// Roster cap; sanitised into `1..=MAX_ROSTER_ENTRIES`.
    pub max_entries: usize,
    /// DTR clamp ceiling; non-finite/non-positive falls back to [`DEFAULT_MAX_DTR`].
    pub max_dtr: f32,
}

impl Default for HcfConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            show_nametag: true,
            show_self_hud: true,
            max_entries: MAX_ROSTER_ENTRIES,
            max_dtr: DEFAULT_MAX_DTR,
        }
    }
}

impl HcfConfig {
    /// Clamp out-of-range values from a file.
    pub fn sanitized(mut self) -> Self {
        self.max_entries = self.max_entries.clamp(1, MAX_ROSTER_ENTRIES);
        if !self.max_dtr.is_finite() || self.max_dtr <= 0.0 {
            self.max_dtr = DEFAULT_MAX_DTR;
        }
        self
    }

    /// Load from JSON with defaults for missing fields, then sanitise.
    pub fn from_json(text: &str) -> Result<Self, serde_json::Error> {
        let config: Self = serde_json::from_str(text)?;
        Ok(config.sanitized())
    }

    /// Save as JSON.
    pub fn to_json(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string(self)
    }

    /// Roster cap as configured (sanitised).
    pub fn entry_cap(&self) -> usize {
        self.max_entries.clamp(1, MAX_ROSTER_ENTRIES)
    }
}

impl fmt::Display for RaidableState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dtr_helpers_thresholds_colours_and_format() {
        assert_eq!(parse_dtr_float("1.5"), Some(1.5));
        assert_eq!(parse_dtr_float("3.0"), Some(3.0));
        assert_eq!(parse_dtr_float("0.0"), Some(0.0));
        assert_eq!(parse_dtr_float("1.5dtr"), Some(1.5));
        assert_eq!(parse_dtr_float("1.5 DTR"), Some(1.5));
        assert_eq!(parse_dtr_float("1.5/3.0"), Some(1.5));
        assert_eq!(parse_dtr_float("+2.0"), Some(2.0));
        assert_eq!(parse_dtr_float(".5"), Some(0.5));
        assert_eq!(parse_dtr_float("1.5x"), Some(1.5));
        assert_eq!(parse_dtr_float("MAX"), None);
        assert_eq!(parse_dtr_float("FREEZE"), None);
        assert_eq!(parse_dtr_float("soon"), None);
        assert_eq!(parse_dtr_float(""), None);

        assert_eq!(parse_dtr_token("1.5"), DtrToken::Number(1.5));
        assert_eq!(parse_dtr_token("MAX"), DtrToken::Max);
        assert_eq!(parse_dtr_token("freeze"), DtrToken::Frozen);
        assert_eq!(parse_dtr_token("junk"), DtrToken::Unknown);
        assert_eq!(parse_dtr_token("3.0").state(), RaidableState::Safe);
        assert_eq!(parse_dtr_token("3.0").value(), Some(3.0));

        assert_eq!(clamp_dtr(1.5, 10.0), 1.5);
        assert_eq!(clamp_dtr(12.0, 10.0), 10.0);
        assert_eq!(clamp_dtr(-3.0, 10.0), 0.0);
        assert_eq!(clamp_dtr(f32::NAN, 10.0), 0.0);
        assert_eq!(clamp_dtr(1.5, 0.0), 1.5);
        assert_eq!(clamp_dtr(1.5, f32::NAN), 1.5);
        assert_eq!(clamp_dtr(100.0, -5.0), 10.0);

        assert!(is_raidable(0.0));
        assert!(is_raidable(-0.5));
        assert!(!is_raidable(0.1));
        assert!(!is_raidable(f32::NAN));

        assert_eq!(raidable_state(1.01), RaidableState::Safe);
        assert_eq!(raidable_state(1.0), RaidableState::Caution);
        assert_eq!(raidable_state(0.01), RaidableState::Caution);
        assert_eq!(raidable_state(0.0), RaidableState::Raidable);
        assert_eq!(raidable_state(-1.0), RaidableState::Raidable);
        assert_eq!(raidable_state(f32::NAN), RaidableState::Unknown);

        assert_eq!(dtr_color(2.0), DTR_COLOR_SAFE);
        assert_eq!(dtr_color(1.0), DTR_COLOR_CAUTION);
        assert_eq!(dtr_color(0.5), DTR_COLOR_CAUTION);
        assert_eq!(dtr_color(0.0), DTR_COLOR_RAIDABLE);
        assert_eq!(dtr_color(-1.0), DTR_COLOR_RAIDABLE);
        assert_eq!(dtr_color(f32::NAN), DTR_COLOR_UNKNOWN);
        assert_eq!(RaidableState::Max.color(), DTR_COLOR_SAFE);
        assert_eq!(RaidableState::Frozen.color(), DTR_COLOR_FROZEN);
        assert_eq!(RaidableState::Frozen.to_string(), "frozen");
        assert_eq!(RaidableState::from_wire("Yellow"), RaidableState::Caution);
        assert_eq!(RaidableState::from_wire("red"), RaidableState::Raidable);
        assert_eq!(RaidableState::from_wire("nonsense"), RaidableState::Unknown);

        assert_eq!(format_dtr(1.5), "1.5");
        assert_eq!(format_dtr(3.0), "3.0");
        assert_eq!(format_dtr(0.0), "0.0");
        assert_eq!(format_dtr(-0.0), "0.0");
        assert_eq!(format_dtr(0.1), "0.1");
        assert_eq!(format_dtr(f32::NAN), "0.0");
        assert_eq!(format_dtr_value(Some(1.5), RaidableState::Caution), "1.5");
        assert_eq!(format_dtr_value(None, RaidableState::Max), "MAX");
        assert_eq!(format_dtr_value(None, RaidableState::Frozen), "FREEZE");
        assert_eq!(format_dtr_value(None, RaidableState::Unknown), "");
    }

    #[test]
    fn colour_codes_strip_for_legacy_and_section_signs() {
        assert_eq!(strip_colour_codes("§bFrost§r §7| §fNotch"), "Frost | Notch");
        assert_eq!(strip_colour_codes("&aGreen &lBold&r"), "Green Bold");
        assert_eq!(strip_colour_codes("A\u{0007}B"), "A B");
        assert_eq!(strip_colour_codes("AT&T keeps &x"), "AT&T keeps &x");
    }

    #[test]
    fn tab_pipe_shape_with_dtr_and_lives() {
        let e = parse_tab_entry("§bAstralMC §7| §fNotch §7| §a1.5").unwrap();
        assert_eq!(e.player, "Notch");
        assert_eq!(e.faction, "AstralMC");
        assert_eq!(e.dtr, Some(1.5));
        assert_eq!(e.lives, None);
        assert_eq!(e.raidable_state, RaidableState::Safe);

        let e = parse_tab_entry("Frost | Alex").unwrap();
        assert_eq!(e.player, "Alex");
        assert_eq!(e.faction, "Frost");
        assert_eq!(e.dtr, None);
        assert_eq!(e.raidable_state, RaidableState::Unknown);

        let e = parse_tab_entry("Frost | Steve | 3.0 | 3").unwrap();
        assert_eq!(e.dtr, Some(3.0));
        assert_eq!(e.lives, Some(3));
        assert_eq!(e.raidable_state, RaidableState::Safe);

        let e = parse_tab_entry("Frost | Alex | MAX").unwrap();
        assert_eq!(e.dtr, None);
        assert_eq!(e.raidable_state, RaidableState::Max);

        let e = parse_tab_entry("Frost | Bob | FREEZE").unwrap();
        assert_eq!(e.dtr, None);
        assert_eq!(e.raidable_state, RaidableState::Frozen);

        let e = parse_tab_entry("The Faction | Player_1 0.0").unwrap();
        assert_eq!(e.faction, "The Faction");
        assert_eq!(e.player, "Player_1");
        assert_eq!(e.dtr, Some(0.0));
        assert_eq!(e.raidable_state, RaidableState::Raidable);

        let e = parse_tab_entry("Frost | Player | 1.5 | 3").unwrap();
        assert_eq!(e.dtr, Some(1.5));
        assert_eq!(e.lives, Some(3));
        assert_eq!(e.raidable_state, RaidableState::Safe);
    }

    #[test]
    fn tab_bracket_shape_variants() {
        let e = parse_tab_entry("[Astral] Notch").unwrap();
        assert_eq!(e.faction, "Astral");
        assert_eq!(e.player, "Notch");
        assert_eq!(e.dtr, None);
        assert_eq!(e.raidable_state, RaidableState::Unknown);

        let e = parse_tab_entry("§d[§bVelt§d] §fSteve §7[§a3.0§7]").unwrap();
        assert_eq!(e.faction, "Velt");
        assert_eq!(e.player, "Steve");
        assert_eq!(e.dtr, Some(3.0));
        assert_eq!(e.raidable_state, RaidableState::Safe);

        let e = parse_tab_entry("[Hydra] Herobrine 0.0").unwrap();
        assert_eq!(e.raidable_state, RaidableState::Raidable);
        assert_eq!(e.dtr, Some(0.0));

        let e = parse_tab_entry("[Hydra] Herobrine (1.0)").unwrap();
        assert_eq!(e.dtr, Some(1.0));
        assert_eq!(e.raidable_state, RaidableState::Caution);

        let e = parse_tab_entry("[Astral] Notch | MAX").unwrap();
        assert_eq!(e.raidable_state, RaidableState::Max);

        let e = parse_tab_entry("[Astral] Notch | 1.5 | 3").unwrap();
        assert_eq!(e.dtr, Some(1.5));
        assert_eq!(e.lives, Some(3));

        let e = parse_tab_entry("[Big Faction Name] Alex 1.5 3").unwrap();
        assert_eq!(e.faction, "Big Faction Name");
        assert_eq!(e.player, "Alex");
        assert_eq!(e.dtr, Some(1.5));
        assert_eq!(e.lives, Some(3));

        let e = parse_tab_entry("[Frost] §fAlex §7| §cFREEZE").unwrap();
        assert_eq!(e.player, "Alex");
        assert_eq!(e.raidable_state, RaidableState::Frozen);
    }

    #[test]
    fn tab_malformed_lines_are_skipped() {
        for bad in [
            "",
            "   ",
            "Frost |",
            "| Player",
            "[] Player",
            "[Frost]",
            "plain chat line",
            "Frost",
        ] {
            assert!(parse_tab_entry(bad).is_none(), "expected none for {bad:?}");
        }
        let e = parse_tab_entry("[Faction] Player | soon").unwrap();
        assert_eq!(e.player, "Player");
        assert_eq!(e.dtr, None);
        assert_eq!(e.raidable_state, RaidableState::Unknown);
        let e = parse_tab_entry("Frost | Player | soon").unwrap();
        assert_eq!(e.player, "Player");
        assert_eq!(e.dtr, None);
        assert_eq!(e.raidable_state, RaidableState::Unknown);

        let roster = HcfRoster::parse_tab_lines([
            "§bAstralMC §7| §fNotch §7| §a1.5",
            "§c§m---------",
            "Frost |",
            "§d[§bVelt§d] §fSteve §7[§a3.0§7]",
        ]);
        assert_eq!(roster.entries.len(), 2);
        assert_eq!(roster.entries[0].player, "Notch");
        assert_eq!(roster.entries[1].player, "Steve");
    }

    #[test]
    fn tab_duplicates_last_wins_and_cap_enforced() {
        let roster = HcfRoster::parse_tab_lines([
            "Frost | Alex | 1.5 | 3",
            "§bVelt §7| §fSteve §7| §a2.0",
            "§bFrost§r | §f§lAlex§r | §c0.0 | 1",
        ]);
        assert_eq!(roster.entries.len(), 2);
        let alex = roster.find_name("Alex").unwrap();
        assert_eq!(alex.faction, "Frost");
        assert_eq!(alex.dtr, Some(0.0));
        assert_eq!(alex.lives, Some(1));
        assert_eq!(alex.raidable_state, RaidableState::Raidable);

        let lines: Vec<String> = (0..80).map(|i| format!("CapFaction | Player{i}")).collect();
        let mut capped = HcfRoster::parse_tab_lines(lines);
        assert_eq!(capped.entries.len(), MAX_ROSTER_ENTRIES);
        assert!(capped.find_name("Player0").is_some());
        assert!(capped.find_name("Player63").is_some());
        assert!(capped.find_name("Player64").is_none());
        assert!(capped.find_name("Player79").is_none());

        // Duplicate updates still land when the roster is full.
        let update = parse_tab_entry("CapFaction | Player0 | 0.0").unwrap();
        assert!(capped.upsert(update));
        assert_eq!(capped.entries.len(), MAX_ROSTER_ENTRIES);
        assert_eq!(capped.find_name("player0").unwrap().raidable_state, RaidableState::Raidable);
        let extra = parse_tab_entry("CapFaction | Overflow").unwrap();
        assert!(!capped.upsert(extra));
        assert_eq!(capped.entries.len(), MAX_ROSTER_ENTRIES);
    }

    #[test]
    fn roster_lookup_by_name_and_uuid_colour_code_aware() {
        let mut roster = HcfRoster::parse_tab_lines([
            "§bFrost§r | §fNotch §7| §a1.5",
            "§d[§bVelt§d] §fAlex §7[§a3.0§7]",
            "§bFrost§r | §fNotch §7| §c0.0 | 2",
        ]);
        let uuid = "069a79f4-44e9-4726-a5be-fca90e38a75e";
        assert!(roster.bind_uuid("§bNotch§r", "069A79F4-44E9-4726-A5BE-FCA90E38A75E"));
        assert_eq!(roster.find_name("§bNOTCH§r").unwrap().faction, "Frost");
        assert_eq!(roster.find_name("§bNOTCH§r").unwrap().lives, Some(2));
        assert_eq!(roster.lookup("069A79F444E94726A5BEFCA90E38A75E").unwrap().player, "Notch");
        assert_eq!(roster.find_uuid(&format!("{{{uuid}}}")).unwrap().uuid.as_deref(), Some(uuid));
        assert_eq!(roster.lookup("§bNotch").unwrap().player, "Notch");
        assert!(roster.lookup("Alex").is_some());
        assert!(roster.find_uuid(uuid).is_some());
        assert!(roster.bind_uuid("Missing", uuid) == false);
        assert!(roster.bind_uuid("Alex", "not-a-uuid") == false);
        assert!(roster.find_name("").is_none());
        assert!(roster.find_name("missing").is_none());
        assert!(roster.find_uuid("bad").is_none());
        assert!(roster.lookup("00000000-0000-0000-0000-000000000000").is_none());
        assert_eq!(normalize_uuid("069A79F444E94726A5BEFCA90E38A75E").as_deref(), Some(uuid));
        assert_eq!(normalize_uuid("nope"), None);
    }

    #[test]
    fn roster_members_of_and_wire_rows() {
        let mut roster = HcfRoster::parse_tab_lines([
            "§bFrost§r | §fNotch §7| §a1.5",
            "§d[§bVelt§d] §fAlex §7[§aMAX§7]",
            "Frost | Steve | 0.0 | 3",
        ]);
        let frost = roster.members_of("§bfrost§r");
        assert_eq!(frost.len(), 2);
        assert_eq!(frost[0].player, "Notch");
        assert_eq!(frost[1].player, "Steve");
        assert!(roster.is_member("§bNOTCH§r", "FROST"));
        assert!(!roster.is_member("Alex", "Frost"));
        assert!(roster.members_of("").is_empty());

        assert!(roster.bind_uuid("Notch", "069a79f444e94726a5befca90e38a75e"));
        let rows = roster.wire_rows();
        assert_eq!(rows.len(), 3);
        assert_eq!(rows[0], "Notch|Frost|1.5||safe");
        assert_eq!(rows[1], "Alex|Velt|MAX||max");
        assert_eq!(rows[2], "Steve|Frost|0.0|3|raidable");
        assert_eq!(roster.entries[0].wire_row(), rows[0]);
    }

    #[test]
    fn sidebar_realistic_sample_parses_all_fields() {
        let sidebar = parse_sidebar_lines([
            "§7§m----------------",
            "§6§lAstralMC",
            "§7Faction: §bDread",
            "§7DTR: §a1.5§7/§c3.0",
            "§7Lives: §f3",
            "§7Balance: §a$12,345.50",
            "§7Focus: §fSteve",
            "§7Rally: §f100, 64, -200",
            "§7KOTH: §eAstralMC",
        ]);
        assert_eq!(sidebar.faction.as_deref(), Some("Dread"));
        assert_eq!(sidebar.dtr, Some(1.5));
        assert_eq!(sidebar.dtr_max, Some(3.0));
        assert_eq!(sidebar.raidable_state, RaidableState::Safe);
        assert_eq!(sidebar.lives, Some(3));
        assert_eq!(sidebar.balance, Some(12_345.5));
        assert_eq!(sidebar.focus.as_deref(), Some("Steve"));
        assert_eq!(sidebar.rally.as_deref(), Some("100, 64, -200"));
        assert_eq!(sidebar.koth.as_deref(), Some("AstralMC"));
    }

    #[test]
    fn sidebar_alt_separators_states_and_missing_values() {
        let sidebar = parse_sidebar_lines([
            "  • Faction » Frost",
            "  DTR » MAX",
            "  Lives » 0",
            "  Balance » 12.5k",
            "  Focus » None",
            "  Rally » Not set",
            "  KOTH » 12m 30s",
        ]);
        assert_eq!(sidebar.faction.as_deref(), Some("Frost"));
        assert_eq!(sidebar.dtr, None);
        assert_eq!(sidebar.raidable_state, RaidableState::Max);
        assert_eq!(sidebar.lives, Some(0));
        assert_eq!(sidebar.balance, Some(12_500.0));
        assert_eq!(sidebar.focus, None);
        assert_eq!(sidebar.rally, None);
        assert_eq!(sidebar.koth.as_deref(), Some("12m 30s"));

        let frozen = parse_sidebar_lines(["Faction > Ice", "DTR: FREEZE", "Lives: 4"]);
        assert_eq!(frozen.faction.as_deref(), Some("Ice"));
        assert_eq!(frozen.dtr, None);
        assert_eq!(frozen.raidable_state, RaidableState::Frozen);
        assert_eq!(frozen.lives, Some(4));

        let raidable = parse_sidebar_lines(["DTR: 0.0", "Focus: ", "Rally: N/A"]);
        assert_eq!(raidable.dtr, Some(0.0));
        assert_eq!(raidable.raidable_state, RaidableState::Raidable);
        assert_eq!(raidable.focus, None);
        assert_eq!(raidable.rally, None);
        assert_eq!(raidable.faction, None);

        let missing = parse_sidebar_lines(["Faction: Wild", "Random sidebar line"]);
        assert_eq!(missing.faction.as_deref(), Some("Wild"));
        assert_eq!(missing.dtr, None);
        assert_eq!(missing.raidable_state, RaidableState::Unknown);
        assert_eq!(missing.lives, None);
        assert_eq!(missing.balance, None);

        let none_marker = parse_sidebar_lines(["Faction: None", "DTR: -", "Lives: N/A"]);
        assert_eq!(none_marker.faction, None);
        assert_eq!(none_marker.dtr, None);
        assert_eq!(none_marker.raidable_state, RaidableState::Unknown);
        assert_eq!(none_marker.lives, None);
    }

    #[test]
    fn sidebar_multiline_koth_header_and_apply_line() {
        let sidebar = parse_sidebar_lines(["KOTH", "AstralMC", "12m"]);
        assert_eq!(sidebar.koth.as_deref(), Some("AstralMC"));

        let sidebar = parse_sidebar_lines(["Faction", "", "DTR: nope"]);
        assert_eq!(sidebar.faction, None);
        assert_eq!(sidebar.dtr, None);
        assert_eq!(sidebar.raidable_state, RaidableState::Unknown);

        let mut sidebar = HcfSidebar::default();
        assert!(!sidebar.apply_line("not a label"));
        assert!(!sidebar.apply_line("Faction"));
        assert!(sidebar.apply_line("Faction: Dread"));
        assert_eq!(sidebar.faction.as_deref(), Some("Dread"));
        let many: Vec<String> = (0..40).map(|i| format!("Focus: P{i}")).collect();
        let capped = parse_sidebar_lines(many);
        assert_eq!(capped.focus.as_deref(), Some("P31"));
    }

    #[test]
    fn money_parser_covers_currency_and_suffixes() {
        assert_eq!(parse_money("$12,345.50"), Some(12_345.5));
        assert_eq!(parse_money("12.5k"), Some(12_500.0));
        assert_eq!(parse_money("1.2m"), Some(1_200_000.0));
        assert_eq!(parse_money("3b"), Some(3_000_000_000.0));
        assert_eq!(parse_money("Balance: None"), None);
        assert_eq!(parse_money("$"), None);
        assert_eq!(parse_money("abc"), None);
        assert_eq!(parse_money("NaN"), None);
        assert_eq!(parse_money(""), None);
    }

    #[test]
    fn config_and_roster_serde_are_bounded() {
        let default: HcfConfig = serde_json::from_str("{}").unwrap();
        assert_eq!(default, HcfConfig::default());
        assert!(default.enabled && default.show_nametag && default.show_self_hud);
        assert_eq!(default.entry_cap(), MAX_ROSTER_ENTRIES);

        let config = HcfConfig::from_json(r#"{"enabled":false,"maxEntries":999,"maxDtr":0}"#).unwrap();
        assert!(!config.enabled);
        assert!(config.show_nametag);
        assert_eq!(config.max_entries, MAX_ROSTER_ENTRIES);
        assert_eq!(config.max_dtr, DEFAULT_MAX_DTR);
        let round = HcfConfig::from_json(&config.to_json().unwrap()).unwrap();
        assert_eq!(round, config);

        let tiny = HcfConfig::from_json(r#"{"maxEntries":0,"maxDtr":5.5}"#).unwrap();
        assert_eq!(tiny.max_entries, 1);
        assert_eq!(tiny.max_dtr, 5.5);

        let mut roster = HcfRoster::parse_tab_lines([
            "Frost | Notch | 1.5 | 3",
            "[Velt] Alex 3.0",
        ]);
        assert!(roster.bind_uuid("Notch", "069a79f444e94726a5befca90e38a75e"));
        let json = roster.to_json().unwrap();
        let back = HcfRoster::from_json(&json).unwrap();
        assert_eq!(back, roster);
        assert_eq!(back.find_uuid("069a79f444e94726a5befca90e38a75e").unwrap().player, "Notch");

        let rows: Vec<String> = (0..70)
            .map(|i| format!(r#"{{"player":"P{i}","faction":"F"}}"#))
            .collect();
        let raw = format!(r#"{{"entries":[{}]}}"#, rows.join(","));
        let loaded = HcfRoster::from_json(&raw).unwrap();
        assert_eq!(loaded.entries.len(), MAX_ROSTER_ENTRIES);
        assert!(loaded.find_name("P63").is_some());
        assert!(loaded.find_name("P64").is_none());

        let sidebar = parse_sidebar_lines(["Faction: Dread", "DTR: 1.5/3.0", "Lives: 2"]);
        let sidebar_json = serde_json::to_string(&sidebar).unwrap();
        let sidebar_back: HcfSidebar = serde_json::from_str(&sidebar_json).unwrap();
        assert_eq!(sidebar_back, sidebar);
    }
}
