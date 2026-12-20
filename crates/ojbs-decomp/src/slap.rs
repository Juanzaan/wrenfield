//! The SLAP `.mapping` corpus and precedence merges of name tables.
//!
//! Solar-MC/SLAP (2021 vintage) ships plain-text mapping files under
//! `mappings/com/lunar/**` in the classic MCP-ish shape:
//!
//! ```text
//! CLASS com/lunar/class_68 com/lunar/bridge/ItemStackBridge
//! \tFIELD field_272 SPEAR Lcom/lunar/class_68$class_1148;
//! \tMETHOD bridge$areItemsEqual (Lcom/lunar/class_68;)Z
//! \t\tARG 1 stack
//! \tCLASS class_1148 ItemStackType
//! ```
//!
//! `CLASS` rows open a class (the named column is optional), indented rows
//! belong to the innermost class, `ARG` rows belong to the method above them,
//! and nested `CLASS` rows are relative to their parent's obfuscated/named
//! prefixes. The file path carries the package the row lives in, and is used
//! as the named fallback when a class row names only its obfuscated side.
//!
//! [`SlapCorpus::to_mappings`] converts the corpus into the crate's
//! [`Mappings`] model, which writes TSRG, Tiny and SRG (`.kin` stays an input
//! format; [`Mappings::render`] documents that). [`merge_with_precedence`]
//! folds several mapping sets together with the house policy:
//! installed-build evidence first, then the current maps, then SLAP's 2021
//! names - every disagreement is reported instead of silently replaced.
//!
//! Parsing is bounded and fail-closed: a file that does not match the grammar
//! is an error naming the file and line, never a partial map.

use std::collections::BTreeMap;
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

use crate::mappings::{Clash, ClashKind, Mappings};

/// Files are read whole; this keeps a hostile corpus from doing it.
const MAX_SLAP_FILE_BYTES: usize = 64 << 20;
const MAX_SLAP_FILES: usize = 1_000_000;
const MAX_SLAP_ROWS: usize = 2_000_000;
const MAX_SLAP_DEPTH: usize = 64;
const MAX_DIR_DEPTH: usize = 64;

/// Everything that can go wrong while reading a SLAP corpus or merging sets.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SlapError {
    Io(String),
    Format {
        file: String,
        line: usize,
        message: String,
    },
    Limit(String),
}

impl fmt::Display for SlapError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SlapError::Io(message) => write!(f, "{message}"),
            SlapError::Format {
                file,
                line,
                message,
            } => write!(f, "{file}:{line}: {message}"),
            SlapError::Limit(message) => write!(f, "limit: {message}"),
        }
    }
}

impl std::error::Error for SlapError {}

impl From<std::io::Error> for SlapError {
    fn from(error: std::io::Error) -> Self {
        SlapError::Io(error.to_string())
    }
}

pub type SlapResult<T> = Result<T, SlapError>;

fn format_error(file: &str, line: usize, message: impl Into<String>) -> SlapError {
    SlapError::Format {
        file: file.to_string(),
        line,
        message: message.into(),
    }
}

// ------------------------------------------------------------------ model

/// One `ARG` row: a local-variable slot and the name SLAP gives it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SlapArg {
    pub index: u16,
    pub name: String,
}

/// One `FIELD` or `METHOD` row. `named` is absent when the row only names the
/// obfuscated member, and `args` is only ever filled for methods.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SlapMember {
    pub obf: String,
    pub named: Option<String>,
    pub descriptor: String,
    pub args: Vec<SlapArg>,
}

/// One class record. `obf`/`named` are fully qualified internal names;
/// nested records are relative in the file and absolute here.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SlapClass {
    pub obf: String,
    pub named: Option<String>,
    /// Package path the mapping file lives in (`com/lunar/bridge`).
    pub package: String,
    pub fields: Vec<SlapMember>,
    pub methods: Vec<SlapMember>,
    pub inner: Vec<SlapClass>,
}

/// A parsed SLAP mapping tree.
#[derive(Debug, Clone, Default)]
pub struct SlapCorpus {
    classes: Vec<SlapClass>,
    files: usize,
    rows: usize,
    unnamed_rows: usize,
}

/// Which member rows a conversion keeps.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SlapMemberPolicy {
    /// Every row that carries a named column.
    All,
    /// Only `bridge$...` members - Lunar's stable bridge namespace, the one
    /// member vocabulary the 2021 table shares with the current corpus.
    /// SLAP-local `field_`/`method_` names and inherited JVM names
    /// (`values`, `equals`) never appear in the corpus and would either be
    /// inert or, worse, rename ordinary identifiers.
    BridgeNamespace,
}

impl SlapMemberPolicy {
    fn accepts(self, obf: &str) -> bool {
        match self {
            SlapMemberPolicy::All => true,
            SlapMemberPolicy::BridgeNamespace => obf.starts_with("bridge$"),
        }
    }
}

impl SlapCorpus {
    /// Parses a set of `(relative path, text)` mapping files.
    pub fn parse_files(files: &[(String, String)]) -> SlapResult<Self> {
        let mut corpus = SlapCorpus::default();
        for (relative, text) in files {
            if corpus.files >= MAX_SLAP_FILES {
                return Err(SlapError::Limit(format!(
                    "more than {MAX_SLAP_FILES} mapping files"
                )));
            }
            if text.len() > MAX_SLAP_FILE_BYTES {
                return Err(SlapError::Limit(format!(
                    "{relative} is {} bytes, limit is {MAX_SLAP_FILE_BYTES}",
                    text.len()
                )));
            }
            parse_file(relative, text, &mut corpus)?;
            corpus.files += 1;
        }
        Ok(corpus)
    }

