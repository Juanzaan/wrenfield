//! Persistent corpus index over a decompiled Java source tree.
//!
//! ```text
//! ojbs-decomp index  [<src-dir>] [--out FILE] [--rebuild]
//! ojbs-decomp search --index FILE (--string S|--class REGEX|--member NAME|--ref CLASS)...
//!                    [--json] [--limit N]
//! ```
//!
//! `index` walks a source tree (default `%TEMP%\lunar-full-src`), parses every
//! `.java` file into a [`ClassEntry`] - source path, package, declared name,
//! superclass and interfaces, quoted string constants, member declarations with
//! rough JVM descriptors, and references to other class simple names - and
//! persists the result to a bounded binary file (default `%TEMP%\lunar-index.bin`).
//!
//! The file starts with a magic and a format version. Per-file mtime and size
//! stamps make the next run incremental: unchanged files are reused, changed and
//! new files are reparsed, deleted files are dropped. `--rebuild` ignores the old
//! file. A malformed, truncated or version-mismatched index fails closed - it is
//! never half-read.
//!
//! `search --index` queries the persisted corpus instead of a jar. Filters are
//! AND-combined and at least one is required. String needles are OR-combined
//! within `--string`; `--class` is the crate's bounded regex (the one from
//! [`crate::search`]) matched against the qualified name; `--member` is an exact
//! member name; `--ref` is a simple class name, and a qualified name is reduced
//! to its last segment.
//!
//! Everything is bounded: classes per index, strings/members/refs per class,
//! source line length, source file size and the serialized index size. Files
//! that cannot be read (or exceed the size cap) are skipped with a warning and
//! never abort the walk.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::emit::json_escape;
use crate::search::{Regex, MAX_DIR_DEPTH, MAX_INDEX_CLASSES, MAX_RESULTS, MAX_RESULTS_CEILING};

// ---------------------------------------------------------------- limits

/// Magic at the head of every index file.
pub const INDEX_MAGIC: &[u8; 8] = b"OJBSIDX\0";
/// Format version; bump on any layout or parser change so old files rebuild cleanly.
pub const INDEX_VERSION: u32 = 1;
/// Most string constants kept per class.
pub const MAX_STRINGS_PER_CLASS: usize = 512;
/// Most member declarations kept per class.
pub const MAX_MEMBERS_PER_CLASS: usize = 1_024;
/// Most referenced class simple names kept per class.
pub const MAX_REFS_PER_CLASS: usize = 512;
/// Longest source line kept while scanning.
pub const MAX_LINE_CHARS: usize = 4_096;
/// Largest source file read into the indexer.
pub const MAX_FILE_BYTES: u64 = 8 * 1024 * 1024;
/// Largest serialized index accepted or written.
pub const MAX_INDEX_BYTES: u64 = 1 << 30;
/// Longest single text value (path, package, name, descriptor, string) stored.
pub const MAX_TEXT_BYTES: usize = 16 * 1024;

/// Build-time bounds. [`Limits::default`] is what the CLI uses; tests shrink
/// individual fields to exercise the caps without giant fixtures.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    pub max_classes: usize,
    pub max_strings_per_class: usize,
    pub max_members_per_class: usize,
    pub max_refs_per_class: usize,
    pub max_line_chars: usize,
    pub max_file_bytes: u64,
    pub max_dir_depth: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            max_classes: MAX_INDEX_CLASSES,
            max_strings_per_class: MAX_STRINGS_PER_CLASS,
            max_members_per_class: MAX_MEMBERS_PER_CLASS,
            max_refs_per_class: MAX_REFS_PER_CLASS,
            max_line_chars: MAX_LINE_CHARS,
            max_file_bytes: MAX_FILE_BYTES,
            max_dir_depth: MAX_DIR_DEPTH,
        }
    }
}

// ---------------------------------------------------------------- errors

/// Everything that can go wrong while building, reading or querying an index.
#[derive(Debug)]
pub enum IndexError {
    Io { path: String, source: io::Error },
    Format(String),
    InvalidArgs(String),
    TooLarge { path: String, size: u64, limit: u64 },
}

impl fmt::Display for IndexError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            IndexError::Io { path, source } => write!(f, "{path}: {source}"),
            IndexError::Format(message) => write!(f, "index: {message}"),
            IndexError::InvalidArgs(message) => f.write_str(message),
            IndexError::TooLarge { path, size, limit } => {
                write!(f, "{path}: {size} bytes exceeds the {limit}-byte limit")
            }
        }
    }
}

impl std::error::Error for IndexError {}

fn io_error(path: &Path) -> impl FnOnce(io::Error) -> IndexError + '_ {
    move |source| IndexError::Io {
        path: path.display().to_string(),
        source,
    }
}

// ---------------------------------------------------------------- model

/// Whether a member came from a field or a method declaration.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MemberKind {
    Field,
    Method,
}

impl MemberKind {
    pub fn as_str(self) -> &'static str {
        match self {
            MemberKind::Field => "field",
            MemberKind::Method => "method",
        }
    }

    fn from_u8(value: u8) -> Option<Self> {
        match value {
            0 => Some(MemberKind::Field),
            1 => Some(MemberKind::Method),
            _ => None,
        }
    }
}

/// One declared field or method with a rough JVM descriptor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MemberEntry {
    pub kind: MemberKind,
    pub name: String,
    pub descriptor: String,
}

/// One indexed source class.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClassEntry {
    /// Source file, relative to the indexed root, `/`-separated.
    pub path: String,
    pub package: String,
    pub name: String,
    pub super_name: Option<String>,
    pub interfaces: Vec<String>,
    /// Quoted string literals, deduplicated, in first-seen order.
    pub strings: Vec<String>,
    pub members: Vec<MemberEntry>,
    /// Capitalized identifiers seen in code (comments and strings removed).
    pub refs: Vec<String>,
}

impl ClassEntry {
    /// `package.Name`, or just `Name` in the default package.
    pub fn qualified_name(&self) -> String {
        if self.package.is_empty() {
            self.name.clone()
        } else {
            format!("{}.{}", self.package, self.name)
        }
    }
}

/// mtime + size for one source file; the incremental rebuild key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileStamp {
    pub path: String,
    pub mtime_secs: i64,
    pub mtime_nanos: u32,
    pub size: u64,
}

/// The persisted corpus.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CorpusIndex {
    /// Root directory the index was built from, as given on the command line.
    pub root: String,
    /// Unix seconds when the index was written.
    pub built_at: u64,
    /// One stamp per indexed source file.
    pub files: Vec<FileStamp>,
    /// One entry per indexed source file, sorted by qualified name.
    pub classes: Vec<ClassEntry>,
}

/// What one `index` run did.
#[derive(Debug, Clone, Default)]
pub struct BuildReport {
    pub files_seen: usize,
    pub files_reused: usize,
    pub files_rebuilt: usize,
    pub files_removed: usize,
    pub skipped: usize,
    pub classes: usize,
    pub bytes_written: u64,
    pub up_to_date: bool,
    pub warnings: Vec<String>,
}

// ---------------------------------------------------------------- serialization

struct Writer {
    out: Vec<u8>,
}

impl Writer {
    fn new() -> Self {
        Self { out: Vec::new() }
    }

    fn u8(&mut self, value: u8) {
        self.out.push(value);
    }

    fn u32(&mut self, value: u32) {
        self.out.extend_from_slice(&value.to_le_bytes());
    }

    fn u64(&mut self, value: u64) {
        self.out.extend_from_slice(&value.to_le_bytes());
    }

    fn i64(&mut self, value: i64) {
        self.u64(value as u64);
    }

    fn count(&mut self, value: usize) -> Result<(), IndexError> {
        let value = u32::try_from(value)
            .map_err(|_| IndexError::Format("index holds more than u32::MAX items".to_string()))?;
        self.u32(value);
        Ok(())
    }

    fn text(&mut self, value: &str) -> Result<(), IndexError> {
        if value.len() > MAX_TEXT_BYTES {
            return Err(IndexError::Format(format!(
                "text of {} bytes exceeds the {MAX_TEXT_BYTES}-byte index text limit",
                value.len()
            )));
        }
        self.u32(value.len() as u32);
        self.out.extend_from_slice(value.as_bytes());
        Ok(())
    }

    fn opt_text(&mut self, value: Option<&str>) -> Result<(), IndexError> {
        match value {
            Some(text) => {
                self.u8(1);
                self.text(text)
            }
            None => {
                self.u8(0);
                Ok(())
            }
        }
    }

    fn texts(&mut self, values: &[String]) -> Result<(), IndexError> {
        self.count(values.len())?;
        for value in values {
            self.text(value)?;
        }
        Ok(())
    }
}

