//! Byte-exact JVM class-file emitter.
//!
//! The inverse of [`crate::classfile::ClassFile::parse`]: it writes magic, version,
//! the constant pool (in slot order, `Long`/`Double` reserving their second slot),
//! access flags, class references, interfaces, fields, methods and every attribute
//! as a length-prefixed body. Attributes the parser decodes are written from the raw
//! bodies the model keeps, so `StackMapTable`, `BootstrapMethods`, annotations and
//! anything unknown survive byte for byte.
//!
//! With an unmodified model the output is the input: `emit(parse(bytes)) == bytes`.
//! A transformer edits the model (pool entries, member indices, attribute bodies)
//! and re-emits; every index is range-checked against the pool before it is written.
//!
//! The attribute bodies are authoritative. The decoded views next to them
//! (`Method::code`, `ClassFile::source_file`, ...) are for reading, not for output:
//! to change a `Code` attribute, rebuild its body and install it with
//! [`set_attribute`] on the method's attribute list.

use std::fmt;

use crate::classfile::{
    ClassFile, ConstantPool, CpEntry, Field, Method, RawAttribute, MAX_CONSTANT_POOL_ENTRIES,
};

/// Anything that makes a model unrepresentable as a class file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EmitError {
    /// A constant-pool index in the model is out of range, points at an empty slot,
    /// or points at the wrong tag.
    BadIndex {
        index: u16,
        what: &'static str,
        reason: String,
    },
    /// The pool has no entries at all (index 0 is always present in a parsed pool,
    /// so this only happens to a hand-built one).
    EmptyPool,
    /// More pool slots than `constant_pool_count` can express.
    PoolTooLarge(usize),
    /// A `Long`/`Double` entry whose reserved second slot is missing.
    MissingWideSlot(usize),
}

impl fmt::Display for EmitError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            EmitError::BadIndex {
                index,
                what,
                reason,
            } => write!(f, "{what} index {index}: {reason}"),
            EmitError::EmptyPool => write!(f, "constant pool is empty"),
            EmitError::PoolTooLarge(slots) => write!(
                f,
                "constant pool has {slots} slots, limit is {MAX_CONSTANT_POOL_ENTRIES}"
            ),
            EmitError::MissingWideSlot(index) => write!(
                f,
                "Long/Double at pool index {index} has no reserved second slot"
            ),
        }
    }
}

impl std::error::Error for EmitError {}

type EmitResult<T> = std::result::Result<T, EmitError>;

/// Serializes a parsed class back to class-file bytes.
pub fn emit_classfile(class: &ClassFile) -> EmitResult<Vec<u8>> {
    let mut out = Vec::new();
    u32w(&mut out, 0xCAFE_BABE);
    u16w(&mut out, class.minor);
    u16w(&mut out, class.major);
    write_pool(&mut out, &class.pool)?;

    u16w(&mut out, class.access);
    check_class_ref(&class.pool, class.this_class, "this_class")?;
    u16w(&mut out, class.this_class);
    if class.super_class != 0 {
        check_class_ref(&class.pool, class.super_class, "super_class")?;
    }
    u16w(&mut out, class.super_class);

    let count = u16::try_from(class.interface_indices.len()).map_err(|_| {
        EmitError::BadIndex {
            index: u16::MAX,
            what: "interfaces",
            reason: format!("{} interfaces do not fit in u16", class.interface_indices.len()),
        }
    })?;
    u16w(&mut out, count);
    for index in &class.interface_indices {
        check_class_ref(&class.pool, *index, "interface")?;
        u16w(&mut out, *index);
    }

    write_members(&mut out, &class.pool, &class.fields, field_bytes)?;
    write_members(&mut out, &class.pool, &class.methods, method_bytes)?;
    write_attributes(&mut out, &class.pool, &class.attributes)?;
    Ok(out)
}

/// Re-emits one class with a replacement pool, keeping every member and attribute
/// as-is. The transformer's main entry point: mutate a clone of the pool first.
pub fn emit_classfile_with_pool(class: &ClassFile, pool: &ConstantPool) -> EmitResult<Vec<u8>> {
    let mut copy = class.clone();
    copy.pool = pool.clone();
    emit_classfile(&copy)
}

// ---------------------------------------------------------------- attribute editing

