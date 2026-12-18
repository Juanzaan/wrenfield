//! Apollo client wire helpers: plugin-channel registration, the `PlayerHandshakeMessage`
//! `google.protobuf.Any` encoder, server `REGISTER` channel-list parsing and `apollo:json`
//! `@type` sniffing. Dependency-free: only the proto3 length-delimited subset these messages
//! use is implemented here.
//!
//! Schema (official protos vendored under `research/apollo/protos/`):
//! - `lunarclient/apollo/player/v1/handshake.proto`:
//!   `PlayerHandshakeMessage { 1 minecraft_version; 2 lunar_client_version; ... }`
//! - `lunarclient/apollo/common/v1/version.proto`:
//!   `MinecraftVersion { 1 string enum; }`
//!   `LunarClientVersion { 1 string git_branch; 2 string git_commit; 3 string semver; }`
//! - `google.protobuf.Any`: field 1 `type_url`, field 2 `value` (bytes of the message body).

use ojbs_core::apollo;

/// Binary Apollo plugin channel (also the presence/detection channel).
pub const CHANNEL: &str = apollo::CHANNEL;
/// Lightweight JSON Apollo channel.
pub const JSON_CHANNEL: &str = "apollo:json";
/// Legacy pre-Apollo Lunar channel; still part of the client's REGISTER list and a
/// handshake trigger when a server names it in its own REGISTER.
pub const LEGACY_CHANNEL: &str = "lunarclient:pm";
/// Vanilla plugin channel used for the channel-list exchange itself.
pub const REGISTER_CHANNEL: &str = "REGISTER";

/// Channels announced in our injected `REGISTER` packet, in order.
pub const REGISTER_CHANNELS: [&str; 3] = [CHANNEL, JSON_CHANNEL, LEGACY_CHANNEL];

/// `REGISTER` payload: NUL-separated channel list, no trailing NUL (vanilla 1.8.9 protocol;
/// Lunar's `PluginMessageHandler` splits the incoming list on `\u0000`).
pub const REGISTER_PAYLOAD: &str = "lunar:apollo\0apollo:json\0lunarclient:pm";

/// Fully-qualified protobuf message name packed into the handshake `Any`.
pub const PLAYER_HANDSHAKE_TYPE: &str =
    "lunarclient.apollo.player.v1.PlayerHandshakeMessage";
/// `MinecraftVersion.enum` for 1.8.9.
pub const MINECRAFT_VERSION: &str = "v1_8_9";
/// `LunarClientVersion` identity fields.
pub const GIT_BRANCH: &str = "ojbs";
pub const GIT_COMMIT: &str = "dev";
pub const SEMVER: &str = "v0.1.0";

/// Upper bound for reading an inbound `apollo:json` payload (same 1 MiB cap as binary Apollo).
pub const MAX_JSON_BYTES: usize = apollo::MAX_MESSAGE_BYTES;
/// Upper bound for reading an inbound server `REGISTER` channel list.
pub const MAX_REGISTER_BYTES: usize = 4 * 1024;

/// The `REGISTER` payload bytes: `lunar:apollo\0apollo:json\0lunarclient:pm`.
pub fn register_payload() -> Vec<u8> {
    REGISTER_PAYLOAD.as_bytes().to_vec()
}

fn write_varint(out: &mut Vec<u8>, mut value: u64) {
    loop {
        let byte = (value & 0x7f) as u8;
        value >>= 7;
        if value == 0 {
            out.push(byte);
            return;
        }
        out.push(byte | 0x80);
    }
}

/// Length-delimited (wire type 2) field: tag, byte length, raw bytes.
fn write_len_delimited(out: &mut Vec<u8>, field_number: u32, bytes: &[u8]) {
    debug_assert!(field_number > 0);
    write_varint(out, ((field_number as u64) << 3) | 2);
    write_varint(out, bytes.len() as u64);
    out.extend_from_slice(bytes);
}

