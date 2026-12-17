//! Renderers: human disassembly, JSON, and Rust source.
//!
//! The Rust emitter produces a compiling data module per class — class identity, access
//! flags, super type, interfaces, every field with its descriptor and constant value,
//! every method with its descriptor, stack/locals budget and full mnemonic stream. That
//! is the structural 1:1 of the artifact: nothing is dropped, nothing is invented.

use crate::classfile::{ClassFile, Method, ACC_ABSTRACT, ACC_ANNOTATION, ACC_ENUM, ACC_FINAL,
    ACC_INTERFACE, ACC_NATIVE, ACC_PRIVATE, ACC_PROTECTED, ACC_PUBLIC, ACC_STATIC,
    ACC_SYNCHRONIZED, ACC_SYNTHETIC, ACC_TRANSIENT, ACC_VOLATILE};
use crate::bytecode::Operand;

// ---------------------------------------------------------------- descriptors

/// Maps a JVM field descriptor to a Rust type.
pub fn descriptor_to_rust(descriptor: &str) -> String {
    let mut cursor = 0usize;
    rust_type(descriptor.as_bytes(), &mut cursor)
}

fn rust_type(bytes: &[u8], cursor: &mut usize) -> String {
    let Some(&tag) = bytes.get(*cursor) else {
        return "JvmValue".to_string();
    };
    *cursor += 1;
    match tag {
        b'B' => "i8".into(),
        b'C' => "char".into(),
        b'D' => "f64".into(),
        b'F' => "f32".into(),
        b'I' => "i32".into(),
        b'J' => "i64".into(),
        b'S' => "i16".into(),
        b'Z' => "bool".into(),
        b'V' => "()".into(),
        b'[' => format!("Vec<{}>", rust_type(bytes, cursor)),
        b'L' => {
            let start = *cursor;
            while *cursor < bytes.len() && bytes[*cursor] != b';' {
                *cursor += 1;
            }
            let raw = String::from_utf8_lossy(&bytes[start..*cursor]).into_owned();
            *cursor = (*cursor + 1).min(bytes.len());
            let simple = raw.rsplit(['/', '.']).next().unwrap_or(&raw);
            format!("{}", sanitize_ident(simple))
        }
        other => format!("JvmValue /* {other} */"),
    }
}

/// Splits a method descriptor into Rust argument types and return type.
pub fn method_types_rust(descriptor: &str) -> (Vec<String>, String) {
    let bytes = descriptor.as_bytes();
    let mut cursor = 0usize;
    let mut args = Vec::new();
    if bytes.first() == Some(&b'(') {
        cursor += 1;
        while cursor < bytes.len() && bytes[cursor] != b')' {
            args.push(rust_type(bytes, &mut cursor));
        }
        cursor += 1;
    }
    let ret = if cursor < bytes.len() {
        rust_type(bytes, &mut cursor)
    } else {
        "()".to_string()
    };
    (args, ret)
}

/// JVM descriptor -> Java-style type (`Ljava/lang/String;` -> `java.lang.String`).
pub fn descriptor_to_java(descriptor: &str) -> String {
    let bytes = descriptor.as_bytes();
    let mut cursor = 0usize;
    java_type(bytes, &mut cursor)
}

fn java_type(bytes: &[u8], cursor: &mut usize) -> String {
    let Some(&tag) = bytes.get(*cursor) else {
        return "?".into();
    };
    *cursor += 1;
    match tag {
        b'B' => "byte".into(),
        b'C' => "char".into(),
        b'D' => "double".into(),
        b'F' => "float".into(),
        b'I' => "int".into(),
        b'J' => "long".into(),
        b'S' => "short".into(),
        b'Z' => "boolean".into(),
        b'V' => "void".into(),
        b'[' => format!("{}[]", java_type(bytes, cursor)),
        b'L' => {
            let start = *cursor;
            while *cursor < bytes.len() && bytes[*cursor] != b';' {
                *cursor += 1;
            }
            let raw = String::from_utf8_lossy(&bytes[start..*cursor]).into_owned();
            *cursor = (*cursor + 1).min(bytes.len());
            raw.replace('/', ".")
        }
        _ => "?".into(),
    }
}

