//! JVM class-file parser (through Java 21 / class version 65).
//!
//! Produces a fully resolved model: class name, super class, interfaces, fields with
//! their constant values, methods with decoded bytecode, and the attributes the
//! decompiler cares about (`Signature`, `Exceptions`, `BootstrapMethods`,
//! `InnerClasses`, `SourceFile`). Constant-pool indices are resolved to names during
//! the parse so later stages never touch the pool.
//!
//! The parser treats its input as hostile: every read is bounds checked, lengths are
//! validated against the bytes that remain before anything is allocated, constant-pool
//! references are validated against the tag they are supposed to point at, and the
//! whole file is capped by [`MAX_CLASS_BYTES`]. Failures are [`ClassError`]s carrying
//! the absolute byte offset: `class file offset N: reason`.

use std::fmt;

use crate::bytecode::{self, Insn};
use crate::{Error, Result};

pub const ACC_PUBLIC: u16 = 0x0001;
pub const ACC_PRIVATE: u16 = 0x0002;
pub const ACC_PROTECTED: u16 = 0x0004;
pub const ACC_STATIC: u16 = 0x0008;
pub const ACC_FINAL: u16 = 0x0010;
pub const ACC_SYNCHRONIZED: u16 = 0x0020;
pub const ACC_VOLATILE: u16 = 0x0040;
pub const ACC_TRANSIENT: u16 = 0x0080;
pub const ACC_NATIVE: u16 = 0x0100;
pub const ACC_INTERFACE: u16 = 0x0200;
pub const ACC_ABSTRACT: u16 = 0x0400;
pub const ACC_SYNTHETIC: u16 = 0x1000;
pub const ACC_ANNOTATION: u16 = 0x2000;
pub const ACC_ENUM: u16 = 0x4000;

// ---------------------------------------------------------------- limits

/// Largest class file the parser will touch. Real classes are kilobytes; anything
/// past this is a generator or a bomb, not a class.
pub const MAX_CLASS_BYTES: usize = 64 << 20;
/// `constant_pool_count` is a u16, so the JVM's own ceiling is 65535 slots.
pub const MAX_CONSTANT_POOL_ENTRIES: usize = u16::MAX as usize;
/// Interfaces are indexed by a u16 count in the format.
pub const MAX_INTERFACES: usize = u16::MAX as usize;
/// Fields are indexed by a u16 count in the format.
pub const MAX_FIELDS: usize = u16::MAX as usize;
/// Methods are indexed by a u16 count in the format.
pub const MAX_METHODS: usize = u16::MAX as usize;
/// Nested attribute recursion limit (`Code` inside `Code` inside ...).
pub const MAX_ATTRIBUTE_DEPTH: u8 = 8;
/// Oldest class-file major version (JDK 1.1).
pub const MIN_MAJOR_VERSION: u16 = 45;
/// Newest class-file major version (Java 21).
pub const MAX_MAJOR_VERSION: u16 = 65;

// ---------------------------------------------------------------- errors

/// A class-file parse failure with the absolute byte offset where it was detected.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClassError {
    pub offset: usize,
    pub reason: String,
}

impl ClassError {
    pub fn new(offset: usize, reason: impl Into<String>) -> Self {
        Self {
            offset,
            reason: reason.into(),
        }
    }
}

impl fmt::Display for ClassError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "class file offset {}: {}", self.offset, self.reason)
    }
}

impl std::error::Error for ClassError {}

impl From<ClassError> for Error {
    fn from(error: ClassError) -> Self {
        Error::Class {
            class: String::new(),
            message: error.to_string(),
        }
    }
}

/// Result alias for the parser internals.
pub type ClassResult<T> = std::result::Result<T, ClassError>;

#[derive(Debug, Clone)]
pub enum CpEntry {
    Utf8(String),
    Integer(i32),
    Float(f32),
    Long(i64),
    Double(f64),
    Class(u16),
    String(u16),
    FieldRef(u16, u16),
    MethodRef(u16, u16),
    InterfaceMethodRef(u16, u16),
    NameAndType(u16, u16),
    MethodHandle(u8, u16),
    MethodType(u16),
    Dynamic(u16, u16),
    InvokeDynamic(u16, u16),
    Module(u16),
    Package(u16),
}

impl PartialEq for CpEntry {
    /// `Float`/`Double` compare by bit pattern: a NaN constant is equal to itself, which
    /// is what a class-file model wants (the JVM pool holds bits, not arithmetic values).
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (CpEntry::Utf8(a), CpEntry::Utf8(b)) => a == b,
            (CpEntry::Integer(a), CpEntry::Integer(b)) => a == b,
            (CpEntry::Float(a), CpEntry::Float(b)) => a.to_bits() == b.to_bits(),
            (CpEntry::Long(a), CpEntry::Long(b)) => a == b,
            (CpEntry::Double(a), CpEntry::Double(b)) => a.to_bits() == b.to_bits(),
            (CpEntry::Class(a), CpEntry::Class(b)) => a == b,
            (CpEntry::String(a), CpEntry::String(b)) => a == b,
            (CpEntry::FieldRef(a1, a2), CpEntry::FieldRef(b1, b2)) => a1 == b1 && a2 == b2,
            (CpEntry::MethodRef(a1, a2), CpEntry::MethodRef(b1, b2)) => a1 == b1 && a2 == b2,
            (CpEntry::InterfaceMethodRef(a1, a2), CpEntry::InterfaceMethodRef(b1, b2)) => {
                a1 == b1 && a2 == b2
            }
            (CpEntry::NameAndType(a1, a2), CpEntry::NameAndType(b1, b2)) => a1 == b1 && a2 == b2,
            (CpEntry::MethodHandle(a1, a2), CpEntry::MethodHandle(b1, b2)) => a1 == b1 && a2 == b2,
            (CpEntry::MethodType(a), CpEntry::MethodType(b)) => a == b,
            (CpEntry::Dynamic(a1, a2), CpEntry::Dynamic(b1, b2)) => a1 == b1 && a2 == b2,
            (CpEntry::InvokeDynamic(a1, a2), CpEntry::InvokeDynamic(b1, b2)) => {
                a1 == b1 && a2 == b2
            }
            (CpEntry::Module(a), CpEntry::Module(b)) => a == b,
            (CpEntry::Package(a), CpEntry::Package(b)) => a == b,
            _ => false,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ConstantPool {
    entries: Vec<Option<CpEntry>>,
}

impl ConstantPool {
    pub fn get(&self, index: u16) -> Option<&CpEntry> {
        self.entries.get(index as usize).and_then(Option::as_ref)
    }

    /// Number of slots in the pool, including index 0 and the second slot of every
    /// `Long`/`Double`. This is the value `constant_pool_count` carries.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Every slot, in index order. Index 0 and the trailing slot of a `Long`/`Double`
    /// are `None`.
    pub fn slots(&self) -> &[Option<CpEntry>] {
        &self.entries
    }

    /// Mutable slot view for a transformer that needs to add or replace entries.
    /// Appending is the safe operation: existing indices keep their meaning.
    pub fn slots_mut(&mut self) -> &mut Vec<Option<CpEntry>> {
        &mut self.entries
    }

    /// Appends an entry and returns its index, reserving the second slot for
    /// `Long`/`Double`. Returns `None` when the pool is full.
    pub fn push(&mut self, entry: CpEntry) -> Option<u16> {
        if self.entries.is_empty() {
            self.entries.push(None);
        }
        let index = u16::try_from(self.entries.len()).ok()?;
        let wide = matches!(entry, CpEntry::Long(_) | CpEntry::Double(_));
        if wide && self.entries.len() + 2 > u16::MAX as usize {
            return None;
        }
        if !wide && self.entries.len() + 1 > u16::MAX as usize {
            return None;
        }
        self.entries.push(Some(entry));
        if wide {
            self.entries.push(None);
        }
        Some(index)
    }

    /// Index of an existing `Utf8` entry with this text, or a freshly appended one.
    pub fn utf8_index(&mut self, text: &str) -> Option<u16> {
        for (index, slot) in self.entries.iter().enumerate() {
            if let Some(CpEntry::Utf8(existing)) = slot {
                if existing == text {
                    return u16::try_from(index).ok();
                }
            }
        }
        self.push(CpEntry::Utf8(text.to_string()))
    }

    pub fn utf8(&self, index: u16) -> Option<&str> {
        match self.get(index) {
            Some(CpEntry::Utf8(s)) => Some(s),
            _ => None,
        }
    }

    pub fn class_name(&self, index: u16) -> Option<&str> {
        match self.get(index) {
            Some(CpEntry::Class(name)) => self.utf8(*name),
            _ => None,
        }
    }

    pub fn string_value(&self, index: u16) -> Option<&str> {
        match self.get(index) {
            Some(CpEntry::String(s)) => self.utf8(*s),
            _ => None,
        }
    }

    pub fn name_and_type(&self, index: u16) -> Option<(&str, &str)> {
        match self.get(index) {
            Some(CpEntry::NameAndType(name, descriptor)) => {
                Some((self.utf8(*name)?, self.utf8(*descriptor)?))
            }
            _ => None,
        }
    }

