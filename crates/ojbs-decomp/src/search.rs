//! Class search over a jar or class directory.
//!
//! ```text
//! ojbs-decomp search <jar|dir> [--string S]... [--class REGEX] [--member NAME]
//!                             [--descriptor SUBSTR] [--method-body REGEX]
//!                             [--limit N] [--json]
//! ```
//!
//! Each class is parsed with [`ClassFile`] and indexed by its string constants,
//! source-style class name, superclass, interfaces, and declared member names and
//! descriptors. Malformed classes are skipped with a warning; they never abort a
//! search and never contribute a match.
//!
//! # Filter semantics
//!
//! - `--string` is repeatable. A class passes the string filter when at least one
//!   of its string constants contains **any** needle (OR within the flag).
//! - `--class` is a regex matched against the class's own source name (`a.b.C`).
//! - `--member` is an exact field or method name.
//! - `--descriptor` is a substring match against a field or method descriptor.
//! - `--method-body` is a regex matched against the raw `Code` bytes read as lossy
//!   UTF-8 text. This is a heuristic over bytes, not decompiled source.
//! - Member flags (`--member`, `--descriptor`, `--method-body`) all have to be
//!   satisfied by the **same** declared member for the class to pass.
//! - Different flags are combined with AND: a class matches when it passes every
//!   filter that was given. At least one filter is required.
//!
//! Results are bounded by `--limit` (default [`MAX_RESULTS`], clamped to
//! [`MAX_RESULTS_CEILING`]); matching strings and members per class are capped by
//! [`MAX_STRINGS_PER_CLASS`] and [`MAX_MEMBERS_PER_CLASS`].
//!
//! The regex engine is a small bounded backtracking subset (literals, `.`,
//! classes, `\d \w \s`, groups, alternation, `* + ? {n,m}`, anchors and word
//! boundaries). Lookaround and backreferences are rejected. Matching runs under a
//! step budget, so a pathological pattern fails closed (no match) instead of
//! hanging.

use std::collections::BTreeSet;
use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::classfile::{ClassFile, CpEntry, MAX_CLASS_BYTES};
use crate::emit::json_escape;
use crate::zip::ZipArchive;

// ---------------------------------------------------------------- limits

/// Default result limit; also the value used when `--limit` is absent.
pub const MAX_RESULTS: usize = 200;
/// Hard ceiling on results regardless of `--limit`.
pub const MAX_RESULTS_CEILING: usize = 1_000;
/// Most classes one index will hold.
pub const MAX_INDEX_CLASSES: usize = 65_536;
/// Most matching string constants reported per class.
pub const MAX_STRINGS_PER_CLASS: usize = 128;
/// Most matching members reported per class.
pub const MAX_MEMBERS_PER_CLASS: usize = 128;
/// Longest regex accepted, in chars.
pub const MAX_REGEX_CHARS: usize = 1_024;
/// Longest raw method-body text tested, in chars.
pub const MAX_METHOD_TEXT_CHARS: usize = 65_536;
/// Directory nesting cap for a directory input.
pub const MAX_DIR_DEPTH: usize = 64;
/// Backtracking steps per regex match. Exhaustion means "no match", never a hang.
const MAX_MATCH_STEPS: usize = 2_000_000;
/// Largest quantifier bound the compiler expands.
const MAX_REPEAT: usize = 1_000;
/// Largest compiled program, in instructions.
const MAX_PROGRAM: usize = 20_000;

// ---------------------------------------------------------------- errors

/// Everything that can go wrong while building an index or parsing options.
#[derive(Debug)]
pub enum SearchError {
    Io { path: String, source: io::Error },
    Zip(String),
    InvalidRegex { which: &'static str, pattern: String, message: String },
    InvalidArgs(String),
}

impl fmt::Display for SearchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SearchError::Io { path, source } => write!(f, "{path}: {source}"),
            SearchError::Zip(message) => write!(f, "zip: {message}"),
            SearchError::InvalidRegex {
                which,
                pattern,
                message,
            } => write!(f, "--{which} regex {pattern:?} is invalid: {message}"),
            SearchError::InvalidArgs(message) => f.write_str(message),
        }
    }
}

impl std::error::Error for SearchError {}

impl From<crate::Error> for SearchError {
    fn from(error: crate::Error) -> Self {
        match error {
            crate::Error::Io(source) => SearchError::Io {
                path: String::new(),
                source,
            },
            crate::Error::Zip(message) => SearchError::Zip(message),
            crate::Error::Class { class, message } => {
                SearchError::Zip(format!("{class}: {message}"))
            }
        }
    }
}

// ---------------------------------------------------------------- model

/// A declared field or method in the index.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IndexedMember {
    /// `"field"` or `"method"`.
    pub kind: &'static str,
    pub name: String,
    pub descriptor: String,
    /// Raw `Code` attribute bytes for methods that carry one; empty otherwise.
    pub code: Vec<u8>,
}

/// One class in the index.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IndexedClass {
    pub name: String,
    pub super_name: Option<String>,
    pub interfaces: Vec<String>,
    /// String constants from the constant pool, deduplicated, in first-seen order.
    pub strings: Vec<String>,
    pub members: Vec<IndexedMember>,
}

/// A class that passed every filter, with what matched.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClassMatch {
    pub class: String,
    pub super_name: Option<String>,
    pub interfaces: Vec<String>,
    /// String constants containing at least one requested needle.
    pub strings: Vec<String>,
    /// Members satisfying every member filter.
    pub members: Vec<IndexedMember>,
}

/// Outcome of one search.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchReport {
    pub matches: Vec<ClassMatch>,
    /// Number of classes that passed the filters before `--limit` truncation.
    pub total_matches: usize,
    pub truncated: bool,
    pub classes_indexed: usize,
    pub classes_failed: usize,
    pub warnings: Vec<String>,
}

