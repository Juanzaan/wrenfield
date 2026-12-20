//! Merge the Lunar area maps into one machine-readable class table.
//!
//! ```text
//! ojbs-decomp roles [--maps FILE|DIR]... [--corpus DIR] [--asar PATH]...
//!                    [--min-confidence high|medium|low] [-o FILE]
//! ```
//!
//! Every area map under `research/lunar-map/*.md` carries a fenced JSON index of
//! `{obf, role, evidence, reversal, confidence}` records. `roles` reads those
//! indexes (plus any extra JSON class maps and launcher `app.asar` class maps),
//! merges duplicates by class - the highest confidence wins, ties keep the first
//! record in source order - and emits one JSON document:
//!
//! ```text
//! { schema, sources, class_count, area_counts, confidence_counts,
//!   merged_count, skipped_records, classes[], merged[], unmapped[], warnings[] }
//! ```
//!
//! Each `classes` entry is exactly
//! `{obf_or_named, area, role, confidence, evidence, reversal_match}` with
//! `confidence` normalised to `high` / `medium` / `low` (`[LOCAL]` alone counts as
//! high, `[INFERRED]` alone as medium, an explicit `high|medium|low` wins over
//! either tag). `area` is the record's own `area` when it has one, else the map
//! file stem (`hud`, `modules`, `apollo-network-auth`, ...); records read from an
//! `app.asar` class map default to `app-asar`.
//!
//! With `--corpus DIR` the named corpus (`.java` / `.class` tree) is scanned too:
//! classes no map covers are listed under `unmapped`. Coverage is exact match or
//! a dotted suffix match, so a bare obf name covers its fully qualified path.
//! Everything is bounded: file size, record count, corpus file count and text
//! field length; a malformed map fails closed with the file and block named.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

use crate::emit::json_escape;
use crate::json::{parse_json, Json};

/// Schema tag written at the head of the roles document.
pub const ROLES_SCHEMA: &str = "lunar-roles/1";
/// Largest map file read.
pub const MAX_MAP_FILE_BYTES: u64 = 64 * 1024 * 1024;
/// Most records kept across every map.
pub const MAX_ROLE_RECORDS: usize = 1_000_000;
/// Longest single text field (class, area, role, evidence, reversal) kept.
pub const MAX_TEXT_BYTES: usize = 16 * 1024;
/// Most corpus files scanned for `--corpus`.
pub const MAX_CORPUS_FILES: usize = 200_000;
/// Deepest directory walk for `--maps`, `--asar` and `--corpus`.
pub const MAX_WALK_DEPTH: usize = 64;
/// Lunar's common class prefix; stripped before comparing two map keys.
pub const CLIENT_PREFIX: &str = "com.moonsworth.lunar.client.";
/// Where the area maps live when `--maps` is not given.
pub const DEFAULT_MAPS_DIR: &str = "research/lunar-map";
/// How much of a `.java` file is read to find its package declaration.
const PACKAGE_HEAD_BYTES: usize = 8 * 1024;

const USAGE: &str = "usage:
  ojbs-decomp roles [--maps FILE|DIR]... [--corpus DIR] [--asar PATH]...
                     [--min-confidence high|medium|low] [-o FILE]";

// ---------------------------------------------------------------- confidence

/// Normalised confidence of one class claim.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Confidence {
    Low,
    Medium,
    High,
}

impl Confidence {
    /// Lenient parse for map values: an explicit `high`/`medium`/`low` wins,
    /// then the `[LOCAL]`/`[INFERRED]` evidence tags, then low.
    pub fn parse(raw: &str) -> Self {
        let text = raw.to_ascii_lowercase();
        if text.contains("high") {
            Self::High
        } else if text.contains("medium") {
            Self::Medium
        } else if text.contains("low") {
            Self::Low
        } else if text.contains("local") {
            Self::High
        } else if text.contains("inferred") {
            Self::Medium
        } else {
            Self::Low
        }
    }

    /// Strict parse for the command line: only the three canonical names.
    pub fn from_label(raw: &str) -> Option<Self> {
        match raw {
            "high" => Some(Self::High),
            "medium" => Some(Self::Medium),
            "low" => Some(Self::Low),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Low => "low",
            Self::Medium => "medium",
            Self::High => "high",
        }
    }

    fn rank(self) -> u8 {
        match self {
            Self::Low => 1,
            Self::Medium => 2,
            Self::High => 3,
        }
    }

    /// Whether `raw` carries one of the tokens the maps use.
    fn is_known_token(raw: &str) -> bool {
        let text = raw.to_ascii_lowercase();
        ["high", "medium", "low", "local", "inferred"]
            .iter()
            .any(|token| text.contains(token))
    }
}

// ---------------------------------------------------------------- records

/// One class claim after reading a map.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoleRecord {
    pub obf_or_named: String,
    pub area: String,
    pub role: String,
    pub confidence: Confidence,
    pub evidence: String,
    pub reversal_match: String,
}