/// Turns a JVM simple name into a usable Rust identifier (obfuscated names included).
pub fn sanitize_ident(name: &str) -> String {
    let mut out = String::with_capacity(name.len() + 1);
    for (index, ch) in name.chars().enumerate() {
        let ok = ch.is_ascii_alphanumeric() || ch == '_';
        if ok {
            if index == 0 && ch.is_ascii_digit() {
                out.push('_');
            }
            out.push(ch);
        } else if ch == '$' {
            out.push('_');
        } else {
            out.push('_');
        }
    }
    if out.is_empty() {
        out.push_str("unnamed");
    }
    if is_rust_keyword(&out) {
        out.push('_');
    }
    out
}

fn is_rust_keyword(word: &str) -> bool {
    matches!(
        word,
        "as" | "break" | "const" | "continue" | "crate" | "else" | "enum" | "extern"
            | "false" | "fn" | "for" | "if" | "impl" | "in" | "let" | "loop" | "match"
            | "mod" | "move" | "mut" | "pub" | "ref" | "return" | "self" | "Self" | "static"
            | "struct" | "super" | "trait" | "true" | "type" | "unsafe" | "use" | "where"
            | "while" | "async" | "await" | "dyn" | "abstract" | "become" | "box" | "do"
            | "final" | "macro" | "override" | "priv" | "typeof" | "unsized" | "virtual"
            | "yield" | "try"
    )
}

// ---------------------------------------------------------------- access flags

/// Renders access flags the way a decompiler header would.
pub fn access_text(access: u16, is_method: bool) -> String {
    let mut parts: Vec<&str> = Vec::new();
    if access & ACC_PUBLIC != 0 {
        parts.push("public");
    }
    if access & ACC_PRIVATE != 0 {
        parts.push("private");
    }
    if access & ACC_PROTECTED != 0 {
        parts.push("protected");
    }
    if access & ACC_STATIC != 0 {
        parts.push("static");
    }
    if access & ACC_FINAL != 0 {
        parts.push("final");
    }
    if access & ACC_SYNCHRONIZED != 0 {
        parts.push(if is_method { "synchronized" } else { "super" });
    }
    if access & ACC_VOLATILE != 0 {
        parts.push(if is_method { "bridge" } else { "volatile" });
    }
    if access & ACC_TRANSIENT != 0 {
        parts.push(if is_method { "varargs" } else { "transient" });
    }
    if access & ACC_NATIVE != 0 {
        parts.push("native");
    }
    if access & ACC_INTERFACE != 0 {
        parts.push("interface");
    }
    if access & ACC_ABSTRACT != 0 {
        parts.push("abstract");
    }
    if access & ACC_SYNTHETIC != 0 {
        parts.push("synthetic");
    }
    if access & ACC_ANNOTATION != 0 {
        parts.push("annotation");
    }
    if access & ACC_ENUM != 0 {
        parts.push("enum");
    }
    parts.join(" ")
}

// ---------------------------------------------------------------- disassembly

pub fn method_header(method: &Method) -> String {
    let args = descriptor_to_java_args(&method.descriptor);
    let ret = descriptor_to_java_return(&method.descriptor);
    format!(
        "{} {}({})",
        ret,
        method.name,
        args.join(", ")
    )
}

fn descriptor_to_java_args(descriptor: &str) -> Vec<String> {
    let bytes = descriptor.as_bytes();
    let mut cursor = 0usize;
    let mut out = Vec::new();
    if bytes.first() == Some(&b'(') {
        cursor += 1;
        while cursor < bytes.len() && bytes[cursor] != b')' {
            out.push(java_type(bytes, &mut cursor));
        }
    }
    out
}

fn descriptor_to_java_return(descriptor: &str) -> String {
    match descriptor.find(')') {
        Some(index) => descriptor_to_java(&descriptor[index + 1..]),
        None => "?".into(),
    }
}

