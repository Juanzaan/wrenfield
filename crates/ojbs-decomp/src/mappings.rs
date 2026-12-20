//! JVM mapping sets and the Lunar `.kin` mapping format.
//!
//! `.kin` is Lunar's compiled rename table: a big-endian binary tree of class
//! records, each carrying its obfuscated name, its named counterpart, nested
//! inner-class records, and field/method rows with full JVM descriptors.
//! [`parse_kin`] reads it; [`Mappings`] flattens the tree into one lookup table
//! and can write it back out as TSRG, Tiny v1/v2 or SRG.
//!
//! The mapping model follows the clash policy of the Lunar reversal tooling:
//! exact member entries are first-wins, and a member name whose global
//! (owner-independent) target disagrees across owners is dropped as ambiguous
//! instead of being guessed. Every clash is recorded, not silently lost.
//!
//! All parsing is bounded and fail-closed: a count is checked against the
//! bytes that remain before it sizes anything, recursion has a depth cap, and
//! truncated or trailing input is an error, never a partial map.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

/// `0x05E8F046`, the first four bytes of every `.kin` payload.
pub const KIN_MAGIC: u32 = 99_151_942;
/// The only `.kin` layout version this module understands.
pub const KIN_VERSION: u8 = 1;

const MAX_KIN_CLASSES: usize = 1_000_000;
const MAX_KIN_DEPTH: usize = 256;
const MAX_POOL_STRINGS: usize = 1_000_000;
/// A class record is at least two empty strings and three counts.
const MIN_CLASS_RECORD: usize = 16;
/// Text mapping files are read whole; this keeps a hostile one from doing it.
const MAX_MAPPING_BYTES: usize = 256 << 20;
const MAX_MAPPING_ENTRIES: usize = 2_000_000;
const MAX_MEMBER_FALLBACK_DEPTH: usize = 64;

/// Everything that can go wrong while reading or writing a mapping set.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MappingError {
    Io(String),
    Format { offset: usize, message: String },
    Clash(String),
    PoolFull,
}

impl fmt::Display for MappingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            MappingError::Io(message) => write!(f, "{message}"),
            MappingError::Format { offset, message } => {
                write!(f, "mapping offset {offset}: {message}")
            }
            MappingError::Clash(message) => write!(f, "mapping clash: {message}"),
            MappingError::PoolFull => write!(f, "constant pool is full"),
        }
    }
}

impl std::error::Error for MappingError {}

impl From<std::io::Error> for MappingError {
    fn from(error: std::io::Error) -> Self {
        MappingError::Io(error.to_string())
    }
}

pub type MappingResult<T> = Result<T, MappingError>;

fn format_error(offset: usize, message: impl Into<String>) -> MappingError {
    MappingError::Format {
        offset,
        message: message.into(),
    }
}

// ------------------------------------------------------------------ .kin parse

/// One field or method row of a `.kin` class record.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KinMember {
    pub name: String,
    pub descriptor: String,
    pub named: String,
}

/// One class record of a `.kin` payload. `inner` entries are `Outer$Inner`
/// relative to this record's own obfuscated/named names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KinClass {
    pub obf: String,
    pub named: String,
    pub inner: Vec<KinClass>,
    pub fields: Vec<KinMember>,
    pub methods: Vec<KinMember>,
}

struct KinReader<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> KinReader<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self { data, pos: 0 }
    }

    fn offset(&self) -> usize {
        self.pos
    }

    fn remaining(&self) -> usize {
        self.data.len() - self.pos
    }

    fn take(&mut self, count: usize) -> MappingResult<&'a [u8]> {
        if count > self.remaining() {
            return Err(format_error(
                self.pos,
                format!("need {count} bytes, only {} remain", self.remaining()),
            ));
        }
        let slice = &self.data[self.pos..self.pos + count];
        self.pos += count;
        Ok(slice)
    }

    fn u8(&mut self) -> MappingResult<u8> {
        Ok(self.take(1)?[0])
    }

    fn u16(&mut self) -> MappingResult<u16> {
        let bytes = self.take(2)?;
        Ok(u16::from_be_bytes([bytes[0], bytes[1]]))
    }

    fn u32(&mut self) -> MappingResult<u32> {
        let bytes = self.take(4)?;
        Ok(u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
    }

    fn utf(&mut self) -> MappingResult<String> {
        let at = self.offset();
        let len = self.u16()? as usize;
        let raw = self.take(len)?;
        let text = std::str::from_utf8(raw)
            .map_err(|e| format_error(at, format!("string is not UTF-8: {e}")))?;
        Ok(text.to_string())
    }
}

/// Parses one `.kin` payload into its top-level class records.
pub fn parse_kin(data: &[u8]) -> MappingResult<Vec<KinClass>> {
    let mut reader = KinReader::new(data);
    let magic = reader.u32()?;
    if magic != KIN_MAGIC {
        return Err(format_error(
            0,
            format!("bad magic {magic:#010x}, expected {KIN_MAGIC:#010x}"),
        ));
    }
    let version = reader.u8()?;
    if version != KIN_VERSION {
        return Err(format_error(4, format!("unsupported version {version}")));
    }
    // The four bytes after the version byte are the rest of the version word
    // followed by a reserved byte. Older payloads read as zero; some builds put
    // a UTF-8 string pool there instead, so a non-zero value is consumed as one.
    let pool = reader.u32()?;
    if pool as usize > MAX_POOL_STRINGS {
        return Err(format_error(
            reader.offset() - 4,
            format!("string pool count {pool} exceeds limit {MAX_POOL_STRINGS}"),
        ));
    }
    for _ in 0..pool {
        reader.utf()?;
    }
    let class_count = reader.u32()? as usize;
    if class_count > MAX_KIN_CLASSES {
        return Err(format_error(
            reader.offset() - 4,
            format!("class count {class_count} exceeds limit {MAX_KIN_CLASSES}"),
        ));
    }
    if class_count
        .checked_mul(MIN_CLASS_RECORD)
        .map_or(true, |need| need > reader.remaining())
    {
        return Err(format_error(
            reader.offset(),
            format!(
                "class count {class_count} cannot fit in {} remaining bytes",
                reader.remaining()
            ),
        ));
    }
    let mut classes = Vec::with_capacity(class_count.min(4096));
    for _ in 0..class_count {
        classes.push(read_kin_class(&mut reader, 0)?);
    }
    if reader.remaining() != 0 {
        return Err(format_error(
            reader.offset(),
            format!("{} trailing bytes after mapping tree", reader.remaining()),
        ));
    }
    Ok(classes)
}

