//! Applies a [`Mappings`] set to class files, jars and directories.
//!
//! The constant pool is edited by reference, never by rewriting whole entries
//! blindly: class names are remapped through `CONSTANT_Class` entries,
//! descriptors through every place the format carries one, and member names
//! through declarations and refs with the owner and descriptor in hand. New
//! UTF-8 entries are appended and existing indices keep their meaning, so raw
//! attribute bodies that index the pool stay valid. A class that needs no edit
//! is returned byte for byte.
//!
//! Everything is bounded: pool growth fails closed when the pool is full, the
//! attributes walked have checked lengths, and archive entries are read through
//! the existing [`crate::zip`] reader.

use std::collections::{HashMap, HashSet};
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

use crate::classfile::{ClassFile, ConstantPool, CpEntry};
use crate::emit_classfile::emit_classfile;
use crate::mappings::{MappingFormat, Mappings};
use crate::zip::{ZipArchive, ZipWriter};

/// Bounds for a directory walk.
const MAX_DIR_DEPTH: usize = 64;
const MAX_DIR_ENTRIES: usize = 1_000_000;

/// Everything that can go wrong while remapping.
#[derive(Debug)]
pub enum RemapError {
    Io(std::io::Error),
    Zip(String),
    Class(String),
    Emit(String),
    Mapping(String),
    Collision(String),
    Limit(String),
}

impl fmt::Display for RemapError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RemapError::Io(error) => write!(f, "{error}"),
            RemapError::Zip(message) => write!(f, "zip: {message}"),
            RemapError::Class(message) => write!(f, "class: {message}"),
            RemapError::Emit(message) => write!(f, "emit: {message}"),
            RemapError::Mapping(message) => write!(f, "mapping: {message}"),
            RemapError::Collision(message) => write!(f, "collision: {message}"),
            RemapError::Limit(message) => write!(f, "limit: {message}"),
        }
    }
}

impl std::error::Error for RemapError {}

impl From<std::io::Error> for RemapError {
    fn from(error: std::io::Error) -> Self {
        RemapError::Io(error)
    }
}

impl From<crate::Error> for RemapError {
    fn from(error: crate::Error) -> Self {
        match error {
            crate::Error::Io(error) => RemapError::Io(error),
            crate::Error::Zip(message) => RemapError::Zip(message),
            crate::Error::Class { class, message } => {
                if class.is_empty() {
                    RemapError::Class(message)
                } else {
                    RemapError::Class(format!("{class}: {message}"))
                }
            }
        }
    }
}

pub type RemapResult<T> = Result<T, RemapError>;

/// What one class remap changed.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ClassRemapStats {
    pub fields_renamed: usize,
    pub methods_renamed: usize,
    pub changed: bool,
}

/// What a whole archive or directory remap did.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RemapReport {
    pub entries_read: usize,
    pub entries_written: usize,
    pub entries_skipped: usize,
    /// Class entries whose mapped name was already taken. The first entry
    /// wins, matching the mapping tables' first-wins policy; the second-pass
    /// class renames in the Lunar pipeline exist to resolve these.
    pub collisions: usize,
    pub classes_remapped: usize,
    pub classes_renamed: usize,
    pub classes_unchanged: usize,
    pub fields_renamed: usize,
    pub methods_renamed: usize,
}

// ------------------------------------------------------------------ one class

/// Remaps one class file. Returns the original bytes untouched when nothing
/// changed, so an identity mapping is a byte-for-byte round trip.
pub fn remap_class_bytes(
    data: &[u8],
    mappings: &Mappings,
) -> RemapResult<(Vec<u8>, ClassRemapStats)> {
    let mut class = ClassFile::parse(data).map_err(|e| RemapError::Class(e.to_string()))?;
    let stats = remap_class(&mut class, mappings)?;
    if !stats.changed {
        return Ok((data.to_vec(), stats));
    }
    let bytes = emit_classfile(&class).map_err(|e| RemapError::Emit(e.to_string()))?;
    Ok((bytes, stats))
}

fn intern(pool: &mut ConstantPool, text: &str) -> RemapResult<u16> {
    pool.utf8_index(text)
        .ok_or_else(|| RemapError::Limit("constant pool is full".into()))
}

fn nat_index(
    pool: &mut ConstantPool,
    cache: &mut HashMap<(u16, u16), u16>,
    name: u16,
    descriptor: u16,
) -> RemapResult<u16> {
    if let Some(index) = cache.get(&(name, descriptor)) {
        return Ok(*index);
    }
    let index = pool
        .push(CpEntry::NameAndType(name, descriptor))
        .ok_or_else(|| RemapError::Limit("constant pool is full".into()))?;
    cache.insert((name, descriptor), index);
    Ok(index)
}

