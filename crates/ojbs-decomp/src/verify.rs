//! `ojbs-decomp verify <jar|dir> <claims.json> [--json] [--limit N]`
//!
//! Machine-checks a claims ledger against a JVM artifact: every claim must be
//! backed by something physically present in the class files. Nothing is assumed,
//! nothing is paraphrased, and a claim that cannot be verified is reported as
//! `UNKNOWN` rather than silently treated as true.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use crate::classfile::{ClassFile, ConstantPool, CpEntry};
use crate::emit::json_escape;
use crate::zip::ZipArchive;

// ---------------------------------------------------------------- JSON

#[derive(Debug, Clone)]
enum Json {
    Null,
    Bool(bool),
    Number(String),
    Str(String),
    Array(Vec<Json>),
    Obj(Vec<(String, Json)>),
}

struct JsonParser<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> JsonParser<'a> {
    fn new(text: &'a str) -> Self {
        Self {
            bytes: text.as_bytes(),
            pos: 0,
        }
    }

    fn parse(&mut self) -> Result<Json, String> {
        self.skip_ws();
        let value = self.parse_value()?;
        self.skip_ws();
        if self.pos != self.bytes.len() {
            return Err(format!("trailing garbage at byte {}", self.pos));
        }
        Ok(value)
    }

    fn parse_value(&mut self) -> Result<Json, String> {
        self.skip_ws();
        if self.pos >= self.bytes.len() {
            return Err("unexpected end of input".to_string());
        }
        match self.bytes[self.pos] {
            b'{' => self.parse_object(),
            b'[' => self.parse_array(),
            b'"' => self.parse_string().map(Json::Str),
            b't' | b'f' => self.parse_bool(),
            b'n' => self.parse_null(),
            c if c == b'-' || c.is_ascii_digit() => self.parse_number(),
            _ => Err(format!("unexpected byte {} at {}", self.bytes[self.pos], self.pos)),
        }
    }

    fn parse_object(&mut self) -> Result<Json, String> {
        self.expect(b'{')?;
        self.skip_ws();
        let mut entries = Vec::new();
        if self.peek() == Some(b'}') {
            self.pos += 1;
            return Ok(Json::Obj(entries));
        }
        loop {
            self.skip_ws();
            if self.peek() != Some(b'"') {
                return Err(format!("expected string key at {}", self.pos));
            }
            let key = self.parse_string()?;
            self.skip_ws();
            self.expect(b':')?;
            let value = self.parse_value()?;
            entries.push((key, value));
            self.skip_ws();
            match self.peek() {
                Some(b',') => {
                    self.pos += 1;
                }
                Some(b'}') => {
                    self.pos += 1;
                    break;
                }
                _ => return Err(format!("expected , or }} at {}", self.pos)),
            }
        }
        Ok(Json::Obj(entries))
    }

    fn parse_array(&mut self) -> Result<Json, String> {
        self.expect(b'[')?;
        self.skip_ws();
        let mut items = Vec::new();
        if self.peek() == Some(b']') {
            self.pos += 1;
            return Ok(Json::Array(items));
        }
        loop {
            let value = self.parse_value()?;
            items.push(value);
            self.skip_ws();
            match self.peek() {
                Some(b',') => {
                    self.pos += 1;
                }
                Some(b']') => {
                    self.pos += 1;
                    break;
                }
                _ => return Err(format!("expected , or ] at {}", self.pos)),
            }
        }
        Ok(Json::Array(items))
    }

    fn parse_string(&mut self) -> Result<String, String> {
        self.expect(b'"')?;
        let mut out = String::new();
        while self.pos < self.bytes.len() {
            let c = self.bytes[self.pos];
            self.pos += 1;
            if c == b'"' {
                return Ok(out);
            }
            if c == b'\\' {
                if self.pos >= self.bytes.len() {
                    return Err("unterminated escape".to_string());
                }
                let e = self.bytes[self.pos];
                self.pos += 1;
                match e {
                    b'"' => out.push('"'),
                    b'\\' => out.push('\\'),
                    b'/' => out.push('/'),
                    b'n' => out.push('\n'),
                    b'r' => out.push('\r'),
                    b't' => out.push('\t'),
                    b'b' => out.push('\u{0008}'),
                    b'f' => out.push('\u{000c}'),
                    b'u' => {
                        if self.pos + 4 > self.bytes.len() {
                            return Err("short unicode escape".to_string());
                        }
                        let hex = std::str::from_utf8(&self.bytes[self.pos..self.pos + 4])
                            .map_err(|_| "bad unicode escape".to_string())?;
                        let cp = u32::from_str_radix(hex, 16)
                            .map_err(|_| "bad unicode escape".to_string())?;
                        if let Some(ch) = char::from_u32(cp) {
                            out.push(ch);
                        } else {
                            return Err("invalid code point".to_string());
                        }
                        self.pos += 4;
                    }
                    _ => return Err(format!("unknown escape \\{}", e as char)),
                }
            } else if c < 0x20 {
                return Err("control char in string".to_string());
            } else {
                // UTF-8: push byte, but ensure valid. We'll accumulate bytes then validate.
                out.push(c as char);
            }
        }
        Err("unterminated string".to_string())
    }

    fn parse_bool(&mut self) -> Result<Json, String> {
        if self.bytes[self.pos..].starts_with(b"true") {
            self.pos += 4;
            Ok(Json::Bool(true))
        } else if self.bytes[self.pos..].starts_with(b"false") {
            self.pos += 5;
            Ok(Json::Bool(false))
        } else {
            Err(format!("invalid literal at {}", self.pos))
        }
    }

    fn parse_null(&mut self) -> Result<Json, String> {
        if self.bytes[self.pos..].starts_with(b"null") {
            self.pos += 4;
            Ok(Json::Null)
        } else {
            Err(format!("invalid literal at {}", self.pos))
        }
    }

    fn parse_number(&mut self) -> Result<Json, String> {
        let start = self.pos;
        if self.peek() == Some(b'-') {
            self.pos += 1;
        }
        while self.pos < self.bytes.len() && self.bytes[self.pos].is_ascii_digit() {
            self.pos += 1;
        }
        if self.peek() == Some(b'.') {
            self.pos += 1;
            while self.pos < self.bytes.len() && self.bytes[self.pos].is_ascii_digit() {
                self.pos += 1;
            }
        }
        if matches!(self.peek(), Some(b'e') | Some(b'E')) {
            self.pos += 1;
            if matches!(self.peek(), Some(b'+') | Some(b'-')) {
                self.pos += 1;
            }
            while self.pos < self.bytes.len() && self.bytes[self.pos].is_ascii_digit() {
                self.pos += 1;
            }
        }
        let text = std::str::from_utf8(&self.bytes[start..self.pos])
            .map_err(|_| "bad number".to_string())?;
        Ok(Json::Number(text.to_string()))
    }

    fn expect(&mut self, b: u8) -> Result<(), String> {
        if self.peek() == Some(b) {
            self.pos += 1;
            Ok(())
        } else {
            Err(format!("expected {} at {}", b as char, self.pos))
        }
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn skip_ws(&mut self) {
        while self.pos < self.bytes.len()
            && (self.bytes[self.pos] == b' ' || self.bytes[self.pos] == b'\t'
                || self.bytes[self.pos] == b'\n' || self.bytes[self.pos] == b'\r')
        {
            self.pos += 1;
        }
    }
}

