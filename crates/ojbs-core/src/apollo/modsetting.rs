//! `lunarclient.apollo.modsetting.v1` — installed-mod and mod-option queries.
//!
//! `InstalledModsRequest` / `ModStatusRequest`: 1 `request_id` (bytes).
//! `InstalledModsResponse`: 1 `request_id`, 2 `page` (int32), 3 `total_pages` (int32),
//! 4 `repeated mod_groups` (`ModGroup`).
//! `ModStatusResponse`: 1 `request_id`, 2 `page`, 3 `total_pages`,
//! 4 `repeated mod_options` (`ModOptionStatus`).
//! `ModOptionStatus`: 1 `key` (string), 2 `value` (`google.protobuf.Value`).
//! `ModGroup`: 1 `type` (`Type`), 2 `repeated mods` (`Mod`).
//! `Mod`: 1 `id`, 2 `version`.

use serde::{Deserialize, Serialize};

use super::common::{decode_value, encode_value, Value};
use super::wire::{check_capacity, guard_len, put_bytes};
use super::{expect_wire, put_int32, put_message, put_string, ApolloError, Reader};

pub const INSTALLED_MODS_REQUEST_TYPE: &str =
    "lunarclient.apollo.modsetting.v1.InstalledModsRequest";
pub const INSTALLED_MODS_RESPONSE_TYPE: &str =
    "lunarclient.apollo.modsetting.v1.InstalledModsResponse";
pub const MOD_STATUS_REQUEST_TYPE: &str = "lunarclient.apollo.modsetting.v1.ModStatusRequest";
pub const MOD_STATUS_RESPONSE_TYPE: &str = "lunarclient.apollo.modsetting.v1.ModStatusResponse";
pub const MOD_OPTION_STATUS_TYPE: &str = "lunarclient.apollo.modsetting.v1.ModOptionStatus";
pub const MOD_GROUP_TYPE: &str = "lunarclient.apollo.modsetting.v1.ModGroup";
pub const MOD_TYPE: &str = "lunarclient.apollo.modsetting.v1.Mod";

/// `lunarclient.apollo.modsetting.v1.ModGroup.Type` numeric values.
#[repr(i32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ModGroupType {
    Unspecified = 0,
    FabricInternal = 1,
    FabricExternal = 2,
    ForgeInternal = 3,
    ForgeExternal = 4,
}

/// `lunarclient.apollo.modsetting.v1.InstalledModsRequest`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct InstalledModsRequest {
    pub request_id: Vec<u8>,
}

pub fn decode_installed_mods_request(bytes: &[u8]) -> Result<InstalledModsRequest, ApolloError> {
    guard_len(bytes)?;
    let mut out = InstalledModsRequest::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                expect_wire(field, wire, 2)?;
                out.request_id = r.bytes()?.to_vec();
            }
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_installed_mods_request(msg: &InstalledModsRequest) -> Vec<u8> {
    let mut out = Vec::new();
    put_bytes(&mut out, 1, &msg.request_id);
    out
}

/// `lunarclient.apollo.modsetting.v1.Mod`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Mod {
    pub id: String,
    pub version: String,
}

pub fn decode_mod(bytes: &[u8]) -> Result<Mod, ApolloError> {
    guard_len(bytes)?;
    let mut out = Mod::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                expect_wire(field, wire, 2)?;
                out.id = r.string()?;
            }
            2 => {
                expect_wire(field, wire, 2)?;
                out.version = r.string()?;
            }
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_mod(msg: &Mod) -> Vec<u8> {
    let mut out = Vec::new();
    put_string(&mut out, 1, &msg.id);
    put_string(&mut out, 2, &msg.version);
    out
}

/// `lunarclient.apollo.modsetting.v1.ModGroup`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ModGroup {
    #[serde(rename = "type")]
    pub r#type: i32,
    pub mods: Vec<Mod>,
}