/// Remaps a parsed class in place. The pool is the source of truth; member
/// indices and raw attribute bodies are patched so the emitter writes them.
pub fn remap_class(
    class: &mut ClassFile,
    mappings: &Mappings,
) -> RemapResult<ClassRemapStats> {
    let mut stats = ClassRemapStats::default();
    let this_name = class
        .pool
        .class_name(class.this_class)
        .ok_or_else(|| RemapError::Class("this_class is not a Class entry".into()))?
        .to_string();

    // Existing NameAndType entries, so ref edits reuse instead of duplicating.
    let mut nat_cache: HashMap<(u16, u16), u16> = HashMap::new();
    for (index, slot) in class.pool.slots().iter().enumerate() {
        if let Some(CpEntry::NameAndType(name, descriptor)) = slot {
            nat_cache
                .entry((*name, *descriptor))
                .or_insert(index as u16);
        }
    }
    let mut finalized_nats: HashSet<u16> = HashSet::new();
    let mut finalized_utf8: HashSet<u16> = HashSet::new();

    // 1. Member refs. Owner, name and descriptor are still in the source
    //    namespace here, which is what the mapping resolver expects.
    let mut ref_slots: Vec<(u16, CpEntry)> = Vec::new();
    for (index, slot) in class.pool.slots().iter().enumerate() {
        if let Some(entry @ (CpEntry::FieldRef(..) | CpEntry::MethodRef(..) | CpEntry::InterfaceMethodRef(..))) = slot {
            ref_slots.push((index as u16, entry.clone()));
        }
    }
    for (index, entry) in ref_slots {
        let (class_index, nat, is_field) = match entry {
            CpEntry::FieldRef(c, n) => (c, n, true),
            CpEntry::MethodRef(c, n) => (c, n, false),
            CpEntry::InterfaceMethodRef(c, n) => (c, n, false),
            _ => unreachable!(),
        };
        let owner = class
            .pool
            .class_name(class_index)
            .ok_or_else(|| RemapError::Class(format!("ref #{index} owner is unresolved")))?
            .to_string();
        let (name, descriptor) = class
            .pool
            .name_and_type(nat)
            .ok_or_else(|| RemapError::Class(format!("ref #{index} NameAndType is unresolved")))?;
        let (name, descriptor) = (name.to_string(), descriptor.to_string());
        let target = if is_field {
            mappings.map_field(&owner, &name, &descriptor)
        } else {
            mappings.map_method(&owner, &name, &descriptor)
        };
        let Some(target) = target else { continue };
        if target == name {
            continue;
        }
        let mapped_descriptor = mappings
            .map_descriptor(&descriptor)
            .map_err(|e| RemapError::Mapping(e.to_string()))?;
        let name_index = intern(&mut class.pool, &target)?;
        let descriptor_index = intern(&mut class.pool, &mapped_descriptor)?;
        finalized_utf8.insert(descriptor_index);
        let new_nat = nat_index(&mut class.pool, &mut nat_cache, name_index, descriptor_index)?;
        finalized_nats.insert(new_nat);
        let replacement = match entry {
            CpEntry::FieldRef(c, _) => CpEntry::FieldRef(c, new_nat),
            CpEntry::MethodRef(c, _) => CpEntry::MethodRef(c, new_nat),
            CpEntry::InterfaceMethodRef(c, _) => CpEntry::InterfaceMethodRef(c, new_nat),
            _ => unreachable!(),
        };
        if let Some(slot) = class.pool.slots_mut().get_mut(index as usize) {
            *slot = Some(replacement);
        }
        stats.changed = true;
        if is_field {
            stats.fields_renamed += 1;
        } else {
            stats.methods_renamed += 1;
        }
    }

    // 2. Member declarations.
    for field in &mut class.fields {
        let name = class.pool.utf8(field.name_index).unwrap_or("").to_string();
        let descriptor = class
            .pool
            .utf8(field.descriptor_index)
            .unwrap_or("")
            .to_string();
        let target = mappings.map_field(&this_name, &name, &descriptor);
        let mapped_descriptor = mappings
            .map_descriptor(&descriptor)
            .map_err(|e| RemapError::Mapping(e.to_string()))?;
        if let Some(target) = target.filter(|t| t != &name) {
            field.name_index = intern(&mut class.pool, &target)?;
            stats.fields_renamed += 1;
            stats.changed = true;
        }
        if mapped_descriptor != descriptor {
            let index = intern(&mut class.pool, &mapped_descriptor)?;
            finalized_utf8.insert(index);
            field.descriptor_index = index;
            stats.changed = true;
        }
    }
    for method in &mut class.methods {
        let name = class.pool.utf8(method.name_index).unwrap_or("").to_string();
        let descriptor = class
            .pool
            .utf8(method.descriptor_index)
            .unwrap_or("")
            .to_string();
        let target = mappings.map_method(&this_name, &name, &descriptor);
        let mapped_descriptor = mappings
            .map_descriptor(&descriptor)
            .map_err(|e| RemapError::Mapping(e.to_string()))?;
        if let Some(target) = target.filter(|t| t != &name) {
            method.name_index = intern(&mut class.pool, &target)?;
            stats.methods_renamed += 1;
            stats.changed = true;
        }
        if mapped_descriptor != descriptor {
            let index = intern(&mut class.pool, &mapped_descriptor)?;
            finalized_utf8.insert(index);
            method.descriptor_index = index;
            stats.changed = true;
        }
    }

    // 3. Attributes the model keeps raw. Signature, EnclosingMethod, Record,
    //    and the debug tables inside Code.
    let mut attribute_changed = false;
    for attribute in &mut class.attributes {
        let name = class
            .pool
            .utf8(attribute.name_index)
            .unwrap_or("")
            .to_string();
        match name.as_str() {
            "Signature" => {
                if patch_utf8_body(&mut class.pool, &mut attribute.body, &mut finalized_utf8, mappings)? {
                    attribute_changed = true;
                }
            }
            "EnclosingMethod" => {
                if patch_enclosing_method(
                    &mut class.pool,
                    &mut attribute.body,
                    mappings,
                    &mut nat_cache,
                    &mut finalized_nats,
                    &mut finalized_utf8,
                )? {
                    attribute_changed = true;
                }
            }
            "Record" => {
                if patch_record(
                    &mut class.pool,
                    &mut attribute.body,
                    &this_name,
                    mappings,
                    &mut finalized_utf8,
                )? {
                    attribute_changed = true;
                }
            }
            _ => {}
        }
    }
    for field in &mut class.fields {
        for attribute in &mut field.attributes {
            if class.pool.utf8(attribute.name_index) == Some("Signature")
                && patch_utf8_body(
                    &mut class.pool,
                    &mut attribute.body,
                    &mut finalized_utf8,
                    mappings,
                )?
            {
                attribute_changed = true;
            }
        }
    }
    for method in &mut class.methods {
        for attribute in &mut method.attributes {
            let name = class
                .pool
                .utf8(attribute.name_index)
                .unwrap_or("")
                .to_string();
            match name.as_str() {
                "Signature" => {
                    if patch_utf8_body(
                        &mut class.pool,
                        &mut attribute.body,
                        &mut finalized_utf8,
                        mappings,
                    )? {
                        attribute_changed = true;
                    }
                }
                "Code" => {
                    if patch_code(
                        &mut class.pool,
                        &mut attribute.body,
                        &mut finalized_utf8,
                        mappings,
                    )? {
                        attribute_changed = true;
                    }
                }
                _ => {}
            }
        }
    }
    stats.changed |= attribute_changed;

    // 4. Remaining NameAndType descriptors (indy rows, untouched refs, ...).
    let pool_len = class.pool.len();
    for index in 1..pool_len {
        if finalized_nats.contains(&(index as u16)) {
            continue;
        }
        let Some(CpEntry::NameAndType(name, descriptor)) = class.pool.get(index as u16).cloned()
        else {
            continue;
        };
        let Some(text) = class.pool.utf8(descriptor) else {
            continue;
        };
        let text = text.to_string();
        let mapped = mappings
            .map_descriptor(&text)
            .map_err(|e| RemapError::Mapping(e.to_string()))?;
        if mapped != text {
            let new_descriptor = intern(&mut class.pool, &mapped)?;
            finalized_utf8.insert(new_descriptor);
            if let Some(slot) = class.pool.slots_mut().get_mut(index) {
                *slot = Some(CpEntry::NameAndType(name, new_descriptor));
            }
            stats.changed = true;
        }
    }

    // 5. MethodType descriptors.
    let pool_len = class.pool.len();
    for index in 1..pool_len {
        let Some(CpEntry::MethodType(descriptor)) = class.pool.get(index as u16).cloned() else {
            continue;
        };
        let Some(text) = class.pool.utf8(descriptor) else {
            continue;
        };
        let text = text.to_string();
        let mapped = mappings
            .map_descriptor(&text)
            .map_err(|e| RemapError::Mapping(e.to_string()))?;
        if mapped != text {
            let new_descriptor = intern(&mut class.pool, &mapped)?;
            finalized_utf8.insert(new_descriptor);
            if let Some(slot) = class.pool.slots_mut().get_mut(index) {
                *slot = Some(CpEntry::MethodType(new_descriptor));
            }
            stats.changed = true;
        }
    }

    // 6. Class entries, including array class names.
    let pool_len = class.pool.len();
    for index in 1..pool_len {
        let Some(CpEntry::Class(name_index)) = class.pool.get(index as u16).cloned() else {
            continue;
        };
        let Some(name) = class.pool.utf8(name_index) else {
            continue;
        };
        let name = name.to_string();
        let mapped = mappings.map_class(&name);
        if mapped != name {
            let new_name = intern(&mut class.pool, &mapped)?;
            if let Some(slot) = class.pool.slots_mut().get_mut(index) {
                *slot = Some(CpEntry::Class(new_name));
            }
            stats.changed = true;
        }
    }

    // 7. Orphan descriptor-shaped UTF-8 (annotation type descriptors and the
    //    like). String constants are data and are never rewritten.
    let mut string_refs: HashSet<u16> = HashSet::new();
    for slot in class.pool.slots() {
        if let Some(CpEntry::String(index)) = slot {
            string_refs.insert(*index);
        }
    }
    let pool_len = class.pool.len();
    for index in 1..pool_len {
        if string_refs.contains(&(index as u16)) || finalized_utf8.contains(&(index as u16)) {
            continue;
        }
        let Some(CpEntry::Utf8(text)) = class.pool.get(index as u16) else {
            continue;
        };
        if !descriptor_like(text) {
            continue;
        }
        let text = text.clone();
        let mapped = mappings
            .map_descriptor(&text)
            .map_err(|e| RemapError::Mapping(e.to_string()))?;
        if mapped != text {
            if let Some(slot) = class.pool.slots_mut().get_mut(index) {
                *slot = Some(CpEntry::Utf8(mapped));
            }
            stats.changed = true;
        }
    }

    Ok(stats)
}