impl RoleRecord {
    fn to_json(&self) -> String {
        format!(
            "{{\"obf_or_named\": \"{}\", \"area\": \"{}\", \"role\": \"{}\", \"confidence\": \"{}\", \"evidence\": \"{}\", \"reversal_match\": \"{}\"}}",
            json_escape(&self.obf_or_named),
            json_escape(&self.area),
            json_escape(&self.role),
            self.confidence.as_str(),
            json_escape(&self.evidence),
            json_escape(&self.reversal_match),
        )
    }
}

/// A class that appeared in more than one record, with the merged result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MergedClass {
    pub obf_or_named: String,
    pub records: usize,
    pub areas: Vec<String>,
    pub confidence: Confidence,
}

/// A corpus class that no map covers.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct UnmappedClass {
    pub class: String,
    pub source: String,
}

/// Which inputs produced the table.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Sources {
    pub maps: Vec<String>,
    pub corpus: Option<String>,
    pub asar: Vec<String>,
}

/// Everything `roles` produced, ready to render.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RolesReport {
    pub classes: Vec<RoleRecord>,
    pub merged: Vec<MergedClass>,
    pub unmapped: Vec<UnmappedClass>,
    pub area_counts: BTreeMap<String, usize>,
    pub confidence_counts: BTreeMap<String, usize>,
    pub skipped_records: usize,
    pub sources: Sources,
    pub warnings: Vec<String>,
}

impl RolesReport {
    /// The whole table as one JSON document.
    pub fn to_json(&self) -> String {
        let mut out = String::new();
        out.push_str("{\n");
        let _ = writeln!(out, "  \"schema\": \"{}\",", ROLES_SCHEMA);
        out.push_str("  \"sources\": {\n");
        out.push_str("    \"maps\": ");
        push_string_array(&mut out, &self.sources.maps);
        out.push_str(",\n    \"corpus\": ");
        match &self.sources.corpus {
            Some(path) => {
                out.push('"');
                out.push_str(&json_escape(path));
                out.push('"');
            }
            None => out.push_str("null"),
        }
        out.push_str(",\n    \"asar\": ");
        push_string_array(&mut out, &self.sources.asar);
        out.push_str("\n  },\n");

        let _ = writeln!(out, "  \"class_count\": {},", self.classes.len());
        out.push_str("  \"area_counts\": {");
        for (i, (area, count)) in self.area_counts.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            let _ = write!(out, " \"{}\": {}", json_escape(area), count);
        }
        out.push_str(" },\n");

        out.push_str("  \"confidence_counts\": {");
        for (i, confidence) in [Confidence::High, Confidence::Medium, Confidence::Low]
            .iter()
            .enumerate()
        {
            if i > 0 {
                out.push(',');
            }
            let count = self.confidence_counts.get(confidence.as_str()).copied().unwrap_or(0);
            let _ = write!(out, " \"{}\": {}", confidence.as_str(), count);
        }
        out.push_str(" },\n");

        let _ = writeln!(out, "  \"merged_count\": {},", self.merged.len());
        let _ = writeln!(out, "  \"skipped_records\": {},", self.skipped_records);

        out.push_str("  \"classes\": [");
        for (i, record) in self.classes.iter().enumerate() {
            out.push_str(if i == 0 { "\n    " } else { ",\n    " });
            out.push_str(&record.to_json());
        }
        out.push_str(if self.classes.is_empty() { "]," } else { "\n  ]," });
        out.push('\n');

        out.push_str("  \"merged\": [");
        for (i, merged) in self.merged.iter().enumerate() {
            out.push_str(if i == 0 { "\n    " } else { ",\n    " });
            let _ = write!(
                out,
                "{{\"obf_or_named\": \"{}\", \"records\": {}, \"areas\": ",
                json_escape(&merged.obf_or_named),
                merged.records
            );
            push_string_array(&mut out, &merged.areas);
            let _ = write!(
                out,
                ", \"confidence\": \"{}\"}}",
                merged.confidence.as_str()
            );
        }
        out.push_str(if self.merged.is_empty() { "]," } else { "\n  ]," });
        out.push('\n');

        out.push_str("  \"unmapped\": [");
        for (i, unmapped) in self.unmapped.iter().enumerate() {
            out.push_str(if i == 0 { "\n    " } else { ",\n    " });
            let _ = write!(
                out,
                "{{\"class\": \"{}\", \"source\": \"{}\"}}",
                json_escape(&unmapped.class),
                json_escape(&unmapped.source)
            );
        }
        out.push_str(if self.unmapped.is_empty() { "]," } else { "\n  ]," });
        out.push('\n');

        out.push_str("  \"warnings\": ");
        push_string_array(&mut out, &self.warnings);
        out.push('\n');
        out.push_str("}\n");
        out
    }
}

fn push_string_array(out: &mut String, items: &[String]) {
    out.push('[');
    for (i, item) in items.iter().enumerate() {
        if i > 0 {
            out.push_str(", ");
        }
        out.push('"');
        out.push_str(&json_escape(item));
        out.push('"');
    }
    out.push(']');
}

