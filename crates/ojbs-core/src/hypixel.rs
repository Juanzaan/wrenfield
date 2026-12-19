//! Hypixel data layer: Lunar's bundled Hypixel datasets, parsed and capped.
//!
//! Sources (relative to a Lunar harvest or install root):
//!
//! - `jar/assets/lunar/data/hypixel/autocomplete.json`
//! - `jar/assets/lunar/hypixel/bedwars_levels_format.json`
//! - `install/offline/multiver/hypixel/quickplay.json`
//! - `install/offline/multiver/hypixel/skyblock/**`
//!
//! Parsing is tolerant: unknown keys are ignored, missing fields fall back to
//! defaults, and wrong-typed values are skipped instead of failing the whole
//! document. Every collection is capped so a corrupted or hostile file cannot
//! grow memory without bound. Structural caps truncate deterministically (file
//! order for lists, key order for maps); [`HypixelError::Limit`] is reserved
//! for raw input larger than [`MAX_INPUT_BYTES`].
//!
//! [`HypixelData::load_from`] is the convenience entry point: it probes the
//! known Lunar layouts, and any dataset that is missing or unreadable simply
//! stays at its default.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

use serde_json::Value;

/// Hard ceiling for any single JSON document read by this module.
pub const MAX_INPUT_BYTES: u64 = 16 * 1024 * 1024;

/// Maximum number of top-level autocomplete commands kept.
pub const MAX_AUTOCOMPLETE_COMMANDS: usize = 256;

/// Maximum number of values kept per autocomplete command.
pub const MAX_AUTOCOMPLETE_VALUES: usize = 256;

/// Maximum nesting depth walked in an autocomplete entry.
pub const MAX_AUTOCOMPLETE_DEPTH: usize = 8;

/// Maximum number of suggestions returned by [`Autocomplete::autocomplete_for`].
pub const MAX_SUGGESTIONS: usize = 50;

/// Bedwars levels between two prestiges.
pub const PRESTIGE_LEVEL_STEP: i32 = 100;

/// Maximum number of bedwars prestiges kept.
pub const MAX_BEDWARS_PRESTIGES: usize = 256;

/// Maximum number of flattened quickplay entries kept.
pub const MAX_QUICKPLAY_GAMES: usize = 512;

/// Maximum number of skyblock files indexed.
pub const MAX_SKYBLOCK_ENTRIES: usize = 512;

/// Maximum serialized size of one skyblock entry, in bytes.
pub const MAX_SKYBLOCK_ENTRY_BYTES: usize = 64 * 1024;

/// Maximum directory depth walked while indexing skyblock files.
pub const MAX_SKYBLOCK_DEPTH: usize = 16;

/// Typed failure from the Hypixel data layer.
#[derive(Debug)]
pub enum HypixelError {
    /// The file could not be read.
    Io(std::io::Error),
    /// The document is not valid JSON.
    Json(serde_json::Error),
    /// The raw input is larger than the module's hard cap.
    Limit { what: &'static str, limit: usize },
    /// A payload was structurally invalid (base64, gzip, NBT, or the JSON shape).
    Malformed { what: &'static str },
    /// The API answered with a non-success status or `"success": false`.
    Api { status: u16, message: String },
    /// A keyed endpoint was called without an API key.
    MissingApiKey,
    /// The API asked for a backoff (HTTP 429).
    RateLimited { retry_after_secs: u64 },
    /// The injected transport failed.
    Transport(TransportError),
}

impl fmt::Display for HypixelError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            HypixelError::Io(error) => write!(f, "hypixel data io error: {error}"),
            HypixelError::Json(error) => write!(f, "hypixel data json error: {error}"),
            HypixelError::Limit { what, limit } => {
                write!(f, "hypixel data over limit: {what} (max {limit})")
            }
            HypixelError::Malformed { what } => write!(f, "hypixel data malformed: {what}"),
            HypixelError::Api { status, message } => {
                write!(f, "hypixel api error (HTTP {status}): {message}")
            }
            HypixelError::MissingApiKey => write!(f, "hypixel api key required for this endpoint"),
            HypixelError::RateLimited { retry_after_secs } => {
                write!(f, "hypixel api rate limited: retry after {retry_after_secs}s")
            }
            HypixelError::Transport(error) => write!(f, "hypixel api transport error: {error}"),
        }
    }
}

impl std::error::Error for HypixelError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            HypixelError::Io(error) => Some(error),
            HypixelError::Json(error) => Some(error),
            HypixelError::Transport(error) => Some(error),
            HypixelError::Limit { .. }
            | HypixelError::Malformed { .. }
            | HypixelError::Api { .. }
            | HypixelError::MissingApiKey
            | HypixelError::RateLimited { .. } => None,
        }
    }
}

impl From<std::io::Error> for HypixelError {
    fn from(error: std::io::Error) -> Self {
        HypixelError::Io(error)
    }
}

impl From<serde_json::Error> for HypixelError {
    fn from(error: serde_json::Error) -> Self {
        HypixelError::Json(error)
    }
}

/// Result alias for the Hypixel data layer.
pub type HypixelResult<T> = Result<T, HypixelError>;

/// Command tree from `data/hypixel/autocomplete.json`.
///
/// The on-disk shape is an object whose keys are pipe-separated aliases
/// (`"party|p"`) and whose values hold `"__values__"` arrays plus nested
/// subcommand objects. Every alias becomes its own command, and the values of
/// an entry (its own plus all nested tokens) are attached to every alias.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Autocomplete {
    /// Every command alias, sorted and de-duplicated.
    pub commands: Vec<String>,
    /// Direct tokens per command alias.
    pub subcommands: BTreeMap<String, Vec<String>>,
}

impl Autocomplete {
    /// Parse an autocomplete document.
    pub fn from_json(text: &str) -> HypixelResult<Self> {
        let document = parse_document(text)?;
        let mut out = Self::default();
        let Value::Object(map) = document else {
            return Ok(out);
        };

        let mut commands = BTreeSet::new();
        for (key, value) in &map {
            let aliases: Vec<&str> = key
                .split('|')
                .map(str::trim)
                .filter(|alias| !alias.is_empty())
                .collect();
            if aliases.is_empty() {
                continue;
            }

            let values = entry_values(value);
            for alias in aliases {
                commands.insert(alias.to_string());
                if values.is_empty() {
                    continue;
                }
                let slot = out.subcommands.entry(alias.to_string()).or_default();
                for value in &values {
                    if slot.len() >= MAX_AUTOCOMPLETE_VALUES {
                        break;
                    }
                    push_unique(slot, value.clone());
                }
            }
        }

        let commands: Vec<String> = commands.into_iter().take(MAX_AUTOCOMPLETE_COMMANDS).collect();
        let keep: BTreeSet<&String> = commands.iter().collect();
        out.subcommands.retain(|key, _| keep.contains(key));
        out.commands = commands;
        Ok(out)
    }

    /// Load an autocomplete document from disk.
    pub fn load(path: &Path) -> HypixelResult<Self> {
        let text = read_capped(path)?;
        Self::from_json(&text)
    }

    /// Suggest commands for a prefix, or subcommands once the input contains a
    /// space (`"party "`, `"party a"`). Case-insensitive; at most
    /// [`MAX_SUGGESTIONS`] results.
    pub fn autocomplete_for(&self, prefix: &str) -> Vec<&str> {
        let prefix = prefix.trim_start();
        let mut out = Vec::new();

        if let Some((command, rest)) = prefix.split_once(' ') {
            let rest = rest.trim_start();
            let values = self
                .subcommands
                .get(command)
                .or_else(|| {
                    self.subcommands
                        .iter()
                        .find(|(key, _)| key.eq_ignore_ascii_case(command))
                        .map(|(_, values)| values)
                });
            if let Some(values) = values {
                for value in values {
                    if out.len() >= MAX_SUGGESTIONS {
                        break;
                    }
                    if starts_with_ignore_case(value, rest) {
                        out.push(value.as_str());
                    }
                }
            }
            return out;
        }

        for command in &self.commands {
            if out.len() >= MAX_SUGGESTIONS {
                break;
            }
            if starts_with_ignore_case(command, prefix) {
                out.push(command.as_str());
            }
        }
        out
    }

    /// True when no command was loaded.
    pub fn is_empty(&self) -> bool {
        self.commands.is_empty()
    }
}

/// One bedwars prestige tier.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Prestige {
    /// First level that belongs to this prestige.
    pub min_level: i32,
    /// Raw colour gradient string from Lunar (`"7777777"`).
    pub color: String,
    /// Display name (`"Iron Prestige"`) or explicit format string.
    pub format: String,
}

/// Prestige table from `hypixel/bedwars_levels_format.json`.
///
/// Lunar ships `{ "formats": [ { "name", "colors", "symbol" }, ... ] }` with one
/// entry per prestige and no level numbers; the level of entry `n` is
/// `n * `[`PRESTIGE_LEVEL_STEP`]. Entries may also be plain strings or carry an
/// explicit `min_level`/`level` field, which wins when present.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BedwarsLevels {
    /// Prestiges sorted by ascending `min_level`.
    pub prestiges: Vec<Prestige>,
}

impl BedwarsLevels {
    /// Parse a bedwars level-format document.
    pub fn from_json(text: &str) -> HypixelResult<Self> {
        let document = parse_document(text)?;
        let items: &[Value] = match &document {
            Value::Array(items) => items,
            Value::Object(map) => map
                .get("formats")
                .or_else(|| map.get("prestiges"))
                .and_then(Value::as_array)
                .map(Vec::as_slice)
                .unwrap_or(&[]),
            _ => &[],
        };

        let mut prestiges = Vec::new();
        for (index, item) in items.iter().enumerate() {
            if prestiges.len() >= MAX_BEDWARS_PRESTIGES {
                break;
            }
            let fallback_level = clamp_i32(
                (index as i64).saturating_mul(PRESTIGE_LEVEL_STEP as i64),
            );
            let prestige = match item {
                Value::String(name) => Prestige {
                    min_level: fallback_level,
                    color: String::new(),
                    format: name.clone(),
                },
                Value::Object(map) => Prestige {
                    min_level: num_field(map, &["min_level", "minLevel", "level"])
                        .map(clamp_i32)
                        .unwrap_or(fallback_level),
                    color: str_field(map, &["colors", "color"])
                        .unwrap_or_default()
                        .to_string(),
                    format: str_field(map, &["format", "name", "symbol"])
                        .unwrap_or_default()
                        .to_string(),
                },
                _ => continue,
            };
            prestiges.push(prestige);
        }
        prestiges.sort_by_key(|prestige| prestige.min_level);
        Ok(Self { prestiges })
    }

    /// Load a bedwars level-format document from disk.
    pub fn load(path: &Path) -> HypixelResult<Self> {
        let text = read_capped(path)?;
        Self::from_json(&text)
    }

    /// The prestige a level falls into, if the table covers it.
    pub fn bedwars_prestige(&self, level: i32) -> Option<&Prestige> {
        let mut best: Option<&Prestige> = None;
        for prestige in &self.prestiges {
            if prestige.min_level <= level
                && best.map_or(true, |current| prestige.min_level >= current.min_level)
            {
                best = Some(prestige);
            }
        }
        best
    }
}

/// One playable quickplay entry.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct QuickplayGame {
    /// Stable key (`"BEDWARS_EIGHT_ONE"`).
    pub id: String,
    /// Display name (`"Solo"`).
    pub name: String,
    /// Owning minigame (`"BEDWARS"`) when the entry is a mode.
    pub server: Option<String>,
    /// Ancestor mode path (`"Bed Wars / Dreams"`) when nested.
    pub mode: Option<String>,
}

/// Flattened tree from `multiver/hypixel/quickplay.json`.
///
/// The file is an array of `{ "key", "name", "icon", "modes": [...] }` nodes,
/// nested to any depth. Every node with a key becomes one entry; modes inherit
/// the root minigame as `server` and their ancestor names as `mode`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Quickplay {
    /// Flattened entries in file order.
    pub games: Vec<QuickplayGame>,
}

impl Quickplay {
    /// Parse a quickplay document.
    pub fn from_json(text: &str) -> HypixelResult<Self> {
        let document = parse_document(text)?;
        let items: &[Value] = match &document {
            Value::Array(items) => items,
            Value::Object(map) => map
                .get("games")
                .and_then(Value::as_array)
                .map(Vec::as_slice)
                .unwrap_or(&[]),
            _ => &[],
        };

        let mut games = Vec::new();
        for item in items {
            if games.len() >= MAX_QUICKPLAY_GAMES {
                break;
            }
            flatten_quickplay(item, None, &[], &mut games);
        }
        Ok(Self { games })
    }

    /// Load a quickplay document from disk.
    pub fn load(path: &Path) -> HypixelResult<Self> {
        let text = read_capped(path)?;
        Self::from_json(&text)
    }

    /// Look an entry up by key: exact match first, then ASCII case-insensitive.
    pub fn quickplay_by_id(&self, id: &str) -> Option<&QuickplayGame> {
        self.games
            .iter()
            .find(|game| game.id == id)
            .or_else(|| {
                self.games
                    .iter()
                    .find(|game| game.id.eq_ignore_ascii_case(id))
            })
    }
}

/// Best-effort index of Lunar's `multiver/hypixel/skyblock` JSON files.
///
/// Keys are slash-separated paths without the `.json` extension
/// (`"pets"`, `"dungeon/rooms"`). Each entry is capped at
/// [`MAX_SKYBLOCK_ENTRY_BYTES`] of serialized text and the index holds at most
/// [`MAX_SKYBLOCK_ENTRIES`] entries; oversized files and entries are skipped so
/// one bad file cannot take the index down.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SkyblockIndex {
    /// Parsed JSON per file.
    pub entries: BTreeMap<String, Value>,
}

impl SkyblockIndex {
    /// Parse one JSON object whose fields become index entries.
    pub fn from_json(text: &str) -> HypixelResult<Self> {
        let document = parse_document(text)?;
        let mut index = Self::default();
        if let Value::Object(map) = document {
            for (key, value) in map {
                if index.entries.len() >= MAX_SKYBLOCK_ENTRIES {
                    break;
                }
                index.insert_entry(key, value);
            }
        }
        Ok(index)
    }

    /// Load a single JSON file (one entry) or a directory tree of them.
    pub fn load(path: &Path) -> HypixelResult<Self> {
        if path.is_dir() {
            return Self::load_dir(path);
        }
        let key = path
            .file_stem()
            .and_then(|stem| stem.to_str())
            .unwrap_or("entry")
            .to_string();
        let text = read_capped(path)?;
        let value = parse_document(&text)?;
        let mut index = Self::default();
        index.insert_entry(key, value);
        Ok(index)
    }

    /// Walk a directory tree, indexing `.json` files in sorted path order.
    pub fn load_dir(dir: &Path) -> HypixelResult<Self> {
        let mut files = Vec::new();
        collect_json_files(dir, 0, &mut files)?;
        files.sort();

        let mut index = Self::default();
        for file in files {
            if index.entries.len() >= MAX_SKYBLOCK_ENTRIES {
                break;
            }
            match fs::metadata(&file) {
                Ok(meta) if meta.len() > MAX_SKYBLOCK_ENTRY_BYTES as u64 => continue,
                Ok(_) => {}
                Err(_) => continue,
            }
            let text = match fs::read_to_string(&file) {
                Ok(text) => text,
                Err(_) => continue,
            };
            if text.len() > MAX_SKYBLOCK_ENTRY_BYTES {
                continue;
            }
            let value: Value = match serde_json::from_str(&text) {
                Ok(value) => value,
                Err(_) => continue,
            };
            index.insert_entry(relative_key(dir, &file), value);
        }
        Ok(index)
    }

    /// Look one entry up by key.
    pub fn get(&self, key: &str) -> Option<&Value> {
        self.entries.get(key)
    }

    fn insert_entry(&mut self, key: String, value: Value) {
        if self.entries.len() >= MAX_SKYBLOCK_ENTRIES {
            return;
        }
        let text_len = serde_json::to_string(&value)
            .map(|text| text.len())
            .unwrap_or(usize::MAX);
        if text_len > MAX_SKYBLOCK_ENTRY_BYTES {
            return;
        }
        self.entries.insert(key, value);
    }
}

/// Counts for one loaded [`HypixelData`].
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct HypixelSummary {
    /// Top-level autocomplete commands.
    pub autocomplete_commands: usize,
    /// Commands with at least one subcommand token.
    pub autocomplete_subcommands: usize,
    /// Bedwars prestige tiers.
    pub bedwars_prestiges: usize,
    /// Flattened quickplay entries.
    pub quickplay_games: usize,
    /// Indexed skyblock files.
    pub skyblock_entries: usize,
}

impl fmt::Display for HypixelSummary {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "autocomplete: {} commands / {} subcommand groups; bedwars: {} prestiges; \
             quickplay: {} games; skyblock: {} entries",
            self.autocomplete_commands,
            self.autocomplete_subcommands,
            self.bedwars_prestiges,
            self.quickplay_games,
            self.skyblock_entries
        )
    }
}

/// Every Hypixel dataset Lunar ships, loaded together.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct HypixelData {
    /// Chat command tree.
    pub autocomplete: Autocomplete,
    /// Bedwars prestige table.
    pub bedwars: BedwarsLevels,
    /// Flattened quickplay tree.
    pub quickplay: Quickplay,
    /// Skyblock file index.
    pub skyblock: SkyblockIndex,
}

impl HypixelData {
    /// Probe a Lunar root (harvest directory, install directory or jar root)
    /// for every known dataset. Missing or unreadable files stay at their
    /// default; this never fails.
    pub fn load_from(lunar_root: &Path) -> Self {
        let autocomplete = find_file(lunar_root, AUTOCOMPLETE_PATHS)
            .and_then(|path| Autocomplete::load(&path).ok())
            .unwrap_or_default();
        let bedwars = find_file(lunar_root, BEDWARS_PATHS)
            .and_then(|path| BedwarsLevels::load(&path).ok())
            .unwrap_or_default();
        let quickplay = find_file(lunar_root, QUICKPLAY_PATHS)
            .and_then(|path| Quickplay::load(&path).ok())
            .unwrap_or_default();
        let skyblock = find_dir(lunar_root, SKYBLOCK_DIRS)
            .and_then(|path| SkyblockIndex::load_dir(&path).ok())
            .unwrap_or_default();
        Self {
            autocomplete,
            bedwars,
            quickplay,
            skyblock,
        }
    }

    /// Counts per dataset, for logs and HUD debug output.
    pub fn summary(&self) -> HypixelSummary {
        HypixelSummary {
            autocomplete_commands: self.autocomplete.commands.len(),
            autocomplete_subcommands: self
                .autocomplete
                .subcommands
                .values()
                .filter(|values| !values.is_empty())
                .count(),
            bedwars_prestiges: self.bedwars.prestiges.len(),
            quickplay_games: self.quickplay.games.len(),
            skyblock_entries: self.skyblock.entries.len(),
        }
    }
}

const AUTOCOMPLETE_PATHS: &[&str] = &[
    "jar/assets/lunar/data/hypixel/autocomplete.json",
    "assets/lunar/data/hypixel/autocomplete.json",
    "lunar/data/hypixel/autocomplete.json",
    "data/hypixel/autocomplete.json",
];

const BEDWARS_PATHS: &[&str] = &[
    "jar/assets/lunar/hypixel/bedwars_levels_format.json",
    "assets/lunar/hypixel/bedwars_levels_format.json",
    "hypixel/bedwars_levels_format.json",
];

const QUICKPLAY_PATHS: &[&str] = &[
    "install/offline/multiver/hypixel/quickplay.json",
    "offline/multiver/hypixel/quickplay.json",
    "multiver/hypixel/quickplay.json",
    "hypixel/quickplay.json",
];