pub fn decode_mod_group(bytes: &[u8]) -> Result<ModGroup, ApolloError> {
    guard_len(bytes)?;
    let mut out = ModGroup::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                expect_wire(field, wire, 0)?;
                out.r#type = r.int32()?;
            }
            2 => {
                expect_wire(field, wire, 2)?;
                let body = r.bytes()?;
                check_capacity(out.mods.len(), 1)?;
                out.mods.push(decode_mod(body)?);
            }
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_mod_group(msg: &ModGroup) -> Vec<u8> {
    let mut out = Vec::new();
    if msg.r#type != 0 {
        put_int32(&mut out, 1, msg.r#type);
    }
    for module in &msg.mods {
        put_message(&mut out, 2, &encode_mod(module));
    }
    out
}

/// `lunarclient.apollo.modsetting.v1.InstalledModsResponse`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct InstalledModsResponse {
    pub request_id: Vec<u8>,
    pub page: i32,
    pub total_pages: i32,
    pub mod_groups: Vec<ModGroup>,
}

pub fn decode_installed_mods_response(bytes: &[u8]) -> Result<InstalledModsResponse, ApolloError> {
    guard_len(bytes)?;
    let mut out = InstalledModsResponse::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                expect_wire(field, wire, 2)?;
                out.request_id = r.bytes()?.to_vec();
            }
            2 => {
                expect_wire(field, wire, 0)?;
                out.page = r.int32()?;
            }
            3 => {
                expect_wire(field, wire, 0)?;
                out.total_pages = r.int32()?;
            }
            4 => {
                expect_wire(field, wire, 2)?;
                let body = r.bytes()?;
                check_capacity(out.mod_groups.len(), 1)?;
                out.mod_groups.push(decode_mod_group(body)?);
            }
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_installed_mods_response(msg: &InstalledModsResponse) -> Vec<u8> {
    let mut out = Vec::new();
    put_bytes(&mut out, 1, &msg.request_id);
    if msg.page != 0 {
        put_int32(&mut out, 2, msg.page);
    }
    if msg.total_pages != 0 {
        put_int32(&mut out, 3, msg.total_pages);
    }
    for group in &msg.mod_groups {
        put_message(&mut out, 4, &encode_mod_group(group));
    }
    out
}

/// `lunarclient.apollo.modsetting.v1.ModStatusRequest`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ModStatusRequest {
    pub request_id: Vec<u8>,
}

pub fn decode_mod_status_request(bytes: &[u8]) -> Result<ModStatusRequest, ApolloError> {
    guard_len(bytes)?;
    let mut out = ModStatusRequest::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                expect_wire(field, wire, 2)?;
                out.request_id = r.bytes()?.to_vec();
            }
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_mod_status_request(msg: &ModStatusRequest) -> Vec<u8> {
    let mut out = Vec::new();
    put_bytes(&mut out, 1, &msg.request_id);
    out
}

/// `lunarclient.apollo.modsetting.v1.ModOptionStatus`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ModOptionStatus {
    pub key: String,
    pub value: Option<Value>,
}

pub fn decode_mod_option_status(bytes: &[u8]) -> Result<ModOptionStatus, ApolloError> {
    guard_len(bytes)?;
    let mut out = ModOptionStatus::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                expect_wire(field, wire, 2)?;
                out.key = r.string()?;
            }
            2 => {
                expect_wire(field, wire, 2)?;
                let body = r.bytes()?;
                out.value = Some(decode_value(body)?);
            }
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_mod_option_status(msg: &ModOptionStatus) -> Vec<u8> {
    let mut out = Vec::new();
    put_string(&mut out, 1, &msg.key);
    if let Some(value) = &msg.value {
        put_message(&mut out, 2, &encode_value(value));
    }
    out
}

/// `lunarclient.apollo.modsetting.v1.ModStatusResponse`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ModStatusResponse {
    pub request_id: Vec<u8>,
    pub page: i32,
    pub total_pages: i32,
    pub mod_options: Vec<ModOptionStatus>,
}