fn descriptor_like(text: &str) -> bool {
    text.starts_with('(')
        || text.starts_with('[')
        || (text.starts_with('L') && text.ends_with(';'))
        || (text.starts_with('<') && text.contains('L'))
}

fn be_u16(body: &[u8], at: usize) -> RemapResult<u16> {
    body.get(at..at + 2)
        .map(|b| u16::from_be_bytes([b[0], b[1]]))
        .ok_or_else(|| RemapError::Class(format!("attribute body truncated at {at}")))
}

fn be_u32(body: &[u8], at: usize) -> RemapResult<u32> {
    body.get(at..at + 4)
        .map(|b| u32::from_be_bytes([b[0], b[1], b[2], b[3]]))
        .ok_or_else(|| RemapError::Class(format!("attribute body truncated at {at}")))
}

fn put_u16(body: &mut [u8], at: usize, value: u16) -> RemapResult<()> {
    body.get_mut(at..at + 2)
        .map(|b| b.copy_from_slice(&value.to_be_bytes()))
        .ok_or_else(|| RemapError::Class(format!("attribute body truncated at {at}")))
}

/// Patches a `Signature`-style attribute body: one u2 index to a UTF-8 entry.
fn patch_utf8_body(
    pool: &mut ConstantPool,
    body: &mut [u8],
    finalized: &mut HashSet<u16>,
    mappings: &Mappings,
) -> RemapResult<bool> {
    if body.len() != 2 {
        return Ok(false);
    }
    let index = be_u16(body, 0)?;
    let Some(text) = pool.utf8(index).map(str::to_string) else {
        return Ok(false);
    };
    let mapped = mappings
        .map_descriptor(&text)
        .map_err(|e| RemapError::Mapping(e.to_string()))?;
    if mapped == text {
        return Ok(false);
    }
    let new_index = intern(pool, &mapped)?;
    finalized.insert(new_index);
    put_u16(body, 0, new_index)?;
    Ok(true)
}

