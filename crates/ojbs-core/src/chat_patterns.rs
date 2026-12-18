//! Lunar chat pattern engine: load, compile and match Lunar's chat regex files.
//!
//! Shared by the agent's chat hooks and by tests: no Windows, no game state, std only.
//!
//! ## Real file shapes (verified against the harvest in `research/17/lunar-harvest`)
//!
//! - `waypoint-patterns.json`: flat map `name -> regex` (`coordinates`, `hcf`), named
//!   coordinate groups `(?<x>...)`, `(?<y>...)`, `(?<z>...)`.
//! - `user-message-patterns.json`: flat map `name -> regex` (vanilla, hypixel, whispers),
//!   named groups `username`, `contents`, `rank`, ...
//! - `kill-sound-chat-patterns.json`: array of `{name, patterns: [regex], type, gameTypes}`;
//!   the regexes are templates with literal `<target>` / `<username>` placeholders that the
//!   client substitutes before matching.
//! - `profanity_filter.json`: `{regex: {normal: [regex], high: [regex]}, words: {...}}`; only
//!   the `regex` section is patterns, `words` is a plain word list.
//!
//! [`PatternSet`] accepts all of those plus a bare array of pattern strings or
//! [`ChatPattern`] objects and the `{patterns: [...]}` wrapper.
//!
//! ## Regex subset
//!
//! The workspace has no regex crate (offline deps, none vendored), so this module carries a
//! small bounded backtracking matcher for exactly the subset the Lunar files use:
//!
//! - literals, `.`, escapes (`\n \r \t`, identity escapes such as `\. \+ \$ \- \<`)
//! - classes `[abc]`, `[a-z]`, `[^...]`, with `\d \w \s \D \W \S` (ASCII definitions)
//! - groups `(...)`, `(?:...)`, `(?<name>...)`; alternation `|`
//! - quantifiers `* + ? {n} {n,} {n,m}` and their lazy `?` forms
//! - anchors `^ $`, word boundaries `\b \B`
//!
//! Rejected with an error rather than mis-matched: lookaround, backreferences, inline
//! flags, `\p{...}` property classes. Matching runs under a step budget
//! ([`MAX_MATCH_STEPS`]): a pathological pattern fails closed (no match) instead of hanging.

use std::fmt;
use std::fs;
use std::io;
use std::path::Path;

use serde::de::{self, Deserializer, SeqAccess, Visitor};
use serde::ser::Serializer;
use serde::{Deserialize, Serialize};

/// Most patterns any one [`PatternSet`] will hold.
pub const MAX_PATTERNS: usize = 512;
/// Longest regex text accepted, in chars.
pub const MAX_REGEX_CHARS: usize = 1024;
/// Chat lines longer than this are truncated before matching, in chars.
pub const MAX_TEXT_CHARS: usize = 4096;
/// Longest label [`sanitize_label`] returns, in chars.
pub const MAX_LABEL_CHARS: usize = 64;
/// Backtracking steps per pattern per line. Exhaustion means "no match", never a hang.
pub const MAX_MATCH_STEPS: usize = 100_000;
/// Largest quantifier bound the compiler expands (`{1,50}` is fine, `{0,99999}` is not).
const MAX_REPEAT: usize = 1000;
/// Largest compiled program, in instructions.
const MAX_PROGRAM: usize = 20_000;

// ---------------------------------------------------------------------------
// Types
// ---------------------------------------------------------------------------

/// What a pattern is for. Unknown values round-trip through [`PatternKind::Other`].
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PatternKind {
    Waypoint,
    KillSound,
    UserMessage,
    Other(String),
}

impl PatternKind {
    /// The wire name: `waypoint`, `kill_sound`, `user_message`, or the `Other` payload.
    pub fn name(&self) -> &str {
        match self {
            PatternKind::Waypoint => "waypoint",
            PatternKind::KillSound => "kill_sound",
            PatternKind::UserMessage => "user_message",
            PatternKind::Other(name) => name,
        }
    }

    /// Tolerant parse: case, spaces, dashes and a few aliases all fold to the same kind.
    pub fn parse(value: &str) -> Self {
        let trimmed = value.trim();
        let normalized = trimmed.to_ascii_lowercase().replace(['-', ' '], "_");
        match normalized.as_str() {
            "" => PatternKind::Other(String::new()),
            "waypoint" | "waypoints" | "waypoint_pattern" | "coord" | "coords" | "coordinates" => {
                PatternKind::Waypoint
            }
            "kill" | "kill_sound" | "killsound" | "kill_sound_chat" | "death" => {
                PatternKind::KillSound
            }
            "user_message" | "usermessage" | "chat" | "chat_message" | "message" => {
                PatternKind::UserMessage
            }
            _ => PatternKind::Other(trimmed.to_string()),
        }
    }
}

impl Default for PatternKind {
    fn default() -> Self {
        PatternKind::Other(String::new())
    }
}

impl fmt::Display for PatternKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

impl Serialize for PatternKind {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.name())
    }
}

impl<'de> Deserialize<'de> for PatternKind {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        Ok(PatternKind::parse(&text))
    }
}

/// One loaded pattern: the original regex text plus what its groups mean.
///
/// `group_coords` / `group_label` are capture group indices (`0` = whole match). They are
/// resolved at load time, so matching never parses a name again.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ChatPattern {
    pub regex: String,
    pub kind: PatternKind,
    pub group_coords: Option<[usize; 3]>,
    pub group_label: Option<usize>,
}

impl Default for ChatPattern {
    fn default() -> Self {
        Self {
            regex: String::new(),
            kind: PatternKind::default(),
            group_coords: None,
            group_label: None,
        }
    }
}

impl ChatPattern {
    /// Convenience constructor for a plain regex with no group wiring.
    pub fn new(regex: impl Into<String>, kind: PatternKind) -> Self {
        Self { regex: regex.into(), kind, ..Self::default() }
    }
}

impl<'de> Deserialize<'de> for ChatPattern {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let raw = RawPattern::deserialize(deserializer)?;
        let entry = raw_to_entry(raw, None);
        resolve_entry(entry, 0).map_err(de::Error::custom)
    }
}

/// A hit from [`PatternSet::matches`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatMatch {
    /// Index into the set that produced the hit.
    pub pattern_index: usize,
    pub kind: PatternKind,
    /// Parsed coordinate groups, when the pattern wires them and all three parse.
    pub coords: Option<[i32; 3]>,
    /// Sanitized label group, when the pattern wires one and it participated.
    pub label: Option<String>,
    /// The whole match (group 0), exactly as it appears in the line.
    pub whole: String,
}

/// Why a pattern file could not be loaded.
#[derive(Debug)]
pub enum PatternError {
    Io(io::Error),
    Json(serde_json::Error),
    TooManyPatterns { count: usize, max: usize },
    RegexTooLong { index: usize, chars: usize, max: usize },
    InvalidRegex { index: usize, regex: String, message: String },
    GroupOutOfRange { index: usize, group: usize, groups: usize },
    MissingGroupName { index: usize, name: String },
}

impl fmt::Display for PatternError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PatternError::Io(e) => write!(f, "io error: {e}"),
            PatternError::Json(e) => write!(f, "malformed pattern json: {e}"),
            PatternError::TooManyPatterns { count, max } => {
                write!(f, "{count} patterns exceeds the cap of {max}")
            }
            PatternError::RegexTooLong { index, chars, max } => {
                write!(f, "pattern {index}: regex is {chars} chars, cap is {max}")
            }
            PatternError::InvalidRegex { index, regex, message } => {
                write!(f, "pattern {index}: invalid regex {regex:?}: {message}")
            }
            PatternError::GroupOutOfRange { index, group, groups } => write!(
                f,
                "pattern {index}: group {group} out of range (regex has {groups} capture groups)"
            ),
            PatternError::MissingGroupName { index, name } => {
                write!(f, "pattern {index}: no group named {name:?}")
            }
        }
    }
}