/// Parsed search filters. Regex fields hold the source text and are compiled in
/// [`SearchIndex::search`]; use [`SearchOptions::validate`] to check them early.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SearchOptions {
    pub needles: Vec<String>,
    pub class_pattern: Option<String>,
    pub member: Option<String>,
    pub descriptor: Option<String>,
    pub method_body_pattern: Option<String>,
    pub limit: usize,
}

impl SearchOptions {
    pub fn new() -> Self {
        Self {
            limit: MAX_RESULTS,
            ..Self::default()
        }
    }

    pub fn has_filter(&self) -> bool {
        !self.needles.is_empty()
            || self.class_pattern.is_some()
            || self.member.is_some()
            || self.descriptor.is_some()
            || self.method_body_pattern.is_some()
    }

    pub fn validate(&self) -> Result<(), SearchError> {
        if !self.has_filter() {
            return Err(SearchError::InvalidArgs(
                "search needs at least one of --string, --class, --member, --descriptor, --method-body"
                    .to_string(),
            ));
        }
        if let Some(pattern) = &self.class_pattern {
            Regex::parse(pattern).map_err(|message| SearchError::InvalidRegex {
                which: "class",
                pattern: pattern.clone(),
                message,
            })?;
        }
        if let Some(pattern) = &self.method_body_pattern {
            Regex::parse(pattern).map_err(|message| SearchError::InvalidRegex {
                which: "method-body",
                pattern: pattern.clone(),
                message,
            })?;
        }
        Ok(())
    }
}

/// An index over every well-formed class in a jar or directory.
#[derive(Debug, Clone, Default)]
pub struct SearchIndex {
    pub classes: Vec<IndexedClass>,
    pub warnings: Vec<String>,
    pub classes_failed: usize,
}

impl SearchIndex {
    /// Builds an index from a jar/zip or a `.class` directory tree.
    pub fn load(path: impl AsRef<Path>) -> Result<Self, SearchError> {
        let path = path.as_ref();
        if path.is_dir() {
            Self::load_dir(path)
        } else {
            Self::load_jar(path)
        }
    }

    pub fn load_jar(path: &Path) -> Result<Self, SearchError> {
        let mut archive = ZipArchive::open(path).map_err(|error| match error {
            crate::Error::Io(source) => SearchError::Io {
                path: path.display().to_string(),
                source,
            },
            other => SearchError::Zip(other.to_string()),
        })?;
        let entries = archive.entries().to_vec();
        let mut index = SearchIndex::default();
        for (position, entry) in entries.iter().enumerate() {
            let Some(_label) = entry.class_name() else {
                continue;
            };
            if index.classes.len() >= MAX_INDEX_CLASSES {
                index.warnings.push(format!(
                    "stopped indexing at {MAX_INDEX_CLASSES} classes"
                ));
                break;
            }
            if entry.uncompressed_size > MAX_CLASS_BYTES as u64 {
                index.classes_failed += 1;
                index.warnings.push(format!(
                    "{}: skipped, {} bytes exceeds class limit {MAX_CLASS_BYTES}",
                    entry.name, entry.uncompressed_size
                ));
                continue;
            }
            let data = match archive.read_index(position) {
                Ok(data) => data,
                Err(error) => {
                    index.classes_failed += 1;
                    index
                        .warnings
                        .push(format!("{}: skipped, {error}", entry.name));
                    continue;
                }
            };
            match build_class(&data) {
                Ok(class) => index.classes.push(class),
                Err(message) => {
                    index.classes_failed += 1;
                    index.warnings.push(format!("{}: skipped, {message}", entry.name));
                }
            }
        }
        index.classes.sort_by(|a, b| a.name.cmp(&b.name));
        Ok(index)
    }

    pub fn load_dir(root: &Path) -> Result<Self, SearchError> {
        let mut files = Vec::new();
        collect_class_files(root, 0, &mut files)?;
        files.sort();
        let mut index = SearchIndex::default();
        for file in files {
            if index.classes.len() >= MAX_INDEX_CLASSES {
                index.warnings.push(format!(
                    "stopped indexing at {MAX_INDEX_CLASSES} classes"
                ));
                break;
            }
            let label = file.display().to_string();
            let data = match fs::read(&file) {
                Ok(data) => data,
                Err(error) => {
                    index.classes_failed += 1;
                    index.warnings.push(format!("{label}: skipped, {error}"));
                    continue;
                }
            };
            if data.len() > MAX_CLASS_BYTES {
                index.classes_failed += 1;
                index.warnings.push(format!(
                    "{label}: skipped, {} bytes exceeds class limit {MAX_CLASS_BYTES}",
                    data.len()
                ));
                continue;
            }
            match build_class(&data) {
                Ok(class) => index.classes.push(class),
                Err(message) => {
                    index.classes_failed += 1;
                    index.warnings.push(format!("{label}: skipped, {message}"));
                }
            }
        }
        index.classes.sort_by(|a, b| a.name.cmp(&b.name));
        Ok(index)
    }