fn parse_json(text: &str) -> Result<Json, String> {
    let mut p = JsonParser::new(text);
    p.parse()
}

fn get_str(obj: &Json, key: &str) -> Option<String> {
    if let Json::Obj(entries) = obj {
        for (k, v) in entries {
            if k == key {
                if let Json::Str(s) = v {
                    return Some(s.clone());
                }
                // allow numbers as strings
                if let Json::Number(n) = v {
                    return Some(n.clone());
                }
            }
        }
    }
    None
}

fn get_obj_list(obj: &Json, key: &str) -> Vec<Json> {
    if let Json::Obj(entries) = obj {
        for (k, v) in entries {
            if k == key {
                if let Json::Array(arr) = v {
                    return arr.clone();
                }
            }
        }
    }
    Vec::new()
}

// ---------------------------------------------------------------- artifact

#[derive(Debug, Clone)]
struct LoadedClass {
    path: String,
    class: ClassFile,
}

struct Artifact {
    classes: Vec<LoadedClass>,
}

fn collect_class_files(root: &Path) -> Result<Vec<PathBuf>, String> {
    let mut out = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let entries = fs::read_dir(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        for entry in entries {
            let entry = entry.map_err(|e| e.to_string())?;
            let p = entry.path();
            if p.is_dir() {
                stack.push(p);
            } else if p
                .extension()
                .and_then(|e| e.to_str())
                .map(|e| e.eq_ignore_ascii_case("class"))
                .unwrap_or(false)
            {
                out.push(p);
            }
        }
    }
    out.sort();
    Ok(out)
}