    /// Resolves a field/method/interface ref into `(class, name, descriptor, kind)`.
    /// `kind` is `"field"`, `"method"` or `"interface"`.
    pub fn member_ref(&self, index: u16) -> Option<(&str, &str, &str, &'static str)> {
        let (class_index, nat_index, kind) = match self.get(index)? {
            CpEntry::FieldRef(c, n) => (*c, *n, "field"),
            CpEntry::MethodRef(c, n) => (*c, *n, "method"),
            CpEntry::InterfaceMethodRef(c, n) => (*c, *n, "interface"),
            _ => return None,
        };
        let class = self.class_name(class_index)?;
        let (name, descriptor) = self.name_and_type(nat_index)?;
        Some((class, name, descriptor, kind))
    }

    /// Textual rendering of a pool entry, used by `dump`.
    pub fn describe(&self, index: u16) -> String {
        let Some(entry) = self.get(index) else {
            return format!("#{index} <invalid>");
        };
        match entry {
            CpEntry::Utf8(s) => format!("#{index} Utf8 {s:?}"),
            CpEntry::Integer(v) => format!("#{index} Int {v}"),
            CpEntry::Float(v) => format!("#{index} Float {v}"),
            CpEntry::Long(v) => format!("#{index} Long {v}"),
            CpEntry::Double(v) => format!("#{index} Double {v}"),
            CpEntry::Class(name) => {
                format!("#{index} Class {}", self.utf8(*name).unwrap_or("?"))
            }
            CpEntry::String(value) => {
                format!("#{index} String {:?}", self.utf8(*value).unwrap_or("?"))
            }
            CpEntry::FieldRef(..) | CpEntry::MethodRef(..) | CpEntry::InterfaceMethodRef(..) => {
                match self.member_ref(index) {
                    Some((class, name, descriptor, kind)) => {
                        format!("#{index} {kind} {class}.{name}{descriptor}")
                    }
                    None => format!("#{index} <unresolved member ref>"),
                }
            }
            CpEntry::NameAndType(name, descriptor) => format!(
                "#{index} NameAndType {}:{}",
                self.utf8(*name).unwrap_or("?"),
                self.utf8(*descriptor).unwrap_or("?")
            ),
            CpEntry::MethodHandle(kind, target) => {
                format!("#{index} MethodHandle kind={kind} -> #{target}")
            }
            CpEntry::MethodType(descriptor) => format!(
                "#{index} MethodType {}",
                self.utf8(*descriptor).unwrap_or("?")
            ),
            CpEntry::Dynamic(bootstrap, nat) => format!("#{index} Dynamic bsm=#{bootstrap} nat=#{nat}"),
            CpEntry::InvokeDynamic(bootstrap, nat) => {
                format!("#{index} InvokeDynamic bsm=#{bootstrap} nat=#{nat}")
            }
            CpEntry::Module(name) => {
                format!("#{index} Module {}", self.utf8(*name).unwrap_or("?"))
            }
            CpEntry::Package(name) => {
                format!("#{index} Package {}", self.utf8(*name).unwrap_or("?"))
            }
        }
    }
}

#[derive(Debug, Clone)]
pub enum Constant {
    Int(i32),
    Long(i64),
    Float(f32),
    Double(f64),
    String(String),
}

impl PartialEq for Constant {
    /// `Float`/`Double` compare by bits so a NaN constant equals itself.
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Constant::Int(a), Constant::Int(b)) => a == b,
            (Constant::Long(a), Constant::Long(b)) => a == b,
            (Constant::Float(a), Constant::Float(b)) => a.to_bits() == b.to_bits(),
            (Constant::Double(a), Constant::Double(b)) => a.to_bits() == b.to_bits(),
            (Constant::String(a), Constant::String(b)) => a == b,
            _ => false,
        }
    }
}

