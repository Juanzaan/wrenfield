//! JVM class-file parser (through Java 21 / class version 65).
//!
//! Produces a fully resolved model: class name, super class, interfaces, fields with
//! their constant values, methods with decoded bytecode, and the attributes the
//! decompiler cares about (`Signature`, `Exceptions`, `BootstrapMethods`,
//! `InnerClasses`, `SourceFile`). Constant-pool indices are resolved to names during
//! the parse so later stages never touch the pool.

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

#[derive(Debug, Clone, Default)]
pub struct ConstantPool {
    entries: Vec<Option<CpEntry>>,
}

impl ConstantPool {
    pub fn get(&self, index: u16) -> Option<&CpEntry> {
        self.entries.get(index as usize).and_then(Option::as_ref)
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

#[derive(Debug, Clone, PartialEq)]
pub enum Constant {
    Int(i32),
    Long(i64),
    Float(f32),
    Double(f64),
    String(String),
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

#[derive(Debug, Clone)]
pub struct Field {
    pub access: u16,
    pub name: String,
    pub descriptor: String,
    pub constant: Option<Constant>,
    pub signature: Option<String>,
}

#[derive(Debug, Clone)]
pub struct ExceptionEntry {
    pub start_pc: u16,
    pub end_pc: u16,
    pub handler_pc: u16,
    /// `None` is a `finally` handler (catch-all).
    pub catch_type: Option<String>,
}

#[derive(Debug, Clone)]
pub struct Code {
    pub max_stack: u16,
    pub max_locals: u16,
    pub instructions: Vec<Insn>,
    pub exceptions: Vec<ExceptionEntry>,
    pub line_numbers: Vec<(u16, u16)>,
}

#[derive(Debug, Clone)]
pub struct Method {
    pub access: u16,
    pub name: String,
    pub descriptor: String,
    pub code: Option<Code>,
    pub exceptions: Vec<String>,
    pub signature: Option<String>,
    pub annotation_default: bool,
}

#[derive(Debug, Clone)]
pub struct BootstrapMethod {
    pub method_ref: u16,
    pub arguments: Vec<u16>,
}

#[derive(Debug, Clone)]
pub struct InnerClass {
    pub inner: String,
    pub outer: Option<String>,
    pub inner_name: Option<String>,
    pub access: u16,
}

#[derive(Debug, Clone)]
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
}

impl ClassFile {
    pub fn parse(bytes: &[u8]) -> Result<Self> {
        let mut reader = Reader::new(bytes);
        let magic = reader.u32()?;
        if magic != 0xCAFE_BABE {
            return Err(Error::Class {
                class: "<unknown>".into(),
                message: format!("bad magic {magic:08x}"),
            });
        }
        let minor = reader.u16()?;
        let major = reader.u16()?;
        let pool = parse_constant_pool(&mut reader)?;

        let access = reader.u16()?;
        let this_class = reader.u16()?;
        let super_class = reader.u16()?;
        let name = pool
            .class_name(this_class)
            .map(dot_name)
            .unwrap_or_else(|| "<missing this_class>".to_string());
        let super_name = if super_class == 0 {
            None
        } else {
            pool.class_name(super_class).map(dot_name)
        };

        let interface_count = reader.u16()? as usize;
        let mut interfaces = Vec::with_capacity(interface_count);
        for _ in 0..interface_count {
            let index = reader.u16()?;
            interfaces.push(
                pool.class_name(index)
                    .map(dot_name)
                    .unwrap_or_else(|| "<missing>".to_string()),
            );
        }

        let field_count = reader.u16()? as usize;
        let mut fields = Vec::with_capacity(field_count);
        for _ in 0..field_count {
            fields.push(parse_field(&mut reader, &pool)?);
        }

        let method_count = reader.u16()? as usize;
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
        };

        let attribute_count = reader.u16()? as usize;
        for _ in 0..attribute_count {
            let attr_name = class.pool.utf8(reader.u16()?).unwrap_or("").to_string();
            let length = reader.u32()? as usize;
            let body = reader.bytes(length)?;
            match attr_name.as_str() {
                "SourceFile" => {
                    let mut r = Reader::new(body);
                    if let Ok(index) = r.u16() {
                        class.source_file = class.pool.utf8(index).map(str::to_string);
                    }
                }
                "Signature" => {
                    let mut r = Reader::new(body);
                    if let Ok(index) = r.u16() {
                        class.signature = class.pool.utf8(index).map(str::to_string);
                    }
                }
                "BootstrapMethods" => class.bootstrap_methods = parse_bootstrap_methods(body)?,
                "InnerClasses" => class.inner_classes = parse_inner_classes(body, &class.pool)?,
                _ => {}
            }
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

    /// Instruction total across every method body.
    pub fn instruction_count(&self) -> usize {
        self.methods
            .iter()
            .filter_map(|m| m.code.as_ref())
            .map(|c| c.instructions.len())
            .sum()
    }
}

fn parse_constant_pool(reader: &mut Reader<'_>) -> Result<ConstantPool> {
    let count = reader.u16()? as usize;
    let mut entries: Vec<Option<CpEntry>> = Vec::with_capacity(count);
    entries.push(None); // index 0 is unused
    let mut index = 1usize;
    while index < count {
        let tag = reader.u8()?;
        let entry = match tag {
            1 => {
                let length = reader.u16()? as usize;
                CpEntry::Utf8(decode_modified_utf8(reader.bytes(length)?))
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
                return Err(Error::Class {
                    class: "<constant pool>".into(),
                    message: format!("unknown constant pool tag {other} at index {index}"),
                })
            }
        };
        let wide = matches!(entry, CpEntry::Long(_) | CpEntry::Double(_));
        entries.push(Some(entry));
        index += 1;
        if wide {
            entries.push(None);
            index += 1;
        }
    }
    Ok(ConstantPool { entries })
}

fn parse_field(reader: &mut Reader<'_>, pool: &ConstantPool) -> Result<Field> {
    let access = reader.u16()?;
    let name = pool.utf8(reader.u16()?).unwrap_or("").to_string();
    let descriptor = pool.utf8(reader.u16()?).unwrap_or("").to_string();
    let mut field = Field {
        access,
        name,
        descriptor,
        constant: None,
        signature: None,
    };
    let attribute_count = reader.u16()? as usize;
    for _ in 0..attribute_count {
        let attr_name = pool.utf8(reader.u16()?).unwrap_or("").to_string();
        let length = reader.u32()? as usize;
        let body = reader.bytes(length)?;
        match attr_name.as_str() {
            "ConstantValue" => {
                let mut r = Reader::new(body);
                if let Ok(index) = r.u16() {
                    field.constant = match pool.get(index) {
                        Some(CpEntry::Integer(v)) => Some(Constant::Int(*v)),
                        Some(CpEntry::Long(v)) => Some(Constant::Long(*v)),
                        Some(CpEntry::Float(v)) => Some(Constant::Float(*v)),
                        Some(CpEntry::Double(v)) => Some(Constant::Double(*v)),
                        Some(CpEntry::String(s)) => {
                            pool.utf8(*s).map(|v| Constant::String(v.to_string()))
                        }
                        _ => None,
                    };
                }
            }
            "Signature" => {
                let mut r = Reader::new(body);
                if let Ok(index) = r.u16() {
                    field.signature = pool.utf8(index).map(str::to_string);
                }
            }
            _ => {}
        }
    }
    Ok(field)
}

fn parse_method(reader: &mut Reader<'_>, pool: &ConstantPool) -> Result<Method> {
    let access = reader.u16()?;
    let name = pool.utf8(reader.u16()?).unwrap_or("").to_string();
    let descriptor = pool.utf8(reader.u16()?).unwrap_or("").to_string();
    let mut method = Method {
        access,
        name,
        descriptor,
        code: None,
        exceptions: Vec::new(),
        signature: None,
        annotation_default: false,
    };
    let attribute_count = reader.u16()? as usize;
    for _ in 0..attribute_count {
        let attr_name = pool.utf8(reader.u16()?).unwrap_or("").to_string();
        let length = reader.u32()? as usize;
        let body = reader.bytes(length)?;
        match attr_name.as_str() {
            "Code" => method.code = Some(parse_code(body, pool)?),
            "Exceptions" => {
                let mut r = Reader::new(body);
                let count = r.u16()? as usize;
                for _ in 0..count {
                    let index = r.u16()?;
                    if let Some(class) = pool.class_name(index) {
                        method.exceptions.push(dot_name(class));
                    }
                }
            }
            "Signature" => {
                let mut r = Reader::new(body);
                if let Ok(index) = r.u16() {
                    method.signature = pool.utf8(index).map(str::to_string);
                }
            }
            "AnnotationDefault" => method.annotation_default = true,
            _ => {}
        }
    }
    Ok(method)
}

fn parse_code(body: &[u8], pool: &ConstantPool) -> Result<Code> {
    let mut reader = Reader::new(body);
    let max_stack = reader.u16()?;
    let max_locals = reader.u16()?;
    let code_length = reader.u32()? as usize;
    let raw = reader.bytes(code_length)?;
    let instructions = bytecode::decode(raw)?;

    let exception_count = reader.u16()? as usize;
    let mut exceptions = Vec::with_capacity(exception_count);
    for _ in 0..exception_count {
        let start_pc = reader.u16()?;
        let end_pc = reader.u16()?;
        let handler_pc = reader.u16()?;
        let catch_type = reader.u16()?;
        exceptions.push(ExceptionEntry {
            start_pc,
            end_pc,
            handler_pc,
            catch_type: if catch_type == 0 {
                None
            } else {
                pool.class_name(catch_type).map(dot_name)
            },
        });
    }

    let mut line_numbers = Vec::new();
    let attribute_count = reader.u16()? as usize;
    for _ in 0..attribute_count {
        let _name_index = reader.u16()?;
        let length = reader.u32()? as usize;
        let attribute = reader.bytes(length)?;
        // LineNumberTable is the only nested attribute worth keeping: it is what makes
        // the disassembly line up with the original source.
        if attribute.len() >= 2 {
            let mut r = Reader::new(attribute);
            let count = r.u16()? as usize;
            if count * 4 + 2 == attribute.len() {
                for _ in 0..count {
                    let start_pc = r.u16()?;
                    let line = r.u16()?;
                    line_numbers.push((start_pc, line));
                }
            }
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

fn parse_bootstrap_methods(body: &[u8]) -> Result<Vec<BootstrapMethod>> {
    let mut reader = Reader::new(body);
    let count = reader.u16()? as usize;
    let mut methods = Vec::with_capacity(count);
    for _ in 0..count {
        let method_ref = reader.u16()?;
        let argument_count = reader.u16()? as usize;
        let mut arguments = Vec::with_capacity(argument_count);
        for _ in 0..argument_count {
            arguments.push(reader.u16()?);
        }
        methods.push(BootstrapMethod {
            method_ref,
            arguments,
        });
    }
    Ok(methods)
}

fn parse_inner_classes(body: &[u8], pool: &ConstantPool) -> Result<Vec<InnerClass>> {
    let mut reader = Reader::new(body);
    let count = reader.u16()? as usize;
    let mut classes = Vec::with_capacity(count);
    for _ in 0..count {
        let inner = reader.u16()?;
        let outer = reader.u16()?;
        let inner_name = reader.u16()?;
        let access = reader.u16()?;
        classes.push(InnerClass {
            inner: pool.class_name(inner).map(dot_name).unwrap_or_default(),
            outer: pool.class_name(outer).map(dot_name),
            inner_name: pool.utf8(inner_name).map(str::to_string),
            access,
        });
    }
    Ok(classes)
}

/// JVM internal name (`a/b/C`) to source name (`a.b.C`).
fn dot_name(value: &str) -> String {
    value.replace('/', ".")
}

/// JVM "modified UTF-8": NUL is encoded as `C0 80` and supplementary characters as
/// surrogate pairs. Decoded lossily — invalid sequences become U+FFFD rather than
/// failing a whole class.
pub fn decode_modified_utf8(bytes: &[u8]) -> String {
    let mut units: Vec<u16> = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        let b = bytes[index];
        if b & 0x80 == 0 {
            units.push(b as u16);
            index += 1;
        } else if b & 0xE0 == 0xC0 && index + 1 < bytes.len() {
            let b2 = bytes[index + 1];
            units.push((((b & 0x1F) as u16) << 6) | (b2 & 0x3F) as u16);
            index += 2;
        } else if b & 0xF0 == 0xE0 && index + 2 < bytes.len() {
            let b2 = bytes[index + 1];
            let b3 = bytes[index + 2];
            units.push(
                (((b & 0x0F) as u16) << 12)
                    | (((b2 & 0x3F) as u16) << 6)
                    | (b3 & 0x3F) as u16,
            );
            index += 3;
        } else {
            units.push(0xFFFD);
            index += 1;
        }
    }
    String::from_utf16_lossy(&units)
}

/// Bounds-checked big-endian reader. Every method returns an error instead of panicking,
/// so a truncated or hostile class cannot take the process down.
pub struct Reader<'a> {
    bytes: &'a [u8],
    position: usize,
}

impl<'a> Reader<'a> {
    pub fn new(bytes: &'a [u8]) -> Self {
        Self { bytes, position: 0 }
    }

    pub fn position(&self) -> usize {
        self.position
    }

    pub fn remaining(&self) -> usize {
        self.bytes.len().saturating_sub(self.position)
    }

    fn take(&mut self, count: usize) -> Result<&'a [u8]> {
        let end = self.position.checked_add(count).ok_or_else(|| Error::Class {
            class: "<class>".into(),
            message: "offset overflow".into(),
        })?;
        if end > self.bytes.len() {
            return Err(Error::Class {
                class: "<class>".into(),
                message: format!(
                    "truncated: wanted {count} bytes at {}, have {}",
                    self.position,
                    self.remaining()
                ),
            });
        }
        let slice = &self.bytes[self.position..end];
        self.position = end;
        Ok(slice)
    }

    pub fn bytes(&mut self, count: usize) -> Result<&'a [u8]> {
        self.take(count)
    }

    pub fn u8(&mut self) -> Result<u8> {
        Ok(self.take(1)?[0])
    }

    pub fn u16(&mut self) -> Result<u16> {
        let b = self.take(2)?;
        Ok(u16::from_be_bytes([b[0], b[1]]))
    }

    pub fn u32(&mut self) -> Result<u32> {
        let b = self.take(4)?;
        Ok(u32::from_be_bytes([b[0], b[1], b[2], b[3]]))
    }

    pub fn u64(&mut self) -> Result<u64> {
        let b = self.take(8)?;
        Ok(u64::from_be_bytes([
            b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7],
        ]))
    }

    pub fn s1(&mut self) -> Result<i8> {
        Ok(self.u8()? as i8)
    }

    pub fn s2(&mut self) -> Result<i16> {
        Ok(self.u16()? as i16)
    }

    pub fn s4(&mut self) -> Result<i32> {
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
    fn rejects_bad_magic_and_truncation() {
        let mut bad = minimal_class();
        bad[0] = 0;
        assert!(ClassFile::parse(&bad).is_err());
        let truncated = &minimal_class()[..20];
        assert!(ClassFile::parse(truncated).is_err());
    }

    #[test]
    fn decodes_modified_utf8() {
        assert_eq!(decode_modified_utf8(b"hello"), "hello");
        // C0 80 is NUL in modified UTF-8.
        assert_eq!(decode_modified_utf8(&[0xC0, 0x80]), "\0");
        // Surrogate pair for U+1F600.
        assert_eq!(decode_modified_utf8(&[0xED, 0xA0, 0xBD, 0xED, 0xB8, 0x80]), "😀");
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
}