const SKYBLOCK_DIRS: &[&str] = &[
    "install/offline/multiver/hypixel/skyblock",
    "offline/multiver/hypixel/skyblock",
    "multiver/hypixel/skyblock",
    "hypixel/skyblock",
];

fn find_file(root: &Path, candidates: &[&str]) -> Option<PathBuf> {
    candidates
        .iter()
        .map(|candidate| root.join(candidate))
        .find(|path| path.is_file())
}

fn find_dir(root: &Path, candidates: &[&str]) -> Option<PathBuf> {
    candidates
        .iter()
        .map(|candidate| root.join(candidate))
        .find(|path| path.is_dir())
}

fn read_capped(path: &Path) -> HypixelResult<String> {
    let meta = fs::metadata(path)?;
    if meta.len() > MAX_INPUT_BYTES {
        return Err(HypixelError::Limit {
            what: "json file",
            limit: MAX_INPUT_BYTES as usize,
        });
    }
    Ok(fs::read_to_string(path)?)
}

fn parse_document(text: &str) -> HypixelResult<Value> {
    if text.len() as u64 > MAX_INPUT_BYTES {
        return Err(HypixelError::Limit {
            what: "json input",
            limit: MAX_INPUT_BYTES as usize,
        });
    }
    Ok(serde_json::from_str(text)?)
}

fn str_field<'a>(map: &'a serde_json::Map<String, Value>, names: &[&str]) -> Option<&'a str> {
    for name in names {
        if let Some(Value::String(value)) = map.get(*name) {
            return Some(value);
        }
    }
    None
}

fn num_field(map: &serde_json::Map<String, Value>, names: &[&str]) -> Option<i64> {
    for name in names {
        match map.get(*name) {
            Some(Value::Number(number)) => {
                if let Some(value) = number.as_i64() {
                    return Some(value);
                }
                if let Some(value) = number.as_f64() {
                    return Some(value as i64);
                }
            }
            Some(Value::String(text)) => {
                if let Ok(value) = text.parse::<i64>() {
                    return Some(value);
                }
            }
            _ => {}
        }
    }
    None
}

fn clamp_i32(value: i64) -> i32 {
    value.clamp(i32::MIN as i64, i32::MAX as i64) as i32
}

fn push_unique(list: &mut Vec<String>, value: String) {
    if !list.iter().any(|existing| existing == &value) {
        list.push(value);
    }
}

fn entry_values(node: &Value) -> Vec<String> {
    let mut out = Vec::new();
    collect_values(node, 0, &mut out);
    out
}

fn collect_values(node: &Value, depth: usize, out: &mut Vec<String>) {
    if depth > MAX_AUTOCOMPLETE_DEPTH || out.len() >= MAX_AUTOCOMPLETE_VALUES {
        return;
    }
    match node {
        Value::Array(items) => {
            for item in items {
                if let Some(text) = item.as_str() {
                    push_unique(out, text.to_string());
                }
            }
        }
        Value::Object(map) => {
            if let Some(Value::Array(items)) = map.get("__values__") {
                for item in items {
                    if let Some(text) = item.as_str() {
                        push_unique(out, text.to_string());
                    }
                }
            }
            for (key, child) in map {
                if key == "__values__" {
                    continue;
                }
                for alias in key.split('|').map(str::trim).filter(|alias| !alias.is_empty()) {
                    push_unique(out, alias.to_string());
                }
                collect_values(child, depth + 1, out);
            }
        }
        _ => {}
    }
}

fn flatten_quickplay(
    node: &Value,
    inherited_server: Option<&str>,
    mode_path: &[String],
    out: &mut Vec<QuickplayGame>,
) {
    if out.len() >= MAX_QUICKPLAY_GAMES {
        return;
    }
    let Value::Object(map) = node else {
        return;
    };
    let id = str_field(map, &["key", "id"]).map(str::to_string);
    let name = str_field(map, &["name", "display", "display_name"]).map(str::to_string);
    let explicit_server = str_field(map, &["server", "server_type", "gametype"]).map(str::to_string);
    let explicit_mode = str_field(map, &["mode"]).map(str::to_string);

    let server = explicit_server
        .clone()
        .or_else(|| inherited_server.map(str::to_string));
    let mode = explicit_mode.or_else(|| {
        if mode_path.is_empty() {
            None
        } else {
            Some(mode_path.join(" / "))
        }
    });

    if let Some(id) = id.clone() {
        out.push(QuickplayGame {
            name: name.clone().unwrap_or_else(|| id.clone()),
            id,
            server: server.clone(),
            mode,
        });
    }

    if let Some(modes) = map.get("modes").and_then(Value::as_array) {
        let mut child_path = mode_path.to_vec();
        if let Some(name) = &name {
            child_path.push(name.clone());
        }
        let child_server = explicit_server
            .or_else(|| server.clone())
            .or_else(|| id.clone());
        for child in modes {
            if out.len() >= MAX_QUICKPLAY_GAMES {
                break;
            }
            flatten_quickplay(child, child_server.as_deref(), &child_path, out);
        }
    }
}

fn collect_json_files(dir: &Path, depth: usize, out: &mut Vec<PathBuf>) -> HypixelResult<()> {
    if depth > MAX_SKYBLOCK_DEPTH {
        return Ok(());
    }
    let read = fs::read_dir(dir)?;
    let mut entries: Vec<PathBuf> = Vec::new();
    for entry in read {
        match entry {
            Ok(entry) => entries.push(entry.path()),
            Err(_) => continue,
        }
    }
    entries.sort();
    for path in entries {
        if path.is_dir() {
            collect_json_files(&path, depth + 1, out)?;
        } else if path
            .extension()
            .and_then(|extension| extension.to_str())
            .map(|extension| extension.eq_ignore_ascii_case("json"))
            .unwrap_or(false)
        {
            out.push(path);
        }
    }
    Ok(())
}

fn relative_key(root: &Path, file: &Path) -> String {
    let relative = file.strip_prefix(root).unwrap_or(file);
    let relative = relative.with_extension("");
    relative
        .components()
        .filter_map(|component| match component {
            std::path::Component::Normal(part) => Some(part.to_string_lossy().into_owned()),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join("/")
}

fn starts_with_ignore_case(value: &str, prefix: &str) -> bool {
    let mut chars = value.chars();
    prefix
        .chars()
        .all(|wanted| match chars.next() {
            Some(actual) => actual.eq_ignore_ascii_case(&wanted),
            None => false,
        })
}

// ---------------------------------------------------------------------------
// HTTP transport
// ---------------------------------------------------------------------------

/// Base URL of the Hypixel public API.
pub const HYPIXEL_API_BASE_URL: &str = "https://api.hypixel.net";

/// Environment variable the API key is read from. No key is ever compiled in.
pub const API_KEY_ENV: &str = "HYPIXEL_API_KEY";

/// Hard ceiling for one API response body, in bytes.
pub const MAX_RESPONSE_BYTES: usize = 8 * 1024 * 1024;

/// HTTP methods the API layer uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HttpMethod {
    /// `GET`.
    Get,
}

/// One outbound HTTP request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HttpRequest {
    /// Method.
    pub method: HttpMethod,
    /// Absolute URL.
    pub url: String,
    /// Header name/value pairs, sent in order.
    pub headers: Vec<(String, String)>,
    /// Optional request body.
    pub body: Option<String>,
}

/// One HTTP response.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HttpResponse {
    /// HTTP status code.
    pub status: u16,
    /// Header name/value pairs.
    pub headers: Vec<(String, String)>,
    /// Raw body bytes.
    pub body: Vec<u8>,
}

impl HttpResponse {
    /// A JSON response with the given status and body text.
    pub fn json(status: u16, body: impl Into<String>) -> Self {
        Self {
            status,
            headers: vec![("content-type".to_string(), "application/json".to_string())],
            body: body.into().into_bytes(),
        }
    }

    /// Case-insensitive header lookup.
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(key, _)| key.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.as_str())
    }

    /// True for 2xx.
    pub fn is_success(&self) -> bool {
        (200..300).contains(&self.status)
    }

    /// Body as lossy UTF-8 text.
    pub fn body_text(&self) -> String {
        String::from_utf8_lossy(&self.body).into_owned()
    }
}

/// Failure from an [`HttpTransport`] implementation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransportError {
    /// Human-readable detail.
    pub detail: String,
}

impl TransportError {
    /// Build one from any displayable detail.
    pub fn new(detail: impl Into<String>) -> Self {
        Self {
            detail: detail.into(),
        }
    }
}

impl fmt::Display for TransportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.detail)
    }
}

impl std::error::Error for TransportError {}

/// Injected transport. The real implementation lives in the host binary; this
/// crate ships the trait and [`MockHttpTransport`] so every test runs offline.
///
/// Implementations must not follow redirects (the API key must not travel to
/// another host) and must read at most [`MAX_RESPONSE_BYTES`] plus one byte.
pub trait HttpTransport: Send + Sync {
    /// Perform one request.
    fn execute(&self, request: &HttpRequest) -> Result<HttpResponse, TransportError>;
}

#[derive(Debug, Default)]
struct MockHttpState {
    responses: std::collections::VecDeque<Result<HttpResponse, TransportError>>,
    requests: Vec<HttpRequest>,
}

/// Scripted in-memory transport: queue responses, inspect recorded requests.
/// Clones share the same queue and log.
#[derive(Debug, Clone, Default)]
pub struct MockHttpTransport {
    state: std::sync::Arc<std::sync::Mutex<MockHttpState>>,
}

impl MockHttpTransport {
    /// Empty transport with no scripted responses.
    pub fn new() -> Self {
        Self::default()
    }

    fn with_state<T>(&self, f: impl FnOnce(&mut MockHttpState) -> T) -> T {
        let mut state = self
            .state
            .lock()
            .unwrap_or_else(|poison| poison.into_inner());
        f(&mut state)
    }

    /// Queue one response or failure.
    pub fn push(&self, response: Result<HttpResponse, TransportError>) {
        self.with_state(|state| state.responses.push_back(response));
    }

    /// Queue a successful response.
    pub fn push_response(&self, response: HttpResponse) {
        self.push(Ok(response));
    }

    /// Queue a JSON response.
    pub fn push_json(&self, status: u16, body: impl Into<String>) {
        self.push_response(HttpResponse::json(status, body));
    }

    /// Queue a transport failure.
    pub fn push_error(&self, error: TransportError) {
        self.push(Err(error));
    }

    /// Responses still queued.
    pub fn pending(&self) -> usize {
        self.with_state(|state| state.responses.len())
    }

    /// Every request received so far, in order.
    pub fn requests(&self) -> Vec<HttpRequest> {
        self.with_state(|state| state.requests.clone())
    }

    /// Number of requests received so far.
    pub fn request_count(&self) -> usize {
        self.with_state(|state| state.requests.len())
    }
}

impl HttpTransport for MockHttpTransport {
    fn execute(&self, request: &HttpRequest) -> Result<HttpResponse, TransportError> {
        self.with_state(|state| {
            state.requests.push(request.clone());
            state
                .responses
                .pop_front()
                .unwrap_or_else(|| Err(TransportError::new("mock transport has no scripted response")))
        })
    }
}

// ---------------------------------------------------------------------------
// Rate limits, backoff, clock, cache
// ---------------------------------------------------------------------------

/// Rate-limit budget reported by the API headers.
///
/// The API sends `RateLimit-Limit` (requests per minute), `RateLimit-Remaining`
/// and `RateLimit-Reset` (seconds). Keyless endpoints send none, so
/// [`RateLimit::from_headers`] returns `None` for them.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct RateLimit {
    /// Requests allowed per minute.
    pub limit: u32,
    /// Requests left in the window.
    pub remaining: u32,
    /// Seconds until the window resets.
    pub reset_secs: u64,
}

impl RateLimit {
    /// Parse the `RateLimit-*` headers, case-insensitively.
    pub fn from_headers(headers: &[(String, String)]) -> Option<Self> {
        let find = |name: &str| {
            headers
                .iter()
                .find(|(key, _)| key.eq_ignore_ascii_case(name))
                .map(|(_, value)| value.trim())
        };
        let limit = find("ratelimit-limit");
        let remaining = find("ratelimit-remaining");
        let reset = find("ratelimit-reset");
        if limit.is_none() && remaining.is_none() && reset.is_none() {
            return None;
        }
        Some(Self {
            limit: limit.and_then(parse_u32).unwrap_or(0),
            remaining: remaining.and_then(parse_u32).unwrap_or(0),
            reset_secs: reset.and_then(parse_u64).unwrap_or(0),
        })
    }

    /// True when the window is spent.
    pub fn exhausted(&self) -> bool {
        self.remaining == 0
    }
}

fn parse_u32(text: &str) -> Option<u32> {
    text.trim().parse().ok()
}

fn parse_u64(text: &str) -> Option<u64> {
    text.trim().parse().ok()
}

/// Deterministic exponential backoff for retried requests.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Backoff {
    base_ms: u64,
    max_ms: u64,
    attempt: u32,
}

impl Backoff {
    /// New backoff: `base` ms doubling per attempt, capped at `max` ms.
    pub fn new(base_ms: u64, max_ms: u64) -> Self {
        let base_ms = base_ms.max(1);
        Self {
            base_ms,
            max_ms: max_ms.max(base_ms),
            attempt: 0,
        }
    }

    /// Attempts recorded since the last reset.
    pub fn attempt(&self) -> u32 {
        self.attempt
    }

    /// Next delay in ms (`base * 2^attempt`, capped) and record the attempt.
    pub fn next_delay_ms(&mut self) -> u64 {
        let shift = self.attempt.min(31);
        let delay = self.base_ms.saturating_mul(1u64 << shift).min(self.max_ms);
        self.attempt = self.attempt.saturating_add(1);
        delay
    }

    /// Forget the attempts.
    pub fn reset(&mut self) {
        self.attempt = 0;
    }
}

impl Default for Backoff {
    fn default() -> Self {
        Self::new(1_000, 60_000)
    }
}

/// Time source. The client uses [`SystemClock`]; tests use [`ManualClock`].
pub trait Clock: Send + Sync {
    /// Milliseconds since the Unix epoch.
    fn now_ms(&self) -> u64;
}

/// Wall clock.
#[derive(Debug, Clone, Copy, Default)]
pub struct SystemClock;

impl Clock for SystemClock {
    fn now_ms(&self) -> u64 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|duration| duration.as_millis() as u64)
            .unwrap_or(0)
    }
}

/// Deterministic clock for tests.
#[derive(Debug, Default)]
pub struct ManualClock {
    now_ms: std::sync::atomic::AtomicU64,
}

impl ManualClock {
    /// Start at an arbitrary epoch ms.
    pub fn new(now_ms: u64) -> Self {
        Self {
            now_ms: std::sync::atomic::AtomicU64::new(now_ms),
        }
    }

    /// Jump to an absolute time.
    pub fn set(&self, now_ms: u64) {
        self.now_ms
            .store(now_ms, std::sync::atomic::Ordering::SeqCst);
    }

    /// Move forward.
    pub fn advance(&self, delta_ms: u64) {
        self.now_ms
            .fetch_add(delta_ms, std::sync::atomic::Ordering::SeqCst);
    }
}

impl Clock for ManualClock {
    fn now_ms(&self) -> u64 {
        self.now_ms.load(std::sync::atomic::Ordering::SeqCst)
    }
}

/// Endpoint class, which picks the cache TTL.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum EndpointClass {
    /// `/v2/status` - volatile presence.
    Status,
    /// `/v2/recentgames` - short history.
    RecentGames,
    /// `/v2/player` - player document.
    Player,
    /// `/v2/guild` - guild document.
    Guild,
    /// `/skyblock/profiles` - keyed profile bundle.
    SkyblockProfiles,
    /// `/skyblock/auctions` - price feed.
    Auction,
    /// `/skyblock/bazaar` - price feed.
    Bazaar,
    /// `/skyblock/firesales` - slow feed.
    Firesale,
    /// Static resources (games, items, skills, collections, election, bingo).
    Resources,
}

impl EndpointClass {
    /// Cache lifetime for this class, in milliseconds.
    ///
    /// Player data is cached for minutes, price feeds for a minute, and
    /// resource documents for a day - the API policy expects hours-to-days
    /// caching, not per-tick polling.
    pub fn ttl_ms(self) -> u64 {
        match self {
            EndpointClass::Status => 60_000,
            EndpointClass::RecentGames => 5 * 60_000,
            EndpointClass::Player => 15 * 60_000,
            EndpointClass::Guild => 30 * 60_000,
            EndpointClass::SkyblockProfiles => 15 * 60_000,
            EndpointClass::Auction => 60_000,
            EndpointClass::Bazaar => 60_000,
            EndpointClass::Firesale => 10 * 60_000,
            EndpointClass::Resources => 24 * 60 * 60_000,
        }
    }
}

/// Default number of cached responses kept by one client.
pub const DEFAULT_CACHE_ENTRIES: usize = 256;

#[derive(Debug, Clone, PartialEq)]
struct CacheEntry<V> {
    value: V,
    inserted_ms: u64,
    class: EndpointClass,
}

/// Bounded TTL cache keyed by request path.
#[derive(Debug, Clone)]
pub struct Cache<V> {
    entries: BTreeMap<String, CacheEntry<V>>,
    max_entries: usize,
}

impl<V: Clone> Cache<V> {
    /// Empty cache with a hard entry cap.
    pub fn new(max_entries: usize) -> Self {
        Self {
            entries: BTreeMap::new(),
            max_entries: max_entries.max(1),
        }
    }

    /// Entries held, fresh or stale.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// True when nothing is cached.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Fresh entry only: ages past the class TTL count as a miss.
    pub fn get(&self, key: &str, now_ms: u64) -> Option<&V> {
        self.entries
            .get(key)
            .filter(|entry| now_ms.saturating_sub(entry.inserted_ms) < entry.class.ttl_ms())
            .map(|entry| &entry.value)
    }

    /// Last value regardless of age, for serving while rate limited.
    pub fn get_stale(&self, key: &str) -> Option<&V> {
        self.entries.get(key).map(|entry| &entry.value)
    }

    /// Insert, evicting the oldest insertion when at capacity.
    pub fn insert(&mut self, key: impl Into<String>, class: EndpointClass, value: V, now_ms: u64) {
        let key = key.into();
        if !self.entries.contains_key(&key) && self.entries.len() >= self.max_entries {
            let oldest = self
                .entries
                .iter()
                .min_by_key(|(_, entry)| entry.inserted_ms)
                .map(|(key, _)| key.clone());
            if let Some(oldest) = oldest {
                self.entries.remove(&oldest);
            }
        }
        self.entries.insert(
            key,
            CacheEntry {
                value,
                inserted_ms: now_ms,
                class,
            },
        );
    }

    /// Drop expired entries; returns how many were removed.
    pub fn remove_expired(&mut self, now_ms: u64) -> usize {
        let before = self.entries.len();
        self.entries
            .retain(|_, entry| now_ms.saturating_sub(entry.inserted_ms) < entry.class.ttl_ms());
        before - self.entries.len()
    }

    /// Drop everything.
    pub fn clear(&mut self) {
        self.entries.clear();
    }
}

impl<V: Clone> Default for Cache<V> {
    fn default() -> Self {
        Self::new(DEFAULT_CACHE_ENTRIES)
    }
}

// ---------------------------------------------------------------------------
// API client
// ---------------------------------------------------------------------------

#[derive(Debug)]
struct ClientState {
    cache: Cache<Value>,
    rate_limit: Option<RateLimit>,
    limited_until_ms: u64,
    backoff: Backoff,
}

impl Default for ClientState {
    fn default() -> Self {
        Self {
            cache: Cache::default(),
            rate_limit: None,
            limited_until_ms: 0,
            backoff: Backoff::default(),
        }
    }
}