impl fmt::Display for Constant {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Constant::Int(v) => write!(f, "{v}"),
            Constant::Long(v) => write!(f, "{v}L"),
            Constant::Float(v) => write!(f, "{v}f"),
            Constant::Double(v) => write!(f, "{v}"),
            Constant::String(v) => write!(f, "{v:?}"),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Field {
    pub access: u16,
    pub name: String,
    pub descriptor: String,
    pub constant: Option<Constant>,
    pub signature: Option<String>,
    /// Raw `name_index` the field was parsed from, kept for byte-exact re-emission.
    pub name_index: u16,
    /// Raw `descriptor_index`.
    pub descriptor_index: u16,
    /// Every attribute of the field, in file order, body bytes untouched.
    pub attributes: Vec<RawAttribute>,
}

/// One attribute exactly as it sits in the file: the pool index of its name and the
/// body bytes. Known attributes are also decoded into the model; this is the copy a
/// byte-exact emitter writes back, and the only copy of attributes the model does
/// not decode.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RawAttribute {
    pub name_index: u16,
    pub body: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ExceptionEntry {
    pub start_pc: u16,
    pub end_pc: u16,
    pub handler_pc: u16,
    /// `None` is a `finally` handler (catch-all).
    pub catch_type: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Code {
    pub max_stack: u16,
    pub max_locals: u16,
    pub instructions: Vec<Insn>,
    pub exceptions: Vec<ExceptionEntry>,
    pub line_numbers: Vec<(u16, u16)>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Method {
    pub access: u16,
    pub name: String,
    pub descriptor: String,
    pub code: Option<Code>,
    pub exceptions: Vec<String>,
    pub signature: Option<String>,
    pub annotation_default: bool,
    /// Raw `name_index`, kept for byte-exact re-emission.
    pub name_index: u16,
    /// Raw `descriptor_index`.
    pub descriptor_index: u16,
    /// Every attribute of the method, in file order, body bytes untouched.
    pub attributes: Vec<RawAttribute>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BootstrapMethod {
    pub method_ref: u16,
    pub arguments: Vec<u16>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct InnerClass {
    pub inner: String,
    pub outer: Option<String>,
    pub inner_name: Option<String>,
    pub access: u16,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClassFile {
    pub minor: u16,
    pub major: u16,
    pub access: u16,
    pub name: String,
    pub super_name: Option<String>,
    pub interfaces: Vec<String>,
    pub fields: Vec<Field>,
    pub methods: Vec<Method>,
    pub pool: ConstantPool,
    pub source_file: Option<String>,
    pub signature: Option<String>,
    pub bootstrap_methods: Vec<BootstrapMethod>,
    pub inner_classes: Vec<InnerClass>,
    /// Raw `this_class` constant-pool index.
    pub this_class: u16,
    /// Raw `super_class` index (`0` for `java/lang/Object`).
    pub super_class: u16,
    /// Raw interface indices, parallel to `interfaces`.
    pub interface_indices: Vec<u16>,
    /// Every class-level attribute, in file order, body bytes untouched.
    pub attributes: Vec<RawAttribute>,
}

impl ClassFile {
    pub fn parse(bytes: &[u8]) -> Result<Self> {
        Self::parse_inner(bytes).map_err(Error::from)
    }

    fn parse_inner(bytes: &[u8]) -> ClassResult<Self> {
        if bytes.len() > MAX_CLASS_BYTES {
            return Err(ClassError::new(
                0,
                format!(
                    "class file is {} bytes, limit is {MAX_CLASS_BYTES}",
                    bytes.len()
                ),
            ));
        }
        let mut reader = Reader::new(bytes);
        let magic = reader.u32()?;
        if magic != 0xCAFE_BABE {
            return Err(ClassError::new(
                0,
                format!("bad magic {magic:#010x}, expected 0xCAFEBABE"),
            ));
        }
        let minor = reader.u16()?;
        let major = reader.u16()?;
        if !(MIN_MAJOR_VERSION..=MAX_MAJOR_VERSION).contains(&major) {
            return Err(ClassError::new(
                4,
                format!(
                    "unsupported class file version {major}.{minor} (supported major {MIN_MAJOR_VERSION}..={MAX_MAJOR_VERSION})"
                ),
            ));
        }
        // JDK 1.1 used small minor versions; every later release uses 0, or 0xFFFF
        // for a preview build.
        if major >= 46 && minor != 0 && minor != 0xFFFF {
            return Err(ClassError::new(
                4,
                format!("unsupported class file minor version {minor} for major {major}"),
            ));
        }
        let pool = parse_constant_pool(&mut reader)?;

        let access = reader.u16()?;
        let this_at = reader.offset();
        let this_class = reader.u16()?;
        let super_at = reader.offset();
        let super_class = reader.u16()?;
        let name = pool
            .class_name(this_class)
            .map(dot_name)
            .ok_or_else(|| {
                ClassError::new(
                    this_at,
                    format!("this_class index {this_class} is not a Class entry"),
                )
            })?;
        let super_name = if super_class == 0 {
            None
        } else {
            Some(pool.class_name(super_class).map(dot_name).ok_or_else(|| {
                ClassError::new(
                    super_at,
                    format!("super_class index {super_class} is not a Class entry"),
                )
            })?)
        };

        let interfaces_at = reader.offset();
        let interface_count = reader.u16()? as usize;
        if interface_count > MAX_INTERFACES {
            return Err(ClassError::new(
                interfaces_at,
                format!("interface count {interface_count} exceeds limit {MAX_INTERFACES}"),
            ));
        }
        if interface_count
            .checked_mul(2)
            .map_or(true, |need| need > reader.remaining())
        {
            return Err(ClassError::new(
                interfaces_at,
                format!(
                    "interface count {interface_count} cannot fit in {} remaining bytes",
                    reader.remaining()
                ),
            ));
        }
        let mut interfaces = Vec::with_capacity(interface_count);
        let mut interface_indices = Vec::with_capacity(interface_count);
        for _ in 0..interface_count {
            let at = reader.offset();
            let index = reader.u16()?;
            let class = pool.class_name(index).ok_or_else(|| {
                ClassError::new(at, format!("interface index {index} is not a Class entry"))
            })?;
            interface_indices.push(index);
            interfaces.push(dot_name(class));
        }

        let fields_at = reader.offset();
        let field_count = reader.u16()? as usize;
        if field_count > MAX_FIELDS {
            return Err(ClassError::new(
                fields_at,
                format!("field count {field_count} exceeds limit {MAX_FIELDS}"),
            ));
        }
        // access + name + descriptor + attribute count
        if field_count
            .checked_mul(8)
            .map_or(true, |need| need > reader.remaining())
        {
            return Err(ClassError::new(
                fields_at,
                format!(
                    "field count {field_count} cannot fit in {} remaining bytes",
                    reader.remaining()
                ),
            ));
        }
        let mut fields = Vec::with_capacity(field_count);
        for _ in 0..field_count {
            fields.push(parse_field(&mut reader, &pool)?);
        }

        let methods_at = reader.offset();
        let method_count = reader.u16()? as usize;
        if method_count > MAX_METHODS {
            return Err(ClassError::new(
                methods_at,
                format!("method count {method_count} exceeds limit {MAX_METHODS}"),
            ));
        }
        if method_count
            .checked_mul(8)
            .map_or(true, |need| need > reader.remaining())
        {
            return Err(ClassError::new(
                methods_at,
                format!(
                    "method count {method_count} cannot fit in {} remaining bytes",
                    reader.remaining()
                ),
            ));
        }
        let mut methods = Vec::with_capacity(method_count);
        for _ in 0..method_count {
            methods.push(parse_method(&mut reader, &pool)?);
        }

        let mut class = ClassFile {
            minor,
            major,
            access,
            name,
            super_name,
            interfaces,
            fields,
            methods,
            pool,
            source_file: None,
            signature: None,
            bootstrap_methods: Vec::new(),
            inner_classes: Vec::new(),
            this_class,
            super_class,
            interface_indices,
            attributes: Vec::new(),
        };

        let raw_attributes = read_attributes(&mut reader)?;
        for attribute in &raw_attributes {
            class.attributes.push(RawAttribute {
                name_index: attribute.name_index,
                body: attribute.body.to_vec(),
            });
        }
        for attribute in raw_attributes {
            let attribute_name = attribute.name(&class.pool)?.to_string();
            match attribute_name.as_str() {
                "SourceFile" => {
                    class.source_file =
                        parse_utf8_attribute(attribute.body, attribute.body_at, &class.pool, "SourceFile")?;
                }
                "Signature" => {
                    class.signature =
                        parse_utf8_attribute(attribute.body, attribute.body_at, &class.pool, "Signature")?;
                }
                "BootstrapMethods" => {
                    class.bootstrap_methods =
                        parse_bootstrap_methods(attribute.body, attribute.body_at, &class.pool)?;
                }
                "InnerClasses" => {
                    class.inner_classes =
                        parse_inner_classes(attribute.body, attribute.body_at, &class.pool)?;
                }
                _ => {}
            }
        }

        if reader.remaining() != 0 {
            return Err(ClassError::new(
                reader.offset(),
                format!("{} trailing bytes after class structure", reader.remaining()),
            ));
        }
        Ok(class)
    }

    pub fn is_interface(&self) -> bool {
        self.access & ACC_INTERFACE != 0
    }

    pub fn is_abstract(&self) -> bool {
        self.access & ACC_ABSTRACT != 0
    }

    pub fn is_enum(&self) -> bool {
        self.access & ACC_ENUM != 0
    }

    pub fn is_annotation(&self) -> bool {
        self.access & ACC_ANNOTATION != 0
    }

    pub fn package(&self) -> &str {
        match self.name.rfind('.') {
            Some(index) => &self.name[..index],
            None => "",
        }
    }

    pub fn simple_name(&self) -> &str {
        match self.name.rfind('.') {
            Some(index) => &self.name[index + 1..],
            None => &self.name,
        }
    }

    /// `foo/bar/Baz` form used by JVM descriptors.
    pub fn internal_name(&self) -> String {
        self.name.replace('.', "/")
    }

    pub fn method(&self, name: &str, descriptor: &str) -> Option<&Method> {
        self.methods
            .iter()
            .find(|m| m.name == name && m.descriptor == descriptor)
    }

    pub fn constant_pool(&self) -> &ConstantPool {
        &self.pool
    }

    pub fn constant_pool_mut(&mut self) -> &mut ConstantPool {
        &mut self.pool
    }

    /// Instruction total across every method body.
    pub fn instruction_count(&self) -> usize {
        self.methods
            .iter()
            .filter_map(|m| m.code.as_ref())
            .map(|c| c.instructions.len())
            .sum()
    }
}

// ---------------------------------------------------------------- constant pool

fn parse_constant_pool(reader: &mut Reader<'_>) -> ClassResult<ConstantPool> {
    let count_at = reader.offset();
    let count = reader.u16()? as usize;
    if count == 0 {
        return Err(ClassError::new(count_at, "constant pool count is zero"));
    }
    if count > MAX_CONSTANT_POOL_ENTRIES {
        return Err(ClassError::new(
            count_at,
            format!("constant pool count {count} exceeds limit {MAX_CONSTANT_POOL_ENTRIES}"),
        ));
    }
    // Every slot needs at least its one-byte tag, so a count that cannot fit in the
    // bytes that remain is rejected before a vector is sized from it.
    if count - 1 > reader.remaining() {
        return Err(ClassError::new(
            count_at,
            format!(
                "constant pool count {count} cannot fit in {} remaining bytes",
                reader.remaining()
            ),
        ));
    }

    let mut entries: Vec<Option<CpEntry>> = Vec::with_capacity(count);
    let mut offsets: Vec<usize> = Vec::with_capacity(count);
    entries.push(None); // index 0 is unused
    offsets.push(count_at);

    let mut index = 1usize;
    while index < count {
        let at = reader.offset();
        let tag = reader.u8()?;
        let entry = match tag {
            1 => {
                let length = reader.u16()? as usize;
                let text_at = reader.offset();
                let text = reader.bytes(length)?;
                CpEntry::Utf8(decode_modified_utf8_at(text, text_at)?)
            }
            3 => CpEntry::Integer(reader.u32()? as i32),
            4 => CpEntry::Float(f32::from_bits(reader.u32()?)),
            5 => CpEntry::Long(reader.u64()? as i64),
            6 => CpEntry::Double(f64::from_bits(reader.u64()?)),
            7 => CpEntry::Class(reader.u16()?),
            8 => CpEntry::String(reader.u16()?),
            9 => CpEntry::FieldRef(reader.u16()?, reader.u16()?),
            10 => CpEntry::MethodRef(reader.u16()?, reader.u16()?),
            11 => CpEntry::InterfaceMethodRef(reader.u16()?, reader.u16()?),
            12 => CpEntry::NameAndType(reader.u16()?, reader.u16()?),
            15 => CpEntry::MethodHandle(reader.u8()?, reader.u16()?),
            16 => CpEntry::MethodType(reader.u16()?),
            17 => CpEntry::Dynamic(reader.u16()?, reader.u16()?),
            18 => CpEntry::InvokeDynamic(reader.u16()?, reader.u16()?),
            19 => CpEntry::Module(reader.u16()?),
            20 => CpEntry::Package(reader.u16()?),
            other => {
                return Err(ClassError::new(
                    at,
                    format!("unknown constant pool tag {other} at index {index}"),
                ))
            }
        };
        let wide = matches!(entry, CpEntry::Long(_) | CpEntry::Double(_));
        entries.push(Some(entry));
        offsets.push(at);
        index += 1;
        if wide {
            // A Long/Double occupies two slots; the second must still be inside the
            // pool (valid indices are 1..=count-1).
            if index >= count {
                return Err(ClassError::new(
                    at,
                    format!(
                        "Long/Double entry at index {} has no second constant pool slot",
                        index - 1
                    ),
                ));
            }
            entries.push(None);
            offsets.push(at);
            index += 1;
        }
    }
    if entries.len() != count {
        return Err(ClassError::new(
            count_at,
            format!(
                "constant pool declared {count} slots but parsed {}",
                entries.len()
            ),
        ));
    }
    validate_constant_pool(&entries, &offsets)?;
    Ok(ConstantPool { entries })
}

fn cp_tag_name(entry: &CpEntry) -> &'static str {
    match entry {
        CpEntry::Utf8(_) => "Utf8",
        CpEntry::Integer(_) => "Integer",
        CpEntry::Float(_) => "Float",
        CpEntry::Long(_) => "Long",
        CpEntry::Double(_) => "Double",
        CpEntry::Class(_) => "Class",
        CpEntry::String(_) => "String",
        CpEntry::FieldRef(..) => "Fieldref",
        CpEntry::MethodRef(..) => "Methodref",
        CpEntry::InterfaceMethodRef(..) => "InterfaceMethodref",
        CpEntry::NameAndType(..) => "NameAndType",
        CpEntry::MethodHandle(..) => "MethodHandle",
        CpEntry::MethodType(..) => "MethodType",
        CpEntry::Dynamic(..) => "Dynamic",
        CpEntry::InvokeDynamic(..) => "InvokeDynamic",
        CpEntry::Module(..) => "Module",
        CpEntry::Package(..) => "Package",
    }
}

fn expect_entry(
    entries: &[Option<CpEntry>],
    index: u16,
    at: usize,
    what: &str,
    expected: &str,
    accepts: impl Fn(&CpEntry) -> bool,
) -> ClassResult<()> {
    if index == 0 {
        return Err(ClassError::new(
            at,
            format!("{what} references constant pool index 0"),
        ));
    }
    match entries.get(index as usize) {
        None | Some(None) => Err(ClassError::new(
            at,
            format!("{what} references missing constant pool index {index}"),
        )),
        Some(Some(entry)) if accepts(entry) => Ok(()),
        Some(Some(entry)) => Err(ClassError::new(
            at,
            format!(
                "{what} references constant pool index {index} of type {}, expected {expected}",
                cp_tag_name(entry)
            ),
        )),
    }
}

/// Tag-specific validation of every cross-reference in the pool. Runs once after
/// the pool is read, because references may point forward.
fn validate_constant_pool(entries: &[Option<CpEntry>], offsets: &[usize]) -> ClassResult<()> {
    let at = |index: usize| offsets.get(index).copied().unwrap_or(0);
    for (index, slot) in entries.iter().enumerate().skip(1) {
        let Some(entry) = slot else { continue };
        let here = at(index);
        match entry {
            CpEntry::Class(target)
            | CpEntry::String(target)
            | CpEntry::MethodType(target)
            | CpEntry::Module(target)
            | CpEntry::Package(target) => expect_entry(
                entries,
                *target,
                here,
                "constant pool entry",
                "Utf8",
                |entry| matches!(entry, CpEntry::Utf8(_)),
            )?,
            CpEntry::FieldRef(class, nat)
            | CpEntry::MethodRef(class, nat)
            | CpEntry::InterfaceMethodRef(class, nat) => {
                expect_entry(entries, *class, here, "member reference", "Class", |entry| {
                    matches!(entry, CpEntry::Class(_))
                })?;
                expect_entry(
                    entries,
                    *nat,
                    here,
                    "member reference",
                    "NameAndType",
                    |entry| matches!(entry, CpEntry::NameAndType(..)),
                )?;
            }
            CpEntry::NameAndType(name, descriptor) => {
                expect_entry(entries, *name, here, "NameAndType", "Utf8", |entry| {
                    matches!(entry, CpEntry::Utf8(_))
                })?;
                expect_entry(entries, *descriptor, here, "NameAndType", "Utf8", |entry| {
                    matches!(entry, CpEntry::Utf8(_))
                })?;
            }
            CpEntry::MethodHandle(kind, target) => {
                let kind = *kind;
                let expected = match kind {
                    1..=4 => "Fieldref",
                    5 | 8 => "Methodref",
                    6 | 7 => "Methodref or InterfaceMethodref",
                    9 => "InterfaceMethodref",
                    _ => {
                        return Err(ClassError::new(
                            here,
                            format!("MethodHandle has invalid reference kind {kind}"),
                        ))
                    }
                };
                expect_entry(entries, *target, here, "MethodHandle", expected, |entry| {
                    match kind {
                        1..=4 => matches!(entry, CpEntry::FieldRef(..)),
                        5 | 8 => matches!(entry, CpEntry::MethodRef(..)),
                        6 | 7 => {
                            matches!(entry, CpEntry::MethodRef(..) | CpEntry::InterfaceMethodRef(..))
                        }
                        _ => matches!(entry, CpEntry::InterfaceMethodRef(..)),
                    }
                })?;
            }
            CpEntry::Dynamic(_, nat) | CpEntry::InvokeDynamic(_, nat) => expect_entry(
                entries,
                *nat,
                here,
                "dynamic constant",
                "NameAndType",
                |entry| matches!(entry, CpEntry::NameAndType(..)),
            )?,
            CpEntry::Utf8(_)
            | CpEntry::Integer(_)
            | CpEntry::Float(_)
            | CpEntry::Long(_)
            | CpEntry::Double(_) => {}
        }
    }
    Ok(())
}

// ---------------------------------------------------------------- attributes

struct RawAttributeView<'a> {
    name_index: u16,
    name_at: usize,
    body: &'a [u8],
    body_at: usize,
}

impl<'a> RawAttributeView<'a> {
    fn name<'pool>(&self, pool: &'pool ConstantPool) -> ClassResult<&'pool str> {
        pool.utf8(self.name_index).ok_or_else(|| {
            ClassError::new(
                self.name_at,
                format!("attribute name index {} is not a Utf8 entry", self.name_index),
            )
        })
    }
}

/// Reads an attribute table, rejecting a count that cannot fit in the bytes left
/// before reading any of it.
fn read_attributes<'a>(reader: &mut Reader<'a>) -> ClassResult<Vec<RawAttributeView<'a>>> {
    let count_at = reader.offset();
    let count = reader.u16()? as usize;
    // name index + length, at minimum.
    let needed = count
        .checked_mul(6)
        .ok_or_else(|| ClassError::new(count_at, "attribute count overflows"))?;
    if needed > reader.remaining() {
        return Err(ClassError::new(
            count_at,
            format!(
                "attribute count {count} needs at least {needed} bytes, {} remain",
                reader.remaining()
            ),
        ));
    }
    let mut out = Vec::with_capacity(count);
    for _ in 0..count {
        let name_at = reader.offset();
        let name_index = reader.u16()?;
        let length = reader.length_u32()?;
        let body_at = reader.offset();
        let body = reader.bytes(length)?;
        out.push(RawAttributeView {
            name_index,
            name_at,
            body,
            body_at,
        });
    }
    Ok(out)
}

