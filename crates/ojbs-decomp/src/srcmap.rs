//! Applies a [`Mappings`] set to a directory of decompiled Java source files.
//!
//! The tree layout follows the mapped class names (`pkg/Outer.java`,
//! `pkg/Outer$Inner.java`), and source text is rewritten through a small lexer
//! that keeps strings, character literals and comments verbatim. Qualified
//! class references (including `Outer$Inner` and dotted inner aliases) are
//! matched longest-prefix; member identifiers are renamed only when every row
//! carrying that obfuscated name agrees on one target. Disagreements are
//! reported as ambiguous and left untouched.
//!
//! Everything is bounded and deterministic: directory walks are depth- and
//! entry-capped, files are sorted, and the rename report is a stable JSON
//! document with old -> new paths and per-identifier counts.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

use crate::mappings::{detect_format, MappingFormat, Mappings};

const MAX_DIR_DEPTH: usize = 64;
const MAX_DIR_ENTRIES: usize = 1_000_000;
const MAX_SOURCE_BYTES: u64 = 64 << 20;

/// Everything that can go wrong while remapping a source tree.
#[derive(Debug)]
pub enum SrcmapError {
    Io(std::io::Error),
    Limit(String),
    Mapping(String),
}

impl fmt::Display for SrcmapError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SrcmapError::Io(e) => write!(f, "{e}"),
            SrcmapError::Limit(m) => write!(f, "limit: {m}"),
            SrcmapError::Mapping(m) => write!(f, "mapping: {m}"),
        }
    }
}

impl std::error::Error for SrcmapError {}

impl From<std::io::Error> for SrcmapError {
    fn from(e: std::io::Error) -> Self {
        SrcmapError::Io(e)
    }
}

pub type SrcmapResult<T> = Result<T, SrcmapError>;

/// One old -> new path pair in the report.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileRename {
    pub old: String,
    pub new: String,
    pub renamed: bool,
    pub identifiers_renamed: usize,
}

/// How often one obfuscated identifier was rewritten and what it became.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IdentifierStat {
    pub new: String,
    pub count: usize,
}

/// A member name whose mapping rows disagree; it was left unchanged.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AmbiguousMember {
    pub name: String,
    pub candidates: Vec<String>,
    pub occurrences: usize,
}

/// Result of one source-tree remap, also serialised as the `--report` JSON.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SrcmapReport {
    pub dry_run: bool,
    pub files_read: usize,
    pub files_written: usize,
    pub files_renamed: usize,
    pub collisions: usize,
    pub file_renames: Vec<FileRename>,
    pub identifiers: BTreeMap<String, IdentifierStat>,
    pub ambiguous: Vec<AmbiguousMember>,
}

// ------------------------------------------------------------------ context

struct RewriteContext {
    /// Dotted source spelling -> mapped dotted spelling (keeps `$` for inners).
    class_lookup: HashMap<String, String>,
    /// Unqualified simple class name -> mapped simple name.
    simple_class: HashMap<String, String>,
    /// Dotted package prefix -> mapped package prefix.
    package_map: HashMap<String, String>,
    /// Member identifier -> mapped identifier, only when globally unique.
    member_map: HashMap<String, String>,
    /// Member identifier -> candidate targets when rows disagree.
    ambiguous: BTreeMap<String, Vec<String>>,
}