    /// Walks `root` for `*.mapping` files. A leading `mappings/` path segment
    /// is dropped so both the repository root and the mappings directory work.
    pub fn parse_dir(root: &Path) -> SlapResult<Self> {
        let mut paths = Vec::new();
        collect_mapping_files(root, 0, &mut paths)?;
        paths.sort();
        let mut files = Vec::with_capacity(paths.len());
        for path in paths {
            let relative = path
                .strip_prefix(root)
                .map_err(|_| SlapError::Limit("walked outside its root".into()))?
                .components()
                .map(|c| c.as_os_str().to_string_lossy().into_owned())
                .collect::<Vec<_>>()
                .join("/");
            let text = fs::read_to_string(&path).map_err(|e| SlapError::Io(format!("{}: {e}", path.display())))?;
            files.push((relative, text));
        }
        Self::parse_files(&files)
    }

    pub fn classes(&self) -> &[SlapClass] {
        &self.classes
    }

    pub fn files(&self) -> usize {
        self.files
    }

    pub fn rows(&self) -> usize {
        self.rows
    }

    /// Member rows that carry no named column (nothing to rename).
    pub fn unnamed_rows(&self) -> usize {
        self.unnamed_rows
    }

    /// Every class record, nested ones included.
    pub fn class_count(&self) -> usize {
        fn count(class: &SlapClass) -> usize {
            1 + class.inner.iter().map(count).sum::<usize>()
        }
        self.classes.iter().map(count).sum()
    }

    pub fn named_class_count(&self) -> usize {
        fn count(class: &SlapClass) -> usize {
            usize::from(class.named.is_some()) + class.inner.iter().map(count).sum::<usize>()
        }
        self.classes.iter().map(count).sum()
    }

    pub fn field_count(&self) -> usize {
        fn count(class: &SlapClass) -> usize {
            class.fields.len() + class.inner.iter().map(count).sum::<usize>()
        }
        self.classes.iter().map(count).sum()
    }

    pub fn method_count(&self) -> usize {
        fn count(class: &SlapClass) -> usize {
            class.methods.len() + class.inner.iter().map(count).sum::<usize>()
        }
        self.classes.iter().map(count).sum()
    }

    pub fn arg_count(&self) -> usize {
        fn count(class: &SlapClass) -> usize {
            class.methods.iter().map(|m| m.args.len()).sum::<usize>()
                + class.inner.iter().map(count).sum::<usize>()
        }
        self.classes.iter().map(count).sum()
    }

    /// Converts every named row into a [`Mappings`] set.
    pub fn to_mappings(&self) -> Mappings {
        self.to_mappings_with(SlapMemberPolicy::All)
    }

    /// Converts the corpus, keeping only the member rows `policy` accepts.
    pub fn to_mappings_with(&self, policy: SlapMemberPolicy) -> Mappings {
        let mut mappings = Mappings::new();
        for class in &self.classes {
            collect_class(class, policy, &mut mappings);
        }
        mappings
    }

    /// The corpus as TSRG - the crate's native text mapping output.
    pub fn to_tsrg(&self) -> String {
        self.to_mappings().to_tsrg()
    }
}

fn collect_class(class: &SlapClass, policy: SlapMemberPolicy, mappings: &mut Mappings) {
    if let Some(named) = &class.named {
        mappings.add_class(&class.obf, named);
    }
    for field in &class.fields {
        if let Some(named) = &field.named {
            if policy.accepts(&field.obf) {
                mappings.add_field(&class.obf, &field.obf, &field.descriptor, named);
            }
        }
    }
    for method in &class.methods {
        if let Some(named) = &method.named {
            if policy.accepts(&method.obf) {
                mappings.add_method(&class.obf, &method.obf, &method.descriptor, named);
            }
        }
    }
    for inner in &class.inner {
        collect_class(inner, policy, mappings);
    }
}

// ------------------------------------------------------------------ parse

fn collect_mapping_files(
    directory: &Path,
    depth: usize,
    out: &mut Vec<PathBuf>,
) -> SlapResult<()> {
    if depth > MAX_DIR_DEPTH {
        return Err(SlapError::Limit(format!(
            "directory nesting exceeds {MAX_DIR_DEPTH}"
        )));
    }
    let mut entries: Vec<_> = fs::read_dir(directory)?.collect::<Result<_, _>>()?;
    entries.sort_by_key(|entry| entry.file_name());
    for entry in entries {
        let path = entry.path();
        let file_type = entry.file_type()?;
        if file_type.is_dir() {
            collect_mapping_files(&path, depth + 1, out)?;
        } else if file_type.is_file()
            && path
                .extension()
                .and_then(|e| e.to_str())
                .map(|e| e.eq_ignore_ascii_case("mapping"))
                .unwrap_or(false)
        {
            if out.len() >= MAX_SLAP_FILES {
                return Err(SlapError::Limit(format!(
                    "more than {MAX_SLAP_FILES} mapping files"
                )));
            }
            out.push(path);
        }
    }
    Ok(())
}

