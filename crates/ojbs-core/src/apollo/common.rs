//! Shared Apollo message types (`lunarclient.apollo.common.v1.*`) and protobuf well-known
//! types (`Duration`, `Value`, `Struct`, `ListValue`) used by the module codecs.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::wire::{
    check_capacity, guard_len, put_double, put_double_always, put_fixed64, put_int64,
    put_packed_bool, put_packed_f32, put_packed_i32, put_string_always, read_message,
    read_repeated_bool, read_repeated_f32, read_repeated_i32, read_repeated_string, MAX_DEPTH,
};
use super::{
    decode_block_location, decode_color, encode_block_location, expect_wire, put_float, put_int32,
    put_message, put_string, put_tag, put_varint, ApolloError, BlockLocation, Reader,
};

// ---------------------------------------------------------------------------------------------
// lunarclient.apollo.common.v1.Uuid
// ---------------------------------------------------------------------------------------------

/// `lunarclient.apollo.common.v1.Uuid`: two `fixed64` halves (wire type 1).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Uuid {
    pub high64: u64,
    pub low64: u64,
}

impl Uuid {
    pub const fn from_u128(bits: u128) -> Self {
        Self {
            high64: (bits >> 64) as u64,
            low64: bits as u64,
        }
    }

    pub const fn to_u128(self) -> u128 {
        ((self.high64 as u128) << 64) | self.low64 as u128
    }
}

pub fn decode_uuid(bytes: &[u8]) -> Result<Uuid, ApolloError> {
    guard_len(bytes)?;
    let mut out = Uuid::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                expect_wire(field, wire, 1)?;
                out.high64 = r.fixed64()?;
            }
            2 => {
                expect_wire(field, wire, 1)?;
                out.low64 = r.fixed64()?;
            }
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_uuid(uuid: &Uuid) -> Vec<u8> {
    let mut out = Vec::new();
    if uuid.high64 != 0 {
        put_fixed64(&mut out, 1, uuid.high64);
    }
    if uuid.low64 != 0 {
        put_fixed64(&mut out, 2, uuid.low64);
    }
    out
}

// ---------------------------------------------------------------------------------------------
// lunarclient.apollo.common.v1.Location / Cuboid2D
// ---------------------------------------------------------------------------------------------

/// `lunarclient.apollo.common.v1.Location`: world name plus `double` coordinates.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Location {
    pub world: String,
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl Location {
    pub fn dimension(&self) -> i32 {
        super::dimension_for_world(&self.world)
    }
}

pub fn decode_location(bytes: &[u8]) -> Result<Location, ApolloError> {
    guard_len(bytes)?;
    let mut out = Location::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                expect_wire(field, wire, 2)?;
                out.world = r.string()?;
            }
            2 => {
                expect_wire(field, wire, 1)?;
                out.x = r.double()?;
            }
            3 => {
                expect_wire(field, wire, 1)?;
                out.y = r.double()?;
            }
            4 => {
                expect_wire(field, wire, 1)?;
                out.z = r.double()?;
            }
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_location(location: &Location) -> Vec<u8> {
    let mut out = Vec::new();
    put_string(&mut out, 1, &location.world);
    put_double(&mut out, 2, location.x);
    put_double(&mut out, 3, location.y);
    put_double(&mut out, 4, location.z);
    out
}

/// `lunarclient.apollo.common.v1.Cuboid2D`: four `double` bounds.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Cuboid2D {
    pub min_x: f64,
    pub min_z: f64,
    pub max_x: f64,
    pub max_z: f64,
}

pub fn decode_cuboid2d(bytes: &[u8]) -> Result<Cuboid2D, ApolloError> {
    guard_len(bytes)?;
    let mut out = Cuboid2D::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                expect_wire(field, wire, 1)?;
                out.min_x = r.double()?;
            }
            2 => {
                expect_wire(field, wire, 1)?;
                out.min_z = r.double()?;
            }
            3 => {
                expect_wire(field, wire, 1)?;
                out.max_x = r.double()?;
            }
            4 => {
                expect_wire(field, wire, 1)?;
                out.max_z = r.double()?;
            }
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_cuboid2d(bounds: &Cuboid2D) -> Vec<u8> {
    let mut out = Vec::new();
    put_double(&mut out, 1, bounds.min_x);
    put_double(&mut out, 2, bounds.min_z);
    put_double(&mut out, 3, bounds.max_x);
    put_double(&mut out, 4, bounds.max_z);
    out
}

/// `lunarclient.apollo.common.v1.Cuboid3D`: six `double` bounds.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Cuboid3D {
    pub min_x: f64,
    pub min_y: f64,
    pub min_z: f64,
    pub max_x: f64,
    pub max_y: f64,
    pub max_z: f64,
}