/// Hypixel public API client over an injected [`HttpTransport`].
///
/// The API key is never compiled in: pass it with
/// [`HypixelClient::with_api_key`] or read it from the environment with
/// [`HypixelClient::from_env`]. Without a key only keyless endpoints work;
/// keyed calls return [`HypixelError::MissingApiKey`] without touching the
/// transport.
///
/// Responses are cached per request path for the [`EndpointClass`] TTL, the
/// `RateLimit-*` headers are recorded, and an HTTP 429 serves the stale cache
/// entry when one exists, then blocks new requests for the reported reset
/// window.
pub struct HypixelClient<T: HttpTransport> {
    transport: T,
    base_url: String,
    api_key: Option<String>,
    clock: std::sync::Arc<dyn Clock>,
    state: std::sync::Mutex<ClientState>,
}

impl<T: HttpTransport> HypixelClient<T> {
    /// Client with no API key and the default base URL.
    pub fn new(transport: T) -> Self {
        Self {
            transport,
            base_url: HYPIXEL_API_BASE_URL.to_string(),
            api_key: None,
            clock: std::sync::Arc::new(SystemClock),
            state: std::sync::Mutex::new(ClientState::default()),
        }
    }

    /// Set the API key (from an argument or a config file - never shipped).
    pub fn with_api_key(mut self, key: impl Into<String>) -> Self {
        self.api_key = Some(key.into());
        self
    }

    /// Read the API key from [`API_KEY_ENV`], if set and non-empty.
    pub fn from_env(self) -> Self {
        match std::env::var(API_KEY_ENV) {
            Ok(key) if !key.trim().is_empty() => self.with_api_key(key.trim()),
            _ => self,
        }
    }

    /// Override the base URL (tests, proxies).
    pub fn with_base_url(mut self, url: impl Into<String>) -> Self {
        self.base_url = url.into().trim_end_matches('/').to_string();
        self
    }

    /// Inject a clock (tests).
    pub fn with_clock(mut self, clock: std::sync::Arc<dyn Clock>) -> Self {
        self.clock = clock;
        self
    }

    /// True when a key is configured.
    pub fn has_api_key(&self) -> bool {
        self.api_key.is_some()
    }

    /// Last `RateLimit-*` budget seen, if any.
    pub fn rate_limit(&self) -> Option<RateLimit> {
        self.lock().rate_limit
    }

    /// Cached responses held (fresh or stale).
    pub fn cached_entries(&self) -> usize {
        self.lock().cache.len()
    }

    /// Drop the response cache.
    pub fn clear_cache(&self) {
        self.lock().cache.clear();
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, ClientState> {
        self.state
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
    }

    fn fetch(
        &self,
        class: EndpointClass,
        path: &str,
        query: &[(&str, &str)],
        requires_key: bool,
    ) -> HypixelResult<Value> {
        if requires_key && self.api_key.is_none() {
            return Err(HypixelError::MissingApiKey);
        }
        let cache_key = build_url("", path, query);
        let now = self.clock.now_ms();
        {
            let state = self.lock();
            if let Some(value) = state.cache.get(&cache_key, now) {
                return Ok(value.clone());
            }
            if now < state.limited_until_ms {
                if let Some(value) = state.cache.get_stale(&cache_key) {
                    return Ok(value.clone());
                }
                return Err(HypixelError::RateLimited {
                    retry_after_secs: (state.limited_until_ms - now + 999) / 1000,
                });
            }
        }

        let url = build_url(&self.base_url, path, query);
        let mut headers = vec![("accept".to_string(), "application/json".to_string())];
        if let Some(key) = &self.api_key {
            headers.push(("API-Key".to_string(), key.clone()));
        }
        let request = HttpRequest {
            method: HttpMethod::Get,
            url,
            headers,
            body: None,
        };
        let response = self
            .transport
            .execute(&request)
            .map_err(HypixelError::Transport)?;
        let rate_limit = RateLimit::from_headers(&response.headers);

        {
            let mut state = self.lock();
            if let Some(limit) = rate_limit {
                state.rate_limit = Some(limit);
            }
        }

        if response.status == 429 {
            let retry_after = response
                .header("retry-after")
                .and_then(parse_u64)
                .or_else(|| rate_limit.map(|limit| limit.reset_secs))
                .unwrap_or(1);
            let mut state = self.lock();
            state.limited_until_ms = now.saturating_add(retry_after.saturating_mul(1_000));
            let _delay = state.backoff.next_delay_ms();
            if let Some(value) = state.cache.get_stale(&cache_key) {
                return Ok(value.clone());
            }
            return Err(HypixelError::RateLimited {
                retry_after_secs: retry_after,
            });
        }

        if !response.is_success() {
            return Err(HypixelError::Api {
                status: response.status,
                message: api_error_message(&response),
            });
        }
        if response.body.len() > MAX_RESPONSE_BYTES {
            return Err(HypixelError::Limit {
                what: "api response",
                limit: MAX_RESPONSE_BYTES,
            });
        }
        let value: Value = serde_json::from_slice(&response.body)
            .map_err(|_| HypixelError::Malformed { what: "api response json" })?;
        if let Some(false) = value.get("success").and_then(Value::as_bool) {
            let message = value
                .get("cause")
                .and_then(Value::as_str)
                .unwrap_or("request failed")
                .to_string();
            return Err(HypixelError::Api {
                status: response.status,
                message,
            });
        }

        let mut state = self.lock();
        state.backoff.reset();
        state.cache.insert(cache_key, class, value.clone(), now);
        Ok(value)
    }

    fn typed<M: serde::de::DeserializeOwned>(
        &self,
        what: &'static str,
        class: EndpointClass,
        path: &str,
        query: &[(&str, &str)],
        requires_key: bool,
    ) -> HypixelResult<M> {
        let value = self.fetch(class, path, query, requires_key)?;
        serde_json::from_value(value).map_err(|_| HypixelError::Malformed { what })
    }

    /// `/v2/player` - full player document (keyed).
    pub fn player(&self, uuid: &str) -> HypixelResult<PlayerResponse> {
        self.typed(
            "player",
            EndpointClass::Player,
            "/v2/player",
            &[("uuid", uuid)],
            true,
        )
    }

    /// `/v2/recentgames` - recent games for a player (keyed).
    pub fn recent_games(&self, uuid: &str) -> HypixelResult<RecentGames> {
        self.typed(
            "recentgames",
            EndpointClass::RecentGames,
            "/v2/recentgames",
            &[("uuid", uuid)],
            true,
        )
    }

    /// `/v2/status` - online state and current session (keyed).
    pub fn status(&self, uuid: &str) -> HypixelResult<Status> {
        self.typed(
            "status",
            EndpointClass::Status,
            "/v2/status",
            &[("uuid", uuid)],
            true,
        )
    }

    /// `/v2/guild` by name (keyed).
    pub fn guild_by_name(&self, name: &str) -> HypixelResult<GuildSummary> {
        self.typed(
            "guild",
            EndpointClass::Guild,
            "/v2/guild",
            &[("name", name)],
            true,
        )
    }

    /// `/v2/guild` by player uuid (keyed).
    pub fn guild_by_player(&self, uuid: &str) -> HypixelResult<GuildSummary> {
        self.typed(
            "guild",
            EndpointClass::Guild,
            "/v2/guild",
            &[("player", uuid)],
            true,
        )
    }

    /// `/v2/guild` by guild id (keyed).
    pub fn guild_by_id(&self, id: &str) -> HypixelResult<GuildSummary> {
        self.typed(
            "guild",
            EndpointClass::Guild,
            "/v2/guild",
            &[("id", id)],
            true,
        )
    }

    /// `/v2/resources/games` - GameType metadata (keyless).
    pub fn resources_games(&self) -> HypixelResult<ResourceGames> {
        self.typed(
            "resources/games",
            EndpointClass::Resources,
            "/v2/resources/games",
            &[],
            false,
        )
    }

    /// `/resources/skyblock/collections` (keyless).
    pub fn skyblock_collections(&self) -> HypixelResult<CollectionsResource> {
        self.typed(
            "resources/skyblock/collections",
            EndpointClass::Resources,
            "/resources/skyblock/collections",
            &[],
            false,
        )
    }

    /// `/resources/skyblock/skills` (keyless).
    pub fn skyblock_skills(&self) -> HypixelResult<SkillsResource> {
        self.typed(
            "resources/skyblock/skills",
            EndpointClass::Resources,
            "/resources/skyblock/skills",
            &[],
            false,
        )
    }

    /// `/resources/skyblock/items` (keyless).
    pub fn skyblock_items(&self) -> HypixelResult<ItemsResource> {
        self.typed(
            "resources/skyblock/items",
            EndpointClass::Resources,
            "/resources/skyblock/items",
            &[],
            false,
        )
    }

    /// `/resources/skyblock/election` (keyless).
    pub fn skyblock_election(&self) -> HypixelResult<ElectionResource> {
        self.typed(
            "resources/skyblock/election",
            EndpointClass::Resources,
            "/resources/skyblock/election",
            &[],
            false,
        )
    }

    /// `/resources/skyblock/bingo` (keyless).
    pub fn skyblock_bingo(&self) -> HypixelResult<BingoResource> {
        self.typed(
            "resources/skyblock/bingo",
            EndpointClass::Resources,
            "/resources/skyblock/bingo",
            &[],
            false,
        )
    }

    /// `/skyblock/auctions` - one auction page (keyless).
    pub fn skyblock_auctions(&self, page: u32) -> HypixelResult<AuctionsResponse> {
        let page = page.to_string();
        self.typed(
            "skyblock/auctions",
            EndpointClass::Auction,
            "/skyblock/auctions",
            &[("page", page.as_str())],
            false,
        )
    }

    /// `/skyblock/bazaar` - product prices (keyless).
    pub fn skyblock_bazaar(&self) -> HypixelResult<BazaarResponse> {
        self.typed(
            "skyblock/bazaar",
            EndpointClass::Bazaar,
            "/skyblock/bazaar",
            &[],
            false,
        )
    }

    /// `/skyblock/firesales` - active fire sales (keyless).
    pub fn skyblock_firesales(&self) -> HypixelResult<FiresalesResponse> {
        self.typed(
            "skyblock/firesales",
            EndpointClass::Firesale,
            "/skyblock/firesales",
            &[],
            false,
        )
    }

    /// `/skyblock/profiles` - every profile for a player (keyed).
    pub fn skyblock_profiles(&self, uuid: &str) -> HypixelResult<ProfilesResponse> {
        self.typed(
            "skyblock/profiles",
            EndpointClass::SkyblockProfiles,
            "/skyblock/profiles",
            &[("uuid", uuid)],
            true,
        )
    }
}

fn api_error_message(response: &HttpResponse) -> String {
    if let Ok(value) = serde_json::from_slice::<Value>(&response.body) {
        if let Some(cause) = value.get("cause").and_then(Value::as_str) {
            return cause.to_string();
        }
        if let Some(error) = value.get("error").and_then(Value::as_str) {
            return error.to_string();
        }
    }
    let text = response.body_text();
    let text = text.trim();
    if text.is_empty() {
        format!("HTTP {}", response.status)
    } else {
        text.chars().take(256).collect()
    }
}

fn build_url(base: &str, path: &str, query: &[(&str, &str)]) -> String {
    let mut url = format!("{base}{path}");
    if query.is_empty() {
        return url;
    }
    url.push('?');
    for (index, (name, value)) in query.iter().enumerate() {
        if index > 0 {
            url.push('&');
        }
        url.push_str(&percent_encode(name));
        url.push('=');
        url.push_str(&percent_encode(value));
    }
    url
}

fn percent_encode(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for byte in value.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(byte as char)
            }
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

// ---------------------------------------------------------------------------
// Typed models - player, status, recent games, guild
// ---------------------------------------------------------------------------

/// Hard ceiling on any JSON list kept from an API payload.
pub const MAX_LIST_ENTRIES: usize = 4096;

use serde::Deserialize;

fn deserialize_capped_vec<'de, D, T>(deserializer: D) -> Result<Vec<T>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Deserialize<'de>,
{
    let items = Vec::<T>::deserialize(deserializer)?;
    Ok(items.into_iter().take(MAX_LIST_ENTRIES).collect())
}

/// `/v2/player` envelope. `player` is `None` for an unknown uuid.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct PlayerResponse {
    /// Whether the request succeeded.
    pub success: bool,
    /// The player document.
    pub player: Option<Player>,
}

/// `/v2/player` player document.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Player {
    /// Undashed uuid.
    pub uuid: Option<String>,
    /// In-game name.
    pub displayname: Option<String>,
    /// Legacy rank field (`"ADMIN"`, `"NONE"`).
    pub rank: Option<String>,
    /// Legacy store rank.
    #[serde(rename = "packageRank")]
    pub package_rank: Option<String>,
    /// Current store rank.
    #[serde(rename = "newPackageRank")]
    pub new_package_rank: Option<String>,
    /// Monthly rank (`"NONE"` when unset).
    #[serde(rename = "monthlyPackageRank")]
    pub monthly_package_rank: Option<String>,
    /// Rendered rank prefix, when present.
    pub prefix: Option<String>,
    /// First login, epoch ms.
    #[serde(rename = "firstLogin")]
    pub first_login: Option<u64>,
    /// Last login, epoch ms.
    #[serde(rename = "lastLogin")]
    pub last_login: Option<u64>,
    /// Last logout, epoch ms.
    #[serde(rename = "lastLogout")]
    pub last_logout: Option<u64>,
    /// Network experience.
    #[serde(rename = "networkExp")]
    pub network_exp: f64,
    /// Karma.
    pub karma: i64,
    /// Legacy network level field.
    pub level: f64,
    /// Per-game stat objects, keyed by database name (`"Bedwars"`).
    pub stats: BTreeMap<String, Value>,
    /// Achievement progress.
    pub achievements: BTreeMap<String, Value>,
    /// Guild id, when in one.
    pub guild: Option<String>,
    /// Everything else the API returned.
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

impl Player {
    /// Raw stats object for one game database (`"Bedwars"`, `"SkyBlock"`...).
    pub fn stats_for(&self, database: &str) -> Option<&Value> {
        self.stats.get(database)
    }

    /// Bedwars stats (default when absent, error when malformed).
    pub fn bedwars(&self) -> HypixelResult<BedwarsStats> {
        stats_typed(&self.stats, "Bedwars")
    }

    /// SkyWars stats.
    pub fn skywars(&self) -> HypixelResult<SkyWarsStats> {
        stats_typed(&self.stats, "SkyWars")
    }

    /// Duels stats.
    pub fn duels(&self) -> HypixelResult<DuelsStats> {
        stats_typed(&self.stats, "Duels")
    }

    /// Pit stats.
    pub fn pit(&self) -> HypixelResult<PitStats> {
        stats_typed(&self.stats, "Pit")
    }

    /// SkyBlock stats.
    pub fn skyblock(&self) -> HypixelResult<SkyblockPlayerStats> {
        stats_typed(&self.stats, "SkyBlock")
    }

    /// Bedwars star level derived from `Experience`.
    pub fn bedwars_level(&self) -> HypixelResult<i32> {
        Ok(bedwars_level_from_experience(self.bedwars()?.experience))
    }
}

fn stats_typed<T: serde::de::DeserializeOwned + Default>(
    stats: &BTreeMap<String, Value>,
    database: &str,
) -> HypixelResult<T> {
    match stats.get(database) {
        Some(value) => serde_json::from_value(value.clone())
            .map_err(|_| HypixelError::Malformed { what: "player stats" }),
        None => Ok(T::default()),
    }
}

/// `player.stats.Bedwars` - global Bedwars counters.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct BedwarsStats {
    /// Raw XP; the star level is derived from it.
    #[serde(rename = "Experience")]
    pub experience: f64,
    /// Wins.
    #[serde(rename = "wins_bedwars")]
    pub wins: u64,
    /// Losses.
    #[serde(rename = "losses_bedwars")]
    pub losses: u64,
    /// Kills.
    #[serde(rename = "kills_bedwars")]
    pub kills: u64,
    /// Deaths.
    #[serde(rename = "deaths_bedwars")]
    pub deaths: u64,
    /// Final kills.
    #[serde(rename = "final_kills_bedwars")]
    pub final_kills: u64,
    /// Final deaths.
    #[serde(rename = "final_deaths_bedwars")]
    pub final_deaths: u64,
    /// Beds broken.
    #[serde(rename = "beds_broken_bedwars")]
    pub beds_broken: u64,
    /// Beds lost.
    #[serde(rename = "beds_lost_bedwars")]
    pub beds_lost: u64,
    /// Current winstreak.
    #[serde(rename = "winstreak")]
    pub winstreak: u64,
    /// Games played.
    #[serde(rename = "games_played_bedwars")]
    pub games_played: u64,
    /// Coins.
    #[serde(rename = "coins")]
    pub coins: u64,
    /// Per-mode counters (`eight_one_wins_bedwars`, ...) and anything else.
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

impl BedwarsStats {
    /// Star level from this stat block.
    pub fn level(&self) -> i32 {
        bedwars_level_from_experience(self.experience)
    }

    /// Final kill/death ratio (`f64::INFINITY` when no final deaths).
    pub fn final_kd(&self) -> f64 {
        if self.final_deaths == 0 {
            self.final_kills as f64
        } else {
            self.final_kills as f64 / self.final_deaths as f64
        }
    }
}

/// `player.stats.SkyWars` - global SkyWars counters.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct SkyWarsStats {
    /// Wins.
    pub wins: u64,
    /// Losses.
    pub losses: u64,
    /// Kills.
    pub kills: u64,
    /// Deaths.
    pub deaths: u64,
    /// Coins.
    pub coins: u64,
    /// Souls.
    pub souls: u64,
    /// Preformatted level (`"12⋆"`).
    #[serde(rename = "levelFormatted")]
    pub level_formatted: Option<String>,
    /// Anything else.
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

/// `player.stats.Duels` - global Duels counters.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct DuelsStats {
    /// Wins.
    pub wins: u64,
    /// Losses.
    pub losses: u64,
    /// Kills.
    pub kills: u64,
    /// Deaths.
    pub deaths: u64,
    /// Coins.
    pub coins: u64,
    /// Current winstreak.
    #[serde(rename = "current_winstreak")]
    pub current_winstreak: u64,
    /// Anything else.
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

/// `player.stats.Pit` - Pit profile and counters.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct PitStats {
    /// Lobby profile data.
    pub profile: BTreeMap<String, Value>,
    /// `pit_stats_ptl` counters.
    pub pit_stats_ptl: BTreeMap<String, Value>,
    /// Anything else.
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

impl PitStats {
    /// One integer counter from `pit_stats_ptl` (0 when absent).
    pub fn stat(&self, key: &str) -> i64 {
        self.pit_stats_ptl
            .get(key)
            .and_then(Value::as_i64)
            .unwrap_or(0)
    }
}

/// `player.stats.SkyBlock` - per-profile blobs and counters.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct SkyblockPlayerStats {
    /// Profile summaries keyed by profile id.
    pub profiles: BTreeMap<String, Value>,
    /// Anything else.
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

/// `/v2/recentgames` response.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct RecentGames {
    /// Whether the request succeeded.
    pub success: bool,
    /// Player uuid the games belong to.
    pub uuid: Option<String>,
    /// Most recent games first.
    #[serde(deserialize_with = "deserialize_capped_vec")]
    pub games: Vec<RecentGame>,
}

/// One entry of [`RecentGames::games`].
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct RecentGame {
    /// Start, epoch ms.
    pub date: Option<u64>,
    /// GameType id (`"BEDWARS"`).
    #[serde(rename = "gameType")]
    pub game_type: Option<String>,
    /// Mode name.
    pub mode: Option<String>,
    /// Map name.
    pub map: Option<String>,
    /// End, epoch ms.
    pub ended: Option<u64>,
    /// Anything else.
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

/// `/v2/status` response.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Status {
    /// Whether the request succeeded.
    pub success: bool,
    /// Player uuid.
    pub uuid: Option<String>,
    /// Online in any lobby or game.
    pub online: bool,
    /// Current session, present when online.
    pub session: Option<Session>,
}

