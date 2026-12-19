//! Structural diff between two JVM artifact trees.
//!
//! Both inputs are jar/zip archives or class directories. Entries are matched
//! by name and compared by content hash; `.class` entries are additionally
//! parsed with [`ClassFile`] and compared by surface: class name, superclass,
//! interfaces, field and method name+descriptor pairs, and the constant-pool
//! string constants.
//!
//! ```text
//! ojbs-decomp diff <a.jar|dir> <b.jar|dir> [--json] [--only added|removed|changed]
//!                                          [--filter S] [--methods]
//! ```
//!
//! `--methods` expands the per-method lines of the human report; the JSON
//! report always carries the full structure. `--only` and `--filter` narrow
//! both renderings.
//!
//! Everything is bounded: entry count, per-entry size, total bytes read and
//! directory depth are capped, class files go through the parser's own
//! [`MAX_CLASS_BYTES`] limit, and a malformed archive or class file fails the
//! whole diff instead of being skipped.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

use crate::classfile::{ClassFile, CpEntry, MAX_CLASS_BYTES};
use crate::emit::json_escape;
use crate::zip::ZipArchive;

// ---------------------------------------------------------------- limits

/// Entries one side may contribute before the diff refuses the input.
pub const MAX_ENTRIES: usize = 100_000;
/// Uncompressed bytes one side may contribute before the diff refuses the input.
pub const MAX_TOTAL_BYTES: u64 = 1 << 30;
/// Largest non-class member the diff will read. Class members are capped by
/// [`MAX_CLASS_BYTES`].
pub const MAX_RESOURCE_BYTES: u64 = 256 << 20;
/// Directory nesting cap for a directory input.
pub const MAX_DIR_DEPTH: usize = 64;

// ---------------------------------------------------------------- errors

/// Everything that can go wrong while diffing two artifacts.
#[derive(Debug)]
pub enum DiffError {
    Io(std::io::Error),
    Zip(String),
    Class(String),
    Limit(String),
}

impl fmt::Display for DiffError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DiffError::Io(error) => write!(f, "{error}"),
            DiffError::Zip(message) => write!(f, "zip: {message}"),
            DiffError::Class(message) => write!(f, "class: {message}"),
            DiffError::Limit(message) => write!(f, "limit: {message}"),
        }
    }
}

impl std::error::Error for DiffError {}

impl From<std::io::Error> for DiffError {
    fn from(error: std::io::Error) -> Self {
        DiffError::Io(error)
    }
}

impl From<crate::Error> for DiffError {
    fn from(error: crate::Error) -> Self {
        match error {
            crate::Error::Io(error) => DiffError::Io(error),
            crate::Error::Zip(message) => DiffError::Zip(message),
            crate::Error::Class { class, message } => {
                if class.is_empty() {
                    DiffError::Class(message)
                } else {
                    DiffError::Class(format!("{class}: {message}"))
                }
            }
        }
    }
}

pub type DiffResult<T> = Result<T, DiffError>;

// ---------------------------------------------------------------- content hash

/// Identity of one entry's bytes: FNV-1a 64 plus the length.
///
/// This is a change detector, not a security hash: the diff only needs
/// "same bytes or not", and a collision would at worst hide one changed
/// entry, so a fast 64-bit hash over a bounded entry set is enough.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ContentHash {
    pub size: u64,
    pub hash: u64,
}

impl ContentHash {
    pub fn of(bytes: &[u8]) -> Self {
        const OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
        const PRIME: u64 = 0x0000_0100_0000_01b3;
        let mut hash = OFFSET;
        for &byte in bytes {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(PRIME);
        }
        Self {
            size: bytes.len() as u64,
            hash,
        }
    }

    /// Human label: the hash and the byte count.
    pub fn label(&self) -> String {
        format!("{:016x} ({} B)", self.hash, self.size)
    }
}

impl fmt::Display for ContentHash {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:016x}", self.hash)
    }
}

// ---------------------------------------------------------------- surface

/// One field or method identity: the name and its descriptor.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct MemberSig {
    pub name: String,
    pub descriptor: String,
}

/// A member name whose descriptor set differs between the two classes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MemberChange {
    pub name: String,
    pub before: Vec<String>,
    pub after: Vec<String>,
}

/// The compared surface of one parsed class.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClassSurface {
    pub name: String,
    pub super_name: Option<String>,
    pub interfaces: Vec<String>,
    pub fields: Vec<MemberSig>,
    pub methods: Vec<MemberSig>,
    /// Unique constant-pool `CONSTANT_String` values, sorted.
    pub strings: Vec<String>,
}

impl ClassSurface {
    /// Extracts the compared surface from a parsed class.
    pub fn of(class: &ClassFile) -> Self {
        let mut strings = BTreeSet::new();
        for slot in class.pool.slots() {
            if let Some(CpEntry::String(utf8_index)) = slot {
                if let Some(value) = class.pool.utf8(*utf8_index) {
                    strings.insert(value.to_string());
                }
            }
        }
        Self {
            name: class.name.clone(),
            super_name: class.super_name.clone(),
            interfaces: class.interfaces.clone(),
            fields: member_sigs(
                class
                    .fields
                    .iter()
                    .map(|field| (field.name.as_str(), field.descriptor.as_str())),
            ),
            methods: member_sigs(
                class
                    .methods
                    .iter()
                    .map(|method| (method.name.as_str(), method.descriptor.as_str())),
            ),
            strings: strings.into_iter().collect(),
        }
    }
}

fn member_sigs<'a>(members: impl Iterator<Item = (&'a str, &'a str)>) -> Vec<MemberSig> {
    let mut sigs: Vec<MemberSig> = members
        .map(|(name, descriptor)| MemberSig {
            name: name.to_string(),
            descriptor: descriptor.to_string(),
        })
        .collect();
    sigs.sort();
    sigs.dedup();
    sigs
}