fn write_string(out: &mut Vec<u8>, field_number: u32, value: &str) {
    write_len_delimited(out, field_number, value.as_bytes());
}

/// `lunarclient.apollo.common.v1.MinecraftVersion { string enum = 1; }`
pub fn minecraft_version_message(version: &str) -> Vec<u8> {
    let mut out = Vec::new();
    write_string(&mut out, 1, version);
    out
}

/// `lunarclient.apollo.common.v1.LunarClientVersion { git_branch = 1; git_commit = 2; semver = 3; }`
pub fn lunar_client_version_message(branch: &str, commit: &str, semver: &str) -> Vec<u8> {
    let mut out = Vec::new();
    write_string(&mut out, 1, branch);
    write_string(&mut out, 2, commit);
    write_string(&mut out, 3, semver);
    out
}

/// `PlayerHandshakeMessage` body bytes (without the `Any` envelope).
pub fn player_handshake_value() -> Vec<u8> {
    let mut out = Vec::new();
    let minecraft = minecraft_version_message(MINECRAFT_VERSION);
    write_len_delimited(&mut out, 1, &minecraft);
    let lunar = lunar_client_version_message(GIT_BRANCH, GIT_COMMIT, SEMVER);
    write_len_delimited(&mut out, 2, &lunar);
    out
}

/// Wrap `value` in a `google.protobuf.Any`: field 1 `type_url = type.googleapis.com/<name>`,
/// field 2 `value`. A bare message name is prefixed; an already-prefixed URL is kept as-is.
/// An empty `value` is omitted, matching proto3 / `Any.pack` of a default message.
pub fn any_envelope(type_name: &str, value: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    let type_url = if type_name.starts_with(apollo::TYPE_URL_PREFIX) {
        type_name.to_string()
    } else {
        format!("{}{}", apollo::TYPE_URL_PREFIX, type_name)
    };
    write_string(&mut out, 1, &type_url);
    if !value.is_empty() {
        write_len_delimited(&mut out, 2, value);
    }
    out
}

/// Complete `lunar:apollo` handshake payload: `Any.pack(PlayerHandshakeMessage)`.
pub fn player_handshake_any() -> Vec<u8> {
    any_envelope(PLAYER_HANDSHAKE_TYPE, &player_handshake_value())
}

fn skip_json_ws(bytes: &[u8], mut i: usize) -> usize {
    while matches!(bytes.get(i), Some(b' ' | b'\t' | b'\r' | b'\n')) {
        i += 1;
    }
    i
}

fn parse_hex4(bytes: &[u8], start: usize) -> Option<u16> {
    let slice = bytes.get(start..start + 4)?;
    let mut value = 0u16;
    for &b in slice {
        let digit = match b {
            b'0'..=b'9' => b - b'0',
            b'a'..=b'f' => b - b'a' + 10,
            b'A'..=b'F' => b - b'A' + 10,
            _ => return None,
        };
        value = (value << 4) | digit as u16;
    }
    Some(value)
}