/// Active session inside [`Status`].
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Session {
    /// Online flag.
    pub online: bool,
    /// GameType id.
    #[serde(rename = "gameType")]
    pub game_type: Option<String>,
    /// Mode name.
    pub mode: Option<String>,
    /// Map name.
    pub map: Option<String>,
    /// Anything else.
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

/// `/v2/guild` response. `guild` is `None` when the lookup missed.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct GuildSummary {
    /// Whether the request succeeded.
    pub success: bool,
    /// The guild document.
    pub guild: Option<Guild>,
}

/// Guild document.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Guild {
    /// Guild id.
    #[serde(rename = "_id")]
    pub id: Option<String>,
    /// Name.
    pub name: Option<String>,
    /// Tag.
    pub tag: Option<String>,
    /// Tag colour (`"GRAY"`).
    #[serde(rename = "tagColor")]
    pub tag_color: Option<String>,
    /// Creation time, epoch ms.
    pub created: Option<u64>,
    /// Guild coins.
    pub coins: i64,
    /// Guild experience; the API has shipped both spellings.
    #[serde(alias = "expirience")]
    pub experience: f64,
    /// Description.
    pub description: Option<String>,
    /// Members.
    #[serde(deserialize_with = "deserialize_capped_vec")]
    pub members: Vec<GuildMember>,
    /// Everything else.
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

/// One guild member.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct GuildMember {
    /// Player uuid.
    pub uuid: Option<String>,
    /// Guild rank name.
    pub rank: Option<String>,
    /// Join time, epoch ms.
    pub joined: Option<u64>,
    /// Anything else.
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

// ---------------------------------------------------------------------------
// Typed models - keyless resources and SkyBlock catalogues
// ---------------------------------------------------------------------------

/// `/v2/resources/games` response.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct ResourceGames {
    /// Whether the request succeeded.
    pub success: bool,
    /// Server timestamp, epoch ms.
    #[serde(rename = "lastUpdated")]
    pub last_updated: u64,
    /// One entry per GameType.
    #[serde(deserialize_with = "deserialize_capped_vec")]
    pub games: Vec<GameTypeInfo>,
}

/// One GameType from [`ResourceGames`].
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct GameTypeInfo {
    /// Numeric GameType id.
    pub id: i64,
    /// Clean name (`"Bed Wars"`).
    pub name: String,
    /// Database name used under `player.stats` (`"Bedwars"`).
    #[serde(rename = "databaseName")]
    pub database_name: String,
    /// Mode id to mode name.
    #[serde(rename = "modeNames")]
    pub mode_names: BTreeMap<String, Value>,
    /// Anything else.
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

impl GameTypeInfo {
    /// Mode name for one mode id.
    pub fn mode_name(&self, id: &str) -> Option<&str> {
        self.mode_names.get(id).and_then(Value::as_str)
    }
}

/// `/resources/skyblock/collections` response.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct CollectionsResource {
    /// Whether the request succeeded.
    pub success: bool,
    /// Server timestamp, epoch ms.
    #[serde(rename = "lastUpdated")]
    pub last_updated: u64,
    /// Category name to category.
    pub collections: BTreeMap<String, CollectionCategory>,
}

/// One collection category (`"FARMING"`).
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct CollectionCategory {
    /// Display name.
    pub name: String,
    /// Item name to item.
    pub items: BTreeMap<String, CollectionItem>,
    /// Anything else.
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

/// One collectable item.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct CollectionItem {
    /// Display name.
    pub name: String,
    /// Highest tier.
    #[serde(rename = "maxTiers")]
    pub max_tiers: i64,
    /// Tier table.
    #[serde(deserialize_with = "deserialize_capped_vec")]
    pub tiers: Vec<CollectionTier>,
    /// Anything else.
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

/// One collection tier.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct CollectionTier {
    /// Tier number.
    pub tier: i64,
    /// Items required.
    #[serde(rename = "amountRequired")]
    pub amount_required: i64,
    /// Anything else.
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

/// `/resources/skyblock/skills` response.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct SkillsResource {
    /// Whether the request succeeded.
    pub success: bool,
    /// Server timestamp, epoch ms.
    #[serde(rename = "lastUpdated")]
    pub last_updated: u64,
    /// Skill key (`"combat"`) to skill.
    pub skills: BTreeMap<String, SkillInfo>,
}

/// One skill from [`SkillsResource`].
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct SkillInfo {
    /// Display name.
    pub name: String,
    /// Description.
    pub description: Option<String>,
    /// Highest level.
    #[serde(rename = "maxLevel")]
    pub max_level: i64,
    /// Per-level XP table.
    #[serde(deserialize_with = "deserialize_capped_vec")]
    pub levels: Vec<SkillLevelInfo>,
    /// Anything else.
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

/// One row of [`SkillInfo::levels`].
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct SkillLevelInfo {
    /// Level number.
    pub level: i64,
    /// Cumulative XP needed.
    #[serde(rename = "requiredExperience")]
    pub required_experience: f64,
    /// Unlock text, kept as raw JSON (the API mixes strings and objects).
    pub unlocks: Vec<Value>,
    /// Anything else.
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

/// `/resources/skyblock/items` response.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct ItemsResource {
    /// Whether the request succeeded.
    pub success: bool,
    /// Server timestamp, epoch ms.
    #[serde(rename = "lastUpdated")]
    pub last_updated: u64,
    /// Item catalogue.
    #[serde(deserialize_with = "deserialize_capped_vec")]
    pub items: Vec<SkyblockItemInfo>,
}

/// One entry of [`ItemsResource::items`].
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct SkyblockItemInfo {
    /// Internal id (`"HYPERION"`).
    pub id: String,
    /// Display name.
    pub name: String,
    /// Vanilla material.
    pub material: Option<String>,
    /// Rarity (`"LEGENDARY"`).
    pub tier: Option<String>,
    /// Category (`"SWORD"`).
    pub category: Option<String>,
    /// NPC sell price.
    #[serde(rename = "npc_sell_price")]
    pub npc_sell_price: f64,
    /// Base stats.
    pub stats: BTreeMap<String, f64>,
    /// Hex colour.
    pub color: Option<String>,
    /// Anything else.
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

/// `/resources/skyblock/election` response.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct ElectionResource {
    /// Whether the request succeeded.
    pub success: bool,
    /// Server timestamp, epoch ms.
    #[serde(rename = "lastUpdated")]
    pub last_updated: u64,
    /// Sitting mayor.
    pub mayor: Option<Mayor>,
    /// Current election cycle.
    pub current: Option<ElectionCurrent>,
}

/// Sitting mayor.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Mayor {
    /// Internal key (`"SCORPIUS"`).
    pub key: String,
    /// Display name.
    pub name: String,
    /// Perks.
    pub perks: Vec<Perk>,
    /// Anything else.
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

/// One mayor perk.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Perk {
    /// Perk name.
    pub name: String,
    /// Perk description.
    pub description: String,
    /// Anything else.
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

/// Current election cycle.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct ElectionCurrent {
    /// SkyBlock year.
    pub year: i64,
    /// Candidates.
    pub candidates: Vec<Candidate>,
    /// Anything else.
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

/// One mayoral candidate.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Candidate {
    /// Internal key.
    pub key: String,
    /// Display name.
    pub name: String,
    /// Perks.
    pub perks: Vec<Perk>,
    /// Votes so far.
    pub votes: i64,
    /// Anything else.
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

/// `/resources/skyblock/bingo` response.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct BingoResource {
    /// Whether the request succeeded.
    pub success: bool,
    /// Server timestamp, epoch ms.
    #[serde(rename = "lastUpdated")]
    pub last_updated: u64,
    /// Event id.
    pub id: i64,
    /// Event name.
    pub name: String,
    /// Goals.
    #[serde(deserialize_with = "deserialize_capped_vec")]
    pub goals: Vec<BingoGoal>,
}

/// One bingo goal.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct BingoGoal {
    /// Goal id.
    pub id: String,
    /// Goal name.
    pub name: String,
    /// Difficulty tier (`"EASY"`).
    pub tier: Option<String>,
    /// Lore text.
    pub lore: Option<String>,
    /// Amount required.
    pub required: i64,
    /// Anything else.
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

// ---------------------------------------------------------------------------
// Typed models - auctions, bazaar, fire sales, keyed profiles
// ---------------------------------------------------------------------------

/// `/skyblock/auctions` response (one page).
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct AuctionsResponse {
    /// Whether the request succeeded.
    pub success: bool,
    /// Page number.
    pub page: u32,
    /// Total pages.
    #[serde(rename = "totalPages")]
    pub total_pages: u32,
    /// Total auctions across pages.
    #[serde(rename = "totalAuctions")]
    pub total_auctions: u32,
    /// Server timestamp, epoch ms.
    #[serde(rename = "lastUpdated")]
    pub last_updated: u64,
    /// Auctions on this page.
    #[serde(deserialize_with = "deserialize_capped_vec")]
    pub auctions: Vec<Auction>,
}

/// One auction.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Auction {
    /// Auction uuid.
    pub uuid: Option<String>,
    /// Display name.
    pub item_name: Option<String>,
    /// Item payload, decoded from base64-gzip NBT.
    #[serde(deserialize_with = "deserialize_optional_item_payload")]
    pub item_bytes: Option<ItemPayload>,
    /// Buy-it-now.
    pub bin: bool,
    /// Starting bid.
    pub starting_bid: f64,
    /// Highest bid so far.
    pub highest_bid_amount: f64,
    /// Whether the seller claimed the result.
    pub claimed: bool,
    /// Rarity tier.
    pub tier: Option<String>,
    /// Category.
    pub category: Option<String>,
    /// Extra label (`"Bed Wars"`).
    pub extra: Option<String>,
    /// Anything else.
    #[serde(flatten)]
    pub unparsed: BTreeMap<String, Value>,
}

/// `/skyblock/bazaar` response.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct BazaarResponse {
    /// Whether the request succeeded.
    pub success: bool,
    /// Server timestamp, epoch ms.
    #[serde(rename = "lastUpdated")]
    pub last_updated: u64,
    /// Product id to product.
    pub products: BTreeMap<String, Product>,
}

/// One bazaar product.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Product {
    /// Product id.
    pub product_id: String,
    /// Sell-side orders.
    pub sell_summary: Vec<OrderSummary>,
    /// Buy-side orders.
    pub buy_summary: Vec<OrderSummary>,
    /// Aggregated status.
    pub quick_status: QuickStatus,
}

/// One order book row.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct OrderSummary {
    /// Items in the order.
    pub amount: f64,
    /// Price per unit.
    #[serde(rename = "pricePerUnit")]
    pub price_per_unit: f64,
    /// Number of orders.
    pub orders: i64,
}

/// Aggregated bazaar status for one product.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct QuickStatus {
    /// Product id.
    #[serde(rename = "productId")]
    pub product_id: String,
    /// Instant-sell price.
    #[serde(rename = "sellPrice")]
    pub sell_price: f64,
    /// Instant-sell volume.
    #[serde(rename = "sellVolume")]
    pub sell_volume: f64,
    /// Instant-sell volume, 7 days.
    #[serde(rename = "sellMovingWeek")]
    pub sell_moving_week: i64,
    /// Instant-sell order count.
    #[serde(rename = "sellOrders")]
    pub sell_orders: i64,
    /// Instant-buy price.
    #[serde(rename = "buyPrice")]
    pub buy_price: f64,
    /// Instant-buy volume.
    #[serde(rename = "buyVolume")]
    pub buy_volume: f64,
    /// Instant-buy volume, 7 days.
    #[serde(rename = "buyMovingWeek")]
    pub buy_moving_week: i64,
    /// Instant-buy order count.
    #[serde(rename = "buyOrders")]
    pub buy_orders: i64,
}

/// `/skyblock/firesales` response.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct FiresalesResponse {
    /// Whether the request succeeded.
    pub success: bool,
    /// Server timestamp, epoch ms.
    #[serde(rename = "lastUpdated")]
    pub last_updated: u64,
    /// Active and upcoming sales.
    pub sales: Vec<FireSale>,
}

/// One fire sale.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct FireSale {
    /// Item id.
    pub item_id: String,
    /// Start, epoch ms.
    pub start: u64,
    /// End, epoch ms.
    pub end: u64,
    /// Stock.
    pub amount: i64,
    /// Price.
    pub price: i64,
}

/// `/skyblock/profiles` response (keyed).
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct ProfilesResponse {
    /// Whether the request succeeded.
    pub success: bool,
    /// One entry per profile the player is in.
    #[serde(deserialize_with = "deserialize_capped_vec")]
    pub profiles: Vec<Profile>,
}

/// One SkyBlock profile.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Profile {
    /// Profile id.
    pub profile_id: Option<String>,
    /// Profile nickname (`"Grapes"`).
    pub cute_name: Option<String>,
    /// Game mode (`"ironman"`, `"bingo"`, ...).
    pub game_mode: Option<String>,
    /// Whether this is the player's selected profile.
    pub selected: bool,
    /// Co-op bank.
    pub banking: Option<Banking>,
    /// Members keyed by uuid.
    pub members: BTreeMap<String, ProfileMember>,
    /// Community upgrades.
    pub community_upgrades: BTreeMap<String, Value>,
    /// Anything else.
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

/// Co-op bank.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Banking {
    /// Coins in the bank.
    pub balance: f64,
    /// Anything else.
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

/// One member of a [`Profile`].
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct ProfileMember {
    /// Profile-level blobs.
    pub profile: BTreeMap<String, Value>,
    /// `player_data` blobs.
    pub player_data: BTreeMap<String, Value>,
    /// Inventories, with NBT payloads decoded.
    pub inventory: MemberInventory,
    /// Skill key to XP.
    pub skills: BTreeMap<String, f64>,
    /// Slayer progress.
    pub slayer: SlayerData,
    /// Dungeon progress.
    pub dungeons: DungeonsData,
    /// Purses.
    pub currencies: Currencies,
    /// Collection key to amount.
    pub collection: BTreeMap<String, i64>,
    /// Pet blobs.
    pub pets_data: BTreeMap<String, Value>,
    /// Anything else.
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

/// Member inventories. Each payload is base64-gzip NBT.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct MemberInventory {
    /// Main inventory.
    pub inv_contents: Option<InventoryPayload>,
    /// Armour.
    pub inv_armor: Option<InventoryPayload>,
    /// Ender chest.
    pub ender_chest_contents: Option<InventoryPayload>,
    /// Talisman bag.
    pub talisman_bag: Option<InventoryPayload>,
    /// Personal vault.
    pub personal_vault_contents: Option<InventoryPayload>,
    /// Wardrobe.
    pub wardrobe_contents: Option<InventoryPayload>,
    /// Anything else (bags and future slots stay raw).
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

/// One encoded inventory slot set: `{"type": 0, "data": "<base64>"}`.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct InventoryPayload {
    /// Payload type.
    #[serde(rename = "type")]
    pub kind: i64,
    /// Decoded NBT, when the field was present.
    #[serde(deserialize_with = "deserialize_optional_item_payload")]
    pub data: Option<ItemPayload>,
}

/// Slayer block of a [`ProfileMember`].
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct SlayerData {
    /// Boss key (`"zombie"`) to progress.
    pub slayer_bosses: BTreeMap<String, SlayerBoss>,
    /// Anything else.
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

/// One slayer boss.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct SlayerBoss {
    /// XP earned.
    pub xp: f64,
    /// Claimed level rewards.
    pub claimed_levels: BTreeMap<String, Value>,
    /// Anything else.
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

/// Dungeon block of a [`ProfileMember`].
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct DungeonsData {
    /// Dungeon type (`"catacombs"`) to progress.
    pub dungeon_types: BTreeMap<String, DungeonType>,
    /// Class (`"healer"`) to progress.
    pub player_classes: BTreeMap<String, DungeonClass>,
    /// Anything else.
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

/// One dungeon type.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct DungeonType {
    /// XP.
    pub experience: f64,
    /// Anything else.
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

/// One dungeon class.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct DungeonClass {
    /// XP.
    pub experience: f64,
    /// Anything else.
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

/// Purses of a [`ProfileMember`].
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Currencies {
    /// Coins in the purse.
    pub coin_purse: f64,
    /// Motes.
    pub motes_purse: f64,
    /// Anything else.
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

fn deserialize_optional_item_payload<'de, D>(deserializer: D) -> Result<Option<ItemPayload>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let text = Option::<String>::deserialize(deserializer)?;
    match text {
        Some(text) if !text.trim().is_empty() => ItemPayload::from_base64_gzip(&text)
            .map(Some)
            .map_err(serde::de::Error::custom),
        _ => Ok(None),
    }
}

// ---------------------------------------------------------------------------
// Base64, gzip/deflate and the bounded NBT reader
// ---------------------------------------------------------------------------

/// Ceiling for one decompressed item payload, in bytes.
pub const MAX_ITEM_PAYLOAD_BYTES: usize = 1024 * 1024;

/// Maximum NBT nesting depth walked.
pub const MAX_NBT_DEPTH: usize = 16;

/// Maximum items extracted from one payload.
pub const MAX_NBT_ENTRIES: usize = 512;

/// Maximum length of one NBT string.
pub const MAX_NBT_STRING_BYTES: usize = 32 * 1024;

/// Maximum tags walked in one payload.
pub const MAX_NBT_TAGS: usize = 1 << 16;

/// One item parsed out of a base64-gzip-NBT payload.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ItemEntry {
    /// Vanilla item id (`"minecraft:skull"`).
    pub id: Option<String>,
    /// `ExtraAttributes.id` - the SkyBlock internal id and join key.
    pub extra_attribute_id: Option<String>,
    /// `display.Name`, colour codes intact.
    pub display_name: Option<String>,
    /// Stack count.
    pub count: i32,
}

/// Decoded base64-gzip-NBT payload.
///
/// `raw` is the decompressed NBT document (bounded by
/// [`MAX_ITEM_PAYLOAD_BYTES`]); `items` is the bounded summary extracted from
/// it. The payload comes from the server, so it is parsed with caps on depth,
/// string length, item count and total tags before anything is trusted.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ItemPayload {
    /// Decompressed NBT bytes.
    pub raw: Vec<u8>,
    /// Parsed items, capped at [`MAX_NBT_ENTRIES`].
    pub items: Vec<ItemEntry>,
}

impl ItemPayload {
    /// Decode `base64 -> gzip -> NBT` with every bound applied.
    pub fn from_base64_gzip(text: &str) -> HypixelResult<Self> {
        let compressed = base64_decode(text)?;
        let raw = gzip_decompress(&compressed, MAX_ITEM_PAYLOAD_BYTES)?;
        let items = read_item_nbt(&raw)?;
        Ok(Self { raw, items })
    }

    /// First parsed item, if the payload holds one.
    pub fn first_item(&self) -> Option<&ItemEntry> {
        self.items.first()
    }
}

impl<'de> Deserialize<'de> for ItemPayload {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let text = String::deserialize(deserializer)?;
        ItemPayload::from_base64_gzip(&text).map_err(serde::de::Error::custom)
    }
}

fn base64_value(byte: u8) -> Option<u8> {
    match byte {
        b'A'..=b'Z' => Some(byte - b'A'),
        b'a'..=b'z' => Some(byte - b'a' + 26),
        b'0'..=b'9' => Some(byte - b'0' + 52),
        b'+' | b'-' => Some(62),
        b'/' | b'_' => Some(63),
        _ => None,
    }
}