impl RewriteContext {
    fn build(mappings: &Mappings) -> Self {
        let mut class_lookup = HashMap::new();
        let mut package_candidates: HashMap<String, BTreeSet<String>> = HashMap::new();
        let mut simple_candidates: HashMap<String, BTreeSet<String>> = HashMap::new();
        let mut inner_simple_candidates: HashMap<String, BTreeSet<String>> = HashMap::new();

        for (obf, named) in mappings.classes() {
            let obf_dotted = obf.replace('/', ".");
            let named_dotted = named.replace('/', ".");
            class_lookup.entry(obf_dotted.clone()).or_insert_with(|| named_dotted.clone());
            if obf_dotted.contains('$') {
                // `a.b$c` is also written `a.b.c` in decompiled source.
                let alias = obf_dotted.replace('$', ".");
                class_lookup.entry(alias).or_insert_with(|| named_dotted.clone());
            }

            let (obf_pkg, obf_file) = split_package(obf);
            let (named_pkg, named_file) = split_package(named);
            if !obf_pkg.is_empty() || !named_pkg.is_empty() {
                package_candidates
                    .entry(obf_pkg.replace('/', "."))
                    .or_default()
                    .insert(named_pkg.replace('/', "."));
            }

            let obf_simple = obf_file;
            let named_simple = named_file;
            if obf_simple != named_simple {
                simple_candidates
                    .entry(obf_simple.to_string())
                    .or_default()
                    .insert(named_simple.to_string());
            }
            if let Some(at) = obf_simple.rfind('$') {
                let inner_obf = &obf_simple[at + 1..];
                let inner_named = named_simple
                    .rfind('$')
                    .map(|i| &named_simple[i + 1..])
                    .unwrap_or(named_simple);
                if !inner_obf.is_empty() && inner_obf != inner_named {
                    inner_simple_candidates
                        .entry(inner_obf.to_string())
                        .or_default()
                        .insert(inner_named.to_string());
                }
            }
        }

        let mut package_map = HashMap::new();
        for (obf, targets) in package_candidates {
            if targets.len() == 1 {
                if let Some(target) = targets.into_iter().next() {
                    if target != obf {
                        package_map.insert(obf, target);
                    }
                }
            }
        }

        let mut simple_class = HashMap::new();
        for (obf, targets) in simple_candidates {
            if targets.len() == 1 {
                if let Some(target) = targets.into_iter().next() {
                    simple_class.insert(obf, target);
                }
            }
        }
        for (obf, targets) in inner_simple_candidates {
            // An explicit top-level simple name wins over an inner short name.
            if targets.len() == 1 && !simple_class.contains_key(&obf) {
                if let Some(target) = targets.into_iter().next() {
                    simple_class.insert(obf, target);
                }
            }
        }

        // Collect every member row across owners. A name is usable only when
        // all owners and overloads map it to the same target.
        let mut member_targets: HashMap<String, BTreeSet<String>> = HashMap::new();
        for owner in mappings.classes().keys() {
            if let Some(fields) = mappings.fields_of(owner) {
                for (name, entry) in fields {
                    member_targets
                        .entry(name.clone())
                        .or_default()
                        .insert(entry.named.clone());
                }
            }
            if let Some(methods) = mappings.methods_of(owner) {
                for ((name, _descriptor), named) in methods {
                    member_targets
                        .entry(name.clone())
                        .or_default()
                        .insert(named.clone());
                }
            }
        }
        let mut member_map = HashMap::new();
        let mut ambiguous = BTreeMap::new();
        for (name, targets) in member_targets {
            if targets.len() == 1 {
                if let Some(target) = targets.iter().next() {
                    if target != &name {
                        member_map.insert(name, target.clone());
                    }
                }
            } else {
                ambiguous.insert(name, targets.into_iter().collect());
            }
        }

        Self {
            class_lookup,
            simple_class,
            package_map,
            member_map,
            ambiguous,
        }
    }
}

fn split_package(internal: &str) -> (&str, &str) {
    match internal.rfind('/') {
        Some(at) => (&internal[..at], &internal[at + 1..]),
        None => ("", internal),
    }
}

// ------------------------------------------------------------------ lexer

enum Segment {
    Code(String),
    Other(String),
}

