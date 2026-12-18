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
}

impl fmt::Display for HypixelError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            HypixelError::Io(error) => write!(f, "hypixel data io error: {error}"),
            HypixelError::Json(error) => write!(f, "hypixel data json error: {error}"),
            HypixelError::Limit { what, limit } => {
                write!(f, "hypixel data over limit: {what} (max {limit})")
            }
        }
    }
}

impl std::error::Error for HypixelError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            HypixelError::Io(error) => Some(error),
            HypixelError::Json(error) => Some(error),
            HypixelError::Limit { .. } => None,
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
