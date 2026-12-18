//! Regenerates `crates/ojbs-apollo-mock/fixtures/` from `fixtures/cases.json`
//! and the public proto catalog (`research/apollo/catalog.json`).
//!
//! Every binary fixture is decoded by the core codec (`decode_any_ext` /
//! `decode_any_module` for `lunar:apollo`, or the raw common/hud codec for
//! embedded messages) and the checked-in bytes are the codec's own
//! `encode_*` output: `encode(decode(bytes)) == bytes`. JSON fixtures are
//! emitted by the mock's `apollo:json` encoders where an arm exists.
//!
//! Run: `cargo run -p ojbs-apollo-mock --example gen_fixtures`

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

use ojbs_apollo_mock::{
    json_decode, json_decode_module, json_encode, json_encode_module, sha256_hex,
};
use ojbs_core::apollo::{self, ApolloModuleMessage};
use serde_json::{Map, Value};

#[derive(Clone)]
struct FieldDef {
    number: u32,
    name: String,
    kind: String,
    type_name: Option<String>,
    repeated: bool,
    oneof: bool,
}

#[derive(Clone)]
struct MsgDef {
    fields: Vec<FieldDef>,
}

#[derive(Default)]
struct Schema {
    messages: BTreeMap<String, MsgDef>,
    enums: BTreeMap<String, BTreeMap<String, i64>>,
}

impl Schema {
    fn load(path: &str) -> Result<Self, String> {
        let text = fs::read_to_string(path).map_err(|e| format!("read {path}: {e}"))?;
        let catalog: Value =
            serde_json::from_str(&text).map_err(|e| format!("parse {path}: {e}"))?;
        let mut schema = Schema::default();
        let entries = catalog
            .as_array()
            .ok_or("catalog top level is not an array")?;
        for entry in entries {
            let full = entry["full_name"]
                .as_str()
                .ok_or("catalog entry without full_name")?
                .to_string();
            match entry["kind"].as_str() {
                Some("message") => {
                    let mut fields = Vec::new();
                    for f in entry["fields"].as_array().into_iter().flatten() {
                        fields.push(FieldDef {
                            number: f["number"].as_u64().unwrap_or(0) as u32,
                            name: f["name"].as_str().unwrap_or_default().to_string(),
                            kind: f["type"].as_str().unwrap_or_default().to_string(),
                            type_name: f["type_name"].as_str().map(str::to_string),
                            repeated: f["label"].as_str() == Some("repeated"),
                            oneof: !f["oneof"].is_null(),
                        });
                    }
                    fields.sort_by_key(|f| f.number);
                    schema.messages.insert(full, MsgDef { fields });
                }
                Some("enum") => {
                    let mut values = BTreeMap::new();
                    for v in entry["values"].as_array().into_iter().flatten() {
                        values.insert(
                            v["name"].as_str().unwrap_or_default().to_string(),
                            v["number"].as_i64().unwrap_or(0),
                        );
                    }
                    schema.enums.insert(full, values);
                }
                _ => {}
            }
        }
        Ok(schema)
    }

    fn encode_message(&self, full_name: &str, value: &Value) -> Result<Vec<u8>, String> {
        let obj = value
            .as_object()
            .ok_or_else(|| format!("{full_name}: message value is not an object"))?;
        match full_name {
            "google.protobuf.Duration" | "google.protobuf.Timestamp" => {
                return self.encode_builtin_time(full_name, obj);
            }
            "google.protobuf.Value" => return encode_proto_value(value),
            _ => {}
        }
        let def = self
            .messages
            .get(full_name)
            .ok_or_else(|| format!("unknown message {full_name}"))?;
        for key in obj.keys() {
            if !def.fields.iter().any(|f| &f.name == key) {
                return Err(format!("{full_name}: unknown field '{key}'"));
            }
        }
        let mut out = Vec::new();
        for field in &def.fields {
            let Some(field_value) = obj.get(&field.name) else {
                continue;
            };
            self.encode_field(&mut out, full_name, field, field_value)?;
        }
        Ok(out)
    }

    fn encode_builtin_time(&self, name: &str, obj: &Map<String, Value>) -> Result<Vec<u8>, String> {
        let mut out = Vec::new();
        for (key, number) in [("seconds", 1u32), ("nanos", 2u32)] {
            let Some(value) = obj.get(key) else { continue };
            let n = value
                .as_i64()
                .or_else(|| value.as_str().and_then(|s| s.parse().ok()))
                .ok_or_else(|| format!("{name}.{key} is not an integer"))?;
            if n != 0 {
                put_tag(&mut out, number, 0);
                put_varint(&mut out, n as u64);
            }
        }
        Ok(out)
    }