fn split_segments(source: &str) -> Vec<Segment> {
    let bytes = source.as_bytes();
    let mut segments = Vec::new();
    let mut code = String::new();
    let mut i = 0usize;
    while i < bytes.len() {
        let b = bytes[i];
        if b == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'/' {
            if !code.is_empty() {
                segments.push(Segment::Code(std::mem::take(&mut code)));
            }
            let start = i;
            while i < bytes.len() && bytes[i] != b'\n' {
                i += 1;
            }
            segments.push(Segment::Other(source[start..i].to_string()));
        } else if b == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'*' {
            if !code.is_empty() {
                segments.push(Segment::Code(std::mem::take(&mut code)));
            }
            let start = i;
            i += 2;
            while i + 1 < bytes.len() && !(bytes[i] == b'*' && bytes[i + 1] == b'/') {
                i += 1;
            }
            i = (i + 2).min(bytes.len());
            segments.push(Segment::Other(source[start..i].to_string()));
        } else if b == b'"' || b == b'\'' {
            if !code.is_empty() {
                segments.push(Segment::Code(std::mem::take(&mut code)));
            }
            let quote = b;
            let start = i;
            if quote == b'"' && i + 2 < bytes.len() && bytes[i + 1] == b'"' && bytes[i + 2] == b'"' {
                // Text block: runs to the next unescaped triple quote.
                i += 3;
                while i + 2 < bytes.len() {
                    if bytes[i] == b'\\' {
                        i += 2;
                        continue;
                    }
                    if bytes[i] == b'"' && bytes[i + 1] == b'"' && bytes[i + 2] == b'"' {
                        i += 3;
                        break;
                    }
                    i += 1;
                }
                if i + 2 >= bytes.len() && !source[start..].ends_with("\"\"\"") {
                    i = bytes.len();
                }
            } else {
                i += 1;
                while i < bytes.len() {
                    if bytes[i] == b'\\' {
                        i += 2;
                        continue;
                    }
                    if bytes[i] == quote {
                        i += 1;
                        break;
                    }
                    if bytes[i] == b'\n' && quote == b'\'' {
                        // Unterminated char literal; fail safe at the line end.
                        break;
                    }
                    i += 1;
                }
                i = i.min(bytes.len());
            }
            segments.push(Segment::Other(source[start..i].to_string()));
        } else {
            let ch = source[i..].chars().next().unwrap();
            code.push(ch);
            i += ch.len_utf8();
        }
    }
    if !code.is_empty() {
        segments.push(Segment::Code(code));
    }
    segments
}

#[derive(Clone)]
struct Tok {
    text: String,
    ident: bool,
}

fn is_ident_start(c: char) -> bool {
    c.is_alphabetic() || c == '_' || c == '$'
}

fn is_ident_part(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || c == '$'
}

fn tokenize(code: &str) -> Vec<Tok> {
    let mut out = Vec::new();
    let mut chars = code.chars().peekable();
    while let Some(c) = chars.next() {
        if is_ident_start(c) {
            let mut text = String::new();
            text.push(c);
            while let Some(&n) = chars.peek() {
                if is_ident_part(n) {
                    text.push(n);
                    chars.next();
                } else {
                    break;
                }
            }
            out.push(Tok { text, ident: true });
        } else {
            out.push(Tok {
                text: c.to_string(),
                ident: false,
            });
        }
    }
    out
}

fn is_keyword(word: &str) -> bool {
    matches!(
        word,
        "abstract" | "assert" | "boolean" | "break" | "byte" | "case" | "catch" | "char"
            | "class" | "const" | "continue" | "default" | "do" | "double" | "else" | "enum"
            | "extends" | "final" | "finally" | "float" | "for" | "goto" | "if" | "implements"
            | "import" | "instanceof" | "int" | "interface" | "long" | "native" | "new"
            | "package" | "private" | "protected" | "public" | "return" | "short" | "static"
            | "strictfp" | "super" | "switch" | "synchronized" | "this" | "throw" | "throws"
            | "transient" | "try" | "void" | "volatile" | "while" | "true" | "false" | "null"
    )
}

/// A dotted identifier chain: `parts` joined by single `.` tokens, with the
/// token index one past the last identifier.
struct Chain {
    parts: Vec<String>,
    end: usize,
}

fn parse_chain(tokens: &[Tok], start: usize) -> Option<Chain> {
    if start >= tokens.len() || !tokens[start].ident {
        return None;
    }
    let mut parts = vec![tokens[start].text.clone()];
    let mut j = start;
    while j + 2 < tokens.len()
        && tokens[j + 1].text == "."
        && !tokens[j + 1].ident
        && tokens[j + 2].ident
    {
        parts.push(tokens[j + 2].text.clone());
        j += 2;
    }
    Some(Chain {
        parts,
        end: j + 1,
    })
}

struct RewriteStats {
    identifiers: BTreeMap<String, IdentifierStat>,
    ambiguous_hits: BTreeMap<String, usize>,
    renamed: usize,
}

impl RewriteStats {
    fn new() -> Self {
        Self {
            identifiers: BTreeMap::new(),
            ambiguous_hits: BTreeMap::new(),
            renamed: 0,
        }
    }