fn load_artifact(path: &Path) -> Result<Artifact, String> {
    if path.is_dir() {
        let files = collect_class_files(path)?;
        let mut classes = Vec::new();
        for f in files {
            let data = fs::read(&f).map_err(|e| format!("{}: {e}", f.display()))?;
            if let Ok(cf) = ClassFile::parse(&data) {
                let rel = f
                    .strip_prefix(path)
                    .unwrap_or(&f)
                    .to_string_lossy()
                    .replace('\\', "/");
                classes.push(LoadedClass {
                    path: rel,
                    class: cf,
                });
            }
        }
        Ok(Artifact { classes })
    } else {
        let mut archive = ZipArchive::open(path).map_err(|e| e.to_string())?;
        let entries = archive.entries().to_vec();
        let mut classes = Vec::new();
        for (i, e) in entries.iter().enumerate() {
            if !e.is_class() {
                continue;
            }
            let data = match archive.read_index(i) {
                Ok(d) => d,
                Err(_) => continue,
            };
            if let Ok(cf) = ClassFile::parse(&data) {
                classes.push(LoadedClass {
                    path: e.name.clone(),
                    class: cf,
                });
            }
        }
        Ok(Artifact { classes })
    }
}

fn find_class<'a>(art: &'a Artifact, name: &str) -> Option<&'a LoadedClass> {
    let norm = name.replace('/', ".");
    art.classes.iter().find(|c| c.class.name == norm)
}

// ---------------------------------------------------------------- result

#[derive(Debug, Clone)]
struct ClaimResult {
    id: String,
    kind: String,
    status: String, // PASS / FAIL / UNKNOWN
    evidence: Vec<String>,
    reason: Option<String>,
}

fn result(id: String, kind: String, status: &str, evidence: Vec<String>, reason: Option<String>) -> ClaimResult {
    ClaimResult {
        id,
        kind,
        status: status.to_string(),
        evidence,
        reason,
    }
}

// ---------------------------------------------------------------- evaluation

