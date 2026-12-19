//! Decoding a capture into a printable/JSON view.
//!
//! Every record is resolved through [`crate::registry`] first, then handed to
//! the typed decoder for its state and direction. Three outcomes are possible:
//!
//! - `typed`: the crate models the packet and the payload decoded cleanly;
//! - `unknown`: the id has no typed decoder here (the registry name is still
//!   reported, plus a bounded hex preview);
//! - `malformed`: a modelled id whose payload did not decode. The rest of the
//!   capture still renders.
//!
//! Nothing here allocates from an untrusted length: previews are capped at
//! [`HEX_PREVIEW_CAP`](crate::capture::HEX_PREVIEW_CAP) and chunk/map payloads
//! are reported by size, not copied into the output.

use serde_json::{json, Value};

use crate::capture::{hex_preview, CaptureRecord, HexPreview};
use crate::packet::{Direction, Packet, State};
use crate::play::{
    ChatPosition, ClientboundPacket, MetadataEntry, MetadataValue, ServerboundPacket,
};
use crate::registry;

/// How a record decoded.
#[derive(Debug, Clone, PartialEq)]
pub enum DecodedBody {
    /// A modelled packet, as an object of named fields.
    Typed(Value),
    /// No typed decoder for this id; the preview is bounded.
    Unknown { preview: HexPreview },
    /// A modelled id whose payload did not decode.
    Malformed { error: String, preview: HexPreview },
}

impl DecodedBody {
    /// `"typed"`, `"unknown"` or `"malformed"`.
    pub fn kind(&self) -> &'static str {
        match self {
            Self::Typed(_) => "typed",
            Self::Unknown { .. } => "unknown",
            Self::Malformed { .. } => "malformed",
        }
    }
}

/// One record plus its decoded view.
#[derive(Debug, Clone, PartialEq)]
pub struct DecodedRecord {
    pub index: usize,
    pub record: CaptureRecord,
    pub id: i32,
    /// The registry name for `(state, direction, id)`, when 1.8.9 defines one.
    pub name: Option<&'static str>,
    pub body: DecodedBody,
}

impl DecodedRecord {
    /// The one-line human rendering.
    pub fn human(&self) -> String {
        let head = format!(
            "#{:<4} t={}ms {:<11} {:<9} 0x{:02X} {}",
            self.index,
            self.record.timestamp_ms,
            direction_name(self.record.direction),
            state_name(self.record.state),
            self.id,
            self.name.unwrap_or("<unregistered>"),
        );
        match &self.body {
            DecodedBody::Typed(fields) => {
                let rendered = render_fields(fields);
                if rendered.is_empty() {
                    head
                } else {
                    format!("{head} {rendered}")
                }
            }
            DecodedBody::Unknown { preview } => format!("{head} <unknown> {preview}"),
            DecodedBody::Malformed { error, preview } => {
                format!("{head} <malformed: {error}> {preview}")
            }
        }
    }

    /// The JSON object for one record.
    pub fn to_json(&self) -> Value {
        let decoded = match &self.body {
            DecodedBody::Typed(fields) => fields.clone(),
            DecodedBody::Unknown { preview } => json!({
                "hex": preview.hex,
                "hexTruncated": preview.truncated(),
                "bytes": preview.total,
            }),
            DecodedBody::Malformed { error, preview } => json!({
                "error": error,
                "hex": preview.hex,
                "hexTruncated": preview.truncated(),
                "bytes": preview.total,
            }),
        };
        json!({
            "index": self.index,
            "timestampMs": self.record.timestamp_ms,
            "direction": direction_name(self.record.direction),
            "state": state_name(self.record.state),
            "id": self.id,
            "name": self.name,
            "rawLength": self.record.raw.len(),
            "kind": self.body.kind(),
            "decoded": decoded,
        })
    }
}

/// Counts for one decoded capture.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DecodeSummary {
    pub records: usize,
    pub typed: usize,
    pub unknown: usize,
    pub malformed: usize,
    /// Timestamp of the first record, if any.
    pub first_timestamp_ms: Option<u64>,
    /// Timestamp of the last record, if any.
    pub last_timestamp_ms: Option<u64>,
}

impl DecodeSummary {
    /// Last timestamp minus first, saturating at zero.
    pub fn duration_ms(&self) -> u64 {
        match (self.first_timestamp_ms, self.last_timestamp_ms) {
            (Some(first), Some(last)) => last.saturating_sub(first),
            _ => 0,
        }
    }

    pub fn to_json(&self) -> Value {
        json!({
            "records": self.records,
            "typed": self.typed,
            "unknown": self.unknown,
            "malformed": self.malformed,
            "durationMs": self.duration_ms(),
        })
    }
}