    fn record(&mut self, old: &str, new: &str) {
        self.renamed += 1;
        let entry = self
            .identifiers
            .entry(old.to_string())
            .or_insert_with(|| IdentifierStat {
                new: new.to_string(),
                count: 0,
            });
        entry.count += 1;
    }

    fn record_ambiguous(&mut self, name: &str) {
        *self.ambiguous_hits.entry(name.to_string()).or_insert(0) += 1;
    }
}

fn rewrite_code(code: &str, ctx: &RewriteContext, stats: &mut RewriteStats) -> String {
    let tokens = tokenize(code);
    let mut out = String::with_capacity(code.len());
    let mut i = 0usize;
    while i < tokens.len() {
        let tok = &tokens[i];
        if tok.ident && (tok.text == "package" || tok.text == "import") {
            let is_package = tok.text == "package";
            out.push_str(&tok.text);
            let mut j = i + 1;
            while j < tokens.len() && !tokens[j].ident && tokens[j].text.chars().all(char::is_whitespace) {
                out.push_str(&tokens[j].text);
                j += 1;
            }
            let mut is_static = false;
            if !is_package && j < tokens.len() && tokens[j].ident && tokens[j].text == "static" {
                is_static = true;
                out.push_str(&tokens[j].text);
                j += 1;
                while j < tokens.len() && !tokens[j].ident && tokens[j].text.chars().all(char::is_whitespace) {
                    out.push_str(&tokens[j].text);
                    j += 1;
                }
            }
            if let Some(chain) = parse_chain(&tokens, j) {
                let full = chain.parts.join(".");
                let replacement = if is_package {
                    ctx.package_map.get(&full).cloned()
                } else if is_static {
                    // `import static pkg.Class.member;` — map the class part and
                    // rewrite the member only when it is globally unique.
                    if chain.parts.len() >= 2 {
                        let class_part = chain.parts[..chain.parts.len() - 1].join(".");
                        let member = chain.parts.last().unwrap();
                        let mapped_class = ctx
                            .class_lookup
                            .get(&class_part)
                            .cloned()
                            .or_else(|| ctx.package_map.get(&class_part).cloned());
                        mapped_class.map(|c| {
                            let mapped_member = ctx.member_map.get(member).cloned().unwrap_or_else(|| member.clone());
                            if let Some(new) = ctx.member_map.get(member) {
                                stats.record(member, new);
                            } else if ctx.ambiguous.contains_key(member) {
                                stats.record_ambiguous(member);
                            }
                            format!("{c}.{mapped_member}")
                        })
                    } else {
                        None
                    }
                } else if let Some(mapped) = ctx.class_lookup.get(&full) {
                    stats.record(&full, mapped);
                    Some(mapped.clone())
                } else if ctx.package_map.contains_key(&full) {
                    ctx.package_map.get(&full).cloned()
                } else {
                    None
                };
                if let Some(mapped) = replacement {
                    out.push_str(&mapped);
                } else {
                    out.push_str(&full);
                }
                i = chain.end;
                continue;
            }
            i += 1;
            continue;
        }

        if tok.ident && !is_keyword(&tok.text) {
            if let Some(chain) = parse_chain(&tokens, i) {
                // Longest prefix that is a mapped class name.
                let mut matched: Option<(usize, String)> = None;
                for k in (1..=chain.parts.len()).rev() {
                    let candidate = chain.parts[..k].join(".");
                    if let Some(target) = ctx.class_lookup.get(&candidate) {
                        matched = Some((k, target.clone()));
                        break;
                    }
                }
                if let Some((k, target)) = matched {
                    let old = chain.parts[..k].join(".");
                    stats.record(&old, &target);
                    out.push_str(&target);
                    i += 2 * (k - 1) + 1;
                    continue;
                }
                if chain.parts.len() == 1 {
                    if let Some(target) = ctx.simple_class.get(&tok.text) {
                        stats.record(&tok.text, target);
                        out.push_str(target);
                        i += 1;
                        continue;
                    }
                }
            }
            if let Some(target) = ctx.member_map.get(&tok.text) {
                stats.record(&tok.text, target);
                out.push_str(target);
                i += 1;
                continue;
            }
            if ctx.ambiguous.contains_key(&tok.text) {
                stats.record_ambiguous(&tok.text);
            }
        }
        out.push_str(&tok.text);
        i += 1;
    }
    out
}