impl std::error::Error for PatternError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            PatternError::Io(e) => Some(e),
            PatternError::Json(e) => Some(e),
            _ => None,
        }
    }
}

impl From<io::Error> for PatternError {
    fn from(value: io::Error) -> Self {
        PatternError::Io(value)
    }
}

impl From<serde_json::Error> for PatternError {
    fn from(value: serde_json::Error) -> Self {
        PatternError::Json(value)
    }
}

/// Loaded, compiled patterns. Compilation happens once, in [`PatternSet::load`] /
/// [`PatternSet::from_json`] / [`PatternSet::from_patterns`]; matching is read-only.
#[derive(Debug, Clone, Default)]
pub struct PatternSet {
    patterns: Vec<CompiledPattern>,
}

#[derive(Debug, Clone)]
struct CompiledPattern {
    pattern: ChatPattern,
    regex: Regex,
}

impl PatternSet {
    /// Load a Lunar pattern JSON file. The file name selects the default kind
    /// (`waypoint`, `kill-sound`, `user-message`, `profanity`), explicit `kind` fields win.
    pub fn load(path: impl AsRef<Path>) -> Result<Self, PatternError> {
        let path = path.as_ref();
        let text = fs::read_to_string(path)?;
        let hint = kind_hint_for_path(path);
        Self::from_json_with_hint(&text, hint)
    }

    /// Load patterns from JSON text, with no file-name kind hint.
    pub fn from_json(text: &str) -> Result<Self, PatternError> {
        Self::from_json_with_hint(text, None)
    }

    fn from_json_with_hint(text: &str, hint: Option<PatternKind>) -> Result<Self, PatternError> {
        let text = text.strip_prefix('\u{feff}').unwrap_or(text);
        let root: serde_json::Value = serde_json::from_str(text)?;
        let mut entries = Vec::new();
        walk_json(&root, hint.as_ref(), &mut entries);
        if entries.len() > MAX_PATTERNS {
            return Err(PatternError::TooManyPatterns { count: entries.len(), max: MAX_PATTERNS });
        }
        let mut patterns = Vec::with_capacity(entries.len());
        for (index, entry) in entries.into_iter().enumerate() {
            patterns.push(resolve_entry(entry, index)?);
        }
        Self::from_patterns(patterns)
    }

    /// Compile already-shaped patterns. Caps and regex validity are enforced here.
    pub fn from_patterns(patterns: Vec<ChatPattern>) -> Result<Self, PatternError> {
        if patterns.len() > MAX_PATTERNS {
            return Err(PatternError::TooManyPatterns { count: patterns.len(), max: MAX_PATTERNS });
        }
        let mut compiled = Vec::with_capacity(patterns.len());
        for (index, pattern) in patterns.into_iter().enumerate() {
            let chars = pattern.regex.chars().count();
            if chars > MAX_REGEX_CHARS {
                return Err(PatternError::RegexTooLong { index, chars, max: MAX_REGEX_CHARS });
            }
            let regex = Regex::parse(&pattern.regex).map_err(|message| {
                PatternError::InvalidRegex { index, regex: pattern.regex.clone(), message }
            })?;
            compiled.push(CompiledPattern { pattern, regex });
        }
        Ok(Self { patterns: compiled })
    }

    /// Every pattern that matches `line`, in load order. Lines over [`MAX_TEXT_CHARS`] are
    /// truncated first (char-boundary safe).
    pub fn matches(&self, line: &str) -> Vec<ChatMatch> {
        let text: Vec<char> = line.chars().take(MAX_TEXT_CHARS).collect();
        let mut hits = Vec::new();
        for (index, compiled) in self.patterns.iter().enumerate() {
            let Some(captures) = compiled.regex.find(&text) else {
                continue;
            };
            let pattern = &compiled.pattern;
            let coords = pattern.group_coords.and_then(|groups| {
                let x = captures.group_text(groups[0], &text).and_then(|s| parse_coord(&s))?;
                let y = captures.group_text(groups[1], &text).and_then(|s| parse_coord(&s))?;
                let z = captures.group_text(groups[2], &text).and_then(|s| parse_coord(&s))?;
                Some([x, y, z])
            });
            let label = pattern
                .group_label
                .and_then(|group| captures.group_text(group, &text))
                .map(|text| sanitize_label(&text))
                .filter(|label| !label.is_empty());
            hits.push(ChatMatch {
                pattern_index: index,
                kind: pattern.kind.clone(),
                coords,
                label,
                whole: captures.group_text(0, &text).unwrap_or_default(),
            });
        }
        hits
    }

    pub fn patterns(&self) -> Vec<&ChatPattern> {
        self.patterns.iter().map(|compiled| &compiled.pattern).collect()
    }

    pub fn len(&self) -> usize {
        self.patterns.len()
    }

    pub fn is_empty(&self) -> bool {
        self.patterns.is_empty()
    }
}

// ---------------------------------------------------------------------------
// JSON loading
// ---------------------------------------------------------------------------

/// One pattern before group names are resolved to indices.
#[derive(Debug, Clone)]
struct Entry {
    regex: String,
    kind: PatternKind,
    group_coords: Option<GroupCoordsSel>,
    group_label: Option<GroupSel>,
}

/// Tolerant standalone pattern shape: a bare regex string or a spec object.
#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
enum RawPattern {
    Regex(String),
    Spec(RawSpec),
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
struct RawSpec {
    #[serde(alias = "pattern", alias = "expression", alias = "regexp")]
    regex: Option<String>,
    #[serde(alias = "patternKind", alias = "pattern_kind")]
    kind: Option<PatternKind>,
    #[serde(alias = "groupCoords", alias = "coords", alias = "coordinateGroups", alias = "groups")]
    group_coords: Option<GroupCoordsSel>,
    #[serde(alias = "groupLabel", alias = "labelGroup", alias = "label_group")]
    group_label: Option<GroupSel>,
    name: Option<String>,
}

/// A capture group named either by number or by `(?<name>...)`.
#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
enum GroupSel {
    Number(usize),
    Name(String),
}

/// The three coordinate groups (x, y, z), as `[1,2,3]`, `["x","y","z"]` or `"x,y,z"`.
#[derive(Debug, Clone)]
struct GroupCoordsSel([GroupSel; 3]);

impl<'de> Deserialize<'de> for GroupCoordsSel {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct CoordsVisitor;

        impl<'de> Visitor<'de> for CoordsVisitor {
            type Value = GroupCoordsSel;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("three group selectors as an array or as a \"x,y,z\" string")
            }

            fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Self::Value, A::Error> {
                let x = seq.next_element::<GroupSel>()?.ok_or_else(|| de::Error::invalid_length(0, &self))?;
                let y = seq.next_element::<GroupSel>()?.ok_or_else(|| de::Error::invalid_length(1, &self))?;
                let z = seq.next_element::<GroupSel>()?.ok_or_else(|| de::Error::invalid_length(2, &self))?;
                Ok(GroupCoordsSel([x, y, z]))
            }

