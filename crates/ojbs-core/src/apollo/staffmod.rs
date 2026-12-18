//! `lunarclient.apollo.staffmod.v1` — staff-mod toggles.
//!
//! `EnableStaffModsMessage`: 1 `repeated StaffMod staff_mods` (packed enum),
//! 2 `bool enabled_by_default`.
//! `DisableStaffModsMessage`: 1 `repeated StaffMod staff_mods` (packed enum).

use serde::{Deserialize, Serialize};

use super::wire::{guard_len, put_packed_i32, read_repeated_i32};
use super::{expect_wire, put_bool, ApolloError, Reader};

pub const ENABLE_STAFF_MODS_TYPE: &str =
    "lunarclient.apollo.staffmod.v1.EnableStaffModsMessage";
pub const DISABLE_STAFF_MODS_TYPE: &str =
    "lunarclient.apollo.staffmod.v1.DisableStaffModsMessage";

/// `lunarclient.apollo.staffmod.v1.StaffMod` numeric values. `staff_mods` vectors store raw
/// `i32` so unknown enum values survive a round trip.
#[repr(i32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StaffMod {
    Unspecified = 0,
    Xray = 1,
    Bhop = 2,
    Nametags = 3,
}

/// `lunarclient.apollo.staffmod.v1.EnableStaffModsMessage`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct EnableStaffMods {
    pub staff_mods: Vec<i32>,
    pub enabled_by_default: bool,
}

pub fn decode_enable_staff_mods(bytes: &[u8]) -> Result<EnableStaffMods, ApolloError> {
    guard_len(bytes)?;
    let mut out = EnableStaffMods::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => read_repeated_i32(&mut r, field, wire, &mut out.staff_mods, false)?,
            2 => {
                expect_wire(field, wire, 0)?;
                out.enabled_by_default = r.varint()? != 0;
            }
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_enable_staff_mods(msg: &EnableStaffMods) -> Vec<u8> {
    let mut out = Vec::new();
    put_packed_i32(&mut out, 1, &msg.staff_mods);
    put_bool(&mut out, 2, msg.enabled_by_default);
    out
}

/// `lunarclient.apollo.staffmod.v1.DisableStaffModsMessage`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct DisableStaffMods {
    pub staff_mods: Vec<i32>,
}

pub fn decode_disable_staff_mods(bytes: &[u8]) -> Result<DisableStaffMods, ApolloError> {
    guard_len(bytes)?;
    let mut out = DisableStaffMods::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => read_repeated_i32(&mut r, field, wire, &mut out.staff_mods, false)?,
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_disable_staff_mods(msg: &DisableStaffMods) -> Vec<u8> {
    let mut out = Vec::new();
    put_packed_i32(&mut out, 1, &msg.staff_mods);
    out
}

/// Decoded `lunarclient.apollo.staffmod.v1` message.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum StaffModMessage {
    Enable(EnableStaffMods),
    Disable(DisableStaffMods),
}

pub fn type_name(msg: &StaffModMessage) -> &'static str {
    match msg {
        StaffModMessage::Enable(_) => ENABLE_STAFF_MODS_TYPE,
        StaffModMessage::Disable(_) => DISABLE_STAFF_MODS_TYPE,
    }
}

pub fn summary(msg: &StaffModMessage) -> String {
    match msg {
        StaffModMessage::Enable(m) => format!(
            "staffmod enable mods={:?} enabled_by_default={}",
            m.staff_mods, m.enabled_by_default
        ),
        StaffModMessage::Disable(m) => format!("staffmod disable mods={:?}", m.staff_mods),
    }
}

pub fn decode_body(name: &str, body: &[u8]) -> Result<Option<StaffModMessage>, ApolloError> {
    let msg = match name {
        ENABLE_STAFF_MODS_TYPE => StaffModMessage::Enable(decode_enable_staff_mods(body)?),
        DISABLE_STAFF_MODS_TYPE => StaffModMessage::Disable(decode_disable_staff_mods(body)?),
        _ => return Ok(None),
    };
    Ok(Some(msg))
}

pub fn encode_body(msg: &StaffModMessage) -> (&'static str, Vec<u8>) {
    match msg {
        StaffModMessage::Enable(m) => (ENABLE_STAFF_MODS_TYPE, encode_enable_staff_mods(m)),
        StaffModMessage::Disable(m) => (DISABLE_STAFF_MODS_TYPE, encode_disable_staff_mods(m)),
    }
}