fn rewrite_source(source: &str, ctx: &RewriteContext) -> (String, RewriteStats) {
    let mut stats = RewriteStats::new();
    let mut out = String::with_capacity(source.len());
    for segment in split_segments(source) {
        match segment {
            Segment::Code(code) => out.push_str(&rewrite_code(&code, ctx, &mut stats)),
            Segment::Other(text) => out.push_str(&text),
        }
    }
    (out, stats)
}

// ------------------------------------------------------------------ directory

fn collect_files(
    root: &Path,
    directory: &Path,
    depth: usize,
    out: &mut Vec<(PathBuf, PathBuf)>,
) -> SrcmapResult<()> {
    if depth > MAX_DIR_DEPTH {
        return Err(SrcmapError::Limit(format!(
            "directory nesting exceeds {MAX_DIR_DEPTH}"
        )));
    }
    let mut entries: Vec<_> = fs::read_dir(directory)?.collect::<Result<_, _>>()?;
    entries.sort_by_key(|entry| entry.file_name());
    for entry in entries {
        let path = entry.path();
        let file_type = entry.file_type()?;
        if file_type.is_dir() {
            collect_files(root, &path, depth + 1, out)?;
        } else if file_type.is_file() {
            if out.len() >= MAX_DIR_ENTRIES {
                return Err(SrcmapError::Limit(format!(
                    "directory has more than {MAX_DIR_ENTRIES} files"
                )));
            }
            let relative = path
                .strip_prefix(root)
                .map_err(|_| SrcmapError::Limit("walked outside its root".into()))?
                .to_path_buf();
            out.push((path, relative));
        }
    }
    Ok(())
}

fn rel_string(relative: &Path) -> String {
    relative
        .components()
        .map(|c| c.as_os_str().to_string_lossy().into_owned())
        .collect::<Vec<_>>()
        .join("/")
}

fn is_java(relative: &Path) -> bool {
    relative
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.eq_ignore_ascii_case("java"))
        .unwrap_or(false)
}

/// Maps a `.java` relative path to its output path.
fn mapped_java_path(relative: &Path, ctx: &RewriteContext, mappings: &Mappings) -> String {
    let rel = rel_string(relative);
    let stem = rel.strip_suffix(".java").or_else(|| rel.strip_suffix(".JAVA")).unwrap_or(&rel);
    let internal = stem.replace('\\', "/");
    let mapped = mappings.map_class(&internal);
    if mapped != internal {
        return format!("{mapped}.java");
    }
    // Unmapped class in a package that moved with its siblings.
    let (pkg, file) = split_package(&internal);
    if let Some(mapped_pkg) = ctx.package_map.get(&pkg.replace('/', ".")) {
        if mapped_pkg.is_empty() {
            return format!("{file}.java");
        }
        return format!("{}/{file}.java", mapped_pkg.replace('.', "/"));
    }
    rel
}