struct Reader<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self { data, pos: 0 }
    }

    fn take(&mut self, len: usize) -> Result<&'a [u8], IndexError> {
        let end = self
            .pos
            .checked_add(len)
            .ok_or_else(|| IndexError::Format("index length overflows".to_string()))?;
        let slice = self.data.get(self.pos..end).ok_or_else(|| {
            IndexError::Format(format!("truncated index at byte {}", self.pos))
        })?;
        self.pos = end;
        Ok(slice)
    }

    fn u8(&mut self) -> Result<u8, IndexError> {
        Ok(self.take(1)?[0])
    }

    fn u32(&mut self) -> Result<u32, IndexError> {
        let bytes = self.take(4)?;
        Ok(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
    }

    fn u64(&mut self) -> Result<u64, IndexError> {
        let bytes = self.take(8)?;
        let mut array = [0u8; 8];
        array.copy_from_slice(bytes);
        Ok(u64::from_le_bytes(array))
    }

    fn i64(&mut self) -> Result<i64, IndexError> {
        Ok(self.u64()? as i64)
    }

    fn count(&mut self, limit: usize, what: &str) -> Result<usize, IndexError> {
        let value = self.u32()? as usize;
        if value > limit {
            return Err(IndexError::Format(format!(
                "{what} count {value} exceeds the {limit} limit"
            )));
        }
        Ok(value)
    }

    fn text(&mut self) -> Result<String, IndexError> {
        let len = self.u32()? as usize;
        if len > MAX_TEXT_BYTES {
            return Err(IndexError::Format(format!(
                "text length {len} exceeds the {MAX_TEXT_BYTES}-byte index text limit"
            )));
        }
        let bytes = self.take(len)?;
        std::str::from_utf8(bytes)
            .map(str::to_string)
            .map_err(|error| IndexError::Format(format!("index text is not UTF-8: {error}")))
    }

    fn opt_text(&mut self) -> Result<Option<String>, IndexError> {
        match self.u8()? {
            0 => Ok(None),
            1 => Ok(Some(self.text()?)),
            other => Err(IndexError::Format(format!(
                "invalid optional-text tag {other}"
            ))),
        }
    }

    fn texts(&mut self, limit: usize, what: &str) -> Result<Vec<String>, IndexError> {
        let count = self.count(limit, what)?;
        let mut values = Vec::with_capacity(count.min(1_024));
        for _ in 0..count {
            values.push(self.text()?);
        }
        Ok(values)
    }
}

impl CorpusIndex {
    /// Serializes to the bounded binary format. Deterministic for a given index.
    pub fn to_bytes(&self) -> Result<Vec<u8>, IndexError> {
        let mut writer = Writer::new();
        writer.out.extend_from_slice(INDEX_MAGIC);
        writer.u32(INDEX_VERSION);
        writer.u64(self.built_at);
        writer.text(&self.root)?;
        writer.count(self.files.len())?;
        for file in &self.files {
            writer.text(&file.path)?;
            writer.i64(file.mtime_secs);
            writer.u32(file.mtime_nanos);
            writer.u64(file.size);
        }
        writer.count(self.classes.len())?;
        for class in &self.classes {
            writer.text(&class.path)?;
            writer.text(&class.package)?;
            writer.text(&class.name)?;
            writer.opt_text(class.super_name.as_deref())?;
            writer.texts(&class.interfaces)?;
            writer.texts(&class.strings)?;
            writer.count(class.members.len())?;
            for member in &class.members {
                writer.u8(match member.kind {
                    MemberKind::Field => 0,
                    MemberKind::Method => 1,
                });
                writer.text(&member.name)?;
                writer.text(&member.descriptor)?;
            }
            writer.texts(&class.refs)?;
        }
        if writer.out.len() as u64 > MAX_INDEX_BYTES {
            return Err(IndexError::TooLarge {
                path: "<index>".to_string(),
                size: writer.out.len() as u64,
                limit: MAX_INDEX_BYTES,
            });
        }
        Ok(writer.out)
    }

    /// Parses the binary format, failing closed on anything malformed: bad
    /// magic, unknown version, truncated data, counts over their caps, invalid
    /// UTF-8 or trailing bytes.
    pub fn from_bytes(data: &[u8]) -> Result<Self, IndexError> {
        if data.len() as u64 > MAX_INDEX_BYTES {
            return Err(IndexError::TooLarge {
                path: "<index>".to_string(),
                size: data.len() as u64,
                limit: MAX_INDEX_BYTES,
            });
        }
        let mut reader = Reader::new(data);
        let magic = reader.take(INDEX_MAGIC.len())?;
        if magic != INDEX_MAGIC {
            return Err(IndexError::Format(
                "not an ojbs-decomp index (bad magic)".to_string(),
            ));
        }
        let version = reader.u32()?;
        if version != INDEX_VERSION {
            return Err(IndexError::Format(format!(
                "version {version} is not supported (expected {INDEX_VERSION}); rebuild it"
            )));
        }
        let built_at = reader.u64()?;
        let root = reader.text()?;
        let file_count = reader.count(MAX_INDEX_CLASSES, "file")?;
        let mut files = Vec::with_capacity(file_count.min(1_024));
        for _ in 0..file_count {
            let path = reader.text()?;
            let mtime_secs = reader.i64()?;
            let mtime_nanos = reader.u32()?;
            let size = reader.u64()?;
            files.push(FileStamp {
                path,
                mtime_secs,
                mtime_nanos,
                size,
            });
        }
        let class_count = reader.count(MAX_INDEX_CLASSES, "class")?;
        let mut classes = Vec::with_capacity(class_count.min(1_024));
        for _ in 0..class_count {
            let path = reader.text()?;
            let package = reader.text()?;
            let name = reader.text()?;
            let super_name = reader.opt_text()?;
            let interfaces = reader.texts(MAX_REFS_PER_CLASS, "interface")?;
            let strings = reader.texts(MAX_STRINGS_PER_CLASS, "string")?;
            let member_count = reader.count(MAX_MEMBERS_PER_CLASS, "member")?;
            let mut members = Vec::with_capacity(member_count.min(1_024));
            for _ in 0..member_count {
                let tag = reader.u8()?;
                let kind = MemberKind::from_u8(tag).ok_or_else(|| {
                    IndexError::Format(format!("invalid member kind tag {tag}"))
                })?;
                let name = reader.text()?;
                let descriptor = reader.text()?;
                members.push(MemberEntry {
                    kind,
                    name,
                    descriptor,
                });
            }
            let refs = reader.texts(MAX_REFS_PER_CLASS, "reference")?;
            classes.push(ClassEntry {
                path,
                package,
                name,
                super_name,
                interfaces,
                strings,
                members,
                refs,
            });
        }
        if reader.pos != data.len() {
            return Err(IndexError::Format(format!(
                "trailing bytes after index ({} of {})",
                reader.pos,
                data.len()
            )));
        }
        Ok(Self {
            root,
            built_at,
            files,
            classes,
        })
    }

    /// Writes the index, returning the number of bytes written.
    pub fn save(&self, path: &Path) -> Result<u64, IndexError> {
        let bytes = self.to_bytes()?;
        fs::write(path, &bytes).map_err(io_error(path))?;
        Ok(bytes.len() as u64)
    }

    /// Reads and validates an index from disk.
    pub fn load(path: &Path) -> Result<Self, IndexError> {
        let meta = fs::metadata(path).map_err(io_error(path))?;
        if meta.len() > MAX_INDEX_BYTES {
            return Err(IndexError::TooLarge {
                path: path.display().to_string(),
                size: meta.len(),
                limit: MAX_INDEX_BYTES,
            });
        }
        let data = fs::read(path).map_err(io_error(path))?;
        Self::from_bytes(&data)
    }
}

// ---------------------------------------------------------------- building

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0)
}

fn system_time_parts(time: SystemTime) -> (i64, u32) {
    match time.duration_since(UNIX_EPOCH) {
        Ok(duration) => (duration.as_secs() as i64, duration.subsec_nanos()),
        // Pre-epoch timestamps do not occur in practice; a stable zero keeps
        // the incremental comparison deterministic instead of panicking.
        Err(_) => (0, 0),
    }
}

fn relative_path(root: &Path, path: &Path) -> String {
    let relative = path.strip_prefix(root).unwrap_or(path);
    relative
        .components()
        .map(|component| component.as_os_str().to_string_lossy())
        .collect::<Vec<_>>()
        .join("/")
}

fn collect_sources(
    root: &Path,
    limits: &Limits,
    warnings: &mut Vec<String>,
) -> Result<Vec<PathBuf>, IndexError> {
    let mut files = Vec::new();
    walk_sources(root, 0, limits, warnings, &mut files)?;
    files.sort();
    Ok(files)
}

fn walk_sources(
    dir: &Path,
    depth: usize,
    limits: &Limits,
    warnings: &mut Vec<String>,
    files: &mut Vec<PathBuf>,
) -> Result<(), IndexError> {
    if depth > limits.max_dir_depth {
        warnings.push(format!(
            "{}: skipped, directory nesting exceeds {} levels",
            dir.display(),
            limits.max_dir_depth
        ));
        return Ok(());
    }
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(error) if depth == 0 => return Err(io_error(dir)(error)),
        Err(error) => {
            warnings.push(format!("{}: skipped, {error}", dir.display()));
            return Ok(());
        }
    };
    for entry in entries {
        let entry = match entry {
            Ok(entry) => entry,
            Err(error) => {
                warnings.push(format!("{}: skipped entry, {error}", dir.display()));
                continue;
            }
        };
        let path = entry.path();
        let file_type = match entry.file_type() {
            Ok(file_type) => file_type,
            Err(error) => {
                warnings.push(format!("{}: skipped, {error}", path.display()));
                continue;
            }
        };
        if file_type.is_dir() {
            walk_sources(&path, depth + 1, limits, warnings, files)?;
        } else if file_type.is_file() && path.extension().and_then(|ext| ext.to_str()) == Some("java")
        {
            files.push(path);
        }
    }
    Ok(())
}