// ---------------------------------------------------------------- options

/// Parsed `roles` invocation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RolesOptions {
    pub maps: Vec<PathBuf>,
    pub corpus: Option<PathBuf>,
    pub asar: Vec<PathBuf>,
    pub min_confidence: Option<Confidence>,
    pub out: Option<PathBuf>,
}

/// Parses the arguments that follow `roles`.
pub fn parse_cli(raw: &[String]) -> Result<RolesOptions, String> {
    let mut options = RolesOptions {
        maps: Vec::new(),
        corpus: None,
        asar: Vec::new(),
        min_confidence: None,
        out: None,
    };
    let mut position = 0usize;
    while position < raw.len() {
        let arg = raw[position].as_str();
        match arg {
            "--maps" | "--corpus" | "--asar" | "--min-confidence" | "-o" | "--out" => {
                let value = raw
                    .get(position + 1)
                    .ok_or_else(|| format!("{arg} needs a value\n{USAGE}"))?;
                match arg {
                    "--maps" => options.maps.push(PathBuf::from(value)),
                    "--corpus" => options.corpus = Some(PathBuf::from(value)),
                    "--asar" => options.asar.push(PathBuf::from(value)),
                    "--min-confidence" => {
                        options.min_confidence = Some(Confidence::from_label(value).ok_or_else(
                            || format!("--min-confidence takes high, medium or low, got {value:?}"),
                        )?);
                    }
                    _ => options.out = Some(PathBuf::from(value)),
                }
                position += 2;
            }
            other if other.starts_with('-') => {
                return Err(format!("unknown roles option {other:?}\n{USAGE}"));
            }
            other => {
                return Err(format!("unexpected argument {other:?}\n{USAGE}"));
            }
        }
    }
    Ok(options)
}

/// Entry point for `ojbs-decomp roles ...`.
pub fn run_cli(raw: &[String]) -> Result<(), String> {
    let options = parse_cli(raw)?;
    let report = build_roles(&options)?;
    for warning in &report.warnings {
        eprintln!("warning: {warning}");
    }
    let json = report.to_json();
    match &options.out {
        Some(path) => {
            fs::write(path, &json).map_err(|e| format!("{}: {e}", path.display()))?;
            eprintln!(
                "wrote {} ({} classes across {} areas, {} merged)",
                path.display(),
                report.classes.len(),
                report.area_counts.len(),
                report.merged.len()
            );
        }
        None => print!("{json}"),
    }
    Ok(())
}

// ---------------------------------------------------------------- sources

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Origin {
    Maps,
    Asar,
}

#[derive(Debug, Clone)]
struct MapSource {
    path: PathBuf,
    area: String,
    origin: Origin,
}

#[derive(Debug, Default)]
struct Stats {
    documents: usize,
    records_from_asar: usize,
    skipped_non_object: usize,
    skipped_without_key: usize,
    skipped_non_class: usize,
    markdown_without_json: usize,
    unknown_confidence: BTreeSet<String>,
}