            fn visit_str<E: de::Error>(self, value: &str) -> Result<Self::Value, E> {
                let parts: Vec<&str> = value
                    .split(|c: char| c == ',' || c.is_whitespace())
                    .filter(|part| !part.is_empty())
                    .collect();
                if parts.len() != 3 {
                    return Err(E::custom("expected three group selectors"));
                }
                let mut selectors = Vec::with_capacity(3);
                for part in parts {
                    selectors.push(match part.parse::<usize>() {
                        Ok(number) => GroupSel::Number(number),
                        Err(_) => GroupSel::Name(part.to_string()),
                    });
                }
                Ok(GroupCoordsSel([
                    selectors[0].clone(),
                    selectors[1].clone(),
                    selectors[2].clone(),
                ]))
            }
        }

        deserializer.deserialize_any(CoordsVisitor)
    }
}

fn raw_to_entry(raw: RawPattern, hint: Option<&PatternKind>) -> Entry {
    match raw {
        RawPattern::Regex(regex) => Entry {
            regex,
            kind: hint.cloned().unwrap_or_default(),
            group_coords: None,
            group_label: None,
        },
        RawPattern::Spec(spec) => {
            let kind = spec
                .kind
                .or_else(|| hint.cloned())
                .or_else(|| spec.name.map(PatternKind::Other))
                .unwrap_or_default();
            Entry {
                regex: spec.regex.unwrap_or_default(),
                kind,
                group_coords: spec.group_coords,
                group_label: spec.group_label,
            }
        }
    }
}

fn resolve_entry(entry: Entry, index: usize) -> Result<ChatPattern, PatternError> {
    let chars = entry.regex.chars().count();
    if chars > MAX_REGEX_CHARS {
        return Err(PatternError::RegexTooLong { index, chars, max: MAX_REGEX_CHARS });
    }
    let regex = Regex::parse(&entry.regex).map_err(|message| PatternError::InvalidRegex {
        index,
        regex: entry.regex.clone(),
        message,
    })?;
    let group_coords = match entry.group_coords {
        Some(selectors) => Some([
            resolve_group(&regex, index, &selectors.0[0])?,
            resolve_group(&regex, index, &selectors.0[1])?,
            resolve_group(&regex, index, &selectors.0[2])?,
        ]),
        None => auto_coords(&regex, &entry.kind),
    };
    let group_label = match entry.group_label {
        Some(selector) => Some(resolve_group(&regex, index, &selector)?),
        None => auto_label(&regex),
    };
    Ok(ChatPattern { regex: entry.regex, kind: entry.kind, group_coords, group_label })
}

fn resolve_group(regex: &Regex, index: usize, selector: &GroupSel) -> Result<usize, PatternError> {
    match selector {
        GroupSel::Number(number) => {
            if *number > regex.groups {
                Err(PatternError::GroupOutOfRange { index, group: *number, groups: regex.groups })
            } else {
                Ok(*number)
            }
        }
        GroupSel::Name(name) => regex
            .group_index_by_name(name)
            .ok_or_else(|| PatternError::MissingGroupName { index, name: name.clone() }),
    }
}

/// Lunar's waypoint patterns name their groups `x`/`y`/`z`; a hint of `Waypoint` also
/// accepts an unnamed three-group regex.
fn auto_coords(regex: &Regex, kind: &PatternKind) -> Option<[usize; 3]> {
    if let (Some(x), Some(y), Some(z)) = (
        regex.group_index_by_name("x"),
        regex.group_index_by_name("y"),
        regex.group_index_by_name("z"),
    ) {
        return Some([x, y, z]);
    }
    if *kind == PatternKind::Waypoint && regex.groups == 3 {
        return Some([1, 2, 3]);
    }
    None
}

fn auto_label(regex: &Regex) -> Option<usize> {
    ["label", "name", "username"].iter().find_map(|name| regex.group_index_by_name(name))
}

/// Walk any supported JSON shape into a flat entry list.
fn walk_json(root: &serde_json::Value, hint: Option<&PatternKind>, out: &mut Vec<Entry>) {
    use serde_json::Value;
    match root {
        Value::Array(items) => {
            for item in items {
                walk_entry(item, hint, out);
            }
        }
        Value::Object(map) => {
            if let Some(patterns) = map.get("patterns") {
                let group_kind = map
                    .get("kind")
                    .and_then(Value::as_str)
                    .map(PatternKind::parse)
                    .or_else(|| hint.cloned())
                    .or_else(|| {
                        map.get("name").and_then(Value::as_str).map(|n| PatternKind::Other(n.to_string()))
                    });
                walk_patterns(patterns, group_kind.as_ref(), out);
            } else if let Some(regex) = map.get("regex") {
                match regex {
                    Value::Object(categories) => {
                        // profanity_filter.json: {regex: {normal: [...], high: [...]}}
                        for (category, value) in categories {
                            let kind = PatternKind::Other(format!("profanity:{category}"));
                            walk_patterns(value, Some(&kind), out);
                        }
                    }
                    other => walk_patterns(other, hint, out),
                }
            } else {
                // Flat map: {name: regex} or {name: [regex, ...]}.
                for (name, value) in map {
                    let entry_hint =
                        hint.cloned().unwrap_or_else(|| PatternKind::Other(name.clone()));
                    walk_patterns(value, Some(&entry_hint), out);
                }
            }
        }
        Value::String(regex) => out.push(Entry {
            regex: regex.clone(),
            kind: hint.cloned().unwrap_or_default(),
            group_coords: None,
            group_label: None,
        }),
        _ => {}
    }
}

fn walk_patterns(value: &serde_json::Value, hint: Option<&PatternKind>, out: &mut Vec<Entry>) {
    use serde_json::Value;
    match value {
        Value::Array(items) => {
            for item in items {
                walk_entry(item, hint, out);
            }
        }
        Value::String(_) | Value::Object(_) => walk_entry(value, hint, out),
        _ => {}
    }
}

fn walk_entry(value: &serde_json::Value, hint: Option<&PatternKind>, out: &mut Vec<Entry>) {
    use serde_json::Value;
    match value {
        Value::String(regex) => out.push(Entry {
            regex: regex.clone(),
            kind: hint.cloned().unwrap_or_default(),
            group_coords: None,
            group_label: None,
        }),
        Value::Object(map) => {
            if map.contains_key("patterns") {
                walk_json(value, hint, out);
                return;
            }
            let has_regex = ["regex", "pattern", "expression", "regexp"]
                .iter()
                .any(|key| map.contains_key(*key));
            if !has_regex {
                return; // metadata object, not a pattern
            }
            match serde_json::from_value::<RawPattern>(value.clone()) {
                Ok(raw) => out.push(raw_to_entry(raw, hint)),
                Err(_) => {}
            }
        }
        Value::Array(items) => {
            for item in items {
                walk_entry(item, hint, out);
            }
        }
        _ => {}
    }
}

fn kind_hint_for_path(path: &Path) -> Option<PatternKind> {
    let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("").to_ascii_lowercase();
    if stem.contains("waypoint") {
        Some(PatternKind::Waypoint)
    } else if stem.contains("kill") {
        Some(PatternKind::KillSound)
    } else if stem.contains("user_message") || stem.contains("user-message") || stem.contains("chat")
    {
        Some(PatternKind::UserMessage)
    } else if stem.contains("profanity") {
        Some(PatternKind::Other("profanity".to_string()))
    } else {
        None
    }
}

// ---------------------------------------------------------------------------
// Label and coordinate helpers
// ---------------------------------------------------------------------------