fn patch_enclosing_method(
    pool: &mut ConstantPool,
    body: &mut [u8],
    mappings: &Mappings,
    nat_cache: &mut HashMap<(u16, u16), u16>,
    finalized_nats: &mut HashSet<u16>,
    finalized_utf8: &mut HashSet<u16>,
) -> RemapResult<bool> {
    if body.len() != 4 {
        return Ok(false);
    }
    let class_index = be_u16(body, 0)?;
    let method_index = be_u16(body, 2)?;
    if method_index == 0 {
        return Ok(false);
    }
    let Some(owner) = pool.class_name(class_index).map(str::to_string) else {
        return Ok(false);
    };
    let Some((name, descriptor)) = pool
        .name_and_type(method_index)
        .map(|(n, d)| (n.to_string(), d.to_string()))
    else {
        return Ok(false);
    };
    let Some(target) = mappings.map_method(&owner, &name, &descriptor) else {
        return Ok(false);
    };
    if target == name {
        return Ok(false);
    }
    let mapped_descriptor = mappings
        .map_descriptor(&descriptor)
        .map_err(|e| RemapError::Mapping(e.to_string()))?;
    let name_index = intern(pool, &target)?;
    let descriptor_index = intern(pool, &mapped_descriptor)?;
    finalized_utf8.insert(descriptor_index);
    let new_nat = nat_index(pool, nat_cache, name_index, descriptor_index)?;
    finalized_nats.insert(new_nat);
    put_u16(body, 2, new_nat)?;
    Ok(true)
}

/// Walks a `Record` attribute: component names are field names, component
/// descriptors are JVM descriptors. Nested component attributes are left as
/// they are (their class refs still travel through the constant pool).
fn patch_record(
    pool: &mut ConstantPool,
    body: &mut [u8],
    owner: &str,
    mappings: &Mappings,
    finalized_utf8: &mut HashSet<u16>,
) -> RemapResult<bool> {
    if body.len() < 2 {
        return Ok(false);
    }
    let count = be_u16(body, 0)? as usize;
    if count
        .checked_mul(8)
        .map_or(true, |need| need > body.len().saturating_sub(2))
    {
        return Err(RemapError::Class(
            "Record component count does not fit its body".into(),
        ));
    }
    let mut at = 2usize;
    let mut changed = false;
    for _ in 0..count {
        let name_index = be_u16(body, at)?;
        let descriptor_index = be_u16(body, at + 2)?;
        let attributes_count = be_u16(body, at + 4)? as usize;
        let name = pool.utf8(name_index).map(str::to_string);
        let descriptor = pool.utf8(descriptor_index).map(str::to_string);
        if let (Some(name), Some(descriptor)) = (name, descriptor) {
            if let Some(target) = mappings.map_field(owner, &name, &descriptor) {
                if target != name {
                    let index = intern(pool, &target)?;
                    put_u16(body, at, index)?;
                    changed = true;
                }
            }
            let mapped = mappings
                .map_descriptor(&descriptor)
                .map_err(|e| RemapError::Mapping(e.to_string()))?;
            if mapped != descriptor {
                let index = intern(pool, &mapped)?;
                finalized_utf8.insert(index);
                put_u16(body, at + 2, index)?;
                changed = true;
            }
        }
        at += 6;
        for _ in 0..attributes_count {
            let _name = be_u16(body, at)?;
            let len = be_u32(body, at + 2)? as usize;
            at = at
                .checked_add(6)
                .and_then(|v| v.checked_add(len))
                .ok_or_else(|| RemapError::Class("Record attribute overflows".into()))?;
            if at > body.len() {
                return Err(RemapError::Class("Record attribute is truncated".into()));
            }
        }
    }
    Ok(changed)
}

/// Walks a `Code` attribute and patches `LocalVariableTable` descriptors and
/// `LocalVariableTypeTable` signatures. Bytecode and exception tables are
/// opaque and untouched.
fn patch_code(
    pool: &mut ConstantPool,
    body: &mut [u8],
    finalized_utf8: &mut HashSet<u16>,
    mappings: &Mappings,
) -> RemapResult<bool> {
    if body.len() < 8 {
        return Ok(false);
    }
    let code_length = be_u32(body, 4)? as usize;
    let mut at = 8usize
        .checked_add(code_length)
        .ok_or_else(|| RemapError::Class("Code length overflows".into()))?;
    let exception_count = be_u16(body, at)? as usize;
    at = at
        .checked_add(2)
        .and_then(|v| v.checked_add(exception_count.checked_mul(8)?))
        .ok_or_else(|| RemapError::Class("Code exception table overflows".into()))?;
    if at + 2 > body.len() {
        return Err(RemapError::Class("Code attribute is truncated".into()));
    }
    let attributes_count = be_u16(body, at)? as usize;
    at += 2;
    let mut changed = false;
    for _ in 0..attributes_count {
        let name_index = be_u16(body, at)?;
        let len = be_u32(body, at + 2)? as usize;
        let start = at + 6;
        let end = start
            .checked_add(len)
            .ok_or_else(|| RemapError::Class("Code attribute overflows".into()))?;
        if end > body.len() {
            return Err(RemapError::Class("Code attribute is truncated".into()));
        }
        let name = pool.utf8(name_index).unwrap_or("").to_string();
        let target = match name.as_str() {
            "LocalVariableTable" => Some(6usize),
            "LocalVariableTypeTable" => Some(6usize),
            _ => None,
        };
        if let Some(entry_offset) = target {
            if len >= 2 {
                let count = be_u16(body, start)? as usize;
                let mut entry = start + 2;
                for _ in 0..count {
                    if entry + 10 > end {
                        return Err(RemapError::Class(
                            "local variable table is truncated".into(),
                        ));
                    }
                    let index = be_u16(body, entry + entry_offset)?;
                    if let Some(text) = pool.utf8(index).map(str::to_string) {
                        let mapped = mappings
                            .map_descriptor(&text)
                            .map_err(|e| RemapError::Mapping(e.to_string()))?;
                        if mapped != text {
                            let new_index = intern(pool, &mapped)?;
                            finalized_utf8.insert(new_index);
                            put_u16(body, entry + entry_offset, new_index)?;
                            changed = true;
                        }
                    }
                    entry += 10;
                }
            }
        }
        at = end;
    }
    Ok(changed)
}

// ------------------------------------------------------------------ archives