    /// Runs the filters against the index in deterministic class-name order.
    pub fn search(&self, options: &SearchOptions) -> Result<SearchReport, SearchError> {
        options.validate()?;
        let class_regex = match &options.class_pattern {
            Some(pattern) => Some(Regex::parse(pattern).map_err(|message| {
                SearchError::InvalidRegex {
                    which: "class",
                    pattern: pattern.clone(),
                    message,
                }
            })?),
            None => None,
        };
        let body_regex = match &options.method_body_pattern {
            Some(pattern) => Some(Regex::parse(pattern).map_err(|message| {
                SearchError::InvalidRegex {
                    which: "method-body",
                    pattern: pattern.clone(),
                    message,
                }
            })?),
            None => None,
        };
        let member_filters = options.member.is_some()
            || options.descriptor.is_some()
            || body_regex.is_some();
        let limit = options.limit.min(MAX_RESULTS_CEILING);

        let mut matches = Vec::new();
        let mut total_matches = 0usize;
        for class in &self.classes {
            if let Some(regex) = &class_regex {
                if !regex.is_match(&class.name) {
                    continue;
                }
            }
            let matched_strings: Vec<String> = if options.needles.is_empty() {
                Vec::new()
            } else {
                class
                    .strings
                    .iter()
                    .filter(|text| options.needles.iter().any(|needle| text.contains(needle)))
                    .take(MAX_STRINGS_PER_CLASS)
                    .cloned()
                    .collect()
            };
            if !options.needles.is_empty() && matched_strings.is_empty() {
                continue;
            }
            let mut matched_members = Vec::new();
            if member_filters {
                for member in &class.members {
                    if let Some(name) = &options.member {
                        if member.name != *name {
                            continue;
                        }
                    }
                    if let Some(descriptor) = &options.descriptor {
                        if !member.descriptor.contains(descriptor) {
                            continue;
                        }
                    }
                    if let Some(regex) = &body_regex {
                        if member.kind != "method" || member.code.is_empty() {
                            continue;
                        }
                        if !regex.is_match(&code_text(&member.code)) {
                            continue;
                        }
                    }
                    matched_members.push(member.clone());
                    if matched_members.len() >= MAX_MEMBERS_PER_CLASS {
                        break;
                    }
                }
                if matched_members.is_empty() {
                    continue;
                }
            }
            total_matches += 1;
            if matches.len() < limit {
                matches.push(ClassMatch {
                    class: class.name.clone(),
                    super_name: class.super_name.clone(),
                    interfaces: class.interfaces.clone(),
                    strings: matched_strings,
                    members: matched_members,
                });
            }
        }
        Ok(SearchReport {
            truncated: total_matches > matches.len(),
            total_matches,
            matches,
            classes_indexed: self.classes.len(),
            classes_failed: self.classes_failed,
            warnings: self.warnings.clone(),
        })
    }
}

fn build_class(bytes: &[u8]) -> Result<IndexedClass, String> {
    let class = ClassFile::parse(bytes).map_err(|error| error.to_string())?;
    let mut strings = Vec::new();
    let mut seen = BTreeSet::new();
    for slot in class.pool.slots() {
        if let Some(CpEntry::String(index)) = slot {
            if let Some(value) = class.pool.utf8(*index) {
                if seen.insert(value.to_string()) {
                    strings.push(value.to_string());
                }
            }
        }
    }
    let mut members = Vec::new();
    for field in &class.fields {
        members.push(IndexedMember {
            kind: "field",
            name: field.name.clone(),
            descriptor: field.descriptor.clone(),
            code: Vec::new(),
        });
    }
    for method in &class.methods {
        let mut code = Vec::new();
        for attr in &method.attributes {
            if class.pool.utf8(attr.name_index) == Some("Code") {
                code = extract_code_bytes(&attr.body).unwrap_or_default();
                break;
            }
        }
        members.push(IndexedMember {
            kind: "method",
            name: method.name.clone(),
            descriptor: method.descriptor.clone(),
            code,
        });
    }
    Ok(IndexedClass {
        name: class.name,
        super_name: class.super_name,
        interfaces: class.interfaces,
        strings,
        members,
    })
}

/// Pulls the raw instruction bytes out of a `Code` attribute body:
/// `max_stack u2, max_locals u2, code_length u4, code[code_length]`.
fn extract_code_bytes(body: &[u8]) -> Option<Vec<u8>> {
    let header = body.get(0..8)?;
    let length = u32::from_be_bytes(header[4..8].try_into().ok()?) as usize;
    let code = body.get(8..8usize.checked_add(length)?)?;
    Some(code.to_vec())
}

fn code_text(bytes: &[u8]) -> String {
    let text = String::from_utf8_lossy(bytes);
    text.chars().take(MAX_METHOD_TEXT_CHARS).collect()
}

fn collect_class_files(
    dir: &Path,
    depth: usize,
    out: &mut Vec<PathBuf>,
) -> Result<(), SearchError> {
    if depth > MAX_DIR_DEPTH {
        return Err(SearchError::InvalidArgs(format!(
            "{}: directory nesting exceeds {MAX_DIR_DEPTH} levels",
            dir.display()
        )));
    }
    let entries = fs::read_dir(dir).map_err(|source| SearchError::Io {
        path: dir.display().to_string(),
        source,
    })?;
    for entry in entries {
        let entry = entry.map_err(|source| SearchError::Io {
            path: dir.display().to_string(),
            source,
        })?;
        let path = entry.path();
        let file_type = entry.file_type().map_err(|source| SearchError::Io {
            path: path.display().to_string(),
            source,
        })?;
        if file_type.is_dir() {
            collect_class_files(&path, depth + 1, out)?;
        } else if path.extension().and_then(|ext| ext.to_str()) == Some("class") {
            let stem = path.file_stem().and_then(|stem| stem.to_str()).unwrap_or("");
            if stem != "module-info" {
                out.push(path);
            }
        }
    }
    Ok(())
}

// ---------------------------------------------------------------- JSON / text rendering

fn json_string(value: &str) -> String {
    format!("\"{}\"", json_escape(value))
}

fn json_opt(value: Option<&str>) -> String {
    match value {
        Some(text) => json_string(text),
        None => "null".to_string(),
    }
}

fn json_string_array<'a>(values: impl IntoIterator<Item = &'a str>) -> String {
    let items: Vec<String> = values.into_iter().map(json_string).collect();
    format!("[{}]", items.join(","))
}