/// Parse a JSON string token starting at `start` (which must point at `"`). Returns the decoded
/// string and the byte index just past the closing quote.
fn parse_json_string(text: &str, start: usize) -> Option<(String, usize)> {
    let bytes = text.as_bytes();
    if bytes.get(start) != Some(&b'"') {
        return None;
    }
    let mut out = String::new();
    let mut i = start + 1;
    let mut chunk_start = i;
    loop {
        let b = *bytes.get(i)?;
        match b {
            b'"' => {
                out.push_str(&text[chunk_start..i]);
                return Some((out, i + 1));
            }
            b'\\' => {
                out.push_str(&text[chunk_start..i]);
                i += 1;
                let esc = *bytes.get(i)?;
                i += 1;
                match esc {
                    b'"' => out.push('"'),
                    b'\\' => out.push('\\'),
                    b'/' => out.push('/'),
                    b'b' => out.push('\u{0008}'),
                    b'f' => out.push('\u{000c}'),
                    b'n' => out.push('\n'),
                    b'r' => out.push('\r'),
                    b't' => out.push('\t'),
                    b'u' => {
                        let code = parse_hex4(bytes, i)?;
                        i += 4;
                        let ch = if (0xD800..=0xDBFF).contains(&code) {
                            if bytes.get(i) != Some(&b'\\') || bytes.get(i + 1) != Some(&b'u') {
                                return None;
                            }
                            let low = parse_hex4(bytes, i + 2)?;
                            if !(0xDC00..=0xDFFF).contains(&low) {
                                return None;
                            }
                            i += 6;
                            let scalar = 0x10000
                                + (((code - 0xD800) as u32) << 10)
                                + (low - 0xDC00) as u32;
                            char::from_u32(scalar)?
                        } else {
                            char::from_u32(code as u32)?
                        };
                        out.push(ch);
                    }
                    _ => return None,
                }
                chunk_start = i;
            }
            0x00..=0x1f => return None,
            // Multi-byte UTF-8 bytes are >= 0x80 and can never collide with `"`, `\` or a
            // control byte, so byte-wise advancement stays on char boundaries at the delimiters.
            _ => i += 1,
        }
    }
}

/// Extract the first `"@type"` string value from an `apollo:json` payload. The official
/// envelope puts `"@type"` at the top level; malformed JSON yields `None` rather than an error.
pub fn json_type(bytes: &[u8]) -> Option<String> {
    let text = std::str::from_utf8(bytes).ok()?;
    let raw = text.as_bytes();
    let mut i = skip_json_ws(raw, 0);
    while i < raw.len() {
        if raw[i] != b'"' {
            i += 1;
            continue;
        }
        let (key, next) = parse_json_string(text, i)?;
        if key == "@type" {
            let after_key = skip_json_ws(raw, next);
            if raw.get(after_key) != Some(&b':') {
                i = next;
                continue;
            }
            let value_start = skip_json_ws(raw, after_key + 1);
            if raw.get(value_start) != Some(&b'"') {
                return None;
            }
            let (value, _) = parse_json_string(text, value_start)?;
            return Some(value);
        }
        i = next;
    }
    None
}

/// Split a server `REGISTER` payload on NUL bytes; empty entries are dropped.
pub fn parse_register_channels(bytes: &[u8]) -> Vec<String> {
    bytes
        .split(|&b| b == 0)
        .filter(|part| !part.is_empty())
        .map(|part| String::from_utf8_lossy(part).into_owned())
        .collect()
}