/// Decode standard or URL-safe base64, whitespace tolerated, padding optional.
fn base64_decode(input: &str) -> HypixelResult<Vec<u8>> {
    let bytes: Vec<u8> = input
        .bytes()
        .filter(|byte| !byte.is_ascii_whitespace())
        .collect();
    let mut end = bytes.len();
    while end > 0 && bytes[end - 1] == b'=' {
        end -= 1;
    }
    let data = &bytes[..end];
    if data.len() % 4 == 1 {
        return Err(HypixelError::Malformed {
            what: "base64 length",
        });
    }
    let mut out = Vec::with_capacity(data.len() * 3 / 4);
    let mut chunk = [0u8; 4];
    let mut chunk_len = 0usize;
    for &byte in data {
        let Some(value) = base64_value(byte) else {
            return Err(HypixelError::Malformed {
                what: "base64 alphabet",
            });
        };
        chunk[chunk_len] = value;
        chunk_len += 1;
        if chunk_len == 4 {
            out.push((chunk[0] << 2) | (chunk[1] >> 4));
            out.push((chunk[1] << 4) | (chunk[2] >> 2));
            out.push((chunk[2] << 6) | chunk[3]);
            chunk_len = 0;
        }
    }
    match chunk_len {
        0 => {}
        2 => out.push((chunk[0] << 2) | (chunk[1] >> 4)),
        3 => {
            out.push((chunk[0] << 2) | (chunk[1] >> 4));
            out.push((chunk[1] << 4) | (chunk[2] >> 2));
        }
        _ => {
            return Err(HypixelError::Malformed {
                what: "base64 length",
            })
        }
    }
    Ok(out)
}

fn read_u16_le(data: &[u8], offset: usize) -> HypixelResult<u16> {
    let low = *data
        .get(offset)
        .ok_or(HypixelError::Malformed { what: "gzip header" })?;
    let high = *data
        .get(offset + 1)
        .ok_or(HypixelError::Malformed { what: "gzip header" })?;
    Ok(u16::from_le_bytes([low, high]))
}

/// Decompress a gzip stream with an output ceiling.
///
/// The trailing CRC and length words are not validated - the payload is
/// already bounded and its structure is checked by the NBT reader.
fn gzip_decompress(input: &[u8], limit: usize) -> HypixelResult<Vec<u8>> {
    if input.len() < 18 {
        return Err(HypixelError::Malformed { what: "gzip short" });
    }
    if input[0] != 0x1f || input[1] != 0x8b {
        return Err(HypixelError::Malformed { what: "gzip magic" });
    }
    if input[2] != 8 {
        return Err(HypixelError::Malformed {
            what: "gzip method",
        });
    }
    let flags = input[3];
    let mut pos = 10usize;
    if flags & 0x04 != 0 {
        let extra_len = read_u16_le(input, pos)? as usize;
        pos += 2;
        pos = pos
            .checked_add(extra_len)
            .ok_or(HypixelError::Malformed {
                what: "gzip fextra",
            })?;
        if pos > input.len() {
            return Err(HypixelError::Malformed {
                what: "gzip fextra",
            });
        }
    }
    for flag in [0x08u8, 0x10] {
        if flags & flag != 0 {
            while pos < input.len() && input[pos] != 0 {
                pos += 1;
            }
            pos += 1;
        }
    }
    if flags & 0x02 != 0 {
        pos += 2;
    }
    if pos >= input.len() {
        return Err(HypixelError::Malformed {
            what: "gzip header",
        });
    }
    Inflater::new(&input[pos..], limit).run()
}

const LENGTH_BASE: [u16; 29] = [
    3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131,
    163, 195, 227, 258,
];
const LENGTH_EXTRA: [u8; 29] = [
    0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0,
];
const DIST_BASE: [u16; 30] = [
    1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537,
    2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577,
];
const DIST_EXTRA: [u8; 30] = [
    0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13,
    13,
];
const CODE_LENGTH_ORDER: [usize; 19] = [
    16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15,
];

struct BitReader<'a> {
    data: &'a [u8],
    pos: usize,
    buffer: u32,
    count: u32,
}

impl<'a> BitReader<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self {
            data,
            pos: 0,
            buffer: 0,
            count: 0,
        }
    }

    fn bits(&mut self, need: u32) -> HypixelResult<u32> {
        debug_assert!(need <= 16);
        let mut value = self.buffer;
        while self.count < need {
            let byte = *self
                .data
                .get(self.pos)
                .ok_or(HypixelError::Malformed {
                    what: "deflate truncated",
                })? as u32;
            self.pos += 1;
            value |= byte << self.count;
            self.count += 8;
        }
        self.buffer = value >> need;
        self.count -= need;
        Ok(value & ((1u32 << need) - 1))
    }

    fn align(&mut self) {
        let drop = self.count % 8;
        self.buffer >>= drop;
        self.count -= drop;
    }
}

struct Huffman {
    counts: [u16; 16],
    symbols: Vec<u16>,
}

impl Huffman {
    fn from_lengths(lengths: &[u8]) -> HypixelResult<Self> {
        let mut counts = [0u16; 16];
        for &length in lengths {
            if length as usize >= counts.len() {
                return Err(HypixelError::Malformed {
                    what: "huffman length",
                });
            }
            counts[length as usize] += 1;
        }
        counts[0] = 0;
        let mut offsets = [0u16; 16];
        for len in 1..16 {
            offsets[len] = offsets[len - 1] + counts[len - 1];
        }
        let mut symbols = vec![0u16; lengths.len()];
        for (symbol, &length) in lengths.iter().enumerate() {
            if length != 0 {
                symbols[offsets[length as usize] as usize] = symbol as u16;
                offsets[length as usize] += 1;
            }
        }
        // Over-subscribed codes are invalid; incomplete ones are legal (a
        // single one-bit distance code is common).
        let mut left = 1i32;
        for len in 1..16 {
            left <<= 1;
            left -= counts[len] as i32;
            if left < 0 {
                return Err(HypixelError::Malformed {
                    what: "huffman lengths",
                });
            }
        }
        Ok(Self { counts, symbols })
    }

    fn decode(&self, reader: &mut BitReader<'_>) -> HypixelResult<u16> {
        let mut code: i32 = 0;
        let mut first: i32 = 0;
        let mut index: i32 = 0;
        for len in 1..16 {
            code |= reader.bits(1)? as i32;
            let count = self.counts[len] as i32;
            if code - first < count {
                return Ok(self.symbols[(index + code - first) as usize]);
            }
            index += count;
            first = (first + count) << 1;
            code <<= 1;
        }
        Err(HypixelError::Malformed {
            what: "huffman code",
        })
    }
}

struct Inflater<'a> {
    reader: BitReader<'a>,
    out: Vec<u8>,
    limit: usize,
}

impl<'a> Inflater<'a> {
    fn new(data: &'a [u8], limit: usize) -> Self {
        Self {
            reader: BitReader::new(data),
            out: Vec::new(),
            limit,
        }
    }

    fn run(&mut self) -> HypixelResult<Vec<u8>> {
        loop {
            let last = self.reader.bits(1)? == 1;
            match self.reader.bits(2)? {
                0 => self.stored()?,
                1 => self.fixed()?,
                2 => self.dynamic()?,
                _ => {
                    return Err(HypixelError::Malformed {
                        what: "deflate block type",
                    })
                }
            }
            if last {
                break;
            }
        }
        Ok(std::mem::take(&mut self.out))
    }

    fn push(&mut self, byte: u8) -> HypixelResult<()> {
        if self.out.len() >= self.limit {
            return Err(HypixelError::Limit {
                what: "gzip output",
                limit: self.limit,
            });
        }
        self.out.push(byte);
        Ok(())
    }

    fn reserve(&self, len: usize) -> HypixelResult<()> {
        if self.out.len().saturating_add(len) > self.limit {
            return Err(HypixelError::Limit {
                what: "gzip output",
                limit: self.limit,
            });
        }
        Ok(())
    }

    fn stored(&mut self) -> HypixelResult<()> {
        self.reader.align();
        let len = self.reader.bits(16)? as usize;
        let nlen = self.reader.bits(16)? as usize;
        if len != (!nlen & 0xffff) {
            return Err(HypixelError::Malformed {
                what: "deflate stored length",
            });
        }
        self.reserve(len)?;
        for _ in 0..len {
            let byte = self.reader.bits(8)? as u8;
            self.out.push(byte);
        }
        Ok(())
    }

    fn fixed(&mut self) -> HypixelResult<()> {
        let mut lengths = [0u8; 288];
        for (index, slot) in lengths.iter_mut().enumerate() {
            *slot = match index {
                0..=143 => 8,
                144..=255 => 9,
                256..=279 => 7,
                _ => 8,
            };
        }
        let lit = Huffman::from_lengths(&lengths)?;
        let dist = Huffman::from_lengths(&[5u8; 30])?;
        self.codes(&lit, &dist)
    }

    fn dynamic(&mut self) -> HypixelResult<()> {
        let hlit = self.reader.bits(5)? as usize + 257;
        let hdist = self.reader.bits(5)? as usize + 1;
        let hclen = self.reader.bits(4)? as usize + 4;
        if hlit > 286 || hdist > 30 {
            return Err(HypixelError::Malformed {
                what: "deflate counts",
            });
        }
        let mut code_lengths = [0u8; 19];
        for index in 0..hclen {
            code_lengths[CODE_LENGTH_ORDER[index]] = self.reader.bits(3)? as u8;
        }
        let code_huffman = Huffman::from_lengths(&code_lengths)?;
        let mut lengths = vec![0u8; hlit + hdist];
        let mut index = 0usize;
        while index < lengths.len() {
            match code_huffman.decode(&mut self.reader)? {
                symbol @ 0..=15 => {
                    lengths[index] = symbol as u8;
                    index += 1;
                }
                16 => {
                    if index == 0 {
                        return Err(HypixelError::Malformed {
                            what: "deflate repeat",
                        });
                    }
                    let repeat = 3 + self.reader.bits(2)? as usize;
                    let previous = lengths[index - 1];
                    if index + repeat > lengths.len() {
                        return Err(HypixelError::Malformed {
                            what: "deflate repeat",
                        });
                    }
                    for _ in 0..repeat {
                        lengths[index] = previous;
                        index += 1;
                    }
                }
                17 => {
                    let repeat = 3 + self.reader.bits(3)? as usize;
                    if index + repeat > lengths.len() {
                        return Err(HypixelError::Malformed {
                            what: "deflate repeat",
                        });
                    }
                    index += repeat;
                }
                18 => {
                    let repeat = 11 + self.reader.bits(7)? as usize;
                    if index + repeat > lengths.len() {
                        return Err(HypixelError::Malformed {
                            what: "deflate repeat",
                        });
                    }
                    index += repeat;
                }
                _ => {
                    return Err(HypixelError::Malformed {
                        what: "deflate code length",
                    })
                }
            }
        }
        let lit = Huffman::from_lengths(&lengths[..hlit])?;
        let dist = Huffman::from_lengths(&lengths[hlit..])?;
        self.codes(&lit, &dist)
    }

    fn codes(&mut self, lit: &Huffman, dist: &Huffman) -> HypixelResult<()> {
        loop {
            let symbol = lit.decode(&mut self.reader)?;
            match symbol {
                0..=255 => self.push(symbol as u8)?,
                256 => return Ok(()),
                257..=285 => {
                    let index = (symbol - 257) as usize;
                    let length = LENGTH_BASE[index] as usize
                        + self.reader.bits(LENGTH_EXTRA[index] as u32)? as usize;
                    let dist_symbol = dist.decode(&mut self.reader)? as usize;
                    if dist_symbol >= DIST_BASE.len() {
                        return Err(HypixelError::Malformed {
                            what: "deflate distance",
                        });
                    }
                    let distance = DIST_BASE[dist_symbol] as usize
                        + self.reader.bits(DIST_EXTRA[dist_symbol] as u32)? as usize;
                    if distance == 0 || distance > self.out.len() {
                        return Err(HypixelError::Malformed {
                            what: "deflate distance",
                        });
                    }
                    self.reserve(length)?;
                    for _ in 0..length {
                        let byte = self.out[self.out.len() - distance];
                        self.out.push(byte);
                    }
                }
                _ => {
                    return Err(HypixelError::Malformed {
                        what: "deflate literal",
                    })
                }
            }
        }
    }
}

const TAG_END: u8 = 0;
const TAG_BYTE: u8 = 1;
const TAG_SHORT: u8 = 2;
const TAG_INT: u8 = 3;
const TAG_LONG: u8 = 4;
const TAG_FLOAT: u8 = 5;
const TAG_DOUBLE: u8 = 6;
const TAG_BYTE_ARRAY: u8 = 7;
const TAG_STRING: u8 = 8;
const TAG_LIST: u8 = 9;
const TAG_COMPOUND: u8 = 10;
const TAG_INT_ARRAY: u8 = 11;
const TAG_LONG_ARRAY: u8 = 12;

struct NbtReader<'a> {
    data: &'a [u8],
    pos: usize,
    tags: usize,
}

impl<'a> NbtReader<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self {
            data,
            pos: 0,
            tags: 0,
        }
    }

    fn take(&mut self, len: usize) -> HypixelResult<&'a [u8]> {
        let end = self
            .pos
            .checked_add(len)
            .ok_or(HypixelError::Malformed { what: "nbt size" })?;
        if end > self.data.len() {
            return Err(HypixelError::Malformed {
                what: "nbt truncated",
            });
        }
        let slice = &self.data[self.pos..end];
        self.pos = end;
        Ok(slice)
    }

    fn u8(&mut self) -> HypixelResult<u8> {
        Ok(self.take(1)?[0])
    }

    fn u16(&mut self) -> HypixelResult<u16> {
        let bytes = self.take(2)?;
        Ok(u16::from_be_bytes([bytes[0], bytes[1]]))
    }

    fn i32(&mut self) -> HypixelResult<i32> {
        let bytes = self.take(4)?;
        Ok(i32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
    }

    fn count_tag(&mut self) -> HypixelResult<()> {
        self.tags += 1;
        if self.tags > MAX_NBT_TAGS {
            return Err(HypixelError::Limit {
                what: "nbt tags",
                limit: MAX_NBT_TAGS,
            });
        }
        Ok(())
    }

    fn string(&mut self) -> HypixelResult<String> {
        let len = self.u16()? as usize;
        if len > MAX_NBT_STRING_BYTES {
            return Err(HypixelError::Limit {
                what: "nbt string",
                limit: MAX_NBT_STRING_BYTES,
            });
        }
        let bytes = self.take(len)?;
        String::from_utf8(bytes.to_vec()).map_err(|_| HypixelError::Malformed {
            what: "nbt string utf8",
        })
    }

    fn skip_list_elements(&mut self, element: u8, len: i32, depth: usize) -> HypixelResult<()> {
        if len < 0 {
            return Err(HypixelError::Malformed { what: "nbt list" });
        }
        if element == TAG_END && len > 0 {
            return Err(HypixelError::Malformed { what: "nbt list" });
        }
        for _ in 0..len {
            self.skip_payload(element, depth + 1)?;
        }
        Ok(())
    }

    fn skip_payload(&mut self, tag: u8, depth: usize) -> HypixelResult<()> {
        if depth > MAX_NBT_DEPTH {
            return Err(HypixelError::Limit {
                what: "nbt depth",
                limit: MAX_NBT_DEPTH,
            });
        }
        self.count_tag()?;
        match tag {
            TAG_BYTE => {
                self.take(1)?;
            }
            TAG_SHORT => {
                self.take(2)?;
            }
            TAG_INT => {
                self.take(4)?;
            }
            TAG_LONG => {
                self.take(8)?;
            }
            TAG_FLOAT => {
                self.take(4)?;
            }
            TAG_DOUBLE => {
                self.take(8)?;
            }
            TAG_BYTE_ARRAY => {
                let len = self.i32()?;
                if len < 0 {
                    return Err(HypixelError::Malformed { what: "nbt byte array" });
                }
                self.take(len as usize)?;
            }
            TAG_STRING => {
                self.string()?;
            }
            TAG_LIST => {
                let element = self.u8()?;
                let len = self.i32()?;
                self.skip_list_elements(element, len, depth)?;
            }
            TAG_COMPOUND => loop {
                let child = self.u8()?;
                if child == TAG_END {
                    break;
                }
                self.string()?;
                self.skip_payload(child, depth + 1)?;
            },
            TAG_INT_ARRAY => {
                let len = self.i32()?;
                if len < 0 {
                    return Err(HypixelError::Malformed { what: "nbt int array" });
                }
                self.take((len as usize).saturating_mul(4))?;
            }
            TAG_LONG_ARRAY => {
                let len = self.i32()?;
                if len < 0 {
                    return Err(HypixelError::Malformed { what: "nbt long array" });
                }
                self.take((len as usize).saturating_mul(8))?;
            }
            _ => return Err(HypixelError::Malformed { what: "nbt tag" }),
        }
        Ok(())
    }
}

fn read_item_nbt(data: &[u8]) -> HypixelResult<Vec<ItemEntry>> {
    let mut reader = NbtReader::new(data);
    if reader.u8()? != TAG_COMPOUND {
        return Err(HypixelError::Malformed { what: "nbt root" });
    }
    reader.string()?;
    let mut items = Vec::new();
    loop {
        let tag = reader.u8()?;
        if tag == TAG_END {
            return Ok(items);
        }
        let name = reader.string()?;
        if tag == TAG_LIST && name == "i" {
            let element = reader.u8()?;
            let len = reader.i32()?;
            if element != TAG_COMPOUND {
                reader.skip_list_elements(element, len, 1)?;
                continue;
            }
            if len < 0 {
                return Err(HypixelError::Malformed { what: "nbt item list" });
            }
            for _ in 0..len {
                if items.len() >= MAX_NBT_ENTRIES {
                    reader.skip_payload(TAG_COMPOUND, 1)?;
                } else {
                    items.push(read_item_compound(&mut reader)?);
                }
            }
        } else {
            reader.skip_payload(tag, 1)?;
        }
    }
}

fn read_item_compound(reader: &mut NbtReader<'_>) -> HypixelResult<ItemEntry> {
    let mut entry = ItemEntry::default();
    loop {
        let tag = reader.u8()?;
        if tag == TAG_END {
            return Ok(entry);
        }
        let name = reader.string()?;
        match (name.as_str(), tag) {
            ("id", TAG_STRING) => entry.id = Some(reader.string()?),
            ("Count", TAG_BYTE) => entry.count = reader.u8()? as i8 as i32,
            ("tag", TAG_COMPOUND) => read_item_tag_compound(reader, &mut entry)?,
            _ => reader.skip_payload(tag, 2)?,
        }
    }
}

fn read_item_tag_compound(
    reader: &mut NbtReader<'_>,
    entry: &mut ItemEntry,
) -> HypixelResult<()> {
    loop {
        let tag = reader.u8()?;
        if tag == TAG_END {
            return Ok(());
        }
        let name = reader.string()?;
        match (name.as_str(), tag) {
            ("display", TAG_COMPOUND) => read_display_compound(reader, entry)?,
            ("ExtraAttributes", TAG_COMPOUND) => read_extra_attributes(reader, entry)?,
            _ => reader.skip_payload(tag, 3)?,
        }
    }
}

fn read_display_compound(reader: &mut NbtReader<'_>, entry: &mut ItemEntry) -> HypixelResult<()> {
    loop {
        let tag = reader.u8()?;
        if tag == TAG_END {
            return Ok(());
        }
        let name = reader.string()?;
        match (name.as_str(), tag) {
            ("Name", TAG_STRING) => entry.display_name = Some(reader.string()?),
            _ => reader.skip_payload(tag, 4)?,
        }
    }
}