pub fn decode_cuboid3d(bytes: &[u8]) -> Result<Cuboid3D, ApolloError> {
    guard_len(bytes)?;
    let mut out = Cuboid3D::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                expect_wire(field, wire, 1)?;
                out.min_x = r.double()?;
            }
            2 => {
                expect_wire(field, wire, 1)?;
                out.min_y = r.double()?;
            }
            3 => {
                expect_wire(field, wire, 1)?;
                out.min_z = r.double()?;
            }
            4 => {
                expect_wire(field, wire, 1)?;
                out.max_x = r.double()?;
            }
            5 => {
                expect_wire(field, wire, 1)?;
                out.max_y = r.double()?;
            }
            6 => {
                expect_wire(field, wire, 1)?;
                out.max_z = r.double()?;
            }
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_cuboid3d(bounds: &Cuboid3D) -> Vec<u8> {
    let mut out = Vec::new();
    put_double(&mut out, 1, bounds.min_x);
    put_double(&mut out, 2, bounds.min_y);
    put_double(&mut out, 3, bounds.min_z);
    put_double(&mut out, 4, bounds.max_x);
    put_double(&mut out, 5, bounds.max_y);
    put_double(&mut out, 6, bounds.max_z);
    out
}

/// `lunarclient.apollo.common.v1.PlayerLocation`: a [`Location`] plus view angles.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct PlayerLocation {
    pub location: Option<Location>,
    pub yaw: f32,
    pub pitch: f32,
}

pub fn decode_player_location(bytes: &[u8]) -> Result<PlayerLocation, ApolloError> {
    guard_len(bytes)?;
    let mut out = PlayerLocation::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                let body = read_message(&mut r, field, wire)?;
                out.location = Some(decode_location(body)?);
            }
            2 => {
                expect_wire(field, wire, 5)?;
                out.yaw = r.float()?;
            }
            3 => {
                expect_wire(field, wire, 5)?;
                out.pitch = r.float()?;
            }
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_player_location(location: &PlayerLocation) -> Vec<u8> {
    let mut out = Vec::new();
    if let Some(inner) = &location.location {
        put_message(&mut out, 1, &encode_location(inner));
    }
    put_float(&mut out, 2, location.yaw);
    put_float(&mut out, 3, location.pitch);
    out
}

// ---------------------------------------------------------------------------------------------
// google.protobuf.Duration
// ---------------------------------------------------------------------------------------------

/// `google.protobuf.Duration`: field 1 `int64 seconds`, field 2 `int32 nanos` (both varints,
/// not zigzag).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Duration {
    pub seconds: i64,
    pub nanos: i32,
}

impl Duration {
    pub const fn from_seconds(seconds: i64) -> Self {
        Self { seconds, nanos: 0 }
    }

    pub const fn from_nanos(seconds: i64, nanos: i32) -> Self {
        Self { seconds, nanos }
    }

    pub const fn from_millis(millis: i64) -> Self {
        Self {
            seconds: millis / 1000,
            nanos: ((millis % 1000) * 1_000_000) as i32,
        }
    }

    pub fn as_secs_f64(&self) -> f64 {
        self.seconds as f64 + self.nanos as f64 / 1_000_000_000.0
    }

    pub fn as_millis(&self) -> i64 {
        self.seconds
            .saturating_mul(1000)
            .saturating_add((self.nanos / 1_000_000) as i64)
    }
}

pub fn decode_duration(bytes: &[u8]) -> Result<Duration, ApolloError> {
    guard_len(bytes)?;
    let mut out = Duration::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                expect_wire(field, wire, 0)?;
                out.seconds = r.int64()?;
            }
            2 => {
                expect_wire(field, wire, 0)?;
                out.nanos = r.int32()?;
            }
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_duration(duration: &Duration) -> Vec<u8> {
    let mut out = Vec::new();
    put_int64(&mut out, 1, duration.seconds);
    if duration.nanos != 0 {
        put_int32(&mut out, 2, duration.nanos);
    }
    out
}

/// `google.protobuf.Timestamp`: field 1 `int64 seconds` since the Unix epoch, field 2
/// `int32 nanos` (both varints).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Timestamp {
    pub seconds: i64,
    pub nanos: i32,
}

impl Timestamp {
    pub const fn from_seconds(seconds: i64) -> Self {
        Self { seconds, nanos: 0 }
    }
}

pub fn decode_timestamp(bytes: &[u8]) -> Result<Timestamp, ApolloError> {
    guard_len(bytes)?;
    let mut out = Timestamp::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                expect_wire(field, wire, 0)?;
                out.seconds = r.int64()?;
            }
            2 => {
                expect_wire(field, wire, 0)?;
                out.nanos = r.int32()?;
            }
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_timestamp(timestamp: &Timestamp) -> Vec<u8> {
    let mut out = Vec::new();
    put_int64(&mut out, 1, timestamp.seconds);
    if timestamp.nanos != 0 {
        put_int32(&mut out, 2, timestamp.nanos);
    }
    out
}

// ---------------------------------------------------------------------------------------------
// lunarclient.apollo.common.v1.Component
// ---------------------------------------------------------------------------------------------