fn read_kin_class(reader: &mut KinReader<'_>, depth: usize) -> MappingResult<KinClass> {
    if depth >= MAX_KIN_DEPTH {
        return Err(format_error(
            reader.offset(),
            format!("class nesting exceeds limit {MAX_KIN_DEPTH}"),
        ));
    }
    let obf = reader.utf()?;
    let named = reader.utf()?;
    let inner_count = reader.u32()? as usize;
    if inner_count
        .checked_mul(MIN_CLASS_RECORD)
        .map_or(true, |need| need > reader.remaining())
    {
        return Err(format_error(
            reader.offset(),
            format!(
                "inner class count {inner_count} cannot fit in {} remaining bytes",
                reader.remaining()
            ),
        ));
    }
    let mut inner = Vec::with_capacity(inner_count.min(1024));
    for _ in 0..inner_count {
        inner.push(read_kin_class(reader, depth + 1)?);
    }
    let fields = read_kin_members(reader)?;
    let methods = read_kin_members(reader)?;
    Ok(KinClass {
        obf,
        named,
        inner,
        fields,
        methods,
    })
}

fn read_kin_members(reader: &mut KinReader<'_>) -> MappingResult<Vec<KinMember>> {
    let count = reader.u32()? as usize;
    // name + descriptor + named, each at least a two-byte length.
    if count
        .checked_mul(6)
        .map_or(true, |need| need > reader.remaining())
    {
        return Err(format_error(
            reader.offset(),
            format!(
                "member count {count} cannot fit in {} remaining bytes",
                reader.remaining()
            ),
        ));
    }
    let mut members = Vec::with_capacity(count.min(4096));
    for _ in 0..count {
        members.push(KinMember {
            name: reader.utf()?,
            descriptor: reader.utf()?,
            named: reader.utf()?,
        });
    }
    Ok(members)
}

// ------------------------------------------------------------------ model

/// What kind of element a recorded clash belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClashKind {
    Class,
    Field,
    Method,
    FieldGlobal,
    MethodGlobal,
}

impl ClashKind {
    pub fn label(self) -> &'static str {
        match self {
            ClashKind::Class => "class",
            ClashKind::Field => "field",
            ClashKind::Method => "method",
            ClashKind::FieldGlobal => "field-global",
            ClashKind::MethodGlobal => "method-global",
        }
    }
}

/// A collision between two mapping rows. Exact rows keep the first value;
/// global rows are dropped once their target is ambiguous.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Clash {
    pub kind: ClashKind,
    pub key: String,
    pub first: String,
    pub second: String,
}

/// One field row: its JVM descriptor and the name it maps to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FieldEntry {
    pub descriptor: String,
    pub named: String,
}

/// A flattened mapping set: classes, fields and methods, all keyed in the
/// obfuscated namespace and all carrying their descriptors.
#[derive(Debug, Clone, Default)]
pub struct Mappings {
    classes: BTreeMap<String, String>,
    /// owner -> field name -> (descriptor, named)
    fields: BTreeMap<String, BTreeMap<String, FieldEntry>>,
    /// owner -> (method name, descriptor) -> named
    methods: BTreeMap<String, BTreeMap<(String, String), String>>,
    /// owner-independent method fallback, keyed (name, descriptor)
    method_global: BTreeMap<(String, String), String>,
    /// owner-independent field fallback, keyed name
    field_global: BTreeMap<String, String>,
    method_global_ambiguous: BTreeSet<(String, String)>,
    field_global_ambiguous: BTreeSet<String>,
    method_strip_bases: BTreeSet<String>,
    field_strip_bases: BTreeSet<String>,
    clashes: Vec<Clash>,
}

impl Mappings {
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds a class row. The first target for an obfuscated name wins.
    pub fn add_class(&mut self, obf: &str, named: &str) {
        match self.classes.get(obf) {
            None => {
                self.classes.insert(obf.to_string(), named.to_string());
            }
            Some(old) if old == named => {}
            Some(old) => self.clashes.push(Clash {
                kind: ClashKind::Class,
                key: obf.to_string(),
                first: old.clone(),
                second: named.to_string(),
            }),
        }
    }

    /// Adds a field row. Fields are keyed by owner and name, as the `.kin`
    /// format and the Lunar remapper key them; a second row with a different
    /// descriptor or target is a clash and does not replace the first.
    pub fn add_field(&mut self, owner: &str, name: &str, descriptor: &str, named: &str) {
        let table = self.fields.entry(owner.to_string()).or_default();
        match table.get(name) {
            None => {
                table.insert(
                    name.to_string(),
                    FieldEntry {
                        descriptor: descriptor.to_string(),
                        named: named.to_string(),
                    },
                );
            }
            Some(old) if old.descriptor == descriptor && old.named == named => {}
            Some(old) => {
                let first = format!("{}:{}", old.named, old.descriptor);
                let second = format!("{named}:{descriptor}");
                self.clashes.push(Clash {
                    kind: ClashKind::Field,
                    key: format!("{owner}/{name}"),
                    first,
                    second,
                });
                return;
            }
        }
        self.add_field_global(name, named);
        self.record_strip_base(name, named, true);
    }

    /// Adds a method row, keyed by owner, name and full descriptor.
    pub fn add_method(&mut self, owner: &str, name: &str, descriptor: &str, named: &str) {
        let key = (name.to_string(), descriptor.to_string());
        let table = self.methods.entry(owner.to_string()).or_default();
        match table.get(&key) {
            None => {
                table.insert(key.clone(), named.to_string());
            }
            Some(old) if old == named => {}
            Some(old) => {
                self.clashes.push(Clash {
                    kind: ClashKind::Method,
                    key: format!("{owner}/{name}{descriptor}"),
                    first: old.clone(),
                    second: named.to_string(),
                });
                return;
            }
        }
        self.add_method_global(name, descriptor, named);
        self.record_strip_base(name, named, false);
    }

    fn add_field_global(&mut self, name: &str, named: &str) {
        if self.field_global_ambiguous.contains(name) {
            return;
        }
        match self.field_global.get(name) {
            None => {
                self.field_global.insert(name.to_string(), named.to_string());
            }
            Some(old) if old == named => {}
            Some(old) => {
                self.clashes.push(Clash {
                    kind: ClashKind::FieldGlobal,
                    key: name.to_string(),
                    first: old.clone(),
                    second: named.to_string(),
                });
                self.field_global.remove(name);
                self.field_global_ambiguous.insert(name.to_string());
            }
        }
    }

    fn add_method_global(&mut self, name: &str, descriptor: &str, named: &str) {
        let key = (name.to_string(), descriptor.to_string());
        if self.method_global_ambiguous.contains(&key) {
            return;
        }
        match self.method_global.get(&key) {
            None => {
                self.method_global.insert(key, named.to_string());
            }
            Some(old) if old == named => {}
            Some(old) => {
                self.clashes.push(Clash {
                    kind: ClashKind::MethodGlobal,
                    key: format!("{name}{descriptor}"),
                    first: old.clone(),
                    second: named.to_string(),
                });
                self.method_global.remove(&key);
                self.method_global_ambiguous.insert(key);
            }
        }
    }