/// Remaps a jar into a new jar. Signature files are dropped (the content they
/// sign changes), class entries are renamed to their mapped names, and every
/// other entry is copied. When two classes map to one name the first entry
/// wins and the collision is counted; a non-class member with conflicting
/// bytes is an error, never a silent overwrite.
pub fn remap_jar(input: &Path, mappings: &Mappings, output: &Path) -> RemapResult<RemapReport> {
    let mut archive = ZipArchive::open(input)?;
    let entries = archive.entries().to_vec();
    let mut writer = ZipWriter::new();
    let mut report = RemapReport::default();
    // Output name -> CRC of its bytes. Keeping a hash instead of the payload
    // means a large jar is not held in memory twice.
    let mut seen: HashMap<String, u32> = HashMap::new();

    for (index, entry) in entries.iter().enumerate() {
        report.entries_read += 1;
        let name = entry.name.clone();
        if is_signature_file(&name) {
            report.entries_skipped += 1;
            continue;
        }
        let data = archive.read_index(index)?;
        let (out_name, out_data, class_entry) = if entry.is_class()
            && !name.ends_with("module-info.class")
        {
            let class = ClassFile::parse(&data).map_err(|e| {
                RemapError::Class(format!("{name}: {e}"))
            })?;
            let owner = class
                .pool
                .class_name(class.this_class)
                .ok_or_else(|| RemapError::Class(format!("{name}: this_class is unresolved")))?
                .to_string();
            let mapped_owner = mappings.map_class(&owner);
            let (bytes, stats) = remap_class_bytes(&data, mappings)?;
            report.classes_remapped += 1;
            report.fields_renamed += stats.fields_renamed;
            report.methods_renamed += stats.methods_renamed;
            if stats.changed {
                if mapped_owner != owner {
                    report.classes_renamed += 1;
                }
            } else {
                report.classes_unchanged += 1;
            }
            (class_entry_name(&name, &mapped_owner), bytes, true)
        } else {
            (name.clone(), data, false)
        };

        let digest = crc32fast::hash(&out_data);
        if let Some(previous) = seen.get(&out_name) {
            if class_entry {
                // Two classes with one mapped name: keep the first, report it.
                report.collisions += 1;
                continue;
            }
            if *previous != digest {
                return Err(RemapError::Collision(format!(
                    "{out_name} is produced by more than one input entry"
                )));
            }
            report.entries_skipped += 1;
            continue;
        }
        seen.insert(out_name.clone(), digest);
        writer.add(&out_name, &out_data)?;
        report.entries_written += 1;
    }

    writer.write_to(output)?;
    Ok(report)
}

/// Remaps a directory tree into another directory. Class files are renamed by
/// their mapped class name; everything else is copied at the same relative path.
pub fn remap_directory(
    input: &Path,
    mappings: &Mappings,
    output: &Path,
) -> RemapResult<RemapReport> {
    let mut files = Vec::new();
    collect_files(input, input, 0, &mut files)?;
    files.sort();
    let mut report = RemapReport::default();
    let mut seen: HashMap<PathBuf, u32> = HashMap::new();
    fs::create_dir_all(output)?;

    for (path, relative) in files {
        report.entries_read += 1;
        let data = fs::read(&path)?;
        let (out_relative, out_data, class_entry) = if relative
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e == "class")
            .unwrap_or(false)
        {
            let class = ClassFile::parse(&data)
                .map_err(|e| RemapError::Class(format!("{}: {e}", relative.display())))?;
            let owner = class
                .pool
                .class_name(class.this_class)
                .ok_or_else(|| {
                    RemapError::Class(format!("{}: this_class is unresolved", relative.display()))
                })?
                .to_string();
            let mapped = mappings.map_class(&owner);
            let (bytes, stats) = remap_class_bytes(&data, mappings)?;
            report.classes_remapped += 1;
            report.fields_renamed += stats.fields_renamed;
            report.methods_renamed += stats.methods_renamed;
            if stats.changed && mapped != owner {
                report.classes_renamed += 1;
            } else if !stats.changed {
                report.classes_unchanged += 1;
            }
            (PathBuf::from(format!("{mapped}.class")), bytes, true)
        } else {
            (relative.clone(), data, false)
        };

        let digest = crc32fast::hash(&out_data);
        if let Some(previous) = seen.get(&out_relative) {
            if class_entry {
                report.collisions += 1;
                continue;
            }
            if *previous != digest {
                return Err(RemapError::Collision(format!(
                    "{} is produced by more than one input file",
                    out_relative.display()
                )));
            }
            report.entries_skipped += 1;
            continue;
        }
        seen.insert(out_relative.clone(), digest);
        let destination = output.join(&out_relative);
        if let Some(parent) = destination.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(&destination, &out_data)?;
        report.entries_written += 1;
    }
    Ok(report)
}