fn parse_field(reader: &mut Reader<'_>, pool: &ConstantPool) -> ClassResult<Field> {
    let access = reader.u16()?;
    let name_at = reader.offset();
    let name_index = reader.u16()?;
    let name = pool
        .utf8(name_index)
        .ok_or_else(|| {
            ClassError::new(
                name_at,
                format!("field name index {name_index} is not a Utf8 entry"),
            )
        })?
        .to_string();
    let descriptor_at = reader.offset();
    let descriptor_index = reader.u16()?;
    let descriptor = pool
        .utf8(descriptor_index)
        .ok_or_else(|| {
            ClassError::new(
                descriptor_at,
                format!("field descriptor index {descriptor_index} is not a Utf8 entry"),
            )
        })?
        .to_string();
    let mut field = Field {
        access,
        name,
        descriptor,
        constant: None,
        signature: None,
        name_index,
        descriptor_index,
        attributes: Vec::new(),
    };
    for attribute in read_attributes(reader)? {
        match attribute.name(pool)? {
            "ConstantValue" => {
                field.constant = parse_constant_value(attribute.body, attribute.body_at, pool)?
            }
            "Signature" => {
                field.signature =
                    parse_utf8_attribute(attribute.body, attribute.body_at, pool, "Signature")?
            }
            _ => {}
        }
        field.attributes.push(RawAttribute {
            name_index: attribute.name_index,
            body: attribute.body.to_vec(),
        });
    }
    Ok(field)
}

fn parse_method(reader: &mut Reader<'_>, pool: &ConstantPool) -> ClassResult<Method> {
    let access = reader.u16()?;
    let name_at = reader.offset();
    let name_index = reader.u16()?;
    let name = pool
        .utf8(name_index)
        .ok_or_else(|| {
            ClassError::new(
                name_at,
                format!("method name index {name_index} is not a Utf8 entry"),
            )
        })?
        .to_string();
    let descriptor_at = reader.offset();
    let descriptor_index = reader.u16()?;
    let descriptor = pool
        .utf8(descriptor_index)
        .ok_or_else(|| {
            ClassError::new(
                descriptor_at,
                format!("method descriptor index {descriptor_index} is not a Utf8 entry"),
            )
        })?
        .to_string();
    let mut method = Method {
        access,
        name,
        descriptor,
        code: None,
        exceptions: Vec::new(),
        signature: None,
        annotation_default: false,
        name_index,
        descriptor_index,
        attributes: Vec::new(),
    };
    for attribute in read_attributes(reader)? {
        match attribute.name(pool)? {
            "Code" => method.code = Some(parse_code(attribute.body, attribute.body_at, pool, 0)?),
            "Exceptions" => {
                method.exceptions = parse_exceptions(attribute.body, attribute.body_at, pool)?
            }
            "Signature" => {
                method.signature =
                    parse_utf8_attribute(attribute.body, attribute.body_at, pool, "Signature")?
            }
            "AnnotationDefault" => method.annotation_default = true,
            _ => {}
        }
        method.attributes.push(RawAttribute {
            name_index: attribute.name_index,
            body: attribute.body.to_vec(),
        });
    }
    Ok(method)
}

