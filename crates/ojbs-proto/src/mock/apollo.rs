//! Minimal Apollo (`lunar:apollo`) encoders for the mock server's scripted
//! frames.
//!
//! The payload is a serialized `google.protobuf.Any`: field 1 `type_url`,
//! field 2 `value` (the encoded Apollo message). The messages encoded here are
//! the same ones `ojbs-core::apollo` decodes, kept to the handful of fields a
//! fixture needs:
//!
//! - `DisplayWaypointMessage`: 1 name, 2 location (`BlockLocation`), 3 color
//!   (`Color`).
//! - `UpdateTeamMembersMessage`: 1 repeated `TeamMember` (1 uuid, 3 location,
//!   4 marker color, 5 adventure JSON name).
//! - `DisplayTitleMessage`: 1 title type, 3 scale, 4/5/6 fade-in/display/fade-out
//!   `Duration`, 7 adventure JSON message.
//! - `DisplayHologramMessage`: 1 id, 2 location, 4 show through walls,
//!   5 show shadow, 7 repeated adventure JSON lines.
//!
//! This module deliberately depends on nothing but `std`: the mock lives in the
//! wire crate so it can be exercised without a game client, and pulling the
//! high-level Apollo codec in here would invert the crate dependency order.

/// The binary Apollo plugin channel.
pub const CHANNEL: &str = "lunar:apollo";
/// The JSON Apollo channel, announced in `REGISTER` even though the scripted
/// fixtures here are binary.
pub const JSON_CHANNEL: &str = "apollo:json";
/// The legacy pre-Apollo Lunar channel, announced for completeness.
pub const LEGACY_CHANNEL: &str = "lunarclient:pm";
/// The vanilla channel-list exchange channel.
pub const REGISTER_CHANNEL: &str = "REGISTER";

/// Channels the mock announces, in order.
pub const SUPPORTED_CHANNELS: [&str; 3] = [CHANNEL, JSON_CHANNEL, LEGACY_CHANNEL];

/// Prefix every `Any.type_url` carries.
pub const TYPE_URL_PREFIX: &str = "type.googleapis.com/";

pub const DISPLAY_WAYPOINT_TYPE: &str =
    "lunarclient.apollo.waypoint.v1.DisplayWaypointMessage";
pub const UPDATE_TEAM_MEMBERS_TYPE: &str =
    "lunarclient.apollo.team.v1.UpdateTeamMembersMessage";
pub const DISPLAY_TITLE_TYPE: &str = "lunarclient.apollo.title.v1.DisplayTitleMessage";
pub const DISPLAY_HOLOGRAM_TYPE: &str =
    "lunarclient.apollo.hologram.v1.DisplayHologramMessage";

/// The `REGISTER` payload: channel names NUL-joined, no trailing NUL.
pub fn register_payload() -> Vec<u8> {
    SUPPORTED_CHANNELS.join("\0").into_bytes()
}

/// One scripted Apollo fixture, selectable on the command line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ApolloFixture {
    WaypointDisplay,
    TeamUpdate,
    TitleDisplay,
    HologramDisplay,
}

/// Every fixture name accepted by [`ApolloFixture::parse`].
pub const FIXTURE_NAMES: [&str; 4] = [
    "waypoint/display",
    "team/update",
    "title/display",
    "hologram/display",
];

impl ApolloFixture {
    /// Parse a fixture name; the family alone (`team`) is also accepted.
    pub fn parse(name: &str) -> Result<Self, String> {
        match name {
            "waypoint/display" | "waypoint" => Ok(Self::WaypointDisplay),
            "team/update" | "team" => Ok(Self::TeamUpdate),
            "title/display" | "title" => Ok(Self::TitleDisplay),
            "hologram/display" | "hologram" => Ok(Self::HologramDisplay),
            other => Err(format!(
                "unknown apollo fixture {other:?} (known: {})",
                FIXTURE_NAMES.join(", ")
            )),
        }
    }