/// `Component.TextDecorator` numeric values (proto3 open enum; [`Component::decorators`]
/// keeps raw `i32` so unknown values survive a round trip).
#[repr(i32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TextDecorator {
    Unspecified = 0,
    Obfuscated = 1,
    Bold = 2,
    Strikethrough = 3,
    Underlined = 4,
    Italic = 5,
}

/// `lunarclient.apollo.common.v1.Component` (deprecated in favour of Adventure JSON, still
/// referenced by `DisplayTitleMessage.message` and `TeamMember.player_display_name`).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Component {
    pub content: String,
    pub color: Option<u32>,
    /// `TextDecorator` values, in wire order.
    pub decorators: Vec<i32>,
    pub children: Vec<Component>,
}

pub fn decode_component(bytes: &[u8]) -> Result<Component, ApolloError> {
    guard_len(bytes)?;
    decode_component_depth(bytes, 0)
}

fn decode_component_depth(bytes: &[u8], depth: u32) -> Result<Component, ApolloError> {
    if depth >= MAX_DEPTH {
        return Err(ApolloError::RecursionLimit);
    }
    let mut out = Component::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                expect_wire(field, wire, 2)?;
                out.content = r.string()?;
            }
            2 => {
                expect_wire(field, wire, 2)?;
                let body = r.bytes()?;
                out.color = Some(decode_color(body)?);
            }
            3 => read_repeated_i32(&mut r, field, wire, &mut out.decorators, false)?,
            4 => {
                expect_wire(field, wire, 2)?;
                let body = r.bytes()?;
                check_capacity(out.children.len(), 1)?;
                out.children.push(decode_component_depth(body, depth + 1)?);
            }
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_component(component: &Component) -> Vec<u8> {
    let mut out = Vec::new();
    put_string(&mut out, 1, &component.content);
    if let Some(argb) = component.color {
        put_message(&mut out, 2, &encode_color_argb(argb));
    }
    put_packed_i32(&mut out, 3, &component.decorators);
    for child in &component.children {
        put_message(&mut out, 4, &encode_component(child));
    }
    out
}

// ---------------------------------------------------------------------------------------------
// lunarclient.apollo.common.v1.Icon family
// ---------------------------------------------------------------------------------------------

/// `lunarclient.apollo.common.v1.Color` body. `Color.color` is an `int32` carrying ARGB bits;
/// zero is the proto3 default and omitted.
pub(super) fn encode_color_argb(argb: u32) -> Vec<u8> {
    let mut out = Vec::new();
    if argb != 0 {
        put_int32(&mut out, 1, argb as i32);
    }
    out
}

pub(super) fn put_color_field(out: &mut Vec<u8>, field: u32, argb: u32) {
    put_message(out, field, &encode_color_argb(argb));
}

pub(super) fn put_block_location_field(out: &mut Vec<u8>, field: u32, location: &BlockLocation) {
    put_message(out, field, &encode_block_location(location));
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Profile {
    pub id: Option<Uuid>,
    pub texture: String,
    pub signature: String,
}

pub fn decode_profile(bytes: &[u8]) -> Result<Profile, ApolloError> {
    guard_len(bytes)?;
    let mut out = Profile::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                expect_wire(field, wire, 2)?;
                let body = r.bytes()?;
                out.id = Some(decode_uuid(body)?);
            }
            2 => {
                expect_wire(field, wire, 2)?;
                out.texture = r.string()?;
            }
            3 => {
                expect_wire(field, wire, 2)?;
                out.signature = r.string()?;
            }
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_profile(profile: &Profile) -> Vec<u8> {
    let mut out = Vec::new();
    if let Some(id) = &profile.id {
        put_message(&mut out, 1, &encode_uuid(id));
    }
    put_string(&mut out, 2, &profile.texture);
    put_string(&mut out, 3, &profile.signature);
    out
}

/// `lunarclient.apollo.common.v1.CustomModelData`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct CustomModelData {
    pub floats: Vec<f32>,
    pub flags: Vec<bool>,
    pub strings: Vec<String>,
    pub colors: Vec<i32>,
}

pub fn decode_custom_model_data(bytes: &[u8]) -> Result<CustomModelData, ApolloError> {
    guard_len(bytes)?;
    let mut out = CustomModelData::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => read_repeated_f32(&mut r, field, wire, &mut out.floats)?,
            2 => read_repeated_bool(&mut r, field, wire, &mut out.flags)?,
            3 => read_repeated_string(&mut r, field, wire, &mut out.strings)?,
            4 => read_repeated_i32(&mut r, field, wire, &mut out.colors, false)?,
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_custom_model_data(data: &CustomModelData) -> Vec<u8> {
    let mut out = Vec::new();
    put_packed_f32(&mut out, 1, &data.floats);
    put_packed_bool(&mut out, 2, &data.flags);
    for value in &data.strings {
        // Repeated elements are always written, including empty strings.
        super::put_bytes_field(&mut out, 3, value.as_bytes());
    }
    put_packed_i32(&mut out, 4, &data.colors);
    out
}

/// `ItemStackIcon.item` oneof: field 1 `int32 item_id` or field 2 `string item_name`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ItemStackItem {
    Id(i32),
    Name(String),
}