/// Builds the merged class table from the area maps, extra maps, the optional
/// named corpus and the optional `app.asar` class maps.
pub fn build_roles(options: &RolesOptions) -> Result<RolesReport, String> {
    let maps = if options.maps.is_empty() {
        let default = PathBuf::from(DEFAULT_MAPS_DIR);
        if default.exists() {
            vec![default]
        } else {
            return Err(format!(
                "no maps given and {DEFAULT_MAPS_DIR} does not exist\n{USAGE}"
            ));
        }
    } else {
        options.maps.clone()
    };

    let mut sources = Vec::new();
    collect_map_sources(&maps, Origin::Maps, &mut sources)?;
    collect_map_sources(&options.asar, Origin::Asar, &mut sources)?;
    if sources.is_empty() {
        return Err("no map files found in the given paths".to_string());
    }

    let mut stats = Stats::default();
    let mut records = Vec::new();
    for source in &sources {
        load_source(source, &mut records, &mut stats)?;
    }

    let winners = merge_records(records);
    let mut classes: Vec<RoleRecord> = Vec::with_capacity(winners.len());
    let mut merged = Vec::new();
    for winner in winners.into_values() {
        if winner.seen > 1 {
            merged.push(MergedClass {
                obf_or_named: winner.record.obf_or_named.clone(),
                records: winner.seen,
                areas: winner.areas.into_iter().collect(),
                confidence: winner.record.confidence,
            });
        }
        classes.push(winner.record);
    }
    classes.sort_by(|a, b| {
        a.area
            .cmp(&b.area)
            .then_with(|| a.obf_or_named.cmp(&b.obf_or_named))
            .then_with(|| b.confidence.rank().cmp(&a.confidence.rank()))
    });
    merged.sort_by(|a, b| a.obf_or_named.cmp(&b.obf_or_named));

    let mut warnings = Vec::new();
    if stats.markdown_without_json > 0 {
        warnings.push(format!(
            "{} markdown file(s) carried no ```json block",
            stats.markdown_without_json
        ));
    }
    if stats.skipped_non_object > 0 {
        warnings.push(format!(
            "{} JSON record(s) were not objects and were skipped",
            stats.skipped_non_object
        ));
    }
    if stats.skipped_without_key > 0 {
        warnings.push(format!(
            "{} JSON record(s) had no class key and were skipped",
            stats.skipped_without_key
        ));
    }
    if stats.skipped_non_class > 0 {
        warnings.push(format!(
            "{} map key(s) are not single class names (family roll-ups) and were skipped",
            stats.skipped_non_class
        ));
    }
    for token in &stats.unknown_confidence {
        warnings.push(format!(
            "unknown confidence {token:?} treated as low"
        ));
    }
    if !options.asar.is_empty() && stats.records_from_asar == 0 {
        warnings.push(format!(
            "no class maps found under the app.asar path(s): {}",
            options
                .asar
                .iter()
                .map(|p| p.display().to_string())
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }

    let mut unmapped = Vec::new();
    if let Some(corpus) = &options.corpus {
        let corpus_classes = corpus_classes(corpus)?;
        let keys: BTreeSet<String> = classes.iter().map(|r| canonical_key(&r.obf_or_named)).collect();
        let last_segments: BTreeSet<String> = keys
            .iter()
            .filter_map(|key| key.rsplit('.').next().map(str::to_string))
            .collect();
        for class in corpus_classes {
            if !covered(&class, &keys, &last_segments) {
                if unmapped.len() >= MAX_ROLE_RECORDS {
                    warnings.push(format!("unmapped list truncated at {MAX_ROLE_RECORDS}"));
                    break;
                }
                unmapped.push(UnmappedClass {
                    class,
                    source: "corpus".to_string(),
                });
            }
        }
    }

    if let Some(min) = options.min_confidence {
        classes.retain(|record| record.confidence.rank() >= min.rank());
    }

    let mut area_counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut confidence_counts: BTreeMap<String, usize> = BTreeMap::new();
    for record in &classes {
        *area_counts.entry(record.area.clone()).or_insert(0) += 1;
        *confidence_counts
            .entry(record.confidence.as_str().to_string())
            .or_insert(0) += 1;
    }

    Ok(RolesReport {
        classes,
        merged,
        unmapped,
        area_counts,
        confidence_counts,
        skipped_records: stats.skipped_non_object
            + stats.skipped_without_key
            + stats.skipped_non_class,
        sources: Sources {
            maps: maps
                .iter()
                .map(|p| p.display().to_string())
                .collect(),
            corpus: options.corpus.as_ref().map(|p| p.display().to_string()),
            asar: options.asar.iter().map(|p| p.display().to_string()).collect(),
        },
        warnings,
    })
}

fn collect_map_sources(
    inputs: &[PathBuf],
    origin: Origin,
    out: &mut Vec<MapSource>,
) -> Result<(), String> {
    let mut files: BTreeMap<PathBuf, Origin> = BTreeMap::new();
    for input in inputs {
        if input.is_dir() {
            let mut found = Vec::new();
            walk_files(input, &mut found, 0, MAX_WALK_DEPTH)?;
            for path in found {
                if is_map_file(&path) {
                    files.entry(path).or_insert(origin);
                }
            }
        } else if input.is_file() {
            if !is_map_file(input) {
                return Err(format!(
                    "{}: a class map must be .md, .markdown or .json",
                    input.display()
                ));
            }
            files.entry(input.clone()).or_insert(origin);
        } else {
            return Err(format!("{}: no such file or directory", input.display()));
        }
    }
    for (path, origin) in files {
        let area = match origin {
            Origin::Maps => path
                .file_stem()
                .and_then(|stem| stem.to_str())
                .unwrap_or("map")
                .to_string(),
            // Launcher class maps are one bundle, not Java area families; a
            // record that names its own area still wins.
            Origin::Asar => "app-asar".to_string(),
        };
        out.push(MapSource { path, area, origin });
    }
    Ok(())
}

fn is_map_file(path: &Path) -> bool {
    matches!(
        path.extension()
            .and_then(|e| e.to_str())
            .map(|e| e.to_ascii_lowercase())
            .as_deref(),
        Some("md") | Some("markdown") | Some("json")
    )
}

fn walk_files(
    root: &Path,
    out: &mut Vec<PathBuf>,
    depth: usize,
    max_depth: usize,
) -> Result<(), String> {
    if depth > max_depth {
        return Err(format!("{}: directory tree deeper than {max_depth}", root.display()));
    }
    let entries = fs::read_dir(root).map_err(|e| format!("{}: {e}", root.display()))?;
    let mut dirs = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|e| format!("{}: {e}", root.display()))?;
        let path = entry.path();
        let file_type = entry
            .file_type()
            .map_err(|e| format!("{}: {e}", path.display()))?;
        if file_type.is_dir() {
            dirs.push(path);
        } else if file_type.is_file() {
            out.push(path);
        }
    }
    dirs.sort();
    for dir in dirs {
        walk_files(&dir, out, depth + 1, max_depth)?;
    }
    out.sort();
    Ok(())
}