fn stamp_of(path: &Path, relative: String, limits: &Limits) -> Result<FileStamp, String> {
    let meta = fs::metadata(path).map_err(|error| format!("{}: skipped, {error}", path.display()))?;
    let size = meta.len();
    if size > limits.max_file_bytes {
        return Err(format!(
            "{}: skipped, {size} bytes exceeds file limit {}",
            path.display(),
            limits.max_file_bytes
        ));
    }
    let (mtime_secs, mtime_nanos) = match meta.modified() {
        Ok(modified) => system_time_parts(modified),
        Err(_) => (0, 0),
    };
    Ok(FileStamp {
        path: relative,
        mtime_secs,
        mtime_nanos,
        size,
    })
}

/// Builds (or incrementally updates) the corpus index at `out`.
pub fn build(src: &Path, out: &Path, rebuild: bool) -> Result<BuildReport, IndexError> {
    build_with_limits(src, out, rebuild, &Limits::default())
}

/// [`build`] with explicit bounds; the CLI uses the defaults.
pub fn build_with_limits(
    src: &Path,
    out: &Path,
    rebuild: bool,
    limits: &Limits,
) -> Result<BuildReport, IndexError> {
    if !src.is_dir() {
        return Err(IndexError::InvalidArgs(format!(
            "{} is not a directory",
            src.display()
        )));
    }
    let root = src.display().to_string();
    let mut report = BuildReport::default();
    let files = collect_sources(src, limits, &mut report.warnings)?;
    report.files_seen = files.len();

    let previous = if !rebuild && out.is_file() {
        match CorpusIndex::load(out) {
            Ok(index) if index.root == root => Some(index),
            Ok(_) => {
                report.warnings.push(format!(
                    "{} was built for a different root; rebuilding",
                    out.display()
                ));
                None
            }
            Err(error) => {
                report.warnings.push(format!(
                    "ignoring unreadable index {}: {error}",
                    out.display()
                ));
                None
            }
        }
    } else {
        None
    };

    let mut old_stamps: BTreeMap<String, FileStamp> = BTreeMap::new();
    let mut old_classes: BTreeMap<String, Vec<ClassEntry>> = BTreeMap::new();
    if let Some(index) = &previous {
        for stamp in &index.files {
            old_stamps.insert(stamp.path.clone(), stamp.clone());
        }
        for class in &index.classes {
            old_classes
                .entry(class.path.clone())
                .or_default()
                .push(class.clone());
        }
    }

    let mut index = CorpusIndex {
        root,
        built_at: now_secs(),
        files: Vec::new(),
        classes: Vec::new(),
    };
    let mut seen = BTreeSet::new();
    let mut capped = false;
    for path in &files {
        if index.classes.len() >= limits.max_classes {
            report.warnings.push(format!(
                "stopped indexing at {} classes",
                limits.max_classes
            ));
            capped = true;
            break;
        }
        let relative = relative_path(src, path);
        seen.insert(relative.clone());
        let stamp = match stamp_of(path, relative.clone(), limits) {
            Ok(stamp) => stamp,
            Err(warning) => {
                report.warnings.push(warning);
                report.skipped += 1;
                continue;
            }
        };
        if let Some(old) = old_stamps.get(&relative) {
            if old == &stamp {
                if let Some(classes) = old_classes.get(&relative) {
                    index.classes.extend(classes.iter().cloned());
                    index.files.push(stamp);
                    report.files_reused += 1;
                    continue;
                }
            }
        }
        let data = match fs::read(path) {
            Ok(data) => data,
            Err(error) => {
                report
                    .warnings
                    .push(format!("{}: skipped, {error}", path.display()));
                report.skipped += 1;
                continue;
            }
        };
        if data.len() as u64 > limits.max_file_bytes {
            report.warnings.push(format!(
                "{}: skipped, {} bytes exceeds file limit {}",
                path.display(),
                data.len(),
                limits.max_file_bytes
            ));
            report.skipped += 1;
            continue;
        }
        let text = String::from_utf8_lossy(&data);
        index.classes.push(parse_source(&relative, &text, limits));
        index.files.push(stamp);
        report.files_rebuilt += 1;
    }
    if !capped {
        report.files_removed = old_stamps
            .keys()
            .filter(|path| !seen.contains(*path))
            .count();
    }
    index.classes.sort_by(|a, b| {
        a.qualified_name()
            .cmp(&b.qualified_name())
            .then_with(|| a.path.cmp(&b.path))
    });
    report.classes = index.classes.len();
    report.up_to_date = previous.is_some()
        && report.files_rebuilt == 0
        && report.files_removed == 0
        && report.skipped == 0;
    if !report.up_to_date {
        report.bytes_written = index.save(out)?;
    }
    Ok(report)
}

// ---------------------------------------------------------------- source parsing