/// The class a mapping file path stands for: `.../mappings/com/lunar/bridge/
/// ItemStackBridge.mapping` -> `com/lunar/bridge/ItemStackBridge`.
fn path_class(relative: &str) -> String {
    let stem = relative
        .strip_suffix(".mapping")
        .or_else(|| relative.strip_suffix(".MAPPING"))
        .unwrap_or(relative);
    let mut parts: Vec<&str> = stem.split('/').collect();
    if parts.first() == Some(&"mappings") {
        parts.remove(0);
    }
    parts.join("/")
}

fn path_package(relative: &str) -> String {
    let class = path_class(relative);
    match class.rfind('/') {
        Some(at) => class[..at].to_string(),
        None => String::new(),
    }
}

fn leaf(name: &str) -> &str {
    name.rsplit('/').next().unwrap_or(name)
}

fn parse_file(relative: &str, text: &str, corpus: &mut SlapCorpus) -> SlapResult<()> {
    let package = path_package(relative);
    let file_class = path_class(relative);
    let mut stack: Vec<SlapClass> = Vec::new();
    let mut roots: Vec<SlapClass> = Vec::new();

    for (index, raw) in text.lines().enumerate() {
        let line_no = index + 1;
        if raw.trim().is_empty() {
            continue;
        }
        corpus.rows += 1;
        if corpus.rows > MAX_SLAP_ROWS {
            return Err(SlapError::Limit(format!(
                "more than {MAX_SLAP_ROWS} mapping rows"
            )));
        }
        let depth = raw.len() - raw.trim_start_matches('\t').len();
        if depth > MAX_SLAP_DEPTH {
            return Err(SlapError::Limit(format!(
                "{relative}:{line_no}: indentation exceeds {MAX_SLAP_DEPTH}"
            )));
        }
        let body = &raw[depth..];
        if body.starts_with(' ') {
            return Err(format_error(relative, line_no, "indentation must be tabs"));
        }
        let parts: Vec<&str> = body.split_whitespace().collect();
        let Some(kind) = parts.first().copied() else {
            continue;
        };

        if kind == "CLASS" {
            if parts.len() < 2 || parts.len() > 3 {
                return Err(format_error(
                    relative,
                    line_no,
                    format!("CLASS needs 2 or 3 columns, got {}", parts.len()),
                ));
            }
            while stack.len() > depth {
                let finished = stack.pop().expect("stack length checked");
                match stack.last_mut() {
                    Some(parent) => parent.inner.push(finished),
                    None => roots.push(finished),
                }
            }
            if stack.len() != depth {
                return Err(format_error(
                    relative,
                    line_no,
                    format!("CLASS at depth {depth} has no enclosing class"),
                ));
            }
            let named_token = parts.get(2).copied();
            let class = match stack.last() {
                None => {
                    let obf = parts[1].to_string();
                    let mut named = named_token.map(str::to_string);
                    if named.is_none() && leaf(&file_class) != leaf(&obf) {
                        // The file path is the named view when it differs from
                        // the obfuscated leaf.
                        named = Some(file_class.clone());
                    }
                    SlapClass {
                        obf,
                        named,
                        package: package.clone(),
                        fields: Vec::new(),
                        methods: Vec::new(),
                        inner: Vec::new(),
                    }
                }
                Some(parent) => {
                    let obf = format!("{}${}", parent.obf, parts[1]);
                    let named = match (parent.named.as_deref(), named_token) {
                        (Some(prefix), Some(name)) => Some(format!("{prefix}${name}")),
                        (None, Some(name)) => Some(name.to_string()),
                        (_, None) => None,
                    };
                    SlapClass {
                        obf,
                        named,
                        package: package.clone(),
                        fields: Vec::new(),
                        methods: Vec::new(),
                        inner: Vec::new(),
                    }
                }
            };
            stack.push(class);
            continue;
        }

        let Some(owner) = stack.last_mut() else {
            return Err(format_error(
                relative,
                line_no,
                format!("{kind} row before any CLASS row"),
            ));
        };

        match kind {
            "FIELD" => {
                if parts.len() < 3 || parts.len() > 4 {
                    return Err(format_error(
                        relative,
                        line_no,
                        format!("FIELD needs 3 or 4 columns, got {}", parts.len()),
                    ));
                }
                let descriptor = parts[parts.len() - 1];
                if descriptor.starts_with('(') {
                    return Err(format_error(
                        relative,
                        line_no,
                        "FIELD descriptor is a method descriptor",
                    ));
                }
                let named = if parts.len() == 4 {
                    Some(parts[2].to_string())
                } else {
                    None
                };
                if named.is_none() {
                    corpus.unnamed_rows += 1;
                }
                owner.fields.push(SlapMember {
                    obf: parts[1].to_string(),
                    named,
                    descriptor: descriptor.to_string(),
                    args: Vec::new(),
                });
            }
            "METHOD" => {
                if parts.len() < 3 || parts.len() > 4 {
                    return Err(format_error(
                        relative,
                        line_no,
                        format!("METHOD needs 3 or 4 columns, got {}", parts.len()),
                    ));
                }
                let descriptor = parts[parts.len() - 1];
                if !descriptor.starts_with('(') {
                    return Err(format_error(
                        relative,
                        line_no,
                        "METHOD descriptor must start with '('",
                    ));
                }
                let named = if parts.len() == 4 {
                    Some(parts[2].to_string())
                } else {
                    None
                };
                if named.is_none() {
                    corpus.unnamed_rows += 1;
                }
                owner.methods.push(SlapMember {
                    obf: parts[1].to_string(),
                    named,
                    descriptor: descriptor.to_string(),
                    args: Vec::new(),
                });
            }
            "ARG" => {
                if parts.len() < 3 {
                    return Err(format_error(
                        relative,
                        line_no,
                        "ARG needs an index and a name",
                    ));
                }
                let index: u16 = parts[1].parse().map_err(|_| {
                    format_error(relative, line_no, format!("ARG index {:?} is not a u16", parts[1]))
                })?;
                let Some(method) = owner.methods.last_mut() else {
                    return Err(format_error(
                        relative,
                        line_no,
                        "ARG row before any METHOD row",
                    ));
                };
                method.args.push(SlapArg {
                    index,
                    name: parts[2..].join(" "),
                });
            }
            other => {
                return Err(format_error(
                    relative,
                    line_no,
                    format!("unknown row kind {other:?}"),
                ))
            }
        }
    }

    while let Some(finished) = stack.pop() {
        match stack.last_mut() {
            Some(parent) => parent.inner.push(finished),
            None => roots.push(finished),
        }
    }
    corpus.classes.extend(roots);
    Ok(())
}