impl Default for ItemStackItem {
    fn default() -> Self {
        Self::Id(0)
    }
}

/// `lunarclient.apollo.common.v1.ItemStackIcon`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ItemStackIcon {
    pub item: Option<ItemStackItem>,
    pub custom_model_data: i32,
    pub profile: Option<Profile>,
    pub custom_model_data_object: Option<CustomModelData>,
    pub potion: String,
}

pub fn decode_item_stack_icon(bytes: &[u8]) -> Result<ItemStackIcon, ApolloError> {
    guard_len(bytes)?;
    let mut out = ItemStackIcon::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                expect_wire(field, wire, 0)?;
                out.item = Some(ItemStackItem::Id(r.int32()?));
            }
            2 => {
                expect_wire(field, wire, 2)?;
                out.item = Some(ItemStackItem::Name(r.string()?));
            }
            3 => {
                expect_wire(field, wire, 0)?;
                out.custom_model_data = r.int32()?;
            }
            4 => {
                let body = read_message(&mut r, field, wire)?;
                out.profile = Some(decode_profile(body)?);
            }
            5 => {
                let body = read_message(&mut r, field, wire)?;
                out.custom_model_data_object = Some(decode_custom_model_data(body)?);
            }
            6 => {
                expect_wire(field, wire, 2)?;
                out.potion = r.string()?;
            }
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_item_stack_icon(icon: &ItemStackIcon) -> Vec<u8> {
    let mut out = Vec::new();
    match &icon.item {
        Some(ItemStackItem::Id(id)) => {
            // Oneof member: presence is explicit, so even 0 is written.
            put_tag(&mut out, 1, 0);
            put_varint(&mut out, *id as i64 as u64);
        }
        Some(ItemStackItem::Name(name)) => put_string_always(&mut out, 2, name),
        None => {}
    }
    if icon.custom_model_data != 0 {
        put_int32(&mut out, 3, icon.custom_model_data);
    }
    if let Some(profile) = &icon.profile {
        put_message(&mut out, 4, &encode_profile(profile));
    }
    if let Some(data) = &icon.custom_model_data_object {
        put_message(&mut out, 5, &encode_custom_model_data(data));
    }
    put_string(&mut out, 6, &icon.potion);
    out
}

/// `lunarclient.apollo.common.v1.SimpleResourceLocationIcon`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct SimpleResourceLocationIcon {
    pub resource_location: String,
    pub size: i32,
}

pub fn decode_simple_resource_location_icon(
    bytes: &[u8],
) -> Result<SimpleResourceLocationIcon, ApolloError> {
    guard_len(bytes)?;
    let mut out = SimpleResourceLocationIcon::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                expect_wire(field, wire, 2)?;
                out.resource_location = r.string()?;
            }
            2 => {
                expect_wire(field, wire, 0)?;
                out.size = r.int32()?;
            }
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_simple_resource_location_icon(icon: &SimpleResourceLocationIcon) -> Vec<u8> {
    let mut out = Vec::new();
    put_string(&mut out, 1, &icon.resource_location);
    if icon.size != 0 {
        put_int32(&mut out, 2, icon.size);
    }
    out
}

/// `lunarclient.apollo.common.v1.AdvancedResourceLocationIcon`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct AdvancedResourceLocationIcon {
    pub resource_location: String,
    pub width: f32,
    pub height: f32,
    pub min_u: f32,
    pub max_u: f32,
    pub min_v: f32,
    pub max_v: f32,
}

pub fn decode_advanced_resource_location_icon(
    bytes: &[u8],
) -> Result<AdvancedResourceLocationIcon, ApolloError> {
    guard_len(bytes)?;
    let mut out = AdvancedResourceLocationIcon::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                expect_wire(field, wire, 2)?;
                out.resource_location = r.string()?;
            }
            2 => {
                expect_wire(field, wire, 5)?;
                out.width = r.float()?;
            }
            3 => {
                expect_wire(field, wire, 5)?;
                out.height = r.float()?;
            }
            4 => {
                expect_wire(field, wire, 5)?;
                out.min_u = r.float()?;
            }
            5 => {
                expect_wire(field, wire, 5)?;
                out.max_u = r.float()?;
            }
            6 => {
                expect_wire(field, wire, 5)?;
                out.min_v = r.float()?;
            }
            7 => {
                expect_wire(field, wire, 5)?;
                out.max_v = r.float()?;
            }
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_advanced_resource_location_icon(icon: &AdvancedResourceLocationIcon) -> Vec<u8> {
    let mut out = Vec::new();
    put_string(&mut out, 1, &icon.resource_location);
    put_float(&mut out, 2, icon.width);
    put_float(&mut out, 3, icon.height);
    put_float(&mut out, 4, icon.min_u);
    put_float(&mut out, 5, icon.max_u);
    put_float(&mut out, 6, icon.min_v);
    put_float(&mut out, 7, icon.max_v);
    out
}