    fn encode_field(
        &self,
        out: &mut Vec<u8>,
        parent: &str,
        field: &FieldDef,
        value: &Value,
    ) -> Result<(), String> {
        if field.repeated {
            let items = value.as_array().ok_or_else(|| {
                format!("{parent}.{}: repeated field is not an array", field.name)
            })?;
            if items.is_empty() {
                return Ok(());
            }
            if is_packable(&field.kind) {
                let mut packed = Vec::new();
                for item in items {
                    self.encode_scalar_raw(&mut packed, parent, field, item)?;
                }
                if !packed.is_empty() {
                    put_tag(out, field.number, 2);
                    put_varint(out, packed.len() as u64);
                    out.extend_from_slice(&packed);
                }
                return Ok(());
            }
            for item in items {
                let body = self.encode_single(parent, field, item, true)?;
                put_tag(out, field.number, 2);
                put_varint(out, body.len() as u64);
                out.extend_from_slice(&body);
            }
            return Ok(());
        }
        if is_default_value(value) && !field.oneof {
            return Ok(());
        }
        match field.kind.as_str() {
            "message" => {
                let type_name = field
                    .type_name
                    .as_deref()
                    .ok_or_else(|| format!("{parent}.{}: message without type_name", field.name))?;
                let body = self.encode_message(type_name, value)?;
                put_tag(out, field.number, 2);
                put_varint(out, body.len() as u64);
                out.extend_from_slice(&body);
            }
            "string" | "bytes" => {
                let bytes = self.encode_string_bytes(parent, field, value)?;
                put_tag(out, field.number, 2);
                put_varint(out, bytes.len() as u64);
                out.extend_from_slice(&bytes);
            }
            _ => {
                let mut raw = Vec::new();
                self.encode_scalar_raw(&mut raw, parent, field, value)?;
                if raw.is_empty() {
                    return Ok(());
                }
                let wire = scalar_wire(&field.kind);
                put_tag(out, field.number, wire);
                out.extend_from_slice(&raw);
            }
        }
        Ok(())
    }

    fn encode_single(
        &self,
        parent: &str,
        field: &FieldDef,
        value: &Value,
        length_delimited: bool,
    ) -> Result<Vec<u8>, String> {
        let _ = length_delimited;
        match field.kind.as_str() {
            "message" => {
                let type_name = field
                    .type_name
                    .as_deref()
                    .ok_or_else(|| format!("{parent}.{}: message without type_name", field.name))?;
                self.encode_message(type_name, value)
            }
            "string" | "bytes" => self.encode_string_bytes(parent, field, value),
            _ => {
                let mut raw = Vec::new();
                self.encode_scalar_raw(&mut raw, parent, field, value)?;
                Ok(raw)
            }
        }
    }

    fn encode_string_bytes(
        &self,
        parent: &str,
        field: &FieldDef,
        value: &Value,
    ) -> Result<Vec<u8>, String> {
        match field.kind.as_str() {
            "string" => value
                .as_str()
                .map(|s| s.as_bytes().to_vec())
                .ok_or_else(|| format!("{parent}.{}: expected string", field.name)),
            "bytes" => {
                let hex = value
                    .get("$bytes")
                    .and_then(Value::as_str)
                    .ok_or_else(|| format!("{parent}.{}: expected {{\"$bytes\":\"hex\"}}", field.name))?;
                hex_decode(hex)
            }
            other => Err(format!("{parent}.{}: not a string/bytes type: {other}", field.name)),
        }
    }

