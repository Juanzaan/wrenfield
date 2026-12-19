//! Group-0 event bodies: one typed codec per registry id.
//!
//! The id -> name table lives in [`crate::registry`] and comes from the Lunar
//! Rewind RE (research/94). That RE publishes the body layout of exactly two
//! ids: `TickMarker` (a VarLong of milliseconds, empty when the time is
//! unknown) and `RawNetwork` (`varint id, byte[] data, direction ordinal,
//! state ordinal`). The other ids are named - Position, Look, screens, keybind,
//! module config, world events - but their bodies are not documented, so the
//! layouts here are a reconstruction from those names: big-endian primitives in
//! field order, ByteBufLoader-capped strings and byte arrays, VarInt varints.
//! Nothing is guessed beyond the data a name implies, and each id is its own
//! match arm so a corrected layout is a two-line change.
//!
//! An id this build does not know is not an error: [`EventBody::Unknown`]
//! carries the body verbatim and re-encodes byte for byte. A newer recorder's
//! table is layered on with [`EventRegistry::insert`](crate::registry::EventRegistry::insert)
//! and friends, never by editing [`LUNAR_EVENTS`](crate::registry::LUNAR_EVENTS).

use ojbs_proto::varint::{Cursor, Writer};

use crate::error::{ReplayError, Result};
use crate::loader::{self, RawNetworkPacket};
use crate::registry::{self, EventKind};

/// How a registry row's body is treated by
/// [`EventRegistry::decode`](crate::registry::EventRegistry::decode).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum EventCodec {
    /// Fields are decoded into an [`EventBody`] variant.
    Structured,
    /// The body is carried verbatim as [`EventBody::Unknown`]. The default for
    /// ids inserted by a caller, so an id with no codec in this build survives
    /// a read/write round trip.
    #[default]
    Opaque,
}

/// One decoded group-0 event body.
///
/// Variant names are the registry names; the discriminant order is the on-disk
/// ordinal order. [`EventBody::Unknown`] is the passthrough for ids this build
/// has no codec for, and for a table row marked [`EventCodec::Opaque`].
#[derive(Debug, Clone, PartialEq)]
pub enum EventBody {
    TickMarker(Option<i64>),
    RawNetwork(RawNetworkPacket),
    Position { x: f64, y: f64, z: f64 },
    RelativePosition { dx: f64, dy: f64, dz: f64 },
    Look { yaw: f32, pitch: f32 },
    SnapshotStart { id: String },
    SnapshotEnd,
    HeldItem { slot: i32 },
    SwingHand { hand: i32 },
    SetSprinting { sprinting: bool },
    OpenInventory,
    OpenChat { message: String },
    CloseScreen,
    MovementInput { forward: f32, strafe: f32, jumping: bool, sneaking: bool },
    ScreenAlignment { alignment: i32, width: i32, height: i32 },
    CursorPosition { x: i32, y: i32 },
    MouseInput { button: i32, pressed: bool },
    Nameplate { uuid: [u8; 16], text: String },
    PlayerAnimation { entity_id: i32, animation: i32 },
    UseItemOnBlock { position: i64, face: i32, hit_x: f32, hit_y: f32, hit_z: f32 },
    UseItem { hand: i32 },
    SetPaused { paused: bool },
    StartUsingItem { hand: i32 },
    StopUsingItem,
    ResetLevel,
    ServerPack { url: String, hash: Vec<u8> },
    ProtobufMessage { data: Vec<u8> },
    Keybind { name: String, pressed: bool },
    SettingValue { key: String, value: String },
    ModuleConfig { module: String, config: String },
    ButtonState { name: String, state: bool },
    HudPosition { element: String, x: i32, y: i32 },
    Disconnect { reason: String },
    MouseWheel { delta: f64 },
    PickBlock,
    DropItem { all: bool },
    MessageSignature { signature: Vec<u8> },
    WorldBorder { center_x: f64, center_z: f64, size: f64 },
    ServerHologram { text: String, x: f64, y: f64, z: f64 },
    Waypoint { name: String, x: f64, y: f64, z: f64, color: i32 },
    Beam { x1: f64, y1: f64, z1: f64, x2: f64, y2: f64, z2: f64, color: i32 },
    ClientPack { url: String, hash: Vec<u8> },
    ServerSettingOverride { key: String, value: String },
    AttackStrength { strength: f32 },
    Location { name: String, x: f64, y: f64, z: f64 },
    SnapshotLoad { id: String },
    Attack { entity_id: i32 },
    HypixelLocation { location: String },
    ClickHandler { button: i32, x: i32, y: i32 },
    ItemSwap { slot: i32 },
    /// An id with no codec here, or a body a table chose to keep opaque.
    Unknown { id: i32, body: Vec<u8> },
}