/// `lunarclient.apollo.common.v1.ResourceLocationIcon`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ResourceLocationIcon {
    pub resource_location: String,
}

pub fn decode_resource_location_icon(bytes: &[u8]) -> Result<ResourceLocationIcon, ApolloError> {
    guard_len(bytes)?;
    let mut out = ResourceLocationIcon::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                expect_wire(field, wire, 2)?;
                out.resource_location = r.string()?;
            }
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_resource_location_icon(icon: &ResourceLocationIcon) -> Vec<u8> {
    let mut out = Vec::new();
    put_string(&mut out, 1, &icon.resource_location);
    out
}

/// `Icon.contents` oneof; the last field seen on the wire wins.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum IconContents {
    ItemStack(ItemStackIcon),
    SimpleResourceLocation(SimpleResourceLocationIcon),
    AdvancedResourceLocation(AdvancedResourceLocationIcon),
    ResourceLocation(ResourceLocationIcon),
}

/// `lunarclient.apollo.common.v1.Icon`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Icon {
    pub contents: Option<IconContents>,
}

pub fn decode_icon(bytes: &[u8]) -> Result<Icon, ApolloError> {
    guard_len(bytes)?;
    let mut out = Icon::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                let body = read_message(&mut r, field, wire)?;
                out.contents = Some(IconContents::ItemStack(decode_item_stack_icon(body)?));
            }
            2 => {
                let body = read_message(&mut r, field, wire)?;
                out.contents = Some(IconContents::SimpleResourceLocation(
                    decode_simple_resource_location_icon(body)?,
                ));
            }
            3 => {
                let body = read_message(&mut r, field, wire)?;
                out.contents = Some(IconContents::AdvancedResourceLocation(
                    decode_advanced_resource_location_icon(body)?,
                ));
            }
            4 => {
                let body = read_message(&mut r, field, wire)?;
                out.contents = Some(IconContents::ResourceLocation(
                    decode_resource_location_icon(body)?,
                ));
            }
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_icon(icon: &Icon) -> Vec<u8> {
    let mut out = Vec::new();
    match &icon.contents {
        Some(IconContents::ItemStack(value)) => {
            put_message(&mut out, 1, &encode_item_stack_icon(value));
        }
        Some(IconContents::SimpleResourceLocation(value)) => {
            put_message(&mut out, 2, &encode_simple_resource_location_icon(value));
        }
        Some(IconContents::AdvancedResourceLocation(value)) => {
            put_message(&mut out, 3, &encode_advanced_resource_location_icon(value));
        }
        Some(IconContents::ResourceLocation(value)) => {
            put_message(&mut out, 4, &encode_resource_location_icon(value));
        }
        None => {}
    }
    out
}

// ---------------------------------------------------------------------------------------------
// lunarclient.apollo.common.v1.EntityId / TextPattern / Sound
// ---------------------------------------------------------------------------------------------

/// `lunarclient.apollo.common.v1.EntityId`: numeric entity id plus its optional UUID.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct EntityId {
    pub entity_id: i32,
    pub entity_uuid: Option<Uuid>,
}

pub fn decode_entity_id(bytes: &[u8]) -> Result<EntityId, ApolloError> {
    guard_len(bytes)?;
    let mut out = EntityId::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                expect_wire(field, wire, 0)?;
                out.entity_id = r.int32()?;
            }
            2 => {
                let body = read_message(&mut r, field, wire)?;
                out.entity_uuid = Some(decode_uuid(body)?);
            }
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_entity_id(entity: &EntityId) -> Vec<u8> {
    let mut out = Vec::new();
    if entity.entity_id != 0 {
        put_int32(&mut out, 1, entity.entity_id);
    }
    if let Some(uuid) = &entity.entity_uuid {
        put_message(&mut out, 2, &encode_uuid(uuid));
    }
    out
}

/// `TextPattern.pattern` oneof member; the last member on the wire wins.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TextPatternKind {
    Regex(String),
    Contains(String),
    StartsWith(String),
}

/// `lunarclient.apollo.common.v1.TextPattern`: matched against plain text.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct TextPattern {
    pub pattern: Option<TextPatternKind>,
    pub case_sensitive: bool,
}