// ---------------------------------------------------------------- reading

fn load_source(
    source: &MapSource,
    records: &mut Vec<RawRecord>,
    stats: &mut Stats,
) -> Result<(), String> {
    let meta = fs::metadata(&source.path).map_err(|e| format!("{}: {e}", source.path.display()))?;
    if meta.len() > MAX_MAP_FILE_BYTES {
        return Err(format!(
            "{}: {} bytes exceeds the {MAX_MAP_FILE_BYTES}-byte map limit",
            source.path.display(),
            meta.len()
        ));
    }
    let text = fs::read_to_string(&source.path)
        .map_err(|e| format!("{}: {e} (maps must be UTF-8)", source.path.display()))?;
    let ext = source
        .path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())
        .unwrap_or_default();
    let blocks = if ext == "md" || ext == "markdown" {
        let blocks = fenced_json_blocks(&text).map_err(|e| format!("{}: {e}", source.path.display()))?;
        if blocks.is_empty() {
            stats.markdown_without_json += 1;
        }
        blocks
    } else {
        vec![text]
    };
    for (block_index, block) in blocks.iter().enumerate() {
        let doc = parse_json(block).map_err(|e| {
            format!(
                "{}: JSON block {}: {e}",
                source.path.display(),
                block_index + 1
            )
        })?;
        stats.documents += 1;
        let before = records.len();
        ingest_document(&doc, source, records, stats).map_err(|e| {
            format!(
                "{}: JSON block {}: {e}",
                source.path.display(),
                block_index + 1
            )
        })?;
        if source.origin == Origin::Asar {
            stats.records_from_asar += records.len() - before;
        }
    }
    Ok(())
}

/// Collects the bodies of every fenced `json` block, in file order.
fn fenced_json_blocks(text: &str) -> Result<Vec<String>, String> {
    let mut blocks = Vec::new();
    let mut current: Option<Vec<&str>> = None;
    for line in text.lines() {
        match &mut current {
            None => {
                let trimmed = line.trim_start();
                if let Some(info) = trimmed.strip_prefix("```") {
                    let tag = info.split_whitespace().next().unwrap_or("");
                    if tag.eq_ignore_ascii_case("json") {
                        current = Some(Vec::new());
                    }
                }
            }
            Some(body) => {
                if line.trim_start().starts_with("```") {
                    blocks.push(body.join("\n"));
                    current = None;
                } else {
                    body.push(line);
                }
            }
        }
    }
    if current.is_some() {
        return Err("unterminated ```json block".to_string());
    }
    Ok(blocks)
}

fn ingest_document(
    doc: &Json,
    source: &MapSource,
    records: &mut Vec<RawRecord>,
    stats: &mut Stats,
) -> Result<(), String> {
    match doc {
        Json::Array(items) => {
            for item in items {
                push_record(item, source, records, stats)?;
            }
            Ok(())
        }
        Json::Obj(_) => {
            if let Some(items) = doc.get_array_ref("classes") {
                for item in items {
                    push_record(item, source, records, stats)?;
                }
                Ok(())
            } else {
                // A lone record object is a one-class map.
                push_record(doc, source, records, stats)
            }
        }
        _ => Err(
            "a class map must be an array of records or an object with a \"classes\" array"
                .to_string(),
        ),
    }
}

#[derive(Debug, Clone)]
struct RawRecord {
    key: String,
    record: RoleRecord,
}

fn push_record(
    value: &Json,
    source: &MapSource,
    records: &mut Vec<RawRecord>,
    stats: &mut Stats,
) -> Result<(), String> {
    if !matches!(value, Json::Obj(_)) {
        stats.skipped_non_object += 1;
        return Ok(());
    }
    let Some(raw_key) = first_string(value, &["obf", "obf_or_named", "class", "name"]) else {
        stats.skipped_without_key += 1;
        return Ok(());
    };
    let raw_key = raw_key.trim().trim_matches('`').trim().to_string();
    if raw_key.is_empty() {
        stats.skipped_without_key += 1;
        return Ok(());
    }
    let key = canonical_key(&raw_key);
    if !class_like(&key) {
        stats.skipped_non_class += 1;
        return Ok(());
    }
    if records.len() >= MAX_ROLE_RECORDS {
        return Err(format!("more than {MAX_ROLE_RECORDS} records"));
    }
    let area = match value.get_str("area") {
        Some(area) if !area.trim().is_empty() => area.trim().to_string(),
        _ => source.area.clone(),
    };
    let role = bounded(value.get_str("role"), "role", &source.path)?;
    let evidence = bounded(value.get_str("evidence"), "evidence", &source.path)?;
    let reversal_match = bounded(
        value
            .get_str("reversal")
            .or_else(|| value.get_str("reversal_match")),
        "reversal",
        &source.path,
    )?;
    let confidence_raw = value.get_str("confidence").unwrap_or_default();
    if !confidence_raw.is_empty() && !Confidence::is_known_token(&confidence_raw) {
        stats.unknown_confidence.insert(confidence_raw.clone());
    }
    let record = RoleRecord {
        obf_or_named: raw_key,
        area: bounded(Some(area), "area", &source.path)?,
        role,
        confidence: Confidence::parse(&confidence_raw),
        evidence,
        reversal_match,
    };
    records.push(RawRecord { key, record });
    Ok(())
}