/// What changed in one class's surface.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SurfaceDiff {
    /// Internal class name changed while the entry name stayed the same.
    pub renamed: Option<(String, String)>,
    /// Superclass before and after, when it changed.
    pub superclass: Option<(Option<String>, Option<String>)>,
    pub interfaces_added: Vec<String>,
    pub interfaces_removed: Vec<String>,
    pub fields_added: Vec<MemberSig>,
    pub fields_removed: Vec<MemberSig>,
    pub fields_changed: Vec<MemberChange>,
    pub methods_added: Vec<MemberSig>,
    pub methods_removed: Vec<MemberSig>,
    pub methods_changed: Vec<MemberChange>,
    pub strings_added: Vec<String>,
    pub strings_removed: Vec<String>,
}

impl SurfaceDiff {
    /// Compares two surfaces. Members are matched by name; a name present on
    /// both sides with a different descriptor set is one `changed` entry, and
    /// names present on one side only are `added`/`removed`.
    pub fn between(before: &ClassSurface, after: &ClassSurface) -> Self {
        let fields = diff_members(&before.fields, &after.fields);
        let methods = diff_members(&before.methods, &after.methods);

        let before_interfaces: BTreeSet<&String> = before.interfaces.iter().collect();
        let after_interfaces: BTreeSet<&String> = after.interfaces.iter().collect();
        let before_strings: BTreeSet<&String> = before.strings.iter().collect();
        let after_strings: BTreeSet<&String> = after.strings.iter().collect();

        Self {
            renamed: (before.name != after.name)
                .then(|| (before.name.clone(), after.name.clone())),
            superclass: (before.super_name != after.super_name)
                .then(|| (before.super_name.clone(), after.super_name.clone())),
            interfaces_added: after_interfaces
                .difference(&before_interfaces)
                .map(|name| (*name).clone())
                .collect(),
            interfaces_removed: before_interfaces
                .difference(&after_interfaces)
                .map(|name| (*name).clone())
                .collect(),
            fields_added: fields.added,
            fields_removed: fields.removed,
            fields_changed: fields.changed,
            methods_added: methods.added,
            methods_removed: methods.removed,
            methods_changed: methods.changed,
            strings_added: after_strings
                .difference(&before_strings)
                .map(|text| (*text).clone())
                .collect(),
            strings_removed: before_strings
                .difference(&after_strings)
                .map(|text| (*text).clone())
                .collect(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.renamed.is_none()
            && self.superclass.is_none()
            && self.interfaces_added.is_empty()
            && self.interfaces_removed.is_empty()
            && self.fields_added.is_empty()
            && self.fields_removed.is_empty()
            && self.fields_changed.is_empty()
            && self.methods_added.is_empty()
            && self.methods_removed.is_empty()
            && self.methods_changed.is_empty()
            && self.strings_added.is_empty()
            && self.strings_removed.is_empty()
    }
}

#[derive(Default)]
struct MemberDiff {
    added: Vec<MemberSig>,
    removed: Vec<MemberSig>,
    changed: Vec<MemberChange>,
}

fn diff_members(before: &[MemberSig], after: &[MemberSig]) -> MemberDiff {
    let before_map = group_members(before);
    let after_map = group_members(after);
    let mut diff = MemberDiff::default();

    for (name, descriptors) in &before_map {
        match after_map.get(name) {
            None => diff.removed.extend(descriptors.iter().map(|descriptor| MemberSig {
                name: (*name).to_string(),
                descriptor: (*descriptor).to_string(),
            })),
            Some(after_descriptors) if after_descriptors != descriptors => {
                diff.changed.push(MemberChange {
                    name: (*name).to_string(),
                    before: descriptors.iter().map(|d| (*d).to_string()).collect(),
                    after: after_descriptors.iter().map(|d| (*d).to_string()).collect(),
                });
            }
            Some(_) => {}
        }
    }
    for (name, descriptors) in &after_map {
        if before_map.contains_key(name) {
            continue;
        }
        diff.added.extend(descriptors.iter().map(|descriptor| MemberSig {
            name: (*name).to_string(),
            descriptor: (*descriptor).to_string(),
        }));
    }

    diff.added.sort();
    diff.removed.sort();
    diff.changed.sort_by(|a, b| a.name.cmp(&b.name));
    diff
}

fn group_members(members: &[MemberSig]) -> BTreeMap<&str, BTreeSet<&str>> {
    let mut map: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    for member in members {
        map.entry(member.name.as_str())
            .or_default()
            .insert(member.descriptor.as_str());
    }
    map
}

// ---------------------------------------------------------------- report

/// A class entry present on both sides whose bytes differ.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClassEntryDiff {
    /// Archive path, the identity used for matching.
    pub entry: String,
    /// Parsed class name on the right side.
    pub name: String,
    pub before: ContentHash,
    pub after: ContentHash,
    pub surface: SurfaceDiff,
}

/// A non-class entry present on both sides whose bytes differ.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResourceChange {
    pub name: String,
    pub before: ContentHash,
    pub after: ContentHash,
}

/// The whole comparison between two inputs.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct JarDiff {
    pub left: String,
    pub right: String,
    pub classes_added: Vec<String>,
    pub classes_removed: Vec<String>,
    pub classes_changed: Vec<ClassEntryDiff>,
    pub resources_added: Vec<String>,
    pub resources_removed: Vec<String>,
    pub resources_changed: Vec<ResourceChange>,
}

impl JarDiff {
    pub fn is_empty(&self) -> bool {
        self.classes_added.is_empty()
            && self.classes_removed.is_empty()
            && self.classes_changed.is_empty()
            && self.resources_added.is_empty()
            && self.resources_removed.is_empty()
            && self.resources_changed.is_empty()
    }