fn evaluate_claim(
    claim: &Json,
    default_artifact_path: &Path,
    artifacts: &mut HashMap<PathBuf, Artifact>,
) -> ClaimResult {
    let id = get_str(claim, "id").unwrap_or_default();
    let kind = get_str(claim, "kind").unwrap_or_default();
    let owner = get_str(claim, "owner");
    let name = get_str(claim, "name");
    let desc = get_str(claim, "desc");
    let value = get_str(claim, "value");
    let jar_override = get_str(claim, "jar");

    let allowed = ["class", "method", "field", "string", "constant", "extends", "implements"];
    if !allowed.contains(&kind.as_str()) {
        return result(
            id,
            kind,
            "UNKNOWN",
            vec![],
            Some("malformed claim: unknown kind".to_string()),
        );
    }

    // resolve artifact
    let art_path = match &jar_override {
        Some(p) => PathBuf::from(p),
        None => default_artifact_path.to_path_buf(),
    };
    if !artifacts.contains_key(&art_path) {
        match load_artifact(&art_path) {
            Ok(a) => {
                artifacts.insert(art_path.clone(), a);
            }
            Err(e) => {
                return result(
                    id,
                    kind,
                    "UNKNOWN",
                    vec![],
                    Some(format!("artifact load failed: {e}")),
                );
            }
        }
    }
    let artifact = artifacts.get(&art_path).unwrap();

    match kind.as_str() {
        "class" => {
            let owner = match owner {
                Some(o) => o,
                None => {
                    return result(id, kind, "UNKNOWN", vec![], Some("malformed claim: missing owner".to_string()));
                }
            };
            match find_class(artifact, &owner) {
                Some(c) => result(
                    id,
                    kind,
                    "PASS",
                    vec![format!("{}: class {}", c.path, owner)],
                    None,
                ),
                None => result(
                    id,
                    kind,
                    "FAIL",
                    vec![],
                    Some(format!("class not found: {owner}")),
                ),
            }
        }
        "method" => {
            let owner = match owner {
                Some(o) => o,
                None => {
                    return result(id, kind, "UNKNOWN", vec![], Some("malformed claim: missing owner".to_string()));
                }
            };
            let mname = match name {
                Some(n) => n,
                None => {
                    return result(id, kind, "UNKNOWN", vec![], Some("malformed claim: missing name".to_string()));
                }
            };
            let cls = match find_class(artifact, &owner) {
                Some(c) => c,
                None => {
                    return result(id, kind, "FAIL", vec![], Some(format!("class not found: {owner}")));
                }
            };
            // find methods
            let mut matches = Vec::new();
            let mut name_exists_diff_desc = false;
            for (mi, m) in cls.class.methods.iter().enumerate() {
                if m.name != mname {
                    continue;
                }
                if let Some(d) = &desc {
                    if m.descriptor == *d {
                        matches.push((mi, m));
                    } else {
                        name_exists_diff_desc = true;
                    }
                } else {
                    matches.push((mi, m));
                }
            }
            if !matches.is_empty() {
                let (mi, m) = matches[0];
                result(
                    id,
                    kind,
                    "PASS",
                    vec![format!(
                        "{}: method #{} {}{}",
                        cls.path, mi, m.name, m.descriptor
                    )],
                    None,
                )
            } else if name_exists_diff_desc {
                result(
                    id,
                    kind,
                    "FAIL",
                    vec![],
                    Some(format!(
                        "descriptor mismatch for method {} in {}",
                        mname, owner
                    )),
                )
            } else {
                result(
                    id,
                    kind,
                    "FAIL",
                    vec![],
                    Some(format!("method not found: {} in {}", mname, owner)),
                )
            }
        }
        "field" => {
            let owner = match owner {
                Some(o) => o,
                None => {
                    return result(id, kind, "UNKNOWN", vec![], Some("malformed claim: missing owner".to_string()));
                }
            };
            let fname = match name {
                Some(n) => n,
                None => {
                    return result(id, kind, "UNKNOWN", vec![], Some("malformed claim: missing name".to_string()));
                }
            };
            let cls = match find_class(artifact, &owner) {
                Some(c) => c,
                None => {
                    return result(id, kind, "FAIL", vec![], Some(format!("class not found: {owner}")));
                }
            };
            let mut matches = Vec::new();
            let mut name_exists_diff_desc = false;
            for (fi, f) in cls.class.fields.iter().enumerate() {
                if f.name != fname {
                    continue;
                }
                if let Some(d) = &desc {
                    if f.descriptor == *d {
                        matches.push((fi, f));
                    } else {
                        name_exists_diff_desc = true;
                    }
                } else {
                    matches.push((fi, f));
                }
            }
            if !matches.is_empty() {
                let (fi, f) = matches[0];
                result(
                    id,
                    kind,
                    "PASS",
                    vec![format!(
                        "{}: field #{} {}{}",
                        cls.path, fi, f.name, f.descriptor
                    )],
                    None,
                )
            } else if name_exists_diff_desc {
                result(
                    id,
                    kind,
                    "FAIL",
                    vec![],
                    Some(format!("descriptor mismatch for field {} in {}", fname, owner)),
                )
            } else {
                result(
                    id,
                    kind,
                    "FAIL",
                    vec![],
                    Some(format!("field not found: {} in {}", fname, owner)),
                )
            }
        }
        "extends" => {
            let owner = match owner {
                Some(o) => o,
                None => {
                    return result(id, kind, "UNKNOWN", vec![], Some("malformed claim: missing owner".to_string()));
                }
            };
            let tname = name.or(value).unwrap_or_default();
            if tname.is_empty() {
                return result(id, kind, "UNKNOWN", vec![], Some("malformed claim: missing type name".to_string()));
            }
            let cls = match find_class(artifact, &owner) {
                Some(c) => c,
                None => {
                    return result(id, kind, "FAIL", vec![], Some(format!("class not found: {owner}")));
                }
            };
            if cls.class.super_name.as_deref() == Some(tname.as_str()) {
                result(
                    id,
                    kind,
                    "PASS",
                    vec![format!("{}: extends {}", cls.path, tname)],
                    None,
                )
            } else {
                result(
                    id,
                    kind,
                    "FAIL",
                    vec![],
                    Some(format!(
                        "{} does not extend {} (super={:?})",
                        owner, tname, cls.class.super_name
                    )),
                )
            }
        }
        "implements" => {
            let owner = match owner {
                Some(o) => o,
                None => {
                    return result(id, kind, "UNKNOWN", vec![], Some("malformed claim: missing owner".to_string()));
                }
            };
            let tname = name.or(value).unwrap_or_default();
            if tname.is_empty() {
                return result(id, kind, "UNKNOWN", vec![], Some("malformed claim: missing type name".to_string()));
            }
            let cls = match find_class(artifact, &owner) {
                Some(c) => c,
                None => {
                    return result(id, kind, "FAIL", vec![], Some(format!("class not found: {owner}")));
                }
            };
            if cls.class.interfaces.iter().any(|i| i == &tname) {
                result(
                    id,
                    kind,
                    "PASS",
                    vec![format!("{}: implements {}", cls.path, tname)],
                    None,
                )
            } else {
                result(
                    id,
                    kind,
                    "FAIL",
                    vec![],
                    Some(format!("{} does not implement {}", owner, tname)),
                )
            }
        }
        "string" => {
            let needle = value.or(name).unwrap_or_default();
            if needle.is_empty() {
                return result(id, kind, "UNKNOWN", vec![], Some("malformed claim: missing string value".to_string()));
            }
            // owner optional: if present restrict, else any class
            let mut found: Option<(String, usize)> = None;
            let classes_to_search: Vec<&LoadedClass> = if let Some(o) = &owner {
                match find_class(artifact, o) {
                    Some(c) => vec![c],
                    None => {
                        return result(id, kind, "FAIL", vec![], Some(format!("class not found: {o}")));
                    }
                }
            } else {
                artifact.classes.iter().collect()
            };
            for c in classes_to_search {
                // search constant pool for a matching string
                for (idx, slot) in c.class.pool.slots().iter().enumerate() {
                    match slot {
                        Some(CpEntry::Utf8(s)) if s == &needle => {
                            found = Some((c.path.clone(), idx));
                            break;
                        }
                        Some(CpEntry::String(si)) => {
                            if c.class.pool.string_value(*si).map(|s| s == needle).unwrap_or(false) {
                                // record the String entry index
                                found = Some((c.path.clone(), idx));
                                break;
                            }
                        }
                        _ => {}
                    }
                }
                if found.is_some() {
                    break;
                }
            }
            if let Some((path, idx)) = found {
                result(
                    id,
                    kind,
                    "PASS",
                    vec![format!("{path}: string constant #{} {:?}", idx, needle)],
                    None,
                )
            } else {
                result(
                    id,
                    kind,
                    "FAIL",
                    vec![],
                    Some(format!("string constant not found: {:?}", needle)),
                )
            }
        }
        "constant" => {
            let owner = match owner {
                Some(o) => o,
                None => {
                    return result(id, kind, "UNKNOWN", vec![], Some("malformed claim: missing owner".to_string()));
                }
            };
            let mname = match name {
                Some(n) => n,
                None => {
                    return result(id, kind, "UNKNOWN", vec![], Some("malformed claim: missing method name".to_string()));
                }
            };
            let needle = match value {
                Some(v) => v,
                None => {
                    return result(id, kind, "UNKNOWN", vec![], Some("malformed claim: missing value".to_string()));
                }
            };
            let cls = match find_class(artifact, &owner) {
                Some(c) => c,
                None => {
                    return result(id, kind, "FAIL", vec![], Some(format!("class not found: {owner}")));
                }
            };
            // find method (by name, desc optional)
            let mut method_opt = None;
            for m in &cls.class.methods {
                if m.name == mname && desc.as_ref().map(|d| d == &m.descriptor).unwrap_or(true) {
                    method_opt = Some(m);
                    break;
                }
            }
            let method = match method_opt {
                Some(m) => m,
                None => {
                    return result(id, kind, "FAIL", vec![], Some(format!("method not found: {} in {}", mname, owner)));
                }
            };
            let code = match &method.code {
                Some(c) => c,
                None => {
                    return result(
                        id,
                        kind,
                        "UNKNOWN",
                        vec![],
                        Some(format!("method {} has no code (best effort unavailable)", mname)),
                    );
                }
            };

            let target = parse_number(&needle);
            if target.is_none() {
                return result(
                    id,
                    kind,
                    "UNKNOWN",
                    vec![],
                    Some(format!("cannot parse numeric value: {}", needle)),
                );
            }
            let target = target.unwrap();

            // scan instructions
            let mut found_loc: Option<String> = None;
            for insn in &code.instructions {
                if constant_insn_matches(insn, &cls.class.pool, &target) {
                    found_loc = Some(format!(
                        "{}: method {} insn @{}",
                        cls.path, mname, insn.offset
                    ));
                    break;
                }
            }
            if let Some(loc) = found_loc {
                result(id, kind, "PASS", vec![loc], None)
            } else {
                result(
                    id,
                    kind,
                    "FAIL",
                    vec![],
                    Some(format!("numeric constant not found in {}: {}", mname, needle)),
                )
            }
        }
        _ => result(id, kind, "UNKNOWN", vec![], Some("unhandled kind".to_string())),
    }
}

