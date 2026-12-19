//! Deterministic fuzz/property tests for the Apollo wire, the mock JSON path
//! and the mock server's Minecraft frame reader.
//!
//! Everything here is seeded and bounded: no external fuzzers, no new crates,
//! no randomness beyond the local SplitMix64 generator. The suite generates
//! random valid messages for all 38 Apollo families from the checked-in proto
//! catalog, encodes them through the core codecs, then mutates the wire bytes
//! (bit flips, truncations, length corruption, field reorder, huge repeated
//! counts) and asserts:
//!
//! - valid bytes decode cleanly and round-trip through the encoder;
//! - mutated bytes either return a clean `ApolloError` or decode to a message
//!   whose re-encoding and re-decoding never panics;
//! - the same properties hold through the `apollo:json` mock path for every
//!   family that has a JSON arm;
//! - random bytes into the mock server's frame reader (`FrameCodec` /
//!   `read_frame`) never panic or hang.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::Cursor;
use std::path::Path;
use std::time::Instant;

use ojbs_apollo_mock::{
    handle_inbound, json_decode, json_decode_module, json_encode, json_encode_module,
    InboundAction, Session, CHANNEL, JSON_CHANNEL, MAX_JSON_BYTES, MAX_PLUGIN_PAYLOAD,
};
use ojbs_core::apollo::{self, ApolloAnyMessage, ApolloModuleMessage};
use ojbs_proto::frame::{read_frame, FrameCodec};
use serde::Deserialize;
use serde_json::Value;

const EXPECTED_MODULES: [&str; 38] = [
    "beam",
    "border",
    "button",
    "chat",
    "coloredfire",
    "common",
    "configurable",
    "cooldown",
    "cosmetic",
    "entity",
    "evnt",
    "glow",
    "heightlimit",
    "hologram",
    "hud",
    "inventory",
    "limb",
    "marker",
    "modsetting",
    "nametag",
    "nickhider",
    "notification",
    "packetenrichment",
    "paynow",
    "pingmarker",
    "player",
    "richpresence",
    "serverlink",
    "staffmod",
    "stopwatch",
    "team",
    "tebex",
    "title",
    "tntcountdown",
    "totemcounter",
    "transfer",
    "vignette",
    "waypoint",
];

/// Families with a mock/apollo:json arm (Any 6 + typed module 23).
const JSON_MODULES: [&str; 29] = [
    "beam",
    "button",
    "chat",
    "cooldown",
    "coloredfire",
    "entity",
    "glow",
    "heightlimit",
    "hologram",
    "inventory",
    "limb",
    "marker",
    "modsetting",
    "nametag",
    "nickhider",
    "notification",
    "paynow",
    "pingmarker",
    "richpresence",
    "serverlink",
    "stopwatch",
    "team",
    "tebex",
    "title",
    "tntcountdown",
    "totemcounter",
    "transfer",
    "vignette",
    "waypoint",
];

/// Raw common/hud messages (not wrapped in `google.protobuf.Any`).
const RAW_TYPES: [&str; 4] = [
    "lunarclient.apollo.common.v1.PlayerLocation",
    "lunarclient.apollo.common.v1.ItemStackIcon",
    "lunarclient.apollo.common.v1.Component",
    "lunarclient.apollo.hud.v1.HudPosition",
];

const GEN_DEPTH: u32 = 2;
const HUGE_REPEATED: usize = 16_385; // one past MAX_REPEATED_ITEMS

// ---------------------------------------------------------------------------------------------
// Seeded RNG (SplitMix64) — deterministic, no dependencies
// ---------------------------------------------------------------------------------------------

struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Self {
        Self(seed)
    }

    fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn below(&mut self, n: usize) -> usize {
        if n == 0 {
            0
        } else {
            (self.next_u64() % n as u64) as usize
        }
    }

    fn chance(&mut self, num: usize, den: usize) -> bool {
        self.below(den) < num
    }

    fn byte(&mut self) -> u8 {
        self.next_u64() as u8
    }

    fn bool(&mut self) -> bool {
        self.next_u64() & 1 == 1
    }
}

fn seed_for(text: &str, salt: u64) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325u64 ^ salt;
    for byte in text.as_bytes() {
        hash ^= *byte as u64;
        hash = hash.wrapping_mul(0x100_0000_01b3);
    }
    hash
}

// ---------------------------------------------------------------------------------------------
// Proto catalog schema
// ---------------------------------------------------------------------------------------------

#[derive(Debug, Deserialize)]
struct CatalogEntry {
    full_name: String,
    kind: String,
    #[serde(default)]
    fields: Vec<CatalogField>,
    #[serde(default)]
    values: Vec<CatalogEnumValue>,
    #[serde(default)]
    map_entry: bool,
}

#[derive(Debug, Deserialize)]
struct CatalogField {
    number: u32,
    name: String,
    #[serde(rename = "type")]
    kind: String,
    #[serde(default)]
    type_name: Option<String>,
    #[serde(default)]
    label: String,
    #[serde(default)]
    oneof: Option<String>,
}

#[derive(Debug, Deserialize)]
struct CatalogEnumValue {
    number: i64,
}

#[derive(Clone, Debug)]
struct FieldDef {
    number: u32,
    #[allow(dead_code)]
    name: String,
    kind: String,
    type_name: Option<String>,
    repeated: bool,
    oneof: Option<String>,
}

#[derive(Clone, Debug)]
struct MsgDef {
    fields: Vec<FieldDef>,
    #[allow(dead_code)]
    map_entry: bool,
}

#[derive(Default)]
struct Schema {
    messages: BTreeMap<String, MsgDef>,
    enums: BTreeMap<String, Vec<i64>>,
}

impl Schema {
    fn load() -> Self {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../research/apollo/catalog.json");
        let text = fs::read_to_string(&path)
            .unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
        let entries: Vec<CatalogEntry> =
            serde_json::from_str(&text).expect("research/apollo/catalog.json is valid JSON");
        let mut schema = Schema::default();
        for entry in entries {
            match entry.kind.as_str() {
                "message" => {
                    let mut fields: Vec<FieldDef> = entry
                        .fields
                        .into_iter()
                        .map(|f| FieldDef {
                            number: f.number,
                            name: f.name,
                            kind: f.kind,
                            type_name: f.type_name,
                            repeated: f.label == "repeated",
                            oneof: f.oneof,
                        })
                        .collect();
                    fields.sort_by_key(|f| f.number);
                    schema.messages.insert(
                        entry.full_name,
                        MsgDef {
                            fields,
                            map_entry: entry.map_entry,
                        },
                    );
                }
                "enum" => {
                    schema.enums.insert(
                        entry.full_name,
                        entry.values.into_iter().map(|v| v.number).collect(),
                    );
                }
                _ => {}
            }
        }
        schema
    }
}