fn parse_constant_value(
    body: &[u8],
    base: usize,
    pool: &ConstantPool,
) -> ClassResult<Option<Constant>> {
    let mut reader = Reader::at(body, base);
    let at = reader.offset();
    let index = reader
        .u16()
        .map_err(|_| ClassError::new(at, "ConstantValue attribute is shorter than 2 bytes"))?;
    match pool.get(index) {
        Some(CpEntry::Integer(v)) => Ok(Some(Constant::Int(*v))),
        Some(CpEntry::Long(v)) => Ok(Some(Constant::Long(*v))),
        Some(CpEntry::Float(v)) => Ok(Some(Constant::Float(*v))),
        Some(CpEntry::Double(v)) => Ok(Some(Constant::Double(*v))),
        Some(CpEntry::String(text)) => match pool.utf8(*text) {
            Some(value) => Ok(Some(Constant::String(value.to_string()))),
            None => Err(ClassError::new(
                at,
                format!("ConstantValue string index {text} is not a Utf8 entry"),
            )),
        },
        Some(entry) => Err(ClassError::new(
            at,
            format!(
                "ConstantValue index {index} has unusable tag {}",
                cp_tag_name(entry)
            ),
        )),
        None => Err(ClassError::new(
            at,
            format!("ConstantValue index {index} is out of range"),
        )),
    }
}

fn parse_utf8_attribute(
    body: &[u8],
    base: usize,
    pool: &ConstantPool,
    what: &str,
) -> ClassResult<Option<String>> {
    let mut reader = Reader::at(body, base);
    let at = reader.offset();
    let index = reader
        .u16()
        .map_err(|_| ClassError::new(at, format!("{what} attribute is shorter than 2 bytes")))?;
    match pool.utf8(index) {
        Some(value) => Ok(Some(value.to_string())),
        None => Err(ClassError::new(
            at,
            format!("{what} index {index} is not a Utf8 entry"),
        )),
    }
}

fn parse_exceptions(body: &[u8], base: usize, pool: &ConstantPool) -> ClassResult<Vec<String>> {
    let mut reader = Reader::at(body, base);
    let count_at = reader.offset();
    let count = reader.u16()? as usize;
    if count
        .checked_mul(2)
        .map_or(true, |need| need > reader.remaining())
    {
        return Err(ClassError::new(
            count_at,
            format!(
                "exception count {count} cannot fit in {} remaining bytes",
                reader.remaining()
            ),
        ));
    }
    let mut out = Vec::with_capacity(count);
    for _ in 0..count {
        let at = reader.offset();
        let index = reader.u16()?;
        let class = pool.class_name(index).ok_or_else(|| {
            ClassError::new(at, format!("exception index {index} is not a Class entry"))
        })?;
        out.push(dot_name(class));
    }
    Ok(out)
}

fn check_depth(depth: u8, offset: usize) -> ClassResult<()> {
    if depth > MAX_ATTRIBUTE_DEPTH {
        return Err(ClassError::new(
            offset,
            format!("attribute nesting deeper than {MAX_ATTRIBUTE_DEPTH} levels"),
        ));
    }
    Ok(())
}

fn parse_code(body: &[u8], base: usize, pool: &ConstantPool, depth: u8) -> ClassResult<Code> {
    check_depth(depth, base)?;
    let mut reader = Reader::at(body, base);
    let max_stack = reader.u16()?;
    let max_locals = reader.u16()?;
    let length_at = reader.offset();
    let code_length = reader.length_u32()?;
    if code_length == 0 || code_length > 0xFFFF {
        return Err(ClassError::new(
            length_at,
            format!("code_length {code_length} outside 1..=65535"),
        ));
    }
    let code_at = reader.offset();
    let raw = reader.bytes(code_length)?;
    let instructions = bytecode::decode(raw)
        .map_err(|error| ClassError::new(code_at, format!("invalid bytecode: {error}")))?;

    let exceptions_at = reader.offset();
    let exception_count = reader.u16()? as usize;
    if exception_count
        .checked_mul(8)
        .map_or(true, |need| need > reader.remaining())
    {
        return Err(ClassError::new(
            exceptions_at,
            format!(
                "exception table count {exception_count} cannot fit in {} remaining bytes",
                reader.remaining()
            ),
        ));
    }
    let mut exceptions = Vec::with_capacity(exception_count);
    for _ in 0..exception_count {
        let start_pc = reader.u16()?;
        let end_pc = reader.u16()?;
        let handler_pc = reader.u16()?;
        let catch_at = reader.offset();
        let catch_type = reader.u16()?;
        let catch_name = if catch_type == 0 {
            None
        } else {
            Some(dot_name(pool.class_name(catch_type).ok_or_else(|| {
                ClassError::new(
                    catch_at,
                    format!("exception catch_type index {catch_type} is not a Class entry"),
                )
            })?))
        };
        exceptions.push(ExceptionEntry {
            start_pc,
            end_pc,
            handler_pc,
            catch_type: catch_name,
        });
    }

    let mut line_numbers = Vec::new();
    for attribute in read_attributes(&mut reader)? {
        match attribute.name(pool)? {
            "LineNumberTable" => {
                parse_line_numbers(attribute.body, attribute.body_at, &mut line_numbers)?
            }
            other => parse_nested_attribute(
                other,
                attribute.body,
                attribute.body_at,
                pool,
                depth.saturating_add(1),
            )?,
        }
    }

    Ok(Code {
        max_stack,
        max_locals,
        instructions,
        exceptions,
        line_numbers,
    })
}

/// Dispatches attributes that can legally appear nested inside another attribute.
/// Only `Code` recurses; the depth guard stops a hostile file from nesting it until
/// the stack dies.
fn parse_nested_attribute(
    name: &str,
    body: &[u8],
    base: usize,
    pool: &ConstantPool,
    depth: u8,
) -> ClassResult<()> {
    if name == "Code" {
        parse_code(body, base, pool, depth)?;
    }
    Ok(())
}

fn parse_line_numbers(body: &[u8], base: usize, out: &mut Vec<(u16, u16)>) -> ClassResult<()> {
    let mut reader = Reader::at(body, base);
    let at = reader.offset();
    let count = reader.u16()? as usize;
    let needed = count
        .checked_mul(4)
        .and_then(|n| n.checked_add(2))
        .ok_or_else(|| ClassError::new(at, "LineNumberTable size overflows"))?;
    if needed > body.len() {
        return Err(ClassError::new(
            at,
            format!(
                "LineNumberTable declares {count} entries ({needed} bytes) but attribute is {} bytes",
                body.len()
            ),
        ));
    }
    for _ in 0..count {
        let start_pc = reader.u16()?;
        let line = reader.u16()?;
        out.push((start_pc, line));
    }
    Ok(())
}

fn parse_bootstrap_methods(
    body: &[u8],
    base: usize,
    pool: &ConstantPool,
) -> ClassResult<Vec<BootstrapMethod>> {
    let mut reader = Reader::at(body, base);
    let count_at = reader.offset();
    let count = reader.u16()? as usize;
    // method_ref + argument count per entry
    if count
        .checked_mul(4)
        .map_or(true, |need| need > reader.remaining())
    {
        return Err(ClassError::new(
            count_at,
            format!(
                "bootstrap method count {count} cannot fit in {} remaining bytes",
                reader.remaining()
            ),
        ));
    }
    let mut methods = Vec::with_capacity(count);
    for _ in 0..count {
        let method_at = reader.offset();
        let method_ref = reader.u16()?;
        if !matches!(pool.get(method_ref), Some(CpEntry::MethodHandle(..))) {
            return Err(ClassError::new(
                method_at,
                format!("bootstrap method_ref {method_ref} is not a MethodHandle"),
            ));
        }
        let arguments_at = reader.offset();
        let argument_count = reader.u16()? as usize;
        if argument_count
            .checked_mul(2)
            .map_or(true, |need| need > reader.remaining())
        {
            return Err(ClassError::new(
                arguments_at,
                format!(
                    "bootstrap argument count {argument_count} cannot fit in {} remaining bytes",
                    reader.remaining()
                ),
            ));
        }
        let mut arguments = Vec::with_capacity(argument_count);
        for _ in 0..argument_count {
            let at = reader.offset();
            let index = reader.u16()?;
            if pool.get(index).is_none() {
                return Err(ClassError::new(
                    at,
                    format!("bootstrap argument index {index} is out of range"),
                ));
            }
            arguments.push(index);
        }
        methods.push(BootstrapMethod {
            method_ref,
            arguments,
        });
    }
    Ok(methods)
}

fn parse_inner_classes(
    body: &[u8],
    base: usize,
    pool: &ConstantPool,
) -> ClassResult<Vec<InnerClass>> {
    let mut reader = Reader::at(body, base);
    let count_at = reader.offset();
    let count = reader.u16()? as usize;
    // inner, outer, inner_name, access
    if count
        .checked_mul(8)
        .map_or(true, |need| need > reader.remaining())
    {
        return Err(ClassError::new(
            count_at,
            format!(
                "inner class count {count} cannot fit in {} remaining bytes",
                reader.remaining()
            ),
        ));
    }
    let mut classes = Vec::with_capacity(count);
    for _ in 0..count {
        let inner_at = reader.offset();
        let inner = reader.u16()?;
        let outer_at = reader.offset();
        let outer = reader.u16()?;
        let name_at = reader.offset();
        let inner_name = reader.u16()?;
        let access = reader.u16()?;
        let inner = pool.class_name(inner).map(dot_name).ok_or_else(|| {
            ClassError::new(
                inner_at,
                format!("InnerClasses inner index {inner} is not a Class entry"),
            )
        })?;
        let outer = if outer == 0 {
            None
        } else {
            Some(pool.class_name(outer).map(dot_name).ok_or_else(|| {
                ClassError::new(
                    outer_at,
                    format!("InnerClasses outer index {outer} is not a Class entry"),
                )
            })?)
        };
        let inner_name = if inner_name == 0 {
            None
        } else {
            Some(
                pool.utf8(inner_name)
                    .ok_or_else(|| {
                        ClassError::new(
                            name_at,
                            format!("InnerClasses inner_name index {inner_name} is not a Utf8 entry"),
                        )
                    })?
                    .to_string(),
            )
        };
        classes.push(InnerClass {
            inner,
            outer,
            inner_name,
            access,
        });
    }
    Ok(classes)
}