/// Compact JSON for one match object with a fixed key order.
fn match_to_json(item: &ClassMatch) -> String {
    let mut out = String::new();
    out.push('{');
    out.push_str(&format!("\"class\":{},", json_string(&item.class)));
    out.push_str(&format!(
        "\"super\":{},",
        json_opt(item.super_name.as_deref())
    ));
    out.push_str(&format!(
        "\"interfaces\":{},",
        json_string_array(item.interfaces.iter().map(String::as_str))
    ));
    out.push_str(&format!(
        "\"strings\":{},",
        json_string_array(item.strings.iter().map(String::as_str))
    ));
    out.push_str("\"members\":[");
    for (position, member) in item.members.iter().enumerate() {
        if position > 0 {
            out.push(',');
        }
        out.push('{');
        out.push_str(&format!("\"kind\":{},", json_string(member.kind)));
        out.push_str(&format!("\"name\":{},", json_string(&member.name)));
        out.push_str(&format!(
            "\"descriptor\":{}",
            json_string(&member.descriptor)
        ));
        out.push('}');
    }
    out.push_str("]}");
    out
}

/// Renders a report as one JSON object with a fixed key order.
pub fn report_to_json(target: &str, report: &SearchReport) -> String {
    let mut out = String::new();
    out.push('{');
    out.push_str(&format!("\"target\":{},", json_string(target)));
    out.push_str(&format!(
        "\"classes_indexed\":{},",
        report.classes_indexed
    ));
    out.push_str(&format!("\"classes_failed\":{},", report.classes_failed));
    out.push_str(&format!(
        "\"warnings\":{},",
        json_string_array(report.warnings.iter().map(String::as_str))
    ));
    out.push_str(&format!("\"total_matches\":{},", report.total_matches));
    out.push_str(&format!("\"truncated\":{},", report.truncated));
    out.push_str("\"matches\":[");
    for (position, item) in report.matches.iter().enumerate() {
        if position > 0 {
            out.push(',');
        }
        out.push_str(&match_to_json(item));
    }
    out.push_str("]}");
    out
}

/// Human-readable report, one block per matching class.
pub fn report_to_text(report: &SearchReport) -> String {
    let mut out = String::new();
    for item in &report.matches {
        out.push_str(&item.class);
        out.push('\n');
        for text in &item.strings {
            out.push_str(&format!("  string {}\n", json_string(text)));
        }
        for member in &item.members {
            out.push_str(&format!(
                "  {} {} {}\n",
                member.kind, member.name, member.descriptor
            ));
        }
    }
    out
}

// ---------------------------------------------------------------- CLI

const USAGE: &str = "usage: ojbs-decomp search <jar|dir> [--string S]... [--class REGEX] [--member NAME] [--descriptor SUBSTR] [--method-body REGEX] [--limit N] [--json]";

/// Parsed `search` invocation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CliOptions {
    pub target: PathBuf,
    pub search: SearchOptions,
    pub json: bool,
}

/// Parses the arguments that follow `search`.
pub fn parse_cli(raw: &[String]) -> Result<CliOptions, SearchError> {
    let bad = |message: String| SearchError::InvalidArgs(format!("{message}\n{USAGE}"));
    let mut target: Option<PathBuf> = None;
    let mut search = SearchOptions::new();
    let mut json = false;
    let mut index = 0usize;
    while index < raw.len() {
        let arg = raw[index].as_str();
        match arg {
            "--json" => {
                json = true;
                index += 1;
            }
            "--string" | "--class" | "--member" | "--descriptor" | "--method-body" | "--limit" => {
                let value = raw
                    .get(index + 1)
                    .ok_or_else(|| bad(format!("{arg} needs a value")))?;
                match arg {
                    "--string" => search.needles.push(value.clone()),
                    "--class" => search.class_pattern = Some(value.clone()),
                    "--member" => search.member = Some(value.clone()),
                    "--descriptor" => search.descriptor = Some(value.clone()),
                    "--method-body" => search.method_body_pattern = Some(value.clone()),
                    "--limit" => {
                        let parsed: usize = value.parse().map_err(|_| {
                            bad(format!("--limit needs a non-negative number, got {value:?}"))
                        })?;
                        search.limit = parsed.min(MAX_RESULTS_CEILING);
                    }
                    _ => unreachable!(),
                }
                index += 2;
            }
            other if other.starts_with('-') => {
                return Err(bad(format!("unknown search option {other:?}")));
            }
            other => {
                if target.is_some() {
                    return Err(bad(format!("unexpected positional argument {other:?}")));
                }
                target = Some(PathBuf::from(other));
                index += 1;
            }
        }
    }
    let target = target.ok_or_else(|| bad("search needs <jar|dir>".to_string()))?;
    search.validate()?;
    Ok(CliOptions {
        target,
        search,
        json,
    })
}

/// Entry point for `ojbs-decomp search ...`.
pub fn run_cli(raw: &[String]) -> Result<(), String> {
    // `--index` switches to the persisted corpus index ([`crate::index`]); the
    // jar/dir target is not accepted in that mode.
    if raw.iter().any(|arg| arg == "--index") {
        return crate::index::run_search_cli(raw);
    }
    let options = parse_cli(raw).map_err(|error| error.to_string())?;
    let index = SearchIndex::load(&options.target).map_err(|error| error.to_string())?;
    let report = index
        .search(&options.search)
        .map_err(|error| error.to_string())?;
    for warning in &report.warnings {
        eprintln!("warning: {warning}");
    }
    if options.json {
        println!(
            "{}",
            report_to_json(&options.target.display().to_string(), &report)
        );
    } else {
        print!("{}", report_to_text(&report));
        eprintln!(
            "{} match(es) shown of {} ({} classes indexed, {} class(es) skipped{})",
            report.matches.len(),
            report.total_matches,
            report.classes_indexed,
            report.classes_failed,
            if report.truncated { ", truncated" } else { "" }
        );
    }
    Ok(())
}

// ---------------------------------------------------------------- bounded regex subset

/// Bounded regex subset, shared with [`crate::index`] so index queries use the
/// same matcher (and the same step budget) as class searches.
#[derive(Debug, Clone)]
pub(crate) struct Regex {
    prog: Vec<Inst>,
    anchored: bool,
}