#[derive(Debug, Clone)]
enum Num {
    Int(i64),
    Float(f64),
}

fn parse_number(s: &str) -> Option<Num> {
    let s = s.trim();
    let low = s.to_lowercase();
    // strip suffix
    let core = low.trim_end_matches(|c: char| c == 'l' || c == 'f' || c == 'd');
    if core.contains('.') || core.contains('e') {
        core.parse::<f64>().ok().map(Num::Float)
    } else {
        // try int
        if let Ok(v) = core.parse::<i64>() {
            Some(Num::Int(v))
        } else if let Ok(v) = core.parse::<f64>() {
            Some(Num::Float(v))
        } else {
            None
        }
    }
}

fn constant_insn_matches(insn: &crate::bytecode::Insn, pool: &ConstantPool, target: &Num) -> bool {
    use crate::bytecode::Operand;
    match &insn.operand {
        Operand::S1(v) if insn.mnemonic == "bipush" => {
            if let Num::Int(t) = target {
                i64::from(*v) == *t
            } else {
                false
            }
        }
        Operand::S2(v) if insn.mnemonic == "sipush" => {
            if let Num::Int(t) = target {
                i64::from(*v) == *t
            } else {
                false
            }
        }
        Operand::U2(idx) if insn.mnemonic == "ldc" || insn.mnemonic == "ldc_w" || insn.mnemonic == "ldc2_w" => {
            match pool.get(*idx) {
                Some(CpEntry::Integer(v)) => matches!(target, Num::Int(t) if i64::from(*v) == *t),
                Some(CpEntry::Float(v)) => matches!(target, Num::Float(t) if (v.to_bits() as i64) == t.to_bits() as i64 || (*v as f64 - *t).abs() < f64::EPSILON),
                Some(CpEntry::Long(v)) => matches!(target, Num::Int(t) if *v == *t),
                Some(CpEntry::Double(v)) => matches!(target, Num::Float(t) if (v.to_bits() as i64) == t.to_bits() as i64 || (*v - *t).abs() < f64::EPSILON),
                _ => false,
            }
        }
        Operand::None => {
            // iconst/lconst/fconst/dconst
            let v = match insn.mnemonic {
                "iconst_m1" => Some(Num::Int(-1)),
                "iconst_0" => Some(Num::Int(0)),
                "iconst_1" => Some(Num::Int(1)),
                "iconst_2" => Some(Num::Int(2)),
                "iconst_3" => Some(Num::Int(3)),
                "iconst_4" => Some(Num::Int(4)),
                "iconst_5" => Some(Num::Int(5)),
                "lconst_0" => Some(Num::Int(0)),
                "lconst_1" => Some(Num::Int(1)),
                "fconst_0" => Some(Num::Float(0.0)),
                "fconst_1" => Some(Num::Float(1.0)),
                "fconst_2" => Some(Num::Float(2.0)),
                "dconst_0" => Some(Num::Float(0.0)),
                "dconst_1" => Some(Num::Float(1.0)),
                _ => None,
            };
            match (v, target) {
                (Some(Num::Int(a)), Num::Int(b)) => a == *b,
                (Some(Num::Float(a)), Num::Float(b)) => (a - b).abs() < f64::EPSILON,
                _ => false,
            }
        }
        _ => false,
    }
}