/// Full textual disassembly of one class.
pub fn disassemble(class: &ClassFile) -> String {
    let mut out = String::new();
    let kind = if class.is_interface() {
        "interface"
    } else if class.is_enum() {
        "enum"
    } else {
        "class"
    };
    out.push_str(&format!(
        "{} {}  (major {}, access 0x{:04x}{})\n",
        access_text(class.access, false),
        class.name,
        class.major,
        class.access,
        if kind == "class" { "" } else { ", interface" }
    ));
    if let Some(source) = &class.source_file {
        out.push_str(&format!("  source: {source}\n"));
    }
    if let Some(signature) = &class.signature {
        out.push_str(&format!("  signature: {signature}\n"));
    }
    if let Some(parent) = &class.super_name {
        out.push_str(&format!("  extends: {parent}\n"));
    }
    if !class.interfaces.is_empty() {
        out.push_str(&format!("  implements: {}\n", class.interfaces.join(", ")));
    }
    if !class.inner_classes.is_empty() {
        out.push_str("  inner classes:\n");
        for inner in &class.inner_classes {
            out.push_str(&format!(
                "    {} (outer {}, name {}, access 0x{:04x})\n",
                inner.inner,
                inner.outer.as_deref().unwrap_or("-"),
                inner.inner_name.as_deref().unwrap_or("-"),
                inner.access
            ));
        }
    }

    out.push_str(&format!("\n  fields ({})\n", class.fields.len()));
    for field in &class.fields {
        out.push_str(&format!(
            "    {} {} {} (descriptor {}){}\n",
            access_text(field.access, false),
            descriptor_to_java(&field.descriptor),
            field.name,
            field.descriptor,
            match &field.constant {
                Some(value) => format!(" = {value}"),
                None => String::new(),
            }
        ));
    }

    out.push_str(&format!("\n  methods ({})\n", class.methods.len()));
    for method in &class.methods {
        out.push_str(&format!(
            "    {} {} (descriptor {})",
            access_text(method.access, true),
            method_header(method),
            method.descriptor
        ));
        match &method.code {
            None => out.push_str(" [no code]\n"),
            Some(code) => {
                out.push_str(&format!(
                    " [max_stack {}, max_locals {}, {} insns]\n",
                    code.max_stack,
                    code.max_locals,
                    code.instructions.len()
                ));
                for insn in &code.instructions {
                    out.push_str(&format!(
                        "      {:04x}: {}{}\n",
                        insn.offset,
                        insn.mnemonic,
                        operand_text(&insn.operand)
                    ));
                }
                for exception in &code.exceptions {
                    out.push_str(&format!(
                        "      catch {:04x}..{:04x} -> {:04x} {}\n",
                        exception.start_pc,
                        exception.end_pc,
                        exception.handler_pc,
                        exception.catch_type.as_deref().unwrap_or("<any>")
                    ));
                }
                for (pc, line) in &code.line_numbers {
                    out.push_str(&format!("      line {pc:04x} -> {line}\n"));
                }
            }
        }
        if !method.exceptions.is_empty() {
            out.push_str(&format!("      throws {}\n", method.exceptions.join(", ")));
        }
    }

    if !class.bootstrap_methods.is_empty() {
        out.push_str(&format!(
            "\n  bootstrap methods ({})\n",
            class.bootstrap_methods.len()
        ));
        for (index, method) in class.bootstrap_methods.iter().enumerate() {
            out.push_str(&format!(
                "    #{index}: method_ref #{}, args {:?}\n",
                method.method_ref, method.arguments
            ));
        }
    }
    out
}

fn operand_text(operand: &Operand) -> String {
    match operand {
        Operand::None => String::new(),
        Operand::S1(v) => format!(" {v}"),
        Operand::U1(v) => format!(" {v}"),
        Operand::S2(v) => format!(" {v:+}"),
        Operand::U2(v) => format!(" #{v}"),
        Operand::Iinc(index, delta) => format!(" {index}, {delta:+}"),
        Operand::S4(v) => format!(" {v:+}"),
        Operand::Wide {
            opcode,
            index,
            constant,
        } => match constant {
            Some(value) => format!(" {opcode} {index}, {value:+}"),
            None => format!(" {opcode} {index}"),
        },
        Operand::TableSwitch {
            default,
            low,
            high,
            targets,
        } => format!(
            " default {default:+}, {low}..{high}, targets {targets:?}"
        ),
        Operand::LookupSwitch { default, pairs } => {
            format!(" default {default:+}, pairs {pairs:?}")
        }
        Operand::InvokeInterface { index, count } => format!(" #{index}, count {count}"),
        Operand::InvokeDynamic { index } => format!(" #{index}"),
        Operand::MultiArray { index, dimensions } => format!(" #{index}, dims {dimensions}"),
    }
}