/// Strip Minecraft colour/format codes (`§` plus the next char) and control characters,
/// trim, and cap at [`MAX_LABEL_CHARS`] chars.
pub fn sanitize_label(text: &str) -> String {
    let mut out = String::new();
    let mut count = 0;
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if c == '§' {
            chars.next();
            continue;
        }
        if c.is_control() {
            continue;
        }
        if count >= MAX_LABEL_CHARS {
            break;
        }
        out.push(c);
        count += 1;
    }
    out.trim().to_string()
}

/// Parse one coordinate capture: optional `X:`-style label, optional sign, decimal, then
/// floor to the block coordinate and clamp into `i32`. Empty, `-`, `.` or non-numeric text
/// yields `None` (the caller then reports no coordinates rather than a fake zero).
fn parse_coord(text: &str) -> Option<i32> {
    let mut value = text.trim().trim_end_matches([',', ';']).trim();
    if let Some(first) = value.chars().next() {
        if matches!(first, 'X' | 'x' | 'Y' | 'y' | 'Z' | 'z') {
            let rest = &value[first.len_utf8()..];
            if rest.starts_with(':') || rest.starts_with(' ') {
                value = rest.trim_start_matches(':').trim();
            }
        }
    }
    let parsed: f64 = value.parse().ok()?;
    if !parsed.is_finite() {
        return None;
    }
    let floored = parsed.floor();
    Some(floored.clamp(i32::MIN as f64, i32::MAX as f64) as i32)
}

// ---------------------------------------------------------------------------
// Bounded regex subset
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
struct Regex {
    prog: Vec<Inst>,
    groups: usize,
    /// Group names by group number; index 0 (whole match) is always `None`.
    names: Vec<Option<String>>,
    anchored: bool,
}

#[derive(Debug, Clone)]
enum Inst {
    Char(char),
    Any,
    Class(CharClass),
    Split(usize, usize),
    Jmp(usize),
    Save(usize),
    AssertStart,
    AssertEnd,
    WordBoundary(bool),
    Match,
}

#[derive(Debug, Clone)]
struct CharClass {
    negated: bool,
    items: Vec<ClassItem>,
}

#[derive(Debug, Clone)]
enum ClassItem {
    Char(char),
    Range(char, char),
    Digit(bool),
    Word(bool),
    Space(bool),
}

impl ClassItem {
    fn matches(&self, c: char) -> bool {
        match self {
            ClassItem::Char(want) => c == *want,
            ClassItem::Range(lo, hi) => *lo <= c && c <= *hi,
            ClassItem::Digit(negated) => c.is_ascii_digit() != *negated,
            ClassItem::Word(negated) => is_word_char(c) != *negated,
            ClassItem::Space(negated) => c.is_ascii_whitespace() != *negated,
        }
    }
}

impl CharClass {
    fn matches(&self, c: char) -> bool {
        let hit = self.items.iter().any(|item| item.matches(c));
        hit != self.negated
    }
}

fn is_word_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

fn word_boundary(text: &[char], pos: usize) -> bool {
    let before = pos > 0 && is_word_char(text[pos - 1]);
    let after = pos < text.len() && is_word_char(text[pos]);
    before != after
}

#[derive(Debug, Clone)]
enum Ast {
    Empty,
    Literal(char),
    Any,
    Class(CharClass),
    Start,
    End,
    WordBoundary(bool),
    Group(usize, Box<Ast>),
    Concat(Vec<Ast>),
    Alt(Vec<Ast>),
    Repeat { node: Box<Ast>, min: usize, max: Option<usize>, lazy: bool },
}

impl Regex {
    fn parse(text: &str) -> Result<Self, String> {
        let mut parser = Parser::new(text);
        let ast = parser.parse_alt()?;
        if parser.pos != parser.chars.len() {
            return Err(format!(
                "unexpected {:?} at char {}",
                parser.chars[parser.pos], parser.pos
            ));
        }
        let mut prog = vec![Inst::Save(0)];
        emit(&ast, &mut prog)?;
        prog.push(Inst::Save(1));
        prog.push(Inst::Match);
        let anchored = matches!(prog.get(1), Some(Inst::AssertStart));
        Ok(Regex { prog, groups: parser.groups, names: parser.names, anchored })
    }

    fn group_index_by_name(&self, name: &str) -> Option<usize> {
        self.names
            .iter()
            .enumerate()
            .find(|(_, entry)| entry.as_deref() == Some(name))
            .map(|(index, _)| index)
    }

    /// Leftmost match, with captures. `None` also means the step budget ran out.
    fn find(&self, text: &[char]) -> Option<Captures> {
        let mut budget = MAX_MATCH_STEPS;
        for start in 0..=text.len() {
            if self.anchored && start > 0 {
                break;
            }
            if let Some(captures) = self.run_at(text, start, &mut budget) {
                return Some(captures);
            }
            if budget == 0 {
                return None;
            }
        }
        None
    }

    fn run_at(&self, text: &[char], start: usize, budget: &mut usize) -> Option<Captures> {
        let mut slots: Vec<Option<usize>> = vec![None; 2 * (self.groups + 1)];
        let mut stack: Vec<(usize, usize, Vec<Option<usize>>)> = Vec::new();
        let mut pc = 0usize;
        let mut pos = start;
        loop {
            if *budget == 0 {
                return None;
            }
            *budget -= 1;
            let mut next: Option<(usize, usize)> = None;
            match &self.prog[pc] {
                Inst::Char(want) => {
                    if pos < text.len() && text[pos] == *want {
                        next = Some((pc + 1, pos + 1));
                    }
                }
                Inst::Any => {
                    if pos < text.len() {
                        next = Some((pc + 1, pos + 1));
                    }
                }
                Inst::Class(class) => {
                    if pos < text.len() && class.matches(text[pos]) {
                        next = Some((pc + 1, pos + 1));
                    }
                }
                Inst::Split(first, second) => {
                    stack.push((*second, pos, slots.clone()));
                    next = Some((*first, pos));
                }
                Inst::Jmp(target) => next = Some((*target, pos)),
                Inst::Save(slot) => {
                    slots[*slot] = Some(pos);
                    next = Some((pc + 1, pos));
                }
                Inst::AssertStart => {
                    if pos == 0 {
                        next = Some((pc + 1, pos));
                    }
                }
                Inst::AssertEnd => {
                    if pos == text.len() {
                        next = Some((pc + 1, pos));
                    }
                }
                Inst::WordBoundary(want) => {
                    if word_boundary(text, pos) == *want {
                        next = Some((pc + 1, pos));
                    }
                }
                Inst::Match => return Some(Captures { slots }),
            }
            match next {
                Some((next_pc, next_pos)) => {
                    pc = next_pc;
                    pos = next_pos;
                }
                None => match stack.pop() {
                    Some((back_pc, back_pos, back_slots)) => {
                        pc = back_pc;
                        pos = back_pos;
                        slots = back_slots;
                    }
                    None => return None,
                },
            }
        }
    }
}

#[derive(Debug, Clone)]
struct Captures {
    slots: Vec<Option<usize>>,
}

impl Captures {
    fn group(&self, index: usize) -> Option<(usize, usize)> {
        let start = self.slots.get(2 * index).copied().flatten()?;
        let end = self.slots.get(2 * index + 1).copied().flatten()?;
        if start <= end {
            Some((start, end))
        } else {
            None
        }
    }

    fn group_text(&self, index: usize, text: &[char]) -> Option<String> {
        let (start, end) = self.group(index)?;
        if end > text.len() {
            return None;
        }
        Some(text[start..end].iter().collect())
    }
}