impl EventBody {
    /// Passthrough for `id`.
    pub fn unknown(id: i32, body: impl Into<Vec<u8>>) -> Self {
        Self::Unknown {
            id,
            body: body.into(),
        }
    }

    /// The group-0 ordinal this event is stored under.
    pub fn id(&self) -> i32 {
        match self {
            Self::TickMarker(_) => 0,
            Self::RawNetwork(_) => 1,
            Self::Position { .. } => 2,
            Self::RelativePosition { .. } => 3,
            Self::Look { .. } => 4,
            Self::SnapshotStart { .. } => 5,
            Self::SnapshotEnd => 6,
            Self::HeldItem { .. } => 7,
            Self::SwingHand { .. } => 8,
            Self::SetSprinting { .. } => 9,
            Self::OpenInventory => 10,
            Self::OpenChat { .. } => 11,
            Self::CloseScreen => 12,
            Self::MovementInput { .. } => 13,
            Self::ScreenAlignment { .. } => 14,
            Self::CursorPosition { .. } => 15,
            Self::MouseInput { .. } => 16,
            Self::Nameplate { .. } => 17,
            Self::PlayerAnimation { .. } => 18,
            Self::UseItemOnBlock { .. } => 19,
            Self::UseItem { .. } => 20,
            Self::SetPaused { .. } => 21,
            Self::StartUsingItem { .. } => 22,
            Self::StopUsingItem => 23,
            Self::ResetLevel => 24,
            Self::ServerPack { .. } => 25,
            Self::ProtobufMessage { .. } => 26,
            Self::Keybind { .. } => 27,
            Self::SettingValue { .. } => 28,
            Self::ModuleConfig { .. } => 29,
            Self::ButtonState { .. } => 30,
            Self::HudPosition { .. } => 31,
            Self::Disconnect { .. } => 32,
            Self::MouseWheel { .. } => 33,
            Self::PickBlock => 34,
            Self::DropItem { .. } => 35,
            Self::MessageSignature { .. } => 36,
            Self::WorldBorder { .. } => 37,
            Self::ServerHologram { .. } => 38,
            Self::Waypoint { .. } => 39,
            Self::Beam { .. } => 40,
            Self::ClientPack { .. } => 41,
            Self::ServerSettingOverride { .. } => 42,
            Self::AttackStrength { .. } => 43,
            Self::Location { .. } => 44,
            Self::SnapshotLoad { .. } => 45,
            Self::Attack { .. } => 46,
            Self::HypixelLocation { .. } => 47,
            Self::ClickHandler { .. } => 48,
            Self::ItemSwap { .. } => 49,
            Self::Unknown { id, .. } => *id,
        }
    }