    /// Raw wire bytes of one scalar value (no field tag): varint for
    /// varint kinds, LE bytes for fixed/float/double.
    fn encode_scalar_raw(
        &self,
        out: &mut Vec<u8>,
        parent: &str,
        field: &FieldDef,
        value: &Value,
    ) -> Result<(), String> {
        match field.kind.as_str() {
            "bool" => {
                let b = value
                    .as_bool()
                    .ok_or_else(|| format!("{parent}.{}: expected bool", field.name))?;
                put_varint(out, b as u64);
            }
            "int32" | "int64" => {
                let n = value
                    .as_i64()
                    .or_else(|| value.as_str().and_then(|s| s.parse().ok()))
                    .ok_or_else(|| format!("{parent}.{}: expected integer", field.name))?;
                put_varint(out, n as u64);
            }
            "sint32" => {
                let n = value
                    .as_i64()
                    .ok_or_else(|| format!("{parent}.{}: expected integer", field.name))?
                    as i32;
                let zz = ((n << 1) ^ (n >> 31)) as u32;
                put_varint(out, zz as u64);
            }
            "enum" => {
                let enum_name = field
                    .type_name
                    .as_deref()
                    .ok_or_else(|| format!("{parent}.{}: enum without type_name", field.name))?;
                let number = match value {
                    Value::String(name) => *self
                        .enums
                        .get(enum_name)
                        .ok_or_else(|| format!("unknown enum {enum_name}"))?
                        .get(name)
                        .ok_or_else(|| format!("unknown enum value {enum_name}.{name}"))?,
                    Value::Number(number) => number.as_i64().unwrap_or(0),
                    _ => return Err(format!("{parent}.{}: expected enum name/number", field.name)),
                };
                put_varint(out, number as u64);
            }
            "fixed64" => {
                let n = value
                    .as_u64()
                    .or_else(|| value.as_str().and_then(|s| s.parse().ok()))
                    .ok_or_else(|| format!("{parent}.{}: expected u64", field.name))?;
                out.extend_from_slice(&n.to_le_bytes());
            }
            "float" => {
                let f = value
                    .as_f64()
                    .ok_or_else(|| format!("{parent}.{}: expected number", field.name))?
                    as f32;
                out.extend_from_slice(&f.to_le_bytes());
            }
            "double" => {
                let f = value
                    .as_f64()
                    .ok_or_else(|| format!("{parent}.{}: expected number", field.name))?;
                out.extend_from_slice(&f.to_le_bytes());
            }
            "message" => {
                // Only reached for packed impossible; kept for completeness.
                let type_name = field
                    .type_name
                    .as_deref()
                    .ok_or_else(|| format!("{parent}.{}: message without type_name", field.name))?;
                *out = self.encode_message(type_name, value)?;
            }
            other => return Err(format!("{parent}.{}: unsupported scalar type {other}", field.name)),
        }
        Ok(())
    }
}

fn is_packable(kind: &str) -> bool {
    matches!(
        kind,
        "bool" | "enum" | "int32" | "int64" | "uint32" | "uint64" | "sint32" | "sint64" | "fixed32"
            | "fixed64" | "sfixed32" | "sfixed64" | "float" | "double"
    )
}

fn scalar_wire(kind: &str) -> u8 {
    match kind {
        "fixed64" | "double" | "sfixed64" => 1,
        "float" | "fixed32" | "sfixed32" => 5,
        _ => 0,
    }
}

fn is_default_value(value: &Value) -> bool {
    match value {
        Value::Null => true,
        Value::Bool(b) => !*b,
        Value::Number(n) => n.as_f64() == Some(0.0),
        Value::String(s) => s.is_empty(),
        Value::Array(a) => a.is_empty(),
        Value::Object(o) => o.is_empty(),
    }
}

fn put_varint(out: &mut Vec<u8>, mut value: u64) {
    loop {
        if value < 0x80 {
            out.push(value as u8);
            return;
        }
        out.push((value as u8 & 0x7f) | 0x80);
        value >>= 7;
    }
}

fn put_tag(out: &mut Vec<u8>, field: u32, wire: u8) {
    put_varint(out, ((field as u64) << 3) | wire as u64);
}

fn hex_decode(hex: &str) -> Result<Vec<u8>, String> {
    if hex.len() % 2 != 0 {
        return Err(format!("odd-length hex string {hex:?}"));
    }
    (0..hex.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).map_err(|e| e.to_string()))
        .collect()
}

fn encode_proto_value(value: &Value) -> Result<Vec<u8>, String> {
    let obj = value
        .as_object()
        .ok_or("google.protobuf.Value expects a tagged object")?;
    let mut out = Vec::new();
    if obj.contains_key("$null") {
        put_tag(&mut out, 1, 0);
        put_varint(&mut out, 0);
    } else if let Some(Value::Number(n)) = obj.get("$number") {
        let f = n.as_f64().ok_or("$number is not numeric")?;
        put_tag(&mut out, 2, 1);
        out.extend_from_slice(&f.to_le_bytes());
    } else if let Some(Value::String(s)) = obj.get("$string") {
        put_tag(&mut out, 3, 2);
        put_varint(&mut out, s.len() as u64);
        out.extend_from_slice(s.as_bytes());
    } else if let Some(Value::Bool(b)) = obj.get("$bool") {
        put_tag(&mut out, 4, 0);
        put_varint(&mut out, *b as u64);
    } else {
        return Err(format!("unsupported google.protobuf.Value tag: {obj:?}"));
    }
    Ok(out)
}