pub fn decode_text_pattern(bytes: &[u8]) -> Result<TextPattern, ApolloError> {
    guard_len(bytes)?;
    let mut out = TextPattern::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                expect_wire(field, wire, 2)?;
                out.pattern = Some(TextPatternKind::Regex(r.string()?));
            }
            2 => {
                expect_wire(field, wire, 2)?;
                out.pattern = Some(TextPatternKind::Contains(r.string()?));
            }
            3 => {
                expect_wire(field, wire, 2)?;
                out.pattern = Some(TextPatternKind::StartsWith(r.string()?));
            }
            4 => {
                expect_wire(field, wire, 0)?;
                out.case_sensitive = r.varint()? != 0;
            }
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_text_pattern(pattern: &TextPattern) -> Vec<u8> {
    let mut out = Vec::new();
    match &pattern.pattern {
        Some(TextPatternKind::Regex(text)) => put_string_always(&mut out, 1, text),
        Some(TextPatternKind::Contains(text)) => put_string_always(&mut out, 2, text),
        Some(TextPatternKind::StartsWith(text)) => put_string_always(&mut out, 3, text),
        None => {}
    }
    if pattern.case_sensitive {
        super::put_bool(&mut out, 4, true);
    }
    out
}

/// `lunarclient.apollo.common.v1.SimpleResourceLocationSound`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct SimpleResourceLocationSound {
    pub resource_location: String,
}

pub fn decode_simple_resource_location_sound(
    bytes: &[u8],
) -> Result<SimpleResourceLocationSound, ApolloError> {
    guard_len(bytes)?;
    let mut out = SimpleResourceLocationSound::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                expect_wire(field, wire, 2)?;
                out.resource_location = r.string()?;
            }
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_simple_resource_location_sound(sound: &SimpleResourceLocationSound) -> Vec<u8> {
    let mut out = Vec::new();
    put_string(&mut out, 1, &sound.resource_location);
    out
}

/// `lunarclient.apollo.common.v1.Sound`; `contents` is a oneof with one member today.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Sound {
    pub simple_resource_location: Option<SimpleResourceLocationSound>,
}

pub fn decode_sound(bytes: &[u8]) -> Result<Sound, ApolloError> {
    guard_len(bytes)?;
    let mut out = Sound::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                let body = read_message(&mut r, field, wire)?;
                out.simple_resource_location = Some(decode_simple_resource_location_sound(body)?);
            }
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_sound(sound: &Sound) -> Vec<u8> {
    let mut out = Vec::new();
    if let Some(simple) = &sound.simple_resource_location {
        put_message(&mut out, 1, &encode_simple_resource_location_sound(simple));
    }
    out
}

// ---------------------------------------------------------------------------------------------
// google.protobuf.Value / Struct / ListValue
// ---------------------------------------------------------------------------------------------

/// `google.protobuf.Struct`: `map<string, Value> fields = 1`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Struct {
    pub fields: BTreeMap<String, Value>,
}

/// `google.protobuf.ListValue`: `repeated Value values = 1`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ListValue {
    pub values: Vec<Value>,
}

/// `google.protobuf.Value`. Each variant is one member of the `kind` oneof and keeps its
/// explicit presence, so `Null`, `Bool(false)`, `Number(0.0)` and `String("")` all emit a
/// field on the wire.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Value {
    Null,
    Number(f64),
    String(String),
    Bool(bool),
    Struct(Struct),
    List(ListValue),
}

impl Default for Value {
    fn default() -> Self {
        Self::Null
    }
}

impl Value {
    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Self::Bool(value) => Some(*value),
            _ => None,
        }
    }

    pub fn as_f64(&self) -> Option<f64> {
        match self {
            Self::Number(value) => Some(*value),
            _ => None,
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            Self::String(value) => Some(value),
            _ => None,
        }
    }

    pub fn as_list(&self) -> Option<&[Value]> {
        match self {
            Self::List(list) => Some(&list.values),
            _ => None,
        }
    }

    pub fn as_struct(&self) -> Option<&Struct> {
        match self {
            Self::Struct(value) => Some(value),
            _ => None,
        }
    }
}

pub fn decode_value(bytes: &[u8]) -> Result<Value, ApolloError> {
    guard_len(bytes)?;
    decode_value_depth(bytes, 0)
}

fn decode_value_depth(bytes: &[u8], depth: u32) -> Result<Value, ApolloError> {
    if depth >= MAX_DEPTH {
        return Err(ApolloError::RecursionLimit);
    }
    let mut out = Value::Null;
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                expect_wire(field, wire, 0)?;
                let _ = r.varint()?;
                out = Value::Null;
            }
            2 => {
                expect_wire(field, wire, 1)?;
                out = Value::Number(r.double()?);
            }
            3 => {
                expect_wire(field, wire, 2)?;
                out = Value::String(r.string()?);
            }
            4 => {
                expect_wire(field, wire, 0)?;
                out = Value::Bool(r.varint()? != 0);
            }
            5 => {
                let body = read_message(&mut r, field, wire)?;
                out = Value::Struct(decode_struct_depth(body, depth + 1)?);
            }
            6 => {
                let body = read_message(&mut r, field, wire)?;
                out = Value::List(decode_list_value_depth(body, depth + 1)?);
            }
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