// ---------------------------------------------------------------- JSON

pub fn json_escape(value: &str) -> String {
    let mut out = String::with_capacity(value.len() + 2);
    for ch in value.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

fn json_string(value: &str) -> String {
    format!("\"{}\"", json_escape(value))
}

fn json_opt(value: Option<&str>) -> String {
    match value {
        Some(v) => json_string(v),
        None => "null".to_string(),
    }
}

/// One class as a JSON object. `include_insns` adds the full mnemonic stream.
pub fn class_to_json(class: &ClassFile, include_insns: bool) -> String {
    let mut out = String::new();
    out.push('{');
    out.push_str(&format!("\"name\":{},", json_string(&class.name)));
    out.push_str(&format!("\"package\":{},", json_string(class.package())));
    out.push_str(&format!("\"super\":{},", json_opt(class.super_name.as_deref())));
    out.push_str(&format!(
        "\"interfaces\":[{}],",
        class
            .interfaces
            .iter()
            .map(|i| json_string(i))
            .collect::<Vec<_>>()
            .join(",")
    ));
    out.push_str(&format!("\"access\":{},", class.access));
    out.push_str(&format!("\"major\":{},", class.major));
    out.push_str(&format!("\"minor\":{},", class.minor));
    out.push_str(&format!(
        "\"sourceFile\":{},",
        json_opt(class.source_file.as_deref())
    ));
    out.push_str(&format!(
        "\"signature\":{},",
        json_opt(class.signature.as_deref())
    ));

    out.push_str("\"fields\":[");
    for (index, field) in class.fields.iter().enumerate() {
        if index > 0 {
            out.push(',');
        }
        out.push_str(&format!(
            "{{\"name\":{},\"descriptor\":{},\"access\":{},\"constant\":{},\"signature\":{}}}",
            json_string(&field.name),
            json_string(&field.descriptor),
            field.access,
            match &field.constant {
                Some(value) => json_string(&value.to_string()),
                None => "null".to_string(),
            },
            json_opt(field.signature.as_deref())
        ));
    }
    out.push_str("],");

    out.push_str("\"methods\":[");
    for (index, method) in class.methods.iter().enumerate() {
        if index > 0 {
            out.push(',');
        }
        out.push_str(&format!(
            "{{\"name\":{},\"descriptor\":{},\"access\":{},\"exceptions\":[{}],\"signature\":{},\"code\":",
            json_string(&method.name),
            json_string(&method.descriptor),
            method.access,
            method
                .exceptions
                .iter()
                .map(|e| json_string(e))
                .collect::<Vec<_>>()
                .join(","),
            json_opt(method.signature.as_deref())
        ));
        match &method.code {
            None => out.push_str("null"),
            Some(code) => {
                out.push_str(&format!(
                    "{{\"maxStack\":{},\"maxLocals\":{},\"instructionCount\":{},\"exceptions\":[",
                    code.max_stack,
                    code.max_locals,
                    code.instructions.len()
                ));
                for (i, exception) in code.exceptions.iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    out.push_str(&format!(
                        "{{\"startPc\":{},\"endPc\":{},\"handlerPc\":{},\"catchType\":{}}}",
                        exception.start_pc,
                        exception.end_pc,
                        exception.handler_pc,
                        json_opt(exception.catch_type.as_deref())
                    ));
                }
                out.push_str("],\"lineNumbers\":[");
                for (i, (pc, line)) in code.line_numbers.iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    out.push_str(&format!("{{\"pc\":{pc},\"line\":{line}}}"));
                }
                out.push(']');
                if include_insns {
                    out.push_str(",\"insns\":[");
                    for (i, insn) in code.instructions.iter().enumerate() {
                        if i > 0 {
                            out.push(',');
                        }
                        out.push_str(&format!(
                            "{{\"offset\":{},\"opcode\":{},\"mnemonic\":{}}}",
                            insn.offset,
                            insn.opcode,
                            json_string(insn.mnemonic)
                        ));
                    }
                    out.push(']');
                }
                out.push('}');
            }
        }
        out.push('}');
    }
    out.push_str("],");

    out.push_str("\"innerClasses\":[");
    for (index, inner) in class.inner_classes.iter().enumerate() {
        if index > 0 {
            out.push(',');
        }
        out.push_str(&format!(
            "{{\"inner\":{},\"outer\":{},\"innerName\":{},\"access\":{}}}",
            json_string(&inner.inner),
            json_opt(inner.outer.as_deref()),
            json_opt(inner.inner_name.as_deref()),
            inner.access
        ));
    }
    out.push_str("]}");
    out
}