fn first_string(value: &Json, keys: &[&str]) -> Option<String> {
    keys.iter().find_map(|key| value.get_str(key))
}

fn bounded(value: Option<String>, field: &str, source: &Path) -> Result<String, String> {
    let value = value.unwrap_or_default();
    if value.len() > MAX_TEXT_BYTES {
        return Err(format!(
            "{}: {field} field is {} bytes, over the {MAX_TEXT_BYTES}-byte limit",
            source.display(),
            value.len()
        ));
    }
    Ok(value)
}

/// Strips the dotted/slashed notation down to one comparable class path:
/// `/` becomes `.`, and Lunar's common `com.moonsworth.lunar.client.` prefix goes.
pub fn canonical_key(raw: &str) -> String {
    let mut key = raw.trim().replace('/', ".");
    key = key.trim_start_matches('.').to_string();
    if let Some(rest) = key.strip_prefix(CLIENT_PREFIX) {
        key = rest.to_string();
    }
    key
}

/// Whether a key is one class name (dotted identifiers, `$` inners allowed).
pub fn class_like(key: &str) -> bool {
    !key.is_empty()
        && key.split('.').all(|segment| {
            !segment.is_empty()
                && segment
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '$')
        })
}

// ---------------------------------------------------------------- merge

#[derive(Debug)]
struct Winner {
    record: RoleRecord,
    seen: usize,
    areas: BTreeSet<String>,
}

fn merge_records(records: Vec<RawRecord>) -> BTreeMap<String, Winner> {
    let mut winners: BTreeMap<String, Winner> = BTreeMap::new();
    for raw in records {
        match winners.get_mut(&raw.key) {
            None => {
                let mut areas = BTreeSet::new();
                areas.insert(raw.record.area.clone());
                winners.insert(
                    raw.key,
                    Winner {
                        record: raw.record,
                        seen: 1,
                        areas,
                    },
                );
            }
            Some(winner) => {
                winner.seen += 1;
                winner.areas.insert(raw.record.area.clone());
                // Highest confidence wins; a tie keeps the first record in source order.
                if raw.record.confidence.rank() > winner.record.confidence.rank() {
                    let areas = std::mem::take(&mut winner.areas);
                    *winner = Winner {
                        record: raw.record,
                        seen: winner.seen,
                        areas,
                    };
                }
            }
        }
    }
    winners
}

// ---------------------------------------------------------------- corpus

fn corpus_classes(root: &Path) -> Result<BTreeSet<String>, String> {
    if !root.is_dir() {
        return Err(format!("{}: corpus must be a directory", root.display()));
    }
    let mut files = Vec::new();
    walk_files(root, &mut files, 0, MAX_WALK_DEPTH)?;
    let mut classes = BTreeSet::new();
    let mut scanned = 0usize;
    for path in files {
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.to_ascii_lowercase())
            .unwrap_or_default();
        if ext != "java" && ext != "class" {
            continue;
        }
        scanned += 1;
        if scanned > MAX_CORPUS_FILES {
            return Err(format!(
                "{}: more than {MAX_CORPUS_FILES} class files",
                root.display()
            ));
        }
        if let Some(key) = corpus_class_key(root, &path, &ext) {
            classes.insert(key);
        }
    }
    Ok(classes)
}

fn corpus_class_key(root: &Path, path: &Path, ext: &str) -> Option<String> {
    let stem = path.file_stem()?.to_str()?;
    if stem == "module-info" || stem == "package-info" {
        return None;
    }
    if ext == "java" {
        let mut head = String::new();
        let mut file = fs::File::open(path).ok()?;
        let mut buffer = vec![0u8; PACKAGE_HEAD_BYTES];
        let read = file.read(&mut buffer).ok()?;
        buffer.truncate(read);
        head.push_str(&String::from_utf8_lossy(&buffer));
        let package = head.lines().find_map(|line| {
            let line = line.trim();
            line.strip_prefix("package ")
                .and_then(|rest| rest.split(';').next())
                .map(|name| name.trim().to_string())
        });
        return Some(match package {
            Some(package) if !package.is_empty() => format!("{package}.{stem}"),
            _ => stem.to_string(),
        });
    }
    let rel = path.strip_prefix(root).ok()?;
    let mut name = rel.to_string_lossy().replace('\\', "/");
    name = name.trim_end_matches(".class").to_string();
    let dotted = name.replace('/', ".");
    Some(dotted)
}