/// Resolves an attribute's name through the pool, when the name index is Utf8.
pub fn attribute_name<'a>(pool: &'a ConstantPool, attribute: &RawAttribute) -> Option<&'a str> {
    pool.utf8(attribute.name_index)
}

/// Replaces the body of the first attribute called `name`, keeping its position and
/// name index, or appends a new attribute when none exists. The name is added to the
/// pool if it is not there yet. Returns the attribute's name index, or `None` when the
/// pool is full.
pub fn set_attribute(
    pool: &mut ConstantPool,
    attributes: &mut Vec<RawAttribute>,
    name: &str,
    body: Vec<u8>,
) -> Option<u16> {
    if let Some(existing) = attributes
        .iter_mut()
        .find(|attribute| attribute_name(pool, attribute) == Some(name))
    {
        existing.body = body;
        return Some(existing.name_index);
    }
    let name_index = pool.utf8_index(name)?;
    attributes.push(RawAttribute { name_index, body });
    Some(name_index)
}

/// Removes every attribute called `name` and returns how many were dropped.
pub fn remove_attribute(
    pool: &ConstantPool,
    attributes: &mut Vec<RawAttribute>,
    name: &str,
) -> usize {
    let before = attributes.len();
    attributes.retain(|attribute| attribute_name(pool, attribute) != Some(name));
    before - attributes.len()
}

// ---------------------------------------------------------------- primitives

fn u8w(out: &mut Vec<u8>, value: u8) {
    out.push(value);
}

fn u16w(out: &mut Vec<u8>, value: u16) {
    out.extend_from_slice(&value.to_be_bytes());
}

fn u32w(out: &mut Vec<u8>, value: u32) {
    out.extend_from_slice(&value.to_be_bytes());
}

fn u64w(out: &mut Vec<u8>, value: u64) {
    out.extend_from_slice(&value.to_be_bytes());
}

// ---------------------------------------------------------------- constant pool

fn write_pool(out: &mut Vec<u8>, pool: &ConstantPool) -> EmitResult<()> {
    let slots = pool.slots();
    if slots.is_empty() {
        return Err(EmitError::EmptyPool);
    }
    if slots.len() > MAX_CONSTANT_POOL_ENTRIES {
        return Err(EmitError::PoolTooLarge(slots.len()));
    }
    u16w(out, slots.len() as u16);
    let mut index = 1usize;
    while index < slots.len() {
        let entry = match &slots[index] {
            Some(entry) => entry,
            None => {
                // A hole is only legal as the reserved half of the wide entry before it.
                match index.checked_sub(1).and_then(|prev| slots.get(prev)) {
                    Some(Some(CpEntry::Long(_) | CpEntry::Double(_))) => {
                        index += 1;
                        continue;
                    }
                    _ => {
                        return Err(EmitError::BadIndex {
                            index: index as u16,
                            what: "constant pool",
                            reason: "empty slot is not the second half of a Long/Double".into(),
                        })
                    }
                }
            }
        };
        write_pool_entry(out, index, entry, slots)?;
        index += if matches!(entry, CpEntry::Long(_) | CpEntry::Double(_)) {
            2
        } else {
            1
        };
    }
    Ok(())
}