/// Decode one record. Never fails: a bad payload becomes `malformed` so the
/// rest of the capture is still readable.
pub fn decode_record(index: usize, record: &CaptureRecord) -> DecodedRecord {
    let name = registry::name_of(record.state, record.direction, record.id().unwrap_or(-1));
    let id = match record.id() {
        Ok(id) => id,
        Err(err) => {
            return DecodedRecord {
                index,
                record: record.clone(),
                id: -1,
                name: None,
                body: DecodedBody::Malformed {
                    error: err.to_string(),
                    preview: hex_preview(&record.raw),
                },
            }
        }
    };
    let payload = match record.payload() {
        Ok(payload) => payload,
        Err(err) => {
            return DecodedRecord {
                index,
                record: record.clone(),
                id,
                name,
                body: DecodedBody::Malformed {
                    error: err.to_string(),
                    preview: hex_preview(&record.raw),
                },
            }
        }
    };
    let body = match decode_body(record.state, record.direction, id, payload) {
        Ok(Some(fields)) => DecodedBody::Typed(fields),
        Ok(None) => DecodedBody::Unknown {
            preview: hex_preview(&record.raw),
        },
        Err(error) => DecodedBody::Malformed {
            error,
            preview: hex_preview(&record.raw),
        },
    };
    DecodedRecord {
        index,
        record: record.clone(),
        id,
        name,
        body,
    }
}

/// Decode every record in order, with counts.
pub fn decode_records(records: &[CaptureRecord]) -> (Vec<DecodedRecord>, DecodeSummary) {
    let decoded: Vec<DecodedRecord> = records
        .iter()
        .enumerate()
        .map(|(index, record)| decode_record(index, record))
        .collect();
    let mut summary = DecodeSummary {
        records: decoded.len(),
        typed: 0,
        unknown: 0,
        malformed: 0,
        first_timestamp_ms: records.first().map(|record| record.timestamp_ms),
        last_timestamp_ms: records.last().map(|record| record.timestamp_ms),
    };
    for record in &decoded {
        match record.body {
            DecodedBody::Typed(_) => summary.typed += 1,
            DecodedBody::Unknown { .. } => summary.unknown += 1,
            DecodedBody::Malformed { .. } => summary.malformed += 1,
        }
    }
    (decoded, summary)
}

/// Decode one payload. `Ok(None)` means "no typed decoder", `Err` means a
/// modelled id with a bad payload.
fn decode_body(
    state: State,
    direction: Direction,
    id: i32,
    payload: &[u8],
) -> Result<Option<Value>, String> {
    match state {
        State::Handshake | State::Status | State::Login => {
            match Packet::decode(state, direction, id, payload).map_err(|err| err.to_string())? {
                Packet::Unknown { .. } => Ok(None),
                packet => Ok(Some(packet_value(&packet))),
            }
        }
        State::Play => match direction {
            Direction::Serverbound => {
                match ServerboundPacket::decode(id, payload).map_err(|err| err.to_string())? {
                    ServerboundPacket::Unknown { .. } => Ok(None),
                    packet => Ok(Some(serverbound_value(&packet))),
                }
            }
            Direction::Clientbound => {
                match ClientboundPacket::decode(id, payload).map_err(|err| err.to_string())? {
                    ClientboundPacket::Unknown { .. } => Ok(None),
                    packet => Ok(Some(clientbound_value(&packet))),
                }
            }
        },
    }
}

fn packet_value(packet: &Packet) -> Value {
    match packet {
        Packet::Handshake {
            protocol_version,
            server_address,
            server_port,
            next_state,
        } => json!({
            "protocolVersion": protocol_version,
            "serverAddress": server_address,
            "serverPort": server_port,
            "nextState": match next_state {
                crate::packet::NextState::Status => "status",
                crate::packet::NextState::Login => "login",
            },
        }),
        Packet::StatusRequest => json!({}),
        Packet::StatusResponse { json: text } => json!({ "json": text }),
        Packet::Ping { payload } => json!({ "payload": payload }),
        Packet::Pong { payload } => json!({ "payload": payload }),
        Packet::LoginStart { name } => json!({ "name": name }),
        Packet::EncryptionRequest {
            server_id,
            public_key,
            verify_token,
        } => json!({
            "serverId": server_id,
            "publicKeyLength": public_key.len(),
            "verifyTokenLength": verify_token.len(),
        }),
        Packet::EncryptionResponse {
            shared_secret,
            verify_token,
        } => json!({
            "sharedSecretLength": shared_secret.len(),
            "verifyTokenLength": verify_token.len(),
        }),
        Packet::LoginSuccess { uuid, username } => {
            json!({ "uuid": uuid, "username": username })
        }
        Packet::SetCompression { threshold } => json!({ "threshold": threshold }),
        Packet::LoginDisconnect { reason } => json!({ "reason": reason }),
        Packet::PlayDisconnect { reason } => json!({ "reason": reason }),
        Packet::Unknown { id, .. } => json!({ "id": id }),
    }
}