    /// Registry name, `Unknown(<id>)` when the id is not in group 0.
    pub fn name(&self) -> std::borrow::Cow<'static, str> {
        registry::name_of(self.id())
    }

    /// Registry category, when the id is in group 0.
    pub fn kind(&self) -> Option<EventKind> {
        registry::lookup(self.id()).map(|info| info.kind)
    }

    /// Whether the body was carried verbatim.
    pub fn is_unknown(&self) -> bool {
        matches!(self, Self::Unknown { .. })
    }

    /// Decode one body under its group-0 id.
    ///
    /// Ids 0-49 are parsed strictly: a short body, a bad length or trailing
    /// bytes is an error naming the id. Every other id is returned as
    /// [`EventBody::Unknown`] without looking at the bytes.
    pub fn decode(id: i32, body: &[u8]) -> Result<Self> {
        let mut c = Cursor::new(body);
        let event = match id {
            0 => {
                if c.is_empty() {
                    Self::TickMarker(None)
                } else {
                    Self::TickMarker(Some(c.read_varlong()?))
                }
            }
            1 => Self::RawNetwork(RawNetworkPacket {
                packet_id: c.read_varint()?,
                data: loader::read_byte_array(&mut c)?.to_vec(),
                direction: c.read_varint()?,
                state: c.read_varint()?,
            }),
            2 => Self::Position {
                x: c.read_double()?,
                y: c.read_double()?,
                z: c.read_double()?,
            },
            3 => Self::RelativePosition {
                dx: c.read_double()?,
                dy: c.read_double()?,
                dz: c.read_double()?,
            },
            4 => Self::Look {
                yaw: c.read_float()?,
                pitch: c.read_float()?,
            },
            5 => Self::SnapshotStart {
                id: loader::read_string(&mut c)?,
            },
            6 => Self::SnapshotEnd,
            7 => Self::HeldItem {
                slot: c.read_varint()?,
            },
            8 => Self::SwingHand {
                hand: c.read_varint()?,
            },
            9 => Self::SetSprinting {
                sprinting: c.read_bool()?,
            },
            10 => Self::OpenInventory,
            11 => Self::OpenChat {
                message: loader::read_string(&mut c)?,
            },
            12 => Self::CloseScreen,
            13 => Self::MovementInput {
                forward: c.read_float()?,
                strafe: c.read_float()?,
                jumping: c.read_bool()?,
                sneaking: c.read_bool()?,
            },
            14 => Self::ScreenAlignment {
                alignment: c.read_varint()?,
                width: c.read_varint()?,
                height: c.read_varint()?,
            },
            15 => Self::CursorPosition {
                x: c.read_int()?,
                y: c.read_int()?,
            },
            16 => Self::MouseInput {
                button: c.read_varint()?,
                pressed: c.read_bool()?,
            },
            17 => Self::Nameplate {
                uuid: c.read_uuid()?,
                text: loader::read_string(&mut c)?,
            },
            18 => Self::PlayerAnimation {
                entity_id: c.read_varint()?,
                animation: c.read_varint()?,
            },
            19 => Self::UseItemOnBlock {
                position: c.read_long()?,
                face: c.read_varint()?,
                hit_x: c.read_float()?,
                hit_y: c.read_float()?,
                hit_z: c.read_float()?,
            },
            20 => Self::UseItem {
                hand: c.read_varint()?,
            },
            21 => Self::SetPaused {
                paused: c.read_bool()?,
            },
            22 => Self::StartUsingItem {
                hand: c.read_varint()?,
            },
            23 => Self::StopUsingItem,
            24 => Self::ResetLevel,
            25 => Self::ServerPack {
                url: loader::read_string(&mut c)?,
                hash: loader::read_byte_array(&mut c)?.to_vec(),
            },
            26 => Self::ProtobufMessage {
                data: loader::read_byte_array(&mut c)?.to_vec(),
            },
            27 => Self::Keybind {
                name: loader::read_string(&mut c)?,
                pressed: c.read_bool()?,
            },
            28 => Self::SettingValue {
                key: loader::read_string(&mut c)?,
                value: loader::read_string(&mut c)?,
            },
            29 => Self::ModuleConfig {
                module: loader::read_string(&mut c)?,
                config: loader::read_string(&mut c)?,
            },
            30 => Self::ButtonState {
                name: loader::read_string(&mut c)?,
                state: c.read_bool()?,
            },
            31 => Self::HudPosition {
                element: loader::read_string(&mut c)?,
                x: c.read_int()?,
                y: c.read_int()?,
            },
            32 => Self::Disconnect {
                reason: loader::read_string(&mut c)?,
            },
            33 => Self::MouseWheel {
                delta: c.read_double()?,
            },
            34 => Self::PickBlock,
            35 => Self::DropItem {
                all: c.read_bool()?,
            },
            36 => Self::MessageSignature {
                signature: loader::read_byte_array(&mut c)?.to_vec(),
            },
            37 => Self::WorldBorder {
                center_x: c.read_double()?,
                center_z: c.read_double()?,
                size: c.read_double()?,
            },
            38 => Self::ServerHologram {
                text: loader::read_string(&mut c)?,
                x: c.read_double()?,
                y: c.read_double()?,
                z: c.read_double()?,
            },
            39 => Self::Waypoint {
                name: loader::read_string(&mut c)?,
                x: c.read_double()?,
                y: c.read_double()?,
                z: c.read_double()?,
                color: c.read_int()?,
            },
            40 => Self::Beam {
                x1: c.read_double()?,
                y1: c.read_double()?,
                z1: c.read_double()?,
                x2: c.read_double()?,
                y2: c.read_double()?,
                z2: c.read_double()?,
                color: c.read_int()?,
            },
            41 => Self::ClientPack {
                url: loader::read_string(&mut c)?,
                hash: loader::read_byte_array(&mut c)?.to_vec(),
            },
            42 => Self::ServerSettingOverride {
                key: loader::read_string(&mut c)?,
                value: loader::read_string(&mut c)?,
            },
            43 => Self::AttackStrength {
                strength: c.read_float()?,
            },
            44 => Self::Location {
                name: loader::read_string(&mut c)?,
                x: c.read_double()?,
                y: c.read_double()?,
                z: c.read_double()?,
            },
            45 => Self::SnapshotLoad {
                id: loader::read_string(&mut c)?,
            },
            46 => Self::Attack {
                entity_id: c.read_varint()?,
            },
            47 => Self::HypixelLocation {
                location: loader::read_string(&mut c)?,
            },
            48 => Self::ClickHandler {
                button: c.read_varint()?,
                x: c.read_int()?,
                y: c.read_int()?,
            },
            49 => Self::ItemSwap {
                slot: c.read_varint()?,
            },
            other => return Ok(Self::Unknown { id: other, body: body.to_vec() }),
        };

        if !c.is_empty() {
            return Err(ReplayError::Format(format!(
                "event {id} ({}): {} trailing bytes",
                registry::name_of(id),
                c.remaining()
            )));
        }
        Ok(event)
    }

    /// Encode one body. A known id writes its fields in the same order
    /// [`EventBody::decode`] reads them; an unknown id writes its stored bytes.
    pub fn encode(&self) -> Result<Vec<u8>> {
        let mut w = Writer::new();
        match self {
            Self::TickMarker(time) => {
                if let Some(time) = time {
                    w.write_varlong(*time);
                }
            }
            Self::RawNetwork(packet) => {
                w.write_varint(packet.packet_id);
                w.write_byte_array(&packet.data);
                w.write_varint(packet.direction);
                w.write_varint(packet.state);
            }
            Self::Position { x, y, z } => {
                w.write_double(*x);
                w.write_double(*y);
                w.write_double(*z);
            }
            Self::RelativePosition { dx, dy, dz } => {
                w.write_double(*dx);
                w.write_double(*dy);
                w.write_double(*dz);
            }
            Self::Look { yaw, pitch } => {
                w.write_float(*yaw);
                w.write_float(*pitch);
            }
            Self::SnapshotStart { id } => w.write_string(id),
            Self::SnapshotEnd => {}
            Self::HeldItem { slot } => w.write_varint(*slot),
            Self::SwingHand { hand } => w.write_varint(*hand),
            Self::SetSprinting { sprinting } => w.write_bool(*sprinting),
            Self::OpenInventory => {}
            Self::OpenChat { message } => w.write_string(message),
            Self::CloseScreen => {}
            Self::MovementInput {
                forward,
                strafe,
                jumping,
                sneaking,
            } => {
                w.write_float(*forward);
                w.write_float(*strafe);
                w.write_bool(*jumping);
                w.write_bool(*sneaking);
            }
            Self::ScreenAlignment {
                alignment,
                width,
                height,
            } => {
                w.write_varint(*alignment);
                w.write_varint(*width);
                w.write_varint(*height);
            }
            Self::CursorPosition { x, y } => {
                w.write_int(*x);
                w.write_int(*y);
            }
            Self::MouseInput { button, pressed } => {
                w.write_varint(*button);
                w.write_bool(*pressed);
            }
            Self::Nameplate { uuid, text } => {
                w.write_uuid(uuid);
                w.write_string(text);
            }
            Self::PlayerAnimation {
                entity_id,
                animation,
            } => {
                w.write_varint(*entity_id);
                w.write_varint(*animation);
            }
            Self::UseItemOnBlock {
                position,
                face,
                hit_x,
                hit_y,
                hit_z,
            } => {
                w.write_long(*position);
                w.write_varint(*face);
                w.write_float(*hit_x);
                w.write_float(*hit_y);
                w.write_float(*hit_z);
            }
            Self::UseItem { hand } => w.write_varint(*hand),
            Self::SetPaused { paused } => w.write_bool(*paused),
            Self::StartUsingItem { hand } => w.write_varint(*hand),
            Self::StopUsingItem => {}
            Self::ResetLevel => {}
            Self::ServerPack { url, hash } => {
                w.write_string(url);
                w.write_byte_array(hash);
            }
            Self::ProtobufMessage { data } => w.write_byte_array(data),
            Self::Keybind { name, pressed } => {
                w.write_string(name);
                w.write_bool(*pressed);
            }
            Self::SettingValue { key, value } => {
                w.write_string(key);
                w.write_string(value);
            }
            Self::ModuleConfig { module, config } => {
                w.write_string(module);
                w.write_string(config);
            }
            Self::ButtonState { name, state } => {
                w.write_string(name);
                w.write_bool(*state);
            }
            Self::HudPosition { element, x, y } => {
                w.write_string(element);
                w.write_int(*x);
                w.write_int(*y);
            }
            Self::Disconnect { reason } => w.write_string(reason),
            Self::MouseWheel { delta } => w.write_double(*delta),
            Self::PickBlock => {}
            Self::DropItem { all } => w.write_bool(*all),
            Self::MessageSignature { signature } => w.write_byte_array(signature),
            Self::WorldBorder {
                center_x,
                center_z,
                size,
            } => {
                w.write_double(*center_x);
                w.write_double(*center_z);
                w.write_double(*size);
            }
            Self::ServerHologram { text, x, y, z } => {
                w.write_string(text);
                w.write_double(*x);
                w.write_double(*y);
                w.write_double(*z);
            }
            Self::Waypoint {
                name,
                x,
                y,
                z,
                color,
            } => {
                w.write_string(name);
                w.write_double(*x);
                w.write_double(*y);
                w.write_double(*z);
                w.write_int(*color);
            }
            Self::Beam {
                x1,
                y1,
                z1,
                x2,
                y2,
                z2,
                color,
            } => {
                w.write_double(*x1);
                w.write_double(*y1);
                w.write_double(*z1);
                w.write_double(*x2);
                w.write_double(*y2);
                w.write_double(*z2);
                w.write_int(*color);
            }
            Self::ClientPack { url, hash } => {
                w.write_string(url);
                w.write_byte_array(hash);
            }
            Self::ServerSettingOverride { key, value } => {
                w.write_string(key);
                w.write_string(value);
            }
            Self::AttackStrength { strength } => w.write_float(*strength),
            Self::Location { name, x, y, z } => {
                w.write_string(name);
                w.write_double(*x);
                w.write_double(*y);
                w.write_double(*z);
            }
            Self::SnapshotLoad { id } => w.write_string(id),
            Self::Attack { entity_id } => w.write_varint(*entity_id),
            Self::HypixelLocation { location } => w.write_string(location),
            Self::ClickHandler { button, x, y } => {
                w.write_varint(*button);
                w.write_int(*x);
                w.write_int(*y);
            }
            Self::ItemSwap { slot } => w.write_varint(*slot),
            Self::Unknown { body, .. } => return Ok(body.clone()),
        }
        Ok(w.into_inner())
    }

    /// Decode the stream form: `varint id` followed by the body.
    pub fn decode_payload(payload: &[u8]) -> Result<Self> {
        let (id, used) = ojbs_proto::varint::read_varint(payload)
            .map_err(|e| ReplayError::Format(format!("event id: {e}")))?;
        Self::decode(id, &payload[used..])
    }

    /// Encode the stream form: `varint id` followed by the body.
    pub fn encode_payload(&self) -> Result<Vec<u8>> {
        let mut out = Vec::new();
        ojbs_proto::varint::write_varint(&mut out, self.id());
        out.extend_from_slice(&self.encode()?);
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::loader::{DIRECTION_CLIENTBOUND, STATE_PLAY};

    fn samples() -> Vec<EventBody> {
        vec![
            EventBody::TickMarker(Some(1_234)),
            EventBody::RawNetwork(RawNetworkPacket {
                packet_id: 0x26,
                data: vec![1, 2, 3],
                direction: DIRECTION_CLIENTBOUND,
                state: STATE_PLAY,
            }),
            EventBody::Position {
                x: 12.5,
                y: 64.0,
                z: -8.25,
            },
            EventBody::RelativePosition {
                dx: 0.5,
                dy: -0.25,
                dz: 1.0,
            },
            EventBody::Look {
                yaw: 90.0,
                pitch: -12.5,
            },
            EventBody::SnapshotStart {
                id: "snap-1".into(),
            },
            EventBody::SnapshotEnd,
            EventBody::HeldItem { slot: 3 },
            EventBody::SwingHand { hand: 1 },
            EventBody::SetSprinting { sprinting: true },
            EventBody::OpenInventory,
            EventBody::OpenChat {
                message: "gg h\u{e9}llo".into(),
            },
            EventBody::CloseScreen,
            EventBody::MovementInput {
                forward: 1.0,
                strafe: -0.5,
                jumping: true,
                sneaking: false,
            },
            EventBody::ScreenAlignment {
                alignment: 2,
                width: 1920,
                height: 1080,
            },
            EventBody::CursorPosition { x: 640, y: 360 },
            EventBody::MouseInput {
                button: 0,
                pressed: true,
            },
            EventBody::Nameplate {
                uuid: [7u8; 16],
                text: "killywilly".into(),
            },
            EventBody::PlayerAnimation {
                entity_id: 42,
                animation: 3,
            },
            EventBody::UseItemOnBlock {
                position: 0x0000_0000_0400_0000,
                face: 1,
                hit_x: 0.5,
                hit_y: 1.0,
                hit_z: 0.25,
            },
            EventBody::UseItem { hand: 0 },
            EventBody::SetPaused { paused: true },
            EventBody::StartUsingItem { hand: 1 },
            EventBody::StopUsingItem,
            EventBody::ResetLevel,
            EventBody::ServerPack {
                url: "https://example.invalid/pack.zip".into(),
                hash: vec![0xaa; 20],
            },
            EventBody::ProtobufMessage {
                data: vec![0x08, 0x96, 0x01],
            },
            EventBody::Keybind {
                name: "key.zoom".into(),
                pressed: true,
            },
            EventBody::SettingValue {
                key: "module.replaymod".into(),
                value: "true".into(),
            },
            EventBody::ModuleConfig {
                module: "replaymod".into(),
                config: "{\"autoStart\":true}".into(),
            },
            EventBody::ButtonState {
                name: "record".into(),
                state: false,
            },
            EventBody::HudPosition {
                element: "fps".into(),
                x: 4,
                y: 4,
            },
            EventBody::Disconnect {
                reason: "connection reset".into(),
            },
            EventBody::MouseWheel { delta: -2.0 },
            EventBody::PickBlock,
            EventBody::DropItem { all: true },
            EventBody::MessageSignature {
                signature: vec![0x11; 32],
            },
            EventBody::WorldBorder {
                center_x: 0.0,
                center_z: 0.0,
                size: 29_999_984.0,
            },
            EventBody::ServerHologram {
                text: "\u{a7}6shop".into(),
                x: 1.0,
                y: 70.0,
                z: -1.0,
            },
            EventBody::Waypoint {
                name: "base".into(),
                x: 100.0,
                y: 64.0,
                z: -200.0,
                color: 0x00ff_00ff,
            },
            EventBody::Beam {
                x1: 0.0,
                y1: 0.0,
                z1: 0.0,
                x2: 1.0,
                y2: 2.0,
                z2: 3.0,
                color: 0x0000_ff00,
            },
            EventBody::ClientPack {
                url: "https://example.invalid/client.zip".into(),
                hash: vec![0xbb; 20],
            },
            EventBody::ServerSettingOverride {
                key: "chat.opacity".into(),
                value: "0.5".into(),
            },
            EventBody::AttackStrength { strength: 0.75 },
            EventBody::Location {
                name: "hub".into(),
                x: 0.5,
                y: 65.0,
                z: 0.5,
            },
            EventBody::SnapshotLoad {
                id: "snap-1".into(),
            },
            EventBody::Attack { entity_id: 7 },
            EventBody::HypixelLocation {
                location: "lobby-1".into(),
            },
            EventBody::ClickHandler {
                button: 1,
                x: 12,
                y: 34,
            },
            EventBody::ItemSwap { slot: 9 },
        ]
    }

    #[test]
    fn every_group_0_id_round_trips() {
        let samples = samples();
        let ids: Vec<i32> = samples.iter().map(EventBody::id).collect();
        assert_eq!(ids, (0..50).collect::<Vec<_>>(), "one sample per id, in order");

        for sample in samples {
            let id = sample.id();
            let body = sample.encode().unwrap();
            assert_eq!(
                EventBody::decode(id, &body).unwrap(),
                sample,
                "id {id} ({})",
                registry::name_of(id)
            );
            let payload = sample.encode_payload().unwrap();
            assert_eq!(EventBody::decode_payload(&payload).unwrap(), sample);
        }
    }

    #[test]
    fn golden_bytes_from_the_re_doc() {
        // TickMarker: one VarLong of milliseconds. 300 = 0xAC 0x02.
        let marker = EventBody::TickMarker(Some(300));
        assert_eq!(marker.encode().unwrap(), vec![0xac, 0x02]);
        assert_eq!(EventBody::decode(0, &[0xac, 0x02]).unwrap(), marker);
        // Empty body: time unknown.
        assert_eq!(
            EventBody::TickMarker(None).encode().unwrap(),
            Vec::<u8>::new()
        );
        assert_eq!(EventBody::decode(0, &[]).unwrap(), EventBody::TickMarker(None));

        // RawNetwork: varint id 0x26, byte[] [1,2,3], direction 0, state 3.
        let raw = EventBody::RawNetwork(RawNetworkPacket {
            packet_id: 0x26,
            data: vec![1, 2, 3],
            direction: DIRECTION_CLIENTBOUND,
            state: STATE_PLAY,
        });
        let golden = vec![0x26, 0x03, 0x01, 0x02, 0x03, 0x00, 0x03];
        assert_eq!(raw.encode().unwrap(), golden);
        assert_eq!(EventBody::decode(1, &golden).unwrap(), raw);
        assert_eq!(
            raw.encode().unwrap(),
            loader::encode_raw_network(match &raw {
                EventBody::RawNetwork(packet) => packet,
                _ => unreachable!(),
            })
        );
    }

    #[test]
    fn unknown_ids_pass_through_verbatim() {
        for (id, body) in [
            (50, vec![0xde, 0xad]),
            (-1, vec![]),
            (i32::MAX, vec![0xff; 5]),
        ] {
            let event = EventBody::decode(id, &body).unwrap();
            assert_eq!(
                event,
                EventBody::Unknown {
                    id,
                    body: body.clone()
                }
            );
            assert!(event.is_unknown());
            assert_eq!(event.encode().unwrap(), body);
            assert_eq!(event.id(), id);
        }
        // The payload form keeps an unknown id too: 50 = 0x32.
        assert_eq!(
            EventBody::decode_payload(&[0x32, 0xde, 0xad]).unwrap(),
            EventBody::Unknown {
                id: 50,
                body: vec![0xde, 0xad]
            }
        );
        // Unknown ids never get a kind from the static table.
        assert_eq!(EventBody::unknown(50, vec![]).kind(), None);
    }

    #[test]
    fn known_ids_fail_closed() {
        // Position needs 24 bytes; 8 is short.
        assert!(matches!(
            EventBody::decode(2, &[0u8; 8]),
            Err(ReplayError::Truncated { .. })
        ));
        // Look is exactly two floats; a ninth byte is trailing garbage.
        assert!(matches!(
            EventBody::decode(4, &[0u8; 9]),
            Err(ReplayError::Format(_))
        ));
        // A unit body that is not empty.
        assert!(matches!(
            EventBody::decode(6, &[0]),
            Err(ReplayError::Format(_))
        ));
        // A missing varint.
        assert!(EventBody::decode(7, &[]).is_err());
        // A string length past the ByteBufLoader cap.
        let mut hostile = Vec::new();
        ojbs_proto::varint::write_varint(&mut hostile, 40_000);
        hostile.extend(std::iter::repeat(b'a').take(40_000));
        assert!(matches!(
            EventBody::decode(5, &hostile),
            Err(ReplayError::Bounds { .. })
        ));
        // An id varint that never ends.
        assert!(EventBody::decode_payload(&[0xff; 6]).is_err());
    }

    #[test]
    fn names_and_kinds_come_from_the_registry() {
        let position = EventBody::Position {
            x: 0.0,
            y: 0.0,
            z: 0.0,
        };
        assert_eq!(position.name(), "Position");
        assert_eq!(position.kind(), Some(EventKind::Transform));
        assert_eq!(samples().len(), registry::LUNAR_EVENT_COUNT);
    }
}