// ------------------------------------------------------------------ merge

/// Where a name table came from, best evidence first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Precedence {
    /// Names read off the installed build itself (its classes, its mapping jar).
    InstalledBuild,
    /// The transferred map for the current corpus (`.kin`, TSRG of the same).
    CurrentMap,
    /// SLAP's 2021 names.
    SlapVintage,
}

impl Precedence {
    pub fn label(self) -> &'static str {
        match self {
            Precedence::InstalledBuild => "installed-build",
            Precedence::CurrentMap => "current-map",
            Precedence::SlapVintage => "slap-vintage",
        }
    }
}

/// One labeled mapping set handed to [`merge_with_precedence`].
#[derive(Debug, Clone, Copy)]
pub struct MergeSource<'a> {
    pub label: &'a str,
    pub precedence: Precedence,
    pub mappings: &'a Mappings,
}

/// What a reported disagreement is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MergeKind {
    Class,
    Field,
    Method,
}

impl MergeKind {
    pub fn label(self) -> &'static str {
        match self {
            MergeKind::Class => "class",
            MergeKind::Field => "field",
            MergeKind::Method => "method",
        }
    }
}

/// One key claimed by two sources with different values. The higher
/// precedence source is kept; both sides are named here.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MergeConflict {
    pub kind: MergeKind,
    pub key: String,
    pub kept_source: String,
    pub kept: String,
    pub dropped_source: String,
    pub dropped: String,
}

/// Per-source row counts, as seen by the merge.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MergeSourceCounts {
    pub label: String,
    pub precedence: Precedence,
    pub classes: usize,
    pub fields: usize,
    pub methods: usize,
}

/// Two obfuscated classes claiming the same named class.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NamedCollision {
    pub named: String,
    pub keys: Vec<String>,
}

/// The merge's paper trail: what each source contributed, what agreed, and
/// every disagreement.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MergeReport {
    pub sources: Vec<MergeSourceCounts>,
    pub agreements: usize,
    pub conflicts: Vec<MergeConflict>,
    /// Owner-independent member clashes the merged set carries; these are
    /// the names `srcmap` will refuse to rewrite.
    pub global_member_clashes: Vec<Clash>,
    pub named_collisions: Vec<NamedCollision>,
}

/// A merged mapping set and its report.
#[derive(Debug, Clone)]
pub struct MergeOutcome {
    pub mappings: Mappings,
    pub report: MergeReport,
}