// ---------------------------------------------------------------- CLI

pub fn run_cli(raw: &[String]) -> Result<(), String> {
    // parse args
    let mut positional = Vec::new();
    let mut json = false;
    let mut limit: Option<usize> = None;
    let mut i = 0;
    while i < raw.len() {
        if raw[i] == "--json" {
            json = true;
            i += 1;
        } else if raw[i] == "--limit" {
            if i + 1 >= raw.len() {
                return Err("--limit needs a value".to_string());
            }
            limit = raw[i + 1].parse().ok();
            if limit.is_none() {
                return Err(format!("bad --limit value {}", raw[i + 1]));
            }
            i += 2;
        } else {
            positional.push(raw[i].clone());
            i += 1;
        }
    }
    if positional.len() < 2 {
        return Err("usage: ojbs-decomp verify <jar|dir> <claims.json> [--json] [--limit N]".to_string());
    }
    let artifact_path = PathBuf::from(&positional[0]);
    let claims_path = PathBuf::from(&positional[1]);

    let claims_text = fs::read_to_string(&claims_path)
        .map_err(|e| format!("{}: {e}", claims_path.display()))?;
    let root = parse_json(&claims_text).map_err(|e| format!("claims parse error: {e}"))?;
    let claims = get_obj_list(&root, "claims");

    let mut artifacts: HashMap<PathBuf, Artifact> = HashMap::new();
    match load_artifact(&artifact_path) {
        Ok(a) => { artifacts.insert(artifact_path.clone(), a); }
        Err(e) => return Err(format!("{}: {e}", artifact_path.display())),
    }
    let mut results: Vec<ClaimResult> = Vec::new();
    let mut processed = 0usize;
    let lim = limit.unwrap_or(usize::MAX);
    for c in claims {
        if processed >= lim {
            break;
        }
        processed += 1;
        let r = evaluate_claim(&c, &artifact_path, &mut artifacts);
        results.push(r);
    }

    let pass = results.iter().filter(|r| r.status == "PASS").count();
    let fail = results.iter().filter(|r| r.status == "FAIL").count();
    let unknown = results.iter().filter(|r| r.status == "UNKNOWN").count();

    if json {
        // stdout: JSON array of results
        let mut out = String::from("[");
        for (p, r) in results.iter().enumerate() {
            if p > 0 {
                out.push(',');
            }
            out.push_str(&format!(
                "{{\"id\":{},\"kind\":{},\"status\":{},\"evidence\":{},\"reason\":{}}}",
                json_string(&r.id),
                json_string(&r.kind),
                json_string(&r.status),
                {
                    let mut a = String::from("[");
                    for (q, e) in r.evidence.iter().enumerate() {
                        if q > 0 {
                            a.push(',');
                        }
                        a.push_str(&json_string(e));
                    }
                    a.push(']');
                    a
                },
                match &r.reason {
                    Some(s) => json_string(s),
                    None => "null".to_string(),
                }
            ));
        }
        out.push_str("]\n");
        print!("{out}");
        eprintln!("summary: {pass} pass, {fail} fail, {unknown} unknown ({} total)", results.len());
    } else {
        for r in &results {
            println!(
                "{} {} ({})",
                r.status, r.id, r.kind
            );
            for ev in &r.evidence {
                println!("  evidence: {ev}");
            }
            if let Some(reason) = &r.reason {
                println!("  reason: {reason}");
            }
        }
        println!(
            "summary: {pass} pass, {fail} fail, {unknown} unknown ({} total)",
            results.len()
        );
    }

    if fail > 0 {
        Err(format!("{fail} claims failed"))
    } else {
        Ok(())
    }
}

fn json_string(v: &str) -> String {
    format!("\"{}\"", json_escape(v))
}