fn write_pool_entry(
    out: &mut Vec<u8>,
    index: usize,
    entry: &CpEntry,
    slots: &[Option<CpEntry>],
) -> EmitResult<()> {
    match entry {
        CpEntry::Utf8(text) => {
            u8w(out, 1);
            let bytes = encode_modified_utf8(text);
            let length = u16::try_from(bytes.len()).map_err(|_| EmitError::BadIndex {
                index: index as u16,
                what: "Utf8",
                reason: format!("{} encoded bytes do not fit in u16", bytes.len()),
            })?;
            u16w(out, length);
            out.extend_from_slice(&bytes);
        }
        CpEntry::Integer(value) => {
            u8w(out, 3);
            u32w(out, *value as u32);
        }
        CpEntry::Float(value) => {
            u8w(out, 4);
            u32w(out, value.to_bits());
        }
        CpEntry::Long(value) => {
            u8w(out, 5);
            u64w(out, *value as u64);
            ensure_wide_slot(slots, index)?;
        }
        CpEntry::Double(value) => {
            u8w(out, 6);
            u64w(out, value.to_bits());
            ensure_wide_slot(slots, index)?;
        }
        CpEntry::Class(name) => {
            check_utf8(slots, *name, "Class")?;
            u8w(out, 7);
            u16w(out, *name);
        }
        CpEntry::String(value) => {
            check_utf8(slots, *value, "String")?;
            u8w(out, 8);
            u16w(out, *value);
        }
        CpEntry::FieldRef(class, nat) => {
            check_tag(slots, *class, "Fieldref class", is_class)?;
            check_tag(slots, *nat, "Fieldref name_and_type", is_name_and_type)?;
            u8w(out, 9);
            u16w(out, *class);
            u16w(out, *nat);
        }
        CpEntry::MethodRef(class, nat) => {
            check_tag(slots, *class, "Methodref class", is_class)?;
            check_tag(slots, *nat, "Methodref name_and_type", is_name_and_type)?;
            u8w(out, 10);
            u16w(out, *class);
            u16w(out, *nat);
        }
        CpEntry::InterfaceMethodRef(class, nat) => {
            check_tag(slots, *class, "InterfaceMethodref class", is_class)?;
            check_tag(slots, *nat, "InterfaceMethodref name_and_type", is_name_and_type)?;
            u8w(out, 11);
            u16w(out, *class);
            u16w(out, *nat);
        }
        CpEntry::NameAndType(name, descriptor) => {
            check_utf8(slots, *name, "NameAndType name")?;
            check_utf8(slots, *descriptor, "NameAndType descriptor")?;
            u8w(out, 12);
            u16w(out, *name);
            u16w(out, *descriptor);
        }
        CpEntry::MethodHandle(kind, target) => {
            check_slot(slots, *target, "MethodHandle reference")?;
            u8w(out, 15);
            u8w(out, *kind);
            u16w(out, *target);
        }
        CpEntry::MethodType(descriptor) => {
            check_utf8(slots, *descriptor, "MethodType")?;
            u8w(out, 16);
            u16w(out, *descriptor);
        }
        CpEntry::Dynamic(bootstrap, nat) => {
            check_tag(slots, *nat, "Dynamic name_and_type", is_name_and_type)?;
            u8w(out, 17);
            u16w(out, *bootstrap);
            u16w(out, *nat);
        }
        CpEntry::InvokeDynamic(bootstrap, nat) => {
            check_tag(slots, *nat, "InvokeDynamic name_and_type", is_name_and_type)?;
            u8w(out, 18);
            u16w(out, *bootstrap);
            u16w(out, *nat);
        }
        CpEntry::Module(name) => {
            check_utf8(slots, *name, "Module")?;
            u8w(out, 19);
            u16w(out, *name);
        }
        CpEntry::Package(name) => {
            check_utf8(slots, *name, "Package")?;
            u8w(out, 20);
            u16w(out, *name);
        }
    }
    Ok(())
}

fn ensure_wide_slot(slots: &[Option<CpEntry>], index: usize) -> EmitResult<()> {
    match slots.get(index + 1) {
        Some(None) => Ok(()),
        _ => Err(EmitError::MissingWideSlot(index)),
    }
}

// ---------------------------------------------------------------- members

fn write_members<T>(
    out: &mut Vec<u8>,
    pool: &ConstantPool,
    members: &[T],
    body: fn(&mut Vec<u8>, &ConstantPool, &T) -> EmitResult<()>,
) -> EmitResult<()> {
    let count = u16::try_from(members.len()).map_err(|_| EmitError::BadIndex {
        index: u16::MAX,
        what: "member",
        reason: format!("{} members do not fit in u16", members.len()),
    })?;
    u16w(out, count);
    for member in members {
        body(out, pool, member)?;
    }
    Ok(())
}

fn field_bytes(out: &mut Vec<u8>, pool: &ConstantPool, field: &Field) -> EmitResult<()> {
    u16w(out, field.access);
    check_utf8(pool.slots(), field.name_index, "field name")?;
    u16w(out, field.name_index);
    check_utf8(pool.slots(), field.descriptor_index, "field descriptor")?;
    u16w(out, field.descriptor_index);
    write_attributes(out, pool, &field.attributes)
}

fn method_bytes(out: &mut Vec<u8>, pool: &ConstantPool, method: &Method) -> EmitResult<()> {
    u16w(out, method.access);
    check_utf8(pool.slots(), method.name_index, "method name")?;
    u16w(out, method.name_index);
    check_utf8(pool.slots(), method.descriptor_index, "method descriptor")?;
    u16w(out, method.descriptor_index);
    write_attributes(out, pool, &method.attributes)
}