    fn record_strip_base(&mut self, name: &str, named: &str, field: bool) {
        if let Some(index) = name.find("$v1_") {
            if index > 0 && named == &name[..index] {
                if field {
                    self.field_strip_bases.insert(name[..index].to_string());
                } else {
                    self.method_strip_bases.insert(name[..index].to_string());
                }
            }
        }
    }

    /// Merges another set into this one with the same first-wins policy.
    pub fn merge(&mut self, other: &Mappings) {
        for (obf, named) in &other.classes {
            self.add_class(obf, named);
        }
        for (owner, table) in &other.fields {
            for (name, entry) in table {
                self.add_field(owner, name, &entry.descriptor, &entry.named);
            }
        }
        for (owner, table) in &other.methods {
            for ((name, descriptor), named) in table {
                self.add_method(owner, name, descriptor, named);
            }
        }
    }

    /// Collects every record of `classes`, including nested inner classes,
    /// which are flattened to `Outer$Inner`.
    pub fn from_kin_classes(classes: &[KinClass]) -> Self {
        let mut mappings = Mappings::new();
        for class in classes {
            mappings.collect_kin(class, "", "");
        }
        mappings
    }

    /// Inner records carry their own names in the files seen so far, fully
    /// qualified (`Outer$Inner`); older payloads store just the suffix. A name
    /// that already starts with the parent prefix is kept, otherwise it is
    /// joined to it.
    fn collect_kin(&mut self, class: &KinClass, obf_prefix: &str, named_prefix: &str) {
        let obf = join_name(obf_prefix, &class.obf);
        let named = join_name(named_prefix, &class.named);
        self.add_class(&obf, &named);
        for field in &class.fields {
            self.add_field(&obf, &field.name, &field.descriptor, &field.named);
        }
        for method in &class.methods {
            self.add_method(&obf, &method.name, &method.descriptor, &method.named);
        }
        let obf_inner = format!("{obf}$");
        let named_inner = format!("{named}$");
        for inner in &class.inner {
            self.collect_kin(inner, &obf_inner, &named_inner);
        }
    }

    pub fn from_kin_bytes(data: &[u8]) -> MappingResult<Self> {
        Ok(Self::from_kin_classes(&parse_kin(data)?))
    }

    pub fn class_count(&self) -> usize {
        self.classes.len()
    }

    pub fn field_count(&self) -> usize {
        self.fields.values().map(BTreeMap::len).sum()
    }

    pub fn method_count(&self) -> usize {
        self.methods.values().map(BTreeMap::len).sum()
    }

    pub fn clashes(&self) -> &[Clash] {
        &self.clashes
    }

    pub fn classes(&self) -> &BTreeMap<String, String> {
        &self.classes
    }

    pub fn fields_of(&self, owner: &str) -> Option<&BTreeMap<String, FieldEntry>> {
        self.fields.get(owner)
    }

    pub fn methods_of(&self, owner: &str) -> Option<&BTreeMap<(String, String), String>> {
        self.methods.get(owner)
    }

    /// Every owner that has field rows (owners are not always class rows).
    pub fn field_owners(&self) -> impl Iterator<Item = &String> {
        self.fields.keys()
    }

    /// Every owner that has method rows.
    pub fn method_owners(&self) -> impl Iterator<Item = &String> {
        self.methods.keys()
    }

    fn known_owner(&self, owner: &str) -> bool {
        self.fields.contains_key(owner) || self.methods.contains_key(owner)
    }

    fn is_mc_name(name: &str) -> bool {
        name.contains("$v1_") || name.starts_with("func_") || name.starts_with("field_")
    }

    /// Maps one internal class name. Array descriptors map through their
    /// element type, and an unmapped inner class inherits its outer class's
    /// rename (`Outer$1` follows `Outer`).
    pub fn map_class(&self, name: &str) -> String {
        if name.starts_with('[') {
            return self
                .map_descriptor(name)
                .unwrap_or_else(|_| name.to_string());
        }
        if let Some(named) = self.classes.get(name) {
            return named.clone();
        }
        let mut index = name.rfind('$');
        while let Some(at) = index {
            if at == 0 {
                break;
            }
            if let Some(outer) = self.classes.get(&name[..at]) {
                return format!("{outer}{}", &name[at..]);
            }
            index = name[..at].rfind('$');
        }
        name.to_string()
    }

    /// Rewrites every class reference inside a JVM descriptor or generic
    /// signature. Bounded by a nesting cap and the input length.
    pub fn map_descriptor(&self, descriptor: &str) -> MappingResult<String> {
        let mut out = String::with_capacity(descriptor.len());
        map_descriptor_into(self, descriptor, &mut out, 0)?;
        Ok(out)
    }

    fn map_field_name(&self, owner: &str, name: &str, _descriptor: &str) -> Option<String> {
        let mapped_owner = self.map_class(owner);
        for candidate in [owner, mapped_owner.as_str()] {
            if let Some(entry) = self.fields.get(candidate).and_then(|table| table.get(name)) {
                return Some(entry.named.clone());
            }
        }
        if self.known_owner(&mapped_owner) || Self::is_mc_name(name) {
            if let Some(named) = self.field_global.get(name) {
                return Some(named.clone());
            }
        }
        if !name.starts_with("bridge$") {
            if let Some(at) = name.find("$v1_") {
                if at > 0 {
                    let base = &name[..at];
                    if self.field_strip_bases.contains(base) {
                        if let Some(entry) =
                            self.fields.get(&mapped_owner).and_then(|t| t.get(base))
                        {
                            return Some(entry.named.clone());
                        }
                        if let Some(named) = self.field_global.get(base) {
                            return Some(named.clone());
                        }
                        return Some(base.to_string());
                    }
                }
            }
        }
        None
    }

    fn map_method_name(
        &self,
        owner: &str,
        name: &str,
        descriptor: &str,
    ) -> Option<String> {
        let mapped_owner = self.map_class(owner);
        let mapped_descriptor = self
            .map_descriptor(descriptor)
            .unwrap_or_else(|_| descriptor.to_string());
        for candidate in [owner, mapped_owner.as_str()] {
            if let Some(table) = self.methods.get(candidate) {
                if let Some(named) = table.get(&(name.to_string(), mapped_descriptor.clone())) {
                    return Some(named.clone());
                }
                if let Some(named) = table.get(&(name.to_string(), descriptor.to_string())) {
                    return Some(named.clone());
                }
            }
        }
        if self.known_owner(&mapped_owner) || Self::is_mc_name(name) {
            if let Some(named) = self.method_global.get(&(name.to_string(), mapped_descriptor.clone()))
            {
                return Some(named.clone());
            }
            if let Some(named) =
                self.method_global.get(&(name.to_string(), descriptor.to_string()))
            {
                return Some(named.clone());
            }
        }
        if !name.starts_with("bridge$") {
            if let Some(at) = name.find("$v1_") {
                if at > 0 {
                    let base = &name[..at];
                    if self.method_strip_bases.contains(base) {
                        if let Some(table) = self.methods.get(&mapped_owner) {
                            if let Some(named) =
                                table.get(&(base.to_string(), mapped_descriptor.clone()))
                            {
                                return Some(named.clone());
                            }
                            if let Some(named) =
                                table.get(&(base.to_string(), descriptor.to_string()))
                            {
                                return Some(named.clone());
                            }
                        }
                        if let Some(named) = self
                            .method_global
                            .get(&(base.to_string(), mapped_descriptor.clone()))
                        {
                            return Some(named.clone());
                        }
                        if let Some(named) =
                            self.method_global.get(&(base.to_string(), descriptor.to_string()))
                        {
                            return Some(named.clone());
                        }
                        return Some(base.to_string());
                    }
                }
            }
        }
        None
    }