    /// Keeps entries whose name contains `needle`.
    pub fn retain(&mut self, needle: &str) {
        self.classes_added.retain(|name| name.contains(needle));
        self.classes_removed.retain(|name| name.contains(needle));
        self.classes_changed
            .retain(|change| change.entry.contains(needle));
        self.resources_added.retain(|name| name.contains(needle));
        self.resources_removed.retain(|name| name.contains(needle));
        self.resources_changed
            .retain(|change| change.name.contains(needle));
    }

    /// Keeps only one kind of change.
    pub fn only(&mut self, kind: DiffKind) {
        if kind != DiffKind::Added {
            self.classes_added.clear();
            self.resources_added.clear();
        }
        if kind != DiffKind::Removed {
            self.classes_removed.clear();
            self.resources_removed.clear();
        }
        if kind != DiffKind::Changed {
            self.classes_changed.clear();
            self.resources_changed.clear();
        }
    }
}

/// Which change group a report is narrowed to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiffKind {
    Added,
    Removed,
    Changed,
}

impl DiffKind {
    pub fn parse(text: &str) -> Result<Self, String> {
        match text {
            "added" => Ok(DiffKind::Added),
            "removed" => Ok(DiffKind::Removed),
            "changed" => Ok(DiffKind::Changed),
            other => Err(format!(
                "unknown diff kind {other:?} (expected added, removed or changed)"
            )),
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            DiffKind::Added => "added",
            DiffKind::Removed => "removed",
            DiffKind::Changed => "changed",
        }
    }
}

// ---------------------------------------------------------------- reading

struct SideEntry {
    hash: ContentHash,
    surface: Option<ClassSurface>,
}

type Side = BTreeMap<String, SideEntry>;

/// Reads one jar or directory into entry name -> hash (+ class surface).
fn read_side(path: &Path) -> DiffResult<Side> {
    if path.is_dir() {
        read_directory_side(path)
    } else {
        read_jar_side(path)
    }
}

fn read_jar_side(path: &Path) -> DiffResult<Side> {
    let mut archive = ZipArchive::open(path)?;
    // Check the count before copying the table: the directory walk already
    // bounds it by the file size, but the diff's own cap is smaller.
    if archive.len() > MAX_ENTRIES {
        return Err(DiffError::Limit(format!(
            "{} has {} members, limit is {MAX_ENTRIES}",
            path.display(),
            archive.len()
        )));
    }
    let entries = archive.entries().to_vec();

    let mut side = Side::new();
    let mut total = 0u64;
    for (index, entry) in entries.iter().enumerate() {
        // Directory members carry no content.
        if entry.name.ends_with('/') {
            continue;
        }
        let cap = entry_cap(&entry.name);
        if entry.uncompressed_size > cap {
            return Err(DiffError::Limit(format!(
                "{}: {} declares {} bytes, limit is {cap}",
                path.display(),
                entry.name,
                entry.uncompressed_size
            )));
        }
        total = add_bytes(total, entry.uncompressed_size)?;
        let data = archive.read_index(index)?;
        if data.len() as u64 > cap {
            return Err(DiffError::Limit(format!(
                "{}: {} is {} bytes, limit is {cap}",
                path.display(),
                entry.name,
                data.len()
            )));
        }
        insert_entry(&mut side, entry.name.clone(), &data)?;
    }
    Ok(side)
}

fn read_directory_side(path: &Path) -> DiffResult<Side> {
    let mut files = Vec::new();
    collect_files(path, path, 0, &mut files)?;
    files.sort();

    let mut side = Side::new();
    let mut total = 0u64;
    for (full, relative) in files {
        let name = relative_name(&relative);
        let cap = entry_cap(&name);
        let size = fs::metadata(&full)?.len();
        if size > cap {
            return Err(DiffError::Limit(format!(
                "{}: {} is {size} bytes, limit is {cap}",
                path.display(),
                name
            )));
        }
        total = add_bytes(total, size)?;
        let data = fs::read(&full)?;
        if data.len() as u64 > cap {
            return Err(DiffError::Limit(format!(
                "{}: {} is {} bytes, limit is {cap}",
                path.display(),
                name,
                data.len()
            )));
        }
        insert_entry(&mut side, name, &data)?;
    }
    Ok(side)
}

fn insert_entry(side: &mut Side, name: String, data: &[u8]) -> DiffResult<()> {
    if side.contains_key(&name) {
        return Err(DiffError::Zip(format!("duplicate member {name}")));
    }
    let surface = if name.ends_with(".class") {
        let class = ClassFile::parse(data)
            .map_err(|error| DiffError::Class(format!("{name}: {error}")))?;
        Some(ClassSurface::of(&class))
    } else {
        None
    };
    side.insert(
        name,
        SideEntry {
            hash: ContentHash::of(data),
            surface,
        },
    );
    Ok(())
}

fn entry_cap(name: &str) -> u64 {
    if name.ends_with(".class") {
        MAX_CLASS_BYTES as u64
    } else {
        MAX_RESOURCE_BYTES
    }
}

fn add_bytes(total: u64, size: u64) -> DiffResult<u64> {
    let total = total
        .checked_add(size)
        .ok_or_else(|| DiffError::Limit("byte total overflows u64".to_string()))?;
    if total > MAX_TOTAL_BYTES {
        return Err(DiffError::Limit(format!(
            "input exceeds the {MAX_TOTAL_BYTES}-byte diff limit"
        )));
    }
    Ok(total)
}