    /// The canonical name, for logs and summaries.
    pub fn label(self) -> &'static str {
        match self {
            Self::WaypointDisplay => "waypoint/display",
            Self::TeamUpdate => "team/update",
            Self::TitleDisplay => "title/display",
            Self::HologramDisplay => "hologram/display",
        }
    }

    /// The protobuf message name this fixture packs into the `Any`.
    pub fn type_name(self) -> &'static str {
        match self {
            Self::WaypointDisplay => DISPLAY_WAYPOINT_TYPE,
            Self::TeamUpdate => UPDATE_TEAM_MEMBERS_TYPE,
            Self::TitleDisplay => DISPLAY_TITLE_TYPE,
            Self::HologramDisplay => DISPLAY_HOLOGRAM_TYPE,
        }
    }

    /// The complete `lunar:apollo` plugin payload (an `Any` envelope).
    pub fn encode(self) -> Vec<u8> {
        any_envelope(self.type_name(), &self.body())
    }

    fn body(self) -> Vec<u8> {
        match self {
            Self::WaypointDisplay => waypoint_display(),
            Self::TeamUpdate => team_update(),
            Self::TitleDisplay => title_display(),
            Self::HologramDisplay => hologram_display(),
        }
    }
}

fn waypoint_display() -> Vec<u8> {
    let mut body = Vec::new();
    put_string(&mut body, 1, "mock-waypoint");
    put_message(&mut body, 2, &block_location("world", 0, 64, 0));
    put_message(&mut body, 3, &color(0xff55_ff55));
    body
}

fn team_update() -> Vec<u8> {
    let mut member = Vec::new();
    put_fixed64(&mut member, 1, 0x0123_4567_89ab_cdef);
    put_fixed64(&mut member, 2, 0xfedc_ba98_7654_3210);
    put_message(&mut member, 3, &location("world", 0.5, 4.0, 0.5));
    put_message(&mut member, 4, &color(0xffff_5555));
    put_string(&mut member, 5, "{\"text\":\"MockMate\"}");

    let mut body = Vec::new();
    put_message(&mut body, 1, &member);
    body
}

fn title_display() -> Vec<u8> {
    let mut body = Vec::new();
    put_int32(&mut body, 1, 1); // TitleType::Title
    put_float(&mut body, 3, 1.0);
    put_message(&mut body, 4, &duration(0, 500_000_000)); // 0.5 s fade in
    put_message(&mut body, 5, &duration(3, 0)); // 3 s on screen
    put_message(&mut body, 6, &duration(0, 750_000_000)); // 0.75 s fade out
    put_string(&mut body, 7, "{\"text\":\"mock title\"}");
    body
}

fn hologram_display() -> Vec<u8> {
    let mut body = Vec::new();
    put_string(&mut body, 1, "mock-hologram");
    put_message(&mut body, 2, &location("world", 0.5, 4.5, 0.5));
    put_bool(&mut body, 4, true); // show_through_walls
    put_bool(&mut body, 5, true); // show_shadow
    put_string(&mut body, 7, "{\"text\":\"mock hologram\"}");
    body
}

/// Wrap an encoded message body in a `google.protobuf.Any`. An empty body is
/// omitted, matching `Any.pack` for empty reset messages.
pub fn any_envelope(type_name: &str, body: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    let url = if type_name.starts_with(TYPE_URL_PREFIX) {
        type_name.to_string()
    } else {
        format!("{TYPE_URL_PREFIX}{type_name}")
    };
    put_string(&mut out, 1, &url);
    if !body.is_empty() {
        put_message(&mut out, 2, body);
    }
    out
}

/// `lunarclient.apollo.common.v1.Location`: world plus `double` coordinates.
fn location(world: &str, x: f64, y: f64, z: f64) -> Vec<u8> {
    let mut out = Vec::new();
    put_string(&mut out, 1, world);
    put_double(&mut out, 2, x);
    put_double(&mut out, 3, y);
    put_double(&mut out, 4, z);
    out
}

/// `lunarclient.apollo.common.v1.BlockLocation`: world plus `sint32` coordinates.
fn block_location(world: &str, x: i32, y: i32, z: i32) -> Vec<u8> {
    let mut out = Vec::new();
    put_string(&mut out, 1, world);
    put_sint32(&mut out, 2, x);
    put_sint32(&mut out, 3, y);
    put_sint32(&mut out, 4, z);
    out
}

/// `lunarclient.apollo.common.v1.Color`: field 1 carries the ARGB bits.
fn color(argb: u32) -> Vec<u8> {
    let mut out = Vec::new();
    put_int32(&mut out, 1, argb as i32);
    out
}

/// `google.protobuf.Duration`.
fn duration(seconds: i64, nanos: i32) -> Vec<u8> {
    let mut out = Vec::new();
    put_int64(&mut out, 1, seconds);
    put_int32(&mut out, 2, nanos);
    out
}

// ---------------------------------------------------------------------------
// Protobuf wire primitives (varint, fixed32/64, length-delimited)
// ---------------------------------------------------------------------------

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
    put_varint(out, ((field as u64) << 3) | u64::from(wire));
}