    /// Resolves a field reference. `owner` is the internal class name as it
    /// appears in the artifact; the descriptor is used where the table has it.
    pub fn map_field(&self, owner: &str, name: &str, descriptor: &str) -> Option<String> {
        self.map_field_name(owner, name, descriptor)
    }

    /// Resolves a method reference, descriptor included.
    pub fn map_method(&self, owner: &str, name: &str, descriptor: &str) -> Option<String> {
        self.map_method_name(owner, name, descriptor)
    }

    // ------------------------------------------------------------- writers

    /// TSRG: a class line at column zero and tab-indented member lines.
    /// Fields have no descriptor in TSRG; methods carry theirs.
    pub fn to_tsrg(&self) -> String {
        let mut out = String::new();
        for (obf, named) in &self.classes {
            out.push_str(obf);
            out.push(' ');
            out.push_str(named);
            out.push('\n');
            if let Some(fields) = self.fields.get(obf) {
                for (name, entry) in fields {
                    out.push('\t');
                    out.push_str(name);
                    out.push(' ');
                    out.push_str(&entry.named);
                    out.push('\n');
                }
            }
            if let Some(methods) = self.methods.get(obf) {
                for ((name, descriptor), named) in methods {
                    out.push('\t');
                    out.push_str(name);
                    out.push(' ');
                    out.push_str(descriptor);
                    out.push(' ');
                    out.push_str(named);
                    out.push('\n');
                }
            }
        }
        out
    }

    /// Tiny v2 (`tiny 2 0 obf named`): one `c` line per class with indented
    /// `f`/`m` lines, descriptors in the source namespace.
    pub fn to_tiny_v2(&self) -> String {
        let mut out = String::from("tiny\t2\t0\tobf\tnamed\n");
        for (obf, named) in &self.classes {
            out.push_str("c\t");
            out.push_str(&tiny_escape(obf));
            out.push('\t');
            out.push_str(&tiny_escape(named));
            out.push('\n');
            if let Some(fields) = self.fields.get(obf) {
                for (name, entry) in fields {
                    if entry.descriptor.is_empty() {
                        continue;
                    }
                    out.push_str("\tf\t");
                    out.push_str(&tiny_escape(&entry.descriptor));
                    out.push('\t');
                    out.push_str(&tiny_escape(name));
                    out.push('\t');
                    out.push_str(&tiny_escape(&entry.named));
                    out.push('\n');
                }
            }
            if let Some(methods) = self.methods.get(obf) {
                for ((name, descriptor), named) in methods {
                    out.push_str("\tm\t");
                    out.push_str(&tiny_escape(descriptor));
                    out.push('\t');
                    out.push_str(&tiny_escape(name));
                    out.push('\t');
                    out.push_str(&tiny_escape(named));
                    out.push('\n');
                }
            }
        }
        out
    }

    /// Tiny v1 (`v1 obf named`), flat `CLASS`/`FIELD`/`METHOD` rows.
    pub fn to_tiny_v1(&self) -> String {
        let mut out = String::from("v1\tobf\tnamed\n");
        for (obf, named) in &self.classes {
            out.push_str("CLASS\t");
            out.push_str(&tiny_escape(obf));
            out.push('\t');
            out.push_str(&tiny_escape(named));
            out.push('\n');
        }
        for (owner, fields) in &self.fields {
            for (name, entry) in fields {
                if entry.descriptor.is_empty() {
                    continue;
                }
                out.push_str("FIELD\t");
                out.push_str(&tiny_escape(owner));
                out.push('\t');
                out.push_str(&tiny_escape(&entry.descriptor));
                out.push('\t');
                out.push_str(&tiny_escape(name));
                out.push('\t');
                out.push_str(&tiny_escape(&entry.named));
                out.push('\n');
            }
        }
        for (owner, methods) in &self.methods {
            for ((name, descriptor), named) in methods {
                out.push_str("METHOD\t");
                out.push_str(&tiny_escape(owner));
                out.push('\t');
                out.push_str(&tiny_escape(descriptor));
                out.push('\t');
                out.push_str(&tiny_escape(name));
                out.push('\t');
                out.push_str(&tiny_escape(named));
                out.push('\n');
            }
        }
        out
    }

    /// SRG (`CL:`, `FD:`, `MD:`), internal names and full descriptors.
    pub fn to_srg(&self) -> String {
        let mut out = String::new();
        for (obf, named) in &self.classes {
            out.push_str("CL: ");
            out.push_str(obf);
            out.push(' ');
            out.push_str(named);
            out.push('\n');
        }
        for (owner, fields) in &self.fields {
            for (name, entry) in fields {
                out.push_str("FD: ");
                out.push_str(owner);
                out.push('/');
                out.push_str(name);
                out.push(' ');
                out.push_str(&self.map_class(owner));
                out.push('/');
                out.push_str(&entry.named);
                out.push('\n');
            }
        }
        for (owner, methods) in &self.methods {
            for ((name, descriptor), named) in methods {
                out.push_str("MD: ");
                out.push_str(owner);
                out.push('/');
                out.push_str(name);
                out.push(' ');
                out.push_str(descriptor);
                out.push(' ');
                out.push_str(&self.map_class(owner));
                out.push('/');
                out.push_str(named);
                out.push(' ');
                out.push_str(descriptor);
                out.push('\n');
            }
        }
        out
    }

    /// Renders the set in `format`. `.kin` is an input format only.
    pub fn render(&self, format: MappingFormat) -> MappingResult<String> {
        match format {
            MappingFormat::Kin => Err(format_error(
                0,
                ".kin output is not defined; write tsrg, tiny or srg",
            )),
            MappingFormat::Tsrg => Ok(self.to_tsrg()),
            MappingFormat::TinyV1 => Ok(self.to_tiny_v1()),
            MappingFormat::TinyV2 => Ok(self.to_tiny_v2()),
            MappingFormat::Srg => Ok(self.to_srg()),
        }
    }

    // ------------------------------------------------------------- readers