fn collect_files(
    root: &Path,
    directory: &Path,
    depth: usize,
    out: &mut Vec<(PathBuf, PathBuf)>,
) -> DiffResult<()> {
    if depth > MAX_DIR_DEPTH {
        return Err(DiffError::Limit(format!(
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
            if out.len() >= MAX_ENTRIES {
                return Err(DiffError::Limit(format!(
                    "directory has more than {MAX_ENTRIES} files"
                )));
            }
            let relative = path
                .strip_prefix(root)
                .map_err(|_| DiffError::Limit("walked outside its root".to_string()))?
                .to_path_buf();
            out.push((path, relative));
        }
    }
    Ok(())
}

/// Slash-separated entry name for a file below the input root.
fn relative_name(path: &Path) -> String {
    path.components()
        .map(|component| component.as_os_str().to_string_lossy().into_owned())
        .collect::<Vec<_>>()
        .join("/")
}

// ---------------------------------------------------------------- diff

/// Full diff of two jar or directory inputs.
pub fn diff_inputs(left: &Path, right: &Path) -> DiffResult<JarDiff> {
    let left_side = read_side(left)?;
    let right_side = read_side(right)?;
    Ok(diff_sides(&left_side, &right_side, left, right))
}

fn diff_sides(left: &Side, right: &Side, left_path: &Path, right_path: &Path) -> JarDiff {
    let mut report = JarDiff {
        left: left_path.display().to_string(),
        right: right_path.display().to_string(),
        ..JarDiff::default()
    };

    for (name, entry) in left {
        let Some(other) = right.get(name) else {
            if entry.surface.is_some() {
                report.classes_removed.push(name.clone());
            } else {
                report.resources_removed.push(name.clone());
            }
            continue;
        };
        if entry.hash == other.hash {
            continue;
        }
        match (&entry.surface, &other.surface) {
            (Some(before), Some(after)) => report.classes_changed.push(ClassEntryDiff {
                entry: name.clone(),
                name: after.name.clone(),
                before: entry.hash,
                after: other.hash,
                surface: SurfaceDiff::between(before, after),
            }),
            // Entry names decide class vs resource, and both sides key the
            // same name, so this arm only serves the pair being resource-like.
            _ => report.resources_changed.push(ResourceChange {
                name: name.clone(),
                before: entry.hash,
                after: other.hash,
            }),
        }
    }

    for (name, entry) in right {
        if left.contains_key(name) {
            continue;
        }
        if entry.surface.is_some() {
            report.classes_added.push(name.clone());
        } else {
            report.resources_added.push(name.clone());
        }
    }

    report
}

// ---------------------------------------------------------------- rendering

/// Human-readable grouped report.
pub fn render_human(report: &JarDiff, methods: bool) -> String {
    let mut out = String::new();
    out.push_str(&format!("{:<11}{} -> {}\n", "diff", report.left, report.right));
    out.push_str(&format!(
        "{:<11}+{} -{} ~{}\n",
        "classes",
        report.classes_added.len(),
        report.classes_removed.len(),
        report.classes_changed.len()
    ));
    out.push_str(&format!(
        "{:<11}+{} -{} ~{}\n",
        "resources",
        report.resources_added.len(),
        report.resources_removed.len(),
        report.resources_changed.len()
    ));

    for name in &report.classes_added {
        out.push_str(&format!("+ class     {name}\n"));
    }
    for name in &report.classes_removed {
        out.push_str(&format!("- class     {name}\n"));
    }
    for change in &report.classes_changed {
        out.push_str(&format!(
            "~ class     {}  {} -> {}\n",
            change.entry,
            change.before.label(),
            change.after.label()
        ));
        render_surface(&mut out, &change.surface, methods);
    }
    for name in &report.resources_added {
        out.push_str(&format!("+ resource  {name}\n"));
    }
    for name in &report.resources_removed {
        out.push_str(&format!("- resource  {name}\n"));
    }
    for change in &report.resources_changed {
        out.push_str(&format!(
            "~ resource  {}  {} -> {}\n",
            change.name,
            change.before.label(),
            change.after.label()
        ));
    }
    out
}

fn render_surface(out: &mut String, surface: &SurfaceDiff, methods: bool) {
    if surface.is_empty() {
        out.push_str("    surface     identical (bytes only)\n");
        return;
    }
    if let Some((before, after)) = &surface.renamed {
        out.push_str(&format!("    class       {before} -> {after}\n"));
    }
    if let Some((before, after)) = &surface.superclass {
        out.push_str(&format!(
            "    super       {} -> {}\n",
            name_or_none(before.as_deref()),
            name_or_none(after.as_deref())
        ));
    }
    for name in &surface.interfaces_added {
        out.push_str(&format!("    + interface {name}\n"));
    }
    for name in &surface.interfaces_removed {
        out.push_str(&format!("    - interface {name}\n"));
    }
    for member in &surface.fields_added {
        out.push_str(&format!("    + field     {} {}\n", member.name, member.descriptor));
    }
    for member in &surface.fields_removed {
        out.push_str(&format!("    - field     {} {}\n", member.name, member.descriptor));
    }
    for change in &surface.fields_changed {
        out.push_str(&format!(
            "    ~ field     {} {} -> {}\n",
            change.name,
            change.before.join("|"),
            change.after.join("|")
        ));
    }
    if methods {
        for member in &surface.methods_added {
            out.push_str(&format!("    + method    {} {}\n", member.name, member.descriptor));
        }
        for member in &surface.methods_removed {
            out.push_str(&format!("    - method    {} {}\n", member.name, member.descriptor));
        }
        for change in &surface.methods_changed {
            out.push_str(&format!(
                "    ~ method    {} {} -> {}\n",
                change.name,
                change.before.join("|"),
                change.after.join("|")
            ));
        }
    } else {
        let added = surface.methods_added.len();
        let removed = surface.methods_removed.len();
        let changed = surface.methods_changed.len();
        if added + removed + changed > 0 {
            out.push_str(&format!("    methods     +{added} -{removed} ~{changed}\n"));
        }
    }
    for text in &surface.strings_added {
        out.push_str(&format!("    + string    {text:?}\n"));
    }
    for text in &surface.strings_removed {
        out.push_str(&format!("    - string    {text:?}\n"));
    }
}

fn name_or_none(name: Option<&str>) -> &str {
    name.unwrap_or("<none>")
}

/// JSON report matching [`JarDiff`].
pub fn render_json(report: &JarDiff) -> String {
    let mut out = String::from("{\n");
    out.push_str(&format!("  \"left\":{},\n", json_str(&report.left)));
    out.push_str(&format!("  \"right\":{},\n", json_str(&report.right)));
    out.push_str("  \"classes\":{\n");
    out.push_str(&format!(
        "    \"added\":{},\n",
        json_strings(&report.classes_added)
    ));
    out.push_str(&format!(
        "    \"removed\":{},\n",
        json_strings(&report.classes_removed)
    ));
    out.push_str(&format!(
        "    \"changed\":{}\n",
        json_changed_classes(&report.classes_changed)
    ));
    out.push_str("  },\n");
    out.push_str("  \"resources\":{\n");
    out.push_str(&format!(
        "    \"added\":{},\n",
        json_strings(&report.resources_added)
    ));
    out.push_str(&format!(
        "    \"removed\":{},\n",
        json_strings(&report.resources_removed)
    ));
    out.push_str(&format!(
        "    \"changed\":{}\n",
        json_changed_resources(&report.resources_changed)
    ));
    out.push_str("  }\n}\n");
    out
}

fn json_str(value: &str) -> String {
    format!("\"{}\"", json_escape(value))
}

fn json_opt(value: Option<&str>) -> String {
    match value {
        Some(value) => json_str(value),
        None => "null".to_string(),
    }
}

fn json_strings(values: &[String]) -> String {
    let items: Vec<String> = values.iter().map(|value| json_str(value)).collect();
    format!("[{}]", items.join(","))
}

fn json_hash(hash: ContentHash) -> String {
    format!("{{\"size\":{},\"hash\":\"{:016x}\"}}", hash.size, hash.hash)
}

fn json_members(members: &[MemberSig]) -> String {
    let items: Vec<String> = members
        .iter()
        .map(|member| {
            format!(
                "{{\"name\":{},\"descriptor\":{}}}",
                json_str(&member.name),
                json_str(&member.descriptor)
            )
        })
        .collect();
    format!("[{}]", items.join(","))
}

fn json_member_changes(changes: &[MemberChange]) -> String {
    let items: Vec<String> = changes
        .iter()
        .map(|change| {
            format!(
                "{{\"name\":{},\"before\":{},\"after\":{}}}",
                json_str(&change.name),
                json_strings(&change.before),
                json_strings(&change.after)
            )
        })
        .collect();
    format!("[{}]", items.join(","))
}

fn json_surface(surface: &SurfaceDiff) -> String {
    let mut out = String::from("{");
    out.push_str(&format!(
        "\"renamed\":{},",
        match &surface.renamed {
            Some((before, after)) => format!(
                "{{\"before\":{},\"after\":{}}}",
                json_str(before),
                json_str(after)
            ),
            None => "null".to_string(),
        }
    ));
    out.push_str(&format!(
        "\"superclass\":{},",
        match &surface.superclass {
            Some((before, after)) => format!(
                "{{\"before\":{},\"after\":{}}}",
                json_opt(before.as_deref()),
                json_opt(after.as_deref())
            ),
            None => "null".to_string(),
        }
    ));
    out.push_str(&format!(
        "\"interfaces\":{{\"added\":{},\"removed\":{}}},",
        json_strings(&surface.interfaces_added),
        json_strings(&surface.interfaces_removed)
    ));
    out.push_str(&format!(
        "\"fields\":{{\"added\":{},\"removed\":{},\"changed\":{}}},",
        json_members(&surface.fields_added),
        json_members(&surface.fields_removed),
        json_member_changes(&surface.fields_changed)
    ));
    out.push_str(&format!(
        "\"methods\":{{\"added\":{},\"removed\":{},\"changed\":{}}},",
        json_members(&surface.methods_added),
        json_members(&surface.methods_removed),
        json_member_changes(&surface.methods_changed)
    ));
    out.push_str(&format!(
        "\"strings\":{{\"added\":{},\"removed\":{}}}",
        json_strings(&surface.strings_added),
        json_strings(&surface.strings_removed)
    ));
    out.push('}');
    out
}

fn json_changed_classes(changes: &[ClassEntryDiff]) -> String {
    let items: Vec<String> = changes
        .iter()
        .map(|change| {
            format!(
                "{{\"entry\":{},\"class\":{},\"before\":{},\"after\":{},\"surface\":{}}}",
                json_str(&change.entry),
                json_str(&change.name),
                json_hash(change.before),
                json_hash(change.after),
                json_surface(&change.surface)
            )
        })
        .collect();
    format!("[{}]", items.join(","))
}

fn json_changed_resources(changes: &[ResourceChange]) -> String {
    let items: Vec<String> = changes
        .iter()
        .map(|change| {
            format!(
                "{{\"name\":{},\"before\":{},\"after\":{}}}",
                json_str(&change.name),
                json_hash(change.before),
                json_hash(change.after)
            )
        })
        .collect();
    format!("[{}]", items.join(","))
}

// ---------------------------------------------------------------- CLI

/// Options for the `diff` subcommand. The two inputs are positional.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DiffOptions {
    pub json: bool,
    pub only: Option<DiffKind>,
    pub filter: Option<String>,
    pub methods: bool,
}

/// Parses the arguments that follow `diff`.
pub fn parse_args(raw: &[String]) -> Result<(PathBuf, PathBuf, DiffOptions), String> {
    let mut positional: Vec<&str> = Vec::new();
    let mut options = DiffOptions::default();

    let mut index = 0usize;
    while index < raw.len() {
        match raw[index].as_str() {
            "--json" => options.json = true,
            "--methods" => options.methods = true,
            "--only" => {
                index += 1;
                let value = raw
                    .get(index)
                    .ok_or_else(|| "--only needs a value".to_string())?;
                options.only = Some(DiffKind::parse(value)?);
            }
            "--filter" => {
                index += 1;
                let value = raw
                    .get(index)
                    .ok_or_else(|| "--filter needs a value".to_string())?;
                options.filter = Some(value.clone());
            }
            flag if flag.starts_with("--") => {
                return Err(format!("unknown diff argument {flag:?}"));
            }
            value => positional.push(value),
        }
        index += 1;
    }

    match positional.as_slice() {
        [left, right] => Ok((
            PathBuf::from(left),
            PathBuf::from(right),
            options,
        )),
        _ => Err("diff needs two inputs: <a.jar|dir> <b.jar|dir>".to_string()),
    }
}

/// Runs the `diff` subcommand and prints the report.
pub fn run_cli(raw: &[String]) -> Result<(), String> {
    let (left, right, options) = parse_args(raw)?;
    let mut report = diff_inputs(&left, &right).map_err(|error| error.to_string())?;
    if let Some(filter) = &options.filter {
        report.retain(filter);
    }
    if let Some(kind) = options.only {
        report.only(kind);
    }
    let text = if options.json {
        render_json(&report)
    } else {
        render_human(&report, options.methods)
    };
    print!("{text}");
    Ok(())
}

// ---------------------------------------------------------------- tests

#[cfg(test)]
mod tests {
    use super::*;
    use crate::classfile::ACC_PUBLIC;
    use crate::zip::ZipWriter;
    use std::sync::atomic::{AtomicU32, Ordering};

    static COUNTER: AtomicU32 = AtomicU32::new(0);

    fn temp_dir(tag: &str) -> PathBuf {
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "ojbs-jardiff-{tag}-{}-{n}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("temp dir");
        dir
    }

    fn args(raw: &[&str]) -> Vec<String> {
        raw.iter().map(|value| value.to_string()).collect()
    }

    /// Minimal class-file assembler: fields, methods and string constants.
    struct TestClass {
        pool: Vec<Vec<u8>>,
        fields: Vec<(String, String)>,
        methods: Vec<(String, String)>,
        strings: Vec<String>,
    }

    impl TestClass {
        fn new() -> Self {
            Self {
                pool: Vec::new(),
                fields: Vec::new(),
                methods: Vec::new(),
                strings: Vec::new(),
            }
        }

        fn entry(&mut self, bytes: Vec<u8>) -> u16 {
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

        fn string(&mut self, text: &str) -> u16 {
            let value = self.utf8(text);
            let mut entry = vec![8u8];
            entry.extend_from_slice(&value.to_be_bytes());
            self.entry(entry)
        }

        fn field(mut self, name: &str, descriptor: &str) -> Self {
            self.fields.push((name.to_string(), descriptor.to_string()));
            self
        }

        fn method(mut self, name: &str, descriptor: &str) -> Self {
            self.methods.push((name.to_string(), descriptor.to_string()));
            self
        }

        fn constant(mut self, text: &str) -> Self {
            self.strings.push(text.to_string());
            self
        }

        fn build(mut self, internal_name: &str, super_internal: &str) -> Vec<u8> {
            let this = self.class(internal_name);
            let super_index = self.class(super_internal);

            let strings = self.strings.clone();
            for text in strings {
                self.string(&text);
            }
            let fields = self.fields.clone();
            let field_indices: Vec<(u16, u16)> = fields
                .iter()
                .map(|(name, descriptor)| (self.utf8(name), self.utf8(descriptor)))
                .collect();
            let methods = self.methods.clone();
            let method_indices: Vec<(u16, u16)> = methods
                .iter()
                .map(|(name, descriptor)| (self.utf8(name), self.utf8(descriptor)))
                .collect();

            let mut out = Vec::new();
            out.extend_from_slice(&0xCAFE_BABEu32.to_be_bytes());
            out.extend_from_slice(&0u16.to_be_bytes()); // minor
            out.extend_from_slice(&52u16.to_be_bytes()); // major (Java 8)
            out.extend_from_slice(&((self.pool.len() + 1) as u16).to_be_bytes());
            for entry in &self.pool {
                out.extend_from_slice(entry);
            }
            out.extend_from_slice(&ACC_PUBLIC.to_be_bytes());
            out.extend_from_slice(&this.to_be_bytes());
            out.extend_from_slice(&super_index.to_be_bytes());
            out.extend_from_slice(&0u16.to_be_bytes()); // interfaces
            out.extend_from_slice(&(field_indices.len() as u16).to_be_bytes());
            for (name, descriptor) in &field_indices {
                out.extend_from_slice(&ACC_PUBLIC.to_be_bytes());
                out.extend_from_slice(&name.to_be_bytes());
                out.extend_from_slice(&descriptor.to_be_bytes());
                out.extend_from_slice(&0u16.to_be_bytes()); // attributes
            }
            out.extend_from_slice(&(method_indices.len() as u16).to_be_bytes());
            for (name, descriptor) in &method_indices {
                out.extend_from_slice(&ACC_PUBLIC.to_be_bytes());
                out.extend_from_slice(&name.to_be_bytes());
                out.extend_from_slice(&descriptor.to_be_bytes());
                out.extend_from_slice(&0u16.to_be_bytes()); // attributes
            }
            out.extend_from_slice(&0u16.to_be_bytes()); // class attributes
            out
        }
    }

    fn write_jar(path: &Path, entries: &[(&str, Vec<u8>)]) {
        let mut writer = ZipWriter::new();
        for (name, data) in entries {
            writer.add(name, data).expect("zip add");
        }
        writer.write_to(path).expect("zip write");
    }

    /// Two jars that exercise every report group: unchanged, changed class,
    /// removed class, added class, changed/added/removed resources.
    fn fixture_pair(dir: &Path) -> (PathBuf, PathBuf) {
        let kept = TestClass::new()
            .method("run", "()V")
            .build("a/Kept", "java/lang/Object");
        let changed_before = TestClass::new()
            .field("value", "I")
            .method("run", "()V")
            .constant("hello")
            .build("a/Changed", "java/lang/Object");
        let changed_after = TestClass::new()
            .field("value", "J")
            .method("run", "()V")
            .method("extra", "(I)V")
            .constant("world")
            .build("a/Changed", "java/lang/Object");
        let removed = TestClass::new().build("a/Removed", "java/lang/Object");
        let added = TestClass::new().build("a/Added", "java/lang/Object");

        let left = dir.join("a.jar");
        let right = dir.join("b.jar");
        write_jar(
            &left,
            &[
                ("a/Kept.class", kept.clone()),
                ("a/Changed.class", changed_before),
                ("a/Removed.class", removed),
                ("res/keep.txt", b"keep".to_vec()),
                ("res/old.txt", b"old".to_vec()),
                ("res/change.txt", b"before".to_vec()),
            ],
        );
        write_jar(
            &right,
            &[
                ("a/Kept.class", kept),
                ("a/Changed.class", changed_after),
                ("a/Added.class", added),
                ("res/keep.txt", b"keep".to_vec()),
                ("res/new.txt", b"new".to_vec()),
                ("res/change.txt", b"after".to_vec()),
            ],
        );
        (left, right)
    }

    #[test]
    fn diffs_classes_and_resources() {
        let dir = temp_dir("basic");
        let (left, right) = fixture_pair(&dir);
        let report = diff_inputs(&left, &right).expect("diff");

        assert_eq!(report.classes_added, vec!["a/Added.class".to_string()]);
        assert_eq!(report.classes_removed, vec!["a/Removed.class".to_string()]);
        assert_eq!(report.classes_changed.len(), 1);
        let changed = &report.classes_changed[0];
        assert_eq!(changed.entry, "a/Changed.class");
        assert_eq!(changed.name, "a.Changed");
        assert_eq!(
            changed.surface.fields_changed,
            vec![MemberChange {
                name: "value".to_string(),
                before: vec!["I".to_string()],
                after: vec!["J".to_string()],
            }]
        );
        assert_eq!(
            changed.surface.methods_added,
            vec![MemberSig {
                name: "extra".to_string(),
                descriptor: "(I)V".to_string(),
            }]
        );
        assert!(changed.surface.methods_changed.is_empty());
        assert_eq!(changed.surface.strings_added, vec!["world".to_string()]);
        assert_eq!(changed.surface.strings_removed, vec!["hello".to_string()]);

        assert_eq!(report.resources_added, vec!["res/new.txt".to_string()]);
        assert_eq!(report.resources_removed, vec!["res/old.txt".to_string()]);
        assert_eq!(report.resources_changed.len(), 1);
        assert_eq!(report.resources_changed[0].name, "res/change.txt");

        fs::remove_dir_all(&dir).expect("cleanup");
    }

    #[test]
    fn surface_diff_pairs_members_by_name() {
        let surface = |name: &str, fields: &[(&str, &str)], methods: &[(&str, &str)], strings: &[&str]| {
            ClassSurface {
                name: name.to_string(),
                super_name: Some("java.lang.Object".to_string()),
                interfaces: vec!["a.Marker".to_string()],
                fields: fields
                    .iter()
                    .map(|(n, d)| MemberSig {
                        name: n.to_string(),
                        descriptor: d.to_string(),
                    })
                    .collect(),
                methods: methods
                    .iter()
                    .map(|(n, d)| MemberSig {
                        name: n.to_string(),
                        descriptor: d.to_string(),
                    })
                    .collect(),
                strings: strings.iter().map(|s| s.to_string()).collect(),
            }
        };
        let before = surface(
            "a.Before",
            &[("count", "I"), ("gone", "I")],
            &[("run", "()V"), ("stop", "()V")],
            &["hello", "shared"],
        );
        let after = surface(
            "a.After",
            &[("count", "J"), ("fresh", "I")],
            &[("run", "(I)V"), ("extra", "()V")],
            &["world", "shared"],
        );
        let diff = SurfaceDiff::between(&before, &after);

        assert_eq!(
            diff.renamed,
            Some(("a.Before".to_string(), "a.After".to_string()))
        );
        assert_eq!(diff.superclass, None);
        assert!(diff.interfaces_added.is_empty());
        assert_eq!(
            diff.fields_added,
            vec![MemberSig {
                name: "fresh".to_string(),
                descriptor: "I".to_string(),
            }]
        );
        assert_eq!(
            diff.fields_removed,
            vec![MemberSig {
                name: "gone".to_string(),
                descriptor: "I".to_string(),
            }]
        );
        assert_eq!(
            diff.fields_changed,
            vec![MemberChange {
                name: "count".to_string(),
                before: vec!["I".to_string()],
                after: vec!["J".to_string()],
            }]
        );
        assert_eq!(
            diff.methods_changed,
            vec![MemberChange {
                name: "run".to_string(),
                before: vec!["()V".to_string()],
                after: vec!["(I)V".to_string()],
            }]
        );
        assert_eq!(diff.strings_added, vec!["world".to_string()]);
        assert_eq!(diff.strings_removed, vec!["hello".to_string()]);
        assert!(!diff.is_empty());
    }

    #[test]
    fn json_report_is_a_stable_golden() {
        let dir = temp_dir("json");
        let left = dir.join("left.jar");
        let right = dir.join("right.jar");
        write_jar(
            &left,
            &[
                ("a/Gone.class", TestClass::new().build("a/Gone", "java/lang/Object")),
                (
                    "a/Moved.class",
                    TestClass::new()
                        .field("value", "I")
                        .constant("hello")
                        .build("a/Moved", "java/lang/Object"),
                ),
                ("res/old.txt", b"old".to_vec()),
            ],
        );
        write_jar(
            &right,
            &[
                ("a/New.class", TestClass::new().build("a/New", "java/lang/Object")),
                (
                    "a/Moved.class",
                    TestClass::new()
                        .field("value", "J")
                        .method("extra", "()V")
                        .constant("hello")
                        .constant("world")
                        .build("a/Moved", "java/lang/Object"),
                ),
                ("res/old.txt", b"new".to_vec()),
            ],
        );

        let mut report = diff_inputs(&left, &right).expect("diff");
        // The temp path differs per run; the golden covers the structure.
        report.left = "left.jar".to_string();
        report.right = "right.jar".to_string();
        let json = render_json(&report);
        let expected = r#"{
  "left":"left.jar",
  "right":"right.jar",
  "classes":{
    "added":["a/New.class"],
    "removed":["a/Gone.class"],
    "changed":[{"entry":"a/Moved.class","class":"a.Moved","before":{"size":90,"hash":"a79de673d53ee4d6"},"after":{"size":123,"hash":"4e20f5b05d327890"},"surface":{"renamed":null,"superclass":null,"interfaces":{"added":[],"removed":[]},"fields":{"added":[],"removed":[],"changed":[{"name":"value","before":["I"],"after":["J"]}]},"methods":{"added":[{"name":"extra","descriptor":"()V"}],"removed":[],"changed":[]},"strings":{"added":["world"],"removed":[]}}}]
  },
  "resources":{
    "added":[],
    "removed":[],
    "changed":[{"name":"res/old.txt","before":{"size":3,"hash":"1a0fad1921d08076"},"after":{"size":3,"hash":"2138d5192571b731"}}]
  }
}
"#;
        assert_eq!(json, expected, "golden:\n{json}");

        fs::remove_dir_all(&dir).expect("cleanup");
    }

    #[test]
    fn filter_and_only_narrow_the_report() {
        let dir = temp_dir("filter");
        let (left, right) = fixture_pair(&dir);
        let report = diff_inputs(&left, &right).expect("diff");

        let mut filtered = report.clone();
        filtered.retain("Changed");
        assert!(filtered.classes_added.is_empty());
        assert_eq!(filtered.classes_changed.len(), 1);
        assert!(filtered.resources_changed.is_empty());

        let mut changed_only = report.clone();
        changed_only.only(DiffKind::Changed);
        assert!(changed_only.classes_added.is_empty());
        assert!(changed_only.classes_removed.is_empty());
        assert_eq!(changed_only.classes_changed.len(), 1);
        assert_eq!(changed_only.resources_changed.len(), 1);

        let (_, _, options) = parse_args(&args(&[
            "a.jar", "b.jar", "--filter", "Changed", "--only", "changed", "--json", "--methods",
        ]))
        .expect("parse");
        assert_eq!(options.filter.as_deref(), Some("Changed"));
        assert_eq!(options.only, Some(DiffKind::Changed));
        assert!(options.json);
        assert!(options.methods);

        fs::remove_dir_all(&dir).expect("cleanup");
    }

    #[test]
    fn directories_compare_like_jars() {
        let dir = temp_dir("dirs");
        let left = dir.join("left");
        let right = dir.join("right");
        fs::create_dir_all(left.join("a")).expect("left dir");
        fs::create_dir_all(right.join("a")).expect("right dir");
        fs::write(
            left.join("a/Foo.class"),
            TestClass::new().method("run", "()V").build("a/Foo", "java/lang/Object"),
        )
        .expect("write left");
        fs::write(
            right.join("a/Foo.class"),
            TestClass::new()
                .method("run", "()V")
                .method("extra", "()V")
                .build("a/Foo", "java/lang/Object"),
        )
        .expect("write right");
        fs::write(left.join("note.txt"), b"same").expect("left resource");
        fs::write(right.join("note.txt"), b"same").expect("right resource");

        let report = diff_inputs(&left, &right).expect("diff");
        assert_eq!(report.classes_changed.len(), 1);
        assert_eq!(
            report.classes_changed[0].surface.methods_added,
            vec![MemberSig {
                name: "extra".to_string(),
                descriptor: "()V".to_string(),
            }]
        );
        assert!(report.resources_changed.is_empty());

        // The human report expands methods only when asked.
        let summary = render_human(&report, false);
        assert!(summary.contains("methods     +1 -0 ~0"), "{summary}");
        let expanded = render_human(&report, true);
        assert!(expanded.contains("+ method    extra ()V"), "{expanded}");

        fs::remove_dir_all(&dir).expect("cleanup");
    }

    #[test]
    fn malformed_inputs_fail_closed() {
        let dir = temp_dir("malformed");

        let garbage = dir.join("garbage.jar");
        fs::write(&garbage, b"not a zip at all").expect("write garbage");
        let error = diff_inputs(&garbage, &garbage).expect_err("garbage jar");
        assert!(error.to_string().contains("zip"), "{error}");

        let bad = dir.join("bad.jar");
        write_jar(&bad, &[("a/Bad.class", b"definitely not a class".to_vec())]);
        let good = dir.join("good.jar");
        write_jar(
            &good,
            &[(
                "a/Bad.class",
                TestClass::new().build("a/Bad", "java/lang/Object"),
            )],
        );
        let error = diff_inputs(&bad, &good).expect_err("bad class member");
        assert!(error.to_string().contains("a/Bad.class"), "{error}");

        fs::remove_dir_all(&dir).expect("cleanup");
    }

    #[test]
    fn argument_errors_are_clean() {
        assert_eq!(
            parse_args(&args(&["only-one.jar"])).expect_err("one input"),
            "diff needs two inputs: <a.jar|dir> <b.jar|dir>"
        );
        assert!(parse_args(&args(&["a.jar", "b.jar", "--only", "bogus"]))
            .expect_err("bad kind")
            .contains("unknown diff kind"));
        assert!(parse_args(&args(&["a.jar", "b.jar", "--bogus"]))
            .expect_err("unknown flag")
            .contains("unknown diff argument"));
        assert!(parse_args(&args(&["a.jar", "b.jar", "--filter"]))
            .expect_err("missing filter value")
            .contains("--filter needs a value"));
    }
}