pub fn decode_mod_status_response(bytes: &[u8]) -> Result<ModStatusResponse, ApolloError> {
    guard_len(bytes)?;
    let mut out = ModStatusResponse::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                expect_wire(field, wire, 2)?;
                out.request_id = r.bytes()?.to_vec();
            }
            2 => {
                expect_wire(field, wire, 0)?;
                out.page = r.int32()?;
            }
            3 => {
                expect_wire(field, wire, 0)?;
                out.total_pages = r.int32()?;
            }
            4 => {
                expect_wire(field, wire, 2)?;
                let body = r.bytes()?;
                check_capacity(out.mod_options.len(), 1)?;
                out.mod_options.push(decode_mod_option_status(body)?);
            }
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_mod_status_response(msg: &ModStatusResponse) -> Vec<u8> {
    let mut out = Vec::new();
    put_bytes(&mut out, 1, &msg.request_id);
    if msg.page != 0 {
        put_int32(&mut out, 2, msg.page);
    }
    if msg.total_pages != 0 {
        put_int32(&mut out, 3, msg.total_pages);
    }
    for option in &msg.mod_options {
        put_message(&mut out, 4, &encode_mod_option_status(option));
    }
    out
}

/// Decoded `lunarclient.apollo.modsetting.v1` message.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ModSettingMessage {
    InstalledModsRequest(InstalledModsRequest),
    InstalledModsResponse(InstalledModsResponse),
    ModStatusRequest(ModStatusRequest),
    ModStatusResponse(ModStatusResponse),
    ModOptionStatus(ModOptionStatus),
    ModGroup(ModGroup),
    Mod(Mod),
}

pub fn type_name(msg: &ModSettingMessage) -> &'static str {
    match msg {
        ModSettingMessage::InstalledModsRequest(_) => INSTALLED_MODS_REQUEST_TYPE,
        ModSettingMessage::InstalledModsResponse(_) => INSTALLED_MODS_RESPONSE_TYPE,
        ModSettingMessage::ModStatusRequest(_) => MOD_STATUS_REQUEST_TYPE,
        ModSettingMessage::ModStatusResponse(_) => MOD_STATUS_RESPONSE_TYPE,
        ModSettingMessage::ModOptionStatus(_) => MOD_OPTION_STATUS_TYPE,
        ModSettingMessage::ModGroup(_) => MOD_GROUP_TYPE,
        ModSettingMessage::Mod(_) => MOD_TYPE,
    }
}