fn clientbound_value(packet: &ClientboundPacket) -> Value {
    match packet {
        ClientboundPacket::KeepAlive { id } => json!({ "id": id }),
        ClientboundPacket::JoinGame(join) => json!({
            "entityId": join.entity_id,
            "gamemode": join.gamemode,
            "dimension": join.dimension,
            "difficulty": join.difficulty,
            "maxPlayers": join.max_players,
            "levelType": join.level_type,
            "reducedDebugInfo": join.reduced_debug_info,
        }),
        ClientboundPacket::Chat { json: text, position } => json!({
            "json": text,
            "position": chat_position(*position),
        }),
        ClientboundPacket::Respawn(respawn) => json!({
            "dimension": respawn.dimension,
            "difficulty": respawn.difficulty,
            "gamemode": respawn.gamemode,
            "levelType": respawn.level_type,
        }),
        ClientboundPacket::PlayerPositionLook { x, y, z, yaw, pitch, flags } => json!({
            "x": x, "y": y, "z": z, "yaw": yaw, "pitch": pitch, "flags": flags,
        }),
        ClientboundPacket::SpawnPlayer(spawn) => json!({
            "entityId": spawn.entity_id,
            "uuid": hex_bytes(&spawn.uuid),
            "x": spawn.position[0],
            "y": spawn.position[1],
            "z": spawn.position[2],
            "yaw": spawn.yaw,
            "pitch": spawn.pitch,
            "currentItem": spawn.current_item,
            "metadata": metadata_value(&spawn.metadata),
        }),
        ClientboundPacket::SpawnObject(spawn) => json!({
            "entityId": spawn.entity_id,
            "kind": spawn.kind,
            "x": spawn.position[0],
            "y": spawn.position[1],
            "z": spawn.position[2],
            "pitch": spawn.pitch,
            "yaw": spawn.yaw,
            "objectData": spawn.object_data,
            "velocity": spawn.velocity,
        }),
        ClientboundPacket::SpawnMob(spawn) => json!({
            "entityId": spawn.entity_id,
            "kind": spawn.kind,
            "x": spawn.position[0],
            "y": spawn.position[1],
            "z": spawn.position[2],
            "yaw": spawn.yaw,
            "pitch": spawn.pitch,
            "headPitch": spawn.head_pitch,
            "velocity": spawn.velocity,
            "metadata": metadata_value(&spawn.metadata),
        }),
        ClientboundPacket::EntityVelocity { entity_id, velocity } => {
            json!({ "entityId": entity_id, "velocity": velocity })
        }
        ClientboundPacket::DestroyEntities { entity_ids } => {
            json!({ "entityIds": entity_ids })
        }
        ClientboundPacket::Entity { entity_id } => json!({ "entityId": entity_id }),
        ClientboundPacket::EntityRelativeMove { entity_id, delta, on_ground } => json!({
            "entityId": entity_id, "delta": delta, "onGround": on_ground,
        }),
        ClientboundPacket::EntityLook { entity_id, yaw, pitch, on_ground } => json!({
            "entityId": entity_id, "yaw": yaw, "pitch": pitch, "onGround": on_ground,
        }),
        ClientboundPacket::EntityLookAndRelativeMove {
            entity_id,
            delta,
            yaw,
            pitch,
            on_ground,
        } => json!({
            "entityId": entity_id, "delta": delta, "yaw": yaw, "pitch": pitch,
            "onGround": on_ground,
        }),
        ClientboundPacket::EntityTeleport {
            entity_id,
            position,
            yaw,
            pitch,
            on_ground,
        } => json!({
            "entityId": entity_id,
            "x": position[0], "y": position[1], "z": position[2],
            "yaw": yaw, "pitch": pitch, "onGround": on_ground,
        }),
        ClientboundPacket::ChunkData(chunk) => json!({
            "x": chunk.x,
            "z": chunk.z,
            "groundUp": chunk.ground_up,
            "primaryBitMask": chunk.primary_bit_mask,
            "dataLength": chunk.data.len(),
        }),
        ClientboundPacket::MapChunkBulk(bulk) => json!({
            "skyLightSent": bulk.sky_light_sent,
            "columns": bulk
                .columns
                .iter()
                .map(|column| json!({
                    "x": column.x,
                    "z": column.z,
                    "groundUp": column.ground_up,
                    "primaryBitMask": column.primary_bit_mask,
                    "sections": column.sections.len(),
                    "biomes": column.biomes.is_some(),
                }))
                .collect::<Vec<_>>(),
        }),
        ClientboundPacket::PluginMessage { channel, data } => {
            let preview = hex_preview(data);
            json!({
                "channel": channel,
                "dataLength": data.len(),
                "dataHex": preview.hex,
                "dataHexTruncated": preview.truncated(),
            })
        }
        ClientboundPacket::Disconnect { json: text } => json!({ "json": text }),
        ClientboundPacket::Unknown { id, payload } => {
            json!({ "id": id, "payloadLength": payload.len() })
        }
        _ => json!({}),
    }
}