fn decode_struct_depth(bytes: &[u8], depth: u32) -> Result<Struct, ApolloError> {
    if depth >= MAX_DEPTH {
        return Err(ApolloError::RecursionLimit);
    }
    let mut fields = BTreeMap::new();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                let body = read_message(&mut r, field, wire)?;
                let (key, value) = decode_string_value_entry(body, depth + 1)?;
                if !fields.contains_key(&key) {
                    check_capacity(fields.len(), 1)?;
                }
                fields.insert(key, value);
            }
            _ => r.skip(wire)?,
        }
    }
    Ok(Struct { fields })
}

fn decode_list_value_depth(bytes: &[u8], depth: u32) -> Result<ListValue, ApolloError> {
    if depth >= MAX_DEPTH {
        return Err(ApolloError::RecursionLimit);
    }
    let mut values = Vec::new();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                let body = read_message(&mut r, field, wire)?;
                check_capacity(values.len(), 1)?;
                values.push(decode_value_depth(body, depth + 1)?);
            }
            _ => r.skip(wire)?,
        }
    }
    Ok(ListValue { values })
}

/// One `map<string, Value>` entry (`key = 1 string`, `value = 2 Value`). Used for
/// `Struct.fields`, `ConfigurableSettings.properties`, and `PlayerHandshakeMessage.mod_status`.
fn decode_string_value_entry(bytes: &[u8], depth: u32) -> Result<(String, Value), ApolloError> {
    if depth >= MAX_DEPTH {
        return Err(ApolloError::RecursionLimit);
    }
    let mut key = String::new();
    let mut value = Value::Null;
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                expect_wire(field, wire, 2)?;
                key = r.string()?;
            }
            2 => {
                let body = read_message(&mut r, field, wire)?;
                value = decode_value_depth(body, depth + 1)?;
            }
            _ => r.skip(wire)?,
        }
    }
    Ok((key, value))
}

/// Decode one top-level `map<string, Value>` entry body.
pub(super) fn decode_string_value_map_entry(bytes: &[u8]) -> Result<(String, Value), ApolloError> {
    decode_string_value_entry(bytes, 0)
}

pub fn decode_struct(bytes: &[u8]) -> Result<Struct, ApolloError> {
    guard_len(bytes)?;
    decode_struct_depth(bytes, 0)
}

pub fn decode_list_value(bytes: &[u8]) -> Result<ListValue, ApolloError> {
    guard_len(bytes)?;
    decode_list_value_depth(bytes, 0)
}

pub fn encode_value(value: &Value) -> Vec<u8> {
    let mut out = Vec::new();
    match value {
        Value::Null => {
            // Oneof presence: null_value = 0 is written explicitly (`08 00`).
            put_tag(&mut out, 1, 0);
            put_varint(&mut out, 0);
        }
        Value::Number(number) => put_double_always(&mut out, 2, *number),
        Value::String(text) => put_string_always(&mut out, 3, text),
        Value::Bool(flag) => {
            put_tag(&mut out, 4, 0);
            put_varint(&mut out, *flag as u64);
        }
        Value::Struct(value) => put_message(&mut out, 5, &encode_struct(value)),
        Value::List(list) => put_message(&mut out, 6, &encode_list_value(list)),
    }
    out
}

pub fn encode_struct(value: &Struct) -> Vec<u8> {
    let mut out = Vec::new();
    for (key, field_value) in &value.fields {
        put_message(&mut out, 1, &encode_string_value_map_entry(key, field_value));
    }
    out
}

pub fn encode_list_value(list: &ListValue) -> Vec<u8> {
    let mut out = Vec::new();
    for value in &list.values {
        put_message(&mut out, 1, &encode_value(value));
    }
    out
}

/// Encode one `map<string, Value>` entry (`key = 1`, `value = 2`). Keys iterate in `BTreeMap`
/// order, so map fields come out in a deterministic sorted-by-key order rather than Java's
/// insertion order.
pub(super) fn encode_string_value_map_entry(key: &str, value: &Value) -> Vec<u8> {
    let mut entry = Vec::new();
    if !key.is_empty() {
        put_string(&mut entry, 1, key);
    }
    put_message(&mut entry, 2, &encode_value(value));
    entry
}

/// Encode a whole `map<string, Value>` field (`ConfigurableSettings.properties`, handshake
/// `mod_status`).
pub(super) fn put_string_value_map(
    out: &mut Vec<u8>,
    field: u32,
    map: &BTreeMap<String, Value>,
) {
    for (key, value) in map {
        put_message(out, field, &encode_string_value_map_entry(key, value));
    }
}

/// Decode a `map<string, Value>` field occurrence (wire 2) into `map`; duplicate keys let the
/// last entry win, matching protobuf map semantics.
pub(super) fn read_string_value_map_field(
    r: &mut Reader,
    field: u32,
    wire: u8,
    map: &mut BTreeMap<String, Value>,
) -> Result<(), ApolloError> {
    let body = read_message(r, field, wire)?;
    let (key, value) = decode_string_value_map_entry(body)?;
    if !map.contains_key(&key) {
        check_capacity(map.len(), 1)?;
    }
    map.insert(key, value);
    Ok(())
}