fn family_of_type(type_name: &str) -> String {
    type_name
        .strip_prefix("lunarclient.apollo.")
        .and_then(|rest| rest.split('.').next())
        .unwrap_or("")
        .to_string()
}

fn is_packable(kind: &str) -> bool {
    matches!(
        kind,
        "bool"
            | "enum"
            | "int32"
            | "int64"
            | "uint32"
            | "uint64"
            | "sint32"
            | "sint64"
            | "fixed32"
            | "fixed64"
            | "sfixed32"
            | "sfixed64"
            | "float"
            | "double"
    )
}

fn scalar_wire(kind: &str) -> u8 {
    match kind {
        "fixed64" | "double" | "sfixed64" => 1,
        "float" | "fixed32" | "sfixed32" => 5,
        _ => 0,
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

fn zigzag32(n: i32) -> u32 {
    (((n as i64) << 1) ^ ((n >> 31) as i64)) as u32
}

// ---------------------------------------------------------------------------------------------
// Random valid message generator (schema-driven, bounded depth/counts)
// ---------------------------------------------------------------------------------------------

struct Generator<'a> {
    schema: &'a Schema,
    rng: Rng,
}

impl<'a> Generator<'a> {
    fn new(schema: &'a Schema, seed: u64) -> Self {
        Self {
            schema,
            rng: Rng::new(seed),
        }
    }

    fn rand_i32(&mut self) -> i32 {
        match self.rng.below(10) {
            0 => 0,
            1 => 1,
            2 => -1,
            3 => i32::MIN,
            4 => i32::MAX,
            5 => 127,
            6 => -128,
            _ => self.rng.next_u64() as i32,
        }
    }

    fn rand_i64(&mut self) -> i64 {
        match self.rng.below(8) {
            0 => 0,
            1 => 1,
            2 => -1,
            3 => i64::MIN,
            4 => i64::MAX,
            _ => self.rng.next_u64() as i64,
        }
    }

    fn rand_f32(&mut self) -> f32 {
        match self.rng.below(8) {
            0 => 1.0,
            1 => -1.0,
            2 => 0.5,
            3 => -12.75,
            4 => 1234.25,
            5 => 0.001,
            6 => f32::MIN_POSITIVE,
            _ => (self.rng.below(200_001) as f32 - 100_000.0) / 4.0,
        }
    }

    fn rand_f64(&mut self) -> f64 {
        match self.rng.below(8) {
            0 => 1.0,
            1 => -1.0,
            2 => 0.5,
            3 => -12.75,
            4 => 1234.25,
            5 => 0.001,
            6 => f64::MIN_POSITIVE,
            _ => (self.rng.below(200_001) as f64 - 100_000.0) / 4.0,
        }
    }

    fn rand_string(&mut self) -> String {
        const ALPHABET: &[u8] = b"abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789_-.:/{}[]\" ";
        let len = self.rng.below(11);
        let mut out = String::with_capacity(len);
        for _ in 0..len {
            out.push(ALPHABET[self.rng.below(ALPHABET.len())] as char);
        }
        out
    }

    fn rand_bytes(&mut self) -> Vec<u8> {
        let len = self.rng.below(11);
        (0..len).map(|_| self.rng.byte()).collect()
    }

    fn rand_enum(&mut self, field: &FieldDef) -> i64 {
        let values = field
            .type_name
            .as_deref()
            .and_then(|name| self.schema.enums.get(name));
        match values {
            Some(values) if !values.is_empty() && self.rng.chance(4, 5) => {
                values[self.rng.below(values.len())]
            }
            _ => match self.rng.below(6) {
                0 => 0,
                1 => 1,
                2 => 2,
                3 => -1,
                4 => 77,
                _ => self.rng.below(1000) as i64,
            },
        }
    }

    fn encode_scalar_raw(&mut self, out: &mut Vec<u8>, field: &FieldDef) {
        match field.kind.as_str() {
            "bool" => put_varint(out, self.rng.bool() as u64),
            "int32" => {
                let v = self.rand_i32();
                put_varint(out, v as i64 as u64);
            }
            "int64" => {
                let v = self.rand_i64();
                put_varint(out, v as u64);
            }
            "sint32" => {
                let v = self.rand_i32();
                put_varint(out, zigzag32(v) as u64);
            }
            "enum" => {
                let v = self.rand_enum(field);
                put_varint(out, v as u64);
            }
            "fixed64" => out.extend_from_slice(&self.rng.next_u64().to_le_bytes()),
            "float" => out.extend_from_slice(&self.rand_f32().to_le_bytes()),
            "double" => out.extend_from_slice(&self.rand_f64().to_le_bytes()),
            other => panic!("unsupported scalar kind {other} on field {}", field.name),
        }
    }

    fn encode_length_delimited(&mut self, field: &FieldDef, depth: u32) -> Vec<u8> {
        match field.kind.as_str() {
            "message" => {
                let type_name = field
                    .type_name
                    .as_deref()
                    .unwrap_or_else(|| panic!("message field {} without type_name", field.name));
                if depth >= GEN_DEPTH {
                    Vec::new()
                } else {
                    self.random_body(type_name, depth + 1)
                }
            }
            "string" => self.rand_string().into_bytes(),
            "bytes" => self.rand_bytes(),
            other => panic!("not length-delimited: {other} on field {}", field.name),
        }
    }

    fn random_body(&mut self, full_name: &str, depth: u32) -> Vec<u8> {
        match full_name {
            "google.protobuf.Duration" | "google.protobuf.Timestamp" => {
                let mut out = Vec::new();
                if self.rng.chance(3, 4) {
                    let seconds = self.rand_i64();
                    if seconds != 0 {
                        put_tag(&mut out, 1, 0);
                        put_varint(&mut out, seconds as u64);
                    }
                }
                if self.rng.chance(1, 2) {
                    let nanos = self.rand_i32();
                    if nanos != 0 {
                        put_tag(&mut out, 2, 0);
                        put_varint(&mut out, nanos as i64 as u64);
                    }
                }
                out
            }
            "google.protobuf.Value" => {
                let mut out = Vec::new();
                match self.rng.below(4) {
                    0 => {
                        put_tag(&mut out, 1, 0);
                        put_varint(&mut out, 0);
                    }
                    1 => {
                        put_tag(&mut out, 2, 1);
                        out.extend_from_slice(&self.rand_f64().to_le_bytes());
                    }
                    2 => {
                        let text = self.rand_string();
                        put_tag(&mut out, 3, 2);
                        put_varint(&mut out, text.len() as u64);
                        out.extend_from_slice(text.as_bytes());
                    }
                    _ => {
                        put_tag(&mut out, 4, 0);
                        put_varint(&mut out, self.rng.bool() as u64);
                    }
                }
                out
            }
            _ => {
                let schema = self.schema;
                let def = schema
                    .messages
                    .get(full_name)
                    .unwrap_or_else(|| panic!("catalog missing message {full_name}"));
                self.encode_message(def, depth)
            }
        }
    }

    fn encode_message(&mut self, def: &MsgDef, depth: u32) -> Vec<u8> {
        let mut groups: BTreeMap<String, Vec<usize>> = BTreeMap::new();
        for (index, field) in def.fields.iter().enumerate() {
            if let Some(group) = &field.oneof {
                groups.entry(group.clone()).or_default().push(index);
            }
        }
        let mut chosen: BTreeMap<String, usize> = BTreeMap::new();
        for (group, indices) in &groups {
            if self.rng.chance(3, 4) {
                let pick = indices[self.rng.below(indices.len())];
                chosen.insert(group.clone(), pick);
            }
        }

        let mut out = Vec::new();
        for (index, field) in def.fields.iter().enumerate() {
            if let Some(group) = &field.oneof {
                if chosen.get(group) != Some(&index) {
                    continue;
                }
                // Oneof presence: always emit the selected member, even at its default.
                match field.kind.as_str() {
                    "message" | "string" | "bytes" => {
                        let value = self.encode_length_delimited(field, depth);
                        put_tag(&mut out, field.number, 2);
                        put_varint(&mut out, value.len() as u64);
                        out.extend_from_slice(&value);
                    }
                    _ => {
                        let mut raw = Vec::new();
                        self.encode_scalar_raw(&mut raw, field);
                        put_tag(&mut out, field.number, scalar_wire(&field.kind));
                        out.extend_from_slice(&raw);
                    }
                }
                continue;
            }

            if field.repeated {
                let count = match self.rng.below(4) {
                    0 => 0,
                    1 | 2 => 1,
                    _ => 2,
                };
                if count == 0 {
                    continue;
                }
                if is_packable(&field.kind) {
                    let mut packed = Vec::new();
                    for _ in 0..count {
                        self.encode_scalar_raw(&mut packed, field);
                    }
                    put_tag(&mut out, field.number, 2);
                    put_varint(&mut out, packed.len() as u64);
                    out.extend_from_slice(&packed);
                } else {
                    for _ in 0..count {
                        let value = self.encode_length_delimited(field, depth);
                        put_tag(&mut out, field.number, 2);
                        put_varint(&mut out, value.len() as u64);
                        out.extend_from_slice(&value);
                    }
                }
                continue;
            }

            if field.kind == "message" {
                if self.rng.chance(2, 3) {
                    let value = self.encode_length_delimited(field, depth);
                    put_tag(&mut out, field.number, 2);
                    put_varint(&mut out, value.len() as u64);
                    out.extend_from_slice(&value);
                }
            } else if matches!(field.kind.as_str(), "string" | "bytes") {
                let value = self.encode_length_delimited(field, depth);
                if !value.is_empty() {
                    put_tag(&mut out, field.number, 2);
                    put_varint(&mut out, value.len() as u64);
                    out.extend_from_slice(&value);
                }
            } else {
                let mut raw = Vec::new();
                self.encode_scalar_raw(&mut raw, field);
                // Proto3 implicit presence: omit scalar defaults.
                if raw.iter().any(|&byte| byte != 0) {
                    put_tag(&mut out, field.number, scalar_wire(&field.kind));
                    out.extend_from_slice(&raw);
                }
            }
        }
        out
    }
}

// ---------------------------------------------------------------------------------------------
// Wire mutation helpers
// ---------------------------------------------------------------------------------------------

#[derive(Clone, Debug)]
struct Record {
    field: u32,
    wire: u8,
    start: usize,
    payload_start: usize,
    end: usize,
}

fn read_varint_at(bytes: &[u8], mut pos: usize) -> Option<(u64, usize)> {
    let mut value = 0u64;
    let mut shift = 0u32;
    while pos < bytes.len() && shift < 64 {
        let byte = bytes[pos];
        pos += 1;
        value |= ((byte & 0x7f) as u64) << shift;
        if byte & 0x80 == 0 {
            return Some((value, pos));
        }
        shift += 7;
    }
    None
}

fn split_records(bytes: &[u8]) -> Option<Vec<Record>> {
    let mut records = Vec::new();
    let mut pos = 0usize;
    while pos < bytes.len() {
        let start = pos;
        let (tag, tag_end) = read_varint_at(bytes, pos)?;
        let field = (tag >> 3) as u32;
        let wire = (tag & 7) as u8;
        if field == 0 {
            return None;
        }
        pos = tag_end;
        let payload_start;
        match wire {
            0 => {
                let (_, next) = read_varint_at(bytes, pos)?;
                payload_start = pos;
                pos = next;
            }
            1 => {
                payload_start = pos;
                pos = pos.checked_add(8)?;
                if pos > bytes.len() {
                    return None;
                }
            }
            2 => {
                let (len, next) = read_varint_at(bytes, pos)?;
                payload_start = next;
                let len = usize::try_from(len).ok()?;
                pos = next.checked_add(len)?;
                if pos > bytes.len() {
                    return None;
                }
            }
            5 => {
                payload_start = pos;
                pos = pos.checked_add(4)?;
                if pos > bytes.len() {
                    return None;
                }
            }
            _ => return None,
        }
        records.push(Record {
            field,
            wire,
            start,
            payload_start,
            end: pos,
        });
    }
    Some(records)
}

fn shuffle<T>(items: &mut [T], rng: &mut Rng) {
    if items.len() < 2 {
        return;
    }
    for i in (1..items.len()).rev() {
        let j = rng.below(i + 1);
        items.swap(i, j);
    }
}

fn shuffle_record_bytes(bytes: &[u8], records: &[Record], rng: &mut Rng) -> Vec<u8> {
    let mut order: Vec<usize> = (0..records.len()).collect();
    shuffle(&mut order, rng);
    let mut out = Vec::with_capacity(bytes.len());
    for index in order {
        let rec = &records[index];
        out.extend_from_slice(&bytes[rec.start..rec.end]);
    }
    out
}

fn mutate_bit_flip(bytes: &[u8], rng: &mut Rng) -> Vec<u8> {
    let mut out = bytes.to_vec();
    if !out.is_empty() {
        let index = rng.below(out.len());
        let bit = rng.below(8);
        out[index] ^= 1u8 << bit;
    } else {
        out.push(rng.byte());
    }
    out
}

fn mutate_truncate(bytes: &[u8], rng: &mut Rng) -> Vec<u8> {
    if bytes.is_empty() {
        return Vec::new();
    }
    let len = rng.below(bytes.len());
    bytes[..len].to_vec()
}

fn mutate_length_corruption(bytes: &[u8], rng: &mut Rng) -> Vec<u8> {
    let Some(records) = split_records(bytes) else {
        return mutate_bit_flip(bytes, rng);
    };
    let candidates: Vec<&Record> = records.iter().filter(|r| r.wire == 2).collect();
    if candidates.is_empty() {
        return mutate_bit_flip(bytes, rng);
    }
    // Prefer the Any value body (field 2) when present.
    let rec = candidates
        .iter()
        .find(|r| r.field == 2)
        .copied()
        .unwrap_or(candidates[rng.below(candidates.len())]);
    // `payload_start` is after the length varint in Record; re-parse the tag to
    // get the start of the length varint.
    let (_, tag_end) = match read_varint_at(bytes, rec.start) {
        Some(pair) => pair,
        None => return mutate_bit_flip(bytes, rng),
    };
    let (old_len, len_end) = match read_varint_at(bytes, tag_end) {
        Some((value, end)) => (value, end),
        None => return mutate_bit_flip(bytes, rng),
    };
    let new_len: u64 = match rng.below(8) {
        0 => 0,
        1 => 1,
        2 => old_len.saturating_add(1),
        3 => old_len.saturating_sub(1),
        4 => 0x7f,
        5 => 0x3fff,
        6 => 0xffff_ffff,
        _ => old_len.saturating_mul(2).saturating_add(7),
    };
    let mut out = Vec::with_capacity(bytes.len() + 5);
    out.extend_from_slice(&bytes[..tag_end]);
    put_varint(&mut out, new_len);
    out.extend_from_slice(&bytes[len_end..]);
    out
}

fn mutate_field_reorder(bytes: &[u8], rng: &mut Rng) -> Vec<u8> {
    let Some(records) = split_records(bytes) else {
        return mutate_bit_flip(bytes, rng);
    };
    if records.len() < 2 {
        let mut out = bytes.to_vec();
        if out.len() >= 2 {
            out.reverse();
        } else {
            out.push(rng.byte());
        }
        return out;
    }
    let top = shuffle_record_bytes(bytes, &records, rng);
    // Sometimes also reorder fields inside the Any value body (field 2).
    if let Some(body_rec) = records
        .iter()
        .find(|r| r.field == 2 && r.wire == 2)
    {
        let body = &bytes[body_rec.payload_start..body_rec.end];
        if let Some(body_records) = split_records(body) {
            if body_records.len() >= 2 && rng.chance(1, 2) {
                let shuffled_body = shuffle_record_bytes(body, &body_records, rng);
                let mut out = Vec::with_capacity(bytes.len());
                for rec in &records {
                    if rec.start == body_rec.start {
                        out.extend_from_slice(&bytes[rec.start..rec.payload_start]);
                        out.extend_from_slice(&shuffled_body);
                    } else {
                        out.extend_from_slice(&bytes[rec.start..rec.end]);
                    }
                }
                return out;
            }
        }
    }
    top
}

fn huge_repeated_body(schema: &Schema, type_name: &str) -> Vec<u8> {
    let mut body = Vec::new();
    let def = schema.messages.get(type_name);
    let repeated = def.and_then(|d| d.fields.iter().find(|f| f.repeated));
    if let Some(field) = repeated {
        if is_packable(&field.kind) {
            let elem_size = match field.kind.as_str() {
                "fixed64" | "double" | "sfixed64" => 8,
                "float" | "fixed32" | "sfixed32" => 4,
                _ => 1,
            };
            let packed = vec![0u8; HUGE_REPEATED * elem_size];
            put_tag(&mut body, field.number, 2);
            put_varint(&mut body, packed.len() as u64);
            body.extend_from_slice(&packed);
        } else {
            for _ in 0..HUGE_REPEATED {
                put_tag(&mut body, field.number, 2);
                put_varint(&mut body, 0);
            }
        }
    } else if let Some(def) = def {
        if let Some(field) = def.fields.first() {
            let (wire, payload): (u8, Vec<u8>) = match field.kind.as_str() {
                "message" | "string" | "bytes" => (2, Vec::new()),
                "fixed64" | "double" | "sfixed64" => (1, vec![0u8; 8]),
                "float" | "fixed32" | "sfixed32" => (5, vec![0u8; 4]),
                _ => (0, vec![0u8]),
            };
            for _ in 0..HUGE_REPEATED {
                put_tag(&mut body, field.number, wire);
                body.extend_from_slice(&payload);
            }
        } else {
            for _ in 0..HUGE_REPEATED {
                put_tag(&mut body, 100, 0);
                body.push(0);
            }
        }
    } else {
        for _ in 0..HUGE_REPEATED {
            put_tag(&mut body, 100, 0);
            body.push(0);
        }
    }
    body
}

fn raw_codec(name: &str, bytes: &[u8]) -> Result<Vec<u8>, apollo::ApolloError> {
    match name {
        "lunarclient.apollo.common.v1.PlayerLocation" => {
            let value = apollo::decode_player_location(bytes)?;
            Ok(apollo::encode_player_location(&value))
        }
        "lunarclient.apollo.common.v1.ItemStackIcon" => {
            let value = apollo::decode_item_stack_icon(bytes)?;
            Ok(apollo::encode_item_stack_icon(&value))
        }
        "lunarclient.apollo.common.v1.Component" => {
            let value = apollo::decode_component(bytes)?;
            Ok(apollo::encode_component(&value))
        }
        "lunarclient.apollo.hud.v1.HudPosition" => {
            let value = apollo::decode_hud_position(bytes)?;
            Ok(apollo::encode_hud_position(&value))
        }
        other => panic!("no raw codec for {other}"),
    }
}

// ---------------------------------------------------------------------------------------------
// Property checks
// ---------------------------------------------------------------------------------------------

fn check_valid_any(type_name: &str, body: &[u8]) -> Vec<u8> {
    let bytes = apollo::encode_any_envelope(type_name, body);
    assert!(
        bytes.len() <= MAX_PLUGIN_PAYLOAD,
        "{type_name}: generated valid payload {} bytes exceeds plugin cap",
        bytes.len()
    );
    let decoded = apollo::decode_any_ext(&bytes)
        .unwrap_or_else(|e| panic!("{type_name}: valid bytes failed decode: {e}"));
    assert!(!decoded.is_unsupported(), "{type_name}: valid bytes decoded Unsupported");
    assert_eq!(decoded.type_name(), type_name);
    assert!(!decoded.summary().is_empty());
    let reencoded = apollo::encode_any_ext(&decoded)
        .unwrap_or_else(|| panic!("{type_name}: encode_any_ext returned None"));
    let again = apollo::decode_any_ext(&reencoded)
        .unwrap_or_else(|e| panic!("{type_name}: re-encoded bytes failed decode: {e}"));
    assert_eq!(again, decoded, "{type_name}: decode/encode/decode not equal");
    let mut session = Session::new();
    match handle_inbound(&mut session, CHANNEL, &bytes) {
        InboundAction::Summary(line) => {
            assert!(
                line.contains(&format!("type={type_name}")),
                "{type_name}: summary missing type: {line}"
            );
        }
        other => panic!("{type_name}: mock refused valid binary: {other:?}"),
    }
    bytes
}

fn check_valid_raw(name: &str, body: &[u8]) -> Vec<u8> {
    let encoded = raw_codec(name, body)
        .unwrap_or_else(|e| panic!("{name}: valid raw body failed decode: {e}"));
    let again = raw_codec(name, &encoded)
        .unwrap_or_else(|e| panic!("{name}: re-encoded raw body failed decode: {e}"));
    assert_eq!(again, encoded, "{name}: raw encode not idempotent");
    encoded
}

fn check_mutated_binary(bytes: &[u8]) {
    match apollo::decode_any_ext(bytes) {
        Ok(message) => {
            let _ = message.summary();
            if let Some(encoded) = apollo::encode_any_ext(&message) {
                match apollo::decode_any_ext(&encoded) {
                    Ok(again) => assert_eq!(again, message, "re-encoded decoded message differs"),
                    Err(err) => panic!("re-encoded decoded message failed decode: {err}"),
                }
            } else {
                assert!(message.is_unsupported(), "encode_any_ext None for supported message");
            }
        }
        Err(_) => {}
    }
    if let Ok(module) = apollo::decode_any_module(bytes) {
        let _ = module.summary();
        if let Some(encoded) = apollo::encode_any_module(&module) {
            match apollo::decode_any_module(&encoded) {
                Ok(again) => assert_eq!(again, module, "re-encoded module differs"),
                Err(err) => panic!("re-encoded module failed decode: {err}"),
            }
        } else {
            assert!(
                matches!(module, ApolloModuleMessage::Unsupported(_)),
                "encode_any_module None for supported module"
            );
        }
    }
    let mut session = Session::new();
    let _ = handle_inbound(&mut session, CHANNEL, bytes);
    let _ = handle_inbound(&mut session, JSON_CHANNEL, bytes);
    let _ = handle_inbound(&mut session, "lunarclient:pm", bytes);
}

fn check_mutated_raw(name: &str, bytes: &[u8]) {
    if let Ok(encoded) = raw_codec(name, bytes) {
        let _ = raw_codec(name, &encoded);
    }
}

fn check_valid_json_any(decoded: &ApolloAnyMessage) -> Option<Vec<u8>> {
    let json = json_encode(decoded)?;
    assert!(json.len() <= MAX_JSON_BYTES);
    let parsed = json_decode(&json).unwrap_or_else(|e| panic!("valid Any JSON failed decode: {e}"));
    assert!(!parsed.is_unsupported());
    assert_eq!(parsed.type_name(), decoded.type_name());
    let reencoded = json_encode(&parsed.message).expect("Any JSON re-encode returned None");
    assert_eq!(reencoded, json, "Any JSON re-encode not byte-stable");
    let mut session = Session::new();
    match handle_inbound(&mut session, JSON_CHANNEL, &json) {
        InboundAction::Summary(line) => {
            assert!(line.contains(&format!("type={}", decoded.type_name())));
        }
        other => panic!("mock refused valid Any JSON: {other:?}"),
    }
    Some(json)
}

fn check_valid_json_module(module: &ApolloModuleMessage) -> Option<Vec<u8>> {
    let json = json_encode_module(module)?;
    assert!(json.len() <= MAX_JSON_BYTES);
    let parsed = json_decode_module(&json)
        .unwrap_or_else(|e| panic!("valid module JSON failed decode: {e}"));
    assert!(!parsed.is_unsupported());
    assert_eq!(parsed.type_name(), module.type_name());
    let reencoded =
        json_encode_module(&parsed.message).expect("module JSON re-encode returned None");
    assert_eq!(reencoded, json, "module JSON re-encode not byte-stable");
    if &parsed.message != module {
        // `google.protobuf.Value::Null` inside `Option<Value>` collapses to `None`
        // on the JSON arm; the canonical JSON must still be byte-stable and the
        // second decode must match the first.
        let again = json_decode_module(&reencoded)
            .unwrap_or_else(|e| panic!("module JSON re-decode failed: {e}"));
        assert_eq!(again.message, parsed.message, "module JSON decode not idempotent");
    }
    let mut session = Session::new();
    match handle_inbound(&mut session, JSON_CHANNEL, &json) {
        InboundAction::Summary(line) => {
            assert!(line.contains(&format!("type={}", module.type_name())));
        }
        other => panic!("mock refused valid module JSON: {other:?}"),
    }
    Some(json)
}

fn check_mutated_json(bytes: &[u8]) {
    let mut session = Session::new();
    let _ = handle_inbound(&mut session, JSON_CHANNEL, bytes);
    if let Ok(message) = json_decode(bytes) {
        let _ = message.type_name();
        if !message.is_unsupported() {
            if let Some(encoded) = json_encode(&message.message) {
                let _ = json_decode(&encoded);
                if let Ok(again) = json_decode(&encoded) {
                    let _ = json_encode(&again.message);
                }
            }
        }
    }
    if let Ok(message) = json_decode_module(bytes) {
        let _ = message.type_name();
        if !message.is_unsupported() {
            if let Some(encoded) = json_encode_module(&message.message) {
                let _ = json_decode_module(&encoded);
                if let Ok(again) = json_decode_module(&encoded) {
                    let _ = json_encode_module(&again.message);
                }
            }
        }
    }
}

fn mutate_json_bit_flip(bytes: &[u8], rng: &mut Rng) -> Vec<u8> {
    mutate_bit_flip(bytes, rng)
}

fn mutate_json_truncate(bytes: &[u8], rng: &mut Rng) -> Vec<u8> {
    mutate_truncate(bytes, rng)
}

fn write_json_shuffled(out: &mut String, value: &Value, rng: &mut Rng) {
    match value {
        Value::Object(map) => {
            let mut keys: Vec<&String> = map.keys().collect();
            shuffle(&mut keys, rng);
            out.push('{');
            for (index, key) in keys.iter().enumerate() {
                if index > 0 {
                    out.push(',');
                }
                out.push_str(&serde_json::to_string(key).expect("json key"));
                out.push(':');
                write_json_shuffled(out, &map[*key], rng);
            }
            out.push('}');
        }
        Value::Array(items) => {
            let mut order: Vec<usize> = (0..items.len()).collect();
            shuffle(&mut order, rng);
            out.push('[');
            for (index, item_index) in order.iter().enumerate() {
                if index > 0 {
                    out.push(',');
                }
                write_json_shuffled(out, &items[*item_index], rng);
            }
            out.push(']');
        }
        _ => out.push_str(&serde_json::to_string(value).expect("json scalar")),
    }
}

fn mutate_json_reorder(bytes: &[u8], rng: &mut Rng) -> Vec<u8> {
    match serde_json::from_slice::<Value>(bytes) {
        Ok(value) => {
            let mut out = String::new();
            write_json_shuffled(&mut out, &value, rng);
            out.into_bytes()
        }
        Err(_) => mutate_bit_flip(bytes, rng),
    }
}

fn inflate_first_array(value: &mut Value) -> bool {
    match value {
        Value::Array(items) => {
            if items.is_empty() {
                return false;
            }
            let first = items[0].clone();
            let count = 256usize; // > MAX_JSON_ARRAY_ITEMS (64)
            items.clear();
            for _ in 0..count {
                items.push(first.clone());
            }
            true
        }
        Value::Object(map) => {
            for item in map.values_mut() {
                if inflate_first_array(item) {
                    return true;
                }
            }
            false
        }
        _ => false,
    }
}

fn mutate_json_huge_array(bytes: &[u8], rng: &mut Rng) -> Vec<u8> {
    match serde_json::from_slice::<Value>(bytes) {
        Ok(mut value) => {
            if !inflate_first_array(&mut value) {
                if let Value::Object(map) = &mut value {
                    let mut items = Vec::with_capacity(1024);
                    for _ in 0..1024 {
                        items.push(Value::String("x".to_string()));
                    }
                    map.insert("members".to_string(), Value::Array(items));
                }
            }
            serde_json::to_vec(&value).unwrap_or_else(|_| mutate_bit_flip(bytes, rng))
        }
        Err(_) => mutate_bit_flip(bytes, rng),
    }
}

fn mutate_json_invalid_utf8(bytes: &[u8], rng: &mut Rng) -> Vec<u8> {
    let mut out = bytes.to_vec();
    if out.is_empty() {
        out.push(0xff);
    } else {
        let index = rng.below(out.len());
        out[index] = 0xff;
    }
    out
}

// ---------------------------------------------------------------------------------------------
// Supported-type discovery
// ---------------------------------------------------------------------------------------------

fn discover_supported_types(schema: &Schema) -> BTreeMap<String, Vec<String>> {
    let mut by_family: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut errors: Vec<String> = Vec::new();
    for type_name in schema.messages.keys() {
        if !type_name.starts_with("lunarclient.apollo.") {
            continue;
        }
        let family = family_of_type(type_name);
        if family == "common" || family == "hud" {
            continue; // raw codecs below
        }
        let mut supported = false;
        for attempt in 0..3u64 {
            let mut generator = Generator::new(schema, seed_for(type_name, 0x1111 + attempt));
            let body = generator.random_body(type_name, 0);
            let bytes = apollo::encode_any_envelope(type_name, &body);
            match apollo::decode_any_ext(&bytes) {
                Ok(message)
                    if !message.is_unsupported() && message.type_name() == type_name =>
                {
                    supported = true;
                    break;
                }
                Ok(_) => {}
                Err(err) => {
                    errors.push(format!("{type_name}: {err}"));
                    break;
                }
            }
        }
        if supported {
            by_family
                .entry(family)
                .or_default()
                .push(type_name.clone());
        }
    }
    assert!(
        errors.is_empty(),
        "valid schema-generated bodies failed decode: {errors:?}"
    );
    for raw in RAW_TYPES {
        by_family
            .entry(family_of_type(raw))
            .or_default()
            .push(raw.to_string());
    }
    for types in by_family.values_mut() {
        types.sort();
    }
    by_family
}

// ---------------------------------------------------------------------------------------------
// Test 1: binary wire, all 38 families, valid + mutations + huge repeats + random bytes
// ---------------------------------------------------------------------------------------------

#[test]
fn fuzz_binary_apollo_wire_all_38_families() {
    let started = Instant::now();
    let schema = Schema::load();
    let by_family = discover_supported_types(&schema);
    let expected: BTreeSet<String> = EXPECTED_MODULES.iter().map(|s| s.to_string()).collect();
    let found: BTreeSet<String> = by_family.keys().cloned().collect();
    assert_eq!(found, expected, "discovery must cover all 38 families");
    let type_count: usize = by_family.values().map(Vec::len).sum();

    let mut family_valid: BTreeMap<String, usize> = BTreeMap::new();
    let mut family_mutated: BTreeMap<String, usize> = BTreeMap::new();
    let mut valid_cases = 0usize;
    let mut mutation_cases = 0usize;
    let mut bit_flip_cases = 0usize;
    let mut truncate_cases = 0usize;
    let mut length_cases = 0usize;
    let mut reorder_cases = 0usize;
    let mut huge_cases = 0usize;

    for (family, types) in &by_family {
        for type_name in types {
            let is_raw = RAW_TYPES.contains(&type_name.as_str());
            for iteration in 0..4u64 {
                let mut generator =
                    Generator::new(&schema, seed_for(type_name, 0x2222 + iteration));
                let body = generator.random_body(type_name, 0);
                let valid_bytes = if is_raw {
                    check_valid_raw(type_name, &body)
                } else {
                    check_valid_any(type_name, &body)
                };
                valid_cases += 1;
                *family_valid.entry(family.clone()).or_insert(0) += 1;

                let mut mrng = Rng::new(seed_for(type_name, 0x3333 + iteration));
                let mutations: [(&str, Vec<u8>); 4] = [
                    ("bit_flip", mutate_bit_flip(&valid_bytes, &mut mrng)),
                    ("truncate", mutate_truncate(&valid_bytes, &mut mrng)),
                    (
                        "length_corruption",
                        mutate_length_corruption(&valid_bytes, &mut mrng),
                    ),
                    ("field_reorder", mutate_field_reorder(&valid_bytes, &mut mrng)),
                ];
                for (kind, mutated) in mutations {
                    if is_raw {
                        check_mutated_raw(type_name, &mutated);
                    } else {
                        check_mutated_binary(&mutated);
                    }
                    mutation_cases += 1;
                    *family_mutated.entry(family.clone()).or_insert(0) += 1;
                    match kind {
                        "bit_flip" => bit_flip_cases += 1,
                        "truncate" => truncate_cases += 1,
                        "length_corruption" => length_cases += 1,
                        "field_reorder" => reorder_cases += 1,
                        _ => {}
                    }
                }
            }
        }

        // Huge repeated count for one representative type of every family.
        let type_name = &types[0];
        let is_raw = RAW_TYPES.contains(&type_name.as_str());
        let huge_body = huge_repeated_body(&schema, type_name);
        if is_raw {
            check_mutated_raw(type_name, &huge_body);
        } else {
            let bytes = apollo::encode_any_envelope(type_name, &huge_body);
            check_mutated_binary(&bytes);
        }
        huge_cases += 1;
        *family_mutated.entry(family.clone()).or_insert(0) += 1;
    }

    assert_eq!(family_valid.len(), 38);
    assert!(family_valid.values().all(|&count| count > 0));
    assert_eq!(family_mutated.len(), 38);
    assert!(family_mutated.values().all(|&count| count > 0));

    // Random byte corpus through both binary decoders and the mock inbound handler.
    let mut rrng = Rng::new(0xA9D1_0001_2026_1219);
    let mut random_cases = 0usize;
    for _ in 0..3000 {
        let len = rrng.below(129);
        let bytes: Vec<u8> = (0..len).map(|_| rrng.byte()).collect();
        check_mutated_binary(&bytes);
        for raw in RAW_TYPES {
            if rrng.chance(1, 4) {
                check_mutated_raw(raw, &bytes);
            }
        }
        random_cases += 1;
    }

    let elapsed = started.elapsed();
    println!(
        "apollo_binary_fuzz: families={} types={} valid_cases={} mutation_cases={} (bit_flip={} truncate={} length_corruption={} field_reorder={}) huge_repeated_cases={} random_byte_cases={} total_cases={} elapsed_ms={}",
        family_valid.len(),
        type_count,
        valid_cases,
        mutation_cases,
        bit_flip_cases,
        truncate_cases,
        length_cases,
        reorder_cases,
        huge_cases,
        random_cases,
        valid_cases + mutation_cases + huge_cases + random_cases,
        elapsed.as_millis()
    );
}

// ---------------------------------------------------------------------------------------------
// Test 2: JSON path for every JSON-arm module + mutations + random bytes
// ---------------------------------------------------------------------------------------------

#[test]
fn fuzz_json_path_for_json_modules() {
    let started = Instant::now();
    let schema = Schema::load();
    let by_family = discover_supported_types(&schema);
    let mut json_valid = 0usize;
    let mut json_mutated = 0usize;
    let mut json_random = 0usize;
    let mut per_module: BTreeMap<String, usize> = BTreeMap::new();

    for module in JSON_MODULES {
        let types = by_family
            .get(module)
            .unwrap_or_else(|| panic!("JSON module {module} has no supported types"));
        for type_name in types {
            for iteration in 0..4u64 {
                let mut generator =
                    Generator::new(&schema, seed_for(type_name, 0x4444 + iteration));
                let body = generator.random_body(type_name, 0);
                let bin = apollo::encode_any_envelope(type_name, &body);
                let decoded = apollo::decode_any_ext(&bin)
                    .unwrap_or_else(|e| panic!("{type_name}: binary decode failed: {e}"));
                assert!(!decoded.is_unsupported());
                let json_bytes = if let Some(json) = check_valid_json_any(&decoded) {
                    json
                } else {
                    let module_msg = apollo::decode_any_module(&bin)
                        .unwrap_or_else(|e| panic!("{type_name}: module decode failed: {e}"));
                    assert!(
                        !matches!(module_msg, ApolloModuleMessage::Unsupported(_)),
                        "{type_name}: no JSON Any arm and no module aggregate"
                    );
                    check_valid_json_module(&module_msg).unwrap_or_else(|| {
                        panic!("{type_name}: module JSON arm returned None")
                    })
                };
                json_valid += 1;
                *per_module.entry(module.to_string()).or_insert(0) += 1;

                let mut mrng = Rng::new(seed_for(type_name, 0x5555 + iteration));
                let mutations: [(&str, Vec<u8>); 5] = [
                    ("bit_flip", mutate_json_bit_flip(&json_bytes, &mut mrng)),
                    ("truncate", mutate_json_truncate(&json_bytes, &mut mrng)),
                    ("reorder", mutate_json_reorder(&json_bytes, &mut mrng)),
                    ("huge_array", mutate_json_huge_array(&json_bytes, &mut mrng)),
                    (
                        "invalid_utf8",
                        mutate_json_invalid_utf8(&json_bytes, &mut mrng),
                    ),
                ];
                for (_kind, mutated) in mutations {
                    check_mutated_json(&mutated);
                    json_mutated += 1;
                }
            }
        }
        assert!(
            per_module.get(module).copied().unwrap_or(0) > 0,
            "JSON module {module} had no valid cases"
        );
    }

    // Random bytes through json_decode / json_decode_module / handle_inbound.
    let mut rrng = Rng::new(0xA9D1_0002_2026_1219);
    for _ in 0..2000 {
        let len = rrng.below(129);
        let bytes: Vec<u8> = (0..len).map(|_| rrng.byte()).collect();
        check_mutated_json(&bytes);
        json_random += 1;
    }

    // Oversized payload is refused by length before parsing.
    for _ in 0..4 {
        let big = vec![b' '; MAX_JSON_BYTES + 1];
        assert!(matches!(
            json_decode(&big),
            Err(ojbs_apollo_mock::JsonMockError::TooLarge(_))
        ));
        assert!(matches!(
            json_decode_module(&big),
            Err(ojbs_apollo_mock::JsonMockError::TooLarge(_))
        ));
        let mut session = Session::new();
        let _ = handle_inbound(&mut session, JSON_CHANNEL, &big);
        json_mutated += 1;
    }

    // Explicit malformed envelopes: missing/bad/unknown `@type`, trailing
    // garbage and deep nesting past serde_json's recursion limit.
    let deep = format!("{}0{}", "[".repeat(200), "]".repeat(200));
    let malformed: Vec<Vec<u8>> = vec![
        b"{}".to_vec(),
        b"[]".to_vec(),
        b"null".to_vec(),
        b"{\"@type\":null}".to_vec(),
        b"{\"@type\":42}".to_vec(),
        b"{\"@type\":\"lunarclient.apollo.unknown.v1.Nope\"}".to_vec(),
        b"{\"@type\":\"type.googleapis.com/lunarclient.apollo.unknown.v1.Nope\"}".to_vec(),
        b"{\"@type\":\"type.googleapis.com/lunarclient.apollo.chat.v1.ChatMessage\"}".to_vec(),
        br#"{"@type":"type.googleapis.com/lunarclient.apollo.waypoint.v1.DisplayWaypointMessage"} trailing"#.to_vec(),
        deep.into_bytes(),
    ];
    for bytes in &malformed {
        check_mutated_json(bytes);
        json_mutated += 1;
    }

    // Families without a JSON arm must not silently gain one, and raw binary
    // bytes through the JSON handler must fail cleanly.
    let mut non_json_cases = 0usize;
    for module in EXPECTED_MODULES {
        if JSON_MODULES.contains(&module) {
            continue;
        }
        let types = by_family.get(module).unwrap();
        for type_name in types {
            if RAW_TYPES.contains(&type_name.as_str()) {
                continue;
            }
            let mut generator = Generator::new(&schema, seed_for(type_name, 0x6666));
            let body = generator.random_body(type_name, 0);
            let bin = apollo::encode_any_envelope(type_name, &body);
            let decoded = apollo::decode_any_ext(&bin).expect("binary decode");
            assert!(
                json_encode(&decoded).is_none(),
                "non-JSON module {module} unexpectedly has an Any JSON arm"
            );
            if let Ok(module_msg) = apollo::decode_any_module(&bin) {
                if !matches!(module_msg, ApolloModuleMessage::Unsupported(_)) {
                    assert!(
                        json_encode_module(&module_msg).is_none(),
                        "non-JSON module {module} unexpectedly has a module JSON arm"
                    );
                }
            }
            check_mutated_json(&bin);
            non_json_cases += 1;
        }
    }

    let elapsed = started.elapsed();
    println!(
        "apollo_json_fuzz: modules={} valid_cases={} mutation_cases={} random_byte_cases={} non_json_module_cases={} total_cases={} elapsed_ms={}",
        per_module.len(),
        json_valid,
        json_mutated,
        json_random,
        non_json_cases,
        json_valid + json_mutated + json_random + non_json_cases,
        elapsed.as_millis()
    );
}

// ---------------------------------------------------------------------------------------------
// Test 3: mock server frame reader (FrameCodec::decode/decode_prefix + read_frame)
// ---------------------------------------------------------------------------------------------

#[test]
fn fuzz_mock_server_frame_reader() {
    let started = Instant::now();
    let codecs = [
        FrameCodec::new(),
        FrameCodec::with_compression(0),
        FrameCodec::with_compression(1),
        FrameCodec::with_compression(16),
        FrameCodec::with_compression(256),
    ];
    let mut rng = Rng::new(0xA9D1_0003_2026_1219);
    let mut cases = 0usize;
    let mut decode_ok = 0usize;
    let mut decode_err = 0usize;
    let mut read_ok = 0usize;
    let mut read_err = 0usize;

    // Random byte corpus through every codec path.
    for codec in &codecs {
        for index in 0..400usize {
            let len = rng.below(97);
            let bytes: Vec<u8> = (0..len).map(|_| rng.byte()).collect();
            match codec.decode(&bytes) {
                Ok(frame) => {
                    decode_ok += 1;
                    let _ = frame.payload.len();
                    let _ = codec.encode(frame.id, &frame.payload);
                }
                Err(_) => decode_err += 1,
            }
            let _ = codec.decode_prefix(&bytes);
            // read_frame allocates the declared length (capped at MAX_PACKET_SIZE),
            // so exercise it on a bounded subset of the random corpus.
            if index < 40 {
                let mut cursor = Cursor::new(bytes.as_slice());
                match read_frame(&mut cursor, codec) {
                    Ok(frame) => {
                        read_ok += 1;
                        let _ = frame.payload.len();
                    }
                    Err(_) => read_err += 1,
                }
            }
            cases += 1;
        }
    }

    // Mutations of valid frames.
    for codec in &codecs {
        for _ in 0..80usize {
            let payload_len = rng.below(64);
            let payload: Vec<u8> = (0..payload_len).map(|_| rng.byte()).collect();
            let valid = codec
                .encode(0x17, &payload)
                .expect("valid frame encodes under cap");
            for _ in 0..4usize {
                let mut mutated = valid.clone();
                match rng.below(4) {
                    0 => {
                        if !mutated.is_empty() {
                            let index = rng.below(mutated.len());
                            mutated[index] ^= 1u8 << rng.below(8);
                        }
                    }
                    1 => {
                        let len = rng.below(mutated.len().max(1));
                        mutated.truncate(len);
                    }
                    2 => {
                        // Corrupt the outer length prefix.
                        if mutated.is_empty() {
                            mutated.push(0x7f);
                        } else {
                            mutated[0] = match rng.below(4) {
                                0 => 0x00,
                                1 => 0x7f,
                                2 => 0xff,
                                _ => 0x80,
                            };
                        }
                    }
                    _ => {
                        let extra = rng.below(8);
                        for _ in 0..extra {
                            mutated.push(rng.byte());
                        }
                    }
                }
                let _ = codec.decode(&mutated);
                let _ = codec.decode_prefix(&mutated);
                let mut cursor = Cursor::new(mutated.as_slice());
                match read_frame(&mut cursor, codec) {
                    Ok(frame) => {
                        read_ok += 1;
                        let _ = frame.payload.len();
                    }
                    Err(_) => read_err += 1,
                }
                cases += 1;
            }
        }
    }

    // Random inbound payloads through the mock handler for every channel.
    let channels = [CHANNEL, JSON_CHANNEL, "lunarclient:pm", "REGISTER", "unknown:chan"];
    let mut inbound_cases = 0usize;
    for _ in 0..1000usize {
        let channel = channels[rng.below(channels.len())];
        let len = rng.below(129);
        let payload: Vec<u8> = (0..len).map(|_| rng.byte()).collect();
        let mut session = Session::new();
        let _ = handle_inbound(&mut session, channel, &payload);
        inbound_cases += 1;
    }

    let elapsed = started.elapsed();
    println!(
        "apollo_frame_fuzz: codecs={} frame_cases={} decode_ok={} decode_err={} read_frame_ok={} read_frame_err={} inbound_random_cases={} total_cases={} elapsed_ms={}",
        codecs.len(),
        cases,
        decode_ok,
        decode_err,
        read_ok,
        read_err,
        inbound_cases,
        cases + inbound_cases,
        elapsed.as_millis()
    );
}