/// Remaps a source tree from `input` into `output`. With `dry_run`, nothing is
/// written anywhere; the returned report is the same either way.
pub fn srcmap_directory(
    input: &Path,
    mappings: &Mappings,
    output: &Path,
    dry_run: bool,
) -> SrcmapResult<SrcmapReport> {
    if !input.is_dir() {
        return Err(SrcmapError::Io(std::io::Error::new(
            std::io::ErrorKind::NotFound,
            format!("{} is not a directory", input.display()),
        )));
    }
    let ctx = RewriteContext::build(mappings);
    let mut files = Vec::new();
    collect_files(input, input, 0, &mut files)?;
    files.sort_by(|a, b| a.1.cmp(&b.1));

    let mut report = SrcmapReport {
        dry_run,
        ..Default::default()
    };
    let mut written_paths: HashSet<String> = HashSet::new();
    let mut total_ambiguous: BTreeMap<String, usize> = BTreeMap::new();

    for (path, relative) in files {
        report.files_read += 1;
        let old_rel = rel_string(&relative);
        if is_java(&relative) {
            let new_rel = mapped_java_path(&relative, &ctx, mappings);
            let metadata = fs::metadata(&path)?;
            if metadata.len() > MAX_SOURCE_BYTES {
                return Err(SrcmapError::Limit(format!(
                    "{old_rel} exceeds {MAX_SOURCE_BYTES} bytes"
                )));
            }
            let source = fs::read_to_string(&path).map_err(|e| {
                SrcmapError::Io(std::io::Error::new(
                    e.kind(),
                    format!("{}: {e}", path.display()),
                ))
            })?;
            let (rewritten, stats) = rewrite_source(&source, &ctx);
            for (old, stat) in stats.identifiers {
                let entry = report
                    .identifiers
                    .entry(old.clone())
                    .or_insert_with(|| IdentifierStat {
                        new: stat.new.clone(),
                        count: 0,
                    });
                entry.count += stat.count;
            }
            for (name, count) in stats.ambiguous_hits {
                *total_ambiguous.entry(name).or_insert(0) += count;
            }
            let renamed = new_rel != old_rel;
            if renamed {
                report.files_renamed += 1;
            }
            let duplicate = !written_paths.insert(new_rel.clone());
            if duplicate {
                report.collisions += 1;
            } else if !dry_run {
                let destination = output.join(&new_rel);
                if let Some(parent) = destination.parent() {
                    fs::create_dir_all(parent)?;
                }
                fs::write(&destination, rewritten.as_bytes())?;
                report.files_written += 1;
            }
            report.file_renames.push(FileRename {
                old: old_rel,
                new: new_rel,
                renamed,
                identifiers_renamed: stats.renamed,
            });
        } else {
            let new_rel = old_rel.clone();
            let duplicate = !written_paths.insert(new_rel.clone());
            if duplicate {
                report.collisions += 1;
            } else if !dry_run {
                let destination = output.join(&new_rel);
                if let Some(parent) = destination.parent() {
                    fs::create_dir_all(parent)?;
                }
                fs::copy(&path, &destination)?;
                report.files_written += 1;
            }
            report.file_renames.push(FileRename {
                old: old_rel.clone(),
                new: new_rel,
                renamed: false,
                identifiers_renamed: 0,
            });
        }
    }

    for (name, candidates) in &ctx.ambiguous {
        let occurrences = total_ambiguous.get(name).copied().unwrap_or(0);
        report.ambiguous.push(AmbiguousMember {
            name: name.clone(),
            candidates: candidates.clone(),
            occurrences,
        });
    }
    Ok(report)
}

// ------------------------------------------------------------------ JSON