fn collect_files(
    root: &Path,
    directory: &Path,
    depth: usize,
    out: &mut Vec<(PathBuf, PathBuf)>,
) -> RemapResult<()> {
    if depth > MAX_DIR_DEPTH {
        return Err(RemapError::Limit(format!(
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
                return Err(RemapError::Limit(format!(
                    "directory has more than {MAX_DIR_ENTRIES} files"
                )));
            }
            let relative = path
                .strip_prefix(root)
                .map_err(|_| RemapError::Limit("walked outside its root".into()))?
                .to_path_buf();
            out.push((path, relative));
        }
    }
    Ok(())
}

fn is_signature_file(name: &str) -> bool {
    name.starts_with("META-INF/")
        && (name.ends_with(".SF") || name.ends_with(".RSA") || name.ends_with(".DSA"))
}

fn class_entry_name(entry_name: &str, mapped_owner: &str) -> String {
    format!("{}{mapped_owner}.class", multi_release_prefix(entry_name))
}

fn multi_release_prefix(name: &str) -> &str {
    if let Some(rest) = name.strip_prefix("META-INF/versions/") {
        if let Some(slash) = rest.find('/') {
            let end = "META-INF/versions/".len() + slash + 1;
            return &name[..end];
        }
    }
    ""
}

// ------------------------------------------------------------------ export

/// Dumps a readable mapping from a jar. With `entry`, that single member is
/// exported: a `.kin` payload is converted, a class is listed. Without it every
/// class in the archive is listed, or, when the archive holds no classes, every
/// `.kin` payload is merged and converted.
pub fn export_jar(
    input: &Path,
    entry: Option<&str>,
    format: MappingFormat,
) -> RemapResult<String> {
    let mut archive = ZipArchive::open(input)?;
    if let Some(entry) = entry {
        let data = archive.read_named(entry)?;
        return if entry.ends_with(".kin") {
            let mappings = Mappings::from_kin_bytes(&data)
                .map_err(|e| RemapError::Mapping(e.to_string()))?;
            mappings
                .render(format)
                .map_err(|e| RemapError::Mapping(e.to_string()))
        } else {
            let class = ClassFile::parse(&data)
                .map_err(|e| RemapError::Class(format!("{entry}: {e}")))?;
            let mut mappings = Mappings::new();
            collect_class_mapping(&class, &mut mappings);
            mappings
                .render(format)
                .map_err(|e| RemapError::Mapping(e.to_string()))
        };
    }

    let entries = archive.entries().to_vec();
    let class_indices: Vec<usize> = entries
        .iter()
        .enumerate()
        .filter(|(_, entry)| entry.is_class())
        .map(|(index, _)| index)
        .collect();
    if !class_indices.is_empty() {
        let mut mappings = Mappings::new();
        for index in class_indices {
            let data = archive.read_index(index)?;
            let class = ClassFile::parse(&data).map_err(|e| {
                RemapError::Class(format!("{}: {e}", entries[index].name))
            })?;
            collect_class_mapping(&class, &mut mappings);
        }
        return mappings
            .render(format)
            .map_err(|e| RemapError::Mapping(e.to_string()));
    }

    let kin_indices: Vec<usize> = entries
        .iter()
        .enumerate()
        .filter(|(_, entry)| entry.name.ends_with(".kin"))
        .map(|(index, _)| index)
        .collect();
    if kin_indices.is_empty() {
        return Err(RemapError::Limit(
            "jar has neither .class nor .kin entries to export".into(),
        ));
    }
    let mut mappings = Mappings::new();
    for index in kin_indices {
        let data = archive.read_index(index)?;
        let parsed = Mappings::from_kin_bytes(&data)
            .map_err(|e| RemapError::Mapping(format!("{}: {e}", entries[index].name)))?;
        mappings.merge(&parsed);
    }
    mappings
        .render(format)
        .map_err(|e| RemapError::Mapping(e.to_string()))
}

fn collect_class_mapping(class: &ClassFile, mappings: &mut Mappings) {
    let owner = class
        .pool
        .class_name(class.this_class)
        .unwrap_or("")
        .to_string();
    if owner.is_empty() {
        return;
    }
    mappings.add_class(&owner, &owner);
    for field in &class.fields {
        mappings.add_field(&owner, &field.name, &field.descriptor, &field.name);
    }
    for method in &class.methods {
        mappings.add_method(&owner, &method.name, &method.descriptor, &method.name);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::classfile::{Field, Method, RawAttribute, ACC_PUBLIC};
    use crate::mappings::{KinClass, KinMember};
    use std::collections::BTreeSet;
    use std::sync::atomic::{AtomicU32, Ordering};

    static COUNTER: AtomicU32 = AtomicU32::new(0);

    fn temp_path(tag: &str, suffix: &str) -> PathBuf {
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        std::env::temp_dir().join(format!(
            "ojbs-remap-{tag}-{}-{n}{suffix}",
            std::process::id()
        ))
    }

    fn intern(pool: &mut ConstantPool, text: &str) -> u16 {
        pool.utf8_index(text).expect("pool")
    }

    fn class_entry(pool: &mut ConstantPool, name: &str) -> u16 {
        let name = intern(pool, name);
        pool.push(CpEntry::Class(name)).expect("pool")
    }

    fn nat_entry(pool: &mut ConstantPool, name: &str, descriptor: &str) -> u16 {
        let name = intern(pool, name);
        let descriptor = intern(pool, descriptor);
        pool.push(CpEntry::NameAndType(name, descriptor))
            .expect("pool")
    }

    /// A minimal but complete class: one field, one method with a Code
    /// attribute, one method ref to `referenced`, and a String constant that
    /// spells the field descriptor (it must survive remapping untouched).
    fn sample_class(
        owner: &str,
        super_name: &str,
        field: (&str, &str),
        method: (&str, &str),
        referenced: (&str, &str, &str),
    ) -> Vec<u8> {
        let mut pool = ConstantPool::default();
        let this_class = class_entry(&mut pool, owner);
        let super_class = class_entry(&mut pool, super_name);
        let field_name = intern(&mut pool, field.0);
        let field_desc = intern(&mut pool, field.1);
        let method_name = intern(&mut pool, method.0);
        let method_desc = intern(&mut pool, method.1);
        let ref_owner = class_entry(&mut pool, referenced.0);
        let ref_nat = nat_entry(&mut pool, referenced.1, referenced.2);
        pool.push(CpEntry::MethodRef(ref_owner, ref_nat))
            .expect("pool");
        // The String constant shares the field descriptor's UTF-8 entry.
        pool.push(CpEntry::String(field_desc)).expect("pool");
        let code_name = intern(&mut pool, "Code");
        let code_body = vec![
            0, 0, // max_stack
            0, 1, // max_locals
            0, 0, 0, 1, // code_length
            0xb1, // return
            0, 0, // exception_table_length
            0, 0, // attributes_count
        ];
        let class = ClassFile {
            minor: 0,
            major: 52,
            access: ACC_PUBLIC,
            name: owner.replace('/', "."),
            super_name: Some(super_name.replace('/', ".")),
            interfaces: Vec::new(),
            fields: vec![Field {
                access: ACC_PUBLIC,
                name: field.0.to_string(),
                descriptor: field.1.to_string(),
                constant: None,
                signature: None,
                name_index: field_name,
                descriptor_index: field_desc,
                attributes: Vec::new(),
            }],
            methods: vec![Method {
                access: ACC_PUBLIC,
                name: method.0.to_string(),
                descriptor: method.1.to_string(),
                code: None,
                exceptions: Vec::new(),
                signature: None,
                annotation_default: false,
                name_index: method_name,
                descriptor_index: method_desc,
                attributes: vec![RawAttribute {
                    name_index: code_name,
                    body: code_body,
                }],
            }],
            pool,
            source_file: None,
            signature: None,
            bootstrap_methods: Vec::new(),
            inner_classes: Vec::new(),
            this_class,
            super_class,
            interface_indices: Vec::new(),
            attributes: Vec::new(),
        };
        emit_classfile(&class).expect("emit")
    }

    fn member(name: &str, descriptor: &str, named: &str) -> KinMember {
        KinMember {
            name: name.to_string(),
            descriptor: descriptor.to_string(),
            named: named.to_string(),
        }
    }

    fn mapping() -> Mappings {
        Mappings::from_kin_classes(&[
            KinClass {
                obf: "a/A".into(),
                named: "net/a/A".into(),
                inner: Vec::new(),
                fields: vec![member("f", "Lb/B;", "ff")],
                methods: vec![member("m", "(Lb/B;)Lb/C;", "mm")],
            },
            KinClass {
                obf: "b/B".into(),
                named: "net/b/B".into(),
                inner: Vec::new(),
                fields: vec![member("g", "I", "gg")],
                methods: vec![member("n", "()V", "nn")],
            },
            KinClass {
                obf: "b/C".into(),
                named: "net/b/C".into(),
                inner: Vec::new(),
                fields: Vec::new(),
                methods: Vec::new(),
            },
        ])
    }

    #[test]
    fn identity_mapping_round_trips_the_exact_bytes() {
        let bytes = sample_class(
            "a/A",
            "java/lang/Object",
            ("f", "Lb/B;"),
            ("m", "(Lb/B;)Lb/C;"),
            ("b/B", "n", "()V"),
        );
        let mappings = Mappings::new();
        let (out, stats) = remap_class_bytes(&bytes, &mappings).expect("remap");
        assert!(!stats.changed);
        assert_eq!(out, bytes);
    }

    #[test]
    fn remapping_updates_class_refs_descriptors_and_member_refs() {
        let bytes = sample_class(
            "a/A",
            "b/B",
            ("f", "Lb/B;"),
            ("m", "(Lb/B;)Lb/C;"),
            ("b/B", "n", "()V"),
        );
        let (out, stats) = remap_class_bytes(&bytes, &mapping()).expect("remap");
        assert!(stats.changed);
        assert_eq!(stats.fields_renamed, 1);
        // The declaration `m` and the ref to `b/B.n` both rename.
        assert_eq!(stats.methods_renamed, 2);

        let class = ClassFile::parse(&out).expect("reparse");
        assert_eq!(class.name, "net.a.A");
        assert_eq!(class.super_name.as_deref(), Some("net.b.B"));
        assert_eq!(class.fields[0].name, "ff");
        assert_eq!(class.fields[0].descriptor, "Lnet/b/B;");
        assert_eq!(class.methods[0].name, "mm");
        assert_eq!(class.methods[0].descriptor, "(Lnet/b/B;)Lnet/b/C;");

        // The method ref now resolves to the remapped owner and name.
        let mut found_ref = None;
        for (index, slot) in class.pool.slots().iter().enumerate() {
            if let Some(CpEntry::MethodRef(..)) = slot {
                found_ref = class.pool.member_ref(index as u16);
            }
        }
        assert_eq!(
            found_ref,
            Some(("net/b/B", "nn", "()V", "method"))
        );

        // The String constant kept its original text.
        let strings: BTreeSet<String> = class
            .pool
            .slots()
            .iter()
            .filter_map(|slot| match slot {
                Some(CpEntry::String(index)) => class.pool.utf8(*index).map(str::to_string),
                _ => None,
            })
            .collect();
        assert_eq!(strings, BTreeSet::from(["Lb/B;".to_string()]));
    }

    #[test]
    fn tiny_mapping_fixture_drives_the_remap() {
        let text = "tiny\t2\t0\tobf\tnamed\n\
                    c\ta/A\tnet/a/A\n\
                    \tm\t(Lb/B;)Lb/C;\tm\tmm\n\
                    c\tb/B\tnet/b/B\n\
                    c\tb/C\tnet/b/C\n";
        let mappings = Mappings::parse_text(text, MappingFormat::TinyV2).expect("tiny");
        let bytes = sample_class(
            "a/A",
            "java/lang/Object",
            ("f", "I"),
            ("m", "(Lb/B;)Lb/C;"),
            ("b/B", "n", "()V"),
        );
        let (out, _) = remap_class_bytes(&bytes, &mappings).expect("remap");
        let class = ClassFile::parse(&out).expect("reparse");
        assert_eq!(class.name, "net.a.A");
        assert_eq!(class.methods[0].name, "mm");
        assert_eq!(class.methods[0].descriptor, "(Lnet/b/B;)Lnet/b/C;");
    }

    #[test]
    fn a_two_class_jar_is_remapped_and_re_read() {
        let a = sample_class(
            "a/A",
            "java/lang/Object",
            ("f", "Lb/B;"),
            ("m", "(Lb/B;)Lb/C;"),
            ("b/B", "n", "()V"),
        );
        let b = sample_class(
            "b/B",
            "java/lang/Object",
            ("g", "I"),
            ("n", "()V"),
            ("java/lang/Object", "toString", "()Ljava/lang/String;"),
        );
        let input = temp_path("in", ".jar");
        let output = temp_path("out", ".jar");
        let mut writer = ZipWriter::new();
        writer.add("a/A.class", &a).expect("add");
        writer.add("b/B.class", &b).expect("add");
        writer.add("resource.txt", b"hello").expect("add");
        writer.add("META-INF/TEST.SF", b"signature").expect("add");
        writer.write_to(&input).expect("write jar");

        let report = remap_jar(&input, &mapping(), &output).expect("remap jar");
        assert_eq!(report.classes_remapped, 2);
        assert_eq!(report.classes_renamed, 2);
        assert_eq!(report.entries_skipped, 1, "the signature file is dropped");

        let mut archive = ZipArchive::open(&output).expect("open output");
        let names: Vec<&str> = archive.entries().iter().map(|e| e.name.as_str()).collect();
        assert!(names.contains(&"net/a/A.class"));
        assert!(names.contains(&"net/b/B.class"));
        assert!(names.contains(&"resource.txt"));
        assert!(!names.contains(&"META-INF/TEST.SF"));

        let index = archive.find("net/a/A.class").expect("A present");
        let data = archive.read_index(index).expect("read A");
        let class = ClassFile::parse(&data).expect("parse A");
        assert_eq!(class.name, "net.a.A");
        assert_eq!(class.fields[0].descriptor, "Lnet/b/B;");
        assert_eq!(class.methods[0].descriptor, "(Lnet/b/B;)Lnet/b/C;");
        let mut refs = Vec::new();
        for (i, slot) in class.pool.slots().iter().enumerate() {
            if let Some(CpEntry::MethodRef(..)) = slot {
                refs.push(class.pool.member_ref(i as u16));
            }
        }
        assert_eq!(refs, vec![Some(("net/b/B", "nn", "()V", "method"))]);

        let index = archive.find("net/b/B.class").expect("B present");
        let data = archive.read_index(index).expect("read B");
        let class = ClassFile::parse(&data).expect("parse B");
        assert_eq!(class.name, "net.b.B");
        assert_eq!(class.fields[0].name, "gg");
        assert_eq!(class.methods[0].name, "nn");

        let _ = fs::remove_file(&input);
        let _ = fs::remove_file(&output);
    }

    #[test]
    fn clashing_class_targets_keep_the_first_entry() {
        let a = sample_class(
            "a/A",
            "java/lang/Object",
            ("f", "I"),
            ("m", "()V"),
            ("java/lang/Object", "toString", "()Ljava/lang/String;"),
        );
        let c = sample_class(
            "c/C",
            "java/lang/Object",
            ("h", "I"),
            ("k", "()V"),
            ("java/lang/Object", "toString", "()Ljava/lang/String;"),
        );
        let input = temp_path("clash-in", ".jar");
        let output = temp_path("clash-out", ".jar");
        let mut writer = ZipWriter::new();
        writer.add("a/A.class", &a).expect("add");
        writer.add("c/C.class", &c).expect("add");
        writer.write_to(&input).expect("write");

        // Both classes map to the same target.
        let mappings = Mappings::from_kin_classes(&[
            KinClass {
                obf: "a/A".into(),
                named: "same/Target".into(),
                inner: Vec::new(),
                fields: Vec::new(),
                methods: Vec::new(),
            },
            KinClass {
                obf: "c/C".into(),
                named: "same/Target".into(),
                inner: Vec::new(),
                fields: Vec::new(),
                methods: Vec::new(),
            },
        ]);
        let report = remap_jar(&input, &mappings, &output).expect("remap");
        assert_eq!(report.collisions, 1);
        let archive = ZipArchive::open(&output).expect("open");
        let targets = archive
            .entries()
            .iter()
            .filter(|entry| entry.name == "same/Target.class")
            .count();
        assert_eq!(targets, 1, "the first class keeps the target name");

        let _ = fs::remove_file(&input);
        let _ = fs::remove_file(&output);
    }

    #[test]
    fn export_lists_classes_with_their_members() {
        let a = sample_class(
            "a/A",
            "java/lang/Object",
            ("f", "Lb/B;"),
            ("m", "(Lb/B;)Lb/C;"),
            ("b/B", "n", "()V"),
        );
        let input = temp_path("export", ".jar");
        let mut writer = ZipWriter::new();
        writer.add("a/A.class", &a).expect("add");
        writer.write_to(&input).expect("write");

        let tsrg = export_jar(&input, None, MappingFormat::Tsrg).expect("export");
        assert!(tsrg.contains("a/A a/A\n"));
        assert!(tsrg.contains("\tf f\n"));
        assert!(tsrg.contains("\tm (Lb/B;)Lb/C; m\n"));

        let tiny = export_jar(&input, None, MappingFormat::TinyV2).expect("export tiny");
        assert!(tiny.starts_with("tiny\t2\t0\tobf\tnamed\n"));
        assert!(tiny.contains("\tm\t(Lb/B;)Lb/C;\tm\tm\n"));

        let srg = export_jar(&input, None, MappingFormat::Srg).expect("export srg");
        assert!(srg.contains("CL: a/A a/A\n"));
        assert!(srg.contains("MD: a/A/m (Lb/B;)Lb/C; a/A/m (Lb/B;)Lb/C;\n"));

        let _ = fs::remove_file(&input);
    }

    #[test]
    fn directory_remap_renames_class_paths_and_copies_resources() {
        let dir = temp_path("dir-in", "");
        let out = temp_path("dir-out", "");
        fs::create_dir_all(dir.join("a")).expect("mkdir");
        let bytes = sample_class(
            "a/A",
            "java/lang/Object",
            ("f", "I"),
            ("m", "()V"),
            ("java/lang/Object", "toString", "()Ljava/lang/String;"),
        );
        fs::write(dir.join("a/A.class"), bytes).expect("write");
        fs::write(dir.join("notes.txt"), b"keep").expect("write");

        let report = remap_directory(&dir, &mapping(), &out).expect("remap dir");
        assert_eq!(report.classes_remapped, 1);
        assert!(out.join("net/a/A.class").exists());
        assert_eq!(fs::read(out.join("notes.txt")).expect("read"), b"keep");
        assert!(!out.join("a/A.class").exists());

        let _ = fs::remove_dir_all(&dir);
        let _ = fs::remove_dir_all(&out);
    }
}