/// A class is covered when a map key equals it or one of its dotted suffixes,
/// or when a map key's last segment equals it (a corpus in the default package).
fn covered(class: &str, keys: &BTreeSet<String>, last_segments: &BTreeSet<String>) -> bool {
    if keys.contains(class) {
        return true;
    }
    let mut rest = class;
    while let Some(position) = rest.find('.') {
        rest = &rest[position + 1..];
        if keys.contains(rest) {
            return true;
        }
    }
    last_segments.contains(class)
}

// ---------------------------------------------------------------- tests

#[cfg(test)]
mod tests {
    use super::*;

    fn record(obf: &str, area: &str, role: &str, confidence: &str) -> RoleRecord {
        RoleRecord {
            obf_or_named: obf.to_string(),
            area: area.to_string(),
            role: role.to_string(),
            confidence: Confidence::parse(confidence),
            evidence: format!("{role} evidence"),
            reversal_match: format!("{role} reversal"),
        }
    }

    fn raw(obf: &str, area: &str, role: &str, confidence: &str) -> RawRecord {
        RawRecord {
            key: canonical_key(obf),
            record: record(obf, area, role, confidence),
        }
    }

    #[test]
    fn confidence_tokens_normalise() {
        assert_eq!(Confidence::parse("LOCAL"), Confidence::High);
        assert_eq!(Confidence::parse("INFERRED"), Confidence::Medium);
        assert_eq!(Confidence::parse("high"), Confidence::High);
        assert_eq!(Confidence::parse("high [LOCAL]"), Confidence::High);
        assert_eq!(Confidence::parse("[LOCAL] medium"), Confidence::Medium);
        assert_eq!(Confidence::parse("[INFERRED] low"), Confidence::Low);
        assert_eq!(Confidence::parse("medium [INFERRED]"), Confidence::Medium);
        assert_eq!(Confidence::parse(""), Confidence::Low);
        assert_eq!(Confidence::parse("garbage"), Confidence::Low);
        assert_eq!(Confidence::from_label("high"), Some(Confidence::High));
        assert_eq!(Confidence::from_label("HIGH"), None);
        assert_eq!(Confidence::from_label("nope"), None);
        assert!(Confidence::High > Confidence::Medium);
        assert!(Confidence::Medium > Confidence::Low);
    }

    #[test]
    fn canonical_keys_unify_slash_dot_and_client_prefix() {
        assert_eq!(
            canonical_key("com/moonsworth/lunar/client/a/b/C"),
            "a.b.C"
        );
        assert_eq!(
            canonical_key("com.moonsworth.lunar.client.a.b.C"),
            "a.b.C"
        );
        assert_eq!(canonical_key("a.b.C"), "a.b.C");
        assert_eq!(
            canonical_key("com.lunarclient.apollo.ApolloManager"),
            "com.lunarclient.apollo.ApolloManager"
        );
        assert_eq!(canonical_key(".a.b"), "a.b");
    }

    #[test]
    fn class_like_rejects_family_rollups() {
        assert!(class_like("a.b$1"));
        assert!(class_like("fffhzjqphggrtu"));
        assert!(!class_like(""));
        assert!(!class_like("family: gameipc.v1"));
        assert!(!class_like("nfqkzzifmvsonp.hqqfknkxowrwov (1185 class files)"));
        assert!(!class_like("a..b"));
        assert!(!class_like("a/b"));
        assert!(!class_like("com.moonsworth.lunar."));
    }

    #[test]
    fn merge_prefers_the_highest_confidence_record() {
        let winners = merge_records(vec![
            raw("shared.Class", "hud", "hud role", "INFERRED"),
            raw("shared.Class", "modules", "module role", "high [LOCAL]"),
            raw("shared.Class", "chat", "chat role", "LOCAL"),
            raw("solo.One", "hud", "solo role", "LOCAL"),
        ]);
        let shared = &winners["shared.Class"];
        assert_eq!(shared.seen, 3);
        assert_eq!(shared.record.role, "module role");
        assert_eq!(shared.record.confidence, Confidence::High);
        assert_eq!(shared.record.area, "modules");
        assert_eq!(
            shared.areas.iter().cloned().collect::<Vec<_>>(),
            vec!["chat", "hud", "modules"]
        );
        assert_eq!(winners["solo.One"].seen, 1);
    }

    #[test]
    fn merge_ties_keep_the_first_record_in_source_order() {
        let winners = merge_records(vec![
            raw("a.B", "first", "first role", "LOCAL"),
            raw("a.B", "second", "second role", "high"),
        ]);
        assert_eq!(winners["a.B"].record.area, "first");
        assert_eq!(winners["a.B"].record.role, "first role");
    }