    /// Parses a text mapping file (`tsrg`, `tiny` v1/v2 or `srg`).
    pub fn parse_text(data: &str, format: MappingFormat) -> MappingResult<Self> {
        if data.len() > MAX_MAPPING_BYTES {
            return Err(format_error(
                0,
                format!("mapping file is {} bytes, limit is {MAX_MAPPING_BYTES}", data.len()),
            ));
        }
        match format {
            MappingFormat::Tsrg => parse_tsrg(data),
            MappingFormat::TinyV1 => parse_tiny_v1(data),
            MappingFormat::TinyV2 => parse_tiny_v2(data),
            MappingFormat::Srg => parse_srg(data),
            MappingFormat::Kin => Err(format_error(0, "kin is binary; use from_kin_bytes")),
        }
    }
}

fn join_name(prefix: &str, name: &str) -> String {
    if prefix.is_empty() || name.starts_with(prefix) {
        name.to_string()
    } else {
        format!("{prefix}{name}")
    }
}

fn map_descriptor_into(
    mappings: &Mappings,
    text: &str,
    out: &mut String,
    depth: usize,
) -> MappingResult<()> {
    if depth > MAX_MEMBER_FALLBACK_DEPTH {
        return Err(format_error(
            0,
            format!("descriptor nesting exceeds limit {MAX_MEMBER_FALLBACK_DEPTH}"),
        ));
    }
    let bytes = text.as_bytes();
    let mut index = 0usize;
    while index < bytes.len() {
        let ch = bytes[index] as char;
        if ch == 'L' {
            let start = index + 1;
            let mut end = start;
            while end < bytes.len() && bytes[end] != b';' && bytes[end] != b'<' {
                end += 1;
            }
            if end >= bytes.len() {
                // Not a well-formed class token; keep the rest verbatim.
                out.push_str(&text[index..]);
                return Ok(());
            }
            let class = &text[start..end];
            out.push('L');
            out.push_str(&mappings.map_class(class));
            index = end;
            if bytes[index] == b'<' {
                // Generic type arguments: copy the brackets and keep mapping
                // the nested type signatures until the matching '>'.
                let mut nesting = 0usize;
                while index < bytes.len() {
                    match bytes[index] {
                        b'<' => {
                            nesting += 1;
                            if nesting > MAX_MEMBER_FALLBACK_DEPTH {
                                return Err(format_error(
                                    0,
                                    "generic signature nesting is unbounded",
                                ));
                            }
                            out.push('<');
                            index += 1;
                        }
                        b'>' => {
                            nesting -= 1;
                            out.push('>');
                            index += 1;
                            if nesting == 0 {
                                break;
                            }
                        }
                        b'L' => {
                            // A nested class token: map its name and leave the
                            // cursor on a following '<' or ';'.
                            let local_start = index + 1;
                            let mut local_end = local_start;
                            while local_end < bytes.len()
                                && bytes[local_end] != b';'
                                && bytes[local_end] != b'<'
                            {
                                local_end += 1;
                            }
                            if local_end >= bytes.len() {
                                out.push_str(&text[index..]);
                                return Ok(());
                            }
                            out.push('L');
                            out.push_str(&mappings.map_class(&text[local_start..local_end]));
                            index = local_end;
                        }
                        b'T' => {
                            // A type variable ends at ';', but a formal type
                            // parameter is `TName:` followed by a bound that
                            // still needs mapping.
                            out.push('T');
                            index += 1;
                            while index < bytes.len()
                                && bytes[index] != b';'
                                && bytes[index] != b':'
                            {
                                out.push(bytes[index] as char);
                                index += 1;
                            }
                            if index < bytes.len() && bytes[index] == b':' {
                                out.push(':');
                                index += 1;
                            }
                        }
                        other => {
                            out.push(other as char);
                            index += 1;
                        }
                    }
                }
            }
            if index < bytes.len() && bytes[index] == b';' {
                out.push(';');
                index += 1;
            }
            continue;
        }
        if ch == 'T' {
            // A type variable (`TT;`) or a formal type parameter (`TT:` bound).
            out.push('T');
            index += 1;
            while index < bytes.len() && bytes[index] != b';' && bytes[index] != b':' {
                out.push(bytes[index] as char);
                index += 1;
            }
            if index < bytes.len() {
                out.push(bytes[index] as char);
                index += 1;
            }
            continue;
        }
        out.push(ch);
        index += 1;
    }
    Ok(())
}

// ------------------------------------------------------------------ text formats

/// The mapping file formats the module reads and writes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MappingFormat {
    Kin,
    Tsrg,
    TinyV1,
    TinyV2,
    Srg,
}

impl MappingFormat {
    /// `tiny` means Tiny v2; `tiny1`/`tiny2` are accepted explicitly.
    pub fn parse(text: &str) -> Option<Self> {
        match text.to_ascii_lowercase().as_str() {
            "kin" => Some(MappingFormat::Kin),
            "tsrg" => Some(MappingFormat::Tsrg),
            "tiny" | "tiny2" | "tiny-v2" => Some(MappingFormat::TinyV2),
            "tiny1" | "tiny-v1" => Some(MappingFormat::TinyV1),
            "srg" => Some(MappingFormat::Srg),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            MappingFormat::Kin => "kin",
            MappingFormat::Tsrg => "tsrg",
            MappingFormat::TinyV1 => "tiny-v1",
            MappingFormat::TinyV2 => "tiny-v2",
            MappingFormat::Srg => "srg",
        }
    }
}

impl fmt::Display for MappingFormat {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// Detects a mapping format from the file name first, then from content.
pub fn detect_format(path: &std::path::Path, data: &[u8]) -> MappingFormat {
    if path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.eq_ignore_ascii_case("kin"))
        .unwrap_or(false)
    {
        return MappingFormat::Kin;
    }
    if data.len() >= 4 && u32::from_be_bytes([data[0], data[1], data[2], data[3]]) == KIN_MAGIC {
        return MappingFormat::Kin;
    }
    let head = String::from_utf8_lossy(&data[..data.len().min(64)]);
    if head.starts_with("tiny") {
        MappingFormat::TinyV2
    } else if head.starts_with("v1") {
        MappingFormat::TinyV1
    } else if head.starts_with("CL:") || head.contains("\nCL:") {
        MappingFormat::Srg
    } else {
        MappingFormat::Tsrg
    }
}

fn tiny_escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\0' => out.push_str("\\0"),
            other => out.push(other),
        }
    }
    out
}

fn tiny_unescape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars();
    while let Some(ch) = chars.next() {
        if ch != '\\' {
            out.push(ch);
            continue;
        }
        match chars.next() {
            Some('n') => out.push('\n'),
            Some('r') => out.push('\r'),
            Some('t') => out.push('\t'),
            Some('0') => out.push('\0'),
            Some('\\') => out.push('\\'),
            Some(other) => {
                out.push('\\');
                out.push(other);
            }
            None => out.push('\\'),
        }
    }
    out
}