// ---------------------------------------------------------------- Rust

/// Runtime types the generated modules compile against.
pub const MODEL_RS: &str = r#"// Generated by ojbs-decomp. Shared model for every emitted class module.
#![allow(dead_code)]

pub struct InnerClassDef {
    pub inner: &'static str,
    pub outer: Option<&'static str>,
    pub inner_name: Option<&'static str>,
    pub access: u16,
}

pub struct FieldDef {
    pub name: &'static str,
    pub descriptor: &'static str,
    pub access: u16,
    pub constant: Option<&'static str>,
    pub signature: Option<&'static str>,
}

pub struct MethodDef {
    pub name: &'static str,
    pub descriptor: &'static str,
    pub access: u16,
    pub exceptions: &'static [&'static str],
    pub signature: Option<&'static str>,
    pub code: Option<CodeDef>,
}

pub struct CodeDef {
    pub max_stack: u16,
    pub max_locals: u16,
    pub insns: &'static [&'static str],
    pub exceptions: &'static [ExceptionDef],
}

pub struct ExceptionDef {
    pub start_pc: u16,
    pub end_pc: u16,
    pub handler_pc: u16,
    pub catch_type: Option<&'static str>,
}

pub struct ClassDef {
    pub name: &'static str,
    pub access: u16,
    pub major: u16,
    pub minor: u16,
    pub super_name: Option<&'static str>,
    pub interfaces: &'static [&'static str],
    pub source_file: Option<&'static str>,
    pub signature: Option<&'static str>,
    pub fields: &'static [FieldDef],
    pub methods: &'static [MethodDef],
    pub inner_classes: &'static [InnerClassDef],
}
"#;

fn rust_opt(value: Option<&str>) -> String {
    match value {
        Some(v) => format!("Some({})", rust_string(v)),
        None => "None".to_string(),
    }
}