/// True when a server `REGISTER` channel list names any Apollo/Lunar channel
/// (`lunar:apollo`, `apollo:json`, `lunarclient:pm`) — the same trigger Lunar's
/// `PluginMessageHandler` uses to send its `PlayerHandshakeMessage`.
pub fn register_mentions_apollo(bytes: &[u8]) -> bool {
    bytes.split(|&b| b == 0).any(|part| {
        REGISTER_CHANNELS
            .iter()
            .any(|channel| part == channel.as_bytes())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn from_hex(text: &str) -> Vec<u8> {
        assert!(text.len() % 2 == 0, "hex fixture has odd length");
        (0..text.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&text[i..i + 2], 16).unwrap())
            .collect()
    }

    #[test]
    fn varint_matches_protobuf_encoding() {
        let cases: &[(u64, &[u8])] = &[
            (0, &[0x00]),
            (1, &[0x01]),
            (127, &[0x7f]),
            (128, &[0x80, 0x01]),
            (300, &[0xac, 0x02]),
            (16384, &[0x80, 0x80, 0x01]),
        ];
        for (value, expected) in cases {
            let mut out = Vec::new();
            write_varint(&mut out, *value);
            assert_eq!(out, *expected, "varint({value})");
        }
    }

    #[test]
    fn register_payload_is_nul_separated_three_channels() {
        let payload = register_payload();
        assert_eq!(
            payload,
            b"lunar:apollo\0apollo:json\0lunarclient:pm".to_vec()
        );
        assert_eq!(payload.len(), 39);
        assert_eq!(
            from_hex("6c756e61723a61706f6c6c6f0061706f6c6c6f3a6a736f6e006c756e6172636c69656e743a706d"),
            payload
        );
        assert_ne!(payload.last(), Some(&0), "no trailing NUL");
        assert_eq!(REGISTER_CHANNELS.join("\0"), REGISTER_PAYLOAD);
        let channels = parse_register_channels(&payload);
        assert_eq!(channels, vec!["lunar:apollo", "apollo:json", "lunarclient:pm"]);
        assert!(register_mentions_apollo(&payload));
    }

    #[test]
    fn register_payload_parsing_and_apollo_detection() {
        assert_eq!(
            parse_register_channels(b"lunar:apollo\0apollo:json\0"),
            vec!["lunar:apollo", "apollo:json"]
        );
        assert_eq!(parse_register_channels(b""), Vec::<String>::new());
        assert_eq!(parse_register_channels(b"\0\0"), Vec::<String>::new());
        assert_eq!(
            parse_register_channels(b"fml:handshake\0minecraft:brand"),
            vec!["fml:handshake", "minecraft:brand"]
        );
        assert!(register_mentions_apollo(b"fml:handshake\0lunar:apollo"));
        assert!(register_mentions_apollo(b"apollo:json\0other"));
        assert!(register_mentions_apollo(b"other\0lunarclient:pm"));
        assert!(!register_mentions_apollo(b"fml:handshake\0minecraft:brand"));
        assert!(!register_mentions_apollo(b"lunar:apoll"));
        assert!(!register_mentions_apollo(b"xlunar:apollo"));
        assert!(!register_mentions_apollo(b"lunar:apollo,apollo:json"));
        assert!(!register_mentions_apollo(b""));
    }

    #[test]
    fn player_handshake_submessages_exact_bytes() {
        assert_eq!(
            minecraft_version_message("v1_8_9"),
            from_hex("0a0676315f385f39")
        );
        assert_eq!(
            lunar_client_version_message("ojbs", "dev", "v0.1.0"),
            from_hex("0a046f6a627312036465761a0676302e312e30")
        );
        // UTF-8 length is a byte count, not a char count.
        assert_eq!(
            minecraft_version_message("é"),
            vec![0x0a, 0x02, 0xc3, 0xa9]
        );
    }

    #[test]
    fn player_handshake_value_matches_proto_schema() {
        // field 1 (message, 8 bytes): MinecraftVersion { enum: "v1_8_9" }
        // field 2 (message, 19 bytes): LunarClientVersion { git_branch: "ojbs",
        //                                                 git_commit: "dev", semver: "v0.1.0" }
        let expected = from_hex(
            "0a080a0676315f385f3912130a046f6a627312036465761a0676302e312e30",
        );
        assert_eq!(player_handshake_value(), expected);
        assert_eq!(player_handshake_value().len(), 31);
        // tag = (field << 3) | 2
        assert_eq!(expected[0], 0x0a);
        assert_eq!(expected[1], 8);
        assert_eq!(expected[10], 0x12);
        assert_eq!(expected[11], 19);
    }

    #[test]
    fn player_handshake_any_exact_bytes() {
        // Any { 1 type_url = "type.googleapis.com/lunarclient.apollo.player.v1.
        //                          PlayerHandshakeMessage" (71 bytes),
        //       2 value    = PlayerHandshakeMessage (31 bytes) }
        let expected = from_hex(
            "0a47747970652e676f6f676c65617069732e636f6d2f6c756e6172636c69656e742e61706f6c6c6f2e706c617965722e76312e506c6179657248616e647368616b654d657373616765121f0a080a0676315f385f3912130a046f6a627312036465761a0676302e312e30",
        );
        let payload = player_handshake_any();
        assert_eq!(payload, expected);
        assert_eq!(payload.len(), 106);
        assert_eq!(&payload[..2], &[0x0a, 0x47]);
        assert_eq!(
            &payload[2..73],
            b"type.googleapis.com/lunarclient.apollo.player.v1.PlayerHandshakeMessage"
        );
        assert_eq!(&payload[73..75], &[0x12, 0x1f]);
        assert_eq!(&payload[75..], &player_handshake_value()[..]);
        assert_eq!(
            format!("{}{}", apollo::TYPE_URL_PREFIX, PLAYER_HANDSHAKE_TYPE).len(),
            71
        );
        // Cross-check the Any framing with the independent core decoder: an unknown message
        // type is reported as such (not an error), with the exact type name recovered.
        let decoded = apollo::decode_any(&payload).expect("handshake Any decodes");
        assert_eq!(decoded.type_name(), PLAYER_HANDSHAKE_TYPE);
    }

    #[test]
    fn any_envelope_prefix_and_empty_value_rules() {
        // Checks the type URL without calling header helpers: a bare name is prefixed once.
        let bare = any_envelope("a.B", &[0x08, 0x01]);
        let mut expected_url = b"type.googleapis.com/a.B".to_vec();
        let mut expected = vec![0x0a, expected_url.len() as u8];
        expected.append(&mut expected_url);
        expected.extend_from_slice(&[0x12, 0x02, 0x08, 0x01]);
        assert_eq!(bare, expected);

        // Already-prefixed names are not double-prefixed.
        let prefixed = any_envelope("type.googleapis.com/a.B", &[0x08, 0x01]);
        assert_eq!(prefixed, expected);

        // Empty value: type_url only (proto3 default omission, like Any.pack of an empty message).
        let empty = any_envelope("a.B", &[]);
        assert_eq!(empty, &expected[..2 + b"type.googleapis.com/a.B".len()]);
    }

    #[test]
    fn json_type_extracts_at_type() {
        let beam = br#"{"@type":"type.googleapis.com/lunarclient.apollo.beam.v1.DisplayBeaconBeamMessage","id":"spawn-beacon"}"#;
        assert_eq!(
            json_type(beam).as_deref(),
            Some("type.googleapis.com/lunarclient.apollo.beam.v1.DisplayBeaconBeamMessage")
        );
        assert_eq!(
            json_type(br#"{ "@type" : "type.googleapis.com/a.B" }"#).as_deref(),
            Some("type.googleapis.com/a.B")
        );
        assert_eq!(
            json_type(br#"{"name":"x","@type":"type.googleapis.com/x.Y"}"#).as_deref(),
            Some("type.googleapis.com/x.Y")
        );
        // Escapes in the value: \uXXXX and a surrogate pair (U+1F600).
        assert_eq!(
            json_type(br#"{"@type":"type.googleapis.com/a.\u0042\ud83d\ude00"}"#).as_deref(),
            Some("type.googleapis.com/a.B\u{1f600}")
        );
        // An escaped "@type" inside another string value is not a key.
        assert_eq!(
            json_type(br#"{"description":"has \"@type\":\"evil\"","@type":"good"}"#).as_deref(),
            Some("good")
        );
        assert_eq!(
            json_type("{\"@type\":\"caf\u{e9}\"}".as_bytes()).as_deref(),
            Some("caf\u{e9}")
        );
    }

    #[test]
    fn json_type_rejects_missing_or_malformed() {
        assert_eq!(json_type(b""), None);
        assert_eq!(json_type(br#"{"name":"x"}"#), None);
        assert_eq!(json_type(br#"{"@type":123}"#), None);
        assert_eq!(json_type(br#"{"@type":null}"#), None);
        assert_eq!(json_type(br#"{"@type":"unterminated}"#), None);
        assert_eq!(json_type(br#"{"@type":"bad\q"}"#), None);
        assert_eq!(json_type(br#"{"@type":"\ud83d"}"#), None);
        assert_eq!(json_type(&[0xff, 0xfe]), None);
        // Raw control character inside a JSON string is invalid.
        assert_eq!(json_type(b"{\"@type\":\"a\nb\"}"), None);
    }
}