fn json_string(value: &str) -> String {
    let mut out = String::with_capacity(value.len() + 2);
    out.push('"');
    for c in value.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// Renders the report as pretty-printed JSON (stable key order).
pub fn report_json(report: &SrcmapReport) -> String {
    let mut out = String::new();
    out.push_str("{\n");
    out.push_str(&format!("  \"dry_run\": {},\n", report.dry_run));
    out.push_str(&format!("  \"files_read\": {},\n", report.files_read));
    out.push_str(&format!("  \"files_written\": {},\n", report.files_written));
    out.push_str(&format!("  \"files_renamed\": {},\n", report.files_renamed));
    out.push_str(&format!("  \"collisions\": {},\n", report.collisions));
    out.push_str("  \"files\": [\n");
    for (i, file) in report.file_renames.iter().enumerate() {
        out.push_str(&format!(
            "    {{\"old\": {}, \"new\": {}, \"renamed\": {}, \"identifiers_renamed\": {}}}{}\n",
            json_string(&file.old),
            json_string(&file.new),
            file.renamed,
            file.identifiers_renamed,
            if i + 1 == report.file_renames.len() { "" } else { "," }
        ));
    }
    out.push_str("  ],\n");
    out.push_str("  \"identifiers\": {\n");
    let total = report.identifiers.len();
    for (i, (old, stat)) in report.identifiers.iter().enumerate() {
        out.push_str(&format!(
            "    {}: {{\"new\": {}, \"count\": {}}}{}\n",
            json_string(old),
            json_string(&stat.new),
            stat.count,
            if i + 1 == total { "" } else { "," }
        ));
    }
    out.push_str("  },\n");
    out.push_str("  \"ambiguous\": [\n");
    for (i, amb) in report.ambiguous.iter().enumerate() {
        let candidates = amb
            .candidates
            .iter()
            .map(|c| json_string(c))
            .collect::<Vec<_>>()
            .join(", ");
        out.push_str(&format!(
            "    {{\"name\": {}, \"candidates\": [{}], \"occurrences\": {}}}{}\n",
            json_string(&amb.name),
            candidates,
            amb.occurrences,
            if i + 1 == report.ambiguous.len() { "" } else { "," }
        ));
    }
    out.push_str("  ]\n");
    out.push_str("}\n");
    out
}

// ------------------------------------------------------------------ CLI

fn load_mappings(path: &Path) -> Result<Mappings, String> {
    let data = fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let detected = detect_format(path, &data);
    if detected == MappingFormat::Kin {
        return Mappings::from_kin_bytes(&data).map_err(|e| format!("{}: {e}", path.display()));
    }
    let text = std::str::from_utf8(&data)
        .map_err(|e| format!("{}: mapping file is not UTF-8: {e}", path.display()))?;
    Mappings::parse_text(text, detected).map_err(|e| format!("{}: {e}", path.display()))
}

pub fn run_cli(raw: &[String]) -> Result<(), String> {
    let mut positional = Vec::new();
    let mut out: Option<String> = None;
    let mut report_path: Option<String> = None;
    let mut dry_run = false;
    let mut i = 0;
    while i < raw.len() {
        match raw[i].as_str() {
            "--dry-run" => {
                dry_run = true;
                i += 1;
            }
            "--out" => {
                if i + 1 >= raw.len() {
                    return Err("--out needs a value".to_string());
                }
                out = Some(raw[i + 1].clone());
                i += 2;
            }
            "--report" => {
                if i + 1 >= raw.len() {
                    return Err("--report needs a value".to_string());
                }
                report_path = Some(raw[i + 1].clone());
                i += 2;
            }
            arg if arg.starts_with("--") => {
                return Err(format!("unknown flag {arg}"));
            }
            arg => {
                positional.push(arg.to_string());
                i += 1;
            }
        }
    }
    if positional.len() != 2 {
        return Err(
            "usage: ojbs-decomp srcmap <src-dir> <mappings.kin> --out <dir> [--report report.json] [--dry-run]"
                .to_string(),
        );
    }
    let out = out.ok_or_else(|| "srcmap needs --out <dir>".to_string())?;
    let input = PathBuf::from(&positional[0]);
    let mapping_path = PathBuf::from(&positional[1]);
    let output = PathBuf::from(&out);
    if !input.is_dir() {
        return Err(format!("{} is not a directory", input.display()));
    }
    let mappings = load_mappings(&mapping_path)?;
    let report = srcmap_directory(&input, &mappings, &output, dry_run)
        .map_err(|e| format!("{}", e))?;
    let json = report_json(&report);
    if dry_run {
        // Dry run writes nothing, including the report path: print instead.
        print!("{json}");
        eprintln!(
            "dry run: {} files read, {} would be renamed, {} identifiers, {} ambiguous",
            report.files_read,
            report.files_renamed,
            report.identifiers.values().map(|s| s.count).sum::<usize>(),
            report.ambiguous.len()
        );
        return Ok(());
    }
    if let Some(path) = report_path {
        fs::write(&path, &json).map_err(|e| format!("{path}: {e}"))?;
    }
    println!(
        "srcmapped {} files -> {} ({} renamed, {} collisions, {} identifiers, {} ambiguous)",
        report.files_read,
        output.display(),
        report.files_renamed,
        report.collisions,
        report.identifiers.values().map(|s| s.count).sum::<usize>(),
        report.ambiguous.len()
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lexer_keeps_strings_comments_and_chars_out_of_code() {
        let src = r#"package a.b; // a.b.C
class C { String s = "a.b.C"; char q = '"'; /* a.b.C */ }"#;
        let segments = split_segments(src);
        let code: String = segments
            .iter()
            .filter_map(|s| match s {
                Segment::Code(c) => Some(c.as_str()),
                _ => None,
            })
            .collect::<Vec<_>>()
            .join("");
        assert!(code.contains("package a.b;"));
        assert!(!code.contains("a.b.C"));
        let other: String = segments
            .iter()
            .filter_map(|s| match s {
                Segment::Other(c) => Some(c.as_str()),
                _ => None,
            })
            .collect::<Vec<_>>()
            .join("");
        assert!(other.contains("\"a.b.C\""));
        assert!(other.contains("// a.b.C"));
        assert!(other.contains("/* a.b.C */"));
    }
}