fn read_extra_attributes(reader: &mut NbtReader<'_>, entry: &mut ItemEntry) -> HypixelResult<()> {
    loop {
        let tag = reader.u8()?;
        if tag == TAG_END {
            return Ok(());
        }
        let name = reader.string()?;
        match (name.as_str(), tag) {
            ("id", TAG_STRING) => entry.extra_attribute_id = Some(reader.string()?),
            _ => reader.skip_payload(tag, 4)?,
        }
    }
}

// ---------------------------------------------------------------------------
// Weight maths
// ---------------------------------------------------------------------------

/// One SkyBlock skill.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Skill {
    /// Mining.
    Mining,
    /// Foraging.
    Foraging,
    /// Enchanting.
    Enchanting,
    /// Farming.
    Farming,
    /// Combat.
    Combat,
    /// Fishing.
    Fishing,
    /// Alchemy.
    Alchemy,
    /// Taming.
    Taming,
}

impl Skill {
    /// Every skill.
    pub const ALL: [Skill; 8] = [
        Skill::Mining,
        Skill::Foraging,
        Skill::Enchanting,
        Skill::Farming,
        Skill::Combat,
        Skill::Fishing,
        Skill::Alchemy,
        Skill::Taming,
    ];

    /// API key (`"combat"`).
    pub fn key(self) -> &'static str {
        match self {
            Skill::Mining => "mining",
            Skill::Foraging => "foraging",
            Skill::Enchanting => "enchanting",
            Skill::Farming => "farming",
            Skill::Combat => "combat",
            Skill::Fishing => "fishing",
            Skill::Alchemy => "alchemy",
            Skill::Taming => "taming",
        }
    }

    /// Parse an API key.
    pub fn from_key(key: &str) -> Option<Self> {
        Skill::ALL
            .into_iter()
            .find(|skill| skill.key().eq_ignore_ascii_case(key))
    }

    /// Senither exponent base for this skill.
    pub fn base(self) -> f64 {
        match self {
            Skill::Mining => 1.682_074_48,
            Skill::Foraging => 1.732_826,
            Skill::Enchanting => 1.469_765_83,
            Skill::Farming => 1.717_848_139,
            Skill::Combat => 1.657_976_872_65,
            Skill::Fishing => 1.906_418,
            Skill::Alchemy => 1.5,
            Skill::Taming => 1.647_44,
        }
    }
}

/// Senither skill weight for one level: `(level*10)^(base + level/100) / 1250`.
///
/// Non-positive or non-finite levels weigh zero.
pub fn senither_skill_weight(skill: Skill, level: f64) -> f64 {
    if !level.is_finite() || level <= 0.0 {
        return 0.0;
    }
    (level * 10.0).powf(skill.base() + level / 100.0) / 1250.0
}

/// One slayer boss.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Slayer {
    /// Revenant Horror.
    Revenant,
    /// Tarantula Broodfather.
    Tarantula,
    /// Sven Packmaster.
    Sven,
    /// Voidgloom Seraph.
    Enderman,
}

impl Slayer {
    /// Every slayer.
    pub const ALL: [Slayer; 4] = [
        Slayer::Revenant,
        Slayer::Tarantula,
        Slayer::Sven,
        Slayer::Enderman,
    ];

    /// API key (`"zombie"`).
    pub fn key(self) -> &'static str {
        match self {
            Slayer::Revenant => "zombie",
            Slayer::Tarantula => "spider",
            Slayer::Sven => "wolf",
            Slayer::Enderman => "enderman",
        }
    }

    /// Parse an API key, accepting the boss names too.
    pub fn from_key(key: &str) -> Option<Self> {
        match key.to_ascii_lowercase().as_str() {
            "zombie" | "revenant" => Some(Slayer::Revenant),
            "spider" | "tarantula" => Some(Slayer::Tarantula),
            "wolf" | "sven" => Some(Slayer::Sven),
            "enderman" | "eman" | "voidgloom" => Some(Slayer::Enderman),
            _ => None,
        }
    }

    /// XP divider for the Senither slayer weight.
    pub fn divider(self) -> f64 {
        match self {
            Slayer::Revenant => 2208.0,
            Slayer::Tarantula => 2118.0,
            Slayer::Sven => 1962.0,
            Slayer::Enderman => 1430.0,
        }
    }
}

/// Senither slayer weight: `xp / divider`.
pub fn senither_slayer_weight(slayer: Slayer, xp: f64) -> f64 {
    if !xp.is_finite() || xp <= 0.0 {
        return 0.0;
    }
    xp / slayer.divider()
}

/// Catacombs weight factor.
pub const CATACOMBS_WEIGHT_FACTOR: f64 = 0.000_214_960_461_5;

/// Dungeon class weight factor.
pub const DUNGEON_CLASS_WEIGHT_FACTOR: f64 = 0.000_004_525_483_4;

/// Skills and dungeons overflow exponent.
pub const SKILL_OVERFLOW_EXPONENT: f64 = 0.968;

/// Slayers overflow exponent.
pub const SLAYER_OVERFLOW_EXPONENT: f64 = 0.942;

/// Catacombs weight: `level^4.5 * 0.0002149604615`.
pub fn catacombs_weight(level: f64) -> f64 {
    if !level.is_finite() || level <= 0.0 {
        return 0.0;
    }
    level.powf(4.5) * CATACOMBS_WEIGHT_FACTOR
}

/// Dungeon class weight: `level^4.5 * 0.0000045254834`.
pub fn dungeon_class_weight(level: f64) -> f64 {
    if !level.is_finite() || level <= 0.0 {
        return 0.0;
    }
    level.powf(4.5) * DUNGEON_CLASS_WEIGHT_FACTOR
}

/// Overflow weight past a cap: `weight_at_cap * exponent^levels_over`.
pub fn senither_overflow(weight_at_cap: f64, levels_over: f64, exponent: f64) -> f64 {
    if !weight_at_cap.is_finite() || weight_at_cap <= 0.0 || levels_over <= 0.0 {
        return 0.0;
    }
    weight_at_cap * exponent.powf(levels_over)
}

/// Skill weight with the overflow term past `max_level` (exponent 0.968).
pub fn senither_skill_weight_with_overflow(skill: Skill, level: f64, max_level: f64) -> f64 {
    let max_level = max_level.max(0.0);
    let capped = level.min(max_level);
    let base = senither_skill_weight(skill, capped);
    base + senither_overflow(base, (level - max_level).max(0.0), SKILL_OVERFLOW_EXPONENT)
}

/// Catacombs weight with the overflow term past `max_level` (exponent 0.968).
pub fn catacombs_weight_with_overflow(level: f64, max_level: f64) -> f64 {
    let max_level = max_level.max(0.0);
    let capped = level.min(max_level);
    let base = catacombs_weight(capped);
    base + senither_overflow(base, (level - max_level).max(0.0), SKILL_OVERFLOW_EXPONENT)
}

/// Combined Senither weight.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct WeightBreakdown {
    /// Skill weight.
    pub skills: f64,
    /// Slayer weight.
    pub slayers: f64,
    /// Dungeon weight.
    pub dungeons: f64,
    /// Sum of the three.
    pub total: f64,
}

/// Senither weight from skill levels, slayer XP and catacombs level.
///
/// Unknown keys are ignored; keys match [`Skill::from_key`] and
/// [`Slayer::from_key`].
pub fn senither_weight(
    skill_levels: &BTreeMap<String, f64>,
    slayer_xp: &BTreeMap<String, f64>,
    catacombs_level: f64,
) -> WeightBreakdown {
    let mut skills = 0.0;
    for (key, level) in skill_levels {
        if let Some(skill) = Skill::from_key(key) {
            skills += senither_skill_weight(skill, *level);
        }
    }
    let mut slayers = 0.0;
    for (key, xp) in slayer_xp {
        if let Some(slayer) = Slayer::from_key(key) {
            slayers += senither_slayer_weight(slayer, *xp);
        }
    }
    let dungeons = catacombs_weight(catacombs_level);
    WeightBreakdown {
        skills,
        slayers,
        dungeons,
        total: skills + slayers + dungeons,
    }
}

/// XP needed per level after the first four.
pub const BEDWARS_XP_PER_LEVEL: f64 = 5_000.0;

/// XP needed for one full prestige (100 levels).
pub const BEDWARS_XP_PER_PRESTIGE: f64 = 487_000.0;

/// Levels between two Bedwars prestiges.
pub const BEDWARS_LEVELS_PER_PRESTIGE: i32 = 100;

const BEDWARS_EARLY_LEVEL_XP: [f64; 4] = [500.0, 1_000.0, 2_000.0, 3_500.0];

/// Bedwars star level from raw `Experience`.
///
/// The first four levels cost 500 / 1000 / 2000 / 3500 XP, every later level
/// 5000; levels are grouped in prestiges of 100.
pub fn bedwars_level_from_experience(experience: f64) -> i32 {
    if !experience.is_finite() || experience <= 0.0 {
        return 0;
    }
    let prestiges = (experience / BEDWARS_XP_PER_PRESTIGE).floor();
    let mut level = (prestiges as i64).saturating_mul(BEDWARS_LEVELS_PER_PRESTIGE as i64) as i32;
    let mut remaining = experience - prestiges * BEDWARS_XP_PER_PRESTIGE;
    for cost in BEDWARS_EARLY_LEVEL_XP {
        if remaining < cost {
            return level + (remaining / BEDWARS_XP_PER_LEVEL).floor() as i32;
        }
        remaining -= cost;
        level += 1;
    }
    level + (remaining / BEDWARS_XP_PER_LEVEL).floor() as i32
}

/// Raw `Experience` needed to reach `level` (the inverse of
/// [`bedwars_level_from_experience`] at exact boundaries).
pub fn bedwars_experience_for_level(level: i32) -> f64 {
    if level <= 0 {
        return 0.0;
    }
    let level = level as f64;
    let prestiges = (level / BEDWARS_LEVELS_PER_PRESTIGE as f64).floor();
    let within = level - prestiges * BEDWARS_LEVELS_PER_PRESTIGE as f64;
    let mut xp = prestiges * BEDWARS_XP_PER_PRESTIGE;
    for (index, cost) in BEDWARS_EARLY_LEVEL_XP.iter().enumerate() {
        if (index as f64) < within {
            xp += cost;
        }
    }
    xp + (within - 4.0).max(0.0) * BEDWARS_XP_PER_LEVEL
}

#[cfg(test)]
mod api_tests {
    use super::*;
    use serde_json::json;

    // Real gzip (from .NET GZipStream) of a 140-byte NBT document: a root
    // compound `{ i: [ { id: "minecraft:skull", Count: 1, tag: { display: {
    // Name: "§6Legendary Sword" }, ExtraAttributes: { id: "HYPERION",
    // uuid: "abc-123" } } } ] }`.
    const NBT_GZIP_B64: &str = "H4sIAAAAAAAEAONiYOBkYMzkYmBgYORgYMpMYeDPzcxLTS5KTCuxKs4uzclhZGB1zi/NK2HkYmAuSUznYmBPySwuyEms5GBg8UvMTWUQOrTczCc1PTUvJbGoUiG4PL8ohYGLgd+1oqQo0bGkpCgzqbQktRhiOIdHZIBrkKe/H1BzaSlQgD0xKVnX0MgYaD8DADa/ri+MAAAA";

    fn close(actual: f64, expected: f64) {
        assert!(
            (actual - expected).abs() < 1e-9,
            "actual {actual}, expected {expected}"
        );
    }

    fn gzip_stored(payload: &[u8]) -> Vec<u8> {
        let mut out = vec![0x1f, 0x8b, 0x08, 0x00, 0, 0, 0, 0, 0x00, 0x03];
        out.push(0x01);
        let len = payload.len() as u16;
        out.extend_from_slice(&len.to_le_bytes());
        out.extend_from_slice(&(!len).to_le_bytes());
        out.extend_from_slice(payload);
        out.extend_from_slice(&[0, 0, 0, 0]);
        out.extend_from_slice(&(payload.len() as u32).to_le_bytes());
        out
    }

    // -- transport / rate limit / cache ------------------------------------

    #[test]
    fn rate_limit_parses_headers() {
        let headers = vec![
            ("ratelimit-limit".to_string(), "300".to_string()),
            ("RateLimit-Remaining".to_string(), "7".to_string()),
            ("RateLimit-Reset".to_string(), "12".to_string()),
        ];
        assert_eq!(
            RateLimit::from_headers(&headers),
            Some(RateLimit {
                limit: 300,
                remaining: 7,
                reset_secs: 12,
            })
        );
        assert!(!RateLimit::from_headers(&headers).unwrap().exhausted());
        assert_eq!(RateLimit::from_headers(&[]), None);
    }

    #[test]
    fn backoff_doubles_and_caps() {
        let mut backoff = Backoff::new(1_000, 5_000);
        assert_eq!(backoff.next_delay_ms(), 1_000);
        assert_eq!(backoff.next_delay_ms(), 2_000);
        assert_eq!(backoff.next_delay_ms(), 4_000);
        assert_eq!(backoff.next_delay_ms(), 5_000);
        assert_eq!(backoff.next_delay_ms(), 5_000);
        assert_eq!(backoff.attempt(), 5);
        backoff.reset();
        assert_eq!(backoff.next_delay_ms(), 1_000);
    }

    #[test]
    fn cache_ttl_and_eviction() {
        let mut cache: Cache<u32> = Cache::new(2);
        cache.insert("status", EndpointClass::Status, 1, 1_000);
        assert_eq!(cache.get("status", 1_000 + 59_999), Some(&1));
        assert_eq!(cache.get("status", 1_000 + 60_000), None);
        assert_eq!(cache.get_stale("status"), Some(&1));

        cache.insert("resources", EndpointClass::Resources, 2, 2_000);
        cache.insert("player", EndpointClass::Player, 3, 3_000);
        assert!(cache.get_stale("status").is_none());
        assert_eq!(cache.len(), 2);
        assert_eq!(cache.get("player", 3_000 + 899_999), Some(&3));
        assert_eq!(cache.get("player", 3_000 + 900_000), None);
        assert_eq!(
            cache.remove_expired(2_000 + EndpointClass::Resources.ttl_ms()),
            2
        );
        assert!(cache.is_empty());
    }

    // -- client -----------------------------------------------------------

    #[test]
    fn client_starts_without_an_api_key() {
        let client = HypixelClient::new(MockHttpTransport::new());
        assert!(!client.has_api_key());
    }