/// Decode a `BlockLocation` submessage field (wire 2).
pub(super) fn read_block_location(
    r: &mut Reader,
    field: u32,
    wire: u8,
) -> Result<BlockLocation, ApolloError> {
    let body = read_message(r, field, wire)?;
    decode_block_location(body)
}

/// Decode a `Color` submessage field (wire 2) into ARGB bits.
pub(super) fn read_color(r: &mut Reader, field: u32, wire: u8) -> Result<u32, ApolloError> {
    let body = read_message(r, field, wire)?;
    decode_color(body)
}

/// Render a `Color` field for log summaries.
pub(super) fn color_text(color: Option<u32>) -> String {
    color
        .map(|c| format!("{c:#010x}"))
        .unwrap_or_else(|| "none".to_string())
}

/// Render a `BlockLocation` field for log summaries.
pub(super) fn block_location_text(location: Option<&BlockLocation>) -> String {
    match location {
        Some(l) => format!("{} ({}, {}, {})", l.world, l.x, l.y, l.z),
        None => "none".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn player_location_round_trips_and_matches_golden_bytes() {
        let sample = PlayerLocation {
            location: Some(Location {
                world: "world".to_string(),
                x: 1.5,
                y: 64.0,
                z: -2.0,
            }),
            yaw: 90.0,
            pitch: -45.0,
        };
        let bytes = encode_player_location(&sample);
        assert_eq!(decode_player_location(&bytes).unwrap(), sample);
        assert_eq!(encode_player_location(&decode_player_location(&bytes).unwrap()), bytes);
        let yaw_only = PlayerLocation {
            yaw: 90.0,
            ..Default::default()
        };
        assert_eq!(
            encode_player_location(&yaw_only),
            vec![0x15, 0x00, 0x00, 0xb4, 0x42],
            "field 2 float 90.0"
        );
    }

    #[test]
    fn cuboid3d_round_trips_and_matches_golden_bytes() {
        let sample = Cuboid3D {
            min_x: -1.0,
            min_y: 0.0,
            min_z: 2.0,
            max_x: 3.0,
            max_y: 4.0,
            max_z: 5.0,
        };
        let bytes = encode_cuboid3d(&sample);
        assert_eq!(decode_cuboid3d(&bytes).unwrap(), sample);
        assert_eq!(encode_cuboid3d(&decode_cuboid3d(&bytes).unwrap()), bytes);
        let one = Cuboid3D {
            min_x: 1.0,
            ..Default::default()
        };
        assert_eq!(
            encode_cuboid3d(&one),
            vec![0x09, 0, 0, 0, 0, 0, 0, 0xf0, 0x3f],
            "field 1 double 1.0"
        );
    }

    #[test]
    fn timestamp_round_trips_and_matches_golden_bytes() {
        let sample = Timestamp {
            seconds: 1_700_000_000,
            nanos: 250_000_000,
        };
        let bytes = encode_timestamp(&sample);
        assert_eq!(decode_timestamp(&bytes).unwrap(), sample);
        assert_eq!(encode_timestamp(&decode_timestamp(&bytes).unwrap()), bytes);
        assert_eq!(encode_timestamp(&Timestamp::from_seconds(5)), vec![0x08, 0x05]);
    }

    #[test]
    fn duration_as_millis_saturates_on_extreme_values() {
        // A hostile Apollo duration is any int64 seconds plus any int32 nanos; the
        // conversion must saturate, not overflow (a debug build panics on overflow).
        let max = Duration {
            seconds: i64::MAX,
            nanos: 999_999_999,
        };
        assert_eq!(max.as_millis(), i64::MAX);
        let min = Duration {
            seconds: i64::MIN,
            nanos: -999_999_999,
        };
        assert_eq!(min.as_millis(), i64::MIN);
        assert_eq!(Duration::from_nanos(3, 500_000_000).as_millis(), 3_500);
        assert_eq!(Duration::from_millis(-1_500).as_millis(), -1_500);
    }

    #[test]
    fn new_common_types_default_and_fail_closed() {
        assert_eq!(decode_player_location(&[]).unwrap(), PlayerLocation::default());
        assert_eq!(decode_cuboid3d(&[]).unwrap(), Cuboid3D::default());
        assert_eq!(decode_timestamp(&[]).unwrap(), Timestamp::default());
        assert!(encode_player_location(&PlayerLocation::default()).is_empty());
        assert!(encode_cuboid3d(&Cuboid3D::default()).is_empty());
        assert!(encode_timestamp(&Timestamp::default()).is_empty());

        assert_eq!(
            decode_player_location(&[0x08, 0x01]),
            Err(ApolloError::WrongWireType { field: 1, expected: 2, got: 0 })
        );
        assert_eq!(decode_cuboid3d(&[0x09, 0x00]), Err(ApolloError::Truncated));
        assert_eq!(decode_timestamp(&[0x08]), Err(ApolloError::Truncated));
    }
}
