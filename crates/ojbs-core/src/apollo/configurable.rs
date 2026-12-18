//! `lunarclient.apollo.configurable.v1` — module enable flags and mod/server-rule options.
//!
//! `ConfigurableSettings`: oneof `target` { 1 `string lunar_client_mod`, 2 `string apollo_module` },
//! 3 `bool enable`, 4 `map<string, google.protobuf.Value> properties`.
//! `OverrideConfigurableSettingsMessage`: 1 `repeated ConfigurableSettings configurable_settings`.
//!
//! Clients also accept a bare `ConfigurableSettings` packed directly in the `Any`, so both
//! type URLs decode to [`ConfigurableMessage`].

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::common::{
    put_string_value_map, read_string_value_map_field, Value,
};
use super::wire::{check_capacity, guard_len, put_string_always};
use super::{expect_wire, put_bool, put_message, ApolloError, Reader};

pub const OVERRIDE_CONFIGURABLE_SETTINGS_TYPE: &str =
    "lunarclient.apollo.configurable.v1.OverrideConfigurableSettingsMessage";
pub const CONFIGURABLE_SETTINGS_TYPE: &str =
    "lunarclient.apollo.configurable.v1.ConfigurableSettings";

/// `ConfigurableSettings.target` oneof; the last target field seen on the wire wins.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ConfigurableTarget {
    LunarClientMod(String),
    ApolloModule(String),
}

/// `lunarclient.apollo.configurable.v1.ConfigurableSettings`.
///
/// Properties are stored in a `BTreeMap`; encoding emits map entries sorted by key, while
/// decoding accepts entries in any wire order (duplicate keys: last wins).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ConfigurableSettings {
    pub target: Option<ConfigurableTarget>,
    pub enable: bool,
    pub properties: BTreeMap<String, Value>,
}

impl ConfigurableSettings {
    pub fn property(&self, key: &str) -> Option<&Value> {
        self.properties.get(key)
    }

    pub fn target_name(&self) -> Option<&str> {
        match &self.target {
            Some(ConfigurableTarget::LunarClientMod(name))
            | Some(ConfigurableTarget::ApolloModule(name)) => Some(name),
            None => None,
        }
    }
}

pub fn decode_configurable_settings(bytes: &[u8]) -> Result<ConfigurableSettings, ApolloError> {
    guard_len(bytes)?;
    let mut out = ConfigurableSettings::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                expect_wire(field, wire, 2)?;
                out.target = Some(ConfigurableTarget::LunarClientMod(r.string()?));
            }
            2 => {
                expect_wire(field, wire, 2)?;
                out.target = Some(ConfigurableTarget::ApolloModule(r.string()?));
            }
            3 => {
                expect_wire(field, wire, 0)?;
                out.enable = r.varint()? != 0;
            }
            4 => read_string_value_map_field(&mut r, field, wire, &mut out.properties)?,
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_configurable_settings(settings: &ConfigurableSettings) -> Vec<u8> {
    let mut out = Vec::new();
    match &settings.target {
        Some(ConfigurableTarget::LunarClientMod(name)) => put_string_always(&mut out, 1, name),
        Some(ConfigurableTarget::ApolloModule(name)) => put_string_always(&mut out, 2, name),
        None => {}
    }
    put_bool(&mut out, 3, settings.enable);
    put_string_value_map(&mut out, 4, &settings.properties);
    out
}

/// `lunarclient.apollo.configurable.v1.OverrideConfigurableSettingsMessage`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct OverrideConfigurableSettings {
    pub configurable_settings: Vec<ConfigurableSettings>,
}

pub fn decode_override_configurable_settings(
    bytes: &[u8],
) -> Result<OverrideConfigurableSettings, ApolloError> {
    guard_len(bytes)?;
    let mut out = OverrideConfigurableSettings::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                expect_wire(field, wire, 2)?;
                let body = r.bytes()?;
                check_capacity(out.configurable_settings.len(), 1)?;
                out.configurable_settings
                    .push(decode_configurable_settings(body)?);
            }
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_override_configurable_settings(msg: &OverrideConfigurableSettings) -> Vec<u8> {
    let mut out = Vec::new();
    for settings in &msg.configurable_settings {
        put_message(&mut out, 1, &encode_configurable_settings(settings));
    }
    out
}

/// Decoded `lunarclient.apollo.configurable.v1` message.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ConfigurableMessage {
    Override(OverrideConfigurableSettings),
    Settings(ConfigurableSettings),
}

pub fn type_name(msg: &ConfigurableMessage) -> &'static str {
    match msg {
        ConfigurableMessage::Override(_) => OVERRIDE_CONFIGURABLE_SETTINGS_TYPE,
        ConfigurableMessage::Settings(_) => CONFIGURABLE_SETTINGS_TYPE,
    }
}

pub fn summary(msg: &ConfigurableMessage) -> String {
    match msg {
        ConfigurableMessage::Override(m) => {
            let parts: Vec<String> = m
                .configurable_settings
                .iter()
                .map(|s| {
                    let target = match &s.target {
                        Some(ConfigurableTarget::LunarClientMod(name)) => format!("mod:{name}"),
                        Some(ConfigurableTarget::ApolloModule(name)) => format!("apollo:{name}"),
                        None => "none".to_string(),
                    };
                    format!("{}={}", target, s.enable)
                })
                .collect();
            format!(
                "configurable override count={} [{}]",
                m.configurable_settings.len(),
                parts.join(", ")
            )
        }
        ConfigurableMessage::Settings(s) => {
            let target = match &s.target {
                Some(ConfigurableTarget::LunarClientMod(name)) => format!("mod:{name}"),
                Some(ConfigurableTarget::ApolloModule(name)) => format!("apollo:{name}"),
                None => "none".to_string(),
            };
            format!(
                "configurable settings target={} enable={} properties={}",
                target,
                s.enable,
                s.properties.len()
            )
        }
    }
}

pub fn decode_body(name: &str, body: &[u8]) -> Result<Option<ConfigurableMessage>, ApolloError> {
    let msg = match name {
        OVERRIDE_CONFIGURABLE_SETTINGS_TYPE => {
            ConfigurableMessage::Override(decode_override_configurable_settings(body)?)
        }
        CONFIGURABLE_SETTINGS_TYPE => {
            ConfigurableMessage::Settings(decode_configurable_settings(body)?)
        }
        _ => return Ok(None),
    };
    Ok(Some(msg))
}

pub fn encode_body(msg: &ConfigurableMessage) -> (&'static str, Vec<u8>) {
    match msg {
        ConfigurableMessage::Override(m) => (
            OVERRIDE_CONFIGURABLE_SETTINGS_TYPE,
            encode_override_configurable_settings(m),
        ),
        ConfigurableMessage::Settings(m) => {
            (CONFIGURABLE_SETTINGS_TYPE, encode_configurable_settings(m))
        }
    }
}
