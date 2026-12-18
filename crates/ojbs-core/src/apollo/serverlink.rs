//! `lunarclient.apollo.serverlink.v1` — custom server list links.
//!
//! `OverrideServerLinkResourceMessage`: 1 `icon` (`common.v1.ResourceLocationIcon`).
//! `ResetServerLinkResourceMessage`: empty. `AddServerLinkMessage`: 1 `repeated server_links`.
//! `RemoveServerLinkMessage`: 1 `repeated server_link_ids` (string).
//! `ResetServerLinksMessage`: empty.
//! `ServerLink`: 1 `id`, 2 `display_name_adventure_json_lines`, 3 `url`.

use serde::{Deserialize, Serialize};

use super::common::{
    decode_resource_location_icon, encode_resource_location_icon, ResourceLocationIcon,
};
use super::wire::{check_capacity, guard_len, read_message, read_repeated_string};
use super::{
    expect_wire, put_message, put_string, validate_empty_message, ApolloError, Reader,
};

pub const OVERRIDE_SERVER_LINK_RESOURCE_TYPE: &str =
    "lunarclient.apollo.serverlink.v1.OverrideServerLinkResourceMessage";
pub const RESET_SERVER_LINK_RESOURCE_TYPE: &str =
    "lunarclient.apollo.serverlink.v1.ResetServerLinkResourceMessage";
pub const ADD_SERVER_LINK_TYPE: &str = "lunarclient.apollo.serverlink.v1.AddServerLinkMessage";
pub const REMOVE_SERVER_LINK_TYPE: &str =
    "lunarclient.apollo.serverlink.v1.RemoveServerLinkMessage";
pub const RESET_SERVER_LINKS_TYPE: &str =
    "lunarclient.apollo.serverlink.v1.ResetServerLinksMessage";
pub const SERVER_LINK_TYPE: &str = "lunarclient.apollo.serverlink.v1.ServerLink";

/// `lunarclient.apollo.serverlink.v1.ServerLink`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ServerLink {
    pub id: String,
    pub display_name_adventure_json_lines: String,
    pub url: String,
}

pub fn decode_server_link(bytes: &[u8]) -> Result<ServerLink, ApolloError> {
    guard_len(bytes)?;
    let mut out = ServerLink::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                expect_wire(field, wire, 2)?;
                out.id = r.string()?;
            }
            2 => {
                expect_wire(field, wire, 2)?;
                out.display_name_adventure_json_lines = r.string()?;
            }
            3 => {
                expect_wire(field, wire, 2)?;
                out.url = r.string()?;
            }
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_server_link(msg: &ServerLink) -> Vec<u8> {
    let mut out = Vec::new();
    put_string(&mut out, 1, &msg.id);
    put_string(&mut out, 2, &msg.display_name_adventure_json_lines);
    put_string(&mut out, 3, &msg.url);
    out
}

/// `lunarclient.apollo.serverlink.v1.OverrideServerLinkResourceMessage`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct OverrideServerLinkResource {
    pub icon: Option<ResourceLocationIcon>,
}

pub fn decode_override_server_link_resource(
    bytes: &[u8],
) -> Result<OverrideServerLinkResource, ApolloError> {
    guard_len(bytes)?;
    let mut out = OverrideServerLinkResource::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                let body = read_message(&mut r, field, wire)?;
                out.icon = Some(decode_resource_location_icon(body)?);
            }
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_override_server_link_resource(msg: &OverrideServerLinkResource) -> Vec<u8> {
    let mut out = Vec::new();
    if let Some(icon) = &msg.icon {
        put_message(&mut out, 1, &encode_resource_location_icon(icon));
    }
    out
}

/// `lunarclient.apollo.serverlink.v1.AddServerLinkMessage`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct AddServerLink {
    pub server_links: Vec<ServerLink>,
}

pub fn decode_add_server_link(bytes: &[u8]) -> Result<AddServerLink, ApolloError> {
    guard_len(bytes)?;
    let mut out = AddServerLink::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                expect_wire(field, wire, 2)?;
                let body = r.bytes()?;
                check_capacity(out.server_links.len(), 1)?;
                out.server_links.push(decode_server_link(body)?);
            }
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_add_server_link(msg: &AddServerLink) -> Vec<u8> {
    let mut out = Vec::new();
    for link in &msg.server_links {
        put_message(&mut out, 1, &encode_server_link(link));
    }
    out
}

/// `lunarclient.apollo.serverlink.v1.RemoveServerLinkMessage`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct RemoveServerLink {
    pub server_link_ids: Vec<String>,
}

pub fn decode_remove_server_link(bytes: &[u8]) -> Result<RemoveServerLink, ApolloError> {
    guard_len(bytes)?;
    let mut out = RemoveServerLink::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => read_repeated_string(&mut r, field, wire, &mut out.server_link_ids)?,
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_remove_server_link(msg: &RemoveServerLink) -> Vec<u8> {
    let mut out = Vec::new();
    for id in &msg.server_link_ids {
        super::put_bytes_field(&mut out, 1, id.as_bytes());
    }
    out
}

/// Decoded `lunarclient.apollo.serverlink.v1` message.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ServerLinkMessage {
    OverrideResource(OverrideServerLinkResource),
    ResetResource,
    Add(AddServerLink),
    Remove(RemoveServerLink),
    Reset,
    Link(ServerLink),
}