#[derive(Debug, Clone)]
enum Inst {
    Char(char),
    Any,
    Class(CharClass),
    Split(usize, usize),
    Jmp(usize),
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
    Group(Box<Ast>),
    Concat(Vec<Ast>),
    Alt(Vec<Ast>),
    Repeat {
        node: Box<Ast>,
        min: usize,
        max: Option<usize>,
        lazy: bool,
    },
}

impl Regex {
    pub(crate) fn parse(text: &str) -> Result<Self, String> {
        if text.chars().count() > MAX_REGEX_CHARS {
            return Err(format!("pattern is longer than {MAX_REGEX_CHARS} chars"));
        }
        let mut parser = Parser::new(text);
        let ast = parser.parse_alt()?;
        if parser.pos != parser.chars.len() {
            return Err(format!(
                "unexpected {:?} at char {}",
                parser.chars[parser.pos], parser.pos
            ));
        }
        let mut prog = Vec::new();
        emit(&ast, &mut prog)?;
        prog.push(Inst::Match);
        let anchored = matches!(prog.first(), Some(Inst::AssertStart));
        Ok(Regex { prog, anchored })
    }

    pub(crate) fn is_match(&self, text: &str) -> bool {
        let chars: Vec<char> = text.chars().collect();
        let mut budget = MAX_MATCH_STEPS;
        for start in 0..=chars.len() {
            if self.anchored && start > 0 {
                break;
            }
            if self.run_at(&chars, start, &mut budget) {
                return true;
            }
            if budget == 0 {
                return false;
            }
        }
        false
    }

    fn run_at(&self, text: &[char], start: usize, budget: &mut usize) -> bool {
        let mut stack: Vec<(usize, usize)> = Vec::new();
        let mut pc = 0usize;
        let mut pos = start;
        loop {
            if *budget == 0 {
                return false;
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
                    stack.push((*second, pos));
                    next = Some((*first, pos));
                }
                Inst::Jmp(target) => next = Some((*target, pos)),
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
                Inst::Match => return true,
            }
            match next {
                Some((next_pc, next_pos)) => {
                    pc = next_pc;
                    pos = next_pos;
                }
                None => match stack.pop() {
                    Some((back_pc, back_pos)) => {
                        pc = back_pc;
                        pos = back_pos;
                    }
                    None => return false,
                },
            }
        }
    }
}

struct Parser {
    chars: Vec<char>,
    pos: usize,
}