fn check_entry_cap(count: &mut usize, offset: usize) -> MappingResult<()> {
    *count += 1;
    if *count > MAX_MAPPING_ENTRIES {
        return Err(format_error(
            offset,
            format!("mapping has more than {MAX_MAPPING_ENTRIES} entries"),
        ));
    }
    Ok(())
}

fn parse_tsrg(data: &str) -> MappingResult<Mappings> {
    let mut mappings = Mappings::new();
    let mut current: Option<String> = None;
    let mut entries = 0usize;
    for (line_no, line) in data.lines().enumerate() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let indented = line.starts_with('\t') || line.starts_with(' ');
        let parts: Vec<&str> = trimmed.split_whitespace().collect();
        if !indented {
            if parts.len() != 2 {
                return Err(format_error(
                    0,
                    format!("line {}: class row needs 2 columns, got {}", line_no + 1, parts.len()),
                ));
            }
            check_entry_cap(&mut entries, 0)?;
            mappings.add_class(parts[0], parts[1]);
            current = Some(parts[0].to_string());
            continue;
        }
        let owner = current.clone().ok_or_else(|| {
            format_error(0, format!("line {}: member row before any class row", line_no + 1))
        })?;
        check_entry_cap(&mut entries, 0)?;
        match parts.len() {
            2 => mappings.add_field(&owner, parts[0], "", parts[1]),
            3 => mappings.add_method(&owner, parts[0], parts[1], parts[2]),
            other => {
                return Err(format_error(
                    0,
                    format!("line {}: member row needs 2 or 3 columns, got {other}", line_no + 1),
                ))
            }
        }
    }
    Ok(mappings)
}

fn parse_tiny_v1(data: &str) -> MappingResult<Mappings> {
    let mut mappings = Mappings::new();
    let mut entries = 0usize;
    let mut saw_header = false;
    for (line_no, line) in data.lines().enumerate() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let parts: Vec<&str> = trimmed.split('\t').collect();
        match parts[0] {
            "v1" => {
                saw_header = true;
                if parts.len() < 3 {
                    return Err(format_error(
                        0,
                        format!("line {}: v1 header needs source and target namespaces", line_no + 1),
                    ));
                }
            }
            "CLASS" if parts.len() == 3 => {
                check_entry_cap(&mut entries, 0)?;
                mappings.add_class(&tiny_unescape(parts[1]), &tiny_unescape(parts[2]));
            }
            "FIELD" if parts.len() == 5 => {
                check_entry_cap(&mut entries, 0)?;
                mappings.add_field(
                    &tiny_unescape(parts[1]),
                    &tiny_unescape(parts[3]),
                    &tiny_unescape(parts[2]),
                    &tiny_unescape(parts[4]),
                );
            }
            "METHOD" if parts.len() == 5 => {
                check_entry_cap(&mut entries, 0)?;
                mappings.add_method(
                    &tiny_unescape(parts[1]),
                    &tiny_unescape(parts[3]),
                    &tiny_unescape(parts[2]),
                    &tiny_unescape(parts[4]),
                );
            }
            _ => {
                return Err(format_error(
                    0,
                    format!("line {}: bad tiny v1 row {:?}", line_no + 1, trimmed),
                ))
            }
        }
    }
    if !saw_header {
        return Err(format_error(0, "tiny v1 file has no v1 header"));
    }
    Ok(mappings)
}

fn parse_tiny_v2(data: &str) -> MappingResult<Mappings> {
    let mut mappings = Mappings::new();
    let mut entries = 0usize;
    let mut header_seen = false;
    let mut current: Option<String> = None;
    for (line_no, line) in data.lines().enumerate() {
        if line.is_empty() {
            continue;
        }
        if line.starts_with("tiny\t") || line.starts_with("tiny ") {
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.len() < 5 || parts[1] != "2" {
                return Err(format_error(
                    0,
                    format!("line {}: only tiny v2 is supported here", line_no + 1),
                ));
            }
            header_seen = true;
            continue;
        }
        let indented = line.starts_with('\t');
        let row = line.strip_prefix('\t').unwrap_or(line);
        let parts: Vec<&str> = row.split('\t').collect();
        check_entry_cap(&mut entries, 0)?;
        match (indented, parts[0]) {
            (false, "c") if parts.len() >= 3 => {
                let source = tiny_unescape(parts[1]);
                let target = tiny_unescape(parts[2]);
                mappings.add_class(&source, &target);
                current = Some(source);
            }
            (true, "f") if parts.len() >= 4 => {
                let owner = current.clone().ok_or_else(|| {
                    format_error(0, format!("line {}: field before any class", line_no + 1))
                })?;
                mappings.add_field(
                    &owner,
                    &tiny_unescape(parts[2]),
                    &tiny_unescape(parts[1]),
                    &tiny_unescape(parts[3]),
                );
            }
            (true, "m") if parts.len() >= 4 => {
                let owner = current.clone().ok_or_else(|| {
                    format_error(0, format!("line {}: method before any class", line_no + 1))
                })?;
                mappings.add_method(
                    &owner,
                    &tiny_unescape(parts[2]),
                    &tiny_unescape(parts[1]),
                    &tiny_unescape(parts[3]),
                );
            }
            _ => {
                return Err(format_error(
                    0,
                    format!("line {}: unsupported tiny v2 row {:?}", line_no + 1, line),
                ))
            }
        }
    }
    if !header_seen {
        return Err(format_error(0, "tiny v2 file has no header"));
    }
    Ok(mappings)
}

fn parse_srg(data: &str) -> MappingResult<Mappings> {
    let mut mappings = Mappings::new();
    let mut entries = 0usize;
    for (line_no, line) in data.lines().enumerate() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let parts: Vec<&str> = trimmed.split_whitespace().collect();
        check_entry_cap(&mut entries, 0)?;
        match parts[0] {
            "CL:" if parts.len() == 3 => mappings.add_class(parts[1], parts[2]),
            "FD:" if parts.len() == 3 => {
                let (owner, name) = split_owner(parts[1])?;
                let (_, named) = split_owner(parts[2])?;
                mappings.add_field(owner, name, "", named);
            }
            "MD:" if parts.len() == 5 => {
                let (owner, name) = split_owner(parts[1])?;
                let (_, named) = split_owner(parts[3])?;
                mappings.add_method(owner, name, parts[2], named);
            }
            "PK:" => {}
            _ => {
                return Err(format_error(
                    0,
                    format!("line {}: unsupported srg row {:?}", line_no + 1, trimmed),
                ))
            }
        }
    }
    Ok(mappings)
}