/// Result of the bounded source scan: lines with comments and literal contents
/// blanked out (braces kept), plus the quoted string literals in order.
struct Scan {
    code_lines: Vec<String>,
    strings: Vec<String>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ScanState {
    Normal,
    LineComment,
    BlockComment,
    String,
    Char,
    TextBlock,
}

fn scan_source(text: &str, limits: &Limits) -> Scan {
    let mut code_lines: Vec<String> = Vec::new();
    let mut current = String::new();
    let mut line_len = 0usize;
    let mut strings: Vec<String> = Vec::new();
    let mut seen_strings: BTreeSet<String> = BTreeSet::new();
    let mut literal = String::new();
    let mut state = ScanState::Normal;
    let mut chars = text.chars().peekable();

    macro_rules! push_line {
        () => {{
            code_lines.push(std::mem::take(&mut current));
            line_len = 0;
        }};
    }
    // Braces are always kept so a capped line cannot skew the depth counter.
    macro_rules! push_code {
        ($c:expr) => {{
            let c: char = $c;
            if line_len < limits.max_line_chars || c == '{' || c == '}' {
                current.push(c);
                line_len += 1;
            }
        }};
    }
    macro_rules! record_literal {
        () => {{
            if !literal.is_empty() && seen_strings.insert(literal.clone()) {
                if strings.len() < limits.max_strings_per_class {
                    strings.push(std::mem::take(&mut literal));
                } else {
                    literal.clear();
                }
            } else {
                literal.clear();
            }
        }};
    }

    while let Some(c) = chars.next() {
        match state {
            ScanState::Normal => match c {
                '\n' => push_line!(),
                '/' => match chars.peek() {
                    Some('/') => {
                        chars.next();
                        state = ScanState::LineComment;
                    }
                    Some('*') => {
                        chars.next();
                        state = ScanState::BlockComment;
                    }
                    _ => push_code!('/'),
                },
                '"' => {
                    if chars.peek() == Some(&'"') {
                        let mut lookahead = chars.clone();
                        lookahead.next();
                        if lookahead.peek() == Some(&'"') {
                            // Java text block: `"""`.
                            chars.next();
                            chars.next();
                            state = ScanState::TextBlock;
                            literal.clear();
                            push_code!('"');
                            push_code!('"');
                        } else {
                            state = ScanState::String;
                            literal.clear();
                            push_code!('"');
                        }
                    } else {
                        state = ScanState::String;
                        literal.clear();
                        push_code!('"');
                    }
                }
                '\'' => {
                    state = ScanState::Char;
                    push_code!('\'');
                }
                other => push_code!(other),
            },
            ScanState::LineComment => {
                if c == '\n' {
                    push_line!();
                    state = ScanState::Normal;
                }
            }
            ScanState::BlockComment => {
                if c == '*' && chars.peek() == Some(&'/') {
                    chars.next();
                    state = ScanState::Normal;
                } else if c == '\n' {
                    push_line!();
                }
            }
            ScanState::String => match c {
                '\\' => {
                    if let Some(next) = chars.next() {
                        if literal.len() < MAX_TEXT_BYTES {
                            literal.push('\\');
                            literal.push(next);
                        }
                    }
                }
                '"' => {
                    state = ScanState::Normal;
                    record_literal!();
                    push_code!('"');
                }
                '\n' => {
                    // Unterminated literal: keep the line structure and move on.
                    record_literal!();
                    push_line!();
                    state = ScanState::Normal;
                }
                other => {
                    if literal.len() < MAX_TEXT_BYTES {
                        literal.push(other);
                    }
                }
            },
            ScanState::Char => match c {
                '\\' => {
                    chars.next();
                }
                '\'' => {
                    state = ScanState::Normal;
                    push_code!('\'');
                }
                '\n' => {
                    push_line!();
                    state = ScanState::Normal;
                }
                _ => {}
            },
            ScanState::TextBlock => {
                if c == '"' && chars.peek() == Some(&'"') {
                    let mut lookahead = chars.clone();
                    lookahead.next();
                    if lookahead.peek() == Some(&'"') {
                        chars.next();
                        chars.next();
                        state = ScanState::Normal;
                        record_literal!();
                        push_code!('"');
                        push_code!('"');
                    } else if literal.len() < MAX_TEXT_BYTES {
                        literal.push(c);
                    }
                } else if c == '\n' {
                    if literal.len() < MAX_TEXT_BYTES {
                        literal.push('\n');
                    }
                    push_line!();
                } else if literal.len() < MAX_TEXT_BYTES {
                    literal.push(c);
                }
            }
        }
    }
    if !current.is_empty() {
        code_lines.push(current);
    }
    Scan {
        code_lines,
        strings,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TypeKind {
    Class,
    Interface,
    Enum,
    Record,
}

#[derive(Debug, Clone, Default)]
struct TypeDecl {
    name: String,
    super_name: Option<String>,
    interfaces: Vec<String>,
}

/// Parses one decompiled `.java` file into a [`ClassEntry`]. Always returns an
/// entry: a file with no type declaration (for example `package-info.java`)
/// keeps the file stem as its name.
pub fn parse_source(relative_path: &str, text: &str, limits: &Limits) -> ClassEntry {
    let scan = scan_source(text, limits);
    let package = find_package(&scan.code_lines);
    let decl = find_type_decl(&scan.code_lines).unwrap_or_default();
    let name = if decl.name.is_empty() {
        file_stem(relative_path)
    } else {
        decl.name.clone()
    };
    let members = collect_members(&scan.code_lines, &name, limits);
    let refs = collect_refs(&scan.code_lines, &name, limits);
    ClassEntry {
        path: relative_path.to_string(),
        package,
        name,
        super_name: decl.super_name,
        interfaces: decl.interfaces,
        strings: scan.strings,
        members,
        refs,
    }
}

fn file_stem(relative_path: &str) -> String {
    let base = relative_path.rsplit('/').next().unwrap_or(relative_path);
    base.strip_suffix(".java").unwrap_or(base).to_string()
}

fn find_package(lines: &[String]) -> String {
    for line in lines {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("package ") {
            return rest
                .split(';')
                .next()
                .unwrap_or(rest)
                .trim()
                .to_string();
        }
    }
    String::new()
}

fn find_type_decl(lines: &[String]) -> Option<TypeDecl> {
    for (position, line) in lines.iter().enumerate() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let tokens: Vec<&str> = trimmed.split_whitespace().collect();
        let mut found: Option<(usize, TypeKind)> = None;
        for (token_position, token) in tokens.iter().enumerate() {
            let kind = match *token {
                "class" => TypeKind::Class,
                "interface" | "@interface" => TypeKind::Interface,
                "enum" => TypeKind::Enum,
                "record" => TypeKind::Record,
                _ => continue,
            };
            found = Some((token_position, kind));
            break;
        }
        let Some((token_position, kind)) = found else {
            continue;
        };
        let mut header = tokens[token_position + 1..].join(" ");
        let mut next = position;
        while !header.contains('{') && next + 1 < lines.len() && next - position < 8 {
            next += 1;
            let continuation = lines[next].trim();
            if continuation.is_empty() {
                continue;
            }
            header.push(' ');
            header.push_str(continuation);
        }
        let header = header.split('{').next().unwrap_or("").to_string();
        return Some(parse_type_header(kind, &header));
    }
    None
}

fn parse_type_header(kind: TypeKind, header: &str) -> TypeDecl {
    let name = first_identifier(header).unwrap_or_default();
    let rest = match header.find(&name) {
        Some(position) => &header[position + name.len()..],
        None => "",
    };
    // Type parameters can contain `extends` (`<State extends Handler>`); drop
    // the whole clause before looking for the real extends/implements lists.
    let rest = rest.trim_start();
    let rest = if rest.starts_with('<') {
        strip_type_parameters(rest)
    } else {
        rest.to_string()
    };
    let extends = keyword_list(&rest, "extends");
    let implements = keyword_list(&rest, "implements");
    let (super_name, interfaces) = match kind {
        TypeKind::Class => (extends.first().cloned(), implements),
        // An interface's `extends` list names interfaces, not a superclass.
        TypeKind::Interface => (None, extends),
        TypeKind::Enum | TypeKind::Record => (None, implements),
    };
    TypeDecl {
        name,
        super_name,
        interfaces,
    }
}

/// Collects the comma-separated types after `keyword` in a type header.
fn keyword_list(header: &str, keyword: &str) -> Vec<String> {
    let Some(position) = find_word(header, keyword) else {
        return Vec::new();
    };
    let rest = &header[position + keyword.len()..];
    let end = ["implements", "permits"]
        .iter()
        .filter_map(|stop| find_word(rest, stop))
        .min()
        .unwrap_or(rest.len());
    split_top_level(&rest[..end], ',')
        .into_iter()
        .map(|item| clean_type_name(&item))
        .filter(|item| !item.is_empty())
        .take(MAX_REFS_PER_CLASS)
        .collect()
}

fn find_word(text: &str, word: &str) -> Option<usize> {
    let bytes = text.as_bytes();
    let mut start = 0usize;
    while let Some(offset) = text[start..].find(word) {
        let position = start + offset;
        let before_ok = position == 0
            || !bytes[position - 1].is_ascii_alphanumeric()
                && bytes[position - 1] != b'_'
                && bytes[position - 1] != b'$';
        let end = position + word.len();
        let after_ok = end >= bytes.len()
            || !bytes[end].is_ascii_alphanumeric() && bytes[end] != b'_' && bytes[end] != b'$';
        if before_ok && after_ok {
            return Some(position);
        }
        start = position + word.len();
    }
    None
}

fn clean_type_name(text: &str) -> String {
    let without_generics = strip_generics(text);
    let mut cleaned = without_generics.trim().to_string();
    while cleaned.starts_with('@') {
        cleaned = strip_annotations(&cleaned);
        cleaned = cleaned.trim().to_string();
    }
    cleaned
        .trim_end_matches(|c: char| c.is_whitespace() || c == '{' || c == ';')
        .to_string()
}

fn first_identifier(text: &str) -> Option<String> {
    let mut current = String::new();
    for c in text.chars() {
        if c.is_ascii_alphanumeric() || c == '_' || c == '$' {
            current.push(c);
        } else if !current.is_empty() {
            break;
        } else if !c.is_whitespace() && c != '@' {
            // Skip annotations and punctuation before the name.
            continue;
        }
    }
    if current.is_empty() {
        None
    } else {
        Some(current)
    }
}

fn collect_members(lines: &[String], class_name: &str, limits: &Limits) -> Vec<MemberEntry> {
    let mut members = Vec::new();
    let mut depth: i64 = 0;
    for line in lines {
        if depth == 1 && members.len() < limits.max_members_per_class {
            if let Some(member) = parse_member_line(line, class_name) {
                members.push(member);
            }
        }
        let opens = line.matches('{').count() as i64;
        let closes = line.matches('}').count() as i64;
        depth += opens - closes;
        if depth < 0 {
            depth = 0;
        }
    }
    members
}

fn parse_member_line(line: &str, class_name: &str) -> Option<MemberEntry> {
    let line = line.trim();
    if line.is_empty() || line.starts_with('@') || line.starts_with('}') || line.starts_with('{') {
        return None;
    }
    if line.ends_with(',') || line.ends_with(')') {
        // Enum constants and stray expressions, not declarations.
        if !line.contains(';') {
            return None;
        }
    }
    let first = line.split_whitespace().next().unwrap_or("");
    if matches!(
        first,
        "package"
            | "import"
            | "class"
            | "interface"
            | "enum"
            | "record"
            | "@interface"
            | "if"
            | "else"
            | "for"
            | "while"
            | "do"
            | "switch"
            | "case"
            | "try"
            | "catch"
            | "finally"
            | "return"
            | "throw"
            | "break"
            | "continue"
            | "assert"
            | "new"
            | "super"
            | "this"
            | "yield"
    ) {
        return None;
    }
    if first == "synchronized" && (line.starts_with("synchronized (") || line.starts_with("synchronized("))
    {
        return None;
    }
    let paren = line.find('(');
    let equals = line.find('=');
    if let Some(paren) = paren {
        if equals.map_or(true, |equals| paren < equals) {
            return parse_method(line, paren, class_name);
        }
    }
    let end = equals
        .or_else(|| line.rfind(';'))
        .unwrap_or(line.len());
    parse_field(&line[..end])
}

fn parse_method(line: &str, paren: usize, class_name: &str) -> Option<MemberEntry> {
    let prefix = line[..paren].trim_end();
    let name_start = prefix
        .rfind(|c: char| !(c.is_alphanumeric() || c == '_' || c == '$'))
        .map(|position| position + 1)
        .unwrap_or(0);
    let name = &prefix[name_start..];
    if !is_identifier(name) {
        return None;
    }
    let before = prefix[..name_start].trim();
    let before = strip_type_parameters(&strip_modifiers(before));
    let before = before.trim();
    let constructor = before.is_empty();
    let return_descriptor = if constructor {
        "V".to_string()
    } else {
        type_descriptor(before)
    };
    let close = matching_paren(line, paren)?;
    let params = &line[paren + 1..close];
    let param_descriptors: Vec<String> = split_top_level(params, ',')
        .iter()
        .filter_map(|param| parameter_descriptor(param))
        .collect();
    Some(MemberEntry {
        kind: MemberKind::Method,
        name: if constructor {
            class_name.to_string()
        } else {
            name.to_string()
        },
        descriptor: format!("({}){}", param_descriptors.join(""), return_descriptor),
    })
}

fn parse_field(prefix: &str) -> Option<MemberEntry> {
    let stripped = strip_annotations(prefix);
    let stripped = strip_modifiers(&stripped);
    let stripped = stripped.trim();
    if stripped.is_empty() || stripped.contains('(') || stripped.contains('=') {
        return None;
    }
    let split = stripped.rfind(char::is_whitespace)?;
    let name = stripped[split..].trim();
    let type_text = stripped[..split].trim();
    if type_text.is_empty() || !is_identifier(name) || is_keyword(name) {
        return None;
    }
    Some(MemberEntry {
        kind: MemberKind::Field,
        name: name.to_string(),
        descriptor: type_descriptor(type_text),
    })
}

fn parameter_descriptor(param: &str) -> Option<String> {
    let param = strip_annotations(param);
    let mut param = param.trim();
    if let Some(rest) = param.strip_prefix("final ") {
        param = rest.trim();
    }
    if param.is_empty() {
        return None;
    }
    let split = param.rfind(char::is_whitespace);
    let type_text = match split {
        Some(position) if position + 1 < param.len() => &param[..position],
        _ => param,
    };
    Some(type_descriptor(type_text))
}

fn matching_paren(line: &str, open: usize) -> Option<usize> {
    let mut depth = 0usize;
    for (position, c) in line.char_indices().skip_while(|(position, _)| *position < open) {
        match c {
            '(' => depth += 1,
            ')' => {
                depth = depth.checked_sub(1)?;
                if depth == 0 {
                    return Some(position);
                }
            }
            _ => {}
        }
    }
    None
}

fn split_top_level(text: &str, separator: char) -> Vec<String> {
    let mut parts = Vec::new();
    let mut current = String::new();
    let mut angle = 0i32;
    let mut round = 0i32;
    let mut square = 0i32;
    for c in text.chars() {
        match c {
            '<' => angle += 1,
            '>' => angle = (angle - 1).max(0),
            '(' => round += 1,
            ')' => round = (round - 1).max(0),
            '[' => square += 1,
            ']' => square = (square - 1).max(0),
            _ => {}
        }
        if c == separator && angle == 0 && round == 0 && square == 0 {
            parts.push(std::mem::take(&mut current));
        } else {
            current.push(c);
        }
    }
    parts.push(current);
    parts
}

fn strip_generics(text: &str) -> String {
    let mut out = String::new();
    let mut depth = 0i32;
    for c in text.chars() {
        match c {
            '<' => depth += 1,
            '>' => {
                if depth > 0 {
                    depth -= 1;
                } else {
                    out.push(c);
                }
            }
            _ if depth == 0 => out.push(c),
            _ => {}
        }
    }
    out
}

fn strip_type_parameters(text: &str) -> String {
    let trimmed = text.trim();
    if !trimmed.starts_with('<') {
        return trimmed.to_string();
    }
    let mut depth = 0i32;
    for (position, c) in trimmed.char_indices() {
        match c {
            '<' => depth += 1,
            '>' => {
                depth -= 1;
                if depth == 0 {
                    return trimmed[position + 1..].trim().to_string();
                }
            }
            _ => {}
        }
    }
    trimmed.to_string()
}

fn strip_annotations(text: &str) -> String {
    let mut rest = text.trim();
    loop {
        if !rest.starts_with('@') {
            break;
        }
        let mut end = 1usize;
        for (position, c) in rest.char_indices().skip(1) {
            if c.is_alphanumeric() || c == '_' || c == '$' || c == '.' {
                end = position + c.len_utf8();
            } else {
                break;
            }
        }
        let after = &rest[end..];
        let trimmed_after = after.trim_start();
        if trimmed_after.starts_with('(') {
            if let Some(close) = matching_paren(trimmed_after, 0) {
                end += (after.len() - trimmed_after.len()) + close + 1;
            }
        }
        rest = rest[end..].trim();
    }
    rest.to_string()
}

fn strip_modifiers(text: &str) -> String {
    const MODIFIERS: [&str; 14] = [
        "public",
        "private",
        "protected",
        "static",
        "final",
        "abstract",
        "native",
        "synchronized",
        "transient",
        "volatile",
        "strictfp",
        "default",
        "sealed",
        "non-sealed",
    ];
    let mut rest = text.trim();
    loop {
        let mut changed = false;
        for modifier in MODIFIERS {
            if let Some(after) = rest.strip_prefix(modifier) {
                if after.is_empty() || after.starts_with(char::is_whitespace) {
                    rest = after.trim_start();
                    changed = true;
                    break;
                }
            }
        }
        if !changed {
            return rest.to_string();
        }
    }
}

fn is_identifier(text: &str) -> bool {
    let mut chars = text.chars();
    match chars.next() {
        Some(c) if c.is_ascii_alphabetic() || c == '_' || c == '$' => {}
        _ => return false,
    }
    chars.all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '$')
}

fn is_keyword(text: &str) -> bool {
    matches!(
        text,
        "class"
            | "interface"
            | "enum"
            | "record"
            | "package"
            | "import"
            | "public"
            | "private"
            | "protected"
            | "static"
            | "final"
            | "abstract"
            | "native"
            | "synchronized"
            | "transient"
            | "volatile"
            | "strictfp"
            | "default"
            | "void"
    )
}

/// Rough JVM descriptor from a Java type spelling: primitives map exactly,
/// generics are dropped, arrays and varargs add `[` per dimension, and anything
/// else becomes `L<name>;` with dots turned into slashes.
fn type_descriptor(text: &str) -> String {
    let mut cleaned = strip_generics(text);
    cleaned = strip_annotations(&cleaned);
    let mut dims = 0usize;
    loop {
        let trimmed = cleaned.trim();
        if let Some(stripped) = trimmed.strip_suffix("[]") {
            cleaned = stripped.to_string();
            dims += 1;
        } else if let Some(stripped) = trimmed.strip_suffix("...") {
            cleaned = stripped.to_string();
            dims += 1;
        } else {
            break;
        }
    }
    let base = cleaned.trim();
    let mut descriptor = match base {
        "void" => "V".to_string(),
        "boolean" => "Z".to_string(),
        "byte" => "B".to_string(),
        "char" => "C".to_string(),
        "short" => "S".to_string(),
        "int" => "I".to_string(),
        "long" => "J".to_string(),
        "float" => "F".to_string(),
        "double" => "D".to_string(),
        "" => "Ljava/lang/Object;".to_string(),
        other => {
            let compact: String = other
                .chars()
                .filter(|c| !c.is_whitespace() && *c != '@')
                .collect();
            let compact = compact.trim_matches('.');
            if compact.is_empty() {
                "Ljava/lang/Object;".to_string()
            } else {
                format!("L{};", compact.replace('.', "/"))
            }
        }
    };
    for _ in 0..dims.min(8) {
        descriptor = format!("[{descriptor}");
    }
    descriptor
}

fn collect_refs(code_lines: &[String], own_name: &str, limits: &Limits) -> Vec<String> {
    let mut seen: BTreeSet<String> = BTreeSet::new();
    let mut refs = Vec::new();
    for line in code_lines {
        let chars: Vec<char> = line.chars().collect();
        let mut position = 0usize;
        while position < chars.len() {
            let c = chars[position];
            if c.is_ascii_alphabetic() || c == '_' || c == '$' {
                let start = position;
                while position < chars.len()
                    && (chars[position].is_ascii_alphanumeric()
                        || chars[position] == '_'
                        || chars[position] == '$')
                {
                    position += 1;
                }
                let identifier: String = chars[start..position].iter().collect();
                if is_class_like(&identifier)
                    && identifier != own_name
                    && !is_java_keyword(&identifier)
                    && seen.insert(identifier.clone())
                {
                    refs.push(identifier);
                    if refs.len() >= limits.max_refs_per_class {
                        return refs;
                    }
                }
            } else {
                position += 1;
            }
        }
    }
    refs
}

fn is_class_like(identifier: &str) -> bool {
    let Some(first) = identifier.chars().next() else {
        return false;
    };
    if !first.is_ascii_uppercase() {
        return false;
    }
    // Constants (MAX_VALUE, UTF8) are all-caps; classes never are.
    !identifier
        .chars()
        .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_' || c == '$')
}

fn is_java_keyword(identifier: &str) -> bool {
    matches!(
        identifier,
        "Boolean"
            | "Byte"
            | "Character"
            | "Class"
            | "Double"
            | "Float"
            | "Integer"
            | "Long"
            | "Object"
            | "Short"
            | "String"
            | "System"
            | "Thread"
            | "Throwable"
            | "Exception"
            | "Error"
            | "Runtime"
            | "Math"
            | "Enum"
            | "Record"
    )
}

// ---------------------------------------------------------------- querying

/// Parsed `search --index` filters. Filters are AND-combined.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct IndexQuery {
    pub strings: Vec<String>,
    pub class_pattern: Option<String>,
    pub member: Option<String>,
    pub reference: Option<String>,
    pub limit: usize,
}