/// JVM internal name (`a/b/C`) to source name (`a.b.C`).
fn dot_name(value: &str) -> String {
    value.replace('/', ".")
}

// ---------------------------------------------------------------- modified UTF-8

/// Decodes JVM "modified UTF-8": NUL is `C0 80` and supplementary characters are
/// surrogate pairs (there are no four-byte sequences). Invalid sequences are a typed
/// error instead of a replacement character, so a hostile name cannot silently
/// become a different name.
pub fn decode_modified_utf8(bytes: &[u8]) -> Result<String> {
    decode_modified_utf8_at(bytes, 0).map_err(Error::from)
}

fn decode_modified_utf8_at(bytes: &[u8], base: usize) -> ClassResult<String> {
    let mut units: Vec<u16> = Vec::with_capacity(bytes.len());
    let mut unit_offsets: Vec<usize> = Vec::with_capacity(bytes.len());
    let mut index = 0usize;
    while index < bytes.len() {
        let start = index;
        let b = bytes[index];
        let unit = if b & 0x80 == 0 {
            index += 1;
            b as u16
        } else if b & 0xE0 == 0xC0 {
            let b2 = *bytes
                .get(index + 1)
                .ok_or_else(|| utf8_error(base, start, "truncated two-byte sequence"))?;
            if b2 & 0xC0 != 0x80 {
                return Err(utf8_error(
                    base,
                    start,
                    format!("invalid continuation byte {b2:#04x}"),
                ));
            }
            index += 2;
            let value = (((b & 0x1F) as u16) << 6) | (b2 & 0x3F) as u16;
            // C0 80 is the one legal overlong form: it spells NUL.
            if value != 0 && value < 0x80 {
                return Err(utf8_error(base, start, "overlong two-byte sequence"));
            }
            value
        } else if b & 0xF0 == 0xE0 {
            let b2 = *bytes
                .get(index + 1)
                .ok_or_else(|| utf8_error(base, start, "truncated three-byte sequence"))?;
            let b3 = *bytes
                .get(index + 2)
                .ok_or_else(|| utf8_error(base, start, "truncated three-byte sequence"))?;
            if b2 & 0xC0 != 0x80 || b3 & 0xC0 != 0x80 {
                return Err(utf8_error(
                    base,
                    start,
                    "invalid continuation byte in three-byte sequence",
                ));
            }
            index += 3;
            let value = (((b & 0x0F) as u16) << 12)
                | (((b2 & 0x3F) as u16) << 6)
                | (b3 & 0x3F) as u16;
            if value < 0x800 {
                return Err(utf8_error(base, start, "overlong three-byte sequence"));
            }
            value
        } else {
            return Err(utf8_error(
                base,
                start,
                format!("invalid leading byte {b:#04x}"),
            ));
        };
        units.push(unit);
        unit_offsets.push(start);
    }
    // Surrogate pairs are how supplementary characters are encoded; a lone
    // surrogate is not text and is rejected instead of replaced.
    let mut index = 0usize;
    while index < units.len() {
        let unit = units[index];
        if (0xD800..=0xDBFF).contains(&unit) {
            if !matches!(units.get(index + 1), Some(0xDC00..=0xDFFF)) {
                return Err(utf8_error(
                    base,
                    unit_offsets[index],
                    "unpaired high surrogate",
                ));
            }
            index += 2;
        } else if (0xDC00..=0xDFFF).contains(&unit) {
            return Err(utf8_error(
                base,
                unit_offsets[index],
                "unpaired low surrogate",
            ));
        } else {
            index += 1;
        }
    }
    Ok(String::from_utf16_lossy(&units))
}

fn utf8_error(base: usize, offset: usize, reason: impl Into<String>) -> ClassError {
    ClassError::new(
        base.saturating_add(offset),
        format!("modified UTF-8: {}", reason.into()),
    )
}

// ---------------------------------------------------------------- reader

/// Bounds-checked big-endian reader. Every method returns a typed error with the
/// absolute class-file offset instead of panicking, so a truncated or hostile class
/// cannot take the process down.
pub struct Reader<'a> {
    bytes: &'a [u8],
    position: usize,
    base: usize,
}

impl<'a> Reader<'a> {
    pub fn new(bytes: &'a [u8]) -> Self {
        Self {
            bytes,
            position: 0,
            base: 0,
        }
    }

    /// Reader over an attribute body that begins at `base` in the class file.
    pub fn at(bytes: &'a [u8], base: usize) -> Self {
        Self {
            bytes,
            position: 0,
            base,
        }
    }

    pub fn position(&self) -> usize {
        self.position
    }

    /// Absolute offset in the enclosing class file.
    pub fn offset(&self) -> usize {
        self.base.saturating_add(self.position)
    }

    pub fn remaining(&self) -> usize {
        self.bytes.len().saturating_sub(self.position)
    }

    /// Reads a u32 length and converts it to `usize` without truncation.
    pub fn length_u32(&mut self) -> ClassResult<usize> {
        let at = self.offset();
        let value = self.u32()?;
        usize::try_from(value)
            .map_err(|_| ClassError::new(at, format!("length {value} does not fit in usize")))
    }