struct Parser {
    chars: Vec<char>,
    pos: usize,
    groups: usize,
    names: Vec<Option<String>>,
}

impl Parser {
    fn new(text: &str) -> Self {
        Self { chars: text.chars().collect(), pos: 0, groups: 0, names: vec![None] }
    }

    fn peek(&self) -> Option<char> {
        self.chars.get(self.pos).copied()
    }

    fn bump(&mut self) -> Option<char> {
        let c = self.peek()?;
        self.pos += 1;
        Some(c)
    }

    fn eat(&mut self, want: char) -> bool {
        if self.peek() == Some(want) {
            self.pos += 1;
            true
        } else {
            false
        }
    }

    fn expect(&mut self, want: char) -> Result<(), String> {
        match self.bump() {
            Some(c) if c == want => Ok(()),
            Some(c) => Err(format!("expected {want:?}, found {c:?}")),
            None => Err(format!("expected {want:?}, found end of pattern")),
        }
    }

    fn parse_alt(&mut self) -> Result<Ast, String> {
        let mut branches = vec![self.parse_concat()?];
        while self.eat('|') {
            branches.push(self.parse_concat()?);
        }
        Ok(if branches.len() == 1 { branches.pop().unwrap() } else { Ast::Alt(branches) })
    }

    fn parse_concat(&mut self) -> Result<Ast, String> {
        let mut nodes = Vec::new();
        while let Some(c) = self.peek() {
            if c == ')' || c == '|' {
                break;
            }
            nodes.push(self.parse_repeat()?);
        }
        Ok(match nodes.len() {
            0 => Ast::Empty,
            1 => nodes.pop().unwrap(),
            _ => Ast::Concat(nodes),
        })
    }

    fn parse_repeat(&mut self) -> Result<Ast, String> {
        let mut node = self.parse_atom()?;
        loop {
            let (min, max) = match self.peek() {
                Some('*') => {
                    self.pos += 1;
                    (0, None)
                }
                Some('+') => {
                    self.pos += 1;
                    (1, None)
                }
                Some('?') => {
                    self.pos += 1;
                    (0, Some(1))
                }
                Some('{') => match self.try_braces()? {
                    Some(bounds) => bounds,
                    None => break,
                },
                _ => break,
            };
            let lazy = self.eat('?');
            node = Ast::Repeat { node: Box::new(node), min, max, lazy };
            if matches!(self.peek(), Some('*') | Some('+') | Some('?')) {
                return Err("double repeat quantifier".to_string());
            }
        }
        Ok(node)
    }

    /// `{n}`, `{n,}`, `{n,m}` when it really is a bound; otherwise the `{` stays literal.
    fn try_braces(&mut self) -> Result<Option<(usize, Option<usize>)>, String> {
        let start = self.pos;
        self.pos += 1; // '{'
        let min = match self.parse_digits() {
            Some(min) => min,
            None => {
                self.pos = start;
                return Ok(None);
            }
        };
        if self.eat('}') {
            return Ok(Some((min, Some(min))));
        }
        if !self.eat(',') {
            self.pos = start;
            return Ok(None);
        }
        let max = self.parse_digits();
        if !self.eat('}') {
            self.pos = start;
            return Ok(None);
        }
        if let Some(max) = max {
            if min > max {
                return Err(format!("repeat range {{{min},{max}}} is backwards"));
            }
        }
        Ok(Some((min, max)))
    }

    fn parse_digits(&mut self) -> Option<usize> {
        let start = self.pos;
        let mut value: usize = 0;
        while let Some(c) = self.peek() {
            if let Some(digit) = c.to_digit(10) {
                value = value.saturating_mul(10).saturating_add(digit as usize);
                self.pos += 1;
            } else {
                break;
            }
        }
        if self.pos == start {
            None
        } else {
            Some(value)
        }
    }

    fn parse_atom(&mut self) -> Result<Ast, String> {
        let c = self.bump().ok_or_else(|| "unexpected end of pattern".to_string())?;
        match c {
            '(' => self.parse_group(),
            '[' => self.parse_class(),
            '.' => Ok(Ast::Any),
            '^' => Ok(Ast::Start),
            '$' => Ok(Ast::End),
            '\\' => self.parse_escape(),
            '*' | '+' | '?' => Err(format!("nothing to repeat before {c:?}")),
            ')' => Err("unbalanced ')'".to_string()),
            _ => Ok(Ast::Literal(c)),
        }
    }

    fn parse_group(&mut self) -> Result<Ast, String> {
        if self.eat('?') {
            match self.peek() {
                Some(':') => {
                    self.pos += 1;
                    let inner = self.parse_alt()?;
                    self.expect(')')?;
                    Ok(inner)
                }
                Some('<') => {
                    self.pos += 1;
                    if matches!(self.peek(), Some('=') | Some('!')) {
                        return Err("lookbehind is not supported".to_string());
                    }
                    let name = self.parse_group_name()?;
                    self.groups += 1;
                    let index = self.groups;
                    self.names.resize(index + 1, None);
                    self.names[index] = Some(name);
                    let inner = self.parse_alt()?;
                    self.expect(')')?;
                    Ok(Ast::Group(index, Box::new(inner)))
                }
                Some('=') | Some('!') => Err("lookahead is not supported".to_string()),
                Some(flag) => Err(format!("unsupported group flag '(?{flag}'")),
                None => Err("unterminated group".to_string()),
            }
        } else {
            self.groups += 1;
            let index = self.groups;
            self.names.resize(index + 1, None);
            let inner = self.parse_alt()?;
            self.expect(')')?;
            Ok(Ast::Group(index, Box::new(inner)))
        }
    }

    fn parse_group_name(&mut self) -> Result<String, String> {
        let mut name = String::new();
        loop {
            match self.bump() {
                Some('>') => break,
                Some(c) if c.is_alphanumeric() || c == '_' => name.push(c),
                Some(c) => return Err(format!("invalid character {c:?} in group name")),
                None => return Err("unterminated group name".to_string()),
            }
        }
        if name.is_empty() {
            return Err("empty group name".to_string());
        }
        Ok(name)
    }

    fn parse_class(&mut self) -> Result<Ast, String> {
        let negated = self.eat('^');
        let mut items = Vec::new();
        let mut first = true;
        loop {
            let c = self.bump().ok_or_else(|| "unterminated character class".to_string())?;
            if c == ']' && !first {
                break;
            }
            first = false;
            let item = if c == '\\' {
                self.parse_class_escape()?
            } else {
                ClassItem::Char(c)
            };
            match item {
                ClassItem::Char(lo) if self.peek() == Some('-') => {
                    let save = self.pos;
                    self.pos += 1; // '-'
                    match self.peek() {
                        Some(']') | None => {
                            self.pos = save;
                            items.push(ClassItem::Char(lo));
                        }
                        Some(_) => {
                            let raw = self.bump().unwrap();
                            let hi = if raw == '\\' {
                                match self.parse_class_escape()? {
                                    ClassItem::Char(hi) => hi,
                                    _ => {
                                        return Err(
                                            "class range endpoint must be a literal".to_string()
                                        )
                                    }
                                }
                            } else {
                                raw
                            };
                            if lo > hi {
                                return Err(format!("invalid class range {lo}-{hi}"));
                            }
                            items.push(ClassItem::Range(lo, hi));
                        }
                    }
                }
                other => items.push(other),
            }
        }
        Ok(Ast::Class(CharClass { negated, items }))
    }