impl IndexQuery {
    pub fn new() -> Self {
        Self {
            limit: MAX_RESULTS,
            ..Self::default()
        }
    }

    pub fn has_filter(&self) -> bool {
        !self.strings.is_empty()
            || self.class_pattern.is_some()
            || self.member.is_some()
            || self.reference.is_some()
    }
}

/// One class that passed every filter, with the matching subsets.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IndexMatch {
    pub class: String,
    pub path: String,
    pub package: String,
    pub name: String,
    pub super_name: Option<String>,
    pub interfaces: Vec<String>,
    pub strings: Vec<String>,
    pub members: Vec<MemberEntry>,
    pub refs: Vec<String>,
}

/// Outcome of one index query.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IndexReport {
    pub matches: Vec<IndexMatch>,
    pub total_matches: usize,
    pub truncated: bool,
    pub classes_indexed: usize,
}

fn simple_name(name: &str) -> &str {
    name.rsplit(['.', '/']).next().unwrap_or(name)
}

impl CorpusIndex {
    /// Runs the filters against the corpus in stored (qualified name) order.
    pub fn search(&self, query: &IndexQuery) -> Result<IndexReport, IndexError> {
        if !query.has_filter() {
            return Err(IndexError::InvalidArgs(
                "search --index needs at least one of --string, --class, --member, --ref"
                    .to_string(),
            ));
        }
        let class_regex = match &query.class_pattern {
            Some(pattern) => Some(Regex::parse(pattern).map_err(|message| {
                IndexError::InvalidArgs(format!(
                    "--class regex {pattern:?} is invalid: {message}"
                ))
            })?),
            None => None,
        };
        let reference = query.reference.as_deref().map(simple_name);
        let limit = query.limit.min(MAX_RESULTS_CEILING);

        let mut matches = Vec::new();
        let mut total_matches = 0usize;
        for class in &self.classes {
            let qualified = class.qualified_name();
            if let Some(regex) = &class_regex {
                if !regex.is_match(&qualified) {
                    continue;
                }
            }
            let matched_strings: Vec<String> = if query.strings.is_empty() {
                Vec::new()
            } else {
                class
                    .strings
                    .iter()
                    .filter(|text| query.strings.iter().any(|needle| text.contains(needle)))
                    .take(MAX_STRINGS_PER_CLASS)
                    .cloned()
                    .collect()
            };
            if !query.strings.is_empty() && matched_strings.is_empty() {
                continue;
            }
            let matched_members: Vec<MemberEntry> = if let Some(name) = &query.member {
                let found: Vec<MemberEntry> = class
                    .members
                    .iter()
                    .filter(|member| member.name == *name)
                    .take(MAX_MEMBERS_PER_CLASS)
                    .cloned()
                    .collect();
                if found.is_empty() {
                    continue;
                }
                found
            } else {
                Vec::new()
            };
            let matched_refs: Vec<String> = if let Some(wanted) = reference {
                let found: Vec<String> = class
                    .refs
                    .iter()
                    .filter(|referenced| simple_name(referenced) == wanted)
                    .take(MAX_REFS_PER_CLASS)
                    .cloned()
                    .collect();
                if found.is_empty() {
                    continue;
                }
                found
            } else {
                Vec::new()
            };
            total_matches += 1;
            if matches.len() < limit {
                matches.push(IndexMatch {
                    class: qualified,
                    path: class.path.clone(),
                    package: class.package.clone(),
                    name: class.name.clone(),
                    super_name: class.super_name.clone(),
                    interfaces: class.interfaces.clone(),
                    strings: matched_strings,
                    members: matched_members,
                    refs: matched_refs,
                });
            }
        }
        Ok(IndexReport {
            truncated: total_matches > matches.len(),
            total_matches,
            matches,
            classes_indexed: self.classes.len(),
        })
    }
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

fn json_array<'a>(values: impl IntoIterator<Item = &'a str>) -> String {
    let items: Vec<String> = values.into_iter().map(json_string).collect();
    format!("[{}]", items.join(","))
}