fn put_bool(out: &mut Vec<u8>, field: u32, value: bool) {
    if value {
        put_tag(out, field, 0);
        put_varint(out, 1);
    }
}

fn put_int32(out: &mut Vec<u8>, field: u32, value: i32) {
    put_tag(out, field, 0);
    // Negative int32 values are sign-extended to ten bytes on the wire.
    put_varint(out, value as i64 as u64);
}

fn put_int64(out: &mut Vec<u8>, field: u32, value: i64) {
    put_tag(out, field, 0);
    put_varint(out, value as u64);
}

fn put_sint32(out: &mut Vec<u8>, field: u32, value: i32) {
    put_tag(out, field, 0);
    put_varint(out, zigzag(value) as u64);
}

fn put_float(out: &mut Vec<u8>, field: u32, value: f32) {
    if value != 0.0 {
        put_tag(out, field, 5);
        out.extend_from_slice(&value.to_le_bytes());
    }
}

fn put_double(out: &mut Vec<u8>, field: u32, value: f64) {
    if value != 0.0 {
        put_tag(out, field, 1);
        out.extend_from_slice(&value.to_le_bytes());
    }
}

fn put_fixed64(out: &mut Vec<u8>, field: u32, value: u64) {
    if value != 0 {
        put_tag(out, field, 1);
        out.extend_from_slice(&value.to_le_bytes());
    }
}

fn put_bytes_field(out: &mut Vec<u8>, field: u32, value: &[u8]) {
    put_tag(out, field, 2);
    put_varint(out, value.len() as u64);
    out.extend_from_slice(value);
}

fn put_string(out: &mut Vec<u8>, field: u32, value: &str) {
    if !value.is_empty() {
        put_bytes_field(out, field, value.as_bytes());
    }
}

fn put_message(out: &mut Vec<u8>, field: u32, body: &[u8]) {
    put_bytes_field(out, field, body);
}

fn zigzag(value: i32) -> u32 {
    ((value << 1) ^ (value >> 31)) as u32
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::varint::read_varint;

    /// Read field 1 (type_url) out of a serialized Any.
    fn any_type_url(bytes: &[u8]) -> String {
        let (tag, mut used) = read_varint(bytes).expect("tag");
        assert_eq!(tag, 0x0a, "first field must be type_url");
        let (len, header) = read_varint(&bytes[used..]).expect("length");
        used += header;
        let url = std::str::from_utf8(&bytes[used..used + len as usize])
            .expect("utf8")
            .to_string();
        url
    }

    #[test]
    fn fixture_names_parse_and_reject_unknown() {
        for name in FIXTURE_NAMES {
            assert!(ApolloFixture::parse(name).is_ok(), "{name}");
        }
        assert_eq!(ApolloFixture::parse("team").unwrap(), ApolloFixture::TeamUpdate);
        assert!(ApolloFixture::parse("nope").unwrap_err().contains("unknown apollo fixture"));
    }

    #[test]
    fn every_fixture_packs_its_type_url() {
        for fixture in [
            ApolloFixture::WaypointDisplay,
            ApolloFixture::TeamUpdate,
            ApolloFixture::TitleDisplay,
            ApolloFixture::HologramDisplay,
        ] {
            let payload = fixture.encode();
            assert_eq!(
                any_type_url(&payload),
                format!("{TYPE_URL_PREFIX}{}", fixture.type_name())
            );
            // The value field follows, so the payload is longer than the URL alone.
            assert!(payload.len() > any_type_url(&payload).len());
        }
    }

    #[test]
    fn register_payload_is_nul_joined_without_a_trailing_nul() {
        let payload = register_payload();
        let text = String::from_utf8(payload.clone()).unwrap();
        assert_eq!(text, "lunar:apollo\0apollo:json\0lunarclient:pm");
        assert!(!text.ends_with('\0'));
        assert_eq!(text.split('\0').count(), 3);
    }

    #[test]
    fn empty_body_omits_the_value_field() {
        let payload = any_envelope(DISPLAY_TITLE_TYPE, &[]);
        assert_eq!(payload.iter().filter(|&&b| b == 0x12).count(), 0);
        assert_eq!(any_type_url(&payload), format!("{TYPE_URL_PREFIX}{DISPLAY_TITLE_TYPE}"));
    }

    #[test]
    fn zigzag_round_trips_the_documented_range() {
        assert_eq!(zigzag(0), 0);
        assert_eq!(zigzag(-1), 1);
        assert_eq!(zigzag(1), 2);
        assert_eq!(zigzag(i32::MIN), u32::MAX);
    }
}