// ---------------------------------------------------------------- attributes

fn write_attributes(
    out: &mut Vec<u8>,
    pool: &ConstantPool,
    attributes: &[RawAttribute],
) -> EmitResult<()> {
    let count = u16::try_from(attributes.len()).map_err(|_| EmitError::BadIndex {
        index: u16::MAX,
        what: "attribute",
        reason: format!("{} attributes do not fit in u16", attributes.len()),
    })?;
    u16w(out, count);
    for attribute in attributes {
        check_utf8(pool.slots(), attribute.name_index, "attribute name")?;
        u16w(out, attribute.name_index);
        let length = u32::try_from(attribute.body.len()).map_err(|_| EmitError::BadIndex {
            index: attribute.name_index,
            what: "attribute",
            reason: format!("body of {} bytes does not fit in u32", attribute.body.len()),
        })?;
        u32w(out, length);
        out.extend_from_slice(&attribute.body);
    }
    Ok(())
}

// ---------------------------------------------------------------- index checks

fn check_slot(slots: &[Option<CpEntry>], index: u16, what: &'static str) -> EmitResult<()> {
    match slots.get(index as usize) {
        Some(Some(_)) => Ok(()),
        Some(None) => Err(EmitError::BadIndex {
            index,
            what,
            reason: "points at an empty slot".into(),
        }),
        None => Err(EmitError::BadIndex {
            index,
            what,
            reason: format!("out of range (pool has {} slots)", slots.len()),
        }),
    }
}

fn check_tag(
    slots: &[Option<CpEntry>],
    index: u16,
    what: &'static str,
    accepts: fn(&CpEntry) -> bool,
) -> EmitResult<()> {
    check_slot(slots, index, what)?;
    match &slots[index as usize] {
        Some(entry) if accepts(entry) => Ok(()),
        Some(_) => Err(EmitError::BadIndex {
            index,
            what,
            reason: "points at the wrong constant-pool tag".into(),
        }),
        None => unreachable!("check_slot already validated the slot"),
    }
}

fn check_utf8(slots: &[Option<CpEntry>], index: u16, what: &'static str) -> EmitResult<()> {
    check_tag(slots, index, what, |entry| matches!(entry, CpEntry::Utf8(_)))
}

fn check_class_ref(pool: &ConstantPool, index: u16, what: &'static str) -> EmitResult<()> {
    check_tag(pool.slots(), index, what, is_class)
}

fn is_class(entry: &CpEntry) -> bool {
    matches!(entry, CpEntry::Class(_))
}

fn is_name_and_type(entry: &CpEntry) -> bool {
    matches!(entry, CpEntry::NameAndType(..))
}

// ---------------------------------------------------------------- modified UTF-8