fn serverbound_value(packet: &ServerboundPacket) -> Value {
    match packet {
        ServerboundPacket::KeepAlive { id } => json!({ "id": id }),
        ServerboundPacket::Chat { message } => json!({ "message": message }),
        ServerboundPacket::Player { on_ground } => json!({ "onGround": on_ground }),
        ServerboundPacket::PlayerPosition { x, y, z, on_ground } => json!({
            "x": x, "y": y, "z": z, "onGround": on_ground,
        }),
        ServerboundPacket::PlayerLook { yaw, pitch, on_ground } => json!({
            "yaw": yaw, "pitch": pitch, "onGround": on_ground,
        }),
        ServerboundPacket::PlayerPositionLook { x, y, z, yaw, pitch, on_ground } => json!({
            "x": x, "y": y, "z": z, "yaw": yaw, "pitch": pitch, "onGround": on_ground,
        }),
        ServerboundPacket::PluginMessage { channel, data } => {
            let preview = hex_preview(data);
            json!({
                "channel": channel,
                "dataLength": data.len(),
                "dataHex": preview.hex,
                "dataHexTruncated": preview.truncated(),
            })
        }
        ServerboundPacket::Unknown { id, payload } => {
            json!({ "id": id, "payloadLength": payload.len() })
        }
        _ => json!({}),
    }
}

fn metadata_value(entries: &[MetadataEntry]) -> Value {
    Value::Array(
        entries
            .iter()
            .map(|entry| {
                let value = match &entry.value {
                    MetadataValue::Byte(value) => json!(value),
                    MetadataValue::Short(value) => json!(value),
                    MetadataValue::Int(value) => json!(value),
                    MetadataValue::Float(value) => json!(value),
                    MetadataValue::String(value) => json!(value),
                    MetadataValue::Slot(slot) => match slot {
                        Some(slot) => json!({
                            "id": slot.id, "count": slot.count, "damage": slot.damage,
                            "nbt": slot.nbt.is_some(),
                        }),
                        None => Value::Null,
                    },
                    MetadataValue::Vector3i { x, y, z } => json!({ "x": x, "y": y, "z": z }),
                    MetadataValue::Rotation { x, y, z } => json!({ "x": x, "y": y, "z": z }),
                };
                json!({ "index": entry.index, "type": metadata_type(&entry.value), "value": value })
            })
            .collect(),
    )
}

fn metadata_type(value: &MetadataValue) -> &'static str {
    match value {
        MetadataValue::Byte(_) => "byte",
        MetadataValue::Short(_) => "short",
        MetadataValue::Int(_) => "int",
        MetadataValue::Float(_) => "float",
        MetadataValue::String(_) => "string",
        MetadataValue::Slot(_) => "slot",
        MetadataValue::Vector3i { .. } => "vector3i",
        MetadataValue::Rotation { .. } => "rotation",
    }
}

fn chat_position(position: ChatPosition) -> &'static str {
    match position {
        ChatPosition::Chat => "chat",
        ChatPosition::System => "system",
        ChatPosition::ActionBar => "actionBar",
    }
}

fn hex_bytes(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        use std::fmt::Write as _;
        let _ = write!(out, "{byte:02x}");
    }
    out
}

fn direction_name(direction: Direction) -> &'static str {
    match direction {
        Direction::Serverbound => "serverbound",
        Direction::Clientbound => "clientbound",
    }
}

fn state_name(state: State) -> &'static str {
    match state {
        State::Handshake => "handshake",
        State::Status => "status",
        State::Login => "login",
        State::Play => "play",
    }
}

/// Render a decoded field object as `key=value` pairs. Strings are quoted,
/// nested values fall back to compact JSON so the line stays one line.
fn render_fields(value: &Value) -> String {
    let Value::Object(map) = value else {
        return render_value(value);
    };
    map.iter()
        .map(|(key, value)| format!("{key}={}", render_value(value)))
        .collect::<Vec<_>>()
        .join(" ")
}

fn render_value(value: &Value) -> String {
    match value {
        Value::String(text) => format!("{text:?}"),
        other => other.to_string(),
    }
}

/// Build the whole-capture JSON document for `capture --json`.
pub fn capture_json(decoded: &[DecodedRecord], summary: &DecodeSummary) -> Value {
    json!({
        "format": "ojbs-packet-capture",
        "version": crate::capture::CAPTURE_VERSION,
        "summary": summary.to_json(),
        "records": decoded.iter().map(DecodedRecord::to_json).collect::<Vec<_>>(),
    })
}