    #[test]
    fn client_requires_key_only_for_keyed_endpoints() {
        let mock = MockHttpTransport::new();
        mock.push_json(200, r#"{"success":true,"lastUpdated":0,"games":[]}"#);
        let client = HypixelClient::new(mock.clone());
        assert!(matches!(
            client.player("u").expect_err("no key"),
            HypixelError::MissingApiKey
        ));
        assert_eq!(mock.request_count(), 0);
        client.resources_games().expect("keyless");
        assert_eq!(mock.request_count(), 1);
    }

    #[test]
    fn client_sends_api_key_header() {
        let mock = MockHttpTransport::new();
        mock.push_json(200, r#"{"success":true,"player":null}"#);
        let client = HypixelClient::new(mock.clone()).with_api_key("test-key");
        let response = client
            .player("069a79f4-44e9-4726-a5be-fca90e38aaf5")
            .expect("player");
        assert!(response.player.is_none());
        let requests = mock.requests();
        assert_eq!(requests.len(), 1);
        assert_eq!(
            requests[0].url,
            "https://api.hypixel.net/v2/player?uuid=069a79f4-44e9-4726-a5be-fca90e38aaf5"
        );
        assert!(requests[0]
            .headers
            .iter()
            .any(|(name, value)| name == "API-Key" && value == "test-key"));
    }

    #[test]
    fn client_caches_repeated_requests() {
        let mock = MockHttpTransport::new();
        mock.push_json(
            200,
            r#"{"success":true,"uuid":"u","online":true}"#,
        );
        let client = HypixelClient::new(mock.clone()).with_api_key("test-key");
        let first = client.status("u").expect("first");
        let second = client.status("u").expect("second");
        assert_eq!(first, second);
        assert_eq!(mock.request_count(), 1);
        assert_eq!(client.cached_entries(), 1);
    }

    #[test]
    fn client_serves_stale_cache_on_429() {
        let manual = std::sync::Arc::new(ManualClock::new(0));
        let clock: std::sync::Arc<dyn Clock> = manual.clone();
        let mock = MockHttpTransport::new();
        mock.push_json(200, r#"{"success":true,"uuid":"u","online":true}"#);
        let client = HypixelClient::new(mock.clone())
            .with_api_key("test-key")
            .with_clock(clock);

        let fresh = client.status("u").expect("fresh");
        manual.advance(EndpointClass::Status.ttl_ms() + 1);

        let mut response = HttpResponse::json(429, r#"{"success":false,"cause":"Rate limited"}"#);
        response.headers.extend([
            ("RateLimit-Limit".to_string(), "300".to_string()),
            ("RateLimit-Remaining".to_string(), "0".to_string()),
            ("RateLimit-Reset".to_string(), "30".to_string()),
        ]);
        mock.push_response(response);

        let stale = client.status("u").expect("stale served");
        assert_eq!(fresh, stale);
        assert_eq!(mock.request_count(), 2);
        assert_eq!(
            client.rate_limit(),
            Some(RateLimit {
                limit: 300,
                remaining: 0,
                reset_secs: 30,
            })
        );

        // Another endpoint is blocked for the reset window without a request.
        assert!(matches!(
            client.resources_games().expect_err("rate limited"),
            HypixelError::RateLimited {
                retry_after_secs: 30
            }
        ));
        assert_eq!(mock.request_count(), 2);

        // Once the window passes, requests resume.
        manual.advance(30_000);
        mock.push_json(200, r#"{"success":true,"lastUpdated":0,"games":[]}"#);
        client.resources_games().expect("after reset");
        assert_eq!(mock.request_count(), 3);
    }

    #[test]
    fn client_reports_errors_and_fails_closed() {
        let mock = MockHttpTransport::new();
        mock.push_json(200, r#"{"success":false,"cause":"Invalid API key"}"#);
        mock.push_json(200, "{");
        mock.push_response(HttpResponse::json(500, "upstream exploded"));
        mock.push_error(TransportError::new("connection reset"));
        let client = HypixelClient::new(mock.clone());

        assert!(matches!(
            client.resources_games().expect_err("api error"),
            HypixelError::Api { message, .. } if message == "Invalid API key"
        ));
        assert!(matches!(
            client.resources_games().expect_err("malformed"),
            HypixelError::Malformed { .. }
        ));
        assert!(matches!(
            client.resources_games().expect_err("http error"),
            HypixelError::Api { status: 500, .. }
        ));
        assert!(matches!(
            client.resources_games().expect_err("transport"),
            HypixelError::Transport(_)
        ));
        assert!(matches!(
            client.resources_games().expect_err("no scripted response"),
            HypixelError::Transport(_)
        ));
    }

    // -- model serde ------------------------------------------------------

    const PLAYER_JSON: &str = r#"{
        "success": true,
        "player": {
            "uuid": "069a79f444e94726a5befca90e38aaf5",
            "displayname": "Notch",
            "rank": "ADMIN",
            "packageRank": "MVP_PLUS",
            "newPackageRank": "MVP_PLUS",
            "monthlyPackageRank": "NONE",
            "firstLogin": 1500000000000,
            "lastLogin": 1700000000000,
            "lastLogout": 1700000001000,
            "networkExp": 1234567,
            "karma": 42,
            "stats": {
                "Bedwars": {
                    "Experience": 487500,
                    "wins_bedwars": 120,
                    "losses_bedwars": 80,
                    "kills_bedwars": 900,
                    "deaths_bedwars": 700,
                    "final_kills_bedwars": 500,
                    "final_deaths_bedwars": 100,
                    "beds_broken_bedwars": 200,
                    "beds_lost_bedwars": 90,
                    "winstreak": 5,
                    "games_played_bedwars": 210,
                    "coins": 1234,
                    "eight_one_wins_bedwars": 30
                },
                "SkyWars": { "wins": 10, "losses": 20, "kills": 100, "deaths": 90, "souls": 3, "levelFormatted": "12⋆" },
                "Duels": { "wins": 7, "losses": 5, "kills": 40, "deaths": 30, "current_winstreak": 2 },
                "Pit": { "profile": { "x": 1.5 }, "pit_stats_ptl": { "kills": 55, "deaths": 44 } },
                "SkyBlock": { "profiles": { "abc": { "cute_name": "Grapes" } } }
            },
            "achievements": { "bedwars_level": 101 }
        }
    }"#;

    #[test]
    fn player_endpoint_deserializes() {
        let response: PlayerResponse = serde_json::from_str(PLAYER_JSON).expect("player");
        assert!(response.success);
        let player = response.player.expect("player document");
        assert_eq!(player.displayname.as_deref(), Some("Notch"));
        assert_eq!(player.rank.as_deref(), Some("ADMIN"));
        assert_eq!(player.new_package_rank.as_deref(), Some("MVP_PLUS"));
        assert_eq!(player.monthly_package_rank.as_deref(), Some("NONE"));
        assert_eq!(player.first_login, Some(1_500_000_000_000));
        assert_eq!(player.network_exp, 1_234_567.0);
        assert_eq!(player.karma, 42);
        assert!(player.stats_for("Bedwars").is_some());

        let bedwars = player.bedwars().expect("bedwars");
        assert_eq!(bedwars.experience, 487_500.0);
        assert_eq!(bedwars.wins, 120);
        assert_eq!(bedwars.final_kills, 500);
        assert_eq!(bedwars.beds_broken, 200);
        assert_eq!(bedwars.winstreak, 5);
        assert_eq!(bedwars.extra["eight_one_wins_bedwars"], json!(30));
        assert_eq!(bedwars.level(), 101);
        assert_eq!(
            player.achievements["bedwars_level"], json!(101),
            "derived level agrees with the API's own achievement"
        );
        assert_eq!(player.bedwars_level().expect("level"), 101);
        close(bedwars.final_kd(), 5.0);

        let skywars = player.skywars().expect("skywars");
        assert_eq!(skywars.wins, 10);
        assert_eq!(skywars.level_formatted.as_deref(), Some("12⋆"));
        let duels = player.duels().expect("duels");
        assert_eq!(duels.current_winstreak, 2);
        let pit = player.pit().expect("pit");
        assert_eq!(pit.stat("kills"), 55);
        assert_eq!(pit.stat("missing"), 0);
        let skyblock = player.skyblock().expect("skyblock");
        assert!(skyblock.profiles.contains_key("abc"));
    }

    #[test]
    fn player_malformed_stats_fail_closed() {
        let player: Player =
            serde_json::from_str(r#"{"stats":{"Bedwars":{"wins_bedwars":"lots"}}}"#)
                .expect("player parses");
        assert!(matches!(
            player.bedwars(),
            Err(HypixelError::Malformed { .. })
        ));
        // Missing stats are an empty block, not an error.
        let empty = Player::default();
        assert_eq!(empty.bedwars().expect("default"), BedwarsStats::default());
        // Missing document fields fall back to defaults.
        let response: PlayerResponse = serde_json::from_str("{}").expect("default");
        assert_eq!(response, PlayerResponse::default());
    }

    const RECENT_GAMES_JSON: &str = r#"{
        "success": true,
        "uuid": "069a79f444e94726a5befca90e38aaf5",
        "games": [
            { "date": 1700000000000, "gameType": "BEDWARS", "mode": "SOLO", "map": "Ashore", "ended": 1700000600000 },
            { "date": 1699990000000, "gameType": "SKYWARS", "mode": "SOLO_NORMAL", "map": "Shire", "ended": 1699990600000 }
        ]
    }"#;

    #[test]
    fn recent_games_endpoint_deserializes() {
        let response: RecentGames = serde_json::from_str(RECENT_GAMES_JSON).expect("recent games");
        assert!(response.success);
        assert_eq!(response.games.len(), 2);
        assert_eq!(response.games[0].game_type.as_deref(), Some("BEDWARS"));
        assert_eq!(response.games[0].map.as_deref(), Some("Ashore"));
        assert_eq!(response.games[0].ended, Some(1_700_000_600_000));
        assert!(serde_json::from_str::<RecentGames>(r#"{"games":"nope"}"#).is_err());
    }

    #[test]
    fn status_endpoint_deserializes() {
        let response: Status = serde_json::from_str(
            r#"{"success":true,"uuid":"u","online":true,"session":{"online":true,"gameType":"BEDWARS","mode":"SOLO","map":"Ashore"}}"#,
        )
        .expect("status");
        assert!(response.online);
        let session = response.session.expect("session");
        assert_eq!(session.game_type.as_deref(), Some("BEDWARS"));
        assert_eq!(session.mode.as_deref(), Some("SOLO"));
        assert_eq!(session.map.as_deref(), Some("Ashore"));

        let offline: Status =
            serde_json::from_str(r#"{"success":true,"uuid":"u","online":false}"#).expect("offline");
        assert!(offline.session.is_none());
    }

    #[test]
    fn guild_endpoint_deserializes() {
        let response: GuildSummary = serde_json::from_str(
            r#"{"success":true,"guild":{"_id":"g1","name":"Bench","tag":"olliE","tagColor":"GOLD","created":1600000000000,"coins":100,"experience":5000,"description":"shop","members":[{"uuid":"u1","rank":"Guild Master","joined":1600000001000},{"uuid":"u2","rank":"Member","joined":1600000002000}]}}"#,
        )
        .expect("guild");
        let guild = response.guild.expect("guild document");
        assert_eq!(guild.id.as_deref(), Some("g1"));
        assert_eq!(guild.name.as_deref(), Some("Bench"));
        assert_eq!(guild.tag.as_deref(), Some("olliE"));
        assert_eq!(guild.experience, 5_000.0);
        assert_eq!(guild.members.len(), 2);
        assert_eq!(guild.members[0].rank.as_deref(), Some("Guild Master"));

        // The legacy misspelling is accepted too.
        let legacy: GuildSummary =
            serde_json::from_str(r#"{"success":true,"guild":{"expirience":1234}}"#)
                .expect("legacy guild");
        assert_eq!(legacy.guild.unwrap().experience, 1_234.0);

        let empty: GuildSummary =
            serde_json::from_str(r#"{"success":true,"guild":null}"#).expect("no guild");
        assert!(empty.guild.is_none());
    }

    #[test]
    fn resources_games_endpoint_deserializes() {
        let response: ResourceGames = serde_json::from_str(
            r#"{"success":true,"lastUpdated":1700000000000,"games":[{"id":58,"name":"Bed Wars","databaseName":"Bedwars","modeNames":{"1":"Solo","2":"Doubles"}},{"id":63,"name":"SkyBlock","databaseName":"SkyBlock","modeNames":{}}]}"#,
        )
        .expect("resources/games");
        assert_eq!(response.last_updated, 1_700_000_000_000);
        assert_eq!(response.games.len(), 2);
        assert_eq!(response.games[0].database_name, "Bedwars");
        assert_eq!(response.games[0].mode_name("1"), Some("Solo"));
        assert_eq!(response.games[0].mode_name("9"), None);
        assert_eq!(response.games[1].id, 63);
    }

    #[test]
    fn skyblock_collections_endpoint_deserializes() {
        let response: CollectionsResource = serde_json::from_str(
            r#"{"success":true,"lastUpdated":1,"collections":{"FARMING":{"name":"Farming","items":{"WHEAT":{"name":"Wheat","maxTiers":9,"tiers":[{"tier":1,"amountRequired":50},{"tier":2,"amountRequired":100}]}}}}}"#,
        )
        .expect("collections");
        let farming = &response.collections["FARMING"];
        assert_eq!(farming.name, "Farming");
        assert_eq!(farming.items["WHEAT"].max_tiers, 9);
        assert_eq!(farming.items["WHEAT"].tiers[1].amount_required, 100);
    }

    #[test]
    fn skyblock_skills_endpoint_deserializes() {
        let response: SkillsResource = serde_json::from_str(
            r#"{"success":true,"lastUpdated":1,"skills":{"combat":{"name":"Combat","description":"Fight things","maxLevel":60,"levels":[{"level":1,"requiredExperience":0,"unlocks":[]},{"level":2,"requiredExperience":50,"unlocks":["Warrior"]}]}}}"#,
        )
        .expect("skills");
        let combat = &response.skills["combat"];
        assert_eq!(combat.max_level, 60);
        assert_eq!(combat.levels[1].required_experience, 50.0);
        assert_eq!(combat.levels[1].unlocks[0], json!("Warrior"));
    }

    #[test]
    fn skyblock_items_endpoint_deserializes() {
        let response: ItemsResource = serde_json::from_str(
            r#"{"success":true,"lastUpdated":1,"items":[{"id":"HYPERION","name":"Hyperion","material":"IRON_SWORD","tier":"LEGENDARY","category":"SWORD","npc_sell_price":1000,"stats":{"DAMAGE":260},"color":"ff0000"}]}"#,
        )
        .expect("items");
        let item = &response.items[0];
        assert_eq!(item.id, "HYPERION");
        assert_eq!(item.npc_sell_price, 1_000.0);
        assert_eq!(item.stats["DAMAGE"], 260.0);
        assert_eq!(item.tier.as_deref(), Some("LEGENDARY"));
    }

    #[test]
    fn skyblock_election_endpoint_deserializes() {
        let response: ElectionResource = serde_json::from_str(
            r#"{"success":true,"lastUpdated":1,"mayor":{"key":"SCORPIUS","name":"Scorpius","perks":[{"name":"Dark Auction","description":"More dark auctions"}]},"current":{"year":420,"candidates":[{"key":"SCORPIUS","name":"Scorpius","perks":[{"name":"Dark Auction","description":"More dark auctions"}],"votes":123456}]}}"#,
        )
        .expect("election");
        assert_eq!(response.mayor.as_ref().unwrap().name, "Scorpius");
        assert_eq!(response.mayor.unwrap().perks[0].name, "Dark Auction");
        let current = response.current.expect("current");
        assert_eq!(current.year, 420);
        assert_eq!(current.candidates[0].votes, 123_456);
    }

    #[test]
    fn skyblock_bingo_endpoint_deserializes() {
        let response: BingoResource = serde_json::from_str(
            r#"{"success":true,"lastUpdated":1,"id":42,"name":"Bingo","goals":[{"id":"1-1","name":"Collect a diamond","tier":"EASY","lore":"Mine one","required":1}]}"#,
        )
        .expect("bingo");
        assert_eq!(response.id, 42);
        assert_eq!(response.goals[0].tier.as_deref(), Some("EASY"));
        assert_eq!(response.goals[0].required, 1);
    }

    // -- NBT-backed payloads ---------------------------------------------

    fn auctions_fixture() -> String {
        json!({
            "success": true,
            "page": 0,
            "totalPages": 1,
            "totalAuctions": 1,
            "lastUpdated": 1,
            "auctions": [{
                "uuid": "auction-1",
                "item_name": "Hyperion",
                "item_bytes": NBT_GZIP_B64,
                "bin": true,
                "starting_bid": 1_000_000,
                "highest_bid_amount": 0,
                "claimed": false,
                "tier": "LEGENDARY",
                "category": "weapon",
                "extra": "Bed Wars"
            }]
        })
        .to_string()
    }

    #[test]
    fn auctions_endpoint_decodes_item_bytes() {
        let response: AuctionsResponse = serde_json::from_str(&auctions_fixture()).expect("auctions");
        assert_eq!(response.total_auctions, 1);
        let auction = &response.auctions[0];
        assert_eq!(auction.item_name.as_deref(), Some("Hyperion"));
        assert!(auction.bin);
        assert_eq!(auction.starting_bid, 1_000_000.0);
        let payload = auction.item_bytes.as_ref().expect("item bytes");
        assert_eq!(payload.raw.len(), 140);
        let item = payload.first_item().expect("item");
        assert_eq!(item.id.as_deref(), Some("minecraft:skull"));
        assert_eq!(item.extra_attribute_id.as_deref(), Some("HYPERION"));
        assert_eq!(item.display_name.as_deref(), Some("§6Legendary Sword"));
        assert_eq!(item.count, 1);
    }

    #[test]
    fn auction_malformed_item_bytes_fail_closed() {
        let bad = json!({
            "success": true,
            "auctions": [{ "item_bytes": "aGVsbG8=" }]
        })
        .to_string();
        assert!(serde_json::from_str::<AuctionsResponse>(&bad).is_err());
        let bad = json!({
            "success": true,
            "auctions": [{ "item_bytes": "!!not-base64!!" }]
        })
        .to_string();
        assert!(serde_json::from_str::<AuctionsResponse>(&bad).is_err());
    }

    #[test]
    fn bazaar_endpoint_deserializes() {
        let response: BazaarResponse = serde_json::from_str(
            r#"{"success":true,"lastUpdated":1,"products":{"HYPERION":{"product_id":"HYPERION","sell_summary":[{"amount":3,"pricePerUnit":100.5,"orders":2}],"buy_summary":[],"quick_status":{"productId":"HYPERION","sellPrice":100.5,"sellVolume":3,"sellMovingWeek":10,"sellOrders":2,"buyPrice":120.0,"buyVolume":1,"buyMovingWeek":5,"buyOrders":1}}}}"#,
        )
        .expect("bazaar");
        let product = &response.products["HYPERION"];
        assert_eq!(product.quick_status.sell_price, 100.5);
        assert_eq!(product.quick_status.buy_orders, 1);
        assert_eq!(product.sell_summary[0].price_per_unit, 100.5);
        assert!(product.buy_summary.is_empty());
    }

    #[test]
    fn firesales_endpoint_deserializes() {
        let response: FiresalesResponse = serde_json::from_str(
            r#"{"success":true,"lastUpdated":1,"sales":[{"item_id":"BOOSTER_COOKIE","start":1700000000000,"end":1700003600000,"amount":500,"price":325}]}"#,
        )
        .expect("firesales");
        assert_eq!(response.sales[0].item_id, "BOOSTER_COOKIE");
        assert_eq!(response.sales[0].price, 325);
    }

    fn profiles_fixture() -> String {
        json!({
            "success": true,
            "profiles": [{
                "profile_id": "profile-1",
                "cute_name": "Grapes",
                "game_mode": "ironman",
                "selected": true,
                "banking": { "balance": 5000.0 },
                "members": {
                    "069a79f444e94726a5befca90e38aaf5": {
                        "skills": { "combat": 100.0, "mining": 50.0 },
                        "slayer": { "slayer_bosses": { "zombie": { "xp": 1000.0 } } },
                        "dungeons": {
                            "dungeon_types": { "catacombs": { "experience": 250000.0 } },
                            "player_classes": { "healer": { "experience": 10000.0 } }
                        },
                        "currencies": { "coin_purse": 12345.5 },
                        "collection": { "WHEAT": 100 },
                        "inventory": {
                            "inv_contents": { "type": 0, "data": NBT_GZIP_B64 },
                            "inv_armor": { "type": 0, "data": NBT_GZIP_B64 }
                        }
                    }
                }
            }]
        })
        .to_string()
    }

    #[test]
    fn profiles_endpoint_decodes_member_inventory() {
        let response: ProfilesResponse = serde_json::from_str(&profiles_fixture()).expect("profiles");
        let profile = &response.profiles[0];
        assert_eq!(profile.cute_name.as_deref(), Some("Grapes"));
        assert_eq!(profile.game_mode.as_deref(), Some("ironman"));
        assert!(profile.selected);
        assert_eq!(profile.banking.as_ref().unwrap().balance, 5_000.0);

        let member = profile.members.values().next().expect("member");
        assert_eq!(member.skills["combat"], 100.0);
        assert_eq!(member.slayer.slayer_bosses["zombie"].xp, 1_000.0);
        assert_eq!(
            member.dungeons.dungeon_types["catacombs"].experience,
            250_000.0
        );
        assert_eq!(member.dungeons.player_classes["healer"].experience, 10_000.0);
        assert_eq!(member.currencies.coin_purse, 12_345.5);
        assert_eq!(member.collection["WHEAT"], 100);

        let payload = member
            .inventory
            .inv_contents
            .as_ref()
            .expect("inv contents")
            .data
            .as_ref()
            .expect("decoded data");
        assert_eq!(
            payload.first_item().unwrap().extra_attribute_id.as_deref(),
            Some("HYPERION")
        );
        assert!(member.inventory.inv_armor.is_some());
        assert!(member.inventory.ender_chest_contents.is_none());
    }

    #[test]
    fn profiles_malformed_inventory_fails_closed() {
        let bad = json!({
            "success": true,
            "profiles": [{
                "members": {
                    "x": { "inventory": { "inv_contents": { "type": 0, "data": "!!!" } } }
                }
            }]
        })
        .to_string();
        assert!(serde_json::from_str::<ProfilesResponse>(&bad).is_err());
    }

    // -- base64 / gzip / NBT ----------------------------------------------

    #[test]
    fn base64_decodes_padding_and_url_safe() {
        assert_eq!(base64_decode("aGVsbG8=").expect("std"), b"hello");
        assert_eq!(base64_decode("aGVsbG8").expect("no padding"), b"hello");
        assert_eq!(base64_decode("-_8=").expect("url safe"), [0xfb, 0xff]);
        assert!(base64_decode("a").is_err());
        assert!(base64_decode("!!!!").is_err());
    }

    #[test]
    fn gzip_stored_blocks_decode_and_respect_limit() {
        let payload = b"hello nbt".to_vec();
        let compressed = gzip_stored(&payload);
        assert_eq!(gzip_decompress(&compressed, 1024).expect("stored"), payload);
        assert!(matches!(
            gzip_decompress(&compressed, 4),
            Err(HypixelError::Limit { .. })
        ));
        assert!(matches!(
            gzip_decompress(&[0x1f, 0x8b], 1024),
            Err(HypixelError::Malformed { .. })
        ));
        assert!(matches!(
            gzip_decompress(&[0x1f, 0x8c, 0x08, 0, 0, 0, 0, 0, 0, 3, 0, 0, 0, 0, 0, 0, 0, 0], 1024),
            Err(HypixelError::Malformed { .. })
        ));
    }

    #[test]
    fn nbt_payload_decodes_extra_attributes() {
        let payload = ItemPayload::from_base64_gzip(NBT_GZIP_B64).expect("decode");
        assert_eq!(payload.raw.len(), 140);
        assert_eq!(payload.raw[0], TAG_COMPOUND);
        assert_eq!(payload.items.len(), 1);
        let item = &payload.items[0];
        assert_eq!(item.id.as_deref(), Some("minecraft:skull"));
        assert_eq!(item.extra_attribute_id.as_deref(), Some("HYPERION"));
        assert_eq!(item.display_name.as_deref(), Some("§6Legendary Sword"));
        assert_eq!(item.count, 1);
    }

    #[test]
    fn nbt_payload_fails_closed() {
        assert!(matches!(
            ItemPayload::from_base64_gzip("not base64!!"),
            Err(HypixelError::Malformed { .. })
        ));
        // Valid base64, but not gzip.
        assert!(matches!(
            ItemPayload::from_base64_gzip("aGVsbG8="),
            Err(HypixelError::Malformed { .. })
        ));
        // Truncated NBT.
        assert!(matches!(
            read_item_nbt(&[0x0a, 0x00, 0x00]),
            Err(HypixelError::Malformed { .. })
        ));
        // String length over the cap.
        assert!(matches!(
            read_item_nbt(&[0x0a, 0x00, 0x00, 0x08, 0x00, 0x01, b'x', 0xff, 0xff]),
            Err(HypixelError::Limit { .. })
        ));
        // Non-compound root.
        assert!(matches!(
            read_item_nbt(&[0x09, 0x00, 0x00]),
            Err(HypixelError::Malformed { .. })
        ));
    }

    // -- weights ----------------------------------------------------------

    #[test]
    fn senither_skill_weights_match_known_values() {
        close(
            senither_skill_weight(Skill::Combat, 50.0),
            533.832_286_114_062_6,
        );
        close(
            senither_skill_weight(Skill::Mining, 60.0),
            1750.000_033_792_604_2,
        );
        assert_eq!(senither_skill_weight(Skill::Combat, 0.0), 0.0);
        assert_eq!(senither_skill_weight(Skill::Combat, -1.0), 0.0);
        assert_eq!(
            senither_skill_weight(Skill::Combat, f64::INFINITY),
            0.0
        );
        assert_eq!(Skill::from_key("COMBAT"), Some(Skill::Combat));
        assert_eq!(Skill::from_key("nope"), None);
    }

    #[test]
    fn senither_slayer_weights_match_known_values() {
        close(
            senither_slayer_weight(Slayer::Revenant, 1_000_000.0),
            452.898_550_724_637_7,
        );
        close(
            senither_slayer_weight(Slayer::Enderman, 1_430_000.0),
            1000.0,
        );
        assert_eq!(senither_slayer_weight(Slayer::Sven, 0.0), 0.0);
        assert_eq!(Slayer::from_key("wolf"), Some(Slayer::Sven));
        assert_eq!(Slayer::from_key("tarantula"), Some(Slayer::Tarantula));
    }

    #[test]
    fn dungeon_weights_match_known_values() {
        close(catacombs_weight(30.0), 953.683_419_255_693_5);
        close(dungeon_class_weight(30.0), 20.077_545_668_540_917);
        assert_eq!(catacombs_weight(0.0), 0.0);
        assert_eq!(dungeon_class_weight(-1.0), 0.0);
    }

    #[test]
    fn senither_overflow_terms() {
        let base = senither_skill_weight(Skill::Combat, 50.0);
        close(
            senither_skill_weight_with_overflow(Skill::Combat, 50.0, 50.0),
            base,
        );
        close(
            senither_skill_weight_with_overflow(Skill::Combat, 60.0, 50.0),
            919.451_273_097_548_2,
        );
        close(
            senither_overflow(100.0, 10.0, SKILL_OVERFLOW_EXPONENT),
            72.235_980_665_487_8,
        );
        assert_eq!(senither_overflow(100.0, 0.0, SKILL_OVERFLOW_EXPONENT), 0.0);
    }

    #[test]
    fn senither_weight_breakdown() {
        let mut skills = BTreeMap::new();
        skills.insert("combat".to_string(), 50.0);
        skills.insert("unknown".to_string(), 99.0);
        let mut slayers = BTreeMap::new();
        slayers.insert("zombie".to_string(), 1_000_000.0);
        let breakdown = senither_weight(&skills, &slayers, 30.0);
        close(breakdown.skills, 533.832_286_114_062_6);
        close(breakdown.slayers, 452.898_550_724_637_7);
        close(breakdown.dungeons, 953.683_419_255_693_5);
        close(breakdown.total, 1940.414_256_094_393_8);
    }

    #[test]
    fn bedwars_level_from_experience_matches_known_values() {
        for (xp, level) in [
            (0.0, 0),
            (499.0, 0),
            (500.0, 1),
            (1_500.0, 2),
            (3_500.0, 3),
            (7_000.0, 4),
            (12_000.0, 5),
            (487_000.0, 100),
            (487_500.0, 101),
            (1_000_000.0, 207),
        ] {
            assert_eq!(bedwars_level_from_experience(xp), level, "xp {xp}");
        }
        assert_eq!(bedwars_level_from_experience(f64::NAN), 0);
        assert_eq!(bedwars_level_from_experience(-5.0), 0);
        for level in [0, 1, 2, 3, 4, 5, 42, 100, 101, 250] {
            let xp = bedwars_experience_for_level(level);
            assert_eq!(
                bedwars_level_from_experience(xp),
                level,
                "level {level} xp {xp}"
            );
        }
    }

    #[test]
    fn lists_are_capped() {
        let games: Vec<Value> = (0..(MAX_LIST_ENTRIES + 10))
            .map(|index| json!({ "date": index, "gameType": "BEDWARS", "mode": "SOLO", "map": "Ashore", "ended": 0 }))
            .collect();
        let text = json!({ "success": true, "games": games }).to_string();
        let response: RecentGames = serde_json::from_str(&text).expect("parse");
        assert_eq!(response.games.len(), MAX_LIST_ENTRIES);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::sync::atomic::{AtomicUsize, Ordering};

    struct TempDir(PathBuf);

    impl TempDir {
        fn new(label: &str) -> Self {
            static COUNTER: AtomicUsize = AtomicUsize::new(0);
            let serial = COUNTER.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!(
                "ojbs-hypixel-{}-{}-{}",
                std::process::id(),
                serial,
                label
            ));
            fs::create_dir_all(&path).expect("create temp dir");
            Self(path)
        }

        fn path(&self) -> &Path {
            &self.0
        }

        fn write(&self, relative: &str, contents: &str) -> PathBuf {
            let path = self.0.join(relative);
            if let Some(parent) = path.parent() {
                fs::create_dir_all(parent).expect("create parent dir");
            }
            fs::write(&path, contents).expect("write fixture");
            path
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn real_install_root() -> Option<PathBuf> {
        if let Ok(root) = std::env::var("OJBS_LUNAR_ROOT") {
            let root = PathBuf::from(root);
            if has_lunar_data(&root) {
                return Some(root);
            }
        }
        let mut starts = vec![PathBuf::from(env!("CARGO_MANIFEST_DIR"))];
        if let Ok(cwd) = std::env::current_dir() {
            starts.push(cwd);
        }
        for start in starts {
            let mut dir = start.as_path();
            loop {
                let candidate = dir.join("research").join("17").join("lunar-harvest");
                if has_lunar_data(&candidate) {
                    return Some(candidate);
                }
                match dir.parent() {
                    Some(parent) => dir = parent,
                    None => break,
                }
            }
        }
        None
    }

    fn has_lunar_data(root: &Path) -> bool {
        root.join("jar/assets/lunar/data/hypixel/autocomplete.json")
            .is_file()
            || root.join("install/offline/multiver/hypixel").is_dir()
    }

    #[test]
    fn autocomplete_parses_lunar_shape() {
        let text = r#"{
            "party|p": {
                "accept|invite": { "__values__": ["%PLAYERS%"] },
                "__values__": ["help", "list", "leave"]
            },
            "ignore": { "__values__": ["help", "list"] },
            "stream": ["open", "close"],
            "weird": 42
        }"#;
        let autocomplete = Autocomplete::from_json(text).expect("parse autocomplete");
        assert_eq!(
            autocomplete.commands,
            vec!["ignore", "p", "party", "stream", "weird"]
        );
        assert_eq!(
            autocomplete.subcommands["party"],
            vec!["help", "list", "leave", "accept", "invite", "%PLAYERS%"]
        );
        assert_eq!(autocomplete.subcommands["p"], autocomplete.subcommands["party"]);
        assert_eq!(autocomplete.subcommands["stream"], vec!["open", "close"]);
        assert!(!autocomplete.subcommands.contains_key("weird"));
        assert_eq!(autocomplete.autocomplete_for("par"), vec!["party"]);
        assert_eq!(autocomplete.autocomplete_for("party a"), vec!["accept"]);
        assert_eq!(autocomplete.autocomplete_for("party ").len(), 6);
        assert!(autocomplete.autocomplete_for("zzz").is_empty());
    }

    #[test]
    fn autocomplete_caps_and_malformed() {
        let mut map = serde_json::Map::new();
        for index in 0..(MAX_AUTOCOMPLETE_COMMANDS + 24) {
            let mut values = Vec::new();
            for value in 0..(MAX_AUTOCOMPLETE_VALUES + 24) {
                values.push(Value::String(format!("value{value:03}")));
            }
            map.insert(
                format!("cmd{index:03}"),
                json!({ "__values__": values }),
            );
        }
        let text = Value::Object(map).to_string();
        let autocomplete = Autocomplete::from_json(&text).expect("parse autocomplete");
        assert_eq!(autocomplete.commands.len(), MAX_AUTOCOMPLETE_COMMANDS);
        assert_eq!(
            autocomplete.subcommands["cmd000"].len(),
            MAX_AUTOCOMPLETE_VALUES
        );
        assert_eq!(autocomplete.autocomplete_for("cmd").len(), MAX_SUGGESTIONS);

        assert!(matches!(
            Autocomplete::from_json("{"),
            Err(HypixelError::Json(_))
        ));
        // A wrong top-level type is tolerated as an empty dataset.
        assert!(Autocomplete::from_json("[]").expect("tolerant").is_empty());
    }

    #[test]
    fn bedwars_parses_formats_tolerantly() {
        let text = r#"{
            "formats": [
                { "name": "Default", "colors": "7777777", "symbol": "x" },
                { "name": "Iron Prestige", "colors": "fffffff" },
                "Gold",
                { "min_level": 350, "format": "Special", "color": "abc" }
            ]
        }"#;
        let levels = BedwarsLevels::from_json(text).expect("parse bedwars");
        assert_eq!(levels.prestiges.len(), 4);
        assert_eq!(levels.prestiges[0].min_level, 0);
        assert_eq!(levels.prestiges[0].format, "Default");
        assert_eq!(levels.prestiges[0].color, "7777777");
        assert_eq!(levels.prestiges[1].min_level, PRESTIGE_LEVEL_STEP);
        assert_eq!(levels.prestiges[2].format, "Gold");
        assert_eq!(levels.prestiges[2].color, "");
        assert_eq!(levels.prestiges[3].min_level, 350);

        assert_eq!(levels.bedwars_prestige(0).map(|p| p.format.as_str()), Some("Default"));
        assert_eq!(levels.bedwars_prestige(42).map(|p| p.format.as_str()), Some("Default"));
        assert_eq!(
            levels.bedwars_prestige(PRESTIGE_LEVEL_STEP).map(|p| p.format.as_str()),
            Some("Iron Prestige")
        );
        assert_eq!(levels.bedwars_prestige(349).map(|p| p.format.as_str()), Some("Gold"));
        assert_eq!(levels.bedwars_prestige(350).map(|p| p.format.as_str()), Some("Special"));
        assert_eq!(levels.bedwars_prestige(9_999).map(|p| p.format.as_str()), Some("Special"));
        assert!(levels.bedwars_prestige(-1).is_none());
    }

    #[test]
    fn bedwars_caps_and_malformed() {
        let formats: Vec<Value> = (0..(MAX_BEDWARS_PRESTIGES + 10))
            .map(|index| json!({ "name": format!("Tier {index}") }))
            .collect();
        let text = json!({ "formats": formats }).to_string();
        let levels = BedwarsLevels::from_json(&text).expect("parse bedwars");
        assert_eq!(levels.prestiges.len(), MAX_BEDWARS_PRESTIGES);

        assert!(matches!(
            BedwarsLevels::from_json("nope"),
            Err(HypixelError::Json(_))
        ));
        // Root array is accepted directly.
        let direct = BedwarsLevels::from_json(r#"[{"name":"Only"}]"#).expect("direct array");
        assert_eq!(direct.prestiges.len(), 1);
        assert_eq!(direct.prestiges[0].min_level, 0);
    }

    #[test]
    fn quickplay_flattens_modes() {
        let text = r#"[
            {
                "key": "BEDWARS",
                "name": "Bed Wars",
                "icon": "BEDWARS",
                "modes": [
                    { "key": "BEDWARS_EIGHT_ONE", "name": "Solo" },
                    {
                        "key": "DREAMS",
                        "name": "Dreams",
                        "modes": [
                            { "key": "BEDWARS_EIGHT_ONE_RUSH", "name": "Rush Solo" }
                        ]
                    }
                ]
            },
            { "key": "SKYWARS", "name": "SkyWars" }
        ]"#;
        let quickplay = Quickplay::from_json(text).expect("parse quickplay");
        assert_eq!(quickplay.games.len(), 5);

        let bedwars = quickplay.quickplay_by_id("BEDWARS").expect("bedwars");
        assert_eq!(bedwars.server, None);
        assert_eq!(bedwars.mode, None);

        let solo = quickplay.quickplay_by_id("BEDWARS_EIGHT_ONE").expect("solo");
        assert_eq!(solo.name, "Solo");
        assert_eq!(solo.server.as_deref(), Some("BEDWARS"));
        assert_eq!(solo.mode.as_deref(), Some("Bed Wars"));

        let dreams = quickplay.quickplay_by_id("DREAMS").expect("dreams");
        assert_eq!(dreams.mode.as_deref(), Some("Bed Wars"));

        let rush = quickplay
            .quickplay_by_id("bedwars_eight_one_rush")
            .expect("case-insensitive");
        assert_eq!(rush.server.as_deref(), Some("BEDWARS"));
        assert_eq!(rush.mode.as_deref(), Some("Bed Wars / Dreams"));

        let skywars = quickplay.quickplay_by_id("SKYWARS").expect("skywars");
        assert_eq!(skywars.server, None);
        assert!(quickplay.quickplay_by_id("missing").is_none());
    }

    #[test]
    fn quickplay_caps_and_malformed() {
        let games: Vec<Value> = (0..(MAX_QUICKPLAY_GAMES + 50))
            .map(|index| json!({ "key": format!("GAME_{index}"), "name": format!("Game {index}") }))
            .collect();
        let text = Value::Array(games).to_string();
        let quickplay = Quickplay::from_json(&text).expect("parse quickplay");
        assert_eq!(quickplay.games.len(), MAX_QUICKPLAY_GAMES);
        assert_eq!(quickplay.games[0].id, "GAME_0");

        assert!(matches!(
            Quickplay::from_json("[}"),
            Err(HypixelError::Json(_))
        ));
        assert!(Quickplay::from_json("{}").expect("tolerant").games.is_empty());
    }

    #[test]
    fn skyblock_caps_entries() {
        let mut map = serde_json::Map::new();
        for index in 0..(MAX_SKYBLOCK_ENTRIES + 10) {
            map.insert(format!("k{index:04}"), Value::from(index));
        }
        let index =
            SkyblockIndex::from_json(&Value::Object(map).to_string()).expect("parse skyblock");
        assert_eq!(index.entries.len(), MAX_SKYBLOCK_ENTRIES);
        assert!(index.get("k0000").is_some());
        assert!(index.get("k0511").is_some());
        assert!(index.get("k0512").is_none());
    }

    #[test]
    fn skyblock_skips_oversized_entries() {
        let big = "x".repeat(MAX_SKYBLOCK_ENTRY_BYTES + 1);
        let text = format!(r#"{{"small": 1, "big": "{big}"}}"#);
        let index = SkyblockIndex::from_json(&text).expect("parse skyblock");
        assert!(index.get("small").is_some());
        assert!(index.get("big").is_none());
    }

    #[test]
    fn skyblock_loads_files_and_directories() {
        let dir = TempDir::new("skyblock");
        dir.write("pets.json", r#"{"BEE": {"name": "Bee"}}"#);
        dir.write("dungeon/rooms.json", r#"{"rooms": []}"#);
        dir.write("notes.txt", "not json");
        dir.write("bad.json", "{");
        dir.write("huge.json", &"x".repeat(MAX_SKYBLOCK_ENTRY_BYTES + 8));
        dir.write("dungeon/deep/quiz.json", r#"{"q": "a"}"#);

        let index = SkyblockIndex::load(dir.path()).expect("load skyblock dir");
        assert_eq!(index.entries.len(), 3);
        assert!(index.get("pets").is_some());
        assert!(index.get("dungeon/rooms").is_some());
        assert!(index.get("dungeon/deep/quiz").is_some());
        assert!(index.get("huge").is_none());
        assert!(index.get("bad").is_none());

        let single = dir.write("single-file.json", r#"{"one": 1}"#);
        let index = SkyblockIndex::load(&single).expect("load single file");
        assert_eq!(index.entries.len(), 1);
        assert!(index.get("single-file").is_some());

        assert!(matches!(
            SkyblockIndex::load(&dir.path().join("missing")),
            Err(HypixelError::Io(_))
        ));
    }

    #[test]
    fn input_over_limit_is_rejected() {
        let text = " ".repeat(MAX_INPUT_BYTES as usize + 1);
        assert!(matches!(
            Autocomplete::from_json(&text),
            Err(HypixelError::Limit { .. })
        ));
    }

    #[test]
    fn load_missing_file_is_io_error() {
        let dir = TempDir::new("io");
        assert!(matches!(
            Autocomplete::load(&dir.path().join("missing.json")),
            Err(HypixelError::Io(_))
        ));
        assert!(matches!(
            BedwarsLevels::load(&dir.path().join("missing.json")),
            Err(HypixelError::Io(_))
        ));
        assert!(matches!(
            Quickplay::load(&dir.path().join("missing.json")),
            Err(HypixelError::Io(_))
        ));
    }

    #[test]
    fn load_from_reads_lunar_layout() {
        let dir = TempDir::new("layout");
        dir.write(
            "jar/assets/lunar/data/hypixel/autocomplete.json",
            r#"{"play": {"__values__": ["skyblock"]}}"#,
        );
        dir.write(
            "jar/assets/lunar/hypixel/bedwars_levels_format.json",
            r#"{"formats":[{"name":"Default"},{"name":"Iron Prestige"}]}"#,
        );
        dir.write(
            "install/offline/multiver/hypixel/quickplay.json",
            r#"[{"key":"LOBBY","name":"Lobby"}]"#,
        );
        dir.write(
            "install/offline/multiver/hypixel/skyblock/pets.json",
            r#"{"BEE": {}}"#,
        );

        let data = HypixelData::load_from(dir.path());
        assert_eq!(data.autocomplete.commands, vec!["play"]);
        assert_eq!(data.bedwars.prestiges.len(), 2);
        assert_eq!(data.quickplay.games.len(), 1);
        assert_eq!(data.skyblock.entries.len(), 1);
        assert_eq!(data.bedwars.bedwars_prestige(150).map(|p| p.format.as_str()), Some("Iron Prestige"));

        let summary = data.summary();
        assert_eq!(summary.autocomplete_commands, 1);
        assert_eq!(summary.autocomplete_subcommands, 1);
        assert_eq!(summary.bedwars_prestiges, 2);
        assert_eq!(summary.quickplay_games, 1);
        assert_eq!(summary.skyblock_entries, 1);
        assert!(summary.to_string().contains("quickplay: 1 games"));
    }

    #[test]
    fn load_from_missing_root_defaults() {
        let dir = TempDir::new("empty");
        let data = HypixelData::load_from(&dir.path().join("nope"));
        assert_eq!(data, HypixelData::default());
        assert_eq!(data.summary(), HypixelSummary::default());
    }

    #[test]
    fn real_install_counts() {
        let Some(root) = real_install_root() else {
            eprintln!("real Lunar install not present; skipping");
            return;
        };
        let data = HypixelData::load_from(&root);
        let summary = data.summary();
        eprintln!("real install at {}", root.display());
        eprintln!("  autocomplete: {}", summary.autocomplete_commands);
        eprintln!("  subcommand groups: {}", summary.autocomplete_subcommands);
        eprintln!("  bedwars prestiges: {}", summary.bedwars_prestiges);
        eprintln!("  quickplay games: {}", summary.quickplay_games);
        eprintln!("  skyblock entries: {}", summary.skyblock_entries);
        assert!(summary.autocomplete_commands > 0);
        assert!(summary.bedwars_prestiges > 0);
        assert!(summary.quickplay_games > 0);
        assert!(summary.skyblock_entries > 0);
    }
}