/// Renders a query report as one compact JSON object with a fixed key order.
pub fn report_to_json(target: &str, report: &IndexReport) -> String {
    let mut out = String::new();
    out.push('{');
    out.push_str(&format!("\"target\":{},", json_string(target)));
    out.push_str(&format!("\"version\":{INDEX_VERSION},"));
    out.push_str(&format!(
        "\"classes_indexed\":{},",
        report.classes_indexed
    ));
    out.push_str(&format!("\"total_matches\":{},", report.total_matches));
    out.push_str(&format!("\"truncated\":{},", report.truncated));
    out.push_str("\"matches\":[");
    for (position, item) in report.matches.iter().enumerate() {
        if position > 0 {
            out.push(',');
        }
        out.push('{');
        out.push_str(&format!("\"class\":{},", json_string(&item.class)));
        out.push_str(&format!("\"path\":{},", json_string(&item.path)));
        out.push_str(&format!("\"package\":{},", json_string(&item.package)));
        out.push_str(&format!("\"name\":{},", json_string(&item.name)));
        out.push_str(&format!("\"super\":{},", json_opt(item.super_name.as_deref())));
        out.push_str(&format!(
            "\"interfaces\":{},",
            json_array(item.interfaces.iter().map(String::as_str))
        ));
        out.push_str(&format!(
            "\"strings\":{},",
            json_array(item.strings.iter().map(String::as_str))
        ));
        out.push_str("\"members\":[");
        for (member_position, member) in item.members.iter().enumerate() {
            if member_position > 0 {
                out.push(',');
            }
            out.push('{');
            out.push_str(&format!("\"kind\":{},", json_string(member.kind.as_str())));
            out.push_str(&format!("\"name\":{},", json_string(&member.name)));
            out.push_str(&format!(
                "\"descriptor\":{}",
                json_string(&member.descriptor)
            ));
            out.push('}');
        }
        out.push_str("],");
        out.push_str(&format!(
            "\"refs\":{}",
            json_array(item.refs.iter().map(String::as_str))
        ));
        out.push('}');
    }
    out.push_str("]}");
    out
}

/// Human-readable report, one block per matching class.
pub fn report_to_text(report: &IndexReport) -> String {
    let mut out = String::new();
    for item in &report.matches {
        out.push_str(&format!("{}  ({})\n", item.class, item.path));
        if let Some(super_name) = &item.super_name {
            out.push_str(&format!("  extends {super_name}\n"));
        }
        if !item.interfaces.is_empty() {
            out.push_str(&format!("  implements {}\n", item.interfaces.join(", ")));
        }
        for text in &item.strings {
            out.push_str(&format!("  string {}\n", json_string(text)));
        }
        for member in &item.members {
            out.push_str(&format!(
                "  {} {} {}\n",
                member.kind.as_str(),
                member.name,
                member.descriptor
            ));
        }
        for referenced in &item.refs {
            out.push_str(&format!("  ref {referenced}\n"));
        }
    }
    out
}

// ---------------------------------------------------------------- CLI

const INDEX_USAGE: &str = "usage: ojbs-decomp index [<src-dir>] [--out FILE] [--rebuild]";
const SEARCH_USAGE: &str = "usage: ojbs-decomp search --index FILE [--string S]... [--class REGEX] [--member NAME] [--ref CLASS] [--json] [--limit N]";

/// Default source tree, `%TEMP%\lunar-full-src`.
pub fn default_src_dir() -> PathBuf {
    std::env::temp_dir().join("lunar-full-src")
}

/// Default index file, `%TEMP%\lunar-index.bin`.
pub fn default_index_path() -> PathBuf {
    std::env::temp_dir().join("lunar-index.bin")
}

/// Parsed `index` invocation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IndexCliOptions {
    pub src: PathBuf,
    pub out: PathBuf,
    pub rebuild: bool,
}

/// Parses the arguments that follow `index`.
pub fn parse_index_cli(raw: &[String]) -> Result<IndexCliOptions, String> {
    let mut src: Option<PathBuf> = None;
    let mut out: Option<PathBuf> = None;
    let mut rebuild = false;
    let mut position = 0usize;
    while position < raw.len() {
        match raw[position].as_str() {
            "--rebuild" => {
                rebuild = true;
                position += 1;
            }
            "--out" => {
                let value = raw
                    .get(position + 1)
                    .ok_or_else(|| format!("--out needs a value\n{INDEX_USAGE}"))?;
                out = Some(PathBuf::from(value));
                position += 2;
            }
            other if other.starts_with('-') => {
                return Err(format!("unknown index option {other:?}\n{INDEX_USAGE}"));
            }
            other => {
                if src.is_some() {
                    return Err(format!("unexpected positional argument {other:?}\n{INDEX_USAGE}"));
                }
                src = Some(PathBuf::from(other));
                position += 1;
            }
        }
    }
    Ok(IndexCliOptions {
        src: src.unwrap_or_else(default_src_dir),
        out: out.unwrap_or_else(default_index_path),
        rebuild,
    })
}

/// Entry point for `ojbs-decomp index ...`.
pub fn run_index_cli(raw: &[String]) -> Result<(), String> {
    let options = parse_index_cli(raw)?;
    let report = build(&options.src, &options.out, options.rebuild).map_err(|error| error.to_string())?;
    for warning in &report.warnings {
        eprintln!("warning: {warning}");
    }
    if report.up_to_date {
        println!(
            "index up to date: {} classes from {} files ({})",
            report.classes,
            report.files_seen,
            options.out.display()
        );
    } else {
        println!(
            "indexed {} files -> {} classes ({} rebuilt, {} reused, {} removed, {} skipped)",
            report.files_seen,
            report.classes,
            report.files_rebuilt,
            report.files_reused,
            report.files_removed,
            report.skipped
        );
        println!("wrote {} ({} bytes)", options.out.display(), report.bytes_written);
    }
    Ok(())
}

/// Parsed `search --index` invocation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchCliOptions {
    pub index: PathBuf,
    pub query: IndexQuery,
    pub json: bool,
}

/// Parses the arguments that follow `search` in `--index` mode.
pub fn parse_search_cli(raw: &[String]) -> Result<SearchCliOptions, String> {
    let mut index: Option<PathBuf> = None;
    let mut query = IndexQuery::new();
    let mut json = false;
    let mut position = 0usize;
    while position < raw.len() {
        match raw[position].as_str() {
            "--json" => {
                json = true;
                position += 1;
            }
            "--index" | "--string" | "--class" | "--member" | "--ref" | "--limit" => {
                let value = raw
                    .get(position + 1)
                    .ok_or_else(|| format!("{} needs a value\n{SEARCH_USAGE}", raw[position]))?;
                match raw[position].as_str() {
                    "--index" => index = Some(PathBuf::from(value)),
                    "--string" => query.strings.push(value.clone()),
                    "--class" => query.class_pattern = Some(value.clone()),
                    "--member" => query.member = Some(value.clone()),
                    "--ref" => query.reference = Some(value.clone()),
                    "--limit" => {
                        let parsed: usize = value.parse().map_err(|_| {
                            format!("--limit needs a non-negative number, got {value:?}")
                        })?;
                        query.limit = parsed.min(MAX_RESULTS_CEILING);
                    }
                    _ => unreachable!(),
                }
                position += 2;
            }
            other if other.starts_with('-') => {
                return Err(format!("unknown search option {other:?}\n{SEARCH_USAGE}"));
            }
            other => {
                return Err(format!(
                    "unexpected positional argument {other:?} in --index mode\n{SEARCH_USAGE}"
                ));
            }
        }
    }
    let index = index.ok_or_else(|| format!("search --index needs an index file\n{SEARCH_USAGE}"))?;
    if !query.has_filter() {
        return Err(format!(
            "search --index needs at least one of --string, --class, --member, --ref\n{SEARCH_USAGE}"
        ));
    }
    Ok(SearchCliOptions { index, query, json })
}