    #[test]
    fn fenced_blocks_take_json_only_and_fail_closed() {
        let text = "# m\n\n```json\n[{\"obf\":\"a.B\"}]\n```\n\n```text\nnope\n```\n";
        let blocks = fenced_json_blocks(text).unwrap();
        assert_eq!(blocks, vec!["[{\"obf\":\"a.B\"}]".to_string()]);
        assert!(fenced_json_blocks("```json\n[1]\n").is_err());
    }

    #[test]
    fn record_aliases_are_accepted() {
        let doc = parse_json(
            r#"[{"obf_or_named":"a.B","area":"custom","role":"r","evidence":"e",
                 "reversal_match":"Named","confidence":"high"}]"#,
        )
        .unwrap();
        let source = MapSource {
            path: PathBuf::from("x.md"),
            area: "stem".to_string(),
            origin: Origin::Maps,
        };
        let mut records = Vec::new();
        let mut stats = Stats::default();
        ingest_document(&doc, &source, &mut records, &mut stats).unwrap();
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].record.area, "custom");
        assert_eq!(records[0].record.reversal_match, "Named");
    }

    #[test]
    fn rollup_keys_are_skipped_and_counted() {
        let doc = parse_json(
            r#"[{"obf":"family: websocket.v1","role":"r","evidence":"e","reversal":"-","confidence":"high"},
                 {"obf":"pkg (104 class files)","role":"r","evidence":"e","reversal":"-","confidence":"high"},
                 {"obf":"real.Class","role":"r","evidence":"e","reversal":"-","confidence":"high"}]"#,
        )
        .unwrap();
        let source = MapSource {
            path: PathBuf::from("x.md"),
            area: "stem".to_string(),
            origin: Origin::Maps,
        };
        let mut records = Vec::new();
        let mut stats = Stats::default();
        ingest_document(&doc, &source, &mut records, &mut stats).unwrap();
        assert_eq!(records.len(), 1);
        assert_eq!(stats.skipped_non_class, 2);
    }

    #[test]
    fn coverage_is_exact_or_dotted_suffix() {
        let keys: BTreeSet<String> = ["alpha.Beta".to_string(), "rryjgwqvmdohei".to_string()]
            .into_iter()
            .collect();
        let last: BTreeSet<String> = keys
            .iter()
            .filter_map(|k| k.rsplit('.').next().map(str::to_string))
            .collect();
        assert!(covered("com.example.alpha.Beta", &keys, &last));
        assert!(covered("com.moonsworth.lunar.client.szqtukmelnhzeu.rryjgwqvmdohei", &keys, &last));
        assert!(covered("rryjgwqvmdohei", &keys, &last));
        assert!(!covered("com.example.other.Beta", &keys, &last));
        assert!(!covered("com.example.unmapped.Zeta", &keys, &last));
    }

    #[test]
    fn report_json_is_one_parseable_document() {
        let report = RolesReport {
            classes: vec![record("a.B", "hud", "r", "high"), record("c.D", "chat", "s", "low")],
            merged: vec![MergedClass {
                obf_or_named: "a.B".to_string(),
                records: 2,
                areas: vec!["chat".to_string(), "hud".to_string()],
                confidence: Confidence::High,
            }],
            unmapped: vec![UnmappedClass {
                class: "x.Y".to_string(),
                source: "corpus".to_string(),
            }],
            area_counts: BTreeMap::from([("chat".to_string(), 1), ("hud".to_string(), 1)]),
            confidence_counts: BTreeMap::from([
                ("high".to_string(), 1),
                ("low".to_string(), 1),
            ]),
            skipped_records: 0,
            sources: Sources {
                maps: vec!["research/lunar-map".to_string()],
                corpus: None,
                asar: Vec::new(),
            },
            warnings: Vec::new(),
        };
        let json = report.to_json();
        let parsed = parse_json(&json).expect("roles output must parse");
        assert_eq!(parsed.get_str("schema").as_deref(), Some(ROLES_SCHEMA));
        assert_eq!(parsed.get_str("class_count").as_deref(), Some("2"));
        assert_eq!(parsed.get_array("classes").len(), 2);
        assert_eq!(parsed.get_array("merged").len(), 1);
        assert_eq!(parsed.get_array("unmapped").len(), 1);
        let area_counts = match &parsed {
            Json::Obj(entries) => entries
                .iter()
                .find(|(key, _)| key == "area_counts")
                .map(|(_, value)| value.clone())
                .expect("area_counts"),
            _ => panic!("roles output is an object"),
        };
        assert_eq!(area_counts.get_str("hud").as_deref(), Some("1"));
        assert_eq!(area_counts.get_str("chat").as_deref(), Some("1"));
        let sources = match &parsed {
            Json::Obj(entries) => entries
                .iter()
                .find(|(key, _)| key == "sources")
                .map(|(_, value)| value.clone())
                .expect("sources"),
            _ => panic!("roles output is an object"),
        };
        assert!(matches!(sources, Json::Obj(_)));
        assert!(json.contains("\"confidence_counts\": { \"high\": 1, \"medium\": 0, \"low\": 1 }"));
    }
}