/// Folds `sources` together, highest precedence first. Ties keep the order
/// the sources were given in.
pub fn merge_with_precedence(sources: &[MergeSource<'_>]) -> MergeOutcome {
    let mut order: Vec<usize> = (0..sources.len()).collect();
    order.sort_by_key(|&index| sources[index].precedence);

    let mut out = Mappings::new();
    let mut class_claims: BTreeMap<String, (String, String)> = BTreeMap::new();
    let mut field_claims: BTreeMap<String, (String, String)> = BTreeMap::new();
    let mut method_claims: BTreeMap<String, (String, String)> = BTreeMap::new();
    // A named target is owned by exactly one obf key. A lower-precedence row
    // that would map a second class onto the same name is dropped and listed.
    let mut target_owner: BTreeMap<String, String> = BTreeMap::new();
    let mut collisions: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut report = MergeReport::default();

    for index in order {
        let source = &sources[index];
        let mut counts = MergeSourceCounts {
            label: source.label.to_string(),
            precedence: source.precedence,
            classes: 0,
            fields: 0,
            methods: 0,
        };
        for (obf, named) in source.mappings.classes() {
            counts.classes += 1;
            if let Some(owner) = target_owner.get(named) {
                if owner != obf {
                    let keys = collisions
                        .entry(named.clone())
                        .or_insert_with(|| vec![owner.clone()]);
                    if !keys.contains(obf) {
                        keys.push(obf.clone());
                    }
                    continue;
                }
            }
            if claim(
                &mut class_claims,
                obf.clone(),
                named.clone(),
                source.label,
                MergeKind::Class,
                &mut report,
            ) {
                target_owner.insert(named.clone(), obf.clone());
                out.add_class(obf, named);
            }
        }
        for owner in source.mappings.field_owners() {
            if let Some(fields) = source.mappings.fields_of(owner) {
                for (name, entry) in fields {
                    counts.fields += 1;
                    if claim(
                        &mut field_claims,
                        format!("{owner}/{name}"),
                        format!("{}:{}", entry.named, entry.descriptor),
                        source.label,
                        MergeKind::Field,
                        &mut report,
                    ) {
                        out.add_field(owner, name, &entry.descriptor, &entry.named);
                    }
                }
            }
        }
        for owner in source.mappings.method_owners() {
            if let Some(methods) = source.mappings.methods_of(owner) {
                for ((name, descriptor), named) in methods {
                    counts.methods += 1;
                    if claim(
                        &mut method_claims,
                        format!("{owner}/{name}{descriptor}"),
                        named.clone(),
                        source.label,
                        MergeKind::Method,
                        &mut report,
                    ) {
                        out.add_method(owner, name, descriptor, named);
                    }
                }
            }
        }
        report.sources.push(counts);
    }

    let mut by_named: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for (obf, named) in out.classes() {
        by_named.entry(named.clone()).or_default().push(obf.clone());
    }
    // The merged set resolves target collisions, so anything still shared is
    // a duplicate row, not a second class; the dropped keys are reported too.
    report.named_collisions = collisions
        .into_iter()
        .map(|(named, keys)| NamedCollision { named, keys })
        .chain(
            by_named
                .into_iter()
                .filter(|(_, keys)| keys.len() > 1)
                .map(|(named, keys)| NamedCollision { named, keys }),
        )
        .collect();
    report.global_member_clashes = out
        .clashes()
        .iter()
        .filter(|clash| {
            matches!(clash.kind, ClashKind::FieldGlobal | ClashKind::MethodGlobal)
        })
        .cloned()
        .collect();

    MergeOutcome {
        mappings: out,
        report,
    }
}

/// Records one key claim. Returns true when this source's row is the one the
/// merged set keeps (the key was free); agreements and disagreements are
/// recorded either way.
fn claim(
    claims: &mut BTreeMap<String, (String, String)>,
    key: String,
    value: String,
    source: &str,
    kind: MergeKind,
    report: &mut MergeReport,
) -> bool {
    match claims.get(&key) {
        None => {
            claims.insert(key, (source.to_string(), value));
            true
        }
        Some((_, kept)) if kept == &value => {
            report.agreements += 1;
            false
        }
        Some((kept_source, kept)) => {
            report.conflicts.push(MergeConflict {
                kind,
                key,
                kept_source: kept_source.clone(),
                kept: kept.clone(),
                dropped_source: source.to_string(),
                dropped: value,
            });
            false
        }
    }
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

/// Renders a merge report as pretty JSON (stable key order).
pub fn merge_report_json(report: &MergeReport) -> String {
    let mut out = String::new();
    out.push_str("{\n  \"sources\": [\n");
    for (i, source) in report.sources.iter().enumerate() {
        out.push_str(&format!(
            "    {{\"label\": {}, \"precedence\": {}, \"classes\": {}, \"fields\": {}, \"methods\": {}}}{}\n",
            json_string(&source.label),
            json_string(source.precedence.label()),
            source.classes,
            source.fields,
            source.methods,
            if i + 1 == report.sources.len() { "" } else { "," }
        ));
    }
    out.push_str("  ],\n");
    out.push_str(&format!("  \"agreements\": {},\n", report.agreements));
    out.push_str("  \"conflicts\": [\n");
    for (i, conflict) in report.conflicts.iter().enumerate() {
        out.push_str(&format!(
            "    {{\"kind\": {}, \"key\": {}, \"kept_source\": {}, \"kept\": {}, \"dropped_source\": {}, \"dropped\": {}}}{}\n",
            json_string(conflict.kind.label()),
            json_string(&conflict.key),
            json_string(&conflict.kept_source),
            json_string(&conflict.kept),
            json_string(&conflict.dropped_source),
            json_string(&conflict.dropped),
            if i + 1 == report.conflicts.len() { "" } else { "," }
        ));
    }
    out.push_str("  ],\n");
    out.push_str("  \"global_member_clashes\": [\n");
    for (i, clash) in report.global_member_clashes.iter().enumerate() {
        out.push_str(&format!(
            "    {{\"kind\": {}, \"key\": {}, \"first\": {}, \"second\": {}}}{}\n",
            json_string(clash.kind.label()),
            json_string(&clash.key),
            json_string(&clash.first),
            json_string(&clash.second),
            if i + 1 == report.global_member_clashes.len() { "" } else { "," }
        ));
    }
    out.push_str("  ],\n");
    out.push_str("  \"named_collisions\": [\n");
    for (i, collision) in report.named_collisions.iter().enumerate() {
        let keys = collision
            .keys
            .iter()
            .map(|k| json_string(k))
            .collect::<Vec<_>>()
            .join(", ");
        out.push_str(&format!(
            "    {{\"named\": {}, \"keys\": [{}]}}{}\n",
            json_string(&collision.named),
            keys,
            if i + 1 == report.named_collisions.len() { "" } else { "," }
        ));
    }
    out.push_str("  ]\n}\n");
    out
}

// ------------------------------------------------------------------ CLI

/// `ojbs-decomp slap <slap-root> --out <mappings.tsrg> [--installed FILE]...
/// [--current FILE]... [--report FILE] [--bridge-only]`
pub fn run_cli(raw: &[String]) -> Result<(), String> {
    let mut positional = Vec::new();
    let mut out: Option<String> = None;
    let mut report_path: Option<String> = None;
    let mut installed: Vec<String> = Vec::new();
    let mut current: Vec<String> = Vec::new();
    let mut bridge_only = false;
    let mut i = 0;
    while i < raw.len() {
        match raw[i].as_str() {
            "--bridge-only" => {
                bridge_only = true;
                i += 1;
            }
            "--out" => {
                out = Some(raw.get(i + 1).ok_or("--out needs a value")?.clone());
                i += 2;
            }
            "--report" => {
                report_path = Some(raw.get(i + 1).ok_or("--report needs a value")?.clone());
                i += 2;
            }
            "--installed" => {
                installed.push(raw.get(i + 1).ok_or("--installed needs a value")?.clone());
                i += 2;
            }
            "--current" => {
                current.push(raw.get(i + 1).ok_or("--current needs a value")?.clone());
                i += 2;
            }
            arg if arg.starts_with("--") => return Err(format!("unknown flag {arg}")),
            arg => {
                positional.push(arg.to_string());
                i += 1;
            }
        }
    }
    if positional.len() != 1 {
        return Err(
            "usage: ojbs-decomp slap <slap-root> --out <mappings.tsrg> [--installed FILE]... [--current FILE]... [--report FILE] [--bridge-only]"
                .to_string(),
        );
    }
    let out = out.ok_or_else(|| "slap needs --out <mappings.tsrg>".to_string())?;
    let corpus = SlapCorpus::parse_dir(Path::new(&positional[0])).map_err(|e| e.to_string())?;
    let policy = if bridge_only {
        SlapMemberPolicy::BridgeNamespace
    } else {
        SlapMemberPolicy::All
    };
    let slap = corpus.to_mappings_with(policy);

    let mut sets: Vec<(String, Precedence, Mappings)> = Vec::new();
    for path in &installed {
        let label = file_label(path);
        let mappings = load_mappings(Path::new(path))?;
        sets.push((label, Precedence::InstalledBuild, mappings));
    }
    for path in &current {
        let label = file_label(path);
        let mappings = load_mappings(Path::new(path))?;
        sets.push((label, Precedence::CurrentMap, mappings));
    }
    sets.push(("SLAP 2021".to_string(), Precedence::SlapVintage, slap));

    let sources: Vec<MergeSource<'_>> = sets
        .iter()
        .map(|(label, precedence, mappings)| MergeSource {
            label,
            precedence: *precedence,
            mappings,
        })
        .collect();
    let outcome = merge_with_precedence(&sources);
    fs::write(&out, outcome.mappings.to_tsrg()).map_err(|e| format!("{out}: {e}"))?;
    if let Some(path) = report_path {
        fs::write(&path, merge_report_json(&outcome.report)).map_err(|e| format!("{path}: {e}"))?;
    }
    println!(
        "slap: {} files, {} classes, {} fields, {} methods, {} args -> {} ({} classes, {} fields, {} methods, {} agreements, {} conflicts, {} global clashes, {} named collisions)",
        corpus.files(),
        corpus.class_count(),
        corpus.field_count(),
        corpus.method_count(),
        corpus.arg_count(),
        out,
        outcome.mappings.class_count(),
        outcome.mappings.field_count(),
        outcome.mappings.method_count(),
        outcome.report.agreements,
        outcome.report.conflicts.len(),
        outcome.report.global_member_clashes.len(),
        outcome.report.named_collisions.len(),
    );
    Ok(())
}

fn file_label(path: &str) -> String {
    Path::new(path)
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or(path)
        .to_string()
}

fn load_mappings(path: &Path) -> Result<Mappings, String> {
    let data = fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let detected = crate::mappings::detect_format(path, &data);
    if detected == crate::mappings::MappingFormat::Kin {
        return Mappings::from_kin_bytes(&data).map_err(|e| format!("{}: {e}", path.display()));
    }
    let text = std::str::from_utf8(&data)
        .map_err(|e| format!("{}: mapping file is not UTF-8: {e}", path.display()))?;
    Mappings::parse_text(text, detected).map_err(|e| format!("{}: {e}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn corpus_of(files: &[(&str, &str)]) -> SlapCorpus {
        let files: Vec<(String, String)> = files
            .iter()
            .map(|(path, text)| (path.to_string(), text.to_string()))
            .collect();
        SlapCorpus::parse_files(&files).expect("parse")
    }

    const ITEM_STACK: &str = "com/lunar/bridge/ItemStackBridge.mapping";

    #[test]
    fn parses_class_field_method_and_arg_rows() {
        let text = "CLASS com/lunar/class_68 com/lunar/bridge/ItemStackBridge\n\
                    \tFIELD field_2849 cosmeticRenderer Lcom/lunar/class_541;\n\
                    \tMETHOD bridge$areItemsEqual (Lcom/lunar/class_68;)Z\n\
                    \t\tARG 1 stack\n\
                    \tMETHOD bridge$getItemDamage bridge$getItemDurability ()I\n";
        let corpus = corpus_of(&[(ITEM_STACK, text)]);
        assert_eq!(corpus.files(), 1);
        assert_eq!(corpus.class_count(), 1);
        assert_eq!(corpus.field_count(), 1);
        assert_eq!(corpus.method_count(), 2);
        assert_eq!(corpus.arg_count(), 1);
        let class = &corpus.classes()[0];
        assert_eq!(class.obf, "com/lunar/class_68");
        assert_eq!(class.named.as_deref(), Some("com/lunar/bridge/ItemStackBridge"));
        assert_eq!(class.package, "com/lunar/bridge");
        assert_eq!(class.fields[0].named.as_deref(), Some("cosmeticRenderer"));
        assert_eq!(class.methods[0].named, None);
        assert_eq!(class.methods[0].args[0].index, 1);
        assert_eq!(class.methods[0].args[0].name, "stack");
        assert_eq!(
            class.methods[1].named.as_deref(),
            Some("bridge$getItemDurability")
        );
    }

    #[test]
    fn nested_classes_are_prefixed_with_dollar() {
        let text = "CLASS com/lunar/class_68 com/lunar/bridge/ItemStackBridge\n\
                    \tCLASS class_1148 ItemStackType\n\
                    \t\tFIELD field_272 SPEAR Lcom/lunar/class_68$class_1148;\n";
        let corpus = corpus_of(&[(ITEM_STACK, text)]);
        let outer = &corpus.classes()[0];
        assert_eq!(corpus.class_count(), 2);
        assert_eq!(outer.inner[0].obf, "com/lunar/class_68$class_1148");
        assert_eq!(
            outer.inner[0].named.as_deref(),
            Some("com/lunar/bridge/ItemStackBridge$ItemStackType")
        );
        let mappings = corpus.to_mappings();
        assert_eq!(
            mappings.map_class("com/lunar/class_68$class_1148"),
            "com/lunar/bridge/ItemStackBridge$ItemStackType"
        );
    }

    #[test]
    fn file_path_is_the_named_fallback_only_when_it_differs() {
        let named_path = "com/lunar/bridge/BridgeManager.mapping";
        let corpus = corpus_of(&[
            (named_path, "CLASS com/lunar/class_107\n"),
            ("com/lunar/class_1052.mapping", "CLASS com/lunar/class_1052\n"),
        ]);
        let by_obf: BTreeMap<&str, Option<&str>> = corpus
            .classes()
            .iter()
            .map(|c| (c.obf.as_str(), c.named.as_deref()))
            .collect();
        assert_eq!(
            by_obf["com/lunar/class_107"],
            Some("com/lunar/bridge/BridgeManager")
        );
        assert_eq!(by_obf["com/lunar/class_1052"], None);
    }

    #[test]
    fn malformed_rows_fail_closed_with_file_and_line() {
        let cases = [
            ("\tFIELD count I\n", "FIELD row before any CLASS row"),
            ("CLASS a\n\tARG 1 x\n", "ARG row before any METHOD row"),
            ("CLASS a\n\tMETHOD m ()V\n\t\tARG nope x\n", "ARG index"),
            ("CLASS a\n\tWAT x\n", "unknown row kind"),
            ("CLASS a\n\t\tCLASS b\n", "no enclosing class"),
            ("CLASS a b c\n", "CLASS needs 2 or 3 columns"),
            ("CLASS a\n\tMETHOD m I\n", "METHOD descriptor"),
            ("CLASS a\n\tFIELD f (I)V\n", "FIELD descriptor"),
        ];
        for (text, needle) in cases {
            let error = SlapCorpus::parse_files(&[("x.mapping".to_string(), text.to_string())])
                .expect_err("must fail");
            let rendered = error.to_string();
            assert!(
                rendered.contains(needle),
                "{rendered:?} does not mention {needle:?}"
            );
            assert!(rendered.contains("x.mapping:"), "{rendered:?} has no file");
        }
    }

    #[test]
    fn bridge_policy_keeps_only_the_shared_member_vocabulary() {
        let text = "CLASS com/lunar/class_1 com/lunar/bridge/ThingBridge\n\
                    \tFIELD field_1 count I\n\
                    \tMETHOD values validNames ()[Lcom/lunar/class_2;\n\
                    \tMETHOD bridge$getItemDamage bridge$getItemDurability ()I\n";
        let corpus = corpus_of(&[("com/lunar/bridge/ThingBridge.mapping", text)]);
        let all = corpus.to_mappings_with(SlapMemberPolicy::All);
        let bridge = corpus.to_mappings_with(SlapMemberPolicy::BridgeNamespace);
        assert_eq!(all.field_count(), 1);
        assert_eq!(all.method_count(), 2);
        assert_eq!(bridge.field_count(), 0);
        assert_eq!(bridge.method_count(), 1);
        assert_eq!(
            bridge.map_method("com/lunar/class_1", "bridge$getItemDamage", "()I"),
            Some("bridge$getItemDurability".to_string())
        );
        assert_eq!(bridge.map_method("com/lunar/class_1", "values", "()[Lcom/lunar/class_2;"), None);
    }

    #[test]
    fn tsrg_output_round_trips_through_the_mappings_parser() {
        let text = "CLASS com/lunar/class_68 com/lunar/bridge/ItemStackBridge\n\
                    \tFIELD field_2849 cosmeticRenderer Lcom/lunar/class_541;\n\
                    \tMETHOD bridge$areItemsEqual bridge$areStacksEqual (Lcom/lunar/class_68;)Z\n\
                    \tMETHOD bridge$anonymous (Lcom/lunar/class_68;)Z\n";
        let corpus = corpus_of(&[(ITEM_STACK, text)]);
        assert_eq!(corpus.unnamed_rows(), 1);
        let tsrg = corpus.to_tsrg();
        let parsed = Mappings::parse_text(&tsrg, crate::mappings::MappingFormat::Tsrg)
            .expect("round trip");
        assert_eq!(parsed.class_count(), 1);
        assert_eq!(parsed.field_count(), 1);
        assert_eq!(parsed.method_count(), 1);
        assert_eq!(
            parsed.map_class("com/lunar/class_68"),
            "com/lunar/bridge/ItemStackBridge"
        );
    }

    #[test]
    fn precedence_keeps_the_best_source_and_reports_the_rest() {
        let installed = corpus_of(&[(
            "com/lunar/bridge/ThingBridge.mapping",
            "CLASS com/lunar/class_1 com/lunar/bridge/ThingBridge\n\
             \tMETHOD bridge$old bridge$installed ()I\n",
        )])
        .to_mappings();
        let current = corpus_of(&[(
            "com/lunar/bridge/ThingBridge.mapping",
            "CLASS com/lunar/class_1 com/lunar/bridge/ThingBridge\n\
             \tMETHOD bridge$old bridge$current ()I\n",
        )])
        .to_mappings();
        let slap = corpus_of(&[(
            "com/lunar/bridge/ThingBridge.mapping",
            "CLASS com/lunar/class_1 com/lunar/bridge/ThingBridgeSlap\n\
             \tMETHOD bridge$old bridge$slap ()I\n\
             \tMETHOD bridge$new bridge$added ()I\n",
        )])
        .to_mappings();
        let outcome = merge_with_precedence(&[
            MergeSource {
                label: "installed",
                precedence: Precedence::InstalledBuild,
                mappings: &installed,
            },
            MergeSource {
                label: "current",
                precedence: Precedence::CurrentMap,
                mappings: &current,
            },
            MergeSource {
                label: "slap",
                precedence: Precedence::SlapVintage,
                mappings: &slap,
            },
        ]);
        assert_eq!(outcome.mappings.class_count(), 1);
        assert_eq!(
            outcome.mappings.map_class("com/lunar/class_1"),
            "com/lunar/bridge/ThingBridge"
        );
        assert_eq!(
            outcome.mappings.map_method("com/lunar/class_1", "bridge$old", "()I"),
            Some("bridge$installed".to_string())
        );
        assert_eq!(
            outcome.mappings.map_method("com/lunar/class_1", "bridge$new", "()I"),
            Some("bridge$added".to_string())
        );
        // The class row agreed once; the class and member rows disagreed.
        assert_eq!(outcome.report.agreements, 1);
        assert_eq!(outcome.report.conflicts.len(), 3);
        assert_eq!(outcome.report.conflicts[0].kind, MergeKind::Method);
        assert_eq!(outcome.report.conflicts[0].kept_source, "installed");
        assert_eq!(outcome.report.conflicts[0].dropped_source, "current");
        assert_eq!(outcome.report.conflicts[0].kept, "bridge$installed");
        assert_eq!(outcome.report.conflicts[0].dropped, "bridge$current");
        assert_eq!(outcome.report.conflicts[1].kind, MergeKind::Class);
        assert_eq!(outcome.report.conflicts[1].dropped_source, "slap");
        assert_eq!(outcome.report.conflicts[2].kind, MergeKind::Method);
        assert_eq!(outcome.report.conflicts[2].dropped_source, "slap");
        assert_eq!(outcome.report.sources[0].precedence, Precedence::InstalledBuild);
        assert_eq!(outcome.report.sources[2].precedence, Precedence::SlapVintage);
    }

    #[test]
    fn merge_reports_global_member_clashes_and_named_collisions() {
        let first = corpus_of(&[
            ("a/One.mapping", "CLASS obf/one named/One\n\tMETHOD m alpha ()V\n"),
            ("a/Two.mapping", "CLASS obf/two named/Two\n\tMETHOD m beta ()V\n"),
        ])
        .to_mappings();
        let second = corpus_of(&[(
            "b/Three.mapping",
            "CLASS obf/three named/One\n\tMETHOD m gamma ()V\n",
        )])
        .to_mappings();
        let outcome = merge_with_precedence(&[
            MergeSource {
                label: "installed",
                precedence: Precedence::InstalledBuild,
                mappings: &first,
            },
            MergeSource {
                label: "slap",
                precedence: Precedence::SlapVintage,
                mappings: &second,
            },
        ]);
        assert!(outcome
            .report
            .global_member_clashes
            .iter()
            .any(|clash| clash.kind == ClashKind::MethodGlobal && clash.key == "m()V"));
        assert_eq!(outcome.report.named_collisions.len(), 1);
        assert_eq!(outcome.report.named_collisions[0].named, "named/One");
        assert_eq!(
            outcome.report.named_collisions[0].keys,
            vec!["obf/one".to_string(), "obf/three".to_string()]
        );
    }

    #[test]
    fn report_json_is_stable_and_escaped() {
        let mappings = corpus_of(&[(
            "a/One.mapping",
            "CLASS obf/one \"quoted\"\n",
        )])
        .to_mappings();
        let outcome = merge_with_precedence(&[MergeSource {
            label: "installed",
            precedence: Precedence::InstalledBuild,
            mappings: &mappings,
        }]);
        let json = merge_report_json(&outcome.report);
        assert!(json.contains("\"precedence\": \"installed-build\""));
        assert!(json.contains("\"conflicts\": ["));
        assert!(json.ends_with("]\n}\n"));
    }
}