pub fn type_name(msg: &ServerLinkMessage) -> &'static str {
    match msg {
        ServerLinkMessage::OverrideResource(_) => OVERRIDE_SERVER_LINK_RESOURCE_TYPE,
        ServerLinkMessage::ResetResource => RESET_SERVER_LINK_RESOURCE_TYPE,
        ServerLinkMessage::Add(_) => ADD_SERVER_LINK_TYPE,
        ServerLinkMessage::Remove(_) => REMOVE_SERVER_LINK_TYPE,
        ServerLinkMessage::Reset => RESET_SERVER_LINKS_TYPE,
        ServerLinkMessage::Link(_) => SERVER_LINK_TYPE,
    }
}

pub fn summary(msg: &ServerLinkMessage) -> String {
    match msg {
        ServerLinkMessage::OverrideResource(m) => format!(
            "serverlink override resource icon={}",
            m.icon
                .as_ref()
                .map(|i| i.resource_location.as_str())
                .unwrap_or("none")
        ),
        ServerLinkMessage::ResetResource => "serverlink reset resource".to_string(),
        ServerLinkMessage::Add(m) => format!("serverlink add count={}", m.server_links.len()),
        ServerLinkMessage::Remove(m) => {
            format!("serverlink remove ids={:?}", m.server_link_ids)
        }
        ServerLinkMessage::Reset => "serverlink reset".to_string(),
        ServerLinkMessage::Link(m) => format!("serverlink id=\"{}\" url=\"{}\"", m.id, m.url),
    }
}

pub fn decode_body(name: &str, body: &[u8]) -> Result<Option<ServerLinkMessage>, ApolloError> {
    let msg = match name {
        OVERRIDE_SERVER_LINK_RESOURCE_TYPE => {
            ServerLinkMessage::OverrideResource(decode_override_server_link_resource(body)?)
        }
        RESET_SERVER_LINK_RESOURCE_TYPE => {
            guard_len(body)?;
            validate_empty_message(body)?;
            ServerLinkMessage::ResetResource
        }
        ADD_SERVER_LINK_TYPE => ServerLinkMessage::Add(decode_add_server_link(body)?),
        REMOVE_SERVER_LINK_TYPE => ServerLinkMessage::Remove(decode_remove_server_link(body)?),
        RESET_SERVER_LINKS_TYPE => {
            guard_len(body)?;
            validate_empty_message(body)?;
            ServerLinkMessage::Reset
        }
        SERVER_LINK_TYPE => ServerLinkMessage::Link(decode_server_link(body)?),
        _ => return Ok(None),
    };
    Ok(Some(msg))
}

pub fn encode_body(msg: &ServerLinkMessage) -> (&'static str, Vec<u8>) {
    match msg {
        ServerLinkMessage::OverrideResource(m) => {
            (OVERRIDE_SERVER_LINK_RESOURCE_TYPE, encode_override_server_link_resource(m))
        }
        ServerLinkMessage::ResetResource => (RESET_SERVER_LINK_RESOURCE_TYPE, Vec::new()),
        ServerLinkMessage::Add(m) => (ADD_SERVER_LINK_TYPE, encode_add_server_link(m)),
        ServerLinkMessage::Remove(m) => (REMOVE_SERVER_LINK_TYPE, encode_remove_server_link(m)),
        ServerLinkMessage::Reset => (RESET_SERVER_LINKS_TYPE, Vec::new()),
        ServerLinkMessage::Link(m) => (SERVER_LINK_TYPE, encode_server_link(m)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serverlink_messages_round_trip() {
        let link = ServerLink {
            id: "discord".to_string(),
            display_name_adventure_json_lines: "{\"text\":\"Discord\"}".to_string(),
            url: "https://example.invalid".to_string(),
        };
        let add = AddServerLink {
            server_links: vec![link.clone(), ServerLink::default()],
        };
        let bytes = encode_add_server_link(&add);
        assert_eq!(decode_add_server_link(&bytes).unwrap(), add);
        assert_eq!(encode_add_server_link(&decode_add_server_link(&bytes).unwrap()), bytes);

        let remove = RemoveServerLink {
            server_link_ids: vec!["discord".to_string(), String::new()],
        };
        let bytes = encode_remove_server_link(&remove);
        assert_eq!(decode_remove_server_link(&bytes).unwrap(), remove);
        assert_eq!(
            decode_body(SERVER_LINK_TYPE, &encode_server_link(&link)).unwrap(),
            Some(ServerLinkMessage::Link(link))
        );
    }

    #[test]
    fn serverlink_matches_golden_bytes() {
        let link = ServerLink {
            id: "a".to_string(),
            display_name_adventure_json_lines: String::new(),
            url: "u".to_string(),
        };
        assert_eq!(encode_server_link(&link), vec![0x0a, 0x01, b'a', 0x1a, 0x01, b'u']);
        let remove = RemoveServerLink {
            server_link_ids: vec!["x".to_string()],
        };
        assert_eq!(encode_remove_server_link(&remove), vec![0x0a, 0x01, b'x']);
    }

    #[test]
    fn serverlink_empty_message_uses_defaults() {
        assert_eq!(decode_add_server_link(&[]).unwrap(), AddServerLink::default());
        assert!(encode_remove_server_link(&RemoveServerLink::default()).is_empty());
        assert_eq!(
            decode_body(RESET_SERVER_LINKS_TYPE, &[]).unwrap(),
            Some(ServerLinkMessage::Reset)
        );
    }

    #[test]
    fn serverlink_rejects_malformed_input() {
        assert_eq!(
            decode_server_link(&[0x08, 0x01]),
            Err(ApolloError::WrongWireType { field: 1, expected: 2, got: 0 })
        );
        assert_eq!(decode_add_server_link(&[0x0a, 0x02, 0x0a]), Err(ApolloError::Truncated));
        assert_eq!(
            decode_remove_server_link(&[0x0a, 0x01, 0xff]),
            Err(ApolloError::InvalidUtf8)
        );
    }
}