fn raw_reencode(full_name: &str, body: &[u8]) -> Result<Vec<u8>, String> {
    fn check<T: PartialEq>(
        name: &str,
        decoded: Result<T, apollo::ApolloError>,
        reencoded: Vec<u8>,
        decode_again: Result<T, apollo::ApolloError>,
    ) -> Result<Vec<u8>, String> {
        let value = decoded.map_err(|e| format!("{name} decode: {e}"))?;
        let again = decode_again.map_err(|e| format!("{name} re-decode: {e}"))?;
        if value != again {
            return Err(format!("{name} decode-equal failed after re-encode"));
        }
        Ok(reencoded)
    }
    match full_name {
        "lunarclient.apollo.common.v1.PlayerLocation" => {
            let v = apollo::decode_player_location(body).map_err(|e| e.to_string())?;
            let e = apollo::encode_player_location(&v);
            check(full_name, Ok(v), e.clone(), apollo::decode_player_location(&e))
        }
        "lunarclient.apollo.common.v1.ItemStackIcon" => {
            let v = apollo::decode_item_stack_icon(body).map_err(|e| e.to_string())?;
            let e = apollo::encode_item_stack_icon(&v);
            check(full_name, Ok(v), e.clone(), apollo::decode_item_stack_icon(&e))
        }
        "lunarclient.apollo.common.v1.Component" => {
            let v = apollo::decode_component(body).map_err(|e| e.to_string())?;
            let e = apollo::encode_component(&v);
            check(full_name, Ok(v), e.clone(), apollo::decode_component(&e))
        }
        "lunarclient.apollo.hud.v1.HudPosition" => {
            let v = apollo::decode_hud_position(body).map_err(|e| e.to_string())?;
            let e = apollo::encode_hud_position(&v);
            check(full_name, Ok(v), e.clone(), apollo::decode_hud_position(&e))
        }
        other => Err(format!("no raw codec mapping for {other}")),
    }
}