    fn parse_class_escape(&mut self) -> Result<ClassItem, String> {
        let c = self.bump().ok_or_else(|| "trailing backslash in class".to_string())?;
        Ok(match c {
            'd' => ClassItem::Digit(false),
            'D' => ClassItem::Digit(true),
            'w' => ClassItem::Word(false),
            'W' => ClassItem::Word(true),
            's' => ClassItem::Space(false),
            'S' => ClassItem::Space(true),
            'n' => ClassItem::Char('\n'),
            'r' => ClassItem::Char('\r'),
            't' => ClassItem::Char('\t'),
            'b' => ClassItem::Char('\u{8}'),
            other => ClassItem::Char(other),
        })
    }

    fn parse_escape(&mut self) -> Result<Ast, String> {
        let c = self.bump().ok_or_else(|| "trailing backslash".to_string())?;
        Ok(match c {
            'd' => Ast::Class(CharClass { negated: false, items: vec![ClassItem::Digit(false)] }),
            'D' => Ast::Class(CharClass { negated: false, items: vec![ClassItem::Digit(true)] }),
            'w' => Ast::Class(CharClass { negated: false, items: vec![ClassItem::Word(false)] }),
            'W' => Ast::Class(CharClass { negated: false, items: vec![ClassItem::Word(true)] }),
            's' => Ast::Class(CharClass { negated: false, items: vec![ClassItem::Space(false)] }),
            'S' => Ast::Class(CharClass { negated: false, items: vec![ClassItem::Space(true)] }),
            'b' => Ast::WordBoundary(true),
            'B' => Ast::WordBoundary(false),
            'n' => Ast::Literal('\n'),
            'r' => Ast::Literal('\r'),
            't' => Ast::Literal('\t'),
            '0' => Ast::Literal('\0'),
            '1'..='9' => return Err("backreferences are not supported".to_string()),
            other => Ast::Literal(other),
        })
    }
}

fn emit(ast: &Ast, prog: &mut Vec<Inst>) -> Result<(), String> {
    if prog.len() > MAX_PROGRAM {
        return Err(format!("pattern expands past {MAX_PROGRAM} instructions"));
    }
    match ast {
        Ast::Empty => {}
        Ast::Literal(c) => prog.push(Inst::Char(*c)),
        Ast::Any => prog.push(Inst::Any),
        Ast::Class(class) => prog.push(Inst::Class(class.clone())),
        Ast::Start => prog.push(Inst::AssertStart),
        Ast::End => prog.push(Inst::AssertEnd),
        Ast::WordBoundary(want) => prog.push(Inst::WordBoundary(*want)),
        Ast::Group(index, inner) => {
            prog.push(Inst::Save(2 * index));
            emit(inner, prog)?;
            prog.push(Inst::Save(2 * index + 1));
        }
        Ast::Concat(nodes) => {
            for node in nodes {
                emit(node, prog)?;
            }
        }
        Ast::Alt(branches) => {
            let mut jumps = Vec::new();
            for (i, branch) in branches.iter().enumerate() {
                if i + 1 < branches.len() {
                    let split = prog.len();
                    prog.push(Inst::Split(0, 0));
                    let body = prog.len();
                    emit(branch, prog)?;
                    let jump = prog.len();
                    prog.push(Inst::Jmp(0));
                    jumps.push(jump);
                    let next = prog.len();
                    prog[split] = Inst::Split(body, next);
                } else {
                    emit(branch, prog)?;
                }
            }
            let end = prog.len();
            for jump in jumps {
                prog[jump] = Inst::Jmp(end);
            }
        }
        Ast::Repeat { node, min, max, lazy } => {
            emit_repeat(node, *min, *max, *lazy, prog)?;
        }
    }
    Ok(())
}