pub fn summary(msg: &ModSettingMessage) -> String {
    match msg {
        ModSettingMessage::InstalledModsRequest(m) => {
            format!("modsetting installed request id={} bytes", m.request_id.len())
        }
        ModSettingMessage::InstalledModsResponse(m) => format!(
            "modsetting installed response page={}/{} groups={}",
            m.page,
            m.total_pages,
            m.mod_groups.len()
        ),
        ModSettingMessage::ModStatusRequest(m) => {
            format!("modsetting status request id={} bytes", m.request_id.len())
        }
        ModSettingMessage::ModStatusResponse(m) => format!(
            "modsetting status response page={}/{} options={}",
            m.page,
            m.total_pages,
            m.mod_options.len()
        ),
        ModSettingMessage::ModOptionStatus(m) => {
            format!("modsetting option key=\"{}\"", m.key)
        }
        ModSettingMessage::ModGroup(m) => {
            format!("modsetting group type={} mods={}", m.r#type, m.mods.len())
        }
        ModSettingMessage::Mod(m) => format!("modsetting mod id=\"{}\" version=\"{}\"", m.id, m.version),
    }
}

pub fn decode_body(name: &str, body: &[u8]) -> Result<Option<ModSettingMessage>, ApolloError> {
    let msg = match name {
        INSTALLED_MODS_REQUEST_TYPE => {
            ModSettingMessage::InstalledModsRequest(decode_installed_mods_request(body)?)
        }
        INSTALLED_MODS_RESPONSE_TYPE => {
            ModSettingMessage::InstalledModsResponse(decode_installed_mods_response(body)?)
        }
        MOD_STATUS_REQUEST_TYPE => {
            ModSettingMessage::ModStatusRequest(decode_mod_status_request(body)?)
        }
        MOD_STATUS_RESPONSE_TYPE => {
            ModSettingMessage::ModStatusResponse(decode_mod_status_response(body)?)
        }
        MOD_OPTION_STATUS_TYPE => ModSettingMessage::ModOptionStatus(decode_mod_option_status(body)?),
        MOD_GROUP_TYPE => ModSettingMessage::ModGroup(decode_mod_group(body)?),
        MOD_TYPE => ModSettingMessage::Mod(decode_mod(body)?),
        _ => return Ok(None),
    };
    Ok(Some(msg))
}

pub fn encode_body(msg: &ModSettingMessage) -> (&'static str, Vec<u8>) {
    match msg {
        ModSettingMessage::InstalledModsRequest(m) => {
            (INSTALLED_MODS_REQUEST_TYPE, encode_installed_mods_request(m))
        }
        ModSettingMessage::InstalledModsResponse(m) => {
            (INSTALLED_MODS_RESPONSE_TYPE, encode_installed_mods_response(m))
        }
        ModSettingMessage::ModStatusRequest(m) => {
            (MOD_STATUS_REQUEST_TYPE, encode_mod_status_request(m))
        }
        ModSettingMessage::ModStatusResponse(m) => {
            (MOD_STATUS_RESPONSE_TYPE, encode_mod_status_response(m))
        }
        ModSettingMessage::ModOptionStatus(m) => (MOD_OPTION_STATUS_TYPE, encode_mod_option_status(m)),
        ModSettingMessage::ModGroup(m) => (MOD_GROUP_TYPE, encode_mod_group(m)),
        ModSettingMessage::Mod(m) => (MOD_TYPE, encode_mod(m)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modsetting_messages_round_trip() {
        let response = InstalledModsResponse {
            request_id: vec![1, 2, 3],
            page: 1,
            total_pages: 2,
            mod_groups: vec![ModGroup {
                r#type: ModGroupType::FabricInternal as i32,
                mods: vec![
                    Mod {
                        id: "sodium".to_string(),
                        version: "0.5.8".to_string(),
                    },
                    Mod {
                        id: String::new(),
                        version: String::new(),
                    },
                ],
            }],
        };
        let bytes = encode_installed_mods_response(&response);
        assert_eq!(decode_installed_mods_response(&bytes).unwrap(), response);
        assert_eq!(
            encode_installed_mods_response(&decode_installed_mods_response(&bytes).unwrap()),
            bytes
        );

        let status = ModStatusResponse {
            request_id: vec![9],
            page: 0,
            total_pages: 1,
            mod_options: vec![ModOptionStatus {
                key: "waypoints.enabled".to_string(),
                value: Some(Value::Bool(true)),
            }],
        };
        let bytes = encode_mod_status_response(&status);
        assert_eq!(decode_mod_status_response(&bytes).unwrap(), status);
        assert_eq!(
            decode_body(MOD_STATUS_RESPONSE_TYPE, &bytes).unwrap(),
            Some(ModSettingMessage::ModStatusResponse(status))
        );
        assert_eq!(
            (ModGroupType::FabricInternal as i32, ModGroupType::ForgeExternal as i32),
            (1, 4)
        );
    }

    #[test]
    fn modsetting_matches_golden_bytes() {
        let module = Mod {
            id: "a".to_string(),
            version: "1".to_string(),
        };
        assert_eq!(encode_mod(&module), vec![0x0a, 0x01, b'a', 0x12, 0x01, b'1']);
        let request = InstalledModsRequest {
            request_id: vec![0xca, 0xfe],
        };
        assert_eq!(encode_installed_mods_request(&request), vec![0x0a, 0x02, 0xca, 0xfe]);
    }

    #[test]
    fn modsetting_empty_message_uses_defaults() {
        assert_eq!(decode_installed_mods_response(&[]).unwrap(), InstalledModsResponse::default());
        assert!(encode_installed_mods_request(&InstalledModsRequest::default()).is_empty());
        assert_eq!(decode_mod_option_status(&[]).unwrap(), ModOptionStatus::default());
        assert_eq!(decode_mod_group(&[]).unwrap(), ModGroup::default());
    }

    #[test]
    fn modsetting_rejects_malformed_input() {
        assert_eq!(
            decode_installed_mods_request(&[0x08, 0x01]),
            Err(ApolloError::WrongWireType { field: 1, expected: 2, got: 0 })
        );
        assert_eq!(
            decode_installed_mods_response(&[0x22, 0x02, 0x0a]),
            Err(ApolloError::Truncated)
        );
        assert_eq!(decode_mod(&[0x0a, 0x01, 0xff]), Err(ApolloError::InvalidUtf8));
    }
}