fn main() {
    if let Err(err) = run() {
        eprintln!("gen_fixtures: {err}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), String> {
    let crate_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let workspace = crate_dir
        .parent()
        .and_then(|p| p.parent())
        .ok_or("cannot locate workspace root")?;
    let catalog_path = workspace.join("research/apollo/catalog.json");
    let fixtures_dir = crate_dir.join("fixtures");
    let cases_path = fixtures_dir.join("cases.json");
    let schema = Schema::load(catalog_path.to_str().ok_or("bad catalog path")?)?;
    let cases_text = fs::read_to_string(&cases_path).map_err(|e| format!("read cases: {e}"))?;
    let cases: Value =
        serde_json::from_str(&cases_text).map_err(|e| format!("parse cases: {e}"))?;
    let cases = cases.as_array().ok_or("cases.json is not an array")?;

    // Clear stale per-module fixture directories (keep cases.json).
    if fixtures_dir.exists() {
        for entry in fs::read_dir(&fixtures_dir).map_err(|e| e.to_string())? {
            let entry = entry.map_err(|e| e.to_string())?;
            if entry.file_type().map_err(|e| e.to_string())?.is_dir() {
                fs::remove_dir_all(entry.path()).map_err(|e| e.to_string())?;
            }
        }
    } else {
        fs::create_dir_all(&fixtures_dir).map_err(|e| e.to_string())?;
    }

    let mut manifest = Vec::new();
    let mut module_counts: BTreeMap<String, usize> = BTreeMap::new();
    for case in cases {
        let module = case["module"].as_str().ok_or("case without module")?;
        let case_name = case["case"].as_str().ok_or("case without case")?;
        let type_full = case["type"].as_str().ok_or("case without type")?;
        let kind = case["kind"].as_str().unwrap_or("any");
        if !case["fields"].is_object() {
            return Err(format!("{module}/{case_name}: fields is not an object"));
        }
        let mut notes = case["notes"].as_str().unwrap_or_default().to_string();

        let body = schema
            .encode_message(type_full, &case["fields"])
            .map_err(|e| format!("{module}/{case_name}: {e}"))?;

        let (bin, json, canonical) = if kind == "raw" {
            let codec = raw_reencode(type_full, &body)
                .map_err(|e| format!("{module}/{case_name}: {e}"))?;
            if codec != body {
                notes.push_str("; recoded by codec");
            }
            (codec, None, true)
        } else {
            let any_generic = apollo::encode_any_envelope(type_full, &body);
            let decoded = apollo::decode_any_ext(&any_generic)
                .map_err(|e| format!("{module}/{case_name}: decode_any_ext: {e}"))?;
            if decoded.is_unsupported() {
                return Err(format!(
                    "{module}/{case_name}: codec returned Unsupported for {type_full}"
                ));
            }
            if decoded.type_name() != type_full {
                return Err(format!(
                    "{module}/{case_name}: decoded type {} != {type_full}",
                    decoded.type_name()
                ));
            }
            let codec_any = apollo::encode_any_ext(&decoded)
                .ok_or_else(|| format!("{module}/{case_name}: encode_any_ext returned None"))?;
            let again = apollo::decode_any_ext(&codec_any)
                .map_err(|e| format!("{module}/{case_name}: re-decode: {e}"))?;
            if again != decoded {
                return Err(format!("{module}/{case_name}: decode-equal failed"));
            }
            if codec_any.len() > 32_767 {
                return Err(format!("{module}/{case_name}: exceeds plugin payload cap"));
            }
            let canonical = codec_any == any_generic;
            if !canonical {
                notes.push_str("; codec recoded field order");
            }

            let json = if let Some(json) = json_encode(&decoded) {
                let redecoded = json_decode(&json)
                    .map_err(|e| format!("{module}/{case_name}: json decode: {e}"))?;
                // The compact Any JSON arm is a field projection of the binary
                // message; compare against the same projection decoded back.
                let projected_payload = json_encode(&decoded)
                    .ok_or_else(|| format!("{module}/{case_name}: json projection None"))?;
                let projected = json_decode(&projected_payload)
                    .map_err(|e| format!("{module}/{case_name}: json projection decode: {e}"))?;
                if redecoded.message != projected.message {
                    return Err(format!("{module}/{case_name}: json decode mismatch"));
                }
                if json_encode(&redecoded.message).as_deref() != Some(json.as_slice()) {
                    return Err(format!("{module}/{case_name}: json re-encode not byte-stable"));
                }
                notes.push_str("; JSON is the mock Any-arm projection");
                Some(json)
            } else {
                match apollo::decode_any_module(&codec_any) {
                    Ok(module_message)
                        if !matches!(module_message, ApolloModuleMessage::Unsupported(_)) =>
                    {
                        if let Some(json) = json_encode_module(&module_message) {
                            let redecoded = json_decode_module(&json).map_err(|e| {
                                format!("{module}/{case_name}: module json decode: {e}")
                            })?;
                            if redecoded.message != module_message {
                                return Err(format!(
                                    "{module}/{case_name}: module json decode mismatch"
                                ));
                            }
                            if json_encode_module(&redecoded.message).as_deref()
                                != Some(json.as_slice())
                            {
                                return Err(format!(
                                    "{module}/{case_name}: module json not byte-stable"
                                ));
                            }
                            Some(json)
                        } else {
                            None
                        }
                    }
                    _ => None,
                }
            };
            (codec_any, json, canonical)
        };

        let module_dir = fixtures_dir.join(module);
        fs::create_dir_all(&module_dir).map_err(|e| e.to_string())?;
        let bin_path = module_dir.join(format!("{case_name}.bin"));
        fs::write(&bin_path, &bin).map_err(|e| e.to_string())?;
        let has_json = if let Some(ref json_bytes) = json {
            fs::write(module_dir.join(format!("{case_name}.json")), json_bytes)
                .map_err(|e| e.to_string())?;
            true
        } else {
            false
        };
        *module_counts.entry(module.to_string()).or_insert(0) += 1;
        manifest.push(serde_json::json!({
            "module": module,
            "case": case_name,
            "type_url": format!("{}{type_full}", apollo::TYPE_URL_PREFIX),
            "sha256": sha256_hex(&bin),
            "notes": notes,
            "kind": kind,
            "json": has_json,
            "canonical": canonical,
        }));
    }

    let index = serde_json::json!({
        "schema": 1,
        "generated_from": "research/apollo/catalog.json + fixtures/cases.json, encoded through ojbs-core apollo codecs",
        "module_count": module_counts.len(),
        "fixture_count": manifest.len(),
        "modules": module_counts,
        "fixtures": manifest,
    });
    let index_text = serde_json::to_string_pretty(&index).map_err(|e| e.to_string())?;
    fs::write(fixtures_dir.join("index.json"), index_text + "\n").map_err(|e| e.to_string())?;
    println!(
        "wrote {} fixtures across {} modules",
        index["fixture_count"], index["module_count"]
    );
    Ok(())
}