    fn take(&mut self, count: usize) -> ClassResult<&'a [u8]> {
        let start = self.offset();
        let end = self.position.checked_add(count).ok_or_else(|| {
            ClassError::new(start, format!("offset overflow reading {count} bytes"))
        })?;
        if end > self.bytes.len() {
            return Err(ClassError::new(
                start,
                format!(
                    "truncated: wanted {count} bytes, {} available",
                    self.remaining()
                ),
            ));
        }
        let slice = &self.bytes[self.position..end];
        self.position = end;
        Ok(slice)
    }

    pub fn bytes(&mut self, count: usize) -> ClassResult<&'a [u8]> {
        self.take(count)
    }

    pub fn u8(&mut self) -> ClassResult<u8> {
        Ok(self.take(1)?[0])
    }

    pub fn u16(&mut self) -> ClassResult<u16> {
        let b = self.take(2)?;
        Ok(u16::from_be_bytes([b[0], b[1]]))
    }

    pub fn u32(&mut self) -> ClassResult<u32> {
        let b = self.take(4)?;
        Ok(u32::from_be_bytes([b[0], b[1], b[2], b[3]]))
    }

    pub fn u64(&mut self) -> ClassResult<u64> {
        let b = self.take(8)?;
        Ok(u64::from_be_bytes([
            b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7],
        ]))
    }

    pub fn s1(&mut self) -> ClassResult<i8> {
        Ok(self.u8()? as i8)
    }

    pub fn s2(&mut self) -> ClassResult<i16> {
        Ok(self.u16()? as i16)
    }

    pub fn s4(&mut self) -> ClassResult<i32> {
        Ok(self.u32()? as i32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Builds the smallest legal class file: `public class T { }` compiled at v52.
    fn minimal_class() -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(&0xCAFE_BABEu32.to_be_bytes());
        out.extend_from_slice(&0u16.to_be_bytes()); // minor
        out.extend_from_slice(&52u16.to_be_bytes()); // major
        out.extend_from_slice(&5u16.to_be_bytes()); // pool count
        // #1 Utf8 T
        out.push(1);
        out.extend_from_slice(&1u16.to_be_bytes());
        out.push(b'T');
        // #2 Class #1
        out.push(7);
        out.extend_from_slice(&1u16.to_be_bytes());
        // #3 Utf8 java/lang/Object
        out.push(1);
        out.extend_from_slice(&16u16.to_be_bytes());
        out.extend_from_slice(b"java/lang/Object");
        // #4 Class #3
        out.push(7);
        out.extend_from_slice(&3u16.to_be_bytes());
        out.extend_from_slice(&ACC_PUBLIC.to_be_bytes());
        out.extend_from_slice(&2u16.to_be_bytes()); // this
        out.extend_from_slice(&4u16.to_be_bytes()); // super
        out.extend_from_slice(&0u16.to_be_bytes()); // interfaces
        out.extend_from_slice(&0u16.to_be_bytes()); // fields
        out.extend_from_slice(&0u16.to_be_bytes()); // methods
        out.extend_from_slice(&0u16.to_be_bytes()); // attributes
        out
    }

    /// A class with one field, one method carrying `Code` + `LineNumberTable`, and a
    /// class-level `SourceFile` attribute.
    fn sample_class() -> Vec<u8> {
        fn utf8(out: &mut Vec<u8>, text: &str) {
            out.push(1);
            out.extend_from_slice(&(text.len() as u16).to_be_bytes());
            out.extend_from_slice(text.as_bytes());
        }
        let mut out = Vec::new();
        out.extend_from_slice(&0xCAFE_BABEu32.to_be_bytes());
        out.extend_from_slice(&0u16.to_be_bytes());
        out.extend_from_slice(&52u16.to_be_bytes());
        out.extend_from_slice(&13u16.to_be_bytes()); // pool count
        utf8(&mut out, "T"); // #1
        out.extend_from_slice(&[7]);
        out.extend_from_slice(&1u16.to_be_bytes()); // #2 Class #1
        utf8(&mut out, "java/lang/Object"); // #3
        out.extend_from_slice(&[7]);
        out.extend_from_slice(&3u16.to_be_bytes()); // #4 Class #3
        utf8(&mut out, "f"); // #5
        utf8(&mut out, "I"); // #6
        utf8(&mut out, "m"); // #7
        utf8(&mut out, "()V"); // #8
        utf8(&mut out, "Code"); // #9
        utf8(&mut out, "SourceFile"); // #10
        utf8(&mut out, "T.java"); // #11
        utf8(&mut out, "LineNumberTable"); // #12
        out.extend_from_slice(&ACC_PUBLIC.to_be_bytes());
        out.extend_from_slice(&2u16.to_be_bytes());
        out.extend_from_slice(&4u16.to_be_bytes());
        out.extend_from_slice(&0u16.to_be_bytes()); // interfaces
        out.extend_from_slice(&1u16.to_be_bytes()); // fields
        out.extend_from_slice(&ACC_PRIVATE.to_be_bytes());
        out.extend_from_slice(&5u16.to_be_bytes());
        out.extend_from_slice(&6u16.to_be_bytes());
        out.extend_from_slice(&0u16.to_be_bytes()); // field attributes
        out.extend_from_slice(&1u16.to_be_bytes()); // methods
        out.extend_from_slice(&ACC_PUBLIC.to_be_bytes());
        out.extend_from_slice(&7u16.to_be_bytes());
        out.extend_from_slice(&8u16.to_be_bytes());
        out.extend_from_slice(&1u16.to_be_bytes()); // method attributes
        let mut code = Vec::new();
        code.extend_from_slice(&1u16.to_be_bytes()); // max_stack
        code.extend_from_slice(&1u16.to_be_bytes()); // max_locals
        code.extend_from_slice(&1u32.to_be_bytes()); // code_length
        code.push(0xB1); // return
        code.extend_from_slice(&0u16.to_be_bytes()); // exception table
        code.extend_from_slice(&1u16.to_be_bytes()); // code attributes
        code.extend_from_slice(&12u16.to_be_bytes()); // LineNumberTable
        code.extend_from_slice(&6u32.to_be_bytes());
        code.extend_from_slice(&1u16.to_be_bytes()); // count
        code.extend_from_slice(&0u16.to_be_bytes()); // start_pc
        code.extend_from_slice(&7u16.to_be_bytes()); // line
        out.extend_from_slice(&9u16.to_be_bytes()); // "Code"
        out.extend_from_slice(&(code.len() as u32).to_be_bytes());
        out.extend_from_slice(&code);
        out.extend_from_slice(&1u16.to_be_bytes()); // class attributes
        out.extend_from_slice(&10u16.to_be_bytes()); // SourceFile
        out.extend_from_slice(&2u32.to_be_bytes());
        out.extend_from_slice(&11u16.to_be_bytes());
        out
    }

    /// A class whose pool is supplied verbatim; `this_class` is #1.
    fn class_with_pool(pool_count: u16, pool: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(&0xCAFE_BABEu32.to_be_bytes());
        out.extend_from_slice(&0u16.to_be_bytes());
        out.extend_from_slice(&52u16.to_be_bytes());
        out.extend_from_slice(&pool_count.to_be_bytes());
        out.extend_from_slice(pool);
        out.extend_from_slice(&ACC_PUBLIC.to_be_bytes());
        out.extend_from_slice(&1u16.to_be_bytes()); // this_class
        out.extend_from_slice(&0u16.to_be_bytes()); // super_class
        out.extend_from_slice(&0u16.to_be_bytes()); // interfaces
        out.extend_from_slice(&0u16.to_be_bytes()); // fields
        out.extend_from_slice(&0u16.to_be_bytes()); // methods
        out.extend_from_slice(&0u16.to_be_bytes()); // attributes
        out
    }

    fn pool_with(names: &[&str]) -> ConstantPool {
        let mut entries: Vec<Option<CpEntry>> = vec![None];
        for name in names {
            entries.push(Some(CpEntry::Utf8((*name).to_string())));
        }
        ConstantPool { entries }
    }

    fn parse_error(bytes: &[u8]) -> String {
        match ClassFile::parse(bytes) {
            Err(Error::Class { message, .. }) => message,
            other => panic!("expected a class error, got {other:?}"),
        }
    }

    #[test]
    fn parses_minimal_class() {
        let class = ClassFile::parse(&minimal_class()).unwrap();
        assert_eq!(class.name, "T");
        assert_eq!(class.super_name.as_deref(), Some("java.lang.Object"));
        assert_eq!(class.major, 52);
        assert!(class.fields.is_empty());
        assert!(class.methods.is_empty());
    }

    #[test]
    fn parses_sample_class() {
        let class = ClassFile::parse(&sample_class()).unwrap();
        assert_eq!(class.name, "T");
        assert_eq!(class.fields.len(), 1);
        assert_eq!(class.fields[0].name, "f");
        assert_eq!(class.fields[0].descriptor, "I");
        assert_eq!(class.methods.len(), 1);
        let code = class.methods[0].code.as_ref().unwrap();
        assert_eq!(code.instructions.len(), 1);
        assert_eq!(code.line_numbers, vec![(0, 7)]);
        assert_eq!(class.source_file.as_deref(), Some("T.java"));
    }

    #[test]
    fn rejects_empty_file_and_magic_only() {
        assert!(ClassFile::parse(&[]).is_err());
        assert!(ClassFile::parse(&0xCAFE_BABEu32.to_be_bytes()).is_err());
    }

    #[test]
    fn rejects_bad_magic_at_offset_zero() {
        let mut bad = minimal_class();
        bad[0] = 0;
        let message = parse_error(&bad);
        assert!(message.starts_with("class file offset 0:"), "{message}");
    }

    #[test]
    fn rejects_bad_version() {
        for major in [0u16, 44, 66, 0xFFFF] {
            let mut bad = minimal_class();
            bad[6..8].copy_from_slice(&major.to_be_bytes());
            let message = parse_error(&bad);
            assert!(message.contains("version"), "{message}");
        }
        // A preview build (minor 0xFFFF) stays legal.
        let mut preview = minimal_class();
        preview[4..6].copy_from_slice(&0xFFFFu16.to_be_bytes());
        assert!(ClassFile::parse(&preview).is_ok());
    }

    #[test]
    fn rejects_absurd_constant_pool_count() {
        let mut bad = minimal_class();
        bad[8..10].copy_from_slice(&0xFFFFu16.to_be_bytes());
        assert!(ClassFile::parse(&bad).is_err());
        bad[8..10].copy_from_slice(&0u16.to_be_bytes());
        assert!(ClassFile::parse(&bad).is_err());
    }

    #[test]
    fn rejects_every_truncated_prefix() {
        for base in [minimal_class(), sample_class()] {
            for length in 0..base.len() {
                assert!(
                    ClassFile::parse(&base[..length]).is_err(),
                    "accepted a {length}/{} byte prefix",
                    base.len()
                );
            }
            assert!(ClassFile::parse(&base).is_ok());
        }
    }

    #[test]
    fn rejects_oversized_attribute_length() {
        let mut bad = sample_class();
        let n = bad.len();
        // tail is [name u16][length u32][body u16]
        bad[n - 6..n - 2].copy_from_slice(&0xFFFF_FFFFu32.to_be_bytes());
        let message = parse_error(&bad);
        assert!(message.contains("truncated"), "{message}");
    }

    #[test]
    fn rejects_attribute_count_that_cannot_fit() {
        let mut bad = minimal_class();
        let n = bad.len();
        bad[n - 2..].copy_from_slice(&0xFFFFu16.to_be_bytes());
        assert!(ClassFile::parse(&bad).is_err());
    }

    #[test]
    fn rejects_attribute_name_that_is_not_utf8() {
        let mut bad = sample_class();
        let n = bad.len();
        bad[n - 8..n - 6].copy_from_slice(&0u16.to_be_bytes());
        assert!(ClassFile::parse(&bad).is_err());
    }

    #[test]
    fn rejects_tag_mismatched_pool_reference() {
        let mut pool = Vec::new();
        pool.extend_from_slice(&[7, 0, 2]); // #1 Class -> #2
        pool.extend_from_slice(&[3, 0, 0, 0, 7]); // #2 Integer
        let message = parse_error(&class_with_pool(3, &pool));
        assert!(message.contains("expected Utf8"), "{message}");
    }

    #[test]
    fn rejects_wide_entry_without_second_slot() {
        let mut pool = Vec::new();
        pool.push(5); // #1 Long
        pool.extend_from_slice(&0u64.to_be_bytes());
        assert!(ClassFile::parse(&class_with_pool(2, &pool)).is_err());
    }

    #[test]
    fn rejects_missing_pool_index() {
        let mut pool = Vec::new();
        pool.extend_from_slice(&[7, 0, 9]); // #1 Class -> #9
        let message = parse_error(&class_with_pool(2, &pool));
        assert!(message.contains("missing constant pool index 9"), "{message}");
    }

    #[test]
    fn rejects_class_larger_than_cap() {
        let oversized = vec![0u8; MAX_CLASS_BYTES + 1];
        let message = parse_error(&oversized);
        assert!(message.contains("limit"), "{message}");
    }

    #[test]
    fn rejects_trailing_bytes() {
        let mut bytes = minimal_class();
        bytes.push(0);
        let message = parse_error(&bytes);
        assert!(message.contains("trailing"), "{message}");
    }

    #[test]
    fn rejects_code_length_outside_jvm_limit() {
        let pool = pool_with(&[]);
        let mut body = Vec::new();
        body.extend_from_slice(&1u16.to_be_bytes());
        body.extend_from_slice(&1u16.to_be_bytes());
        body.extend_from_slice(&0u32.to_be_bytes()); // code_length 0
        body.extend_from_slice(&0u16.to_be_bytes());
        body.extend_from_slice(&0u16.to_be_bytes());
        assert!(parse_code(&body, 0, &pool, 0).is_err());
        body[4..8].copy_from_slice(&65_536u32.to_be_bytes());
        assert!(parse_code(&body, 0, &pool, 0).is_err());
    }

    fn code_body(inner: Option<&[u8]>) -> Vec<u8> {
        let mut body = Vec::new();
        body.extend_from_slice(&1u16.to_be_bytes()); // max_stack
        body.extend_from_slice(&1u16.to_be_bytes()); // max_locals
        body.extend_from_slice(&1u32.to_be_bytes()); // code_length
        body.push(0xB1); // return
        body.extend_from_slice(&0u16.to_be_bytes()); // exception table
        match inner {
            None => body.extend_from_slice(&0u16.to_be_bytes()),
            Some(attribute) => {
                body.extend_from_slice(&1u16.to_be_bytes());
                body.extend_from_slice(&1u16.to_be_bytes()); // "Code"
                body.extend_from_slice(&(attribute.len() as u32).to_be_bytes());
                body.extend_from_slice(attribute);
            }
        }
        body
    }

    #[test]
    fn rejects_deeply_nested_attributes() {
        let pool = pool_with(&["Code"]);
        let mut body = code_body(None);
        for _ in 0..=MAX_ATTRIBUTE_DEPTH {
            body = code_body(Some(&body));
        }
        let error = parse_code(&body, 0, &pool, 0).unwrap_err();
        assert!(error.to_string().contains("nesting"), "{error}");
    }

    #[test]
    fn modified_utf8_edge_cases() {
        assert_eq!(decode_modified_utf8(b"hello").unwrap(), "hello");
        // NUL is C0 80; a raw 0 byte is also accepted because DataInput.readUTF does.
        assert_eq!(decode_modified_utf8(&[0xC0, 0x80]).unwrap(), "\0");
        assert_eq!(decode_modified_utf8(&[0x00]).unwrap(), "\0");
        // Surrogate pair for U+1F600.
        assert_eq!(
            decode_modified_utf8(&[0xED, 0xA0, 0xBD, 0xED, 0xB8, 0x80]).unwrap(),
            "😀"
        );
        for bad in [
            &[0xED, 0xA0, 0xBD][..],        // unpaired high surrogate
            &[0xED, 0xB8, 0x80][..],        // unpaired low surrogate
            &[0xC1, 0x81][..],             // overlong 'A'
            &[0xC0, 0x41][..],             // invalid continuation
            &[0xE0, 0x80][..],             // truncated three-byte sequence
            &[0xE0, 0x80, 0x80][..],       // overlong three-byte sequence
            &[0xF0, 0x9F, 0x98, 0x80][..], // four-byte sequences do not exist here
            &[0x80][..],                  // continuation byte as a leading byte
        ] {
            assert!(decode_modified_utf8(bad).is_err(), "accepted {bad:02x?}");
        }
    }

    #[test]
    fn errors_carry_class_file_offsets() {
        let mut bad = minimal_class();
        bad[0] = 0;
        assert!(parse_error(&bad).starts_with("class file offset 0:"));
        let message = parse_error(&minimal_class()[..20]);
        assert!(message.starts_with("class file offset 20:"), "{message}");
    }

    #[test]
    fn pool_resolution_helpers() {
        let class = ClassFile::parse(&minimal_class()).unwrap();
        assert_eq!(class.pool.utf8(1), Some("T"));
        assert_eq!(class.pool.class_name(2), Some("T"));
        assert_eq!(class.pool.class_name(4), Some("java/lang/Object"));
        assert!(class.pool.get(0).is_none());
        assert_eq!(class.internal_name(), "T");
        assert_eq!(class.package(), "");
        assert_eq!(class.simple_name(), "T");
    }

    // ------------------------------------------------------------ fuzz corpus

    /// Deterministic xorshift64: no external crate, same stream everywhere.
    struct XorShift(u64);

    impl XorShift {
        fn new(seed: u64) -> Self {
            Self(if seed == 0 { 0x9E37_79B9_7F4A_7C15 } else { seed })
        }

        fn next(&mut self) -> u64 {
            let mut x = self.0;
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            self.0 = x;
            x
        }

        fn below(&mut self, bound: usize) -> usize {
            if bound == 0 {
                0
            } else {
                (self.next() % bound as u64) as usize
            }
        }
    }

    fn collect_classes(dir: &std::path::Path, out: &mut Vec<Vec<u8>>) {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        let mut paths: Vec<std::path::PathBuf> =
            entries.flatten().map(|entry| entry.path()).collect();
        paths.sort();
        for path in paths {
            if path.is_dir() {
                collect_classes(&path, out);
            } else if path.extension().and_then(|ext| ext.to_str()) == Some("class") {
                if let Ok(bytes) = std::fs::read(&path) {
                    if bytes.len() <= 1 << 20 {
                        out.push(bytes);
                    }
                }
            }
        }
    }

    fn corpus() -> Vec<Vec<u8>> {
        let mut corpus = vec![minimal_class(), sample_class()];
        // Real classes from the helper build, read-only. The local 1.8.9 jar is not
        // part of this checkout, so it contributes nothing here.
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..")
            .join("java")
            .join("ojbs-helper")
            .join("out");
        collect_classes(&root, &mut corpus);
        corpus
    }

    fn mutate(rng: &mut XorShift, data: &mut Vec<u8>, others: &[Vec<u8>]) {
        match rng.below(8) {
            0 if !data.is_empty() => {
                let at = rng.below(data.len());
                data[at] ^= 1 << rng.below(8);
            }
            1 if !data.is_empty() => {
                let at = rng.below(data.len());
                data[at] = rng.next() as u8;
            }
            2 => {
                let at = rng.below(data.len() + 1);
                data.truncate(at);
            }
            3 => {
                let at = rng.below(data.len() + 1);
                let count = rng.below(8) + 1;
                for _ in 0..count {
                    let at = at.min(data.len());
                    data.insert(at, rng.next() as u8);
                }
            }
            4 if data.len() >= 2 => {
                let at = rng.below(data.len() - 1);
                let value = [0u16, 1, 0x7FFF, 0xFFFF, 0xFFFE][rng.below(5)];
                data[at..at + 2].copy_from_slice(&value.to_be_bytes());
            }
            5 if data.len() >= 4 => {
                let at = rng.below(data.len() - 3);
                let value = [0u32, 1, 0x7FFF_FFFF, 0xFFFF_FFFF, 0xFFFF][rng.below(5)];
                data[at..at + 4].copy_from_slice(&value.to_be_bytes());
            }
            6 if !others.is_empty() => {
                let other = &others[rng.below(others.len())];
                if !other.is_empty() {
                    let from = rng.below(other.len());
                    let count = rng.below(16) + 1;
                    let end = (from + count).min(other.len());
                    let at = rng.below(data.len() + 1);
                    data.splice(at..at, other[from..end].iter().copied());
                }
            }
            _ if !data.is_empty() => {
                let at = rng.below(data.len());
                let count = rng.below(16) + 1;
                let end = (at + count).min(data.len());
                for byte in &mut data[at..end] {
                    *byte = 0;
                }
            }
            _ => {}
        }
    }

    #[test]
    fn fuzz_two_thousand_mutations_never_panic() {
        let corpus = corpus();
        assert!(corpus.len() >= 2);
        let mut rng = XorShift::new(0x0DDB_1EA5_5EED_2026);
        let mut ok = 0usize;
        let mut err = 0usize;
        for iteration in 0..2_000 {
            let base = &corpus[iteration % corpus.len()];
            let mut data = base.clone();
            for _ in 0..=rng.below(3) {
                mutate(&mut rng, &mut data, &corpus);
            }
            let outcome = std::panic::catch_unwind(|| ClassFile::parse(&data));
            match outcome {
                Ok(Ok(_)) => ok += 1,
                Ok(Err(error)) => {
                    err += 1;
                    assert!(!error.to_string().is_empty());
                }
                Err(_) => panic!(
                    "parser panicked on iteration {iteration} ({} bytes, seed 0x0DDB1EA55EED2026)",
                    data.len()
                ),
            }
        }
        // Both paths must be exercised; a fuzz run that only ever errors is not
        // exploring the parser.
        assert!(ok > 0 && err > 0, "ok={ok} err={err}");
    }

    #[test]
    fn parses_real_corpus() {
        for bytes in corpus() {
            ClassFile::parse(&bytes).unwrap();
        }
    }
}