fn emit_repeat(
    node: &Ast,
    min: usize,
    max: Option<usize>,
    lazy: bool,
    prog: &mut Vec<Inst>,
) -> Result<(), String> {
    if min > MAX_REPEAT || max.map_or(false, |max| max > MAX_REPEAT) {
        return Err(format!("repeat bound exceeds {MAX_REPEAT}"));
    }
    for _ in 0..min {
        emit(node, prog)?;
    }
    match max {
        None => {
            let loop_start = prog.len();
            prog.push(Inst::Split(0, 0));
            let body = prog.len();
            emit(node, prog)?;
            prog.push(Inst::Jmp(loop_start));
            let out = prog.len();
            prog[loop_start] =
                if lazy { Inst::Split(out, body) } else { Inst::Split(body, out) };
        }
        Some(max) => {
            for _ in min..max {
                let split = prog.len();
                prog.push(Inst::Split(0, 0));
                let body = prog.len();
                emit(node, prog)?;
                let out = prog.len();
                prog[split] = if lazy { Inst::Split(out, body) } else { Inst::Split(body, out) };
            }
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn text(line: &str) -> Vec<char> {
        line.chars().collect()
    }

    #[test]
    fn regex_subset_handles_the_real_shapes() {
        // Named groups, class shorthand, bounded quantifiers, anchors, dot-star.
        let re = Regex::parse(r"^<(?<username>\w{3,16})> (?<contents>.*)$").unwrap();
        let line = text("<Steve> hello world");
        let caps = re.find(&line).unwrap();
        assert_eq!(caps.group_text(1, &line).as_deref(), Some("Steve"));
        assert_eq!(caps.group_text(2, &line).as_deref(), Some("hello world"));
        assert!(re.find(&text("<ab> too short")).is_none());

        // Alternation in a group, word boundaries.
        let re = Regex::parse(r"^(killed|slain|shot) by \bAlex\b$").unwrap();
        assert!(re.find(&text("slain by Alex")).is_some());
        assert!(re.find(&text("slain by Alexa")).is_none());
        assert!(re.find(&text("slain by Alex!")).is_none());

        // Class with range and negation.
        let re = Regex::parse(r"^[a-z0-9.\-]+$").unwrap();
        assert!(re.find(&text("abc-123.5")).is_some());
        assert!(re.find(&text("ABC")).is_none());
    }

    #[test]
    fn regex_optional_class_and_lazy() {
        // Lazy `a??` prefers zero reps; greedy `a?` prefers one.
        let lazy = Regex::parse(r"a??").unwrap();
        assert_eq!(lazy.find(&text("a")).unwrap().group_text(0, &text("a")).as_deref(), Some(""));
        let greedy = Regex::parse(r"a?").unwrap();
        assert_eq!(greedy.find(&text("a")).unwrap().group_text(0, &text("a")).as_deref(), Some("a"));
        // `{n,m}` and `{n,}` bounds.
        let re = Regex::parse(r"^a{2,4}$").unwrap();
        assert!(re.find(&text("a")).is_none());
        assert!(re.find(&text("aaa")).is_some());
        assert!(re.find(&text("aaaaa")).is_none());
        let re = Regex::parse(r"^a{2,}$").unwrap();
        assert!(re.find(&text("aaaaa")).is_some());
        // Unanchored search finds a later start.
        let re = Regex::parse(r"needle").unwrap();
        assert!(re.find(&text("hay needle hay")).is_some());
    }

    #[test]
    fn unsupported_regex_is_rejected() {
        assert!(Regex::parse(r"a(?=b)").is_err());
        assert!(Regex::parse(r"a(?<=b)").is_err());
        assert!(Regex::parse(r"(a)\1").is_err());
        assert!(Regex::parse(r"[abc").is_err());
        assert!(Regex::parse(r"(abc").is_err());
        assert!(Regex::parse(r"*abc").is_err());
        assert!(Regex::parse(r"a{4,2}").is_err());
        assert!(Regex::parse(r"a{0,5000}").is_err());
    }

    #[test]
    fn pattern_kind_parses_and_round_trips() {
        assert_eq!(PatternKind::parse("Waypoint"), PatternKind::Waypoint);
        assert_eq!(PatternKind::parse("kill-sound"), PatternKind::KillSound);
        assert_eq!(PatternKind::parse("USER_MESSAGE"), PatternKind::UserMessage);
        assert_eq!(PatternKind::parse("custom"), PatternKind::Other("custom".to_string()));
        assert_eq!(PatternKind::parse(""), PatternKind::Other(String::new()));
        let json = serde_json::to_string(&PatternKind::KillSound).unwrap();
        assert_eq!(json, "\"kill_sound\"");
        let kind: PatternKind = serde_json::from_str("\"user-message\"").unwrap();
        assert_eq!(kind, PatternKind::UserMessage);
    }

    #[test]
    fn chat_pattern_serde_is_tolerant() {
        // Bare string shorthand.
        let bare: ChatPattern = serde_json::from_str("\"abc\"").unwrap();
        assert_eq!(bare.regex, "abc");
        assert_eq!(bare.kind, PatternKind::Other(String::new()));

        // `pattern` alias, camelCase groupCoords, named group resolution.
        let spec: ChatPattern = serde_json::from_str(
            r#"{"pattern":"(?<x>-?\\d+), (?<y>-?\\d+), (?<z>-?\\d+)","kind":"waypoint","groupCoords":["x","y","z"],"groupLabel":"x"}"#,
        )
        .unwrap();
        assert_eq!(spec.kind, PatternKind::Waypoint);
        assert_eq!(spec.group_coords, Some([1, 2, 3]));
        assert_eq!(spec.group_label, Some(1));

        // Numeric selectors and a comma string both work.
        let numeric: ChatPattern = serde_json::from_str(
            r#"{"regex":"(a)(b)(c)","group_coords":[1,2,3],"group_label":2}"#,
        )
        .unwrap();
        assert_eq!(numeric.group_coords, Some([1, 2, 3]));
        assert_eq!(numeric.group_label, Some(2));
        let as_string: ChatPattern = serde_json::from_str(
            r#"{"regex":"(a)(b)(c)","group_coords":"1 2 3"}"#,
        )
        .unwrap();
        assert_eq!(as_string.group_coords, Some([1, 2, 3]));

        // A name that does not exist is an error, not a silent None.
        let bad = serde_json::from_str::<ChatPattern>(
            r#"{"regex":"(?<x>a)","group_coords":["x","y","z"]}"#,
        );
        assert!(bad.is_err());
    }

    #[test]
    fn accepts_bare_array_and_patterns_wrapper() {
        let set = PatternSet::from_json(r#"["a+", "b+"]"#).unwrap();
        assert_eq!(set.len(), 2);

        let set = PatternSet::from_json(r#"{"patterns":["a+",{"regex":"b+","kind":"kill_sound"}]}"#)
            .unwrap();
        assert_eq!(set.len(), 2);
        assert_eq!(set.patterns()[1].kind, PatternKind::KillSound);

        // Objects with metadata but no regex are ignored, not errors.
        let set = PatternSet::from_json(r#"{"patterns":[{"type":"ALL","gameTypes":[]}]}"#).unwrap();
        assert!(set.is_empty());
    }

    #[test]
    fn accepts_flat_maps_and_group_arrays() {
        let waypoints = r#"{"coordinates":"(?<x>-?[0-9.]+), (?<y>-?[0-9.]+), (?<z>-?[0-9.]+)","hcf":"\\[(?<x>-?[0-9.]*), (?<y>-?[0-9.]*), (?<z>-?[0-9.]*)]"}"#;
        let set = PatternSet::from_json(waypoints).unwrap();
        assert_eq!(set.len(), 2);
        assert_eq!(set.patterns()[0].kind, PatternKind::Other("coordinates".to_string()));
        // Coordinate groups are auto-detected from the x/y/z names.
        assert_eq!(set.patterns()[0].group_coords, Some([1, 2, 3]));
        assert_eq!(set.patterns()[1].group_coords, Some([1, 2, 3]));
        let hits = set.matches("Rally 12, -34, 56");
        assert!(hits.iter().any(|m| m.coords == Some([12, -34, 56])));
        let hits = set.matches("Rally [1, 2, 3]");
        assert!(hits.iter().any(|m| m.coords == Some([1, 2, 3])));

        // kill-sound group array: `type` is a game type, never a pattern kind.
        let kill = r#"[{"name":"MINECRAFT_DEFAULTS","patterns":["^<target> was slain by \\b<username>\\b"],"type":"ALL","gameTypes":[]}]"#;
        let set = PatternSet::from_json(kill).unwrap();
        assert_eq!(set.len(), 1);
        assert_eq!(set.patterns()[0].kind, PatternKind::Other("MINECRAFT_DEFAULTS".to_string()));

        // profanity shape: only `regex` is patterns; `words` is ignored.
        let profanity = r#"{"regex":{"normal":["a+"],"high":["b+"]},"words":{"normal":["fuck"]}}"#;
        let set = PatternSet::from_json(profanity).unwrap();
        assert_eq!(set.len(), 2);
        let kinds: Vec<&PatternKind> = set.patterns().iter().map(|p| &p.kind).collect();
        assert!(kinds.contains(&&PatternKind::Other("profanity:normal".to_string())));
        assert!(kinds.contains(&&PatternKind::Other("profanity:high".to_string())));
    }

    #[test]
    fn sanitize_label_strips_color_codes_and_controls() {
        assert_eq!(sanitize_label("§c§lRed§r §aGreen"), "Red Green");
        assert_eq!(sanitize_label("a\u{0}b\nc\t"), "abc");
        assert_eq!(sanitize_label("  padded  "), "padded");
        assert_eq!(sanitize_label("§x"), "");
        let long = "y".repeat(200);
        assert_eq!(sanitize_label(&long).chars().count(), MAX_LABEL_CHARS);
        // The cap counts chars, not bytes.
        let unicode = "é".repeat(100);
        assert_eq!(sanitize_label(&unicode).chars().count(), MAX_LABEL_CHARS);
    }

    #[test]
    fn coordinates_positive_negative_clamped() {
        let set = PatternSet::from_json(
            r#"[{"regex":"(?<x>-?[0-9.]+), (?<y>-?[0-9.]+), (?<z>-?[0-9.]+)","kind":"waypoint"}]"#,
        )
        .unwrap();
        let hit = &set.matches("10, -64, 300")[0];
        assert_eq!(hit.coords, Some([10, -64, 300]));

        let clamped = &set.matches("99999999999, -99999999999, 5")[0];
        assert_eq!(clamped.coords, Some([i32::MAX, i32::MIN, 5]));

        // Decimals floor to the block coordinate.
        let fractional = &set.matches("10.9, -64.1, 300.0")[0];
        assert_eq!(fractional.coords, Some([10, -65, 300]));

        // A group that does not parse leaves coords None instead of a fake zero.
        let set = PatternSet::from_json(
            r#"[{"regex":"(?<x>-?\\d*), (?<y>-?\\d*), (?<z>-?\\d*)","kind":"waypoint"}]"#,
        )
        .unwrap();
        let hit = &set.matches("-, 1, 2")[0];
        assert_eq!(hit.coords, None);
    }

    #[test]
    fn caps_are_enforced() {
        let many = format!(
            "[{}]",
            (0..MAX_PATTERNS + 1).map(|i| format!("\"p{i}\"")).collect::<Vec<_>>().join(",")
        );
        match PatternSet::from_json(&many) {
            Err(PatternError::TooManyPatterns { count, max }) => {
                assert_eq!(count, MAX_PATTERNS + 1);
                assert_eq!(max, MAX_PATTERNS);
            }
            other => panic!("expected TooManyPatterns, got {other:?}"),
        }

        let long = format!("[\"{}\"]", "a".repeat(MAX_REGEX_CHARS + 1));
        match PatternSet::from_json(&long) {
            Err(PatternError::RegexTooLong { chars, max, .. }) => {
                assert_eq!(chars, MAX_REGEX_CHARS + 1);
                assert_eq!(max, MAX_REGEX_CHARS);
            }
            other => panic!("expected RegexTooLong, got {other:?}"),
        }

        // Text is truncated at MAX_TEXT_CHARS before matching.
        let set = PatternSet::from_json(r#"["^a+$", "needle"]"#).unwrap();
        let line = "a".repeat(5000);
        assert_eq!(set.matches(&line).len(), 1, "a+ still matches the truncated line");
        let line = format!("{}needle", "a".repeat(MAX_TEXT_CHARS));
        assert!(
            set.matches(&line).iter().all(|hit| hit.whole != "needle"),
            "needle past the cap is not seen"
        );
    }

    #[test]
    fn malformed_json_and_invalid_regex_are_errors() {
        assert!(matches!(PatternSet::from_json("{ not json"), Err(PatternError::Json(_))));
        assert!(matches!(PatternSet::from_json("[1,2,3]"), Ok(set) if set.is_empty()));
        match PatternSet::from_json(r#"["[unclosed"]"#) {
            Err(PatternError::InvalidRegex { index, .. }) => assert_eq!(index, 0),
            other => panic!("expected InvalidRegex, got {other:?}"),
        }
        // Index points at the offending pattern, not the first one.
        match PatternSet::from_json(r#"["ok", "a(?=b)"]"#) {
            Err(PatternError::InvalidRegex { index, .. }) => assert_eq!(index, 1),
            other => panic!("expected InvalidRegex, got {other:?}"),
        }
        match PatternSet::from_json(r#"[{"regex":"(a)","group_coords":[1,2,3]}]"#) {
            Err(PatternError::GroupOutOfRange { group, groups, .. }) => {
                assert_eq!(group, 2);
                assert_eq!(groups, 1);
            }
            other => panic!("expected GroupOutOfRange, got {other:?}"),
        }
    }

    #[test]
    fn empty_set_matches_nothing() {
        for json_text in ["[]", "{}", r#"{"patterns":[]}"#, r#"{"regex":{}}"#] {
            let set = PatternSet::from_json(json_text).unwrap();
            assert!(set.is_empty(), "{json_text}");
            assert!(set.matches("anything at all").is_empty(), "{json_text}");
        }
    }

    #[test]
    fn load_infers_kind_from_file_name() {
        let dir = std::env::temp_dir().join(format!(
            "ojbs-chat-patterns-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("waypoint-patterns.json");
        fs::write(&path, r#"{"coordinates":"(?<x>-?\\d+), (?<y>-?\\d+), (?<z>-?\\d+)"}"#).unwrap();
        let set = PatternSet::load(&path).unwrap();
        assert_eq!(set.patterns()[0].kind, PatternKind::Waypoint);
        let hits = set.matches("pos 1, 2, 3");
        assert_eq!(hits[0].coords, Some([1, 2, 3]));
        assert_eq!(hits[0].kind, PatternKind::Waypoint);
        // Missing file is an error, not an empty set.
        assert!(matches!(PatternSet::load(dir.join("nope.json")), Err(PatternError::Io(_))));
        let _ = fs::remove_dir_all(&dir);
    }

    /// Walk up from the crate directory to the workspace root (the one holding `research/`).
    /// Works whether this module is compiled in place or from a scratch harness under `target/`.
    fn repo_root() -> Option<std::path::PathBuf> {
        let mut dir = Path::new(env!("CARGO_MANIFEST_DIR")).to_path_buf();
        for _ in 0..8 {
            if dir.join("research/17/lunar-harvest").is_dir() {
                return Some(dir);
            }
            dir = dir.parent()?.to_path_buf();
        }
        None
    }

    #[test]
    fn real_lunar_files_load_and_match() {
        let Some(root) = repo_root() else {
            eprintln!("harvested Lunar files not present, skipping");
            return;
        };
        let multiver = root.join("research/17/lunar-harvest/install/offline/multiver");
        let waypoint_path = multiver.join("waypoint-patterns.json");
        let user_message_path = multiver.join("user-message-patterns.json");
        let kill_sound_path = multiver.join("kill-sound-chat-patterns.json");
        let profanity_path =
            root.join("research/17/lunar-harvest/jar/assets/lunar/profanity/profanity_filter.json");
        if !waypoint_path.exists() {
            eprintln!("harvested Lunar files not present, skipping");
            return;
        }

        // Waypoints: both coordinate syntaxes, kind from the file name.
        let set = PatternSet::load(&waypoint_path).unwrap();
        println!("waypoint patterns: {}", set.len());
        assert_eq!(set.len(), 2);
        assert_eq!(set.patterns()[0].group_coords, Some([1, 2, 3]));
        let labelled = set.matches("[F] rally at X: -123, Y: 64, Z: 456");
        assert!(labelled.iter().any(|m| m.kind == PatternKind::Waypoint
            && m.coords == Some([-123, 64, 456])));
        let hcf = set.matches("[F] rally at [-1, -2, -3]");
        assert!(hcf.iter().any(|m| m.coords == Some([-1, -2, -3])));

        // User messages: vanilla and whisper forms, username label.
        let set = PatternSet::load(&user_message_path).unwrap();
        println!("user-message patterns: {}", set.len());
        assert_eq!(set.len(), 6);
        let vanilla = set.matches("<Steve> hello world");
        let hit = vanilla
            .iter()
            .find(|m| m.label.as_deref() == Some("Steve"))
            .expect("vanilla chat hit");
        assert_eq!(hit.kind, PatternKind::UserMessage);
        let whisper = set.matches("Alex whispers to you: psst");
        assert!(whisper.iter().any(|m| m.label.as_deref() == Some("Alex")));

        // Kill sounds: harvested regexes are templates, so substitute the placeholders
        // the client fills in before matching.
        let set = PatternSet::load(&kill_sound_path).unwrap();
        println!("kill-sound patterns: {}", set.len());
        assert!(set.len() >= 5);
        let substituted: Vec<ChatPattern> = set
            .patterns()
            .iter()
            .map(|pattern| ChatPattern {
                regex: pattern.regex.replace("<username>", "Alex").replace("<target>", "Steve"),
                kind: PatternKind::KillSound,
                ..ChatPattern::default()
            })
            .collect();
        let engine = PatternSet::from_patterns(substituted).unwrap();
        let hits = engine.matches("Steve was slain by Alex");
        println!("kill-sound hits for \"Steve was slain by Alex\": {}", hits.len());
        assert!(!hits.is_empty());

        // Profanity: the regex section only, categories kept as kinds.
        if profanity_path.exists() {
            let set = PatternSet::load(&profanity_path).unwrap();
            println!("profanity patterns: {}", set.len());
            assert!(set.len() > 50);
            let hits = set.matches("you bitch");
            assert!(hits.iter().any(|m| m.kind == PatternKind::Other("profanity:high".to_string())));
        }
    }
}