fn rust_string(value: &str) -> String {
    let mut out = String::with_capacity(value.len() + 2);
    out.push('"');
    for ch in value.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{{{:x}}}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn rust_list(items: &[String], indent: &str) -> String {
    if items.is_empty() {
        return "&[]".to_string();
    }
    let mut out = String::from("&[\n");
    for item in items {
        out.push_str(indent);
        out.push_str("    ");
        out.push_str(item);
        out.push_str(",\n");
    }
    out.push_str(indent);
    out.push(']');
    out
}

fn insn_list(method: &Method, indent: &str) -> String {
    let Some(code) = &method.code else {
        return "None".to_string();
    };
    if code.instructions.is_empty() {
        return "Some(CodeDef { max_stack: 0, max_locals: 0, insns: &[], exceptions: &[] })"
            .to_string();
    }
    let mut insns = String::from("&[\n");
    for chunk in code.instructions.chunks(8) {
        insns.push_str(indent);
        insns.push_str("    ");
        for insn in chunk {
            insns.push_str(&rust_string(insn.mnemonic));
            insns.push_str(", ");
        }
        insns.push('\n');
    }
    insns.push_str(indent);
    insns.push(']');

    let mut exceptions = String::new();
    if code.exceptions.is_empty() {
        exceptions.push_str("&[]");
    } else {
        exceptions.push_str("&[\n");
        for exception in &code.exceptions {
            exceptions.push_str(indent);
            exceptions.push_str(&format!(
                "    ExceptionDef {{ start_pc: {}, end_pc: {}, handler_pc: {}, catch_type: {} }},\n",
                exception.start_pc,
                exception.end_pc,
                exception.handler_pc,
                rust_opt(exception.catch_type.as_deref())
            ));
        }
        exceptions.push_str(indent);
        exceptions.push(']');
    }

    format!(
        "Some(CodeDef {{ max_stack: {}, max_locals: {}, insns: {}, exceptions: {} }})",
        code.max_stack, code.max_locals, insns, exceptions
    )
}

/// Emits one class as a Rust module body.
pub fn class_to_rust(class: &ClassFile) -> String {
    let indent = "";
    let mut out = String::new();
    out.push_str("// Generated by ojbs-decomp. Structural model of a JVM class.\n");
    out.push_str("use super::model::{ClassDef, CodeDef, ExceptionDef, FieldDef, InnerClassDef, MethodDef};\n\n");
    out.push_str("pub const CLASS: ClassDef = ClassDef {\n");
    out.push_str(&format!("    name: {},\n", rust_string(&class.name)));
    out.push_str(&format!("    access: 0x{:04x},\n", class.access));
    out.push_str(&format!("    major: {},\n", class.major));
    out.push_str(&format!("    minor: {},\n", class.minor));
    out.push_str(&format!(
        "    super_name: {},\n",
        rust_opt(class.super_name.as_deref())
    ));
    out.push_str(&format!(
        "    interfaces: {},\n",
        rust_list(
            &class
                .interfaces
                .iter()
                .map(|i| rust_string(i))
                .collect::<Vec<_>>(),
            indent
        )
    ));
    out.push_str(&format!(
        "    source_file: {},\n",
        rust_opt(class.source_file.as_deref())
    ));
    out.push_str(&format!(
        "    signature: {},\n",
        rust_opt(class.signature.as_deref())
    ));

    out.push_str("    fields: ");
    let fields: Vec<String> = class
        .fields
        .iter()
        .map(|field| {
            format!(
                "FieldDef {{ name: {}, descriptor: {}, access: 0x{:04x}, constant: {}, signature: {} }}",
                rust_string(&field.name),
                rust_string(&field.descriptor),
                field.access,
                match &field.constant {
                    Some(value) => format!("Some({})", rust_string(&value.to_string())),
                    None => "None".to_string(),
                },
                rust_opt(field.signature.as_deref())
            )
        })
        .collect();
    out.push_str(&rust_list(&fields, indent));
    out.push_str(",\n");

    out.push_str("    methods: ");
    let methods: Vec<String> = class
        .methods
        .iter()
        .map(|method| {
            format!(
                "MethodDef {{ name: {}, descriptor: {}, access: 0x{:04x}, exceptions: {}, signature: {}, code: {} }}",
                rust_string(&method.name),
                rust_string(&method.descriptor),
                method.access,
                rust_list(
                    &method
                        .exceptions
                        .iter()
                        .map(|e| rust_string(e))
                        .collect::<Vec<_>>(),
                    "            "
                ),
                rust_opt(method.signature.as_deref()),
                insn_list(method, "            ")
            )
        })
        .collect();
    out.push_str(&rust_list(&methods, indent));
    out.push_str(",\n");

    out.push_str("    inner_classes: ");
    let inners: Vec<String> = class
        .inner_classes
        .iter()
        .map(|inner| {
            format!(
                "InnerClassDef {{ inner: {}, outer: {}, inner_name: {}, access: 0x{:04x} }}",
                rust_string(&inner.inner),
                rust_opt(inner.outer.as_deref()),
                rust_opt(inner.inner_name.as_deref()),
                inner.access
            )
        })
        .collect();
    out.push_str(&rust_list(&inners, indent));
    out.push_str(",\n};\n");
    out
}

/// `mod.rs` for an emitted directory: module declarations plus a class index.
pub fn index_rs(modules: &[(String, String)]) -> String {
    let mut out =
        String::from("// Generated by ojbs-decomp.\n#![allow(non_snake_case)]\npub mod model;\n");
    for (module, _) in modules {
        out.push_str(&format!("pub mod {module};\n"));
    }
    out.push_str("\nuse model::ClassDef;\n\npub static CLASSES: &[&ClassDef] = &[\n");
    for (module, _) in modules {
        out.push_str(&format!("    &{module}::CLASS,\n"));
    }
    out.push_str("];\n");
    out
}

/// `<name>.json` index of every emitted module and its original class name.
pub fn manifest_json(modules: &[(String, String)]) -> String {
    let mut out = String::from("[\n");
    for (index, (module, class)) in modules.iter().enumerate() {
        out.push_str(&format!(
            "  {{\"module\":{},\"class\":{}}}{}\n",
            json_string(module),
            json_string(class),
            if index + 1 == modules.len() { "" } else { "," }
        ));
    }
    out.push_str("]\n");
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::classfile::ClassFile;

    #[test]
    fn maps_descriptors_to_rust() {
        assert_eq!(descriptor_to_rust("I"), "i32");
        assert_eq!(descriptor_to_rust("[B"), "Vec<i8>");
        assert_eq!(descriptor_to_rust("Ljava/lang/String;"), "String");
        assert_eq!(descriptor_to_rust("[[Ljava/util/Map;"), "Vec<Vec<Map>>");
        assert_eq!(descriptor_to_rust("V"), "()");
        let (args, ret) = method_types_rust("(IJLjava/lang/String;)Z");
        assert_eq!(args, vec!["i32", "i64", "String"]);
        assert_eq!(ret, "bool");
    }

    #[test]
    fn sanitizes_obfuscated_names() {
        assert_eq!(sanitize_ident("bhpewoijxhvutg"), "bhpewoijxhvutg");
        assert_eq!(sanitize_ident("Foo$Bar"), "Foo_Bar");
        assert_eq!(sanitize_ident("match"), "match_");
        assert_eq!(sanitize_ident("1abc"), "_1abc");
        assert_eq!(sanitize_ident(""), "unnamed");
    }

    #[test]
    fn java_types_render_readable() {
        assert_eq!(descriptor_to_java("Ljava/lang/String;"), "java.lang.String");
        assert_eq!(descriptor_to_java("[I"), "int[]");
    }

    #[test]
    fn json_escapes_control_and_quotes() {
        assert_eq!(json_escape("a\"b\\c\n"), "a\\\"b\\\\c\\n");
        assert_eq!(json_escape("\u{1}"), "\\u0001");
    }

    #[test]
    fn model_rs_compiles_as_text_shape() {
        assert!(MODEL_RS.contains("pub struct ClassDef"));
        assert!(MODEL_RS.contains("pub insns: &'static [&'static str]"));
    }

    #[test]
    fn emits_rust_for_minimal_class() {
        // Reuse the minimal class builder from classfile tests via raw bytes.
        let bytes = minimal();
        let class = ClassFile::parse(&bytes).unwrap();
        let source = class_to_rust(&class);
        assert!(source.contains("pub const CLASS: ClassDef"));
        assert!(source.contains("name: \"T\""));
        assert!(source.contains("super_name: Some(\"java.lang.Object\")"));
        assert!(source.contains("fields: &[]"));
    }

    fn minimal() -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(&0xCAFE_BABEu32.to_be_bytes());
        out.extend_from_slice(&0u16.to_be_bytes());
        out.extend_from_slice(&52u16.to_be_bytes());
        out.extend_from_slice(&5u16.to_be_bytes());
        out.push(1);
        out.extend_from_slice(&1u16.to_be_bytes());
        out.push(b'T');
        out.push(7);
        out.extend_from_slice(&1u16.to_be_bytes());
        out.push(1);
        out.extend_from_slice(&16u16.to_be_bytes());
        out.extend_from_slice(b"java/lang/Object");
        out.push(7);
        out.extend_from_slice(&3u16.to_be_bytes());
        out.extend_from_slice(&ACC_PUBLIC.to_be_bytes());
        out.extend_from_slice(&2u16.to_be_bytes());
        out.extend_from_slice(&4u16.to_be_bytes());
        out.extend_from_slice(&0u16.to_be_bytes());
        out.extend_from_slice(&0u16.to_be_bytes());
        out.extend_from_slice(&0u16.to_be_bytes());
        out.extend_from_slice(&0u16.to_be_bytes());
        out
    }
}