/// Encodes a Rust string as JVM "modified UTF-8": NUL becomes `C0 80`, and
/// supplementary characters become surrogate pairs, each encoded as three bytes.
pub fn encode_modified_utf8(text: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(text.len() + 4);
    for unit in text.encode_utf16() {
        match unit {
            0 => out.extend_from_slice(&[0xC0, 0x80]),
            0x0001..=0x007F => out.push(unit as u8),
            0x0080..=0x07FF => out.extend_from_slice(&[
                0xC0 | (unit >> 6) as u8,
                0x80 | (unit & 0x3F) as u8,
            ]),
            _ => out.extend_from_slice(&[
                0xE0 | (unit >> 12) as u8,
                0x80 | ((unit >> 6) & 0x3F) as u8,
                0x80 | (unit & 0x3F) as u8,
            ]),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::{Path, PathBuf};

    fn utf8_entry(text: &str) -> Vec<u8> {
        let bytes = encode_modified_utf8(text);
        let mut out = vec![1u8];
        out.extend_from_slice(&(bytes.len() as u16).to_be_bytes());
        out.extend_from_slice(&bytes);
        out
    }

    /// Assembles a class file from pre-encoded pool entries and raw section bodies.
    fn assemble(
        pool_count: u16,
        entries: &[Vec<u8>],
        access: u16,
        this_class: u16,
        super_class: u16,
        interfaces: &[u16],
        fields: &[u8],
        methods: &[u8],
        attributes: &[u8],
    ) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(&0xCAFE_BABEu32.to_be_bytes());
        out.extend_from_slice(&0u16.to_be_bytes());
        out.extend_from_slice(&52u16.to_be_bytes());
        out.extend_from_slice(&pool_count.to_be_bytes());
        for entry in entries {
            out.extend_from_slice(entry);
        }
        out.extend_from_slice(&access.to_be_bytes());
        out.extend_from_slice(&this_class.to_be_bytes());
        out.extend_from_slice(&super_class.to_be_bytes());
        out.extend_from_slice(&(interfaces.len() as u16).to_be_bytes());
        for index in interfaces {
            out.extend_from_slice(&index.to_be_bytes());
        }
        out.extend_from_slice(fields);
        out.extend_from_slice(methods);
        out.extend_from_slice(attributes);
        out
    }

    fn minimal_class() -> Vec<u8> {
        assemble(
            5,
            &[
                utf8_entry("T"),
                vec![7, 0, 1], // Class #1
                utf8_entry("java/lang/Object"),
                vec![7, 0, 3], // Class #3
            ],
            crate::classfile::ACC_PUBLIC,
            2,
            4,
            &[],
            &0u16.to_be_bytes(),
            &0u16.to_be_bytes(),
            &0u16.to_be_bytes(),
        )
    }

    fn collect_classes(root: &Path, out: &mut Vec<PathBuf>, cap: Option<usize>) {
        let Ok(entries) = std::fs::read_dir(root) else {
            return;
        };
        let mut paths: Vec<_> = entries.filter_map(|e| e.ok().map(|e| e.path())).collect();
        paths.sort();
        for path in paths {
            if cap.is_some_and(|cap| out.len() >= cap) {
                return;
            }
            if path.is_dir() {
                collect_classes(&path, out, cap);
            } else if path.extension().and_then(|e| e.to_str()) == Some("class") {
                out.push(path);
            }
        }
    }

    fn repo_root() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .and_then(Path::parent)
            .expect("crate lives in <repo>/crates/ojbs-decomp")
            .to_path_buf()
    }

    fn assert_round_trip(path: &Path) -> bool {
        let original = std::fs::read(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        let class = match ClassFile::parse(&original) {
            Ok(class) => class,
            Err(error) => {
                eprintln!("skip (parse) {}: {error}", path.display());
                return false;
            }
        };
        let emitted = emit_classfile(&class)
            .unwrap_or_else(|e| panic!("{}, emit: {e}", path.display()));
        assert_eq!(
            emitted,
            original,
            "byte identity lost for {}",
            path.display()
        );
        let reparsed = ClassFile::parse(&emitted)
            .unwrap_or_else(|e| panic!("{}, reparse: {e}", path.display()));
        assert_eq!(reparsed, class, "model changed across emit/parse for {}", path.display());
        true
    }

    #[test]
    fn helper_classes_round_trip_byte_identically() {
        let mut paths = Vec::new();
        collect_classes(&repo_root().join("java/ojbs-helper/out"), &mut paths, None);
        assert!(!paths.is_empty(), "no helper classes found");
        let passed = paths.iter().filter(|path| assert_round_trip(path)).count();
        println!("helper classes: {passed}/{} byte-identical", paths.len());
        assert_eq!(passed, paths.len());
    }

    #[test]
    fn lunar_sample_round_trips_byte_identically() {
        let mut paths = Vec::new();
        collect_classes(&std::env::temp_dir().join("lunar-re"), &mut paths, Some(500));
        if paths.is_empty() {
            eprintln!("lunar-re sample unavailable, nothing to round-trip");
            return;
        }
        let passed = paths.iter().filter(|path| assert_round_trip(path)).count();
        println!("lunar sample: {passed}/{} byte-identical", paths.len());
        assert_eq!(passed, paths.len());
    }

    #[test]
    fn every_constant_pool_tag_round_trips() {
        let mut entries = vec![
            utf8_entry("T"),          // #1
            vec![7, 0, 1],            // #2 Class
            utf8_entry("java/lang/Object"), // #3
            vec![7, 0, 3],            // #4 Class
            utf8_entry("x"),          // #5
            utf8_entry("I"),          // #6
            vec![12, 0, 5, 0, 6],     // #7 NameAndType
            vec![9, 0, 2, 0, 7],      // #8 Fieldref
            vec![10, 0, 2, 0, 7],     // #9 Methodref
            vec![11, 0, 2, 0, 7],     // #10 InterfaceMethodref
            vec![15, 1, 0, 8],        // #11 MethodHandle(getField, #8)
            vec![16, 0, 6],           // #12 MethodType
            vec![17, 0, 0, 0, 7],     // #13 Dynamic
            vec![18, 0, 0, 0, 7],     // #14 InvokeDynamic
            utf8_entry("m"),         // #15
            vec![19, 0, 15],          // #16 Module
            vec![20, 0, 15],          // #17 Package
            vec![3, 0, 0, 0, 7],      // #18 Integer 7
            vec![4, 0x3F, 0xC0, 0, 0], // #19 Float 1.5
            vec![5, 0, 0, 0, 0, 0, 0, 0, 42], // #20 Long 42 (+#21)
            vec![6, 0x40, 0x04, 0, 0, 0, 0, 0, 0], // #22 Double 2.5 (+#23)
        ];
        // Keep the pool count honest: 23 slots used, count is one past the last.
        assert_eq!(entries.len(), 21);
        let original = assemble(
            24,
            &entries,
            crate::classfile::ACC_PUBLIC,
            2,
            4,
            &[],
            &0u16.to_be_bytes(),
            &0u16.to_be_bytes(),
            &0u16.to_be_bytes(),
        );
        let class = ClassFile::parse(&original).unwrap();
        assert_eq!(class.pool.len(), 24);
        assert!(matches!(class.pool.get(20), Some(CpEntry::Long(42))));
        assert!(matches!(class.pool.get(22), Some(CpEntry::Double(v)) if *v == 2.5));
        assert!(class.pool.get(21).is_none());
        assert_eq!(emit_classfile(&class).unwrap(), original);

        // A new entry can be appended and the widened index still resolves.
        let mut editable = class.clone();
        let added = editable.pool.push(CpEntry::Utf8("added".into())).unwrap();
        assert_eq!(added, 24);
        let grown = emit_classfile(&editable).unwrap();
        let reparsed = ClassFile::parse(&grown).unwrap();
        assert_eq!(reparsed.pool.utf8(24), Some("added"));
        assert!(matches!(reparsed.pool.get(20), Some(CpEntry::Long(42))));
        entries.clear();
    }

    #[test]
    fn unknown_attribute_is_preserved() {
        let mut attributes = Vec::new();
        attributes.extend_from_slice(&1u16.to_be_bytes()); // attribute count
        attributes.extend_from_slice(&5u16.to_be_bytes()); // name_index "Custom"
        attributes.extend_from_slice(&4u32.to_be_bytes()); // length
        attributes.extend_from_slice(&[0xDE, 0xAD, 0xBE, 0xEF]);
        let original = assemble(
            6,
            &[
                utf8_entry("T"),
                vec![7, 0, 1],
                utf8_entry("java/lang/Object"),
                vec![7, 0, 3],
                utf8_entry("Custom"),
            ],
            crate::classfile::ACC_PUBLIC,
            2,
            4,
            &[],
            &0u16.to_be_bytes(),
            &0u16.to_be_bytes(),
            &attributes,
        );
        let class = ClassFile::parse(&original).unwrap();
        assert_eq!(class.attributes.len(), 1);
        assert_eq!(class.attributes[0].body, [0xDE, 0xAD, 0xBE, 0xEF]);
        assert_eq!(emit_classfile(&class).unwrap(), original);
    }

    #[test]
    fn code_attribute_with_stack_map_table_is_preserved() {
        // StackMapTable: one same_locals_1_stack_item frame holding Object #2.
        let stack_map: [u8; 8] = [0, 1, 7, 0, 0, 7, 0, 2];
        let mut code = Vec::new();
        code.extend_from_slice(&0u16.to_be_bytes()); // max_stack
        code.extend_from_slice(&0u16.to_be_bytes()); // max_locals
        code.extend_from_slice(&1u32.to_be_bytes()); // code_length
        code.push(0xB1); // return
        code.extend_from_slice(&0u16.to_be_bytes()); // exception table
        code.extend_from_slice(&1u16.to_be_bytes()); // attributes
        code.extend_from_slice(&8u16.to_be_bytes()); // "StackMapTable"
        code.extend_from_slice(&(stack_map.len() as u32).to_be_bytes());
        code.extend_from_slice(&stack_map);

        let mut method = Vec::new();
        method.extend_from_slice(&crate::classfile::ACC_PUBLIC.to_be_bytes());
        method.extend_from_slice(&5u16.to_be_bytes()); // name "m"
        method.extend_from_slice(&6u16.to_be_bytes()); // descriptor "()V"
        method.extend_from_slice(&1u16.to_be_bytes()); // attributes
        method.extend_from_slice(&7u16.to_be_bytes()); // "Code"
        method.extend_from_slice(&(code.len() as u32).to_be_bytes());
        method.extend_from_slice(&code);

        let mut methods = Vec::new();
        methods.extend_from_slice(&1u16.to_be_bytes());
        methods.extend_from_slice(&method);

        let original = assemble(
            9,
            &[
                utf8_entry("T"),
                vec![7, 0, 1],
                utf8_entry("java/lang/Object"),
                vec![7, 0, 3],
                utf8_entry("m"),
                utf8_entry("()V"),
                utf8_entry("Code"),
                utf8_entry("StackMapTable"),
            ],
            crate::classfile::ACC_PUBLIC,
            2,
            4,
            &[],
            &0u16.to_be_bytes(),
            &methods,
            &0u16.to_be_bytes(),
        );
        let class = ClassFile::parse(&original).unwrap();
        let parsed_code = class.methods[0].code.as_ref().unwrap();
        assert_eq!(parsed_code.instructions.len(), 1);
        assert_eq!(class.methods[0].attributes.len(), 1);
        assert!(class.methods[0].attributes[0].body.ends_with(&stack_map));
        assert_eq!(emit_classfile(&class).unwrap(), original);
    }

    #[test]
    fn attribute_editing_helpers_round_trip() {
        let original = minimal_class();
        let mut class = ClassFile::parse(&original).unwrap();
        assert!(class.attributes.is_empty());

        let name_index = set_attribute(
            &mut class.pool,
            &mut class.attributes,
            "Custom",
            vec![1, 2, 3],
        )
        .unwrap();
        assert_eq!(class.pool.utf8(name_index), Some("Custom"));

        // Replacing keeps one attribute and updates its body in place.
        set_attribute(
            &mut class.pool,
            &mut class.attributes,
            "Custom",
            vec![4, 5],
        )
        .unwrap();
        assert_eq!(class.attributes.len(), 1);
        assert_eq!(class.attributes[0].body, [4, 5]);

        let emitted = emit_classfile(&class).unwrap();
        let reparsed = ClassFile::parse(&emitted).unwrap();
        assert_eq!(reparsed.attributes.len(), 1);
        assert_eq!(
            attribute_name(&reparsed.pool, &reparsed.attributes[0]),
            Some("Custom")
        );
        assert_eq!(reparsed.attributes[0].body, [4, 5]);

        // Removing the attribute leaves its Utf8 name in the pool (indices never move),
        // so the bytes are the original plus one unused pool entry.
        let mut trimmed = reparsed;
        assert_eq!(remove_attribute(&trimmed.pool, &mut trimmed.attributes, "Custom"), 1);
        let emitted = emit_classfile(&trimmed).unwrap();
        let rest = ClassFile::parse(&emitted).unwrap();
        assert!(rest.attributes.is_empty());
    }

    #[test]
    fn bad_index_is_an_error() {
        let class = ClassFile::parse(&minimal_class()).unwrap();
        let mut broken = class.clone();
        broken.this_class = 99;
        match emit_classfile(&broken) {
            Err(EmitError::BadIndex { index, what, .. }) => {
                assert_eq!(index, 99);
                assert_eq!(what, "this_class");
            }
            other => panic!("expected BadIndex, got {other:?}"),
        }

        // Wrong tag: point this_class at a Utf8 entry.
        let mut wrong_tag = class.clone();
        wrong_tag.this_class = 1;
        assert!(matches!(
            emit_classfile(&wrong_tag),
            Err(EmitError::BadIndex { .. })
        ));

        // A field name that is not a Utf8 entry fails before any bytes are trusted.
        let mut bad_field = class;
        bad_field.fields.push(crate::classfile::Field {
            access: 0,
            name: String::new(),
            descriptor: String::new(),
            constant: None,
            signature: None,
            name_index: 999,
            descriptor_index: 999,
            attributes: Vec::new(),
        });
        assert!(matches!(
            emit_classfile(&bad_field),
            Err(EmitError::BadIndex { .. })
        ));
    }
}