/// Entry point for `ojbs-decomp search --index ...`.
pub fn run_search_cli(raw: &[String]) -> Result<(), String> {
    let options = parse_search_cli(raw)?;
    let index = CorpusIndex::load(&options.index).map_err(|error| error.to_string())?;
    let report = index
        .search(&options.query)
        .map_err(|error| error.to_string())?;
    if options.json {
        println!(
            "{}",
            report_to_json(&options.index.display().to_string(), &report)
        );
    } else {
        print!("{}", report_to_text(&report));
        eprintln!(
            "{} match(es) shown of {} ({} classes indexed{})",
            report.matches.len(),
            report.total_matches,
            report.classes_indexed,
            if report.truncated { ", truncated" } else { "" }
        );
    }
    Ok(())
}

// ---------------------------------------------------------------- tests

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    static TEMP_COUNTER: AtomicUsize = AtomicUsize::new(0);

    fn temp_root(tag: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_nanos())
            .unwrap_or(0);
        let counter = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "ojbs-index-{tag}-{}-{nanos}-{counter}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).expect("scratch dir");
        dir
    }

    fn write(root: &Path, relative: &str, text: &str) {
        let path = root.join(relative);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        fs::write(path, text).unwrap();
    }

    const ALPHA: &str = r#"
package com.example.alpha;

import java.util.List;
import com.example.beta.Beta;

public class Alpha extends Base implements Runnable, AutoCloseable {
    private static final String GREETING = "hello from alpha";
    private int count = 0;
    private List<Beta> betas;

    public Alpha(int count) {
        this.count = count;
    }

    @Override
    public void run() {
        String local = "inside run";
        Beta beta = new Beta();
        System.out.println(local);
    }

    public static int add(int a, String b) {
        return a;
    }

    public void close() throws Exception {
    }
}
"#;

    const BETA: &str = r#"
package com.example.beta;

// NotARealRef only lives in a comment.
public class Beta implements Comparable<Beta> {
    String label = "beta label";
    String quoted = "QuotedRef";