impl Parser {
    fn new(text: &str) -> Self {
        Self {
            chars: text.chars().collect(),
            pos: 0,
        }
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
        Ok(if branches.len() == 1 {
            branches.pop().unwrap()
        } else {
            Ast::Alt(branches)
        })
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
            node = Ast::Repeat {
                node: Box::new(node),
                min,
                max,
                lazy,
            };
            if matches!(self.peek(), Some('*') | Some('+') | Some('?')) {
                return Err("double repeat quantifier".to_string());
            }
        }
        Ok(node)
    }

    fn try_braces(&mut self) -> Result<Option<(usize, Option<usize>)>, String> {
        let start = self.pos;
        self.pos += 1;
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
        let c = self
            .bump()
            .ok_or_else(|| "unexpected end of pattern".to_string())?;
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
                    while let Some(c) = self.bump() {
                        if c == '>' {
                            break;
                        }
                        if !(c.is_alphanumeric() || c == '_') {
                            return Err(format!("invalid character {c:?} in group name"));
                        }
                    }
                    let inner = self.parse_alt()?;
                    self.expect(')')?;
                    Ok(inner)
                }
                Some('=') | Some('!') => Err("lookahead is not supported".to_string()),
                Some(flag) => Err(format!("unsupported group flag '(?{flag}'")),
                None => Err("unterminated group".to_string()),
            }
        } else {
            let inner = self.parse_alt()?;
            self.expect(')')?;
            Ok(Ast::Group(Box::new(inner)))
        }
    }

    fn parse_class(&mut self) -> Result<Ast, String> {
        let negated = self.eat('^');
        let mut items = Vec::new();
        let mut first = true;
        loop {
            let c = self
                .bump()
                .ok_or_else(|| "unterminated character class".to_string())?;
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
                    self.pos += 1;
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
        let c = self
            .bump()
            .ok_or_else(|| "trailing backslash in class".to_string())?;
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
        let c = self
            .bump()
            .ok_or_else(|| "trailing backslash".to_string())?;
        Ok(match c {
            'd' => Ast::Class(CharClass {
                negated: false,
                items: vec![ClassItem::Digit(false)],
            }),
            'D' => Ast::Class(CharClass {
                negated: false,
                items: vec![ClassItem::Digit(true)],
            }),
            'w' => Ast::Class(CharClass {
                negated: false,
                items: vec![ClassItem::Word(false)],
            }),
            'W' => Ast::Class(CharClass {
                negated: false,
                items: vec![ClassItem::Word(true)],
            }),
            's' => Ast::Class(CharClass {
                negated: false,
                items: vec![ClassItem::Space(false)],
            }),
            'S' => Ast::Class(CharClass {
                negated: false,
                items: vec![ClassItem::Space(true)],
            }),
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
        Ast::Group(inner) => emit(inner, prog)?,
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
        Ast::Repeat {
            node,
            min,
            max,
            lazy,
        } => {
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
            prog[loop_start] = if lazy {
                Inst::Split(out, body)
            } else {
                Inst::Split(body, out)
            };
        }
        Some(max) => {
            for _ in min..max {
                let split = prog.len();
                prog.push(Inst::Split(0, 0));
                let body = prog.len();
                emit(node, prog)?;
                let out = prog.len();
                prog[split] = if lazy {
                    Inst::Split(out, body)
                } else {
                    Inst::Split(body, out)
                };
            }
        }
    }
    Ok(())
}

// ---------------------------------------------------------------- tests

#[cfg(test)]
mod tests {
    use super::*;
    use crate::classfile::{ACC_ABSTRACT, ACC_INTERFACE, ACC_PUBLIC};
    use std::sync::atomic::{AtomicUsize, Ordering};

    static TEMP_COUNTER: AtomicUsize = AtomicUsize::new(0);

    struct TestClass {
        pool: Vec<Vec<u8>>,
        fields: Vec<(u16, u16)>,
        methods: Vec<(u16, u16, Option<Vec<u8>>)>,
    }

    impl TestClass {
        fn new() -> Self {
            Self {
                pool: Vec::new(),
                fields: Vec::new(),
                methods: Vec::new(),
            }
        }

        fn entry(&mut self, bytes: Vec<u8>) -> u16 {
            assert!(self.pool.len() < u16::MAX as usize - 16);
            self.pool.push(bytes);
            self.pool.len() as u16
        }

        fn utf8(&mut self, text: &str) -> u16 {
            let mut entry = vec![1u8];
            entry.extend_from_slice(&(text.len() as u16).to_be_bytes());
            entry.extend_from_slice(text.as_bytes());
            self.entry(entry)
        }

        fn class(&mut self, internal: &str) -> u16 {
            let name = self.utf8(internal);
            let mut entry = vec![7u8];
            entry.extend_from_slice(&name.to_be_bytes());
            self.entry(entry)
        }

        fn string_constant(&mut self, text: &str) -> u16 {
            let utf8 = self.utf8(text);
            let mut entry = vec![8u8];
            entry.extend_from_slice(&utf8.to_be_bytes());
            self.entry(entry)
        }

        fn field(&mut self, name: &str, descriptor: &str) {
            let name = self.utf8(name);
            let descriptor = self.utf8(descriptor);
            self.fields.push((name, descriptor));
        }

        fn method(&mut self, name: &str, descriptor: &str, code: Option<&[u8]>) {
            let name = self.utf8(name);
            let descriptor = self.utf8(descriptor);
            let attr = code.map(|code| {
                let attr_name = self.utf8("Code");
                let mut body = attr_name.to_be_bytes().to_vec();
                body.extend_from_slice(&1u16.to_be_bytes()); // max_stack
                body.extend_from_slice(&1u16.to_be_bytes()); // max_locals
                body.extend_from_slice(&(code.len() as u32).to_be_bytes());
                body.extend_from_slice(code);
                body.extend_from_slice(&0u16.to_be_bytes()); // exception table
                body.extend_from_slice(&0u16.to_be_bytes()); // nested attributes
                body
            });
            self.methods.push((name, descriptor, attr));
        }

        fn build(
            mut self,
            access: u16,
            internal_name: &str,
            super_internal: Option<&str>,
            interfaces: &[&str],
        ) -> Vec<u8> {
            let this = self.class(internal_name);
            let super_index = super_internal.map(|name| self.class(name)).unwrap_or(0);
            let interface_indices: Vec<u16> =
                interfaces.iter().map(|name| self.class(name)).collect();

            let mut out = Vec::new();
            out.extend_from_slice(&0xCAFE_BABEu32.to_be_bytes());
            out.extend_from_slice(&0u16.to_be_bytes());
            out.extend_from_slice(&52u16.to_be_bytes());
            out.extend_from_slice(&((self.pool.len() + 1) as u16).to_be_bytes());
            for entry in &self.pool {
                out.extend_from_slice(entry);
            }
            out.extend_from_slice(&access.to_be_bytes());
            out.extend_from_slice(&this.to_be_bytes());
            out.extend_from_slice(&super_index.to_be_bytes());
            out.extend_from_slice(&(interface_indices.len() as u16).to_be_bytes());
            for index in &interface_indices {
                out.extend_from_slice(&index.to_be_bytes());
            }
            out.extend_from_slice(&(self.fields.len() as u16).to_be_bytes());
            for (name, descriptor) in &self.fields {
                out.extend_from_slice(&ACC_PUBLIC.to_be_bytes());
                out.extend_from_slice(&name.to_be_bytes());
                out.extend_from_slice(&descriptor.to_be_bytes());
                out.extend_from_slice(&0u16.to_be_bytes());
            }
            out.extend_from_slice(&(self.methods.len() as u16).to_be_bytes());
            for (name, descriptor, attr) in &self.methods {
                out.extend_from_slice(&ACC_PUBLIC.to_be_bytes());
                out.extend_from_slice(&name.to_be_bytes());
                out.extend_from_slice(&descriptor.to_be_bytes());
                match attr {
                    Some(body) => {
                        // body is prefixed with the 2-byte attribute name index.
                        out.extend_from_slice(&1u16.to_be_bytes());
                        let attr_name = u16::from_be_bytes([body[0], body[1]]);
                        let attr_body = &body[2..];
                        out.extend_from_slice(&attr_name.to_be_bytes());
                        out.extend_from_slice(&(attr_body.len() as u32).to_be_bytes());
                        out.extend_from_slice(attr_body);
                    }
                    None => out.extend_from_slice(&0u16.to_be_bytes()),
                }
            }
            out.extend_from_slice(&0u16.to_be_bytes());
            out
        }
    }

    fn stored_zip(files: &[(&str, Vec<u8>)]) -> Vec<u8> {
        let mut out = Vec::new();
        let mut central = Vec::new();
        for (name, data) in files {
            let offset = out.len() as u32;
            let crc = crc32fast::hash(data);
            let name_bytes = name.as_bytes();
            out.extend_from_slice(&0x0403_4b50u32.to_le_bytes());
            out.extend_from_slice(&20u16.to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes());
            out.extend_from_slice(&crc.to_le_bytes());
            out.extend_from_slice(&(data.len() as u32).to_le_bytes());
            out.extend_from_slice(&(data.len() as u32).to_le_bytes());
            out.extend_from_slice(&(name_bytes.len() as u16).to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes());
            out.extend_from_slice(name_bytes);
            out.extend_from_slice(data);

            central.extend_from_slice(&0x0201_4b50u32.to_le_bytes());
            central.extend_from_slice(&20u16.to_le_bytes());
            central.extend_from_slice(&20u16.to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes());
            central.extend_from_slice(&crc.to_le_bytes());
            central.extend_from_slice(&(data.len() as u32).to_le_bytes());
            central.extend_from_slice(&(data.len() as u32).to_le_bytes());
            central.extend_from_slice(&(name_bytes.len() as u16).to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes()); // extra
            central.extend_from_slice(&0u16.to_le_bytes()); // comment
            central.extend_from_slice(&0u16.to_le_bytes()); // disk start
            central.extend_from_slice(&0u16.to_le_bytes()); // internal attrs
            central.extend_from_slice(&0u32.to_le_bytes()); // external attrs
            central.extend_from_slice(&offset.to_le_bytes());
            central.extend_from_slice(name_bytes);
        }
        let central_offset = out.len() as u32;
        let central_size = central.len() as u32;
        out.extend_from_slice(&central);
        out.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&(files.len() as u16).to_le_bytes());
        out.extend_from_slice(&(files.len() as u16).to_le_bytes());
        out.extend_from_slice(&central_size.to_le_bytes());
        out.extend_from_slice(&central_offset.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        let _ = TEMP_COUNTER;
        out
    }

    fn write_temp_jar(files: &[(&str, Vec<u8>)]) -> PathBuf {
        let path = std::env::temp_dir().join(format!(
            "ojbs-search-{}-{}.jar",
            std::process::id(),
            TEMP_COUNTER.fetch_add(1, Ordering::SeqCst)
        ));
        fs::write(&path, stored_zip(files)).expect("write temp jar");
        path
    }

    fn fixture_classes() -> Vec<(&'static str, Vec<u8>)> {
        let mut alpha = TestClass::new();
        alpha.string_constant("login success");
        alpha.string_constant("shared-token");
        alpha.field("token", "Ljava/lang/String;");
        // The bytes 0x41 0x57 0x54 spell "AWT" and are valid 1-byte opcodes
        // (lstore_2, pop, bastore), so the raw Code window contains "AWT".
        alpha.method("login", "()V", Some(&[0x41, 0x57, 0x54, 0xb1]));
        let alpha = alpha.build(ACC_PUBLIC, "app/Alpha", Some("java/lang/Object"), &[]);

        let mut base = TestClass::new();
        base.method("ping", "()V", Some(&[0xb1]));
        let base = base.build(ACC_PUBLIC, "app/Base", Some("java/lang/Object"), &[]);

        let iface = TestClass::new().build(
            ACC_PUBLIC | ACC_INTERFACE | ACC_ABSTRACT,
            "app/Iface",
            Some("java/lang/Object"),
            &[],
        );

        let mut beta = TestClass::new();
        beta.string_constant("shared-token");
        beta.string_constant("logout");
        beta.method("logout", "()V", Some(&[0xb1]));
        let beta = beta.build(ACC_PUBLIC, "app/Beta", Some("app/Base"), &["app/Iface"]);

        let mut gamma = TestClass::new();
        gamma.string_constant("other");
        gamma.field("count", "I");
        gamma.method("run", "(I)Ljava/lang/String;", Some(&[0xb1]));
        let gamma = gamma.build(ACC_PUBLIC, "app/Gamma", Some("java/lang/Object"), &[]);

        vec![
            ("app/Alpha.class", alpha),
            ("app/Base.class", base),
            ("app/Iface.class", iface),
            ("app/Beta.class", beta),
            ("app/Gamma.class", gamma),
            ("bad/Broken.class", vec![0xCA, 0xFE, 0xBA, 0xBE, 0, 0, 0, 52]),
        ]
    }

    fn fixture_index() -> (PathBuf, SearchIndex) {
        let classes = fixture_classes();
        let path = write_temp_jar(&classes);
        let index = SearchIndex::load(&path).expect("load jar");
        (path, index)
    }

    fn names(report: &SearchReport) -> Vec<&str> {
        report.matches.iter().map(|item| item.class.as_str()).collect()
    }

    #[test]
    fn malformed_class_is_skipped_with_a_warning() {
        let (path, index) = fixture_index();
        let _ = fs::remove_file(&path);
        assert_eq!(index.classes.len(), 5);
        assert_eq!(index.classes_failed, 1);
        let warning = index
            .warnings
            .iter()
            .find(|line| line.contains("bad/Broken.class"))
            .expect("warning names the bad class");
        assert!(warning.contains("skipped"));
    }

    #[test]
    fn multi_needle_is_or_within_string_and_filters_are_and_across_flags() {
        let (path, index) = fixture_index();
        let _ = fs::remove_file(&path);

        let mut options = SearchOptions::new();
        options.needles = vec!["login".to_string(), "logout".to_string()];
        let report = index.search(&options).expect("search");
        assert_eq!(names(&report), vec!["app.Alpha", "app.Beta"]);
        assert_eq!(
            report.matches[0].strings,
            vec!["login success".to_string()]
        );

        let mut both = SearchOptions::new();
        both.needles = vec!["shared-token".to_string()];
        both.member = Some("login".to_string());
        let report = index.search(&both).expect("search");
        assert_eq!(names(&report), vec!["app.Alpha"]);

        let mut none = SearchOptions::new();
        none.needles = vec!["shared-token".to_string(), "logout".to_string()];
        none.member = Some("run".to_string());
        let report = index.search(&none).expect("search");
        assert!(report.matches.is_empty());
        assert_eq!(report.total_matches, 0);
    }

    #[test]
    fn class_regex_matches_source_names() {
        let (path, index) = fixture_index();
        let _ = fs::remove_file(&path);
        let mut options = SearchOptions::new();
        options.class_pattern = Some(r"^app\.(Alpha|Gamma)$".to_string());
        let report = index.search(&options).expect("search");
        assert_eq!(names(&report), vec!["app.Alpha", "app.Gamma"]);
    }

    #[test]
    fn member_and_descriptor_filters_apply_to_the_same_member() {
        let (path, index) = fixture_index();
        let _ = fs::remove_file(&path);

        let mut by_member = SearchOptions::new();
        by_member.member = Some("run".to_string());
        let report = index.search(&by_member).expect("search");
        assert_eq!(names(&report), vec!["app.Gamma"]);
        assert_eq!(report.matches[0].members.len(), 1);
        assert_eq!(report.matches[0].members[0].kind, "method");
        assert_eq!(report.matches[0].members[0].descriptor, "(I)Ljava/lang/String;");

        let mut by_descriptor = SearchOptions::new();
        by_descriptor.descriptor = Some("Ljava/lang/String;".to_string());
        let report = index.search(&by_descriptor).expect("search");
        assert_eq!(names(&report), vec!["app.Alpha", "app.Gamma"]);
        assert_eq!(report.matches[0].members[0].kind, "field");

        let mut same_member = SearchOptions::new();
        same_member.member = Some("count".to_string());
        same_member.descriptor = Some("Ljava/lang/String;".to_string());
        let report = index.search(&same_member).expect("search");
        assert!(report.matches.is_empty());
    }

    #[test]
    fn method_body_regex_reads_raw_code_bytes_as_text() {
        let (path, index) = fixture_index();
        let _ = fs::remove_file(&path);
        let mut options = SearchOptions::new();
        options.method_body_pattern = Some("AWT".to_string());
        let report = index.search(&options).expect("search");
        assert_eq!(names(&report), vec!["app.Alpha"]);
        assert_eq!(report.matches[0].members[0].name, "login");
    }

    #[test]
    fn limit_truncates_and_reports_total() {
        let (path, index) = fixture_index();
        let _ = fs::remove_file(&path);
        let mut options = SearchOptions::new();
        options.needles = vec!["shared-token".to_string()];
        options.limit = 1;
        let report = index.search(&options).expect("search");
        assert_eq!(names(&report), vec!["app.Alpha"]);
        assert_eq!(report.total_matches, 2);
        assert!(report.truncated);

        let cli = parse_cli(&[
            "x.jar",
            "--string",
            "a",
            "--string",
            "b",
            "--limit",
            "999999",
            "--json",
        ]
        .map(str::to_string)
        .to_vec())
        .expect("parse cli");
        assert_eq!(cli.search.needles, vec!["a", "b"]);
        assert_eq!(cli.search.limit, MAX_RESULTS_CEILING);
        assert!(cli.json);
    }

    #[test]
    fn json_shape_carries_class_strings_members_and_counts() {
        let (path, index) = fixture_index();
        let _ = fs::remove_file(&path);
        let mut options = SearchOptions::new();
        options.needles = vec!["shared-token".to_string()];
        let report = index.search(&options).expect("search");
        let json = report_to_json(path.display().to_string().as_str(), &report);
        assert!(json.starts_with("{\"target\":\""));
        assert!(json.contains("\"classes_indexed\":5"));
        assert!(json.contains("\"classes_failed\":1"));
        assert!(json.contains("\"warnings\":["));
        assert!(json.contains("\"total_matches\":2"));
        assert!(json.contains("\"truncated\":false"));
        assert!(json.contains("\"matches\":[{"));
        assert!(json.contains("\"class\":\"app.Alpha\""));
        assert!(json.contains("\"strings\":[\"shared-token\"]"));
        assert!(json.contains("\"super\":\"app.Base\""));
        assert!(json.contains("\"interfaces\":[\"app.Iface\"]"));
        assert!(json.contains("\"members\":[]"));
    }

    #[test]
    fn directory_input_indexes_and_skips_bad_classes() {
        let root = std::env::temp_dir().join(format!(
            "ojbs-search-dir-{}-{}",
            std::process::id(),
            TEMP_COUNTER.fetch_add(1, Ordering::SeqCst)
        ));
        let package = root.join("app");
        fs::create_dir_all(&package).expect("mkdir");
        for (name, bytes) in fixture_classes() {
            let path = if let Some(stripped) = name.strip_prefix("app/") {
                package.join(stripped)
            } else {
                root.join(name)
            };
            if let Some(parent) = path.parent() {
                fs::create_dir_all(parent).expect("mkdir parent");
            }
            fs::write(path, bytes).expect("write class");
        }
        let index = SearchIndex::load(&root).expect("load dir");
        let _ = fs::remove_dir_all(&root);
        assert_eq!(index.classes.len(), 5);
        assert_eq!(index.classes_failed, 1);
        let mut options = SearchOptions::new();
        options.member = Some("run".to_string());
        let report = index.search(&options).expect("search");
        assert_eq!(names(&report), vec!["app.Gamma"]);
    }

    #[test]
    fn invalid_regex_and_empty_filters_fail_closed() {
        let mut options = SearchOptions::new();
        assert!(index_never_used(&options).is_err());
        options.class_pattern = Some("(unclosed".to_string());
        assert!(index_never_used(&options).is_err());
        options.class_pattern = Some("ok".to_string());
        assert!(index_never_used(&options).is_ok());

        let cli = parse_cli(&["x.jar", "--bogus"].map(str::to_string).to_vec());
        assert!(cli.is_err());
        let cli = parse_cli(&["x.jar"].map(str::to_string).to_vec());
        assert!(cli.is_err());
        let cli = parse_cli(&["x.jar", "--limit", "-4"].map(str::to_string).to_vec());
        assert!(cli.is_err());
    }

    fn index_never_used(options: &SearchOptions) -> Result<(), SearchError> {
        SearchIndex::default().search(options).map(|_| ())
    }
}
