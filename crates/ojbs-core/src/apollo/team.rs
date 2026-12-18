//! `lunarclient.apollo.team.v1` — teammate markers.
//!
//! `TeamMember`: 1 `player_uuid` (`Uuid`), 2 `player_display_name` (`Component`, deprecated),
//! 3 `location` (`Location`, doubles), 4 `marker_color` (`Color`),
//! 5 `adventure_json_player_name`.
//! `UpdateTeamMembersMessage`: 1 `repeated TeamMember members` (full replacement snapshot).
//! `ResetTeamMembersMessage`: empty.

use serde::{Deserialize, Serialize};

use super::common::{
    decode_component, decode_location, decode_uuid, encode_component, encode_location, encode_uuid,
    put_color_field, read_color, Component, Location, Uuid,
};
use super::wire::{check_capacity, guard_len, read_message};
use super::{
    expect_wire, put_message, put_string, validate_empty_message, ApolloError, Reader,
};

pub const UPDATE_TEAM_MEMBERS_TYPE: &str = "lunarclient.apollo.team.v1.UpdateTeamMembersMessage";
pub const RESET_TEAM_MEMBERS_TYPE: &str = "lunarclient.apollo.team.v1.ResetTeamMembersMessage";

/// `lunarclient.apollo.team.v1.TeamMember`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct TeamMember {
    pub player_uuid: Option<Uuid>,
    pub player_display_name: Option<Component>,
    pub location: Option<Location>,
    pub marker_color: Option<u32>,
    pub adventure_json_player_name: String,
}

pub fn decode_team_member(bytes: &[u8]) -> Result<TeamMember, ApolloError> {
    guard_len(bytes)?;
    let mut out = TeamMember::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                let body = read_message(&mut r, field, wire)?;
                out.player_uuid = Some(decode_uuid(body)?);
            }
            2 => {
                let body = read_message(&mut r, field, wire)?;
                out.player_display_name = Some(decode_component(body)?);
            }
            3 => {
                let body = read_message(&mut r, field, wire)?;
                out.location = Some(decode_location(body)?);
            }
            4 => out.marker_color = Some(read_color(&mut r, field, wire)?),
            5 => {
                expect_wire(field, wire, 2)?;
                out.adventure_json_player_name = r.string()?;
            }
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_team_member(member: &TeamMember) -> Vec<u8> {
    let mut out = Vec::new();
    if let Some(uuid) = &member.player_uuid {
        put_message(&mut out, 1, &encode_uuid(uuid));
    }
    if let Some(name) = &member.player_display_name {
        put_message(&mut out, 2, &encode_component(name));
    }
    if let Some(location) = &member.location {
        put_message(&mut out, 3, &encode_location(location));
    }
    if let Some(color) = member.marker_color {
        put_color_field(&mut out, 4, color);
    }
    put_string(&mut out, 5, &member.adventure_json_player_name);
    out
}

/// `lunarclient.apollo.team.v1.UpdateTeamMembersMessage`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct UpdateTeamMembers {
    pub members: Vec<TeamMember>,
}

pub fn decode_update_team_members(bytes: &[u8]) -> Result<UpdateTeamMembers, ApolloError> {
    guard_len(bytes)?;
    let mut out = UpdateTeamMembers::default();
    let mut r = Reader::new(bytes);
    while let Some((field, wire)) = r.tag()? {
        match field {
            1 => {
                expect_wire(field, wire, 2)?;
                let body = r.bytes()?;
                check_capacity(out.members.len(), 1)?;
                out.members.push(decode_team_member(body)?);
            }
            _ => r.skip(wire)?,
        }
    }
    Ok(out)
}

pub fn encode_update_team_members(msg: &UpdateTeamMembers) -> Vec<u8> {
    let mut out = Vec::new();
    for member in &msg.members {
        put_message(&mut out, 1, &encode_team_member(member));
    }
    out
}

/// Decoded `lunarclient.apollo.team.v1` message.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TeamMessage {
    Update(UpdateTeamMembers),
    Reset,
}

pub fn type_name(msg: &TeamMessage) -> &'static str {
    match msg {
        TeamMessage::Update(_) => UPDATE_TEAM_MEMBERS_TYPE,
        TeamMessage::Reset => RESET_TEAM_MEMBERS_TYPE,
    }
}

pub fn summary(msg: &TeamMessage) -> String {
    match msg {
        TeamMessage::Update(m) => format!("team update members={}", m.members.len()),
        TeamMessage::Reset => "team reset".to_string(),
    }
}

pub fn decode_body(name: &str, body: &[u8]) -> Result<Option<TeamMessage>, ApolloError> {
    let msg = match name {
        UPDATE_TEAM_MEMBERS_TYPE => TeamMessage::Update(decode_update_team_members(body)?),
        RESET_TEAM_MEMBERS_TYPE => {
            guard_len(body)?;
            validate_empty_message(body)?;
            TeamMessage::Reset
        }
        _ => return Ok(None),
    };
    Ok(Some(msg))
}

pub fn encode_body(msg: &TeamMessage) -> (&'static str, Vec<u8>) {
    match msg {
        TeamMessage::Update(m) => (UPDATE_TEAM_MEMBERS_TYPE, encode_update_team_members(m)),
        TeamMessage::Reset => (RESET_TEAM_MEMBERS_TYPE, Vec::new()),
    }
}