    public int compareTo(Beta other) {
        String localRef = "local";
        return 0;
    }
}
"#;

    fn fixture(tag: &str) -> (PathBuf, PathBuf, PathBuf) {
        let root = temp_root(tag);
        let src = root.join("src");
        write(&src, "com/example/alpha/Alpha.java", ALPHA);
        write(&src, "com/example/beta/Beta.java", BETA);
        let out = root.join("lunar-index.bin");
        (root, src, out)
    }

    fn class<'a>(index: &'a CorpusIndex, name: &str) -> &'a ClassEntry {
        index
            .classes
            .iter()
            .find(|class| class.name == name)
            .unwrap_or_else(|| panic!("no class {name} in {:?}", index.classes))
    }

    fn member<'a>(class: &'a ClassEntry, name: &str) -> &'a MemberEntry {
        class
            .members
            .iter()
            .find(|member| member.name == name)
            .unwrap_or_else(|| panic!("no member {name} in {:?}", class.members))
    }

    fn query(index: &CorpusIndex, query: IndexQuery) -> IndexReport {
        index.search(&query).expect("search")
    }

    #[test]
    fn synthetic_tree_parses_the_class_surface() {
        let (_root, src, out) = fixture("surface");
        let report = build(&src, &out, false).expect("build");
        assert_eq!(report.files_seen, 2);
        assert_eq!(report.classes, 2);
        assert_eq!(report.files_rebuilt, 2);
        assert_eq!(report.files_reused, 0);
        assert_eq!(report.skipped, 0);
        assert!(report.bytes_written > 0);
        assert!(report.warnings.is_empty(), "{:?}", report.warnings);

        let index = CorpusIndex::load(&out).expect("load");
        assert_eq!(index.root, src.display().to_string());
        assert_eq!(index.files.len(), 2);

        let alpha = class(&index, "Alpha");
        assert_eq!(alpha.path, "com/example/alpha/Alpha.java");
        assert_eq!(alpha.package, "com.example.alpha");
        assert_eq!(alpha.qualified_name(), "com.example.alpha.Alpha");
        assert_eq!(alpha.super_name.as_deref(), Some("Base"));
        assert_eq!(alpha.interfaces, vec!["Runnable", "AutoCloseable"]);
        assert!(alpha.strings.contains(&"hello from alpha".to_string()));
        assert!(alpha.strings.contains(&"inside run".to_string()));

        assert_eq!(member(alpha, "count").descriptor, "I");
        assert_eq!(member(alpha, "betas").descriptor, "LList;");
        assert_eq!(member(alpha, "run").descriptor, "()V");
        assert_eq!(member(alpha, "add").descriptor, "(ILString;)I");
        assert_eq!(member(alpha, "Alpha").descriptor, "(I)V");
        assert_eq!(member(alpha, "close").descriptor, "()V");

        // Locals inside a method body are not members.
        assert!(!alpha.members.iter().any(|member| member.name == "beta"));

        assert!(alpha.refs.iter().any(|r| r == "Base"));
        assert!(alpha.refs.iter().any(|r| r == "Runnable"));
        assert!(alpha.refs.iter().any(|r| r == "Beta"));
        // Constants are not class references.
        assert!(!alpha.refs.iter().any(|r| r == "GREETING"));

        let beta = class(&index, "Beta");
        assert_eq!(beta.super_name, None);
        assert_eq!(beta.interfaces, vec!["Comparable"]);
        // Comments and string literals do not feed the reference list.
        assert!(!beta.refs.iter().any(|r| r == "NotARealRef"));
        assert!(!beta.refs.iter().any(|r| r == "QuotedRef"));
        assert!(beta.refs.iter().any(|r| r == "Comparable"));
    }

    #[test]
    fn type_parameters_do_not_leak_into_super_lists() {
        let source = "package p;\npublic interface Service<State extends Handler> extends Runnable, AutoCloseable {\n}\n";
        let entry = parse_source("Service.java", source, &Limits::default());
        assert_eq!(entry.name, "Service");
        assert_eq!(entry.package, "p");
        assert_eq!(entry.interfaces, vec!["Runnable", "AutoCloseable"]);
        assert_eq!(entry.super_name, None);

        let source = "package p;\npublic class Impl<T extends Base> extends Parent implements Runnable {\n}\n";
        let entry = parse_source("Impl.java", source, &Limits::default());
        assert_eq!(entry.super_name.as_deref(), Some("Parent"));
        assert_eq!(entry.interfaces, vec!["Runnable"]);
    }

    #[test]
    fn index_round_trips_through_bytes_and_disk() {
        let (root, src, out) = fixture("roundtrip");
        build(&src, &out, false).expect("build");
        let index = CorpusIndex::load(&out).expect("load");

        let bytes = index.to_bytes().expect("serialize");
        let decoded = CorpusIndex::from_bytes(&bytes).expect("deserialize");
        assert_eq!(decoded, index);

        let second = root.join("copy.bin");
        index.save(&second).expect("save");
        assert_eq!(CorpusIndex::load(&second).expect("load copy"), index);
    }

    #[test]
    fn incremental_build_skips_unchanged_reparses_changed_and_drops_removed() {
        let (root, src, out) = fixture("incremental");
        build(&src, &out, false).expect("first");

        let second = build(&src, &out, false).expect("second");
        assert_eq!(second.files_reused, 2);
        assert_eq!(second.files_rebuilt, 0);
        assert_eq!(second.files_removed, 0);
        assert!(second.up_to_date, "{second:?}");
        assert_eq!(second.bytes_written, 0);

        // Same size, new mtime also counts as changed; appending changes both.
        let beta_path = src.join("com/example/beta/Beta.java");
        let mut beta_text = fs::read_to_string(&beta_path).unwrap();
        beta_text.push_str("\n// touched\n");
        fs::write(&beta_path, beta_text).unwrap();

        let third = build(&src, &out, false).expect("third");
        assert_eq!(third.files_reused, 1);
        assert_eq!(third.files_rebuilt, 1);
        assert_eq!(third.files_removed, 0);
        assert!(!third.up_to_date);
        assert!(third.bytes_written > 0);

        fs::remove_file(src.join("com/example/alpha/Alpha.java")).unwrap();
        let fourth = build(&src, &out, false).expect("fourth");
        assert_eq!(fourth.files_seen, 1);
        assert_eq!(fourth.files_removed, 1);
        assert_eq!(fourth.classes, 1);

        let rebuilt = build(&src, &out, true).expect("rebuild");
        assert_eq!(rebuilt.files_reused, 0);
        assert_eq!(rebuilt.files_rebuilt, 1);

        // A different root invalidates the stored index.
        let other = root.join("other-src");
        write(&other, "Tiny.java", "class Tiny {}\n");
        let moved = build(&other, &out, false).expect("other root");
        assert_eq!(moved.files_reused, 0);
        assert_eq!(moved.classes, 1);
    }

    #[test]
    fn every_query_type_filters() {
        let (_root, src, out) = fixture("query");
        build(&src, &out, false).expect("build");
        let index = CorpusIndex::load(&out).expect("load");

        let by_string = query(
            &index,
            IndexQuery {
                strings: vec!["QuotedRef".to_string()],
                ..IndexQuery::new()
            },
        );
        assert_eq!(by_string.matches.len(), 1);
        assert_eq!(by_string.matches[0].class, "com.example.beta.Beta");
        assert_eq!(by_string.matches[0].strings, vec!["QuotedRef"]);

        let by_class = query(
            &index,
            IndexQuery {
                class_pattern: Some("beta.Beta".to_string()),
                ..IndexQuery::new()
            },
        );
        assert_eq!(by_class.matches.len(), 1);
        assert_eq!(by_class.matches[0].class, "com.example.beta.Beta");

        let by_member = query(
            &index,
            IndexQuery {
                member: Some("compareTo".to_string()),
                ..IndexQuery::new()
            },
        );
        assert_eq!(by_member.matches.len(), 1);
        assert_eq!(by_member.matches[0].class, "com.example.beta.Beta");
        assert_eq!(by_member.matches[0].members[0].descriptor, "(LBeta;)I");

        let by_ref = query(
            &index,
            IndexQuery {
                reference: Some("Base".to_string()),
                ..IndexQuery::new()
            },
        );
        assert_eq!(by_ref.matches.len(), 1);
        assert_eq!(by_ref.matches[0].class, "com.example.alpha.Alpha");

        // A qualified --ref is reduced to its simple name.
        let by_qualified_ref = query(
            &index,
            IndexQuery {
                reference: Some("com.example.beta.Beta".to_string()),
                ..IndexQuery::new()
            },
        );
        assert_eq!(by_qualified_ref.matches.len(), 1);
        assert_eq!(by_qualified_ref.matches[0].class, "com.example.alpha.Alpha");

        // Filters are AND-combined.
        let none = query(
            &index,
            IndexQuery {
                strings: vec!["hello from alpha".to_string()],
                member: Some("compareTo".to_string()),
                ..IndexQuery::new()
            },
        );
        assert_eq!(none.matches.len(), 0);
        assert_eq!(none.total_matches, 0);

        // The limit truncates but the total is still counted.
        let limited = query(
            &index,
            IndexQuery {
                class_pattern: Some("example".to_string()),
                limit: 1,
                ..IndexQuery::new()
            },
        );
        assert_eq!(limited.matches.len(), 1);
        assert_eq!(limited.total_matches, 2);
        assert!(limited.truncated);

        // No filter fails closed.
        assert!(index.search(&IndexQuery::new()).is_err());
    }

    #[test]
    fn malformed_index_fails_closed() {
        let (root, src, out) = fixture("malformed");
        build(&src, &out, false).expect("build");
        let index = CorpusIndex::load(&out).expect("load");
        let bytes = index.to_bytes().expect("serialize");

        assert!(CorpusIndex::from_bytes(b"").is_err());
        assert!(CorpusIndex::from_bytes(b"not an index at all").is_err());

        let truncated = &bytes[..bytes.len() - 3];
        assert!(CorpusIndex::from_bytes(truncated).is_err());

        let mut bad_magic = bytes.clone();
        bad_magic[0] = b'X';
        let error = CorpusIndex::from_bytes(&bad_magic).unwrap_err().to_string();
        assert!(error.contains("magic"), "{error}");

        let mut bad_version = bytes.clone();
        bad_version[8..12].copy_from_slice(&99u32.to_le_bytes());
        let error = CorpusIndex::from_bytes(&bad_version).unwrap_err().to_string();
        assert!(error.contains("version"), "{error}");

        let mut trailing = bytes.clone();
        trailing.push(0);
        let error = CorpusIndex::from_bytes(&trailing).unwrap_err().to_string();
        assert!(error.contains("trailing"), "{error}");

        // Class count patched past the cap is rejected before allocation.
        let mut empty = CorpusIndex::default().to_bytes().expect("empty");
        let end = empty.len();
        empty[end - 4..].copy_from_slice(&u32::MAX.to_le_bytes());
        let error = CorpusIndex::from_bytes(&empty).unwrap_err().to_string();
        assert!(error.contains("exceeds"), "{error}");

        // A file larger than the load cap is refused without reading it.
        let big = root.join("big.bin");
        fs::write(&big, vec![0u8; 16]).unwrap();
        assert!(CorpusIndex::load(&big).is_err());
    }

    #[test]
    fn json_output_carries_counts_and_matched_subsets() {
        let (_root, src, out) = fixture("json");
        build(&src, &out, false).expect("build");
        let index = CorpusIndex::load(&out).expect("load");
        let report = query(
            &index,
            IndexQuery {
                member: Some("run".to_string()),
                ..IndexQuery::new()
            },
        );
        let json = report_to_json("idx.bin", &report);
        assert!(json.starts_with('{') && json.ends_with('}'));
        assert!(json.contains("\"target\":\"idx.bin\""), "{json}");
        assert!(json.contains("\"version\":1"), "{json}");
        assert!(json.contains("\"classes_indexed\":2"), "{json}");
        assert!(json.contains("\"total_matches\":1"), "{json}");
        assert!(json.contains("\"truncated\":false"), "{json}");
        assert!(
            json.contains("\"class\":\"com.example.alpha.Alpha\""),
            "{json}"
        );
        assert!(
            json.contains("\"members\":[{\"kind\":\"method\",\"name\":\"run\",\"descriptor\":\"()V\"}]"),
            "{json}"
        );
        assert!(json.contains("\"refs\":[]"), "{json}");
    }

    #[test]
    fn oversized_files_are_skipped_with_warnings() {
        let root = temp_root("oversize");
        let src = root.join("src");
        write(&src, "Tiny.java", "class Tiny {}\n");
        write(&src, "Big.java", ALPHA);
        let out = root.join("index.bin");
        let limits = Limits {
            max_file_bytes: 32,
            ..Limits::default()
        };
        let report = build_with_limits(&src, &out, false, &limits).expect("build");
        assert_eq!(report.classes, 1);
        assert_eq!(report.skipped, 1);
        assert!(
            report.warnings.iter().any(|warning| warning.contains("exceeds file limit")),
            "{:?}",
            report.warnings
        );
    }

    #[test]
    fn class_and_per_class_caps_are_enforced() {
        let root = temp_root("caps");
        let src = root.join("src");
        write(&src, "A.java", ALPHA);
        write(&src, "B.java", BETA);
        let out = root.join("index.bin");

        let limits = Limits {
            max_classes: 1,
            ..Limits::default()
        };
        let report = build_with_limits(&src, &out, false, &limits).expect("build");
        assert_eq!(report.classes, 1);
        assert!(report.warnings.iter().any(|warning| warning.contains("stopped indexing")));

        let limits = Limits {
            max_strings_per_class: 1,
            max_members_per_class: 2,
            max_refs_per_class: 3,
            ..Limits::default()
        };
        let entry = parse_source("A.java", ALPHA, &limits);
        assert_eq!(entry.strings.len(), 1);
        assert_eq!(entry.members.len(), 2);
        assert_eq!(entry.refs.len(), 3);
    }

    #[test]
    fn long_lines_are_truncated_not_fatal() {
        let field = "a".repeat(100_000);
        let source = format!("class Huge {{\n    int {field} = 1;\n}}\n");
        let limits = Limits {
            max_line_chars: 64,
            ..Limits::default()
        };
        let entry = parse_source("Huge.java", &source, &limits);
        assert_eq!(entry.name, "Huge");
        assert_eq!(entry.members.len(), 1);
        assert!(entry.members[0].name.len() <= 64);
    }

    #[test]
    fn cli_parsers_accept_the_documented_flags() {
        let options = parse_index_cli(&[]).expect("defaults");
        assert!(options.src.ends_with("lunar-full-src"));
        assert!(options.out.ends_with("lunar-index.bin"));
        assert!(!options.rebuild);

        let raw: Vec<String> = ["--rebuild", "--out", "x.bin", "src"]
            .map(str::to_string)
            .to_vec();
        let options = parse_index_cli(&raw).expect("index flags");
        assert_eq!(options.src, PathBuf::from("src"));
        assert_eq!(options.out, PathBuf::from("x.bin"));
        assert!(options.rebuild);

        let raw: Vec<String> = ["--index", "i.bin", "--member", "foo", "--json"]
            .map(str::to_string)
            .to_vec();
        let options = parse_search_cli(&raw).expect("search flags");
        assert_eq!(options.index, PathBuf::from("i.bin"));
        assert_eq!(options.query.member.as_deref(), Some("foo"));
        assert!(options.json);

        let raw: Vec<String> = ["--index", "i.bin"].map(str::to_string).to_vec();
        assert!(parse_search_cli(&raw).is_err());

        let raw: Vec<String> = ["--index", "i.bin", "--bogus", "x"]
            .map(str::to_string)
            .to_vec();
        assert!(parse_search_cli(&raw).is_err());

        let raw: Vec<String> = ["--index", "i.bin", "--string", "x", "positional"]
            .map(str::to_string)
            .to_vec();
        assert!(parse_search_cli(&raw).is_err());

        let raw: Vec<String> = ["--limit", "5", "--index", "i.bin", "--class", "A"]
            .map(str::to_string)
            .to_vec();
        let options = parse_search_cli(&raw).expect("limit");
        assert_eq!(options.query.limit, 5);
    }
}