fn split_owner(name: &str) -> MappingResult<(&str, &str)> {
    name.rsplit_once('/')
        .ok_or_else(|| format_error(0, format!("{name:?} has no owner separator")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn utf(out: &mut Vec<u8>, text: &str) {
        out.extend_from_slice(&(text.len() as u16).to_be_bytes());
        out.extend_from_slice(text.as_bytes());
    }

    fn member(out: &mut Vec<u8>, name: &str, descriptor: &str, named: &str) {
        utf(out, name);
        utf(out, descriptor);
        utf(out, named);
    }

    fn class_record(
        out: &mut Vec<u8>,
        obf: &str,
        named: &str,
        inner: &[(&str, &str)],
        fields: &[(&str, &str, &str)],
        methods: &[(&str, &str, &str)],
    ) {
        utf(out, obf);
        utf(out, named);
        out.extend_from_slice(&(inner.len() as u32).to_be_bytes());
        for (inner_obf, inner_named) in inner {
            class_record(out, inner_obf, inner_named, &[], &[], &[]);
        }
        out.extend_from_slice(&(fields.len() as u32).to_be_bytes());
        for (name, descriptor, target) in fields {
            member(out, name, descriptor, target);
        }
        out.extend_from_slice(&(methods.len() as u32).to_be_bytes());
        for (name, descriptor, target) in methods {
            member(out, name, descriptor, target);
        }
    }

    fn kin_bytes(classes: &[(&str, &str, &[(&str, &str)], &[(&str, &str, &str)], &[(&str, &str, &str)])]) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(&KIN_MAGIC.to_be_bytes());
        out.push(KIN_VERSION);
        out.extend_from_slice(&[0, 0, 0, 0]); // version word tail + reserved
        out.extend_from_slice(&(classes.len() as u32).to_be_bytes());
        for (obf, named, inner, fields, methods) in classes {
            class_record(&mut out, obf, named, inner, fields, methods);
        }
        out
    }

    fn sample() -> Mappings {
        Mappings::from_kin_classes(&parse_kin(&kin_bytes(&[
            (
                "a",
                "com/example/Alpha",
                &[("b", "Inner")],
                &[("x", "I", "count"), ("y", "Ljava/lang/String;", "name")],
                &[("m", "()V", "run"), ("n", "(La;)La;", "self")],
            ),
            ("c", "com/example/Beta", &[], &[], &[("m", "()V", "run")]),
        ]))
        .expect("parse"))
    }

    #[test]
    fn kin_parses_a_nested_class_tree() {
        let classes = parse_kin(&kin_bytes(&[(
            "a",
            "com/example/Alpha",
            &[("b", "Inner"), ("c", "Other")],
            &[("x", "I", "count")],
            &[("m", "(La;)V", "run")],
        )]))
        .expect("parse");
        assert_eq!(classes.len(), 1);
        assert_eq!(classes[0].inner.len(), 2);
        assert_eq!(classes[0].inner[0].named, "Inner");
        assert_eq!(classes[0].fields[0].descriptor, "I");
    }

    #[test]
    fn kin_inner_names_are_flattened_with_the_dollar_prefix() {
        let mappings = sample();
        assert_eq!(mappings.map_class("a"), "com/example/Alpha");
        assert_eq!(mappings.map_class("a$b"), "com/example/Alpha$Inner");
        // An unmapped anonymous inner class follows its outer class.
        assert_eq!(mappings.map_class("a$b$1"), "com/example/Alpha$Inner$1");
    }

    #[test]
    fn kin_with_a_string_pool_is_read_too() {
        let mut out = Vec::new();
        out.extend_from_slice(&KIN_MAGIC.to_be_bytes());
        out.push(KIN_VERSION);
        out.extend_from_slice(&1u32.to_be_bytes()); // one pool string
        utf(&mut out, "ignored");
        out.extend_from_slice(&1u32.to_be_bytes());
        class_record(&mut out, "a", "A", &[], &[], &[]);
        let classes = parse_kin(&out).expect("parse");
        assert_eq!(classes[0].named, "A");
    }

    #[test]
    fn kin_rejects_bad_magic_truncation_and_trailing_bytes() {
        let good = kin_bytes(&[("a", "A", &[], &[], &[])]);
        let mut bad = good.clone();
        bad[0] ^= 0xFF;
        assert!(parse_kin(&bad).is_err());

        assert!(parse_kin(&good[..good.len() - 1]).is_err());

        let mut trailing = good.clone();
        trailing.push(0);
        assert!(parse_kin(&trailing).is_err());
    }

    #[test]
    fn kin_class_count_is_bounded_before_allocation() {
        let mut out = Vec::new();
        out.extend_from_slice(&KIN_MAGIC.to_be_bytes());
        out.push(KIN_VERSION);
        out.extend_from_slice(&[0, 0, 0, 0]);
        out.extend_from_slice(&u32::MAX.to_be_bytes());
        assert!(parse_kin(&out).is_err());
    }

    #[test]
    fn kin_nesting_is_depth_capped() {
        let mut out = Vec::new();
        out.extend_from_slice(&KIN_MAGIC.to_be_bytes());
        out.push(KIN_VERSION);
        out.extend_from_slice(&[0, 0, 0, 0]);
        out.extend_from_slice(&1u32.to_be_bytes());
        // A chain of classes each with one inner: build from the inside out.
        let mut body = Vec::new();
        class_record(&mut body, "z", "Z", &[], &[], &[]);
        for _ in 0..MAX_KIN_DEPTH {
            let mut wrapper = Vec::new();
            utf(&mut wrapper, "a");
            utf(&mut wrapper, "A");
            wrapper.extend_from_slice(&1u32.to_be_bytes());
            wrapper.extend_from_slice(&body);
            wrapper.extend_from_slice(&0u32.to_be_bytes());
            wrapper.extend_from_slice(&0u32.to_be_bytes());
            body = wrapper;
        }
        out.extend_from_slice(&body);
        assert!(parse_kin(&out).is_err(), "depth cap must stop the chain");
    }

    #[test]
    fn exact_clashes_keep_the_first_row_and_are_recorded() {
        let mut mappings = Mappings::new();
        mappings.add_class("a", "A");
        mappings.add_class("a", "B");
        mappings.add_method("a", "m", "()V", "first");
        mappings.add_method("a", "m", "()V", "second");
        assert_eq!(mappings.map_class("a"), "A");
        assert_eq!(mappings.map_method("a", "m", "()V").as_deref(), Some("first"));
        assert_eq!(mappings.clashes().len(), 2);
    }

    #[test]
    fn ambiguous_global_targets_are_dropped() {
        let mut mappings = Mappings::new();
        // MC-shaped names are the ones that consult the global fallback.
        mappings.add_method("a", "func_1", "()V", "one");
        mappings.add_method("b", "func_1", "()V", "two");
        // Global fallback for an owner with no exact row is now ambiguous.
        assert_eq!(mappings.map_method("unrelated/Owner", "func_1", "()V"), None);
        // Exact rows still resolve.
        assert_eq!(
            mappings.map_method("a", "func_1", "()V").as_deref(),
            Some("one")
        );
        assert!(mappings
            .clashes()
            .iter()
            .any(|c| c.kind == ClashKind::MethodGlobal));

        // Agreeing targets are not a clash.
        let mut same = Mappings::new();
        same.add_method("a", "func_1", "()V", "one");
        same.add_method("b", "func_1", "()V", "one");
        assert_eq!(
            same.map_method("unrelated/Owner", "func_1", "()V")
                .as_deref(),
            Some("one")
        );
        assert!(same.clashes().is_empty());
    }

    #[test]
    fn mapping_outputs_are_golden() {
        let mappings = sample();
        assert_eq!(
            mappings.to_tsrg(),
            "a com/example/Alpha\n\
             \tx count\n\
             \ty name\n\
             \tm ()V run\n\
             \tn (La;)La; self\n\
             a$b com/example/Alpha$Inner\n\
             c com/example/Beta\n\
             \tm ()V run\n"
        );
        assert_eq!(
            mappings.to_tiny_v2(),
            "tiny\t2\t0\tobf\tnamed\n\
             c\ta\tcom/example/Alpha\n\
             \tf\tI\tx\tcount\n\
             \tf\tLjava/lang/String;\ty\tname\n\
             \tm\t()V\tm\trun\n\
             \tm\t(La;)La;\tn\tself\n\
             c\ta$b\tcom/example/Alpha$Inner\n\
             c\tc\tcom/example/Beta\n\
             \tm\t()V\tm\trun\n"
        );
        assert_eq!(
            mappings.to_tiny_v1(),
            "v1\tobf\tnamed\n\
             CLASS\ta\tcom/example/Alpha\n\
             CLASS\ta$b\tcom/example/Alpha$Inner\n\
             CLASS\tc\tcom/example/Beta\n\
             FIELD\ta\tI\tx\tcount\n\
             FIELD\ta\tLjava/lang/String;\ty\tname\n\
             METHOD\ta\t()V\tm\trun\n\
             METHOD\ta\t(La;)La;\tn\tself\n\
             METHOD\tc\t()V\tm\trun\n"
        );
        assert_eq!(
            mappings.to_srg(),
            "CL: a com/example/Alpha\n\
             CL: a$b com/example/Alpha$Inner\n\
             CL: c com/example/Beta\n\
             FD: a/x com/example/Alpha/count\n\
             FD: a/y com/example/Alpha/name\n\
             MD: a/m ()V com/example/Alpha/run ()V\n\
             MD: a/n (La;)La; com/example/Alpha/self (La;)La;\n\
             MD: c/m ()V com/example/Beta/run ()V\n"
        );
    }

    #[test]
    fn tiny_v2_round_trips_through_the_reader() {
        let original = sample();
        let text = original.to_tiny_v2();
        let parsed = Mappings::parse_text(&text, MappingFormat::TinyV2).expect("parse");
        assert_eq!(parsed.to_tsrg(), original.to_tsrg());
        assert_eq!(parsed.class_count(), original.class_count());
        assert_eq!(parsed.method_count(), original.method_count());
    }

    #[test]
    fn tiny_v1_round_trips_through_the_reader() {
        let original = sample();
        let parsed =
            Mappings::parse_text(&original.to_tiny_v1(), MappingFormat::TinyV1).expect("parse");
        assert_eq!(parsed.to_tsrg(), original.to_tsrg());
    }

    #[test]
    fn tsrg_and_srg_round_trip_class_and_method_rows() {
        let original = sample();
        let tsrg = Mappings::parse_text(&original.to_tsrg(), MappingFormat::Tsrg).expect("tsrg");
        assert_eq!(tsrg.to_tsrg(), original.to_tsrg());
        assert_eq!(tsrg.map_class("a"), "com/example/Alpha");

        let srg = Mappings::parse_text(&original.to_srg(), MappingFormat::Srg).expect("srg");
        assert_eq!(srg.to_srg(), original.to_srg());
        assert_eq!(
            srg.map_method("a", "m", "()V").as_deref(),
            Some("run")
        );
    }

    #[test]
    fn tiny_fixture_with_escapes_parses() {
        let text = "tiny\t2\t0\tobf\tnamed\n\
                    c\ta\tA\n\
                    \tm\t()V\tm\\trun\tgo\n";
        let mappings = Mappings::parse_text(text, MappingFormat::TinyV2).expect("parse");
        assert_eq!(mappings.map_class("a"), "A");
        assert_eq!(mappings.map_method("a", "m\trun", "()V").as_deref(), Some("go"));
    }

    #[test]
    fn descriptor_remap_is_descriptor_aware() {
        let mappings = sample();
        assert_eq!(
            mappings.map_descriptor("(La;[La$b;Ljava/lang/String;)La;").expect("map"),
            "(Lcom/example/Alpha;[Lcom/example/Alpha$Inner;Ljava/lang/String;)Lcom/example/Alpha;"
        );
        // Generic signatures carry class names too.
        assert_eq!(
            mappings.map_descriptor("Ljava/util/List<La;>;").expect("map"),
            "Ljava/util/List<Lcom/example/Alpha;>;"
        );
    }

    #[test]
    fn parses_a_real_lunar_mapping_when_present() {
        let Ok(home) = std::env::var("USERPROFILE") else {
            return;
        };
        let jar = std::path::Path::new(&home)
            .join(".lunarclient/offline/multiver/lunar-platform-mappings-v1_8.jar");
        if !jar.exists() {
            return;
        }
        let mut archive = crate::zip::ZipArchive::open(&jar).expect("open mappings jar");
        let Some(index) = archive
            .entries()
            .iter()
            .position(|entry| entry.name.ends_with("v1_8_inflight_vanilla.kin"))
        else {
            return;
        };
        let data = archive.read_index(index).expect("read kin");
        let mappings = Mappings::from_kin_bytes(&data).expect("parse kin");
        assert!(mappings.class_count() > 1000);
        assert!(mappings.method_count() > 10_000);
        // Vanilla rows are identity in the inflight table; the parse proves
        // the tree and descriptors came through.
        assert_eq!(
            mappings.map_class("net/minecraft/client/Minecraft"),
            "net/minecraft/client/Minecraft"
        );
    }

    #[test]
    fn format_detection_prefers_content_then_extension() {
        let path = std::path::Path::new("x.kin");
        assert_eq!(detect_format(path, b"whatever"), MappingFormat::Kin);
        assert_eq!(
            detect_format(std::path::Path::new("x.txt"), b"tiny\t2\t0\ta\tb\n"),
            MappingFormat::TinyV2
        );
        assert_eq!(
            detect_format(std::path::Path::new("x.txt"), b"CL: a b\n"),
            MappingFormat::Srg
        );
        assert_eq!(
            detect_format(std::path::Path::new("x.txt"), b"a b\n\tm ()V n\n"),
            MappingFormat::Tsrg
        );
    }
}
